//! The tests of a project whose program runs live (`live_run`): a Rinko of
//! their own runs them once, then after each save those that reach what
//! changed.
//!
//! ```text
//!   Storvald                                    rinko test --talk <folder>
//!   LiveTests  -- "run_all", {"run":…} ----->   runs them
//!     Known    <-- {"tested":{…}} -----------   says how each ended, a line each
//! ```
//!
//! Needed as a second Rinko, because tests are other code than the program:
//! `cfg(test)`, the dev-dependencies and their features. It takes as much
//! memory again, so it runs only while the person has the list of the tests
//! open (`live_tests_page`).

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use serde::Deserialize;
use serde_json::json;
use turbodot::Waker;

use crate::claude_code::{ProgramStart, as_on_disk, left_out_of, own_variables};
use crate::live_program::LiveProgram;
use crate::live_run::{BUILDS_THE_CRATES, Mistake, Panic, step_in_words};
use crate::own_build::{at_low_priority, end_behind, path_with_rust};
use crate::rinko_talk::{Heard, Pipes, Talk};

/// How many lines of what a failed test printed are kept, the last ones: a
/// panic is at the end.
const PRINTED_KEPT: usize = 40;

/// How many of the last words of a Rinko that failed are kept.
const LAST_WORDS_KEPT: usize = 8;

/// A line `rinko test --talk` says (`rinko/src/testing/talk.rs`).
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum News {
    Step(String),
    Tests(Vec<Told>),
    Mistakes { all: Vec<Mistake>, is_held: bool },
    Runs { tests: Vec<usize> },
    Tested(Tested),
    Ran { broken: usize },
    Failed(String),
}

/// A test, as Rinko tells of it.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Told {
    /// Which program it is in: `moon src/lib.rs`.
    pub program: String,
    /// `sky::tests::a_star`.
    pub name: String,
    pub file: Option<PathBuf>,
    pub line: Option<u32>,
    /// Why it runs only when it is asked for.
    pub ignored: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Tested {
    test: usize,
    has_passed: bool,
    seconds: f32,
    #[serde(default)]
    why: Option<String>,
    #[serde(default)]
    panic: Option<Panic>,
    #[serde(default)]
    printed: String,
}

/// A test, and how it ended last.
#[derive(Clone, Debug, PartialEq)]
pub struct Test {
    pub told: Told,
    /// `None`: it has not run yet.
    pub ended: Option<Ended>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Ended {
    Passed { seconds: f32 },
    /// `words`: what it printed at its end, its panic with it, and why it
    /// failed where no panic says it. `place`: that of the panic.
    Failed { words: String, place: Option<(PathBuf, u32)> },
}

impl Test {
    /// Its own name, without the modules it is in.
    pub fn name(&self) -> &str {
        self.told.name.rsplit("::").next().unwrap_or_default()
    }

    pub fn has_failed(&self) -> bool {
        matches!(self.ended, Some(Ended::Failed { .. }))
    }
}

/// What is known of the tests by what Rinko said.
#[derive(Clone, Debug, Default)]
pub struct Known {
    /// What Rinko is at while it opens the project, in its words. `None`: it
    /// has it open.
    pub step: Option<String>,
    /// All there are, those that ended before with how they did.
    pub tests: Vec<Test>,
    /// Rinko has said which there are.
    has_list: bool,
    /// The tests that run now or ran last, by their place in `tests`.
    pub round: Vec<usize>,
    /// How many of `round` have ended.
    pub ended_count: usize,
    pub is_running: bool,
    /// How many tests reach source that does not compile.
    pub broken_count: usize,
    /// Every mistake there is now, in the tests and in what they reach.
    pub mistakes: Vec<Mistake>,
    /// No test runs until they are gone.
    pub is_held: bool,
    /// What went wrong and is no mistake in Rust.
    pub trouble: Option<String>,
    last_words: VecDeque<String>,
    /// Rinko has ended.
    pub is_over: bool,
    pub version: u64,
}

impl Heard for Known {
    fn version_mut(&mut self) -> &mut u64 {
        &mut self.version
    }

    fn take(&mut self, line: &str) {
        let Ok(news) = serde_json::from_str::<News>(line) else { return };
        match news {
            News::Step(step) => (self.step, self.trouble, self.is_running) = (Some(step), None, false),
            News::Tests(told) => self.take_list(told),
            News::Mistakes { all, is_held } => (self.mistakes, self.is_held, self.step) = (all, is_held, None),
            News::Runs { tests } => (self.round, self.ended_count, self.is_running, self.step) = (tests, 0, true, None),
            News::Tested(tested) => self.take_end(tested),
            News::Ran { broken } => {
                if !self.is_running {
                    // It ran none.
                    self.round.clear();
                }
                (self.broken_count, self.is_running, self.trouble, self.step) = (broken, false, None, None);
            }
            News::Failed(why) => self.trouble = Some(why),
        }
    }

