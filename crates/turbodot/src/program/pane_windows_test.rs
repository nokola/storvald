//! Panes of a `Dock` in a window of their own, run with no real window.

use gogo_ui::dock::PANE_WINDOWS_APART_EPX;
use gogo_ui::runtime::{Item, ItemKey, ItemValue};
use gogo_ui::{Draw, Epx, Phase, PointEpx, RectEpx};

use crate::screen::SizeEpx;
use crate::start::tests::ui;
use crate::{Host, Page, PageEvent, PaneWindowView, Program, WindowId, WindowsAsk};

const VIEW: SizeEpx = SizeEpx { w: Epx(800.0), h: Epx(600.0) };
// High enough for all the page in the pane shows.
const PANE_VIEW: SizeEpx = SizeEpx { w: Epx(400.0), h: Epx(500.0) };
const DT: f32 = 0.016;
/// How high the title bar is that a Dock draws on a pane window.
const BAR: f32 = 36.0;
const DOCK: ui::dock_test_page::Names = ui::dock_test_page::NAMES;

/// The page in the pane's box, and the page that takes the place of the one
/// with the Dock: words and a field. It counts what it hears.
#[derive(Default)]
pub(crate) struct InsidePage {
    frames: u32,
    shows: u32,
    covers: u32,
}

impl Page<()> for InsidePage {
    const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
    type Handler = ui::loop_test_page::Handler;

    fn handle(&mut self, _host: &mut Host<'_, ()>, _event: PageEvent<Self::Handler>) {}

    fn frame(&mut self, _host: &mut Host<'_, ()>, _dt_sec: f32) {
        self.frames += 1;
        INSIDE_FRAMES.with(|frames| frames.set(frames.get() + 1));
    }

    fn show(&mut self, _host: &mut Host<'_, ()>) {
        self.shows += 1;
    }

    fn covered(&mut self, _host: &mut Host<'_, ()>) {
        self.covers += 1;
    }
}

thread_local! {
    /// How many frames the pages in panes got in this test: read where the
    /// page itself is not reached, behind the page its box shows.
    static INSIDE_FRAMES: std::cell::Cell<u32> = const { std::cell::Cell::new(0) };
}

/// A page with nothing to count, for a box to show in place of another.
#[derive(Default)]
struct OtherPage;

impl Page<()> for OtherPage {
    const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
    type Handler = ui::loop_test_page::Handler;

    fn handle(&mut self, _host: &mut Host<'_, ()>, _event: PageEvent<Self::Handler>) {}
}

/// A page with a box that shows the page with the Dock, as a tab's page is
/// shown in a box of the page with the tabs.
#[derive(Default)]
struct HolderPage;

impl Page<()> for HolderPage {
    const PAGE: &'static crate::BuiltPage = &ui::box_test_page::PAGE;
    type Handler = ui::box_test_page::Handler;

    fn loaded(&mut self, host: &mut Host<'_, ()>) {
        host.nav.show_child_page(ui::box_test_page::NAMES.content, "dock", DockPage::default);
    }

