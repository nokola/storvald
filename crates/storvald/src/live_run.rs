//! A live run: a project's program, run by Rinko, which changes it while it
//! runs, at each save of a Rust file.
//!
//! ```text
//!   Storvald                                Rinko: `run --talk <folder>`
//!   LiveRun  -- "start_again", "stop" -->   starts the program, changes it,
//!            -- {"set_text":{…}} ------->   shows a page as it is typed,
//!            -- {"ask":{…}} ------------>   asks it what is at a place,
//!     Said  <-- {"changed":{…}} ---------   says what happens, a line each
//!     GuestBox <---- its pictures ------    the program
//! ```
//!
//! What Rinko says is read on a thread into `Said`, which the run's pane shows
//! (`live_page`). `rinko_talk::run` says which lines there are.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::{Arc, MutexGuard};
use std::time::{Duration, Instant};

use rinko_talk::run::{Answer, Ask, News, Question};
use rinko_talk::{Mistake, MistakeKind, Panic, of_line};
use turbodot::inside::{AnotherVersion, Guest, GuestBox, GuestEnd, GuestPlace};
use turbodot::prelude::*;
use turbodot::{PageGpu, Waker};

use crate::AppState;
use crate::claude_code::as_on_disk;
use crate::live_program::{LiveProgram, LivePrograms, rinko_command};
use crate::live_tests::LiveTests;
use crate::rinko_pipes::{Heard, Pipes, Talk};
use crate::ui::live_page::NAMES;

/// How many lines of what is printed are kept, the last ones.
const LINES_KEPT: usize = 1000;

/// How long a program that runs may take to show itself. One that has not by
/// then has no window.
const SHOWS_ITSELF_WITHIN: Duration = Duration::from_millis(500);

/// The same for one that cargo has just built: the system looks through each new
/// program before its first start.
const NEW_ONE_SHOWS_ITSELF_WITHIN: Duration = Duration::from_secs(2);

/// How far a build is: so many of its steps are done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Built {
    pub done: u32,
    pub of: u32,
}

/// The version of TurboDot the project in `project` builds with, as its
/// `Cargo.lock` has it; the lock of a workspace is in a folder above.
///
/// Needed to name both versions when the app's TurboDot is newer than
/// Storvald's: only the person can tell then which of the two to update.
///
/// WARNING: reads a file. Call at a change of what the pane shows, not each
/// frame.
///
/// Returns `None` when no lock is found, or it names no `turbodot`.
pub fn turbodot_of(project: &Path) -> Option<String> {
    let lock: PathBuf = project.ancestors().map(|folder| folder.join("Cargo.lock")).find(|lock| lock.is_file())?;
    turbodot_in(&std::fs::read_to_string(lock).ok()?).map(str::to_string)
}

/// The version of the package `turbodot` in the text of a `Cargo.lock`.
fn turbodot_in(lock: &str) -> Option<&str> {
    let mut lines = lock.lines().skip_while(|line| line.trim() != "name = \"turbodot\"");
    lines.nth(1)?.trim().strip_prefix("version = \"")?.strip_suffix('"')
}

/// A step of Rinko's as a line of its own: "Reading your app's source…".
pub fn step_in_words(step: &str) -> String {
    let mut letters = step.chars();
    letters.next().map_or_else(String::new, |first| format!("{}{}…", first.to_uppercase(), letters.as_str()))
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
#[derive(Clone, Debug, PartialEq, Eq)]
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
    /// How far cargo is in the step the stage names. `None`: it builds nothing.
    pub built: Option<Built>,
    /// What cargo wrote until the program ran, the last lines.
    pub build_log: VecDeque<String>,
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
    /// Compiled crates that a save turns live meanwhile: the program starts again
    /// for that once.
    pub goes_live: Vec<String>,
    /// The program got a change a while ago, and has not put it in: it stands
    /// still.
    pub is_behind: bool,
    /// Something was saved since the last build began. For a program without hot
    /// reload: it shows once the program starts again.
    pub is_outdated: bool,
    /// How long Rinko took to make the last change that is in the program.
    pub change_ms: Option<f32>,
    /// The program started again for the last change. `None`: it ran on.
    pub started_again: Option<StartedAgain>,
    /// The functions whose changes since the program started show only at the
    /// next start: `main`, which ran already, or a thread's loop.
    pub shows_at_next_start: Vec<String>,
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
    /// The last answer to `LiveRun::ask`.
    pub answer: Option<Answer>,
    /// How often any of this changed.
    pub version: u64,
    /// How often that was an answer: nothing else is new then.
    pub answer_count: u64,
}

