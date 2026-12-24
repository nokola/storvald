//! A live run: a project's program, run by Rinko, which changes it while it
//! runs, at each save of a Rust file.
//!
//! ```text
//!   Storvald                                rinko run --talk <folder>
//!   LiveRun  -- "start_again", "stop" -->   starts the program, changes it,
//!            -- {"set_text":{…}} ------->   shows a page as it is typed,
//!     Said  <-- {"changed":{…}} ---------   says what happens, a line each
//!     GuestBox <---- its pictures ------    the program
//! ```
//!
//! What Rinko says is read on a thread into `Said`, which the run's pane shows
//! (`live_page`). Its own `talk.rs` says which lines there are.

use std::collections::VecDeque;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use turbodot::inside::{Guest, GuestBox, GuestPlace};
use turbodot::prelude::*;
use turbodot::{PageGpu, Waker};

use crate::AppState;
use crate::claude_code::{ProgramStart, as_on_disk, left_out_of, own_variables};
use crate::live_program::LiveProgram;
use crate::own_build::path_with_rust;
use crate::ui::live_page::NAMES;

/// How many lines of what is printed are kept, the last ones.
const LINES_KEPT: usize = 1000;

/// The step before Rinko's own: it comes from GitHub (`kept_rinko`).
pub const GETS_RINKO: &str = "gets Rinko";

/// How long a program that runs may take to show itself. One that has not by
/// then has no window.
const SHOWS_ITSELF_WITHIN: Duration = Duration::from_millis(500);

/// A program that leaves what it was sent unanswered for so long hangs.
const HANGS_AFTER: Duration = Duration::from_millis(500);

/// A line Rinko says.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum News {
    Step(String),
    Started {},
    Changed { milliseconds: f32 },
    StartsAgain(StartedAgain),
    ChangesWait(Option<String>),
    Mistakes { all: Vec<Mistake>, is_held: bool },
    Printed { line: String },
    Panicked(Panic),
    Ended { code: Option<i32> },
    Failed(String),
}

/// A mistake in the project's Rust, or something Rinko cannot run
/// (`is_limit`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Mistake {
    pub file: PathBuf,
    /// From 1. 0: it is of no line.
    pub line: u32,
    pub text: String,
    /// The function it is in.
    pub function: Option<String>,
    pub is_limit: bool,
}

/// Where the program panicked, and what it said.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct Panic {
    pub message: String,
    pub file: PathBuf,
    pub line: u32,
}

/// How far a live run is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Rinko gets the program ready. What it is at, in its words; "" before
    /// the first.
    Prepares(String),
    Runs,
    /// The program has ended with this code; `None`: it crashed. Rinko waits
    /// for a change, and starts it again with it.
    Ended(Option<i32>),
    /// Rinko has ended too.
    Over,
}

/// Why the program started again at a change, with what it held forgotten.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
pub struct StartedAgain {
    /// The types that changed. Empty: the running program lost its values as
    /// the change went in.
    pub changed: Vec<String>,
    /// Why it couldn't keep its values, in Rinko's words: names in backticks,
    /// no full stop.
    pub why: String,
}

/// What Rinko and the program said so far.
#[derive(Clone, Debug)]
pub struct Said {
    pub stage: Stage,
    /// The program ran at least once.
    pub has_run: bool,
    /// When it began to run, with the code it has now or with older one.
    pub runs_since: Option<Instant>,
    /// The person ended it.
    pub is_stopped: bool,
    /// It waits for Rust, which the PC has not.
    pub needs_rust: bool,
    /// What Rinko is at while the program runs already, with the code it had
    /// when it ran last: a change waits until that is done. `None`: it goes in.
    pub changes_wait: Option<String>,
    /// How long Rinko took to make the last change that is in the program.
    pub change_ms: Option<f32>,
    /// The program started again for the last change. `None`: it ran on.
    pub started_again: Option<StartedAgain>,
    /// Every mistake there is now.
    pub mistakes: Vec<Mistake>,
    /// The program runs on as it was until they are gone.
    pub is_held: bool,
    /// The last panic, until the next change.
    pub panic: Option<Panic>,
    /// What is wrong and is no mistake in Rust: a page that can't be read.
    pub trouble: Option<String>,
    /// What the program printed, and what Rinko said as it failed.
    pub lines: VecDeque<String>,
    /// How often any of this changed.
    pub version: u64,
}

