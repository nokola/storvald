//! Storvald's window, run with no window: its strip of tabs (Home, then
//! a tab for each open project) and the picked tab's page under it.

use std::path::{Path, PathBuf};

use storvald::about_page::AboutPage;
use storvald::crash_page::CrashPage;
use storvald::home_page::HomePage;
use storvald::pane_kind::guest_path;
use storvald::project_page::ProjectPage;
use storvald::settings_page::{SETTINGS_WINDOW, SettingsPage};
use storvald::settings_window_page::SettingsWindowPage;
use storvald::shell_page::ShellPage;
use storvald::side_rows::{List, RowKey};
use storvald::ui::shell_page::TopPane;
use storvald::ui::{about_page, crash_page, home_page, project_page, settings_page, settings_window_page, shell_page};
use storvald::{AppState, Start, WINDOW_SIZE_EPX};
use turbodot::gogo::{Buttons, Key, Kind, Mods, NO_NODE, NodeId, Phase, PointEpx, PropKey, RectEpx, Value};
use turbodot::prelude::{Epx, ItemKey, PageUi};
use turbodot::{Gpu, Picture, PlatformAsk, Program, TitleBarPart, WindowId, WindowsAsk};

use crate::place::own_folder::own_folder;
use crate::place::{home_tab, project_tab, shown_box};

/// Nodes of the window's page.
const SHELL: shell_page::Names = shell_page::NAMES;
/// Nodes of the page that says why Storvald crashed.
const CRASH: crash_page::Names = crash_page::NAMES;
/// Nodes of Home.
const HOME: home_page::Names = home_page::NAMES;
/// Nodes of a project's page.
const PROJECT: project_page::Names = project_page::NAMES;
/// The names of the tree's page, in the pane "Project" of a project's page.
const TREE: storvald::ui::project_tree_page::Names = storvald::ui::project_tree_page::NAMES;
/// Nodes of the settings page.
const SETTINGS: settings_page::Names = settings_page::NAMES;
/// The Settings window's page: the title bar, and Settings under it.
const WINDOW: settings_window_page::Names = settings_window_page::NAMES;
/// Nodes of the About page.
const ABOUT: about_page::Names = about_page::NAMES;

/// One frame at size window opens at, `dt` seconds after last.
///
/// Returns whether the program asks for another frame.
fn frame(program: &mut Program<AppState>, dt: f32) -> bool {
    program.frame(WINDOW_SIZE_EPX, dt)
}

/// Program as its window opens it, after a second of frames, with a
/// first start's settings, kept nowhere.
fn shown() -> Program<AppState> {
    let mut program: Program<AppState> = storvald::program(Start::default()).expect("the pages can be shown");
    frame(&mut program, 0.0);
    for _ in 0..60 {
        frame(&mut program, 1.0 / 60.0);
    }
    program
}

/// A folder of one test's own in the system's temporary folder, empty.
fn test_folder(name: &str) -> PathBuf {
    own_folder(&format!("shell_{name}"))
}

/// A folder named `name` made inside `parent`: a project's.
fn project_in(parent: &Path, name: &str) -> PathBuf {
    let folder: PathBuf = parent.join(name);
    std::fs::create_dir_all(&folder).expect("the project's folder can be made");
    folder
}

/// The page under the strip of tabs.
fn content(program: &Program<AppState>) -> &PageUi {
    program.child_page_ui(shown_box(program)).expect("a page under the tabs")
}

/// The tree's page, in the pane "Project" of the project's page under the
/// tabs: its rows, its words, what is open and picked in it.
fn tree_ui(program: &Program<AppState>) -> &PageUi {
    program.child_page_ui_in(&[shown_box(program), turbodot::gogo::NodeName::node(PROJECT.tree)]).expect("the tree's page in the pane \"Project\"")
}

/// Press and lift at `at`, then a frame.
fn tap_at(program: &mut Program<AppState>, at: PointEpx, t: f64) {
    program.touch(Phase::Down, at, t);
    program.touch(Phase::Up, at, t + 0.05);
    frame(program, 1.0 / 60.0);
}

/// Opens the project in `folder` from Home, which shows under the
/// tabs: its "Open Existing" button, and the folder dialog answered as
/// the device would.
fn open(program: &mut Program<AppState>, folder: &Path, t: f64) {
    let at: PointEpx = content(program).layout().expect("laid out").rect(HOME.open_existing).center();
    tap_at(program, at, t);
    assert!(matches!(program.take_platform_ask(), Some(PlatformAsk::PickFolder { .. })), "the button asks for a folder");
    assert!(program.folder_picked(Some(folder.to_path_buf())), "Home waits for the folder");
    frame(program, 1.0 / 60.0);
    read_to_the_end(program);
}

/// Frames until the project's page has read all of its project: the read
/// runs on a thread.
fn read_to_the_end(program: &mut Program<AppState>) {
    let started: std::time::Instant = std::time::Instant::now();
    while program.child_page::<ProjectPage>(shown_box(program)).is_some_and(|page| page.is_reading()) {
        assert!(started.elapsed() < std::time::Duration::from_secs(120), "the read ends");
        std::thread::sleep(std::time::Duration::from_millis(1));
        frame(program, 1.0 / 60.0);
    }
}

/// The picked tab.
fn picked(program: &Program<AppState>) -> Option<TopPane> {
    program.ui().picked_tab(SHELL.top)
}

/// The tab of the project in `folder`, as the handlers get it.
fn tab_of(folder: &Path) -> TopPane {
    TopPane::Project(ItemKey::Str(folder.display().to_string()))
}

/// The folders of the projects whose tabs are behind Home's, left to right.
fn tab_folders(program: &Program<AppState>) -> Vec<PathBuf> {
    let shell: &PageUi = program.ui();
    let of_home: Option<NodeId> = shell.strip_of_pane(SHELL.home);
    let mut tabs: Vec<(Epx, PathBuf)> = Vec::new();
    for (at, pane) in shell.rows(SHELL.projects).into_iter().enumerate().filter(|(_, pane)| shell.strip_of_pane(*pane) == of_home) {
        let Some(ItemKey::Str(path)) = shell.row_key(pane) else { panic!("a project's pane has its path for a key") };
        tabs.push((shell.layout().expect("laid out").rect(project_tab(program, at)).x, PathBuf::from(path)));
    }
    tabs.sort_by(|a, b| a.0.0.total_cmp(&b.0.0));
    tabs.into_iter().map(|(_, folder)| folder).collect()
}

/// Press and lift on Home's tab.
fn tap_home(program: &mut Program<AppState>, t: f64) {
    let home: NodeId = home_tab(program);
    tap_tab(program, home, t);
}

/// The tab of a project dragged before another is there at the next start
/// too; Home stays the first.
#[test]
fn a_projects_tab_is_dragged_to_another_place() {
    let folder: PathBuf = test_folder("dragged_tab");
    let projects: Vec<PathBuf> = ["one", "two", "three"].map(|name| project_in(&folder, name)).to_vec();
    let start = || -> Program<AppState> {
        let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(folder.join("data")), ..Start::default() }).expect("the pages can be shown");
        frame(&mut program, 0.0);
        program
    };
    let mut program: Program<AppState> = start();
    for _ in 0..60 {
        frame(&mut program, 1.0 / 60.0);
    }
    for (at, project) in projects.iter().enumerate() {
        tap_home(&mut program, 2.0 + at as f64);
        open(&mut program, project, 2.5 + at as f64);
    }
    let rect = |program: &Program<AppState>, tab: NodeId| -> RectEpx { program.ui().layout().expect("laid out").rect(tab) };
    let (from, to): (RectEpx, RectEpx) = (rect(&program, project_tab(&program, 2)), rect(&program, project_tab(&program, 0)));
    for (phase, x) in [(Phase::Down, from.x + Epx(12.0)), (Phase::Move, to.x + Epx(3.0)), (Phase::Up, to.x + Epx(3.0))] {
        program.touch(phase, PointEpx { x, y: to.center().y }, 9.0);
        frame(&mut program, 1.0 / 60.0);
    }
    let moved: Vec<PathBuf> = vec![projects[2].clone(), projects[0].clone(), projects[1].clone()];
    assert_eq!(tab_folders(&program), moved);
    assert_eq!(picked(&program), Some(tab_of(&projects[2])));
    assert!(rect(&program, home_tab(&program)).x < rect(&program, project_tab(&program, 0)).x);
    program.quitting();
    assert_eq!(tab_folders(&start()), moved);
}

/// The folder of the project whose page shows under the tabs. `None`
/// while Home shows there.
fn shown_project(program: &Program<AppState>) -> Option<PathBuf> {
    program.child_page::<ProjectPage>(shown_box(program)).map(|page| page.folder().to_path_buf())
}

/// Press and lift near the left end of the tab `tab`, clear of a close
/// button.
fn tap_tab(program: &mut Program<AppState>, tab: NodeId, t: f64) {
    let rect: RectEpx = program.ui().layout().expect("laid out").rect(tab);
    tap_at(program, PointEpx { x: rect.x + Epx(12.0), y: rect.y + rect.h / 2.0 }, t);
}

/// Where Home's stars are.
fn star_places(program: &mut Program<AppState>) -> Vec<(f32, f32, f32)> {
    let mut places: Vec<(f32, f32, f32)> = Vec::new();
    assert!(program.with_page::<HomePage>(|home, _| places = home.star_places()), "Home is a live page");
    places
}

/// The window opens on Home's tab: Home shows under the title bar, the
/// strip of tabs is at the window's top left, and no project has a tab.
///
/// Red when the program opens on a page with no tabs, or when the box
/// under the title bar is empty.
#[test]
fn the_window_opens_on_homes_tab_with_home_under_the_strip() {
    let program: Program<AppState> = shown();
    assert_eq!(picked(&program), Some(TopPane::Home));
    assert!(tab_folders(&program).is_empty());
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some());
    assert_eq!(content(&program).text_of(HOME.title), Some("Storvald"));
    let layout = program.ui().layout().expect("laid out");
    let strip: RectEpx = layout.rect(program.ui().strip_of_pane(SHELL.home).expect("Home's strip"));
    let under: RectEpx = layout.rect(SHELL.home_content);
    let bar: RectEpx = layout.rect(SHELL.title_bar);
    assert_eq!((bar.x, bar.y, bar.w, bar.h), (Epx(0.0), Epx(0.0), WINDOW_SIZE_EPX.w, strip.h), "the title bar is the window's top");
    assert_eq!((strip.x, strip.y), (Epx(0.0), Epx(0.0)));
    assert!(strip.h > Epx(20.0), "as tall as a tab: {strip:?}");
    assert_eq!((under.y, under.h), (strip.h, WINDOW_SIZE_EPX.h - strip.h), "Home has the rest of the window");
    // Home's tab has no close button.
    let look = program.ui().runtime.resolved();
    let is_gone = |node: NodeId| std::iter::successors(Some(node), |node| Some(program.ui().page.declared_parent(*node)).filter(|parent| *parent != NO_NODE)).any(|node| look.gone(&program.ui().page, node));
    assert!(program.ui().page.descendants(home_tab(&program)).filter(|node| program.ui().page.nodes[node.index()].kind == Kind::Button).all(is_gone));
}

