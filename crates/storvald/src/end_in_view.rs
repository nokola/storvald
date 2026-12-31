//! Keeps the end of a text in view while it grows: what is said in a chat, what
//! a program prints.

use turbodot::gogo::{NodeId, PointEpx};
use turbodot::prelude::*;

/// Further down than any text goes: gogo brings it back to its end.
pub(crate) const PAST_THE_END: PointEpx = PointEpx { x: Epx::ZERO, y: Epx(1.0e9) };

/// Whether a text's end stays in view as the text grows: until the person
/// scrolls back in it.
///
/// Needed beside gogo's own rule, which keeps a Document at its end once it was
/// scrolled there: one whose text fits keeps its start in view, at the first
/// line too many and when a box under it takes of its room.
pub(crate) struct EndInView {
    is_in_view: bool,
    /// How far the text was scrolled, and could be, at the frame before.
    scrolled: Epx,
    range: Epx,
}

impl Default for EndInView {
    fn default() -> EndInView {
        EndInView { is_in_view: true, scrolled: Epx::ZERO, range: Epx::ZERO }
    }
}

impl EndInView {
    /// Whether the person scrolled back in the text: it grows out of view.
    pub(crate) fn has_gone_back(&self) -> bool {
        !self.is_in_view
    }

    /// Leaves the text where it is as it grows, until its end shows again: the
    /// person looks at something further up. Call it once a layout has the
    /// text's new length: until then its old end shows.
    pub(crate) fn let_go(&mut self) {
        self.is_in_view = false;
    }

    /// Keeps the end of the Document `text` in view, unless the person scrolled
    /// back in it. Call it in each frame; `has_news`: the text grows in this
    /// one, or what is under it does.
    pub(crate) fn keep(&mut self, ui: &mut PageUi, text: NodeId, has_news: bool) {
        if self.is_to_be_shown(ui.scroll_of(text).y, ui.scroll_range(text).y, has_news) {
            ui.set_scroll(text, PAST_THE_END);
        }
    }

    /// As `keep`, for a text that is written anew as it grows (`set_text`):
    /// gogo leaves that one where it was.
    pub(crate) fn keep_of_new_text(&mut self, ui: &mut PageUi, text: NodeId, has_news: bool) {
        self.keep(ui, text, has_news);
        if has_news && self.is_in_view {
            ui.set_scroll(text, PAST_THE_END);
        }
    }

    /// Takes how far the text is `scrolled` in this frame, and can be
    /// (`range`). `has_news`: as `keep` has it.
    ///
    /// Returns whether the text is to be scrolled to its end.
    fn is_to_be_shown(&mut self, scrolled: Epx, range: Epx, has_news: bool) -> bool {
        /// Less than this from the end is at the end.
        const SLACK: Epx = Epx(2.0);
        let is_at_end: bool = scrolled >= range - SLACK;
        // A shorter range moves a text at its end back too: that was not the
        // person.
        let has_gone_back: bool = scrolled < self.scrolled - SLACK && range >= self.range - SLACK;
        self.is_in_view = is_at_end || (self.is_in_view && !has_gone_back);
        // Never past the end, where the page itself scrolls to
        // (`PAST_THE_END`): the layout puts that back, to the start for a text
        // not laid out yet, and it would look like the person's doing.
        (self.scrolled, self.range) = (scrolled.min(range), range);
        self.is_in_view && (!is_at_end || (has_news && range == Epx::ZERO))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A chat read a moment after its page is there is scrolled to its end
    /// before it is laid out, which puts it at its start: its end shows once
    /// it is.
    ///
    /// Red when that is taken for the person scrolling back, and the chat
    /// stays at its start.
    #[test]
    fn a_talk_laid_out_late_shows_its_end() {
        let mut end: EndInView = EndInView::default();
        assert!(end.is_to_be_shown(PAST_THE_END.y, Epx::ZERO, true));
        assert!(end.is_to_be_shown(Epx::ZERO, Epx(500.0), false), "laid out now");
        assert!(!end.is_to_be_shown(Epx(500.0), Epx(500.0), false), "there");
        assert!(end.is_to_be_shown(Epx(500.0), Epx(620.0), true), "it grew");
    }

    /// Red when a chat jumps to its end while the person reads further up, or
    /// does not stay at it once they are back.
    #[test]
    fn a_talk_scrolled_back_stays_where_it_is() {
        let mut end: EndInView = EndInView::default();
        assert!(!end.is_to_be_shown(Epx(500.0), Epx(500.0), false));
        assert!(!end.is_to_be_shown(Epx(300.0), Epx(500.0), false), "the person scrolled");
        assert!(!end.is_to_be_shown(Epx(300.0), Epx(620.0), true), "it grew");
        assert!(!end.is_to_be_shown(Epx(620.0), Epx(620.0), false), "back at the end");
        assert!(end.is_to_be_shown(Epx(620.0), Epx(700.0), true), "it grew");
    }
}
