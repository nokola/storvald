//! A terminal inside Storvald: a program on a console of its own, and the
//! letters it shows (docs/todo-claude.md/CL3).
//!
//! `alacritty_terminal` reads what the program writes into a grid of letters
//! and answers its questions; `terminal_lines` says which of its lines are in
//! view. `terminal_draw` draws them, and `terminal_keys` says what the program
//! hears of the keys and the mouse.
//!
//! A thread starts the program and reads what it writes, so neither a slow
//! start nor one that writes much holds up the window. The terminal goes on
//! while no pane shows it.
//!
//! One of an earlier run comes back with its program, when a keeper ran it
//! while Storvald restarted (`keeper`): what it wrote last is read again. Else
//! with its last lines over a new program (`kept_terminals`).

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use alacritty_terminal::event::{Event, EventListener, WindowSize};
use alacritty_terminal::grid::Dimensions;
use alacritty_terminal::index::{Column, Line, Point, Side as LetterSide};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::TermMode;
use alacritty_terminal::term::cell::Flags;
use turbodot::Waker;
use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, Key, Mods, PointEpx, RectEpx, SizeEpx, SurfaceCommands};
use turbodot::prelude::{Epx, PxPerEpx};

use crate::claude_code::ProgramStart;
use crate::kept_terminals::{KeptText, OpenTerminal};
use crate::programs::{Console, ConsoleSize, FromConsole, HearConsole, Programs};
use crate::run_code::Shell;
use crate::terminal_draw::{LetterGrid, PAD, draw, numbered, thumb};
use crate::terminal_keys::{Asked, MouseAct, key_bytes, mouse_bytes, paste_bytes};
use crate::terminal_lines::Lines;

/// What a console that shows its screen again (`Console::shows_itself_again`)
/// begins with: back to the first letter.
const SHOWN_AGAIN: &[u8] = b"\x1b[H";

/// How long such a console may take until it shows its screen again.
const LONGEST_ANSWER: Duration = Duration::from_millis(100);

/// How long nothing more has come when all of that screen is there.
const REST_OF_ANSWER: Duration = Duration::from_millis(5);

/// How long after its letters last got another size a terminal's program hears
/// how many fit now.
const ZOOM_RESTS_AFTER: Duration = Duration::from_millis(250);

/// How long after a key, the mouse or a new size a program's writing counts as
/// its answer to that.
const ANSWERS_WITHIN: Duration = Duration::from_millis(300);

/// How long a program that works rests at most between two writings: Claude
/// Code counts the seconds on its screen.
const RESTS_AT_MOST: Duration = Duration::from_secs(3);

/// How long a program writes by itself before that counts as work: it draws
/// its screen once in less.
const WORKS_AFTER: Duration = Duration::from_secs(1);

/// How many pieces of what the program wrote wait to be read. One that writes
/// faster waits itself.
const PIECES_AHEAD: usize = 16;

/// How many lines one notch of the wheel scrolls.
const LINES_A_NOTCH: f32 = 3.0;

/// How many lines a link's address may go on over, up and down.
const LINES_OF_A_LINK: usize = 20;

/// What the path of a terminal's pane begins with. No file's path does: `:`
/// comes after a drive's letter alone.
const PATH_START: &str = "terminal:";

/// The path of the pane of the terminal with the number `id`, among the open
/// files.
pub fn terminal_path(id: u32) -> String {
    format!("{PATH_START}{id}")
}

/// The number of the terminal whose pane has the path `path`.
pub fn terminal_of_path(path: &str) -> Option<u32> {
    path.strip_prefix(PATH_START)?.parse().ok()
}

/// Hands on what `alacritty_terminal` asks for while it reads.
struct Asks(Sender<Event>);

impl EventListener for Asks {
    fn send_event(&self, event: Event) {
        // An error: the terminal is gone.
        let _ = self.0.send(event);
    }
}

impl Dimensions for ConsoleSize {
    fn total_lines(&self) -> usize {
        self.screen_lines()
    }

    fn screen_lines(&self) -> usize {
        usize::from(self.lines)
    }

    fn columns(&self) -> usize {
        usize::from(self.columns)
    }
}

/// Finds the program of a terminal. Called on a thread: it may look through
/// folders, and ask another program.
///
/// Returns why there is none to start, in words for the person.
pub type FindStart = Box<dyn FnOnce() -> Result<ProgramStart, String> + Send>;

/// What a terminal begins with once a pane shows it.
pub struct Begin {
    pub find: FindStart,
    /// It was open as Storvald was closed.
    pub is_of_earlier_run: bool,
    /// What it showed then.
    pub kept: Option<KeptText>,
}

impl Begin {
    /// With the program `start`, and no line yet.
    pub fn with(start: ProgramStart) -> Begin {
        Begin::finding(move || Ok(start))
    }

