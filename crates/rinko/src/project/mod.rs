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
mod files;
mod kept;
mod last;
mod load;
mod made;
mod metadata;
mod mistakes;
mod prime;
mod scripts;
mod values;

use std::mem;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use hir_def::{AdtId, FunctionId};
use hir_ty::next_solver::GenericArgs;
use ide_db::{ChangeWithProcMacros, RootDatabase};
use rinko_player::message::Change;
use rustc_hash::{FxHashMap, FxHashSet};
use salsa::Database as _;
use syntax::ast::AstNode;
use syntax::{SourceFile, TextRange};
use vfs::FileId;

use crate::build_folder::BuildFolder;
use crate::code::{self, Speed, Target};
use crate::layouts::{self, Layouts};
use crate::player_build::{self, PlayerBuilt, PlayerPlan};
use crate::refusal::Refusal;
use crate::steps::Span;
use crate::symbols;
use crate::tools;
use crate::world::{Instance, What, World};
use crate::written::Stamp;
use asked::Asked;
use change::{Changed, Digest};
use convert::Paths;
use crates::Crates;
use files::{Files, Known};
use last::MadeOf;
use load::Loaded;
use made::{Made, Redo, Round, Source};
use metadata::{CargoSaid, Metadata};
use scripts::Prepared;

pub use files::LiveTexts;
pub use last::{Last, Start};
pub use metadata::Options;
pub use mistakes::Mistake;
pub use scripts::skip_checks;
pub use values::Values;

