//! A project that runs live: starts its program, sends each change into it,
//! and says what happens.
//!
//! Where the last session kept the program (`Last`), it runs within a moment,
//! as it was then, and the project is read behind it. What changed since, and
//! what changes meanwhile, shows after that. A program without a window that is
//! another one now starts when the project is read.
//!
//! `rinko run` prints what it says for a person (`show`), or as JSON lines for a
//! program that runs Rinko, such as an editor (`rinko_talk`).

mod as_built;
mod build;
mod left_out;
mod not_shown;
mod printed;
mod program;
mod quiet_compile;
mod reading;
mod show;
#[cfg(test)]
pub(crate) mod tests;

use std::collections::BTreeMap;
use std::mem;
use std::path::{Path, PathBuf};
use std::process::{ChildStderr, ChildStdout};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use rinko_player::message::{Asked, ToPlayer};

use crate::ask::Door;
use crate::memory;
use crate::player::{Player, Said};
use crate::project::{CargoNews, LiveTexts, NewCrates, Opening, Options, Project, Start, Update, Values, why_again};
use crate::refusal::take_fault;
use crate::watch::{Gathered, Watch};

use not_shown::NotShown;

pub use build::build;
pub use rinko_talk::run::{Answer, Ask, News, Question};
pub use show::show;

use printed::Printed;
use quiet_compile::QuietCompile;

/// `runs`: a program runs already, with the code it had before.
fn news_of(opening: Opening<'_>, runs: bool) -> News {
    match opening {
        Opening::Step(step) if runs => News::ChangesWait(Some(step.to_string())),
        Opening::Step(step) => News::Step(step.to_string()),
        Opening::Cargo(CargoNews::Line(line)) => News::CargoSays(line.to_string()),
        Opening::Cargo(CargoNews::Built { done, of }) => News::Builds { done, of },
    }
}

/// What a session can be told: an `Ask`, and more by the door.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum AnyAsk {
    SetText { file: PathBuf, text: String },
    ForgetText { file: PathBuf },
    StartAgain,
    Stop,
    /// Words for the program (`ask`). The door hears the answer.
    ToProgram(Asked),
    /// As `ToProgram`, and the answer is news (`News::Answered`), one for each.
    /// It waits for no edit: who points with a mouse asks again and again.
    Question(Asked),
    /// The door hears of this number when everything before it is done.
    Echo(u32),
    Quit,
}

