//! Storvald builds itself with its own sources open as a project, and a press
//! on Update puts the new program in the running one's place
//! (docs/todo-updates.md/UP3, UP5). The build is a stand-in: it builds
//! nothing, and replaces no file of the test's. Or a new version from GitHub
//! waits, with what changed in it: the test's own releases, on this PC.

mod place;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime};

use place::releases::serve;
use place::{ChatProgram, PROJECT, Place, SHELL, TREE, content, frame, is_shown_in_tree, page, project_tab, shown_box, start_session_by, tap_at, tree_rect, tree_ui, until};
use serde_json::json;
use storvald::home_page::HomePage;
use storvald::own_build::{BuildWaits, Built};
use storvald::settings::UpdatesFrom;
use storvald::side_rows::RowKey;
use storvald::settings_page::{SETTINGS_WINDOW, SettingsPage};
use storvald::ui::{file_page, settings_page, settings_window_page, what_changed_page};
use storvald::update::{OwnProgram, Releases};
use turbodot::updates::ProgramFile;
use storvald::what_changed_page::WhatChangedPage;
use storvald::{AppState, Start};
use turbodot::gogo::input::{Key, Mods};
use turbodot::gogo::{NodeId, NodeName, PointEpx, RectEpx};
use turbodot::prelude::{Epx, ItemKey, PageUi};
use turbodot::{FilesAsk, PlatformAsk, Program, TitleBarPart, WindowId};

/// Nodes of the settings page, and of the page of what changed.
const SETTINGS: settings_page::Names = settings_page::NAMES;
const FILE: file_page::Names = file_page::NAMES;
const CHANGED: what_changed_page::Names = what_changed_page::NAMES;

/// A build waits for the same as Storvald's own, but shorter.
const WAITS: BuildWaits = BuildWaits { quiet: Duration::from_millis(200), look_every: Duration::from_millis(100) };

/// Longer than the sources stay as they are before a build.
const LONGER_THAN_QUIET: Duration = Duration::from_millis(700);

/// Storvald's build, as a test says it goes.
#[derive(Default)]
struct StandInBuild {
    /// The folders it built, in their order.
    built: Mutex<Vec<PathBuf>>,
    /// Why the next build fails. Empty: it gives a program, with two files
    /// changed.
    fails: Mutex<String>,
    /// How much longer than 0.3 s a build takes, unless it is stopped.
    takes: Mutex<Duration>,
    /// How many were.
    stopped: AtomicUsize,
    /// What the sources were built from before; `None`: they never were.
    sources: Mutex<Option<Vec<PathBuf>>>,
    swapped: AtomicUsize,
    went_back: AtomicUsize,
}

impl OwnProgram for StandInBuild {
    fn build(&self, folder: &Path, is_stopped: &dyn Fn() -> bool) -> Result<Built, String> {
        self.built.lock().unwrap().push(folder.to_path_buf());
        // Long enough for the title bar to say it builds.
        let takes: Duration = Duration::from_millis(300) + *self.takes.lock().unwrap();
        let began: Instant = Instant::now();
        while began.elapsed() < takes {
            if is_stopped() {
                self.stopped.fetch_add(1, Ordering::Relaxed);
                return Err("stopped".to_string());
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        let fails: String = self.fails.lock().unwrap().clone();
        if !fails.is_empty() {
            return Err(fails);
        }
        let sources: Vec<PathBuf> = ["lib.rs", "main.rs", "call.rs"].iter().map(|name| folder.join("crates/storvald/src").join(name)).collect();
        for file in &sources[..2] {
            std::fs::write(file, "fn main() {}").expect("a source can be written");
        }
        Ok(Built { program: folder.join("target/release-incremental/storvald.exe"), sources })
    }

    fn sources(&self, _folder: &Path) -> Option<Vec<PathBuf>> {
        self.sources.lock().unwrap().clone()
    }

    fn built_at(&self) -> Option<SystemTime> {
        Some(SystemTime::now() - Duration::from_secs(60))
    }

    fn waits(&self) -> BuildWaits {
        WAITS
    }
}

impl ProgramFile for StandInBuild {
    fn prepare(&self, _program: &Path) -> Result<(), String> {
        Ok(())
    }

    fn swap_in(&self) -> Result<(), String> {
        self.swapped.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }

    fn has_version_before(&self) -> bool {
        true
    }

    fn go_back(&self) -> Result<(), String> {
        self.went_back.fetch_add(1, Ordering::Relaxed);
        Ok(())
    }
}

/// A place whose project is Storvald's own sources, with `build` as the
/// build.
fn sources(name: &str, build: &Arc<StandInBuild>) -> Place {
    let mut place: Place = Place::new(name, &[]);
    std::fs::create_dir_all(place.folder.join("crates/storvald/src")).expect("the crate's folder can be made");
    std::fs::write(place.folder.join("crates/storvald/Cargo.toml"), "[package]\nname = \"storvald\"\n").expect("the manifest can be written");
    place.own_program = Some(build.clone());
    place
}

/// Has `program` find Storvald's own sources among its open projects, as the
/// window does once it shows (`WindowHooks`).
fn find_sources(program: &mut Program<AppState>) {
    program.app_mut().look_for_own_sources();
    until(program, |program| program.app().own_sources.is_some());
    frame(program);
}

/// `sources`, open in Storvald and found there. A program a person built, as a
/// test is, builds itself with nothing picked.
fn sources_open(name: &str, build: &Arc<StandInBuild>) -> (Place, Program<AppState>) {
    let place: Place = sources(name, build);
    let mut program: Program<AppState> = place.start();
    find_sources(&mut program);
    (place, program)
}

/// Whether `node` of the window's page shows.
fn shows(program: &Program<AppState>, node: NodeId) -> bool {
    program.ui().layout().expect("laid out").rect(node).h > Epx::ZERO
}

fn text(program: &Program<AppState>, node: NodeId) -> String {
    let window: &PageUi = program.ui();
    window.text_of(node).unwrap_or_default().to_string()
}

/// The line of the open file at `path` that its caret is on, when its page has a
/// caret.
fn caret_line_in(program: &Program<AppState>, path: &str) -> Option<String> {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path))?;
    let file: &PageUi = program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(pane).content])?;
    let (before, after): (&str, &str) = file.runtime.source_of(FILE.code)?.split_at(file.runtime.selection_start(FILE.code)?.0);
    Some(format!("{}{}", before.rsplit('\n').next()?, after.lines().next()?))
}

