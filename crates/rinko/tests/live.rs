//! Programs that run while their source is edited: the whole of Rinko, from a
//! file's text to what the running program prints.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rinko::project::Options;
use rinko::session::{self, Ask, News, Settings};

/// A project in a folder of its own that runs.
struct Live {
    folder: PathBuf,
    source: String,
    asks: Sender<Ask>,
    news: Receiver<News>,
    session: Option<JoinHandle<Result<i32, String>>>,
}

/// The first start of all builds the player.
const TIME_TO_START: Duration = Duration::from_secs(100);
const TIME_TO_CHANGE: Duration = Duration::from_secs(10);

impl Live {
    fn start(name: &str, source: &str) -> Live {
        let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("Cargo.toml"), format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[workspace]\n")).unwrap();
        std::fs::write(folder.join("src/main.rs"), source).unwrap();
        let (asks, waiting) = mpsc::channel();
        let (to, news) = mpsc::channel();
        let settings = Settings { options: Options { folder: folder.clone(), ..Options::default() }, skipper: Some(env!("CARGO_BIN_EXE_rinko").into()), reads_output: true, outlives_program: true, ..Settings::default() };
        let session = std::thread::spawn(move || session::run(settings, Some(waiting), move |one| _ = to.send(one)));
        let live = Live { folder, source: source.to_string(), asks, news, session: Some(session) };
        live.until(TIME_TO_START, |news| matches!(news, News::Started { .. }));
        live
    }

    /// Waits for the first news that `is_it` says yes to.
    fn until(&self, limit: Duration, is_it: impl Fn(&News) -> bool) -> News {
        let started: Instant = Instant::now();
        let mut seen: Vec<News> = Vec::new();
        while let Some(left) = limit.checked_sub(started.elapsed()) {
            match self.news.recv_timeout(left) {
                Ok(one) if is_it(&one) => return one,
                Ok(one) => seen.push(one),
                Err(_) => break,
            }
        }
        panic!("it never came. Before that: {:#?}", seen.iter().rev().take(20).rev().collect::<Vec<_>>());
    }

    fn until_printed(&self, words: &str) -> String {
        match self.until(TIME_TO_CHANGE, |news| matches!(news, News::Printed { line, .. } if line.contains(words))) {
            News::Printed { line, .. } => line,
            _ => unreachable!(),
        }
    }

    /// Writes `new` in the place of `old`, as an editor that has not saved.
    fn edit(&mut self, old: &str, new: &str) {
        assert_eq!(self.source.matches(old).count(), 1, "`{old}`");
        self.source = self.source.replace(old, new);
        self.asks.send(Ask::SetText { file: self.folder.join("src/main.rs"), text: self.source.clone() }).unwrap();
    }

    fn until_changed(&self) {
        self.until(TIME_TO_CHANGE, |news| matches!(news, News::Changed { .. }));
    }
}

impl Drop for Live {
    fn drop(&mut self) {
        _ = self.asks.send(Ask::Quit);
        if let Some(session) = self.session.take() {
            _ = session.join();
        }
    }
}

/// The number behind the first `=`.
fn number_in(line: &str) -> u32 {
    line.split('=').nth(1).and_then(|rest| rest.split_whitespace().next()).and_then(|word| word.parse().ok()).unwrap_or_else(|| panic!("no number in `{line}`"))
}

const GAME: &str = r#"
use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

const STEP: u32 = 1;
static FRAMES: AtomicU32 = AtomicU32::new(0);

#[derive(Debug, Clone, Default)]
struct Enemy {
    name: String,
    health: i32,
}

struct Game {
    score: u32,
    enemies: Vec<Enemy>,
    seen: HashMap<String, u32>,
}

impl Game {
    fn new() -> Game {
        Game { score: 0, enemies: vec![Enemy { name: "bat".to_string(), health: 3 }], seen: HashMap::new() }
    }

    fn step(&mut self) {
        self.score += STEP;
        *self.seen.entry("bat".to_string()).or_default() += 1;
    }

    fn line(&self) -> String {
        format!("score = {} enemies {}", self.score, self.enemies.len())
    }
}

fn main() {
    let mut game = Game::new();
    loop {
        FRAMES.fetch_add(1, Ordering::Relaxed);
        game.step();
        println!("{}", game.line());
        std::thread::sleep(Duration::from_millis(5));
    }
}
"#;

