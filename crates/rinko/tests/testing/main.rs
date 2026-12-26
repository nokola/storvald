//! `rinko test` on a small project: what each test comes to, and which of them
//! run again after an edit.

#[path = "../project/mod.rs"]
mod project;

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use project::{build_folder, folder_of, linked_folder, manifest, options_of, package, target_of, write, write_all};
use rinko::project::Options;
use rinko::testing::{self, Ask, News, Outcome, Settings, ShownTest, Summary};

/// The first start of all builds the player, and waits for those that build
/// theirs: one after the other.
const TIME_TO_START: Duration = Duration::from_secs(900);
const TIME_TO_RUN: Duration = Duration::from_secs(60);

/// A project in a folder of its own whose tests run.
struct Tested {
    folder: PathBuf,
    asks: Sender<Ask>,
    news: Receiver<News>,
    session: Option<JoinHandle<Result<bool, String>>>,
    tests: Vec<ShownTest>,
}

/// What a round came to: how each test ended that ran, by its name.
type Round = (BTreeMap<String, Outcome>, Summary);

impl Tested {
    /// `files`: each with its text. The first is its `Cargo.toml`.
    fn start(name: &str, files: &[(&str, &str)], time_limit: Duration) -> Tested {
        Tested::start_with(name, files, Options::default(), time_limit)
    }

    fn start_with(name: &str, files: &[(&str, &str)], options: Options, time_limit: Duration) -> Tested {
        let folder: PathBuf = folder_of(name);
        _ = std::fs::remove_dir_all(folder.join("tests"));
        write_all(&folder, files);
        let (asks, waiting) = mpsc::channel();
        let (to, news) = mpsc::channel();
        let settings = Settings { options: Options { folder: folder.clone(), builds_in: Some(build_folder()), ..options }, skipper: Some(env!("CARGO_BIN_EXE_rinko").into()), time_limit, at_once: Some(4), ..Settings::default() };
        let session = std::thread::spawn(move || {
            let to = std::sync::Mutex::new(to);
            testing::run(settings, Some(waiting), move |one| _ = to.lock().unwrap().send(one))
        });
        Tested { folder, asks, news, session: Some(session), tests: Vec::new() }
    }

    /// Waits for the end of the round that runs or is about to.
    fn round(&mut self, limit: Duration) -> Round {
        let started: Instant = Instant::now();
        let mut ended: BTreeMap<String, Outcome> = BTreeMap::new();
        let mut seen: Vec<News> = Vec::new();
        while let Some(left) = limit.checked_sub(started.elapsed()) {
            match self.news.recv_timeout(left) {
                Ok(News::Tests(tests)) => self.tests = tests,
                Ok(News::Tested { test, outcome, .. }) => _ = ended.insert(self.tests[test].name.clone(), outcome),
                Ok(News::Ran(summary)) => return (ended, summary),
                Ok(one) => seen.push(one),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => panic!("the session is over: {:?}", self.session.take().map(|session| session.join())),
            }
        }
        panic!("the round never ended. Before that: {seen:#?}");
    }

    fn until(&self, is_it: impl Fn(&News) -> bool) {
        let started: Instant = Instant::now();
        let mut seen: Vec<News> = Vec::new();
        while let Some(left) = TIME_TO_START.checked_sub(started.elapsed()) {
            match self.news.recv_timeout(left) {
                Ok(news) if is_it(&news) => return,
                Ok(news) => seen.push(news),
                Err(_) => break,
            }
        }
        panic!("it never came. Before that: {seen:#?}");
    }

    /// Writes the file as an editor that has not saved, and waits for the
    /// round. Returns the names of the tests that ran.
    fn edit(&mut self, file: &str, text: &str) -> (Vec<String>, Summary) {
        self.asks.send(Ask::SetText { file: self.folder.join(file), text: text.to_string() }).unwrap();
        let (ended, summary) = self.round(TIME_TO_RUN);
        (ended.into_keys().collect(), summary)
    }
}

impl Drop for Tested {
    fn drop(&mut self) {
        _ = self.asks.send(Ask::Quit);
        if let Some(session) = self.session.take() {
            _ = session.join();
        }
    }
}

/// What a test that failed says: why, the panic's words, and all it printed.
fn words_of(outcome: &Outcome) -> String {
    match outcome {
        Outcome::Passed => "passed".to_string(),
        Outcome::Failed(failure) => format!("{}|{}|{}", failure.why.as_deref().unwrap_or_default(), failure.panic.as_ref().map_or("", |panic| &panic.message), failure.printed),
    }
}

const SHAPES: &str = r#"
use std::cell::Cell;
use std::sync::atomic::{AtomicU32, Ordering};

pub const SIDES: u32 = 4;

/// Nobody can work out ahead that it stays 0.
pub static NOTHING: AtomicU32 = AtomicU32::new(0);

pub fn area(width: u32, height: u32) -> u32 {
    width * height
}

pub fn half(number: u32) -> u32 {
    number / 2
}

pub fn around(length: u32) -> u32 {
    length * SIDES
}

thread_local! {
    static SEEN: Cell<u32> = const { Cell::new(0) };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_area() {
        println!("not shown for a test that passes");
        assert_eq!(area(2, 3), 6);
    }

    #[test]
    fn a_half() {
        assert_eq!(half(8), 4);
    }

    #[test]
    fn a_length_around() -> Result<(), String> {
        if around(2) == 8 { Ok(()) } else { Err("not around".into()) }
    }

    #[test]
    fn fails_with_words() {
        println!("printed before");
        assert_eq!(area(1, 1), 2, "one by one");
    }

    #[test]
    fn returns_an_error() -> Result<(), String> {
        Err(format!("no {}", 5))
    }

    #[test]
    #[should_panic(expected = "divide by zero")]
    fn panics_as_it_should() {
        let zero = half(1);
        println!("{}", 3 / zero);
    }

    #[test]
    #[should_panic]
    fn does_not_panic() {}

    #[test]
    #[ignore = "slow"]
    fn is_slow() {
        panic!("never runs");
    }

    #[test]
    fn a_thread_local_is_new() {
        SEEN.with(|seen| seen.set(seen.get() + 1));
        assert_eq!(SEEN.with(Cell::get), 1);
        assert_eq!(std::thread::current().name(), Some("tests::a_thread_local_is_new"));
    }

    #[test]
    fn a_thread_local_is_new_again() {
        SEEN.with(|seen| seen.set(seen.get() + 1));
        assert_eq!(SEEN.with(Cell::get), 1);
    }
}
"#;

