//! What cargo knows about the project: which crates are its own, and which
//! dependencies the player has to hold.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use rustc_hash::FxHashMap;
use serde_json::Value;

use super::compiled::{Changed, can_run_live, player_folder, player_program};
use super::features;
use super::files;
use super::graph::{Dependency, Graph, Package, name_and_version, packages_by_id, text};
use super::manifest;
use super::own_tables::OwnTables;
use super::quick::Quick;
use super::targets::{self, RootCrate};
use crate::build_folder::{BuildFolder, BuildNews};
use crate::tools::{self, CargoNews};
use crate::written::number_of;

/// How a project is loaded.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// `testing` sets it itself.
    #[doc(hidden)]
    pub purpose: Purpose,
    /// The folder with the project's `Cargo.toml`.
    pub folder: PathBuf,
    /// Which program of the package runs. `None`: its only one.
    pub program: Option<String>,
    /// Which packages of the workspace are tested. Empty: the one in `folder`,
    /// or where there is none, those the workspace has cargo take.
    pub packages: Vec<String>,
    /// Whether the tests of the workspace's packages run too that those use and
    /// that run live with them (`Graph::live_packages`).
    pub tests_all_live: bool,
    /// Features to turn on, as with `cargo run --features`.
    pub features: Vec<String>,
    /// More arguments for cargo, such as `--config`.
    pub cargo_args: Vec<String>,
    #[doc(hidden)]
    pub changed: Changed,
    /// The folder the crates are built in. `None`: the one that all projects of
    /// this computer's user share.
    pub builds_in: Option<PathBuf>,
}

impl Options {
    pub fn build_folder<'a>(&self, on_news: &'a dyn Fn(BuildNews<'_>)) -> Result<BuildFolder<'a>, String> {
        match &self.builds_in {
            Some(folder) => Ok(BuildFolder::at(folder.clone(), on_news)),
            None => BuildFolder::of_user(on_news),
        }
    }

    /// For a test, which builds nothing among the person's own projects.
    #[cfg(test)]
    pub fn of_test(folder: &Path) -> Options {
        Options { folder: folder.to_path_buf(), builds_in: Some(crate::build_folder::of_tests()), ..Options::default() }
    }
}

/// What Rinko opens a project for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Purpose {
    /// To run one program of it, live.
    #[default]
    Run,
    /// To run its tests: in all programs that have any.
    Test,
}

/// The project as cargo resolved it.
#[derive(Clone, Debug)]
pub struct Metadata {
    pub purpose: Purpose,
    /// What `rustc -vV` says in the project's folder.
    pub rust: String,
    /// The computer's own target, such as `x86_64-pc-windows-msvc`.
    pub host: String,
    /// The packages whose programs run.
    pub packages: Vec<String>,
    /// Cargo's ids for them. Needed where cargo is asked for them: what a crate's own
    /// tests use can use that crate again, in another version.
    pub package_ids: Vec<String>,
    /// One to run, or all with tests and those that a test can start.
    pub programs: Vec<RootCrate>,
    pub target_dir: PathBuf,
    pub workspace_root: PathBuf,
    /// Folders of the packages Rinko makes everything of.
    pub live_folders: Vec<PathBuf>,
    /// Names of those among them that a `Cargo.toml` asks to have compiled: their
    /// source changed, or that of a package they use (`compiled`).
    pub also_live: Vec<String>,
    /// Folders of the packages of this computer that cargo makes the build scripts
    /// and macros of those with.
    pub builds_with: Vec<PathBuf>,
    /// The player's dependencies: everything the live packages use, in the
    /// versions and with the features cargo chose.
    pub compiled: Vec<CompiledPackage>,
    /// `[patch]` tables of the workspace, for the player.
    pub extra_tables: String,
    /// Features that dependencies want in a live program: `turbodot/live`.
    /// Every call of cargo gets them.
    pub wanted_features: Vec<String>,
    pub quick: Quick,
    pub own_tables: OwnTables,
    /// Every package's folder, by cargo's id for it.
    pub folders: FxHashMap<String, PathBuf>,
    /// What the code of each package of this computer may name, by its folder: not
    /// what only its build script uses.
    ///
    /// Of the compiled ones too: `Crates` stay the same when one of them goes live.
    pub uses: FxHashMap<PathBuf, Vec<Use>>,
    /// The packages as cargo described them, by folder.
    described: FxHashMap<PathBuf, Value>,
    /// The folders of the program's packages, those of others too.
    in_program: Vec<PathBuf>,
    /// Which features cargo turned on, by folder.
    pub features: FxHashMap<PathBuf, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledPackage {
    pub package: String,
    pub version: String,
    pub path: Option<PathBuf>,
    /// Which git repository it is from, as `Cargo.toml` says it:
    /// `git = "https://…", rev = "5b4d556"`.
    pub git: Option<String>,
    pub features: Vec<String>,
    /// The function the player's `main` hands over to, relative to the crate:
    /// `live::run`. From the package's own `[package.metadata.rinko]`.
    pub run: Option<String>,
}

/// A crate a package names.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    /// The name code uses it by.
    pub name: String,
    pub folder: PathBuf,
    /// Only the package's tests name it (`[dev-dependencies]`).
    pub is_for_tests: bool,
}

