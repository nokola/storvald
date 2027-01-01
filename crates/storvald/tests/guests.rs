//! Panes of one project as guests among another project's: its files and its
//! tree.

use crate::place;

use std::path::PathBuf;

use place::*;
use storvald::AppState;
use storvald::file_page::FilePage;
use storvald::pane_kind::{TREE_PATH, guest_path};
use storvald::project_page::ProjectPage;
use storvald::shell_page::ShellPage;
use storvald::side_rows::{List, RowKey};
use storvald::terminal::terminal_path;
use storvald::ui::{file_page, project_page};
use turbodot::gogo::{Key, Mods, NodeId, NodeName, PointEpx, RectEpx, Side, SizeEpx};
use turbodot::prelude::{Epx, Host, ItemKey, PageUi};
use turbodot::{Program, WindowId, WindowsAsk};

/// The page of the tree in the pane with the path `guest`, of the project
/// whose tab shows.
fn guest_tree<'a>(program: &'a Program<AppState>, guest: &str) -> &'a PageUi {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(guest)).expect("the tree has a pane there");
    program.child_page_ui_in(&[shown_box(program), PROJECT.open_files.at(pane).content]).expect("the tree's page")
}

/// Presses the row `key` of the tree in the pane with the path `guest`.
pub fn tap_in_guest_tree(program: &mut Program<AppState>, guest: &str, key: &RowKey) {
    let ui: &PageUi = guest_tree(program, guest);
    let row: NodeId = ui.rows(TREE.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(key))).unwrap_or_else(|| panic!("no row for `{key:?}` there"));
    let rect: RectEpx = ui.layout().expect("laid out").rect(row);
    assert!(rect.h > Epx::ZERO, "{key:?} shows");
    tap_at(program, PointEpx { x: rect.x + Epx(60.0), y: rect.y + rect.h / 2.0 });
}

/// The pane `pane` of the project whose tab shows goes into a window of
/// its own. The tab of the project in `to` is picked, and the window is let
/// go over that project's panes.
pub fn let_go_pane_over(program: &mut Program<AppState>, pane: impl Fn(&PageUi) -> NodeId, to: &std::path::Path) -> WindowId {
    let_go_pane_at(program, pane, to, |program| {
        let panes: RectEpx = rect(program, PROJECT.panes);
        PointEpx { x: panes.right() - Epx(30.0), y: panes.center().y }
    })
}

/// As `let_go_pane_over`, at the place `at` gives of the page of the project in
/// `to`.
fn let_go_pane_at(program: &mut Program<AppState>, pane: impl Fn(&PageUi) -> NodeId, to: &std::path::Path, at: impl Fn(&Program<AppState>) -> PointEpx) -> WindowId {
    while program.take_windows_ask().is_some() {}
    assert!(program.with_child_page(shown_box(program), |_: &mut ProjectPage, host| {
        let pane: NodeId = pane(host.ui);
        assert!(host.ui.move_pane_to_window(pane, SizeEpx::new(320.0, 480.0)).is_some());
    }));
    frames(program);
    let Some(WindowsAsk::OpenPaneWindow { id: held, .. }) = program.take_windows_ask() else { panic!("the program asks for the pane's window") };
    show_project(program, to);
    frames(program);
    let (page_box, at): (RectEpx, PointEpx) = (program.ui().layout().expect("laid out").rect(shown_box(program)), at(program));
    let over: PointEpx = PointEpx { x: page_box.x + at.x, y: page_box.y + at.y };
    assert!(program.show_outside_pane_landing(held, Some(over)), "the panes of the project that shows take it");
    assert!(program.drop_pane_window_outside(held, over));
    frames(program);
    held
}

