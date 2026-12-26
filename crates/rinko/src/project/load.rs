//! Reads a project into rust-analyzer's database.
//!
//! Follows `load-cargo` of rust-analyzer (MIT or Apache-2.0), but takes only
//! the crates the programs are made of (`crates`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use base_db::{Crate, CrateBuilderId, CrateDisplayName, CrateGraphBuilder, CrateName, CrateOrigin, CrateWorkspaceData, DependencyBuilder, EditionedFileId, Env, ProcMacroLoadingError, SourceDatabase, TargetKind};
use cfg::{CfgAtom, CfgDiff, CfgOptions};
use hir::db::{read_included_files, set_recursion_limit_of_crates};
use hir_expand::proc_macro::ProcMacrosBuilder;
use ide_db::{ChangeWithProcMacros, RootDatabase};
use intern::Symbol;
use proc_macro_api::client::ProcMacroClient;
use rustc_hash::{FxHashMap, FxHashSet};
use salsa::plumbing::ZalsaDatabase as _;
use semver::Version;
use span::Edition;
use triomphe::Arc;
use vfs::FileId;

use super::convert::Taker;
use super::crates::{CrateFacts, Crates, atom_of};
use super::files::{self, Absent, Files, Folder, Known, Texts};
use super::metadata::{Metadata, Purpose};
use super::libraries::Libraries;
use super::scripts::Prepared;
use crate::layouts;
use crate::world::is_tested;

/// Uses all programs with tests: what a player runs beside them.
const ALL_TESTS: &str = include_str!("all_tests.rs");

pub struct Loaded {
    pub db: RootDatabase,
    /// The crate of `layouts::TYPES`, when it was asked for.
    pub layout_types: Option<Crate>,
    pub files: Files,
    /// Where the live crates have their source.
    pub live_folders: Vec<Folder>,
    /// The crate that everything is seen from: the program, or the crate
    /// `all_tests`, which uses all programs.
    pub root: Crate,
    /// Those of `Metadata::programs`, in its order.
    pub programs: Vec<Crate>,
    /// Every crate, in the order of `Crates::all`.
    pub crates: Vec<Crate>,
    /// The crates Rinko makes everything of.
    pub live: Vec<Crate>,
    pub takers: Vec<Taker>,
    pub libraries: Libraries,
    /// Files that live source names and that are not there, by the file that
    /// names them.
    pub absent: FxHashMap<FileId, Vec<Absent>>,
    /// Runs procedural macros as long as it is held.
    pub macros: Option<ProcMacroClient>,
}

/// What is taken over from the last `Loaded`: what is the same stays known.
/// Empty at a start.
#[derive(Default)]
pub struct Before {
    pub db: RootDatabase,
    /// What `db` knows files by.
    pub files: Files,
    /// The program that expands macros. A macro that another one expands is
    /// another macro to `db`.
    pub macros: Option<ProcMacroClient>,
}

