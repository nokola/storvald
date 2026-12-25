//! Talks with Rinko, and keeps the program going between its messages.

mod test_runs;
#[cfg(all(test, target_arch = "x86_64"))]
mod tests;

use std::collections::VecDeque;
use std::io::Write;
use std::net::{Ipv4Addr, TcpStream};
use std::ops::Range;
use std::panic::{self, AssertUnwindSafe};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};
use std::{env, io, mem, process, thread};

use crate::calls::Placed;
use crate::encode::{read_frame, write_frame};
use crate::handles::keep_own_pipes;
use crate::loader::Program;
use crate::message::{Asked, Change, FileText, FromPlayer, Panic, Target, ToPlayer, WHERE, greeting};
use crate::name::{Name, NameMap};
use crate::stop::{PATIENCE, Why};
use crate::too_late::{self, TooLate};
use crate::turn;
use crate::{calls, panics, stop, threads};
use test_runs::TestRuns;

/// What rustc's own `main` ends with after a panic.
pub const PANICKED_CODE: i32 = 101;

/// How long live code may take to stop when the program is asked to end.
const TIME_TO_STOP: Duration = Duration::from_secs(1);

/// The thread that reads messages also works out constants, which can be
/// large arrays on its stack. As large as a main thread's on Linux and macOS.
const READER_STACK_BYTES: usize = 8 << 20;

/// How much stack a test gets. Live code takes more of it than rustc's, and
/// std gives a thread 2 MB.
const TEST_STACK_BYTES: usize = 8 << 20;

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
    to_rinko: Mutex<Arc<TcpStream>>,
    state: Mutex<State>,
    /// `state` is not what it was.
    news: Condvar,
    tests: TestRuns,
    too_late: Mutex<TooLate>,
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
    /// The function that ran last, or runs: the program's `main`.
    main: Option<String>,
    /// What the main thread is asked to run.
    runs: VecDeque<String>,
    asks: VecDeque<Asked>,
    /// For `take_texts`, oldest first.
    texts: Vec<FileText>,
    is_running: bool,
    last_code: i32,
    shall_quit: bool,
}

