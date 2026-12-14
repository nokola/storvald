//! Count of heap allocations Storvald's pages cost while they run, by
//! `turbodot::alloc_count`.
//!
//! One test in this file, on purpose: the counts are for the whole process,
//! and cargo runs the tests of one file at the same time.

use storvald::ui::skills_page;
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
/// row or onto another, not a frame while a page slides in or out, and
/// not a page that leaves with the page under it coming back.
///
/// Needed because a program does these most of the time: an allocation
/// in one repeats every frame, and user sees stutter on a slow phone.
#[test]
fn still_pages_a_mouse_move_and_a_slide_allocate_nothing() {
    let mut program: Program<AppState> = storvald::program_on(storvald::skills_page::SkillsPage::default(), storvald::Start::default()).expect("the pages can be shown");
    // The skills page slides in, then lies still.
    for _ in 0..60 {
        frame(&mut program);
    }
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "a frame of a still page");

    let list: RectEpx = program.ui().layout().expect("laid out").rect(skills_page::NAMES.skill_list);
    program.hover(PointEpx { x: list.x + Epx(20.0), y: list.y + Epx(20.0) });
    frame(&mut program);
    assert_eq!(allocations_of(|| {
        program.hover(PointEpx { x: list.x + Epx(24.0), y: list.y + Epx(22.0) });
    }), 0, "a move of the mouse inside one row");
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "a frame after that move");
    // Move onto another row changes which row looks hovered. The first
    // such moves make gogo's lists long enough, once: its list of state
    // changes, and the two lists of draws that frames take turns to fill.
    for y in [60.0, 100.0] {
        program.hover(PointEpx { x: list.x + Epx(20.0), y: list.y + Epx(y) });
        frame(&mut program);
        frame(&mut program);
    }
    let onto_another_row: u64 = allocations_of(|| {
        program.hover(PointEpx { x: list.x + Epx(20.0), y: list.y + Epx(140.0) });
    });
    let frame_after: u64 = allocations_of(|| frame(&mut program));
    assert_eq!((onto_another_row, frame_after), (0, 0), "a move of the mouse onto another row, and the frame after it");
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "the next frame");

    // About page slides in, as its file says: its root's anim moves and fades it.
    program.tap(skills_page::NAMES.about_button, 1.0);
    frame(&mut program);
    frame(&mut program);
    assert!(program.is_page_arriving_or_leaving());
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "a frame while a page slides in");
    while program.is_page_arriving_or_leaving() {
        frame(&mut program);
    }
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "a frame of the page that slid in");

    // About page leaves and skills page comes back from under it: two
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
        program.tap(skills_page::NAMES.about_button, 2.0 + round as f64);
        while program.is_page_arriving_or_leaving() {
            frame(&mut program);
        }
        frame(&mut program);
    }
    // Three, none of them an anim's. One is the skills page's own: its
    // `show` makes the line of text it writes. Two are the about page's,
    // which is made new at every open: the second time such a page is
    // resolved and the second time it is drawn, a list of each grows
    // from nothing. Before, the two anims that start here and the look
    // worked out for `on:uncover` made dozens more.
    assert_eq!(allocations_of(|| leave_and_come_back(&mut program)), 3, "a page that leaves, and the page under it that comes back");
}
