//! Programs that run while their source is edited: the whole of Rinko, from a
//! file's text to what the running program prints.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rinko::project::Options;
use rinko::session::{self, Ask, News, Settings};

#[path = "live/copied.rs"]
mod copied;
#[path = "live/crates.rs"]
mod crates;
#[path = "live/files.rs"]
mod files;
#[path = "live/many.rs"]
mod many;
#[path = "live/memory.rs"]
mod memory;
#[path = "live/start.rs"]
mod start;
#[path = "live/starts_itself.rs"]
mod starts_itself;
#[path = "live/statics.rs"]
mod statics;
#[path = "live/texts.rs"]
mod texts;
#[path = "live/values.rs"]
mod values;

/// A project in a folder of its own that runs.
struct Live {
    folder: PathBuf,
    source: String,
    asks: Sender<Ask>,
    news: Receiver<News>,
    session: Cell<Option<JoinHandle<Result<i32, String>>>>,
}

/// What a session says first when it has no program from last time.
const FIRST_STEP: &str = "asks cargo";

/// The first starts build players, several at once.
const TIME_TO_START: Duration = Duration::from_secs(400);
const TIME_TO_CHANGE: Duration = Duration::from_secs(10);

impl Live {
    fn start(name: &str, source: &str) -> Live {
        Live::start_with(name, source, "")
    }

    /// `dependencies`: lines for its `Cargo.toml`.
    fn start_with(name: &str, source: &str, dependencies: &str) -> Live {
        let live = Live::begin(name, source, dependencies);
        let is_from_last_time: bool = matches!(live.until(TIME_TO_START, |news| !matches!(news, News::Step(step) if step != FIRST_STEP)), News::Started { .. });
        match is_from_last_time {
            true => live.until_read(),
            false => _ = live.until(TIME_TO_START, |news| matches!(news, News::Started { .. })),
        }
        live
    }

