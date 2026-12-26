//! The crates the programs are made of, as cargo and rustc describe them.
//!
//! rust-analyzer starts cargo and rustc eleven times to find out: a second on
//! a computer that has nothing else to do, and ten on one that is busy. So
//! `asked` keeps the answer, which is why nothing in it is rust-analyzer's. When
//! a `Cargo.toml` changes, what is known of Rust is taken from the last answer.

use std::borrow::Cow;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use base_db::target::{Arch, TargetData as TargetLayout, TargetLoadResult};
use base_db::{CrateBuilderId, CrateDisplayName, CrateGraphBuilder, CrateOrigin, DependencyBuilder, Env, LangCrateOrigin, TargetKind};
use cfg::{CfgAtom, CfgOptions};
use intern::Symbol;
use project_model::{CargoConfig, CargoFeatures, CargoMetadataConfig, CargoWorkspace, ManifestPath, ProjectManifest, ProjectWorkspace, ProjectWorkspaceKind, RustLibSource, RustSourceWorkspaceConfig, Sysroot, WorkspaceBuildScripts};
use rinko_player::encoded_structs;
use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;

use super::files;
#[cfg(test)]
use super::metadata::CargoSaid;
use super::metadata::{self, Metadata, Options};
use super::targets::{Kind, RootCrate};
use super::unnamed;
use crate::tools;

/// What the programs are made of, the programs themselves first.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Crates {
    pub all: Vec<CrateFacts>,
    /// Which of them are the programs (`Metadata::programs`), in that order.
    pub programs: Vec<u32>,
    /// Rust's own folder.
    rust_folder: Option<String>,
    /// Where the source of the standard library is.
    pub library_source: Option<String>,
    /// The program that comes with Rust and runs procedural macros.
    pub macro_server: Option<String>,
    /// How large things are on this computer, as LLVM says it. Empty: not
    /// known.
    pub data_layout: String,
    /// Rust's version. Empty: not known.
    pub rust: String,
    /// What `rustc --print cfg` says.
    cfg: Vec<String>,
    /// `[env]` of cargo's settings.
    env: Vec<(String, String)>,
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
    /// Its package's dev-dependencies that its files name.
    pub named: Vec<String>,
    /// What it does not use of them (`unnamed`).
    pub unnamed: Vec<String>,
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
    Crates { all, programs, rust_folder, library_source, macro_server, data_layout, rust, cfg, env }
    CrateFacts { root_file, edition, name, version, cfg, env, origin, kind, is_test, folder_of_macros, uses, named, unnamed }
    Use { name, which, is_prelude, is_from_rust }
}

