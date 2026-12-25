//! `rinko test --talk`: a project's tests, which run as it is saved.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::{Mistake, Panic};

/// What a session says.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum News {
    /// What opening the project is at: "reading your app's source".
    Step(String),
    /// Every test there is. Again when an edit made it another list. A number
    /// for a test is always its place in the last one.
    Tests(Vec<ShownTest>),
    /// All mistakes there are now. None: the last ones are gone. `is_held`: no
    /// test runs until they are.
    Mistakes {
        #[serde(rename = "all")]
        mistakes: Vec<Mistake>,
        is_held: bool,
    },
    /// These tests run now. What still ran of an earlier round does not end.
    Runs { tests: Vec<usize> },
    Tested { test: usize, outcome: Outcome, seconds: f32 },
    /// The round is over.
    Ran(Summary),
    /// Something went wrong that is no mistake in the source.
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShownTest {
    /// Which program it is in: `gogo-ui src/lib.rs`.
    pub program: String,
    /// `parse::tests::a_number`.
    pub name: String,
    pub place: Option<(PathBuf, u32)>,
    /// Why it runs only when it is asked for.
    pub ignored: Option<String>,
}

/// What came of a test.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Passed,
    Failed(Failure),
}

impl Outcome {
    /// Without a panic, and with nothing it printed.
    pub fn failed(why: String) -> Outcome {
        Outcome::Failed(Failure { why: Some(why), ..Failure::default() })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Failure {
    /// In words, where no panic says it.
    pub why: Option<String>,
    pub panic: Option<Panic>,
    /// All the test printed, with what the panic did.
    pub printed: String,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Summary {
    /// Of the tests that ran.
    pub passed: usize,
    pub failed: usize,
    /// Tests that failed in an earlier round and were not reached by this one.
    pub still_failing: usize,
    /// Tests that reach source that does not compile.
    pub broken: usize,
    pub ignored: usize,
    /// Tests that reach nothing that changed.
    pub left_alone: usize,
    /// How long Rinko took to read the edit and make its code, and then the
    /// tests.
    pub made_seconds: f32,
    pub ran_seconds: f32,
}

impl Summary {
    pub fn has_passed(&self) -> bool {
        self.failed + self.still_failing + self.broken == 0
    }
}

/// What a session can be told.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ask {
    /// An editor's text of a file, saved or not.
    SetText { file: PathBuf, text: String },
    RunAll,
    /// Runs these tests, whether anything changed for them or not.
    Run { tests: Vec<usize> },
    /// Ends the tests that run.
    Stop,
    Quit,
}