/// A project opened from Home gets a tab after the others, picked, and
/// its page shows; each tab picked shows its own page; a project has
/// one tab; a tab closes by its button and by Ctrl+W, the tab before a
/// closed picked tab is picked, and Home's tab stays.
///
/// Red when an opened project is only listed, when a tab shows another
/// tab's page, or when Home's tab closes.
#[test]
fn an_opened_project_has_a_tab_and_each_tab_shows_its_page() {
    let folder: PathBuf = test_folder("tabs");
    let (lander, notes): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "notes"));
    let mut program: Program<AppState> = shown();

    open(&mut program, &lander, 2.0);
    assert_eq!(tab_folders(&program), std::slice::from_ref(&lander));
    assert_eq!(picked(&program), Some(tab_of(&lander)), "the new tab is picked");
    assert_eq!(shown_project(&program), Some(lander.clone()));
    assert_eq!(tree_ui(&program).text_of(TREE.project_name), Some("Moon Lander"));
    assert_eq!(tree_ui(&program).text_of(TREE.project_path), Some(lander.display().to_string().as_str()));

    // A second project, from Home's tab.
    tap_home(&mut program, 3.0);
    assert_eq!(picked(&program), Some(TopPane::Home));
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some());
    assert_eq!(content(&program).text_of(HOME.note), Some(""), "Home says nothing of a project that has its tab");
    open(&mut program, &notes, 4.0);
    assert_eq!(tab_folders(&program), [lander.clone(), notes.clone()], "in the order they were opened");
    assert_eq!(shown_project(&program), Some(notes.clone()));

    // Each tab shows its own page.
    let first: NodeId = project_tab(&program, 0);
    tap_tab(&mut program, first, 5.0);
    assert_eq!((picked(&program), shown_project(&program)), (Some(tab_of(&lander)), Some(lander.clone())));

    // A project opened again has its one tab, picked.
    tap_home(&mut program, 6.0);
    open(&mut program, &notes, 7.0);
    assert_eq!(tab_folders(&program), [lander.clone(), notes.clone()], "a project has one tab");
    assert_eq!(picked(&program), Some(tab_of(&notes)));

    // The close button shows on the picked tab, and on another while the
    // mouse is on it, with the tab as wide as before. Pressed there, that tab
    // goes and the pick stays.
    let first: NodeId = project_tab(&program, 0);
    let close_of = |program: &Program<AppState>, tab: NodeId| program.ui().page.descendants(tab).find(|node| program.ui().page.nodes[node.index()].kind == Kind::Button).expect("a project's tab has a close button");
    let (close, close_of_picked): (NodeId, NodeId) = (close_of(&program, first), close_of(&program, project_tab(&program, 1)));
    let shows = |program: &Program<AppState>, node: NodeId| !program.ui().runtime.resolved().hidden(&program.ui().page, node);
    assert_eq!((shows(&program, close), shows(&program, close_of_picked)), (false, true));
    // The first letter of each name, large, on a plate in the project's color.
    // Home's tab has none.
    let letter_on = |tab: NodeId| -> Option<(String, Option<Value>)> {
        let ui = program.ui();
        let plate: NodeId = ui.page.descendants(tab).find(|node| ui.page.nodes[node.index()].kind == Kind::Layers && ui.page.prop(*node, PropKey::Background).is_some())?;
        let is_gone: bool = std::iter::successors(Some(plate), |node| Some(ui.page.declared_parent(*node))).take_while(|node| *node != tab).any(|node| ui.runtime.resolved().gone(&ui.page, node));
        let letter: NodeId = ui.page.children(plate).next()?;
        (!is_gone).then(|| (ui.text_of(letter).unwrap_or_default().to_string(), ui.runtime.resolved().prop(&ui.page, plate, PropKey::Background)))
    };
    let color = |name: &str| Some(Value::VColor(storvald::project_mark::color_of(name)));
    assert_eq!([first, project_tab(&program, 1), home_tab(&program)].map(letter_on), [Some(("M".to_string(), color("Moon Lander"))), Some(("N".to_string(), color("notes"))), None]);
    let before: RectEpx = program.ui().layout().expect("laid out").rect(first);
    program.hover(PointEpx { x: before.x + Epx(4.0), y: before.y + Epx(4.0) });
    frame(&mut program, 1.0 / 60.0);
    assert_eq!((shows(&program, close), shows(&program, close_of_picked)), (true, true));
    assert_eq!(program.ui().layout().expect("laid out").rect(first), before, "no tab moves");
    program.tap(close, 8.0);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(tab_folders(&program), std::slice::from_ref(&notes));
    assert_eq!((picked(&program), shown_project(&program)), (Some(tab_of(&notes)), Some(notes.clone())));

    // Ctrl+W closes the picked tab: the tab before it is picked, Home.
    program.key(Key::Char('w'), Mods::CTRL);
    frame(&mut program, 1.0 / 60.0);
    assert!(tab_folders(&program).is_empty());
    assert_eq!(picked(&program), Some(TopPane::Home));
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some());
    // Home never closes.
    program.key(Key::Char('w'), Mods::CTRL);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(picked(&program), Some(TopPane::Home));
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some());
    // A closed project stays among the recent ones.
    assert_eq!(program.app().settings.recent_projects, [notes, lander]);
    assert!(program.app().tabs.projects.is_empty());
}

/// The X on a project of Home closes its tab too, and Home stays in view. "Undo"
/// opens the tab again with the files that were open, behind Home. The same for a
/// project in a window of its own, which closes, and for one with no tab, which
/// gets none.
///
/// Red when the tab of a project taken off the list stays, or when "Undo" brings
/// back the box alone.
#[test]
fn the_x_on_home_closes_the_projects_tab() {
    let folder: PathBuf = test_folder("x_on_home");
    let projects: Vec<PathBuf> = ["a", "b", "c"].into_iter().map(|name| project_in(&folder, name)).collect();
    std::fs::write(projects[1].join("plan.txt"), "text").expect("the file can be written");
    let mut program: Program<AppState> = shown();
    for (at, project) in projects.iter().enumerate() {
        tap_home(&mut program, 1.0 + at as f64);
        open(&mut program, project, 1.5 + at as f64);
    }
    let of_b: NodeId = box_of(&program, &projects[1]);
    assert!(program.with_child_page(of_b, |page: &mut ProjectPage, host| page.open_link(host, "plan.txt".to_string())));
    frame(&mut program, 1.0 / 60.0);
    tap_home(&mut program, 5.0);
    let press = |program: &mut Program<AppState>, node: NodeId, t: f64| {
        let at: PointEpx = content(program).layout().expect("laid out").rect(node).center();
        tap_at(program, at, t);
        frame(program, 1.0 / 60.0);
    };
    let x_of = |program: &Program<AppState>, project: &Path| -> NodeId {
        let ui: &PageUi = content(program);
        HOME.projects.at(ui.row_for_key(HOME.recent_list, &ItemKey::from(project.display().to_string().as_str())).expect("its box")).remove
    };
    let recent = |program: &Program<AppState>| program.app().settings.recent_projects.clone();

    let x: NodeId = x_of(&program, &projects[1]);
    press(&mut program, x, 10.0);
    assert_eq!((tab_folders(&program), picked(&program)), (vec![projects[0].clone(), projects[2].clone()], Some(TopPane::Home)));
    assert_eq!(recent(&program), [projects[2].clone(), projects[0].clone()]);
    press(&mut program, HOME.undo_remove, 11.0);
    assert_eq!((tab_folders(&program).len(), picked(&program)), (3, Some(TopPane::Home)), "Home stays");
    assert_eq!(recent(&program), [projects[2].clone(), projects[1].clone(), projects[0].clone()]);
    assert_eq!(program.child_page::<ProjectPage>(box_of(&program, &projects[1])).expect("its page").open_files(), ["plan.txt"], "as it was left");

    // One whose tab was closed before gets none back.
    program.with_page(|shell: &mut ShellPage, host| assert!(shell.close_project(host, &projects[1])));
    frame(&mut program, 1.0 / 60.0);
    let x: NodeId = x_of(&program, &projects[1]);
    press(&mut program, x, 12.0);
    press(&mut program, HOME.undo_remove, 13.0);
    assert_eq!((recent(&program).len(), tab_folders(&program)), (3, vec![projects[0].clone(), projects[2].clone()]));

    // In a window of its own.
    let window: WindowId = move_out(&mut program, &projects[0]);
    tap_home(&mut program, 14.0);
    while program.take_windows_ask().is_some() {}
    let x: NodeId = x_of(&program, &projects[0]);
    press(&mut program, x, 15.0);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: window }));
    assert_eq!((program.app().tabs.projects.len(), picked(&program)), (1, Some(TopPane::Home)));
}

/// While a project's tab shows, Home is asleep: its stars stand still
/// and the program asks for no frame. Picked again, Home is the page it
/// was, and its stars fly on.
///
/// Red when a hidden tab's page runs each frame (Home's stars kept the
/// program drawing under a project's tab), or when Home is made again
/// at each pick.
#[test]
fn home_sleeps_under_a_projects_tab_and_is_as_it_was_when_picked_again() {
    let folder: PathBuf = test_folder("asleep");
    let lander: PathBuf = project_in(&folder, "Moon Lander");
    let mut program: Program<AppState> = shown();
    assert!(frame(&mut program, 1.0 / 60.0), "Home's stars ask for frames");
    open(&mut program, &lander, 2.0);
    frame(&mut program, 1.0 / 60.0);
    let asleep: Vec<(f32, f32, f32)> = star_places(&mut program);
    let mut asks_for_frames: bool = true;
    for _ in 0..10 {
        asks_for_frames = frame(&mut program, 0.1);
    }
    assert!(!asks_for_frames, "no frame is asked for stars nobody sees");
    assert_eq!(star_places(&mut program), asleep, "the stars stand still");
    // Ctrl+Shift+Tab: back to Home.
    program.key(Key::Tab, Mods { shift: true, ctrl: true, alt: false });
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(picked(&program), Some(TopPane::Home));
    assert!(frame(&mut program, 0.1), "the stars ask for frames again");
    let awake: Vec<(f32, f32, f32)> = star_places(&mut program);
    assert_ne!(awake, asleep, "and fly on");
    assert_eq!(awake.len(), asleep.len());
    assert_eq!(program.ui().rows(SHELL.projects).len(), 1, "the project's tab is still there");
    // Ctrl+Tab from Home: the project's tab, around the strip's end.
    program.key(Key::Tab, Mods::CTRL);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(shown_project(&program), Some(lander));
}

/// The free room of the title bar moves the window, also with tabs past its
/// end; a tab, a tab's X and the window's buttons are pressed, and so is all
/// that is under the bar. The button that makes the window as large as its
/// screen is known as that one to Windows.
///
/// Red when a press on a tab moves the window, or when many tabs leave no room
/// to move it by.
#[test]
fn the_title_bars_free_room_moves_the_window() {
    let folder: PathBuf = test_folder("title_bar");
    let mut program: Program<AppState> = shown();
    let rect = |program: &Program<AppState>, node: NodeId| -> RectEpx { program.ui().layout().expect("laid out").rect(node) };
    let part = |program: &Program<AppState>, node: NodeId| program.title_bar_part_at(rect(program, node).center());
    let top_edge = |program: &Program<AppState>, x: Epx| program.title_bar_part_at(PointEpx { x, y: Epx(1.0) });
    assert_eq!(part(&program, home_tab(&program)), None, "Home's tab");
    // The strip spans the bar: where it has no tab it is free room too.
    let right_of_homes_tab: Epx = rect(&program, home_tab(&program)).right() + Epx(20.0);
    assert_eq!(top_edge(&program, right_of_homes_tab), Some(TitleBarPart::MovesWindow));
    for tabs in 0..16 {
        assert_eq!([SHELL.window_buttons.minimize, SHELL.window_buttons.maximize, SHELL.window_buttons.close_window].map(|button| part(&program, button)), [None, Some(TitleBarPart::Maximize), None]);
        let beside_the_buttons: Epx = rect(&program, SHELL.window_buttons.root).x - Epx(4.0);
        assert_eq!(top_edge(&program, beside_the_buttons), Some(TitleBarPart::MovesWindow), "with {tabs} more tabs");
        assert_eq!(program.title_bar_part_at(PointEpx { x: beside_the_buttons, y: rect(&program, SHELL.title_bar).bottom() + Epx(1.0) }), None, "the page under it");
        if tabs > 0 {
            let last: NodeId = project_tab(&program, tabs - 1);
            assert_eq!(part(&program, last), None, "the picked tab");
            assert!(rect(&program, last).right() < rect(&program, SHELL.own_build).x, "clear of the title bar's own buttons");
        }
        // As Home opens it: Home's tab scrolls out of the strip with many.
        let project: PathBuf = project_in(&folder, &format!("project {tabs}"));
        program.with_page(|window: &mut ShellPage, host| {
            host.app.open_project(project.clone()).expect("the list is kept nowhere");
            window.show_project(host, &project);
        });
        frame(&mut program, 1.0 / 60.0);
        read_to_the_end(&mut program);
    }
}

/// Calls `call` with Storvald's Settings window in turn: the page on screen, a
/// frame and a tap in it are that window's.
#[track_caller]
fn in_settings<R>(program: &mut Program<AppState>, call: impl FnOnce(&mut Program<AppState>) -> R) -> R {
    let window: WindowId = program.window_named(&SETTINGS_WINDOW).expect("the Settings window is open");
    program.in_window(window, call).expect("an open window")
}

/// Press on what `node` shows, of the page under the Settings window's title
/// bar, then the frames the next page takes to slide in.
fn press_in_settings(program: &mut Program<AppState>, node: impl turbodot::gogo::NodeName, t: f64) {
    in_settings(program, |program| {
        // A window opened in this frame has no layout yet.
        frame(program, 1.0 / 60.0);
        let at: PointEpx = program.child_page_ui(WINDOW.content).expect("a page under the title bar").layout().expect("laid out").rect(node).center();
        tap_at(program, at, t);
        for _ in 0..60 {
            frame(program, 1.0 / 60.0);
        }
    });
}

/// Press on what `node` of the page under the tabs shows, then the frames the
/// next page takes to slide in.
fn press_in_page(program: &mut Program<AppState>, node: impl turbodot::gogo::NodeName, t: f64) {
    let at: PointEpx = content(program).layout().expect("laid out").rect(node).center();
    tap_at(program, at, t);
    for _ in 0..60 {
        frame(program, 1.0 / 60.0);
    }
}

