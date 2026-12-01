//! The backdrop page, driven with no window: what is drawn, in which
//! order, and where a touch goes.

use turbodot::Program;
use turbodot::gogo::{Phase, Rect};
use turbodot::pages::PagePose;
use turbodot::prelude::*;

use crate::AppState;
use crate::board_page::BoardPage;
use crate::help_page::HelpPage;
use crate::home_page::HomePage;
use crate::pen_page::PenPage;
use crate::tools_page::ToolsPage;

const BOARD: crate::ui::board_page::Names = crate::ui::board_page::NAMES;
const HOME: crate::ui::home_page::Names = crate::ui::home_page::NAMES;
const TOOLS: crate::ui::tools_page::Names = crate::ui::tools_page::NAMES;
const PEN: crate::ui::pen_page::Names = crate::ui::pen_page::NAMES;
const HELP: crate::ui::help_page::Names = crate::ui::help_page::NAMES;

/// Size tests lay the pages out for, in epx. One device pixel per epx.
const SIZE_EPX: (f32, f32) = (640.0, 400.0);
/// The board's `background=`.
const BOARD_COLOR: [u8; 4] = [0x1E, 0x5A, 0x3C, 0xFF];
/// The tools page's `background=`.
const BACK_COLOR: [u8; 4] = [0x10, 0x12, 0x18, 0xFF];
/// A button's `background=` (style `Plain`).
const PLATE_COLOR: [u8; 4] = [0x2C, 0x2F, 0x38, 0xFF];

/// One frame, a sixtieth of a second after the last.
fn frame(program: &mut Program<AppState>) {
    program.frame(SIZE_EPX.0, SIZE_EPX.1, 1.0 / 60.0);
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
    program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.0);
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
    let mark: Rect = program.backdrop_ui::<BoardPage>().expect("the board is the backdrop page").rect(BOARD.mark);
    let (x, y): (f32, f32) = (mark.x + mark.w / 2.0, mark.y + mark.h / 2.0);
    let was_taken: bool = program.touch(Phase::Down, x, y, t);
    program.touch(Phase::Up, x, y, t + 0.05);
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
    let board: Rect = program.backdrop_ui::<BoardPage>().expect("the board").rect(BOARD.board_page);
    assert_eq!((board.w, board.h), SIZE_EPX, "laid out over the whole window");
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
    assert!(coming.offset_x > 0.0 && coming.alpha < 1.0, "from the right, still clear: {coming:?}");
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
    assert!(back.offset_x < 0.0 && back.offset_x > -30.0, "from the left, its `on:uncover`: {back:?}");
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
    program.set_backdrop(BoardPage);
    program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.0);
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
    program.set_backdrop(BoardPage);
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
    program.frame(SIZE_EPX.0, SIZE_EPX.1, 0.0);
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
    let far_corner: (u32, u32) = (SIZE_EPX.0 as u32 - 8, SIZE_EPX.1 as u32 / 2);

    let mut program: Program<AppState> = started();
    let picture: turbodot::Picture = gpu.draw_program(&mut program).expect("the pages are drawn");
    assert_eq!(picture.at(far_corner.0, far_corner.1), BOARD_COLOR, "the board shows beside the home page's nodes");
    let tools: Rect = program.ui().rect(HOME.tools);
    assert_eq!(picture.at(tools.x as u32 + 4, (tools.y + tools.h / 2.0) as u32), PLATE_COLOR, "the home page's button is drawn over the board");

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
    let done: Rect = program.ui().rect(PEN.done);
    assert_eq!(picture.at(done.x as u32 + 4, (done.y + done.h / 2.0) as u32), PLATE_COLOR, "the pen page's button is drawn over the board");
}
