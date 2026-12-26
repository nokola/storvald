//! Builds the player: the program live code runs in.
//!
//! It holds every crate the project uses but does not own, compiled by rustc
//! once and at full speed, and `rinko_player`, which takes the live code in.
//! Its own source is a few lines that this file writes.
//!
//! The linker leaves out what nobody calls, and forgets the names of the rest.
//! So the program is linked twice: first to learn which crates are part of it,
//! then with a table of all their symbols (`symbols`).

mod shared;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, Instant, SystemTime};
use std::{fs, io};

use rayon::prelude::*;
use rinko_player::alone;
use rinko_player::message::{Change, NamedTest, ToPlayer};
use serde_json::Value;

use crate::build_folder::{self, BuildFolder};
use crate::player_source;
use crate::symbols::{self, Rlib, Symbol};
use crate::tools::{self, messages, output_telling};
use crate::written::{self, Stamp};
use shared::Shared;
pub(crate) use shared::{FOLDER as SHARED_PLAYERS, old as old_players};

/// What the player is made of.
#[derive(Clone, Debug, Default)]
pub struct PlayerPlan {
    /// Lines for `[dependencies]`: `d1 = { package = "serde", version =
    /// "=1.0.228", features = ["derive"] }`. For this computer alone, and
    /// without the project's own crates.
    pub dependencies: Vec<String>,
    /// More of its `Cargo.toml`, such as `[patch.crates-io]` and `[profile.dev]`.
    pub extra_tables: String,
    /// The project's `Cargo.lock`: the player gets the same versions.
    pub lock: Option<PathBuf>,
    /// Packages of the lock that the player does not hold, as `app@0.1.0`:
    /// the project's own. A new version of one makes no other player.
    pub not_in_it: Vec<String>,
    /// The path of a function that takes nothing and runs the program, such as
    /// `d3::live::run`. `None`: `Player::serve` runs it.
    pub run: Option<String>,
    /// Where the project's crates have `rinko-player` from, as `[patch.…]` calls
    /// it: `crates-io`, or the address of a git repository or a folder. They get
    /// the one Rinko brings.
    ///
    /// Needed because a program can hold only one: with two, the code that asks
    /// for Rinko finds another connection than the player's own.
    pub player_crate_places: Vec<String>,
    /// The features of `rinko-player` that the project's packages want.
    pub player_crate_features: Vec<String>,
    /// Whether the program takes its memory from the project's own
    /// `#[global_allocator]`, when it has one.
    pub has_allocator: bool,
    /// Where the finished program goes. A person sees its name among the programs
    /// that run on the computer.
    pub program: PathBuf,
    /// Where the player's source goes, and what `PlayerBuilt` names beside the
    /// program.
    pub folder: PathBuf,
}

/// The finished player.
#[derive(Clone, Debug)]
pub struct PlayerBuilt {
    pub program: PathBuf,
    /// For `symbols::Compiled::read`.
    pub names: PathBuf,
    /// What cargo said about the crates: a line of JSON for each one it built,
    /// and for each build script it ran.
    pub messages: PathBuf,
    /// Says whether the player still holds (`written`).
    pub note: PathBuf,
    /// What `rustc -vV` says: which Rust the crates are built with.
    pub rustc: String,
    /// How long each step took. Empty: the player was there already.
    pub steps: Vec<(&'static str, Duration)>,
}

/// `PlayerBuilt::note`.
const NOTE: &str = "made-of.txt";

impl PlayerBuilt {
    /// The one that `build` makes, whether it is there or not. `rustc`: what `rustc
    /// -vV` says.
    pub fn of(plan: &PlayerPlan, rustc: &str) -> PlayerBuilt {
        PlayerBuilt::in_folder(&plan.folder, plan.program.clone(), rustc)
    }

    /// Where the files of a player are, whether it is built or not.
    fn in_folder(folder: &Path, program: PathBuf, rustc: &str) -> PlayerBuilt {
        PlayerBuilt { program, names: folder.join("names.txt"), messages: folder.join("cargo.jsonl"), note: folder.join(NOTE), rustc: rustc.to_string(), steps: Vec::new() }
    }