const MAIN: &str = "fn main() {\n    println!(\"area {}\", shapes::area(4, 5));\n    std::process::exit(3);\n}\n";

const OUTSIDE: &str = r#"
use std::process::Command;

#[test]
fn starts_the_program() {
    let ended = Command::new(env!("CARGO_BIN_EXE_shapes")).output().unwrap();
    assert_eq!(String::from_utf8_lossy(&ended.stdout), "area 20\n");
    assert_eq!(ended.status.code(), Some(3));
}

#[test]
fn knows_its_folders() {
    let here = std::env::current_dir().unwrap();
    assert_eq!(here, std::path::Path::new(env!("CARGO_MANIFEST_DIR")));
    assert!(here.join("src/lib.rs").exists());
    assert!(std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).is_dir());
}

#[test]
fn uses_the_library() {
    assert_eq!(shapes::half(9), 4);
}

/// As a test does that has to be alone in its program.
#[test]
fn starts_its_own_program() {
    let program = std::env::current_exe().unwrap();
    // Cargo calls it so: `target/debug/deps/outside-9c1f2e7a03b64d58.exe`.
    assert!(program.file_name().unwrap().to_str().unwrap().starts_with("outside-") && program.parent().unwrap().ends_with("deps"), "{program:?}");
    let ended = Command::new(program).args(["--exact", "is_alone", "--ignored"]).output().unwrap();
    let printed = String::from_utf8_lossy(&ended.stdout);
    assert!(ended.status.success() && printed.contains("test is_alone ... ok"), "{printed}");
}

#[test]
#[ignore = "the test above starts it"]
fn is_alone() {
    assert_eq!(shapes::around(1), 4);
}
"#;

#[test]
fn tests_end_as_with_cargo_and_run_again_when_something_they_reach_changes() {
    let mut project = Tested::start("shapes", &[("Cargo.toml", &manifest("shapes", "")), ("src/lib.rs", SHAPES), ("src/main.rs", MAIN), ("tests/outside.rs", OUTSIDE)], TIME_TO_RUN);
    let (ended, summary) = project.round(TIME_TO_START);

    let failed: Vec<&str> = ended.iter().filter(|(_, outcome)| **outcome != Outcome::Passed).map(|(name, _)| name.as_str()).collect();
    assert_eq!(failed, ["tests::does_not_panic", "tests::fails_with_words", "tests::returns_an_error"], "{ended:#?}");
    assert_eq!((summary.passed, summary.failed, summary.ignored), (10, 3, 2));
    assert_eq!(words_of(&ended["tests::does_not_panic"]), "test did not panic as expected||");
    let words: String = words_of(&ended["tests::fails_with_words"]);
    let line: usize = SHAPES.lines().position(|line| line.contains("one by one")).unwrap() + 1;
    for part in ["|assertion `left == right` failed: one by one\n  left: 1\n right: 2|", "printed before", &format!("lib.rs:{line}:9")] {
        assert!(words.contains(part), "{part}: {words}");
    }
    assert!(words_of(&ended["tests::returns_an_error"]).contains("Error: \"no 5\""), "{ended:#?}");

    // One function: the tests that call it, and those that start a program
    // with it. A test that starts its own program may start any test of it.
    // Not `+ 0`: that comes to the same machine code, and so runs none.
    let halved: String = SHAPES.replace("number / 2", "(number + NOTHING.load(Ordering::Relaxed)) / 2");
    let (ran, summary) = project.edit("src/lib.rs", &halved);
    assert_eq!(ran, ["starts_its_own_program", "tests::a_half", "tests::panics_as_it_should", "uses_the_library"]);
    assert_eq!((summary.passed, summary.still_failing), (4, 3));
    let (ran, _) = project.edit("src/lib.rs", &halved.replace("width * height", "width * height + NOTHING.load(Ordering::Relaxed)"));
    assert_eq!(ran, ["starts_its_own_program", "starts_the_program", "tests::an_area", "tests::fails_with_words"]);

    // Lines that only moved, and a comment.
    let moved: String = halved.replace("width * height", "width * height + NOTHING.load(Ordering::Relaxed)").replace("pub const SIDES", "// Of a square.\n\npub const SIDES");
    assert_eq!(project.edit("src/lib.rs", &moved).0, [""; 0]);

    // A constant, a mistake, and its fix.
    let six_sides: String = moved.replace("SIDES: u32 = 4", "SIDES: u32 = 6");
    let (ran, summary) = project.edit("src/lib.rs", &six_sides);
    assert_eq!((ran.join(" "), summary.failed), ("starts_its_own_program tests::a_length_around".to_string(), 2));
    let (ran, summary) = project.edit("src/lib.rs", &six_sides.replace("length * SIDES", "length * sides"));
    assert_eq!((ran.as_slice(), summary.broken), (&[][..], 2));
    let (ran, summary) = project.edit("src/lib.rs", &moved);
    assert_eq!((ran.join(" "), summary.passed, summary.broken), ("starts_its_own_program tests::a_length_around".to_string(), 2, 0));

    // A new test, and a new program.
    let (ran, _) = project.edit("src/lib.rs", &moved.replace("    #[test]\n    fn a_half()", "    #[test]\n    fn is_new() {}\n\n    #[test]\n    fn a_half()"));
    assert_eq!(ran, ["tests::is_new"]);
    let more: PathBuf = project.folder.join("tests/more.rs");
    std::fs::write(&more, "#[test]\nfn is_more() {\n    assert_eq!(shapes::area(1, 7), 7);\n}\n").unwrap();
    let (ended, _) = project.round(TIME_TO_START);
    assert_eq!(ended["is_more"], Outcome::Passed);

    // One that is ignored runs when it is asked for, and not again.
    let slow: usize = project.tests.iter().position(|test| test.name == "tests::is_slow").unwrap();
    project.asks.send(Ask::Run { tests: vec![slow] }).unwrap();
    let (ended, summary) = project.round(TIME_TO_RUN);
    assert!(words_of(&ended["tests::is_slow"]).contains("|never runs|"), "{ended:#?}");
    assert_eq!((ended.len(), summary.failed, summary.ignored), (1, 1, 1));
    let (ran, summary) = project.edit("src/lib.rs", &SHAPES.replace("never runs", "never ever runs"));
    assert_eq!((ran.contains(&"tests::is_slow".to_string()), summary.ignored), (false, 2));
}

