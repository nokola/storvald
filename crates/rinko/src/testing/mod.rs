//! Runs a project's tests once, then after each save those that reach what
//! changed.

mod outcome;
mod players;
mod show;
mod talk;

use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

use crate::project::{Mistake, Options, Test, TestUpdate, TestedProject};
use crate::session::Watch;
use players::{ProgramRun, Running};

pub use outcome::{Failure, Outcome};
pub use show::show;
pub use talk::{ask_of, line_of};

/// What a session says.
#[derive(Clone, Debug)]
pub enum News {
    /// What opening the project is at: "reads the source".
    Step(String),
    /// Every test there is. Again when an edit made it another list. A number
    /// for a test is always its place in the last one.
    Tests(Vec<ShownTest>),
    /// All mistakes there are now. None: the last ones are gone. `is_held`: no
    /// test runs until they are.
    Mistakes { mistakes: Vec<Mistake>, is_held: bool },
    /// These tests run now. What still ran of an earlier round does not end.
    Runs { tests: Vec<usize> },
    Tested { test: usize, outcome: Outcome, seconds: f32 },
    /// The round is over.
    Ran(Summary),
    /// Something went wrong that is no mistake in the source.
    Failed(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ShownTest {
    /// Which program it is in: `gogo-ui src/lib.rs`.
    pub program: String,
    /// `parse::tests::a_number`.
    pub name: String,
    pub place: Option<(PathBuf, u32)>,
    pub ignored: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Summary {
    /// Of the tests that ran.
    pub passed: usize,
    pub failed: usize,
    /// Tests that failed in an earlier round and were not reached by this one.
    pub still_failing: usize,
    /// Tests that reach source that does not compile.
    pub broken: usize,
    pub ignored: usize,
    /// Tests that reach nothing that changed.
    pub left_alone: usize,
    /// How long Rinko took to read the edit and make its code, and then the
    /// tests.
    pub made_seconds: f32,
    pub ran_seconds: f32,
}

impl Summary {
    pub fn has_passed(&self) -> bool {
        self.failed + self.still_failing + self.broken == 0
    }
}

/// What a session can be told.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Ask {
    /// An editor's text of a file, saved or not.
    SetText { file: PathBuf, text: String },
    RunAll,
    /// Runs these tests, whether anything changed for them or not.
    Run { tests: Vec<usize> },
    /// Ends the tests that run.
    Stop,
    Quit,
}

#[derive(Clone, Debug)]
pub struct Settings {
    pub options: Options,
    /// A program that starts with `project::skip_checks`: `rinko` itself.
    pub skipper: Option<PathBuf>,
    /// See `session::Settings`.
    pub ends_process: bool,
    /// Only tests with this in their name.
    pub part_of_name: Option<String>,
    /// Ends after the first round.
    pub runs_once: bool,
    /// A test that runs longer counts as failed.
    pub time_limit: Duration,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { options: Options::default(), skipper: None, ends_process: false, part_of_name: None, runs_once: false, time_limit: Duration::from_secs(60) }
    }
}

/// Several saves come together, and one save as several events.
const TIME_TO_GATHER: Duration = Duration::from_millis(10);

enum Event {
    File(PathBuf),
    Ask(Ask),
    /// Of the round with this number: what an earlier one still says is out of
    /// date.
    Tested { round: u32, test: usize, outcome: Outcome, took: Duration },
}

/// Runs the tests until `asks` says `Quit`, or once. Returns whether all of
/// them passed.
pub fn run(settings: Settings, asks: Option<Receiver<Ask>>, on_news: impl Fn(News) + Sync) -> Result<bool, String> {
    let (events, waiting) = mpsc::channel();
    if let Some(asks) = asks {
        let events: Sender<Event> = events.clone();
        std::thread::spawn(move || {
            for ask in asks {
                if events.send(Event::Ask(ask)).is_err() {
                    break;
                }
            }
        });
    }
    let mut watch: Option<Watch> = None;
    loop {
        let project = match TestedProject::open(&settings.options, settings.part_of_name.clone(), settings.skipper.as_deref(), &|step| on_news(News::Step(step.to_string()))) {
            Ok(project) => project,
            // It was open before: the next save can mend it.
            Err(why) if watch.is_some() => {
                on_news(News::Failed(why));
                match hears_of_save(&waiting) {
                    true => continue,
                    false => return Ok(false),
                }
            }
            Err(why) => return Err(why),
        };
        if watch.is_none() && !settings.runs_once {
            let events: Sender<Event> = events.clone();
            watch = Some(Watch::new(move |path| _ = events.send(Event::File(path)))?);
        }
        let mut session = Session::new(project, watch.take(), &settings, &events, &on_news);
        session.update();
        match session.serve(&waiting) {
            Over::Quit => {
                let has_passed: bool = session.last.has_passed() && !session.is_wrong;
                if settings.ends_process {
                    mem::forget(session);
                }
                return Ok(has_passed);
            }
            // Its `Cargo.toml` is another, or it has another program.
            Over::OpenAgain => watch = session.watch.take(),
        }
    }
}

/// Waits for a changed file. Returns false when everything is over before one
/// comes.
fn hears_of_save(waiting: &Receiver<Event>) -> bool {
    let over = |event| match event {
        Event::File(_) => Some(false),
        Event::Ask(Ask::Quit) => Some(true),
        _ => None,
    };
    waiting.iter().find_map(over) == Some(false)
}

enum Over {
    Quit,
    OpenAgain,
}

struct Session<'a> {
    project: TestedProject,
    /// `None`: it runs once.
    watch: Option<Watch>,
    settings: &'a Settings,
    events: &'a Sender<Event>,
    on_news: &'a (dyn Fn(News) + Sync),
    /// Tests that have to run and have not, by place in the project's list.
    due: BTreeSet<usize>,
    /// How each test ended last, by its program and its name: its place is
    /// another when the list is.
    failed: BTreeMap<(usize, String), bool>,
    broken: usize,
    running: Option<Running>,
    round: u32,
    begun: Instant,
    now: Summary,
    last: Summary,
    has_mistakes: bool,
    /// Whether some of the source does not compile, for which cargo runs no
    /// test, or the tests could not start.
    is_wrong: bool,
    /// Whether this session has looked after the build folder.
    is_tidied: bool,
}

