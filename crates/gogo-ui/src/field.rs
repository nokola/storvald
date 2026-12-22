//! An Input of many lines (`multiline=true`): where the caret stands in
//! its words, and how far they are scrolled.
//!
//! `Input prompt multiline=true, max_height=200, commit_on_enter=true`
//!
//! Its words fold at its width. `height=hug`, the default, makes it as
//! tall as its words, up to its `max_height=`; a field with a height of
//! its own (`height=fill`, a number) keeps it. Words taller than the field
//! scroll inside it, with the mouse's wheel and after the caret.
//!
//! A key or a press asks where its letters are, and only the text engine
//! knows. So each lay-out keeps the place of every letter
//! (`CaretPlaces`), and Up, Down, Home, End, a click and the selection are read
//! from that list: none of them lays the text out again.

use crate::draw::{Draw, TextAlign, push_shown};
use crate::layout::{INPUT_HEIGHT, TextMeasure};
use crate::page::{Color_Straight_Srgb_4xU8_RGBA, KeyId, Kind, NO_KEY, NO_STR, NodeId, Page, PropKey, StrId, Value};
use crate::prop::ClipText;
use crate::runtime::Resolved;
use crate::units::{EdgesEpx, Epx, PointEpx, RectEpx};

/// The room left and right of an Input's words, inside its padding.
pub(crate) const FIELD_SIDE: Epx = Epx(8.0);
/// The least room above and below the words of an Input of many lines.
const FIELD_PAD_LEAST: Epx = Epx(6.0);
/// How wide the caret is.
pub(crate) const CARET_WIDTH: Epx = Epx(1.5);
/// How thick the line is under letters that an input method has not decided on.
pub(crate) const COMPOSED_LINE: Epx = Epx(1.0);
/// How wide a selected line break shows on a line with no letter: this
/// much of the line's height.
pub(crate) const EMPTY_LINE_MARK: f32 = 0.3;

/// A place a caret can stand at in a text of many lines: the line, counted
/// from 0, and how far right of the line's start.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CaretPlace {
    pub line: u32,
    pub x: Epx,
}

/// Where a caret can stand in a text, and how tall its lines are
/// (`TextMeasure::caret_places`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CaretPlaces {
    /// The place before each letter (`char`), and the one after the last:
    /// one more than there are letters, from the first line to the last.
    /// The letter after a line break starts the next line, and so does the
    /// one a folded line goes on with.
    pub places: Vec<CaretPlace>,
    /// How wide each line is, to the end of its last letter.
    pub line_widths: Vec<Epx>,
    /// From one line's top to the next one's.
    pub pitch: Epx,
    /// A line's own height: the pitch less the gap between two lines.
    pub line_height: Epx,
}

impl CaretPlaces {
    /// Empties the lists, keeping their room.
    pub fn clear(&mut self) {
        self.places.clear();
        self.line_widths.clear();
    }

    /// How many lines there are: one at least.
    fn line_count(&self) -> u32 {
        (self.line_widths.len() as u32).max(1)
    }
}

/// Is `node` an Input of many lines, as it looks now?
pub(crate) fn is_multiline(page: &Page, res: &Resolved, node: NodeId) -> bool {
    page.nodes[node].kind == Kind::Input && res.bool(page, node, PropKey::Multiline).unwrap_or(false)
}

/// The room above and below the words of an Input of many lines, whose
/// lines are `line` tall, at `zoom`.
///
/// Needed so a field with one line is as tall as an Input of one line, and
/// its words sit in the same place: a page can turn one into the other.
pub(crate) fn field_pad(line: Epx, zoom: f32) -> Epx {
    ((INPUT_HEIGHT * zoom - line) / 2.0).max(FIELD_PAD_LEAST * zoom)
}

/// The words of the Input `node` as it shows them.
pub(crate) fn shown_text(page: &Page, res: &Resolved, node: NodeId) -> (StrId, KeyId) {
    match res.prop(page, node, PropKey::Text) {
        Some(Value::VText { text, key }) => (text, key),
        _ => (NO_STR, NO_KEY),
    }
}

