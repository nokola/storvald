//! How long live code takes beside the same source built by rustc, as a debug
//! build and as a release. Prints a table.
//!
//! ```text
//! cargo test --release --test speed -- --ignored --nocapture
//! ```
//!
//! Gotcha: two tables can only be compared when the computer was as busy both
//! times. Two threads share a processor core. While other programs keep the
//! second one busy, live code takes up to 1.7 times as long, and a release up to
//! 1.4 times. The three builds are timed in turn, so that one table is right in
//! itself.

#[path = "../project/mod.rs"]
mod project;

use std::io::{BufRead, BufReader, ErrorKind, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command};
use std::sync::mpsc;
use std::time::Duration;

use project::{folder_of, manifest, options_of, write_all};
use rinko::session::{self, News, Settings};

const WORK: &str = include_str!("work.rs");
const KINDS: [&str; 8] = ["bodies", "chain", "game", "grid", "shapes", "sorting", "text", "words"];

/// How many times each build does each kind of work. The table has the middle one.
const ROUNDS: usize = 9;

/// The slowest that live code may be, in times of a release.
const LIMIT: f64 = 3.0;

#[test]
#[ignore = "takes half a minute, and says little in a debug build"]
fn live_code_takes_at_most_three_times_as_long_as_a_release() {
    let folder: PathBuf = folder_of("speed");
    // With what the last run kept, Rinko would read the project meanwhile.
    _ = std::fs::remove_dir_all(&folder);
    write_all(&folder, &[("Cargo.toml", &manifest("speed", "")), ("src/main.rs", WORK)]);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let mut release = Program::built(&folder, &listener, "release", &["-O"]);
    let mut debug = Program::built(&folder, &listener, "debug", &["-C", "debug-assertions=on"]);
    let mut live = Program::live(&folder, listener);

    let before: Option<Load> = Load::now();
    let mut rounds: Vec<Vec<[f64; 3]>> = vec![Vec::new(); KINDS.len()];
    for _ in 0..ROUNDS {
        for (kind, rounds) in KINDS.iter().zip(&mut rounds) {
            let [(release, right), (live, out), (debug, _)] = [&mut release, &mut live, &mut debug].map(|program| program.time(kind));
            // Work that is left out is fast too.
            assert_eq!(out, right, "`{kind}`");
            rounds.push([release, live, debug]);
        }
    }
    let busy: Option<f64> = before.zip(Load::now()).map(|(before, after)| after.busy_since(&before));

    println!("{:<10}{:>12}{:>12}{:>12}{:>18}", "", "release", "live", "debug", "live to release");
    let mut slow: Vec<&str> = Vec::new();
    for (kind, rounds) in KINDS.iter().zip(&rounds) {
        let [release, live, debug] = [0, 1, 2].map(|build| middle(rounds.iter().map(|round| round[build])) / 1000.0);
        let times: f64 = middle(rounds.iter().map(|round| round[1] / round[0]));
        println!("{kind:<10}{release:>9.1} µs{live:>9.1} µs{debug:>9.1} µs{times:>18.1}");
        if times > LIMIT {
            slow.push(kind);
        }
    }
    match busy {
        Some(busy) => println!("The computer was {:.0} % busy.", busy * 100.0),
        None => println!("How busy the computer was is not known here."),
    }
    assert!(slow.is_empty(), "more than {LIMIT} times a release: {}", slow.join(", "));
}

fn middle(all: impl Iterator<Item = f64>) -> f64 {
    let mut all: Vec<f64> = all.collect();
    all.sort_unstable_by(f64::total_cmp);
    all[all.len() / 2]
}

/// A build of `WORK` that runs, and waits for what to do. It ends with this.
struct Program {
    asks: TcpStream,
    answers: BufReader<TcpStream>,
}

impl Program {
    fn of(asks: TcpStream) -> Program {
        asks.set_nonblocking(false).unwrap();
        Program { answers: BufReader::new(asks.try_clone().unwrap()), asks }
    }