impl From<Ask> for AnyAsk {
    fn from(ask: Ask) -> AnyAsk {
        match ask {
            Ask::SetText { file, text } => AnyAsk::SetText { file, text },
            Ask::ForgetText { file } => AnyAsk::ForgetText { file },
            Ask::StartAgain => AnyAsk::StartAgain,
            Ask::Question(Question { number, words, folder }) => AnyAsk::Question(Asked { number, words, folder }),
            Ask::Stop => AnyAsk::Stop,
            Ask::Quit => AnyAsk::Quit,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub options: Options,
    pub program_args: Vec<String>,
    /// A program whose `main` starts with `program::skip_checks`: `rinko`, or
    /// your own. With it cargo builds only what the project's build scripts and
    /// macros need, and checks nothing. The project's program finds it in the
    /// environment variable `RINKO`.
    pub skipper: Option<PathBuf>,
    /// The process ends with the session: what Rinko knows about the project,
    /// a few GB, is left to the system. To free it piece by piece takes many
    /// seconds.
    pub ends_process: bool,
    /// Whether what the program prints comes as `News::Printed`. Otherwise it
    /// goes where Rinko's own output goes.
    pub reads_output: bool,
    /// Whether the session goes on when the program has ended well: an editor
    /// starts it again.
    pub outlives_program: bool,
    /// Whether the program runs as cargo builds it, and no save changes it
    /// (`as_built`).
    pub runs_as_built: bool,
    /// The source of a compiled crate changed, and the crate is live since. When
    /// nobody has changed one for this time, it is compiled again for the next
    /// start (`quiet_compile`). `None`: a `rinko build` does that. The `skipper` has
    /// to call `program::start` for it.
    pub compiles_after: Option<Duration>,
}

/// How long the program may take to save what its user made and end, before the next
/// one starts and at the end of the session. One that shows inside Storvald ends
/// itself after three seconds: a little longer than that.
pub(crate) const TIME_TO_SAVE: Duration = Duration::from_millis(3500);

/// `News::ChangesWait` says this when an edit may have to do with a crate that
/// was not read, because the program did not go by it.
pub const READS_LEFT_OUT: &str = "reading more of the crates your app uses";

/// What a person reads when Rinko panics while it reads the project.
pub(crate) const CANT_READ: &str = "Rinko can't read your project because of a fault in Rinko";

/// Why the program starts again after a panic of Rinko.
const READS_AGAIN: &str = "Rinko had to read your project again";

/// How long nothing happens before the session does what nobody waits for: it
/// keeps the program for the next start and frees memory.
pub(crate) const TIME_TO_REST: Duration = Duration::from_secs(5);

/// How long the program may take to put a change in before that is told. A loop
/// that does not end is stopped before (`rinko_player`), and the change goes in.
const TIME_TO_TAKE: Duration = Duration::from_secs(4);

/// What was sent to the program, and is not in it yet.
struct Untaken {
    /// The last change's.
    number: u64,
    /// When the first of them was sent.
    since: Instant,
    /// `News::IsBehind` was told.
    is_told: bool,
}

enum Event {
    File(PathBuf),
    Ask(AnyAsk),
    /// The project is read, and its code made. Or why not.
    Read(Result<Box<(Project, Update)>, String>),
    /// What cargo says about the project's crates now.
    Crates(Result<Box<NewCrates>, String>),
    /// The end of a `LeftOutWork`, and what it returned.
    LeftOut(bool),
    /// From the player with this number: what an earlier one still says is out
    /// of date.
    Player(u32, Said),
}

/// Runs the project until its program ends, or `asks` says `Quit`. Returns
/// the program's exit code.
pub fn run(settings: Settings, asks: Option<Receiver<Ask>>, on_news: impl Fn(News) + Send + Sync + Clone + 'static) -> Result<i32, String> {
    if settings.runs_as_built {
        return as_built::run(&settings, asks, on_news);
    }
    let started: Instant = Instant::now();
    let (events, waiting) = mpsc::channel();
    let to_session: Sender<Event> = events.clone();
    let door = Door::open(&settings.options.folder, move |ask| _ = to_session.send(Event::Ask(ask)));
    let on_news = door.listening(on_news);
    if let Some(asks) = asks {
        let events: Sender<Event> = events.clone();
        std::thread::spawn(move || asks.into_iter().all(|ask| events.send(Event::Ask(ask.into())).is_ok()));
    }
    let mut session = Session { project: None, settings, events, on_news, door, started, last: None, starts_over: false, is_read_behind: false, why_anew: None, is_asking: false, asks_again: false, is_reading_left_out: false, waits_for_left_out: false, echoes: Vec::new(), questions: Vec::new(), panics: 0, texts: Vec::new(), is_kept: true, is_tidied: false, quiet_compile: QuietCompile::default(), player: None, ended_with: None, printed: Printed::default(), player_count: 0, untaken: None, not_shown: NotShown::default(), has_mistakes: false, after_panic: AfterPanic::NoPanic, program_texts: BTreeMap::new() };
    let texts: Option<LiveTexts> = session.start_last();
    session.read_project(texts);
    let code: Result<i32, String> = session.serve(&waiting);
    session.tell_fault();
    session.keep();
    if session.settings.ends_process {
        mem::forget(session.project);
    }
    code
}

/// A panic is on its way to ending the program for a moment, and that moment
/// is long enough for a change to come in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AfterPanic {
    NoPanic,
    Waits,
    /// The change that may fix it went to the program that is ending.
    HasChange,
}

struct Session<N> {
    /// `None`: it is not read yet.
    project: Option<Opened>,
    settings: Settings,
    events: Sender<Event>,
    on_news: N,
    /// Where `rinko ask` comes in.
    door: Door,
    started: Instant,
    /// What the program that runs started with, as long as the project is not
    /// read.
    last: Option<Start>,
    /// Whether the program that runs began with the code of its last run, and
    /// somebody had changed the project's Rust between the two. It starts again
    /// once that is in.
    ///
    /// Needed because code that runs once has run by then: `main`, and what
    /// makes the program's first values. A save after the start is one like any
    /// other, also while the project is still read.
    starts_over: bool,
    /// Whether that was so when reading the project began: `ChangesWait` tells
    /// about it, and not `Step`.
    is_read_behind: bool,
    /// Why the project is read again although it is open. Until that is done,
    /// it goes on as it is.
    why_anew: Option<String>,
    /// Whether cargo is asked about the crates, and whether it has to be
    /// asked once more after that.
    is_asking: bool,
    asks_again: bool,
    is_reading_left_out: bool,
    /// Whether an edit can't show before that is done.
    waits_for_left_out: bool,
    /// The numbers of `AnyAsk::Echo` that wait with it.
    echoes: Vec<u32>,
    /// The numbers of `AnyAsk::Question` the program has not answered yet.
    questions: Vec<u32>,
    /// How many times in a row a change made Rinko panic.
    panics: u32,
    /// An editor's texts that wait for the project.
    texts: Vec<(PathBuf, String)>,
    /// Whether the program as it is has been kept for the next start.
    is_kept: bool,
    /// Whether this session has looked after the build folder.
    is_tidied: bool,
    quiet_compile: QuietCompile,
    player: Option<Player>,
    /// The program ended by itself with this code, and no other has started
    /// since.
    ended_with: Option<i32>,
    printed: Printed,
    player_count: u32,
    untaken: Option<Untaken>,
    not_shown: NotShown,
    has_mistakes: bool,
    after_panic: AfterPanic,
    /// An editor's texts of files the program reads itself, by their whole
    /// paths. Kept for its next start.
    program_texts: BTreeMap<PathBuf, String>,
}

/// What the program prints, and its errors. `None`: nobody reads it.
type Output = (Option<ChildStdout>, Option<ChildStderr>);

struct Opened {
    project: Project,
    watch: Watch,
}

impl<N: Fn(News) + Send + Sync + Clone + 'static> Session<N> {
    /// Keeps the program as it is for the next start.
    fn keep(&mut self) {
        if let Some(Opened { project, .. }) = self.project.as_mut().filter(|_| !self.is_kept) {
            _ = project.keep();
        }
        self.is_kept = true;
    }

