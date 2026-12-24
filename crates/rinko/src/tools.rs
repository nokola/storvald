//! Runs cargo and rustc.

use std::collections::HashMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::Mutex;

use serde_json::Value;

/// What `rustc -vV` said, by the folder it was asked in.
static KNOWN: Mutex<Option<HashMap<PathBuf, String>>> = Mutex::new(None);

/// A `rust-toolchain.toml` changed: rustc has to be asked again.
pub fn forget_versions() {
    *KNOWN.lock().unwrap() = None;
}

/// What `rustc -vV` says in this folder: a `rust-toolchain.toml` can choose
/// another Rust there. Asks once: starting rustc takes up to half a second.
pub fn rustc_version(folder: &Path) -> Result<String, String> {
    let folder: PathBuf = std::path::absolute(folder).map_err(|why| format!("{}: {why}", folder.display()))?;
    if let Some(known) = KNOWN.lock().unwrap().as_ref().and_then(|known| known.get(&folder)) {
        return Ok(known.clone());
    }
    let version: String = output_of(Command::new("rustc").arg("-vV").current_dir(&folder))?;
    KNOWN.lock().unwrap().get_or_insert_default().insert(folder, version.clone());
    Ok(version)
}

/// The computer's own target, such as `x86_64-pc-windows-msvc`. `version`:
/// from `rustc_version`.
pub fn host_of(version: &str) -> Result<&str, String> {
    version.lines().find_map(|line| line.strip_prefix("host: ")).ok_or_else(|| "rustc does not say what it builds for".to_string())
}

/// Cargo with this command, in this folder: there, so that a
/// `rust-toolchain.toml` above it counts.
pub fn cargo(name: &str, folder: &Path) -> Command {
    let mut command: Command = Command::new(cargo_program());
    command.arg(name).current_dir(folder);
    command
}

/// The cargo that started Rinko (`cargo run`), or the one on the `PATH`.
pub fn cargo_program() -> OsString {
    std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into())
}

/// What the command prints. When it fails: what it says about it.
pub fn output_of(command: &mut Command) -> Result<String, String> {
    let output: Output = run(command)?;
    // `cargo`, wherever it lies: `mistakes::of_cargo` leaves this line out.
    let name: String = Path::new(command.get_program()).file_stem().unwrap_or_default().to_string_lossy().into_owned();
    if !output.status.success() {
        return Err(format!("`{name}` failed:\n{}", String::from_utf8_lossy(&output.stderr)));
    }
    String::from_utf8(output.stdout).map_err(|_| format!("`{name}` does not answer in UTF-8"))
}

/// Runs the command to its end, however that is. One that fails for no reason
/// of its own gets a second try, with fewer things at once: what was built
/// until then is there already.
pub fn run(command: &mut Command) -> Result<Output, String> {
    let output: Output = command.stdin(Stdio::null()).output().map_err(|why| not_started(command, &why))?;
    if output.status.success() || !has_no_reason(&String::from_utf8_lossy(&output.stderr)) {
        return Ok(output);
    }
    let half: usize = std::thread::available_parallelism().map_or(1, |all| all.get() / 2).max(1);
    command.env("CARGO_BUILD_JOBS", half.to_string());
    command.output().map_err(|why| not_started(command, &why))
}

/// Why a command did not start.
fn not_started(command: &Command, why: &std::io::Error) -> String {
    /// As long as the path of a folder can be that Windows starts a program in.
    const LONGEST: usize = 247;
    /// `ERROR_DIRECTORY`: "The directory name is invalid".
    const NO_SUCH_FOLDER: i32 = 267;
    let letters: usize = command.get_current_dir().map_or(0, |folder| folder.as_os_str().len());
    if cfg!(windows) && why.raw_os_error() == Some(NO_SUCH_FOLDER) && letters > LONGEST {
        return format!("the path of the project's folder is too long: Windows starts no program in a folder whose path has more than {LONGEST} letters, and this one has {letters}");
    }
    format!("can't start `{}`: {why}", command.get_program().display())
}

/// Whether rustc or the linker ended without a word about the source, as they
/// do when the computer has no memory left.
///
/// `said`: what cargo wrote on its error output.
fn has_no_reason(said: &str) -> bool {
    let has_no_memory: bool = ["os error 1455", "LNK1102", "memory allocation of ", "Cannot allocate memory"].iter().any(|words| said.contains(words));
    // rustc ends with 1 when it has said what is wrong.
    let was_ended: bool = said.lines().any(|line| line.contains("process didn't exit successfully") && (line.contains("(exit code: 0x") || line.contains("(signal: ")));
    has_no_memory || was_ended || is_linker_silent(said)
}

/// rustc shows the linker's command line in one note and what it said in the
/// next.
fn is_linker_silent(said: &str) -> bool {
    let mut lines = said.lines().skip_while(|line| !line.starts_with("error: linking with ")).skip(1).take_while(|line| !line.starts_with("error"));
    let notes = lines.by_ref().filter_map(|line| line.trim_start().strip_prefix("= note:"));
    let words: Vec<&str> = notes.map(str::trim).filter(|note| !note.starts_with("some arguments are omitted")).collect();
    !words.is_empty() && words[1..].iter().all(|note| note.is_empty())
}

/// Cargo's messages in this text.
pub fn messages(output: &str) -> impl DoubleEndedIterator<Item = Value> {
    output.lines().filter(|line| line.starts_with('{')).filter_map(|line| serde_json::from_str::<Value>(line).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cargo's tests are started by a cargo that says where it lies.
    #[test]
    fn a_failure_names_cargo_and_not_its_place() {
        let said: String = output_of(Command::new(env!("CARGO")).arg("no-such-command")).unwrap_err();
        assert!(said.starts_with("`cargo` failed:\nerror: no such command"), "{said}");
    }

    #[test]
    fn a_failure_with_no_reason_is_told_from_a_mistake() {
        let linking = |said: &str| format!("   Compiling derive v1.0.0\nerror: linking with `link.exe` failed: exit code: 1\n  |\n  = note: \"link.exe\" \"/NOLOGO\" \"derive.o\"\n  = note: some arguments are omitted. use `--verbose` to show all linker arguments\n  = note: {said}\n\nerror: could not compile `derive` (lib) due to 1 previous error\n");
        assert!(has_no_reason(&linking("")));
        assert!(!has_no_reason(&linking("LINK : fatal error LNK1181: cannot open input file 'sqlite3.lib'")));
        assert!(has_no_reason("error: could not compile `wgpu` (lib)\n\nCaused by:\n  process didn't exit successfully: `rustc --crate-name wgpu` (exit code: 0xc0000005, STATUS_ACCESS_VIOLATION)\n"));
        assert!(has_no_reason("error: could not compile `wgpu` (lib)\n\nCaused by:\n  process didn't exit successfully: `rustc --crate-name wgpu` (signal: 9, SIGKILL: kill)\n"));
        assert!(has_no_reason("error: failed to mmap file: The paging file is too small for this operation to complete. (os error 1455)\n"));
        assert!(!has_no_reason("error[E0308]: mismatched types\n --> src/lib.rs:1:1\n\nerror: could not compile `app` (lib) due to 1 previous error\n"));
        assert!(!has_no_reason("error: failed to run custom build command for `sys v1.0.0`\n\nCaused by:\n  process didn't exit successfully: `build-script-build` (exit code: 101)\n"));
    }
}
