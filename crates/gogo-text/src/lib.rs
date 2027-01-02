//! `gogo-text` shapes text and rasterizes glyphs for gogo, in pure Rust
//! (`parley` + `swash`): no GPU, no window.
//!
//! Needed as its own crate so that `gogo-ui` stays free of a text engine
//! (it measures through `TextMeasure`) and a renderer only uploads what
//! this crate rasterizes.
//!
//! Glyphs go into two atlases, shelf-packed: an 8-bit coverage atlas for
//! letters, tinted by the text color, and an RGBA color atlas for emoji,
//! drawn in their own colors. An atlas is pages of one size (`Atlas`): a
//! glyph that does not fit the page being filled starts a new page, and
//! the pages before keep their glyphs. Past `ATLAS_PAGES_KEPT` pages the
//! page used longest ago is emptied for new glyphs. All sizes here are
//! DEVICE pixels: the caller converts epx (`TextPx::from_epx` for the
//! size of a label's text; `EpxMeasure` does all of it for the layout).
//!
//! A BIG glyph, one drawn wider or taller than `ATLAS_GLYPH_MAX_PX`,
//! goes into neither atlas: the engine keeps its raster by itself
//! (`BigGlyph`), and a renderer gives it a texture of its own. One
//! letter of 400 px otherwise fills a sixth of a new atlas.
//!
//! Emoji come from a COLOR FACE: one with color palettes or color bitmap
//! strikes, such as the phone's own emoji font after
//! `add_fallback_font_file` or the OS scan. A host that installed a
//! painter (`set_host_color_glyph_painter`) paints an emoji first; else swash
//! does (COLRv0 layers and CBDT/sbix bitmaps, so Windows' Segoe UI Emoji
//! draws). Swash draws nothing for the COLRv1 file Android 13+ ships,
//! which is why an Android host paints emoji with the platform's own text
//! stack: a text box then shows exactly the emoji the keyboard offered,
//! on every Android version and from every phone maker.
//!
//! A text is LAID OUT once: its letters turned into glyphs, the costly
//! step. The engine keeps a long text's lay-out (`LAYOUT_KEPT_FROM_BYTES`),
//! and the text's measure at any width, the width of its longest word
//! and its glyph quads all read it; another width only breaks its lines
//! again. A text of a few KB or more is kept as groups of paragraphs
//! (`GROUPS_FROM_BYTES`): an edit lays out the group it is in. A short
//! text keeps where its glyphs sit (`TextPlaces`), which
//! its measures and its draw read. Quads are made line by line, and for
//! the lines a caller says show (`TextEngine::shape_visible_into`): a
//! long text costs what is in view, and a text with no line in view
//! costs a lookup.
//!
//! A rich text (`RichInLabel`) is laid out with each run in its format's
//! font and size; a line is as tall as its runs need. Its quads name
//! their run's format (`GlyphQuad::format`), and its underlines and
//! backgrounds come beside them (`RunRect`). Colors, underlines and
//! backgrounds only paint: no lay-out is keyed by them. Nor by a drawn
//! bold or italic; a face's own bold or italic is laid out (below).
//!
//! Faces arrive two ways: the page fonts at construction, and later by
//! key. A later face is a file's bytes (`add_face`: the file is parsed
//! when it is added, so a host adds it when the key is first needed and
//! still starts fast) or an OS family after the one system scan
//! (`load_system_fonts` + `add_system_face`). A font key may end in a
//! style suffix (`styled_key`): `#bold` and `#italic`. A variable font
//! file added as a face has a bold of its own when its weight axis
//! reaches one, and an italic when it has a slant or an italic axis: a
//! text is then laid out in the file's own letters, which are wider. Any
//! other face has neither, and the engine draws them: `#bold` thickens
//! the regular letters' outlines and `#italic` skews them, and the text
//! takes the room its regular letters take.

use std::cell::RefCell;
use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hash, Hasher};
use std::num::NonZeroU32;
use std::ops::Range;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use gogo_ui::layout::{RectEpx, ShownRich, TextMeasure};
use gogo_ui::TextAlign;
use gogo_ui::{Epx, FontKey, FormatId, ImageKey, PointEpx, Px, PxPerEpx, RichStr, SizeEpx, SizePx, TextFormat, WholeSizePx};

mod fixed_pitch;
mod outline_pictures;
mod parley_parts;
use parley_parts::{face_in, face_of, laid_key, layout_key, rich_keys, Face, KeptCut, KeptLayout, Lines, TakenText, TextPlaces};

/// The gap between two lines of a label, in epx: none above the first
/// line, none below the last.
///
/// Needed in epx so that wrapped text is set equally tight on every
/// screen. A gap fixed in device pixels is three times as wide, measured
/// against the letters, on a screen with 1 device pixel per epx as on a
/// phone with 3.
pub const LINE_GAP_EPX: Epx = Epx(1.0);

/// The size of a label's text on one screen, in device pixels: its font
/// size and the gap between two of its lines.
///
/// Needed as one value because the layout measures a label and the
/// renderer draws it, and both must turn its size in epx into the same
/// pixels. Measured one pixel bigger than it is drawn, a label wraps a
/// word early; with another gap, its lines sit off the box the layout
/// gave it. `from_epx` is the one place that does the turning.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextPx {
    /// The font size: device pixels to a quarter (`font_px`), 1 or more.
    pub font_size: Px,
    /// The gap between two lines: a whole number of device pixels.
    pub line_gap: Px,
    /// The room added after each letter (`letter_spacing=`), in device
    /// pixels. Zero: the font's own. Under zero the letters stand
    /// nearer.
    pub letter_spacing: Px,
}

impl TextPx {
    /// The size of text of `font_size` on a screen that has `px_per_epx`
    /// device pixels per epx.
    ///
    /// The font size keeps its fraction, to a quarter pixel (`font_px`).
    /// The gap is `LINE_GAP_EPX` rounded to the nearest whole pixel.
    /// Neither goes under 1.
    ///
    /// The gap is whole because a line stands on a whole pixel: with a gap
    /// of 2.6 pixels the lines of one label would sit 2 and 3 pixels apart
    /// in turns.
    pub fn from_epx(font_size: Epx, px_per_epx: PxPerEpx) -> TextPx {
        TextPx { font_size: font_px(font_size * px_per_epx), line_gap: (LINE_GAP_EPX * px_per_epx).round().max(Px(1.0)), letter_spacing: Px::ZERO }
    }

    /// The same size with `letter_spacing` after each letter.
    pub fn spaced(self, letter_spacing: Px) -> TextPx {
        TextPx { letter_spacing, ..self }
    }

    /// A size for text that is one line, where no gap shows: one glyph
    /// (`TextEngine::glyph`), or letters rasterized ahead of their first
    /// frame (`TextEngine::warm`).
    fn one_line(font_size: Px) -> TextPx {
        TextPx { font_size, line_gap: Px::ZERO, letter_spacing: Px::ZERO }
    }
}

/// The size letters are drawn at when `asked` is asked for: cut down to a
/// quarter of a pixel, 1 or more.
///
/// Needed because a letter cut down to a WHOLE pixel is smaller than its
/// page says, by a size of its own on each screen: 13 epx at 150 % would be
/// 19 pixels and not 19.5. A quarter and no finer, so that a size that moves
/// (a box that grows) draws each letter at a few sizes and not at a new one
/// every frame.
///
/// Gotcha: cut DOWN, never to the nearest. A text drawn smaller or larger
/// with its box (a button under a finger) is then no wider than the box, so
/// it does not break into one more line on the way. That holds while its size
/// at rest is a quarter pixel itself. 13 epx at 262.5 % is not, and a line
/// can break early there (docs/todo-gogo-tools.md/GT59).
fn font_px(asked: Px) -> Px {
    (asked * 4.0).floor().max(Px(4.0)) / 4.0
}

/// The whole pixel a text's top, asked for at `y`, is drawn at.
///
/// Needed because the texts of one line (`valign=baseline`) each come with a
/// top of their own, worked out on its own way: in a row that has moved by a
/// part of a pixel they can all be at exactly half of one, but for the last
/// digit of a sum. Rounded as they come, 368.5 goes down the page and
/// 370.49994 up, and one of two words stands a pixel over the other. So the
/// half is taken a hair early, for all of them.
fn top_px(y: Px) -> Px {
    const HAIR: Px = Px(1.0 / 128.0);
    (y + HAIR).round()
}

/// Entries a measure cache or a shape cache holds before it is emptied.
///
/// Needed because a label that changes every few frames (a frame counter,
/// a zoom readout) is a new string each time, so an unbounded cache would
/// grow for as long as the app runs.
///
/// Emptying costs one re-shape per visible string on the next frame, far
/// below a frame.
pub const CACHE_CAP: usize = 4096;

/// The length from which a text's lay-out is kept: a text of this many
/// bytes or more keeps a copy of `parley`'s lay-out, whose lines can be
/// broken again at any width. A shorter text keeps where its glyphs sit
/// (`TextPlaces`), and is laid out again for a width that breaks its
/// lines otherwise.
///
/// Needed as a limit because a copy of `parley`'s layout is about 20
/// allocations. For a label of a few words that is three times what
/// laying it out a second time allocates: kept for every text, a list
/// page's first frame went from 1,000 allocations to 3,000. A short
/// text's places go into buffers all short texts share. For a sentence
/// or more the copy is small beside the lay-out it saves.
pub const LAYOUT_KEPT_FROM_BYTES: usize = 64;

/// The length from which a long text is cut into GROUPS of paragraphs
/// of a few KB, each laid out and kept on its own
/// (`parley_parts::cut_into_groups`).
///
/// Needed so an edit lays out the group it is in, not the whole text: a
/// word added to a text of 1 MB otherwise lays all of it out again,
/// about 240 ms on a PC. A shorter text is one group.
pub const GROUPS_FROM_BYTES: usize = 2 * 1024;

/// Long texts whose cut into groups the engine keeps
/// (`TextEngine::text_groups`) before it drops the cuts no text used in
/// this frame or the frame before (`TextEngine::start_frame`).
///
/// Needed because a text edited a key at a time is a new text at each
/// key, and the cut of each, 32 bytes a group, would pile up. A text
/// whose cut was dropped is cut again, which hashes its bytes about
/// twice, when it is next measured or drawn.
pub const CUT_TEXTS_KEPT: usize = 64;

/// Lay-outs the engine keeps before it drops some: the ones used longest
/// ago first, and never one a text used in this frame or the frame
/// before (`TextEngine::start_frame`).
///
/// Needed as a limit for the same reason as `CACHE_CAP`. A lay-out is
/// far bigger than a kept size, about 40 bytes for each byte of text and
/// 500 bytes besides, so this limit is lower.
///
/// Dropping them costs no frame by itself: a text on screen is drawn
/// from its kept quads and measured from its kept size. A text is laid
/// out again when it is next measured at a new width, or when more of
/// its lines come into view.
pub const LAYOUTS_KEPT: usize = 1024;

/// Glyphs the short texts' places may hold, together
/// (`TextPlaces`), before the engine drops them all: about 2.5 MB.
///
/// Needed because a short text laid out again at another width leaves
/// its earlier places behind in the engine's buffer.
///
/// Dropping them costs no frame by itself, as `LAYOUTS_KEPT`.
pub const SHORT_TEXT_GLYPHS_KEPT: usize = 128 * 1024;

/// Room the short texts' buffers take at their first use: glyphs, and
/// lines and texts in proportion (about 100 KB in all).
///
/// Needed so the places of a page's texts go into buffers allocated
/// once, not into ones that grow text by text: grown from nothing, a
/// list page's first frame made 16 allocations more.
const SHORT_TEXT_GLYPHS_AT_START: usize = 4096;

/// Bytes of text the kept lay-outs may be of, together, before the
/// engine drops some (`LAYOUTS_KEPT`): about 10 MB of lay-outs.
///
/// Needed beside `LAYOUTS_KEPT` because one long text's lay-out is as
/// big as a thousand labels'. What texts on screen use is kept past it:
/// two files of 160 KB side by side hold about 13 MB while they show.
pub const LAYOUT_TEXT_BYTES_KEPT: usize = 256 * 1024;

/// Drawn bold, for a face with no bold of its own: how far each side of
/// a letter's stroke grows, in pixels per pixel of font size. 0.6 px at a 24 px face, so its strokes are
/// 1.2 px thicker.
///
/// Needed as a share of the size so that `#bold` looks equally heavy at
/// every font size.
pub const BOLD_GROW_PER_PX: f32 = 0.6 / 24.0;