/// Settings opens in a window of its own, whichever tab asks, and the tabs
/// stay as they are: a setting is watched as it changes the tab in view. The
/// window has its own way back: About is one page further in it, Esc goes
/// back a page, and Esc on Settings closes the window.
///
/// Red when Settings covers a tab's page, or when two tabs open two windows.
#[test]
fn settings_opens_in_a_window_of_its_own() {
    let folder: PathBuf = test_folder("settings_tab");
    let lander: PathBuf = project_in(&folder, "Moon Lander");
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    press_in_page(&mut program, HOME.settings, 4.0);
    assert!(matches!(program.take_windows_ask(), Some(WindowsAsk::Open { name, .. }) if name == SETTINGS_WINDOW));
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some(), "Home stays in its tab");
    assert!(in_settings(&mut program, |program| program.child_page::<SettingsPage>(WINDOW.content).is_some()));

    // The window stays while another tab shows, and that tab's Settings is
    // the same window.
    let project: NodeId = project_tab(&program, 0);
    tap_tab(&mut program, project, 6.0);
    assert_eq!(shown_project(&program), Some(lander.clone()));
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| SettingsPage::show_in_window(host)));
    assert!(matches!(program.take_windows_ask(), Some(WindowsAsk::BringToFront { .. })));
    assert_eq!(program.window_count(), 2);
    assert_eq!(shown_project(&program), Some(lander.clone()), "the project stays in its tab");

    // About is one page further, in the Settings window, under the window's
    // title bar. Esc goes back a page.
    let bar = |program: &mut Program<AppState>| {
        in_settings(program, |program| {
            // A window opened in this frame has no layout yet.
            frame(program, 1.0 / 60.0);
            let layout = program.ui().layout().expect("laid out");
            [WINDOW.title_bar, WINDOW.window_title, WINDOW.close_window].map(|node| layout.rect(node))
        })
    };
    let bar_over_settings: [RectEpx; 3] = bar(&mut program);
    press_in_settings(&mut program, SETTINGS.about_button, 8.0);
    assert!(in_settings(&mut program, |program| program.child_page::<AboutPage>(WINDOW.content).is_some()));
    assert_eq!(shown_project(&program), Some(lander.clone()), "nothing opened in the tab");
    // The title bar is the window's, not a page's: it stays where it is over
    // About, About shows under it, the window still moves by it, and its
    // button closes the window.
    assert_eq!(bar(&mut program), bar_over_settings, "the bar, its title and its close button stay in place");
    let settings: WindowId = program.window_named(&SETTINGS_WINDOW).expect("the Settings window is open");
    let (about_top, moves, asked) = in_settings(&mut program, |program| {
        let about_top: Epx = program.child_page_ui(WINDOW.content).expect("About").layout().expect("laid out").rect(ABOUT.back_button).y;
        let rect = |program: &Program<AppState>, node: NodeId| program.ui().layout().expect("laid out").rect(node);
        let moves: Option<TitleBarPart> = program.title_bar_part_at(rect(program, WINDOW.window_title).center());
        let at: PointEpx = rect(program, WINDOW.close_window).center();
        tap_at(program, at, 9.0);
        (about_top, moves, program.take_platform_ask_of_window())
    });
    assert!(about_top >= bar_over_settings[0].bottom(), "About is under the title bar");
    assert_eq!((moves, asked), (Some(TitleBarPart::MovesWindow), Some((PlatformAsk::AskToCloseWindow, settings))));
    assert!(in_settings(&mut program, |program| program.back()), "Esc");
    assert!(in_settings(&mut program, |program| program.child_page::<SettingsPage>(WINDOW.content).is_some()));
    assert!(in_settings(&mut program, |program| program.back()), "Esc on the window's first page");
    assert!(matches!(program.take_windows_ask(), Some(WindowsAsk::Close { .. })));
    assert_eq!((program.window_count(), shown_project(&program)), (1, Some(lander)));
}

/// The start after a crash says so in a line under the title bar. "Show why"
/// opens the note the crash left, with a button that copies it; the cross takes
/// the line away. The start after that says nothing.
///
/// Red when Storvald opens after a crash as if nothing was, or tells of one
/// twice.
#[test]
fn a_start_after_a_crash_says_so() {
    let folder: PathBuf = test_folder("crashed");
    let start = || -> Program<AppState> {
        let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(folder.clone()), ..Start::default() }).expect("the pages can be shown");
        frame(&mut program, 0.0);
        frame(&mut program, 1.0 / 60.0);
        program
    };
    let of_window = |program: &Program<AppState>, node: NodeId| -> RectEpx { program.ui().layout().expect("laid out").rect(node) };
    assert_eq!(of_window(&start(), SHELL.crashed).h, Epx(0.0), "it did not crash");

    let note: &str = "2026-12-22 18:00:00, thread 'main'\npanicked at src/chat.rs:12:5:\nno such *message*";
    std::fs::write(folder.join("crash.txt"), note).expect("the note can be written");
    let mut program: Program<AppState> = start();
    let line: RectEpx = of_window(&program, SHELL.crashed);
    assert_eq!(line.bottom(), WINDOW_SIZE_EPX.h, "at the window's foot");
    assert!(line.h > Epx(20.0), "{line:?}");
    // A second press finds it open: one Back is enough.
    for t in [2.0, 4.0] {
        let show_why: PointEpx = of_window(&program, SHELL.show_why).center();
        tap_at(&mut program, show_why, t);
        for _ in 0..60 {
            frame(&mut program, 1.0 / 60.0);
        }
    }
    assert!(program.child_page::<CrashPage>(shown_box(&program)).is_some());
    assert_eq!(content(&program).source_of(CRASH.note), Some(note), "as it is written, no Markdown");
    press_in_page(&mut program, CRASH.copy, 6.0);
    assert_eq!(program.take_platform_ask(), Some(PlatformAsk::CopyText { text: note.to_string() }));
    press_in_page(&mut program, CRASH.back_button, 8.0);
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some());
    let cross: PointEpx = of_window(&program, SHELL.close_crashed).center();
    tap_at(&mut program, cross, 10.0);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(of_window(&program, SHELL.crashed).h, Epx(0.0));

    assert_eq!(of_window(&start(), SHELL.crashed).h, Epx(0.0), "it is told once");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A switch turned in the Settings window is kept at once, while the tab the
/// person works in stays in view.
///
/// Red when a setting changed in the Settings window is not the program's.
#[test]
fn a_setting_changed_in_its_window_is_the_programs_at_once() {
    let folder: PathBuf = test_folder("two_settings");
    let lander: PathBuf = project_in(&folder, "Moon Lander");
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| SettingsPage::show_in_window(host)));
    frame(&mut program, 1.0 / 60.0);
    in_settings(&mut program, |program| {
        for _ in 0..60 {
            frame(program, 1.0 / 60.0);
        }
    });
    let is_on = |program: &mut Program<AppState>| in_settings(program, |program| program.child_page_ui(WINDOW.content).expect("Settings under the title bar").is_checked(SETTINGS.folder_names.root));
    let before: bool = is_on(&mut program);
    assert_eq!(program.app().settings.shows_folder_names_in_tabs, before);
    press_in_settings(&mut program, SETTINGS.folder_names.root, 10.0);
    assert_eq!((is_on(&mut program), program.app().settings.shows_folder_names_in_tabs), (!before, !before));
    assert_eq!(shown_project(&program), Some(lander), "the project is in view all the while");
}

/// A project that Home is asked for shows itself, not what was opened over it
/// the last time.
///
/// Red when "Moon Lander" in Home's list opens the settings page.
#[test]
fn a_project_opened_again_shows_the_project() {
    let folder: PathBuf = test_folder("opened_again");
    let lander: PathBuf = project_in(&folder, "Moon Lander");
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| host.nav.go(SettingsPage::default())));
    frame(&mut program, 1.0 / 60.0);
    assert!(program.child_page::<SettingsPage>(shown_box(&program)).is_some());
    tap_home(&mut program, 3.0);
    open(&mut program, &lander, 4.0);
    assert_eq!(shown_project(&program), Some(lander));
}

/// A page that covers the whole window and has no title bar leaves the strip
/// at the top to move the window by, except where it has a button there.
///
/// Red when such a page leaves the person no place to move the window by.
#[test]
fn a_page_over_the_title_bar_leaves_the_window_movable() {
    let mut program: Program<AppState> = shown();
    let bar: RectEpx = program.ui().layout().expect("laid out").rect(SHELL.title_bar);
    program.with_page(|_: &mut ShellPage, host| host.nav.go(CrashPage));
    for _ in 0..60 {
        frame(&mut program, 1.0 / 60.0);
    }
    assert!(program.page::<CrashPage>().is_some(), "over the window");
    let back: RectEpx = program.ui().layout().expect("laid out").rect(CRASH.back_button);
    assert!(back.y < bar.bottom(), "the button reaches into the strip");
    let y: Epx = bar.bottom() - Epx(1.0);
    assert_eq!(program.title_bar_part_at(PointEpx { x: back.center().x, y }), None, "the button's own press");
    assert_eq!(program.title_bar_part_at(PointEpx { x: back.right() + Epx(20.0), y }), Some(TitleBarPart::MovesWindow));
    assert_eq!(program.title_bar_part_at(PointEpx { x: back.right() + Epx(20.0), y: bar.bottom() + Epx(1.0) }), None);
}

/// Moves the project in `folder` into a window of its own, by its tab's menu.
///
/// Returns that window.
#[track_caller]
fn move_out(program: &mut Program<AppState>, folder: &Path) -> WindowId {
    while program.take_windows_ask().is_some() {}
    assert!(program.with_page(|shell: &mut ShellPage, host| shell.move_project_into_new_window(host, folder)));
    let window: WindowId = asked_window(program);
    half_a_second(program);
    window
}

/// Frames once, and returns the window that the program asks for: that of a
/// pane.
#[track_caller]
fn asked_window(program: &mut Program<AppState>) -> WindowId {
    frame(program, 1.0 / 60.0);
    let Some(WindowsAsk::OpenPaneWindow { id, of, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    assert_eq!(of, WindowId::FIRST, "every page is of the first window");
    id
}

fn half_a_second(program: &mut Program<AppState>) {
    for _ in 0..30 {
        frame(program, 1.0 / 60.0);
    }
}

/// The pane of the project in `folder`.
fn pane_of(program: &Program<AppState>, folder: &Path) -> NodeId {
    program.ui().row_for_key(SHELL.top, &ItemKey::Str(folder.display().to_string())).expect("the project has a tab")
}

/// The box that the page of the project in `folder` shows in.
fn box_of(program: &Program<AppState>, folder: &Path) -> NodeId {
    SHELL.projects.at(pane_of(program, folder)).content
}

/// The address of the page of the project in `folder`: another one after the
/// page was made again.
fn page_at(program: &Program<AppState>, folder: &Path) -> *const ProjectPage {
    program.child_page::<ProjectPage>(box_of(program, folder)).map(std::ptr::from_ref).expect("the project's page")
}

/// Whether the tab of the project in `folder` is in window `window`.
fn is_in_window(program: &Program<AppState>, folder: &Path, window: WindowId) -> bool {
    let tab: usize = program.app().tabs.projects.iter().position(|project| project.folder == folder).expect("an open project");
    let tab: RectEpx = program.ui().layout().expect("laid out").rect(project_tab(program, tab));
    program.pane_window_view(window).is_some_and(|view| view.place.contains(tab.center()))
}

/// A project's tab moves into a window of its own with its page as it is, and
/// the window closed, it is back behind Home's tabs, where the picked tab stays.
///
/// Needed because a project's terminals and chats must not start again as its
/// tab moves (docs/todo-windows.md/WN27).
///
/// Red when the project's page is made again, when its tab stays in the first
/// strip or shows in both, or when the tab is gone after its window closed.
#[test]
fn a_projects_tab_moves_into_a_window_of_its_own_and_back() {
    let folder: PathBuf = test_folder("tab_window");
    let (lander, rover): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "Rover"));
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &rover, 4.0);
    assert_eq!(shown_project(&program), Some(rover.clone()));
    let page_before: *const ProjectPage = page_at(&program, &rover);

    let window: WindowId = move_out(&mut program, &rover);
    assert_eq!((tab_folders(&program), is_in_window(&program, &rover, window)), (vec![lander.clone()], true));
    assert_eq!(page_at(&program, &rover), page_before, "with the page that was in the first window");
    let both: Vec<PathBuf> = vec![lander.clone(), rover.clone()];
    assert_eq!(program.app().tabs.shown, both, "the first window shows the tab before it");

    program.close_pane_window(window);
    half_a_second(&mut program);
    assert_eq!((program.pane_window_views().len(), tab_folders(&program), &program.app().tabs.shown), (0, both, &vec![lander]), "the tab is back, and the picked tab stays");
    let back: NodeId = project_tab(&program, 1);
    tap_tab(&mut program, back, 10.0);
    half_a_second(&mut program);
    assert_eq!((shown_project(&program), page_at(&program, &rover)), (Some(rover), page_before), "with its page as it was");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A project's tab dragged out of the strip gets a window of its own, which
