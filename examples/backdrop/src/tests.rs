//! The backdrop page, driven with no window: what is drawn, in which
//! order, and where a touch goes.

use turbodot::{FileOnlyPage, Program};
use turbodot::gogo::page::{PropKey, Value, Visibility};
use turbodot::gogo::{NodeName, Orientation, Phase, RectEpx, ScreenClass, SizePx, Touch};
use turbodot::pages::PageUi;
use turbodot::pages::PagePose;
use turbodot::prelude::*;

use crate::AppState;
use crate::board_page::BoardPage;
use crate::help_page::HelpPage;
use crate::home_page::HomePage;
use crate::pen_page::PenPage;
use crate::split_page::SplitPage;
use crate::tools_page::ToolsPage;

const BOARD: crate::ui::board_page::Names = crate::ui::board_page::NAMES;
const HOME: crate::ui::home_page::Names = crate::ui::home_page::NAMES;
const TOOLS: crate::ui::tools_page::Names = crate::ui::tools_page::NAMES;
const PEN: crate::ui::pen_page::Names = crate::ui::pen_page::NAMES;
const HELP: crate::ui::help_page::Names = crate::ui::help_page::NAMES;

/// Size tests lay the pages out for, in epx. One device pixel per epx.
const SIZE_EPX: SizeEpx = SizeEpx::new(640.0, 400.0);
/// The board's `background=`.
const BOARD_COLOR: [u8; 4] = [0x1E, 0x5A, 0x3C, 0xFF];
/// The tools page's `background=`.
const BACK_COLOR: [u8; 4] = [0x10, 0x12, 0x18, 0xFF];
/// A button's `background=` (style `Plain`).
const PLATE_COLOR: [u8; 4] = [0x2C, 0x2F, 0x38, 0xFF];

/// One frame, a sixtieth of a second after the last.
fn frame(program: &mut Program<AppState>) {
    program.frame(SIZE_EPX, 1.0 / 60.0);
}

/// Frames until no page is on its way in or out any more.
fn let_the_slides_end(program: &mut Program<AppState>) {
    for _ in 0..120 {
        frame(program);
        if !program.is_page_arriving_or_leaving() {
            return;
        }
    }
    panic!("a page is still on its way after two seconds");
}

/// Program on its home page, after its first frame.
fn started() -> Program<AppState> {
    let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), HomePage).expect("the pages can be shown");
    program.frame(SIZE_EPX, 0.0);
    program
}

/// Program with the tools page in place over the home page.
fn at_the_tools() -> Program<AppState> {
    let mut program: Program<AppState> = started();
    program.tap(HOME.tools, 1.0);
    let_the_slides_end(&mut program);
    assert!(program.page::<ToolsPage>().is_some());
    program
}

/// Program with the pen page in place over the tools page.
fn at_the_pen() -> Program<AppState> {
    let mut program: Program<AppState> = at_the_tools();
    program.tap(TOOLS.pen, 2.0);
    let_the_slides_end(&mut program);
    assert!(program.page::<PenPage>().is_some());
    program
}

/// Press and lift at the middle of the board's own button, whatever page
/// is over it.
///
/// Returns true when a page took the press.
fn tap_the_boards_mark(program: &mut Program<AppState>, t: f64) -> bool {
    let mark: RectEpx = program.backdrop_ui::<BoardPage>().expect("the board is the backdrop page").layout().expect("laid out").rect(BOARD.mark);
    let at: PointEpx = mark.center();
    let was_taken: bool = program.touch(Phase::Down, at, t);
    program.touch(Phase::Up, at, t + 0.05);
    was_taken
}

#[test]
fn the_first_page_is_drawn_on_the_board() {
    let program: Program<AppState> = started();
    assert!(program.backdrop::<BoardPage>().is_some(), "the home page's `loaded` set it");
    assert!(program.backdrop::<HomePage>().is_none() && program.backdrop_ui::<HomePage>().is_none(), "asked by another type");
    assert!(program.is_drawn::<BoardPage>(), "the home page's file says `backdrop`");
    assert_eq!((program.depth(), program.drawn_page_count()), (1, 1), "the board is not on the back stack and does not count");
    assert!(!program.covers_screen(), "nothing covers the board");
    let board: RectEpx = program.backdrop_ui::<BoardPage>().expect("the board").layout().expect("laid out").rect(BOARD.board_page);
    assert_eq!(board.size(), SIZE_EPX, "laid out over the whole window");
}

#[test]
fn a_fullscreen_page_covers_the_board_once_it_is_in_place() {
    let mut program: Program<AppState> = started();
    program.tap(HOME.tools, 1.0);
    frame(&mut program);
    assert!(program.is_page_arriving_or_leaving());
    assert!(program.is_drawn::<BoardPage>() && program.is_drawn::<HomePage>(), "the home page and its board show under the page that slides in");
    assert!(!program.covers_screen());
    let_the_slides_end(&mut program);
    assert!(!program.is_drawn::<BoardPage>() && !program.is_drawn::<HomePage>(), "the list covers both: neither is drawn");
    assert!(program.covers_screen());
    assert_eq!(program.drawn_page_count(), 1);
}

