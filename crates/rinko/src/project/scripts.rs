//! What a project needs before its source can be read: the files build scripts
//! write, and the procedural macros as libraries.
//!
//! The player's build has them for the crates the project uses. For the
//! project's own ones cargo runs once for each `Cargo.toml`. After that a
//! build script runs again by itself when a file it watches changes: a tenth
//! of the time.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::{SystemTime, UNIX_EPOCH};

use rustc_hash::FxHashMap;
use serde_json::{Value, json};

use super::metadata::{Metadata, Options, Purpose};
use super::quick::Quick;
use crate::build_folder::BuildFolder;
use crate::player_build::{self, PlayerBuilt};
use crate::{tools, written};

/// Set for a build script whose files go into a program that runs. A script
/// that numbers things for its program keeps the numbers of its last run then:
/// the program holds some of them in its values (`turbodot::build::pages`).
const IS_PROGRAM_RUNNING: &str = "RINKO_IS_PROGRAM_RUNNING";

/// Set for rustc's stand-in (`skip_checks`).
const SKIPS_CHECKS: &str = "RINKO_SKIPS_CHECKS";

/// What cargo built and ran, by the package's folder.
#[derive(Clone, Debug, Default)]
pub struct Prepared {
    pub scripts: FxHashMap<PathBuf, Script>,
    /// Procedural macros: the library each package became.
    pub macros: FxHashMap<PathBuf, PathBuf>,
    /// What `rustc --print cfg` says, for a script that runs again: to ask then
    /// would take as long as the script. Empty when the project has none.
    pub cfg: String,
    /// Whether cargo had to run for it.
    pub has_asked_cargo: bool,
    /// The same for the project's own packages, kept for the next start.
    live_part: LivePart,
}

/// A build script that ran.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script {
    /// The script itself, built. `None` where cargo does not name it.
    pub program: Option<PathBuf>,
    pub out_dir: PathBuf,
    pub cfgs: Vec<String>,
    pub env: Vec<(String, String)>,
    /// The files and folders it asked cargo to watch.
    pub watched: Vec<PathBuf>,
    /// The newest time one of them was written, when the script ran last.
    pub ran_for: Option<SystemTime>,
}

/// The file beside the player with cargo's messages from the last build of the
/// project's own scripts and macros.
pub const SAID: &str = "scripts-cargo.jsonl";

impl Prepared {
    /// Lets cargo build and run the project's build scripts, and build its
    /// macros, unless it has already. Those of all other crates are in what
    /// cargo said when it built the player.
    ///
    /// `skipper`: a program whose `main` starts with `skip_checks`. With it
    /// cargo builds only what this needs. Without it cargo checks every
    /// dependency too. `build_folder`: where cargo works.
    ///
    /// A script whose files alone changed did not run: `run_outdated`.
    pub fn make(metadata: &Metadata, options: &Options, skipper: Option<&Path>, player: &PlayerBuilt, build_folder: &BuildFolder<'_>) -> Result<Prepared, String> {
        let mut prepared = Prepared::default();
        let said: String = fs::read_to_string(&player.messages).map_err(|why| format!("{}: {why}", player.messages.display()))?;
        prepared.take_all(&said, metadata);

        let folders: Vec<PathBuf> = metadata.live_folders.iter().filter(|folder| ["custom-build", "proc-macro"].iter().any(|kind| metadata.target_source(folder, kind).is_some())).cloned().collect();
        if folders.is_empty() {
            return Ok(prepared);
        }
        let folder: &Path = player.messages.parent().unwrap_or(&metadata.workspace_root);
        prepared.live_part = LivePart { folders, file: folder.join("scripts.json"), note: folder.join("scripts-made-of.txt"), ..LivePart::default() };
        prepared.live_part.made_of = made_of(metadata, options, build_folder);
        if written::still_holds(&prepared.live_part.note, prepared.live_part.made_of) && prepared.read_kept().is_some() {
            return Ok(prepared);
        }
        build_folder.hold()?;
        let started: SystemTime = SystemTime::now();
        let (said, mistakes): (String, String) = ask_cargo(metadata, options, skipper, build_folder, &folder.join("scripts-settings.toml"))?;
        prepared.take_all(&said, metadata);
        fs::write(folder.join(SAID), &said).map_err(|why| format!("{}: {why}", folder.join(SAID).display()))?;
        prepared.has_asked_cargo = true;
        prepared.cfg = tools::rustc_cfg(&options.folder)?;
        if let Some(folder) = prepared.missing(metadata) {
            return Err(format!("cargo did not prepare {}:\n{}", folder.display(), mistakes.trim()));
        }
        prepared.save()?;
        let sources: Vec<PathBuf> = sources(metadata, &prepared.live_part.folders);
        written::note(&prepared.live_part.note, prepared.live_part.made_of, &sources, started).map_err(|why| why.to_string())?;
        Ok(prepared)
    }

