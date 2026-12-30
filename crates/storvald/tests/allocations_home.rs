//! Count of heap allocations a frame of Home costs, by
//! `turbodot::alloc_count`.
//!
//! One test in this file, on purpose: the counts are for the whole process,
//! and cargo runs the tests of one file at the same time.

use storvald::{AppState, WINDOW_SIZE_EPX};
use turbodot::Program;
use turbodot::alloc_count::{self, CountingAlloc};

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

/// A frame of Home allocates nothing once its menu is in: its stars move
/// and are drawn again in every frame.
///
/// Needed because Home draws all the time it is in view: an allocation
/// in its frame repeats 60 times a second.
#[test]
fn a_frame_of_home_with_its_stars_allocates_nothing() {
    // The window as it opens: Home's tab picked, Home in the box under
    // the strip of tabs.
    let mut program: Program<AppState> = storvald::program(storvald::Start::default()).expect("the pages can be shown");
    // The menu comes in, and every star has started again far off at
    // least once, so each list is as long as it gets.
    for _ in 0..600 {
        frame(&mut program);
    }
    assert!(program.child_page::<storvald::home_page::HomePage>(storvald::ui::shell_page::NAMES.home_content).is_some(), "Home shows under the tabs");
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "a frame of Home");
    assert_eq!(allocations_of(|| frame(&mut program)), 0, "and the next");
}
