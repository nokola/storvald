//! What cargo knows about the project: which crates are its own, and which
//! dependencies the player has to hold.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use rustc_hash::{FxHashMap, FxHashSet};
use serde_json::Value;

/// How a project is loaded.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// The folder with the project's `Cargo.toml`.
    pub folder: PathBuf,
    /// Which program of the package runs. `None`: its only one.
    pub program: Option<String>,
    /// Features to turn on, as with `cargo run --features`.
    pub features: Vec<String>,
    /// More arguments for cargo, such as `--config`.
    pub cargo_args: Vec<String>,
}

/// The project as cargo resolved it.
#[derive(Clone, Debug)]
pub struct Metadata {
    pub root: PathBuf,
    /// The package whose program runs.
    pub package: String,
    /// The program's name and the file with its `main`.
    pub program: (String, PathBuf),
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
    /// Every package's folder, by cargo's id for it.
    pub folders: FxHashMap<String, PathBuf>,
    /// What each live package's code may name, by its folder: not what only
    /// its tests or its build script use.
    pub names: FxHashMap<PathBuf, FxHashSet<String>>,
    /// The packages as cargo described them, by folder.
    described: FxHashMap<PathBuf, Value>,
    /// Which features cargo turned on, by folder.
    features: FxHashMap<PathBuf, Vec<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompiledPackage {
    /// The name live code uses it by.
    pub name: String,
    pub package: String,
    pub version: String,
    pub path: Option<PathBuf>,
    pub features: Vec<String>,
    /// The function the player's `main` hands over to, relative to the crate:
    /// `live::run`. From the package's own `[package.metadata.rinko]`.
    pub run: Option<String>,
}

/// One package of `cargo metadata`.
struct Package<'a> {
    value: &'a Value,
    folder: PathBuf,
}

impl Metadata {
    /// Asks cargo. `[package.metadata.rinko]` of a dependency may name
    /// `features` it wants in a live program: those are asked for in a second
    /// round.
    pub fn read(options: &Options) -> Result<Metadata, String> {
        let first: Value = ask_cargo(options, &[])?;
        let mut wanted: Vec<String> = live_features(&first, options)?;
        wanted.extend(options.features.iter().cloned());
        match wanted.is_empty() {
            true => Metadata::from_json(&first, options, wanted),
            false => Metadata::from_json(&ask_cargo(options, &wanted)?, options, wanted),
        }
    }