/// The answer of `cargo metadata`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CargoSaid {
    json: String,
    /// `Metadata::wanted_features`, with which it was asked.
    wanted_features: Vec<String>,
}

rinko_player::encoded_structs! {
    CargoSaid { json, wanted_features }
}

impl CargoSaid {
    /// Asks cargo. `[package.metadata.rinko]` of a dependency may name
    /// `features` it wants in a program that runs live: those are asked for in
    /// a second round. Tests get what cargo gives them.
    ///
    /// `before`: an earlier answer. The features it was asked with are most
    /// often still the wanted ones, and one round is enough.
    ///
    /// `on_news`: what cargo gets from the network on the way.
    ///
    /// Returns with it what cargo says of the whole workspace.
    pub fn ask(options: &Options, before: Option<&CargoSaid>, on_news: &dyn Fn(CargoNews<'_>)) -> Result<(CargoSaid, Value), String> {
        let as_before = before.map(|before| before.wanted_features.clone()).filter(|wanted| !wanted.is_empty()).and_then(|wanted| Some((ask_cargo(options, &wanted, on_news).ok()?, wanted)));
        let as_before = as_before.filter(|(json, wanted)| wanted_features(json, options).is_ok_and(|now| now == *wanted));
        let (json, wanted_features) = as_before.map_or_else(|| ask_twice(options, on_news), Ok)?;
        let roots_in = |json: &Value, options: &Options| -> Result<Vec<String>, String> { Ok(root_packages(json, &packages_by_id(json), options)?.into_iter().map(str::to_string).collect()) };
        let mut roots: Vec<String> = roots_in(&json, &Options { tests_all_live: false, ..options.clone() })?;
        loop {
            let mut narrow: Value = json.clone();
            features::narrow(&mut narrow, &roots, options, &wanted_features)?;
            // Which packages one uses is known only of those that are built.
            let more: Vec<String> = roots_in(&narrow, options)?.into_iter().filter(|one| !roots.contains(one)).collect();
            if more.is_empty() {
                return Ok((CargoSaid { json: narrow.to_string(), wanted_features }, json));
            }
            roots.extend(more);
        }
    }
}

/// `Metadata::wanted_features`, by what cargo says with or without them.
fn wanted_features(json: &Value, options: &Options) -> Result<Vec<String>, String> {
    let mut wanted: Vec<String> = Vec::new();
    if options.purpose == Purpose::Run {
        check_turbodot(json)?;
        check_root_has_turbodot(json, options)?;
        wanted = live_features(json, options)?;
    }
    wanted.extend(options.features.iter().cloned());
    Ok(wanted)
}

fn ask_twice(options: &Options, on_news: &dyn Fn(CargoNews<'_>)) -> Result<(Value, Vec<String>), String> {
    let first: Value = ask_cargo(options, &[], on_news)?;
    let wanted: Vec<String> = wanted_features(&first, options)?;
    Ok((if wanted.is_empty() { first } else { ask_cargo(options, &wanted, on_news)? }, wanted))
}

impl Metadata {
    #[cfg(test)]
    pub fn read(options: &Options) -> Result<Metadata, String> {
        Metadata::of(&CargoSaid::ask(options, None, &|_| ())?.0, options)
    }

    pub fn of(said: &CargoSaid, options: &Options) -> Result<Metadata, String> {
        let json: Value = serde_json::from_str(&said.json).map_err(|why| format!("cargo's answer: {why}"))?;
        Metadata::from_json(&json, options, said.wanted_features.clone())
    }

    fn from_json(json: &Value, options: &Options, wanted_features: Vec<String>) -> Result<Metadata, String> {
        let purpose: Purpose = options.purpose;
        let packages: FxHashMap<&str, Package<'_>> = packages_by_id(json);
        let roots: Vec<&str> = root_packages(json, &packages, options)?;
        let names: Vec<String> = roots.iter().map(|root| text(&packages[root].value["name"])).collect();
        let target_dir: PathBuf = PathBuf::from(text(&json["target_directory"]));
        let graph = Graph { json, packages: &packages, roots: &roots, also_live: &[], purpose };
        let live_anyway: Vec<&str> = graph.live_packages();
        let changed: Vec<String> = options.changed.names(&player_folder(&rinko_folder_in(&target_dir), purpose, &names, true), |file| package_with(packages.values().map(|one| (&one.folder, one.value)), file));
        let with_changed: Vec<&str> = Graph { also_live: &changed, ..graph }.live_packages();
        let can_all_run: bool = with_changed.iter().filter(|id| !live_anyway.contains(id)).all(|id| !graph.uses_other_player_crate(id) && can_run_live(&packages[id].folder));
        let live: Vec<&str> = if can_all_run { with_changed } else { live_anyway.clone() };
        let programs: Vec<RootCrate> = match purpose {
            Purpose::Run => vec![targets::program_to_run(packages[roots[0]].value, &features_of(json, roots[0]), options)?],
            Purpose::Test => roots.iter().flat_map(|id| targets::programs_with_tests(packages[id].value, &features_of(json, id))).collect(),
        };
        let workspace_root: PathBuf = PathBuf::from(text(&json["workspace_root"]));
        let rust: String = tools::rustc_version(&options.folder)?;
        let folder_of = |id: &str| packages[id].folder.clone();
        let own_tables = OwnTables::of(&workspace_root, &options.folder);
        let uses_of = |id: &str| graph.dependencies(id).into_iter().map(|one| Use { name: one.name, folder: folder_of(one.id), is_for_tests: one.is_for_tests }).collect();
        Ok(Metadata {
            purpose,
            host: tools::host_of(&rust)?.to_string(),
            rust,
            packages: names,
            package_ids: roots.iter().map(|root| root.to_string()).collect(),
            programs,
            wanted_features,
            quick: Quick::of(&graph, &live, &own_tables),
            own_tables,
            folders: packages.iter().map(|(id, package)| (id.to_string(), package.folder.clone())).collect(),
            uses: graph.program_here().into_iter().map(|id| (folder_of(id), uses_of(id))).collect(),
            described: packages.values().map(|package| (package.folder.clone(), package.value.clone())).collect(),
            features: packages.iter().map(|(id, package)| (package.folder.clone(), features_of(json, id))).collect(),
            target_dir,
            also_live: live.iter().filter(|id| !live_anyway.contains(id)).map(|id| text(&packages[id].value["name"])).collect(),
            live_folders: live.iter().map(|id| folder_of(id)).collect(),
            builds_with: graph.builds_with_here(&live).into_iter().map(folder_of).collect(),
            in_program: graph.whole_program().into_iter().map(folder_of).collect(),
            compiled: graph.used_by(&live).into_iter().map(|id| compiled_package(json, &packages, id)).collect(),
            extra_tables: manifest::extra_tables(&workspace_root)?,
            workspace_root,
        })
    }
}

impl Metadata {
    /// The function of the package in this folder that takes new values of the
    /// project's types, relative to its crate: `live::convert`. From its own
    /// `[package.metadata.rinko]`.
    pub fn convert_of(&self, folder: &Path) -> Option<&str> {
        self.described.get(folder)?["metadata"]["rinko"]["convert"].as_str()
    }

    /// Where a relative path starts: the folder of the only package, or of the
    /// workspace.
    pub fn folder(&self) -> &Path {
        match (self.packages.as_slice(), self.programs.first()) {
            ([_], Some(program)) => &program.folder,
            _ => &self.workspace_root,
        }
    }

    /// Where Rinko keeps what it builds.
    pub fn rinko_folder(&self) -> PathBuf {
        rinko_folder_in(&self.target_dir)
    }

    /// Where the files are of the player that lacks `also_live`.
    pub fn player_folder(&self) -> PathBuf {
        player_folder(&self.rinko_folder(), self.purpose, &self.packages, self.also_live.is_empty())
    }

    /// Where the program of that player lies.
    pub fn player_program(&self) -> PathBuf {
        let folder: PathBuf = player_folder(&self.rinko_folder(), self.purpose, &self.packages, true);
        let name: Cow<'_, str> = match (self.purpose, self.programs.first()) {
            (Purpose::Run, Some(program)) => program.name.as_str().into(),
            _ => folder.file_name().unwrap_or_default().to_string_lossy(),
        };
        player_program(&folder, &name, self.also_live.is_empty())
    }

    /// For another look at the project while its program runs.
    pub fn changed(&self) -> Changed {
        Changed::GoesLive { with: self.also_live.clone() }
    }

    /// Where a program lies that a test can start: `env!("CARGO_BIN_EXE_…")`.
    pub fn program_to_start(&self, program: &RootCrate) -> PathBuf {
        self.folder_of_programs(program).join(&program.name).with_extension(std::env::consts::EXE_EXTENSION)
    }

    /// Where the player lies that runs this program's tests:
    /// `deps/my_app-9c1f2e7a03b64d58.exe`, with a name and a place as cargo's
    /// have. Some tests look for themselves by it, or for other programs from
    /// there.
    pub fn program_of_tests(&self, program: &RootCrate) -> PathBuf {
        let name: String = format!("{}-{:016x}", program.name.replace('-', "_"), number_of(&(&program.source, program.is_test)));
        self.folder_of_programs(program).join("deps").join(name).with_extension(std::env::consts::EXE_EXTENSION)
    }

    /// Where the code of the program's tests lies for one that starts its own
    /// program again (`rinko_player::message::TESTS`).
    pub fn file_of_tests(&self, program: &RootCrate) -> PathBuf {
        self.program_of_tests(program).with_extension("tests")
    }

    fn folder_of_programs(&self, program: &RootCrate) -> PathBuf {
        self.rinko_folder().join("programs").join(&program.package)
    }

    /// What cargo tells the files in `tests/` of the package in this folder,
    /// more than it tells every crate.
    pub fn env_of_tests(&self, folder: &Path) -> Vec<(String, String)> {
        let programs = self.programs.iter().filter(|one| !one.is_test && one.folder == folder);
        let places = programs.map(|one| (format!("CARGO_BIN_EXE_{}", one.name), self.program_to_start(one).display().to_string()));
        places.chain([("CARGO_TARGET_TMPDIR".to_string(), self.test_folder().display().to_string())]).collect()
    }

    /// A folder tests may write to: cargo's own.
    pub fn test_folder(&self) -> PathBuf {
        self.target_dir.join("tmp")
    }

    /// Where the project's packages have the crate `rinko-player` from
    /// (`patch_name`). An error: the program needs a newer one than Rinko brings.
    ///
    /// What another package of the workspace needs is no error: Rinko's own is
    /// beside Storvald, needs the newest one, and is not in the Storvald that runs
    /// live.
    pub fn player_crate_places(&self) -> Result<Vec<String>, String> {
        manifest::check_player_crate(self.in_program.iter().filter_map(|folder| self.described.get(folder)))?;
        Ok(manifest::player_crate_places(self.described.values()))
    }

    /// Folders of the packages that are neither from a registry nor from a
    /// repository.
    pub fn local_folders(&self) -> impl Iterator<Item = &PathBuf> {
        self.described.iter().filter(|(_, about)| about["source"].is_null()).map(|(folder, _)| folder)
    }

    /// The packages in the folder of the workspace, as `app@0.1.0`.
    pub fn workspace_packages(&self) -> Vec<String> {
        let mut names: Vec<String> = self.local_folders().filter(|folder| folder.starts_with(&self.workspace_root)).map(|folder| name_and_version(&self.described[folder])).collect();
        names.sort();
        names
    }

    /// The packages Rinko makes everything of, as `app@0.1.0`.
    pub fn live_packages(&self) -> Vec<String> {
        self.live_folders.iter().filter_map(|folder| self.described.get(folder)).map(name_and_version).collect()
    }

    /// The name of the package on this computer that the file belongs to.
    pub fn package_of(&self, file: &Path) -> Option<String> {
        package_with(self.described.iter(), file)
    }

    /// Whether the package in this folder is on this computer (`local_folders`).
    pub fn is_local(&self, folder: &Path) -> bool {
        self.described.get(folder).is_some_and(|about| about["source"].is_null())
    }

    /// Folders of the packages on this computer that Rinko does not make code
    /// of. A build script can be made with them.
    pub fn other_folders(&self) -> impl Iterator<Item = &PathBuf> {
        self.local_folders().filter(|folder| !self.live_folders.contains(folder))
    }

    /// The source file of the package's build script (`custom-build`) or
    /// procedural macros (`proc-macro`), when it has any.
    pub fn target_source(&self, folder: &Path, kind: &str) -> Option<PathBuf> {
        let mut targets = self.described.get(folder)?["targets"].as_array()?.iter();
        let target: &Value = targets.find(|target| target["kind"].as_array().is_some_and(|kinds| kinds.iter().any(|one| one == kind)))?;
        target["src_path"].as_str().map(PathBuf::from)
    }

    /// The environment cargo gives a package's build script, but for
    /// `OUT_DIR`.
    ///
    /// `cfg`: what `rustc --print cfg` says.
    pub fn script_env(&self, folder: &Path, cfg: &str) -> Result<Vec<(String, String)>, String> {
        let host: String = self.host.clone();
        let name_of = |words: &str| words.to_uppercase().replace(['-', '.'], "_");
        let mut env: Vec<(String, String)> = self.package_env(folder)?;
        let mut set = |name: &str, value: String| env.push((name.to_string(), value));
        set("RUSTC", "rustc".into());
        set("TARGET", host.clone());
        set("HOST", host);
        set("PROFILE", "debug".into());
        set("DEBUG", "true".into());
        set("OPT_LEVEL", "0".into());
        set("NUM_JOBS", std::thread::available_parallelism().map_or(1, |it| it.get()).to_string());
        set("CARGO_ENCODED_RUSTFLAGS", String::new());
        for feature in self.features.get(folder).into_iter().flatten() {
            set(&format!("CARGO_FEATURE_{}", name_of(feature)), "1".into());
        }
        for (name, values) in cfg_values(cfg) {
            set(&format!("CARGO_CFG_{}", name_of(&name)), values.join(","));
        }
        Ok(env)
    }

    /// What cargo tells everything it runs about the package: a build script,
    /// a program, a test.
    pub fn package_env(&self, folder: &Path) -> Result<Vec<(String, String)>, String> {
        let package: &Value = self.described.get(folder).ok_or("no such package")?;
        let mut env: Vec<(String, String)> = Vec::new();
        let mut set = |name: &str, value: String| env.push((name.to_string(), value));
        set("CARGO", tools::cargo_program().display().to_string());
        set("CARGO_MANIFEST_DIR", folder.display().to_string());
        set("CARGO_MANIFEST_PATH", text(&package["manifest_path"]));
        let version: String = text(&package["version"]);
        let mut numbers = version.split(['.', '-', '+']);
        set("CARGO_PKG_NAME", text(&package["name"]));
        for name in ["MAJOR", "MINOR", "PATCH"] {
            set(&format!("CARGO_PKG_VERSION_{name}"), numbers.next().unwrap_or("0").to_string());
        }
        set("CARGO_PKG_VERSION_PRE", version.split_once('-').map_or("", |(_, it)| it.split('+').next().unwrap_or("")).to_string());
        set("CARGO_PKG_VERSION", version.clone());
        for name in ["description", "homepage", "repository", "license", "license_file", "rust_version", "readme"] {
            set(&format!("CARGO_PKG_{}", name.to_uppercase()), text(&package[name]));
        }
        set("CARGO_PKG_AUTHORS", package["authors"].as_array().into_iter().flatten().map(text).collect::<Vec<_>>().join(":"));
        Ok(env)
    }
}

/// Each name that `rustc --print cfg` says, with its values.
fn cfg_values(cfg: &str) -> BTreeMap<String, Vec<String>> {
    let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in cfg.lines() {
        let (name, value) = line.split_once('=').unwrap_or((line, ""));
        let values: &mut Vec<String> = all.entry(name.to_string()).or_default();
        values.extend(Some(value.trim_matches('"').to_string()).filter(|it| !it.is_empty()));
    }
    all
}

fn ask_cargo(options: &Options, features: &[String], on_news: &dyn Fn(CargoNews<'_>)) -> Result<Value, String> {
    let rust: String = tools::rustc_version(&options.folder)?;
    let mut command: Command = cargo("metadata", options);
    command.args(["--format-version", "1", "--filter-platform", tools::host_of(&rust)?]);
    for feature in features {
        command.args(["--features", feature]);
    }
    serde_json::from_slice(&stdout_of(tools::run_telling(&mut command, on_news)?)?).map_err(|why| format!("cargo's answer: {why}"))
}

/// Cargo with this command, in the project's folder.
pub fn cargo(name: &str, options: &Options) -> Command {
    let mut command: Command = tools::cargo(name, &options.folder);
    command.args(&options.cargo_args);
    command
}

/// What cargo prints. An error: what it says, and nothing before it.
pub fn output_of(command: &mut Command) -> Result<Vec<u8>, String> {
    stdout_of(tools::run(command)?)
}

fn stdout_of(output: Output) -> Result<Vec<u8>, String> {
    match output.status.success() {
        true => Ok(output.stdout),
        false => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
    }
}

/// The packages whose programs run.
fn root_packages<'a>(json: &'a Value, packages: &FxHashMap<&'a str, Package<'a>>, options: &Options) -> Result<Vec<&'a str>, String> {
    match options.purpose {
        Purpose::Run => Ok(vec![root_package(json, packages, options)?]),
        Purpose::Test => tested_packages(json, packages, options),
    }
}