    /// `PlayerPlan::folder`.
    pub fn folder(&self) -> &Path {
        self.note.parent().unwrap_or(&self.note)
    }

    /// Whether it is there, made of this, and no source file of it changed.
    fn holds(&self, made_of: u64) -> bool {
        [&self.program, &self.names, &self.messages].iter().all(|file| file.exists()) && written::still_holds(&self.note, made_of)
    }
}

/// The source files of the player in this folder that changed since it was built.
/// None where no player ever was.
pub fn changed_since(folder: &Path) -> Vec<PathBuf> {
    written::changed_in(&folder.join(NOTE))
}

/// The player's name in cargo. Another one for each player: cargo puts the
/// finished programs of all of them into one folder, by their names.
fn name_of(plan: &PlayerPlan) -> String {
    format!("rinko-program-{}", build_folder::name_of_folder(&plan.folder))
}

/// What Rinko has cargo build, whatever the project says for its own crates.
/// Nobody steps through it. Its checks (`debug_assert!`, overflow) stay as the
/// project has them.
const PROFILE: [&str; 5] = ["incremental=false", "lto=\"off\"", "panic=\"unwind\"", "package.\"*\".opt-level=3", "package.\"*\".debug=false"];

/// The player's own few lines, and `rinko-player`.
const OWN_PROFILE: [&str; 2] = ["opt-level=3", "debug=false"];

/// How cargo builds for a player, as arguments. With the same ones, and in the
/// same folder, cargo finds what it has built already.
///
/// `host`: this computer's own target. Named even so, because cargo then keeps
/// what a program is made of apart from build scripts and derives.
pub fn cargo_arguments(host: &str) -> Vec<String> {
    let settings = PROFILE.iter().flat_map(|setting| ["--config".to_owned(), format!("profile.dev.{setting}")]);
    ["--target".to_owned(), host.to_owned()].into_iter().chain(settings).collect()
}

/// Settings for cargo that build these packages soonest (`metadata::Quick`).
pub fn quick_settings(packages: &[String]) -> String {
    packages.iter().map(|package| format!("[profile.dev.package.\"{package}\"]\nopt-level = 0\n")).collect()
}

/// Builds the player, unless the one in `plan.folder` was made of the same.
/// `build_folder`: where cargo works.
pub fn build(plan: &PlayerPlan, build_folder: &BuildFolder<'_>) -> Result<PlayerBuilt, String> {
    for folder in [Some(plan.folder.as_path()), plan.program.parent()].into_iter().flatten() {
        fs::create_dir_all(folder).map_err(|why| format!("can't make `{}`: {why}", folder.display()))?;
    }
    let rustc: String = tools::rustc_version(&plan.folder)?;
    let host: &str = tools::host_of(&rustc)?;
    let player_crate: PathBuf = player_source::folder_in(build_folder.path());
    let (manifest, source): (String, String) = (manifest(plan, &name_of(plan), &player_crate), source(plan));
    let file = |name: &str| plan.folder.join(name);
    let mut built: PlayerBuilt = PlayerBuilt::of(plan, &rustc);
    let shared = Shared::of(build_folder.path(), made_of(plan, &rustc, &self::manifest(plan, "", &player_crate), &source)?, &built);

    let made_of: u64 = made_of(plan, &rustc, &manifest, &source)?;
    if built.holds(made_of) {
        return Ok(built);
    }
    // The one it waited for may have built just this player.
    build_folder.hold()?;
    if built.holds(made_of) {
        return Ok(built);
    }
    // A build that ends halfway must not be taken for this one.
    written::let_lapse(&built.note).map_err(|why| format!("can't write `{}`: {why}", built.note.display()))?;
    let started: SystemTime = SystemTime::now();
    let step_started: Instant = Instant::now();
    // An error: it is built, as if there were none.
    if let Ok(Some(sources)) = shared.take(&built) {
        written::note(&built.note, made_of, &sources, started).map_err(|why| format!("can't write `{}`: {why}", built.note.display()))?;
        built.steps.push(("take the one of another project", step_started.elapsed()));
        return Ok(built);
    }
    write_crate(plan, &player_crate)?;

    let started: SystemTime = SystemTime::now();
    let mut time = |step: &'static str, step_started: Instant| built.steps.push((step, step_started.elapsed()));
    let step_started: Instant = Instant::now();
    let no_symbols: PathBuf = file("no-symbols.o");
    write(&no_symbols, &symbols::table_object(&[])?)?;
    let output: String = output_telling(cargo(plan, build_folder, host, &no_symbols).arg("--print=link-args"), &|news| build_folder.tell(news))?;
    time("build the crates", step_started);

    let step_started: Instant = Instant::now();
    let crates: Vec<Rlib> = crates_linked(&output)?;
    let table: PathBuf = file("symbols.o");
    write(&table, &symbols::table_object(&each_once(&crates))?)?;
    symbols::write_names(&crates, &built.names).map_err(|why| format!("can't write `{}`: {why}", built.names.display()))?;
    time("read their symbols", step_started);

    let step_started: Instant = Instant::now();
    let output: String = output_telling(&mut cargo(plan, build_folder, host, &table), &|news| build_folder.tell(news))?;
    let program: PathBuf = messages(&output).filter_map(|message| message["executable"].as_str().map(PathBuf::from)).next_back().ok_or("cargo built no program")?;
    put(&program, &built.program, |from, to| fs::copy(from, to).map(|_| ())).map_err(|why| format!("can't write `{}`: {why}", built.program.display()))?;
    // Code for the program that was there.
    _ = fs::remove_file(alone::code_file(&built.program));
    write(&built.messages, output.as_bytes())?;
    time("link the program", step_started);

    let mut sources: Vec<PathBuf> = source_files(&program)?;
    written::note(&built.note, made_of, &sources, started).map_err(|why| format!("can't write `{}`: {why}", built.note.display()))?;
    sources.retain(|file| !file.starts_with(&plan.folder));
    // An error costs the next project its time, and nothing else.
    _ = shared.give(build_folder.path(), &built, &sources, started);
    Ok(built)
}

/// Has the player at a second place, under another name.
pub fn put_player(player: &Path, place: &Path) -> io::Result<()> {
    if Stamp::of(place) == Stamp::of(player) {
        return Ok(());
    }
    fs::create_dir_all(place.parent().unwrap_or(place))?;
    // One file for both, where the disk can do that: nobody writes the
    // player's, a new one takes its name.
    put(player, place, link_or_copy)
}

fn link_or_copy(from: &Path, to: &Path) -> io::Result<()> {
    fs::hard_link(from, to).or_else(|_| fs::copy(from, to).map(|_| ()))
}

/// Puts a program at `place` that runs without Rinko: the player, with this
/// code beside it. `main`: the live function to run.
pub fn write_alone(player: &Path, place: &Path, changes: Vec<Change>, main: String) -> io::Result<()> {
    put_player(player, place)?;
    alone::write_code(place, changes, main)
}

/// Writes the file from which the player runs these tests when one of them
/// starts it again (`message::TESTS`).
pub fn write_tests(file: &Path, changes: Vec<Change>, tests: Vec<NamedTest>) -> io::Result<()> {
    fs::create_dir_all(file.parent().unwrap_or(file))?;
    alone::write_file(file, changes, ToPlayer::Tests(tests))
}

// ---- the player's source

/// Writes what cargo makes the player of.
pub fn write_crate(plan: &PlayerPlan, player_crate: &Path) -> Result<(), String> {
    write(&plan.folder.join("Cargo.toml"), manifest(plan, &name_of(plan), player_crate).as_bytes())?;
    write(&plan.folder.join("src/main.rs"), source(plan).as_bytes())?;
    player_source::write(player_crate).map_err(|why| format!("can't write `rinko-player`: {why}"))?;
    match &plan.lock {
        Some(lock) => write(&plan.folder.join("Cargo.lock"), lock_for_player(lock)?.as_bytes()),
        None => Ok(()),
    }
}

/// `player_crate`: the folder of the `rinko-player` that Rinko brings.
fn manifest(plan: &PlayerPlan, name: &str, player_crate: &Path) -> String {
    let PlayerPlan { dependencies, extra_tables, player_crate_places, player_crate_features, .. } = plan;
    let player_crate: String = format!("path = {:?}", player_crate.display().to_string().replace('\\', "/"));
    let dependencies: String = dependencies.iter().map(|line| format!("{line}\n")).collect();
    let patches: String = player_crate_places.iter().map(|place| format!("\n[patch.{place:?}.rinko-player]\n{player_crate}\n")).collect();
    format!(
        "[workspace]\n\n[package]\nname = \"{name}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[dependencies]\nrinko-player = {{ {player_crate}, features = {player_crate_features:?} }}\n{dependencies}\n{extra_tables}\n{patches}"
    )
}

/// The project's `Cargo.lock`, without the version of `rinko-player` it names:
/// cargo would keep to that one, and pass over the one Rinko brings.
fn lock_for_player(lock: &Path) -> Result<String, String> {
    let text: String = fs::read_to_string(lock).map_err(|why| format!("can't read `{}`: {why}", lock.display()))?.replace("\r\n", "\n");
    let packages = text.split("\n\n").filter(|package| !package.contains("\nname = \"rinko-player\"\n"));
    Ok(packages.collect::<Vec<&str>>().join("\n\n"))
}

fn source(plan: &PlayerPlan) -> String {
    // rustc links only the crates that the source names.
    let names = plan.dependencies.iter().filter_map(|line| line.split_once('=')).map(|(name, _)| name.trim().replace('-', "_"));
    let uses: String = names.map(|name| format!("use {name} as _;\n")).collect();
    let run: String = match &plan.run {
        Some(path) => format!("    {path}();\n"),
        None => "    std::process::exit(rinko_player::alone::run_program());\n".into(),
    };
    let allocator: &str = if plan.has_allocator { "#[global_allocator]\nstatic ALLOCATOR: rinko_player::allocator::Allocator = rinko_player::allocator::Allocator;\n\n" } else { "" };
    format!(
        "{uses}\n{allocator}unsafe extern \"C\" {{\n    static {table}: rinko_player::compiled::TableStart;\n}}\n\nfn main() {{\n    // SAFETY: Rinko linked the table into this program.\n    unsafe {{ rinko_player::compiled::use_table(&raw const {table}) }};\n{run}}}\n",
        table = rinko_player::compiled::TABLE_NAME
    )
}

/// All that the finished player depends on, but for source files, as one
/// number. That is this file's way to build it too.
fn made_of(plan: &PlayerPlan, rustc: &str, manifest: &str, source: &str) -> Result<u64, String> {
    let lock: String = match &plan.lock {
        Some(lock) => fs::read_to_string(lock).map_err(|why| format!("can't read `{}`: {why}", lock.display()))?,
        None => String::new(),
    };
    let packages: Vec<&str> = locked(&lock, &plan.not_in_it).collect();
    Ok(written::number_of(&(rustc, manifest, source, packages, include_str!("player_build.rs"), include_str!("symbols.rs"), include_str!("thread_addresses.rs"))))
}

/// The packages in the text of a `Cargo.lock`, without some.
fn locked<'a>(lock: &'a str, without: &'a [String]) -> impl Iterator<Item = &'a str> {
    let value = |package: &'a str, name: &str| package.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(" = \"")?.strip_suffix('"')).unwrap_or_default();
    lock.split("[[package]]").map(str::trim).filter(move |package| !without.contains(&format!("{}@{}", value(package, "name"), value(package, "version"))))
}

/// The source files of every crate that comes from a folder of this computer.
/// Cargo writes them beside the program: `program: file file`, with a `\`
/// before each space in a name.
fn source_files(program: &Path) -> Result<Vec<PathBuf>, String> {
    let list: PathBuf = program.with_extension("d");
    let text: String = fs::read_to_string(&list).map_err(|why| format!("can't read `{}`: {why}", list.display()))?;
    let files: &str = text.lines().next().and_then(|line| line.split_once(": ")).map_or("", |(_, files)| files);
    Ok(files.replace("\\ ", "\0").split(' ').filter(|file| !file.is_empty()).map(|file| PathBuf::from(file.replace('\0', " "))).collect())
}

// ---- cargo and rustc

/// Builds the program with this table of symbols.
fn cargo(plan: &PlayerPlan, build_folder: &BuildFolder<'_>, host: &str, table: &Path) -> Command {
    let mut command: Command = tools::cargo("rustc", &plan.folder);
    command.args(["--bin", &name_of(plan), "--message-format=json-render-diagnostics", "--target-dir"]).arg(build_folder.path()).args(cargo_arguments(host));
    for setting in OWN_PROFILE {
        command.args(["--config", &format!("profile.dev.{setting}")]);
    }
    command.arg("--").arg(format!("-Clink-arg={}", table.display()));
    if cfg!(target_env = "msvc") {
        // Live code is not optimized as well as rustc's, and takes more of
        // the stack. 8 MB: as Linux and macOS give the main thread.
        command.arg("-Clink-arg=/STACK:8388608");
        // Saves the search for functions with equal code.
        command.arg("-Clink-arg=/OPT:NOICF");
    }
    command
}

/// The crates in the linker's command line, which rustc prints among cargo's
/// messages. Every part of it is in quotes, with each `\` twice.
fn crates_linked(output: &str) -> Result<Vec<Rlib>, String> {
    let versions: HashMap<String, String> = versions_by_file(output);
    let command_line = output.lines().filter(|line| !line.starts_with('{'));
    let rlibs: Vec<PathBuf> = command_line.flat_map(|line| line.split('"')).filter(|part| part.ends_with(".rlib")).map(|part| PathBuf::from(part.replace("\\\\", "\\"))).collect();
    if rlibs.is_empty() {
        return Err("rustc does not say which crates it links".into());
    }
    let version_of = |rlib: &Path| versions.get(rlib.file_name()?.to_str()?).cloned();
    rlibs.par_iter().map(|rlib| Rlib::read(rlib, version_of(rlib))).collect()
}

/// The version of each crate cargo built, by its file's name, which no two
/// share. What comes with Rust is not among them.
fn versions_by_file(output: &str) -> HashMap<String, String> {
    let mut versions: HashMap<String, String> = HashMap::new();
    for message in messages(output) {
        // `registry+https://…#serde@1.0.228`, `path+file:///…/app#0.1.0`
        let Some((_, about)) = message["package_id"].as_str().and_then(|id| id.rsplit_once('#')) else { continue };
        let version: &str = about.rsplit_once('@').map_or(about, |(_, version)| version);
        for file in message["filenames"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            let name = Path::new(file).file_name().unwrap_or_default().to_string_lossy().into_owned();
            versions.insert(name, version.to_owned());
        }
    }
    versions
}

/// The symbols of all of them, each once.
fn each_once(crates: &[Rlib]) -> Vec<Symbol> {
    let mut seen: HashSet<&str> = HashSet::new();
    crates.iter().flat_map(|one| &one.symbols).filter(|symbol| seen.insert(&symbol.name)).cloned().collect()
}

// ---- files

/// Also a file that already says it: to cargo, one that is newer than the
/// program makes it build the program again. Nothing else would, when only the
/// table of symbols has changed.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let folder: &Path = path.parent().unwrap_or(path);
    fs::create_dir_all(folder).and_then(|()| fs::write(path, bytes)).map_err(|why| format!("can't write `{}`: {why}", path.display()))
}

/// Has a program take the place of another, which may be running: that one
/// gets another name. `make`: writes the first file to the second place.
///
/// WARNING: cargo's own file is to be copied, not linked. While a program runs,
/// Windows lets nobody write its file, under whatever name, and cargo has to
/// write its own again.
fn put(from: &Path, to: &Path, make: impl Fn(&Path, &Path) -> io::Result<()>) -> io::Result<()> {
    let new: PathBuf = to.with_extension("new");
    _ = fs::remove_file(&new);
    make(from, &new)?;
    remove_old(to);
    if to.exists() {
        let written: u64 = Stamp::of(to).map_or(0, |stamp| stamp.nanoseconds);
        fs::rename(to, to.with_extension(format!("{written:x}.old")))?;
    }
    fs::rename(&new, to)
}

/// Deletes what `put` gave another name, but for programs that still run.
fn remove_old(program: &Path) {
    let folder = program.parent().and_then(|folder| fs::read_dir(folder).ok());
    let files = folder.into_iter().flatten().flatten().map(|entry| entry.path());
    files.filter(|file| file.extension().is_some_and(|it| it == "old")).for_each(|file| _ = fs::remove_file(file));
}