/// The pane "Project" of one project, let go in its window over the panes
/// of another project, is a tab there: its tree, with the page that showed
/// it. Its own project's page shows without it. A press on a file in it
/// opens that file beside it, and "+ New terminal" opens the terminal
/// there, as a guest. Its tab closed there: the tree is in its own project's
/// pane again.
///
/// Red when a person cannot put the tree of one project beside another
/// project's panes: the window let go over them stays a window of its own.
/// Red too when a press in such a tree opens a pane behind another
/// project's tab, where nobody sees it.
#[test]
fn a_projects_tree_let_go_over_another_projects_panes_is_a_guest_there() {
    let place: Place = Place::new("tree_guest", &["main.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let mut program: Program<AppState> = place.start_and_look();
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let before: *const PageUi = std::ptr::from_ref(tree_ui(&program));

    // The pane "Project" in a window of its own, let go over Rover's panes.
    let held: WindowId = let_go_pane_over(&mut program, |_| PROJECT.side_pane, &rover);

    let guest: String = guest_path(&place.folder, TREE_PATH);
    assert_eq!(page(&program).open_files(), std::slice::from_ref(&guest), "a guest in Rover");
    assert_eq!(std::ptr::from_ref(guest_tree(&program, &guest)), before, "with the page that showed it in Moon Lander");
    let ui: &PageUi = content(&program);
    let says = |words: &str| (0..ui.page.nodes.len()).map(NodeId::from_index).any(|node| ui.text_of(node) == Some(words) && rect(&program, node).w > Epx::ZERO);
    assert!(says("Project") && says("Moon Lander"), "its tab names it and its project");
    let mut asks: Vec<WindowsAsk> = Vec::new();
    while let Some(ask) = program.take_windows_ask() {
        asks.push(ask);
    }
    assert_eq!(asks, [WindowsAsk::Close { id: held }], "the pane's window has nothing left to show");

    // A press on a file in it: Moon Lander's file opens in Rover, beside it.
    tap_in_guest_tree(&mut program, &guest, &RowKey::File("main.rs".to_string()));
    frames(&mut program);
    let file: String = guest_path(&place.folder, "main.rs");
    assert_eq!(page(&program).open_files(), [guest.clone(), file.clone()], "a guest too");
    let is_shown = |program: &Program<AppState>, path: &str| content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).is_some_and(|pane| content(program).is_pane_shown(pane));
    assert!(is_shown(&program, &guest) && is_shown(&program, &file), "the tree stays in view beside the file");

    // Pressed once more, the file is open already: the tree has the keyboard.
    tap_in_guest_tree(&mut program, &guest, &RowKey::File("main.rs".to_string()));
    frames(&mut program);
    assert!(guest_tree(&program, &guest).input.focused().is_some(), "for its arrow keys");

    // "+ New terminal" in it: the terminal opens in Rover, a guest. It takes
    // the place of the file, which was looked at.
    frames(&mut program);
    tap_in_guest_tree(&mut program, &guest, &RowKey::NewTerminal);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    frames(&mut program);
    let terminal: String = guest_path(&place.folder, &terminal_path(0));
    assert_eq!(page(&program).open_files(), [guest.clone(), terminal.clone()], "the terminal is a guest beside the tree");
    assert!(is_shown(&program, &guest) && is_shown(&program, &terminal), "the tree stays in view beside the terminal");
    let rows: Vec<RowKey> = {
        let ui: &PageUi = guest_tree(&program, &guest);
        ui.rows(TREE.rows).into_iter().filter_map(|row| ui.row_key(row).and_then(RowKey::of)).collect()
    };
    assert!(rows.contains(&RowKey::Terminal(0)), "the tree lists it: {rows:?}");

    // Moon Lander's page shows without its tree.
    show_project(&mut program, &place.folder);
    frames(&mut program);
    assert_eq!(rect(&program, PROJECT.side_pane).w, Epx::ZERO, "the pane \"Project\" is away");
    assert_eq!(page(&program).open_files(), Vec::<String>::new().as_slice());

    // Its tab closed in Rover: the tree is at home again.
    show_project(&mut program, &rover);
    assert!(program.with_child_page(shown_box(&program), |page: &mut ProjectPage, host| page.close_pane(host, &guest)));
    frames(&mut program);
    assert_eq!(page(&program).open_files(), [terminal]);
    show_project(&mut program, &place.folder);
    frames(&mut program);
    assert!(rect(&program, PROJECT.side_pane).w > Epx::ZERO && tree_rect(&program, TREE.rows).h > Epx::ZERO, "the pane \"Project\" shows its tree");
    assert!(side_pane(&program).iter().any(|row| row == "  + New terminal"), "with its rows: {:?}", side_pane(&program));
    assert!(tree_ui(&program).is_opened(TREE.lists, &ItemKey::from(&RowKey::List(List::WorkingOn))), "as open as it was in Rover");
}

/// The pane "Project", another project's tree, and two files: the person gives
/// both trees a width by the bars beside them. The file next to the tree closes:
/// the other file takes the room, and the trees stay as wide as they were.
///
/// Red when the tree of another project grows with each file closed beside it,
/// and the person makes it narrow again and again.
#[test]
fn a_guest_tree_keeps_its_width_as_a_file_closes() {
    let (place, rover, mut program) = two_projects("tree_width", &[("main.rs", "moon\n")]);
    std::fs::write(rover.join("plan.txt"), "rover\n").expect("the file can be written");
    program.files_changed(&[rover.join("plan.txt")]);
    show_project(&mut program, &rover);
    open_and_keep(&mut program, "plan.txt");
    show_project(&mut program, &place.folder);
    let_go_pane_over(&mut program, |_| PROJECT.side_pane, &rover);
    drag_bar_of(&mut program, PROJECT.side_pane.node(), Epx(-120.0));
    let tree: String = guest_path(&place.folder, TREE_PATH);
    open_and_keep(&mut program, "notes.txt");
    for (path, beside, side) in [(tree.as_str(), "plan.txt", Side::Left), ("notes.txt", tree.as_str(), Side::Right)] {
        let (pane, beside): (NodeId, NodeId) = (pane_of(&program, path), pane_of(&program, beside));
        assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| _ = host.ui.move_pane_beside(pane, beside, side)));
        frames(&mut program);
        // Room for two beside each other: none goes below 200.
        if path == tree {
            drag_bar_of(&mut program, pane, Epx(220.0));
        }
    }
    let places = |program: &Program<AppState>| -> [RectEpx; 3] { [PROJECT.side_pane.node(), pane_of(program, &tree), pane_of(program, "plan.txt")].map(|pane| rect(program, pane)) };
    let tree_pane: NodeId = pane_of(&program, &tree);
    drag_bar_of(&mut program, tree_pane, Epx(20.0));
    let before: [RectEpx; 3] = places(&program);
    let notes: RectEpx = rect(&program, pane_of(&program, "notes.txt"));
    assert!(before[0].x < before[1].x && before[1].x < notes.x && notes.x < before[2].x, "in this order: {before:?} {notes:?}");

    assert!(program.with_child_page(shown_box(&program), |page: &mut ProjectPage, host| page.close_pane(host, "notes.txt")));
    frames(&mut program);

    let after: [RectEpx; 3] = places(&program);
    assert!((0..2).all(|at| (after[at].w - before[at].w).0.abs() < 0.1), "both trees: {before:?} {after:?}");
    assert!((after[2].w - before[2].w - notes.w).0.abs() < 2.0, "the other file has the room: {before:?} {after:?}");
}