/// The package in the project's folder.
fn root_package<'a>(json: &'a Value, packages: &FxHashMap<&'a str, Package<'a>>, options: &Options) -> Result<&'a str, String> {
    if let Some(id) = json["resolve"]["root"].as_str() {
        return Ok(id);
    }
    let folder: PathBuf = options.folder.canonicalize().map_err(|why| format!("{}: {why}", options.folder.display()))?;
    let found = packages.iter().find(|(_, package)| package.folder.canonicalize().is_ok_and(|it| it == folder));
    found.map(|(id, _)| *id).ok_or_else(|| format!("{} holds a workspace and no program: open the folder of one of its packages", options.folder.display()))
}

/// The packages whose tests run: those that are named, and with
/// `tests_all_live` those of the workspace that run live with them.
fn tested_packages<'a>(json: &'a Value, packages: &FxHashMap<&'a str, Package<'a>>, options: &Options) -> Result<Vec<&'a str>, String> {
    let members: Vec<&str> = ids(&json["workspace_members"]);
    let named: Vec<&str> = named_packages(json, &members, packages, options)?;
    if !options.tests_all_live {
        return Ok(named);
    }
    let live: Vec<&str> = Graph { json, packages, roots: &named, also_live: &[], purpose: Purpose::Run }.live_packages();
    Ok(live.into_iter().filter(|id| members.contains(id)).collect())
}