impl Default for Said {
    fn default() -> Said {
        Said { stage: Stage::Prepares(String::new()), has_run: false, runs_since: None, is_stopped: false, needs_rust: false, changes_wait: None, change_ms: None, started_again: None, mistakes: Vec::new(), is_held: false, panic: None, trouble: None, lines: VecDeque::new(), version: 0 }
    }
}

impl Said {
    /// Takes in a line of Rinko's. A line that is none of those it knows
    /// changes nothing.
    fn take(&mut self, line: &str) {
        let Ok(news) = serde_json::from_str::<News>(line) else { return };
        match news {
            News::Step(step) => self.stage = Stage::Prepares(step),
            News::Started {} => self.program_starts(),
            News::StartsAgain(started_again) => {
                self.program_starts();
                self.started_again = Some(started_again);
            }
            News::Changed { milliseconds } => {
                // Rinko tells of the change right after the start it is the
                // reason for. When the program lost its values as the change
                // went in, it told of it before.
                let is_reason: bool = self.change_ms.is_none() && self.started_again.as_ref().is_some_and(|again| !again.changed.is_empty());
                if !is_reason {
                    self.started_again = None;
                }
                self.program_starts();
                self.change_ms = Some(milliseconds);
            }
            News::ChangesWait(step) => self.changes_wait = step,
            // What is still wrong is said again after it.
            News::Mistakes { all, is_held } => (self.mistakes, self.is_held, self.trouble) = (all, is_held, None),
            News::Printed { line } => self.keep_line(line),
            News::Panicked(panic) => self.panic = Some(panic),
            News::Ended { code } => self.stage = Stage::Ended(code),
            News::Failed(why) => self.trouble = Some(why),
        }
    }

    /// The program runs with new code, or from its start: what went wrong in
    /// the one before is over.
    fn program_starts(&mut self) {
        if std::mem::replace(&mut self.stage, Stage::Runs) != Stage::Runs {
            self.runs_since = Some(Instant::now());
        }
        self.has_run = true;
        self.change_ms = None;
        self.panic = None;
        self.trouble = None;
    }

    fn keep_line(&mut self, line: String) {
        if self.lines.len() == LINES_KEPT {
            self.lines.pop_front();
        }
        self.lines.push_back(line);
    }
}

/// What the threads that hear Rinko share with `LiveRun`.
struct Talk {
    said: Mutex<Said>,
    /// Rinko's standard input. Closed, Rinko ends itself and the program.
    to_rinko: Mutex<Option<ChildStdin>>,
    waker: Waker,
}

impl Talk {
    fn said(&self) -> MutexGuard<'_, Said> {
        self.said.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn to_rinko(&self) -> MutexGuard<'_, Option<ChildStdin>> {
        self.to_rinko.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Changes what was said with `change`, and wakes the window to show it.
    fn tell(&self, change: impl FnOnce(&mut Said)) {
        let mut said: MutexGuard<'_, Said> = self.said();
        change(&mut said);
        said.version += 1;
        // The program had its time to save. Nothing starts it again.
        if said.is_stopped && matches!(said.stage, Stage::Ended(_)) {
            *self.to_rinko() = None;
        }
        drop(said);
        self.waker.wake();
    }

    /// Hands `take` each line of `from`, on a thread, until its end.
    fn hear(self: &Arc<Talk>, from: impl Read + Send + 'static, take: fn(&mut Said, String)) -> std::io::Result<JoinHandle<()>> {
        let talk: Arc<Talk> = self.clone();
        let read = move || {
            let mut from = BufReader::new(from);
            let mut line: Vec<u8> = Vec::new();
            while from.read_until(b'\n', &mut line).is_ok_and(|count| count > 0) {
                let text: String = String::from_utf8_lossy(&line).trim_end_matches(['\r', '\n']).to_string();
                talk.tell(|said| take(said, text));
                line.clear();
            }
        };
        std::thread::Builder::new().name("storvald-live-run".to_string()).spawn(read)
    }

