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
use parley::{Alignment, AlignmentOptions, BreakReason, FontContext, FontData, FontFamily, FontFamilyName, Glyph, Layout, LayoutContext, Line, LineHeight, OverflowWrap, PositionedLayoutItem, Run, StyleProperty};
use swash::scale::image::{Content, Image};
use swash::scale::{Render, ScaleContext, Source, StrikeWith};
use swash::zeno::{Angle, Format, Transform, Vector};
use swash::FontRef;

use gogo_ui::{FontKey, Px, SizePx};

use super::{cache_key, embolden, page_bit, split_style, straight_from_premultiplied, Atlas, FaceMetrics, GlyphQuad, KeptMeasure, KeptShape, Slot, TextEngine, TextPx, TextWork, ATLAS_GLYPH_MAX_PX, ATLAS_PAGE_SIDE, BOLD_GROW_PER_PX, CACHE_CAP, COLOR_ATLAS_PAGE_SIDE, LAYOUTS_KEPT, LAYOUT_KEPT_FROM_BYTES, LAYOUT_TEXT_BYTES_KEPT, NARROWEST_WRAP_KEY};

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
    pub(crate) metrics: FaceMetrics,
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

/// A text's lay-out as the engine keeps it: `parley`'s glyphs of the
/// text in one size and font, and its lines as they were last broken.
///
/// Needed so a long text is laid out once. Its measure at any width,
/// the width of its longest word and its glyph quads all read this one
/// lay-out; a measure or a draw at another width breaks its lines
/// again, which turns no letter into a glyph.
///
/// A short text's (`LAYOUT_KEPT_FROM_BYTES`) is the engine's own layout,
/// out of the engine for one caller and not kept after.
pub(crate) struct KeptLayout {
    layout: Layout<()>,
    /// Whether `keep_layout` keeps it for the text's next question.
    /// `false`: it is the engine's own layout, which the next text is
    /// laid out into.
    is_kept: bool,
    /// The width its lines are broken at now; `None`: one line per
    /// paragraph.
    broken_at: Option<Px>,
    /// See `ParleyParts::is_settled`.
    pub(crate) is_settled: bool,
    /// The text's length (`LAYOUT_TEXT_BYTES_KEPT`).
    text_bytes: usize,
}

impl KeptLayout {
    /// How many lines the text has, as its lines are broken now.
    pub(crate) fn line_count(&self) -> u32 {
        self.layout.len() as u32
    }

    pub(crate) fn text_bytes(&self) -> usize {
        self.text_bytes
    }
}

/// How a caller of `TextEngine::take_layout` needs the lines broken.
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

/// The key of a text's kept lay-out: a hash over the text, its size and
/// its font, no allocation.
fn layout_key(text: &str, size: TextPx, font: Option<&str>) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    text.hash(&mut h);
    size.font_size.0.to_bits().hash(&mut h);
    size.line_gap.0.to_bits().hash(&mut h);
    font.unwrap_or("").hash(&mut h);
    h.finish()
}

/// `TextEngine`'s `parley` state: the fonts, and what a layout reuses.
pub(crate) struct ParleyParts {
    fonts: FontContext,
    layouts: LayoutContext<()>,
    /// The layout every measure and shape builds into: built again for
    /// each text, so its buffers are allocated once.
    layout: Layout<()>,
    scaler: ScaleContext,
    swash_faces: HashMap<FaceId, SwashFace>,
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
}

