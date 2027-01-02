//! `TextEngine`'s fonts, line layout and letter drawing: `parley` lays a
//! text out, `fontique` finds its fonts, `swash` draws its letters.
//!
//! A line's baseline and a letter's quarter-pixel place are this file's
//! own arithmetic, not `parley`'s. Needed so a text keeps its pixels:
//! the rules are the ones of `cosmic-text` 0.19, the library the engine
//! was on before, and an app's pictures made then still match.
//!
//! A letter the text's own face lacks is looked up in four places, in
//! order: the engine's default face, the files of
//! `add_fallback_font_file`, the OS's own fallback for the letter's
//! script (`fontique`'s, where it has one), and the families
//! `load_system_fonts` read (`ParleyParts::device_families`).

use std::borrow::Cow;
use std::collections::HashMap;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use parley::fontique::{Blob, Collection, CollectionOptions, FamilyId, FamilyInfo, FontInfo, FontInfoOverride, FontStyle, FontWeight, FontWidth, Language, SourceCache};
use icu_properties::props::BidiClass;
use icu_properties::CodePointMapData;
use parley::editing::{Cursor, Selection};
use parley::{Alignment, AlignmentOptions, BaseDirection, Brush, BreakReason, FontContext, FontData, FontFamily, FontFamilyName, Glyph, InlineBox, Layout, LayoutContext, Line, LineHeight, OverflowWrap, PositionedLayoutItem, Run, StyleProperty, TextStyle, VerticalAlign};
use swash::scale::image::{Content, Image};
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::{Angle, Format, Transform, Vector};
use swash::FontRef;

use gogo_ui::field::{CaretPlace, CaretPlaces};
use gogo_ui::{Epx, PxPerEpx};
use gogo_ui::{FontKey, FormatId, Px, RichStr, SizePx};

use gogo_ui::font_style::BOLD_SUFFIX;

use super::{page_bit, split_style, straight_from_premultiplied, Atlas, FaceMetrics, GlyphQuad, HashKeyed, KeptMeasure, KeptShape, Slot, TextEngine, TextPx, TextWork, ATLAS_GLYPH_MAX_PX, ATLAS_PAGE_SIDE, BOLD_GROW_PER_PX, CACHE_CAP, COLOR_ATLAS_PAGE_SIDE, CUT_TEXTS_KEPT, GROUPS_FROM_BYTES, LAYOUTS_KEPT, FIRST_BASELINE_KEY, LAYOUT_KEPT_FROM_BYTES, LAYOUT_TEXT_BYTES_KEPT, NARROWEST_WRAP_KEY, SHORT_TEXT_GLYPHS_AT_START, SHORT_TEXT_GLYPHS_KEPT};
use super::{key_with, width_bits, RichInLabel, RunRect, RunRectKind};

/// What a laid-out run's style carries as `parley`'s brush: the place of
/// its format in a rich text's table (`gogo_ui::FormatId`), 0 for a plain
/// text's.
///
/// Needed so a glyph knows its run's format when its line is made, with no
/// search of the runs by the glyph's bytes.
pub(crate) type RunFormat = u16;

/// A brush the engine lays a text out with, read as the format of a
/// glyph's run: none (`()`) for a plain text, a `RunFormat` for a rich
/// one.
///
/// Needed so one `place_line` places the lines of both lay-outs
/// (`KeptParley`).
pub(crate) trait RunBrush: Brush {
    /// Whether the lay-out is a rich text's. A plain text's places skip
    /// what only a rich text reads (a run's format, a line's baseline, the
    /// lines' height), so a plain label pays nothing for rich text.
    const IS_RICH: bool;

    fn format(&self) -> RunFormat;
}

impl RunBrush for () {
    const IS_RICH: bool = false;

    fn format(&self) -> RunFormat {
        0
    }
}

impl RunBrush for RunFormat {
    const IS_RICH: bool = true;

    fn format(&self) -> RunFormat {
        *self
    }
}

/// `parley`'s lay-out of a kept text: a plain text's, whose runs carry no
/// format, or a rich text's, whose runs carry theirs (`RunFormat`).
///
/// Needed as two because a format in every run made every plain lay-out
/// about 2 % slower (1 MB in groups: 222 to 227 ms on a PC): a plain text
/// pays nothing for rich text.
#[derive(Clone)]
pub(crate) enum KeptParley {
    Plain(Layout<()>),
    Rich(Layout<RunFormat>),
}

impl KeptParley {
    /// How many lines, as they are broken now.
    fn len(&self) -> usize {
        match self {
            KeptParley::Plain(layout) => layout.len(),
            KeptParley::Rich(layout) => layout.len(),
        }
    }

    /// Its lines' heights added up.
    fn height(&self) -> f32 {
        match self {
            KeptParley::Plain(layout) => layout.height(),
            KeptParley::Rich(layout) => layout.height(),
        }
    }

    fn break_all_lines(&mut self, width: Option<f32>) {
        match self {
            KeptParley::Plain(layout) => layout.break_all_lines(width),
            KeptParley::Rich(layout) => layout.break_all_lines(width),
        }
    }

    /// Where its lines are broken now; `at` is the width they were
    /// broken at.
    fn breaks(&self, at: Option<Px>) -> Breaks {
        match self {
            KeptParley::Plain(layout) => Breaks::of(layout, at),
            KeptParley::Rich(layout) => Breaks::of(layout, at),
        }
    }

    /// The narrowest width it folds to (`TextEngine::narrowest_wrap`).
    fn narrowest(&self) -> f32 {
        match self {
            KeptParley::Plain(layout) => layout.calculate_content_widths().min,
            KeptParley::Rich(layout) => layout.calculate_content_widths().min,
        }
    }

    /// The place of its line `index`, the line's glyphs appended to
    /// `glyphs` (`place_line`); `None` past its last line.
    fn place_line(&self, index: usize, fonts: &mut RunFonts, glyphs: &mut Vec<GlyphPlace>) -> Option<LinePlace> {
        match self {
            KeptParley::Plain(layout) => layout.get(index).map(|line| place_line(&line, layout.is_rtl(), fonts, glyphs)),
            KeptParley::Rich(layout) => layout.get(index).map(|line| place_line(&line, layout.is_rtl(), fonts, glyphs)),
        }
    }
}

/// Names one font: a font file's bytes as the engine holds them, and the
/// font's number in that file (0 unless the file is a collection).
///
/// Needed to tell whether a glyph came from the text's own face
/// (`ParleyParts::is_settled`), and to key what is kept per font.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct FaceId {
    /// `Blob::id` of the file's bytes.
    blob: u64,
    index: u32,
}

impl FaceId {
    fn of(font: &FontData) -> FaceId {
        FaceId { blob: font.data.id(), index: font.index }
    }
}

/// A font a key names: the family and weight a layout asks `fontique`
/// for, and its vertical metrics.
#[derive(Clone, Debug)]
pub(crate) struct Face {
    /// A glyph the shaper took from another font carries another id
    /// (`ParleyParts::is_settled`).
    id: FaceId,
    family: String,
    weight: f32,
    /// The weight a bold text in this face is laid out at: the file's
    /// own bold (`own_bold_weight`). `None`: the file has none, and a
    /// bold text's letters are the regular ones, drawn thicker.
    bold_weight: Option<f32>,
    /// Whether the file slants its own letters (`has_own_italic`).
    /// False: an italic text's letters are the upright ones, skewed.
    has_own_italic: bool,
    pub(crate) metrics: FaceMetrics,
    /// How wide a space is, in ems: what a tab's width is counted in
    /// (`tab_rooms`).
    space_ems: f32,
}

impl Face {
    /// Which of a bold and an italic asked of a text in this face the
    /// face's file has of its own: (bold, italic).
    ///
    /// Needed because such a style moves letters: a file's own bold is
    /// wider than its regular, so a text in it is laid out in it and
    /// kept by it (`laid_key`). A drawn style moves none.
    fn own_style(&self, is_bold: bool, is_italic: bool) -> (bool, bool) {
        (is_bold && self.bold_weight.is_some(), is_italic && self.has_own_italic)
    }

    /// Whether the face's file has a bold of its own (`bold_weight`).
    pub(crate) fn has_own_bold(&self) -> bool {
        self.bold_weight.is_some()
    }

    /// Whether the face's file slants its own letters.
    pub(crate) fn has_own_italic(&self) -> bool {
        self.has_own_italic
    }

    /// The weight a text in this face is laid out at.
    fn weight_for(&self, is_own_bold: bool) -> f32 {
        if is_own_bold { self.bold_weight.unwrap_or(self.weight) } else { self.weight }
    }
}

/// A face, which of the styles a text asks of it are the file's own
/// (`Face::own_style`), and the room after each letter: what one
/// lay-out is made in.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LaidFace<'f> {
    face: Option<&'f Face>,
    is_own_bold: bool,
    is_own_italic: bool,
    /// The look whose line ends the text takes (`lines_key`); `None` for a
    /// text that ends its own lines, and for a look that is laid out as this
    /// one is.
    lines: Option<LinesLook<'f>>,
    /// The room added after each letter, in device pixels
    /// (`TextPx::letter_spacing`). Zero: the font's own.
    letter_spacing: f32,
}

/// The look whose line ends a text takes: a face, the text's own or another
/// file of its font family, and which styles of it are the file's own.
#[derive(Clone, Copy, Debug)]
struct LinesLook<'f> {
    face: &'f Face,
    is_own_bold: bool,
    is_own_italic: bool,
}

impl<'f> LaidFace<'f> {
    /// The same text in the look `lines`, which ends its own lines.
    fn in_lines_look(self, lines: LinesLook<'f>) -> LaidFace<'f> {
        LaidFace { face: Some(lines.face), is_own_bold: lines.is_own_bold, is_own_italic: lines.is_own_italic, lines: None, ..self }
    }

    /// `face` with no style asked of it.
    #[cfg(test)]
    fn plain(face: Option<&'f Face>) -> LaidFace<'f> {
        LaidFace { face, is_own_bold: false, is_own_italic: false, lines: None, letter_spacing: 0.0 }
    }

    /// The face the laid key `laid_key` names (`laid_key`) in `faces`,
    /// else `default`, with the styles the key keeps.
    fn of(faces: &'f HashMap<String, Face>, default: &'f Option<Face>, laid_key: Option<&str>) -> LaidFace<'f> {
        let (face_key, is_bold, is_italic): (Option<&str>, bool, bool) = laid_key.map_or((None, false, false), |key| {
            let (face_key, is_bold, is_italic) = split_style(key);
            (Some(face_key), is_bold, is_italic)
        });
        let (face, lines): (Option<&Face>, Option<KeyLines<'f>>) = face_and_lines(faces, default, face_key);
        let (is_own_bold, is_own_italic): (bool, bool) = face.map_or((false, false), |face| face.own_style(is_bold, is_italic));
        // The look as the file lays it out; none when that is how it
        // lays this one out (a drawn bold moves no letter).
        let lines: Option<LinesLook<'f>> = lines.and_then(|lines| {
            let (own, lines_face): (&Face, &Face) = (face?, lines.face?);
            let look: (bool, bool) = lines_face.own_style(lines.is_bold, lines.is_italic);
            ((lines_face.id, look) != (own.id, (is_own_bold, is_own_italic))).then_some(LinesLook { face: lines_face, is_own_bold: look.0, is_own_italic: look.1 })
        });
        LaidFace { face, is_own_bold, is_own_italic, lines, letter_spacing: 0.0 }
    }
}

/// Which look of a rich text one lay-out is made in
/// (`ParleyParts::build_rich`).
#[derive(Clone, Copy)]
enum RichRooms<'a> {
    /// As it shows; laid out twice when some of its words keep another
    /// look's room (`build_rich_with_rooms`).
    Ask,
    /// Every part in the look whose room it keeps: the look the text's
    /// lines are taken from.
    LinesLook,
    /// As it shows, each of these rooms after its letter.
    Gaps(&'a [RoomGap]),
}

/// Room put after a space: what a word keeps past its own letters, after
/// the space that follows it (`ParleyParts::fill_room_gaps`), and what a
/// tab is wider than a space (`with_tab_rooms`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct RoomGap {
    /// The byte of that space, or of the tab, in the rich text's letters.
    at: usize,
    /// How many bytes the space is.
    letter_bytes: usize,
    /// The room, in device pixels. A word's is what it is wider by in the
    /// look whose room it keeps: less than 0 for one that is narrower
    /// there.
    room: f32,
}

/// A lines ending is no shorter than this (`LINES_SUFFIXES`): a face key
/// shorter than it has none, and is not searched for one.
const LINES_ENDING_BYTES_AT_LEAST: usize = 11;

/// The look whose line ends a text takes, as its key says: the face, and the
/// style asked of it.
#[derive(Clone, Copy, Debug)]
struct KeyLines<'f> {
    face: Option<&'f Face>,
    is_bold: bool,
    is_italic: bool,
}

/// The face `face_key` names in `faces`, else `default`, and the look
/// whose line ends a text in it takes (`lines_key`), as the key spells
/// it. `face_key`: a font key with its style off (`split_style`).
///
/// Needed as the one place a face is looked up by key: a key with a
/// lines ending names no face until the ending is off. A key that names
/// a face is looked up once, as before.
fn face_and_lines<'f>(faces: &'f HashMap<String, Face>, default: &'f Option<Face>, face_key: Option<&str>) -> (Option<&'f Face>, Option<KeyLines<'f>>) {
    let Some(key) = face_key else { return (default.as_ref(), None) };
    match faces.get(key) {
        Some(face) => (Some(face), None),
        None if key.len() >= LINES_ENDING_BYTES_AT_LEAST => face_past_lines(faces, default, key),
        None => (default.as_ref(), None),
    }
}

/// `face_and_lines` for a key that names no face as it is: the face it
/// names with its lines ending off.
#[cold]
#[inline(never)]
fn face_past_lines<'f>(faces: &'f HashMap<String, Face>, default: &'f Option<Face>, key: &str) -> (Option<&'f Face>, Option<KeyLines<'f>>) {
    let (face_key, lines): (&str, Option<gogo_ui::font_style::LinesOf<'_>>) = gogo_ui::font_style::split_lines(key);
    let face = |key: &str| -> Option<&'f Face> { faces.get(key).or(default.as_ref()) };
    (face(face_key), lines.map(|lines| KeyLines { face: face(lines.face), is_bold: lines.is_bold, is_italic: lines.is_italic }))
}

/// How the letters of a text, or of one format of a rich text, get
/// their bold and their italic when they are drawn.
///
/// Needed because a style is one of two things. Drawn: the engine
/// thickens or skews every letter. The face's own: the lay-out asked
/// the file for it, and only a letter that came from another font, one
/// with no bold or italic of its own, is thickened or skewed
/// (`RunFont::is_emboldened`).
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LetterStyle {
    is_bold_drawn: bool,
    is_italic_drawn: bool,
    is_bold_own: bool,
    is_italic_own: bool,
}

impl LetterStyle {
    /// The style of letters asked to be bold and italic in `face`.
    fn of(face: Option<&Face>, is_bold: bool, is_italic: bool) -> LetterStyle {
        let (is_bold_own, is_italic_own): (bool, bool) = face.map_or((false, false), |face| face.own_style(is_bold, is_italic));
        LetterStyle { is_bold_drawn: is_bold && !is_bold_own, is_italic_drawn: is_italic && !is_italic_own, is_bold_own, is_italic_own }
    }

    /// Whether a glyph of `font` is thickened when drawn.
    #[inline]
    fn thickens(self, font: &RunFont) -> bool {
        self.is_bold_drawn | (self.is_bold_own & font.is_emboldened)
    }

    /// Whether a glyph of `font` is skewed when drawn.
    #[inline]
    fn skews(self, font: &RunFont) -> bool {
        self.is_italic_drawn | (self.is_italic_own & font.is_skewed)
    }
}

/// Names one raster of a glyph: the same glyph at another size, quarter
/// pixel or slant is another raster.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) struct GlyphKey {
    face: FaceId,
    glyph: u16,
    pub(crate) font_size_bits: u32,
    /// Which quarter of a pixel the glyph starts at: 0 to 3.
    x_quarter: u8,
    /// Skewed 14 degrees: the `#italic` of a font key.
    is_italic: bool,
    /// A hash of the font's variation coordinates (a variable font drawn
    /// at two weights is two rasters); 0 for a font with none.
    coords: u64,
}

/// What `swash` needs to draw from a font, kept so every glyph of the
/// font is drawn under one `swash` key.
///
/// Needed because `swash` keeps a font's hinting state by that key: a
/// font opened anew for every glyph gets a new key each time, and its
/// hinting program runs again for each glyph.
#[derive(Clone, Copy, Debug)]
struct SwashFace {
    /// Where the font starts in its file.
    offset: u32,
    key: swash::CacheKey,
    /// The font has color palettes or color bitmap strikes: an emoji
    /// font.
    is_color: bool,
}

/// The lay-out of a long text (`LAYOUT_KEPT_FROM_BYTES`), or of one of
/// its groups (`GROUPS_FROM_BYTES`), as the engine keeps it: `parley`'s
/// glyphs of the text in one size and font, and its lines as they were
/// last broken.
///
/// Needed so a long text is laid out once. Its measure at any width,
/// the width of its longest word and its glyph quads all read this one
/// lay-out; a measure or a draw at a width that breaks its lines
/// otherwise breaks them again, which turns no letter into a glyph.
pub(crate) struct KeptLayout {
    layout: KeptParley,
    /// Where its lines are broken now.
    breaks: Breaks,
    /// See `ParleyParts::is_settled`.
    pub(crate) is_settled: bool,
    /// The text's length (`LAYOUT_TEXT_BYTES_KEPT`).
    text_bytes: usize,
    /// `TextEngine::frame` when a text last laid it out, read it, or was
    /// drawn from quads made of it (`TextEngine::note_drawn`): the ones
    /// used longest ago are dropped first (`make_room_for`).
    used_in_frame: u64,
}

impl KeptLayout {
    pub(crate) fn text_bytes(&self) -> usize {
        self.text_bytes
    }
}

/// How far, in device pixels, a width must reach past a kept lay-out's
/// widest line for that line to count as fitting it
/// (`Breaks::answers`).
///
/// Needed because `parley` adds up a line's letters in its own order
/// when it breaks lines: a line as wide as the width to the last digit
/// may not fit there.
const FIT_SLACK_PX: f32 = 0.01;

/// Where a laid-out text's lines were broken: enough to tell whether
/// another width breaks them the same way (`answers`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct Breaks {
    /// The width they were broken at; `None`: at the text's own line
    /// ends alone.
    at: Option<Px>,
    /// The widest line, as a label counts it (`line_width`).
    widest: f32,
    /// Whether a line ends where the width ended it, not at a line end
    /// of the text.
    is_any_wrapped: bool,
}

impl Breaks {
    /// Where the lines of `layout` are broken; `at` is the width they
    /// were broken at.
    fn of<B: Brush>(layout: &Layout<B>, at: Option<Px>) -> Breaks {
        let mut breaks: Breaks = Breaks { at, widest: 0.0, is_any_wrapped: false };
        for line in layout.lines() {
            breaks.note_line(&line);
        }
        breaks
    }

    fn note_line<B: Brush>(&mut self, line: &Line<'_, B>) {
        self.widest = self.widest.max(line_width(line));
        self.is_any_wrapped |= matches!(line.break_reason(), BreakReason::Regular | BreakReason::Emergency);
    }

    /// Whether lines broken at `width` are these lines.
    ///
    /// Needed so the layout's measure of a label, at the room the label
    /// has, and the renderer's, at its box a hair narrower, read one
    /// lay-out: a short text is not laid out twice, and a long text's
    /// lines are not broken twice.
    ///
    /// `parley` fills a line word by word, and a space at a line's end
    /// need not fit. So at a width from the widest line up to `at`, every
    /// line still fits and no word more fits on a line than at `at`. A
    /// wider width breaks them the same when no line was ended by the
    /// width.
    fn answers(&self, width: Option<Px>) -> bool {
        // Bits, so a width that is no number equals itself.
        if width.map(|width| width.0.to_bits()) == self.at.map(|at| at.0.to_bits()) {
            return true;
        }
        let is_every_line_fitting: bool = width.is_none_or(|width| self.widest + FIT_SLACK_PX <= width.0);
        let is_no_wider: bool = match (width, self.at) {
            (_, None) => true,
            (None, Some(_)) => false,
            (Some(width), Some(at)) => width.0 <= at.0,
        };
        is_every_line_fitting && (is_no_wider || !self.is_any_wrapped)
    }
}

/// A font a laid-out glyph is of, as the engine keeps it to draw the
/// glyph: the font, its variation coordinates, and what `swash` draws
/// it with.
///
/// Needed so a kept glyph names its font by a number
/// (`GlyphPlace::font`), and a run's font is read once, not at each of
/// its glyphs.
pub(crate) struct RunFont {
    font: FontData,
    face: FaceId,
    /// The bits of its variation coordinates; empty for a font with none.
    coords: Vec<i16>,
    /// A hash of `coords` (`GlyphKey::coords`); 0 for a font with none.
    coords_hash: u64,
    /// The lay-out asked for a weight this font has no letters of: a
    /// bold text's letter that came from a font with no bold. Read only
    /// for a text whose bold is its face's own (`LetterStyle`).
    is_emboldened: bool,
    /// As `is_emboldened`, for an italic the font has no letters of.
    is_skewed: bool,
    /// `None` for bytes that are no font.
    swash: Option<SwashFace>,
}

/// The fonts of the glyphs the engine placed, each once (`RunFont`).
///
/// A font is found by a search of the list: an app's texts use a few
/// fonts, and a list needs no map, which would be two allocations more
/// at a program's first text.
///
/// WARNING: a page that shows hundreds of fonts (a picker of the
/// device's fonts) searches hundreds at each text's first lay-out.
#[derive(Default)]
pub(crate) struct RunFonts {
    fonts: Vec<RunFont>,
    /// The number `number_of` answered last: a text's runs are mostly of
    /// one font, which is then found with no search.
    last: Option<u32>,
}

impl RunFonts {
    /// The number of `run`'s font: a new one the first time the font,
    /// with its coordinates and what the lay-out asked of it that it
    /// has not (`RunFont::is_emboldened`), is seen.
    fn number_of<B: Brush>(&mut self, run: &Run<'_, B>) -> u32 {
        let face: FaceId = FaceId::of(run.font());
        let coords_hash: u64 = if run.normalized_coords().is_empty() {
            0
        } else {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            for coord in run.normalized_coords() {
                coord.to_bits().hash(&mut h);
            }
            h.finish()
        };
        let synthesis = run.synthesis();
        let (is_emboldened, is_skewed): (bool, bool) = (synthesis.embolden(), synthesis.skew().is_some());
        let is_it = |font: &RunFont| font.face == face && font.coords_hash == coords_hash && font.is_emboldened == is_emboldened && font.is_skewed == is_skewed;
        if let Some(last) = self.last.filter(|last| is_it(&self.fonts[*last as usize])) {
            return last;
        }
        let number: u32 = match self.fonts.iter().position(is_it) {
            Some(number) => number as u32,
            None => {
                let swash: Option<SwashFace> = self.swash_face(run.font());
                // A glyph names its font in 16 bits (`GlyphPlace::font`).
                assert!(self.fonts.len() < u16::MAX as usize, "the engine draws with at most 65,535 fonts");
                self.fonts.push(RunFont { font: run.font().clone(), face, coords: run.normalized_coords().iter().map(|coord| coord.to_bits()).collect(), coords_hash, is_emboldened, is_skewed, swash });
                (self.fonts.len() - 1) as u32
            }
        };
        self.last = Some(number);
        number
    }

    /// The face of the font numbered `number`.
    fn face(&self, number: u32) -> FaceId {
        self.fonts[number as usize].face
    }

    /// Whether the font numbered `number` is an emoji font: one with
    /// color palettes or color bitmap strikes.
    fn is_color(&self, number: u32) -> bool {
        self.fonts[number as usize].swash.is_some_and(|face| face.is_color)
    }

