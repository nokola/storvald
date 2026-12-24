//! A project that runs live: starts its program, sends each change into it,
//! and says what happens.
//!
//! Where the last session kept the program (`Last`), it runs within a moment,
//! as it was then, and the project is read behind it. What changed since, and
//! what changes meanwhile, shows after that.
//!
//! `rinko run` prints what it says for a person, or as JSON lines for a
//! program that runs Rinko, such as an editor (`talk`).

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::mem;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use notify::{RecursiveMode, Watcher};
use rinko_player::message::{Asked, Change, FileText, FromPlayer, Panic, ToPlayer};

use crate::ask::Door;
use crate::player::{self, Player, Said};
use crate::project::{Last, LiveTexts, Mistake, Options, Project, Start, Update, Values};
use crate::refusal::caught;

/// What a session says.
#[derive(Clone, Debug)]
pub enum News {
    /// What opening the project is at: "reads the source".
    Step(String),
    /// The program runs.
    Started { seconds: f32 },
    /// The program runs, and shows no change before the project is read: what
    /// that is at. `None`: it is read.
    ChangesWait(Option<String>),
    /// The running program has new code.
    Changed { functions: usize, milliseconds: f32 },
    /// The program starts again, because an edit changed these types and it
    /// can't keep its values of them.
    StartsAgain { changed: Vec<String>, why: String },
    /// All mistakes there are now. None: the last ones are gone. `is_held`:
    /// the program runs on as it was until they are. What `Failed` said before
    /// is over; what is still wrong is said again after it.
    Mistakes { mistakes: Vec<Mistake>, is_held: bool },
    /// A line the program printed.
    Printed { line: String, is_error: bool },
    Panicked(Panic),
    /// The program is over. `None`: it crashed or was ended.
    Ended { code: Option<i32> },
    /// Something went wrong that is no mistake in the source.
    Failed(String),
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
    /// The door hears of this number when everything before it is done.
    Echo(u32),
    /// Ends the program and the session.
    Quit,
    /// A file says what is on the disk again: the text of `SetText` was saved, or
    /// given up.
    ForgetText { file: PathBuf },
}

#[derive(Clone, Debug, Default)]
pub struct Settings {
    pub options: Options,
    pub program_args: Vec<String>,
    /// A program that starts with `project::skip_checks`: `rinko` itself.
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
}

/// How long the program may take to save what its user made and end, at the end
/// of the session. As a program that shows inside Storvald.
pub(crate) const TIME_TO_SAVE: Duration = Duration::from_secs(3);

/// Several saves come together, and one save as several events.
const TIME_TO_GATHER: Duration = Duration::from_millis(10);

/// How long nothing happens before the program is kept for the next start.
const TIME_TO_KEEP: Duration = Duration::from_secs(5);

enum Event {
    File(PathBuf),
    Ask(Ask),
    /// The project is read, and its code made. Or why not.
    Read(Result<Box<(Project, Update)>, String>),
    /// From the player with this number: what an earlier one still says is out
    /// of date.
    Player(u32, Said),
}

/// Runs the project until its program ends, or `asks` says `Quit`. Returns
/// the program's exit code.
pub fn run(settings: Settings, asks: Option<Receiver<Ask>>, on_news: impl Fn(News) + Send + Sync + Clone + 'static) -> Result<i32, String> {
    let begun: Instant = Instant::now();
    let (events, waiting) = mpsc::channel();
    let to_session: Sender<Event> = events.clone();
    let door = Door::open(&settings.options.folder, move |ask| _ = to_session.send(Event::Ask(ask)));
    let on_news = door.listening(on_news);
    if let Some(asks) = asks {
        let events: Sender<Event> = events.clone();
        std::thread::spawn(move || asks.into_iter().try_for_each(|ask| events.send(Event::Ask(ask))));
    }
    let mut session = Session { project: None, settings, events, on_news, door, begun, last: None, is_read_behind: false, texts: Vec::new(), is_kept: true, is_tidied: false, player: None, player_count: 0, has_mistakes: false, failed_files: Vec::new(), after_panic: AfterPanic::NoPanic, program_texts: BTreeMap::new() };
    let texts: Option<LiveTexts> = session.start_last();
    session.read_project(texts);
    let code: Result<i32, String> = session.serve(&waiting);
    session.keep();
    if session.settings.ends_process {
        mem::forget(session.project);
    }
    code
}

