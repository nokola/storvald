//! Talks with Rinko, and keeps the program going between its messages.

#[cfg(all(test, target_arch = "x86_64"))]
mod tests;

use std::collections::VecDeque;
use std::io::Write;
use std::net::{Ipv4Addr, TcpStream};
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use std::{env, io, mem, process, thread};

use crate::encode::{read_frame, write_frame};
use crate::loader::Program;
use crate::message::{Asked, Change, FromPlayer, Panic, ToPlayer, WHERE, greeting};
use crate::stop::Why;
use crate::{panics, stop};

/// What rustc's own `main` ends with after a panic.
const PANICKED_CODE: i32 = 101;

/// How long live code may take to stop when the program is asked to end.
const TIME_TO_STOP: Duration = Duration::from_secs(1);

/// A change waits this long for the place between two frames. Then live code
/// that still runs is stopped.
const PATIENCE: Duration = Duration::from_secs(2);

/// The thread that reads messages also works out constants, which can be
/// large arrays on its stack. As large as a main thread's on Linux and macOS.
const READER_STACK_BYTES: usize = 8 << 20;

/// This program's tie to Rinko. A copy is the same tie.
#[derive(Clone)]
pub struct Player {
    shared: Arc<Shared>,
}

/// What `Player::apply_waiting` did.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Applied {
    /// New code is in place: what the program shows was made by the old one.
    /// Also when it went in at once, before the program had frames.
    pub has_new_code: bool,
    /// The program is asked to end, as by its close button.
    pub shall_quit: bool,
}

struct Shared {
    program: Mutex<Program>,
    to_rinko: Mutex<TcpStream>,
    state: Mutex<State>,
    /// `state` is not what it was.
    news: Condvar,
}

#[derive(Default)]
struct State {
    /// Set by a program with frames: a change waits until it calls
    /// `apply_waiting`.
    wake: Option<Arc<dyn Fn() + Sync + Send>>,
    changes: Vec<Change>,
    /// Since when the first of `changes` waits.
    waiting_since: Option<Instant>,
    /// A change went in at once while what runs now had no frames.
    has_new_code: bool,
    runs: VecDeque<String>,
    asks: VecDeque<Asked>,
    is_running: bool,
    last_code: i32,
    shall_quit: bool,
}

/// Ties this program to the Rinko that started it. `None`: Rinko did not
/// start it, or no longer listens.
///
/// The first call does it. Every later one, from anywhere, gives the same
/// player.
pub fn connect() -> Option<Player> {
    static PLAYER: OnceLock<Option<Player>> = OnceLock::new();
    PLAYER.get_or_init(|| {
        let address: String = env::var(WHERE).ok()?;
        Player::connect_to(&address).inspect_err(|error| eprintln!("This program can't reach Rinko: {error}")).ok()
    }).clone()
}

impl Player {
    /// `address`: `<port>:<word>`.
    fn connect_to(address: &str) -> Result<Player, io::Error> {
        let (port, word) = address.split_once(':').and_then(|(port, word)| Some((port.parse::<u16>().ok()?, word))).ok_or_else(|| io::Error::other(format!("`{address}` in {WHERE} is no address")))?;
        let program: Program = Program::new().map_err(io::Error::other)?;
        let mut stream: TcpStream = TcpStream::connect((Ipv4Addr::LOCALHOST, port))?;
        // A small message must not wait for a second one to travel with.
        stream.set_nodelay(true)?;
        stream.write_all(greeting(word).as_bytes())?;
        let from_rinko: TcpStream = stream.try_clone()?;
        let player: Player = Player { shared: Arc::new(Shared { program: Mutex::new(program), to_rinko: Mutex::new(stream), state: Mutex::default(), news: Condvar::new() }) };

        let reporter: Player = player.clone();
        panics::watch(move |panic| reporter.tell(FromPlayer::Panicked(panic)));
        let reader: Player = player.clone();
        thread::Builder::new().name("rinko".into()).stack_size(READER_STACK_BYTES).spawn(move || reader.read_messages(from_rinko))?;
        Ok(player)
    }

    // ---- a program with frames

    /// Says that this program has frames: from now on a change waits until
    /// `apply_waiting` is called, so that nothing changes in the middle of
    /// one. `wake` runs on another thread when something waits, and shall
    /// make the program call `apply_waiting` soon.
    pub fn on_waiting(&self, wake: impl Fn() + Sync + Send + 'static) {
        self.state().wake = Some(Arc::new(wake));
    }