    /// What `swash` draws `font` with: the same as for the font at other
    /// variation coordinates, else read from the file. `None` for bytes
    /// that are no font.
    ///
    /// Needed once per font because `swash` keeps a font's hinting state
    /// by its key: a font opened anew for every glyph gets a new key each
    /// time, and its hinting program runs again for each glyph.
    fn swash_face(&self, font: &FontData) -> Option<SwashFace> {
        let id: FaceId = FaceId::of(font);
        if let Some(known) = self.fonts.iter().find(|known| known.face == id) {
            return known.swash;
        }
        let font_ref: FontRef = FontRef::from_index(font.data.data(), font.index as usize)?;
        Some(SwashFace { offset: font_ref.offset, key: font_ref.key, is_color: font_ref.color_palettes().len() > 0 || font_ref.color_strikes().len() > 0 })
    }
}

/// One glyph of a laid-out line, as the engine keeps it to draw.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GlyphPlace {
    /// From the line's start, in device pixels.
    x: f32,
    /// From the line's baseline, down.
    y: f32,
    /// The first byte of the text the glyph stands for: an emoji painter
    /// is asked for that text. 0 for a glyph of a font that is not an
    /// emoji font.
    cluster_start: u32,
    /// How many bytes, up to 65,535; 0 for a glyph of a font that is not
    /// an emoji font.
    cluster_len: u16,
    id: u16,
    /// Its font in `RunFonts`.
    font: u16,
    /// Its run's format (`RunFormat`).
    format: RunFormat,
}

/// `GlyphPlace::font` of a box in a line, not a glyph (`gogo_ui::LineBox`):
/// its `id` is the box's number in its rich text's boxes, its `y` its
/// top from the baseline, its `cluster_start` the bits of its width as
/// placed (a picture's box is made smaller to the line's width).
///
/// Needed so a line's boxes come with its glyphs, in their order, with
/// no list of their own.
const BOX_FONT: u16 = u16::MAX;

impl GlyphPlace {
    /// Whether it is a box in the line, not a glyph (`BOX_FONT`).
    fn is_box(&self) -> bool {
        self.font == BOX_FONT
    }

    /// The bytes of the text the glyph stands for.
    fn cluster(&self) -> Range<usize> {
        self.cluster_start as usize..self.cluster_start as usize + self.cluster_len as usize
    }
}

/// One line of a laid-out text, as the engine keeps it to draw.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct LinePlace {
    /// Its width as a label counts it (`line_width`).
    width: f32,
    /// The ascent and the descent of its tallest font: its baseline
    /// sits between them.
    ascent: f32,
    descent: f32,
    /// Where `parley` put its baseline, down from the top of its lay-out:
    /// a rich text's lines are placed by it, each as tall as its runs
    /// need. A plain text's lines are placed by the engine's own rule
    /// (`TextEngine::make_line`), and their baseline is 0, never read.
    baseline: f32,
    /// Its glyphs: `glyph_count` of them from `first_glyph`.
    first_glyph: u32,
    glyph_count: u32,
}

impl LinePlace {
    /// Where the letters of this line, number `index` of a plain text whose
    /// lines are `pitch` apart, stand: whole pixels down from the text's top.
    ///
    /// Needed as the one rule for the draw (`TextEngine::make_line`) and for
    /// who asks where the letters are (`TextEngine::first_baseline`). The
    /// line's tallest font is centered in the line height (`cosmic-text`
    /// 0.19's place for it, see the top of this file). Half of the gap
    /// between lines sits above each line; `FaceMetrics::block_height`
    /// counts none above the first, so every line moves up by half a gap.
    #[inline]
    fn plain_baseline(&self, index: u32, pitch: f32, gap: Px) -> f32 {
        let top: f32 = index as f32 * pitch;
        let y: f32 = top + (pitch - (self.ascent + self.descent)) / 2.0 + self.ascent;
        (y - gap.0 / 2.0).round()
    }

    /// `plain_baseline` for a line of a rich text: where `parley` put it,
    /// each line as tall as its runs need, every run on one baseline.
    #[inline]
    fn rich_baseline(&self, gap: Px) -> f32 {
        (self.baseline - gap.0 / 2.0).round()
    }
}

/// A short text's lay-out as the engine keeps it
/// (`LAYOUT_KEPT_FROM_BYTES`): where its glyphs sit, line by line, in
/// two buffers all short texts share (`ParleyParts::short_lines`,
/// `ParleyParts::short_glyphs`).
///
/// Needed so a short text is laid out once for its measures and its
/// draw. A copy of `parley`'s layout would be about 20 allocations; the
/// places of a page's texts fill the shared buffers, which allocate
/// only as they grow.
///
/// Its lines cannot be broken again: a width that breaks them otherwise
/// (`Breaks::answers`) lays the text out again.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TextPlaces {
    breaks: Breaks,
    /// See `ParleyParts::is_settled`.
    pub(crate) is_settled: bool,
    /// The narrowest width the text folds to
    /// (`TextEngine::narrowest_wrap`), once a lay-out told it.
    narrowest: Option<f32>,
    /// Its lines' heights added up, as `parley` set them: a rich text's
    /// measure reads it. 0 for a plain text.
    height: f32,
    /// Its lines: `line_count` of them from `first_line` in
    /// `ParleyParts::short_lines`.
    first_line: u32,
    line_count: u32,
}

impl TextPlaces {
    /// Line `index` of the text, out of the shared `lines`.
    fn line(&self, index: u32, lines: &[LinePlace]) -> Option<LinePlace> {
        if index >= self.line_count {
            return None;
        }
        lines.get((self.first_line + index) as usize).copied()
    }
}

/// A text's lay-out as a caller reads it (`TextEngine::take_text`), its
/// lines broken as the caller asked. The caller hands it back with
/// `TextEngine::give_back`.
pub(crate) enum TakenText {
    /// A short text's places: a copy of what `TextEngine::short_texts`
    /// keeps.
    Places(TextPlaces),
    /// A long text's groups, whose lay-outs stay in
    /// `TextEngine::layouts`.
    Long(LongText),
}

impl TakenText {
    /// How many lines the text has, as its lines are broken now.
    pub(crate) fn line_count(&self) -> u32 {
        match self {
            TakenText::Places(places) => places.line_count,
            TakenText::Long(long) => long.line_count,
        }
    }

    /// See `ParleyParts::is_settled`.
    pub(crate) fn is_settled(&self) -> bool {
        match self {
            TakenText::Places(places) => places.is_settled,
            TakenText::Long(long) => long.is_settled,
        }
    }
}

/// A long text (`LAYOUT_KEPT_FROM_BYTES`) as a caller reads it
/// (`TextEngine::take_long`): its groups, each laid out and kept in
/// `TextEngine::layouts`, their lines broken as the caller asked.
///
/// Needed apart from the lay-outs because a group's lay-out serves every
/// text that has the group: where a group's lines start in this text is
/// this text's own, and holds while the caller reads it.
pub(crate) struct LongText {
    /// The text's `layout_key`.
    key: u64,
    groups: Groups,
    line_count: u32,
    /// Where the lines are broken, when `do_breaks_hold`.
    breaks: Breaks,
    /// `breaks` tells how every group's lines are broken: false after a
    /// `Lines::AsKept` call that found them broken at several widths, or
    /// broke none, and no caller reads it then.
    do_breaks_hold: bool,
    /// Every group is settled (`ParleyParts::is_settled`).
    is_settled: bool,
}

/// The groups of a long text of several (`GROUPS_FROM_BYTES`) as the
/// engine keeps them between calls (`TextEngine::text_groups`): the
/// text's cut, and what its last call found.
///
/// Needed so a call on a text whose groups no call changed since reads
/// what the last call found, with no walk of the groups: a text of 1 MB
/// has about 250, and a scroll that brings a line into view asks again.
pub(crate) struct KeptCut {
    groups: Vec<TextGroup>,
    /// `TextEngine::layouts_changes` when the last call ended, or
    /// `u64::MAX` when its `breaks` did not hold: while it is the count of
    /// now, the groups' first lines, `line_count`, `breaks` and
    /// `is_settled` hold.
    checked_at: u64,
    line_count: u32,
    breaks: Breaks,
    is_settled: bool,
    /// `TextEngine::frame` when a call on the text last ended, or the
    /// text was drawn from its kept quads (`TextEngine::note_drawn`): its
    /// groups' lay-outs take it when the engine makes room
    /// (`make_room_for`).
    used_in_frame: u64,
}

/// A long text's groups: one, kept inline, for a text under
/// `GROUPS_FROM_BYTES`.
///
/// Needed so a long text of one group costs no allocation.
enum Groups {
    One(TextGroup),
    Many(Vec<TextGroup>),
}

impl Groups {
    fn as_slice(&self) -> &[TextGroup] {
        match self {
            Groups::One(group) => std::slice::from_ref(group),
            Groups::Many(groups) => groups,
        }
    }

    fn as_mut_slice(&mut self) -> &mut [TextGroup] {
        match self {
            Groups::One(group) => std::slice::from_mut(group),
            Groups::Many(groups) => groups,
        }
    }
}

/// One group of a long text (`cut_into_groups`).
#[derive(Clone, Debug)]
pub(crate) struct TextGroup {
    /// The key of its lay-out in `TextEngine::layouts` (`groups_of`);
    /// for a text of one group, the text's `layout_key`.
    key: u64,
    /// Its bytes in the text.
    bytes: Range<usize>,
    /// The line of the text its first line is, as its lines are broken
    /// now: set at each `TextEngine::take_long`.
    first_line: u32,
}

/// How a caller of `TextEngine::take_text` needs the lines broken.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Lines {
    /// At this width: where a word ends, and inside a word wider than
    /// the width. `None`: one line per paragraph.
    At(Option<Px>),
    /// As they are: the caller reads no line.
    AsKept,
}

impl Lines {
    /// The width a text with no kept lay-out is laid out at.
    fn width(self) -> Option<Px> {
        match self {
            Lines::At(width) => width,
            Lines::AsKept => None,
        }
    }
}

/// The face part of a font key: its style suffix left out
/// (`split_style`).
pub(crate) fn face_of(font: Option<&str>) -> Option<&str> {
    font.map(|font| split_style(font).0)
}

/// The part of a font key a text's lay-out is kept by: its face, and of
/// its style suffix what the face's file has of its own
/// (`Face::own_style`).
///
/// Needed in the keys of what sits where a text's glyphs sit (its
/// lay-out, its measure). A drawn `#bold` or `#italic` changes how a
/// letter is drawn, not where, so a label that turns bold in a face
/// with no bold of its own is not laid out again. A file's own bold has
/// wider letters, so the text is laid out in it.
///
/// A key that asks for bold and italic of a face with an italic of its
/// own and no bold is kept whole: no part of it says italic alone.
pub(crate) fn laid_key<'k>(faces: &HashMap<String, Face>, default: &Option<Face>, font: Option<&'k str>) -> Option<&'k str> {
    let font: &'k str = font?;
    let (face_key, is_bold, is_italic): (&'k str, bool, bool) = split_style(font);
    if !(is_bold || is_italic) {
        return Some(face_key);
    }
    // A lines ending stays on `face_key` (`lines_key`).
    let Some(face) = face_and_lines(faces, default, Some(face_key)).0 else { return Some(face_key) };
    Some(match face.own_style(is_bold, is_italic) {
        (false, false) => face_key,
        // `#bold-italic` cut before `-italic`.
        (true, false) if is_italic => &font[..face_key.len() + BOLD_SUFFIX.len()],
        _ => font,
    })
}

/// The key of a text's kept lay-out: a hash over the text, its size and
/// its face with the face's own style (`laid_key`), no allocation. A text's other keys are made of
/// it (`key_with`).
pub(crate) fn layout_key(text: &str, size: TextPx, font: Option<&str>) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    size.font_size.0.to_bits().hash(&mut h);
    size.line_gap.0.to_bits().hash(&mut h);
    size.letter_spacing.0.to_bits().hash(&mut h);
    font.unwrap_or("").hash(&mut h);
    h.finish()
}

/// The keys of a rich text: the key of its lay-out, a hash over its
/// letters, its runs, the label's size and face and each format's face and
/// size; and a hash over each format's bold, italic, underline, line
/// through and background, which its drawn quads and rects are also keyed
/// by. No
/// allocation.
///
/// Needed in two because a format that only paints changes no lay-out: a
/// link turned bold in a face with no bold of its own is drawn anew, not
/// laid out again. Colors are in
/// neither: a renderer tints the quads by their format.
/// Whether a text in the face `face_key` names takes its line ends from
/// another look: its key has a lines ending (`lines_key`), or a format
/// of the rich text `rich` keeps a look's room
/// (`TextFormat::can_turn_bold`).
///
/// Asked where a kept lay-out's lines are to be broken at a new width,
/// never in a frame that keeps its width.
#[cold]
#[inline(never)]
fn takes_lines_of_a_look(face_key: Option<&str>, rich: Option<&RichInLabel<'_>>) -> bool {
    face_key.is_some_and(|key| gogo_ui::font_style::split_lines(split_style(key).0).1.is_some()) || rich.is_some_and(|rich| rich.rich.formats().iter().any(|format| format.can_turn_bold || format.can_turn_italic))
}

/// Fills `letters` with how many letters each line of `layout` holds:
/// `text` is the text it was built from. A box in a line is its one
/// letter.
///
/// Returns the widest line, as a label counts it (`line_width`).
fn line_letters_of<B: Brush>(layout: &Layout<B>, text: &str, letters: &mut Vec<u32>) -> f32 {
    letters.clear();
    let mut widest: f32 = 0.0;
    for line in layout.lines() {
        letters.push(text.get(line.text_range()).map_or(0, |line| line.chars().count() as u32));
        widest = widest.max(line_width(&line));
    }
    widest
}

/// Ends the lines of `layout` after the counts of letters `letters`, one
/// count a line, wherever a width would end them; what `letters` does
/// not reach is one line more.
fn break_at_letters<B: Brush>(layout: &mut Layout<B>, letters: &[u32]) {
    let mut breaker = layout.break_lines();
    for count in letters {
        if breaker.break_next_with_length(*count).is_none() {
            break;
        }
    }
    if breaker.is_done() { breaker.finish() } else { breaker.break_remaining(f32::MAX) }
}

pub(crate) fn rich_keys(rich: &RichInLabel<'_>, faces: &HashMap<String, Face>, default: &Option<Face>) -> (u64, u64) {
    let mut laid: std::collections::hash_map::DefaultHasher = std::collections::hash_map::DefaultHasher::new();
    let mut painted: std::collections::hash_map::DefaultHasher = std::collections::hash_map::DefaultHasher::new();
    // Never a plain text's key (`layout_key`): a rich text's lay-out
    // carries its formats.
    b"rich".hash(&mut laid);
    rich.rich.text().hash(&mut laid);
    rich.size.font_size.0.to_bits().hash(&mut laid);
    rich.size.line_gap.0.to_bits().hash(&mut laid);
    face_of(rich.font).unwrap_or("").hash(&mut laid);
    rich.rich.runs().hash(&mut laid);
    for line_box in rich.rich.boxes() {
        (line_box.at, line_box.size.w.0.to_bits(), line_box.size.h.0.to_bits(), line_box.is_centered, line_box.task.is_some()).hash(&mut laid);
    }
    for format in rich.rich.formats() {
        let face_key: Option<&str> = rich.face_of(format);
        face_key.unwrap_or("").hash(&mut laid);
        rich.size_of(format).font_size.0.to_bits().hash(&mut laid);
        format.room_font.hash(&mut laid);
        // One byte, as before: the rooms the format keeps ride with it.
        (u8::from(format.is_isolated) | u8::from(format.can_turn_bold) << 1 | u8::from(format.can_turn_italic) << 2).hash(&mut laid);
        let style: (bool, bool) = rich.style_of(format);
        // A bold or an italic the format's face has of its own is laid
        // out; a drawn one only paints, and leaves this key as it was.
        let own_style: (bool, bool) = if style == (false, false) { style } else { face_in(faces, default, face_key).map_or((false, false), |face| face.own_style(style.0, style.1)) };
        own_style.hash(&mut laid);
        (style, format.is_underlined, format.is_struck_through, format.background.is_some(), format.tap.is_some()).hash(&mut painted);
    }
    (laid.finish(), painted.finish())
}

/// The face `face_key` names in `faces`, else `default`. A style suffix
/// on the key is left out: a laid key may carry one (`laid_key`).
///
/// Needed apart from `TextEngine::face` by the engine's calls that read
/// a face while they write `TextEngine::parley`.
pub(crate) fn face_in<'f>(faces: &'f HashMap<String, Face>, default: &'f Option<Face>, face_key: Option<&str>) -> Option<&'f Face> {
    face_and_lines(faces, default, face_key.map(|key| split_style(key).0)).0
}

/// A group of a long text ends no sooner than this many bytes from its
/// start (`cut_into_groups`).
const GROUP_BYTES_AT_LEAST: usize = 2 * 1024;

/// Past `GROUP_BYTES_AT_LEAST`, a paragraph of n bytes ends its group
/// with odds of n in this many (`cut_into_groups`): a group is then about
/// twice `GROUP_BYTES_AT_LEAST`.
const GROUP_END_ODDS_BYTES: u64 = 2 * 1024;

/// Past this many bytes, any line end ends a group (`cut_into_groups`).
///
/// Needed so a group stays a few KB when no paragraph's hash ends it.
const GROUP_BYTES_AT_MOST: usize = 16 * 1024;

/// Cuts a long text into the groups of paragraphs it is laid out and
/// kept by (`GROUPS_FROM_BYTES`), and calls `each` with their bytes in
/// the text, in order.
///
/// Needed so an edit lays out its own group alone. A group's end is
/// picked by the paragraph at that end, not by where the group starts:
/// past `GROUP_BYTES_AT_LEAST`, a paragraph whose hash falls under its
/// length ends its group. So an edit moves the end of its own group and
/// mostly of no other, and the other groups keep their text and their
/// kept lay-out. The text's last paragraph is a group of its own: a text
/// that grows at its end lays out that paragraph alone.
///
/// Gotchas: a paragraph is never cut, since where its lines break
/// depends on all of it. Only `\n` cuts: a text whose lines end in
/// `\r` alone is one group. An edit that makes a group shorter may end
/// it at a later paragraph, and move the next group's end too, for a
/// group or two.
///
/// The line end at a cut is in no group: a text that ends in a line end
/// has one line more, so the groups' lines add up to the text's.
fn cut_into_groups(text: &str, mut each: impl FnMut(Range<usize>)) {
    let Some(last_line_end) = text.rfind('\n') else {
        each(0..text.len());
        return;
    };
    let bytes: &[u8] = text.as_bytes();
    let (mut group_start, mut paragraph_start): (usize, usize) = (0, 0);
    for (line_end, _) in text[..=last_line_end].match_indices('\n') {
        let paragraph: &[u8] = &bytes[paragraph_start..line_end];
        paragraph_start = line_end + 1;
        let group_bytes: usize = line_end - group_start;
        if line_end == last_line_end || group_bytes >= GROUP_BYTES_AT_MOST || (group_bytes >= GROUP_BYTES_AT_LEAST && ends_group(paragraph)) {
            // A `\r` before a cut's `\n` is part of the line end.
            let group_end: usize = if line_end > 0 && bytes[line_end - 1] == b'\r' { line_end - 1 } else { line_end };
            each(group_start..group_end);
            group_start = line_end + 1;
        }
    }
    each(last_line_end + 1..text.len());
}

/// Whether `paragraph` ends its group (`cut_into_groups`): with odds of
/// its length in `GROUP_END_ODDS_BYTES`, read off its hash.
fn ends_group(paragraph: &[u8]) -> bool {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    paragraph.hash(&mut hasher);
    hasher.finish() % GROUP_END_ODDS_BYTES < paragraph.len() as u64
}

/// `gaps`, and the room of each tab of `rich` (`tab_rooms`), in text order:
/// a tab's width is counted in the spaces of its own format's face and
/// size.
///
/// A word's room may come after a tab: the two are one gap then.
fn with_tab_rooms(gaps: &[RoomGap], rich: &RichInLabel<'_>, looks: &[FormatLook<'_>]) -> Vec<RoomGap> {
    let mut all: Vec<RoomGap> = gaps.to_vec();
    for (at, more) in tab_rooms(rich.rich.text()) {
        let id = rich.rich.format_at(at);
        let format: &gogo_ui::TextFormat = rich.rich.format(id);
        let room: f32 = more as f32 * looks[id.index()].face.map_or(0.25, |face| face.space_ems) * rich.size_of(format).font_size.0;
        all.push(RoomGap { at, letter_bytes: 1, room });
    }
    all.sort_by_key(|gap| gap.at);
    all.dedup_by(|next, kept| {
        let is_same: bool = next.at == kept.at;
        if is_same {
            kept.room += next.room;
        }
        is_same
    });
    all
}

/// The bytes of U+2068 and U+2069 around an isolated run.
const ISOLATE_MARKS_BYTES: usize = 6;

/// The letters `parley` lays `rich` out from: its own, or, when a run's
/// format is isolated (`TextFormat::is_isolated`) or a letter is a tab, a
/// copy in `scratch` with each isolated run between U+2068 and U+2069 and
/// each tab a space.
///
/// Needed so isolation is the lay-out's alone: the page's letters,
/// `text_of` and a copy hold no mark, and the bidi rules still keep a
/// value's direction apart from the words around it, as HTML's `<bdi>`
/// does. A tab is a space as in a plain text (`build`), and its room is put
/// after it (`with_tab_rooms`).
fn laid_out_letters<'s>(rich: RichStr<'s>, scratch: &'s mut String) -> &'s str {
    let text: &'s str = rich.text();
    if !rich.formats().iter().any(|format| format.is_isolated) && !text.contains('\t') {
        return text;
    }
    scratch.clear();
    for (bytes, format) in rich.spans() {
        let is_isolated: bool = rich.format(format).is_isolated;
        if is_isolated {
            scratch.push('\u{2068}');
        }
        scratch.extend(text[bytes].chars().map(|letter| if letter == '\t' { ' ' } else { letter }));
        if is_isolated {
            scratch.push('\u{2069}');
        }
    }
    scratch.as_str()
}

/// Where byte `at` of `rich`'s letters sits in the letters it is laid out
/// from (`laid_out_letters`): after the marks of the isolated runs before
/// it, and after the first mark of the run it is in.
fn laid_out_at(rich: RichStr<'_>, at: usize) -> usize {
    let mut shift: usize = 0;
    for (bytes, format) in rich.spans() {
        if bytes.start > at {
            break;
        }
        if rich.format(format).is_isolated {
            shift += if at < bytes.end { ISOLATE_MARKS_BYTES / 2 } else { ISOLATE_MARKS_BYTES };
        }
    }
    at + shift
}

/// Which byte of `rich`'s letters byte `at` of the letters it is laid out
/// from (`laid_out_letters`) stands for: `laid_out_at` read backward. A
/// byte inside an isolated run's mark stands for the run's edge.
///
/// Needed so a press on a laid-out letter names the page's letter: the
/// marks are the lay-out's alone.
fn text_at(rich: RichStr<'_>, at: usize) -> usize {
    let mut shift: usize = 0;
    for (bytes, format) in rich.spans() {
        if !rich.format(format).is_isolated {
            continue;
        }
        let (start, end): (usize, usize) = (bytes.start + shift, bytes.end + shift + ISOLATE_MARKS_BYTES);
        if at < start {
            break;
        }
        if at < end {
            let inside: usize = at.saturating_sub(start + ISOLATE_MARKS_BYTES / 2);
            return (bytes.start + inside).min(bytes.end);
        }
        shift += ISOLATE_MARKS_BYTES;
    }
    at - shift
}