/// Those `options` names, the one in its folder, or those the workspace has
/// cargo take when nobody names any.
fn named_packages<'a>(json: &'a Value, members: &[&'a str], packages: &FxHashMap<&'a str, Package<'a>>, options: &Options) -> Result<Vec<&'a str>, String> {
    if !options.packages.is_empty() {
        let find = |name: &String| members.iter().copied().find(|id| packages[id].value["name"] == name.as_str()).ok_or_else(|| format!("the workspace has no package `{name}`"));
        return options.packages.iter().map(find).collect();
    }
    match root_package(json, packages, options) {
        Ok(root) => Ok(vec![root]),
        Err(_) => Some(ids(&json["workspace_default_members"])).filter(|all| !all.is_empty()).ok_or_else(|| format!("{} has no package", options.folder.display())),
    }
}

fn rinko_folder_in(target_dir: &Path) -> PathBuf {
    target_dir.join("rinko")
}

/// The name of the package of this computer that has the file. `packages`: with
/// their folders.
fn package_with<'p>(packages: impl Iterator<Item = (&'p PathBuf, &'p Value)>, file: &Path) -> Option<String> {
    let here = packages.filter(|(folder, about)| about["source"].is_null() && files::is_in(file, folder));
    // One package can lie in the folder of another.
    here.max_by_key(|(folder, _)| folder.components().count()).map(|(_, about)| text(&about["name"]))
}

