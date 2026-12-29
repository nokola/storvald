//! `DropDown`: a `choice` in the room of one. Its box shows the row that is
//! picked, and opens the list of all of them.
//!
//! ```gogo
//! DropDown size value=small, on:change=SizePicked {
//!     Radio small text="Small"
//!     Radio large text="Large"
//! }
//! ```
//!
//! How, with what the engine already has:
//!
//! - **Its rows** are the `Radio`s of a `choice` with the DropDown's name:
//!   the pick, its enum, its handler and a `repeat` of rows are the
//!   `choice`'s (`compile/drop_down.rs`).
//! - **Its list** is a `Menu` box the build makes inside it, with a Scroll.
//!   It opens, takes the keys and closes as a right click's Menu does
//!   (`Runtime::menu`), under the DropDown or over it (`drop_corner`).
//! - **Its words** are the picked row's: a frame writes them on the box when
//!   a pick or a row changed (`settle_drop_downs`). The box is as wide as its
//!   widest row (`layout.rs`), so a pick moves nothing beside it.

use crate::choice::{Choice, PickName};
use crate::draw::CHECK_MARK_LINE_SHARE;
use crate::layout::RectEpx;
use crate::menu::OpenedMenu;
use crate::page::{NO_CHOICE, NO_NODE, NodeId, NodeName, Page, PropKey, Value};
use crate::runtime::{Runtime, SELECTED};
use crate::units::{Epx, PointEpx, SizeEpx};

/// The side of the square the arrow of a DropDown is drawn in, at the box's
/// right edge.
pub(crate) const ARROW_EPX: Epx = Epx(12.0);
/// The room between a DropDown's words and its arrow.
pub(crate) const ARROW_GAP: Epx = Epx(8.0);
/// How thick the arrow's two strokes are.
pub(crate) const ARROW_LINE: Epx = Epx(1.5);
/// The arrow's three points, as `CHECK_MARK_POINTS` are a check mark's: down
/// to the middle one, then up.
pub(crate) const ARROW_POINTS: [[f32; 2]; 3] = [[0.12, 0.33], [0.5, 0.71], [0.88, 0.33]];
/// The side of the square the mark of the picked row is drawn in.
pub(crate) const ROW_MARK_EPX: Epx = Epx(14.0);
/// How thick that mark's strokes are.
pub(crate) const ROW_MARK_LINE: Epx = Epx(ROW_MARK_EPX.0 * CHECK_MARK_LINE_SHARE);

/// A `DropDown` of the page with the boxes the build made for its list
/// (`Page::drop_downs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DropDownInfo {
    /// The DropDown: the box that shows the row picked.
    pub node: NodeId,
    /// Its list, over the page while it is open.
    pub list: NodeId,
    /// The Scroll in `list` that holds the rows.
    pub scroll: NodeId,
}

/// What code picks one of with `Runtime::pick`: a `choice` or a `DropDown`, as
/// the build names it. Only those two implement it.
pub trait PickOne: Copy {
    /// The enum of its radios.
    type Pick: PickName;

    /// The `choice` that holds its radios: each, in the order the file writes
    /// them, and the one of `pick`.
    fn radios(&self) -> &[NodeId];
    fn radio(&self, pick: Self::Pick) -> NodeId;
}

impl<P: PickName, const N: usize> PickOne for Choice<P, N> {
    type Pick = P;

    fn radios(&self) -> &[NodeId] {
        Choice::radios(self)
    }

    fn radio(&self, pick: P) -> NodeId {
        Choice::radio(self, pick)
    }
}

/// A `DropDown` as a build names it in `NAMES`: its box, and its `N` rows,
/// picked as `P`.
///
/// Needed so one name does both: code picks a row by the DropDown's own enum
/// (`rt.pick(NAMES.size, Size::Large)`), and any call that takes a node takes
/// its box (`rt.set_visible(&mut page, NAMES.size, false)`).
#[derive(Debug)]
pub struct DropDown<P, const N: usize> {
    node: NodeId,
    choice: Choice<P, N>,
}

impl<P, const N: usize> Clone for DropDown<P, N> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<P, const N: usize> Copy for DropDown<P, N> {}

impl<P: PickName, const N: usize> DropDown<P, N> {
    /// The DropDown as the build names it. Only the code a build writes calls
    /// this.
    #[doc(hidden)]
    pub const fn from_build(node: NodeId, rows: [NodeId; N]) -> DropDown<P, N> {
        DropDown { node, choice: Choice::from_build(rows) }
    }

    /// Place of its box in a frame's rectangles.
    pub const fn index(&self) -> usize {
        self.node.index()
    }

    /// The same DropDown in a subtree cloned from `from` to `to` (a
    /// `repeat`'s row).
    pub fn rebase(self, from: NodeId, to: NodeId) -> DropDown<P, N> {
        DropDown { node: self.node.rebase(from, to), choice: self.choice.rebase(from, to) }
    }