#[test]
fn a_page_on_the_board_hides_the_list_from_its_first_frame() {
    let mut program: Program<AppState> = at_the_tools();
    program.tap(TOOLS.pen, 2.0);
    assert!(!program.is_drawn::<ToolsPage>(), "the list would lie between the pen page and its board");
    assert!(program.is_drawn::<BoardPage>(), "the board is back with the page's first frame");
    assert!(!program.covers_screen());
    frame(&mut program);
    assert!(program.is_page_arriving_or_leaving());
    let coming: PagePose = program.ui().drawn_pose(PEN.pen_page).expect("the pen page slides in");
    assert!(coming.offset_x > Epx(0.0) && coming.alpha < 1.0, "from the right, still clear: {coming:?}");
    assert_eq!(program.backdrop_ui::<BoardPage>().expect("the board").drawn_pose(BOARD.board_page), None, "the board stays where it is, solid");
    assert_eq!((program.depth(), program.drawn_page_count()), (3, 1), "home, tools, pen on the back stack; the pen page alone is drawn");
    let_the_slides_end(&mut program);
    assert!(program.is_drawn::<BoardPage>() && program.is_drawn::<PenPage>() && !program.is_drawn::<ToolsPage>() && !program.is_drawn::<HomePage>());
    assert!(!program.covers_screen());
}

#[test]
fn the_list_comes_back_as_the_page_on_the_board_leaves() {
    let mut program: Program<AppState> = at_the_pen();
    program.tap(PEN.done, 3.0);
    frame(&mut program);
    assert!(program.is_drawn::<PenPage>() && program.is_page_arriving_or_leaving(), "the pen page is on its way out");
    let back: PagePose = program.ui().drawn_pose(TOOLS.tools_page).expect("the list comes back");
    assert!(back.offset_x < Epx(0.0) && back.offset_x > Epx(-30.0), "from the left, its `on:uncover`: {back:?}");
    assert!(program.is_drawn::<BoardPage>(), "the leaving page keeps its board drawn: the list fades in over it");
    assert!(!program.covers_screen());
    let_the_slides_end(&mut program);
    assert!(program.is_drawn::<ToolsPage>() && !program.is_drawn::<BoardPage>() && !program.is_drawn::<PenPage>(), "the list is in place and covers the board");
    assert!(program.covers_screen());
    assert_eq!(program.depth(), 2);
}

/// A program whose first page is not on the board: the board is drawn
/// only for the pen page, to the end of its way out.
#[test]
fn a_leaving_page_keeps_its_board_until_it_is_off_screen() {
    let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), ToolsPage).expect("the pages can be shown");
    program.set_backdrop(BoardPage::default());
    program.frame(SIZE_EPX, 0.0);
    let_the_slides_end(&mut program);
    assert!(!program.is_drawn::<BoardPage>(), "no drawn page says `backdrop`");
    program.tap(TOOLS.pen, 1.0);
    let_the_slides_end(&mut program);
    assert!(program.is_drawn::<BoardPage>());
    program.tap(PEN.done, 2.0);
    frame(&mut program);
    assert!(program.is_page_arriving_or_leaving() && program.is_drawn::<PenPage>());
    assert!(program.is_drawn::<BoardPage>(), "under the pen page that slides out, and under the list that fades in");
    let_the_slides_end(&mut program);
    assert!(!program.is_drawn::<BoardPage>() && program.is_drawn::<ToolsPage>());
}

#[test]
fn an_overlay_over_a_page_on_the_board_shows_that_page_and_the_board() {
    let mut program: Program<AppState> = at_the_pen();
    program.tap(PEN.help, 3.0);
    let_the_slides_end(&mut program);
    assert!(program.page::<HelpPage>().is_some());
    assert!(program.is_drawn::<HelpPage>() && program.is_drawn::<PenPage>() && program.is_drawn::<BoardPage>(), "the dialog, the page that opened it, the board");
    assert!(!program.is_drawn::<ToolsPage>());
    assert_eq!(program.drawn_page_count(), 2);
    program.tap(HELP.ok, 4.0);
    let_the_slides_end(&mut program);
    assert!(program.page::<PenPage>().is_some() && program.is_drawn::<BoardPage>());
}

#[test]
fn a_touch_beside_the_pages_nodes_goes_to_the_board() {
    let mut program: Program<AppState> = started();
    assert!(tap_the_boards_mark(&mut program, 1.0), "the board took it");
    assert_eq!(program.app().mark_presses, 1, "through the home page, which has no node there");

    program.tap(HOME.tools, 2.0);
    let_the_slides_end(&mut program);
    tap_the_boards_mark(&mut program, 3.0);
    assert_eq!(program.app().mark_presses, 1, "the list covers the board: the touch is the list's");

    program.tap(TOOLS.pen, 4.0);
    let_the_slides_end(&mut program);
    tap_the_boards_mark(&mut program, 5.0);
    assert_eq!(program.app().mark_presses, 2, "through the pen page");
    program.tap(PEN.help, 6.0);
    let_the_slides_end(&mut program);
    assert_eq!(program.app().mark_presses, 2, "the pen page's own button is the pen page's");

    tap_the_boards_mark(&mut program, 7.0);
    assert_eq!(program.app().mark_presses, 2, "an overlay keeps every touch: none reaches the board");
}

#[test]
fn another_page_tells_the_board() {
    let mut program: Program<AppState> = at_the_tools();
    let mut was_told: bool = false;
    assert!(program.with_page::<BoardPage>(|_, host| {
        host.app.mark_presses += 10;
        was_told = true;
    }));
    assert!(was_told && program.app().mark_presses == 10, "the board is alive while no page shows it");
}

#[test]
fn a_second_backdrop_page_takes_the_place_of_the_first() {
    let mut program: Program<AppState> = started();
    let live: usize = program.live_page_count();
    program.set_backdrop(BoardPage::default());
    assert_eq!(program.live_page_count(), live, "the board before is freed");
    assert!(program.is_drawn::<BoardPage>(), "the new one is drawn at once: the home page is on it");
    frame(&mut program);
    assert!(tap_the_boards_mark(&mut program, 1.0));
    assert_eq!(program.app().mark_presses, 1);
}

/// The pen page's file, with a struct that keeps every touch (the
/// default): a page that shows the board and works on it itself.
#[derive(Default)]
struct KeepsEveryTouch;

