//! A project's source as it is now, and what was built to run it.

use std::mem;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ide_db::{ChangeWithProcMacros, RootDatabase};
use rustc_hash::{FxHashMap, FxHashSet};
use salsa::Database as _;
use syntax::ast::AstNode;
use syntax::{SourceFile, TextRange};
use vfs::FileId;

use super::OnStep;
use super::asked::Asked;
use super::change::{self, Changed, Digest};
use super::crates::Crates;
use super::files::{self, Files, Known, LiveTexts};
use super::kept;
use super::load::{self, Loaded};
use super::made::{FnPlace, Made, Redo, Round, Source};
use super::metadata::{CargoSaid, Metadata, Options, Purpose};
use super::mistakes::{self, Mistake};
use super::prime;
use super::scripts::{self, Prepared, Script};
use super::targets::{Kind, RootCrate};
use crate::build_folder::BuildFolder;
use crate::code::{self, Speed, Target};
use crate::layouts::{self, Layouts};
use crate::player_build::{self, PlayerBuilt, PlayerPlan};
use crate::refusal::Refusal;
use crate::steps::Span;
use crate::symbols;
use crate::tools;
use crate::world::{Instance, World};

pub struct Sources {
    pub options: Options,
    pub metadata: Metadata,
    /// What cargo said. `is_asked_anew`: not at an earlier start.
    asked: Asked,
    is_asked_anew: bool,
    prepared: Prepared,
    pub loaded: Loaded,
    pub player: PlayerBuilt,
    compiled: symbols::Compiled,
    target: Target,
    /// The files edited so far, as they were when they were taken in last.
    digests: FxHashMap<FileId, Digest>,
    /// What is wrong with the way a file is written, by place.
    syntax: FxHashMap<FileId, Vec<(TextRange, Mistake)>>,
    /// Texts nobody has taken in yet. `None`: the file is gone.
    edits: Vec<(PathBuf, Option<String>)>,
    /// A file that source takes in as bytes changed.
    has_new_bytes: bool,
}

/// Functions whose body can't be read as Rust, and why.
pub type Broken = FxHashMap<FnPlace, (Refusal, Mistake)>;