impl Default for Said {
    fn default() -> Said {
        Said { stage: Stage::Prepares(String::new()), built: None, build_log: VecDeque::new(), has_run: false, runs_since: None, is_stopped: false, needs_rust: false, changes_wait: None, goes_live: Vec::new(), is_behind: false, is_outdated: false, change_ms: None, started_again: None, shows_at_next_start: Vec::new(), mistakes: Vec::new(), is_held: false, panic: None, trouble: None, lines: VecDeque::new(), answer: None, version: 0, answer_count: 0 }
    }
}

impl Heard for Said {
    fn version_mut(&mut self) -> &mut u64 {
        &mut self.version
    }

    fn take(&mut self, line: &str) {
        let Some(news) = of_line(line) else { return };
        match news {
            News::Step(step) => (self.stage, self.built, self.is_outdated) = (Stage::Prepares(step), None, false),
            News::CargoSays(line) => keep_line(&mut self.build_log, line),
            News::Builds { done, of } => self.built = Some(Built { done, of }),
            News::Started { .. } => self.program_starts(),
            News::StartsAgain { changed, why } => {
                self.program_starts();
                self.goes_live.clear();
                self.started_again = Some(StartedAgain { changed, why });
            }
            News::Changed { milliseconds, .. } => {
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
            News::ShowsAtNextStart(names) => self.shows_at_next_start = names,
            News::ChangesWait(Some(step)) => self.changes_wait = Some(step),
            News::ChangesWait(None) => (self.changes_wait, self.goes_live) = (None, Vec::new()),
            News::GoesLive(crates) => self.goes_live = crates,
            News::IsBehind(is_behind) => self.is_behind = is_behind,
            // What is still wrong is said again after it.
            News::Mistakes { mistakes, is_held } => (self.mistakes, self.is_held, self.trouble) = (mistakes, is_held, None),
            News::Printed { line, .. } => keep_line(&mut self.lines, line),
            News::Panicked(panic) => self.panic = Some(panic),
            News::Ended { code } => self.stage = Stage::Ended(code),
            News::Failed(why) => self.trouble = Some(why),
            News::Fault(what) => log::warn!("STORVALD_LIVE Rinko has a fault: {what}"),
            News::Answered(answer) => {
                self.answer = Some(answer);
                self.answer_count += 1;
            }
            News::LostConnection => self.trouble = Some("Lost connection to your app. Press Stop, then Run.".to_string()),
        }
    }

    fn keep_line(&mut self, line: String) {
        keep_line(&mut self.lines, line);
    }

    fn did_not_start(&mut self, why: String) {
        (self.stage, self.needs_rust, self.trouble) = (Stage::Over, false, Some(why));
    }

    fn end(&mut self) {
        self.stage = Stage::Over;
    }

    /// The program had its time to save. Nothing starts it again.
    fn is_finished(&self) -> bool {
        self.is_stopped && matches!(self.stage, Stage::Ended(_))
    }
}

impl Said {
    /// See `LiveRun::may_start_without_reload`.
    fn may_start_without_reload(&self) -> bool {
        let could_not: bool = match self.stage {
            Stage::Prepares(_) => self.trouble.is_some() || self.is_held && !self.mistakes.is_empty(),
            Stage::Over => !self.has_run,
            Stage::Runs | Stage::Ended(_) => false,
        };
        could_not && !self.is_stopped && (self.mistakes.is_empty() || self.mistakes.iter().any(|mistake| mistake.kind != MistakeKind::Waits))
    }

