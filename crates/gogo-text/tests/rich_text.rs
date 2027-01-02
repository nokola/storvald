//! Rich texts on real fonts: runs of formats laid out, measured and drawn
//! (`TextEngine::measure_rich`, `TextEngine::shape_rich_into`).
//!
//! Needed as a file of its own, outside `src`, because every test here
//! reads the Roboto files in `assets/Fonts` at the top of the repository,
//! and a crates.io package does not carry them (`Cargo.toml`'s
//! `exclude`).

use gogo_text::{EpxMeasure, GROUPS_FROM_BYTES, GlyphQuad, LAYOUT_KEPT_FROM_BYTES, RichInLabel, RunRect, RunRectKind, TextEngine, TextPx, TextWork};
use gogo_ui::layout::ShownRich;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Epx, FontKey, LineBox, FormatId, NodeId, Px, PxPerEpx, RectEpx, RichStr, RichText, SizeEpx, SizePx, TextAlign, TextFormat, TextMeasure, TextRun};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::{Cell, RefCell};

/// The tests' allocator: counts a thread's allocations while that thread
/// asks (`allocations`).
///
/// Counts per thread, because cargo runs this file's tests at the same
/// time.
struct CountingAllocator;

thread_local! {
    static IS_COUNTING: Cell<bool> = const { Cell::new(false) };
    static COUNTED: Cell<usize> = const { Cell::new(0) };
}

#[global_allocator]
static COUNTING_ALLOCATOR: CountingAllocator = CountingAllocator;

fn note_allocation() {
    let _ = IS_COUNTING.try_with(|is_counting| {
        if is_counting.get() {
            let _ = COUNTED.try_with(|counted| counted.set(counted.get() + 1));
        }
    });
}

unsafe impl GlobalAlloc for CountingAllocator {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        note_allocation();
        unsafe { System.alloc(layout) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        note_allocation();
        unsafe { System.realloc(ptr, layout, new_size) }
    }
}

/// The allocations `work` makes on this thread.
fn allocations(work: impl FnOnce()) -> usize {
    COUNTED.with(|counted| counted.set(0));
    IS_COUNTING.with(|is_counting| is_counting.set(true));
    work();
    IS_COUNTING.with(|is_counting| is_counting.set(false));
    COUNTED.with(|counted| counted.get())
}

const REGULAR_KEY: &str = "assets/Fonts/Roboto Regular.ttf";

/// Roboto Regular, the default face, and Roboto Bold under "Bold".
fn engine() -> (TextEngine, FontKey) {
    let regular: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("font");
    let bold: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Bold.ttf")).expect("font");
    let mut e: TextEngine = TextEngine::new([(REGULAR_KEY, regular)]);
    let bold_key: FontKey = e.add_face("Bold", bold).expect("the file holds a face");
    (e, bold_key)
}

/// Text of `font_size` device pixels on a screen with 1 device pixel per
/// epx: the line gap is 1 pixel.
fn px(font_size: f32) -> TextPx {
    TextPx::from_epx(Epx(font_size), PxPerEpx::ONE)
}