impl Page<AppState> for KeepsEveryTouch {
    const PAGE: &'static BuiltPage = &crate::ui::pen_page::PAGE;
    type Handler = crate::ui::pen_page::Handler;

    fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Self::Handler>) {}
}

#[test]
fn a_page_on_the_board_that_keeps_every_touch_hands_the_board_none() {
    let mut program: Program<AppState> = started();
    program.go(KeepsEveryTouch);
    let_the_slides_end(&mut program);
    assert!(program.is_drawn::<BoardPage>(), "the board shows under it");
    assert!(tap_the_boards_mark(&mut program, 1.0), "the page took the press");
    assert_eq!(program.app().mark_presses, 0, "and the board did not get it");
}

/// A page whose file says `backdrop`, in a program that never said which
/// page the backdrop is: nothing would be drawn under it.
#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "the program has no backdrop page")]
fn a_page_on_the_backdrop_needs_a_backdrop_page() {
    let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), PenPage).expect("the pages can be shown");
    program.frame(SIZE_EPX, 0.0);
    let_the_slides_end(&mut program);
    frame(&mut program);
}

/// The pen page's file, with a struct that says `PageKind::Overlay`.
struct OverlayOnTheBoard;

impl Page<AppState> for OverlayOnTheBoard {
    const PAGE: &'static BuiltPage = &crate::ui::pen_page::PAGE;
    type Handler = crate::ui::pen_page::Handler;
    const KIND: PageKind = PageKind::Overlay;

    fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Self::Handler>) {}
}

#[test]
#[cfg(debug_assertions)]
#[should_panic(expected = "says `backdrop` in its file and `PageKind::Overlay` in its code")]
fn a_page_on_the_backdrop_is_not_an_overlay() {
    let mut program: Program<AppState> = started();
    program.go(OverlayOnTheBoard);
    let_the_slides_end(&mut program);
    frame(&mut program);
}

/// The pictures: the board under the home page's nodes, gone under the
/// list, back under the pen page with no list between.
///
/// Ignored unless asked for: needs a GPU adapter.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_board_shows_under_a_page_that_says_backdrop_and_under_no_other() {
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let far_corner: (u32, u32) = (SIZE_EPX.w.0 as u32 - 8, SIZE_EPX.h.0 as u32 / 2);

    let mut program: Program<AppState> = started();
    let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
    assert_eq!(picture.at(far_corner.0, far_corner.1), BOARD_COLOR, "the board shows beside the home page's nodes");
    let tools: RectEpx = program.ui().layout().expect("laid out").rect(HOME.tools);
    assert_eq!(picture.at(tools.x.0 as u32 + 4, (tools.y + tools.h / 2.0).0 as u32), PLATE_COLOR, "the home page's button is drawn over the board");

    program.tap(HOME.tools, 1.0);
    let_the_slides_end(&mut program);
    let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
    assert_eq!(picture.at(far_corner.0, far_corner.1), BACK_COLOR, "the list covers the board");

    program.tap(TOOLS.pen, 2.0);
    frame(&mut program);
    let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
    assert_eq!(picture.at(far_corner.0, far_corner.1), BOARD_COLOR, "the board is solid at the pen page's first frames: the list is gone, the board does not fade in");
    let_the_slides_end(&mut program);
    let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
    assert_eq!(picture.at(far_corner.0, far_corner.1), BOARD_COLOR);
    let done: RectEpx = program.ui().layout().expect("laid out").rect(PEN.done);
    assert_eq!(picture.at(done.x.0 as u32 + 4, (done.y + done.h / 2.0).0 as u32), PLATE_COLOR, "the pen page's button is drawn over the board");
}

// ---- The board in one box of a page: `backdrop in=` (`split_page`) ----

const SPLIT: crate::ui::split_page::Names = crate::ui::split_page::NAMES;

/// Counts the test binary's heap allocations
/// (`a_pixel_sample_and_a_call_into_the_board_allocate_nothing`).
#[global_allocator]
static ALLOC: turbodot::alloc_count::CountingAlloc = turbodot::alloc_count::CountingAlloc;

/// Device pixels per epx of a phone whose split falls on a fraction of
/// a pixel: two fifths of 2208 px is 883.2 px.
const PHONE_PX_PER_EPX: PxPerEpx = PxPerEpx(2.625);
/// That phone's screen, on its side, in device pixels.
const PHONE_PX: SizePx = SizePx::new(2208.0, 1242.0);

/// Frames at `size_epx` until no page is on its way in or out any more.
fn let_the_slides_end_at(program: &mut Program<AppState>, size_epx: SizeEpx) {
    for _ in 0..120 {
        program.frame(size_epx, 1.0 / 60.0);
        if !program.is_page_arriving_or_leaving() {
            return;
        }
    }
    panic!("a page is still on its way after two seconds");
}

/// Program with the split page in place over the list.
fn at_the_split() -> Program<AppState> {
    let mut program: Program<AppState> = at_the_tools();
    program.tap(TOOLS.split, 2.0);
    let_the_slides_end(&mut program);
    assert!(program.page::<SplitPage>().is_some());
    program
}

/// Program on the phone of `PHONE_PX`, with the split page in place
/// over the home page.
fn at_the_split_on_the_phone() -> Program<AppState> {
    let size_epx: SizeEpx = PHONE_PX / PHONE_PX_PER_EPX;
    let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), HomePage).expect("the pages can be shown");
    program.set_px_per_epx(PHONE_PX_PER_EPX);
    program.frame(size_epx, 0.0);
    program.go(SplitPage);
    let_the_slides_end_at(&mut program, size_epx);
    program
}

/// The rectangle the board was laid out in: `None` for the whole window.
fn board_viewport(program: &Program<AppState>) -> Option<RectEpx> {
    program.backdrop_ui::<BoardPage>().expect("the board is the backdrop page").viewport
}

