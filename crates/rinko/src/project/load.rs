//! Reads a project into rust-analyzer's database.
//!
//! Follows `load-cargo` of rust-analyzer (MIT or Apache-2.0), but takes only
//! the crates the program is made of: no tests, no build scripts, nothing
//! that only a procedural macro uses.

use std::path::{Path, PathBuf};

use base_db::{Crate, CrateBuilderId, CrateGraphBuilder, CrateOrigin, CrateWorkspaceData, DependencyBuilder, Env, ProcMacroLoadingError, TargetKind};
use cfg::{CfgAtom, CfgDiff, CfgOptions};
use hir_expand::proc_macro::ProcMacrosBuilder;
use ide_db::{ChangeWithProcMacros, RootDatabase};
use intern::Symbol;
use proc_macro_api::client::ProcMacroClient;
use project_model::{CargoConfig, CargoFeatures, ProjectManifest, ProjectWorkspace, RustLibSource};
use rustc_hash::{FxHashMap, FxHashSet};
use span::Edition;
use triomphe::Arc;

use super::convert::Taker;
use super::files::{self, Files, Folder, Texts};
use super::metadata::{Metadata, Options};
use super::scripts::Prepared;
use crate::layouts;

pub struct Loaded {
    pub db: RootDatabase,
    /// The crate of `layouts::TYPES`, when it was asked for.
    pub layout_types: Option<Crate>,
    pub files: Files,
    /// The crate with `main`.
    pub program: Crate,
    /// The crates Rinko makes everything of, by their folder and kind.
    pub live: Vec<Crate>,
    pub takers: Vec<Taker>,
    /// Runs procedural macros as long as it is held.
    _macros: Option<ProcMacroClient>,
}

/// The half that does not need cargo's build: can run beside it.
pub fn workspace(options: &Options, features: &[String]) -> Result<ProjectWorkspace, String> {
    let config = CargoConfig {
        sysroot: Some(RustLibSource::Discover),
        features: CargoFeatures::Selected { features: features.to_vec(), no_default_features: false },
        metadata_extra_args: options.cargo_args.clone(),
        ..CargoConfig::default()
    };
    let folder: PathBuf = files::followed(&options.folder).map_err(|why| format!("{}: {why}", options.folder.display()))?;
    let manifest: ProjectManifest = ProjectManifest::from_manifest_file(files::absolute(&folder.join("Cargo.toml"))).map_err(|why| why.to_string())?;
    ProjectWorkspace::load(manifest, &config, &|_| {}).map_err(|why| format!("{why:#}"))
}

/// `layout_types`: the file with `layouts::TYPES`, to have them as a crate
/// beside the project's.
pub fn load(workspace: &ProjectWorkspace, metadata: &Metadata, prepared: &Prepared, layout_types: Option<&Path>) -> Result<Loaded, String> {
    let mut files = Files::default();
    let (graph, _) = workspace.to_crate_graph(&mut |path| Some(files.add(path.as_ref(), false)), &FxHashMap::default());
    let kept = Kept::choose(&graph, &files, metadata)?;
    let folders: Vec<Folder> = kept.folders(&graph, &files, prepared, workspace);
    let env_by_folder: FxHashMap<PathBuf, Env> = kept.crates.iter().map(|&id| (folder_of(&graph, id), env_of(&graph, id, prepared))).collect();
    let Texts { texts, no_texts } = files::read(&folders, |path| {
        let found = path.ancestors().find_map(|folder| env_by_folder.get(folder));
        found.cloned().unwrap_or_default()
    });

    files.add_taken_in(&no_texts);

    let macros: Option<ProcMacroClient> = match prepared.macros.is_empty() {
        true => None,
        false => Some(start_macros(workspace)?),
    };
    let mut change = ChangeWithProcMacros::default();
    let mut found: Vec<(vfs::FileId, String)> = Vec::with_capacity(texts.len());
    for (path, is_live, text) in texts {
        found.push((files.add(&path, is_live), text));
    }
    let layout_types: Option<vfs::FileId> = layout_types.map(|path| files.add(path, false));
    found.extend(layout_types.map(|id| (id, layouts::TYPES.to_string())));
    change.set_roots(files.source_roots());
    for (id, text) in found {
        // Only the standard library has any of the places it looks for.
        change.change_file(id, Some(crate::build::library::readable(&text).unwrap_or(text)));
    }
    let (built, loaded_macros) = kept.build(&graph, workspace, prepared, macros.as_ref(), layout_types);
    change.set_crate_graph(built);
    change.set_proc_macros(loaded_macros);

    let mut db = RootDatabase::new(None);
    db.enable_proc_attr_macros();
    db.apply_change(change);

    let (program, live, takers) = kept.find_in(&db, &graph, metadata);
    let layout_types: Option<Crate> = layout_types.and_then(|file| base_db::all_crates(&db).iter().copied().find(|krate| krate.data(&db).root_file_id == file));
    Ok(Loaded { db, layout_types, files, program, live, takers, _macros: macros })
}

