//! The tests that run in this program: each on a thread of its own, several at
//! once, as in cargo's.

use std::collections::{BTreeMap, VecDeque};
use std::io::{self, Write as _};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};
use std::{mem, thread};

use super::{PANICKED_CODE, Player, call, no_function, no_thread, on_new_thread};
use crate::message::{FromPlayer, Panic, TestRun, end_of_output};
use crate::panics;
use crate::turn::{self, Turn};

/// What a test printed so far.
type Prints = Mutex<Vec<u8>>;

/// `TestRun::keeps_prints`.
type KeepPrints = extern "C-unwind" fn(*const Prints);

#[derive(Default)]
pub(super) struct TestRuns {
    state: Mutex<State>,
    /// There may be a test for a thread that has none.
    news: Condvar,
}

/// A thread takes one test after the other, and nobody has to be asked between
/// two: that would take longer than most tests.
#[derive(Default)]
struct State {
    waiting: VecDeque<TestRun>,
    /// How many run at the same time.
    at_once: usize,
    /// What each running test printed, by its number.
    running: BTreeMap<u32, Arc<Prints>>,
    /// How many threads there are for them. They stay.
    thread_count: usize,
}

impl State {
    /// How many more tests can begin now.
    fn free_count(&self) -> usize {
        self.waiting.len().min(self.at_once.saturating_sub(self.running.len()))
    }

    /// How many threads they lack.
    fn lacking_count(&self) -> usize {
        (self.running.len() + self.free_count()).saturating_sub(self.thread_count)
    }
}

impl TestRuns {
    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Waits for a test that can begin.
    fn next(&self) -> (TestRun, Arc<Prints>) {
        let mut state = self.state();
        loop {
            if state.free_count() > 0 && let Some(test) = state.waiting.pop_front() {
                let printed: Arc<Prints> = Arc::default();
                state.running.insert(test.number, printed.clone());
                return (test, printed);
            }
            state = self.news.wait(state).unwrap_or_else(PoisonError::into_inner);
        }
    }
}

impl Player {
    pub(super) fn add_test(&self, test: TestRun) {
        self.shared.tests.state().waiting.push_back(test);
        self.use_test_threads();
    }

    pub(super) fn run_tests_at_once(&self, count: usize) {
        self.shared.tests.state().at_once = count;
        self.use_test_threads();
    }

    /// Has a thread for each test that can begin.
    fn use_test_threads(&self) {
        let runs: &TestRuns = &self.shared.tests;
        let new_count: usize = {
            let mut state = runs.state();
            let new_count: usize = state.lacking_count();
            state.thread_count += new_count;
            new_count
        };
        runs.news.notify_all();
        for _ in 0..new_count {
            let player: Player = self.clone();
            let started = thread::Builder::new().name("rinko tests".into()).spawn(move || player.run_tests());
            if let Err(why) = started {
                self.do_without_thread(&why);
            }
        }
    }

    /// The other threads run all tests, if there are any.
    fn do_without_thread(&self, why: &io::Error) {
        let left: VecDeque<TestRun> = {
            let mut state = self.shared.tests.state();
            state.thread_count -= 1;
            if state.thread_count == 0 { mem::take(&mut state.waiting) } else { VecDeque::new() }
        };
        left.into_iter().for_each(|test| self.tell_of_end(test.number, Err(no_thread(why)), String::new(), Duration::ZERO));
    }

    fn run_tests(&self) -> ! {
        turn::take(Turn::Next);
        loop {
            let (TestRun { number, name, thread, keeps_prints }, printed) = self.shared.tests.next();
            let (address, keeper): (Option<usize>, Option<usize>) = {
                let program = self.program();
                (program.function(&name), keeps_prints.and_then(|name| program.function(&name)))
            };
            let prints: Arc<Prints> = printed.clone();
            self.tell(FromPlayer::TestStarted { number });
            let started: Instant = Instant::now();
            let ended: Result<i32, Panic> = on_new_thread(thread, move || {
                if let Some(keeper) = keeper {
                    keep_prints(keeper, prints);
                }
                address.map_or_else(|| Err(no_function(&name)), call)
            });
            let took: Duration = started.elapsed();
            self.shared.tests.state().running.remove(&number);
            self.tell_of_end(number, ended, text_of(&printed), took);
        }
    }

    /// Answers `ToPlayer::TellPrinted`.
    pub(super) fn tell_printed(&self, number: u32) {
        let printed: Option<Arc<Prints>> = self.shared.tests.state().running.get(&number).cloned();
        self.tell(FromPlayer::Printed { number, printed: printed.map(|printed| text_of(&printed)).unwrap_or_default() });
    }

    fn tell_of_end(&self, number: u32, ended: Result<i32, Panic>, printed: String, took: Duration) {
        let mut out = io::stdout().lock();
        _ = out.write_all(end_of_output(number).as_bytes()).and_then(|()| out.flush());
        drop(out);
        let (code, panic) = ended.map_or_else(|panic| (PANICKED_CODE, Some(panic)), |code| (code, None));
        self.tell(FromPlayer::Tested { number, code, panic, printed, micros: took.as_micros() as u64 });
    }
}

/// From now on `prints` gets what this thread prints, and what those print that
/// it starts.
fn keep_prints(keeper: usize, prints: Arc<Prints>) {
    // SAFETY: Rinko names only a function of this shape here.
    let keeper: KeepPrints = unsafe { mem::transmute::<usize, KeepPrints>(keeper) };
    let prints: *const Prints = Arc::into_raw(prints);
    // An error: this Rust has no way to keep them apart. Then they go where the
    // program's go, and the test runs all the same.
    _ = panics::caught_quietly(|| keeper(prints));
}

fn text_of(printed: &Prints) -> String {
    String::from_utf8_lossy(&printed.lock().unwrap_or_else(PoisonError::into_inner)).into_owned()
}
