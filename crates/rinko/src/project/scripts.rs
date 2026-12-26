//! What a project needs before its source can be read: the files build scripts
//! write, and the procedural macros as libraries.
//!
//! The player's build has them for the crates the project uses. For the
//! project's own ones cargo runs once for each `Cargo.toml`. After that a
//! build script runs again by itself when a file it watches changes: a tenth
//! of the time.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Output};
use std::time::{Duration, SystemTime, UNIX_EPOCH};
use std::{fs, io};

use rustc_hash::FxHashMap;
use serde_json::{Value, json};

use super::files;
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

/// Set for rustc's stand-in, too: the folders of the packages whose build scripts
/// it leaves out, one on each line. Cargo runs none that was not built.
const LEAVES_SCRIPTS_OF: &str = "RINKO_LEAVES_SCRIPTS_OF";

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
    /// The C libraries it links its package to, as it wrote them:
    /// `static=foo`.
    pub linked: Vec<String>,
    /// Where the linker looks for libraries: `native=/opt/foo/lib`.
    pub link_folders: Vec<String>,
    /// The files and folders it asked cargo to watch.
    pub watched: Vec<PathBuf>,
    /// The newest time one of them was written, when the script ran last. `None`
    /// also where that was while cargo ran it: it may have read the file before,
    /// and runs again.
    pub ran_for: Option<SystemTime>,
    /// Nobody has read what it wrote into `out_dir` from then on. `None`: all is
    /// read.
    unread_since: Option<SystemTime>,
}

/// The largest step in which a disk keeps times: that of a USB stick (FAT).
const STEP_OF_FILE_TIMES: Duration = Duration::from_secs(2);

/// The file beside the player with cargo's messages from the last build of the
/// project's own scripts and macros.
pub const SAID: &str = "scripts-cargo.jsonl";

/// Files there that say whether what cargo made still holds (`written`): all, or
/// only what `build_ahead` has it build.
const NOTE: &str = "scripts-made-of.txt";
const NOTE_AHEAD: &str = "scripts-ahead-made-of.txt";

/// Has cargo build what the project's own build scripts and macros use, and run
/// none of those scripts. After that `Prepared::make` waits for no other crate.
///
/// `skipper`: see `Prepared::make`.
pub fn build_ahead(metadata: &Metadata, options: &Options, skipper: &Path, player: &PlayerBuilt, build_folder: &BuildFolder<'_>) -> Result<(), String> {
    let folders: Vec<PathBuf> = folders_with_own(metadata);
    if folders.is_empty() {
        return Ok(());
    }
    let folder: &Path = player.messages.parent().unwrap_or(&metadata.workspace_root);
    let made_of: u64 = made_of(metadata, options, build_folder);
    if [NOTE, NOTE_AHEAD].iter().any(|note| written::still_holds(&folder.join(note), made_of)) {
        return Ok(());
    }
    build_folder.hold()?;
    let started: SystemTime = SystemTime::now();
    let mut command: Command = cargo_check(metadata, options, Some(skipper), build_folder, &folder.join(SETTINGS))?;
    let left_out: Vec<String> = folders.iter().map(|folder| folder.display().to_string()).collect();
    command.arg("--keep-going").env(LEAVES_SCRIPTS_OF, left_out.join("\n"));
    // Not that it failed for what was left out.
    let output: Output = tools::run_telling(&mut command, &|news| if news.is_progress() { build_folder.tell(news) })?;
    let said: String = String::from_utf8_lossy(&output.stderr).into_owned();
    if !output.status.success() && !has_only_left_out(&said, &metadata.live_packages()) {
        return Err(said.trim().to_string());
    }
    written::note(&folder.join(NOTE_AHEAD), made_of, &sources(metadata, &folders), started).map_err(|why| why.to_string())
}

