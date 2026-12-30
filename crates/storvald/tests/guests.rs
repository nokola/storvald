//! The tree of one project as a guest in another project's panes.

use crate::place;

use std::path::PathBuf;

use place::*;
use storvald::AppState;
use storvald::pane_kind::{TREE_PATH, guest_path};
use storvald::project_page::ProjectPage;
use storvald::side_rows::{List, RowKey};
use storvald::terminal::terminal_path;
use turbodot::gogo::{NodeId, PointEpx, RectEpx, SizeEpx};
use turbodot::prelude::{Epx, ItemKey, PageUi};
use turbodot::{Program, WindowId, WindowsAsk};

/// The page of the tree in the pane with the path `guest`, of the project
/// whose tab shows.
fn guest_tree<'a>(program: &'a Program<AppState>, guest: &str) -> &'a PageUi {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(guest)).expect("the tree has a pane there");
    program.child_page_ui_in(&[SHELL.content, PROJECT.open_files.at(pane).content]).expect("the tree's page")
}

/// Presses the row `key` of the tree in the pane with the path `guest`.
fn tap_in_guest_tree(program: &mut Program<AppState>, guest: &str, key: &RowKey) {
    let ui: &PageUi = guest_tree(program, guest);
    let row: NodeId = ui.rows(TREE.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(key))).unwrap_or_else(|| panic!("no row for `{key:?}` there"));
    let rect: RectEpx = ui.layout().expect("laid out").rect(row);
    assert!(rect.h > Epx::ZERO, "{key:?} shows");
    tap_at(program, PointEpx { x: rect.x + Epx(60.0), y: rect.y + rect.h / 2.0 });
}

/// The pane `pane` of the project whose tab shows goes into a window of
/// its own. The tab of the project in `to` is picked, and the window is let
/// go over that project's panes.
fn let_go_pane_over(program: &mut Program<AppState>, pane: impl Fn(&PageUi) -> NodeId, to: &std::path::Path) -> WindowId {
    while program.take_windows_ask().is_some() {}
    assert!(program.with_child_page(SHELL.content, |_: &mut ProjectPage, host| {
        let pane: NodeId = pane(host.ui);
        assert!(host.ui.move_pane_to_window(pane, SizeEpx::new(320.0, 480.0)).is_some());
    }));
    frames(program);
    let Some(WindowsAsk::OpenPaneWindow { id: held, .. }) = program.take_windows_ask() else { panic!("the program asks for the pane's window") };
    show_project(program, to);
    frames(program);
    let (page_box, panes): (RectEpx, RectEpx) = (program.ui().layout().expect("laid out").rect(SHELL.content), rect(program, PROJECT.panes));
    let over: PointEpx = PointEpx { x: page_box.x + panes.right() - Epx(30.0), y: page_box.y + panes.center().y };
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
    let full: String = place.folder.join("main.rs").to_string_lossy().replace('\\', "/");
    assert_eq!(page(&program).open_files(), [guest.clone(), full.clone()], "by its full path");
    let is_shown = |program: &Program<AppState>, path: &str| content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).is_some_and(|pane| content(program).is_pane_shown(pane));
    assert!(is_shown(&program, &guest) && is_shown(&program, &full), "the tree stays in view beside the file");

    // "+ New terminal" in it: the terminal opens in Rover, a guest.
    tap_in_guest_tree(&mut program, &guest, &RowKey::List(List::Terminals));
    frames(&mut program);
    tap_in_guest_tree(&mut program, &guest, &RowKey::NewTerminal);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    frames(&mut program);
    let terminal: String = guest_path(&place.folder, &terminal_path(0));
    assert_eq!(page(&program).open_files(), [guest.clone(), full.clone(), terminal.clone()], "the terminal is a guest beside the tree");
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
    assert!(program.with_child_page(SHELL.content, |page: &mut ProjectPage, host| page.close_pane(host, &guest)));
    frames(&mut program);
    assert_eq!(page(&program).open_files(), [full, terminal]);
    show_project(&mut program, &place.folder);
    frames(&mut program);
    assert!(rect(&program, PROJECT.side_pane).w > Epx::ZERO && tree_rect(&program, TREE.rows).h > Epx::ZERO, "the pane \"Project\" shows its tree");
    assert!(side_pane(&program).iter().any(|row| row == "Terminals"), "with its rows: {:?}", side_pane(&program));
    assert!(tree_ui(&program).is_opened(TREE.lists, &ItemKey::from(&RowKey::List(List::Terminals))), "as open as it was in Rover");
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
    assert!(tree_rect(&program, TREE.rows).h > Epx::ZERO && side_pane(&program).iter().any(|row| row == "Terminals"));
    tap(&mut program, &RowKey::File("main.rs".to_string()));
    frames(&mut program);
    assert_eq!(page(&program).open_files(), ["main.rs".to_string()], "a press in it opens in Moon Lander again");
    show_project(&mut program, &rover);
    assert_eq!(page(&program).open_files(), Vec::<String>::new().as_slice(), "Rover has no guest left");
}