    /// With nobody there to say anything yet. `version`: of what was said
    /// before, which this follows.
    fn waiting(version: u64, waker: Waker) -> Arc<Talk> {
        Arc::new(Talk { said: Mutex::new(Said { version: version + 1, ..Said::default() }), to_rinko: Mutex::default(), waker })
    }

    /// Hears `rinko`, a command that has just started, until its end.
    fn start(rinko: &mut Guest, version: u64, waker: Waker) -> std::io::Result<Arc<Talk>> {
        let talk: Arc<Talk> = Talk::waiting(version, waker);
        *talk.to_rinko() = rinko.take_stdin();
        let last_words = rinko.take_stderr().map(|errors| talk.hear(errors, Said::keep_line)).transpose()?;
        let news = rinko.take_stdout().map(|news| talk.hear(news, |said, line| said.take(&line))).transpose()?;
        let of_thread: Arc<Talk> = talk.clone();
        // Once both are read to their ends: why Rinko failed is there when the
        // pane says that it did.
        let end = move || {
            [last_words, news].into_iter().flatten().for_each(|thread| _ = thread.join());
            of_thread.tell(|said| said.stage = Stage::Over);
        };
        std::thread::Builder::new().name("storvald-live-end".to_string()).spawn(end)?;
        Ok(talk)
    }
}

/// Whether the program answers what it is sent: a move of the mouse, a key, a
/// size.
///
/// Needed to tell one that hangs, which "Stop" helps out of the function it
/// hangs in.
#[derive(Default)]
struct Answers {
    missing_since: Option<Instant>,
    /// Rinko was asked to end the function that hangs, and the program has not
    /// answered since.
    is_stop_asked: bool,
}

impl Answers {
    /// Notes whether the program has answered all it was sent until `now`.
    fn note(&mut self, is_answered: bool, now: Instant) {
        if is_answered {
            *self = Answers::default();
        } else {
            self.missing_since.get_or_insert(now);
        }
    }

    /// Whether "Stop", pressed at `now`, is to end the function the program
    /// hangs in. Once: a program that does not go on after that is ended.
    fn takes_stop(&mut self, now: Instant) -> bool {
        let is_hanging: bool = self.missing_since.is_some_and(|since| now.saturating_duration_since(since) >= HANGS_AFTER);
        is_hanging && !std::mem::replace(&mut self.is_stop_asked, true)
    }
}

/// A project's program that runs live.
///
/// Kept in `AppState`, not in its pane, so it goes on while another tab is in
/// front. It ends with its pane, with its project and with Storvald.
pub struct LiveRun {
    /// The project's folder, as its page has it.
    pub project: PathBuf,
    /// The same as the disk has it, which is how Rinko names files in it.
    pub on_disk: PathBuf,
    /// The Rinko that runs it. `None`: it waits for one (`waits`).
    pub rinko: Option<PathBuf>,
    program: LiveProgram,
    waker: Waker,
    /// The program's box in the pane.
    pub app: GuestBox,
    talk: Arc<Talk>,
    answers: Answers,
}

impl LiveRun {
    /// A run of `program` of the project in `project`, which waits for its Rinko.
    /// `waker` wakes the window when there is something new to show.
    pub fn new(program: LiveProgram, project: &Path, waker: Waker) -> LiveRun {
        LiveRun { project: project.to_path_buf(), on_disk: as_on_disk(project), rinko: None, program, talk: Talk::waiting(0, waker.clone()), waker, app: GuestBox::new(NAMES.app), answers: Answers::default() }
    }

    /// Whether it starts once it is given a Rinko (`start_with`).
    pub fn waits(&self) -> bool {
        self.rinko.is_none() && !self.is_over()
    }

