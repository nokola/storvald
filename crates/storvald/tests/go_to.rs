//! Ctrl+P: the box that goes to a file of any open project.

use crate::guests::{FILE, in_file, let_go_pane_over, open_and_keep, pane_of, read, started_again, tap_in_guest_tree, two_projects};
use crate::place;

use std::path::PathBuf;

use place::*;
use storvald::AppState;
use storvald::about_page::AboutPage;
use storvald::go_to_page::GoToPage;
use storvald::home_page::HomePage;
use storvald::pane_kind::{TREE_PATH, guest_path};
use storvald::project_page::ProjectPage;
use storvald::settings_page::{SETTINGS_WINDOW, SettingsPage};
use storvald::settings_window_page::SettingsWindowPage;
use storvald::shell_page::ShellPage;
use storvald::side_rows::{List, RowKey};
use storvald::ui::project_page::Pane;
use storvald::ui::settings_page::NAMES as SETTINGS;
use storvald::ui::settings_window_page::NAMES as SETTINGS_WINDOW_PAGE;
use turbodot::gogo::{Key, Mods, NodeId, PointEpx, RectEpx, Side, SizeEpx};
use turbodot::prelude::{Epx, ItemKey, PageUi};
use turbodot::{Layout, Program, WindowId, WindowsAsk};

/// Presses Ctrl+P, types `letters`, and lets the box find every project's
/// files.
#[track_caller]
pub fn ask_for(program: &mut Program<AppState>, letters: &str) {
    program.key(Key::Char('p'), Mods::CTRL);
    frame(program);
    frame(program);
    assert!(go_to_ui(program).is_some(), "the box shows");
    type_letters(program, letters);
}

fn type_letters(program: &mut Program<AppState>, letters: &str) {
    for letter in letters.chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    frames(program);
}

fn press_keys(program: &mut Program<AppState>, keys: &[Key]) {
    for key in keys {
        program.key(*key, Mods::NONE);
        frame(program);
    }
    frames(program);
}

fn picked(program: &Program<AppState>) -> Option<Pane> {
    content(program).picked_tab(PROJECT.panes)
}

fn file(path: &str) -> Option<Pane> {
    Some(Pane::File(ItemKey::from(path)))
}

/// Ctrl+P lists the files of every open project, also of one whose tab was
/// not picked in this run, each with its folder from its project's name on:
/// those of the project the person is in first, among files that answer alike.
/// A file of another project opens where the person is; in that one, Ctrl+P
/// lists its project's files first.
///
/// Red when a person has to know which project a file is in, and go there, to
/// find it, or cannot tell two of one name apart.
#[test]
fn ctrl_p_finds_files_of_every_open_project() {
    let (place, rover, program) = two_projects("go_to_all", &[("main.rs", "moon\n"), ("plan.txt", "plan\n")]);
    std::fs::write(rover.join("main.rs"), "rover\n").expect("the file can be written");
    std::fs::create_dir_all(rover.join("docs/maps")).expect("the folder can be made");
    std::fs::write(rover.join("docs/maps/crater.txt"), "rover\n").expect("the file can be written");
    let mut program: Program<AppState> = started_again(&place, program);
    open_and_keep(&mut program, "plan.txt");
    let [of_moon, of_rover]: [(PathBuf, String); 2] = [&place.folder, &rover].map(|folder| (folder.clone(), "main.rs".to_string()));

    ask_for(&mut program, "");
    assert_eq!(files_to_go_to(&program), [(place.folder.clone(), "plan.txt".to_string())], "the files opened");
    type_letters(&mut program, "main");
    until(&mut program, |program| files_to_go_to(program).len() == 2);
    assert_eq!(files_to_go_to(&program), [of_moon.clone(), of_rover.clone()], "the project in use first");
    let says = |program: &Program<AppState>, words: &str| {
        let ui: &PageUi = go_to_ui(program).expect("the box");
        (0..ui.page.nodes.len()).map(NodeId::from_index).any(|node| ui.text_of(node) == Some(words) && ui.layout().expect("laid out").rect(node).w > Epx::ZERO)
    };
    assert!(says(&program, "Moon Lander") && says(&program, "Rover"), "at the top of its project");
    assert!(program.back());
    frames(&mut program);
    ask_for(&mut program, "crater");
    assert!(says(&program, "Rover/docs/maps") && !says(&program, "Rover"), "the project's name is the first of its folders");
    assert!(program.back());
    frames(&mut program);
    ask_for(&mut program, "main");

    press_keys(&mut program, &[Key::Down, Key::Enter]);
    let guest: String = guest_path(&rover, "main.rs");
    assert_eq!((page(&program).folder(), page(&program).open_files()), (place.folder.as_path(), ["plan.txt".to_string(), guest.clone()].as_slice()), "it opens where the person is");
    assert!(go_to_ui(&program).is_none() && picked(&program) == file(&guest) && content(&program).is_pane_shown(pane_of(&program, &guest)));
    ask_for(&mut program, "main");
    assert_eq!(files_to_go_to(&program), [of_rover, of_moon.clone()], "in a file of Rover, Rover's come first");
    assert!(program.back());
    frames(&mut program);
    assert!(go_to_ui(&program).is_none(), "Esc closes the box");

    // In the pane "Project": Moon Lander's own files.
    tap(&mut program, &RowKey::File("plan.txt".to_string()));
    ask_for(&mut program, "main");
    assert_eq!(files_to_go_to(&program)[0], of_moon);
}

