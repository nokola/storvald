//! Changes in code that ran once: `main`, and what it calls once.

use super::*;

#[test]
fn a_program_without_a_window_starts_again_for_what_ran_once() {
    const COUNTS: &str = r#"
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
        self.at += 1;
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
    let at_next_start = |live: &mut Live, edit: (&str, &str)| match live.edit_all(&[edit]) {
        News::Changed { shows_at_next_start, .. } => shows_at_next_start,
        other => panic!("{other:?}"),
    };
    assert_eq!(at_next_start(&mut live, ("score: 0", "score: 50")), ["Game::new"]);
    assert_eq!(at_next_start(&mut live, ("    3\n", "    4\n")), ["Game::new", "first"]);
    // `Game::new` calls it, and each frame does.
    assert_eq!(at_next_start(&mut live, ("score += points", "score += points * 2")), ["Game::new", "first"]);
    assert_eq!(at_next_start(&mut live, ("fn main() {\n", "fn main() {\n    println!(\"hello\");\n")), ["Game::new", "first", "main"]);

    // A static has its new first value at once.
    assert_eq!(at_next_start(&mut live, ("new(3)", "new(9)")).len(), 3);
    live.until_printed("lives = 9");

    live.asks.send(Ask::StartAgain).unwrap();
    live.until_printed("hello");
    live.until_printed("score = 60");
    assert_eq!(at_next_start(&mut live, ("\"score = ", "\"points = ")), [""; 0]);
}