/// opens under the pointer and follows it. Dragged out of that window's strip,
/// its one tab moves the whole window with the pointer. Home's tab stays.
///
/// Red when a drag out of the strip leaves the tab where it was, when the
/// new window opens somewhere else than in the person's hand, or when the
/// one tab of a window dragged by the mouse does nothing.
#[test]
fn a_projects_tab_dragged_out_of_the_strip_gets_a_window() {
    let folder: PathBuf = test_folder("tab_dragged_out");
    let (lander, rover): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "Rover"));
    let mut program: Program<AppState> = shown();
    program.set_can_windows_follow_pointer(true);
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &rover, 4.0);
    // The mouse drags the tab at `tab` down, out of its strip.
    let drag_out = |program: &mut Program<AppState>, tab: NodeId, t: f64| -> PointEpx {
        let tab: RectEpx = program.ui().layout().expect("laid out").rect(tab);
        let from: PointEpx = PointEpx { x: tab.x + Epx(20.0), y: tab.center().y };
        let to: PointEpx = PointEpx { x: from.x, y: tab.bottom() + Epx(60.0) };
        for (phase, at) in [(Phase::Down, from), (Phase::Move, to)] {
            program.touch(phase, at, t);
        }
        frame(program, 1.0 / 60.0);
        to
    };
    let home: NodeId = home_tab(&program);
    let at: PointEpx = drag_out(&mut program, home, 7.0);
    assert!(program.take_windows_ask().is_none(), "Home stays");
    program.touch(Phase::Up, at, 7.1);
    half_a_second(&mut program);

    let rovers: NodeId = project_tab(&program, 1);
    let at: PointEpx = drag_out(&mut program, rovers, 9.0);
    let Some(WindowsAsk::OpenPaneWindow { id: window, options, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    assert!(options.held_at.is_some(), "the window opens in the person's hand");
    // The loop ends the press as the window opens.
    program.touch(Phase::Cancel, at, 10.0);
    half_a_second(&mut program);
    assert_eq!((tab_folders(&program), is_in_window(&program, &rover, window)), (vec![lander], true));

    let rovers: NodeId = project_tab(&program, 1);
    drag_out(&mut program, rovers, 12.0);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::FollowPointer { id: window }));
    assert!(program.take_windows_ask().is_none() && is_in_window(&program, &rover, window));
    let _ = std::fs::remove_dir_all(&folder);
}

/// A project in a window of its own has it again at the next start, and
/// projects side by side are side by side.
///
/// Red when the tabs are back behind Home's after a restart.
#[test]
fn the_tabs_are_where_they_were_at_the_next_start() {
    let folder: PathBuf = test_folder("tab_window_kept");
    let projects: [PathBuf; 3] = ["Moon Lander", "Rover", "Probe"].map(|name| project_in(&folder, name));
    let [lander, rover, probe]: &[PathBuf; 3] = &projects;
    let start = || -> Program<AppState> {
        let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(folder.join("data")), ..Start::default() }).expect("the pages can be shown");
        frame(&mut program, 0.0);
        half_a_second(&mut program);
        program
    };
    let mut program: Program<AppState> = start();
    for (at, project) in projects.iter().enumerate() {
        tap_home(&mut program, 2.0 + 2.0 * at as f64);
        open(&mut program, project, 3.0 + 2.0 * at as f64);
    }
    move_out(&mut program, rover);
    put_beside(&mut program, probe, lander);
    // Storvald closes, as its loop closes it: every live page is asked.
    assert!(program.may_close());
    program.quitting();
    drop(program);

    let mut program: Program<AppState> = start();
    let mut asks: Vec<WindowsAsk> = Vec::new();
    while let Some(ask) = program.take_windows_ask() {
        asks.push(ask);
    }
    let [WindowsAsk::OpenPaneWindow { id: window, options, .. }] = &asks[..] else { panic!("the window of the last run opens again: {asks:?}") };
    assert!(options.held_at.is_none());
    assert!(is_in_window(&program, rover, *window));
    assert_eq!(tab_folders(&program), std::slice::from_ref(lander));
    let place = |program: &Program<AppState>, project: &Path| program.ui().layout().expect("laid out").rect(pane_of(program, project));
    assert!(place(&program, probe).x > place(&program, lander).x && place(&program, probe).y == place(&program, lander).y, "Probe is beside Moon Lander's tabs");
    assert_eq!((program.app().tabs.shown.len(), shown_project(&program)), (3, Some(probe.clone())), "the one the person was in is in use");
    program.quitting();
    let _ = std::fs::remove_dir_all(&folder);
}

/// Puts the project in `folder` at the right of the one in `beside`, as the
/// person does who drags its tab there.
#[track_caller]
fn put_beside(program: &mut Program<AppState>, folder: &Path, beside: &Path) {
    let (pane, beside): (NodeId, NodeId) = (pane_of(program, folder), pane_of(program, beside));
    assert!(program.with_page(|_: &mut ShellPage, host| assert!(host.ui.move_pane_beside(pane, beside, turbodot::gogo::Side::Right))));
    half_a_second(program);
}

/// Two projects side by side: both pages are at work, a press in one makes it
/// the one in use, and the X of a tab in the title bar closes its project. Each
/// strip is in the title bar; the right one ends before the title bar's own
/// buttons.
///
/// Red when the project beside the one in use stands still, or when a key goes
/// to the other one.
#[test]
fn two_projects_show_side_by_side() {
    let folder: PathBuf = test_folder("side_by_side");
    let (lander, rover): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "Rover"));
    for project in [&lander, &rover] {
        std::fs::write(project.join("plan.txt"), "land softly\n").expect("the file is written");
    }
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &rover, 4.0);
    put_beside(&mut program, &rover, &lander);
    assert_eq!(program.app().tabs.shown, [lander.clone(), rover.clone()]);
    for project in [&lander, &rover] {
        let content: NodeId = box_of(&program, project);
        assert!(program.with_child_page(content, |page: &mut ProjectPage, host| page.open_link(host, "plan.txt".to_string())));
    }
    half_a_second(&mut program);
    for project in [&lander, &rover] {
        let content: NodeId = box_of(&program, project);
        assert!(file_page_at(&mut program, content, "plan.txt").is_some(), "the file of each shows");
    }
    let rect = |program: &Program<AppState>, node: NodeId| program.ui().layout().expect("laid out").rect(node);
    let strips: [RectEpx; 2] = [&lander, &rover].map(|project| rect(&program, program.ui().strip_of_pane(pane_of(&program, project)).expect("a strip")));
    assert!(strips.iter().all(|strip| strip.y == Epx(0.0)) && strips[1].x > strips[0].right(), "{strips:?}");
    assert!(strips[1].right() < rect(&program, SHELL.own_build).x && strips[0].right() > rect(&program, pane_of(&program, &lander)).right() - Epx(1.0), "{strips:?}");

    // A press in a page makes its project the one in use: Ctrl+W closes its file.
    let open_files = |program: &Program<AppState>| [&lander, &rover].map(|project| program.child_page::<ProjectPage>(box_of(program, project)).map(|page| page.open_files().len()));
    let landers: RectEpx = rect(&program, pane_of(&program, &lander));
    let in_lander: PointEpx = PointEpx { x: landers.right() - Epx(60.0), y: landers.center().y };
    tap_at(&mut program, in_lander, 8.0);
    assert_eq!(shown_project(&program), Some(lander.clone()));
    program.key(Key::Char('w'), Mods::CTRL);
    half_a_second(&mut program);
    assert_eq!(open_files(&program), [Some(0), Some(1)]);

    // The X of Rover's tab, in the title bar: its project closes, and Moon
    // Lander has the window again.
    let rovers: NodeId = project_tab(&program, 1);
    let close: NodeId = program.ui().page.descendants(rovers).find(|node| program.ui().page.nodes[node.index()].kind == Kind::Button).expect("its X");
    let at: PointEpx = rect(&program, close).center();
    tap_at(&mut program, at, 9.0);
    half_a_second(&mut program);
    assert_eq!((program.app().tabs.projects.len(), &program.app().tabs.shown), (1, &vec![lander.clone()]));
    assert_eq!(rect(&program, pane_of(&program, &lander)).w, WINDOW_SIZE_EPX.w);
    let _ = std::fs::remove_dir_all(&folder);
}

/// The button in the corner of a project's page hides its tree and shows it
/// again. It stays in its place over whichever tabs are there, which start at
/// its right, and the next start has the tree as the person left it.
///
/// Red when the tree cannot be brought back, when a tab lies under the button,
/// or when a hidden tree is there again after a restart.
#[test]
fn a_button_hides_the_tree_and_shows_it_again() {
    let folder: PathBuf = test_folder("tree_button");
    let lander: PathBuf = project_in(&folder, "Moon Lander");
    std::fs::write(lander.join("plan.txt"), "land softly\n").expect("the file is written");
    let start = || -> Program<AppState> {
        let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(folder.join("data")), ..Start::default() }).expect("the pages can be shown");
        frame(&mut program, 0.0);
        half_a_second(&mut program);
        program
    };
    let mut program: Program<AppState> = start();
    open(&mut program, &lander, 2.0);
    let in_lander: NodeId = box_of(&program, &lander);
    assert!(program.with_child_page(in_lander, |page: &mut ProjectPage, host| page.open_link(host, "plan.txt".to_string())));
    half_a_second(&mut program);
    let rect = |program: &Program<AppState>, node: NodeId| content(program).layout().expect("laid out").rect(node);
    let strip_of = |program: &Program<AppState>, pane: NodeId| rect(program, content(program).strip_of_pane(pane).expect("a strip"));
    let file = |program: &Program<AppState>| content(program).row_for_key(PROJECT.panes, &ItemKey::from("plan.txt")).expect("the file's pane");
    let is_lit = |program: &Program<AppState>| content(program).is_checked(PROJECT.tree_button);
    let press = |program: &mut Program<AppState>, t: f64| {
        let at: PointEpx = rect(program, PROJECT.tree_button).center();
        tap_at(program, at, t);
        half_a_second(program);
    };
    let room: RectEpx = rect(&program, PROJECT.tree_button_room);
    assert_eq!((strip_of(&program, PROJECT.side_pane).x, strip_of(&program, PROJECT.side_pane).h), (room.right(), room.h), "the tree's tab starts beside the button");
    assert!(is_lit(&program) && strip_of(&program, file(&program)).x > room.right() + Epx(100.0));

    press(&mut program, 6.0);
    assert!(!is_lit(&program) && content(&program).is_pane_hidden(PROJECT.side_pane));
    assert_eq!((rect(&program, file(&program)).w, strip_of(&program, file(&program)).x), (WINDOW_SIZE_EPX.w, room.right()), "the file has the width, and its tab starts beside the button");
    program.app_mut().set_zoom(storvald::zoom_parts::TABS, 1.5);
    for _ in 0..60 {
        frame(&mut program, 1.0 / 60.0);
    }
    let larger: RectEpx = rect(&program, PROJECT.tree_button_room);
    assert!(larger.h > room.h && (strip_of(&program, file(&program)).x - larger.right()).0.abs() < 0.1, "with larger tabs too: {:?}, {larger:?}", strip_of(&program, file(&program)));
    program.app_mut().set_zoom(storvald::zoom_parts::TABS, 1.0);
    for _ in 0..60 {
        frame(&mut program, 1.0 / 60.0);
    }
    assert_eq!(rect(&program, PROJECT.tree_button_room), room, "in the same place");
    program.quitting();

    let mut program: Program<AppState> = start();
    assert!(!is_lit(&program) && content(&program).is_pane_hidden(PROJECT.side_pane), "as it was left");
    press(&mut program, 3.0);
    assert!(is_lit(&program) && rect(&program, PROJECT.side_pane).w > Epx(100.0));
    assert_eq!(rect(&program, file(&program)).w.0, WINDOW_SIZE_EPX.w.0 - rect(&program, PROJECT.side_pane).w.0 - 1.0);
    program.quitting();
    let _ = std::fs::remove_dir_all(&folder);
}

/// The X of a project under another, whose tab is in no title bar, puts the tab
/// back behind Home's: the project stays open.
///
/// Red when a project closes from a strip that is not the window's top one.
#[test]
fn the_x_of_a_project_under_another_puts_it_back_at_the_top() {
    let folder: PathBuf = test_folder("under_another");
    let (lander, rover): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "Rover"));
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &rover, 4.0);
    let (below, above): (NodeId, NodeId) = (pane_of(&program, &rover), pane_of(&program, &lander));
    assert!(program.with_page(|_: &mut ShellPage, host| assert!(host.ui.move_pane_beside(below, above, turbodot::gogo::Side::Bottom))));
    half_a_second(&mut program);
    assert_eq!(tab_folders(&program), std::slice::from_ref(&lander));
    let rovers: RectEpx = program.ui().layout().expect("laid out").rect(project_tab(&program, 1));
    assert!(rovers.y > Epx(100.0), "{rovers:?}");
    let t: f64 = 6.0;
    program.mouse_button(Buttons::MIDDLE, true, rovers.center(), t, Mods::NONE);
    program.mouse_button(Buttons::MIDDLE, false, rovers.center(), t + 0.04, Mods::NONE);
    half_a_second(&mut program);
    assert_eq!((tab_folders(&program), program.app().tabs.projects.len()), (vec![lander, rover], 2));
    let _ = std::fs::remove_dir_all(&folder);
}

/// Where one window alone can show (a PC whose GPU is refused), a tab
/// dragged out of the strip stays in it.
///
/// Red when the tab's window opens as a page over Storvald's own.
#[test]
fn where_one_window_shows_a_tab_stays_in_its_strip() {
    let folder: PathBuf = test_folder("tab_one_window");
    let (lander, rover): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "Rover"));
    let mut program: Program<AppState> = shown();
    program.set_shows_one_window(true);
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &rover, 4.0);
    assert!(program.with_page(|shell: &mut ShellPage, host| shell.move_project_into_new_window(host, &rover)));
    for _ in 0..10 {
        frame(&mut program, 1.0 / 60.0);
    }
    assert!(program.take_windows_ask().is_none());
    assert_eq!((tab_folders(&program), shown_project(&program), program.depth()), (vec![lander, rover.clone()], Some(rover), 1));
    let _ = std::fs::remove_dir_all(&folder);
}