/// The widest and the tallest a glyph's raster may be, in device pixels,
/// to go into an atlas. A wider or taller one is a big glyph
/// (`BigGlyph`).
///
/// Needed because an atlas is packed in shelves as tall as their tallest
/// glyph. One letter of 400 px takes four tenths of a page 1024 a side
/// and leaves the rest of its shelf to small letters, so a page fills
/// after two of them.
pub const ATLAS_GLYPH_MAX_PX: u32 = 128;

/// The side of one page of the letters' atlas, in texels: 1 MB of
/// coverage.
///
/// Needed as pages of one size so a full atlas never doubles. A doubling
/// made a texture of 4 MB, sent it to the GPU whole and drew every letter
/// on screen again: 20 to 40 ms in one frame on an old phone.
pub const ATLAS_PAGE_SIDE: u32 = 1024;

/// The side of one page of the emoji atlas, in texels: 1 MB of RGBA.
pub const COLOR_ATLAS_PAGE_SIDE: u32 = 512;

/// Pages along each side of a sheet: a sheet is one GPU texture that
/// holds 2 x 2 pages, as its quarters (`Atlas::page_place`).
///
/// Needed so the letters of several pages draw in one call: a renderer
/// binds one texture per sheet, and a label whose letters sit on two
/// pages of one sheet does not change texture between them. With a
/// texture per page, panning a list of names in many scripts took 1.1
/// to 1.5 ms more a frame on an old phone.
pub const ATLAS_SHEET_PAGES_A_SIDE: u32 = 2;

/// How many pages an atlas holds before it empties the page used longest
/// ago for new glyphs: one sheet's worth.
///
/// Needed so a session that shows many fonts and sizes does not keep
/// every letter it ever drew.
///
/// A page that a text of the frame being drawn uses is never emptied
/// (`TextEngine::start_frame`): an atlas whose pages are all on screen
/// gets one more, on a second sheet.
pub const ATLAS_PAGES_KEPT: usize = (ATLAS_SHEET_PAGES_A_SIDE * ATLAS_SHEET_PAGES_A_SIDE) as usize;

/// Texels left empty along a page's top and left edge.
///
/// Needed so every glyph has an empty texel on all four sides (a slot's
/// own right and bottom texel stay empty too). A glyph against a page's
/// edge has none there: turned or scaled, it shows a hard edge on that
/// side, and on a sheet the texel past the edge is another page's.
const PAGE_MARGIN_TEXELS: u32 = 1;

/// The bytes of big glyphs' texels an engine keeps before
/// `TextEngine::start_frame` drops some.
///
/// Needed because a glyph stretched over a box (`TextEngine::glyph`) is
/// a new raster at every size of the box: a box resized by a drag leaves
/// one big glyph behind per frame.
pub const BIG_GLYPH_KEPT_BYTES: usize = 4 * 1024 * 1024;

/// The font-key style suffix (`"Title#bold"`) is gogo vocabulary: the
/// app spells it, this engine reads it.
pub use gogo_ui::font_style::{split_style, styled_key};
pub use outline_pictures::{OUTLINES_MAX_PX, OutlineDrawer, OutlineWork, OutlinesBytes};

/// A face's vertical metrics in font units, read from the file at load.
#[derive(Clone, Copy, Debug)]
pub struct FaceMetrics {
    pub ascent: f32,
    pub descent: f32,
    pub units_per_em: f32,
    /// How tall a capital letter is, from the baseline. A file that
    /// carries none gets 0.7 of its em.
    ///
    /// Needed to put a task's box beside its words: its middle at the
    /// middle of the capital letters.
    pub cap_height: f32,
}

impl FaceMetrics {
    /// The metrics a face gets when its file carries none: Roboto's hhea
    /// metrics (1900 / 500 over 2048).
    ///
    /// Needed so that text in such a face still gets a line height. The
    /// engine answers with it too while no face is loaded.
    pub const FALLBACK: FaceMetrics = FaceMetrics { ascent: 1900.0, descent: 500.0, units_per_em: 2048.0, cap_height: 1456.0 };

    /// One line's own height in px at `font_size` px (no spacing): a
    /// single-line label's box. The scaled ascent and the scaled descent
    /// are each rounded UP to a whole pixel, the way FreeType sizes a
    /// face (`FT_Size_Metrics`).
    ///
    /// Needed because a line stands on a whole pixel, so it needs both
    /// rounded up: 24 px Roboto is 23 + 6 = 29 px. Rounding
    /// the sum instead gives round(28.13) = 28, one pixel short on every
    /// row of a list.
    pub fn font_height(&self, font_size: Px) -> Px {
        // Pixels per font unit: a face's own numbers have no unit of ours.
        let scale: f32 = font_size.0 / self.units_per_em;
        Px((self.ascent * scale).ceil() + (self.descent * scale).ceil())
    }

    /// The pitch between lines: the face height plus the line gap.
    pub fn line_height(&self, size: TextPx) -> Px {
        self.font_height(size.font_size) + size.line_gap
    }

    /// The box height of `lines` lines: the gap sits only BETWEEN lines
    /// (lines × font height + (lines − 1) × the line gap).
    pub fn block_height(&self, size: TextPx, lines: f32) -> Px {
        let n: f32 = lines.max(1.0);
        n * self.font_height(size.font_size) + (n - 1.0) * size.line_gap
    }
}

/// Where a glyph sits in its atlas plus its placement relative to the pen.
#[derive(Clone, Copy, Debug)]
struct Slot {
    u0: f32,
    v0: f32,
    u1: f32,
    v1: f32,
    left: i32,
    top: i32,
    width: u32,
    height: u32,
    /// In the color atlas (an emoji), not the coverage atlas.
    color: bool,
    /// The page of its atlas it is on; the uv is into that page's sheet.
    page: u32,
    /// The glyph is a big one: its uv is into that glyph's own raster,
    /// not into an atlas.
    big_glyph: Option<BigGlyphId>,
}

impl Slot {
    /// The slot of a glyph that draws nothing (a space).
    fn without_ink(color: bool) -> Slot {
        Slot { u0: 0.0, v0: 0.0, u1: 0.0, v1: 0.0, left: 0, top: 0, width: 0, height: 0, color, page: 0, big_glyph: None }
    }

    /// Whether the glyph's texels are on page `page` of its atlas: a
    /// glyph with ink, not a big one.
    fn is_on_page(&self, page: usize) -> bool {
        self.big_glyph.is_none() && self.width > 0 && self.page as usize == page
    }
}

/// One glyph to draw: a rect in device pixels and the uv of its texels.
#[derive(Clone, Copy, Debug)]
pub struct GlyphQuad {
    pub x: Px,
    pub y: Px,
    pub w: Px,
    pub h: Px,
    pub uv: [f32; 4],
    /// The texels are colors (an emoji): draw them as they are, the text
    /// color's alpha only. False = coverage, tinted by the text color.
    ///
    /// Unless `big_glyph` names one, the uv is into the color atlas
    /// (`TextEngine::color_atlas`) when true, into the letters' atlas
    /// (`TextEngine::atlas`) when false.
    pub color: bool,
    /// The page of that atlas the glyph is on (`Atlas::page`). The uv is
    /// into the page's sheet, the texture that holds it with three other
    /// pages (`Atlas::page_place`). 0 for a big glyph and for one with no
    /// ink.
    pub page: u32,
    /// The glyph is a big one (`BigGlyph`): the uv is into that glyph's
    /// own raster (`TextEngine::big_glyph`), not into an atlas.
    pub big_glyph: Option<BigGlyphId>,
    /// The format of the run the glyph is of, in the rich text it was
    /// shaped from (`TextEngine::shape_rich_into`): a renderer tints the
    /// glyph by that format's color. `FormatId::FIRST` for a plain text's.
    pub format: FormatId,
}

/// A rectangle of a run's format beside its letters: a background behind
/// them, an underline, or the place a press on them counts. In device
/// pixels, as `GlyphQuad`.
///
/// Needed apart from the glyphs because a renderer fills it with no
/// texture, and fills every background of a text before its letters.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RunRect {
    pub x: Px,
    pub y: Px,
    pub w: Px,
    pub h: Px,
    /// The format it belongs to.
    pub format: FormatId,
    pub kind: RunRectKind,
    /// The line of the text it is on.
    line: u32,
}

/// What a `RunRect` is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RunRectKind {
    /// Behind the letters, in the format's `background`.
    Background,
    /// Under the letters, in the format's color.
    Underline,
    /// Through the letters, in the format's color, drawn over them
    /// (`TextFormat::is_struck_through`).
    Strikethrough,
    /// Where the letters of a run sit, as tall as their line, in a text
    /// with a format with a `tap`: read by a hit
    /// (`TextMeasure::rich_places`), never drawn.
    Place,
    /// Where the box numbered so in the text's boxes sits
    /// (`gogo_ui::RichStr::boxes`): read by a layout, which places the
    /// box's node there (`TextMeasure::rich_boxes`), never drawn.
    LineBox(u16),
}

/// The width a text is broken at, the width of the box it is placed in,
/// and its alignment there, for a Label `width_px` wide: what a
/// renderer shapes a Label's text with (`shape_into`, `shape_rich_into`).
///
/// Needed in one place: a renderer's warm-up, its frame's walk and a hit
/// that looks for a text's places (`EpxMeasure::rich_places`) must ask
/// the engine the very same shape, or the text is shaped a second time.
pub fn text_shape_box(width_px: Px, is_wrapped: bool, halign: TextAlign) -> (Option<Px>, Px, u8) {
    let max_width: Option<Px> = if is_wrapped { Some(width_px) } else { None };
    let halign: u8 = match (is_wrapped, halign) {
        (false, TextAlign::Start) => 0,
        (_, halign) => halign as u8,
    };
    (max_width, width_px, halign)
}

/// A rich text as a label shows it: its runs and formats, and the label's
/// own size and font for a run whose format has none
/// (`TextEngine::measure_rich`, `TextEngine::shape_rich_into`).
///
/// Needed as one value because a measure and a draw must hand the engine
/// the same: else a format's size could be turned into device pixels two
/// ways, and the label measured at one size and drawn at another.
#[derive(Clone, Copy, Debug)]
pub struct RichInLabel<'a> {
    pub rich: RichStr<'a>,
    /// The label's own size (`TextPx::from_epx`).
    pub size: TextPx,
    /// The label's own font key.
    pub font: Option<&'a str>,
    /// The screen's, for a format's own size in epx.
    pub px_per_epx: PxPerEpx,
    /// What a format's own size is multiplied by: 1, or a scaled node's
    /// factor (`gogo_ui::Draw::RichText`).
    pub scale: f32,
}

impl RichInLabel<'_> {
    /// The size `format`'s letters are drawn at: its own, in device pixels
    /// as `TextPx::from_epx` turns them (`font_px`), else the label's. The gap between lines is always the label's.
    pub(crate) fn size_of(&self, format: &TextFormat) -> TextPx {
        match format.font_size {
            Some(font_size) => TextPx { font_size: font_px(font_size * self.scale * self.px_per_epx), line_gap: self.size.line_gap, letter_spacing: self.size.letter_spacing },
            None => self.size,
        }
    }

    /// The face key `format`'s letters are in (`face_of`): its own, else
    /// the label's.
    pub(crate) fn face_of<'s>(&'s self, format: &'s TextFormat) -> Option<&'s str> {
        match self.rich.font_look(format).0 {
            Some(font) => Some(split_style(font.as_str()).0),
            None => face_of(self.font),
        }
    }

    /// Whether `format`'s letters are in a font of their own, not in the
    /// label's: one the format names, or the file of the label's font family
    /// for a bold or italic word (`RichStr::font_look`).
    pub(crate) fn has_own_font(&self, format: &TextFormat) -> bool {
        self.rich.font_look(format).0.is_some()
    }

    /// The look whose room `format`'s words keep, for words a `when` can turn
    /// bold or italic: (the face key, bold, italic). In a font family it is
    /// another file (`TextFormat::room_font`).
    ///
    /// Returns `None` for words that show in that look, and for words no `when`
    /// turns.
    pub(crate) fn room_look_of<'s>(&'s self, format: &'s TextFormat) -> Option<(Option<&'s str>, bool, bool)> {
        let shown: (bool, bool) = self.style_of(format);
        if let Some(font) = &format.room_font {
            let (face, is_bold, is_italic) = split_style(font.as_str());
            return ((Some(face), (is_bold, is_italic)) != (self.face_of(format), shown)).then_some((Some(face), is_bold, is_italic));
        }
        let (is_bold, is_italic): (bool, bool) = format.room_look(shown)?;
        Some((self.face_of(format), is_bold, is_italic))
    }

    /// (bold, italic) `format` draws in: its own, its font key's style
    /// ending, or the label's.
    pub(crate) fn style_of(&self, format: &TextFormat) -> (bool, bool) {
        let (label_bold, label_italic): (bool, bool) = TextEngine::style(self.font);
        let (font, is_bold, is_italic): (Option<&FontKey>, bool, bool) = self.rich.font_look(format);
        let (font_bold, font_italic): (bool, bool) = font.map_or((false, false), |font| {
            let (_, is_bold, is_italic) = split_style(font.as_str());
            (is_bold, is_italic)
        });
        (label_bold || font_bold || is_bold, label_italic || font_italic || is_italic)
    }
}

