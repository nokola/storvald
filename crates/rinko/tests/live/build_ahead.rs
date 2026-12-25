//! `rinko build` does what a first start waits for, and nothing that a person
//! did not ask for. Whoever ends it ends all that it started.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::Instant;

use super::*;

/// The program uses `engine`, and its build script `pages`. Neither is the
/// project's own.
const DEPENDENCIES: &str = "engine = { path = \"engine\" }\n\n[build-dependencies]\npages = { path = \"pages\" }\n\n[package.metadata.rinko]\ncompiled = [\"engine\", \"pages\", \"slow\"]\n";
const SCRIPT: &str = "fn main() {\n    println!(\"cargo:rerun-if-changed=build.rs\");\n    println!(\"cargo:rustc-env=PAGE={}\", pages::first());\n    std::fs::write(\"ran.txt\", \"\").unwrap();\n}\n";
const PROGRAM: &str = "fn main() {\n    println!(\"{} {}\", env!(\"PAGE\"), engine::name());\n    loop {\n        std::thread::sleep(std::time::Duration::from_millis(100));\n    }\n}\n";

fn crate_in(folder: &Path, name: &str, files: &[(&str, &str)]) {
    write(&folder.join(name).join("Cargo.toml"), &new_package(name));
    write_all(&folder.join(name), files);
}

/// A project in a folder that was not there.
fn project_in(name: &str, dependencies: &str, files: &[(&str, &str)]) -> PathBuf {
    let folder: PathBuf = folder_of(name);
    _ = std::fs::remove_dir_all(&folder);
    crate_in(&folder, "engine", &[("src/lib.rs", "pub fn name() -> &'static str {\n    \"engine\"\n}\n")]);
    crate_in(&folder, "pages", &[("src/lib.rs", "pub fn first() -> &'static str {\n    \"home\"\n}\n")]);
    write(&folder.join("Cargo.toml"), &manifest(name, dependencies));
    write_all(&folder, files);
    folder
}

fn rinko_build(folder: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rinko"));
    command.arg("build").arg(folder).arg("--talk").stdin(Stdio::piped()).stdout(Stdio::piped());
    command
}

/// Runs it to its end. Returns each line that it said.
fn built(folder: &Path) -> (ExitStatus, Vec<String>) {
    let mut build: Child = rinko_build(folder).spawn().unwrap();
    // It ends when this does.
    let asks = build.stdin.take();
    let lines: Vec<String> = BufReader::new(build.stdout.take().unwrap()).lines().map(Result::unwrap).collect();
    let status: ExitStatus = build.wait().unwrap();
    drop(asks);
    (status, lines)
}

/// The project's files, but for `target`.
fn files_in(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let entries = std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path()).filter(|path| !path.ends_with("target"));
    entries.flat_map(|path| if path.is_dir() { files_in(&path) } else { BTreeMap::from([(path.clone(), std::fs::read(&path).unwrap())]) }).collect()
}

fn names_a_crate(line: &str) -> bool {
    ["Compiling engine", "Compiling pages"].iter().any(|words| line.contains(words))
}

#[test]
fn a_start_after_it_builds_no_crate() {
    const NAME: &str = "build-ahead";
    let folder: PathBuf = project_in(NAME, DEPENDENCIES, &[("build.rs", SCRIPT), ("src/main.rs", PROGRAM)]);
    let mut before = files_in(&folder);
    let (status, lines) = built(&folder);
    assert!(status.success(), "{lines:#?}");
    assert!(lines.iter().filter(|line| names_a_crate(line)).count() >= 2 && lines.iter().any(|line| line.starts_with("{\"builds\":")) && lines[0].starts_with("{\"step\":"), "{lines:#?}");
    assert!(!lines.iter().any(|line| line.contains("error")), "{lines:#?}");
    // What no cargo does without.
    let mut after = files_in(&folder);
    assert!(after.remove(&folder.join("Cargo.lock")).is_some() && after == before, "{:?}", after.keys());

    before = files_in(&folder);
    let (status, lines) = built(&folder);
    assert!(status.success() && lines.is_empty(), "{lines:#?}");
    assert!(files_in(&folder) == before);

    let live = Live::begin(NAME, PROGRAM, DEPENDENCIES);
    live.until(TIME_TO_START, |news| {
        assert!(!matches!(news, News::CargoSays(line) if names_a_crate(line)), "{news:?}");
        matches!(news, News::Printed { line, .. } if line == "home engine")
    });
    assert!(folder.join("ran.txt").exists());
}

