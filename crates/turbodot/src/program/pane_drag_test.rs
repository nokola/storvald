//! A row of one page dragged as a pane (`Host::drag_as_pane`) over the `Dock`
//! of another, run with no real window.

use gogo_ui::dock::{DesktopPlace, DesktopPoint, OutsidePane};
use gogo_ui::runtime::{Item, ItemKey, ItemValue};
use gogo_ui::{DragLabel, Draw, Epx, NodeId, Phase, PointEpx, RectEpx};

use crate::screen::SizeEpx;
use crate::start::tests::ui;
use crate::{Host, Page, PageEvent, Program, WindowId, WindowsAsk};

const VIEW: SizeEpx = SizeEpx { w: Epx(800.0), h: Epx(600.0) };
const DT: f32 = 0.016;
const DESK: ui::desk_test_page::Names = ui::desk_test_page::NAMES;
const SHELF: ui::shelf_test_page::Names = ui::shelf_test_page::NAMES;
const OTHER_DESK: crate::WindowName = crate::WindowName::new("other desk");
/// Over the open files of a desk, near their right edge: a drop there splits
/// them.
pub(crate) const RIGHT_OF_FILES: PointEpx = PointEpx { x: Epx(780.0), y: Epx(300.0) };

fn items(field: &str, names: &[String]) -> Vec<Item> {
    names.iter().map(|name| Item::Record(vec![(field.to_string(), ItemValue::Str(name.clone()))])).collect()
}

/// A list of books: each row drags out as a pane with the book's name.
#[derive(Default)]
struct ShelfPage {
    pressed: Vec<ItemKey>,
}

impl Page<()> for ShelfPage {
    const PAGE: &'static crate::BuiltPage = &ui::shelf_test_page::PAGE;
    type Handler = ui::shelf_test_page::Handler;

    fn loaded(&mut self, host: &mut Host<'_, ()>) {
        host.ui.set_items(SHELF.books, &items("name", &["c".to_string(), "d".to_string()])).expect("each book once");
    }

    fn handle(&mut self, host: &mut Host<'_, ()>, event: PageEvent<Self::Handler>) {
        match event.handler {
            ui::shelf_test_page::Handler::BookPressed(key) => {
                assert!(!host.drag_as_pane(key.clone(), DragLabel { name: "a press drags nothing", ..DragLabel::default() }));
                self.pressed.push(key);
            }
            ui::shelf_test_page::Handler::BookDraggedOut(key, _) => {
                let ItemKey::Str(name) = &key else { panic!("a book's key is its name") };
                let words: String = format!("Book {name}");
                assert!(host.drag_as_pane(key, DragLabel { name: &words, icon: None, hint: "Esc to cancel" }));
            }
        }
    }
}

/// A page with a Dock of open files and a shelf beside them. It opens a book
/// let go over its files.
pub(crate) struct DeskPage {
    files: Vec<String>,
}

impl DeskPage {
    pub(crate) fn of(files: &[&str]) -> DeskPage {
        DeskPage { files: files.iter().map(|file| file.to_string()).collect() }
    }

    fn pane_of(ui: &crate::prelude::PageUi, path: &str) -> Option<NodeId> {
        ui.rows(DESK.open).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::Str(path.to_string())))
    }
}

impl Page<()> for DeskPage {
    const PAGE: &'static crate::BuiltPage = &ui::desk_test_page::PAGE;
    type Handler = ui::desk_test_page::Handler;

    fn loaded(&mut self, host: &mut Host<'_, ()>) {
        host.ui.set_items(DESK.open, &items("path", &self.files)).expect("each file is open once");
        host.nav.set_child_page(DESK.shelf, ShelfPage::default());
    }

    fn handle(&mut self, host: &mut Host<'_, ()>, event: PageEvent<Self::Handler>) {
        let ui::desk_test_page::Handler::PanesArrived = event.handler;
        let mut came: Vec<String> = Vec::new();
        host.with_page_of_outside_panes(|_: &mut ShelfPage, _, panes| {
            came.extend(panes.iter().filter_map(|pane| if let OutsidePane::Row(ItemKey::Str(name)) = pane { Some(name.clone()) } else { None }));
        });
        self.files.extend(came.iter().cloned());
        host.ui.set_items(DESK.open, &items("path", &self.files)).expect("each file is open once");
        let panes: Vec<NodeId> = came.iter().filter_map(|path| DeskPage::pane_of(host.ui, path)).collect();
        assert!(host.ui.land_panes_from_outside(&panes));
    }
}