    fn keep_line(&mut self, line: String) {
        if self.last_words.len() == LAST_WORDS_KEPT {
            self.last_words.pop_front();
        }
        self.last_words.push_back(line);
    }

    fn end(&mut self) {
        (self.is_over, self.is_running, self.step) = (true, false, None);
        let words: Vec<String> = self.last_words.drain(..).collect();
        if self.trouble.is_none() && !words.is_empty() {
            self.trouble = Some(words.join("\n"));
        }
    }
}

impl Known {
    /// Takes in a new list of the tests: one that was there before stays as it
    /// ended.
    fn take_list(&mut self, told: Vec<Told>) {
        let mut before: Vec<Test> = std::mem::take(&mut self.tests);
        let mut ended_before = |told: &Told| {
            let at: usize = before.iter().position(|test| (&test.told.program, &test.told.name) == (&told.program, &told.name))?;
            // The lists are nearly the same: the next one is likely there too.
            before.swap_remove(at).ended
        };
        self.tests = told.into_iter().map(|told| Test { ended: ended_before(&told), told }).collect();
        (self.has_list, self.round, self.ended_count, self.step) = (true, Vec::new(), 0, None);
    }

    fn take_end(&mut self, tested: Tested) {
        let Tested { test, has_passed, seconds, why, panic, printed } = tested;
        let Some(test) = self.tests.get_mut(test) else { return };
        self.ended_count += 1;
        test.ended = Some(match has_passed {
            true => Ended::Passed { seconds },
            false => Ended::Failed { words: words_of(&printed, why.as_deref()), place: panic.map(|panic| (panic.file, panic.line)) },
        });
    }

    pub fn failed_count(&self) -> usize {
        self.tests.iter().filter(|test| test.has_failed()).count()
    }

    /// How the tests stand, in a few words.
    pub fn in_words(&self) -> String {
        if self.is_over {
            return "Tests stopped".to_string();
        }
        if let Some(step) = &self.step {
            return if step == BUILDS_THE_CRATES { "Building the crates your tests use…".to_string() } else { step_in_words(step) };
        }
        if self.is_running {
            return format!("{} of {} tests done", self.ended_count, self.round.len());
        }
        if self.is_held {
            return "Tests will run once you fix this".to_string();
        }
        if !self.has_list {
            return "Starting tests…".to_string();
        }
        if self.tests.is_empty() {
            return "No tests yet".to_string();
        }
        let failed: usize = self.failed_count();
        let passed: usize = self.tests.iter().filter(|test| matches!(test.ended, Some(Ended::Passed { .. }))).count();
        let counts = [(failed, "failed"), (self.broken_count, if self.broken_count == 1 { "doesn't compile" } else { "don't compile" }), (passed, "passed")];
        let parts: Vec<String> = counts.iter().filter(|(count, _)| *count > 0).map(|(count, what)| format!("{count} {what}")).collect();
        if parts.is_empty() { "No test has run yet".to_string() } else { parts.join(", ") }
    }
}

/// What a failed test shows: its last lines, then why it failed where no panic
/// says it.
fn words_of(printed: &str, why: Option<&str>) -> String {
    // Rust's advice how to see the calls: nothing a person can do here.
    let lines: Vec<&str> = printed.trim().lines().filter(|line| !line.starts_with("note: run with `RUST_BACKTRACE=1`")).collect();
    let last: &[&str] = &lines[lines.len().saturating_sub(PRINTED_KEPT)..];
    last.iter().copied().chain(why).collect::<Vec<&str>>().join("\n")
}

/// The process of a Rinko, from its start on a thread to its end.
///
/// Needed because a start takes up to seconds on a PC that has much to do, and
/// the window would stand still.
#[derive(Default)]
struct RinkoProcess(Mutex<HowFar>);

#[derive(Default)]
enum HowFar {
    #[default]
    Starts,
    Runs(Child),
    /// It is not wanted any more: one that has not started yet doesn't.
    IsOver,
}

impl RinkoProcess {
    fn how_far(&self) -> MutexGuard<'_, HowFar> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Starts `command` on a thread, and has `talk` hear it.
    fn start(mut command: Command, talk: Arc<Talk<Known>>) -> Arc<RinkoProcess> {
        let process: Arc<RinkoProcess> = Arc::default();
        let of_thread: Arc<RinkoProcess> = process.clone();
        std::thread::spawn(move || {
            let mut how_far: MutexGuard<'_, HowFar> = of_thread.how_far();
            if matches!(*how_far, HowFar::IsOver) {
                return;
            }
            let started = command.spawn().and_then(|mut rinko| {
                let pipes = Pipes { stdin: rinko.stdin.take(), stdout: rinko.stdout.take(), stderr: rinko.stderr.take() };
                *how_far = HowFar::Runs(rinko);
                talk.go_on_with(pipes)
            });
            if let Err(why) = started {
                talk.tell(|known| (known.is_over, known.trouble) = (true, Some(why.to_string())));
            }
        });
        process
    }

