//! Changes that come while other code runs: on a thread of the program, or in a
//! loop of `main`.

#[cfg(all(windows, target_arch = "x86_64"))]
use super::once::at_next_start;
use super::*;

/// A function takes more than before, and two loops call it: that of a thread
/// and, through a function that returns each time, that of `main`.
///
/// Red when the thread's loop, which is older than the change, calls the new
/// function: the program ends then.
#[test]
fn a_loop_goes_on_when_a_function_it_calls_takes_more() {
    const COUNTS: &str = r#"
fn show(count: u32) {
    println!("old = {count}");
}

fn tick(count: u32) {
    show(count);
}

fn wait() {
    std::thread::sleep(std::time::Duration::from_millis(5));
}

fn main() {
    std::thread::spawn(|| {
        for count in 0.. {
            show(count);
            wait();
        }
    });
    for count in 0.. {
        tick(count);
        wait();
    }
}
"#;
    let mut live = Live::start("live-more-parameters", COUNTS);
    live.until_printed("old =");
    live.edit_all(&[
        ("fn show(count: u32)", "fn show(count: u32, names: &[String])"),
        ("\"old = {count}\"", "\"new = {count} {}\", names.join(\" and \")"),
        ("            show(count);\n            wait", "            show(count, &[]);\n            wait"),
        ("    show(count);\n}", "    show(count, &[\"bat\".to_string(), \"rat\".to_string()]);\n}"),
    ]);
    let line: String = live.until_printed("new =");
    assert!(line.ends_with(" bat and rat"), "{line}");
    (0..20).for_each(|_| _ = live.until_printed("old ="));
    live.until_printed("new =");
}

/// Two threads. One has an enemy of its own, the other shares a value.
const WORKERS: &str = r#"
use std::sync::{Arc, Mutex};
use std::time::Duration;

struct Enemy {
    health: i32,
}

struct Shared {
    sum: u32,
}

struct Report {
    text: String,
}

struct Game {
    score: u32,
}

impl window::App for Game {
    fn frame(&mut self) {
        self.score += 1;
        println!("score = {}", self.score);
    }
}

fn hurt(enemy: &mut Enemy) {
    enemy.health += 1;
}

fn fight() {
    let mut enemy = Enemy { health: 0 };
    loop {
        hurt(&mut enemy);
        std::thread::sleep(Duration::from_millis(5));
    }
}

fn add(shared: &Mutex<Shared>) {
    shared.lock().unwrap().sum += 1;
}

fn send(report: Report) {
    assert!(report.text == "done");
}

fn main() {
    let shared = Arc::new(Mutex::new(Shared { sum: 0 }));
    std::thread::spawn(fight);
    std::thread::spawn(move || {
        loop {
            add(&shared);
            std::thread::sleep(Duration::from_millis(5));
        }
    });
    let report = Report { text: "done".to_string() };
    std::thread::spawn(move || send(report)).join().unwrap();
    window::start(Game { score: 0 });
}
"#;

/// The player looks where the threads are. It can't on other systems yet.
#[test]
#[cfg(all(windows, target_arch = "x86_64"))]
fn a_thread_with_a_value_that_changed_starts_the_program_again() {
    let mut live = Live::start_in_window("live-threads", WORKERS);
    let starts_again = |live: &mut Live, edits: &[(&str, &str)], says: &str| {
        while number_in(&live.until_printed("score =")) < 50 {}
        assert!(matches!(live.edit_all(edits), News::Changed { .. }));
        let News::StartsAgain { changed, why } = live.until_news() else { panic!("it does not start again") };
        assert_eq!((changed.len(), why.as_str()), (0, says));
        live.until_it_starts_again("score =", 50);
    };
    let armor = ("    health: i32,", "    armor: Vec<String>,\n    health: i32,");
    starts_again(&mut live, &[armor, ("health: 0 }", "health: 0, armor: Vec::new() }")], "a thread holds a value of `live_threads::Enemy`, which changed");
    starts_again(&mut live, &[("    sum: u32,", "    name: String,\n    sum: u32,"), ("sum: 0 }", "sum: 0, name: String::new() }")], "a thread holds a value of `live_threads::Shared`, which changed");

    // The thread that had this one is over.
    while number_in(&live.until_printed("score =")) < 50 {}
    let news = live.edit_all(&[("    text: String,", "    pages: u8,\n    text: String,"), ("text: \"done\"", "pages: 1, text: \"done\""), ("score = {}", "points = {}")]);
    assert!(matches!(news, News::Changed { .. }), "{news:?}");
    assert!(number_in(&live.until_printed("points =")) > 50);
}

/// A thread's own loop runs once. The function it calls runs again and again.
#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn a_program_without_a_window_starts_again_for_the_loop_of_a_thread() {
    const FIGHT: &str = r#"
