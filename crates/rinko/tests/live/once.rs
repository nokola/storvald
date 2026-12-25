//! Changes in code that ran once: `main`, what it calls once, and what makes a
//! value at its first use.

use super::*;

#[test]
fn a_program_without_a_window_starts_again_for_what_ran_once() {
    const COUNTS: &str = r#"
static STEP: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| 1);

struct Counter {
    at: u32,
}

impl Counter {
    fn new() -> Counter {
        Counter { at: 0 }
    }

    fn run(&mut self) {
        loop {
            self.step();
            wait(5);
        }
    }

    fn step(&mut self) {
        self.at += *STEP;
        println!("at = {}", self.at);
    }
}

fn wait(milliseconds: u64) {
    std::thread::sleep(std::time::Duration::from_millis(milliseconds));
}

fn main() {
    println!("hello");
    wait(1);
    Counter::new().run();
}
"#;
    let mut live = Live::start("live-once", COUNTS);
    let before: u32 = number_in(&live.until_printed("at ="));
    // It runs again and again.
    assert!(matches!(live.edit_all(&[("\"at = ", "\"now = ")]), News::Changed { .. }));
    assert!(number_in(&live.until_printed("now =")) > before);

    for (old, new, says, line) in [
        ("wait(5)", "wait(6)", "your change in `Counter::run` shows only at a start", "now = 1"),
        ("at: 0", "at: 7", "your change in `Counter::new` shows only at a start", "now = 8"),
        ("\"hello\"", "\"good day\"", "`main` changed while it ran", "good day"),
    ] {
        let News::StartsAgain { changed, why } = live.edit_all(&[(old, new)]) else { panic!("{says}") };
        assert_eq!((changed.len(), why.as_str()), (0, says));
        live.until_printed(line);
    }

    // Only the program knows whether this value is there: from its first line on.
    live.until_printed("now = 8");
    assert!(matches!(live.edit_all(&[("|| 1", "|| 5")]), News::Changed { .. }));
    let News::StartsAgain { why, .. } = live.until(TIME_TO_CHANGE, |news| matches!(news, News::StartsAgain { .. })) else { unreachable!() };
    assert_eq!(why, "your change in `STEP` shows only at a start");
    live.until_printed("now = 12");
}

#[test]
fn a_program_with_a_window_says_what_only_its_next_start_shows() {
    const GAME: &str = r#"
use std::sync::atomic::{AtomicU32, Ordering};

static LIVES: AtomicU32 = AtomicU32::new(3);

struct Game {
    score: u32,
}

impl Game {
    fn new() -> Game {
        let mut game = Game { score: 0 };
        game.add(first());
        game
    }

    fn add(&mut self, points: u32) {
        self.score += points;
    }
}

impl window::App for Game {
    fn frame(&mut self) {
        self.add(1);
        println!("score = {} lives = {}", self.score, LIVES.load(Ordering::Relaxed));
    }
}

fn first() -> u32 {
    3
}

fn main() {
    window::start(Game::new());
}
"#;
    let mut live = Live::start_in_window("live-next-start", GAME);
    live.until_printed("score =");
    assert_eq!(at_next_start(&mut live, ("score: 0", "score: 50")), ["Game::new"]);
    assert_eq!(at_next_start(&mut live, ("    3\n", "    4\n")), ["Game::new", "first"]);
    // `Game::new` calls it, and each frame does.
    live.edit_all(&[("score += points", "score += points * 2")]);
    assert_eq!(at_next_start(&mut live, ("fn main() {\n", "fn main() {\n    println!(\"hello\");\n")), ["Game::new", "first", "main"]);

    // A static has its new first value at once.
    live.edit_all(&[("new(3)", "new(9)")]);
    live.until_printed("lives = 9");

    live.asks.send(Ask::StartAgain).unwrap();
    assert_eq!(until_other_names(&live), [""; 0]);
    live.until_printed("hello");
    live.until_printed("score = 60");
}

