//! Reads a project into rust-analyzer's database.
//!
//! Follows `load-cargo` of rust-analyzer (MIT or Apache-2.0), but takes only
//! the crates the program is made of (`crates`).

use std::path::{Path, PathBuf};

use base_db::{Crate, CrateBuilderId, CrateGraphBuilder, CrateOrigin, CrateWorkspaceData, DependencyBuilder, EditionedFileId, Env, ProcMacroLoadingError, SourceDatabase, TargetKind};
use cfg::{CfgAtom, CfgDiff, CfgOptions};
use hir_expand::proc_macro::ProcMacrosBuilder;
use ide_db::{ChangeWithProcMacros, RootDatabase};
use intern::Symbol;
use proc_macro_api::client::ProcMacroClient;
use rustc_hash::FxHashMap;
use salsa::plumbing::ZalsaDatabase as _;
use semver::Version;
use span::Edition;
use triomphe::Arc;
use vfs::FileId;

use super::convert::Taker;
use super::crates::{CrateFacts, Crates, atom_of};
use super::files::{self, Files, Folder, Known, Texts};
use super::metadata::Metadata;
use super::scripts::Prepared;
use crate::layouts;

pub struct Loaded {
    pub db: RootDatabase,
    /// The crate of `layouts::TYPES`, when it was asked for.
    pub layout_types: Option<Crate>,
    pub files: Files,
    /// Where the live crates have their source.
    pub live_folders: Vec<Folder>,
    /// The crate with `main`.
    pub program: Crate,
    /// The crates Rinko makes everything of, by their folder and kind.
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
    let source = Source { crates, roots, is_live: crates.all.iter().map(|one| metadata.names.contains_key(&one.folder())).collect(), metadata, prepared };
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

    let (program, live, takers) = source.find_in(&db);
    let layout_types: Option<Crate> = layout_types.and_then(|file| base_db::all_crates(&db).iter().copied().find(|krate| krate.data(&db).root_file_id == file));
    let live_folders: Vec<Folder> = folders.into_iter().filter(|folder| folder.is_live).collect();
    Ok(Loaded { db, layout_types, files, live_folders, program, live, takers, _macros: macros })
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
        folders
    }

    /// The crates as rust-analyzer takes them, and one of the file
    /// `layout_types`, which uses the standard library alone.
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
                let name = base_db::CrateName::normalize_dashes(&used.name);
                // Cargo has refused a circle already.
                let _ = graph.add_dep(from, DependencyBuilder::with_prelude(name, ids[used.which as usize], used.is_prelude, used.is_from_rust));
            }
        }
        if let (Some(file), Some(program)) = (layout_types, self.crates.all.first()) {
            let origin = CrateOrigin::Local { repo: None, name: None };
            let types: CrateBuilderId = graph.add_crate_root(file, Edition::Edition2024, None, None, cfg_of(program, false, &[]), None, Env::default(), origin, Vec::new(), TargetKind::Lib { is_proc_macro: false }, macro_folder(program), about);
            for used in program.uses.iter().filter(|used| used.is_from_rust) {
                let _ = graph.add_dep(types, DependencyBuilder::with_prelude(base_db::CrateName::normalize_dashes(&used.name), ids[used.which as usize], used.is_prelude, true));
            }
        }
        (graph, macros.into_iter().collect())
    }

    fn find_in(&self, db: &RootDatabase) -> (Crate, Vec<Crate>, Vec<Taker>) {
        let all = base_db::all_crates(db);
        let find = |at: usize| {
            let kind: TargetKind = self.crates.all[at].target_kind();
            all.iter().copied().find(|krate| krate.data(db).root_file_id == self.roots[at] && krate.data(db).target_kind == kind).expect("each crate given to the database is in it")
        };
        let (mut live, mut takers): (Vec<Crate>, Vec<Taker>) = Default::default();
        for (at, one) in self.crates.all.iter().enumerate() {
            match self.metadata.convert_of(&one.folder()) {
                _ if self.is_live[at] => live.push(find(at)),
                Some(convert) => takers.push(Taker { krate: find(at), convert: convert.to_string() }),
                None => {}
            }
        }
        (find(0), live, takers)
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