const ROUGH: &str = r#"
#[test]
fn crashes() {
    println!("about to crash");
    unsafe { std::ptr::null_mut::<u32>().write_volatile(1) };
}

#[test]
fn ends_the_program() {
    std::process::exit(4);
}

#[test]
fn never_ends() {
    println!("runs");
    loop {
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

#[test]
fn uses_all_of_the_stack() {
    fn deeper(from: u64) -> u64 {
        let here = [from; 64];
        std::hint::black_box(&here);
        deeper(from + 1) + here[3]
    }
    println!("{}", deeper(0));
}

#[test]
fn passes_after_them() {}

#[test]
fn passes_too() {}
"#;

#[test]
fn a_test_that_ends_its_player_takes_no_other_with_it() {
    let mut project = Tested::start("rough", &[("Cargo.toml", &manifest("rough", "")), ("src/lib.rs", ROUGH)], Duration::from_secs(5));
    let (ended, summary) = project.round(TIME_TO_START);
    assert_eq!((summary.passed, summary.failed), (2, 4), "{ended:#?}");
    // Only Windows ends a program that crashes with a number.
    assert!(words_of(&ended["crashes"]).starts_with(if cfg!(windows) { "it crashed (0x" } else { "it crashed|" }), "{ended:#?}");
    assert!(words_of(&ended["crashes"]).contains("about to crash"), "{ended:#?}");
    assert_eq!(words_of(&ended["ends_the_program"]), "it ended its program (exit code 4)||");
    assert_eq!(words_of(&ended["never_ends"]), "it ran longer than 15 s||runs\n");
    assert!(words_of(&ended["uses_all_of_the_stack"]).contains("it crashed"), "{ended:#?}");
}

/// Both run at the same time, or none ends.
const SPEAKERS: &str = r#"
use std::sync::Barrier;

static BOTH: Barrier = Barrier::new(2);

fn says(words: &'static str) {
    BOTH.wait();
    for at in 0..50 {
        println!("{words} {at}");
    }
    std::thread::spawn(move || eprintln!("{words} on another thread")).join().unwrap();
    BOTH.wait();
    panic!("{words} at the end");
}

#[test]
fn one() {
    says("one");
}

#[test]
fn two() {
    says("two");
}
"#;

/// Each passes alone: it waits in vain.
const TOGETHER_TOO_MUCH: &str = r#"
use std::sync::atomic::{AtomicU32, Ordering};

static COUNT: AtomicU32 = AtomicU32::new(0);

fn meets() {
    if COUNT.fetch_add(1, Ordering::Relaxed) == 1 {
        std::process::exit(5);
    }
    std::thread::sleep(std::time::Duration::from_secs(1));
}

#[test]
fn one() {
    meets();
}

#[test]
fn two() {
    meets();
}
"#;

/// Red when a new Rust has another way to tell apart what tests print, or none:
/// then `src/project/all_tests.rs` has to follow it.
#[test]
fn tests_share_a_program_as_with_cargo() {
    let mut project = Tested::start("beside", &[("Cargo.toml", &manifest("beside", "")), ("src/lib.rs", SPEAKERS)], TIME_TO_RUN);
    let (ended, _) = project.round(TIME_TO_START);
    for (name, other) in [("one", "two"), ("two", "one")] {
        let words: String = words_of(&ended[name]);
        assert_eq!(words.matches(name).count(), 50 + 1 + 3, "{words}");
        assert!(!words.contains(other) && words.contains(&format!("{name} on another thread\n")), "{words}");
    }

    project.asks.send(Ask::SetText { file: project.folder.join("src/lib.rs"), text: TOGETHER_TOO_MUCH.to_string() }).unwrap();
    let (ended, _) = project.round(TIME_TO_RUN);
    let words: &str = "the program ended (exit code 5) as these tests ran at once: one, two. Alone, this test passes||";
    assert_eq!((words_of(&ended["one"]).as_str(), words_of(&ended["two"]).as_str()), (words, words));
}

const COUNTER: &str = r#"
use std::sync::atomic::{AtomicU32, Ordering};

static SEEN: AtomicU32 = AtomicU32::new(FIRST);
const FIRST: u32 = 0;

pub fn step() -> u32 {
    1
}

#[test]
fn counts_from_the_start() {
    assert_eq!(SEEN.fetch_add(step(), Ordering::Relaxed), 0);
}
"#;

/// The players of a later round had their code before the edit, and no test ran
/// in them: each static is as the newest source has it, and as nobody touched
/// it.
#[test]
fn statics_are_new_in_each_round() {
    let mut project = Tested::start("counter", &[("Cargo.toml", &manifest("counter", "")), ("src/lib.rs", COUNTER)], TIME_TO_RUN);
    assert_eq!(project.round(TIME_TO_START).1.passed, 1);
    let mut source: String = COUNTER.to_string();
    let edits = [
        ("    1\n", "    2\n"),
        ("FIRST: u32 = 0;", "FIRST: u32 = 7;"),
        ("Relaxed), 0)", "Relaxed), 7)"),
        ("AtomicU32", "AtomicU64"),
        ("u32", "u64"),
        ("#[test]", "#[test]\nfn is_new() {\n    assert_eq!(format!(\"{SEEN:?}\").len(), 1);\n}\n\n#[test]"),
    ];
    // Whether the source is right after each.
    for ((old, new), passes) in edits.into_iter().zip([true, false, true, false, true, true]) {
        source = source.replace(old, new);
        let (_, summary) = project.edit("src/lib.rs", &source);
        assert_eq!(summary.has_passed(), passes, "{old} -> {new}: {summary:?}");
    }
}

/// Red when such a file starts a round: one that runs is cut short then, and one
/// that has ended is told of twice.
#[test]
fn a_file_that_is_no_source_runs_nothing() {
    let library: &str = "#[test]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n";
    let mut project = Tested::start("quiet", &[("Cargo.toml", &manifest("quiet", "")), ("src/lib.rs", library)], TIME_TO_RUN);
    let (ended, _) = project.round(TIME_TO_START);
    assert_eq!(ended.len(), 1);
    let built: PathBuf = target_of(&project.folder);
    for file in [project.folder.join("score.txt"), built.join("built.txt"), built.join("built.rs")] {
        std::fs::write(file, "5").unwrap();
    }
    std::thread::sleep(Duration::from_secs(1));
    let (ran, _) = project.edit("src/lib.rs", &library.replace("    assert_eq!", "    println!(\"one more\");\n    assert_eq!"));
    assert_eq!(ran, ["adds"]);
}

/// Red when a save is lost in a project that a person opens by a link to its
/// folder.
#[test]
fn a_project_behind_a_link_runs_what_a_save_reaches() {
    const LIBRARY: &str = "mod sum;\n\n#[test]\nfn adds() {\n    assert_eq!(sum::of(1, 1), 2);\n}\n\n#[test]\nfn has_an_a() {\n    assert!(include_bytes!(\"bytes.bin\").contains(&b'a'));\n}\n";
    const SUM: &str = "pub fn of(a: u32, b: u32) -> u32 {\n    a + b\n}\n";
    linked_folder("linked");
    let mut project = Tested::start("linked", &[("Cargo.toml", &manifest("linked", "")), ("src/lib.rs", LIBRARY), ("src/sum.rs", SUM), ("src/bytes.bin", "a")], TIME_TO_RUN);
    assert_eq!(project.round(TIME_TO_START).0.len(), 2);
    let mut ran_after = |file: &str, text: &str| -> Vec<String> {
        write(&project.folder.join(file), text);
        loop {
            let (ended, _) = project.round(TIME_TO_RUN);
            // On a computer with much else to do a file can be read while it is
            // empty, before its text is there. That round runs nothing.
            if !ended.is_empty() {
                return ended.into_keys().collect();
            }
        }
    };
    assert_eq!(ran_after("src/sum.rs", &SUM.replace("a + b", "a + b + 1")), ["adds"]);
    assert_eq!(ran_after("src/sum.rs", SUM), ["adds"]);
    assert_eq!(ran_after("src/bytes.bin", "ab"), ["has_an_a"]);
    write(&folder_of("linked").join("src/more.rs"), "#[test]\nfn is_new() {}\n");
    // The other two run as well when the file was read empty: all of it is new then.
    let ran: Vec<String> = ran_after("src/lib.rs", &format!("mod more;\n{LIBRARY}"));
    assert!(ran.contains(&"more::is_new".to_string()), "{ran:?}");
}

/// What a build script refuses, such as a page of TurboDot's, and a
/// `Cargo.toml` that cargo can't read: both are told of, and over with the save
/// that fixes them.
#[test]
fn a_file_that_cargo_can_not_use_ends_no_session() {
    const BUILD: &str = r#"fn main() {
    println!("cargo::rerun-if-changed=words.txt");
    if std::fs::read_to_string("words.txt").unwrap().contains("bad") {
        eprintln!("words.txt: bad words");
        std::process::exit(1);
    }
}
"#;
    let library: &str = "#[test]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n";
    let good: String = manifest("fixed", "");
    let mut project = Tested::start("fixed", &[("Cargo.toml", &good), ("src/lib.rs", library), ("build.rs", BUILD), ("words.txt", "good")], TIME_TO_RUN);
    project.round(TIME_TO_START);
    let write = |file: &str, text: &str| std::fs::write(project.folder.join(file), text).unwrap();
    let is_bad = |news: &News| matches!(news, News::Mistakes { mistakes, .. } if mistakes.iter().any(|one| one.text.contains("bad words")));
    write("words.txt", "bad");
    project.until(is_bad);
    // Still so after an edit of something else, whose test runs all the same.
    write("src/lib.rs", &library.replace("    assert_eq!", "    println!(\"one more\");\n    assert_eq!"));
    project.until(is_bad);
    project.until(|news| matches!(news, News::Ran(summary) if summary.passed == 1));
    write("words.txt", "good");
    project.until(|news| matches!(news, News::Mistakes { mistakes, .. } if mistakes.is_empty()));
    project.until(|news| matches!(news, News::Ran(summary) if (summary.passed, summary.left_alone) == (0, 1)));

    write("Cargo.toml", &good.replace("version = ", "version ? "));
    project.until(|news| matches!(news, News::Failed(why) if why.contains("version ?")));
    write("Cargo.toml", &good);
    project.until(|news| matches!(news, News::Ran(summary) if summary.passed == 1));
}

/// Red when every save in such a crate has cargo compile it, and all tests run
/// again.
#[test]
fn a_compiled_crate_goes_live_with_the_first_save_while_its_users_tests_wait() {
    const LIBRARY: &str = "#[test]\nfn long() {\n    assert_eq!(units::meters(2), 2);\n}\n\n#[test]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n";
    let units = |factor: u32| format!("pub fn meters(number: u32) -> u32 {{\n    number * {factor}\n}}\n");
    let cargo: String = manifest("test-compiled", "units = { path = \"units\" }\n\n[package.metadata.rinko]\ncompiled = [\"units\"]\n");
    let mut project = Tested::start("test-compiled", &[("Cargo.toml", &cargo), ("src/lib.rs", LIBRARY), ("units/Cargo.toml", &package("units")), ("units/src/lib.rs", &units(1))], TIME_TO_RUN);
    assert_eq!(project.round(TIME_TO_START).1.passed, 2);
    write(&project.folder.join("units/src/lib.rs"), &units(3));
    let (ended, summary) = project.round(TIME_TO_START);
    assert_eq!((ended.len(), summary.passed), (2, 1));
    write(&project.folder.join("units/src/lib.rs"), &units(1));
    let (ended, summary) = project.round(TIME_TO_RUN);
    assert_eq!((ended.into_keys().collect::<Vec<_>>(), summary.passed), (vec!["long".to_string()], 1));
}

/// Windows takes the `a:` of `a::b` for a drive, and rust-analyzer panics at such
/// a path. Red when that ends the tests, or a comment is enough for it.
#[test]
fn a_name_that_no_file_can_have_ends_no_session() {
    let good: &str = "//! `#[path = \"a::b::c\"]`\n\n#[test]\nfn adds() {\n    assert_eq!(1 + 1, 2);\n}\n";
    let mut project = Tested::start("no_name", &[("Cargo.toml", &manifest("no_name", "")), ("src/lib.rs", good)], TIME_TO_RUN);
    assert_eq!(project.round(TIME_TO_START).1.passed, 1);
    let write = |text: &str| std::fs::write(project.folder.join("src/lib.rs"), text).unwrap();
    write(&format!("{good}\n#[path = \"a::b::c\"]\nmod lost;\n"));
    project.until(|news| match news {
        News::Failed(why) => why.ends_with("because of a fault in Rinko"),
        News::Mistakes { mistakes, .. } => mistakes.iter().any(|one| one.text.contains("a::b::c")),
        _ => false,
    });
    write(good);
    project.until(|news| matches!(news, News::Ran(summary) if summary.passed + summary.left_alone == 1));
}

/// Red when a save is missed that comes after the project was read and before its
/// files are watched. A macro of the project does the save: it runs in between.
#[test]
fn a_save_while_the_project_opens_counts() {
    const SAVER: &str = "use proc_macro::TokenStream;\n\n#[proc_macro]\npub fn save(file: TokenStream) -> TokenStream {\n    let file = file.to_string();\n    let text = std::fs::read_to_string(file.trim_matches('\"')).unwrap();\n    std::fs::write(file.trim_matches('\"'), text.replace(\"= 3;\", \"= 4;\")).unwrap();\n    TokenStream::new()\n}\n";
    let file: String = folder_of("saved_early").join("src/lib.rs").display().to_string().replace('\\', "/");
    let library: String = format!("saver::save!(\"{file}\");\n\npub const SIDES: u32 = 3;\n\n#[test]\nfn has_four_sides() {{\n    assert_eq!(SIDES, 4);\n}}\n");
    let files: [(&str, &str); 4] = [
        ("Cargo.toml", &manifest("saved_early", "saver = { path = \"saver\" }\n")),
        ("saver/Cargo.toml", "[package]\nname = \"saver\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[lib]\nproc-macro = true\n"),
        ("saver/src/lib.rs", SAVER),
        ("src/lib.rs", &library),
    ];
    let mut project = Tested::start("saved_early", &files, TIME_TO_RUN);
    let mut summary: Summary = project.round(TIME_TO_START).1;
    // A round may have begun with the text from before.
    while summary.passed == 0 {
        summary = project.round(TIME_TO_RUN).1;
    }
    assert!(std::fs::read_to_string(file).unwrap().contains("SIDES: u32 = 4"));
}

/// Red when what a dev-dependency implements counts where nobody names it, or not any
/// more: then a `u64` can be compared with two types. And when naming it changes nothing.
#[test]
fn a_dev_dependency_counts_once_a_file_names_it() {
    let manifest: String = manifest("unnamed", "") + "[dev-dependencies]\nmeasure = { path = \"measure\" }\n";
    let library: &str = "pub fn count() -> u64 {\n    3\n}\n\n#[cfg(test)]\nmod tests;\n";
    let measure: &str = "#[derive(Debug)]\npub struct Meters(pub u64);\n\nimpl PartialEq<Meters> for u64 {\n    fn eq(&self, other: &Meters) -> bool {\n        *self == other.0\n    }\n}\n";
    let files: [(&str, &str); 5] = [
        ("Cargo.toml", &manifest),
        ("measure/Cargo.toml", &package("measure")),
        ("measure/src/lib.rs", measure),
        ("src/lib.rs", library),
        ("src/tests.rs", "#[test]\nfn counts() {\n    assert_eq!(crate::count(), 3_u16.into());\n}\n"),
    ];
    let mut project = Tested::start("unnamed", &files, TIME_TO_RUN);
    let passed = BTreeMap::from([("tests::counts".to_string(), Outcome::Passed)]);
    assert_eq!(project.round(TIME_TO_START).0, passed);
    write(&project.folder.join("src/tests.rs"), "use measure::Meters;\n\n#[test]\nfn counts() {\n    assert_eq!(crate::count(), Meters(3));\n}\n");
    assert_eq!(project.round(TIME_TO_START).0, passed);
    drop(project);

    // Nobody names it any more, and nobody was there to see it.
    let mut project = Tested::start("unnamed", &files, TIME_TO_RUN);
    assert_eq!(project.round(TIME_TO_START).0, passed);
}

/// Red when what macros are made with counts in a crate that uses some: then a `char`
/// can be compared with two types. And when a crate is missing that only a macro's
/// code names.
#[test]
fn what_a_macro_names_counts_and_what_it_is_made_with_does_not() {
    let manifest: String = manifest("uses_macros", "macros = { path = \"macros\" }\n") + "[dev-dependencies]\nletters = { path = \"letters\" }\n";
    let files: [(&str, &str); 6] = [
        ("Cargo.toml", &manifest),
        ("letters/Cargo.toml", &package("letters")),
        ("letters/src/lib.rs", "pub const FIRST: char = 'a';\n"),
        ("macros/Cargo.toml", "[package]\nname = \"macros\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[lib]\nproc-macro = true\n"),
        ("macros/src/lib.rs", "extern crate proc_macro;\n\nuse proc_macro::TokenStream;\n\n#[proc_macro]\npub fn first(_: TokenStream) -> TokenStream {\n    \"letters::FIRST\".parse().unwrap()\n}\n"),
        ("src/lib.rs", "#[test]\nfn reads_a_letter() {\n    assert_eq!(macros::first!(), \"a\".parse().unwrap());\n}\n"),
    ];
    let (ended, _) = Tested::start("uses_macros", &files, TIME_TO_RUN).round(TIME_TO_START);
    assert_eq!(ended, BTreeMap::from([("reads_a_letter".to_string(), Outcome::Passed)]));
}

/// Red when `-7`, which a macro gives as one literal, is read as 0.
#[test]
fn a_macro_can_give_a_negative_number() {
    const NUMBERS: &str = "use proc_macro::{Literal, TokenStream, TokenTree};\n\n#[proc_macro]\npub fn minus_seven(_: TokenStream) -> TokenStream {\n    TokenTree::from(Literal::i32_unsuffixed(-7)).into()\n}\n";
    let library: &str = "#[test]\nfn is_seven_below_zero() {\n    let number: i32 = numbers::minus_seven!();\n    assert_eq!(number + 7, 0);\n    assert!(matches!(number, numbers::minus_seven!()));\n}\n";
    let files: [(&str, &str); 4] = [
        ("Cargo.toml", &manifest("negative_number", "numbers = { path = \"numbers\" }\n")),
        ("numbers/Cargo.toml", "[package]\nname = \"numbers\"\nversion = \"0.1.0\"\nedition = \"2024\"\n[lib]\nproc-macro = true\n"),
        ("numbers/src/lib.rs", NUMBERS),
        ("src/lib.rs", library),
    ];
    let (ended, _) = Tested::start("negative_number", &files, TIME_TO_RUN).round(TIME_TO_START);
    assert_eq!(ended, BTreeMap::from([("is_seven_below_zero".to_string(), Outcome::Passed)]));
}

/// Red when nobody has a `#[derive(Named)]` whose function a macro wrote, as those of
/// the crate `synstructure` do.
#[test]
fn a_macro_writes_the_function_of_a_derive() {
    const WRITES: &str = "#[macro_export]\nmacro_rules! decl_derive {\n    ([$name:ident] => $write:path) => {\n        #[proc_macro_derive($name)]\n        #[allow(non_snake_case)]\n        pub fn $name(item: proc_macro::TokenStream) -> proc_macro::TokenStream {\n            $write(item)\n        }\n    };\n}\n";
    const NAMES: &str = "use proc_macro::TokenStream;\nuse synstructure::decl_derive;\n\ndecl_derive!([Named] => add_name);\n\nfn add_name(_: TokenStream) -> TokenStream {\n    \"impl Row { fn name(&self) -> &'static str { \\\"Row\\\" } }\".parse().unwrap()\n}\n";
    let names: String = package("names") + "[lib]\nproc-macro = true\n[dependencies]\nsynstructure = { path = \"../synstructure\" }\n";
    let files: [(&str, &str); 6] = [
        ("Cargo.toml", &manifest("written_derive", "names = { path = \"names\" }\n")),
        ("synstructure/Cargo.toml", &package("synstructure")),
        ("synstructure/src/lib.rs", WRITES),
        ("names/Cargo.toml", &names),
        ("names/src/lib.rs", NAMES),
        ("src/lib.rs", "#[derive(names::Named)]\npub struct Row;\n\n#[test]\nfn has_a_name() {\n    assert_eq!(Row.name(), \"Row\");\n}\n"),
    ];
    let (ended, _) = Tested::start("written_derive", &files, TIME_TO_RUN).round(TIME_TO_START);
    assert_eq!(ended, BTreeMap::from([("has_a_name".to_string(), Outcome::Passed)]));
}

/// Red when names in what a macro wrote are looked up in another crate than its own:
/// a library is one crate with its tests and one without.
#[test]
fn a_mistake_in_a_test_tells_of_no_other_in_what_a_macro_wrote() {
    let library: &str = "macro_rules! row {\n    ($name:ident $value:ident) => {\n        pub struct $name<$value>(pub $value);\n        impl<$value> $name<$value> {\n            pub fn value(self) -> $value {\n                self.0\n            }\n        }\n    };\n}\nrow!(Row Value);\n\n#[test]\nfn has_a_value() {\n    assert_eq!(Row(3).value(), 3);\n}\n";
    let wrong: &str = "fn copied<T: Copy>(one: T) -> T {\n    one\n}\n\n#[test]\nfn copies_text() {\n    copied(String::new());\n}\n";
    let project = Tested::start("two_of_a_library", &[("Cargo.toml", &manifest("two_of_a_library", "")), ("src/lib.rs", library), ("tests/copies.rs", wrong)], TIME_TO_RUN);
    project.until(|news| {
        let News::Mistakes { mistakes, .. } = news else { return false };
        let texts: Vec<&str> = mistakes.iter().map(|one| one.text.as_str()).collect();
        assert!(texts.is_empty() || texts == ["`String` doesn't implement `Copy`"], "{texts:?}");
        !texts.is_empty()
    });
}

/// Cargo turns on for `part` alone what `part` asks for, not what the rest of
/// the workspace wants of it.
#[test]
fn one_package_of_a_workspace_has_its_own_features() {
    let part: String = package("part") + "\n[features]\nloud = []\n";
    let app: String = package("app") + "\n[dependencies]\npart = { path = \"../part\", features = [\"loud\"] }\n";
    let library: &str = "pub fn is_loud() -> bool {\n    cfg!(feature = \"loud\")\n}\n\n#[test]\nfn is_quiet() {\n    assert!(!is_loud());\n}\n";
    let user: &str = "#[test]\nfn has_a_loud_part() {\n    assert!(part::is_loud());\n}\n";
    let files = [("Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"part\", \"app\"]\n"), ("part/Cargo.toml", part.as_str()), ("part/src/lib.rs", library), ("app/Cargo.toml", &app), ("app/src/lib.rs", user)];
    for (package, name) in [("part", "is_quiet"), ("app", "has_a_loud_part")] {
        let mut project = Tested::start_with("two_packages", &files, Options { packages: vec![package.to_string()], ..Options::default() }, TIME_TO_RUN);
        let (ended, _) = project.round(TIME_TO_START);
        assert_eq!(ended, BTreeMap::from([(name.to_string(), Outcome::Passed)]));
    }
}

/// Red when Rinko asks cargo for `itoa` and does not say which one. It asks where a
/// crate has a build script.
#[test]
fn a_crate_is_tested_with_an_older_version_of_itself() {
    let manifest: String = package("itoa").replace("0.1.0", "9.0.0") + "\n[dev-dependencies]\nolder = { package = \"itoa\", version = \"1\" }\n\n[workspace]\n";
    let library: &str = "pub fn format(number: u32) -> String {\n    number.to_string()\n}\n\n#[test]\nfn says_the_same() {\n    assert_eq!(format(70), older::Buffer::new().format(70));\n}\n";
    let mut project = Tested::start("own_older", &[("Cargo.toml", &manifest), ("build.rs", "fn main() {}\n"), ("src/lib.rs", library)], TIME_TO_RUN);
    let (ended, _) = project.round(TIME_TO_START);
    assert_eq!(ended, BTreeMap::from([("says_the_same".to_string(), Outcome::Passed)]));
}

/// Red when cargo refuses the player, which names that crate too, or builds it
/// without the feature.
#[test]
fn a_project_can_name_rinko_player() {
    let dependencies: String = format!("rinko-player = {{ path = {:?}, features = [\"source\"] }}\n\n[package.metadata.rinko]\ncompiled = [\"rinko-player\"]\n", concat!(env!("CARGO_MANIFEST_DIR"), "/../rinko-player"));
    let library: &str = "#[test]\nfn has_its_source() {\n    assert!(rinko_player::SOURCE.iter().any(|(path, _)| *path == \"src/lib.rs\"));\n}\n";
    let mut project = Tested::start("names_player", &[("Cargo.toml", &manifest("names_player", &dependencies)), ("src/lib.rs", library)], TIME_TO_RUN);
    let (ended, _) = project.round(TIME_TO_START);
    assert_eq!(ended, BTreeMap::from([("has_its_source".to_string(), Outcome::Passed)]));
}

/// Red when a save in a crate that the program uses runs none of that crate's own
/// tests, or `tool` is tested, which the program does not use.
#[test]
fn a_program_is_tested_with_the_crates_it_uses() {
    let app: String = package("app") + "\n[dependencies]\nrules = { path = \"../rules\" }\n";
    let files = [
        ("Cargo.toml", "[workspace]\nresolver = \"3\"\nmembers = [\"app\", \"rules\", \"tool\"]\n"),
        ("app/Cargo.toml", app.as_str()),
        ("app/src/lib.rs", "#[test]\nfn draws_a_square() {\n    assert_eq!(rules::sides(), 4);\n}\n"),
        ("rules/Cargo.toml", &package("rules")),
        ("rules/src/lib.rs", RULES),
        ("tool/Cargo.toml", &package("tool")),
        ("tool/src/lib.rs", "#[test]\nfn is_of_no_use() {}\n"),
    ];
    let mut project = Tested::start_with("used_packages", &files, Options { packages: vec!["app".to_string()], tests_all_live: true, ..Options::default() }, TIME_TO_RUN);
    let (ended, _) = project.round(TIME_TO_START);
    assert_eq!(ended, ["draws_a_square", "tests::counts", "tests::has_sides"].map(|name| (name.to_string(), Outcome::Passed)).into());

    let rules: PathBuf = project.folder.join("rules/src/lib.rs");
    write(&rules, &RULES.replace("4", "3"));
    let (ended, _) = project.round(TIME_TO_RUN);
    assert_eq!(ended.iter().map(|(name, outcome)| (name.as_str(), *outcome == Outcome::Passed)).collect::<Vec<_>>(), [("draws_a_square", false), ("tests::has_sides", true)]);

    // `app` uses the crate without its tests, where `Numbers` is nothing.
    write(&rules, &RULES.replace("(one)", "(noe)"));
    let told = std::iter::from_fn(|| project.news.recv_timeout(TIME_TO_RUN).ok()).find_map(|news| if let News::Mistakes { mistakes, .. } = news { Some(mistakes) } else { None });
    assert_eq!(told.unwrap().iter().map(|one| one.text.as_str()).collect::<Vec<_>>(), ["no such value in this scope: `noe`"]);
}

/// Red when only a new start of the tests takes `default-features`.
#[test]
fn default_features_change_while_the_tests_run() {
    let manifest: String = manifest("other_features", "\n[features]\ndefault = [\"loud\"]\nloud = []\n");
    let library: &str = "#[cfg(feature = \"loud\")]\n#[test]\nfn is_loud() {}\n\n#[cfg(not(feature = \"loud\"))]\n#[test]\nfn is_quiet() {}\n";
    let mut project = Tested::start("other_features", &[("Cargo.toml", &manifest), ("src/lib.rs", library)], TIME_TO_RUN);
    assert!(project.round(TIME_TO_START).0.keys().eq(["is_loud"]));
    let without: String = manifest.clone() + "\n[package.metadata.rinko]\ndefault-features = false\n";
    for (manifest, name) in [(&without, "is_quiet"), (&manifest, "is_loud")] {
        write(&project.folder.join("Cargo.toml"), manifest);
        assert!(project.round(TIME_TO_START).0.keys().eq([name]));
    }
}

const RULES: &str = r#"
pub fn sides() -> u32 {
    4
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Numbers(u32);

    impl Numbers {
        fn next(&self) -> u32 {
            self.0 + 1
        }
    }

    #[test]
    fn has_sides() {
        println!("{} sides", sides());
        assert!(sides() > 2);
    }

    #[test]
    fn counts() {
        let one: u32 = 1;
        assert_eq!(Numbers(one).next(), 2);
    }
}
"#;

const COUNTED: &str = r#"
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;

#[global_allocator]
static COUNTING: Counting = Counting;

thread_local! {
    static COUNT: Cell<usize> = const { Cell::new(0) };
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        _ = COUNT.try_with(|count| count.set(count.get() + 1));
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, place: *mut u8, layout: Layout) {
        unsafe { System.dealloc(place, layout) }
    }
}