    /// Ends it, and waits for nothing: neither its start nor its end.
    fn end(self: Arc<RinkoProcess>) {
        let end = |how_far: &mut HowFar| if let HowFar::Runs(rinko) = std::mem::replace(how_far, HowFar::IsOver) { end_behind(rinko) };
        // One that is locked is being started.
        if let Ok(mut how_far) = self.0.try_lock() {
            return end(&mut how_far);
        }
        std::thread::spawn(move || end(&mut self.how_far()));
    }
}

/// The tests of a project while its program runs live. Dropped, they end.
pub struct LiveTests {
    talk: Arc<Talk<Known>>,
    /// `None`: they wait for a Rinko (`start_with`).
    rinko: Option<Arc<RinkoProcess>>,
    waker: Waker,
}

impl LiveTests {
    /// Tests that wait for their Rinko. `waker` wakes the window when there is
    /// something new to show.
    pub fn new(waker: Waker) -> LiveTests {
        LiveTests { talk: Talk::waiting(0, waker.clone()), rinko: None, waker }
    }

    /// Runs the tests of the package that `program` is of with the Rinko in the
    /// file `rinko`, unless they run.
    pub fn start_with(&mut self, rinko: &Path, program: &LiveProgram) {
        if self.rinko.is_some() && !self.known().is_over {
            return;
        }
        self.end();
        let folder: PathBuf = as_on_disk(&program.folder);
        let args: Vec<String> = ["test", "--talk", &folder.display().to_string()].map(str::to_string).to_vec();
        let mut command: Command = ProgramStart { program: rinko.to_path_buf(), args, folder, left_out: left_out_of(own_variables()) }.command();
        command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
        // The program that runs comes first, a game above all.
        at_low_priority(&mut command);
        if let Some(path) = path_with_rust() {
            command.env("PATH", path);
        }
        let version: u64 = self.known().version;
        self.talk = Talk::waiting(version, self.waker.clone());
        self.rinko = Some(RinkoProcess::start(command, self.talk.clone()));
    }

    pub fn known(&self) -> MutexGuard<'_, Known> {
        self.talk.said()
    }

    /// Runs every test that is not ignored.
    pub fn run_all(&self) {
        self.talk.ask(&json!("run_all"));
    }

    /// Runs this one, ignored or not, by its place in `Known::tests`.
    pub fn run(&self, test: usize) {
        self.talk.ask(&json!({ "run": { "tests": [test] } }));
    }

    fn end(&mut self) {
        self.talk.close();
        if let Some(rinko) = self.rinko.take() {
            rinko.end();
        }
    }
}