impl ParleyParts {
    fn new() -> ParleyParts {
        ParleyParts {
            // Only the fonts handed in. The system fonts are read when a
            // host asks for them (`TextEngine::load_system_fonts`).
            fonts: FontContext { collection: Collection::new(CollectionOptions { shared: false, system_fonts: false }), source_cache: SourceCache::default() },
            layouts: LayoutContext::new(),
            layout: Layout::new(),
            scaler: ScaleContext::new(),
            swash_faces: HashMap::new(),
            locale: "en-US".to_string(),
            language: Language::parse("en-US").ok(),
            registered: 0,
            default_family: None,
            fallback_families: Vec::new(),
            device_families: Vec::new(),
            device_family_of: HashMap::new(),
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
        Some(Face { id: FaceId { blob: blob.id(), index: info.index() }, family, weight: info.weight().value(), metrics: face_metrics(blob.data(), info.index()) })
    }

    /// The face of the OS family `family` nearest to regular.
    fn system_face(&mut self, family: &str) -> Option<Face> {
        let found: FamilyInfo = self.fonts.collection.family_by_name(family)?;
        let info: &FontInfo = found.match_font(FontWidth::NORMAL, FontStyle::Normal, FontWeight::NORMAL, false)?;
        let blob: Blob<u8> = info.load(Some(&mut self.fonts.source_cache))?;
        Some(Face { id: FaceId { blob: blob.id(), index: info.index() }, family: found.name().to_string(), weight: info.weight().value(), metrics: face_metrics(blob.data(), info.index()) })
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
    /// `self.layout` drew as boxes, each once, in the text's order.
    fn families_of_missing_letters(&mut self, text: &str) -> Vec<u32> {
        let mut letters: Vec<char> = Vec::new();
        for line in self.layout.lines() {
            for_each_glyph(&line, |placed| {
                if placed.glyph.id == 0 {
                    letters.extend(text[placed.cluster.clone()].chars());
                }
            });
        }
        let mut families: Vec<u32> = Vec::new();
        for ch in letters {
            if let Some(family) = self.device_family_with(ch) {
                if !families.contains(&family) {
                    families.push(family);
                }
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

    /// What `swash` draws `font` with, read from the file the first time
    /// the font is asked for. `None` for bytes that are no font.
    fn swash_face(&mut self, font: &FontData) -> Option<SwashFace> {
        let id: FaceId = FaceId::of(font);
        if let Some(face) = self.swash_faces.get(&id) {
            return Some(*face);
        }
        let font_ref: FontRef = FontRef::from_index(font.data.data(), font.index as usize)?;
        let face: SwashFace = SwashFace { offset: font_ref.offset, key: font_ref.key, is_color: font_ref.color_palettes().len() > 0 || font_ref.color_strikes().len() > 0 };
        self.swash_faces.insert(id, face);
        Some(face)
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
    /// Returns whether the text is settled (`is_settled`).
    #[allow(clippy::too_many_arguments)]
    fn lay_out(&mut self, text: &str, font_size: f32, line_height: f32, max_width: Option<f32>, face: Option<&Face>, breaks_inside_words: bool) -> bool {
        self.build(text, font_size, line_height, max_width, face, breaks_inside_words, &[]);
        let (is_settled, is_glyph_missing): (bool, bool) = self.is_settled(face);
        if is_glyph_missing && !self.device_families.is_empty() {
            let families: Vec<u32> = self.families_of_missing_letters(text);
            if !families.is_empty() {
                self.build(text, font_size, line_height, max_width, face, breaks_inside_words, &families);
            }
        }
        is_settled
    }

    /// One `parley` layout of `text` into `self.layout`, naming `face`,
    /// the default face, the fallback files' families, and the device
    /// families `device_families` names by index.
    ///
    /// A tab is laid out as one space: `parley` has no tab stops, and
    /// draws a tab as the box of a missing letter.
    ///
    /// Lines are broken at `max_width`, where a word ends; `None`: one
    /// line per paragraph. `breaks_inside_words`: a word wider than the
    /// width is broken too, at this width and at any the layout's lines
    /// are broken at later.
    #[allow(clippy::too_many_arguments)]
    fn build(&mut self, text: &str, font_size: f32, line_height: f32, max_width: Option<f32>, face: Option<&Face>, breaks_inside_words: bool, device_families: &[u32]) {
        let without_tabs: String;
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
        builder.push_default(StyleProperty::FontFamily(family));
        builder.push_default(StyleProperty::FontSize(font_size));
        builder.push_default(StyleProperty::LineHeight(LineHeight::Absolute(line_height)));
        if let Some(face) = face {
            // The face's own weight, so no bold is made up for it.
            builder.push_default(StyleProperty::FontWeight(FontWeight::new(face.weight)));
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
        builder.build_into(&mut self.layout, text);
        // Every line starts at the box's left edge; `halign` then shifts
        // it (`shape_pass`). A right-to-left line (Arabic, Urdu, Hebrew)
        // otherwise sits against the right edge of the wrap width.
        self.layout.set_alignment(Alignment::Left, AlignmentOptions::default());
        self.layout.break_all_lines(max_width);
    }

    /// Whether the text in `self.layout` is settled: every glyph of it
    /// is a glyph of `face`. And whether a glyph is missing: a letter no
    /// font of the layout had, drawn as a box.
    ///
    /// Needed when a font is added later. The shaper asks the text's own
    /// face first, so a text that face drew whole comes out the same
    /// with any number of fonts added. A glyph from another face, or the
    /// box of a letter no face had, may come out of the new font.
    fn is_settled(&self, face: Option<&Face>) -> (bool, bool) {
        let (mut is_settled, mut is_glyph_missing): (bool, bool) = (face.is_some(), false);
        for line in self.layout.lines() {
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyph_run) = item else { continue };
                let is_missing: bool = glyph_run.glyphs().any(|glyph| glyph.id == 0);
                is_glyph_missing |= is_missing;
                if is_missing || face.is_none_or(|face| FaceId::of(glyph_run.run().font()) != face.id) {
                    is_settled = false;
                }
            }
        }
        (is_settled, is_glyph_missing)
    }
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
            FaceMetrics { ascent: m.ascent, descent: m.descent, units_per_em: m.units_per_em as f32 }
        })
        .filter(|m| m.units_per_em > 0.0 && m.ascent > 0.0)
        .unwrap_or(FaceMetrics::FALLBACK)
}

/// The width of `line` as a label counts it: without the space a
/// wrapped line ends on, with the spaces a paragraph ends on.
fn line_width(line: &Line<'_, ()>) -> f32 {
    let metrics = line.metrics();
    match line.break_reason() {
        BreakReason::Regular | BreakReason::Emergency => metrics.advance - metrics.hanging_advance,
        BreakReason::None | BreakReason::Explicit => metrics.advance,
    }
}

/// Where the first letter of `line` starts, in the layout's coordinates;
/// `is_rtl`: the paragraph runs right to left.
///
/// In such a paragraph the space a wrapped line ends on hangs off the
/// line's LEFT end, so the line's letters start that space further
/// right: the hanging space is left out of the start as it is out of
/// `line_width`.
fn line_start(line: &Line<'_, ()>, is_rtl: bool) -> f32 {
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

/// One glyph of a laid-out line, as `shape_pass` draws it.
struct PlacedGlyph<'r, 'a> {
    glyph: Glyph,
    /// The run the glyph is of: its font, and that font's variation
    /// coordinates.
    run: &'r Run<'a, ()>,
    /// The bytes of the text the glyph stands for: the cluster an emoji
    /// painter is asked for.
    cluster: std::ops::Range<usize>,
    /// The y of the run's baseline in the layout.
    baseline: f32,
}

/// Calls `each` with every glyph of `line`, left to right, at its place
/// in the layout.
fn for_each_glyph<'a>(line: &Line<'a, ()>, mut each: impl FnMut(PlacedGlyph<'_, 'a>)) {
    for item in line.items() {
        let PositionedLayoutItem::GlyphRun(glyph_run) = item else { continue };
        let run: &Run<'a, ()> = glyph_run.run();
        let mut placed = glyph_run.positioned_glyphs();
        // The run's clusters hold the same glyphs in the same order:
        // they tell which text each glyph stands for.
        for cluster in run.visual_clusters() {
            let range: std::ops::Range<usize> = cluster.text_range();
            for _ in cluster.glyphs() {
                let Some(glyph) = placed.next() else { return };
                each(PlacedGlyph { glyph, run, cluster: range.clone(), baseline: glyph_run.baseline() });
            }
        }
    }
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
            measure_cache: HashMap::new(),
            shape_cache: HashMap::new(),
            layouts: HashMap::new(),
            layout_text_bytes: 0,
            big_glyphs: HashMap::new(),
            big_glyph_bytes: 0,
            big_glyph_clock: 0,
            big_glyphs_checked_at: 0,
            work: TextWork::default(),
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
        self.measure_cache.clear();
        self.shape_cache.clear();
        self.layouts.clear();
        self.layout_text_bytes = 0;
    }

    /// Lays `text` out into `self.parley.layout`, its lines broken at
    /// `max_width` (`ParleyParts::build`).
    ///
    /// Returns whether the text is settled (`ParleyParts::is_settled`).
    fn lay_out(&mut self, text: &str, size: TextPx, max_width: Option<Px>, font: Option<&str>, breaks_inside_words: bool) -> bool {
        let line_height: Px = self.metrics(font).line_height(size);
        // Not `self.face`: the face is read while `self.parley` is
        // written.
        let face: Option<&Face> = font.and_then(|f| self.faces.get(split_style(f).0)).or(self.default_face.as_ref());
        // `parley` takes plain numbers: device pixels here.
        self.parley.lay_out(text, size.font_size.0, line_height.0, max_width.map(|width| width.0), face, breaks_inside_words)
    }

    /// Reads the lay-out of `text`, its lines broken as `lines` asks:
    /// calls `read` with it. Used by the measures.
    ///
    /// Needed beside `take_layout` for the short text
    /// (`LAYOUT_KEPT_FROM_BYTES`), which most texts are: it is laid out
    /// into the engine's own layout and read there, with no key hashed
    /// and nothing moved.
    ///
    /// Returns what `read` returned, and whether the text is settled
    /// (`ParleyParts::is_settled`).
    fn read_layout<R>(&mut self, text: &str, size: TextPx, font: Option<&str>, lines: Lines, read: impl FnOnce(&Layout<()>) -> R) -> (R, bool) {
        if text.len() < LAYOUT_KEPT_FROM_BYTES {
            let width: Option<Px> = lines.width();
            let started: Instant = Instant::now();
            let is_settled: bool = self.lay_out(text, size, width, font, width.is_some());
            self.work.texts_laid_out += 1;
            self.work.seconds_laying_out += started.elapsed().as_secs_f32();
            return (read(&self.parley.layout), is_settled);
        }
        let (key, layout): (u64, KeptLayout) = self.take_layout(text, size, font, lines);
        let answer: R = read(&layout.layout);
        let is_settled: bool = layout.is_settled;
        self.keep_layout(key, layout);
        (answer, is_settled)
    }

    /// Takes the lay-out of `text` out of the engine, its lines broken
    /// as `lines` asks. Used by every measure and shape that the engine
    /// has no kept answer for.
    ///
    /// Needed so a long text is laid out once, whoever asks first: a
    /// kept lay-out is handed out as it is, or with its lines broken
    /// again at the width asked for. Only a text with no kept lay-out is
    /// laid out, and a short text always is
    /// (`LAYOUT_KEPT_FROM_BYTES`).
    ///
    /// The lay-out is out of the engine while the caller reads it,
    /// because drawing its letters writes the engine. The caller hands
    /// it back with `keep_layout`.
    ///
    /// Returns the lay-out and its key for `keep_layout`.
    pub(crate) fn take_layout(&mut self, text: &str, size: TextPx, font: Option<&str>, lines: Lines) -> (u64, KeptLayout) {
        let is_kept: bool = text.len() >= LAYOUT_KEPT_FROM_BYTES;
        // A short text has no kept lay-out: no key is hashed for it.
        let key: u64 = if is_kept { layout_key(text, size, font) } else { 0 };
        if let Some(mut kept) = if is_kept { self.layouts.remove(&key) } else { None } {
            self.layout_text_bytes -= kept.text_bytes;
            if let Lines::At(width) = lines {
                // Bits, so a width that is no number equals itself.
                if width.map(|width| width.0.to_bits()) != kept.broken_at.map(|width| width.0.to_bits()) {
                    let started: Instant = Instant::now();
                    kept.layout.break_all_lines(width.map(|width| width.0));
                    kept.broken_at = width;
                    self.work.lines_broken_again += 1;
                    self.work.seconds_breaking_lines += started.elapsed().as_secs_f32();
                }
            }
            return (key, kept);
        }
        let width: Option<Px> = lines.width();
        let started: Instant = Instant::now();
        // A kept lay-out's lines may be broken at any width later.
        let is_settled: bool = self.lay_out(text, size, width, font, is_kept || width.is_some());
        // A long text's is a copy the size of the text: the engine's own
        // layout keeps its buffers for the next text. A short text's is
        // the engine's own layout itself, so it allocates nothing.
        let layout: Layout<()> = if is_kept { self.parley.layout.clone() } else { std::mem::take(&mut self.parley.layout) };
        self.work.texts_laid_out += 1;
        self.work.seconds_laying_out += started.elapsed().as_secs_f32();
        (key, KeptLayout { layout, is_kept, broken_at: width, is_settled, text_bytes: text.len() })
    }

    /// Hands a lay-out back to the engine (`take_layout`). Drops every
    /// other kept lay-out first when they are too many or of too much
    /// text (`LAYOUTS_KEPT`, `LAYOUT_TEXT_BYTES_KEPT`).
    pub(crate) fn keep_layout(&mut self, key: u64, kept: KeptLayout) {
        if !kept.is_kept {
            // The engine's own layout, with its buffers, for the next
            // text.
            self.parley.layout = kept.layout;
            return;
        }
        if self.layouts.len() >= LAYOUTS_KEPT || self.layout_text_bytes + kept.text_bytes > LAYOUT_TEXT_BYTES_KEPT {
            self.layouts.clear();
            self.layout_text_bytes = 0;
        }
        self.layout_text_bytes += kept.text_bytes;
        self.layouts.insert(key, kept);
    }

    /// Width and height in device pixels.
    pub fn measure(&mut self, text: &str, size: TextPx, max_width: Option<Px>, font: Option<&str>) -> SizePx {
        self.measured(text, size, max_width, font).size
    }

    /// The kept measure of `text` at `max_width`: its size and its line
    /// count. Measures the text when none is kept.
    pub(crate) fn measured(&mut self, text: &str, size: TextPx, max_width: Option<Px>, font: Option<&str>) -> KeptMeasure {
        let key = cache_key(text, size, max_width, font, Px::ZERO, 0);
        if let Some(kept) = self.measure_cache.get(&key) {
            return *kept;
        }
        let ((w, lines), is_settled): ((f32, f32), bool) = self.read_layout(text, size, font, Lines::At(max_width), |layout| {
            let mut w: f32 = 0.0;
            let mut lines: f32 = 0.0;
            for line in layout.lines() {
                w = w.max(line_width(&line));
                lines += 1.0;
            }
            (w, lines)
        });
        let h: Px = self.metrics(font).block_height(size, lines);
        let kept: KeptMeasure = KeptMeasure { size: SizePx { w: Px(w.ceil()), h }, lines: lines as u32, is_settled };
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
        let key = cache_key(text, size, None, font, Px::ZERO, NARROWEST_WRAP_KEY);
        if let Some(kept) = self.measure_cache.get(&key) {
            return kept.size.w;
        }
        // Read from the text's one lay-out, however its lines are
        // broken: the widest run of letters with no place between them
        // where a line may end, the spaces a line would end on left out.
        let (w, is_settled): (f32, bool) = self.read_layout(text, size, font, Lines::AsKept, |layout| layout.calculate_content_widths().min);
        let w: Px = Px(w.ceil());
        if self.measure_cache.len() >= CACHE_CAP {
            self.measure_cache.clear();
        }
        self.measure_cache.insert(key, KeptMeasure { size: SizePx { w, h: Px::ZERO }, lines: 0, is_settled });
        w
    }

    /// Makes the quads of those lines `lines` of `layout` that `kept`
    /// lacks, with the pen at the origin, and draws the letters of them
    /// that were not drawn before. Notes in `kept` which atlas pages and
    /// big glyphs the new quads use.
    ///
    /// `layout`: the lay-out of `text`, its lines broken at the width
    /// `kept` is of. `lines` ends at the text's last line or before.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn make_lines(&mut self, layout: &KeptLayout, text: &str, size: TextPx, font: Option<&str>, box_w: Px, halign: u8, lines: Range<u32>, kept: &mut KeptShape) {
        let (bold, is_italic) = Self::style(font);
        // Plain numbers from here to the quads: `parley` places glyphs in
        // numbers with no unit, device pixels all of them.
        let line_height: f32 = self.metrics(font).line_height(size).0;
        let box_w: f32 = box_w.0;
        let layout: &Layout<()> = &layout.layout;
        let first_new_quad: usize = kept.quads.len();
        for line_index in lines {
            if kept.is_line_made(line_index) {
                continue;
            }
            let Some(line) = layout.get(line_index as usize) else { break };
            let first_quad: usize = kept.quads.len();
            let line_w: f32 = line_width(&line);
            let shift = match halign {
                1 => ((box_w - line_w) / 2.0).max(0.0),
                2 => (box_w - line_w).max(0.0),
                _ => 0.0,
            };
            let start: f32 = line_start(&line, layout.is_rtl());
            // The baseline: the line's tallest font centered in the line
            // height (`cosmic-text` 0.19's place for it, see the top of
            // this file).
            let (mut max_ascent, mut max_descent): (f32, f32) = (0.0, 0.0);
            for item in line.items() {
                let PositionedLayoutItem::GlyphRun(glyph_run) = item else { continue };
                let metrics = glyph_run.run().font_metrics();
                max_ascent = max_ascent.max(metrics.ascent);
                max_descent = max_descent.max(metrics.descent);
            }
            let line_top: f32 = line_index as f32 * line_height;
            let line_y: f32 = line_top + (line_height - (max_ascent + max_descent)) / 2.0 + max_ascent;
            for_each_glyph(&line, |placed| {
                let (glyph_x, x_quarter): (i32, u8) = quarter_pixel(placed.glyph.x - start);
                let glyph_y: i32 = (placed.glyph.y - placed.baseline) as i32;
                let coords: u64 = if placed.run.normalized_coords().is_empty() {
                    0
                } else {
                    let mut h = std::collections::hash_map::DefaultHasher::new();
                    for coord in placed.run.normalized_coords() {
                        coord.to_bits().hash(&mut h);
                    }
                    h.finish()
                };
                let key: GlyphKey = GlyphKey { face: FaceId::of(placed.run.font()), glyph: placed.glyph.id as u16, font_size_bits: size.font_size.0.to_bits(), x_quarter, is_italic, coords };
                let Some(slot) = self.slot(key, bold, &placed, &text[placed.cluster.clone()]) else { return };
                if slot.width == 0 || slot.height == 0 {
                    return;
                }
                // Before the next glyph is packed: a glyph that empties a
                // page for itself never takes this one's.
                if slot.big_glyph.is_none() {
                    let atlas: &mut Atlas = if slot.color { &mut self.emoji } else { &mut self.letters };
                    atlas.note_used(page_bit(slot.page), self.frame);
                }
                kept.quads.push(GlyphQuad {
                    x: Px(shift.round() + glyph_x as f32 + slot.left as f32),
                    // Half of the line gap sits above each line;
                    // `block_height` counts none above the first, so
                    // every row moves up by half a gap.
                    y: Px((line_y - size.line_gap.0 / 2.0).round() + glyph_y as f32 - slot.top as f32),
                    w: Px(slot.width as f32),
                    h: Px(slot.height as f32),
                    uv: [slot.u0, slot.v0, slot.u1, slot.v1],
                    color: slot.color,
                    page: slot.page,
                    big_glyph: slot.big_glyph,
                });
            });
            kept.note_line_made(line_index, first_quad);
        }
        for quad in &kept.quads[first_new_quad..] {
            if quad.big_glyph.is_some() {
                kept.has_big_glyph = true;
            } else if quad.color {
                kept.emoji_pages |= page_bit(quad.page);
            } else {
                kept.letter_pages |= page_bit(quad.page);
            }
        }
    }

    /// The slot of one glyph, rasterizing it on first sight. An emoji (a
    /// glyph of a color font) goes to the host painter when there is
    /// one, else to swash; a letter to swash.
    fn slot(&mut self, key: GlyphKey, bold: bool, placed: &PlacedGlyph<'_, '_>, cluster: &str) -> Option<Slot> {
        if self.host_color_glyph_painter.is_some() && self.parley.swash_face(placed.run.font()).is_some_and(|face| face.is_color) {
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
        let slot = self.rasterize(key, bold, placed);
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
    fn swash_image(&mut self, key: GlyphKey, placed: &PlacedGlyph<'_, '_>) -> Option<Image> {
        let font: &FontData = placed.run.font();
        let face: SwashFace = self.parley.swash_face(font)?;
        let font_ref: FontRef = FontRef { data: font.data.data(), offset: face.offset, key: face.key };
        let mut scaler = self.parley.scaler.builder(font_ref).size(f32::from_bits(key.font_size_bits)).hint(true).normalized_coords(placed.run.normalized_coords().iter().map(|coord| coord.to_bits())).build();
        Render::new(&[Source::ColorOutline(0), Source::ColorBitmap(StrikeWith::BestFit), Source::Outline])
            .format(Format::Alpha)
            .offset(Vector::new(f32::from(key.x_quarter) * 0.25, 0.0))
            .transform(if key.is_italic { Some(Transform::skew(Angle::from_degrees(14.0), Angle::from_degrees(0.0))) } else { None })
            .render(&mut scaler, key.glyph)
    }

    fn rasterize(&mut self, key: GlyphKey, bold: bool, placed: &PlacedGlyph<'_, '_>) -> Option<Slot> {
        let img: Image = self.swash_image(key, placed)?;
        let (mut w, mut h) = (img.placement.width, img.placement.height);
        let (mut left, mut top) = (img.placement.left, img.placement.top);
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
        let mut data: Cow<[u8]> = Cow::Borrowed(&img.data);
        if bold {
            let grow: u32 = (f32::from_bits(key.font_size_bits) * BOLD_GROW_PER_PX).round().max(1.0) as u32;
            data = Cow::Owned(embolden(&img.data, w, h, grow));
            w += 2 * grow;
            h += 2 * grow;
            left -= grow as i32;
            top += grow as i32;
        }
        if w.max(h) > ATLAS_GLYPH_MAX_PX {
            return Some(self.keep_big_glyph(&data, w, h, left, top, false));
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

        e.parley.lay_out(arabic, 24.0, 30.0, None, face.as_ref(), false);
        assert!(e.parley.is_settled(face.as_ref()).1, "Roboto has no Arabic letter: boxes");

        e.parley.scan_folders(&["C:/Windows/Fonts"]);
        assert!(e.parley.device_families.len() > 10, "{} families", e.parley.device_families.len());
        let first_scan: Vec<String> = e.parley.device_families.clone();

        assert!(!e.parley.lay_out(arabic, 24.0, 30.0, None, face.as_ref(), false), "another font's glyphs: not settled");
        assert!(!e.parley.is_settled(face.as_ref()).1, "a letter is still a box");
        assert_eq!(e.parley.device_family_of.len(), 4, "each missing letter was looked up once");

        assert!(e.parley.lay_out("Latin", 24.0, 30.0, None, face.as_ref(), false), "Roboto draws it whole");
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

        e.parley.lay_out("Clock", 24.0, 30.0, None, icon_face.as_ref(), false);
        let mut drawn_by: Vec<FaceId> = Vec::new();
        for line in e.parley.layout.lines() {
            for_each_glyph(&line, |placed| drawn_by.push(FaceId::of(placed.run.font())));
        }
        assert_eq!(drawn_by, vec![default.id; 5], "each letter of Clock, by the default face");
        assert!(e.parley.device_family_of.is_empty(), "no letter was looked up in the scanned families");
    }
}
