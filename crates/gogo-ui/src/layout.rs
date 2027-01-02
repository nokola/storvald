//! The layout pass: `layout(page, resolved, viewport, text) -> Vec<RectEpx>`.
//! Pure — nothing is written back into the page. Measure and arrange, two
//! questions with two names:
//!
//! - `size_at(node, width)` — MEASURE: the box the node wants given the
//!   width its parent can offer (wrapped text and Flow rows need it).
//!   Hugging parents, cross axes and "the height at the width I got" ask
//!   this. Memoized per pass.
//! - `main_min(node, axis)` — how much a child gets when its parent was
//!   told its size and is splitting it: a `fill` child's `min_*` only (it
//!   takes its share of what's left), any other child its own size.
//!
//! A parent is either TOLD its size (`width=300`, `width=fill`, the
//! screen) or ASKS its children (`width=hug`, or an aligned axis with no
//! width word).
//! - Parent that asks its children ("how wide do you need to be?"): a
//!   `fill` child answers with its content, like any other child. There is
//!   nothing to share yet, so "fill" has nothing to say here.
//! - Parent that was told its size ("I'm 300 wide, split it"): fixed
//!   children take their size, `fill` children share what's left. A fill
//!   child never goes under its content or its `min_width`, whichever is
//!   more (`main_min`).
//!
//! - `star_split` — ARRANGE along an axis: fixed slots take their size,
//!   fills share what is left by weight, a fill under its floor takes the
//!   floor and the rest re-share (Godot BoxContainer / WPF star).
//!
//! Then `place` lays each child into its slot top-down. Semantics follow
//! the spec's Placement section: the sizing triad, alignment as position
//! only, margins as inset / offset / pin, `spacing`/`gap` in stacks,
//! weighted fills, Layers minimum = biggest child, Scroll content takes
//! the viewport.
//!
//! Two roads: `layout` lays the whole page out from scratch (the
//! reference, and what a one-off caller wants); `LayoutCache` keeps the
//! last answer and, after a change that reaches a few nodes, re-lays only
//! their subtrees up to the first box whose size cannot depend on its
//! children (B36-DES stage 3). The two must agree bit for bit — the
//! equivalence pin runs both after every step.

use std::cell::{Cell, Ref, RefCell, RefMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use crate::locale::Locale;
use crate::page::*;
use crate::prop::{self, Allow, Bars, Cells, ClipText, Layout, PropValue};
use crate::frame::Frame;
use crate::draw::TextAlign;
use crate::drop_down::{ARROW_EPX, ARROW_GAP, ROW_MARK_EPX};
use crate::rich::{FormatId, LineBox, NO_RICH, RichStr, RichText};
use crate::runtime::{ResolveChanges, Resolved, RowWindowLook, WindowRowLook};
use crate::tree::Children;

pub use crate::units::RectEpx;
use crate::units::*;

mod story;
pub use story::{AxisStory, ParentRoom, SizeStory, SizeWhy, StackLine, size_story};

/// What a node shows as words (`Lay::text_extent`): letters in
/// one format, or a rich text.
#[derive(Clone, Copy)]
enum ShownText<'a> {
    Plain(&'a str),
    Rich(RichStr<'a>),
}

/// Text measurement the caller supplies (the crate never shapes text).
pub trait TextMeasure {
    /// Width and height of `text` at `font_size`; wrapped at
    /// `max_width` when given. `font` = the file key from `font=`.
    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx;
    /// `measure`, with `letter_spacing` of room after each letter
    /// (`letter_spacing=` on a Label).
    ///
    /// A measurer that shapes text measures it so (`gogo_text`'s does).
    /// As written here it is right for one line: the room is added for
    /// each letter of `text`.
    fn measure_spaced(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>, letter_spacing: Epx) -> SizeEpx {
        let size: SizeEpx = self.measure(text, font_size, max_width, font);
        SizeEpx { w: (size.w + letter_spacing * text.chars().count() as f32).max(Epx::ZERO), h: size.h }
    }
    /// The narrowest `text` folds to: the width of its longest word, with
    /// lines ending only between words.
    ///
    /// Needed because a wrapping label that fills what is left of a Row
    /// keeps room for its longest word. `measure` at a wrap width of 0
    /// cannot answer it: a text engine then breaks between letters and
    /// answers one letter's width, and the label wraps one letter per
    /// line.
    ///
    /// This default measures every word alone, split at white space. A
    /// measure that shapes text answers from its own line breaker, which
    /// also knows the scripts written without spaces.
    fn narrowest_wrap(&self, text: &str, font_size: Epx, font: Option<&str>) -> Epx {
        text.split_whitespace().map(|word| self.measure(word, font_size, None, font).w).fold(Epx::ZERO, Epx::max)
    }
    /// How far under the top of `text`, measured as `measure` measures it,
    /// the letters of its first line stand: their baseline.
    ///
    /// Needed to put two texts of two sizes on one line
    /// (`valign=baseline`). A measure for a screen answers a whole number
    /// of its pixels, as its renderer draws the letters.
    ///
    /// This default answers four fifths of a line. A measure that shapes
    /// text answers where it draws the letters.
    fn first_baseline(&self, _text: &str, font_size: Epx, _max_width: Option<Epx>, font: Option<&str>) -> Epx {
        self.measure("", font_size, None, font).h * 0.8
    }
    /// `first_baseline` for a rich text, as `measure_rich` is `measure`.
    fn first_baseline_rich(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> Epx {
        self.first_baseline(rich.text(), font_size, max_width, font)
    }
    /// `measure` for a rich text (`Value::VRich`): `font_size` and `font`
    /// are the label's, for a run whose format has none of its own.
    ///
    /// This default measures the letters as plain text, in the label's
    /// font and size. A measure that shapes text answers with each format's
    /// font and size.
    fn measure_rich(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        self.measure(rich.text(), font_size, max_width, font)
    }
    /// `narrowest_wrap` for a rich text, as `measure_rich` is `measure`.
    /// Where the runs of a rich text sit as a Label draws it: for each
    /// run, one rectangle for each line it is on, its line's height, with
    /// its format, pushed to `places`. Asked only for a text with a format
    /// with a `tap`.
    ///
    /// Needed for a press on a part of a text: a `Run` with
    /// `on:activate=` or `url=` is pressed where its words are drawn, and
    /// the other words keep a finger's reach off theirs.
    ///
    /// This default pushes nothing, so no part of a text takes a press. A
    /// measure that lays text out answers.
    fn rich_places(&self, _shown: ShownRich<'_>, _places: &mut Vec<(FormatId, RectEpx)>) {}

    /// Where the boxes in a rich text's lines sit as a Label draws it
    /// (`RichStr::boxes`, sizes filled in): each box's node with its room
    /// in the line, its margins in, pushed to `boxes`.
    ///
    /// Needed to place a sentence's `{name}` child where its line put it.
    ///
    /// This default pushes nothing, so a box's node stays unplaced. A
    /// measure that lays text out answers.
    fn rich_boxes(&self, _shown: ShownRich<'_>, _boxes: &mut Vec<(NodeId, RectEpx)>) {}

    /// `at` moved to the nearest whole pixel of the screen: where a
    /// renderer puts the corner of a text laid out at `at`.
    ///
    /// Needed by a box placed a count of pixels from a text's corner (a
    /// task's Check in a Document's block): placed from the corner as
    /// laid out, a renderer rounds the box apart from the letters, and
    /// it sits a pixel higher on one line than on the next.
    ///
    /// This default answers `at`: a measure with no screen has no pixels.
    fn on_pixel(&self, at: Epx) -> Epx {
        at
    }

    /// The byte of a rich text's letters, as `shown` draws them, that a
    /// caret at `at` stands before: on a letter, the nearer side of it;
    /// past a line's end, the line's end. `at` is in the space
    /// `shown.rect` is in.
    ///
    /// Needed to select a Document's words with a finger or the mouse: a
    /// press says where a selection starts, a drag where it ends.
    ///
    /// This default answers 0. A measure that lays text out answers.
    fn rich_index_at(&self, _shown: ShownRich<'_>, _at: PointEpx) -> usize {
        0
    }

    /// The bytes of the word of a rich text, as `shown` draws it, that
    /// `at` is on: what a double click selects.
    ///
    /// This default answers the empty range at `rich_index_at`.
    fn rich_word_at(&self, shown: ShownRich<'_>, at: PointEpx) -> std::ops::Range<usize> {
        let index: usize = self.rich_index_at(shown, at);
        index..index
    }

    /// Where a caret can stand in `text`, its lines folded at `width`, as
    /// a wrapping label draws it: written to `places`, which is empty.
    ///
    /// Needed by an Input of many lines (`crate::field`): Up, Down, a
    /// press and the selection are read from these places.
    ///
    /// This default measures each letter alone and folds between words. A
    /// measure that shapes text answers from its own line breaker.
    fn caret_places(&self, text: &str, font_size: Epx, width: Epx, font: Option<&str>, places: &mut crate::field::CaretPlaces) {
        crate::field::places_by_letters(text, width, places, |letter| self.measure(letter, font_size, None, font).w);
        let line: Epx = self.measure("", font_size, None, font).h;
        (places.pitch, places.line_height) = (line, line);
    }

    /// The rectangles that each of `ranges`, bytes of a rich text, covers as
    /// `shown` draws it, one for each line it is on, pushed to `rects`. The
    /// ranges come in the text's order, none over another.
    ///
    /// Needed to draw a selection's highlight under its words. All of a text's
    /// places at once, because one line may have thousands (a word looked for
    /// in a file that is one line), and each asked alone is a walk along it.
    ///
    /// This default pushes nothing. A measure that lays text out answers.
    fn rich_range_rects(&self, _shown: ShownRich<'_>, _ranges: &[std::ops::Range<usize>], _rects: &mut Vec<RectEpx>) {}

    fn narrowest_wrap_rich(&self, rich: RichStr<'_>, font_size: Epx, font: Option<&str>) -> Epx {
        self.narrowest_wrap(rich.text(), font_size, font)
    }
    /// A bitmap's own size in its own pixels, for `aspect=natural`
    /// (`None` = unknown). `key` is the build-wide image id
    /// (`Draw::Image` carries the same), so a host answers from a table,
    /// not a string match.
    fn image_size(&self, _key: ImageKey) -> Option<SizePx> {
        None
    }
    /// The picture at `address`, an address a text names
    /// (`![words](address)`): `res://` for one the build holds, a path of
    /// a file, or a web address. A relative path is read against
    /// `folder`, the folder code gave the text (`Runtime::set_markdown_in`);
    /// with none it is `Missing`.
    ///
    /// Needed so a text shows its pictures in its first frame when they
    /// are known: the build's pictures have their sizes from the start.
    /// A picture still loading shows its words, and the text is written
    /// again once `pictures_serial` changes.
    ///
    /// This default finds none, so every picture shows its words. A host
    /// that loads pictures answers.
    fn find_picture(&self, _address: &str, _folder: Option<&std::path::Path>) -> FoundPicture {
        FoundPicture::Missing
    }
    /// A number that changes each time a picture `find_picture` answered
    /// `Loading` for lands or fails.
    ///
    /// Needed so a text whose pictures were loading asks again, once a
    /// frame at most, and only when one of them may have changed.
    fn pictures_serial(&self) -> u64 {
        0
    }
    /// Size of the ad banner an `AdBanner` box
    /// holds when the box's content is `width` wide; `None` asks for the
    /// standard banner, the one a box that hugs takes. Answers `None`
    /// when host has no ad service.
    ///
    /// Needed because only an ad service knows how tall its banner is
    /// for a width, and it knows before any ad loads: the box keeps that
    /// room from its first layout.
    fn ad_banner_size(&self, _width: Option<Epx>) -> Option<SizeEpx> {
        None
    }
    /// A number that changes whenever this measure would answer the same
    /// question differently (another epx, another default font, an image
    /// whose size the host learned since). Needed because the retained
    /// layout (`LayoutCache`) keeps measured sizes between frames and
    /// only re-measures what the page changed — it cannot see the host's
    /// side, so the host says so here and the cache takes the full road.
    /// A measure that never changes answers a constant.
    fn identity(&self) -> u64 {
        0
    }
}

/// Rectangle of the banner in the `AdBanner` box `node`, laid out at
/// `rect`: the box less its padding and its border.
///
/// Needed by a host that shows the banner: it sits where layout measured
/// it (`TextMeasure::ad_banner_size` is the size of this rectangle).
pub fn ad_banner_rect(page: &Page, res: &Resolved, node: NodeId, rect: RectEpx) -> RectEpx {
    let placement: &Placement = res.placement_of(node);
    let border: Epx = res.length(page, node, PropKey::BorderThickness).unwrap_or(Epx::ZERO);
    let safe: [Epx; 4] = res.safe.to_array();
    let mut inset: [Epx; 4] = placement.padding;
    for edge in 0..4 {
        if placement.padding_safe[edge] {
            inset[edge] += safe[edge];
        }
        inset[edge] += border;
    }
    rect.inset(EdgesEpx::from_array(inset))
}

/// What a host knows of a picture a text names (`TextMeasure::
/// find_picture`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FoundPicture {
    /// It shows: its key, as `Draw::Image` names a picture, and its own
    /// size in pixels, one pixel per layout unit.
    Ready { image: ImageKey, size: WholeSizePx },
    /// It is on its way: its words show until it lands.
    Loading,
    /// There is none to show: no such file, a file that is no picture, a
    /// relative path with no folder, web pictures turned off. Its words
    /// show.
    Missing,
}

/// A rich text as a Label draws it (`Draw::RichText`), for
/// `TextMeasure::rich_places`.
#[derive(Clone, Copy, Debug)]
pub struct ShownRich<'a> {
    pub rich: RichStr<'a>,
    /// The Label's own size, for a run whose format has none.
    pub font_size: Epx,
    /// The Label's text box: its rectangle inside its padding and border.
    pub rect: RectEpx,
    pub halign: TextAlign,
    pub valign: TextAlign,
    pub is_wrapped: bool,
    /// The Label's own font, for a run whose format has none.
    pub font: Option<&'a str>,
}

/// A fixed-advance fake for tests and headless layout: 0.55 em per char,
/// 1.25 em line height, word wrap.
pub struct FixedAdvance;

impl FixedAdvance {
    /// Where each letter of `shown`'s text sits, as `rich_places` lays it
    /// out: its line and its column, a letter per column.
    fn letter_places(shown: ShownRich<'_>) -> Vec<(u32, u32)> {
        let advance: Epx = shown.font_size * 0.55;
        let text: &str = shown.rich.text();
        let mut at: Vec<(u32, u32)> = Vec::with_capacity(text.len());
        let (mut line, mut column): (u32, u32) = (0, 0);
        for (index, word) in text.split(' ').enumerate() {
            let letters: u32 = word.chars().count() as u32;
            let with_space: u32 = if column > 0 { column + 1 + letters } else { letters };
            if shown.is_wrapped && column > 0 && with_space as f32 * advance > shown.rect.w {
                line += 1;
                column = 0;
            }
            if index > 0 && column > 0 {
                at.push((line, column));
                column += 1;
            } else if index > 0 {
                // A space at the start of a line takes no room.
                at.push((line, column));
            }
            for _ in word.chars() {
                at.push((line, column));
                column += 1;
            }
        }
        at
    }

    /// A rich text with boxes laid out as `measure` lays words out: a box
    /// is a word as wide as it (`LineBox::size`), and a line as tall as
    /// its tallest box, which sits at the line's bottom, or in its middle
    /// when centered. `max_width`: where lines break, `None` for one line.
    ///
    /// Returns the text's size; each box's node and room, from the
    /// text's top left at `origin`, pushed to `boxes` when given.
    fn lay_out_boxes(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, origin: PointEpx, boxes: Option<&mut Vec<(NodeId, RectEpx)>>) -> SizeEpx {
        let advance: Epx = font_size * 0.55;
        let line_h: Epx = font_size * 1.25;
        let line_boxes: &[LineBox] = rich.boxes();
        let picture_size = |line_box: &LineBox| crate::rich::picture_box_size(&LineBox { size: line_box.size * rich.zoom(), ..*line_box }, max_width);
        // Each box's number, line and left; each line's height.
        let mut placed: Vec<(usize, usize, Epx)> = Vec::new();
        let mut heights: Vec<Epx> = vec![line_h];
        let (mut line, mut line_w, mut widest): (usize, Epx, Epx) = (0, Epx::ZERO, Epx::ZERO);
        let mut word_start: usize = 0;
        for word in rich.text().split(' ') {
            let mut word_boxes: Vec<(usize, Epx)> = Vec::new();
            let mut w: Epx = Epx::ZERO;
            for (offset, letter) in word.char_indices() {
                let found: Option<usize> = (letter == '\u{FFFC}').then(|| line_boxes.iter().position(|line_box| line_box.at as usize == word_start + offset)).flatten();
                match found {
                    Some(index) => {
                        word_boxes.push((index, w));
                        w += picture_size(&line_boxes[index]).w;
                    }
                    None => w += advance,
                }
            }
            let mut left: Epx = if line_w > Epx::ZERO { line_w + advance } else { Epx::ZERO };
            if line_w > Epx::ZERO && max_width.is_some_and(|max_w| left + w > max_w) {
                widest = widest.max(line_w);
                line += 1;
                heights.push(line_h);
                left = Epx::ZERO;
            }
            for (index, x) in word_boxes {
                heights[line] = heights[line].max(picture_size(&line_boxes[index]).h);
                placed.push((index, line, left + x));
            }
            line_w = left + w;
            word_start += word.len() + 1;
        }
        widest = widest.max(line_w);
        if let Some(boxes) = boxes {
            for (index, on_line, x) in placed {
                let line_box: LineBox = LineBox { size: line_boxes[index].size * rich.zoom(), ..line_boxes[index] };
                // A picture's box and a task's hold no node to place.
                if !line_box.is_node() {
                    continue;
                }
                let top: Epx = heights[..on_line].iter().fold(Epx::ZERO, |sum, h| sum + *h);
                let room: Epx = heights[on_line] - line_box.size.h;
                let y: Epx = top + if line_box.is_centered { room / 2.0 } else { room };
                boxes.push((line_box.node, RectEpx { x: origin.x + x, y: origin.y + y, w: line_box.size.w, h: line_box.size.h }));
            }
        }
        let h: Epx = heights.iter().fold(Epx::ZERO, |sum, h| sum + *h);
        SizeEpx { w: max_width.map_or(widest, |max_w| widest.min(max_w)), h }
    }
}

impl TextMeasure for FixedAdvance {
    fn measure_rich(&self, rich: RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
        if rich.boxes().is_empty() {
            return self.measure(rich.text(), font_size, max_width, font);
        }
        self.lay_out_boxes(rich, font_size, max_width, PointEpx::ZERO, None)
    }

    fn narrowest_wrap_rich(&self, rich: RichStr<'_>, font_size: Epx, font: Option<&str>) -> Epx {
        if rich.boxes().is_empty() {
            return self.narrowest_wrap(rich.text(), font_size, font);
        }
        // Each word alone on its line: the widest one.
        let mut widest: Epx = Epx::ZERO;
        let mut word_start: usize = 0;
        for word in rich.text().split(' ') {
            let w: Epx = word
                .char_indices()
                .map(|(offset, letter)| match (letter == '\u{FFFC}').then(|| rich.boxes().iter().find(|line_box| line_box.at as usize == word_start + offset)).flatten() {
                    Some(line_box) => line_box.size.w * rich.zoom(),
                    None => font_size * 0.55,
                })
                .fold(Epx::ZERO, |sum, w| sum + w);
            widest = widest.max(w);
            word_start += word.len() + 1;
        }
        widest
    }

    /// Lays the boxes out as `measure_rich` does, from the text box's top
    /// left whatever its alignment.
    fn rich_boxes(&self, shown: ShownRich<'_>, boxes: &mut Vec<(NodeId, RectEpx)>) {
        let max_width: Option<Epx> = shown.is_wrapped.then_some(shown.rect.w);
        self.lay_out_boxes(shown.rich, shown.font_size, max_width, PointEpx { x: shown.rect.x, y: shown.rect.y }, Some(boxes));
    }

    /// Lays the letters out as `measure` does, from the text box's top
    /// left whatever its alignment: each word on the line it fits.
    fn rich_places(&self, shown: ShownRich<'_>, places: &mut Vec<(FormatId, RectEpx)>) {
        let advance: Epx = shown.font_size * 0.55;
        let line_h: Epx = shown.font_size * 1.25;
        let text: &str = shown.rich.text();
        let at: Vec<(u32, u32)> = FixedAdvance::letter_places(shown);
        let mut letter: usize = 0;
        for (bytes, format) in shown.rich.spans() {
            let count: usize = text[bytes].chars().count();
            let mut first: usize = letter;
            while first < letter + count {
                let line_of: u32 = at[first].0;
                let last: usize = (first..letter + count).take_while(|index| at[*index].0 == line_of).last().unwrap_or(first);
                let (x0, x1): (f32, f32) = (at[first].1 as f32, at[last].1 as f32 + 1.0);
                let rect: RectEpx = RectEpx::new(shown.rect.x.0 + (x0 * advance).0, shown.rect.y.0 + (line_of as f32 * line_h).0, ((x1 - x0) * advance).0, line_h.0);
                places.push((format, rect));
                first = last + 1;
            }
            letter += count;
        }
    }

    /// The letter whose middle is past `at` on `at`'s line, as
    /// `rich_places` lays the letters out; the line's end past its last.
    fn rich_index_at(&self, shown: ShownRich<'_>, at: PointEpx) -> usize {
        let advance: Epx = shown.font_size * 0.55;
        let line_h: Epx = shown.font_size * 1.25;
        let text: &str = shown.rich.text();
        let places: Vec<(u32, u32)> = FixedAdvance::letter_places(shown);
        let Some(last_line) = places.last().map(|(line, _)| *line) else { return 0 };
        let line: u32 = (((at.y - shown.rect.y) / line_h).floor().max(0.0) as u32).min(last_line);
        let column: f32 = (at.x - shown.rect.x) / advance;
        let mut end: usize = 0;
        for ((byte, letter), (on_line, on_column)) in text.char_indices().zip(places) {
            if on_line < line {
                continue;
            }
            if on_line > line {
                return byte;
            }
            if column < on_column as f32 + 0.5 {
                return byte;
            }
            end = byte + letter.len_utf8();
        }
        end
    }

    /// The letters and digits around `rich_index_at`, as a word ends at a
    /// space or a comma; on any other letter, that letter.
    fn rich_word_at(&self, shown: ShownRich<'_>, at: PointEpx) -> std::ops::Range<usize> {
        let text: &str = shown.rich.text();
        let index: usize = self.rich_index_at(shown, at).min(text.len());
        let is_word = |letter: char| letter.is_alphanumeric();
        let start: usize = text[..index].char_indices().rev().take_while(|(_, letter)| is_word(*letter)).last().map_or(index, |(at, _)| at);
        let end: usize = text[index..].char_indices().find(|(_, letter)| !is_word(*letter)).map_or(text.len(), |(at, _)| index + at);
        if start == end {
            return index..text[index..].chars().next().map_or(index, |letter| index + letter.len_utf8());
        }
        start..end
    }

    /// Each line's letters of each range, as `rich_places` lays them out.
    fn rich_range_rects(&self, shown: ShownRich<'_>, ranges: &[std::ops::Range<usize>], rects: &mut Vec<RectEpx>) {
        let advance: Epx = shown.font_size * 0.55;
        let line_h: Epx = shown.font_size * 1.25;
        let text: &str = shown.rich.text();
        for bytes in ranges {
            let mut run: Option<(u32, u32, u32)> = None;
            let mut push = |line: u32, from: u32, to: u32| rects.push(RectEpx::new(shown.rect.x.0 + (from as f32 * advance).0, shown.rect.y.0 + (line as f32 * line_h).0, ((to - from) as f32 * advance).0, line_h.0));
            for ((byte, _), (line, column)) in text.char_indices().zip(FixedAdvance::letter_places(shown)) {
                if !bytes.contains(&byte) {
                    continue;
                }
                run = match run {
                    Some((on_line, from, _)) if on_line == line => Some((line, from, column + 1)),
                    Some((on_line, from, to)) => {
                        push(on_line, from, to);
                        Some((line, column, column + 1))
                    }
                    None => Some((line, column, column + 1)),
                };
            }
            if let Some((line, from, to)) = run {
                push(line, from, to);
            }
        }
    }

    fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, _font: Option<&str>) -> SizeEpx {
        let advance: Epx = font_size * 0.55;
        let line_h: Epx = font_size * 1.25;
        // A line break ends a line; the lines after it are as tall.
        if let Some((line, rest)) = text.split_once('\n') {
            let (first, rest): (SizeEpx, SizeEpx) = (self.measure(line, font_size, max_width, None), self.measure(rest, font_size, max_width, None));
            return SizeEpx { w: first.w.max(rest.w), h: first.h + rest.h };
        }
        let Some(max_w) = max_width else {
            let chars = text.chars().count() as f32;
            return SizeEpx { w: chars * advance, h: line_h };
        };
        let mut lines = 1.0;
        let mut line_w: Epx = Epx::ZERO;
        let mut widest: Epx = Epx::ZERO;
        for word in text.split(' ') {
            let w: Epx = word.chars().count() as f32 * advance;
            let with_space: Epx = if line_w > Epx::ZERO { line_w + advance + w } else { w };
            if line_w > Epx::ZERO && with_space > max_w {
                lines += 1.0;
                widest = widest.max(line_w);
                line_w = w;
            } else {
                line_w = with_space;
            }
        }
        widest = widest.max(line_w);
        SizeEpx { w: widest.min(max_w), h: lines * line_h }
    }
}

pub const DEFAULT_FONT_SIZE: Epx = Epx(15.0);
/// How far a Tree moves a row's content in for each level, when its line
/// writes no `indent=`.
pub const DEFAULT_TREE_INDENT: Epx = Epx(16.0);
/// Air a wrapping label's bound gets past the width it is granted — float
/// noise, not a visible size (see the Label measure).
const WRAP_SLACK_EPX: Epx = Epx(0.01);
/// The narrowest a `CodeLines` that fills gets, in ems of its Document's text.
const CODE_LINES_LEAST_EM: f32 = 6.0;
/// A Button with no `padding` declared gets this air around its content.
pub const BUTTON_PADDING: [Epx; 4] = [Epx(12.0), Epx(6.0), Epx(12.0), Epx(6.0)];
pub const SLIDER_HEIGHT: Epx = Epx(32.0);
/// The Slider's knob; the pointer math parks its edges at the track's ends.
pub const SLIDER_KNOB_EPX: Epx = Epx(16.0);
pub const INPUT_HEIGHT: Epx = Epx(36.0);
/// The native Check/Radio mark (no body of its own): a 20-epx square / ring.
pub const CHECK_BOX_EPX: Epx = Epx(20.0);
/// The native Toggle switch: a 44×22 pill.
pub const TOGGLE_PILL: SizeEpx = SizeEpx::new(44.0, 22.0);
/// A bare Toggle's minimum height. Needed because a 22-epx pill is too
/// small a finger target — the box is at least this tall and the pill
/// draws centered in it (GPAR92, user 2026-08-31; the addon's toggle
/// template keeps the same floor).
pub const TOGGLE_TOUCH_EPX: Epx = Epx(44.0);
/// Air between a native mark and its text.
pub const MARK_TEXT_GAP: Epx = Epx(8.0);
/// How thick a scroll bar is under a mouse, and the room `bars=always` and
/// `bars=reserve` hold for it.
pub const SCROLL_BAR_EPX: Epx = Epx(10.0);

/// Does this kind place its children itself (a container), or do the
/// children place themselves in it (a free parent)? The addon's defaults
/// key off this split — its alias table (`gogo_resolver.gd` TYPE_ALIASES)
/// makes these kinds a Godot `Container`, and a Container honours size
/// flags where a plain `Control` ignores them. The Image centring default
/// (`image_center_default`) is one such flag, so it holds under a Panel
/// and not under a Layers or a Button (docs/todo-bugs.md B28-DES: the
/// Rust roads had lumped Panel with Layers). `Choice` is a stack here (a
/// scope in the addon); `List` bodies its statics in a VBoxContainer
/// (`controls/list_root.gd`). Not here: `GridRow` and `Repeat` are not
/// boxes — a cell's parent is the Grid, a repeat's items take the host's
/// slots — see `placing_parent_kind`.
pub fn is_container(kind: Kind) -> bool {
    matches!(kind, Kind::Row | Kind::Toolbar | Kind::TitleBar | Kind::Column | Kind::Choice | Kind::Panel | Kind::ListItem | Kind::Tab | Kind::TreeItem | Kind::Grid | Kind::Scroll | Kind::Flow | Kind::Tiles | Kind::List | Kind::Tabs | Kind::Tree | Kind::Document)
}

/// An Image sized on both axes with no alignment written is an exact
/// CENTRED box in a container parent (WPF Image parity, the addon's D28:
/// `img_center` sets Godot's shrink-centre size flags, which only a
/// Container honours — spec "Image", REFERENCE.md "Image"). Under a free
/// parent (Layers, View) the addon writes no anchor and the Image
/// sits at the start edge, so the default is gated on `is_container`. In a
/// Button it is in the middle as anything is (`Lay::is_centered_in_button`).
/// One helper for every road that places children — stack, general
/// (`place`, whose parent may be a Panel), Flow — so the scope cannot
/// drift per road again (todo-bugs.md B28: the clone page's thumbnail sat
/// at the top of its row because only the stack road centred). Tiles is
/// the one container road that skips it (`place_tiles`).
fn image_center_default(parent_kind: Kind, kind: Kind, p: &mut Placement) {
    // A Toolbar's tools: each in the middle of its height, as a toolbar's
    // buttons and the lines between them are.
    if parent_kind == Kind::Toolbar && p.valign == Align::AlignUnset {
        p.valign = Align::Center;
    }
    if kind != Kind::Image || !is_container(parent_kind) {
        return;
    }
    if !(matches!(p.width, Len::Exact(_)) && matches!(p.height, Len::Exact(_))) {
        return;
    }
    if p.halign == Align::AlignUnset {
        p.halign = Align::Center;
    }
    if p.valign == Align::AlignUnset {
        p.valign = Align::Center;
    }
}

/// Which axis an `aspect=` derives the other from, once the sizing words
/// are read (`Lay::aspect_drive`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AspectDrive {
    /// The width is spelled (or, bare, the parent's offer): the height follows.
    Width,
    /// The height is spelled and the width is not: the width follows.
    Height,
    /// Both axes `fill` or both bare on a numeric ratio: the largest
    /// ratio box that fits, centred.
    Fit,
}

/// One `size_at` answer a node keeps: the question — the width offered
/// (`f32` bits; `u32::MAX` = unbounded) and whether it was the node's
/// FINAL width (`size_final`) — and the answer.
#[derive(Clone, Copy, Debug)]
struct Memo {
    avail: u32,
    final_w: bool,
    w: Epx,
    h: Epx,
}

/// The walk `Lay::visible_children` returns.
struct VisibleChildren<'a> {
    page: &'a Page,
    res: &'a Resolved,
    /// The children as the file nests them.
    written: Children<'a>,
    /// The shown items of the `repeat` the walk is inside, if it is in one.
    repeated: Option<Children<'a>>,
}

impl Iterator for VisibleChildren<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<NodeId> {
        loop {
            if let Some(items) = &mut self.repeated {
                for item in items.by_ref() {
                    if !self.res.gone(self.page, item) {
                        return Some(item);
                    }
                }
                self.repeated = None;
            }
            let child: NodeId = self.written.next()?;
            if self.res.gone(self.page, child) {
                continue;
            }
            if self.page.nodes[child].kind != Kind::Repeat {
                return Some(child);
            }
            // The rows of a List with `row_height=` are one child of it:
            // their length is known, and few of them are made.
            if let Some(window) = self.res.row_window(child) {
                if window.count > 0 {
                    return Some(child);
                }
                continue;
            }
            self.repeated = Some(self.res.children(self.page, child));
        }
    }
}