/// The reading direction `parley` gives `text` laid out whole: that of
/// its first letter that has one, the letters inside an isolate (U+2066
/// to U+2069) skipped; left to right when no letter has one. The rule
/// of `parley_engine` 0.14's `default_level`.
///
/// Needed so a text cut into groups (`cut_into_groups`) reads as it does
/// whole: a group laid out alone takes the direction of its own first
/// letter, and an English paragraph after a Hebrew one would read left
/// to right.
fn text_direction(text: &str) -> BaseDirection {
    let classes = CodePointMapData::<BidiClass>::new();
    let mut isolates: u32 = 0;
    for letter in text.chars() {
        let class: BidiClass = classes.get(letter);
        if class == BidiClass::RightToLeftIsolate || class == BidiClass::LeftToRightIsolate || class == BidiClass::FirstStrongIsolate {
            isolates += 1;
        } else if class == BidiClass::PopDirectionalIsolate {
            isolates = isolates.saturating_sub(1);
        } else if class == BidiClass::ParagraphSeparator {
            isolates = 0;
        } else if isolates == 0 && class == BidiClass::LeftToRight {
            return BaseDirection::Ltr;
        } else if isolates == 0 && (class == BidiClass::RightToLeft || class == BidiClass::ArabicLetter) {
            return BaseDirection::Rtl;
        }
    }
    BaseDirection::Ltr
}

/// The groups of a long text of `GROUPS_FROM_BYTES` or more
/// (`cut_into_groups`), each with the key of its lay-out: a hash of its
/// text, `size`, its face and the text's reading direction
/// (`text_direction`).
fn groups_of(text: &str, size: TextPx, face_key: Option<&str>) -> Vec<TextGroup> {
    let direction: u64 = if text_direction(text) == BaseDirection::Rtl { 2 } else { 1 };
    let mut groups: Vec<TextGroup> = Vec::new();
    cut_into_groups(text, |bytes| groups.push(TextGroup { key: key_with(layout_key(&text[bytes.clone()], size, face_key), direction), bytes, first_line: 0 }));
    groups
}

/// `TextEngine`'s `parley` state: the fonts, and what a layout reuses.
pub(crate) struct ParleyParts {
    fonts: FontContext,
    layouts: LayoutContext<()>,
    /// The layout every measure and shape builds into: built again for
    /// each text, so its buffers are allocated once.
    layout: Layout<()>,
    scaler: ScaleContext,
    /// The fonts of the glyphs placed so far.
    run_fonts: RunFonts,
    /// The lines and the glyphs of every short text's places
    /// (`TextPlaces`), until `TextEngine::forget_short_texts`.
    short_lines: Vec<LinePlace>,
    short_glyphs: Vec<GlyphPlace>,
    /// The glyphs of one line of a long text, placed to make its quads
    /// (`TextEngine::make_lines`): the buffer is allocated once.
    line_glyphs: Vec<GlyphPlace>,
    /// The BCP-47 tag of `TextEngine::set_locale`.
    locale: String,
    /// `locale` as `parley` takes it; `None` when the tag does not parse.
    language: Option<Language>,
    /// How many faces were registered: each gets a family name of its
    /// own (`register`).
    registered: u32,
    /// The family of the engine's default face. Every layout in another
    /// face names it second. Needed so a letter a picked font lacks
    /// reads in the app's own font: a device font with digits alone
    /// (a clock font) shows its name in the app's font, not in
    /// whichever device font has the letters and comes first.
    default_family: Option<String>,
    /// The families of the files `add_fallback_font_file` added, in the
    /// order added. Every layout names them after the text's own family.
    fallback_families: Vec<String>,
    /// The families `load_system_fonts` read: by file path on Android,
    /// by name elsewhere. A text with a letter no font before them has
    /// is laid out again with the first of these that has the letter
    /// (`lay_out`).
    device_families: Vec<String>,
    /// A letter → the first of `device_families` that has it (its index),
    /// or `None` when none has: looked up once per letter.
    device_family_of: HashMap<char, Option<u32>>,
    /// `layouts` and `layout` for a rich text, whose runs carry their
    /// format (`KeptParley`).
    rich_layouts: LayoutContext<RunFormat>,
    rich_layout: Layout<RunFormat>,
    /// What `rich_layout` is the lay-out of, when a question about a text's
    /// letters laid it out (`TextEngine::lay_out_to_ask`): its key
    /// (`rich_keys`) and the bits of its width. `None` after any other.
    asked: Option<(u64, Option<u32>)>,
    /// `build_rich`'s list: each format's style in the lay-out's table, kept
    /// so a rich lay-out allocates no list once it has grown.
    format_styles: Vec<u16>,
    /// `TextEngine::make_rich_lines`' list: how each format's letters
    /// get their bold and italic, kept so a draw allocates no list once
    /// it has grown.
    pub(crate) format_letter_styles: Vec<LetterStyle>,
    /// The letters of a rich text with an isolated run, as it is laid out
    /// (`laid_out_letters`), kept so a lay-out allocates them once.
    isolated_letters: String,
    /// `build_rich_with_rooms`' list, kept so such a lay-out allocates
    /// no list once it has grown.
    room_gaps: Vec<RoomGap>,
    /// How many letters each line of the look a text takes its lines
    /// from holds (`build_with_lines_of`), kept so such a lay-out
    /// allocates no list once it has grown.
    line_letters: Vec<u32>,
    /// The widest line of the look the last lay-out took its lines
    /// from; 0 after a lay-out that ended its own lines. Taken by the
    /// caller that keeps the lay-out's breaks (`widen_to_lines_look`).
    lines_look_widest: f32,
}

impl ParleyParts {
    fn new() -> ParleyParts {
        ParleyParts {
            // Only the fonts handed in. The system fonts are read when a
            // host asks for them (`TextEngine::load_system_fonts`).
            fonts: FontContext { collection: Collection::new(CollectionOptions { shared: false, system_fonts: false }), source_cache: SourceCache::default() },
            layouts: LayoutContext::new(),
            layout: Layout::new(),
            rich_layouts: LayoutContext::new(),
            rich_layout: Layout::new(),
            asked: None,
            scaler: ScaleContext::new(),
            run_fonts: RunFonts::default(),
            short_lines: Vec::new(),
            short_glyphs: Vec::new(),
            line_glyphs: Vec::new(),
            locale: "en-US".to_string(),
            language: Language::parse("en-US").ok(),
            registered: 0,
            default_family: None,
            fallback_families: Vec::new(),
            device_families: Vec::new(),
            device_family_of: HashMap::new(),
            format_styles: Vec::new(),
            format_letter_styles: Vec::new(),
            isolated_letters: String::new(),
            room_gaps: Vec::new(),
            line_letters: Vec::new(),
            lines_look_widest: 0.0,
        }
    }

    /// Registers a font file's bytes as a face a key can name.
    ///
    /// The face gets a family name no font file carries. Needed because
    /// `fontique` joins fonts of one family name into one family: a page
    /// font named Roboto would share a family with the phone's Roboto
    /// once the device's fonts are read, and a layout that asks for the
    /// page font could get the phone's.
    ///
    /// Bytes are kept as handed in, never copied: a `Vec` moves in, and
    /// bytes compiled into the program stay where they are.
    ///
    /// Returns `None` when the bytes hold no font.
    fn register(&mut self, bytes: Cow<'static, [u8]>) -> Option<Face> {
        let blob: Blob<u8> = match bytes {
            Cow::Borrowed(compiled_in) => Blob::new(Arc::new(compiled_in)),
            Cow::Owned(read) => Blob::from(read),
        };
        let family: String = format!("gogo face {}", self.registered);
        self.registered += 1;
        let registered: Vec<(FamilyId, Vec<FontInfo>)> = self.fonts.collection.register_fonts(blob.clone(), Some(FontInfoOverride { family_name: Some(&family), ..Default::default() }));
        // The file's first font, for a collection.
        let info: &FontInfo = registered.iter().flat_map(|(_, fonts)| fonts.iter()).min_by_key(|font| font.index())?;
        Some(Face { id: FaceId { blob: blob.id(), index: info.index() }, family, weight: info.weight().value(), bold_weight: own_bold_weight(info), has_own_italic: has_own_italic(info), metrics: face_metrics(blob.data(), info.index()), space_ems: space_ems(blob.data(), info.index()) })
    }

    /// The face of the OS family `family` nearest to regular. Its bold
    /// and italic are drawn: a family's other members are not asked for.
    fn system_face(&mut self, family: &str) -> Option<Face> {
        let found: FamilyInfo = self.fonts.collection.family_by_name(family)?;
        let info: &FontInfo = found.match_font(FontWidth::NORMAL, FontStyle::Normal, FontWeight::NORMAL, false)?;
        let blob: Blob<u8> = info.load(Some(&mut self.fonts.source_cache))?;
        Some(Face { id: FaceId { blob: blob.id(), index: info.index() }, family: found.name().to_string(), weight: info.weight().value(), bold_weight: None, has_own_italic: false, metrics: face_metrics(blob.data(), info.index()), space_ems: space_ems(blob.data(), info.index()) })
    }

    /// Reads the OS's fonts, and keeps their families as
    /// `device_families`.
    ///
    /// On Android the engine reads the font folders itself, because
    /// `fontique`'s own Android reader looks in `/system/fonts` alone
    /// and takes its fallback order from a `fonts.xml` only Android 12
    /// and later write that way.
    ///
    /// Returns the family names found, sorted, each once.
    fn load_system_fonts(&mut self) -> Vec<String> {
        #[cfg(target_os = "android")]
        let mut names: Vec<String> = {
            // Where every Android build keeps its fonts.
            self.scan_folders(&["/system/fonts", "/system/font", "/data/fonts", "/product/fonts"]);
            self.device_families.clone()
        };
        #[cfg(not(target_os = "android"))]
        let mut names: Vec<String> = {
            let before: std::collections::HashSet<String> = self.fonts.collection.family_names().map(str::to_string).collect();
            self.fonts.collection.load_system_fonts();
            self.fonts.collection.family_names().filter(|name| !before.contains(*name)).map(str::to_string).collect()
        };
        names.sort();
        names.dedup();
        #[cfg(not(target_os = "android"))]
        {
            self.device_families = names.clone();
        }
        names
    }

    /// The first of `device_families` whose regular font has a glyph for
    /// `ch`: its index. Opens font files until one has the letter, the
    /// first time a letter is asked for.
    fn device_family_with(&mut self, ch: char) -> Option<u32> {
        if let Some(found) = self.device_family_of.get(&ch) {
            return *found;
        }
        let mut found: Option<u32> = None;
        for (index, name) in self.device_families.iter().enumerate() {
            let Some(family) = self.fonts.collection.family_by_name(name) else { continue };
            let Some(font) = family.match_font(FontWidth::NORMAL, FontStyle::Normal, FontWeight::NORMAL, false).or(family.default_font()) else { continue };
            let Some(blob) = font.load(Some(&mut self.fonts.source_cache)) else { continue };
            // Glyph 0 is .notdef, the box.
            if font.charmap_index().charmap(blob.data()).and_then(|charmap| charmap.map(ch)).is_some_and(|glyph| glyph != 0) {
                found = Some(index as u32);
                break;
            }
        }
        self.device_family_of.insert(ch, found);
        found
    }

    /// The device families (`device_family_with`) that have the letters
    /// `self.layout`, or `self.rich_layout` for `is_rich`, drew as boxes,
    /// each once, in the text's order.
    fn families_of_missing_letters(&mut self, text: &str, is_rich: bool) -> Vec<u32> {
        let letters: Vec<char> = if is_rich { missing_letters(&self.rich_layout, text) } else { missing_letters(&self.layout, text) };
        let mut families: Vec<u32> = Vec::new();
        for ch in letters {
            if let Some(family) = self.device_family_with(ch)
                && !families.contains(&family)
            {
                families.push(family);
            }
        }
        families
    }

    /// Reads every font file under `folders`, and keeps their families
    /// as `device_families`, ordered by file path and then by a font's
    /// number in its file.
    ///
    /// Needed in that order because `fontique` lists families in no
    /// order, and the order decides which font draws a letter several
    /// fonts have: without one it would change from launch to launch.
    #[cfg(any(target_os = "android", test))]
    fn scan_folders(&mut self, folders: &[&str]) {
        use parley::fontique::SourceKind;
        let collection: &mut Collection = &mut self.fonts.collection;
        collection.load_fonts_from_paths(folders);
        let ids: Vec<FamilyId> = collection.family_ids().collect();
        let mut found: Vec<(Arc<Path>, u32, String)> = Vec::new();
        for id in ids {
            let Some(family) = collection.family(id) else { continue };
            // A face a host handed in is bytes, not a path: skipped.
            let first: Option<(Arc<Path>, u32)> = family
                .fonts()
                .iter()
                .filter_map(|font| match &font.source().kind {
                    SourceKind::Path(path) => Some((path.clone(), font.index())),
                    SourceKind::Memory(_) => None,
                })
                .min();
            if let Some((path, index)) = first {
                found.push((path, index, family.name().to_string()));
            }
        }
        found.sort();
        self.device_families = found.into_iter().map(|(_, _, name)| name).collect();
    }

    /// Maps the font file at `path` and registers its fonts as fallback
    /// families. Returns false when the file is missing, unreadable, or
    /// holds no font.
    fn add_fallback_font_file(&mut self, path: &Path) -> bool {
        let Ok(file) = File::open(path) else { return false };
        // SAFETY: the map is read-only, and a font file under the OS's
        // font folder is not rewritten while a program runs.
        let Ok(map) = (unsafe { memmap2::Mmap::map(&file) }) else { return false };
        let mut registered: Vec<(FamilyId, Vec<FontInfo>)> = self.fonts.collection.register_fonts(Blob::new(Arc::new(map)), None);
        if registered.is_empty() {
            return false;
        }
        // A collection's families in the order of its fonts.
        registered.sort_by_key(|(_, fonts)| fonts.iter().map(|font| font.index()).min());
        for (id, _) in registered {
            let Some(name) = self.fonts.collection.family_name(id) else { continue };
            if !self.fallback_families.iter().any(|kept| kept == name) {
                self.fallback_families.push(name.to_string());
            }
        }
        true
    }

    /// Whether any font the engine knows has a glyph for `ch`. Opens
    /// every font file on the way.
    fn has_glyph(&mut self, ch: char) -> bool {
        let ids: Vec<FamilyId> = self.fonts.collection.family_ids().collect();
        for id in ids {
            let Some(family) = self.fonts.collection.family(id) else { continue };
            for font in family.fonts() {
                let Some(blob) = font.load(Some(&mut self.fonts.source_cache)) else { continue };
                // Glyph 0 is .notdef, the box.
                if font.charmap_index().charmap(blob.data()).and_then(|charmap| charmap.map(ch)).is_some_and(|glyph| glyph != 0) {
                    return true;
                }
            }
        }
        false
    }

    /// `lay_out` for a short text: lays `text` out and adds the places
    /// of its glyphs to the short texts' buffers (`TextPlaces`). `at`:
    /// the width its lines are broken at.
    ///
    /// Needed apart from `lay_out` so a short text's lines are walked
    /// once: whether it is settled is read off its places, not off one
    /// more walk of the layout (`is_settled`).
    ///
    /// Returns its places, with no narrowest width.
    #[allow(clippy::too_many_arguments)]
    fn lay_out_places(&mut self, text: &str, font_size: f32, line_height: f32, at: Option<Px>, face: LaidFace<'_>, breaks_inside_words: bool) -> TextPlaces {
        let max_width: Option<f32> = at.map(|at| at.0);
        let faces: &[FaceId] = face.face.map_or(&[], |face| std::slice::from_ref(&face.id));
        self.build(text, font_size, line_height, max_width, face, breaks_inside_words, BaseDirection::Auto, &[]);
        let (lines_before, glyphs_before): (usize, usize) = (self.short_lines.len(), self.short_glyphs.len());
        let (mut places, is_glyph_missing): (TextPlaces, bool) = self.places(at, faces, false);
        if is_glyph_missing && !self.device_families.is_empty() {
            let families: Vec<u32> = self.families_of_missing_letters(text, false);
            if !families.is_empty() {
                self.short_lines.truncate(lines_before);
                self.short_glyphs.truncate(glyphs_before);
                self.build(text, font_size, line_height, max_width, face, breaks_inside_words, BaseDirection::Auto, &families);
                places = self.places(at, faces, false).0;
                // The face lacked a letter, whichever font draws it now.
                places.is_settled = false;
            }
        }
        places
    }

    /// The places of every glyph of `self.layout`, whose lines were
    /// broken at `at`, added to the short texts' buffers
    /// (`TextPlaces`).
    ///
    /// Returns them, with no narrowest width, and whether a glyph is
    /// missing (`is_settled`).
    fn places(&mut self, at: Option<Px>, faces: &[FaceId], is_rich: bool) -> (TextPlaces, bool) {
        if self.short_glyphs.capacity() == 0 {
            self.short_glyphs.reserve(SHORT_TEXT_GLYPHS_AT_START);
            self.short_lines.reserve(SHORT_TEXT_GLYPHS_AT_START / 8);
        }
        let (first_line, first_glyph): (usize, usize) = (self.short_lines.len(), self.short_glyphs.len());
        let (breaks, height): (Breaks, f32) = if is_rich { place_lines(&self.rich_layout, at, &mut self.run_fonts, &mut self.short_lines, &mut self.short_glyphs) } else { place_lines(&self.layout, at, &mut self.run_fonts, &mut self.short_lines, &mut self.short_glyphs) };
        // `is_settled`, read off the places: a run's glyphs are of one
        // font, so a font is checked where it changes.
        let (mut is_settled, mut is_glyph_missing): (bool, bool) = (!faces.is_empty(), false);
        let mut checked_font: Option<u16> = None;
        let mut check = |glyph: &GlyphPlace| {
            is_glyph_missing |= glyph.id == 0;
            if checked_font != Some(glyph.font) {
                is_settled &= faces.contains(&self.run_fonts.face(u32::from(glyph.font)));
                checked_font = Some(glyph.font);
            }
        };
        // A box in a line, a rich text's alone, is no glyph: a plain
        // text's loop does not ask.
        if is_rich {
            self.short_glyphs[first_glyph..].iter().filter(|glyph| !glyph.is_box()).for_each(&mut check);
        } else {
            self.short_glyphs[first_glyph..].iter().for_each(&mut check);
        }
        let places: TextPlaces = TextPlaces { breaks, is_settled: is_settled && !is_glyph_missing, narrowest: None, height, first_line: first_line as u32, line_count: (self.short_lines.len() - first_line) as u32 };
        (places, is_glyph_missing)
    }

    /// Lays `text` out into `self.layout`, in `face`, then the default
    /// face and the fallback families after it.
    ///
    /// A text with a letter none of those has (and that the OS's own
    /// fallback did not find) is laid out a second time, with the device
    /// families that have its missing letters named too. Needed as a
    /// second pass because `parley` looks a letter up only in the
    /// families a layout names and in the OS's fallback for the letter's
    /// script; naming a phone's 170 families costs every layout, and
    /// almost every text is drawn whole by its own face.
    ///
    /// `direction`: the reading direction of its paragraphs; `Auto`:
    /// that of its first letter that has one (`text_direction`).
    ///
    /// Returns whether the text is settled (`is_settled`).
    #[allow(clippy::too_many_arguments)]
    fn lay_out(&mut self, text: &str, font_size: f32, line_height: f32, max_width: Option<f32>, face: LaidFace<'_>, breaks_inside_words: bool, direction: BaseDirection) -> bool {
        self.build(text, font_size, line_height, max_width, face, breaks_inside_words, direction, &[]);
        let (is_settled, is_glyph_missing): (bool, bool) = self.is_settled(face.face.map_or(&[], |face| std::slice::from_ref(&face.id)), false);
        if is_glyph_missing && !self.device_families.is_empty() {
            let families: Vec<u32> = self.families_of_missing_letters(text, false);
            if !families.is_empty() {
                self.build(text, font_size, line_height, max_width, face, breaks_inside_words, direction, &families);
            }
        }
        is_settled
    }