/// Names one big glyph (`BigGlyph`). No two big glyphs of a process have
/// the same one, and a glyph drawn again after its raster was dropped
/// gets a new one.
///
/// Needed for the whole process, not per engine, so a renderer that drew
/// with one engine and is handed another never takes the second
/// engine's glyph for one it has a texture of.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BigGlyphId(NonZeroU32);

impl BigGlyphId {
    /// An id no big glyph of this process has had.
    fn next() -> BigGlyphId {
        static NEXT_BIG_GLYPH_ID: AtomicU32 = AtomicU32::new(1);
        loop {
            // 0 comes up once the counter has gone round: skipped.
            if let Some(id) = NonZeroU32::new(NEXT_BIG_GLYPH_ID.fetch_add(1, Ordering::Relaxed)) {
                return BigGlyphId(id);
            }
        }
    }
}

/// The raster of one big glyph: a glyph drawn wider or taller than
/// `ATLAS_GLYPH_MAX_PX`, which the engine keeps out of its atlases.
///
/// Needed by a renderer: it makes one texture of `width` x `height` for
/// the glyph, from `texels`, the first time a quad names it
/// (`GlyphQuad::big_glyph`), and draws the quad's uv from that texture.
/// It frees the texture once `TextEngine::big_glyph` answers `None` for
/// the id.
///
/// The ink has one empty texel on every side, and a quad's uv leaves
/// that border out. So a glyph stretched over a box fades out at its
/// edges into nothing, whatever the texture does outside 0..1.
#[derive(Clone, Copy, Debug)]
pub struct BigGlyph<'a> {
    pub width: u32,
    pub height: u32,
    /// The texels are straight RGBA, 4 bytes each (an emoji). False =
    /// coverage, 1 byte each.
    pub is_color: bool,
    /// Rows from the top, `width` texels each.
    pub texels: &'a [u8],
    /// Counts the times the engine drew the texels anew in place, which
    /// it does for a picture that plays. A renderer that wrote the texels
    /// of another count into the glyph's texture writes them again.
    pub version: u32,
}

/// A big glyph as the engine keeps it.
#[derive(Clone, Debug)]
struct KeptBigGlyph {
    width: u32,
    height: u32,
    is_color: bool,
    texels: Vec<u8>,
    /// `BigGlyph::version`.
    version: u32,
    /// `TextEngine::big_glyph_clock` when a text last shaped the glyph.
    shaped_at: u64,
}

/// Turns `rgba` texels from premultiplied color to straight color.
///
/// Needed because swash hands an emoji's rows premultiplied, and the
/// engine keeps straight color (a renderer's image quads premultiply on
/// sample).
fn straight_from_premultiplied(rgba: &mut [u8]) {
    for texel in rgba.as_chunks_mut::<4>().0 {
        let a = texel[3] as u32;
        if a != 0 && a != 255 {
            for c in &mut texel[..3] {
                *c = ((*c as u32 * 255 + a / 2) / a).min(255) as u8;
            }
        }
    }
}

/// One emoji the host painted (`HostColorGlyphPainter`): straight (not
/// premultiplied) RGBA rows, and where the ink sits against the pen —
/// `left` px right of it, `top` px above the baseline (FreeType's
/// bitmap_left / bitmap_top).
///
/// Needed so a raster from outside the engine (Android's text stack)
/// lands in the color atlas like swash's own: same rows, same placement.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HostColorGlyph {
    pub width: u32,
    pub height: u32,
    pub left: i32,
    pub top: i32,
    pub rgba: Vec<u8>,
}

/// The host's emoji painter: the text of one shaped cluster ("😀",
/// "👨‍👩‍👧", a flag pair) and the font size in device px; `None` = the
/// host draws nothing for it (the engine then tries swash).
pub type HostColorGlyphPainter = Box<dyn FnMut(&str, Px) -> Option<HostColorGlyph>>;

/// A page id or a page version no page of this process has had, never 0.
///
/// Needed for the whole process, not per engine, so a renderer that drew
/// with one engine and is handed another never takes the second engine's
/// page for the one it uploaded (`Atlas::part_to_send`).
fn next_atlas_version() -> u64 {
    static NEXT_ATLAS_VERSION: AtomicU64 = AtomicU64::new(1);
    NEXT_ATLAS_VERSION.fetch_add(1, Ordering::Relaxed)
}

/// What a renderer has sent to its GPU of one page of an atlas: it keeps
/// one per page texture it holds, and hands it to `Atlas::part_to_send`.
///
/// Needed so a renderer sends only the part it has not sent. A new
/// letter changes a small rectangle; sending 4 MB of letters took 11 to
/// 17 ms on an old phone, for one letter.
///
/// `AtlasSent::default()` stands for a texture that holds nothing yet: a
/// renderer's new texture, all zeros. Its first send is what the page
/// holds so far, not the whole page.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AtlasSent {
    /// The page's version at the send.
    version: u64,
    /// Which page was sent (`AtlasPage::id`); 0 for none.
    page_id: u64,
    /// The first row of the shelf that was being filled at the send. A
    /// later glyph may have landed in that shelf; no row above it has
    /// changed.
    open_row: u32,
    /// How far across that shelf was filled at the send: a later glyph
    /// in it lies to the right, and nothing to the left has changed.
    open_x: u32,
}

impl AtlasSent {
    /// Whether the texture held letters at `before` that this send wrote
    /// others over: the page was emptied, or is another engine's.
    ///
    /// Needed by a renderer that paints only what changed on the screen: the
    /// same place in the texture then holds another letter.
    pub fn replaces_letters_of(&self, before: &AtlasSent) -> bool {
        before.page_id != 0 && before.page_id != self.page_id
    }
}

/// A rectangle of an atlas page, in texels: the part a renderer has not
/// sent to its GPU (`Atlas::part_to_send`).
///
/// Needed as a rectangle, not as a run of rows: a new letter beside
/// letters already sent changes a few columns of its shelf.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AtlasPart {
    pub columns: Range<u32>,
    pub rows: Range<u32>,
}

impl AtlasPart {
    /// Whether there is nothing to send.
    pub fn is_empty(&self) -> bool {
        self.columns.is_empty() || self.rows.is_empty()
    }

    /// How many texels the part holds.
    pub fn texel_count(&self) -> u64 {
        u64::from(self.columns.end.saturating_sub(self.columns.start)) * u64::from(self.rows.end.saturating_sub(self.rows.start))
    }
}

/// A shelf packer over one square page: slots go left to right along a
/// row, a new row starts when one does not fit. The page's first row
/// and column stay empty (`PAGE_MARGIN_TEXELS`).
///
/// Needed because both atlases (coverage and color) pack the same way:
/// one packer, two sizes.
#[derive(Clone, Copy, Debug)]
struct Shelf {
    size: u32,
    x: u32,
    y: u32,
    h: u32,
}

impl Shelf {
    fn new(size: u32) -> Shelf {
        Shelf { size, x: PAGE_MARGIN_TEXELS, y: PAGE_MARGIN_TEXELS, h: 0 }
    }

    /// The top-left of a `w` × `h` slot, or `None` when the page is full.
    fn pack(&mut self, w: u32, h: u32) -> Option<(u32, u32)> {
        if self.x + w > self.size {
            self.y += self.h;
            self.x = PAGE_MARGIN_TEXELS;
            self.h = 0;
        }
        if self.y + h > self.size {
            return None;
        }
        let pos = (self.x, self.y);
        self.x += w;
        self.h = self.h.max(h);
        Some(pos)
    }

    /// The part a renderer at `sent` has not got of the page `page_id`
    /// this shelf packs, now at `version`.
    ///
    /// Needed in one place because every page answers it the same way.
    /// Slots are packed left to right, shelf below shelf. So nothing
    /// above the shelf that was being filled at the last send has
    /// changed, and in that shelf nothing to the left of where it was
    /// filled to.
    ///
    /// A send that starts a new shelf sends whole rows, the earlier
    /// slots of the shelf above included: once per shelf, not per
    /// letter.
    ///
    /// Returns the part, and what the renderer has sent once it sent
    /// it. Nothing when the version is the one sent. For a texture that
    /// holds nothing, what the page holds so far: as if the page had
    /// been sent when it was empty. The whole page for a texture that
    /// holds another page. The new slots' columns of the shelf when that
    /// shelf is still being filled. Else whole rows, from that shelf down
    /// to the last one used.
    fn part_to_send(&self, page_id: u64, version: u64, sent: AtlasSent) -> (AtlasPart, AtlasSent) {
        let from: AtlasSent = if sent.page_id == 0 { AtlasSent { version: 0, page_id, open_row: PAGE_MARGIN_TEXELS, open_x: 0 } } else { sent };
        let part: AtlasPart = if from.version == version {
            AtlasPart { columns: 0..0, rows: 0..0 }
        } else if from.page_id != page_id {
            AtlasPart { columns: 0..self.size, rows: 0..self.size }
        } else if from.open_row == self.y {
            AtlasPart { columns: from.open_x..self.x.min(self.size), rows: self.y..self.y + self.h }
        } else {
            AtlasPart { columns: 0..self.size, rows: from.open_row..self.y + self.h }
        };
        (part, AtlasSent { version, page_id, open_row: self.y, open_x: self.x })
    }
}

/// One page of an atlas: `side` x `side` texels, shelf-packed.
struct AtlasPage {
    texels: Vec<u8>,
    shelf: Shelf,
    /// A number no other page of this process has: new when the page is
    /// made and each time it is emptied, since any texel may differ then.
    id: u64,
    /// New each time a slot is packed into the page.
    version: u64,
    /// `TextEngine::frame` when a text last used a glyph of the page.
    used_in_frame: u64,
}

impl AtlasPage {
    fn new(side: u32, texel_bytes: u32, frame: u64) -> AtlasPage {
        AtlasPage { texels: vec![0; (side * side * texel_bytes) as usize], shelf: Shelf::new(side), id: next_atlas_version(), version: next_atlas_version(), used_in_frame: frame }
    }

    /// Clears every texel and packs from the top left again.
    fn empty(&mut self, frame: u64) {
        self.texels.fill(0);
        self.shelf = Shelf::new(self.shelf.size);
        self.id = next_atlas_version();
        self.version = next_atlas_version();
        self.used_in_frame = frame;
    }
}

/// What a pack did to its atlas's pages besides packing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PageChange {
    None,
    /// The slot is on a new page.
    Added,
    /// The slot is on a page that held other glyphs, emptied for it.
    Emptied,
}

/// Where `Atlas::pack` put a slot: its page and its top left corner.
struct Packed {
    page: usize,
    x: u32,
    y: u32,
    change: PageChange,
}

/// The bit of page `page` in a set of pages (`KeptShape::letter_pages`).
/// Page 63 and every page after it share the last bit.
fn page_bit(page: u32) -> u64 {
    1u64 << page.min(63)
}

/// One atlas of a text engine, the letters' (8-bit coverage) or the
/// emoji's (straight RGBA), in pages of one size.
///
/// Needed as pages so a full atlas never doubles: a glyph that does not
/// fit the page being filled starts a new page, and the glyphs on the
/// pages before stay where they are. No glyph is drawn again, no text is
/// shaped again, and a renderer sends only the new page's part.
///
/// A renderer holds a texture per sheet, four pages as its quarters
/// (`ATLAS_SHEET_PAGES_A_SIDE`, `page_place`): it makes one the first
/// time a quad names a page of it (`GlyphQuad::page`), and sends each
/// page's new part into its quarter once a frame (`part_to_send`).
pub struct Atlas {
    side: u32,
    texel_bytes: u32,
    pages: Vec<AtlasPage>,
    /// The page slots are packed into.
    filling: usize,
}