/// A desk with the files `a` and `b` open, and its shelf.
fn desk() -> Program<()> {
    let mut program: Program<()> = Program::new(&ui::BUILT, (), DeskPage::of(&["a", "b"])).expect("the test page can be shown");
    frames(&mut program);
    program
}

fn frames(program: &mut Program<()>) {
    for _ in 0..3 {
        program.frame(VIEW, DT);
    }
}

/// The middle of the row of the book `name`.
fn book(program: &mut Program<()>, name: &str) -> PointEpx {
    let mut at: Option<PointEpx> = None;
    program.with_page::<DeskPage>(|_, host| {
        host.with_child_page(DESK.shelf, |_: &mut ShelfPage, host| {
            let row: Option<NodeId> = host.ui.rows(SHELF.books).into_iter().find(|row| host.ui.row_key(*row) == Some(&ItemKey::Str(name.to_string())));
            at = row.and_then(|row| Some(host.ui.layout()?.rect(row).center()));
        });
    });
    at.expect("the book is on the shelf")
}

/// Takes the book `c` with the mouse, and holds it a little to the right.
pub(crate) fn take_c(program: &mut Program<()>) -> PointEpx {
    let start: PointEpx = book(program, "c");
    let held: PointEpx = PointEpx { x: start.x + Epx(20.0), y: start.y };
    program.touch(Phase::Down, start, 1.0);
    assert!(!program.is_pane_dragged(), "a press drags nothing yet");
    program.touch(Phase::Move, held, 1.1);
    assert!(program.is_pane_dragged());
    held
}

pub(crate) fn files(program: &Program<()>) -> Vec<String> {
    program.page::<DeskPage>().expect("the desk").files.clone()
}

fn has_mark(program: &Program<()>) -> bool {
    program.ui().runtime.drop_mark(&program.ui().page).is_some()
}

/// Where the words of a drag's label are in the window whose turn it is, with
/// the words: the last list drawn.
fn label(program: &Program<()>) -> Option<(String, RectEpx)> {
    let mut last: Option<(String, RectEpx)> = None;
    gogo_wgpu::DrawLists::for_each_list(program, &mut |draws, page| {
        last = draws.iter().find_map(|draw| if let Draw::Text { rect, text, .. } = draw { Some((page.str(*text).to_string(), *rect)) } else { None });
    });
    last.filter(|(words, _)| words.starts_with("Book"))
}

/// The mouse drags a row over a page's Dock: the row's name follows it, the
/// Dock shows where it lands, and let go there that page opens it at the mark.
/// The row is not pressed by it, and the next press on it is a press.
///
/// Red when a file dragged out of a project's tree shows nothing under the
/// pointer, opens somewhere else than the mark said, or opens twice.
#[test]
fn a_row_opens_where_its_mark_showed() {
    let mut program: Program<()> = desk();
    let held: PointEpx = take_c(&mut program);
    frames(&mut program);
    let (words, at): (String, RectEpx) = label(&program).expect("its name is beside the pointer");
    assert_eq!(words, "Book c");
    assert!(at.x > held.x && at.x < held.x + Epx(40.0) && at.y > held.y && at.y < held.y + Epx(40.0), "{at:?} beside {held:?}");
    assert!(!has_mark(&program), "over its own list it lands nowhere");

    program.touch(Phase::Move, RIGHT_OF_FILES, 1.2);
    frames(&mut program);
    assert!(has_mark(&program));
    assert!(label(&program).expect("its name").1.right() <= VIEW.w, "whole in the window");
    program.touch(Phase::Up, RIGHT_OF_FILES, 1.3);
    frames(&mut program);
    assert_eq!(files(&program), ["a", "b", "c"]);
    assert!(!program.is_pane_dragged() && !has_mark(&program) && label(&program).is_none());
    let ui = program.ui();
    let place = |path: &str| -> RectEpx { ui.layout().expect("laid out").rect(DeskPage::pane_of(ui, path).expect("open")) };
    assert!(place("c").x > place("b").x + Epx(100.0) && place("c").right() == VIEW.w, "c at the right of the others: {:?}", place("c"));

    let at: PointEpx = book(&mut program, "d");
    program.touch(Phase::Down, at, 2.0);
    program.touch(Phase::Up, at, 2.1);
    let mut pressed: Vec<ItemKey> = Vec::new();
    program.with_page::<DeskPage>(|_, host| _ = host.with_child_page(DESK.shelf, |shelf: &mut ShelfPage, _| pressed = shelf.pressed.clone()));
    assert_eq!(pressed, [ItemKey::Str("d".to_string())]);
}