    /// One `parley` layout of `text` into `self.layout`, naming `face`,
    /// the default face, the fallback files' families, and the device
    /// families `device_families` names by index. A bold or an italic
    /// that is `face`'s own (`LaidFace`) is asked of every font named: a
    /// letter from one that has none is thickened or skewed when drawn
    /// (`LetterStyle`).
    ///
    /// A tab is laid out as a space with room after it, to the next of the
    /// columns 4 letters apart (`tab_rooms`): `parley` has no tab stops,
    /// and draws a tab as the box of a missing letter.
    ///
    /// Lines are broken at `max_width`, where a word ends; `None`: one
    /// line per paragraph. `breaks_inside_words`: a word wider than the
    /// width is broken too, at this width and at any the layout's lines
    /// are broken at later. `direction`: as `lay_out` takes it.
    ///
    /// A text that takes another look's lines (`LaidFace::lines`) is
    /// laid out in that look first (`build_with_lines_of`).
    #[allow(clippy::too_many_arguments)]
    fn build(&mut self, text: &str, font_size: f32, line_height: f32, max_width: Option<f32>, face: LaidFace<'_>, breaks_inside_words: bool, direction: BaseDirection, device_families: &[u32]) {
        if let Some(lines) = face.lines
            && max_width.is_some()
        {
            return self.build_with_lines_of(text, font_size, line_height, max_width, face, lines, breaks_inside_words, direction, device_families);
        }
        let (is_own_bold, is_own_italic): (bool, bool) = (face.is_own_bold, face.is_own_italic);
        let letter_spacing: f32 = face.letter_spacing;
        let face: Option<&Face> = face.face;
        let without_tabs: String;
        let with_tabs: &str = text;
        let text: &str = if text.contains('\t') {
            without_tabs = text.replace('\t', " ");
            &without_tabs
        } else {
            text
        };
        let names: Vec<FontFamilyName<'_>>;
        // The default face's family, when the text is in another face.
        let default: Option<&str> = self.default_family.as_deref().filter(|default| face.is_some_and(|face| face.family != *default));
        let family: FontFamily<'_> = match face {
            Some(face) if default.is_none() && self.fallback_families.is_empty() && device_families.is_empty() => FontFamily::named(&face.family),
            _ => {
                let device = device_families.iter().map(|index| self.device_families[*index as usize].as_str());
                names = face.map(|face| face.family.as_str()).into_iter().chain(default).chain(self.fallback_families.iter().map(String::as_str)).chain(device).map(FontFamilyName::named).collect();
                FontFamily::List(Cow::Borrowed(&names))
            }
        };
        let mut builder = self.layouts.ranged_builder(&mut self.fonts, text, 1.0, false);
        builder.set_base_direction(direction);
        builder.push_default(StyleProperty::FontFamily(family));
        builder.push_default(StyleProperty::FontSize(font_size));
        builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(line_height)));
        if letter_spacing != 0.0 {
            builder.push_default(StyleProperty::LetterSpacing(letter_spacing));
        }
        if let Some(face) = face {
            // The face's own weight, so no bold is made up for it; its
            // own bold's for a bold text in a face that has one.
            builder.push_default(StyleProperty::FontWeight(FontWeight::new(face.weight_for(is_own_bold))));
            if is_own_italic {
                builder.push_default(StyleProperty::FontStyle(FontStyle::Italic));
            }
        }
        builder.push_default(StyleProperty::Locale(self.language));
        // `BreakWord`, not `Anywhere`: both break inside a word wider
        // than the width, and only this one leaves the breaks inside
        // words out of the layout's narrowest width. Needed so one
        // lay-out answers `TextEngine::narrowest_wrap` too.
        //
        // `Normal` for a layout that is never broken inside a word: with
        // the other two the line breaker notes a place to break before
        // every letter, which a label of one line pays for nothing (2 %
        // of a page's first frame).
        builder.push_default(StyleProperty::OverflowWrap(if breaks_inside_words { OverflowWrap::BreakWord } else { OverflowWrap::Normal }));
        // A text with no tab is the same letters here: nothing to count.
        if !std::ptr::eq(with_tabs, text) {
            let space: f32 = face.map_or(0.25, |face| face.space_ems) * font_size;
            for (at, more) in tab_rooms(with_tabs) {
                builder.push(StyleProperty::LetterSpacing(more as f32 * space), at..at + 1);
            }
        }
        builder.build_into(&mut self.layout, text);
        // Every line starts at the box's left edge; `halign` then shifts
        // it (`shape_pass`). A right-to-left line (Arabic, Urdu, Hebrew)
        // otherwise sits against the right edge of the wrap width.
        self.layout.set_alignment(Alignment::Left, AlignmentOptions::default());
        self.layout.break_all_lines(max_width);
    }

    /// `build` for a text whose lines end where another look ends them:
    /// `lines`, its face's own bold or another file of its family.
    /// Lays the text out in that look at `max_width`, counts each line's
    /// letters, lays it out in `face` and ends each line at the same
    /// count.
    ///
    /// Needed so a wrapped text that a `when` turns bold keeps every
    /// word on its line: a font file's own bold is wider, and the bold
    /// text alone would fold sooner than the regular one.
    ///
    /// A line of `face` may be wider than `max_width` where `face` is
    /// the wider look there. Two lay-outs, of a text that is laid out
    /// when it changes or its width does.
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn build_with_lines_of(&mut self, text: &str, font_size: f32, line_height: f32, max_width: Option<f32>, face: LaidFace<'_>, lines: LinesLook<'_>, breaks_inside_words: bool, direction: BaseDirection, device_families: &[u32]) {
        self.build(text, font_size, line_height, max_width, face.in_lines_look(lines), breaks_inside_words, direction, device_families);
        let widest: f32 = line_letters_of(&self.layout, text, &mut self.line_letters);
        self.build(text, font_size, line_height, None, LaidFace { lines: None, ..face }, breaks_inside_words, direction, device_families);
        break_at_letters(&mut self.layout, &self.line_letters);
        self.lines_look_widest = widest;
    }

    /// Gives `breaks`, those of the lay-out just built, the widest line
    /// of the look it took its lines from, when it took some.
    ///
    /// Needed after such a lay-out for two reasons. The two looks break
    /// their lines together, so these breaks hold for the widths that
    /// look's hold for (`Breaks::answers`), not for the ones this
    /// text's own widest line would say. And the text's measure is that
    /// look's in every look: its box does not change when the look
    /// does.
    #[inline]
    fn widen_to_lines_look(&mut self, breaks: &mut Breaks) {
        if self.lines_look_widest != 0.0 {
            breaks.widest = self.lines_look_widest;
            self.lines_look_widest = 0.0;
        }
    }

    /// `lay_out_places` for a rich text: lays it out with each run in its
    /// format's face and size (`build_rich`), and adds the places of its
    /// glyphs to the short texts' buffers.
    ///
    /// Returns its places, with no narrowest width.
    #[allow(clippy::too_many_arguments)]
    fn lay_out_places_rich(&mut self, rich: &RichInLabel<'_>, faces: &HashMap<String, Face>, default: &Option<Face>, at: Option<Px>, breaks_inside_words: bool) -> TextPlaces {
        let max_width: Option<f32> = at.map(|at| at.0);
        let own_faces: Vec<FaceId> = rich_faces(rich, faces, default);
        self.build_rich(rich, faces, default, max_width, breaks_inside_words, BaseDirection::Auto, &[], RichRooms::Ask);
        let (lines_before, glyphs_before): (usize, usize) = (self.short_lines.len(), self.short_glyphs.len());
        let (mut places, is_glyph_missing): (TextPlaces, bool) = self.places(at, &own_faces, true);
        if is_glyph_missing && !self.device_families.is_empty() {
            let families: Vec<u32> = self.families_of_missing_letters(rich.rich.text(), true);
            if !families.is_empty() {
                self.short_lines.truncate(lines_before);
                self.short_glyphs.truncate(glyphs_before);
                self.build_rich(rich, faces, default, max_width, breaks_inside_words, BaseDirection::Auto, &families, RichRooms::Ask);
                places = self.places(at, &own_faces, true).0;
                places.is_settled = false;
            }
        }
        places
    }

    /// `lay_out` for a rich text (`build_rich`).
    ///
    /// Returns whether the text is settled: every glyph of it is a glyph
    /// of the label's face or of a format's.
    fn lay_out_rich(&mut self, rich: &RichInLabel<'_>, faces: &HashMap<String, Face>, default: &Option<Face>, max_width: Option<f32>, breaks_inside_words: bool) -> bool {
        self.build_rich(rich, faces, default, max_width, breaks_inside_words, BaseDirection::Auto, &[], RichRooms::Ask);
        let (is_settled, is_glyph_missing): (bool, bool) = self.is_settled(&rich_faces(rich, faces, default), true);
        if is_glyph_missing && !self.device_families.is_empty() {
            let families: Vec<u32> = self.families_of_missing_letters(rich.rich.text(), true);
            if !families.is_empty() {
                self.build_rich(rich, faces, default, max_width, breaks_inside_words, BaseDirection::Auto, &families, RichRooms::Ask);
            }
        }
        is_settled
    }

    /// One `parley` layout of a rich text into `self.rich_layout`: the label's
    /// own face and size as the root style, each format a style made of it,
    /// each run in its format's style (`RunFormat` as its brush).
    ///
    /// A run whose format has a face of its own names that face first, then
    /// the faces every layout names after a text's own (`build`). A run
    /// whose format has a size of its own gets that size's line height, so
    /// its lines are as tall as it needs. The root style keeps every line
    /// at least the label's own line height.
    ///
    /// `rooms`: `Ask` from every caller. A text that takes another
    /// look's lines (`LaidFace::lines`), or with a format whose words
    /// keep a look's room (`TextFormat::can_turn_bold`), is then laid
    /// out twice (`build_rich_with_rooms`), which calls back here with
    /// the look to lay out.
    #[allow(clippy::too_many_arguments)]
    fn build_rich(&mut self, rich: &RichInLabel<'_>, faces: &HashMap<String, Face>, default: &Option<Face>, max_width: Option<f32>, breaks_inside_words: bool, direction: BaseDirection, device_families: &[u32], rooms: RichRooms<'_>) {
        self.asked = None;
        // A bold or italic word is in that look's file too, in a font family.
        let in_lines_look: RichInLabel<'_> = RichInLabel { rich: rich.rich.in_lines_look(), ..*rich };
        let rich: &RichInLabel<'_> = if matches!(rooms, RichRooms::LinesLook) { &in_lines_look } else { rich };
        let mut label: LaidFace<'_> = LaidFace::of(faces, default, rich.font);
        let is_lines_look: bool = match rooms {
            RichRooms::Ask => {
                if (label.lines.is_some() && max_width.is_some()) || rich.rich.formats().iter().any(|format| format.can_turn_bold || format.can_turn_italic) {
                    return self.build_rich_with_rooms(rich, faces, default, max_width, breaks_inside_words, direction, device_families);
                }
                false
            }
            RichRooms::LinesLook => {
                if let Some(lines) = label.lines {
                    label = label.in_lines_look(lines);
                }
                true
            }
            RichRooms::Gaps(_) => false,
        };
        let mut letters: String = std::mem::take(&mut self.isolated_letters);
        let text: &str = laid_out_letters(rich.rich, &mut letters);
        let label_face: Option<&Face> = label.face;
        let label_line_height: f32 = label_face.map_or(FaceMetrics::FALLBACK, |face| face.metrics).line_height(rich.size).0;
        let (default_family, fallback, device): (Option<&str>, &[String], &[String]) = (self.default_family.as_deref(), &self.fallback_families, &self.device_families);
        let formats: &[gogo_ui::TextFormat] = rich.rich.formats();
        // What each format's words are laid out in: where the text's lines
        // are taken from, the look whose room they keep.
        let looks: Vec<FormatLook<'_>> = formats.iter().map(|format| FormatLook::of(rich, format, faces, default, &label, is_lines_look)).collect();
        let format_families: Vec<Option<FontFamily<'_>>> = looks.iter().map(|look| look.has_own_font.then(|| family_list(look.face, default_family, fallback, device, device_families))).collect();
        // Every field written out: `parley`'s default style is of
        // `'static` families, and the families here borrow the faces.
        let base: TextStyle<'static, 'static, RunFormat> = TextStyle::default();
        let root: TextStyle<'_, 'static, RunFormat> = TextStyle {
            font_family: family_list(label_face, default_family, fallback, device, device_families),
            font_size: rich.size.font_size.0,
            font_width: base.font_width,
            font_style: if label.is_own_italic { FontStyle::Italic } else { base.font_style },
            // The face's own weight, so no bold is made up for it; its
            // own bold's for a bold label in a face that has one.
            font_weight: label_face.map_or(base.font_weight, |face| FontWeight::new(face.weight_for(label.is_own_bold))),
            font_variations: base.font_variations,
            font_features: base.font_features,
            locale: self.language,
            brush: 0,
            has_underline: base.has_underline,
            underline_offset: base.underline_offset,
            underline_size: base.underline_size,
            underline_brush: base.underline_brush,
            has_strikethrough: base.has_strikethrough,
            strikethrough_offset: base.strikethrough_offset,
            strikethrough_size: base.strikethrough_size,
            strikethrough_brush: base.strikethrough_brush,
            line_height: LineHeight::Absolute(label_line_height),
            vertical_align: base.vertical_align,
            word_spacing: base.word_spacing,
            letter_spacing: base.letter_spacing,
            word_break: base.word_break,
            line_break: base.line_break,
            // As `build`'s, for the same reasons.
            overflow_wrap: if breaks_inside_words { OverflowWrap::BreakWord } else { OverflowWrap::Normal },
            text_wrap_mode: base.text_wrap_mode,
            white_space_collapse: base.white_space_collapse,
            collapsed_space: base.collapsed_space,
        };
        let mut builder = self.rich_layouts.style_run_builder(&mut self.fonts, 1.0, false);
        builder.set_base_direction(direction);
        builder.reserve(formats.len() + 1, rich.rich.runs().len());
        let root_style: u16 = builder.push_style(root, None);
        self.format_styles.clear();
        for (index, format) in formats.iter().enumerate() {
            let FormatLook { face, has_own_font, is_own_bold, is_own_italic } = looks[index];
            let size: TextPx = rich.size_of(format);
            let line_height: f32 = face.map_or(FaceMetrics::FALLBACK, |face| face.metrics).line_height(size).0;
            let is_laid_out: bool = has_own_font || format.is_laid_out();
            let properties = [
                Some(StyleProperty::Brush(index as RunFormat)),
                format_families[index].clone().map(StyleProperty::FontFamily),
                face.filter(|_| has_own_font || is_own_bold != label.is_own_bold).map(|face| StyleProperty::FontWeight(FontWeight::new(face.weight_for(is_own_bold)))),
                (is_own_italic != label.is_own_italic).then_some(StyleProperty::FontStyle(if is_own_italic { FontStyle::Italic } else { FontStyle::Normal })),
                is_laid_out.then_some(StyleProperty::FontSize(size.font_size.0)),
                is_laid_out.then_some(StyleProperty::LineHeight(LineHeight::Absolute(line_height))),
            ];
            self.format_styles.push(builder.push_modified_style(root_style, None, properties.into_iter().flatten()));
        }
        // A letter followed by a word's room (`room_gaps`): a style of
        // its own, its format's with the room after the letter.
        let gaps: &[RoomGap] = if let RichRooms::Gaps(gaps) = rooms { gaps } else { &[] };
        let with_tabs: Vec<RoomGap>;
        let gaps: &[RoomGap] = if rich.rich.text().contains('\t') {
            with_tabs = with_tab_rooms(gaps, rich, &looks);
            &with_tabs
        } else {
            gaps
        };
        // Each format and room once: the tabs of a long text of code make
        // three rooms, and a layout holds 65,535 styles.
        let mut gap_styles: Vec<(usize, f32, u16)> = Vec::new();
        let mut style_of_gap = |gap: &RoomGap, builder: &mut parley::StyleRunBuilder<'_, RunFormat>| -> u16 {
            let format: usize = rich.rich.format_at(gap.at).index();
            if let Some((_, _, style)) = gap_styles.iter().find(|(of, room, _)| *of == format && *room == gap.room) {
                return *style;
            }
            let style: u16 = builder.push_modified_style(self.format_styles[format], None, [StyleProperty::LetterSpacing(gap.room)]);
            gap_styles.push((format, gap.room, style));
            style
        };
        let mut next_gap: usize = 0;
        // An isolated run takes its two marks into its style's bytes.
        let mut shift: usize = 0;
        for (bytes, format) in rich.rich.spans() {
            let is_isolated: bool = formats[format.index()].is_isolated;
            let marks: usize = if is_isolated { ISOLATE_MARKS_BYTES } else { 0 };
            let mut start: usize = bytes.start;
            // No room is kept after a letter of an isolated run: its
            // marks sit between its bytes and the lay-out's.
            while let Some(gap) = gaps.get(next_gap).filter(|gap| gap.at < bytes.end) {
                if !is_isolated {
                    builder.push_style_run(self.format_styles[format.index()], start + shift..gap.at + shift);
                    let style: u16 = style_of_gap(gap, &mut builder);
                    builder.push_style_run(style, gap.at + shift..gap.at + gap.letter_bytes + shift);
                    start = gap.at + gap.letter_bytes;
                }
                next_gap += 1;
            }
            builder.push_style_run(self.format_styles[format.index()], start + shift..bytes.end + shift + marks);
            shift += marks;
        }
        // A box in a line: one letter as big as its node, or as its
        // picture made smaller to the width, never broken.
        let box_scale: f32 = rich.scale * rich.px_per_epx.0;
        let max_box_width: Option<gogo_ui::Epx> = max_width.map(|width| gogo_ui::Epx(width / box_scale));
        for (index, line_box) in rich.rich.boxes().iter().enumerate() {
            let size: gogo_ui::SizeEpx = gogo_ui::picture_box_size(line_box, max_box_width);
            let height: f32 = size.h.0 * box_scale;
            // A task's box: its middle at the middle of the capital
            // letters, so it stands on its line as a capital does.
            // `parley`'s own middle is the small letters', and a box
            // as tall as a capital hangs under the line there.
            let (vertical_align, baseline): (VerticalAlign, Option<f32>) = match (line_box.task, line_box.is_centered) {
                (Some(_), _) => (VerticalAlign::BASELINE, Some((height + cap_height_at(rich, label_face, line_box.at as usize)) / 2.0)),
                (None, true) => (VerticalAlign::MIDDLE, None),
                (None, false) => (VerticalAlign::BASELINE, None),
            };
            builder.push_inline_box(InlineBox { id: index as u64, index: laid_out_at(rich.rich, line_box.at as usize), width: size.w.0 * box_scale, height, baseline, vertical_align });
        }
        builder.build_into(&mut self.rich_layout, text);
        self.isolated_letters = letters;
        // As `build`'s: every line starts at the box's left edge.
        self.rich_layout.set_alignment(Alignment::Left, AlignmentOptions::default());
        self.rich_layout.break_all_lines(max_width);
    }

    /// `build_rich` for a rich text some of whose words keep the room of
    /// another look: a text that takes a look's lines
    /// (`LaidFace::lines`), and a format a `when` can turn bold or
    /// italic (`TextFormat::can_turn_bold`).
    ///
    /// Lays the text out with every such part in the look whose room it
    /// keeps, counts each line's letters, then lays it out as it shows:
    /// each word of such a format followed by the room it lacks
    /// (`room_gaps`), each line ended at the same count.
    ///
    /// Needed so a link that turns bold under the mouse moves no word:
    /// a font file's own bold is wider, and the words after a link that
    /// grew would jump right, or to the next line.
    ///
    /// Two lay-outs and a measure of each such word, of a text that is
    /// laid out when it changes or its width does.
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn build_rich_with_rooms(&mut self, rich: &RichInLabel<'_>, faces: &HashMap<String, Face>, default: &Option<Face>, max_width: Option<f32>, breaks_inside_words: bool, direction: BaseDirection, device_families: &[u32]) {
        let mut gaps: Vec<RoomGap> = std::mem::take(&mut self.room_gaps);
        self.fill_room_gaps(rich, faces, default, &mut gaps);
        self.build_rich(rich, faces, default, max_width, breaks_inside_words, direction, device_families, RichRooms::LinesLook);
        let mut letters: String = std::mem::take(&mut self.isolated_letters);
        let widest: f32 = line_letters_of(&self.rich_layout, laid_out_letters(rich.rich, &mut letters), &mut self.line_letters);
        self.isolated_letters = letters;
        self.build_rich(rich, faces, default, max_width, breaks_inside_words, direction, device_families, RichRooms::Gaps(&gaps));
        if max_width.is_some() {
            break_at_letters(&mut self.rich_layout, &self.line_letters);
        }
        self.lines_look_widest = widest;
        self.room_gaps = gaps;
    }

    /// Fills `gaps` with the room each word of `rich` lacks to be as
    /// wide as it is in the look whose room its format keeps
    /// (`TextFormat::room_look`), each put after the first space that
    /// follows the word. In text order.
    ///
    /// After the space, not the word: a word's full stop or bracket
    /// stays against it. A word no space follows before its line's end
    /// gets none: nothing stands after it to move.
    ///
    /// Each word is measured alone, in the two looks: what a letter
    /// next to it would add or take (a pair's kerning across the word's
    /// ends) is not counted.
    fn fill_room_gaps(&mut self, rich: &RichInLabel<'_>, faces: &HashMap<String, Face>, default: &Option<Face>, gaps: &mut Vec<RoomGap>) {
        gaps.clear();
        let text: &str = rich.rich.text();
        let label: LaidFace<'_> = LaidFace::of(faces, default, rich.font);
        for (bytes, format) in rich.rich.spans() {
            let format: &gogo_ui::TextFormat = rich.rich.format(format);
            let Some((room_key, is_bold, is_italic)) = rich.room_look_of(format) else { continue };
            let shown: FormatLook<'_> = FormatLook::of(rich, format, faces, default, &label, false);
            let room_face: Option<&Face> = face_in(faces, default, room_key);
            let room_own: (bool, bool) = room_face.map_or((false, false), |face| face.own_style(is_bold, is_italic));
            // A look the file draws moves no letter.
            if (room_face.map(|face| face.id), room_own) == (shown.face.map(|face| face.id), (shown.is_own_bold, shown.is_own_italic)) {
                continue;
            }
            let in_face = |face, (is_own_bold, is_own_italic): (bool, bool)| LaidFace { face, is_own_bold, is_own_italic, lines: None, letter_spacing: 0.0 };
            let (room_face, shown_face): (LaidFace<'_>, LaidFace<'_>) = (in_face(room_face, room_own), in_face(shown.face, (shown.is_own_bold, shown.is_own_italic)));
            let font_size: f32 = rich.size_of(format).font_size.0;
            let mut at: usize = bytes.start;
            for word in text[bytes.clone()].split(char::is_whitespace) {
                let (word_start, word_end): (usize, usize) = (at, at + word.len());
                // The split took one space after the word.
                at = word_end + text[word_end..bytes.end].chars().next().map_or(0, char::len_utf8);
                if word.is_empty() {
                    continue;
                }
                let Some((space_at, space)) = text[word_end..].char_indices().find(|(_, letter)| letter.is_whitespace()).map(|(offset, letter)| (word_end + offset, letter)) else { continue };
                if space == '\n' {
                    continue;
                }
                let word: &str = &text[word_start..word_end];
                let room: f32 = self.word_width(word, font_size, room_face) - self.word_width(word, font_size, shown_face);
                match gaps.last_mut() {
                    Some(gap) if gap.at == space_at => gap.room += room,
                    _ => gaps.push(RoomGap { at: space_at, letter_bytes: space.len_utf8(), room }),
                }
            }
        }
    }

    /// How wide `word` is on a line of its own in `face` at `font_size`.
    fn word_width(&mut self, word: &str, font_size: f32, face: LaidFace<'_>) -> f32 {
        self.build(word, font_size, font_size, None, face, false, BaseDirection::Auto, &[]);
        self.layout.lines().next().map_or(0.0, |line| line_width(&line))
    }

    /// Whether the text in `self.layout` is settled: every glyph of it
    /// is a glyph of `face`. And whether a glyph is missing: a letter no
    /// font of the layout had, drawn as a box.
    ///
    /// Needed when a font is added later. The shaper asks the text's own
    /// face first, so a text that face drew whole comes out the same
    /// with any number of fonts added. A glyph from another face, or the
    /// box of a letter no face had, may come out of the new font.
    fn is_settled(&self, faces: &[FaceId], is_rich: bool) -> (bool, bool) {
        if is_rich { settled_in(&self.rich_layout, faces) } else { settled_in(&self.layout, faces) }
    }
}

/// The weight a bold text in `info`'s font is laid out at, when the
/// file has a bold of its own: a variable font whose weight axis
/// reaches 600 or more, past the font's regular weight. 700, or 900 for
/// a font whose regular is 600 or more, or the axis's end when it is
/// lower.
///
/// Returns `None` for a font with no such axis: its bold is drawn.
fn own_bold_weight(info: &FontInfo) -> Option<f32> {
    let axis = info.axes().iter().find(|axis| axis.tag.to_be_bytes() == *b"wght")?;
    let regular: f32 = info.weight().value();
    let bold: f32 = if regular < 600.0 { 700.0_f32 } else { 900.0_f32 }.min(axis.max);
    (bold >= 600.0 && bold > regular).then_some(bold)
}

/// Whether `info`'s font slants its own letters: a variable font with
/// an italic axis, or a slant axis that leans to the right.
fn has_own_italic(info: &FontInfo) -> bool {
    info.axes().iter().any(|axis| match &axis.tag.to_be_bytes() {
        b"ital" => axis.max >= 1.0,
        b"slnt" => axis.min <= -1.0,
        _ => false,
    })
}

/// `ParleyParts::is_settled` of the text in `layout`.
fn settled_in<B: Brush>(layout: &Layout<B>, faces: &[FaceId]) -> (bool, bool) {
    {
        let (mut is_settled, mut is_glyph_missing): (bool, bool) = (!faces.is_empty(), false);
        for line in layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyph_run) = item else { continue };
                let is_missing: bool = glyph_run.glyphs().any(|glyph| glyph.id == 0);
                is_glyph_missing |= is_missing;
                if is_missing || !faces.contains(&FaceId::of(glyph_run.run().font())) {
                    is_settled = false;
                }
            }
        }
        (is_settled, is_glyph_missing)
    }
}

/// The families a layout names for text in `face`: the face's, the
/// default face's when the text is in another, the fallback files', and
/// the device families `device_families` names by index (`build`).
fn family_list<'f>(face: Option<&'f Face>, default_family: Option<&'f str>, fallback: &'f [String], device: &'f [String], device_families: &[u32]) -> FontFamily<'f> {
    let default: Option<&str> = default_family.filter(|default| face.is_some_and(|face| face.family != *default));
    match face {
        Some(face) if default.is_none() && fallback.is_empty() && device_families.is_empty() => FontFamily::named(&face.family),
        _ => {
            let device = device_families.iter().map(|index| device[*index as usize].as_str());
            let names: Vec<FontFamilyName<'f>> = face.map(|face| face.family.as_str()).into_iter().chain(default).chain(fallback.iter().map(String::as_str)).chain(device).map(FontFamilyName::named).collect();
            FontFamily::List(Cow::Owned(names))
        }
    }
}

/// What the words of one format of a rich text are laid out in.
#[derive(Clone, Copy)]
struct FormatLook<'f> {
    face: Option<&'f Face>,
    /// The face is the format's, not the label's (`RichInLabel::has_own_font`).
    has_own_font: bool,
    /// A bold or an italic the face's file has of its own: it is asked of the
    /// file. A drawn one moves no letter.
    is_own_bold: bool,
    is_own_italic: bool,
}

impl<'f> FormatLook<'f> {
    /// The look of `format` in `rich`, whose label is laid out in `label`:
    /// the one it shows in, or, where `is_lines_look`, the one whose room its
    /// words keep (`RichInLabel::room_look_of`).
    fn of(rich: &RichInLabel<'_>, format: &gogo_ui::TextFormat, faces: &'f HashMap<String, Face>, default: &'f Option<Face>, label: &LaidFace<'f>, is_lines_look: bool) -> FormatLook<'f> {
        if is_lines_look && let Some((key, is_bold, is_italic)) = rich.room_look_of(format) {
            let has_own_font: bool = format.room_font.is_some() || rich.has_own_font(format);
            let face: Option<&Face> = if has_own_font { face_in(faces, default, key) } else { label.face };
            let (is_own_bold, is_own_italic): (bool, bool) = face.map_or((false, false), |face| face.own_style(is_bold, is_italic));
            return FormatLook { face, has_own_font, is_own_bold, is_own_italic };
        }
        let has_own_font: bool = rich.has_own_font(format);
        let face: Option<&Face> = if has_own_font { face_in(faces, default, rich.face_of(format)) } else { label.face };
        // Words in the label's font, laid out for its line ends, are in the look
        // `label` has there, and the label's key says the one it shows in.
        let is_in_label_look: bool = is_lines_look && !has_own_font;
        let (is_bold, is_italic): (bool, bool) = if is_in_label_look { (format.is_bold, format.is_italic) } else { rich.style_of(format) };
        let (is_own_bold, is_own_italic): (bool, bool) = face.map_or((false, false), |face| face.own_style(is_bold, is_italic));
        FormatLook { face, has_own_font, is_own_bold: is_own_bold || (is_in_label_look && label.is_own_bold), is_own_italic: is_own_italic || (is_in_label_look && label.is_own_italic) }
    }
}

