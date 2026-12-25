//! `rinko ask` in the folder of a program that runs live.

#[path = "../project/mod.rs"]
mod project;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use project::live::{Live, TIME_TO_START};
use project::window::with_window;
use project::{folder_of, manifest, package, write, write_all};
use rinko::ask::Answer;
use rinko::session::{Ask, News};
use rinko_player::Asked;
use rinko_talk::run;

const COUNTS: &str = "fn step(at: u32) -> u32 {
    at + 1
}

fn main() {
    let mut at = 0;
    loop {
        at = step(at);
        println!(\"at = {at}\");
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
";

const GAME: &str = "struct Game {
    at: u32,
}

fn main() {
    let mut game = Game { at: 0 };
    loop {
        step(&mut game);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn step(game: &mut Game) {
    game.at += 1;
    println!(\"game at {}\", game.at);
}
";

/// As a person saves the file.
fn save(live: &Live, old: &str, new: &str) {
    assert_eq!(COUNTS.matches(old).count(), 1);
    std::fs::write(live.folder.join("src/main.rs"), COUNTS.replace(old, new)).unwrap();
}

fn ask(live: &Live, words: &[&str]) -> Answer {
    ask_in(&live.folder, words).expect("the session answers")
}

/// As soon as it can be asked: a moment after it starts.
fn ask_early(live: &Live, words: &[&str]) -> Answer {
    let started: Instant = Instant::now();
    loop {
        match ask_in(&live.folder, words) {
            Ok(answer) => return answer,
            Err(why) => assert!(started.elapsed() < Duration::from_secs(20), "{why}"),
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn ask_in(folder: &Path, words: &[&str]) -> Result<Answer, String> {
    rinko::ask::ask(folder, &words.iter().map(|word| word.to_string()).collect::<Vec<String>>())
}

/// An ask is answered as long as the session is there, and not by those of the
/// other tests, which run beside it.
#[test]
fn an_ask_finds_the_session_and_hears_of_a_save() {
    // Of two starts, because the first one begins with whatever ran here last,
    // and starts again with the code of now.
    let start = || {
        let live = Live::begin("asked-of", COUNTS, "");
        live.until_ready();
        live
    };
    drop(start());
    let live = start();
    assert_eq!(ask(&live, &["status"]), Answer { text: "The program runs. No change since the start.\nNo mistakes.".into(), is_done: true });

    // Asked in the same moment as the save, the answer is about the new code.
    save(&live, "at + 1", "at + STEP");
    let told: String = ask(&live, &["status"]).text;
    assert!(told.contains("src/main.rs:2:") && told.contains("STEP"), "{told}");
    let from_src: String = ask_in(&live.folder.join("src"), &["status"]).unwrap().text;
    assert!(from_src.contains("\nmain.rs:2:"), "from a folder of the project, with places from there: {from_src}");
    save(&live, "at + 1", "at + 2");
    let told: String = ask(&live, &["status"]).text;
    assert!(told.starts_with("The program runs. Last change ") && told.ends_with("No mistakes."), "{told}");

    save(&live, "    at + 1", "    let list = [1, 2, 3];\n    list[at as usize + 3]");
    live.until(TIME_TO_START, |news| matches!(news, News::Panicked(_)));
    let told: String = ask(&live, &["status"]).text;
    assert!(told.contains("\nThe program panicked at src/main.rs:3: index out of bounds"), "{told}");

    save(&live, "at + 1", "at + 1000");
    assert_eq!(ask(&live, &["start", "again,", "wait", "0.2,", "status"]).text.lines().next(), Some("Started again."));
    live.until(TIME_TO_START, |news| matches!(news, News::Printed { line, .. } if line == "at = 1000"));

    // A program that holds its values itself can't keep them when their type
    // changes. Why it started again is said until the next change.
    std::fs::write(live.folder.join("src/main.rs"), GAME).unwrap();
    // The loop of the old `main` never ends.
    ask(&live, &["start", "again"]);
    live.until(TIME_TO_START, |news| matches!(news, News::Printed { line, .. } if line.starts_with("game at")));
    let starts_again: &str = "\nThe program started again, because `asked_of::Game` changed and Rinko couldn't keep the program's values: ";
    assert!(!ask(&live, &["status"]).text.contains(starts_again));
    std::fs::write(live.folder.join("src/main.rs"), GAME.replace("at: u32", "at: u64")).unwrap();
    let told: String = ask(&live, &["status"]).text;
    assert!(told.starts_with("The program runs. Last change ") && told.contains(starts_again) && told.ends_with("No mistakes."), "{told}");
    std::fs::write(live.folder.join("src/main.rs"), GAME.replace("at: u32", "at: u64").replace("game at", "game is at")).unwrap();
    let told: String = ask(&live, &["status"]).text;
    assert!(!told.contains("started again"), "{told}");

    let folder: PathBuf = live.folder.clone();
    drop(live);
    let why: String = ask_in(&folder, &["status"]).expect_err("it is gone with the session");
    assert!(why.starts_with("Nothing runs live here."), "{why}");
}

/// The words of who asks for what is not there end the line of commands.
#[test]
fn a_program_with_nobody_to_answer_says_so_and_its_end_too() {
    let live = Live::begin("asked-in-vain", COUNTS, "");
    live.until_ready();
    // It has no window that takes what is asked: the ask waits, until the
    // program ends.
    let folder: PathBuf = live.folder.clone();
    let asks = std::thread::spawn(move || ask_in(&folder, &["page,", "status"]));
    // More than one, for the first can come before the ask.
    while !asks.is_finished() {
        std::thread::sleep(Duration::from_secs(2));
        live.asks.send(Ask::StartAgain).unwrap();
    }
    assert_eq!(asks.join().unwrap(), Ok(Answer { text: "The program started again before it answered.".into(), is_done: false }));
    // The same for a question whose answer is news.
    live.asks.send(Ask::Question(Asked { number: 5, words: vec!["at".into(), "1,2".into()], folder: String::new() })).unwrap();
    live.asks.send(Ask::StartAgain).unwrap();
    live.until(TIME_TO_START, |news| matches!(news, News::Answered(run::Answer { number: 5, is_done: false, .. })));
    assert_eq!(ask(&live, &["wait", "long"]), Answer { text: "`wait long`: name the seconds, 60 at most.".into(), is_done: false });
}

/// What a build script refuses, such as a page of TurboDot's, is told of as long
/// as it is so: also after a change of something else.
#[test]
fn a_file_the_build_script_refuses_is_told_of_until_it_is_mended() {
    const BUILD: &str = r#"fn main() {
    println!("cargo::rerun-if-changed=words.txt");
    if std::fs::read_to_string("words.txt").unwrap().contains("bad") {
        eprintln!("{}: bad words", std::env::current_dir().unwrap().join("words.txt").display());
        std::process::exit(1);
    }
}
"#;
    write_all(&folder_of("asked-of-words"), &[("build.rs", BUILD), ("words.txt", "good")]);
    let live = Live::begin("asked-of-words", COUNTS, &with_window());
    live.until_ready();
    let write = |words: &str| std::fs::write(live.folder.join("words.txt"), words).unwrap();
    let refused: &str = "\nwords.txt:1:1: bad words\nThe program runs on with its old code.";
    write("bad");
    let told: String = ask(&live, &["status"]).text;
    assert!(told.ends_with(refused) && !told.contains("No mistakes."), "{told}");

    save(&live, "at + 1", "at + 2");
    let told: String = ask(&live, &["status"]).text;
    assert!(told.starts_with("The program runs. Last change ") && told.ends_with(refused), "{told}");

    write("good");
    let told: String = ask(&live, &["status"]).text;
    assert!(!told.contains(refused) && told.ends_with("No mistakes."), "{told}");

    // Refused while no Rinko runs: the program starts as it was.
    drop(live);
    write_all(&folder_of("asked-of-words"), &[("words.txt", "bad")]);
    let live = Live::begin("asked-of-words", COUNTS, &with_window());
    live.until(TIME_TO_START, |news| matches!(news, News::Started { .. }));
    live.until(TIME_TO_START, |news| matches!(news, News::ChangesWait(None)));
    let told: String = ask(&live, &["status"]).text;
    assert!(told.starts_with("The program runs. ") && told.ends_with(refused), "{told}");
}

/// While the project is opened there is an answer too: how far it is.
#[test]
fn a_session_that_starts_says_what_it_is_at() {
    let live = Live::begin("asked-early", COUNTS, "");
    let answer: Answer = ask_early(&live, &["status"]);
    let is_from_last_time: bool = answer.text.contains("\nThe program has the code of its last run: Rinko is ");
    assert!(answer.is_done && (is_from_last_time || answer.text.starts_with("The program does not run yet: Rinko ")), "{answer:?}");
    assert!(!ask(&live, &["page"]).is_done);
}

/// It runs with the code of its last run then, and the answers say so.
#[test]
fn a_program_from_last_time_is_asked_while_the_project_is_read() {
    // Rinko calls the macro while it reads the project. As long as the file
    // `holds/on` is there, the macro waits, and the project is not read. Not for
    // ever: a test that fails leaves the file.
    const HOLDS: &str = r#"use proc_macro::TokenStream;

#[proc_macro]
pub fn held(source: TokenStream) -> TokenStream {
    let started = std::time::Instant::now();
    while std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/on")).exists() && started.elapsed().as_secs() < 300 {
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    source
}
"#;
    let source: String = COUNTS.replace("    at + 1", "    holds::held!(at + 1)");
    let begin = || Live::begin("asked-again", &source, "holds = { path = \"holds\" }");
    let on: PathBuf = folder_of("asked-again").join("holds/on");
    _ = std::fs::remove_file(&on);
    write_all(&folder_of("asked-again"), &[("holds/Cargo.toml", &(package("holds") + "[lib]\nproc-macro = true\n")), ("holds/src/lib.rs", HOLDS)]);
    let first = begin();
    first.until_ready();
    drop(first);
    std::fs::write(&on, "").unwrap();
    let live = begin();
    live.until(TIME_TO_START, |news| matches!(news, News::Started { .. }));
    let answer: Answer = ask_early(&live, &["status"]);
    assert!(answer.is_done && answer.text.starts_with("The program runs.") && answer.text.contains("\nThe program has the code of its last run: Rinko is "), "{answer:?}");

    // The program gets the words, and does not know them: it is there until it
    // starts again.
    let folder: PathBuf = live.folder.clone();
    let asks = std::thread::spawn(move || ask_in(&folder, &["page"]));
    while !asks.is_finished() {
        // Longer than a start takes: the ask waits behind those that wait.
        std::thread::sleep(Duration::from_secs(2));
        live.asks.send(Ask::StartAgain).unwrap();
    }
    let answer: Answer = asks.join().unwrap().unwrap();
    assert!(answer.text.starts_with("The program started again before it answered.\nThis is the code of its last run: Rinko is "), "{answer:?}");
    std::fs::remove_file(&on).unwrap();
    live.until_read();
    assert_eq!(ask(&live, &["status"]).text, "The program runs. No change since the start.\nNo mistakes.");
}

/// A session that crashed leaves its file. The next ask deletes it.
#[test]
fn the_file_of_a_crashed_session_is_no_session() {
    let folder: PathBuf = folder_of("asked-after-a-crash");
    let file: PathBuf = folder.join("target/rinko/sessions/1.json");
    write(&folder.join("Cargo.toml"), &manifest("asked-after-a-crash", ""));
    let port: u16 = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let project: String = folder.canonicalize().unwrap().display().to_string().replace('\\', "\\\\");
    write(&file, &format!("{{\"port\":{port},\"word\":\"x\",\"folder\":\"{project}\"}}"));
    let why: String = ask_in(&folder, &["status"]).unwrap_err();
    assert!(why.starts_with("Nothing runs live here."), "{why}");
    assert!(!file.exists());
}