/// The text of the open file at `path`. `None`: it has no page yet.
fn text_in(program: &Program<AppState>, path: &str) -> Option<String> {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path))?;
    let file: &PageUi = program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(pane).content])?;
    Some(file.source_of(FILE.code)?.to_string())
}

fn press(program: &mut Program<AppState>, node: impl NodeName) {
    let at: PointEpx = program.ui().layout().expect("laid out").rect(node).center();
    tap_at(program, at);
}

/// Frames until no page slides any more.
fn let_the_slides_end(program: &mut Program<AppState>) {
    for _ in 0..60 {
        frame(program);
    }
    assert!(!program.is_page_arriving_or_leaving());
}

fn asks(program: &mut Program<AppState>) -> Vec<PlatformAsk> {
    std::iter::from_fn(|| program.take_platform_ask()).collect()
}

/// A change to the sources is built, and the title bar says so; the new
/// program waits with an Update button that says what it brings. A press
/// closes the window as its X does, once the new program is in place.
///
/// Red when a change shows no Update, a press on it moves the window, or the
/// window closes before the new program is in place.
#[test]
fn a_change_to_storvalds_sources_is_built_and_waits_for_update() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let (place, mut program) = sources_open("own_build", &build);
    assert_eq!(step(&program), "", "nothing was built before, so the first look builds nothing");
    let says_local = |program: &Program<AppState>| shows(program, SHELL.local_build) && text(program, SHELL.local_build) == "Local build: Moon Lander" && shows(program, SHELL.auto_build_row);
    assert!(says_local(&program));
    assert!(is_auto(&program));
    // None of these is in the program, but for the page, which shows as it is
    // saved.
    program.files_changed(&["docs/notes.md", "crates/storvald/tests/home.rs", "crates/storvald/examples/a.rs", "crates/storvald/ui", "crates/storvald/ui/home_page.gogo"].map(|file| place.folder.join(file)));
    std::thread::sleep(LONGER_THAN_QUIET);
    frame(&mut program);
    assert!(build.built.lock().unwrap().is_empty() && step(&program).is_empty(), "a change to the docs, a test or a page builds nothing");
    program.files_changed(&[place.folder.join("crates/storvald/src/lib.rs")]);
    until(&mut program, |program| step(program) == "Building…");
    assert!(says_local(&program), "whatever else shows");
    until(&mut program, |program| shows(program, SHELL.update));
    assert_eq!(*build.built.lock().unwrap(), std::slice::from_ref(&place.folder), "one build");
    assert_eq!(text(&program, SHELL.update), "Update: 2 changes built");
    assert_eq!(step(&program), "Update: 2 changes built", "that alone");
    assert!(says_local(&program));
    let update: PointEpx = program.ui().layout().expect("laid out").rect(SHELL.update).center();
    assert_eq!(program.title_bar_part_at(update), None, "a press on it is the page's, not the window's");

    press(&mut program, SHELL.update);
    assert_eq!(asks(&mut program), [PlatformAsk::AskToCloseWindow]);
    assert!(program.may_close(), "nothing is at work");
    assert_eq!(build.swapped.load(Ordering::Relaxed), 1, "the new program is in place before the window closes");
    assert!(turbodot::updates::is_restart_asked(), "and starts once it has closed");
}

