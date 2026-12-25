//! Runs cargo and rustc.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, mpsc};

use serde_json::Value;

use crate::children::Polite;

/// What cargo is at, for a person who waits.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CargoNews<'a> {
    /// `Compiling serde v1.0.228`, or a line of a mistake.
    Line(&'a str),
    /// So many of its steps are done.
    Built { done: u32, of: u32 },
}

impl CargoNews<'_> {
    /// Whether cargo is at something, and not telling what is wrong.
    pub fn is_progress(&self) -> bool {
        const STARTS: [&str; 7] = ["Adding ", "Blocking ", "Compiling ", "Downloaded ", "Downloading ", "Locking ", "Updating "];
        match self {
            CargoNews::Line(line) => STARTS.iter().any(|start| line.starts_with(start)),
            CargoNews::Built { .. } => true,
        }
    }

    /// Whether cargo has something to build. `Built` does not say that: it counts
    /// what was built at an earlier time, too.
    fn is_building(&self) -> bool {
        matches!(self, CargoNews::Line(line) if line.starts_with("Compiling "))
    }
}

impl fmt::Display for CargoNews<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CargoNews::Line(line) => f.write_str(line),
            CargoNews::Built { done, of } => write!(f, "{done} of {of}"),
        }
    }
}

/// What rustc said, by the folder it was asked in and the question.
static KNOWN: Mutex<Option<HashMap<(PathBuf, &str), String>>> = Mutex::new(None);

/// A `rust-toolchain.toml` changed: rustc has to be asked again.
pub fn forget_rustc() {
    *KNOWN.lock().unwrap() = None;
}

/// What `rustc -vV` says in this folder.
pub fn rustc_version(folder: &Path) -> Result<String, String> {
    rustc_says("-vV", folder)
}

/// The oldest Rust that Rinko's tests run with, `1.100`: on GitHub too
/// (`rinko.yml`).
const OLDEST_RUST: (u32, u32) = (1, 100);

/// An error where the Rust of this folder is too old for hot reload. `version`:
/// from `rustc_version`.
///
/// Needed because an older Rust can give a type another `TypeId` than Rinko does,
/// which no other check finds: a `downcast_ref` in the app would find nothing, and
/// nobody would say why.
pub fn check_rust(version: &str, folder: &Path) -> Result<(), String> {
    let Some(release) = version.lines().find_map(|line| line.strip_prefix("release: ")) else { return Ok(()) };
    let mut numbers = release.split('.').map_while(|number| number.parse::<u32>().ok());
    let (Some(major), Some(minor)) = (numbers.next(), numbers.next()) else { return Ok(()) };
    if (major, minor) >= OLDEST_RUST {
        return Ok(());
    }
    // `rustup update` changes nothing where a file asks for this very version.
    let asks_for_it = |file: &PathBuf| fs::read_to_string(file).is_ok_and(|text| text.contains(&format!("{major}.{minor}")));
    let folder: PathBuf = std::path::absolute(folder).unwrap_or_default();
    let mut files = folder.ancestors().flat_map(|folder| ["rust-toolchain.toml", "rust-toolchain"].map(|name| folder.join(name)));
    let what_to_do: String = match files.find(|file| file.exists()).filter(asks_for_it) {
        Some(file) => format!("Ask for one in `{}`", file.display()),
        None => "Run `rustup update`".to_string(),
    };
    Err(format!("Hot reload needs Rust {}.{} or newer. {what_to_do}", OLDEST_RUST.0, OLDEST_RUST.1))
}

/// What `rustc --print=cfg` says in this folder: what `#[cfg(…)]` finds true.
pub fn rustc_cfg(folder: &Path) -> Result<String, String> {
    rustc_says("--print=cfg", folder)
}

/// As `rustc_cfg`, with those that only Rust's own crates can ask for beside:
/// `target_c_long="i64"`, `target_has_threads`.
pub fn rustc_cfg_of_library(folder: &Path) -> Result<String, String> {
    output_of(Command::new("rustc").arg("--print=cfg").env("RUSTC_BOOTSTRAP", "1").current_dir(folder))
}