/// Lists one stack fills while it is placed: its children, each child's
/// slot, and the split of the stack's length among them.
///
/// Needed so placing a stack allocates nothing. A pan of a 100-row list
/// places a stack per row at every step, and four new lists a stack made
/// that step 400 allocations.
///
/// A stack takes a set (`Lay::spare_stack_lists`), places its children,
/// each of which may take a set of its own, and hands its set back: a
/// page keeps as many sets as it is deep in stacks. A Row measuring how
/// tall it stands takes one the same way (`row_cross`).
#[derive(Default)]
struct StackLists {
    children: Vec<NodeId>,
    /// Per child: (size, or floor for a fill; fill weight, 0 = fixed).
    slots: Vec<(Epx, f32)>,
    /// Per child: its length along the stack (`star_split`).
    sizes: Vec<Epx>,
    /// Scratch of `star_split`.
    is_fixed: Vec<bool>,
}

pub(crate) struct Lay<'a> {
    page: &'a Page,
    res: &'a Resolved,
    text: &'a dyn TextMeasure,
    /// Per node: the rect as PLACED — before the reveal pass shrinks a
    /// revealed box (`reveal`). What `place_children` of a box starts
    /// from, so the retained road keeps this table and derives the shown
    /// one.
    rects: Vec<RectEpx>,
    /// Per node and axis: does the room this box hands its children come
    /// from a number the author wrote? True for an exact size or a cap on
    /// the box itself, passed on unchanged by a box that merely fills its
    /// parent, false for a hug box (sized by content) and for the viewport.
    written: Vec<[bool; 2]>,
    /// Per node: its `size_at` answers — a parent asks for each child's
    /// measure more than once per pass (a stack asks per width). Kept per
    /// node, not in one map, so the retained road can forget one node's
    /// answers when its content changed and keep everyone else's.
    memo: RefCell<Vec<Vec<Memo>>>,
    /// How many measures ran the long way (`size_at_uncached`) — the
    /// locality counter the equivalence pin reads.
    measured: Cell<u32>,
    /// Per node: did a box give it a rect (`Lay::put`)? A node nobody
    /// placed (a child that is `gone`, a repeat slot not shown) keeps
    /// the zero rect, and a pan must not move that.
    is_placed: Vec<bool>,
    /// Sets of `StackLists` no stack holds now, kept between runs. In a
    /// cell: a Row's measure (`row_cross`) takes one with `&self`.
    spare_stack_lists: RefCell<Vec<StackLists>>,
    /// Per node: the room it took as a box in a sentence's line, as the
    /// line was laid out with it (`place_line_boxes`); zero for a node
    /// that is no such box. Empty on a page with no box in a line.
    box_room: Vec<BoxRoom>,
    /// Where the text engine put a Label's boxes, kept so placing them
    /// allocates nothing (`place_line_boxes`).
    box_places: Vec<(NodeId, RectEpx)>,
    /// Where each `Toolbar overflow=more` placed so far cuts its row
    /// (`Lay::toolbar_cut`), by the Toolbar: the frame road reads it after
    /// the pass (`LayoutCache::toolbar_cut`).
    toolbar_cuts: Vec<(NodeId, u32)>,
    /// What a `CodeLines` measures (`code_lines_min`). In a cell: a Document
    /// that hugs its words writes them in the midst of a measure. `None` until
    /// a block of code with a template is laid out, so other pages do not pay.
    code_words: RefCell<Option<Box<CodeWords>>>,
}

/// The words of the block of code that a `template CodeBlock` is laid out for.
///
/// Needed apart from the nodes: one template serves every block of a text, so
/// its `CodeLines` has no words of its own.
pub(crate) struct CodeWords {
    /// The words, when `in_page` names none.
    pub(crate) words: RichText,
    /// The words of a block that shows, which the page has already.
    pub(crate) in_page: RichId,
    pub(crate) look: CodeLook,
}

/// How a Document shows the words of its blocks of code, besides their formats.
#[derive(Clone, Copy, Debug)]
pub(crate) struct CodeLook {
    pub(crate) font_size: Epx,
    pub(crate) font: StrId,
    pub(crate) zoom: f32,
    /// A line too long for its room goes on in the next row.
    pub(crate) is_folded: bool,
}

impl CodeWords {
    /// Has `kept` hold the block of code that is laid out next, and makes it at
    /// the first one.
    fn in_look(kept: &mut Option<Box<CodeWords>>, in_page: RichId, look: CodeLook) -> &mut CodeWords {
        let code: &mut CodeWords = kept.get_or_insert_with(|| Box::new(CodeWords { words: RichText::new(), in_page, look }));
        (code.in_page, code.look) = (in_page, look);
        code
    }
}

/// The room a box took in a sentence's line: its size, margins in, and
/// whether it sat in the middle of the letters (`LineBox`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct BoxRoom {
    pub size: SizeEpx,
    pub is_centered: bool,
}

/// How many boxes in a line a measure fills in on the stack
/// (`Lay::with_line_boxes`); a text with more fills a list.
const LINE_BOXES_ON_STACK: usize = 8;

/// A box with no node: what the stack's room holds before it is filled.
const NO_LINE_BOX: LineBox = LineBox { at: 0, node: NO_NODE, size: SizeEpx::ZERO, is_centered: false, image: NO_IMAGE, corner: Epx::ZERO, task: None };

/// The tables a layout pass fills (`Lay`) and its caller keeps between
/// passes, so a second pass allocates nothing.
#[derive(Default)]
struct Tables {
    rects: Vec<RectEpx>,
    written: Vec<[bool; 2]>,
    memo: Vec<Vec<Memo>>,
    is_placed: Vec<bool>,
    spare_stack_lists: Vec<StackLists>,
    box_room: Vec<BoxRoom>,
    box_places: Vec<(NodeId, RectEpx)>,
    toolbar_cuts: Vec<(NodeId, u32)>,
    code_words: Option<Box<CodeWords>>,
}

/// The tables a plain `layout` works in, kept by a caller that lays out
/// on its own again and again (a child page's natural-size measure) so
/// the second call allocates nothing. Nothing to read but through
/// `layout_into`.
#[derive(Default)]
pub struct LayoutBuffers {
    tables: Tables,
    /// Per node: what the Scrolls and Lists above it pan by.
    pans: Vec<PointEpx>,
    /// Per node: the part of its placed rect it reveals.
    parts: Vec<RectEpx>,
    /// Per node: the rect it shows, the answer.
    shown: Vec<RectEpx>,
}

/// The page laid out in `viewport` from scratch: one rect per node.
pub fn layout(page: &Page, res: &Resolved, viewport: RectEpx, text: &dyn TextMeasure) -> Vec<RectEpx> {
    let mut keep = LayoutBuffers::default();
    layout_into(page, res, viewport, text, &mut keep);
    keep.shown
}

/// `layout` in the caller's kept tables: the rects come back borrowed
/// from `keep`, and a call after the first allocates nothing once the
/// page stopped growing.
pub fn layout_into<'b>(page: &Page, res: &Resolved, viewport: RectEpx, text: &dyn TextMeasure, keep: &'b mut LayoutBuffers) -> &'b [RectEpx] {
    let n = page.nodes.len();
    let mut tables: Tables = std::mem::take(&mut keep.tables);
    tables.rects.clear();
    tables.rects.resize(n, RectEpx::ZERO);
    tables.written.clear();
    tables.written.resize(n, [false; 2]);
    tables.is_placed.clear();
    tables.is_placed.resize(n, false);
    tables.box_room.clear();
    tables.toolbar_cuts.clear();
    tables.memo.iter_mut().for_each(Vec::clear);
    tables.memo.resize_with(n, Vec::new);
    let mut lay = Lay::new(page, res, text, tables);
    lay.place_root(viewport);
    lay.show_all(&mut keep.pans, &mut keep.parts, &mut keep.shown);
    count_run(true, n as u32, lay.measured.get());
    keep.tables = lay.into_tables();
    &keep.shown
}

/// The keys the layout pass reads off the look (`Resolved::prop` and its
/// wrappers) — besides the placement words, which live in
/// `Resolved::placement`. The retained road treats a change on any other
/// key as draw-only: a `when held background=` press lays out nothing.
/// Kept next to the pass so a new `res.num(..)` here grows this list.
pub(crate) fn layout_reads(key: PropKey) -> bool {
    key.is_placement()
        || matches!(
            key,
            PropKey::Text
                | PropKey::TextValign
                | PropKey::LetterSpacing
                | PropKey::Wrap
                | PropKey::ClipText
                | PropKey::Overflow
                | PropKey::FontSize
                | PropKey::Font
                | PropKey::FontWeight
                | PropKey::Italic
                | PropKey::Spacing
                | PropKey::BorderThickness
                | PropKey::Thickness
                | PropKey::RevealX
                | PropKey::RevealY
                | PropKey::Overlay
                | PropKey::Cols
                | PropKey::Cells
                | PropKey::Span
                | PropKey::FullRow
                | PropKey::Bars
                | PropKey::ScrollbarSide
                | PropKey::Allow
                | PropKey::Orientation
                | PropKey::Aspect
                | PropKey::Source
                | PropKey::Window
                | PropKey::Visibility
                | PropKey::ColSpan
                | PropKey::RowSpan
                | PropKey::RowHeight
                | PropKey::SeatOf
                | PropKey::Multiline
                | PropKey::PlaceholderText
                | PropKey::Layout
                | PropKey::Level
                | PropKey::Indent
                | PropKey::Zoom
        )
}

/// What `Lay::grid_measure` gives: a Grid's column tracks, each column's
/// least width, its rows, each row's written height, each row's least
/// height, and its cells.
type GridMeasure = (Vec<Len>, Vec<Epx>, Vec<NodeId>, Vec<Len>, Vec<Epx>, Vec<GridCell>);

/// Which axis a stack runs on.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Axis {
    X,
    Y,
}

impl<'a> Lay<'a> {
    fn new(page: &'a Page, res: &'a Resolved, text: &'a dyn TextMeasure, tables: Tables) -> Lay<'a> {
        let Tables { rects, written, memo, is_placed, spare_stack_lists, box_room, box_places, toolbar_cuts, code_words } = tables;
        Lay { page, res, text, rects, written, memo: RefCell::new(memo), measured: Cell::new(0), is_placed, spare_stack_lists: RefCell::new(spare_stack_lists), box_room, box_places, toolbar_cuts, code_words: RefCell::new(code_words) }
    }

    /// The tables back, for a caller that keeps them.
    fn into_tables(self) -> Tables {
        Tables { rects: self.rects, written: self.written, memo: self.memo.into_inner(), is_placed: self.is_placed, spare_stack_lists: self.spare_stack_lists.into_inner(), box_room: self.box_room, box_places: self.box_places, toolbar_cuts: self.toolbar_cuts, code_words: self.code_words.into_inner() }
    }

    /// Writes the rect a box gives `id`. Every rect of the pass is
    /// written here, so `is_placed` says which nodes have one.
    fn put(&mut self, id: NodeId, rect: RectEpx) {
        self.rects[id] = rect;
        self.is_placed[id.index()] = true;
    }

    /// `put` of a box into `room`, the rectangle its parent gives it: an
    /// `AdBanner` box takes its banner's size of it, any other box all
    /// of it.
    ///
    /// Needed because an ad's box is as big as its banner wherever it
    /// sits. A seat gives its occupant its whole rectangle, and a Row
    /// stretches a child with no `valign` to its own height: the box
    /// would be taller than its banner there, and host, which shows the
    /// banner on the box, would tell the ad service a place taller than
    /// the banner.
    ///
    /// The box keeps `room`'s top left corner. It is never taller than
    /// its banner; it is narrower than `room` only with no width written
    /// (the standard banner).
    ///
    /// Returns the rectangle the box got.
    fn put_fitted(&mut self, id: NodeId, room: RectEpx) -> RectEpx {
        let mut rect: RectEpx = room;
        if self.node(id).kind == Kind::AdBanner {
            let hugs_width: bool = matches!(self.placement(id).width, Len::Hug(_) | Len::Unset);
            let (banner_w, banner_h): (Epx, Epx) = self.size_at(id, if hugs_width { None } else { Some(room.w) });
            rect.h = rect.h.min(banner_h);
            if hugs_width {
                rect.w = rect.w.min(banner_w);
            }
        }
        self.put(id, rect);
        rect
    }

    /// The rect `id` shows on screen: `part`, the part of its placed
    /// rect it reveals (`reveal`), moved left and up by `pan`, what the
    /// Scrolls and Lists above it pan by together.
    ///
    /// Needed because the pass places what a Scroll holds as if the
    /// Scroll stood at offset 0: a pan then moves the kept rects and
    /// lays out nothing again.
    ///
    /// A node nobody placed keeps the zero rect.
    fn panned(&self, id: NodeId, part: RectEpx, pan: PointEpx) -> RectEpx {
        if self.is_placed[id.index()] { RectEpx { x: part.x - pan.x, y: part.y - pan.y, w: part.w, h: part.h } } else { part }
    }

    /// Works out again, for the nodes under `top`, what the Scrolls and
    /// Lists above each pan by (`pans`) and the rect each shows
    /// (`shown`). `only`: one child of `top` with what is under it;
    /// `NO_NODE` = every child. `top` itself is not written.
    ///
    /// Used after a part of the page was placed again
    /// (`is_placed_again`: the part each node reveals is worked out and
    /// kept in `parts`), and when a Scroll's or List's offset moved: the
    /// kept `parts` are shown at the new offset, and that is all a pan
    /// costs.
    ///
    /// WARNING: `pans[top]` must be right. Of two calls where one `top`
    /// sits under the other, the outer one must be right by itself or
    /// run last.
    ///
    /// Returns how many nodes it wrote.
    fn show_under(&self, top: NodeId, only: NodeId, is_placed_again: bool, pans: &mut [PointEpx], parts: &mut [RectEpx], shown: &mut [RectEpx]) -> u32 {
        let from: NodeId = if only == NO_NODE { top } else { only };
        let mut count: u32 = 0;
        for d in self.res.tree.all_subtree(from) {
            if d == top {
                continue;
            }
            // A parent's pan is written before its children are reached:
            // the walk goes parents first.
            let parent: NodeId = self.res.tree.parent(d);
            let own: PointEpx = pan_of(self.page, self.res, parent);
            let above: PointEpx = pans[parent.index()];
            let pan: PointEpx = above + own;
            pans[d.index()] = pan;
            if is_placed_again {
                parts[d.index()] = self.reveal(d, self.rects[d]);
            }
            shown[d.index()] = self.panned(d, parts[d.index()], pan);
            count += 1;
        }
        count
    }

    /// `pans`, `parts` and `shown` of the whole page, after everything
    /// was placed.
    fn show_all(&self, pans: &mut Vec<PointEpx>, parts: &mut Vec<RectEpx>, shown: &mut Vec<RectEpx>) {
        let n: usize = self.page.nodes.len();
        pans.clear();
        pans.resize(n, PointEpx::ZERO);
        parts.clear();
        parts.extend(self.page.node_ids().map(|id| self.reveal(id, self.rects[id])));
        shown.clear();
        shown.extend_from_slice(parts);
        // A page where nothing is scrolled has no pan to work out.
        if n > 0 && self.res.scroll.iter().any(|offset| *offset != PointEpx::ZERO) {
            self.show_under(NodeId::new(0), NO_NODE, false, pans, parts, shown);
        }
    }

    /// The whole page into `viewport`, root down.
    fn place_root(&mut self, viewport: RectEpx) {
        if !self.page.nodes.is_empty() {
            // The viewport is not a number the author wrote.
            self.place(NodeId::new(0), viewport, [false, false]);
        }
    }

    /// GP40 reveal: the rect a node SHOWS given the one it was placed at.
    /// On a STRETCHED axis the shown extent is factor × the node's OWN
    /// extent, never the parent's grant (the shipped D93 rule) — hug axes
    /// already carry the scaled measure, a stretch clamps back. A `fill`
    /// axis has no own extent (a bare Rectangle measures 0): it shows the
    /// fraction of what it was GRANTED — the slider fill bar, `reveal_x`
    /// = the value's share of the track (user call 2026-09-05; before
    /// this the bar was 0 wide at every value and no pin looked). The
    /// part shown starts at the edge the box is aligned to, whatever its
    /// size word: `halign=right` shows the right end, `halign=center` the
    /// middle, and a box with no alignment its left (top) end. Reads no
    /// rect but `placed`, so the pass can run in any order.
    fn reveal(&self, id: NodeId, placed: RectEpx) -> RectEpx {
        let (fx, fy) = self.reveal_fractions(id);
        if fx.is_none() && fy.is_none() {
            return placed;
        }
        self.shown_part(id, placed, fx, fy)
    }

    /// The fraction of itself a box shows across and down (`reveal_x`,
    /// `reveal_y`); `None` on an axis where it shows all of itself.
    fn reveal_fractions(&self, id: NodeId) -> (Option<f32>, Option<f32>) {
        let fraction = |key: PropKey| self.res.num(self.page, id, key).map(|f| f.clamp(0.0, 1.0)).filter(|f| *f < 1.0);
        (fraction(PropKey::RevealX), fraction(PropKey::RevealY))
    }

    /// The rectangle a box lays its children out in: its rect as placed,
    /// or, for a box that shows only a part of itself, a rectangle of the
    /// box's full size that starts where the shown part starts.
    ///
    /// Needed so what a revealed box holds keeps its size and travels with
    /// the box, whatever the box's size word: a sheet aligned to the
    /// bottom shows the top of its content and carries it out through the
    /// bottom as it closes. Without it a box with an exact size leaves its
    /// content where the full box would stand while a hugging box carries
    /// it, and an exact box in a stack, placed in a slot of its shown
    /// length, squeezes what fills it into that slot.
    fn content_frame(&self, id: NodeId, placed: RectEpx) -> RectEpx {
        let (fx, fy) = self.reveal_fractions(id);
        if fx.is_none() && fy.is_none() {
            return placed;
        }
        let shown: RectEpx = self.shown_part(id, placed, fx, fy);
        let p = self.placement(id);
        let w: Epx = match p.width {
            Len::Exact(n) if fx.is_some() => n.max(p.min_width),
            _ => placed.w,
        };
        let h: Epx = match p.height {
            Len::Exact(n) if fy.is_some() => n.max(p.min_height),
            _ => placed.h,
        };
        RectEpx { x: shown.x, y: shown.y, w, h }
    }

    /// `reveal` for a box that shows `fx` of itself across and `fy` down
    /// (`None` = all of that axis).
    fn shown_part(&self, id: NodeId, placed: RectEpx, fx: Option<f32>, fy: Option<f32>) -> RectEpx {
        let mut r = placed;
        // The alignment the box was placed by: an Image with both sizes
        // is centered in a container when its line names no alignment.
        let mut p = *self.placement(id);
        if let Some(parent_kind) = self.placing_parent_kind(id) {
            image_center_default(parent_kind, self.node(id).kind, &mut p);
        }
        if let Some(f) = fx {
            if matches!(p.width, Len::Fill(_)) {
                r.w *= f;
            } else {
                let (sw, _) = self.size_at(id, Some(placed.w));
                r.w = r.w.min(sw);
            }
            r.x += shown_from(p.halign, placed.w - r.w);
        }
        if let Some(f) = fy {
            if matches!(p.height, Len::Fill(_)) {
                r.h *= f;
            } else {
                let (_, sh) = self.size_at(id, Some(placed.w));
                r.h = r.h.min(sh);
            }
            r.y += shown_from(p.valign, placed.h - r.h);
        }
        r
    }

    fn node(&self, id: NodeId) -> &Node {
        &self.page.nodes[id]
    }

    /// `laying_kind` of `id` in this pass.
    #[inline]
    fn laying_kind(&self, id: NodeId) -> Kind {
        laying_kind(self.page, self.res, id)
    }

    #[inline]
    fn placement(&self, id: NodeId) -> &Placement {
        self.res.placement_of(id)
    }

    /// `Resolved::zoomed`: a length gogo has of its own in `id`.
    #[inline]
    fn own(&self, id: NodeId, length: Epx) -> Epx {
        self.res.zoomed(id, length)
    }

    fn gone(&self, id: NodeId) -> bool {
        self.res.gone(self.page, id)
    }

    /// The children that take part in layout: not `gone`; a `repeat`
    /// stands for its shown items (they take the parent's slots as if
    /// written there — a Column's `spacing` spaces them), so an empty
    /// repeat is nothing on screen: no slot, no spacing.
    ///
    /// Returns a walk that holds the page and the look, not this `Lay`, so
    /// the loop over it can place each child. It makes no list: a box is
    /// laid out again at every step of a pan.
    fn visible_children(&self, id: NodeId) -> VisibleChildren<'a> {
        VisibleChildren { page: self.page, res: self.res, written: self.res.children(self.page, id), repeated: None }
    }