/// Picks `words` in the menu that a right click at `at` opens, in the window
/// whose turn it is, at second `t`.
#[track_caller]
fn pick_in_menu_at(program: &mut Program<AppState>, at: PointEpx, words: &str, t: f64) {
    let click = |program: &mut Program<AppState>, button: Buttons, at: PointEpx, t: f64| {
        program.mouse_button(button, true, at, t, Mods::NONE);
        program.mouse_button(button, false, at, t + 0.05, Mods::NONE);
        for _ in 0..2 {
            program.frame_window_pages(WINDOW_SIZE_EPX, 1.0 / 60.0);
        }
    };
    click(program, Buttons::SECONDARY, at, t);
    let ui: &PageUi = program.ui();
    assert!(ui.runtime.is_menu_open(), "a right click opens the tab's menu");
    let look = ui.runtime.resolved();
    let is_drawn = |node: NodeId| {
        let mut at: NodeId = node;
        while at != NO_NODE {
            if look.gone(&ui.page, at) {
                return false;
            }
            at = ui.page.declared_parent(at);
        }
        true
    };
    let lines: Vec<(String, RectEpx)> = ui.page.node_ids().filter(|node| ui.page.nodes[node.index()].kind == Kind::MenuItem && is_drawn(*node)).map(|node| (ui.text_of(node).unwrap_or_default().to_string(), ui.layout().expect("laid out").rect(node))).collect();
    let Some((_, line)) = lines.iter().find(|(of, _)| of == words) else { panic!("no `{words}` in {:?}", lines.iter().map(|(of, _)| of).collect::<Vec<_>>()) };
    click(program, Buttons::PRIMARY, line.center(), t + 0.5);
}

/// A right click on a project's tab offers "Move into new window". The X of the
/// tab in that window puts it back behind Home's tabs with its page as it is,
/// and the window it left with no tab closes.
///
/// Needed because a drag out of the strip takes a mouse, and nothing but
/// closing the whole window brought a tab back.
///
/// Red when the line of the menu does nothing, when the window opens in the
/// person's hand as after a drag, when the X there closes the project, or when
/// the project's page is made again.
#[test]
fn a_tabs_menu_moves_it_into_a_window_and_its_x_puts_it_back() {
    let folder: PathBuf = test_folder("tab_menu");
    let (lander, rover): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "Rover"));
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &rover, 4.0);
    let page_before: *const ProjectPage = page_at(&program, &rover);

    let rovers_tab: RectEpx = program.ui().layout().expect("laid out").rect(project_tab(&program, 1));
    pick_in_menu_at(&mut program, PointEpx { x: rovers_tab.x + Epx(24.0), y: rovers_tab.center().y }, "Move into new window", 9.0);
    let Some(WindowsAsk::OpenPaneWindow { id: window, options, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    assert_eq!((options.held_at, options.size), (None, WINDOW_SIZE_EPX), "no hand holds it");
    half_a_second(&mut program);
    assert_eq!((tab_folders(&program), is_in_window(&program, &rover, window), page_at(&program, &rover)), (vec![lander.clone()], true, page_before));

    let tab: NodeId = project_tab(&program, 1);
    let close: NodeId = program.ui().page.descendants(tab).find(|node| program.ui().page.nodes[node.index()].kind == Kind::Button).expect("its X");
    let at: PointEpx = program.ui().layout().expect("laid out").rect(close).center();
    tap_at(&mut program, at, 12.0);
    half_a_second(&mut program);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: window }), "the window with no tab left closes");
    assert_eq!((tab_folders(&program), &program.app().tabs.shown), (vec![lander.clone(), rover.clone()], &vec![lander]), "behind the tabs there, and the picked one stays");
    assert_eq!(page_at(&program, &rover), page_before, "with its page as it was");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A pane of a project that goes into a pane window gets a window of the
/// program. That window stays on the screen when another project's tab is
/// picked, and closing it puts the pane back.
///
/// Red when a file a person put on a second monitor leaves it as they pick
/// another project, or when the pane is gone with its window.
#[test]
fn a_projects_pane_gets_a_window_that_stays_when_another_tab_is_picked() {
    let folder: PathBuf = test_folder("pane_window");
    let (lander, rover): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "Rover"));
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &rover, 4.0);
    while program.take_windows_ask().is_some() {}
    let side = |program: &Program<AppState>| -> RectEpx { content(program).layout().expect("laid out").rect(PROJECT.side_pane) };
    let in_dock: RectEpx = side(&program);
    // By code: a drag keeps the last pane a Dock shows, and a project with no
    // file open shows this one alone.
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_to_window(PROJECT.side_pane, in_dock.size()).is_some())));
    frame(&mut program, 1.0 / 60.0);
    let Some(WindowsAsk::OpenPaneWindow { id: window, of, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    assert_eq!(of, WindowId::FIRST, "of the first window's page");
    frame(&mut program, 1.0 / 60.0);
    frame(&mut program, 1.0 / 60.0);
    assert!(program.is_pane_window_shown(window));
    assert!(side(&program).x >= Epx(turbodot::gogo::dock::PANE_WINDOWS_APART_EPX), "the pane lies in its pane window: {:?}", side(&program));

    // Another project's tab: Rover's page is behind it, and the window of
    // its pane stays on the screen.
    let landers_tab: NodeId = project_tab(&program, 0);
    tap_tab(&mut program, landers_tab, 6.0);
    for _ in 0..4 {
        frame(&mut program, 1.0 / 60.0);
    }
    assert!(program.child_page::<ProjectPage>(shown_box(&program)).is_some_and(|page| page.folder() == lander), "the other project's tab shows");
    assert!(program.is_pane_window_shown(window) && program.pane_window_view(window).is_some(), "Rover's pane keeps its window");
    let rovers_tab: NodeId = project_tab(&program, 1);
    tap_tab(&mut program, rovers_tab, 7.0);
    for _ in 0..4 {
        frame(&mut program, 1.0 / 60.0);
    }
    assert!(program.child_page::<ProjectPage>(shown_box(&program)).is_some_and(|page| page.folder() == rover), "Rover's tab shows again");
    assert!(program.is_pane_window_shown(window) && side(&program).x >= Epx(turbodot::gogo::dock::PANE_WINDOWS_APART_EPX), "its pane still in its window: {:?}", side(&program));

    // The person closes the window.
    program.close_pane_window(window);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: window }));
    frame(&mut program, 1.0 / 60.0);
    frame(&mut program, 1.0 / 60.0);
    assert_eq!(side(&program), in_dock, "back where it was");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A project's pane window opens again at the next start of Storvald, where
/// the person left it and as large.
///
/// Red when a pane a person put on a second monitor is back in the first
/// window after a restart.
#[test]
fn a_projects_pane_window_opens_again_at_the_next_start() {
    use turbodot::gogo::dock::{DesktopPoint, PANE_WINDOWS_APART_EPX};
    const LEFT_AT: DesktopPoint = DesktopPoint { x: 2100, y: -40 };
    let folder: PathBuf = test_folder("pane_window_kept");
    let (lander, rover): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "Rover"));
    let start = || -> Program<AppState> {
        let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(folder.join("data")), ..Start::default() }).expect("the pages can be shown");
        frame(&mut program, 0.0);
        for _ in 0..60 {
            frame(&mut program, 1.0 / 60.0);
        }
        program
    };
    let side = |program: &Program<AppState>| -> RectEpx { content(program).layout().expect("laid out").rect(PROJECT.side_pane) };
    // The window the program asks for, after the frames that lay its pane out.
    let asked = |program: &mut Program<AppState>| -> Option<(WindowId, Option<DesktopPoint>, (Epx, Epx))> {
        let mut found = None;
        for _ in 0..4 {
            frame(program, 1.0 / 60.0);
            while let Some(ask) = program.take_windows_ask() {
                if let WindowsAsk::OpenPaneWindow { id, options, at_desktop, .. } = ask {
                    found = Some((id, at_desktop, (options.size.w, options.size.h)));
                }
            }
        }
        found
    };
    let mut program: Program<AppState> = start();
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &rover, 4.0);
    while program.take_windows_ask().is_some() {}
    let size: (Epx, Epx) = (Epx(320.0), Epx(480.0));
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_to_window(PROJECT.side_pane, turbodot::gogo::SizeEpx { w: size.0, h: size.1 }).is_some())));
    let Some((window, None, _)) = asked(&mut program) else { panic!("the program asks for a window, at no place yet") };
    // The person moves the window, as the loop tells it.
    program.set_pane_window_desktop_place(window, Some(LEFT_AT));

    // Storvald closes, as its loop closes it, and starts again.
    assert!(program.may_close());
    program.quitting();
    drop(program);
    let mut program: Program<AppState> = start();
    read_to_the_end(&mut program);
    let Some((_, at, kept_size)) = asked(&mut program) else { panic!("the pane window of the last run opens again") };
    assert_eq!((at, kept_size), (Some(LEFT_AT), size));
    assert!(side(&program).x >= Epx(PANE_WINDOWS_APART_EPX), "the pane lies in its window: {:?}", side(&program));
    program.quitting();
    let _ = std::fs::remove_dir_all(&folder);
}

/// A program on a project whose side pane is in a window of its own, 320 by
/// 480 epx, with that window's id.
fn with_side_pane_in_a_window(folder: &Path) -> (Program<AppState>, WindowId) {
    let lander: PathBuf = project_in(folder, "Moon Lander");
    let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(folder.join("data")), ..Start::default() }).expect("the pages can be shown");
    frame(&mut program, 0.0);
    open(&mut program, &lander, 2.0);
    while program.take_windows_ask().is_some() {}
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_to_window(PROJECT.side_pane, turbodot::gogo::SizeEpx { w: Epx(320.0), h: Epx(480.0) }).is_some())));
    let mut window: Option<WindowId> = None;
    for _ in 0..4 {
        frame(&mut program, 1.0 / 60.0);
        while let Some(ask) = program.take_windows_ask() {
            if let WindowsAsk::OpenPaneWindow { id, .. } = ask {
                window = Some(id);
            }
        }
    }
    (program, window.expect("the program asks for the pane's window"))
}

/// A project's pane in a window of its own has Storvald's title bar: the
/// pane's tab sits in it, the free room beside the tab moves the window,
/// and the bar's close button puts the pane back among the project's panes
/// and closes that window alone.
///
/// Red when a pane's window shows the plain bar gogo draws, with other
/// buttons than Storvald's other windows have, when the bar repeats the
/// pane's name over its tab, or when its close button closes Storvald.
#[test]
fn a_projects_pane_window_has_storvalds_title_bar() {
    let folder: PathBuf = test_folder("pane_window_bar");
    let (mut program, window) = with_side_pane_in_a_window(&folder);
    // The bar is 36 epx high; its three buttons, 46 epx each, end it.
    let corner: Epx = Epx(turbodot::gogo::dock::PANE_WINDOWS_APART_EPX);
    let tab: RectEpx = {
        let page = &content(&program).page;
        let tab = page.children(PROJECT.side_pane).find(|child| page.nodes[*child].kind == turbodot::gogo::page::Kind::Tab).expect("the pane's tab");
        content(&program).layout().expect("laid out").rect(tab)
    };
    assert!(tab.x == Epx(corner.0 + 10.0) && tab.y == Epx(8.0) && tab.bottom() == Epx(36.0) && tab.right() < Epx(corner.0 + 160.0), "the pane's tab is in the bar: {tab:?}");
    let in_window = |x: f32, y: f32| PointEpx::new(x - corner.0, y);
    assert_eq!(program.pane_window_title_bar_part_at(window, in_window(tab.center().x.0, tab.center().y.0)), None, "the tab takes its own press");
    // The buttons for a new chat and a new terminal end the tabs' strip.
    assert_eq!(program.pane_window_title_bar_part_at(window, PointEpx::new(117.0, 17.0)), Some(TitleBarPart::MovesWindow), "the free room beside the tab");
    assert_eq!(program.pane_window_title_bar_part_at(window, PointEpx::new(165.0, 17.0)), None, "the button for a new terminal takes its own press");
    assert_eq!(program.pane_window_title_bar_part_at(window, PointEpx::new(320.0 - 69.0, 17.0)), Some(TitleBarPart::Maximize));
    assert_eq!(program.pane_window_title_bar_part_at(window, PointEpx::new(320.0 - 23.0, 17.0)), None, "the close button takes its own press");
    assert_eq!(program.pane_window_title_bar_part_at(window, PointEpx::new(120.0, 40.0)), None, "under the bar: the pane");
    let side = |program: &Program<AppState>| -> RectEpx { content(program).layout().expect("laid out").rect(PROJECT.side_pane) };
    assert_eq!((side(&program).x, side(&program).y), (corner, Epx(36.0)), "under the bar, with no second row for its tab");

    // The close button, as the loop sends the press: from the page's corner.
    let on_close: PointEpx = PointEpx::new(corner.0 + 320.0 - 23.0, 17.0);
    program.touch(Phase::Down, on_close, 5.0);
    program.touch(Phase::Up, on_close, 5.1);
    frame(&mut program, 1.0 / 60.0);
    let mut asks: Vec<WindowsAsk> = Vec::new();
    while let Some(ask) = program.take_windows_ask() {
        asks.push(ask);
    }
    assert_eq!(asks, vec![WindowsAsk::Close { id: window }], "the pane's window closes");
    assert_eq!(program.take_platform_ask(), None, "Storvald's own window is asked nothing");
    frame(&mut program, 1.0 / 60.0);
    assert!(side(&program).x < corner, "the pane is back among the project's panes: {:?}", side(&program));
    program.quitting();
    let _ = std::fs::remove_dir_all(&folder);
}