/// Edits it, and returns what only the next start shows from then on.
pub fn at_next_start(live: &mut Live, edit: (&str, &str)) -> Vec<String> {
    live.edit_all(&[edit]);
    until_other_names(live)
}

fn until_other_names(live: &Live) -> Vec<String> {
    match live.until(TIME_TO_CHANGE, |news| matches!(news, News::ShowsAtNextStart(_))) {
        News::ShowsAtNextStart(names) => names,
        _ => unreachable!(),
    }
}

/// Red when a person saves, the program goes on with the value it has, and nobody
/// says so.
#[test]
fn a_program_with_a_window_says_which_values_it_has_already() {
    const GAME: &str = r#"
use std::cell::RefCell;
use std::sync::{LazyLock, OnceLock};

static NAMES: LazyLock<Vec<u32>> = LazyLock::new(|| names(3));
static SCORES: LazyLock<Vec<u32>> = LazyLock::new(|| scores(3));

thread_local! {
    static STARS: RefCell<Vec<u32>> = RefCell::new(stars(4));
}

struct Game {
    frames: u32,
}

impl window::App for Game {
    fn frame(&mut self) {
        self.frames += 1;
        let stars: usize = STARS.with(|stars| stars.borrow().len());
        println!("frames = {} {} {} {stars}", self.frames, NAMES.len(), best());
        if self.frames == u32::MAX {
            println!("{}", SCORES.len());
        }
    }
}

fn names(count: u32) -> Vec<u32> {
    (0..count).collect()
}

fn scores(count: u32) -> Vec<u32> {
    vec![7; count as usize]
}

fn stars(count: u32) -> Vec<u32> {
    vec![1; count as usize]
}

fn best() -> u32 {
    static BEST: OnceLock<u32> = OnceLock::new();
    *BEST.get_or_init(|| first_best(5))
}

fn first_best(count: u32) -> u32 {
    count * 2
}

fn main() {
    window::start(Game { frames: 0 });
}
"#;
    let mut live = Live::start_in_window("live-first-use", GAME);
    assert!(live.until_printed("frames =").ends_with(" 3 10 4"));

    // The first use of `SCORES` is still to come.
    live.edit_all(&[("vec![7;", "vec![8;")]);
    assert_eq!(at_next_start(&mut live, ("(0..count)", "(1..count)")), ["names"]);
    assert_eq!(at_next_start(&mut live, ("|| names(3)", "|| names(9)")), ["NAMES", "names"]);
    assert_eq!(at_next_start(&mut live, ("count * 2", "count * 3")), ["NAMES", "first_best", "names"]);
    assert_eq!(at_next_start(&mut live, ("vec![1;", "vec![2;")), ["NAMES", "first_best", "names", "stars"]);
    assert_eq!(at_next_start(&mut live, ("stars(4)", "stars(6)")), ["NAMES", "STARS", "first_best", "names", "stars"]);

    live.asks.send(Ask::StartAgain).unwrap();
    assert_eq!(until_other_names(&live), [""; 0]);
    assert!(live.until_printed("frames = 1 ").ends_with(" 8 15 6"));
}

/// Red when Rinko ends a program that still saves, because the next one waits.
#[test]
fn a_program_that_starts_again_has_time_to_save() {
    const NOTES: &str = r#"
struct Notes {
    is_shown: bool,
}

impl window::App for Notes {
    fn frame(&mut self) {
        if !std::mem::replace(&mut self.is_shown, true) {
            println!("shown");
        }
    }
}

fn main() {
    println!("kept = {}", std::fs::read_to_string("kept.txt").unwrap_or_default());
    // What is there at the next start was written at the end of this one.
    let _ = std::fs::remove_file("kept.txt");
    window::start(Notes { is_shown: false });
    std::thread::sleep(std::time::Duration::from_millis(1500));
    std::fs::write("kept.txt", "a note").unwrap();
}
"#;
    let live = Live::start_in_window("live-saves-first", NOTES);
    // Before its first frame a program ends at once: it has nothing to save.
    live.until_printed("shown");
    live.asks.send(Ask::StartAgain).unwrap();
    live.until_printed("kept = a note");
}