    /// With the program `find` finds, and no line yet.
    pub fn finding(find: impl FnOnce() -> Result<ProgramStart, String> + Send + 'static) -> Begin {
        Begin { find: Box::new(find), is_of_earlier_run: false, kept: None }
    }
}

/// How the program of a terminal is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Run {
    /// It starts once a pane shows the terminal: a program draws itself for
    /// the size it starts with.
    Waits,
    Starts,
    Runs,
    /// It has ended, or did not start. Not empty: why, when that was no plain
    /// end.
    Ended(String),
}

/// When a program wrote, and when the person last told it something.
///
/// Needed to tell a program that works from one that answers the person: both
/// write.
#[derive(Clone, Copy, Debug, Default)]
struct Writing {
    /// When it last heard a key, the mouse or a new size.
    told_at: Option<Instant>,
    /// The writing it does by itself, with no longer rest than
    /// `RESTS_AT_MOST`: when that began, and when it wrote last.
    by_itself: Option<(Instant, Instant)>,
}

impl Writing {
    /// It wrote something at `now`.
    fn wrote(&mut self, now: Instant) {
        if self.told_at.is_some_and(|told_at| now.duration_since(told_at) < ANSWERS_WITHIN) {
            return;
        }
        let began: Instant = self.by_itself.filter(|(_, last)| now.duration_since(*last) <= RESTS_AT_MOST).map_or(now, |(began, _)| began);
        self.by_itself = Some((began, now));
    }

    /// Whether it works at `now`: it writes on, and nobody told it anything.
    fn is_work(&self, now: Instant) -> bool {
        self.by_itself.is_some_and(|(began, last)| last.duration_since(began) >= WORKS_AFTER && now.duration_since(last) <= RESTS_AT_MOST)
    }
}

struct State {
    /// `None` once it has begun.
    begin: Option<Begin>,
    lines: Lines<Asks>,
    asks: Receiver<Event>,
    console: Option<Box<dyn Console>>,
    /// The program's id, once it has started.
    pid: Option<u32>,
    size: ConsoleSize,
    /// How large its pane has room for it to be: its size soon (`follow_pane`).
    fits: ConsoleSize,
    /// Until when the console may still show its screen again for `size`.
    answers_until: Option<Instant>,
    /// Where its letters are in its pane, and how large.
    grid: LetterGrid,
    /// When the letters last got another size (`fit`).
    grid_changed_at: Option<Instant>,
    run: Run,
    /// What the person typed before the program had started: its first words.
    typed_early: Vec<u8>,
    /// The person typed into it: only then are its lines worth keeping. A shell
    /// they only looked at would come back with one more greeting each time.
    is_used: bool,
    /// The person began a line that they did not send yet.
    is_line_begun: bool,
    /// The shell may be in another folder than it started in.
    may_have_left_folder: bool,
    /// Its lines changed since they were kept last (`lines_to_keep`).
    is_keep_due: bool,
    /// A text the program put on the clipboard.
    copied: Option<String>,
    /// The wheel's turn that was not yet a whole line.
    turned: f32,
    /// When the program wrote last.
    wrote_at: Option<Instant>,
    writing: Writing,
    /// A pane gave it a size (`fit`).
    has_pane_size: bool,
    /// What comes next is what the program wrote before a restart, read again:
    /// what it asked then was answered then.
    is_reading_again: bool,
}

/// A terminal Storvald opened. Shared by the pane that shows it and the
/// thread that reads what its program writes.
pub struct Terminal {
    /// The folder of the project it was opened in.
    pub project: PathBuf,
    /// Its number among the terminals of this run of Storvald: its row and
    /// its pane are known by it.
    pub id: u32,
    /// What its row says: its program's name.
    pub title: String,
    /// When it was opened (`22:14`).
    pub opened: String,
    /// The folder's name of the session it was opened for (`Session`).
    /// `None`: a terminal of the person's own.
    pub session: Option<String>,
    /// The person typed `claude` into its shell, and that still ran when Claude
    /// Code's sessions were last looked at (`SessionWatch`).
    has_typed_claude: AtomicBool,
    state: Mutex<State>,
    /// What it shows changed since `take_news`.
    has_news: AtomicBool,
}

impl Terminal {
    /// The terminal `open` of the project in the folder `project`. It begins
    /// with `begin` once a pane shows it (`fit`).
    pub fn new(project: PathBuf, open: OpenTerminal, begin: Begin) -> Arc<Terminal> {
        let size: ConsoleSize = ConsoleSize { columns: 80, lines: 24 };
        let (to_us, asks) = mpsc::channel();
        let may_have_left_folder: bool = begin.is_of_earlier_run;
        let state: State = State { begin: Some(begin), lines: Lines::new(size, Asks(to_us)), asks, console: None, pid: None, size, fits: size, answers_until: None, grid: LetterGrid::new(PxPerEpx(1.0), 1.0), grid_changed_at: None, run: Run::Waits, typed_early: Vec::new(), is_used: false, is_line_begun: false, may_have_left_folder, is_keep_due: false, copied: None, turned: 0.0, wrote_at: None, writing: Writing::default(), has_pane_size: false, is_reading_again: false };
        let OpenTerminal { id, title, opened, session } = open;
        Arc::new(Terminal { project, id, title, opened, session, has_typed_claude: AtomicBool::new(false), state: Mutex::new(state), has_news: AtomicBool::new(false) })
    }