impl<'a> Session<'a> {
    fn new(project: TestedProject, watch: Option<Watch>, settings: &'a Settings, events: &'a Sender<Event>, on_news: &'a (dyn Fn(News) + Sync)) -> Session<'a> {
        Session { project, watch, settings, events, on_news, due: BTreeSet::new(), failed: BTreeMap::new(), broken: 0, running: None, round: 0, begun: Instant::now(), now: Summary::default(), last: Summary::default(), has_mistakes: false, is_wrong: false, is_tidied: false }
    }

    fn serve(&mut self, waiting: &Receiver<Event>) -> Over {
        while !(self.settings.runs_once && self.running.is_none()) {
            let Ok(event) = waiting.recv() else { break };
            let mut next: Option<Event> = Some(event);
            let mut files: Vec<PathBuf> = Vec::new();
            let until: Instant = Instant::now() + TIME_TO_GATHER;
            while let Some(event) = next.take() {
                match event {
                    Event::File(path) if !files.contains(&path) => files.push(path),
                    Event::File(_) => {}
                    Event::Ask(Ask::SetText { file, text }) => self.project.set_text(&file, text),
                    Event::Ask(Ask::Quit) => {
                        self.cancel();
                        return Over::Quit;
                    }
                    Event::Ask(Ask::Stop) => {
                        self.cancel();
                        self.due.clear();
                    }
                    Event::Ask(Ask::RunAll) => self.run_also((0..self.project.tests().len()).filter(|at| self.project.is_wanted(*at)).collect()),
                    Event::Ask(Ask::Run { tests }) => self.run_also(tests),
                    Event::Tested { round, test, outcome, took } if round == self.round => self.take(test, outcome, took),
                    Event::Tested { .. } => {}
                }
                // A text comes alone, and shows at once.
                next = match files.is_empty() {
                    true => waiting.try_recv().ok(),
                    false => until.checked_duration_since(Instant::now()).and_then(|left| waiting.recv_timeout(left).ok()),
                };
            }
            for path in &files {
                if let Err(why) = self.project.file_changed(path) {
                    (self.on_news)(News::Failed(why));
                    self.cancel();
                    return Over::OpenAgain;
                }
            }
            // Not for a file that is no source: a test can write one, and its
            // round would never end.
            if self.project.has_edits() {
                self.update();
            }
        }
        Over::Quit
    }

    /// Takes the edits in, and runs what they reach.
    fn update(&mut self) {
        let begun: Instant = Instant::now();
        self.cancel();
        let tests: Vec<Test> = self.project.tests().to_vec();
        let update: TestUpdate = self.project.update();
        if let Some(watch) = &mut self.watch {
            watch.follow(self.project.watched());
        }
        if self.has_mistakes || !update.mistakes.is_empty() {
            self.has_mistakes = !update.mistakes.is_empty();
            (self.on_news)(News::Mistakes { mistakes: update.mistakes.clone(), is_held: update.is_held });
        }
        self.is_wrong = update.is_held || update.mistakes.iter().any(|mistake| !mistake.is_limit);
        if update.is_held {
            return;
        }
        if update.has_new_tests {
            // The same tests have other places now.
            let place = |old: usize| self.project.tests().iter().position(|test| (test.program, &test.name) == (tests[old].program, &tests[old].name));
            self.due = mem::take(&mut self.due).into_iter().filter_map(place).collect();
            (self.on_news)(News::Tests(self.shown_tests()));
        }
        self.broken = update.broken.len();
        self.due.extend(update.due);
        self.due.retain(|at| !update.broken.contains(at));
        self.run_due(begun);
    }

    fn run_also(&mut self, tests: Vec<usize>) {
        self.due.extend(tests.iter().copied());
        self.project.ask_for(tests);
        self.update();
    }

    /// Ends the round that runs. What it has not run stays due.
    fn cancel(&mut self) {
        if let Some(running) = self.running.take() {
            running.cancel();
        }
        self.round += 1;
    }

    /// `begun`: when the edit came in.
    fn run_due(&mut self, begun: Instant) {
        self.due.retain(|at| self.project.is_wanted(*at));
        let due: Vec<usize> = self.due.iter().copied().collect();
        let named: usize = self.project.tests().iter().filter(|test| self.project.has_name(test)).count();
        let wanted: usize = (0..self.project.tests().len()).filter(|at| self.project.is_wanted(*at)).count();
        self.now = Summary { ignored: named - wanted, broken: self.broken, left_alone: wanted.saturating_sub(self.broken + due.len()), made_seconds: begun.elapsed().as_secs_f32(), ..Summary::default() };
        self.begun = Instant::now();
        if due.is_empty() {
            return self.finish();
        }
        (self.on_news)(News::Runs { tests: due.clone() });
        match self.programs_of(&due) {
            Ok(programs) => {
                let (round, events): (u32, Sender<Event>) = (self.round, self.events.clone());
                self.running = Some(Running::start(programs, self.settings.time_limit, move |test, outcome, took| _ = events.send(Event::Tested { round, test, outcome, took })));
            }
            Err(why) => {
                self.is_wrong = true;
                (self.on_news)(News::Failed(why));
            }
        }
    }

    fn programs_of(&self, due: &[usize]) -> Result<Vec<ProgramRun>, String> {
        self.project.write_programs(due).map_err(|why| format!("the programs that tests start: {why}"))?;
        let mut by_program: BTreeMap<usize, Vec<(usize, Test)>> = BTreeMap::new();
        for &at in due {
            let test: &Test = &self.project.tests()[at];
            by_program.entry(test.program).or_default().push((at, test.clone()));
        }
        let run_of = |(program, tests): (usize, Vec<(usize, Test)>)| {
            let places: Vec<usize> = tests.iter().map(|(at, _)| *at).collect();
            let player: PathBuf = self.project.player_of(program).map_err(|why| format!("the program for the tests: {why}"))?;
            Ok(ProgramRun { player, folder: self.project.programs()[program].folder.clone(), env: self.project.env_of(program)?, code: self.project.code_of(program, &places), tests })
        };
        by_program.into_iter().map(run_of).collect()
    }

    fn take(&mut self, test: usize, outcome: Outcome, took: Duration) {
        let has_failed: bool = matches!(outcome, Outcome::Failed(_));
        self.due.remove(&test);
        let about: &Test = &self.project.tests()[test];
        self.failed.insert((about.program, about.name.clone()), has_failed);
        *(if has_failed { &mut self.now.failed } else { &mut self.now.passed }) += 1;
        (self.on_news)(News::Tested { test, outcome, seconds: took.as_secs_f32() });
        if self.due.is_empty() {
            self.finish();
        }
    }

    fn finish(&mut self) {
        self.now.ran_seconds = self.begun.elapsed().as_secs_f32();
        let is_there = |(program, name): &(usize, String)| self.project.tests().iter().any(|test| (test.program, &test.name) == (*program, name));
        self.failed.retain(|test, has_failed| *has_failed && is_there(test));
        self.now.still_failing = self.failed.len().saturating_sub(self.now.failed);
        self.last = self.now;
        (self.on_news)(News::Ran(self.now));
        self.project.ask_for([]);
        // Its players are ending: they hold the code no longer than that.
        self.cancel();
        // An error costs the next start its time, and nothing else.
        _ = self.project.keep_asked();
        if !mem::replace(&mut self.is_tidied, true) {
            std::thread::spawn(self.project.tidy());
        }
    }

    fn shown_tests(&self) -> Vec<ShownTest> {
        let programs = self.project.programs();
        let shown = |test: &Test| {
            let program = &programs[test.program];
            let source: String = program.source.strip_prefix(&program.folder).unwrap_or(&program.source).display().to_string().replace('\\', "/");
            ShownTest { program: format!("{} {source}", program.package), name: test.name.clone(), place: test.place.clone(), ignored: test.ignored.clone() }
        };
        self.project.tests().iter().map(shown).collect()
    }
}