    /// Says what it waits for: `step`, in words as Rinko's own, or Rust.
    pub fn says_it_waits(&self, step: &str, needs_rust: bool) {
        let now: Stage = Stage::Prepares(step.to_string());
        let is_new = |said: &Said| (&said.stage, said.needs_rust) != (&now, needs_rust);
        if is_new(&self.said()) {
            self.talk.tell(|said| (said.stage, said.needs_rust) = (now, needs_rust));
        }
    }

    /// Runs the program with the Rinko in the file `rinko`. One that does not
    /// start says why.
    pub fn start_with(&mut self, rinko: PathBuf) {
        let version: u64 = self.said().version;
        match start_rinko(&mut self.app, &rinko, &self.program, version, &self.waker) {
            Ok(talk) => (self.talk, self.rinko) = (talk, Some(rinko)),
            Err(why) => self.fail(&why, ""),
        }
    }

    /// Ends it before it began. `why`: in words for the person; `detail`: what
    /// exactly went wrong, for the output.
    pub fn fail(&self, why: &str, detail: &str) {
        self.talk.tell(|said| {
            (said.stage, said.needs_rust, said.trouble) = (Stage::Over, false, Some(why.to_string()));
            detail.lines().for_each(|line| said.keep_line(line.to_string()));
        });
    }

    pub fn said(&self) -> MutexGuard<'_, Said> {
        self.talk.said()
    }

    /// Where the program is: in the pane, in its own window, or on its way.
    pub fn place(&self) -> Option<GuestPlace> {
        self.app.guest().map(Guest::place)
    }

    /// Whether the person stopped it, or Rinko has ended.
    pub fn is_over(&self) -> bool {
        let said: MutexGuard<'_, Said> = self.said();
        said.is_stopped || said.stage == Stage::Over
    }

    /// Whether the program has shown itself in the pane or in a window. One
    /// that only prints never does.
    pub fn has_shown_itself(&self) -> bool {
        self.app.guest().is_some_and(|guest| guest.process_id().is_some())
    }

    /// Whether the program was built with another version of TurboDot than
    /// Storvald, and is in a window of its own for that.
    pub fn is_of_another_version(&self) -> bool {
        self.app.guest().is_some_and(Guest::is_of_another_version)
    }

    /// Whether the program has just begun to run, and may still show itself.
    pub fn may_show_itself(&self) -> bool {
        !self.has_shown_itself() && self.said().runs_since.is_some_and(|since| since.elapsed() < SHOWS_ITSELF_WITHIN)
    }

    /// Starts the program from its beginning, with everything it holds
    /// forgotten. After its end it waits for a Rinko: a newer one may have come.
    pub fn start_again(&mut self) {
        self.answers = Answers::default();
        if self.is_over() {
            let version: u64 = self.said().version;
            (self.talk, self.rinko) = (Talk::waiting(version, self.waker.clone()), None);
            self.waker.wake();
            return;
        }
        self.talk.tell(|said| {
            said.program_starts();
            said.started_again = None;
            said.lines.clear();
        });
        self.ask("start_again");
    }

    /// Ends the function the program hangs in, and the program goes on. When
    /// it does not hang, or did not go on after that, ends the program. `ui`:
    /// that of the run's pane.
    pub fn stop(&mut self, ui: &mut PageUi) {
        if self.answers.takes_stop(Instant::now()) {
            self.ask("stop");
            return;
        }
        self.talk.tell(|said| said.is_stopped = true);
        self.app.stop(ui);
    }

    /// Moves the program into a window of its own, or back into the pane.
    pub fn change_window(&mut self) {
        let Some(guest) = self.app.guest_mut() else { return };
        if guest.place() == GuestPlace::InOwnWindow { guest.attach() } else { guest.detach() }
    }

    /// Shows the program's newest picture. For `Page::before_draw` of its pane.
    pub fn before_draw(&mut self, host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
        self.app.before_draw(host, gpu);
        let is_answered: bool = self.app.guest().is_none_or(|guest| guest.place() != GuestPlace::Inside || guest.messages_not_shown() == 0);
        self.answers.note(is_answered, Instant::now());
    }

    /// Ends the program, as a close of its window would, and Rinko.
    pub fn end(&mut self) {
        self.talk.tell(|said| said.is_stopped = true);
        self.app = GuestBox::new(NAMES.app);
    }

    /// The file `file` of the project says `text`, which nobody saved yet, and
    /// the running program shows it. `None`: it says what is on the disk again.
    /// Rinko keeps it for a program that starts again.
    ///
    /// Does nothing for a file of another project.
    pub fn tell_text(&self, file: &Path, text: Option<&str>) {
        let Ok(place) = file.strip_prefix(&self.project) else { return };
        let file: String = self.on_disk.join(place).display().to_string();
        self.send(&match text {
            Some(text) => json!({ "set_text": { "file": file, "text": text } }),
            None => json!({ "forget_text": { "file": file } }),
        });
    }

    fn ask(&self, word: &str) {
        self.send(&json!(word));
    }

    /// Tells Rinko one line.
    fn send(&self, ask: &Value) {
        if let Some(to_rinko) = &mut *self.talk.to_rinko() {
            // An error: Rinko has ended, and the run says so.
            let _ = writeln!(to_rinko, "{ask}").and_then(|()| to_rinko.flush());
        }
    }
}

