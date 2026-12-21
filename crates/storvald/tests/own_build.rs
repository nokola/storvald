//! Storvald builds itself with its own sources open as a project, and a press
//! on Update puts the new program in the running one's place
//! (docs/todo-updates.md/UP3, UP5). The build is a stand-in: it builds
//! nothing, and replaces no file of the test's.

mod place;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use place::{Place, SHELL, frame, tap_at, until};
use storvald::settings_page::SettingsPage;
use storvald::ui::settings_page;
use storvald::{AppState, Start};
use storvald::own_build::Built;
use storvald::update::OwnProgram;
use storvald::update_check::{UpdateCheck, Wanted};
use turbodot::gogo::{NodeId, PointEpx};
use turbodot::prelude::{Epx, PageUi};
use turbodot::{PlatformAsk, Program};

/// Nodes of the settings page.
const SETTINGS: settings_page::Names = settings_page::NAMES;

/// Storvald's build, as a test says it goes.
#[derive(Default)]
struct StandInBuild {
    /// The folders it built, in their order.
    built: Mutex<Vec<PathBuf>>,
    /// Why the next build fails. Empty: it gives a program, with two files
    /// changed.
    fails: Mutex<String>,
    swapped: AtomicUsize,
    went_back: AtomicUsize,
    /// Where each window beside was opened, with what.
    beside: Mutex<Vec<(PathBuf, PathBuf)>>,
}

impl OwnProgram for StandInBuild {
    fn build(&self, folder: &Path) -> Result<Built, String> {
        self.built.lock().unwrap().push(folder.to_path_buf());
        // Long enough for the title bar to say it builds.
        std::thread::sleep(Duration::from_millis(300));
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

    fn was_built(&self, _folder: &Path) -> bool {
        false
    }

    fn built_at(&self) -> Option<SystemTime> {
        Some(SystemTime::now() - Duration::from_secs(60))
    }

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

    fn open_beside(&self, program: &Path, data: &Path) -> Result<(), String> {
        self.beside.lock().unwrap().push((program.to_path_buf(), data.to_path_buf()));
        Ok(())
    }
}

/// A place whose project is Storvald's own sources, with `build` as the
/// build, open in Storvald with the watch of its folder begun.
fn sources_open(name: &str, build: &Arc<StandInBuild>) -> (Place, Program<AppState>) {
    let mut place: Place = Place::new(name, &[]);
    std::fs::create_dir_all(place.folder.join("crates/storvald/src")).expect("the crate's folder can be made");
    std::fs::write(place.folder.join("crates/storvald/Cargo.toml"), "[package]\nname = \"storvald\"\n").expect("the manifest can be written");
    place.own_program = Some(build.clone());
    let mut program: Program<AppState> = place.start();
    assert!(program.files_changed(std::slice::from_ref(&place.folder)), "the watch of the project's folder begins");
    frame(&mut program);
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

fn press(program: &mut Program<AppState>, node: NodeId) {
    let at: PointEpx = program.ui().layout().expect("laid out").rect(node).center();
    tap_at(program, at);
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
    assert!(!shows(&program, SHELL.update) && !shows(&program, SHELL.building), "nothing was built before, so the first look builds nothing");
    program.files_changed(&[place.folder.join("docs/notes.md")]);
    // Longer than the sources stay as they are before a build.
    std::thread::sleep(Duration::from_millis(2500));
    frame(&mut program);
    assert!(build.built.lock().unwrap().is_empty() && !shows(&program, SHELL.building), "a change to the docs builds nothing");
    program.files_changed(&[place.folder.join("crates/storvald/src/lib.rs")]);
    until(&mut program, |program| shows(program, SHELL.building));
    until(&mut program, |program| shows(program, SHELL.update));
    assert_eq!(*build.built.lock().unwrap(), std::slice::from_ref(&place.folder), "one build");
    assert_eq!(text(&program, SHELL.update), "Update: 2 changes built");
    assert!(shows(&program, SHELL.open_beside) && !shows(&program, SHELL.building) && !shows(&program, SHELL.build_failed));
    let update: PointEpx = program.ui().layout().expect("laid out").rect(SHELL.update).center();
    assert_eq!(program.title_bar_part_at(update), None, "a press on it is the page's, not the window's");

    press(&mut program, SHELL.open_beside);
    let beside: Vec<(PathBuf, PathBuf)> = build.beside.lock().unwrap().clone();
    let built: String = format!("target/release-incremental/storvald{}", std::env::consts::EXE_SUFFIX);
    assert_eq!(beside, [(place.folder.join(built), place.data.join("beside"))]);
    let tabs: String = std::fs::read_to_string(place.data.join("beside/data/tabs.json")).expect("the window beside has the tabs");
    assert!(tabs.contains("Moon Lander"), "{tabs}");
    assert_eq!(build.swapped.load(Ordering::Relaxed), 0);

    press(&mut program, SHELL.update);
    assert_eq!(asks(&mut program), [PlatformAsk::AskToCloseWindow]);
    assert!(program.may_close(), "nothing is at work");
    assert_eq!(build.swapped.load(Ordering::Relaxed), 1, "the new program is in place before the window closes");
    assert!(storvald::update::is_restart_asked(), "and starts once it has closed");
}

/// A build that fails says so, and a press shows its errors in a terminal of
/// the project, with the build's words.
#[test]
fn a_failed_build_opens_in_a_terminal() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    *build.fails.lock().unwrap() = "lib.rs:3:5: error[E0425]".to_string();
    let (place, mut program) = sources_open("own_build_failed", &build);
    program.files_changed(&[place.folder.join("crates/storvald/src/lib.rs")]);
    until(&mut program, |program| shows(program, SHELL.build_failed));
    assert!(!shows(&program, SHELL.update) && !shows(&program, SHELL.building));
    press(&mut program, SHELL.build_failed);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    let args: Vec<String> = place.programs.console(0).start.args;
    assert_eq!(args, ["build", "--profile", "release-incremental", "-p", "storvald", "--target-dir", "target"]);
}

/// With Storvald's sources open, the window shows its page files as they
/// are there, and each save of one at once, before any build: in a release
/// build too, which followed no page file at its start.
///
/// Red when the window keeps the pages it was built with.
#[test]
fn storvalds_page_files_show_as_saved_once_its_sources_are_open() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let mut place: Place = Place::new("own_pages", &[]);
    let pages: PathBuf = place.folder.join(storvald::own_build::PAGE_FILES);
    std::fs::create_dir_all(&pages).expect("the pages' folder can be made");
    std::fs::write(place.folder.join("crates/storvald/Cargo.toml"), "[package]\nname = \"storvald\"\n").expect("the manifest can be written");
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/ui")).expect("Storvald's pages") {
        let path: PathBuf = entry.expect("a file").path();
        if path.extension().is_some_and(|extension| extension == "gogo") {
            std::fs::copy(&path, pages.join(path.file_name().expect("a name"))).expect("a page file is copied");
        }
    }
    let shell: PathBuf = pages.join("shell_page.gogo");
    let as_built: String = std::fs::read_to_string(&shell).expect("the window's page");
    assert!(as_built.contains("text=\"Test window\""), "the test changes this text");
    std::fs::write(&shell, as_built.replace("text=\"Test window\"", "text=\"Changed before\"")).expect("a change");
    place.own_program = Some(build.clone());
    let mut program: Program<AppState> = place.start();
    frame(&mut program);
    assert_eq!(text(&program, SHELL.beside_note), "Test window", "no page file is read before the sources are open");

    program.files_changed(std::slice::from_ref(&place.folder));
    frame(&mut program);
    frame(&mut program);
    assert_eq!(text(&program, SHELL.beside_note), "Changed before", "the file as it is when the sources open");
    std::fs::write(&shell, as_built.replace("text=\"Test window\"", "text=\"Saved after\"")).expect("a save");
    until(&mut program, |program| text(program, SHELL.beside_note) == "Saved after");
}

