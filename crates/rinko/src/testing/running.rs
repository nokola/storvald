//! Runs a round of tests: each program's tests in one player, several at once,
//! as cargo does. All programs share the computer's cores.
//!
//! Each round has other players, for a test may count on a static nobody has
//! touched.

mod crash;
mod crew;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, OnceLock};
use std::thread::{JoinHandle, Scope};
use std::time::{Duration, Instant};

use rinko_player::message::FromPlayer;
use rinko_talk::test::Outcome;

use super::players::{NewPlayer, Place, TestPlayer, frames_of};
use super::spare::Taken;
use crate::player::{Frame, Said, panic_of};
use crate::project::{Test, TestCode};
use crash::Crash;
use crew::{Crew, Over};

/// How long a test runs that nobody has seen run, about.
const USUAL_TEST: Duration = Duration::from_secs(1);

/// The tests of one program that run in a round.
pub struct ProgramRun {
    pub place: Place,
    pub code: TestCode,
    pub tests: Vec<Planned>,
    /// See `TestRun::keeps_prints`.
    pub keeps_prints: Option<String>,
    pub spare: Option<Taken>,
}

pub struct Planned {
    /// Its place in the project's list.
    pub at: usize,
    pub test: Test,
    /// How long it ran the last time. `None`: nobody has seen it run.
    pub took: Option<Duration>,
    /// It failed the last time it ran, or is written in a file that was saved for
    /// this round.
    pub comes_first: bool,
    /// After this time it counts as failed.
    pub limit: Duration,
}

impl Planned {
    /// How long it runs, about.
    fn takes(&self) -> Duration {
        self.took.unwrap_or(USUAL_TEST)
    }

    /// Those with the least begin first: the ones that failed or stand beside the
    /// code that was saved, then the short ones.
    ///
    /// Needed because a person waits for the test they are fixing, or for the first
    /// that fails, and most tests take a moment.
    fn rank(&self) -> (bool, Duration) {
        (!self.comes_first, self.took.unwrap_or_default())
    }
}

/// A round of tests on its way.
pub struct Running {
    events: Sender<Event>,
    is_cancelled: Arc<AtomicBool>,
    thread: JoinHandle<()>,
}

/// `player`: its number. The round counts them as they start.
enum Event {
    /// It has all code, or did not start.
    Ready { player: u32, ready: Result<TestPlayer, String> },
    Said { player: u32, said: Said },
    Cancel,
}

struct Program {
    place: Place,
    code: TestCode,
    /// The messages with all of it, written once for all of its players.
    frames: OnceLock<Vec<Frame>>,
    tests: Vec<Planned>,
    keeps_prints: Option<String>,
}

type OnTested<'a> = &'a dyn Fn(usize, Outcome, Duration);

impl Running {
    /// `at_once`: so many tests run at the same time. `on_tested` runs on
    /// another thread: a test by its place in the project's list, how it ended,
    /// and how long it took.
    pub fn start(programs: Vec<ProgramRun>, at_once: usize, on_tested: impl Fn(usize, Outcome, Duration) + Send + 'static) -> Running {
        let (events, heard) = mpsc::channel();
        let is_cancelled: Arc<AtomicBool> = Arc::default();
        let (from_players, is_over): (Sender<Event>, Arc<AtomicBool>) = (events.clone(), is_cancelled.clone());
        let thread = std::thread::spawn(move || {
            let mut crews: Vec<Crew> = Vec::new();
            let in_parts = |(at, run): (usize, ProgramRun)| {
                let ProgramRun { place, code, tests, keeps_prints, spare } = run;
                crews.push(Crew::of_all(at, &tests, spare));
                Program { place, code, frames: OnceLock::new(), tests, keeps_prints }
            };
            let programs: Vec<Program> = programs.into_iter().enumerate().map(in_parts).collect();
            std::thread::scope(|scope| Round { programs: &programs, crews, crashes: Vec::new(), at_once, on_tested: &on_tested, events: from_players, is_cancelled: &is_over, player_count: 0, scope }.run(&heard));
        });
        Running { events, is_cancelled, thread }
    }