/// Press and lift at `at` of the window.
fn tap_at(program: &mut Program<AppState>, at: PointEpx, t: f64) {
    program.touch(Phase::Down, at, t);
    program.touch(Phase::Up, at, t + 0.05);
}

/// The board's file, with a struct that counts its presses and notes the
/// rectangle its root had at each of its `after_layout` calls.
#[derive(Default)]
struct NotingBoard {
    presses: u32,
    seen: Vec<RectEpx>,
}

impl Page<AppState> for NotingBoard {
    const PAGE: &'static BuiltPage = &crate::ui::board_page::PAGE;
    type Handler = crate::ui::board_page::Handler;

    fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        if event.handler == crate::ui::board_page::Handler::Mark {
            self.presses += 1;
        }
    }

    fn after_layout(&mut self, _host: &mut Host<AppState>, layout: &Layout<'_>) {
        self.seen.push(layout.rect(BOARD.board_page));
    }
}

/// When the split page's `Done` widens the board's box, in a test's
/// struct for its file.
#[derive(Clone, Copy, Default, PartialEq)]
enum DoneWidens {
    /// The handler makes the small board narrow.
    #[default]
    InTheHandler,
    /// The page's next `after_layout` does.
    InAfterLayout,
}

/// The split page's file, with a struct whose `Done` makes the small
/// board `NARROW_SMALL_BOARD` wide: the board's box moves left and grows.
#[derive(Default)]
struct WideningSplit {
    when: DoneWidens,
    is_widening_owed: bool,
}

/// Width `WideningSplit` gives the small board, epx.
const NARROW_SMALL_BOARD: Epx = Epx(100.0);

impl WideningSplit {
    fn widen(host: &mut Host<AppState>) {
        host.ui.runtime.set_prop(SPLIT.mini_board, PropKey::Width, Value::VNum(NARROW_SMALL_BOARD.0));
    }
}

impl Page<AppState> for WideningSplit {
    const PAGE: &'static BuiltPage = &crate::ui::split_page::PAGE;
    type Handler = crate::ui::split_page::Handler;
    const TAKES_EVERY_TOUCH: bool = false;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.nav.set_child_page(SPLIT.mini_board, BoardPage::default());
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Self::Handler>) {
        match (event.handler, self.when) {
            (crate::ui::split_page::Handler::Done, DoneWidens::InTheHandler) => WideningSplit::widen(host),
            (crate::ui::split_page::Handler::Done, DoneWidens::InAfterLayout) => self.is_widening_owed = true,
        }
    }

    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        if std::mem::take(&mut self.is_widening_owed) {
            WideningSplit::widen(host);
        }
    }
}

/// Program on the home page with a `NotingBoard` for its board, then
/// `page` in place over it.
fn noting_board_under<P: Page<AppState>>(page: P) -> Program<AppState> {
    let mut program: Program<AppState> = started();
    program.set_backdrop(NotingBoard::default());
    program.go(page);
    let_the_slides_end(&mut program);
    program
}

fn noting_board(program: &Program<AppState>) -> &NotingBoard {
    program.backdrop::<NotingBoard>().expect("the noting board is the backdrop page")
}

fn noting_board_viewport(program: &Program<AppState>) -> Option<RectEpx> {
    program.backdrop_ui::<NotingBoard>().expect("the noting board is the backdrop page").viewport
}

/// The board is laid out in the box the split page names, the small
/// board in its own box; back on the home page the board is the whole
/// window again.
#[test]
fn the_board_shows_in_the_box_the_split_page_names() {
    let mut program: Program<AppState> = at_the_split();
    let board_box: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.board_box);
    assert_eq!((board_box.x, board_box.w, board_box.h), (Epx(256.0), Epx(384.0), SIZE_EPX.h), "three fifths of the window, on the right");
    assert_eq!(board_viewport(&program), Some(board_box));
    assert_eq!(program.backdrop_ui::<BoardPage>().expect("the board").layout().expect("laid out").rect(BOARD.board_page), board_box, "the board's root fills its box");
    let small: RectEpx = program.child_page_ui(SPLIT.mini_board).expect("the small board").layout().expect("laid out").rect(BOARD.board_page);
    assert_eq!(small, program.ui().layout().expect("laid out").rect(SPLIT.mini_board), "the small board fills the other box");
    assert!(tap_the_boards_mark(&mut program, 3.0), "the board takes a press on its button, in its box");
    assert_eq!(program.backdrop::<BoardPage>().expect("the board").presses, 1);

    program.tap(SPLIT.done, 4.0);
    let_the_slides_end(&mut program);
    program.back();
    let_the_slides_end(&mut program);
    assert!(program.page::<HomePage>().is_some());
    assert_eq!(board_viewport(&program), None, "the home page says bare `backdrop`: the whole window");
    let board: RectEpx = program.backdrop_ui::<BoardPage>().expect("the board").layout().expect("laid out").rect(BOARD.board_page);
    assert_eq!((board.x, board.w, board.h), (Epx(0.0), SIZE_EPX.w, SIZE_EPX.h));
}

