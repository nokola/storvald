//! What cargo knows about the project: which crates are its own, and which
//! dependencies the player has to hold.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;

use rustc_hash::FxHashMap;
use semver::{Version, VersionReq};
use serde_json::Value;

use super::features;
use super::graph::{Dependency, Graph, Package, name_and_version, packages_by_id, text};
use super::quick::Quick;
use super::targets::{self, RootCrate};
use crate::{player_source, tools};

/// How a project is loaded.
#[derive(Clone, Debug, Default)]
pub struct Options {
    pub purpose: Purpose,
    /// The folder with the project's `Cargo.toml`.
    pub folder: PathBuf,
    /// Which program of the package runs. `None`: its only one.
    pub program: Option<String>,
    /// Which packages of the workspace are tested. Empty: the one in `folder`,
    /// or where there is none, those the workspace has cargo take.
    pub packages: Vec<String>,
    /// Features to turn on, as with `cargo run --features`.
    pub features: Vec<String>,
    /// More arguments for cargo, such as `--config`.
    pub cargo_args: Vec<String>,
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
    /// One to run, or all with tests and those that a test can start.
    pub programs: Vec<RootCrate>,
    pub target_dir: PathBuf,
    pub workspace_root: PathBuf,
    /// Folders of the packages Rinko makes everything of.
    pub live_folders: Vec<PathBuf>,
    /// The player's dependencies: everything the live packages use, in the
    /// versions and with the features cargo chose.
    pub compiled: Vec<CompiledPackage>,
    /// `[patch]` tables of the workspace, for the player.
    pub extra_tables: String,
    /// Features that dependencies want in a live program: `turbodot/live`.
    /// Every call of cargo gets them.
    pub wanted_features: Vec<String>,
    pub quick: Quick,
    /// Every package's folder, by cargo's id for it.
    pub folders: FxHashMap<String, PathBuf>,
    /// What each live package's code may name, by its folder: not what only
    /// its build script uses.
    pub uses: FxHashMap<PathBuf, Vec<Use>>,
    /// The packages as cargo described them, by folder.
    described: FxHashMap<PathBuf, Value>,
    /// Which features cargo turned on, by folder.
    pub features: FxHashMap<PathBuf, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledPackage {
    /// The name live code uses it by.
    pub name: String,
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
#[derive(Clone, Debug, Default)]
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
    pub fn ask(options: &Options) -> Result<CargoSaid, String> {
        let first: Value = ask_cargo(options, &[])?;
        let mut wanted_features: Vec<String> = Vec::new();
        if options.purpose == Purpose::Run {
            check_turbodot(&first)?;
            check_root_has_turbodot(&first, options)?;
            wanted_features = live_features(&first, options)?;
        }
        wanted_features.extend(options.features.iter().cloned());
        let mut json: Value = if wanted_features.is_empty() { first } else { ask_cargo(options, &wanted_features)? };
        let roots: Vec<String> = root_packages(&json, &packages_by_id(&json), options)?.into_iter().map(str::to_string).collect();
        features::narrow(&mut json, &roots, options, &wanted_features)?;
        Ok(CargoSaid { json: json.to_string(), wanted_features })
    }
}

impl Metadata {
    #[cfg(test)]
    pub fn read(options: &Options) -> Result<Metadata, String> {
        Metadata::of(&CargoSaid::ask(options)?, options)
    }

    pub fn of(said: &CargoSaid, options: &Options) -> Result<Metadata, String> {
        let json: Value = serde_json::from_str(&said.json).map_err(|why| format!("cargo's answer: {why}"))?;
        Metadata::from_json(&json, options, said.wanted_features.clone())
    }