    /// A package of the project whose build script did not run, or whose
    /// macros were not built.
    fn missing(&self, metadata: &Metadata) -> Option<&PathBuf> {
        self.live_part.folders.iter().find(|folder| {
            let has = |kind: &str| metadata.target_source(folder, kind).is_some();
            // One that failed was built, and wrote to no folder.
            let has_run: bool = self.scripts.get(*folder).is_some_and(|script| !script.out_dir.as_os_str().is_empty());
            (has("custom-build") && !has_run) || (has("proc-macro") && !self.macros.contains_key(*folder))
        })
    }

    fn take_all(&mut self, said: &str, metadata: &Metadata) {
        for message in tools::messages(said) {
            self.take(&message, metadata);
        }
    }

    fn take(&mut self, message: &Value, metadata: &Metadata) {
        let Some(folder) = message["package_id"].as_str().and_then(|id| metadata.folders.get(id)) else { return };
        let words = |value: &Value| value.as_str().unwrap_or_default().to_string();
        match message["reason"].as_str() {
            Some("build-script-executed") => {
                let script: &mut Script = self.scripts.entry(folder.clone()).or_default();
                script.out_dir = PathBuf::from(words(&message["out_dir"]));
                script.cfgs = message["cfgs"].as_array().into_iter().flatten().map(words).collect();
                script.env = message["env"].as_array().into_iter().flatten().map(|pair| (words(&pair[0]), words(&pair[1]))).collect();
                // Only a script of the project's own runs again.
                if metadata.live_folders.contains(folder) {
                    script.watched = watched_by(&script.out_dir, folder);
                    script.ran_for = script.watched_time();
                }
            }
            Some("compiler-artifact") => {
                let kinds = message["target"]["kind"].as_array().into_iter().flatten().filter_map(|kind| kind.as_str());
                let files = || message["filenames"].as_array().into_iter().flatten().map(|file| PathBuf::from(words(file)));
                for kind in kinds {
                    match kind {
                        "custom-build" => self.scripts.entry(folder.clone()).or_default().program = files().next(),
                        "proc-macro" => {
                            let library = files().find(|file| file.extension().is_some_and(|it| it == std::env::consts::DLL_EXTENSION));
                            self.macros.extend(library.map(|library| (folder.clone(), library)));
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }

    /// Runs the scripts whose files changed while no Rinko was there to see.
    pub fn run_outdated(&mut self, metadata: &Metadata) -> Result<(), String> {
        let mut has_run: bool = false;
        for folder in &self.live_part.folders {
            if let Some(script) = self.scripts.get_mut(folder).filter(|script| script.watched_time() != script.ran_for) {
                script.run(folder, metadata, &self.cfg)?;
                has_run = true;
            }
        }
        if has_run { self.save() } else { Ok(()) }
    }

    /// The note that says whether cargo has to build the project's own scripts
    /// and macros again. `None`: it has none.
    pub fn note(&self) -> Option<&Path> {
        (!self.live_part.folders.is_empty()).then_some(&self.live_part.note)
    }

    /// Writes down what the project's own packages have, for the next start.
    pub fn save(&self) -> Result<(), String> {
        let scripts = self.live_part.folders.iter().filter_map(|folder| Some((folder.display().to_string(), self.scripts.get(folder)?.to_json()))).collect::<serde_json::Map<_, _>>();
        let macros = self.live_part.folders.iter().filter_map(|folder| Some((folder.display().to_string(), json!(self.macros.get(folder)?)))).collect::<serde_json::Map<_, _>>();
        let text: String = json!({ "scripts": scripts, "macros": macros, "cfg": self.cfg }).to_string();
        fs::write(&self.live_part.file, text).map_err(|why| format!("{}: {why}", self.live_part.file.display()))
    }

    /// `None`: nothing was written down, or its files are gone.
    fn read_kept(&mut self) -> Option<()> {
        let kept: Value = serde_json::from_str(&fs::read_to_string(&self.live_part.file).ok()?).ok()?;
        for (folder, script) in kept["scripts"].as_object()? {
            let script: Script = Script::from_json(script)?;
            let is_there: bool = script.out_dir.exists() && script.program.as_ref().is_some_and(|program| program.exists());
            self.scripts.insert(folder.into(), is_there.then_some(script)?);
        }
        for (folder, library) in kept["macros"].as_object()? {
            let library: PathBuf = library.as_str()?.into();
            self.macros.insert(folder.into(), library.exists().then_some(library)?);
        }
        self.cfg = kept["cfg"].as_str()?.to_string();
        Some(())
    }
}

/// Where the project's own part of `Prepared` waits for the next start.
#[derive(Clone, Debug, Default)]
struct LivePart {
    /// The packages with a build script or macros.
    folders: Vec<PathBuf>,
    file: PathBuf,
    /// Says whether `file` still holds (`written`).
    note: PathBuf,
    made_of: u64,
}

/// What cargo's answer depends on, but for the files in `sources`.
fn made_of(metadata: &Metadata, options: &Options, build_folder: &BuildFolder<'_>) -> u64 {
    let Options { purpose, folder, program: _, packages: _, features, cargo_args } = options;
    written::number_of(&(purpose, folder, features, cargo_args, &metadata.packages, &metadata.quick.for_saves, build_folder.path(), &metadata.rust, include_str!("scripts.rs")))
}

/// The files that make cargo's answer another when they change: the scripts
/// and macros themselves, with what they are built with. Not what a script
/// watches: that only runs it again.
fn sources(metadata: &Metadata, folders: &[PathBuf]) -> Vec<PathBuf> {
    let mut sources: Vec<PathBuf> = metadata.live_folders.iter().map(|folder| folder.join("Cargo.toml")).collect();
    sources.extend([metadata.workspace_root.join("Cargo.toml"), metadata.workspace_root.join("Cargo.lock")]);
    for folder in folders {
        sources.extend(metadata.target_source(folder, "custom-build"));
        if metadata.target_source(folder, "proc-macro").is_some() {
            add_rust_files(folder, &mut sources);
        }
    }
    metadata.other_folders().for_each(|folder| add_rust_files(folder, &mut sources));
    sources.sort();
    sources.dedup();
    sources
}

fn add_rust_files(folder: &Path, files: &mut Vec<PathBuf>) {
    for path in fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path()) {
        if path.is_dir() && !is_built(&path) {
            add_rust_files(&path, files);
        } else if path.extension().is_some_and(|it| it == "rs") {
            files.push(path);
        }
    }
}

/// `target` and `.git`, which hold no source and very many files.
fn is_built(path: &Path) -> bool {
    path.file_name().is_some_and(|name| name == "target" || name == ".git")
}

/// What cargo said, and the mistakes it found. In the player's build folder:
/// what that build has made, such as `syn`, is there already.
///
/// `settings`: a file for `settings_of`, which is too long for a command line.
fn ask_cargo(metadata: &Metadata, options: &Options, skipper: Option<&Path>, build_folder: &BuildFolder<'_>, settings: &Path) -> Result<(String, String), String> {
    fs::write(settings, settings_of(metadata)).map_err(|why| format!("{}: {why}", settings.display()))?;
    let mut command: Command = tools::cargo("check", &options.folder);
    command.args(["--message-format=json-render-diagnostics", "--target-dir"]).arg(build_folder.path());
    for package in &metadata.packages {
        command.args(["--package", package]);
    }
    if metadata.purpose == Purpose::Test {
        // With what only tests use.
        command.args(["--lib", "--bins", "--tests"]);
    }
    command.args(player_build::cargo_arguments(&metadata.host)).arg("--config").arg(settings).args(&options.cargo_args).env(IS_PROGRAM_RUNNING, "1");
    // Not what a dependency wants in a program that runs live: cargo turns that on
    // for the build script too, and builds all of TurboDot for it.
    for feature in &options.features {
        command.args(["--features", feature]);
    }
    if let Some(skipper) = skipper {
        command.env("RUSTC_WRAPPER", skipper).env(SKIPS_CHECKS, "1");
    }
    // Not an error when cargo fails: mistakes in the project's source come
    // later, with their lines.
    let output = tools::run_telling(&mut command, &|news| build_folder.tell(news))?;
    let words = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    Ok((words(&output.stdout), words(&output.stderr)))
}

/// Settings for cargo that build each package soonest, and the project's own
/// ones apart from every other project's.
///
/// Needed because cargo names what it builds of a package by its place in the
/// workspace: two clones of a repository would have one build script and one
/// `OUT_DIR`. The number of codegen units is part of the name too. A high one
/// has no other effect: rustc makes as many as the crate has modules.
fn settings_of(metadata: &Metadata) -> String {
    let units: u64 = 1_000 + written::number_of(&metadata.workspace_root) % 1_000_000_000;
    let Quick { for_scripts, for_saves, .. } = &metadata.quick;
    let mut lines: BTreeMap<String, String> = BTreeMap::new();
    for_scripts.iter().for_each(|package| *lines.entry(package.clone()).or_default() += "opt-level = 0\n");
    for_saves.iter().for_each(|package| *lines.entry(package.clone()).or_default() += "opt-level = 1\n");
    metadata.workspace_packages().into_iter().for_each(|package| *lines.entry(package).or_default() += &format!("codegen-units = {units}\n"));
    lines.iter().map(|(package, lines)| format!("[profile.dev.package.\"{package}\"]\n{lines}")).collect()
}

impl Script {
    /// The newest time a watched file was written.
    pub fn watched_time(&self) -> Option<SystemTime> {
        self.watched.iter().filter_map(|path| newest_in(path)).max()
    }

    /// The watched file, or folder, that was written last.
    pub fn newest_watched(&self) -> Option<&PathBuf> {
        self.watched.iter().max_by_key(|path| newest_in(path))
    }

    /// Runs the script again, as cargo does. `cfg`: see `Prepared`.
    pub fn run(&mut self, folder: &Path, metadata: &Metadata, cfg: &str) -> Result<(), String> {
        let program: &PathBuf = self.program.as_ref().ok_or("cargo did not say where the build script is")?;
        let ran_for: Option<SystemTime> = self.watched_time();
        let mut command = Command::new(program);
        command.current_dir(folder).env("OUT_DIR", &self.out_dir).envs(metadata.script_env(folder, cfg)?).env(IS_PROGRAM_RUNNING, "1");
        let output = command.output().map_err(|why| format!("the build script did not start: {why}"))?;
        let words: String = String::from_utf8_lossy(&output.stdout).into_owned();
        if !output.status.success() {
            // A file that isn't there: it runs again once the file is made.
            let named = directives(&words, "rerun-if-changed").map(|path| folder.join(path));
            let new: Vec<PathBuf> = named.filter(|path| !self.watched.contains(path)).collect();
            self.watched.extend(new);
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
        self.cfgs = directives(&words, "rustc-cfg").map(str::to_string).collect();
        self.env = directives(&words, "rustc-env").filter_map(|pair| pair.split_once('=')).map(|(name, value)| (name.to_string(), value.to_string())).collect();
        self.watched = watched_in(&words, folder);
        self.ran_for = ran_for;
        Ok(())
    }

    fn to_json(&self) -> Value {
        let ran_for: Option<u64> = self.ran_for.and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map(|time| time.as_nanos() as u64);
        json!({ "program": self.program, "out_dir": self.out_dir, "cfgs": self.cfgs, "env": self.env, "watched": self.watched, "ran_for": ran_for })
    }

    fn from_json(value: &Value) -> Option<Script> {
        let texts = |name: &str| value[name].as_array()?.iter().map(|text| Some(text.as_str()?.to_string())).collect::<Option<Vec<String>>>();
        Some(Script {
            program: value["program"].as_str().map(PathBuf::from),
            out_dir: value["out_dir"].as_str()?.into(),
            cfgs: texts("cfgs")?,
            env: value["env"].as_array()?.iter().map(|pair| Some((pair[0].as_str()?.to_string(), pair[1].as_str()?.to_string()))).collect::<Option<Vec<(String, String)>>>()?,
            watched: texts("watched")?.into_iter().map(PathBuf::from).collect(),
            ran_for: value["ran_for"].as_u64().map(|time| UNIX_EPOCH + std::time::Duration::from_nanos(time)),
        })
    }
}

/// The values of `cargo:name=value` and `cargo::name=value` lines.
fn directives<'a>(words: &'a str, name: &'a str) -> impl Iterator<Item = &'a str> {
    words.lines().filter_map(move |line| {
        let line: &str = line.trim().strip_prefix("cargo:")?;
        line.strip_prefix(':').unwrap_or(line).strip_prefix(name)?.strip_prefix('=')
    })
}

/// What a script watches, by what it printed. A script that names nothing
/// watches its whole package, as cargo has it.
fn watched_in(printed: &str, folder: &Path) -> Vec<PathBuf> {
    let named: Vec<PathBuf> = directives(printed, "rerun-if-changed").map(|path| folder.join(path)).collect();
    if named.is_empty() { vec![folder.to_path_buf()] } else { named }
}

/// Cargo keeps what a script printed near its `out` folder: in `run/stdout`
/// beside it, and in `output` before Rust 1.100.
fn watched_by(out_dir: &Path, folder: &Path) -> Vec<PathBuf> {
    let printed = out_dir.parent().and_then(|it| ["run/stdout", "output"].iter().find_map(|file| fs::read_to_string(it.join(file)).ok()));
    watched_in(&printed.unwrap_or_default(), folder)
}

/// When the file was written, or the newest one in the folder.
fn newest_in(path: &Path) -> Option<SystemTime> {
    let about = fs::metadata(path).ok()?;
    let own: Option<SystemTime> = about.modified().ok();
    if !about.is_dir() {
        return own;
    }
    let inside = fs::read_dir(path).ok()?.flatten().map(|entry| entry.path()).filter(|path| !is_built(path));
    inside.filter_map(|path| newest_in(&path)).chain(own).max()
}

/// For the first line of a program's `main`: when cargo runs the program in
/// rustc's place, it does rustc's work for build scripts and macros, and
/// says "checked" to everything else.
///
/// Needed because cargo has no command that prepares a package without
/// checking all of its dependencies: 5 s instead of 40 for a TurboDot app.
/// Follows rust-analyzer's `rustc_wrapper` (MIT or Apache-2.0).
pub fn skip_checks() -> Option<ExitCode> {
    std::env::var_os(SKIPS_CHECKS)?;
    let mut args = std::env::args_os().skip(1);
    let rustc = args.next()?;
    let args: Vec<_> = args.collect();
    // Set where a build script runs: what it asks of rustc is its own business.
    let is_from_script: bool = std::env::var_os("CARGO_CFG_TARGET_ARCH").is_some();
    if !is_from_script && args.iter().filter_map(|arg| arg.to_str()).any(is_check) {
        return Some(ExitCode::SUCCESS);
    }
    let status = Command::new(rustc).args(args).env_remove(SKIPS_CHECKS).status().ok()?;
    Some(ExitCode::from(status.code().unwrap_or(1) as u8))
}

/// Whether rustc is asked to check only.
///
/// `arg`: one argument, or `@file` with an argument on each line: that is how
/// cargo passes them on Windows when they are too long for a command line, as
/// those of a crate with many dependencies are.
fn is_check(arg: &str) -> bool {
    match arg.strip_prefix('@') {
        Some(file) => fs::read_to_string(file).is_ok_and(|args| args.lines().any(is_check)),
        None => arg.starts_with("--emit=") && arg.contains("metadata") && !arg.contains("link"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A program with a build script and a macro of its own, in a new folder.
    struct Fixture {
        folder: PathBuf,
    }

    impl Fixture {
        fn new(name: &str) -> Fixture {
            let folder: PathBuf = std::env::temp_dir().join(format!("rinko-{name}-{}", std::process::id()));
            _ = fs::remove_dir_all(&folder);
            let fixture = Fixture { folder };
            fixture.write("app/Cargo.toml", "[workspace]\n[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[dependencies]\nshout = { path = \"../shout\" }\nengine = { path = \"../engine\" }\n[build-dependencies]\nengine = { path = \"../engine\" }\n");
            fixture.write("app/src/main.rs", "fn main() {}\n");
            fixture.write("app/build.rs", BUILD_SCRIPT);
            fixture.write("app/words.txt", "one");
            fixture.write("shout/Cargo.toml", "[package]\nname = \"shout\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[lib]\nproc-macro = true\n");
            fixture.write("shout/src/lib.rs", "");
            fixture.write("engine/Cargo.toml", "[package]\nname = \"engine\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[features]\nlive = []\n[package.metadata.rinko]\nfeatures = [\"live\"]\n");
            fixture.write("engine/src/lib.rs", "pub const IS_LIVE: bool = cfg!(feature = \"live\");\n");
            fixture
        }

        fn write(&self, file: &str, text: &str) {
            let path: PathBuf = self.folder.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        }

        fn prepare(&self) -> Prepared {
            self.try_to_prepare().unwrap()
        }

        fn try_to_prepare(&self) -> Result<Prepared, String> {
            let options = Options { folder: self.folder.join("app"), ..Options::default() };
            let metadata: Metadata = Metadata::read(&options).unwrap();
            let build_folder = BuildFolder::of_user(&|_| ()).unwrap();
            let player: PlayerBuilt = player_build::build(&super::super::sources::plan_of(&metadata).unwrap(), &build_folder).unwrap();
            let mut prepared: Prepared = Prepared::make(&metadata, &options, None, &player, &build_folder)?;
            prepared.run_outdated(&metadata).map(|()| prepared)
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            _ = fs::remove_dir_all(&self.folder);
        }
    }

    const BUILD_SCRIPT: &str = r#"fn main() {
    println!("cargo::rerun-if-changed=words.txt");
    println!("cargo::rustc-env=WORD_COUNT=3");
    println!("cargo::rustc-env=SYSTEM={}", std::env::var("CARGO_CFG_TARGET_OS").unwrap());
    println!("cargo::rustc-env=HAS_LIVE={}", engine::IS_LIVE);
    let words = std::fs::read_to_string("words.txt").unwrap();
    std::fs::write(std::path::Path::new(&std::env::var_os("OUT_DIR").unwrap()).join("words.rs"), words).unwrap();
}
"#;

    #[test]
    fn a_check_is_seen_in_a_file_of_arguments_too() {
        let file: PathBuf = std::env::temp_dir().join(format!("rinko-arguments-{}", std::process::id()));
        let is_check_in = |args: &str| {
            fs::write(&file, args).unwrap();
            is_check(&format!("@{}", file.display()))
        };
        assert!(is_check("--emit=dep-info,metadata") && is_check_in("--crate-name\napp\n--emit=dep-info,metadata\n"));
        assert!(!is_check("--emit=dep-info,metadata,link") && !is_check_in("--crate-name\napp\n--emit=dep-info,link\n"));
        fs::remove_file(&file).unwrap();
    }

    /// The file the build script wrote.
    fn written(prepared: &Prepared) -> String {
        fs::read_to_string(prepared.scripts.values().next().unwrap().out_dir.join("words.rs")).unwrap()
    }

    /// Two clones of one repository.
    #[test]
    fn projects_of_one_name_have_scripts_of_their_own() {
        let (one, two) = (Fixture::new("clone-1"), Fixture::new("clone-2"));
        two.write("app/words.txt", "two");
        let (first, second): (Prepared, Prepared) = (one.prepare(), two.prepare());
        assert_eq!((written(&first).as_str(), written(&second).as_str()), ("one", "two"));
        assert_ne!(first.macros, second.macros);
    }

    #[test]
    fn cargo_runs_only_when_a_script_or_a_macro_is_another() {
        let fixture = Fixture::new("scripts");

        let first: Prepared = fixture.prepare();
        assert!(first.has_asked_cargo);
        assert_eq!((first.scripts.len(), first.macros.len(), written(&first).as_str()), (1, 1, "one"));
        let script: &Script = first.scripts.values().next().unwrap();
        // What the program gets of `engine`, its script does not.
        assert_eq!(script.env, [("WORD_COUNT", "3"), ("SYSTEM", std::env::consts::OS), ("HAS_LIVE", "false")].map(|(name, value)| (name.to_string(), value.to_string())));
        assert!(script.watched.iter().eq([&first.live_part.folders.iter().find(|folder| folder.ends_with("app")).unwrap().join("words.txt")]), "{:?}", script.watched);

        let second: Prepared = fixture.prepare();
        assert!(!second.has_asked_cargo);
        assert_eq!((&second.scripts, &second.macros), (&first.scripts, &first.macros));

        // A file the script reads: the script runs, without cargo.
        fixture.write("app/words.txt", "two");
        let third: Prepared = fixture.prepare();
        assert!(!third.has_asked_cargo);
        assert_eq!(written(&third), "two");
        assert_eq!(third.scripts.values().next().unwrap().env, script.env);
        assert_eq!(fixture.prepare().scripts, third.scripts);

        fixture.write("shout/src/lib.rs", "// another\n");
        assert!(fixture.prepare().has_asked_cargo);
        fixture.write("app/build.rs", &BUILD_SCRIPT.replace("=3", "=4"));
        let last: Prepared = fixture.prepare();
        assert!(last.has_asked_cargo);
        assert_eq!(last.scripts.values().next().unwrap().env[0].1, "4");
        assert!(!fixture.prepare().has_asked_cargo);

        fixture.write("app/build.rs", "fn main() {\n    panic!(\"no words today\")\n}\n");
        for _ in 0..2 {
            assert!(fixture.try_to_prepare().unwrap_err().contains("no words today"));
        }
    }
}