/// A press beside the board's box is the small board's; one in the box
/// is the board's, at its place in the board, in the window and in
/// pixels.
#[test]
fn a_press_in_the_box_is_the_boards_and_one_beside_it_is_not() {
    let mut program: Program<AppState> = at_the_split();
    let small: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.mini_board);
    tap_at(&mut program, PointEpx { x: small.x + Epx(10.0), y: small.y + Epx(12.0) }, 3.0);
    let small_touch: PointerSample = program.child_page::<BoardPage>(SPLIT.mini_board).expect("the small board").last_touch.expect("the small board took it");
    assert_eq!((small_touch.at.x, small_touch.at.y), (Epx(10.0), Epx(12.0)));
    assert!(program.backdrop::<BoardPage>().expect("the board").last_touch.is_none(), "the board did not get it");

    let board_box: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.board_box);
    tap_at(&mut program, PointEpx { x: board_box.x + Epx(10.0), y: board_box.y + Epx(12.0) }, 4.0);
    let touch: PointerSample = program.backdrop::<BoardPage>().expect("the board").last_touch.expect("the board took it");
    assert_eq!((touch.at.x, touch.at.y), (Epx(10.0), Epx(12.0)), "measured from the board's root, the box's corner");
    assert_eq!((touch.window.x, touch.window.y), (board_box.x + Epx(10.0), board_box.y + Epx(12.0)), "and from the window's");
    assert_eq!(touch.window_px, PointEpx { x: board_box.x + Epx(10.0), y: board_box.y + Epx(12.0) } * PxPerEpx::ONE, "one pixel an epx");
}

/// While the board's box is not drawn (`space_only`, `gone`, or in a
/// box that is not), the board is not drawn and takes no press; it is
/// back when the box is.
#[test]
fn the_board_is_not_drawn_while_its_box_is_hidden() {
    let mut program: Program<AppState> = noting_board_under(SplitPage);
    assert!(program.is_drawn::<NotingBoard>());
    let board_box: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.board_box);
    let mark: RectEpx = program.backdrop_ui::<NotingBoard>().expect("the noting board").layout().expect("laid out").rect(BOARD.mark);
    let at: PointEpx = mark.center();
    let hidden: [(NodeId, Visibility); 3] = [(SPLIT.board_box.node(), Visibility::SpaceOnly), (SPLIT.board_box.node(), Visibility::Gone), (SPLIT.panes.node(), Visibility::SpaceOnly)];
    for (t, (node, visibility)) in hidden.into_iter().enumerate() {
        let PageUi { page, runtime, .. } = program.ui_mut();
        runtime.set_visibility(page, node, visibility);
        frame(&mut program);
        assert!(!program.is_drawn::<NotingBoard>(), "{visibility:?}: not drawn");
        tap_at(&mut program, at, 5.0 + t as f64);
        assert_eq!(noting_board(&program).presses, 0, "{visibility:?}: no press reaches it");
        let PageUi { page, runtime, .. } = program.ui_mut();
        runtime.set_visibility(page, node, Visibility::Visible);
        frame(&mut program);
        assert!(program.is_drawn::<NotingBoard>(), "{visibility:?}: drawn again with its box");
        assert_eq!(noting_board_viewport(&program), Some(board_box));
    }
    tap_at(&mut program, at, 9.0);
    assert_eq!(noting_board(&program).presses, 1, "and its button takes a press again");
}

/// The board stays still while the split page slides in: it is laid
/// out where its box is laid out, not where the slide draws the box. The
/// small board, a child page, slides with the page.
#[test]
fn the_board_stays_still_while_the_split_page_slides_in() {
    let mut program: Program<AppState> = at_the_tools();
    program.tap(TOOLS.split, 2.0);
    frame(&mut program);
    assert!(program.is_page_arriving_or_leaving());
    let coming: PagePose = program.ui().drawn_pose(SPLIT.split_page).expect("the split page slides in");
    assert!(coming.offset_x > Epx(0.0), "{coming:?}");
    let board: &PageUi = program.backdrop_ui::<BoardPage>().expect("the board");
    assert_eq!(board.viewport, Some(program.ui().layout().expect("laid out").rect(SPLIT.board_box)), "the box at rest");
    assert_eq!((board.pose, board.drawn_pose(BOARD.board_page)), (None, None), "in place, solid");
    let small_pose: PagePose = program.child_page_ui(SPLIT.mini_board).expect("the small board").pose.expect("the small board slides");
    assert_eq!(small_pose.offset_x, coming.offset_x, "with its page");
}

/// A page with bare `backdrop` over the split page has the board in the
/// whole window; when it leaves, the board is back in its box.
#[test]
fn a_page_over_the_split_page_with_bare_backdrop_has_the_whole_board() {
    let mut program: Program<AppState> = at_the_split();
    let board_box: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.board_box);
    program.go(PenPage);
    let_the_slides_end(&mut program);
    assert_eq!(board_viewport(&program), None);
    let board: RectEpx = program.backdrop_ui::<BoardPage>().expect("the board").layout().expect("laid out").rect(BOARD.board_page);
    assert_eq!((board.x, board.w), (Epx(0.0), SIZE_EPX.w));
    program.tap(PEN.done, 3.0);
    frame(&mut program);
    assert_eq!(board_viewport(&program), Some(board_box), "from the frame the pen page starts to leave");
    let_the_slides_end(&mut program);
    assert_eq!(board_viewport(&program), Some(board_box));
}

/// A fullscreen page over the split page covers the board, also while
/// the split page still names the board's box; when it leaves, the
/// board is back in that box.
#[test]
fn a_fullscreen_page_over_the_split_page_covers_the_board() {
    let mut program: Program<AppState> = noting_board_under(SplitPage);
    let board_box: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.board_box);
    program.go(ToolsPage);
    let_the_slides_end(&mut program);
    assert!(!program.is_drawn::<NotingBoard>() && !program.is_drawn::<SplitPage>(), "the list covers both");
    program.back();
    let_the_slides_end(&mut program);
    assert!(program.is_drawn::<NotingBoard>());
    assert_eq!(noting_board_viewport(&program), Some(board_box));
}