/// The window of a project's pane, drawn on a real GPU: Storvald's bar
/// with the pane's tab and the three window buttons, over the pane. Leaves a picture at `target/pictures/pane_window_bar.png`
/// to look at.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_projects_pane_window_is_drawn_with_storvalds_title_bar() {
    let folder: PathBuf = test_folder("pane_window_bar_drawn");
    let (mut program, window) = with_side_pane_in_a_window(&folder);
    for _ in 0..30 {
        frame(&mut program, 1.0 / 60.0);
    }
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let picture: Picture = gpu.draw_pane_window(&mut program, window).expect("the pane's window is drawn");
    let pictures: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures");
    picture.save_png(&Path::new(pictures).join("pane_window_bar.png")).expect("the picture is saved");
    // The bar's own color fills its free room, and letters and signs are
    // drawn in it.
    let free: [u8; 4] = picture.at(200, 17);
    let inked: usize = (0..34).flat_map(|y| (0..picture.width).map(move |x| (x, y))).filter(|&(x, y)| picture.at(x, y) != free).count();
    assert!(free[3] == 0xFF && inked > 150, "the bar has a color of its own, and {inked} pixels of name and signs");
    program.quitting();
    let _ = std::fs::remove_dir_all(&folder);
}

/// A project whose tab was closed opens as its page was left: here, with its
/// pane in a window of its own where the person left that window. Also when
/// Storvald started again between the close and the open.
///
/// Red when a project's tree that a person put on a second monitor is back
/// in the first window after the project's tab was closed and the project
/// opened again.
#[test]
fn a_project_closed_and_opened_again_is_as_it_was_left() {
    use turbodot::gogo::dock::{DesktopPoint, PANE_WINDOWS_APART_EPX};
    const LEFT_AT: DesktopPoint = DesktopPoint { x: 2100, y: -40 };
    let folder: PathBuf = test_folder("closed_project_kept");
    let (lander, rover): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "Rover"));
    let start = || -> Program<AppState> {
        let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(folder.join("data")), ..Start::default() }).expect("the pages can be shown");
        frame(&mut program, 0.0);
        for _ in 0..60 {
            frame(&mut program, 1.0 / 60.0);
        }
        program
    };
    let side = |program: &Program<AppState>| -> RectEpx { content(program).layout().expect("laid out").rect(PROJECT.side_pane) };
    // The pane window the program asks for in the next frames.
    let asked = |program: &mut Program<AppState>| -> Option<(WindowId, Option<DesktopPoint>, (Epx, Epx))> {
        let mut found = None;
        for _ in 0..4 {
            frame(program, 1.0 / 60.0);
            while let Some(ask) = program.take_windows_ask() {
                if let WindowsAsk::OpenPaneWindow { id, options, at_desktop, .. } = ask {
                    found = Some((id, at_desktop, (options.size.w, options.size.h)));
                }
            }
        }
        found
    };
    // Closes Rover's tab, the second, by its button.
    let close_rover = |program: &mut Program<AppState>, t: f64| {
        let rovers_tab: NodeId = project_tab(program, 1);
        let close: NodeId = program.ui().page.descendants(rovers_tab).find(|node| program.ui().page.nodes[node.index()].kind == Kind::Button).expect("a project's tab has a close button");
        program.tap(close, t);
        frame(program, 1.0 / 60.0);
        assert_eq!(tab_folders(program), vec![lander.clone()]);
    };
    let mut program: Program<AppState> = start();
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &rover, 4.0);
    while program.take_windows_ask().is_some() {}
    let size: (Epx, Epx) = (Epx(320.0), Epx(480.0));
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_to_window(PROJECT.side_pane, turbodot::gogo::SizeEpx { w: size.0, h: size.1 }).is_some())));
    let Some((window, None, _)) = asked(&mut program) else { panic!("the program asks for a window, at no place yet") };
    // The person moves the window, as the loop tells it.
    program.set_pane_window_desktop_place(window, Some(LEFT_AT));

    close_rover(&mut program, 6.0);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: window }), "the pane's window closes with its project");
    tap_home(&mut program, 7.0);
    open(&mut program, &rover, 8.0);
    let Some((again, at, kept_size)) = asked(&mut program) else { panic!("Rover's pane has its window again") };
    assert_eq!((at, kept_size), (Some(LEFT_AT), size), "where it was, as large as it was");
    assert!(side(&program).x >= Epx(PANE_WINDOWS_APART_EPX), "the pane lies in its window: {:?}", side(&program));
    assert!(program.is_pane_window_shown(again));

    // Closed again, and Storvald starts again before Rover is opened.
    close_rover(&mut program, 10.0);
    assert!(program.may_close());
    program.quitting();
    drop(program);
    let mut program: Program<AppState> = start();
    assert_eq!(tab_folders(&program), vec![lander.clone()]);
    tap_home(&mut program, 2.0);
    open(&mut program, &rover, 3.0);
    let Some((_, at, kept_size)) = asked(&mut program) else { panic!("Rover's pane has its window after a restart too") };
    assert_eq!((at, kept_size), (Some(LEFT_AT), size));
    program.quitting();
    let _ = std::fs::remove_dir_all(&folder);
}

/// A project's window let go over the strip of another window joins it: its tab
/// goes into the strip where the pointer is, shows there with its page as it
/// is, and the window closes. While it is held there, a line shows where the
/// tab goes.
///
/// Red when a tab's window dropped on a strip stays a window, when its tab
/// lands at the strip's end, or when its project's page is made again.
#[test]
fn a_projects_window_dropped_on_a_strip_joins_it() {
    use turbodot::gogo::draw::Draw;
    let folder: PathBuf = test_folder("tab_window_dropped");
    let projects: [PathBuf; 3] = ["Moon Lander", "Rover", "Probe"].map(|name| project_in(&folder, name));
    let [lander, rover, probe]: &[PathBuf; 3] = &projects;
    let mut program: Program<AppState> = shown();
    for (at, project) in projects.iter().enumerate() {
        tap_home(&mut program, 2.0 + 2.0 * at as f64);
        open(&mut program, project, 3.0 + 2.0 * at as f64);
    }
    let pages: [*const ProjectPage; 3] = projects.each_ref().map(|project| page_at(&program, project));
    let (rovers, probes): (WindowId, WindowId) = (move_out(&mut program, rover), move_out(&mut program, probe));
    while program.take_windows_ask().is_some() {}

    // Probe's window, held over the strip of Rover's, left of Rover's tab, and
    // let go there.
    let tab: RectEpx = program.ui().layout().expect("laid out").rect(project_tab(&program, 1));
    let left_of_tab: PointEpx = PointEpx { x: tab.x + Epx(4.0), y: tab.center().y };
    let line = |program: &Program<AppState>| if let Some(Draw::Line { rect, .. }) = program.ui().runtime.drop_mark(&program.ui().page) { Some(rect) } else { None };
    assert!(program.show_pane_window_landing(probes, Some(left_of_tab)), "a drop there goes into the strip");
    let at: RectEpx = line(&program).expect("a line where the tab goes");
    assert!((at.center().x - tab.x).0.abs() <= 12.0, "at the left of Rover's tab: {at:?} {tab:?}");
    assert!(!program.show_pane_window_landing(probes, None));
    assert_eq!(line(&program), None, "moved off");
    assert!(program.drop_pane_window(probes, left_of_tab));
    half_a_second(&mut program);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: probes }), "the window whose tab left closes");
    assert!([rover, probe].into_iter().all(|project| is_in_window(&program, project, rovers)));
    let x_of = |program: &Program<AppState>, at: usize| program.ui().layout().expect("laid out").rect(project_tab(program, at)).x;
    assert!(x_of(&program, 2) < x_of(&program, 1), "Probe's tab is the first there");
    assert_eq!((tab_folders(&program), shown_project(&program)), (vec![lander.clone()], Some(probe.clone())));

    let landers_tab: RectEpx = program.ui().layout().expect("laid out").rect(project_tab(&program, 0));
    let right_of_tab: PointEpx = PointEpx { x: landers_tab.right() - Epx(14.0), y: landers_tab.center().y };
    // Let go there: both tabs follow Moon Lander's.
    assert!(program.drop_pane_window(rovers, right_of_tab));
    half_a_second(&mut program);
    assert_eq!((program.pane_window_views().len(), tab_folders(&program)), (0, vec![lander.clone(), probe.clone(), rover.clone()]));
    assert_eq!(shown_project(&program), Some(probe.clone()), "the tab that showed in its window shows here");
    assert_eq!(projects.each_ref().map(|project| page_at(&program, project)), pages, "with its page as it was");
    let _ = std::fs::remove_dir_all(&folder);
}

/// The address of the page that shows the open file at `path` in the page of
/// the project under `content`, a box of the page on top of the window in
/// turn. `None`: no pane has that path, or its pane shows no page.
fn file_page_at(program: &mut Program<AppState>, content: impl turbodot::gogo::NodeName, path: &str) -> Option<*const storvald::file_page::FilePage> {
    let pane: NodeId = program.child_page_ui(content)?.row_for_key(PROJECT.panes, &ItemKey::from(path))?;
    let mut at: Option<*const storvald::file_page::FilePage> = None;
    program.with_child_page(content, |_: &mut ProjectPage, host| {
        host.with_child_page(PROJECT.open_files.at(pane).content, |file: &mut storvald::file_page::FilePage, _| at = Some(std::ptr::from_ref(file)));
    });
    at
}

/// A file of one project, let go in its pane's window over the panes of
/// another project, is a guest there, where the mark showed, with the page
/// that showed it before. Its own project, which has a window of its own, has no
/// pane of it, and its pane's window closes. In that window the file goes back
/// to its own project.
///
/// Red when a file dragged from one project into another project's panes
/// stays where it was, or opens there anew: without what was typed in it,
/// its caret and its place.
#[test]
fn a_file_let_go_over_another_projects_panes_is_open_there() {
    let folder: PathBuf = test_folder("file_from_outside");
    let (lander, rover): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "Rover"));
    std::fs::write(rover.join("notes.txt"), "to the crater\n").expect("the file is written");
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &rover, 4.0);
    let rovers: WindowId = move_out(&mut program, &rover);

    // Rover opens its file, and its pane goes into a window of its own.
    let in_rover: NodeId = box_of(&program, &rover);
    assert!(program.with_child_page(in_rover, |page: &mut ProjectPage, host| page.open_link(host, "notes.txt".to_string())));
    half_a_second(&mut program);
    let before: *const storvald::file_page::FilePage = file_page_at(&mut program, in_rover, "notes.txt").expect("Rover's file has its page");
    assert!(program.with_child_page(in_rover, |_: &mut ProjectPage, host| {
        let pane: NodeId = host.ui.row_for_key(PROJECT.panes, &ItemKey::from("notes.txt")).expect("the file's pane");
        assert!(host.ui.move_pane_to_window(pane, turbodot::gogo::SizeEpx { w: Epx(400.0), h: Epx(300.0) }).is_some());
    }));
    let held: WindowId = asked_window(&mut program);
    half_a_second(&mut program);
    assert!(program.is_page_of_pane_window_seen_in(held, rovers) && !program.is_page_of_pane_window_seen_in(held, WindowId::FIRST), "Rover takes its file back in the window it is in");

    // Held over the right of Moon Lander's panes, in the first window.
    let in_lander: NodeId = box_of(&program, &lander);
    let panes: RectEpx = program.child_page_ui(in_lander).expect("Moon Lander's page").layout().expect("laid out").rect(PROJECT.panes);
    let over: PointEpx = PointEpx { x: panes.right() - Epx(30.0), y: panes.center().y };
    let has_mark = |program: &Program<AppState>| program.child_page_ui(in_lander).is_some_and(|ui| ui.runtime.drop_mark(&ui.page).is_some());
    assert!(program.show_outside_pane_landing(held, Some(over)), "Moon Lander's panes take it");
    assert!(has_mark(&program), "and show where");
    assert!(program.drop_pane_window_outside(held, over));
    half_a_second(&mut program);

    let guest: String = guest_path(&rover, "notes.txt");
    let open_files = |program: &Program<AppState>, content: NodeId| program.child_page::<ProjectPage>(content).expect("a project's page").open_files().to_vec();
    assert_eq!((open_files(&program, in_lander), open_files(&program, in_rover)), (vec![guest.clone()], Vec::new()), "a guest in Moon Lander, and in Rover no more");
    assert_eq!(file_page_at(&mut program, in_lander, &guest), Some(before), "the page that showed the file in Rover shows it here");
    assert!(!has_mark(&program));
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: held }), "the pane's window has no pane left");
    let _ = std::fs::remove_dir_all(&folder);
}

