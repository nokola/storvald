//! The list of a project's tests under its program that runs live. Picture:
//! `ui/live_tests_page.gogo`; the tests and what is known of them are
//! `live_tests`'.
//!
//! It shows what needs the person: the tests that fail, each with what it
//! printed, and what the last save ran. "All" shows every test.

use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use turbodot::prelude::*;

use crate::AppState;
use crate::live_page::{LivePage, PLACE, mistakes_in_markdown, place_in_project};
use crate::live_run::{LiveRun, Mistake, Said};
use crate::live_tests::{Ended, Known, LiveTests, Test};
use crate::ui::live_tests_page::{Handler, NAMES, PAGE};

/// A round of more tests than this shows none of those that passed: nobody
/// reads them, and "All" has them.
const PASSED_SHOWN: usize = 20;

/// A row of the list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    /// Over the tests of a program: that of this test.
    Program(usize),
    /// A test that fails, then what it printed. By their places in
    /// `Known::tests`, as all here.
    Failed(usize),
    Words(usize),
    /// Any other.
    Test(usize),
}

impl Row {
    /// What the page calls it by, its kind first (`ListItem type=…`).
    fn key(self) -> String {
        let (Row::Program(at) | Row::Failed(at) | Row::Words(at) | Row::Test(at)) = self;
        format!("{}/{at}", self.kind())
    }

    fn kind(self) -> &'static str {
        match self {
            Row::Program(_) => "program",
            Row::Failed(_) => "failed",
            Row::Words(_) => "words",
            Row::Test(_) => "test",
        }
    }
}

/// The page of the tests of `run`.
pub struct LiveTestsPage {
    run: Rc<RefCell<LiveRun>>,
    shows_all: bool,
    /// What is shown: `Known::version`, that of the program's run, whose
    /// mistakes stand over the program, and `shows_all`.
    shown: Option<(u64, u64, bool)>,
    rows: Vec<Row>,
    /// Where each link of the mistakes leads (`LivePage::go_to`).
    places: Vec<(String, u32)>,
}

impl LiveTestsPage {
    pub fn new(run: Rc<RefCell<LiveRun>>) -> LiveTestsPage {
        LiveTestsPage { run, shows_all: false, shown: None, rows: Vec::new(), places: Vec::new() }
    }

    /// Shows what is new of the tests.
    fn follow(&mut self, host: &mut Host<AppState>) {
        let run = self.run.borrow();
        let Some(tests) = &run.tests else { return };
        let known = tests.known();
        let look: (u64, u64, bool) = (known.version, run.said().version, self.shows_all);
        if self.shown == Some(look) {
            return;
        }
        self.shown = Some(look);

        let is_wrong: bool = known.is_over || known.is_held || (!known.is_running && known.step.is_none() && (known.failed_count() > 0 || known.broken_count > 0));
        let now: String = known.in_words();
        for (label, shows) in [(NAMES.now, !is_wrong), (NAMES.now_wrong, is_wrong)] {
            host.ui.set_text(label, if shows { &now } else { "" });
            host.ui.set_visible(label, shows);
        }
        host.ui.set_visible(NAMES.all, !known.tests.is_empty());
        host.ui.set_visible(NAMES.run_all, !known.tests.is_empty() && !known.is_running && !known.is_over);

        let own = Said { mistakes: not_over_the_program(&known.mistakes, &run.said().mistakes), trouble: known.trouble.clone(), ..Said::default() };
        self.places.clear();
        let mistakes: String = mistakes_in_markdown(&own, &run.on_disk, |file| file.is_file(), &mut self.places);
        if host.ui.source_of(NAMES.mistakes) != Some(&mistakes) {
            host.ui.set_markdown(NAMES.mistakes, &mistakes);
        }
        host.ui.set_visible(NAMES.mistakes, !mistakes.is_empty());

        self.rows = rows_of(&known, self.shows_all);
        let items: Vec<Item> = self.rows.iter().map(|row| item_of(*row, &known, &run)).collect();
        host.ui.set_items(NAMES.rows, &items).expect("each row has a key of its own");
    }

    fn row_named(&self, key: &ItemKey) -> Option<Row> {
        self.rows.iter().copied().find(|row| ItemKey::from(row.key()) == *key)
    }

    /// What a press on this row opens.
    fn place_of(&self, row: Row) -> Option<(PathBuf, u32)> {
        let run = self.run.borrow();
        let known = run.tests.as_ref()?.known();
        let of_test = |test: &Test| Some((test.told.file.clone()?, test.told.line.unwrap_or_default()));
        match row {
            Row::Program(_) => None,
            Row::Failed(at) | Row::Test(at) => of_test(known.tests.get(at)?),
            Row::Words(at) => {
                let test: &Test = known.tests.get(at)?;
                match &test.ended {
                    Some(Ended::Failed { place: Some(place), .. }) => Some(place.clone()),
                    _ => of_test(test),
                }
            }
        }
    }