    /// Deletes what no project uses any more, once a session.
    fn tidy(&mut self) {
        if let Some(Opened { project, .. }) = self.project.as_ref().filter(|_| !self.is_tidied) {
            std::thread::spawn(project.tidy());
            self.is_tidied = true;
        }
    }

    /// The next event. `None`: nothing happened for a while, and what was due by
    /// then is done.
    fn wait(&mut self, waiting: &Receiver<Event>) -> Result<Option<Event>, RecvTimeoutError> {
        let to_rest: Option<Duration> = (!self.is_kept || !self.is_tidied || self.has_left_out_to_read()).then_some(TIME_TO_REST);
        let untaken: Option<&mut Untaken> = self.untaken.as_mut().filter(|untaken| !untaken.is_told);
        let to_take: Option<Duration> = untaken.as_ref().map(|untaken| TIME_TO_TAKE.saturating_sub(untaken.since.elapsed()));
        let to_compile: Option<Duration> = self.quiet_compile.goes_on_in();
        let Some(longest) = to_take.into_iter().chain(to_rest).chain(to_compile).min() else { return Ok(Some(waiting.recv()?)) };
        match waiting.recv_timeout(longest) {
            Ok(event) => return Ok(Some(event)),
            Err(RecvTimeoutError::Timeout) => {}
            Err(why) => return Err(why),
        }
        match untaken.filter(|untaken| untaken.since.elapsed() >= TIME_TO_TAKE) {
            Some(untaken) => {
                untaken.is_told = true;
                (self.on_news)(News::IsBehind(true));
            }
            None if to_compile == Some(longest) => self.quiet_compile.go_on(&self.settings),
            None => {
                self.keep();
                self.tidy();
                memory::give_back();
                // The second does something where the first has nothing left to do.
                self.read_left_out(false);
                self.read_left_out(true);
            }
        }
        Ok(None)
    }

    fn serve(&mut self, waiting: &Receiver<Event>) -> Result<i32, String> {
        loop {
            // An error: nobody is there to tell of any.
            let Ok(mut next) = self.wait(waiting) else { return Ok(0) };
            let mut edited = Gathered::new();
            while let Some(event) = next.take() {
                if let Some(code) = self.hear(event, &mut edited)? {
                    return Ok(code);
                }
                next = edited.next(waiting);
            }
            if let Some(files) = edited.take() {
                self.take_files(&files)?;
            }
            self.tell_fault();
            if let Some(code) = self.code_at_end() {
                return Ok(code);
            }
        }
    }

    fn tell_fault(&self) {
        take_fault().into_iter().for_each(|fault| (self.on_news)(News::Fault(fault)));
    }