/// The board gets what is left of the screen's safe insets in its box,
/// as a child page does in its own.
#[test]
fn the_board_gets_the_safe_insets_left_in_its_box() {
    let mut program: Program<AppState> = at_the_split();
    program.set_screen_and_insets(EdgesEpx::new(12.0, 24.0, 36.0, 48.0), Orientation::Landscape, ScreenClass::LandscapeSmall);
    frame(&mut program);
    assert_eq!(program.backdrop_ui::<BoardPage>().expect("the board").runtime.safe, EdgesEpx::new(0.0, 24.0, 36.0, 48.0), "the box is on the right: no left inset");
    assert_eq!(program.child_page_ui(SPLIT.mini_board).expect("the small board").runtime.safe, EdgesEpx::new(12.0, 24.0, 0.0, 48.0));
}

/// A handler that moves the board's box: the board is in the new box
/// in the next frame, and its `after_layout` saw the new box then.
#[test]
fn the_board_follows_a_box_a_handler_moved_in_the_next_frame() {
    let mut program: Program<AppState> = noting_board_under(WideningSplit::default());
    let before: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.board_box);
    assert_eq!(noting_board(&program).seen.last(), Some(&before));
    program.tap(SPLIT.done, 2.0);
    frame(&mut program);
    let after: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.board_box);
    assert_eq!((after.x, after.w), (NARROW_SMALL_BOARD, SIZE_EPX.w - NARROW_SMALL_BOARD));
    assert_eq!(noting_board_viewport(&program), Some(after), "laid out in the new box");
    assert_eq!(noting_board(&program).seen.last(), Some(&after), "and told so, in the same frame");
}

/// The page's own `after_layout` moves the board's box: the board is laid
/// out there and told in that same frame, not the next.
#[test]
fn the_board_follows_a_box_moved_in_after_layout_in_the_same_frame() {
    let mut program: Program<AppState> = noting_board_under(WideningSplit { when: DoneWidens::InAfterLayout, ..WideningSplit::default() });
    program.tap(SPLIT.done, 2.0);
    frame(&mut program);
    let after: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.board_box);
    assert_eq!(after.x, NARROW_SMALL_BOARD, "the page moved the box in this frame's `after_layout`");
    assert_eq!(noting_board_viewport(&program), Some(after), "laid out in the new box");
    assert_eq!(noting_board(&program).seen.last(), Some(&after), "and told so, in the same frame");
}

/// The screen turns upright: the `when` moves the board's box below the
/// small board, and the board is there, and told, in that frame.
#[test]
fn the_board_follows_its_box_to_its_upright_seat_in_the_frame_the_screen_turns() {
    let mut program: Program<AppState> = noting_board_under(SplitPage);
    let upright: SizeEpx = SizeEpx { w: SIZE_EPX.h, h: SIZE_EPX.w };
    program.frame(upright, 1.0 / 60.0);
    let board_box: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.board_box);
    assert_eq!((board_box.x, board_box.y, board_box.w, board_box.h), (Epx(0.0), Epx(256.0), upright.w, Epx(384.0)), "below, three fifths of the height");
    assert_eq!(noting_board_viewport(&program), Some(board_box));
    assert_eq!(noting_board(&program).seen.last(), Some(&board_box), "told in the same frame");
}

/// On a phone whose split falls on a fraction of a pixel, the board and
/// the small board are laid out on whole pixels and meet with no gap.
#[test]
fn the_board_and_the_small_board_meet_on_a_whole_pixel() {
    let program: Program<AppState> = at_the_split_on_the_phone();
    let laid_out: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.mini_board);
    assert!((laid_out.w * PHONE_PX_PER_EPX - Px(883.2)).abs() < Px(0.01), "the file's split: {} px", laid_out.w * PHONE_PX_PER_EPX);
    let small: RectEpx = program.child_page_ui(SPLIT.mini_board).expect("the small board").viewport.expect("a child page has its box");
    let board: RectEpx = board_viewport(&program).expect("the board is in its box");
    let is_whole = |epx: Epx| ((epx * PHONE_PX_PER_EPX) - (epx * PHONE_PX_PER_EPX).round()).abs() < Px(0.001);
    for (name, rect) in [("small board", small), ("board", board)] {
        assert!(is_whole(rect.x) && is_whole(rect.y) && is_whole(rect.x + rect.w) && is_whole(rect.y + rect.h), "{name}: {:?} px", (rect.x * PHONE_PX_PER_EPX, rect.y * PHONE_PX_PER_EPX, (rect.x + rect.w) * PHONE_PX_PER_EPX, (rect.y + rect.h) * PHONE_PX_PER_EPX));
    }
    assert_eq!(small.x + small.w, board.x, "they meet: no gap, no overlap");
    assert_eq!(((board.x * PHONE_PX_PER_EPX).round(), ((board.x + board.w) * PHONE_PX_PER_EPX).round()), (Px(883.0), PHONE_PX.w));
}

/// Two boards live at once, one the backdrop page, one a child page:
/// `with_backdrop` reaches the backdrop page, from the program and from a
/// page, where `with_page` reaches the board that sits first.
#[test]
fn with_backdrop_reaches_the_board_and_not_the_small_board() {
    // The list first and the board set last: the small board is made
    // before the board, so it sits first.
    let mut program: Program<AppState> = Program::new(&crate::ui::BUILT, AppState::default(), ToolsPage).expect("the pages can be shown");
    program.frame(SIZE_EPX, 0.0);
    program.tap(TOOLS.split, 1.0);
    program.set_backdrop(BoardPage::default());
    let_the_slides_end(&mut program);
    assert!(program.with_backdrop(|board: &mut BoardPage, _| board.presses += 5));
    assert!(program.with_page(|_: &mut SplitPage, host| assert!(host.with_backdrop(|board: &mut BoardPage, _| board.presses += 1))));
    assert_eq!(program.backdrop::<BoardPage>().expect("the board").presses, 6);
    assert_eq!(program.child_page::<BoardPage>(SPLIT.mini_board).expect("the small board").presses, 0);
    assert!(!program.with_backdrop(|_: &mut SplitPage, _| ()), "the backdrop page is no split page");
    program.with_page(|board: &mut BoardPage, _| board.presses += 100);
    assert_eq!(program.child_page::<BoardPage>(SPLIT.mini_board).expect("the small board").presses, 100, "`with_page` took the board that sits first");
}