/// What the last lay-out of one Input of many lines found.
#[derive(Clone, Debug)]
pub(crate) struct FieldView {
    pub(crate) node: NodeId,
    /// The words the rest is of.
    text: String,
    /// How much larger than its file writes it the field shows.
    zoom: f32,
    font_size: Epx,
    font: StrId,
    /// `TextMeasure::identity` at the lay-out.
    identity: u64,
    /// Where the words show, from the field's top left: the width they
    /// fold at, and the height there is for them.
    pub(crate) words: RectEpx,
    laid: CaretPlaces,
    /// How far up the words are moved.
    scroll: Epx,
    /// The furthest they can be moved.
    range: Epx,
    /// The letter the caret stood before at the last lay-out.
    caret: Option<usize>,
    /// Code or the wheel moved the words since the last lay-out.
    is_moved: bool,
}

impl FieldView {
    pub(crate) fn new(node: NodeId) -> FieldView {
        FieldView { node, text: String::new(), zoom: 1.0, font_size: Epx::ZERO, font: NO_STR, identity: 0, words: RectEpx::default(), laid: CaretPlaces::default(), scroll: Epx::ZERO, range: Epx::ZERO, caret: None, is_moved: false }
    }

    /// Reads where the letters of the field are, which is at `rect` now,
    /// and scrolls its words so the caret shows when the caret or the
    /// words changed.
    ///
    /// Needed in the frame road after the layout, which says how wide the
    /// field is, and before the draw. A field nothing changed in costs a
    /// compare of its words.
    ///
    /// Returns whether the field is drawn another way than before.
    pub(crate) fn lay_out(&mut self, page: &Page, res: &Resolved, rect: RectEpx, measure: &dyn TextMeasure) -> bool {
        let node: NodeId = self.node;
        let (text_id, key) = shown_text(page, res, node);
        let text: &str = crate::locale::display(page, res.locale.as_deref(), text_id, key);
        let font_size: Epx = res.text_size(page, node);
        let zoom: f32 = res.zoom_of(node);
        let font: StrId = res.font(page, node).unwrap_or(NO_STR);
        let font_name: Option<&str> = (font != NO_STR).then(|| page.str(font));
        let border: Epx = res.length(page, node, PropKey::BorderThickness).unwrap_or(Epx::ZERO);
        let pad: Epx = field_pad(measure.measure("", font_size, None, font_name).h, zoom);
        let side: Epx = FIELD_SIDE * zoom;
        let inner: RectEpx = RectEpx { x: Epx::ZERO, y: Epx::ZERO, w: rect.w, h: rect.h }.inset(EdgesEpx::from_array(res.placement_of(node).padding.map(|side| side + border))).inset(EdgesEpx { left: side, top: pad, right: side, bottom: pad });
        let words: RectEpx = RectEpx { w: inner.w.max(Epx::ZERO), h: inner.h.max(Epx::ZERO), ..inner };
        let identity: u64 = measure.identity();
        let is_text_new: bool = self.laid.places.is_empty() || self.text != text || self.font_size != font_size || self.font != font || self.identity != identity || self.words.w != words.w;
        if is_text_new {
            self.text.clear();
            self.text.push_str(text);
            (self.font_size, self.font, self.identity) = (font_size, font, identity);
            self.laid.clear();
            measure.caret_places(text, font_size, words.w, font_name, &mut self.laid);
        }
        // The same lines stay in view as the field is zoomed.
        self.scroll *= zoom / self.zoom;
        self.zoom = zoom;
        let is_room_new: bool = self.words != words;
        self.words = words;
        let tall: Epx = self.laid.pitch * (self.laid.line_count() - 1) as f32 + self.laid.line_height;
        // Less than a part of a pixel is the sums' own noise.
        let past: Epx = tall - words.h;
        self.range = if past < Epx(0.5) { Epx::ZERO } else { past };
        let was: Epx = self.scroll;
        let caret: Option<usize> = res.caret.filter(|(field, _)| *field == node).map(|(_, index)| index as usize);
        if caret != self.caret || is_text_new || is_room_new {
            if let Some(index) = caret {
                let top: Epx = self.laid.pitch * self.place(index).line as f32;
                self.scroll = self.scroll.min(top).max(top + self.laid.line_height - words.h);
            }
            self.caret = caret;
        }
        self.scroll = self.scroll.clamp(Epx::ZERO, self.range);
        let is_moved: bool = std::mem::take(&mut self.is_moved);
        is_text_new || is_room_new || is_moved || self.scroll != was
    }

