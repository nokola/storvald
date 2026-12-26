//! Reads the standard library and all programs into one database.

use std::path::{Path, PathBuf};

use base_db::{Crate, CrateBuilderId, CrateDisplayName, CrateGraphBuilder, CrateWorkspaceData, DependencyBuilder, SourceRoot};
use cfg::{CfgAtom, CfgDiff, CfgOptions};
use hir::db::{read_included_files, set_recursion_limit_of_crates};
use ide_db::{ChangeWithProcMacros, RootDatabase};
use intern::Symbol;
use paths::AbsPathBuf;
use project_model::{CargoConfig, ProjectManifest, ProjectWorkspace, RustLibSource};
use rustc_hash::{FxHashMap, FxHashSet};
use span::Edition;
use target_lexicon::Triple;
use triomphe::Arc;
use vfs::file_set::FileSet;
use vfs::{FileId, VfsPath};

use rinko::build::library::readable;

use crate::programs::Program;

pub struct Loaded {
    pub db: RootDatabase,
    /// Each program's crate, by its name.
    pub crates: Vec<(String, Crate)>,
}

#[derive(Default)]
struct Files {
    by_path: FxHashMap<PathBuf, FileId>,
    library: FileSet,
    own: FileSet,
}

impl Files {
    fn add(&mut self, path: &Path, is_own: bool) -> FileId {
        if let Some(known) = self.by_path.get(path) {
            return *known;
        }
        let id: FileId = FileId::from_raw(self.by_path.len() as u32);
        self.by_path.insert(path.to_path_buf(), id);
        let set: &mut FileSet = if is_own { &mut self.own } else { &mut self.library };
        set.insert(id, VfsPath::from(absolute(path)));
        id
    }
}

fn absolute(path: &Path) -> AbsPathBuf {
    AbsPathBuf::assert_utf8(path.to_path_buf())
}

/// `empty`: where a project without anything goes, for cargo to say what
/// belongs to every program. `target`: the computer they are for. `None`: this
/// one.
pub fn load(empty: &Path, programs: &[Program], target: Option<&Triple>) -> Result<Loaded, String> {
    write_empty(empty).map_err(|why| format!("{}: {why}", empty.display()))?;
    let config = CargoConfig { sysroot: Some(RustLibSource::Discover), target: target.map(Triple::to_string), ..CargoConfig::default() };
    let manifest = ProjectManifest::from_manifest_file(absolute(&empty.join("Cargo.toml"))).map_err(|why| why.to_string())?;
    let workspace = ProjectWorkspace::load(manifest, &config, &|_| {}).map_err(|why| format!("{why:#}"))?;

    let mut files = Files::default();
    let (graph, _) = workspace.to_crate_graph(&mut |path| Some(files.add(path.as_ref(), false)), &FxHashMap::default());
    let mut change = ChangeWithProcMacros::default();
    let library: PathBuf = workspace.sysroot.rust_lib_src_root().map(|path| AsRef::<Path>::as_ref(path).to_path_buf()).ok_or("the standard library's source is missing")?;
    for (path, text) in texts_in(&library) {
        change.change_file(files.add(&path, false), Some(readable(&text).unwrap_or(text)));
    }
    let mut programs_text: Vec<FileId> = Vec::with_capacity(programs.len());
    let mut seen: FxHashSet<PathBuf> = FxHashSet::default();
    for program in programs {
        let id: FileId = files.add(&program.path, true);
        change.change_file(id, Some(program.text.clone()));
        programs_text.push(id);
        // The files of its `mod`s and `include!`s.
        let folder: PathBuf = program.path.parent().map(Path::to_path_buf).unwrap_or_default();
        let beside: Vec<(PathBuf, String)> = if seen.insert(folder.clone()) { texts_beside(&folder) } else { Vec::new() };
        for (path, text) in beside {
            if !files.by_path.contains_key(&path) {
                change.change_file(files.add(&path, true), Some(text));
            }
        }
    }
    let about = Arc::new(CrateWorkspaceData { target: workspace.target.clone(), toolchain: workspace.toolchain.clone() });
    let graph: CrateGraphBuilder = with_programs(&graph, &about, programs, &programs_text)?;
    change.set_roots(vec![SourceRoot::new_local(files.own.clone()), SourceRoot::new_library(files.library.clone())]);
    change.set_crate_graph(graph);
    let mut db = RootDatabase::new(None);
    set_recursion_limit_of_crates(&mut db, true);
    read_included_files(&mut db);
    db.apply_change(change);
    let by_file: FxHashMap<FileId, Crate> = base_db::all_crates(&db).iter().map(|krate| (krate.data(&db).root_file_id, *krate)).collect();
    let crates = programs.iter().zip(&programs_text).filter_map(|(program, id)| Some((program.name.clone(), *by_file.get(id)?))).collect();
    Ok(Loaded { db, crates })
}

fn write_empty(folder: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(folder.join("src"))?;
    std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"empty\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[workspace]\n")?;
    std::fs::write(folder.join("src/main.rs"), "fn main() {}\n")
}

