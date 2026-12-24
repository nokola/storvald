//! Small functions are copied into those that call them. An edit of one still
//! shows at the next call.

use super::{Live, TIME_TO_CHANGE, number_in};
use rinko::session::News;

/// `turn` is called once a round and has the others copied in. `main` never
/// ends, so it must have none of them.
const ROUNDS: &str = r#"
struct Ball {
    at: i32,
    speed: i32,
}

impl Ball {
    fn moved(&self) -> i32 {
        self.at + self.speed
    }
}

fn bounced(at: i32) -> i32 {
    at.rem_euclid(1000)
}

fn turn(balls: &mut Vec<Ball>) {
    for ball in balls.iter_mut() {
        ball.at = bounced(ball.moved());
    }
}

fn show(balls: &[Ball]) {
    println!("speed = {}", balls[0].speed);
    println!("at = {}", balls[0].at);
}

fn main() {
    let mut balls = vec![Ball { at: 0, speed: 1 }, Ball { at: 5, speed: 2 }];
    loop {
        turn(&mut balls);
        show(&balls);
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
}
"#;

#[test]
fn an_edit_of_a_copied_function_shows_in_all_that_have_it() {
    let mut live = Live::start("live-copied", ROUNDS);
    live.until_printed("at =");

    // It is copied into `turn`, which starts anew each round.
    live.edit("    at.rem_euclid(1000)", "    at.rem_euclid(1000) + 5000");
    live.until_changed();
    live.until_printed("at = 5");

    // One that is copied into another one that is copied.
    live.edit("        self.at + self.speed", "        self.speed + 7");
    live.until_changed();
    live.until_printed("at = 5008");

    // `main` is still in its loop from before the first edit.
    live.edit("println!(\"speed = {}\", balls[0].speed);", "println!(\"velocity = {}\", balls[0].speed);");
    live.until_printed("velocity = 1");
}

#[test]
fn a_mistake_in_a_copied_function_leaves_the_old_one_running() {
    let mut live = Live::start("live-copied-mistake", ROUNDS);
    live.until_printed("at =");
    live.edit("    at.rem_euclid(1000)", "    at.rem_euclid(1000).no_such()");
    let News::Mistakes { mistakes, .. } = live.until(TIME_TO_CHANGE, |news| matches!(news, News::Mistakes { mistakes, .. } if !mistakes.is_empty())) else { unreachable!() };
    assert_eq!(mistakes.len(), 1, "{mistakes:?}");
    assert!(mistakes[0].text.contains("no_such") || mistakes[0].text.contains("does not have"), "{mistakes:?}");

    // `turn` goes on as it was: the ball moves.
    let first: u32 = number_in(&live.until_printed("at ="));
    let second: u32 = number_in(&live.until_printed("at ="));
    assert_ne!(first, second);

    live.edit(".no_such()", " + 5000");
    live.until_printed("at = 5");
}

#[test]
fn a_panic_names_the_copied_functions_too() {
    let mut live = Live::start("live-copied-panic", ROUNDS);
    live.until_printed("at =");
    live.edit("    at.rem_euclid(1000)", "    let list = [1, 2, 3];\n    list[at as usize + 3]");
    let News::Panicked(panic) = live.until(TIME_TO_CHANGE, |news| matches!(news, News::Panicked(_))) else { unreachable!() };
    let calls: Vec<(&str, u32)> = panic.calls.iter().filter_map(|(name, _, line)| Some((name.strip_prefix("live_copied_panic::")?, *line))).collect();
    // The line of the panic, then those of the calls. `main` runs since before
    // the edit, which moved it down by one: it is made of the lines from then.
    assert_eq!(calls, [("bounced", 15), ("turn", 20), ("main", 32)], "{panic:?}");
    assert_eq!(panic.line, 15, "{panic:?}");
}

/// Red when a panic names a line from before others came above it.
#[test]
fn a_panic_names_the_lines_of_now() {
    let program: String = ROUNDS.replace("bounced(ball.moved())", "checked(bounced(ball.moved()))").replace("fn main() {", "#[inline(never)]\nfn checked(at: i32) -> i32 {\n    assert!(at < 3000, \"too far\");\n    at\n}\n\nfn main() {");
    let edits: [(&str, &str); 2] = [
        ("    println!(\"speed = {}\", balls[0].speed);", "    let speed = balls[0].speed;\n\n    println!(\"velocity = {}\", speed);"),
        ("    at.rem_euclid(1000)", "    at.rem_euclid(1000) + 5000"),
    ];
    let mut live = Live::start("live-panic-lines", &program);
    live.until_printed("at =");
    // Two more lines above `checked`, which stays as it is.
    live.edit(edits[0].0, edits[0].1);
    live.until_printed("velocity = 1");
    live.edit(edits[1].0, edits[1].1);
    let News::Panicked(panic) = live.until(TIME_TO_CHANGE, |news| matches!(news, News::Panicked(_))) else { unreachable!() };
    let now: String = edits.iter().fold(program, |text, (old, new)| text.replace(old, new));
    let line_of = |part: &str| now[..now.find(part).unwrap()].matches('\n').count() as u32 + 1;
    let calls: Vec<(&str, u32)> = panic.calls.iter().filter_map(|(name, _, line)| Some((name.strip_prefix("live_panic_lines::")?, *line))).collect();
    assert_eq!(calls, [("checked", line_of("assert!(")), ("turn", line_of("ball.at = checked")), ("main", line_of("turn(&mut balls);"))], "{panic:?}");
    assert_eq!(panic.line, line_of("assert!("), "{panic:?}");
}