fn start_macros(workspace: &ProjectWorkspace) -> Result<ProcMacroClient, String> {
    let server = workspace.find_sysroot_proc_macro_srv().ok_or("this Rust has no server for procedural macros")?.map_err(|why| format!("{why:#}"))?;
    ProcMacroClient::spawn(&server, &FxHashMap::<String, Option<String>>::default(), workspace.toolchain.as_ref(), 1).map_err(|why| why.to_string())
}

/// The package's folder, as cargo tells it to every crate.
fn folder_of(graph: &CrateGraphBuilder, id: CrateBuilderId) -> PathBuf {
    graph[id].env.get("CARGO_MANIFEST_DIR").map(PathBuf::from).unwrap_or_default()
}

fn env_of(graph: &CrateGraphBuilder, id: CrateBuilderId, prepared: &Prepared) -> Env {
    let mut env: Env = graph[id].env.clone();
    if let Some(script) = prepared.scripts.get(&folder_of(graph, id)) {
        env.insert("OUT_DIR", script.out_dir.display().to_string());
        env.extend(script.env.iter().cloned());
    }
    env
}

/// What an edge of rust-analyzer's crate graph keeps to itself.
struct Flags {
    /// Whether code can name the crate with no `extern crate`.
    is_prelude: bool,
    /// Whether it comes with Rust.
    is_sysroot: bool,
}

impl Flags {
    fn of(edge: &DependencyBuilder) -> Flags {
        let is = |is_prelude: bool, is_sysroot: bool| *edge == DependencyBuilder::with_prelude(edge.name.clone(), edge.crate_id, is_prelude, is_sysroot);
        Flags { is_prelude: is(true, true) || is(true, false), is_sysroot: is(true, true) || is(false, true) }
    }
}

/// The crates that end up in the program.
struct Kept {
    program: CrateBuilderId,
    crates: Vec<CrateBuilderId>,
    live: FxHashSet<CrateBuilderId>,
    edges: FxHashMap<CrateBuilderId, Vec<DependencyBuilder>>,
}

impl Kept {
    fn choose(graph: &CrateGraphBuilder, files: &Files, metadata: &Metadata) -> Result<Kept, String> {
        let (name, source) = &metadata.program;
        let source = files.find(source).ok_or_else(|| format!("{} is missing", source.display()))?;
        let is_program = |id: &CrateBuilderId| graph[*id].basic.root_file_id == source && !matches!(graph[*id].basic.target_kind, TargetKind::Lib { .. });
        let program: CrateBuilderId = graph.iter().find(is_program).ok_or_else(|| format!("`{name}` was not found"))?;

        let mut kept = Kept { program, crates: vec![program], live: FxHashSet::default(), edges: FxHashMap::default() };
        let mut seen: FxHashSet<CrateBuilderId> = FxHashSet::from_iter([program]);
        let mut next: usize = 0;
        while let Some(&id) = kept.crates.get(next) {
            next += 1;
            let folder: PathBuf = folder_of(graph, id);
            let names: Option<&FxHashSet<String>> = metadata.names.get(&folder);
            if names.is_some() {
                kept.live.insert(id);
            }
            let is_macro: bool = matches!(graph[id].basic.target_kind, TargetKind::Lib { is_proc_macro: true });
            let edges: Vec<DependencyBuilder> = graph[id]
                .basic
                .dependencies
                .iter()
                .filter(|edge| {
                    let name: String = edge.name.symbol().as_str().to_string();
                    let is_own_library: bool = folder_of(graph, edge.crate_id) == folder;
                    Flags::of(edge).is_sysroot || (!is_macro && names.is_none_or(|names| is_own_library || names.contains(&name)))
                })
                .cloned()
                .collect();
            kept.crates.extend(edges.iter().map(|edge| edge.crate_id).filter(|to| seen.insert(*to)));
            kept.edges.insert(id, edges);
        }
        Ok(kept)
    }

    fn folders(&self, graph: &CrateGraphBuilder, files: &Files, prepared: &Prepared, workspace: &ProjectWorkspace) -> Vec<Folder> {
        let mut folders: Vec<Folder> = Vec::new();
        // The standard library's crates name files of each other.
        folders.extend(workspace.sysroot.rust_lib_src_root().map(|path| Folder { path: AsRef::<Path>::as_ref(path).to_path_buf(), is_live: false, has_any_text: false }));
        for &id in self.crates.iter().filter(|id| !graph[**id].basic.origin.is_lang()) {
            let is_live: bool = self.live.contains(&id);
            let folder: PathBuf = folder_of(graph, id);
            let source: PathBuf = files.get(graph[id].basic.root_file_id).path.parent().map(Path::to_path_buf).unwrap_or_default();
            if let Some(script) = prepared.scripts.get(&folder).filter(|script| !script.out_dir.as_os_str().is_empty()) {
                folders.push(Folder { path: script.out_dir.clone(), is_live, has_any_text: true });
            }
            folders.push(Folder { path: if is_live || !source.starts_with(&folder) { source } else { folder }, is_live, has_any_text: false });
        }
        folders
    }