/// Puts the crates into the database, in the place of those it has.
///
/// `layout_types`: the file with `layouts::TYPES`, to have them as a crate
/// beside the project's.
pub fn load(before: Before, crates: &Crates, metadata: &Metadata, prepared: &Prepared, layout_types: Option<&Path>, known: &Known<'_>) -> Result<Loaded, String> {
    let Before { mut db, mut files, macros } = before;
    let is_live: Vec<bool> = crates.all.iter().map(|one| metadata.live_folders.contains(&one.folder())).collect();
    // As live ones where they are: `known` has no text for the root of a crate
    // that is new since, and `Sources::look_again` reads only live files.
    let roots: Vec<FileId> = crates.all.iter().zip(&is_live).map(|(one, is_live)| files.add(Path::new(&one.root_file), *is_live)).collect();
    // Not as a live one: those are read again from the disk, where it is not.
    let all_tests: Option<FileId> = (metadata.purpose == Purpose::Test).then(|| files.add(&metadata.rinko_folder().join("all_tests.rs"), false));
    let source = Source { crates, roots, is_live, metadata, prepared, all_tests };
    let folders: Vec<Folder> = source.folders(known.crates);
    // A build script writes source that is not in its crate's folder.
    let env_by_folder: FxHashMap<PathBuf, Env> = crates.all.iter().flat_map(|one| {
        let env: Env = source.env_of(one);
        let out_dir: Option<PathBuf> = env.get("OUT_DIR").map(PathBuf::from);
        [Some(one.folder()), out_dir].into_iter().flatten().map(move |folder| (folder, env.clone()))
    }).collect();
    let Texts { texts, no_texts, absent } = files::read(&folders, known, |path| {
        let found = path.ancestors().find_map(|folder| env_by_folder.get(folder));
        found.cloned().unwrap_or_default()
    });

    files.add_taken_in(&no_texts);

    let macros: Option<ProcMacroClient> = match macros {
        None if !prepared.macros.is_empty() => Some(start_macros(crates)?),
        macros => macros,
    };
    let mut change = ChangeWithProcMacros::default();
    let library: PathBuf = crates.library_source.as_deref().map(PathBuf::from).unwrap_or_default();
    let mut found: Vec<(FileId, String)> = Vec::with_capacity(texts.len());
    for (path, is_live, text) in texts {
        // Only the standard library has any of the places it looks for.
        let readable: Option<String> = path.starts_with(&library).then(|| crate::build::library::readable(&text)).flatten();
        found.push((files.add(&path, is_live), readable.unwrap_or(text)));
    }
    let layout_types: Option<FileId> = layout_types.map(|path| files.add(path, false));
    found.extend(layout_types.map(|id| (id, layouts::TYPES.to_string())));
    found.extend(all_tests.map(|id| (id, ALL_TESTS.to_string())));
    if files.has_new_library() {
        change.set_roots(files.source_roots());
    } else {
        change.set_roots(vec![files.live_root()]);
    }
    for (id, text) in found {
        // To rust-analyzer the same text is a new one too.
        if !files.has_text(id) || **db.file_text(id).text(&db) != *text {
            change.change_file(id, Some(text));
        }
        files.set_has_text(id);
    }
    // One that can't be read at this moment.
    for &root in &source.roots {
        if !files.has_text(root) {
            change.change_file(root, Some(String::new()));
            files.set_has_text(root);
        }
    }
    let (graph, loaded_macros) = source.graph(macros.as_ref(), layout_types);
    change.set_crate_graph(graph);
    change.set_proc_macros(loaded_macros);

    db.enable_proc_attr_macros();
    set_recursion_limit_of_crates(&mut db, true);
    read_included_files(&mut db);
    db.apply_change(change);

    let Found { crates, programs, live, takers } = source.find_in(&db);
    let of_file = |file: FileId| base_db::all_crates(&db).iter().copied().find(|krate| krate.data(&db).root_file_id == file);
    let root: Crate = all_tests.map_or(programs.first().copied(), of_file).ok_or("the project has no program")?;
    let layout_types: Option<Crate> = layout_types.and_then(of_file);
    let live_folders: Vec<Folder> = folders.into_iter().filter(|folder| folder.is_live).collect();
    let mut absent_by: FxHashMap<FileId, Vec<Absent>> = FxHashMap::default();
    for one in absent {
        files.add_awaited(&one);
        absent_by.entry(files.add(&one.by, true)).or_default().push(one);
    }
    let libraries = Libraries::new(crates.iter().copied().zip(source.crates.all.iter().map(CrateFacts::folder)), &prepared.scripts, metadata);
    Ok(Loaded { db, layout_types, files, live_folders, root, programs, crates, live, takers, libraries, absent: absent_by, macros })
}

impl Loaded {
    /// Those that rust-analyzer has asked for so far. Some can come twice.
    pub fn files_read(&self) -> impl Iterator<Item = FileId> {
        let zalsa = self.db.zalsa();
        EditionedFileId::ingredient(zalsa).entries(zalsa).map(|entry| entry.as_struct().file_id(&self.db))
    }

