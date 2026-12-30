//! The list of the project's tests under its program that runs live
//! (`storvald::live_tests_page`), with a stand-in for the Rinko that runs them.

use super::*;
use serde_json::{Value, json};
use storvald::ui::live_tests_page;

const TESTS: live_tests_page::Names = live_tests_page::NAMES;

const RAN: &str = r#"{"ran":{"passed":1,"failed":1,"still_failing":0,"broken":0,"ignored":1,"left_alone":0,"made_seconds":2.5,"ran_seconds":0.1}}"#;

/// `a_star` at line 7 and `a_slow_star`, ignored, in `src/sky.rs`, and
/// `it_lands` in `tests/land.rs`.
fn list(place: &Place) -> String {
    let test = |program: &str, name: &str, file: &str, line: u32, ignored: Option<&str>| json!({ "program": program, "name": name, "place": [as_rinko_names(place, file), line], "ignored": ignored });
    json!({ "tests": [test("moon src/lib.rs", "sky::tests::a_star", "src/sky.rs", 7, None), test("moon src/lib.rs", "sky::tests::a_slow_star", "src/sky.rs", 12, Some("slow")), test("moon tests/land.rs", "it_lands", "tests/land.rs", 2, None)] }).to_string()
}

fn passes(test: usize) -> String {
    json!({ "tested": { "test": test, "outcome": "passed", "seconds": 0.25 } }).to_string()
}

fn fails(test: usize) -> String {
    let panic: Value = json!({ "message": "3 stars", "file": "src/sky.rs", "line": 1, "calls": [] });
    json!({ "tested": { "test": test, "seconds": 0.004, "outcome": { "failed": { "why": null, "panic": panic, "printed": "\nthread 'sky::tests::a_star' panicked at src/sky.rs:1:9:\n3 stars\n" } } } }).to_string()
}

/// The pane of the program that runs live.
fn live_pane(program: &Program<AppState>) -> Option<NodeId> {
    content(program).row_for_key(PROJECT.panes, &ItemKey::from(LIVE_PATH))
}

fn list_ui(program: &Program<AppState>) -> Option<&PageUi> {
    let pane: NodeId = live_pane(program)?;
    program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(pane).content, LIVE.tests_page.node()])
}

/// As `super::wait`, with more time: this Rinko runs below the PC's usual
/// priority, so a busy PC lets it wait.
#[track_caller]
fn wait(program: &mut Program<AppState>, is_it: impl Fn(&Program<AppState>) -> bool) {
    wait_within(Duration::from_secs(120), program, is_it);
}

/// How the tests stand, in the list's own words.
fn standing(program: &Program<AppState>) -> String {
    list_ui(program).map_or_else(String::new, |ui| [ui.text_of(TESTS.now), ui.text_of(TESTS.now_wrong)].into_iter().flatten().collect())
}

/// The rows, each by what the page calls it.
fn rows(program: &Program<AppState>) -> Vec<ItemKey> {
    let ui: &PageUi = list_ui(program).expect("the list shows");
    ui.rows(TESTS.rows).iter().filter_map(|row| ui.runtime.item_key(&ui.page, *row)).cloned().collect()
}

#[track_caller]
fn assert_rows(program: &Program<AppState>, keys: &[&str]) {
    assert_eq!(rows(program), keys.iter().map(|key| ItemKey::from(*key)).collect::<Vec<ItemKey>>());
}

fn list_rect(program: &Program<AppState>, node: impl NodeName) -> RectEpx {
    list_ui(program).expect("the list shows").layout().expect("laid out").rect(node)
}

fn press_in_list(program: &mut Program<AppState>, node: impl NodeName) {
    let at: PointEpx = list_rect(program, node).center();
    tap_at(program, at);
}

/// `key`: what the page calls the row.
fn row_rect_of(program: &Program<AppState>, key: &str) -> RectEpx {
    let row: NodeId = list_ui(program).and_then(|ui| ui.row_for_key(TESTS.tests, &ItemKey::from(key))).expect("the row is there");
    list_rect(program, row)
}

fn press_row(program: &mut Program<AppState>, key: &str) {
    let row: RectEpx = row_rect_of(program, key);
    tap_at(program, PointEpx { x: row.x + Epx(40.0), y: row.center().y });
}

/// Presses the button "Run" of a row.
fn press_run_of(program: &mut Program<AppState>, key: &str) {
    let row: RectEpx = row_rect_of(program, key);
    let ui: &PageUi = list_ui(program).expect("the list shows");
    let buttons = (0..ui.page.nodes.len()).map(NodeId::from_index).filter(|node| ui.text_of(*node) == Some("Run")).map(|node| list_rect(program, node));
    let button: RectEpx = buttons.into_iter().find(|button| button.w > Epx::ZERO && row.contains(button.center())).expect("the row has the button");
    tap_at(program, button.center());
}