impl Atlas {
    /// An atlas of no page yet: the first glyph makes one.
    fn new(side: u32, texel_bytes: u32) -> Atlas {
        Atlas { side, texel_bytes, pages: Vec::new(), filling: 0 }
    }

    /// The side of every page, in texels.
    pub fn side(&self) -> u32 {
        self.side
    }

    /// The side of every sheet, in texels: the texture a renderer makes
    /// for four pages.
    pub fn sheet_side(&self) -> u32 {
        self.side * ATLAS_SHEET_PAGES_A_SIDE
    }

    /// Where page `index` sits: its sheet, and the column and row of its
    /// top left texel in that sheet.
    ///
    /// Needed by a renderer, which writes a page's part at that place in
    /// the sheet's texture, and by the engine, whose uvs are into the
    /// sheet.
    pub fn page_place(&self, index: usize) -> (usize, u32, u32) {
        let pages_a_sheet: usize = ATLAS_PAGES_KEPT;
        let quarter: u32 = (index % pages_a_sheet) as u32;
        (index / pages_a_sheet, (quarter % ATLAS_SHEET_PAGES_A_SIDE) * self.side, (quarter / ATLAS_SHEET_PAGES_A_SIDE) * self.side)
    }

    /// Bytes a texel: 1 for the letters' coverage, 4 for the emoji's
    /// RGBA.
    pub fn texel_bytes(&self) -> u32 {
        self.texel_bytes
    }

    /// How many pages the atlas has: 0 until its first glyph.
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    /// The texels of page `index`: rows from the top, `side` texels each.
    /// The texel at column `x` of row `y` starts at byte
    /// `(y * side + x) * texel_bytes`.
    pub fn page(&self, index: usize) -> &[u8] {
        &self.pages[index].texels
    }

    /// The part of page `index` that a renderer at `sent` has not sent to
    /// its GPU, in the page's own texels. A renderer calls it once a frame
    /// for each page of a sheet it holds a texture of, after the frame's
    /// texts are shaped, and writes that rectangle of `page(index)` at the
    /// page's place in the texture (`page_place`): all the frame's new
    /// glyphs on that page in one write.
    ///
    /// Needed because a frame that draws one new letter otherwise sends a
    /// whole page. Each renderer keeps its own `AtlasSent` per page, so
    /// several renderers over one engine each get the part they lack.
    ///
    /// Returns the part, and what the renderer keeps as sent once it
    /// wrote it. An empty part when nothing was packed since `sent`. What
    /// the page holds so far for a new texture (`AtlasSent::default()`).
    /// The whole page for a texture that holds another page: another
    /// engine's, or this one before it was emptied.
    pub fn part_to_send(&self, index: usize, sent: AtlasSent) -> (AtlasPart, AtlasSent) {
        let page: &AtlasPage = &self.pages[index];
        page.shelf.part_to_send(page.id, page.version, sent)
    }

    /// A place for a `w` x `h` slot: on the page being filled, else on a
    /// new page, and past `ATLAS_PAGES_KEPT` pages on the page used
    /// longest ago, emptied. A page a text of frame `frame` used is never
    /// emptied: then a new page is made.
    ///
    /// Panics on a slot larger than a page; `ATLAS_GLYPH_MAX_PX` keeps
    /// every glyph far smaller.
    fn pack(&mut self, w: u32, h: u32, frame: u64) -> Packed {
        if let Some(page) = self.pages.get_mut(self.filling)
            && let Some((x, y)) = page.shelf.pack(w, h)
        {
            page.version = next_atlas_version();
            page.used_in_frame = frame;
            return Packed { page: self.filling, x, y, change: PageChange::None };
        }
        let unused: Option<usize> = if self.pages.len() < ATLAS_PAGES_KEPT { None } else { self.pages.iter().enumerate().filter(|(_, page)| page.used_in_frame < frame).min_by_key(|(_, page)| page.used_in_frame).map(|(index, _)| index) };
        let change: PageChange = match unused {
            Some(index) => {
                self.pages[index].empty(frame);
                self.filling = index;
                PageChange::Emptied
            }
            None => {
                self.pages.push(AtlasPage::new(self.side, self.texel_bytes, frame));
                self.filling = self.pages.len() - 1;
                PageChange::Added
            }
        };
        let page: &mut AtlasPage = &mut self.pages[self.filling];
        let (x, y): (u32, u32) = page.shelf.pack(w, h).expect("a slot fits an empty page");
        page.version = next_atlas_version();
        Packed { page: self.filling, x, y, change }
    }

    /// The uv of a `w` x `h` slot at column `x`, row `y` of page `page`,
    /// into the page's sheet (`page_place`).
    fn sheet_uv(&self, page: usize, x: u32, y: u32, w: u32, h: u32) -> [f32; 4] {
        let (_, page_x, page_y): (usize, u32, u32) = self.page_place(page);
        let sheet_side: f32 = self.sheet_side() as f32;
        [(page_x + x) as f32 / sheet_side, (page_y + y) as f32 / sheet_side, (page_x + x + w) as f32 / sheet_side, (page_y + y + h) as f32 / sheet_side]
    }

    /// Notes that a text of frame `frame` uses the pages `pages` names
    /// (`page_bit`): none of them is emptied in that frame.
    fn note_used(&mut self, pages: u64, frame: u64) {
        let mut left: u64 = pages;
        while left != 0 {
            let index: usize = left.trailing_zeros() as usize;
            left &= left - 1;
            // The last bit stands for page 63 and every page after it.
            let last: usize = if index == 63 { self.pages.len() } else { index + 1 };
            for page in self.pages.iter_mut().take(last).skip(index) {
                page.used_in_frame = frame;
            }
        }
    }
}

/// A text's measured size as the engine keeps it.
#[derive(Clone, Copy, Debug)]
struct KeptMeasure {
    size: SizePx,
    /// How many lines the text has at the measured width; 0 for a
    /// `TextEngine::narrowest_wrap` answer, which counts none.
    lines: u32,
    /// See `TextEngine::is_settled`.
    is_settled: bool,
}

/// Where one line's quads are in `KeptShape::quads`.
#[derive(Clone, Copy, Debug)]
struct LineQuads {
    first: u32,
    count: u32,
}

impl LineQuads {
    /// A line whose quads are not made.
    const NOT_MADE: LineQuads = LineQuads { first: u32::MAX, count: 0 };

    fn is_made(self) -> bool {
        self.first != u32::MAX
    }
}

/// A text's glyph quads as the engine keeps them, the pen at the origin:
/// the quads of the lines made so far.
///
/// A line is made when a caller first asks for it
/// (`TextEngine::shape_visible_into`). Needed so a long text with a few
/// lines in view has quads, and letters drawn, for those lines alone.
///
/// The quads' uvs are into atlas pages: a page emptied for new glyphs
/// drops every kept shape that names it.
#[derive(Clone, Debug)]
struct KeptShape {
    /// A line's quads lie together; the lines in the order they were
    /// made.
    quads: Vec<GlyphQuad>,
    /// Each line's quads in `quads`, for a text of two lines or more.
    /// Empty for a text of one line: its quads are all of `quads`.
    lines: Vec<LineQuads>,
    /// How many lines the text has at this width.
    line_count: u32,
    /// How many of them are made.
    lines_made: u32,
    /// See `TextEngine::is_settled`.
    is_settled: bool,
    /// Whether a quad names a big glyph. Such a shape tells its big
    /// glyphs each time it is asked for (`note_big_glyphs_shaped`), and
    /// is dropped with the first of them that is dropped.
    has_big_glyph: bool,
    /// The pages of the letters' atlas its quads are on (`page_bit`).
    /// The shape tells them each time it is asked for, so no page it
    /// shows is emptied in that frame.
    letter_pages: u64,
    /// `letter_pages`, of the emoji atlas.
    emoji_pages: u64,
    /// A rich text's underlines and backgrounds, the pen at the origin, of
    /// the lines made so far; empty for a plain text.
    rects: Vec<RunRect>,
}

impl KeptShape {
    /// A shape of a text of `line_count` lines, none made.
    fn new(line_count: u32, is_settled: bool) -> KeptShape {
        let lines: Vec<LineQuads> = if line_count > 1 { vec![LineQuads::NOT_MADE; line_count as usize] } else { Vec::new() };
        KeptShape { quads: Vec::new(), lines, line_count, lines_made: 0, is_settled, has_big_glyph: false, letter_pages: 0, emoji_pages: 0, rects: Vec::new() }
    }

    /// Notes the pages and big glyphs of the quads from `first` on: the
    /// ones made last (`TextEngine::make_lines`).
    ///
    /// Needed so each draw of a kept text marks the atlas pages its
    /// letters are on as used, without walking its quads again.
    fn note_pages(&mut self, first: usize) {
        for quad in &self.quads[first..] {
            if quad.big_glyph.is_some() {
                self.has_big_glyph = true;
            } else if quad.color {
                self.emoji_pages |= page_bit(quad.page);
            } else {
                self.letter_pages |= page_bit(quad.page);
            }
        }
    }

    /// Appends the rects of the lines `asked` to `out`, moved by
    /// (`dx`, `dy`).
    fn append_rects_to(&self, asked: &Range<u32>, dx: Px, dy: Px, out: &mut Vec<RunRect>) {
        out.extend(self.rects.iter().filter(|rect| asked.contains(&rect.line)).map(|rect| RunRect { x: rect.x + dx, y: rect.y + dy, ..*rect }));
    }

    fn is_line_made(&self, line: u32) -> bool {
        match self.lines.get(line as usize) {
            Some(quads) => quads.is_made(),
            // A text of one line, or of none.
            None => self.lines_made == self.line_count,
        }
    }

    /// Whether every line of `asked` is made.
    fn has_lines(&self, asked: &Range<u32>) -> bool {
        self.lines_made == self.line_count || asked.clone().all(|line| self.is_line_made(line))
    }

    /// Notes that `line` is made: its quads are those from `first` to
    /// the end of `quads`.
    fn note_line_made(&mut self, line: u32, first: usize) {
        let count: u32 = (self.quads.len() - first) as u32;
        if let Some(quads) = self.lines.get_mut(line as usize) {
            *quads = LineQuads { first: first as u32, count };
        }
        self.lines_made += 1;
    }

    /// Appends the quads of the lines `asked` to `out`, moved by
    /// (`dx`, `dy`). Every line of `asked` is made, and `asked` ends at
    /// the text's last line or before.
    fn append_to(&self, asked: &Range<u32>, dx: Px, dy: Px, out: &mut Vec<GlyphQuad>) {
        let moved = |q: &GlyphQuad| GlyphQuad { x: q.x + dx, y: q.y + dy, ..*q };
        let is_whole: bool = asked.start == 0 && asked.end == self.line_count && self.lines_made == self.line_count;
        if is_whole || self.lines.is_empty() {
            out.extend(self.quads.iter().map(moved));
            return;
        }
        for line in asked.clone() {
            let at: LineQuads = self.lines[line as usize];
            out.extend(self.quads[at.first as usize..(at.first + at.count) as usize].iter().map(moved));
        }
    }
}

/// Marks the big glyphs `quads` name as shaped now: they are the last
/// that `TextEngine::start_frame` drops.
///
/// A function over the two fields, not a method, so a caller can hold a
/// kept shape of the same engine while it calls.
fn note_big_glyphs_shaped(big_glyphs: &mut HashMap<BigGlyphId, KeptBigGlyph>, clock: &mut u64, quads: &[GlyphQuad]) {
    for id in quads.iter().filter_map(|quad| quad.big_glyph) {
        if let Some(kept) = big_glyphs.get_mut(&id) {
            *clock += 1;
            kept.shaped_at = *clock;
        }
    }
}

