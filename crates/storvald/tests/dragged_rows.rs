//! Rows of the tree dragged out: a file, a chat, a terminal, "+ New terminal"
//! and the others open as tabs where the person lets go.

use crate::place;

use std::path::PathBuf;

use place::*;
use storvald::AppState;
use storvald::file_icons::icon_of;
use storvald::pane_kind::{CREATE_PATH, TREE_PATH, guest_path};
use storvald::project_page::ProjectPage;
use storvald::sessions::{chat_path, session_of_chat};
use storvald::side_rows::{List, RowKey};
use storvald::terminal::terminal_path;
use storvald::ui::assets::icons;
use storvald::ui::project_page::Pane;
use turbodot::gogo::{Draw, ImageKey, NodeId, Phase, PointEpx, RectEpx};
use turbodot::prelude::{Epx, ItemKey, PageUi, SizeEpx};
use turbodot::{Program, WindowsAsk};

/// The pane with the path `path` in the project whose tab shows.
fn pane(program: &Program<AppState>, path: &str) -> RectEpx {
    let pane: NodeId = content(program).row_for_key(PROJECT.panes, &ItemKey::from(path)).unwrap_or_else(|| panic!("`{path}` is open: {:?}", page(program).open_files()));
    rect(program, pane)
}

/// The mouse takes the row `key` of the tree, and holds it a little to the
/// right.
fn take_row(program: &mut Program<AppState>, key: &RowKey) -> f64 {
    let row: RectEpx = row_rect(program, key);
    assert!(row.h > Epx::ZERO, "{key:?} shows");
    let (start, t): (PointEpx, f64) = (PointEpx { x: row.x + Epx(60.0), y: row.center().y }, program_clock());
    program.touch(Phase::Down, start, t);
    program.touch(Phase::Move, PointEpx { x: start.x + Epx(15.0), y: start.y }, t + 0.1);
    t
}

/// Drags the row `key` of the tree to `to`, and lets go.
fn drag_row(program: &mut Program<AppState>, key: &RowKey, to: PointEpx) {
    let t: f64 = take_row(program, key);
    assert!(program.is_pane_dragged(), "{key:?} drags");
    program.touch(Phase::Move, to, t + 0.2);
    frame(program);
    program.touch(Phase::Up, to, t + 0.3);
    frames(program);
}

/// Near the right edge of the panes: a drop there splits what is there.
fn at_the_right(program: &Program<AppState>) -> PointEpx {
    let panes: RectEpx = rect(program, PROJECT.panes);
    PointEpx { x: panes.right() - Epx(12.0), y: panes.center().y }
}

/// The open files of the project whose tab shows, and the one in use.
fn open(program: &Program<AppState>) -> (Vec<String>, Option<String>) {
    let in_use: Option<String> = match content(program).picked_tab(PROJECT.panes) {
        Some(Pane::File(ItemKey::Str(path))) => Some(path),
        _ => None,
    };
    (page(program).open_files().to_vec(), in_use)
}