    /// Call it on the main thread before each frame, when no live code runs
    /// there. Puts every change that waits in place, and runs the tests Rinko
    /// asked for.
    pub fn apply_waiting(&self) -> Applied {
        stop::this_is_the_main_thread();
        let (changes, runs, shall_quit, mut has_new_code): (Vec<Change>, VecDeque<String>, bool, bool) = {
            let mut state = self.state();
            // What was to be stopped has ended: it ran on this thread. While
            // the state is ours, so that nobody asks again for this change.
            stop::clear();
            state.waiting_since = None;
            (mem::take(&mut state.changes), mem::take(&mut state.runs), state.shall_quit, mem::take(&mut state.has_new_code))
        };
        for change in changes {
            has_new_code |= self.apply(change);
        }
        for name in &runs {
            self.run(name);
        }
        Applied { has_new_code, shall_quit }
    }

    /// The next thing somebody asked of the program (`rinko ask`). `wake`
    /// (`on_waiting`) tells of it. Answer each one with `answer`, now or some
    /// frames later.
    pub fn take_asked(&self) -> Option<Asked> {
        self.state().asks.pop_front()
    }

    /// Answers what was asked as `number`: with what there is to say, or why it
    /// is not done.
    pub fn answer(&self, number: u32, answer: Result<String, String>) {
        let is_done: bool = answer.is_ok();
        let text: String = answer.unwrap_or_else(|why| why);
        self.tell(FromPlayer::Answer { number, text, is_done });
    }

    // ---- a program without frames

    /// Runs what Rinko asks for, on this thread, until the program shall end.
    /// Returns the exit code.
    ///
    /// Changes go in at once, also while something runs: the next call of a
    /// function runs its new code.
    pub fn serve(&self) -> i32 {
        stop::this_is_the_main_thread();
        loop {
            let name: String = {
                let mut state = self.news_while(|state| state.runs.is_empty() && !state.shall_quit);
                if state.shall_quit {
                    return state.last_code;
                }
                state.is_running = true;
                state.has_new_code = false;
                state.runs.pop_front().unwrap_or_default()
            };
            let code: i32 = self.run(&name);
            let changes: Vec<Change> = {
                let mut state = self.state();
                (state.is_running, state.last_code) = (false, code);
                // Its frames ended with it.
                state.wake = None;
                state.waiting_since = None;
                state.asks.clear();
                // A stop that is asked for now is for the next run, if there
                // is one already.
                if state.runs.is_empty() {
                    stop::clear();
                } else {
                    stop::forget(Why::ChangeWaits);
                }
                mem::take(&mut state.changes)
            };
            self.shared.news.notify_all();
            for change in changes {
                self.apply(change);
            }
        }
    }

    // ---- both

    fn read_messages(&self, mut from_rinko: TcpStream) {
        // Rinko has ended, or sends what is no message: as if it said `Quit`.
        while let Some(message) = self.next_message(&mut from_rinko) {
            match message {
                ToPlayer::Change(change) => self.take_change(change),
                ToPlayer::Run { name } => self.change_state(|state| state.runs.push_back(name)),
                ToPlayer::Stop => self.stop(),
                // One that comes before the program has frames waits for them.
                ToPlayer::Ask(asked) => self.change_state(|state| state.asks.push_back(asked)),
                ToPlayer::Quit => break,
            }
        }
        self.quit();
    }

    /// Waits for a message, and has an eye on a change that waits too long.
    fn next_message(&self, from_rinko: &mut TcpStream) -> Option<ToPlayer> {
        loop {
            let Some(since) = self.state().waiting_since else { break };
            // The system does not take 0 for a time.
            let left: Duration = PATIENCE.saturating_sub(since.elapsed()).max(Duration::from_millis(1));
            from_rinko.set_read_timeout(Some(left)).ok()?;
            let peeked: io::Result<usize> = from_rinko.peek(&mut [0]);
            from_rinko.set_read_timeout(None).ok()?;
            if !peeked.is_err_and(|error| matches!(error.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)) {
                break;
            }
            // The system can end the wait a moment early: then it goes on.
            let state = self.state();
            if state.waiting_since.is_some_and(|since| since.elapsed() >= PATIENCE) {
                stop::ask(Why::ChangeWaits);
                break;
            }
        }
        read_frame(from_rinko).ok().flatten()
    }

