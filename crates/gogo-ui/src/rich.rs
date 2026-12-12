//! A rich text: one string and the runs of looks it is drawn in, for a
//! Label whose words are not all in one font, size or color
//! (docs/todo-richtext.md, RT2).
//!
//! Needed as one string and a list of runs, not a tree of parts: two
//! arrays with no pointers, which a text engine lays out as they are
//! (`parley` takes a table of styles and runs over a text), and which
//! code fills again without allocating.
//!
//! A rich text carries its own table of looks, so it stands alone: code
//! and a test make one with no page and no style. `RichText` owns its
//! parts; `RichStr` borrows them, as `&str` beside `String`.

use std::ops::Range;

use crate::font_style::FontKey;
use crate::page::{Color_Straight_Srgb_4xU8_RGBA, NodeId, RichId};
use crate::units::{Epx, SizeEpx};

/// How the letters of a run of a rich text are drawn.
///
/// `None` and `false` are the label's own: a look with no font draws in
/// the label's font, and bold adds to a label's font that is bold
/// already. So `TextLook::PLAIN` is the label's look itself.
///
/// A font and a size change where letters sit: a text whose looks change
/// them is laid out again. The rest only paints: a color, an underline,
/// a background, bold and italic (the text engine's bold and italic are
/// drawn, not laid out), so a hover that recolors a link lays out
/// nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLook {
    /// A face a text engine handed out (`FontKey`); its style ending
    /// (`#bold`) counts as `is_bold` and `is_italic` do.
    pub font: Option<FontKey>,
    pub font_size: Option<Epx>,
    pub is_bold: bool,
    pub is_italic: bool,
    pub color: Option<Color_Straight_Srgb_4xU8_RGBA>,
    pub is_underlined: bool,
    /// Filled behind the run's letters, from its font's top to its
    /// bottom, on every line the run is on.
    pub background: Option<Color_Straight_Srgb_4xU8_RGBA>,
    /// The `Run` a press on these letters presses: a sentence's
    /// `[words](name)` whose `Run` has `on:activate=` or `url=`.
    ///
    /// Needed in the look so two links of the same color are two places:
    /// each has a look of its own. It neither lays out nor paints.
    pub tap: Option<NodeId>,
}

impl TextLook {
    /// The label's own look: nothing of its own.
    pub const PLAIN: TextLook = TextLook { font: None, font_size: None, is_bold: false, is_italic: false, color: None, is_underlined: false, background: None, tap: None };

    /// Whether the look moves letters: a font or a size of its own.
    pub fn is_laid_out(&self) -> bool {
        self.font.is_some() || self.font_size.is_some()
    }

    /// The color the look paints its letters and its underline in, in a
    /// label of color `label`: its own, else the label's.
    ///
    /// Its own is faded by the label's alpha, so a label that fades out
    /// (a node's opacity, a page's slide) takes its looks along.
    pub fn color_in(&self, label: Color_Straight_Srgb_4xU8_RGBA) -> Color_Straight_Srgb_4xU8_RGBA {
        self.color.map_or(label, |own| faded(own, label))
    }

    /// The look's background in a label of color `label`, faded as
    /// `color_in` fades; `None` when it has none.
    pub fn background_in(&self, label: Color_Straight_Srgb_4xU8_RGBA) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        self.background.map(|own| faded(own, label))
    }
}

/// `own` with its alpha times `label`'s.
fn faded(own: Color_Straight_Srgb_4xU8_RGBA, label: Color_Straight_Srgb_4xU8_RGBA) -> Color_Straight_Srgb_4xU8_RGBA {
    let alpha: u32 = (u32::from(own.0[3]) * u32::from(label.0[3]) + 127) / 255;
    Color_Straight_Srgb_4xU8_RGBA([own.0[0], own.0[1], own.0[2], alpha as u8])
}

/// A look's place in its rich text's table of looks (`RichStr::looks`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LookId(u16);

impl LookId {
    /// The first look of a table. A text engine hands it out for the
    /// letters of a plain text.
    pub const FIRST: LookId = LookId(0);

    pub const fn new(index: u16) -> LookId {
        LookId(index)
    }

    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

/// The next `len` bytes of a rich text, drawn in the look `look`.
///
/// 8 bytes, so a paragraph of a hundred runs is 800 bytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextRun {
    pub len: u32,
    pub look: LookId,
}