    /// The program's exit code, when it has ended by itself and nothing is to
    /// follow.
    ///
    /// One that began with old code may have ended before the project was read:
    /// then the new code is still to come.
    fn code_at_end(&self) -> Option<i32> {
        let is_unread: bool = self.project.is_none() || self.is_asking || self.waits_for_left_out || self.why_anew.is_some();
        let has_more: bool = self.settings.outlives_program || self.starts_over && (is_unread || self.has_mistakes);
        self.ended_with.filter(|_| !has_more)
    }

    /// Does what there is to do for the event. What was edited is noted in
    /// `edited`: more may come. Returns the exit code when everything is over.
    fn hear(&mut self, event: Event, edited: &mut Gathered) -> Result<Option<i32>, String> {
        match event {
            Event::File(path) => edited.add_file(path),
            Event::Read(Err(why)) if self.project.is_some() => {
                self.why_anew = None;
                (self.on_news)(News::Failed(why));
                (self.on_news)(News::ChangesWait(None));
                self.stop_waiting_for_left_out();
            }
            Event::Read(read) => {
                // Whatever waited did so for the project before.
                self.stop_waiting_for_left_out();
                self.take_project(*read?)?;
                if self.is_read_behind && !self.waits_for_left_out {
                    (self.on_news)(News::ChangesWait(None));
                }
            }
            Event::Crates(crates) => self.take_crates(crates)?,
            Event::LeftOut(is_done) => self.take_left_out(is_done)?,
            Event::Ask(AnyAsk::SetText { file, text }) => match (self.is_source(&file), &mut self.project) {
                (false, _) => self.tell_text(&file, Some(text)),
                (true, Some(Opened { project, .. })) => {
                    project.set_text(&file, text);
                    edited.note_text();
                }
                (true, None) => self.texts.push((file, text)),
            },
            Event::Ask(AnyAsk::ForgetText { file }) => match self.is_source(&file) {
                false => self.tell_text(&file, None),
                // As if it was saved: what is on the disk is read.
                true => {
                    self.texts.retain(|(waits, _)| *waits != file);
                    edited.add_file(file);
                }
            },
            Event::Ask(AnyAsk::Question(asked)) => self.ask_program(asked),
            Event::Ask(ask) => {
                // Whoever saves and then asks means the saved code.
                if let Some(files) = edited.take() {
                    self.take_files(&files)?;
                }
                if self.answer(ask)? {
                    return Ok(Some(0));
                }
            }
            Event::Player(number, said) => self.take(number, said),
        }
        Ok(None)
    }

    /// Returns whether everything is over.
    fn answer(&mut self, ask: AnyAsk) -> Result<bool, String> {
        match ask {
            AnyAsk::SetText { .. } | AnyAsk::ForgetText { .. } | AnyAsk::Question(_) => {}
            AnyAsk::StartAgain => self.start()?,
            AnyAsk::Stop => _ = self.player.as_mut().map(|player| player.send(&ToPlayer::Stop)),
            AnyAsk::ToProgram(asked) => match &mut self.player {
                Some(player) => {
                    self.door.is_at_program(asked.number);
                    _ = player.send(&ToPlayer::Ask(asked));
                }
                None => self.door.answered(asked.number, "The program does not run: see `status`.".to_string(), false),
            },
            AnyAsk::Echo(number) if self.waits_for_left_out => self.echoes.push(number),
            AnyAsk::Echo(number) => self.door.answered(number, String::new(), true),
            AnyAsk::Quit => {
                // While the program still saves: the next session may start by now.
                self.keep();
                if let Some(player) = self.player.take() {
                    player.end_within(TIME_TO_SAVE);
                    self.printed.wait_for_rest();
                }
                return Ok(true);
            }
        }
        Ok(false)
    }

    /// Whether the project's code is made of `file`. Of a project that is not
    /// read yet, that is known of files with Rust alone.
    fn is_source(&self, file: &Path) -> bool {
        match &self.project {
            Some(Opened { project, .. }) => project.is_source(file),
            None => file.extension().is_some_and(|it| it == "rs"),
        }
    }

    fn take_files(&mut self, paths: &[PathBuf]) -> Result<(), String> {
        if self.note_files(paths) { self.show() } else { Ok(()) }
    }