    fn from_json(json: &Value, options: &Options, wanted_features: Vec<String>) -> Result<Metadata, String> {
        let packages: FxHashMap<&str, Package<'_>> = packages_by_id(json);
        let root: &str = root_package(json, &packages, options)?;
        let live: Vec<&str> = live_packages(json, &packages, root);
        let program: (String, PathBuf) = program_of(packages[root].value, options)?;
        let mut compiled: Vec<CompiledPackage> = Vec::new();
        for id in &live {
            for (name, dependency) in dependencies(json, id) {
                let found: CompiledPackage = compiled_package(json, &packages, name, dependency);
                if !live.contains(&dependency) && !compiled.contains(&found) {
                    compiled.push(found);
                }
            }
        }
        let workspace_root: PathBuf = PathBuf::from(text(&json["workspace_root"]));
        let folder_of = |id: &str| packages[id].folder.clone();
        Ok(Metadata {
            root: folder_of(root),
            package: text(&packages[root].value["name"]),
            program,
            wanted_features,
            folders: packages.iter().map(|(id, package)| (id.to_string(), package.folder.clone())).collect(),
            names: live.iter().map(|id| (folder_of(id), dependencies(json, id).into_iter().map(|(name, _)| name).collect())).collect(),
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
    /// Where Rinko keeps what it builds.
    pub fn own_dir(&self) -> PathBuf {
        self.target_dir.join("rinko")
    }

    /// The environment cargo gives a package's build script, but for
    /// `OUT_DIR`.
    pub fn script_env(&self, folder: &Path) -> Result<Vec<(String, String)>, String> {
        let package: &Value = self.described.get(folder).ok_or("no such package")?;
        let host: String = host()?;
        let name_of = |words: &str| words.to_uppercase().replace(['-', '.'], "_");
        let mut env: Vec<(String, String)> = Vec::new();
        let mut set = |name: &str, value: String| env.push((name.to_string(), value));
        set("CARGO", std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
        set("RUSTC", "rustc".into());
        set("CARGO_MANIFEST_DIR", folder.display().to_string());
        set("CARGO_MANIFEST_PATH", text(&package["manifest_path"]));
        set("TARGET", host.clone());
        set("HOST", host);
        set("PROFILE", "debug".into());
        set("DEBUG", "true".into());
        set("OPT_LEVEL", "0".into());
        set("NUM_JOBS", std::thread::available_parallelism().map_or(1, |it| it.get()).to_string());
        set("CARGO_ENCODED_RUSTFLAGS", String::new());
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
        for feature in self.features.get(folder).into_iter().flatten() {
            set(&format!("CARGO_FEATURE_{}", name_of(feature)), "1".into());
        }
        for (name, values) in cfg_values()? {
            set(&format!("CARGO_CFG_{}", name_of(&name)), values.join(","));
        }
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
    let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    command.args(["metadata", "--format-version", "1", "--filter-platform", &host()?]).args(&options.cargo_args).current_dir(&options.folder);
    for feature in features {
        command.args(["--features", feature]);
    }
    let output = command.output().map_err(|why| format!("cargo did not start: {why}"))?;
    match output.status.success() {
        true => serde_json::from_slice(&output.stdout).map_err(|why| format!("cargo's answer: {why}")),
        false => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
    }
}

/// The computer's own target, such as `x86_64-pc-windows-msvc`.
pub fn host() -> Result<String, String> {
    let output = Command::new("rustc").arg("-vV").output().map_err(|why| format!("rustc did not start: {why}"))?;
    let words: String = String::from_utf8_lossy(&output.stdout).into_owned();
    words.lines().find_map(|line| line.strip_prefix("host: ")).map(str::to_string).ok_or_else(|| "rustc does not say what it builds for".to_string())
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_string()
}

fn packages_by_id(json: &Value) -> FxHashMap<&str, Package<'_>> {
    let all = json["packages"].as_array().into_iter().flatten();
    all.filter_map(|value| {
        let folder: PathBuf = Path::new(value["manifest_path"].as_str()?).parent()?.to_path_buf();
        Some((value["id"].as_str()?, Package { value, folder }))
    })
    .collect()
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

/// Each dependency a program has when it runs: the name its code uses, and
/// the package.
fn dependencies<'a>(json: &'a Value, id: &str) -> Vec<(String, &'a str)> {
    let nodes = json["resolve"]["nodes"].as_array().into_iter().flatten();
    let Some(node) = nodes.into_iter().find(|node| node["id"].as_str() == Some(id)) else { return Vec::new() };
    let all = node["deps"].as_array().into_iter().flatten();
    all.filter(|one| one["dep_kinds"].as_array().into_iter().flatten().any(|kind| kind["kind"].is_null()))
        .filter_map(|one| Some((text(&one["name"]), one["pkg"].as_str()?)))
        .collect()
}

/// The root package, and what it uses from a folder of this computer, but for
/// what a `Cargo.toml` asks to have compiled.
fn live_packages<'a>(json: &'a Value, packages: &FxHashMap<&'a str, Package<'a>>, root: &'a str) -> Vec<&'a str> {
    let asked: FxHashSet<String> = [&json["metadata"]["rinko"]["compiled"], &packages[root].value["metadata"]["rinko"]["compiled"]].into_iter().flat_map(|list| list.as_array().into_iter().flatten()).map(text).collect();
    let mut live: Vec<&str> = vec![root];
    let mut next: usize = 0;
    while next < live.len() {
        for (_, id) in dependencies(json, live[next]) {
            let Some(package) = packages.get(id) else { continue };
            let is_from_here: bool = package.value["source"].is_null();
            let runs_live_code: bool = package.value["metadata"]["rinko"]["run"].is_string();
            if is_from_here && !runs_live_code && !asked.contains(&text(&package.value["name"])) && !live.contains(&id) {
                live.push(id);
            }
        }
        next += 1;
    }
    live
}

fn program_of(package: &Value, options: &Options) -> Result<(String, PathBuf), String> {
    let programs: Vec<(String, PathBuf)> = package["targets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|target| target["kind"].as_array().into_iter().flatten().any(|kind| kind == "bin" || kind == "example"))
        .map(|target| (text(&target["name"]), PathBuf::from(text(&target["src_path"]))))
        .collect();
    let wanted: Option<&str> = options.program.as_deref().or(package["default_run"].as_str());
    match (wanted, programs.as_slice()) {
        (Some(name), all) => all.iter().find(|(one, _)| one == name).cloned().ok_or_else(|| format!("no program is called `{name}`")),
        (None, [one]) => Ok(one.clone()),
        (None, []) => Err(format!("`{}` is a library: it has no program to run", text(&package["name"]))),
        (None, all) => Err(format!("which program? {}", all.iter().map(|(name, _)| format!("`{name}`")).collect::<Vec<_>>().join(", "))),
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
    for (_, id) in dependencies(json, root) {
        let package: &Value = packages[id].value;
        let wanted: Vec<String> = package["metadata"]["rinko"]["features"].as_array().into_iter().flatten().map(text).collect();
        let Some(line) = declared.iter().find(|line| line["name"] == package["name"]) else { continue };
        let name: String = line["rename"].as_str().map_or_else(|| text(&line["name"]), str::to_string);
        found.extend(wanted.into_iter().map(|feature| format!("{name}/{feature}")));
    }
    Ok(found)
}

/// The `[patch]` tables of the workspace's `Cargo.toml`, with paths that still
/// hold from another folder.
fn extra_tables(workspace_root: &Path) -> Result<String, String> {
    let file: PathBuf = workspace_root.join("Cargo.toml");
    let words: String = std::fs::read_to_string(&file).map_err(|why| format!("{}: {why}", file.display()))?;
    let mut kept: Vec<String> = Vec::new();
    let mut is_kept: bool = false;
    for line in words.lines() {
        if line.starts_with('[') {
            is_kept = line.starts_with("[patch");
        }
        if is_kept {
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

impl CompiledPackage {
    /// The line for the player's `[dependencies]`. `key`: the name the
    /// player's own code uses.
    pub fn manifest_line(&self, key: &str) -> String {
        let place: String = match &self.path {
            Some(path) => format!("path = {:?}", path.display().to_string().replace('\\', "/")),
            None => format!("version = \"={}\"", self.version),
        };
        let features: String = self.features.iter().filter(|one| *one != "default").map(|one| format!("{one:?}")).collect::<Vec<_>>().join(", ");
        let has_default: bool = self.features.iter().any(|one| one == "default");
        format!("{key} = {{ package = {:?}, {place}, default-features = {has_default}, features = [{features}] }}", self.package)
    }
}