    /// The program runs with new code, or from its start: what went wrong in
    /// the one before is over.
    fn program_starts(&mut self) {
        if std::mem::replace(&mut self.stage, Stage::Runs) != Stage::Runs {
            self.runs_since = Some(Instant::now());
        }
        self.has_run = true;
        self.built = None;
        self.build_log.clear();
        self.change_ms = None;
        self.panic = None;
        self.trouble = None;
    }
}

/// Adds a line to the last `LINES_KEPT`.
fn keep_line(lines: &mut VecDeque<String>, line: String) {
    if lines.len() == LINES_KEPT {
        lines.pop_front();
    }
    lines.push_back(line);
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
    /// All the project has to run, as its page read it last.
    pub programs: Rc<LivePrograms>,
    /// The Rinko that runs it. `None`: it waits for one (`waits`).
    pub rinko: Option<PathBuf>,
    /// Whether a save changes the program while it runs. Else cargo built it, as
    /// `cargo run` does (`rinko run --no-reload`). As it was started last.
    pub has_hot_reload: bool,
    /// `None`: its pane is open, and the person has not run it since
    /// (`is_asleep`).
    program: Option<LiveProgram>,
    /// The program that "Stop" ended. It may still save what the next one reads as
    /// it starts, and until it is gone Windows lets cargo build none in its place.
    pub ending: Option<GuestEnd>,
    waker: Waker,
    /// The program's box in the pane.
    pub app: GuestBox,
    talk: Arc<Talk<Said>>,
    /// `None`: the person has not asked for them.
    pub tests: Option<LiveTests>,
}

impl LiveRun {
    /// A run of `program` of the project in `project`, which waits for its Rinko,
    /// or for the person when there is none. `waker` wakes the window when there
    /// is something new to show.
    pub fn new(program: Option<LiveProgram>, project: &Path, waker: Waker) -> LiveRun {
        LiveRun { project: project.to_path_buf(), on_disk: as_on_disk(project), programs: Rc::default(), rinko: None, has_hot_reload: true, program, ending: None, talk: Talk::waiting(0, waker.clone()), waker, app: GuestBox::new(NAMES.app), tests: None }
    }

    /// Whether a start has to wait for the end of the program from before.
    /// `builds_its_file`: cargo does, for a start without hot reload.
    pub fn waits_for_end(&self, builds_its_file: bool) -> bool {
        self.ending.as_ref().is_some_and(|end| if builds_its_file { !end.is_over() } else { !end.has_saved() })
    }

    /// Whether it starts once it is given a Rinko (`start_with`).
    pub fn waits(&self) -> bool {
        self.rinko.is_none() && !self.is_asleep() && !self.is_over()
    }

    /// Whether nobody has run it since its pane was opened, or came back with
    /// Storvald. Nothing of it runs then.
    pub fn is_asleep(&self) -> bool {
        self.program.is_none()
    }

    /// Whether "Run" is what its button does: nothing of the program runs, or
    /// gets ready to. "Stop" otherwise.
    pub fn can_run(&self) -> bool {
        self.is_asleep() || self.is_over() || matches!(self.said().stage, Stage::Ended(_))
    }

    /// Has one that is asleep wait for its Rinko, to run `program`.
    pub fn wake(&mut self, program: LiveProgram) {
        self.program = Some(program);
        // Its page shows it.
        self.talk.tell(|_| {});
    }

    /// Goes back to before its first run: another program of the project runs
    /// next. Nothing of the one before runs any more (`can_run`). `ui`: that of the
    /// run's pane.
    pub fn forget_run(&mut self, ui: &mut PageUi) {
        if self.is_asleep() {
            return;
        }
        self.stop(ui);
        let version: u64 = self.said().version + 1;
        (self.talk, self.rinko, self.program, self.tests) = (Talk::waiting(version, self.waker.clone()), None, None, None);
    }

    /// Says that it waits for Rust.
    pub fn waits_for_rust(&self) {
        if !self.said().needs_rust {
            self.talk.tell(|said| said.needs_rust = true);
        }
    }

    /// Runs the program with the Rinko in the file `rinko`. One that does not
    /// start says why. `runs_in_own_window`: the program opens in a window of
    /// its own, and never shows in the pane first.
    pub fn start_with(&mut self, rinko: PathBuf, has_hot_reload: bool, runs_in_own_window: bool) {
        self.has_hot_reload = has_hot_reload;
        let version: u64 = self.said().version;
        let Some(program) = &self.program else { return };
        if let Some(tests) = &mut self.tests {
            tests.start_with(&rinko, program);
        }
        match start_rinko(&mut self.app, &rinko, program, has_hot_reload, version, &self.waker) {
            Ok(talk) => (self.talk, self.rinko) = (talk, Some(rinko)),
            Err(why) => self.fail(&why),
        }
        if runs_in_own_window {
            self.set_own_window(true);
        }
    }