/// The faces a rich text's glyphs may come from and still be settled
/// (`ParleyParts::is_settled`): the label's and each format's. None when
/// the label has no face.
fn rich_faces(rich: &RichInLabel<'_>, faces: &HashMap<String, Face>, default: &Option<Face>) -> Vec<FaceId> {
    let Some(label_face) = face_in(faces, default, face_of(rich.font)) else { return Vec::new() };
    let mut ids: Vec<FaceId> = vec![label_face.id];
    for format in rich.rich.formats() {
        if rich.has_own_font(format)
            && let Some(face) = face_in(faces, default, rich.face_of(format))
        {
            ids.push(face.id);
        }
    }
    ids
}

/// How tall a capital letter is, in px, in the words around byte `at`
/// of `rich`: in the label's face `face`, at the size of the format
/// that holds the byte.
///
/// Needed by a task's box, which stands beside those words
/// (`ParleyParts::build_rich`).
#[cold]
#[inline(never)]
fn cap_height_at(rich: &RichInLabel<'_>, face: Option<&Face>, at: usize) -> f32 {
    let metrics: FaceMetrics = face.map_or(FaceMetrics::FALLBACK, |face| face.metrics);
    let size: TextPx = rich.rich.spans().find(|(bytes, _)| bytes.contains(&at)).map_or(rich.size, |(_, format)| rich.size_of(rich.rich.format(format)));
    metrics.cap_height / metrics.units_per_em * size.font_size.0
}

/// A font's vertical metrics as its file carries them, or
/// `FaceMetrics::FALLBACK` when the file has none.
///
/// Needed because the line height comes from them, not from a constant
/// fitted to one size.
fn face_metrics(data: &[u8], index: u32) -> FaceMetrics {
    FontRef::from_index(data, index as usize)
        .map(|font| {
            let m = font.metrics(&[]);
            let units_per_em: f32 = m.units_per_em as f32;
            FaceMetrics { ascent: m.ascent, descent: m.descent, units_per_em, cap_height: if m.cap_height > 0.0 { m.cap_height } else { units_per_em * 0.7 } }
        })
        .filter(|m| m.units_per_em > 0.0 && m.ascent > 0.0)
        .unwrap_or(FaceMetrics::FALLBACK)
}

/// How wide a space of the font in `data` is, in ems; a quarter for a font
/// that has none.
fn space_ems(data: &[u8], index: u32) -> f32 {
    FontRef::from_index(data, index as usize)
        .map(|font| font.glyph_metrics(&[]).advance_width(font.charmap().map(' ')) / f32::from(font.metrics(&[]).units_per_em))
        .filter(|width| width.is_finite() && *width > 0.0)
        .unwrap_or(0.25)
}

/// A tab goes to the next of these columns: 4 letters apart, as VS Code
/// shows a file that says nothing else.
const TAB_COLUMNS: usize = 4;

/// Each tab of `text` that is wider than one space: its byte, and how many
/// spaces more.
///
/// Needed because `parley` has no tab stops: a tab is laid out as a space
/// (`build`) with this room after it, so code keeps the steps its tabs
/// make. A tab stays one letter, so a selection and a copy have the tab.
///
/// Gotcha: a column is a letter, counted from the line's start. That is
/// exact in a font whose letters are all one width, and for the tabs a line
/// starts with in any font. A tab after words in another font ends where
/// those letters would have, not under the tab of the line above.
fn tab_rooms(text: &str) -> impl Iterator<Item = (usize, usize)> {
    let mut column: usize = 0;
    text.char_indices().filter_map(move |(at, letter)| {
        if letter == '\n' {
            column = 0;
            return None;
        }
        let more: usize = if letter == '\t' { TAB_COLUMNS - 1 - column % TAB_COLUMNS } else { 0 };
        column += 1 + more;
        (more > 0).then_some((at, more))
    })
}

/// How wide the mark of a selected line break is, of its letters' height.
const LINE_BREAK_MARK: f32 = 0.25;

/// The width of `line` as a label counts it: without the space a
/// wrapped line ends on, with the spaces a paragraph ends on.
fn line_width<B: Brush>(line: &Line<'_, B>) -> f32 {
    let metrics = line.metrics();
    match line.break_reason() {
        BreakReason::Regular | BreakReason::Emergency => metrics.advance - metrics.hanging_advance,
        BreakReason::None | BreakReason::Explicit => metrics.advance,
    }
}

/// Calls `each` with where the letters of `line` that are in one of `ranges`
/// start and end, in pixels from the line's first letter: once for letters of
/// one range side by side. `ranges` are bytes of the letters laid out, in
/// their order, none over another.
///
/// Needed so the thousands of places of a word in one long line are found in
/// one walk along it.
///
/// A line break that a range holds shows as a narrow mark after the line, so
/// a selected empty line is seen.
fn places_in_line<B: Brush>(line: &Line<'_, B>, ranges: &[Range<usize>], mut each: impl FnMut(f32, f32)) {
    let mut x: f32 = 0.0;
    // The range of the letters being walked over, and where those start.
    let mut open: Option<(usize, f32)> = None;
    let mut close = |open: Option<(usize, f32)>, x: f32| {
        if let Some((_, from)) = open.filter(|(_, from)| *from != x) {
            each(from, x);
        }
    };
    let range_of = |cluster_end: usize| {
        // A letter of several bytes is in the range its last byte is in.
        let at: usize = ranges.partition_point(|bytes| bytes.end < cluster_end);
        ranges.get(at).filter(|bytes| bytes.start < cluster_end).map(|_| at)
    };
    for cluster in line.runs().flat_map(|run| run.visual_clusters()) {
        let range: Option<usize> = range_of(cluster.text_range().end);
        if range != open.map(|(range, _)| range) {
            close(open, x);
            open = range.map(|range| (range, x));
        }
        x += cluster.advance();
    }
    if line.break_reason() == BreakReason::Explicit
        && let Some(range) = range_of(line.text_range().end)
    {
        if open.map(|(open, _)| open) != Some(range) {
            close(open, x);
            open = Some((range, x));
        }
        x += line.runs().last().map_or(0.0, |run| run.font_metrics().ascent + run.font_metrics().descent) * LINE_BREAK_MARK;
    }
    close(open, x);
}

/// How far right a draw puts `line` in a box `box_w` wide with `halign`
/// (`make_rich_line`): 0 start, 1 center, 2 end.
fn line_shift<B: Brush>(line: &Line<'_, B>, box_w: Px, halign: u8) -> f32 {
    let width: f32 = line_width(line);
    match halign {
        1 => ((box_w.0 - width) / 2.0).max(0.0),
        2 => (box_w.0 - width).max(0.0),
        _ => 0.0,
    }
}

/// A point of a drawn rich text, in pixels from the text's top left, in
/// `layout`'s coordinates: the line it is on moved back by its `halign`
/// shift (`line_shift`) and to its start (`line_start`), and down by the
/// half line gap a draw moves every line up by (`make_rich_line`).
fn to_layout(layout: &Layout<RunFormat>, size: TextPx, box_w: Px, halign: u8, x: Px, y: Px) -> (f32, f32) {
    let layout_y: f32 = y.0 + size.line_gap.0 / 2.0;
    let is_rtl: bool = layout.is_rtl();
    let line: Option<Line<'_, RunFormat>> = layout.lines().find(|line| layout_y < line.metrics().block_max_coord).or_else(|| layout.lines().last());
    let left: f32 = line.map_or(0.0, |line| line_shift(&line, box_w, halign) - line_start(&line, is_rtl));
    (x.0 - left, layout_y)
}

/// Where the first letter of `line` starts, in the layout's coordinates;
/// `is_rtl`: the paragraph runs right to left.
///
/// In such a paragraph the space a wrapped line ends on hangs off the
/// line's LEFT end, so the line's letters start that space further
/// right: the hanging space is left out of the start as it is out of
/// `line_width`.
fn line_start<B: Brush>(line: &Line<'_, B>, is_rtl: bool) -> f32 {
    let metrics = line.metrics();
    let hanging: f32 = if is_rtl { metrics.advance - line_width(line) } else { 0.0 };
    metrics.offset + metrics.inline_min_coord + hanging
}

/// The whole pixel and the quarter of a pixel (0 to 3) a glyph at
/// `position` is drawn at: the nearest quarter.
///
/// Needed so a glyph is rasterized at 4 places across a pixel, not at
/// every fraction a line of text puts it at.
fn quarter_pixel(position: f32) -> (i32, u8) {
    let whole: i32 = position as i32;
    let part: f32 = position - whole as f32;
    if position.is_sign_negative() {
        if part > -0.125 {
            (whole, 0)
        } else if part > -0.375 {
            (whole - 1, 3)
        } else if part > -0.625 {
            (whole - 1, 2)
        } else if part > -0.875 {
            (whole - 1, 1)
        } else {
            (whole - 1, 0)
        }
    } else if part < 0.125 {
        (whole, 0)
    } else if part < 0.375 {
        (whole, 1)
    } else if part < 0.625 {
        (whole, 2)
    } else if part < 0.875 {
        (whole, 3)
    } else {
        (whole + 1, 0)
    }
}

/// One glyph of a laid-out line (`for_each_glyph`).
struct PlacedGlyph {
    glyph: Glyph,
    /// The bytes of the text the glyph stands for.
    cluster: Range<usize>,
}

/// Calls `each` with every glyph of `line`, left to right, at its place
/// in the layout.
fn for_each_glyph<B: Brush>(line: &Line<'_, B>, mut each: impl FnMut(PlacedGlyph)) {
    for item in line.items() {
        let PositionedLayoutItem::GlyphRun(glyph_run) = item else { continue };
        let run: &Run<'_, B> = glyph_run.run();
        let mut placed = glyph_run.positioned_glyphs();
        // The run's clusters hold the same glyphs in the same order:
        // they tell which text each glyph stands for.
        for cluster in run.visual_clusters() {
            let range: Range<usize> = cluster.text_range();
            for _ in cluster.glyphs() {
                let Some(glyph) = placed.next() else { return };
                each(PlacedGlyph { glyph, cluster: range.clone() });
            }
        }
    }
}

/// The places of `line`'s glyphs, appended to `glyphs`, each naming its
/// font by its number in `fonts`. `is_rtl`: the paragraph runs right to
/// left.
///
/// Returns the line's place; its glyphs start where `glyphs` ended.
fn place_line<B: RunBrush>(line: &Line<'_, B>, is_rtl: bool, fonts: &mut RunFonts, glyphs: &mut Vec<GlyphPlace>) -> LinePlace {
    let start: f32 = line_start(line, is_rtl);
    let first_glyph: usize = glyphs.len();
    let (mut ascent, mut descent): (f32, f32) = (0.0, 0.0);
    // One walk of the line's runs: each walk costs a scan of its
    // clusters inside `parley`.
    for item in line.items() {
        let PositionedLayoutItem::GlyphRun(glyph_run) = item else {
            // Only a rich text has boxes (`build_rich`): a plain text's
            // loop is compiled with no code for one.
            if B::IS_RICH
                && let PositionedLayoutItem::InlineBox(placed) = &item
            {
                push_line_box(glyphs, placed, start, line.metrics().baseline);
            }
            continue;
        };
        let run: &Run<'_, B> = glyph_run.run();
        let metrics = run.font_metrics();
        ascent = ascent.max(metrics.ascent);
        descent = descent.max(metrics.descent);
        let font: u32 = fonts.number_of(run);
        let baseline: f32 = glyph_run.baseline();
        let format: RunFormat = if B::IS_RICH { glyph_run.style().brush.format() } else { 0 };
        let mut placed = glyph_run.positioned_glyphs();
        if !fonts.is_color(font) {
            // Only an emoji painter reads the text a glyph stands for.
            for glyph in placed {
                glyphs.push(GlyphPlace { x: glyph.x - start, y: glyph.y - baseline, cluster_start: 0, cluster_len: 0, id: glyph.id as u16, font: font as u16, format });
            }
            continue;
        }
        // The run's clusters hold the same glyphs in the same order:
        // they tell which text each glyph stands for.
        'run: for cluster in run.visual_clusters() {
            let range: Range<usize> = cluster.text_range();
            for _ in cluster.glyphs() {
                let Some(glyph) = placed.next() else { break 'run };
                glyphs.push(GlyphPlace { x: glyph.x - start, y: glyph.y - baseline, cluster_start: range.start as u32, cluster_len: (range.end - range.start).min(u16::MAX as usize) as u16, id: glyph.id as u16, font: font as u16, format });
            }
        }
    }
    let baseline: f32 = if B::IS_RICH { line.metrics().baseline } else { 0.0 };
    LinePlace { width: line_width(line), ascent, descent, baseline, first_glyph: first_glyph as u32, glyph_count: (glyphs.len() - first_glyph) as u32 }
}

/// Adds a box in a line to its line's glyphs, as a glyph of `BOX_FONT`:
/// `placed` by `parley`, the line starting at `start` with its baseline
/// at `baseline`.
///
/// Kept out of `place_line`'s loop: every line of every text passes it,
/// and boxes are rare.
#[cold]
#[inline(never)]
fn push_line_box(glyphs: &mut Vec<GlyphPlace>, placed: &parley::PositionedInlineBox, start: f32, baseline: f32) {
    glyphs.push(GlyphPlace { x: placed.x - start, y: placed.y - baseline, cluster_start: placed.width.to_bits(), cluster_len: 0, id: placed.id as u16, font: BOX_FONT, format: 0 });
}

/// The places of every line of `layout`, whose lines were broken at
/// `at`, added to `lines` and their glyphs to `glyphs`
/// (`ParleyParts::places`).
///
/// Needed as one body for a plain text's lay-out and a rich text's
/// (`KeptParley`).
///
/// Returns where the lines were broken, and their heights added up for
/// a rich text's lay-out (0 for a plain one: nothing reads it).
fn place_lines<B: RunBrush>(layout: &Layout<B>, at: Option<Px>, fonts: &mut RunFonts, lines: &mut Vec<LinePlace>, glyphs: &mut Vec<GlyphPlace>) -> (Breaks, f32) {
    let mut breaks: Breaks = Breaks { at, widest: 0.0, is_any_wrapped: false };
    let is_rtl: bool = layout.is_rtl();
    for line in layout.lines() {
        breaks.note_line(&line);
        let place: LinePlace = place_line(&line, is_rtl, fonts, glyphs);
        lines.push(place);
    }
    (breaks, if B::IS_RICH { layout.height() } else { 0.0 })
}

/// The letters of `text` that `layout` drew as boxes, in the text's
/// order (`ParleyParts::families_of_missing_letters`).
///
/// Needed as one body for a plain text's lay-out and a rich text's
/// (`KeptParley`).
fn missing_letters<B: Brush>(layout: &Layout<B>, text: &str) -> Vec<char> {
    let mut letters: Vec<char> = Vec::new();
    for line in layout.lines() {
        for_each_glyph(&line, |placed| {
            if placed.glyph.id == 0 {
                letters.extend(text[placed.cluster.clone()].chars());
            }
        });
    }
    letters
}

