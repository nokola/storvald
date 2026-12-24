//! What a session with tests says to a person in a terminal.

use std::sync::Mutex;

use super::{Failure, News, Outcome, ShownTest, Summary};
use crate::shown;

/// Prints the news. `tests`: the last list of them, which this keeps.
pub fn show(news: News, tests: &Mutex<Vec<ShownTest>>) {
    match news {
        News::Step(step) => eprintln!("rinko {step}"),
        News::Tests(list) => *tests.lock().unwrap() = list,
        News::Mistakes { mistakes, is_held } => {
            mistakes.iter().for_each(shown::mistake);
            match (mistakes.is_empty(), is_held) {
                (true, _) => eprintln!("rinko: no mistakes any more"),
                (false, true) => eprintln!("rinko runs no tests until this is fixed"),
                (false, false) => {}
            }
        }
        News::Runs { tests } => println!("\nrunning {}", counted(tests.len(), "test")),
        News::Tested { outcome: Outcome::Passed, .. } => {}
        News::Tested { test, outcome: Outcome::Failed(failure), .. } => {
            if let Some(test) = tests.lock().unwrap().get(test) {
                println!("{}", in_words(test, &failure));
            }
        }
        News::Ran(summary) => println!("{}", counts(&summary)),
        News::Failed(why) => eprintln!("rinko: {why}"),
    }
}

fn counted(count: usize, what: &str) -> String {
    format!("{count} {what}{}", if count == 1 { "" } else { "s" })
}

/// Which test failed, then all it printed: a panic says its file and line
/// there.
fn in_words(test: &ShownTest, failure: &Failure) -> String {
    let mut lines: Vec<String> = vec![format!("FAILED {} {}", test.program, test.name)];
    lines.extend(failure.printed.trim_end().lines().skip_while(|line| line.is_empty()).map(|line| format!("    {line}")));
    if let Some(why) = &failure.why {
        lines.extend(why.lines().map(|line| format!("    {line}")));
    }
    lines.join("\n")
}

/// `107 passed, 1 failed, 2 ignored in 0.41 s`
fn counts(summary: &Summary) -> String {
    let Summary { passed, failed, still_failing, broken, ignored, left_alone, made_seconds, ran_seconds } = summary;
    let mut parts: Vec<String> = vec![format!("{passed} passed")];
    let more = [(failed, "failed"), (still_failing, "still failing"), (broken, "don't compile"), (ignored, "ignored"), (left_alone, "not reached by the change")];
    parts.extend(more.into_iter().filter(|(count, _)| **count > 0).map(|(count, what)| format!("{count} {what}")));
    format!("{} (code in {}, tests in {})", parts.join(", "), time(*made_seconds), time(*ran_seconds))
}

fn time(seconds: f32) -> String {
    match seconds < 1.0 {
        true => format!("{:.0} ms", seconds * 1000.0),
        false => format!("{seconds:.1} s"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_shows_what_the_test_printed() {
        let test = ShownTest { program: "app src/lib.rs".into(), name: "adds".into(), place: None, ignored: None };
        let failure = Failure { why: Some("test did not panic as expected".into()), panic: None, printed: "\nhello\n  world\n".into() };
        assert_eq!(in_words(&test, &failure), "FAILED app src/lib.rs adds\n    hello\n      world\n    test did not panic as expected");
    }

    #[test]
    fn only_what_there_is_gets_counted() {
        let all = Summary { passed: 107, made_seconds: 2.04, ran_seconds: 0.41, ..Summary::default() };
        assert_eq!(counts(&all), "107 passed (code in 2.0 s, tests in 410 ms)");
        let few = Summary { failed: 1, left_alone: 107, made_seconds: 0.012, ran_seconds: 0.003, ..Summary::default() };
        assert_eq!(counts(&few), "0 passed, 1 failed, 107 not reached by the change (code in 12 ms, tests in 3 ms)");
    }
}