    fn handle(&mut self, _host: &mut Host<'_, ()>, event: PageEvent<Self::Handler>) {
        match event.handler {}
    }
}

/// The window of a pane stays on the screen while the box of the page with
/// the Dock shows another page, as a project's behind another tab's: the
/// page with the Dock is kept behind, laid out and not asleep, and the page
/// in the pane goes on getting frames. Shown again, the page with the Dock
/// is as it was. Its last pane window closed while it is behind, it falls
/// asleep.
///
/// Red when a file in a window of its own leaves the screen as another
/// project's tab is picked.
#[test]
fn a_pane_window_stays_while_the_box_of_its_page_shows_another_page() {
    const BOX: ui::box_test_page::Names = ui::box_test_page::NAMES;
    let mut program: Program<()> = Program::new(&ui::BUILT, (), HolderPage).expect("the test page can be shown");
    let frames = |program: &mut Program<()>, count: u32| {
        for _ in 0..count {
            program.frame(VIEW, DT);
        }
    };
    frames(&mut program, 3);
    assert!(program.with_child_page(BOX.content, |_: &mut DockPage, host| host.ui.set_visible(DOCK.notes, false)));
    frames(&mut program, 2);
    assert!(program.with_child_page(BOX.content, |_: &mut DockPage, host| assert!(host.ui.move_pane_to_window(DOCK.shown, PANE_VIEW).is_some())));
    frames(&mut program, 1);
    let Some(WindowsAsk::OpenPaneWindow { id: window, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    frames(&mut program, 2);
    // The frames the page in the pane got, whatever the box shows.
    let frames_inside = |_: &mut Program<()>| -> u32 { INSIDE_FRAMES.with(std::cell::Cell::get) };
    let before: u32 = frames_inside(&mut program);

    // The box shows another page: the one with the Dock is behind it.
    assert!(program.with_page::<HolderPage>(|_, host| host.nav.show_child_page(BOX.content, "other", OtherPage::default)));
    frames(&mut program, 3);
    assert!(program.child_page::<OtherPage>(BOX.content).is_some(), "the box shows the other page");
    assert!(program.is_pane_window_shown(window), "the pane's window stays on the screen");
    let behind: u32 = frames_inside(&mut program);
    assert!(behind >= before + 2, "the page in the pane gets its frames: {before} then {behind}");
    assert_eq!(program.pane_window_view(window).expect("a pane window").place.size(), PANE_VIEW);

    // Back: the page with the Dock shows in the box, its pane in its window.
    assert!(program.with_page::<HolderPage>(|_, host| host.nav.show_child_page(BOX.content, "dock", DockPage::default)));
    frames(&mut program, 3);
    assert!(program.child_page::<DockPage>(BOX.content).is_some() && program.is_pane_window_shown(window));
    assert!(frames_inside(&mut program) > behind);

    // Behind again, and its pane's window closes: it sleeps as any page
    // its box does not show.
    assert!(program.with_page::<HolderPage>(|_, host| host.nav.show_child_page(BOX.content, "other", OtherPage::default)));
    frames(&mut program, 2);
    program.close_pane_window(window);
    frames(&mut program, 3);
    let asleep: u32 = frames_inside(&mut program);
    frames(&mut program, 3);
    assert_eq!(frames_inside(&mut program), asleep, "no frame for a page nobody sees");
    assert!(program.pane_window_views().is_empty());
}

/// The page with the Dock, laid out as an earlier run left it.
struct LeftDockPage(gogo_ui::SavedLayout);

impl Page<()> for LeftDockPage {
    const PAGE: &'static crate::BuiltPage = &ui::dock_test_page::PAGE;
    type Handler = ui::dock_test_page::Handler;

    fn loaded(&mut self, host: &mut Host<'_, ()>) {
        host.ui.restore_layout(&self.0);
        host.nav.show_child_page(DOCK.content, "inside", InsidePage::default);
    }

    fn handle(&mut self, _host: &mut Host<'_, ()>, event: PageEvent<Self::Handler>) {
        match event.handler {}
    }
}

/// A page whose box makes the page with the Dock and shows another page in
/// its place at once, as a start makes the page of each tab and shows that of
/// the picked one.
struct StartPage(gogo_ui::SavedLayout);

impl Page<()> for StartPage {
    const PAGE: &'static crate::BuiltPage = &ui::box_test_page::PAGE;
    type Handler = ui::box_test_page::Handler;

    fn loaded(&mut self, host: &mut Host<'_, ()>) {
        const BOX: ui::box_test_page::Names = ui::box_test_page::NAMES;
        let left: gogo_ui::SavedLayout = self.0.clone();
        host.nav.show_child_page(BOX.content, "dock", move || LeftDockPage(left));
        host.nav.show_child_page(BOX.content, "other", OtherPage::default);
    }

    fn handle(&mut self, _host: &mut Host<'_, ()>, event: PageEvent<Self::Handler>) {
        match event.handler {}
    }
}

/// A page whose pane was in a window of its own in the last run asks for that
/// window, though another page took its place in its box before any frame.
///
/// Red when the window of a project's file is not there after a start that
/// picks another project's tab.
#[test]
fn a_page_behind_another_from_the_start_asks_for_its_panes_window() {
    const BOX: ui::box_test_page::Names = ui::box_test_page::NAMES;
    let mut before: Program<()> = with_dock();
    moved_out(&mut before);
    let mut saved: Option<gogo_ui::SavedLayout> = None;
    assert!(before.with_page::<DockPage>(|_, host| saved = Some(host.ui.save_layout())));

    let mut program: Program<()> = Program::new(&ui::BUILT, (), StartPage(saved.expect("the page was there"))).expect("the test page can be shown");
    let started: u32 = INSIDE_FRAMES.with(std::cell::Cell::get);
    for _ in 0..4 {
        program.frame(VIEW, DT);
    }
    assert!(program.child_page::<OtherPage>(BOX.content).is_some(), "the box shows the other page");
    let Some(WindowsAsk::OpenPaneWindow { id, options, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    assert_eq!(options.size, PANE_VIEW);
    assert!(program.is_pane_window_shown(id));
    assert!(INSIDE_FRAMES.with(std::cell::Cell::get) >= started + 2, "the page in the pane gets its frames");
}

/// The window of a pane stays on the screen while the box of the page with
/// the Dock is not drawn, as a project's behind another tab: the page in
/// the pane goes on getting frames and hears nothing, while the page with
/// the Dock hears that it is covered. The window closed, the page in the
/// pane is covered too; the box drawn again, it shows.
///
/// Red when a file in a window of its own leaves the screen as another
/// project's tab is picked.
#[test]
fn a_pane_window_stays_while_the_box_of_its_page_is_not_drawn() {
    const BOX: ui::box_test_page::Names = ui::box_test_page::NAMES;
    let mut program: Program<()> = Program::new(&ui::BUILT, (), HolderPage).expect("the test page can be shown");
    let frames = |program: &mut Program<()>, count: u32| {
        for _ in 0..count {
            program.frame(VIEW, DT);
        }
    };
    frames(&mut program, 3);
    // "Shown" is the one tab of its group: back in the Dock, it shows.
    assert!(program.with_child_page(BOX.content, |_: &mut DockPage, host| host.ui.set_visible(DOCK.notes, false)));
    frames(&mut program, 2);
    assert!(program.with_child_page(BOX.content, |_: &mut DockPage, host| assert!(host.ui.move_pane_to_window(DOCK.shown, PANE_VIEW).is_some())));
    frames(&mut program, 1);
    let Some(WindowsAsk::OpenPaneWindow { id: window, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    frames(&mut program, 2);
    // What the page in the pane heard: its frames, its shows, its covers.
    let heard = |program: &mut Program<()>| -> (u32, u32, u32) {
        let mut heard: (u32, u32, u32) = (0, 0, 0);
        assert!(program.with_child_page(BOX.content, |_: &mut DockPage, host| assert!(host.with_child_page(DOCK.content, |page: &mut InsidePage, _| heard = (page.frames, page.shows, page.covers)))));
        heard
    };
    let before: (u32, u32, u32) = heard(&mut program);
    assert!(program.is_pane_window_shown(window) && before.0 > 0, "{before:?}");

    // The box of the page with the Dock is gone, as behind another tab.
    assert!(program.with_page::<HolderPage>(|_, host| host.ui.set_visible(BOX.content, false)));
    frames(&mut program, 3);
    let hidden: (u32, u32, u32) = heard(&mut program);
    assert!(program.is_pane_window_shown(window), "the pane's window stays on the screen");
    assert_eq!((hidden.0 - before.0, hidden.1, hidden.2), (3, before.1, before.2), "it gets its frames, and hears neither `covered` nor `show`");
    let view: PaneWindowView = program.pane_window_view(window).expect("the window shows a pane window");
    assert_eq!(view.place.size(), PANE_VIEW);

    // Its window closed: the pane is back in the Dock nobody sees.
    program.close_pane_window(window);
    frames(&mut program, 3);
    let closed: (u32, u32, u32) = heard(&mut program);
    assert_eq!((closed.1, closed.2), (before.1, before.2 + 1), "covered once");
    assert!(closed.0 - hidden.0 <= 1, "and no frame after that: {closed:?} {hidden:?}");

    // The box is drawn again.
    assert!(program.with_page::<HolderPage>(|_, host| host.ui.set_visible(BOX.content, true)));
    frames(&mut program, 3);
    let shown: (u32, u32, u32) = heard(&mut program);
    assert_eq!((shown.1, shown.2), (before.1 + 1, before.2 + 1), "it shows");
    assert!(shown.0 > closed.0);
}

/// A page with a Dock, whose pane "Shown" holds a page of its own.
#[derive(Default)]
pub(crate) struct DockPage;

impl Page<()> for DockPage {
    const PAGE: &'static crate::BuiltPage = &ui::dock_test_page::PAGE;
    type Handler = ui::dock_test_page::Handler;

    fn loaded(&mut self, host: &mut Host<'_, ()>) {
        host.nav.show_child_page(DOCK.content, "inside", InsidePage::default);
    }

    fn handle(&mut self, _host: &mut Host<'_, ()>, event: PageEvent<Self::Handler>) {
        match event.handler {}
    }
}

/// A program on `DockPage`, with "Shown" picked and its page laid out.
fn with_dock() -> Program<()> {
    let mut program: Program<()> = Program::new(&ui::BUILT, (), DockPage).expect("the test page can be shown");
    program.frame(VIEW, DT);
    assert!(program.with_page::<DockPage>(|_, host| host.ui.set_visible(DOCK.notes, false)));
    program.frame(VIEW, DT);
    program.frame(VIEW, DT);
    program
}

/// Where the page in the pane's box is laid out: its corner and its width.
/// Its height is that of what it shows.
fn inside(program: &Program<()>) -> (Epx, Epx, Epx) {
    let rect: RectEpx = program.child_page_ui(DOCK.content).expect("the page in the pane").layout().expect("laid out").rect(gogo_ui::NodeId::new(0));
    (rect.x, rect.y, rect.w)
}

/// Moves the pane "Shown" into a pane window, and frames until the program
/// asked for its window.
fn moved_out(program: &mut Program<()>) -> WindowId {
    assert!(program.take_windows_ask().is_none());
    assert!(program.with_page::<DockPage>(|_, host| assert!(host.ui.move_pane_to_window(DOCK.shown, PANE_VIEW).is_some())));
    program.frame(VIEW, DT);
    let Some(WindowsAsk::OpenPaneWindow { id, of, options, at_desktop }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    assert_eq!((of, options.size, options.held_at, at_desktop), (WindowId::FIRST, PANE_VIEW, None, None));
    program.frame(VIEW, DT);
    program.frame(VIEW, DT);
    id
}

/// A pane moved into a pane window gets a window of the program: the page in
/// its box is laid out for that window, in the rectangle beside the page that
/// the window shows, and a press there reaches it. The window sized, the page
/// follows; the window closed, the pane is back in its Dock.
///
/// Red when a pane dragged to another monitor shows an empty window, takes no
/// press there, or is gone after its window closed.
#[test]
fn a_pane_window_gets_a_window_of_the_program() {
    let mut program: Program<()> = with_dock();
    let in_dock: (Epx, Epx, Epx) = inside(&program);
    assert_eq!(in_dock, (Epx(201.0), Epx(30.0), Epx(599.0)), "right of the pane \"Files\" and the bar between them, under its tab");
    let window: WindowId = moved_out(&mut program);
    let place: RectEpx = RectEpx::new(PANE_WINDOWS_APART_EPX, 0.0, 400.0, 500.0);
    assert_eq!(program.pane_window_view(window), Some(PaneWindowView { id: window, of: WindowId::FIRST, place }));
    assert!(program.is_pane_window_shown(window));
    assert_eq!(inside(&program), (Epx(PANE_WINDOWS_APART_EPX), Epx(BAR), Epx(400.0)), "under its window's bar, which holds its tab, as wide as its window");

    // A press in the window, as the loop sends it: moved by the corner.
    let field: PointEpx = program.child_page_ui(DOCK.content).expect("the page in the pane").layout().expect("laid out").rect(ui::loop_test_page::NAMES.field).center();
    assert!(place.contains(field), "{field:?}");
    program.touch(Phase::Down, field, 1.0);
    program.touch(Phase::Up, field, 1.05);
    program.frame(VIEW, DT);
    assert_eq!(program.child_page_ui(DOCK.content).expect("the page in the pane").input.focused(), Some(ui::loop_test_page::NAMES.field));
    assert!(program.ui().covers(PointEpx::new(PANE_WINDOWS_APART_EPX + 20.0, 10.0)), "the pane's tab is the page's own");

    program.set_pane_window_size(window, SizeEpx::new(600.0, 550.0));
    program.frame(VIEW, DT);
    assert_eq!(inside(&program), (Epx(PANE_WINDOWS_APART_EPX), Epx(BAR), Epx(600.0)));
    assert_eq!(program.pane_window_view(window).expect("its view").place, RectEpx::new(PANE_WINDOWS_APART_EPX, 0.0, 600.0, 550.0));

    program.close_pane_window(window);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: window }));
    program.frame(VIEW, DT);
    program.frame(VIEW, DT);
    assert!(program.pane_window_views().is_empty());
    assert_eq!(inside(&program), in_dock, "back where it was");
}

/// A tab dragged out of its Dock asks for a window that the pointer holds:
/// the middle of the tab is the point of the new window under the pointer.
///
/// Red when a tab dragged off the program's window gets a window that opens
/// somewhere else, and does not follow the pointer.
#[test]
fn a_tab_dragged_out_asks_for_a_window_under_the_pointer() {
    let mut program: Program<()> = with_dock();
    assert!(program.take_windows_ask().is_none());
    // The tab "Shown": the first one that shows right of the pane "Files".
    let (on_tab, over_the_dock): (PointEpx, PointEpx) = (PointEpx::new(215.0, 15.0), PointEpx::new(215.0, -40.0));
    program.touch(Phase::Down, on_tab, 1.0);
    program.touch(Phase::Move, over_the_dock, 1.1);
    program.frame(VIEW, DT);
    let Some(WindowsAsk::OpenPaneWindow { id, options, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    let held_at: PointEpx = options.held_at.expect("the pointer holds it");
    assert!(held_at.x > Epx(8.0) && held_at.x < Epx(60.0) && held_at.y == Epx(BAR - 15.0), "the middle of its tab, which stands on the lower edge of the window's bar: {held_at:?}");
    assert_eq!(options.size, SizeEpx::new(599.0, 600.0 - 30.0 + BAR), "its pane as large as it was: the bar takes the room of the strip");
    program.touch(Phase::Up, over_the_dock, 1.2);
    program.frame(VIEW, DT);
    assert!(program.pane_window_view(id).is_some() && program.take_windows_ask().is_none(), "the lift changes nothing");
}

/// Where the loop's windows follow the pointer, a tab asks for its window
/// as soon as the pointer takes it out of its strip.
///
/// Red when a tab has to be dragged past the edge of the program's window
/// before it gets a window of its own.
#[test]
fn a_tab_dragged_out_of_its_strip_asks_for_a_window_where_windows_follow_the_pointer() {
    let mut program: Program<()> = with_dock();
    program.set_can_windows_follow_pointer(true);
    assert!(program.take_windows_ask().is_none());
    // The tab "Shown", in a strip 30 epx high.
    let on_tab: PointEpx = PointEpx::new(215.0, 15.0);
    program.touch(Phase::Down, on_tab, 1.0);
    program.touch(Phase::Move, PointEpx::new(215.0, 33.0), 1.1);
    program.frame(VIEW, DT);
    assert!(program.take_windows_ask().is_none(), "3 epx under its strip: the hand shook");
    program.touch(Phase::Move, PointEpx::new(215.0, 36.0), 1.2);
    program.frame(VIEW, DT);
    let Some(WindowsAsk::OpenPaneWindow { options, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    assert!(options.held_at.is_some(), "the pointer holds it");
}

/// A pane window whose window is let go over its page's Dock lands there:
/// the pane is a pane of the Dock again, and the program asks the loop to
/// close the window. Let go beside the page, it stays a window.
///
/// Red when a pane in its own window dropped on the program's window stays
/// in its window.
#[test]
fn a_pane_window_let_go_over_its_page_lands_in_the_dock() {
    let mut program: Program<()> = with_dock();
    let in_dock: (Epx, Epx, Epx) = inside(&program);
    let window: WindowId = moved_out(&mut program);
    assert!(!program.drop_pane_window(window, PointEpx::new(400.0, 5000.0)), "under the window: nothing there takes it");
    // Over the pane "Files": behind its tab.
    assert!(program.drop_pane_window(window, PointEpx::new(100.0, 300.0)));
    program.frame(VIEW, DT);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: window }));
    program.frame(VIEW, DT);
    assert!(program.pane_window_views().is_empty());
    // The place it left has no pane that shows: "Files" has all of the Dock.
    assert_eq!(inside(&program), (Epx(0.0), in_dock.1, VIEW.w), "where the pane \"Files\" is");
}

/// While a pane window's window is held over its page's Dock, the page
/// shows the Dock's mark of where it lands. Off the page, and once it is let
/// go, no mark shows.
///
/// Red when a person who moves a pane's window over the program's window
/// sees nothing of where the pane goes.
#[test]
fn a_pane_window_held_over_its_page_shows_where_it_lands() {
    let mut program: Program<()> = with_dock();
    let window: WindowId = moved_out(&mut program);
    let has_mark = |program: &Program<()>| program.ui().runtime.drop_mark(&program.ui().page).is_some();
    assert!(!has_mark(&program));
    assert!(program.show_pane_window_landing(window, Some(PointEpx::new(100.0, 300.0))), "over the pane \"Files\"");
    assert!(has_mark(&program));
    assert!(!program.show_pane_window_landing(window, Some(PointEpx::new(400.0, 5000.0))), "under the window");
    assert!(!has_mark(&program));
    assert!(program.show_pane_window_landing(window, Some(PointEpx::new(100.0, 300.0))));
    assert!(!program.show_pane_window_landing(window, None));
    assert!(!has_mark(&program));
    // Let go over the mark: the pane lands, and the mark is gone.
    assert!(program.show_pane_window_landing(window, Some(PointEpx::new(100.0, 300.0))));
    assert!(program.drop_pane_window(window, PointEpx::new(100.0, 300.0)));
    assert!(!has_mark(&program));
}

const DESK: ui::desk_test_page::Names = ui::desk_test_page::NAMES;
const OTHER_DESK: crate::WindowName = crate::WindowName::new("other desk");

/// A page with a Dock of open files, which takes the files of another such
/// page when their panes are let go over it.
struct DeskPage {
    files: Vec<String>,
}

impl DeskPage {
    fn of(files: &[&str]) -> DeskPage {
        DeskPage { files: files.iter().map(|file| file.to_string()).collect() }
    }

    /// Hands the Dock a pane for each file. Not `show`: a page has a hook of
    /// that name, which a call on `&mut self` finds first.
    fn show_files(&self, host: &mut Host<'_, ()>) {
        let items: Vec<Item> = self.files.iter().map(|path| Item::Record(vec![("path".to_string(), ItemValue::Str(path.clone()))])).collect();
        host.ui.set_items(DESK.open, &items).expect("each file is open once");
    }

    /// The pane of the file `path`.
    fn pane_of(ui: &crate::prelude::PageUi, path: &str) -> Option<gogo_ui::NodeId> {
        ui.rows(DESK.open).into_iter().find(|row| ui.row_key(*row) == Some(&ItemKey::Str(path.to_string())))
    }
}

impl Page<()> for DeskPage {
    const PAGE: &'static crate::BuiltPage = &ui::desk_test_page::PAGE;
    type Handler = ui::desk_test_page::Handler;

    fn loaded(&mut self, host: &mut Host<'_, ()>) {
        self.show_files(host);
    }

    fn handle(&mut self, host: &mut Host<'_, ()>, event: PageEvent<Self::Handler>) {
        match event.handler {
            // The page the panes are of gives its files away; this one opens
            // them, where the person let go.
            ui::desk_test_page::Handler::PanesArrived => {
                let mut came: Vec<String> = Vec::new();
                host.with_page_of_outside_panes(|from: &mut DeskPage, host, panes| {
                    for pane in panes {
                        if let gogo_ui::dock::OutsidePane::Row(ItemKey::Str(path)) = pane {
                            from.files.retain(|file| file != path);
                            came.push(path.clone());
                        }
                    }
                    from.show_files(host);
                });
                self.files.extend(came.iter().cloned());
                self.show_files(host);
                let panes: Vec<gogo_ui::NodeId> = came.iter().filter_map(|path| DeskPage::pane_of(host.ui, path)).collect();
                host.ui.land_panes_from_outside(&panes);
            }
        }
    }
}

/// A pane of one page, held in its pane window over the Dock of another
/// page in another window, shows that Dock's mark, and let go there it is a
/// pane of that page: the page it came from has it no more, and its window
/// closes. A Dock takes this only with `on:pane_from_outside=`, and a page
/// is not "another" to itself.
///
/// Red when a file of one project let go over another project's panes stays
/// in its window, or shows in both projects.
#[test]
fn a_pane_let_go_over_another_pages_dock_is_that_pages() {
    let mut program: Program<()> = Program::new(&ui::BUILT, (), DeskPage::of(&["a", "b"])).expect("the test page can be shown");
    program.frame(VIEW, DT);
    let options = crate::WindowOptions { title: "Other".to_string(), size: VIEW, stays_over: crate::StaysOver::Nothing, remembers_place: false, held_at: None };
    assert!(program.with_page::<DeskPage>(|_, host| host.nav.show_window(OTHER_DESK, options, || DeskPage::of(&["x"]))));
    let Some(WindowsAsk::Open { id: other, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    let frames = |program: &mut Program<()>| {
        for _ in 0..3 {
            program.frame(VIEW, DT);
            program.in_window(other, |program| program.frame_window_pages(VIEW, DT));
        }
    };
    frames(&mut program);
    assert!(program.with_page::<DeskPage>(|_, host| {
        let b: gogo_ui::NodeId = DeskPage::pane_of(host.ui, "b").expect("b is open");
        assert!(host.ui.move_pane_to_window(b, PANE_VIEW).is_some());
    }));
    program.frame(VIEW, DT);
    let Some(WindowsAsk::OpenPaneWindow { id: held, .. }) = program.take_windows_ask() else { panic!("the program asks for the pane's window") };
    frames(&mut program);

    // Held over the open files of the other window's page.
    let over: PointEpx = PointEpx::new(500.0, 300.0);
    let has_mark = |program: &mut Program<()>| program.in_window(other, |program| program.ui().runtime.drop_mark(&program.ui().page).is_some());
    assert_eq!(program.in_window(other, |program| program.show_outside_pane_landing(held, Some(over))), Some(true));
    assert_eq!(has_mark(&mut program), Some(true));
    assert!(!program.show_outside_pane_landing(held, Some(over)), "its own page takes it as its pane window, not from outside");
    assert_eq!(program.in_window(other, |program| program.show_outside_pane_landing(held, None)), Some(false));
    assert_eq!(has_mark(&mut program), Some(false));

    // Let go there.
    assert!(!program.drop_pane_window_outside(held, over), "not over its own page");
    assert_eq!(program.in_window(other, |program| program.drop_pane_window_outside(held, over)), Some(true));
    frames(&mut program);
    assert_eq!(program.page::<DeskPage>().expect("the first page").files, ["a"]);
    let in_other = program.in_window(other, |program| {
        let b: gogo_ui::NodeId = DeskPage::pane_of(program.ui(), "b").expect("b is open in the other page");
        (program.page::<DeskPage>().expect("the other page").files.clone(), program.ui().layout().expect("laid out").rect(b).w > Epx(0.0))
    });
    assert_eq!(in_other, Some((vec!["x".to_string(), "b".to_string()], true)), "b shows there, picked");
    let mut asks: Vec<WindowsAsk> = Vec::new();
    while let Some(ask) = program.take_windows_ask() {
        asks.push(ask);
    }
    assert_eq!(asks, [WindowsAsk::Close { id: held }], "the pane's window has no pane left");
}

/// A pane's window held over the pane window of ANOTHER page: that page's
/// Dock shows its mark there, and let go, the pane is a tab of that pane
/// window. Over a pane window of its own page it is no pane from outside.
///
/// Red when a file of one project let go over another project's file, which
/// has a window of its own, stays in its window.
#[test]
fn a_pane_let_go_over_another_pages_pane_window_is_a_tab_there() {
    let mut program: Program<()> = Program::new(&ui::BUILT, (), DeskPage::of(&["a", "b"])).expect("the test page can be shown");
    program.frame(VIEW, DT);
    let options = crate::WindowOptions { title: "Other".to_string(), size: VIEW, stays_over: crate::StaysOver::Nothing, remembers_place: false, held_at: None };
    assert!(program.with_page::<DeskPage>(|_, host| host.nav.show_window(OTHER_DESK, options, || DeskPage::of(&["x", "y"]))));
    let Some(WindowsAsk::Open { id: other, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    let frames = |program: &mut Program<()>| {
        for _ in 0..3 {
            program.frame(VIEW, DT);
            program.in_window(other, |program| program.frame_window_pages(VIEW, DT));
        }
    };
    frames(&mut program);
    // A pane of each page in a window of its own.
    assert!(program.with_page::<DeskPage>(|_, host| {
        let b: gogo_ui::NodeId = DeskPage::pane_of(host.ui, "b").expect("b is open");
        assert!(host.ui.move_pane_to_window(b, PANE_VIEW).is_some());
    }));
    program.frame(VIEW, DT);
    let Some(WindowsAsk::OpenPaneWindow { id: held, .. }) = program.take_windows_ask() else { panic!("the program asks for the window of b") };
    assert_eq!(
        program.in_window(other, |program| {
            program.with_page::<DeskPage>(|_, host| {
                let y: gogo_ui::NodeId = DeskPage::pane_of(host.ui, "y").expect("y is open");
                assert!(host.ui.move_pane_to_window(y, PANE_VIEW).is_some());
            })
        }),
        Some(true)
    );
    frames(&mut program);
    let Some(WindowsAsk::OpenPaneWindow { id: target, of, .. }) = program.take_windows_ask() else { panic!("the program asks for the window of y") };
    assert_eq!(of, other);
    frames(&mut program);
    assert!(program.is_page_of_pane_window_seen_in(held, WindowId::FIRST), "the window of b's own page");
    assert!(!program.is_page_of_pane_window_seen_in(held, other));
    assert!(!program.is_page_of_pane_window_seen_in(held, target), "the pane window of another page");
    assert!(program.is_page_of_pane_window_seen_in(target, other));

    // Held over the pane of the other page's pane window: a point beside
    // that page, where the pane window's boxes lie.
    let corner: PointEpx = program.pane_window_view(target).expect("y has a window").place.origin();
    let over: PointEpx = PointEpx::new(corner.x.0 + 150.0, corner.y.0 + 200.0);
    let has_mark = |program: &mut Program<()>| program.in_window(other, |program| program.ui().runtime.drop_mark(&program.ui().page).is_some());
    assert_eq!(program.in_window(other, |program| program.show_outside_pane_landing(held, Some(over))), Some(true));
    assert_eq!(has_mark(&mut program), Some(true));
    assert_eq!(program.in_window(other, |program| program.show_outside_pane_landing(target, Some(over))), Some(false), "its own page's pane window");
    assert_eq!(program.in_window(other, |program| program.show_outside_pane_landing(held, None)), Some(false));
    assert_eq!(has_mark(&mut program), Some(false));

    // Let go there.
    assert_eq!(program.in_window(other, |program| program.drop_pane_window_outside(held, over)), Some(true));
    frames(&mut program);
    assert_eq!(program.page::<DeskPage>().expect("the first page").files, ["a"]);
    let in_other = program.in_window(other, |program| {
        let b: gogo_ui::NodeId = DeskPage::pane_of(program.ui(), "b").expect("b is open in the other page");
        let place: gogo_ui::RectEpx = program.ui().layout().expect("laid out").rect(b);
        (program.page::<DeskPage>().expect("the other page").files.clone(), place.x >= corner.x && place.w > Epx(0.0))
    });
    assert_eq!(in_other, Some((vec!["x".to_string(), "y".to_string(), "b".to_string()], true)), "b shows in the pane window of y, picked");
    let mut asks: Vec<WindowsAsk> = Vec::new();
    while let Some(ask) = program.take_windows_ask() {
        asks.push(ask);
    }
    assert_eq!(asks, [WindowsAsk::Close { id: held }], "the window of b has no pane left; that of y stays");
}

/// A page's saved layout holds where the window of its pane window was on
/// the desktop. Put back in another run, the program asks for that window
/// again, at that place and of that size.
///
/// Red when a pane that was on a second monitor is back in the Dock at the
/// next start, or opens somewhere else.
#[test]
fn a_saved_layout_asks_for_its_pane_window_again() {
    let at: gogo_ui::dock::DesktopPoint = gogo_ui::dock::DesktopPoint { x: 2100, y: 80 };
    let mut program: Program<()> = with_dock();
    let window: WindowId = moved_out(&mut program);
    program.set_pane_window_desktop_place(window, Some(at));
    let mut saved: Option<gogo_ui::SavedLayout> = None;
    assert!(program.with_page::<DockPage>(|_, host| saved = Some(host.ui.save_layout())));
    let saved: gogo_ui::SavedLayout = saved.expect("the page was there");

    let mut again: Program<()> = Program::new(&ui::BUILT, (), DockPage).expect("the test page can be shown");
    again.frame(VIEW, DT);
    assert!(again.with_page::<DockPage>(|_, host| host.ui.restore_layout(&saved)));
    again.frame(VIEW, DT);
    let Some(WindowsAsk::OpenPaneWindow { id, options, at_desktop, .. }) = again.take_windows_ask() else { panic!("the program asks for a window") };
    assert_eq!((options.size, options.held_at, at_desktop), (PANE_VIEW, None, Some(at)));
    again.frame(VIEW, DT);
    assert_eq!(inside(&again), (Epx(PANE_WINDOWS_APART_EPX), Epx(BAR), PANE_VIEW.w), "the page in the pane is laid out in the pane window");
    assert!(again.pane_window_view(id).is_some());
}

/// A pane window's window has the title bar its Dock draws: the bar's free
/// room moves that window, its buttons minimize, maximize and close that
/// window and no other. Where the loop keeps the system's title bar, the
/// Dock's is gone and the pane has the room.
///
/// Red when a pane's window has nothing to take it by once Windows' title
/// bar is off, and when the close button of a pane's window closes the
/// program.
#[test]
fn a_pane_windows_title_bar_moves_and_closes_that_window() {
    use crate::TitleBarPart;
    let mut program: Program<()> = with_dock();
    let window: WindowId = moved_out(&mut program);
    // Points of the pane's window, from its own corner: 400 epx wide, the
    // three buttons 46 epx each at the right of the bar.
    let (on_title, on_minimize, on_maximize, on_close): (PointEpx, PointEpx, PointEpx, PointEpx) = (PointEpx::new(100.0, 18.0), PointEpx::new(285.0, 18.0), PointEpx::new(331.0, 18.0), PointEpx::new(377.0, 18.0));
    assert_eq!(program.pane_window_title_bar_part_at(window, on_title), Some(TitleBarPart::MovesWindow), "the free room beside the window's tab moves the window");
    assert_eq!(program.pane_window_title_bar_part_at(window, PointEpx::new(20.0, BAR - 15.0)), None, "the tab, in the bar, takes its own press");
    assert_eq!(program.pane_window_title_bar_part_at(window, on_maximize), Some(TitleBarPart::Maximize));
    assert_eq!(program.pane_window_title_bar_part_at(window, on_minimize), None, "a button takes its own press");
    assert_eq!(program.pane_window_title_bar_part_at(window, on_close), None);
    assert_eq!(program.pane_window_title_bar_part_at(window, PointEpx::new(100.0, BAR + 15.0)), None, "under the bar: the pane");
    assert_eq!(program.title_bar_part_at(on_title), None, "the page's own window has no bar of the Dock's");
    assert_eq!((program.pane_window_name(window), program.pane_window_name(WindowId::FIRST)), (Some("Shown"), None), "a loop titles the pane's window by the pane");

    // A press as the loop sends it: moved by the pane window's corner.
    let press = |program: &mut Program<()>, at: PointEpx| {
        let in_page: PointEpx = PointEpx::new(PANE_WINDOWS_APART_EPX + at.x.0, at.y.0);
        program.touch(Phase::Down, in_page, 1.0);
        program.touch(Phase::Up, in_page, 1.1);
        program.frame(VIEW, DT);
    };
    press(&mut program, on_minimize);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Minimize { id: window }));
    press(&mut program, on_maximize);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::MaximizeOrRestore { id: window }));
    assert_eq!(program.take_platform_ask(), None, "the page's own window is asked nothing");

    press(&mut program, on_close);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: window }), "the pane's window closes");
    assert_eq!((program.pane_window_view(window), program.take_platform_ask()), (None, None), "and no other");
    program.frame(VIEW, DT);
    assert_eq!(inside(&program).0, Epx(201.0), "the pane is back in its Dock");

    // A loop that keeps the system's title bar on the pane's window.
    let mut program: Program<()> = with_dock();
    let window: WindowId = moved_out(&mut program);
    program.leave_pane_window_bar_to_system(window);
    program.frame(VIEW, DT);
    assert_eq!(program.pane_window_title_bar_part_at(window, on_title), None);
    assert_eq!(inside(&program), (Epx(PANE_WINDOWS_APART_EPX), Epx(30.0), Epx(400.0)), "the pane has the room of the bar");
}

/// The one tab of a pane window, dragged, takes the window along: the
/// program asks the loop to have that window follow the pointer.
///
/// Red when a pane in its own window cannot be dragged back into the
/// program's window: only its close button brings it back.
#[test]
fn a_pane_window_dragged_by_its_one_tab_follows_the_pointer() {
    let mut program: Program<()> = with_dock();
    let window: WindowId = moved_out(&mut program);
    // Its tab is the first of its strip, in the pane window's bar.
    let on_tab: PointEpx = PointEpx::new(PANE_WINDOWS_APART_EPX + 20.0, BAR - 15.0);
    program.touch(Phase::Down, on_tab, 1.0);
    program.touch(Phase::Move, PointEpx::new(on_tab.x.0, 100.0), 1.1);
    program.frame(VIEW, DT);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::FollowPointer { id: window }));
    assert_eq!(program.pane_window_views().len(), 1, "it is the same pane window");
}

/// What a window that shows a pane window draws: the pane's tab and the page
/// in its box, moved so that the pane window's corner is the window's own.
///
/// Red when the window shows the page's first window, or nothing.
#[test]
fn a_pane_windows_draw_commands_start_at_its_corner() {
    let mut program: Program<()> = with_dock();
    let window: WindowId = moved_out(&mut program);
    let lists = program.pane_window_lists(window).expect("its lists");
    let mut texts: Vec<RectEpx> = Vec::new();
    gogo_wgpu::DrawLists::for_each_list(&lists, &mut |draws, _| texts.extend(draws.iter().filter_map(|draw| if let Draw::Text { rect, .. } = draw { Some(*rect) } else { None })));
    let in_window: usize = texts.iter().filter(|rect| rect.x >= Epx::ZERO && rect.right() <= PANE_VIEW.w && rect.bottom() <= PANE_VIEW.h).count();
    assert!(in_window >= 2, "the tab's title and the words of the page in the pane: {texts:?}");
    // The page's first window draws them beside all it shows.
    let far: usize = program.lists_for_renderer().iter().flatten().filter(|draw| matches!(draw, Draw::Text { rect, .. } if rect.x >= Epx(PANE_WINDOWS_APART_EPX))).count();
    assert!(far >= 2);
}

/// A page that is freed takes the windows of its pane windows along.
///
/// Red when a project's tab closes and a window of one of its panes stays
/// open with nothing in it.
#[test]
fn a_freed_page_closes_its_pane_windows() {
    let mut program: Program<()> = with_dock();
    let window: WindowId = moved_out(&mut program);
    assert!(program.with_page::<DockPage>(|_, host| host.nav.replace(InsidePage::default())));
    program.frame(VIEW, DT);
    for _ in 0..120 {
        program.frame(VIEW, DT);
    }
    assert!(program.page::<DockPage>().is_none(), "the page with the Dock is gone");
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::Close { id: window }));
    assert!(program.pane_window_views().is_empty());
}