impl Crates {
    /// Asks cargo and rustc, through rust-analyzer. `said`: what cargo says of
    /// the whole workspace. `before`: those of an earlier answer by the same
    /// Rust, with the same settings of cargo. With them nobody is asked again
    /// what no `Cargo.toml` decides.
    pub fn ask(options: &Options, metadata: &Metadata, said: Value, before: Option<&Crates>) -> Result<Crates, String> {
        let workspace: Option<ProjectWorkspace> = before.and_then(|before| before.workspace_of(said, &metadata.host));
        let workspace: ProjectWorkspace = workspace.map_or_else(|| workspace_anew(options, &metadata.wanted_features), Ok)?;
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
            rust_folder: workspace.sysroot.root().map(ToString::to_string),
            library_source: workspace.sysroot.rust_lib_src_root().map(|path| path.to_string()),
            macro_server: server.map(|path| path.to_string()),
            data_layout: workspace.target.as_ref().map(|target| target.data_layout.to_string()).unwrap_or_default(),
            rust: workspace.toolchain.as_ref().map(ToString::to_string).unwrap_or_default(),
            cfg: workspace.rustc_cfg.iter().map(ToString::to_string).collect(),
            env: match &workspace.kind {
                ProjectWorkspaceKind::Cargo { cargo, .. } => sorted(Vec::from(cargo.env().clone())),
                _ => Vec::new(),
            },
        })
    }

    /// The workspace that cargo describes in `said`, with the Rust that these
    /// crates have. `None`: not enough is known.
    fn workspace_of(&self, said: Value, host: &str) -> Option<ProjectWorkspace> {
        let said: project_model::Metadata = serde_json::from_value(said).ok()?;
        let manifest: ManifestPath = files::absolute(&said.workspace_root.join("Cargo.toml").into_std_path_buf()).try_into().ok()?;
        Some(ProjectWorkspace {
            kind: ProjectWorkspaceKind::Cargo {
                cargo: CargoWorkspace::new(said, manifest, self.env.iter().cloned().collect(), false),
                error: None,
                build_scripts: WorkspaceBuildScripts::default(),
                rustc: Err(None),
            },
            sysroot: self.sysroot(host)?,
            rustc_cfg: self.cfg.iter().map(|words| atom_of(words)).collect(),
            toolchain: self.rust.parse().ok(),
            target: self.layout(),
            cfg_overrides: Default::default(),
            extra_includes: Vec::new(),
            set_test: false,
        })
    }

    /// The standard library's crates. Asks cargo about them once.
    fn sysroot(&self, host: &str) -> Option<Sysroot> {
        /// With the Rust it is of: its folder and its version.
        static KNOWN: Mutex<Option<(String, String, Sysroot)>> = Mutex::new(None);
        let (folder, source): (&String, &String) = (self.rust_folder.as_ref()?, self.library_source.as_ref()?);
        let mut known = KNOWN.lock().unwrap();
        if let Some((of, version, sysroot)) = &*known
            && (of, version) == (folder, &self.rust)
        {
            return Some(sysroot.clone());
        }
        let mut sysroot: Sysroot = Sysroot::new(Some(files::absolute(Path::new(folder))), Some(files::absolute(Path::new(source))));
        let config = CargoMetadataConfig { targets: vec![host.to_string()], toolchain_version: self.rust.parse().ok(), ..CargoMetadataConfig::default() };
        let library = sysroot.load_workspace(&RustSourceWorkspaceConfig::CargoMetadata(config), false, &|_| {})?;
        sysroot.set_workspace(library);
        *known = Some((folder.clone(), self.rust.clone(), sysroot.clone()));
        Some(sysroot)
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

#[cfg(test)]
impl Crates {
    /// Asks for everything.
    pub fn read(options: &Options) -> Result<(Metadata, Crates), String> {
        let (said, all) = CargoSaid::ask(options, None, &|_| ())?;
        let metadata: Metadata = Metadata::of(&said, options)?;
        let crates: Crates = Crates::ask(options, &metadata, all, None)?;
        Ok((metadata, crates))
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

fn workspace_anew(options: &Options, features: &[String]) -> Result<ProjectWorkspace, String> {
    let config = CargoConfig {
        sysroot: Some(RustLibSource::Discover),
        features: CargoFeatures::Selected { features: features.to_vec(), no_default_features: false },
        metadata_extra_args: options.cargo_args.clone(),
        ..CargoConfig::default()
    };
    let folder: PathBuf = files::followed(&options.folder).map_err(|why| format!("{}: {why}", options.folder.display()))?;
    let manifest: ProjectManifest = ProjectManifest::from_manifest_file(files::absolute(&folder.join("Cargo.toml"))).map_err(|why| why.to_string())?;
    let mut workspace: ProjectWorkspace = ProjectWorkspace::load(manifest, &config, &|_| {}).map_err(|why| format!("{why:#}"))?;
    let of_library: String = tools::rustc_cfg_of_library(&folder)?;
    add_missing(&mut workspace.rustc_cfg, of_library.lines().filter(|line| line.starts_with("target_")).map(atom_of));
    Ok(workspace)
}

/// Adds those with a name that `cfg` lacks.
///
/// Needed because rust-analyzer does not ask rustc for what only Rust's own
/// crates can ask for, and its own list of these is of an older Rust: `c_long`
/// is no type in Rust 1.102 without `target_c_long="i64"`.
fn add_missing(cfg: &mut Vec<CfgAtom>, of_library: impl Iterator<Item = CfgAtom>) {
    let known: FxHashSet<Symbol> = cfg.iter().map(name_of).collect();
    cfg.extend(of_library.filter(|atom| !known.contains(&name_of(atom))));
}

fn name_of(atom: &CfgAtom) -> Symbol {
    let (CfgAtom::Flag(name) | CfgAtom::KeyValue { key: name, .. }) = atom;
    name.clone()
}

/// A crate of rust-analyzer's, built with `cfg(test)` or without.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct Node {
    id: CrateBuilderId,
    is_test: bool,
}

/// A crate whose own macro writes the function of a `#[derive]`:
/// `decl_derive!([Trace] => derive_trace)`.
///
/// Needed because rust-analyzer finds a crate's procedural macros by their functions:
/// without the one that writes them the crate has none, and nobody has a `Trace`.
const WRITES_MACROS: &str = "synstructure";

/// Chooses the crates that end up in the programs, out of all that cargo names:
/// no build scripts, nothing that only a procedural macro uses but `WRITES_MACROS`.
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
            let (named, unnamed): (Vec<String>, Vec<String>) = self.dev_dependencies_of(node);
            let uses = self.uses_of(node, &libraries, &unnamed).into_iter().map(|(name, id, is_prelude, is_from_rust)| Use { name, which: place_of(Node { id, is_test: false }, &mut nodes), is_prelude, is_from_rust });
            facts.push(CrateFacts { named, unnamed, ..self.facts_of(node, uses.collect()) });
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

    /// `CrateFacts::named` and `CrateFacts::unnamed`. Those that only a macro of the
    /// program can name are in neither: `serde_derive` makes code for `serde`.
    fn dev_dependencies_of(&self, node: Node) -> (Vec<String>, Vec<String>) {
        let Some(uses) = self.metadata.uses.get(&folder_of(self.graph, node.id)).filter(|_| node.is_test) else { return Default::default() };
        let for_tests: Vec<String> = uses.iter().filter(|one| one.is_for_tests).map(|one| one.name.clone()).collect();
        let unnamed: Vec<String> = unnamed::unnamed_in(self.root_of(node.id), for_tests.clone());
        let named_by_files: Vec<String> = for_tests.into_iter().filter(|name| !unnamed.contains(name)).collect();
        let named: Vec<&metadata::Use> = uses.iter().filter(|one| !unnamed.contains(&one.name)).collect();
        let macros = named.into_iter().filter_map(|one| self.metadata.target_source(&one.folder, "proc-macro"));
        (named_by_files, macros.fold(unnamed, |unnamed, root| unnamed::unnamed_in(&root, unnamed)))
    }

    /// The crates that this one uses: by which name, and `Use::is_prelude` and
    /// `Use::is_from_rust`. `unnamed`: `CrateFacts::unnamed`.
    fn uses_of(&self, node: Node, libraries: &FxHashMap<PathBuf, CrateBuilderId>, unnamed: &[String]) -> Vec<(String, CrateBuilderId, bool, bool)> {
        let about = &self.graph[node.id].basic;
        let is_macro: bool = about.target_kind.is_proc_macro();
        let all = about.dependencies.iter().map(|edge| {
            let (is_prelude, is_from_rust) = flags_of(edge);
            (edge.name.symbol().as_str().to_string(), edge.crate_id, is_prelude, is_from_rust)
        });
        // rust-analyzer lets each crate name it, which brings what it implements:
        // a second `PartialEq` for `char`, and no `vec![]` can be compared with a
        // `Vec<char>`. rustc has it only where a crate asks for it: one that uses
        // macros does not get it with them.
        let asks_for_it = || fs::read_to_string(self.root_of(node.id)).is_ok_and(|text| text.contains("extern crate proc_macro"));
        let names_macros: bool = if is_macro { node.is_test } else { asks_for_it() };
        let all = all.filter(|(name, _, _, is_from_rust)| names_macros || !is_from_rust || name != "proc_macro");
        let folder: PathBuf = folder_of(self.graph, node.id);
        match self.metadata.uses.get(&folder).filter(|_| !is_macro) {
            None => all.filter(|(name, .., is_from_rust)| *is_from_rust || !is_macro || name == WRITES_MACROS).collect(),
            // rust-analyzer has what cargo names for the whole workspace.
            Some(uses) => {
                let is_own_library = |id: CrateBuilderId| !self.is_library(node.id) && folder_of(self.graph, id) == folder;
                let used = uses.iter().filter(|one| !one.is_for_tests || node.is_test && !unnamed.contains(&one.name)).filter_map(|one| Some((one.name.clone(), *libraries.get(&one.folder)?, true, false)));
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
            ..CrateFacts::default()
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

#[cfg(test)]
mod tests {
    use super::super::compiled::Changed;
    use super::super::metadata::Purpose;
    use super::*;

    /// What rust-analyzer knows stays as it is: a project can turn a
    /// `target_feature` off.
    #[test]
    fn only_settings_with_a_name_that_is_missing_are_added() {
        let atoms = |words: &[&str]| words.iter().map(|words| atom_of(words)).collect::<Vec<_>>();
        let mut cfg: Vec<CfgAtom> = atoms(&["unix", "target_feature=\"sse2\""]);
        add_missing(&mut cfg, atoms(&["target_feature=\"sse3\"", "target_has_threads", "target_c_long=\"i64\""]).into_iter());
        assert_eq!(cfg, atoms(&["unix", "target_feature=\"sse2\"", "target_has_threads", "target_c_long=\"i64\""]));
    }

    /// With crates of a registry, a feature, a build script and macros.
    #[test]
    fn what_is_known_of_rust_gives_the_same_crates() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-crates-{}", std::process::id()));
        let write = |file: &str, text: &str| {
            std::fs::create_dir_all(folder.join(file).parent().unwrap()).unwrap();
            std::fs::write(folder.join(file), text).unwrap();
        };
        write("Cargo.toml", "[workspace]\n[package]\nname = \"moon\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[features]\nstars = []\n[dependencies]\nserde = { version = \"1\", features = [\"derive\"] }\n");
        write(".cargo/config.toml", "[env]\nSKY = \"dark\"\n");
        write("src/main.rs", "fn main() {}\n");
        let options = Options { folder: folder.clone(), features: vec!["stars".to_string()], ..Options::default() };
        let (said, all) = CargoSaid::ask(&options, None, &|_| ()).unwrap();
        let metadata: Metadata = Metadata::of(&said, &options).unwrap();
        let anew: Crates = Crates::ask(&options, &metadata, all.clone(), None).unwrap();
        assert!(anew.env.contains(&("SKY".to_string(), "dark".to_string())) && anew.cfg.len() > 10 && anew.all.len() > 10);
        assert!(anew.cfg.iter().any(|words| words == "target_has_threads"), "{:?}", anew.cfg);
        // Once with cargo asked about the standard library, and once without.
        for _ in 0..2 {
            assert!(anew.workspace_of(all.clone(), &metadata.host).is_some());
            assert_eq!(Crates::ask(&options, &metadata, all.clone(), Some(&anew)).unwrap(), anew);
        }
        let again: CargoSaid = CargoSaid::ask(&options, Some(&said), &|_| ()).unwrap().0;
        assert_eq!(again, said);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// Red when all code is made again some seconds after a compiled crate went live,
    /// with the next answer of cargo.
    #[test]
    fn a_crate_uses_the_same_live_and_compiled() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-crates-live-{}", std::process::id()));
        let write = |name: &str, more: &str| {
            std::fs::create_dir_all(folder.join(name).join("src")).unwrap();
            std::fs::write(folder.join(name).join("Cargo.toml"), format!("[package]\nname = \"{name}\"\nedition = \"2024\"\n{more}")).unwrap();
            std::fs::write(folder.join(name).join("src/lib.rs"), "").unwrap();
        };
        write("app", "[dependencies]\nengine = { path = \"../engine\" }\n[package.metadata.rinko]\ncompiled = [\"engine\"]\n");
        write("engine", "[dependencies]\nwords = { path = \"../words\" }\nlooks = { path = \"../looks\" }\n[dev-dependencies]\nbench = { path = \"../bench\" }\n");
        ["words", "looks", "bench"].iter().for_each(|name| write(name, ""));
        std::fs::write(folder.join("Cargo.toml"), "[workspace]\nresolver = \"3\"\nmembers = [\"app\", \"engine\", \"words\", \"looks\", \"bench\"]\n").unwrap();
        let with = |changed: Changed| Crates::read(&Options { purpose: Purpose::Test, folder: folder.join("app"), changed, ..Options::default() }).unwrap();
        let ((live, crates_live), (compiled, crates_compiled)) = (with(Changed::GoesLive { with: vec!["engine".to_string()] }), with(Changed::IsCompiled));
        assert_eq!((live.also_live.as_slice(), compiled.also_live.as_slice()), (["engine".to_string()].as_slice(), [].as_slice()));
        assert_eq!(crates_live, crates_compiled);
        std::fs::remove_dir_all(&folder).unwrap();
    }
}