/// A file of one project, let go in its pane's window over the window of
/// another project's file, is a tab in that window: also while the other
/// project is behind a tab, its file's window still on the screen. Its own
/// project has it open no more, and its pane's window closes.
///
/// Red when a person cannot put files of two projects into one window:
/// the window let go over the other stays a window of its own.
#[test]
fn a_file_let_go_over_another_projects_file_window_is_a_tab_there() {
    use turbodot::gogo::dock::PANE_WINDOWS_APART_EPX;
    const PANE_SIZE: turbodot::gogo::SizeEpx = turbodot::gogo::SizeEpx { w: Epx(400.0), h: Epx(300.0) };
    let folder: PathBuf = test_folder("file_into_file_window");
    let (lander, rover): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "Rover"));
    std::fs::write(lander.join("plan.txt"), "land softly\n").expect("the file is written");
    std::fs::write(rover.join("notes.txt"), "to the crater\n").expect("the file is written");
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &rover, 4.0);
    let frames = |program: &mut Program<AppState>| {
        for _ in 0..30 {
            frame(program, 1.0 / 60.0);
        }
    };
    // The project whose tab shows opens `file`, and its pane goes into a
    // window of its own.
    let file_in_window = |program: &mut Program<AppState>, file: &str| -> WindowId {
        assert!(program.with_child_page(shown_box(program), |page: &mut ProjectPage, host| page.open_link(host, file.to_string())));
        frames(program);
        while program.take_windows_ask().is_some() {}
        assert!(program.with_child_page(shown_box(program), |_: &mut ProjectPage, host| {
            let pane: NodeId = host.ui.row_for_key(PROJECT.panes, &ItemKey::from(file)).expect("the file's pane");
            assert!(host.ui.move_pane_to_window(pane, PANE_SIZE).is_some());
        }));
        frames(program);
        let Some(WindowsAsk::OpenPaneWindow { id, .. }) = program.take_windows_ask() else { panic!("the program asks for the pane's window") };
        id
    };
    let held: WindowId = file_in_window(&mut program, "notes.txt");
    let in_rover: NodeId = box_of(&program, &rover);
    let before: *const storvald::file_page::FilePage = file_page_at(&mut program, in_rover, "notes.txt").expect("Rover's file has its page");
    let landers_tab: NodeId = project_tab(&program, 0);
    tap_tab(&mut program, landers_tab, 6.0);
    frames(&mut program);
    let target: WindowId = file_in_window(&mut program, "plan.txt");
    let rovers_tab: NodeId = project_tab(&program, 1);
    tap_tab(&mut program, rovers_tab, 8.0);
    frames(&mut program);
    assert!(program.child_page::<ProjectPage>(shown_box(&program)).is_some_and(|page| page.folder() == rover), "Rover's tab shows, Moon Lander is behind it");
    assert!(program.is_pane_window_shown(held) && program.is_pane_window_shown(target), "each file keeps its window");
    assert!(program.is_page_of_pane_window_seen_in(held, WindowId::FIRST) && !program.is_page_of_pane_window_seen_in(target, WindowId::FIRST), "the first window shows Rover's page alone");

    // Rover's file held over Moon Lander's file, in that file's window.
    let corner: PointEpx = program.pane_window_view(target).expect("Moon Lander's file has a window").place.origin();
    let over: PointEpx = PointEpx { x: corner.x + Epx(200.0), y: corner.y + Epx(150.0) };
    assert!(program.show_outside_pane_landing(held, Some(over)), "Moon Lander's page takes it, behind Rover's tab");
    assert!(!program.show_outside_pane_landing(held, None));
    assert!(program.drop_pane_window_outside(held, over));
    frames(&mut program);
    let mut asks: Vec<WindowsAsk> = Vec::new();
    while let Some(ask) = program.take_windows_ask() {
        asks.push(ask);
    }
    assert_eq!(asks, [WindowsAsk::Close { id: held }], "Rover's file has left its window; Moon Lander's keeps its own");
    assert_eq!(program.child_page::<ProjectPage>(shown_box(&program)).expect("Rover's page").open_files().to_vec(), Vec::<String>::new(), "open in Rover no more");

    let landers_tab: NodeId = project_tab(&program, 0);
    tap_tab(&mut program, landers_tab, 10.0);
    frames(&mut program);
    let guest: String = guest_path(&rover, "notes.txt");
    assert_eq!(program.child_page::<ProjectPage>(shown_box(&program)).expect("Moon Lander's page").open_files(), ["plan.txt".to_string(), guest.clone()], "a guest in Moon Lander");
    let in_lander: NodeId = box_of(&program, &lander);
    assert_eq!(file_page_at(&mut program, in_lander, &guest), Some(before), "the page that showed the file in Rover shows it here");
    let pane: NodeId = content(&program).row_for_key(PROJECT.panes, &ItemKey::from(guest.as_str())).expect("the file's pane");
    let place: RectEpx = content(&program).layout().expect("laid out").rect(pane);
    assert!(place.x >= Epx(PANE_WINDOWS_APART_EPX) && place.w > Epx(0.0), "the pane shows in the window of Moon Lander's file: {place:?}");
    let _ = std::fs::remove_dir_all(&folder);
}

/// Ctrl+W in a project's own window, with no file open there: the tab goes back
/// behind Home's, with its project open, and the window closes.
///
/// Red when the window stays open with no tab, or when a tab closed in such
/// a window closes its project, which the window's own close button does
/// not.
#[test]
fn a_projects_window_closes_with_its_last_tab() {
    let folder: PathBuf = test_folder("tab_window_last");
    let rover: PathBuf = project_in(&folder, "Rover");
    let mut program: Program<AppState> = shown();
    open(&mut program, &rover, 2.0);
    let window: WindowId = move_out(&mut program, &rover);
    let first_window_shows_home = |program: &Program<AppState>| program.ui().is_pane_shown(SHELL.home);
    assert!(first_window_shows_home(&program) && shown_project(&program) == Some(rover.clone()), "the person is in Rover");
    program.key(Key::Char('w'), Mods::CTRL);
    half_a_second(&mut program);
    assert_eq!((tab_folders(&program), program.app().tabs.projects.len()), (vec![rover], 1), "the project is open, with its tab in the first window");
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: window }));
    assert!(first_window_shows_home(&program));
    let _ = std::fs::remove_dir_all(&folder);
}

/// The window of a project is drawn: its tab in the title bar, the window's
/// buttons, and the project under them. And two projects side by side.
///
/// Needed because the tests above read structs and rows, and a page whose
/// numbers are right can still draw nothing.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn projects_in_a_window_and_side_by_side_are_drawn() {
    // `$tabInkPicked`.
    const INK: [u8; 4] = [0xF4, 0xF6, 0xFA, 0xFF];
    let folder: PathBuf = test_folder("tab_window_drawn");
    let projects: [PathBuf; 3] = ["Moon Lander", "Rover", "Probe"].map(|name| project_in(&folder, name));
    let [lander, rover, probe]: &[PathBuf; 3] = &projects;
    for project in &projects {
        std::fs::write(project.join("plan.txt"), "land softly\n").expect("the file is written");
    }
    let mut program: Program<AppState> = shown();
    for (at, project) in projects.iter().enumerate() {
        tap_home(&mut program, 2.0 + 2.0 * at as f64);
        open(&mut program, project, 3.0 + 2.0 * at as f64);
        let content: NodeId = box_of(&program, project);
        assert!(program.with_child_page(content, |page: &mut ProjectPage, host| page.open_link(host, "plan.txt".to_string())));
    }
    let window: WindowId = move_out(&mut program, rover);
    put_beside(&mut program, probe, lander);
    // One of the two side by side has its tree hidden.
    let in_probe: NodeId = box_of(&program, probe);
    let button: PointEpx = program.child_page_ui(in_probe).expect("Probe's page").layout().expect("laid out").rect(PROJECT.tree_button).center();
    tap_at(&mut program, button, 20.0);
    half_a_second(&mut program);
    assert!(program.child_page_ui(in_probe).expect("Probe's page").is_pane_hidden(PROJECT.side_pane));
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let corner: PointEpx = program.pane_window_view(window).expect("Rover has a window").place.origin();
    let pictures: [(&str, Picture, usize, PointEpx); 3] = [
        ("project_window.png", gpu.draw_pane_window(&mut program, window).expect("the window is drawn"), 1, corner),
        ("projects_side_by_side.png", gpu.draw_program(&mut program).expect("the pages are drawn"), 0, PointEpx::ZERO),
        ("projects_side_by_side.png", gpu.draw_program(&mut program).expect("the pages are drawn"), 2, PointEpx::ZERO),
    ];
    for (name, picture, project, corner) in &pictures {
        picture.save_png(&Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(name)).expect("the picture is saved");
        let tab: RectEpx = program.ui().layout().expect("laid out").rect(project_tab(&program, *project)).moved(PointEpx { x: -corner.x, y: -corner.y });
        let ink: usize = (tab.y.0 as u32..tab.bottom().0 as u32).flat_map(|y| (tab.x.0 as u32..tab.right().0 as u32).map(move |x| (x, y))).filter(|&(x, y)| picture.at(x, y) == INK).count();
        assert!(ink > 5, "{name}: the tab draws its project's name: {ink} text-colored pixels in {tab:?}");
    }
    let _ = std::fs::remove_dir_all(&folder);
}

/// A tab is one sheet: where its slanted ends, which are pictures, meet its
/// middle, no pixel has the color of the strip behind the tabs, at scalings
/// that are no round number too.
///
/// Red when a thin dark line shows before a tab's icon.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_tab_has_no_line_in_it() {
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let folder: PathBuf = test_folder("tab_line");
    let lander: PathBuf = project_in(&folder, "Moon Lander");
    let names: [String; 6] = std::array::from_fn(|at| format!("{}.txt", "a".repeat(at + 1)));
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    let page_box: NodeId = box_of(&program, &lander);
    for name in &names {
        std::fs::write(lander.join(name), "x\n").expect("the file is written");
        assert!(program.with_child_page(page_box, |page: &mut ProjectPage, host| {
            page.open_link(host, name.clone());
            page.keep_file(host, name);
        }));
        half_a_second(&mut program);
    }
    for px_per_epx in [1.25f32, 1.6, 1.7] {
        program.set_px_per_epx(turbodot::prelude::PxPerEpx(px_per_epx));
        half_a_second(&mut program);
        let picture: Picture = gpu.draw_program(&mut program).expect("the window is drawn");
        let ui: &turbodot::prelude::PageUi = program.child_page_ui(page_box).expect("the project's page");
        for name in &names {
            let pane: NodeId = ui.row_for_key(PROJECT.panes, &ItemKey::from(name.as_str())).expect("it is open");
            let middle: NodeId = ui.page.descendants(pane).find(|node| ui.page.str(ui.page.nodes[node.index()].name).ends_with("/fill")).expect("the middle of its tab");
            let middle: RectEpx = ui.layout().expect("laid out").rect(middle);
            let (left, right): (u32, u32) = ((middle.x.0 * px_per_epx).round() as u32, (middle.right().0 * px_per_epx).round() as u32);
            let y: u32 = ((middle.y.0 + 14.0) * px_per_epx) as u32;
            let strip: [u8; 4] = picture.at(picture.width - 5, y);
            for x in [left - 1, left, right - 1, right] {
                assert_ne!(picture.at(x, y), strip, "{name} at {px_per_epx}, pixel {x} from {left} to {right}");
            }
        }
    }
    program.quitting();
    let _ = std::fs::remove_dir_all(&folder);
}

/// Where one window alone can show (a PC whose GPU is refused), the Settings
/// window's page is a page under the tabs. Its bar is no window's title bar,
/// and its close button goes back to the page that opened it.
///
/// Red when that button asks to close Storvald's window, or Settings' bar
/// takes the place of the window's title bar.
#[test]
fn where_one_window_shows_settings_closes_by_a_step_back() {
    let mut program: Program<AppState> = shown();
    program.set_shows_one_window(true);
    assert!(program.with_child_page(shown_box(&program), |_: &mut HomePage, host| SettingsPage::show_in_window(host)));
    for _ in 0..60 {
        frame(&mut program, 1.0 / 60.0);
    }
    assert_eq!(program.window_count(), 1);
    assert!(program.with_child_page(shown_box(&program), |_: &mut SettingsWindowPage, _| ()), "the Settings window's page is the page under the tabs");
    let shell_bar: RectEpx = program.ui().layout().expect("laid out").rect(SHELL.title_bar);
    let beside_the_buttons: Epx = program.ui().layout().expect("laid out").rect(SHELL.window_buttons.root).x - Epx(4.0);
    assert_eq!(program.title_bar_part_at(PointEpx { x: beside_the_buttons, y: shell_bar.center().y }), Some(TitleBarPart::MovesWindow), "the window's title bar is the shell's");
    let own_title: PointEpx = content(&program).layout().expect("laid out").rect(WINDOW.window_title).center();
    assert!(own_title.y > shell_bar.bottom());
    assert_eq!(program.title_bar_part_at(own_title), None, "the bar of Settings moves no window");

    press_in_page(&mut program, WINDOW.close_window, 5.0);
    assert_eq!(program.take_platform_ask(), None, "no ask to close Storvald's window");
    for _ in 0..60 {
        frame(&mut program, 1.0 / 60.0);
    }
    assert!(program.with_child_page(shown_box(&program), |_: &mut HomePage, _| ()), "back on Home");
}