fn ids(list: &Value) -> Vec<&str> {
    list.as_array().into_iter().flatten().filter_map(Value::as_str).collect()
}

/// The folder of the package `name`, in the workspace that `folder` is in.
/// `None`: there is none, or cargo can't say. It does when it is asked for the
/// project.
pub fn folder_of_package(folder: &Path, name: &str) -> Option<PathBuf> {
    let said: Vec<u8> = output_of(tools::cargo("metadata", folder).args(["--no-deps", "--format-version", "1"])).ok()?;
    let said: Value = serde_json::from_slice(&said).ok()?;
    packages_by_id(&said).into_values().find(|package| package.value["name"] == name).map(|package| package.folder)
}

fn features_of(json: &Value, id: &str) -> Vec<String> {
    let mut nodes = json["resolve"]["nodes"].as_array().into_iter().flatten();
    let node: Option<&Value> = nodes.find(|node| node["id"].as_str() == Some(id));
    node.and_then(|node| node["features"].as_array()).into_iter().flatten().map(text).collect()
}

fn compiled_package(json: &Value, packages: &FxHashMap<&str, Package<'_>>, id: &str) -> CompiledPackage {
    let package = &packages[id];
    CompiledPackage {
        package: text(&package.value["name"]),
        version: text(&package.value["version"]),
        path: package.value["source"].is_null().then(|| package.folder.clone()),
        git: package.value["source"].as_str().and_then(manifest::git_words),
        features: features_of(json, id),
        run: package.value["metadata"]["rinko"]["run"].as_str().map(str::to_string),
    }
}