/// A tree that is a guest in another project's panes, let go in its pane's
/// window over the panes of its own project, is that project's pane
/// "Project" again, with the page that showed it.
///
/// Red when a tree dragged back to its project stays a tab of the other
/// project, or comes back with its folders closed and its place lost.
#[test]
fn a_guest_tree_let_go_over_its_own_projects_panes_is_its_pane_again() {
    let place: Place = Place::new("tree_guest_home", &["main.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let mut program: Program<AppState> = place.start_and_look();
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    let before: *const PageUi = std::ptr::from_ref(tree_ui(&program));
    let_go_pane_over(&mut program, |_| PROJECT.side_pane, &rover);
    let guest: String = guest_path(&place.folder, TREE_PATH);
    assert_eq!(page(&program).open_files(), std::slice::from_ref(&guest), "a guest in Rover");

    let key: ItemKey = ItemKey::from(guest.as_str());
    let_go_pane_over(&mut program, |ui| ui.row_for_key(PROJECT.panes, &key).expect("the guest's pane"), &place.folder);
    assert!(rect(&program, PROJECT.side_pane).w > Epx::ZERO, "the pane \"Project\" shows in Moon Lander");
    assert_eq!(std::ptr::from_ref(tree_ui(&program)), before, "with the page that showed the tree all the while");
    assert!(tree_rect(&program, TREE.rows).h > Epx::ZERO && side_pane(&program).iter().any(|row| row == "Working on"));
    tap(&mut program, &RowKey::File("main.rs".to_string()));
    frames(&mut program);
    assert_eq!(page(&program).open_files(), ["main.rs".to_string()], "a press in it opens in Moon Lander again");
    show_project(&mut program, &rover);
    assert_eq!(page(&program).open_files(), Vec::<String>::new().as_slice(), "Rover has no guest left");
}

pub const FILE: file_page::Names = file_page::NAMES;

/// Moon Lander with `files`, a path and its text each, and Rover with
/// `notes.txt`: both open, Moon Lander's tab picked.
pub fn two_projects(name: &str, files: &[(&str, &str)]) -> (Place, PathBuf, Program<AppState>) {
    let paths: Vec<&str> = files.iter().map(|(path, _)| *path).collect();
    let place: Place = Place::new(name, &paths);
    for (path, text) in files {
        std::fs::write(place.folder.join(path), text).expect("the file can be written");
    }
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    std::fs::write(rover.join("notes.txt"), "to the crater\n").expect("the file can be written");
    let mut program: Program<AppState> = place.start_and_look();
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    (place, rover, program)
}

/// Opens the file at `path` of the project whose tab shows, and keeps it.
pub fn open_and_keep(program: &mut Program<AppState>, path: &str) {
    assert!(program.with_child_page(shown_box(program), |page: &mut ProjectPage, host| {
        page.open_link(host, path.to_string());
        page.keep_file(host, path);
    }));
    read(program, path);
}

pub fn pane_of(program: &Program<AppState>, path: &str) -> NodeId {
    content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).unwrap_or_else(|| panic!("no pane for `{path}`"))
}

/// Calls `call` with the page of the open file at `path`, of the project whose
/// tab shows.
pub fn in_file<R>(program: &mut Program<AppState>, path: &str, call: impl FnOnce(&mut FilePage, &mut Host<'_, AppState>) -> R) -> R {
    let pane: NodeId = pane_of(program, path);
    let mut answer: Option<R> = None;
    program.with_child_page(shown_box(program), |_: &mut ProjectPage, host| {
        host.with_child_page(PROJECT.open_files.at(pane).content, |file: &mut FilePage, host| answer = Some(call(file, host)));
    });
    answer.unwrap_or_else(|| panic!("no page for `{path}`"))
}

/// Frames until the page of the open file at `path` knows what the disk holds.
pub fn read(program: &mut Program<AppState>, path: &str) {
    let started: std::time::Instant = std::time::Instant::now();
    frames(program);
    while in_file(program, path, |file, _| file.is_reading()) {
        assert!(started.elapsed() < std::time::Duration::from_secs(20), "the read ends");
        std::thread::sleep(std::time::Duration::from_millis(1));
        frame(program);
    }
    frames(program);
}

/// Types `words` at the start of the text of the open file at `path`.
fn type_at_start(program: &mut Program<AppState>, path: &str, words: &str) {
    let text: RectEpx = in_file(program, path, |_, host| host.ui.layout().expect("laid out").rect(FILE.code));
    tap_at(program, text.center());
    program.key(Key::Home, Mods { ctrl: true, ..Mods::NONE });
    for letter in words.chars() {
        program.key(Key::Char(letter), Mods::NONE);
    }
    frame(program);
    frame(program);
}

/// How many places of the page of the project whose tab shows say `words`.
pub fn count_of(program: &Program<AppState>, words: &str) -> usize {
    let ui: &PageUi = content(program);
    (0..ui.page.nodes.len()).map(NodeId::from_index).filter(|node| ui.text_of(*node) == Some(words) && rect(program, *node).w > Epx::ZERO).count()
}

/// While panes of two projects lie in one page, the tab of each says its
/// project, that of the pane "Project" too, and what stands over a file stays as it was in its own project.
/// With one project's panes alone, no tab does.
///
/// Red when a person with a `main.rs` of each of two projects open cannot
/// tell the tabs apart, or loses "Wrap" over a file they dragged.
#[test]
fn tabs_say_their_projects_while_panes_of_two_lie_together() {
    let (place, rover, mut program) = two_projects("guest_names", &[("main.rs", "fn main() {}\n")]);
    open_and_keep(&mut program, "main.rs");
    assert_eq!(count_of(&program, "Moon Lander"), 0, "one project's panes");
    show_project(&mut program, &rover);
    open_and_keep(&mut program, "notes.txt");
    assert_eq!(count_of(&program, "Rover"), 0, "one project's panes");
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, "main.rs", &rover);

    let guest: String = guest_path(&place.folder, "main.rs");
    assert_eq!(page(&program).open_files(), ["notes.txt".to_string(), guest.clone()]);
    assert_eq!((count_of(&program, "Moon Lander"), count_of(&program, "Rover")), (1, 2), "the tab of each file, and that of the pane \"Project\"");
    let over: project_page::OpenFilesSlot = PROJECT.open_files.at(pane_of(&program, &guest));
    assert!(is_shown(&program, over.wrap_lines), "\"Wrap\" is over it");
    assert_eq!(content(&program).text_of(over.file_path), Some("main.rs"), "its path in its own project");

    assert!(program.with_child_page(shown_box(&program), |page: &mut ProjectPage, host| page.close_pane(host, &guest)));
    frames(&mut program);
    assert_eq!(count_of(&program, "Rover"), 0, "one project's panes again");
}

/// A project that closes takes its file along that lies among another
/// project's panes, once what was typed in it is on the disk. The project
/// opened again has the file open.
///
/// Red when a file of a project that is closed stays open in another one, or
/// when closing the project loses what was typed there.
#[test]
fn a_project_that_closes_saves_and_closes_its_file_in_another_project() {
    let (place, rover, mut program) = two_projects("guest_file_closed", &[("a.txt", "land\n")]);
    open_and_keep(&mut program, "a.txt");
    let_go_over(&mut program, "a.txt", &rover);
    let guest: String = guest_path(&place.folder, "a.txt");
    type_at_start(&mut program, &guest, "soon ");
    assert_eq!(std::fs::read_to_string(place.folder.join("a.txt")).unwrap(), "land\n", "not saved yet");
    let unsaved = |program: &Program<AppState>| program.app().unsaved_files.iter().map(|file| (file.project.clone(), file.path.clone())).collect::<Vec<_>>();
    assert_eq!(unsaved(&program), [(place.folder.clone(), "a.txt".to_string())], "under its own project");

    close_project(&mut program, "Moon Lander");
    frames(&mut program);
    assert_eq!(std::fs::read_to_string(place.folder.join("a.txt")).unwrap(), "soon land\n");
    assert_eq!((page(&program).folder(), page(&program).open_files()), (rover.as_path(), Vec::<String>::new().as_slice()), "Rover has no guest left");
    assert_eq!(unsaved(&program), []);
    show_project(&mut program, &place.folder);
    assert_eq!(page(&program).open_files(), ["a.txt".to_string()], "open again with its project");
}

/// A press on a file in the pane "Project" that is in a window of its own
/// opens the file in that window, beside the tree. The next one takes its
/// place there, and the file that was looked at in the first window stays.
///
/// Red when such a press opens the file in another window, where the person
/// does not look, or closes the file they looked at there.
#[test]
fn a_press_in_a_tree_in_its_own_window_opens_in_that_window() {
    let (_place, _rover, mut program) = two_projects("tree_window", &[("a.txt", "a"), ("b.txt", "b"), ("c.txt", "c")]);
    tap(&mut program, &RowKey::File("a.txt".to_string()));
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_to_window(PROJECT.side_pane, SizeEpx::new(1000.0, 800.0)).is_some())));
    frames(&mut program);
    let window_of = |program: &Program<AppState>, pane: NodeId| content(program).runtime.pane_window_of(&content(program).page, pane);
    let trees = window_of(&program, PROJECT.side_pane);
    assert!(trees.is_some());

    tap(&mut program, &RowKey::File("b.txt".to_string()));
    frames(&mut program);
    assert_eq!(page(&program).open_files(), ["a.txt".to_string(), "b.txt".to_string()], "the file looked at in the first window stays");
    assert_eq!((window_of(&program, pane_of(&program, "a.txt")), window_of(&program, pane_of(&program, "b.txt"))), (None, trees));
    assert!(content(&program).is_pane_shown(PROJECT.side_pane) && content(&program).is_pane_shown(pane_of(&program, "b.txt")), "side by side");

    tap(&mut program, &RowKey::File("c.txt".to_string()));
    frames(&mut program);
    assert_eq!(page(&program).open_files(), ["a.txt".to_string(), "c.txt".to_string()], "in the place of the one looked at there");
    assert_eq!(window_of(&program, pane_of(&program, "c.txt")), trees);
}

