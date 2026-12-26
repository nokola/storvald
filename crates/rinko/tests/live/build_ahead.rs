//! `rinko build` does what a first start waits for, and nothing that a person
//! did not ask for. Whoever ends it ends all that it started.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};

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

/// With a build folder for this project alone: `build` ends when another Rinko waits
/// for the folder, and the start of any other test would do that.
fn rinko(word: &str, folder: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_rinko"));
    command.arg(word).arg(folder).arg("--talk").env("RINKO_BUILD", folder.with_extension("builds")).stdin(Stdio::piped()).stdout(Stdio::piped());
    command
}

/// Runs it to its end. Returns each line that it said.
fn built(folder: &Path) -> (ExitStatus, Vec<String>) {
    let mut build: Child = rinko("build", folder).spawn().unwrap();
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
    let folder: PathBuf = project_in("build-ahead", DEPENDENCIES, &[("build.rs", SCRIPT), ("src/main.rs", PROGRAM)]);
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

    let mut run: Child = rinko("run", &folder).spawn().unwrap();
    let mut lines = BufReader::new(run.stdout.take().unwrap()).lines().map(Result::unwrap).inspect(|line| assert!(!names_a_crate(line), "{line}"));
    assert!(lines.any(|line| line.contains("home engine")), "it never ran");
    assert!(folder.join("ran.txt").exists());
    drop(run.stdin.take());
    lines.for_each(drop);
    run.wait().unwrap();
    // `build` left nothing to check either.
    let said: String = std::fs::read_to_string(target_of(&folder).join("rinko/player/build-ahead/scripts-cargo.jsonl")).unwrap();
    let of_engine: Vec<&str> = said.lines().filter(|line| line.contains("compiler-artifact") && line.contains("\"name\":\"engine\"")).collect();
    assert!(!of_engine.is_empty() && of_engine.iter().all(|line| line.contains("\"fresh\":true")), "{of_engine:#?}");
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

/// Says ten times a second that a build script runs, and how low its priority is,
/// for two minutes.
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
    for beat in 0..BEATS {
        std::fs::write(FILE, beat.to_string()).unwrap();
        std::fs::write(format!("{FILE}.priority"), priority()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}
"#;

/// How often the script says so when nobody ends it.
const BEATS: u32 = 1200;

/// Waits until no more come.
fn last_beat(beats: &Path) -> u32 {
    // Empty: it was ended while it wrote.
    let now = || std::fs::read_to_string(beats).unwrap().parse::<u32>().unwrap_or_default();
    let mut last: u32 = now();
    loop {
        std::thread::sleep(Duration::from_secs(2));
        if now() == last {
            return last;
        }
        last = now();
    }
}

/// `BELOW_NORMAL_PRIORITY_CLASS`, and the highest niceness.
const LOW: &str = if cfg!(windows) { "16384" } else { "19" };

#[test]
fn nothing_goes_on_when_it_ends() {
    let folder: PathBuf = project_in("build-ends", &format!("slow = {{ path = \"slow\" }}\n{DEPENDENCIES}"), &[("build.rs", SCRIPT), ("src/main.rs", PROGRAM)]);
    let [beats, priority]: [PathBuf; 2] = ["target/beats.txt", "target/beats.txt.priority"].map(|file| folder.join(file));
    std::fs::create_dir_all(folder.join("target")).unwrap();
    crate_in(&folder, "slow", &[("build.rs", &format!("const FILE: &str = {beats:?};\nconst BEATS: u32 = {BEATS};\n{SLOW_SCRIPT}")), ("src/lib.rs", "")]);
    for name in ["a word", "the end of its input", "killed"] {
        _ = std::fs::remove_file(&beats);
        _ = std::fs::remove_file(&priority);
        let mut build: Child = rinko("build", &folder).stdout(Stdio::null()).spawn().unwrap();
        // On a busy computer it can take many minutes to get that far. The script
        // can start a moment before cargo lets others go first.
        while !std::fs::read_to_string(&priority).is_ok_and(|now| now == LOW) {
            assert!(build.try_wait().unwrap().is_none(), "{name}: the build script never let others go first, if it ran at all");
            std::thread::sleep(Duration::from_millis(50));
        }
        match name {
            "a word" => writeln!(build.stdin.as_mut().unwrap(), "\"quit\"").unwrap(),
            "killed" => build.kill().unwrap(),
            _ => drop(build.stdin.take()),
        }
        build.wait().unwrap();
        assert!(last_beat(&beats) < BEATS - 1, "{name}: the build script ran to its end");
    }
}