/// `name/feature` for each feature a dependency of the root package wants in
/// a live program.
fn live_features(json: &Value, options: &Options) -> Result<Vec<String>, String> {
    let packages: FxHashMap<&str, Package<'_>> = packages_by_id(json);
    let root: &str = root_package(json, &packages, options)?;
    let declared: Vec<&Value> = packages[root].value["dependencies"].as_array().into_iter().flatten().collect();
    let mut found: Vec<String> = Vec::new();
    for Dependency { id, .. } in (Graph { json, packages: &packages, roots: &[root], also_live: &[], purpose: Purpose::Run }).dependencies(root) {
        let package: &Value = packages[id].value;
        let wanted: Vec<String> = package["metadata"]["rinko"]["features"].as_array().into_iter().flatten().map(text).collect();
        let Some(line) = declared.iter().find(|line| line["name"] == package["name"]) else { continue };
        let name: String = line["rename"].as_str().map_or_else(|| text(&line["name"]), str::to_string);
        found.extend(wanted.into_iter().map(|feature| format!("{name}/{feature}")));
    }
    Ok(found)
}

/// The first release of TurboDot whose programs run live.
const FIRST_TURBODOT: &str = "0.7.1";

/// An error for a TurboDot from before a program could run live: with it the
/// program would open a window of its own, and never take a change.
fn check_turbodot(json: &Value) -> Result<(), String> {
    let mut packages = json["packages"].as_array().into_iter().flatten();
    match packages.find(|one| one["name"] == "turbodot" && one["metadata"]["rinko"]["run"].is_null()) {
        None => Ok(()),
        Some(old) => Err(format!("Run live needs TurboDot {FIRST_TURBODOT} or newer. This project uses {}.", text(&old["version"]))),
    }
}