    fn from_json(json: &Value, options: &Options, wanted_features: Vec<String>) -> Result<Metadata, String> {
        let purpose: Purpose = options.purpose;
        let packages: FxHashMap<&str, Package<'_>> = packages_by_id(json);
        let roots: Vec<&str> = root_packages(json, &packages, options)?;
        let graph = Graph { json, packages: &packages, roots: &roots, purpose };
        let live: Vec<&str> = graph.live_packages();
        let programs: Vec<RootCrate> = match purpose {
            Purpose::Run => vec![targets::program_to_run(packages[roots[0]].value, &features_of(json, roots[0]), options)?],
            Purpose::Test => roots.iter().flat_map(|id| targets::programs_with_tests(packages[id].value, &features_of(json, id))).collect(),
        };
        let mut compiled: Vec<CompiledPackage> = Vec::new();
        for id in &live {
            for Dependency { name, id: dependency, .. } in graph.dependencies(id) {
                let found: CompiledPackage = compiled_package(json, &packages, name, dependency);
                if !live.contains(&dependency) && !compiled.contains(&found) {
                    compiled.push(found);
                }
            }
        }
        let workspace_root: PathBuf = PathBuf::from(text(&json["workspace_root"]));
        let rust: String = tools::rustc_version(&options.folder)?;
        let folder_of = |id: &str| packages[id].folder.clone();
        let uses_of = |id: &str| graph.dependencies(id).into_iter().map(|one| Use { name: one.name, folder: folder_of(one.id), is_for_tests: one.is_for_tests }).collect();
        Ok(Metadata {
            purpose,
            host: tools::host_of(&rust)?.to_string(),
            rust,
            packages: roots.iter().map(|root| text(&packages[root].value["name"])).collect(),
            programs,
            wanted_features,
            quick: Quick::of(&graph, &live),
            folders: packages.iter().map(|(id, package)| (id.to_string(), package.folder.clone())).collect(),
            uses: live.iter().map(|id| (folder_of(id), uses_of(id))).collect(),
            described: packages.values().map(|package| (package.folder.clone(), package.value.clone())).collect(),
            features: packages.iter().map(|(id, package)| (package.folder.clone(), features_of(json, id))).collect(),
            target_dir: PathBuf::from(text(&json["target_directory"])),
            live_folders: live.iter().map(|id| folder_of(id)).collect(),
            compiled,
            extra_tables: extra_tables(&workspace_root)?,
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
    pub fn own_dir(&self) -> PathBuf {
        self.target_dir.join("rinko")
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
        let mut number: DefaultHasher = DefaultHasher::new();
        (&program.source, program.is_test).hash(&mut number);
        let name: String = format!("{}-{:016x}", program.name.replace('-', "_"), number.finish());
        self.folder_of_programs(program).join("deps").join(name).with_extension(std::env::consts::EXE_EXTENSION)
    }

    /// Where the code of the program's tests lies for one that starts its own
    /// program again (`rinko_player::message::TESTS`).
    pub fn file_of_tests(&self, program: &RootCrate) -> PathBuf {
        self.program_of_tests(program).with_extension("tests")
    }

    fn folder_of_programs(&self, program: &RootCrate) -> PathBuf {
        self.own_dir().join("programs").join(&program.package)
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
    /// (`patch_name`). An error: one needs a newer one than Rinko brings.
    pub fn player_crate_places(&self) -> Result<Vec<String>, String> {
        player_crate_places_of(&self.described)
    }

    /// Folders of the packages that are neither from a registry nor from a
    /// repository.
    pub fn own_folders(&self) -> impl Iterator<Item = &PathBuf> {
        self.described.iter().filter(|(_, about)| about["source"].is_null()).map(|(folder, _)| folder)
    }

    /// The packages in the folder of the workspace, as `app@0.1.0`.
    pub fn workspace_packages(&self) -> Vec<String> {
        let mut names: Vec<String> = self.own_folders().filter(|folder| folder.starts_with(&self.workspace_root)).map(|folder| name_and_version(&self.described[folder])).collect();
        names.sort();
        names
    }

    /// The packages Rinko makes everything of, as `app@0.1.0`.
    pub fn live_packages(&self) -> Vec<String> {
        self.live_folders.iter().filter_map(|folder| self.described.get(folder)).map(name_and_version).collect()
    }

    /// Whether the package in this folder is on this computer (`own_folders`).
    pub fn is_own(&self, folder: &Path) -> bool {
        self.described.get(folder).is_some_and(|about| about["source"].is_null())
    }

    /// Folders of the packages on this computer that Rinko does not make code
    /// of. A build script can be made with them.
    pub fn other_folders(&self) -> impl Iterator<Item = &PathBuf> {
        self.own_folders().filter(|folder| !self.live_folders.contains(folder))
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
    pub fn script_env(&self, folder: &Path) -> Result<Vec<(String, String)>, String> {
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
        for (name, values) in cfg_values()? {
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
        set("CARGO", std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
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

/// `rustc --print cfg`: each name with its values.
fn cfg_values() -> Result<BTreeMap<String, Vec<String>>, String> {
    let output = Command::new("rustc").args(["--print", "cfg"]).output().map_err(|why| format!("rustc did not start: {why}"))?;
    let mut all: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for line in String::from_utf8_lossy(&output.stdout).lines() {
        let (name, value) = line.split_once('=').unwrap_or((line, ""));
        let values: &mut Vec<String> = all.entry(name.to_string()).or_default();
        values.extend(Some(value.trim_matches('"').to_string()).filter(|it| !it.is_empty()));
    }
    Ok(all)
}

fn ask_cargo(options: &Options, features: &[String]) -> Result<Value, String> {
    let rust: String = tools::rustc_version(&options.folder)?;
    let mut command: Command = cargo("metadata", options);
    command.args(["--format-version", "1", "--filter-platform", tools::host_of(&rust)?]);
    for feature in features {
        command.args(["--features", feature]);
    }
    serde_json::from_slice(&output_of(&mut command)?).map_err(|why| format!("cargo's answer: {why}"))
}

/// Cargo with this command, in the project's folder.
pub fn cargo(name: &str, options: &Options) -> Command {
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.arg(name).args(&options.cargo_args).current_dir(&options.folder);
    command
}

/// What cargo prints. An error: what it says about it.
pub fn output_of(command: &mut Command) -> Result<Vec<u8>, String> {
    let output = command.output().map_err(|why| tools::not_started(command, &why))?;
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

/// The packages whose tests run: those `options` names, the one in its folder,
/// or those the workspace has cargo take when nobody names any.
fn tested_packages<'a>(json: &'a Value, packages: &FxHashMap<&'a str, Package<'a>>, options: &Options) -> Result<Vec<&'a str>, String> {
    let ids = |list: &'a Value| -> Vec<&'a str> { list.as_array().into_iter().flatten().filter_map(Value::as_str).collect() };
    let members: Vec<&str> = ids(&json["workspace_members"]);
    if !options.packages.is_empty() {
        let find = |name: &String| members.iter().copied().find(|id| packages[id].value["name"] == name.as_str()).ok_or_else(|| format!("the workspace has no package `{name}`"));
        return options.packages.iter().map(find).collect();
    }
    match root_package(json, packages, options) {
        Ok(root) => Ok(vec![root]),
        Err(_) => Some(ids(&json["workspace_default_members"])).filter(|all| !all.is_empty()).ok_or_else(|| format!("{} has no package", options.folder.display())),
    }
}

fn features_of(json: &Value, id: &str) -> Vec<String> {
    let mut nodes = json["resolve"]["nodes"].as_array().into_iter().flatten();
    let node: Option<&Value> = nodes.find(|node| node["id"].as_str() == Some(id));
    node.and_then(|node| node["features"].as_array()).into_iter().flatten().map(text).collect()
}

fn compiled_package(json: &Value, packages: &FxHashMap<&str, Package<'_>>, name: String, id: &str) -> CompiledPackage {
    let package = &packages[id];
    CompiledPackage {
        name,
        package: text(&package.value["name"]),
        version: text(&package.value["version"]),
        path: package.value["source"].is_null().then(|| package.folder.clone()),
        git: package.value["source"].as_str().and_then(git_words),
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
    for Dependency { id, .. } in (Graph { json, packages: &packages, roots: &[root], purpose: Purpose::Run }).dependencies(root) {
        let package: &Value = packages[id].value;
        let wanted: Vec<String> = package["metadata"]["rinko"]["features"].as_array().into_iter().flatten().map(text).collect();
        let Some(line) = declared.iter().find(|line| line["name"] == package["name"]) else { continue };
        let name: String = line["rename"].as_str().map_or_else(|| text(&line["name"]), str::to_string);
        found.extend(wanted.into_iter().map(|feature| format!("{name}/{feature}")));
    }
    Ok(found)
}

/// An error for a TurboDot from before a program could run live: with it the
/// program would open a window of its own, and never take a change.
fn check_turbodot(json: &Value) -> Result<(), String> {
    let mut packages = json["packages"].as_array().into_iter().flatten();
    match packages.find(|one| one["name"] == "turbodot" && one["metadata"]["rinko"]["run"].is_null()) {
        None => Ok(()),
        Some(old) => Err(format!("Run live needs a newer TurboDot: this project has {}", text(&old["version"]))),
    }
}

/// An error where only an inner crate of the project uses TurboDot. Cargo turns
/// on a feature (`turbodot/live`) of what the root package names itself, and of
/// nothing deeper.
fn check_root_has_turbodot(json: &Value, options: &Options) -> Result<(), String> {
    let packages: FxHashMap<&str, Package<'_>> = packages_by_id(json);
    let root: &str = root_package(json, &packages, options)?;
    let graph = Graph { json, packages: &packages, roots: &[root], purpose: Purpose::Run };
    let used_by = |id: &str| graph.dependencies(id).into_iter().map(|used| packages[used.id].value).find(|used| used["metadata"]["rinko"]["run"].is_string());
    if used_by(root).is_some() {
        return Ok(());
    }
    match graph.live_packages().into_iter().find_map(|id| Some((id, used_by(id)?))) {
        None => Ok(()),
        Some((user, used)) => {
            let [root, user, used] = [packages[root].value, packages[user].value, used].map(|package| text(&package["name"]));
            Err(format!("Run live needs `{used}` in the Cargo.toml of `{root}` too: only `{user}` has it now"))
        }
    }
}

/// `packages`: as cargo described them, by folder. One that uses the crate
/// only with a feature that is off counts too.
fn player_crate_places_of(packages: &FxHashMap<PathBuf, Value>) -> Result<Vec<String>, String> {
    let named: Vec<&Value> = packages.values().flat_map(|about| about["dependencies"].as_array().into_iter().flatten()).filter(|one| one["name"] == "rinko-player").collect();
    named.iter().try_for_each(|one| check_version(&text(&one["req"])))?;
    let mut places: Vec<String> = named.iter().filter_map(|one| patch_name(one)).collect();
    places.sort();
    places.dedup();
    Ok(places)
}

/// Whether the `rinko-player` that Rinko brings will do where a package wants
/// it like this: `^0.1.0`. Cargo would add a second one where it doesn't.
fn check_version(wanted: &str) -> Result<(), String> {
    let own: &str = player_source::version();
    let will_do: bool = VersionReq::parse(wanted).is_ok_and(|wanted| Version::parse(own).is_ok_and(|own| wanted.matches(&own)));
    match will_do {
        true => Ok(()),
        false => Err(format!("this project needs a newer Rinko: one with `rinko-player` {}, and this one has {own}", wanted.trim_start_matches('^'))),
    }
}

/// What `[patch.…]` calls the place a dependency comes from: `crates-io`, or
/// the address of a git repository or a folder. `None`: another registry.
fn patch_name(dependency: &Value) -> Option<String> {
    match (dependency["source"].as_str(), dependency["path"].as_str()) {
        (Some(source), _) => match source.strip_prefix("git+") {
            Some(git) => git.split(['?', '#']).next().map(str::to_string),
            None => source.ends_with("github.com/rust-lang/crates.io-index").then(|| "crates-io".to_string()),
        },
        (None, folder) => folder.map(folder_address),
    }
}

/// `file:///D:/engine/rinko-player` for `D:\engine\rinko-player`, cargo's name
/// for it. Cargo writes a space and the like as an address has them itself.
fn folder_address(folder: &str) -> String {
    let folder: String = folder.replace('%', "%25").replace('#', "%23").replace('?', "%3F");
    let folder: String = if cfg!(windows) { folder.replace('\\', "/") } else { folder };
    // `//server/share` has the server where an address has it.
    let start: &str = match &folder {
        folder if folder.starts_with("//") => "file:",
        folder if folder.starts_with('/') => "file://",
        _ => "file:///",
    };
    format!("{start}{folder}")
}

/// The `[patch]` tables of the workspace's `Cargo.toml`, with paths that still
/// hold from another folder. Without one for `rinko-player`: the player has
/// its own.
fn extra_tables(workspace_root: &Path) -> Result<String, String> {
    let file: PathBuf = workspace_root.join("Cargo.toml");
    let words: String = std::fs::read_to_string(&file).map_err(|why| format!("{}: {why}", file.display()))?;
    let mut kept: Vec<String> = Vec::new();
    let mut is_kept: bool = false;
    for line in words.lines() {
        if line.starts_with('[') {
            is_kept = line.starts_with("[patch") && !line.contains("rinko-player");
        }
        if is_kept && !line.starts_with("rinko-player") {
            kept.push(with_full_path(line, workspace_root));
        }
    }
    Ok(kept.join("\n"))
}

/// `x = { path = "../x" }` with the folder written out.
fn with_full_path(line: &str, folder: &Path) -> String {
    let Some(at) = line.find("path") else { return line.to_string() };
    let Some(open) = line[at..].find('"').map(|it| at + it + 1) else { return line.to_string() };
    let Some(close) = line[open..].find('"').map(|it| open + it) else { return line.to_string() };
    let full: String = folder.join(&line[open..close]).display().to_string().replace('\\', "/");
    format!("{}{full}{}", &line[..open], &line[close..])
}

/// `git = "https://…", rev = "5b4d556"` for `git+https://…?rev=5b4d556#5b4d556…`,
/// cargo's name for a place in a git repository.
fn git_words(source: &str) -> Option<String> {
    let place: &str = source.strip_prefix("git+")?.split('#').next()?;
    Some(match place.split_once('?') {
        None => format!("git = {place:?}"),
        Some((address, which)) => {
            let (kind, name) = which.split_once('=')?;
            format!("git = {address:?}, {kind} = {:?}", name.replace("%2F", "/"))
        }
    })
}

impl CompiledPackage {
    /// The line for the player's `[dependencies]`. `key`: the name the
    /// player's own code uses.
    pub fn manifest_line(&self, key: &str) -> String {
        let place: String = match (&self.path, &self.git) {
            (Some(path), _) => format!("path = {:?}", path.display().to_string().replace('\\', "/")),
            (None, Some(git)) => git.clone(),
            (None, None) => format!("version = \"={}\"", self.version),
        };
        let features: String = self.features.iter().filter(|one| *one != "default").map(|one| format!("{one:?}")).collect::<Vec<_>>().join(", ");
        let has_default: bool = self.features.iter().any(|one| one == "default");
        format!("{key} = {{ package = {:?}, {place}, default-features = {has_default}, features = [{features}] }}", self.package)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";
    const GIT: &str = "git+https://example.com/engine?rev=5b4d556";

    /// Of packages that name `rinko-player` like this.
    fn places(dependencies: &[Value]) -> Result<Vec<String>, String> {
        let packages = dependencies.iter().enumerate().map(|(at, one)| (PathBuf::from(at.to_string()), json!({ "name": "engine", "dependencies": [one] })));
        player_crate_places_of(&packages.collect())
    }

    fn named(source: &str, wanted: &str) -> Value {
        json!({ "name": "rinko-player", "source": source, "req": wanted, "optional": true })
    }

    #[test]
    fn there_is_one_rinko_player_wherever_packages_have_it_from() {
        assert_eq!(places(&[json!({ "name": "log", "source": CRATES_IO, "req": "^0.4" })]), Ok(Vec::new()));

        let folder: Value = json!({ "name": "rinko-player", "source": null, "path": "/engine/rinko-player", "req": "*" });
        let everywhere = [named(CRATES_IO, "^0.1.0"), named(GIT, "*"), named(CRATES_IO, "^0.1.0"), folder];
        assert_eq!(places(&everywhere).unwrap(), ["crates-io", "file:///engine/rinko-player", "https://example.com/engine"]);

        assert!(places(&[named(CRATES_IO, "^99.1.0")]).unwrap_err().contains("newer Rinko"));
    }

    #[test]
    fn a_turbodot_that_cannot_run_live_is_named() {
        let with = |about: Value| check_turbodot(&json!({ "packages": [{ "name": "log", "version": "0.4.1" }, about] }));
        assert_eq!(with(json!({ "name": "turbodot", "version": "0.7.0", "metadata": null })).unwrap_err(), "Run live needs a newer TurboDot: this project has 0.7.0");
        assert_eq!(with(json!({ "name": "turbodot", "version": "0.7.0", "metadata": { "rinko": { "run": "live::run" } } })), Ok(()));
        assert_eq!(with(json!({ "name": "serde", "version": "1.0.0", "metadata": null })), Ok(()));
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
        assert_eq!(check(&["rules"]).unwrap_err(), "Run live needs `turbodot` in the Cargo.toml of `game` too: only `rules` has it now");
        assert_eq!(check(&["rules", "turbodot"]), Ok(()));
        assert_eq!(check(&[]), Ok(()));
    }

    #[test]
    fn a_folder_has_the_address_cargo_gives_it() {
        assert_eq!(folder_address("/home/me/100% #1"), "file:///home/me/100%25 %231");
        if cfg!(windows) {
            assert_eq!(folder_address(r"D:\my code\engine"), "file:///D:/my code/engine");
            assert_eq!(folder_address(r"\\server\code\engine"), "file://server/code/engine");
        }
    }

    #[test]
    fn a_package_from_git_stays_from_git() {
        assert_eq!(git_words("git+https://example.com/engine?rev=5b4d556#5b4d5561c9").unwrap(), "git = \"https://example.com/engine\", rev = \"5b4d556\"");
        assert_eq!(git_words("git+https://example.com/engine?branch=next%2Fone#5b4d").unwrap(), "git = \"https://example.com/engine\", branch = \"next/one\"");
        assert_eq!(git_words("git+https://example.com/engine#5b4d").unwrap(), "git = \"https://example.com/engine\"");
        assert_eq!(git_words(CRATES_IO), None);
    }
}