/// Let go over its own list, a dragged row stays a row. Esc ends the drag at
/// once, and the lift after it does nothing. So does a second pointer.
///
/// Red when a person who changed their mind gets a tab all the same, or when
/// Esc leaves the page.
#[test]
fn a_drag_is_given_up() {
    let mut program: Program<()> = desk();
    let held: PointEpx = take_c(&mut program);
    program.touch(Phase::Move, RIGHT_OF_FILES, 1.2);
    program.touch(Phase::Up, held, 1.3);
    frames(&mut program);
    assert!(!program.is_pane_dragged() && !has_mark(&program));

    take_c(&mut program);
    program.touch(Phase::Move, RIGHT_OF_FILES, 1.2);
    assert!(has_mark(&program));
    assert!(program.back(), "Esc is the drag's");
    frames(&mut program);
    assert!(!program.is_pane_dragged() && !has_mark(&program) && label(&program).is_none());
    program.touch(Phase::Up, RIGHT_OF_FILES, 1.3);
    frames(&mut program);
    assert_eq!(files(&program), ["a", "b"]);
}

/// A finger that holds a row still takes it along, and a finger that swipes
/// does not.
///
/// Red when a list on a touch screen cannot be scrolled any more.
#[test]
fn a_finger_drags_a_row_it_held_still() {
    let mut program: Program<()> = desk();
    let start: PointEpx = book(&mut program, "c");
    for (moves_at, is_dragged) in [(1.1, false), (1.7, true)] {
        program.touch_finger(Phase::Down, start, 1.0, 7);
        program.touch_finger(Phase::Move, PointEpx { x: start.x, y: start.y + Epx(60.0) }, moves_at, 7);
        assert_eq!(program.is_pane_dragged(), is_dragged, "moved at {moves_at}");
        program.touch_finger(Phase::Up, RIGHT_OF_FILES, 2.0, 7);
        frames(&mut program);
    }
    assert_eq!(files(&program), ["a", "b", "c"]);
}