/// A box in a line: a node laid into a rich text's line as one letter
/// that never breaks, U+FFFC in the text. A sentence's `{name}` makes
/// one for the Label's child `name` (docs/todo-richtext.md, RT4).
///
/// Needed in the rich text so the text engine lays the box out with the
/// words around it, and a translation moves it with them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LineBox {
    /// The byte its U+FFFC sits at in the text.
    pub at: u32,
    /// The node drawn in the box: a child of the Label.
    pub node: NodeId,
    /// Its room in the line, its margins in it. A page's rich text keeps
    /// zero here: the layout fills a copy in before it measures
    /// (`RichStr::with_boxes`).
    pub size: SizeEpx,
    /// Its middle at the middle of the small letters (`valign=center`);
    /// else its bottom on the line's baseline.
    pub is_centered: bool,
}

/// The letter a box stands for in a rich text's letters.
pub const LINE_BOX_LETTER: &str = "\u{FFFC}";

/// No rich text: a node that owns none (`Runtime::set_rich`).
pub(crate) const NO_RICH: RichId = RichId::new(u32::MAX);

/// A rich text borrowed: its text, its runs and its looks, checked to fit
/// together (`RichStr::new`).
///
/// Needed beside `RichText` so code hands over a rich text it keeps in
/// its own buffers, and a test or a build hands over static data, with no
/// copy.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RichStr<'a> {
    text: &'a str,
    runs: &'a [TextRun],
    looks: &'a [TextLook],
    boxes: &'a [LineBox],
}

impl<'a> RichStr<'a> {
    /// `text` drawn in `runs`, each run's look a place in `looks`.
    ///
    /// Needed checked, because a text engine cuts the text where a run
    /// ends: a cut inside a letter would stop the program there, far from
    /// the mistake.
    ///
    /// Returns `None` when the runs do not cover the text exactly, a run
    /// ends inside a letter, a run is empty, or a run's look is not in
    /// `looks`.
    pub fn new(text: &'a str, runs: &'a [TextRun], looks: &'a [TextLook]) -> Option<RichStr<'a>> {
        let mut end: usize = 0;
        for run in runs {
            if run.len == 0 || run.look.index() >= looks.len() {
                return None;
            }
            end += run.len as usize;
            if !text.is_char_boundary(end) {
                return None;
            }
        }
        (end == text.len()).then_some(RichStr { text, runs, looks, boxes: &[] })
    }

    /// This rich text with `boxes` in its lines: the same boxes, sizes
    /// filled in.
    ///
    /// Needed by a layout, which knows a box's size only once it measured
    /// the box's node, and hands the text engine the text with it.
    ///
    /// WARNING: stops the program when a box does not sit on a U+FFFC of
    /// the text.
    pub fn with_boxes(self, boxes: &'a [LineBox]) -> RichStr<'a> {
        for line_box in boxes {
            assert!(self.text.get(line_box.at as usize..).is_some_and(|rest| rest.starts_with(LINE_BOX_LETTER)), "a box in a line sits on a U+FFFC of its text");
        }
        RichStr { boxes, ..self }
    }

    /// The letters, with no look: what a screen reader reads and a copy
    /// takes as plain text.
    pub fn text(self) -> &'a str {
        self.text
    }

    pub fn runs(self) -> &'a [TextRun] {
        self.runs
    }

    pub fn looks(self) -> &'a [TextLook] {
        self.looks
    }

    /// The boxes in its lines, in the order of their letters.
    pub fn boxes(self) -> &'a [LineBox] {
        self.boxes
    }

    /// The look `id` names.
    ///
    /// WARNING: stops the program for an id of another rich text that is
    /// past this one's looks.
    pub fn look(self, id: LookId) -> &'a TextLook {
        &self.looks[id.index()]
    }

    /// Each run's bytes in the text, with its look, in order.
    pub fn spans(self) -> impl Iterator<Item = (Range<usize>, LookId)> + 'a {
        let mut start: usize = 0;
        self.runs.iter().map(move |run| {
            let bytes: Range<usize> = start..start + run.len as usize;
            start = bytes.end;
            (bytes, run.look)
        })
    }

    /// Whether any look moves letters (`TextLook::is_laid_out`).
    pub fn has_laid_out_looks(self) -> bool {
        self.looks.iter().any(TextLook::is_laid_out)
    }
}

