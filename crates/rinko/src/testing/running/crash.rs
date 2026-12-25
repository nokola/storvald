//! Finds out which test ended a program, when several ran there at once.

use std::mem;

use rinko_talk::test::Outcome;

use super::crew::Over;
use crate::testing::outcome::code_in_words;

/// The tests that ran as their program crashed. Each runs again in a player of
/// its own.
pub struct Crash {
    code: Option<i32>,
    /// `parse::a, parse::b`.
    names: String,
    /// How many of them still run.
    left: usize,
    /// What came of the others, until one crashes again.
    alone: Vec<Over>,
    is_found: bool,
}

impl Crash {
    /// `names`: those of the tests. `code`: what the program ended with.
    pub fn new(names: &[&str], code: Option<i32>) -> Crash {
        Crash { code, names: names.join(", "), left: names.len(), alone: Vec::new(), is_found: false }
    }

    /// Takes what came of some of them. Returns those whose outcome nothing
    /// changes any more.
    pub fn settled(&mut self, over: Vec<Over>) -> Vec<Over> {
        self.left -= over.len();
        self.is_found |= over.iter().any(|over| over.has_crashed);
        self.alone.extend(over);
        if !self.is_found && self.left > 0 {
            return Vec::new();
        }
        let mut settled: Vec<Over> = mem::take(&mut self.alone);
        if !self.is_found {
            // Cargo has none of them pass then, and it is right: together they
            // do something wrong.
            let passed = settled.iter_mut().filter(|over| over.outcome == Outcome::Passed);
            passed.for_each(|over| over.outcome = Outcome::failed(format!("the program ended{} as these tests ran at once: {}. Alone, this test passes", code_in_words(self.code), self.names)));
        }
        settled
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn over(test: usize, has_crashed: bool) -> Over {
        let outcome: Outcome = if has_crashed { Outcome::failed("it crashed".to_string()) } else { Outcome::Passed };
        Over { test, outcome, took: Duration::ZERO, has_crashed }
    }

    /// What is told of, after each test that is over.
    fn told(crashed: [bool; 3]) -> Vec<Vec<(usize, Outcome)>> {
        let mut crash: Crash = Crash::new(&["a", "b", "c"], Some(5));
        crashed.into_iter().enumerate().map(|(test, crashed)| crash.settled(vec![over(test, crashed)]).into_iter().map(|over| (over.test, over.outcome)).collect()).collect()
    }

    #[test]
    fn a_crash_is_that_of_the_test_which_crashes_alone() {
        let crashed: Outcome = Outcome::failed("it crashed".to_string());
        assert_eq!(told([false, true, false]), [vec![], vec![(0, Outcome::Passed), (1, crashed)], vec![(2, Outcome::Passed)]]);
        let together: Outcome = Outcome::failed("the program ended (exit code 5) as these tests ran at once: a, b, c. Alone, this test passes".to_string());
        assert_eq!(told([false, false, false]), [vec![], vec![], vec![(0, together.clone()), (1, together.clone()), (2, together)]]);
    }
}