fn hit(count: u32) {
    println!("hits = {count}");
}

fn fight() {
    for count in 1.. {
        hit(count);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}

fn main() {
    std::thread::spawn(fight).join().unwrap();
}
"#;
    let mut live = Live::start("live-thread-once", FIGHT);
    let before: u32 = number_in(&live.until_printed("hits ="));
    live.edit("\"hits = ", "\"blows = ");
    assert!(number_in(&live.until_printed("blows =")) > before);
    live.edit("hit(count)", "hit(count * 1000)");
    let news = live.until(TIME_TO_CHANGE, |news| matches!(news, News::StartsAgain { .. }));
    assert!(matches!(&news, News::StartsAgain { why, .. } if why == "a thread went on without your change in `fight`"), "{news:?}");
    live.until_printed("blows = 1000");
}

/// The same in a program with a window, which goes on: the person hears of the
/// thread until it leaves the old code.
#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn a_program_with_a_window_says_that_a_thread_goes_on_without_a_change() {
    const GAME: &str = r#"
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static IS_OVER: AtomicBool = AtomicBool::new(false);

struct Game;

impl window::App for Game {
    fn frame(&mut self) {}
}

fn fight() {
    println!("the fight begins");
    while !IS_OVER.load(Ordering::Relaxed) {
        std::thread::sleep(Duration::from_millis(5));
    }
    println!("the fight is over");
}

fn main() {
    std::thread::spawn(fight);
    window::start(Game);
}
"#;
    let mut live = Live::start_in_window("live-thread-goes-on", GAME);
    // Until then the thread can still begin with the code of the edit.
    live.until_printed("the fight begins");
    assert_eq!(at_next_start(&mut live, ("the fight is over", "the fight ended")), ["fight"]);
    assert_eq!(at_next_start(&mut live, ("AtomicBool::new(false)", "AtomicBool::new(true)")), [""; 0]);
}

/// A function more in a trait: those behind it have other places in the table of
/// a `dyn` value. The game's own shape is asked by new code only. The old loop of
/// a thread would call the wrong one.
#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn a_trait_gets_a_function_while_a_thread_calls_another_one() {
    const SHAPES: &str = r#"
trait Shape {
    fn area(&self) -> u32;
}

struct Square {
    side: u32,
}

impl Shape for Square {
    fn area(&self) -> u32 {
        self.side * self.side
    }
}

struct Game {
    score: u32,
    shape: Box<dyn Shape>,
}

impl window::App for Game {
    fn frame(&mut self) {
        self.score += 1;
        println!("score = {} area {}", self.score, self.shape.area());
    }
}

fn watch(shape: &dyn Shape) {
    loop {
        assert!(shape.area() == 9);
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
}

fn main() {
    if WATCHES {
        std::thread::spawn(|| watch(&Square { side: 3 }));
    }
    window::start(Game { score: 0, shape: Box::new(Square { side: 2 }) });
}

const WATCHES: bool = false;
"#;
    const DECLARED: &str = "    fn area(&self) -> u32;";
    const WRITTEN: &str = "impl Shape for Square {\n";
    // Before the others, so that these get other places.
    let more = |name: &str| [format!("    fn {name}(&self) -> String;\n{DECLARED}"), format!("{WRITTEN}    fn {name}(&self) -> String {{\n        \"{name}\".to_string()\n    }}\n")];
    let mut live = Live::start_in_window("live-tables", SHAPES);
    let before: u32 = number_in(&live.until_printed("score ="));
    let [declared, written] = more("first");
    let news = live.edit_all(&[(DECLARED, &declared), (WRITTEN, &written), ("area {}\", self.score, self.shape.area()", "{} {}\", self.score, self.shape.first(), self.shape.area()")]);
    assert!(matches!(news, News::Changed { .. }), "{news:?}");
    let line: String = live.until_printed("first 4");
    assert!(number_in(&line) > before, "{line} after {before}");

    // `main` alone changes: it shows at the next start.
    live.edit("WATCHES: bool = false", "WATCHES: bool = true");
    live.until_changed();
    live.asks.send(Ask::StartAgain).unwrap();
    live.until_it_starts_again("score =", number_in(&line));
    while number_in(&live.until_printed("score =")) < 50 {}
    let [declared, written] = more("second");
    live.edit_all(&[(DECLARED, &declared), (WRITTEN, &written)]);
    let news = live.until(TIME_TO_CHANGE, |news| matches!(news, News::StartsAgain { .. }));
    assert!(matches!(&news, News::StartsAgain { why, .. } if why == "a thread holds a value of `dyn live_tables::Shape`, which changed"), "{news:?}");
    live.until_it_starts_again("score =", 50);
}
