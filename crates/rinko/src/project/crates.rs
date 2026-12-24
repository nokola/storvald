//! The crates the programs are made of, as cargo and rustc describe them.
//!
//! rust-analyzer starts cargo and rustc eleven times to find out: a second on
//! a computer that has nothing else to do, and ten on one that is busy. So
//! `asked` keeps the answer, which is why nothing in it is rust-analyzer's.

use std::borrow::Cow;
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
use super::targets::{Kind, RootCrate};

/// What the programs are made of, the programs themselves first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Crates {
    pub all: Vec<CrateFacts>,
    /// Which of them are the programs (`Metadata::programs`), in that order.
    pub programs: Vec<u32>,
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

/// A library with tests is there twice: built with `cfg(test)` it is the
/// program with those tests, and without it is what others use.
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
    /// `bin`, `example`, `test`, `lib` or `proc-macro`.
    kind: String,
    /// Whether it is built with `cfg(test)`.
    pub is_test: bool,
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
    Crates { all, programs, library_source, macro_server, data_layout, rust }
    CrateFacts { root_file, edition, name, version, cfg, env, origin, kind, is_test, folder_of_macros, uses }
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
        let (all, programs) = Choice { graph: &graph, roots: &roots, metadata }.crates()?;
        Ok(Crates {
            all,
            programs,
            library_source: workspace.sysroot.rust_lib_src_root().map(|path| path.to_string()),
            macro_server: server.map(|path| path.to_string()),
            data_layout: workspace.target.as_ref().map(|target| target.data_layout.to_string()).unwrap_or_default(),
            rust: workspace.toolchain.as_ref().map(ToString::to_string).unwrap_or_default(),
        })
    }

    /// Only these, by their places in `all`: all programs are among them. `None`:
    /// every one.
    pub fn only(&self, places: Option<&[u32]>) -> Cow<'_, Crates> {
        let Some(places) = places else { return Cow::Borrowed(self) };
        let new: FxHashMap<u32, u32> = places.iter().copied().zip(0..).collect();
        let some = places.iter().map(|&place| {
            let mut one: CrateFacts = self.all[place as usize].clone();
            one.uses.retain_mut(|used| new.get(&used.which).map(|which| used.which = *which).is_some());
            one
        });
        Cow::Owned(Crates { all: some.collect(), programs: self.programs.iter().filter_map(|at| new.get(at).copied()).collect(), ..self.clone() })
    }

    /// Every one, but these `places` use nothing that is not among them: as
    /// `only` has them, and the others beside.
    pub fn apart(&self, places: &[u32]) -> Crates {
        let mut all: Vec<CrateFacts> = self.all.clone();
        let is_among: FxHashSet<u32> = places.iter().copied().collect();
        places.iter().for_each(|place| all[*place as usize].uses.retain(|used| is_among.contains(&used.which)));
        Crates { all, ..self.clone() }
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
            "test" => TargetKind::Test,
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

/// A crate of rust-analyzer's, built with `cfg(test)` or without.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Node {
    id: CrateBuilderId,
    is_test: bool,
}

/// Chooses the crates that end up in the programs, out of all that cargo names:
/// no build scripts, nothing that only a procedural macro uses.
struct Choice<'a> {
    graph: &'a CrateGraphBuilder,
    /// The file each crate begins with, by `root_file_id`.
    roots: &'a [PathBuf],
    metadata: &'a Metadata,
}

