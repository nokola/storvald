//! The keys that scroll a Document that is read.
//!
//! Needed because such a text has no caret to follow: without them a person who
//! uses the keyboard alone sees its first lines only, and Tab, which goes to the
//! links in view, never reaches one further down.

use super::{Input, Key, Mods, scroll_range_now};
use crate::layout::RectEpx;
use crate::page::{Kind, NodeId, Page};
use crate::runtime::{Resolved, Runtime};
use crate::scroll_bar::page_length;
use crate::units::{Epx, PointEpx};

/// How far an arrow scrolls: as far as a notch of the mouse's wheel.
const ARROW_SCROLL_EPX: Epx = Epx(48.0);

impl Input {
    /// Scrolls the Document that has the keyboard: Up and Down by a little, Page
    /// Up and Page Down by a view, with a few lines of the last one kept, Home
    /// and End to its ends; Left and Right along lines that do not fold.
    ///
    /// Not in one that is typed in, whose caret has these keys, nor in one that
    /// shows whole: there the arrows go to the next box.
    ///
    /// Returns whether the key was the Document's. It is at either end too:
    /// a person who holds Down to read on stays in the text.
    pub(super) fn scroll_text_by_key(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], k: Key, mods: Mods) -> bool {
        let Some(document) = self.focus.filter(|focus: &NodeId| page.nodes[*focus].kind == Kind::Document && !rt.is_editable(page, *focus)) else { return false };
        let [across, range]: [Epx; 2] = scroll_range_now(page, rt, res, rects, document);
        if mods.alt {
            return false;
        }
        let now: PointEpx = rt.scroll_of(document);
        let sideways: Option<Epx> = match k {
            Key::Left => Some(now.x - ARROW_SCROLL_EPX),
            Key::Right => Some(now.x + ARROW_SCROLL_EPX),
            _ => None,
        };
        if let Some(to) = sideways.filter(|_| across > Epx::ZERO) {
            self.flings.take(|fling| fling.scroll == document);
            rt.set_scroll(document, PointEpx { x: to.clamp(Epx::ZERO, across), ..now });
            return true;
        }
        if range <= Epx::ZERO {
            return false;
        }
        let height: Epx = rects[document].h;
        let a_view: Epx = page_length(height);
        let to: Epx = match k {
            Key::Up => now.y - ARROW_SCROLL_EPX,
            Key::Down => now.y + ARROW_SCROLL_EPX,
            Key::PageUp => now.y - a_view,
            Key::PageDown => now.y + a_view,
            Key::Home => Epx::ZERO,
            Key::End => range,
            _ => return false,
        };
        self.flings.take(|fling| fling.scroll == document);
        rt.set_scroll(document, PointEpx { y: to.clamp(Epx::ZERO, range), ..now });
        true
    }
}