    /// What its program is known by in a keeper (`Programs::attach_console`).
    pub fn keeper_key(&self) -> String {
        format!("terminal:{}", self.id)
    }

    /// What is kept of it for the next run, but for its lines.
    pub fn as_open(&self) -> OpenTerminal {
        OpenTerminal { id: self.id, title: self.title.clone(), opened: self.opened.clone(), session: self.session.clone() }
    }

    /// Its last `most` lines, when the person used it and they changed since
    /// the last call; `None` when what was kept of it still holds.
    ///
    /// None of a session's either: Claude Code shows its talk again itself.
    pub fn lines_to_keep(&self, most: usize) -> Option<String> {
        let mut state = self.state();
        (self.session.is_none() && std::mem::take(&mut state.is_keep_due)).then(|| state.lines.written(most))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// How its program is.
    pub fn run(&self) -> Run {
        self.state().run.clone()
    }

    /// Whether it was open in an earlier run, and no pane has shown it since.
    pub fn is_asleep(&self) -> bool {
        self.state().begin.as_ref().is_some_and(|begin| begin.is_of_earlier_run)
    }

    pub fn has_ended(&self) -> bool {
        matches!(self.state().run, Run::Ended(_))
    }

    /// Whether the program wrote something in the last `time`.
    pub fn wrote_within(&self, time: Duration) -> bool {
        self.state().wrote_at.is_some_and(|at| at.elapsed() <= time)
    }

    /// Whether Claude Code runs in it: it is a session's, or the person typed
    /// `claude` into its shell.
    ///
    /// Gotcha: Storvald hears of a typed one, and of its end, at the next look
    /// at the sessions, while the project's page follows them.
    pub fn has_claude(&self) -> bool {
        self.session.is_some() || self.has_typed_claude.load(Ordering::Relaxed)
    }

    /// Notes whether the person typed `claude` into its shell and that runs.
    pub fn note_typed_claude(&self, does_run: bool) {
        self.has_typed_claude.store(does_run, Ordering::Relaxed);
    }

    /// Whether Claude works in it: Claude Code runs there, and writes by
    /// itself.
    ///
    /// Needed for the ring on a project's tab (`ShellPage`), in each frame
    /// and for a project that does not show: Claude Code's own list of its
    /// sessions takes a program to ask, and only a page in view has it.
    ///
    /// Gotcha: false in the first second of a turn, and true for three more
    /// after one. While the person types or moves the mouse over it without a
    /// rest, it turns false.
    pub fn is_claude_at_work(&self) -> bool {
        let state = self.state();
        self.has_claude() && state.run == Run::Runs && state.writing.is_work(Instant::now())
    }

    /// The program's id, once it has started. It stays after the end, when
    /// the OS may give it to another program.
    pub fn pid(&self) -> Option<u32> {
        self.state().pid
    }

    /// Fits the letters, at `zoom`, into a Surface of the size `size` on a
    /// screen with `px_per_epx` pixels per epx, and has it begin when it has
    /// not yet: `waker` wakes the window as it shows something new.
    ///
    /// Returns whether anything changed.
    pub fn fit(self: &Arc<Terminal>, programs: &Arc<dyn Programs>, waker: &Waker, size: SizeEpx, px_per_epx: PxPerEpx, zoom: f32) -> bool {
        let mut grid: LetterGrid = LetterGrid::new(px_per_epx, zoom);
        let mut state = self.state();
        let had_pane_size: bool = std::mem::replace(&mut state.has_pane_size, true);
        state.fits = grid.console_size(size);
        if let Some(line) = state.lines.cursor_in_view() {
            grid.show_line(line, size.h);
        }
        let before: LetterGrid = std::mem::replace(&mut state.grid, grid);
        let Some(begin) = state.begin.take() else {
            if had_pane_size && before.letter != grid.letter {
                state.grid_changed_at = Some(Instant::now());
            }
            return state.follow_pane() || before != grid;
        };
        let size: ConsoleSize = state.fits;
        (state.size, state.grid.up) = (size, Epx::ZERO);
        state.lines.resize(size);
        self.begin_with(&mut state, begin, programs, waker);
        true
    }

    /// Has a terminal of an earlier run whose program a keeper ran while
    /// Storvald restarted go on, with no pane yet: it goes on reading what
    /// that program writes.
    pub fn go_on(self: &Arc<Terminal>, programs: &Arc<dyn Programs>, waker: &Waker) {
        let mut state = self.state();
        if let Some(begin) = state.begin.take() {
            self.begin_with(&mut state, begin, programs, waker);
        }
    }

    /// Begins with `begin` on a thread, unless it was closed before.
    fn begin_with(self: &Arc<Terminal>, state: &mut State, begin: Begin, programs: &Arc<dyn Programs>, waker: &Waker) {
        // Closed before any pane showed it.
        if state.run != Run::Waits {
            return;
        }
        state.run = Run::Starts;
        let (terminal, programs, waker): (Arc<Terminal>, Arc<dyn Programs>, Waker) = (self.clone(), programs.clone(), waker.clone());
        if let Err(why) = std::thread::Builder::new().name("storvald-terminal".to_string()).spawn(move || terminal.live(begin, &*programs, &waker)) {
            state.run = Run::Ended(why.to_string());
        }
    }

    /// Goes on with the program of an earlier run when a keeper ran it on;
    /// else shows the lines of that run, starts the program anew. Then reads
    /// what it writes until it ends.
    fn live(&self, begin: Begin, programs: &dyn Programs, waker: &Waker) {
        let (to_reader, heard) = mpsc::sync_channel(PIECES_AHEAD);
        let hear = || -> HearConsole {
            let to_reader = to_reader.clone();
            Box::new(move |said: FromConsole| {
                // An error: the thread that reads is gone.
                let _ = to_reader.send(said);
            })
        };
        let kept: Option<(Box<dyn Console>, ConsoleSize)> = if begin.is_of_earlier_run { programs.attach_console(&self.keeper_key(), hear()) } else { None };
        let has_started: bool = match kept {
            Some((console, size)) => {
                let mut state = self.state();
                // Read again at the size it was written for; a pane's own
                // comes after (`follow_pane`).
                let fits: ConsoleSize = if state.has_pane_size { state.fits } else { size };
                (state.size, state.fits, state.is_reading_again) = (size, fits, true);
                state.lines.resize(size);
                state.take_console(Ok(console), size)
            }
            None => {
                if let Some(text) = begin.kept.and_then(KeptText::read) {
                    self.state().lines.put_back(&text);
                    self.tell(waker);
                }
                let size: ConsoleSize = self.state().size;
                let started: Result<Box<dyn Console>, String> = (begin.find)().and_then(|start| programs.start_on_console(&self.keeper_key(), &start, size, hear()));
                self.state().take_console(started, size)
            }
        };
        drop(to_reader);
        self.tell(waker);
        if has_started {
            self.follow(&heard, waker);
        }
    }

    /// Says that what it shows changed.
    ///
    /// Needed once for all that comes until the next frame, which shows all of
    /// it. The end is said by itself: where no pane shows the terminal, nobody
    /// took the news before it.
    fn tell(&self, waker: &Waker) {
        let is_news: bool = !self.has_news.swap(true, Ordering::AcqRel);
        if is_news || self.has_ended() {
            waker.wake();
        }
    }

    /// Gives the program the size its pane has by now (`fit`), when that had to
    /// wait.
    ///
    /// Returns whether it got it.
    pub fn follow_pane(&self) -> bool {
        self.state().follow_pane()
    }

    /// Whether its pane has a size that the program has not got yet.
    pub fn is_behind_its_pane(&self) -> bool {
        let state = self.state();
        state.fits != state.size
    }

    /// Reads what the program writes until it ends.
    ///
    /// Gotcha: a program can ask that nothing shows before it has drawn all
    /// of a picture. `alacritty_terminal` then holds what comes until the end
    /// of it; when none comes in time, this has it show what there is.
    fn follow(&self, heard: &Receiver<FromConsole>, waker: &Waker) {
        loop {
            let until: Option<Instant> = self.state().lines.held_until();
            let said: Result<FromConsole, RecvTimeoutError> = match until {
                Some(until) => heard.recv_timeout(until.saturating_duration_since(Instant::now())),
                None => heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let mut guard = self.state();
            let state: &mut State = &mut guard;
            match said {
                // What it wrote before a restart, read again: its questions
                // were answered then.
                Ok(FromConsole::Wrote(bytes)) if std::mem::take(&mut state.is_reading_again) => {
                    state.lines.read(&bytes);
                    state.lines.show_held();
                    while state.asks.try_recv().is_ok() {}
                    state.follow_pane();
                }
                Ok(FromConsole::Wrote(bytes)) => {
                    let now: Instant = Instant::now();
                    state.wrote_at = Some(now);
                    state.writing.wrote(now);
                    state.lines.read(&bytes);
                    state.is_keep_due |= state.is_used;
                    state.hear_answer(&bytes);
                }
                Ok(FromConsole::Ended(why)) => {
                    state.console = None;
                    // One that was closed (`close`) ended as it was asked to.
                    if state.run == Run::Runs {
                        state.run = Run::Ended(why);
                    }
                }
                Err(RecvTimeoutError::Timeout) => state.lines.show_held(),
                Err(RecvTimeoutError::Disconnected) => return,
            }
            state.answer();
            let has_ended: bool = matches!(state.run, Run::Ended(_));
            drop(guard);
            self.tell(waker);
            if has_ended {
                return;
            }
        }
    }

    /// Whether what it shows changed since the last call.
    pub fn take_news(&self) -> bool {
        self.has_news.swap(false, Ordering::AcqRel)
    }

    /// A text the program put on the clipboard, once.
    pub fn take_copied(&self) -> Option<String> {
        self.state().copied.take()
    }

    /// Ends the program, and all it started on its console.
    pub fn close(&self) {
        let mut state = self.state();
        (state.console, state.run) = (None, Run::Ended(String::new()));
    }

    /// The person pressed `key`.
    pub fn key(&self, key: Key, mods: Mods) {
        let mut state = self.state();
        let bytes: Vec<u8> = key_bytes(key, mods, state.asked());
        let does_send: bool = key == Key::Enter;
        state.is_line_begun = !does_send && (state.is_line_begun || !bytes.is_empty());
        state.may_have_left_folder |= does_send;
        state.type_in(bytes);
    }

    /// Whether its shell may be in another folder than the one it started in:
    /// the person sent it a line, or commands that go elsewhere were typed.
    ///
    /// Needed because no shell says where it is.
    pub fn may_have_left_folder(&self) -> bool {
        self.state().may_have_left_folder
    }

    /// Types `commands`, one line or several, and Enter into `shell`, for a
    /// press on "Run" over a block of commands. `leaves_folder`: the shell may
    /// be in another folder after them.
    ///
    /// Empties the line first where the person began one: the commands would
    /// become its end.
    pub fn type_commands(&self, commands: &str, shell: Shell, leaves_folder: bool) {
        let mut state = self.state();
        let asked: Asked = state.asked();
        let mut bytes: Vec<u8> = Vec::new();
        if std::mem::take(&mut state.is_line_begun) {
            shell.empties_line_with().iter().for_each(|letter| bytes.extend(key_bytes(Key::Char(*letter), Mods::CTRL, asked)));
        }
        bytes.extend(if commands.contains('\n') { paste_bytes(commands, asked) } else { commands.as_bytes().to_vec() });
        bytes.push(b'\r');
        state.may_have_left_folder = leaves_folder;
        state.type_in(bytes);
    }

    /// Types `line` and Enter, for the person. Before the program has started it
    /// is its first words.
    pub fn type_line(&self, line: &str) {
        self.state().type_in(format!("{line}\r").into_bytes());
    }

    /// The person pasted `text`. `None`: there was no text to paste; the
    /// program hears the key itself, with which Claude Code takes a picture.
    pub fn paste(&self, text: Option<&str>) {
        let mut state = self.state();
        let bytes: Vec<u8> = match text {
            Some(text) => paste_bytes(text, state.asked()),
            None => key_bytes(Key::Char('v'), Mods::CTRL, state.asked()),
        };
        // Its lines may have been sent already.
        (state.is_line_begun, state.may_have_left_folder) = (true, true);
        state.type_in(bytes);
    }

    /// Tells the program that its terminal got the keyboard, or lost it, when
    /// it asked to hear that.
    pub fn tell_focus(&self, is_focused: bool) {
        let mut state = self.state();
        if state.mode().contains(TermMode::FOCUS_IN_OUT) {
            state.tell_of_person(if is_focused { b"\x1b[I".to_vec() } else { b"\x1b[O".to_vec() });
        }
    }

    /// The letter at `at`, a place in the Surface: its column and its line in
    /// view, the nearest one for a place beside the letters.
    pub fn letter_at(&self, at: PointEpx) -> (usize, usize) {
        let state = self.state();
        state.grid.letter_at(at, state.size)
    }

    /// Whether the program fills the screen, as an editor does: keys that mean
    /// something to Storvald elsewhere are its own.
    pub fn does_program_fill_screen(&self) -> bool {
        self.state().lines.fills_the_screen()
    }

    /// Whether the program asked to hear what the mouse does.
    pub fn hears_the_mouse(&self) -> bool {
        self.state().mode().intersects(TermMode::MOUSE_MODE)
    }

    /// Tells the program what the mouse did at `at`, when it asked to hear
    /// that.
    pub fn mouse(&self, act: MouseAct, at: PointEpx, mods: Mods) {
        let (column, line): (usize, usize) = self.letter_at(at);
        let mut state = self.state();
        let heard: TermMode = match act {
            MouseAct::Drag(_) => TermMode::MOUSE_DRAG | TermMode::MOUSE_MOTION,
            MouseAct::Move => TermMode::MOUSE_MOTION,
            _ => TermMode::MOUSE_MODE,
        };
        if state.mode().intersects(heard) {
            // Over lines that scrolled away: the first one the program has.
            let line: usize = state.lines.line(line).0.max(0) as usize;
            let bytes: Vec<u8> = mouse_bytes(act, column, line, mods, state.asked());
            state.tell_of_person(bytes);
        }
    }

    /// The wheel turned by `notches` over `at`. The program hears it when it
    /// asked to; one that fills the screen gets arrows; else the lines that
    /// scrolled away come back.
    pub fn wheel(&self, at: PointEpx, notches: f32, mods: Mods) {
        let mut state = self.state();
        state.turned += notches * LINES_A_NOTCH;
        let lines: i32 = state.turned.trunc() as i32;
        state.turned -= lines as f32;
        if lines == 0 {
            return;
        }
        let mode: TermMode = state.mode();
        if mode.intersects(TermMode::MOUSE_MODE) && !mods.shift {
            drop(state);
            // One for a notch: how many lines that is, the program knows.
            for _ in 0..lines.unsigned_abs().div_ceil(LINES_A_NOTCH as u32) {
                self.mouse(if lines > 0 { MouseAct::WheelUp } else { MouseAct::WheelDown }, at, mods);
            }
        } else if mode.contains(TermMode::ALT_SCREEN | TermMode::ALTERNATE_SCROLL) {
            let arrow: Vec<u8> = key_bytes(if lines > 0 { Key::Up } else { Key::Down }, Mods::NONE, state.asked());
            state.tell_of_person(arrow.repeat(lines.unsigned_abs() as usize));
        } else {
            state.scroll(lines);
        }
    }

    /// Scrolls one view's length back (`is_back`) or on.
    ///
    /// Returns false, with nothing done, for a program that fills the screen:
    /// no line of it scrolled away, and the key is its own.
    pub fn scroll_a_view(&self, is_back: bool) -> bool {
        let mut state = self.state();
        if state.lines.fills_the_screen() {
            return false;
        }
        let lines: i32 = i32::from(state.size.lines);
        state.scroll(if is_back { lines } else { -lines });
        true
    }

    /// The place of the scroll thumb in a Surface of the size `size`. `None`
    /// while no line scrolled away.
    pub fn thumb(&self, size: SizeEpx) -> Option<RectEpx> {
        thumb(&self.state().lines, size)
    }

    /// Scrolls so that the thumb's top is at `top`, in a Surface of the size
    /// `size`.
    pub fn drag_thumb(&self, top: Epx, size: SizeEpx) {
        let mut state = self.state();
        let Some(thumb) = thumb(&state.lines, size) else { return };
        let way: Epx = size.h - thumb.h;
        let back: f32 = (1.0 - top / way).clamp(0.0, 1.0) * state.lines.furthest_back() as f32;
        state.lines.scroll_back_to(back.round() as usize);
    }

    /// Starts a selection at `at`. `presses`: how many in a row, where two
    /// select a word and three a line.
    pub fn select_from(&self, at: PointEpx, presses: u32) {
        let kind: SelectionType = match presses {
            0 | 1 => SelectionType::Simple,
            2 => SelectionType::Semantic,
            _ => SelectionType::Lines,
        };
        let (point, side): (Point, LetterSide) = self.place_at(at);
        self.state().lines.select(Some(Selection::new(kind, point, side)));
    }

    /// Takes the selection on to `at`. Above the letters or under them, the
    /// lines scroll.
    pub fn select_to(&self, at: PointEpx) {
        let State { size, grid, .. } = *self.state();
        let bottom: Epx = PAD + grid.letter.h * f32::from(size.lines) - grid.up;
        let scrolled: i32 = i32::from(at.y < PAD) - i32::from(at.y > bottom);
        if scrolled != 0 {
            self.state().scroll(scrolled);
        }
        let (point, side): (Point, LetterSide) = self.place_at(at);
        if let Some(selection) = self.state().lines.selection_mut() {
            selection.update(point, side);
        }
    }

    pub fn select_nothing(&self) {
        self.state().lines.select(None);
    }

    /// The text that is selected; `None` when nothing is.
    pub fn selected(&self) -> Option<String> {
        self.state().lines.term().selection_to_string().filter(|text| !text.is_empty())
    }

    /// The letter at `at` among all the lines there are, and its side that is
    /// nearer.
    fn place_at(&self, at: PointEpx) -> (Point, LetterSide) {
        let (column, line): (usize, usize) = self.letter_at(at);
        let state = self.state();
        let is_right: bool = at.x - PAD - state.grid.letter.w * column as f32 > state.grid.letter.w / 2.0;
        (Point::new(state.lines.line(line), Column(column)), if is_right { LetterSide::Right } else { LetterSide::Left })
    }

    /// The address of the link at `at`: one the program wrote as a link, else
    /// a web address among the letters.
    pub fn link_at(&self, at: PointEpx) -> Option<String> {
        let (point, _) = self.place_at(at);
        let state = self.state();
        let grid = state.lines.term().grid();
        if let Some(link) = grid[point].hyperlink() {
            return Some(link.uri().to_string());
        }
        // A line the person sees folded is one to the program.
        let last: Column = grid.last_column();
        let goes_on = |line: Line| grid[line][last].flags.contains(Flags::WRAPLINE);
        let (mut from, mut to): (Line, Line) = (point.line, point.line);
        for _ in 0..LINES_OF_A_LINK {
            if from > grid.topmost_line() && goes_on(from - 1) {
                from -= 1;
            }
            if to < grid.bottommost_line() && goes_on(to) {
                to += 1;
            }
        }
        let letters: Vec<char> = (from.0..=to.0).flat_map(|line| (0..=last.0).map(move |column| Point::new(Line(line), Column(column)))).map(|at| grid[at].c).collect();
        let pressed: usize = (point.line.0 - from.0) as usize * (last.0 + 1) + point.column.0;
        link_in(&letters, pressed)
    }

    /// Draws its letters into `out`. `is_focused`: it has the keyboard, and
    /// its cursor is filled. `selected`: the color behind selected letters.
    pub fn draw(&self, is_focused: bool, selected: Color_Straight_Srgb_4xU8_RGBA, out: &mut SurfaceCommands<'_>) {
        let state = self.state();
        draw(&state.lines, state.grid, is_focused, selected, out);
    }

    /// The lines in view as text, with nothing after their last letters.
    pub fn text(&self) -> String {
        let state = self.state();
        let grid = state.lines.term().grid();
        let offset: i32 = grid.display_offset() as i32;
        let mut lines: Vec<String> = vec![String::new(); state.size.screen_lines()];
        for cell in grid.display_iter().filter(|cell| !cell.flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER)) {
            if let Some(line) = lines.get_mut((cell.point.line.0 + offset) as usize) {
                line.push(cell.c);
            }
        }
        lines.iter().map(|line| line.trim_end()).collect::<Vec<_>>().join("\n").trim_end().to_string()
    }
}

impl State {
    fn mode(&self) -> TermMode {
        *self.lines.term().mode()
    }