    /// Ends it before it began. `why`: in words for the person.
    pub fn fail(&self, why: &str) {
        self.talk.tell(|said| said.did_not_start(why.to_string()));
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

    /// Whether it gets ready for its first start, which nothing may hold up.
    pub fn prepares(&self) -> bool {
        !self.is_asleep() && !self.is_over() && matches!(self.said().stage, Stage::Prepares(_))
    }

    /// Whether the program has shown itself in the pane or in a window. One
    /// that only prints never does.
    pub fn has_shown_itself(&self) -> bool {
        self.app.guest().is_some_and(|guest| guest.process_id().is_some())
    }

    /// How the program's TurboDot differs from Storvald's, when the program was
    /// built with another version and is in a window of its own for that.
    pub fn another_version(&self) -> Option<AnotherVersion> {
        self.app.guest().and_then(Guest::another_version)
    }

    /// Whether the program has just begun to run, and may still show itself.
    pub fn may_show_itself(&self) -> bool {
        let longest: Duration = if self.has_hot_reload { SHOWS_ITSELF_WITHIN } else { NEW_ONE_SHOWS_ITSELF_WITHIN };
        !self.has_shown_itself() && self.said().runs_since.is_some_and(|since| since.elapsed() < longest)
    }

    /// Whether the program couldn't start with hot reload, and might without. Not
    /// where all that is wrong is in the project's Rust: cargo stops at that too.
    pub fn may_start_without_reload(&self) -> bool {
        self.has_hot_reload && self.rinko.is_some() && self.said().may_start_without_reload()
    }

    /// The file `key` of the project was saved, by whomever.
    pub fn note_saved(&self, key: &str) {
        let is_news: bool = !self.has_hot_reload && self.rinko.is_some() && !self.said().is_outdated;
        if is_news && self.program.as_ref().is_some_and(|program| program.is_made_of(key)) {
            self.talk.tell(|said| said.is_outdated = true);
        }
    }

    /// Has the program run the other way, with hot reload or without: at once
    /// when it runs or gets ready to, else at the next "Run".
    pub fn change_way(&mut self) {
        if self.is_asleep() || self.is_over() {
            return;
        }
        // The Rinko there now ends with its program.
        self.talk.close();
        if self.can_run() {
            self.talk.tell(|said| said.stage = Stage::Over);
        } else {
            self.wait_for_rinko();
        }
    }

    fn wait_for_rinko(&mut self) {
        let version: u64 = self.said().version;
        (self.talk, self.rinko) = (Talk::waiting(version, self.waker.clone()), None);
        self.waker.wake();
    }

    /// Starts the program from its beginning, with everything it holds
    /// forgotten. After its end it waits for a Rinko: a newer one may have come.
    pub fn start_again(&mut self) {
        if self.is_over() {
            return self.wait_for_rinko();
        }
        if !self.has_hot_reload {
            // It says at once that it starts, though the old one may take a moment
            // to save.
            self.talk.tell(|said| *said = Said { version: said.version, answer_count: said.answer_count, ..Said::default() });
            self.talk.ask(&Ask::StartAgain);
            // Rinko waits for its end, and has no way to ask for it.
            if !self.app.guest_mut().is_some_and(Guest::end_program) {
                self.talk.ask(&Ask::Stop);
            }
            return;
        }
        self.talk.tell(|said| {
            said.program_starts();
            said.started_again = None;
            said.shows_at_next_start.clear();
            said.lines.clear();
        });
        self.talk.ask(&Ask::StartAgain);
    }

    /// Ends the program, one that hangs too. `ui`: that of the run's pane.
    pub fn stop(&mut self, ui: &mut PageUi) {
        self.tell_end();
        let end: Option<GuestEnd> = self.app.stop(ui);
        if end.is_some() {
            self.ending = end;
        }
    }

    /// Tells Rinko that it is to end, before the program is: it keeps what it
    /// built, for the next run to start with, while the program still saves.
    fn tell_end(&self) {
        self.talk.tell(|said| said.is_stopped = true);
        self.talk.ask(&Ask::Quit);
    }

    /// Moves the program into a window of its own (`is_own_window`), or back
    /// into the pane. A program that has not connected yet opens there once it
    /// does. Nothing with no program started.
    pub fn set_own_window(&mut self, is_own_window: bool) {
        let Some(guest) = self.app.guest_mut() else { return };
        if is_own_window { guest.detach() } else { guest.attach() }
    }

    /// Shows the program's newest picture. For `Page::before_draw` of its pane.
    pub fn before_draw(&mut self, host: &mut Host<'_, AppState>, gpu: &mut PageGpu<'_>) {
        self.app.before_draw(host, gpu);
    }

    /// Ends the program, as a close of its window would, and Rinko.
    ///
    /// Returns the end of the program, for the next run (`ending`).
    pub fn end(&mut self) -> Option<GuestEnd> {
        self.tell_end();
        self.tests = None;
        std::mem::replace(&mut self.app, GuestBox::new(NAMES.app)).end().or(self.ending.take())
    }

    /// Has the project's tests run beside the program from now on, or no more.
    /// They wait where the program does (`start_with`).
    pub fn run_tests(&mut self, is_on: bool) {
        if !is_on {
            self.tests = None;
            return;
        }
        let tests: &mut LiveTests = self.tests.get_or_insert_with(|| LiveTests::new(self.waker.clone()));
        if let Some((rinko, program)) = self.rinko.as_ref().zip(self.program.as_ref()) {
            tests.start_with(rinko, program);
        }
    }

    /// Asks the program that runs `words`, of `rinko ask`: `Said::answer` has what
    /// it says, one for each `number`.
    pub fn ask(&self, number: u32, words: &[&str]) {
        let words = words.iter().map(|word| word.to_string()).collect();
        self.talk.ask(&Ask::Question(Question { number, words, folder: self.on_disk.display().to_string() }));
    }

    /// The file `file` of the project says `text`, which nobody saved yet, and
    /// the running program shows it. `None`: it says what is on the disk again.
    /// Rinko keeps it for a program that starts again.
    ///
    /// Does nothing for a file of another project.
    pub fn tell_text(&self, file: &Path, text: Option<&str>) {
        let Ok(place) = file.strip_prefix(&self.project) else { return };
        let file: PathBuf = self.on_disk.join(place);
        self.talk.ask(&match text {
            Some(text) => Ask::SetText { file, text: text.to_string() },
            None => Ask::ForgetText { file },
        });
    }
}

/// Starts Rinko on `program`, in the box `app`. `version`: of what the run said
/// before.
fn start_rinko(app: &mut GuestBox, rinko: &Path, program: &LiveProgram, has_hot_reload: bool, version: u64, waker: &Waker) -> Result<Arc<Talk<Said>>, String> {
    let folder: PathBuf = as_on_disk(&program.folder);
    let path: String = folder.display().to_string();
    let mut words: Vec<&str> = vec!["run", "--talk", &path, "--bin", &program.name];
    words.extend((!has_hot_reload).then_some("--no-reload"));
    app.start(rinko_command(rinko, &words, folder), waker.clone())?;
    let guest: &mut Guest = app.guest_mut().ok_or("the program was not started")?;
    let pipes = Pipes { stdin: guest.take_stdin(), stdout: guest.take_stdout(), stderr: guest.take_stderr() };
    Talk::start(pipes, version, waker.clone()).map_err(|why| why.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when the app's TurboDot is not found in its lock: the pane then
    /// names Storvald's version alone.
    #[test]
    fn the_turbodot_of_a_project_is_read_from_its_lock() {
        let lock: &str = "version = 4\n\n[[package]]\nname = \"turbodot\"\nversion = \"0.8.0\"\nsource = \"registry\"\n\n[[package]]\nname = \"turbodot-wgpu\"\nversion = \"31.0.3\"\n";
        assert_eq!(turbodot_in(lock), Some("0.8.0"));
        assert_eq!(turbodot_in("[[package]]\nname = \"turbodot-wgpu\"\nversion = \"31.0.3\"\n"), None);
        assert_eq!(turbodot_in(""), None);
    }

    fn said(lines: &[&str]) -> Said {
        let mut said = Said::default();
        lines.iter().for_each(|line| said.take(line));
        said
    }

    #[test]
    fn each_line_of_rinko_is_understood() {
        let start: Said = said(&[r#"{"step":"reading your app's source"}"#]);
        assert_eq!((start.stage, start.has_run), (Stage::Prepares("reading your app's source".to_string()), false));
        let runs: Said = said(&[
            r#"{"started":{"seconds":3.5}}"#,
            r#"{"mistakes":{"is_held":true,"all":[{"file":"C:\\moon\\src\\main.rs","line":2,"column":5,"text":"expected `u32`","function":null,"kind":"waits"}]}}"#,
            r#"{"printed":{"line":"Hello","is_error":false}}"#,
        ]);
        assert_eq!((runs.stage, runs.has_run, runs.is_held), (Stage::Runs, true, true));
        assert_eq!(runs.mistakes, [Mistake { file: r"C:\moon\src\main.rs".into(), line: 2, column: 5, text: "expected `u32`".to_string(), function: None, kind: MistakeKind::Waits }]);
        assert_eq!(runs.lines, ["Hello"]);
        let panicked: Said = said(&[r#"{"panicked":{"message":"no star","file":"src/sky.rs","line":9,"calls":[]}}"#, r#"{"ended":{"code":null}}"#]);
        assert_eq!((panicked.panic, panicked.stage), (Some(Panic { message: "no star".to_string(), file: "src/sky.rs".into(), line: 9, calls: Vec::new() }), Stage::Ended(None)));
        assert_eq!(said(&[r#"{"failed":"the disk is full"}"#]).trouble.as_deref(), Some("the disk is full"));
        // The program runs all the time.
        let mut waits: Said = said(&[r#"{"started":{"seconds":0.4}}"#, r#"{"changes_wait":"reading your app's source"}"#]);
        assert_eq!((&waits.stage, waits.changes_wait.as_deref()), (&Stage::Runs, Some("reading your app's source")));
        waits.take(r#"{"goes_live":["gogo-ui"]}"#);
        assert_eq!(waits.goes_live, ["gogo-ui"]);
        waits.take(r#"{"changes_wait":null}"#);
        assert_eq!((waits.stage, waits.changes_wait, waits.goes_live), (Stage::Runs, None, Vec::new()));
        let started: Said = said(&[r#"{"goes_live":["gogo-ui"]}"#, r#"{"starts_again":{"changed":[],"why":"you changed `gogo-ui`"}}"#]);
        assert!(started.goes_live.is_empty() && started.started_again.is_some());
        let answered: Said = said(&[r#"{"answered":{"is_done":true,"number":7,"text":"ui/a.gogo:1 View"}}"#]);
        assert_eq!((answered.answer, answered.answer_count), (Some(Answer { number: 7, text: "ui/a.gogo:1 View".to_string(), is_done: true }), 1));
        assert!(said(&[r#"{"changed":{"functions":1,"milliseconds":3.2}}"#, r#"{"is_behind":true}"#]).is_behind);
        assert_eq!(said(&["Compiling moon", r#"{"new_news":1}"#]).stage, Stage::Prepares(String::new()), "passed over");
    }

    /// Red when the pane offers a start without hot reload where cargo stops too,
    /// or does not where only Rinko does.
    #[test]
    fn a_start_without_hot_reload_is_offered_where_it_may_help() {
        const MISTAKE: &str = r#"{"mistakes":{"is_held":true,"all":[{"file":"src/main.rs","line":2,"column":5,"text":"x","function":null,"kind":"waits"}]}}"#;
        const FAILED: &str = r#"{"failed":"Rinko 0.7 doesn't support Rust 1.101 yet"}"#;
        const STEP: &str = r#"{"step":"reading your app's source"}"#;
        let offers = |lines: &[&str]| said(lines).may_start_without_reload();
        assert_eq!([offers(&[STEP]), offers(&[STEP, MISTAKE]), offers(&[STEP, FAILED])], [false, false, true]);
        assert!(offers(&[STEP, &MISTAKE.replace("waits", "limit")]));
        assert!(!offers(&[STEP, r#"{"started":{"seconds":1.0}}"#, FAILED]), "it runs");
    }

    /// Red when a save during a build is not told of, or one before it still is.
    #[test]
    fn a_save_counts_until_the_next_build() {
        let mut said: Said = said(&[r#"{"step":"building the crates your app uses"}"#]);
        said.is_outdated = true;
        said.take(r#"{"started":{"seconds":2.0}}"#);
        assert!(said.is_outdated);
        said.take(r#"{"step":"building the crates your app uses"}"#);
        assert!(!said.is_outdated);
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

    /// Red when the change after it ends it, which shows nothing more of `main`.
    #[test]
    fn a_change_of_main_is_said_until_rinko_says_otherwise() {
        const CHANGED: &str = r#"{"changed":{"functions":1,"milliseconds":3.0}}"#;
        let mut said: Said = said(&[CHANGED, r#"{"shows_at_next_start":["main"]}"#, CHANGED]);
        assert_eq!(said.shows_at_next_start, ["main"]);
        said.take(r#"{"shows_at_next_start":[]}"#);
        assert_eq!(said.shows_at_next_start, [""; 0]);
    }

    #[test]
    fn only_the_last_lines_are_kept() {
        let mut said = Said::default();
        (0..LINES_KEPT + 5).for_each(|line| said.keep_line(line.to_string()));
        assert_eq!((said.lines.len(), said.lines[0].as_str()), (LINES_KEPT, "5"));
    }
}
