//! A project's source as it is now, and what was built to run it.

use std::borrow::Cow;
use std::collections::BTreeSet;
use std::mem;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use base_db::{Crate, EditionedFileId};
use hir_def::nameres::crate_def_map;
use hir_def::{DefWithBodyId, Lookup};
use hir_expand::ErasedAstId;
use ide_db::RootDatabase;
use rayon::prelude::*;
use rustc_hash::{FxHashMap, FxHashSet};
use salsa::Database as _;
use syntax::ast::AstNode;
use syntax::{SourceFile, TextRange};
use vfs::FileId;

use super::{OnStep, Opening};
use super::again::CratesState;
use super::answers::Answers;
use super::change::{self, Digest, Parts};
use super::crates_built::CratesBuilt;
use super::failed::Failed;
use super::graph::PLAYER_CRATE;
use super::files::{self, Files, Known, LiveTexts};
use super::kept::{self, Times};
use super::load::{self, Before, Loaded};
use super::made::Made;
use super::metadata::{Metadata, Options, Purpose};
use super::mistakes::{self, Mistake};
use super::left_out::LeftOut;
use super::prime;
use super::reach::{Places, Searched};
use super::redo::Redo;
use super::round::{Round, Source};
use super::scripts::{self, Prepared};
use super::targets::{Kind, RootCrate};
use crate::code::{self, Target};
use crate::layouts::{self, Layouts};
use crate::player_build::{self, PlayerBuilt, PlayerPlan};
use crate::refusal::Refusal;
use crate::steps::Span;
use crate::symbols;
use crate::world::{Instance, World, is_tested};

pub struct Sources {
    pub options: Options,
    pub metadata: Metadata,
    /// What cargo said. `are_answers_new`: not at an earlier start.
    pub(super) answers: Answers,
    pub(super) are_answers_new: bool,
    pub(super) crates: CratesState,
    pub(super) left_out: LeftOut,
    pub(super) prepared: Prepared,
    pub loaded: Loaded,
    pub player: PlayerBuilt,
    pub(super) compiled: symbols::Compiled,
    target: Target,
    /// The files edited so far, as they were when they were taken in last.
    pub(super) digests: FxHashMap<FileId, Digest>,
    /// What of the others a search has to read.
    pub(super) searched: Searched,
    /// Whether there can be other tests since `find_tests`, or the same in other
    /// lines.
    pub(super) has_other_tests: bool,
    /// What is wrong with the way a file is written, by place.
    pub(super) syntax: FxHashMap<FileId, Vec<(TextRange, Mistake)>>,
    /// What is wrong beside the code: with the crates, a build script, a file
    /// that can't be read. By the file it is about.
    pub(super) wrong: FxHashMap<PathBuf, Vec<Mistake>>,
    /// Whether that is something else than at the last `take_edits_in`.
    pub(super) has_other_wrong: bool,
    /// Texts nobody has taken in yet. `None`: the file is gone.
    pub(super) edits: Vec<(PathBuf, Option<String>)>,
    /// Files of `include_bytes!`, by `files::key`, that are others now than when
    /// code was made of them.
    pub(super) new_bytes: Vec<String>,
    /// Whether a build script can have compiled other C code since the last
    /// `take_edits_in`.
    pub(super) has_new_c_code: bool,
    /// The crates changed, on which all code can depend.
    pub(super) reaches_all: bool,
}

/// With up to so many source files of its own, a project keeps the syntax trees
/// of all that was read until its first code is made: that takes half the time
/// with them. Their memory is Rinko's from then on: 70 MB for a project of 266
/// functions, but 1 GB for one of 14,000, all day for 3 s at the start.
const FILES_OF_A_SMALL_PROJECT: usize = 100;

/// Functions whose body can't be read as Rust, and why.
pub type Broken = FxHashMap<ErasedAstId, (Refusal, Mistake)>;

