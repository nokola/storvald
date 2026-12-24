//! Builds the player: the program live code runs in.
//!
//! It holds every crate the project uses but does not own, compiled by rustc
//! once and at full speed, and `rinko_player`, which takes the live code in.
//! Its own source is a few lines that this file writes.
//!
//! The linker leaves out what nobody calls, and forgets the names of the rest.
//! So the program is linked twice: first to learn which crates are part of it,
//! then with a table of all their symbols (`symbols`).

use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};
use std::{fs, io};

use rayon::prelude::*;
use serde_json::Value;

use crate::symbols::{self, Symbol};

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
    /// The path of a function that takes nothing and runs the program, such as
    /// `d3::live::run`. `None`: `Player::serve` runs it.
    pub run: Option<String>,
    /// Where the player's source goes, and the finished program.
    pub folder: PathBuf,
    /// Where cargo works. Several players may share it.
    pub target_dir: PathBuf,
}

/// The finished player.
#[derive(Clone, Debug)]
pub struct PlayerBuilt {
    pub program: PathBuf,
    /// For `symbols::Compiled::read`.
    pub names: PathBuf,
    /// How long each step took. Empty: the player was there already.
    pub steps: Vec<(&'static str, Duration)>,
}

/// The player's name in cargo.
const PROGRAM: &str = "rinko-program";

/// Where the crate `rinko-player` is.
const PLAYER_CRATE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../rinko-player");

/// What a dependency is built with, whatever the project says for its own
/// crates: at full speed, for nobody steps through it. Its checks (`debug_assert!`,
/// overflow) stay as the project has them.
const PROFILE: [&str; 6] = ["opt-level=3", "debug=false", "incremental=false", "lto=\"off\"", "panic=\"unwind\"", "package.\"*\".opt-level=3"];

/// Builds the player, unless the one in `plan.folder` was made of the same.
pub fn build(plan: &PlayerPlan) -> Result<PlayerBuilt, String> {
    fs::create_dir_all(&plan.folder).map_err(|error| format!("can't make `{}`: {error}", plan.folder.display()))?;
    let rustc: String = output_of(command("rustc", plan).arg("-vV"))?;
    let host: &str = rustc.lines().find_map(|line| line.strip_prefix("host: ")).ok_or("rustc does not say what it builds for")?;
    let (manifest, source): (String, String) = (manifest(plan), source(plan));
    let mut built: PlayerBuilt = PlayerBuilt { program: plan.folder.join("player").with_extension(std::env::consts::EXE_EXTENSION), names: plan.folder.join("names.txt"), steps: Vec::new() };

    let stamp: String = stamp(plan, &rustc, &manifest, &source)?;
    let stamp_file: PathBuf = plan.folder.join("made-of.txt");
    let is_there: bool = built.program.exists() && built.names.exists();
    if is_there && fs::read_to_string(&stamp_file).is_ok_and(|old| old == stamp) {
        return Ok(built);
    }
    // A build that ends halfway must not be taken for this one.
    _ = fs::remove_file(&stamp_file);
    write(&plan.folder.join("Cargo.toml"), manifest.as_bytes())?;
    write(&plan.folder.join("src/main.rs"), source.as_bytes())?;
    if let Some(lock) = &plan.lock {
        fs::copy(lock, plan.folder.join("Cargo.lock")).map_err(|error| format!("can't copy `{}`: {error}", lock.display()))?;
    }

    let mut time = |step: &'static str, begun: Instant| built.steps.push((step, begun.elapsed()));
    let begun: Instant = Instant::now();
    let no_symbols: PathBuf = plan.folder.join("no-symbols.o");
    write(&no_symbols, &symbols::table_object(&[])?)?;
    let output: String = output_of(cargo(plan, host, &no_symbols).arg("--print=link-args"))?;
    time("build the crates", begun);

    let begun: Instant = Instant::now();
    let rlibs: Vec<PathBuf> = rlibs_linked(&output);
    if rlibs.is_empty() {
        return Err("rustc does not say which crates it links".into());
    }
    let symbols: Vec<Symbol> = symbols_of(&rlibs)?;
    let table: PathBuf = plan.folder.join("symbols.o");
    write(&table, &symbols::table_object(&symbols)?)?;
    symbols::write_names(&symbols, &built.names).map_err(|error| format!("can't write `{}`: {error}", built.names.display()))?;
    time("read their symbols", begun);

    let begun: Instant = Instant::now();
    let output: String = output_of(&mut cargo(plan, host, &table))?;
    put(&program_built(&output).ok_or("cargo built no program")?, &built.program).map_err(|error| format!("can't write `{}`: {error}. Is the program still running?", built.program.display()))?;
    time("link the program", begun);

    write(&stamp_file, stamp.as_bytes())?;
    Ok(built)
}

// ---- the player's source

fn manifest(plan: &PlayerPlan) -> String {
    let PlayerPlan { dependencies, extra_tables, .. } = plan;
    let dependencies: String = dependencies.iter().map(|line| format!("{line}\n")).collect();
    // A path in a TOML text without escapes, for Windows' `\`.
    format!(
        "[workspace]\n\n[package]\nname = \"{PROGRAM}\"\nversion = \"0.0.0\"\nedition = \"2024\"\n\n[dependencies]\nrinko-player = {{ path = '{PLAYER_CRATE}' }}\n{dependencies}\n{extra_tables}"
    )
}

fn source(plan: &PlayerPlan) -> String {
    // rustc links only the crates that the source names.
    let names = plan.dependencies.iter().filter_map(|line| line.split_once('=')).map(|(name, _)| name.trim().replace('-', "_"));
    let uses: String = names.map(|name| format!("use {name} as _;\n")).collect();
    let run: String = match &plan.run {
        Some(path) => format!("    {path}();\n"),
        None => "    let Some(player) = rinko_player::connect() else {\n        eprintln!(\"Rinko starts this program\");\n        std::process::exit(1);\n    };\n    std::process::exit(player.serve());\n".into(),
    };
    format!(
        "{uses}\nunsafe extern \"C\" {{\n    static {table}: rinko_player::compiled::TableStart;\n}}\n\nfn main() {{\n    // SAFETY: Rinko linked the table into this program.\n    unsafe {{ rinko_player::compiled::use_table(&raw const {table}) }};\n{run}}}\n",
        table = rinko_player::compiled::TABLE_NAME
    )
}

/// All that the finished player depends on, as one number. That is this
/// file's way to build it too.
fn stamp(plan: &PlayerPlan, rustc: &str, manifest: &str, source: &str) -> Result<String, String> {
    let mut made_of: DefaultHasher = DefaultHasher::new();
    (rustc, manifest, source, &plan.target_dir, include_str!("player_build.rs"), include_str!("symbols.rs")).hash(&mut made_of);
    if let Some(lock) = &plan.lock {
        read(lock)?.hash(&mut made_of);
    }
    hash_folder(Path::new(PLAYER_CRATE), &mut made_of).map_err(|error| format!("can't read `{PLAYER_CRATE}`: {error}"))?;
    Ok(format!("{:016x}\n", made_of.finish()))
}

fn hash_folder(folder: &Path, hasher: &mut DefaultHasher) -> io::Result<()> {
    let mut inside: Vec<PathBuf> = fs::read_dir(folder)?.map(|entry| Ok(entry?.path())).collect::<io::Result<_>>()?;
    inside.sort();
    for path in inside {
        if path.is_dir() {
            hash_folder(&path, hasher)?;
        } else {
            (path.file_name(), fs::read(&path)?).hash(hasher);
        }
    }
    Ok(())
}

// ---- cargo and rustc

fn command(program: &str, plan: &PlayerPlan) -> Command {
    let mut command: Command = Command::new(program);
    // There, so that a `rust-toolchain.toml` above it counts.
    command.current_dir(&plan.folder);
    command
}

/// Builds the program with this table of symbols.
fn cargo(plan: &PlayerPlan, host: &str, table: &Path) -> Command {
    let mut command: Command = command("cargo", plan);
    command.args(["rustc", "--bin", PROGRAM, "--message-format=json-render-diagnostics", "--target-dir"]).arg(&plan.target_dir);
    // Even though it is this computer's own: cargo then keeps what the program
    // is made of apart from build scripts and derives.
    command.args(["--target", host]);
    for setting in PROFILE {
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

/// What the command prints. When it fails: what it says about it.
fn output_of(command: &mut Command) -> Result<String, String> {
    let name: String = command.get_program().to_string_lossy().into_owned();
    let output: Output = command.stdin(Stdio::null()).output().map_err(|error| format!("can't start `{name}`: {error}"))?;
    if !output.status.success() {
        return Err(format!("`{name}` failed:\n{}", String::from_utf8_lossy(&output.stderr)));
    }
    String::from_utf8(output.stdout).map_err(|_| format!("`{name}` does not answer in UTF-8"))
}

/// Where cargo says it put the program.
fn program_built(output: &str) -> Option<PathBuf> {
    let messages = output.lines().filter_map(|line| serde_json::from_str::<Value>(line).ok());
    messages.filter_map(|message| message["executable"].as_str().map(PathBuf::from)).next_back()
}

/// The crates in the linker's command line, which rustc prints among cargo's
/// messages. Every part of it is in quotes, with each `\` twice.
fn rlibs_linked(output: &str) -> Vec<PathBuf> {
    let command_line = output.lines().filter(|line| !line.starts_with('{'));
    command_line.flat_map(|line| line.split('"')).filter(|part| part.ends_with(".rlib")).map(|part| PathBuf::from(part.replace("\\\\", "\\"))).collect()
}

/// The symbols of all of them, each once.
fn symbols_of(rlibs: &[PathBuf]) -> Result<Vec<Symbol>, String> {
    let all: Vec<Vec<Symbol>> = rlibs.par_iter().map(|rlib| symbols::symbols_in(rlib)).collect::<Result<_, String>>()?;
    let mut seen: HashSet<String> = HashSet::new();
    Ok(all.into_iter().flatten().filter(|symbol| seen.insert(symbol.name.clone())).collect())
}

// ---- files

fn read(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|error| format!("can't read `{}`: {error}", path.display()))
}

/// Also a file that already says it: to cargo, one that is newer than the
/// program makes it build the program again. Nothing else would, when only the
/// table of symbols has changed.
fn write(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let folder: &Path = path.parent().unwrap_or(path);
    fs::create_dir_all(folder).and_then(|()| fs::write(path, bytes)).map_err(|error| format!("can't write `{}`: {error}", path.display()))
}

/// The same file in a second place, without a copy where the disk can do that.
fn put(from: &Path, to: &Path) -> io::Result<()> {
    if to.exists() {
        fs::remove_file(to)?;
    }
    fs::hard_link(from, to).or_else(|_| fs::copy(from, to).map(|_| ()))
}