/// The standard library's crates, and one crate for each program.
fn with_programs(old: &CrateGraphBuilder, about: &Arc<CrateWorkspaceData>, programs: &[Program], texts: &[FileId]) -> Result<CrateGraphBuilder, String> {
    let empty: CrateBuilderId = old.iter().find(|id| !old[*id].basic.origin.is_lang()).ok_or("cargo says nothing about a program")?;
    let mut graph = CrateGraphBuilder::default();
    let mut ids: FxHashMap<CrateBuilderId, CrateBuilderId> = FxHashMap::default();
    let same = |edge: &DependencyBuilder, ids: &FxHashMap<CrateBuilderId, CrateBuilderId>| {
        let mut edge: DependencyBuilder = edge.clone();
        edge.crate_id = ids[&edge.crate_id];
        edge
    };
    for id in old.iter().filter(|id| old[*id].basic.origin.is_lang()) {
        let one = &old[id];
        let cfg: CfgOptions = changed(&one.cfg_options, Vec::new(), true);
        let new = graph.add_crate_root(one.basic.root_file_id, one.basic.edition, one.extra.display_name.clone(), one.extra.version.clone(), cfg, None, one.env.clone(), one.basic.origin.clone(), Vec::new(), one.basic.target_kind, one.basic.proc_macro_cwd.clone(), about.clone());
        ids.insert(id, new);
    }
    for (id, new) in &ids {
        for edge in &old[*id].basic.dependencies {
            let _ = graph.add_dep(*new, same(edge, &ids));
        }
    }
    let one = &old[empty];
    for (program, text) in programs.iter().zip(texts) {
        let edition: Edition = program.edition.parse().map_err(|_| format!("{}: the edition `{}`", program.name, program.edition))?;
        let stem: String = program.path.file_stem().unwrap_or_default().to_string_lossy().replace(['-', '.'], "_");
        let mut env = one.env.clone();
        env.extend(program.env.iter().cloned());
        let cfg: CfgOptions = changed(&one.cfg_options, program.cfgs.iter().map(|word| atom(word)).collect(), !program.has_debug_assertions);
        let new = graph.add_crate_root(*text, edition, Some(CrateDisplayName::from_canonical_name(&stem)), None, cfg, None, env, one.basic.origin.clone(), Vec::new(), one.basic.target_kind, one.basic.proc_macro_cwd.clone(), about.clone());
        for edge in &one.basic.dependencies {
            let _ = graph.add_dep(new, same(edge, &ids));
        }
    }
    Ok(graph)
}

fn atom(word: &str) -> CfgAtom {
    match word.split_once('=') {
        Some((key, value)) => CfgAtom::KeyValue { key: Symbol::intern(key), value: Symbol::intern(value.trim_matches(['"', '\''])) },
        None => CfgAtom::Flag(Symbol::intern(word)),
    }
}

/// As rustc has it: rust-analyzer adds a word of its own, and `std` comes
/// built without its checks.
fn changed(old: &CfgOptions, mut on: Vec<CfgAtom>, is_release: bool) -> CfgOptions {
    let mut off: Vec<CfgAtom> = vec![atom("rust_analyzer"), atom("miri"), atom("test")];
    let to: &mut Vec<CfgAtom> = if is_release { &mut off } else { &mut on };
    to.push(atom("debug_assertions"));
    let mut cfg: CfgOptions = old.clone();
    cfg.apply_diff(CfgDiff::new(on, off));
    cfg
}

fn texts_in(folder: &Path) -> Vec<(PathBuf, String)> {
    let mut found: Vec<(PathBuf, String)> = Vec::new();
    let mut waiting: Vec<PathBuf> = vec![folder.to_path_buf()];
    while let Some(next) = waiting.pop() {
        for path in std::fs::read_dir(&next).into_iter().flatten().flatten().map(|entry| entry.path()) {
            match path.is_dir() {
                true if path.ends_with("tests") || path.ends_with("benches") => {}
                true => waiting.push(path),
                false => found.extend(text_of(path)),
            }
        }
    }
    found
}

/// Every file in a program's folder, and in the folders of its modules.
fn texts_beside(folder: &Path) -> Vec<(PathBuf, String)> {
    let files = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()).collect::<Vec<PathBuf>>();
    let all: Vec<PathBuf> = files(folder);
    let inner: Vec<PathBuf> = all.iter().filter(|path| path.is_dir() && !path.ends_with("auxiliary")).flat_map(|path| files(path)).collect();
    all.into_iter().chain(inner).filter(|path| path.is_file()).filter_map(text_of).collect()
}

fn text_of(path: PathBuf) -> Option<(PathBuf, String)> {
    let is_rust: bool = path.extension().is_some_and(|it| it == "rs");
    // What a program takes in with `include_str!`.
    if !is_rust && path.extension().is_none_or(|it| it != "bin" && it != "txt") {
        return None;
    }
    let text: String = String::from_utf8(std::fs::read(&path).ok()?).ok()?;
    Some((path, if is_rust { text.replace("\r\n", "\n") } else { text }))
}