/// The button that hides the project's tree, for a tree that is elsewhere: in a
/// window of its own that window goes too, and comes back with the tree. For a
/// tree that is a guest in another project the button is not lit, and shows it
/// there.
///
/// Red when an empty window stays after the press, or when a press on the
/// button shows the pane "Project" with no tree in it.
#[test]
fn the_trees_button_works_for_a_tree_that_is_elsewhere() {
    let (place, rover, mut program) = two_projects("tree_button_elsewhere", &[("a.txt", "a")]);
    let is_lit = |program: &Program<AppState>| content(program).is_checked(PROJECT.tree_button);
    let press = |program: &mut Program<AppState>| {
        let at: PointEpx = rect(program, PROJECT.tree_button).center();
        tap_at(program, at);
        frames(program);
    };
    let window_of_tree = |program: &Program<AppState>| content(program).runtime.pane_window_of(&content(program).page, PROJECT.side_pane);
    let windows_shown = |program: &Program<AppState>| content(program).runtime.pane_windows(&content(program).page).len();
    tap(&mut program, &RowKey::File("a.txt".to_string()));
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_to_window(PROJECT.side_pane, SizeEpx::new(1000.0, 800.0)).is_some())));
    frames(&mut program);
    assert!(is_lit(&program) && window_of_tree(&program).is_some());
    press(&mut program);
    assert!(!is_lit(&program));
    assert_eq!(windows_shown(&program), 0, "no empty window stays");
    press(&mut program);
    assert!(is_lit(&program) && window_of_tree(&program).is_some() && tree_rect(&program, TREE.rows).h > Epx::ZERO, "in a window as before");

    let window = window_of_tree(&program).expect("its window");
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.runtime.close_pane_window(&host.ui.page, window))));
    frames(&mut program);
    let_go_pane_over(&mut program, |_| PROJECT.side_pane, &rover);
    show_project(&mut program, &place.folder);
    frames(&mut program);
    assert!(!is_lit(&program), "its tree is not here");
    press(&mut program);
    assert!(program.app().tabs.picked.as_ref() == Some(&rover), "the tree shows where it is");
    show_project(&mut program, &place.folder);
    frames(&mut program);
    assert!(!is_lit(&program) && rect(&program, PROJECT.side_pane).w == Epx::ZERO, "no pane with nothing in it");
}

