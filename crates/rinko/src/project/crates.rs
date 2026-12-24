//! The crates the program is made of, as cargo and rustc describe them.
//!
//! rust-analyzer starts cargo and rustc eleven times to find out: a second on
//! a computer that has nothing else to do, and ten on one that is busy. So
//! `asked` keeps the answer, which is why nothing in it is rust-analyzer's.

use std::path::{Path, PathBuf};

use base_db::target::{Arch, TargetData as TargetLayout, TargetLoadResult};
use base_db::{CrateBuilderId, CrateDisplayName, CrateGraphBuilder, CrateOrigin, DependencyBuilder, Env, LangCrateOrigin, TargetKind};
use cfg::{CfgAtom, CfgOptions};
use intern::Symbol;
use project_model::{CargoConfig, CargoFeatures, ProjectManifest, ProjectWorkspace, RustLibSource};
use rinko_player::encoded_structs;
use rustc_hash::{FxHashMap, FxHashSet};

use super::files;
use super::metadata::{Metadata, Options};

/// What the program is made of, the program itself first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Crates {
    pub all: Vec<CrateFacts>,
    /// Where the source of the standard library is.
    pub library_source: Option<String>,
    /// The program that comes with Rust and runs procedural macros.
    pub macro_server: Option<String>,
    /// How large things are on this computer, as LLVM says it. Empty: not
    /// known.
    pub data_layout: String,
    /// Rust's version. Empty: not known.
    pub rust: String,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct CrateFacts {
    pub root_file: String,
    pub edition: String,
    /// As its `Cargo.toml` has it.
    pub name: Option<String>,
    pub version: Option<String>,
    /// What `#[cfg(…)]` finds true in it: `unix`, `feature="std"`.
    pub cfg: Vec<String>,
    /// What `env!` finds, but for what its build script says.
    pub env: Vec<(String, String)>,
    /// What it is to rust-analyzer: `lang core`, `local app`.
    origin: String,
    /// `bin`, `example`, `lib` or `proc-macro`.
    kind: String,
    /// The folder its macros run in.
    pub folder_of_macros: String,
    pub uses: Vec<Use>,
}

/// One crate has the other as a dependency.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Use {
    /// What its code calls the other.
    pub name: String,
    /// Which one, in `Crates::all`.
    pub which: u32,
    /// Whether code can name it with no `extern crate`.
    pub is_prelude: bool,
    /// Whether it comes with Rust.
    pub is_from_rust: bool,
}

encoded_structs! {
    Crates { all, library_source, macro_server, data_layout, rust }
    CrateFacts { root_file, edition, name, version, cfg, env, origin, kind, folder_of_macros, uses }
    Use { name, which, is_prelude, is_from_rust }
}

impl Crates {
    /// Asks cargo and rustc, through rust-analyzer.
    pub fn ask(options: &Options, metadata: &Metadata) -> Result<Crates, String> {
        let workspace: ProjectWorkspace = workspace(options, &metadata.wanted_features)?;
        let mut roots: Vec<PathBuf> = Vec::new();
        let (graph, _) = workspace.to_crate_graph(
            &mut |path| {
                roots.push(AsRef::<Path>::as_ref(path).to_path_buf());
                Some(vfs::FileId::from_raw(roots.len() as u32 - 1))
            },
            &FxHashMap::default(),
        );
        let server = workspace.find_sysroot_proc_macro_srv().and_then(Result::ok);
        Ok(Crates {
            all: chosen(&graph, &roots, metadata)?,
            library_source: workspace.sysroot.rust_lib_src_root().map(|path| path.to_string()),
            macro_server: server.map(|path| path.to_string()),
            data_layout: workspace.target.as_ref().map(|target| target.data_layout.to_string()).unwrap_or_default(),
            rust: workspace.toolchain.as_ref().map(ToString::to_string).unwrap_or_default(),
        })
    }

    /// Whether the source of every one is still there.
    pub fn are_there(&self) -> bool {
        self.all.iter().all(|one| Path::new(&one.root_file).is_file())
    }

    pub fn layout(&self) -> TargetLoadResult {
        match self.data_layout.is_empty() {
            true => Err("rustc does not say it".into()),
            false => Ok(TargetLayout { data_layout: self.data_layout.as_str().into(), arch: Arch::Other }),
        }
    }
}

impl CrateFacts {
    fn of(graph: &CrateGraphBuilder, id: CrateBuilderId, roots: &[PathBuf], uses: Vec<Use>) -> CrateFacts {
        let about = &graph[id];
        CrateFacts {
            root_file: roots[about.basic.root_file_id.index() as usize].display().to_string(),
            edition: about.basic.edition.to_string(),
            name: about.extra.display_name.as_ref().map(|name| name.canonical_name().to_string()),
            version: about.extra.version.clone(),
            cfg: sorted(about.cfg_options.clone().into_iter().map(|atom| atom.to_string())),
            env: sorted(Vec::from(about.env.clone())),
            origin: match &about.basic.origin {
                CrateOrigin::Lang(which) => format!("lang {which}"),
                CrateOrigin::Local { name, .. } => format!("local {}", name.as_ref().map(ToString::to_string).unwrap_or_default()),
                CrateOrigin::Library { name, .. } | CrateOrigin::Rustc { name } => format!("library {name}"),
            },
            kind: match about.basic.target_kind {
                TargetKind::Bin => "bin",
                TargetKind::Lib { is_proc_macro: false } => "lib",
                TargetKind::Lib { is_proc_macro: true } => "proc-macro",
                _ => "example",
            }
            .into(),
            folder_of_macros: about.basic.proc_macro_cwd.to_string(),
            uses,
        }
    }