/// In this folder: a `rust-toolchain.toml` can choose another Rust there. Asks
/// once: starting rustc takes up to half a second.
fn rustc_says(question: &'static str, folder: &Path) -> Result<String, String> {
    let folder: PathBuf = std::path::absolute(folder).map_err(|why| format!("{}: {why}", folder.display()))?;
    let asked: (PathBuf, &str) = (folder, question);
    if let Some(known) = KNOWN.lock().unwrap().as_ref().and_then(|known| known.get(&asked)) {
        return Ok(known.clone());
    }
    let answer: String = output_of(Command::new("rustc").arg(question).current_dir(&asked.0))?;
    KNOWN.lock().unwrap().get_or_insert_default().insert(asked, answer.clone());
    Ok(answer)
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
    text_of(command, output)
}

/// `output_of` a cargo that tells what it is at.
pub fn output_telling(command: &mut Command, on_news: &dyn Fn(CargoNews<'_>)) -> Result<String, String> {
    let output: Output = run_telling(command, on_news)?;
    text_of(command, output)
}

fn text_of(command: &Command, output: Output) -> Result<String, String> {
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
    run_with(command, &|command| command.output())
}

/// `run` for a cargo that tells what it is at.
pub fn run_telling(command: &mut Command, on_news: &dyn Fn(CargoNews<'_>)) -> Result<Output, String> {
    // Else it shows how far it is only in a terminal. Wide enough for any
    // number of crates.
    command.env("CARGO_TERM_PROGRESS_WHEN", "always").env("CARGO_TERM_PROGRESS_WIDTH", "100");
    run_with(command, &|command| {
        let (mut child, polite) = Polite::start(command.stdout(Stdio::piped()).stderr(Stdio::piped()))?;
        let (mut stdout, mut stderr) = (child.stdout.take().expect("it is piped"), child.stderr.take().expect("it is piped"));
        std::thread::scope(|scope| {
            let (builds, hears) = mpsc::channel::<()>();
            if let Some(polite) = polite {
                scope.spawn(move || polite.step_back_while(&hears));
            }
            let on_news = move |news: CargoNews<'_>| {
                if news.is_building() {
                    _ = builds.send(());
                }
                on_news(news);
            };
            let printed = scope.spawn(move || {
                let mut printed: Vec<u8> = Vec::new();
                stdout.read_to_end(&mut printed).map(|_| printed)
            });
            let mut told = Told { on_news: &on_news, line: Vec::new(), is_returned: false, said: Vec::new(), last: (0, 0) };
            let mut part: [u8; 4096] = [0; 4096];
            loop {
                match stderr.read(&mut part)? {
                    0 => break,
                    count => part[..count].iter().for_each(|byte| told.take(*byte)),
                }
            }
            let stdout: Vec<u8> = printed.join().expect("reading does not panic")?;
            Ok(Output { status: child.wait()?, stdout, stderr: told.end() })
        })
    })
}

fn run_with(command: &mut Command, run: &dyn Fn(&mut Command) -> std::io::Result<Output>) -> Result<Output, String> {
    let output: Output = run(command.stdin(Stdio::null())).map_err(|why| not_started(command, &why))?;
    if output.status.success() || !has_no_reason(&String::from_utf8_lossy(&output.stderr)) {
        return Ok(output);
    }
    let half: usize = std::thread::available_parallelism().map_or(1, |all| all.get() / 2).max(1);
    command.env("CARGO_BUILD_JOBS", half.to_string());
    run(command).map_err(|why| not_started(command, &why))
}

/// Tells what cargo writes on its error output as it comes, and keeps it, but
/// for how far it is: that ends with a `\r` alone, and the next words are over
/// it.
struct Told<'a> {
    on_news: &'a dyn Fn(CargoNews<'_>),
    line: Vec<u8>,
    /// `line` ends with a `\r`.
    is_returned: bool,
    said: Vec<u8>,
    /// What `CargoNews::Built` said last: cargo writes it again at each crate.
    last: (u32, u32),
}