impl Choice<'_> {
    /// `Crates::all` and `Crates::programs`.
    fn crates(&self) -> Result<(Vec<CrateFacts>, Vec<u32>), String> {
        let mut nodes: Vec<Node> = Vec::new();
        let mut places: FxHashMap<Node, u32> = FxHashMap::default();
        let mut place_of = |node: Node, nodes: &mut Vec<Node>| {
            *places.entry(node).or_insert_with(|| {
                nodes.push(node);
                nodes.len() as u32 - 1
            })
        };
        let mut programs: Vec<u32> = Vec::new();
        for program in &self.metadata.programs {
            programs.push(place_of(self.node_of(program)?, &mut nodes));
        }
        let libraries: FxHashMap<PathBuf, CrateBuilderId> = self.graph.iter().filter(|id| self.is_library(*id)).map(|id| (folder_of(self.graph, id), id)).collect();
        let mut facts: Vec<CrateFacts> = Vec::new();
        while let Some(&node) = nodes.get(facts.len()) {
            let uses = self.uses_of(node, &libraries).into_iter().map(|(name, id, is_prelude, is_from_rust)| Use { name, which: place_of(Node { id, is_test: false }, &mut nodes), is_prelude, is_from_rust });
            facts.push(self.facts_of(node, uses.collect()));
        }
        Ok((facts, programs))
    }

    fn is_library(&self, id: CrateBuilderId) -> bool {
        matches!(self.graph[id].basic.target_kind, TargetKind::Lib { .. })
    }

    fn root_of(&self, id: CrateBuilderId) -> &Path {
        &self.roots[self.graph[id].basic.root_file_id.index() as usize]
    }

    fn node_of(&self, program: &RootCrate) -> Result<Node, String> {
        let source: String = files::key(&program.source);
        let is_it = |id: &CrateBuilderId| files::key(self.root_of(*id)) == source && self.is_library(*id) == (program.kind == Kind::Library);
        let id: CrateBuilderId = self.graph.iter().find(is_it).ok_or_else(|| format!("`{}` was not found: is {} missing?", program.name, program.source.display()))?;
        Ok(Node { id, is_test: program.is_test })
    }

    /// The crates that this one uses: by which name, and `Use::is_prelude` and
    /// `Use::is_from_rust`.
    fn uses_of(&self, node: Node, libraries: &FxHashMap<PathBuf, CrateBuilderId>) -> Vec<(String, CrateBuilderId, bool, bool)> {
        let about = &self.graph[node.id].basic;
        let is_macro: bool = about.target_kind.is_proc_macro();
        let all = about.dependencies.iter().map(|edge| {
            let (is_prelude, is_from_rust) = flags_of(edge);
            (edge.name.symbol().as_str().to_string(), edge.crate_id, is_prelude, is_from_rust)
        });
        let folder: PathBuf = folder_of(self.graph, node.id);
        match self.metadata.uses.get(&folder).filter(|_| !is_macro) {
            None => all.filter(|(.., is_from_rust)| *is_from_rust || !is_macro).collect(),
            // rust-analyzer has what cargo names for the whole workspace.
            Some(uses) => {
                let is_own_library = |id: CrateBuilderId| !self.is_library(node.id) && folder_of(self.graph, id) == folder;
                let used = uses.iter().filter(|one| node.is_test || !one.is_for_tests).filter_map(|one| Some((one.name.clone(), *libraries.get(&one.folder)?, true, false)));
                all.filter(|(_, id, _, is_from_rust)| *is_from_rust || is_own_library(*id)).chain(used).collect()
            }
        }
    }

    fn facts_of(&self, Node { id, is_test }: Node, uses: Vec<Use>) -> CrateFacts {
        let about = &self.graph[id];
        let folder: PathBuf = folder_of(self.graph, id);
        let mut env: Vec<(String, String)> = Vec::from(about.env.clone());
        if about.basic.target_kind == TargetKind::Test {
            env.extend(self.metadata.env_of_tests(&folder));
        }
        CrateFacts {
            root_file: self.root_of(id).display().to_string(),
            edition: about.basic.edition.to_string(),
            name: about.extra.display_name.as_ref().map(|name| name.canonical_name().to_string()),
            version: about.extra.version.clone(),
            cfg: self.cfg_of(id, &folder, is_test),
            env: sorted(env),
            origin: match &about.basic.origin {
                CrateOrigin::Lang(which) => format!("lang {which}"),
                CrateOrigin::Local { name, .. } => format!("local {}", name.as_ref().map(ToString::to_string).unwrap_or_default()),
                CrateOrigin::Library { name, .. } | CrateOrigin::Rustc { name } => format!("library {name}"),
            },
            kind: match about.basic.target_kind {
                TargetKind::Bin => "bin",
                TargetKind::Test => "test",
                TargetKind::Lib { is_proc_macro: false } => "lib",
                TargetKind::Lib { is_proc_macro: true } => "proc-macro",
                _ => "example",
            }
            .into(),
            is_test,
            folder_of_macros: about.basic.proc_macro_cwd.to_string(),
            uses,
        }
    }

    /// With the features cargo builds the package with. rust-analyzer turns on
    /// those of the whole workspace.
    fn cfg_of(&self, id: CrateBuilderId, folder: &Path, is_test: bool) -> Vec<String> {
        let mut atoms: Vec<CfgAtom> = self.graph[id].cfg_options.clone().into_iter().collect();
        if let Some(features) = self.metadata.features.get(folder) {
            atoms.retain(|atom| !matches!(atom, CfgAtom::KeyValue { key, .. } if key.as_str() == "feature"));
            atoms.extend(features.iter().map(|name| CfgAtom::KeyValue { key: Symbol::intern("feature"), value: Symbol::intern(name) }));
        }
        atoms.extend(is_test.then(|| CfgAtom::Flag(Symbol::intern("test"))));
        sorted(atoms.into_iter().map(|atom| atom.to_string()))
    }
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