/// The window's own buttons ask for what they show, and the middle one shows
/// what a press does: make the window as large as its screen, or give it back
/// its size.
#[test]
fn the_windows_buttons_ask_for_what_they_show() {
    let mut program: Program<AppState> = shown();
    let mut t: f64 = 2.0;
    let mut press = |program: &mut Program<AppState>, button: NodeId| -> Vec<PlatformAsk> {
        let at: PointEpx = program.ui().layout().expect("laid out").rect(button).center();
        t += 1.0;
        tap_at(program, at, t);
        std::iter::from_fn(|| program.take_platform_ask()).collect()
    };
    assert_eq!(press(&mut program, SHELL.window_buttons.minimize), [PlatformAsk::MinimizeWindow]);
    assert_eq!(press(&mut program, SHELL.window_buttons.maximize), [PlatformAsk::MaximizeOrRestoreWindow]);
    assert_eq!(press(&mut program, SHELL.window_buttons.close_window), [PlatformAsk::AskToCloseWindow]);
    for is_maximized in [true, false] {
        program.set_window_maximized(is_maximized);
        program.screen_changed();
        frame(&mut program, 1.0 / 60.0);
        let shows = |node: NodeId| program.ui().layout().expect("laid out").rect(node).h > Epx::ZERO;
        assert_eq!((shows(SHELL.window_buttons.maximize_sign), shows(SHELL.window_buttons.restore_sign)), (!is_maximized, is_maximized));
    }
}

/// The window drawn on a real GPU with two projects open: the strip of
/// tabs over a project's page, the picked tab in the page's color.
/// Settings opens under it. Leaves pictures at
/// `target/pictures/shell_project.png`, `shell_home.png`,
/// `shell_settings.png`, `shell_crashed.png` and `shell_crash_note.png` to look
/// at.
///
/// Ignored unless asked for: it needs a GPU adapter. On a machine with
/// one:
///
///     cargo test -p storvald -- --include-ignored
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_window_is_drawn_with_its_tabs() {
    let folder: PathBuf = test_folder("picture");
    let (lander, notes): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "notes"));
    let mut program: Program<AppState> = shown();
    open(&mut program, &lander, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &notes, 4.0);
    let gpu: Gpu = Gpu::new().expect("this test needs a GPU adapter");
    let pictures: &Path = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures"));
    let picture: Picture = gpu.draw_program(&mut program).expect("the window is drawn");
    picture.save_png(&pictures.join("shell_project.png")).expect("the picture is saved");
    // The picked tab has the color of the strips right under it, and the
    // others are darker.
    let picked_tab: RectEpx = program.ui().layout().expect("laid out").rect(project_tab(&program, 1));
    // One step off: the sheet's color runs to the page's in the middle of the last
    // row.
    let foot: [u8; 4] = picture.at(picked_tab.center().x.0 as u32, picked_tab.bottom().0.round() as u32 - 1);
    assert!(foot.iter().zip([0x26, 0x28, 0x2E, 0xFF]).all(|(foot, page)| foot.abs_diff(page) <= 1), "the picked tab ends in the color of a page, not {foot:?}");
    assert_eq!(picture.at(picked_tab.center().x.0 as u32 + 300, picked_tab.bottom().0.round() as u32 - 1), [0x3A, 0x3E, 0x48, 0xFF], "the strip's line beside it");
    let other_tab: RectEpx = program.ui().layout().expect("laid out").rect(project_tab(&program, 0));
    assert_eq!(picture.at(other_tab.center().x.0 as u32, other_tab.bottom().0.round() as u32 - 1), [0x3A, 0x3E, 0x48, 0xFF], "the line goes on under a tab that is not picked");
    tap_home(&mut program, 5.0);
    for _ in 0..90 {
        frame(&mut program, 1.0 / 60.0);
    }
    let picture: Picture = gpu.draw_program(&mut program).expect("the window is drawn");
    picture.save_png(&pictures.join("shell_home.png")).expect("the picture is saved");
    // Under the title bar, which is as it was.
    press_in_page(&mut program, HOME.settings, 7.0);
    let picture: Picture = gpu.draw_program(&mut program).expect("the window is drawn");
    picture.save_png(&pictures.join("shell_settings.png")).expect("the picture is saved");
    assert_eq!(picture.at(other_tab.center().x.0 as u32, other_tab.bottom().0.round() as u32 - 1), [0x3A, 0x3E, 0x48, 0xFF], "the strip shows");
    // The start after a crash.
    std::fs::write(folder.join("crash.txt"), format!("2026-12-22 18:00:00, thread 'main'\n{}", std::backtrace::Backtrace::force_capture())).expect("the note can be written");
    let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(folder), ..Start::default() }).expect("the pages can be shown");
    for _ in 0..90 {
        frame(&mut program, 1.0 / 60.0);
    }
    gpu.draw_program(&mut program).expect("the window is drawn").save_png(&pictures.join("shell_crashed.png")).expect("the picture is saved");
    let show_why: PointEpx = program.ui().layout().expect("laid out").rect(SHELL.show_why).center();
    tap_at(&mut program, show_why, 9.0);
    for _ in 0..60 {
        frame(&mut program, 1.0 / 60.0);
    }
    gpu.draw_program(&mut program).expect("the window is drawn").save_png(&pictures.join("shell_crash_note.png")).expect("the picture is saved");
}

/// Closed and started again, the window shows what it showed, in its first
/// frame: the tabs, the picked one, and in its project the open folders,
/// the selected row, the file at the right and the rows in view. Only the
/// picked tab's project has a page; another is as it was left when its tab
/// is picked. A start with Home picked opens on Home.
#[test]
fn the_window_opens_as_it_was_left() {
    let folder: PathBuf = test_folder("as_it_was_left");
    let (lander, notes): (PathBuf, PathBuf) = (project_in(&folder, "Moon Lander"), project_in(&folder, "notes"));
    for number in 0..80 {
        for within in ["docs", "docs/old"] {
            std::fs::create_dir_all(lander.join(within)).expect("the folder can be made");
            std::fs::write(lander.join(format!("{within}/todo-{number:02}.md")), "- DONE a\n- TODO b\n").expect("the file can be written");
        }
    }
    let start = || -> Program<AppState> {
        let mut program: Program<AppState> = storvald::program(Start { data_folder: Some(folder.join("data")), longest_wait: Some(std::time::Duration::from_secs(60)), ..Start::default() }).expect("the pages can be shown");
        frame(&mut program, 0.0);
        program
    };
    /// The side pane's rows in view with their places, the selected ones,
    /// what open file shows, and how wide the side pane is.
    type Looks = (Vec<(String, f32)>, Vec<ItemKey>, String, f32);
    fn looks(program: &Program<AppState>) -> Looks {
        let (ui, tree): (&PageUi, &PageUi) = (content(program), tree_ui(program));
        let (layout, tree_layout) = (ui.layout().expect("laid out"), tree.layout().expect("laid out"));
        let view: RectEpx = tree_layout.rect(TREE.lists);
        let mut rows: Vec<(String, f32)> = tree
            .rows(TREE.rows)
            .into_iter()
            .map(|row| (row, tree_layout.rect(row)))
            .filter(|(_, rect)| rect.h > Epx(0.0) && rect.bottom() > view.y && rect.y < view.bottom())
            .map(|(row, rect)| (format!("{:?}", tree.row_key(row)), rect.y.0.round()))
            .collect();
        rows.sort_by(|a, b| a.1.total_cmp(&b.1));
        let shown: Option<NodeId> = ui.rows(PROJECT.open_files).into_iter().find(|pane| layout.rect(*pane).w > Epx::ZERO);
        (rows, tree.selected_keys(TREE.lists), shown.map(|pane| format!("{:?}", ui.row_key(pane))).unwrap_or_default(), layout.rect(PROJECT.side_pane).w.0)
    }

    let mut program: Program<AppState> = start();
    for _ in 0..60 {
        frame(&mut program, 1.0 / 60.0);
    }
    open(&mut program, &notes, 2.0);
    tap_home(&mut program, 3.0);
    open(&mut program, &lander, 4.0);
    let mut t: f64 = 5.0;
    let mut tap_row = |program: &mut Program<AppState>, key: &RowKey| {
        let row: NodeId = tree_ui(program).rows(TREE.rows).into_iter().find(|row| tree_ui(program).row_key(*row) == Some(&ItemKey::from(key))).expect("a row in view");
        let rect: RectEpx = tree_ui(program).layout().expect("laid out").rect(row);
        t += 1.0;
        tap_at(program, PointEpx { x: rect.x + rect.w - Epx(12.0), y: rect.y + rect.h / 2.0 }, t);
    };
    let file = |path: &str| RowKey::File(path.to_string());
    for key in [RowKey::List(List::SkillsAndRules), file("docs"), file("docs/old"), file("docs/old/todo-03.md")] {
        tap_row(&mut program, &key);
    }
    for _ in 0..12 {
        let at: PointEpx = tree_ui(&program).layout().expect("laid out").rect(TREE.lists).center();
        program.wheel(at, -3.0, Mods::NONE);
        frame(&mut program, 1.0 / 60.0);
    }
    read_to_the_end(&mut program);
    // The files made 80 wider, by the bar beside them.
    let side: RectEpx = content(&program).layout().expect("laid out").rect(PROJECT.side_pane);
    for (phase, x) in [(Phase::Down, side.right()), (Phase::Move, side.right() + Epx(80.0)), (Phase::Up, side.right() + Epx(80.0))] {
        program.touch(phase, PointEpx { x, y: side.y + Epx(200.0) }, 60.0);
        frame(&mut program, 1.0 / 60.0);
    }
    for _ in 0..40 {
        frame(&mut program, 1.0 / 60.0);
    }
    let left: Looks = looks(&program);
    assert!(left.0.first().is_some_and(|(key, _)| key.contains("files/docs/")) && left.0.len() > 8, "scrolled into the files: {:?}", left.0);
    assert_eq!((left.1.clone(), left.2.as_str()), (vec![ItemKey::from(&file("docs/old/todo-03.md"))], "Some(Str(\"docs/old/todo-03.md\"))"));
    assert_eq!(left.3, 380.0);
    program.quitting();

    let mut again: Program<AppState> = start();
    let is_open = |program: &Program<AppState>, list: List| tree_ui(program).is_opened(TREE.lists, &ItemKey::from(&RowKey::List(list)));
    assert_eq!([List::Todos, List::SkillsAndRules, List::Files].map(|list| is_open(&again, list)), [false, true, true], "the lists that were open");
    assert_eq!(tab_folders(&again), [notes.clone(), lander.clone()]);
    assert_eq!((picked(&again), shown_project(&again)), (Some(tab_of(&lander)), Some(lander.clone())));
    assert_eq!(looks(&again), left, "in the first frame");
    assert!(!again.with_page::<HomePage>(|_, _| {}), "Home is made when its tab is picked");
    read_to_the_end(&mut again);
    for _ in 0..40 {
        frame(&mut again, 1.0 / 60.0);
    }
    assert_eq!(looks(&again), left, "and it stays there once the whole project is read");

    // A file above the rows in view is gone, and so is an open folder's
    // path: the same rows are in view at the next start.
    again.focus_lost();
    drop(again);
    std::fs::remove_file(lander.join("docs/old/todo-00.md")).expect("the file can be deleted");
    let mut later: Program<AppState> = start();
    assert_eq!(looks(&later), left, "kept by the row, not by the distance");

    // Home picked: the next start is on Home, and the project is as it
    // was when its tab is picked.
    read_to_the_end(&mut later);
    tap_home(&mut later, 100.0);
    later.quitting();
    let mut home: Program<AppState> = start();
    assert_eq!(picked(&home), Some(TopPane::Home));
    assert!(home.child_page::<HomePage>(shown_box(&home)).is_some());
    let tab: NodeId = project_tab(&home, 1);
    tap_tab(&mut home, tab, 101.0);
    assert_eq!(looks(&home), left);

    // The project's folder is gone: its tab stays, and says so.
    std::fs::remove_dir_all(&lander).expect("the folder can be deleted");
    home.quitting();
    let gone: Program<AppState> = start();
    assert_eq!(shown_project(&gone), Some(lander));
    let says: Vec<&str> = gone.child_page::<ProjectPage>(shown_box(&gone)).expect("the project's page").side_rows().iter().filter(|row| row.key == RowKey::Words(List::Files)).map(|row| row.title.as_str()).collect();
    assert_eq!(says, ["Missing folder"]);
    let _ = std::fs::remove_dir_all(&folder);
}