/// A press on a file opens it in one place whichever tree it is pressed in,
/// the project's own or another project's that is a guest: in the group of
/// tabs the person used last, but for those that show a tree. A tree that
/// shares its group with a file stays in view.
///
/// Red when a file pressed in a guest tree opens over that tree, and one
/// pressed in the project's own tree opens elsewhere.
#[test]
fn a_file_opens_in_one_place_from_any_tree() {
    let (place, rover, mut program) = two_projects("tree_any", &[("main.rs", "moon\n"), ("b.txt", "b\n")]);
    for name in ["plan.txt", "todo.txt"] {
        std::fs::write(rover.join(name), "rover\n").expect("the file can be written");
        program.files_changed(&[rover.join(name)]);
    }
    // In Rover: `notes.txt` at the left, `plan.txt` beside it.
    show_project(&mut program, &rover);
    open_and_keep(&mut program, "notes.txt");
    open_and_keep(&mut program, "plan.txt");
    let (notes, plan): (NodeId, NodeId) = (pane_of(&program, "notes.txt"), pane_of(&program, "plan.txt"));
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| assert!(host.ui.move_pane_beside(plan, notes, turbodot::gogo::Side::Right))));
    frames(&mut program);
    // Moon Lander's tree, a tab over `notes.txt`.
    show_project(&mut program, &place.folder);
    let_go_pane_at(&mut program, |_| PROJECT.side_pane, &rover, |program| rect(program, pane_of(program, "notes.txt")).center());
    let tree: String = guest_path(&place.folder, TREE_PATH);
    let is_shown = |program: &Program<AppState>, path: &str| content(program).is_pane_shown(pane_of(program, path));
    assert!(is_shown(&program, &tree) && !is_shown(&program, "notes.txt") && is_shown(&program, "plan.txt"), "the tree is a tab beside `notes.txt`");
    let place_of_files: RectEpx = rect(&program, pane_of(&program, "plan.txt"));
    let shows_there = |program: &Program<AppState>, path: &str| is_shown(program, path) && rect(program, pane_of(program, path)) == place_of_files;

    let text: RectEpx = in_file(&mut program, "plan.txt", |_, host| host.ui.layout().expect("laid out").rect(FILE.code));
    tap_at(&mut program, text.center());
    tap_in_guest_tree(&mut program, &tree, &RowKey::File("main.rs".to_string()));
    frames(&mut program);
    assert!(shows_there(&program, &guest_path(&place.folder, "main.rs")) && is_shown(&program, &tree), "from Moon Lander's tree");
    tap(&mut program, &RowKey::File("todo.txt".to_string()));
    frames(&mut program);
    assert!(shows_there(&program, "todo.txt") && is_shown(&program, &tree), "from Rover's tree");
    assert_eq!(page(&program).open_files(), ["notes.txt".to_string(), "plan.txt".to_string(), tree.clone(), "todo.txt".to_string()], "in the place of the one looked at");

    // Ctrl+P while the person is in a tree: there too.
    for (is_in_guest, name) in [(true, "main.rs"), (false, "b.txt")] {
        if is_in_guest { tap_in_guest_tree(&mut program, &tree, &RowKey::List(List::Todos)) } else { tap(&mut program, &RowKey::List(List::Todos)) }
        crate::go_to::ask_for(&mut program, name);
        until(&mut program, |program| files_to_go_to(program) == [(place.folder.clone(), name.to_string())]);
        program.key(Key::Enter, Mods::NONE);
        frames(&mut program);
        assert!(shows_there(&program, &guest_path(&place.folder, name)) && is_shown(&program, &tree), "`{name}` by Ctrl+P");
    }
}