/// A program that looks for updates on GitHub looks no more once its own
/// sources are open: it builds itself, and both would wait in one file.
///
/// Red when the look goes on, or starts again.
#[test]
fn open_sources_stop_updates_from_github() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let mut place: Place = Place::new("own_build_github", &[]);
    std::fs::create_dir_all(place.folder.join("crates/storvald/src")).expect("the crate's folder can be made");
    std::fs::write(place.folder.join("crates/storvald/Cargo.toml"), "[package]\nname = \"storvald\"\n").expect("the manifest can be written");
    place.own_program = Some(build.clone());
    let mut program: Program<AppState> = place.start();
    let wanted: Wanted = Wanted { gets_updates: true, gets_early_versions: false };
    let check: Arc<UpdateCheck> = UpdateCheck::start(build.clone(), &place.data, wanted, None);
    program.app_mut().update_check = Some(check.clone());
    assert!(!check.is_stopped());

    program.files_changed(std::slice::from_ref(&place.folder));
    frame(&mut program);
    assert!(program.app().own_build.is_some() && check.is_stopped(), "Storvald builds itself");
    program.app_mut().update_check = None;
    program.app_mut().look_for_updates();
    assert!(program.app().update_check.is_none(), "no look starts again");
}

/// A project that is not Storvald's sources builds nothing.
#[test]
fn another_project_builds_nothing() {
    let build: Arc<StandInBuild> = Arc::new(StandInBuild::default());
    let mut place: Place = Place::new("own_build_other", &[]);
    place.own_program = Some(build.clone());
    let mut program: Program<AppState> = place.start();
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
    let mut program: Program<AppState> = storvald::program_on(SettingsPage, start).expect("the pages can be shown");
    for _ in 0..60 {
        frame(&mut program);
    }
    let at: PointEpx = program.ui().layout().expect("laid out").rect(SETTINGS.go_back).center();
    tap_at(&mut program, at);
    assert_eq!(build.went_back.load(Ordering::Relaxed), 1);
    assert_eq!(asks(&mut program), [PlatformAsk::CloseWindow]);
    assert!(storvald::update::is_restart_asked());
}