    /// Takes the console `started`, whose program began `size` large, and hands
    /// it what came meanwhile: the pane's new size, and what was typed.
    ///
    /// Returns whether its program runs: not when the terminal was closed since.
    fn take_console(&mut self, started: Result<Box<dyn Console>, String>, size: ConsoleSize) -> bool {
        if self.run != Run::Starts {
            return false;
        }
        let console: Box<dyn Console> = match started {
            Ok(console) => console,
            Err(why) => {
                self.run = Run::Ended(why);
                return false;
            }
        };
        if self.size != size {
            console.resize(self.size);
        }
        if !self.typed_early.is_empty() {
            console.write(std::mem::take(&mut self.typed_early));
        }
        (self.pid, self.console, self.run) = (Some(console.pid()), Some(console), Run::Runs);
        true
    }

    /// Makes the program's screen as large as its pane has room for. Returns
    /// whether it did: not while the console still shows its screen again for
    /// the size before, nor while the person zooms the letters. The program
    /// draws itself anew for each size, so it hears of one, once the zoom rests.
    ///
    /// Needed because that screen is as wide and high as the size before: read
    /// after the next one, its lines would be folded once more, and those that
    /// do not fit would scroll away and be there twice.
    fn follow_pane(&mut self) -> bool {
        if self.fits == self.size || self.answers_until.is_some_and(|until| Instant::now() < until) || self.grid_changed_at.is_some_and(|at| at.elapsed() < ZOOM_RESTS_AFTER) {
            return false;
        }
        self.size = self.fits;
        self.lines.resize(self.size);
        self.grid.up = Epx::ZERO;
        if let Some(console) = &self.console {
            console.resize(self.size);
            self.writing.told_at = Some(Instant::now());
            self.answers_until = console.shows_itself_again().then(|| Instant::now() + LONGEST_ANSWER);
        }
        true
    }