    /// The children that count toward `id`'s minimum: `overlay=true` boxes
    /// sit on the parent without sizing it (touch-slop plates, badges).
    fn sizing_children(&self, id: NodeId) -> impl Iterator<Item = NodeId> + use<'a> {
        let (page, res): (&'a Page, &'a Resolved) = (self.page, self.res);
        self.visible_children(id).filter(move |c| !res.bool(page, *c, PropKey::Overlay).unwrap_or(false))
    }

    /// The node's margins with `safe` edges read from the host insets.
    fn margins(&self, id: NodeId) -> [Option<Epx>; 4] {
        let p = self.placement(id);
        let mut m = p.margin;
        for i in 0..4 {
            if p.margin_safe[i] {
                m[i] = Some(m[i].unwrap_or(Epx::ZERO) + self.res.safe.to_array()[i]);
            }
        }
        m
    }

    /// Padding plus border, per edge (left, top, right, bottom).
    // An index loop: it compiles small enough to be inlined where every
    // node is measured and placed (`content_min`, `place_children`); a
    // zip of the three arrays did not, and cost a first frame 0.14 %
    // more (2026-12-12).
    #[allow(clippy::needless_range_loop)]
    fn inner_inset(&self, id: NodeId) -> [Epx; 4] {
        let mut pad = self.placement(id).padding;
        for i in 0..4 {
            if self.placement(id).padding_safe[i] {
                pad[i] += self.res.safe.to_array()[i];
            }
        }
        // The border is part of the box's edge for EVERY kind — draw
        // already insets text by it, so layout must too or the two passes
        // disagree by the border on ListItem/Slot (GPAR41; any box draws
        // a plate since E8).
        let border: Epx = self.res.length(self.page, id, PropKey::BorderThickness).unwrap_or(Epx::ZERO);
        // A Tree's row moves what it holds in by its level. Its own box
        // keeps the Tree's width, so a picked row is lit edge to edge.
        if self.page.nodes[id].kind == Kind::TreeItem {
            pad[0] += tree_row_indent(self.page, self.res, id);
        }
        [pad[0] + border, pad[1] + border, pad[2] + border, pad[3] + border]
    }

    fn font_size(&self, id: NodeId) -> Epx {
        self.res.text_size(self.page, id)
    }

    /// The size of `id`'s plain `text`, with the room its
    /// `letter_spacing=` puts after each letter.
    fn measure_plain(&self, id: NodeId, text: &str, font_size: Epx, bound: Option<Epx>, font: Option<&str>) -> SizeEpx {
        match self.res.letter_spacing(self.page, id) {
            Some(letter_spacing) => self.text.measure_spaced(text, font_size, bound, font, letter_spacing),
            None => self.text.measure(text, font_size, bound, font),
        }
    }

    /// The string the node shows — in the runtime's language, so a keyed
    /// label is measured at the width of the translation it will draw.
    fn text_of(&self, id: NodeId) -> Option<&'a str> {
        match self.res.prop_as_written(self.page, id, PropKey::Text)? {
            Value::VText { text, key } => Some(crate::locale::display(self.page, self.res.locale.as_deref(), text, key)),
            _ => None,
        }
    }

    /// What a Label shows as words: its text in the shown language, or
    /// its rich text (`Value::VRich`); empty with neither.
    ///
    /// Needed as one read of `text=`: a Label is measured often, and a
    /// read for each of the two values was a cost every plain label paid.
    fn shown_text(&self, id: NodeId) -> ShownText<'a> {
        match self.res.prop_as_written(self.page, id, PropKey::Text) {
            Some(Value::VText { text, key }) => ShownText::Plain(crate::locale::display(self.page, self.res.locale.as_deref(), text, key)),
            Some(Value::VRich(rich)) => ShownText::Rich(self.page.rich(rich)),
            _ => ShownText::Plain(""),
        }
    }

    fn font_key(&self, id: NodeId) -> Option<&'a str> {
        self.res.font(self.page, id).map(|f| self.page.str(f))
    }

    fn spacing(&self, id: NodeId) -> Epx {
        self.res.length(self.page, id, PropKey::Spacing).unwrap_or(Epx::ZERO)
    }

    // ----- measure -----------------------------------------------------------

    /// MEASURE: the box the node wants (its size under `hug`), given the
    /// width its parent can offer for wrapping (`None` = unbounded).
    fn size_at(&self, id: NodeId, avail_w: Option<Epx>) -> (Epx, Epx) {
        self.size_at_flag(id, avail_w, false)
    }

    /// MEASURE at a width the node already GOT (its final rect width):
    /// the height question. Distinct from `size_at`, whose `avail_w` is
    /// the parent's ROOM — a capped hug re-binds against room, never
    /// against its own resolved width (GPAR76).
    fn size_final(&self, id: NodeId, w: Epx) -> (Epx, Epx) {
        self.size_at_flag(id, Some(w), true)
    }

    fn size_at_flag(&self, id: NodeId, avail_w: Option<Epx>, final_w: bool) -> (Epx, Epx) {
        // The memo's key: the width's bits.
        let avail: u32 = avail_w.map_or(u32::MAX, |w| w.0.to_bits());
        // The borrow ends before the long road below asks the children
        // (which borrow the memo again).
        let kept: Option<(Epx, Epx)> = self.memo.borrow()[id.index()].iter().find(|m| m.avail == avail && m.final_w == final_w).map(|m| (m.w, m.h));
        if let Some(v) = kept {
            return v;
        }
        self.measured.set(self.measured.get() + 1);
        let (w, h) = self.size_at_uncached(id, avail_w, final_w);
        self.memo.borrow_mut()[id.index()].push(Memo { avail, final_w, w, h });
        (w, h)
    }

    /// The main-axis word a stack reads: no word on the main axis hugs
    /// (a Label in a Column is as tall as its text); an aligned axis hugs.
    fn main_len(&self, id: NodeId, axis: Axis) -> Len {
        let p = self.placement(id);
        let (len, _) = if axis == Axis::X { (p.width, p.halign) } else { (p.height, p.valign) };
        match len {
            // Plain hug carries no slot weight (0) — `hug(n)` alone is
            // the weighted slot (GP34).
            Len::Unset => Len::Hug(0.0),
            other => other,
        }
    }

    /// How much a child gets when its parent already has a width and is
    /// splitting it: a fill child its FLOOR — its content (a Button never
    /// goes under its label; Godot's BoxContainer clamps an expanding
    /// child to its minimum) or its declared `min_*`, whichever is more —
    /// then it takes its share of what's left; any other child its own
    /// size. `cross` = the other axis's known size, for wrapped text. (A
    /// parent that is still asking its children how wide to be uses
    /// `stack_min` instead.)
    fn main_min(&self, id: NodeId, axis: Axis, cross: Option<Epx>) -> Epx {
        let p = self.placement(id);
        let (w, h) = match self.bare_image_in_column(id, if axis == Axis::Y { cross } else { None }) {
            Some(size) => size,
            None => self.size_at(id, if axis == Axis::Y { cross } else { None }),
        };
        let content = if axis == Axis::X { w } else { h };
        if let Len::Fill(_) = self.main_len(id, axis) {
            let declared = if axis == Axis::X { p.min_width } else { p.min_height };
            return declared.max(content);
        }
        content
    }

    /// Whether `id` sits in a Row (a Toolbar too), a `repeat` between
    /// them skipped.
    ///
    /// Needed because a repeat's rows take its parent's slots: a cut label
    /// a repeat makes in a Row gives way as one written there.
    #[inline]
    fn is_in_row(&self, id: NodeId) -> bool {
        let mut parent: NodeId = self.res.tree.parent(id);
        while parent != NO_NODE && self.page.nodes[parent].kind == Kind::Repeat {
            parent = self.res.tree.parent(parent);
        }
        parent != NO_NODE && matches!(self.laying_kind(parent), Kind::Row | Kind::Toolbar | Kind::TitleBar)
    }

    /// The boxes the build made for `id` when it is a `Toolbar
    /// overflow=more`; `None` for any other node.
    #[inline]
    fn toolbar_more(&self, id: NodeId) -> Option<&'a ToolbarMore> {
        let page: &'a Page = self.page;
        page.toolbar_mores.iter().find(|more| more.toolbar == id)
    }

    /// What a `Toolbar overflow=more` asks of its parent: as wide as its
    /// "…" button, as tall as its tallest tool, or as the tools that share a
    /// line of letters (`valign=baseline`) when those need more.
    ///
    /// Needed because it takes the width it is given and keeps in its
    /// row the tools that fit: asking for all of them would make a Toolbar
    /// that fills its parent as wide as its tools, and none would ever
    /// leave the row. Each tool counts wherever it sits now, in the row or
    /// in the list, so the answer does not change with the cut.
    fn toolbar_more_min(&self, more: &ToolbarMore) -> (Epx, Epx) {
        let sizes = || {
            more.tools(self.page).filter(|tool| !self.gone(*tool)).chain([more.more]).map(|tool| {
                let (w, h): (Epx, Epx) = self.size_at(tool, None);
                (tool, w, h)
            })
        };
        let tallest: Epx = sizes().map(|(_, _, h)| h).fold(Epx::ZERO, Epx::max);
        let on_the_line: Epx = self.over_and_under(sizes()).map_or(Epx::ZERO, |(over, under)| over + under);
        (self.size_at(more.more, None).0, tallest.max(on_the_line))
    }

    /// Where a `Toolbar overflow=more` cuts its row `width` wide: the tools
    /// before the cut stay in it, the rest go to the list its "…" button
    /// opens (`crate::toolbar`). `u32::MAX` when every tool fits. A tool
    /// that is `gone` takes no room.
    ///
    /// Each tool counts at its own width, wherever it sits now, so the
    /// layout of the row and the one after the tools moved give one
    /// answer.
    fn toolbar_cut(&self, more: &ToolbarMore, width: Epx) -> u32 {
        // A hair of room, so a width that rounds a little either way does
        // not move a tool at every layout.
        const SLACK_EPX: Epx = Epx(0.01);
        let spacing: Epx = self.spacing(more.toolbar);
        let widths = || more.tools(self.page).enumerate().filter(|(_, tool)| !self.gone(*tool)).map(|(at, tool)| (at, self.size_at(tool, None).0));
        let all: Epx = widths().enumerate().map(|(count, (_, w))| if count > 0 { w + spacing } else { w }).fold(Epx::ZERO, |sum, w| sum + w);
        if all <= width + SLACK_EPX {
            return u32::MAX;
        }
        let room: Epx = width - self.size_at(more.more, None).0 - spacing;
        let mut used: Epx = Epx::ZERO;
        for (count, (at, w)) in widths().enumerate() {
            used += if count > 0 { w + spacing } else { w };
            if used > room + SLACK_EPX {
                return at as u32;
            }
        }
        more.tools(self.page).count() as u32
    }

    /// Whether Label `id` is cut (`clip_text=end` or `path`) and hugs its
    /// words along a Row: as wide as its words while the Row has room,
    /// and the first to give way when the Row runs short.
    ///
    /// Needed for a file's path with a button right after it: a short
    /// path is as wide as its words, and a long one is cut so the button
    /// stays in view. Anywhere else a cut label asks for no width (a
    /// caption in a tile is cut to the tile).
    #[inline]
    fn gives_way(&self, id: NodeId) -> bool {
        self.laying_kind(id) == Kind::Label
            && matches!(self.placement(id).width, Len::Hug(_) | Len::Unset)
            && self.is_in_row(id)
            && ClipText::read(self.res, self.page, id, PropKey::ClipText).is_some_and(|clip| clip != ClipText::NoClip)
    }

    /// How much of `id`'s width can go when the Row it is in runs short:
    /// all of a label that gives way (`gives_way`), and what the children
    /// of a Row that hugs in a Row can give; nothing for any other box.
    ///
    /// Needed so a Row's split takes room from the boxes that can be cut
    /// and from no others: a cut name beside an icon in a Row of its own
    /// gives way, the icon and the button after the Row stay whole.
    fn giveable(&self, id: NodeId) -> Epx {
        if self.gives_way(id) {
            return self.size_at(id, None).0;
        }
        if matches!(self.laying_kind(id), Kind::Row | Kind::Toolbar | Kind::TitleBar) && matches!(self.placement(id).width, Len::Hug(_) | Len::Unset) && self.is_in_row(id) {
            return self.sizing_children(id).map(|c| self.giveable(c)).sum();
        }
        Epx::ZERO
    }

    /// Takes room from the children of a Row that give way (`giveable`)
    /// when its children ask more than `room`: each by its part of what
    /// they can give, before any other child is pushed past the Row's
    /// end. `slots` are the children's (floor, share), as `place_stack`
    /// split them.
    ///
    /// Needed for a cut label as wide as its words but no wider than what
    /// the others leave: a file's long path cut short, with the button
    /// after it still in view.
    fn give_way(&self, axis: Axis, room: Epx, children: &[NodeId], slots: &mut [(Epx, f32)]) {
        if axis != Axis::X {
            return;
        }
        let used: Epx = slots.iter().map(|(floor, _)| *floor).sum();
        if used <= room {
            return;
        }
        let giving: Epx = children.iter().map(|c| self.giveable(*c)).sum();
        if giving <= Epx::ZERO {
            return;
        }
        let cut: Epx = (used - room).min(giving);
        for (c, (floor, _)) in children.iter().zip(slots.iter_mut()) {
            let can_go: Epx = self.giveable(*c);
            if can_go > Epx::ZERO {
                *floor -= cut * (can_go.0 / giving.0);
            }
        }
    }

    /// The slot of `id` along its stack when it is a pane beside a
    /// `Splitter`: its size (or the least one, for a share), and its share.
    ///
    /// Its content has no say in it: a pane goes as small as its
    /// `min_width=` and cuts what does not fit, or one long name in it
    /// would stop the bar.
    ///
    /// Returns `None` for any other node.
    #[inline]
    fn pane_slot(&self, id: NodeId, axis: Axis) -> Option<(Epx, f32)> {
        let (least, most): (Epx, Option<Epx>) = self.pane_limits(id, axis)?;
        match self.main_len(id, axis) {
            // A size a person dragged on another day may be past a limit
            // the file got since.
            Len::Exact(size) => Some((most.map_or(size, |most| size.min(most)).max(least), 0.0)),
            Len::Fill(share) => Some((least, share)),
            Len::Unset | Len::Hug(_) => None,
        }
    }

    /// The least and the most size of `id` along its stack when it is a
    /// pane beside a `Splitter`, `None` for any other node.
    #[inline]
    fn pane_limits(&self, id: NodeId, axis: Axis) -> Option<(Epx, Option<Epx>)> {
        if !crate::splitter::has_bars(self.page, self.res) {
            return None;
        }
        crate::splitter::bar_of_pane(self.page, self.res, id)?;
        Some(crate::splitter::limits_of(self.page, self.res, id, axis == Axis::X))
    }

    /// Takes room from the panes beside a `Splitter` whose size is a
    /// number when the stack is too short for all its children: each gives
    /// in the measure it has, down to its least size.
    ///
    /// Needed because a window may be made smaller than the sizes a person
    /// dragged: the `fill` pane would be pushed out of it. The sizes stay
    /// as written, so they are back with the room.
    fn narrow_panes(&self, axis: Axis, room: Epx, children: &[NodeId], slots: &mut [(Epx, f32)]) {
        if !crate::splitter::has_bars(self.page, self.res) {
            return;
        }
        let missing: Epx = slots.iter().map(|(size, _)| *size).sum::<Epx>() - room;
        if missing <= Epx::ZERO {
            return;
        }
        let spare = |child: NodeId, slot: (Epx, f32)| -> Epx {
            let is_number: bool = slot.1 <= 0.0 && matches!(self.main_len(child, axis), Len::Exact(_));
            self.pane_limits(child, axis).filter(|_| is_number).map_or(Epx::ZERO, |(least, _)| (slot.0 - least).max(Epx::ZERO))
        };
        let in_all: Epx = children.iter().zip(slots.iter()).map(|(child, slot)| spare(*child, *slot)).sum();
        if in_all <= Epx::ZERO {
            return;
        }
        let given: f32 = (missing / in_all).min(1.0);
        for (child, slot) in children.iter().zip(slots.iter_mut()) {
            slot.0 -= spare(*child, *slot) * given;
        }
    }

    /// The share weight along a stack's axis (0 = a fixed slot).
    fn fill_weight(&self, id: NodeId, axis: Axis) -> f32 {
        match self.main_len(id, axis) {
            Len::Fill(n) => n,
            // `hug(n)` (GP34): a weighted SLOT sharing the leftover like
            // `fill(n)`, holding a box that hugs its content.
            Len::Hug(n) => n,
            _ => 0.0,
        }
    }

    fn size_at_uncached(&self, id: NodeId, avail_w: Option<Epx>, final_w: bool) -> (Epx, Epx) {
        let p = self.placement(id);
        // A box with a written width has that much room for its content,
        // whatever its parent offers. Needed because the words of a
        // `Column width=200` in a wider Column would count the lines they have
        // at the wider one: what comes next would lie over their last lines.
        let avail_w: Option<Epx> = match p.width {
            Len::Exact(width) if !final_w => Some(width.max(p.min_width)),
            _ => avail_w,
        };
        // A box with a cap (`max_width=`) is never wider than the cap, so
        // its content is measured at a width the cap allows: a wrapping
        // label counts the lines it has at the width the box ends up
        // with, whichever width word stands beside the cap. Needed
        // because a parent that hugs the box takes this answer for the
        // box's height: measured wider than the cap, the text of a toast
        // pokes out under its row.
        //
        // A box that hugs, or one asked with no width on offer (a Row
        // asking how wide its child wants to be), measures its content
        // NATURALLY first (a wrap label counts one unwrapped line) and
        // the cap binds after, the shipped order (GPAR76): the toast
        // plate is min(unwrapped + padding, frame − margins) and the text
        // wraps inside. A box that takes the room it is offered measures
        // at that room or at the cap, whichever is less.
        let hug_w = matches!(p.width, Len::Hug(_)) || (matches!(p.width, Len::Unset) && p.halign != Align::AlignUnset);
        let (cw, ch) = if final_w || !(p.max_width.is_some() || p.max_width_fill) {
            self.content_min(id, avail_w)
        } else {
            // The fill cap = the room minus this box's own margins (the
            // returned size adds them back, so reporting `avail` raw
            // would grow an unwritten ancestor by the margin width per
            // pass).
            let m = self.margins(id);
            let mw = m[0].unwrap_or(Epx(0.0)) + m[2].unwrap_or(Epx(0.0));
            let cap = if p.max_width_fill { avail_w.map(|a| (a - mw).max(Epx(0.0))) } else { p.max_width };
            match (avail_w, cap) {
                (Some(room), Some(c)) if !hug_w => self.content_min(id, Some(room.min(c))),
                (Some(_), None) if !hug_w => self.content_min(id, avail_w),
                _ => {
                    let (nw, nh) = self.content_min(id, None);
                    match cap {
                        // Only when the cap BINDS: re-measure at the capped
                        // width so the height counts the folded lines.
                        Some(c) if nw.max(p.min_width) > c => {
                            // The bound width IS the minimum reported upward —
                            // reporting the raw natural would grow an unwritten
                            // ancestor to the unwrapped line and lift the cap.
                            let (_, h2) = self.content_min(id, Some(c));
                            (c, h2)
                        }
                        _ => (nw, nh),
                    }
                }
            }
        };
        // A floor holds under an exact size too (a control whose
        // template says `min_size=48x48` used at `20x20`, a width a `when`
        // poses under the line's floor), here as where the box is placed
        // (`free_axis`), so the answer is the same in every parent.
        let w = match p.width {
            Len::Exact(n) => n.max(p.min_width),
            _ => {
                let mut w = cw.max(p.min_width);
                if let Some(cap) = p.max_width {
                    w = w.min(cap).max(p.min_width);
                }
                w
            }
        };
        let h = match p.height {
            Len::Exact(n) => n.max(p.min_height),
            _ => {
                let mut h = ch.max(p.min_height);
                if let Some(cap) = p.max_height {
                    h = h.min(cap).max(p.min_height);
                }
                h
            }
        };
        // GP40 reveal: a revealed axis takes only its shown fraction of
        // space — siblings close up (a disclosure collapse, not a clip
        // mask). Scaled LAST so mins and caps shape the whole box first.
        let fx = self.res.num(self.page, id, PropKey::RevealX).map(|f| f.clamp(0.0, 1.0)).unwrap_or(1.0);
        let fy = self.res.num(self.page, id, PropKey::RevealY).map(|f| f.clamp(0.0, 1.0)).unwrap_or(1.0);
        (w * fx, h * fy)
    }

    /// A child's contribution to a free parent's minimum: its minimum plus
    /// the margins it declares on that axis.
    /// What a free child asks its content-sized parent to hold: its size
    /// plus its margins. A positive margin is empty space the parent must
    /// keep; a NEGATIVE margin is the part that hangs out of the parent on
    /// purpose (the app-bar strip's 70 below the screen edge) and is not
    /// the parent's to hold, so it comes off the claim — never below zero.
    /// (WPF and CSS read it the same way; the Godot addon counted a
    /// negative margin as zero, D242, decided away 2026-08-30.)
    fn child_extent(&self, child: NodeId, avail_w: Option<Epx>) -> (Epx, Epx) {
        let (w, h) = self.size_at(child, avail_w);
        let m = self.margins(child);
        let mw = m[0].unwrap_or(Epx(0.0)) + m[2].unwrap_or(Epx(0.0));
        let mh = m[1].unwrap_or(Epx(0.0)) + m[3].unwrap_or(Epx(0.0));
        ((w + mw).max(Epx(0.0)), (h + mh).max(Epx(0.0)))
    }

    /// The room `id`'s own `text` asks for: its one line, or with
    /// `wrap=true` its lines folded where a width binds it. `avail_w` is
    /// the width offered to the node and `taken` the part of it that is
    /// not the text's: the node's padding and border, and a native mark
    /// with its gap.
    ///
    /// Needed so a Label and the press controls (Button, Check, Radio,
    /// Toggle) fold their text by one rule.
    fn text_extent(&self, id: NodeId, text: ShownText<'_>, avail_w: Option<Epx>, taken: Epx) -> (Epx, Epx) {
        let wrap = self.res.bool(self.page, id, PropKey::Wrap).unwrap_or(false);
        let p = self.placement(id);
        let room: Option<Epx> = avail_w.map(|w| (w - taken).max(Epx(0.0)));
        // Wrapping happens only where a width BINDS the text: `fill`
        // asks the parent for space, an exact number IS the box, an
        // UNALIGNED axis with no width word stretches over the frame
        // (the tip dialogs' paragraphs), and a cap (`max_width=`)
        // stops a hug. Only a HUG axis — declared, or an aligned
        // axis with no width — measures UNWRAPPED, "size to the
        // text", staying one line until a cap binds it: the caller
        // (`size_at_uncached`) asks a capped hug with no width for
        // its one line, and with the cap's width once the cap
        // binds, so a number cap and `max_width=fill` fold the
        // text at the same place.
        let hugs = matches!(p.width, Len::Hug(_)) || (matches!(p.width, Len::Unset) && p.halign != Align::AlignUnset);
        let bound = if !wrap {
            None
        } else if !hugs {
            match p.width {
                Len::Exact(n) => Some(room.map_or(n - taken, |r| r.min(n - taken)).max(Epx(0.0))),
                _ => room,
            }
        } else if p.max_width.is_some() || p.max_width_fill {
            room
        } else {
            None
        };
        // A hair of slack on the bound: a box that took its width
        // FROM this text (a natural Tiles cell, a hugging Flow
        // item, a hug chain) hands back a bound equal to the text
        // to the last float digit, and the sums arrive in another
        // order — without the slack the compare flips and a name
        // that fits exactly folds to two lines (D112, the
        // "Red Eyes Fix" chip).
        let bound = bound.map(|b| b + WRAP_SLACK_EPX);
        let font: Option<&str> = self.font_key(id);
        let SizeEpx { w, h } = match text {
            ShownText::Plain(text) => self.measure_plain(id, text, self.font_size(id), bound, font),
            ShownText::Rich(rich) => self.measure_rich(id, rich, bound, font),
        };
        // A wrapping text that FILLS its width bends to the box but
        // never below Godot's autowrap minimum, the longest word
        // (GPAR77): a hug Row's leftover then shows a sliver, not
        // nothing.
        let is_folded_to_a_word: bool = wrap && matches!(p.width, Len::Fill(_));
        let w = if is_folded_to_a_word {
            match text {
                ShownText::Plain(text) => self.text.narrowest_wrap(text, self.font_size(id), font),
                ShownText::Rich(rich) => self.narrowest_wrap_rich(id, rich, font),
            }
        } else {
            w
        };
        let rooms: u8 = self.page.nodes[id].text_styles & (Node::BOLD_ROOM | Node::ITALIC_ROOM);
        if rooms != 0 {
            return self.style_room(id, text, bound, is_folded_to_a_word, rooms, (w, h));
        }
        (w, h)
    }

    /// `now`, the room of `id`'s text in the font it shows in, made as
    /// wide and as tall as the text is in each font a `when` of the
    /// box can turn it to: bold or not for `Node::BOLD_ROOM`, italic or
    /// not for `Node::ITALIC_ROOM`. `bound` and `is_folded_to_a_word`:
    /// as `text_extent` measured `now`.
    ///
    /// Needed so a `when` that turns a box's words bold moves no box: a
    /// font file's own bold is wider than its regular letters, and a
    /// picked tab that grew would push the tabs after it.
    ///
    /// A text in a font with no bold of its own is as wide in bold: the
    /// second measure answers from what the text engine kept.
    ///
    /// A wrapped text is measured in each font with its lines ended as
    /// one look ends them (`Page::lines_look`), as `Resolved::font`
    /// hands it to a draw: no word changes line when the look does.
    #[cold]
    #[inline(never)]
    fn style_room(&self, id: NodeId, text: ShownText<'_>, bound: Option<Epx>, is_folded_to_a_word: bool, rooms: u8, now: (Epx, Epx)) -> (Epx, Epx) {
        let (plain, is_bold, is_italic): (Option<StrId>, bool, bool) = self.res.font_and_style(self.page, id);
        let font_size: Epx = self.font_size(id);
        let is_wrapped: bool = self.res.bool(self.page, id, PropKey::Wrap).unwrap_or(false);
        let (mut w, mut h): (Epx, Epx) = now;
        for (bold, italic) in [(false, false), (true, false), (false, true), (true, true)] {
            let is_shown_now: bool = (bold, italic) == (is_bold, is_italic);
            let is_reached: bool = (bold == is_bold || rooms & Node::BOLD_ROOM != 0) && (italic == is_italic || rooms & Node::ITALIC_ROOM != 0);
            if is_shown_now || !is_reached {
                continue;
            }
            let lines: Option<StrId> = if is_wrapped { Page::lines_look((bold, italic), rooms).and_then(|lines| self.page.lines_font(plain.unwrap_or(NO_STR), (bold, italic), lines)) } else { None };
            let font: Option<&str> = match lines {
                Some(lines) => Some(self.page.str(lines)),
                None if bold || italic => self.page.styled_font(plain.unwrap_or(NO_STR), bold, italic).map(|font| self.page.str(font)),
                None => plain.map(|font| self.page.str(font)),
            };
            let size: SizeEpx = match text {
                ShownText::Plain(text) => self.measure_plain(id, text, font_size, bound, font),
                ShownText::Rich(rich) => self.measure_rich(id, rich, bound, font),
            };
            let width: Epx = match (is_folded_to_a_word, text) {
                (false, _) => size.w,
                (true, ShownText::Plain(text)) => self.text.narrowest_wrap(text, font_size, font),
                (true, ShownText::Rich(rich)) => self.narrowest_wrap_rich(id, rich, font),
            };
            w = w.max(width);
            h = h.max(size.h);
        }
        (w, h)
    }

    /// `rich`'s boxes with the room their nodes take in the line: each
    /// node measured at its own size, its margins in, none for a `gone`
    /// one; in `room` when they fit, else in `spill`. A picture's box
    /// keeps its picture's size.
    ///
    /// Needed before the text engine lays a sentence's lines out: a box
    /// is as big as the node it holds.
    fn fill_line_boxes<'b>(&self, rich: RichStr<'_>, room: &'b mut [LineBox; LINE_BOXES_ON_STACK], spill: &'b mut Vec<LineBox>) -> &'b mut [LineBox] {
        let boxes: &[LineBox] = rich.boxes();
        let filled: &mut [LineBox] = if boxes.len() <= LINE_BOXES_ON_STACK {
            room[..boxes.len()].copy_from_slice(boxes);
            &mut room[..boxes.len()]
        } else {
            spill.clear();
            spill.extend_from_slice(boxes);
            spill.as_mut_slice()
        };
        // A task's Check keeps its box's own size and middle
        // (`RichText::push_task`): the text theme's, not the Check's.
        let zoom: f32 = rich.zoom();
        for line_box in filled.iter_mut().filter(|line_box| line_box.is_node() && line_box.task.is_none()) {
            line_box.is_centered = self.placement(line_box.node).valign == Align::Center;
            line_box.size = if self.gone(line_box.node) {
                SizeEpx::ZERO
            } else {
                let (w, h) = self.child_extent(line_box.node, None);
                SizeEpx { w: w / zoom, h: h / zoom }
            };
        }
        filled
    }

    /// `id`'s rich text measured in the font `font`, its boxes filled in
    /// when it has some (`fill_line_boxes`), at `bound`.
    ///
    /// Kept out of `text_extent` so a plain Label's measure does not
    /// carry the rich text's code.
    #[inline(never)]
    fn measure_rich(&self, id: NodeId, rich: RichStr<'_>, bound: Option<Epx>, font: Option<&str>) -> SizeEpx {
        let rich: RichStr<'_> = rich.zoomed(self.res.zoom_of(id));
        if rich.boxes().is_empty() {
            return self.text.measure_rich(rich, self.font_size(id), bound, font);
        }
        self.with_line_boxes(rich, |rich| self.text.measure_rich(rich, self.font_size(id), bound, font))
    }

    /// `narrowest_wrap` of `id`'s rich text in the font `font`, as
    /// `measure_rich` measures it, each picture 0 wide.
    ///
    /// Needed because a picture is made smaller to any width
    /// (`picture_box_size`): a wrapping Label that fills a Row as wide as
    /// its children folds to its longest word, its pictures made smaller
    /// to that, and never runs past the view at a picture's whole width.
    #[inline(never)]
    fn narrowest_wrap_rich(&self, id: NodeId, rich: RichStr<'_>, font: Option<&str>) -> Epx {
        let rich: RichStr<'_> = rich.zoomed(self.res.zoom_of(id));
        if rich.boxes().is_empty() {
            return self.text.narrowest_wrap_rich(rich, self.font_size(id), font);
        }
        let mut room: [LineBox; LINE_BOXES_ON_STACK] = [NO_LINE_BOX; LINE_BOXES_ON_STACK];
        let mut spill: Vec<LineBox> = Vec::new();
        let filled: &mut [LineBox] = self.fill_line_boxes(rich, &mut room, &mut spill);
        for line_box in filled.iter_mut().filter(|line_box| line_box.is_picture()) {
            line_box.size.w = Epx::ZERO;
        }
        self.text.narrowest_wrap_rich(rich.with_boxes(filled), self.font_size(id), font)
    }

    /// `ask` of `rich` with its boxes filled in (`fill_line_boxes`).
    ///
    /// Kept out of `text_extent` so a text with no box pays nothing for
    /// the room on the stack.
    #[inline(never)]
    fn with_line_boxes<R>(&self, rich: RichStr<'_>, ask: impl FnOnce(RichStr<'_>) -> R) -> R {
        let mut room: [LineBox; LINE_BOXES_ON_STACK] = [NO_LINE_BOX; LINE_BOXES_ON_STACK];
        let mut spill: Vec<LineBox> = Vec::new();
        let filled: &[LineBox] = self.fill_line_boxes(rich, &mut room, &mut spill);
        ask(rich.with_boxes(filled))
    }

    /// Places the boxes `id`'s sentence lays into its lines where the
    /// text engine put them, inside `inner`, `id`'s text box; with
    /// `only`, that box alone. Each box's node keeps its own size, its
    /// margins inside its room, and the room is kept (`box_room`).
    ///
    /// Needed apart from the other roads that place a child: a box sits
    /// where its words put it, not where its parent's room does.
    ///
    /// Returns false for a Label with no box in its lines.
    fn place_line_boxes(&mut self, id: NodeId, inner: RectEpx, only: Option<NodeId>) -> bool {
        // A rich text, read as it is: a box's place needs no language.
        let Some(Value::VRich(rich)) = self.res.prop_as_written(self.page, id, PropKey::Text) else { return false };
        let zoom: f32 = self.res.zoom_of(id);
        let rich: RichStr<'a> = self.page.rich(rich).zoomed(zoom);
        if rich.boxes().is_empty() {
            return false;
        }
        let mut room: [LineBox; LINE_BOXES_ON_STACK] = [NO_LINE_BOX; LINE_BOXES_ON_STACK];
        let mut spill: Vec<LineBox> = Vec::new();
        let filled: &[LineBox] = self.fill_line_boxes(rich, &mut room, &mut spill);
        let (halign, valign) = crate::draw::label_text_align(self.page, self.res, id);
        let shown: ShownRich<'_> = ShownRich { rich: rich.with_boxes(filled), font_size: self.font_size(id), rect: inner, halign, valign, is_wrapped: self.res.bool(self.page, id, PropKey::Wrap).unwrap_or(false), font: self.font_key(id) };
        let mut places: Vec<(NodeId, RectEpx)> = std::mem::take(&mut self.box_places);
        places.clear();
        self.text.rich_boxes(shown, &mut places);
        // Made for a page's first box: a page with none keeps no table.
        if self.box_room.len() != self.page.nodes.len() {
            self.box_room.clear();
            self.box_room.resize(self.page.nodes.len(), BoxRoom::default());
        }
        for line_box in filled.iter().filter(|line_box| line_box.is_node()) {
            self.box_room[line_box.node] = BoxRoom { size: line_box.size * zoom, is_centered: line_box.is_centered };
        }
        for &(node, room) in &places {
            if only.is_some_and(|child| child != node) || self.gone(node) {
                continue;
            }
            // A task's Check fills its box (`fill_line_boxes`).
            if filled.iter().any(|line_box| line_box.node == node && line_box.task.is_some()) {
                let rect: RectEpx = self.put_fitted(node, room);
                self.written[node] = [true, true];
                self.place_children(node, rect);
                continue;
            }
            let m = self.margins(node);
            let (w, h) = self.size_at(node, None);
            let rect: RectEpx = self.put_fitted(node, RectEpx { x: room.x + m[0].unwrap_or(Epx::ZERO), y: room.y + m[1].unwrap_or(Epx::ZERO), w, h });
            let p: Placement = *self.placement(node);
            self.written[node] = [matches!(p.width, Len::Exact(_)), matches!(p.height, Len::Exact(_))];
            self.place_children(node, rect);
        }
        self.box_places = places;
        true
    }

    /// The least size of what the DropDown `id` shows: its arrow, and the words
    /// of the widest row of its list, in its own font.
    ///
    /// Needed so it is as wide with any row picked: a pick moves nothing that
    /// is beside it.
    #[cold]
    #[inline(never)]
    fn drop_down_min(&self, id: NodeId) -> (Epx, Epx) {
        // Its own words alone are as high as any row's, also with none.
        let (mut w, mut h): (Epx, Epx) = self.text_extent(id, self.shown_text(id), None, Epx::ZERO);
        if let Some(info) = self.page.drop_down(id) {
            for row in self.res.tree.subtree(info.list).filter(|node| self.page.nodes[*node].is_drop_row && !self.gone(*node)) {
                let (row_w, row_h): (Epx, Epx) = self.text_extent(id, self.shown_text(row), None, Epx::ZERO);
                (w, h) = (w.max(row_w), h.max(row_h));
            }
        }
        (w + self.own(id, ARROW_GAP + ARROW_EPX), h.max(self.own(id, ARROW_EPX)))
    }

    fn content_min(&self, id: NodeId, avail_w: Option<Epx>) -> (Epx, Epx) {
        let node = self.node(id);
        let inset = self.inner_inset(id);
        let inner_w = avail_w.map(|w| (w - inset[0] - inset[2]).max(Epx(0.0)));
        let (cw, ch) = match self.laying_kind(id) {
            Kind::Label => {
                let (w, h) = self.text_extent(id, self.shown_text(id), avail_w, inset[0] + inset[2]);
                // A cut label (`clip_text=end`) demands no width — it cuts
                // itself to whatever it gets (the effect captions in
                // tiles). One that hugs in a Row asks for its words'
                // width, and the Row cuts it when room runs short
                // (`gives_way`).
                let is_cut: bool = ClipText::read(self.res, self.page, id, PropKey::ClipText).is_some_and(|clip| clip != ClipText::NoClip);
                let w: Epx = if is_cut && !self.gives_way(id) { Epx::ZERO } else { w };
                (w, h)
            }
            // A seat's minimum is its occupant's, margins never counted (the
            // occupant is fitted to the socket rect); a hug occupant measures
            // unbounded (wrap-text on one line), a fill or exact one at the
            // socket's width.
            Kind::Seat => {
                let (mut w, mut h) = (Epx::ZERO, Epx::ZERO);
                for c in self.sizing_children(id) {
                    let probe = match self.placement(c).width {
                        // fill asks the socket for its width — with none
                        // known it reports its WRAPPED minimum, never the
                        // one-line extent past the screen edge (D263,
                        // GPAR78).
                        Len::Fill(_) => inner_w.or(Some(Epx(0.0))),
                        Len::Exact(_) => inner_w,
                        _ => None,
                    };
                    let (cw, ch) = self.size_at(c, probe);
                    w = w.max(cw);
                    h = h.max(ch);
                }
                (w, h)
            }
            Kind::MenuItem => {
                // Its words, and at the other end its keys.
                let (w, h): (Epx, Epx) = self.text_extent(id, self.shown_text(id), None, Epx::ZERO);
                let (keys_w, keys_h): (Epx, Epx) = match crate::menu::keys_text(self.page, self.res, id) {
                    Some(keys) => self.text_extent(id, ShownText::Plain(self.page.str(keys)), None, Epx::ZERO),
                    None => (Epx::ZERO, Epx::ZERO),
                };
                let gap: Epx = if keys_w > Epx::ZERO { self.own(id, crate::menu::MENU_KEYS_GAP) } else { Epx::ZERO };
                let mark: Epx = if crate::menu::has_mark(self.page, id) { self.own(id, ROW_MARK_EPX + MARK_TEXT_GAP) } else { Epx::ZERO };
                (mark + w + gap + keys_w, h.max(keys_h))
            }
            Kind::DropDown => self.drop_down_min(id),
            // Its mark's room, picked or not: the words of all rows stand in
            // one line down the list.
            Kind::Radio if node.is_drop_row => {
                let (w, h): (Epx, Epx) = self.text_extent(id, self.shown_text(id), None, Epx::ZERO);
                (self.own(id, ROW_MARK_EPX + MARK_TEXT_GAP) + w, h.max(self.own(id, ROW_MARK_EPX)))
            }
            Kind::Button | Kind::WindowButton | Kind::Check | Kind::Toggle | Kind::Radio => {
                // The native mark (spec "Default look"); a templated one (a
                // body) is a blank surface sized by its body alone.
                let marked: bool = matches!(node.kind, Kind::Check | Kind::Toggle | Kind::Radio) && !self.page.has_body(id);
                let (mark_w, mark_h): (Epx, Epx) = if !marked {
                    (Epx::ZERO, Epx::ZERO)
                } else if node.kind == Kind::Toggle {
                    (self.own(id, TOGGLE_PILL.w), self.own(id, TOGGLE_TOUCH_EPX))
                } else {
                    (self.own(id, CHECK_BOX_EPX), self.own(id, CHECK_BOX_EPX))
                };
                let text: Option<&str> = self.text_of(id);
                // The width the mark and its gap take beside the text.
                let beside: Epx = if marked { mark_w + if text.is_some() { self.own(id, MARK_TEXT_GAP) } else { Epx(0.0) } } else { Epx(0.0) };
                let (mut w, mut h) = (Epx::ZERO, Epx::ZERO);
                if let Some(text) = text {
                    let (tw, th) = self.text_extent(id, ShownText::Plain(text), avail_w, inset[0] + inset[2] + beside);
                    w = tw;
                    h = th;
                }
                for c in self.sizing_children(id) {
                    let (cw, ch) = self.child_extent(c, inner_w);
                    w = w.max(cw);
                    h = h.max(ch);
                }
                (w + beside, h.max(mark_h))
            }
            Kind::Column | Kind::Choice => self.stack_min(id, Axis::Y, inner_w),
            Kind::List | Kind::Tabs | Kind::Tree => {
                let full = match crate::dock::bar_end(self.page, id) {
                    Some(end) => self.bar_of_tabs_min(id, end),
                    None => self.stack_min(id, Axis::Y, inner_w),
                };
                let p = self.placement(id);
                let horizontal = list_is_row(self.page, self.res, id);
                let scroll_hug = if horizontal { matches!(p.width, Len::Hug(_)) } else { matches!(p.height, Len::Hug(_)) };
                if scroll_hug {
                    // `height=hug` (D123): the box IS the content — chosen
                    // explicitly, so the trade is the author's: a hug List
                    // does not scroll. `max_height=` (D124) bounds the
                    // growth (under `layout Row`: the authored max-WIDTH),
                    // and past the cap the internal scroll takes over.
                    let (mut w, mut h) = full;
                    if horizontal {
                        if let Some(cap) = p.max_width {
                            w = w.min(cap);
                        }
                    } else if let Some(cap) = p.max_height {
                        h = h.min(cap);
                    }
                    (w, h)
                } else {
                    // Viewport doctrine (D121/D127): FIXED authored content
                    // — statics, and the `empty` view while it shows —
                    // sizes the box like fixed content anywhere else; the
                    // rows are the viewport's business and report nothing
                    // (the box is the parent's offer).
                    let (w, mut h) = self.list_fixed_min(id, inner_w);
                    if horizontal {
                        // A strip's CROSS axis is content-sized (one row
                        // tall); only the scroll axis is the viewport's.
                        h = full.1;
                    }
                    (w, h)
                }
            }
            // Viewport doctrine, as a List's (D121/D127): its statics size
            // the box; its text is the viewport's business, past the
            // parent's offer. A Document that hugs its words (`height=hug`,
            // capped with `max_height=`) is as tall as its statics and its
            // text, to its cap.
            Kind::Document => {
                let (w, statics) = self.stack_min(id, Axis::Y, inner_w);
                let p = self.placement(id);
                match (p.height, p.max_height) {
                    (Len::Hug(_), Some(cap)) => {
                        let (across, beside): (Epx, Epx) = self.scroll_bars(id);
                        let width: Option<Epx> = inner_w.map(|w| (w - beside).max(Epx::ZERO));
                        let cap: Epx = (cap - inset[1] - inset[3] - across).max(Epx::ZERO);
                        (w, crate::document::hug_height(self.page, self.res, id, width, statics, cap, self.text, self) + across)
                    }
                    _ => (w, statics),
                }
            }
            Kind::Toolbar if let Some(more) = self.toolbar_more(id) => self.toolbar_more_min(more),
            Kind::Row | Kind::Toolbar | Kind::TitleBar => self.stack_min(id, Axis::X, inner_w),
            Kind::Flow => self.flow_min(id, inner_w),
            Kind::Tiles => self.tiles_min(id, inner_w),
            // All its rows, made or not. They give the List no width: the
            // ones out of view have none that is known.
            Kind::Repeat if let Some(window) = self.res.row_window(id) => (Epx::ZERO, crate::row_window::rows_length(self.own(id, window.heights), window.count, rows_spacing(self.page, self.res, id))),
            Kind::View | Kind::Layers | Kind::Panel | Kind::ListItem | Kind::Tab | Kind::TreeItem | Kind::Repeat | Kind::Custom | Kind::Slot | Kind::Empty | Kind::Popup | Kind::Menu | Kind::ChildPage => {
                let (mut w, mut h) = (Epx::ZERO, Epx::ZERO);
                for c in self.sizing_children(id) {
                    let (cw, ch) = self.child_extent(c, inner_w);
                    w = w.max(cw);
                    h = h.max(ch);
                }
                (w, h)
            }
            // What is in a pane has no say in the layout around it: it goes as
            // small as its Dock lets it, and cuts what does not fit.
            Kind::Dock | Kind::Pane => (Epx::ZERO, Epx::ZERO),
            Kind::Scroll => {
                let (sx, sy) = self.scroll_axes(id);
                let p = self.placement(id);
                let (mut w, mut h) = (Epx::ZERO, Epx::ZERO);
                for c in self.sizing_children(id) {
                    let (cw, ch) = self.child_extent(c, if sx { None } else { inner_w });
                    w = w.max(cw);
                    h = h.max(ch);
                }
                // A scrolling axis reports nothing (it scrolls past); a
                // capped hug axis stops at its cap.
                if sx {
                    w = p.max_width.map_or(Epx(0.0), |cap| w.min(cap));
                } else if let Some(offered) = inner_w {
                    // The axis that does not pan asks for no more than it is
                    // offered, or one line too long to wrap would widen
                    // every parent up to the window and push the whole page
                    // past the screen edge (the Bulgarian settings page did,
                    // 2026-09-29). The content is cut instead
                    // (`place_scroll`). WPF's ScrollViewer with the sideways
                    // bar disabled answers the same.
                    w = w.min(offered);
                }
                if sy {
                    h = p.max_height.map_or(Epx(0.0), |cap| h.min(cap));
                }
                (w, h)
            }
            Kind::Grid => self.grid_min(id, inner_w),
            Kind::GridRow => (Epx::ZERO, Epx::ZERO),
            // A Run formats its Label's words: no room of its own.
            Kind::Gap | Kind::Skip | Kind::Run => (Epx::ZERO, Epx::ZERO),
            Kind::Image => self.image_min(id, avail_w),
            // A `Surface draw=picture` with `aspect=natural` takes the
            // shape of the picture code handed it, as an Image takes its
            // file's (the compiler allows the word there alone).
            Kind::Surface if matches!(self.res.prop_as_written(self.page, id, PropKey::Aspect), Some(Value::VIdent(_))) => self.image_min(id, avail_w),
            Kind::AdBanner => self.ad_banner_min(id, inner_w),
            // A Surface has no size of its own: gogo does not know what
            // code draws, so the file's words size it.
            Kind::Rectangle | Kind::Circle | Kind::Arc | Kind::Gradient | Kind::Surface => (Epx::ZERO, Epx::ZERO),
            Kind::CodeLines => self.code_lines_min(id, inner_w),
            Kind::Slider => (Epx::ZERO, self.own(id, SLIDER_HEIGHT)),
            // As thick as its line along the stack, and no size across:
            // the stack stretches it.
            Kind::Splitter => {
                let thick: Epx = self.res.length(self.page, id, PropKey::Thickness).unwrap_or(self.own(id, crate::splitter::SPLITTER_EPX));
                if crate::splitter::is_sideways(self.page, self.res, id) { (thick, Epx::ZERO) } else { (Epx::ZERO, thick) }
            }
            Kind::Input if crate::field::is_multiline(self.page, self.res, id) => (Epx::ZERO, self.field_height(id, inner_w)),
            Kind::Input => (Epx::ZERO, self.own(id, INPUT_HEIGHT)),
            // As thick as its line across its stack, and no size along: the
            // stack stretches it.
            Kind::Divider => {
                let thick: Epx = self.res.length(self.page, id, PropKey::Thickness).unwrap_or(self.own(id, crate::divider::DIVIDER_EPX));
                if crate::divider::line_side(self.page, self.res, id) == crate::draw::Side::Left { (thick, Epx::ZERO) } else { (Epx::ZERO, thick) }
            }
        };
        (cw + inset[0] + inset[2], ch + inset[1] + inset[3])
    }

    /// The least size of the CodeLines `id`, `room` wide inside its padding:
    /// as tall as the lines of its block of code are (`code_words`).
    ///
    /// Gotcha: one that fills asks for a few letters' width, not for its
    /// longest word: a long path folds, and the buttons beside it stay in the
    /// block.
    fn code_lines_min(&self, id: NodeId, room: Option<Epx>) -> (Epx, Epx) {
        let code: Ref<'_, Option<Box<CodeWords>>> = self.code_words.borrow();
        // No block was laid out yet: the template's own row, which shows nothing.
        let Some(code) = code.as_deref() else { return (Epx::ZERO, Epx::ZERO) };
        let words: RichStr<'_> = if code.in_page == NO_RICH { code.words.as_rich_str() } else { self.page.rich(code.in_page) };
        let CodeLook { font_size, font, zoom, is_folded } = code.look;
        let font: Option<&str> = (font != NO_STR).then(|| self.page.str(font));
        let placement: &Placement = self.placement(id);
        let is_hugging: bool = matches!(placement.width, Len::Hug(_));
        let is_capped: bool = placement.max_width.is_some() || placement.max_width_fill;
        let bound: Option<Epx> = room.filter(|_| is_folded && (!is_hugging || is_capped));
        // With no letter it is one line tall.
        let SizeEpx { w, h } = if words.text().is_empty() { self.text.measure(" ", font_size, None, font) } else { self.text.measure_rich(words.zoomed(zoom), font_size, bound, font) };
        (if is_hugging { w + WRAP_SLACK_EPX } else { w.min(font_size * CODE_LINES_LEAST_EM) }, h)
    }

    /// Writes the words of a block of code, for the `CodeLines` of the template
    /// that is laid out next.
    pub(crate) fn write_code(&self, look: CodeLook, write: impl FnOnce(&mut RichText)) {
        let mut code: RefMut<'_, Option<Box<CodeWords>>> = self.code_words.borrow_mut();
        let code: &mut CodeWords = CodeWords::in_look(&mut code, NO_RICH, look);
        write(&mut code.words);
    }

    /// How tall the boxes of a Document's template are, `width` wide, for the
    /// words in `code_words`. `row`: the template's own hidden row, or a copy
    /// of it.
    ///
    /// Needed by a Document that hugs its words, in the midst of a layout:
    /// nothing is placed.
    pub(crate) fn template_height(&self, row: NodeId, width: Epx) -> Epx {
        // The row is in no layout, so no run forgets its measures.
        let mut memo: RefMut<'_, Vec<Vec<Memo>>> = self.memo.borrow_mut();
        self.res.tree.all_subtree(row).for_each(|node| memo[node.index()].clear());
        drop(memo);
        self.sizing_children(row).map(|child| self.child_extent(child, Some(width)).1).fold(Epx::ZERO, Epx::max)
    }

    /// Lays out the boxes of a Document's template as `template_height`
    /// measures them.
    ///
    /// Returns how tall they are, and where the `CodeLines` among them puts
    /// the lines, from the boxes' top left; `None` when they have none, or it
    /// is `gone`.
    pub(crate) fn place_template(&mut self, row: NodeId, width: Epx) -> (Epx, Option<RectEpx>) {
        let room: RectEpx = RectEpx { x: Epx::ZERO, y: Epx::ZERO, w: width, h: self.template_height(row, width) };
        self.place_in_no_layout(row, room);
        let lines: Option<NodeId> = self.res.tree.all_subtree(row).find(|node| self.page.nodes[*node].kind == Kind::CodeLines && self.is_placed[node.index()]);
        (room.h, lines.map(|lines| self.inner_of(lines, self.rects[lines])))
    }

    /// Places all in `node`, which no layout places, in `room`.
    fn place_in_no_layout(&mut self, node: NodeId, room: RectEpx) {
        for under in self.res.tree.all_subtree(node) {
            self.rects[under] = RectEpx::ZERO;
            self.is_placed[under.index()] = false;
        }
        self.put(node, room);
        self.place_children(node, room);
    }

    /// How tall an Input of many lines is that is as tall as its words
    /// (`height=hug`, the default), `width` wide inside its padding: the
    /// words', or the placeholder's while it is empty.
    fn field_height(&self, id: NodeId, width: Option<Epx>) -> Epx {
        let font: Option<&str> = self.font_key(id);
        let font_size: Epx = self.font_size(id);
        let shown = |key: PropKey| match self.res.prop(self.page, id, key) {
            Some(Value::VText { text, key }) => crate::locale::display(self.page, self.res.locale.as_deref(), text, key),
            _ => "",
        };
        let mut text: &str = shown(PropKey::Text);
        if text.is_empty() {
            text = shown(PropKey::PlaceholderText);
        }
        let width: Option<Epx> = width.map(|width| (width - self.own(id, crate::field::FIELD_SIDE) * 2.0).max(Epx::ZERO));
        let line: Epx = self.text.measure("", font_size, None, font).h;
        self.text.measure(text, font_size, width, font).h + crate::field::field_pad(line, self.res.zoom_of(id)) * 2.0
    }

    /// The ratio (width / height) an `aspect=` asks for: the number
    /// written, or for `natural` the picture's own size from the host.
    /// `None` = no `aspect=`, or a `natural` whose picture the host has
    /// not measured yet (a `loading=lazy` bitmap still decoding, a runtime
    /// key not uploaded) — the box then has no ratio to follow. One
    /// accessor for the measure road (`image_min`) and the place road
    /// (`aspect_drive`), so both read the same picture (B26-DES).
    fn aspect_ratio(&self, id: NodeId) -> Option<f32> {
        match self.res.prop_as_written(self.page, id, PropKey::Aspect) {
            Some(Value::VNum(r)) if r > 0.0 => Some(r),
            Some(Value::VIdent(word)) if self.page.str(word) == "natural" => self.picture_ratio(id),
            _ => None,
        }
    }

    /// The size of the picture an Image or a `Surface draw=picture` shows,
    /// one picture pixel per layout unit: of the rectangle `window=` shows
    /// when it has one. `None` = no picture yet, or one the host has not
    /// measured (a `loading=lazy` bitmap still decoding, a runtime key not
    /// uploaded) and no `window=`.
    fn picture_size(&self, id: NodeId) -> Option<SizePx> {
        let key: Option<ImageKey> = match self.res.prop_as_written(self.page, id, PropKey::Source) {
            Some(Value::VImage(key)) if key != NO_IMAGE => Some(key),
            _ => None,
        };
        // An atlas slice knows its own size from the build, and a window
        // is the part shown, as a slice is; only a whole picture asks the
        // host.
        key.and_then(|k| match self.page.atlas_slice(k) {
            Some(slice) => Some(slice.natural_size()),
            None => match self.res.window(self.page, id) {
                Some([_, _, width, height]) => Some(SizePx::new(width, height)),
                None => self.text.image_size(k),
            },
        })
    }

    /// The ratio (width / height) of the picture an Image or a `Surface
    /// draw=picture` shows (`None` as `picture_size`).
    fn picture_ratio(&self, id: NodeId) -> Option<f32> {
        self.picture_size(id).filter(|size| size.h > Px::ZERO).map(|size| size.w / size.h)
    }

    /// A Column asking a bare Image (no size word, no `aspect=`) how tall
    /// it is: without an answer from the picture it would say 0 and
    /// vanish, as `Column { Image source="a.jpg" }` did on the What's New
    /// page. The answer is WPF's `Stretch=Uniform` in a vertical
    /// StackPanel: the Column's whole width, and the height the picture's
    /// shape gives at that width. Only a Column asks this way — a Panel
    /// or a Button tells its bare Image its size and the picture fits
    /// inside, so a big picture never makes the welcome screen's panel
    /// taller than the window. `None` = not a bare Image, no width
    /// offered, or no picture measured yet.
    fn bare_image_in_column(&self, id: NodeId, inner_w: Option<Epx>) -> Option<(Epx, Epx)> {
        if self.node(id).kind != Kind::Image || self.res.prop_as_written(self.page, id, PropKey::Aspect).is_some() {
            return None;
        }
        let p = self.placement(id);
        let has_no_size = p.width == Len::Unset && p.height == Len::Unset && p.min_width == Epx(0.0) && p.min_height == Epx(0.0) && p.max_width.is_none() && p.max_height.is_none() && !p.max_width_fill && !p.max_height_fill;
        if !has_no_size {
            return None;
        }
        let w = inner_w?;
        let ratio = self.picture_ratio(id)?;
        Some((w, w / ratio))
    }

    /// What `place` derives from an `aspect=`, given the sizing words: the
    /// ratio and which axis drives. `None` = nothing to derive at place
    /// time — no ratio (`aspect_ratio`), or a `natural` with neither axis
    /// spelled, which stays on the measure road (`image_min`: the width
    /// the parent offers drives, the height follows the ratio) — the
    /// catalog thumbnails (`effect_select.gogo`) rely on that.
    /// Numeric: the spelled axis drives; both `fill` or both bare fit
    /// (GPAR80, the addon's _aspect_fit rules). `natural`: the spelled
    /// axis drives (the addon's EXPAND_FIT_WIDTH_PROPORTIONAL when only
    /// the height is spelled, `gogo_resolver.gd` aspect_drive) — a `fill`
    /// height in a 50-high row makes an 80x40 picture 100 wide, where
    /// before it laid out 0 wide (todo-bugs.md B26). A `natural` with
    /// both axes `fill` is left on the measure road too (the addon fits;
    /// nothing spells it yet).
    fn aspect_drive(&self, id: NodeId) -> Option<(f32, AspectDrive)> {
        let ratio = self.aspect_ratio(id)?;
        let p = self.placement(id);
        let spelled = |len: Len| matches!(len, Len::Exact(_) | Len::Fill(_));
        let natural = !matches!(self.res.prop_as_written(self.page, id, PropKey::Aspect), Some(Value::VNum(_)));
        if natural {
            return match (spelled(p.width), spelled(p.height)) {
                (false, true) => Some((ratio, AspectDrive::Height)),
                (true, false) => Some((ratio, AspectDrive::Width)),
                _ => None,
            };
        }
        let both_free = matches!(p.width, Len::Fill(_)) && matches!(p.height, Len::Fill(_)) || p.width == Len::Unset && p.height == Len::Unset;
        let h_drives = matches!(p.height, Len::Exact(_)) || (matches!(p.height, Len::Fill(_)) && !spelled(p.width));
        Some((ratio, if both_free { AspectDrive::Fit } else if h_drives { AspectDrive::Height } else { AspectDrive::Width }))
    }

    /// An Image whose `aspect=` derives the WIDTH from a spelled height:
    /// the width once the height it gets is known. `image_min` cannot
    /// answer this — a measure is asked per width, never per height (a
    /// Row's cross axis is not in the question) — so the stack road asks
    /// here after it knows the child's height (the addon's Container
    /// grants the TextureRect's minimum, re-derived from its rect height).
    fn width_from_height(&self, id: NodeId, h: Epx) -> Option<Epx> {
        match self.aspect_drive(id)? {
            (ratio, AspectDrive::Height) => Some(h * ratio),
            _ => None,
        }
    }

    /// `aspect=natural` (the bitmap's ratio) or `aspect=<w/h>`: the axis
    /// the file sized drives, the other follows; with neither, the width
    /// the parent offers drives (WPF UniformToFill measure).
    fn image_min(&self, id: NodeId, avail_w: Option<Epx>) -> (Epx, Epx) {
        let p = self.placement(id);
        let Some(ratio) = self.aspect_ratio(id) else {
            // An Image's content is its picture, so a side written `hug`
            // is the picture's own size on that side (`width=hug,
            // height=hug` = the picture's size). Only the written word:
            // an alignment alone also hugs (`free_axis`), but the mask
            // tiles' `halign=left` and the caption preview's centering
            // must not pick up the picture's size. Any other side answers
            // 0 and takes what its parent gives it.
            // A picture hugs at one epx per picture pixel.
            let (pw, ph): (Epx, Epx) = self.picture_size(id).map_or((Epx::ZERO, Epx::ZERO), |size| (self.own(id, Epx(size.w.0)), self.own(id, Epx(size.h.0))));
            return (if matches!(p.width, Len::Hug(_)) { pw } else { Epx(0.0) }, if matches!(p.height, Len::Hug(_)) { ph } else { Epx(0.0) });
        };
        match (p.width, p.height) {
            (Len::Exact(w), _) => (w, w / ratio),
            (_, Len::Exact(h)) => (h * ratio, h),
            _ => match avail_w {
                Some(w) => (Epx(0.0), w / ratio),
                None => (Epx(0.0), Epx(0.0)),
            },
        }
    }

    /// An ad's box is as big as the banner it holds: the banner as wide
    /// as the box's content (`width=fill`, a written width), or the
    /// standard banner for a box that hugs. Content is laid out in that
    /// room and sizes nothing.
    fn ad_banner_min(&self, id: NodeId, inner_w: Option<Epx>) -> (Epx, Epx) {
        let inset = self.inner_inset(id);
        let (banner_w, is_hug): (Option<Epx>, bool) = match self.placement(id).width {
            Len::Exact(w) => (Some((w - inset[0] - inset[2]).max(Epx(0.0))), false),
            Len::Fill(_) => match inner_w {
                Some(w) => (Some(w), false),
                // Asked how wide it wants to be: as wide as it is given.
                None => return (Epx(0.0), Epx(0.0)),
            },
            Len::Hug(_) | Len::Unset => (None, true),
        };
        match self.text.ad_banner_size(banner_w) {
            Some(SizeEpx { w, h }) => (if is_hug { w } else { Epx::ZERO }, h),
            None => (Epx(0.0), Epx(0.0)),
        }
    }

    /// A stack that is asking its children how big to be (`hug`): the sum
    /// of what they need along its axis, the widest across.
    fn stack_min(&self, id: NodeId, axis: Axis, inner_w: Option<Epx>) -> (Epx, Epx) {
        let spacing = self.spacing(id);
        let (mut main, mut cross) = (Epx::ZERO, Epx::ZERO);
        for (i, c) in self.sizing_children(id).enumerate() {
            let node = self.node(c);
            // A parent that is asking its children how wide to be: every
            // child, fill included, answers with its content. (A parent
            // that was told its size splits it in `place_stack`.)
            let (m, x): (Epx, Epx) = if node.kind == Kind::Gap {
                // `gap` is a length for a Gap that does not fill.
                (if node.gap_fill { Epx::ZERO } else { self.own(c, Epx(node.gap)) }, Epx::ZERO)
            } else if let Some((least, _)) = self.pane_limits(c, axis) {
                // A pane asks for its least size: the stack gives the rest
                // of its room out itself, and it is never pushed wider than
                // its parent by a size a person dragged or by what a pane
                // holds. Across a Row, `row_cross` asks it below.
                (least, if axis == Axis::X { Epx::ZERO } else { self.size_at(c, inner_w).0 })
            } else {
                // Whole-px stack minimums are NOT ported (E10, user-
                // approved 2026-09-01): Godot's _box_min truncation only mirrors
                // its integer text metrics (Label ceils its measure), so
                // it is a no-op there; Rust measures fractionally end to
                // end, and truncating here made wrap labels wrap a line
                // early — behavior Godot never shows.
                let asked = if axis == Axis::Y { inner_w } else { None };
                let (w, h) = self.bare_image_in_column(c, asked).unwrap_or_else(|| self.size_at(c, asked));
                if axis == Axis::Y { (h, w) } else { (w, h) }
            };
            main += m;
            if i > 0 {
                main += spacing;
            }
            cross = cross.max(x);
        }
        if axis == Axis::X {
            // A Row offered a width is no wider than it, as far as the
            // labels in it that give way can go (`giveable`): a long path
            // in a Row never pushes the Row past its parent.
            if let Some(room) = inner_w && main > room {
                let giving: Epx = self.sizing_children(id).map(|c| self.giveable(c)).sum();
                main = (main - giving).max(room);
            }
            cross = self.row_cross(id, inner_w, main, spacing);
        }
        if axis == Axis::Y { (cross, main) } else { (main, cross) }
    }

    /// How tall Row `id`'s children stand: each as tall as it is at the
    /// width the Row gives it, its fill children sharing what is left of
    /// the Row's inside width (`place_stack`'s split). `inner_w`: the width
    /// the Row is offered inside its padding, `None` for none; `main`:
    /// its children's own widths and the room between them.
    ///
    /// Needed because a wrapping Label's height follows its width: asked
    /// with no width, it answers one line of words and each picture at
    /// its whole size. A Row stood one line tall under a Label that folds,
    /// or as tall as a whole picture the Label shows smaller.
    ///
    /// Gotcha: a child whose width follows its height (`aspect=` with
    /// `height=fill`) is counted at its own width here; `place_stack`
    /// gives it the width the Row's height makes.
    fn row_cross(&self, id: NodeId, inner_w: Option<Epx>, main: Epx, spacing: Epx) -> Epx {
        let p: Placement = *self.placement(id);
        let hug_w: bool = matches!(p.width, Len::Hug(_)) || (matches!(p.width, Len::Unset) && p.halign != Align::AlignUnset);
        // The inside width `place_stack` splits: its children's own for
        // a Row as wide as they are, its written width, else the room.
        let extent: Epx = match (inner_w, p.width) {
            (None, _) => main,
            (Some(_), Len::Exact(n)) => {
                let inset = self.inner_inset(id);
                (n.max(p.min_width) - inset[0] - inset[2]).max(Epx::ZERO)
            }
            (Some(room), _) if hug_w => main.min(room),
            (Some(room), _) => room,
        };
        let mut lists: StackLists = self.spare_stack_lists.borrow_mut().pop().unwrap_or_default();
        lists.children.clear();
        lists.children.extend(self.visible_children(id));
        lists.slots.clear();
        for c in &lists.children {
            let node = self.node(*c);
            let slot: (Epx, f32) = if node.kind == Kind::Gap {
                if node.gap_fill { (Epx::ZERO, node.gap) } else { (self.own(*c, Epx(node.gap)), 0.0) }
            } else if let Some(slot) = self.pane_slot(*c, Axis::X) {
                slot
            } else {
                (self.main_min(*c, Axis::X, None), self.fill_weight(*c, Axis::X))
            };
            lists.slots.push(slot);
        }
        let room: Epx = extent - spacing * lists.children.len().saturating_sub(1) as f32;
        self.narrow_panes(Axis::X, room, &lists.children, &mut lists.slots);
        self.give_way(Axis::X, room, &lists.children, &mut lists.slots);
        star_split(room, &lists.slots, &mut lists.sizes, &mut lists.is_fixed);
        let mut cross: Epx = Epx::ZERO;
        // The most that stands over the line of those that say
        // `valign=baseline`, and the most under it.
        let (mut over, mut under): (Epx, Epx) = (Epx::ZERO, Epx::ZERO);
        for (i, &c) in lists.children.iter().enumerate() {
            if self.node(c).kind == Kind::Gap {
                continue;
            }
            // `hug(n)`: the box hugs its content inside its slot. Asked at
            // the width `place_stack` asks it at, so the answer is kept
            // for that (no box is shorter at a wider width).
            let w: Epx = if matches!(self.placement(c).width, Len::Hug(n) if n > 0.0) { lists.slots[i].0.min(lists.sizes[i]) } else { lists.sizes[i] };
            let h: Epx = self.size_final(c, w).1;
            cross = cross.max(h);
            if self.placement(c).valign == Align::Baseline {
                let baseline: Epx = self.baseline_of(c, w, h);
                (over, under) = (over.max(baseline), under.max(h - baseline));
            }
        }
        self.spare_stack_lists.borrow_mut().push(lists);
        cross.max(over + under)
    }

    /// How far under the top of box `id`, `w` wide and `h` high, its
    /// baseline is: where the letters of its first line of text stand, as
    /// they are drawn. A box with no text of its own stands with its bottom
    /// on the line, as a picture in a line of words does.
    #[inline(never)]
    fn baseline_of(&self, id: NodeId, w: Epx, h: Epx) -> Epx {
        let kind: Kind = self.laying_kind(id);
        let (default_align, mark_w): (TextAlign, Epx) = match kind {
            Kind::Label => (TextAlign::Start, Epx::ZERO),
            Kind::Button | Kind::WindowButton | Kind::Input | Kind::DropDown => (TextAlign::Center, Epx::ZERO),
            Kind::Check | Kind::Radio => (TextAlign::Center, self.own(id, CHECK_BOX_EPX + MARK_TEXT_GAP)),
            Kind::Toggle => (TextAlign::Center, self.own(id, TOGGLE_PILL.w + MARK_TEXT_GAP)),
            _ => return h,
        };
        let inner: RectEpx = self.inner_of(id, RectEpx { x: Epx::ZERO, y: Epx::ZERO, w, h });
        let (font_size, font): (Epx, Option<&str>) = (self.font_size(id), self.font_key(id));
        let is_wrapped: bool = kind != Kind::Input && self.res.bool(self.page, id, PropKey::Wrap).unwrap_or(false);
        let bound: Option<Epx> = is_wrapped.then(|| (inner.w - mark_w).max(Epx::ZERO));
        let mut shown: ShownText<'_> = self.shown_text(id);
        if kind == Kind::Input
            && matches!(shown, ShownText::Plain(""))
            && let Some(Value::VText { text, key }) = self.res.prop_as_written(self.page, id, PropKey::PlaceholderText)
        {
            shown = ShownText::Plain(crate::locale::display(self.page, self.res.locale.as_deref(), text, key));
        }
        let (height, baseline): (Epx, Epx) = match shown {
            ShownText::Plain(text) => (self.text.measure(text, font_size, bound, font).h, self.text.first_baseline(text, font_size, bound, font)),
            ShownText::Rich(rich) => self.with_line_boxes(rich, |rich| (self.text.measure_rich(rich, font_size, bound, font).h, self.text.first_baseline_rich(rich, font_size, bound, font))),
        };
        if crate::field::is_multiline(self.page, self.res, id) {
            return inner.y + crate::field::field_pad(self.text.measure("", font_size, None, font).h, self.res.zoom_of(id)) + baseline;
        }
        let top: Epx = match crate::draw::text_align(self.page, self.res, id, PropKey::TextValign, default_align) {
            TextAlign::Start => inner.y,
            TextAlign::Center => inner.y + (inner.h - height) / 2.0,
            TextAlign::End => inner.y + inner.h - height,
        };
        top + baseline
    }

    /// How far the boxes of `boxes` that say `valign=baseline` reach over
    /// the line they share, and how far under it. `boxes`: each with its
    /// width and height. `None` when none says it.
    #[inline]
    fn over_and_under(&self, boxes: impl Iterator<Item = (NodeId, Epx, Epx)>) -> Option<(Epx, Epx)> {
        let mut reach: Option<(Epx, Epx)> = None;
        for (c, w, h) in boxes {
            if self.placement(c).valign != Align::Baseline || self.node(c).kind == Kind::Gap {
                continue;
            }
            let baseline: Epx = self.baseline_of(c, w, h);
            let (over, under): (Epx, Epx) = reach.unwrap_or((baseline, h - baseline));
            reach = Some((over.max(baseline), under.max(h - baseline)));
        }
        reach
    }

    /// Where the line is that the children of `id`, a Row or a Toolbar, with
    /// `valign=baseline` stand on, down the page, on a whole pixel. In a Row
    /// it is as high as the one with the most over its baseline lets it be;
    /// in a Toolbar those on the line are in its middle together, as each of
    /// its other tools is by itself. `None` when no child says it.
    ///
    /// Needed on a whole pixel: each text's own baseline is a whole number
    /// of pixels under its top, so every text's top is on one then, and no
    /// renderer rounds one of them up and the next one down.
    fn baseline_line(&self, id: NodeId, inner: RectEpx, lists: &StackLists) -> Option<Epx> {
        let on_it = lists.children.iter().enumerate().filter(|(_, c)| self.placement(**c).valign == Align::Baseline);
        let (over, under): (Epx, Epx) = self.over_and_under(on_it.map(|(i, &c)| {
            let w: Epx = if matches!(self.placement(c).width, Len::Hug(n) if n > 0.0) { lists.slots[i].0.min(lists.sizes[i]) } else { lists.sizes[i] };
            (c, w, self.across_row(id, inner, c, self.placement(c), w).1)
        }))?;
        let top: Epx = if self.node(id).kind == Kind::Toolbar { (inner.h - (over + under)) / 2.0 } else { Epx::ZERO };
        Some(self.text.on_pixel(inner.y + top + over))
    }

    /// The lines of Flow `id`, whose children are `children` and as large as
    /// `sizes`, in `avail` of width. A Toolbar that wraps its tools is one,
    /// and its tools with `valign=baseline` stand on one line of letters in
    /// each of its lines.
    ///
    /// A child with `width=fill` gets the height in `sizes` that it has at the
    /// width its line gives it: a wrapping text there is as tall as its lines.
    fn lines_of_flow(&self, id: NodeId, children: &[NodeId], sizes: &mut [(Epx, Epx)], avail: Epx, spacing: Epx) -> Vec<FlowRow> {
        let mut rows: Vec<FlowRow> = flow_rows(sizes, avail, spacing);
        for row in &mut rows {
            let (left, weights): (Epx, f32) = self.left_of_line(row, children, sizes, avail, spacing);
            if weights == 0.0 {
                continue;
            }
            for i in row.first..row.end {
                if matches!(self.placement(children[i]).width, Len::Fill(_)) {
                    sizes[i].1 = self.size_final(children[i], self.width_in_line(children[i], sizes[i].0, left, weights)).1;
                }
            }
            row.height = sizes[row.first..row.end].iter().map(|size| size.1).fold(Epx::ZERO, Epx::max);
        }
        if self.node(id).kind == Kind::Toolbar {
            for row in &mut rows {
                if let Some((over, under)) = self.over_and_under((row.first..row.end).map(|i| (children[i], sizes[i].0, sizes[i].1))) {
                    row.height = row.height.max(over + under);
                    row.letters = Some((row.height - (over + under)) / 2.0 + over);
                }
            }
        }
        rows
    }

    /// What the children of `row`, a line of a Flow `avail` wide, leave of it,
    /// and the weights of those that share that (`width=fill`).
    fn left_of_line(&self, row: &FlowRow, children: &[NodeId], sizes: &[(Epx, Epx)], avail: Epx, spacing: Epx) -> (Epx, f32) {
        let used: Epx = sizes[row.first..row.end].iter().map(|size| size.0).sum::<Epx>() + spacing * (row.end - row.first).saturating_sub(1) as f32;
        let weights: f32 = children[row.first..row.end].iter().map(|child| if let Len::Fill(weight) = self.placement(*child).width { weight } else { 0.0 }).sum();
        ((avail - used).max(Epx::ZERO), weights)
    }

    /// How wide `child` is in its line of a Flow, `own` by itself: with
    /// `width=fill` (GP34, the shipped expand flag) its share of what the line
    /// leaves too, up to its `max_width=`.
    fn width_in_line(&self, child: NodeId, own: Epx, left: Epx, weights: f32) -> Epx {
        let placement: &Placement = self.placement(child);
        let Len::Fill(weight) = placement.width else { return own };
        let stretched: Epx = if weights > 0.0 { own + left * weight / weights } else { own };
        placement.max_width.map_or(stretched, |cap| stretched.min(cap))
    }

    /// The place and the height of `c`, `w` wide, across Row `id`, whose
    /// children lie in `inner`. `p`: the placement it is laid out by.
    #[inline]
    fn across_row(&self, id: NodeId, inner: RectEpx, c: NodeId, p: &Placement, w: Epx) -> (Epx, Epx) {
        let (_, min_h) = self.size_final(c, w);
        free_axis(inner.y, inner.h, p.height, p.valign, None, None, min_h, p.min_height, p.max_height, p.max_height_fill, self.written[id][1])
    }

    /// The size of `c`, a child of a Flow, before the Flow packs it into a line.
    /// One with a written width is as tall as its content is in that width.
    ///
    /// Needed because a wrapping Label asked with no width counts a line for
    /// each word: a `Column width=500` with one in it stood far too tall, with
    /// empty space under it.
    ///
    /// Gotcha: a child with `width=fill` still answers with no width: what it
    /// gets is known only once the lines are packed (`lines_of_flow`).
    fn size_in_flow(&self, c: NodeId) -> (Epx, Epx) {
        let written: Option<Epx> = if let Len::Exact(width) = self.placement(c).width { Some(width) } else { None };
        self.size_at(c, written)
    }

    fn flow_min(&self, id: NodeId, inner_w: Option<Epx>) -> (Epx, Epx) {
        let spacing = self.spacing(id);
        let children: Vec<NodeId> = self.visible_children(id).collect();
        let mut sizes: Vec<(Epx, Epx)> = children.iter().map(|c| self.size_in_flow(*c)).collect();
        let widest = sizes.iter().map(|s| s.0).fold(Epx::ZERO, Epx::max);
        match inner_w {
            None => {
                let tallest = sizes.iter().map(|s| s.1).fold(Epx::ZERO, Epx::max);
                if self.node(id).kind == Kind::Toolbar && let Some((over, under)) = self.over_and_under(children.iter().zip(&sizes).map(|(c, size)| (*c, size.0, size.1))) {
                    return (widest, tallest.max(over + under));
                }
                (widest, tallest)
            }
            Some(avail) => {
                // Offered a width, a Flow packs its rows into it and is as
                // wide as its widest PACKED row — how a wrapping Label hugs.
                // So `Flow halign=center` is a centred block of full rows
                // (the sticker sheet); reporting the widest single cell
                // made a hugging Flow one cell wide: a column (user-seen
                // on the S24, 2026-09-28). Placing it at that width breaks
                // the rows at the same items: each row fits, and the item
                // that broke a row still does not.
                let rows = self.lines_of_flow(id, &children, &mut sizes, avail.max(widest), spacing);
                let total_h: Epx = rows.iter().map(|r| r.height).sum::<Epx>() + spacing * (rows.len().saturating_sub(1)) as f32;
                let packed_w: Epx = rows.iter().map(|r| sizes[r.first..r.end].iter().map(|s| s.0).sum::<Epx>() + spacing * (r.end - r.first).saturating_sub(1) as f32).fold(widest, Epx::max);
                (packed_w, total_h)
            }
        }
    }

    // ----- placement ---------------------------------------------------------

    /// The kind of the box that places `id` — its declared parent, looked
    /// past the two nodes that are not boxes: a Grid's `row { }` (the
    /// cell's parent is the Grid, as in the addon, where a row is no node)
    /// and a `repeat` (its items take the host's slots, the way
    /// `visible_children` lifts them). `None` for the root.
    fn placing_parent_kind(&self, id: NodeId) -> Option<Kind> {
        let mut parent = self.node(id).parent;
        while parent != NO_NODE && parent.index() < self.page.nodes.len() {
            let kind = self.laying_kind(parent);
            if !matches!(kind, Kind::GridRow | Kind::Repeat) {
                return Some(kind);
            }
            parent = self.node(parent).parent;
        }
        None
    }

    /// Whether `id`, a box in a Button, sits in the Button's middle along
    /// `axis`, as the Button's `text=` does: at its own size, with no
    /// `halign=` or `valign=` on its line. `content`: its size there. `room`:
    /// the Button's.
    ///
    /// Needed so a picture, a text or a Row of both is where a person who
    /// writes a Button expects it, with no word for it.
    ///
    /// Not a box whose margin names an edge (`margin_left=8` is 8 from the
    /// left), nor one that takes the whole Button: `width=fill`, or with no
    /// size written one that is no Label and no Row, Column or Flow, or that
    /// has something in it that fills (`takes_all_room`).
    #[inline(never)]
    fn is_centered_in_button(&self, id: NodeId, axis: Axis, content: Epx, room: Epx) -> bool {
        let p: &Placement = self.placement(id);
        let margins = self.margins(id);
        let (len, align, near, far) = match axis {
            Axis::X => (p.width, p.halign, margins[0], margins[2]),
            Axis::Y => (p.height, p.valign, margins[1], margins[3]),
        };
        if align != Align::AlignUnset || near.is_some() || far.is_some() {
            return false;
        }
        match len {
            Len::Exact(_) | Len::Hug(_) => true,
            Len::Fill(_) => false,
            // One with no room to spare starts at the Button's edge, so a
            // text too long for it shows its first words.
            Len::Unset => content < room && matches!(self.node(id).kind, Kind::Label | Kind::Row | Kind::Column | Kind::Flow) && !self.takes_all_room(id, axis),
        }
    }

    /// Whether `id`, a box with no size written along `axis`, needs all the
    /// room it is offered there: a shape or a picture with no size, a text
    /// that folds, is cut or says where it lies in its room
    /// (`horizontal_alignment=`), and a box that holds one of these or
    /// something with `fill`.
    ///
    /// Needed because such a box has no size of its own: a picture with none
    /// would show 0 wide.
    fn takes_all_room(&self, id: NodeId, axis: Axis) -> bool {
        let kind: Kind = self.node(id).kind;
        let is_written = |key: PropKey| self.res.prop_as_written(self.page, id, key).is_some();
        match kind {
            Kind::Label => self.page.says_where_its_words_lie(id, axis == Axis::X) || axis == Axis::X && (is_written(PropKey::ClipText) || self.res.bool(self.page, id, PropKey::Wrap).unwrap_or(false)),
            Kind::Button | Kind::Check | Kind::Radio | Kind::Toggle => false,
            Kind::Row | Kind::Column | Kind::Flow | Kind::Layers | Kind::Panel => self.visible_children(id).any(|child| {
                let p: &Placement = self.placement(child);
                let (len, align) = if axis == Axis::X { (p.width, p.halign) } else { (p.height, p.valign) };
                match (self.node(child).kind, len) {
                    (Kind::Gap, _) => self.node(child).gap_fill,
                    (_, Len::Fill(_)) => true,
                    (_, Len::Unset) => align == Align::AlignUnset && self.takes_all_room(child, axis),
                    _ => false,
                }
            }),
            // Its other side and its shape give it a size here.
            _ if is_written(PropKey::Aspect) => {
                let p: &Placement = self.placement(id);
                !matches!(if axis == Axis::X { p.height } else { p.width }, Len::Exact(_))
            }
            _ => true,
        }
    }

    /// Lays `id` into `frame` (the space its parent offers, margins not yet
    /// applied) and recurses. `written`: per axis, whether the frame's
    /// extent is a number the author wrote (see `Lay::written`). The
    /// document root fills its viewport unless it says otherwise.
    fn place(&mut self, id: NodeId, frame: RectEpx, written: [bool; 2]) {
        let rect: RectEpx = self.seat(id, frame, written);
        self.place_children(id, rect);
    }

    /// `place` without the children: writes `id`'s own rect and `written`
    /// flags and returns the rect. Split out so the retained road can
    /// work out the page root's rect again and see whether it moved before
    /// deciding how much under it to place again.
    fn seat(&mut self, id: NodeId, frame: RectEpx, written: [bool; 2]) -> RectEpx {
        let mut p = *self.placement(id);
        // The general road serves container parents too (Panel, ListItem,
        // a Scroll's content, a Grid's cells): their Image default holds
        // here as in a stack. The parent is the DECLARED one — a seated
        // occupant never reaches `place` (the Seat arm fits it).
        let parent_kind: Option<Kind> = self.placing_parent_kind(id);
        if let Some(parent_kind) = parent_kind {
            image_center_default(parent_kind, self.node(id).kind, &mut p);
        }
        let m = self.margins(id);
        // An `automatic=` slot: the value picks its extent or its seat
        // along the host's width (the sliders here are horizontal).
        let frame = match self.node(id).auto {
            Auto::Length(_) => {
                let f = self.res.auto_frac(self.page, id);
                RectEpx { x: frame.x, y: frame.y, w: frame.w * f, h: frame.h }
            }
            Auto::Position(_) => {
                let f = self.res.auto_frac(self.page, id);
                let (own_w, _) = self.size_at(id, Some(frame.w));
                p.width = Len::Hug(0.0);
                RectEpx { x: frame.x + (frame.w - own_w) * f, y: frame.y, w: own_w, h: frame.h }
            }
            // GP33 `automatic=angle` (the knob-thumb seat): the slot's
            // CENTER sits on the circle centered in its host, inside the
            // rim by half the slot's own extent, at from + fraction x
            // sweep (degrees on the compass: 0 = up, clockwise positive).
            Auto::Angle { from, sweep, .. } => {
                let f = self.res.auto_frac(self.page, id);
                let (ow, oh) = self.size_at(id, Some(frame.w));
                let radius = (frame.w.min(frame.h) / 2.0 - ow.max(oh) / 2.0).max(Epx(0.0));
                let theta = (from + f * sweep).to_radians();
                p.width = Len::Hug(0.0);
                p.height = Len::Hug(0.0);
                RectEpx { x: frame.x + frame.w / 2.0 + theta.sin() * radius - ow / 2.0, y: frame.y + frame.h / 2.0 - theta.cos() * radius - oh / 2.0, w: ow, h: oh }
            }
            _ => frame,
        };
        // One line of text is the one content a box cannot bend: a Label
        // keeps the width its text needs even inside a written box, and the
        // written box cuts it (draw) — otherwise the overflow would hide
        // inside a label rect that never pokes past, and nothing would clip
        // it. A label that WRAPS does bend: it takes a written width like
        // any box and folds its text there, inside a word where a word is
        // wider than the box (a text box the user drags narrow). Its
        // longest-word floor holds where the room is no written number.
        let written = if self.node(id).kind == Kind::Label {
            let wraps: bool = self.res.bool(self.page, id, PropKey::Wrap).unwrap_or(false);
            [written[0] && wraps, false]
        } else {
            written
        };
        let (min_w, _) = self.size_at(id, Some(frame.w));
        let is_in_button: bool = parent_kind.is_some_and(Kind::is_button);
        if is_in_button && self.is_centered_in_button(id, Axis::X, min_w, frame.w) {
            p.halign = Align::Center;
        }
        let (x, w) = free_axis(frame.x, frame.w, p.width, p.halign, m[0], m[2], min_w, p.min_width, p.max_width, p.max_width_fill, written[0]);
        // The height minimum at the width the node actually got (wrap
        // text, Flow rows).
        let (_, min_h) = self.size_final(id, w);
        if is_in_button && self.is_centered_in_button(id, Axis::Y, min_h, frame.h) {
            p.valign = Align::Center;
        }
        let (y, h) = free_axis(frame.y, frame.h, p.height, p.valign, m[1], m[3], min_h, p.min_height, p.max_height, p.max_height_fill, written[1]);
        // An `aspect=` derives the unspelled axis from the driven one
        // (numeric or `natural` — `aspect_drive` says which axis; a
        // `natural` with no axis spelled already came out of `image_min`
        // above). Both axes `fill` (or both bare) on a number = the
        // largest ratio box that fits, centered (GPAR80, the addon's
        // _aspect_fit rules). The derived axis is re-seated as an exact
        // size, so `halign=left` on a fill-height Image puts the derived
        // width at the start edge instead of shrinking it to the 0 the
        // measure answered (todo-bugs.md B26: the mask tiles drew nothing).
        let (x, y, w, h) = match self.aspect_drive(id) {
            Some((ratio, AspectDrive::Fit)) => {
                let fw = h * ratio;
                let (w2, h2) = if fw <= w { (fw, h) } else { (w, w / ratio) };
                (x + (w - w2) / 2.0, y + (h - h2) / 2.0, w2, h2)
            }
            Some((ratio, AspectDrive::Height)) => {
                let w2 = h * ratio;
                let (x2, _) = free_axis(frame.x, frame.w, Len::Exact(w2), p.halign, m[0], m[2], w2, Epx(0.0), None, false, written[0]);
                (x2, y, w2, h)
            }
            Some((ratio, AspectDrive::Width)) => {
                let h2 = w / ratio;
                let (y2, _) = free_axis(frame.y, frame.h, Len::Exact(h2), p.valign, m[1], m[3], h2, Epx(0.0), None, false, written[1]);
                (x, y2, w, h2)
            }
            None => (x, y, w, h),
        };
        let rect: RectEpx = self.put_fitted(id, RectEpx { x, y, w, h });
        // What this box hands its own children: a written size or cap is
        // the author's number; a box that merely fills passes on what it
        // was given; a hug box is sized by content, not by a number.
        let fills = |len: Len, align: Align| matches!(len, Len::Fill(_)) || (len == Len::Unset && align == Align::AlignUnset);
        self.written[id] = [
            matches!(p.width, Len::Exact(_)) || p.max_width.is_some() || p.max_width_fill || (fills(p.width, p.halign) && written[0]),
            matches!(p.height, Len::Exact(_)) || p.max_height.is_some() || p.max_height_fill || (fills(p.height, p.valign) && written[1]),
        ];
        rect
    }

    /// The room `id` hands its children: its rect less padding and border.
    #[inline]
    fn inner_of(&self, id: NodeId, rect: RectEpx) -> RectEpx {
        let inset = self.inner_inset(id);
        rect.inset(EdgesEpx { left: inset[0], top: inset[1], right: inset[2], bottom: inset[3] })
    }

    fn place_children(&mut self, id: NodeId, rect: RectEpx) {
        // Only a box that holds something asks where its content starts.
        let rect: RectEpx = if self.res.children(self.page, id).next().is_some() { self.content_frame(id, rect) } else { rect };
        let inner = self.inner_of(id, rect);
        let kind = self.laying_kind(id);
        if places_each_child_alone(kind) {
            let mut children = self.visible_children(id);
            let Some(first) = children.next() else { return };
            // A Label's children may sit in its words. Asked past the
            // first child: a Label with none reads no text here, and a
            // read is a cost every Label's place would pay.
            if kind == Kind::Label && self.place_line_boxes(id, inner, None) {
                return;
            }
            self.place_alone(id, inner, first);
            for c in children {
                self.place_alone(id, inner, c);
            }
            return;
        }
        match kind {
            Kind::Column | Kind::Choice => self.place_stack(id, inner, Axis::Y),
            Kind::List | Kind::Tabs | Kind::Tree => self.place_list(id, inner),
            Kind::Document => self.place_document(id, inner),
            Kind::Row | Kind::Toolbar | Kind::TitleBar => self.place_stack(id, inner, Axis::X),
            Kind::Flow => self.place_flow(id, inner),
            Kind::Tiles => self.place_tiles(id, inner),
            Kind::Grid => self.place_grid(id, inner),
            Kind::Scroll => self.place_scroll(id, inner),
            _ => unreachable!("places_each_child_alone takes every other kind"),
        }
    }

    /// One child of a box that places each child without looking at the
    /// others (`places_each_child_alone`), into the box's `inner` room. The
    /// retained road calls it for the one child a change sits under.
    fn place_alone(&mut self, id: NodeId, inner: RectEpx, c: NodeId) {
        if let Some(window) = self.res.row_window(id) {
            let (first, count): (u32, u32) = window.rows;
            if let Some(at) = (first..first + count).find(|at| self.res.window_rows[*at as usize].node == c) {
                self.place_window_row(id, inner, at);
            }
            return;
        }
        if self.node(id).kind == Kind::Seat {
            // The occupant takes the socket's whole rect: its own alignment
            // and margins never bind here.
            let rect: RectEpx = self.put_fitted(c, inner);
            self.place_children(c, rect);
        } else if self.node(id).kind == Kind::Dock && !matches!(self.node(c).kind, Kind::Rectangle) {
            // The layout takes all of the Dock.
            let rect: RectEpx = self.put_fitted(c, inner);
            self.place_children(c, rect);
        } else {
            // A pane is as hard as a number the author wrote: what is in it
            // does not push it wider.
            let written = if self.node(id).kind == Kind::Pane { [true; 2] } else { self.written[id] };
            self.place(c, inner, written);
        }
    }

    fn place_stack(&mut self, id: NodeId, inner: RectEpx, axis: Axis) {
        if axis == Axis::X && self.node(id).kind == Kind::Toolbar && let Some(more) = self.toolbar_more(id) {
            let cut: u32 = self.toolbar_cut(more, inner.w);
            match self.toolbar_cuts.iter_mut().find(|(node, _)| *node == id) {
                Some(kept) => kept.1 = cut,
                None => self.toolbar_cuts.push((id, cut)),
            }
        }
        let spacing = self.spacing(id);
        let mut lists: StackLists = self.spare_stack_lists.get_mut().pop().unwrap_or_default();
        lists.children.clear();
        lists.children.extend(self.visible_children(id));
        let extent = if axis == Axis::Y { inner.h } else { inner.w };
        let cross = if axis == Axis::Y { Some(inner.w) } else { None };
        // Each child's slot: (floor or fixed size, share weight).
        lists.slots.clear();
        for c in &lists.children {
            let node = self.node(*c);
            let slot: (Epx, f32) = if node.kind == Kind::Gap {
                // `gap` is a weight for a Gap that fills, else its length.
                if node.gap_fill { (Epx::ZERO, node.gap) } else { (self.own(*c, Epx(node.gap)), 0.0) }
            } else if let Some(slot) = self.pane_slot(*c, axis) {
                slot
            } else {
                // A Row child whose `aspect=` derives its width from
                // its height (`Image height=fill, aspect=natural`):
                // the slot is that width. The measure road answers 0
                // here — it is asked per width and never sees the
                // row's height (todo-bugs.md B26) — so the height
                // the child will get across the row is worked out
                // first, the way the cross axis below does it.
                let derived = if axis == Axis::X {
                    let cp = self.placement(*c);
                    let (_, cross_h) = free_axis(inner.y, inner.h, cp.height, cp.valign, None, None, Epx(0.0), cp.min_height, cp.max_height, cp.max_height_fill, self.written[id][1]);
                    self.width_from_height(*c, cross_h)
                } else {
                    None
                };
                (derived.unwrap_or_else(|| self.main_min(*c, axis, cross)), self.fill_weight(*c, axis))
            };
            lists.slots.push(slot);
        }
        let room: Epx = extent - spacing * lists.children.len().saturating_sub(1) as f32;
        self.narrow_panes(axis, room, &lists.children, &mut lists.slots);
        self.give_way(axis, room, &lists.children, &mut lists.slots);
        star_split(room, &lists.slots, &mut lists.sizes, &mut lists.is_fixed);
        // A Toolbar's "…" button sits at its end: the room its tools leave
        // goes before it.
        let more_at: Option<usize> = if axis == Axis::X && self.node(id).kind == Kind::Toolbar { self.toolbar_more(id).and_then(|more| lists.children.iter().position(|c| *c == more.more)) } else { None };
        let end_room: Epx = if more_at.is_some() { (room - lists.sizes.iter().fold(Epx::ZERO, |sum, size| sum + *size)).max(Epx::ZERO) } else { Epx::ZERO };
        let line: Option<Epx> = if axis == Axis::X { self.baseline_line(id, inner, &lists) } else { None };
        let mut cursor = if axis == Axis::Y { inner.y } else { inner.x };
        for i in 0..lists.children.len() {
            if Some(i) == more_at {
                cursor += end_room;
            }
            let c: &NodeId = &lists.children[i];
            let size = lists.sizes[i];
            let node = self.node(*c);
            if node.kind == Kind::Gap {
                self.put(*c, if axis == Axis::Y { RectEpx { x: inner.x, y: cursor, w: inner.w, h: size } } else { RectEpx { x: cursor, y: inner.y, w: size, h: inner.h } });
                cursor += size + spacing;
                continue;
            }
            // The rows of a List with `row_height=`: their length is the
            // slot, and they lie across the whole width.
            if node.kind == Kind::Repeat {
                let rect: RectEpx = RectEpx { x: inner.x, y: cursor, w: inner.w, h: size };
                self.put(*c, rect);
                self.place_window(*c, rect);
                cursor += size + spacing;
                continue;
            }
            let mut p = *self.placement(*c);
            image_center_default(self.laying_kind(id), node.kind, &mut p);
            // The cross axis is a free axis; the main axis is the slot. The
            // cross measure is taken at the width the child got.
            // `hug(n)` (GP34): the slot shares the leftover, the BOX
            // inside it hugs its content, seated per the main-axis align.
            let hug_w = matches!(if axis == Axis::Y { p.height } else { p.width }, Len::Hug(n) if n > 0.0);
            let (main_pos, main_size) = if hug_w {
                let m = lists.slots[i].0.min(size);
                let a = if axis == Axis::Y { p.valign } else { p.halign };
                let off = match a {
                    Align::Center => (size - m) / 2.0,
                    Align::End => size - m,
                    _ => Epx(0.0),
                };
                (cursor + off, m)
            } else {
                (cursor, size)
            };
            let rect = if axis == Axis::Y {
                let (min_w, _) = self.bare_image_in_column(*c, Some(inner.w)).unwrap_or_else(|| self.size_at(*c, Some(inner.w)));
                // A Column child whose `aspect=` derives its width from
                // its height: the width follows the slot it got (B26).
                let min_w = self.width_from_height(*c, main_size).unwrap_or(min_w);
                let (x, w) = free_axis(inner.x, inner.w, p.width, p.halign, None, None, min_w, p.min_width, p.max_width, p.max_width_fill, self.written[id][0]);
                RectEpx { x, y: main_pos, w, h: main_size }
            } else {
                let (y, h) = self.across_row(id, inner, *c, &p, main_size);
                let y: Epx = match line {
                    Some(line) if p.valign == Align::Baseline => line - self.baseline_of(*c, main_size, h),
                    _ => y,
                };
                RectEpx { x: main_pos, y, w: main_size, h }
            };
            let rect: RectEpx = self.put_fitted(*c, rect);
            self.place_children(*c, rect);
            cursor += size + spacing;
        }
        self.spare_stack_lists.get_mut().push(lists);
    }

    /// Places the rows made for the items in view, `repeat`'s of a List
    /// with `row_height=`, in `rect`, the room all its rows take: each
    /// where its item lies.
    fn place_window(&mut self, repeat: NodeId, rect: RectEpx) {
        let Some(window) = self.res.row_window(repeat) else { return };
        for at in window.rows.0..window.rows.0 + window.rows.1 {
            self.place_window_row(repeat, rect, at);
        }
    }

    /// Places row `at` of `Resolved::window_rows`, one of `repeat`'s.
    fn place_window_row(&mut self, repeat: NodeId, rect: RectEpx, at: u32) {
        let row: WindowRowLook = self.res.window_rows[at as usize];
        let spacing: Epx = rows_spacing(self.page, self.res, repeat);
        let p: Placement = *self.placement(row.node);
        // Only a row that does not fill the List's width asks how wide it
        // is.
        let min_w: Epx = if matches!(p.width, Len::Unset | Len::Fill(_)) && p.halign == Align::AlignUnset { Epx::ZERO } else { self.size_at(row.node, Some(rect.w)).0 };
        let (x, w): (Epx, Epx) = free_axis(rect.x, rect.w, p.width, p.halign, None, None, min_w, p.min_width, p.max_width, p.max_width_fill, self.written[repeat][0]);
        let (before, height): (Epx, Epx) = (self.own(repeat, row.before), self.own(repeat, row.height));
        let placed: RectEpx = self.put_fitted(row.node, RectEpx { x, y: rect.y + before + spacing * row.place as f32, w, h: height });
        self.place_children(row.node, placed);
    }

    fn place_flow(&mut self, id: NodeId, inner: RectEpx) {
        let spacing = self.spacing(id);
        let children: Vec<NodeId> = self.visible_children(id).collect();
        let mut sizes: Vec<(Epx, Epx)> = children.iter().map(|c| self.size_in_flow(*c)).collect();
        if prop::Axis::read(self.res, self.page, id, PropKey::Orientation) == Some(prop::Axis::Vertical) {
            // `orientation=vertical` (GPAR97, WrapPanel's other axis):
            // items run DOWN and wrap into columns — the same packing,
            // transposed (a column is as wide as its widest item).
            let swapped: Vec<(Epx, Epx)> = sizes.iter().map(|(w, h)| (*h, *w)).collect();
            let cols = flow_rows(&swapped, inner.h, spacing);
            let mut x = inner.x;
            for col in cols {
                // The transposed stretch: `height=fill` takes the
                // column's leftover (GP34).
                let count = col.end - col.first;
                let used: Epx = sizes[col.first..col.end].iter().map(|s| s.1).sum::<Epx>() + spacing * count.saturating_sub(1) as f32;
                let weights: f32 = (col.first..col.end).map(|i| if let Len::Fill(n) = self.placement(children[i]).height { n } else { 0.0 }).sum();
                let extra = (inner.h - used).max(Epx(0.0));
                let mut y = inner.y;
                for i in col.first..col.end {
                    let c = children[i];
                    let (w, h) = sizes[i];
                    let mut p = *self.placement(c);
                    image_center_default(self.node(id).kind, self.node(c).kind, &mut p);
                    let h = if let Len::Fill(n) = p.height {
                        let stretched = if weights > 0.0 { h + extra * n / weights } else { h };
                        p.max_height.map_or(stretched, |c| stretched.min(c))
                    } else {
                        h
                    };
                    let (cx, cw) = free_axis(x, col.height, p.width, p.halign, None, None, w, p.min_width, p.max_width, false, false);
                    let rect = RectEpx { x: cx, y, w: cw, h };
                    let rect: RectEpx = self.put_fitted(c, rect);
                    self.place_children(c, rect);
                    y += h + spacing;
                }
                x += col.height + spacing;
            }
            return;
        }
        let rows = self.lines_of_flow(id, &children, &mut sizes, inner.w, spacing);
        let mut y = inner.y;
        for row in rows {
            let (left, weights): (Epx, f32) = self.left_of_line(&row, &children, &sizes, inner.w, spacing);
            let mut x = inner.x;
            for i in row.first..row.end {
                let c = children[i];
                let (w, h) = sizes[i];
                // A Flow is a container (the addon's FlowContainer): the
                // Image centring default holds on the line's cross axis.
                let mut p = *self.placement(c);
                image_center_default(self.node(id).kind, self.node(c).kind, &mut p);
                let w: Epx = self.width_in_line(c, w, left, weights);
                let (cy, ch) = free_axis(y, row.height, p.height, p.valign, None, None, h, p.min_height, p.max_height, false, false);
                let cy: Epx = match row.letters {
                    Some(letters) if p.valign == Align::Baseline => self.text.on_pixel(y + letters) - self.baseline_of(c, w, ch),
                    _ => cy,
                };
                let rect = RectEpx { x, y: cy, w, h: ch };
                let rect: RectEpx = self.put_fitted(c, rect);
                self.place_children(c, rect);
                x += w + spacing;
            }
            y += row.height + spacing;
        }
    }

    // ----- tiles -------------------------------------------------------------

    /// The Tiles lattice: `cols` columns of one width with `spacing=`
    /// between them and between the rows (none written = the cells
    /// touch); a cell is `span` columns and the gutters between them
    /// (`full_row` = the whole width), packed first-fit in declaration
    /// order, wrapping whole; a row is as tall as its tallest cell.
    fn tiles_cells(&self, id: NodeId, inner_w: Epx) -> (Vec<(NodeId, RectEpx)>, Epx) {
        let spacing = self.spacing(id);
        let cols = self.res.num(self.page, id, PropKey::Cols).unwrap_or(1.0).max(1.0) as usize;
        let unit = ((inner_w - spacing * (cols as f32 - 1.0)) / cols as f32).max(Epx(0.0));
        // `cells=natural` (D112): a cell is as wide as its own content, so
        // short names pack several to a row and a long one takes what it
        // needs — the names-only catalog. `span=` says nothing then (there
        // is no unit to count); `full_row` and exact widths keep their
        // meaning. Capped at the lattice width: a name wider than the
        // screen gets its own row and its content clips or wraps there,
        // like any oversized cell.
        let natural = Cells::read(self.res, self.page, id, PropKey::Cells) == Some(Cells::Natural);
        let mut out: Vec<(NodeId, RectEpx)> = Vec::new();
        let mut x = Epx::ZERO;
        let mut in_row = 0usize;
        let mut y = Epx::ZERO;
        let mut row_h = Epx::ZERO;
        let mut row_first = 0usize;
        // Godot's `_pack` shape: x advances by each cell's own width and
        // a row wraps when the next cell would poke past the edge — span
        // cells step by `unit × span` (the lattice), an EXACT-width cell
        // packs at its own pitch (the shipped icon-size flip; GPAR75/115.
        // Godot takes the fixed width from a code `set_cell` only; here
        // any exact width on the cell means it — one rule, no code-only
        // channel).
        for c in self.visible_children(id) {
            let full = self.res.bool(self.page, c, PropKey::FullRow).unwrap_or(false);
            let span = if full { cols } else { (self.res.num(self.page, c, PropKey::Span).unwrap_or(1.0).max(1.0) as usize).min(cols) };
            let w = if full {
                inner_w
            } else if let Len::Exact(fw) = self.placement(c).width {
                fw.max(self.placement(c).min_width)
            } else if natural {
                self.size_at(c, None).0.min(inner_w)
            } else {
                unit * span as f32 + spacing * (span as f32 - 1.0)
            };
            if in_row > 0 && x + w > inner_w + Epx(0.01) {
                y += row_h + spacing;
                for (_, r) in &mut out[row_first..] {
                    r.h = row_h;
                }
                row_first = out.len();
                x = Epx(0.0);
                in_row = 0;
                row_h = Epx(0.0);
            }
            let (_, h) = self.size_final(c, w);
            out.push((c, RectEpx { x, y, w, h }));
            row_h = row_h.max(h);
            x += w + spacing;
            in_row += 1;
        }
        for (_, r) in &mut out[row_first..] {
            r.h = row_h;
        }
        let total_h: Epx = if out.is_empty() { Epx::ZERO } else { y + row_h };
        (out, total_h)
    }

    fn tiles_min(&self, id: NodeId, inner_w: Option<Epx>) -> (Epx, Epx) {
        // Minimum width is the widest cell's own minimum (FlowContainer's
        // rule); the height needs a granted width.
        let widest = self.visible_children(id).map(|c| self.size_at(c, None).0).fold(Epx::ZERO, Epx::max);
        match inner_w {
            None => (widest, Epx(0.0)),
            Some(w) => {
                let (_, h) = self.tiles_cells(id, w);
                (widest, h)
            }
        }
    }

    /// Tiles is a container in the addon, but its cells are fixed to the
    /// lattice (a cell IS its slot: unit × span wide, its own height), so
    /// the Image centring default (`image_center_default`) has no free
    /// axis to act on here and is not applied.
    fn place_tiles(&mut self, id: NodeId, inner: RectEpx) {
        let (cells, _) = self.tiles_cells(id, inner.w);
        for (c, r) in cells {
            let (_, own_h) = self.size_at(c, Some(r.w));
            // A cell is as tall as its own minimum, top-aligned in its row —
            // heights are content truth, `height=fill` does not stretch a
            // cell to the row.
            let h = own_h;
            let rect = RectEpx { x: inner.x + r.x, y: inner.y + r.y, w: r.w, h };
            let rect: RectEpx = self.put_fitted(c, rect);
            self.place_children(c, rect);
        }
    }

    /// The room a Scroll holds for its bars: (under the content or over it,
    /// at a side of it).
    fn scroll_bars(&self, id: NodeId) -> (Epx, Epx) {
        if !holds_lane(self.res, self.page, id) {
            return (Epx::ZERO, Epx::ZERO);
        }
        let (sx, sy) = self.scroll_axes(id);
        let thick: Epx = self.own(id, SCROLL_BAR_EPX);
        (if sx { thick } else { Epx::ZERO }, if sy { thick } else { Epx::ZERO })
    }

    fn place_scroll(&mut self, id: NodeId, inner: RectEpx) {
        let (sx, sy) = self.scroll_axes(id);
        let (lane_across, lane_beside) = self.scroll_bars(id);
        let inner: RectEpx = beside_lanes(self.page, self.res, id, inner, lane_across, lane_beside);
        for c in self.visible_children(id) {
            let (min_w, min_h) = self.size_at(c, if sx { None } else { Some(inner.w) });
            // Content takes the viewport and scrolls past it when larger.
            let w = if sx { inner.w.max(min_w) } else { inner.w };
            let h = if sy { inner.h.max(min_h) } else { inner.h };
            // Where the Scroll stands at offset 0: its pan comes off
            // the rects shown (`Lay::panned`).
            let frame = RectEpx { x: inner.x, y: inner.y, w, h };
            // On an axis that does not pan, the viewport is as hard as a
            // number the author wrote, so content that fills that axis
            // stays on screen. Only what cannot bend (a Label's text) pokes
            // past it and is cut, instead of stretching every full-width
            // row past the edge with it.
            self.place(c, frame, [!sx, !sy]);
        }
    }

    /// The List IS its own viewport (D121, the addon's internal
    /// GogoScroll): its body — statics, the `empty` view and the rows —
    /// stacks in a frame as tall as the content and pans under the box,
    /// so statics scroll WITH the rows, one doctrine both ways. Placed
    /// where it stands at offset 0, like what a Scroll holds
    /// (`Lay::panned`).
    fn place_list(&mut self, id: NodeId, inner: RectEpx) {
        // A file's `when` that writes `layout` on such a List does not
        // build (G9017); a code write is found here.
        debug_assert!(rows_box(self.page, id).is_some() || Layout::read(self.res, self.page, id, PropKey::Layout).is_none(), "code wrote `layout` on a List with no `layout` block: the List has no box to lay out another way, so the write shows nothing. Write the block in the file: `layout Column {{ repeat … }}`");
        let horizontal = list_is_row(self.page, self.res, id);
        // bars= (D138): the words a Scroll takes.
        let lane: Epx = if holds_lane(self.res, self.page, id) { self.own(id, SCROLL_BAR_EPX) } else { Epx::ZERO };
        let inner: RectEpx = if horizontal { beside_lanes(self.page, self.res, id, inner, lane, Epx::ZERO) } else { beside_lanes(self.page, self.res, id, inner, Epx::ZERO, lane) };
        if let Some(end) = crate::dock::bar_end(self.page, id) {
            return self.place_bar_of_tabs(id, end, inner);
        }
        let frame = if horizontal {
            let w = self.stack_min(id, Axis::Y, None).0;
            RectEpx { x: inner.x, y: inner.y, w: w.max(inner.w), h: inner.h }
        } else {
            let h = self.stack_min(id, Axis::Y, Some(inner.w)).1;
            RectEpx { x: inner.x, y: inner.y, w: inner.w, h: h.max(inner.h) }
        };
        self.place_stack(id, frame, Axis::Y);
    }

    /// Places the tabs of a Dock's bar `strip`, and `end`, the box that stands
    /// after the last one (`dock::bar_end`).
    ///
    /// Needed so what a bar holds beside its tabs is always in view: with more
    /// tabs than fit, `end` is at the bar's end, and the tabs scroll in the
    /// room it leaves. The box of the tabs is as large as that room, and the
    /// bar's scroll offset moves what is in it (`pan_of`).
    ///
    /// With fewer, `end` takes all the room after them, so a `gap fill` in it
    /// pushes what follows to the bar's end.
    fn place_bar_of_tabs(&mut self, strip: NodeId, end: NodeId, inner: RectEpx) {
        let Some(rows) = rows_box(self.page, strip) else { return };
        let end_width: Epx = if self.gone(end) { Epx::ZERO } else { self.child_extent(end, None).0 };
        let tabs_width: Epx = self.child_extent(rows, None).0;
        let room: RectEpx = RectEpx { w: tabs_width.min((inner.w - end_width).max(Epx::ZERO)), ..inner };
        self.put(rows, room);
        self.place_children(rows, RectEpx { w: tabs_width, ..room });
        if !self.gone(end) {
            self.place(end, RectEpx { x: room.right(), w: (inner.right() - room.right()).max(end_width), ..inner }, [false; 2]);
        }
    }

    /// The least size of a Dock's bar of tabs with the box `end` after them:
    /// side by side, as high as the higher one.
    fn bar_of_tabs_min(&self, strip: NodeId, end: NodeId) -> (Epx, Epx) {
        let mut least: (Epx, Epx) = (Epx::ZERO, Epx::ZERO);
        for child in rows_box(self.page, strip).into_iter().chain([end]).filter(|child| !self.gone(*child)) {
            let (w, h): (Epx, Epx) = self.child_extent(child, None);
            least = (least.0 + w, least.1.max(h));
        }
        least
    }

    /// A Document is its own viewport, as a List is (D121): its statics
    /// stack at the top of its content, above its text, and pan with it.
    /// Its text is no node: its blocks are laid out after the layout, under
    /// the statics (`Runtime::lay_out_documents`).
    fn place_document(&mut self, id: NodeId, inner: RectEpx) {
        let inner: RectEpx = document_view(self.page, self.res, id, inner, self.scroll_axes(id).0);
        let h: Epx = self.stack_min(id, Axis::Y, Some(inner.w)).1;
        self.place_stack(id, RectEpx { h, ..inner }, Axis::Y);
    }

    /// Minimum of a List's non-repeating content: visible non-row
    /// children stacked with spacing — exact in the empty state, a
    /// floor always. Rows never size the box, and a `layout` strip is
    /// the rows' seat, skipped whole (D128).
    fn list_fixed_min(&self, id: NodeId, inner_w: Option<Epx>) -> (Epx, Epx) {
        let spacing = self.spacing(id);
        let (mut w, mut h, mut count) = (Epx::ZERO, Epx::ZERO, 0u32);
        for c in self.sizing_children(id) {
            let n = self.node(c);
            // The `repeat` is here only when the List has `row_height=`: it
            // then stands for all its rows.
            if n.kind.is_row() || n.kind == Kind::Repeat {
                continue;
            }
            if rows_box(self.page, id) == Some(c) {
                continue;
            }
            let (cw, ch) = self.child_extent(c, inner_w);
            w = w.max(cw);
            h += ch;
            count += 1;
        }
        if count > 1 {
            h += spacing * (count - 1) as f32;
        }
        (w, h)
    }

    fn scroll_axes(&self, id: NodeId) -> (bool, bool) {
        scroll_axes_of(self.page, self.res, id)
    }

    // ----- grid --------------------------------------------------------------

    fn grid_tracks(&self, id: NodeId) -> Vec<Len> {
        let Some(cols) = self.res.prop(self.page, id, PropKey::Cols) else { return vec![Len::Fill(1.0)] };
        self.page
            .list(cols)
            .iter()
            // A `$ref` entry (`cols=[80, $w]`) is a theme number: deref
            // here or the track silently lays out as `fill` (GPAR114).
            .map(|v| match crate::runtime::deref(self.page, self.res.variant, *v).for_key(PropKey::Width) {
                Value::VLen(length) => Len::Exact(self.own(id, length)),
                Value::VIdent(w) if self.page.str(w) == "hug" => Len::Hug(0.0),
                Value::VIdent(_) => Len::Fill(1.0),
                Value::VCall { name, args } => {
                    let weight = self.page.values.get(args.0 as usize).and_then(|a| if let Value::VNum(n) = a { Some(*n) } else { None }).unwrap_or(1.0);
                    if self.page.str(name) == "hug" { Len::Hug(weight) } else { Len::Fill(weight) }
                }
                _ => Len::Fill(1.0),
            })
            .collect()
    }

    /// Every cell of the grid with its lattice place and measured size —
    /// rows walk left to right, `skip` covers one track.
    fn grid_cells(&self, rows: &[NodeId], inner_w: Option<Epx>) -> Vec<GridCell> {
        let mut out = Vec::new();
        for (ri, r) in rows.iter().enumerate() {
            let mut track = 0usize;
            for c in self.page.children(*r) {
                if self.node(c).kind == Kind::Skip {
                    track += 1;
                    continue;
                }
                let col_span = self.res.num(self.page, c, PropKey::ColSpan).unwrap_or(1.0).max(1.0) as usize;
                let row_span = self.res.num(self.page, c, PropKey::RowSpan).unwrap_or(1.0).max(1.0) as usize;
                if !self.gone(c) {
                    let (w, h) = self.size_at(c, inner_w);
                    out.push(GridCell { node: c, row: ri, col: track, col_span, row_span, w, h });
                }
                track += col_span;
            }
        }
        out
    }

    /// A row's declared height: its own `height=`, else the grid's
    /// `row_height=` default, else content (`Unset`).
    fn grid_row_len(&self, grid: NodeId, row: NodeId) -> Len {
        let own = self.placement(row).height;
        if !matches!(own, Len::Unset) {
            return own;
        }
        match self.res.prop(self.page, grid, PropKey::RowHeight) {
            Some(Value::VLen(length)) => Len::Exact(length),
            Some(Value::VIdent(w)) if self.page.str(w) == "fill" => Len::Fill(1.0),
            Some(Value::VCall { name, args }) if self.page.str(name) == "fill" => {
                let w = self.page.values.get(args.0 as usize).and_then(|a| if let Value::VNum(n) = a { Some(*n) } else { None }).unwrap_or(1.0);
                Len::Fill(w)
            }
            _ => Len::Unset,
        }
    }

    /// Track and row minimums: px and written heights as declared, hug
    /// from single-span cells, then each spanned cell's deficit spread
    /// equally over the hug tracks/rows it covers (fill next; an
    /// all-fixed span clips — fixed is fixed; the shipped GogoGrid
    /// `_base_sizes`).
    fn grid_measure(&self, id: NodeId, inner_w: Option<Epx>) -> GridMeasure {
        let spacing = self.spacing(id);
        let tracks = self.grid_tracks(id);
        let rows: Vec<NodeId> = self.visible_children(id).collect();
        let row_len: Vec<Len> = rows.iter().map(|r| self.grid_row_len(id, *r)).collect();
        let cells = self.grid_cells(&rows, inner_w);
        let mut track_min = vec![Epx::ZERO; tracks.len()];
        for (i, t) in tracks.iter().enumerate() {
            if let Len::Exact(n) = t {
                track_min[i] = *n;
            }
        }
        for cell in &cells {
            if cell.col_span == 1 && cell.col < tracks.len() && !matches!(tracks[cell.col], Len::Exact(_)) {
                track_min[cell.col] = track_min[cell.col].max(cell.w);
            }
        }
        for cell in &cells {
            if cell.col_span > 1 {
                spread(&mut track_min, cell.col, cell.col_span, cell.w, spacing, |i| !matches!(tracks.get(i), Some(Len::Exact(_)) | Some(Len::Fill(_))), |i| matches!(tracks.get(i), Some(Len::Fill(_))));
            }
        }
        let mut row_min = vec![Epx::ZERO; rows.len()];
        for (ri, r) in rows.iter().enumerate() {
            row_min[ri] = match row_len[ri] {
                Len::Exact(n) => n,
                _ => self.placement(*r).min_height,
            };
        }
        for cell in &cells {
            if cell.row_span == 1 && cell.row < rows.len() && !matches!(row_len[cell.row], Len::Exact(_)) {
                row_min[cell.row] = row_min[cell.row].max(cell.h);
            }
        }
        for cell in &cells {
            if cell.row_span > 1 {
                spread(&mut row_min, cell.row, cell.row_span, cell.h, spacing, |i| matches!(row_len.get(i), Some(Len::Unset) | Some(Len::Hug(_))), |i| matches!(row_len.get(i), Some(Len::Fill(_))));
            }
        }
        (tracks, track_min, rows, row_len, row_min, cells)
    }

    fn grid_min(&self, id: NodeId, inner_w: Option<Epx>) -> (Epx, Epx) {
        let spacing = self.spacing(id);
        let (tracks, track_min, _rows, _row_len, row_min, _cells) = self.grid_measure(id, inner_w);
        let w: Epx = track_min.iter().sum::<Epx>() + spacing * tracks.len().saturating_sub(1) as f32;
        let h: Epx = row_min.iter().sum::<Epx>() + spacing * row_min.len().saturating_sub(1) as f32;
        (w, h)
    }

    fn place_grid(&mut self, id: NodeId, inner: RectEpx) {
        let spacing = self.spacing(id);
        let (tracks, track_min, rows, row_len, row_min, cells) = self.grid_measure(id, Some(inner.w));
        // The grid was told its size and splits it, the way a stack does:
        // a fill track shares what's left (smallest 0), a fill row shares
        // too (smallest its `min_height`); the rest take their measured size.
        let track_slots: Vec<(Epx, f32)> = tracks.iter().zip(&track_min).map(|(t, m)| if let Len::Fill(w) = t { (Epx::ZERO, *w) } else { (*m, 0.0) }).collect();
        let (mut track_size, mut row_size, mut is_fixed): (Vec<Epx>, Vec<Epx>, Vec<bool>) = (Vec::new(), Vec::new(), Vec::new());
        star_split(inner.w - spacing * tracks.len().saturating_sub(1) as f32, &track_slots, &mut track_size, &mut is_fixed);
        let row_slots: Vec<(Epx, f32)> = rows.iter().enumerate().map(|(ri, r)| if let Len::Fill(w) = row_len[ri] { (self.placement(*r).min_height, w) } else { (row_min[ri], 0.0) }).collect();
        star_split(inner.h - spacing * rows.len().saturating_sub(1) as f32, &row_slots, &mut row_size, &mut is_fixed);
        let mut track_x = Vec::with_capacity(tracks.len());
        let mut x = inner.x;
        for s in &track_size {
            track_x.push(x);
            x += *s + spacing;
        }
        let mut row_y = Vec::with_capacity(rows.len());
        let mut y = inner.y;
        for (ri, r) in rows.iter().enumerate() {
            row_y.push(y);
            self.put(*r, RectEpx { x: inner.x, y, w: inner.w, h: row_size[ri] });
            y += row_size[ri] + spacing;
        }
        for cell in &cells {
            if cell.col >= tracks.len() || cell.row >= rows.len() {
                continue;
            }
            let last_c = (cell.col + cell.col_span).min(tracks.len());
            let last_r = (cell.row + cell.row_span).min(rows.len());
            let cw: Epx = track_size[cell.col..last_c].iter().sum::<Epx>() + spacing * (last_c - cell.col - 1) as f32;
            let ch: Epx = row_size[cell.row..last_r].iter().sum::<Epx>() + spacing * (last_r - cell.row - 1) as f32;
            self.place(cell.node, RectEpx { x: track_x[cell.col], y: row_y[cell.row], w: cw, h: ch }, [false, false]);
        }
    }
}