/// Two projects side by side, and neither pressed since the start: Ctrl+P
/// lists the files of both alike, in the order of their tabs. Once the person
/// presses in one, its files come first.
///
/// Red when the project used last before the restart leads, or when the one
/// pressed does not.
#[test]
fn ctrl_p_lists_two_projects_alike_until_one_is_pressed() {
    let (place, rover, mut program) = two_projects("go_to_both", &[("main.rs", "moon\n")]);
    std::fs::write(rover.join("main.rs"), "rover\n").expect("the file can be written");
    show_project(&mut program, &rover);
    let [of_moon, of_rover]: [(PathBuf, String); 2] = [&place.folder, &rover].map(|folder| (folder.clone(), "main.rs".to_string()));
    assert!(program.with_page(|_: &mut ShellPage, host| {
        let [moon, rover]: [NodeId; 2] = [&place.folder, &rover].map(|folder| host.ui.row_for_key(SHELL.top, &ItemKey::Str(folder.display().to_string())).expect("its pane"));
        assert!(host.ui.move_pane_beside(rover, moon, Side::Right));
    }));
    frames(&mut program);
    let mut program: Program<AppState> = started_again(&place, program);
    assert_eq!((program.app().tabs.shown.len(), program.app().tabs.picked.as_ref()), (2, Some(&rover)));

    ask_for(&mut program, "main");
    until(&mut program, |program| files_to_go_to(program).len() == 2);
    assert_eq!(files_to_go_to(&program), [of_moon.clone(), of_rover.clone()], "both alike");
    assert!(program.back());
    frames(&mut program);

    tap(&mut program, &RowKey::File("main.rs".to_string()));
    ask_for(&mut program, "main");
    assert_eq!(files_to_go_to(&program), [of_rover, of_moon], "pressed in Rover");
}

/// A file that is open shows where it is: Ctrl+P goes to the other project's
/// tab.
///
/// Red when Ctrl+P takes a file out of the panes the person put it in.
#[test]
fn ctrl_p_shows_an_open_file_where_it_is() {
    let (place, rover, mut program) = two_projects("go_to_open", &[("main.rs", "moon\n")]);
    show_project(&mut program, &rover);
    open_and_keep(&mut program, "notes.txt");
    show_project(&mut program, &place.folder);
    ask_for(&mut program, "notes");
    press_keys(&mut program, &[Key::Enter]);
    assert_eq!((page(&program).folder(), page(&program).open_files(), picked(&program)), (rover.as_path(), ["notes.txt".to_string()].as_slice(), file("notes.txt")));
}

