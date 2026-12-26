//! A project's tests: the code of each, and which an edit reaches.
//!
//! The library with its own tests, each program and each file in `tests/` is
//! a program of its own to cargo, built and linked by itself. Here all of them
//! are made as one: they use the same library, whose code is made once. A
//! player gets what the tests need that it runs.

use std::collections::BTreeMap;
use std::io;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hir_def::StaticId;
use rinko_player::message::{Change, NamedTest, TESTS};
use rinko_talk::Panic;
use rustc_hash::FxHashSet;
use salsa::Database as _;

use super::compiled::Changed;
use super::failed::Failed;
use super::made::{HeldCode, KeptInstance, Made, in_round, kept};
use super::metadata::{Options, Purpose};
use super::find_tests::Test;
use super::mistakes::Mistake;
use super::redo::Redo;
use super::round::Round;
use super::sources::{Broken, Sources};
use super::targets::RootCrate;
use super::{OnStep, main_of};
use crate::player_build;
use crate::world::{Instance, What, allocator_in};

/// An open project whose tests run.
pub struct TestedProject {
    sources: Sources,
    /// What was in the `tests` folders as the project was opened.
    test_files: FxHashSet<PathBuf>,
    /// Shared with `TestCode`s that are still held.
    made: Arc<Made>,
    tests: Vec<Test>,
    /// Only tests with this in their name run.
    part_of_name: Option<String>,
    /// Ignored tests that somebody wants to run now, by place in `tests`.
    asked: FxHashSet<usize>,
    /// Beside `tests`: what runs each.
    roots: Vec<KeptInstance>,
    /// Keeps apart what each test prints (`TestRun::keeps_prints`), with its
    /// name.
    keeper: Option<(KeptInstance, String)>,
    /// Beside `programs`: those with an allocator of their own.
    allocators: Vec<Option<AllocatorCode>>,
    /// Programs that a test starts, by their place in `programs`.
    started: Vec<usize>,
    /// Programs with a test that starts them again (`message::TESTS`): the code
    /// of all their tests is made.
    start_themselves: FxHashSet<usize>,
    starters: Starters,
    /// What an update held back still has to do.
    owed: Redo,
    /// The code of the first round is made.
    has_code: bool,
}

/// The code that starts programs, and all that uses it, as the last round left
/// it.
#[derive(Default)]
struct Starters {
    /// By program, the code that names its place.
    of: BTreeMap<usize, FxHashSet<KeptInstance>>,
    /// The code that may start its own program again for some of its tests.
    own: FxHashSet<KeptInstance>,
}

/// Arguments that a program with tests takes.
const TEST_ARGUMENTS: [&str; 5] = ["--exact", "--ignored", "--include-ignored", "--nocapture", "--test-threads"];

/// What some tests need to run, for a player that runs only those.
pub struct TestCode {
    made: Arc<Made>,
    roots: Vec<KeptInstance>,
    allocator: Option<AllocatorCode>,
}

/// What gives a player the program's `#[global_allocator]`
/// (`Change::allocator`).
#[derive(Clone)]
struct AllocatorCode {
    root: KeptInstance,
    name: String,
}

impl TestCode {
    /// All the code. Takes a while for a large program.
    ///
    /// The program's own allocator comes first and alone: what the player
    /// takes to read the rest is that one's already.
    pub fn changes(&self) -> Vec<Change> {
        let first = self.allocator.iter().map(|one| Change { allocator: Some(one.name.clone()), ..self.change(1, [one.root].into_iter()) });
        first.chain([self.change(2, self.roots.iter().copied())]).collect()
    }

    /// Notes which code this is, for `since`.
    pub fn held(&self) -> HeldCode {
        self.made.held(self.roots.iter().copied().chain(self.allocator.iter().map(|one| one.root)))
    }

    /// Whether a player with `held` can take the rest. Not when the program's
    /// own allocator is another one now: what it gave out is in use.
    pub fn can_follow(&self, held: &HeldCode) -> bool {
        self.made.is_held(held, self.allocator.iter().map(|one| one.root))
    }

    /// What a player with `held` lacks of it. `None`: nothing.
    pub fn since(&self, held: &HeldCode) -> Option<Change> {
        let (functions, data) = self.made.code_since(held, self.roots.iter().copied());
        (!functions.is_empty() || !data.is_empty()).then(|| Change { number: 3, functions, data, ..Change::default() })
    }