/// Whether cargo failed for nothing but the build scripts of these packages, such
/// as `app@0.1.0`: `error: could not compile `app` (build script)`.
fn has_only_left_out(said: &str, packages: &[String]) -> bool {
    let is_left_out = |line: &str| {
        let name: Option<&str> = line.strip_prefix("error: could not compile `").and_then(|rest| rest.split_once("` (build script")).map(|(name, _)| name);
        name.is_some_and(|name| packages.iter().any(|package| package.split_once('@').is_some_and(|(package, _)| package == name)))
    };
    let mut errors = said.lines().filter(|line| line.starts_with("error")).peekable();
    errors.peek().is_some() && errors.all(is_left_out)
}

/// Settings for cargo that are too long for a command line (`settings_of`).
const SETTINGS: &str = "scripts-settings.toml";

/// The project's own packages with a build script or macros.
fn folders_with_own(metadata: &Metadata) -> Vec<PathBuf> {
    let has = |folder: &PathBuf| ["custom-build", "proc-macro"].iter().any(|kind| metadata.target_source(folder, kind).is_some());
    metadata.live_folders.iter().filter(|folder| has(folder)).cloned().collect()
}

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

        let folders: Vec<PathBuf> = folders_with_own(metadata);
        if folders.is_empty() {
            return Ok(prepared);
        }
        let folder: &Path = player.messages.parent().unwrap_or(&metadata.workspace_root);
        prepared.live_part = LivePart::of(folders, folder);
        prepared.live_part.made_of = made_of(metadata, options, build_folder);
        if written::still_holds(&prepared.live_part.note, prepared.live_part.made_of) && prepared.read_kept().is_some() {
            return Ok(prepared);
        }
        build_folder.hold()?;
        let started: SystemTime = SystemTime::now();
        let (said, mistakes): (String, String) = ask_cargo(metadata, options, skipper, build_folder, &folder.join(SETTINGS))?;
        prepared.take_all(&said, metadata);
        for folder in &prepared.live_part.folders {
            if let Some(script) = prepared.scripts.get_mut(folder) {
                script.ran_for = script.watched_time().filter(|time| *time < started - STEP_OF_FILE_TIMES);
            }
        }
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

    /// What a player gets that lacks more of the project's packages (`compiled`)
    /// before cargo has made the scripts anew for it: it goes on with what they
    /// wrote. Its note does not hold, because such a package changed: if a script is
    /// made with one, cargo has work to do.
    pub fn with_more_live(mut self, metadata: &Metadata, player: &PlayerBuilt) -> Prepared {
        self.live_part = LivePart::of(folders_with_own(metadata), player.messages.parent().unwrap_or(&metadata.workspace_root));
        for folder in &self.live_part.folders {
            if let Some(script) = self.scripts.get_mut(folder).filter(|script| script.watched.is_empty()) {
                script.watched = watched_by(&script.out_dir, folder);
                script.ran_for = script.watched_time();
            }
        }
        self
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
                let all = |name: &str| message[name].as_array().into_iter().flatten().map(words).collect::<Vec<String>>();
                script.cfgs = all("cfgs");
                (script.linked, script.link_folders) = (all("linked_libs"), all("linked_paths"));
                script.env = message["env"].as_array().into_iter().flatten().map(|pair| (words(&pair[0]), words(&pair[1]))).collect();
                // Only a script of the project's own runs again.
                if metadata.live_folders.contains(folder) {
                    script.watched = watched_by(&script.out_dir, folder);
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
                // The whole project is read after this.
                script.unread_since = None;
                has_run = true;
            }
        }
        if has_run { self.save() } else { Ok(()) }
    }

    /// Whether rustc would be told the same by the project's own scripts, whatever
    /// else they wrote. Not where the project has macros: one that cargo built
    /// again has the old one's place.
    pub fn has_same_settings(&self, other: &Prepared) -> bool {
        let is_same = |folder: &PathBuf| match (self.scripts.get(folder), other.scripts.get(folder)) {
            (Some(script), Some(other)) => script.has_same_settings(other),
            _ => false,
        };
        self.live_part.folders == other.live_part.folders && self.live_part.folders.iter().all(is_same) && self.live_part.folders.iter().all(|folder| !self.macros.contains_key(folder))
    }

    /// Takes the project's own scripts from `new`. What those of other crates wrote
    /// lies where it did.
    pub fn take_own(&mut self, mut new: Prepared) {
        self.scripts.extend(new.live_part.folders.iter().filter_map(|folder| new.scripts.remove_entry(folder)));
        self.live_part = new.live_part;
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

impl LivePart {
    /// `player`: the folder of the player it is for.
    fn of(folders: Vec<PathBuf>, player: &Path) -> LivePart {
        LivePart { folders, file: player.join("scripts.json"), note: player.join(NOTE), made_of: 0 }
    }
}

/// What cargo's answer depends on, but for the files in `sources`.
fn made_of(metadata: &Metadata, options: &Options, build_folder: &BuildFolder<'_>) -> u64 {
    let Options { purpose, folder, program: _, packages: _, tests_all_live: _, features, cargo_args, changed: _, builds_in: _ } = options;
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
    metadata.builds_with.iter().for_each(|folder| add_rust_files(folder, &mut sources));
    sources.sort();
    sources.dedup();
    sources
}

/// Those in a folder, but for what cargo and Git keep there.
pub fn add_rust_files(folder: &Path, files: &mut Vec<PathBuf>) {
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

/// What cargo said, and the mistakes it found.
fn ask_cargo(metadata: &Metadata, options: &Options, skipper: Option<&Path>, build_folder: &BuildFolder<'_>, settings: &Path) -> Result<(String, String), String> {
    // Not an error when cargo fails: mistakes in the project's source come
    // later, with their lines.
    let output: Output = tools::run_telling(&mut cargo_check(metadata, options, skipper, build_folder, settings)?, &|news| build_folder.tell(news))?;
    let words = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    Ok((words(&output.stdout), words(&output.stderr)))
}

/// The cargo that builds the project's own scripts and macros. In the player's
/// build folder: what that build has made, such as `syn`, is there already.
///
/// `settings`: a file for `settings_of`.
fn cargo_check(metadata: &Metadata, options: &Options, skipper: Option<&Path>, build_folder: &BuildFolder<'_>, settings: &Path) -> Result<Command, String> {
    fs::write(settings, settings_of(metadata, skipper.is_some())).map_err(|why| format!("{}: {why}", settings.display()))?;
    let mut command: Command = tools::cargo("check", &options.folder);
    command.args(["--message-format=json-render-diagnostics", "--target-dir"]).arg(build_folder.path());
    for id in &metadata.package_ids {
        command.args(["--package", id]);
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
    Ok(command)
}

/// Settings for cargo that build each package soonest, and the project's own
/// ones apart from every other project's.
///
/// Needed because cargo names what it builds of a package by its place in the
/// workspace: two clones of a repository would have one build script and one
/// `OUT_DIR`. The number of codegen units is part of the name too. A high one
/// has no other effect: rustc makes as many as the crate has modules.
///
/// `skips_checks`: whether rustc's stand-in works for it (`skip_checks`). What it
/// "checked" has a name of its own then: no cargo that has rustc check for real
/// may take one of its empty files for what rustc wrote. The names of what is
/// built stay: cargo gives `codegen-units` of the profile to nothing that a build
/// script or a macro is made of.
fn settings_of(metadata: &Metadata, skips_checks: bool) -> String {
    let units: u64 = 1_000 + written::number_of(&(&metadata.workspace_root, skips_checks)) % 1_000_000_000;
    let Quick { for_scripts, for_saves, .. } = &metadata.quick;
    let mut lines: BTreeMap<String, String> = BTreeMap::new();
    for_scripts.iter().for_each(|package| *lines.entry(package.clone()).or_default() += "opt-level = 0\n");
    for_saves.iter().for_each(|package| *lines.entry(package.clone()).or_default() += "opt-level = 1\n");
    for package in metadata.workspace_packages() {
        let name: String = metadata.own_tables.name_of(&package).map_or(package.clone(), str::to_string);
        *lines.entry(name).or_default() += &format!("codegen-units = {units}\n");
    }
    let of_packages = lines.iter().map(|(package, lines)| format!("[profile.dev.package.\"{package}\"]\n{lines}"));
    // Nobody steps through a script, and rustc takes half the time without.
    let of_all: String = format!("[profile.dev]\ndebug = false\n{}", if skips_checks { "codegen-units = 255\n" } else { "" });
    [of_all].into_iter().chain(of_packages).collect()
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

    /// Whether it says the same as `other` to rustc.
    pub fn has_same_settings(&self, other: &Script) -> bool {
        (&self.out_dir, &self.cfgs, &self.env, &self.linked, &self.link_folders) == (&other.out_dir, &other.cfgs, &other.env, &other.linked, &other.link_folders)
    }

    /// Runs the script again, as cargo does. `cfg`: see `Prepared`.
    pub fn run(&mut self, folder: &Path, metadata: &Metadata, cfg: &str) -> Result<(), String> {
        let program: &PathBuf = self.program.as_ref().ok_or("cargo did not say where the build script is")?;
        let ran_for: Option<SystemTime> = self.watched_time();
        // One that fails can have written some of its files.
        self.unread_since.get_or_insert(SystemTime::now() - STEP_OF_FILE_TIMES);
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
        let all = |name: &str| directives(&words, name).map(str::to_string).collect::<Vec<String>>();
        self.cfgs = all("rustc-cfg");
        (self.linked, self.link_folders) = (all("rustc-link-lib"), all("rustc-link-search"));
        self.env = directives(&words, "rustc-env").filter_map(|pair| pair.split_once('=')).map(|(name, value)| (name.to_string(), value.to_string())).collect();
        self.watched = watched_in(&words, folder);
        self.ran_for = ran_for;
        Ok(())
    }

    /// The texts that the script wrote and nobody has read yet.
    pub fn new_texts(&mut self) -> Vec<(PathBuf, String)> {
        self.unread_since.take().map_or_else(Vec::new, |since| files::texts_in(&self.out_dir, since))
    }

    fn to_json(&self) -> Value {
        let ran_for: Option<u64> = self.ran_for.and_then(|time| time.duration_since(UNIX_EPOCH).ok()).map(|time| time.as_nanos() as u64);
        json!({ "program": self.program, "out_dir": self.out_dir, "cfgs": self.cfgs, "env": self.env, "linked": self.linked, "link_folders": self.link_folders, "watched": self.watched, "ran_for": ran_for })
    }

    fn from_json(value: &Value) -> Option<Script> {
        let texts = |name: &str| value[name].as_array()?.iter().map(|text| Some(text.as_str()?.to_string())).collect::<Option<Vec<String>>>();
        Some(Script {
            program: value["program"].as_str().map(PathBuf::from),
            out_dir: value["out_dir"].as_str()?.into(),
            cfgs: texts("cfgs")?,
            env: value["env"].as_array()?.iter().map(|pair| Some((pair[0].as_str()?.to_string(), pair[1].as_str()?.to_string()))).collect::<Option<Vec<(String, String)>>>()?,
            linked: texts("linked")?,
            link_folders: texts("link_folders")?,
            watched: texts("watched")?.into_iter().map(PathBuf::from).collect(),
            ran_for: value["ran_for"].as_u64().map(|time| UNIX_EPOCH + Duration::from_nanos(time)),
            unread_since: None,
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
pub fn newest_in(path: &Path) -> Option<SystemTime> {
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
/// says "checked" to everything else. In `build_ahead` it fails for the project's
/// own build scripts.
///
/// Needed because cargo has no command that prepares a package without
/// checking all of its dependencies: 5 s instead of 40 for a TurboDot app.
/// Follows rust-analyzer's `rustc_wrapper` (MIT or Apache-2.0).
pub fn skip_checks() -> Option<ExitCode> {
    std::env::var_os(SKIPS_CHECKS)?;
    let mut args = std::env::args_os().skip(1);
    let rustc = args.next()?;
    let args: Vec<OsString> = args.collect();
    // Set where a build script runs: what it asks of rustc is its own business.
    let is_from_script: bool = std::env::var_os("CARGO_CFG_TARGET_ARCH").is_some();
    if !is_from_script {
        let args: Vec<String> = args.iter().filter_map(|arg| arg.to_str()).flat_map(written_out).collect();
        if is_check(&args) {
            // An error: cargo asks again at the next start.
            _ = write_empty(&args);
            return Some(ExitCode::SUCCESS);
        }
        if is_script_left_out() {
            return Some(ExitCode::FAILURE);
        }
    }
    let status = Command::new(rustc).args(args).env_remove(SKIPS_CHECKS).status().ok()?;
    Some(ExitCode::from(status.code().unwrap_or(1) as u8))
}

/// Whether rustc is asked for a build script that `LEAVES_SCRIPTS_OF` is for.
fn is_script_left_out() -> bool {
    let (Ok(folders), Ok(crate_name), Some(folder)) = (std::env::var(LEAVES_SCRIPTS_OF), std::env::var("CARGO_CRATE_NAME"), std::env::var_os("CARGO_MANIFEST_DIR")) else { return false };
    crate_name.starts_with("build_script_") && folders.lines().any(|one| Path::new(one) == Path::new(&folder))
}

/// `arg`: one argument for rustc, or `@file` with an argument on each line: that
/// is how cargo passes them on Windows when they are too long for a command line,
/// as those of a crate with many dependencies are.
fn written_out(arg: &str) -> Vec<String> {
    let from_file = arg.strip_prefix('@').and_then(|file| fs::read_to_string(file).ok());
    from_file.map_or_else(|| vec![arg.to_string()], |args| args.lines().map(str::to_string).collect())
}

/// Whether rustc is asked to check only.
fn is_check(args: &[String]) -> bool {
    args.iter().any(|arg| arg.starts_with("--emit=") && arg.contains("metadata") && !arg.contains("link"))
}

/// Writes empty files in the place of those that rustc would write.
///
/// Needed because cargo asks again, at each start, for what left no file: 200
/// times for a TurboDot app, which takes 4 s.
fn write_empty(args: &[String]) -> io::Result<()> {
    let value_of = |name: &str| args.iter().skip_while(|arg| *arg != name).nth(1);
    let (Some(folder), Some(name)) = (value_of("--out-dir"), value_of("--crate-name")) else { return Ok(()) };
    let end: &str = args.iter().find_map(|arg| arg.strip_prefix("-C").unwrap_or(arg).strip_prefix("extra-filename=")).unwrap_or_default();
    for file in [format!("lib{name}{end}.rmeta"), format!("{name}{end}.d")] {
        fs::write(Path::new(folder).join(file), "")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::manifest::cargo_args_of;
    use super::*;

    #[test]
    fn only_a_script_left_out_may_fail() {
        let own: [String; 1] = ["app@0.1.0".to_string()];
        let failed = |name: &str, what: &str| format!("   Compiling {name} v0.1.0\nerror: could not compile `{name}` ({what})\n\nCaused by:\n  process didn't exit successfully: `rinko rustc` (exit code: 1)\n");
        assert!(has_only_left_out(&failed("app", "build script"), &own));
        assert!(!has_only_left_out(&failed("pages", "build script"), &own));
        assert!(!has_only_left_out(&(failed("app", "build script") + &failed("pages", "lib")), &own));
        assert!(!has_only_left_out("", &own));
    }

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

        fn options(&self) -> Options {
            Options::of_test(&self.folder.join("app"))
        }

        fn prepare(&self) -> Prepared {
            self.try_to_prepare().unwrap()
        }

        fn try_to_prepare(&self) -> Result<Prepared, String> {
            let options: Options = self.options();
            let mut metadata: Metadata = Metadata::read(&options).unwrap();
            // Needed because with `CARGO_TARGET_DIR` set all these programs have one
            // folder, and one name in it: a test would read what another wrote.
            metadata.target_dir = self.folder.join("app/target");
            let build_folder = options.build_folder(&|_| ()).unwrap();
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
            is_check(&written_out(&format!("@{}", file.display())))
        };
        assert!(is_check(&written_out("--emit=dep-info,metadata")) && is_check_in("--crate-name\napp\n--emit=dep-info,metadata\n"));
        assert!(!is_check(&written_out("--emit=dep-info,metadata,link")) && !is_check_in("--crate-name\napp\n--emit=dep-info,link\n"));
        fs::remove_file(&file).unwrap();
    }

    /// The file the build script wrote.
    fn written(prepared: &Prepared) -> String {
        fs::read_to_string(prepared.scripts.values().next().unwrap().out_dir.join("words.rs")).unwrap()
    }

    /// The first time the script runs, it does what a person can do meanwhile:
    /// saves a file that it has read.
    #[test]
    fn a_file_saved_while_cargo_runs_the_scripts_is_taken_in() {
        let fixture = Fixture::new("saved-meanwhile");
        let words: &str = "let words = std::fs::read_to_string(\"words.txt\").unwrap();\n";
        let saves: String = format!("{words}    if words == \"one\" {{\n        std::fs::write(\"words.txt\", \"two\").unwrap();\n    }}\n");
        fixture.write("app/build.rs", &BUILD_SCRIPT.replace(words, &saves));
        let prepared: Prepared = fixture.prepare();
        assert_eq!((prepared.has_asked_cargo, written(&prepared).as_str()), (true, "two"));
        let again: Prepared = fixture.prepare();
        assert_eq!((again.has_asked_cargo, &again.scripts), (false, &prepared.scripts));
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

    /// Red when cargo refuses Rinko's settings: they and the person's can be for one
    /// package. Here for the program, its macro, a crate, and a crate that only its
    /// build script is made with.
    #[test]
    fn a_project_can_have_settings_for_single_packages() {
        let fixture = Fixture::new("settings");
        let file: PathBuf = fixture.folder.join("app/Cargo.toml");
        let manifest: String = fs::read_to_string(&file).unwrap() + "rustc-hash = \"2\"\n";
        let tables: String = ["*", "app", "shout", "engine@0.1", "rustc-hash"].map(|name| format!("[profile.dev.package.{name:?}]\nopt-level = 1\n")).concat();
        fs::write(&file, manifest + "[profile.dev.build-override]\nopt-level = 1\n" + &tables).unwrap();
        assert_eq!(written(&fixture.prepare()), "one");
    }

    /// The same for Storvald. Asks for an example that is not there: cargo looks at
    /// the settings first, and then builds nothing.
    #[test]
    fn cargo_takes_the_settings_for_storvald() {
        let storvald: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).with_file_name("storvald");
        let options = Options { program: Some("storvald".to_string()), cargo_args: cargo_args_of(&storvald), ..Options::of_test(&storvald) };
        let settings: PathBuf = std::env::temp_dir().join(format!("rinko-settings-{}.toml", std::process::id()));
        let mut command: Command = cargo_check(&Metadata::read(&options).unwrap(), &options, None, &options.build_folder(&|_| ()).unwrap(), &settings).unwrap();
        let why: String = tools::output_of(command.args(["--example", "none"])).unwrap_err();
        fs::remove_file(&settings).unwrap();
        assert!(why.contains("no example target named `none`"), "{why}");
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
        let mut fourth: Prepared = fixture.prepare();
        assert_eq!(fourth.scripts, third.scripts);

        // While the program runs, only what it wrote again is read.
        let (folder, script): (&PathBuf, &mut Script) = fourth.scripts.iter_mut().next().unwrap();
        assert!(script.new_texts().is_empty());
        let old: PathBuf = script.out_dir.join("old.rs");
        fs::write(&old, "old").unwrap();
        fs::File::options().write(true).open(&old).unwrap().set_modified(UNIX_EPOCH).unwrap();
        script.run(folder, &Metadata::read(&fixture.options()).unwrap(), &fourth.cfg).unwrap();
        assert_eq!(script.new_texts(), [(script.out_dir.join("words.rs"), "two".to_string())]);
        assert!(script.new_texts().is_empty());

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