/// Calls `on_file` for each file in these folders that is written, made or
/// deleted, on another thread, for as long as the result is held.
pub fn watch(folders: Vec<PathBuf>, on_file: impl Fn(PathBuf) + Send + 'static) -> Result<notify::RecommendedWatcher, String> {
    let on_event = move |event: notify::Result<notify::Event>| {
        if let Ok(event) = event
            && !event.kind.is_access()
        {
            event.paths.into_iter().for_each(&on_file);
        }
    };
    let mut watcher = notify::recommended_watcher(on_event).map_err(|why| why.to_string())?;
    for path in folders {
        watcher.watch(&path, RecursiveMode::Recursive).map_err(|why| format!("{}: {why}", path.display()))?;
    }
    Ok(watcher)
}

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
    begun: Instant,
    /// What the program that runs started with, as long as the project is not
    /// read.
    last: Option<Start>,
    /// Whether that was so when reading the project began: `ChangesWait` tells
    /// about it, and not `Step`.
    is_read_behind: bool,
    /// An editor's texts that wait for the project.
    texts: Vec<(PathBuf, String)>,
    /// Whether the program as it is has been kept for the next start.
    is_kept: bool,
    /// Whether this session has looked after the build folder.
    is_tidied: bool,
    player: Option<Player>,
    player_count: u32,
    has_mistakes: bool,
    /// Files with something wrong in them that is no mistake in Rust, such as a
    /// page its build script refuses. Read again with every change, so that it is
    /// told of as long as it is so.
    failed_files: Vec<PathBuf>,
    after_panic: AfterPanic,
    /// An editor's texts of files the program reads itself, by their whole
    /// paths. Kept for its next start.
    program_texts: BTreeMap<PathBuf, String>,
}

struct Opened {
    project: Project,
    _watcher: notify::RecommendedWatcher,
}

