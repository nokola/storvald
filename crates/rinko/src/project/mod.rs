//! A Rust project on disk, and the machine code of what it is now.
//!
//! ```no_run
//! # use rinko::project::{Options, Project};
//! # let (folder, file, text, options) = (".", "src/main.rs", String::new(), Options::default());
//! let mut project = Project::open(&options, None, &|step| println!("{step}"))?;
//! project.set_text(file.as_ref(), text);  // from an editor, not saved yet
//! project.file_changed("ui/menu.gogo".as_ref());  // saved
//! let update = project.update();          // new code, and what is wrong
//! # Ok::<(), String>(())
//! ```

mod asked;
mod change;
mod convert;
mod crates;
mod features;
mod files;
mod find_tests;
mod graph;
mod kept;
mod last;
mod load;
mod made;
mod metadata;
mod mistakes;
mod prime;
mod quick;
mod scripts;
mod sources;
mod targets;
mod tested;
mod values;

use std::mem;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use hir_def::{AdtId, FunctionId};
use hir_ty::next_solver::GenericArgs;
use rinko_player::message::Change;
use rustc_hash::FxHashSet;
use salsa::Database as _;

use crate::world::{Instance, What};
use crate::written::Stamp;
use convert::Paths;
use made::{Made, Redo, Round};
use sources::Sources;

pub use files::LiveTexts;
pub use find_tests::{ShouldPanic, Test};
pub use last::{Last, Start};
pub use metadata::{Options, Purpose};
pub use mistakes::Mistake;
pub use scripts::skip_checks;
pub use tested::{TestCode, TestUpdate, TestedProject};
pub use values::Values;

/// An open project with a program that runs.
pub struct Project {
    sources: Sources,
    made: Made,
    /// The project's types that the crate which runs the program may hold.
    held: FxHashSet<AdtId>,
    paths: Paths,
    /// What an update held back still has to do.
    owed: Redo,
    last_change: u64,
    is_started: bool,
}

/// What `Project::update` found.
#[derive(Debug, Default)]
pub struct Update {
    /// For the player. `None`: it has everything already, or has to wait
    /// until the mistakes are gone.
    pub change: Option<Change>,
    pub mistakes: Vec<Mistake>,
    /// Nothing of the edits is in `change`: they fit together or not at all,
    /// and a mistake keeps them from it.
    pub is_held: bool,
    /// What becomes of the values a running program has.
    pub values: Values,
    /// How many functions were made, and how long everything took.
    pub made_count: usize,
    pub took: Duration,
}

/// How far opening a project has come, for a person who waits.
pub type OnStep<'a> = &'a (dyn Fn(&str) + Sync);

impl Project {
    /// Loads the project and builds its player. `skipper`: see `skip_checks`.
    pub fn open(options: &Options, skipper: Option<&Path>, on_step: OnStep<'_>) -> Result<Project, String> {
        Project::open_as_it_was(options, skipper, None, on_step)
    }

    /// As `open`. `texts`: the project's source as a program was made of it
    /// that runs already. `look_again` takes in what has changed since.
    pub fn open_as_it_was(options: &Options, skipper: Option<&Path>, texts: Option<&LiveTexts>, on_step: OnStep<'_>) -> Result<Project, String> {
        let sources: Sources = Sources::open(options, skipper, texts, on_step)?;
        Ok(Project { made: Made::default(), held: FxHashSet::default(), paths: Paths::new(&sources.loaded.live), owed: Redo::Live, last_change: 0, is_started: false, sources })
    }

    /// The program live code runs in.
    pub fn player(&self) -> &Path {
        &self.sources.player.program
    }

    /// See `Sources::watched`.
    pub fn watched(&self) -> Vec<PathBuf> {
        self.sources.watched()
    }

    /// See `Sources::is_source`.
    pub fn is_source(&self, file: &Path) -> bool {
        self.sources.is_source(file)
    }

    /// See `Sources::set_text`.
    pub fn set_text(&mut self, file: &Path, text: String) {
        self.sources.set_text(file, text);
    }

    /// See `Sources::file_changed`.
    pub fn file_changed(&mut self, path: &Path) -> Result<(), String> {
        self.sources.file_changed(path)
    }

    /// Whether there is something for `update` to take in.
    pub fn has_edits(&self) -> bool {
        self.sources.has_edits()
    }

    /// See `Sources::look_again`.
    pub fn look_again(&mut self) -> Vec<PathBuf> {
        self.sources.look_again()
    }