#[test]
fn a_lock_that_does_not_fit_stays_as_it_is() {
    let folder: PathBuf = project_in("build-lock", DEPENDENCIES, &[("build.rs", SCRIPT), ("src/main.rs", PROGRAM)]);
    crate_in(&folder, "slow", &[("src/lib.rs", "")]);
    assert!(built(&folder).0.success());
    write(&folder.join("Cargo.toml"), &manifest("build-lock", &format!("slow = {{ path = \"slow\" }}\n{DEPENDENCIES}")));
    let before = files_in(&folder);
    let (status, lines) = built(&folder);
    assert!(!status.success() && lines.last().is_some_and(|line| line.starts_with("{\"failed\":") && line.contains("Cargo.lock")), "{lines:#?}");
    assert!(files_in(&folder) == before);
}

/// Says how low the priority of a build script is, and then ten times a second
/// that it runs, for two minutes.
const SLOW_SCRIPT: &str = r#"
#[cfg(windows)]
fn priority() -> String {
    unsafe extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetPriorityClass(process: isize) -> u32;
    }
    unsafe { GetPriorityClass(GetCurrentProcess()) }.to_string()
}

#[cfg(unix)]
fn priority() -> String {
    let said = std::process::Command::new("ps").args(["-o", "ni=", "-p", &std::process::id().to_string()]).output().unwrap();
    String::from_utf8(said.stdout).unwrap().trim().to_string()
}

fn main() {
    std::fs::write(format!("{BEATS}.priority"), priority()).unwrap();
    for beat in 0..1200 {
        std::fs::write(BEATS, beat.to_string()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}
"#;

/// `BELOW_NORMAL_PRIORITY_CLASS`, and the highest niceness.
const LOW: &str = if cfg!(windows) { "16384" } else { "19" };

#[test]
fn nothing_goes_on_when_it_ends() {
    let folder: PathBuf = project_in("build-ends", &format!("slow = {{ path = \"slow\" }}\n{DEPENDENCIES}"), &[("build.rs", SCRIPT), ("src/main.rs", PROGRAM)]);
    let beats: PathBuf = folder.join("target/beats.txt");
    std::fs::create_dir_all(folder.join("target")).unwrap();
    crate_in(&folder, "slow", &[("build.rs", &format!("const BEATS: &str = {beats:?};\n{SLOW_SCRIPT}")), ("src/lib.rs", "")]);
    for name in ["a word", "the end of its input", "killed"] {
        _ = std::fs::remove_file(&beats);
        let mut build: Child = rinko_build(&folder).stdout(Stdio::null()).spawn().unwrap();
        let started = Instant::now();
        while !beats.exists() {
            assert!(started.elapsed() < TIME_TO_START && build.try_wait().unwrap().is_none(), "{name}: the build script does not run");
            std::thread::sleep(Duration::from_millis(50));
        }
        assert_eq!(std::fs::read_to_string(folder.join("target/beats.txt.priority")).unwrap(), LOW);
        match name {
            "a word" => writeln!(build.stdin.as_mut().unwrap(), "\"quit\"").unwrap(),
            "killed" => build.kill().unwrap(),
            _ => drop(build.stdin.take()),
        }
        build.wait().unwrap();
        // What was on its way when it ended.
        std::thread::sleep(Duration::from_secs(1));
        let last: String = std::fs::read_to_string(&beats).unwrap();
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(std::fs::read_to_string(&beats).unwrap(), last, "{name}");
    }
}
