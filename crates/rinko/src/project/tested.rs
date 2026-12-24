//! A project's tests: the code of each, and which an edit reaches.
//!
//! The library with its own tests, each program and each file in `tests/` is
//! a program of its own to cargo, built and linked by itself. Here all of them
//! are made as one: they use the same library, whose code is made once. A
//! player gets what the tests need that it runs.

use std::io;
use std::mem;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use hir_def::StaticId;
use rinko_player::message::{Change, NamedTest, TESTS};
use rustc_hash::FxHashSet;

use super::made::{KeptInstance, Made, in_round, kept};
use super::metadata::{Options, Purpose};
use super::find_tests::Test;
use super::mistakes::Mistake;
use super::redo::Redo;
use super::round::{Failed, Round};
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
    /// Beside `programs`: those with an allocator of their own.
    allocators: Vec<Option<AllocatorCode>>,
    /// Programs that a test starts, by their place in `programs`.
    started: Vec<usize>,
    /// Programs with a test that starts them again (`message::TESTS`): the code
    /// of all their tests is made.
    start_themselves: FxHashSet<usize>,
    /// What an update held back still has to do.
    owed: Redo,
}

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
        Ok(TestedProject { sources, test_files, made: Arc::default(), tests: Vec::new(), part_of_name, asked: FxHashSet::default(), roots: Vec::new(), allocators: Vec::new(), started: Vec::new(), start_themselves: FxHashSet::default(), owed: Redo::everything() })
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
        if redo.is_everything {
            let (tests, roots) = self.sources.find_tests();
            update.has_new_tests = tests != self.tests;
            if update.has_new_tests {
                self.asked.clear();
            }
            (self.tests, self.roots) = (tests, roots);
            self.allocators = self.find_allocators();
        }
        let mut failed: Vec<Failed> = Vec::new();
        let mut changed: FxHashSet<KeptInstance> = self.take_round(&redo, &broken, &mut update, &mut failed);
        let newly_started: Vec<usize> = self.programs_to_start().into_iter().filter(|program| !self.started.contains(program)).collect();
        let start_themselves: FxHashSet<usize> = self.programs_of(&self.own_starters());
        if !newly_started.is_empty() || !start_themselves.is_subset(&self.start_themselves) {
            self.started.extend(newly_started);
            self.start_themselves.extend(start_themselves);
            changed.extend(self.take_round(&Redo::default(), &broken, &mut update, &mut failed));
        }
        if redo.is_everything {
            self.made_mut().forget_unread_data();
        }
        update.mistakes = self.sources.mistakes_of(Vec::new(), &broken, &failed.iter().collect::<Vec<_>>());
        self.find_due(changed, &mut update);
        update.took = started.elapsed();
        update
    }

    /// See `Sources::keep_asked`.
    pub fn keep_asked(&mut self) -> Result<(), String> {
        self.sources.keep_asked()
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
        let roots: Vec<Instance<'_>> = tests.chain(mains).chain(allocators).map(in_round).collect();
        let round: Round = self.sources.round(&self.made, &roots, redo, broken, false);
        update.made_count += round.made_count;
        let changed: FxHashSet<KeptInstance> = self.made.changed(&round);
        failed.extend(self.made_mut().keep(round));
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
        let starters: FxHashSet<KeptInstance> = changed_programs.flat_map(|program| self.starters_of(*program)).collect();
        reached.extend(self.made.users(starters));
        // Nobody knows which of its program's tests such a one starts.
        let own_starters: FxHashSet<KeptInstance> = self.own_starters();
        reached.extend(self.programs_of(&reached).into_iter().flat_map(|program| self.roots_of(program)).filter(|root| own_starters.contains(root)));
        (0..self.roots.len()).filter(|at| reached.contains(&self.roots[*at]) && self.is_wanted(*at)).collect()
    }

    /// What runs the program's tests.
    fn roots_of(&self, program: usize) -> impl Iterator<Item = KeptInstance> {
        self.tests.iter().zip(&self.roots).filter(move |(test, _)| test.program == program).map(|(_, root)| *root)
    }

    // ---- what runs

    /// `tests`: by their place in `tests()`, all of `program`.
    pub fn code_of(&self, program: usize, tests: &[usize]) -> TestCode {
        self.code(program, tests.iter().map(|at| self.roots[*at]).collect())
    }

    fn code(&self, program: usize, roots: Vec<KeptInstance>) -> TestCode {
        TestCode { made: self.made.clone(), roots, allocator: self.allocators[program].clone() }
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
        for &program in &self.started {
            let starters: FxHashSet<KeptInstance> = self.made.users(self.starters_of(program));
            if roots.iter().any(|root| starters.contains(root)) {
                self.write_program(program)?;
            }
        }
        let own_starters: FxHashSet<KeptInstance> = self.own_starters();
        for program in self.programs_of(&roots.into_iter().filter(|root| own_starters.contains(root)).collect()) {
            self.write_tests_of(program)?;
        }
        Ok(())
    }

    fn write_program(&self, program: usize) -> io::Result<()> {
        let Some(main) = self.main_of(program) else { return Ok(()) };
        let name: String = self.sources.in_world(|world| world.name(&in_round(main)));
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

    /// The code that names the program's place.
    fn starters_of(&self, program: usize) -> FxHashSet<KeptInstance> {
        self.made.that_name(&[&self.place_of_program(program)])
    }

    /// The code that may start its own program again for some of its tests: it
    /// asks for the program's file, and names an argument that a program with
    /// tests takes.
    fn own_starters(&self) -> FxHashSet<KeptInstance> {
        const ASKS: &str = "std::env::current_exe";
        const ARGUMENTS: [&str; 5] = ["--exact", "--ignored", "--include-ignored", "--nocapture", "--test-threads"];
        let named: FxHashSet<KeptInstance> = self.made.users(self.made.that_name(&ARGUMENTS));
        let mut both: FxHashSet<KeptInstance> = self.made.users(self.made.that_call(ASKS, self.sources.symbol(ASKS)));
        both.retain(|one| named.contains(one));
        both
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

    /// As a constant of the source has it (`env!("CARGO_BIN_EXE_…")`).
    fn place_of_program(&self, program: usize) -> String {
        self.place(program).display().to_string()
    }

    /// The programs whose place some test's code names.
    fn programs_to_start(&self) -> Vec<usize> {
        let not_tests = self.programs().iter().enumerate().filter(|(_, program)| !program.is_test).map(|(at, _)| at);
        not_tests.filter(|at| !self.starters_of(*at).is_empty()).collect()
    }

    fn find_allocators(&self) -> Vec<Option<AllocatorCode>> {
        let db = &self.sources.loaded.db;
        let live = |krate: &base_db::Crate| self.sources.loaded.live.contains(krate);
        let in_program = |krate: &base_db::Crate| krate.transitive_deps(db).into_iter().filter(live).find_map(|one| allocator_in(db, one));
        let code_of = |id: StaticId| {
            let instance: Instance<'_> = Instance::whole(What::Allocator(id));
            AllocatorCode { root: kept(instance), name: self.sources.in_world(|world| world.name(&instance)) }
        };
        self.sources.loaded.programs.iter().map(|krate| in_program(krate).map(code_of)).collect()
    }
}

fn files_in(folder: PathBuf) -> impl Iterator<Item = PathBuf> {
    std::fs::read_dir(folder).into_iter().flatten().flatten().map(|entry| entry.path())
}