/// An open project.
pub struct Project {
    options: Options,
    metadata: Metadata,
    /// What cargo said. `is_asked_anew`: not at an earlier start.
    asked: Asked,
    is_asked_anew: bool,
    prepared: Prepared,
    loaded: Loaded,
    player: PlayerBuilt,
    compiled: symbols::Compiled,
    target: Target,
    made: Made,
    /// The project's types that the crate which runs the program may hold.
    held: FxHashSet<AdtId>,
    paths: Paths,
    /// The files edited so far, as they were in the last update.
    digests: FxHashMap<FileId, Digest>,
    /// What is wrong with the way a file is written, by place.
    syntax: FxHashMap<FileId, Vec<(TextRange, Mistake)>>,
    /// Texts that came in after the last update. `None`: the file is gone.
    edits: Vec<(PathBuf, Option<String>)>,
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
        on_step("asks cargo");
        let begun: SystemTime = SystemTime::now();
        let rust: String = tools::rustc_version(&options.folder)?;
        let asked: Option<Asked> = Asked::find(options).filter(|asked| asked.rust == rust);
        let is_asked_anew: bool = asked.is_none();
        let said: CargoSaid = asked.as_ref().map_or_else(|| CargoSaid::ask(options), |asked| Ok(asked.said.clone()))?;
        let metadata: Metadata = Metadata::of(&said, options)?;
        let mut asked: Asked = asked.unwrap_or_else(|| Asked::new(options, said, &metadata, begun));
        let (crates, built) = std::thread::scope(|scope| {
            let crates = is_asked_anew.then(|| scope.spawn(|| Crates::ask(options, &metadata)));
            let built = (|| {
                let waits = || on_step("waits until another project's crates are built");
                let cargos = BuildFolder::of_user(&waits)?;
                on_step("builds the crates the project uses");
                let player: PlayerBuilt = player_build::build(&plan_of(&metadata)?, &cargos)?;
                on_step("runs build scripts");
                let prepared: Prepared = Prepared::make(&metadata, options, skipper, &player, &cargos)?;
                Ok::<_, String>((player, prepared))
            })();
            (crates.map(|crates| crates.join().expect("asking for the crates does not panic")), built)
        });
        let (player, prepared) = built?;
        if let Some(crates) = crates {
            asked.crates = crates?;
        }
        on_step("reads the source");
        let layouts = Layouts::new(player.program.parent().unwrap_or(&metadata.root), &player.rustc);
        let layout_types: Option<PathBuf> = layouts.ask()?;
        let (loaded, from_rustc) = std::thread::scope(|scope| {
            let from_rustc = scope.spawn(|| layout_types.as_deref().map(layouts::ask_rustc).transpose());
            let known = Known { live: texts, library: asked.library_for(&player.program) };
            (load::load(RootDatabase::new(None), Files::default(), &asked.crates, &metadata, &prepared, layout_types.as_deref(), &known), from_rustc.join().expect("asking rustc does not panic"))
        });
        let (mut loaded, from_rustc): (Loaded, Option<String>) = (loaded?, from_rustc?);
        prime::prime(&loaded.db, &base_db::all_crates(&loaded.db));
        // The syntax trees of all that was read. rust-analyzer makes one again
        // when it needs it, but drops none before something changes.
        loaded.db.trigger_lru_eviction();
        let compiled = symbols::Compiled::read(&player.names).map_err(|why| format!("{}: {why}", player.names.display()))?;
        if let (Some(types), Some(from_rustc)) = (loaded.layout_types, &from_rustc) {
            layouts.compare(&loaded.db, types, &compiled, from_rustc)?;
        }
        Ok(Project {
            options: options.clone(),
            metadata,
            asked,
            is_asked_anew,
            prepared,
            compiled,
            target: Target::host(code::Options { speed: Speed::Quick, is_checked: false, has_stop_checks: true })?,
            made: Made::default(),
            held: FxHashSet::default(),
            paths: Paths::new(&loaded.live),
            loaded,
            player,
            digests: FxHashMap::default(),
            syntax: FxHashMap::default(),
            edits: Vec::new(),
            owed: Redo::Live,
            last_change: 0,
            is_started: false,
        })
    }

    /// The program live code runs in.
    pub fn player(&self) -> &Path {
        &self.player.program
    }

    /// The folders whose files are part of the project's own source, or are
    /// read by its build scripts.
    pub fn watched(&self) -> Vec<PathBuf> {
        let scripts = self.metadata.live_folders.iter().filter_map(|folder| self.prepared.scripts.get(folder)).flat_map(|script| script.watched.clone());
        self.metadata.live_folders.iter().cloned().chain(scripts).collect()
    }

    /// A file's text, whatever is on disk: an editor has it, or a program
    /// that writes source. A relative path starts at the project's folder.
    pub fn set_text(&mut self, file: &Path, text: String) {
        self.edits.push((self.known_as(file), Some(text)));
    }

    /// The path cargo has for a file. An editor may name a folder by a link to
    /// it.
    fn known_as(&self, file: &Path) -> PathBuf {
        let file: PathBuf = self.metadata.root.join(file);
        if self.loaded.files.find(&file).is_some() {
            return file;
        }
        let folder: Option<PathBuf> = file.parent().and_then(|folder| files::followed(folder).ok());
        folder.zip(file.file_name()).map_or_else(|| file.clone(), |(folder, name)| folder.join(name))
    }

    /// A file on disk was written, made or deleted.
    ///
    /// Returns an error when a build script the file is for fails, or when
    /// the project has to be opened again: its `Cargo.toml` changed.
    pub fn file_changed(&mut self, path: &Path) -> Result<(), String> {
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if matches!(name, "Cargo.toml" | "Cargo.lock") {
            return Err(format!("{name} changed"));
        }
        if self.loaded.files.find(path).is_some() || path.extension().is_some_and(|it| it == "rs") {
            self.edits.push((path.to_path_buf(), files::read_text(path)));
        } else if self.loaded.files.takes_in(path) {
            self.owed = Redo::Live;
        }
        self.run_scripts_for(path)
    }

    /// Whether there is something for `update` to take in.
    pub fn has_edits(&self) -> bool {
        !self.edits.is_empty() || !matches!(self.owed, Redo::Nothing)
    }

    /// Takes in the source that changed on disk while nobody watched it.
    /// Returns what else changed, for `file_changed`.
    pub fn look_again(&mut self) -> Vec<PathBuf> {
        let known = self.loaded.files.live().map(|(id, path)| (id, path.to_path_buf(), files::read_text(path)));
        self.edits.extend(known.filter(|(id, _, text)| text.as_deref().unwrap_or_default() != db_text(&self.loaded.db, *id)).map(|(_, path, text)| (path, text)));
        let new = self.loaded.live_folders.iter().flat_map(files::list).filter(|path| self.loaded.files.find(path).is_none());
        self.edits.extend(new.filter_map(|path| Some((files::read_text(&path)?, path))).map(|(text, path)| (path, Some(text))));
        let is_outdated = |script: &&scripts::Script| script.watched_time() != script.ran_for;
        let for_scripts = self.prepared.scripts.values().filter(is_outdated).filter_map(|script| script.newest_watched().cloned());
        for_scripts.chain(self.asked.changed().map(PathBuf::from)).collect()
    }

    /// Runs the build scripts that watch this file, and takes in what they
    /// wrote.
    fn run_scripts_for(&mut self, path: &Path) -> Result<(), String> {
        for folder in &self.metadata.live_folders {
            let Some(script) = self.prepared.scripts.get_mut(folder).filter(|script| script.watched.iter().any(|watched| files::is_in(path, watched))) else { continue };
            script.run(folder, &self.metadata)?;
            for (written, text) in files::texts_in(&script.out_dir) {
                self.edits.push((written, Some(text)));
            }
            self.prepared.save()?;
        }
        Ok(())
    }

    /// Makes what the edits since the last call changed.
    pub fn update(&mut self) -> Update {
        let started: Instant = Instant::now();
        let mut redo: Redo = mem::replace(&mut self.owed, Redo::Nothing);
        redo.add(self.take_edits_in());

        let mut update = Update::default();
        let (broken, outside) = self.broken_functions();
        if !outside.is_empty() && self.is_started {
            self.owed = redo;
            return Update { mistakes: outside, is_held: true, took: started.elapsed(), ..update };
        }
        let round: Round = self.round(&self.roots(), &redo, &broken);
        update.made_count = round.made_count;
        update.mistakes = outside.into_iter().chain(broken.into_values().map(|(_, mistake)| mistake)).collect();
        update.mistakes.extend(mistakes::of_failed(&self.loaded.db, &self.loaded.files, &round.failed));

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
                self.loaded.db.trigger_lru_eviction();
            }
        }
        update.took = started.elapsed();
        update
    }

    fn change_of(&mut self, round: Round) -> Option<Change> {
        let (functions, data) = self.made.keep(round);
        if functions.is_empty() && data.is_empty() {
            return None;
        }
        self.last_change += 1;
        Some(Change { number: self.last_change, functions, data, ..Change::default() })
    }

    /// All there is, for a player that has just started.
    pub fn everything(&mut self) -> Change {
        self.last_change += 1;
        self.made.forget_old(&main_of(&self.loaded.db, self.loaded.program).into_iter().collect::<Vec<_>>());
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
        let player: &Path = &self.player.program;
        let built: Stamp = Stamp::of(player).ok_or_else(|| format!("{} is gone", player.display()))?;
        Ok(Start { player: kept::text(player), built, main, code })
    }

    /// Keeps the program as it is, so that the next session starts with it at
    /// once (`Last`). Not when it differs from what is on disk: an editor has
    /// something that is not saved, or a mistake keeps an edit from it.
    ///
    /// An error costs the next start its time, and nothing else.
    pub fn keep(&mut self) -> Result<(), String> {
        if std::mem::take(&mut self.is_asked_anew) || self.asked.library_for(&self.player.program).is_empty() {
            self.asked.set_library(self.loaded.library_files(), &self.player.program);
            self.asked.keep(&self.metadata.own_dir(), &self.options)?;
        }
        if self.has_edits() || self.made.has_old() {
            return Err("an edit waits for a mistake to be fixed".into());
        }
        let made_of: MadeOf = self.made_of();
        made_of.texts_if_same()?;
        let start: Start = self.start_of(self.all_code())?;
        Last::keep(&self.metadata.own_dir(), &self.options, start, made_of)
    }

    fn made_of(&self) -> MadeOf {
        let files: &Files = &self.loaded.files;
        let live = files.live().map(|(id, path)| (kept::text(path), Some(kept::number_of(db_text(&self.loaded.db, id).as_bytes()))));
        let scripts = self.metadata.live_folders.iter().filter_map(|folder| self.prepared.scripts.get(folder));
        MadeOf {
            asked: self.asked.number(),
            notes: [Some(self.player.note.as_path()), self.prepared.note()].into_iter().flatten().map(kept::text).collect(),
            scripts: scripts.map(|script| (script.watched.iter().map(|path| kept::text(path)).collect(), last::nanoseconds(script.ran_for))).collect(),
            folders: self.loaded.live_folders.iter().map(|folder| (kept::text(&folder.path), folder.has_any_text)).collect(),
            files: live.chain(kept::see(files.taken_in().map(Path::to_path_buf))).collect(),
        }
    }

    /// The name to run (`ToPlayer::Run`). `None`: the program has no `main`.
    pub fn main(&self) -> Option<String> {
        let main: Instance<'_> = main_of(&self.loaded.db, self.loaded.program)?;
        Some(self.in_world(|world| world.name(&main)))
    }

    /// The project's types as its source is now.
    fn in_world<'db, T>(&'db self, work: impl FnOnce(&World<'db>) -> T) -> T {
        let db: &'db RootDatabase = &self.loaded.db;
        hir::attach_db(db, || work(&World::new(db, self.loaded.program, self.loaded.live.iter().copied(), &self.compiled)))
    }

    /// What the program starts with.
    fn roots(&self) -> Vec<Instance<'_>> {
        main_of(&self.loaded.db, self.loaded.program).into_iter().collect()
    }

    fn round(&self, roots: &[Instance<'_>], redo: &Redo, broken: &FxHashMap<FunctionId, (Refusal, Mistake)>) -> Round {
        let db = &self.loaded.db;
        let source = Source { program: self.loaded.program, live: &self.loaded.live, compiled: &self.compiled, target: &self.target, broken: broken.iter().map(|(id, (why, _))| (*id, why.clone())).collect() };
        self.made.round(db, &source, roots, redo)
    }

    /// Gives rust-analyzer the new texts. Returns what they can have changed.
    fn take_edits_in(&mut self) -> Redo {
        let Loaded { db, files, .. } = &mut self.loaded;
        let mut change = ChangeWithProcMacros::default();
        let mut redo: Redo = Redo::Nothing;
        let mut edited: Vec<(FileId, Digest)> = Vec::new();
        // Of two texts for one file the later one counts.
        let edits: FxHashMap<PathBuf, Option<String>> = mem::take(&mut self.edits).into_iter().collect();
        for (path, text) in edits {
            let Some(id) = files.find(&path) else {
                redo = Redo::Live;
                let id: FileId = files.add(&path, true);
                files.set_has_text(id);
                change.set_roots(files.source_roots());
                change.change_file(id, text);
                continue;
            };
            let old: &str = db_text(db, id);
            if text.as_deref() == Some(old) {
                continue;
            }
            match path.extension().is_some_and(|it| it == "rs") {
                true => edited.push((id, self.digests.remove(&id).unwrap_or_else(|| Digest::of(&parsed(db, id))))),
                false => redo = Redo::Live,
            }
            change.change_file(id, text);
        }
        db.apply_change(change);

        let mut bodies: FxHashSet<FunctionId> = FxHashSet::default();
        for (id, old) in edited {
            let tree: SourceFile = parsed(db, id);
            let new: Digest = Digest::of(&tree);
            match old.changed(&new, &tree) {
                Changed::Nothing => {}
                Changed::Anything => redo = Redo::Live,
                Changed::Bodies(changed) => bodies.extend(functions_at(db, id, &changed)),
            }
            self.digests.insert(id, new);
            let wrong = mistakes::in_syntax(db, files, id);
            match wrong.is_empty() {
                true => _ = self.syntax.remove(&id),
                false => _ = self.syntax.insert(id, wrong),
            }
        }
        redo.add(Redo::Bodies(bodies));
        redo
    }

    /// Functions whose body can't be read as Rust, and the mistakes outside
    /// of any function's body.
    fn broken_functions(&self) -> (FxHashMap<FunctionId, (Refusal, Mistake)>, Vec<Mistake>) {
        let db = &self.loaded.db;
        let mut broken: FxHashMap<FunctionId, (Refusal, Mistake)> = FxHashMap::default();
        let mut outside: Vec<Mistake> = Vec::new();
        for (id, wrong) in &self.syntax {
            let functions = change::functions(&parsed(db, *id));
            for (range, mistake) in wrong {
                let within = functions.iter().position(|function| function.body().is_some_and(|body| body.syntax().text_range().contains_range(*range)));
                match within.and_then(|at| functions_at(db, *id, &[at]).next()) {
                    Some(function) => _ = broken.entry(function).or_insert_with(|| (Refusal::mistake(mistake.text.clone(), Span { start: range.start().into() }), mistake.clone())),
                    None => outside.push(mistake.clone()),
                }
            }
        }
        (broken, outside)
    }
}

