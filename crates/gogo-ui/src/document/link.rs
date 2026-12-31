//! Letters of a text that are a link for a while (`Runtime::link_place`), and
//! which letter is at a place of the screen (`Runtime::letter_at`): what a page
//! needs to make a name in code lead to where it is written while Ctrl is held.

use super::{DocumentView, ViewPlace};
use crate::blocks::{BlockKind, SourceByte};
use crate::layout::{ShownRich, TextMeasure};
use crate::draw::TextAlign;
use crate::rich::{LinkId, RichText, Tap};
use crate::runtime::TapPlace;
use crate::units::{Epx, PointEpx, RectEpx};

/// How thick the line under a link's letters is.
pub(super) const UNDERLINE: Epx = Epx(1.0);

impl DocumentView {
    /// Makes the letters of the text from `link`'s first place to its second a
    /// link, from the next lay-out on; `None`: none of them.
    pub(crate) fn set_link(&mut self, link: Option<(SourceByte, SourceByte, LinkId)>) {
        self.link = link;
        self.is_link_owed = true;
    }

    /// Finds where the link's letters show, when the link or the shown blocks
    /// changed (`is_shown_changed`): a press finds them (`taps`), and a line is
    /// drawn under them.
    ///
    /// Returns whether another line is drawn.
    pub(crate) fn place_link(&mut self, is_shown_changed: bool, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure) -> bool {
        if !(self.is_link_owed || is_shown_changed && self.link.is_some()) {
            return false;
        }
        self.is_link_owed = false;
        self.taps_serial += 1;
        // They stand before the links the text has itself.
        self.taps.drain(..self.link_taps);
        self.link_taps = 0;
        let Some((start, end, link)) = self.link else { return true };
        let mut rects: Vec<RectEpx> = Vec::new();
        self.letter_rects(start..end, at, rich_texts, text, &mut rects);
        self.link_taps = rects.len();
        let node = self.node;
        self.taps.splice(0..0, rects.into_iter().map(|rect| TapPlace { tap: Some(Tap::Link(link)), label: node, rect }));
        true
    }

    /// Whether a block of code shows at `point`, in the Document's own space, on
    /// its lines or its plate.
    pub(crate) fn is_code_at(&self, point: PointEpx) -> bool {
        let point: PointEpx = self.text_point(point);
        self.shown.iter().any(|shown| shown.kind == BlockKind::Code && shown.plate.contains(point))
    }

    /// The letter that shows at `point`, in the Document's own space, by the
    /// last lay-out. `font`: the Document's, by its key.
    ///
    /// Returns `None` beside the letters, and over a picture.
    pub(crate) fn letter_at(&self, point: PointEpx, font: Option<&str>, rich_texts: &[RichText], text: &dyn TextMeasure) -> Option<SourceByte> {
        let point: PointEpx = self.text_point(point);
        let shown = self.shown.iter().find(|shown| shown.words.contains(point))?;
        let written: &RichText = rich_texts.get(shown.rich.index())?;
        let rich: ShownRich<'_> = ShownRich { rich: written.as_rich_str().zoomed(self.measure.zoom), font_size: self.measure.font_size, rect: shown.words, halign: shown.halign, valign: TextAlign::Start, is_wrapped: self.measure.is_folded(), font };
        // The nearer side of a letter: the point is on the letter after it, or
        // on the one before it.
        let side: usize = text.rich_index_at(rich, point);
        let letters: &str = written.text();
        let after = letters[side..].chars().next().map(|letter| side..side + letter.len_utf8());
        let before = letters[..side].char_indices().next_back().map(|(at, _)| at..side);
        let is_under = |letter: &std::ops::Range<usize>| {
            let mut rects: Vec<RectEpx> = Vec::new();
            text.rich_range_rects(rich, std::slice::from_ref(letter), &mut rects);
            rects.iter().any(|rect| rect.contains(point))
        };
        let letter = [after, before].into_iter().flatten().find(is_under)?;
        let (start, _): (usize, usize) = self.letters_of(shown);
        Some(self.sources.source_at(start + self.letter_at_written(shown, letter.start, written), false))
    }
}
