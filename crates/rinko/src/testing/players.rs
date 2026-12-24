//! Runs tests in players: one test after the other in each, and as many
//! players at once as there are cores to spare.
//!
//! A player runs the tests of one program, as cargo's do: they share that
//! program's statics and nothing else. Each round has other ones, for a test
//! may count on a static nobody has touched.

use std::collections::VecDeque;
use std::io::{self, PipeReader, Read};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::sync::{Arc, Condvar, Mutex, OnceLock};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rinko_player::encode::write_frame;
use rinko_player::message::{Change, FromPlayer, ToPlayer, end_of_output};

use super::outcome::{Ended, Outcome};
use super::spare::Taken;
use crate::player::{Frame, Player, Said};
use crate::project::{Test, TestCode};

/// How long a new player may take to put the code in its place.
const TIME_TO_START: Duration = Duration::from_secs(60);

/// How long it takes about, and by how much it has to shorten the round.
const USUAL_START: Duration = Duration::from_millis(500);
const WORTH_A_START: Duration = Duration::from_millis(50);

/// How long a test runs that nobody has seen run, about.
pub const USUAL_TEST: Duration = Duration::from_secs(1);

/// What a test printed comes on another way than its end, and may be later.
const TIME_TO_PRINT: Duration = Duration::from_secs(5);

/// How often a player that waits for its test looks whether the round is over.
const TIME_TO_LOOK: Duration = Duration::from_millis(50);

/// How a program's players start.
#[derive(Clone, PartialEq)]
pub struct Place {
    pub player: PathBuf,
    /// The package's folder, where cargo runs its tests.
    pub folder: PathBuf,
    pub env: Vec<(String, String)>,
}

/// The tests of one program that run in a round.
pub struct ProgramRun {
    pub place: Place,
    pub code: TestCode,
    pub tests: Vec<Planned>,
    pub spare: Option<Taken>,
}

pub struct Planned {
    /// Its place in the project's list.
    pub at: usize,
    pub test: Test,
    /// How long it ran the last time, or `USUAL_TEST`.
    pub takes: Duration,
}

/// A round of tests on its way.
pub struct Running {
    round: Arc<Round>,
    threads: Vec<JoinHandle<()>>,
}

struct Round {
    programs: Vec<Program>,
    /// A test that runs longer counts as failed.
    time_limit: Duration,
    is_cancelled: AtomicBool,
    on_tested: Box<dyn Fn(usize, Outcome, Duration) + Send + Sync>,
}

struct Program {
    place: Place,
    tests: Vec<Planned>,
    spare: Option<Taken>,
    code: TestCode,
    /// The messages with all of it, written once for all of its players.
    frames: OnceLock<Vec<Frame>>,
    queue: Mutex<Queue>,
}

/// How far a program is.
struct Queue {
    /// Places in `tests`.
    waiting: VecDeque<usize>,
    /// How many players run it, and how many of these start.
    player_count: usize,
    starting_count: usize,
    /// How many of its spare players nobody has taken.
    spare_count: usize,
    /// When a player was ready last, or one of the tests was over.
    went_on: Instant,
}

impl Running {
    /// `on_tested` runs on another thread: a test by its place in the
    /// project's list, how it ended, and how long it took.
    pub fn start(programs: Vec<ProgramRun>, time_limit: Duration, on_tested: impl Fn(usize, Outcome, Duration) + Send + Sync + 'static) -> Running {
        let count: usize = programs.iter().map(|program| program.tests.len()).sum();
        let cores: usize = std::thread::available_parallelism().map_or(1, |it| it.get()).saturating_sub(1).max(1);
        let programs = programs.into_iter().map(Program::new);
        let round = Arc::new(Round { programs: programs.collect(), time_limit, is_cancelled: AtomicBool::new(false), on_tested: Box::new(on_tested) });
        let work = |_| {
            let round: Arc<Round> = round.clone();
            std::thread::spawn(move || round.work())
        };
        Running { threads: (0..count.min(cores)).map(work).collect(), round }
    }

    /// Ends the tests that still run, without a word about them.
    pub fn cancel(self) {
        self.round.is_cancelled.store(true, Ordering::Relaxed);
        self.threads.into_iter().for_each(|thread| _ = thread.join());
    }
}

impl Round {
    fn work(&self) {
        while !self.is_cancelled() && self.programs.iter().any(|program| !program.queue.lock().unwrap().waiting.is_empty()) {
            match self.programs.iter().max_by_key(|program| program.gain_of_one_more()).filter(|program| program.takes_player()) {
                Some(program) => {
                    self.run(program);
                    program.queue.lock().unwrap().player_count -= 1;
                }
                // The players that run get to all tests, unless one hangs.
                None => std::thread::sleep(TIME_TO_LOOK),
            }
        }
    }

    fn is_cancelled(&self) -> bool {
        self.is_cancelled.load(Ordering::Relaxed)
    }