fn db_text(db: &RootDatabase, id: FileId) -> &str {
    use base_db::SourceDatabase;
    db.file_text(id).text(db)
}

fn parsed(db: &RootDatabase, id: FileId) -> SourceFile {
    hir::Semantics::new(db).parse_guess_edition(id)
}

/// The functions at these places of `change::functions`, as rust-analyzer
/// knows them. A file no `mod` leads to has none.
fn functions_at(db: &RootDatabase, id: FileId, places: &[usize]) -> impl Iterator<Item = FunctionId> {
    let semantics = hir::Semantics::new(db);
    let functions = change::functions(&semantics.parse_guess_edition(id));
    let found: Vec<FunctionId> = places.iter().filter_map(|at| semantics.to_fn_def(&functions[*at])).filter_map(|function| FunctionId::try_from(function).ok()).collect();
    found.into_iter()
}

fn main_of(db: &RootDatabase, program: base_db::Crate) -> Option<Instance<'_>> {
    let root = hir::Crate::from(program).root_module(db);
    let main = root.declarations(db).into_iter().find_map(|item| match item {
        hir::ModuleDef::Function(function) if function.name(db).as_str() == "main" => FunctionId::try_from(function).ok(),
        _ => None,
    })?;
    Some(Instance { what: What::Main(main), args: GenericArgs::empty() })
}