/// What the title bar shows of a new version: one thing, or nothing (`""`).
fn step(program: &Program<AppState>) -> String {
    let shown: Vec<String> = [SHELL.building, SHELL.build_error, SHELL.build, SHELL.update].into_iter().filter(|node| shows(program, *node)).map(|node| text(program, node)).collect();
    assert!(shown.len() <= 1, "one thing at a time: {shown:?}");
    shown.into_iter().next().unwrap_or_default()
}

/// The side the "Auto-build" switch stands on, or slides to.
fn is_auto(program: &Program<AppState>) -> bool {
    program.ui().is_checked(SHELL.auto_build.root)
}

/// Changes `names` in the crate's `src` folder, and has the window hear it.
fn change(program: &mut Program<AppState>, place: &Place, names: &[&str]) {
    let files: Vec<PathBuf> = names.iter().map(|name| place.folder.join("crates/storvald/src").join(name)).collect();
    for file in &files {
        std::fs::write(file, "fn main() { }").expect("a source can be written");
    }
    program.files_changed(&files);
}

/// With "Auto-build" off a change waits for a press on Build, which counts
/// the files; the next start has it off too. On again, what waits is built.
///
/// Red when Storvald builds beside work the person turned it off for, or
/// forgets a change.
#[test]
fn with_auto_build_off_a_press_builds() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let (place, mut program) = sources_open("auto_off", &build);
    press(&mut program, SHELL.auto_build.root);
    assert!(!is_auto(&program));
    assert_eq!(step(&program), "", "nothing changed");
    change(&mut program, &place, &["lib.rs"]);
    until(&mut program, |program| step(program) == "Build 1 change");
    change(&mut program, &place, &["lib.rs", "call.rs"]);
    until(&mut program, |program| step(program) == "Build 2 changes");
    std::thread::sleep(LONGER_THAN_QUIET);
    frame(&mut program);
    assert!(build.built.lock().unwrap().is_empty(), "it waits for the press");
    assert_eq!(step(&program), "Build 2 changes");
    press(&mut program, SHELL.build);
    until(&mut program, |program| step(program) == "Building…");
    until(&mut program, |program| step(program) == "Update: 3 changes built");
    assert_eq!(build.built.lock().unwrap().len(), 1);

    // The next change comes before the version that waits; a build of it that
    // fails says so, until the change that fixes it.
    *build.fails.lock().unwrap() = "lib.rs:3:5: error[E0425]".to_string();
    change(&mut program, &place, &["main.rs"]);
    until(&mut program, |program| step(program) == "Build 1 change");
    press(&mut program, SHELL.build);
    until(&mut program, |program| step(program) == "Build error");
    change(&mut program, &place, &["main.rs"]);
    until(&mut program, |program| step(program) == "Build 1 change");
    build.fails.lock().unwrap().clear();
    drop(program);

    // What changed while Storvald was closed waits too.
    *build.sources.lock().unwrap() = Some(["lib.rs", "main.rs"].map(|name| place.folder.join("crates/storvald/src").join(name)).to_vec());
    let mut program: Program<AppState> = place.start();
    find_sources(&mut program);
    program.files_changed(std::slice::from_ref(&place.folder));
    until(&mut program, |program| step(program) == "Build 2 changes");
    assert!(!is_auto(&program), "as it was left");
    press(&mut program, SHELL.auto_build.root);
    assert!(is_auto(&program));
    until(&mut program, |program| step(program) == "Update: 3 changes built");
}

/// Turned off while it builds, the build ends at once, and its changes wait
/// for a press.
///
/// Red when the person waits out the build that is in their way.
#[test]
fn turning_auto_build_off_ends_the_build() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    *build.takes.lock().unwrap() = Duration::from_secs(60);
    let (place, mut program) = sources_open("auto_ends", &build);
    change(&mut program, &place, &["lib.rs", "main.rs"]);
    until(&mut program, |_| build.built.lock().unwrap().len() == 1);
    assert_eq!(step(&program), "Building…");
    press(&mut program, SHELL.auto_build.root);
    until(&mut program, |program| step(program) == "Build 2 changes");
    assert_eq!(build.stopped.load(Ordering::Relaxed), 1);
    *build.takes.lock().unwrap() = Duration::ZERO;
    press(&mut program, SHELL.build);
    until(&mut program, |program| shows(program, SHELL.update));
}