/// Ctrl+P on Home finds a file too, and shows it in its project. Esc closes the
/// box there, and so does a pick of a tab.
///
/// Red when Ctrl+P does nothing on Home.
#[test]
fn ctrl_p_works_on_home() {
    let (place, rover, mut program) = two_projects("go_to_home", &[("main.rs", "moon\n")]);
    program.tap(home_tab(&program), program_clock());
    frames(&mut program);
    assert!(program.child_page::<HomePage>(shown_box(&program)).is_some());
    ask_for(&mut program, "notes");
    assert!(program.back());
    frames(&mut program);
    assert!(go_to_ui(&program).is_none() && program.child_page::<HomePage>(shown_box(&program)).is_some());

    ask_for(&mut program, "notes");
    assert_eq!(files_to_go_to(&program), [(rover.clone(), "notes.txt".to_string())]);
    press_keys(&mut program, &[Key::Enter]);
    assert!(go_to_ui(&program).is_none());
    assert_eq!((page(&program).folder(), picked(&program)), (rover.as_path(), file("notes.txt")));

    program.tap(home_tab(&program), program_clock());
    frames(&mut program);
    ask_for(&mut program, "");
    show_project(&mut program, &place.folder);
    assert!(program.child_page_ui(SHELL.go_to).is_none(), "a project shows: the box is gone");
}

/// Ctrl+P in a pane's own window shows the box in that window, and the file
/// opens there, whichever project's tab is picked in the first window.
///
/// Red when the box shows in another window than the one the person types in.
#[test]
fn ctrl_p_shows_in_the_window_it_is_pressed_in() {
    let (place, rover, mut program) = two_projects("go_to_window", &[("a.txt", "a\n"), ("b.txt", "b\n"), ("c.txt", "c\n")]);
    open_and_keep(&mut program, "a.txt");
    while program.take_windows_ask().is_some() {}
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| {
        let pane: NodeId = host.ui.row_for_key(PROJECT.panes, &ItemKey::from("a.txt")).expect("the pane");
        assert!(host.ui.move_pane_to_window(pane, SizeEpx::new(420.0, 300.0)).is_some());
    }));
    frames(&mut program);
    let Some(WindowsAsk::OpenPaneWindow { id: window, .. }) = program.take_windows_ask() else { panic!("the program asks for the pane's window") };
    let place_of_window: RectEpx = program.pane_window_view(window).expect("a pane window").place;
    let press_text = |program: &mut Program<AppState>, path: &str| {
        let text: RectEpx = in_file(program, path, |_, host| host.ui.layout().expect("laid out").rect(FILE.code));
        tap_at(program, text.center());
    };
    let box_in_window = |program: &Program<AppState>| {
        let place: RectEpx = go_to_ui(program).expect("the box").layout().expect("laid out").rect(GO_TO.files);
        place_of_window.contains(place.origin()) && place_of_window.contains(PointEpx { x: place.right() - Epx(1.0), y: place.bottom() - Epx(1.0) })
    };
    press_text(&mut program, "a.txt");
    ask_for(&mut program, "b.txt");
    assert!(box_in_window(&program), "in the pane's window");
    press_keys(&mut program, &[Key::Enter]);
    let window_of = |program: &Program<AppState>, path: &str| content(program).runtime.pane_window_of(&content(program).page, pane_of(program, path));
    assert!(window_of(&program, "b.txt").is_some() && window_of(&program, "b.txt") == window_of(&program, "a.txt"), "and the file opens there");

    // With Rover's tab picked, the window still takes the key.
    // Its text has no place on the page until the file is read, on a thread.
    read(&mut program, "b.txt");
    let text: RectEpx = in_file(&mut program, "b.txt", |_, host| host.ui.layout().expect("laid out").rect(FILE.code));
    show_project(&mut program, &rover);
    frames(&mut program);
    tap_at(&mut program, text.center());
    program.key(Key::Char('p'), Mods::CTRL);
    frames(&mut program);
    type_letters(&mut program, "c.txt");
    // The box's rows, each with its place. None: the box does not show.
    let rows = |program: &mut Program<AppState>| -> Option<Vec<(ItemKey, RectEpx)>> {
        let mut rows: Option<Vec<(ItemKey, RectEpx)>> = None;
        program.with_page(|_: &mut ShellPage, host| {
            _ = host.with_every_page(|_: &mut GoToPage, host| {
                let layout: Layout<'_> = host.ui.layout().expect("laid out");
                rows = Some(host.ui.rows(GO_TO.rows).iter().map(|row| (host.ui.row_key(*row).expect("a row of a file").clone(), layout.rect(*row))).collect());
            });
        });
        rows
    };
    let listed: Vec<(ItemKey, RectEpx)> = rows(&mut program).expect("the box shows");
    tap_at(&mut program, listed.first().expect("c.txt is listed").1.center());
    frames(&mut program);
    assert_eq!(rows(&mut program), None, "a press of the first of {listed:?} goes to that file");
    assert_eq!(page(&program).folder(), rover, "Rover's tab stays");
    show_project(&mut program, &place.folder);
    // The file is read on a thread.
    until(&mut program, |program| page(program).open_files().contains(&"c.txt".to_string()));
    assert_eq!(window_of(&program, "c.txt"), window_of(&program, "a.txt"));
}