    fn change(&self, number: u64, roots: impl Iterator<Item = KeptInstance>) -> Change {
        let (functions, data) = self.made.code_of(roots);
        Change { number, functions, data, ..Change::default() }
    }
}

/// What `TestedProject::update` found.
#[derive(Debug, Default)]
pub struct TestUpdate {
    pub mistakes: Vec<Mistake>,
    /// Nothing of the edits is taken in until these mistakes are gone: with
    /// them, nobody knows what belongs to what.
    pub is_held: bool,
    /// Whether `tests` is another list than before.
    pub has_new_tests: bool,
    /// The tests that something they reach changed for, by place in `tests`.
    pub due: Vec<usize>,
    /// Those that can't run: they reach source that does not compile.
    pub broken: Vec<usize>,
    /// How many functions were made, and how long everything took.
    pub made_count: usize,
    pub took: Duration,
}

impl TestedProject {
    /// Loads the project and builds its player. `skipper`: see `skip_checks`.
    /// `part_of_name`: only tests with this in their name run, and nothing is
    /// made for the others.
    pub fn open(options: &Options, part_of_name: Option<String>, skipper: Option<&Path>, on_step: OnStep<'_>) -> Result<TestedProject, String> {
        let sources: Sources = Sources::open(&Options { purpose: Purpose::Test, ..options.clone() }, skipper, None, on_step)?;
        std::fs::create_dir_all(sources.metadata.test_folder()).map_err(|why| why.to_string())?;
        let test_files: FxHashSet<PathBuf> = sources.metadata.programs.iter().flat_map(|program| files_in(program.folder.join("tests"))).collect();
        let not_tests = sources.metadata.programs.iter().filter(|program| !program.is_test);
        let places = not_tests.map(|program| sources.metadata.program_to_start(program).display().to_string());
        let made = Made::looking_for(places.chain(TEST_ARGUMENTS.map(str::to_string)).collect());
        Ok(TestedProject { sources, test_files, made: Arc::new(made), tests: Vec::new(), part_of_name, asked: FxHashSet::default(), roots: Vec::new(), keeper: None, allocators: Vec::new(), started: Vec::new(), start_themselves: FxHashSet::default(), starters: Starters::default(), owed: Redo::everything(), has_code: false })
    }

    pub fn programs(&self) -> &[RootCrate] {
        &self.sources.metadata.programs
    }

    pub fn tests(&self) -> &[Test] {
        &self.tests
    }

    pub fn has_name(&self, test: &Test) -> bool {
        self.part_of_name.as_ref().is_none_or(|part| test.name.contains(part))
    }

    /// Whether the test runs when something it reaches changed.
    pub fn is_wanted(&self, test: usize) -> bool {
        self.tests.get(test).is_some_and(|one| self.has_name(one) && (one.ignored.is_none() || self.asked.contains(&test)))
    }

    /// Has these ignored tests run too, until the next call. `update` makes
    /// their code.
    pub fn ask_for(&mut self, tests: impl IntoIterator<Item = usize>) {
        self.asked = tests.into_iter().collect();
    }

    /// The program live code runs in.
    pub fn player(&self) -> &Path {
        &self.sources.player.program
    }

    /// What cargo has in the environment of a program that runs its tests.
    pub fn env_of(&self, program: usize) -> Result<Vec<(String, String)>, String> {
        let mut env: Vec<(String, String)> = self.sources.env_of_program(&self.programs()[program])?;
        if self.start_themselves.contains(&program) {
            env.push((TESTS.to_string(), self.sources.metadata.file_of_tests(&self.programs()[program]).display().to_string()));
        }
        Ok(env)
    }

    /// See `Metadata::changed`.
    pub fn changed(&self) -> Changed {
        self.sources.metadata.changed()
    }

    /// See `Sources::watched`.
    pub fn watched(&self) -> Vec<(PathBuf, bool)> {
        self.sources.watched()
    }

    /// See `Sources::set_text`.
    pub fn set_text(&mut self, file: &Path, text: String) {
        self.sources.set_text(file, text);
    }