    /// Moves the words up by `by`, down for a `by` below 0, as far as they
    /// go. A field that shows all its words moves nothing.
    ///
    /// Returns whether the field's words are taller than it: whether a turn
    /// of the wheel over it is the field's.
    pub(crate) fn scroll_by(&mut self, by: Epx) -> bool {
        let to: Epx = (self.scroll + by).clamp(Epx::ZERO, self.range);
        self.is_moved |= to != self.scroll;
        self.scroll = to;
        self.range > Epx::ZERO
    }

    /// The place before letter `index`; the last one for a letter past the
    /// end.
    fn place(&self, index: usize) -> CaretPlace {
        self.laid.places.get(index).or(self.laid.places.last()).copied().unwrap_or(CaretPlace { line: 0, x: Epx::ZERO })
    }

    /// Where the words start, from the field's top left: above its top when
    /// they are scrolled.
    pub(crate) fn origin(&self) -> PointEpx {
        PointEpx { x: self.words.x, y: self.words.y - self.scroll }
    }

    /// How tall all the words are.
    pub(crate) fn words_height(&self) -> Epx {
        self.words.h + self.range
    }

    /// The caret before letter `index`, from the field's top left. Spaces
    /// at a line's end go on past where it folds; the caret stays inside.
    pub(crate) fn caret_rect(&self, index: usize) -> RectEpx {
        let place: CaretPlace = self.place(index);
        let origin: PointEpx = self.origin();
        RectEpx { x: origin.x + place.x.min(self.words.w), y: origin.y + self.laid.pitch * place.line as f32, w: CARET_WIDTH * self.zoom, h: self.laid.line_height }
    }

    /// The letter a press at `at`, from the field's top left, puts the
    /// caret before: the nearer side of the letter there, the line's end
    /// right of its last letter.
    pub(crate) fn index_at(&self, at: PointEpx) -> usize {
        let origin: PointEpx = self.origin();
        let line: u32 = if self.laid.pitch > Epx::ZERO { (((at.y - origin.y) / self.laid.pitch).max(0.0) as u32).min(self.laid.line_count() - 1) } else { 0 };
        nearest_on_line(&self.laid.places, line, at.x - origin.x)
    }

    /// Calls `each` with the rectangles the letters `lo..hi` cover, one for
    /// each line they are on, from the field's top left.
    pub(crate) fn marks(&self, lo: usize, hi: usize, mut each: impl FnMut(RectEpx)) {
        let origin: PointEpx = self.origin();
        let (from, to): (CaretPlace, CaretPlace) = (self.place(lo), self.place(hi));
        for line in from.line..=to.line {
            let start: Epx = if line == from.line { from.x } else { Epx::ZERO };
            let width: Epx = self.laid.line_widths.get(line as usize).copied().unwrap_or(Epx::ZERO);
            let end: Epx = if line == to.line { to.x } else { width.max(start + self.laid.line_height * EMPTY_LINE_MARK) };
            if end != start {
                each(RectEpx { x: origin.x + start.min(end), y: origin.y + self.laid.pitch * line as f32, w: (end - start).abs(), h: self.laid.pitch });
            }
        }
    }

    /// How many whole lines show: what Page Up and Page Down move by.
    fn lines_shown(&self) -> u32 {
        if self.laid.pitch > Epx::ZERO { ((self.words.h / self.laid.pitch) as u32).max(1) } else { 1 }
    }
}

/// The places of `line`, as indexes into `places`.
fn places_on_line(places: &[CaretPlace], line: u32) -> std::ops::Range<usize> {
    places.partition_point(|place| place.line < line)..places.partition_point(|place| place.line <= line)
}

/// The place on `line` nearest to `x`.
fn nearest_on_line(places: &[CaretPlace], line: u32, x: Epx) -> usize {
    let on_line: std::ops::Range<usize> = places_on_line(places, line);
    let first: usize = on_line.start;
    places[on_line].iter().enumerate().min_by(|(_, a), (_, b)| (a.x - x).abs().0.total_cmp(&(b.x - x).abs().0)).map_or(first, |(at, _)| first + at)
}

