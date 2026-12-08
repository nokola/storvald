//! Count of heap allocations a finger's moves cost while it holds a
//! button inside a moved and turned box: the slide-off check on every
//! move tests the button's drawn place.
//!
//! One test in this file, on purpose: its allocator belongs to the whole
//! test program.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use gogo_ui::input::{Input, Phase, Touch};
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::{PropKey, Value};
use gogo_ui::runtime::{HELD, Runtime, resolve};
use gogo_ui::{KeptFrame, compile, has_errors};
use gogo_ui::PointEpx;
use gogo_ui::{Epx};

thread_local! {
    /// Allocations of this thread since a count was started; `None`
    /// outside a count.
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}

/// The system allocator, counting the allocations of a thread that asked.
///
/// Needed because "a move allocates nothing" is a statement about
/// allocations, and nothing else in a test can see one.
struct Counting;

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let _ = COUNT.try_with(|c| {
            if let Some(n) = c.get() {
                c.set(Some(n + 1));
            }
        });
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let _ = COUNT.try_with(|c| {
            if let Some(n) = c.get() {
                c.set(Some(n + 1));
            }
        });
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// How many allocations `work` makes on this thread.
fn allocations(work: impl FnOnce()) -> usize {
    COUNT.with(|c| c.set(Some(0)));
    work();
    COUNT.with(|c| c.replace(None)).expect("the count was started above")
}

/// A finger held on a button inside a box moved by `translate` and turned
/// by `rotate` slides off it and back on, 100 moves: the button lets go
/// and holds again as drawn, and the moves allocate nothing.
#[test]
fn a_finger_s_moves_on_a_button_in_a_moved_turned_box_allocate_nothing() {
    let c = compile("View v { Panel p width=100, height=50, halign=left, valign=top { Button b text=\"x\", width=100, height=50 } }", &|_| None);
    assert!(!has_errors(&c.diags), "{:#?}", c.diags);
    let page = c.page;
    let (p, b) = (page.find("p").unwrap(), page.find("b").unwrap());
    let mut rt = Runtime::new(&page);
    rt.set_prop(p, PropKey::TranslateX, Epx(200.0));
    rt.set_prop(p, PropKey::TranslateY, Epx(300.0));
    rt.set_prop(p, PropKey::Rotate, Value::VNum(30.0));
    let f = KeptFrame::fresh(&page, resolve(&page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
    let mut input = Input::new();
    let touch = |phase: Phase, x: f32, y: f32, t: f64| Touch { phase, at: PointEpx::new(x, y), t, id: 1, ..Touch::PLAIN };
    // The drawn middle of the button: the box's middle, moved.
    let (x, y) = (250.0, 325.0);
    input.touch(&page, &mut rt, f.frame(), &FixedAdvance, touch(Phase::Down, x, y, 0.0));
    assert!(rt.has(b, HELD), "the press took the drawn button");
    // A first move off and back, outside the count (any memory the
    // machine keeps grows here once).
    input.touch(&page, &mut rt, f.frame(), &FixedAdvance, touch(Phase::Move, 20.0, 20.0, 0.01));
    input.touch(&page, &mut rt, f.frame(), &FixedAdvance, touch(Phase::Move, x, y, 0.02));
    rt.changes.clear();
    let mut was_let_go: bool = false;
    let mut was_held_again: bool = false;
    let counted: usize = allocations(|| {
        for k in 0..100 {
            let off: bool = k % 2 == 0;
            let (mx, my) = if off { (20.0, 20.0) } else { (x + 1.0, y) };
            input.touch(&page, &mut rt, f.frame(), &FixedAdvance, touch(Phase::Move, mx, my, 0.03 + k as f64 * 0.01));
            // What a frame does with the held look's change: it reads the
            // list and empties it, keeping its memory.
            rt.changes.clear();
            if off {
                was_let_go |= !rt.has(b, HELD);
            } else {
                was_held_again |= rt.has(b, HELD);
            }
        }
    });
    assert!(was_let_go && was_held_again, "the moves slid off the drawn button and back on");
    assert_eq!(counted, 0, "a move on a held button allocates nothing");
}