/// The engine's costly steps since the last `TextEngine::take_work`:
/// how often each ran, and for how long.
///
/// Needed to see where a slow frame's text time goes, and whether a text
/// is laid out more than once.
///
/// A step is counted only when it ran. A text the engine has measured or
/// shaped before costs a lookup and counts nothing, so a frame that
/// shows nothing new reads all zeros.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct TextWork {
    /// Texts laid out: their letters turned into glyphs and their lines
    /// broken, the costliest step. Once in one size and face, at a text's
    /// first measure or draw, whichever asks first, and again only after
    /// what the engine kept of it was dropped (`LAYOUTS_KEPT`,
    /// `CACHE_CAP`). A short text (`LAYOUT_KEPT_FROM_BYTES`) also at a
    /// width that breaks its lines otherwise, and for its narrowest width
    /// when none of its lay-outs was at a width. Each group of a long
    /// text laid out counts one (`GROUPS_FROM_BYTES`).
    pub texts_laid_out: u32,
    pub seconds_laying_out: f32,
    /// Kept lay-outs whose lines were broken again: for a measure or a
    /// draw at another width. No letter is turned into a glyph for it.
    pub lines_broken_again: u32,
    pub seconds_breaking_lines: f32,
    /// Long texts cut into groups (`GROUPS_FROM_BYTES`): at a text's
    /// first lay-out, and again after its cut was dropped
    /// (`CUT_TEXTS_KEPT`). A cut hashes the text's bytes about twice.
    pub texts_cut: u32,
    /// Texts whose glyph quads were made to draw them (`shape`,
    /// `shape_into`, `shape_visible_into`): each a text not drawn before,
    /// one more of whose lines came into view, or one whose kept shape
    /// was dropped with its page or with a big glyph.
    pub shapes_to_draw: u32,
    /// Time of making those quads, without the lay-outs and without the
    /// letters drawn for them.
    pub seconds_shaping_to_draw: f32,
    /// Letters drawn into an atlas or as a big glyph: at first sight, and
    /// again after their page was emptied or their big glyph dropped.
    pub letters_drawn: u32,
    pub seconds_drawing_letters: f32,
    /// Atlas pages made (`ATLAS_PAGE_SIDE`, `COLOR_ATLAS_PAGE_SIDE`): a
    /// renderer makes a texture for each.
    pub pages_added: u32,
    /// Atlas pages emptied for new glyphs (`ATLAS_PAGES_KEPT`). Each
    /// drops the kept shapes and the glyphs on that page: a renderer
    /// sends the page whole again.
    pub pages_emptied: u32,
}

pub struct TextEngine {
    /// The fonts, the line layout and the letter drawing on `parley`.
    parley: parley_parts::ParleyParts,
    /// The faces whose letters are all as wide, for `caret_places`.
    fixed_pitches: fixed_pitch::FixedPitches,
    /// (glyph, faux bold) → its coverage-atlas slot; a bold glyph is its
    /// own raster.
    slots: HashMap<(parley_parts::GlyphKey, bool), Option<Slot>>,
    /// A swash-painted color glyph → its color-atlas slot.
    color_slots: HashMap<parley_parts::GlyphKey, Option<Slot>>,
    /// path key (as written in the .gogo) → face.
    faces: HashMap<String, Face>,
    default_face: Option<Face>,
    /// The letters' atlas: 8-bit coverage.
    letters: Atlas,
    /// The emoji atlas: straight RGBA.
    emoji: Atlas,
    /// A host-painted cluster (its text, the size's bits) → its
    /// color-atlas slot.
    host_slots: HashMap<(String, u32), Option<Slot>>,
    /// The host's emoji painter, when it has one (Android).
    host_color_glyph_painter: Option<HostColorGlyphPainter>,
    /// The OS font scan ran (once per engine).
    system_loaded: bool,
    /// Family names the scan found, sorted, each once.
    system_families: Vec<String>,
    /// Goes up by one at each `start_frame`. A page a text used in this
    /// frame (`AtlasPage::used_in_frame`) is not emptied, and a lay-out a
    /// text used in this frame or the frame before
    /// (`KeptLayout::used_in_frame`) is not dropped.
    frame: u64,
    /// Keyed by a hash of (text, size, width, font) — no String is built
    /// to look a measure up (a page lays out every animated frame). The
    /// engine serves every page, and their `StrId`s overlap, so the text
    /// itself is hashed, not its id. A 64-bit collision would return a
    /// wrong size for one string in ~10^19; accepted.
    measure_cache: HashKeyed<KeptMeasure>,
    /// Keyed by a hash of (text, size, width, font, box_w, halign).
    shape_cache: HashKeyed<KeptShape>,
    /// The lay-out of a long text (`LAYOUT_KEPT_FROM_BYTES`), or of one
    /// of its groups (`GROUPS_FROM_BYTES`), keyed by a hash of (its text,
    /// size, face, and a group's reading direction): the measures and
    /// the shapes of the text at every width read them (`take_text`). A
    /// group's lay-out serves every text that has the group.
    layouts: HashKeyed<KeptLayout>,
    /// A short text's glyph places, keyed by the text's `layout_key`: its
    /// measures and its shapes at every width that breaks its lines the
    /// same read them (`take_text`).
    short_texts: HashKeyed<TextPlaces>,
    /// The groups of a long text of several (`GROUPS_FROM_BYTES`), each
    /// its bytes and the key of its lay-out in `layouts`, keyed by the
    /// text's `layout_key`: a text is cut once (`CUT_TEXTS_KEPT`).
    text_groups: HashKeyed<KeptCut>,
    /// Goes up by one when a kept lay-out is dropped or its lines are
    /// broken again. A long text whose groups were checked at the count
    /// of now needs no new check (`KeptCut`): a lay-out added changes no
    /// group a text had kept.
    layouts_changes: u64,
    /// Test only: a long text is one group
    /// (`TextEngine::lay_out_long_texts_whole`).
    is_laying_out_whole: bool,
    /// The bytes of the texts `layouts` holds (`LAYOUT_TEXT_BYTES_KEPT`).
    layout_text_bytes: usize,
    /// `make_room_for`'s lists, kept so a drop allocates nothing once they
    /// have grown: the keys of the groups of the text being laid out, and
    /// the frame each lay-out that may go was last used in, with its
    /// text's bytes.
    room_own: Vec<u64>,
    room_old: Vec<(u64, usize)>,
    /// The big glyphs kept: the ones a slot or a kept shape may name.
    big_glyphs: HashMap<BigGlyphId, KeptBigGlyph>,
    /// The bytes of all `big_glyphs`' texels.
    big_glyph_bytes: usize,
    /// Goes up by one each time a text shapes a big glyph. The order in
    /// which big glyphs were last shaped is the order of their
    /// `shaped_at`.
    big_glyph_clock: u64,
    /// `big_glyph_clock` at the last `start_frame`: a big glyph shaped
    /// later was shaped since that call.
    big_glyphs_checked_at: u64,
    /// What `take_work` returns.
    work: TextWork,
    /// Pictures made of outlines (an SVG at the build), drawn into the
    /// color atlas at the size shown (`outline_quad`).
    outlines: outline_pictures::OutlinePictures,
    /// The glyphs and rectangles a search for a text's places shapes
    /// into (`EpxMeasure::rich_places`), kept so it allocates nothing.
    place_glyphs: Vec<GlyphQuad>,
    place_rects: Vec<RunRect>,
}

/// Stands where the width goes in the key of a
/// `TextEngine::narrowest_wrap` answer (`key_with`).
///
/// Needed so that answer never shares an entry with a `measure` of the
/// same text: no width is this number (`width_bits`).
const NARROWEST_WRAP_KEY: u64 = 1 << 33;

/// Goes into the key of a `TextEngine::first_baseline` answer after the
/// width's (`key_with`), so it shares no entry with a `measure` of the same
/// text at the same width.
const FIRST_BASELINE_KEY: u64 = 1 << 34;

/// A hasher for a key that is a hash already (`layout_key`,
/// `key_with`): the key is its own hash.
///
/// Needed because a layout asks the engine for the same measures again
/// at every pass, and hashing their 64-bit key a second time took about
/// 100 instructions of each answer.
#[derive(Default)]
struct KeyIsItsHash(u64);

impl Hasher for KeyIsItsHash {
    fn finish(&self) -> u64 {
        self.0
    }

    fn write(&mut self, bytes: &[u8]) {
        // Not a `u64`: folded in, so any key still hashes.
        for byte in bytes {
            self.0 = self.0.rotate_left(8) ^ u64::from(*byte);
        }
    }

    fn write_u64(&mut self, key: u64) {
        self.0 = key;
    }
}

/// A map keyed by a 64-bit hash (`KeyIsItsHash`).
type HashKeyed<V> = HashMap<u64, V, BuildHasherDefault<KeyIsItsHash>>;