/// A host that has a finger's place in device pixels hands it as it is
/// (`Program::pointer_px`): the board gets those numbers bit for bit, and
/// its place in epx as one divide makes it.
#[test]
fn a_place_in_pixels_reaches_the_board_bit_for_bit() {
    let mut program: Program<AppState> = at_the_split_on_the_phone();
    let board: RectEpx = board_viewport(&program).expect("the board is in its box");
    let at: PointPx = PointPx { x: Px(1000.33), y: Px(100.63) };
    assert_ne!(PointPx { x: at.x / PHONE_PX_PER_EPX * PHONE_PX_PER_EPX, y: at.y / PHONE_PX_PER_EPX * PHONE_PX_PER_EPX }, at, "the test's place must not survive the way into epx and back");
    assert!(program.pointer_px(at, Touch { phase: Phase::Down, t: 5.0, id: 3, ..Touch::PLAIN }), "the board takes it");
    let touch: PointerSample = program.backdrop::<BoardPage>().expect("the board").last_touch.expect("the board took it");
    assert_eq!(touch.window_px, at, "the host's own numbers");
    assert_eq!((touch.window.x, touch.window.y), (at.x / PHONE_PX_PER_EPX, at.y / PHONE_PX_PER_EPX), "one divide");
    assert!((touch.at.x - (touch.window.x - board.x)).abs() < Epx(0.001), "measured from the board's root");
    let moved: PointPx = PointPx { x: Px(1003.17), y: Px(102.41) };
    program.pointer_px(moved, Touch { phase: Phase::Move, t: 5.01, id: 3, ..Touch::PLAIN });
    assert_eq!(program.backdrop::<BoardPage>().expect("the board").last_touch.expect("the board took it").window_px, moved);
    program.pointer_px(moved, Touch { phase: Phase::Up, t: 5.02, id: 3, ..Touch::PLAIN });
    assert!(program.child_page::<BoardPage>(SPLIT.mini_board).expect("the small board").last_touch.is_none());
}

/// A finger's sample in pixels on the board, and a call into the board
/// from outside, allocate nothing.
///
/// The count is of the whole process, and the other tests of this file
/// run meanwhile, which only adds to it. So the test looks for one run
/// that counts none, for as long as three seconds: code that allocates
/// has no such run.
#[test]
fn a_pixel_sample_and_a_call_into_the_board_allocate_nothing() {
    const ROUNDS_A_RUN: u32 = 10;
    let mut program: Program<AppState> = at_the_split();
    let board_box: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.board_box);
    let at = |round: u32| PointEpx { x: board_box.x + Epx(10.0) + Epx(0.01) * round as f32, y: board_box.y + Epx(12.0) } * PxPerEpx::ONE;
    program.pointer_px(at(0), Touch { phase: Phase::Down, t: 1.0, id: 4, ..Touch::PLAIN });
    let mut rounds: u32 = 0;
    let mut round = |program: &mut Program<AppState>| {
        rounds += 1;
        program.pointer_px(at(rounds), Touch { phase: Phase::Move, t: 1.0 + rounds as f64 * 0.001, id: 4, ..Touch::PLAIN });
        assert!(program.with_backdrop(|board: &mut BoardPage, _| board.presses += 1));
    };
    // The first samples grow the lists they need, once.
    for _ in 0..4 {
        round(&mut program);
    }
    let mut fewest: u64 = u64::MAX;
    let started: std::time::Instant = std::time::Instant::now();
    while fewest > 0 && started.elapsed().as_secs_f32() < 3.0 {
        let before: u64 = turbodot::alloc_count::allocations();
        for _ in 0..ROUNDS_A_RUN {
            round(&mut program);
        }
        fewest = fewest.min(turbodot::alloc_count::allocations() - before);
    }
    assert_eq!(fewest, 0, "ten samples, each with a call into the board");
}

/// Frames until `is_shown` holds, as a saved file takes a moment to
/// reach the program; false when `seconds` pass first.
fn waits_for(program: &mut Program<AppState>, seconds: f32, is_shown: impl Fn(&Program<AppState>) -> bool) -> bool {
    for _ in 0..(seconds * 40.0) as u32 {
        std::thread::sleep(std::time::Duration::from_millis(25));
        frame(program);
        if is_shown(program) {
            return true;
        }
    }
    false
}