    /// Starts it, and waits for nothing.
    fn begin(name: &str, source: &str, dependencies: &str) -> Live {
        let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        std::fs::create_dir_all(folder.join("src")).unwrap();
        std::fs::write(folder.join("Cargo.toml"), format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2024\"\n\n[dependencies]\n{dependencies}\n[workspace]\n")).unwrap();
        std::fs::write(folder.join("src/main.rs"), source).unwrap();
        let (asks, waiting) = mpsc::channel();
        let (to, news) = mpsc::channel();
        let settings = Settings { options: Options { folder: folder.clone(), ..Options::default() }, skipper: Some(env!("CARGO_BIN_EXE_rinko").into()), reads_output: true, outlives_program: true, ..Settings::default() };
        let session = std::thread::spawn(move || session::run(settings, Some(waiting), move |one| _ = to.send(one)));
        Live { folder, source: source.to_string(), asks, news, session: Cell::new(Some(session)) }
    }

    /// Waits until a program from last time takes changes.
    fn until_read(&self) {
        self.until(TIME_TO_START, |news| matches!(news, News::ChangesWait(None)));
    }

    /// Waits for the first news that `is_it` says yes to.
    fn until(&self, limit: Duration, mut is_it: impl FnMut(&News) -> bool) -> News {
        let started: Instant = Instant::now();
        let mut seen: Vec<News> = Vec::new();
        while let Some(left) = limit.checked_sub(started.elapsed()) {
            match self.news.recv_timeout(left) {
                Ok(one) if is_it(&one) => return one,
                Ok(one) => seen.push(one),
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => panic!("the session is over: {:?}", self.session.take().map(|session| session.join())),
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
    assert!(panic.file.ends_with("main.rs") && panic.line == 3, "{panic:?}");
    assert!(panic.calls.iter().any(|(name, ..)| name.ends_with("::work")), "{panic:?}");
    live.edit("list[at as usize]", "list[at as usize % 3]");
    live.until_printed("at =");
}

const WALKERS: &str = r#"
use std::future::{Future, poll_fn};
use std::pin::Pin;
use std::task::{Context, Poll, Waker};

type Walker = Pin<Box<dyn Future<Output = ()>>>;

/// Goes on at the next call.
async fn next_turn() {
    let mut is_next = false;
    poll_fn(|_| if std::mem::replace(&mut is_next, true) { Poll::Ready(()) } else { Poll::Pending }).await
}

async fn walk(name: String) {
    let mut steps = 0u32;
    loop {
        steps += 1;
        println!("{name} walks = {steps}");
        next_turn().await;
    }
}

fn turn(all: &mut Vec<Walker>) {
    let wanted = 1;
    while all.len() < wanted {
        all.push(Box::pin(walk(format!("number {}", all.len()))));
    }
    let mut context = Context::from_waker(Waker::noop());
    for walker in all {
        _ = walker.as_mut().poll(&mut context);
    }
}

fn main() {
    let mut all: Vec<Walker> = Vec::new();
    loop {
        turn(&mut all);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;

#[test]
fn a_future_that_waits_gets_new_code_or_keeps_its_old_code_to_its_end() {
    let mut live = Live::start("live-async", WALKERS);
    let before: u32 = number_in(&live.until_printed("number 0 walks ="));

    // What it keeps stays the same: it goes on with the new code.
    live.edit("{name} walks = {steps}", "{name} runs = {steps}");
    let after: u32 = number_in(&live.until_printed("number 0 runs ="));
    assert!(after > before, "{after} after {before}");

    // One more local to keep: the one that waits has no place for it.
    live.edit("let mut steps = 0u32;", "let mut steps = 0u32;\n    let mut all_steps = vec![0u32];");
    live.edit("{name} runs = {steps}\");", "{name} flies = {steps}, {all_steps:?}\");\n        all_steps.push(steps);");
    live.until_changed();
    live.edit("let wanted = 1;", "let wanted = 2;");
    assert!(live.until_printed("number 1 flies = 2").contains("[0, 1]"));
    let last: u32 = number_in(&live.until_printed("number 0 runs ="));
    assert!(last > after, "{last} after {after}");
}

/// Each of these asks what `<Ship as Shape>::Out` is.
const SHAPES: &str = r#"
trait Shape {
    type Out;
    fn make(&self) -> Self::Out;
}

struct Ship;

impl Shape for Ship {
    type Out = u8;
    fn make(&self) -> Self::Out {
        200
    }
}

struct Kept<S: Shape> {
    made: S::Out,
    end: u8,
}

fn first() -> usize {
    let made = Ship.make();
    size_of_val(&made)
}

fn second() -> usize {
    let made = Ship.make();
    size_of_val(&made)
}

fn hidden() -> impl Sized {
    Ship.make()
}

fn kept() -> usize {
    let kept = Kept::<Ship> { made: Ship.make(), end: 1 };
    size_of_val(&kept) + usize::from(kept.end)
}

fn size_of_made<S: Shape>(shape: &S) -> usize {
    size_of_val(&shape.make())
}

fn main() {
    loop {
        println!("sizes = {} {} {} {} {}", first(), second(), size_of_val(&hidden()), size_of_made(&Ship), kept());
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;

/// Red when a function is kept that another one's answer was good enough for
/// (`vendor/README.md`): it goes on with the type from before the edit.
#[test]
fn every_function_knows_of_another_associated_type() {
    let mut live = Live::start("live-shapes", SHAPES);
    live.until_printed("sizes = 1 1 1 1 3");
    live.edit("type Out = u8;", "type Out = u32;");
    live.until_printed("sizes = 4 4 4 4 9");
    live.edit("type Out = u32;", "type Out = u64;");
    live.until_printed("sizes = 8 8 8 8 17");
}

/// An editor may name the project's folder by a link to it, as `/tmp` is one on
/// a Mac, and a file from that folder on.
#[test]
fn a_file_is_known_by_each_of_its_names() {
    #[cfg(unix)]
    {
        let folder: PathBuf = Path::new(env!("CARGO_TARGET_TMPDIR")).join("live-names-folder");
        std::fs::create_dir_all(&folder).unwrap();
        _ = std::os::unix::fs::symlink(&folder, folder.with_file_name("live-names"));
    }
    let mut live = Live::start("live-names", "fn word() -> &'static str {\n    \"one\"\n}\n\nfn main() {\n    loop {\n        println!(\"{}\", word());\n        std::thread::sleep(std::time::Duration::from_millis(5));\n    }\n}\n");
    live.until_printed("one");
    live.edit("\"one\"", "\"two\"");
    live.until_printed("two");
    live.asks.send(Ask::SetText { file: "src/main.rs".into(), text: live.source.replace("\"two\"", "\"three\"") }).unwrap();
    live.until_printed("three");
}

const HOLDERS: &str = r#"
use std::cell::RefCell;
use std::sync::{Mutex, MutexGuard};

struct Shared(RefCell<Vec<u32>>);
unsafe impl Sync for Shared {}

static STARS: Shared = Shared(RefCell::new(Vec::new()));
static TOTAL: Mutex<u32> = Mutex::new(0);

fn step() -> u32 {
    let mut stars = STARS.0.borrow_mut();
    let mut total: MutexGuard<u32> = TOTAL.lock().unwrap_or_else(|left| left.into_inner());
    stars.push(1);
    let last = stars.len() - 1;
    *total += stars[last];
    *total
}

/// Goes on after a panic, as TurboDot does.
fn main() {
    loop {
        match std::panic::catch_unwind(step) {
            Ok(total) => println!("total = {total}"),
            Err(_) => println!("no total"),
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;

/// Red when a panic leaves behind what the functions on its way hold: the
/// `RefCell` stays borrowed and the lock closed, for as long as the program
/// runs.
#[test]
fn a_panic_gives_back_what_was_borrowed_and_locked() {
    let mut live = Live::start("live-holders", HOLDERS);
    let before: u32 = number_in(&live.until_printed("total ="));
    live.edit("stars[last];", "stars[last + 1];");
    live.until_printed("no total");
    live.edit("stars[last + 1];", "stars[last] + 1000;");
    let after: u32 = number_in(&live.until_printed("total ="));
    assert!(after > before + 1000, "{after} after {before}");
}

#[test]
fn a_value_that_is_used_after_it_moved_is_a_mistake() {
    let mut live = Live::start("live-moved", "fn line(at: u32) -> String {\n    let name = format!(\"at = {at}\");\n    let long = name.clone();\n    name + &long[..0]\n}\n\nfn main() {\n    let mut at = 0;\n    loop {\n        at += 1;\n        println!(\"{}\", line(at));\n        std::thread::sleep(std::time::Duration::from_millis(5));\n    }\n}\n");
    live.until_printed("at =");
    live.edit("let long = name.clone();", "let long = name;");
    let News::Mistakes { mistakes, .. } = live.until(TIME_TO_CHANGE, |news| matches!(news, News::Mistakes { .. })) else { unreachable!() };
    assert_eq!(mistakes.len(), 1, "{mistakes:?}");
    assert_eq!((mistakes[0].line, mistakes[0].text.as_str()), (4, "`name` was moved on line 3, and is used again"));
    live.until_printed("at =");
    live.edit("let long = name;", "let long = name.to_uppercase();");
    live.until(TIME_TO_CHANGE, |news| matches!(news, News::Mistakes { mistakes, .. } if mistakes.is_empty()));
}