/// While Claude is in the middle of its turn in the sources, their build
/// waits for its end, and the title bar says so. Who can't wait turns
/// "Auto-build" off and presses Build.
///
/// Red when Storvald builds beside Claude's own tests, or offers a press where
/// there is nothing to press.
#[test]
fn a_build_waits_for_the_end_of_claudes_turn() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let (place, mut program) = sources_open("waits_for_claude", &build);
    let deep: PathBuf = place.folder.join("crates");
    place.programs.set_live(&[(7, "a", Some("Boss fight"), "busy", &deep)]);
    change(&mut program, &place, &["lib.rs"]);
    until(&mut program, |program| step(program) == "Building (waiting for Claude)…");
    assert!(build.built.lock().unwrap().is_empty());
    press(&mut program, SHELL.auto_build.root);
    until(&mut program, |program| step(program) == "Build 1 change");
    press(&mut program, SHELL.build);
    until(&mut program, |program| step(program) == "Building…");
    until(&mut program, |program| shows(program, SHELL.update));
    press(&mut program, SHELL.auto_build.root);

    change(&mut program, &place, &["call.rs"]);
    until(&mut program, |program| step(program) == "Building (waiting for Claude)…");
    assert_eq!(build.built.lock().unwrap().len(), 1);
    place.programs.set_live(&[(7, "a", Some("Boss fight"), "idle", &deep)]);
    until(&mut program, |_| build.built.lock().unwrap().len() == 2);
}

/// A build that started by itself ends as a session starts to work on the
/// sources, and starts again once that is done. One the person pressed for goes
/// on.
///
/// Red when "Auto-build" builds beside a session's own builds and tests.
#[test]
fn a_build_that_runs_gives_way_to_claude() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    *build.takes.lock().unwrap() = Duration::from_secs(60);
    let (place, mut program) = sources_open("gives_way", &build);
    let claude = |status: &str| place.programs.set_live(&[(7, "a", Some("Boss fight"), status, &place.folder)]);
    change(&mut program, &place, &["lib.rs"]);
    until(&mut program, |program| step(program) == "Building…" && build.built.lock().unwrap().len() == 1);
    claude("busy");
    until(&mut program, |program| step(program) == "Building (waiting for Claude)…");
    assert_eq!(build.stopped.load(Ordering::Relaxed), 1);
    *build.takes.lock().unwrap() = Duration::ZERO;
    claude("idle");
    until(&mut program, |program| shows(program, SHELL.update));
    assert_eq!(build.built.lock().unwrap().len(), 2);

    press(&mut program, SHELL.auto_build.root);
    change(&mut program, &place, &["call.rs"]);
    until(&mut program, |program| step(program) == "Build 1 change");
    // Longer than a few looks at the sessions.
    *build.takes.lock().unwrap() = WAITS.look_every * 5;
    press(&mut program, SHELL.build);
    until(&mut program, |_| build.built.lock().unwrap().len() == 3);
    claude("busy");
    until(&mut program, |program| shows(program, SHELL.update));
    assert_eq!(build.stopped.load(Ordering::Relaxed), 1);
}

/// A chat that waits for the person's answer is in the middle of its turn: a
/// build waits for its end too, though Claude Code lists the chat as at rest.
///
/// Red when Storvald builds half a change while the person reads a question.
#[test]
fn a_build_waits_for_a_chat_that_asks() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let (place, mut program) = sources_open("waits_for_chat", &build);
    start_session_by(&mut program, &RowKey::NewSession);
    until(&mut program, |program| program.app().chats.first().is_some_and(|chat| chat.is_running()));
    let claude: ChatProgram = place.programs.chat(0);
    let chat = program.app().chats[0].clone();
    chat.say("Work");
    claude.say(json!({ "type": "control_request", "request_id": "r", "request": { "subtype": "can_use_tool", "tool_name": "Bash", "input": { "command": "cargo run" } } }));
    until(&mut program, |_| chat.status() == Some("asks"));
    change(&mut program, &place, &["lib.rs"]);
    until(&mut program, |program| step(program) == "Building (waiting for Claude)…");
    std::thread::sleep(WAITS.look_every * 3);
    frame(&mut program);
    assert!(build.built.lock().unwrap().is_empty());
    claude.say(json!({ "type": "result", "subtype": "success", "is_error": false }));
    until(&mut program, |program| shows(program, SHELL.update));
}

/// A build that fails says so, and a press shows its errors in a terminal of
/// the project, with the build's words.
#[test]
fn a_failed_build_opens_in_a_terminal() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    *build.fails.lock().unwrap() = "lib.rs:3:5: error[E0425]".to_string();
    let (place, mut program) = sources_open("own_build_failed", &build);
    program.files_changed(&[place.folder.join("crates/storvald/src/lib.rs")]);
    until(&mut program, |program| step(program) == "Build error");
    press(&mut program, SHELL.build_error);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    let args: Vec<String> = place.programs.console(0).start.args;
    assert_eq!(args, ["build", "--profile", "release-incremental", "-p", "storvald", "--target-dir", "target"]);
}