pub fn allocations_of(work: impl FnOnce()) -> usize {
    let before: usize = COUNT.get();
    work();
    COUNT.get() - before
}

pub fn sum(numbers: &[u32]) -> u32 {
    numbers.iter().sum()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_sum_allocates_nothing() {
        assert_eq!(allocations_of(|| assert_eq!(sum(&[1, 2, 3]), 6)), 0);
    }

    #[test]
    fn a_box_is_counted() {
        assert_eq!(allocations_of(|| drop(std::hint::black_box(Box::new(5)))), 1);
    }

    // std's own code, compiled long ago.
    #[test]
    fn a_folder_is_counted() {
        assert!(allocations_of(|| assert!(std::env::current_dir().is_ok())) > 0);
    }
}
"#;

/// Needed because a test that counts allocations and sees none would pass.
#[test]
fn a_programs_own_allocator_is_used() {
    let main: &str = "fn main() {\n    println!(\"{}\", counted::allocations_of(|| drop(std::hint::black_box(vec![1, 2]))));\n}\n";
    let outside: &str = "#[test]\nfn the_program_counts_too() {\n    let ended = std::process::Command::new(env!(\"CARGO_BIN_EXE_counted\")).output().unwrap();\n    assert_eq!(String::from_utf8_lossy(&ended.stdout), \"1\\n\");\n}\n";
    let mut project = Tested::start("counted", &[("Cargo.toml", &manifest("counted", "")), ("src/lib.rs", COUNTED), ("src/main.rs", main), ("tests/outside.rs", outside)], TIME_TO_RUN);
    let (ended, summary) = project.round(TIME_TO_START);
    assert_eq!((summary.passed, summary.failed), (4, 0), "{ended:#?}");

    // All tests of the program reach what it takes its memory from.
    let (ran, _) = project.edit("src/lib.rs", &COUNTED.replace("count.get() + 1", "count.get() + 2"));
    assert_eq!(ran, ["tests::a_box_is_counted", "tests::a_folder_is_counted", "tests::a_sum_allocates_nothing", "the_program_counts_too"]);
}