impl Told<'_> {
    fn take(&mut self, byte: u8) {
        match byte {
            b'\n' => {
                self.is_returned = false;
                let line: String = String::from_utf8_lossy(&self.line).trim().to_string();
                if !line.is_empty() {
                    (self.on_news)(CargoNews::Line(&line));
                }
                self.said.append(&mut self.line);
                self.said.push(b'\n');
            }
            b'\r' => {
                self.is_returned = true;
                if let Some((done, of)) = built_in(&String::from_utf8_lossy(&self.line)).filter(|now| *now != self.last) {
                    self.last = (done, of);
                    (self.on_news)(CargoNews::Built { done, of });
                }
            }
            _ => {
                if std::mem::take(&mut self.is_returned) {
                    self.line.clear();
                }
                self.line.push(byte);
            }
        }
    }

    fn end(mut self) -> Vec<u8> {
        if !self.is_returned {
            self.said.append(&mut self.line);
        }
        self.said
    }
}

/// How far cargo is: `Building [=====>    ] 120/287: serde, wgpu(build)`.
fn built_in(line: &str) -> Option<(u32, u32)> {
    let (_, rest) = line.trim_start().strip_prefix("Building [")?.split_once("] ")?;
    let (done, of) = rest.split([':', ' ']).next()?.split_once('/')?;
    Some((done.parse().ok()?, of.parse().ok()?))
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
    fn cargo_install_asks_for_the_same_rust() {
        assert_eq!(env!("CARGO_PKG_RUST_VERSION"), format!("{}.{}", OLDEST_RUST.0, OLDEST_RUST.1));
    }

    #[test]
    fn a_rust_that_is_too_old_is_told_with_what_to_do() {
        let folder: PathBuf = std::env::temp_dir().join(format!("rinko-old-rust-{}", std::process::id()));
        fs::create_dir_all(folder.join("app")).unwrap();
        let check = |release: &str| check_rust(&format!("rustc {release} (abc 2026-10-14)\nbinary: rustc\nrelease: {release}\nhost: x\n"), &folder.join("app"));
        for new in ["1.100.0", "1.101.0", "1.102.0-beta.3", "1.103.0-nightly", "2.0.0"] {
            assert_eq!(check(new), Ok(()), "{new}");
        }
        assert_eq!(check("1.99.1").unwrap_err(), "Hot reload needs Rust 1.100 or newer. Run `rustup update`");

        let file: PathBuf = folder.join("rust-toolchain.toml");
        fs::write(&file, "[toolchain]\nchannel = \"stable\"\n").unwrap();
        assert_eq!(check("1.99.1").unwrap_err(), "Hot reload needs Rust 1.100 or newer. Run `rustup update`");
        fs::write(&file, "[toolchain]\nchannel = \"1.99.1\"\n").unwrap();
        assert_eq!(check("1.99.1").unwrap_err(), format!("Hot reload needs Rust 1.100 or newer. Ask for one in `{}`", file.display()));
        fs::remove_dir_all(&folder).unwrap();
    }

    /// Red when the bar that cargo draws ends up in what it says is wrong.
    #[test]
    fn what_cargo_writes_is_told_as_it_comes() {
        let news = std::cell::RefCell::new(Vec::new());
        let on_news = |of_cargo: CargoNews<'_>| news.borrow_mut().push(of_cargo.to_string());
        let mut told = Told { on_news: &on_news, line: Vec::new(), is_returned: false, said: Vec::new(), last: (0, 0) };
        let written = "    Fetch [=>         ] 12.4%, 1.2MiB/s   \r   Compiling log v0.4.0\n    Building [>          ] 0/3: log       \r    Building [===>       ] 1/3: log, serde   \r    Building [===>       ] 1/3: serde      \rerror: no\r\n  --> src/lib.rs:1:1\n\nlast\n    Building [==========>] 3/3: app   \r";
        written.bytes().for_each(|byte| told.take(byte));
        assert_eq!(String::from_utf8(told.end()).unwrap(), "   Compiling log v0.4.0\nerror: no\n  --> src/lib.rs:1:1\n\nlast\n");
        assert_eq!(news.into_inner(), ["Compiling log v0.4.0", "0 of 3", "1 of 3", "error: no", "--> src/lib.rs:1:1", "last", "3 of 3"]);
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