/// A file dragged out of the tree opens beside the one that is open, and is
/// kept: the file that was only looked at stays where it is. Dragged once more,
/// it moves. A press on a row still opens in the group in use.
///
/// Red when a person drags a file to the side of another one and nothing
/// happens, or it opens as a tab over the one they read, or takes its place.
#[test]
fn a_file_opens_where_it_is_let_go() {
    let place: Place = Place::new("drag_file", &["a.rs", "b.rs", "c.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    let (a, b): (RowKey, RowKey) = (RowKey::File("a.rs".to_string()), RowKey::File("b.rs".to_string()));
    tap(&mut program, &a);
    frames(&mut program);
    let alone: RectEpx = pane(&program, "a.rs");

    let to: PointEpx = at_the_right(&program);
    drag_row(&mut program, &b, to);
    assert_eq!(open(&program), (vec!["a.rs".to_string(), "b.rs".to_string()], Some("b.rs".to_string())));
    assert_eq!(page(&program).temporary_files(), ["a.rs"], "b.rs is kept, a.rs is still one to look at");
    let (of_a, of_b): (RectEpx, RectEpx) = (pane(&program, "a.rs"), pane(&program, "b.rs"));
    assert!(of_a.x == alone.x && of_b.x > of_a.x + Epx(100.0) && of_b.right() == alone.right(), "side by side: {of_a:?} {of_b:?}");

    // Open already: it moves, and opens no second time.
    drag_row(&mut program, &b, of_a.center());
    assert_eq!(page(&program).open_files().len(), 2);
    assert!(pane(&program, "a.rs").w == alone.w || pane(&program, "b.rs").w == alone.w, "two tabs of one group");

    // The one to look at is kept once it was dragged.
    drag_row(&mut program, &a, to);
    assert_eq!((page(&program).open_files().len(), page(&program).temporary_files().len()), (2, 0));
    assert!(pane(&program, "a.rs").x > pane(&program, "b.rs").x, "beside the other one");
}

/// "+ New terminal", "+ New session" and "+ Create" let go at the right of a
/// file open there, and so does a terminal's own row. One press of each makes
/// one: the drag is no press beside it.
///
/// Red when a person who drags "+ New terminal" beside their code gets it over
/// the code, or gets two.
#[test]
fn what_a_row_makes_opens_where_it_is_let_go() {
    let place: Place = Place::new("drag_makers", &["a.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    tap(&mut program, &RowKey::File("a.rs".to_string()));
    frames(&mut program);

    let to: PointEpx = at_the_right(&program);
    drag_row(&mut program, &RowKey::NewTerminal, to);
    until(&mut program, |_| place.programs.started.lock().unwrap().len() == 1);
    frames(&mut program);
    assert_eq!(program.app().terminals.len(), 1);
    assert_eq!(open(&program), (vec!["a.rs".to_string(), terminal_path(0)], Some(terminal_path(0))));
    assert!(pane(&program, &terminal_path(0)).x > pane(&program, "a.rs").x + Epx(100.0));

    // Its own row: over the file, it is a tab there.
    let over_file: PointEpx = pane(&program, "a.rs").center();
    drag_row(&mut program, &RowKey::Terminal(0), over_file);
    assert_eq!((program.app().terminals.len(), page(&program).open_files().len()), (1, 2), "the same terminal");
    let to: PointEpx = at_the_right(&program);
    drag_row(&mut program, &RowKey::Create, to);
    assert_eq!(open(&program).1.as_deref(), Some(CREATE_PATH));
    assert!(pane(&program, CREATE_PATH).x > Epx(600.0), "at the right: {:?}", pane(&program, CREATE_PATH));

    let to: PointEpx = at_the_right(&program);
    drag_row(&mut program, &RowKey::NewSession, to);
    let chats: Vec<String> = page(&program).open_files().iter().filter(|path| session_of_chat(path).is_some()).cloned().collect();
    assert_eq!(chats.len(), 1, "{:?}", page(&program).open_files());
    assert!(pane(&program, &chats[0]).x > pane(&program, CREATE_PATH).x, "at the right of Create");
}

/// A conversation held in another program, let go beside a file, is a session
/// of the project from then on. A press on its row only looks at it.
///
/// Red when its chat ends with its tab, though the person put it there.
#[test]
fn a_conversation_let_go_beside_a_file_is_kept() {
    let place: Place = Place::new("drag_conversation", &["a.rs"]);
    place.keep_conversation("a-1", &[said_elsewhere("user", "Make the boss fire", "2026-12-15T09:12:08.254Z"), said_elsewhere("assistant", "Done.", "2026-12-15T09:13:08.254Z")]);
    let mut program: Program<AppState> = place.start_and_look();
    until(&mut program, |program| working_on(program).len() == 2);
    open_earlier(&mut program);
    tap(&mut program, &RowKey::File("a.rs".to_string()));
    frames(&mut program);
    let to: PointEpx = at_the_right(&program);
    drag_row(&mut program, &RowKey::Conversation("a-1".to_string()), to);
    let [session] = place.sessions().try_into().expect("one session's folder");
    assert_eq!(page(&program).temporary_files(), ["a.rs"]);
    assert!(pane(&program, &chat_path(&session)).x > pane(&program, "a.rs").x + Epx(100.0));
    assert!(page(&program).side_rows().iter().any(|row| row.key == RowKey::EarlierSession(session.clone())), "a session of the project");
}

/// A folder, a list and a row let go over the tree open nothing, and no name
/// follows the mouse for a folder. Esc ends a drag, and so does the window's
/// title.
///
/// Red when a folder that is dragged by accident opens as an empty tab, or a
/// person cannot change their mind.
#[test]
fn a_drag_that_ends_in_nothing_opens_nothing() {
    let place: Place = Place::new("drag_nothing", &["a.rs"]);
    std::fs::create_dir_all(place.folder.join("docs")).expect("the folder can be made");
    std::fs::write(place.folder.join("docs").join("notes.md"), "text").expect("the file can be written");
    let mut program: Program<AppState> = place.start_and_look();
    let to: PointEpx = at_the_right(&program);
    for key in [RowKey::File("docs".to_string()), RowKey::List(List::Files)] {
        let t: f64 = take_row(&mut program, &key);
        assert!(!program.is_pane_dragged(), "{key:?} does not drag");
        program.touch(Phase::Up, to, t + 0.2);
        frames(&mut program);
    }
    let file: RowKey = RowKey::File("a.rs".to_string());
    let over_tree: PointEpx = row_rect(&program, &RowKey::NewTerminal).center();
    drag_row(&mut program, &file, over_tree);
    // As the line under its name says: over the window's title, on a project's
    // tab and beside them all.
    let tab: RectEpx = program.ui().layout().expect("laid out").rect(project_tab(&program, 0));
    for over_title in [tab.center(), PointEpx { x: tab.right() + Epx(200.0), y: tab.center().y }] {
        let t: f64 = take_row(&mut program, &file);
        program.touch(Phase::Move, to, t + 0.2);
        frame(&mut program);
        assert!(content(&program).runtime.drop_mark(&content(&program).page).is_some());
        program.touch(Phase::Move, over_title, t + 0.3);
        frame(&mut program);
        assert!(content(&program).runtime.drop_mark(&content(&program).page).is_none(), "no place is marked any more");
        while program.take_windows_ask().is_some() {}
        program.touch(Phase::Up, over_title, t + 0.4);
        frames(&mut program);
        assert!(program.take_windows_ask().is_none(), "nor a window of its own");
    }
    let t: f64 = take_row(&mut program, &file);
    program.touch(Phase::Move, to, t + 0.2);
    assert!(program.back(), "Esc ends it");
    program.touch(Phase::Up, to, t + 0.3);
    frames(&mut program);
    assert_eq!(open(&program).0, Vec::<String>::new());
}

/// The icon a dragged row has in the tree is beside its name as it is dragged.
/// "+ New terminal" and the others that make something have none there: they get
/// the one of the tab they open.
///
/// Red when a person who drags a row sees its name alone.
#[test]
fn a_dragged_row_keeps_its_icon() {
    let place: Place = Place::new("drag_icon", &["a.rs", "todo-plan.md"]);
    let mut program: Program<AppState> = place.start_and_look();
    let to: PointEpx = at_the_right(&program);
    let wanted: [(RowKey, ImageKey); 5] =
        [(RowKey::File("a.rs".to_string()), icon_of("a.rs", true, None)), (RowKey::File("todo-plan.md".to_string()), icons::TODO), (RowKey::NewTerminal, icons::TERMINAL), (RowKey::NewSession, icons::CLAUDE), (RowKey::Create, icons::CREATE)];
    for (key, icon) in wanted {
        let t: f64 = take_row(&mut program, &key);
        program.touch(Phase::Move, to, t + 0.2);
        frame(&mut program);
        let drawn: Vec<Vec<Draw>> = program.lists_for_renderer();
        let label: &Vec<Draw> = drawn.last().expect("the label is drawn last");
        assert!(label.iter().any(|draw| matches!(draw, Draw::Image { image, .. } if *image == icon)), "{key:?}: {label:?}");
        assert!(program.back(), "Esc ends it");
        program.touch(Phase::Up, to, t + 0.3);
        frames(&mut program);
    }
}

/// A file dragged outside Storvald's window is a window with its name, and let
/// go there it opens in a window of its own.
///
/// Red when a file dragged onto another monitor is not there.
#[test]
fn a_file_let_go_outside_gets_a_window() {
    let place: Place = Place::new("drag_out", &["a.rs", "b.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    tap(&mut program, &RowKey::File("a.rs".to_string()));
    frames(&mut program);
    while program.take_windows_ask().is_some() {}
    program.set_can_windows_follow_pointer(true);
    let (b, outside): (RowKey, PointEpx) = (RowKey::File("b.rs".to_string()), PointEpx::new(5000.0, 300.0));
    let t: f64 = take_row(&mut program, &b);
    program.touch(Phase::Move, outside, t + 0.2);
    frame(&mut program);
    assert!(program.is_pane_dragged_as_window());
    program.touch(Phase::Up, outside, t + 0.3);
    frames(&mut program);
    assert!(matches!(program.take_windows_ask(), Some(WindowsAsk::OpenPaneWindow { .. })));
    assert_eq!(page(&program).open_files(), ["a.rs", "b.rs"]);
}

/// The tree of one project lies among another project's panes. A file dragged
/// out of it over them is a guest there, and so is one that is open in its own
/// project: it comes with its page.
///
/// Red when a person drags a file from one project's tree beside another
/// project's file and it opens in a tab they do not see.
#[test]
fn a_row_of_a_guest_tree_opens_where_it_is_let_go() {
    let place: Place = Place::new("drag_guest", &["main.rs", "other.rs"]);
    let rover: PathBuf = place.folder.with_file_name("Rover");
    std::fs::create_dir_all(rover.join(".git")).expect("the folder can be made");
    let mut program: Program<AppState> = place.start_and_look();
    tap(&mut program, &RowKey::File("other.rs".to_string()));
    frames(&mut program);
    show_project(&mut program, &rover);
    show_project(&mut program, &place.folder);
    crate::guests::let_go_pane_over(&mut program, |_| PROJECT.side_pane, &rover);
    let tree: String = guest_path(&place.folder, TREE_PATH);
    assert_eq!(page(&program).open_files(), std::slice::from_ref(&tree));

    for file in ["main.rs", "other.rs"] {
        let row: RectEpx = {
            let pane: NodeId = content(&program).row_for_key(PROJECT.panes, &ItemKey::from(tree.as_str())).expect("the tree's pane");
            let ui: &PageUi = program.child_page_ui_in(&[shown_box(&program), PROJECT.open_files.at(pane).content]).expect("the tree's page");
            let row: NodeId = ui.rows(TREE.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::from(&RowKey::File(file.to_string())))).expect("its row");
            ui.layout().expect("laid out").rect(row)
        };
        let (start, t): (PointEpx, f64) = (PointEpx { x: row.x + Epx(60.0), y: row.center().y }, program_clock());
        // The first into the empty place beside the tree, the next over it.
        let of_main: String = guest_path(&place.folder, "main.rs");
        let to: PointEpx = if file == "main.rs" { PointEpx { x: rect(&program, PROJECT.side_pane).right() + Epx(12.0), y: row.y } } else { pane(&program, &of_main).center() };
        for (phase, at) in [(Phase::Down, start), (Phase::Move, PointEpx { x: start.x + Epx(15.0), y: start.y })] {
            program.touch(phase, at, t);
        }
        assert!(program.is_pane_dragged());
        program.touch(Phase::Move, to, t + 0.2);
        frame(&mut program);
        program.touch(Phase::Up, to, t + 0.3);
        frames(&mut program);
        let guest: String = guest_path(&place.folder, file);
        assert_eq!(open(&program).1.as_deref(), Some(guest.as_str()), "{:?}", page(&program).open_files());
        let (of_file, of_tree): (RectEpx, RectEpx) = (pane(&program, &guest), pane(&program, &tree));
        assert!(of_file.w > Epx(100.0) && of_file.right() <= of_tree.x, "{file} at the left of the tree: {of_file:?} {of_tree:?}");
    }
    assert_eq!(page(&program).open_files().len(), 3, "the tree and its two files: {:?}", page(&program).open_files());
    show_project(&mut program, &place.folder);
    assert_eq!(program.child_page::<ProjectPage>(shown_box(&program)).expect("Moon Lander").open_files(), Vec::<String>::new().as_slice(), "other.rs is in Rover now");
}

/// The name of a dragged row is drawn beside the mouse over the page of an
/// open file, under the tint of the place it lands in. Outside the window the
/// row is a window with its name in the title bar.
///
/// Ignored unless asked for: it needs a GPU adapter. The pictures are
/// `target/pictures/dragged_row.png` and `dragged_row_outside.png`.
///
/// Red when a person who drags a row sees no name, or one under the panes.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_name_of_a_dragged_row_is_drawn_over_the_panes() {
    const PLATE: [u8; 3] = [0x33, 0x33, 0x33];
    let place: Place = Place::new("drag_picture", &["lander.rs", "boosters.rs"]);
    let mut program: Program<AppState> = place.start_and_look();
    tap(&mut program, &RowKey::File("lander.rs".to_string()));
    frames(&mut program);
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let t: f64 = take_row(&mut program, &RowKey::File("boosters.rs".to_string()));
    let to: PointEpx = at_the_right(&program);
    // So far in that the window's edge does not push the plate.
    let to: PointEpx = PointEpx { x: to.x - Epx(240.0), y: to.y };
    program.touch(Phase::Move, to, t + 0.2);
    frames(&mut program);
    let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the page is drawn");
    let pictures: &std::path::Path = std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures"));
    picture.save_png(&pictures.join("dragged_row.png")).expect("the picture is saved");
    let (left, top): (u32, u32) = (to.x.0 as u32 + 12, to.y.0 as u32 + 18);
    let pixels: Vec<[u8; 4]> = (top..top + 42).flat_map(|y| (left..picture.width.min(left + 90)).map(move |x| (x, y))).map(|(x, y)| picture.at(x, y)).collect();
    let is_plate = |pixel: &&[u8; 4]| pixel.iter().zip(PLATE).all(|(of, wanted)| of.abs_diff(wanted) < 12);
    assert!(pixels.iter().filter(is_plate).count() > 1600, "a plate there, for two lines");
    assert!(pixels.iter().filter(|pixel| pixel[..3].iter().all(|channel| *channel > 220)).count() > 60, "with white letters on it");

    program.set_can_windows_follow_pointer(true);
    program.touch(Phase::Move, PointEpx::new(5000.0, 300.0), t + 0.3);
    frames(&mut program);
    let window: turbodot::Picture = gpu.draw_dragged_pane(&mut program, SizeEpx::new(720.0, 450.0)).expect("its window is drawn");
    window.save_png(&pictures.join("dragged_row_outside.png")).expect("the picture is saved");
    let bar: Vec<[u8; 4]> = (0..36).flat_map(|y| (0..200).map(move |x| (x, y))).map(|(x, y)| window.at(x, y)).collect();
    assert!(bar.iter().filter(is_plate).count() > 6000, "a title bar");
    assert!(bar.iter().filter(|pixel| pixel[..3].iter().all(|channel| *channel > 220)).count() > 60, "with its name");
}