/// One grid cell with its lattice place and measured natural size.
struct GridCell {
    node: NodeId,
    row: usize,
    col: usize,
    col_span: usize,
    row_span: usize,
    w: Epx,
    h: Epx,
}

/// Spread a spanned cell's size deficit into the spannable slots: hug
/// slots take it equally; with none, fill slots; with none, the content
/// clips — fixed is fixed (the shipped GogoGrid `_base_sizes`).
fn spread(base: &mut [Epx], at: usize, span: usize, need: Epx, spacing: Epx, hug: impl Fn(usize) -> bool, fill: impl Fn(usize) -> bool) {
    let last = (at + span).min(base.len());
    if last <= at {
        return;
    }
    let have: Epx = base[at..last].iter().sum::<Epx>() + spacing * (last - at - 1) as f32;
    let deficit = need - have;
    if deficit <= Epx(0.0) {
        return;
    }
    let takers: Vec<usize> = (at..last).filter(|i| hug(*i)).collect();
    let takers: Vec<usize> = if takers.is_empty() { (at..last).filter(|i| fill(*i)).collect() } else { takers };
    if takers.is_empty() {
        return;
    }
    for i in &takers {
        base[*i] += deficit / takers.len() as f32;
    }
}

/// ARRANGE along one axis (spec "Placement", the star rule): fixed slots
/// take their size, fill slots share what is left by weight, and a fill
/// slot whose share is under its floor takes the floor — the rest
/// re-share. `slots`: (size, or floor for a fill; fill weight, 0 = fixed).
/// `extent` = the room after spacing. The sizes come back in `out`, one
/// per slot; `is_fixed` is scratch. Both are the caller's lists, so a stack
/// placed at every step of a pan allocates nothing here.
fn star_split(extent: Epx, slots: &[(Epx, f32)], out: &mut Vec<Epx>, is_fixed: &mut Vec<bool>) {
    out.clear();
    out.extend(slots.iter().map(|(m, _)| *m));
    is_fixed.clear();
    is_fixed.extend(slots.iter().map(|(_, w)| *w <= 0.0));
    loop {
        let used: Epx = out.iter().zip(is_fixed.iter()).filter(|(_, f)| **f).map(|(s, _)| *s).sum();
        let weight: f32 = slots.iter().zip(is_fixed.iter()).filter(|(_, f)| !**f).map(|((_, w), _)| *w).sum();
        if weight <= 0.0 {
            break;
        }
        let left = (extent - used).max(Epx(0.0));
        let mut clamped = false;
        for (i, (floor, w)) in slots.iter().enumerate() {
            if is_fixed[i] {
                continue;
            }
            let share: Epx = left * *w / weight;
            if share < *floor {
                out[i] = *floor;
                is_fixed[i] = true;
                clamped = true;
            } else {
                out[i] = share;
            }
        }
        if !clamped {
            break;
        }
    }
}

