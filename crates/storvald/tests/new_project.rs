//! A new game or app: its page (`storvald::new_project_page`), the folder that
//! Create makes from a template, the session that is told what to make, and the
//! button that runs it. With no window, no `claude`, no `git` and no network
//! (`place`).

use crate::place;

use std::path::PathBuf;
use std::time::{Duration, Instant};

use place::*;
use storvald::home_page::HomePage;
use storvald::needed::Needed;
use storvald::new_project::ProjectKind;
use storvald::new_project_page::{NewProjectPage, PLACE_TITLE};
use storvald::pane_kind::LIVE_PATH;
use storvald::settings::Settings;
use storvald::side_rows::RowKey;
use storvald::template::RECIPE;
use storvald::ui::{home_page, new_project_page};
use storvald::{AppState, run_command};
use turbodot::gogo::{AccessValue, Key, Mods, NodeId, NodeName};
use turbodot::gogo::runtime::DISABLED;
use turbodot::prelude::{Epx, ItemKey, RectEpx};
use turbodot::{PlatformAsk, Program};

const HOME: home_page::Names = home_page::NAMES;
const NEW: new_project_page::Names = new_project_page::NAMES;

/// Storvald open on Home, with the project of `place` as the last one opened.
fn at_home(place: &Place) -> Program<AppState> {
    std::fs::write(place.data.join("tabs.json"), r#"{"picked":null,"projects":[]}"#).expect("the file can be written");
    let settings: Settings = Settings { recent_projects: vec![place.folder.clone()], ..Settings::default() };
    settings.write(&place.data.join("settings.json")).expect("the file can be written");
    let program: Program<AppState> = place.window();
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some());
    program
}

/// Presses `node` of the page under the tabs, and lets the pages slide.
fn press(program: &mut Program<AppState>, node: impl NodeName) {
    let at = rect(program, node).center();
    tap_at(program, at);
    settle(program);
}

/// Presses "Run" in the tree of the project under the tabs.
fn press_run(program: &mut Program<AppState>) {
    let at = tree_rect(program, TREE.run).center();
    tap_at(program, at);
    settle(program);
}

fn settle(program: &mut Program<AppState>) {
    frame(program);
    while program.is_page_arriving_or_leaving() {
        frame(program);
    }
    frame(program);
}

/// Types `text` into the field that has the keyboard.
fn type_in(program: &mut Program<AppState>, text: &str) {
    for letter in text.chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    frame(program);
}

/// Opens the page of a new game.
///
/// Needed because Home does not offer games yet (`visibility=gone` in
/// `home_page.gogo`), and their page has to work on the day it does.
fn press_new_game(program: &mut Program<AppState>) {
    assert!(program.with_child_page(shown_box(program), |_: &mut HomePage, host| host.ui.show(HOME.new_game, true)));
    frame(program);
    press(program, HOME.new_game);
}

/// Frames until `is_it`, whichever page shows.
fn wait(program: &mut Program<AppState>, is_it: impl Fn(&Program<AppState>) -> bool) {
    let started: Instant = Instant::now();
    while !is_it(program) {
        assert!(started.elapsed() < Duration::from_secs(20), "it never came");
        std::thread::sleep(Duration::from_millis(2));
        frame(program);
    }
}

fn words(program: &Program<AppState>, node: NodeId) -> String {
    content(program).text_of(node).unwrap_or_default().to_string()
}

fn can_create(program: &Program<AppState>) -> bool {
    !content(program).runtime.has(NEW.create, DISABLED)
}

/// The words the page's empty fields say.
fn hints(program: &Program<AppState>) -> Vec<String> {
    program.access_nodes().into_iter().filter_map(|(_, node)| if let AccessValue::Text { placeholder, .. } = node.value { Some(placeholder) } else { None }).filter(|hint| !hint.is_empty()).collect()
}