    /// The package's folder, as cargo tells it to every crate.
    pub fn folder(&self) -> PathBuf {
        self.env.iter().find(|(name, _)| name == "CARGO_MANIFEST_DIR").map(|(_, folder)| folder.into()).unwrap_or_default()
    }

    pub fn is_from_rust(&self) -> bool {
        self.origin.starts_with("lang ")
    }

    pub fn is_macros(&self) -> bool {
        self.kind == "proc-macro"
    }

    pub fn origin(&self) -> CrateOrigin {
        let (kind, name) = self.origin.split_once(' ').unwrap_or((&self.origin, ""));
        let name_as_symbol = || Symbol::intern(name);
        match kind {
            "lang" => CrateOrigin::Lang(LangCrateOrigin::from(name)),
            "local" => CrateOrigin::Local { repo: None, name: (!name.is_empty()).then(name_as_symbol) },
            _ => CrateOrigin::Library { repo: None, name: name_as_symbol() },
        }
    }

    pub fn target_kind(&self) -> TargetKind {
        match self.kind.as_str() {
            "bin" => TargetKind::Bin,
            "example" => TargetKind::Example,
            _ => TargetKind::Lib { is_proc_macro: self.is_macros() },
        }
    }

    pub fn display_name(&self) -> Option<CrateDisplayName> {
        self.name.as_deref().map(CrateDisplayName::from_canonical_name)
    }

    pub fn env(&self) -> Env {
        self.env.iter().cloned().collect()
    }

    pub fn cfg(&self) -> CfgOptions {
        let mut cfg = CfgOptions::default();
        cfg.extend(self.cfg.iter().map(|words| atom_of(words)));
        cfg
    }
}

/// `unix`, `feature="std"` or `feature = "std"`.
pub fn atom_of(words: &str) -> CfgAtom {
    match words.split_once('=') {
        Some((key, value)) => CfgAtom::KeyValue { key: Symbol::intern(key.trim()), value: Symbol::intern(value.trim().trim_matches('"')) },
        None => CfgAtom::Flag(Symbol::intern(words)),
    }
}

fn workspace(options: &Options, features: &[String]) -> Result<ProjectWorkspace, String> {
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

/// The crates that end up in the program, out of all that cargo names: no
/// tests, no build scripts, nothing that only a procedural macro uses.
fn chosen(graph: &CrateGraphBuilder, roots: &[PathBuf], metadata: &Metadata) -> Result<Vec<CrateFacts>, String> {
    let (name, source) = &metadata.program;
    let root_of = |id: CrateBuilderId| files::key(&roots[graph[id].basic.root_file_id.index() as usize]);
    let is_program = |id: &CrateBuilderId| root_of(*id) == files::key(source) && !matches!(graph[*id].basic.target_kind, TargetKind::Lib { .. });
    let program: CrateBuilderId = graph.iter().find(is_program).ok_or_else(|| format!("`{name}` was not found: is {} missing?", source.display()))?;

    let mut ids: Vec<CrateBuilderId> = vec![program];
    let mut places: FxHashMap<CrateBuilderId, u32> = FxHashMap::from_iter([(program, 0)]);
    let mut facts: Vec<CrateFacts> = Vec::new();
    while let Some(&id) = ids.get(facts.len()) {
        let folder: PathBuf = folder_of(graph, id);
        let names: Option<&FxHashSet<String>> = metadata.names.get(&folder);
        let is_macro: bool = matches!(graph[id].basic.target_kind, TargetKind::Lib { is_proc_macro: true });
        let mut uses: Vec<Use> = Vec::new();
        for edge in &graph[id].basic.dependencies {
            let name: String = edge.name.symbol().as_str().to_string();
            let is_own_library: bool = folder_of(graph, edge.crate_id) == folder;
            let (is_prelude, is_from_rust) = flags_of(edge);
            if is_from_rust || (!is_macro && names.is_none_or(|names| is_own_library || names.contains(&name))) {
                let which: u32 = *places.entry(edge.crate_id).or_insert_with(|| {
                    ids.push(edge.crate_id);
                    ids.len() as u32 - 1
                });
                uses.push(Use { name, which, is_prelude, is_from_rust });
            }
        }
        facts.push(CrateFacts::of(graph, id, roots, uses));
    }
    Ok(facts)
}

fn folder_of(graph: &CrateGraphBuilder, id: CrateBuilderId) -> PathBuf {
    graph[id].env.get("CARGO_MANIFEST_DIR").map(PathBuf::from).unwrap_or_default()
}

/// `Use::is_prelude` and `Use::is_from_rust`, which rust-analyzer's own type
/// keeps to itself.
fn flags_of(edge: &DependencyBuilder) -> (bool, bool) {
    let is = |is_prelude: bool, is_from_rust: bool| *edge == DependencyBuilder::with_prelude(edge.name.clone(), edge.crate_id, is_prelude, is_from_rust);
    (is(true, true) || is(true, false), is(true, true) || is(false, true))
}

fn sorted<T: Ord>(all: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut all: Vec<T> = all.into_iter().collect();
    all.sort_unstable();
    all
}