/// A project with Storvald's own page files in it, and their folder.
fn with_page_files(name: &str) -> (Place, PathBuf) {
    let place: Place = Place::new(name, &[]);
    let pages: PathBuf = place.folder.join(storvald::own_build::PAGE_FILES);
    std::fs::create_dir_all(&pages).expect("the pages' folder can be made");
    std::fs::create_dir_all(place.folder.join("crates/storvald/src")).expect("the crate's folder can be made");
    std::fs::write(place.folder.join("crates/storvald/Cargo.toml"), "[package]\nname = \"storvald\"\n").expect("the manifest can be written");
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/ui")).expect("Storvald's pages") {
        let path: PathBuf = entry.expect("a file").path();
        if path.extension().is_some_and(|extension| extension == "gogo") {
            std::fs::copy(&path, pages.join(path.file_name().expect("a name"))).expect("a page file is copied");
        }
    }
    (place, pages)
}

/// A window older than the Rust code of its sources shows its own pages: the
/// files there go with the new code. It says that it is in local mode, and
/// builds; a page saved from then on shows.
///
/// Red when such a window loses the boxes the new code does without: "Local
/// build" showed for a moment at the start, then nothing.
#[test]
fn a_window_older_than_its_sources_keeps_its_own_pages() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let (mut place, pages): (Place, PathBuf) = with_page_files("own_older");
    let source: PathBuf = place.folder.join("crates/storvald/src/lib.rs");
    std::fs::create_dir_all(source.parent().expect("a folder")).expect("it can be made");
    std::fs::write(&source, "fn main() {}").expect("a source can be written");
    *build.sources.lock().unwrap() = Some(vec![source]);
    let shell: PathBuf = pages.join("shell_page.gogo");
    let as_built: String = std::fs::read_to_string(&shell).expect("the window's page");
    let line: &str = as_built.lines().find(|line| line.contains("Label localBuild ")).expect("the label");
    std::fs::write(&shell, as_built.replace(line, "")).expect("the new code has no such label");
    place.own_program = Some(build.clone());
    let mut program: Program<AppState> = place.start();
    find_sources(&mut program);
    program.files_changed(std::slice::from_ref(&place.folder));
    until(&mut program, |program| shows(program, SHELL.building));
    until(&mut program, |program| shows(program, SHELL.update));
    assert_eq!((shows(&program, SHELL.local_build), text(&program, SHELL.local_build).as_str()), (true, "Local build: Moon Lander"));

    // Saved while the window is open: what the person works on now.
    std::fs::write(&shell, as_built.replace("text=\"Keep open\"", "text=\"Saved now\"")).expect("a save");
    program.files_changed(std::slice::from_ref(&shell));
    until(&mut program, |program| text(program, SHELL.keep_open) == "Saved now");
}

/// With Storvald's sources open, the window shows its page files as they
/// are there, and each save of one at once, before any build: in a release
/// build too, which followed no page file at its start.
///
/// A box the build does not have shows as well; a file with a mistake is a
/// build error, and one whose change needs a build is built.
///
/// Red when the window keeps the pages it was built with, or says nothing of
/// a save it does not show.
#[test]
fn storvalds_page_files_show_as_saved_once_its_sources_are_open() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let (mut place, pages): (Place, PathBuf) = with_page_files("own_pages");
    let shell: PathBuf = pages.join("shell_page.gogo");
    let as_built: String = std::fs::read_to_string(&shell).expect("the window's page");
    assert!(as_built.contains("text=\"Keep open\""), "the test changes this text");
    std::fs::write(&shell, as_built.replace("text=\"Keep open\"", "text=\"Changed before\"")).expect("a change");
    place.own_program = Some(build.clone());
    let mut program: Program<AppState> = place.start();
    frame(&mut program);
    assert_eq!(text(&program, SHELL.keep_open), "Keep open", "no page file is read before the sources are open");

    find_sources(&mut program);
    until(&mut program, |program| text(program, SHELL.keep_open) == "Changed before");
    std::fs::write(&shell, as_built.replace("text=\"Keep open\"", "text=\"Saved after\"")).expect("a save");
    until(&mut program, |program| text(program, SHELL.keep_open) == "Saved after");

    // A box that no build has shows too, and every box the code knows goes on.
    let label: &str = "                Label building text=";
    assert!(as_built.contains(label));
    std::fs::write(&shell, as_built.replace(label, &format!("                Label added text=\"Added\"\n{label}"))).expect("a save");
    until(&mut program, |program| program.ui().page.find("added").is_some());
    frame(&mut program);
    let added: NodeId = program.ui().page.find("added").expect("the new box");
    assert!(shows(&program, added) && step(&program).is_empty());
    assert_eq!(text(&program, SHELL.keep_open), "Keep open");

    // A mistake is an error of the build: a press opens the file at its line.
    std::fs::write(&shell, as_built.replace(label, "                Label building texxt=")).expect("a save");
    until(&mut program, |program| step(program) == "Build error");
    assert!(shows(&program, added), "the window as it was before");
    press(&mut program, SHELL.build_error);
    let path: String = format!("{}/shell_page.gogo", storvald::own_build::PAGE_FILES);
    until(&mut program, |program| page(program).open_files().contains(&path));
    until(&mut program, |program| caret_line_in(program, &path).is_some_and(|text| text.contains("texxt=")));

    // A change the window shows only once it is built, is: a box the code
    // holds, a new text key.
    let built = || build.built.lock().unwrap().len();
    assert_eq!(built(), 0, "no page the window shows is built");
    std::fs::write(&shell, as_built.replace("ChildPage content", "ChildPage another")).expect("a save");
    until(&mut program, |program| step(program).starts_with("Update"));
    assert_eq!(built(), 1);
    std::fs::write(&shell, as_built.replace("text=\"Keep open\"", "text=\"Keep open\"/brandNew")).expect("a save");
    until(&mut program, |_| built() == 2);
    std::fs::write(&shell, &as_built).expect("a save");
    until(&mut program, |program| program.ui().page.find("added").is_none());
}