/// The player holds everything the project uses but does not own.
fn plan_of(metadata: &Metadata) -> Result<PlayerPlan, String> {
    let own: PathBuf = metadata.own_dir();
    Ok(PlayerPlan {
        dependencies: metadata.compiled.iter().enumerate().map(|(at, package)| package.manifest_line(&format!("d{at}"))).collect(),
        extra_tables: format!("{}\n{}", metadata.extra_tables, player_build::quick_settings(&metadata.quick.for_player)),
        lock: Some(metadata.workspace_root.join("Cargo.lock")).filter(|lock| lock.exists()),
        run: metadata.compiled.iter().enumerate().find_map(|(at, package)| Some(format!("d{at}::{}", package.run.as_ref()?))),
        player_crate_places: metadata.player_crate_places()?,
        folder: own.join("player").join(&metadata.package),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// With this rustc, and with one that puts some things elsewhere.
    #[test]
    fn a_rust_with_other_layouts_is_noticed() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-layouts-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("Cargo.toml"), "[workspace]\n[package]\nname = \"layouts\"\nversion = \"0.1.0\"\nedition = \"2024\"\n").unwrap();
        std::fs::write(folder.join("src/main.rs"), "fn main() {}\n").unwrap();
        let options = Options { folder: folder.clone(), ..Options::default() };
        let metadata: Metadata = Metadata::read(&options).unwrap();
        let player: PlayerBuilt = player_build::build(&plan_of(&metadata).unwrap(), &BuildFolder::of_user(&|| {}).unwrap()).unwrap();
        let layouts = Layouts::new(&folder, &player.rustc);
        let types: PathBuf = layouts.ask().unwrap().unwrap();
        let from_rustc: String = layouts::ask_rustc(&types).unwrap();
        let loaded: Loaded = load::load(RootDatabase::new(None), Files::default(), &Crates::ask(&options, &metadata).unwrap(), &metadata, &Prepared::default(), Some(&types), &Known::default()).unwrap();
        let compiled = symbols::Compiled::read(&player.names).unwrap();
        let compare = |from_rustc: &str| layouts.compare(&loaded.db, loaded.layout_types.unwrap(), &compiled, from_rustc);

        assert!(from_rustc.lines().count() > 150);
        for (old, new) in [
            ("size\tInC\t24 8", "size\tInC\t32 8"),
            ("small=4 big=0 value=5", "small=0 big=4 value=8"),
            ("variant\tOption<High>\t1 1 None\t1 ", "variant\tOption<High>\t1 1 None\t2 "),
            ("closure\tsmall_last\t16 8", "closure\tsmall_last\t24 8"),
        ] {
            assert!(from_rustc.contains(old), "{old}");
            let why: String = compare(&from_rustc.replace(old, new)).unwrap_err();
            assert!(why.contains(" doesn't know Rust 1.") && why.lines().count() > 1, "{why}");
            assert!(layouts.ask().unwrap().is_some(), "asks again after `{new}`");
        }
        compare(&from_rustc).unwrap();
        assert_eq!(layouts.ask().unwrap(), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
