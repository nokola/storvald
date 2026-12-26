//! A Rust project on disk, and the machine code of what it is now.
//!
//! ```no_run
//! # use rinko::project::{Options, Project};
//! # let (folder, file, text, options) = (".", "src/main.rs", String::new(), Options::default());
//! let mut project = Project::open(&options, None, &|opening| println!("{opening}"))?;
//! project.set_text(file.as_ref(), text);  // from an editor, not saved yet
//! project.file_changed("ui/menu.gogo".as_ref());  // saved
//! let update = project.update();          // new code, and what is wrong
//! # Ok::<(), String>(())
//! ```

mod again;
mod answers;
mod behind;
mod bodies;
mod c_code;
mod callers;
mod change;
mod compiled;
mod convert;
mod crates;
mod crates_built;
mod edits;
mod failed;
mod features;
mod files;
mod find_tests;
mod graph;
mod imports;
mod kept;
mod last;
mod left_out;
mod libraries;
mod lines_now;
mod load;
mod made;
mod manifest;
mod metadata;
mod mistakes;
mod needed;
mod once;
mod own_tables;
mod prime;
mod quick;
mod reach;
mod redo;
mod round;
mod scripts;
mod shorts;
mod sources;
mod targets;
mod tested;
mod unnamed;
mod values;
mod whole_program;

use std::fmt;
use std::fs::File;
use std::mem;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use hir_def::AdtId;
use rinko_player::message::{Change, HeldValue, Target};
use rinko_player::name::NameSet;
use rinko_talk::Panic;
use rustc_hash::FxHashSet;
use salsa::Database as _;

use crate::refusal::{Refusal, caught};
use crate::world::{Instance, Read};
use crate::written::Stamp;
use behind::{Ahead, Behind};
use convert::Paths;
use kept::Times;
use made::Made;
use once::{AtStart, Other};
use redo::Redo;
use round::Round;
use sources::Sources;
use whole_program::main_of;
use values::Planned;

pub use crate::tools::CargoNews;
pub use again::{CRATES_REBUILT, NewCrates, Question};
pub use compiled::Changed;
pub use crates_built::build_ahead;
pub use files::LiveTexts;
pub use find_tests::{ShouldPanic, Test};
pub use last::{Last, Start};
pub use left_out::LeftOutWork;
pub use made::HeldCode;
pub use manifest::cargo_args_of;
pub use metadata::{Options, Purpose, folder_of_package};
pub use mistakes::{Mistake, MistakeKind, of_cargo as mistakes_of_cargo};
pub use once::{MayBeLate, listed, why_again};
pub use scripts::skip_checks;
pub use tested::{TestCode, TestUpdate, TestedProject};
pub use values::Values;
pub use whole_program::{ProgramMaker, ProgramSource, WholeProgram};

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
    /// Whether rustc would not compile the source as it is.
    has_mistake: bool,
    /// The program that runs can't take what is made now, for this reason: it is of
    /// another player, or of the project as it was read before.
    new_player: Option<String>,
    /// What the next `update` returns: `take_crates` had to wait for a player, and has
    /// made it meanwhile.
    made_ahead: Option<Update>,
    /// The program that runs is from last time and lacks something: until it has
    /// all that the source makes.
    behind: Option<Behind>,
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
    /// Whether the program does something else with `change`. Not when lines
    /// alone moved.
    pub has_new_code: bool,
    /// What becomes of the values a running program has.
    pub values: Values,
    /// The names of what changed in code that ran once (`once`): only the next
    /// start shows it.
    pub shows_at_next_start: Vec<String>,
    /// The code in `Change::once`, with the names of what changed in it.
    pub may_be_late: Vec<MayBeLate>,
    /// Crates were left out, and one may have to do with the edits: they have to
    /// join first (`left_out_work`), and then comes `update` again. Nothing else here
    /// counts.
    pub needs_all: bool,
    /// How many functions were made, and how long everything took.
    pub made_count: usize,
    pub took: Duration,
}

/// How far opening a project has come, for a person who waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Opening<'a> {
    /// What Rinko is at: "reading your app's source".
    Step(&'a str),
    /// What cargo is at in that step.
    Cargo(CargoNews<'a>),
}

impl fmt::Display for Opening<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Opening::Step(step) => f.write_str(step),
            Opening::Cargo(news) => news.fmt(f),
        }
    }
}