/// A page file that this program calls a mistake is a change to build, and
/// no build error, once gogo's own sources changed since the program was
/// built: the word may be one the new gogo knows, and the build says so.
///
/// Red when "Build error" stays in the title bar over a page file with no
/// mistake, as after `on:drag_out=` came to gogo and to Storvald's first page
/// at once: no later change took it away, and a press on it built nothing.
#[test]
fn a_page_file_a_newer_gogo_may_know_is_built() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let (mut place, pages): (Place, PathBuf) = with_page_files("own_newer_gogo");
    let shell: PathBuf = pages.join("shell_page.gogo");
    let as_built: String = std::fs::read_to_string(&shell).expect("the window's page");
    let label: &str = "                Label building text=";
    assert!(as_built.contains(label), "the test changes this line");
    place.own_program = Some(build.clone());
    let mut program: Program<AppState> = place.start();
    find_sources(&mut program);
    let built = || build.built.lock().unwrap().len();

    // With the gogo the program was built with, its word on the file counts.
    std::fs::write(&shell, as_built.replace(label, "                Label building texxt=")).expect("a save");
    until(&mut program, |program| step(program) == "Build error");
    assert_eq!(built(), 0);

    // gogo's own sources change: the file is the build's to judge.
    let gogo: PathBuf = place.folder.join("crates/gogo-ui/src/compile.rs");
    std::fs::create_dir_all(gogo.parent().expect("a folder")).expect("gogo's folder can be made");
    std::fs::write(&gogo, "// a new word").expect("a source can be written");
    program.files_changed(std::slice::from_ref(&gogo));
    until(&mut program, |program| step(program).starts_with("Update"));
    assert_eq!(built(), 1);

    // And so is the next one this program cannot read.
    std::fs::write(&shell, as_built.replace(label, "                Label building texxxt=")).expect("a save");
    until(&mut program, |_| built() == 2);
    until(&mut program, |program| step(program).starts_with("Update"));
}