/// A file lies where the folder of its programs belongs.
#[test]
fn tests_that_cannot_start_have_not_passed() {
    let name: &str = "no_place_for_programs";
    let folder: PathBuf = folder_of(name);
    write_all(&folder, &[("Cargo.toml", &manifest(name, "")), ("src/lib.rs", "#[test]\nfn is_fine() {}\n")]);
    write_all(&target_of(&folder).join("rinko/programs"), &[(name, "")]);
    let failed = std::sync::Mutex::new(Vec::new());
    let settings = Settings { options: options_of(&folder), skipper: Some(env!("CARGO_BIN_EXE_rinko").into()), runs_once: true, ..Settings::default() };
    let has_passed: Result<bool, String> = testing::run(settings, None, |one| {
        if let News::Failed(why) = one {
            failed.lock().unwrap().push(why);
        }
    });
    let failed: Vec<String> = failed.into_inner().unwrap();
    assert!(has_passed == Ok(false) && failed.iter().any(|why| why.contains("the program for the tests")), "{has_passed:?} {failed:?}");
}

/// `submit!` has a system add to a list before `main`, as `inventory` does. `all` goes
/// from the first to the last of what a linker puts side by side, as `linkme` does.
const LISTS: &str = r#"
use std::sync::Mutex;

pub static NAMES: Mutex<Vec<&str>> = Mutex::new(Vec::new());