/// A rich text that owns its parts: code fills one a piece at a time.
///
/// ```
/// use gogo_ui::rich::{RichText, TextLook};
/// let bold: TextLook = TextLook { is_bold: true, ..TextLook::PLAIN };
/// let mut text: RichText = RichText::new();
/// text.push("Saved to ");
/// text.push_with("notes.md", &bold);
/// assert_eq!(text.as_rich_str().text(), "Saved to notes.md");
/// assert_eq!(text.as_rich_str().runs().len(), 2);
/// ```
///
/// `clear` keeps what the parts allocated: a text filled again with as
/// many letters, runs and looks allocates nothing.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct RichText {
    text: String,
    runs: Vec<TextRun>,
    looks: Vec<TextLook>,
    boxes: Vec<LineBox>,
}

impl RichText {
    pub fn new() -> RichText {
        RichText::default()
    }

    /// Empties the text, its runs and its looks, keeping their room.
    pub fn clear(&mut self) {
        self.text.clear();
        self.runs.clear();
        self.looks.clear();
        self.boxes.clear();
    }

    /// Adds `text` in the label's own look (`TextLook::PLAIN`).
    pub fn push(&mut self, text: &str) {
        self.push_with(text, &TextLook::PLAIN);
    }

    /// Adds `text` in `look`. A look equal to one the text has is that
    /// one; text in the look of the last run makes that run longer.
    ///
    /// WARNING: stops the program past 65,536 looks or 4 GB of text.
    pub fn push_with(&mut self, text: &str, look: &TextLook) {
        if text.is_empty() {
            return;
        }
        let id: LookId = self.look_id(look);
        self.push_run(text, id);
    }

    /// Its boxes, to fill in the room the layout gave each
    /// (`Runtime::frame_retained`).
    pub(crate) fn boxes_mut(&mut self) -> &mut [LineBox] {
        &mut self.boxes
    }

    /// Adds a box for `node` in `look`: one letter in the line, as wide
    /// and as tall as the layout measures `node`.
    pub(crate) fn push_box(&mut self, node: NodeId, look: &TextLook) {
        let at: u32 = u32::try_from(self.text.len()).expect("a text of 4 GB or less");
        self.push_with(LINE_BOX_LETTER, look);
        self.boxes.push(LineBox { at, node, size: SizeEpx::ZERO, is_centered: false });
    }

    /// Adds `text` to the last run, in its look; to an empty rich text, in
    /// the label's own look.
    ///
    /// Needed for a reply that arrives word by word: its words keep the
    /// look the last piece had, with no look named again.
    pub fn append(&mut self, text: &str) {
        match self.runs.last() {
            Some(last) => {
                if !text.is_empty() {
                    let look: LookId = last.look;
                    self.push_run(text, look);
                }
            }
            None => self.push(text),
        }
    }

    /// Makes this rich text a copy of `from`, in the room it has.
    pub fn copy_from(&mut self, from: RichStr<'_>) {
        self.text.clear();
        self.text.push_str(from.text);
        self.runs.clear();
        self.runs.extend_from_slice(from.runs);
        // A look's font is a shared key: a clone allocates nothing.
        self.looks.clear();
        self.looks.extend(from.looks.iter().cloned());
        self.boxes.clear();
        self.boxes.extend_from_slice(from.boxes);
    }

    pub fn as_rich_str(&self) -> RichStr<'_> {
        RichStr { text: &self.text, runs: &self.runs, looks: &self.looks, boxes: &self.boxes }
    }

    /// The letters, with no look.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// `look`'s place in the table, added at its end when the table has
    /// no equal look.
    fn look_id(&mut self, look: &TextLook) -> LookId {
        if let Some(place) = self.looks.iter().position(|kept| kept == look) {
            return LookId(place as u16);
        }
        assert!(self.looks.len() <= u16::MAX as usize, "a rich text has at most 65,536 looks");
        self.looks.push(look.clone());
        LookId((self.looks.len() - 1) as u16)
    }

    fn push_run(&mut self, text: &str, look: LookId) {
        let len: u32 = u32::try_from(text.len()).expect("a run of 4 GB or less");
        match self.runs.last_mut() {
            Some(last) if last.look == look => last.len = last.len.checked_add(len).expect("a run of 4 GB or less"),
            _ => self.runs.push(TextRun { len, look }),
        }
        self.text.push_str(text);
    }
}