    /// Runs the program's tests until none waits.
    fn run(&self, program: &Program) {
        let mut player: Option<TestPlayer> = None;
        while !self.is_cancelled() {
            // Before it takes a test, which others can run meanwhile.
            let ready = player.take().map_or_else(|| program.start_player(&|| self.is_cancelled()), Ok);
            let Some(at) = program.queue.lock().unwrap().waiting.pop_front() else { break };
            let Planned { at: test, test: about, .. } = &program.tests[at];
            let started: Instant = Instant::now();
            let outcome: Outcome = match ready {
                Err(_) if self.is_cancelled() => return,
                Err(why) => Outcome::failed(format!("the test did not start: {why}")),
                Ok(mut ready) => {
                    let Some(ended) = self.run_test(&mut ready, at as u32, about) else { return };
                    if matches!(ended, Ended::Returned { .. }) {
                        player = Some(ready);
                    }
                    Outcome::of(about, ended)
                }
            };
            program.queue.lock().unwrap().went_on = Instant::now();
            (self.on_tested)(*test, outcome, started.elapsed());
        }
    }
}

impl Round {
    /// `None`: the round is over before the test is.
    fn run_test(&self, player: &mut TestPlayer, number: u32, test: &Test) -> Option<Ended> {
        let started: Instant = Instant::now();
        player.ask(number, test);
        loop {
            if let Some(ended) = player.wait(number, TIME_TO_LOOK) {
                return Some(ended);
            }
            if self.is_cancelled() {
                return None;
            }
            if started.elapsed() > self.time_limit {
                player.end();
                return Some(Ended::RanTooLong { limit: self.time_limit, printed: player.printed.all() });
            }
        }
    }
}

impl Program {
    fn new(run: ProgramRun) -> Program {
        let ProgramRun { place, code, tests, spare } = run;
        let queue = Queue { waiting: (0..tests.len()).collect(), player_count: 0, starting_count: 0, spare_count: spare.as_ref().map_or(0, Taken::count), went_on: Instant::now() };
        Program { place, tests, spare, code, frames: OnceLock::new(), queue: Mutex::new(queue) }
    }

    /// By how much one more player shortens the round. Zero: it is no use.
    fn gain_of_one_more(&self) -> Duration {
        let queue = self.queue.lock().unwrap();
        if queue.waiting.is_empty() {
            return Duration::ZERO;
        }
        let left: Duration = queue.waiting.iter().map(|at| self.tests[*at].takes).sum();
        let count: u32 = queue.player_count as u32;
        // A test hangs, or takes much longer than the last time.
        let is_stuck: bool = queue.starting_count == 0 && queue.went_on.elapsed() > USUAL_START;
        if count == 0 || is_stuck {
            return left.max(WORTH_A_START);
        }
        let start: Duration = if queue.spare_count == 0 { USUAL_START } else { Duration::ZERO };
        // With one more, all is done after `(left + start) / (count + 1)`, in
        // place of `left / count`.
        let gain: Duration = left.saturating_sub(start * count) / (count * (count + 1));
        if gain < WORTH_A_START { Duration::ZERO } else { gain }
    }

    /// Whether the thread that asks shall be a player's.
    fn takes_player(&self) -> bool {
        let is_needed: bool = !self.gain_of_one_more().is_zero();
        if is_needed {
            let mut queue = self.queue.lock().unwrap();
            queue.player_count += 1;
            queue.starting_count += 1;
            queue.spare_count = queue.spare_count.saturating_sub(1);
        }
        is_needed
    }

    fn start_player(&self, is_over: &dyn Fn() -> bool) -> Result<TestPlayer, String> {
        let start = || TestPlayer::start(&self.place, self.frames.get_or_init(|| frames_of(self.code.changes())), is_over);
        let ready = self.spare.as_ref().and_then(Taken::next).map_or_else(start, Ok);
        let mut queue = self.queue.lock().unwrap();
        queue.starting_count = queue.starting_count.saturating_sub(1);
        queue.went_on = Instant::now();
        ready
    }
}

/// Each change as the bytes that a player reads.
pub fn frames_of(changes: Vec<Change>) -> Vec<Frame> {
    let frame = |change: Change| {
        let mut frame: Vec<u8> = Vec::new();
        write_frame(&mut frame, &ToPlayer::Change(change)).expect("memory takes all that is written to it");
        Frame::new(frame)
    };
    changes.into_iter().map(frame).collect()
}

/// A player with a program's code in it, which waits for a test.
pub struct TestPlayer {
    /// `None` only while it is dropped.
    player: Option<Player>,
    said: Receiver<Said>,
    printed: Arc<Printed>,
}