/// The picture of a pane window's window: the page in the pane, drawn from
/// the window's own corner.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_pane_window_is_drawn() {
    let mut program: Program<()> = with_dock();
    let window: WindowId = moved_out(&mut program);
    let gpu: crate::Gpu = crate::Gpu::new().expect("this test needs a GPU adapter");
    let picture: crate::Picture = gpu.draw_pane_window(&mut program, window).expect("a picture");
    assert_eq!((picture.width, picture.height), (400, 500));
    let mut inked: usize = 0;
    for y in 0..picture.height {
        for x in 0..picture.width {
            inked += usize::from(picture.at(x, y)[3] > 0);
        }
    }
    assert!(inked > 200, "the tab's title and the page in the pane leave pixels: {inked}");
    let _ = std::fs::create_dir_all("../../target/pictures");
    picture.save_png(std::path::Path::new("../../target/pictures/pane_window.png")).expect("the picture can be saved");
}

/// A page asks for the window of one of its panes to come to the front: the
/// program asks the loop for that window. For a pane in its Dock it asks for
/// nothing.
///
/// Red when a press on the row of a file whose pane is in a window of its
/// own leaves that window behind the others.
#[test]
fn a_page_brings_the_window_of_its_pane_to_the_front() {
    const BOX: ui::box_test_page::Names = ui::box_test_page::NAMES;
    let mut program: Program<()> = Program::new(&ui::BUILT, (), HolderPage).expect("the test page can be shown");
    let frames = |program: &mut Program<()>, count: u32| {
        for _ in 0..count {
            program.frame(VIEW, DT);
        }
    };
    frames(&mut program, 3);
    assert!(program.with_child_page(BOX.content, |_: &mut DockPage, host| host.nav.bring_pane_window_to_front(DOCK.shown)));
    frames(&mut program, 2);
    assert_eq!(program.take_windows_ask(), None, "a pane in its Dock has no window to bring");

    assert!(program.with_child_page(BOX.content, |_: &mut DockPage, host| assert!(host.ui.move_pane_to_window(DOCK.shown, PANE_VIEW).is_some())));
    frames(&mut program, 1);
    let Some(WindowsAsk::OpenPaneWindow { id: window, .. }) = program.take_windows_ask() else { panic!("the program asks for a window") };
    frames(&mut program, 2);
    assert!(program.with_child_page(BOX.content, |_: &mut DockPage, host| host.nav.bring_pane_window_to_front(DOCK.shown)));
    frames(&mut program, 1);
    assert_eq!(program.take_windows_ask(), Some(WindowsAsk::BringToFront { id: window }));
}