impl TextEngine {
    /// An engine with a program's page fonts. `fonts`: (key as the .gogo
    /// names it, a TTF/OTF file's bytes). The first is the default face.
    ///
    /// Bytes are a `Vec<u8>` (a file read; it moves in) or a
    /// `&'static [u8]` (`include_bytes!`; it stays where it is). Neither
    /// is copied.
    pub fn new<'k, B: Into<Cow<'static, [u8]>>>(fonts: impl IntoIterator<Item = (&'k str, B)>) -> TextEngine {
        let mut parley: ParleyParts = ParleyParts::new();
        let mut faces: HashMap<String, Face> = HashMap::new();
        let mut default_face: Option<Face> = None;
        for (key, bytes) in fonts {
            let Some(face) = parley.register(bytes.into()) else { continue };
            if default_face.is_none() {
                parley.default_family = Some(face.family.clone());
                default_face = Some(face.clone());
            }
            faces.insert(key.to_string(), face);
        }
        TextEngine {
            parley,
            fixed_pitches: crate::fixed_pitch::FixedPitches::default(),
            faces,
            default_face,
            letters: Atlas::new(ATLAS_PAGE_SIDE, 1),
            slots: HashMap::new(),
            emoji: Atlas::new(COLOR_ATLAS_PAGE_SIDE, 4),
            color_slots: HashMap::new(),
            host_slots: HashMap::new(),
            host_color_glyph_painter: None,
            system_loaded: false,
            system_families: Vec::new(),
            frame: 0,
            measure_cache: HashKeyed::default(),
            shape_cache: HashKeyed::default(),
            layouts: HashKeyed::default(),
            short_texts: HashKeyed::default(),
            text_groups: HashKeyed::default(),
            layouts_changes: 0,
            is_laying_out_whole: false,
            layout_text_bytes: 0,
            room_own: Vec::new(),
            room_old: Vec::new(),
            big_glyphs: HashMap::new(),
            outlines: Default::default(),
            big_glyph_bytes: 0,
            big_glyph_clock: 0,
            big_glyphs_checked_at: 0,
            work: TextWork::default(),
            place_glyphs: Vec::new(),
            place_rects: Vec::new(),
        }
    }

    /// An engine with no font: text draws once a face is added
    /// (`add_face`), and there is no default face for a key no face is
    /// under.
    ///
    /// Needed for a test or a host that draws no text, or adds every
    /// font later.
    pub fn without_fonts() -> TextEngine {
        TextEngine::new(std::iter::empty::<(&str, Vec<u8>)>())
    }

    /// Test only: lays every long text out whole, as one group
    /// (`GROUPS_FROM_BYTES`).
    ///
    /// Needed by the tests that check a text cut into groups measures and
    /// draws as the same text laid out whole does.
    #[doc(hidden)]
    pub fn lay_out_long_texts_whole(&mut self) {
        self.is_laying_out_whole = true;
    }

    /// Adds a face that `font=` or a draw can name by `key`; `bytes` is a
    /// TTF/OTF file. An existing key keeps its face.
    ///
    /// Needed for fonts that are not page fonts: the ones a user picks
    /// from a list, or a file fetched after start.
    ///
    /// Bytes are a `Vec<u8>` (a file read; it moves in) or a
    /// `&'static [u8]` (`include_bytes!`; it stays where it is). Neither
    /// is copied.
    ///
    /// WARNING: parses the file now. Call it when the key is first
    /// needed, not at start.
    ///
    /// Returns the key to write on a node (`gogo_ui::Runtime::set_font`),
    /// or `None` when the bytes hold no face.
    pub fn add_face(&mut self, key: &str, bytes: impl Into<Cow<'static, [u8]>>) -> Option<FontKey> {
        if !self.faces.contains_key(key) {
            let face = self.parley.register(bytes.into())?;
            self.faces.insert(key.to_string(), face);
        }
        Some(FontKey::of_face_in_engine(key))
    }

    /// The face under `key` draws every text that names none from here on.
    /// Nothing happens for a key no face is under.
    ///
    /// Needed by a program whose pages are built again while it runs, and name
    /// another font first (`new`).
    pub fn set_default_face(&mut self, key: &str) {
        let Some(face) = self.faces.get(key) else { return };
        if self.parley.default_family.as_ref() == Some(&face.family) {
            return;
        }
        self.parley.default_family = Some(face.family.clone());
        self.default_face = Some(face.clone());
        self.fixed_pitches = crate::fixed_pitch::FixedPitches::default();
        self.forget_all_texts();
    }

    /// The one OS font scan: the OS's fonts join the engine's, and their
    /// family names become `system_families`. A second call does
    /// nothing.
    ///
    /// Needed for a font picker that lists the device's fonts, and for
    /// script fallback: a glyph no page font has is then looked up
    /// across the OS's fonts instead of drawing as a box.
    ///
    /// WARNING: hundreds of milliseconds on a phone. Call it when such a
    /// picker first opens, never at start. A host that needs the letters
    /// of one script adds that one file instead
    /// (`add_fallback_font_file`), and scans only when the file is
    /// missing.
    ///
    /// Returns the family count.
    pub fn load_system_fonts(&mut self) -> usize {
        if self.system_loaded {
            return self.system_families.len();
        }
        self.system_loaded = true;
        self.system_families = self.parley.load_system_fonts();
        self.parley.asked = None;
        self.forget_unsettled_texts();
        self.system_families.len()
    }

    /// One font FILE joins the engine as a fallback: a glyph no page
    /// font has is then looked up in it. Mapped, not copied (a .ttc adds
    /// every font it holds).
    ///
    /// Needed so that a language in another script costs ONE file, not
    /// the whole OS scan: Roboto has no Arabic letters, so an Arabic page
    /// draws every label as a row of boxes until the phone's Arabic font
    /// (Noto Naskh Arabic) is added here.
    ///
    /// The file's fonts get no key, so `font=` cannot name them. The
    /// kept measure and shape of a label measured as boxes are dropped,
    /// because they are wrong now (`forget_unsettled_texts`); the atlas
    /// and its glyphs stay.
    ///
    /// Returns false when the file is missing, unreadable, or holds no
    /// font.
    pub fn add_fallback_font_file(&mut self, path: &Path) -> bool {
        if !self.parley.add_fallback_font_file(path) {
            return false;
        }
        self.parley.asked = None;
        self.forget_unsettled_texts();
        true
    }

    /// Whether any loaded font (page fonts, fallback files, the OS scan)
    /// has a glyph for `ch`. Opens every font file on the way: a
    /// load-time or test answer, never per frame.
    pub fn has_glyph(&mut self, ch: char) -> bool {
        self.parley.has_glyph(ch)
    }

    /// A face `key` names from the OS family `family` (one of
    /// `system_families`): its regular member when it has one.
    ///
    /// Returns the key to write on a node, or `None` for an unknown
    /// family.
    pub fn add_system_face(&mut self, key: &str, family: &str) -> Option<FontKey> {
        if !self.faces.contains_key(key) {
            let face = self.parley.system_face(family)?;
            self.faces.insert(key.to_string(), face);
        }
        Some(FontKey::of_face_in_engine(key))
    }

    /// The language text is shaped for (a BCP-47 tag: `de`, `bn-IN`).
    /// Line breaking and script fallback follow it, so this moves with
    /// the string table (`gogo_ui::Locale`). Drops the kept measures,
    /// shapes and lay-outs; the atlas and its glyphs stay. A load-time
    /// call, not per frame.
    pub fn set_locale(&mut self, bcp47: &str) {
        if self.parley.locale == bcp47 {
            return;
        }
        self.parley.locale = bcp47.to_string();
        self.parley.language = Language::parse(bcp47).ok();
        self.forget_all_texts();
    }

    /// Drops the kept measures, shapes and lay-outs; the atlas and its glyphs
    /// stay.
    fn forget_all_texts(&mut self) {
        self.parley.asked = None;
        self.measure_cache.clear();
        self.shape_cache.clear();
        self.layouts.clear();
        self.layouts_changes += 1;
        self.forget_short_texts();
        self.layout_text_bytes = 0;
    }

    /// Drops every short text's places and empties their buffers.
    fn forget_short_texts(&mut self) {
        self.short_texts.clear();
        self.parley.short_lines.clear();
        self.parley.short_glyphs.clear();
    }

    /// Lays a long text, or one of its groups, out into
    /// `self.parley.layout`, its lines broken at `max_width`
    /// (`ParleyParts::build`), in the face `face_key` names (`laid_key`),
    /// reading in `direction`.
    ///
    /// Breaks inside a word wider than a width too: a kept lay-out's
    /// lines may be broken at any width later.
    ///
    /// Returns whether the text is settled (`ParleyParts::is_settled`).
    fn lay_out(&mut self, text: &str, size: TextPx, max_width: Option<Px>, face_key: Option<&str>, direction: BaseDirection, rich: Option<&RichInLabel<'_>>) -> bool {
        if let Some(rich) = rich {
            return self.parley.lay_out_rich(rich, &self.faces, &self.default_face, max_width.map(|width| width.0), true);
        }
        // Not `self.face`: the face is read while `self.parley` is
        // written.
        let face: LaidFace<'_> = LaidFace { letter_spacing: size.letter_spacing.0, ..LaidFace::of(&self.faces, &self.default_face, face_key) };
        let line_height: Px = face.face.map_or(FaceMetrics::FALLBACK, |face| face.metrics).line_height(size);
        // `parley` takes plain numbers: device pixels here.
        self.parley.lay_out(text, size.font_size.0, line_height.0, max_width.map(|width| width.0), face, true, direction)
    }

    /// The lay-out of `text`, its lines broken as `lines` asks. Used by
    /// every measure and shape that the engine has no kept answer for.
    ///
    /// Needed so a text is laid out once, whoever asks first: what the
    /// engine kept of it is handed out as it is when its lines are the
    /// ones asked for (`Breaks::answers`). Else a long text's lines are
    /// broken again, and a short text, which keeps no `parley` lay-out
    /// (`TextPlaces`), is laid out again.
    ///
    /// `needs_narrowest`: the caller reads the narrowest width a short
    /// text folds to (`TextPlaces::narrowest`). A short text that does
    /// not know it yet is laid out again for it, at the width it was.
    ///
    /// The caller hands it back with `give_back`.
    ///
    /// `key`: the text's `layout_key`; `face_key`: its face (`laid_key`);
    /// `rich`: the rich text `text` is the letters of, whose key `key` is
    /// (`rich_keys`).
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn take_text(&mut self, key: u64, text: &str, size: TextPx, face_key: Option<&str>, lines: Lines, needs_narrowest: bool, rich: Option<&RichInLabel<'_>>) -> TakenText {
        if text.len() >= LAYOUT_KEPT_FROM_BYTES {
            return TakenText::Long(self.take_long(key, text, size, face_key, lines, rich));
        }
        TakenText::Places(self.short_text(key, text, size, face_key, lines, needs_narrowest, rich))
    }

    /// `take_text` for a short text (`LAYOUT_KEPT_FROM_BYTES`): its kept
    /// places, or the places of a new lay-out, which the engine keeps.
    ///
    /// Needed apart from `take_text` by the measures: they read a short
    /// text's places as they are, with no `TakenText` made and moved
    /// around them.
    #[allow(clippy::too_many_arguments)]
    fn short_text(&mut self, key: u64, text: &str, size: TextPx, face_key: Option<&str>, lines: Lines, needs_narrowest: bool, rich: Option<&RichInLabel<'_>>) -> TextPlaces {
        let mut width: Option<Px> = lines.width();
        let mut narrowest: Option<f32> = None;
        if let Some(kept) = self.short_texts.get(&key).copied() {
            let is_answer: bool = match lines {
                Lines::At(width) => kept.breaks.answers(width),
                Lines::AsKept => true,
            };
            if is_answer && (!needs_narrowest || kept.narrowest.is_some()) {
                return kept;
            }
            if let Lines::AsKept = lines {
                width = kept.breaks.at;
            }
            narrowest = kept.narrowest;
        }
        // Before the places are added: dropping them empties the buffers.
        if self.short_texts.len() >= CACHE_CAP || self.parley.short_glyphs.len() >= SHORT_TEXT_GLYPHS_KEPT {
            self.forget_short_texts();
        }
        if self.short_texts.capacity() == 0 {
            self.short_texts.reserve(SHORT_TEXT_GLYPHS_AT_START / 16);
        }
        let started: Instant = Instant::now();
        // Not `self.face`: the face is read while `self.parley` is
        // written.
        let face: LaidFace<'_> = LaidFace { letter_spacing: size.letter_spacing.0, ..LaidFace::of(&self.faces, &self.default_face, face_key) };
        let line_height: Px = face.face.map_or(FaceMetrics::FALLBACK, |face| face.metrics).line_height(size);
        let mut places: TextPlaces = match rich {
            Some(rich) => self.parley.lay_out_places_rich(rich, &self.faces, &self.default_face, width, width.is_some()),
            None => self.parley.lay_out_places(text, size.font_size.0, line_height.0, width, face, width.is_some()),
        };
        self.parley.widen_to_lines_look(&mut places.breaks);
        // A wrapping text's narrowest width costs about 1 % of its
        // lay-out, and a wrapping label that fills its row asks for it
        // right after its measure.
        if narrowest.is_none() && (needs_narrowest || width.is_some()) {
            narrowest = Some(if rich.is_some() { self.parley.rich_layout.calculate_content_widths().min } else { self.parley.layout.calculate_content_widths().min });
        }
        places.narrowest = narrowest;
        self.short_texts.insert(key, places);
        self.work.texts_laid_out += 1;
        self.work.seconds_laying_out += started.elapsed().as_secs_f32();
        places
    }

    /// Hands a lay-out back to the engine (`take_text`). A short text's
    /// places, and a long text's lay-outs, stayed where they are kept.
    pub(crate) fn give_back(&mut self, taken: TakenText) {
        if let TakenText::Long(long) = taken {
            self.give_back_long(long);
        }
    }

    /// `take_text` for a long text (`LAYOUT_KEPT_FROM_BYTES`): its groups
    /// (`GROUPS_FROM_BYTES`), a kept group's lines broken again when they
    /// are not the ones asked for, a group not kept laid out.
    ///
    /// A rich text is one group, however long: its runs are not cut.
    ///
    /// The caller hands it back with `give_back_long`.
    fn take_long(&mut self, key: u64, text: &str, size: TextPx, face_key: Option<&str>, lines: Lines, rich: Option<&RichInLabel<'_>>) -> LongText {
        let mut groups: Groups = if text.len() < GROUPS_FROM_BYTES || self.is_laying_out_whole || rich.is_some() {
            Groups::One(TextGroup { key, bytes: 0..text.len(), first_line: 0 })
        } else {
            match self.text_groups.remove(&key) {
                Some(cut) => {
                    let is_answer: bool = match lines {
                        Lines::At(width) => cut.breaks.answers(width),
                        Lines::AsKept => true,
                    };
                    if cut.checked_at == self.layouts_changes && is_answer {
                        return LongText { key, groups: Groups::Many(cut.groups), line_count: cut.line_count, breaks: cut.breaks, do_breaks_hold: true, is_settled: cut.is_settled };
                    }
                    Groups::Many(cut.groups)
                }
                None => {
                    self.work.texts_cut += 1;
                    Groups::Many(groups_of(text, size, face_key))
                }
            }
        };
        let width: Option<Px> = lines.width();
        let mut line_count: u32 = 0;
        let mut breaks: Breaks = Breaks { at: width, widest: 0.0, is_any_wrapped: false };
        let mut is_settled: bool = true;
        // The text's reading direction (`text_direction`), read when a
        // group of a text of several is laid out.
        let mut direction: Option<BaseDirection> = None;
        let mut is_room_made: bool = false;
        for index in 0..groups.as_slice().len() {
            let group_key: u64 = groups.as_slice()[index].key;
            let (group_lines, group_breaks, is_group_settled): (u32, Breaks, bool) = if let Some(kept) = self.layouts.get_mut(&group_key) {
                kept.used_in_frame = self.frame;
                if let Lines::At(width) = lines
                    && !kept.breaks.answers(width)
                {
                    if takes_lines_of_a_look(face_key, rich) {
                        let direction: BaseDirection = match groups {
                            Groups::One(_) => BaseDirection::Auto,
                            Groups::Many(_) => *direction.get_or_insert_with(|| text_direction(text)),
                        };
                        self.lay_out_group_again(group_key, &text[groups.as_slice()[index].bytes.clone()], size, width, face_key, direction, rich)
                    } else {
                        let started: Instant = Instant::now();
                        kept.layout.break_all_lines(width.map(|width| width.0));
                        kept.breaks = kept.layout.breaks(width);
                        self.layouts_changes += 1;
                        self.work.lines_broken_again += 1;
                        self.work.seconds_breaking_lines += started.elapsed().as_secs_f32();
                        (kept.layout.len() as u32, kept.breaks, kept.is_settled)
                    }
                } else {
                    (kept.layout.len() as u32, kept.breaks, kept.is_settled)
                }
            } else {
                if !is_room_made {
                    self.make_room_for(groups.as_slice(), index);
                    is_room_made = true;
                }
                let bytes: Range<usize> = groups.as_slice()[index].bytes.clone();
                let direction: BaseDirection = match groups {
                    Groups::One(_) => BaseDirection::Auto,
                    Groups::Many(_) => *direction.get_or_insert_with(|| text_direction(text)),
                };
                let started: Instant = Instant::now();
                let is_group_settled: bool = self.lay_out(&text[bytes.clone()], size, width, face_key, direction, rich);
                // A copy the size of the text: the engine's own layout keeps
                // its buffers for the next text.
                let layout: KeptParley = if rich.is_some() { KeptParley::Rich(self.parley.rich_layout.clone()) } else { KeptParley::Plain(self.parley.layout.clone()) };
                let mut group_breaks: Breaks = layout.breaks(width);
                self.parley.widen_to_lines_look(&mut group_breaks);
                let answer: (u32, Breaks, bool) = (layout.len() as u32, group_breaks, is_group_settled);
                self.layout_text_bytes += bytes.len();
                self.layouts.insert(group_key, KeptLayout { layout, breaks: group_breaks, is_settled: is_group_settled, text_bytes: bytes.len(), used_in_frame: self.frame });
                self.work.texts_laid_out += 1;
                self.work.seconds_laying_out += started.elapsed().as_secs_f32();
                answer
            };
            groups.as_mut_slice()[index].first_line = line_count;
            line_count += group_lines;
            breaks.widest = breaks.widest.max(group_breaks.widest);
            breaks.is_any_wrapped |= group_breaks.is_any_wrapped;
            is_settled &= is_group_settled;
        }
        LongText { key, groups, line_count, breaks, do_breaks_hold: matches!(lines, Lines::At(_)), is_settled }
    }

    /// Lays a kept group of a long text out again at `width`, in place of
    /// the lay-out kept under `group_key`: `text` is the group's.
    ///
    /// Needed for a text that takes another look's lines
    /// (`takes_lines_of_a_look`): its kept lay-out cannot break its own
    /// lines at a new width, because that look's lines are not kept
    /// with it.
    ///
    /// Returns the group's line count, its breaks and whether it is
    /// settled, as `take_long` reads them of a kept group.
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn lay_out_group_again(&mut self, group_key: u64, text: &str, size: TextPx, width: Option<Px>, face_key: Option<&str>, direction: BaseDirection, rich: Option<&RichInLabel<'_>>) -> (u32, Breaks, bool) {
        let started: Instant = Instant::now();
        let is_settled: bool = self.lay_out(text, size, width, face_key, direction, rich);
        let layout: KeptParley = if rich.is_some() { KeptParley::Rich(self.parley.rich_layout.clone()) } else { KeptParley::Plain(self.parley.layout.clone()) };
        let mut breaks: Breaks = layout.breaks(width);
        self.parley.widen_to_lines_look(&mut breaks);
        let answer: (u32, Breaks, bool) = (layout.len() as u32, breaks, is_settled);
        self.layouts.insert(group_key, KeptLayout { layout, breaks, is_settled, text_bytes: text.len(), used_in_frame: self.frame });
        self.layouts_changes += 1;
        self.work.texts_laid_out += 1;
        self.work.seconds_laying_out += started.elapsed().as_secs_f32();
        answer
    }

    /// Drops kept lay-outs before the groups of a long text that are not
    /// kept are laid out, when those would take the engine past
    /// `LAYOUTS_KEPT` or `LAYOUT_TEXT_BYTES_KEPT`: the ones used longest
    /// ago first (`KeptLayout::used_in_frame`), down to three quarters of
    /// each limit. `groups`: the text's groups, every one before
    /// `first_missing` kept.
    ///
    /// Needed so a text on screen keeps its lay-outs, however big: none a
    /// text used in this frame or the frame before is dropped
    /// (`kept_since_frame`). Dropped, a long text is laid out whole again
    /// at its next scroll, 220 ms for 1 MB on a PC, and two texts that
    /// pass the limits together lay each other out again at every new
    /// line. The text's own groups stay too: a long text edited at a key
    /// has all of them but one kept, from the text before.
    ///
    /// Down to three quarters so that texts laid out one after another at
    /// a limit walk the lay-outs once every few hundred, not at each.
    fn make_room_for(&mut self, groups: &[TextGroup], first_missing: usize) {
        let (mut missing, mut missing_bytes): (usize, usize) = (0, 0);
        for group in &groups[first_missing..] {
            if !self.layouts.contains_key(&group.key) {
                missing += 1;
                missing_bytes += group.bytes.len();
            }
        }
        if self.layouts.len() + missing <= LAYOUTS_KEPT && self.layout_text_bytes + missing_bytes <= LAYOUT_TEXT_BYTES_KEPT {
            return;
        }
        let kept_since: u64 = self.kept_since_frame();
        // A text drawn from its kept quads noted its use on its cut
        // alone (`note_drawn`): its groups take it here.
        for cut in self.text_groups.values() {
            if cut.used_in_frame >= kept_since {
                for group in &cut.groups {
                    if let Some(kept) = self.layouts.get_mut(&group.key) {
                        kept.used_in_frame = kept.used_in_frame.max(cut.used_in_frame);
                    }
                }
            }
        }
        let own: &mut Vec<u64> = &mut self.room_own;
        own.clear();
        own.extend(groups.iter().map(|group| group.key));
        own.sort_unstable();
        let old: &mut Vec<(u64, usize)> = &mut self.room_old;
        old.clear();
        // Room for every lay-out at once: grown a step at a time, the list
        // allocated about ten times on its way to a thousand.
        old.reserve(self.layouts.len());
        for (key, kept) in &self.layouts {
            if kept.used_in_frame < kept_since && own.binary_search(key).is_err() {
                old.push((kept.used_in_frame, kept.text_bytes));
            }
        }
        old.sort_unstable_by_key(|(frame, _)| *frame);
        let count_at_most: usize = (LAYOUTS_KEPT / 4 * 3).saturating_sub(missing);
        let bytes_at_most: usize = (LAYOUT_TEXT_BYTES_KEPT / 4 * 3).saturating_sub(missing_bytes);
        let (mut count, mut bytes): (usize, usize) = (self.layouts.len(), self.layout_text_bytes);
        // The last frame whose lay-outs go; every one of that frame goes.
        let mut dropped_to: Option<u64> = None;
        for (frame, text_bytes) in old.iter() {
            if count <= count_at_most && bytes <= bytes_at_most {
                break;
            }
            count -= 1;
            bytes -= text_bytes;
            dropped_to = Some(*frame);
        }
        let Some(dropped_to) = dropped_to else { return };
        self.layouts_changes += 1;
        let mut kept_bytes: usize = 0;
        self.layouts.retain(|key, kept| {
            let is_dropped: bool = kept.used_in_frame <= dropped_to && kept.used_in_frame < kept_since && own.binary_search(key).is_err();
            if !is_dropped {
                kept_bytes += kept.text_bytes;
            }
            !is_dropped
        });
        self.layout_text_bytes = kept_bytes;
    }

    /// The first frame whose uses keep a lay-out or a cut from being
    /// dropped: the frame before this one too, because a page's measures
    /// run before a renderer's `start_frame`. Before a first
    /// `start_frame`, none (`u64::MAX`).
    fn kept_since_frame(&self) -> u64 {
        if self.frame == 0 { u64::MAX } else { self.frame - 1 }
    }

    /// Hands a long text back to the engine (`take_long`): the cut of a
    /// text of several groups is kept for its next lay-out or measure
    /// (`CUT_TEXTS_KEPT`).
    fn give_back_long(&mut self, long: LongText) {
        if let Groups::Many(groups) = long.groups {
            let checked_at: u64 = if long.do_breaks_hold { self.layouts_changes } else { u64::MAX };
            let cut: KeptCut = KeptCut { groups, checked_at, line_count: long.line_count, breaks: long.breaks, is_settled: long.is_settled, used_in_frame: self.frame };
            self.keep_cut(long.key, cut);
        }
    }

    /// Keeps a long text's cut under its `layout_key`. Past
    /// `CUT_TEXTS_KEPT` cuts, the ones no text used in this frame or the
    /// frame before are dropped first.
    ///
    /// Needed so a text on screen keeps its cut: its draws from kept quads
    /// note their use there (`note_drawn`), and one that lost it is cut
    /// again.
    fn keep_cut(&mut self, key: u64, cut: KeptCut) {
        if self.text_groups.len() >= CUT_TEXTS_KEPT {
            let kept_since: u64 = self.kept_since_frame();
            self.text_groups.retain(|_, cut| cut.used_in_frame >= kept_since);
        }
        self.text_groups.insert(key, cut);
    }

    /// Notes that a text was drawn from its kept quads in this frame: the
    /// lay-outs its quads were made of count as used (`make_room_for`).
    /// `key`: the text's `layout_key`; `face_key`: its face (`face_of`).
    ///
    /// Needed because such a draw reads no lay-out: a text that shows
    /// unmoved for frames would look unused, lose its lay-outs to a
    /// status line laid out elsewhere, and be laid out whole at its next
    /// scroll.
    ///
    /// A text of groups notes its use on its cut, one lookup, not on each
    /// group. One whose cut was dropped is cut again. `is_rich`: a rich
    /// text, one group however long (`take_long`).
    pub(crate) fn note_drawn(&mut self, key: u64, text: &str, size: TextPx, face_key: Option<&str>, is_rich: bool) {
        if text.len() < LAYOUT_KEPT_FROM_BYTES || self.frame == 0 {
            return;
        }
        if text.len() < GROUPS_FROM_BYTES || self.is_laying_out_whole || is_rich {
            if let Some(kept) = self.layouts.get_mut(&key) {
                kept.used_in_frame = self.frame;
            }
            return;
        }
        if let Some(cut) = self.text_groups.get_mut(&key) {
            cut.used_in_frame = self.frame;
            return;
        }
        self.work.texts_cut += 1;
        let groups: Vec<TextGroup> = groups_of(text, size, face_key);
        // No call checked it: the next one walks its groups (`take_long`).
        let cut: KeptCut = KeptCut { groups, checked_at: u64::MAX, line_count: 0, breaks: Breaks { at: None, widest: 0.0, is_any_wrapped: false }, is_settled: false, used_in_frame: self.frame };
        self.keep_cut(key, cut);
    }

    /// Width and height in device pixels.
    pub fn measure(&mut self, text: &str, size: TextPx, max_width: Option<Px>, font: Option<&str>) -> SizePx {
        self.measured(text, size, max_width, font).size
    }

    /// The kept measure of `text` at `max_width`: its size and its line
    /// count. Measures the text when none is kept.
    pub(crate) fn measured(&mut self, text: &str, size: TextPx, max_width: Option<Px>, font: Option<&str>) -> KeptMeasure {
        let face_key: Option<&str> = laid_key(&self.faces, &self.default_face, font);
        self.measured_keyed(layout_key(text, size, face_key), text, size, max_width, face_key, None)
    }

    /// `measured`, with the text's `layout_key` and its face (`laid_key`)
    /// known: a caller that has them hashes the text once. `rich`: as
    /// `take_text` takes it.
    pub(crate) fn measured_keyed(&mut self, text_key: u64, text: &str, size: TextPx, max_width: Option<Px>, face_key: Option<&str>, rich: Option<&RichInLabel<'_>>) -> KeptMeasure {
        let key: u64 = key_with(text_key, width_bits(max_width));
        if let Some(kept) = self.measure_cache.get(&key) {
            return *kept;
        }
        // The lines' heights added up: read for a rich text, whose lines
        // are as tall as their runs need.
        let (w, lines, height, is_settled): (f32, u32, f32, bool) = if text.len() < LAYOUT_KEPT_FROM_BYTES {
            let places: TextPlaces = self.short_text(text_key, text, size, face_key, Lines::At(max_width), false, rich);
            (places.breaks.widest, places.line_count, places.height, places.is_settled)
        } else {
            let long: LongText = self.take_long(text_key, text, size, face_key, Lines::At(max_width), rich);
            let height: f32 = if rich.is_some() { long.groups.as_slice().iter().filter_map(|group| self.layouts.get(&group.key)).map(|kept| kept.layout.height()).sum() } else { 0.0 };
            let answer: (f32, u32, f32, bool) = (long.breaks.widest, long.line_count, height, long.is_settled);
            self.give_back_long(long);
            answer
        };
        let h: Px = match rich {
            // No gap below the last line, as `block_height` counts it.
            Some(_) => Px((height - size.line_gap.0).max(0.0)),
            None => face_in(&self.faces, &self.default_face, face_key).map_or(FaceMetrics::FALLBACK, |face| face.metrics).block_height(size, lines as f32),
        };
        let kept: KeptMeasure = KeptMeasure { size: SizePx { w: Px(w.ceil()), h }, lines, is_settled };
        if self.measure_cache.len() >= CACHE_CAP {
            self.measure_cache.clear();
        }
        self.measure_cache.insert(key, kept);
        kept
    }

    /// The narrowest `text` folds to, in device pixels: the width of its
    /// longest word, with lines ending only where a word ends.
    ///
    /// Needed because `measure` at a wrap width of 0 breaks between
    /// letters and answers one letter's width; a wrapping label sized by
    /// that wraps one letter per line.
    pub fn narrowest_wrap(&mut self, text: &str, size: TextPx, font: Option<&str>) -> Px {
        // The answer shares the measure cache under a key of its own: a
        // text alignment no `measure` asks with (it asks with 0).
        let face_key: Option<&str> = laid_key(&self.faces, &self.default_face, font);
        let text_key: u64 = layout_key(text, size, face_key);
        let key: u64 = key_with(text_key, NARROWEST_WRAP_KEY);
        if let Some(kept) = self.measure_cache.get(&key) {
            return kept.size.w;
        }
        // Read from the text's one lay-out, however its lines are
        // broken: the widest run of letters with no place between them
        // where a line may end, the spaces a line would end on left out.
        self.narrowest_keyed(text_key, text, size, face_key, None)
    }

    /// `narrowest_wrap`, with the text's key and face known; `rich`: as
    /// `take_text` takes it.
    fn narrowest_keyed(&mut self, text_key: u64, text: &str, size: TextPx, face_key: Option<&str>, rich: Option<&RichInLabel<'_>>) -> Px {
        let key: u64 = key_with(text_key, NARROWEST_WRAP_KEY);
        if let Some(kept) = self.measure_cache.get(&key) {
            return kept.size.w;
        }
        let (w, is_settled): (f32, bool) = if text.len() < LAYOUT_KEPT_FROM_BYTES {
            let places: TextPlaces = self.short_text(text_key, text, size, face_key, Lines::AsKept, true, rich);
            (places.narrowest.unwrap_or(0.0), places.is_settled)
        } else {
            let long: LongText = self.take_long(text_key, text, size, face_key, Lines::AsKept, rich);
            // The widest of the groups' own: no word reaches from one
            // paragraph into the next.
            let narrowest: f32 = long.groups.as_slice().iter().filter_map(|group| self.layouts.get(&group.key)).map(|kept| kept.layout.narrowest()).fold(0.0, f32::max);
            let answer: (f32, bool) = (narrowest, long.is_settled);
            self.give_back_long(long);
            answer
        };
        let w: Px = Px(w.ceil());
        if self.measure_cache.len() >= CACHE_CAP {
            self.measure_cache.clear();
        }
        self.measure_cache.insert(key, KeptMeasure { size: SizePx { w, h: Px::ZERO }, lines: 0, is_settled });
        w
    }

    /// How far under the top of `text`, measured at `max_width`, the letters
    /// of its first line stand, in whole device pixels: where `shape_into`
    /// puts them. With no letter in the line, where one would stand.
    ///
    /// Needed to put texts of different sizes on one line
    /// (`gogo_ui::layout::TextMeasure::first_baseline`).
    pub fn first_baseline(&mut self, text: &str, size: TextPx, max_width: Option<Px>, font: Option<&str>) -> Px {
        let face_key: Option<&str> = laid_key(&self.faces, &self.default_face, font);
        self.first_baseline_keyed(layout_key(text, size, face_key), text, size, max_width, face_key, None)
    }

    /// `first_baseline` for a rich text.
    pub fn first_baseline_rich(&mut self, rich: RichInLabel<'_>, max_width: Option<Px>) -> Px {
        let (text_key, _): (u64, u64) = rich_keys(&rich, &self.faces, &self.default_face);
        self.first_baseline_keyed(text_key, rich.rich.text(), rich.size, max_width, face_of(rich.font), Some(&rich))
    }

    /// `first_baseline`, with the text's key and face known; `rich`: as
    /// `take_text` takes it.
    fn first_baseline_keyed(&mut self, text_key: u64, text: &str, size: TextPx, max_width: Option<Px>, face_key: Option<&str>, rich: Option<&RichInLabel<'_>>) -> Px {
        let key: u64 = key_with(key_with(text_key, width_bits(max_width)), FIRST_BASELINE_KEY);
        if let Some(kept) = self.measure_cache.get(&key) {
            return kept.size.h;
        }
        let (line, is_settled): (Option<LinePlace>, bool) = if text.len() < LAYOUT_KEPT_FROM_BYTES {
            let places: TextPlaces = self.short_text(text_key, text, size, face_key, Lines::At(max_width), false, rich);
            (places.line(0, &self.parley.short_lines), places.is_settled)
        } else {
            let long: LongText = self.take_long(text_key, text, size, face_key, Lines::At(max_width), rich);
            let mut glyphs: Vec<GlyphPlace> = std::mem::take(&mut self.parley.line_glyphs);
            glyphs.clear();
            let first: Option<&TextGroup> = long.groups.as_slice().first();
            let line: Option<LinePlace> = first.and_then(|group| self.layouts.get(&group.key)).and_then(|kept| kept.layout.place_line(0, &mut self.parley.run_fonts, &mut glyphs));
            self.parley.line_glyphs = glyphs;
            let answer: (Option<LinePlace>, bool) = (line, long.is_settled);
            self.give_back_long(long);
            answer
        };
        let metrics: FaceMetrics = face_in(&self.faces, &self.default_face, face_key).map_or(FaceMetrics::FALLBACK, |face| face.metrics);
        // A line with no letter has no font: the label's own then.
        let em: f32 = size.font_size.0 / metrics.units_per_em;
        let line: LinePlace = line.filter(|line| line.ascent > 0.0).unwrap_or(LinePlace { ascent: metrics.ascent * em, descent: metrics.descent * em, baseline: metrics.ascent * em, ..LinePlace::default() });
        let y: Px = Px(if rich.is_some() { line.rich_baseline(size.line_gap) } else { line.plain_baseline(0, metrics.line_height(size).0, size.line_gap) });
        if self.measure_cache.len() >= CACHE_CAP {
            self.measure_cache.clear();
        }
        self.measure_cache.insert(key, KeptMeasure { size: SizePx { w: Px::ZERO, h: y }, lines: 0, is_settled });
        y
    }

    /// `measure` for a rich text: width and height in device pixels, each
    /// run in its format's font and size (`RichInLabel`). A line is as tall
    /// as its runs need.
    pub fn measure_rich(&mut self, rich: RichInLabel<'_>, max_width: Option<Px>) -> SizePx {
        let (text_key, _): (u64, u64) = rich_keys(&rich, &self.faces, &self.default_face);
        self.measured_keyed(text_key, rich.rich.text(), rich.size, max_width, face_of(rich.font), Some(&rich)).size
    }

    /// `narrowest_wrap` for a rich text.
    pub fn narrowest_wrap_rich(&mut self, rich: RichInLabel<'_>) -> Px {
        let (text_key, _): (u64, u64) = rich_keys(&rich, &self.faces, &self.default_face);
        self.narrowest_keyed(text_key, rich.rich.text(), rich.size, face_of(rich.font), Some(&rich))
    }

    /// Lays a rich text out again in `self.parley.rich_layout`, as a draw
    /// lays it out at `max_width` (`short_text`), for a question about
    /// where its letters are (`rich_index_at`, `rich_word_at`,
    /// `rich_range_rects`).
    ///
    /// Needed because a draw keeps glyph quads, not `parley`'s lay-out. A
    /// press or a drag on a Document's words asks about one paragraph, and
    /// a lay-out of one paragraph costs well under a millisecond.
    ///
    /// Asked again about the same text, it lays nothing out: a line with many
    /// words selected or found asks once for each, and a line of 36 KB with
    /// 1,100 of them took 11 seconds.
    fn lay_out_to_ask(&mut self, rich: &RichInLabel<'_>, max_width: Option<Px>) {
        let (laid, _): (u64, u64) = rich_keys(rich, &self.faces, &self.default_face);
        let asked: (u64, Option<u32>) = (laid, max_width.map(|width| width.0.to_bits()));
        if self.parley.asked == Some(asked) {
            return;
        }
        self.parley.lay_out_rich(rich, &self.faces, &self.default_face, max_width.map(|width| width.0), max_width.is_some());
        self.parley.asked = Some(asked);
    }

    /// The byte of a rich text's letters that a caret at (`x`, `y`) stands
    /// before, the text drawn as `shape_rich_into` draws it at `max_width`
    /// in a box `box_w` wide with `halign`: on a letter, the nearer side of
    /// it; past a line's end, the line's end. (`x`, `y`) are pixels from
    /// the text's top left.
    ///
    /// Needed to select words with a finger or the mouse
    /// (`gogo_ui::layout::TextMeasure::rich_index_at`).
    #[allow(clippy::too_many_arguments)]
    pub fn rich_index_at(&mut self, rich: RichInLabel<'_>, max_width: Option<Px>, box_w: Px, halign: u8, x: Px, y: Px) -> usize {
        self.lay_out_to_ask(&rich, max_width);
        let (layout_x, layout_y): (f32, f32) = to_layout(&self.parley.rich_layout, rich.size, box_w, halign, x, y);
        text_at(rich.rich, Cursor::from_point(&self.parley.rich_layout, layout_x, layout_y).index())
    }

    /// Where a caret can stand in `text`, drawn as `shape_into` draws it
    /// with its lines folded at `max_width`: written to `out`, which is
    /// empty, in epx of `px_per_epx` pixels each.
    ///
    /// Needed by an Input of many lines
    /// (`gogo_ui::layout::TextMeasure::caret_places`). Each paragraph is
    /// laid out by itself, as a long text's are (`cut_into_groups`), so an
    /// empty line is a line with one place. One of code in a code font is
    /// not laid out: its places are counted (`fixed_pitch`).
    ///
    /// A letter that shares its glyphs with the ones before it (an accent
    /// written apart, the parts of an emoji) has the place of the first.
    pub fn caret_places(&mut self, text: &str, size: TextPx, max_width: Px, font: Option<&str>, px_per_epx: PxPerEpx, out: &mut CaretPlaces) {
        let font: Option<&str> = laid_key(&self.faces, &self.default_face, font);
        let metrics: FaceMetrics = face_in(&self.faces, &self.default_face, font).map_or(FaceMetrics::FALLBACK, |face| face.metrics);
        (out.pitch, out.line_height) = (metrics.line_height(size) / px_per_epx, metrics.font_height(size.font_size) / px_per_epx);
        // No letter of ASCII reads from the right.
        let direction: BaseDirection = if text.is_ascii() { BaseDirection::Ltr } else { text_direction(text) };
        let pitch: Option<f32> = if direction == BaseDirection::Ltr { self.fixed_pitch(size, font) } else { None };
        // Each letter run of a paragraph: its first byte, its line, and how
        // far right its start is.
        let mut starts: Vec<(usize, u32, f32)> = Vec::new();
        for paragraph in text.split('\n') {
            if let Some(pitch) = pitch.filter(|_| crate::fixed_pitch::is_counted(paragraph)) {
                crate::fixed_pitch::add_places(paragraph, pitch, max_width, px_per_epx, out);
                continue;
            }
            let first_line: u32 = out.line_widths.len() as u32;
            starts.clear();
            let mut end: (u32, f32) = (first_line, 0.0);
            if !paragraph.is_empty() {
                let started: Instant = Instant::now();
                self.lay_out(paragraph, size, Some(max_width), font, direction, None);
                self.work.texts_laid_out += 1;
                self.work.seconds_laying_out += started.elapsed().as_secs_f32();
                let layout = &self.parley.layout;
                let is_rtl: bool = layout.is_rtl();
                for (line, number) in layout.lines().zip(first_line..) {
                    let width: f32 = line_width(&line);
                    // The spaces a right-to-left line ends with hang out at
                    // its left (`line_start`).
                    let mut x: f32 = if is_rtl { width - line.metrics().advance } else { 0.0 };
                    for run in line.runs() {
                        for cluster in run.visual_clusters() {
                            let wide: f32 = cluster.advance();
                            starts.push((cluster.text_range().start, number, if cluster.is_rtl() { x + wide } else { x }));
                            x += wide;
                        }
                    }
                    end = (number, if is_rtl { 0.0 } else { width });
                    out.line_widths.push(Px(width) / px_per_epx);
                }
                // A caret after a space at the text's end stands after it.
                if !is_rtl && let Some(line) = layout.lines().last() {
                    end.1 = line.metrics().advance;
                }
                // Right-to-left letters came in the order they are drawn.
                starts.sort_unstable_by_key(|(byte, _, _)| *byte);
            }
            if out.line_widths.len() as u32 == first_line {
                out.line_widths.push(Epx::ZERO);
            }
            let mut next: usize = 0;
            let mut place: CaretPlace = CaretPlace { line: first_line, x: Epx::ZERO };
            for (byte, _) in paragraph.char_indices() {
                while let Some((start, line, x)) = starts.get(next).copied().filter(|(start, _, _)| *start <= byte) {
                    if start == byte {
                        place = CaretPlace { line, x: Px(x) / px_per_epx };
                    }
                    next += 1;
                }
                out.places.push(place);
            }
            // Before the line break, or after the text's last letter.
            out.places.push(CaretPlace { line: end.0, x: Px(end.1) / px_per_epx });
        }
    }

    /// How wide each letter of ASCII is in the face `font` (`laid_key`) at
    /// `size`, in pixels, when all are as wide (`fixed_pitch`).
    fn fixed_pitch(&mut self, size: TextPx, font: Option<&str>) -> Option<f32> {
        if let Some(kept) = self.fixed_pitches.get(font, size.font_size) {
            return kept;
        }
        // Not settled: a letter waits for a font that is still read.
        let is_settled: bool = self.lay_out(crate::fixed_pitch::SAMPLE, size, None, font, BaseDirection::Ltr, None);
        let mut pitch: Option<f32> = None;
        let mut count: usize = 0;
        let is_fixed: bool = self.parley.layout.lines().flat_map(|line| line.runs().flat_map(|run| run.clusters().map(|cluster| cluster.advance()).collect::<Vec<f32>>()).collect::<Vec<f32>>()).all(|wide| {
            count += 1;
            *pitch.get_or_insert(wide) == wide
        });
        pitch = pitch.filter(|pitch| is_settled && is_fixed && count == crate::fixed_pitch::SAMPLE.len() && *pitch > 0.0);
        if is_settled {
            self.fixed_pitches.keep(font, size.font_size, pitch);
        }
        pitch
    }

    /// The bytes of the word of a rich text at (`x`, `y`), the text drawn
    /// as `rich_index_at` reads it: what a double click selects.
    #[allow(clippy::too_many_arguments)]
    pub fn rich_word_at(&mut self, rich: RichInLabel<'_>, max_width: Option<Px>, box_w: Px, halign: u8, x: Px, y: Px) -> Range<usize> {
        self.lay_out_to_ask(&rich, max_width);
        let (layout_x, layout_y): (f32, f32) = to_layout(&self.parley.rich_layout, rich.size, box_w, halign, x, y);
        let word: Range<usize> = Selection::word_from_point(&self.parley.rich_layout, layout_x, layout_y).text_range();
        text_at(rich.rich, word.start)..text_at(rich.rich, word.end)
    }

    /// Calls `each` with the rectangles each of `ranges`, bytes of a rich
    /// text, covers, one for each line it is on, the text drawn as
    /// `rich_index_at` reads it: x, y, width and height in pixels from the
    /// text's top left. The ranges come in the text's order, none over
    /// another.
    ///
    /// Needed to draw a selection's highlight under its words.
    ///
    /// Found here and not by `parley` (`Selection::geometry`), which walks the
    /// text from its start for each range: for 28,000 words found in a line of
    /// a megabyte that took minutes. It also finds nothing for a Hebrew word
    /// at the end of a folded line.
    pub fn rich_range_rects(&mut self, rich: RichInLabel<'_>, max_width: Option<Px>, box_w: Px, halign: u8, ranges: &[Range<usize>], mut each: impl FnMut(Px, Px, Px, Px)) {
        let has_isolated: bool = rich.rich.formats().iter().any(|format| format.is_isolated);
        let laid_out = |at: usize| if has_isolated { laid_out_at(rich.rich, at) } else { at };
        let ranges: Vec<Range<usize>> = ranges.iter().filter(|bytes| !bytes.is_empty()).map(|bytes| laid_out(bytes.start)..laid_out(bytes.end)).collect();
        if ranges.is_empty() {
            return;
        }
        self.lay_out_to_ask(&rich, max_width);
        let layout: &Layout<RunFormat> = &self.parley.rich_layout;
        let is_rtl: bool = layout.is_rtl();
        let half_gap: f32 = rich.size.line_gap.0 / 2.0;
        let mut left: &[Range<usize>] = &ranges;
        for line in layout.lines() {
            if left.is_empty() {
                break;
            }
            let end: usize = line.text_range().end;
            let here: &[Range<usize>] = &left[..left.partition_point(|bytes| bytes.start < end)];
            if !here.is_empty() {
                let metrics = line.metrics();
                let (top, bottom): (f32, f32) = (metrics.block_min_coord.min(metrics.content_block_min_coord), metrics.block_max_coord.max(metrics.content_block_max_coord));
                // The line's first letter, where a draw puts it.
                let x: f32 = metrics.offset + metrics.inline_min_coord + line_shift(&line, box_w, halign) - line_start(&line, is_rtl);
                places_in_line(&line, here, |from, to| each(Px(x + from), Px(top - half_gap), Px(to - from), Px(bottom - top)));
            }
            // One that goes on into the next line stays.
            left = &left[here.partition_point(|bytes| bytes.end <= end)..];
        }
    }

    /// Makes the quads of those lines `lines` of `taken` that `kept`
    /// lacks, with the pen at the origin, and draws the letters of them
    /// that were not drawn before. Notes in `kept` which atlas pages and
    /// big glyphs the new quads use.
    ///
    /// `taken`: the lay-out of `text`, its lines the ones `kept` is of.
    /// `lines` ends at the text's last line or before.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn make_lines(&mut self, taken: &TakenText, text: &str, size: TextPx, font: Option<&str>, box_w: Px, halign: u8, lines: Range<u32>, kept: &mut KeptShape) {
        let (is_bold, is_italic) = Self::style(font);
        let face: Option<&Face> = face_in(&self.faces, &self.default_face, font);
        let style: LetterStyle = LetterStyle::of(face, is_bold, is_italic);
        // Plain numbers from here to the quads: `parley` places glyphs in
        // numbers with no unit, device pixels all of them.
        let line_height: f32 = face.map_or(FaceMetrics::FALLBACK, |face| face.metrics).line_height(size).0;
        let first_new_quad: usize = kept.quads.len();
        // Out of the engine while its quads are made, which write the
        // engine: the short texts' glyphs, and a long text's line placed
        // here, one line at a time.
        let short_glyphs: Vec<GlyphPlace> = std::mem::take(&mut self.parley.short_glyphs);
        let mut line_glyphs: Vec<GlyphPlace> = std::mem::take(&mut self.parley.line_glyphs);
        // A long text's group of the line: lines come in order, so the
        // search goes on from the group of the line before.
        let mut group_index: usize = match taken {
            TakenText::Long(long) => long.groups.as_slice().partition_point(|group| group.first_line <= lines.start).saturating_sub(1),
            TakenText::Places(_) => 0,
        };
        for line_index in lines {
            if kept.is_line_made(line_index) {
                continue;
            }
            // The line, its glyphs, and the text their clusters are in.
            let (line, glyphs, glyphs_text): (LinePlace, &[GlyphPlace], &str) = match taken {
                TakenText::Places(places) => {
                    let Some(line) = places.line(line_index, &self.parley.short_lines) else { break };
                    (line, &short_glyphs[line.first_glyph as usize..(line.first_glyph + line.glyph_count) as usize], text)
                }
                TakenText::Long(long) => {
                    let groups: &[TextGroup] = long.groups.as_slice();
                    while groups.get(group_index + 1).is_some_and(|next| next.first_line <= line_index) {
                        group_index += 1;
                    }
                    let group: &TextGroup = &groups[group_index];
                    let Some(kept_layout) = self.layouts.get(&group.key) else { break };
                    line_glyphs.clear();
                    let Some(place) = kept_layout.layout.place_line((line_index - group.first_line) as usize, &mut self.parley.run_fonts, &mut line_glyphs) else { break };
                    (place, &line_glyphs[..], &text[group.bytes.clone()])
                }
            };
            self.make_line(line, glyphs, line_index, glyphs_text, size, style, line_height, box_w.0, halign, kept);
        }
        self.parley.short_glyphs = short_glyphs;
        self.parley.line_glyphs = line_glyphs;
        kept.note_pages(first_new_quad);
    }