struct FlowRow {
    first: usize,
    end: usize,
    height: Epx,
    /// How far under its top the letters of those with `valign=baseline`
    /// stand (`Lay::lines_of_flow`); `None` when none says it.
    letters: Option<Epx>,
}

fn flow_rows(sizes: &[(Epx, Epx)], avail: Epx, spacing: Epx) -> Vec<FlowRow> {
    let mut rows = Vec::new();
    let mut first = 0;
    let mut x = Epx::ZERO;
    let mut height = Epx::ZERO;
    for (i, (w, h)) in sizes.iter().enumerate() {
        let next: Epx = if i > first { x + spacing + *w } else { *w };
        if i > first && next > avail {
            rows.push(FlowRow { first, end: i, height, letters: None });
            first = i;
            x = *w;
            height = *h;
        } else {
            x = next;
            height = height.max(*h);
        }
    }
    if first < sizes.len() {
        rows.push(FlowRow { first, end: sizes.len(), height, letters: None });
    }
    rows
}

/// One free axis (spec "Placement"): returns (position, size).
/// `start`/`extent` = the frame the parent offers; `content` = the node's
/// minimum on this axis; `floor`/`cap` = min_*/max_*; `cap_fill` =
/// `max_*=fill`.
#[allow(clippy::too_many_arguments)]
fn free_axis(start: Epx, extent: Epx, len: Len, align: Align, m_near: Option<Epx>, m_far: Option<Epx>, content: Epx, floor: Epx, cap: Option<Epx>, cap_fill: bool, frame_written: bool) -> (Epx, Epx) {
    let near = m_near.unwrap_or(Epx(0.0));
    let far = m_far.unwrap_or(Epx(0.0));
    let filled = extent - near - far;
    // An aligned axis with no size key hugs: alignment carves the default fill.
    let len = if len == Len::Unset && align != Align::AlignUnset { Len::Hug(0.0) } else { len };
    // Both edges named on an unaligned axis with NO size word: the box
    // spans them. A written size is never stretched by margins — an exact
    // number IS the box, and a hug box is as wide as its content; margins
    // are gaps around it (decided 2026-08-31,
    // docs/todo-gogo-parity.md/GPAR39: `width=hug, margin=8` pins 8 in
    // from the near edge, Godot's reading). Aligned (the toast:
    // `width=hug, max_width=fill, halign=center, margins`), the margins
    // only inset the measuring frame.
    if m_near.is_some() && m_far.is_some() && matches!(len, Len::Unset | Len::Fill(_)) && align == Align::AlignUnset {
        return (start + near, if frame_written { filled.max(floor) } else { filled.max(floor).max(content) });
    }
    // Both margins on an aligned axis inset the measuring frame ONCE —
    // the align arms below must then see them as spent, or a left-aligned
    // capped box sits at 2× its margin (GPAR38; the centered case was
    // already right, the inset frame's midpoint carries the (near-far)/2
    // shift the addon's cap.fill-margin-shift pins).
    let (start, extent, near, far) = if align != Align::AlignUnset && m_near.is_some() && m_far.is_some() { (start + near, filled, Epx::ZERO, Epx::ZERO) } else { (start, extent, near, far) };
    // An unwritten size (stretch, fill) takes the room it is given. When
    // that room comes from nowhere the author wrote (the viewport, a chain
    // of unwritten boxes) it is never smaller than its content — the same
    // rule a stack's fill child follows. When the room IS a number the
    // author wrote (an exact size or a cap up the chain), that number is
    // the answer: a written box is hard for itself and for what fills it
    // (decided 2026-08-30 after the toolbar's app bar, filling an 80-tall
    // strip, grew to its 150-tall content and carried its bottom-anchored
    // buttons off the screen). The written box clips what pokes past (draw).
    let mut size = match len {
        Len::Unset | Len::Fill(_) => if frame_written { filled } else { filled.max(content) },
        Len::Exact(n) => n,
        Len::Hug(_) => content,
    };
    let cap = if cap_fill { Some(filled) } else { cap };
    if let Some(cap) = cap && !matches!(len, Len::Exact(_)) {
        size = size.min(cap);
    }
    size = size.max(floor);
    if matches!(len, Len::Unset | Len::Fill(_)) && cap.is_none() {
        // A filled axis: inset by the margins, the unnamed edge bound at 0.
        return (start + near, size);
    }
    let pos = match align {
        Align::Start | Align::Baseline => start + near,
        Align::End => start + extent - far - size,
        // Centered in the room the written margins leave: one margin
        // shifts the box by half of it.
        Align::Center => start + near + (extent - near - far - size) / 2.0,
        Align::AlignUnset => {
            // A pin: the named edge moves, the other follows at size distance.
            if m_near.is_some() {
                start + near
            } else if m_far.is_some() {
                start + extent - far - size
            } else if matches!(len, Len::Fill(_) | Len::Unset) {
                // A capped fill with no side named: centered (WPF Stretch+Max).
                start + (extent - size) / 2.0
            } else {
                start
            }
        }
    };
    (pos, size)
}