/// `rich` in a label of 20 px in the default face.
fn in_label(rich: RichStr<'_>) -> RichInLabel<'_> {
    RichInLabel { rich, size: px(20.0), font: None, px_per_epx: PxPerEpx::ONE, scale: 1.0 }
}

/// `rich` drawn in a box `box_w` wide, wrapped at `max_width`, the pen at
/// the origin.
fn draw_rich(e: &mut TextEngine, rich: RichInLabel<'_>, max_width: Option<Px>, box_w: Px) -> (Vec<GlyphQuad>, Vec<RunRect>) {
    let (mut glyphs, mut rects): (Vec<GlyphQuad>, Vec<RunRect>) = (Vec::new(), Vec::new());
    e.shape_rich_into(rich, max_width, Px(0.0), Px(0.0), box_w, 0, &mut glyphs, &mut rects);
    (glyphs, rects)
}

/// Where a quad sits and what it shows, its format left out.
fn place(quad: &GlyphQuad) -> (Px, Px, Px, Px, [u32; 4], bool, u32) {
    (quad.x, quad.y, quad.w, quad.h, quad.uv.map(f32::to_bits), quad.color, quad.page)
}

fn color(hex: u32) -> Color_Straight_Srgb_4xU8_RGBA {
    Color_Straight_Srgb_4xU8_RGBA::opaque(hex)
}

/// Lines of plain words: `lines` of them, each about 55 bytes.
fn lines_of_words(lines: usize) -> String {
    (0..lines).map(|line| format!("line {line} of words that wrap at a narrow width and go on\n")).collect()
}

/// A rich text whose formats only paint (a color), cut in the middle of a
/// word and at a space, measures and draws as its letters do in a plain
/// label: one lay-out rule for both, and a format that paints moves no
/// letter. At three widths and four lengths: a label, a wrapping
/// sentence, a text past `LAYOUT_KEPT_FROM_BYTES`, and one past
/// `GROUPS_FROM_BYTES`.
///
/// Red when a rich text's lines sit by another rule than a plain text's,
/// or a run's end splits the shaping (the kerned "Wa" moves apart).
#[test]
fn a_rich_text_whose_formats_only_paint_sits_as_its_plain_text() {
    let red: TextFormat = TextFormat { color: Some(color(0xFF0000)), ..TextFormat::PLAIN };
    let long: String = lines_of_words(3);
    let longer: String = lines_of_words(GROUPS_FROM_BYTES / 40);
    assert!(longer.len() > GROUPS_FROM_BYTES);
    let texts: [(&str, &str, &str); 4] = [
        ("W", "ave hello", ""),
        ("The quick brown fox ", "jumps", " over the lazy dog"),
        ("Saved to ", "notes.md", &long),
        ("Wave ", "and", &longer),
    ];
    for (before, colored, after) in texts {
        let mut rich: RichText = RichText::new();
        rich.push(before);
        rich.push_with(colored, &red);
        rich.push(after);
        let plain: String = format!("{before}{colored}{after}");
        assert_eq!(rich.text(), plain);
        for width in [None, Some(Px(120.0)), Some(Px(300.0))] {
            let (mut e, _) = engine();
            let label: RichInLabel<'_> = in_label(rich.as_rich_str());
            let box_w: Px = width.unwrap_or(Px(0.0));
            assert_eq!(e.measure_rich(label, width), e.measure(&plain, px(20.0), width, None), "{plain:.20} at {width:?}");
            let (glyphs, rects) = draw_rich(&mut e, label, width, box_w);
            let plain_glyphs: Vec<GlyphQuad> = e.shape(&plain, px(20.0), width, None, Px(0.0), Px(0.0), box_w, 0);
            assert_eq!(glyphs.iter().map(place).collect::<Vec<_>>(), plain_glyphs.iter().map(place).collect::<Vec<_>>(), "{plain:.20} at {width:?}");
            assert!(rects.is_empty(), "no underline, no background");
        }
    }
}

/// Each glyph names its run's format, so a renderer tints it.
///
/// Red when the formats are lost on the way to the quads: every letter
/// shows in the label's color.
#[test]
fn each_glyph_names_its_runs_format() {
    let (mut e, _) = engine();
    let red: TextFormat = TextFormat { color: Some(color(0xFF0000)), ..TextFormat::PLAIN };
    let mut rich: RichText = RichText::new();
    rich.push("ab");
    rich.push_with("cd", &red);
    rich.push("e");
    let (glyphs, _) = draw_rich(&mut e, in_label(rich.as_rich_str()), None, Px(0.0));
    let formats: Vec<FormatId> = glyphs.iter().map(|glyph| glyph.format).collect();
    assert_eq!(formats, [0, 0, 1, 1, 0].map(FormatId::new));
    // The same letters and formats, cut elsewhere: a lay-out of their own.
    let mut cut_elsewhere: RichText = RichText::new();
    cut_elsewhere.push("a");
    cut_elsewhere.push_with("bcd", &red);
    cut_elsewhere.push("e");
    let (glyphs, _) = draw_rich(&mut e, in_label(cut_elsewhere.as_rich_str()), None, Px(0.0));
    let formats: Vec<FormatId> = glyphs.iter().map(|glyph| glyph.format).collect();
    assert_eq!(formats, [0, 1, 1, 1, 0].map(FormatId::new));
    let plain: Vec<GlyphQuad> = e.shape("abcde", px(20.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    assert!(plain.iter().all(|glyph| glyph.format == FormatId::FIRST), "a plain text's glyphs name the first format");
}

/// A run in a bigger size makes its own line taller, and only that one:
/// the lines above it sit where a plain text's do, and the label grows
/// by what the line grew.
///
/// Red when every line keeps the label's height: the big word's letters
/// reach into the line above.
#[test]
fn a_bigger_run_makes_its_line_taller_and_the_others_keep_theirs() {
    let (mut e, _) = engine();
    let big: TextFormat = TextFormat { font_size: Some(Epx(40.0)), ..TextFormat::PLAIN };
    let mut rich: RichText = RichText::new();
    rich.push("one two three four ");
    rich.push_with("BIG", &big);
    rich.push(" five six seven eight");
    let plain: String = rich.text().to_string();
    let width: Option<Px> = Some(Px(160.0));
    let label: RichInLabel<'_> = in_label(rich.as_rich_str());
    let plain_size: SizePx = e.measure(&plain, px(20.0), width, None);
    let size: SizePx = e.measure_rich(label, width);
    assert!(size.h > plain_size.h + Px(10.0), "the big word's line is taller: {size:?} against {plain_size:?}");
    let (glyphs, _) = draw_rich(&mut e, label, width, Px(160.0));
    let plain_glyphs: Vec<GlyphQuad> = e.shape(&plain, px(20.0), width, None, Px(0.0), Px(0.0), Px(160.0), 0);
    assert_eq!(glyphs.len(), plain_glyphs.len());
    // The first line's letters, in both: "one two three" at 160 px.
    let first_line: usize = plain_glyphs.iter().take_while(|glyph| glyph.y < Px(20.0)).count();
    assert_eq!(first_line, 11);
    assert_eq!(glyphs[..first_line].iter().map(place).collect::<Vec<_>>(), plain_glyphs[..first_line].iter().map(place).collect::<Vec<_>>(), "the first line sits as a plain text's");
    let big_glyphs: Vec<&GlyphQuad> = glyphs.iter().filter(|glyph| glyph.format == FormatId::new(1)).collect();
    assert_eq!(big_glyphs.len(), 3);
    let tallest_small: Px = glyphs.iter().filter(|glyph| glyph.format == FormatId::FIRST).map(|glyph| glyph.h).fold(Px(0.0), Px::max);
    assert!(big_glyphs.iter().all(|glyph| glyph.h > tallest_small), "the big word's letters are drawn at its size");
    let first_line_bottom: Px = glyphs[..first_line].iter().map(|glyph| glyph.y + glyph.h).fold(Px(0.0), Px::max);
    assert!(big_glyphs.iter().all(|glyph| glyph.y >= first_line_bottom), "the big word stays below the line above it");
}

/// A run in a size of its own is laid out in that size: alone, it
/// measures as a label of that size, and a line after a taller one moves
/// down by what that line grew, so the text's lines stack inside its
/// measured height.
///
/// Red when a format's size only scales the drawn letters (they overlap
/// at the label's advances), or when a rich text's lines are placed at
/// the label's own line height (the next line rides up into the tall
/// one, out of step with the measure).
#[test]
fn a_run_in_its_own_size_is_laid_out_in_it() {
    let (mut e, _) = engine();
    let big: TextFormat = TextFormat { font_size: Some(Epx(40.0)), ..TextFormat::PLAIN };
    let mut alone: RichText = RichText::new();
    alone.push_with("BIG word", &big);
    assert_eq!(e.measure_rich(in_label(alone.as_rich_str()), None), e.measure("BIG word", px(40.0), None, None), "a run alone measures as a label of its size");
    let mut two_lines: RichText = RichText::new();
    two_lines.push("small ");
    two_lines.push_with("BIG", &big);
    two_lines.push("\nnext");
    let plain: String = two_lines.text().to_string();
    let label: RichInLabel<'_> = in_label(two_lines.as_rich_str());
    let grown: Px = e.measure_rich(label, None).h - e.measure(&plain, px(20.0), None, None).h;
    assert!(grown > Px(15.0), "the first line grew: {grown}");
    let (glyphs, _) = draw_rich(&mut e, label, None, Px(0.0));
    let plain_glyphs: Vec<GlyphQuad> = e.shape(&plain, px(20.0), None, None, Px(0.0), Px(0.0), Px(0.0), 0);
    let next = |glyphs: &[GlyphQuad]| glyphs[glyphs.len() - 4..].iter().map(|glyph| glyph.y).collect::<Vec<Px>>();
    let moved: Vec<Px> = next(&plain_glyphs).iter().map(|y| *y + grown).collect();
    assert_eq!(next(&glyphs), moved, "\"next\" sits a grown line lower than in the plain text");
}

/// A format that only paints changes no lay-out: a run turned to another
/// color, struck through, underlined, given a background or made bold or
/// italic lays nothing out again. A color alone is not even shaped again: a renderer
/// tints the kept quads by their format.
///
/// Red when a paint format is in the lay-out's key: a hover that recolors
/// a link lays its sentence out again.
#[test]
fn a_format_that_only_paints_lays_nothing_out_again() {
    let (mut e, _) = engine();
    let laid_and_shaped = |work: TextWork| (work.texts_laid_out, work.shapes_to_draw);
    let sentence = |format: &TextFormat| {
        let mut rich: RichText = RichText::new();
        rich.push("By continuing you accept the ");
        rich.push_with("terms of use", format);
        rich.push(".");
        rich
    };
    let width: Option<Px> = Some(Px(200.0));
    let link: RichText = sentence(&TextFormat { color: Some(color(0x2060FF)), ..TextFormat::PLAIN });
    let _ = e.measure_rich(in_label(link.as_rich_str()), width);
    let _ = draw_rich(&mut e, in_label(link.as_rich_str()), width, Px(200.0));
    assert_eq!(laid_and_shaped(e.take_work()), (1, 1), "the first show lays out once and shapes once");
    let hovered: RichText = sentence(&TextFormat { color: Some(color(0xFF8000)), ..TextFormat::PLAIN });
    let _ = e.measure_rich(in_label(hovered.as_rich_str()), width);
    let _ = draw_rich(&mut e, in_label(hovered.as_rich_str()), width, Px(200.0));
    assert_eq!(laid_and_shaped(e.take_work()), (0, 0), "another color: the kept quads");
    // Struck through first: after a color alone, only its own word keeps
    // the kept quads from being drawn without its line.
    for format in [
        TextFormat { is_struck_through: true, ..TextFormat::PLAIN },
        TextFormat { is_underlined: true, ..TextFormat::PLAIN },
        TextFormat { background: Some(color(0xFFFF00)), ..TextFormat::PLAIN },
        TextFormat { is_bold: true, ..TextFormat::PLAIN },
        TextFormat { is_italic: true, ..TextFormat::PLAIN },
    ] {
        let rich: RichText = sentence(&format);
        assert_eq!(e.measure_rich(in_label(rich.as_rich_str()), width), e.measure_rich(in_label(link.as_rich_str()), width), "{format:?} keeps the size");
        let _ = draw_rich(&mut e, in_label(rich.as_rich_str()), width, Px(200.0));
        assert_eq!(laid_and_shaped(e.take_work()), (0, 1), "{format:?}: drawn anew, laid out never");
    }
    let bigger: RichText = sentence(&TextFormat { font_size: Some(Epx(24.0)), ..TextFormat::PLAIN });
    let _ = e.measure_rich(in_label(bigger.as_rich_str()), width);
    assert_eq!(e.take_work().texts_laid_out, 1, "a size of its own is laid out");
}

/// A run's format draws its letters bold or in another face: bold thickens
/// each letter as a `#bold` font key does, and a face of its own lays the
/// run out in that face's advances.
///
/// Red when a format's bold or face is not read: the run formats like the
/// rest of the label.
#[test]
fn a_run_is_drawn_bold_or_in_its_own_face() {
    let (mut e, bold_key) = engine();
    let mut rich: RichText = RichText::new();
    rich.push("H");
    rich.push_with("H", &TextFormat { is_bold: true, ..TextFormat::PLAIN });
    let (glyphs, _) = draw_rich(&mut e, in_label(rich.as_rich_str()), None, Px(0.0));
    let (plain, bold) = (&glyphs[0], &glyphs[1]);
    assert_eq!((bold.w - plain.w, bold.h - plain.h), (Px(1.0), Px(1.0)), "20 px bold's strokes are a pixel thicker: {glyphs:?}");
    assert_eq!(bold.y + bold.h, plain.y + plain.h, "bold keeps its baseline: {glyphs:?}");
    let in_bold_face = |text: &str| {
        let mut rich: RichText = RichText::new();
        rich.push_with(text, &TextFormat { font: Some(bold_key.clone()), ..TextFormat::PLAIN });
        rich
    };
    let words: &str = "The quick brown fox";
    let heavy: RichText = in_bold_face(words);
    assert_eq!(e.measure_rich(in_label(heavy.as_rich_str()), None), e.measure(words, px(20.0), None, Some("Bold")), "a run in its face measures as a label in that face");
    assert!(e.measure_rich(in_label(heavy.as_rich_str()), None).w > e.measure(words, px(20.0), None, None).w + Px(1.0), "Roboto Bold is wider than Regular");
}

/// An underline sits under its run's letters, from the run's first
/// letter to the next run's; a background reaches from above the run's
/// letters to below them. A run with neither has no rectangle.
///
/// Red when the rects are placed off their run, or a run with no
/// underline gets one.
#[test]
fn an_underline_and_a_background_cover_their_run() {
    let (mut e, _) = engine();
    let mut rich: RichText = RichText::new();
    rich.push("Read the ");
    rich.push_with("terms", &TextFormat { is_underlined: true, ..TextFormat::PLAIN });
    rich.push(" and the ");
    rich.push_with("notes", &TextFormat { background: Some(color(0xFFFF00)), ..TextFormat::PLAIN });
    rich.push(" now");
    let (glyphs, rects) = draw_rich(&mut e, in_label(rich.as_rich_str()), None, Px(0.0));
    assert_eq!(rects.len(), 2, "{rects:?}");
    let of_format = |format: u16| glyphs.iter().filter(move |glyph| glyph.format == FormatId::new(format));
    let underline: RunRect = rects[0];
    assert!(underline.kind == RunRectKind::Underline && underline.format == FormatId::new(1));
    let terms_left: Px = of_format(1).map(|glyph| glyph.x).fold(Px(f32::MAX), Px::min);
    let terms_right: Px = of_format(1).map(|glyph| glyph.x + glyph.w).fold(Px(0.0), Px::max);
    let terms_bottom: Px = of_format(1).map(|glyph| glyph.y + glyph.h).fold(Px(0.0), Px::max);
    assert!((underline.x - terms_left).abs() <= Px(2.0) && (underline.x + underline.w - terms_right).abs() <= Px(3.0), "the underline spans the word: {underline:?}, letters {terms_left}..{terms_right}");
    assert!(underline.y >= terms_bottom - Px(2.0) && underline.y <= terms_bottom + Px(4.0), "just under the letters: {underline:?}, bottom {terms_bottom}");
    assert!(underline.h >= Px(1.0) && underline.h <= Px(3.0));
    let background: RunRect = rects[1];
    assert!(background.kind == RunRectKind::Background && background.format == FormatId::new(2));
    for glyph in of_format(2) {
        assert!(glyph.x >= background.x - Px(1.0) && glyph.x + glyph.w <= background.x + background.w + Px(1.0), "{glyph:?} inside {background:?}");
        assert!(glyph.y >= background.y && glyph.y + glyph.h <= background.y + background.h + Px(1.0), "{glyph:?} inside {background:?}");
    }
}

/// A line through words (`~~words~~`) crosses its run's letters, between
/// their top and their bottom, from its first letter to its last; words
/// with none have no line.
///
/// Red when the line is not made, sits under or over the letters, or
/// reaches the words beside them.
#[test]
fn a_line_through_crosses_its_runs_letters() {
    let (mut e, _) = engine();
    let mut rich: RichText = RichText::new();
    // No letter below the baseline: a line under the words is below them.
    rich.push("keep ");
    rich.push_with("note", &TextFormat { is_struck_through: true, ..TextFormat::PLAIN });
    rich.push(" here");
    let (glyphs, rects) = draw_rich(&mut e, in_label(rich.as_rich_str()), None, Px(0.0));
    assert_eq!(rects.len(), 1, "{rects:?}");
    let line: RunRect = rects[0];
    assert!(line.kind == RunRectKind::Strikethrough && line.format == FormatId::new(1), "{line:?}");
    let note = || glyphs.iter().filter(|glyph| glyph.format == FormatId::new(1));
    let left: Px = note().map(|glyph| glyph.x).fold(Px(f32::MAX), Px::min);
    let right: Px = note().map(|glyph| glyph.x + glyph.w).fold(Px(0.0), Px::max);
    let top: Px = note().map(|glyph| glyph.y).fold(Px(f32::MAX), Px::min);
    let bottom: Px = note().map(|glyph| glyph.y + glyph.h).fold(Px(0.0), Px::max);
    assert!((line.x - left).abs() <= Px(2.0) && (line.x + line.w - right).abs() <= Px(3.0), "the line spans the word: {line:?}, letters {left}..{right}");
    assert!(line.y > top && line.y + line.h < bottom, "through the letters: {line:?}, letters {top}..{bottom}");
    assert!(line.h >= Px(1.0) && line.h <= Px(3.0));
}

/// A label's scale (a node scaled by an anim) multiplies a format's own
/// size: a run of 20 epx in a label scaled twice is drawn as one of 40.
///
/// Red when the scale is left out: the run stays small while the label
/// around it grows.
#[test]
fn a_scaled_label_scales_its_formats_sizes() {
    let (mut e, _) = engine();
    let mut sized: RichText = RichText::new();
    sized.push_with("Hello", &TextFormat { font_size: Some(Epx(20.0)), ..TextFormat::PLAIN });
    let scaled: RichInLabel<'_> = RichInLabel { scale: 2.0, size: px(40.0), ..in_label(sized.as_rich_str()) };
    let mut plain: RichText = RichText::new();
    plain.push("Hello");
    let twice: RichInLabel<'_> = RichInLabel { size: px(40.0), ..in_label(plain.as_rich_str()) };
    assert_eq!(e.measure_rich(scaled, None), e.measure_rich(twice, None));
    let (scaled_glyphs, _) = draw_rich(&mut e, scaled, None, Px(0.0));
    let (twice_glyphs, _) = draw_rich(&mut e, twice, None, Px(0.0));
    assert_eq!(scaled_glyphs.iter().map(place).collect::<Vec<_>>(), twice_glyphs.iter().map(place).collect::<Vec<_>>());
}

/// A run with a size of its own is drawn as large as a label of that size on
/// a screen at 150 %: 13 epx are 19.5 pixels for both.
///
/// Red when a format's size is turned into pixels by another rule than a
/// label's: a word in the middle of a line is then a little smaller than the
/// same word in the label beside it.
#[test]
fn a_run_in_its_own_size_is_as_large_as_a_label_of_that_size() {
    let (mut e, _) = engine();
    let at_150: PxPerEpx = PxPerEpx(1.5);
    let mut sized: RichText = RichText::new();
    sized.push_with("Hello", &TextFormat { font_size: Some(Epx(13.0)), ..TextFormat::PLAIN });
    let mut plain: RichText = RichText::new();
    plain.push("Hello");
    let label: TextPx = TextPx::from_epx(Epx(13.0), at_150);
    assert_eq!(label.font_size, Px(19.5));
    let of_the_run: SizePx = e.measure_rich(RichInLabel { size: label, px_per_epx: at_150, ..in_label(sized.as_rich_str()) }, None);
    let of_the_label: SizePx = e.measure_rich(RichInLabel { size: label, px_per_epx: at_150, ..in_label(plain.as_rich_str()) }, None);
    assert_eq!(of_the_run, of_the_label);
}

/// A rich text is laid out whole however long: it is not cut into groups
/// of paragraphs, and a long one past `GROUPS_FROM_BYTES` is one lay-out.
///
/// Red when a rich text goes the plain road's cut: its runs would be cut
/// with it.
#[test]
fn a_long_rich_text_is_one_lay_out() {
    let (mut e, _) = engine();
    let mut rich: RichText = RichText::new();
    rich.push(&lines_of_words(GROUPS_FROM_BYTES / 40));
    rich.push_with("the end", &TextFormat { is_underlined: true, ..TextFormat::PLAIN });
    assert!(rich.text().len() > GROUPS_FROM_BYTES);
    let _ = e.measure_rich(in_label(rich.as_rich_str()), Some(Px(300.0)));
    let work: TextWork = e.take_work();
    assert_eq!((work.texts_laid_out, work.texts_cut), (1, 0));
}

/// A rich label drawn again allocates nothing: its measure and its quads
/// are kept, and the renderer's lists keep their room. Filled again in
/// place by code with the same letters, it allocates nothing either.
///
/// Red when a draw of a kept rich text builds a list or a key: every
/// frame of a page with a rich label then allocates.
#[test]
fn a_rich_label_drawn_again_allocates_nothing() {
    let (mut e, _) = engine();
    let link: TextFormat = TextFormat { color: Some(color(0x2060FF)), is_underlined: true, ..TextFormat::PLAIN };
    let mut rich: RichText = RichText::new();
    let fill = |rich: &mut RichText| {
        rich.clear();
        rich.push("Saved to ");
        rich.push_with("notes.md", &link);
        rich.push(" in your Documents folder, with the pictures and the text");
    };
    fill(&mut rich);
    let (mut glyphs, mut rects): (Vec<GlyphQuad>, Vec<RunRect>) = (Vec::new(), Vec::new());
    let frame = |e: &mut TextEngine, rich: &RichText, glyphs: &mut Vec<GlyphQuad>, rects: &mut Vec<RunRect>| {
        e.start_frame();
        let label: RichInLabel<'_> = in_label(rich.as_rich_str());
        let _ = e.measure_rich(label, Some(Px(200.0)));
        glyphs.clear();
        rects.clear();
        e.shape_rich_into(label, Some(Px(200.0)), Px(10.0), Px(10.0), Px(200.0), 0, glyphs, rects);
    };
    frame(&mut e, &rich, &mut glyphs, &mut rects);
    assert!(!glyphs.is_empty() && !rects.is_empty());
    assert_eq!(allocations(|| frame(&mut e, &rich, &mut glyphs, &mut rects)), 0, "a frame of a kept rich label");
    assert_eq!(allocations(|| fill(&mut rich)), 0, "the text filled again in its own room");
    assert_eq!(allocations(|| frame(&mut e, &rich, &mut glyphs, &mut rects)), 0, "a frame after the fill");
}

/// A rich text folds to its widest word in that word's own size: a run
/// twice the label's size folds the text to that run's word at twice the
/// size. For a short text and one past `LAYOUT_KEPT_FROM_BYTES`, each
/// after a plain text was laid out.
///
/// Red when a rich text's narrowest width is read from another lay-out
/// than its own: the plain text's laid out before it.
#[test]
fn a_rich_text_folds_to_its_widest_word_in_its_own_size() {
    let big: TextFormat = TextFormat { font_size: Some(Epx(40.0)), ..TextFormat::PLAIN };
    for words in ["a few small words and ", "a few small words, then more of them, and more after that, and "] {
        let (mut e, _) = engine();
        let mut rich: RichText = RichText::new();
        rich.push(words);
        rich.push_with("BIG", &big);
        assert_eq!(rich.text().len() >= LAYOUT_KEPT_FROM_BYTES, words.len() > 30);
        let big_word: Px = e.narrowest_wrap("BIG", px(40.0), None);
        let _ = e.narrowest_wrap("an unrelated plain sentence of other words", px(20.0), None);
        assert_eq!(e.narrowest_wrap_rich(in_label(rich.as_rich_str())), big_word, "{words:.12}");
    }
}

/// A text with a link hands out the place of each of its runs on each
/// line, in epx from the page's top left: the link's on both lines it is
/// broken over, about as tall as its line, the words before it ending
/// where it starts, and each line's places meeting the next line's with
/// no gap. A text with no link hands out none, and asking again
/// allocates nothing.
///
/// Red when a link loses a line, a place is in pixels, the other words
/// have no place, a mouse between two lines finds nothing, or a text
/// with no link pays for places.
#[test]
fn a_text_with_a_link_hands_out_the_places_of_its_runs() {
    let (e, _) = engine();
    let engine: RefCell<TextEngine> = RefCell::new(e);
    let measure: EpxMeasure<'_> = EpxMeasure { engine: &engine, px_per_epx: PxPerEpx(2.0), font: None, images: &[] };
    let size: Epx = Epx(20.0);
    // As wide as "Read the terms of" less half a word: the link breaks
    // after "terms".
    let short: Epx = measure.measure("Read the terms", size, None, None).w;
    let long: Epx = measure.measure("Read the terms of", size, None, None).w;
    let line: Epx = measure.measure("Read", size, None, None).h;
    let mut rich: RichText = RichText::new();
    rich.push("Read the ");
    rich.push_with("terms of use", &TextFormat { tap: Some(gogo_ui::Tap::Run(NodeId::from_index(5))), is_underlined: true, ..TextFormat::PLAIN });
    rich.push(" now.");
    let shown = |rich: RichStr<'static>| ShownRich { rich, font_size: size, rect: RectEpx { x: Epx(10.0), y: Epx(5.0), w: (short + long) / 2.0, h: Epx(300.0) }, halign: TextAlign::Start, valign: TextAlign::Start, is_wrapped: true, font: None };
    let rich: RichStr<'static> = Box::leak(Box::new(rich)).as_rich_str();
    let mut places: Vec<(FormatId, RectEpx)> = Vec::new();
    measure.rich_places(shown(rich), &mut places);
    let link: Vec<RectEpx> = places.iter().filter(|(format, _)| *format == FormatId::new(1)).map(|(_, place)| *place).collect();
    let plain: Vec<RectEpx> = places.iter().filter(|(format, _)| *format == FormatId::new(0)).map(|(_, place)| *place).collect();
    assert_eq!(link.len(), 2, "the link on two lines: {places:?}");
    assert_eq!(plain.len(), 2, "\"Read the \" and \" now.\": {places:?}");
    let near = |a: Epx, b: Epx| (a - b).abs() <= Epx(0.5);
    assert!(near(plain[0].x, Epx(10.0)) && near(plain[0].y, Epx(5.0)), "the first words at the text's top left: {plain:?}");
    assert!(near(plain[0].x + plain[0].w, link[0].x), "\"terms\" starts where \"Read the \" ends: {places:?}");
    assert!(near(link[1].x, Epx(10.0)), "\"of use\" at the second line's start: {link:?}");
    assert!(link[1].y == link[0].y + link[0].h, "the lines meet: {link:?}");
    for place in &places {
        assert!((place.1.h - line).abs() <= Epx(2.0), "as tall as a line ({line}): {place:?}");
    }
    let mut no_link: RichText = RichText::new();
    no_link.push("Read the ");
    no_link.push_with("terms", &TextFormat { is_underlined: true, ..TextFormat::PLAIN });
    let no_link: RichStr<'static> = Box::leak(Box::new(no_link)).as_rich_str();
    places.clear();
    measure.rich_places(shown(no_link), &mut places);
    assert!(places.is_empty(), "{places:?}");
    measure.rich_places(shown(rich), &mut places);
    let count: usize = places.len();
    places.clear();
    assert_eq!(allocations(|| measure.rich_places(shown(rich), &mut places)), 0);
    assert_eq!(places.len(), count);
}

/// A box in a line takes its room there: its bottom on the letters'
/// baseline, or with `is_centered` its middle at the middle of the small
/// letters; a box taller than the letters makes its line taller; no
/// glyph is drawn for its letter (U+FFFC); and the box moves to the
/// next line whole.
///
/// Red when a box is shaped as a letter, sits off the baseline, or is
/// left out of its line's height.
#[test]
fn a_box_in_a_line_takes_its_room_and_sits_on_the_baseline() {
    let (e, _) = engine();
    let engine: RefCell<TextEngine> = RefCell::new(e);
    let measure: EpxMeasure<'_> = EpxMeasure { engine: &engine, px_per_epx: PxPerEpx(2.0), font: None, images: &[] };
    let size: Epx = Epx(20.0);
    let text: &'static str = "Press \u{FFFC} now";
    static RUNS: [TextRun; 1] = [TextRun { len: 13, format: FormatId::FIRST }];
    static LOOKS: [TextFormat; 1] = [TextFormat::PLAIN];
    let rich: RichStr<'static> = RichStr::new(text, &RUNS, &LOOKS).expect("a rich text");
    let with = |w: f32, h: f32, is_centered: bool| -> &'static [LineBox] { Box::leak(Box::new([LineBox { at: 6, node: NodeId::from_index(3), size: SizeEpx::new(w, h), is_centered, image: gogo_ui::NO_IMAGE, corner: gogo_ui::Epx::ZERO, task: None }])) };
    let shown = |boxes: &'static [LineBox], width: f32, is_wrapped: bool| ShownRich { rich: rich.with_boxes(boxes), font_size: size, rect: RectEpx::new(0.0, 0.0, width, 300.0), halign: TextAlign::Start, valign: TextAlign::Start, is_wrapped, font: None };
    let line: Epx = measure.measure("Press now", size, None, None).h;
    // On the baseline: its bottom where "P" ends.
    let small: &'static [LineBox] = with(12.0, 12.0, false);
    let mut boxes: Vec<(NodeId, RectEpx)> = Vec::new();
    measure.rich_boxes(shown(small, 400.0, false), &mut boxes);
    assert_eq!(boxes.len(), 1, "{boxes:?}");
    let (node, place): (NodeId, RectEpx) = boxes[0];
    assert_eq!(node, NodeId::from_index(3));
    assert_eq!((place.w, place.h), (Epx(12.0), Epx(12.0)));
    let press: Epx = measure.measure("Press", size, None, None).w;
    assert!(place.x > press && place.x < press + Epx(8.0), "after \"Press \": {place:?}, \"Press\" {press}");
    let mut glyphs: Vec<GlyphQuad> = Vec::new();
    let mut rects: Vec<RunRect> = Vec::new();
    let in_label: RichInLabel<'_> = RichInLabel { rich: rich.with_boxes(small), size: TextPx::from_epx(size, PxPerEpx(2.0)), font: None, px_per_epx: PxPerEpx(2.0), scale: 1.0 };
    engine.borrow_mut().shape_rich_into(in_label, None, Px(0.0), Px(0.0), Px(800.0), 0, &mut glyphs, &mut rects);
    assert_eq!(glyphs.len(), 8, "\"Pressnow\", no glyph for the box's letter: {glyphs:?}");
    let p_bottom: f32 = (glyphs[0].y + glyphs[0].h).0 / 2.0;
    assert!(((place.y + place.h).0 - p_bottom).abs() <= 1.0, "on the baseline: {place:?}, \"P\" ends at {p_bottom}");
    assert!((measure.measure_rich(rich.with_boxes(small), size, None, None).h - line).abs() <= Epx(1.0), "a small box keeps the line's height");
    // Centered: its middle at the middle of "o" and "w".
    boxes.clear();
    measure.rich_boxes(shown(with(12.0, 12.0, true), 400.0, false), &mut boxes);
    let o: &GlyphQuad = &glyphs[6];
    let o_middle: f32 = (o.y + o.h / 2.0).0 / 2.0;
    assert!(((boxes[0].1.y + boxes[0].1.h / 2.0).0 - o_middle).abs() <= 2.0, "in the middle of the small letters: {:?}, \"o\" at {o_middle}", boxes[0].1);
    // Tall: the line grows.
    let tall: Epx = measure.measure_rich(rich.with_boxes(with(12.0, 60.0, false)), size, None, None).h;
    assert!(tall >= Epx(60.0), "a tall box's line is as tall as it: {tall}");
    // Narrow: the box goes to the second line whole, at its start.
    boxes.clear();
    measure.rich_boxes(shown(with(40.0, 12.0, false), (press + Epx(20.0)).0, true), &mut boxes);
    assert!(boxes[0].1.x <= Epx(0.5) && boxes[0].1.y > Epx(12.0), "on the second line's start: {:?}", boxes[0].1);
}

/// A picture in a line (Markdown's `![words](address)`) is made smaller
/// to the line's width with its shape kept, and drawn where it is placed
/// at that size; it holds no node for a layout to place; inside a link it
/// is pressed as the link, though no word comes before it on its line.
///
/// Red when a picture runs past its line, is drawn at its own size where
/// it was laid out smaller, is handed out as a node's box, or a link's
/// picture cannot be pressed over its whole height.
#[test]
fn a_picture_in_a_line_is_made_smaller_to_the_width_and_pressed_as_its_link() {
    let (e, _) = engine();
    let engine: RefCell<TextEngine> = RefCell::new(e);
    let measure: EpxMeasure<'_> = EpxMeasure { engine: &engine, px_per_epx: PxPerEpx(2.0), font: None, images: &[] };
    let size: Epx = Epx(20.0);
    let line: Epx = measure.measure("after", size, None, None).h;
    let link: TextFormat = TextFormat { tap: Some(gogo_ui::Tap::Link(gogo_ui::LinkId(0))), ..TextFormat::PLAIN };
    let mut rich: RichText = RichText::new();
    rich.push_picture(gogo_ui::ImageKey::new(4), SizeEpx::new(400.0, 200.0), Epx(6.0), &link);
    rich.push(" after");
    let rich: RichStr<'static> = Box::leak(Box::new(rich)).as_rich_str();
    let shown: ShownRich<'static> = ShownRich { rich, font_size: size, rect: RectEpx::new(0.0, 0.0, 100.0, 500.0), halign: TextAlign::Start, valign: TextAlign::Start, is_wrapped: true, font: None };
    let measured: SizeEpx = measure.measure_rich(rich, size, Some(Epx(100.0)), None);
    // On the baseline: its line keeps the letters' room below it.
    assert!(measured.w <= Epx(100.5) && measured.h >= Epx(50.0) + line - Epx(1.0) && measured.h <= Epx(50.0) + line + size * 0.5, "the picture 100 by 50, `after` on the next line: {measured:?}");
    let mut boxes: Vec<(NodeId, RectEpx)> = Vec::new();
    measure.rich_boxes(shown, &mut boxes);
    assert!(boxes.is_empty(), "a picture holds no node: {boxes:?}");
    let in_label: RichInLabel<'_> = RichInLabel { rich, size: TextPx::from_epx(size, PxPerEpx(2.0)), font: None, px_per_epx: PxPerEpx(2.0), scale: 1.0 };
    let (_, rects): (Vec<GlyphQuad>, Vec<RunRect>) = draw_rich(&mut engine.borrow_mut(), in_label, Some(Px(200.0)), Px(200.0));
    let picture: &RunRect = rects.iter().find(|rect| rect.kind == RunRectKind::LineBox(0)).expect("the picture's place");
    assert!((picture.w.0 - 200.0).abs() <= 0.5 && (picture.h.0 - 100.0).abs() <= 0.5, "200 by 100 pixels at 2 a unit: {picture:?}");
    let mut places: Vec<(FormatId, RectEpx)> = Vec::new();
    measure.rich_places(shown, &mut places);
    let pressed: Vec<RectEpx> = places.iter().filter(|(format, _)| rich.format(*format).tap.is_some()).map(|(_, place)| *place).collect();
    assert!(pressed.iter().any(|place| place.w >= Epx(99.0) && place.h >= Epx(49.0)), "the picture is pressed as its link: {places:?}");
    // Words of a link, then its picture taller than them: the link is
    // pressed up to the picture's top.
    let mut tall: RichText = RichText::new();
    tall.push_with("go ", &link);
    tall.push_picture(gogo_ui::ImageKey::new(5), SizeEpx::new(40.0, 50.0), Epx::ZERO, &link);
    let tall: RichStr<'static> = Box::leak(Box::new(tall)).as_rich_str();
    places.clear();
    measure.rich_places(ShownRich { rich: tall, ..shown }, &mut places);
    let pressed: Vec<RectEpx> = places.iter().filter(|(format, _)| tall.format(*format).tap.is_some()).map(|(_, place)| *place).collect();
    assert!(pressed.iter().any(|place| place.h >= Epx(49.0)), "words and a picture of one link, pressed up to the picture's top: {places:?}");
}

/// A run whose format is isolated lays out as its letters between U+2068
/// and U+2069 do, with no mark in the rich text's own letters; with no
/// isolation, the "!" after a Latin file name in a Hebrew sentence goes
/// to the name's other side.
///
/// Red when the engine lays an isolated run out with no isolation, or the
/// marks it adds shift a run's bytes.
#[test]
fn an_isolated_run_keeps_its_direction_apart_with_no_mark_in_its_letters() {
    let (mut e, _) = engine();
    let (before, after): (&str, &str) = ("\u{5e9}\u{5dc}\u{5d5}\u{5dd} ", " \u{5e2}\u{5d5}\u{5dc}\u{5dd}");
    // A size of its own, so a run whose bytes the marks shift wrongly
    // lays other letters out big.
    let big: TextFormat = TextFormat { font_size: Some(Epx(30.0)), ..TextFormat::PLAIN };
    let isolated: TextFormat = TextFormat { is_isolated: true, ..big.clone() };
    let mut rich: RichText = RichText::new();
    rich.push(before);
    rich.push_with("notes.md!", &isolated);
    rich.push(after);
    assert_eq!(rich.as_rich_str().text(), format!("{before}notes.md!{after}"), "no mark in the letters");
    let mut marked: RichText = RichText::new();
    marked.push(before);
    marked.push_with("\u{2068}notes.md!\u{2069}", &big);
    marked.push(after);
    let mut plain: RichText = RichText::new();
    plain.push(before);
    plain.push_with("notes.md!", &big);
    plain.push(after);
    let places = |e: &mut TextEngine, rich: &RichText| -> Vec<(Px, Px, Px, Px)> { draw_rich(e, in_label(rich.as_rich_str()), None, Px(1000.0)).0.iter().map(|quad| (quad.x, quad.y, quad.w, quad.h)).collect() };
    let isolated_places: Vec<(Px, Px, Px, Px)> = places(&mut e, &rich);
    assert_eq!(isolated_places, places(&mut e, &marked), "laid out as the letters with their marks");
    assert_ne!(isolated_places, places(&mut e, &plain), "isolation keeps the \"!\" after the name");
}

/// A point on a drawn letter of a rich text finds that letter, a point in
/// a word finds the word, and each letter's rectangle holds the glyph a
/// draw puts there: on one line, wrapped, centered, with a value kept
/// apart from the words around it (`TextFormat::is_isolated`).
///
/// Red when the engine answers in `parley`'s own places and not the drawn
/// ones (a centered line's shift), or counts an isolated run's marks as
/// letters of the text.
#[test]
fn a_point_on_a_drawn_rich_text_finds_its_letter() {
    let isolated: TextFormat = TextFormat { is_isolated: true, ..TextFormat::PLAIN };
    let mut rich: RichText = RichText::new();
    rich.push("Saved ");
    rich.push_with("notes", &isolated);
    rich.push(" today and tomorrow");
    let text: &str = rich.text();
    for (max_width, box_w, halign) in [(None, Px(0.0), 0u8), (Some(Px(120.0)), Px(120.0), 0), (Some(Px(400.0)), Px(400.0), 1)] {
        let (mut e, _) = engine();
        let label: RichInLabel<'_> = in_label(rich.as_rich_str());
        let (mut glyphs, mut rects): (Vec<GlyphQuad>, Vec<RunRect>) = (Vec::new(), Vec::new());
        e.shape_rich_into(label, max_width, Px(0.0), Px(0.0), box_w, halign, &mut glyphs, &mut rects);
        let mut letters: Vec<(usize, [f32; 4])> = Vec::new();
        for (at, letter) in text.char_indices() {
            let mut found: Vec<[f32; 4]> = Vec::new();
            e.rich_range_rects(label, max_width, box_w, halign, std::slice::from_ref(&(at..at + letter.len_utf8())), |x, y, w, h| found.push([x.0, y.0, w.0, h.0]));
            assert_eq!(found.len(), 1, "letter {at} `{letter}` at {max_width:?}");
            let [x, y, w, h]: [f32; 4] = found[0];
            if letter != ' ' {
                assert_eq!(e.rich_index_at(label, max_width, box_w, halign, Px(x + 1.0), Px(y + h / 2.0)), at, "the left of `{letter}` at {max_width:?}");
                assert_eq!(e.rich_index_at(label, max_width, box_w, halign, Px(x + w - 1.0), Px(y + h / 2.0)), at + 1, "the right of `{letter}` at {max_width:?}");
            }
            letters.push((at, found[0]));
        }
        // Each glyph drawn sits in its letter's rectangle.
        let drawn: Vec<&(usize, [f32; 4])> = letters.iter().filter(|(at, _)| !text[*at..].starts_with(' ')).collect();
        assert_eq!(glyphs.len(), drawn.len(), "a glyph a letter at {max_width:?}");
        for quad in &glyphs {
            let (cx, cy): (f32, f32) = (quad.x.0 + quad.w.0 / 2.0, quad.y.0 + quad.h.0 / 2.0);
            assert!(drawn.iter().any(|(_, [x, y, w, h])| cx >= *x && cx <= x + w && cy >= *y && cy <= y + h), "a glyph at ({cx}, {cy}) in no letter at {max_width:?} {halign}");
        }
        let [x, y, w, h]: [f32; 4] = letters[text.find("today").unwrap() + 2].1;
        assert_eq!(e.rich_word_at(label, max_width, box_w, halign, Px(x + w / 2.0), Px(y + h / 2.0)), 12..17, "today at {max_width:?}");
        let [x, y, w, h]: [f32; 4] = letters[text.find("notes").unwrap() + 1].1;
        assert_eq!(e.rich_word_at(label, max_width, box_w, halign, Px(x + w / 2.0), Px(y + h / 2.0)), 6..11, "notes at {max_width:?}");
    }
}

/// The engine keeps the lay-out it was asked about last, and answers about
/// another text, another width, or the same one after a draw, as an engine
/// that was asked nothing before.
///
/// Red when an answer is about the text asked about before.
#[test]
fn each_question_is_answered_about_its_own_text() {
    let texts: [RichText; 2] = ["one two three four", "wider words, wrapped"].map(|words| {
        let mut rich: RichText = RichText::new();
        rich.push(words);
        rich
    });
    let rects_of = |e: &mut TextEngine, rich: &RichText, width: f32| {
        let mut found: Vec<[f32; 4]> = Vec::new();
        e.rich_range_rects(in_label(rich.as_rich_str()), Some(Px(width)), Px(width), 0, std::slice::from_ref(&(2..9)), |x, y, w, h| found.push([x.0, y.0, w.0, h.0]));
        found
    };
    let (mut asked, _) = engine();
    for (text, width, is_drawn) in [(0, 60.0, false), (0, 60.0, false), (1, 60.0, false), (0, 60.0, false), (0, 400.0, false), (0, 400.0, true), (1, 400.0, false)] {
        if is_drawn {
            asked.shape_rich_into(in_label(texts[1].as_rich_str()), Some(Px(50.0)), Px(0.0), Px(0.0), Px(50.0), 0, &mut Vec::new(), &mut Vec::new());
        }
        assert_eq!(rects_of(&mut asked, &texts[text], width), rects_of(&mut engine().0, &texts[text], width), "text {text} at {width}");
    }
}

/// Many places of a text asked about at once have the rectangles that each has
/// alone: words, parts of words and whole lines, one after another with and
/// without room between, in lines folded and broken, read from the right, with
/// letters of several bytes and a value kept apart.
///
/// Red when one of many places is left out, told twice, or taken for its
/// neighbor's, or one over several lines ends with its first.
#[test]
fn many_places_are_found_as_each_alone() {
    let isolated: TextFormat = TextFormat { is_isolated: true, ..TextFormat::PLAIN };
    let mut rich: RichText = RichText::new();
    rich.push("The total of totals, e\u{301}te\u{301} \u{1F469}\u{200D}\u{1F4BB} and office:\tsix\n\nשלום total עולם and ");
    rich.push_with("a value (9)", &isolated);
    rich.push(", then a_word_longer_than_any_line_is_wide_and_more. אבג 123 דהו\nlast  line ");
    let text: &str = rich.text();
    let bounds: Vec<usize> = text.char_indices().map(|(at, _)| at).chain([text.len()]).collect();
    let label: RichInLabel<'_> = in_label(rich.as_rich_str());
    let mut random: u32 = 7;
    let mut next = |below: usize| -> usize {
        random = random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (random >> 8) as usize % below
    };
    let (mut e, _) = engine();
    let mut ranges_asked: usize = 0;
    for round in 0..400 {
        // As long as a letter, a word, or a few lines.
        let longest: usize = [1, 6, 60][round % 3];
        let mut ranges: Vec<std::ops::Range<usize>> = Vec::new();
        let mut at: usize = next(8);
        while at < bounds.len() - 1 {
            let end: usize = (at + 1 + next(longest)).min(bounds.len() - 1);
            ranges.push(bounds[at]..bounds[end]);
            at = end + next(4);
        }
        ranges_asked += ranges.len();
        let (max_width, halign): (f32, u8) = ([90.0, 160.0, 2000.0][next(3)], next(3) as u8);
        let mut rects_of = |ranges: &[std::ops::Range<usize>]| -> Vec<[i32; 4]> {
            let mut found: Vec<[i32; 4]> = Vec::new();
            e.rich_range_rects(label, Some(Px(max_width)), Px(max_width), halign, ranges, |x, y, w, h| found.push([x.0, y.0, w.0, h.0].map(|side| (side * 64.0).round() as i32)));
            found
        };
        let mut at_once: Vec<[i32; 4]> = rects_of(&ranges);
        let mut alone: Vec<[i32; 4]> = ranges.iter().flat_map(|range| rects_of(std::slice::from_ref(range))).collect();
        at_once.sort_unstable();
        alone.sort_unstable();
        assert_eq!(at_once.len(), alone.len(), "{ranges:?} at {max_width}:\n{at_once:?}\n{alone:?}");
        let is_near = at_once.iter().zip(&alone).all(|(one, other)| one.iter().zip(other).all(|(one, other)| (one - other).abs() <= 1));
        assert!(is_near, "{ranges:?} at {max_width}:\n{at_once:?}\n{alone:?}");
        // Over several lines, a place is as wide as its letters.
        if let Some(range) = ranges.iter().max_by_key(|range| range.len()) {
            let wide = |rects: &[[i32; 4]]| -> i32 { rects.iter().map(|rect| rect[2]).sum() };
            let letters: i32 = bounds.windows(2).filter(|letter| range.contains(&letter[0])).map(|letter| wide(&rects_of(std::slice::from_ref(&(letter[0]..letter[1]))))).sum();
            let whole: i32 = wide(&rects_of(std::slice::from_ref(range)));
            assert!((whole - letters).abs() <= range.len() as i32, "{range:?} at {max_width}: {whole}, its letters {letters}");
        }
    }
    assert!(ranges_asked > 3000, "{ranges_asked}");
}

/// A Hebrew word selected at the end of a folded line, and one before a line
/// break, is as wide as its letters, and a line break selected with it shows
/// as a narrow mark after the line.
///
/// Red when the place is asked of `parley`'s `Selection`, which finds nothing
/// for a word read from the right that ends its line.
#[test]
fn a_word_read_from_the_right_is_marked_at_its_lines_end() {
    let mut rich: RichText = RichText::new();
    rich.push("one אבג 123 דהו\nlast");
    let text: &str = rich.text();
    let (mut e, _) = engine();
    let mut rects_of = |words: &str| -> Vec<[f32; 4]> {
        let start: usize = text.find(words).expect("in the text");
        let mut found: Vec<[f32; 4]> = Vec::new();
        e.rich_range_rects(in_label(rich.as_rich_str()), Some(Px(60.0)), Px(60.0), 0, std::slice::from_ref(&(start..start + words.len())), |x, y, w, h| found.push([x.0, y.0, w.0, h.0]));
        found
    };
    for (word, letters) in [("אבג", ["א", "ב", "ג"]), ("דהו", ["ד", "ה", "ו"])] {
        let whole: Vec<[f32; 4]> = rects_of(word);
        let wide: f32 = letters.iter().map(|letter| rects_of(letter)[0][2]).sum();
        assert!(whole.len() == 1 && (whole[0][2] - wide).abs() < 0.01 && wide > 10.0, "`{word}`: {whole:?}, its letters {wide}");
    }
    let (word, with_break): (Vec<[f32; 4]>, Vec<[f32; 4]>) = (rects_of("דהו"), rects_of("דהו\n"));
    let wide = |rects: &[[f32; 4]]| -> f32 { rects.iter().map(|rect| rect[2]).sum() };
    assert!((1.0..10.0).contains(&(wide(&with_break) - wide(&word))), "{word:?} {with_break:?}");
}

/// A bold run in a variable font is laid out in the file's own bold: its
/// letters are wider, so the sentence is. The run is bold by its format,
/// by its label's font key or by a font key of its own, and each lays it
/// out the same.
///
/// Red when a rich text's bold is drawn in every face: a variable font's
/// bold run keeps the regular letters' room, and its letters, thicker,
/// run into each other.
#[test]
fn a_bold_run_in_a_variable_font_is_laid_out_in_its_own_bold() {
    let (mut e, _) = engine();
    let bytes: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Sora Variable.ttf")).expect("font");
    let sora: FontKey = e.add_face("Sora", bytes).expect("the file holds a face");
    fn in_font<'a>(rich: RichStr<'a>, font: &'a str) -> RichInLabel<'a> {
        RichInLabel { rich, size: px(20.0), font: Some(font), px_per_epx: PxPerEpx::ONE, scale: 1.0 }
    }
    let sentence = |format: &TextFormat| {
        let mut rich: RichText = RichText::new();
        rich.push("Saved to ");
        rich.push_with("mmmmmmmm", format);
        rich
    };
    let (plain, bold): (RichText, RichText) = (sentence(&TextFormat::PLAIN), sentence(&TextFormat { is_bold: true, ..TextFormat::PLAIN }));
    let plain_w: Px = e.measure_rich(in_font(plain.as_rich_str(), "Sora"), None).w;
    let bold_w: Px = e.measure_rich(in_font(bold.as_rich_str(), "Sora"), None).w;
    assert!(bold_w > plain_w + Px(1.0), "the run's own bold letters are wider: {bold_w} vs {plain_w}");
    let all_bold_w: Px = e.measure_rich(in_font(plain.as_rich_str(), "Sora#bold"), None).w;
    assert!(all_bold_w > bold_w, "a bold label's other words are bold too: {all_bold_w} vs {bold_w}");
    assert_eq!(e.measure_rich(in_font(bold.as_rich_str(), "Sora#bold"), None).w, all_bold_w, "a bold run in a bold label is bold once");
    // In a Roboto label, a run in Sora: bold by its format, or by its key.
    let own = |is_bold: bool, key: FontKey| sentence(&TextFormat { font: Some(key), is_bold, ..TextFormat::PLAIN });
    let own_plain_w: Px = e.measure_rich(in_label(own(false, sora.clone()).as_rich_str()), None).w;
    let own_bold_w: Px = e.measure_rich(in_label(own(true, sora.clone()).as_rich_str()), None).w;
    assert!(own_bold_w > own_plain_w + Px(1.0), "a run in a font of its own: {own_bold_w} vs {own_plain_w}");
    assert_eq!(e.measure_rich(in_label(own(false, sora.styled(true, false)).as_rich_str()), None).w, own_bold_w, "bold by its key is the same bold");
    // Its last letter is drawn where the wider letters put it.
    let last_x = |e: &mut TextEngine, rich: &RichText| draw_rich(e, in_font(rich.as_rich_str(), "Sora"), None, Px(1000.0)).0.last().unwrap().x;
    assert!(last_x(&mut e, &bold) > last_x(&mut e, &plain), "drawn where it is measured");
    // A face with no bold of its own: the run keeps its room.
    assert_eq!(e.measure_rich(in_label(bold.as_rich_str()), None), e.measure_rich(in_label(plain.as_rich_str()), None), "Roboto's bold is drawn");
}

/// A task's box stands on its line as a capital letter does, on a screen
/// of 1, 1.25 and 1.5 pixels an epx: its middle at the middle of "P", its
/// bottom at most two pixels under the line, and each of its sides on a
/// whole pixel.
///
/// Red when the box's middle is at the middle of the small letters (a
/// box as tall as a capital then hangs under its line), or the box keeps
/// a part of a pixel: a renderer rounds it apart from its line's letters.
#[test]
fn a_tasks_box_stands_at_the_middle_of_the_capital_letters_on_whole_pixels() {
    for scale in [1.0_f32, 1.25, 1.5] {
        let (mut e, _) = engine();
        let mut rich: RichText = RichText::new();
        rich.push_task(gogo_ui::TaskMark::ToDo, Epx(11.2), Epx(2.0), &TextFormat::PLAIN);
        rich.push(" Pay");
        let in_label: RichInLabel<'_> = RichInLabel { rich: rich.as_rich_str(), size: TextPx::from_epx(Epx(14.0), PxPerEpx(scale)), font: None, px_per_epx: PxPerEpx(scale), scale: 1.0 };
        let (glyphs, rects): (Vec<GlyphQuad>, Vec<RunRect>) = draw_rich(&mut e, in_label, None, Px(800.0));
        let task: &RunRect = rects.iter().find(|rect| matches!(rect.kind, RunRectKind::LineBox(_))).expect("the task's box");
        for side in [task.x, task.y, task.w, task.h] {
            assert_eq!(side.0.fract(), 0.0, "scale {scale}: a whole pixel, {task:?}");
        }
        // "P" is the first letter drawn: the box and the space have none.
        let p: &GlyphQuad = &glyphs[0];
        let (p_middle, box_middle): (f32, f32) = ((p.y + p.h / 2.0).0, (task.y + task.h / 2.0).0);
        assert!((box_middle - p_middle).abs() <= 1.0, "scale {scale}: the box's middle {box_middle}, \"P\"'s {p_middle}");
        let under: f32 = (task.y + task.h).0 - (p.y + p.h).0;
        assert!((-1.0..=2.0).contains(&under), "scale {scale}: the box ends {under} pixels under \"P\"");
    }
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

/// A link whose format says a `when` can turn it bold
/// (`TextFormat::can_turn_bold`) keeps each of its words the room of
/// its bold letters, in a font file with a bold of its own: the words
/// after it are drawn at the same places bold or not, to the pixel a
/// glyph is rounded to, on one line and on every line of a wrapped
/// sentence, and the sentence is as wide in both (docs/todo-richtext.md,
/// RT26). A link with no such word pushes the words after it when it
/// turns bold.
///
/// Red when the link's regular words take their own room alone: the
/// words after it move right when it turns bold, and at some widths a
/// word goes to the next line.
#[test]
fn a_link_that_can_turn_bold_moves_no_word_when_it_does() {
    let (mut e, _) = engine();
    let bytes: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Sora Variable.ttf")).expect("font");
    e.add_face("Sora", bytes).expect("the file holds a face");
    fn in_sora(rich: RichStr<'_>) -> RichInLabel<'_> {
        RichInLabel { rich, size: px(20.0), font: Some("Sora"), px_per_epx: PxPerEpx::ONE, scale: 1.0 }
    }
    const TAIL: &str = ", then come back here for more of it.";
    let sentence = |link: &TextFormat, tail: &str| {
        let mut rich: RichText = RichText::new();
        rich.push("Read the ");
        rich.push_with("user guide", link);
        rich.push(tail);
        rich
    };
    let kept = |is_bold: bool| TextFormat { is_bold, can_turn_bold: true, is_underlined: true, ..TextFormat::PLAIN };
    let free = |is_bold: bool| TextFormat { is_bold, is_underlined: true, ..TextFormat::PLAIN };
    // The places of the words after the link: the tail's glyphs, a
    // glyph a letter that is no space, without the comma. The comma
    // stays against the link's last word, and moves as that word grows
    // into its room.
    let tail_glyphs: usize = TAIL.chars().filter(|letter| !letter.is_whitespace()).count() - 1;
    let tail_xs = |e: &mut TextEngine, rich: &RichText, max_width: Option<Px>| {
        let quads: Vec<GlyphQuad> = draw_rich(e, in_sora(rich.as_rich_str()), max_width, Px(2000.0)).0;
        quads[quads.len() - tail_glyphs..].iter().map(|quad| quad.x.0).collect::<Vec<f32>>()
    };
    let furthest = |a: &[f32], b: &[f32]| a.iter().zip(b).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);

    let (rest, hot): (RichText, RichText) = (sentence(&kept(false), TAIL), sentence(&kept(true), TAIL));
    let moved: f32 = furthest(&tail_xs(&mut e, &rest, None), &tail_xs(&mut e, &hot, None));
    assert!(moved <= 1.0, "the words after the link stay: the furthest moved {moved} px");
    let (free_rest, free_hot): (RichText, RichText) = (sentence(&free(false), TAIL), sentence(&free(true), TAIL));
    let pushed: f32 = furthest(&tail_xs(&mut e, &free_rest, None), &tail_xs(&mut e, &free_hot, None));
    assert!(pushed > 2.0, "a link that keeps no room pushes them: {pushed} px");
    assert_eq!(e.measure_rich(in_sora(rest.as_rich_str()), None), e.measure_rich(in_sora(hot.as_rich_str()), None), "the sentence is as wide in both looks");
    // The regular link's own letters stand as they do with no room: the
    // room is after its words.
    let first_link_glyph: usize = "Readthe".len();
    let xs = |e: &mut TextEngine, rich: &RichText| draw_rich(e, in_sora(rich.as_rich_str()), None, Px(2000.0)).0.iter().map(|quad| quad.x.0).collect::<Vec<f32>>();
    let (with_room, without): (Vec<f32>, Vec<f32>) = (xs(&mut e, &rest), xs(&mut e, &free_rest));
    assert!(furthest(&with_room[..first_link_glyph + 4], &without[..first_link_glyph + 4]) <= 1.0, "`user` stands where it would: {with_room:?} vs {without:?}");

    // Wrapped: each line holds the same letters in both looks, at
    // every width; a link that keeps no room folds apart at some.
    let lines = |e: &mut TextEngine, rich: &RichText, width: f32| glyphs_a_line(&draw_rich(e, in_sora(rich.as_rich_str()), Some(Px(width)), Px(width)).0);
    let mut is_free_folded_apart: bool = false;
    for width in (120..520).step_by(4) {
        let width: f32 = width as f32;
        assert_eq!(lines(&mut e, &rest, width), lines(&mut e, &hot, width), "at {width}");
        let moved: f32 = furthest(&tail_xs(&mut e, &rest, Some(Px(width))), &tail_xs(&mut e, &hot, Some(Px(width))));
        assert!(moved <= 1.0, "at {width}: the furthest word moved {moved} px");
        assert_eq!(e.measure_rich(in_sora(rest.as_rich_str()), Some(Px(width))), e.measure_rich(in_sora(hot.as_rich_str()), Some(Px(width))), "at {width}");
        is_free_folded_apart |= lines(&mut e, &free_rest, width) != lines(&mut e, &free_hot, width);
    }
    assert!(is_free_folded_apart, "the two looks of a link that keeps no room fold apart at some width");

    // A link at the sentence's end, a full stop against it: the
    // sentence is as wide as with the link bold.
    let (end_rest, end_hot): (RichText, RichText) = (sentence(&kept(false), "."), sentence(&kept(true), "."));
    assert_eq!(e.measure_rich(in_sora(end_rest.as_rich_str()), None), e.measure_rich(in_sora(end_hot.as_rich_str()), None));
    // A face whose bold is drawn: no room, the text as it was.
    assert_eq!(e.measure_rich(in_label(rest.as_rich_str()), None), e.measure_rich(in_label(free_rest.as_rich_str()), None));
}

/// A tab in a rich text goes to the next stop, counted in the spaces of its
/// own run's face and size; a letter after it is found where it is drawn.
#[test]
fn a_tab_in_a_rich_text_goes_to_the_next_stop() {
    let (mut e, bold_key): (TextEngine, FontKey) = engine();
    let big: TextFormat = TextFormat { font_size: Some(Epx(30.0)), font: Some(bold_key), ..TextFormat::PLAIN };
    let written = |tab: &str, big_tab: &str| -> RichText {
        let mut rich: RichText = RichText::new();
        rich.push(&format!("{tab}a\n"));
        rich.push_with(&format!("{big_tab}b"), &big);
        rich
    };
    let (tabs, spaces): (RichText, RichText) = (written("\t", "\t\t"), written("    ", "        "));
    let drawn: Vec<GlyphQuad> = draw_rich(&mut e, in_label(tabs.as_rich_str()), None, Px(400.0)).0;
    let wanted: Vec<GlyphQuad> = draw_rich(&mut e, in_label(spaces.as_rich_str()), None, Px(400.0)).0;
    assert_eq!((drawn.len(), wanted.len()), (2, 2), "a tab draws nothing");
    for (tab, space) in drawn.iter().zip(&wanted) {
        assert!((tab.x.0 - space.x.0).abs() <= 1.0 && tab.y == space.y, "{tab:?} is where the spaces put {space:?}");
    }
    assert!(drawn[0].x.0 > 10.0 && drawn[1].x.0 > 40.0, "{drawn:?}");
}

/// A bold word is as wide as the family's bold file draws it, whoever wrote
/// it: the page's file, code (`set_rich`), Markdown on a Label and in a
/// Document. So it is the same word as a Label with `font_weight=bold` shows.
///
/// Red when the engine reads a format's own font and not
/// `RichStr::font_look`: the word is laid out in the regular file's letters,
/// which are narrower.
#[test]
fn a_bold_word_is_laid_out_in_the_familys_bold_file_whoever_wrote_it() {
    const FILES: [&str; 2] = ["res://Roboto Regular.ttf", "res://Roboto Bold.ttf"];
    let engine: RefCell<TextEngine> = RefCell::new(TextEngine::new(FILES.map(|file| {
        let path: String = format!("{}/../../assets/Fonts/{}", env!("CARGO_MANIFEST_DIR"), file.trim_start_matches("res://"));
        (file, std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
    })));
    let compiled = gogo_ui::compile(
        r#"
$roboto = font_family {
    regular = "res://Roboto Regular.ttf"
    bold = "res://Roboto Bold.ttf"
}
theme {
    font = $roboto
}
View v {
    Row halign=left, valign=top {
        Label inFile text=rich"**Hamburgefonts**", font_size=20
        Label inCode font_size=20
        Label inMarkdown font_size=20
        Label bold text="Hamburgefonts", font_size=20, font_weight=bold
        Label regular text="Hamburgefonts", font_size=20
        Document doc font_size=20, width=400, height=60
    }
}
"#,
        &|_| None,
    );
    assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let mut page: gogo_ui::Page = compiled.page;
    let mut runtime: gogo_ui::runtime::Runtime = gogo_ui::runtime::Runtime::new(&page);
    let node = |page: &gogo_ui::Page, name: &str| page.find(name).expect("a node of that name");
    let mut written: RichText = RichText::new();
    written.push_with("Hamburgefonts", &TextFormat { is_bold: true, ..TextFormat::PLAIN });
    let (in_code, in_markdown, doc) = (node(&page, "inCode"), node(&page, "inMarkdown"), node(&page, "doc"));
    runtime.set_rich(&mut page, in_code, written.as_rich_str());
    runtime.set_markdown(&mut page, in_markdown, "**Hamburgefonts**");
    runtime.set_markdown(&mut page, doc, "**Hamburgefonts**");
    let measure: EpxMeasure<'_> = EpxMeasure { engine: &engine, px_per_epx: PxPerEpx(1.5), font: None, images: &[] };
    let (mut rects, mut draws): (Vec<gogo_ui::RectEpx>, Vec<gogo_ui::Draw>) = (Vec::new(), Vec::new());
    runtime.frame_retained(&mut page, gogo_ui::RectEpx::new(0.0, 0.0, 1500.0, 400.0), &measure, &mut rects, &mut draws, None);
    let width = |name: &str| -> Epx { rects[node(&page, name).index()].w };
    assert!(width("bold") > width("regular"), "the bold file's letters are wider: {:?} and {:?}", width("bold"), width("regular"));
    for name in ["inFile", "inCode", "inMarkdown"] {
        assert_eq!(width(name), width("bold"), "{name}");
    }
    let drawn: Vec<Epx> = draws.iter().filter_map(|draw| if let gogo_ui::Draw::RichText { rich, font_size, font, .. } = draw { Some(measure.measure_rich(page.rich(*rich), *font_size, None, Some(page.str(*font))).w) } else { None }).collect();
    assert_eq!(drawn, [width("bold"); 4], "as each text is drawn, the Document's among them");
}

/// A `when` that turns words bold moves no word, at any width: a wrapped
/// Label, one with a word in italic, and a link in a sentence, in a sentence
/// that Markdown reads too. Each line holds the same letters in both looks,
/// and the words after the link stand at the same places. In one variable font
/// file, whose bold is its own, and in a `font_family`, whose bold is another
/// file.
///
/// Red when a look is looked for in the font shown alone: in a family, a word
/// goes to the next line as its Label is picked, and a link that turns bold
/// under the mouse pushes the rest of its sentence.
#[test]
fn words_a_when_turns_bold_move_no_word_in_one_file_and_in_a_family() {
    const FILES: [&str; 3] = ["res://Roboto Regular.ttf", "res://Roboto Bold.ttf", "res://Sora Variable.ttf"];
    const TAIL: &str = ", then come back here for more of it.";
    // The comma stays against the link's last word, which grows into its room.
    let tail_glyphs: usize = TAIL.chars().filter(|letter| !letter.is_whitespace()).count() - 1;
    let engine: RefCell<TextEngine> = RefCell::new(TextEngine::new(FILES.map(|file| {
        let path: String = format!("{}/../../assets/Fonts/{}", env!("CARGO_MANIFEST_DIR"), file.trim_start_matches("res://"));
        (file, std::fs::read(&path).unwrap_or_else(|e| panic!("{path}: {e}")))
    })));
    let measure: EpxMeasure<'_> = EpxMeasure { engine: &engine, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    for font in ["font_family {\n    regular = \"res://Roboto Regular.ttf\"\n    bold = \"res://Roboto Bold.ttf\"\n}", "\"res://Sora Variable.ttf\""] {
        let compiled = gogo_ui::compile(
            &format!(
                r#"
$body = {font}
theme {{
    font = $body
}}
style Words font_size=20, wrap=true, width=fill
style Bolder {{
    when selected font_weight=bold
}}
View v {{
    Column width=fill, valign=top {{
        Label plain .Words .Bolder text="The quick brown fox jumps over the lazy dog and runs on, far past the hill"
        Label leaning .Words .Bolder text=rich"The quick *brown* fox jumps over the lazy dog and runs on, far past the hill"
        Label sentence .Words text=rich"Read the [user guide](docs){TAIL}" {{
            Run docs .Bolder
        }}
        Label item .Words text=rich"- Read the [user guide](docsToo){TAIL}" {{
            Run docsToo .Bolder
        }}
    }}
}}
"#
            ),
            &|_| None,
        );
        assert!(!gogo_ui::has_errors(&compiled.diags), "{:#?}", compiled.diags);
        let mut page: gogo_ui::Page = compiled.page;
        let mut runtime: gogo_ui::runtime::Runtime = gogo_ui::runtime::Runtime::new(&page);
        let (mut rects, mut draws): (Vec<RectEpx>, Vec<gogo_ui::Draw>) = (Vec::new(), Vec::new());
        // The glyphs of each text, in the order of the file, and the boxes.
        let mut shown = |is_picked: bool, width: f32| -> (Vec<Vec<GlyphQuad>>, Vec<RectEpx>) {
            for name in ["plain", "leaning", "docs", "docsToo"] {
                let node = page.find(name).expect("a node of that name");
                runtime.set_state(node, gogo_ui::runtime::SELECTED, is_picked);
            }
            runtime.frame_retained(&mut page, RectEpx::new(0.0, 0.0, width, 2000.0), &measure, &mut rects, &mut draws, None);
            let mut engine = engine.borrow_mut();
            let texts = draws.iter().filter_map(|draw| match draw {
                gogo_ui::Draw::Text { rect, text, font_size, font, .. } => Some(engine.shape(page.str(*text), TextPx::from_epx(*font_size, PxPerEpx(1.0)), Some(Px(rect.w.0)), Some(page.str(*font)), Px(0.0), Px(0.0), Px(rect.w.0), 0)),
                gogo_ui::Draw::RichText { rect, rich, font_size, font, .. } => Some(draw_rich(&mut engine, RichInLabel { rich: page.rich(*rich), size: TextPx::from_epx(*font_size, PxPerEpx(1.0)), font: Some(page.str(*font)), px_per_epx: PxPerEpx(1.0), scale: 1.0 }, Some(Px(rect.w.0)), Px(rect.w.0)).0),
                _ => None,
            });
            (texts.collect(), rects.clone())
        };
        let ink = |quads: &[GlyphQuad]| quads.iter().map(|quad| quad.w.0).sum::<f32>();
        for width in (140..520).step_by(6) {
            let width: f32 = width as f32;
            let ((rest, rest_boxes), (picked, picked_boxes)) = (shown(false, width), shown(true, width));
            assert_eq!((rest.len(), picked.len()), (4, 4));
            assert_eq!(rest_boxes, picked_boxes, "no box moves or grows, at {width} in {font}");
            for (at, (rest, picked)) in rest.iter().zip(&picked).enumerate() {
                assert_eq!(glyphs_a_line(rest), glyphs_a_line(picked), "text {at} at {width} in {font}");
                assert!(ink(picked) > ink(rest), "text {at} is drawn in bold letters once picked");
            }
            for at in [2, 3] {
                let tail = |quads: &[GlyphQuad]| quads[quads.len() - tail_glyphs..].iter().map(|quad| quad.x.0).collect::<Vec<f32>>();
                let moved: f32 = tail(&rest[at]).iter().zip(tail(&picked[at])).map(|(rest, picked)| (rest - picked).abs()).fold(0.0, f32::max);
                assert!(moved <= 1.0, "after the link of text {at}, at {width} in {font}: a word moved {moved} px");
            }
        }
    }
}