impl<N: Fn(News) + Send + Sync + Clone + 'static> Session<N> {
    /// Starts the program as the last session kept it. Returns the source it
    /// was made of.
    fn start_last(&mut self) -> Option<LiveTexts> {
        let Last { start, texts } = Last::find(&self.settings.options)?;
        self.last = Some(start);
        if self.start().is_err() {
            self.last = None;
            return None;
        }
        (self.on_news)(News::Started { seconds: self.begun.elapsed().as_secs_f32() });
        Some(texts)
    }

    /// Reads the project on another thread, up to `Event::Read`. `texts`: the
    /// source of the program that runs, if one does.
    fn read_project(&mut self, texts: Option<LiveTexts>) {
        let (settings, events, on_news) = (self.settings.clone(), self.events.clone(), self.on_news.clone());
        let runs: bool = self.player.is_some();
        self.is_read_behind = runs;
        std::thread::spawn(move || {
            let on_step = |step: &str| {
                on_news(match runs {
                    true => News::ChangesWait(Some(step.to_string())),
                    false => News::Step(step.to_string()),
                })
            };
            let read = || {
                let mut project = Project::open_as_it_was(&settings.options, settings.skipper.as_deref(), texts.as_ref(), &on_step)?;
                let update: Update = project.update();
                Ok(Box::new((project, update)))
            };
            // After a panic the session would wait for the project for ever.
            _ = events.send(Event::Read(caught(|| Ok(read())).unwrap_or_else(|why| Err(why.to_string()))));
        });
    }

    /// The project is read: from now on changes show.
    fn take_project(&mut self, (mut project, update): (Project, Update)) -> Result<(), String> {
        let events: Sender<Event> = self.events.clone();
        let watcher = watch(project.watched(), move |path| _ = events.send(Event::File(path)))?;
        let last: Option<Start> = self.last.take();
        // `Some(None)`: the program that runs is of another player.
        let lacks: Option<Option<Change>> = last.map(|last| Ok::<_, String>(last.lacks_of(&project.start()?))).transpose()?;
        // From here on `watcher` tells what changes.
        let changed: Vec<PathBuf> = project.look_again();
        self.texts.drain(..).for_each(|(file, text)| project.set_text(&file, text));
        let is_newer: bool = project.has_edits() || !changed.is_empty();
        self.project = Some(Opened { project, _watcher: watcher });
        self.is_kept = lacks.as_ref().is_some_and(|lacks| lacks.as_ref().is_some_and(|lacks| lacks.functions.is_empty() && lacks.data.is_empty()));
        // Those of the old source are nobody's any more.
        if !is_newer {
            self.tell_mistakes(&update);
        }
        match (lacks, &mut self.player) {
            (None, _) => {
                self.start()?;
                (self.on_news)(News::Started { seconds: self.begun.elapsed().as_secs_f32() });
            }
            // It ended before.
            (Some(_), None) => {}
            (Some(Some(_)), Some(_)) if self.is_kept => {}
            (Some(Some(lacks)), Some(player)) => _ = player.change(lacks),
            (Some(None), Some(_)) => {
                (self.on_news)(News::StartsAgain { changed: Vec::new(), why: "the crates it uses are built anew".into() });
                self.start()?;
            }
        }
        if is_newer { self.take_files(&changed) } else { Ok(()) }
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
        if let Some(old) = self.player.take() {
            old.end();
        }
        let start: Start = match (&mut self.project, &self.last) {
            (Some(Opened { project, .. }), _) => project.start()?,
            (None, Some(last)) => last.clone(),
            // It starts when the project is read.
            (None, None) => return Ok(()),
        };
        self.player_count += 1;
        self.after_panic = AfterPanic::NoPanic;
        let (number, events) = (self.player_count, self.events.clone());
        let mut command = player::command(start.player(), &self.settings.options.folder, &self.settings.program_args);
        if self.settings.reads_output {
            command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
        }
        let mut player = Player::start(command, move |said| _ = events.send(Event::Player(number, said))).map_err(|why| why.to_string())?;
        let (out, errors) = player.take_output();
        self.read_lines(out, false);
        self.read_lines(errors, true);
        let mut sent = player.change(start.code).and_then(|()| player.send(&ToPlayer::Run { name: start.main }));
        for (file, text) in &self.program_texts {
            sent = sent.and_then(|()| player.send(&text_of(file, Some(text.clone()))));
        }
        sent.map_err(|why| why.to_string())?;
        self.player = Some(player);
        self.door.program_changed(true);
        Ok(())
    }

    /// For the change that came while the program ended.
    fn start_again(&mut self) {
        if let Err(why) = self.start() {
            (self.on_news)(News::Failed(why));
        }
    }

    fn read_lines(&self, from: Option<impl Read + Send + 'static>, is_error: bool) {
        let Some(from) = from else { return };
        let on_news: N = self.on_news.clone();
        std::thread::spawn(move || {
            let mut from = BufReader::new(from);
            let mut line: Vec<u8> = Vec::new();
            while from.read_until(b'\n', &mut line).is_ok_and(|count| count > 0) {
                on_news(News::Printed { line: String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_string(), is_error });
                line.clear();
            }
        });
    }

    fn serve(&mut self, waiting: &Receiver<Event>) -> Result<i32, String> {
        loop {
            let event = match self.is_kept && self.is_tidied {
                true => waiting.recv().map_err(RecvTimeoutError::from),
                false => waiting.recv_timeout(TIME_TO_KEEP),
            };
            let event: Event = match event {
                Ok(event) => event,
                Err(RecvTimeoutError::Timeout) => {
                    self.keep();
                    self.tidy();
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => return Ok(0),
            };
            let mut next: Option<Event> = Some(event);
            let mut files: Vec<PathBuf> = Vec::new();
            let mut has_text: bool = false;
            let until: Instant = Instant::now() + TIME_TO_GATHER;
            while let Some(event) = next.take() {
                match event {
                    Event::File(path) if !files.contains(&path) => files.push(path),
                    Event::File(_) => {}
                    Event::Read(read) => {
                        self.take_project(*read?)?;
                        if self.is_read_behind {
                            (self.on_news)(News::ChangesWait(None));
                        }
                    }
                    Event::Ask(Ask::SetText { file, text }) => match (self.is_source(&file), &mut self.project) {
                        (false, _) => self.tell_text(&file, Some(text)),
                        (true, Some(Opened { project, .. })) => {
                            project.set_text(&file, text);
                            has_text = true;
                        }
                        (true, None) => self.texts.push((file, text)),
                    },
                    Event::Ask(Ask::ForgetText { file }) => match self.is_source(&file) {
                        false => self.tell_text(&file, None),
                        // As if it was saved: what is on the disk is read.
                        true => {
                            self.texts.retain(|(waits, _)| *waits != file);
                            files.push(file);
                        }
                    },
                    Event::Ask(ask) => {
                        // Whoever saves and then asks means the saved code.
                        if !files.is_empty() || mem::take(&mut has_text) {
                            self.take_files(&mem::take(&mut files))?;
                        }
                        if self.answer(ask)? {
                            return Ok(0);
                        }
                    }
                    Event::Player(number, said) => {
                        if let Some(code) = self.take(number, said) {
                            return Ok(code);
                        }
                    }
                }
                // A text comes alone, and shows at once.
                next = match files.is_empty() {
                    true => waiting.try_recv().ok(),
                    false => until.checked_duration_since(Instant::now()).and_then(|left| waiting.recv_timeout(left).ok()),
                };
            }
            if !files.is_empty() || has_text {
                self.take_files(&files)?;
            }
        }
    }

    /// Returns whether everything is over.
    fn answer(&mut self, ask: Ask) -> Result<bool, String> {
        match ask {
            Ask::SetText { .. } | Ask::ForgetText { .. } => {}
            Ask::StartAgain => self.start()?,
            Ask::Stop => _ = self.player.as_mut().map(|player| player.send(&ToPlayer::Stop)),
            Ask::ToProgram(asked) => match &mut self.player {
                Some(player) => {
                    self.door.is_at_program(asked.number);
                    _ = player.send(&ToPlayer::Ask(asked));
                }
                None => self.door.answered(asked.number, "The program does not run: see `status`.".to_string(), false),
            },
            Ask::Echo(number) => self.door.answered(number, String::new(), true),
            Ask::Quit => {
                if let Some(player) = self.player.take() {
                    player.end_within(TIME_TO_SAVE);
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
        let Some(Opened { project, .. }) = &mut self.project else { return Ok(()) };
        let mut read: Vec<PathBuf> = mem::take(&mut self.failed_files);
        let had_failed: bool = !read.is_empty();
        read.extend(paths.iter().filter(|path| !read.contains(path)).cloned().collect::<Vec<PathBuf>>());
        let mut failed: Vec<String> = Vec::new();
        for path in read {
            if let Err(why) = project.file_changed(&path) {
                self.failed_files.push(path);
                failed.push(why);
            }
        }
        // One save is several events, and a program can write into its own folder
        // all the time.
        if !project.has_edits() && !had_failed && failed.is_empty() {
            return Ok(());
        }
        // Two files of one script fail with the same words.
        failed.dedup();
        let done: Result<(), String> = self.take_edits(had_failed && failed.is_empty());
        // At the end: a change says that what was wrong before it is over.
        failed.into_iter().for_each(|why| (self.on_news)(News::Failed(why)));
        done
    }

    /// `is_mended`: a file that had something wrong in it is well now.
    fn take_edits(&mut self, is_mended: bool) -> Result<(), String> {
        let Some(Opened { project, .. }) = &mut self.project else { return Ok(()) };
        let update: Update = project.update();
        self.is_kept = false;
        self.has_mistakes |= is_mended;
        self.tell_mistakes(&update);
        let Some(change) = update.change else { return Ok(()) };
        let functions: usize = change.functions.len();
        match (&mut self.player, update.values) {
            (Some(_), Values::Lost { changed, why }) => {
                (self.on_news)(News::StartsAgain { changed, why });
                self.start()?;
            }
            // An error: it is gone, and `Said::Ended` is on its way.
            (Some(player), _) => {
                _ = player.change(change);
                if self.after_panic == AfterPanic::Waits {
                    self.after_panic = AfterPanic::HasChange;
                }
            }
            (None, _) => self.start()?,
        }
        (self.on_news)(News::Changed { functions, milliseconds: update.took.as_secs_f32() * 1000.0 });
        Ok(())
    }

    fn tell_mistakes(&mut self, update: &Update) {
        if self.has_mistakes || !update.mistakes.is_empty() {
            self.has_mistakes = !update.mistakes.is_empty();
            (self.on_news)(News::Mistakes { mistakes: update.mistakes.clone(), is_held: update.is_held });
        }
    }

    /// Returns the exit code when everything is over.
    fn take(&mut self, number: u32, said: Said) -> Option<i32> {
        if number != self.player_count {
            return None;
        }
        match said {
            // The kept code does not fit into it: it starts when the project
            // is read.
            Said::Message(FromPlayer::Applied { why_not: Some(_), .. }) if self.last.take().is_some() => {
                self.player.take().into_iter().for_each(Player::end);
                self.player_count += 1;
                self.door.program_changed(false);
                (self.on_news)(News::Step("reads the source".into()));
            }
            Said::Message(FromPlayer::Applied { why_not: Some(why), .. }) => (self.on_news)(News::Failed(format!("the program did not take the change: {why}"))),
            Said::Message(FromPlayer::ValuesLost { why, .. }) => {
                (self.on_news)(News::StartsAgain { changed: Vec::new(), why });
                self.start_again();
            }
            Said::Message(FromPlayer::Panicked(panic)) => {
                self.after_panic = AfterPanic::Waits;
                (self.on_news)(News::Panicked(panic));
            }
            Said::Message(FromPlayer::Finished { code, panicked, .. }) => {
                if let Some(player) = self.player.take() {
                    player.end();
                }
                self.player_count += 1;
                self.door.program_changed(false);
                (self.on_news)(News::Ended { code: Some(code) });
                if panicked && self.after_panic == AfterPanic::HasChange {
                    self.start_again();
                }
                return (!panicked && !self.settings.outlives_program).then_some(code);
            }
            Said::Ended(status) => {
                self.player = None;
                self.door.program_changed(false);
                (self.on_news)(News::Ended { code: status.code() });
            }
            Said::Message(FromPlayer::Answer { number, text, is_done }) => self.door.answered(number, text, is_done),
            Said::Message(_) => {}
        }
        None
    }
}

fn text_of(file: &Path, text: Option<String>) -> ToPlayer {
    ToPlayer::FileText(FileText { path: file.display().to_string(), text })
}