    /// The files of all crates but the live ones that rust-analyzer has asked
    /// for so far.
    pub fn library_files(&self) -> Vec<String> {
        let mut files: Vec<String> = self.files_read().map(|id| self.files.get(id)).filter(|file| !file.is_live).map(|file| file.path.display().to_string()).collect();
        files.sort_unstable();
        files.dedup();
        files
    }
}

/// How many programs run macros at a time. With one, crates that derive much
/// wait for each other: a thousand calls in a TurboDot program.
const MACRO_SERVERS: usize = 4;

fn start_macros(crates: &Crates) -> Result<ProcMacroClient, String> {
    let server: &str = crates.macro_server.as_deref().ok_or("this Rust has no server for procedural macros")?;
    let rust: Option<Version> = Version::parse(&crates.rust).ok();
    ProcMacroClient::spawn(&files::absolute(Path::new(server)), &FxHashMap::<String, Option<String>>::default(), rust.as_ref(), MACRO_SERVERS).map_err(|why| why.to_string())
}

/// The crates, with what is known of their files.
struct Source<'a> {
    crates: &'a Crates,
    /// The file each begins with.
    roots: Vec<FileId>,
    /// Whether Rinko makes everything of it.
    is_live: Vec<bool>,
    metadata: &'a Metadata,
    prepared: &'a Prepared,
    /// The file of the crate `ALL_TESTS`, where there are tests.
    all_tests: Option<FileId>,
}

/// The project's crates in the database.
struct Found {
    crates: Vec<Crate>,
    programs: Vec<Crate>,
    live: Vec<Crate>,
    takers: Vec<Taker>,
}

