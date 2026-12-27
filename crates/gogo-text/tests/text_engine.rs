//! The text engine on real fonts: it measures, wraps, shapes and
//! rasterizes Roboto, takes more faces by key, scans the OS fonts, and
//! puts emoji in the color atlas.
//!
//! Needed as a file of its own, outside `src`, because every test here
//! reads the Roboto files in `assets/Fonts` at the top of the repository,
//! and a crates.io package does not carry them. `Cargo.toml` leaves this
//! file out of the package (`exclude`), so `cargo test` on a downloaded
//! package runs only what the package can feed.

use gogo_text::{ATLAS_GLYPH_MAX_PX, ATLAS_PAGE_SIDE, ATLAS_PAGES_KEPT, Atlas, AtlasPart, AtlasSent, BIG_GLYPH_KEPT_BYTES, BigGlyph, BigGlyphId, COLOR_ATLAS_PAGE_SIDE, CUT_TEXTS_KEPT, EpxMeasure, GROUPS_FROM_BYTES, LAYOUTS_KEPT, LAYOUT_KEPT_FROM_BYTES, LAYOUT_TEXT_BYTES_KEPT, FaceMetrics, GlyphQuad, HostColorGlyph, TextEngine, TextPx, TextWork, styled_key};
use gogo_ui::{Epx, FontKey, Px, PxPerEpx, SizeEpx, SizePx};
use gogo_ui::layout::TextMeasure;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};
use std::path::Path;

/// The tests' allocator: counts a thread's allocations of about one
/// size while that thread asks (`copies_of`).
///
/// Needed to prove a font's bytes are not copied: a copy of a file is
/// one allocation of the file's size.
///
/// Counts per thread, because cargo runs this file's tests at the same
/// time.
struct CopyWatch;

thread_local! {
    /// Size watched for on this thread; 0 while nobody asks.
    static WATCHED_BYTES: Cell<usize> = const { Cell::new(0) };
    static COPIES_SEEN: Cell<usize> = const { Cell::new(0) };
}

#[global_allocator]
static COPY_WATCH: CopyWatch = CopyWatch;

fn note_allocation(bytes: usize) {
    let _ = WATCHED_BYTES.try_with(|watched| {
        let wanted: usize = watched.get();
        if wanted != 0 && bytes >= wanted && bytes < wanted + wanted / 8 {
            let _ = COPIES_SEEN.try_with(|seen| seen.set(seen.get() + 1));
        }
    });
}