/// A key that moves the caret of a field of many lines between its lines.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineMove {
    Up,
    Down,
    PageUp,
    PageDown,
    LineStart,
    LineEnd,
    TextStart,
    TextEnd,
}

/// Where `how` moves a caret that stands before letter `caret` of `text`,
/// in the field `view` shows. `goal`: how far right Up and Down aim, kept
/// from one to the next, so a caret that passes a short line comes back to
/// where it was; written by the first of them, and cleared by the caller on
/// any other key.
///
/// The lines are the ones the last frame laid out. Letters typed since then
/// (two keys in one frame) have no places yet: the lines are then the ones
/// the text's own line breaks make, until the next frame.
///
/// Returns `None` when there is no line that way: the caret is on the first
/// line and goes up, or on the last one and goes down.
pub(crate) fn moved_caret(view: &FieldView, text: &str, caret: usize, how: LineMove, goal: &mut Option<Epx>) -> Option<usize> {
    let own: Vec<CaretPlace>;
    let len: usize = text.chars().count();
    let places: &[CaretPlace] = if view.laid.places.len() == len + 1 && view.text == text {
        &view.laid.places
    } else {
        own = places_by_breaks(text);
        // The goal was in the other places' lengths.
        *goal = None;
        &own
    };
    let at: CaretPlace = places[caret.min(len)];
    let last: u32 = places[len].line;
    let lines: u32 = match how {
        LineMove::TextStart => return Some(0),
        LineMove::TextEnd => return Some(len),
        LineMove::LineStart => return Some(places_on_line(places, at.line).start),
        LineMove::LineEnd => return Some(places_on_line(places, at.line).end.saturating_sub(1)),
        LineMove::Up | LineMove::Down => 1,
        LineMove::PageUp | LineMove::PageDown => view.lines_shown(),
    };
    let line: u32 = if matches!(how, LineMove::Up | LineMove::PageUp) { at.line.saturating_sub(lines) } else { (at.line + lines).min(last) };
    if line == at.line {
        return None;
    }
    let x: Epx = *goal.get_or_insert(at.x);
    Some(nearest_on_line(places, line, x))
}

/// The places of `text` by its line breaks alone, each letter as wide as
/// the next.
fn places_by_breaks(text: &str) -> Vec<CaretPlace> {
    let mut places: Vec<CaretPlace> = Vec::with_capacity(text.len() + 1);
    let mut at: CaretPlace = CaretPlace { line: 0, x: Epx::ZERO };
    places.push(at);
    for letter in text.chars() {
        at = if letter == '\n' { CaretPlace { line: at.line + 1, x: Epx::ZERO } } else { CaretPlace { x: at.x + Epx(1.0), ..at } };
        places.push(at);
    }
    places
}

/// What the last lay-out found of the Input `node`; `None` when it is an
/// Input of one line, or was not laid out yet.
pub(crate) fn view_of(page: &Page, node: NodeId) -> Option<&FieldView> {
    page.fields.iter().find(|view| view.node == node)
}