    /// See `Sources::file_changed`. An error also when the project's crates can
    /// be others now, and for a file in `tests/` that is new or gone: each is a
    /// program.
    pub fn file_changed(&mut self, path: &Path) -> Result<(), String> {
        let was_there: bool = self.test_files.contains(path);
        let may_be_program: bool = path.extension().is_some_and(|it| it == "rs") && self.programs().iter().any(|program| path.parent() == Some(&program.folder.join("tests")));
        if may_be_program && path.exists() != was_there {
            return Err(format!("{} is {}", path.display(), if was_there { "gone" } else { "new" }));
        }
        self.sources.file_changed(path)?;
        if self.sources.has_other_crates() { Err(format!("{} changed", path.display())) } else { Ok(()) }
    }

    /// See `Sources::look_again`. An error: as from `file_changed`.
    pub fn look_again(&mut self) -> Result<Vec<PathBuf>, String> {
        let changed: Vec<PathBuf> = self.sources.look_again();
        if self.sources.answers.has_same_programs() { Ok(changed) } else { Err("the project has other files with tests".to_string()) }
    }

    /// See `Sources::unsaved`.
    pub fn unsaved(&self) -> Vec<(PathBuf, String)> {
        self.sources.unsaved()
    }

    /// See `Sources::has_edits`.
    pub fn has_edits(&self) -> bool {
        self.sources.has_edits()
    }

    /// Makes what the edits since the last call changed, and finds the tests
    /// that reach it.
    ///
    /// WARNING: panics when anyone still holds a `TestCode`.
    pub fn update(&mut self) -> TestUpdate {
        let started: Instant = Instant::now();
        let mut redo: Redo = mem::take(&mut self.owed);
        redo.add(self.sources.take_edits_in(&self.made));

        let mut update = TestUpdate::default();
        let (broken, outside) = self.sources.broken_functions();
        if !outside.is_empty() {
            self.owed = redo;
            return TestUpdate { mistakes: self.sources.mistakes_before(outside, broken), is_held: true, took: started.elapsed(), ..update };
        }
        let is_all_of_some: bool = !redo.all_of.is_empty();
        if mem::take(&mut self.sources.has_other_tests) || is_all_of_some {
            let (tests, roots) = self.sources.find_tests();
            update.has_new_tests = tests != self.tests;
            let is_another_list: bool = !tests.iter().map(|test| (test.program, &test.name)).eq(self.tests.iter().map(|test| (test.program, &test.name)));
            if is_another_list {
                self.asked.clear();
            }
            (self.tests, self.roots) = (tests, roots);
            self.keeper = self.sources.find_keeper().map(|keeper| (keeper, self.sources.in_world(|world| world.name(&in_round(keeper))).to_string()));
        }
        if is_all_of_some {
            self.allocators = self.find_allocators();
        }
        let mut failed: Vec<Failed> = Vec::new();
        let mut changed: FxHashSet<KeptInstance> = self.take_round(&redo, &broken, &mut update, &mut failed);
        let newly_started: Vec<usize> = self.starters.of.keys().copied().filter(|program| !self.started.contains(program)).collect();
        let start_themselves: FxHashSet<usize> = self.programs_of(&self.starters.own);
        if !newly_started.is_empty() || !start_themselves.is_subset(&self.start_themselves) {
            self.started.extend(newly_started);
            self.start_themselves.extend(start_themselves);
            changed.extend(self.take_round(&Redo::default(), &broken, &mut update, &mut failed));
        }
        if is_all_of_some {
            self.made_mut().forget_unread_data();
        }
        update.mistakes = self.sources.with_gaps(self.sources.mistakes_of(Vec::new(), &broken, &failed.iter().collect::<Vec<_>>()), &self.made);
        self.find_due(changed, &mut update);
        if !mem::replace(&mut self.has_code, true) {
            // As in `Project::update`.
            self.sources.loaded.db.trigger_lru_eviction();
        }
        update.took = started.elapsed();
        update
    }

    /// See `Sources::keep_answers`.
    pub fn keep_answers(&mut self) -> Result<(), String> {
        self.sources.keep_answers()
    }

