//! Runs a project's tests once, then after each save those that reach what
//! changed.

mod outcome;
mod players;
mod running;
mod show;
mod spare;
mod talk;

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};
use std::mem;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use rinko_player::message::Panic;

use crate::memory;
use crate::project::{Mistake, MistakeKind, Opening, Options, Test, TestCode, TestUpdate, TestedProject};
use crate::session::TIME_TO_REST;
use crate::watch::{Gathered, Watch};
use players::Place;
use running::{Planned, ProgramRun, Running, USUAL_TEST};
use spare::Spare;

pub use outcome::{Failure, Outcome};
pub use show::show;
pub use talk::{ask_of, line_of};

/// What a session says.
#[derive(Clone, Debug)]
pub enum News {
    /// What opening the project is at: "reading your app's source".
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
    /// A test that runs longer counts as failed. One that never ran has three
    /// times as long. One that passed has four times what it took, if that is
    /// more.
    pub time_limit: Duration,
    /// How many tests run at once. `None`: one less than the computer has cores,
    /// so that it still answers who works there.
    pub at_once: Option<usize>,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { options: Options::default(), skipper: None, ends_process: false, part_of_name: None, runs_once: false, time_limit: Duration::from_secs(60), at_once: None }
    }
}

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
        std::thread::spawn(move || asks.into_iter().all(|ask| events.send(Event::Ask(ask)).is_ok()));
    }
    let mut watch: Option<Watch> = None;
    // An editor's texts, which the disk has not.
    let mut unsaved: Vec<(PathBuf, String)> = Vec::new();
    loop {
        let project = match TestedProject::open(&settings.options, settings.part_of_name.clone(), settings.skipper.as_deref(), &|opening| if let Opening::Step(step) = opening { on_news(News::Step(step.to_string())) }) {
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
        let is_up_to_date: Result<(), String> = session.watch();
        unsaved.drain(..).for_each(|(file, text)| session.project.set_text(&file, text));
        let over: Over = match is_up_to_date {
            Ok(()) => {
                session.update();
                session.serve(&waiting)
            }
            Err(why) => Over::OpenAgain(why),
        };
        match over {
            Over::Quit => {
                let has_passed: bool = session.last.has_passed() && !session.is_wrong;
                if settings.ends_process {
                    mem::forget(session);
                }
                return Ok(has_passed);
            }
            Over::OpenAgain(why) => {
                on_news(News::Failed(why));
                session.cancel();
                (watch, unsaved) = (session.watch.take(), session.project.unsaved());
            }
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
    /// Its `Cargo.toml` is another, or it has another program. For a person.
    OpenAgain(String),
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
    /// How long each ran the last time, by the same.
    took: BTreeMap<(usize, String), Duration>,
    /// By program.
    spares: BTreeMap<usize, Spare>,
    broken: usize,
    running: Option<Running>,
    /// The tests that are over in this round.
    ran: Vec<usize>,
    round: u32,
    started: Instant,
    now: Summary,
    last: Summary,
    has_mistakes: bool,
    /// Whether some of the source does not compile, for which cargo runs no
    /// test, or the tests could not start.
    is_wrong: bool,
    /// Whether nothing is left to do until the next event.
    is_at_rest: bool,
    /// Whether this session has looked after the build folder.
    is_tidied: bool,
}

impl<'a> Session<'a> {
    fn new(project: TestedProject, watch: Option<Watch>, settings: &'a Settings, events: &'a Sender<Event>, on_news: &'a (dyn Fn(News) + Sync)) -> Session<'a> {
        Session { project, watch, settings, events, on_news, due: BTreeSet::new(), failed: BTreeMap::new(), took: BTreeMap::new(), spares: BTreeMap::new(), broken: 0, running: None, ran: Vec::new(), round: 0, started: Instant::now(), now: Summary::default(), last: Summary::default(), has_mistakes: false, is_wrong: false, is_at_rest: false, is_tidied: false }
    }

    /// Watches the project's files, and takes in what was saved while it was
    /// opened. An error: it has to be opened again.
    fn watch(&mut self) -> Result<(), String> {
        let Some(watch) = &mut self.watch else { return Ok(()) };
        watch.follow(self.project.watched());
        let changed: Vec<PathBuf> = self.project.look_again()?;
        changed.iter().try_for_each(|path| self.project.file_changed(path))
    }

    fn serve(&mut self, waiting: &Receiver<Event>) -> Over {
        while !(self.settings.runs_once && self.running.is_none()) {
            let event = match self.is_at_rest {
                true => waiting.recv().map_err(RecvTimeoutError::from),
                false => waiting.recv_timeout(TIME_TO_REST),
            };
            let event: Event = match event {
                Ok(event) => event,
                Err(RecvTimeoutError::Timeout) => {
                    if self.running.is_none() {
                        memory::give_back();
                        self.is_at_rest = true;
                    }
                    continue;
                }
                Err(RecvTimeoutError::Disconnected) => break,
            };
            let mut next: Option<Event> = Some(event);
            let mut edited = Gathered::new();
            while let Some(event) = next.take() {
                match event {
                    Event::File(path) => edited.add_file(path),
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
                next = edited.next(waiting);
            }
            if let Err(why) = edited.take().unwrap_or_default().iter().try_for_each(|path| self.project.file_changed(path)) {
                return Over::OpenAgain(why);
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
        let started: Instant = Instant::now();
        self.is_at_rest = false;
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
        self.is_wrong = update.is_held || update.mistakes.iter().any(|mistake| mistake.kind != MistakeKind::Limit);
        if update.is_held {
            return;
        }
        if update.has_new_tests {
            // The same tests have other places now.
            let place = |old: usize| self.project.tests().iter().position(|test| (test.program, &test.name) == (tests[old].program, &tests[old].name));
            self.due = mem::take(&mut self.due).into_iter().filter_map(place).collect();
            self.ran = mem::take(&mut self.ran).into_iter().filter_map(place).collect();
            (self.on_news)(News::Tests(self.shown_tests()));
        }
        self.broken = update.broken.len();
        self.due.extend(update.due);
        self.due.retain(|at| !update.broken.contains(at));
        self.run_due(started);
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
        self.spares.values().for_each(Spare::leave_code);
        self.round += 1;
    }

    /// `started`: when the edit came in.
    fn run_due(&mut self, started: Instant) {
        self.due.retain(|at| self.project.is_wanted(*at));
        let due: Vec<usize> = self.due.iter().copied().collect();
        let named: usize = self.project.tests().iter().filter(|test| self.project.has_name(test)).count();
        let wanted: usize = (0..self.project.tests().len()).filter(|at| self.project.is_wanted(*at)).count();
        self.now = Summary { ignored: named - wanted, broken: self.broken, left_alone: wanted.saturating_sub(self.broken + due.len()), made_seconds: started.elapsed().as_secs_f32(), ..Summary::default() };
        self.started = Instant::now();
        if due.is_empty() {
            return self.finish();
        }
        (self.on_news)(News::Runs { tests: due.clone() });
        match self.programs_of(&due) {
            Ok(programs) => {
                let (round, events): (u32, Sender<Event>) = (self.round, self.events.clone());
                let cores = || std::thread::available_parallelism().map_or(1, |it| it.get()).saturating_sub(1);
                let at_once: usize = self.settings.at_once.unwrap_or_else(cores).max(1);
                self.running = Some(Running::start(programs, at_once, move |test, outcome, took| _ = events.send(Event::Tested { round, test, outcome, took })));
            }
            Err(why) => {
                self.is_wrong = true;
                (self.on_news)(News::Failed(why));
            }
        }
    }

    fn programs_of(&mut self, due: &[usize]) -> Result<Vec<ProgramRun>, String> {
        self.project.write_programs(due).map_err(|why| format!("the programs that tests start: {why}"))?;
        self.by_program(due).into_iter().map(|(program, tests)| self.run_of(program, tests)).collect()
    }

    fn by_program(&self, tests: &[usize]) -> BTreeMap<usize, Vec<usize>> {
        let mut by_program: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        tests.iter().for_each(|at| by_program.entry(self.project.tests()[*at].program).or_default().push(*at));
        by_program
    }

    fn run_of(&mut self, program: usize, tests: Vec<usize>) -> Result<ProgramRun, String> {
        let (place, code): (Place, TestCode) = (self.place_of(program)?, self.project.code_of(program, &tests));
        let spare = self.spares.remove(&program).and_then(|spare| spare.take_for(&place, &code));
        let planned = |at: usize| {
            let (test, key): (Test, (usize, String)) = (self.project.tests()[at].clone(), self.key_of(at));
            let (took, limit): (Option<Duration>, Duration) = (self.took.get(&key).copied(), self.settings.time_limit);
            let limit: Duration = match took {
                // Nobody knows how long it takes, on a busy computer say.
                None => limit * 3,
                Some(took) if !self.failed.contains_key(&key) => limit.max(took * 4),
                Some(_) => limit,
            };
            Planned { at, test, takes: took.unwrap_or(USUAL_TEST), limit }
        };
        Ok(ProgramRun { place, code, tests: tests.into_iter().map(planned).collect(), keeps_prints: self.project.keeps_prints(), spare })
    }

    fn place_of(&self, program: usize) -> Result<Place, String> {
        let player: PathBuf = self.project.player_of(program).map_err(|why| format!("the program for the tests: {why}"))?;
        Ok(Place { player, folder: self.project.programs()[program].folder.clone(), env: self.project.env_of(program)? })
    }

    /// Has players ready for the next round, which is about the same tests, most
    /// likely. `ran`: those of this one.
    fn prepare_spares(&mut self, ran: &[usize]) {
        let took = |test: &usize| self.took.get(&self.key_of(*test)).copied().unwrap_or_default();
        let mut programs: Vec<(usize, Vec<usize>)> = self.by_program(ran).into_iter().collect();
        programs.sort_by_cached_key(|(_, tests)| Reverse(tests.iter().map(took).sum::<Duration>()));
        programs.truncate(spare::AT_MOST);
        // Those of earlier rounds make room.
        self.spares.retain(|program, _| programs.iter().all(|(other, _)| other != program));
        while self.spares.len() + programs.len() > spare::AT_MOST && self.spares.pop_first().is_some() {}
        for (program, tests) in programs {
            // An error comes again when they are to run.
            if let Ok(place) = self.place_of(program) {
                self.spares.insert(program, Spare::prepare(place, self.project.code_of(program, &tests)));
            }
        }
    }

    /// What a test is known by when the list is another.
    fn key_of(&self, test: usize) -> (usize, String) {
        let about: &Test = &self.project.tests()[test];
        (about.program, about.name.clone())
    }

    fn take(&mut self, test: usize, mut outcome: Outcome, took: Duration) {
        let has_failed: bool = matches!(outcome, Outcome::Failed(_));
        if let Outcome::Failed(Failure { panic: Some(panic), printed, .. }) = &mut outcome {
            let place = |panic: &Panic| format!(" panicked at {}:{}:", panic.file, panic.line);
            let before: String = place(panic);
            self.project.move_to_lines_now(panic);
            *panic = std::mem::take(panic).without_marks();
            *printed = printed.replace(&before, &place(panic));
        }
        self.due.remove(&test);
        self.failed.insert(self.key_of(test), has_failed);
        self.took.insert(self.key_of(test), took);
        self.ran.push(test);
        *(if has_failed { &mut self.now.failed } else { &mut self.now.passed }) += 1;
        (self.on_news)(News::Tested { test, outcome, seconds: took.as_secs_f32() });
        if self.due.is_empty() {
            self.finish();
        }
    }

    fn finish(&mut self) {
        self.now.ran_seconds = self.started.elapsed().as_secs_f32();
        let is_there = |(program, name): &(usize, String)| self.project.tests().iter().any(|test| (test.program, &test.name) == (*program, name));
        self.failed.retain(|test, has_failed| *has_failed && is_there(test));
        self.now.still_failing = self.failed.len().saturating_sub(self.now.failed);
        self.last = self.now;
        (self.on_news)(News::Ran(self.now));
        self.project.ask_for([]);
        // Its players are ending: they hold the code no longer than that.
        self.cancel();
        let ran: Vec<usize> = mem::take(&mut self.ran);
        if !self.settings.runs_once {
            self.prepare_spares(&ran);
        }
        // An error costs the next start its time, and nothing else.
        _ = self.project.keep_answers();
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