/// Adds the draws of the words of the field `view`, which is at `rect`:
/// the selection, the words or the placeholder, the caret, all cut to the
/// field, and a finger's selection handles, which hang under the words.
///
/// `ink`: the words' color. `selection`: the one under selected words.
pub(crate) fn push_draws(page: &Page, res: &Resolved, view: &FieldView, rect: RectEpx, ink: Color_Straight_Srgb_4xU8_RGBA, selection: Color_Straight_Srgb_4xU8_RGBA, out: &mut Vec<Draw>) {
    let node: NodeId = view.node;
    let no_border: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT;
    let on_page = |part: RectEpx| RectEpx { x: rect.x + part.x, y: rect.y + part.y, ..part };
    let selected: Option<(usize, usize)> = res.selection.filter(|(field, _, _)| *field == node).map(|(_, lo, hi)| (lo as usize, hi as usize));
    out.push(Draw::ClipPush(rect));
    if let Some((lo, hi)) = selected {
        view.marks(lo, hi, |mark| push_shown(out, Draw::Quad { rect: on_page(mark), color: selection, corner: Epx::ZERO, border: Epx::ZERO, border_color: no_border }));
    }
    let origin: PointEpx = view.origin();
    let words: RectEpx = on_page(RectEpx { x: origin.x, y: origin.y, w: view.words.w, h: view.words_height() });
    let (mut text, mut key) = shown_text(page, res, node);
    let mut color: Color_Straight_Srgb_4xU8_RGBA = ink;
    // `placeholder_text=` at half the ink's strength, as in an Input of
    // one line.
    if view.text.is_empty()
        && let Some(Value::VText { text: placeholder, key: placeholder_key }) = res.prop(page, node, PropKey::PlaceholderText)
    {
        (text, key) = (placeholder, placeholder_key);
        color.0[3] = (f32::from(color.0[3]) * 0.5) as u8;
    }
    push_shown(out, Draw::Text { rect: words, text, key, font_size: view.font_size, color, halign: TextAlign::Start, valign: TextAlign::Start, wrap: true, font: view.font, clip: ClipText::NoClip });
    if let Some((_, index)) = res.caret.filter(|(field, _)| *field == node) {
        // Under the letters being composed, as in a Document.
        if let Some((_, lo, hi)) = res.composed.filter(|(field, _, _)| *field == node) {
            let line: Epx = COMPOSED_LINE * view.zoom;
            view.marks(lo as usize, hi as usize, |mark| push_shown(out, Draw::Quad { rect: on_page(RectEpx { y: mark.bottom() - line, h: line, ..mark }), color: ink, corner: Epx::ZERO, border: Epx::ZERO, border_color: no_border }));
        }
        push_shown(out, Draw::Quad { rect: on_page(view.caret_rect(index as usize)), color: ink, corner: Epx::ZERO, border: Epx::ZERO, border_color: no_border });
    }
    out.push(Draw::ClipPop);
    if let Some((lo, hi)) = selected.filter(|_| res.sel_handles) {
        // The highlight's color made solid: a faint wash works under
        // letters, not as a dot to grab.
        let mut handle: Color_Straight_Srgb_4xU8_RGBA = selection;
        handle.0[3] = 0xFF;
        for index in [lo, hi] {
            let at: RectEpx = on_page(view.caret_rect(index));
            // The handle of a letter scrolled out of view goes with it.
            if at.bottom() > rect.y && at.y < rect.bottom() {
                push_shown(out, Draw::Circle { rect: crate::input::sel_handle_rect(at.bottom(), at.x, crate::input::SEL_HANDLE_EPX), color: handle, border: Epx::ZERO, border_color: no_border });
            }
        }
    }
}

/// `TextMeasure::caret_places` of a measure that only knows how wide a
/// letter is (`width_of`): a line ends at a line break, and before a word
/// that would go past `width`.
pub(crate) fn places_by_letters(text: &str, width: Epx, out: &mut CaretPlaces, width_of: impl Fn(&str) -> Epx) {
    let mut at: CaretPlace = CaretPlace { line: 0, x: Epx::ZERO };
    // Where the word the letters are in starts.
    let mut word: usize = 0;
    let mut letters: [u8; 4] = [0; 4];
    for letter in text.chars() {
        if letter == '\n' {
            out.places.push(at);
            out.line_widths.push(at.x);
            at = CaretPlace { line: at.line + 1, x: Epx::ZERO };
            word = out.places.len();
            continue;
        }
        let wide: Epx = width_of(letter.encode_utf8(&mut letters));
        let word_x: Epx = out.places.get(word).map_or(at.x, |place| place.x);
        if letter != ' ' && at.x + wide > width && word_x > Epx::ZERO {
            // The word goes to the next line whole.
            out.line_widths.push(word_x);
            at = CaretPlace { line: at.line + 1, x: at.x - word_x };
            for place in &mut out.places[word..] {
                *place = CaretPlace { line: at.line, x: place.x - word_x };
            }
        }
        out.places.push(at);
        at.x += wide;
        if letter == ' ' {
            word = out.places.len();
        }
    }
    out.places.push(at);
    out.line_widths.push(at.x);
}