impl Drop for LiveTests {
    fn drop(&mut self) {
        self.end();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = r#"{"tests":[{"program":"moon src/lib.rs","name":"sky::tests::a_star","file":"C:\\moon\\src\\sky.rs","line":12,"ignored":null},{"program":"moon src/lib.rs","name":"sky::tests::all_stars","file":"C:\\moon\\src\\sky.rs","line":20,"ignored":"slow"},{"program":"moon tests/land.rs","name":"it_lands","file":null,"line":null,"ignored":null}]}"#;
    const FAILS: &str = r#"{"tested":{"test":0,"has_passed":false,"seconds":0.004,"why":null,"panic":{"message":"3 stars","file":"src/sky.rs","line":14,"calls":[]},"printed":"counts\n\nthread 'sky::tests::a_star' panicked at src/sky.rs:14:9:\n3 stars\nnote: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n"}}"#;
    const RAN: &str = r#"{"ran":{"passed":1,"failed":1,"still_failing":0,"broken":0,"ignored":1,"left_alone":0,"made_seconds":2.5,"ran_seconds":0.1}}"#;

    fn known(lines: &[&str]) -> Known {
        let mut known = Known::default();
        lines.iter().for_each(|line| known.take(line));
        known
    }

    /// Every line `rinko/src/testing/talk.rs` writes.
    #[test]
    fn a_round_is_followed_from_its_start_to_its_end() {
        let mut now: Known = known(&[]);
        let mut says: Vec<String> = vec![now.in_words()];
        for line in [r#"{"step":"building the crates your app uses"}"#, r#"{"step":"reading your app's source"}"#, LIST, r#"{"runs":{"tests":[0,2]}}"#, FAILS, r#"{"tested":{"test":2,"has_passed":true,"seconds":0.25}}"#, RAN] {
            now.take(line);
            says.push(now.in_words());
        }
        assert_eq!(says, ["Starting tests…", "Building the crates your tests use…", "Reading your app's source…", "No test has run yet", "0 of 2 tests done", "1 of 2 tests done", "2 of 2 tests done", "1 failed, 1 passed"]);
        assert_eq!(now.tests.iter().map(Test::name).collect::<Vec<&str>>(), ["a_star", "all_stars", "it_lands"]);
        assert_eq!(now.tests[0].ended, Some(Ended::Failed { words: "counts\n\nthread 'sky::tests::a_star' panicked at src/sky.rs:14:9:\n3 stars".to_string(), place: Some(("src/sky.rs".into(), 14)) }));
        assert_eq!((&now.tests[1].ended, &now.tests[2].ended), (&None, &Some(Ended::Passed { seconds: 0.25 })));
    }

    /// Red when a test that a new list has too is taken for one that never ran,
    /// or one with the same name in another program is.
    #[test]
    fn a_new_list_keeps_how_each_test_ended() {
        let two = r#"{"tests":[{"program":"moon tests/land.rs","name":"sky::tests::a_star","file":null,"line":null,"ignored":null},{"program":"moon src/lib.rs","name":"sky::tests::a_star","file":null,"line":null,"ignored":null}]}"#;
        let now: Known = known(&[LIST, r#"{"runs":{"tests":[0]}}"#, FAILS, RAN, two]);
        assert_eq!(now.tests.iter().map(Test::has_failed).collect::<Vec<bool>>(), [false, true]);
        assert!(now.round.is_empty(), "its numbers are of the list before");
    }

    #[test]
    fn what_stands_in_the_way_is_said() {
        assert_eq!(known(&[r#"{"tests":[]}"#, RAN]).in_words(), "No tests yet");
        let mistake = r#"{"file":"src/sky.rs","line":3,"column":1,"text":"no `star`","function":null,"is_limit":false}"#;
        let held: Known = known(&[LIST, &format!(r#"{{"mistakes":{{"is_held":true,"all":[{mistake}]}}}}"#)]);
        assert_eq!((held.in_words().as_str(), held.mistakes.len()), ("Tests will run once you fix this", 1));
        let broken: Known = known(&[LIST, r#"{"ran":{"passed":0,"failed":0,"still_failing":0,"broken":2,"ignored":1,"left_alone":0,"made_seconds":0.1,"ran_seconds":0.0}}"#]);
        assert_eq!(broken.in_words(), "2 don't compile");
        let mut gone: Known = known(&[r#"{"step":"checking which crates your app uses"}"#]);
        gone.keep_line("error: no `Cargo.toml`".to_string());
        gone.end();
        assert_eq!((gone.in_words().as_str(), gone.trouble.as_deref()), ("Tests stopped", Some("error: no `Cargo.toml`")));
    }

    #[test]
    fn a_long_output_is_cut_at_its_start() {
        let printed: String = (0..100).map(|line| format!("line {line}\n")).collect();
        let words: String = words_of(&printed, Some("it ran longer than 60 s"));
        assert_eq!((words.lines().next(), words.lines().count(), words.lines().last()), (Some("line 60"), PRINTED_KEPT + 1, Some("it ran longer than 60 s")));
    }

    /// Red when the window stands still until a Rinko has started, only to end
    /// it.
    #[test]
    fn a_rinko_that_is_being_started_is_ended_without_a_wait() {
        let rinko: Arc<RinkoProcess> = Arc::default();
        let starting = rinko.how_far();
        rinko.clone().end();
        drop(starting);
        while !matches!(*rinko.how_far(), HowFar::IsOver) {
            std::thread::yield_now();
        }
    }
}