    /// Makes what the edits since the last call changed.
    pub fn update(&mut self) -> Update {
        let started: Instant = Instant::now();
        let mut redo: Redo = mem::replace(&mut self.owed, Redo::Nothing);
        redo.add(self.sources.take_edits_in());

        let mut update = Update::default();
        let (broken, outside) = self.sources.broken_functions();
        if !outside.is_empty() && self.is_started {
            self.owed = redo;
            return Update { mistakes: outside, is_held: true, took: started.elapsed(), ..update };
        }
        let round: Round = self.sources.round(&self.made, &self.roots(), &redo, &broken, true);
        update.made_count = round.made_count;
        update.mistakes = outside.into_iter().chain(broken.into_values().map(|(_, mistake)| mistake)).collect();
        update.mistakes.extend(self.sources.mistakes_of(&round));

        // A change that reaches further than one function fits together or not
        // at all: a new parameter without its new argument would crash.
        let has_to_wait: bool = self.is_started && redo.is_live() && round.failed.iter().any(|failed| failed.is_live && failed.why.is_mistake);
        update.is_held = has_to_wait;
        if has_to_wait {
            self.owed = redo;
        } else {
            let planned = self.plan_values(&round);
            update.change = self.change_of(round);
            if let Some(planned) = planned {
                update.values = self.convert_values(planned, update.change.get_or_insert_default());
            }
            if redo.is_live() {
                self.note_held();
            }
            if !mem::replace(&mut self.is_started, true) {
                self.sources.loaded.db.trigger_lru_eviction();
            }
        }
        update.took = started.elapsed();
        update
    }

    fn change_of(&mut self, round: Round) -> Option<Change> {
        let (functions, data) = round.news();
        self.made.keep(round);
        if functions.is_empty() && data.is_empty() {
            return None;
        }
        self.last_change += 1;
        Some(Change { number: self.last_change, functions, data, ..Change::default() })
    }

    /// All there is, for a player that has just started.
    pub fn everything(&mut self) -> Change {
        self.last_change += 1;
        let main = main_of(&self.sources.loaded.db, self.sources.loaded.root);
        self.made.forget_old(main.as_slice());
        self.all_code()
    }

    fn all_code(&self) -> Change {
        let (functions, data) = self.made.everything();
        Change { number: self.last_change, functions, data, ..Change::default() }
    }

    /// What a program starts with as the source is now.
    pub fn start(&mut self) -> Result<Start, String> {
        let code: Change = self.everything();
        self.start_of(code)
    }

    fn start_of(&self, code: Change) -> Result<Start, String> {
        let main: String = self.main().ok_or("the program has no `main`")?;
        let built: Stamp = Stamp::of(self.player()).ok_or_else(|| format!("{} is gone", self.player().display()))?;
        Ok(Start { player: kept::text(self.player()), built, main, code })
    }

    /// Keeps the program as it is, so that the next session starts with it at
    /// once (`Last`). Not when it differs from what is on disk: an editor has
    /// something that is not saved, or a mistake keeps an edit from it. Then
    /// the one that was kept before stays.
    ///
    /// An error costs the next start its time, and nothing else.
    pub fn keep(&mut self) -> Result<(), String> {
        self.sources.keep_asked()?;
        if self.has_edits() || !matches!(self.owed, Redo::Nothing) || self.made.has_old() {
            return Err("an edit waits for a mistake to be fixed".into());
        }
        let texts: Vec<(String, String)> = self.sources.saved_texts()?;
        Last::keep(&self.sources.metadata.own_dir(), &self.sources.options, self.start_of(self.all_code())?, texts)
    }

    /// See `Sources::tidy`.
    pub fn tidy(&self) -> impl FnOnce() + Send + 'static {
        self.sources.tidy()
    }

    /// The name to run (`ToPlayer::Run`). `None`: the program has no `main`.
    pub fn main(&self) -> Option<String> {
        let main: Instance<'_> = *self.roots().first()?;
        Some(self.sources.in_world(|world| world.name(&main)))
    }

    /// What the program starts with.
    fn roots(&self) -> Vec<Instance<'_>> {
        main_of(&self.sources.loaded.db, self.sources.loaded.root).into_iter().collect()
    }
}

fn main_of(db: &ide_db::RootDatabase, program: base_db::Crate) -> Option<Instance<'_>> {
    let root = hir::Crate::from(program).root_module(db);
    let main = root.declarations(db).into_iter().find_map(|item| match item {
        hir::ModuleDef::Function(function) if function.name(db).as_str() == "main" => FunctionId::try_from(function).ok(),
        _ => None,
    })?;
    Some(Instance { what: What::Main(main), args: GenericArgs::empty() })
}