/// Create makes the folder with a repository in it, opens it in a tab, and its
/// first session is told what was typed; Claude's memory is kept inside with no
/// question. The next new project goes into the same place.
///
/// Red when the message waits for the person to press something, or is lost
/// because the page read its sessions after the session was made.
#[test]
fn create_makes_the_project_and_tells_claude_what_it_is() {
    let place: Place = Place::new("new_game", &["main.rs"]);
    let games: PathBuf = place.folder.parent().expect("a place").to_path_buf();
    let mut program: Program<AppState> = at_home(&place);
    press_new_game(&mut program);
    assert!(program.child_page::<NewProjectPage>(shown_box(&program)).is_some());
    assert_eq!((words(&program, NEW.new_title), words(&program, NEW.folder)), ("New Game".to_string(), games.display().to_string()), "beside the last project");
    assert!(is_shown(&program, NEW.unreal) && !can_create(&program), "it has no name yet");
    assert_eq!(hints(&program), [ProjectKind::Game.description_hint(), ProjectKind::Game.goals_hint()]);
    assert!(program.access_outline().contains(ProjectKind::Game.turbodot_title()), "{}", program.access_outline());

    type_in(&mut program, "Moon Lander");
    let folder: PathBuf = games.join("moon-lander");
    assert_eq!(words(&program, NEW.folder), folder.display().to_string());
    assert!(can_create(&program));
    press(&mut program, NEW.goals);
    type_in(&mut program, "Playable in a minute");
    press(&mut program, NEW.create);

    wait(&mut program, |_| place.programs.chats.lock().unwrap().first().is_some_and(|chat| !chat.messages().is_empty()));
    assert_eq!(place.programs.chat(0).messages(), ["Make a new game in this folder: Moon Lander\n\nGoals:\nPlayable in a minute\n\nMade with: TurboDot + Gogo UI\n\nThe template is here already: use the `new-project` skill."]);
    assert_eq!(std::fs::read_to_string(folder.join(RECIPE)).expect("the recipe is there"), "templates/turbodot-game");
    assert!(!folder.join("recipe.md").exists() && is_shown_in_tree(&program, TREE.run), "the template says what runs it");
    assert_eq!(program.app().tabs.picked.as_ref(), Some(&folder));
    // Its chat, and beside it its program, which is built and run.
    wait(&mut program, |program| page(program).open_files().len() == 2);
    let shown: Vec<RectEpx> = page(&program).open_files().iter().map(|path| content(&program).row_for_key(PROJECT.panes, &ItemKey::from(path.as_str())).expect("a pane")).map(|pane| rect(&program, pane)).collect();
    assert_eq!(page(&program).open_files()[1], LIVE_PATH);
    assert!(shown[1].w > Epx(200.0) && shown[1].x >= shown[0].right(), "{shown:?}");
    assert!(program.app().live_run(&folder).is_some_and(|run| !run.borrow().is_asleep()));
    assert!(folder.join(".git").is_dir());
    assert!(!is_shown_in_tree(&program, TREE.memory_question));
    let ignored: String = std::fs::read_to_string(folder.join(".gitignore")).expect("the file is there");
    assert!(ignored.contains("/target/") && ignored.contains("settings.local.json"), "{ignored}");

    let home = program.ui().layout().expect("laid out").rect(home_tab(&program)).center();
    tap_at(&mut program, home);
    settle(&mut program);
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some(), "the page of the new project is gone");
    let recent = content(&program).rows(HOME.projects).len();
    assert_eq!(recent, 2, "Home lists it");
    press(&mut program, HOME.new_app);
    assert_eq!((words(&program, NEW.new_title), words(&program, NEW.folder)), ("New App".to_string(), games.display().to_string()));
    assert!(!is_shown(&program, NEW.unreal), "Unreal makes games");
    assert_eq!(hints(&program), [ProjectKind::App.description_hint(), ProjectKind::App.goals_hint()]);
    assert!(program.access_outline().contains(ProjectKind::App.turbodot_title()));
}

/// A folder with files in it stays as it is, and the page says why; another
/// name clears it. "Other" needs to be told what.
#[test]
fn a_folder_in_use_is_left_alone() {
    let place: Place = Place::new("taken", &["main.rs"]);
    let name: String = place.folder.file_name().expect("a name").to_string_lossy().into_owned();
    std::fs::create_dir_all(place.folder.with_file_name("taken")).expect("a folder can be made");
    std::fs::write(place.folder.with_file_name("taken").join("a.txt"), "mine").expect("a file can be written");
    let mut program: Program<AppState> = at_home(&place);
    press(&mut program, HOME.new_app);
    type_in(&mut program, "Taken");
    press(&mut program, NEW.other);
    assert!(is_shown(&program, NEW.other_name) && !can_create(&program));
    type_in(&mut program, "Tauri");
    assert!(can_create(&program), "{name}");
    press(&mut program, NEW.create);
    assert!(is_shown(&program, NEW.trouble) && words(&program, NEW.trouble).contains("has files in it"), "{}", words(&program, NEW.trouble));
    assert_eq!(place.programs.chats.lock().unwrap().len(), 0);
    press(&mut program, NEW.name);
    type_in(&mut program, " 2");
    assert!(!is_shown(&program, NEW.trouble) && can_create(&program));

    press(&mut program, NEW.pick_folder);
    let asked = std::iter::from_fn(|| program.take_platform_ask()).find(|ask| matches!(ask, PlatformAsk::PickFolder { .. }));
    assert_eq!(asked, Some(PlatformAsk::PickFolder { title: PLACE_TITLE.to_string() }));
    let elsewhere: PathBuf = place.data.join("apps");
    assert!(program.folder_picked(Some(elsewhere.clone())));
    frame(&mut program);
    assert_eq!(PathBuf::from(words(&program, NEW.folder)).parent(), Some(elsewhere.as_path()));
}