/// Starts Rinko on `program`, in the box `app`. `version`: of what the run said
/// before.
fn start_rinko(app: &mut GuestBox, rinko: &Path, program: &LiveProgram, version: u64, waker: &Waker) -> Result<Arc<Talk>, String> {
    let folder: PathBuf = as_on_disk(&program.folder);
    let args: Vec<String> = ["run", "--talk", &folder.display().to_string(), "--bin", &program.name].map(str::to_string).to_vec();
    let mut command: Command = ProgramStart { program: rinko.to_path_buf(), args, folder, left_out: left_out_of(own_variables()) }.command();
    command.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    if let Some(path) = path_with_rust() {
        command.env("PATH", path);
    }
    app.start(command, waker.clone())?;
    let guest: &mut Guest = app.guest_mut().ok_or("the program was not started")?;
    Talk::start(guest, version, waker.clone()).map_err(|why| why.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(lines: &[&str]) -> Said {
        let mut said = Said::default();
        lines.iter().for_each(|line| said.take(line));
        said
    }

    /// Every line `rinko/src/talk.rs` writes.
    #[test]
    fn each_line_of_rinko_is_understood() {
        let start: Said = said(&[r#"{"step":"reads the source"}"#]);
        assert_eq!((start.stage, start.has_run), (Stage::Prepares("reads the source".to_string()), false));
        let runs: Said = said(&[
            r#"{"started":{"seconds":3.5}}"#,
            r#"{"mistakes":{"is_held":true,"all":[{"file":"C:\\moon\\src\\main.rs","line":2,"column":5,"text":"expected `u32`","function":null,"is_limit":false}]}}"#,
            r#"{"printed":{"line":"Hello","is_error":false}}"#,
        ]);
        assert_eq!((runs.stage, runs.has_run, runs.is_held), (Stage::Runs, true, true));
        assert_eq!(runs.mistakes, [Mistake { file: r"C:\moon\src\main.rs".into(), line: 2, text: "expected `u32`".to_string(), function: None, is_limit: false }]);
        assert_eq!(runs.lines, ["Hello"]);
        let panicked: Said = said(&[r#"{"panicked":{"message":"no star","file":"src/sky.rs","line":9,"calls":[{"name":"main","file":"src/main.rs","line":2}]}}"#, r#"{"ended":{"code":null}}"#]);
        assert_eq!((panicked.panic, panicked.stage), (Some(Panic { message: "no star".to_string(), file: "src/sky.rs".into(), line: 9 }), Stage::Ended(None)));
        assert_eq!(said(&[r#"{"failed":"the disk is full"}"#]).trouble.as_deref(), Some("the disk is full"));
        // The program runs all the time.
        let mut waits: Said = said(&[r#"{"started":{"seconds":0.4}}"#, r#"{"changes_wait":"reads the source"}"#]);
        assert_eq!((&waits.stage, waits.changes_wait.as_deref()), (&Stage::Runs, Some("reads the source")));
        waits.take(r#"{"changes_wait":null}"#);
        assert_eq!((waits.stage, waits.changes_wait), (Stage::Runs, None));
        assert_eq!(said(&["Compiling moon", r#"{"new_news":1}"#]).stage, Stage::Prepares(String::new()), "passed over");
    }

    /// Red when a panic or a failure of the code before a change is still said
    /// after it.
    #[test]
    fn a_change_ends_what_went_wrong_before() {
        let changed: Said = said(&[r#"{"panicked":{"message":"no star","file":"src/sky.rs","line":9,"calls":[]}}"#, r#"{"failed":"no"}"#, r#"{"changed":{"functions":4,"milliseconds":80.5}}"#]);
        assert_eq!((changed.panic, changed.trouble, changed.change_ms), (None, None, Some(80.5)));
        // A page put back as it was changes nothing in the program.
        assert_eq!(said(&[r#"{"failed":"no"}"#, r#"{"mistakes":{"is_held":false,"all":[]}}"#]).trouble, None);
    }

    /// Red when the reason for a start is lost with the change it was for, or
    /// is still said after the next one, which the program ran on with.
    #[test]
    fn a_start_has_its_reason_until_the_next_change() {
        const CHANGED: &str = r#"{"changed":{"functions":4,"milliseconds":80.5}}"#;
        const NEXT: &str = r#"{"changed":{"functions":1,"milliseconds":3.0}}"#;
        let reason = |said: &Said| said.started_again.as_ref().map(|again| (again.changed.join(" "), again.why.clone()));
        // Known before the change goes in: told of the start, then the change.
        let mut before: Said = said(&[CHANGED, r#"{"starts_again":{"changed":["app::Game"],"why":"`Instant` has no `Default`"}}"#]);
        let why: Option<(String, String)> = Some(("app::Game".to_string(), "`Instant` has no `Default`".to_string()));
        assert_eq!((reason(&before), before.change_ms), (why.clone(), None));
        before.take(CHANGED);
        assert_eq!((reason(&before), before.change_ms), (why, Some(80.5)));
        before.take(NEXT);
        assert_eq!((reason(&before), before.change_ms), (None, Some(3.0)));

        // Known as it goes in: told of the change, then the start.
        for start in [&[][..], &[r#"{"started":{"seconds":0.1}}"#]] {
            let mut after: Said = said(&[CHANGED, r#"{"starts_again":{"changed":[],"why":"no frames"}}"#]);
            start.iter().for_each(|line| after.take(line));
            assert_eq!((reason(&after), after.change_ms), (Some((String::new(), "no frames".to_string())), None));
            after.take(NEXT);
            assert_eq!((reason(&after), after.change_ms), (None, Some(3.0)));
        }
    }

    /// Red when "Stop" leaves a program there that hangs outside its own
    /// functions, or ends one that only took a moment to answer.
    #[test]
    fn stop_helps_a_program_that_hangs_once() {
        let start: Instant = Instant::now();
        let mut answers = Answers::default();
        assert!(!answers.takes_stop(start), "it answers");
        answers = Answers::default();
        answers.note(false, start);
        assert!(!answers.takes_stop(start + HANGS_AFTER / 2), "it is about to");
        answers.note(false, start + HANGS_AFTER);
        assert!(answers.takes_stop(start + HANGS_AFTER) && !answers.takes_stop(start + HANGS_AFTER * 2));
        answers.note(true, start + HANGS_AFTER * 3);
        answers.note(false, start + HANGS_AFTER * 4);
        assert!(answers.takes_stop(start + HANGS_AFTER * 5), "it went on in between");
    }

    #[test]
    fn only_the_last_lines_are_kept() {
        let mut said = Said::default();
        (0..LINES_KEPT + 5).for_each(|line| said.keep_line(line.to_string()));
        assert_eq!((said.lines.len(), said.lines[0].as_str()), (LINES_KEPT, "5"));
    }
}