/// Runs the project of `place` live with its tests, up to the end of their
/// first round: one fails, one passes, one is ignored.
fn run_with_tests(place: &Place) -> (FakeRinko, FakeRinko, Program<AppState>) {
    let (rinko, tests): (FakeRinko, FakeRinko) = (FakeRinko::on(place), FakeRinko::of_tests(place));
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait_for_now(&mut program, "App is running");
    assert!(list_ui(&program).is_none() && tests.heard().is_empty(), "nobody asked for them");
    press(&mut program, LIVE.tests);
    wait(&mut program, |_| tests.heard() == ["test --talk <folder> --all-live"]);
    assert_eq!(standing(&program), "Starting tests…");
    tests.say(r#"{"step":"reading your app's source"}"#);
    wait(&mut program, |program| standing(program) == "Reading your app's source…");
    for line in [&list(place), r#"{"runs":{"tests":[0,2]}}"#, &fails(0)] {
        tests.say(line);
    }
    wait(&mut program, |program| standing(program) == "1 of 2 tests done");
    tests.say(&passes(2));
    tests.say(RAN);
    wait(&mut program, |program| standing(program) == "1 failed, 1 passed");
    (rinko, tests, program)
}

/// Red when the list hides a test that fails or what it printed, a press leads
/// elsewhere, or a button has another test run.
#[test]
fn what_needs_the_person_is_listed_and_runs_again() {
    let place: Place = Place::new("live_tests", &["notes.md"]);
    let (_rinko, tests, mut program) = run_with_tests(&place);
    assert_rows(&program, &["failed/0", "words/0", "test/2"]);

    press_in_list(&mut program, TESTS.run_all);
    wait(&mut program, |_| tests.heard().last().is_some_and(|line| line == "\"run_all\""));
    press_in_list(&mut program, TESTS.all);
    frame(&mut program);
    assert_rows(&program, &["failed/0", "words/0", "program/1", "test/1", "program/2", "test/2"]);
    // One that is ignored, too.
    press_run_of(&mut program, "test/1");
    wait(&mut program, |_| tests.heard().last().is_some_and(|line| line == r#"{"run":{"tests":[1]}}"#));

    // A save that fixes it: the one test that ran, and no other.
    press_in_list(&mut program, TESTS.all);
    for line in [r#"{"runs":{"tests":[0]}}"#, &passes(0), RAN] {
        tests.say(line);
    }
    wait(&mut program, |program| standing(program) == "2 passed");
    assert_rows(&program, &["test/0"]);
    press_row(&mut program, "test/0");
    wait(&mut program, |program| page(program).open_files().iter().any(|open| open == "src/sky.rs"));
    assert!(live_pane(&program).is_some_and(|pane| content(&program).is_pane_shown(pane)), "beside it");
}

/// Red when a mistake in the tests' own source shows nowhere, or one that
/// stands over the program already shows twice.
#[test]
fn a_mistake_in_a_test_shows_in_its_list_alone() {
    let place: Place = Place::new("live_tests_mistakes", &["notes.md"]);
    let (rinko, tests, mut program) = run_with_tests(&place);
    let of_both: Value = json!({ "file": as_rinko_names(&place, "src/main.rs"), "line": 2, "column": 1, "text": "expected `u32`", "function": null, "kind": "waits" });
    let of_tests: Value = json!({ "file": as_rinko_names(&place, "src/sky.rs"), "line": 1, "column": 1, "text": "no `star`", "function": null, "kind": "waits" });
    rinko.say(&json!({ "mistakes": { "is_held": true, "all": [of_both] } }).to_string());
    tests.say(&json!({ "mistakes": { "is_held": true, "all": [of_both, of_tests] } }).to_string());
    wait(&mut program, |program| standing(program) == "Tests will run once you fix this");
    wait(&mut program, |program| live(program).source_of(LIVE.mistakes) == Some("[src/main.rs:2](place:0) expected `u32`"));
    assert_eq!(list_ui(&program).and_then(|ui| ui.source_of(TESTS.mistakes)), Some("[src/sky.rs:1](place:0) no `star`"));
}

/// Red when the tests run on after their tool, their pane or the program's end
/// took them away, or the next run forgets that they were asked for.
#[test]
fn the_tests_end_with_their_tool_and_come_back_with_the_next_run() {
    let place: Place = Place::new("live_tests_end", &["notes.md"]);
    let (_rinko, tests, mut program) = run_with_tests(&place);
    let starts = || tests.heard().iter().filter(|line| line.starts_with("test ")).count();
    let has_tests = |program: &Program<AppState>| program.app().live_run(&place.folder).is_some_and(|run| run.borrow().tests.is_some());
    assert!(has_tests(&program) && shows(&program, LIVE.tests_page));
    press(&mut program, LIVE.tests);
    frame(&mut program);
    assert!(!has_tests(&program) && list_ui(&program).is_none() && !shows(&program, LIVE.tests_page));
    press(&mut program, LIVE.tests);
    wait(&mut program, |_| starts() == 2);

    close_live_pane(&mut program);
    assert!(program.app().live_run(&place.folder).is_none());
    run_live(&mut program);
    wait(&mut program, |_| starts() == 3);
    assert!(has_tests(&program));
}

/// The list under a program with and without its output, for a look by eye:
/// `target/pictures/live_tests*.png`.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn pictures_of_the_tests() {
    let place: Place = Place::new("live_tests_pictures", &["notes.md"]);
    let (rinko, tests, program) = run_with_tests(&place);
    let mut drawn = Drawn { gpu: Gpu::new().expect("this test needs a GPU adapter"), program };
    drawn.save("tests", |program| shows(program, LIVE.under));
    drawn.press(LIVE.output);
    rinko.say(r#"{"printed":{"line":"Hello from the moon","is_error":false}}"#);
    let at: PointEpx = list_rect(&drawn.program, TESTS.all).center();
    tap_at(&mut drawn.program, at);
    drawn.save("tests_all", |program| live(program).source_of(LIVE.printed) == Some("Hello from the moon"));
    tests.say(r#"{"step":"building the crates your app uses"}"#);
    drawn.save("tests_building", |program| standing(program).starts_with("Building"));
}