    /// See `Sources::tidy`.
    pub fn tidy(&self) -> impl FnOnce() + Send + 'static {
        self.sources.tidy()
    }

    fn made_mut(&mut self) -> &mut Made {
        Arc::get_mut(&mut self.made).expect("nobody runs the code before an edit any more")
    }

    /// Returns the pieces that do something else now, and adds to `failed` what
    /// could not be made.
    fn take_round(&mut self, redo: &Redo, broken: &Broken, update: &mut TestUpdate, failed: &mut Vec<Failed>) -> FxHashSet<KeptInstance> {
        let mains = self.started.iter().filter_map(|program| self.main_of(*program));
        let allocators = self.allocators.iter().flatten().map(|one| one.root);
        let tests = self.roots.iter().enumerate().filter(|(at, _)| self.is_wanted(*at) || self.start_themselves.contains(&self.tests[*at].program)).map(|(_, root)| *root);
        let keeper = self.keeper.iter().map(|(keeper, _)| *keeper);
        let roots: Vec<Instance<'_>> = tests.chain(mains).chain(allocators).chain(keeper).map(in_round).collect();
        let round: Round = self.sources.round(&self.made, &roots, redo, broken, false);
        update.made_count += round.made_count;
        let changed: FxHashSet<KeptInstance> = self.made.changed(&round);
        let kept: Vec<Failed> = self.made_mut().keep(round);
        // With a Rust that dropped what the keeper needs: no mistake of the
        // project's.
        failed.extend(kept.into_iter().filter(|one| self.keeper.as_ref().is_none_or(|(_, name)| *name != one.name)));
        self.starters = self.find_starters();
        changed
    }

    fn find_due(&self, changed: FxHashSet<KeptInstance>, update: &mut TestUpdate) {
        let without: FxHashSet<usize> = self.tests_that_reach(self.made.with_mistakes());
        update.due = self.tests_that_reach(changed).into_iter().filter(|test| !without.contains(test)).collect();
        update.broken = without.into_iter().collect();
        update.due.sort_unstable();
        update.broken.sort_unstable();
    }

    /// The tests that need one of these pieces to run: in their own code, or in
    /// that of a program they start.
    fn tests_that_reach(&self, pieces: FxHashSet<KeptInstance>) -> FxHashSet<usize> {
        let mut reached: FxHashSet<KeptInstance> = self.made.users(pieces);
        if reached.is_empty() {
            return FxHashSet::default();
        }
        // Everything in a program takes memory from its allocator.
        for (program, _) in self.allocators.iter().enumerate().filter(|(_, one)| one.as_ref().is_some_and(|one| reached.contains(&one.root))).collect::<Vec<_>>() {
            reached.extend(self.roots_of(program));
            reached.extend(self.main_of(program));
        }
        let changed_programs = self.started.iter().filter(|program| self.main_of(**program).is_some_and(|main| reached.contains(&main)));
        let starters: Vec<KeptInstance> = changed_programs.filter_map(|program| self.starters.of.get(program)).flatten().copied().collect();
        reached.extend(starters);
        // Nobody knows which of its program's tests such a one starts.
        reached.extend(self.programs_of(&reached).into_iter().flat_map(|program| self.roots_of(program)).filter(|root| self.starters.own.contains(root)));
        (0..self.roots.len()).filter(|at| reached.contains(&self.roots[*at]) && self.is_wanted(*at)).collect()
    }

    /// What runs the program's tests.
    fn roots_of(&self, program: usize) -> impl Iterator<Item = KeptInstance> {
        self.tests.iter().zip(&self.roots).filter(move |(test, _)| test.program == program).map(|(_, root)| *root)
    }

    /// Puts the lines that a panic names where they are in the source now.
    pub fn move_to_lines_now(&self, panic: &mut Panic) {
        self.made.move_to_lines_now(&self.sources.loaded.db, panic);
    }

    // ---- what runs

    /// `tests`: by their place in `tests()`, all of `program`.
    pub fn code_of(&self, program: usize, tests: &[usize]) -> TestCode {
        let keeper = self.keeper.iter().map(|(keeper, _)| *keeper);
        self.code(program, tests.iter().map(|at| self.roots[*at]).chain(keeper).collect())
    }

    fn code(&self, program: usize, roots: Vec<KeptInstance>) -> TestCode {
        TestCode { made: self.made.clone(), roots, allocator: self.allocators[program].clone() }
    }

    /// See `TestRun::keeps_prints`.
    pub fn keeps_prints(&self) -> Option<String> {
        self.keeper.as_ref().map(|(_, name)| name.clone())
    }

    /// The player for this program's tests, under the program's name.
    pub fn player_of(&self, program: usize) -> io::Result<PathBuf> {
        let place: PathBuf = self.sources.metadata.program_of_tests(&self.programs()[program]);
        player_build::put_player(self.player(), &place)?;
        Ok(place)
    }

    /// Writes the programs that these tests start, as they are now.
    pub fn write_programs(&self, tests: &[usize]) -> io::Result<()> {
        let roots: Vec<KeptInstance> = tests.iter().map(|at| self.roots[*at]).collect();
        for (program, starters) in &self.starters.of {
            if roots.iter().any(|root| starters.contains(root)) {
                self.write_program(*program)?;
            }
        }
        for program in self.programs_of(&roots.into_iter().filter(|root| self.starters.own.contains(root)).collect()) {
            self.write_tests_of(program)?;
        }
        Ok(())
    }

    fn write_program(&self, program: usize) -> io::Result<()> {
        let Some(main) = self.main_of(program) else { return Ok(()) };
        let name: String = self.sources.in_world(|world| world.name(&in_round(main))).to_string();
        player_build::write_alone(self.player(), &self.place(program), self.code(program, vec![main]).changes(), name)
    }

    fn write_tests_of(&self, program: usize) -> io::Result<()> {
        let tests: Vec<usize> = (0..self.tests.len()).filter(|at| self.tests[*at].program == program).collect();
        let named = |at: &usize| {
            let Test { name, function, ignored, should_panic, .. } = &self.tests[*at];
            let should_panic: Option<String> = should_panic.as_ref().map(|panic| panic.expected.clone().unwrap_or_default());
            NamedTest { name: name.clone(), function: function.clone(), is_ignored: ignored.is_some(), should_panic }
        };
        let file: PathBuf = self.sources.metadata.file_of_tests(&self.programs()[program]);
        player_build::write_tests(&file, self.code_of(program, &tests).changes(), tests.iter().map(named).collect())
    }

    fn find_starters(&self) -> Starters {
        const ASKS: &str = "std::env::current_exe";
        // As a constant of the source has it (`env!("CARGO_BIN_EXE_…")`).
        let place_of = |program: usize| self.place(program).display().to_string();
        let not_tests = self.programs().iter().enumerate().filter(|(_, program)| !program.is_test).map(|(at, _)| at);
        let of = not_tests.map(|at| (at, self.made.users(self.made.that_name(&[&place_of(at)])))).filter(|(_, starters)| !starters.is_empty()).collect();
        // It asks for the program's file, and names an argument.
        let mut own: FxHashSet<KeptInstance> = self.made.users(self.made.that_name(&TEST_ARGUMENTS));
        if !own.is_empty() {
            let asks: FxHashSet<KeptInstance> = self.made.users(self.made.that_call(ASKS, self.sources.symbol(ASKS)));
            own.retain(|one| asks.contains(one));
        }
        Starters { of, own }
    }

    /// The programs of the tests among these.
    fn programs_of(&self, reached: &FxHashSet<KeptInstance>) -> FxHashSet<usize> {
        self.tests.iter().zip(&self.roots).filter(|(_, root)| reached.contains(root)).map(|(test, _)| test.program).collect()
    }

    fn main_of(&self, program: usize) -> Option<KeptInstance> {
        main_of(&self.sources.loaded.db, self.sources.loaded.programs[program]).map(kept)
    }

    fn place(&self, program: usize) -> PathBuf {
        self.sources.metadata.program_to_start(&self.programs()[program])
    }

    fn find_allocators(&self) -> Vec<Option<AllocatorCode>> {
        let db = &self.sources.loaded.db;
        let live = |krate: &base_db::Crate| self.sources.loaded.live.contains(krate);
        let in_program = |krate: &base_db::Crate| krate.transitive_deps(db).into_iter().filter(live).find_map(|one| allocator_in(db, one));
        let code_of = |id: StaticId| {
            let instance: Instance<'_> = Instance::whole(What::Allocator(id));
            AllocatorCode { root: kept(instance), name: self.sources.in_world(|world| world.name(&instance)).to_string() }
        };
        self.sources.loaded.programs.iter().map(|krate| in_program(krate).map(code_of)).collect()
    }
}

fn files_in(folder: PathBuf) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path())
}