impl Sources {
    /// Loads the project and builds its player. `skipper`: see `skip_checks`.
    /// `texts`: see `Project::open_as_it_was`.
    pub fn open(options: &Options, skipper: Option<&Path>, texts: Option<&LiveTexts>, on_step: OnStep<'_>) -> Result<Sources, String> {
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
                let mut prepared: Prepared = Prepared::make(&metadata, options, skipper, &player, &cargos)?;
                if texts.is_none() {
                    prepared.run_outdated(&metadata)?;
                }
                Ok::<_, String>((player, prepared))
            })();
            (crates.map(|crates| crates.join().expect("asking for the crates does not panic")), built)
        });
        let (player, prepared) = built?;
        if let Some(crates) = crates {
            asked.crates = crates?;
        }
        on_step("reads the source");
        let layouts = Layouts::new(player.program.parent().unwrap_or(&metadata.workspace_root), &player.rustc);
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
        // Nobody asks a test to stop: its player ends.
        let has_stop_checks: bool = options.purpose == Purpose::Run;
        Ok(Sources {
            options: options.clone(),
            metadata,
            asked,
            is_asked_anew,
            prepared,
            loaded,
            player,
            compiled,
            target: Target::host(code::Options { speed: Speed::Best, is_checked: false, has_stop_checks })?,
            digests: FxHashMap::default(),
            syntax: FxHashMap::default(),
            edits: Vec::new(),
            has_new_bytes: false,
        })
    }

    /// Writes down what cargo and rust-analyzer said, for the next start.
    pub fn keep_asked(&mut self) -> Result<(), String> {
        if mem::take(&mut self.is_asked_anew) || self.asked.library_for(&self.player.program).is_empty() {
            self.asked.set_library(self.loaded.library_files(), &self.player.program);
            self.asked.keep(&self.metadata.own_dir(), &self.options)?;
        }
        Ok(())
    }

    /// The project's own source. An error where it is not what is on disk.
    pub fn saved_texts(&self) -> Result<Vec<(String, String)>, String> {
        let live = self.loaded.files.live().map(|(id, path)| (path, db_text(&self.loaded.db, id)));
        live.map(|(path, text)| match files::read_text(path).unwrap_or_default() == text {
            true => Ok((kept::text(path), text.to_string())),
            false => Err(format!("{} is not saved", path.display())),
        })
        .collect()
    }

    /// Tells the build folder what the project uses there. Returns the rest, for
    /// a thread of its own: it deletes what no project uses.
    ///
    /// An error leaves the folder as it is.
    pub fn tidy(&self) -> impl FnOnce() + Send + 'static {
        let said: [PathBuf; 2] = [self.player.messages.clone(), self.player.messages.with_file_name(scripts::SAID)];
        let is_noted: bool = BuildFolder::of_user(&|| ()).is_ok_and(|cargos| cargos.note_uses(&self.player.program, &said).is_ok());
        move || {
            if is_noted && let Ok(cargos) = BuildFolder::of_user(&|| ()) {
                _ = cargos.tidy(SystemTime::now());
            }
        }
    }

    /// Of a function that rustc compiled into the player.
    pub fn symbol(&self, name: &str) -> Option<&str> {
        self.compiled.find(name)
    }

    /// The folders whose files are part of the project's own source, or are
    /// read by its build scripts.
    pub fn watched(&self) -> Vec<PathBuf> {
        let scripts = self.metadata.live_folders.iter().filter_map(|folder| self.prepared.scripts.get(folder)).flat_map(|script| script.watched.clone());
        self.metadata.live_folders.iter().cloned().chain(scripts).collect()
    }

    /// Whether the project's code is made of this file. A page is no such file: a
    /// build script reads it, or the program itself.
    pub fn is_source(&self, file: &Path) -> bool {
        file.extension().is_some_and(|it| it == "rs") || self.loaded.files.find(&self.known_as(file)).is_some()
    }

    /// A file's text, whatever is on disk: an editor has it, or a program
    /// that writes source. A relative path starts at the project's folder.
    pub fn set_text(&mut self, file: &Path, text: String) {
        self.take_edit(self.known_as(file), Some(text));
    }

    /// Notes a text for `take_edits_in`, unless it is what the file says
    /// already: one save can be several events.
    fn take_edit(&mut self, file: PathBuf, text: Option<String>) {
        let files: &Files = &self.loaded.files;
        let known: Option<&str> = match self.edits.iter().rev().find(|(path, _)| *path == file) {
            Some((_, waiting)) => waiting.as_deref(),
            None => files.find(&file).filter(|id| files.has_text(*id)).map(|id| db_text(&self.loaded.db, id)),
        };
        let is_new: bool = known.is_none() && text.is_some();
        // A file that is gone is an empty one to rust-analyzer.
        if is_new || known.unwrap_or_default() != text.as_deref().unwrap_or_default() {
            self.edits.push((file, text));
        }
    }

    /// The path cargo has for a file. An editor may name a folder by a link to
    /// it.
    fn known_as(&self, file: &Path) -> PathBuf {
        let file: PathBuf = self.metadata.folder().join(file);
        if self.loaded.files.find(&file).is_some() {
            return file;
        }
        let folder: Option<PathBuf> = file.parent().and_then(|folder| files::followed(folder).ok());
        folder.zip(file.file_name()).map_or_else(|| file.clone(), |(folder, name)| folder.join(name))
    }

    /// Whether there is something for `take_edits_in` to take in.
    pub fn has_edits(&self) -> bool {
        !self.edits.is_empty() || self.has_new_bytes
    }

    /// Takes in the source that changed on disk while nobody watched it.
    /// Returns what else changed, for `file_changed`.
    pub fn look_again(&mut self) -> Vec<PathBuf> {
        let known: Vec<PathBuf> = self.loaded.files.live().map(|(_, path)| path.to_path_buf()).collect();
        let new: Vec<PathBuf> = self.loaded.live_folders.iter().flat_map(files::list).filter(|path| self.loaded.files.find(path).is_none()).collect();
        for path in known.into_iter().chain(new) {
            let text: Option<String> = files::read_text(&path);
            self.take_edit(path, text);
        }
        let is_outdated = |script: &&Script| script.watched_time() != script.ran_for;
        let for_scripts = self.prepared.scripts.values().filter(is_outdated).filter_map(|script| script.newest_watched().cloned());
        for_scripts.chain(self.asked.changed().map(PathBuf::from)).collect()
    }

    /// A file on disk was written, made or deleted.
    ///
    /// Returns an error when a build script the file is for fails, or when
    /// the project has to be opened again: its `Cargo.toml` changed.
    pub fn file_changed(&mut self, path: &Path) -> Result<(), String> {
        // Cargo and Rinko write there while a program or a test runs.
        let is_known: bool = self.loaded.files.find(path).is_some() || self.loaded.files.takes_in(path);
        if !is_known && files::is_in(path, &self.metadata.target_dir) {
            return Ok(());
        }
        let name = path.file_name().and_then(|name| name.to_str()).unwrap_or_default();
        if matches!(name, "Cargo.toml" | "Cargo.lock") {
            return Err(format!("{name} changed"));
        }
        if self.is_source(path) {
            self.take_edit(path.to_path_buf(), files::read_text(path));
        } else if self.loaded.files.takes_in(path) {
            self.has_new_bytes = true;
        }
        self.run_scripts_for(path)
    }

    /// Runs the build scripts that watch this file, and takes in what they
    /// wrote.
    fn run_scripts_for(&mut self, path: &Path) -> Result<(), String> {
        let mut written: Vec<(PathBuf, String)> = Vec::new();
        let done: Result<(), String> = self.prepared.run_for(path, &self.metadata, &mut written);
        written.into_iter().for_each(|(file, text)| self.take_edit(file, Some(text)));
        done
    }

    /// Gives rust-analyzer the new texts. Returns what they can have changed.
    pub fn take_edits_in(&mut self) -> Redo {
        let Loaded { db, files, .. } = &mut self.loaded;
        let mut change = ChangeWithProcMacros::default();
        let mut redo: Redo = if mem::take(&mut self.has_new_bytes) { Redo::Live } else { Redo::Nothing };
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

        let mut bodies: FxHashSet<FnPlace> = FxHashSet::default();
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
    pub fn broken_functions(&self) -> (Broken, Vec<Mistake>) {
        let db = &self.loaded.db;
        let mut broken: Broken = Broken::default();
        let mut outside: Vec<Mistake> = Vec::new();
        for (id, wrong) in &self.syntax {
            let functions = change::functions(&parsed(db, *id));
            for (range, mistake) in wrong {
                let within = functions.iter().position(|function| function.body().is_some_and(|body| body.syntax().text_range().contains_range(*range)));
                match within.and_then(|at| functions_at(db, *id, &[at]).next()) {
                    Some(function) => _ = broken.entry(function).or_insert_with(|| (Refusal::mistake(mistake.text.clone(), Span::at(range.start().into())), mistake.clone())),
                    None => outside.push(mistake.clone()),
                }
            }
        }
        (broken, outside)
    }

    /// What cargo has in the environment of a program of the project.
    pub fn env_of_program(&self, program: &RootCrate) -> Result<Vec<(String, String)>, String> {
        let mut env: Vec<(String, String)> = self.metadata.package_env(&program.folder)?;
        env.extend(self.prepared.scripts.get(&program.folder).into_iter().flat_map(|script| script.env.clone()));
        if program.kind == Kind::Test {
            env.extend(self.metadata.env_of_tests(&program.folder).into_iter().filter(|(name, _)| name.starts_with("CARGO_BIN_EXE_")));
        }
        Ok(env)
    }

    /// The project's types as its source is now.
    pub fn in_world<'db, T>(&'db self, work: impl FnOnce(&World<'db>) -> T) -> T {
        let db: &'db RootDatabase = &self.loaded.db;
        hir::attach_db(db, || work(&World::new(db, self.loaded.root, self.loaded.live.iter().copied(), &self.compiled)))
    }

    /// `keeps_old`: see `Source`.
    pub fn round(&self, made: &Made, roots: &[Instance<'_>], redo: &Redo, broken: &Broken, keeps_old: bool) -> Round {
        let broken = broken.iter().map(|(place, (why, _))| (*place, why.clone())).collect();
        let source = Source { root: self.loaded.root, live: &self.loaded.live, compiled: &self.compiled, target: &self.target, broken, keeps_old };
        made.round(&self.loaded.db, &source, roots, redo)
    }

    /// What is wrong with the functions that could not be made.
    pub fn mistakes_of(&self, round: &Round) -> Vec<Mistake> {
        mistakes::of_failed(&self.loaded.db, &self.loaded.files, &round.failed)
    }
}

pub fn db_text(db: &RootDatabase, id: FileId) -> &str {
    use base_db::SourceDatabase;
    db.file_text(id).text(db)
}

fn parsed(db: &RootDatabase, id: FileId) -> SourceFile {
    hir::Semantics::new(db).parse_guess_edition(id)
}

/// The functions at these places of `change::functions`.
fn functions_at(db: &RootDatabase, id: FileId, places: &[usize]) -> impl Iterator<Item = FnPlace> {
    let semantics = hir::Semantics::new(db);
    let functions = change::functions(&semantics.parse_guess_edition(id));
    let file: hir_expand::HirFileId = semantics.attach_first_edition(id).into();
    let found: Vec<FnPlace> = places.iter().map(|at| FnPlace::new(file, file.ast_id_map(db).ast_id(&functions[*at]))).collect();
    found.into_iter()
}

/// The player holds everything the project uses but does not own.
pub fn plan_of(metadata: &Metadata) -> Result<PlayerPlan, String> {
    let is_for_tests: bool = metadata.purpose == Purpose::Test;
    let folder: String = match (is_for_tests, metadata.packages.as_slice()) {
        (false, packages) => packages[0].clone(),
        (true, [only]) => format!("{only}-tests"),
        (true, _) => "all-tests".to_string(),
    };
    let run = || metadata.compiled.iter().enumerate().find_map(|(at, package)| Some(format!("d{at}::{}", package.run.as_ref()?)));
    Ok(PlayerPlan {
        dependencies: metadata.compiled.iter().enumerate().map(|(at, package)| package.manifest_line(&format!("d{at}"))).collect(),
        extra_tables: format!("{}\n{}", metadata.extra_tables, player_build::quick_settings(&metadata.quick.for_player)),
        lock: Some(metadata.workspace_root.join("Cargo.lock")).filter(|lock| lock.exists()),
        run: if is_for_tests { None } else { run() },
        has_allocator: is_for_tests,
        name: metadata.programs.first().filter(|_| !is_for_tests).map_or_else(|| folder.clone(), |program| program.name.clone()),
        player_crate_places: metadata.player_crate_places()?,
        folder: metadata.own_dir().join("player").join(folder),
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