/// Where the shown part of a revealed box starts, from the start of the
/// box as placed: `hidden` is how much of the box does not show.
fn shown_from(align: Align, hidden: Epx) -> Epx {
    match align {
        Align::End => hidden,
        Align::Center => hidden / 2.0,
        Align::Start | Align::Baseline | Align::AlignUnset => Epx(0.0),
    }
}

/// Which axes a Scroll pans: `allow=` when present, else down only, and
/// down only when its height is no bare hug (a hug height is as tall as
/// its content, nothing to scroll). The one rule for layout and input.
pub fn scroll_axes_of(page: &Page, res: &Resolved, id: NodeId) -> (bool, bool) {
        // A Document scrolls down its text, its statics with it, and sideways
        // along lines that do not fold.
        if page.nodes[id].kind == Kind::Document {
            return (page.documents.iter().find(|view| view.node == id).is_some_and(|view| !view.is_folded(page, res)), true);
        }
        if page.nodes[id].kind.holds_rows() {
            // A List self-scrolls on its layout's axis (D121/D128): a
            // `layout Row` strip pans sideways, everything else scrolls
            // down; statics pan with the rows either way.
            return if list_is_row(page, res, id) { (true, false) } else { (false, true) };
        }
        if let Some(allow) = Allow::read(res, page, id, PropKey::Allow) {
            return match allow {
                Allow::Horizontal => (true, false),
                Allow::Both => (true, true),
                Allow::Vertical => (false, true),
            };
        }
        // No `allow=`: a Scroll pans down only, so its content is as wide
        // as the Scroll and a text that wraps wraps there; sideways is
        // written (`allow=horizontal`). Down, a hug height is
        // content-sized, nothing left to scroll; a capped hug scrolls past
        // its cap; every other height scrolls (GP36).
        let p = res.placement_of(id);
        let sy = !matches!(p.height, Len::Hug(_)) || p.max_height.is_some();
        (false, sy)
}

// ----- the retained road (B36-DES stage 3) --------------------------------

/// Can nothing under this box change its size? `true` for an exact width
/// AND height, or — on a Scroll — a scrolling axis with no cap (its
/// measure reports nothing on that axis; the content scrolls past). This
/// is where the retained road's walk up from a changed node STOPS: a
/// change under such a box moves nothing outside it, because every road
/// that places its siblings or its ancestors asks only `size_at` of the
/// box (an exact axis answers the number whatever the content) and the
/// box's own rect follows its own words and the frame its parent hands
/// it. A `fill` box under an exact free parent would hold too, but a
/// fill child of a STACK floors its slot at its content (`main_min`), so
/// the rule stays with exact and scrolling axes. What is not a box at
/// all — a `repeat` (its rows take the host's slots) and a Grid `row`
/// (the Grid places the cells) — never stops the walk, and neither does
/// a Grid CELL: a cell past the track count is never placed at all
/// (`place_grid` skips it), which only the Grid knows, so the walk goes
/// on to the Grid and the Grid places its cells again.
/// Whether a box of `kind` places each child without looking at its
/// siblings: a Panel's children overlap, each placed in the whole room
/// (`Panel { Image photo; Label caption, valign=bottom }` — the caption's
/// seat never depends on the photo); a Seat holds its occupant. Stacks,
/// wraps, grids, lists and scrolls hand each child a slot worked out from
/// all of them. `place_children` branches on it, so the retained road
/// can trust it: under such a box a change re-places its own child only.
fn places_each_child_alone(kind: Kind) -> bool {
    !matches!(kind, Kind::Column | Kind::Choice | Kind::List | Kind::Tabs | Kind::Tree | Kind::Row | Kind::Toolbar | Kind::TitleBar | Kind::Flow | Kind::Tiles | Kind::Grid | Kind::Scroll | Kind::Document)
}

/// The room a Scroll that scrolls both ways holds for its bars, as
/// `Lay::scroll_bars` has it; none for any other box.
///
/// Needed by how far such a Scroll goes: each bar takes room from the way the
/// other one goes, and the last of the content would stay behind it. A box
/// that scrolls one way loses no room that way.
pub(crate) fn lanes_of_both_ways(page: &Page, res: &Resolved, id: NodeId) -> (Epx, Epx) {
    let has_both: bool = page.nodes[id].kind == Kind::Scroll && Allow::read(res, page, id, PropKey::Allow) == Some(Allow::Both) && holds_lane(res, page, id);
    let thick: Epx = if has_both { res.zoomed(id, SCROLL_BAR_EPX) } else { Epx::ZERO };
    (thick, thick)
}

/// `inner`, a Document's box inside its border and padding, less the room its
/// scroll bars hold: with `goes_sideways`, for lines that do not fold, under
/// its text too.
///
/// Needed the same in the layout and in the Document's lay-out.
pub(crate) fn document_view(page: &Page, res: &Resolved, id: NodeId, inner: RectEpx, goes_sideways: bool) -> RectEpx {
    let lane: Epx = if holds_lane(res, page, id) { res.zoomed(id, SCROLL_BAR_EPX) } else { Epx::ZERO };
    beside_lanes(page, res, id, inner, if goes_sideways { lane } else { Epx::ZERO }, lane)
}

/// `inner` less the room its box `id` holds for its bars: `across` high for
/// the one that goes sideways, `beside` wide for the one that goes down, each
/// at the side its bar is at.
fn beside_lanes(page: &Page, res: &Resolved, id: NodeId, inner: RectEpx, across: Epx, beside: Epx) -> RectEpx {
    let (mut x, mut y): (Epx, Epx) = (inner.x, inner.y);
    if across > Epx::ZERO && crate::scroll_bar::is_at_top(page, res, id) {
        y += across;
    }
    if beside > Epx::ZERO && crate::scroll_bar::is_at_left(page, res, id) {
        x += beside;
    }
    RectEpx { x, y, w: (inner.w - beside).max(Epx::ZERO), h: (inner.h - across).max(Epx::ZERO) }
}

/// How far a Scroll, a List or a Document moves what it holds, left and up: its
/// offset (`Resolved::scroll`) on each axis it pans, zero on the other.
/// Zero for a box of any other kind.
///
/// In a Dock's bar with a box after its tabs, the box of the tabs moves what
/// it holds by the bar's offset, and the bar moves nothing: the box after the
/// tabs stays (`Lay::place_bar_of_tabs`).
///
/// A Document's lines go left by themselves (`DocumentView::sideways`): the
/// nodes written in it stay in view.
fn pan_of(page: &Page, res: &Resolved, id: NodeId) -> PointEpx {
    if !page.nodes[id].kind.is_scroller() {
        let offset = |strip: NodeId| res.scroll.get(strip.index()).copied().unwrap_or(PointEpx::ZERO);
        return crate::dock::strip_scrolling_in(page, id).map_or(PointEpx::ZERO, |strip| PointEpx { x: offset(strip).x, y: Epx::ZERO });
    }
    if crate::dock::bar_end(page, id).is_some() {
        return PointEpx::ZERO;
    }
    let offset: PointEpx = res.scroll.get(id.index()).copied().unwrap_or(PointEpx::ZERO);
    let (pans_x, pans_y): (bool, bool) = scroll_axes_of(page, res, id);
    PointEpx { x: if pans_x && page.nodes[id].kind != Kind::Document { offset.x } else { Epx::ZERO }, y: if pans_y { offset.y } else { Epx::ZERO } }
}

/// The part of the box `scroller` that what it scrolls shows in: all of it, but
/// in a Dock's bar with a box after its tabs the room that box leaves.
///
/// `rects`: the last layout's.
pub(crate) fn viewport_of(page: &Page, rects: &[RectEpx], scroller: NodeId) -> RectEpx {
    let whole: RectEpx = rects[scroller];
    match crate::dock::bar_end(page, scroller).and_then(|_| rows_box(page, scroller)) {
        Some(rows) => RectEpx { x: rects[rows].x, w: rects[rows].w, ..whole },
        None => whole,
    }
}

fn content_free(page: &Page, res: &Resolved, id: NodeId) -> bool {
    let node = &page.nodes[id];
    // The rows of a List with `row_height=` take the room their heights
    // say, whatever is in them.
    if node.kind == Kind::Repeat && res.row_window(id).is_some() {
        return true;
    }
    if matches!(node.kind, Kind::Repeat | Kind::GridRow) {
        return false;
    }
    // A Dock gives each of its groups, rows and columns its room: what a
    // pane holds is never asked.
    if matches!(node.kind, Kind::Dock | Kind::Pane) || (node.parent != NO_NODE && page.docks.iter().any(|dock| [dock.groups, dock.rows, dock.columns, dock.windows].contains(&node.parent))) {
        return true;
    }
    let parent: NodeId = res.placed_parent(page, id);
    if parent != NO_NODE && parent.index() < page.nodes.len() && page.nodes[parent].kind == Kind::GridRow {
        return false;
    }
    let p = res.placement_of(id);
    let (sx, sy) = if node.kind == Kind::Scroll { scroll_axes_of(page, res, id) } else { (false, false) };
    let free_w = matches!(p.width, Len::Exact(_)) || (sx && p.max_width.is_none());
    let free_h = matches!(p.height, Len::Exact(_)) || (sy && p.max_height.is_none());
    free_w && free_h
}

/// Is `id` laid out at all right now? A box that is not placed keeps the
/// zero rect, and placing its children into that zero frame would write
/// rects the full road never writes. Placed = the page root (placed by
/// `place_root` whatever its own visibility word — a page starts
/// `visibility=gone` and is shown by `on:show`; only a CHILD's word
/// keeps it out, through its parent's `visible_children`), or a child
/// that is not `gone` of a placed parent — and, under a `repeat`, a live
/// row (a pool slot not shown is never placed).
fn shown(page: &Page, res: &Resolved, id: NodeId) -> bool {
    let n = page.nodes.len();
    let mut a = id;
    loop {
        if a.index() >= n {
            return false;
        }
        let p = res.placed_parent(page, a);
        if p == NO_NODE || p.index() >= n {
            return true;
        }
        if res.gone(page, a) {
            return false;
        }
        if page.nodes[p].kind == Kind::Repeat && !res.children(page, p).any(|c| c == a) {
            return false;
        }
        a = p;
    }
}

/// The nodes in one list and not the other.
pub(crate) fn sym_diff_nodes(a: &[NodeId], b: &[NodeId], out: &mut Vec<NodeId>) {
    out.extend(a.iter().filter(|x| !b.contains(x)));
    out.extend(b.iter().filter(|x| !a.contains(x)));
}