/// A key made of another key and one number more: a text's measure or
/// shape keyed by its lay-out's key (`layout_key`) and its width.
///
/// Needed so a call hashes its text once, however many keys it reads:
/// a label's hash costs about 100 instructions, this about 10.
fn key_with(key: u64, more: u64) -> u64 {
    // splitmix64's mix: each bit of both numbers moves every bit of the
    // key, as a map keyed by it needs (`KeyIsItsHash`).
    let mut mixed: u64 = key ^ more.wrapping_mul(0x9E37_79B9_7F4A_7C15);
    mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

/// A width as `key_with` takes it: its bits, and a number no `f32`'s
/// bits are for no width.
fn width_bits(width: Option<Px>) -> u64 {
    width.map_or(1 << 32, |width| u64::from(width.0.to_bits()))
}

impl TextEngine {

    /// Returns what the engine's costly steps did since the last call,
    /// and starts counting anew.
    ///
    /// Needed by a host that prints where a slow frame went: it takes
    /// the work once a frame, after the frame's text was drawn.
    pub fn take_work(&mut self) -> TextWork {
        std::mem::take(&mut self.work)
    }

    /// What `take_work` would return, left in place.
    ///
    /// Needed by a caller that is not the one that takes the work: it
    /// sees whether its own texts emptied an atlas page, and the host's
    /// count of the frame stays whole.
    pub fn work(&self) -> TextWork {
        self.work
    }

    /// Whether `key` (style suffix ignored) names a registered face.
    pub fn has_face(&self, key: &str) -> bool {
        self.faces.contains_key(split_style(key).0)
    }

    /// Whether the face `key` names (style suffix ignored) has a bold of
    /// its own: a variable font file whose weight axis reaches one.
    ///
    /// Needed by a host that must know whether a text gets wider when
    /// it turns bold. A bold text in such a face is laid out in the
    /// file's own bold letters, which are wider than its regular ones.
    /// In any other face the engine draws bold (the regular letters,
    /// thicker), and the text keeps its width.
    ///
    /// Returns false for a key no face is under.
    pub fn has_own_bold(&self, key: &str) -> bool {
        self.faces.get(split_style(key).0).is_some_and(Face::has_own_bold)
    }

    /// Whether the face `key` names (style suffix ignored) slants its
    /// own letters: a variable font file with an italic axis, or a
    /// slant axis that leans to the right. In any other face the engine
    /// draws italic (the upright letters, skewed).
    ///
    /// Returns false for a key no face is under.
    pub fn has_own_italic(&self, key: &str) -> bool {
        self.faces.get(split_style(key).0).is_some_and(Face::has_own_italic)
    }

    /// The key of the face `key` names, a style ending kept: for a
    /// face a page's file names (`font="res://.."`), or one added
    /// before.
    ///
    /// Needed by code that writes a font on a node
    /// (`gogo_ui::Runtime::set_font`) and did not add the face itself.
    ///
    /// Returns `None` when no face is under `key`.
    pub fn face_key(&self, key: &str) -> Option<FontKey> {
        self.has_face(key).then(|| FontKey::of_face_in_engine(key))
    }

    /// The family names `load_system_fonts` found (empty before it ran).
    pub fn system_families(&self) -> &[String] {
        &self.system_families
    }

    /// Drops the kept measure and shape of every text that is not
    /// settled (`is_settled`). Called when a font joins the database.
    ///
    /// Needed in place of dropping them all: the frame after the
    /// device's fonts were read measured and shaped every text on
    /// screen again, 80 texts in 35 ms on an old phone, and none came
    /// out different.
    fn forget_unsettled_texts(&mut self) {
        self.measure_cache.retain(|_, kept| kept.is_settled);
        self.shape_cache.retain(|_, kept| kept.is_settled);
        self.layouts.retain(|_, kept| kept.is_settled);
        self.layouts_changes += 1;
        self.short_texts.retain(|_, kept| kept.is_settled);
        self.layout_text_bytes = self.layouts.values().map(KeptLayout::text_bytes).sum();
    }

    /// The one glyph of `ch` at `font_size` px with the pen at the origin:
    /// its ink box and atlas uv, or None when the face draws nothing for
    /// it. The `text_fit=stretch` word maps this box onto a Label's rect.
    pub fn glyph(&mut self, ch: &str, font_size: Px, font: Option<&str>) -> Option<GlyphQuad> {
        self.shape(ch, TextPx::one_line(font_size), None, font, Px(0.0), Px(0.0), Px(0.0), 0).into_iter().find(|g| g.w > Px(0.0) && g.h > Px(0.0))
    }

    /// The letters' atlas: 8-bit coverage, in pages.
    pub fn atlas(&self) -> &Atlas {
        &self.letters
    }

    /// The emoji atlas: straight RGBA, in pages.
    pub fn color_atlas(&self) -> &Atlas {
        &self.emoji
    }

    /// Installs (or removes) the host's emoji painter. A load-time call:
    /// drops the shape cache and every host-painted slot, so a cluster
    /// the old painter drew is painted again by the new one.
    pub fn set_host_color_glyph_painter(&mut self, host: Option<HostColorGlyphPainter>) {
        self.host_color_glyph_painter = host;
        // A big glyph the old painter drew goes with its slot.
        for id in self.host_slots.values().filter_map(|slot| slot.and_then(|s| s.big_glyph)) {
            if let Some(kept) = self.big_glyphs.remove(&id) {
                self.big_glyph_bytes -= kept.texels.len();
            }
        }
        self.host_slots.clear();
        self.shape_cache.clear();
    }

    /// The raster of the big glyph a quad names (`GlyphQuad::big_glyph`).
    ///
    /// Needed by a renderer, to make the glyph's texture the first time
    /// it draws it, and to free that texture later: see `BigGlyph`.
    ///
    /// Returns `None` once the engine dropped the glyph (`start_frame`),
    /// and for another engine's id. An id out of a quad shaped since the
    /// last `start_frame` always has its raster.
    pub fn big_glyph(&self, id: BigGlyphId) -> Option<BigGlyph<'_>> {
        self.big_glyphs.get(&id).map(|kept| BigGlyph { width: kept.width, height: kept.height, is_color: kept.is_color, texels: &kept.texels, version: kept.version })
    }

    /// Starts a frame. A renderer calls it once a frame, before it shapes
    /// the frame's texts.
    ///
    /// Drops big glyphs while their texels hold more than
    /// `BIG_GLYPH_KEPT_BYTES`: the one shaped longest ago first, and
    /// never one a text shaped since the call before this one. From the
    /// call on, an atlas page a text of the frame uses is not emptied
    /// for new glyphs (`ATLAS_PAGES_KEPT`), and a lay-out a text of this
    /// frame or of the frame before used is not dropped (`LAYOUTS_KEPT`).
    ///
    /// Needed because the engine cannot tell by itself what is still
    /// shown, and a box resized by a drag leaves a big glyph behind per
    /// frame (`BIG_GLYPH_KEPT_BYTES`). Between two calls a renderer
    /// shapes all it shows, so what the last frame showed is never
    /// dropped, however much it is: a screen of big letters does not
    /// have them drawn again every frame.
    ///
    /// WARNING: without this call no big glyph is ever dropped and no
    /// page is emptied: an atlas whose pages are full gets more.
    ///
    /// Before a first call no lay-out counts as used: past a limit every
    /// lay-out but the ones of the text being laid out is dropped, so a
    /// host that only measures holds no more than the limits.
    ///
    /// A dropped glyph's id is dead: the kept shapes that name it are
    /// dropped with it, and the glyph is drawn again, under a new id,
    /// when a text next needs it.
    pub fn start_frame(&mut self) {
        self.frame += 1;
        let shaped_since: u64 = std::mem::replace(&mut self.big_glyphs_checked_at, self.big_glyph_clock);
        let mut is_any_dropped: bool = false;
        while self.big_glyph_bytes > BIG_GLYPH_KEPT_BYTES {
            let longest_ago: Option<BigGlyphId> = self.big_glyphs.iter().filter(|(_, kept)| kept.shaped_at <= shaped_since).min_by_key(|(_, kept)| kept.shaped_at).map(|(id, _)| *id);
            let Some(id) = longest_ago else { break };
            if let Some(kept) = self.big_glyphs.remove(&id) {
                self.big_glyph_bytes -= kept.texels.len();
            }
            is_any_dropped = true;
        }
        self.start_outlines_frame();
        if !is_any_dropped {
            return;
        }
        let big_glyphs: &HashMap<BigGlyphId, KeptBigGlyph> = &self.big_glyphs;
        let is_kept = |slot: &Option<Slot>| slot.and_then(|s| s.big_glyph).is_none_or(|id| big_glyphs.contains_key(&id));
        self.slots.retain(|_, slot| is_kept(slot));
        self.color_slots.retain(|_, slot| is_kept(slot));
        self.host_slots.retain(|_, slot| is_kept(slot));
        self.shape_cache.retain(|_, kept| !kept.has_big_glyph || kept.quads.iter().all(|quad| quad.big_glyph.is_none_or(|id| big_glyphs.contains_key(&id))));
    }

    /// The face `font` names (its style suffix ignored), else the default.
    fn face(&self, font: Option<&str>) -> Option<&Face> {
        face_in(&self.faces, &self.default_face, font)
    }

    /// (bold, italic) as the key's suffix spells them.
    fn style(font: Option<&str>) -> (bool, bool) {
        font.map_or((false, false), |f| {
            let (_, b, i) = split_style(f);
            (b, i)
        })
    }

    /// The metrics of the face `font` names, else the default face's, else
    /// `FaceMetrics::FALLBACK`.
    pub fn metrics(&self, font: Option<&str>) -> FaceMetrics {
        self.face(font).map_or(FaceMetrics::FALLBACK, |f| f.metrics)
    }

    /// Shapes `text` into glyph quads with the pen at (x, y) = the top-left
    /// of the text box; rasterizes new glyphs into the atlas. `halign`:
    /// 0 start, 1 center, 2 end within `box_w` (when wrapping).
    // The words of `shape_into`, which a renderer calls with each label's
    // place and box; a struct of them would be built at every call.
    #[allow(clippy::too_many_arguments)]
    pub fn shape(&mut self, text: &str, size: TextPx, max_width: Option<Px>, font: Option<&str>, x: Px, y: Px, box_w: Px, halign: u8) -> Vec<GlyphQuad> {
        let mut out: Vec<GlyphQuad> = Vec::new();
        self.shape_into(text, size, max_width, font, x, y, box_w, halign, &mut out);
        out
    }

    /// `shape` appending to `out` instead of returning a vector.
    ///
    /// Needed because a renderer shapes every label of every frame
    /// through here: a run the cache holds then costs no allocation, so a
    /// frame that shows only cached text allocates nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn shape_into(&mut self, text: &str, size: TextPx, max_width: Option<Px>, font: Option<&str>, x: Px, y: Px, box_w: Px, halign: u8, out: &mut Vec<GlyphQuad>) {
        self.shape_lines_into(text, size, max_width, font, x, y, box_w, halign, None, out);
    }

    /// `shape_into` for the lines that show alone: the lines of `text`
    /// that reach into the rows from `from_y` to `to_y`, which are in
    /// the coordinates of `y`.
    ///
    /// Needed for a text longer than what shows of it (a file in a
    /// scrolled box, a row of a list below the screen's end): its other
    /// lines get no quad, and their letters are not drawn. A wall of
    /// text then costs what is in view, on its first frame and on every
    /// frame after. A line is made when it first comes into view, and
    /// kept.
    ///
    /// One line above and one below the rows are made too, because a
    /// letter's ink may reach out of its line. Ink that reaches further
    /// (marks stacked on a letter over several lines) is cut where its
    /// own line is more than one line outside the rows.
    #[allow(clippy::too_many_arguments)]
    pub fn shape_visible_into(&mut self, text: &str, size: TextPx, max_width: Option<Px>, font: Option<&str>, x: Px, y: Px, box_w: Px, halign: u8, from_y: Px, to_y: Px, out: &mut Vec<GlyphQuad>) {
        self.shape_lines_into(text, size, max_width, font, x, y, box_w, halign, Some((from_y, to_y)), out);
    }

    /// `shape_into`, for every line of the text or, with `rows`, for the
    /// lines that reach into those rows (`shape_visible_into`).
    #[allow(clippy::too_many_arguments)]
    fn shape_lines_into(&mut self, text: &str, size: TextPx, max_width: Option<Px>, font: Option<&str>, x: Px, y: Px, box_w: Px, halign: u8, rows: Option<(Px, Px)>, out: &mut Vec<GlyphQuad>) {
        let (dx, dy) = (x.round(), top_px(y));
        // The lines asked for, by number. The end may be past the
        // text's last line: how many lines it has is not known yet.
        let band: Range<u32> = match rows {
            Some((from_y, to_y)) => self.lines_between(size, font, from_y - dy, to_y - dy),
            None => 0..u32::MAX,
        };
        if band.is_empty() {
            return;
        }
        let (face_key, is_bold, is_italic): (Option<&str>, bool, bool) = font.map_or((None, false, false), |font| {
            let (face_key, is_bold, is_italic) = split_style(font);
            (Some(face_key), is_bold, is_italic)
        });
        // What the lay-out is kept by: the face, and a style the face
        // has of its own.
        let face_key: Option<&str> = if is_bold || is_italic { laid_key(&self.faces, &self.default_face, font) } else { face_key };
        let text_key: u64 = layout_key(text, size, face_key);
        let drawn_as: u64 = u64::from(box_w.0.to_bits()) | u64::from(halign) << 32 | u64::from(is_bold) << 40 | u64::from(is_italic) << 41;
        let key: u64 = key_with(key_with(text_key, width_bits(max_width)), drawn_as);
        if let Some(kept) = self.shape_cache.get(&key) {
            let asked: Range<u32> = band.start.min(kept.line_count)..band.end.min(kept.line_count);
            if kept.has_lines(&asked) {
                if !asked.is_empty() {
                    kept.append_to(&asked, dx, dy, out);
                }
                if kept.has_big_glyph {
                    note_big_glyphs_shaped(&mut self.big_glyphs, &mut self.big_glyph_clock, &kept.quads);
                }
                self.letters.note_used(kept.letter_pages, self.frame);
                self.emoji.note_used(kept.emoji_pages, self.frame);
                self.note_drawn(text_key, text, size, face_key, false);
                return;
            }
        }
        if rows.is_some() {
            // The line count from the text's measure, which a renderer
            // asked for already: a text with no line in the rows is then
            // not laid out to learn that.
            let line_count: u32 = self.measured_keyed(text_key, text, size, max_width, face_key, None).lines;
            if band.start >= line_count {
                return;
            }
        }
        let taken: TakenText = self.take_text(text_key, text, size, face_key, Lines::At(max_width), false, None);
        let line_count: u32 = taken.line_count();
        let asked: Range<u32> = band.start.min(line_count)..band.end.min(line_count);
        if asked.is_empty() && rows.is_some() {
            // No line of the text shows: nothing is made or kept for it.
            self.give_back(taken);
            return;
        }
        // A kept shape with another line count is of other fonts: made anew.
        let mut kept: KeptShape = match self.shape_cache.remove(&key) {
            Some(kept) if kept.line_count == line_count => kept,
            _ => KeptShape::new(line_count, taken.is_settled()),
        };
        // The pages of the lines made before show in this frame: none of
        // them is emptied for a letter of the lines made now.
        self.letters.note_used(kept.letter_pages, self.frame);
        self.emoji.note_used(kept.emoji_pages, self.frame);
        let started: Instant = Instant::now();
        let letter_seconds_before: f32 = self.work.seconds_drawing_letters;
        self.make_lines(&taken, text, size, font, box_w, halign, asked.clone(), &mut kept);
        self.work.shapes_to_draw += 1;
        self.work.seconds_shaping_to_draw += (started.elapsed().as_secs_f32() - (self.work.seconds_drawing_letters - letter_seconds_before)).max(0.0);
        self.give_back(taken);
        // A big glyph a line found drawn is shaped now, like one it drew.
        if kept.has_big_glyph {
            note_big_glyphs_shaped(&mut self.big_glyphs, &mut self.big_glyph_clock, &kept.quads);
        }
        kept.append_to(&asked, dx, dy, out);
        if self.shape_cache.len() >= CACHE_CAP {
            self.shape_cache.clear();
        }
        self.shape_cache.insert(key, kept);
    }

    /// `shape_into` for a rich text: its glyph quads appended to `glyphs`,
    /// each naming its run's format (`GlyphQuad::format`), and its
    /// underlines and backgrounds to `rects`, the pen at (x, y), the
    /// top-left of the text's box. `halign`: 0 start, 1 center, 2 end
    /// within `box_w`.
    ///
    /// Every line of the text is made at its first draw, not only the
    /// lines in view: a rich text is a paragraph, and a long text with
    /// formats is a list of them (docs/todo-richtext.md, RT7).
    ///
    /// A rich text drawn again with other colors reads its kept quads:
    /// a renderer tints each quad by its format, so a hover that recolors a
    /// run shapes nothing.
    #[allow(clippy::too_many_arguments)]
    pub fn shape_rich_into(&mut self, rich: RichInLabel<'_>, max_width: Option<Px>, x: Px, y: Px, box_w: Px, halign: u8, glyphs: &mut Vec<GlyphQuad>, rects: &mut Vec<RunRect>) {
        let (dx, dy) = (x.round(), top_px(y));
        let (text_key, paint_key): (u64, u64) = rich_keys(&rich, &self.faces, &self.default_face);
        let face_key: Option<&str> = face_of(rich.font);
        let text: &str = rich.rich.text();
        let drawn_as: u64 = key_with(paint_key, u64::from(box_w.0.to_bits()) | u64::from(halign) << 32);
        let key: u64 = key_with(key_with(text_key, width_bits(max_width)), drawn_as);
        if let Some(kept) = self.shape_cache.get(&key) {
            let every_line: Range<u32> = 0..kept.line_count;
            kept.append_to(&every_line, dx, dy, glyphs);
            kept.append_rects_to(&every_line, dx, dy, rects);
            if kept.has_big_glyph {
                note_big_glyphs_shaped(&mut self.big_glyphs, &mut self.big_glyph_clock, &kept.quads);
            }
            self.letters.note_used(kept.letter_pages, self.frame);
            self.emoji.note_used(kept.emoji_pages, self.frame);
            self.note_drawn(text_key, text, rich.size, face_key, true);
            return;
        }
        let taken: TakenText = self.take_text(text_key, text, rich.size, face_key, Lines::At(max_width), false, Some(&rich));
        let line_count: u32 = taken.line_count();
        let every_line: Range<u32> = 0..line_count;
        let mut kept: KeptShape = KeptShape::new(line_count, taken.is_settled());
        let started: Instant = Instant::now();
        let letter_seconds_before: f32 = self.work.seconds_drawing_letters;
        self.make_rich_lines(&taken, &rich, box_w, halign, &mut kept);
        self.work.shapes_to_draw += 1;
        self.work.seconds_shaping_to_draw += (started.elapsed().as_secs_f32() - (self.work.seconds_drawing_letters - letter_seconds_before)).max(0.0);
        self.give_back(taken);
        if kept.has_big_glyph {
            note_big_glyphs_shaped(&mut self.big_glyphs, &mut self.big_glyph_clock, &kept.quads);
        }
        kept.append_to(&every_line, dx, dy, glyphs);
        kept.append_rects_to(&every_line, dx, dy, rects);
        if self.shape_cache.len() >= CACHE_CAP {
            self.shape_cache.clear();
        }
        self.shape_cache.insert(key, kept);
    }

    /// The lines of a text that reach into the rows from `from` to `to`,
    /// both counted from the text's top: each line whose own rows meet
    /// them, and one line more above and below
    /// (`shape_visible_into`).
    ///
    /// Returns the lines by number. The end may be past the text's last
    /// line. Every line when a number is no number (NaN): such rows say
    /// nothing about what shows.
    fn lines_between(&self, size: TextPx, font: Option<&str>, from: Px, to: Px) -> Range<u32> {
        let line_height: f32 = self.metrics(font).line_height(size).0;
        if from.0.is_nan() || to.0.is_nan() || line_height.is_nan() || line_height <= 0.0 {
            return 0..u32::MAX;
        }
        if to <= from {
            return 0..0;
        }
        let first: f32 = (from.0 / line_height).floor() - 1.0;
        let end: f32 = (to.0 / line_height).ceil() + 1.0;
        // `as` stops at the type's ends: a far place is line 0 or the last.
        (first.max(0.0) as u32)..(end.max(0.0) as u32)
    }

    /// The host's raster of `cluster` packed into the color atlas; `None`
    /// = the host drew nothing (the caller falls back to swash).
    fn host_slot(&mut self, cluster: &str, font_size_bits: u32) -> Option<Option<Slot>> {
        let painted: HostColorGlyph = (self.host_color_glyph_painter.as_mut()?)(cluster, Px(f32::from_bits(font_size_bits)))?;
        if painted.width == 0 || painted.height == 0 || painted.rgba.len() != (painted.width * painted.height * 4) as usize {
            return Some(Some(Slot::without_ink(true)));
        }
        if painted.width.max(painted.height) > ATLAS_GLYPH_MAX_PX {
            return Some(Some(self.keep_big_glyph(&painted.rgba, painted.width, painted.height, painted.left, painted.top, true)));
        }
        Some(Some(self.pack_color(&painted.rgba, painted.width, painted.height, painted.left, painted.top, false)))
    }

    /// Keeps `texels`, the `w` x `h` raster of a glyph too big for an
    /// atlas (`ATLAS_GLYPH_MAX_PX`), as a big glyph of its own: coverage
    /// bytes, or straight RGBA when `is_color`.
    ///
    /// Needed in one place because a letter, a swash-painted emoji and a
    /// host-painted emoji all end here.
    ///
    /// The kept raster is two texels wider and taller: the ink with one
    /// empty texel on every side (`BigGlyph`).
    ///
    /// Returns the glyph's slot, its uv over the ink alone.
    fn keep_big_glyph(&mut self, texels: &[u8], w: u32, h: u32, left: i32, top: i32, is_color: bool) -> Slot {
        let texel_bytes: usize = if is_color { 4 } else { 1 };
        let (width, height): (u32, u32) = (w + 2, h + 2);
        let (ink_row_bytes, row_bytes): (usize, usize) = (w as usize * texel_bytes, width as usize * texel_bytes);
        let mut bordered: Vec<u8> = vec![0; row_bytes * height as usize];
        for row in 0..h as usize {
            let first: usize = (row + 1) * row_bytes + texel_bytes;
            bordered[first..first + ink_row_bytes].copy_from_slice(&texels[row * ink_row_bytes..(row + 1) * ink_row_bytes]);
        }
        let id: BigGlyphId = BigGlyphId::next();
        self.big_glyph_clock += 1;
        self.big_glyph_bytes += bordered.len();
        self.big_glyphs.insert(id, KeptBigGlyph { width, height, is_color, texels: bordered, version: 0, shaped_at: self.big_glyph_clock });
        let (width, height): (f32, f32) = (width as f32, height as f32);
        Slot { u0: 1.0 / width, v0: 1.0 / height, u1: (w + 1) as f32 / width, v1: (h + 1) as f32 / height, left, top, width: w, height: h, color: is_color, page: 0, big_glyph: Some(id) }
    }

    /// `rgba` (`w` x `h`) into the color atlas, which holds STRAIGHT
    /// color (the renderer's image quads premultiply on sample):
    /// `premultiplied` rows (swash's) are divided out on the way in.
    fn pack_color(&mut self, rgba: &[u8], w: u32, h: u32, left: i32, top: i32, premultiplied: bool) -> Slot {
        let (page, px, py): (usize, u32, u32) = self.pack(true, w + 1, h + 1);
        let side: u32 = self.emoji.side;
        let texels: &mut [u8] = &mut self.emoji.pages[page].texels;
        for row in 0..h {
            let src = &rgba[(row * w * 4) as usize..((row + 1) * w * 4) as usize];
            let dst = (((py + row) * side + px) * 4) as usize;
            let out = &mut texels[dst..dst + (w * 4) as usize];
            out.copy_from_slice(src);
            if premultiplied {
                straight_from_premultiplied(out);
            }
        }
        let [u0, v0, u1, v1]: [f32; 4] = self.emoji.sheet_uv(page, px, py, w, h);
        Slot { u0, v0, u1, v1, left, top, width: w, height: h, color: true, page: page as u32, big_glyph: None }
    }

    /// A place for a `w` x `h` slot in the letters' atlas, or in the
    /// emoji atlas when `is_color` (`Atlas::pack`).
    ///
    /// Needed in one place because a page emptied for the slot takes the
    /// slots of its glyphs and every kept shape that names it along: a
    /// text that showed them is shaped again, and its letters drawn again
    /// on another page, when it is next shown.
    ///
    /// Returns the slot's page and its top left corner.
    fn pack(&mut self, is_color: bool, w: u32, h: u32) -> (usize, u32, u32) {
        let atlas: &mut Atlas = if is_color { &mut self.emoji } else { &mut self.letters };
        let packed: Packed = atlas.pack(w, h, self.frame);
        match packed.change {
            PageChange::None => {}
            PageChange::Added => self.work.pages_added += 1,
            PageChange::Emptied => {
                self.work.pages_emptied += 1;
                let bit: u64 = page_bit(packed.page as u32);
                if is_color {
                    self.color_slots.retain(|_, slot| !slot.is_some_and(|s| s.is_on_page(packed.page)));
                    self.drop_outline_slots_on(packed.page);
                    self.host_slots.retain(|_, slot| !slot.is_some_and(|s| s.is_on_page(packed.page)));
                    self.shape_cache.retain(|_, kept| kept.emoji_pages & bit == 0);
                } else {
                    self.slots.retain(|_, slot| !slot.is_some_and(|s| s.is_on_page(packed.page)));
                    self.shape_cache.retain(|_, kept| kept.letter_pages & bit == 0);
                }
            }
        }
        (packed.page, packed.x, packed.y)
    }

    /// Rasterizes every glyph of `chars` at `font_size`.
    ///
    /// Needed so that the first frame that shows them rasterizes nothing:
    /// a host calls it at start with the letters its first screen shows.
    pub fn warm(&mut self, chars: &str, font_size: Px, font: Option<&str>) {
        let _ = self.shape(chars, TextPx::one_line(font_size), None, font, Px::ZERO, Px::ZERO, Px::ZERO, 0);
    }
}