    /// The console wrote `bytes`: perhaps its screen again, or a part of it.
    fn hear_answer(&mut self, bytes: &[u8]) {
        if self.answers_until.is_some() && bytes.windows(SHOWN_AGAIN.len()).any(|word| word == SHOWN_AGAIN) {
            self.answers_until = Some(Instant::now() + REST_OF_ANSWER);
        }
    }

    /// Scrolls `lines` lines back, or on when less than 0.
    fn scroll(&mut self, lines: i32) {
        let back: usize = self.lines.back().saturating_add_signed(lines as isize);
        self.lines.scroll_back_to(back);
    }

    /// What the program asked for of keys, pastes and the mouse.
    fn asked(&self) -> Asked {
        let mode: TermMode = self.mode();
        Asked { app_cursor: mode.contains(TermMode::APP_CURSOR), marked_paste: mode.contains(TermMode::BRACKETED_PASTE), mouse_numbers: mode.contains(TermMode::SGR_MOUSE) }
    }

    /// Tells the program what the person did: a key, the mouse, the keyboard
    /// that comes or goes.
    fn tell_of_person(&mut self, bytes: Vec<u8>) {
        if !bytes.is_empty() {
            self.writing.told_at = Some(Instant::now());
        }
        self.write(bytes);
    }

    fn write(&self, bytes: Vec<u8>) {
        if let Some(console) = self.console.as_ref().filter(|_| !bytes.is_empty()) {
            console.write(bytes);
        }
    }