impl From<RichStr<'_>> for RichText {
    fn from(rich: RichStr<'_>) -> RichText {
        let mut text: RichText = RichText::new();
        text.copy_from(rich);
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Text in the look of the run before makes that run longer, and an
    /// equal look is the same place in the table.
    #[test]
    fn a_look_is_kept_once_and_a_run_grows_with_its_look() {
        let bold: TextLook = TextLook { is_bold: true, ..TextLook::PLAIN };
        let mut text: RichText = RichText::new();
        text.push("a");
        text.push("b");
        text.push_with("c", &bold);
        text.push("d");
        text.push_with("", &bold);
        text.push_with("e", &bold.clone());
        let rich: RichStr<'_> = text.as_rich_str();
        assert_eq!(rich.text(), "abcde");
        assert_eq!(rich.looks(), &[TextLook::PLAIN, bold]);
        assert_eq!(rich.runs(), &[TextRun { len: 2, look: LookId(0) }, TextRun { len: 1, look: LookId(1) }, TextRun { len: 1, look: LookId(0) }, TextRun { len: 1, look: LookId(1) }]);
        let spans: Vec<(Range<usize>, LookId)> = rich.spans().collect();
        assert_eq!(spans, vec![(0..2, LookId(0)), (2..3, LookId(1)), (3..4, LookId(0)), (4..5, LookId(1))]);
    }

    /// A borrowed rich text is checked: its runs cover the text, end on a
    /// letter's edge, and name looks it has.
    #[test]
    fn a_borrowed_rich_text_is_checked() {
        let looks: [TextLook; 1] = [TextLook::PLAIN];
        let run = |len: u32| TextRun { len, look: LookId(0) };
        // "héllo" is 6 bytes: "é" is bytes 1 and 2.
        assert!(RichStr::new("héllo", &[run(3), run(3)], &looks).is_some());
        assert!(RichStr::new("", &[], &looks).is_some());
        assert!(RichStr::new("héllo", &[run(3)], &looks).is_none(), "the runs stop short of the text's end");
        assert!(RichStr::new("héllo", &[run(3), run(4)], &looks).is_none(), "the runs go past the text's end");
        assert!(RichStr::new("héllo", &[run(2), run(4)], &looks).is_none(), "a run ends inside é");
        assert!(RichStr::new("héllo", &[run(0), run(6)], &looks).is_none(), "an empty run");
        assert!(RichStr::new("héllo", &[TextRun { len: 6, look: LookId(1) }], &looks).is_none(), "a look the table lacks");
    }

    /// `append` grows the last run in its look; on an empty rich text it
    /// starts a plain run.
    #[test]
    fn append_grows_the_last_run() {
        let link: TextLook = TextLook { is_underlined: true, ..TextLook::PLAIN };
        let mut text: RichText = RichText::new();
        text.append("Reply: ");
        text.push_with("one", &link);
        text.append(" two");
        assert_eq!(text.as_rich_str().runs(), &[TextRun { len: 7, look: LookId(0) }, TextRun { len: 7, look: LookId(1) }]);
        assert_eq!(text.text(), "Reply: one two");
    }

    /// A rich text filled again with as much allocates nothing: `clear`
    /// keeps its room.
    #[test]
    fn a_rich_text_filled_again_keeps_its_room() {
        let bold: TextLook = TextLook { is_bold: true, ..TextLook::PLAIN };
        let mut text: RichText = RichText::new();
        let fill = |text: &mut RichText| {
            text.clear();
            text.push("Saved to ");
            text.push_with("notes.md", &bold);
        };
        fill(&mut text);
        let room: (usize, usize, usize) = (text.text.capacity(), text.runs.capacity(), text.looks.capacity());
        let places: (*const u8, *const TextRun, *const TextLook) = (text.text.as_ptr(), text.runs.as_ptr(), text.looks.as_ptr());
        fill(&mut text);
        assert_eq!((text.text.capacity(), text.runs.capacity(), text.looks.capacity()), room);
        assert_eq!((text.text.as_ptr(), text.runs.as_ptr(), text.looks.as_ptr()), places, "no part was allocated again");
    }
}