/// Ties this program to the Rinko that started it. `None`: Rinko did not
/// start it, or no longer listens.
///
/// The first call does it, and is to be made before the program has a second
/// thread. Every later one, from anywhere, gives the same player.
pub fn connect() -> Option<Player> {
    static PLAYER: OnceLock<Option<Player>> = OnceLock::new();
    PLAYER.get_or_init(|| {
        let address: String = env::var(WHERE).ok()?;
        // Programs that this one starts are not Rinko's.
        // SAFETY: no other thread is there to look at the environment.
        unsafe { env::remove_var(WHERE) };
        keep_own_pipes();
        Player::connect_to(&address).inspect_err(|why| eprintln!("This program can't reach Rinko: {why}")).ok()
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
        // Shared with the thread that reads, and not `try_clone`d: on Windows
        // every program that this one starts gets that handle, and Rinko hears
        // of the end of the connection only once the last of them ends. The
        // handle that std's `connect` and `accept` give goes to none.
        let from_rinko: Arc<TcpStream> = Arc::new(stream);
        let player: Player = Player { shared: Arc::new(Shared { program: Mutex::new(program), to_rinko: Mutex::new(from_rinko.clone()), state: Mutex::default(), news: Condvar::new(), tests: TestRuns::default(), too_late: Mutex::default() }) };

        let reporter: Player = player.clone();
        panics::watch(move |panic| reporter.tell(FromPlayer::Panicked(panic)));
        let reader: Player = player.clone();
        thread::Builder::new().name("rinko".into()).stack_size(READER_STACK_BYTES).spawn(move || {
            reader.read_messages(&from_rinko);
            // It stays until the program is over. Windows runs no destructor of
            // the main thread's thread-locals when another thread ends in the
            // moment the program does.
            loop {
                thread::park();
            }
        })?;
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
    /// there. Puts every change that waits in place, and runs what Rinko asked
    /// for.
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
        for name in runs {
            self.run(&name);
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

    /// What was typed since the last call into files that are no Rust, and is not
    /// saved, oldest first. `on_waiting`'s `wake` tells of these too.
    ///
    /// Needed by a program that reads such files itself: it can show a page as
    /// its text is typed.
    pub fn take_texts(&self) -> Vec<FileText> {
        mem::take(&mut self.state().texts)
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
            let wanted: Option<String> = {
                let mut state = self.news_while(|state| state.runs.is_empty() && !state.shall_quit);
                if state.shall_quit {
                    return state.last_code;
                }
                state.is_running = true;
                state.has_new_code = false;
                state.runs.pop_front()
            };
            let code: i32 = wanted.map_or(0, |wanted| self.run(&wanted));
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

    // ---- a program that starts itself

    /// The live function that ran last, or runs. `None`: only tests did.
    pub(crate) fn main(&self) -> Option<String> {
        self.state().main.clone()
    }

    /// All code that is in, when more than `count` changes went in: how many,
    /// and the code as one change.
    pub(crate) fn code_after(&self, count: u64) -> Option<(u64, Change)> {
        let program = self.program();
        (program.change_count() > count).then(|| (program.change_count(), program.whole()))
    }

    // ---- both

    fn read_messages(&self, from_rinko: &TcpStream) {
        // Rinko has ended, or sends what is no message: as if it said `Quit`.
        while let Some(message) = self.next_message(from_rinko) {
            match message {
                ToPlayer::Change(change) => self.take_change(change),
                ToPlayer::Run { name } => self.change_state(|state| state.runs.push_back(name)),
                ToPlayer::Test(test) => self.add_test(test),
                ToPlayer::TestsAtOnce { count } => self.run_tests_at_once(count as usize),
                ToPlayer::TellPrinted { number } => self.tell_printed(number),
                // It stands in a file alone.
                ToPlayer::Tests(_) => {}
                ToPlayer::FileText(text) => self.change_state(|state| state.texts.push(text)),
                ToPlayer::Stop => self.stop(),
                // One that comes before the program has frames waits for them.
                ToPlayer::Ask(asked) => self.change_state(|state| state.asks.push_back(asked)),
                ToPlayer::Quit => break,
            }
        }
        self.quit();
    }

    /// Waits for a message, and has an eye on a change that waits too long.
    fn next_message(&self, mut from_rinko: &TcpStream) -> Option<ToPlayer> {
        loop {
            let Some(since) = self.state().waiting_since else { break };
            // The system does not take 0 for a time.
            let left: Duration = PATIENCE.saturating_sub(since.elapsed()).max(Duration::from_millis(1));
            from_rinko.set_read_timeout(Some(left)).ok()?;
            let peeked: io::Result<usize> = from_rinko.peek(&mut [0]);
            from_rinko.set_read_timeout(None).ok()?;
            if !peeked.is_err_and(|why| matches!(why.kind(), io::ErrorKind::WouldBlock | io::ErrorKind::TimedOut)) {
                break;
            }
            // The system can end the wait a moment early: then it goes on.
            let state = self.state();
            if state.waiting_since.is_some_and(|since| since.elapsed() >= PATIENCE) {
                stop::ask(Why::ChangeWaits);
                break;
            }
        }
        read_frame(&mut from_rinko).ok().flatten()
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
        let whys: NameMap<Name> = mem::take(&mut change.held).into_iter().map(|one| (one.function, one.why)).collect();
        let holding: Vec<Placed> = calls::placed_as(|function| whys.contains_key(&function));
        let held_in: Vec<Range<usize>> = holding.iter().map(Placed::code).collect();
        let is_free = || threads::other_thread_in(&held_in).map_or(Ok(()), |at| Err(whys[&holding[at].function.name].to_string()));
        if let Err(why) = is_free() {
            self.tell(FromPlayer::ValuesLost { change: number, why });
            return false;
        }
        let once: Vec<Target> = mem::take(&mut change.once);
        let why_not: Option<String> = {
            let mut program = self.program();
            let before: Vec<Placed> = too_late::code_of(&once);
            let why_not: Option<String> = program.apply(change).err();
            if why_not.is_none() {
                self.note_too_late(&once, before, &program);
            }
            why_not
        };
        let is_in: bool = why_not.is_none();
        // A thread can have come there meanwhile.
        let kept: Result<(), String> = if is_in { is_free().and_then(|()| self.convert(&convert)) } else { Ok(()) };
        self.tell(match kept {
            Ok(()) => FromPlayer::Applied { change: number, why_not },
            Err(why) => FromPlayer::ValuesLost { change: number, why },
        });
        self.tell_too_late();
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
        self.state().main = Some(name.to_owned());
        let address: Option<usize> = self.program().function(name);
        let ended = address.map(call);
        stop::clear();
        // What it printed is there before the answer is.
        _ = io::stdout().flush();
        let (code, panicked) = match ended {
            Some(Ok(code)) => (code, false),
            Some(Err(_)) => (PANICKED_CODE, true),
            None => {
                self.tell(FromPlayer::Panicked(no_function(name)));
                (PANICKED_CODE, true)
            }
        };
        self.tell(FromPlayer::Finished { name: name.to_owned(), code, panicked });
        code
    }

    pub(crate) fn tell(&self, message: FromPlayer) {
        // When Rinko is gone, `read_messages` notices.
        _ = write_frame(&mut &**self.shared.to_rinko.lock().unwrap_or_else(PoisonError::into_inner), &message);
    }

    pub(crate) fn program(&self) -> MutexGuard<'_, Program> {
        self.shared.program.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn too_late(&self) -> MutexGuard<'_, TooLate> {
        self.shared.too_late.lock().unwrap_or_else(PoisonError::into_inner)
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

/// Calls a live function `extern "C" fn() -> i32`. An error: what ended it.
pub fn call(address: usize) -> Result<i32, Panic> {
    // SAFETY: Rinko asks only for functions of this shape.
    let function: extern "C-unwind" fn() -> i32 = unsafe { mem::transmute(address) };
    // Rust 1.100 takes only a closure here.
    #[allow(clippy::redundant_closure)]
    panic::catch_unwind(AssertUnwindSafe(|| function())).map_err(panics::of_payload)
}

/// Runs a test on a new thread with this name, and waits for it.
pub fn on_new_thread(name: String, test: impl FnOnce() -> Result<i32, Panic> + Send + 'static) -> Result<i32, Panic> {
    match turn::start_next(thread::Builder::new().name(name).stack_size(TEST_STACK_BYTES), test) {
        // An error: a thread-local panicked as it was dropped.
        Ok(running) => running.join().unwrap_or_else(|_| Err(Panic::default())),
        Err(why) => Err(no_thread(&why)),
    }
}

fn no_thread(why: &io::Error) -> Panic {
    Panic { message: format!("the test got no thread: {why}"), ..Panic::default() }
}

pub fn no_function(name: &str) -> Panic {
    Panic { message: format!("there is no live function `{name}`"), ..Panic::default() }
}