    fn take_change(&self, change: Change) {
        let mut state = self.state();
        if state.wake.is_none() {
            let has_values: bool = state.is_running && !change.convert.is_empty();
            drop(state);
            if has_values {
                // The code that runs now has them, and nothing can wait for it.
                self.tell(FromPlayer::ValuesLost { change: change.number, why: "a change came while the program had no frames".into() });
                return;
            }
            let is_in: bool = self.apply(change);
            self.change_state(|state| state.has_new_code |= is_in);
            return;
        }
        state.changes.push(change);
        state.waiting_since.get_or_insert_with(Instant::now);
        drop(state);
        self.change_state(|_| {});
    }

    fn stop(&self) {
        self.change_state(|state| {
            // With nothing to stop, the next run would end as it starts.
            if state.is_running || !state.runs.is_empty() || state.wake.is_some() {
                stop::ask(Why::Asked);
            }
        });
    }

    fn quit(&self) {
        self.change_state(|state| state.shall_quit = true);
        if self.state().wake.is_some() {
            // It ends by itself, after its next frame.
            return;
        }
        self.stop();
        let (state, waited) = self.shared.news.wait_timeout_while(self.state(), TIME_TO_STOP, |state| state.is_running).unwrap_or_else(PoisonError::into_inner);
        if waited.timed_out() {
            process::exit(state.last_code);
        }
    }

    /// Puts a change in place, converts what the program holds, and answers.
    /// Whether the change is in.
    fn apply(&self, mut change: Change) -> bool {
        let number: u64 = change.number;
        let convert: Vec<String> = mem::take(&mut change.convert);
        let why_not: Option<String> = self.program().apply(change).err();
        let is_in: bool = why_not.is_none();
        self.tell(match self.convert(if is_in { &convert } else { &[] }) {
            Ok(()) => FromPlayer::Applied { change: number, why_not },
            Err(why) => FromPlayer::ValuesLost { change: number, why },
        });
        is_in
    }

    /// Calls the functions that make new values of old ones. The first that
    /// panics is the last.
    fn convert(&self, names: &[String]) -> Result<(), String> {
        for name in names {
            let address: usize = self.program().function(name).ok_or_else(|| format!("there is no live function `{name}`"))?;
            // SAFETY: Rinko names only functions of this shape here.
            let function: extern "C-unwind" fn() -> i32 = unsafe { mem::transmute(address) };
            panics::caught_quietly(|| _ = function()).map_err(|panic| panic.message)?;
        }
        Ok(())
    }

    /// Runs a live function to its end and answers. Returns the exit code.
    fn run(&self, name: &str) -> i32 {
        let address: Option<usize> = self.program().function(name);
        let ended = address.map(|address| {
            // SAFETY: Rinko asks only for functions of this shape.
            let function: extern "C-unwind" fn() -> i32 = unsafe { mem::transmute(address) };
            panic::catch_unwind(AssertUnwindSafe(|| function()))
        });
        stop::clear();
        // What it printed is there before the answer is.
        _ = io::stdout().flush();
        let (code, panicked) = match ended {
            Some(Ok(code)) => (code, false),
            Some(Err(payload)) => {
                // Dropping it could panic again.
                mem::forget(payload);
                (PANICKED_CODE, true)
            }
            None => {
                self.tell(FromPlayer::Panicked(Panic { message: format!("there is no live function `{name}`"), ..Panic::default() }));
                (PANICKED_CODE, true)
            }
        };
        self.tell(FromPlayer::Finished { name: name.to_owned(), code, panicked });
        code
    }

    fn tell(&self, message: FromPlayer) {
        // When Rinko is gone, `read_messages` notices.
        _ = write_frame(&mut *self.shared.to_rinko.lock().unwrap_or_else(PoisonError::into_inner), &message);
    }

    fn program(&self) -> MutexGuard<'_, Program> {
        self.shared.program.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn news_while(&self, is_waiting: impl Fn(&State) -> bool) -> MutexGuard<'_, State> {
        self.shared.news.wait_while(self.state(), |state| is_waiting(state)).unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes the state, and tells the thread that waits for it.
    fn change_state(&self, change: impl FnOnce(&mut State)) {
        let wake: Option<Arc<dyn Fn() + Sync + Send>> = {
            let mut state = self.state();
            change(&mut state);
            state.wake.clone()
        };
        self.shared.news.notify_all();
        if let Some(wake) = wake {
            wake();
        }
    }
}