/// In a tree that is a guest among another project's panes, Ctrl+P lists the
/// tree's own project first.
///
/// Red when it lists the files of the project whose tab is picked first.
#[test]
fn ctrl_p_in_a_guest_tree_lists_its_project_first() {
    let (place, rover, mut program) = two_projects("go_to_tree", &[("main.rs", "moon\n")]);
    std::fs::write(rover.join("main.rs"), "rover\n").expect("the file can be written");
    program.files_changed(&[rover.join("main.rs")]);
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let_go_pane_over(&mut program, |_| PROJECT.side_pane, &rover);
    let tree: String = guest_path(&place.folder, TREE_PATH);
    tap_in_guest_tree(&mut program, &tree, &RowKey::List(List::Todos));
    ask_for(&mut program, "main");
    until(&mut program, |program| files_to_go_to(program).len() == 2);
    assert_eq!(files_to_go_to(&program)[0].0, place.folder);
}

/// Ctrl+P in the Settings window shows the box there, over About too, and the
/// file opens in Storvald's first window. Esc closes the box before About.
///
/// Red when Ctrl+P does nothing while the keyboard is in the Settings window.
#[test]
fn ctrl_p_works_in_the_settings_window() {
    let (place, rover, mut program) = two_projects("go_to_settings", &[("main.rs", "moon\n")]);
    show_project(&mut program, &place.folder);
    assert!(program.with_page(|_: &mut ShellPage, host| SettingsPage::show_in_window(host)));
    frames(&mut program);
    let window: WindowId = program.window_named(&SETTINGS_WINDOW).expect("the Settings window is open");
    let listed = |program: &Program<AppState>| -> Option<usize> { program.child_page_ui(SETTINGS_WINDOW_PAGE.go_to).map(|ui| ui.rows(GO_TO.rows).len()) };
    program.in_window(window, |program| {
        frames(program);
        let about: PointEpx = program.child_page_ui(SETTINGS_WINDOW_PAGE.content).expect("Settings").layout().expect("laid out").rect(SETTINGS.about_button).center();
        tap_at(program, about);
        frames(program);
        assert!(program.child_page::<AboutPage>(SETTINGS_WINDOW_PAGE.content).is_some());
        program.key(Key::Char('p'), Mods::CTRL);
        frames(program);
        assert!(listed(program).is_some(), "the box shows");
        assert!(program.back());
        frames(program);
        assert!(listed(program).is_none() && program.child_page::<AboutPage>(SETTINGS_WINDOW_PAGE.content).is_some(), "Esc closes the box alone");
        program.key(Key::Char('p'), Mods::CTRL);
        frames(program);
        type_letters(program, "notes");
    });
    for _ in 0..200 {
        frames(&mut program);
        if program.in_window(window, |program| { frames(program); listed(program) }).flatten() == Some(1) {
            break;
        }
    }
    program.in_window(window, |program| {
        assert_eq!(listed(program), Some(1));
        press_keys(program, &[Key::Enter]);
        assert!(listed(program).is_none() && program.page::<SettingsWindowPage>().is_some());
    });
    frames(&mut program);
    assert_eq!((page(&program).folder(), picked(&program)), (rover.as_path(), file("notes.txt")));
}