/// An error where only an inner crate of the project uses TurboDot. Cargo turns
/// on a feature (`turbodot/live`) of what the root package names itself, and of
/// nothing deeper.
fn check_root_has_turbodot(json: &Value, options: &Options) -> Result<(), String> {
    let packages: FxHashMap<&str, Package<'_>> = packages_by_id(json);
    let root: &str = root_package(json, &packages, options)?;
    let graph = Graph { json, packages: &packages, roots: &[root], also_live: &[], purpose: Purpose::Run };
    let used_by = |id: &str| graph.dependencies(id).into_iter().map(|used| packages[used.id].value).find(|used| used["metadata"]["rinko"]["run"].is_string());
    if used_by(root).is_some() {
        return Ok(());
    }
    match graph.live_packages().into_iter().find_map(|id| Some((id, used_by(id)?))) {
        None => Ok(()),
        Some((user, used)) => {
            let [root, user, used] = [packages[root].value, packages[user].value, used].map(|package| text(&package["name"]));
            Err(format!("To use Run live, add `{used}` to the Cargo.toml of `{root}`. Only `{user}` lists `{used}` now."))
        }
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_turbodot_that_cannot_run_live_is_named() {
        let with = |about: Value| check_turbodot(&json!({ "packages": [{ "name": "log", "version": "0.4.1" }, about] }));
        assert_eq!(with(json!({ "name": "turbodot", "version": "0.7.0", "metadata": null })).unwrap_err(), "Run live needs TurboDot 0.7.1 or newer. This project uses 0.7.0.");
        assert_eq!(with(json!({ "name": "turbodot", "version": "0.7.0", "metadata": { "rinko": { "run": "live::run" } } })), Ok(()));
        assert_eq!(with(json!({ "name": "serde", "version": "1.0.0", "metadata": null })), Ok(()));
    }

    #[test]
    fn only_the_program_itself_can_need_a_newer_rinko() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-newer-player-{}", std::process::id()));
        let write = |name: &str, version: &str, more: &str| {
            std::fs::create_dir_all(folder.join(name).join("src")).unwrap();
            std::fs::write(folder.join(name).join("Cargo.toml"), format!("[package]\nname = \"{name}\"\nversion = \"{version}\"\nedition = \"2024\"\n\n[dependencies]\n{more}")).unwrap();
            for file in ["lib.rs", "main.rs"] {
                std::fs::write(folder.join(name).join("src").join(file), "fn main() {}\n").unwrap();
            }
        };
        write("app", "1.0.0", "");
        write("tool", "1.0.0", "rinko-player = { path = \"../rinko-player\", version = \"=99.0.0\" }\n");
        write("rinko-player", "99.0.0", "");
        std::fs::write(folder.join("Cargo.toml"), "[workspace]\nresolver = \"2\"\nmembers = [\"app\", \"tool\", \"rinko-player\"]\n").unwrap();
        let places = |name: &str| Metadata::read(&Options { folder: folder.join(name), ..Options::default() }).unwrap().player_crate_places();
        assert_eq!(places("app").unwrap().len(), 1);
        assert!(places("tool").unwrap_err().contains("newer Rinko"));
        std::fs::remove_dir_all(&folder).unwrap();
    }

    /// Red when no test runs of a crate that the program uses, or one does that it
    /// is built without: `sounds` is on for `tool` alone.
    #[test]
    fn what_runs_live_is_tested() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-tests-live-{}", std::process::id()));
        let write = |name: &str, more: &str| {
            std::fs::create_dir_all(folder.join(name).join("src")).unwrap();
            std::fs::write(folder.join(name).join("Cargo.toml"), format!("[package]\nname = \"{name}\"\nedition = \"2024\"\n\n[dependencies]\n{more}")).unwrap();
            std::fs::write(folder.join(name).join("src/lib.rs"), "").unwrap();
        };
        write("app", "rules = { path = \"../rules\" }\nengine = { path = \"../engine\" }\n\n[package.metadata.rinko]\ncompiled = [\"engine\"]\n");
        write("rules", "words = { path = \"../words\" }\nsounds = { path = \"../sounds\", optional = true }\n");
        write("tool", "rules = { path = \"../rules\", features = [\"sounds\"] }\n");
        ["words", "sounds", "engine"].iter().for_each(|name| write(name, ""));
        std::fs::write(folder.join("Cargo.toml"), "[workspace]\nresolver = \"3\"\nmembers = [\"app\", \"rules\", \"tool\", \"words\", \"sounds\", \"engine\"]\n").unwrap();

        let tested = |tests_all_live: bool| Metadata::read(&Options { purpose: Purpose::Test, folder: folder.join("app"), tests_all_live, ..Options::default() }).unwrap().packages;
        assert_eq!(tested(false), ["app"]);
        assert_eq!(tested(true), ["app", "rules", "words"]);
        // cargo says `/private/var` for a Mac's `/var`.
        let whole = |folder: PathBuf| folder.canonicalize().unwrap();
        assert_eq!(["rules", "gone"].map(|name| folder_of_package(&folder, name).map(whole)), [Some(whole(folder.join("rules"))), None]);
        std::fs::remove_dir_all(&folder).unwrap();
    }

    #[test]
    fn turbodot_in_an_inner_crate_alone_is_named() {
        let package = |name: &str, rinko: Value| json!({ "id": name, "name": name, "source": null, "manifest_path": format!("/{name}/Cargo.toml"), "metadata": { "rinko": rinko } });
        let check = |of_game: &[&str]| {
            let uses = |id: &str, used: &[&str]| json!({ "id": id, "deps": used.iter().map(|used| json!({ "name": used, "pkg": used, "dep_kinds": [{ "kind": null }] })).collect::<Vec<_>>() });
            let packages = [package("game", json!({})), package("rules", json!({})), package("turbodot", json!({ "run": "live::run" }))];
            let nodes = [uses("game", of_game), uses("rules", &["turbodot"]), uses("turbodot", &[])];
            check_root_has_turbodot(&json!({ "packages": packages, "resolve": { "root": "game", "nodes": nodes } }), &Options::default())
        };
        assert_eq!(check(&["rules"]).unwrap_err(), "To use Run live, add `turbodot` to the Cargo.toml of `game`. Only `rules` lists `turbodot` now.");
        assert_eq!(check(&["rules", "turbodot"]), Ok(()));
        assert_eq!(check(&[]), Ok(()));
    }
}
