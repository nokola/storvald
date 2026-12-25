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
mod show;

use std::collections::BTreeMap;
use std::mem;
use std::path::{Path, PathBuf};
use std::process::{ChildStderr, ChildStdout, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use rinko_player::message::{Asked, Change, FileText, FromPlayer, ToPlayer};
use rinko_talk::run::{self, Answer, Question};
use rinko_talk::Panic;

use crate::ask::Door;
use crate::memory;
use crate::player::{self, Player, Said};
use crate::project::{CRATES_REBUILT, CargoNews, Last, LiveTexts, NewCrates, Opening, Options, Project, Start, Update, Values, why_again};
use crate::refusal::caught;
use crate::watch::{Gathered, Watch};

use not_shown::NotShown;

pub use build::build;
pub use rinko_talk::run::News;
pub use show::show;

use printed::Printed;

/// `runs`: a program runs already, with the code it had before.
fn news_of(opening: Opening<'_>, runs: bool) -> News {
    match opening {
        Opening::Step(step) if runs => News::ChangesWait(Some(step.to_string())),
        Opening::Step(step) => News::Step(step.to_string()),
        Opening::Cargo(CargoNews::Line(line)) => News::CargoSays(line.to_string()),
        Opening::Cargo(CargoNews::Built { done, of }) => News::Builds { done, of },
    }
}

/// What a session can be told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// An editor's text of a file, saved or not.
    SetText { file: PathBuf, text: String },
    /// Starts the program anew, with everything it holds forgotten.
    StartAgain,
    /// Ends a function that runs too long.
    Stop,
    /// Words for the program (`ask`). The door hears the answer.
    ToProgram(Asked),
    /// As `ToProgram`, and the answer is news (`News::Answered`), one for each.
    /// It waits for no edit: who points with a mouse asks again and again.
    Question(Asked),
    /// The door hears of this number when everything before it is done.
    Echo(u32),
    /// Ends the program and the session.
    Quit,
    /// A file says what is on the disk again: the text of `SetText` was saved, or
    /// given up.
    ForgetText { file: PathBuf },
}

impl From<run::Ask> for Ask {
    fn from(ask: run::Ask) -> Ask {
        match ask {
            run::Ask::SetText { file, text } => Ask::SetText { file, text },
            run::Ask::ForgetText { file } => Ask::ForgetText { file },
            run::Ask::StartAgain => Ask::StartAgain,
            run::Ask::Question(Question { number, words, folder }) => Ask::Question(Asked { number, words, folder }),
            run::Ask::Stop => Ask::Stop,
            run::Ask::Quit => Ask::Quit,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub options: Options,
    pub program_args: Vec<String>,
    /// A program that starts with `project::skip_checks`: `rinko` itself. The
    /// project's program finds it in `player::RINKO`.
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
}

/// How long the program may take to save what its user made and end, before the next
/// one starts and at the end of the session. One that shows inside Storvald ends
/// itself after three seconds: a little longer than that.
pub(crate) const TIME_TO_SAVE: Duration = Duration::from_millis(3500);

/// `News::ChangesWait` says this when an edit may have to do with a crate that
/// was not read, because the program did not go by it.
pub const READS_LEFT_OUT: &str = "reading more of the crates your app uses";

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
    Ask(Ask),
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
        std::thread::spawn(move || asks.into_iter().all(|ask| events.send(Event::Ask(ask)).is_ok()));
    }
    let mut session = Session { project: None, settings, events, on_news, door, started, last: None, starts_over: false, is_read_behind: false, why_anew: None, is_asking: false, asks_again: false, has_edit: false, is_reading_left_out: false, waits_for_left_out: false, echoes: Vec::new(), questions: Vec::new(), panics: 0, texts: Vec::new(), is_kept: true, is_tidied: false, player: None, ended_with: None, printed: Printed::default(), player_count: 0, untaken: None, not_shown: NotShown::default(), has_mistakes: false, after_panic: AfterPanic::NoPanic, program_texts: BTreeMap::new() };
    let texts: Option<LiveTexts> = session.start_last();
    session.read_project(texts);
    let code: Result<i32, String> = session.serve(&waiting);
    session.keep();
    if session.settings.ends_process {
        mem::forget(session.project);
    }
    code
}

