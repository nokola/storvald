//! "Run live": a project's program in a pane of its page (`storvald::live_page`),
//! run by a stand-in for Rinko that says what a test has it say (`FakeRinko`).

mod place;
#[path = "live/day.rs"]
mod day;
#[path = "live/templates.rs"]
mod templates;
#[path = "live/tests_list.rs"]
mod tests_list;

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use place::*;
use storvald::live_program::no_rinko;
use storvald::needed::Needed;
use storvald::{AppState, Start, WINDOW_SIZE_EPX};
use storvald::live_run::Stage;
use storvald::pane_kind::{LIVE_PATH, guest_path};
use storvald::project_page::ProjectPage;
use storvald::ui::project_page::Pane;
use storvald::settings::{LiveLook, PreviewOrientation, PreviewSize};
use storvald::side_rows::RowKey;
use storvald::ui::{file_page, live_page};
use turbodot::inside::GuestPlace;
use turbodot::{Gpu, Picture, PlatformAsk, Program};
use turbodot::gogo::runtime::DISABLED;
use turbodot::gogo::{Buttons, Key, LinkId, Mods, MouseCursor, NodeId, NodeName, SourceByte};
use turbodot::prelude::{Epx, ItemKey, PageUi, PointEpx, RectEpx};

const LIVE: live_page::Names = live_page::NAMES;

/// For a change of a type whose values the program couldn't keep.
const STARTS_AGAIN: &str = r#"{"starts_again":{"changed":["moon::Star"],"why":"`since` of `moon::Star`, which the program holds in `moon::Sky`: `std::time::Instant` has no `Default`"}}"#;

/// Rinko's stand-in, and the files it talks with the test through.
struct FakeRinko {
    says: PathBuf,
    hears: PathBuf,
}

impl FakeRinko {
    /// Puts it on the PC of `place`, and makes that project a Rust program.
    fn on(place: &Place) -> FakeRinko {
        *place.programs.rinko.lock().unwrap() = Some(FakeRinko::program().to_path_buf());
        FakeRinko::for_project(place)
    }

    /// Makes the project of `place` a Rust program. Storvald has no Rinko.
    fn for_project(place: &Place) -> FakeRinko {
        make_rust_program(&place.folder);
        FakeRinko { says: place.folder.with_file_name("rinko-says.txt"), hears: place.folder.with_file_name("rinko-hears.txt") }
    }

    /// The one that runs the project's tests.
    fn of_tests(place: &Place) -> FakeRinko {
        FakeRinko { says: place.folder.with_file_name("tests-says.txt"), hears: place.folder.with_file_name("tests-hears.txt") }
    }

    /// The one that builds the project's crates ahead.
    fn of_quiet_build(place: &Place) -> FakeRinko {
        FakeRinko { says: place.folder.with_file_name("build-says.txt"), hears: place.folder.with_file_name("build-hears.txt") }
    }

    /// Its file, built when it is older than its source.
    fn program() -> &'static Path {
        static BUILT: OnceLock<PathBuf> = OnceLock::new();
        BUILT.get_or_init(|| built("fake_rinko"))
    }

    fn say(&self, line: &str) {
        let mut file = std::fs::File::options().create(true).append(true).open(&self.says).expect("the file can be written");
        writeln!(file, "{line}").expect("the disk has room");
    }

    /// What it was started with and told so far, a line each.
    fn heard(&self) -> Vec<String> {
        std::fs::read_to_string(&self.hears).unwrap_or_default().lines().map(str::to_string).collect()
    }
}

/// The stand-in `<name>.rs` of `tests/place` as a program, built when its source
/// is newer.
fn built(name: &str) -> PathBuf {
    let source: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/place").join(name).with_extension("rs");
    let folder: &Path = Path::new(env!("CARGO_TARGET_TMPDIR"));
    let file: PathBuf = folder.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
    let written = |file: &Path| std::fs::metadata(file).and_then(|about| about.modified()).ok();
    if written(&file) < written(&source) {
        // `rinko test` runs these tests in several programs at once: each builds
        // its own, and the first one's stays.
        let own: PathBuf = folder.join(format!("{name}_{}{}", std::process::id(), std::env::consts::EXE_SUFFIX));
        let ended = Command::new("rustc").args(["--edition", "2024", "-C", "strip=symbols", "-o"]).arg(&own).arg(source).status().expect("rustc starts");
        assert!(ended.success(), "the stand-in builds");
        if std::fs::rename(&own, &file).is_err() {
            std::fs::remove_file(&own).expect("nobody runs it");
        }
    }
    file
}

fn make_rust_program(folder: &Path) {
    std::fs::create_dir_all(folder.join("src")).expect("the folder can be made");
    std::fs::write(folder.join("Cargo.toml"), "[package]\nname = \"moon\"\n").expect("the file can be written");
    std::fs::write(folder.join("src/sky.rs"), "pub const STARS: u32 = 3;\n").expect("the file can be written");
    std::fs::write(folder.join("src/main.rs"), "fn main() {\n    let score: u32 = \"none\";\n}\n").expect("the file can be written");
}

/// The page of the program that runs live. `None`: it has no pane, or one that
/// does not show.
fn live_ui(program: &Program<AppState>) -> Option<&PageUi> {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(LIVE_PATH))?;
    program.child_page_ui_in(&[SHELL.content, PROJECT.open_files.at(pane).content])
}

fn live(program: &Program<AppState>) -> &PageUi {
    live_ui(program).expect("its pane shows")
}

fn live_rect(program: &Program<AppState>, node: impl NodeName) -> RectEpx {
    live(program).layout().expect("laid out").rect(node)
}

fn shows(program: &Program<AppState>, node: impl NodeName) -> bool {
    let rect: RectEpx = live_rect(program, node);
    rect.w > Epx::ZERO && rect.h > Epx::ZERO
}

/// What the pane says now, wherever it does: in the box in the middle, in the
/// line over what a program with no window prints, in the line under the tools,
/// or beside the tools.
fn now(program: &Program<AppState>) -> String {
    let places: [NodeId; 5] = [LIVE.step, LIVE.message_title, LIVE.output_message, LIVE.waits, LIVE.now];
    let said = places.into_iter().find(|place| shows(program, *place));
    said.and_then(|place| live(program).text_of(place)).unwrap_or_default().to_string()
}

fn is_off(program: &Program<AppState>, node: NodeId) -> bool {
    live(program).runtime.has(node, DISABLED)
}

/// Presses `node`. A tool that does not fit in the row is behind its "…".
fn press(program: &mut Program<AppState>, node: impl NodeName) {
    let node: NodeId = node.node();
    if let Some(more) = live(program).page.find("tools#more").filter(|more| !shows(program, node) && shows(program, *more)) {
        let at: PointEpx = live_rect(program, more).center();
        tap_at(program, at);
    }
    let at: PointEpx = live_rect(program, node).center();
    tap_at(program, at);
}

/// Presses "Run live" in the tree, which opens the pane or picks it.
fn open_live(program: &mut Program<AppState>) {
    tap(program, &RowKey::LiveRun);
}

/// Opens the pane, and presses "Run".
fn run_live(program: &mut Program<AppState>) {
    open_live(program);
    wait(program, |program| live_ui(program).is_some_and(|_| shows(program, LIVE.how_to_run)));
    press(program, LIVE.run_or_stop);
}

/// Presses "Stop". Not before the button takes it for more than the second press
/// of a double click.
fn press_stop(program: &mut Program<AppState>) {
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(tool(program), "Stop");
    press(program, LIVE.run_or_stop);
}

/// What the first of the tools does now: "Run" or "Stop".
fn tool(program: &Program<AppState>) -> &str {
    live(program).text_of(LIVE.run_or_stop_text).unwrap_or_default()
}

/// What "Run live" says at its right in the tree, as it is drawn. `None`: there
/// is no such line.
fn line(program: &Program<AppState>) -> Option<String> {
    let ui: &PageUi = tree_ui(program);
    let row: NodeId = ui.rows(TREE.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(&RowKey::LiveRun)))?;
    // A row that was another one before keeps that one's look, hidden.
    let words = ui.page.descendants(row).filter(|node| tree_rect(program, *node).w > Epx::ZERO).filter_map(|node| ui.text_of(node));
    Some(words.filter(|text| *text != "Run live").collect())
}

fn is_line_picked(program: &Program<AppState>) -> bool {
    tree_ui(program).selected_keys(TREE.lists) == [ItemKey::from(&RowKey::LiveRun)]
}

/// Frames until `is_it`. The one that runs the tests has a low priority: on a PC
/// that has much to do, its start alone takes half a minute.
#[track_caller]
fn wait(program: &mut Program<AppState>, is_it: impl Fn(&Program<AppState>) -> bool) {
    wait_within(Duration::from_secs(90), program, is_it);
}

#[track_caller]
fn wait_within(limit: Duration, program: &mut Program<AppState>, is_it: impl Fn(&Program<AppState>) -> bool) {
    let started: Instant = Instant::now();
    while !is_it(program) {
        assert!(started.elapsed() < limit, "it never came: {:?}", live_ui(program).map(|ui| (now(program), ui.source_of(LIVE.mistakes), live_rect(program, LIVE.mistakes))));
        std::thread::sleep(Duration::from_millis(2));
        frame(program);
    }
    frame(program);
}

#[track_caller]
fn wait_for_now(program: &mut Program<AppState>, words: &str) {
    wait(program, |program| now(program) == words);
}

/// Red when the line shows for a project nothing can run live, a
/// `Cargo.toml` that comes later brings none, or a person without Rinko never
/// hears that a project can.
#[test]
fn run_live_shows_for_every_rust_program() {
    let place: Place = Place::new("live_button", &["notes.md"]);
    let mut program: Program<AppState> = place.start();
    assert_eq!(line(&program), None);
    make_rust_program(&place.folder);
    program.files_changed(&[place.folder.join("src/main.rs")]);
    frame(&mut program);
    assert_eq!(line(&program).as_deref(), Some(""));
    let mut again: Program<AppState> = place.start();
    wait(&mut again, |program| line(program).as_deref() == Some(""));
}

/// The stand-in for Rinko that runs a package in `folder`: its files lie beside
/// that.
fn rinko_of(place: &Place, folder: &str) -> FakeRinko {
    *place.programs.rinko.lock().unwrap() = Some(FakeRinko::program().to_path_buf());
    let folder: PathBuf = place.folder.join(folder);
    FakeRinko { says: folder.with_file_name("rinko-says.txt"), hears: folder.with_file_name("rinko-hears.txt") }
}

/// What the pane asks the person to pick one of. Empty: it asks nothing.
fn programs_to_pick(program: &Program<AppState>) -> Vec<String> {
    let ui: &PageUi = live(program);
    let buttons: Vec<NodeId> = if shows(program, LIVE.pick_program) { ui.rows(LIVE.programs_to_pick) } else { Vec::new() };
    buttons.into_iter().map(|button| ui.text_of(button).unwrap_or_default().to_string()).collect()
}

/// Red when a person who opens the folder over their Rust project has nothing to
/// run, or its mistakes open no file.
#[test]
fn a_project_one_folder_down_runs_live() {
    let place: Place = Place::new("live_below", &["notes.md"]);
    let rinko: FakeRinko = rinko_of(&place, "app");
    make_rust_program(&place.folder.join("app"));
    let mut program: Program<AppState> = place.start();
    wait(&mut program, |program| line(program).as_deref() == Some(""));
    run_live(&mut program);
    wait(&mut program, |_| rinko.heard() == ["run --talk <folder> --bin moon"]);
    assert!(programs_to_pick(&program).is_empty() && !shows(&program, LIVE.program));
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    rinko.say(&mistake(&as_rinko_names(&place, "app/src/main.rs"), 2, "expected `u32`", true));
    wait(&mut program, |program| shows(program, LIVE.mistakes));
    assert_eq!(live(&program).source_of(LIVE.mistakes), Some("[app/src/main.rs:2](place:0) expected `u32`"));
}