/// The nodes whose entry differs between two per-node lists (`auto`,
/// `presence`): entry by entry when the lists are the same length (a
/// slider glide moves one slot's fraction per frame — only that slot),
/// every node of both otherwise.
pub(crate) fn diff_pairs<T: PartialEq>(old: &[(NodeId, T)], new: &[(NodeId, T)], out: &mut Vec<NodeId>) {
    if old.len() == new.len() {
        for (a, b) in old.iter().zip(new) {
            if a.0 != b.0 || a.1 != b.1 {
                out.push(a.0);
                out.push(b.0);
            }
        }
    } else {
        out.extend(old.iter().chain(new).map(|(node, _)| *node));
    }
}

/// Do two override lists answer differently for any key `counts`? A
/// lookup takes the LAST entry for a key (`Resolved::override_of`), so
/// only that one counts per key.
fn keys_differ(old: &[(NodeId, Prop)], new: &[(NodeId, Prop)], counts: impl Fn(PropKey) -> bool) -> bool {
    let last = |list: &[(NodeId, Prop)], key: PropKey| list.iter().rev().find(|(_, p)| p.key == key).map(|(_, p)| p.value);
    old.iter().chain(new).any(|(_, p)| counts(p.key) && last(old, p.key) != last(new, p.key))
}

/// Books `node`, whose override values differ between `old` and `new`
/// (`LookCopy::diff` says what `layout_only` and `retexted` mean).
fn mark_differing(node: NodeId, old: &[(NodeId, Prop)], new: &[(NodeId, Prop)], layout_only: bool, out: &mut Vec<NodeId>, retexted: Option<&mut Vec<NodeId>>) {
    if !layout_only {
        out.push(node);
    } else if let Some(list) = retexted {
        if keys_differ(old, new, |key| layout_reads(key) && key != PropKey::Text) {
            out.push(node);
        } else if keys_differ(old, new, |key| key == PropKey::Text) {
            list.push(node);
        }
    } else if keys_differ(old, new, layout_reads) {
        out.push(node);
    }
}

/// The keys a node's DESCENDANTS read off it (`Resolved::inherited`: a
/// Label takes the nearest ancestor's font words). A change on one of
/// these changes the subtree's picture, not only the node's own.
fn inherits(key: PropKey) -> bool {
    matches!(key, PropKey::Font | PropKey::FontSize | PropKey::FontColor | PropKey::FontWeight)
}

/// A table entry two copies of which are the same when their bits are.
///
/// Needed by `follow_table`, which reads a table in blocks: a compare
/// of bits has no branch in it, so a block of entries is compared in a
/// few instructions.
pub(crate) trait SameBits: Copy {
    /// 0 when `self` and `other` hold the same bits.
    fn bits_apart(&self, other: &Self) -> u32;
}

impl SameBits for PointEpx {
    #[inline]
    fn bits_apart(&self, other: &PointEpx) -> u32 {
        (self.x.0.to_bits() ^ other.x.0.to_bits()) | (self.y.0.to_bits() ^ other.y.0.to_bits())
    }
}

impl SameBits for RectEpx {
    #[inline]
    fn bits_apart(&self, other: &RectEpx) -> u32 {
        (self.x.0.to_bits() ^ other.x.0.to_bits()) | (self.y.0.to_bits() ^ other.y.0.to_bits()) | (self.w.0.to_bits() ^ other.w.0.to_bits()) | (self.h.0.to_bits() ^ other.h.0.to_bits())
    }
}

impl SameBits for NodeId {
    #[inline]
    fn bits_apart(&self, other: &NodeId) -> u32 {
        self.index() as u32 ^ other.index() as u32
    }
}

/// Entries `follow_table` compares at a time.
pub(crate) const FOLLOW_BLOCK_ENTRIES: usize = 16;

/// Whether two per-node tables hold the same bits at every entry.
/// Tables of two lengths are not the same.
///
/// Needed where two tables are compared every frame and differ in few
/// frames: read in blocks, a table costs a few instructions per sixteen
/// nodes.
pub(crate) fn same_table<T: SameBits>(a: &[T], b: &[T]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    for (a_block, b_block) in a.chunks(FOLLOW_BLOCK_ENTRIES).zip(b.chunks(FOLLOW_BLOCK_ENTRIES)) {
        let mut apart: u32 = 0;
        for (x, y) in a_block.iter().zip(b_block) {
            apart |= x.bits_apart(y);
        }
        if apart != 0 {
            return false;
        }
    }
    true
}

/// Brings `kept`, a copy of a per-node table, up to `now`, and pushes
/// onto `changed` every node whose entry differed, lowest first.
///
/// Needed where a table has no list of the nodes that changed it (the
/// rects a frame shows, the scroll offsets code writes bare): every
/// node is read, sixteen at a time, and a block that holds no change
/// costs one compare.
///
/// An entry counts as changed when its bits differ: `-0.0` against
/// `0.0` is a change, a value that is not a number against itself is
/// not.
pub(crate) fn follow_table<T: SameBits>(kept: &mut [T], now: &[T], changed: &mut Vec<NodeId>) {
    for (block, (kept_block, now_block)) in kept.chunks_mut(FOLLOW_BLOCK_ENTRIES).zip(now.chunks(FOLLOW_BLOCK_ENTRIES)).enumerate() {
        let mut apart: u32 = 0;
        for (k, v) in kept_block.iter().zip(now_block) {
            apart |= k.bits_apart(v);
        }
        if apart == 0 {
            continue;
        }
        for (at, (k, v)) in kept_block.iter_mut().zip(now_block).enumerate() {
            if k.bits_apart(v) != 0 {
                *k = *v;
                changed.push(NodeId::from_index(block * FOLLOW_BLOCK_ENTRIES + at));
            }
        }
    }
}

/// A kept copy of the look's per-node tables — the placement and the
/// override list with its spans — and the compare that finds which
/// nodes changed since. Needed because the retained roads (layout, draw)
/// re-run only what changed, and comparing the tables themselves is what
/// makes that complete: every value layout and draw read is in here, so
/// nothing a resolve moves can slip by unmarked. The one change a
/// compare cannot see — a string rewritten in place — the runtime
/// reports (`ResolveChanges::rewritten`).
///
/// The compare reads the nodes a resolve names (`ResolveChanges::moved`)
/// and no other: a node the resolve did not touch shows what it showed.
/// A debug build reads every other node too and stops at one that
/// differs.
#[derive(Default)]
pub(crate) struct LookCopy {
    placement: Vec<Placement>,
    overrides: Vec<(NodeId, Prop)>,
    override_span: Vec<(u32, u32)>,
    override_tail: u32,
    /// Scratch for the tail compare: entry indices sorted by node, and
    /// one node's entries from each side.
    old_idx: Vec<u32>,
    new_idx: Vec<u32>,
    old_group: Vec<(NodeId, Prop)>,
    new_group: Vec<(NodeId, Prop)>,
}

impl LookCopy {
    pub(crate) fn take(&mut self, res: &Resolved) {
        self.placement.clone_from(&res.placement);
        self.overrides.clone_from(&res.overrides);
        self.override_span.clone_from(&res.override_span);
        self.override_tail = res.override_tail;
    }

    /// Brings a copy that held the look of the resolve before (or of
    /// this one) up to `res`, writing only what `changes` says may
    /// differ.
    ///
    /// Needed so the copy costs what the frame changed and not the
    /// page's size: `take` copies about 100 bytes a node.
    ///
    /// The code writes, tweens and anim values are written again as a
    /// whole: a resolve makes that part of the list anew.
    pub(crate) fn follow(&mut self, res: &Resolved, changes: &ResolveChanges) {
        for id in &changes.moved {
            if let (Some(kept), Some(now)) = (self.placement.get_mut(id.index()), res.placement.get(id.index())) {
                *kept = *now;
            }
        }
        if changes.has_rewritten_ladder || self.override_tail != res.override_tail {
            self.overrides.clone_from(&res.overrides);
            self.override_span.clone_from(&res.override_span);
        } else {
            self.overrides.truncate(self.override_tail as usize);
            self.overrides.extend_from_slice(&res.overrides[res.override_tail as usize..]);
        }
        self.override_tail = res.override_tail;
        debug_assert!(self.placement == res.placement && self.overrides == res.overrides && self.override_span == res.override_span, "the copy of the look differs from the look at a node the resolve did not name");
    }

    /// Whether the copy is of a page with `n` nodes.
    pub(crate) fn fits(&self, n: usize) -> bool {
        self.placement.len() == n && self.override_span.len() == n
    }

    /// Pushes onto `out` every node whose placement or effective override
    /// values differ between the copy and `res`. `layout_only`: an
    /// override difference counts only on a key layout reads
    /// (`layout_reads`) — a `when held background=` press marks nothing.
    /// `inherited`, when given, takes the nodes whose font words changed
    /// (`inherits`) — their whole subtree reads them. The ladder part is
    /// compared per node (its span); the tail (writes, tweens, anim lanes
    /// — no node order) is compared as a list and, when it differs, per
    /// node with each node's entries in their order: a node's lookups
    /// depend only on its own entries' order, and that order is fixed by
    /// the phases the tail is pushed in. `retexted`, when given with
    /// `layout_only`, takes the nodes where `text` is the one layout key
    /// that changed, and `out` does not get them: the kept layout asks
    /// such a node whether its size held before it places anything.
    ///
    /// `moved` names the nodes to compare (`ResolveChanges::moved`).
    ///
    /// Returns how many nodes it compared.
    pub(crate) fn diff(&mut self, res: &Resolved, moved: &[NodeId], layout_only: bool, out: &mut Vec<NodeId>, mut inherited: Option<&mut Vec<NodeId>>, mut retexted: Option<&mut Vec<NodeId>>) -> u32 {
        let n = self.placement.len().min(res.placement.len());
        let mut compared: u32 = 0;
        // Every node the resolve did not name shows what it showed.
        #[cfg(debug_assertions)]
        for i in 0..n {
            if moved.binary_search(&NodeId::from_index(i)).is_ok() {
                continue;
            }
            let (os, ol) = self.override_span[i];
            let (ns, nl) = res.override_span[i];
            debug_assert!(self.placement[i] == res.placement[i] && self.overrides[os as usize..(os + ol) as usize] == res.overrides[ns as usize..(ns + nl) as usize], "node {i} changed and the resolve did not name it");
        }
        for id in moved {
            let (id, i) = (*id, id.index());
            if i >= n {
                continue;
            }
            compared += 1;
            if self.placement[i] != res.placement[i] {
                out.push(id);
                continue;
            }
            let (os, ol) = self.override_span[i];
            let (ns, nl) = res.override_span[i];
            let old = &self.overrides[os as usize..(os + ol) as usize];
            let new = &res.overrides[ns as usize..(ns + nl) as usize];
            if old != new {
                mark_differing(id, old, new, layout_only, out, retexted.as_deref_mut());
                if let Some(inh) = inherited.as_deref_mut() && keys_differ(old, new, inherits) {
                    inh.push(id);
                }
            }
        }
        let old_tail = &self.overrides[self.override_tail as usize..];
        let new_tail = &res.overrides[res.override_tail as usize..];
        if old_tail == new_tail {
            return compared;
        }
        self.old_idx.clear();
        self.old_idx.extend(0..old_tail.len() as u32);
        self.old_idx.sort_by_key(|i| old_tail[*i as usize].0);
        self.new_idx.clear();
        self.new_idx.extend(0..new_tail.len() as u32);
        self.new_idx.sort_by_key(|i| new_tail[*i as usize].0);
        let (mut a, mut b) = (0usize, 0usize);
        loop {
            let na: Option<NodeId> = self.old_idx.get(a).map(|i| old_tail[*i as usize].0);
            let nb: Option<NodeId> = self.new_idx.get(b).map(|i| new_tail[*i as usize].0);
            let node: NodeId = match (na, nb) {
                (Some(x), Some(y)) => x.min(y),
                (Some(x), None) => x,
                (None, Some(y)) => y,
                (None, None) => break,
            };
            self.old_group.clear();
            while a < self.old_idx.len() && old_tail[self.old_idx[a] as usize].0 == node {
                self.old_group.push(old_tail[self.old_idx[a] as usize]);
                a += 1;
            }
            self.new_group.clear();
            while b < self.new_idx.len() && new_tail[self.new_idx[b] as usize].0 == node {
                self.new_group.push(new_tail[self.new_idx[b] as usize]);
                b += 1;
            }
            if self.old_group != self.new_group {
                mark_differing(node, &self.old_group, &self.new_group, layout_only, out, retexted.as_deref_mut());
                if let Some(inh) = inherited.as_deref_mut() && keys_differ(&self.old_group, &self.new_group, inherits) {
                    inh.push(node);
                }
            }
        }
        compared
    }
}

/// What the last `LayoutCache::run` did — the equivalence pin reads it
/// to prove a change stayed local.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutStats {
    /// The whole page was laid out again.
    pub full: bool,
    /// Measures that ran the long way (`size_at_uncached`); 0 when the
    /// change touched no layout word.
    pub measured: u32,
    /// Boxes whose children were placed again.
    pub roots: u32,
    /// Nodes given a rect again: every node on a full run, the re-placed
    /// subtrees on a partial one.
    pub placed: u32,
    /// Nodes a pan moved: what a Scroll or List holds when its offset
    /// changed. Their kept rects were shown at the new offset, none was
    /// placed or measured.
    pub moved: u32,
    /// Nodes whose words were compared with the copy kept: every node on
    /// a full run, the ones the resolve named on a partial one
    /// (`ResolveChanges::moved`).
    pub compared: u32,
}

/// Every layout run in the process since it started, summed over every
/// page — a full one (`LayoutCache` or a plain `layout`) or a partial one
/// (`LayoutCache::patch` that re-placed something).
///
/// Needed because a host's perf line must say how much layout a frame
/// did across all its pages (a dragged box re-laying a whole page shows
/// as `full` per frame), and each page keeps its own `LayoutCache`.
/// Plain counters, read by subtracting two `layout_totals` calls.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LayoutTotals {
    pub full_runs: u64,
    pub partial_runs: u64,
    pub placed: u64,
    pub measured: u64,
}

static FULL_RUNS: AtomicU64 = AtomicU64::new(0);
static PARTIAL_RUNS: AtomicU64 = AtomicU64::new(0);
static PLACED: AtomicU64 = AtomicU64::new(0);
static MEASURED: AtomicU64 = AtomicU64::new(0);

pub fn layout_totals() -> LayoutTotals {
    LayoutTotals {
        full_runs: FULL_RUNS.load(Ordering::Relaxed),
        partial_runs: PARTIAL_RUNS.load(Ordering::Relaxed),
        placed: PLACED.load(Ordering::Relaxed),
        measured: MEASURED.load(Ordering::Relaxed),
    }
}

fn count_run(full: bool, placed: u32, measured: u32) {
    if full {
        FULL_RUNS.fetch_add(1, Ordering::Relaxed);
    } else {
        PARTIAL_RUNS.fetch_add(1, Ordering::Relaxed);
    }
    PLACED.fetch_add(u64::from(placed), Ordering::Relaxed);
    MEASURED.fetch_add(u64::from(measured), Ordering::Relaxed);
}

/// The retained layout (B36-DES stage 3): the last answer kept between
/// frames — the placed rects, the shown rects, the `written` table and
/// every node's measures — and re-laid only where the look changed.
///
/// Needed because one box moving by its margins (a dragged handle, a
/// brush outline under the finger) must not lay the whole page out again
/// every frame: on the stickers page that was 247 boxes and 291 measures
/// a frame for one handle.
///
/// The rule: a node whose layout words changed (`LookCopy::diff` over
/// the keys `layout_reads`, a visibility fold change, a driver fraction,
/// a rewritten string) dirties itself. A node whose text alone changed
/// is first asked every size question it answered before: when each
/// answer held (a number on a fixed-width label going from "41" to
/// "42"), no rect on the page can have moved and nothing is placed. A
/// measure reads only a node and its children, so only the changed
/// nodes' subtrees and their ancestors up to the box the walk stops at
/// forget their measures; every other box keeps its own. The walk up the
/// PLACED ancestry stops at the first clean box that `content_free` —
/// that box's rect and measures cannot have changed — or at the page
/// root, whose rect is worked out again (it fills the viewport but grows
/// to its content).
/// From there the children are placed again from the rect kept, and the
/// shown rects derived for what was placed. When that box places each
/// child alone (`places_each_child_alone`: a Panel's children overlap)
/// and its own rect held, only the child the change sits under is placed
/// again: its siblings' seats read nothing that changed. A Scroll or
/// List whose offset moved places nothing: what it holds was placed
/// where it stands at offset 0, and the rects shown are worked out
/// again from the kept ones (`Lay::show_under`). The whole
/// page is laid out again on the first run, another viewport or measure
/// (`TextMeasure::identity`), a node-count, seat, repeat-row, theme,
/// locale or inset change, or a resolve the cache did not see
/// (`ResolveChanges::serial`).
pub struct LayoutCache {
    on: bool,
    valid: bool,
    seen_serial: u64,
    viewport: RectEpx,
    identity: u64,
    variant: StrId,
    locale: Option<Arc<Locale>>,
    safe: EdgesEpx,
    shows_ads: bool,
    scroll: Vec<PointEpx>,
    hiding: Vec<NodeId>,
    presence: Vec<(NodeId, bool)>,
    auto: Vec<(NodeId, f32)>,
    windows: WindowsSeen,
    look: LookCopy,
    /// Per node: the rect as placed (`Lay::rects`), `written`, the
    /// measures and `is_placed`. A node's memo holds every size question
    /// the layout that gave the kept rects asked it: the text check in
    /// `patch` leans on that.
    tables: Tables,
    /// Per node: what the Scrolls and Lists above it pan by.
    pans: Vec<PointEpx>,
    /// Per node: the part of its placed rect it reveals (`Lay::reveal`),
    /// kept so a pan reads no word of the look.
    parts: Vec<RectEpx>,
    /// Per node: the rect shown (`Lay::panned` of `parts`) — the answer.
    rects: Vec<RectEpx>,
    // Scratch, kept so a steady frame allocates nothing.
    changed: Vec<NodeId>,
    /// Nodes whose text alone changed.
    retexted: Vec<NodeId>,
    /// What each of those answered before, question by question.
    answers: Vec<(NodeId, Memo)>,
    /// Scrolls and Lists whose offset moved.
    panned: Vec<NodeId>,
    dirty: Vec<bool>,
    restarts: Vec<Restart>,
    stats: LayoutStats,
}

/// One place the retained road lays out from: `node`'s children are
/// placed again from the rect it kept — all of them, or only `child`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Restart {
    node: NodeId,
    /// `NO_NODE` = every child.
    child: NodeId,
}

/// The rows of the Lists with `row_height=`, as the last run placed them.
#[derive(Default)]
struct WindowsSeen {
    windows: Vec<RowWindowLook>,
    rows: Vec<WindowRowLook>,
}

impl WindowsSeen {
    fn take(&mut self, res: &Resolved) {
        self.windows.clone_from(&res.row_windows);
        self.rows.clone_from(&res.window_rows);
    }

    /// Adds to `out` what `res` places another way: each row that lies
    /// elsewhere, and the `repeat` whose rows take another length.
    ///
    /// The rows are the same ones in the same order: other rows are a
    /// change of the tree, and the whole page is laid out for that.
    fn diff(&self, res: &Resolved, out: &mut Vec<NodeId>) {
        for (was, now) in self.windows.iter().zip(&res.row_windows) {
            if (was.heights, was.count) != (now.heights, now.count) {
                out.push(now.repeat);
            }
        }
        for (was, now) in self.rows.iter().zip(&res.window_rows) {
            if was != now {
                out.push(now.node);
            }
        }
    }

    fn fits(&self, res: &Resolved) -> bool {
        self.windows.iter().map(|window| (window.repeat, window.rows)).eq(res.row_windows.iter().map(|window| (window.repeat, window.rows))) && self.rows.iter().map(|row| row.node).eq(res.window_rows.iter().map(|row| row.node))
    }
}

impl Default for LayoutCache {
    fn default() -> LayoutCache {
        LayoutCache {
            on: true,
            valid: false,
            seen_serial: 0,
            viewport: RectEpx::ZERO,
            identity: 0,
            variant: NO_STR,
            locale: None,
            safe: EdgesEpx::ZERO,
            shows_ads: false,
            scroll: Vec::new(),
            hiding: Vec::new(),
            presence: Vec::new(),
            auto: Vec::new(),
            windows: WindowsSeen::default(),
            look: LookCopy::default(),
            tables: Tables::default(),
            pans: Vec::new(),
            parts: Vec::new(),
            rects: Vec::new(),
            changed: Vec::new(),
            retexted: Vec::new(),
            answers: Vec::new(),
            panned: Vec::new(),
            dirty: Vec::new(),
            restarts: Vec::new(),
            stats: LayoutStats::default(),
        }
    }
}

impl LayoutCache {
    /// The room `node` took as a box in a sentence's line at the last
    /// layout (`BoxRoom`); zero for a node that is no such box.
    pub(crate) fn box_room(&self, node: NodeId) -> BoxRoom {
        self.tables.box_room.get(node.index()).copied().unwrap_or_default()
    }

    /// Where the last layout that placed `toolbar`, a `Toolbar
    /// overflow=more`, cuts its row (`Lay::toolbar_cut`); `None` before
    /// one placed it.
    pub(crate) fn toolbar_cut(&self, toolbar: NodeId) -> Option<u32> {
        self.tables.toolbar_cuts.iter().find(|(node, _)| *node == toolbar).map(|(_, cut)| *cut)
    }

    /// Has `ask` lay out the boxes of a Document's templates
    /// (`Lay::place_template`), which no run does.
    ///
    /// Needed between the page's layout and the lay-out of its Documents: a
    /// block of code is as tall as its template's boxes are.
    pub(crate) fn with_templates<R>(&mut self, page: &Page, res: &Resolved, text: &dyn TextMeasure, ask: impl FnOnce(&mut Lay<'_>) -> R) -> R {
        let mut lay: Lay<'_> = Lay::new(page, res, text, std::mem::take(&mut self.tables));
        let answer: R = ask(&mut lay);
        self.tables = lay.into_tables();
        answer
    }

    /// Lays out `node`, which no layout places (`tree::TextPlaced`), and all
    /// in it in `room`, a rectangle on the page, and writes what each shows
    /// into `rects`.
    ///
    /// Needed for the boxes of a Document's templates, whose place is known
    /// after the layout. `code`: the words of the block of code they are for, as
    /// the page has them, and how they show. Call it after this frame's `run`, which makes the
    /// tables as long as the page is.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn place_apart(&mut self, page: &Page, res: &Resolved, text: &dyn TextMeasure, node: NodeId, room: RectEpx, code: Option<(RichId, CodeLook)>, rects: &mut [RectEpx]) {
        let mut lay = Lay::new(page, res, text, std::mem::take(&mut self.tables));
        if let Some((in_page, look)) = code {
            CodeWords::in_look(lay.code_words.get_mut(), in_page, look);
        }
        lay.place_in_no_layout(node, room);
        (self.pans[node.index()], self.parts[node.index()], self.rects[node.index()]) = (PointEpx::ZERO, room, room);
        lay.show_under(node, NO_NODE, true, &mut self.pans, &mut self.parts, &mut self.rects);
        self.tables = lay.into_tables();
        for under in res.tree.all_subtree(node) {
            rects[under.index()] = self.rects[under.index()];
        }
    }

    /// The switch: off = every run is the full road (for the equivalence
    /// pin and for bisecting a layout that differs between the roads).
    pub fn set_on(&mut self, on: bool) {
        self.on = on;
        self.valid = false;
    }

    pub fn stats(&self) -> LayoutStats {
        self.stats
    }

    /// The shown rects for `res` in `viewport` — the same answer `layout`
    /// gives, re-laid only where `res` differs from what the last run
    /// saw. `changes` is the runtime's report for `res`.
    pub fn run(&mut self, page: &Page, res: &Resolved, changes: &ResolveChanges, viewport: RectEpx, text: &dyn TextMeasure) -> &[RectEpx] {
        let n = page.nodes.len();
        let same_locale: bool = match (&self.locale, &res.locale) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        // The resolve after the one this cache compared at: what it
        // says moved, moved since the tables kept here.
        let is_next_resolve: bool = changes.serial == self.seen_serial.wrapping_add(1);
        let seen_resolve: bool = changes.serial == self.seen_serial || is_next_resolve;
        let full: bool = !self.on
            || !self.valid
            || changes.full
            || !seen_resolve
            || !self.look.fits(n)
            || !self.windows.fits(res)
            || res.placement.len() != n
            || res.scroll.len() != n
            || self.scroll.len() != n
            || res.seat.len() != n
            || self.tables.rects.len() != n
            || self.tables.is_placed.len() != n
            || self.pans.len() != n
            || self.parts.len() != n
            || viewport != self.viewport
            || text.identity() != self.identity
            || res.variant != self.variant
            || !same_locale
            || res.safe != self.safe
            || res.shows_ads != self.shows_ads
            || (is_next_resolve && (changes.has_moved_seat || changes.has_changed_rows));
        if full {
            self.full(page, res, changes, viewport, text);
        } else {
            self.patch(page, res, changes, viewport, text);
        }
        &self.rects
    }

    fn full(&mut self, page: &Page, res: &Resolved, changes: &ResolveChanges, viewport: RectEpx, text: &dyn TextMeasure) {
        let n = page.nodes.len();
        let mut tables: Tables = std::mem::take(&mut self.tables);
        tables.rects.clear();
        tables.rects.resize(n, RectEpx::ZERO);
        tables.written.clear();
        tables.written.resize(n, [false; 2]);
        tables.is_placed.clear();
        tables.is_placed.resize(n, false);
        tables.box_room.clear();
        tables.toolbar_cuts.clear();
        tables.memo.resize_with(n, Vec::new);
        for m in &mut tables.memo {
            m.clear();
        }
        let mut lay = Lay::new(page, res, text, tables);
        lay.place_root(viewport);
        lay.show_all(&mut self.pans, &mut self.parts, &mut self.rects);
        self.stats = LayoutStats { full: true, measured: lay.measured.get(), roots: 1, placed: n as u32, moved: 0, compared: n as u32 };
        count_run(true, n as u32, lay.measured.get());
        self.tables = lay.into_tables();
        self.remember(res, changes, viewport, text);
        self.valid = true;
    }

    /// What the next run compares against.
    fn remember(&mut self, res: &Resolved, changes: &ResolveChanges, viewport: RectEpx, text: &dyn TextMeasure) {
        self.seen_serial = changes.serial;
        self.viewport = viewport;
        self.identity = text.identity();
        self.variant = res.variant;
        self.locale.clone_from(&res.locale);
        self.safe = res.safe;
        self.shows_ads = res.shows_ads;
        self.scroll.clone_from(&res.scroll);
        self.hiding.clone_from(&res.hiding);
        self.presence.clone_from(&res.presence);
        self.auto.clone_from(&res.auto);
        self.windows.take(res);
        self.look.take(res);
    }

    /// What the next run compares against, after a run that placed only
    /// a part: the entries the frame changed, and no table as a whole.
    ///
    /// Needed so a frame that moves one box does not copy a page's
    /// tables: `remember` writes about 120 bytes a node.
    ///
    /// The viewport, the measure, the theme, the language and the
    /// insets are the ones kept: `run` takes the full road when one
    /// differs.
    fn remember_part(&mut self, res: &Resolved, changes: &ResolveChanges, panned: &[NodeId]) {
        self.seen_serial = changes.serial;
        for p in panned {
            self.scroll[p.index()] = res.scroll[p.index()];
        }
        debug_assert!(self.scroll.iter().zip(&res.scroll).all(|(kept, now)| kept.bits_apart(now) == 0), "a scroll offset changed on a node the resolve did not name");
        self.hiding.clone_from(&res.hiding);
        self.presence.clone_from(&res.presence);
        self.auto.clone_from(&res.auto);
        self.windows.take(res);
        self.look.follow(res, changes);
    }