unsafe impl GlobalAlloc for CopyWatch {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note_allocation(layout.size());
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note_allocation(new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

/// Count of allocations `work` makes on this thread that could hold a
/// copy of `bytes` bytes: that size, or up to an eighth more.
fn copies_of(bytes: usize, work: impl FnOnce()) -> usize {
    COPIES_SEEN.with(|seen| seen.set(0));
    WATCHED_BYTES.with(|watched| watched.set(bytes));
    work();
    WATCHED_BYTES.with(|watched| watched.set(0));
    COPIES_SEEN.with(|seen| seen.get())
}

/// A font's bytes are kept as handed in: bytes compiled into the
/// program stay where they are, and a file read moves in.
///
/// Red when an add copies: a program with its fonts compiled in then
/// holds each font twice (3.6 MB more for 34 files).
#[test]
fn a_fonts_bytes_are_not_copied() {
    static REGULAR: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf"));
    static BOLD: &[u8] = include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Bold.ttf"));
    assert_eq!(copies_of(BOLD.len(), || drop(BOLD.to_vec())), 1, "the watch sees a copy of the file");

    // The engine's first fonts, compiled in.
    let mut made: Option<TextEngine> = None;
    assert_eq!(copies_of(REGULAR.len(), || made = Some(TextEngine::new([("regular", REGULAR)]))), 0, "no copy of a page font at the engine's start");
    let mut e: TextEngine = made.expect("made above");
    assert!(e.has_face("regular"));

    // A face added later, compiled in.
    let mut heavy: Option<FontKey> = None;
    assert_eq!(copies_of(BOLD.len(), || heavy = e.add_face("Heavy", BOLD)), 0, "no copy of a face added from compiled-in bytes");
    assert!(heavy.is_some(), "the bytes hold a face");
    let regular_w = e.measure("The quick brown fox", px(24.0), None, None).w;
    let heavy_w = e.measure("The quick brown fox", px(24.0), None, Some("Heavy")).w;
    assert!((regular_w - heavy_w).abs() > Px(1.0), "the face shapes from those bytes: {regular_w} vs {heavy_w}");

    // A file read: its `Vec` moves in.
    let light: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Light.ttf")).expect("font");
    let light_len: usize = light.len();
    let mut light_key: Option<FontKey> = None;
    assert_eq!(copies_of(light_len, || light_key = e.add_face("Light", light)), 0, "no copy of a face added from a file read");
    assert!(light_key.is_some(), "the file holds a face");
}

/// A run that fills a page of the letters' atlas goes on on a new page:
/// it is shaped once, no letter is drawn twice, and a text shown before
/// keeps its kept shape and its letters' places.
///
/// Red when a full atlas doubles: every text is shaped again and every
/// letter on screen drawn again, 20 to 40 ms in one frame on an old
/// phone.
#[test]
fn a_run_that_fills_a_page_goes_on_on_a_new_page() {
    let mut e = engine();
    let before: Vec<GlyphQuad> = e.shape("Save changes?", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let (shaped, work, font_size) = run_that_fills_the_first_page(&mut e);
    assert_eq!((work.pages_added, work.pages_emptied, work.shapes_to_draw), (1, 0, 1), "one page more, the run shaped once: {work:?}");
    assert!(work.letters_drawn <= ALPHABET.len() as u32, "no letter drawn twice: {work:?}");
    assert!(shaped.iter().any(|quad| quad.page == 1), "the run goes on on the new page");
    e.take_work();
    let after: Vec<GlyphQuad> = e.shape("Save changes?", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!(e.take_work(), TextWork::default(), "the text shown before costs a lookup");
    let places = |quads: &[GlyphQuad]| -> Vec<([f32; 4], u32)> { quads.iter().map(|quad| (quad.uv, quad.page)).collect() };
    assert_eq!(places(&after), places(&before), "its letters where they were, on the first page");
    // Shaped again past the cache: the box width is part of the cache
    // key and moves no glyph of a start-aligned line.
    let again: Vec<GlyphQuad> = e.shape(ALPHABET, px(font_size), None, None, Px(0.0), Px(0.0), Px(100_001.0), 0);
    assert_eq!(places(&again), places(&shaped), "the run that started the page, shaped whole");
}

/// Past `ATLAS_PAGES_KEPT` pages, a glyph that needs room empties the
/// page used longest ago: the texts on it are shaped and drawn again
/// when next shown. A page a text of the frame being drawn uses is never
/// emptied: when every page is in use, the atlas gets one more.
///
/// Red when a page in use is emptied: the frame shows letters from the
/// glyphs packed over them. Red when no page is ever emptied: a session
/// that shows many fonts keeps every letter it drew.
#[test]
fn past_the_kept_pages_the_page_used_longest_ago_is_emptied() {
    /// Shapes the alphabet at `font_size`, makes the size a pixel
    /// smaller, and keeps the run's size for each page its letters are on
    /// (`size_on_page`).
    ///
    /// Returns the run's work.
    fn show_next_size(e: &mut TextEngine, font_size: &mut f32, size_on_page: &mut Vec<f32>) -> TextWork {
        assert!(*font_size > 30.0, "the precondition: the sizes fill the pages");
        e.take_work();
        for quad in e.shape(ALPHABET, px(*font_size), None, None, Px(0.0), Px(0.0), Px(100_000.0), 0) {
            size_on_page.resize(size_on_page.len().max(quad.page as usize + 1), 0.0);
            size_on_page[quad.page as usize] = *font_size;
        }
        *font_size -= 1.0;
        e.take_work()
    }
    let mut e = engine();
    e.start_frame();
    e.shape("Hello", px(24.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    // One frame per size of the alphabet, each showing that size only.
    let mut size_on_page: Vec<f32> = Vec::new();
    let mut font_size: f32 = 120.0;
    while e.atlas().page_count() < ATLAS_PAGES_KEPT {
        e.start_frame();
        show_next_size(&mut e, &mut font_size, &mut size_on_page);
    }
    loop {
        e.start_frame();
        let work: TextWork = show_next_size(&mut e, &mut font_size, &mut size_on_page);
        assert_eq!(work.pages_added, 0, "past the kept pages no page is added while one is unused: {work:?}");
        if work.pages_emptied > 0 {
            assert_eq!(work.pages_emptied, 1);
            break;
        }
    }
    assert_eq!(e.atlas().page_count(), ATLAS_PAGES_KEPT);
    assert!(size_on_page[0] == font_size + 1.0, "the new letters went on the page used longest ago: the first");
    e.start_frame();
    e.take_work();
    e.shape("Hello", px(24.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let work: TextWork = e.take_work();
    assert!(work.shapes_to_draw == 1 && work.letters_drawn >= 4, "the text on the emptied page is shaped and drawn again: {work:?}");
    // A text on the third page has no letter on the emptied one.
    e.shape(ALPHABET, px(size_on_page[2]), None, None, Px(0.0), Px(0.0), Px(100_000.0), 0);
    assert_eq!(e.take_work(), TextWork::default(), "a text on another page keeps its kept shape");

    // A frame that shows a text on every page, then needs room: a page
    // more, none emptied. Once with the texts' kept shapes, once with
    // each text shaped anew (another box width), finding its letters
    // drawn: both ways tell the engine the pages are in use.
    for (box_w, way) in [(100_000.0, "kept shapes"), (100_002.0, "texts shaped anew")] {
        e.start_frame();
        for size in size_on_page.clone() {
            e.shape(ALPHABET, px(size), None, None, Px(0.0), Px(0.0), Px(box_w), 0);
        }
        let pages: usize = e.atlas().page_count();
        loop {
            let work: TextWork = show_next_size(&mut e, &mut font_size, &mut size_on_page);
            assert_eq!(work.pages_emptied, 0, "{way}: no page this frame uses is emptied: {work:?}");
            if work.pages_added > 0 {
                break;
            }
        }
        assert_eq!(e.atlas().page_count(), pages + 1, "{way}");
    }
}

/// A right-to-left line in a wide box starts at the box's left edge
/// like a Latin one, and `halign` still moves it: centre and end land
/// where they would for Latin text, not twice as far. Red when
/// the layout library's default stands: the Arabic word sits against
/// the right edge of the wrap width. Ignored unless asked for: it needs an
/// OS font with Arabic letters, which a bare test machine may not
/// have (see `engine_with_emoji`).
#[test]
#[ignore = "needs an OS font with Arabic letters: run with --include-ignored on Windows"]
fn a_right_to_left_line_starts_at_the_left_edge_and_halign_still_moves_it() {
    let mut e = engine();
    e.load_system_fonts(); // the desktop's Arabic face (Arial / Segoe UI)
    assert!(e.has_glyph('ع'), "precondition: an Arabic face");
    let span = |q: &[GlyphQuad]| -> (Px, Px) { (q.iter().map(|g| g.x).fold(Px(f32::MAX), Px::min), q.iter().map(|g| g.x + g.w).fold(Px(f32::MIN), Px::max)) };
    let box_w: Px = Px(600.0);
    let (left, right) = span(&e.shape("عربي", px(40.0), Some(box_w), None, Px(0.0), Px(0.0), box_w, 0));
    assert!(left < Px(20.0), "start = the left edge: {left}..{right}");
    let w: Px = right - left;
    let (c_left, _) = span(&e.shape("عربي", px(40.0), Some(box_w), None, Px(0.0), Px(0.0), box_w, 1));
    assert!((c_left - (box_w - w) / 2.0).abs() < Px(20.0), "centred once: {c_left} for width {w}");
    let (_, e_right) = span(&e.shape("عربي", px(40.0), Some(box_w), None, Px(0.0), Px(0.0), box_w, 2));
    assert!((e_right - box_w).abs() < Px(20.0) && e_right <= box_w + Px(2.0), "end = the right edge: {e_right}");
    let (l_left, _) = span(&e.shape("English", px(40.0), Some(box_w), None, Px(0.0), Px(0.0), box_w, 0));
    assert!(l_left < Px(20.0), "Latin unchanged: {l_left}");
}

fn engine() -> TextEngine {
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("font");
    TextEngine::new([("assets/Fonts/Roboto Regular.ttf", bytes)])
}

const ALPHABET: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz";

/// Shapes the alphabet at 120 px, then a pixel smaller each time, until
/// one run fills the first page of the letters' atlas and starts a
/// second.
///
/// Needed by the tests of a full page. Letters of 120 px are the biggest
/// that still go into the atlas: a bigger one is a big glyph and fills
/// nothing.
///
/// Returns the quads of the run that started the second page, that
/// run's work, and its font size.
fn run_that_fills_the_first_page(e: &mut TextEngine) -> (Vec<GlyphQuad>, TextWork, f32) {
    for font_size in (40..=120).rev().map(|size| size as f32) {
        let pages: usize = e.atlas().page_count().max(1);
        e.take_work();
        let quads: Vec<GlyphQuad> = e.shape(ALPHABET, px(font_size), None, None, Px(0.0), Px(0.0), Px(100_000.0), 0);
        assert!(quads.iter().all(|quad| quad.big_glyph.is_none()), "the precondition: letters of {font_size} px go into the atlas");
        if e.atlas().page_count() > pages {
            return (quads, e.take_work(), font_size);
        }
    }
    panic!("the first page fills before the sizes run out");
}

/// Text of `font_size` device pixels on a screen with 1 device pixel per
/// epx: the line gap is 1 pixel.
fn px(font_size: f32) -> TextPx {
    TextPx::from_epx(Epx(font_size), PxPerEpx::ONE)
}

/// Roboto plus Windows' Segoe UI Emoji as a fallback face (a color
/// face: COLRv0 layers swash paints itself).
///
/// Needed by the emoji tests, which are `#[ignore]` for that reason:
/// the file exists on Windows only, and a test that returned early
/// elsewhere would count as passed without having run. A Windows host
/// runs them with `cargo test -p gogo-text -- --include-ignored`.
fn engine_with_emoji() -> TextEngine {
    let segoe = Path::new("C:/Windows/Fonts/seguiemj.ttf");
    let mut e = engine();
    assert!(e.add_fallback_font_file(segoe), "this test needs {}", segoe.display());
    e
}

/// The color atlas texel at the top-left of `q`'s slot, RGBA.
fn color_texel_of(e: &TextEngine, q: &GlyphQuad) -> [u8; 4] {
    let (atlas, side): (&[u8], u32) = (e.color_atlas().page(q.page as usize), e.color_atlas().side());
    let (x, y, _, _) = page_rect(e.color_atlas(), q);
    let i = (y * side as usize + x) * 4;
    [atlas[i], atlas[i + 1], atlas[i + 2], atlas[i + 3]]
}

/// The texels `q` covers in its page, `(x0, y0, x1, y1)`, the ends
/// past the last: its uv is into the page's sheet (`Atlas::page_place`).
fn page_rect(atlas: &Atlas, q: &GlyphQuad) -> (usize, usize, usize, usize) {
    let (_, page_x, page_y): (usize, u32, u32) = atlas.page_place(q.page as usize);
    let sheet_side: f32 = atlas.sheet_side() as f32;
    let texel = |uv: f32, page_start: u32| -> usize { ((uv * sheet_side).round() as u32 - page_start) as usize };
    (texel(q.uv[0], page_x), texel(q.uv[1], page_y), texel(q.uv[2], page_x), texel(q.uv[3], page_y))
}

/// An emoji of a color face lands in the COLOR atlas with its own
/// colors (`color: true`, texels that are not gray), a letter beside
/// it in the coverage atlas; both atlases have a part to send. Red when the
/// rasterizer keeps coverage masks only: every other glyph is dropped,
/// and the user sees a box for each emoji.
#[test]
#[ignore = "needs Windows' Segoe UI Emoji font: run with --include-ignored on Windows"]
fn an_emoji_lands_in_the_color_atlas_beside_the_letters() {
    let mut e: TextEngine = engine_with_emoji();
    assert_eq!((e.atlas().page_count(), e.color_atlas().page_count()), (0, 0), "nothing packed yet");
    let quads: Vec<GlyphQuad> = e.shape("a😀", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!(quads.len(), 2, "{quads:?}");
    assert!(!quads[0].color, "the letter: coverage atlas");
    assert!(quads[1].color, "the emoji: color atlas");
    assert!(quads[1].w > Px(20.0) && quads[1].h > Px(20.0), "an emoji at 40 px is a real box: {:?}", quads[1]);
    assert!(!e.atlas().part_to_send(0, AtlasSent::default()).0.is_empty() && !e.color_atlas().part_to_send(0, AtlasSent::default()).0.is_empty());
    // Somewhere in the emoji's slot a texel is opaque and colored.
    let (atlas, side): (&[u8], u32) = (e.color_atlas().page(quads[1].page as usize), e.color_atlas().side());
    let (x0, y0, x1, y1) = page_rect(e.color_atlas(), &quads[1]);
    let colored = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).any(|(x, y)| {
        let i = (y * side as usize + x) * 4;
        let (r, g, b, a) = (atlas[i], atlas[i + 1], atlas[i + 2], atlas[i + 3]);
        // swash's layered coverage tops out a hair under 255.
        a >= 250 && (r != g || g != b)
    });
    assert!(colored, "the slot holds the emoji's own colors");
}

/// With a host painter installed, an emoji is painted by the host
/// (its raster lands in the color atlas, placed by its left/top), a
/// letter still by swash, and a host that declines (`None`) leaves
/// the emoji to swash. The painter runs once per (cluster, size).
#[test]
#[ignore = "needs Windows' Segoe UI Emoji font: run with --include-ignored on Windows"]
fn the_host_paints_an_emoji_when_it_has_one() {
    let mut e: TextEngine = engine_with_emoji();
    let asked: std::rc::Rc<RefCell<Vec<(String, Px)>>> = std::rc::Rc::new(RefCell::new(Vec::new()));
    let log = asked.clone();
    e.set_host_color_glyph_painter(Some(Box::new(move |cluster: &str, px: Px| {
        log.borrow_mut().push((cluster.to_string(), px));
        // A 6×6 solid green square sitting 2 px right of the pen, 5 above the baseline.
        (cluster == "😀").then(|| HostColorGlyph { width: 6, height: 6, left: 2, top: 5, rgba: [0, 255, 0, 255].repeat(36) })
    })));
    let quads: Vec<GlyphQuad> = e.shape("a😀", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!(quads.len(), 2, "{quads:?}");
    assert!(!quads[0].color, "the letter: swash, coverage atlas");
    assert_eq!(asked.borrow().as_slice(), &[("😀".to_string(), Px(40.0))], "asked once, the cluster text and the px size");
    assert!(quads[1].color);
    assert_eq!((quads[1].w, quads[1].h), (Px(6.0), Px(6.0)), "the host's raster size");
    assert_eq!(color_texel_of(&e, &quads[1]), [0, 255, 0, 255], "the host's pixels");
    // The second shape of the same run is served from the cache.
    let _ = e.shape("a😀", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!(asked.borrow().len(), 1, "no second ask for a cached run");
    // The quad sits `left` px right of the pen and `top` px above the
    // baseline: against a painter that reports (0, 0), it is 2 right
    // and 5 up. A new painter repaints (the old slots are dropped).
    e.set_host_color_glyph_painter(Some(Box::new(|_: &str, _: Px| Some(HostColorGlyph { width: 6, height: 6, left: 0, top: 0, rgba: [0, 0, 255, 255].repeat(36) }))));
    let at_pen: Vec<GlyphQuad> = e.shape("a😀", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!((quads[1].x - at_pen[1].x, quads[1].y - at_pen[1].y), (Px(2.0), Px(-5.0)), "{quads:?} vs {at_pen:?}");
    assert_eq!(color_texel_of(&e, &at_pen[1]), [0, 0, 255, 255], "the new painter's pixels");
    // A host that declines leaves the emoji to swash.
    e.set_host_color_glyph_painter(Some(Box::new(|_: &str, _: Px| None)));
    let declined: Vec<GlyphQuad> = e.shape("a😀", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert!(declined[1].color && declined[1].w > Px(20.0), "swash's own raster: {declined:?}");
}

/// A host raster that fills a page of the emoji atlas goes on on a new
/// page, as letters do (`a_run_that_fills_a_page_goes_on_on_a_new_page`):
/// the run is shaped once, and each emoji's uv is into its own page.
#[test]
#[ignore = "needs Windows' Segoe UI Emoji font: run with --include-ignored on Windows"]
fn a_host_emoji_that_fills_an_emoji_page_goes_on_on_a_new_page() {
    let mut e: TextEngine = engine_with_emoji();
    e.set_host_color_glyph_painter(Some(Box::new(|_: &str, _: Px| Some(HostColorGlyph { width: 120, height: 120, left: 0, top: 120, rgba: [255, 0, 0, 255].repeat(120 * 120) }))));
    e.take_work();
    // Sixteen 120-px squares fill a page 512 a side, four to a shelf:
    // the last four go on a second page. (A bigger square is a big glyph
    // and goes into no atlas.)
    let quads: Vec<GlyphQuad> = e.shape("\u{1F600}\u{1F601}\u{1F602}\u{1F603}\u{1F604}\u{1F605}\u{1F606}\u{1F607}\u{1F608}\u{1F609}\u{1F60A}\u{1F60B}\u{1F60C}\u{1F60D}\u{1F60E}\u{1F60F}\u{1F610}\u{1F611}\u{1F612}\u{1F613}", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let work: TextWork = e.take_work();
    assert_eq!((work.pages_added, work.shapes_to_draw), (2, 1), "the first page and one more, the run shaped once: {work:?}");
    assert_eq!((e.color_atlas().page_count(), e.color_atlas().side()), (2, COLOR_ATLAS_PAGE_SIDE));
    assert_eq!(quads.len(), 20, "{quads:?}");
    assert!(quads[..16].iter().all(|q| q.page == 0) && quads[16..].iter().all(|q| q.page == 1), "sixteen on the first page, four on the second: {quads:?}");
    for q in &quads {
        assert!(q.color && q.big_glyph.is_none());
        assert_eq!(color_texel_of(&e, q), [255, 0, 0, 255], "every slot is into its own page: {q:?}");
    }
}

/// Past `ATLAS_PAGES_KEPT` pages of emoji, the page used longest ago is
/// emptied as a letters' page is
/// (`past_the_kept_pages_the_page_used_longest_ago_is_emptied`): an emoji
/// on it is shaped and painted again when next shown.
///
/// Red when an emptied emoji page keeps the kept shapes or the host's
/// slots on it: the emoji is drawn from texels other emoji were packed
/// over.
#[test]
#[ignore = "needs Windows' Segoe UI Emoji font: run with --include-ignored on Windows"]
fn past_the_kept_pages_an_emoji_page_used_longest_ago_is_emptied() {
    let mut e: TextEngine = engine_with_emoji();
    let painted: std::rc::Rc<std::cell::Cell<u32>> = std::rc::Rc::new(std::cell::Cell::new(0));
    let count = painted.clone();
    e.set_host_color_glyph_painter(Some(Box::new(move |_: &str, _: Px| {
        count.set(count.get() + 1);
        Some(HostColorGlyph { width: 120, height: 120, left: 0, top: 120, rgba: [255, 0, 0, 255].repeat(120 * 120) })
    })));
    e.start_frame();
    e.shape("\u{1F600}", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    // Sixteen 120-px squares fill a page: each frame shows sixteen emoji
    // at a new size, a page each, until one is emptied.
    let sixteen: String = (0x1F600..0x1F610).filter_map(char::from_u32).collect();
    let mut font_size: f32 = 40.0;
    loop {
        assert!(font_size < 50.0, "the precondition: the sizes fill the pages");
        e.start_frame();
        e.take_work();
        e.shape(&sixteen, px(font_size), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
        font_size += 1.0;
        let work: TextWork = e.take_work();
        if work.pages_emptied > 0 {
            assert_eq!(work.pages_added, 0, "{work:?}");
            break;
        }
    }
    assert_eq!(e.color_atlas().page_count(), ATLAS_PAGES_KEPT);
    e.start_frame();
    e.take_work();
    let painted_before: u32 = painted.get();
    e.shape("\u{1F600}", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!((e.take_work().shapes_to_draw, painted.get() - painted_before), (1, 1), "the emoji on the emptied page is shaped and painted again");

    // A frame that shows the kept shapes of every page, then needs room:
    // a page more, none emptied. The sixteen of the three sizes before
    // are each on a page of their own, the one emoji on the fourth.
    e.start_frame();
    for size in [font_size - 3.0, font_size - 2.0, font_size - 1.0] {
        e.shape(&sixteen, px(size), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    }
    e.shape("\u{1F600}", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    e.take_work();
    e.shape(&sixteen, px(font_size), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let work: TextWork = e.take_work();
    assert_eq!((work.pages_added, work.pages_emptied), (1, 0), "no page this frame uses is emptied: {work:?}");
    assert_eq!(e.color_atlas().page_count(), ATLAS_PAGES_KEPT + 1);
}

/// A fallback file serves the glyphs no page font has: Roboto has no
/// Arabic, Windows' Arial does. The face gets no key, a missing file
/// is a false, and the measure cache is dropped so a label measured
/// as boxes is measured again. Ignored unless asked for: Arial is a
/// Windows file (see `engine_with_emoji`).
#[test]
#[ignore = "needs Windows' Arial font: run with --include-ignored on Windows"]
fn a_fallback_file_serves_glyphs_no_page_font_has() {
    let arial = Path::new("C:/Windows/Fonts/arial.ttf");
    assert!(arial.exists(), "this test needs {}", arial.display());
    let mut e = engine();
    assert!(!e.has_glyph('س'), "Roboto has no Arabic");
    let boxes_w: Px = e.measure("سلام", px(20.0), None, None).w;
    assert!(e.add_fallback_font_file(arial));
    assert!(e.has_glyph('س'));
    assert!(!e.has_face("C:/Windows/Fonts/arial.ttf"), "a fallback face has no key");
    let glyphs_w: Px = e.measure("سلام", px(20.0), None, None).w;
    assert_ne!(boxes_w, glyphs_w, "the measure cache was dropped");
    assert!(!e.add_fallback_font_file(Path::new("C:/Windows/Fonts/no-such-font.ttf")));
}

/// The Roboto faces' metrics as the files carry them (the layout
/// contract reads them, never a fitted constant).
#[test]
fn roboto_faces_carry_their_metrics() {
    for name in ["Roboto Regular", "Roboto Light", "Roboto Medium", "Roboto Bold"] {
        let path = format!("{}/../../assets/Fonts/{name}.ttf", env!("CARGO_MANIFEST_DIR"));
        let bytes = std::fs::read(&path).expect("font");
        let e = TextEngine::new([(name, bytes)]);
        let m = e.metrics(None);
        println!("{name}: ascent {} descent {} upem {} -> 24px {} 28px {} 36px {} 48px {}", m.ascent, m.descent, m.units_per_em, m.font_height(Px(24.0)), m.font_height(Px(28.0)), m.font_height(Px(36.0)), m.font_height(Px(48.0)));
        assert!(m.units_per_em > 0.0);
    }
}

#[test]
fn measures_wraps_and_rasterizes() {
    let mut e = engine();
    let SizePx { w, h } = e.measure("Hello", px(20.0), None, None);
    assert!(w > Px(30.0) && w < Px(70.0), "{w}");
    assert_eq!(h, Px(24.0));
    // Whole-pixel ascent + descent at each size, not a ratio of it.
    let m = e.metrics(None);
    assert_eq!(m.font_height(Px(24.0)), Px(29.0));
    assert_eq!(m.font_height(Px(28.0)), Px(33.0));
    assert_eq!(m.font_height(Px(20.0)), Px(24.0));
    let h2 = e.measure("one two three four five six seven", px(20.0), Some(Px(100.0)), None).h;
    assert!(h2 >= Px(48.0), "{h2}");
    assert_eq!(e.atlas().page_count(), 0, "no letter yet: no page");
    let quads = e.shape("Hi", px(20.0), None, None, Px(10.0), Px(5.0), Px(0.0), 0);
    assert_eq!(quads.len(), 2);
    assert!(quads[0].x >= Px(10.0) && quads[1].x > quads[0].x);
    assert_eq!((e.atlas().page_count(), e.atlas().side(), e.atlas().texel_bytes()), (1, ATLAS_PAGE_SIDE, 1));
    assert!(e.atlas().page(0).iter().any(|b| *b > 128), "the page has ink");
    // The page has a part to send when glyphs are packed into it, none
    // when a text's glyphs are in it already, and the whole of it for a
    // renderer that sent another engine's page.
    let (part, packed): (AtlasPart, AtlasSent) = e.atlas().part_to_send(0, AtlasSent::default());
    assert!(!part.is_empty(), "two glyphs were packed");
    e.shape("Hi", px(20.0), None, None, Px(40.0), Px(5.0), Px(0.0), 0);
    assert!(e.atlas().part_to_send(0, packed).0.is_empty(), "nothing new was packed");
    let mut other = engine();
    other.shape("Hi", px(20.0), None, None, Px(10.0), Px(5.0), Px(0.0), 0);
    assert_eq!(other.atlas().part_to_send(0, packed).0, whole(1024), "a second engine with the same two glyphs");
}

/// A style suffix on the font key is a faux style: bold thickens the
/// outline, italic skews it — the same glyph, its own atlas slot.
#[test]
fn a_style_suffix_fakes_bold_and_italic() {
    let mut e = engine();
    let key = "assets/Fonts/Roboto Regular.ttf";
    let plain = e.glyph("H", Px(24.0), Some(key)).unwrap();
    let bold = e.glyph("H", Px(24.0), Some(&styled_key(key, true, false))).unwrap();
    let italic = e.glyph("H", Px(24.0), Some(&styled_key(key, false, true))).unwrap();
    // 24 px → strokes 1.2 px thicker; the letter grows up from its
    // baseline, two rows of pixels here.
    assert_eq!(bold.h, plain.h + Px(2.0), "bold {bold:?} vs {plain:?}");
    assert_eq!(bold.y + bold.h, plain.y + plain.h, "bold keeps its baseline");
    assert_ne!(bold.uv, plain.uv, "bold is its own slot");
    assert!(italic.w > plain.w, "the skew widens the ink box: {italic:?} vs {plain:?}");
    assert_eq!(e.measure("Hi", px(24.0), None, Some(key)), e.measure("Hi", px(24.0), None, Some(&styled_key(key, true, false))), "bold keeps the advances");
}

/// A faux bold letter grows up from its baseline, its strokes thicker by
/// a share of the size: at 14 px no more than a row of pixels taller.
///
/// Red when bold spreads the drawn pixels out on every side: small
/// letters sink below their baseline and smear, an "e"'s hole filled.
#[test]
fn a_faux_bold_letter_keeps_its_baseline() {
    let mut e = engine();
    let key = "assets/Fonts/Roboto Regular.ttf";
    for ch in ["H", "e", "o", "x"] {
        let plain = e.glyph(ch, Px(14.0), Some(key)).unwrap();
        let bold = e.glyph(ch, Px(14.0), Some(&styled_key(key, true, false))).unwrap();
        assert_eq!(bold.y + bold.h, plain.y + plain.h, "{ch}: bold keeps its baseline: {bold:?} vs {plain:?}");
        assert!(bold.h > plain.h && bold.h <= plain.h + Px(1.0), "{ch}: 0.7 px taller is one row more: {bold:?} vs {plain:?}");
    }
}

/// A face added by key after construction shapes under that key.
#[test]
fn a_face_added_later_shapes_under_its_key() {
    let mut e = engine();
    assert!(!e.has_face("Heavy"));
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Bold.ttf")).expect("font");
    let heavy_key = e.add_face("Heavy", bytes).expect("the file holds a face");
    assert_eq!(heavy_key.as_str(), "Heavy");
    assert!(e.has_face("Heavy") && e.has_face("Heavy#bold"));
    assert_eq!(e.face_key("Heavy"), Some(heavy_key.clone()), "a face added before is found by its key");
    assert_eq!(e.face_key("Heavy#bold"), Some(heavy_key.styled(true, false)), "a style ending is kept");
    assert!(e.face_key("Heavi").is_none(), "no key for a text no face is under");
    let regular = e.measure("The quick brown fox", px(24.0), None, None).w;
    let heavy = e.measure("The quick brown fox", px(24.0), None, Some("Heavy")).w;
    assert!((regular - heavy).abs() > Px(1.0), "a different face measures differently: {regular} vs {heavy}");
    assert!(e.add_face("junk", vec![0, 1, 2, 3]).is_none(), "no face in those bytes");
}

/// `take_work` counts each costly step when it ran, and nothing for a
/// text the engine has seen: a new short text is laid out once to
/// measure it, its draw reads that lay-out, and each of its letters is
/// drawn once.
///
/// Needed so a host can see a text laid out more often than that: every
/// count here is a lookup that found nothing.
#[test]
fn the_work_counts_each_lay_out_each_shape_and_each_letter_drawn() {
    let counts = |work: gogo_text::TextWork| (work.texts_laid_out, work.shapes_to_draw, work.letters_drawn, work.pages_added);
    let mut e = engine();
    assert_eq!(e.take_work(), gogo_text::TextWork::default(), "a new engine did nothing");
    e.measure("Hello", px(24.0), None, None);
    let work = e.take_work();
    assert_eq!(counts(work), (1, 0, 0, 0), "a measure lays the text out and draws no letter");
    assert!(work.seconds_laying_out > 0.0);
    e.shape("Hello", px(24.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let work = e.take_work();
    assert_eq!((work.texts_laid_out, work.lines_broken_again, work.shapes_to_draw, work.pages_added), (0, 0, 1, 1), "the draw reads the measure's lay-out, and its letters make the atlas's first page");
    assert!((4..=5).contains(&work.letters_drawn), "H, e, l, o, and the second l when it sits at another part of a pixel: {}", work.letters_drawn);
    e.measure("Hello", px(24.0), None, None);
    e.shape("Hello", px(24.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!(e.take_work(), gogo_text::TextWork::default(), "a text seen before costs two lookups");
    e.narrowest_wrap("Hello there", px(24.0), None);
    assert_eq!(counts(e.take_work()), (1, 0, 0, 0), "the narrowest width of a text not seen before lays it out");
    // A draw with no measure before it lays the text out itself.
    e.shape("Goodbye", px(24.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let work = e.take_work();
    assert_eq!((work.texts_laid_out, work.shapes_to_draw), (1, 1), "{work:?}");
    // The run that fills the first page: one page more, the text shaped
    // once, no letter drawn twice.
    let (_, work, _) = run_that_fills_the_first_page(&mut e);
    assert!(work.pages_added == 1 && work.shapes_to_draw == 1 && work.letters_drawn <= ALPHABET.len() as u32, "{work:?}");
}

/// The OS scan runs once, names each family once, and a family can
/// become a face. Skips its OS-specific half where the folders are
/// empty (a bare CI box).
#[test]
fn system_fonts_load_once_and_name_families() {
    let mut e = engine();
    assert!(e.system_families().is_empty());
    let n = e.load_system_fonts();
    assert_eq!(e.load_system_fonts(), n, "the second call is a no-op");
    let names = e.system_families().to_vec();
    assert_eq!(names.len(), n);
    let mut sorted = names.clone();
    sorted.dedup();
    assert_eq!(sorted, names, "sorted, no repeats");
    if names.is_empty() {
        eprintln!("SKIP: no system fonts on this box");
        return;
    }
    assert!(e.add_system_face("os", "no such family 0x1234").is_none());
    assert!(e.add_system_face("os", &names[0]).is_some());
    let w = e.measure("Hello", px(24.0), None, Some("os")).w;
    assert!(w > Px(0.0));
}

/// One glyph reports its ink box — what a `TextStretch` maps onto its
/// rect (an ornament font's bubble stretched over a callout).
#[test]
fn glyph_reports_an_ink_box() {
    let mut e = engine();
    let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Bold.ttf")).expect("font");
    assert!(e.add_face("second", bytes).is_some());
    let g = e.glyph("0", Px(100.0), Some("second")).expect("ink");
    assert!(g.w > Px(20.0) && g.h > Px(20.0), "{g:?}");
    assert!(e.glyph(" ", Px(100.0), Some("second")).is_none(), "a space has no ink");
}

/// The top of the ink of each line of a shaped run: the smallest glyph
/// `y` among the glyphs that share a row, rows top to bottom.
fn line_tops(quads: &[GlyphQuad]) -> Vec<Px> {
    let mut tops: Vec<Px> = Vec::new();
    for q in quads {
        if !tops.contains(&q.y) {
            tops.push(q.y);
        }
    }
    tops.sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));
    tops
}

/// The lines of a wrapped label sit one font height plus the line gap
/// apart, and its box is that many lines with a gap between each two:
/// 1 pixel on a screen with 1 device pixel per epx, 3 pixels on a phone
/// with 3.
///
/// Red when the gap is a fixed number of device pixels: on the 1-pixel
/// screen the lines of a wrapped label then sit 3 pixels apart, three
/// times as loose as the same label on the phone.
#[test]
fn the_lines_of_a_wrapped_label_are_one_epx_apart_on_every_screen() {
    let mut e = engine();
    let m: FaceMetrics = e.metrics(None);
    // "H" three times, in a box one "H" wide: three lines, the same glyph
    // on each, so the rows of ink are exactly one line pitch apart.
    for (epx, gap) in [(1.0f32, 1.0f32), (2.0, 2.0), (3.0, 3.0)] {
        let gap: Px = Px(gap);
        let size: TextPx = TextPx::from_epx(Epx(20.0), PxPerEpx(epx));
        assert_eq!(size.line_gap, gap, "at {epx} device pixels per epx");
        let SizePx { w: one_w, h: one_h } = e.measure("H", size, None, None);
        assert_eq!(one_h, m.font_height(size.font_size), "one line has no gap");
        let narrow: Option<Px> = Some(one_w + Px(1.0));
        let h = e.measure("H H H", size, narrow, None).h;
        assert_eq!(h, 3.0 * one_h + 2.0 * gap, "three lines and two gaps at {epx} device pixels per epx");
        let tops: Vec<Px> = line_tops(&e.shape("H H H", size, narrow, None, Px(0.0), Px(0.0), one_w + Px(1.0), 0));
        assert_eq!(tops.len(), 3, "{tops:?}");
        assert_eq!((tops[1] - tops[0], tops[2] - tops[1]), (one_h + gap, one_h + gap), "the rows of ink at {epx} device pixels per epx");
        // The last row of ink ends inside the box the measure gave.
        let one: Vec<GlyphQuad> = e.shape("H", size, None, None, Px(0.0), Px(0.0), Px(0.0), 0);
        assert_eq!(tops[0], one[0].y, "the first line sits where a one-line label's does");
        assert!(tops[2] + one[0].h <= h, "the third line's ink ends at {} in a box {h} tall", tops[2] + one[0].h);
    }
}

/// A label drawn smaller or larger with its box for a moment (a button under
/// a finger, a page that slides in) keeps its one line: its letters are never
/// wider than the box.
///
/// Red when a size is taken to its nearest quarter pixel and not cut down, or
/// cut down to a whole one.
#[test]
fn a_label_scaled_with_its_box_keeps_its_line() {
    let mut e = engine();
    for scaling in [1.0, 1.25, 1.5, 1.75, 2.0, 2.75, 3.5] {
        for text in ["Save to gallery", "Two words", "A sentence long enough that a small part of each letter adds up"] {
            let at_rest: TextPx = TextPx::from_epx(Epx(13.0), PxPerEpx(scaling));
            let SizePx { w, h: _ } = e.measure(text, at_rest, None, None);
            for percent in 50..=150 {
                let factor: f32 = percent as f32 / 100.0;
                let size: TextPx = TextPx::from_epx(Epx(13.0) * factor, PxPerEpx(scaling));
                let one_line: Px = e.metrics(None).font_height(size.font_size);
                let drawn: SizePx = e.measure(text, size, Some(w * factor), None);
                assert_eq!(drawn.h, one_line, "{text:?} at {percent} % of its size, {scaling} pixels per epx");
            }
        }
    }
}

/// A one-line label sits at the same height whatever the line gap is: the
/// gap is space BETWEEN lines, none above the first.
#[test]
fn one_line_sits_the_same_at_every_line_gap() {
    let mut e = engine();
    let at = |e: &mut TextEngine, line_gap: Px| -> Vec<(Px, Px)> { e.shape("Hxg", TextPx { font_size: Px(24.0), line_gap, letter_spacing: Px::ZERO }, None, None, Px(0.0), Px(0.0), Px(0.0), 0).iter().map(|q| (q.x, q.y)).collect() };
    let none: Vec<(Px, Px)> = at(&mut e, Px(0.0));
    assert_eq!(none.len(), 3);
    for line_gap in [1.0, 2.0, 3.0, 4.0] {
        assert_eq!(at(&mut e, Px(line_gap)), none, "a gap of {line_gap}");
    }
}

/// The layout's measure answers in epx for the pixels the renderer will
/// draw: a wrapped label's height is its lines and gaps in device
/// pixels, divided by the scale.
#[test]
fn the_layouts_measure_counts_the_gap_of_its_screen() {
    let engine: RefCell<TextEngine> = RefCell::new(engine());
    let fh_px: Px = engine.borrow().metrics(None).font_height(Px(40.0));
    let measure = EpxMeasure { engine: &engine, px_per_epx: PxPerEpx(2.0), font: None, images: &[] };
    // 20 epx is 40 device pixels here; the gap is 2.
    let SizeEpx { w: one_w, h: one_h } = measure.measure("H", Epx(20.0), None, None);
    assert_eq!(one_h, fh_px / PxPerEpx(2.0));
    let h = measure.measure("H H H", Epx(20.0), Some(one_w + Epx(0.5)), None).h;
    assert_eq!(h, (3.0 * fh_px + 2.0 * Px(2.0)) / PxPerEpx(2.0));
}

/// The narrowest a text folds to is its longest word. `measure` at a wrap
/// width of 0 cannot say it: it breaks between letters.
#[test]
fn the_narrowest_a_text_folds_to_is_its_longest_word() {
    let engine: RefCell<TextEngine> = RefCell::new(engine());
    let measure = EpxMeasure { engine: &engine, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let text = "hello wonderful world";
    let word = measure.measure("wonderful", Epx(15.0), None, None).w;
    let letter = measure.measure(text, Epx(15.0), Some(Epx(0.0)), None).w;
    assert!(letter < word / 3.0, "a wrap width of 0 breaks between letters: {letter} against {word}");
    assert_eq!(measure.narrowest_wrap(text, Epx(15.0), None), word);
    assert_eq!(measure.narrowest_wrap("wonderful", Epx(15.0), None), word, "one word");
    assert_eq!(measure.narrowest_wrap("", Epx(15.0), None), Epx(0.0), "no text");
    // On a screen with two device pixels per epx the answer is still in epx.
    let twice = EpxMeasure { engine: &engine, px_per_epx: PxPerEpx(2.0), font: None, images: &[] };
    assert_eq!(twice.narrowest_wrap(text, Epx(15.0), None), twice.measure("wonderful", Epx(15.0), None, None).w);
}

/// A text of several lines folds to its longest word, whichever line the
/// word is on.
///
/// Needed because a letter's byte positions count from the start of its
/// OWN line. Read against the whole text, the letters of a second line
/// are taken for the letters of the first: a letter under a space counts
/// as a space, and a position inside a character of several bytes ("—")
/// stops the program.
#[test]
fn a_second_line_folds_to_its_own_longest_word() {
    let engine: RefCell<TextEngine> = RefCell::new(engine());
    let measure = EpxMeasure { engine: &engine, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let word = measure.measure("wonderful", Epx(15.0), None, None).w;
    // The first line has spaces where the second has its word.
    assert_eq!(measure.narrowest_wrap("x         \nwonderful", Epx(15.0), None), word, "a word under a line of spaces");
    // The first line's dashes are three bytes each.
    assert_eq!(measure.narrowest_wrap("—— ——\nab wonderful", Epx(15.0), None), word, "a word under a line of long dashes");
}

/// A wrapping label that fills what is left of a Row too narrow for it
/// keeps its longest word whole. Red when the label's smallest width
/// comes from a measure at a wrap width of 0: with Roboto that is one
/// letter, and the label wraps a letter per line.
#[test]
fn a_wrapping_label_in_a_tight_row_keeps_its_longest_word_whole() {
    let engine: RefCell<TextEngine> = RefCell::new(engine());
    let measure = EpxMeasure { engine: &engine, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let c = gogo_ui::compile("View v {\n Row r width=60, halign=left, valign=top {\n Rectangle k width=50, height=10\n Label t text=\"hello wonderful world\", wrap=true, width=fill\n }\n}", &|_| None);
    assert!(!gogo_ui::has_errors(&c.diags), "{:#?}", c.diags);
    let rt = gogo_ui::Runtime::new(&c.page);
    let look = gogo_ui::resolve(&c.page, &rt);
    let rects = gogo_ui::layout(&c.page, &look, gogo_ui::RectEpx { x: Epx(0.0), y: Epx(0.0), w: Epx(400.0), h: Epx(800.0) }, &measure);
    let label = rects[c.page.find("t").unwrap().index()];
    let word = measure.measure("wonderful", Epx(15.0), None, None).w;
    assert_eq!(label.w, word, "as wide as `wonderful`");
    assert_eq!(label.h, measure.measure("hello wonderful world", Epx(15.0), Some(word + Epx(0.01)), None).h, "one word to a line");
}

/// The whole of an atlas page `size` texels a side.
fn whole(size: u32) -> AtlasPart {
    AtlasPart { columns: 0..size, rows: 0..size }
}

/// What a renderer's texture holds of one atlas page: it starts as a new
/// texture does, all zeros, and takes only the part the engine names.
///
/// Needed by the tests of `Atlas::part_to_send`: the part is right when
/// such a copy equals the engine's page after every take.
#[derive(Clone, Default)]
struct PageCopy {
    sent: AtlasSent,
    bytes: Vec<u8>,
}

impl PageCopy {
    /// Copies the part of page `index` of `atlas` this copy lacks.
    ///
    /// Returns the part the engine named.
    fn take(&mut self, atlas: &Atlas, index: usize) -> AtlasPart {
        let (part, sent): (AtlasPart, AtlasSent) = atlas.part_to_send(index, self.sent);
        let (side, texel_bytes): (u32, u32) = (atlas.side(), atlas.texel_bytes());
        if self.bytes.is_empty() {
            self.bytes = vec![0; (side * side * texel_bytes) as usize];
        }
        let page: &[u8] = atlas.page(index);
        for row in part.rows.clone() {
            let (from, to) = (((row * side + part.columns.start) * texel_bytes) as usize, ((row * side + part.columns.end) * texel_bytes) as usize);
            self.bytes[from..to].copy_from_slice(&page[from..to]);
        }
        self.sent = sent;
        part
    }

    /// Whether the copy equals page `index` of `atlas`.
    fn holds(&self, atlas: &Atlas, index: usize) -> bool {
        self.bytes == atlas.page(index)
    }
}

/// A renderer that sends only the part `Atlas::part_to_send` names holds
/// the engine's whole page after each send: nothing for nothing new, what
/// the page holds so far for a new texture, a new letter's own columns of
/// its shelf for a new letter, whole rows when letters start new shelves,
/// the whole page for a texture that holds another page. Red when a
/// texel that changed is not named: the user sees a new letter as an
/// empty box, or cut off.
#[test]
fn a_copy_that_takes_only_the_part_to_send_holds_the_whole_page() {
    let mut e = engine();
    let mut copy = PageCopy::default();
    let shape = |e: &mut TextEngine, text: &str, font_size: f32| {
        e.shape(text, px(font_size), None, None, Px(0.0), Px(0.0), Px(100_000.0), 0);
    };
    shape(&mut e, "Hi", 20.0);
    let first: AtlasPart = copy.take(e.atlas(), 0);
    assert!(first.rows.start == 1 && first.columns.start == 0 && first.texel_count() < 64 * 64, "a new texture: what the page holds so far, below its empty first row, not the whole page, {first:?}");
    assert!(copy.holds(e.atlas(), 0));

    shape(&mut e, "Hi", 20.0);
    assert!(copy.take(e.atlas(), 0).is_empty(), "nothing new was packed");

    shape(&mut e, "o", 20.0);
    let beside: AtlasPart = copy.take(e.atlas(), 0);
    assert!(beside.rows.start == 1 && beside.rows.end < 64, "a new letter beside the first two: rows of their shelf, {beside:?}");
    assert!(beside.columns.start > 0 && beside.columns.end - beside.columns.start < 32, "and its own columns only, {beside:?}");
    assert!(copy.holds(e.atlas(), 0), "the copy after one new letter");

    // A taller letter in the same shelf makes that shelf taller.
    shape(&mut e, "Q", 48.0);
    let taller: AtlasPart = copy.take(e.atlas(), 0);
    assert!(taller.columns.start >= beside.columns.end && taller.rows.start == 1 && taller.rows.end > beside.rows.end, "a taller letter in the same shelf: its columns, down to its foot, {taller:?}");
    assert!(copy.holds(e.atlas(), 0), "the copy after a taller letter");

    // 52 letters at 64 px are wider than the page: they fill the first
    // shelf and start others below it.
    shape(&mut e, ALPHABET, 64.0);
    let over_shelves: AtlasPart = copy.take(e.atlas(), 0);
    assert!(over_shelves.columns == (0..1024) && over_shelves.rows.start == 1, "letters over several shelves: whole rows from the shelf that was being filled, {over_shelves:?}");
    assert!(copy.holds(e.atlas(), 0), "the copy after letters over several shelves");

    shape(&mut e, "?", 64.0);
    let lower: AtlasPart = copy.take(e.atlas(), 0);
    assert!(lower.rows.start > 0 && lower.columns.start > 0 && lower.texel_count() < 128 * 128, "a letter in a shelf below the first: no row of the first shelf and no column sent before, {lower:?}");
    assert!(copy.holds(e.atlas(), 0), "the copy after a letter in a lower shelf");

    let mut second_renderer = PageCopy::default();
    let second_first: AtlasPart = second_renderer.take(e.atlas(), 0);
    assert!(second_first.columns == (0..1024) && second_first.rows.start == 1 && second_first.rows.end < 1024, "a second renderer's new texture: the rows used so far, {second_first:?}");
    assert!(second_renderer.holds(e.atlas(), 0));

    // Another engine's page has the same size and other letters in the
    // same places.
    let mut other = engine();
    shape(&mut other, "xyz", 20.0);
    let mut handed_another_engine: PageCopy = copy.clone();
    assert_eq!(handed_another_engine.take(other.atlas(), 0), whole(1024), "another engine's page: the whole of it");
    assert!(handed_another_engine.holds(other.atlas(), 0));

    run_that_fills_the_first_page(&mut e);
    assert_eq!(e.atlas().page_count(), 2, "the precondition: the first page is full");
    copy.take(e.atlas(), 0);
    assert!(copy.holds(e.atlas(), 0), "the copy of the full first page");
    let mut second_page = PageCopy::default();
    let new_page: AtlasPart = second_page.take(e.atlas(), 1);
    assert!(!new_page.is_empty() && new_page != whole(1024), "a new page: what it holds so far, not the whole of it, {new_page:?}");
    assert!(second_page.holds(e.atlas(), 1));

    shape(&mut e, "#", 20.0);
    assert!(copy.take(e.atlas(), 0).is_empty(), "a new letter on the second page: nothing of the first");
    let on_new_page: AtlasPart = second_page.take(e.atlas(), 1);
    assert!(!on_new_page.is_empty() && on_new_page.texel_count() < 64 * 64, "its own part of the second page, {on_new_page:?}");
    assert!(second_page.holds(e.atlas(), 1), "the copy after a letter on the second page");
}

/// A page emptied for new glyphs is a page the renderer's texture does
/// not hold: the next send is the whole of it, and the copy then equals
/// it. Red when only the new letters are named: the texture keeps the
/// letters of the page before, under quads that point elsewhere now.
#[test]
fn an_emptied_page_is_sent_whole() {
    let mut e = engine();
    let mut copies: Vec<PageCopy> = Vec::new();
    let mut font_size: f32 = 120.0;
    let mut emptied: Option<usize> = None;
    while emptied.is_none() {
        assert!(font_size > 30.0, "the precondition: the sizes fill the pages");
        e.start_frame();
        e.take_work();
        let quads: Vec<GlyphQuad> = e.shape(ALPHABET, px(font_size), None, None, Px(0.0), Px(0.0), Px(100_000.0), 0);
        font_size -= 1.0;
        if e.take_work().pages_emptied > 0 {
            emptied = quads.last().map(|quad| quad.page as usize);
            break;
        }
        copies.resize(e.atlas().page_count(), PageCopy::default());
        for (index, copy) in copies.iter_mut().enumerate() {
            copy.take(e.atlas(), index);
        }
    }
    let index: usize = emptied.expect("a page was emptied");
    // Below the rows the new letters use, the emptied page holds no ink
    // of the letters before: a new letter's edge would show it.
    let used: AtlasPart = e.atlas().part_to_send(index, AtlasSent::default()).0;
    let first_unused: usize = (used.rows.end * ATLAS_PAGE_SIDE) as usize;
    assert!(e.atlas().page(index)[first_unused..].iter().all(|texel| *texel == 0), "the emptied page is cleared below row {}", used.rows.end);
    assert_eq!(copies[index].take(e.atlas(), index), whole(1024), "the emptied page: the whole of it");
    assert!(copies[index].holds(e.atlas(), index));
}

/// Every glyph in a page has an empty texel on all four sides: the
/// page's first row and column stay empty, and each slot keeps its own
/// right and bottom texel empty.
///
/// Red when a glyph sits against a page's top or left edge: turned or
/// scaled, it shows a hard edge there, and on a sheet the texel past
/// that edge is another page's.
#[test]
fn every_glyph_has_an_empty_texel_on_every_side() {
    let mut e = engine();
    let mut quads: Vec<GlyphQuad> = Vec::new();
    for font_size in [20.0, 64.0, 120.0, 100.0, 90.0, 80.0, 70.0, 60.0, 50.0] {
        quads.extend(e.shape(ALPHABET, px(font_size), None, None, Px(0.0), Px(0.0), Px(100_000.0), 0));
    }
    assert!(e.atlas().page_count() >= 2, "the precondition: glyphs on more than one page");
    let side: usize = e.atlas().side() as usize;
    let mut checked: usize = 0;
    for quad in quads.iter().filter(|quad| quad.big_glyph.is_none()) {
        let (x0, y0, x1, y1) = page_rect(e.atlas(), quad);
        assert!(x0 >= 1 && y0 >= 1 && x1 < side && y1 < side, "a glyph inside its page, an empty texel from each edge: {quad:?}");
        let texels: &[u8] = e.atlas().page(quad.page as usize);
        let is_empty = |x: usize, y: usize| texels[y * side + x] == 0;
        let ring_empty: bool = (x0 - 1..=x1).all(|x| is_empty(x, y0 - 1) && is_empty(x, y1)) && (y0 - 1..=y1).all(|y| is_empty(x0 - 1, y) && is_empty(x1, y));
        assert!(ring_empty, "the texels around the glyph are empty: {quad:?}");
        checked += 1;
    }
    assert!(checked > 300, "the precondition: glyphs checked, {checked}");
}

/// Four pages share a sheet, one texture a renderer binds once, as its
/// quarters; a fifth page starts a second sheet. A glyph's uv is into
/// the sheet, inside its page's quarter.
///
/// Red when each page is a sheet of its own: a label whose letters sit
/// on two pages changes texture between them, one draw call more each
/// time; panning a list of names in many scripts took 1.1 to 1.5 ms more
/// a frame on an old phone.
#[test]
fn four_pages_share_a_sheet() {
    let mut e = engine();
    e.shape("Hi", px(20.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let first: GlyphQuad = e.shape("Hi", px(20.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0)[0];
    let (quads, _, _) = run_that_fills_the_first_page(&mut e);
    let atlas: &Atlas = e.atlas();
    assert_eq!(atlas.sheet_side(), 2 * ATLAS_PAGE_SIDE);
    let side: u32 = ATLAS_PAGE_SIDE;
    assert_eq!((0..5).map(|page| atlas.page_place(page)).collect::<Vec<_>>(), vec![(0, 0, 0), (0, side, 0), (0, 0, side), (0, side, side), (1, 0, 0)]);
    assert!(first.page == 0 && first.uv[2] < 0.5 && first.uv[3] < 0.5, "the first page is the sheet's top left quarter: {first:?}");
    let on_second_page: &GlyphQuad = quads.iter().find(|quad| quad.page == 1).expect("the precondition: a letter on the second page");
    assert!(on_second_page.uv[0] > 0.5 && on_second_page.uv[2] < 1.0 && on_second_page.uv[3] < 0.5, "the second page is the sheet's top right quarter: {on_second_page:?}");
}

/// The emoji atlas is sent the same way: no page before the first emoji,
/// what the page holds at the first, a new emoji's own columns after.
#[test]
#[ignore = "needs Windows' Segoe UI Emoji font: run with --include-ignored on Windows"]
fn a_copy_that_takes_only_the_part_to_send_holds_the_whole_emoji_page() {
    let mut e: TextEngine = engine_with_emoji();
    let mut copy = PageCopy::default();
    e.shape("a", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!(e.color_atlas().page_count(), 0, "no emoji was packed: no page to send");

    e.shape("\u{1F600}", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let first: AtlasPart = copy.take(e.color_atlas(), 0);
    assert!(first.rows.start == 1 && first.columns.start == 0 && first != whole(COLOR_ATLAS_PAGE_SIDE), "the first emoji: what the page holds, {first:?}");
    assert!(copy.holds(e.color_atlas(), 0));

    e.shape("\u{1F388}", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let beside: AtlasPart = copy.take(e.color_atlas(), 0);
    assert!(beside.rows.start == 1 && beside.rows.end < 128 && beside.columns.start > 0, "a second emoji beside the first: its own columns of their shelf, {beside:?}");
    assert!(copy.holds(e.color_atlas(), 0), "the copy after a second emoji");
}

/// Measures `text` both ways and shapes it, as a layout and a renderer
/// do for a label.
///
/// Returns what that cost: texts laid out, texts shaped to draw, letters
/// drawn.
fn work_of_showing(e: &mut TextEngine, text: &str) -> (u32, u32, u32) {
    e.take_work();
    e.measure(text, px(20.0), None, None);
    e.narrowest_wrap(text, px(20.0), None);
    e.shape(text, px(20.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let work = e.take_work();
    (work.texts_laid_out, work.shapes_to_draw, work.letters_drawn)
}

/// A long text (`LAYOUT_KEPT_FROM_BYTES`) shown for the first time is
/// laid out once, whoever asks first: its measure, the width of its
/// longest word, a measure at the width it is drawn at and its draw all
/// read one lay-out. The renderer's width, a hair narrower than the
/// layout's, breaks its lines the same, and they are not broken again.
/// A width that breaks them otherwise breaks that lay-out's lines again.
///
/// Red when one of them lays the text out by itself: a file's text was
/// laid out four times in the frame that first showed it, which was most
/// of that frame.
#[test]
fn a_text_is_laid_out_once_for_its_measures_and_its_draw() {
    let mut e = engine();
    let text: &str = "hello wonderful world, and some more words after them, enough to be long";
    assert!(text.len() >= LAYOUT_KEPT_FROM_BYTES, "the precondition: a text whose lay-out is kept");
    e.take_work();
    // As a layout asks, then a renderer: the layout's wrap width is a
    // hair wider than the box the renderer draws in.
    let measured: SizePx = e.measure(text, px(20.0), Some(Px(160.01)), None);
    let narrowest: Px = e.narrowest_wrap(text, px(20.0), None);
    let drawn: SizePx = e.measure(text, px(20.0), Some(Px(160.0)), None);
    let quads: Vec<GlyphQuad> = e.shape(text, px(20.0), Some(Px(160.0)), None, Px(0.0), Px(0.0), Px(160.0), 0);
    let work: TextWork = e.take_work();
    assert_eq!((work.texts_laid_out, work.lines_broken_again, work.shapes_to_draw), (1, 0, 1), "one lay-out, its lines broken once: {work:?}");
    assert!(measured == drawn && measured.h > Px(60.0), "the precondition: the text wraps to several lines: {measured:?}");

    let narrow: SizePx = e.measure(text, px(20.0), Some(Px(100.0)), None);
    let work: TextWork = e.take_work();
    assert_eq!((work.texts_laid_out, work.lines_broken_again), (0, 1), "another width breaks the kept lay-out's lines: {work:?}");
    assert!(narrow.h > measured.h, "more lines at the narrower width");

    // Each answer is the one an engine gives that lays the text out for
    // that question alone.
    let place = |quad: &GlyphQuad| (quad.x, quad.y, quad.w, quad.h);
    assert_eq!(engine().measure(text, px(20.0), Some(Px(100.0)), None), narrow);
    assert_eq!(engine().measure("wonderful", px(20.0), None, None).w, narrowest, "the longest word");
    let alone: Vec<GlyphQuad> = engine().shape(text, px(20.0), Some(Px(160.0)), None, Px(0.0), Px(0.0), Px(160.0), 0);
    assert_eq!(quads.iter().map(place).collect::<Vec<_>>(), alone.iter().map(place).collect::<Vec<_>>());
    assert!(quads.len() > 40, "{} quads", quads.len());
}

/// A short text (`LAYOUT_KEPT_FROM_BYTES`) shown for the first time is
/// laid out once too: its measure at the room a layout gives it, the
/// width of its longest word, the renderer's measure at its box a hair
/// narrower and its draw all read where its glyphs sit. A width that
/// breaks its lines otherwise lays it out again.
///
/// Red when the draw lays the text out by itself: every label of a page
/// was laid out twice at its first show, and a wrapping label up to four
/// times.
#[test]
fn a_short_text_is_laid_out_once_for_its_measures_and_its_draw() {
    let mut e = engine();
    let text: &str = "hello wonderful world, and more";
    assert!(text.len() < LAYOUT_KEPT_FROM_BYTES, "the precondition: a short text");
    e.take_work();
    // As a layout asks, then a renderer: the layout's wrap width is a
    // hair wider than the box the renderer draws in.
    let measured: SizePx = e.measure(text, px(20.0), Some(Px(160.01)), None);
    let narrowest: Px = e.narrowest_wrap(text, px(20.0), None);
    let drawn: SizePx = e.measure(text, px(20.0), Some(Px(160.0)), None);
    let quads: Vec<GlyphQuad> = e.shape(text, px(20.0), Some(Px(160.0)), None, Px(0.0), Px(0.0), Px(160.0), 0);
    let work: TextWork = e.take_work();
    assert_eq!((work.texts_laid_out, work.shapes_to_draw), (1, 1), "one lay-out: {work:?}");
    assert!(measured == drawn && measured.h > Px(40.0), "the precondition: the text wraps: {measured:?}");

    // A label of one line, measured with no wrap as a layout does, then
    // drawn.
    e.measure("Save", px(20.0), None, None);
    e.shape("Save", px(20.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!(e.take_work().texts_laid_out, 1, "a label of one line");

    let narrow: SizePx = e.measure(text, px(20.0), Some(Px(100.0)), None);
    assert_eq!(e.take_work().texts_laid_out, 1, "a width that breaks its lines otherwise lays it out again");
    assert!(narrow.h > measured.h, "more lines at the narrower width");

    // Each answer is the one an engine gives that lays the text out for
    // that question alone.
    let place = |quad: &GlyphQuad| (quad.x, quad.y, quad.w, quad.h);
    assert_eq!(engine().measure(text, px(20.0), Some(Px(100.0)), None), narrow);
    assert_eq!(engine().narrowest_wrap(text, px(20.0), None), narrowest);
    let alone: Vec<GlyphQuad> = engine().shape(text, px(20.0), Some(Px(160.0)), None, Px(0.0), Px(0.0), Px(160.0), 0);
    assert_eq!(quads.iter().map(place).collect::<Vec<_>>(), alone.iter().map(place).collect::<Vec<_>>());
}

/// Drops every measure, shape and lay-out `e` kept: a locale set and set
/// back.
fn forget_texts(e: &mut TextEngine) {
    e.set_locale("de");
    e.set_locale("en-US");
}

/// What the engine kept of a text laid out at one width answers a
/// question at another width as a lay-out at that width does: the same
/// size and the same glyphs, for every pair of 37 widths and no width,
/// for short and long texts, with line ends of their own, with wide gaps
/// at the ends of lines, and for widths narrower than a word.
///
/// Needed because the engine answers a width that breaks a kept text's
/// lines the same with no new lay-out and no new breaking of its lines:
/// red when it answers a width that breaks them otherwise.
#[test]
fn a_kept_lay_out_answers_another_width_as_a_lay_out_at_it_does() {
    let texts: [&str; 4] = [
        "hello wonderful world, and more",
        "one two\nthree four five six\nseven",
        "a  b   c    d     wide gaps between words",
        "hello wonderful world, and some more words after them, enough to be long",
    ];
    assert!(texts[3].len() >= LAYOUT_KEPT_FROM_BYTES && texts[0].len() < LAYOUT_KEPT_FROM_BYTES, "the precondition: short texts and a long one");
    let size: TextPx = px(20.0);
    let widths: Vec<Option<Px>> = std::iter::once(None).chain((4..41).map(|step| Some(Px(step as f32 * 9.5)))).collect();
    // A quad's place and size, and a text's size with its quads.
    type QuadPlace = (i32, i32, i32, i32);
    type Answer = (SizePx, Vec<QuadPlace>);
    let place = |quad: &GlyphQuad| -> QuadPlace { (quad.x.0 as i32, quad.y.0 as i32, quad.w.0 as i32, quad.h.0 as i32) };
    let mut alone: TextEngine = engine();
    let mut e: TextEngine = engine();
    for text in texts {
        let answers_alone: Vec<Answer> = widths
            .iter()
            .map(|width| {
                forget_texts(&mut alone);
                let size_alone: SizePx = alone.measure(text, size, *width, None);
                (size_alone, alone.shape(text, size, *width, None, Px(0.0), Px(0.0), Px(0.0), 0).iter().map(place).collect())
            })
            .collect();
        for first in &widths {
            for (asked, answer_alone) in widths.iter().zip(&answers_alone) {
                forget_texts(&mut e);
                e.measure(text, size, *first, None);
                let measured: SizePx = e.measure(text, size, *asked, None);
                let shaped: Vec<QuadPlace> = e.shape(text, size, *asked, None, Px(0.0), Px(0.0), Px(0.0), 0).iter().map(place).collect();
                assert_eq!(&(measured, shaped), answer_alone, "{text:?} laid out at {first:?}, asked at {asked:?}");
            }
        }
    }
}

/// A label that turns bold or italic (`#bold`, `#italic` on its font
/// key) is not laid out again: those draw its letters thicker or
/// slanted, where they were. Its letters are drawn anew.
///
/// Red when the style is in the key of a lay-out or a measure: a label
/// that turned bold at a hover was laid out again.
#[test]
fn a_label_that_turns_bold_is_not_laid_out_again() {
    let mut e = engine();
    let key: &str = "assets/Fonts/Roboto Regular.ttf";
    let bold: String = styled_key(key, true, false);
    let italic: String = styled_key(key, false, true);
    let long: &str = "hello wonderful world, and some more words after them, enough to be long";
    for text in ["Save changes?", long] {
        e.take_work();
        let plain: SizePx = e.measure(text, px(20.0), Some(Px(200.0)), Some(key));
        e.shape(text, px(20.0), Some(Px(200.0)), Some(key), Px(0.0), Px(0.0), Px(200.0), 0);
        assert_eq!(e.take_work().texts_laid_out, 1, "the precondition: {text:?} laid out");
        for styled in [&bold, &italic] {
            assert_eq!(e.measure(text, px(20.0), Some(Px(200.0)), Some(styled)), plain, "{styled}: the same size");
            assert_eq!(e.take_work(), TextWork::default(), "{styled}: its measure is a lookup");
            e.shape(text, px(20.0), Some(Px(200.0)), Some(styled), Px(0.0), Px(0.0), Px(200.0), 0);
            let work: TextWork = e.take_work();
            assert!(work.texts_laid_out == 0 && work.shapes_to_draw == 1 && work.letters_drawn > 0, "{text:?} {styled}: shaped and drawn, not laid out: {work:?}");
        }
    }
}

/// Of a long text only the lines that show get quads, and only their
/// letters are drawn. A line is made when it comes into view, and kept.
///
/// Red when the whole text is shaped: a file of 300 lines with 60 in
/// view made 5,700 quads and drew every letter of it before its first
/// frame.
#[test]
fn a_long_text_makes_the_lines_in_view_alone() {
    let mut e = engine();
    // 40 lines of one letter each, no letter twice: a letter drawn tells
    // which line was made.
    let text: String = ALPHABET.chars().take(40).map(String::from).collect::<Vec<String>>().join("\n");
    let size: TextPx = px(20.0);
    let line_h: f32 = e.metrics(None).line_height(size).0;
    let place = |quad: &GlyphQuad| (quad.x.0 as i32, quad.y.0 as i32, quad.w.0 as i32, quad.h.0 as i32);
    let whole: Vec<(i32, i32, i32, i32)> = engine().shape(&text, size, None, None, Px(0.0), Px(0.0), Px(0.0), 0).iter().map(place).collect();
    assert_eq!(whole.len(), 40, "the precondition: a quad a line");
    let lines_of = |quads: &[GlyphQuad]| -> Vec<usize> {
        let mut lines: Vec<usize> = quads.iter().map(|quad| whole.iter().position(|kept| *kept == place(quad)).expect("a quad of the whole text, at its place")).collect();
        lines.sort();
        lines
    };

    // The rows of lines 10, 11 and 12.
    let mut out: Vec<GlyphQuad> = Vec::new();
    e.take_work();
    e.shape_visible_into(&text, size, None, None, Px(0.0), Px(0.0), Px(0.0), 0, Px(10.0 * line_h), Px(13.0 * line_h), &mut out);
    let work: TextWork = e.take_work();
    assert_eq!(lines_of(&out), vec![9, 10, 11, 12, 13], "the three lines in the rows, and one more above and below");
    assert_eq!((work.texts_laid_out, work.shapes_to_draw, work.letters_drawn), (1, 1, 5), "{work:?}");

    out.clear();
    e.shape_visible_into(&text, size, None, None, Px(0.0), Px(0.0), Px(0.0), 0, Px(10.0 * line_h), Px(13.0 * line_h), &mut out);
    assert_eq!((lines_of(&out).len(), e.take_work()), (5, TextWork::default()), "the same rows again cost a lookup");

    // Two lines further down: two lines are made, none a second time.
    out.clear();
    e.shape_visible_into(&text, size, None, None, Px(0.0), Px(0.0), Px(0.0), 0, Px(12.0 * line_h), Px(15.0 * line_h), &mut out);
    let work: TextWork = e.take_work();
    assert_eq!(lines_of(&out), vec![11, 12, 13, 14, 15]);
    assert_eq!((work.texts_laid_out, work.lines_broken_again, work.shapes_to_draw, work.letters_drawn), (0, 0, 1, 2), "{work:?}");

    // The text moved up by 20 lines, as in a scrolled box: the rows are
    // in the coordinates the text is placed in.
    out.clear();
    let moved_up: f32 = 20.0 * line_h;
    e.shape_visible_into(&text, size, None, None, Px(0.0), Px(-moved_up), Px(0.0), 0, Px(0.0), Px(2.0 * line_h), &mut out);
    let shown: Vec<i32> = out.iter().map(|quad| ((quad.y.0 + moved_up) / line_h).round() as i32).collect();
    assert!(shown.len() <= 5 && [20, 21].iter().all(|line| shown.iter().any(|at| (at - line).abs() <= 1)), "lines 20 and 21 and their neighbors: {shown:?}");
    assert!(out.iter().all(|quad| quad.y.0 > -2.0 * line_h && quad.y.0 < 4.0 * line_h), "placed by the text's y");

    // Every line asked for: the rest is made, and the quads are the
    // whole text's.
    e.take_work();
    let all: Vec<GlyphQuad> = e.shape(&text, size, None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!(lines_of(&all), (0..40).collect::<Vec<usize>>());
    assert_eq!(e.take_work().texts_laid_out, 0);

    // A text with no line in the rows makes nothing and draws no letter.
    let mut below: TextEngine = engine();
    out.clear();
    below.shape_visible_into("Hello", size, None, None, Px(0.0), Px(500.0), Px(0.0), 0, Px(0.0), Px(100.0), &mut out);
    let work: TextWork = below.take_work();
    assert!(out.is_empty() && (work.shapes_to_draw, work.letters_drawn) == (0, 0) && below.atlas().page_count() == 0, "{work:?}");
    // Rows of no height show nothing.
    below.shape_visible_into("Hello", size, None, None, Px(0.0), Px(0.0), Px(0.0), 0, Px(50.0), Px(50.0), &mut out);
    assert!(out.is_empty());
}

/// A font added later, as a fallback file or with the device's fonts,
/// leaves alone a text its own font drew whole: shown again, it is
/// neither measured nor shaped. A text with a letter no font had is
/// measured and shaped again, since the new font may have that letter.
///
/// Red when a font added drops every kept text: the frame after the
/// device's fonts were read measured and shaped the whole screen again,
/// 80 texts in 35 ms on an old phone, and none came out different. Red
/// too when it drops none: a label shown as boxes stays boxes.
#[test]
fn a_font_added_later_leaves_alone_the_texts_their_own_font_drew_whole() {
    let mut e = engine();
    let own: &str = "Save changes?";
    let with_a_missing_letter: &str = "Hi \u{0633}";
    assert!(!e.has_glyph('\u{0633}'), "the precondition: Roboto has no Arabic");
    let (laid_out, shaped, _) = work_of_showing(&mut e, own);
    assert_eq!((laid_out, shaped), (2, 1), "the precondition: a new short text is laid out for its size and for its narrowest width; its draw reads the lay-out");
    work_of_showing(&mut e, with_a_missing_letter);

    // Another Roboto file as a fallback: it has no Arabic either.
    assert!(e.add_fallback_font_file(Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Bold.ttf"))));
    assert_eq!(work_of_showing(&mut e, own), (0, 0, 0), "a text of one font is kept over a font added");
    assert_eq!(work_of_showing(&mut e, with_a_missing_letter), (2, 1, 0), "a text with a missing letter is laid out and shaped again; its letters are in the atlas");
    assert_eq!(work_of_showing(&mut e, with_a_missing_letter), (0, 0, 0), "and kept from then on");

    e.load_system_fonts();
    assert_eq!(work_of_showing(&mut e, own), (0, 0, 0), "a text of one font is kept over the device's fonts");
    let (measured, shaped, _) = work_of_showing(&mut e, with_a_missing_letter);
    assert_eq!((measured, shaped), (2, 1), "a text with a missing letter is laid out and shaped again after the device's fonts");
}

/// A text with a letter another font drew is measured and shaped again
/// when a font is added: the new font may be the one asked first for
/// that letter. Ignored unless asked for: Arial and Segoe UI Emoji are
/// Windows files (see `engine_with_emoji`).
#[test]
#[ignore = "needs Windows' Arial and Segoe UI Emoji fonts: run with --include-ignored on Windows"]
fn a_font_added_later_has_a_text_with_a_fallback_letter_shaped_again() {
    let mut e = engine();
    assert!(e.add_fallback_font_file(Path::new("C:/Windows/Fonts/arial.ttf")));
    let with_a_fallback_letter: &str = "Hi \u{0633}";
    assert!(e.has_glyph('\u{0633}'), "the precondition: Arial has the Arabic letter");
    work_of_showing(&mut e, "Hi");
    work_of_showing(&mut e, with_a_fallback_letter);
    assert!(e.add_fallback_font_file(Path::new("C:/Windows/Fonts/seguiemj.ttf")));
    assert_eq!(work_of_showing(&mut e, "Hi"), (0, 0, 0), "a text of one font is kept");
    assert_eq!(work_of_showing(&mut e, with_a_fallback_letter), (2, 1, 0), "a text with a letter of another font is laid out and shaped again");
}

/// The texel of a big glyph at column `x` of row `y`: its bytes.
fn big_texel<'a>(glyph: &BigGlyph<'a>, x: u32, y: u32) -> &'a [u8] {
    let texel_bytes: usize = if glyph.is_color { 4 } else { 1 };
    &glyph.texels[(y * glyph.width + x) as usize * texel_bytes..][..texel_bytes]
}

/// Checks the raster of the big glyph `quad` names: the quad's size
/// plus one texel on every side, that border empty, ink inside it, and
/// the quad's uv over the ink alone.
///
/// Returns the glyph's id.
fn check_big_glyph(e: &TextEngine, quad: &GlyphQuad) -> BigGlyphId {
    let id: BigGlyphId = quad.big_glyph.expect("a big glyph");
    let glyph: BigGlyph = e.big_glyph(id).expect("the engine keeps the big glyph a quad names");
    assert_eq!(glyph.is_color, quad.color);
    assert_eq!((glyph.width, glyph.height), (quad.w.0 as u32 + 2, quad.h.0 as u32 + 2), "the ink and one texel on every side");
    assert_eq!(glyph.texels.len(), (glyph.width * glyph.height) as usize * if glyph.is_color { 4 } else { 1 });
    let is_empty = |x: u32, y: u32| big_texel(&glyph, x, y).iter().all(|byte| *byte == 0);
    assert!((0..glyph.width).all(|x| is_empty(x, 0) && is_empty(x, glyph.height - 1)), "the top and the bottom row are empty");
    assert!((0..glyph.height).all(|y| is_empty(0, y) && is_empty(glyph.width - 1, y)), "the left and the right column are empty");
    // The ink reaches the border on every side, give or take a texel.
    assert!((1..glyph.width - 1).any(|x| !is_empty(x, 1) || !is_empty(x, 2)) && (1..glyph.width - 1).any(|x| !is_empty(x, glyph.height - 2) || !is_empty(x, glyph.height - 3)), "ink at the top and at the bottom");
    assert!((1..glyph.height - 1).any(|y| !is_empty(1, y) || !is_empty(2, y)) && (1..glyph.height - 1).any(|y| !is_empty(glyph.width - 2, y) || !is_empty(glyph.width - 3, y)), "ink at the left and at the right");
    let (width, height): (f32, f32) = (glyph.width as f32, glyph.height as f32);
    assert_eq!(quad.uv, [1.0 / width, 1.0 / height, (width - 1.0) / width, (height - 1.0) / height], "the uv leaves the border out");
    id
}

/// A glyph drawn wider or taller than `ATLAS_GLYPH_MAX_PX` goes into no
/// atlas: the engine keeps its raster by itself, and the quad names it.
/// A smaller one goes into the atlas as before.
///
/// Red when a big glyph is packed into the atlas: one letter of 400 px
/// makes a shelf 400 rows tall, the atlas fills and doubles after a few
/// of them, and each new shelf sends those rows again.
#[test]
fn a_glyph_too_big_for_the_atlas_is_kept_by_itself() {
    let mut e = engine();
    e.take_work();
    let quads: Vec<GlyphQuad> = e.shape("Wg", px(400.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let work: TextWork = e.take_work();
    assert_eq!((quads.len(), work.letters_drawn, work.pages_added), (2, 2, 0));
    assert_eq!(e.atlas().page_count(), 0, "nothing went into the letters' atlas");
    let ids: Vec<BigGlyphId> = quads.iter().map(|quad| check_big_glyph(&e, quad)).collect();
    assert_ne!(ids[0], ids[1], "each big glyph has its own id");

    // The same text again: the kept shape, the same glyphs.
    let again: Vec<GlyphQuad> = e.shape("Wg", px(400.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!(e.take_work(), TextWork::default());
    assert_eq!(again.iter().map(|quad| quad.big_glyph).collect::<Vec<_>>(), ids.iter().map(|id| Some(*id)).collect::<Vec<_>>());

    // 26 letters of 400 px would fill most of five pages.
    e.shape("ABCDEFGHIJKLMNOPQRSTUVWXYZ", px(400.0), None, None, Px(0.0), Px(0.0), Px(100_000.0), 0);
    assert_eq!((e.take_work().pages_added, e.atlas().page_count()), (0, 0), "big letters fill no atlas");

    // The limit is on the raster's sides, not on the font size.
    let (mut in_the_atlas, mut big): (u32, u32) = (0, 0);
    for font_size in [100.0, 130.0, 150.0, 170.0, 190.0, 220.0] {
        for quad in e.shape("Wi.", px(font_size), None, None, Px(0.0), Px(0.0), Px(0.0), 0) {
            let is_over: bool = quad.w.max(quad.h) > Px(ATLAS_GLYPH_MAX_PX as f32);
            assert_eq!(quad.big_glyph.is_some(), is_over, "{font_size} px: {quad:?}");
            if is_over {
                check_big_glyph(&e, &quad);
                big += 1;
            } else {
                in_the_atlas += 1;
            }
        }
    }
    assert!(in_the_atlas >= 5 && big >= 5, "the precondition: glyphs on both sides of the limit, {in_the_atlas} and {big}");
    assert!(e.atlas().page_count() == 1 && !e.atlas().part_to_send(0, AtlasSent::default()).0.is_empty(), "the small ones went into the atlas");

    // A faux bold big glyph is kept at its grown size: its strokes 16 px
    // thicker at 320 px.
    let key: &str = "assets/Fonts/Roboto Regular.ttf";
    let plain: GlyphQuad = e.glyph("H", Px(320.0), Some(key)).expect("ink");
    let bold: GlyphQuad = e.glyph("H", Px(320.0), Some(&styled_key(key, true, false))).expect("ink");
    assert_eq!((bold.w - plain.w, bold.h - plain.h), (Px(16.0), Px(16.0)));
    assert_ne!(check_big_glyph(&e, &plain), check_big_glyph(&e, &bold));
}

/// A big glyph and the kept shape of its text stay when a page of the
/// letters' atlas fills: the glyph is in no atlas. Red when a full page
/// drops the kept shapes: the text is shaped again in that frame.
#[test]
fn a_big_glyph_is_not_drawn_again_when_a_page_fills() {
    let mut e = engine();
    let before: Vec<GlyphQuad> = e.shape("W", px(400.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let id: BigGlyphId = check_big_glyph(&e, &before[0]);
    run_that_fills_the_first_page(&mut e);
    e.take_work();
    let after: Vec<GlyphQuad> = e.shape("W", px(400.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let work: TextWork = e.take_work();
    assert_eq!((work.shapes_to_draw, work.letters_drawn), (0, 0), "its kept shape, its glyph drawn");
    assert_eq!(after[0].big_glyph, Some(id));
    assert_eq!((after[0].uv, after[0].w, after[0].h), (before[0].uv, before[0].w, before[0].h));
    check_big_glyph(&e, &after[0]);
}

/// The bytes of the big glyphs of `ids` that `e` still keeps.
fn kept_bytes(e: &TextEngine, ids: &[BigGlyphId]) -> usize {
    ids.iter().filter_map(|id| e.big_glyph(*id)).map(|glyph| glyph.texels.len()).sum()
}

/// A box resized by a drag shapes its glyph at a new size every frame.
/// The engine drops the sizes of earlier frames once they hold more than
/// `BIG_GLYPH_KEPT_BYTES`, the oldest first, and keeps the glyph that
/// every frame shows.
///
/// Red when nothing is dropped: a drag of a few seconds leaves hundreds
/// of megabytes of rasters behind. Red too when the drop takes a glyph
/// still shown: it is drawn again in the next frame.
#[test]
fn big_glyphs_of_earlier_frames_are_dropped_over_the_kept_bytes() {
    let mut e = engine();
    let shown: BigGlyphId = e.shape("S", px(300.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0)[0].big_glyph.expect("a big glyph");
    let shown_in_a_moving_box: BigGlyphId = e.shape("O", px(300.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0)[0].big_glyph.expect("a big glyph");
    let mut resized: Vec<BigGlyphId> = Vec::new();
    for frame in 0..40 {
        e.start_frame();
        e.take_work();
        assert_eq!(e.shape("S", px(300.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0)[0].big_glyph, Some(shown), "frame {frame}: the glyph shown every frame is kept");
        assert_eq!(e.take_work(), TextWork::default(), "frame {frame}: and costs nothing");
        // A box of another width each frame: the text is shaped anew,
        // and finds its glyph drawn.
        assert_eq!(e.shape("O", px(300.0), None, None, Px(0.0), Px(0.0), Px(1.0 + frame as f32), 0)[0].big_glyph, Some(shown_in_a_moving_box), "frame {frame}: so is the glyph of a text shaped anew every frame");
        let work: TextWork = e.take_work();
        assert_eq!((work.shapes_to_draw, work.letters_drawn), (1, 0), "frame {frame}: and it is not drawn again");
        let quads: Vec<GlyphQuad> = e.shape("W", px(600.0 + frame as f32), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
        resized.push(quads[0].big_glyph.expect("a big glyph"));
        assert!(e.big_glyph(resized[frame]).is_some(), "frame {frame}: the glyph just shaped is kept");
        if frame > 0 {
            assert!(e.big_glyph(resized[frame - 1]).is_some(), "frame {frame}: so is the one the frame before showed");
        }
    }
    let newest: usize = e.big_glyph(resized[39]).expect("kept").texels.len();
    assert!(newest * 40 > 2 * BIG_GLYPH_KEPT_BYTES, "the precondition: the 40 sizes are more than twice the kept bytes");
    let kept: Vec<bool> = resized.iter().map(|id| e.big_glyph(*id).is_some()).collect();
    assert!(!kept[0] && kept[39], "the first size is dropped, the last is kept");
    assert!(kept.windows(2).all(|pair| pair[0] <= pair[1]), "the oldest are dropped first: {kept:?}");
    // The last drop left no more than the kept bytes; one size came
    // after it.
    assert!(kept_bytes(&e, &resized) + kept_bytes(&e, &[shown, shown_in_a_moving_box]) <= BIG_GLYPH_KEPT_BYTES + newest, "{} bytes kept", kept_bytes(&e, &resized));
    assert!(kept_bytes(&e, &resized) > BIG_GLYPH_KEPT_BYTES / 2, "and not everything was dropped: {} bytes kept", kept_bytes(&e, &resized));

    // A dropped size is drawn again when a text needs it, under a new id.
    e.take_work();
    let again: Vec<GlyphQuad> = e.shape("W", px(600.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let work: TextWork = e.take_work();
    assert_eq!((work.shapes_to_draw, work.letters_drawn), (1, 1), "the kept shape went with its glyph");
    assert_ne!(again[0].big_glyph, Some(resized[0]));
    check_big_glyph(&e, &again[0]);
}

/// What the last frame showed is never dropped, however much it is: a
/// screen whose big glyphs hold more than `BIG_GLYPH_KEPT_BYTES` keeps
/// them all from frame to frame. Once no frame shapes them, they go.
///
/// Red when the drop looks at the bytes alone: every frame draws some
/// of the screen's big letters again, 10 ms or more each on an old
/// phone.
#[test]
fn the_big_glyphs_a_frame_shows_are_kept_however_many() {
    let mut e = engine();
    let screen = |e: &mut TextEngine| -> Vec<BigGlyphId> { e.shape("ABCDEFGHIJKLMNOPQRSTUVWXYZ", px(700.0), None, None, Px(0.0), Px(0.0), Px(100_000.0), 0).iter().map(|quad| quad.big_glyph.expect("a big glyph")).collect() };
    e.start_frame();
    let first: Vec<BigGlyphId> = screen(&mut e);
    assert!(kept_bytes(&e, &first) > BIG_GLYPH_KEPT_BYTES, "the precondition: one frame's big glyphs are more than the kept bytes, {}", kept_bytes(&e, &first));
    for frame in 1..4 {
        e.start_frame();
        e.take_work();
        assert_eq!(screen(&mut e), first, "frame {frame}: the same glyphs");
        assert_eq!(e.take_work(), TextWork::default(), "frame {frame}: nothing shaped, no letter drawn");
    }
    // Two frames that show something else: the first of them still
    // keeps what the frame before it showed.
    e.start_frame();
    e.shape("x", px(20.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!(first.iter().filter(|id| e.big_glyph(**id).is_some()).count(), first.len());
    e.start_frame();
    assert!(kept_bytes(&e, &first) <= BIG_GLYPH_KEPT_BYTES, "no frame shapes them: dropped down to the kept bytes, {}", kept_bytes(&e, &first));
}

/// An emoji too big for the color atlas is a big glyph too: straight
/// RGBA of its own, whether swash painted it or the host. A new host
/// painter drops the big glyphs the old one painted.
#[test]
#[ignore = "needs Windows' Segoe UI Emoji font: run with --include-ignored on Windows"]
fn a_big_emoji_is_kept_by_itself_in_color() {
    let mut e: TextEngine = engine_with_emoji();
    let quads: Vec<GlyphQuad> = e.shape("a\u{1F600}", px(300.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert!(quads.len() == 2 && !quads[0].color && quads[1].color, "{quads:?}");
    assert_eq!(e.color_atlas().page_count(), 0, "nothing went into the color atlas");
    check_big_glyph(&e, &quads[0]);
    let emoji: BigGlyph = e.big_glyph(check_big_glyph(&e, &quads[1])).expect("kept");
    assert!(emoji.texels.as_chunks::<4>().0.iter().any(|texel| texel[3] >= 250 && (texel[0] != texel[1] || texel[1] != texel[2])), "the emoji's own colors");
    // Straight color: a half-covered yellow texel still has a strong
    // red; premultiplied, no color is above the alpha.
    assert!(emoji.texels.as_chunks::<4>().0.iter().any(|texel| (1..200).contains(&texel[3]) && texel[..3].iter().any(|color| *color > texel[3])), "straight color, not premultiplied");

    e.set_host_color_glyph_painter(Some(Box::new(|_: &str, _: Px| Some(HostColorGlyph { width: 300, height: 200, left: 0, top: 200, rgba: [0, 255, 0, 255].repeat(300 * 200) }))));
    let host: Vec<GlyphQuad> = e.shape("a\u{1F600}", px(40.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert!(host[0].big_glyph.is_none(), "the letter of 40 px is in the atlas");
    assert_eq!((host[1].w, host[1].h, host[1].color), (Px(300.0), Px(200.0), true));
    let id: BigGlyphId = check_big_glyph(&e, &host[1]);
    let painted: BigGlyph = e.big_glyph(id).expect("kept");
    assert_eq!((big_texel(&painted, 1, 1), big_texel(&painted, 300, 200)), (&[0u8, 255, 0, 255][..], &[0u8, 255, 0, 255][..]), "the host's pixels, inside the border");
    assert_eq!(e.color_atlas().page_count(), 0, "nothing went into the color atlas");

    e.set_host_color_glyph_painter(None);
    assert!(e.big_glyph(id).is_none(), "the old painter's big glyph went with it");
}

/// A tab goes to the next of the columns 4 letters apart: at a line's
/// start it is as wide as 4 spaces, after 3 letters as 1, and each line
/// counts anew.
#[test]
fn a_tab_goes_to_the_next_stop() {
    let mut e = engine();
    let size: TextPx = TextPx { font_size: Px(24.0), line_gap: Px(2.0), letter_spacing: Px::ZERO };
    for (tabbed, spaced) in [("\tb", "    b"), ("\t\tb", "        b"), ("a\tb", "a   b"), ("abc\tb", "abc b"), ("abcd\tb", "abcd    b"), ("a\n\tb", "a\n    b")] {
        let tabs: Vec<GlyphQuad> = e.shape(tabbed, size, None, None, Px(0.0), Px(0.0), Px(0.0), 0);
        let spaces: Vec<GlyphQuad> = e.shape(spaced, size, None, None, Px(0.0), Px(0.0), Px(0.0), 0);
        assert_eq!(tabs.len(), tabbed.chars().filter(|letter| letter.is_alphabetic()).count(), "a tab draws nothing: {tabs:?}");
        for (tab, space) in tabs.iter().zip(&spaces) {
            assert!((tab.x.0 - space.x.0).abs() <= 1.0 && tab.y == space.y, "{tabbed:?}: {tab:?} is where {spaced:?} has {space:?}");
        }
    }
}

/// `TextPx::spaced` puts that much room after each letter: the text
/// measures wider by it for each letter, and each glyph is drawn that
/// much further right than the one before it. The same text without it
/// is laid out as before, though both are kept.
///
/// Red when the room reaches the measure and not the glyphs (or the
/// other way round), and when a text with room is taken from the kept
/// lay-out of the same text without.
#[test]
fn letter_spacing_moves_each_glyph_and_widens_the_text() {
    let mut e = engine();
    let size: TextPx = TextPx { font_size: Px(24.0), line_gap: Px(2.0), letter_spacing: Px::ZERO };
    let spaced: TextPx = size.spaced(Px(5.0));
    let plain_width: Px = e.measure("abcd", size, None, None).w;
    let spaced_width: Px = e.measure("abcd", spaced, None, None).w;
    assert!((spaced_width.0 - plain_width.0 - 20.0).abs() <= 1.0, "5 px after each of 4 letters: {plain_width:?} became {spaced_width:?}");
    let plain: Vec<GlyphQuad> = e.shape("abcd", size, None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let wide: Vec<GlyphQuad> = e.shape("abcd", spaced, None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert_eq!((plain.len(), wide.len()), (4, 4));
    for (place, (plain, wide)) in plain.iter().zip(&wide).enumerate() {
        assert!((wide.x.0 - plain.x.0 - 5.0 * place as f32).abs() <= 1.0, "glyph {place}: {plain:?} became {wide:?}");
    }
    assert_eq!(e.measure("abcd", size, None, None).w, plain_width, "the text without room is as it was");
}

/// Paragraphs of words, the same at every run: `count` of them, of 100
/// to 600 bytes each.
fn paragraphs(count: usize) -> String {
    let mut text: String = String::new();
    let mut seed: u64 = 7;
    let mut next = |below: u64| -> u64 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) % below
    };
    for paragraph in 0..count {
        if paragraph > 0 {
            text.push('\n');
        }
        let start: usize = text.len();
        let bytes: usize = 100 + next(501) as usize;
        while text.len() - start < bytes {
            for _ in 0..1 + next(9) {
                text.push((b'a' + next(26) as u8) as char);
            }
            text.push_str(if next(8) == 0 { ". " } else { " " });
        }
        text.pop();
        text.push('.');
    }
    text
}

/// A word added to a long text (`GROUPS_FROM_BYTES`) lays out one
/// group, its last paragraph (a group of its own, as
/// `a_long_text_is_cut_at_line_ends_into_groups_of_a_few_kb` checks),
/// and its draw lays out nothing more. The text is longer than
/// `LAYOUT_TEXT_BYTES_KEPT`: a text being laid out keeps its own groups
/// when the engine drops others.
///
/// Red when a long text is kept whole: a reply that grows word by word
/// is laid out whole at every word, about 240 ms for 1 MB on a PC.
#[test]
fn a_word_added_to_a_long_text_lays_out_its_last_paragraph() {
    let mut e = engine();
    let text: String = paragraphs(800);
    assert!(text.len() > LAYOUT_TEXT_BYTES_KEPT, "the precondition: {} bytes, more than the engine keeps", text.len());
    let (size, width): (TextPx, Option<Px>) = (px(16.0), Some(Px(900.0)));
    e.take_work();
    e.measure(&text, size, width, None);
    let groups: u32 = e.take_work().texts_laid_out;
    assert!(groups as usize > text.len() / (4 * GROUPS_FROM_BYTES), "the precondition: laid out as {groups} groups");

    let grown: String = format!("{text} word");
    e.measure(&grown, size, width, None);
    assert_eq!(e.take_work().texts_laid_out, 1, "the last paragraph alone");
    let mut quads: Vec<GlyphQuad> = Vec::new();
    e.shape_visible_into(&grown, size, width, None, Px(0.0), Px(0.0), Px(900.0), 0, Px(0.0), Px(1000.0), &mut quads);
    assert!(!quads.is_empty(), "the first screen is drawn");
    assert_eq!(e.take_work().texts_laid_out, 0, "the draw reads the kept groups");
}

/// A word put into the middle of a long text lays out the group it is
/// in, and at most the next (`GROUPS_FROM_BYTES`).
#[test]
fn a_word_put_in_the_middle_of_a_long_text_lays_out_its_group() {
    let mut e = engine();
    let text: String = paragraphs(200);
    let (size, width): (TextPx, Option<Px>) = (px(16.0), Some(Px(900.0)));
    e.take_work();
    e.measure(&text, size, width, None);
    let groups: u32 = e.take_work().texts_laid_out;
    assert!(groups > 10, "the precondition: laid out as {groups} groups");
    let middle: usize = text[..text.len() / 2].rfind(' ').expect("a space");
    let edited: String = format!("{} word{}", &text[..middle], &text[middle..]);
    e.measure(&edited, size, width, None);
    let laid_out: u32 = e.take_work().texts_laid_out;
    assert!((1..=2).contains(&laid_out), "{laid_out} groups laid out");
}

/// A long text cut into groups (`GROUPS_FROM_BYTES`) measures and draws
/// as the same text laid out whole: the same size at every width, the
/// same narrowest width, the same quads.
///
/// Red when a group reads in its own first letter's direction: a text
/// whose first paragraph is Hebrew reads right to left laid out whole,
/// and its later groups, laid out alone, would read left to right.
#[test]
fn a_text_cut_into_groups_measures_and_draws_as_laid_out_whole() {
    let source: &str = include_str!("../src/parley_parts.rs");
    let source: &str = &source[..source[..24_000].rfind('\n').expect("a line end")];
    let prose: String = paragraphs(60);
    let texts: [(&str, String); 6] = [
        ("Storvald's own source", source.to_string()),
        ("prose", prose.clone()),
        ("prose, CRLF", prose.replace('\n', "\r\n")),
        ("prose, empty lines between paragraphs", prose.replace('\n', "\n\n\n")),
        ("source, tabs", source.replace("    ", "\t")),
        ("prose, Hebrew first", format!("\u{5e9}\u{5dc}\u{5d5}\u{5dd} \u{5e2}\u{5d5}\u{5dc}\u{5dd}.\n{prose}")),
    ];
    let size: TextPx = px(16.0);
    let widths: [Option<Px>; 3] = [None, Some(Px(300.0)), Some(Px(900.0))];
    for (name, text) in &texts {
        let mut grouped: TextEngine = engine();
        let mut whole: TextEngine = engine();
        whole.lay_out_long_texts_whole();
        for width in widths {
            assert_eq!(grouped.measure(text, size, width, None), whole.measure(text, size, width, None), "{name}: the size at {width:?}");
        }
        let (groups, wholes): (u32, u32) = (grouped.take_work().texts_laid_out, whole.take_work().texts_laid_out);
        assert!(groups > 1 && wholes == 1, "{name}: the precondition: {groups} groups, laid out whole {wholes} times");
        assert_eq!(grouped.narrowest_wrap(text, size, None), whole.narrowest_wrap(text, size, None), "{name}: the narrowest width");
        for width in widths {
            let box_w: Px = width.unwrap_or(Px(0.0));
            let from_groups: Vec<GlyphQuad> = grouped.shape(text, size, width, None, Px(0.0), Px(0.0), box_w, 0);
            let from_whole: Vec<GlyphQuad> = whole.shape(text, size, width, None, Px(0.0), Px(0.0), box_w, 0);
            assert_eq!(from_groups.len(), from_whole.len(), "{name}: the quads at {width:?}");
            for (index, (a, b)) in from_groups.iter().zip(&from_whole).enumerate() {
                assert_eq!(format!("{a:?}"), format!("{b:?}"), "{name}: quad {index} at {width:?}");
            }
        }
    }
}

/// A long text answered from what its last call found (`KeptCut`) draws
/// as laid out whole after another text broke their shared groups' lines
/// at another width, and after another text's lay-out dropped its groups:
/// both make its groups checked again. A narrowest width read in between,
/// off groups broken at two widths, does not count as a check.
#[test]
fn a_long_text_draws_as_laid_out_whole_after_its_groups_changed() {
    let text: String = paragraphs(60);
    // Every group of `text`: a `\r` before the cut at its last line end
    // is in no group.
    let last_line_end: usize = text.rfind('\n').expect("a line end");
    let sharing_all: String = format!("{}\r{}", &text[..last_line_end], &text[last_line_end..]);
    // Shares no group with `text`: it starts with the same paragraphs
    // in lower case.
    let big: String = paragraphs(800).to_uppercase();
    let size: TextPx = px(16.0);
    let w: Option<Px> = Some(Px(900.0));
    let mut grouped: TextEngine = engine();
    let mut whole: TextEngine = engine();
    whole.lay_out_long_texts_whole();
    let mut drawn: [Vec<Vec<GlyphQuad>>; 2] = [Vec::new(), Vec::new()];
    for (e, drawn) in [&mut grouped, &mut whole].into_iter().zip(drawn.iter_mut()) {
        e.measure(&text, size, w, None);
        e.measure(&sharing_all, size, Some(Px(300.0)), None);
        // Reads the groups as they are: one broken at 300 px, the rest
        // at 900.
        e.narrowest_wrap(&text, size, None);
        let mut quads: Vec<GlyphQuad> = Vec::new();
        e.shape_visible_into(&text, size, w, None, Px(0.0), Px(0.0), Px(900.0), 0, Px(0.0), Px(300.0), &mut quads);
        drawn.push(quads);
        e.measure(&big, size, w, None);
        let mut quads: Vec<GlyphQuad> = Vec::new();
        e.shape_visible_into(&text, size, w, None, Px(0.0), Px(0.0), Px(900.0), 0, Px(300.0), Px(1200.0), &mut quads);
        drawn.push(quads);
    }
    let [from_groups, from_whole] = drawn;
    for (step, (a, b)) in ["after the shared groups were broken at 300 px", "after the big text dropped the groups"].iter().zip(from_groups.iter().zip(&from_whole)) {
        assert!(!b.is_empty(), "{step}: the precondition: lines drawn");
        assert_eq!(format!("{a:?}"), format!("{b:?}"), "{step}");
    }
}

/// Draws rows 0 to 1000 px of `text`, 16 px at lines 900 px, scrolled
/// down by `scroll` px.
fn draw_scrolled(e: &mut TextEngine, text: &str, scroll: f32) -> Vec<GlyphQuad> {
    let mut quads: Vec<GlyphQuad> = Vec::new();
    e.shape_visible_into(text, px(16.0), Some(Px(900.0)), None, Px(0.0), Px(-scroll), Px(900.0), 0, Px(0.0), Px(1000.0), &mut quads);
    quads
}

/// A label of 64 bytes or more (`LAYOUT_KEPT_FROM_BYTES`): the engine
/// keeps its lay-out.
fn kept_label(page: &str, number: usize) -> String {
    let label: String = format!("{page} label number {number:04}, long enough for the engine to keep its lay-out.");
    assert!(label.len() >= LAYOUT_KEPT_FROM_BYTES && label.len() < GROUPS_FROM_BYTES);
    label
}

/// A long text on screen keeps its lay-outs when another text is laid
/// out past `LAYOUT_TEXT_BYTES_KEPT`, after two frames that drew it from
/// its kept quads, which read no lay-out: its next scroll lays nothing
/// out.
///
/// Red when a limit drops every lay-out but the new text's: a status line
/// laid out beside a file of 1 MB has the file laid out whole at its next
/// scroll, about 220 ms on a PC. Red too when a draw from kept quads
/// counts as no use.
#[test]
fn a_long_text_on_screen_keeps_its_lay_outs_when_a_label_is_laid_out() {
    let mut e = engine();
    let text: String = paragraphs(800);
    assert!(text.len() > LAYOUT_TEXT_BYTES_KEPT, "the precondition: {} bytes, more than the engine keeps", text.len());
    e.start_frame();
    e.measure(&text, px(16.0), Some(Px(900.0)), None);
    assert!(!draw_scrolled(&mut e, &text, 0.0).is_empty(), "the precondition: the first screen is drawn");
    for _ in 0..2 {
        e.start_frame();
        draw_scrolled(&mut e, &text, 0.0);
    }
    e.take_work();
    e.measure("A status line of seventy bytes or so, which says what the app does now.", px(16.0), Some(Px(300.0)), None);
    assert_eq!(e.take_work().texts_laid_out, 1, "the precondition: the status line is laid out");
    draw_scrolled(&mut e, &text, 40.0);
    let work: TextWork = e.take_work();
    assert_eq!(work.shapes_to_draw, 1, "the precondition: the scroll brings new lines into view");
    assert_eq!(work.texts_laid_out, 0, "the scroll reads the kept groups");
}

/// Two long texts on screen that pass `LAYOUT_TEXT_BYTES_KEPT` together
/// keep each other's lay-outs: scrolled side by side a line a frame, they
/// lay nothing out, nor after a status line laid out in a later frame.
/// Their scrolls read no group's lay-out, only what their last call found
/// (`KeptCut`): that counts as using the groups.
///
/// Red when a limit drops every lay-out but the new text's: each text
/// lays the other out again at every new line, and two files of 160 KB
/// scroll at 70 ms a frame on a PC. Red too when a scroll answered from
/// its kept cut counts as no use.
#[test]
fn two_long_texts_on_screen_keep_each_others_lay_outs() {
    let mut e = engine();
    let a: String = paragraphs(450);
    let b: String = a.to_uppercase();
    assert!(a.len() < LAYOUT_TEXT_BYTES_KEPT && a.len() + b.len() > LAYOUT_TEXT_BYTES_KEPT, "the precondition: {} bytes each", a.len());
    e.start_frame();
    for text in [&a, &b] {
        e.measure(text, px(16.0), Some(Px(900.0)), None);
        draw_scrolled(&mut e, text, 0.0);
    }
    e.take_work();
    for frame in 1..=3 {
        e.start_frame();
        for text in [&a, &b] {
            draw_scrolled(&mut e, text, 20.0 * frame as f32);
        }
    }
    let work: TextWork = e.take_work();
    assert_eq!(work.shapes_to_draw, 6, "the precondition: every scroll brings a new line into view");
    assert_eq!(work.texts_laid_out, 0, "the scrolls read the kept groups");
    e.start_frame();
    e.measure("A status line of seventy bytes or so, which says what the app does now.", px(16.0), Some(Px(300.0)), None);
    for text in [&a, &b] {
        draw_scrolled(&mut e, text, 80.0);
    }
    let work: TextWork = e.take_work();
    assert_eq!((work.shapes_to_draw, work.texts_laid_out), (2, 1), "the status line laid out alone");
}

/// Past `LAYOUTS_KEPT` the lay-outs used longest ago are dropped first:
/// a page of labels counts as used when it is laid out, and when it is
/// measured again at another width.
///
/// Red when a limit drops every lay-out: a page shown again at a new
/// width lays out every paragraph, 2.7 ms for 50 on a PC against 0.03 ms
/// to break their lines again. Red too when a lay-out made, or one
/// measured again, does not count as used then.
#[test]
fn past_the_kept_lay_outs_the_ones_used_longest_ago_are_dropped() {
    const { assert!(2 * 400 < LAYOUTS_KEPT && 3 * 400 > LAYOUTS_KEPT, "the precondition: three pages pass the limit, two do not") };
    // Measures a page of 400 labels at `width`, two frames after the
    // page before.
    let page = |e: &mut TextEngine, name: &str, width: f32| -> TextWork {
        e.start_frame();
        e.start_frame();
        e.take_work();
        for number in 0..400 {
            e.measure(&kept_label(name, number), px(16.0), Some(Px(width)), None);
        }
        e.take_work()
    };
    let mut e = engine();
    page(&mut e, "First", 300.0);
    page(&mut e, "Second", 300.0);
    assert_eq!(page(&mut e, "First", 350.0).lines_broken_again, 400, "the precondition: the first page measured again");
    page(&mut e, "Third", 300.0);
    assert_eq!(page(&mut e, "First", 400.0).texts_laid_out, 0, "the first page, measured again after the second was laid out, kept");
    assert_eq!(page(&mut e, "Second", 400.0).texts_laid_out, 400, "the second page dropped");

    let mut e = engine();
    for (name, width) in [("First", 300.0), ("Second", 300.0), ("First", 350.0), ("Third", 300.0), ("Fourth", 300.0)] {
        page(&mut e, name, width);
    }
    assert_eq!(page(&mut e, "Third", 400.0).texts_laid_out, 0, "the third page, laid out after the first was measured again, kept");
    assert_eq!(page(&mut e, "First", 400.0).texts_laid_out, 400, "the first page dropped");
}

/// Before a first `start_frame` no lay-out counts as used: past
/// `LAYOUTS_KEPT` every lay-out but the new text's is dropped, so a host
/// that only measures holds no more than the limits.
///
/// Red when a lay-out made before any frame counts as used: the engine
/// keeps every lay-out it ever made.
#[test]
fn before_a_first_frame_a_limit_drops_every_other_lay_out() {
    let mut e = engine();
    for number in 0..=LAYOUTS_KEPT {
        e.measure(&kept_label("A", number), px(16.0), Some(Px(300.0)), None);
    }
    e.take_work();
    e.measure(&kept_label("A", LAYOUTS_KEPT), px(16.0), Some(Px(400.0)), None);
    let last: TextWork = e.take_work();
    assert_eq!((last.texts_laid_out, last.lines_broken_again), (0, 1), "the label that passed the limit kept its lay-out");
    e.measure(&kept_label("A", 0), px(16.0), Some(Px(400.0)), None);
    assert_eq!(e.take_work().texts_laid_out, 1, "the first label laid out again");
}

/// Cuts `CUT_TEXTS_KEPT` texts of a little more than `GROUPS_FROM_BYTES`
/// into a group each.
fn cut_many_texts(e: &mut TextEngine) -> usize {
    let mut bytes: usize = 0;
    for number in 0..CUT_TEXTS_KEPT {
        let text: String = format!("{number:02} {}", "word ".repeat(GROUPS_FROM_BYTES / 5 + 10));
        bytes += text.len();
        e.measure(&text, px(16.0), Some(Px(900.0)), None);
    }
    assert_eq!(e.take_work().texts_cut, CUT_TEXTS_KEPT as u32, "the precondition: every text is cut");
    bytes
}

/// A long text on screen keeps its cut into groups when `CUT_TEXTS_KEPT`
/// other texts are cut: its next draw from kept quads cuts nothing.
///
/// Red when the engine drops every cut at the limit: a text on screen is
/// cut again, its bytes hashed about twice, after every few dozen keys
/// typed in a long text elsewhere.
#[test]
fn a_long_text_on_screen_keeps_its_cut_when_many_texts_are_cut() {
    let mut e = engine();
    let text: String = paragraphs(250);
    e.start_frame();
    e.measure(&text, px(16.0), Some(Px(900.0)), None);
    draw_scrolled(&mut e, &text, 0.0);
    e.start_frame();
    draw_scrolled(&mut e, &text, 0.0);
    e.take_work();
    cut_many_texts(&mut e);
    e.start_frame();
    draw_scrolled(&mut e, &text, 0.0);
    let work: TextWork = e.take_work();
    assert_eq!((work.shapes_to_draw, work.texts_cut), (0, 0), "drawn from its kept quads and its kept cut");
}

/// A long text back on screen after its cut was dropped, drawn from its
/// kept quads, is cut again, so it keeps its lay-outs while it shows:
/// after another text passes `LAYOUT_TEXT_BYTES_KEPT`, its next scroll
/// lays nothing out.
///
/// Red when a draw from kept quads notes nothing for a text with no cut:
/// its lay-outs, used longest ago, go first, and the scroll lays it out
/// whole.
#[test]
fn a_long_text_back_on_screen_is_cut_again_and_keeps_its_lay_outs() {
    let mut e = engine();
    let text: String = paragraphs(250);
    let other: String = paragraphs(170).to_uppercase();
    e.start_frame();
    e.measure(&text, px(16.0), Some(Px(900.0)), None);
    draw_scrolled(&mut e, &text, 0.0);
    e.start_frame();
    e.start_frame();
    e.take_work();
    let cut_bytes: usize = cut_many_texts(&mut e);
    assert!(text.len() + cut_bytes < LAYOUT_TEXT_BYTES_KEPT && text.len() + cut_bytes + other.len() > LAYOUT_TEXT_BYTES_KEPT, "the precondition: {} + {cut_bytes} + {} bytes", text.len(), other.len());
    e.start_frame();
    e.start_frame();
    draw_scrolled(&mut e, &text, 0.0);
    let back: TextWork = e.take_work();
    assert_eq!((back.shapes_to_draw, back.texts_laid_out, back.texts_cut), (0, 0, 1), "back from its kept quads, cut again");
    e.start_frame();
    draw_scrolled(&mut e, &text, 0.0);
    e.measure(&other, px(16.0), Some(Px(900.0)), None);
    e.take_work();
    draw_scrolled(&mut e, &text, 40.0);
    let work: TextWork = e.take_work();
    assert_eq!(work.shapes_to_draw, 1, "the precondition: the scroll brings new lines into view");
    assert_eq!(work.texts_laid_out, 0, "the scroll reads the kept groups");
}

/// A long text measured before a frame starts, as a page's measures run
/// before a renderer's `start_frame`, keeps its lay-outs through that
/// frame: a label laid out past `LAYOUT_TEXT_BYTES_KEPT` while the frame
/// is drawn drops nothing of it, and its next measure lays nothing out.
///
/// Red when only the frame being drawn counts: a long text measured at a
/// new width every frame and not drawn (below a list's end, while a
/// window is resized) loses its lay-outs to any label of the frame, and
/// is laid out whole at every measure.
#[test]
fn a_text_measured_before_a_frame_starts_keeps_its_lay_outs_through_it() {
    let mut e = engine();
    let text: String = paragraphs(800);
    assert!(text.len() > LAYOUT_TEXT_BYTES_KEPT, "the precondition: {} bytes, more than the engine keeps", text.len());
    e.start_frame();
    e.measure(&text, px(16.0), Some(Px(900.0)), None);
    // The next frame: its measures, then the renderer's `start_frame`.
    e.measure(&text, px(16.0), Some(Px(600.0)), None);
    e.start_frame();
    e.take_work();
    e.measure("A status line of seventy bytes or so, which says what the app does now.", px(16.0), Some(Px(300.0)), None);
    assert_eq!(e.take_work().texts_laid_out, 1, "the precondition: the status line is laid out");
    e.measure(&text, px(16.0), Some(Px(700.0)), None);
    let work: TextWork = e.take_work();
    assert!(work.lines_broken_again > 0, "the precondition: the text is measured at a new width");
    assert_eq!(work.texts_laid_out, 0, "the measure breaks the kept groups' lines again");
}

/// Roboto Regular, the default face, which is no variable font; Sora, a
/// variable font with a weight axis, under "Sora"; Geologica, a variable
/// font with a weight axis and a slant axis, under "Geologica".
fn engine_with_variable_fonts() -> TextEngine {
    let mut e: TextEngine = engine();
    for (key, file) in [("Sora", "Sora Variable.ttf"), ("Geologica", "Geologica Variable.ttf")] {
        let bytes: Vec<u8> = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/Fonts").join(file)).expect("font");
        e.add_face(key, bytes).expect("the file holds a face");
    }
    e
}

/// A bold text in a variable font is laid out in the file's own bold:
/// its letters are wider, so the text is, and a capital stays as tall as
/// the regular one. In a font that is no variable font bold is drawn:
/// the text keeps its width, and a letter grows by its thicker outline.
///
/// Red when a variable font's bold is drawn like any other face's: the
/// two widths are equal, and the capital is two rows taller.
#[test]
fn a_variable_fonts_bold_is_its_own_and_is_laid_out() {
    let mut e: TextEngine = engine_with_variable_fonts();
    assert!(e.has_own_bold("Sora") && e.has_own_bold("Sora#bold") && !e.has_own_italic("Sora"), "Sora has a weight axis and no slant");
    assert!(!e.has_own_bold("assets/Fonts/Roboto Regular.ttf") && !e.has_own_bold("no such key"), "a font with no axis has no bold of its own");
    let words: &str = "The quick brown fox";
    let plain: SizePx = e.measure(words, px(24.0), None, Some("Sora"));
    let bold: SizePx = e.measure(words, px(24.0), None, Some("Sora#bold"));
    assert!(bold.w > plain.w + Px(4.0), "Sora's own bold is wider, 7 px in 245: {bold:?} vs {plain:?}");
    assert_eq!(bold.h, plain.h, "and as tall: one file, one line height");
    assert_eq!(e.measure(words, px(24.0), None, Some("Sora#bold-italic")), bold, "Sora has no slant: italic is drawn, and moves no letter");
    assert_eq!(e.measure(words, px(24.0), None, Some("Sora#italic")), plain, "a drawn italic alone keeps the regular letters' room");
    assert!(e.narrowest_wrap(words, px(24.0), Some("Sora#bold")) > e.narrowest_wrap(words, px(24.0), Some("Sora")), "its longest word is wider in the bold too");
    let plain_h: GlyphQuad = e.glyph("H", Px(48.0), Some("Sora")).unwrap();
    let bold_h: GlyphQuad = e.glyph("H", Px(48.0), Some("Sora#bold")).unwrap();
    assert!(bold_h.w > plain_h.w, "thicker stems: {bold_h:?} vs {plain_h:?}");
    assert!(bold_h.h <= plain_h.h + Px(1.0), "the file's own bold capital is as tall as the regular one: {bold_h:?} vs {plain_h:?}");
    let roboto: &str = "assets/Fonts/Roboto Regular.ttf";
    let drawn_plain: GlyphQuad = e.glyph("H", Px(48.0), Some(roboto)).unwrap();
    let drawn_bold: GlyphQuad = e.glyph("H", Px(48.0), Some(&styled_key(roboto, true, false))).unwrap();
    assert!(drawn_bold.h >= drawn_plain.h + Px(2.0), "a drawn bold grows with its outline: {drawn_bold:?} vs {drawn_plain:?}");
}

/// The quads of a bold text in a variable font sit where its own bold
/// letters do: the last letter starts further right than in the regular
/// text, and the two draws keep quads of their own.
///
/// Red when a draw reads the regular text's lay-out for the bold one:
/// bold letters at the regular letters' places, each cut by the next.
#[test]
fn a_variable_fonts_bold_text_is_drawn_where_it_is_measured() {
    let mut e: TextEngine = engine_with_variable_fonts();
    let last_x = |e: &mut TextEngine, font: &str| e.shape("mmmmmmmm", px(24.0), None, Some(font), Px(0.0), Px(0.0), Px(1000.0), 0).last().unwrap().x;
    let (plain, bold): (Px, Px) = (last_x(&mut e, "Sora"), last_x(&mut e, "Sora#bold"));
    assert!(bold > plain + Px(1.0), "seven wider letters before the last: {bold} vs {plain}");
    assert_eq!(last_x(&mut e, "Sora"), plain, "the regular text's quads are still its own");
    let roboto: &str = "assets/Fonts/Roboto Regular.ttf";
    assert_eq!(last_x(&mut e, roboto), last_x(&mut e, &styled_key(roboto, true, false)), "a drawn bold moves no letter");
}

/// A variable font with a slant axis slants its own letters for italic:
/// they lean as far as the axis goes, 12 degrees in Geologica. A font
/// with no such axis is skewed by the engine, 14 degrees.
///
/// Red when the engine skews a font that has a slant of its own (the
/// letter leans 14 degrees), or skews it on top of its own slant.
#[test]
fn a_variable_fonts_slant_is_its_own() {
    let mut e: TextEngine = engine_with_variable_fonts();
    assert!(e.has_own_italic("Geologica") && e.has_own_bold("Geologica"), "Geologica has a slant axis and a weight axis");
    // How far a capital I leans to the right, as a share of its height.
    let lean = |e: &mut TextEngine, key: &str| {
        let upright: GlyphQuad = e.glyph("I", Px(100.0), Some(key)).unwrap();
        let italic: GlyphQuad = e.glyph("I", Px(100.0), Some(&styled_key(key, false, true))).unwrap();
        (italic.w.0 - upright.w.0) / upright.h.0
    };
    let (own, drawn): (f32, f32) = (lean(&mut e, "Geologica"), lean(&mut e, "assets/Fonts/Roboto Regular.ttf"));
    assert!((0.17..0.235).contains(&own), "12 degrees lean 0.21 of the height: {own}");
    assert!((0.235..0.30).contains(&drawn), "14 degrees lean 0.25 of the height: {drawn}");
    let words: &str = "The quick brown fox";
    let both: SizePx = e.measure(words, px(24.0), None, Some("Geologica#bold-italic"));
    assert!(both.w > e.measure(words, px(24.0), None, Some("Geologica#italic")).w + Px(8.0), "its bold is its own too, and wider: {both:?}");
}

/// A letter a variable font lacks comes from another font. In a bold
/// text, where the other font has no bold, the engine draws that letter
/// bold: thicker, as in a face with no bold of its own.
///
/// Red when only the variable font's letters are bold: a Cyrillic word
/// in a bold Sora heading stays regular beside bold Latin letters.
#[test]
fn a_letter_from_a_font_with_no_bold_is_drawn_bold_in_a_bold_text() {
    let mut e: TextEngine = engine_with_variable_fonts();
    // Sora has no Cyrillic: the second letter is Roboto's.
    let quads = |e: &mut TextEngine, font: &str| e.shape("a\u{416}", px(24.0), None, Some(font), Px(0.0), Px(0.0), Px(1000.0), 0);
    let (plain, bold): (Vec<GlyphQuad>, Vec<GlyphQuad>) = (quads(&mut e, "Sora"), quads(&mut e, "Sora#bold"));
    assert_eq!((plain.len(), bold.len()), (2, 2));
    assert_eq!(bold[1].h, plain[1].h + Px(2.0), "Roboto's letter is thickened, 1.2 px at 24 px: {:?} vs {:?}", bold[1], plain[1]);
    assert!(bold[0].h <= plain[0].h + Px(1.0), "Sora's letter is its own bold, not thickened: {:?} vs {:?}", bold[0], plain[0]);
}

/// A task's Check in a Document sits the same count of pixels from its
/// block's letters on every block, on a screen of 1.25 pixels an epx
/// where the blocks start between pixels (10 epx apart is 12.5 pixels).
///
/// Red when a Check is placed from its block's corner as laid out: a
/// renderer rounds the Check apart from the block's letters, and it sits
/// a pixel lower beside one task than beside the next.
#[test]
fn a_documents_task_check_is_whole_pixels_from_its_blocks_letters() {
    const SCALE: f32 = 1.25;
    let compiled = gogo_ui::compile("text_theme Wide spacing=10 {\n h2 font_size=20\n}\ntheme {\n text_theme = Wide\n}\nView v {\n Document doc width=fill, height=fill, margin_top=4.1, padding=3, font_size=14\n}", &|_| None);
    assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let mut page: gogo_ui::Page = compiled.page;
    let mut runtime: gogo_ui::runtime::Runtime = gogo_ui::runtime::Runtime::new(&page);
    let doc: gogo_ui::NodeId = page.find("doc").expect("the Document");
    runtime.set_markdown(&mut page, doc, "- [ ] one\n\ntext\n\n- [x] two\n\ntext\n\nmore\n\n- [ ] three");
    let engine: RefCell<TextEngine> = RefCell::new(engine());
    let measure: EpxMeasure<'_> = EpxMeasure { engine: &engine, px_per_epx: PxPerEpx(SCALE), font: None, images: &[] };
    let mut input: gogo_ui::Input = gogo_ui::Input::new();
    let mut kept: gogo_ui::KeptFrame = gogo_ui::KeptFrame::default();
    let mut draws: Vec<gogo_ui::Draw> = Vec::new();
    for _ in 0..2 {
        input.tick(&page, &mut runtime, kept.frame(), 0.0);
        runtime.tick(&mut page, 0.0);
        kept.frame_retained(&mut runtime, &mut page, gogo_ui::RectEpx::new(0.0, 0.0, 400.0, 600.0), &measure, &mut draws, None);
    }
    // As a renderer rounds a text's corner and a box's.
    let on_screen = |at: Epx| -> f32 { (at.0 * SCALE).round() };
    let rects: &[gogo_ui::RectEpx] = kept.frame().rects();
    let mut steps: Vec<(f32, f32, f32, f32)> = Vec::new();
    for draw in &draws {
        let gogo_ui::Draw::RichText { rich, rect, .. } = draw else { continue };
        let Some(line_box) = page.rich(*rich).boxes().iter().find(|line_box| line_box.task.is_some()) else { continue };
        assert!(line_box.is_node(), "the task's box holds its Check");
        let check: gogo_ui::RectEpx = rects[line_box.node.index()];
        steps.push((on_screen(check.x) - on_screen(rect.x), on_screen(check.y) - on_screen(rect.y), on_screen(check.x + check.w) - on_screen(check.x), on_screen(check.y + check.h) - on_screen(check.y)));
    }
    assert_eq!(steps.len(), 3, "each task's block is drawn: {steps:?}");
    assert!(steps.iter().all(|step| *step == steps[0]), "each Check's corner from its block's, and its size, in pixels: {steps:?}");
}

/// How many glyphs each line of `quads` holds, top line first: a text
/// read left to right, so a glyph left of the one before it starts a
/// line.
fn glyphs_a_line(quads: &[GlyphQuad]) -> Vec<usize> {
    let mut lines: Vec<usize> = Vec::new();
    for (index, quad) in quads.iter().enumerate() {
        if index == 0 || quad.x < quads[index - 1].x {
            lines.push(0);
        }
        *lines.last_mut().expect("a line was pushed") += 1;
    }
    lines
}

/// A wrapped text whose key ends its lines as its bold look does
/// (`gogo_ui::font_style::lines_key`) is drawn in its regular letters,
/// each line ended where the bold text ends it: a text short enough to
/// keep its places alone, and one long enough to keep its lay-out.
/// Its measure is as wide as the bold text's, at the first width and at
/// a second one. A face with no bold of its own ends its own lines.
///
/// Red when the regular text ends its own lines (a word more fits on a
/// line than in bold, so the word changes line when the text turns
/// bold), and when a second width breaks the kept lay-out's own lines.
#[test]
fn a_text_takes_its_line_ends_from_its_bold_look() {
    let mut e: TextEngine = engine_with_variable_fonts();
    let lines: String = gogo_ui::font_style::lines_key("Sora", (false, false), (true, false));
    for words in ["The quick brown fox jumps over the lazy dog", "The quick brown fox jumps over the lazy dog and runs on, far past the hill, to where the next line ends"] {
        // A width at which the bold text ends a line one word sooner
        // than the regular text.
        let width: Px = (200..700).map(|width| Px(width as f32)).find(|width| glyphs_a_line(&e.shape(words, px(24.0), Some(*width), Some("Sora"), Px(0.0), Px(0.0), *width, 0)) != glyphs_a_line(&e.shape(words, px(24.0), Some(*width), Some("Sora#bold"), Px(0.0), Px(0.0), *width, 0))).expect("some width folds the two apart");
        let shape = |e: &mut TextEngine, font: &str, width: Px| e.shape(words, px(24.0), Some(width), Some(font), Px(0.0), Px(0.0), width, 0);
        let (regular, bold, taken): (Vec<GlyphQuad>, Vec<GlyphQuad>, Vec<GlyphQuad>) = (shape(&mut e, "Sora", width), shape(&mut e, "Sora#bold", width), shape(&mut e, &lines, width));
        assert_ne!(glyphs_a_line(&regular), glyphs_a_line(&bold), "{words:?} at {width}");
        assert_eq!(glyphs_a_line(&taken), glyphs_a_line(&bold), "each line holds the letters the bold line holds: {words:?} at {width}");
        // A letter's quad is a pixel wider or narrower by where it
        // stands between two pixels: the sums tell the two looks apart.
        let ink = |quads: &[GlyphQuad]| quads.iter().map(|quad| quad.w.0).sum::<f32>();
        assert!((ink(&taken) - ink(&regular)).abs() < (ink(&bold) - ink(&regular)) / 4.0, "in the regular letters: {} regular, {} bold, {} taken", ink(&regular), ink(&bold), ink(&taken));
        assert_eq!(e.measure(words, px(24.0), Some(width), Some(&lines)), e.measure(words, px(24.0), Some(width), Some("Sora#bold")), "the room of the look whose lines it takes");
        // Another width: the lines are the bold text's there too.
        let narrower: Px = width - Px(60.0);
        assert_eq!(glyphs_a_line(&shape(&mut e, &lines, narrower)), glyphs_a_line(&shape(&mut e, "Sora#bold", narrower)), "{words:?} at {narrower}");
        assert_eq!(e.measure(words, px(24.0), Some(narrower), Some(&lines)).h, e.measure(words, px(24.0), Some(narrower), Some("Sora#bold")).h);
        // One line: nothing to take.
        assert_eq!(e.measure(words, px(24.0), None, Some(&lines)), e.measure(words, px(24.0), None, Some("Sora")));
    }
    // Roboto's bold is drawn and moves no letter: its own lines.
    let roboto: &str = "assets/Fonts/Roboto Regular.ttf";
    let words: &str = "The quick brown fox jumps over the lazy dog";
    let roboto_lines: String = gogo_ui::font_style::lines_key(roboto, (false, false), (true, false));
    let places = |quads: Vec<GlyphQuad>| quads.iter().map(|quad| (quad.x, quad.y)).collect::<Vec<(Px, Px)>>();
    assert_eq!(places(e.shape(words, px(24.0), Some(Px(200.0)), Some(&roboto_lines), Px(0.0), Px(0.0), Px(200.0), 0)), places(e.shape(words, px(24.0), Some(Px(200.0)), Some(roboto), Px(0.0), Px(0.0), Px(200.0), 0)));
    // The italic look with the bold look's lines: the style still reads
    // off the key's end.
    let italic_lines: String = gogo_ui::font_style::lines_key("Sora", (false, true), (true, false));
    assert_eq!(glyphs_a_line(&e.shape(words, px(24.0), Some(Px(300.0)), Some(&italic_lines), Px(0.0), Px(0.0), Px(300.0), 0)), glyphs_a_line(&e.shape(words, px(24.0), Some(Px(300.0)), Some("Sora#bold"), Px(0.0), Px(0.0), Px(300.0), 0)));
}