    fn ask(&self, what: impl FnOnce(&LiveTests)) {
        if let Some(tests) = &self.run.borrow().tests {
            what(tests);
        }
    }
}

/// The mistakes that don't stand over the program already: those in the tests'
/// own source, which the program has nothing of.
fn not_over_the_program(of_tests: &[Mistake], of_program: &[Mistake]) -> Vec<Mistake> {
    let is_same = |one: &Mistake, other: &Mistake| (&one.file, one.line, &one.text) == (&other.file, other.line, &other.text);
    of_tests.iter().filter(|one| !of_program.iter().any(|other| is_same(one, other))).cloned().collect()
}

/// The rows to show: first each test that fails with its words, then those that
/// passed in the last round, or all others under the name of their program.
fn rows_of(known: &Known, shows_all: bool) -> Vec<Row> {
    let failed = known.tests.iter().enumerate().filter(|(_, test)| test.has_failed());
    let mut rows: Vec<Row> = failed.flat_map(|(at, _)| [Row::Failed(at), Row::Words(at)]).collect();
    if shows_all {
        let mut over: Option<&str> = None;
        for (at, test) in known.tests.iter().enumerate().filter(|(_, test)| !test.has_failed()) {
            if over.replace(&test.told.program) != Some(&test.told.program) {
                rows.push(Row::Program(at));
            }
            rows.push(Row::Test(at));
        }
    } else if known.round.len() <= PASSED_SHOWN {
        let has_passed = |at: &usize| matches!(known.tests.get(*at).and_then(|test| test.ended.as_ref()), Some(Ended::Passed { .. }));
        rows.extend(known.round.iter().copied().filter(has_passed).map(Row::Test));
    }
    rows
}

fn item_of(row: Row, known: &Known, run: &LiveRun) -> Item {
    let (Row::Program(at) | Row::Failed(at) | Row::Words(at) | Row::Test(at)) = row;
    let test: &Test = &known.tests[at];
    let title: String = match (row, &test.ended) {
        (Row::Program(_), _) => test.told.program.clone(),
        (Row::Words(_), Some(Ended::Failed { words, .. })) => words.clone(),
        _ => test.name().to_string(),
    };
    // One that passed in the last round has just run.
    let can_run: bool = !known.is_running && !known.is_over && !known.is_held && matches!(row, Row::Failed(_) | Row::Test(_)) && !(known.round.contains(&at) && matches!(test.ended, Some(Ended::Passed { .. })));
    let run_shows: &str = if can_run { "visible" } else { "gone" };
    let fields = [("key", row.key()), ("type", row.kind().to_string()), ("run_name", format!("Run {title}")), ("title", title), ("about", about(test, run)), ("run_shows", run_shows.to_string())];
    Item::Record(fields.map(|(field, text)| (field.to_string(), ItemValue::Str(text))).to_vec())
}

/// What stands behind a test's name: its file, how long it took, why it does
/// not run by itself.
fn about(test: &Test, run: &LiveRun) -> String {
    let mut parts: Vec<String> = test.told.file.iter().map(|file| place_in_project(&run.on_disk, file).1).collect();
    if let Some(Ended::Passed { seconds }) = &test.ended {
        parts.push(if *seconds < 1.0 { format!("{:.0} ms", seconds * 1000.0) } else { format!("{seconds:.1} s") });
    }
    if let Some(why) = &test.told.ignored {
        parts.push(if why.is_empty() { "ignored".to_string() } else { format!("ignored: {why}") });
    }
    parts.join(" · ")
}

impl Page<AppState> for LiveTestsPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        self.follow(host);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        self.follow(host);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::AllToggled(is_on) => self.shows_all = is_on,
            Handler::RunAllPressed => self.ask(|tests| tests.run_all()),
            Handler::RunPressed(row) => {
                if let Some(Row::Failed(at) | Row::Test(at)) = self.row_named(&row) {
                    self.ask(|tests| tests.run(at));
                }
            }
            Handler::RowPressed(row) => {
                if let Some((file, line)) = self.row_named(&row).and_then(|row| self.place_of(row)) {
                    let (path, _) = place_in_project(&self.run.borrow().on_disk, &file);
                    host.with_parent_page(|live: &mut LivePage, host| live.go_to(host, path, line));
                }
            }
            Handler::MistakePressed(link) => {
                let place: Option<usize> = host.ui.link_url(NAMES.mistakes, link).and_then(|address| address.strip_prefix(PLACE)?.parse().ok());
                if let Some((path, line)) = place.and_then(|place| self.places.get(place)).cloned() {
                    host.with_parent_page(|live: &mut LivePage, host| live.go_to(host, path, line));
                }
            }
        }
        self.follow(host);
    }
}
