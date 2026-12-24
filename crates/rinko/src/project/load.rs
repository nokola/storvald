//! Reads a project into rust-analyzer's database.
//!
//! Follows `load-cargo` of rust-analyzer (MIT or Apache-2.0), but takes only
//! the crates the programs are made of (`crates`).

use std::path::{Path, PathBuf};

use base_db::{Crate, CrateBuilderId, CrateDisplayName, CrateGraphBuilder, CrateName, CrateOrigin, CrateWorkspaceData, DependencyBuilder, EditionedFileId, Env, ProcMacroLoadingError, SourceDatabase, TargetKind};
use cfg::{CfgAtom, CfgDiff, CfgOptions};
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
use super::files::{self, Files, Folder, Known, Texts};
use super::metadata::{Metadata, Purpose};
use super::scripts::Prepared;
use crate::layouts;
use crate::world::is_tested;

pub struct Loaded {
    pub db: RootDatabase,
    /// The crate of `layouts::TYPES`, when it was asked for.
    pub layout_types: Option<Crate>,
    pub files: Files,
    /// Where the live crates have their source.
    pub live_folders: Vec<Folder>,
    /// The crate that everything is seen from: the program, or an empty crate
    /// that uses all programs.
    pub root: Crate,
    /// Those of `Metadata::programs`, in its order.
    pub programs: Vec<Crate>,
    /// The crates Rinko makes everything of.
    pub live: Vec<Crate>,
    pub takers: Vec<Taker>,
    /// Runs procedural macros as long as it is held.
    _macros: Option<ProcMacroClient>,
}

