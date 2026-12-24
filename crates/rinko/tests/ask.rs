//! `rinko ask` in the folder of a program that runs live.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rinko::ask::{self, Answer};
use rinko::project::Options;
use rinko::session::{self, Ask, News, Settings};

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

/// The first starts build players, several at once.
const TIME_TO_START: Duration = Duration::from_secs(400);

struct Session {
    folder: PathBuf,
    to: Sender<Ask>,
    news: Receiver<News>,
    ends: Option<JoinHandle<Result<i32, String>>>,
}

impl Session {
    fn start(name: &str) -> Session {
        Session::start_with(name, &[])
    }

    /// `files`: more of the project's, each with its text.
    fn start_with(name: &str, files: &[(&str, &str)]) -> Session {
        let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(folder.join("src")).unwrap();
        // Cargo runs a build script again for a `Cargo.toml` that is newer.
        let write = |file: &str, text: &str| {
            if std::fs::read_to_string(folder.join(file)).is_ok_and(|old| old == text) {
                return;
            }
            std::fs::write(folder.join(file), text).unwrap();
        };
        write("Cargo.toml", &format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n"));
        write("src/main.rs", COUNTS);
        files.iter().for_each(|(file, text)| write(file, text));
        let (to, waiting) = mpsc::channel();
        let (say, news) = mpsc::channel();
        let settings = Settings { options: Options { folder: folder.clone(), ..Options::default() }, skipper: Some(env!("CARGO_BIN_EXE_rinko").into()), reads_output: true, outlives_program: true, ..Settings::default() };
        let ends = std::thread::spawn(move || session::run(settings, Some(waiting), move |one| _ = say.send(one)));
        Session { folder, to, news, ends: Some(ends) }
    }

    /// Until it runs and takes changes. A program from last time runs before
    /// anything else is said, and takes changes when the project is read.
    fn until_ready(&self) {
        let is_from_last_time: Cell<bool> = Cell::new(true);
        self.until(|news| {
            is_from_last_time.set(is_from_last_time.get() && !matches!(news, News::Step(_)));
            matches!(news, News::ChangesWait(None)) || matches!(news, News::Started { .. }) && !is_from_last_time.get()
        });
    }

    fn until(&self, is_it: impl Fn(&News) -> bool) {
        let started: Instant = Instant::now();
        while !is_it(&self.news.recv_timeout(TIME_TO_START.saturating_sub(started.elapsed())).expect("it comes")) {}
    }

    /// As a person saves the file.
    fn save(&self, old: &str, new: &str) {
        assert_eq!(COUNTS.matches(old).count(), 1);
        std::fs::write(self.folder.join("src/main.rs"), COUNTS.replace(old, new)).unwrap();
    }

    fn ask(&self, words: &[&str]) -> Answer {
        ask_in(&self.folder, words).expect("the session answers")
    }

    /// As soon as it can be asked: a moment after it starts.
    fn ask_early(&self, words: &[&str]) -> Answer {
        let started: Instant = Instant::now();
        loop {
            match ask_in(&self.folder, words) {
                Ok(answer) => return answer,
                Err(why) => assert!(started.elapsed() < Duration::from_secs(20), "{why}"),
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }
}

fn ask_in(folder: &Path, words: &[&str]) -> Result<Answer, String> {
    ask::ask(folder, &words.iter().map(|word| word.to_string()).collect::<Vec<String>>())
}

impl Drop for Session {
    fn drop(&mut self) {
        _ = self.to.send(Ask::Quit);
        if let Some(ends) = self.ends.take() {
            _ = ends.join();
        }
    }
}

/// An ask is answered as long as the session is there, and not by those of the
/// other tests, which run beside it.
#[test]
fn an_ask_finds_the_session_and_hears_of_a_save() {
    let session: Session = Session::start("asked-of");
    session.until_ready();
    assert_eq!(session.ask(&["status"]), Answer { text: "It runs. No change since the start.\nNo mistakes.".into(), is_done: true });

    // Asked in the same moment as the save, the answer is about the new code.
    session.save("at + 1", "at + STEP");
    let told: String = session.ask(&["status"]).text;
    assert!(told.contains("src/main.rs:2:") && told.contains("STEP"), "{told}");
    let from_src: String = ask_in(&session.folder.join("src"), &["status"]).unwrap().text;
    assert!(from_src.contains("\nmain.rs:2:"), "from a folder of the project, with places from there: {from_src}");
    session.save("at + 1", "at + 2");
    let told: String = session.ask(&["status"]).text;
    assert!(told.starts_with("It runs. Last change ") && told.ends_with("No mistakes."), "{told}");

    session.save("    at + 1", "    let list = [1, 2, 3];\n    list[at as usize + 3]");
    session.until(|news| matches!(news, News::Panicked(_)));
    let told: String = session.ask(&["status"]).text;
    assert!(told.contains("\nIt panicked at src/main.rs:3: index out of bounds"), "{told}");

    session.save("at + 1", "at + 1000");
    assert_eq!(session.ask(&["start", "again,", "wait", "0.2,", "status"]).text.lines().next(), Some("Started again."));
    session.until(|news| matches!(news, News::Printed { line, .. } if line == "at = 1000"));

    // A program that holds its values itself can't keep them when their type
    // changes. Why it started again is said until the next change.
    std::fs::write(session.folder.join("src/main.rs"), GAME).unwrap();
    // The loop of the old `main` never ends.
    session.ask(&["start", "again"]);
    session.until(|news| matches!(news, News::Printed { line, .. } if line.starts_with("game at")));
    let starts_again: &str = "\nThe program started again, because `asked_of::Game` changed and it couldn't keep its values: ";
    assert!(!session.ask(&["status"]).text.contains(starts_again));
    std::fs::write(session.folder.join("src/main.rs"), GAME.replace("at: u32", "at: u64")).unwrap();
    let told: String = session.ask(&["status"]).text;
    assert!(told.starts_with("It runs. Last change ") && told.contains(starts_again) && told.ends_with("No mistakes."), "{told}");
    std::fs::write(session.folder.join("src/main.rs"), GAME.replace("at: u32", "at: u64").replace("game at", "game is at")).unwrap();
    let told: String = session.ask(&["status"]).text;
    assert!(!told.contains("started again"), "{told}");

    let folder: PathBuf = session.folder.clone();
    drop(session);
    let why: String = ask_in(&folder, &["status"]).expect_err("it is gone with the session");
    assert!(why.starts_with("Nothing runs live here."), "{why}");
}

/// The words of who asks for what is not there end the line of commands.
#[test]
fn a_program_with_nobody_to_answer_says_so_and_its_end_too() {
    let session: Session = Session::start("asked-in-vain");
    session.until_ready();
    // It has no window that takes what is asked: the ask waits, until the
    // program ends.
    let folder: PathBuf = session.folder.clone();
    let asks = std::thread::spawn(move || ask_in(&folder, &["page,", "status"]));
    // More than one, for the first can come before the ask.
    while !asks.is_finished() {
        std::thread::sleep(Duration::from_secs(2));
        session.to.send(Ask::StartAgain).unwrap();
    }
    assert_eq!(asks.join().unwrap(), Ok(Answer { text: "The program started again before it answered.".into(), is_done: false }));
    assert_eq!(session.ask(&["wait", "long"]), Answer { text: "`wait long`: name the seconds, 60 at most.".into(), is_done: false });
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
    let session: Session = Session::start_with("asked-of-words", &[("build.rs", BUILD), ("words.txt", "good")]);
    session.until_ready();
    let write = |words: &str| std::fs::write(session.folder.join("words.txt"), words).unwrap();
    let refused: &str = "\nwords.txt:1:1: bad words\nThe program runs on as it was before that.";
    write("bad");
    let told: String = session.ask(&["status"]).text;
    assert!(told.ends_with(refused) && !told.contains("No mistakes."), "{told}");

    session.save("at + 1", "at + 2");
    let told: String = session.ask(&["status"]).text;
    assert!(told.starts_with("It runs. Last change ") && told.ends_with(refused), "{told}");

    write("good");
    let told: String = session.ask(&["status"]).text;
    assert!(!told.contains(refused) && told.ends_with("No mistakes."), "{told}");

    // Refused while no Rinko runs: the program starts as it was.
    drop(session);
    let session: Session = Session::start_with("asked-of-words", &[("words.txt", "bad")]);
    session.until(|news| matches!(news, News::Started { .. }));
    session.until(|news| matches!(news, News::ChangesWait(None)));
    let told: String = session.ask(&["status"]).text;
    assert!(told.starts_with("It runs. ") && told.ends_with(refused), "{told}");
}

/// While the project is opened there is an answer too: how far it is.
#[test]
fn a_session_that_starts_says_what_it_is_at() {
    let session: Session = Session::start("asked-early");
    let answer: Answer = session.ask_early(&["status"]);
    let is_from_last_time: bool = answer.text.contains("\nIt has the code of its last run: Rinko ");
    assert!(answer.is_done && (is_from_last_time || answer.text.starts_with("The program does not run yet: Rinko ")), "{answer:?}");
    assert!(!session.ask(&["page"]).is_done);
}

/// It runs with the code of its last run then, and the answers say so.
#[test]
fn a_program_from_last_time_is_asked_while_the_project_is_read() {
    let first: Session = Session::start("asked-again");
    first.until_ready();
    drop(first);
    let session: Session = Session::start("asked-again");
    session.until(|news| matches!(news, News::Started { .. }));
    let answer: Answer = session.ask_early(&["status"]);
    assert!(answer.is_done && answer.text.starts_with("It runs.") && answer.text.contains("\nIt has the code of its last run: Rinko "), "{answer:?}");

    // The program gets the words, and does not know them: it is there until it
    // starts again.
    let folder: PathBuf = session.folder.clone();
    let asks = std::thread::spawn(move || ask_in(&folder, &["page"]));
    while !asks.is_finished() {
        // Longer than a start takes: the ask waits behind those that wait.
        std::thread::sleep(Duration::from_secs(2));
        session.to.send(Ask::StartAgain).unwrap();
    }
    let answer: Answer = asks.join().unwrap().unwrap();
    assert!(answer.text.starts_with("The program started again before it answered.\nThis is the code of its last run: Rinko "), "{answer:?}");
}

/// A session that crashed leaves its file. The next ask deletes it.
#[test]
fn the_file_of_a_crashed_session_is_no_session() {
    let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("asked-after-a-crash");
    let file: PathBuf = folder.join("target/rinko/sessions/1.json");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"asked-after-a-crash\"\n\n[workspace]\n").unwrap();
    let port: u16 = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let project: String = folder.canonicalize().unwrap().display().to_string().replace('\\', "\\\\");
    std::fs::write(&file, format!("{{\"port\":{port},\"word\":\"x\",\"folder\":\"{project}\"}}")).unwrap();
    let why: String = ask_in(&folder, &["status"]).unwrap_err();
    assert!(why.starts_with("Nothing runs live here."), "{why}");
    assert!(!file.exists());
}
