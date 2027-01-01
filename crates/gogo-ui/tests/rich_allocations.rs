//! Count of heap allocations a rich text written again costs: code fills
//! its own buffer again (`RichText::clear`) and the page copies it into
//! the label's own rich text (`Runtime::set_rich`).
//!
//! The allocator counts per thread, so the tests run side by side.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use gogo_ui::draw::Draw;
use gogo_ui::layout::RectEpx;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, FixedAdvance, KeptFrame, NodeId, Page, RichText, Runtime, TextFormat, prop};

thread_local! {
    /// Allocations of this thread since a count was started; `None`
    /// outside a count.
    static COUNT: Cell<Option<usize>> = const { Cell::new(None) };
}

/// The system allocator, counting the allocations of a thread that asked.
///
/// Needed because "a write allocates nothing" is a statement about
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

/// Fills `text` again with a sentence that names `file` in `link`'s format.
fn fill(text: &mut RichText, file: &str, link: &TextFormat) {
    text.clear();
    text.push("Saved to ");
    text.push_with(file, link);
    text.push(" just now");
}

/// A buffer filled again and written again to its label, with a frame
/// between the writes, 100 times: no allocation after the first two
/// writes.
///
/// Red when `RichText::clear` lets go of its room, when `set_rich` adds a
/// rich text to the page instead of writing the label's own in place, or
/// when a write of the label's `text=` is kept beside the last one.
#[test]
fn a_rich_text_filled_and_written_again_allocates_nothing() {
    let compiled = gogo_ui::compile("View v { Label words text=\"plain\" }", &|_: &str| None::<String>);
    assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let mut page: Page = compiled.page;
    let words: NodeId = page.find("words").expect("words");
    let mut rt: Runtime = Runtime::new(&page);
    let screen: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 300.0);
    let mut kept: KeptFrame = KeptFrame::fresh(&page, gogo_ui::resolve(&page, &rt), screen, &FixedAdvance);
    let mut draws: Vec<Draw> = Vec::new();
    let link: TextFormat = TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x2060FF)), is_underlined: true, ..TextFormat::PLAIN };
    let mut text: RichText = RichText::new();
    // The first two writes make the room: the first adds the label's
    // rich text to the page, the second is the first written in place
    // and gives room to the list of texts rewritten in a frame.
    for file in ["a much longer name.md", "notes.md"] {
        fill(&mut text, file, &link);
        rt.set_rich(&mut page, words, text.as_rich_str());
        draws.clear();
        kept.frame_retained(&mut rt, &mut page, screen, &FixedAdvance, &mut draws, None);
    }
    for round in 0..100 {
        let file: &str = if round % 2 == 0 { "draft.md" } else { "notes.md" };
        let count: usize = allocations(|| {
            fill(&mut text, file, &link);
            rt.set_rich(&mut page, words, text.as_rich_str());
        });
        assert_eq!(count, 0, "round {round}: a fill and a write allocate nothing");
        draws.clear();
        kept.frame_retained(&mut rt, &mut page, screen, &FixedAdvance, &mut draws, None);
        assert_eq!(page.rich_texts.len(), 1, "one rich text for the label");
    }
    assert_eq!(rt.text_of(&page, words), Some("Saved to notes.md just now"));
}

/// A Document scrolled past blocks of code with buttons over them, back and
/// forth: no allocation once as many were in view as ever are.
///
/// Red when a row of buttons is laid out into tables of its own each frame, or
/// a block that comes into view makes a row though one is free.
#[cfg(feature = "markdown")]
#[test]
fn a_scroll_past_code_with_buttons_allocates_nothing() {
    let compiled = gogo_ui::compile("View v {\n Document talk height=300 {\n  template CodeBlock {\n   Row halign=right, spacing=4 {\n    Button copy text=\"Copy\", on:activate=CopyCode\n    Button run text=\"Run\", on:activate=RunCode\n   }\n  }\n }\n}", &|_: &str| None::<String>);
    assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let mut page: Page = compiled.page;
    let talk: NodeId = page.find("talk").expect("talk");
    let mut rt: Runtime = Runtime::new(&page);
    let text: String = (0..30).map(|at| format!("Step {at}:\n\n```sh\nmake {at}\n```\n\n")).collect();
    rt.set_markdown(&mut page, talk, &text);
    let screen: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 300.0);
    let mut kept: KeptFrame = KeptFrame::default();
    let mut draws: Vec<Draw> = Vec::new();
    let mut frame_at = |y: f32| {
        rt.set_scroll(talk, gogo_ui::PointEpx { x: gogo_ui::Epx::ZERO, y: gogo_ui::Epx(y) });
        kept.frame_retained(&mut rt, &mut page, screen, &FixedAdvance, &mut draws, None);
    };
    for round in 0..3 {
        for step in 0..100 {
            let count: usize = allocations(|| frame_at(step as f32 * 10.0));
            // The first two rounds lay every block out, make the rows and the
            // room for a jump back to the top.
            assert!(round < 2 || count == 0, "round {round}, step {step}: {count} allocations");
        }
    }
}

/// A page with a sentence (`text=rich"…"`) draws a steady frame with no
/// allocation, and builds the sentence again for a `Run`'s new format
/// with none, once it has been built in each format before.
///
/// Red when the frame road builds a sentence that did not change, or a
/// sentence built again lets go of its room.
#[test]
fn a_sentence_built_again_allocates_nothing() {
    let compiled = gogo_ui::compile("View v { Label saved text=rich\"Saved to **now** in [your docs](docs)\" { Run docs underline=true } }", &|_: &str| None::<String>);
    assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let mut page: Page = compiled.page;
    let docs: NodeId = page.find("docs").expect("docs");
    let mut rt: Runtime = Runtime::new(&page);
    let screen: RectEpx = RectEpx::new(0.0, 0.0, 400.0, 300.0);
    let mut kept: KeptFrame = KeptFrame::default();
    let mut draws: Vec<Draw> = Vec::new();
    let (red, blue): (Color_Straight_Srgb_4xU8_RGBA, Color_Straight_Srgb_4xU8_RGBA) = (Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000), Color_Straight_Srgb_4xU8_RGBA::opaque(0x2060FF));
    // The first frames make the room: the sentence in each format, the
    // lists a write and a frame are noted in.
    for color in [red, blue, red, blue] {
        rt.set_prop(docs, prop::FONT_COLOR, color);
        draws.clear();
        kept.frame_retained(&mut rt, &mut page, screen, &FixedAdvance, &mut draws, None);
    }
    let steady: usize = allocations(|| {
        draws.clear();
        kept.frame_retained(&mut rt, &mut page, screen, &FixedAdvance, &mut draws, None);
    });
    assert_eq!(steady, 0, "a steady frame");
    for round in 0..20 {
        let color: Color_Straight_Srgb_4xU8_RGBA = if round % 2 == 0 { red } else { blue };
        let count: usize = allocations(|| {
            rt.set_prop(docs, prop::FONT_COLOR, color);
            draws.clear();
            kept.frame_retained(&mut rt, &mut page, screen, &FixedAdvance, &mut draws, None);
        });
        assert_eq!(count, 0, "round {round}: a Run's new format");
    }
    let rich = rt.rich_of(&page, page.find("saved").expect("saved")).expect("a rich text");
    assert_eq!(rich.text(), "Saved to now in your docs");
}
