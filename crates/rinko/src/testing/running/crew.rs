//! Tests of one program that share a player.

use std::cmp::Reverse;
use std::collections::{BTreeMap, VecDeque};
use std::mem;
use std::time::{Duration, Instant};

use rinko_player::message::{TestRun, ToPlayer};
use rinko_talk::Panic;
use rinko_talk::test::Outcome;

use super::{Planned, Program};
use crate::testing::outcome::{Ended, outcome_of};
use crate::testing::players::TestPlayer;
use crate::testing::spare::Taken;

/// How long a player may take to say what a test printed that ran too long.
const TIME_TO_TELL: Duration = Duration::from_secs(1);

/// A test by its place in `Program::tests`, and what came of it.
pub struct Over {
    pub test: usize,
    pub outcome: Outcome,
    pub took: Duration,
    /// Whether its program is gone with it.
    pub has_crashed: bool,
}

/// Its tests are places in `Program::tests`, which are their numbers for the
/// player too.
pub struct Crew {
    /// By its place in the round.
    pub program: usize,
    /// The number of the one it has, or that starts for it.
    pub player: Option<u32>,
    /// `None`: it has none, or that is not ready.
    ready: Option<TestPlayer>,
    /// For the first player.
    pub spare: Option<Taken>,
    /// Those that have not begun, in the order in which they do. The player has
    /// them all, once it is ready.
    waiting: VecDeque<usize>,
    running: BTreeMap<u32, Run>,
    /// How many still run that count as failed: they ran too long.
    overdue_count: usize,
    /// How many tests the player runs at once.
    at_once: usize,
    /// It has one test. What that prints goes straight out: it is there also
    /// when the test ends its program.
    is_alone: bool,
    /// Which crash of the round its test runs again for, by place.
    pub crash: Option<usize>,
    /// The tests that ran as the program ended, and its exit code.
    pub suspects: Option<(Vec<usize>, Option<i32>)>,
}

struct Run {
    started: Instant,
    /// How much the program had printed by then.
    printed_before: usize,
    /// When it has run too long.
    limit: Instant,
    /// Whether that is so, and the player is asked what it printed.
    is_overdue: bool,
}

impl Crew {
    pub fn of_all(program: usize, tests: &[Planned], spare: Option<Taken>) -> Crew {
        let mut in_order: Vec<usize> = (0..tests.len()).collect();
        in_order.sort_by_key(|at| Reverse(tests[*at].takes));
        Crew { spare, ..Crew::of(program, in_order.into()) }
    }

    /// For a test that runs again.
    pub fn alone(program: usize, test: usize, crash: usize) -> Crew {
        Crew { crash: Some(crash), ..Crew::of(program, [test].into()) }
    }

    fn of(program: usize, waiting: VecDeque<usize>) -> Crew {
        Crew { program, player: None, ready: None, spare: None, is_alone: waiting.len() == 1, waiting, running: BTreeMap::new(), overdue_count: 0, at_once: 0, crash: None, suspects: None }
    }

    pub fn is_over(&self) -> bool {
        self.left_count() == 0
    }

    pub fn is_ready(&self) -> bool {
        self.ready.is_some()
    }

    /// How many tests are not over.
    pub fn left_count(&self) -> usize {
        self.waiting.len() + self.running.len()
    }

    /// How long they take, about, one after the other.
    pub fn left_time(&self, program: &Program) -> Duration {
        self.waiting.iter().copied().chain(self.running.keys().map(|number| *number as usize)).map(|test| program.tests[test].takes).sum()
    }

    /// How long the longest takes that has not begun.
    pub fn longest(&self, program: &Program) -> Option<Duration> {
        self.waiting.front().map(|test| program.tests[*test].takes)
    }

    /// When the first of its tests has run too long.
    pub fn next_limit(&self) -> Option<Instant> {
        self.running.values().map(|run| run.limit).min()
    }

    /// Its player is ready, or did not start.
    pub fn take_player(&mut self, program: &Program, ready: Result<TestPlayer, String>) -> Vec<Over> {
        match ready {
            Ok(mut player) => {
                for number in &self.waiting {
                    let test = &program.tests[*number].test;
                    let keeps_prints: Option<String> = program.keeps_prints.clone().filter(|_| !self.is_alone);
                    player.send(&ToPlayer::Test(TestRun { number: *number as u32, name: test.function.clone(), thread: test.name.clone(), keeps_prints }));
                }
                self.ready = Some(player);
                Vec::new()
            }
            Err(why) => {
                self.leave_player();
                let failed = |test: usize| Over { test, outcome: Outcome::failed(format!("the test did not start: {why}")), took: Duration::ZERO, has_crashed: false };
                mem::take(&mut self.waiting).into_iter().map(failed).collect()
            }
        }
    }