/// A workspace with the programs `game` and `editor`, which says of none that it is
/// the app.
fn place_with_two_programs(name: &str) -> Place {
    let place: Place = Place::new(name, &["notes.md"]);
    for (folder, name) in [("game", "game"), ("tools/editor", "editor")] {
        make_rust_program(&place.folder.join(folder));
        std::fs::write(place.folder.join(folder).join("Cargo.toml"), format!("[package]\nname = \"{name}\"\n")).expect("the file can be written");
    }
    std::fs::write(place.folder.join("Cargo.toml"), "[workspace]\nmembers = [\"game\", \"tools/*\"]\n").expect("the file can be written");
    place
}

/// Red when Storvald guesses which program is the app or says nothing of several,
/// when it asks again though the person has picked one, or when what was picked is
/// not what runs.
#[test]
fn the_person_picks_one_of_several_programs() {
    let place: Place = place_with_two_programs("live_several");
    let (editor, game): (FakeRinko, FakeRinko) = (rinko_of(&place, "tools/editor"), rinko_of(&place, "game"));
    let mut program: Program<AppState> = place.start();
    wait(&mut program, |program| line(program).as_deref() == Some(""));
    open_live(&mut program);
    wait(&mut program, |program| live_ui(program).is_some() && !programs_to_pick(program).is_empty());
    assert_eq!((now(&program).as_str(), programs_to_pick(&program)), ("Which program do you want to run?", vec!["game".to_string(), "editor".to_string()]));
    assert!(!shows(&program, LIVE.how_to_run) && !shows(&program, LIVE.program));
    assert!(is_off(&program, LIVE.run_or_stop));
    press(&mut program, LIVE.run_or_stop);
    assert_eq!(tool(&program), "Run");

    // Enter picks the first: the keyboard is there.
    let of_editor: NodeId = live(&program).rows(LIVE.programs_to_pick)[1];
    assert_eq!(live(&program).input.focused(), Some(live(&program).rows(LIVE.programs_to_pick)[0]));
    press(&mut program, of_editor);
    assert!(programs_to_pick(&program).is_empty() && shows(&program, LIVE.how_to_run) && shows(&program, LIVE.program));
    program.key(Key::Enter, Mods::NONE);
    frame(&mut program);
    wait(&mut program, |_| editor.heard() == ["run --talk <folder> --bin editor"]);
    editor.say(r#"{"started":{"seconds":0.5}}"#);
    wait_for_now(&mut program, "App is running");
    assert!(is_off(&program, LIVE.program), "it is stopped first");
    editor.say(r#"{"ended":{"code":3}}"#);
    wait(&mut program, |program| tool(program) == "Run");
    assert!(!is_off(&program, LIVE.program));

    // The other one, from the list in the tools.
    pick_in_tools(&mut program, "game");
    assert_eq!((now(&program).as_str(), shows(&program, LIVE.how_to_run)), ("", true), "nothing is said of the one before");
    press(&mut program, LIVE.run_or_stop);
    wait(&mut program, |_| game.heard() == ["run --talk <folder> --bin game"]);

    program.focus_lost();
    drop(program);
    let mut program: Program<AppState> = place.start();
    wait(&mut program, |program| line(program).is_some());
    open_live(&mut program);
    wait(&mut program, |program| live_ui(program).is_some_and(|_| shows(program, LIVE.program)));
    assert!(programs_to_pick(&program).is_empty(), "it was picked before");
    wait(&mut program, |program| shows(program, LIVE.how_to_run));
    press(&mut program, LIVE.run_or_stop);
    wait(&mut program, |_| game.heard().iter().filter(|line| *line == "run --talk <folder> --bin game").count() == 2);
}

/// Picks `label` in the list of the project's programs in the tools.
fn pick_in_tools(program: &mut Program<AppState>, label: &str) {
    press(program, LIVE.program);
    let radio: NodeId = live(program).rows(LIVE.programs).into_iter().find(|row| live(program).text_of(*row) == Some(label)).expect("it is in the list");
    let at: PointEpx = live_rect(program, radio).center();
    tap_at(program, at);
}

/// Red when the tree says nothing of a program at work, says what is over, or
/// loses the line while its tab is open.
#[test]
fn the_tree_says_what_the_program_does() {
    let place: Place = Place::new("live_line", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    let says = |program: &mut Program<AppState>, news: &str, words: &str| {
        rinko.say(news);
        wait(program, |program| line(program).as_deref() == Some(words));
    };
    says(&mut program, r#"{"step":"building the crates your app uses"}"#, "building");
    says(&mut program, r#"{"builds":{"done":120,"of":287}}"#, "building 120 of 287");
    says(&mut program, r#"{"started":{"seconds":2.5}}"#, "running");
    assert!(is_line_picked(&program));

    tap(&mut program, &RowKey::File("notes.md".to_string()));
    assert!(!is_line_picked(&program));
    says(&mut program, &mistake(&as_rinko_names(&place, "src/main.rs"), 2, "expected `u32`", true), "1 mistake");
    // No program is named there any more, and the one that runs has its line.
    std::fs::remove_file(place.folder.join("Cargo.toml")).expect("it is there");
    program.files_changed(&[place.folder.join("Cargo.toml")]);
    frame(&mut program);
    assert_eq!(line(&program).as_deref(), Some("1 mistake"));
    let tab: PointEpx = live_tab(&program);
    tap_at(&mut program, tab);
    assert!(is_line_picked(&program), "the tab picks it");
    close_live_pane(&mut program);
    assert_eq!(line(&program), None);
}

/// Red when a press on the line starts anything, when the pane that opens has no
/// way to run the app, or when a double click on "Run" stops what it has started.
#[test]
fn nothing_runs_before_run_is_pressed() {
    let place: Place = Place::new("live_opens", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    open_live(&mut program);
    wait(&mut program, |program| live_ui(program).is_some());
    for _ in 0..20 {
        frame(&mut program);
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(rinko.heard().is_empty() && program.app().settings.projects_run_live.is_empty(), "{:?}", rinko.heard());
    assert_eq!((page(&program).open_files(), line(&program).as_deref(), tool(&program)), ([LIVE_PATH.to_string()].as_slice(), Some(""), "Run"));
    assert!(shows(&program, LIVE.message) && shows(&program, LIVE.how_to_run) && !shows(&program, LIVE.message_title));
    assert_eq!(live(&program).text_of(LIVE.message_note), Some("Change source code to update your app live on save."));
    let of_reader: String = program.access_outline();
    assert_eq!(of_reader.matches("Run to start").count(), 1, "{of_reader}");
    assert!(of_reader.contains("\"Select Run to start\""), "{of_reader}");

    let button: PointEpx = live_rect(&program, LIVE.run_or_stop).center();
    tap_at(&mut program, button);
    assert_eq!((now(&program).as_str(), tool(&program)), ("Starting your app…", "Stop"));
    assert!(!shows(&program, LIVE.how_to_run));
    tap_at(&mut program, button);
    wait(&mut program, |_| rinko.heard() == ["run --talk <folder> --bin moon"]);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait_for_now(&mut program, "App is running");
    rinko.say(r#"{"ended":{"code":0}}"#);
    wait(&mut program, |program| tool(program) == "Run");
    tap_at(&mut program, button);
    tap_at(&mut program, button);
    assert_eq!((now(&program).as_str(), tool(&program)), ("App is running", "Stop"));
    wait(&mut program, |_| rinko.heard().len() == 2);
    press_stop(&mut program);
    wait_for_now(&mut program, "App stopped");

    // Enter runs it, in the pane that was just opened.
    close_live_pane(&mut program);
    std::fs::remove_file(&rinko.says).expect("it is there");
    open_live(&mut program);
    wait(&mut program, |program| live_ui(program).is_some());
    let runs = |rinko: &FakeRinko| rinko.heard().iter().filter(|line| line.starts_with("run ")).count();
    program.key(Key::Enter, Mods::NONE);
    frame(&mut program);
    wait(&mut program, |_| runs(&rinko) == 2);
    assert_eq!(tool(&program), "Stop");
    // And again after an end, though the app had the keyboard.
    rinko.say(r#"{"started":{"seconds":0.5}}"#);
    wait_for_now(&mut program, "App is running");
    assert_eq!(live(&program).input.focused(), Some(LIVE.app.node()));
    rinko.say(r#"{"ended":{"code":0}}"#);
    wait(&mut program, |program| tool(program) == "Run");
    program.key(Key::Enter, Mods::NONE);
    frame(&mut program);
    assert_eq!(tool(&program), "Stop");
    wait(&mut program, |_| rinko.heard().last().is_some_and(|line| line == "\"start_again\""));
    assert_eq!(live(&program).input.focused(), Some(LIVE.app.node()));
}

/// Red when a project that ran live waits for a press before its crates are
/// built, when one that never did is built, or when a build goes on beside the
/// run that needs the same crates.
#[test]
fn a_project_that_ran_live_is_built_as_it_opens() {
    let place: Place = Place::new("live_ahead", &["notes.md"]);
    let (rinko, build): (FakeRinko, FakeRinko) = (FakeRinko::on(&place), FakeRinko::of_quiet_build(&place));
    let starts = |rinko: &FakeRinko, word: &str| rinko.heard().iter().filter(|line| line.starts_with(word)).count();
    let mut program: Program<AppState> = place.start();
    wait(&mut program, |program| line(program).as_deref() == Some(""));
    run_live(&mut program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait(&mut program, |program| line(program).as_deref() == Some("running"));
    close_live_pane(&mut program);
    assert!(build.heard().is_empty(), "nobody had run it live as it opened: {:?}", build.heard());

    program.focus_lost();
    drop(program);
    let mut program: Program<AppState> = place.start();
    wait(&mut program, |_| build.heard() == ["build --talk <folder> --bin moon"]);
    assert_eq!(line(&program).as_deref(), Some(""), "all may be there");
    build.say(r#"{"step":"building the crates your app uses"}"#);
    build.say(r#"{"builds":{"done":3,"of":10}}"#);
    wait(&mut program, |program| line(program).as_deref() == Some("building 3 of 10"));
    assert!(live_ui(&program).is_none(), "it opens no tab");
    open_live(&mut program);
    wait(&mut program, |program| live_ui(program).is_some_and(|ui| ui.text_of(LIVE.ahead) == Some("Building in the background: 3 of 10")));
    assert_eq!(line(&program).as_deref(), Some("building 3 of 10"));

    let runs: usize = starts(&rinko, "run ");
    press(&mut program, LIVE.run_or_stop);
    assert!(!shows(&program, LIVE.ahead));
    build.say("!hears I go on");
    wait(&mut program, |program| line(program).as_deref() == Some("running") && starts(&rinko, "run ") == runs + 1);
    assert_eq!(build.heard().iter().filter(|line| *line != "end").count(), 1, "{:?}", build.heard());

    // One that fails says nothing: nobody has asked for it.
    program.focus_lost();
    drop(program);
    std::fs::write(&build.says, "{\"step\":\"building the crates your app uses\"}\n").expect("the file can be written");
    let mut program: Program<AppState> = place.start();
    wait(&mut program, |program| line(program).as_deref() == Some("building"));
    build.say(r#"{"failed":"no room"}"#);
    build.say("!fails no room");
    wait(&mut program, |program| line(program).as_deref() == Some(""));
    for _ in 0..20 {
        frame(&mut program);
    }
    assert_eq!(starts(&build, "build "), 2, "it is not tried again at each frame");
}

/// Red when a file of another project is open and the tree has no line for it.
#[test]
fn a_file_from_elsewhere_has_its_line() {
    let place: Place = Place::new("live_elsewhere", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    let folder: PathBuf = storvald::claude_code::as_on_disk(place.folder.parent().expect("a place"));
    let file: PathBuf = folder.join("lib.rs");
    std::fs::write(&file, "pub fn star() {}\n").expect("the file can be written");
    rinko.say(&mistake(&file, 1, "no star", true));
    wait(&mut program, |program| live_ui(program).is_some_and(|_| shows(program, LIVE.mistakes)));
    let mistakes: RectEpx = live_rect(&program, LIVE.mistakes);
    tap_at(&mut program, PointEpx { x: mistakes.x + Epx(40.0), y: mistakes.y + Epx(16.0) });
    wait(&mut program, |program| page(program).open_files().len() == 2);
    let path: String = page(&program).open_files().iter().find(|path| *path != LIVE_PATH).expect("it is open").clone();
    let key: RowKey = RowKey::Elsewhere(path.clone());
    assert!(path.ends_with("/lib.rs") && row_rect(&program, &key).h > Epx::ZERO, "{path}");
    assert_eq!(tree_ui(&program).selected_keys(TREE.lists), [ItemKey::from(&key)]);
    open_live(&mut program);
    tap(&mut program, &key);
    let pane: NodeId = content(&program).row_for_key(PROJECT.panes, &ItemKey::from(path.as_str())).expect("it is open");
    assert!(content(&program).is_pane_shown(pane));
}

/// From the press on "Run" to the tab's end: what the pane says, and what Rinko
/// hears.
#[test]
fn the_pane_follows_the_run_and_ends_it() {
    let place: Place = Place::new("live_run", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    wait(&mut program, |program| live_ui(program).is_some());
    assert_eq!(page(&program).open_files(), [LIVE_PATH]);
    wait(&mut program, |_| rinko.heard() == ["run --talk <folder> --bin moon"]);
    assert_eq!((now(&program).as_str(), tool(&program)), ("Starting your app…", "Stop"));

    rinko.say(r#"{"step":"building the crates your app uses"}"#);
    wait_for_now(&mut program, "Building the crates your app uses…");
    // Why it takes so long, and how far it is, over what cargo writes.
    assert!(shows(&program, LIVE.message) && !shows(&program, LIVE.built_so_far));
    assert_eq!(live(&program).text_of(LIVE.message_title), Some("Starting your app…"));
    assert_eq!(live(&program).text_of(LIVE.message_note), Some("First start can take a minute or more. Afterwards, hot reload is instant."));
    for line in ["Compiling log v0.4.33", "Compiling serde v1.0.228"] {
        rinko.say(&serde_json::json!({ "cargo_says": line }).to_string());
    }
    rinko.say(r#"{"builds":{"done":120,"of":287}}"#);
    wait(&mut program, |program| shows(program, LIVE.built_so_far));
    assert_eq!((live(&program).text_of(LIVE.built_count), live(&program).source_of(LIVE.build_log)), (Some("120 of 287"), Some("Compiling log v0.4.33\nCompiling serde v1.0.228")));
    let (room, start): (RectEpx, RectEpx) = (live_rect(&program, LIVE.room), live_rect(&program, LIVE.message));
    assert!((room.center().x - start.center().x).abs() < Epx(1.0) && (room.center().y - start.center().y).abs() < Epx(1.0), "{start:?} in {room:?}");
    // A step that builds nothing.
    rinko.say(r#"{"step":"reading your app's source"}"#);
    wait_for_now(&mut program, "Reading your app's source…");
    assert!(shows(&program, LIVE.message) && !shows(&program, LIVE.built_so_far));
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait_for_now(&mut program, "App is running");
    assert!(!shows(&program, LIVE.message) && !shows(&program, LIVE.build_log) && tool(&program) == "Stop");
    // It runs with the code of last time, while Rinko reads what is new.
    rinko.say(r#"{"changes_wait":"reading your app's source"}"#);
    wait_for_now(&mut program, "Reading your app's source. Changes will show in a moment");
    rinko.say(r#"{"changes_wait":null}"#);
    wait_for_now(&mut program, "App is running");

    // A program with no window: what it prints has all the room.
    rinko.say(r#"{"printed":{"line":"Hello from the moon","is_error":false}}"#);
    wait(&mut program, |program| live(program).source_of(LIVE.printed) == Some("Hello from the moon"));
    wait(&mut program, |program| !shows(program, LIVE.room) && live_rect(program, LIVE.printed).h > Epx(400.0));

    rinko.say(r#"{"changed":{"functions":1,"milliseconds":12.3}}"#);
    wait_for_now(&mut program, "App updated in 12 ms");
    assert!(!shows(&program, LIVE.why_again));
    rinko.say(STARTS_AGAIN);
    rinko.say(r#"{"changed":{"functions":2,"milliseconds":80.0}}"#);
    wait_for_now(&mut program, "App restarted in 80 ms");
    let why: &str = "App restarted because `moon::Star` changed and the app's values couldn't be kept: `since` of `moon::Star`, which the program holds in `moon::Sky`: `std::time::Instant` has no `Default`.";
    assert!(shows(&program, LIVE.why_again) && live(&program).source_of(LIVE.why_again) == Some(why), "{:?}", live(&program).source_of(LIVE.why_again));
    rinko.say(r#"{"changed":{"functions":1,"milliseconds":7.0}}"#);
    wait_for_now(&mut program, "App updated in 7 ms");
    assert!(!shows(&program, LIVE.why_again), "the app ran on with this one");
    rinko.say(r#"{"shows_at_next_start":["main"]}"#);
    rinko.say(r#"{"changed":{"functions":1,"milliseconds":8.0}}"#);
    wait_for_now(&mut program, "App updated in 8 ms");
    // This one has no window: the button stands over its output.
    assert_eq!((shows(&program, LIVE.output_run_again), live(&program).text_of(LIVE.output_run_again)), (true, Some("`main` changed. Run again to see your changes")));
    press(&mut program, LIVE.output_run_again);
    wait(&mut program, |_| rinko.heard().last().is_some_and(|line| line == "\"start_again\""));
    assert!(!shows(&program, LIVE.output_run_again));
    rinko.say(r#"{"ended":{"code":3}}"#);
    wait_for_now(&mut program, "App ended with code 3. Saving a change runs your app too.");
    assert_eq!(tool(&program), "Run");
    press(&mut program, LIVE.run_or_stop);
    wait(&mut program, |_| rinko.heard().iter().filter(|line| *line == "\"start_again\"").count() == 2);
    assert_eq!((now(&program).as_str(), live(&program).source_of(LIVE.printed)), ("App is running", Some("")));

    // Another press shows the pane there is.
    open_live(&mut program);
    frame(&mut program);
    assert_eq!((page(&program).open_files().len(), rinko.heard().len()), (1, 3));

    let run = program.app().live_run(&place.folder).expect("it runs");
    close_live_pane(&mut program);
    assert!(program.app().live_run(&place.folder).is_none() && page(&program).open_files().is_empty());
    wait(&mut program, |_| run.borrow().said().stage == Stage::Over);
}

/// Red when a Storvald that runs live in another one downloads new versions, or
/// builds itself.
#[test]
fn a_storvald_that_runs_live_gets_no_updates() {
    let start = |runs_live: bool| Start::on_this_pc(std::env::temp_dir().join("storvald_not_there"), runs_live, None);
    let gets_updates = |start: Start| (start.own_program.is_some(), start.releases.is_some());
    assert_eq!([gets_updates(start(true)), gets_updates(start(false))], [(false, false), (true, true)]);
}

/// What is typed in a page's file reaches Rinko before anybody saves it: what
/// was typed before the run, each change, and that the disk has it. A Rinko that
/// starts anew hears it again.
#[test]
fn what_is_typed_in_a_page_reaches_rinko() {
    let place: Place = Place::new("live_typed", &["menu.gogo"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    let menu: PathBuf = place.folder.join("menu.gogo");
    program.app_mut().note_typed_gogo(&menu, Some("View menu {}"));
    program.app_mut().note_typed_gogo(Path::new("another/a.gogo"), Some("View a {}"));
    run_live(&mut program);
    let says = |line: &str, words: &[&str]| words.iter().all(|word| line.contains(word));
    // One that is to end may be gone before it has heard so.
    let heard = || rinko.heard().into_iter().filter(|line| line != "\"quit\"").collect::<Vec<String>>();
    wait(&mut program, |_| heard().get(1).is_some_and(|line| says(line, &["set_text", "menu.gogo", "View menu {}"])));

    program.app_mut().note_typed_gogo(&menu, Some("View menu { gap 1 }"));
    program.app_mut().note_typed_gogo(&menu, Some("View menu { gap 1 }"));
    wait(&mut program, |_| heard().get(2).is_some_and(|line| says(line, &["set_text", "gap 1"])));
    let run = program.app().live_run(&place.folder).expect("it runs");
    run.borrow_mut().end();
    wait(&mut program, |_| run.borrow().is_over() && run.borrow().said().stage == Stage::Over);
    run.borrow_mut().start_again();
    wait(&mut program, |_| heard().get(4).is_some_and(|line| says(line, &["set_text", "gap 1"])));
    program.app_mut().note_typed_gogo(&menu, None);
    wait(&mut program, |_| heard().get(5).is_some_and(|line| says(line, &["forget_text", "menu.gogo"])));
    assert_eq!(heard().len(), 6);
}

/// The first "Run" on a PC without Rust asks for it, and runs the program once
/// that is there.
///
/// Red when the person has to press again after it came, or the wait has no
/// words.
#[test]
fn the_first_press_asks_for_rust() {
    let place: Place = Place::new("live_first", &["notes.md"]);
    place.programs.missing.lock().unwrap().push(Needed::Rust);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    program.app_mut().look_for_needed(false);
    until(&mut program, |program| program.app().missing.rust);

    run_live(&mut program);
    wait(&mut program, |program| live_ui(program).is_some());
    wait_for_now(&mut program, "Waiting for you to install Rust");
    let says = |program: &Program<AppState>| live(program).text_of(LIVE.needed.says).unwrap_or_default().to_string();
    assert!(shows(&program, LIVE.needed.root) && tool(&program) == "Stop" && !shows(&program, LIVE.printed));
    assert_eq!(says(&program), "Storvald needs Rust to build your app.");
    press(&mut program, LIVE.needed.get);
    let opened: Option<String> = std::iter::from_fn(|| program.take_platform_ask()).find_map(|ask| if let PlatformAsk::OpenUrl { url } = ask { Some(url) } else { None });
    assert_eq!(opened.as_deref(), Some("https://rustup.rs"));
    press(&mut program, LIVE.needed.check);
    wait(&mut program, |program| says(program) == "Storvald still can't find Rust.");
    assert!(rinko.heard().is_empty());

    place.programs.missing.lock().unwrap().clear();
    press(&mut program, LIVE.needed.check);
    wait(&mut program, |_| rinko.heard() == ["run --talk <folder> --bin moon"]);
    assert!(!shows(&program, LIVE.needed.root));
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait_for_now(&mut program, "App is running");
}

/// Red when a press on "Run" does nothing that shows in a Storvald built without
/// Rinko, or the next one does not use a Rinko that was built since.
#[test]
fn a_storvald_without_rinko_says_so() {
    let place: Place = Place::new("live_no_rinko", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::for_project(&place);
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    wait(&mut program, |program| live_ui(program).is_some());
    wait_for_now(&mut program, "App couldn't start");
    assert_eq!(live(&program).source_of(LIVE.trouble), Some(no_rinko("run your app live").as_str()));

    FakeRinko::on(&place);
    press(&mut program, LIVE.run_or_stop);
    wait(&mut program, |_| rinko.heard().len() == 1);
}

/// The last lines printed are in view once nothing moves, also of a program
/// that printed them before it was known that it has no window.
///
/// Red when the output opens at its first line and stays there.
#[test]
fn the_end_of_what_is_printed_shows() {
    let place: Place = Place::new("live_output", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    for line in 0..80 {
        rinko.say(&serde_json::json!({ "printed": { "line": format!("Star {line}"), "is_error": false } }).to_string());
    }
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    wait(&mut program, |program| live_ui(program).is_some_and(|ui| ui.source_of(LIVE.printed).is_some_and(|text| text.ends_with("Star 79"))));
    let started: Instant = Instant::now();
    // As a window does: no frame comes when none is asked for.
    while program.frame(WINDOW_SIZE_EPX, 1.0 / 60.0) || !shows(&program, LIVE.printed) {
        assert!(started.elapsed() < Duration::from_secs(20), "the output never showed");
        std::thread::sleep(Duration::from_millis(2));
    }
    let (scrolled, range): (Epx, Epx) = (live(&program).scroll_of(LIVE.printed).y, live(&program).scroll_range(LIVE.printed).y);
    assert!(range > Epx(100.0) && scrolled >= range - Epx(1.0), "{scrolled:?} of {range:?}");
}

/// The middle of the pane's tab.
fn live_tab(program: &Program<AppState>) -> PointEpx {
    let ui: &PageUi = content(program);
    let side: RectEpx = rect(program, PROJECT.side_pane);
    (0..ui.page.nodes.len()).map(NodeId::from_index).filter(|node| ui.text_of(*node) == Some("Run live")).map(|node| rect(program, node)).find(|tab| tab.w > Epx::ZERO && tab.x > side.x + side.w).expect("its tab").center()
}

/// Closes the pane as a press on its tab's cross does.
fn close_live_pane(program: &mut Program<AppState>) {
    let tab: PointEpx = live_tab(program);
    let t: f64 = program_clock();
    program.mouse_button(Buttons::MIDDLE, true, tab, t, Mods::NONE);
    program.mouse_button(Buttons::MIDDLE, false, tab, t + 0.04, Mods::NONE);
    frame(program);
    frame(program);
}

/// A line of JSON for one mistake of `file`.
fn mistake(file: &Path, line: u32, text: &str, is_held: bool) -> String {
    serde_json::json!({ "mistakes": { "is_held": is_held, "all": [{ "file": file, "line": line, "column": 5, "text": text, "function": "moon::main", "kind": "waits" }] } }).to_string()
}

/// A file of the project, as Rinko names it: Storvald starts Rinko in the folder
/// as it is on the disk. Windows may give a test a folder by its short name
/// (`RUNNER~1`).
fn as_rinko_names(place: &Place, file: &str) -> PathBuf {
    storvald::claude_code::as_on_disk(&place.folder).join(Path::new(file).components().collect::<PathBuf>())
}

/// A mistake's link opens the file at its line, with the program running on.
#[test]
fn a_mistake_leads_to_its_line() {
    let place: Place = Place::new("live_mistake", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    let main: PathBuf = as_rinko_names(&place, "src/main.rs");
    rinko.say(&mistake(&main, 2, "expected `u32`, found `&str`", true));
    wait(&mut program, |program| live_ui(program).is_some_and(|_| shows(program, LIVE.mistakes)));
    let shown: String = live(&program).source_of(LIVE.mistakes).expect("words").to_string();
    assert_eq!(shown, "[src/main.rs:2](place:0) expected `u32`, found `&str`");
    assert!(shows(&program, LIVE.held));
    assert_eq!(live(&program).link_url(LIVE.mistakes, LinkId(0)), Some("place:0"));

    // At the start of the first line, where the link is.
    let mistakes: RectEpx = live_rect(&program, LIVE.mistakes);
    tap_at(&mut program, PointEpx { x: mistakes.x + Epx(40.0), y: mistakes.y + Epx(16.0) });
    wait(&mut program, |program| page(program).open_files().len() == 2);
    let pane: NodeId = content(&program).row_for_key(PROJECT.panes, &ItemKey::from("src/main.rs")).expect("the file has a pane");
    let file = PROJECT.open_files.at(pane).content;
    wait(&mut program, |program| program.child_page_ui_in(&[SHELL.content, file]).is_some_and(|ui| ui.runtime.selection_start(file_page::NAMES.code) == Some(SourceByte("fn main() {\n    ".len()))));
    // Beside the program, which is seen on while the mistake is fixed.
    let live_pane = |program: &Program<AppState>| content(program).row_for_key(PROJECT.panes, &ItemKey::from(LIVE_PATH)).expect("it is open");
    assert!([pane, live_pane(&program)].iter().all(|pane| content(&program).is_pane_shown(*pane)));
    let (code, app): (RectEpx, RectEpx) = (rect(&program, pane), rect(&program, live_pane(&program)));
    assert!(code.x >= app.right() && (code.w.0 - app.w.0).abs() < 8.0, "half of the room each: {code:?} {app:?}");

    // Another one takes the first one's place there, and none is opened over
    // the program.
    rinko.say(&mistake(&main.with_file_name("sky.rs"), 1, "expected `;`", true));
    wait(&mut program, |program| live(program).source_of(LIVE.mistakes).is_some_and(|words| words.starts_with("[src/sky.rs:1]")));
    let mistakes: RectEpx = live_rect(&program, LIVE.mistakes);
    tap_at(&mut program, PointEpx { x: mistakes.x + Epx(40.0), y: mistakes.y + Epx(16.0) });
    wait(&mut program, |program| page(program).open_files().iter().any(|open| open == "src/sky.rs"));
    assert_eq!(page(&program).open_files().len(), 2);
    assert!(content(&program).is_pane_shown(live_pane(&program)));

    open_live(&mut program);
    rinko.say(r#"{"mistakes":{"is_held":false,"all":[]}}"#);
    wait(&mut program, |program| live_ui(program).is_some_and(|_| !shows(program, LIVE.mistakes) && !shows(program, LIVE.held)));
}

/// The program that runs live, let go in its pane's window over the panes of
/// another project, shows there as a guest and runs on. A mistake's link
/// opens its own project's file beside it there. Its row stays in its own
/// project's tree, where a press shows it in the other project. Its tab
/// closed there ends the run.
///
/// Red when a person cannot see their app beside another project's files:
/// the window let go over them stays a window of its own. Red too when a
/// link in the app's pane then leads nowhere, or to a file of the wrong
/// project.
#[test]
fn a_program_that_runs_live_is_a_guest_in_another_projects_panes() {
    let place: Place = Place::new("live_guest", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait_for_now(&mut program, "App is running");
    let run = program.app().live_run(&place.folder).expect("it runs");
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, LIVE_PATH, &rover);

    let guest: String = guest_path(&place.folder, LIVE_PATH);
    assert_eq!(page(&program).open_files(), std::slice::from_ref(&guest), "a guest in Rover");
    // The page of the guest's pane, in Rover.
    fn guest_ui<'a>(program: &'a Program<AppState>, guest: &str) -> Option<&'a PageUi> {
        let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(guest))?;
        program.child_page_ui_in(&[SHELL.content, PROJECT.open_files.at(pane).content])
    }
    let shows_mistakes = |program: &Program<AppState>| guest_ui(program, &guest).is_some_and(|ui| ui.layout().is_some_and(|layout| layout.rect(LIVE.mistakes).h > Epx::ZERO));
    let main: PathBuf = as_rinko_names(&place, "src/main.rs");
    rinko.say(&mistake(&main, 2, "expected `u32`, found `&str`", true));
    wait(&mut program, shows_mistakes);
    assert_eq!(run.borrow().said().stage, Stage::Runs, "it runs on");

    // The link at the start of the first line: Moon Lander's file, in Rover.
    let mistakes: RectEpx = guest_ui(&program, &guest).expect("its page").layout().expect("laid out").rect(LIVE.mistakes);
    tap_at(&mut program, PointEpx { x: mistakes.x + Epx(40.0), y: mistakes.y + Epx(16.0) });
    wait(&mut program, |program| page(program).open_files().len() == 2);
    let full: String = place.folder.join("src/main.rs").to_string_lossy().replace('\\', "/");
    assert_eq!(page(&program).open_files()[1], full, "by its full path");
    let pane_of = |program: &Program<AppState>, path: &str| content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("it has a pane");
    assert!([pane_of(&program, &full), pane_of(&program, &guest)].iter().all(|pane| content(&program).is_pane_shown(*pane)), "beside the program");

    // Its row is in Moon Lander's tree. A press there shows it in Rover.
    show_project(&mut program, &place.folder);
    assert_eq!(page(&program).open_files(), Vec::<String>::new().as_slice(), "no pane of it in Moon Lander");
    open_live(&mut program);
    wait(&mut program, |program| program.child_page::<ProjectPage>(SHELL.content).is_some_and(|page| page.folder() == rover));
    assert_eq!(content(&program).picked_tab(PROJECT.panes), Some(Pane::File(ItemKey::Str(guest.clone()))));

    assert!(program.with_child_page(SHELL.content, |page: &mut ProjectPage, host| page.close_pane(host, &guest)));
    frame(&mut program);
    assert!(program.app().live_run(&place.folder).is_none(), "its tab closed ends the run");
    wait(&mut program, |_| run.borrow().said().stage == Stage::Over);
}

/// "Debug keys" is on at first: over a program that has the keyboard, Ctrl+P
/// opens the box that goes to a file, and that file opens beside the program.
/// Off, the program hears the key. The line under the tools is there with no
/// words in it.
///
/// Red when the program swallows Ctrl+P while "Debug keys" is on, when Storvald
/// takes it while they are off, or when the line's height comes and goes with
/// its words.
#[test]
fn debug_keys_hand_ctrl_p_to_storvald() {
    let place: Place = Place::new("live_debug_keys", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    // Opened before: the box lists it with no letter typed.
    tap(&mut program, &RowKey::File("notes.md".to_string()));
    run_live(&mut program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait_for_now(&mut program, "App is running");
    let hint = |program: &Program<AppState>| (!live(program).runtime.resolved().hidden(&live(program).page, LIVE.debug_keys_hint)).then(|| live(program).text_of(LIVE.debug_keys_hint).unwrap_or_default().to_string());
    assert!(live(&program).is_checked(LIVE.debug_keys), "on at first");
    assert_eq!(hint(&program).as_deref(), Some("Ctrl+P go to file"), "a program that has not shown itself has no box to pick");
    let line_height: Epx = live_rect(&program, LIVE.info_line).h;
    assert!(line_height >= Epx(28.0) && !shows(&program, LIVE.why_again), "{line_height:?}");

    let give_app_the_keyboard = |program: &mut Program<AppState>| {
        let app: PointEpx = live_rect(program, LIVE.app).center();
        tap_at(program, app);
        assert_eq!(live(program).input.focused(), Some(LIVE.app.node()));
    };
    give_app_the_keyboard(&mut program);
    program.key(Key::Char('p'), Mods::CTRL);
    frame(&mut program);
    assert!(is_shown(&program, PROJECT.go_to), "Ctrl+P is Storvald's");
    program.key(Key::Enter, Mods::NONE);
    let pane_of = |program: &Program<AppState>, path: &str| content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).expect("it is open");
    wait(&mut program, |program| !is_shown(program, PROJECT.go_to) && [pane_of(program, "notes.md"), pane_of(program, LIVE_PATH)].iter().all(|pane| content(program).is_pane_shown(*pane)));
    let (file, app): (RectEpx, RectEpx) = (rect(&program, pane_of(&program, "notes.md")), rect(&program, pane_of(&program, LIVE_PATH)));
    assert!(file.x >= app.right(), "beside the program: {file:?} {app:?}");

    press(&mut program, LIVE.debug_keys);
    wait(&mut program, |program| !live(program).is_checked(LIVE.debug_keys) && hint(program).is_none());
    assert_eq!(live_rect(&program, LIVE.info_line).h, line_height, "the line stays");
    assert!(!storvald::settings::Settings::read(&place.data.join("settings.json")).live.has_debug_keys, "kept");
    give_app_the_keyboard(&mut program);
    program.key(Key::Char('p'), Mods::CTRL);
    frame(&mut program);
    assert!(!is_shown(&program, PROJECT.go_to), "Ctrl+P is the program's");
}

/// A `.gogo` file that Pick opens from the program shows its text alone, with
/// "Preview" over it not lit: the program beside it is its page. A file opened
/// any other way from the pane shows its page, and so does a pick while
/// Settings say "On".
///
/// Red when a pick opens the page beside the text and the program, or when a
/// file opens against the settings.
#[test]
fn a_gogo_file_that_pick_opens_shows_its_text_alone() {
    let place: Place = Place::new("live_pick_preview", &[]);
    for file in ["menu.gogo", "other.gogo", "third.gogo"] {
        std::fs::write(place.folder.join(file), "View page {\n    Label words\n}\n").expect("the file can be written");
    }
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait_for_now(&mut program, "App is running");
    // Whether "Preview" over the file is lit, and whether its page shows.
    // `None`: its text does not show yet.
    let preview = |program: &Program<AppState>, path: &str| -> Option<(bool, bool)> {
        let ui: &PageUi = content(program);
        let pane: NodeId = ui.row_for_key(PROJECT.panes, &ItemKey::from(path))?;
        let button: NodeId = PROJECT.open_files.at(pane).preview_toggle.node();
        let file: &PageUi = program.child_page_ui_in(&[SHELL.content, PROJECT.open_files.at(pane).content])?;
        (!ui.runtime.resolved().gone(&ui.page, button)).then(|| (ui.is_checked(button), !file.runtime.resolved().gone(&file.page, file_page::NAMES.page_side)))
    };
    let project = |program: &mut Program<AppState>, call: &dyn Fn(&mut storvald::project_page::ProjectPage, &mut turbodot::prelude::Host<'_, AppState>)| _ = program.with_child_page(SHELL.content, |project: &mut storvald::project_page::ProjectPage, host| call(project, host));

    project(&mut program, &|project, host| {
        let of: PathBuf = project.folder().to_path_buf();
        project.go_beside_live_pick(host, &of, "menu.gogo".to_string(), None);
    });
    wait(&mut program, |program| preview(program, "menu.gogo").is_some());
    assert_eq!(preview(&program, "menu.gogo"), Some((false, false)), "picked: the text alone");

    project(&mut program, &|project, host| project.go_beside(host, LIVE_PATH, "other.gogo".to_string(), None));
    wait(&mut program, |program| preview(program, "other.gogo").is_some());
    assert_eq!(preview(&program, "other.gogo"), Some((true, true)), "opened: with its page");

    project(&mut program, &|project, host| {
        host.app.set_gogo_preview(storvald::settings::GogoPreview::On).expect("the settings can be written");
        let of: PathBuf = project.folder().to_path_buf();
        project.go_beside_live_pick(host, &of, "third.gogo".to_string(), None);
    });
    wait(&mut program, |program| preview(program, "third.gogo").is_some());
    assert_eq!(preview(&program, "third.gogo"), Some((true, true)), "Settings say \"On\"");
}

/// A program built with another version of TurboDot opens its own window, and
/// the pane says which of the two to update: the app with an older TurboDot,
/// Storvald with a newer one. Nothing of that is there after it has ended.
#[test]
fn an_app_of_another_turbodot_is_told_of() {
    for (name, version, told) in [("live_version_newer", "100000", "Update Storvald to latest version"), ("live_version_older", "0", "needs update to")] {
        let place: Place = Place::new(name, &["notes.md"]);
        let rinko: FakeRinko = FakeRinko::on(&place);
        let mut program: Program<AppState> = place.start();
        run_live(&mut program);
        rinko.say(r#"{"started":{"seconds":2.5}}"#);
        rinko.say(&format!("!connects {version}"));
        wait(&mut program, |program| live_ui(program).is_some_and(|ui| ui.text_of(LIVE.note).is_some_and(|note| note.contains(told))));
        assert!(shows(&program, LIVE.note) && !shows(&program, LIVE.printed));
        press_stop(&mut program);
        wait_for_now(&mut program, "App stopped");
        assert!(!shows(&program, LIVE.note));
    }
}

/// Rinko's own last words show when it cannot start the program, and "Run"
/// starts another one.
#[test]
fn a_run_that_fails_says_why_and_runs_at_the_next_press() {
    let place: Place = Place::new("live_fails", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    rinko.say("!fails error: could not compile `moon`");
    wait_for_now(&mut program, "App couldn't start with hot reload");
    assert_eq!(live(&program).source_of(LIVE.printed), Some("error: could not compile `moon`"));
    assert!(shows(&program, LIVE.printed) && shows(&program, LIVE.run_without));
    std::fs::remove_file(&rinko.says).expect("it is there");
    press(&mut program, LIVE.run_or_stop);
    wait(&mut program, |_| rinko.heard().len() == 2);
    rinko.say(r#"{"started":{"seconds":0.5}}"#);
    wait_for_now(&mut program, "App is running");
    press_stop(&mut program);
    wait_for_now(&mut program, "App stopped");
    assert!(tool(&program) == "Run" && program.app().live_run(&place.folder).is_some());
    open_live(&mut program);
    assert_eq!(now(&program), "App stopped", "the tree's line shows the pane, and no more");
    run_live(&mut program);
    wait(&mut program, |_| rinko.heard().iter().filter(|line| line.starts_with("run ")).count() == 3);
    wait_for_now(&mut program, "App is running");
}

/// Red when the person has to look for the reason among what programs print.
#[test]
fn why_an_app_can_not_run_live_stands_by_itself() {
    const WHY: &str = "Run live needs TurboDot 0.7.1 or newer. This project uses 0.7.0.";
    let place: Place = Place::new("live_too_old", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    rinko.say(&serde_json::json!({ "failed": WHY }).to_string());
    rinko.say("!fails ");
    wait_for_now(&mut program, "App couldn't start with hot reload");
    assert_eq!(live(&program).source_of(LIVE.trouble), Some(WHY));
    assert!(shows(&program, LIVE.trouble) && !shows(&program, LIVE.printed) && !shows(&program, LIVE.mistakes));
}

/// From the button under the reason to the switch: red when a press does not start
/// the app that way at once, when the pane promises what only hot reload does, or
/// when Storvald forgets the switch.
#[test]
fn an_app_runs_without_hot_reload_until_it_is_switched_on() {
    const WITHOUT: &str = "run --talk <folder> --bin moon --no-reload";
    const WITH: &str = "run --talk <folder> --bin moon";
    let place: Place = Place::new("live_without", &["notes.md"]);
    let (rinko, build): (FakeRinko, FakeRinko) = (FakeRinko::on(&place), FakeRinko::of_quiet_build(&place));
    let runs = |rinko: &FakeRinko| -> Vec<String> { rinko.heard().into_iter().filter(|line| line.starts_with("run ")).collect() };
    let has_switch_on = |program: &Program<AppState>| live(program).is_checked(LIVE.hot_reload.root);
    let forget_said = || std::fs::remove_file(&rinko.says).expect("it is there");
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    assert!(has_switch_on(&program) && !shows(&program, LIVE.run_without));
    assert!(!shows(&program, LIVE.hot_reload_note), "the switch says it");
    let debug_keys = |program: &Program<AppState>| (live(program).is_checked(LIVE.debug_keys), is_off(program, LIVE.debug_keys), live(program).text_of(LIVE.debug_keys_hint).unwrap_or_default().to_string());
    assert_eq!(debug_keys(&program), (true, false, "Ctrl+P go to file".to_string()));
    // Cargo stops at a mistake too.
    rinko.say(&mistake(&as_rinko_names(&place, "src/main.rs"), 2, "expected `u32`", true));
    wait_for_now(&mut program, "App will start once you fix this");
    assert!(!shows(&program, LIVE.run_without));
    rinko.say(r#"{"failed":"Run live needs TurboDot 0.7.1 or newer. This project uses 0.7.0."}"#);
    rinko.say(&mistake(&as_rinko_names(&place, "src/main.rs"), 2, "Rinko has no code for `asm!`", true).replace("waits", "limit"));
    wait_for_now(&mut program, "App couldn't start with hot reload");

    forget_said();
    press(&mut program, LIVE.run_without);
    assert_eq!((now(&program).as_str(), has_switch_on(&program)), ("Starting your app…", false));
    wait(&mut program, |_| runs(&rinko) == [WITH, WITHOUT]);
    rinko.say(r#"{"step":"building the crates your app uses"}"#);
    wait_for_now(&mut program, "Building the crates your app uses…");
    assert!(!live(&program).text_of(LIVE.message_note).unwrap_or_default().contains("hot reload"));
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait_for_now(&mut program, "App is running");
    assert!(!shows(&program, LIVE.hot_reload_note), "off, as the switch says");
    assert_eq!(debug_keys(&program), (false, true, "Ctrl+P go to file. Turn hot reload on to pick with Ctrl+click".to_string()), "Ctrl picks nothing without hot reload, and the pane says how to change that");
    assert!(program.app().settings.live.has_debug_keys, "the button's side is kept for when hot reload is on again");
    // Ctrl+P goes on as the button was left: Storvald's, over an app that has
    // the keyboard.
    let app: PointEpx = live_rect(&program, LIVE.app).center();
    tap_at(&mut program, app);
    assert_eq!(live(&program).input.focused(), Some(LIVE.app.node()));
    program.key(Key::Char('p'), Mods::CTRL);
    frame(&mut program);
    assert!(is_shown(&program, PROJECT.go_to), "Ctrl+P without hot reload");
    program.back();
    frame(&mut program);
    assert!(!is_shown(&program, PROJECT.go_to));
    assert!(is_off(&program, LIVE.tests) && !shows(&program, LIVE.run_again));
    assert_eq!(tool(&program), "Stop");

    // What the program is not made of changes nothing in it.
    for (file, is_news) in [("notes.md", false), ("src/sky.rs", true)] {
        std::fs::write(place.folder.join(file), "// Four now.\n").expect("the file can be written");
        program.files_changed(&[place.folder.join(file)]);
        frame(&mut program);
        frame(&mut program);
        assert_eq!(shows(&program, LIVE.run_again), is_news, "{file}");
    }
    // Rinko says nothing before the old program has saved what it holds.
    press(&mut program, LIVE.run_again);
    assert_eq!((now(&program).as_str(), shows(&program, LIVE.run_again)), ("Starting your app…", false));
    wait(&mut program, |_| rinko.heard().ends_with(&["\"start_again\"".to_string(), "\"stop\"".to_string()]));
    rinko.say(&mistake(&as_rinko_names(&place, "src/main.rs"), 2, "expected `u32`", false));
    rinko.say("!fails ");
    wait_for_now(&mut program, "App couldn't start. Fix the mistakes first.");
    assert!(shows(&program, LIVE.mistakes) && !shows(&program, LIVE.run_without));

    program.focus_lost();
    drop(program);
    forget_said();
    let mut program: Program<AppState> = place.start();
    wait(&mut program, |program| live_ui(program).is_some_and(|ui| shows(program, LIVE.how_to_run) && ui.text_of(LIVE.message_note) == Some("")));
    assert!(!has_switch_on(&program) && build.heard().is_empty(), "{:?}", build.heard());
    press(&mut program, LIVE.run_or_stop);
    wait(&mut program, |_| runs(&rinko) == [WITH, WITHOUT, WITHOUT]);
    press(&mut program, LIVE.hot_reload.root);
    wait(&mut program, |_| runs(&rinko) == [WITH, WITHOUT, WITHOUT, WITH]);
    assert!(has_switch_on(&program) && !is_off(&program, LIVE.tests));
    assert!(debug_keys(&program).0, "lit again with hot reload");

    // Where nothing runs the switch starts nothing.
    press_stop(&mut program);
    press(&mut program, LIVE.hot_reload.root);
    (0..3).for_each(|_| frame(&mut program));
    assert_eq!((now(&program).as_str(), runs(&rinko).len()), ("App stopped", 4));
    press(&mut program, LIVE.run_or_stop);
    wait(&mut program, |_| runs(&rinko) == [WITH, WITHOUT, WITHOUT, WITH, WITHOUT]);
}

/// What a Rinko and its app heard, whose app takes a moment to save and two
/// seconds more to end, when `run_again` ended that app and ran it again.
fn ended_and_run_again(name: &str, has_hot_reload: bool, run_again: impl Fn(&mut Program<AppState>)) -> Vec<String> {
    let place: Place = Place::new(name, &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    program.app_mut().set_hot_reload(&place.folder, has_hot_reload).expect("the settings can be written");
    run_live(&mut program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    rinko.say("!saves 300 2000");
    wait(&mut program, |program| place_of(program) == Some(GuestPlace::Inside));
    std::fs::remove_file(&rinko.says).expect("it is there");
    run_again(&mut program);
    assert_eq!((now(&program).as_str(), tool(&program)), ("Starting your app…", "Stop"));
    wait(&mut program, |_| rinko.heard().iter().filter(|line| line.starts_with("run ")).count() == 2);
    rinko.heard().into_iter().filter(|line| line != "end").collect()
}

const RUN: &str = "run --talk <folder> --bin moon";

/// Told at once: Rinko keeps what it built while the app saves.
const QUIT: &str = "\"quit\"";

fn stop_and_run(program: &mut Program<AppState>) {
    press_stop(program);
    press(program, LIVE.run_or_stop);
}

/// Red when an app starts while the one of before still saves, because it reads
/// what was there before and what the person did is lost. Red too when it waits
/// longer than that for nothing: with hot reload nobody writes over the app's file.
#[test]
fn a_run_right_after_stop_waits_until_the_app_has_saved() {
    assert_eq!(ended_and_run_again("live_saves", true, stop_and_run), [RUN, QUIT, "saved", RUN]);
}

/// Red when cargo is to write over the file of an app that still runs.
#[test]
fn a_run_without_hot_reload_waits_until_the_app_is_gone() {
    const WITHOUT: &str = "run --talk <folder> --bin moon --no-reload";
    assert_eq!(ended_and_run_again("live_saves_built", false, stop_and_run), [WITHOUT, QUIT, "saved", "gone", WITHOUT]);
}

/// The same as after a stop.
#[test]
fn a_run_right_after_its_tab_closed_waits_until_the_app_has_saved() {
    let close_and_run = |program: &mut Program<AppState>| {
        close_live_pane(program);
        run_live(program);
    };
    assert_eq!(ended_and_run_again("live_saves_closed", true, close_and_run), [RUN, QUIT, "saved", RUN]);
}

/// Red when the offer to run it again is where the program's window would be.
#[test]
fn a_program_with_no_window_is_run_again_over_its_output() {
    let place: Place = Place::new("live_without_window", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    program.app_mut().set_hot_reload(&place.folder, false).expect("the settings can be written");
    run_live(&mut program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait(&mut program, |program| live_ui(program).is_some_and(|_| !shows(program, LIVE.room)));
    assert!(!shows(&program, LIVE.output_again));
    std::fs::write(place.folder.join("src/sky.rs"), "// Four now.\n").expect("the file can be written");
    program.files_changed(&[place.folder.join("src/sky.rs")]);
    wait(&mut program, |program| shows(program, LIVE.output_again));
    press(&mut program, LIVE.output_run_again);
    assert!(!shows(&program, LIVE.output_again));
    wait(&mut program, |_| rinko.heard().contains(&"\"start_again\"".to_string()));
}

/// The program goes on while another tab is in front, and ends with the tab of
/// its project.
#[test]
fn a_run_goes_on_behind_another_tab_and_ends_with_its_project() {
    let place: Place = Place::new("live_behind", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait_for_now(&mut program, "App is running");
    let run = program.app().live_run(&place.folder).expect("it runs");
    program.tap(SHELL.home, 40.0);
    frame(&mut program);
    rinko.say(r#"{"changed":{"functions":1,"milliseconds":7.0}}"#);
    wait(&mut program, |_| run.borrow().said().change_ms.is_some());
    let tab: NodeId = program.ui().rows(SHELL.projects)[0];
    program.tap(tab, 50.0);
    frame(&mut program);
    wait_for_now(&mut program, "App updated in 7 ms");

    let tab: PointEpx = program.ui().layout().expect("laid out").rect(tab).center();
    program.mouse_button(Buttons::MIDDLE, true, tab, 60.0, Mods::NONE);
    program.mouse_button(Buttons::MIDDLE, false, tab, 60.05, Mods::NONE);
    frame(&mut program);
    assert!(program.app().tabs.projects.is_empty() && program.app().live_run(&place.folder).is_none());
    wait(&mut program, |_| run.borrow().said().stage == Stage::Over);
}

/// Red when the pane is gone after Storvald was closed with it open, when the app
/// starts with Storvald, or when nothing in the pane runs it.
#[test]
fn the_pane_comes_back_and_starts_nothing() {
    let place: Place = Place::new("live_back", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    wait_for_now(&mut program, "App is running");

    for by_the_pane in [true, false] {
        program.focus_lost();
        drop(program);
        let heard: usize = rinko.heard().len();
        program = place.start();
        assert_eq!(page(&program).open_files(), [LIVE_PATH]);
        wait(&mut program, |program| live_ui(program).is_some());
        let run = program.app().live_run(&place.folder).expect("it is there");
        assert!(run.borrow().is_asleep() && run.borrow().rinko.is_none() && rinko.heard().len() == heard);
        assert_eq!((now(&program).as_str(), tool(&program), live(&program).text_of(LIVE.message_note)), ("", "Run", Some("Change source code to update your app live on save.")));
        let off: Vec<bool> = [LIVE.run_or_stop, LIVE.output, LIVE.tests, LIVE.own_window].map(|tool| is_off(&program, tool)).into();
        assert_eq!(off, [false, true, true, false]);
        if by_the_pane { press(&mut program, LIVE.run_or_stop) } else { run_live(&mut program) }
        wait_for_now(&mut program, "App is running");
    }

    // A project that is no program any more has nothing to run.
    program.focus_lost();
    drop(program);
    std::fs::remove_file(place.folder.join("Cargo.toml")).expect("it is there");
    let mut program: Program<AppState> = place.start();
    wait(&mut program, |program| page(program).open_files().is_empty());
}

/// "Own window" is a switch that the person turns before the app runs too: it
/// is lit, never greyed out, and its side is kept for the next start of
/// Storvald.
///
/// Red when the switch is greyed out with no app running, is not lit after a
/// press, or is off again at the next start.
#[test]
fn own_window_is_picked_before_the_app_runs() {
    let place: Place = Place::new("live_own_window", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    open_live(&mut program);
    wait(&mut program, |program| live_ui(program).is_some_and(|_| shows(program, LIVE.how_to_run)));
    let is_lit = |program: &Program<AppState>| live(program).is_checked(LIVE.own_window);
    assert_eq!((tool(&program), is_off(&program, LIVE.own_window), is_lit(&program)), ("Run", false, false), "no app runs yet");
    press(&mut program, LIVE.own_window);
    assert!(is_lit(&program) && program.app().settings.live.runs_in_own_window);
    assert!(rinko.heard().is_empty(), "the switch starts nothing");

    program.focus_lost();
    drop(program);
    let mut again: Program<AppState> = place.start();
    wait(&mut again, |program| live_ui(program).is_some());
    assert!(is_lit(&again) && !is_off(&again, LIVE.own_window), "kept");
    press(&mut again, LIVE.own_window);
    assert!(!is_lit(&again) && !again.app().settings.live.runs_in_own_window);
}

/// A phone is as large in the pane as it fits, the program has as many pixels,
/// and the picks hold for the next run and the next start. What ran live is not
/// brought back.
#[test]
fn a_screen_picked_is_kept() {
    let place: Place = Place::new("live_size", &["notes.md"]);
    let _rinko: FakeRinko = FakeRinko::on(&place);
    let mut program: Program<AppState> = place.start();
    run_live(&mut program);
    wait(&mut program, |program| live_ui(program).is_some());
    assert!(is_off(&program, LIVE.orientation.radios()[1]), "the pane does not turn");
    press(&mut program, LIVE.size.radios()[1]);
    let (room, app): (RectEpx, RectEpx) = (live_rect(&program, LIVE.room), live_rect(&program, LIVE.app));
    assert!((app.w.0 / app.h.0 - 412.0 / 915.0).abs() < 0.005 && (room.h.0 - app.h.0 - 2.0).abs() <= 1.0, "in a line around it: {app:?} in {room:?}");
    assert!((app.center().x.0 - room.center().x.0).abs() <= 1.0, "in the middle");
    press(&mut program, LIVE.orientation.radios()[1]);
    let on_its_side: RectEpx = live_rect(&program, LIVE.app);
    assert!(on_its_side.w > on_its_side.h, "{on_its_side:?}");
    press(&mut program, LIVE.output);
    assert!(shows(&program, LIVE.printed) && shows(&program, LIVE.room));
    assert_eq!(program.app().settings.live, LiveLook { size: PreviewSize::Phone, orientation: PreviewOrientation::Landscape, shows_output: true, output_height: None, shows_tests: false, has_debug_keys: true, runs_in_own_window: false });

    program.focus_lost();
    drop(program);
    let mut again: Program<AppState> = place.start();
    run_live(&mut again);
    wait(&mut again, |program| live_ui(program).is_some());
    let app: RectEpx = live_rect(&again, LIVE.app);
    assert!(app.w > app.h && !is_off(&again, LIVE.orientation.radios()[1]), "{app:?}");
}

/// The file of the notes example, built with this test: in its folder, or one
/// above.
fn notes_program() -> PathBuf {
    let file: String = format!("notes{}", std::env::consts::EXE_SUFFIX);
    let this: PathBuf = std::env::current_exe().expect("this test has a file");
    this.ancestors().skip(1).map(|folder| folder.join(&file)).find(|file| file.is_file()).expect("build it first: cargo build -p turbodot-example-notes")
}

/// Storvald, drawn by a GPU, with a program in its pane.
struct Drawn {
    gpu: Gpu,
    program: Program<AppState>,
}

impl Drawn {
    /// Draws frame by frame until `is_it`, and nothing moves in Storvald.
    ///
    /// Returns the last picture.
    #[track_caller]
    fn once(&mut self, is_it: impl Fn(&Program<AppState>) -> bool) -> Picture {
        let started: Instant = Instant::now();
        loop {
            let is_moving: bool = self.program.frame(WINDOW_SIZE_EPX, 1.0 / 60.0);
            let picture: Picture = self.gpu.draw_program(&mut self.program).expect("the window is drawn");
            if !is_moving && is_it(&self.program) {
                return picture;
            }
            assert!(started.elapsed() < Duration::from_secs(30), "it never came: {:?}", now(&self.program));
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// As `once`, and saves the picture as `target/pictures/live_<name>.png`.
    #[track_caller]
    fn save(&mut self, name: &str, is_it: impl Fn(&Program<AppState>) -> bool) {
        let folder = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures"));
        self.once(is_it).save_png(&folder.join(format!("live_{name}.png"))).expect("the picture is saved");
    }

    fn press(&mut self, node: impl NodeName) {
        press(&mut self.program, node);
    }
}

/// The program in the pane shows all it was sent, and nothing moves in it.
fn is_at_rest(program: &Program<AppState>) -> bool {
    let run = program.app().live_run(page(program).folder()).expect("it runs");
    let run = run.borrow();
    run.app.guest().is_some_and(|guest| guest.picture().is_some() && guest.is_at_rest())
}

fn place_of(program: &Program<AppState>) -> Option<GuestPlace> {
    program.app().live_run(page(program).folder()).and_then(|run| run.borrow().place())
}

/// What the pane says before there is a program in it, for a look by eye:
/// `target/pictures/live_{opened,needs_rust,no_rinko,comes_back}.png`.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn pictures_of_a_first_run() {
    let place: Place = Place::new("live_first_pictures", &["notes.md"]);
    place.programs.missing.lock().unwrap().push(Needed::Rust);
    FakeRinko::for_project(&place);
    let mut drawn = Drawn { gpu: Gpu::new().expect("this test needs a GPU adapter"), program: place.start() };
    drawn.program.app_mut().look_for_needed(false);
    until(&mut drawn.program, |program| program.app().missing.rust);
    open_live(&mut drawn.program);
    drawn.save("opened", |program| live_ui(program).is_some());
    drawn.press(LIVE.run_or_stop);
    drawn.save("needs_rust", |program| live_ui(program).is_some_and(|_| now(program) == "Waiting for you to install Rust"));
    place.programs.missing.lock().unwrap().clear();
    drawn.press(LIVE.needed.check);
    drawn.save("no_rinko", |program| now(program) == "App couldn't start");
    let Drawn { gpu, mut program } = drawn;
    program.focus_lost();
    drop(program);
    Drawn { gpu, program: place.start() }.save("comes_back", |program| live_ui(program).is_some());
}

/// The question which of several programs to run, and the list of them in the
/// tools, for a look by eye: `target/pictures/live_several{,_picked,_list}.png`.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn pictures_of_several_programs() {
    let place: Place = place_with_two_programs("live_several_pictures");
    let mut drawn = Drawn { gpu: Gpu::new().expect("this test needs a GPU adapter"), program: place.start() };
    wait(&mut drawn.program, |program| line(program).is_some());
    open_live(&mut drawn.program);
    drawn.save("several", |program| live_ui(program).is_some_and(|_| programs_to_pick(program).len() == 2));
    let editor: NodeId = live(&drawn.program).rows(LIVE.programs_to_pick)[1];
    drawn.press(editor);
    drawn.save("several_picked", |program| shows(program, LIVE.program));
    drawn.press(LIVE.program);
    drawn.save("several_list", |program| shows(program, LIVE.program));
}

/// What the pane says of an app that can't run with hot reload and of one that
/// runs without, and its tools, for a look by eye:
/// `target/pictures/live_without_{failed,runs,outdated,more}.png`.
#[test]
#[ignore = "needs a GPU adapter, and the notes example built: run with --include-ignored on a machine that has both"]
fn pictures_of_a_run_without_hot_reload() {
    let place: Place = Place::new("live_without_pictures", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut drawn = Drawn { gpu: Gpu::new().expect("this test needs a GPU adapter"), program: place.start() };
    run_live(&mut drawn.program);
    rinko.say(r#"{"failed":"Run live needs TurboDot 0.7.1 or newer. This project uses 0.7.0."}"#);
    drawn.save("without_failed", |program| live_ui(program).is_some_and(|_| now(program) == "App couldn't start with hot reload"));
    std::fs::remove_file(&rinko.says).expect("it is there");
    drawn.press(LIVE.run_without);
    rinko.say(&format!("!runs {}", notes_program().display()));
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    // The notes example follows its pages' files: it says so, and the line under
    // the tools with it.
    drawn.save("without_runs", |program| now(program) == "App is running" && shows(program, LIVE.hot_reload_note) && live(program).text_of(LIVE.hot_reload_note) == Some("Hot reloading for Gogo UI only") && is_at_rest(program));
    std::fs::write(place.folder.join("src/sky.rs"), "// Four now.\n").expect("the file can be written");
    drawn.program.files_changed(&[place.folder.join("src/sky.rs")]);
    drawn.save("without_outdated", |program| shows(program, LIVE.run_again) && is_at_rest(program));
    let more: NodeId = live(&drawn.program).page.find("tools#more").expect("the pane is narrow");
    drawn.press(more);
    drawn.save("without_more", |program| shows(program, LIVE.hot_reload.root));
    // The list lies on the Toolbar's own plate: a greyed-out tool in it is drawn
    // see-through, and the hint under the list showed through it.
    let column: NodeId = live(&drawn.program).page.find("tools#tools").expect("the list's column");
    let picture: Picture = drawn.once(|program| shows(program, LIVE.hot_reload.root));
    let corner_of = |node: NodeId| {
        let rect: RectEpx = live_rect(&drawn.program, node);
        picture.at(rect.x.0 as u32 + 2, rect.y.0 as u32 + 2)
    };
    assert_eq!(corner_of(column), corner_of(LIVE.tools.node()), "the list has the Toolbar's background");
}

/// The notes example in the pane, in each state it has, for a look by eye:
/// `target/pictures/live_*.png`. A press on its button and a letter reach it,
/// and it goes to a window of its own and back.
#[test]
#[ignore = "needs a GPU adapter, and the notes example built: run with --include-ignored on a machine that has both"]
fn a_program_shows_in_the_pane_and_hears_the_mouse_and_the_keys() {
    let place: Place = Place::new("live_pictures", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut drawn = Drawn { gpu: Gpu::new().expect("this test needs a GPU adapter"), program: place.start() };
    run_live(&mut drawn.program);
    rinko.say(r#"{"step":"building the crates your app uses"}"#);
    for built in 0..120 {
        rinko.say(&serde_json::json!({ "cargo_says": format!("Compiling windows-sys-{built} v0.61.2") }).to_string());
        rinko.say(&serde_json::json!({ "builds": { "done": built + 1, "of": 287 } }).to_string());
    }
    drawn.save("building", |program| live_ui(program).is_some_and(|ui| ui.text_of(LIVE.built_count) == Some("120 of 287")));

    rinko.say(&format!("!runs {}", notes_program().display()));
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    drawn.save("running", |program| now(program) == "App is running" && is_at_rest(program));

    // The button "Add note" of the example, then letters into its new note.
    let app: RectEpx = live_rect(&drawn.program, LIVE.app);
    let press_in_app = |drawn: &mut Drawn, at: PointEpx| {
        let t: f64 = program_clock();
        drawn.program.mouse_moved(at, t, Mods::NONE);
        drawn.program.mouse_button(Buttons::PRIMARY, true, at, t, Mods::NONE);
        drawn.program.mouse_button(Buttons::PRIMARY, false, at, t + 0.05, Mods::NONE);
        drawn.once(is_at_rest)
    };
    // What a change waits for stands in the line under the tools, at its left.
    // The program stays as it is and hears the press all the same.
    rinko.say(r#"{"changes_wait":"reading your app's source"}"#);
    drawn.save("waits", |program| now(program) == "Reading your app's source. Changes will show in a moment" && is_at_rest(program));
    assert_eq!(live_rect(&drawn.program, LIVE.app), app);
    let (waits, line): (RectEpx, RectEpx) = (live_rect(&drawn.program, LIVE.waits), live_rect(&drawn.program, LIVE.info_line));
    assert!(waits.x == line.x && waits.y >= line.y && waits.bottom() <= line.bottom() && waits.bottom() <= app.y, "{waits:?} in {line:?}, over {app:?}");
    let before: Picture = drawn.once(is_at_rest);
    let pressed: Picture = press_in_app(&mut drawn, PointEpx { x: app.x + Epx(56.0), y: app.bottom() - Epx(85.0) });
    assert!(pressed != before, "the press opens a page of the program");
    rinko.say(r#"{"changes_wait":null}"#);
    drawn.once(|program| now(program) == "App is running" && is_at_rest(program));
    press_in_app(&mut drawn, PointEpx { x: app.x + Epx(200.0), y: app.y + Epx(90.0) });
    for letter in "Buy milk".chars() {
        drawn.program.key(Key::Char(letter), Mods::NONE);
    }
    let typed: Picture = drawn.once(is_at_rest);
    assert!(typed != pressed, "the letters show");
    assert_eq!(drawn.program.mouse_cursor(), MouseCursor::Text, "the program's own, over its field");
    // Nothing moves in it: Storvald draws no frame either.
    std::thread::sleep(Duration::from_millis(300));
    assert!(!drawn.program.frame(WINDOW_SIZE_EPX, 1.0 / 60.0) && is_at_rest(&drawn.program));
    drawn.save("typed", is_at_rest);

    drawn.press(LIVE.size.radios()[1]);
    rinko.say(r#"{"changed":{"functions":1,"milliseconds":12.3}}"#);
    drawn.save("phone", |program| now(program) == "App updated in 12 ms" && is_at_rest(program));
    drawn.press(LIVE.size.radios()[0]);
    rinko.say(STARTS_AGAIN);
    rinko.say(r#"{"changed":{"functions":1,"milliseconds":12.3}}"#);
    drawn.save("started_again", |program| shows(program, LIVE.why_again) && is_at_rest(program));
    rinko.say(r#"{"changed":{"functions":1,"milliseconds":12.3}}"#);
    rinko.say(r#"{"shows_at_next_start":["main"]}"#);
    drawn.save("run_again", |program| shows(program, LIVE.run_again) && is_at_rest(program));
    rinko.say(r#"{"shows_at_next_start":[]}"#);

    rinko.say(&mistake(&as_rinko_names(&place, "src/main.rs"), 2, "expected `u32`, found `&str`", true));
    drawn.save("mistakes", |program| shows(program, LIVE.held) && is_at_rest(program));
    rinko.say(r#"{"mistakes":{"is_held":false,"all":[]}}"#);
    for line in ["Loaded 3 notes", "Saved notes.json", "warning: no sound device, the program goes on without one"] {
        rinko.say(&serde_json::json!({ "printed": { "line": line, "is_error": false } }).to_string());
    }
    drawn.press(LIVE.output);
    drawn.save("output", |program| shows(program, LIVE.printed) && !shows(program, LIVE.mistakes) && is_at_rest(program));
    drawn.press(LIVE.output);

    drawn.press(LIVE.own_window);
    drawn.save("own_window", |program| place_of(program) == Some(GuestPlace::InOwnWindow) && shows(program, LIVE.note) && live(program).is_checked(LIVE.own_window) && live(program).text_of(LIVE.hot_reload_note) == Some("Own window: Hot reloading for Gogo UI and code"));
    drawn.press(LIVE.own_window);
    drawn.once(|program| place_of(program) == Some(GuestPlace::Inside) && is_at_rest(program) && !live(program).is_checked(LIVE.own_window) && !shows(program, LIVE.hot_reload_note));

    rinko.say(r#"{"ended":{"code":3}}"#);
    drawn.save("ended", |program| now(program) == "App ended with code 3");
    rinko.say(r#"{"started":{"seconds":0.5}}"#);
    rinko.say(r#"{"panicked":{"message":"index out of bounds: the len is 3 but the index is 3","file":"src/main.rs","line":2,"calls":[]}}"#);
    rinko.say(r#"{"ended":{"code":null}}"#);
    drawn.save("crashed", |program| now(program) == "App crashed" && shows(program, LIVE.mistakes));
    drawn.press(LIVE.run_or_stop);
    press_stop(&mut drawn.program);
    drawn.save("stopped", |program| now(program) == "App stopped" && matches!(place_of(program), None | Some(GuestPlace::Ended { .. })));
}

/// Where the caret is in the open file `path`. `None`: the file does not show.
fn caret_in(program: &Program<AppState>, path: &str) -> Option<SourceByte> {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path))?;
    program.child_page_ui_in(&[SHELL.content, PROJECT.open_files.at(pane).content])?.runtime.selection_start(file_page::NAMES.code)
}

/// The number of the newest question about a place or a line, and what it is.
fn last_asked(rinko: &FakeRinko) -> Option<(u32, String)> {
    let asked: serde_json::Value = rinko.heard().iter().rev().find_map(|line| serde_json::from_str::<serde_json::Value>(line).ok()?.get("ask").cloned())?;
    assert_eq!((asked["words"][0].as_str(), asked["words"][2].as_str()), (Some("at"), Some("px")));
    Some((asked["number"].as_u64()? as u32, asked["words"][1].as_str()?.to_string()))
}

/// A program that runs in the pane, with a box in it, for what is outlined over
/// it.
struct Outlined {
    rinko: FakeRinko,
    drawn: Drawn,
    /// The question answered last.
    answered: u32,
    /// How wide the program says its box is.
    width: u32,
}

impl Outlined {
    /// Frames until `is_it`. Answers each question, as the program would.
    fn once(&mut self, is_it: impl Fn(&Program<AppState>) -> bool) {
        let started: Instant = Instant::now();
        while !is_it(&self.drawn.program) {
            assert!(started.elapsed() < Duration::from_secs(30), "it never came: {:?}, {:?}", self.outline(true), last_asked(&self.rinko));
            if let Some((number, asked)) = last_asked(&self.rinko).filter(|(number, _)| *number > self.answered) {
                self.answered = number;
                let width: u32 = self.width;
                let text: String = if asked.contains(".gogo:") { format!("{asked} Button play 40,60 {width}x50 px") } else { format!("menu.gogo:5 Button play 40,60 {width}x50 px\nlook.gogo:2 Row body 40,60 {width}x50 px") };
                self.rinko.say(&serde_json::json!({ "answered": { "number": number, "text": text, "is_done": true } }).to_string());
            }
            std::thread::sleep(Duration::from_millis(5));
            frame(&mut self.drawn.program);
            self.drawn.gpu.draw_program(&mut self.drawn.program).expect("the window is drawn");
        }
    }

    /// Lets half a second pass.
    fn wait(&mut self) {
        let started: Instant = Instant::now();
        self.once(|_| started.elapsed() > Duration::from_millis(500));
    }

    fn outline(&self, is_picked: bool) -> Option<RectEpx> {
        outline(&self.drawn.program, is_picked)
    }

    /// A place in the program, from its top left corner.
    fn spot(&self, x: f32, y: f32) -> PointEpx {
        let app: RectEpx = live_rect(&self.drawn.program, LIVE.app);
        PointEpx { x: app.x + Epx(x), y: app.y + Epx(y) }
    }

    fn move_mouse(&mut self, x: f32, y: f32) {
        let at: PointEpx = self.spot(x, y);
        self.drawn.program.mouse_moved(at, program_clock(), Mods::NONE);
    }

    fn click_with_ctrl(&mut self, x: f32, y: f32) {
        let (at, t): (PointEpx, f64) = (self.spot(x, y), program_clock());
        self.drawn.program.mouse_button(Buttons::PRIMARY, true, at, t, Mods::CTRL);
        self.drawn.program.mouse_button(Buttons::PRIMARY, false, at, t + 0.05, Mods::CTRL);
    }
}

/// The outline of the box picked, or of one of the caret's line (`is_picked`),
/// and that of the box under the mouse: in the program's box.
fn outline(program: &Program<AppState>, is_picked: bool) -> Option<RectEpx> {
    live(program).marks_in(LIVE.app).find(|(_, look)| (look.thickness == Epx(3.0)) == is_picked).map(|(rect, _)| rect)
}

fn has_outline(program: &Program<AppState>) -> bool {
    live(program).marks_in(LIVE.app).next().is_some()
}

/// Pick as in a page's preview: an outline under the mouse, a click that opens
/// the box's line, a click again for the box under it, and Ctrl in place of the
/// button: at once, but after a moment for a person who just typed in the program. The program hears nothing of the mouse meanwhile. The caret's line has
/// its boxes outlined, also as the program changes its size.
#[test]
#[ignore = "needs a GPU adapter, and the notes example built: run with --include-ignored on a machine that has both"]
fn pick_opens_the_line_of_a_box() {
    const MENU: &str = "uses \"look.gogo\"\n\nView menu {\n    Column {\n        Button play\n    }\n}\n";
    let place: Place = Place::new("live_pick", &["menu.gogo", "look.gogo"]);
    std::fs::write(place.folder.join("menu.gogo"), MENU).expect("the file can be written");
    std::fs::write(place.folder.join("look.gogo"), "widget Play {\n    Row body {\n    }\n}\n").expect("the file can be written");
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut drawn = Drawn { gpu: Gpu::new().expect("this test needs a GPU adapter"), program: place.start() };
    run_live(&mut drawn.program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    drawn.once(|program| live_ui(program).is_some() && now(program) == "App is running");
    assert!(!shows(&drawn.program, LIVE.pick), "a program that has not shown itself has no boxes");
    rinko.say(&format!("!runs {}", notes_program().display()));
    drawn.once(|program| is_at_rest(program) && shows(program, LIVE.pick));

    let mut app = Outlined { rinko, drawn, answered: 0, width: 120 };
    app.drawn.press(LIVE.pick);
    app.move_mouse(50.0, 70.0);
    let button: Option<RectEpx> = Some(RectEpx { x: Epx(40.0), y: Epx(60.0), w: Epx(120.0), h: Epx(50.0) });
    app.once(|program| outline(program, false) == button);
    assert_eq!(app.outline(true), None);
    assert!(app.rinko.heard().iter().any(|line| line.contains(r#""50,70""#)), "in the program's own pixels");

    // The last picture of a program that crashed has nothing to pick, and once
    // one runs again it has: Pick stayed on, and the mouse lies still.
    app.rinko.say(r#"{"ended":{"code":null}}"#);
    app.once(|program| shows(program, LIVE.message) && !has_outline(program) && !shows(program, LIVE.picker));
    app.rinko.say(r#"{"started":{"seconds":0.1}}"#);
    app.once(|program| outline(program, false) == button);

    // Off, nothing is outlined and nothing is asked.
    app.drawn.press(LIVE.pick);
    app.once(|program| !has_outline(program) && !shows(program, LIVE.picker));
    app.wait();
    let asked: Option<(u32, String)> = last_asked(&app.rinko);
    app.move_mouse(60.0, 70.0);
    app.wait();
    assert_eq!(last_asked(&app.rinko), asked);

    // With "Debug keys" off, Ctrl is a key of the program that has the keyboard,
    // after a press in it.
    assert_eq!(live(&app.drawn.program).text_of(LIVE.debug_keys_hint), Some("Ctrl+click pick, Ctrl+P go to file"));
    app.drawn.press(LIVE.debug_keys);
    app.drawn.press(LIVE.fill);
    let at: PointEpx = app.spot(200.0, 250.0);
    tap_at(&mut app.drawn.program, at);
    assert_eq!(live(&app.drawn.program).input.focused(), Some(LIVE.app.node()));
    app.move_mouse(60.0, 70.0);
    app.drawn.program.set_mods(Mods::CTRL);
    app.wait();
    assert!(!shows(&app.drawn.program, LIVE.picker));
    app.drawn.program.set_mods(Mods::NONE);

    // On, Ctrl has Pick on though the program has the keyboard. A click opens
    // the line beside the program, with the text alone: the program is its page.
    let of_menu: Option<SourceByte> = MENU.find("Button").map(SourceByte);
    app.drawn.press(LIVE.debug_keys);
    tap_at(&mut app.drawn.program, at);
    assert_eq!(live(&app.drawn.program).input.focused(), Some(LIVE.app.node()));
    app.move_mouse(60.0, 70.0);
    app.drawn.program.set_mods(Mods::CTRL);
    app.once(|program| shows(program, LIVE.picker) && outline(program, false) == button);
    app.click_with_ctrl(60.0, 70.0);
    app.once(|program| caret_in(program, "menu.gogo") == of_menu && outline(program, true) == button);
    let menu_pane: NodeId = content(&app.drawn.program).row_for_key(PROJECT.panes, &ItemKey::from("menu.gogo")).expect("the file has a pane");
    assert!(!content(&app.drawn.program).is_checked(PROJECT.open_files.at(menu_pane).preview_toggle.node()), "\"Preview\" is not lit");
    // What a change waits for, in the line under the tools, takes nothing from it.
    app.rinko.say(r#"{"changes_wait":"reading your app's source"}"#);
    app.once(|program| shows(program, LIVE.waits) && outline(program, true).is_some());
    app.drawn.save("picked", is_at_rest);
    app.rinko.say(r#"{"changes_wait":null}"#);
    app.drawn.program.set_mods(Mods::NONE);
    app.once(|program| !has_outline(program) && !shows(program, LIVE.picker));

    // The boxes of the caret's line are outlined, in the program's new size too.
    app.drawn.program.key(Key::Down, Mods::NONE);
    app.once(|program| outline(program, true) == button);
    app.width = 90;
    app.drawn.press(LIVE.phone);
    app.once(|program| outline(program, true).is_some_and(|rect| (rect.w / rect.h - 90.0 / 50.0).abs() < 0.01));
    app.width = 120;
    app.drawn.press(LIVE.fill);
    app.once(|program| outline(program, true) == button);
    // It draws on for a moment in its new size. Then nothing is asked.
    let mut is_asked = || {
        let before: Option<(u32, String)> = last_asked(&app.rinko);
        app.wait();
        last_asked(&app.rinko) != before
    };
    assert!((0..20).any(|_| !is_asked()), "a program at rest is asked for ever");
    assert_eq!(last_asked(&app.rinko).map(|(_, asked)| asked).as_deref(), Some("menu.gogo:6"));

    // Two clicks at one place: the box there, and the one under it. Ctrl has
    // Pick on in the next frame, though the mouse lay still for a while.
    app.move_mouse(60.0, 70.0);
    app.wait();
    app.drawn.program.set_mods(Mods::CTRL);
    frame(&mut app.drawn.program);
    assert!(shows(&app.drawn.program, LIVE.picker), "at once, with the mouse at rest");
    app.click_with_ctrl(60.0, 70.0);
    app.once(|program| caret_in(program, "menu.gogo") == of_menu);
    app.click_with_ctrl(60.0, 70.0);
    app.once(|program| caret_in(program, "look.gogo") == Some(SourceByte("widget Play {\n    ".len())));
    app.drawn.program.set_mods(Mods::NONE);
    app.once(|program| !has_outline(program) && !shows(program, LIVE.picker));
    // A letter typed in the file with the mouse still over the program: Ctrl may
    // be held for Ctrl+S next, so Pick waits a moment.
    app.drawn.program.key(Key::Char(' '), Mods::NONE);
    frame(&mut app.drawn.program);
    app.drawn.program.set_mods(Mods::CTRL);
    for _ in 0..6 {
        frame(&mut app.drawn.program);
        assert!(!shows(&app.drawn.program, LIVE.picker), "Ctrl may be for Ctrl+S");
    }
    app.drawn.program.set_mods(Mods::NONE);
    frame(&mut app.drawn.program);

    // Who uses the program sees no outline.
    app.drawn.program.key(Key::Down, Mods::NONE);
    app.once(|program| outline(program, true).is_some());
    let at: PointEpx = app.spot(200.0, 250.0);
    tap_at(&mut app.drawn.program, at);
    app.once(|program| !has_outline(program));

    // A key typed in the program with the mouse lying over it: Ctrl may be held
    // for a key of the program next, so Pick waits a moment.
    app.move_mouse(200.0, 250.0);
    frame(&mut app.drawn.program);
    app.drawn.program.key(Key::Char('a'), Mods::NONE);
    frame(&mut app.drawn.program);
    app.drawn.program.set_mods(Mods::CTRL);
    for _ in 0..6 {
        frame(&mut app.drawn.program);
        assert!(!shows(&app.drawn.program, LIVE.picker), "Ctrl may be for a key");
    }
    for _ in 0..14 {
        frame(&mut app.drawn.program);
    }
    assert!(shows(&app.drawn.program, LIVE.picker), "held for a moment");
    app.drawn.program.set_mods(Mods::NONE);
}

/// An app started with "Own window" on opens in a window of its own, and the
/// switch turned off brings it into the pane.
///
/// Red when such an app shows in the pane, or stays in its window with the
/// switch off.
#[test]
#[ignore = "needs a GPU adapter, and the notes example built: run with --include-ignored on a machine that has both"]
fn an_app_started_with_own_window_on_opens_there() {
    let place: Place = Place::new("live_own_start", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut drawn = Drawn { gpu: Gpu::new().expect("this test needs a GPU adapter"), program: place.start() };
    open_live(&mut drawn.program);
    drawn.once(|program| live_ui(program).is_some_and(|_| shows(program, LIVE.how_to_run)));
    drawn.press(LIVE.own_window);
    drawn.press(LIVE.run_or_stop);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    drawn.once(|program| now(program) == "App is running");
    rinko.say(&format!("!runs {}", notes_program().display()));
    drawn.once(|program| place_of(program) == Some(GuestPlace::InOwnWindow) && shows(program, LIVE.note));
    drawn.press(LIVE.own_window);
    drawn.once(|program| place_of(program) == Some(GuestPlace::Inside) && is_at_rest(program));
}

/// The pane of a program with no window, and of one that cannot start, for a
/// look by eye.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn pictures_of_a_run_with_no_window() {
    let place: Place = Place::new("live_console_pictures", &["notes.md"]);
    let rinko: FakeRinko = FakeRinko::on(&place);
    let mut drawn = Drawn { gpu: Gpu::new().expect("this test needs a GPU adapter"), program: place.start() };
    run_live(&mut drawn.program);
    rinko.say(r#"{"started":{"seconds":2.5}}"#);
    for line in 1..60 {
        rinko.say(&serde_json::json!({ "printed": { "line": format!("Star {line}: {} light years", line * 7), "is_error": false } }).to_string());
    }
    drawn.save("console", |program| !shows(program, LIVE.room) && live(program).source_of(LIVE.printed).is_some_and(|text| text.contains("Star 59")));
    rinko.say("!fails error[E0308]: mismatched types");
    drawn.save("ended_by_itself", |program| now(program).starts_with("App ended"));
}