    /// The same crates in a graph of their own, and one of the file
    /// `layout_types`, which uses the standard library alone.
    fn build(&self, graph: &CrateGraphBuilder, workspace: &ProjectWorkspace, prepared: &Prepared, server: Option<&ProcMacroClient>, layout_types: Option<vfs::FileId>) -> (CrateGraphBuilder, ProcMacrosBuilder) {
        let about = Arc::new(CrateWorkspaceData { target: workspace.target.clone(), toolchain: workspace.toolchain.clone() });
        let mut built = CrateGraphBuilder::default();
        let mut new_ids: FxHashMap<CrateBuilderId, CrateBuilderId> = FxHashMap::default();
        let mut macros = Vec::new();
        for &id in &self.crates {
            let old = &graph[id];
            let folder: PathBuf = folder_of(graph, id);
            let new: CrateBuilderId = built.add_crate_root(
                old.basic.root_file_id,
                old.basic.edition,
                old.extra.display_name.clone(),
                old.extra.version.clone(),
                self.cfg_of(&old.cfg_options, old.basic.origin.is_lang(), prepared.scripts.get(&folder).map_or(&[], |script| &script.cfgs)),
                None,
                env_of(graph, id, prepared),
                old.basic.origin.clone(),
                Vec::new(),
                old.basic.target_kind,
                old.basic.proc_macro_cwd.clone(),
                about.clone(),
            );
            new_ids.insert(id, new);
            if matches!(old.basic.target_kind, TargetKind::Lib { is_proc_macro: true }) {
                let library = server.zip(prepared.macros.get(&folder)).ok_or(ProcMacroLoadingError::FailedToBuild);
                macros.push((new, library.and_then(|(server, path)| load_cargo::load_proc_macro(server, &files::absolute(path), &[]))));
            }
        }
        for (from, edges) in &self.edges {
            for edge in edges {
                let Flags { is_prelude, is_sysroot } = Flags::of(edge);
                let edge = DependencyBuilder::with_prelude(edge.name.clone(), new_ids[&edge.crate_id], is_prelude, is_sysroot);
                // Cargo has refused a circle already.
                let _ = built.add_dep(new_ids[from], edge);
            }
        }
        if let Some(file) = layout_types {
            let program = &graph[self.program];
            let cfg: CfgOptions = self.cfg_of(&program.cfg_options, false, &[]);
            let origin = CrateOrigin::Local { repo: None, name: None };
            let types: CrateBuilderId = built.add_crate_root(file, Edition::Edition2024, None, None, cfg, None, Env::default(), origin, Vec::new(), TargetKind::Lib { is_proc_macro: false }, program.basic.proc_macro_cwd.clone(), about);
            for edge in self.edges[&self.program].iter().filter(|edge| Flags::of(edge).is_sysroot) {
                let _ = built.add_dep(types, DependencyBuilder::with_prelude(edge.name.clone(), new_ids[&edge.crate_id], Flags::of(edge).is_prelude, true));
            }
        }
        (built, macros.into_iter().collect())
    }

    /// `#[cfg(…)]` as rustc has it for this crate: a debug build, but for
    /// `std`, which comes built as a release.
    fn cfg_of(&self, old: &CfgOptions, is_from_rust: bool, from_script: &[String]) -> CfgOptions {
        let flag = |name: &str| CfgAtom::Flag(Symbol::intern(name));
        // rust-analyzer adds both: `miri` makes `std` easier for it to run.
        let mut off: Vec<CfgAtom> = vec![flag("rust_analyzer"), flag("miri")];
        let mut on: Vec<CfgAtom> = from_script
            .iter()
            .map(|words| match words.split_once('=') {
                Some((key, value)) => CfgAtom::KeyValue { key: Symbol::intern(key), value: Symbol::intern(value.trim_matches('"')) },
                None => flag(words),
            })
            .collect();
        // rust-analyzer has it the other way round.
        let to: &mut Vec<CfgAtom> = if is_from_rust { &mut off } else { &mut on };
        to.push(flag("debug_assertions"));
        let mut cfg: CfgOptions = old.clone();
        cfg.apply_diff(CfgDiff::new(on, off));
        cfg
    }

    fn find_in(&self, db: &RootDatabase, graph: &CrateGraphBuilder, metadata: &Metadata) -> (Crate, Vec<Crate>, Vec<Taker>) {
        let same = |krate: Crate, id: CrateBuilderId| krate.data(db).root_file_id == graph[id].basic.root_file_id && krate.data(db).target_kind == graph[id].basic.target_kind;
        let all = base_db::all_crates(db);
        let find = |id: CrateBuilderId| all.iter().copied().find(|&krate| same(krate, id)).expect("each crate given to the database is in it");
        let takers = self.crates.iter().filter(|id| !self.live.contains(id)).filter_map(|&id| Some(Taker { krate: find(id), convert: metadata.convert_of(&folder_of(graph, id))?.to_string() }));
        (find(self.program), self.live.iter().map(|&id| find(id)).collect(), takers.collect())
    }
}