/// Let go outside every window, a row's pane gets a window of its own, where
/// the host said on the desktop and as large. A host that shows one window
/// alone opens nothing.
///
/// Red when a file dragged out of the window onto another monitor is gone, or
/// opens where nobody looks.
#[test]
fn a_row_let_go_outside_gets_a_window() {
    let outside: PointEpx = PointEpx::new(1500.0, 200.0);
    let (at, size): (DesktopPoint, SizeEpx) = (DesktopPoint { x: 2100, y: 80 }, SizeEpx::new(480.0, 270.0));
    let mut program: Program<()> = desk();
    take_c(&mut program);
    program.touch(Phase::Move, outside, 1.2);
    frames(&mut program);
    assert!(!has_mark(&program));
    assert!(label(&program).expect("its name stays at the window's edge").1.right() <= VIEW.w);
    program.tell_window_under_dragged_pane(None, Some(DesktopPlace { corner: at, size }));
    program.touch(Phase::Up, outside, 1.3);
    program.frame(VIEW, DT);
    assert_eq!(files(&program), ["a", "b", "c"]);
    let Some(WindowsAsk::OpenPaneWindow { of, at_desktop, options, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    assert_eq!((of, at_desktop, options.held_at), (WindowId::FIRST, Some(at), None));
    assert_eq!(options.size, size);

    let mut program: Program<()> = desk();
    program.set_shows_one_window(true);
    take_c(&mut program);
    program.touch(Phase::Up, outside, 1.3);
    frames(&mut program);
    assert_eq!(files(&program), ["a", "b"]);
}

/// What the window of a dragged pane draws, 480 by 270 epx: the words of each
/// text and where it is. Nothing while none shows.
fn window_of_dragged(program: &Program<()>) -> Vec<(String, RectEpx)> {
    let mut texts: Vec<(String, RectEpx)> = Vec::new();
    if let Some(lists) = program.dragged_pane_lists(SizeEpx::new(480.0, 270.0)).filter(|_| program.is_pane_dragged_as_window()) {
        gogo_wgpu::DrawLists::for_each_list(&lists, &mut |draws, page| {
            texts.extend(draws.iter().filter_map(|draw| if let Draw::Text { rect, text, .. } = draw { Some((page.str(*text).to_string(), *rect)) } else { None }));
        });
    }
    texts
}

/// Where the host's windows follow the pointer, what is dragged outside them is
/// a window with the row's name in its title bar, and the name at the edge of
/// the window it came from is gone. Back over that window the name is beside
/// the pointer again. Nothing opens for it before the person lets go, and Esc
/// takes it away. Where no Dock gives a pane a window, the name stays at the
/// edge.
///
/// Red when a file dragged onto the desktop is seen nowhere near the mouse, or
/// a terminal that is dragged out and given up starts.
#[test]
fn a_row_dragged_outside_is_a_window() {
    let outside: PointEpx = PointEpx::new(1500.0, 200.0);
    let mut program: Program<()> = desk();
    program.set_can_windows_follow_pointer(true);
    take_c(&mut program);
    assert!(!program.is_pane_dragged_as_window(), "over the window it came from");
    program.touch(Phase::Move, outside, 1.2);
    frames(&mut program);
    let stamp: u64 = program.picture_stamp_of_turn();
    let [(name, of_name), (hint, of_hint)] = &window_of_dragged(&program)[..] else { panic!("its name and how to cancel") };
    assert_eq!((name.as_str(), hint.as_str()), ("Book c", "Esc to cancel"));
    assert!(of_name.bottom() <= Epx(36.0) && of_hint.y > Epx(100.0), "one in the title bar, one in the page: {of_name:?} {of_hint:?}");
    assert!(label(&program).is_none() && !has_mark(&program));
    program.touch(Phase::Move, PointEpx::new(1600.0, 300.0), 1.3);
    frames(&mut program);
    assert_eq!(program.picture_stamp_of_turn(), stamp, "the window it came from is not drawn for it");

    program.touch(Phase::Move, RIGHT_OF_FILES, 1.4);
    frames(&mut program);
    assert!(window_of_dragged(&program).is_empty() && label(&program).is_some() && has_mark(&program));
    program.touch(Phase::Move, outside, 1.5);
    assert!(program.is_pane_dragged_as_window());
    assert!(program.back(), "Esc ends it");
    frames(&mut program);
    assert!(!program.is_pane_dragged_as_window() && !program.is_dragged_pane_opening());
    assert_eq!((files(&program), program.take_windows_ask()), (vec!["a".to_string(), "b".to_string()], None));
    take_c(&mut program);
    program.touch(Phase::Up, outside, 2.0);
    assert!(program.is_dragged_pane_opening() && program.take_windows_ask().is_none(), "the page took it, and its window comes with the next layout");
    program.frame(VIEW, DT);
    assert!(!program.is_dragged_pane_opening() && matches!(program.take_windows_ask(), Some(WindowsAsk::OpenPaneWindow { .. })));

    let mut alone: Program<()> = desk();
    alone.set_can_windows_follow_pointer(true);
    alone.set_shows_one_window(true);
    take_c(&mut alone);
    alone.touch(Phase::Move, outside, 1.2);
    frames(&mut alone);
    assert!(!alone.is_pane_dragged_as_window() && label(&alone).is_some());
}

/// Dragged over another window of the program, a row opens there: the mark
/// and the name show in that window, and in the one it came from no more.
///
/// Red when a file of one project dragged over another project's window opens
/// in its own, or its mark stays in the window it left.
#[test]
fn a_row_opens_in_another_window() {
    let mut program: Program<()> = desk();
    let options = crate::WindowOptions { title: "Other".to_string(), size: VIEW, stays_over: crate::StaysOver::Nothing, remembers_place: false, held_at: None };
    assert!(program.with_page::<DeskPage>(|_, host| host.nav.show_window(OTHER_DESK, options, || DeskPage::of(&["x"]))));
    let Some(WindowsAsk::Open { id: other, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    let all_frames = |program: &mut Program<()>| {
        frames(program);
        program.in_window(other, |program| (0..3).for_each(|_| _ = program.frame_window_pages(VIEW, DT)));
    };
    all_frames(&mut program);

    take_c(&mut program);
    program.touch(Phase::Move, RIGHT_OF_FILES, 1.2);
    assert!(has_mark(&program));
    let stamp = |program: &mut Program<()>| program.in_window(other, |program| program.picture_stamp_of_turn());
    let before: Option<u64> = stamp(&mut program);
    // The system says the mouse beside the first window; the loop knows more.
    let beside: PointEpx = PointEpx::new(1500.0, 200.0);
    program.tell_window_under_dragged_pane(Some((other, RIGHT_OF_FILES)), None);
    program.touch(Phase::Move, beside, 1.3);
    assert_ne!(stamp(&mut program), before, "the other window is drawn anew");
    assert!(!has_mark(&program) && label(&program).is_none());
    assert_eq!(program.in_window(other, |program| (has_mark(program), label(program).map(|(words, _)| words))), Some((true, Some("Book c".to_string()))));

    program.tell_window_under_dragged_pane(Some((other, RIGHT_OF_FILES)), None);
    program.touch(Phase::Up, beside, 1.4);
    all_frames(&mut program);
    assert_eq!(files(&program), ["a", "b"]);
    assert_eq!(program.in_window(other, |program| (files(program), has_mark(program))), Some((vec!["x".to_string(), "c".to_string()], false)));
    assert_eq!(program.take_windows_ask(), None, "no window of its own");
}

const BOTH: ui::list_and_dock_test_page::Names = ui::list_and_dock_test_page::NAMES;

/// A list of names and, in the same page, the Dock that opens them.
#[derive(Default)]
struct ListAndDockPage {
    open: Vec<String>,
}

impl Page<()> for ListAndDockPage {
    const PAGE: &'static crate::BuiltPage = &ui::list_and_dock_test_page::PAGE;
    type Handler = ui::list_and_dock_test_page::Handler;

    fn loaded(&mut self, host: &mut Host<'_, ()>) {
        host.ui.set_items(BOTH.rows, &items("name", &["c".to_string(), "d".to_string()])).expect("each name once");
        host.ui.set_items(BOTH.open, &[]).expect("none is open");
    }

    fn handle(&mut self, host: &mut Host<'_, ()>, event: PageEvent<Self::Handler>) {
        match event.handler {
            ui::list_and_dock_test_page::Handler::NameDraggedOut(key, _) => {
                assert!(host.panes_from_outside().is_empty(), "nothing is let go yet");
                assert!(host.drag_as_pane(key, DragLabel { name: "Book", ..DragLabel::default() }));
            }
            ui::list_and_dock_test_page::Handler::NameArrived => {
                let came: Vec<String> = host.panes_from_outside().into_iter().filter_map(|pane| if let OutsidePane::Row(ItemKey::Str(name)) = pane { Some(name) } else { None }).collect();
                self.open.extend(came.iter().cloned());
                host.ui.set_items(BOTH.open, &items("name", &self.open)).expect("each is open once");
                let panes: Vec<NodeId> = came.iter().filter_map(|name| host.ui.row_for_key(BOTH.work, &ItemKey::from(name.as_str()))).collect();
                assert!(host.ui.land_panes_from_outside(&panes));
            }
        }
    }
}

/// A list and the Dock it lies in are one page. A row let go over the Dock
/// opens there, over the list itself it stays a row, and let go outside the
/// window it gets one.
///
/// Red when only a program that writes its list as a page of its own can have
/// its rows dragged into tabs.
#[test]
fn a_row_opens_in_the_dock_of_its_own_page() {
    let mut program: Program<()> = Program::new(&ui::BUILT, (), ListAndDockPage::default()).expect("the test page can be shown");
    frames(&mut program);
    let open = |program: &Program<()>| program.page::<ListAndDockPage>().expect("the page").open.clone();
    let drag = |program: &mut Program<()>, name: &str, to: PointEpx| -> bool {
        let ui = program.ui();
        let row: NodeId = ui.rows(BOTH.rows).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::Str(name.to_string()))).expect("its row");
        let start: PointEpx = ui.layout().expect("laid out").rect(row).center();
        program.touch(Phase::Down, start, 1.0);
        program.touch(Phase::Move, PointEpx { x: start.x + Epx(20.0), y: start.y }, 1.1);
        program.touch(Phase::Move, to, 1.2);
        let shows_mark: bool = has_mark(program);
        program.touch(Phase::Up, to, 1.3);
        frames(program);
        shows_mark
    };
    let list: RectEpx = program.ui().layout().expect("laid out").rect(BOTH.names);
    assert!(!drag(&mut program, "c", PointEpx { x: list.center().x, y: list.bottom() - Epx(5.0) }), "over its own list");
    assert_eq!(open(&program), Vec::<String>::new());

    assert!(drag(&mut program, "c", PointEpx::new(500.0, 300.0)));
    assert_eq!(open(&program), ["c"]);
    let c: NodeId = program.ui().row_for_key(BOTH.work, &ItemKey::from("c")).expect("its pane");
    assert!(program.ui().is_pane_shown(c));

    drag(&mut program, "d", PointEpx::new(1500.0, 200.0));
    assert_eq!(open(&program), ["c", "d"]);
    assert!(matches!(program.take_windows_ask(), Some(WindowsAsk::OpenPaneWindow { .. })));
}