    /// Hands the program what the person typed: the last lines show, and
    /// nothing is selected any more.
    fn type_in(&mut self, bytes: Vec<u8>) {
        self.lines.select(None);
        self.lines.show_end();
        self.is_used |= !bytes.is_empty();
        if matches!(self.run, Run::Waits | Run::Starts) {
            self.typed_early.extend(bytes);
        } else {
            self.tell_of_person(bytes);
        }
    }

    /// Carries out what the program asked the terminal for.
    fn answer(&mut self) {
        while let Ok(ask) = self.asks.try_recv() {
            let words: String = match ask {
                Event::PtyWrite(words) => words,
                Event::ColorRequest(at, words) => words(self.lines.term().colors()[at].unwrap_or_else(|| numbered(at))),
                Event::TextAreaSizeRequest(words) => words(WindowSize { num_lines: self.size.lines, num_cols: self.size.columns, cell_width: self.grid.letter.w.0 as u16, cell_height: self.grid.letter.h.0 as u16 }),
                // The other way round, a program that wants to read the
                // clipboard, gets no answer: what the person copied elsewhere
                // is not for it.
                Event::ClipboardStore(_, text) => {
                    self.copied = Some(text);
                    continue;
                }
                _ => continue,
            };
            self.write(words.into_bytes());
        }
    }
}

/// The web address in `letters` that has the letter `at`.
fn link_in(letters: &[char], at: usize) -> Option<String> {
    let is_outside = |letter: &char| letter.is_whitespace() || letter.is_control() || "\"'`<>|{}\\^".contains(*letter);
    let from: usize = letters[..at].iter().rposition(is_outside).map_or(0, |before| before + 1);
    let to: usize = letters[at..].iter().position(is_outside).map_or(letters.len(), |after| at + after);
    let word: String = letters[from..to].iter().collect();
    let start: usize = ["https://", "http://"].iter().filter_map(|start| word.find(start)).min()?;
    let address: &str = word[start..].trim_end_matches(['.', ',', ';', ':', '!', '?', ')', ']', '*', '_']);
    // Pressed on it, not on what stands before it.
    let begins: usize = from + word[..start].chars().count();
    (begins..begins + address.chars().count()).contains(&at).then(|| address.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_terminals_pane_has_a_path_no_file_has() {
        assert_eq!(terminal_of_path(&terminal_path(7)), Some(7));
        for path in ["src/main.rs", "terminal:", "terminal:a", "C:/terminal:7"] {
            assert_eq!(terminal_of_path(path), None, "{path}");
        }
    }

    /// A program that writes on by itself works. One that answers each key
    /// does not, nor one that draws its screen once; a rest ends the work.
    #[test]
    fn writing_with_nobody_at_the_keyboard_is_work() {
        let start: Instant = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);
        let mut writing: Writing = Writing::default();
        for ms in (0..=1000).step_by(100) {
            assert!(!writing.is_work(at(ms)), "{ms} ms: it may draw its screen");
            writing.wrote(at(ms));
        }
        assert!(writing.is_work(at(1000)));
        // The seconds alone change.
        writing.wrote(at(2900));
        assert_eq!([5900, 5901].map(|ms| writing.is_work(at(ms))), [true, false], "it rests");
        writing.wrote(at(6000));
        assert!(!writing.is_work(at(6000)), "one more writing after the rest");

        let mut typed_in: Writing = Writing::default();
        for ms in (0..4000).step_by(200) {
            typed_in.told_at = Some(at(ms));
            typed_in.wrote(at(ms + 20));
            typed_in.wrote(at(ms + 120));
            assert!(!typed_in.is_work(at(ms + 120)), "{ms} ms: it shows what the person types");
        }
    }

    #[test]
    fn a_web_address_is_found_among_the_letters() {
        let text: Vec<char> = "see (https://example.com/a_b?c=1), or http://example.com.  x".chars().collect();
        let at = |part: &str| text.iter().collect::<String>().find(part).expect("in the text");
        assert_eq!(link_in(&text, at("example.com/a_b")).as_deref(), Some("https://example.com/a_b?c=1"));
        assert_eq!(link_in(&text, at("http://")).as_deref(), Some("http://example.com"));
        assert_eq!([link_in(&text, 0), link_in(&text, at("(https")), link_in(&text, at(", or")), link_in(&text, text.len() - 1)], [None, None, None, None]);
    }
}