/// A saved split page's file that keeps `backdrop in=boardBox` shows,
/// with the board still in its box. One that names another box is
/// refused: the program finds the box when a page opens, so the page
/// keeps the file it was opened with.
#[test]
fn a_saved_file_keeps_the_board_in_its_box_and_one_naming_another_box_is_refused() {
    let folder = std::path::PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/backdrop_pages_followed"));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).expect("a folder for the pages' files");
    for entry in std::fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/ui")).expect("the pages' folder") {
        let path = entry.expect("a file").path();
        std::fs::copy(&path, folder.join(path.file_name().expect("a file name"))).expect("the file is copied");
    }
    let mut program: Program<AppState> = Program::following_page_files_in(&crate::ui::BUILT, AppState::default(), HomePage, &folder).expect("the pages can be shown");
    frame(&mut program);
    program.go(SplitPage);
    let_the_slides_end(&mut program);
    let board_box: RectEpx = program.ui().layout().expect("laid out").rect(SPLIT.board_box);
    assert_eq!(board_viewport(&program), Some(board_box));

    let file = folder.join("split_page.gogo");
    let first: String = std::fs::read_to_string(&file).expect("the split page's file");
    std::fs::write(&file, first.replace("text=\"Done\"", "text=\"Back\"")).expect("the save");
    assert!(waits_for(&mut program, 5.0, |program| program.ui().text_of(SPLIT.done) == Some("Back")), "the save did not show within five seconds");
    assert_eq!(board_viewport(&program), Some(board_box), "the board stays in its box");
    assert!(program.is_drawn::<BoardPage>());

    std::fs::write(&file, first.replace("backdrop in=boardBox", "backdrop in=miniBoard").replace("text=\"Done\"", "text=\"Other\"")).expect("the save");
    assert!(!waits_for(&mut program, 2.0, |program| program.ui().text_of(SPLIT.done) == Some("Other")), "a file that names another box is refused");
    assert_eq!(program.ui().page.backdrop_in, Some(SPLIT.board_box.node()), "the page keeps the box it was opened with");
    assert_eq!(board_viewport(&program), Some(board_box));
}

/// Presses the board's own button from outside the pages, as a page that
/// calls into the board does: the board then tells the page on top of it.
fn mark_the_board(program: &mut Program<AppState>) {
    assert!(program.with_backdrop::<BoardPage>(|board, host| board.mark(host)), "the board is the backdrop page");
}

/// The page on top of the board gets the board's signal, in the call
/// that raised it; a page under it never does.
#[test]
fn the_page_on_top_gets_the_boards_signal() {
    let mut program: Program<AppState> = started();
    assert!(tap_the_boards_mark(&mut program, 1.0));
    assert_eq!(program.app().heard_marks, ["home"], "the home page is on top of the board");

    program.tap(HOME.tools, 2.0);
    let_the_slides_end(&mut program);
    program.tap(TOOLS.pen, 3.0);
    let_the_slides_end(&mut program);
    assert!(tap_the_boards_mark(&mut program, 4.0));
    assert_eq!(program.app().heard_marks, ["home", "pen"], "the pen page is on top now, and the home page under it hears nothing");
    assert_eq!(program.app().mark_presses, 2);
}

/// Close the page on top, and the page under it gets the signal at once,
/// even while the closed page is still sliding away.
#[test]
fn closing_the_page_on_top_hands_the_signal_to_the_page_under_it_at_once() {
    let mut program: Program<AppState> = at_the_pen();
    program.tap(PEN.done, 1.0);
    frame(&mut program);
    assert!(program.is_page_arriving_or_leaving() && program.is_drawn::<PenPage>(), "the pen page is still sliding away");
    mark_the_board(&mut program);
    assert_eq!(program.app().heard_marks, ["home"], "the home page is the page on top of the board again");
}

/// A page on top of the board whose `backdrop` line wires no signal
/// hands it to nobody: not to the home page under it.
#[test]
fn a_page_on_top_that_wires_no_signal_hands_it_to_nobody() {
    let mut program: Program<AppState> = at_the_split();
    mark_the_board(&mut program);
    assert_eq!(program.app().mark_presses, 1, "the board heard the press");
    assert!(program.app().heard_marks.is_empty(), "the split page is on top and its line wires none");
}

/// A page made from a file alone is drawn as its picture says: a dialog's
/// file shows the pages under it. Its buttons reach no code.
#[test]
fn a_page_of_a_file_alone_over_a_page_shows_that_page_and_its_buttons_do_nothing() {
    let mut program: Program<AppState> = at_the_pen();
    program.go(FileOnlyPage::new(&crate::ui::help_page::PAGE));
    let_the_slides_end(&mut program);
    assert!(program.page::<FileOnlyPage>().is_some());
    assert!(program.is_drawn::<FileOnlyPage>() && program.is_drawn::<PenPage>() && program.is_drawn::<BoardPage>(), "an overlay: the dialog's root lets the pen page and its board show");
    assert!(!program.covers_screen());
    program.tap(HELP.ok, 4.0);
    let_the_slides_end(&mut program);
    assert!(program.page::<FileOnlyPage>().is_some(), "its button reaches no code: the page stays");
    assert!(program.back());
    let_the_slides_end(&mut program);
    assert!(program.page::<PenPage>().is_some(), "Back closes it");
}

/// A page made from a file alone keeps a touch beside its nodes, where
/// the page of the same file with code lets it go on to the board.
#[test]
fn a_page_of_a_file_alone_keeps_a_touch_beside_its_nodes() {
    let mut program: Program<AppState> = started();
    program.go(FileOnlyPage::new(&crate::ui::home_page::PAGE));
    let_the_slides_end(&mut program);
    assert!(tap_the_boards_mark(&mut program, 1.0), "the page took it");
    assert_eq!(program.app().mark_presses, 0, "the board under it never heard it");
}

/// A page made from a file alone covers the screen when its root does,
/// and a file that says `backdrop` is drawn on the board.
#[test]
fn a_page_of_a_file_alone_is_fullscreen_when_its_root_covers_the_window_or_it_says_backdrop() {
    let mut program: Program<AppState> = started();
    program.go(FileOnlyPage::new(&crate::ui::tools_page::PAGE));
    let_the_slides_end(&mut program);
    assert!(program.covers_screen(), "the list's root is an opaque plate over the window");
    assert!(!program.is_drawn::<HomePage>() && !program.is_drawn::<BoardPage>());
    program.go(FileOnlyPage::new(&crate::ui::pen_page::PAGE));
    let_the_slides_end(&mut program);
    assert!(program.is_drawn::<BoardPage>(), "the pen page's file says `backdrop`");
    assert_eq!(program.drawn_page_count(), 1, "the list under it is not drawn");
}
