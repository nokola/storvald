//! Count of heap allocations a scroll of a List with `row_height=` costs:
//! the rows that come into view are the ones that left it.
//!
//! One test in this file, on purpose: its allocator belongs to the whole
//! test program.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use gogo_ui::draw::Draw;
use gogo_ui::input::Input;
use gogo_ui::layout::{FixedAdvance, RectEpx};
use gogo_ui::page::NodeId;
use gogo_ui::runtime::{Item, ItemKey, ItemValue, Runtime};
use gogo_ui::{KeptFrame, PointEpx, compile};

thread_local! {
    /// Allocations of this thread since a count was started; `None`
    /// outside a count.
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}

/// The system allocator, counting the allocations of a thread that asked.
///
/// Needed because "a scroll step allocates nothing" is a statement about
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

/// 10,000 files, a Tree of three types of row: after one pass over part
/// of them, 300 frames that scroll on, each by a row and a half, allocate
/// nothing.
///
/// Red when a row that takes another item is built anew, or when its
/// words are copied into new strings.
#[test]
fn a_scroll_through_ten_thousand_rows_allocates_nothing() {
    let c = compile(
        "View v {
    Tree list width=fill, height=fill, row_height=20, select=one {
        template TreeItem for_type=folder, $title=\"\" { Label title text=$title }
        template TreeItem for_type=note, row_height=44, $title=\"\", $done=\"\" { Column { Label title text=$title
Label done text=$done } }
        template TreeItem $title=\"\" { Label title text=$title }
        empty { }
        repeat rows by $item.path { TreeItem type=$item.type, level=$item.level, leaf=true, title=$item.title, done=$item.done }
    }
}",
        &|_| None,
    );
    assert!(c.diags.is_empty(), "{:#?}", c.diags);
    let mut page = c.page;
    let mut rt = Runtime::new(&page);
    let (list, rows): (NodeId, NodeId) = (page.find("list").unwrap(), page.find("rows").unwrap());
    let text = |s: String| ItemValue::Str(s);
    // Words of one length: a row's string has its room after the first.
    let items: Vec<Item> = (0..10_000i64)
        .map(|i| {
            Item::Record(vec![
                ("path".to_string(), text(format!("p{i:05}"))),
                ("title".to_string(), text(format!("file {i:05}"))),
                ("type".to_string(), text(["folder", "note", "code"][(i % 3) as usize].to_string())),
                ("done".to_string(), text(format!("{:03}%", i % 101))),
                ("level".to_string(), ItemValue::Int(i % 4)),
            ])
        })
        .collect();
    rt.set_items(&mut page, rows, &items).unwrap();
    let mut kept = KeptFrame::default();
    let mut input = Input::new();
    let mut draws: Vec<Draw> = Vec::new();
    let mut frame = |rt: &mut Runtime, offset: f32| {
        rt.set_scroll(list, PointEpx::new(0.0, offset));
        rt.tick(&mut page, 0.016);
        if kept.is_laid_out() {
            input.tick(&page, rt, kept.frame(), 0.016);
        }
        draws.clear();
        kept.frame_retained(rt, &mut page, RectEpx::new(0.0, 0.0, 400.0, 600.0), &FixedAdvance, &mut draws, None);
    };
    // The memory the rows and the frame keep grows here once.
    for step in 0..300 {
        frame(&mut rt, step as f32 * 30.0);
    }
    let made: usize = rt.row_slots(rows).len();
    let spent: usize = allocations(|| {
        for step in 300..600 {
            frame(&mut rt, step as f32 * 30.0);
        }
    });
    assert_eq!(spent, 0, "300 frames of scrolling");
    assert_eq!(rt.row_slots(rows).len(), made, "no row was made");
    let shown: Vec<NodeId> = rt.list_rows(&page, list);
    assert!(shown.iter().all(|row| matches!(rt.item_key(&page, *row), Some(ItemKey::Str(key)) if key.as_str() > "p00500")), "the rows show the items there");
}