/// `gogo-ui`'s `TextMeasure` answered by a `TextEngine`: epx in, epx out,
/// device pixels inside.
///
/// Needed because the layout works in epx and knows no font: it asks a
/// `TextMeasure` how big a label is, and this one converts to the device
/// pixels the engine shapes in, and back.
pub struct EpxMeasure<'a> {
    pub engine: &'a RefCell<TextEngine>,
    pub px_per_epx: PxPerEpx,
    /// The page's default font key (the `theme { font = … }` line).
    pub font: Option<String>,
    /// A picture's size by `ImageKey` for `aspect=natural`; `None` = no
    /// readable header (a host picture, or a bad file).
    pub images: &'a [Option<WholeSizePx>],
}

impl EpxMeasure<'_> {
    /// Shapes `shown` as a renderer draws it (`text_shape_box`), from the
    /// text box's top left, and hands `read` its run rects in pixels.
    ///
    /// Needed by a hit's places and a layout's boxes: each reads where a
    /// Label's words fell. A renderer that drew the text already left its
    /// shaping kept, and the engine's scratch lists keep their room.
    fn shape_shown(&self, shown: ShownRich<'_>, read: impl FnOnce(&[RunRect])) {
        let mut e = self.engine.borrow_mut();
        let drawn: DrawnRich<'_> = self.drawn(&mut e, shown);
        let mut glyphs: Vec<GlyphQuad> = std::mem::take(&mut e.place_glyphs);
        let mut rects: Vec<RunRect> = std::mem::take(&mut e.place_rects);
        glyphs.clear();
        rects.clear();
        e.shape_rich_into(drawn.rich, drawn.max_w, drawn.x, drawn.top, drawn.box_w, drawn.halign, &mut glyphs, &mut rects);
        read(&rects);
        e.place_glyphs = glyphs;
        e.place_rects = rects;
    }

    /// How a renderer draws `shown` (`text_shape_box`), in device pixels.
    ///
    /// Needed so a hit's places, a layout's boxes and a selection's letters
    /// all read the text where it is drawn.
    fn drawn<'s>(&'s self, e: &mut TextEngine, shown: ShownRich<'s>) -> DrawnRich<'s> {
        let rich: RichInLabel<'s> = RichInLabel { rich: shown.rich, size: TextPx::from_epx(shown.font_size, self.px_per_epx), font: shown.font.or(self.font.as_deref()), px_per_epx: self.px_per_epx, scale: shown.rich.zoom() };
        let scale: f32 = self.px_per_epx.0;
        let (x, y, w, h): (f32, f32, f32, f32) = (shown.rect.x.0 * scale, shown.rect.y.0 * scale, shown.rect.w.0 * scale, shown.rect.h.0 * scale);
        let (max_w, box_w, halign): (Option<Px>, Px, u8) = text_shape_box(Px(w), shown.is_wrapped, shown.halign);
        let text_h: f32 = e.measure_rich(rich, max_w).h.0;
        let top: f32 = match shown.valign {
            TextAlign::Start => y,
            TextAlign::Center => y + (h - text_h) / 2.0,
            TextAlign::End => y + h - text_h,
        };
        DrawnRich { rich, max_w, box_w, halign, x: Px(x), top: Px(top) }
    }
}