    /// Ends the tests that still run, without a word about them.
    pub fn cancel(self) {
        self.is_cancelled.store(true, Ordering::Relaxed);
        // An error: the round is over by itself.
        _ = self.events.send(Event::Cancel);
        _ = self.thread.join();
    }
}

struct Round<'scope, 'env> {
    programs: &'env [Program],
    crews: Vec<Crew>,
    /// Those with several tests at once.
    crashes: Vec<Crash>,
    at_once: usize,
    on_tested: OnTested<'scope>,
    events: Sender<Event>,
    is_cancelled: &'env AtomicBool,
    /// How many players it has started.
    player_count: u32,
    scope: &'scope Scope<'scope, 'env>,
}

impl Round<'_, '_> {
    fn run(mut self, heard: &Receiver<Event>) {
        loop {
            self.start_players();
            self.share_cores();
            let Some(wait) = self.time_to_wait() else { return };
            match heard.recv_timeout(wait) {
                Ok(Event::Ready { player, ready }) => self.with_crew_of(player, |crew, program| crew.take_player(program, ready)),
                Ok(Event::Said { player, said }) => self.with_crew_of(player, |crew, program| hear(crew, program, said)),
                Err(RecvTimeoutError::Timeout) => (0..self.crews.len()).for_each(|at| self.with_crew(at, Crew::look_at_limits)),
                Ok(Event::Cancel) | Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }

    /// Until a test runs too long. `None`: the round is over.
    fn time_to_wait(&self) -> Option<Duration> {
        if self.crews.iter().all(Crew::is_over) {
            return None;
        }
        let until: Option<Instant> = self.crews.iter().filter_map(Crew::next_limit).min();
        Some(until.map_or(Duration::MAX, |until| until.saturating_duration_since(Instant::now())))
    }

    /// A player that nobody has any more says nothing of interest.
    fn with_crew_of(&mut self, player: u32, what: impl FnOnce(&mut Crew, &Program) -> Vec<Over>) {
        if let Some(at) = self.crews.iter().position(|crew| crew.player == Some(player)) {
            self.with_crew(at, what);
        }
    }

    /// Passes on what came of its tests.
    fn with_crew(&mut self, at: usize, what: impl FnOnce(&mut Crew, &Program) -> Vec<Over>) {
        let crew: &mut Crew = &mut self.crews[at];
        let program: &Program = &self.programs[crew.program];
        let mut over: Vec<Over> = what(crew, program);
        if let Some(crash) = crew.crash {
            over = self.crashes[crash].settled(over);
        }
        for Over { test, outcome, took, .. } in over {
            (self.on_tested)(program.tests[test].at, outcome, took);
        }
        if let Some((tests, code)) = crew.suspects.take() {
            let (program_at, crash): (usize, usize) = (crew.program, self.crashes.len());
            let names: Vec<&str> = tests.iter().map(|test| program.tests[*test].test.name.as_str()).collect();
            self.crashes.push(Crash::new(&names, code));
            self.crews.extend(tests.into_iter().map(|test| Crew::alone(program_at, test, crash)));
        }
    }

    /// Starts a player for each program, as long as there is a core for each. The
    /// one whose next test has the least `rank` comes first.
    fn start_players(&mut self) {
        while self.crews.iter().filter(|crew| crew.player.is_some()).count() < self.at_once {
            let rank = |crew: &Crew| crew.next_rank(&self.programs[crew.program]).filter(|_| crew.player.is_none());
            let Some((at, _)) = self.crews.iter().enumerate().filter_map(|(at, crew)| Some((at, rank(crew)?))).min_by_key(|(_, rank)| *rank) else { return };
            self.start_player(at);
        }
    }

    /// Has the programs whose player is ready use the cores that no player needs
    /// to start.
    fn share_cores(&mut self) {
        let starting_count: usize = self.crews.iter().filter(|crew| crew.player.is_some() && !crew.is_ready()).count();
        let runs = self.crews.iter().enumerate().filter(|(_, crew)| crew.is_ready() && !crew.is_over());
        let mut shares: Vec<Share> = runs.map(|(at, crew)| Share { crew: at, left_time: crew.left_time(&self.programs[crew.program]), left_count: crew.left_count(), cores: 1 }).collect();
        share_out(&mut shares, self.at_once.saturating_sub(starting_count));
        shares.into_iter().for_each(|share| self.crews[share.crew].run_at_once(share.cores));
    }

    fn start_player(&mut self, crew: usize) {
        self.player_count += 1;
        let number: u32 = self.player_count;
        let crew: &mut Crew = &mut self.crews[crew];
        crew.player = Some(number);
        let spare: Option<Taken> = crew.spare.take();
        let (program, is_cancelled, events) = (&self.programs[crew.program], self.is_cancelled, self.events.clone());
        self.scope.spawn(move || {
            let new = || NewPlayer::start(&program.place, program.frames.get_or_init(|| frames_of(program.code.changes())), &|| is_cancelled.load(Ordering::Relaxed));
            let (ready, voice) = match spare.and_then(Taken::ready).map_or_else(new, Ok) {
                Ok(NewPlayer { player, voice }) => (Ok(player), Some(voice)),
                Err(why) => (Err(why), None),
            };
            // Errors: the round is over.
            _ = events.send(Event::Ready { player: number, ready });
            if let Some(voice) = voice {
                voice.go_to(move |said| _ = events.send(Event::Said { player: number, said }));
            }
        });
    }
}

/// What a program with tests gets of the computer.
struct Share {
    crew: usize,
    /// How long its tests take, about, one after the other.
    left_time: Duration,
    left_count: usize,
    /// One at least.
    cores: usize,
}

/// Has all programs be done at about the same time.
fn share_out(shares: &mut [Share], cores: usize) {
    for _ in shares.len()..cores {
        let can_use_more = shares.iter_mut().filter(|share| share.cores < share.left_count);
        let Some(most) = can_use_more.max_by_key(|share| share.left_time / share.cores as u32) else { return };
        most.cores += 1;
    }
}

fn hear(crew: &mut Crew, program: &Program, said: Said) -> Vec<Over> {
    match said {
        Said::Message(FromPlayer::TestStarted { number }) => {
            crew.take_start(program, number);
            Vec::new()
        }
        Said::Message(FromPlayer::Tested { number, code, panic, printed, micros }) => crew.take_end(program, number, code, panic.map(panic_of), printed, Duration::from_micros(micros)),
        Said::Message(FromPlayer::Printed { number, printed }) => crew.end_overdue(program, number, printed),
        Said::Message(_) | Said::Cut => Vec::new(),
        Said::Ended(status) => crew.take_crash(program, status.code()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_a_person_waits_for_begins_then_the_short_ones() {
        let test = Test { program: 0, name: String::new(), function: String::new(), place: None, ignored: None, should_panic: None };
        let planned = |(at, (took, comes_first)): (usize, &(Option<u64>, bool))| Planned { at, test: test.clone(), took: took.map(Duration::from_millis), comes_first: *comes_first, limit: Duration::ZERO };
        let mut tests: Vec<Planned> = [(Some(900), false), (Some(3), false), (None, false), (Some(700), true), (Some(3), false)].iter().enumerate().map(planned).collect();
        tests.sort_by_key(Planned::rank);
        assert_eq!(tests.iter().map(|one| one.at).collect::<Vec<usize>>(), [3, 2, 1, 4, 0]);
    }

    #[test]
    fn the_program_with_the_longest_tests_gets_most_cores() {
        let shared = |cores: usize, programs: &[(u64, usize)]| {
            let share = |(crew, (seconds, left_count)): (usize, &(u64, usize))| Share { crew, left_time: Duration::from_secs(*seconds), left_count: *left_count, cores: 1 };
            let mut shares: Vec<Share> = programs.iter().enumerate().map(share).collect();
            share_out(&mut shares, cores);
            shares.iter().map(|share| share.cores).collect::<Vec<usize>>()
        };
        assert_eq!(shared(15, &[(60, 100)]), [15]);
        assert_eq!(shared(8, &[(60, 100), (5, 100)]), [7, 1]);
        // No more than it has tests.
        assert_eq!(shared(8, &[(60, 2), (10, 100)]), [2, 6]);
        assert_eq!(shared(8, &[(60, 2), (10, 1)]), [2, 1]);
        assert_eq!(shared(1, &[(60, 2), (10, 1)]), [1, 1]);
    }
}
