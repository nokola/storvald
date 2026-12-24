//! How a test ended, and what that means.

use std::time::Duration;

use rinko_player::message::Panic;

use crate::project::{ShouldPanic, Test};

/// What came of a test.
#[derive(Clone, Debug, PartialEq)]
pub enum Outcome {
    Passed,
    Failed(Failure),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Failure {
    /// In words, where no panic says it.
    pub why: Option<String>,
    pub panic: Option<Panic>,
    /// All the test printed, with what the panic did.
    pub printed: String,
}

/// How a player's test ended.
#[derive(Clone, Debug, PartialEq)]
pub enum Ended {
    Returned { code: i32, panic: Option<Panic>, printed: String },
    /// Its program is gone with it. `None`: nobody knows the code.
    Crashed { code: Option<i32>, printed: String },
    RanTooLong { limit: Duration, printed: String },
}

impl Outcome {
    pub fn failed(why: String) -> Outcome {
        Outcome::Failed(Failure { why: Some(why), ..Failure::default() })
    }

    /// As cargo judges it, in its words.
    pub fn of(test: &Test, ended: Ended) -> Outcome {
        let (why, panic, printed): (Option<String>, Option<Panic>, String) = match ended {
            Ended::Crashed { code, printed } => (Some(crash_in_words(code)), None, printed),
            Ended::RanTooLong { limit, printed } => (Some(format!("it ran longer than {} s", limit.as_secs())), None, printed),
            Ended::Returned { code, panic, printed } => match (&test.should_panic, &panic) {
                (None, None) if code == 0 => return Outcome::Passed,
                (None, None) => (Some(format!("it returned an error (exit code {code})")), None, printed),
                (None, Some(_)) => (None, panic, printed),
                (Some(_), None) => (Some("test did not panic as expected".to_string()), None, printed),
                (Some(ShouldPanic { expected: Some(expected) }), Some(said)) if !said.message.contains(expected) => {
                    (Some(format!("panic did not contain expected string\n      panic message: {:?}\n expected substring: {expected:?}", said.message)), panic, printed)
                }
                (Some(_), Some(_)) => return Outcome::Passed,
            },
        };
        Outcome::Failed(Failure { why, panic, printed })
    }
}

fn crash_in_words(code: Option<i32>) -> String {
    match code.map(|code| code as u32) {
        Some(0xc000_00fd) => "it crashed: a function calls itself without end, or takes too much of the stack".to_string(),
        Some(small) if small < CRASH_CODES => format!("it ended its program{}", code_in_words(code)),
        _ => format!("it crashed{}", code_in_words(code)),
    }
}

/// Windows ends a program that crashes with a number as large as an address.
const CRASH_CODES: u32 = 0x4000_0000;

/// ` (exit code 3)`, to stand behind other words. `None`: nobody knows it.
pub fn code_in_words(code: Option<i32>) -> String {
    match code.map(|code| code as u32) {
        None => String::new(),
        Some(code) if code < CRASH_CODES => format!(" (exit code {code})"),
        Some(code) => format!(" (0x{code:08x})"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test(should_panic: Option<ShouldPanic>) -> Test {
        Test { program: 0, name: "adds".into(), function: "run app::adds".into(), place: None, ignored: None, should_panic }
    }

    fn returned(code: i32, message: Option<&str>) -> Ended {
        Ended::Returned { code, panic: message.map(|message| Panic { message: message.into(), ..Panic::default() }), printed: String::new() }
    }

    fn why(outcome: Outcome) -> Option<String> {
        let Outcome::Failed(failure) = outcome else { return None };
        Some(failure.why.unwrap_or_else(|| failure.panic.unwrap().message))
    }

    #[test]
    fn a_test_fails_as_it_does_with_cargo() {
        let usual: Test = test(None);
        assert_eq!(why(Outcome::of(&usual, returned(0, None))), None);
        assert_eq!(why(Outcome::of(&usual, returned(1, None))).unwrap(), "it returned an error (exit code 1)");
        assert_eq!(why(Outcome::of(&usual, returned(101, Some("no star")))).unwrap(), "no star");
        assert_eq!(why(Outcome::of(&usual, Ended::Crashed { code: Some(3), printed: String::new() })).unwrap(), "it ended its program (exit code 3)");
        assert_eq!(why(Outcome::of(&usual, Ended::Crashed { code: Some(0xc000_0005_u32 as i32), printed: String::new() })).unwrap(), "it crashed (0xc0000005)");

        let panics: Test = test(Some(ShouldPanic::default()));
        assert_eq!(why(Outcome::of(&panics, returned(101, Some("anything")))), None);
        assert_eq!(why(Outcome::of(&panics, returned(0, None))).unwrap(), "test did not panic as expected");

        let says: Test = test(Some(ShouldPanic { expected: Some("no star".into()) }));
        assert_eq!(why(Outcome::of(&says, returned(101, Some("there is no star")))), None);
        assert!(why(Outcome::of(&says, returned(101, Some("no moon")))).unwrap().contains("no moon"));
    }
}