macro_rules! submit {
    ($name:expr) => {
        const _: () = {
            extern "C" fn add() {
                NAMES.lock().unwrap().push($name);
            }
            #[used]
            #[cfg_attr(windows, unsafe(link_section = ".CRT$XCU"))]
            #[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,__mod_init_func"))]
            #[cfg_attr(all(unix, not(target_os = "macos")), unsafe(link_section = ".init_array"))]
            static ADD: extern "C" fn() = add;
        };
    };
}

submit!("one");

#[cfg(windows)]
mod ends {
    #[unsafe(link_section = ".numbers$a")]
    pub static START: [u32; 0] = [];
    #[unsafe(link_section = ".numbers$c")]
    pub static STOP: [u32; 0] = [];
}

#[cfg(unix)]
mod ends {
    unsafe extern "C" {
        #[cfg_attr(target_os = "macos", link_name = "\x01section$start$__DATA$numbers")]
        #[cfg_attr(not(target_os = "macos"), link_name = "__start_numbers")]
        pub safe static START: [u32; 0];
        #[cfg_attr(target_os = "macos", link_name = "\x01section$end$__DATA$numbers")]
        #[cfg_attr(not(target_os = "macos"), link_name = "__stop_numbers")]
        pub safe static STOP: [u32; 0];
    }
}