    /// The DropDown the page's file names `name`, with the rows it names
    /// `rows`, in that order.
    ///
    /// Needed by `<Widget>Names::bind`, for a page compiled at run time (a
    /// test's page): a built page has its DropDowns in `NAMES`.
    ///
    /// Returns `None` when a name finds no node.
    pub fn bind(page: &Page, name: &str, rows: [&str; N]) -> Option<DropDown<P, N>> {
        Some(DropDown { node: page.find(name)?, choice: Choice::bind(page, rows)? })
    }
}

impl<P: PickName, const N: usize> PickOne for DropDown<P, N> {
    type Pick = P;

    fn radios(&self) -> &[NodeId] {
        self.choice.radios()
    }

    fn radio(&self, pick: P) -> NodeId {
        self.choice.radio(pick)
    }
}

impl<P: Copy, const N: usize> NodeName for DropDown<P, N> {
    #[inline]
    fn node(self) -> NodeId {
        self.node
    }
}

/// Where the top left corner of a list of `size` goes: under `drop_down`, its
/// DropDown's rectangle, or over it where `bounds` end before the list does.
/// Along the page it starts with the DropDown, moved the least that puts it
/// inside `bounds`.
pub(crate) fn drop_corner(drop_down: RectEpx, size: SizeEpx, bounds: RectEpx) -> PointEpx {
    let is_under: bool = drop_down.bottom() + size.h <= bounds.bottom() || bounds.bottom() - drop_down.bottom() >= drop_down.y - bounds.y;
    PointEpx { x: drop_down.x.min(bounds.right() - size.w).max(bounds.x), y: if is_under { drop_down.bottom() } else { drop_down.y - size.h } }
}

impl Page {
    /// The DropDown whose box is `node`.
    pub(crate) fn drop_down(&self, node: NodeId) -> Option<DropDownInfo> {
        self.drop_downs.iter().find(|info| info.node == node).copied()
    }

    /// The DropDown whose list is `list`.
    pub(crate) fn drop_down_of_list(&self, list: NodeId) -> Option<DropDownInfo> {
        self.drop_downs.iter().find(|info| info.list == list).copied()
    }
}

impl Runtime {
    /// Notes that what `node`, a `Radio`, says or whether it is picked
    /// changed: a DropDown may show its words.
    #[inline]
    pub(crate) fn note_radio(&mut self, node: NodeId) {
        self.are_drop_downs_due |= self.radio_choice.get(node.index()).is_some_and(|choice| *choice != NO_CHOICE);
    }

    /// Writes on each DropDown the words of the row that is picked, none with
    /// no row picked.
    ///
    /// Needed before a frame's resolve, and after a pick or a change of a row
    /// alone: the rows may be many.
    pub(crate) fn settle_drop_downs(&mut self, page: &Page) {
        if !std::mem::take(&mut self.are_drop_downs_due) {
            return;
        }
        for info in &page.drop_downs {
            let words: Option<Value> = self.picked_row(page, info.list).and_then(|row| self.words_of_row(page, row));
            match words {
                Some(words) => self.set_prop_raw(info.node, PropKey::Text, words),
                None => self.clear_prop(info.node, PropKey::Text),
            }
            // It is as wide as its widest row, which may be another one now.
            self.pending_rewrites.push(info.node);
        }
    }

    /// The row of `list` that is picked.
    pub(crate) fn picked_row(&self, page: &Page, list: NodeId) -> Option<NodeId> {
        self.shown_menu_items(page, list).into_iter().find(|row| self.has(*row, SELECTED))
    }

    /// The words of `row` as they were written last: before a frame shows
    /// that write.
    fn words_of_row(&self, page: &Page, row: NodeId) -> Option<Value> {
        self.written_value(row, PropKey::Text).or_else(|| page.prop(row, PropKey::Text))
    }

    /// Opens the list of the DropDown `info`: as wide as its box at least, as
    /// high as the larger room under or over it at most, the picked row the one
    /// Enter takes.
    ///
    /// `rects`: the last frame's.
    pub(crate) fn open_drop_down(&mut self, page: &Page, info: DropDownInfo, rects: &[RectEpx]) {
        let picked: Option<NodeId> = self.picked_row(page, info.list);
        let (Some(whole), Some(own)) = (rects.first(), rects.get(info.node.index())) else { return };
        // In a pane window the list has that window's room.
        let bounds: RectEpx = self.pane_window_place_at(own.center()).unwrap_or_else(|| whole.inset(self.resolved.safe));
        let [_, over, _, under]: [Epx; 4] = self.resolved.placement_of(info.list).padding;
        let room: Epx = (bounds.bottom() - own.bottom()).max(own.y - bounds.y) - over - under;
        // Written as a file writes them: the list shows them at its zoom.
        let (list_zoom, scroll_zoom): (f32, f32) = (self.resolved.zoom_of(info.list), self.resolved.zoom_of(info.scroll));
        self.set_prop_raw(info.list, PropKey::MinWidth, own.w / list_zoom);
        self.set_prop_raw(info.scroll, PropKey::MaxHeight, room.max(Epx::ZERO) / scroll_zoom);
        self.show_menu(OpenedMenu::of_drop_down(info));
        self.set_menu_item(picked.unwrap_or(NO_NODE));
        self.reveal_menu_item();
    }