    /// Has the player run so many tests at once from now on.
    pub fn run_at_once(&mut self, count: usize) {
        let count: usize = count + self.overdue_count;
        if let Some(player) = &mut self.ready && mem::replace(&mut self.at_once, count) != count {
            player.send(&ToPlayer::TestsAtOnce { count: count as u32 });
        }
    }

    pub fn take_start(&mut self, program: &Program, number: u32) {
        let (Some(player), Some(at)) = (&self.ready, self.waiting.iter().position(|test| *test == number as usize)) else { return };
        self.waiting.remove(at);
        let started: Instant = Instant::now();
        let printed_before: usize = if self.is_alone { 0 } else { player.printed_count() };
        self.running.insert(number, Run { started, printed_before, limit: started + program.tests[number as usize].limit, is_overdue: false });
    }

    /// `kept`: what the player kept of what it printed.
    pub fn take_end(&mut self, program: &Program, number: u32, code: i32, panic: Option<Panic>, kept: String, took: Duration) -> Vec<Over> {
        let Some(player) = &self.ready else { return Vec::new() };
        let Some(run) = self.running.remove(&number) else {
            // One that ran too long is over after all.
            self.overdue_count = self.overdue_count.saturating_sub(1);
            return Vec::new();
        };
        let mut outcome: Outcome = outcome_of(&program.tests[number as usize].test, Ended::Returned { code, panic, printed: String::new() });
        // Only then, because it can wait for the program.
        if let Outcome::Failed(failure) = &mut outcome {
            failure.printed = self.printed(kept, player.printed_until_end_of(number, run.printed_before));
        }
        self.over(Over { test: number as usize, outcome, took, has_crashed: false })
    }

    /// Has the test count as failed. It runs on beside the others, for nobody can
    /// end it alone: it ends with its player.
    pub fn end_overdue(&mut self, program: &Program, number: u32, kept: String) -> Vec<Over> {
        let (Some(player), Some(true)) = (&self.ready, self.running.get(&number).map(|run| run.is_overdue)) else { return Vec::new() };
        let Some(run) = self.running.remove(&number) else { return Vec::new() };
        self.overdue_count += 1;
        let printed: String = self.printed(kept, player.printed_since(run.printed_before));
        let Planned { test, limit, .. } = &program.tests[number as usize];
        let outcome: Outcome = outcome_of(test, Ended::RanTooLong { limit: *limit, printed });
        self.over(Over { test: number as usize, outcome, took: run.started.elapsed(), has_crashed: false })
    }

    pub fn look_at_limits(&mut self, program: &Program) -> Vec<Over> {
        let now: Instant = Instant::now();
        let overdue: Vec<u32> = self.running.iter().filter(|(_, run)| run.limit <= now).map(|(number, _)| *number).collect();
        let mut over: Vec<Over> = Vec::new();
        for number in overdue {
            let (Some(player), Some(run)) = (&mut self.ready, self.running.get_mut(&number)) else { break };
            if mem::replace(&mut run.is_overdue, true) {
                over.extend(self.end_overdue(program, number, String::new()));
                continue;
            }
            run.limit = now + TIME_TO_TELL;
            player.send(&ToPlayer::TellPrinted { number });
        }
        over
    }

    /// Its program is gone. `code`: with this exit code.
    pub fn take_crash(&mut self, program: &Program, code: Option<i32>) -> Vec<Over> {
        let mut running: Vec<(usize, Duration)> = mem::take(&mut self.running).into_iter().map(|(number, run)| (number as usize, run.started.elapsed())).collect();
        if running.is_empty() {
            // The program had no time to say which has begun.
            running.extend(self.waiting.pop_front().map(|test| (test, Duration::ZERO)));
        }
        let printed: Option<String> = self.ready.take().map(|player| player.printed_to_the_end());
        self.leave_player();
        match running[..] {
            [(test, took)] if self.is_alone => {
                let ended = Ended::Crashed { code, printed: printed.unwrap_or_default() };
                self.over(Over { test, outcome: outcome_of(&program.tests[test].test, ended), took, has_crashed: true })
            }
            [] => Vec::new(),
            _ => {
                self.suspects = Some((running.into_iter().map(|(test, _)| test).collect(), code));
                Vec::new()
            }
        }
    }

    fn over(&mut self, over: Over) -> Vec<Over> {
        if self.is_over() {
            self.leave_player();
        }
        vec![over]
    }

    /// What a test printed. `around`: what its program printed meanwhile.
    fn printed(&self, kept: String, around: String) -> String {
        match () {
            () if self.is_alone => around,
            () if around.trim().is_empty() => kept,
            () => format!("{kept}\nPrinted by its program meanwhile, perhaps for another test:\n{around}"),
        }
    }

    fn leave_player(&mut self) {
        (self.player, self.ready, self.overdue_count, self.at_once) = (None, None, 0, 0);
    }
}