    /// `make_lines` for a rich text: the quads of every line of `taken`,
    /// each glyph in its run's format, and the formats' underlines and
    /// backgrounds (`make_rich_line`). A rich text is one lay-out
    /// (`take_long`), and every line of it is made at once.
    ///
    /// Needed apart from `make_lines`: a branch for rich lines in its loop
    /// made a plain label's draw 6 % slower (137 labels, 173 to 183 us on
    /// a PC).
    pub(crate) fn make_rich_lines(&mut self, taken: &TakenText, rich: &RichInLabel<'_>, box_w: Px, halign: u8, kept: &mut KeptShape) {
        // The letters the glyphs' bytes count in: the lay-out's own.
        let mut letters: String = std::mem::take(&mut self.parley.isolated_letters);
        let text: &str = laid_out_letters(rich.rich, &mut letters);
        let first_new_quad: usize = kept.quads.len();
        // Each format's style, read once: a glyph names its format.
        let mut styles: Vec<LetterStyle> = std::mem::take(&mut self.parley.format_letter_styles);
        styles.clear();
        for format in rich.rich.formats() {
            let (is_bold, is_italic): (bool, bool) = rich.style_of(format);
            let face: Option<&Face> = if is_bold || is_italic { face_in(&self.faces, &self.default_face, rich.face_of(format)) } else { None };
            styles.push(LetterStyle::of(face, is_bold, is_italic));
        }
        // As `make_lines`' buffers.
        let short_glyphs: Vec<GlyphPlace> = std::mem::take(&mut self.parley.short_glyphs);
        let mut line_glyphs: Vec<GlyphPlace> = std::mem::take(&mut self.parley.line_glyphs);
        for line_index in 0..taken.line_count() {
            let (line, glyphs): (LinePlace, &[GlyphPlace]) = match taken {
                TakenText::Places(places) => {
                    let Some(line) = places.line(line_index, &self.parley.short_lines) else { break };
                    (line, &short_glyphs[line.first_glyph as usize..(line.first_glyph + line.glyph_count) as usize])
                }
                TakenText::Long(long) => {
                    let Some(kept_layout) = long.groups.as_slice().first().and_then(|group| self.layouts.get(&group.key)) else { break };
                    line_glyphs.clear();
                    let Some(place) = kept_layout.layout.place_line(line_index as usize, &mut self.parley.run_fonts, &mut line_glyphs) else { break };
                    (place, &line_glyphs[..])
                }
            };
            self.make_rich_line(line, glyphs, line_index, text, rich, &styles, box_w.0, halign, kept);
        }
        self.parley.format_letter_styles = styles;
        self.parley.isolated_letters = letters;
        self.parley.short_glyphs = short_glyphs;
        self.parley.line_glyphs = line_glyphs;
        kept.note_pages(first_new_quad);
    }

    /// Makes the quads of the line `line_index` of a text: `line`, whose
    /// glyphs are `glyphs` (`make_lines`). `text`: the text their
    /// clusters are in, a long text's group. `style`: how its letters
    /// get their bold and italic.
    #[allow(clippy::too_many_arguments)]
    fn make_line(&mut self, line: LinePlace, glyphs: &[GlyphPlace], line_index: u32, text: &str, size: TextPx, style: LetterStyle, line_height: f32, box_w: f32, halign: u8, kept: &mut KeptShape) {
        let first_quad: usize = kept.quads.len();
        let shift: f32 = match halign {
            1 => ((box_w - line.width) / 2.0).max(0.0),
            2 => (box_w - line.width).max(0.0),
            _ => 0.0,
        };
        let baseline: f32 = line.plain_baseline(line_index, line_height, size.line_gap);
        for glyph in glyphs {
            let (glyph_x, x_quarter): (i32, u8) = quarter_pixel(glyph.x);
            let glyph_y: i32 = glyph.y as i32;
            let run_font: &RunFont = &self.parley.run_fonts.fonts[glyph.font as usize];
            let bold: bool = style.thickens(run_font);
            let key: GlyphKey = GlyphKey { face: run_font.face, glyph: glyph.id, font_size_bits: size.font_size.0.to_bits(), x_quarter, is_italic: style.skews(run_font), coords: run_font.coords_hash };
            let Some(slot) = self.slot(key, bold, u32::from(glyph.font), &text[glyph.cluster()]) else { continue };
            if slot.width == 0 || slot.height == 0 {
                continue;
            }
            // Before the next glyph is packed: a glyph that empties a page
            // for itself never takes this one's.
            if slot.big_glyph.is_none() {
                let atlas: &mut Atlas = if slot.color { &mut self.emoji } else { &mut self.letters };
                atlas.note_used(page_bit(slot.page), self.frame);
            }
            kept.quads.push(GlyphQuad {
                x: Px(shift.round() + glyph_x as f32 + slot.left as f32),
                y: Px(baseline + glyph_y as f32 - slot.top as f32),
                w: Px(slot.width as f32),
                h: Px(slot.height as f32),
                uv: [slot.u0, slot.v0, slot.u1, slot.v1],
                color: slot.color,
                page: slot.page,
                big_glyph: slot.big_glyph,
                format: FormatId::FIRST,
            });
        }
        kept.note_line_made(line_index, first_quad);
    }

