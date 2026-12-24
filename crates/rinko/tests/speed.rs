//! How long live code takes beside the same source built by rustc, as a debug
//! build and as a release. Prints a table.
//!
//! ```text
//! cargo test --release --test speed -- --ignored --nocapture
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::Duration;

use rinko::project::Options;
use rinko::session::{self, News, Settings};

const WORK: &str = include_str!("speed/work.rs");

/// The slowest that live code may be, in times of a release.
const LIMIT: f64 = 3.0;

/// How long each kind of work took, in nanoseconds, and what came out.
type Times = HashMap<String, (f64, String)>;

#[test]
#[ignore = "takes half a minute, and says little in a debug build"]
fn live_code_takes_at_most_three_times_as_long_as_a_release() {
    let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("speed");
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"speed\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n").unwrap();
    std::fs::write(folder.join("src/main.rs"), WORK).unwrap();
    let release: Times = built(&folder, &["-O"]);
    let debug: Times = built(&folder, &["-C", "debug-assertions=on"]);
    let live: Times = live(&folder);

    let mut names: Vec<&String> = release.keys().collect();
    names.sort_unstable();
    println!("{:<10}{:>12}{:>12}{:>12}{:>18}", "", "release", "live", "debug", "live to release");
    let mut slow: Vec<&str> = Vec::new();
    for name in names {
        let [(release, right), (live, out), (debug, _)] = [&release[name], &live[name], &debug[name]];
        // Work that is left out is fast too.
        assert_eq!(out, right, "`{name}`");
        let times: f64 = live / release;
        println!("{name:<10}{:>9.1} µs{:>9.1} µs{:>9.1} µs{times:>18.1}", release / 1000.0, live / 1000.0, debug / 1000.0);
        if times > LIMIT {
            slow.push(name);
        }
    }
    assert!(slow.is_empty(), "more than {LIMIT} times a release: {}", slow.join(", "));
}

fn built(folder: &Path, options: &[&str]) -> Times {
    let program: PathBuf = folder.join(format!("built{}.exe", options.len()));
    let rustc = Command::new("rustc").args(["--edition", "2024", "-A", "warnings"]).args(options).arg("-o").arg(&program).arg(folder.join("src/main.rs")).status().unwrap();
    assert!(rustc.success());
    let output = Command::new(&program).output().unwrap();
    String::from_utf8_lossy(&output.stdout).lines().filter_map(time_in).collect()
}

fn live(folder: &Path) -> Times {
    let (to, news) = mpsc::channel();
    let settings = Settings { options: Options { folder: folder.to_path_buf(), ..Options::default() }, skipper: Some(env!("CARGO_BIN_EXE_rinko").into()), reads_output: true, ..Settings::default() };
    let session = std::thread::spawn(move || session::run(settings, None, move |one| _ = to.send(one)));
    let mut times: Times = HashMap::new();
    while let Ok(one) = news.recv_timeout(Duration::from_secs(300)) {
        match one {
            News::Printed { line, .. } => times.extend(time_in(&line)),
            News::Mistakes { mistakes, .. } if !mistakes.is_empty() => panic!("{mistakes:?}"),
            _ => {}
        }
    }
    session.join().unwrap().unwrap();
    times
}

/// `game 5210 47`.
fn time_in(line: &str) -> Option<(String, (f64, String))> {
    let (name, rest) = line.split_once(' ')?;
    let (nanoseconds, out) = rest.split_once(' ')?;
    Some((name.to_string(), (nanoseconds.parse().ok()?, out.to_string())))
}