    fn patch(&mut self, page: &Page, res: &Resolved, changes: &ResolveChanges, viewport: RectEpx, text: &dyn TextMeasure) {
        let n = page.nodes.len();
        // 1. The nodes whose layout inputs changed. A node whose text
        // alone changed goes on its own list: step 2 asks it whether its
        // size held.
        let mut changed: Vec<NodeId> = std::mem::take(&mut self.changed);
        changed.clear();
        let mut retexted: Vec<NodeId> = std::mem::take(&mut self.retexted);
        retexted.clear();
        let compared: u32 = self.look.diff(res, &changes.moved, true, &mut changed, None, Some(&mut retexted));
        sym_diff_nodes(&self.hiding, &res.hiding, &mut changed);
        diff_pairs(&self.presence, &res.presence, &mut changed);
        diff_pairs(&self.auto, &res.auto, &mut changed);
        self.windows.diff(res, &mut changed);
        if changes.serial == self.seen_serial + 1 {
            retexted.extend_from_slice(&changes.rewritten);
        }
        // The Scrolls and Lists whose offset moved, against the table
        // the last run showed by.
        let mut panned: Vec<NodeId> = std::mem::take(&mut self.panned);
        panned.clear();
        panned.extend(changes.scrolled.iter().copied().filter(|p| p.index() < n && self.scroll[p.index()].bits_apart(&res.scroll[p.index()]) != 0));
        changed.retain(|c| c.index() < n);
        changed.sort();
        changed.dedup();
        retexted.retain(|c| c.index() < n && changed.binary_search(c).is_err());
        retexted.sort();
        retexted.dedup();
        if changed.is_empty() && retexted.is_empty() && panned.is_empty() {
            // Nothing layout reads moved. The copy of the look still
            // follows: a word the layout does not read may have changed,
            // and the next compare trusts the copy at every node the
            // next resolve leaves alone.
            self.stats = LayoutStats { full: false, measured: 0, roots: 0, placed: 0, moved: 0, compared };
            self.remember_part(res, changes, &panned);
            self.changed = changed;
            self.retexted = retexted;
            self.panned = panned;
            return;
        }
        self.tables.memo.resize_with(n, Vec::new);
        let mut lay = Lay::new(page, res, text, std::mem::take(&mut self.tables));
        // 2. A node whose text alone changed answers again every size
        // question it answered for the kept layout. A parent reads a
        // child's text through those answers only, so when each one held
        // the kept rects are what a full layout would give, and the node
        // is not a changed one. A node with no answer kept has nothing
        // to compare with and counts as changed.
        let mut answers: Vec<(NodeId, Memo)> = std::mem::take(&mut self.answers);
        answers.clear();
        for c in &retexted {
            // Its Row reads where its letters stand too, which an answer
            // about its size does not say.
            if res.placement[c.index()].valign == Align::Baseline {
                changed.push(*c);
                continue;
            }
            let from: usize = answers.len();
            answers.extend(lay.memo.get_mut()[c.index()].drain(..).map(|was| (*c, was)));
            if answers.len() == from {
                changed.push(*c);
            }
        }
        for (c, was) in &answers {
            let avail_w: Option<Epx> = if was.avail == u32::MAX { None } else { Some(Epx(f32::from_bits(was.avail))) };
            if lay.size_at_flag(*c, avail_w, was.final_w) != (was.w, was.h) {
                changed.push(*c);
            }
        }
        answers.clear();
        self.answers = answers;
        changed.sort();
        changed.dedup();
        // 3. Each changed node dirties itself and forgets its measures,
        // with its whole subtree (a word it passes down, like a font size,
        // is read by its descendants).
        let mut dirty: Vec<bool> = std::mem::take(&mut self.dirty);
        dirty.clear();
        dirty.resize(n, false);
        for c in &changed {
            dirty[c.index()] = true;
            for d in res.tree.all_subtree(*c) {
                lay.memo.get_mut()[d.index()].clear();
            }
        }
        // 4. The walk up finds the box to re-place from — the first clean
        // `content_free` box, else the page root — and the child of it
        // the change sits under, when that box places each child alone.
        // Every box passed on the way forgets its measures (each one's
        // measure holds the changed node). The box the walk stops at
        // keeps its own unless it is the root: a clean `content_free`
        // box answers the same whatever it holds, and nobody above it
        // read anything that changed.
        let root: NodeId = NodeId::new(0);
        let mut restarts: Vec<Restart> = std::mem::take(&mut self.restarts);
        restarts.clear();
        for c in &changed {
            let mut below: NodeId = *c;
            let mut a: NodeId = res.placed_parent(page, *c);
            loop {
                if a == NO_NODE && below == root {
                    // The root changed itself: all of it again.
                    restarts.push(Restart { node: root, child: NO_NODE });
                    break;
                }
                if a == NO_NODE || a.index() >= n {
                    // Not under the root: nothing to trust.
                    self.tables = lay.into_tables();
                    self.changed = changed;
                    self.retexted = retexted;
                    self.panned = panned;
                    self.dirty = dirty;
                    self.restarts = restarts;
                    self.full(page, res, changes, viewport, text);
                    return;
                }
                let stop: bool = a == root || (!dirty[a.index()] && content_free(page, res, a));
                if stop {
                    if a == root {
                        lay.memo.get_mut()[root.index()].clear();
                    }
                    let alone: bool = !dirty[a.index()] && places_each_child_alone(page.nodes[a].kind) && page.nodes[below].kind != Kind::Repeat;
                    restarts.push(Restart { node: a, child: if alone { below } else { NO_NODE } });
                    break;
                }
                lay.memo.get_mut()[a.index()].clear();
                below = a;
                a = res.placed_parent(page, a);
            }
        }
        // A Label whose text alone changed, its size held, places its
        // children again: a box in its line moves with its words.
        if !page.box_labels.is_empty() {
            for c in &retexted {
                if changed.binary_search(c).is_err() && page.box_labels.contains(c) {
                    restarts.push(Restart { node: *c, child: NO_NODE });
                }
            }
        }
        // 5. The root's own rect, worked out again: it fills the viewport
        // but grows to its content, so a change under it can move it. If
        // it moved, every child of it is placed again.
        if restarts.iter().any(|r| r.node == root) {
            let was: (RectEpx, [bool; 2]) = (lay.rects[root], lay.written[root]);
            let rect: RectEpx = lay.seat(root, viewport, [false, false]);
            if (rect, lay.written[root]) != was {
                for r in restarts.iter_mut().filter(|r| r.node == root) {
                    r.child = NO_NODE;
                }
            }
            // Nothing pans the root.
            self.parts[root.index()] = lay.reveal(root, rect);
            self.rects[root.index()] = self.parts[root.index()];
        }
        // 6. One restart per box and child — a box named for every child
        // drops its single-child ones — and none inside another that
        // places it anyway.
        restarts.sort();
        restarts.dedup();
        let mut i = 0;
        while i < restarts.len() {
            let r: Restart = restarts[i];
            let covered: bool = restarts.iter().any(|q| {
                if q.node == r.node {
                    q.child == NO_NODE && r.child != NO_NODE
                } else {
                    res.placed_is_under(page, r.node, q.node) && (q.child == NO_NODE || res.placed_is_under(page, r.node, q.child))
                }
            });
            if covered {
                restarts.remove(i);
            } else {
                i += 1;
            }
        }
        // 7. Place again from each restart's kept rect and work out the
        // shown rects of what was placed. What is placed again starts from
        // the zero rect (a child gone now keeps the zero rect the full road
        // gives it) — every placed child, the repeat slots not shown too
        // (`PlacedTree::all_subtree`): a slot that left keeps no rect.
        let mut placed: u32 = 0;
        for &Restart { node, child } in &restarts {
            for d in res.tree.all_subtree(if child == NO_NODE { node } else { child }) {
                if d != node {
                    lay.rects[d] = RectEpx::ZERO;
                    lay.is_placed[d.index()] = false;
                }
            }
            if shown(page, res, node) {
                let frame: RectEpx = lay.rects[node];
                if child == NO_NODE {
                    lay.place_children(node, frame);
                } else if !lay.gone(child) {
                    let inner: RectEpx = lay.inner_of(node, frame);
                    // A box in a line sits where its words put it.
                    if !(lay.node(node).kind == Kind::Label && lay.place_line_boxes(node, inner, Some(child))) {
                        lay.place_alone(node, inner, child);
                    }
                }
            }
            placed += lay.show_under(node, child, true, &mut self.pans, &mut self.parts, &mut self.rects);
        }
        // 8. A Scroll or List whose offset moved shows what it holds at
        // the new offset. After step 7, so a pan above a box placed
        // again this run reaches what that box holds too.
        let mut moved: u32 = 0;
        for p in &panned {
            moved += lay.show_under(*p, NO_NODE, false, &mut self.pans, &mut self.parts, &mut self.rects);
        }
        self.stats = LayoutStats { full: false, measured: lay.measured.get(), roots: restarts.len() as u32, placed, moved, compared };
        count_run(false, placed, lay.measured.get());
        self.tables = lay.into_tables();
        self.remember_part(res, changes, &panned);
        self.changed = changed;
        self.retexted = retexted;
        self.panned = panned;
        self.dirty = dirty;
        self.restarts = restarts;
    }
}

/// Visible nodes laid out WHOLLY outside `viewport` that the file did not
/// park there on purpose — the topmost such node of each subtree, so the
/// list stays short. Needed because a layout rule that grows a box can
/// shove its bottom- or right-anchored children past the screen edge while
/// a pixel diff of a dark page barely moves (the toolbar vanished and the
/// parity mean read 0.26 %, user-caught 2026-08-30): the parity run counts
/// these per page and a count that grew is a failure. "On purpose" = the
/// node left through a side it hangs past by a NEGATIVE margin (the
/// fullscreen tile parked at `margin_right=-80`); its subtree is parked
/// with it. Gone/hidden subtrees and a Scroll's content (meant to run past
/// the viewport) never count.
/// A List whose rows sit in a `layout Row` strip — the one form that
/// pans sideways (D128). The strip is the Row child holding the repeat.
/// Whether a scrolling box holds its bar's room beside its content:
/// `bars=always` and `bars=reserve` do, on every way the box scrolls, with
/// nothing to scroll too (GP36). Any other bar lies over the content.
///
/// Needed so a Scroll, a List and a Document read the word the same way.
pub(crate) fn holds_lane(res: &Resolved, page: &Page, id: NodeId) -> bool {
    matches!(Bars::read(res, page, id, PropKey::Bars), Some(Bars::Always | Bars::Reserve))
}

/// How far a Tree's row moves its content in: its `level=` times its
/// Tree's `indent=` (`DEFAULT_TREE_INDENT` when the Tree writes none).
///
/// Needed apart from `Lay::inner_inset`, which every node's measure and
/// placement calls: out of line, a node that is no Tree's row pays one
/// compare for it.
#[inline(never)]
fn tree_row_indent(page: &Page, res: &Resolved, row: NodeId) -> Epx {
    let level: f32 = res.num(page, row, PropKey::Level).unwrap_or(0.0).max(0.0).round();
    if level == 0.0 {
        return Epx::ZERO;
    }
    // The Tree that WROTE the row, by the file's nesting.
    let mut tree: NodeId = page.declared_parent(row);
    while tree != NO_NODE && page.nodes[tree].kind != Kind::Tree {
        tree = page.declared_parent(tree);
    }
    let indent: Epx = (if tree == NO_NODE { None } else { res.length(page, tree, PropKey::Indent) }).unwrap_or_else(|| res.zoomed(row, DEFAULT_TREE_INDENT));
    indent * level
}

fn list_is_row(page: &Page, res: &Resolved, id: NodeId) -> bool {
    rows_box(page, id).is_some_and(|rows| laying_kind(page, res, rows) == Kind::Row)
}

/// The box a List's `layout` block makes (`layout Row { repeat … }`): the
/// List's child that holds its `repeat`.
///
/// A Tabs' block holds its `Tab`s, written out or in a `repeat`, and is
/// the Tabs' one child of such a kind.
///
/// Returns `None` for a List with no `layout` block: its `repeat` is its
/// own child, and its rows stack down.
pub(crate) fn rows_box(page: &Page, list: NodeId) -> Option<NodeId> {
    let is_tabs: bool = page.nodes[list].kind == Kind::Tabs;
    page.children(list).find(|c| matches!(page.nodes[*c].kind, Kind::Row | Kind::Column | Kind::Flow | Kind::Tiles) && (is_tabs || page.children(*c).any(|g| page.nodes[g].kind == Kind::Repeat)))
}

/// The `spacing=` between the rows of `repeat`: of the box that holds it,
/// a List, a Tree or a List's `layout Column`.
pub(crate) fn rows_spacing(page: &Page, res: &Resolved, repeat: NodeId) -> Epx {
    res.length(page, page.declared_parent(repeat), PropKey::Spacing).unwrap_or(Epx::ZERO)
}

/// The kind a box lays out what it holds as: its own, for every box but
/// two. The box a List's `layout` block makes lays out as the List's
/// `layout` word says now, when a `when` or code wrote one
/// (`picker.layout = Column`), and a Toolbar that wraps (`overflow=wrap`)
/// as a Flow.
///
/// Needed so a List turns from a strip into a column with its rows kept:
/// the rows' box stays the node it is, and only how it places them
/// changes.
///
/// Costs a box that is no Row, Column, Flow, Tiles or Toolbar two
/// compares, and one of those outside a List three.
///
/// WARNING: runs for every box of every layout. Keep what only some boxes
/// need in a function of its own (`toolbar_laying_kind`): a property
/// read here (about 270 instructions) stopped it from being inlined, and
/// a list page's first frame counted 41,000 instructions more.
#[inline]
pub(crate) fn laying_kind(page: &Page, res: &Resolved, id: NodeId) -> Kind {
    let node: &Node = &page.nodes[id];
    if node.kind == Kind::Toolbar {
        return toolbar_laying_kind(page, res, id);
    }
    if !matches!(node.kind, Kind::Row | Kind::Column | Kind::Flow | Kind::Tiles) || node.parent == NO_NODE || !page.nodes[node.parent].kind.holds_rows() {
        return node.kind;
    }
    written_rows_kind(page, res, node.parent, id)
}

/// `laying_kind` of a Toolbar: a Flow when it wraps its tools
/// (`overflow=wrap`), else a Toolbar.
#[inline(never)]
fn toolbar_laying_kind(page: &Page, res: &Resolved, id: NodeId) -> Kind {
    if prop::Overflow::read(res, page, id, PropKey::Overflow) == Some(prop::Overflow::Wrap) { Kind::Flow } else { Kind::Toolbar }
}

/// `laying_kind` of a Row, Column, Flow or Tiles that is a List's child.
#[inline(never)]
fn written_rows_kind(page: &Page, res: &Resolved, list: NodeId, id: NodeId) -> Kind {
    if rows_box(page, list) != Some(id) {
        return page.nodes[id].kind;
    }
    Layout::read(res, page, list, PropKey::Layout).map_or(page.nodes[id].kind, Layout::kind)
}

/// The D123 no-height nudge (the addon's runtime `starved` flag): the
/// viewport Lists whose rows got less than one row's room — usually a
/// hug ancestor starved one (a hug parent asks for minimums, and a
/// viewport's minimum is its fixed content only). The fix is the
/// author's: `height=` (a sized box) or `height=hug` (the content
/// shape) — hug lists are content-sized on purpose and never starve.
pub fn starved(page: &Page, f: Frame<'_>, rt: &crate::runtime::Runtime) -> Vec<NodeId> {
    let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
    let mut out = Vec::new();
    for i in 0..page.nodes.len() {
        let id = NodeId::from_index(i);
        if !page.nodes[i].kind.holds_rows() || res.gone(page, id) || res.hidden(page, id) {
            continue;
        }
        let hugged = if list_is_row(page, res, id) { matches!(res.placement[i].width, Len::Hug(_)) } else { matches!(res.placement[i].height, Len::Hug(_)) };
        if hugged {
            continue;
        }
        // Statics' laid heights come off the box; a row's rect keeps its
        // natural stacked height (the content frame never squeezes it),
        // so the first row IS one row's ask.
        let rows = rt.list_rows(page, id);
        let mut fixed: Epx = Epx::ZERO;
        for c in res.children(page, id) {
            let n = &page.nodes[c];
            if matches!(n.kind, Kind::Repeat | Kind::ListItem | Kind::Tab | Kind::TreeItem) || res.gone(page, c) {
                continue;
            }
            fixed += rects[c].h;
        }
        let room = rects[i].h - fixed;
        let ask = rows.first().map(|r| rects[*r].h).unwrap_or(Epx(1.0)).max(Epx(1.0));
        if room + Epx(0.01) < ask {
            out.push(id);
        }
    }
    out
}

/// The nodes laid out fully outside `viewport` on frame `f` (a debug walk).
pub fn offscreen(page: &Page, f: Frame<'_>, viewport: RectEpx) -> Vec<NodeId> {
    let mut out: Vec<NodeId> = Vec::new();
    if !page.nodes.is_empty() {
        offscreen_walk(page, f.look(), f.rects(), viewport, NodeId::new(0), &mut out);
    }
    out
}

fn offscreen_walk(page: &Page, res: &Resolved, rects: &[RectEpx], vp: RectEpx, id: NodeId, out: &mut Vec<NodeId>) {
    if res.gone(page, id) || res.hidden(page, id) {
        return;
    }
    let r = rects[id];
    if r.w > Epx(0.0) && r.h > Epx(0.0) {
        let m = res.placement_of(id).margin;
        let neg = |m: Option<Epx>| m.is_some_and(|v| v < Epx::ZERO);
        let left = r.x + r.w <= vp.x;
        let right = r.x >= vp.x + vp.w;
        let top = r.y + r.h <= vp.y;
        let bottom = r.y >= vp.y + vp.h;
        if left || right || top || bottom {
            let parked = (left && neg(m[0])) || (right && neg(m[2])) || (top && neg(m[1])) || (bottom && neg(m[3]));
            if !parked {
                out.push(id);
            }
            // The subtree follows its topmost box either way.
            return;
        }
    }
    if page.nodes[id].kind == Kind::Scroll {
        return;
    }
    for c in page.children(id) {
        offscreen_walk(page, res, rects, vp, c as NodeId, out);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::compile;
    use crate::runtime::{Runtime, resolve};

    fn lay(src: &str, w: f32, h: f32) -> (Page, Vec<RectEpx>) {
        let c = compile(src, &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let res = resolve(&c.page, &rt);
        let rects = layout(&c.page, &res, RectEpx::new(0.0, 0.0, w, h), &FixedAdvance);
        (c.page, rects)
    }

    fn rect(p: &Page, r: &[RectEpx], name: &str) -> RectEpx {
        r[p.find(name).unwrap().index()]
    }

    /// A page that sends the layout pass down each of its roads: every
    /// container kind, text that wraps and text that is cut, a ratio, a
    /// revealed box, a seat, cells with spans, a picture's window.
    const EVERY_ROAD: &str = "View v {
 Column col spacing=4, border_thickness=1 {
  Label title text=\"Brushes and colors\", wrap=true, font_size=20
  Label cut text=\"cut\", clip_text=end
  Row row { Rectangle a width=20, height=10; gap fill; Button ok text=\"OK\" }
  Flow flow orientation=vertical, height=60 { Rectangle f1 10x10; Rectangle f2 10x10 }
  Tiles tiles cols=3, cells=natural, spacing=2 { Label t1 text=\"one\"; Label t2 text=\"two\", span=2; Label t3 text=\"three\", full_row=true }
  Grid grid cols=[hug, fill], row_height=20 { row { Rectangle g1 col_span=2 }; row { Rectangle g2 row_span=1; Rectangle g3 } }
  Scroll scroll allow=vertical, bars=reserve, height=40 { Column body { Label s1 text=\"x\" } }
  List list height=60, bars=never { empty { Label none text=\"none\" }; repeat rows by $item.id { ListItem { Label r text=$item.title } } }
  Panel part reveal_y=0.5 { Rectangle shape aspect=2, width=30; Rectangle over overlay=true, width=fill, height=fill }
  Image pic source=\"res://p.png\", size=hug, window=[0, 0, 8, 4]
  Row split height=40 { Panel left width=80 { Label l1 text=\"x\" }; Splitter bar thickness=2; Panel right width=fill { Label l2 text=\"y\" } }
  Layers free { seat spot; Check c text=\"c\"; Toggle t; Slider s; Input i; Rectangle hid visibility=gone }
 }
}
";

    /// Every key the layout pass reads off the look is one `layout_reads`
    /// names. Red when a new read is added to the pass and not to the
    /// list: the layout kept between frames would then keep the old
    /// answer when a `when` or a code write changes that key (a mosaic
    /// kept its old cell sizes when `cells=` changed).
    #[test]
    fn every_key_the_layout_reads_is_in_layout_reads() {
        // The keys read while a page is laid out, wrappers in other files
        // included.
        let c = compile(EVERY_ROAD, &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let res = resolve(&c.page, &rt);
        let read: Vec<PropKey> = crate::runtime::keys_read_by(|| {
            layout(&c.page, &res, RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
        });
        let unwatched: Vec<PropKey> = read.iter().copied().filter(|k| !layout_reads(*k)).collect();
        assert!(unwatched.is_empty(), "the layout pass reads {unwatched:?}, which `layout_reads` does not name");
        for key in [PropKey::Cells, PropKey::Cols, PropKey::Span, PropKey::FullRow, PropKey::ColSpan, PropKey::RowSpan, PropKey::RowHeight, PropKey::Spacing, PropKey::Wrap, PropKey::ClipText, PropKey::Text, PropKey::FontSize, PropKey::Font, PropKey::Aspect, PropKey::RevealX, PropKey::RevealY, PropKey::Overlay, PropKey::Orientation, PropKey::Bars, PropKey::Allow, PropKey::BorderThickness, PropKey::Thickness, PropKey::Visibility, PropKey::Window] {
            assert!(read.contains(&key), "the page must send the layout down the road that reads {key:?}");
        }
        // The keys the layout file itself names, for the roads the page
        // above may miss. `FontColor` is named only where the kept draw
        // asks which words a box hands down.
        let source: &str = include_str!("layout.rs");
        let pass: &str = source.split("#[cfg(test)]").next().unwrap_or(source);
        let by_name: Vec<(String, PropKey)> = WORDS.iter().map(|(_, k)| (format!("{k:?}"), *k)).collect();
        for part in pass.split("PropKey::").skip(1) {
            let name: String = part.chars().take_while(|ch| ch.is_ascii_alphanumeric()).collect();
            if name == "FontColor" || name.is_empty() {
                continue;
            }
            let Some((_, key)) = by_name.iter().find(|(n, _)| *n == name) else { continue };
            assert!(layout_reads(*key), "layout.rs names `PropKey::{name}`, which `layout_reads` does not");
        }
    }

    #[test]
    fn view_children_place_freely() {
        let (p, r) = lay("View v {\n Rectangle bg width=fill, height=fill\n Panel toast halign=center, valign=top, margin_top=20, width=200, height=40\n Button fab 44x44, halign=right, valign=bottom, margin=16\n Rectangle strip height=10, margin_bottom=-10\n Panel span margin_left=40, margin_right=40, valign=center, height=100\n}\n", 400.0, 800.0);
        assert_eq!(rect(&p, &r, "bg"), RectEpx::new(0.0, 0.0, 400.0, 800.0));
        assert_eq!(rect(&p, &r, "toast"), RectEpx::new(100.0, 20.0, 200.0, 40.0));
        assert_eq!(rect(&p, &r, "fab"), RectEpx::new(340.0, 740.0, 44.0, 44.0));
        // A negative pin on a hug/exact axis hangs past the parent.
        assert_eq!(rect(&p, &r, "strip"), RectEpx::new(0.0, 800.0, 400.0, 10.0));
        assert_eq!(rect(&p, &r, "span"), RectEpx::new(40.0, 350.0, 320.0, 100.0));
    }

    #[test]
    fn column_slots_spacing_gap_and_weighted_fill() {
        let (p, r) = lay("View v {\n Column col spacing=8 {\n  Label title text=\"Brushes\", font_size=20\n  gap 12\n  Rectangle a height=fill\n  Rectangle b height=fill(2)\n  Button ok halign=center, text=\"OK\", min_width=120\n }\n}\n", 300.0, 500.0);
        let title = rect(&p, &r, "title");
        assert_eq!((title.x, title.y, title.w), (Epx(0.0), Epx(0.0), Epx(300.0)));
        assert_eq!(title.h, Epx(25.0));
        // Used: 25 + 12 + 0 + 0 + ok(6+18.75+6=30.75) + 4 spacings = 32 → 99.75; leftover 400.25 → a 133.42, b 266.83.
        let a = rect(&p, &r, "a");
        let b = rect(&p, &r, "b");
        assert!((a.h * 2.0 - b.h).abs() < Epx(0.01), "{a:?} {b:?}");
        assert!((a.y - Epx(25.0 + 8.0 + 12.0 + 8.0)).abs() < Epx(0.01));
        let ok = rect(&p, &r, "ok");
        assert_eq!(ok.w, Epx(120.0));
        assert_eq!(ok.x, Epx(90.0));
        assert!((ok.bottom() - Epx(500.0)).abs() < Epx(0.01));
    }

    #[test]
    fn row_gap_fill_pushes_to_the_far_edge() {
        let (p, r) = lay("View v {\n Row row height=40 {\n  Label caption text=\"Size\"\n  gap fill\n  Button close text=\"X\"\n }\n}\n", 400.0, 100.0);
        let close = rect(&p, &r, "close");
        assert!((close.right() - Epx(400.0)).abs() < Epx(0.01), "{close:?}");
        let caption = rect(&p, &r, "caption");
        assert_eq!(caption.x, Epx(0.0));
        assert_eq!(caption.h, Epx(40.0));
    }

    #[test]
    fn panel_padding_border_and_layers_minimum() {
        let (p, r) = lay("View v {\n Panel card padding=12, border_thickness=2, halign=left, valign=top, width=hug, height=hug {\n  Layers stack {\n   Rectangle big 100x50\n   Rectangle small 20x20, halign=right, valign=bottom\n  }\n }\n}\n", 400.0, 400.0);
        assert_eq!(rect(&p, &r, "card"), RectEpx::new(0.0, 0.0, 128.0, 78.0));
        assert_eq!(rect(&p, &r, "stack"), RectEpx::new(14.0, 14.0, 100.0, 50.0));
        assert_eq!(rect(&p, &r, "small"), RectEpx::new(94.0, 44.0, 20.0, 20.0));
    }

    #[test]
    fn capped_fill_centers_and_hug_caps_wrap_text() {
        let (p, r) = lay("View v {\n Column catalog width=fill, max_width=380, halign=center { Rectangle x height=10 }\n Label toast text=\"one two three four five six\", font_size=10, wrap=true, width=hug, max_width=fill, halign=center, valign=bottom, margin_left=150, margin_right=150\n}\n", 600.0, 400.0);
        assert_eq!(rect(&p, &r, "catalog"), RectEpx::new(110.0, 0.0, 380.0, 400.0));
        let toast = rect(&p, &r, "toast");
        // 26 chars × 5.5 = 143 unwrapped; frame 600 − 300 = 300 binds nothing → one line.
        assert_eq!(toast.h, Epx(12.5));
        assert!((toast.x - (Epx(600.0) - toast.w) / 2.0).abs() < Epx(0.01));
    }

    /// PR2: fills share what the fixed slots leave — `fill(2)`/`fill(3)`
    /// is 2:5 of the room no matter what the children hold — and a
    /// content-bearing fill still gets an equal share (the app bars).
    #[test]
    fn fills_share_the_room_by_weight_not_by_content() {
        let (p, r) = lay("View v {\n Column col spacing=0 {\n  Panel a height=fill(2) { Rectangle x height=300 }\n  Panel b height=fill(3) { Rectangle y height=10 }\n }\n Row bar valign=bottom, height=50 {\n  Panel back width=fill { Rectangle z 10x10, halign=left }\n  Rectangle mid width=160\n  Panel dots width=fill { Rectangle q 50x10, halign=right }\n }\n}\n", 360.0, 1000.0);
        assert_eq!(rect(&p, &r, "a").h, Epx(400.0));
        assert_eq!(rect(&p, &r, "b").h, Epx(600.0));
        assert_eq!(rect(&p, &r, "back").w, Epx(100.0));
        assert_eq!(rect(&p, &r, "mid").x, Epx(100.0));
        assert_eq!(rect(&p, &r, "dots").w, Epx(100.0));
    }

    /// A parent that asks its children how wide to be: the fill label
    /// answers with its text, so the menu column grows to fit "Music
    /// volume" + slider instead of squeezing the label to a sliver
    /// (test.gogo).
    #[test]
    fn a_parent_asking_its_children_hears_a_fill_childs_content() {
        let (p, r) = lay("View v {
 Column menu halign=center, valign=center, spacing=8 {
  Button b text=\"New Game\", width=220, height=48
  Row row spacing=12 {
   Label vol text=\"Music volume\", font_size=20, width=fill
   Rectangle s width=200, height=20
  }
 }
}
", 720.0, 800.0);
        // "Music volume" = 12 chars × 11 = 132; row = 132 + 12 + 200 = 344.
        assert_eq!(rect(&p, &r, "menu").w, Epx(344.0));
        assert_eq!(rect(&p, &r, "vol").w, Epx(132.0));
        assert_eq!(rect(&p, &r, "s").x, Epx((720.0 - 344.0) / 2.0 + 144.0));
    }

    /// A `repeat` with no items takes no slot and no spacing in a stack.
    #[test]
    fn an_empty_repeat_takes_no_slot() {
        let (p, r) = lay("View v {
 Column c spacing=4, valign=top {
  Label a text=\"Tasks\", font_size=10
  repeat tasks by $item.id { Panel { Label text=$item.title } }
  Label b text=\"Next\", font_size=10
 }
}
", 300.0, 300.0);
        assert_eq!(rect(&p, &r, "b").y, Epx(12.5 + 4.0));
    }

    /// A fill under its `min_` floor takes the floor; the others re-share.
    #[test]
    fn a_fill_under_its_floor_takes_the_floor() {
        let (p, r) = lay("View v {\n Row row height=20 {\n  Rectangle a width=fill, min_width=150\n  Rectangle b width=fill\n  Rectangle c width=fill\n }\n}\n", 300.0, 100.0);
        assert_eq!(rect(&p, &r, "a").w, Epx(150.0));
        assert_eq!(rect(&p, &r, "b").w, Epx(75.0));
        assert_eq!(rect(&p, &r, "c").x, Epx(225.0));
    }

    /// PR1: a wrapping fill-width label bends to what the button leaves
    /// instead of pushing the button off the edge (ad_plate).
    #[test]
    fn a_wrapping_fill_label_leaves_room_for_the_button() {
        let (p, r) = lay("View v {\n Row plate height=50 {\n  Label info text=\"one two three four five six seven eight nine ten eleven twelve\", font_size=10, width=fill, wrap=true\n  Button buy text=\"buy\", width=60\n }\n}\n", 200.0, 100.0);
        assert_eq!(rect(&p, &r, "info").w, Epx(140.0));
        assert_eq!(rect(&p, &r, "buy"), RectEpx::new(140.0, 0.0, 60.0, 50.0));
        assert!(rect(&p, &r, "info").h > Epx(12.5), "wrapped to more than one line");
    }

    /// PR6: a horizontal Scroll whose content is wider holds no room for
    /// its bar, which lies over the content.
    #[test]
    fn a_horizontal_scrolls_bar_takes_no_room() {
        let (p, r) = lay("View v {\n Scroll strip allow=horizontal, height=60, valign=top {\n  Row content { Rectangle a 150x40; Rectangle b 150x40 }\n }\n}\n", 200.0, 300.0);
        assert_eq!(rect(&p, &r, "content").h, Epx(60.0));
        assert_eq!(rect(&p, &r, "content").w, Epx(300.0));
    }

    #[test]
    fn scroll_content_takes_the_viewport_and_scrolls_past() {
        let (p, r) = lay("View v {\n Scroll list height=100 {\n  Column content { Rectangle a height=80; Rectangle b height=80 }\n }\n}\n", 200.0, 300.0);
        assert_eq!(rect(&p, &r, "list"), RectEpx::new(0.0, 0.0, 200.0, 100.0));
        // The scroll bar lies over the content.
        assert_eq!(rect(&p, &r, "content"), RectEpx::new(0.0, 0.0, 200.0, 160.0));
        assert_eq!(rect(&p, &r, "b").y, Epx(80.0));
    }

    #[test]
    fn grid_tracks_and_spans() {
        let (p, r) = lay("View v {\n Grid g cols=[hug, fill, 60], spacing=4, halign=left, valign=top, width=300, height=hug {\n  row { Label lbl text=\"Size\", font_size=10; Rectangle s height=20; Label val text=\"9\", font_size=10 }\n  row height=30 { Rectangle preview col_span=3 }\n }\n}\n", 400.0, 400.0);
        // hug track = "Size" 22 wide; fill = 300 − 22 − 60 − 8 = 210.
        assert_eq!(rect(&p, &r, "lbl").w, Epx(22.0));
        assert_eq!(rect(&p, &r, "s"), RectEpx::new(26.0, 0.0, 210.0, 20.0));
        assert_eq!(rect(&p, &r, "val").x, Epx(240.0));
        let preview = rect(&p, &r, "preview");
        assert_eq!(preview, RectEpx::new(0.0, 24.0, 300.0, 30.0));
        assert_eq!(rect(&p, &r, "g").h, Epx(54.0));
    }

    #[test]
    fn flow_wraps_and_gone_leaves_layout() {
        let (p, r) = lay("View v {\n Flow f spacing=10, halign=left, valign=top, width=100, height=hug {\n  Rectangle a 40x20; Rectangle b 40x20; Rectangle c 40x20, visibility=gone; Rectangle d 40x20\n }\n}\n", 400.0, 400.0);
        assert_eq!(rect(&p, &r, "a"), RectEpx::new(0.0, 0.0, 40.0, 20.0));
        assert_eq!(rect(&p, &r, "b"), RectEpx::new(50.0, 0.0, 40.0, 20.0));
        assert_eq!(rect(&p, &r, "c"), RectEpx::ZERO);
        assert_eq!(rect(&p, &r, "d"), RectEpx::new(0.0, 30.0, 40.0, 20.0));
        assert_eq!(rect(&p, &r, "f").h, Epx(50.0));
    }

    /// Red when a Flow asks how tall a child is without its width: the text then
    /// counts a line for each word.
    #[test]
    fn a_flow_s_child_is_as_tall_as_its_text_at_the_width_it_has() {
        let (p, r) = lay("View v {\n Column width=fill, height=hug, valign=top {\n  Flow f width=fill, spacing=10 {\n   Column a width=120 { Row width=fill { Column width=fill { Label words text=\"aa bb cc dd\", width=fill, wrap=true } } }\n   Rectangle b 120x5\n  }\n  Rectangle under 10x10\n }\n}\n", 400.0, 400.0);
        let words: RectEpx = rect(&p, &r, "words");
        assert_eq!(rect(&p, &r, "b").x, Epx(130.0), "on one line");
        assert_eq!((rect(&p, &r, "f").h, rect(&p, &r, "under").y), (words.h, words.bottom()));
    }

    #[test]
    fn arrangement_pose_resizes_and_restores() {
        let src = "arrangement wide\nwhen wide { bar.width = 300 }\nView v { Panel bar width=100, height=20, halign=left, valign=top }\n";
        let c = compile(src, &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let mut rt = Runtime::new(&c.page);
        let res = resolve(&c.page, &rt);
        let r = layout(&c.page, &res, RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance);
        assert_eq!(rect(&c.page, &r, "bar").w, Epx(100.0));
        rt.go_id(ArrangementId::new(0));
        let res = resolve(&c.page, &rt);
        let r = layout(&c.page, &res, RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance);
        assert_eq!(rect(&c.page, &r, "bar").w, Epx(300.0));
        rt.go_id(crate::runtime::BASE);
        let res = resolve(&c.page, &rt);
        let r = layout(&c.page, &res, RectEpx::new(0.0, 0.0, 400.0, 400.0), &FixedAdvance);
        assert_eq!(rect(&c.page, &r, "bar").w, Epx(100.0));
    }
}