impl Sources {
    /// Loads the project and builds its player. `skipper`: see `skip_checks`.
    /// `texts`: see `Project::open_as_it_was`.
    pub fn open(options: &Options, skipper: Option<&Path>, texts: Option<&LiveTexts>, on_step: OnStep<'_>) -> Result<Sources, String> {
        // What the program was made of comes first: then the scripts run again for
        // it.
        let built = CratesBuilt::make(options, skipper, texts.is_none(), on_step)?;
        let crates = CratesState::new(&built.player, &built.prepared, &built.metadata);
        let CratesBuilt { answers, are_answers_new, metadata, player, prepared } = built;
        on_step(Opening::Step("reading your app's source"));
        let layouts = Layouts::new(player.folder(), &player.rustc);
        let layout_types: Option<PathBuf> = layouts.ask()?;
        let places: Option<Vec<u32>> = texts.and_then(|_| answers.needed_for(&player.program)).map(<[u32]>::to_vec);
        let crates_read = answers.crates.only(places.as_deref());
        let (loaded, from_rustc) = std::thread::scope(|scope| {
            let from_rustc = scope.spawn(|| layout_types.as_deref().map(layouts::ask_rustc).transpose());
            let known = Known { live: texts, has_new_live: false, library: answers.library_for(&player.program), crates: None };
            (load::load(Before::default(), &crates_read, &metadata, &prepared, layout_types.as_deref(), &known), from_rustc.join().expect("asking rustc does not panic"))
        });
        let (mut loaded, from_rustc): (Loaded, Option<String>) = (loaded?, from_rustc?);
        prime::prime(&loaded.db, &base_db::all_crates(&loaded.db), false);
        let syntax = wrong_in_syntax(&loaded);
        // The syntax trees of all that was read. rust-analyzer makes one again
        // when it needs it, but drops none before something changes.
        if loaded.files.live().count() > FILES_OF_A_SMALL_PROJECT {
            loaded.db.trigger_lru_eviction();
        }
        let compiled = symbols::Compiled::read(&player.names).map_err(|why| format!("{}: {why}", player.names.display()))?;
        if let (Some(types), Some(from_rustc)) = (loaded.layout_types, &from_rustc) {
            layouts.compare(&loaded.db, types, &compiled, from_rustc)?;
        }
        let left_out = LeftOut::new(&answers.crates, places, &loaded, options.purpose == Purpose::Run);
        // Nobody asks a test to stop: its player ends.
        let has_stop_checks: bool = options.purpose == Purpose::Run;
        Ok(Sources {
            options: options.clone(),
            metadata,
            answers,
            are_answers_new,
            crates,
            left_out,
            prepared,
            loaded,
            player,
            compiled,
            target: Target::host(code::Options { is_checked: false, has_stop_checks })?,
            digests: FxHashMap::default(),
            searched: Searched::default(),
            has_other_tests: false,
            syntax,
            wrong: FxHashMap::default(),
            has_other_wrong: false,
            edits: Vec::new(),
            new_bytes: Vec::new(),
            has_new_c_code: false,
            reaches_all: false,
        })
    }

    /// Writes down what cargo and rust-analyzer said, for the next start.
    pub fn keep_answers(&mut self) -> Result<(), String> {
        // A part of the crates has a part of the files.
        let lacks_files: bool = !self.has_left_out() && self.answers.library_for(&self.player.program).is_empty();
        let is_new: bool = mem::take(&mut self.are_answers_new) || lacks_files;
        if is_new && !self.has_left_out() {
            self.answers.set_library(self.loaded.library_files(), &self.player.program);
        }
        if is_new { self.answers.keep(&self.metadata.rinko_folder(), &self.options) } else { Ok(()) }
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

    /// What the program is made of beside the project's own source: files whose
    /// bytes it takes in, what its build scripts read, what says which crates
    /// there are, and the source of those that Rinko makes no code of.
    pub fn times_beside_source(&self) -> Times {
        let live = &self.metadata.live_folders;
        let scripts = live.iter().map(|folder| folder.join("build.rs"));
        let read_by_scripts = live.iter().filter_map(|folder| self.prepared.scripts.get(folder)).flat_map(|script| script.watched.iter().cloned());
        let named = self.loaded.files.without_text().map(Path::to_path_buf);
        kept::times_of(scripts.chain(read_by_scripts).chain(named).chain(self.answers.decided_by()).chain(self.crates.named()))
    }

    /// Tells the build folder what the project uses there. Returns the rest, for
    /// a thread of its own: it deletes what no project uses.
    ///
    /// An error leaves the folder as it is.
    pub fn tidy(&self) -> impl FnOnce() + Send + 'static {
        let said: [PathBuf; 2] = [self.player.messages.clone(), self.player.messages.with_file_name(scripts::SAID)];
        let options: Options = self.options.clone();
        let is_noted: bool = options.build_folder(&|_| ()).is_ok_and(|build_folder| build_folder.note_uses(&self.player.program, &said).is_ok());
        move || {
            if is_noted && let Ok(build_folder) = options.build_folder(&|_| ()) {
                _ = build_folder.tidy(SystemTime::now());
            }
        }
    }