impl Source<'_> {
    fn env_of(&self, one: &CrateFacts) -> Env {
        let mut env: Env = one.env();
        if let Some(script) = self.prepared.scripts.get(&one.folder()) {
            env.insert("OUT_DIR", script.out_dir.display().to_string());
            env.extend(script.env.iter().cloned());
        }
        env
    }

    /// `known`: the crates whose files rust-analyzer has.
    fn folders(&self, known: Option<&Crates>) -> Vec<Folder> {
        // Of a crate with other features, other files count.
        let known_by_file: FxHashMap<&str, &CrateFacts> = known.iter().flat_map(|known| &known.all).map(|one| (one.root_file.as_str(), one)).collect();
        let is_known = |one: &CrateFacts| known_by_file.get(one.root_file.as_str()).is_some_and(|known| known.cfg == one.cfg);
        let has_library: bool = known.is_some_and(|known| known.library_source == self.crates.library_source);
        let mut folders: Vec<Folder> = Vec::new();
        // The standard library's crates name files of each other.
        folders.extend(self.crates.library_source.iter().map(|path| Folder { path: path.into(), is_live: false, has_any_text: false, is_fixed: true, is_known: has_library }));
        for (one, &is_live) in self.crates.all.iter().zip(&self.is_live).filter(|(one, _)| !one.is_from_rust()) {
            let folder: PathBuf = one.folder();
            let source: PathBuf = Path::new(&one.root_file).parent().map(Path::to_path_buf).unwrap_or_default();
            if let Some(script) = self.prepared.scripts.get(&folder).filter(|script| !script.out_dir.as_os_str().is_empty()) {
                folders.push(Folder { path: script.out_dir.clone(), is_live, has_any_text: true, is_fixed: false, is_known: false });
            }
            let is_fixed: bool = !self.metadata.is_local(&folder);
            folders.push(Folder { path: if is_live || !source.starts_with(&folder) { source } else { folder.clone() }, is_live, has_any_text: false, is_fixed, is_known: is_fixed && is_known(one) });
        }
        // Every file in `tests/` is a crate of its own.
        let mut seen: FxHashSet<PathBuf> = FxHashSet::default();
        folders.retain(|folder| seen.insert(folder.path.clone()));
        folders
    }

    /// The crates as rust-analyzer takes them, and those of Rinko's own: one of
    /// the file `layout_types`, and the one that uses all programs.
    fn graph(&self, server: Option<&ProcMacroClient>, layout_types: Option<FileId>) -> (CrateGraphBuilder, ProcMacrosBuilder) {
        let about = Arc::new(CrateWorkspaceData { target: self.crates.layout(), toolchain: Version::parse(&self.crates.rust).ok() });
        let mut graph = CrateGraphBuilder::default();
        let mut macros = Vec::new();
        let mut ids: BTreeMap<usize, CrateBuilderId> = BTreeMap::new();
        for at in self.with_tests_first() {
            let (one, root): (&CrateFacts, FileId) = (&self.crates.all[at], self.roots[at]);
            let folder: PathBuf = one.folder();
            let cfg: CfgOptions = cfg_of(one, one.is_from_rust(), self.prepared.scripts.get(&folder).map_or(&[], |script| &script.cfgs));
            let id: CrateBuilderId = graph.add_crate_root(root, edition_of(one), one.display_name(), one.version.clone(), cfg, None, self.env_of(one), one.origin(), Vec::new(), one.target_kind(), macro_folder(one), about.clone());
            ids.insert(at, id);
            if one.is_macros() {
                let library = server.zip(self.prepared.macros.get(&folder)).ok_or(ProcMacroLoadingError::FailedToBuild);
                macros.push((id, library.and_then(|(server, path)| load_cargo::load_proc_macro(server, &files::absolute(path), &[]))));
            }
        }
        let ids: Vec<CrateBuilderId> = ids.into_values().collect();
        for (one, &from) in self.crates.all.iter().zip(&ids) {
            for used in &one.uses {
                // Cargo has refused a circle already.
                let _ = graph.add_dep(from, DependencyBuilder::with_prelude(CrateName::normalize_dashes(&used.name), ids[used.which as usize], used.is_prelude, used.is_from_rust));
            }
        }
        if let Some(file) = layout_types {
            self.add_own(file, None, &mut graph, &ids, &about);
        }
        if let Some(all_tests) = self.all_tests.and_then(|file| self.add_own(file, Some("all_tests"), &mut graph, &ids, &about)) {
            self.use_programs(all_tests, &mut graph, &ids);
        }
        (graph, macros.into_iter().collect())
    }

    /// All crates, by their place, each after those it uses, and one with its
    /// tests before the same one as others use it.
    ///
    /// Needed because rust-analyzer asks the first crate that a file is in for what
    /// the file says, and the one that others use has no tests: a mistake in a test
    /// would be told as another one.
    ///
    /// Gotcha: where a crate's tests use another crate that uses it in turn, the one
    /// without tests stays first.
    fn with_tests_first(&self) -> Vec<usize> {
        let all: &[CrateFacts] = &self.crates.all;
        let with_tests: FxHashMap<&str, usize> = all.iter().enumerate().filter(|(_, one)| one.is_test).map(|(at, one)| (one.root_file.as_str(), at)).collect();
        let mut order: Vec<usize> = Vec::new();
        let mut seen: FxHashSet<usize> = FxHashSet::default();
        // Each with whether those before it are in `order` already.
        let mut waiting: Vec<(usize, bool)> = (0..all.len()).rev().map(|at| (at, false)).collect();
        while let Some((at, is_next)) = waiting.pop() {
            if is_next {
                order.push(at);
            } else if seen.insert(at) {
                waiting.push((at, true));
                waiting.extend(all[at].uses.iter().rev().map(|used| (used.which as usize, false)));
                waiting.extend(with_tests.get(all[at].root_file.as_str()).map(|at| (*at, false)));
            }
        }
        order
    }

    /// Adds a crate of Rinko's own, which uses the standard library alone.
    /// `None`: there is no program to see which one that is.
    fn add_own(&self, file: FileId, name: Option<&str>, graph: &mut CrateGraphBuilder, ids: &[CrateBuilderId], about: &Arc<CrateWorkspaceData>) -> Option<CrateBuilderId> {
        let program: &CrateFacts = self.crates.all.first()?;
        let mut cfg: CfgOptions = cfg_of(program, false, &[]);
        cfg.apply_diff(CfgDiff::new(Vec::new(), vec![CfgAtom::Flag(Symbol::intern("test"))]));
        let origin = CrateOrigin::Local { repo: None, name: None };
        let name = name.map(|name| CrateDisplayName::from(CrateName::normalize_dashes(name)));
        let own: CrateBuilderId = graph.add_crate_root(file, Edition::Edition2024, name, None, cfg, None, Env::default(), origin, Vec::new(), TargetKind::Lib { is_proc_macro: false }, macro_folder(program), about.clone());
        for used in program.uses.iter().filter(|used| used.is_from_rust) {
            let _ = graph.add_dep(own, DependencyBuilder::with_prelude(CrateName::normalize_dashes(&used.name), ids[used.which as usize], used.is_prelude, true));
        }
        Some(own)
    }

    /// Has the crate `all_tests` use every program.
    ///
    /// Needed because a trait's implementations are looked up as one crate
    /// sees them, and no program sees those of another.
    fn use_programs(&self, all_tests: CrateBuilderId, graph: &mut CrateGraphBuilder, ids: &[CrateBuilderId]) {
        // Several can start in one file.
        let mut seen: FxHashSet<u32> = FxHashSet::default();
        for &at in self.crates.programs.iter().filter(|at| seen.insert(**at)) {
            let _ = graph.add_dep(all_tests, DependencyBuilder::with_prelude(CrateName::normalize_dashes(&format!("p{at}")), ids[at as usize], false, false));
        }
    }

    fn find_in(&self, db: &RootDatabase) -> Found {
        let all = base_db::all_crates(db);
        let find = |at: usize| {
            let one: &CrateFacts = &self.crates.all[at];
            let is_it = |krate: Crate| krate.data(db).root_file_id == self.roots[at] && krate.data(db).target_kind == one.target_kind() && is_tested(db, krate) == one.is_test;
            all.iter().copied().find(|krate| is_it(*krate)).expect("each crate given to the database is in it")
        };
        let crates: Vec<Crate> = (0..self.crates.all.len()).map(find).collect();
        let mut found = Found { programs: self.crates.programs.iter().map(|at| crates[*at as usize]).collect(), live: Vec::new(), takers: Vec::new(), crates };
        for ((one, &krate), &is_live) in self.crates.all.iter().zip(&found.crates).zip(&self.is_live) {
            if is_live {
                found.live.push(krate);
            }
            // One that went live holds the program's values too.
            found.takers.extend(self.metadata.convert_of(&one.folder()).map(|convert| Taker { krate, convert: convert.to_string() }));
        }
        found
    }
}

fn edition_of(one: &CrateFacts) -> Edition {
    one.edition.parse().unwrap_or(Edition::CURRENT)
}

fn macro_folder(one: &CrateFacts) -> Arc<paths::AbsPathBuf> {
    Arc::new(files::absolute(Path::new(&one.folder_of_macros)))
}

/// `#[cfg(…)]` as rustc has it for this crate: a debug build, but for `std`,
/// which comes built as a release.
fn cfg_of(one: &CrateFacts, is_from_rust: bool, from_script: &[String]) -> CfgOptions {
    let flag = |name: &str| CfgAtom::Flag(Symbol::intern(name));
    // rust-analyzer adds both: `miri` makes `std` easier for it to run.
    let mut off: Vec<CfgAtom> = vec![flag("rust_analyzer"), flag("miri")];
    let mut on: Vec<CfgAtom> = from_script.iter().map(|words| atom_of(words)).collect();
    // rust-analyzer has it the other way round.
    let to: &mut Vec<CfgAtom> = if is_from_rust { &mut off } else { &mut on };
    to.push(flag("debug_assertions"));
    let mut cfg: CfgOptions = one.cfg();
    cfg.apply_diff(CfgDiff::new(on, off));
    cfg
}