/// How a renderer draws a rich text (`EpxMeasure::drawn`), in device
/// pixels: the width its lines break at, the box they align in, and the
/// top left of its first line.
struct DrawnRich<'s> {
    rich: RichInLabel<'s>,
    max_w: Option<Px>,
    box_w: Px,
    halign: u8,
    x: Px,
    top: Px,
}

impl TextMeasure for EpxMeasure<'_> {
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        let mut e = self.engine.borrow_mut();
        // `TextPx::from_epx` is how a renderer sizes the label when it
        // draws it, so the label is measured at the size it is drawn at.
        let size: SizePx = e.measure(text, TextPx::from_epx(font_size, self.px_per_epx), max_width.map(|w| w * self.px_per_epx), font.or(self.font.as_deref()));
        size / self.px_per_epx
    }

    fn measure_spaced(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>, letter_spacing: Epx) -> SizeEpx {
        let mut e = self.engine.borrow_mut();
        // As a renderer sizes a label with `letter_spacing=` when it
        // draws it.
        let size: SizePx = e.measure(text, TextPx::from_epx(font_size, self.px_per_epx).spaced(letter_spacing * self.px_per_epx), max_width.map(|w| w * self.px_per_epx), font.or(self.font.as_deref()));
        size / self.px_per_epx
    }

    fn narrowest_wrap(&self, text: &str, font_size: Epx, font: Option<&str>) -> Epx {
        let mut e = self.engine.borrow_mut();
        e.narrowest_wrap(text, TextPx::from_epx(font_size, self.px_per_epx), font.or(self.font.as_deref())) / self.px_per_epx
    }

    fn first_baseline(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> Epx {
        let mut e = self.engine.borrow_mut();
        e.first_baseline(text, TextPx::from_epx(font_size, self.px_per_epx), max_width.map(|w| w * self.px_per_epx), font.or(self.font.as_deref())) / self.px_per_epx
    }

    fn first_baseline_rich(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> Epx {
        let mut e = self.engine.borrow_mut();
        let in_label: RichInLabel<'_> = RichInLabel { rich, size: TextPx::from_epx(font_size, self.px_per_epx), font: font.or(self.font.as_deref()), px_per_epx: self.px_per_epx, scale: rich.zoom() };
        e.first_baseline_rich(in_label, max_width.map(|w| w * self.px_per_epx)) / self.px_per_epx
    }

    fn measure_rich(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        let mut e = self.engine.borrow_mut();
        let in_label: RichInLabel<'_> = RichInLabel { rich, size: TextPx::from_epx(font_size, self.px_per_epx), font: font.or(self.font.as_deref()), px_per_epx: self.px_per_epx, scale: rich.zoom() };
        e.measure_rich(in_label, max_width.map(|w| w * self.px_per_epx)) / self.px_per_epx
    }

    /// Shapes the text as a renderer draws it (`shape_shown`), and hands
    /// out the places of its runs.
    fn rich_places(&self, shown: ShownRich<'_>, places: &mut Vec<(FormatId, RectEpx)>) {
        let scale: f32 = self.px_per_epx.0;
        self.shape_shown(shown, |rects| {
            // Lines tile: a line's places reach halfway to the line above
            // and the line below, so a mouse between two lines of one link
            // still finds it. Place rects come line by line, in order.
            let is_place = |rect: &&RunRect| rect.kind == RunRectKind::Place;
            for (index, rect) in rects.iter().enumerate().filter(|(_, rect)| rect.kind == RunRectKind::Place) {
                let above: Option<&RunRect> = rects[..index].iter().rev().filter(is_place).find(|other| other.line != rect.line);
                let below: Option<&RunRect> = rects[index + 1..].iter().filter(is_place).find(|other| other.line != rect.line);
                let top: f32 = above.map_or(rect.y.0, |above| (above.y.0 + above.h.0 + rect.y.0) / 2.0);
                let bottom: f32 = below.map_or(rect.y.0 + rect.h.0, |below| (rect.y.0 + rect.h.0 + below.y.0) / 2.0);
                places.push((rect.format, RectEpx::new(rect.x.0 / scale, top / scale, rect.w.0 / scale, (bottom - top) / scale)));
            }
        });
    }

    /// Shapes the text as a renderer draws it (`shape_shown`), and hands
    /// out where its boxes sit.
    fn rich_boxes(&self, shown: ShownRich<'_>, boxes: &mut Vec<(gogo_ui::NodeId, RectEpx)>) {
        let scale: f32 = self.px_per_epx.0;
        self.shape_shown(shown, |rects| {
            for rect in rects {
                if let RunRectKind::LineBox(index) = rect.kind
                    && let Some(line_box) = shown.rich.boxes().get(index as usize)
                    && line_box.is_node()
                {
                    boxes.push((line_box.node, RectEpx::new(rect.x.0 / scale, rect.y.0 / scale, rect.w.0 / scale, rect.h.0 / scale)));
                }
            }
        });
    }

    fn on_pixel(&self, at: Epx) -> Epx {
        Epx((at * self.px_per_epx).0.round() / self.px_per_epx.0)
    }

    /// Asks the engine where `at` is in the text as a renderer draws it
    /// (`drawn`).
    fn rich_index_at(&self, shown: ShownRich<'_>, at: PointEpx) -> usize {
        let mut e = self.engine.borrow_mut();
        let drawn: DrawnRich<'_> = self.drawn(&mut e, shown);
        let scale: f32 = self.px_per_epx.0;
        e.rich_index_at(drawn.rich, drawn.max_w, drawn.box_w, drawn.halign, Px(at.x.0 * scale - drawn.x.0), Px(at.y.0 * scale - drawn.top.0))
    }

    fn caret_places(&self, text: &str, font_size: Epx, width: Epx, font: Option<&str>, places: &mut gogo_ui::field::CaretPlaces) {
        let mut e = self.engine.borrow_mut();
        e.caret_places(text, TextPx::from_epx(font_size, self.px_per_epx), width * self.px_per_epx, font.or(self.font.as_deref()), self.px_per_epx, places);
    }

    /// As `rich_index_at`, for the word at `at`.
    fn rich_word_at(&self, shown: ShownRich<'_>, at: PointEpx) -> std::ops::Range<usize> {
        let mut e = self.engine.borrow_mut();
        let drawn: DrawnRich<'_> = self.drawn(&mut e, shown);
        let scale: f32 = self.px_per_epx.0;
        e.rich_word_at(drawn.rich, drawn.max_w, drawn.box_w, drawn.halign, Px(at.x.0 * scale - drawn.x.0), Px(at.y.0 * scale - drawn.top.0))
    }

    /// As `rich_index_at`, for the rectangles of `ranges`.
    fn rich_range_rects(&self, shown: ShownRich<'_>, ranges: &[std::ops::Range<usize>], rects: &mut Vec<RectEpx>) {
        let mut e = self.engine.borrow_mut();
        let drawn: DrawnRich<'_> = self.drawn(&mut e, shown);
        let scale: f32 = self.px_per_epx.0;
        let (left, top): (f32, f32) = (drawn.x.0, drawn.top.0);
        e.rich_range_rects(drawn.rich, drawn.max_w, drawn.box_w, drawn.halign, ranges, |x, y, w, h| rects.push(RectEpx::new((left + x.0) / scale, (top + y.0) / scale, w.0 / scale, h.0 / scale)));
    }

    fn narrowest_wrap_rich(&self, rich: RichStr<'_>, font_size: Epx, font: Option<&str>) -> Epx {
        let mut e = self.engine.borrow_mut();
        let in_label: RichInLabel<'_> = RichInLabel { rich, size: TextPx::from_epx(font_size, self.px_per_epx), font: font.or(self.font.as_deref()), px_per_epx: self.px_per_epx, scale: rich.zoom() };
        e.narrowest_wrap_rich(in_label) / self.px_per_epx
    }

    fn image_size(&self, key: ImageKey) -> Option<SizePx> {
        self.images.get(key.index()).copied().flatten().map(WholeSizePx::to_size_px)
    }

    /// Everything that changes an answer without the page changing: the
    /// epx, the default font, and the image sizes (a picture code
    /// uploads later lands a size a `natural` aspect lays out by). The
    /// fonts themselves are fixed at `TextEngine::new`. A hash, so the
    /// retained layout compares one number per frame.
    fn identity(&self) -> u64 {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        self.px_per_epx.0.to_bits().hash(&mut h);
        self.font.hash(&mut h);
        self.images.hash(&mut h);
        h.finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `TextPx::from_epx` keeps the font size's fraction, cut down to a
    /// quarter pixel, and rounds the 1 epx line gap to a whole pixel;
    /// neither goes under 1.
    #[test]
    fn a_text_keeps_its_size_to_a_quarter_pixel() {
        let rows: [(f32, f32, f32, f32); 14] = [
            // font size in epx, device pixels per epx -> font px, gap px
            (16.0, 1.0, 16.0, 1.0),
            (16.0, 1.25, 20.0, 1.0),
            (16.0, 1.5, 24.0, 2.0),
            (16.0, 2.0, 32.0, 2.0),
            (16.0, 2.625, 42.0, 3.0),
            (16.0, 3.0, 48.0, 3.0),
            (13.0, 1.25, 16.25, 1.0),
            (11.0, 1.25, 13.75, 1.0),
            (13.0, 1.5, 19.5, 2.0),
            (13.0, 1.75, 22.75, 2.0),
            (14.0, 2.625, 36.75, 3.0),
            // Cut down: 34.125 and 15.49.
            (13.0, 2.625, 34.0, 3.0),
            (15.49, 1.0, 15.25, 1.0),
            (0.2, 0.25, 1.0, 1.0),
        ];
        for (font_size_epx, epx, font_px, gap_px) in rows {
            assert_eq!(TextPx::from_epx(Epx(font_size_epx), PxPerEpx(epx)), TextPx { font_size: Px(font_px), line_gap: Px(gap_px), letter_spacing: Px::ZERO }, "{font_size_epx} epx at {epx} device pixels per epx");
        }
    }

    /// A block of lines is that many font heights with a gap between
    /// each two: none above the first line, none below the last.
    #[test]
    fn a_block_has_a_gap_between_lines_only() {
        let m: FaceMetrics = FaceMetrics::FALLBACK;
        // 24 px of Roboto's metrics: 23 up, 6 down.
        assert_eq!(m.font_height(Px(24.0)), Px(29.0));
        let one: TextPx = TextPx { font_size: Px(24.0), line_gap: Px(1.0), letter_spacing: Px::ZERO };
        let three: TextPx = TextPx { font_size: Px(24.0), line_gap: Px(3.0), letter_spacing: Px::ZERO };
        assert_eq!((m.block_height(one, 1.0), m.block_height(three, 1.0)), (Px(29.0), Px(29.0)), "one line: no gap");
        assert_eq!((m.block_height(one, 3.0), m.block_height(three, 3.0)), (Px(89.0), Px(93.0)), "three lines: two gaps");
        assert_eq!((m.line_height(one), m.line_height(three)), (Px(30.0), Px(32.0)), "the pitch from one line to the next");
        assert_eq!(m.block_height(one, 0.0), Px(29.0), "an empty label is one line tall");
    }
}
