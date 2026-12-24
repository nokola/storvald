//! What a project needs before its source can be read: the files build scripts
//! write, and the procedural macros as libraries.
//!
//! Cargo runs once for each `Cargo.toml`. After that a build script runs again
//! by itself when a file it watches changes: a tenth of the time.

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::SystemTime;

use rustc_hash::FxHashMap;
use serde_json::Value;

use super::metadata::{Metadata, Options};

/// Set for rustc's stand-in (`skip_checks`).
const SKIPS_CHECKS: &str = "RINKO_SKIPS_CHECKS";

/// What cargo built and ran, by the package's folder.
#[derive(Clone, Debug, Default)]
pub struct Prepared {
    pub scripts: FxHashMap<PathBuf, Script>,
    /// Procedural macros: the library each package became.
    pub macros: FxHashMap<PathBuf, PathBuf>,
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
}

impl Prepared {
    /// Lets cargo build and run the build scripts, and build the macros.
    ///
    /// `skipper`: a program whose `main` starts with `skip_checks`. With it
    /// cargo builds only what this needs. Without it cargo checks every
    /// dependency too.
    pub fn make(metadata: &Metadata, options: &Options, skipper: Option<&Path>) -> Result<Prepared, String> {
        let mut command = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
        command.args(["check", "--quiet", "--message-format=json", "--package", &metadata.package, "--target-dir"]).arg(metadata.own_dir().join("scripts"));
        command.args(&options.cargo_args).current_dir(&options.folder);
        for feature in &metadata.wanted_features {
            command.args(["--features", feature]);
        }
        if let Some(skipper) = skipper {
            command.env("RUSTC_WRAPPER", skipper).env(SKIPS_CHECKS, "1");
        }
        let output = command.output().map_err(|why| format!("cargo did not start: {why}"))?;
        let mut prepared = Prepared::default();
        for line in String::from_utf8_lossy(&output.stdout).lines().filter(|line| line.starts_with('{')) {
            if let Ok(message) = serde_json::from_str::<Value>(line) {
                prepared.take(&message, metadata);
            }
        }
        // The project's own mistakes come later, with their lines. A script
        // that failed is one nothing else will show.
        let words: String = String::from_utf8_lossy(&output.stderr).into_owned();
        match words.contains("failed to run custom build command") || (!output.status.success() && prepared.scripts.is_empty() && prepared.macros.is_empty() && skipper.is_some()) {
            true => Err(words.trim().to_string()),
            false => Ok(prepared),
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
                script.watched = watched_by(&script.out_dir, folder);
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
}

impl Script {
    /// The newest time a watched file was written.
    pub fn watched_time(&self) -> Option<SystemTime> {
        self.watched.iter().filter_map(|path| newest_in(path)).max()
    }

    /// Runs the script again, as cargo does.
    pub fn run(&mut self, folder: &Path, metadata: &Metadata) -> Result<(), String> {
        let program: &PathBuf = self.program.as_ref().ok_or("cargo did not say where the build script is")?;
        let mut command = Command::new(program);
        command.current_dir(folder).env("OUT_DIR", &self.out_dir).envs(metadata.script_env(folder)?);
        let output = command.output().map_err(|why| format!("the build script did not start: {why}"))?;
        if !output.status.success() {
            return Err(String::from_utf8_lossy(&output.stderr).trim().to_string());
        }
        let words: String = String::from_utf8_lossy(&output.stdout).into_owned();
        self.cfgs = directives(&words, "rustc-cfg").map(str::to_string).collect();
        self.env = directives(&words, "rustc-env").filter_map(|pair| pair.split_once('=')).map(|(name, value)| (name.to_string(), value.to_string())).collect();
        self.watched = directives(&words, "rerun-if-changed").map(|path| folder.join(path)).collect();
        Ok(())
    }
}

/// The values of `cargo:name=value` and `cargo::name=value` lines.
fn directives<'a>(words: &'a str, name: &'a str) -> impl Iterator<Item = &'a str> {
    words.lines().filter_map(move |line| {
        let line: &str = line.trim().strip_prefix("cargo:")?;
        line.strip_prefix(':').unwrap_or(line).strip_prefix(name)?.strip_prefix('=')
    })
}

/// Cargo keeps what a script printed beside its `out` folder.
fn watched_by(out_dir: &Path, folder: &Path) -> Vec<PathBuf> {
    let printed: String = out_dir.parent().and_then(|it| std::fs::read_to_string(it.join("output")).ok()).unwrap_or_default();
    let named: Vec<PathBuf> = directives(&printed, "rerun-if-changed").map(|path| folder.join(path)).collect();
    match named.is_empty() {
        true => vec![folder.to_path_buf()],
        false => named,
    }
}

fn newest_in(path: &Path) -> Option<SystemTime> {
    let about = std::fs::metadata(path).ok()?;
    let own: Option<SystemTime> = about.modified().ok();
    if !about.is_dir() {
        return own;
    }
    let inside = std::fs::read_dir(path).ok()?.flatten().filter(|entry| entry.file_name() != "target" && entry.file_name() != ".git");
    inside.filter_map(|entry| newest_in(&entry.path())).chain(own).max()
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
    let is_check: bool = args.iter().filter_map(|arg| arg.to_str()).any(|arg| arg.starts_with("--emit=") && arg.contains("metadata") && !arg.contains("link"));
    if is_check && !is_from_script {
        return Some(ExitCode::SUCCESS);
    }
    let status = Command::new(rustc).args(args).env_remove(SKIPS_CHECKS).status().ok()?;
    Some(ExitCode::from(status.code().unwrap_or(1) as u8))
}