    /// Of a function that rustc compiled into the player.
    pub fn symbol(&self, name: &str) -> Option<&str> {
        self.compiled.find(name)
    }

    /// The folders and files whose changes count for the project, and whether
    /// those of everything in them do. Edits can add some.
    pub fn watched(&self) -> Vec<(PathBuf, bool)> {
        let live = &self.metadata.live_folders;
        let scripts = live.iter().filter_map(|folder| self.prepared.scripts.get(folder)).flat_map(|script| script.watched.clone());
        // What a build script wrote is read when it has run.
        let is_written = |path: &Path| self.prepared.scripts.values().any(|script| files::is_in(path, &script.out_dir));
        let named = self.loaded.files.live().map(|(_, file)| file).chain(self.loaded.files.without_text()).filter(|file| !is_written(file));
        let mut folders: Vec<&Path> = named.filter_map(Path::parent).collect::<FxHashSet<&Path>>().into_iter().collect();
        folders.sort_unstable();
        let more = folders.into_iter().map(|folder| (folder.to_path_buf(), false)).chain(scripts.map(|path| (path, true))).chain(self.watched_for_crates());
        let mut watched: Vec<(PathBuf, bool)> = live.iter().map(|folder| (folder.clone(), true)).collect();
        for (path, is_whole) in more {
            if !watched.iter().any(|(other, has_all)| if *has_all { files::is_in(&path, other) } else { !is_whole && files::key(&path) == files::key(other) }) {
                watched.push((path, is_whole));
            }
        }
        watched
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
    pub(super) fn take_edit(&mut self, file: PathBuf, text: Option<String>) {
        let files: &Files = &self.loaded.files;
        let known: Option<&str> = match self.edits.iter().rev().find(|(path, _)| *path == file) {
            Some((_, waiting)) => waiting.as_deref(),
            None => files.find(&file).filter(|id| !files.is_gone(*id)).map(|id| db_text(&self.loaded.db, id)),
        };
        if known != text.as_deref() {
            self.edits.push((file, text));
        }
    }

    /// Notes what is wrong with a file beside the code, or nothing any more.
    pub(super) fn take_wrong(&mut self, file: &Path, mistakes: Vec<Mistake>) {
        let before: Option<Vec<Mistake>> = self.wrong.get(file).cloned();
        self.has_other_wrong |= before.unwrap_or_default() != mistakes;
        match mistakes.is_empty() {
            true => _ = self.wrong.remove(file),
            false => _ = self.wrong.insert(file.to_path_buf(), mistakes),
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
        !self.edits.is_empty() || !self.new_bytes.is_empty() || self.has_new_c_code || self.reaches_all || self.has_other_wrong
    }

    /// Whether an edit is of Rust that a person wrote. What a build script writes
    /// comes from something else: a page.
    pub fn has_edited_rust(&self) -> bool {
        let is_written = |path: &Path| self.prepared.scripts.values().any(|script| files::is_in(path, &script.out_dir));
        self.edits.iter().any(|(path, _)| path.extension().is_some_and(|it| it == "rs") && !is_written(path))
    }

    /// Functions whose body can't be read as Rust, and the mistakes outside
    /// of any function's body.
    pub fn broken_functions(&self) -> (Broken, Vec<Mistake>) {
        let Loaded { db, files, live, absent, .. } = &self.loaded;
        let mut broken: Broken = Broken::default();
        // Of several in one function the first counts.
        let mut add = |(places, span): (Vec<ErasedAstId>, Span), mistake: &Mistake| {
            for place in places {
                broken.entry(place).or_insert_with(|| (Refusal::mistake(mistake.text.clone(), span), mistake.clone()));
            }
        };
        let mut outside: Vec<Mistake> = Vec::new();
        for (id, wrong) in &self.syntax {
            for (range, mistake) in wrong {
                match function_at(db, live, *id, *range) {
                    Some(function) => add(function, mistake),
                    None => outside.push(mistake.clone()),
                }
            }
        }
        for (id, absent) in absent {
            for (range, mistake) in absent.iter().filter_map(|one| mistakes::of_absent(db, files, *id, one)) {
                if let Some(function) = function_at(db, live, *id, range) {
                    add(function, &mistake);
                }
            }
        }
        (broken, outside)
    }

    /// What is wrong beside functions: with the crates, a build script, a module
    /// without a file, a file that is named outside of a function and is not
    /// there. `has_failed`: code does not compile, so also names that lead
    /// nowhere, which can be why.
    fn mistakes_beside(&self, has_failed: bool) -> Vec<Mistake> {
        let Loaded { db, files, live, absent, .. } = &self.loaded;
        let mut mistakes: Vec<Mistake> = self.wrong.values().flatten().cloned().collect();
        mistakes.extend(mistakes::of_modules(db, files, live, has_failed));
        for (id, absent) in absent {
            let found = absent.iter().filter_map(|one| mistakes::of_absent(db, files, *id, one));
            mistakes.extend(found.filter(|(range, _)| function_at(db, live, *id, *range).is_none()).map(|(_, mistake)| mistake));
        }
        mistakes
    }

    /// All mistakes, when those `outside` of functions keep everything else from
    /// being looked at.
    pub fn mistakes_before(&self, outside: Vec<Mistake>, broken: Broken) -> Vec<Mistake> {
        mistakes::in_order(outside.into_iter().chain(broken.into_values().map(|(_, mistake)| mistake)).chain(self.mistakes_beside(false)).collect())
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
        let source = Source { root: self.loaded.root, live: &self.loaded.live, compiled: &self.compiled, target: &self.target, libraries: &self.loaded.libraries, broken, keeps_old, known_use: self.left_out.known_use() };
        made.round(&self.loaded.db, &source, roots, redo)
    }

    /// Whether a crate runs the program frame by frame, and holds its values
    /// meanwhile. Also when that crate was left out.
    pub fn has_window(&self) -> bool {
        self.answers.crates.all.iter().any(|one| self.metadata.convert_of(&one.folder()).is_some())
    }

    /// These, and what the code lacks that runs now: values, C libraries, and what a
    /// linker does.
    pub fn with_gaps(&self, mut mistakes: Vec<Mistake>, made: &Made) -> Vec<Mistake> {
        mistakes.extend(mistakes::of_gaps(&self.loaded.db, &self.loaded.files, made.gaps()));
        let of_sections = |world: &World<'_>| made.programs().into_iter().flat_map(|program| mistakes::of_sections(&self.loaded.db, &self.loaded.files, world, program)).collect::<Vec<Mistake>>();
        mistakes.extend(self.in_world(of_sections));
        mistakes.extend(made.lacks().map(|lack| mistakes::of_lack(&self.loaded.db, &self.loaded.files, lack)));
        mistakes::in_order(mistakes)
    }

    /// All mistakes that keep code from running. `outside`, `broken`: see
    /// `broken_functions`. `failed`: what could not be made.
    pub fn mistakes_of(&self, outside: Vec<Mistake>, broken: &Broken, failed: &[&Failed]) -> Vec<Mistake> {
        let db = &self.loaded.db;
        let place = |failed: &Failed| match failed.place {
            Some(DefWithBodyId::FunctionId(id)) if failed.is_live => Some(id.lookup(db).id.map(|id| id.erase())),
            _ => None,
        };
        let (of_broken, failed): (Vec<&Failed>, Vec<&Failed>) = failed.iter().partition(|failed| place(failed).is_some_and(|place| broken.contains_key(&place)));
        let mut mistakes: Vec<Mistake> = outside;
        mistakes.extend(self.mistakes_beside(!failed.is_empty()));
        for (at, (_, mistake)) in broken {
            let function: Option<String> = of_broken.iter().find(|failed| place(failed) == Some(*at)).map(|failed| failed.name.clone());
            mistakes.push(Mistake { function, ..mistake.clone() });
        }
        // A `static` with the bytes of a file that is not there: told already, at the
        // name of the file.
        let is_told = |one: &Mistake| mistakes.iter().any(|told| told.text == one.text);
        let of_failed: Vec<Mistake> = mistakes::of_failed(db, &self.loaded.files, &self.loaded.live, &failed).into_iter().filter(|one| !is_told(one)).collect();
        mistakes.extend(of_failed);
        mistakes::in_order(mistakes)
    }
}

pub fn db_text(db: &RootDatabase, id: FileId) -> &str {
    use base_db::SourceDatabase;
    db.file_text(id).text(db)
}

/// The mistakes that keep text from being read as Rust, in all of the project's
/// modules.
///
/// Needed as the project is read: rust-analyzer reads on after such a mistake, so a
/// line without its `;` would run, and cargo would not build it.
pub(super) fn wrong_in_syntax(loaded: &Loaded) -> FxHashMap<FileId, Vec<(TextRange, Mistake)>> {
    let Loaded { db, files, live, .. } = loaded;
    let modules: FxHashSet<EditionedFileId> = live.iter().flat_map(|krate| crate_def_map(db, *krate).modules()).filter_map(|(_, module)| module.origin.file_id()).collect();
    let is_wrong = |db: &mut RootDatabase, file: EditionedFileId| file.parse_errors(db).is_some().then(|| file.file_id(db));
    let wrong: Vec<FileId> = modules.into_par_iter().map_with(db.clone(), is_wrong).flatten().collect();
    wrong.into_iter().map(|id| (id, mistakes::in_syntax(db, files, id))).collect()
}

/// The function with `range` in its body: where rust-analyzer has it, and how
/// far `range` is from its start.
fn function_at(db: &RootDatabase, live: &[Crate], id: FileId, range: TextRange) -> Option<(Vec<ErasedAstId>, Span)> {
    let places = Places::of(db, live, id);
    let functions = Parts::of(&places.tree).functions;
    let function = functions.iter().find(|function| function.body().is_some_and(|body| body.syntax().text_range().contains_range(range)))?;
    Some((places.all(function).collect(), Span::at((range.start() - function.syntax().text_range().start()).into())))
}

pub fn parsed(db: &RootDatabase, id: FileId) -> SourceFile {
    hir::Semantics::new(db).parse_guess_edition(id)
}

/// What no program has of a file: what is there for tests, where none of the project's
/// crates is built with its tests.
pub fn places_of_tests(db: &RootDatabase, live: &[Crate], id: FileId) -> Vec<TextRange> {
    let has_tests: bool = live.iter().any(|krate| is_tested(db, *krate));
    if has_tests { Vec::new() } else { change::places_of_tests(&parsed(db, id), db_text(db, id)) }
}

/// A file as the program has it: with spaces in the place of `places_of_tests`.
/// rust-analyzer calls each item in it what it calls the one in `parsed`, but knows none
/// of its nodes.
pub fn parsed_in_program(db: &RootDatabase, live: &[Crate], id: FileId) -> SourceFile {
    change::without(parsed(db, id), &places_of_tests(db, live, id))
}

/// Its text.
pub fn text_in_program<'db>(db: &'db RootDatabase, live: &[Crate], id: FileId) -> Cow<'db, str> {
    let mut text: Cow<'db, str> = db_text(db, id).into();
    for place in places_of_tests(db, live, id) {
        text.to_mut().replace_range(Range::<usize>::from(place), &" ".repeat(place.len().into()));
    }
    text
}