/// In the number of an ask the program gets: it is a question (`Ask::Question`),
/// and none of the door's, which counts from 1.
const IS_QUESTION: u32 = 1 << 31;

/// A panic is on its way to ending the program for a moment, and that moment
/// is long enough for a change to come in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum AfterPanic {
    NoPanic,
    Waits,
    /// The change that may mend it went to the program that is ending.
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
    /// Whether something was edited. From then on the crates that were left out
    /// are read, beside the edits: a project that only runs needs no room for
    /// them.
    has_edit: bool,
    is_reading_left_out: bool,
    /// Whether an edit can't show before that is done.
    waits_for_left_out: bool,
    /// The numbers of `Ask::Echo` that wait with it.
    echoes: Vec<u32>,
    /// The numbers of `Ask::Question` the program has not answered yet.
    questions: Vec<u32>,
    /// How many times in a row a change made Rinko panic.
    panics: u32,
    /// An editor's texts that wait for the project.
    texts: Vec<(PathBuf, String)>,
    /// Whether the program as it is has been kept for the next start.
    is_kept: bool,
    /// Whether this session has looked after the build folder.
    is_tidied: bool,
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
    /// Starts the program as the last session kept it. Returns the source it
    /// was made of.
    fn start_last(&mut self) -> Option<LiveTexts> {
        let Last { start, texts } = Last::find(&self.settings.options)?;
        self.last = Some(start);
        if self.start_and_say().is_err() {
            self.last = None;
            return None;
        }
        self.starts_over = texts.is_other_rust_on_disk();
        Some(texts)
    }

    /// Reads the project on another thread, up to `Event::Read`. `texts`: the
    /// source of the program that runs, if one does.
    fn read_project(&mut self, texts: Option<LiveTexts>) {
        let (settings, events, on_news) = (self.settings.clone(), self.events.clone(), self.on_news.clone());
        let (runs, last): (bool, Option<Start>) = (self.player.is_some(), self.last.clone());
        self.is_read_behind = runs;
        std::thread::spawn(move || {
            let on_step = |opening: Opening<'_>| on_news(news_of(opening, runs));
            let read = || {
                let mut project = Project::open_as_it_was(&settings.options, settings.skipper.as_deref(), texts.as_ref(), &on_step)?;
                let mut update: Update = project.update();
                if let Some(last) = &last {
                    update = project.check_left_out(last, update)?;
                }
                Ok(Box::new((project, update)))
            };
            // After a panic the session would wait for the project for ever.
            _ = events.send(Event::Read(caught(|| Ok(read())).unwrap_or_else(|why| Err(why.to_string()))));
        });
    }

    /// The project is read: from now on changes show.
    fn take_project(&mut self, (mut project, update): (Project, Update)) -> Result<(), String> {
        let events: Sender<Event> = self.events.clone();
        let mut watch = Watch::new(move |path| _ = events.send(Event::File(path)))?;
        watch.follow(project.watched());
        let last: Option<Start> = self.last.take();
        // `Some(false)`: the program that runs is of another player.
        let goes_on: Option<bool> = last.map(|last| project.goes_on_from(last)).transpose()?;
        // From here on `watch` tells what changes.
        let changed: Vec<PathBuf> = project.look_again();
        // It may be as it was again. Before what an editor has: that was typed with
        // the program in view.
        self.starts_over &= goes_on.is_some() && project.has_edited_rust();
        let unsaved: Vec<(PathBuf, String)> = self.project.as_ref().map(|old| old.project.unsaved()).unwrap_or_default();
        unsaved.into_iter().chain(self.texts.drain(..)).for_each(|(file, text)| project.set_text(&file, text));
        let is_newer: bool = project.has_edits() || !changed.is_empty();
        let is_behind: bool = project.is_behind();
        self.project = Some(Opened { project, watch });
        self.is_kept = goes_on == Some(true) && !is_behind;
        // Those of the old source can be mended since.
        if !is_newer {
            self.tell_mistakes(&update);
        }
        let mut has_to_start: bool = false;
        match (goes_on, &mut self.player) {
            (None, _) if self.why_anew.is_some() => {
                (self.on_news)(News::StartsAgain { changed: Vec::new(), why: self.why_anew.take().unwrap_or_default() });
                self.start()?;
            }
            (None, _) => self.start_and_say()?,
            // It ended before.
            (Some(_), None) => {}
            (Some(true), Some(_)) => {}
            (Some(false), Some(_)) => {
                (self.on_news)(News::StartsAgain { changed: Vec::new(), why: CRATES_REBUILT.into() });
                // It starts with what changed since: the old source may call
                // what the new crates no longer have.
                self.end_program();
                has_to_start = true;
            }
        }
        let has_edits: bool = is_newer && self.note_files(&changed);
        if has_edits || (is_behind && self.player.is_some() && !self.is_asking && self.why_anew.is_none()) {
            self.show()?;
        } else if is_newer {
            self.tell_mistakes(&update);
        }
        // `show` starts it only when there is other code.
        if has_to_start && self.player.is_none() { self.start() } else { Ok(()) }
    }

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

    /// Starts the program, in place of the one that runs.
    fn start(&mut self) -> Result<(), String> {
        let output: Output = self.start_unheard()?;
        self.hear_output(output);
        Ok(())
    }

    /// The same, and says so before anything that the program prints.
    fn start_and_say(&mut self) -> Result<(), String> {
        let output: Output = self.start_unheard()?;
        (self.on_news)(News::Started { seconds: self.started.elapsed().as_secs_f32() });
        self.hear_output(output);
        Ok(())
    }

    fn start_unheard(&mut self) -> Result<Output, String> {
        self.end_program();
        let start: Start = match (&mut self.project, &self.last) {
            (Some(Opened { project, .. }), _) => project.start()?,
            (None, Some(last)) => last.clone(),
            // It starts when the project is read.
            (None, None) => return Ok((None, None)),
        };
        self.player_count += 1;
        self.ended_with = None;
        self.after_panic = AfterPanic::NoPanic;
        self.not_shown.clear();
        self.tell_not_shown();
        let (number, events) = (self.player_count, self.events.clone());
        let mut command = player::command(start.player(), &self.settings.options.folder, &self.settings.program_args);
        command.envs(self.settings.skipper.iter().map(|rinko| (player::RINKO, rinko)));
        if self.settings.reads_output {
            command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        }
        let mut player = Player::start(command, move |said| _ = events.send(Event::Player(number, said))).map_err(|why| why.to_string())?;
        let output: Output = player.take_output();
        let mut sent = player.change(start.code).and_then(|()| player.send(&ToPlayer::Run { name: start.main }));
        for (file, text) in &self.program_texts {
            sent = sent.and_then(|()| player.send(&text_of(file, Some(text.clone()))));
        }
        if let Err(why) = sent {
            // It ended, and may have printed why.
            self.hear_output(output);
            self.printed.wait_for_rest();
            return Err(why.to_string());
        }
        self.player = Some(player);
        self.program_changed(true);
        Ok(output)
    }

    fn hear_output(&mut self, (out, errors): Output) {
        self.printed = Printed::new();
        self.printed.read(out, false, self.on_news.clone());
        self.printed.read(errors, true, self.on_news.clone());
    }

    fn end_program(&mut self) {
        // It takes in no change, and would not hear that it is to save.
        let stands_still: bool = self.untaken.as_ref().is_some_and(|untaken| untaken.is_told);
        self.forget_untaken();
        if let Some(old) = self.player.take() {
            // It still says that it was stopped, which nobody has to know.
            self.printed.stop();
            if stands_still { old.end() } else { old.end_within(TIME_TO_SAVE) }
        }
    }

    fn send_change(&mut self, change: Change) {
        let Some(player) = &mut self.player else { return };
        let Untaken { since, is_told, .. } = self.untaken.take().unwrap_or(Untaken { number: 0, since: Instant::now(), is_told: false });
        self.untaken = Some(Untaken { number: change.number, since, is_told });
        // An error: it is gone, and `Said::Ended` is on its way.
        _ = player.change(change);
    }

    /// The program has all that was sent to it, or is over.
    fn forget_untaken(&mut self) {
        if self.untaken.take().is_some_and(|untaken| untaken.is_told) {
            (self.on_news)(News::IsBehind(false));
        }
    }

    /// The next event. `None`: nothing happened for a while, and what was due by
    /// then is done.
    fn wait(&mut self, waiting: &Receiver<Event>) -> Result<Option<Event>, RecvTimeoutError> {
        let to_rest: Option<Duration> = (!self.is_kept || !self.is_tidied || self.has_left_out_to_read()).then_some(TIME_TO_REST);
        let untaken: Option<&mut Untaken> = self.untaken.as_mut().filter(|untaken| !untaken.is_told);
        let to_take: Option<Duration> = untaken.as_ref().map(|untaken| TIME_TO_TAKE.saturating_sub(untaken.since.elapsed()));
        let Some(longest) = to_take.into_iter().chain(to_rest).min() else { return Ok(Some(waiting.recv()?)) };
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
            None => {
                self.keep();
                self.tidy();
                memory::give_back();
                self.read_left_out(true);
            }
        }
        Ok(None)
    }

    /// For the change that came while the program ended.
    fn start_again(&mut self) {
        if let Err(why) = self.start() {
            (self.on_news)(News::Failed(why));
        }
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
            if let Some(code) = self.code_at_end() {
                return Ok(code);
            }
        }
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
            Event::Ask(Ask::SetText { file, text }) => match (self.is_source(&file), &mut self.project) {
                (false, _) => self.tell_text(&file, Some(text)),
                (true, Some(Opened { project, .. })) => {
                    project.set_text(&file, text);
                    edited.note_text();
                }
                (true, None) => self.texts.push((file, text)),
            },
            Event::Ask(Ask::ForgetText { file }) => match self.is_source(&file) {
                false => self.tell_text(&file, None),
                // As if it was saved: what is on the disk is read.
                true => {
                    self.texts.retain(|(waits, _)| *waits != file);
                    edited.add_file(file);
                }
            },
            Event::Ask(Ask::Question(asked)) => self.ask_program(asked),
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

    /// Hands the program a question whose answer is news.
    fn ask_program(&mut self, asked: Asked) {
        let number: u32 = asked.number;
        match &mut self.player {
            Some(player) => {
                self.questions.push(number);
                _ = player.send(&ToPlayer::Ask(Asked { number: number | IS_QUESTION, ..asked }));
            }
            None => (self.on_news)(News::Answered(Answer { number, text: String::new(), is_done: false })),
        }
    }

    /// The program is gone, with what it was asked. `is_new_one_there`: another
    /// one runs in its place.
    fn program_changed(&mut self, is_new_one_there: bool) {
        self.door.program_changed(is_new_one_there);
        self.drop_questions();
    }

    /// Whoever asked hears that no answer comes.
    fn drop_questions(&mut self) {
        for number in mem::take(&mut self.questions) {
            (self.on_news)(News::Answered(Answer { number, text: String::new(), is_done: false }));
        }
    }

    /// Returns whether everything is over.
    fn answer(&mut self, ask: Ask) -> Result<bool, String> {
        match ask {
            Ask::SetText { .. } | Ask::ForgetText { .. } | Ask::Question(_) => {}
            Ask::StartAgain => self.start()?,
            Ask::Stop => _ = self.player.as_mut().map(|player| player.send(&ToPlayer::Stop)),
            Ask::ToProgram(asked) => match &mut self.player {
                Some(player) => {
                    self.door.is_at_program(asked.number);
                    _ = player.send(&ToPlayer::Ask(asked));
                }
                None => self.door.answered(asked.number, "The program does not run: see `status`.".to_string(), false),
            },
            Ask::Echo(number) if self.waits_for_left_out => self.echoes.push(number),
            Ask::Echo(number) => self.door.answered(number, String::new(), true),
            Ask::Quit => {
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

    /// Hands the program what `file` says, a file it reads itself: a page changes
    /// as it is typed. No build script runs before the save.
    fn tell_text(&mut self, file: &Path, text: Option<String>) {
        let file: PathBuf = self.settings.options.folder.join(file);
        let file: PathBuf = std::path::absolute(&file).unwrap_or(file);
        match &text {
            Some(text) => _ = self.program_texts.insert(file.clone(), text.clone()),
            None => _ = self.program_texts.remove(&file),
        }
        if let Some(player) = &mut self.player {
            _ = player.send(&text_of(&file, text));
        }
    }

    fn take_files(&mut self, paths: &[PathBuf]) -> Result<(), String> {
        if self.note_files(paths) { self.show() } else { Ok(()) }
    }

    /// Returns whether there is something to show. One save is several events,
    /// and a program can write into its own folder all the time.
    fn note_files(&mut self, paths: &[PathBuf]) -> bool {
        let Some(Opened { project, .. }) = &mut self.project else { return false };
        if let Err(why) = paths.iter().try_for_each(|path| project.file_changed(path)) {
            self.read_anew(why);
            return false;
        }
        let has_other_crates: bool = project.has_other_crates();
        let has_edits: bool = project.has_edits();
        if has_other_crates {
            self.ask_cargo();
        }
        has_edits
    }

    /// Asks cargo about the crates on another thread, up to `Event::Crates`.
    fn ask_cargo(&mut self) {
        let Some(Opened { project, .. }) = &mut self.project else { return };
        self.asks_again = self.is_asking;
        if mem::replace(&mut self.is_asking, true) {
            return;
        }
        let question = project.question(self.settings.skipper.as_deref());
        let (events, on_news) = (self.events.clone(), self.on_news.clone());
        std::thread::spawn(move || {
            let ask = || question.ask(&|opening| on_news(news_of(opening, true))).map(Box::new);
            _ = events.send(Event::Crates(caught(|| Ok(ask())).unwrap_or_else(|why| Err(why.to_string()))));
        });
    }

    fn take_crates(&mut self, crates: Result<Box<NewCrates>, String>) -> Result<(), String> {
        self.is_asking = false;
        let Some(Opened { project, .. }) = &mut self.project else { return Ok(()) };
        let taken: Result<(), String> = caught(|| Ok(project.take_crates(crates.map(|crates| *crates)))).unwrap_or_else(|why| Err(why.to_string()));
        if let Err(why) = taken {
            self.read_anew(why);
            return Ok(());
        }
        if mem::take(&mut self.asks_again) && project.has_other_crates_after() {
            self.ask_cargo();
            return Ok(());
        }
        self.show()?;
        if !self.waits_for_left_out {
            (self.on_news)(News::ChangesWait(None));
        }
        Ok(())
    }

    /// Reads the project once more, for this reason. The program starts again
    /// with it.
    fn read_anew(&mut self, why: String) {
        if self.why_anew.is_none() {
            self.read_project(None);
            self.why_anew = Some(why);
        }
    }

    /// Sends the program what changed, and tells what is wrong.
    fn show(&mut self) -> Result<(), String> {
        let Some(Opened { project, watch }) = &mut self.project else { return Ok(()) };
        self.has_edit = true;
        if project.is_joining() {
            self.wait_for_left_out();
            return Ok(());
        }
        let update: Update = match project.try_update() {
            Ok(update) => update,
            Err(why) => {
                (self.on_news)(News::Failed(why.clone()));
                self.panics += 1;
                // Not for ever: the same source can make it panic again.
                if self.panics == 2 {
                    self.read_anew(why);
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

    /// The program is over. `code`: `None` after a panic or a crash. Then the
    /// session waits for the change that mends it.
    fn program_ended(&mut self, code: Option<i32>) {
        self.forget_untaken();
        self.player = None;
        self.program_changed(false);
        self.printed.wait_for_rest();
        (self.on_news)(News::Ended { code });
        self.ended_with = code;
        if code.is_none() && self.after_panic == AfterPanic::HasChange {
            self.start_again();
        }
    }

    fn take(&mut self, number: u32, said: Said) {
        if number != self.player_count {
            return;
        }
        match said {
            // The kept code does not fit into it: it starts when the project
            // is read.
            Said::Message(FromPlayer::Applied { why_not: Some(_), .. }) if self.last.take().is_some() => {
                self.player.take().into_iter().for_each(Player::end);
                self.player_count += 1;
                self.program_changed(false);
                (self.on_news)(News::Step("reading your app's source".into()));
            }
            Said::Message(FromPlayer::Applied { change, why_not }) => {
                if self.untaken.as_ref().is_some_and(|untaken| untaken.number <= change) {
                    self.forget_untaken();
                }
                if let Some(why) = why_not {
                    (self.on_news)(News::Failed(format!("App couldn't load your change: {why}")));
                }
                // Not before the program has the change: it may start again for it.
                self.tell_not_shown();
            }
            Said::Message(FromPlayer::ValuesLost { why, .. }) => {
                (self.on_news)(News::StartsAgain { changed: Vec::new(), why });
                self.start_again();
            }
            Said::Message(FromPlayer::TooLate(late)) => {
                self.not_shown.hear_late(late);
                if self.has_window() {
                    self.tell_not_shown();
                } else {
                    (self.on_news)(News::StartsAgain { changed: Vec::new(), why: why_again(&self.not_shown.names()) });
                    self.start_again();
                }
            }
            Said::Message(FromPlayer::Panicked(panic)) => {
                let mut panic: Panic = player::panic_of(panic);
                self.after_panic = AfterPanic::Waits;
                self.project.iter().for_each(|Opened { project, .. }| project.move_to_lines_now(&mut panic));
                player::drop_marks(&mut panic);
                (self.on_news)(News::Panicked(panic));
            }
            Said::Message(FromPlayer::Finished { code, panicked, .. }) => {
                if let Some(player) = self.player.take() {
                    player.end();
                }
                self.player_count += 1;
                self.program_ended((!panicked).then_some(code));
            }
            Said::Cut => {
                // Rinko ends it: the code that `Ended` brings is not the program's own.
                self.player_count += 1;
                (self.on_news)(News::LostConnection);
                self.program_ended(None);
            }
            // It called `std::process::exit`, or crashed.
            Said::Ended(status) => self.program_ended(player::code_of(status)),
            Said::Message(FromPlayer::Answer { number, text, is_done }) if number & IS_QUESTION != 0 => {
                let number: u32 = number & !IS_QUESTION;
                self.questions.retain(|open| *open != number);
                (self.on_news)(News::Answered(Answer { number, text, is_done }));
            }
            Said::Message(FromPlayer::Answer { number, text, is_done }) => self.door.answered(number, text, is_done),
            Said::Message(_) => {}
        }
    }
}

fn text_of(file: &Path, text: Option<String>) -> ToPlayer {
    ToPlayer::FileText(FileText { path: file.display().to_string(), text })
}