/// A template that doesn't come makes nothing: the page says why, and Create
/// works again. A page that was left makes nothing either.
///
/// Red when the folder is made before the template is there: the next press
/// then says that it has files in it.
#[test]
fn without_the_template_nothing_is_made() {
    let place: Place = Place::new("no_template", &["main.rs"]);
    *place.programs.no_template.lock().unwrap() = "Could not resolve host: github.com".to_string();
    let folder: PathBuf = place.folder.with_file_name("offline");
    let mut program: Program<AppState> = at_home(&place);
    press(&mut program, HOME.new_app);
    type_in(&mut program, "Offline");
    press(&mut program, NEW.svelte);
    press(&mut program, NEW.create);
    wait(&mut program, |program| is_shown(program, NEW.trouble));
    assert_eq!(words(&program, NEW.trouble), "Cannot download the template. Could not resolve host: github.com.");
    assert_eq!((words(&program, NEW.create), can_create(&program), folder.exists()), ("Create".to_string(), true, false));

    place.programs.no_template.lock().unwrap().clear();
    press(&mut program, NEW.create);
    wait(&mut program, |_| place.programs.chats.lock().unwrap().first().is_some_and(|chat| !chat.messages().is_empty()));
    assert!(place.programs.chat(0).messages()[0].contains("Made with: Svelte + TypeScript"));
    assert_eq!(program.app().tabs.project(&folder).expect("it is open").create.kind, ProjectKind::App);
    // "+ Create" there has an app's things on top, and a game's under them.
    tap(&mut program, &RowKey::Create);
    frames(&mut program);
    let shown: String = program.access_outline();
    let places: [Option<usize>; 2] = ["Animation", "Character"].map(|thing| shown.find(thing));
    assert!(places[0].is_some() && places[0] < places[1], "{shown}");
    assert_eq!(std::fs::read_to_string(folder.join(RECIPE)).expect("the recipe is there"), "templates/svelte");
}

/// Without Claude Code nothing can be made, and the page says so; without Rust
/// it can, and it says that only for what Rust builds.
#[test]
fn the_page_says_what_is_missing() {
    let place: Place = Place::new("new_needs", &["main.rs"]);
    place.programs.missing.lock().unwrap().extend([Needed::ClaudeCode, Needed::Rust]);
    let mut program: Program<AppState> = at_home(&place);
    press(&mut program, HOME.new_app);
    type_in(&mut program, "Notes");
    program.app_mut().look_for_needed(false);
    wait(&mut program, |program| is_shown(program, NEW.needed.root));
    assert_eq!(words(&program, NEW.needed.says), "Sessions need Claude Code.");
    assert!(!can_create(&program));
    place.programs.missing.lock().unwrap().retain(|needed| *needed != Needed::ClaudeCode);
    press(&mut program, NEW.needed.check);
    wait(&mut program, |program| words(program, NEW.needed.says).contains("Rust"));
    assert!(can_create(&program));
    press(&mut program, NEW.html);
    assert!(!is_shown(&program, NEW.needed.root) && can_create(&program));
}

/// "Run" shows once the project says what runs it, and types that into a shell,
/// which stays when it is over; a second press ends the first run.
///
/// Red when the shell is told to run the command and end: what went wrong is
/// gone with it.
#[test]
fn run_starts_what_the_project_says() {
    let place: Place = Place::new("runs", &["main.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    assert!(!is_shown_in_tree(&program, TREE.run));
    let file: PathBuf = place.folder.join(run_command::FILE);
    std::fs::create_dir_all(file.parent().expect("its folder")).expect("a folder can be made");
    std::fs::write(&file, "# What Run starts\n\n  cargo run  \n").expect("a file can be written");
    program.files_changed(&[file]);
    frame(&mut program);
    assert!(is_shown_in_tree(&program, TREE.run));
    press_run(&mut program);
    wait(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    let shell: ConsoleProgram = place.programs.console(0);
    assert_eq!(shell.start.args, Vec::<String>::new(), "the person's own shell");
    wait(&mut program, |_| shell.has_heard("cargo run\r"));
    assert_eq!(place.programs.console(0).start.folder.file_name(), place.folder.file_name());
    press_run(&mut program);
    wait(&mut program, |_| place.programs.started.lock().unwrap().len() == 2);
    assert_eq!(program.app().terminals_of(&place.folder).count(), 1, "the first run is over");
    wait(&mut program, |program| page(program).open_files().len() == 1);

    let mut again: Program<AppState> = place.start_and_look();
    wait(&mut again, |program| is_shown_in_tree(program, TREE.run));
}

/// The page, for a look by eye: `target/pictures/new_project_*.png`.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn pictures_of_the_page() {
    let place: Place = Place::new("new_pictures", &["main.rs"]);
    let mut program: Program<AppState> = at_home(&place);
    press_new_game(&mut program);
    type_in(&mut program, "Moon Lander");
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let folder = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures"));
    let draw = |program: &mut Program<AppState>, name: &str| gpu.draw_program(program).expect("the window is drawn").save_png(&folder.join(name)).expect("the picture is saved");
    draw(&mut program, "new_project_game.png");
    press(&mut program, NEW.back_button);
    press(&mut program, HOME.new_app);
    draw(&mut program, "new_project_app.png");
    let mut program: Program<AppState> = {
        std::fs::remove_file(place.data.join("tabs.json")).expect("it is there");
        let file: PathBuf = place.folder.join(run_command::FILE);
        std::fs::create_dir_all(file.parent().expect("its folder")).expect("a folder can be made");
        std::fs::write(&file, "cargo run").expect("a file can be written");
        place.start_and_look()
    };
    draw(&mut program, "new_project_run.png");
}