/// Puts the crates into `db`, in the place of those it has. `files`: what it
/// knows files by. Both are empty at a start; later they are those of the last
/// `Loaded`, and what is the same stays known.
///
/// `layout_types`: the file with `layouts::TYPES`, to have them as a crate
/// beside the project's.
pub fn load(mut db: RootDatabase, mut files: Files, crates: &Crates, metadata: &Metadata, prepared: &Prepared, layout_types: Option<&Path>, known: &Known<'_>) -> Result<Loaded, String> {
    let roots: Vec<FileId> = crates.all.iter().map(|one| files.add(Path::new(&one.root_file), false)).collect();
    let empty: Option<FileId> = (metadata.purpose == Purpose::Test).then(|| files.add(&metadata.own_dir().join("all_tests.rs"), true));
    let source = Source { crates, roots, is_live: crates.all.iter().map(|one| metadata.uses.contains_key(&one.folder())).collect(), metadata, prepared, empty };
    let folders: Vec<Folder> = source.folders();
    let env_by_folder: FxHashMap<PathBuf, Env> = crates.all.iter().map(|one| (one.folder(), source.env_of(one))).collect();
    let Texts { texts, no_texts } = files::read(&folders, known, |path| {
        let found = path.ancestors().find_map(|folder| env_by_folder.get(folder));
        found.cloned().unwrap_or_default()
    });

    files.add_taken_in(&no_texts);

    let macros: Option<ProcMacroClient> = match prepared.macros.is_empty() {
        true => None,
        false => Some(start_macros(crates)?),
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
    found.extend(empty.map(|id| (id, String::new())));
    change.set_roots(files.source_roots());
    for (id, text) in found {
        // To rust-analyzer the same text is a new one too.
        if !files.has_text(id) || **db.file_text(id).text(&db) != *text {
            change.change_file(id, Some(text));
            files.set_has_text(id);
        }
    }
    let (graph, loaded_macros) = source.graph(macros.as_ref(), layout_types);
    change.set_crate_graph(graph);
    change.set_proc_macros(loaded_macros);

    db.enable_proc_attr_macros();
    db.apply_change(change);

    let Found { programs, live, takers } = source.find_in(&db);
    let of_file = |file: FileId| base_db::all_crates(&db).iter().copied().find(|krate| krate.data(&db).root_file_id == file);
    let root: Crate = empty.map_or(programs.first().copied(), of_file).ok_or("the project has no program")?;
    let layout_types: Option<Crate> = layout_types.and_then(of_file);
    let live_folders: Vec<Folder> = folders.into_iter().filter(|folder| folder.is_live).collect();
    Ok(Loaded { db, layout_types, files, live_folders, root, programs, live, takers, _macros: macros })
}

impl Loaded {
    /// The files of all crates but the live ones that rust-analyzer has asked
    /// for so far.
    pub fn library_files(&self) -> Vec<String> {
        let zalsa = self.db.zalsa();
        let asked = EditionedFileId::ingredient(zalsa).entries(zalsa).map(|entry| entry.as_struct().file_id(&self.db));
        let mut files: Vec<String> = asked.map(|id| self.files.get(id)).filter(|file| !file.is_live).map(|file| file.path.display().to_string()).collect();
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
    /// The file of the crate that uses all programs, where there is one.
    empty: Option<FileId>,
}

/// The project's crates in the database.
struct Found {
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

    fn folders(&self) -> Vec<Folder> {
        let mut folders: Vec<Folder> = Vec::new();
        // The standard library's crates name files of each other.
        folders.extend(self.crates.library_source.iter().map(|path| Folder { path: path.into(), is_live: false, has_any_text: false, is_fixed: true }));
        for (one, &is_live) in self.crates.all.iter().zip(&self.is_live).filter(|(one, _)| !one.is_from_rust()) {
            let folder: PathBuf = one.folder();
            let source: PathBuf = Path::new(&one.root_file).parent().map(Path::to_path_buf).unwrap_or_default();
            if let Some(script) = self.prepared.scripts.get(&folder).filter(|script| !script.out_dir.as_os_str().is_empty()) {
                folders.push(Folder { path: script.out_dir.clone(), is_live, has_any_text: true, is_fixed: false });
            }
            folders.push(Folder { path: if is_live || !source.starts_with(&folder) { source } else { folder.clone() }, is_live, has_any_text: false, is_fixed: !self.metadata.is_own(&folder) });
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
        let mut ids: Vec<CrateBuilderId> = Vec::new();
        for (one, &root) in self.crates.all.iter().zip(&self.roots) {
            let folder: PathBuf = one.folder();
            let cfg: CfgOptions = cfg_of(one, one.is_from_rust(), self.prepared.scripts.get(&folder).map_or(&[], |script| &script.cfgs));
            let id: CrateBuilderId = graph.add_crate_root(root, edition_of(one), one.display_name(), one.version.clone(), cfg, None, self.env_of(one), one.origin(), Vec::new(), one.target_kind(), macro_folder(one), about.clone());
            ids.push(id);
            if one.is_macros() {
                let library = server.zip(self.prepared.macros.get(&folder)).ok_or(ProcMacroLoadingError::FailedToBuild);
                macros.push((id, library.and_then(|(server, path)| load_cargo::load_proc_macro(server, &files::absolute(path), &[]))));
            }
        }
        for (one, &from) in self.crates.all.iter().zip(&ids) {
            for used in &one.uses {
                // Cargo has refused a circle already.
                let _ = graph.add_dep(from, DependencyBuilder::with_prelude(CrateName::normalize_dashes(&used.name), ids[used.which as usize], used.is_prelude, used.is_from_rust));
            }
        }
        if let Some(file) = layout_types {
            self.add_own(file, None, &mut graph, &ids, &about);
        }
        if let Some(empty) = self.empty.and_then(|file| self.add_own(file, Some("all_tests"), &mut graph, &ids, &about)) {
            self.use_programs(empty, &mut graph, &ids);
        }
        (graph, macros.into_iter().collect())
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

    /// Has the crate `empty` use every program.
    ///
    /// Needed because a trait's implementations are looked up as one crate
    /// sees them, and no program sees those of another.
    fn use_programs(&self, empty: CrateBuilderId, graph: &mut CrateGraphBuilder, ids: &[CrateBuilderId]) {
        // Several can start in one file.
        let mut seen: FxHashSet<u32> = FxHashSet::default();
        for &at in self.crates.programs.iter().filter(|at| seen.insert(**at)) {
            let _ = graph.add_dep(empty, DependencyBuilder::with_prelude(CrateName::normalize_dashes(&format!("p{at}")), ids[at as usize], false, false));
        }
    }

    fn find_in(&self, db: &RootDatabase) -> Found {
        let all = base_db::all_crates(db);
        let find = |at: usize| {
            let one: &CrateFacts = &self.crates.all[at];
            let is_it = |krate: Crate| krate.data(db).root_file_id == self.roots[at] && krate.data(db).target_kind == one.target_kind() && is_tested(db, krate) == one.is_test;
            all.iter().copied().find(|krate| is_it(*krate)).expect("each crate given to the database is in it")
        };
        let mut found = Found { programs: self.crates.programs.iter().map(|at| find(*at as usize)).collect(), live: Vec::new(), takers: Vec::new() };
        for (at, one) in self.crates.all.iter().enumerate() {
            match self.metadata.convert_of(&one.folder()) {
                _ if self.is_live[at] => found.live.push(find(at)),
                Some(convert) => found.takers.push(Taker { krate: find(at), convert: convert.to_string() }),
                None => {}
            }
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