    /// Scrolls the open list of a DropDown to the row Enter takes, after the
    /// layout that placed its rows at `rects` (`reveal_menu_item` asked for
    /// it).
    ///
    /// Returns whether it moved: the frame is then resolved and laid out once
    /// more.
    pub(crate) fn scroll_to_menu_item(&mut self, page: &Page, rects: &[RectEpx]) -> bool {
        let Some(opened) = self.menu.as_mut().filter(|opened| opened.is_shown && opened.is_item_owed) else { return false };
        opened.is_item_owed = false;
        let row: NodeId = opened.current;
        let Some(info) = page.drop_down_of_list(opened.menu).filter(|_| row != NO_NODE) else { return false };
        let (view, at): (RectEpx, RectEpx) = (rects[info.scroll], rects[row]);
        let step: Epx = if at.y < view.y { at.y - view.y } else { (at.bottom() - view.bottom()).max(Epx::ZERO) };
        if step == Epx::ZERO {
            return false;
        }
        let offset: &mut PointEpx = &mut self.scroll[info.scroll];
        offset.y = (offset.y + step).max(Epx::ZERO);
        self.dirty = true;
        true
    }

    /// The row of `list` a key goes to from `from`: the next one, or the one
    /// before (`is_back`), and from no row the first; `None` at the end.
    /// With `to_end` the last one, or the first (`is_back`). Rows that are off
    /// are passed over.
    ///
    /// Needed apart from a Menu's step, which goes around its ends: a closed
    /// DropDown picks with each key, and Down held would pick them all again.
    pub(crate) fn drop_row_beside(&self, page: &Page, list: NodeId, is_back: bool, to_end: bool) -> Option<NodeId> {
        let mut rows: Vec<NodeId> = self.shown_menu_items(page, list);
        rows.retain(|row| !self.disabled(page, *row));
        let from: Option<usize> = rows.iter().position(|row| self.has(*row, SELECTED)).filter(|_| !to_end);
        match (from, is_back) {
            (Some(at), false) => rows.get(at + 1),
            (Some(at), true) => at.checked_sub(1).and_then(|before| rows.get(before)),
            (None, true) => rows.first(),
            (None, false) if to_end => rows.last(),
            (None, false) => rows.first(),
        }
        .copied()
    }

    /// The row of `list` whose words start with `letter`, in either case: the
    /// first one after `from`, around the end.
    pub(crate) fn drop_row_of_letter(&self, page: &Page, list: NodeId, from: NodeId, letter: char) -> Option<NodeId> {
        let rows: Vec<NodeId> = self.shown_menu_items(page, list);
        let start: usize = rows.iter().position(|row| *row == from).map_or(0, |at| at + 1);
        let starts_with_it = |row: &NodeId| -> bool {
            let Some(Value::VText { text, key }) = self.words_of_row(page, *row) else { return false };
            let words: &str = crate::locale::display(page, self.locale.as_deref(), text, key);
            words.chars().next().is_some_and(|first| first.to_lowercase().eq(letter.to_lowercase()))
        };
        let (before, after): (&[NodeId], &[NodeId]) = rows.split_at(start);
        after.iter().chain(before).copied().find(|row| !self.disabled(page, *row) && starts_with_it(row))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_goes_under_its_box_or_over_it() {
        let page = RectEpx::new(0.0, 0.0, 400.0, 300.0);
        let corner = |x: f32, y: f32, w: f32, h: f32| drop_corner(RectEpx::new(x, y, 100.0, 30.0), SizeEpx::new(w, h), page);
        assert_eq!(corner(20.0, 40.0, 120.0, 90.0), PointEpx::new(20.0, 70.0), "under it, left edges in line");
        assert_eq!(corner(20.0, 260.0, 120.0, 90.0), PointEpx::new(20.0, 170.0), "no room under it: over it");
        assert_eq!(corner(290.0, 40.0, 120.0, 90.0), PointEpx::new(280.0, 70.0), "past the right edge: moved to it");
        assert_eq!(corner(20.0, 40.0, 500.0, 90.0).x, Epx(0.0), "wider than the page: from its left edge");
        assert_eq!(corner(20.0, 100.0, 120.0, 170.0), PointEpx::new(20.0, 130.0), "exactly the room under it");
        assert_eq!(corner(20.0, 100.0, 120.0, 200.0), PointEpx::new(20.0, 130.0), "room on neither side: the larger one");
    }
}