pub type OnStep<'a> = &'a (dyn Fn(Opening<'_>) + Sync);

impl Project {
    /// Loads the project and builds its player. `skipper`: see `skip_checks`.
    pub fn open(options: &Options, skipper: Option<&Path>, on_step: OnStep<'_>) -> Result<Project, String> {
        Project::open_as_it_was(options, skipper, None, on_step)
    }

    /// As `open`. `texts`: the project's source as a program was made of it
    /// that runs already. `look_again` takes in what has changed since.
    ///
    /// The crates that program does not go by can be left out: `check_left_out` has
    /// to come after the first `update`.
    pub fn open_as_it_was(options: &Options, skipper: Option<&Path>, texts: Option<&LiveTexts>, on_step: OnStep<'_>) -> Result<Project, String> {
        let sources: Sources = Sources::open(options, skipper, texts, on_step)?;
        Ok(Project { made: Made::default(), held: FxHashSet::default(), paths: Paths::new(&sources.loaded.live), owed: Redo::everything(), last_change: 0, is_started: false, has_mistake: false, new_player: None, made_ahead: None, behind: None, sources })
    }

    /// The program live code runs in.
    pub fn player(&self) -> &Path {
        &self.sources.player.program
    }

    /// See `Sources::watched`.
    pub fn watched(&self) -> Vec<(PathBuf, bool)> {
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

    /// See `Sources::has_edited_rust`.
    pub fn has_edited_rust(&self) -> bool {
        self.sources.has_edited_rust()
    }

    /// See `Sources::look_again`.
    pub fn look_again(&mut self) -> Vec<PathBuf> {
        self.sources.look_again()
    }

    /// See `Sources::unsaved`.
    pub fn unsaved(&self) -> Vec<(PathBuf, String)> {
        self.sources.unsaved()
    }

    /// See `Sources::has_other_crates`.
    pub fn has_other_crates(&mut self) -> bool {
        self.sources.has_other_crates()
    }

    /// See `Sources::has_other_crates_after`.
    pub fn has_other_crates_after(&mut self) -> bool {
        self.sources.has_other_crates_after()
    }

    /// See `Sources::going_live`.
    pub fn going_live(&self) -> &[String] {
        self.sources.going_live()
    }

    /// Whether one of these files belongs to a crate that is live only because its
    /// source changed.
    pub fn has_changed_crate_with(&self, files: &[PathBuf]) -> bool {
        let metadata = &self.sources.metadata;
        !metadata.also_live.is_empty() && files.iter().filter_map(|file| metadata.package_of(file)).any(|name| metadata.also_live.contains(&name))
    }

    /// Whether there is any such crate.
    pub fn has_changed_crates(&self) -> bool {
        !self.sources.metadata.also_live.is_empty()
    }

    /// See `Metadata::changed`.
    pub fn changed(&self) -> Changed {
        self.sources.metadata.changed()
    }

    /// See `Sources::lacks_scripts`.
    pub fn lacks_scripts(&self) -> bool {
        self.sources.lacks_scripts()
    }

    /// See `Sources::has_other_player`.
    pub fn has_other_player(&self) -> bool {
        self.sources.has_other_player()
    }

    /// See `Sources::question`.
    pub fn question(&mut self, skipper: Option<&Path>) -> Question {
        self.sources.question(skipper)
    }

    /// Takes cargo's answer in. The next `update` has what it changes.
    ///
    /// An error: the project has to be opened anew.
    pub fn take_crates(&mut self, answer: Result<NewCrates, String>) -> Result<(), String> {
        // Nobody asked for that one, and it is not to be lost.
        if let Some(Update { values: Values::Lost { why, .. }, .. }) = self.made_ahead.take() {
            self.start_again_for(why);
        }
        let (new_player, to_come) = self.sources.take_crates(answer)?;
        if let Some(why) = &new_player {
            self.start_again_for(why.clone());
        }
        if let Some(to_come) = to_come {
            let update: Option<Update> = self.try_update();
            match self.sources.take_player(&to_come)? {
                true => self.made_ahead = update,
                false => self.start_again_for(new_player.unwrap_or_default()),
            }
        }
        Ok(())
    }

    /// The program that runs can't take what is made from now on. It goes on until
    /// the source has no mistake, and starts again then.
    pub fn start_again_for(&mut self, why: String) {
        self.made = Made::default();
        self.held.clear();
        self.owed = Redo::everything();
        self.new_player = Some(why);
    }

    /// Whether rustc would not compile the source, as the last `update` found it.
    pub fn has_mistake(&self) -> bool {
        self.has_mistake
    }

    /// Makes what the edits since the last call changed.
    pub fn update(&mut self) -> Update {
        if let Some(update) = self.made_ahead.take() {
            return update;
        }
        let started: Instant = Instant::now();
        self.note_behind();
        let mut redo: Redo = mem::take(&mut self.owed);
        if self.sources.reaches_all {
            // The project can have other crates now.
            self.paths = Paths::new(&self.sources.loaded.live);
        }
        redo.add(self.sources.take_edits_in(&self.made));

        let mut update = Update::default();
        let (broken, mut outside) = self.sources.broken_functions();
        if self.roots().is_empty() {
            outside.push(Mistake::of_file(&self.sources.metadata.programs[0].source, "the program has no `main`".into()));
        }
        if !outside.is_empty() && self.is_started {
            self.owed = redo;
            return Update { mistakes: self.sources.mistakes_before(outside, broken), is_held: true, took: started.elapsed(), ..update };
        }
        let mut round: Round = self.sources.round(&self.made, &self.roots(), &redo, &broken, true);
        update.made_count = round.made_count;
        self.sources.loaded.files.add_included(round.names.values().flat_map(|names| &names.files));
        // Not of what only code from before needs, while a change waits: rust-analyzer
        // panics about what the source has no more.
        round.failed.iter().filter(|failed| failed.is_needed).for_each(|failed| failed.why.keep_fault());
        update.mistakes = self.sources.mistakes_of(outside, &broken, &round.failed.iter().collect::<Vec<_>>());
        if self.needs_all(&update.mistakes, &broken, &round.used) {
            return self.wait_for_all(redo, started);
        }

        let has_to_wait: bool = self.is_started && round.failed.iter().any(|failed| failed.keeps_out(&redo));
        update.is_held = has_to_wait;
        if has_to_wait {
            self.owed = redo;
        } else {
            let planned: Option<Planned> = self.plan_values(&round);
            if self.sources.has_left_out() && planned.as_ref().is_some_and(Planned::has_work) {
                return self.wait_for_all(redo, started);
            }
            self.sources.take_used(mem::take(&mut round.used));
            update.has_new_code = self.made.is_changed_by(&round);
            let others: Vec<Other> = if self.is_started { self.made.others(&round, &redo) } else { Vec::new() };
            update.change = self.change_of(round);
            if let Some(planned) = planned {
                update.values = self.convert_values(planned, update.change.get_or_insert_default());
            }
            self.catch_up(&mut update);
            self.note_code_of_start(&others, &mut update);
            if !redo.all_of.is_empty() || redo.reads.iter().any(|read| matches!(read, Read::Type(_))) {
                self.note_held();
            }
            if !mem::replace(&mut self.is_started, true) {
                self.note_limits(&update.mistakes);
                self.sources.loaded.db.trigger_lru_eviction();
            }
            self.forget_behind(&update.mistakes);
            // Another program can't have the values, whatever they are.
            if let Some(why) = self.new_player.take() {
                update.change.get_or_insert_default();
                update.values = Values::Lost { changed: Vec::new(), why };
            }
            update.mistakes = self.sources.with_gaps(mem::take(&mut update.mistakes), &self.made);
        }
        self.has_mistake = update.mistakes.iter().any(|one| one.kind == MistakeKind::Waits);
        update.took = started.elapsed();
        update
    }

    fn note_code_of_start(&self, others: &[Other], update: &mut Update) {
        let AtStart { names, mut may_be_late } = self.at_start(others);
        update.shows_at_next_start = names;
        let Some(change) = &mut update.change else { return };
        change.kept = self.made.statics_before_main();
        if !self.has_window() {
            // It starts again, and so the change must not go in while a thread is in
            // the code from before.
            may_be_late.retain(|MayBeLate { code, names }| {
                let Target::Function(function) = code else { return true };
                change.held.push(HeldValue { function: *function, why: format!("a thread went on without your change in {}", listed(names)).into() });
                false
            });
        }
        change.once = may_be_late.iter().map(|late| late.code).collect();
        update.may_be_late = may_be_late;
    }

    /// Whether the program runs frame by frame, and not one time from its start to
    /// its end.
    pub fn has_window(&self) -> bool {
        self.sources.has_window()
    }

    /// The program that runs is from last time, and started with `last`. What it
    /// lacks comes with the next `update`. `false`: it can't take that in and has to
    /// start again.
    pub fn goes_on_from(&mut self, last: Start) -> Result<bool, String> {
        let now: Start = self.start()?;
        if !last.can_become(&now) {
            return Ok(false);
        }
        self.behind = Some(Behind::of(last.code)).filter(|behind| !behind.has(&now.code));
        Ok(true)
    }

    /// Whether the program that runs lacks something (`goes_on_from`).
    pub fn is_behind(&self) -> bool {
        self.behind.is_some()
    }

    /// Puts what the program lacks into the change.
    fn catch_up(&mut self, update: &mut Update) {
        let Some(mut behind) = self.behind.take() else { return };
        let (functions, data) = self.made.everything();
        let known: (NameSet, NameSet) = (functions.iter().map(|one| one.name).collect(), data.iter().map(|one| one.name).collect());
        let Ahead { mut functions, mut data, is_all, does_other } = behind.take_in(functions, data, &self.made.broken_functions());
        update.has_new_code = does_other;
        // What makes new values of old ones is no part of the program.
        let change: Option<Change> = update.change.take();
        let number: u64 = change.as_ref().map_or(self.last_change + 1, |change| change.number);
        let change: Change = change.unwrap_or_default();
        functions.extend(change.functions.into_iter().filter(|one| !known.0.contains(&one.name)));
        data.extend(change.data.into_iter().filter(|one| !known.1.contains(&one.name)));
        if !functions.is_empty() || !data.is_empty() || !change.convert.is_empty() {
            self.last_change = number;
            update.change = Some(Change { number, functions, data, ..change });
        }
        self.behind = (!is_all).then_some(behind);
    }

    /// See `Update::needs_all`.
    fn wait_for_all(&mut self, redo: Redo, started: Instant) -> Update {
        // What a new `use` or attribute reaches was found out by the names that are
        // there. It can bring more with the other crates.
        self.owed = if self.sources.has_new_import() { Redo::everything() } else { redo };
        self.sources.forget_unused(&self.made);
        Update { needs_all: true, took: started.elapsed(), ..Update::default() }
    }

    /// What cargo is to be called with from now on, when these files have changed
    /// it. The project has to be read again then.
    pub fn other_cargo_args(&self, files: &[PathBuf]) -> Option<Vec<String>> {
        let options: &Options = &self.sources.options;
        files.iter().any(|file| file.ends_with("Cargo.toml")).then(|| cargo_args_of(&options.folder)).filter(|now| *now != options.cargo_args)
    }

    /// As `update`. `None`: Rinko panicked over the edits (`take_fault`), and the
    /// next call tries them again, with everything made anew.
    pub fn try_update(&mut self) -> Option<Update> {
        let edits: Vec<(PathBuf, Option<String>)> = self.sources.edits.clone();
        let done: Result<Update, Refusal> = caught(|| {
            #[cfg(test)]
            crate::session::tests::fault_if_due(&self.sources.options.folder);
            Ok(self.update())
        });
        done.inspect_err(|why| {
            why.keep_fault();
            self.sources.edits.splice(0..0, edits);
            self.owed = Redo::everything();
        })
        .ok()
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
        // Such a program has all that these two are about.
        (self.behind, self.made_ahead) = (None, None);
        if self.new_player.take().is_some() {
            // The old program can't be had any more. So the new one starts
            // with the mistakes that kept it back, as one of a first start.
            self.is_started = false;
            _ = self.update();
        }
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
    /// Nor when it has a mistake and no window: it could end again before anybody
    /// says so.
    ///
    /// An error costs the next start its time, and nothing else.
    pub fn keep(&mut self) -> Result<(), String> {
        let others_wait: Option<File> = kept::hold(&self.sources.metadata.rinko_folder(), &self.sources.options);
        self.sources.keep_answers()?;
        if self.has_edits() || !self.owed.is_nothing() || self.made.has_old() || self.is_behind() {
            return Err("an edit waits for a mistake to be fixed".into());
        }
        let beside: Option<Times> = (!self.has_window()).then(|| self.sources.times_beside_source());
        if self.has_mistake && beside.is_some() {
            return Err("the source has a mistake".into());
        }
        let texts: Vec<(String, String)> = self.sources.saved_texts()?;
        Last::keep(&self.sources.metadata.rinko_folder(), &self.sources.options, self.start_of(self.all_code())?, texts, beside)?;
        // They can start with that. The rest takes many times as long.
        drop(others_wait);
        self.sources.note_needed()
    }

    /// See `Sources::tidy`.
    pub fn tidy(&self) -> impl FnOnce() + Send + 'static {
        self.sources.tidy()
    }

    /// Puts the lines that a panic names where they are in the source now.
    pub fn move_to_lines_now(&self, panic: &mut Panic) {
        self.made.move_to_lines_now(&self.sources.loaded.db, panic);
    }

    /// The name to run (`ToPlayer::Run`). `None`: the program has no `main`.
    pub fn main(&self) -> Option<String> {
        let main: Instance<'_> = *self.roots().first()?;
        Some(self.sources.in_world(|world| world.name(&main)).to_string())
    }

    /// What the program starts with.
    fn roots(&self) -> Vec<Instance<'_>> {
        main_of(&self.sources.loaded.db, self.sources.loaded.root).into_iter().collect()
    }
}