impl TestPlayer {
    /// `is_over`: nobody needs it any more.
    pub fn start(place: &Place, frames: &[Frame], is_over: &dyn Fn() -> bool) -> Result<TestPlayer, String> {
        let words = |why: io::Error| why.to_string();
        let Place { player, folder, env } = place;
        // One pipe for both, as a terminal has them: in the order of the
        // program.
        let (from, to) = io::pipe().map_err(words)?;
        let mut command = Command::new(player);
        command.current_dir(folder).envs(env.iter().cloned()).stdin(Stdio::null()).stdout(to.try_clone().map_err(words)?).stderr(to);
        let (say, said) = mpsc::channel();
        let player: Player = Player::start(command, move |one| _ = say.send(one)).map_err(words)?;
        let mut started = TestPlayer { player: Some(player), said, printed: Printed::read(from) };
        started.put_in(frames, is_over)?;
        Ok(started)
    }

    /// Puts more code in. After an error it is of no use.
    pub fn put_in(&mut self, frames: &[Frame], is_over: &dyn Fn() -> bool) -> Result<(), String> {
        for frame in frames {
            self.player.as_mut().ok_or("its player has ended")?.send_frame(frame.clone()).map_err(|why| why.to_string())?;
            let started: Instant = Instant::now();
            loop {
                match self.said.recv_timeout(TIME_TO_LOOK) {
                    Ok(Said::Message(FromPlayer::Applied { why_not: None, .. })) => break,
                    Ok(Said::Message(FromPlayer::Applied { why_not: Some(why), .. })) => return Err(why),
                    Err(RecvTimeoutError::Timeout) if started.elapsed() < TIME_TO_START && !is_over() => {}
                    other => return Err(format!("its player says {other:?}")),
                }
            }
        }
        Ok(())
    }

    fn ask(&mut self, number: u32, test: &Test) {
        let message = ToPlayer::Test { number, name: test.function.clone(), thread: test.name.clone() };
        // An error: it is gone, and `Said::Ended` is on its way.
        _ = self.player.as_mut().map(|player| player.send(&message));
    }

    /// `None`: the test still runs after this time.
    fn wait(&self, number: u32, limit: Duration) -> Option<Ended> {
        let until: Instant = Instant::now() + limit;
        loop {
            return match self.said.recv_timeout(until.saturating_duration_since(Instant::now())) {
                Ok(Said::Message(FromPlayer::Tested { code, panic, .. })) => Some(Ended::Returned { code, panic, printed: self.printed.until(&end_of_output(number), TIME_TO_PRINT) }),
                Ok(Said::Message(_) | Said::Cut) => continue,
                Ok(Said::Ended(status)) => Some(Ended::Crashed { code: status.code(), printed: self.printed.all() }),
                Err(RecvTimeoutError::Disconnected) => Some(Ended::Crashed { code: None, printed: self.printed.all() }),
                Err(RecvTimeoutError::Timeout) => None,
            };
        }
    }

    fn end(&mut self) {
        if let Some(player) = self.player.take() {
            player.kill();
        }
    }
}

impl Drop for TestPlayer {
    fn drop(&mut self) {
        self.end();
    }
}

/// What a player printed and nobody has taken yet.
#[derive(Default)]
struct Printed {
    /// The bytes, and whether they are the last ones.
    bytes: Mutex<(Vec<u8>, bool)>,
    more: Condvar,
}

impl Printed {
    fn read(mut from: PipeReader) -> Arc<Printed> {
        let printed: Arc<Printed> = Arc::default();
        let to: Arc<Printed> = printed.clone();
        std::thread::spawn(move || {
            let mut part: Vec<u8> = vec![0; 1 << 16];
            while let Ok(count) = from.read(&mut part) {
                let mut bytes = to.bytes.lock().unwrap();
                bytes.0.extend_from_slice(&part[..count]);
                bytes.1 = count == 0;
                to.more.notify_all();
                if count == 0 {
                    break;
                }
            }
        });
        printed
    }

    /// Takes the text before `end`. Waits for it that long.
    fn until(&self, end: &str, limit: Duration) -> String {
        let end: &[u8] = end.as_bytes();
        let place = |bytes: &[u8]| bytes.windows(end.len()).position(|part| part == end);
        let bytes = self.bytes.lock().unwrap();
        let (mut bytes, _) = self.more.wait_timeout_while(bytes, limit, |(bytes, is_all)| !*is_all && place(bytes).is_none()).unwrap();
        let at: usize = place(&bytes.0).unwrap_or(bytes.0.len());
        let taken_count: usize = (at + end.len()).min(bytes.0.len());
        let mut taken: Vec<u8> = bytes.0.drain(..taken_count).collect();
        taken.truncate(at);
        String::from_utf8_lossy(&taken).into_owned()
    }

    /// Takes everything, once the player is gone. A program it started may
    /// hold the pipe open: not for long, then.
    fn all(&self) -> String {
        let bytes = self.bytes.lock().unwrap();
        let (mut bytes, _) = self.more.wait_timeout_while(bytes, Duration::from_millis(500), |(_, is_all)| !*is_all).unwrap();
        String::from_utf8_lossy(&std::mem::take(&mut bytes.0)).into_owned()
    }
}