    /// `make_line` for a line of a rich text: each glyph in its run's
    /// format (its size, and its bold and italic as `styles` has them
    /// for each format), the line placed where `parley` put
    /// its baseline, and the formats' underlines and backgrounds made too
    /// (`make_run_rects`).
    ///
    /// Needed apart from `make_line`: one loop for both made a plain
    /// label's draw 10 % slower (137 labels, 174 to 192 us on a PC).
    #[allow(clippy::too_many_arguments)]
    fn make_rich_line(&mut self, line: LinePlace, glyphs: &[GlyphPlace], line_index: u32, text: &str, rich: &RichInLabel<'_>, styles: &[LetterStyle], box_w: f32, halign: u8, kept: &mut KeptShape) {
        let first_quad: usize = kept.quads.len();
        let shift: f32 = match halign {
            1 => ((box_w - line.width) / 2.0).max(0.0),
            2 => (box_w - line.width).max(0.0),
            _ => 0.0,
        };
        // `parley`'s baseline: each line as tall as its runs need, every
        // run on one baseline. Half a gap up, as `make_line`'s rows.
        let baseline_y: f32 = line.baseline - rich.size.line_gap.0 / 2.0;
        let box_scale: f32 = rich.scale * rich.px_per_epx.0;
        for glyph in glyphs {
            if glyph.is_box() {
                // Where its node is placed (`TextMeasure::rich_boxes`), or
                // where a renderer draws its picture: as wide as placed,
                // its shape kept.
                let size = rich.rich.boxes()[glyph.id as usize].size;
                let (full_w, w): (f32, f32) = (size.w.0 * box_scale, f32::from_bits(glyph.cluster_start));
                let h: f32 = if full_w > 0.0 { size.h.0 * box_scale * (w / full_w) } else { size.h.0 * box_scale };
                // A node's box and a task's: whole pixels from the
                // line's baseline, which is on a whole pixel itself.
                // Needed so the box sits the same count of pixels from
                // its line's letters on every line: left with its
                // fraction, a renderer rounds it apart from them. A
                // picture keeps its shape.
                let (x, y, w, h): (f32, f32, f32, f32) = if rich.rich.boxes()[glyph.id as usize].is_picture() { (glyph.x, glyph.y, w, h) } else { (glyph.x.round(), glyph.y.round(), w.round(), h.round()) };
                kept.rects.push(RunRect { x: Px(shift.round() + x), y: Px(baseline_y.round() + y), w: Px(w), h: Px(h), format: FormatId::FIRST, kind: RunRectKind::LineBox(glyph.id), line: line_index });
                continue;
            }
            let format: &gogo_ui::TextFormat = rich.rich.format(FormatId::new(glyph.format));
            let style: LetterStyle = styles[glyph.format as usize];
            let (glyph_x, x_quarter): (i32, u8) = quarter_pixel(glyph.x);
            let glyph_y: i32 = glyph.y as i32;
            let run_font: &RunFont = &self.parley.run_fonts.fonts[glyph.font as usize];
            let bold: bool = style.thickens(run_font);
            let key: GlyphKey = GlyphKey { face: run_font.face, glyph: glyph.id, font_size_bits: rich.size_of(format).font_size.0.to_bits(), x_quarter, is_italic: style.skews(run_font), coords: run_font.coords_hash };
            let Some(slot) = self.slot(key, bold, u32::from(glyph.font), &text[glyph.cluster()]) else { continue };
            if slot.width == 0 || slot.height == 0 {
                continue;
            }
            // As `make_line`'s: before the next glyph is packed.
            if slot.big_glyph.is_none() {
                let atlas: &mut Atlas = if slot.color { &mut self.emoji } else { &mut self.letters };
                atlas.note_used(page_bit(slot.page), self.frame);
            }
            kept.quads.push(GlyphQuad {
                x: Px(shift.round() + glyph_x as f32 + slot.left as f32),
                y: Px(baseline_y.round() + glyph_y as f32 - slot.top as f32),
                w: Px(slot.width as f32),
                h: Px(slot.height as f32),
                uv: [slot.u0, slot.v0, slot.u1, slot.v1],
                color: slot.color,
                page: slot.page,
                big_glyph: slot.big_glyph,
                format: FormatId::new(glyph.format),
            });
        }
        self.make_run_rects(line, glyphs, line_index, baseline_y, shift, rich, kept);
        kept.note_line_made(line_index, first_quad);
    }

    /// Makes the underlines and backgrounds of the line `line_index` of a
    /// rich text (`RunRect`): one per run of glyphs of one format that has
    /// either, from its first glyph to the next run's (the line's end for
    /// the last). `baseline_y`: the line's baseline, as its quads are
    /// placed; `shift`: the line's `halign` shift.
    ///
    /// Both are placed by the run's own font at its format's size: an
    /// underline where the font says, a background from the font's top
    /// to its bottom. So a small run's background in a line with a big
    /// word is as tall as its own letters.
    #[allow(clippy::too_many_arguments)]
    fn make_run_rects(&self, line: LinePlace, glyphs: &[GlyphPlace], line_index: u32, baseline_y: f32, shift: f32, rich: &RichInLabel<'_>, kept: &mut KeptShape) {
        let has_taps: bool = rich.rich.formats().iter().any(|format| format.tap.is_some());
        let mut start: usize = 0;
        while start < glyphs.len() {
            // A box in a line belongs to the run of glyphs before it: a
            // run that holds one covers it. A picture that starts a run
            // is pressed by its own format: a picture inside a link.
            if glyphs[start].is_box() {
                if has_taps && rich.rich.boxes()[glyphs[start].id as usize].is_picture() {
                    self.push_picture_place(line, glyphs, start, line_index, baseline_y, shift, rich, kept);
                }
                start += 1;
                continue;
            }
            let format_id: RunFormat = glyphs[start].format;
            let end: usize = glyphs[start..].iter().position(|glyph| !glyph.is_box() && glyph.format != format_id).map_or(glyphs.len(), |count| start + count);
            let format: &gogo_ui::TextFormat = rich.rich.format(FormatId::new(format_id));
            let (from, to): (f32, f32) = (glyphs[start].x, glyphs.get(end).map_or(line.width, |next| next.x));
            // Where a press on the words counts, their whole line high:
            // every run of a text with a run that can be pressed, so a
            // hit knows which words are no link. A box in the run taller
            // than the letters (a picture) is pressed whole.
            if has_taps && to > from {
                let (x, w): (Px, Px) = (Px((shift.round() + from).round()), Px((to - from).round().max(1.0)));
                let box_top: f32 = glyphs[start..end].iter().filter(|glyph| glyph.is_box()).map(|glyph| glyph.y).fold(-line.ascent, f32::min);
                let top: f32 = (baseline_y + box_top).round();
                kept.rects.push(RunRect { x, y: Px(top), w, h: Px((baseline_y + line.descent).round() - top), format: FormatId::new(format_id), kind: RunRectKind::Place, line: line_index });
            }
            let run_font: &RunFont = &self.parley.run_fonts.fonts[glyphs[start].font as usize];
            if (format.is_underlined || format.is_struck_through || format.background.is_some())
                && to > from
                && let Some(face) = run_font.swash
            {
                let font_ref: FontRef = FontRef { data: run_font.font.data.data(), offset: face.offset, key: face.key };
                let metrics = font_ref.metrics(&run_font.coords).scale(rich.size_of(format).font_size.0);
                let (x, w): (Px, Px) = (Px((shift.round() + from).round()), Px((to - from).round().max(1.0)));
                if format.background.is_some() {
                    let top: f32 = (baseline_y - metrics.ascent).round();
                    kept.rects.push(RunRect { x, y: Px(top), w, h: Px((baseline_y + metrics.descent).round() - top), format: FormatId::new(format_id), kind: RunRectKind::Background, line: line_index });
                }
                if format.is_underlined {
                    // swash's offset is up from the baseline: below it is
                    // less than 0.
                    kept.rects.push(RunRect { x, y: Px((baseline_y - metrics.underline_offset).round()), w, h: Px(metrics.stroke_size.round().max(1.0)), format: FormatId::new(format_id), kind: RunRectKind::Underline, line: line_index });
                }
                if format.is_struck_through {
                    // Up from the baseline too, near the middle of a
                    // small letter.
                    kept.rects.push(RunRect { x, y: Px((baseline_y - metrics.strikeout_offset).round()), w, h: Px(metrics.stroke_size.round().max(1.0)), format: FormatId::new(format_id), kind: RunRectKind::Strikethrough, line: line_index });
                }
            }
            start = end;
        }
    }

    /// Adds where a press on the picture `glyphs[at]` counts
    /// (`RunRectKind::Place`), in its own letter's format, its line
    /// high: from the picture to the next glyph.
    ///
    /// Needed apart from `make_run_rects`' runs of glyphs: a picture that
    /// starts a run has no glyph before it, and its line is pressed for
    /// its link.
    #[cold]
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    fn push_picture_place(&self, line: LinePlace, glyphs: &[GlyphPlace], at: usize, line_index: u32, baseline_y: f32, shift: f32, rich: &RichInLabel<'_>, kept: &mut KeptShape) {
        let byte: usize = rich.rich.boxes()[glyphs[at].id as usize].at as usize;
        let format: FormatId = rich.rich.spans().find(|(bytes, _)| bytes.contains(&byte)).map_or(FormatId::FIRST, |(_, format)| format);
        let (from, to): (f32, f32) = (glyphs[at].x, glyphs.get(at + 1).map_or(line.width, |next| next.x));
        if to <= from {
            return;
        }
        let (x, w): (Px, Px) = (Px((shift.round() + from).round()), Px((to - from).round().max(1.0)));
        // Its whole height, from its top: it can be taller than the
        // letters.
        let top: f32 = (baseline_y + glyphs[at].y.min(-line.ascent)).round();
        kept.rects.push(RunRect { x, y: Px(top), w, h: Px((baseline_y + line.descent).round() - top), format, kind: RunRectKind::Place, line: line_index });
    }

    /// The slot of one glyph of the font numbered `font` in
    /// `RunFonts`, rasterizing it on first sight. An emoji (a glyph of a
    /// color font) goes to the host painter when there is one, else to
    /// swash; a letter to swash.
    fn slot(&mut self, key: GlyphKey, bold: bool, font: u32, cluster: &str) -> Option<Slot> {
        if self.host_color_glyph_painter.is_some() && self.parley.run_fonts.fonts[font as usize].swash.is_some_and(|face| face.is_color) {
            let host_key = (cluster.to_string(), key.font_size_bits);
            if let Some(s) = self.host_slots.get(&host_key) {
                return *s;
            }
            if let Some(slot) = self.host_slot(cluster, key.font_size_bits) {
                self.host_slots.insert(host_key, slot);
                return slot;
            }
            // The host drew nothing for it: swash's turn, below.
        }
        if let Some(s) = self.slots.get(&(key, bold)) {
            return *s;
        }
        if let Some(s) = self.color_slots.get(&key) {
            return *s;
        }
        let started: Instant = Instant::now();
        let slot = self.rasterize(key, bold, font);
        self.work.letters_drawn += 1;
        self.work.seconds_drawing_letters += started.elapsed().as_secs_f32();
        if slot.is_some_and(|s| s.color) {
            self.color_slots.insert(key, slot);
        } else {
            self.slots.insert((key, bold), slot);
        }
        slot
    }

    /// Draws one glyph with swash: a color outline, else a color
    /// bitmap, else the hinted outline, at the key's quarter pixel.
    ///
    /// A faux `bold` thickens the outline before it is drawn (FreeType's
    /// way): a stroke gets thicker by twice `BOLD_GROW_PER_PX` of the
    /// size, and holes such as an "e"'s stay open. swash grows a letter
    /// right and up only, so the letter keeps its baseline; the drawing
    /// moves left by half its extra width, as the letter's advance stays
    /// the regular one. Color glyphs are never thickened.
    fn swash_image(&mut self, key: GlyphKey, bold: bool, font: u32) -> Option<Image> {
        let run_font: &RunFont = &self.parley.run_fonts.fonts[font as usize];
        let face: SwashFace = run_font.swash?;
        let font_ref: FontRef = FontRef { data: run_font.font.data.data(), offset: face.offset, key: face.key };
        let font_size: f32 = f32::from_bits(key.font_size_bits);
        let mut scaler = self.parley.scaler.builder(font_ref).size(font_size).hint(true).normalized_coords(run_font.coords.iter().copied()).build();
        // swash moves every point right and up by the strength, then out
        // of its stroke by the strength: a stroke's right side moves twice
        // the strength, its left side stays.
        let strength: f32 = if bold { font_size * BOLD_GROW_PER_PX } else { 0.0 };
        Render::new(&[Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline])
            .format(Format::Alpha)
            .offset(Vector::new(f32::from(key.x_quarter) * 0.25 - strength, 0.0))
            .transform(if key.is_italic { Some(Transform::skew(Angle::from_degrees(14.0), Angle::from_degrees(0.0))) } else { None })
            .embolden(strength)
            .render(&mut scaler, key.glyph)
    }

    fn rasterize(&mut self, key: GlyphKey, bold: bool, font: u32) -> Option<Slot> {
        let img: Image = self.swash_image(key, bold, font)?;
        let (w, h) = (img.placement.width, img.placement.height);
        let (left, top) = (img.placement.left, img.placement.top);
        if img.content == Content::Color {
            // A color bitmap or COLRv0 layers (swash hands RGBA rows):
            // the color atlas, never emboldened.
            if w == 0 || h == 0 {
                return Some(Slot::without_ink(true));
            }
            if w.max(h) > ATLAS_GLYPH_MAX_PX {
                let mut straight: Vec<u8> = img.data;
                straight_from_premultiplied(&mut straight);
                return Some(self.keep_big_glyph(&straight, w, h, left, top, true));
            }
            return Some(self.pack_color(&img.data, w, h, left, top, true));
        }
        if img.content != Content::Mask {
            return None;
        }
        if w == 0 || h == 0 {
            return Some(Slot::without_ink(false));
        }
        let data: &[u8] = &img.data;
        if w.max(h) > ATLAS_GLYPH_MAX_PX {
            return Some(self.keep_big_glyph(data, w, h, left, top, false));
        }
        let (page, px, py): (usize, u32, u32) = self.pack(false, w + 1, h + 1);
        let side: u32 = self.letters.side;
        let texels: &mut [u8] = &mut self.letters.pages[page].texels;
        for row in 0..h {
            let src = &data[(row * w) as usize..((row + 1) * w) as usize];
            let dst = ((py + row) * side + px) as usize;
            texels[dst..dst + w as usize].copy_from_slice(src);
        }
        let [u0, v0, u1, v1]: [f32; 4] = self.letters.sheet_uv(page, px, py, w, h);
        Some(Slot { u0, v0, u1, v1, left, top, width: w, height: h, color: false, page: page as u32, big_glyph: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A glyph is drawn at the quarter of a pixel nearest to where its
    /// line puts it, left of zero as right of it.
    #[test]
    fn a_glyph_is_drawn_at_the_nearest_quarter_pixel() {
        let rows: [(f32, i32, u8); 16] = [
            // position -> whole pixel, quarter
            (0.0, 0, 0),
            (0.12, 0, 0),
            (0.13, 0, 1),
            (0.37, 0, 1),
            (0.38, 0, 2),
            (0.62, 0, 2),
            (0.63, 0, 3),
            (0.87, 0, 3),
            (0.88, 1, 0),
            (5.5, 5, 2),
            (-0.12, 0, 0),
            (-0.13, -1, 3),
            (-0.5, -1, 2),
            (-0.7, -1, 1),
            (-0.88, -1, 0),
            (-5.25, -6, 3),
        ];
        for (position, whole, quarter) in rows {
            assert_eq!(quarter_pixel(position), (whole, quarter), "a glyph at {position}");
        }
    }

    /// The groups of `text` (`cut_into_groups`), as text.
    fn groups_of_text(text: &str) -> Vec<&str> {
        let mut groups: Vec<&str> = Vec::new();
        cut_into_groups(text, |bytes| groups.push(&text[bytes]));
        groups
    }

    /// Lines of 10 to 90 bytes, words of letters, the same at every run:
    /// `bytes` of them or a line more.
    fn lines_of_words(bytes: usize) -> String {
        let mut text: String = String::new();
        let mut seed: u64 = 1;
        while text.len() < bytes {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            let line_bytes: u64 = 10 + (seed >> 33) % 81;
            for index in 0..line_bytes {
                let letter: u8 = if index % 6 == 5 { b' ' } else { b'a' + ((seed >> (index % 40)) % 26) as u8 };
                text.push(letter as char);
            }
            text.push('\n');
        }
        text
    }

    /// A long text is cut into groups of a few KB at its line ends only:
    /// the groups joined at the line ends cut are the text, and its last
    /// paragraph is a group of its own.
    #[test]
    fn a_long_text_is_cut_at_line_ends_into_groups_of_a_few_kb() {
        let words: String = lines_of_words(100_000);
        let crlf: String = words.replace('\n', "\r\n");
        // Paragraphs of 3 KB: each ends its group.
        let long_paragraphs: String = format!("{}\n", "word ".repeat(600)).repeat(20);
        let cases: [(&str, &str, &str); 3] = [("lines of words", &words, "\n"), ("CRLF", &crlf, "\r\n"), ("long paragraphs", &long_paragraphs, "\n")];
        for (name, text, line_end) in cases {
            let groups: Vec<&str> = groups_of_text(text);
            assert_eq!(groups.join(line_end), text, "{name}: the groups joined at the line ends cut");
            assert_eq!(groups.last().copied(), Some(""), "{name}: the last paragraph, after the text's last line end, is a group");
            // All but the last two: the last paragraph's group and the
            // group the paragraph before it ends.
            for group in &groups[..groups.len() - 2] {
                assert!(group.len() + line_end.len() > GROUP_BYTES_AT_LEAST && group.len() <= GROUP_BYTES_AT_MOST + 100, "{name}: a group of {} bytes", group.len());
            }
            let mean: usize = text.len() / groups.len();
            assert!((GROUP_BYTES_AT_LEAST..3 * GROUP_BYTES_AT_LEAST).contains(&mean), "{name}: {mean} bytes a group on average");
        }
        assert_eq!(groups_of_text("no line end"), ["no line end"]);
        assert_eq!(groups_of_text("a\nb"), ["a", "b"], "the last paragraph is a group even in a short text");
    }

    /// An edit moves the end of its own group and mostly of no other: the
    /// groups it leaves are laid out again, the rest are kept.
    #[test]
    fn an_edit_changes_one_or_two_groups_of_a_long_text() {
        let text: String = lines_of_words(100_000);
        let before: Vec<&str> = groups_of_text(&text);
        let mut changed_counts: Vec<usize> = Vec::new();
        for at in (500..text.len()).step_by(2_477) {
            let line_start: usize = text[..at].rfind('\n').map_or(0, |end| end + 1);
            let line_end: usize = text[line_start..].find('\n').map_or(text.len(), |end| line_start + end + 1);
            let edits: [String; 3] = [
                format!("{}word {}", &text[..line_start], &text[line_start..]),
                format!("{}{}", &text[..line_start], &text[line_end..]),
                format!("{}\n{}", &text[..line_start + 4], &text[line_start + 4..]),
            ];
            for edited in &edits {
                let after: Vec<&str> = groups_of_text(edited);
                changed_counts.push(after.iter().filter(|group| !before.contains(group)).count());
            }
        }
        let most: usize = changed_counts.iter().copied().max().unwrap_or(0);
        let mean: f32 = changed_counts.iter().sum::<usize>() as f32 / changed_counts.len() as f32;
        let histogram: Vec<usize> = (0..=most).map(|count| changed_counts.iter().filter(|changed| **changed == count).count()).collect();
        // On this text 121 edits of 123 change one group, 2 change two.
        assert!(most <= 2 && mean < 1.1, "{} edits: groups changed {histogram:?} (by count of groups), {mean:.2} on average", changed_counts.len());
    }

    /// A text reads in the direction of its first letter that has one,
    /// as `parley` reads a whole text (`text_direction`).
    #[test]
    fn a_text_reads_in_the_direction_of_its_first_letter_that_has_one() {
        let rows: [(&str, BaseDirection); 9] = [
            ("abc \u{5e9}\u{5dc}\u{5d5}\u{5dd}", BaseDirection::Ltr),
            ("\u{5e9}\u{5dc}\u{5d5}\u{5dd} abc", BaseDirection::Rtl),
            ("123, \u{5e9}\u{5dc}\u{5d5}\u{5dd}", BaseDirection::Rtl),
            ("\u{639}\u{631}\u{628}\u{64a} abc", BaseDirection::Rtl),
            ("123 !?", BaseDirection::Ltr),
            ("", BaseDirection::Ltr),
            // The letters inside an isolate are skipped.
            ("\u{2067}abc\u{2069} \u{5e9}\u{5dc}", BaseDirection::Rtl),
            ("\u{2066}\u{5e9}\u{5dc}\u{2069} abc", BaseDirection::Ltr),
            // An isolate left open ends with its paragraph.
            ("\u{2067}abc\n\u{5e9}\u{5dc}", BaseDirection::Rtl),
        ];
        for (text, direction) in rows {
            assert_eq!(text_direction(text), direction, "{text:?}");
        }
    }

    /// The font folders' road, which Android takes, on a PC: a letter the
    /// page font lacks is drawn by the first scanned family that has it,
    /// and a text the page font draws whole names no other family.
    #[test]
    #[ignore = "needs Windows' fonts: run with --include-ignored on Windows"]
    fn a_letter_no_page_font_has_is_drawn_by_a_family_of_the_scanned_folders() {
        let bytes = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("font");
        let mut e: TextEngine = TextEngine::new([("regular", bytes)]);
        let face: Option<Face> = e.default_face.clone();
        let arabic: &str = "\u{639}\u{631}\u{628}\u{64a}";

        e.parley.lay_out(arabic, 24.0, 30.0, None, LaidFace::plain(face.as_ref()), false, BaseDirection::Auto);
        assert!(e.parley.is_settled(face.as_ref().map_or(&[], |face| std::slice::from_ref(&face.id)), false).1, "Roboto has no Arabic letter: boxes");

        e.parley.scan_folders(&["C:/Windows/Fonts"]);
        assert!(e.parley.device_families.len() > 10, "{} families", e.parley.device_families.len());
        let first_scan: Vec<String> = e.parley.device_families.clone();

        assert!(!e.parley.lay_out(arabic, 24.0, 30.0, None, LaidFace::plain(face.as_ref()), false, BaseDirection::Auto), "another font's glyphs: not settled");
        assert!(!e.parley.is_settled(face.as_ref().map_or(&[], |face| std::slice::from_ref(&face.id)), false).1, "a letter is still a box");
        assert_eq!(e.parley.device_family_of.len(), 4, "each missing letter was looked up once");

        // A short text's places: the boxes' places are dropped, the
        // scanned family's are kept.
        let (lines_before, glyphs_before): (usize, usize) = (e.parley.short_lines.len(), e.parley.short_glyphs.len());
        let places: TextPlaces = e.parley.lay_out_places(arabic, 24.0, 30.0, None, LaidFace::plain(face.as_ref()), false);
        assert!(!places.is_settled, "another font's glyphs: not settled");
        assert_eq!(places.first_line as usize, lines_before, "no line of the boxes is kept");
        let placed: &[GlyphPlace] = &e.parley.short_glyphs[glyphs_before..];
        assert!(!placed.is_empty() && placed.iter().all(|glyph| glyph.id != 0), "no box is kept: {placed:?}");

        assert!(e.parley.lay_out("Latin", 24.0, 30.0, None, LaidFace::plain(face.as_ref()), false, BaseDirection::Auto), "Roboto draws it whole");
        assert_eq!(e.parley.device_family_of.len(), 4, "no letter of it was looked up");

        // The families come in one order, whatever order `fontique` lists
        // them in.
        let mut again: TextEngine = TextEngine::without_fonts();
        again.parley.scan_folders(&["C:/Windows/Fonts"]);
        assert_eq!(again.parley.device_families, first_scan);
    }

    /// A text in a font that lacks its letters (an icon font here, a
    /// clock font on a phone) is drawn by the engine's default face,
    /// ahead of every scanned family.
    #[test]
    #[ignore = "needs Windows' fonts: run with --include-ignored on Windows"]
    fn a_letter_the_texts_face_lacks_is_drawn_by_the_default_face() {
        let roboto = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("font");
        let icons = std::fs::read("C:/Windows/Fonts/segmdl2.ttf").expect("Segoe MDL2 Assets");
        let mut e: TextEngine = TextEngine::new([("regular", roboto)]);
        assert!(e.add_face("icons", icons).is_some());
        e.parley.scan_folders(&["C:/Windows/Fonts"]);
        let default: Face = e.default_face.clone().expect("the default face");
        let icon_face: Option<Face> = e.faces.get("icons").cloned();

        let places: TextPlaces = e.parley.lay_out_places("Clock", 24.0, 30.0, None, LaidFace::plain(icon_face.as_ref()), false);
        assert!(!places.is_settled, "another face's glyphs: not settled");
        let drawn_by: Vec<FaceId> = e.parley.short_glyphs.iter().map(|glyph| e.parley.run_fonts.fonts[glyph.font as usize].face).collect();
        assert_eq!(drawn_by, vec![default.id; 5], "each letter of Clock, by the default face");
        assert!(e.parley.device_family_of.is_empty(), "no letter was looked up in the scanned families");
    }
}