/// The player holds everything the project uses but does not own.
pub fn plan_of(metadata: &Metadata) -> Result<PlayerPlan, String> {
    let is_for_tests: bool = metadata.purpose == Purpose::Test;
    // The player names `rinko-player` itself, and cargo refuses a crate with two
    // names.
    let (of_player, others): (Vec<_>, Vec<_>) = metadata.compiled.iter().enumerate().partition(|(_, package)| package.package == PLAYER_CRATE);
    let features: BTreeSet<String> = of_player.into_iter().flat_map(|(_, package)| package.features.iter().cloned()).collect();
    let run = || metadata.compiled.iter().enumerate().find_map(|(at, package)| Some(format!("d{at}::{}", package.run.as_ref()?)));
    Ok(PlayerPlan {
        dependencies: others.into_iter().map(|(at, package)| package.manifest_line(&format!("d{at}"))).collect(),
        extra_tables: format!("{}\n{}", metadata.extra_tables, player_build::quick_settings(&metadata.quick.for_player)),
        lock: Some(metadata.workspace_root.join("Cargo.lock")).filter(|lock| lock.exists()),
        not_in_it: metadata.live_packages(),
        run: if is_for_tests { None } else { run() },
        has_allocator: is_for_tests,
        player_crate_places: metadata.player_crate_places()?,
        player_crate_features: features.into_iter().collect(),
        program: metadata.player_program(),
        folder: metadata.player_folder(),
    })
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::super::crates::Crates;
    use super::super::manifest::cargo_args_of;
    use super::*;
    use crate::tools;

    /// Has cargo read the player's `Cargo.toml` of this project, and builds nothing.
    /// Returns the features of `rinko-player` in it.
    ///
    /// `name`: of a folder that no other call has, for tests run at once.
    fn check_player_of(name: &str, options: &Options) -> Value {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-player-of-{name}-{}", std::process::id()));
        let plan = PlayerPlan { folder: folder.join("player"), ..plan_of(&Metadata::read(options).unwrap()).unwrap() };
        player_build::write_crate(&plan, &folder.join("rinko-player")).unwrap();
        let said: String = tools::output_of(tools::cargo("metadata", &plan.folder).args(["--format-version", "1"])).unwrap();
        std::fs::remove_dir_all(&folder).unwrap();
        let said: Value = serde_json::from_str(&said).unwrap();
        let all = |list: &'static str| said.pointer(list).unwrap().as_array().unwrap().iter();
        let named: Vec<&Value> = all("/packages").filter(|package| package["name"] == "rinko-player").map(|package| &package["id"]).collect();
        assert_eq!(named.len(), 1, "{named:?}");
        all("/resolve/nodes").find(|node| node["id"] == *named[0]).unwrap()["features"].clone()
    }

    /// Red when Storvald can't run live, or its tests can't, because cargo refuses
    /// the player. With Rinko in it, Storvald names `rinko-player` too.
    #[test]
    fn cargo_takes_the_player_of_storvald() {
        let storvald: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).with_file_name("storvald");
        check_player_of("storvald", &Options { program: Some("storvald".to_string()), cargo_args: cargo_args_of(&storvald), ..Options::of_test(&storvald) });
        let features: Value = check_player_of("storvald-tests", &Options { purpose: Purpose::Test, ..Options::of_test(&storvald) });
        assert_eq!(features, json!(["source"]), "what Rinko wants of it");
    }

    /// Red when the player's `Cargo.toml` has a line for each name: cargo refuses
    /// that.
    #[test]
    fn two_crates_of_a_project_call_a_dependency_by_two_names() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-two-names-{}", std::process::id()));
        let package = |name: &str, more: &str| format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{more}\n");
        let files = [("Cargo.toml", "[workspace]\n".to_string() + &package("app", "rules = { path = \"rules\" }\nrustc-hash = \"2\"")), ("src/main.rs", "fn main() {}\n".to_string()), ("rules/Cargo.toml", package("rules", "hash = { package = \"rustc-hash\", version = \"2\" }")), ("rules/src/lib.rs", String::new())];
        for (file, text) in files {
            let file: PathBuf = folder.join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        check_player_of("two-names", &Options::of_test(&folder));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// With this rustc, and with one that puts some things elsewhere.
    #[test]
    fn a_rust_with_other_layouts_is_noticed() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-layouts-{}", std::process::id()));
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("Cargo.toml"), "[workspace]\n[package]\nname = \"layouts\"\nversion = \"0.1.0\"\nedition = \"2024\"\n").unwrap();
        std::fs::write(folder.join("src/main.rs"), "fn main() {}\n").unwrap();
        let options = Options::of_test(&folder);
        let (metadata, crates) = Crates::read(&options).unwrap();
        let player: PlayerBuilt = player_build::build(&plan_of(&metadata).unwrap(), &options.build_folder(&|_| ()).unwrap()).unwrap();
        let layouts = Layouts::new(&folder, &player.rustc);
        let types: PathBuf = layouts.ask().unwrap().unwrap();
        let from_rustc: String = layouts::ask_rustc(&types).unwrap();
        let loaded: Loaded = load::load(Before::default(), &crates, &metadata, &Prepared::default(), Some(&types), &Known::default()).unwrap();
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
            assert!(why.contains(" doesn't support Rust 1.") && why.lines().count() > 1, "{why}");
            assert!(layouts.ask().unwrap().is_some(), "asks again after `{new}`");
        }
        compare(&from_rustc).unwrap();
        assert_eq!(layouts.ask().unwrap(), None);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