    /// Returns whether there is something to show. One save is several events,
    /// and a program can write into its own folder all the time.
    fn note_files(&mut self, paths: &[PathBuf]) -> bool {
        let Some(Opened { project, .. }) = &mut self.project else { return false };
        if let Some(cargo_args) = project.other_cargo_args(paths) {
            self.settings.options.cargo_args = cargo_args;
            self.read_anew("`default-features` changed in `Cargo.toml`".to_string());
            return false;
        }
        if let Err(why) = paths.iter().try_for_each(|path| project.file_changed(path)) {
            self.read_anew(why);
            return false;
        }
        let has_other_crates: bool = project.has_other_crates();
        let has_edits: bool = project.has_edits();
        if has_edits && project.has_changed_crate_with(paths) {
            self.compile_later();
        }
        if has_other_crates {
            self.ask_cargo();
        }
        has_edits
    }

    /// Ends the quiet compile, and has it start when nobody changed such a crate for
    /// a while.
    fn compile_later(&mut self) {
        let has_any: bool = self.project.as_ref().is_some_and(|opened| opened.project.has_changed_crates());
        self.quiet_compile.put_off(self.settings.compiles_after.filter(|_| has_any));
    }

    /// Sends the program what changed, and tells what is wrong.
    fn show(&mut self) -> Result<(), String> {
        let Some(Opened { project, watch }) = &mut self.project else { return Ok(()) };
        if project.is_joining() {
            self.wait_for_left_out();
            return Ok(());
        }
        let update: Update = match project.try_update() {
            Some(update) => update,
            None => {
                self.panics += 1;
                match self.panics {
                    1 => return self.show(),
                    2 => self.read_anew(READS_AGAIN.to_string()),
                    // Not for ever: the same source can make it panic again.
                    _ => (self.on_news)(News::Failed("Rinko can't take in your last change because of a fault in Rinko, and tries again with your next save".to_string())),
                }
                return Ok(());
            }
        };
        self.panics = 0;
        if update.needs_all {
            self.wait_for_left_out();
            return Ok(());
        }
        watch.follow(project.watched());
        self.is_kept = false;
        self.tell(update)?;
        self.stop_waiting_for_left_out();
        self.read_left_out(false);
        Ok(())
    }

    fn tell(&mut self, update: Update) -> Result<(), String> {
        self.tell_mistakes(&update);
        // A change that waits for a mistake to be fixed comes later. So does what
        // builds on a file that is gone: the program goes on with the old one.
        let is_all_in: bool = !update.is_held && !self.project.as_ref().is_some_and(|opened| opened.project.is_behind());
        let starts_over: bool = self.starts_over && is_all_in && update.has_new_code;
        self.starts_over &= !is_all_in;
        // It ran with old code, up to its end.
        let has_ended: bool = self.ended_with.is_some() && !self.settings.outlives_program;
        if has_ended && !update.has_new_code {
            return Ok(());
        }
        let Some(change) = update.change else { return Ok(()) };
        let functions: usize = change.functions.len();
        let has_window: bool = self.has_window();
        let values: Values = match update.values {
            lost @ Values::Lost { .. } => lost,
            _ if starts_over => Values::Lost { changed: Vec::new(), why: "your code changed since the last run".into() },
            _ if !has_window && !update.shows_at_next_start.is_empty() => Values::Lost { changed: Vec::new(), why: why_again(&update.shows_at_next_start) },
            values => values,
        };
        match (&mut self.player, values) {
            (player, Values::Lost { changed, why }) if player.is_some() || has_ended => {
                let is_other_program: bool = changed.is_empty();
                (self.on_news)(News::StartsAgain { changed, why });
                self.start()?;
                if is_other_program {
                    return Ok(());
                }
            }
            (Some(_), _) => {
                self.not_shown.add(update.shows_at_next_start, update.may_be_late);
                self.send_change(change);
                if self.after_panic == AfterPanic::Waits {
                    self.after_panic = AfterPanic::HasChange;
                }
            }
            (None, _) => self.start()?,
        }
        (self.on_news)(News::Changed { functions, milliseconds: update.took.as_secs_f32() * 1000.0 });
        Ok(())
    }

    /// Whether the program runs frame by frame.
    fn has_window(&self) -> bool {
        self.project.as_ref().is_some_and(|opened| opened.project.has_window())
    }

    fn tell_not_shown(&mut self) {
        self.not_shown.news().into_iter().for_each(&self.on_news);
    }

    fn tell_mistakes(&mut self, update: &Update) {
        // They can come from a crate that is being built.
        if self.is_asking && !update.mistakes.is_empty() {
            return;
        }
        if self.has_mistakes || !update.mistakes.is_empty() {
            self.has_mistakes = !update.mistakes.is_empty();
            (self.on_news)(News::Mistakes { mistakes: update.mistakes.clone(), is_held: update.is_held });
        }
    }
}
