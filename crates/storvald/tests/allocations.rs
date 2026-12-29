//! Count of heap allocations Storvald's pages cost while they run, by
//! `turbodot::alloc_count`.
//!
//! One test in this file, on purpose: the counts are for the whole process,
//! and cargo runs the tests of one file at the same time.

use storvald::ui::settings_page;
use storvald::{AppState, WINDOW_SIZE_EPX};
use turbodot::Program;
use turbodot::alloc_count::{self, CountingAlloc};
use turbodot::gogo::RectEpx;
use turbodot::gogo::{Epx, PointEpx};

#[global_allocator]
static ALLOC: CountingAlloc = CountingAlloc;

const FRAME_SECONDS: f32 = 0.016;


/// Allocations `work` makes.
fn allocations_of(work: impl FnOnce()) -> u64 {
    let before: u64 = alloc_count::allocations();
    work();
    alloc_count::allocations() - before
}

/// One frame at size window opens at.
fn frame(program: &mut Program<AppState>) {
    program.frame(WINDOW_SIZE_EPX, FRAME_SECONDS);
}

/// Still pages allocate nothing: not a frame, not a mouse move inside one
/// button or onto another, not a frame while a page slides in or out, and
/// not a page that leaves with the page under it coming back.
///
/// Needed because a program does these most of the time: an allocation
/// in one repeats every frame, and user sees stutter on a slow phone.
#[test]
fn still_pages_a_mouse_move_and_a_slide_allocate_nothing() {
    let mut program: Program<AppState> = storvald::program_on(storvald::settings_page::SettingsPage::default(), storvald::Start::default()).expect("the pages can be shown");
    // The settings page slides in, then lies still.
    for _ in 0..60 {
        frame(&mut program);
    }
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "a frame of a still page");

    let button = |program: &Program<AppState>, node: turbodot::gogo::NodeId| -> RectEpx { program.ui().layout().expect("laid out").rect(node) };
    let (back, about): (RectEpx, RectEpx) = (button(&program, settings_page::NAMES.close_window), button(&program, settings_page::NAMES.about_button));
    let on = |button: RectEpx, right: f32| PointEpx { x: button.x + Epx(right), y: button.y + Epx(8.0) };
    program.hover(on(back, 8.0));
    frame(&mut program);
    assert_eq!(allocations_of(|| {
        program.hover(on(back, 12.0));
    }), 0, "a move of the mouse inside one button");
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "a frame after that move");
    // Move onto another button changes which one looks hovered. The first
    // such moves make gogo's lists long enough, once: its list of state
    // changes, and the two lists of draws that frames take turns to fill.
    for button in [about, back] {
        program.hover(on(button, 8.0));
        frame(&mut program);
        frame(&mut program);
    }
    let onto_another: u64 = allocations_of(|| {
        program.hover(on(about, 8.0));
    });
    let frame_after: u64 = allocations_of(|| frame(&mut program));
    assert_eq!((onto_another, frame_after), (0, 0), "a move of the mouse onto another button, and the frame after it");
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "the next frame");

    // About page slides in, as its file says: its root's anim moves and fades it.
    program.tap(settings_page::NAMES.about_button, 1.0);
    frame(&mut program);
    frame(&mut program);
    assert!(program.is_page_arriving_or_leaving());
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "a frame while a page slides in");
    while program.is_page_arriving_or_leaving() {
        frame(&mut program);
    }
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "a frame of the page that slid in");

    // About page leaves and settings page comes back from under it: two
    // anims start in one turn and end. First two times make engine's
    // and gogo's lists long enough; from then on they allocate nothing,
    // not at the start of the two anims and not at their end.
    let leave_and_come_back = |program: &mut Program<AppState>| {
        assert!(program.back());
        frame(program);
        assert!(program.is_page_arriving_or_leaving());
        while program.is_page_arriving_or_leaving() {
            frame(program);
        }
        frame(program);
    };
    for round in 0..2 {
        leave_and_come_back(&mut program);
        program.tap(settings_page::NAMES.about_button, 2.0 + round as f64);
        while program.is_page_arriving_or_leaving() {
            frame(&mut program);
        }
        frame(&mut program);
    }
    // Two, none of them an anim's: they are the about page's, which is
    // made new at every open: the second time such a page is
    // resolved and the second time it is drawn, a list of each grows
    // from nothing. Before, the two anims that start here and the look
    // worked out for the page that comes back made dozens more.
    assert_eq!(allocations_of(|| leave_and_come_back(&mut program)), 2, "a page that leaves, and the page under it that comes back");
}