/// A link in a file that is a guest opens its own project's file in the same
/// group of tabs. A file that is open in its own project comes from there
/// with its page, at the line asked for.
///
/// Red when such a link looks for the file in the project it is pressed in,
/// or opens it elsewhere than where the person pressed.
#[test]
fn a_link_in_a_guest_file_opens_in_its_group_of_tabs() {
    let (place, rover, mut program) = two_projects("guest_link", &[("plan.md", "[code](main.rs)\n"), ("main.rs", "one\ntwo\nthree\n")]);
    open_and_keep(&mut program, "main.rs");
    let before: *const FilePage = in_file(&mut program, "main.rs", |file, _| std::ptr::from_ref(file));
    open_and_keep(&mut program, "plan.md");
    show_project(&mut program, &rover);
    open_and_keep(&mut program, "notes.txt");
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, "plan.md", &rover);
    let [plan, main]: [String; 2] = ["plan.md", "main.rs"].map(|path| guest_path(&place.folder, path));
    let is_shown = |program: &Program<AppState>, path: &str| content(program).is_pane_shown(pane_of(program, path));
    assert!(is_shown(&program, &plan) && is_shown(&program, "notes.txt"), "beside each other");

    let text: RectEpx = in_file(&mut program, &plan, |_, host| host.ui.layout().expect("laid out").rect(FILE.markdown));
    tap_at(&mut program, PointEpx { x: text.x + Epx(32.0), y: text.y + Epx(32.0) });
    frames(&mut program);
    assert_eq!(page(&program).open_files(), ["notes.txt".to_string(), plan.clone(), main.clone()]);
    assert!(is_shown(&program, &main) && is_shown(&program, "notes.txt") && !is_shown(&program, &plan), "over the file with the link");
    assert_eq!(in_file(&mut program, &main, |file, _| std::ptr::from_ref(file)), before, "with the page that showed it in Moon Lander");

    // As a chat's link to a line does.
    assert!(program.with_child_page(shown_box(&program), |page: &mut ProjectPage, host| page.open_at_of(host, &place.folder, "main.rs", 3)));
    frames(&mut program);
    assert_eq!(in_file(&mut program, &main, |file, host| file.caret(host)).map(|at| at.0), Some("one\ntwo\n".len()));
}

