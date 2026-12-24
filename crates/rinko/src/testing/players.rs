//! Runs tests in players: one test after the other in each, and as many
//! players at once as there are cores to spare.
//!
//! A player runs the tests of one program, as cargo's do: they share that
//! program's statics and nothing else. It is new for each round, for a test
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
use crate::player::{Player, Said};
use crate::project::{Test, TestCode};

/// How long a new player may take to put the code in its place.
const TIME_TO_START: Duration = Duration::from_secs(60);

/// What a test printed comes on another way than its end, and may be later.
const TIME_TO_PRINT: Duration = Duration::from_secs(5);

/// How often a player that waits for its test looks whether the round is over.
const TIME_TO_LOOK: Duration = Duration::from_millis(50);

/// The tests of one program that run in a round.
pub struct ProgramRun {
    pub player: PathBuf,
    /// The package's folder, where cargo runs its tests.
    pub folder: PathBuf,
    pub env: Vec<(String, String)>,
    pub code: TestCode,
    /// By their place in the project's list.
    pub tests: Vec<(usize, Test)>,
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
    run: ProgramRun,
    waiting: Mutex<VecDeque<usize>>,
    /// How many players run it.
    players: Mutex<usize>,
    /// The messages with all its code, written once for all of its players.
    code: OnceLock<Vec<Vec<u8>>>,
}

impl Running {
    /// `on_tested` runs on another thread: a test by its place in the
    /// project's list, how it ended, and how long it took.
    pub fn start(programs: Vec<ProgramRun>, time_limit: Duration, on_tested: impl Fn(usize, Outcome, Duration) + Send + Sync + 'static) -> Running {
        let count: usize = programs.iter().map(|program| program.tests.len()).sum();
        let cores: usize = std::thread::available_parallelism().map_or(1, |it| it.get()).saturating_sub(1).max(1);
        let programs = programs.into_iter().map(|run| Program { waiting: Mutex::new((0..run.tests.len()).collect()), run, players: Mutex::new(0), code: OnceLock::new() });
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
        while let Some(program) = self.next_program() {
            self.run(program);
            *program.players.lock().unwrap() -= 1;
        }
    }

    /// The one with the most tests left for each of its players.
    fn next_program(&self) -> Option<&Program> {
        let left = |program: &Program| {
            let (waiting, players) = (program.waiting.lock().unwrap().len(), *program.players.lock().unwrap());
            // One more player is no help for the last test.
            if players > 0 && waiting < 2 { 0 } else { waiting.div_ceil(players + 1) }
        };
        loop {
            let program: &Program = self.programs.iter().max_by_key(|program| left(program)).filter(|program| left(program) > 0 && !self.is_cancelled())?;
            let mut players = program.players.lock().unwrap();
            // Another thread may have taken it meanwhile.
            if *players == 0 || program.waiting.lock().unwrap().len() >= 2 {
                *players += 1;
                return Some(program);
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
            let Some(at) = program.waiting.lock().unwrap().pop_front() else { break };
            let (test, about) = &program.run.tests[at];
            let begun: Instant = Instant::now();
            let started = player.take().map_or_else(|| TestPlayer::start(program), Ok);
            let outcome: Outcome = match started {
                Err(why) => Outcome::failed(format!("the test did not start: {why}")),
                Ok(mut ready) => {
                    let Some(ended) = self.run_test(&mut ready, at as u32, about) else { return };
                    if matches!(ended, Ended::Returned { .. }) {
                        player = Some(ready);
                    }
                    Outcome::of(about, ended)
                }
            };
            (self.on_tested)(*test, outcome, begun.elapsed());
        }
    }
}

impl Round {
    /// `None`: the round is over before the test is.
    fn run_test(&self, player: &mut TestPlayer, number: u32, test: &Test) -> Option<Ended> {
        let begun: Instant = Instant::now();
        player.ask(number, test);
        loop {
            if let Some(ended) = player.wait(number, TIME_TO_LOOK) {
                return Some(ended);
            }
            if self.is_cancelled() {
                return None;
            }
            if begun.elapsed() > self.time_limit {
                player.end();
                return Some(Ended::RanTooLong { limit: self.time_limit, printed: player.printed.all() });
            }
        }
    }
}

impl Program {
    fn code(&self) -> &[Vec<u8>] {
        let frame = |change: Change| {
            let mut frame: Vec<u8> = Vec::new();
            write_frame(&mut frame, &ToPlayer::Change(change)).expect("memory takes all that is written to it");
            frame
        };
        self.code.get_or_init(|| self.run.code.changes().into_iter().map(frame).collect())
    }
}

/// A player with a program's code in it, which waits for a test.
struct TestPlayer {
    /// `None` only while it is dropped.
    player: Option<Player>,
    said: Receiver<Said>,
    printed: Arc<Printed>,
}

impl TestPlayer {
    fn start(program: &Program) -> Result<TestPlayer, String> {
        let words = |why: io::Error| why.to_string();
        let ProgramRun { player, folder, env, .. } = &program.run;
        // One pipe for both, as a terminal has them: in the order of the
        // program.
        let (from, to) = io::pipe().map_err(words)?;
        let mut command = Command::new(player);
        command.current_dir(folder).envs(env.iter().cloned()).stdin(Stdio::null()).stdout(to.try_clone().map_err(words)?).stderr(to);
        let (say, said) = mpsc::channel();
        let mut player: Player = Player::start(command, move |one| _ = say.send(one)).map_err(words)?;
        let printed: Arc<Printed> = Printed::read(from);
        for frame in program.code() {
            player.send_frame(frame).map_err(words)?;
            match said.recv_timeout(TIME_TO_START) {
                Ok(Said::Message(FromPlayer::Applied { why_not: None, .. })) => {}
                Ok(Said::Message(FromPlayer::Applied { why_not: Some(why), .. })) => return Err(why),
                other => return Err(format!("its player says {other:?}")),
            }
        }
        Ok(TestPlayer { player: Some(player), said, printed })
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
                Ok(Said::Message(_)) => continue,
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