#[used]
#[cfg_attr(windows, unsafe(link_section = ".numbers$b"))]
#[cfg_attr(target_os = "macos", unsafe(link_section = "__DATA,numbers"))]
#[cfg_attr(all(unix, not(target_os = "macos")), unsafe(link_section = "numbers"))]
static NUMBER: u32 = 7;

pub fn all() -> usize {
    (&raw const ends::STOP as usize - &raw const ends::START as usize) / size_of::<u32>()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_each_once() {
        assert_eq!(NAMES.lock().unwrap().len(), 3);
    }

    #[test]
    fn has_all() {
        submit!("in a test");
        let mut names = NAMES.lock().unwrap().clone();
        names.sort();
        assert_eq!(names, ["in a method", "in a test", "one"]);
    }

    struct Nobody;

    impl Nobody {
        #[allow(dead_code)]
        fn calls_it() {
            submit!("in a method");
        }
    }

    #[test]
    fn has_a_number() {
        assert_eq!(all(), 1);
    }
}
"#;

/// Red when a program finds its list empty and nobody says why.
#[test]
fn a_list_that_is_made_before_main_is_there_or_missing_with_a_word() {
    let mut project = Tested::start("lists", &[("Cargo.toml", &manifest("lists", "")), ("src/lib.rs", LISTS)], TIME_TO_RUN);
    let section: &str = if cfg!(windows) { ".numbers" } else if cfg!(target_os = "macos") { "__DATA,numbers" } else { "numbers" };
    let through: String = format!("code that goes through the linker section `{section}`");
    project.until(|news| {
        let News::Mistakes { mistakes, .. } = news else { return false };
        let texts: Vec<&str> = mistakes.iter().map(|one| one.text.as_str()).collect();
        assert_eq!(texts, [through.as_str()]);
        true
    });
    let (ended, _) = project.round(TIME_TO_START);
    let words: Vec<String> = ended.values().map(words_of).collect();
    assert!(words[0].contains(&through) && words[1..] == ["passed", "passed"], "{words:#?}");

    // Every test of the program has what ran before it.
    let (ran, summary) = project.edit("src/lib.rs", &LISTS.replace("submit!(\"one\")", "submit!(\"first\")"));
    assert_eq!((ran.as_slice(), summary.failed), (["tests::has_a_number", "tests::has_all", "tests::has_each_once"].map(String::from).as_slice(), 2));
}