/// What an open file shows and where it is scrolled to stay when a page file is
/// saved: in the file that shows, and in one behind another tab.
///
/// Red when a look in `look.gogo`, which every page uses, empties the files.
#[test]
fn open_files_keep_their_text_as_a_page_file_is_saved() {
    let (mut place, pages): (Place, PathBuf) = with_page_files("own_texts");
    place.own_program = Some(Arc::new(StandInBuild::default()));
    std::fs::create_dir_all(&place.data).expect("the folder can be made");
    let files: [(&str, &str); 3] = [("first.txt", "one"), ("second.rs", "fn two() {}"), ("third.toml", "[three]")];
    for (file, line) in files {
        std::fs::write(place.folder.join(file), format!("{line}\n").repeat(200)).expect("the file can be written");
    }
    let tabs: String = format!(r#"{{"picked":{0:?},"projects":[{{"folder":{0:?},"open_files":["first.txt","second.rs","third.toml"]}}]}}"#, place.folder.display().to_string());
    std::fs::write(place.data.join("tabs.json"), tabs).expect("the file can be written");
    let mut program: Program<AppState> = place.start();
    find_sources(&mut program);
    for (file, line) in files {
        assert!(program.with_child_page(shown_box(&program), |page: &mut storvald::project_page::ProjectPage, host| page.go_to(host, file.to_string(), None)));
        until(&mut program, |program| text_in(program, file).is_some_and(|text| text.starts_with(line)));
    }
    let look: PathBuf = pages.join("look.gogo");
    let as_built: String = std::fs::read_to_string(&look).expect("the look");
    std::fs::write(&look, format!("{as_built}\n$added = #FF7B72\n")).expect("a save");
    let shell: PathBuf = pages.join("shell_page.gogo");
    let as_built: String = std::fs::read_to_string(&shell).expect("the window's page");
    std::fs::write(&shell, as_built.replace("text=\"Keep open\"", "text=\"Saved now\"")).expect("a save");
    until(&mut program, |program| text(program, SHELL.keep_open) == "Saved now");
    frame(&mut program);
    for (file, line) in files {
        assert_eq!(text_in(&program, file), Some(format!("{line}\n").repeat(200)), "{file}");
    }
}

/// Storvald's sources, open while updates come from another place, are not
/// built, and their project says how to change that: its link opens Settings,
/// which says so too. With "Local build" picked there, a change is built; with
/// "Off" picked nothing waits any more; and with the project closed nothing is
/// built.
///
/// Red when a person who opens the sources to change Storvald never learns
/// how to run the change, or Storvald builds itself unasked.
#[test]
fn a_local_build_is_picked_in_settings() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let place: Place = sources("own_build_picked", &build);
    std::fs::write(place.data.join("settings.json"), r#"{"updates":"stable"}"#).expect("the settings can be written");
    let mut program: Program<AppState> = place.start();
    assert!(!is_shown_in_tree(&program, TREE.own_sources), "before the sources are known");
    find_sources(&mut program);
    assert!(is_shown_in_tree(&program, TREE.own_sources), "Storvald's sources, not built");
    assert!(program.app().own_build.is_none() && !shows(&program, SHELL.auto_build_row));

    let note: RectEpx = tree_rect(&program, TREE.own_sources);
    let link = tree_ui(&program).kept.frame().look().tap_places.iter().find(|place| place.label == TREE.own_sources && place.tap.is_some()).expect("the link's words show").rect;
    tap_at(&mut program, PointEpx { x: note.x + link.x + link.w / 2.0, y: note.y + link.y + link.h / 2.0 });
    let_the_slides_end(&mut program);
    let settings: WindowId = program.window_named(&SETTINGS_WINDOW).expect("the link opens Settings, in its window");
    program.in_window(settings, |program| {
        let_the_slides_end(program);
        // Settings shows under the window's title bar.
        fn settings_ui(program: &Program<AppState>) -> &PageUi {
            program.child_page_ui(settings_window_page::NAMES.content).expect("a page under the title bar")
        }
        assert!(program.child_page::<SettingsPage>(settings_window_page::NAMES.content).is_some());
        let rect_here = |program: &Program<AppState>, node: NodeId| -> RectEpx { settings_ui(program).layout().expect("laid out").rect(node) };
        assert!(rect_here(program, SETTINGS.sources_open).h > Epx::ZERO, "which says that they are open, and not built");
        for row in [SETTINGS.updates.node(), SETTINGS.local_build] {
            let at: PointEpx = rect_here(program, row).center();
            tap_at(program, at);
        }
        assert_eq!(program.app().settings.updates, Some(UpdatesFrom::LocalBuild));
        assert_eq!(rect_here(program, SETTINGS.sources_open).h, Epx::ZERO);
        assert_eq!(settings_ui(program).text_of(SETTINGS.updates_about), Some("Build Storvald from the project Moon Lander"));
    });

    // The project's page was in view all the while, and has heard.
    let_the_slides_end(&mut program);
    assert!(!is_shown_in_tree(&program, TREE.own_sources), "nothing more to say");
    assert!(shows(&program, SHELL.auto_build_row));
    program.files_changed(&[place.folder.join("crates/storvald/src/lib.rs")]);
    until(&mut program, |program| shows(program, SHELL.update));

    program.app_mut().set_updates_from(UpdatesFrom::Off).expect("the settings can be written");
    frame(&mut program);
    assert!(program.app().own_build.is_none());
    assert!(step(&program).is_empty() && !shows(&program, SHELL.auto_build_row) && !shows(&program, SHELL.local_build), "nothing waits");

    program.app_mut().set_updates_from(UpdatesFrom::LocalBuild).expect("the settings can be written");
    frame(&mut program);
    assert!(shows(&program, SHELL.auto_build_row));
    program.app_mut().close_project(&place.folder);
    frame(&mut program);
    assert!(program.app().own_build.is_none() && !shows(&program, SHELL.auto_build_row), "no sources are open");
}

/// Storvald opened on Home, its own sources in a tab beside it that nobody
/// picks: a change to them is built all the same, and Update waits on Home.
///
/// Red when a person has to visit the sources' tab first.
#[test]
fn the_sources_are_followed_from_home() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let place: Place = sources("own_build_home", &build);
    std::fs::write(place.data.join("tabs.json"), format!(r#"{{"picked":null,"projects":[{{"folder":{:?}}}]}}"#, place.folder.display().to_string())).expect("the file can be written");
    let mut program: Program<AppState> = place.window();
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some());
    assert_eq!(program.take_files_ask(), None, "a start reads and watches nothing");
    find_sources(&mut program);
    assert_eq!(program.take_files_ask(), Some(FilesAsk::Watch(place.folder.clone())));
    assert!(shows(&program, SHELL.auto_build_row));
    program.files_changed(&[place.folder.join("crates/storvald/src/lib.rs")]);
    until(&mut program, |program| shows(program, SHELL.update));
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some());

    // Pressed to the front, then closed by its key: nothing follows them more.
    let tab: NodeId = project_tab(&program, 0);
    press(&mut program, tab);
    program.key(Key::Char('w'), Mods::CTRL);
    frame(&mut program);
    assert!(program.app().own_build.is_none() && !shows(&program, SHELL.update));
    let asks: Vec<FilesAsk> = std::iter::from_fn(|| program.take_files_ask()).collect();
    assert!(asks.contains(&FilesAsk::StopWatching(place.folder.clone())), "{asks:?}");
}