/// A file renamed in its own project's tree keeps its pane among another
/// project's, with what was typed in it, and closes there once it is
/// deleted.
///
/// Red when the pane of a renamed file says "Missing file" there, or loses
/// what was typed.
#[test]
fn a_file_renamed_or_deleted_at_home_is_so_in_another_project() {
    let (place, rover, mut program) = two_projects("guest_renamed", &[("a.txt", "land\n")]);
    open_and_keep(&mut program, "a.txt");
    let_go_over(&mut program, "a.txt", &rover);
    type_at_start(&mut program, &guest_path(&place.folder, "a.txt"), "soon ");

    show_project(&mut program, &place.folder);
    let keys = |program: &mut Program<AppState>, keys: &[Key]| {
        for key in keys {
            program.key(*key, Mods::NONE);
            frame(program);
            frame(program);
        }
    };
    let pick = |program: &mut Program<AppState>, path: &str| {
        let key: ItemKey = ItemKey::from(&RowKey::File(path.to_string()));
        assert!(program.with_child_page(shown_box(program), |_: &mut ProjectPage, host| {
            host.with_child_page(PROJECT.tree, |_: &mut storvald::project_tree_page::ProjectTreePage, host| {
                host.ui.set_selected(TREE.lists, std::slice::from_ref(&key)).expect("one row");
                let row: NodeId = host.ui.row_for_key(TREE.lists, &key).expect("its row");
                host.focus(row);
            });
        }));
        frames(program);
    };
    pick(&mut program, "a.txt");
    keys(&mut program, &[Key::F(2), Key::Char('b'), Key::Enter]);
    assert_eq!(std::fs::read_to_string(place.folder.join("b.txt")).expect("renamed"), "soon land\n", "with what was typed");
    show_project(&mut program, &rover);
    let guest: String = guest_path(&place.folder, "b.txt");
    assert_eq!(page(&program).open_files(), std::slice::from_ref(&guest), "it keeps its pane");
    read(&mut program, &guest);
    assert_eq!(in_file(&mut program, &guest, |_, host| host.ui.source_of(FILE.code).map(str::to_string)).as_deref(), Some("soon land\n"));
    assert_eq!((count_of(&program, "b.txt") > 0, count_of(&program, "a.txt")), (true, 0), "its tab too");

    show_project(&mut program, &place.folder);
    pick(&mut program, "b.txt");
    keys(&mut program, &[Key::Delete, Key::Enter]);
    until(&mut program, |_| !place.folder.join("b.txt").exists());
    frames(&mut program);
    show_project(&mut program, &rover);
    assert_eq!(page(&program).open_files(), Vec::<String>::new().as_slice(), "closed with the file");
}

/// Alt+Left passes over a file of a project that is closed.
///
/// Red when the key does nothing there, as if the way back ended.
#[test]
fn alt_left_passes_over_a_file_of_a_closed_project() {
    let (place, rover, mut program) = two_projects("guest_jump", &[("a.txt", "land\n")]);
    std::fs::write(rover.join("map.txt"), "north\n").expect("the file can be written");
    open_and_keep(&mut program, "a.txt");
    show_project(&mut program, &rover);
    open_and_keep(&mut program, "notes.txt");
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, "a.txt", &rover);
    open_and_keep(&mut program, "map.txt");
    close_project(&mut program, "Moon Lander");
    frames(&mut program);
    assert_eq!(page(&program).open_files(), ["notes.txt".to_string(), "map.txt".to_string()]);

    program.key(Key::Left, Mods { alt: true, ..Mods::NONE });
    frames(&mut program);
    assert!(page(&program).is_in_use("notes.txt"), "before the guest");
}

/// Storvald closed, and started again on the same data.
pub fn started_again(place: &Place, mut program: Program<AppState>) -> Program<AppState> {
    program.quitting();
    drop(program);
    let mut again: Program<AppState> = place.start();
    frames(&mut again);
    again
}