#[test]
fn a_running_game_takes_a_row_of_edits_and_keeps_its_score() {
    let mut live = Live::start("live-game", GAME);
    let before: u32 = number_in(&live.until_printed("score ="));

    // A text.
    live.edit("\"score = {} enemies {}\"", "\"points = {} enemies {}\"");
    let after: u32 = number_in(&live.until_printed("points ="));
    assert!(after > before, "{after} after {before}");

    // A rule, by a constant other functions use.
    live.edit("const STEP: u32 = 1;", "const STEP: u32 = 100_000;");
    live.until_changed();
    let first: u32 = number_in(&live.until_printed("points = "));
    assert!(number_in(&live.until_printed("points = ")) >= first + 100_000);

    // Code that nothing used before: a new function, a new type, more of std.
    live.edit("fn main() {", "struct Report<'a>(&'a Game);\n\nimpl std::fmt::Display for Report<'_> {\n    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {\n        let mut names: Vec<&str> = self.0.enemies.iter().map(|enemy| enemy.name.as_str()).collect();\n        names.sort_unstable();\n        write!(f, \"names {names:?} frames {}\", FRAMES.load(Ordering::Relaxed) > 5)\n    }\n}\n\nfn main() {");
    live.edit("        format!(\"points = {} enemies {}\", self.score, self.enemies.len())", "        format!(\"report = {} {}\", self.score, Report(self))");
    assert!(live.until_printed("report =").contains("names [\"bat\"] frames true"));

    // A mistake inside a function: the program runs on, and says where.
    live.edit("self.score += STEP;", "self.score += STEPS;");
    let News::Mistakes { mistakes, .. } = live.until(TIME_TO_CHANGE, |news| matches!(news, News::Mistakes { .. })) else { unreachable!() };
    assert_eq!(mistakes.len(), 1, "{mistakes:?}");
    assert!(mistakes[0].file.ends_with("src/main.rs") && mistakes[0].text.contains("STEPS"), "{mistakes:?}");
    live.until_printed("report =");
    live.edit("self.score += STEPS;", "self.score += 7;");
    live.until(TIME_TO_CHANGE, |news| matches!(news, News::Mistakes { mistakes, .. } if mistakes.is_empty()));
    live.until_printed("report =");
}

#[test]
fn a_loop_that_never_ends_stops_for_the_change_that_mends_it() {
    let mut live = Live::start("live-loop", "fn work() -> u32 {\n    1\n}\n\nfn main() {\n    let mut at = 0;\n    loop {\n        at += work();\n        println!(\"at = {at}\");\n        std::thread::sleep(std::time::Duration::from_millis(5));\n    }\n}\n");
    live.until_printed("at =");
    live.edit("    1\n", "    let mut n = 0u32;\n    while n < 10 {\n        n = n.min(3);\n    }\n    n\n");
    live.until_changed();
    live.asks.send(Ask::Stop).unwrap();
    live.until(TIME_TO_CHANGE, |news| matches!(news, News::Ended { .. }));
    live.edit("n = n.min(3);", "n += 1;");
    live.until_printed("at =");
}

#[test]
fn a_panic_says_where_and_the_next_change_goes_on() {
    let mut live = Live::start("live-panic", "fn work(at: u32) -> u32 {\n    at + 1\n}\n\nfn main() {\n    let mut at = 0;\n    loop {\n        at = work(at);\n        println!(\"at = {at}\");\n        std::thread::sleep(std::time::Duration::from_millis(5));\n    }\n}\n");
    live.until_printed("at =");
    live.edit("    at + 1\n", "    let list = [1, 2, 3];\n    list[at as usize]\n");
    let News::Panicked(panic) = live.until(TIME_TO_CHANGE, |news| matches!(news, News::Panicked(_))) else { unreachable!() };
    assert!(panic.message.contains("index out of bounds"), "{panic:?}");
    assert!(panic.file.ends_with("main.rs") && panic.line == 4, "{panic:?}");
    assert!(panic.calls.iter().any(|(name, ..)| name.ends_with("::work")), "{panic:?}");
    live.edit("list[at as usize]", "list[at as usize % 3]");
    live.until_printed("at =");
}