    fn built(folder: &Path, listener: &TcpListener, name: &str, options: &[&str]) -> Program {
        let program: PathBuf = folder.join(format!("{name}.exe"));
        let rustc = Command::new("rustc").args(["--edition", "2024", "-A", "warnings"]).args(options).arg("-o").arg(&program).arg(folder.join("src/main.rs")).status().unwrap();
        assert!(rustc.success());
        let mut running: Child = Command::new(&program).arg(address_of(listener)).spawn().unwrap();
        std::thread::spawn(move || running.wait());
        Program::of(listener.accept().unwrap().0)
    }

    fn live(folder: &Path, listener: TcpListener) -> Program {
        let (to, news) = mpsc::channel();
        let settings = Settings { options: options_of(folder), program_args: vec![address_of(&listener)], skipper: Some(env!("CARGO_BIN_EXE_rinko").into()), reads_output: true, ..Settings::default() };
        std::thread::spawn(move || session::run(settings, None, move |one| _ = to.send(one)));
        listener.set_nonblocking(true).unwrap();
        loop {
            match listener.accept() {
                Ok((asks, _)) => return Program::of(asks),
                Err(why) => assert_eq!(why.kind(), ErrorKind::WouldBlock, "{why}"),
            }
            match news.recv_timeout(Duration::from_millis(100)) {
                Ok(News::Mistakes { mistakes, .. }) if !mistakes.is_empty() => panic!("{mistakes:?}"),
                Ok(News::Failed(why)) => panic!("{why}"),
                Ok(_) | Err(mpsc::RecvTimeoutError::Timeout) => {}
                Err(why) => panic!("the session is over: {why}"),
            }
        }
    }

    /// How long it takes, in nanoseconds, and what comes out.
    fn time(&mut self, kind: &str) -> (f64, String) {
        self.asks.write_all(format!("{kind}
").as_bytes()).unwrap();
        let mut answer: String = String::new();
        self.answers.read_line(&mut answer).unwrap();
        let (nanoseconds, out) = answer.trim_end().split_once(' ').unwrap_or_else(|| panic!("`{kind}`: {answer}"));
        (nanoseconds.parse().unwrap(), out.to_string())
    }
}

fn address_of(listener: &TcpListener) -> String {
    listener.local_addr().unwrap().to_string()
}

/// What all processors together have done since the computer started, in a unit of
/// the system's.
struct Load {
    idle: u64,
    all: u64,
}

impl Load {
    #[cfg(windows)]
    fn now() -> Option<Load> {
        unsafe extern "system" {
            /// A `FILETIME` each. `kernel` has `idle` in it.
            fn GetSystemTimes(idle: *mut u64, kernel: *mut u64, user: *mut u64) -> i32;
        }
        let (mut idle, mut kernel, mut user) = (0, 0, 0);
        // SAFETY: each place has room for a `FILETIME`, 8 bytes.
        let is_known: bool = unsafe { GetSystemTimes(&mut idle, &mut kernel, &mut user) != 0 };
        is_known.then_some(Load { idle, all: kernel + user })
    }

    /// The first line of `/proc/stat`: user, nice, system, idle, and more kinds.
    #[cfg(target_os = "linux")]
    fn now() -> Option<Load> {
        let text: String = std::fs::read_to_string("/proc/stat").ok()?;
        let times: Vec<u64> = text.lines().next()?.split_whitespace().skip(1).filter_map(|time| time.parse().ok()).collect();
        Some(Load { idle: *times.get(3)?, all: times.iter().sum() })
    }

    #[cfg(not(any(windows, target_os = "linux")))]
    fn now() -> Option<Load> {
        None
    }

    fn busy_since(&self, before: &Load) -> f64 {
        1.0 - (self.idle - before.idle) as f64 / (self.all - before.all).max(1) as f64
    }
}