/// After a start, panes of one project lie among another project's as the
/// last run left them: a file with its tab, a terminal, the tree with its
/// rows. Their own project has no pane of them.
///
/// Red when a start puts such panes back into their own project, or shows
/// their places empty.
#[test]
fn panes_lie_among_another_projects_after_a_start() {
    let (place, rover, mut program) = two_projects("guest_start", &[("main.rs", "one\n")]);
    open_and_keep(&mut program, "main.rs");
    show_project(&mut program, &rover);
    open_and_keep(&mut program, "notes.txt");
    show_project(&mut program, &place.folder);
    tap(&mut program, &RowKey::NewTerminal);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    frames(&mut program);
    let_go_over(&mut program, "main.rs", &rover);
    show_project(&mut program, &place.folder);
    let_go_over(&mut program, &terminal_path(0), &rover);
    show_project(&mut program, &place.folder);
    let_go_pane_over(&mut program, |_| PROJECT.side_pane, &rover);
    let [main, terminal, tree]: [String; 3] = ["main.rs", &terminal_path(0), TREE_PATH].map(|path| guest_path(&place.folder, path));
    let places = |program: &Program<AppState>| [&main, &terminal, &tree].map(|path| rect(program, pane_of(program, path)));
    let before: [RectEpx; 3] = places(&program);

    let mut program: Program<AppState> = started_again(&place, program);
    assert_eq!(page(&program).folder(), rover, "Rover's tab is picked, as it was");
    assert_eq!(page(&program).open_files(), ["notes.txt".to_string(), main.clone(), terminal.clone(), tree.clone()]);
    assert_eq!(places(&program), before, "each where it was");
    assert_eq!((count_of(&program, "main.rs") > 0, count_of(&program, "Moon Lander")), (true, 3), "the tabs name them and their project");
    until(&mut program, |program| guest_tree(program, &tree).rows(TREE.rows).len() > 3);
    let key: ItemKey = ItemKey::from(terminal.as_str());
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| _ = host.ui.pick_tab(PROJECT.panes, &project_page::Pane::File(key))));
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 2);
    show_project(&mut program, &place.folder);
    assert_eq!(page(&program).open_files(), Vec::<String>::new().as_slice(), "no pane of them at home");
    assert_eq!(rect(&program, PROJECT.side_pane).w, Epx::ZERO, "the tree is in Rover");

    // Rover closed: they are at home again, also after a start.
    close_project(&mut program, "Rover");
    frames(&mut program);
    let mut program: Program<AppState> = started_again(&place, program);
    assert_eq!(page(&program).open_files(), ["main.rs".to_string(), terminal_path(0)]);
    assert!(rect(&program, PROJECT.side_pane).w > Epx::ZERO && tree_rect(&program, TREE.rows).h > Epx::ZERO, "its tree too");
    show_project(&mut program, &rover);
    assert_eq!(page(&program).open_files(), ["notes.txt".to_string()], "and Rover opens without them");
}

/// A file in a window of its own has that window after a start that picks
/// another project's tab, and the window shows the file. The panes behind
/// that tab start nothing until their tab is picked.
///
/// Red when a window the person left open comes back only with its project's
/// tab, or when a start runs the terminals of every open project.
#[test]
fn a_files_window_is_there_after_a_start_on_another_tab() {
    let (place, rover, mut program) = two_projects("window_start", &[("main.rs", "one\n")]);
    tap(&mut program, &RowKey::NewTerminal);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    open_and_keep(&mut program, "main.rs");
    assert!(program.with_child_page(shown_box(&program), |_: &mut ProjectPage, host| {
        let pane: NodeId = host.ui.row_for_key(PROJECT.panes, &ItemKey::from("main.rs")).expect("the pane");
        assert!(host.ui.move_pane_to_window(pane, SizeEpx::new(400.0, 300.0)).is_some());
    }));
    frames(&mut program);
    show_project(&mut program, &rover);
    frames(&mut program);

    let mut program: Program<AppState> = started_again(&place, program);
    assert_eq!(page(&program).folder(), rover);
    let asks: Vec<WindowsAsk> = std::iter::from_fn(|| program.take_windows_ask()).collect();
    let [WindowsAsk::OpenPaneWindow { id, options, .. }] = asks.as_slice() else { panic!("one window: {asks:?}") };
    assert_eq!(options.size, SizeEpx::new(400.0, 300.0));
    assert!(program.is_pane_window_shown(*id));
    // Its page reads the file on a thread.
    let mut shown: Option<String> = None;
    for _ in 0..500 {
        program.with_page(|_: &mut ShellPage, host| _ = host.with_every_page(|_: &mut FilePage, host| shown = host.ui.source_of(FILE.code).map(str::to_string)));
        if shown.as_deref().is_some_and(|text| !text.is_empty()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
        frame(&mut program);
    }
    assert_eq!(shown.as_deref(), Some("one\n"), "the window shows the file");
    assert_eq!(place.programs.started.lock().unwrap().len(), 1, "the terminal behind Rover's tab waits");

    show_project(&mut program, &place.folder);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 2);
}

/// A file that was deleted while Storvald was closed has no pane after the
/// next start, among another project's panes too.
///
/// Red when its tab stays there with "Missing file".
#[test]
fn a_guest_file_deleted_between_two_runs_is_closed() {
    let (place, rover, mut program) = two_projects("guest_gone", &[("a.txt", "a\n"), ("b.txt", "b\n")]);
    for path in ["a.txt", "b.txt"] {
        show_project(&mut program, &place.folder);
        open_and_keep(&mut program, path);
        let_go_over(&mut program, path, &rover);
    }
    program.quitting();
    drop(program);
    std::fs::remove_file(place.folder.join("a.txt")).expect("the file can be deleted");
    let mut program: Program<AppState> = place.start();
    until(&mut program, |program| page(program).open_files() == [guest_path(&place.folder, "b.txt")]);
}