/// Serves the release `pre-release` on this PC, as GitHub serves it: the test's own
/// list, signed with Storvald's key, a program and a changelog.
fn served_releases() -> Releases {
    let address: String = serve(|path| {
        let name: &str = path.strip_prefix("/nokola/storvald/releases/download/pre-release/")?;
        std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/updates").join(name)).ok()
    });
    Releases { repository: format!("{address}/nokola/storvald"), ..Releases::of_storvald() }
}

/// With "Pre-release" picked, a new version from GitHub waits with two
/// buttons: Update, and What changed, which opens its changelog under the
/// title bar. The tabs and the window's buttons stay in reach there; Back and
/// Esc return to the tab's page. With "Off" picked both buttons are gone.
///
/// Red when a pick waits for the next look, the changes start at another
/// version, or a person cannot get back from them.
#[test]
fn a_new_version_says_what_changed() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let mut place: Place = Place::new("what_changed", &[]);
    place.own_program = Some(build.clone());
    place.releases = Some(served_releases());
    // A look of a minute ago: the next is hours away, but for a pick.
    let now: u64 = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).expect("a time").as_secs();
    std::fs::write(place.data.join("updates.json"), format!(r#"{{"at":{}}}"#, now - 60)).expect("the file can be written");
    let mut program: Program<AppState> = place.start();
    program.app_mut().look_for_updates(false);
    assert!(program.app().update_check.is_none(), "a program a person built looks nowhere until told");

    program.app_mut().set_updates_from(UpdatesFrom::PreRelease).expect("the settings can be written");
    until(&mut program, |program| shows(program, SHELL.update));
    assert!(shows(&program, SHELL.what_changed));
    assert_eq!(text(&program, SHELL.update), "Update");

    for is_by_button in [true, false] {
        // A second press finds it open: one Back is enough.
        for _ in 0..2 {
            press(&mut program, SHELL.what_changed);
            let_the_slides_end(&mut program);
        }
        assert!(program.child_page::<WhatChangedPage>(shown_box(&program)).is_some());
        let changes: &str = content(&program).source_of(CHANGED.changes).expect("the changes");
        assert!(changes.starts_with("## 0.6.0") && changes.contains("Updates in place") && changes.contains("0.5.0") && !changes.contains("0.7.0"), "{changes}");
        let maximize: PointEpx = program.ui().layout().expect("laid out").rect(SHELL.window_buttons.maximize).center();
        assert_eq!(program.title_bar_part_at(maximize), Some(TitleBarPart::Maximize), "the window's buttons stay in reach");
        if is_by_button {
            let back: PointEpx = content(&program).layout().expect("laid out").rect(CHANGED.back_button).center();
            tap_at(&mut program, back);
        } else {
            assert!(program.back());
        }
        frame(&mut program);
        assert_eq!(page(&program).folder(), place.folder, "the tab's page");
    }

    program.app_mut().set_updates_from(UpdatesFrom::Off).expect("the settings can be written");
    frame(&mut program);
    assert!(!shows(&program, SHELL.update) && !shows(&program, SHELL.what_changed) && program.app().update_check.is_none());
}

/// A project that is not Storvald's sources builds nothing.
#[test]
fn another_project_builds_nothing() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let mut place: Place = Place::new("own_build_other", &[]);
    place.own_program = Some(build.clone());
    let mut program: Program<AppState> = place.start();
    program.app_mut().look_for_own_sources();
    program.files_changed(std::slice::from_ref(&place.folder));
    program.files_changed(&[place.folder.join("crates/storvald/src/lib.rs")]);
    for _ in 0..30 {
        frame(&mut program);
    }
    assert!(program.app().own_build.is_none() && build.built.lock().unwrap().is_empty());
}

/// With a version kept by the last update, Settings has "Go back to the
/// version before": a press puts it in place and closes the window, which the
/// version before opens again.
#[test]
fn settings_go_back_to_the_version_before() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let start: Start = Start { own_program: Some(build.clone()), ..Start::default() };
    let mut program: Program<AppState> = storvald::program_on(SettingsPage::default(), start).expect("the pages can be shown");
    for _ in 0..60 {
        frame(&mut program);
    }
    let at: PointEpx = program.ui().layout().expect("laid out").rect(SETTINGS.go_back).center();
    tap_at(&mut program, at);
    assert_eq!(build.went_back.load(Ordering::Relaxed), 1);
    assert_eq!(asks(&mut program), [PlatformAsk::CloseWindow]);
    assert!(turbodot::updates::is_restart_asked());
}
