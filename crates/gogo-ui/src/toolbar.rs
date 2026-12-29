//! A Toolbar that keeps in its row the tools that fit (`overflow=more`):
//! the others wait in the list its "…" button opens.
//!
//! - **The boxes the build makes** (`compile/toolbar.rs`), after the
//!   Toolbar's tools: the "…" Button, the Popup it opens with a Column in
//!   it, and a box that is never shown (`ToolbarMore`).
//! - **The cut**: the Toolbar's layout works out how many tools fit its
//!   width, each at its own width (`layout.rs`, `Lay::toolbar_cut`).
//! - **The seats**: after a layout the frame road reads each cut; a cut
//!   that moved seats the tools again (`Runtime::settle_toolbars`), and
//!   the page is resolved and laid out once more in that same frame.
//!
//! A tool in the list is the same node as in the row: its state, its
//! events and its `when`s are the ones it had there.

use crate::layout::RectEpx;
use crate::page::{Kind, NO_NODE, NodeId, Page, PropKey};
use crate::runtime::{Runtime, SELECTED};
use crate::units::PointEpx;

/// The boxes the build makes for one `Toolbar overflow=more`
/// (`Page::toolbar_mores`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToolbarMore {
    /// The Toolbar.
    pub toolbar: NodeId,
    /// Its "…" Button, after its tools: on, it shows `list`.
    pub more: NodeId,
    /// The Popup the "…" Button opens.
    pub list: NodeId,
    /// The Column of `list` the tools that do not fit sit in.
    pub column: NodeId,
    /// A box of the Toolbar that is never shown. A line between tools
    /// past the cut, or last before it, sits in it; so does the "…"
    /// button while every tool fits.
    pub away: NodeId,
}

impl ToolbarMore {
    /// The Toolbar's tools, in its file's order: its children but the
    /// boxes the build made.
    pub fn tools<'p>(&self, page: &'p Page) -> impl Iterator<Item = NodeId> + Clone + use<'p> {
        let (more, away): (NodeId, NodeId) = (self.more, self.away);
        page.children(self.toolbar).filter(move |child| *child != more && *child != away)
    }

    /// Where a cut at `cut` (`u32::MAX`: every tool fits) seats this
    /// Toolbar's boxes, pushed onto `out` as (the box it sits in, itself):
    /// each tool from the cut on in the list's column, in its file's
    /// order, and in `away` the lines between tools from the cut on, the
    /// lines last in the row, and the "…" button when every tool fits.
    ///
    /// Needed so a line is never the first or the last thing beside the
    /// "…" button, nor a row of its own in the list.
    pub(crate) fn seats(&self, page: &Page, cut: u32, out: &mut Vec<(NodeId, NodeId)>) {
        if cut == u32::MAX {
            out.push((self.away, self.more));
            return;
        }
        let cut: usize = cut as usize;
        let last_tool_kept: Option<usize> = self.tools(page).take(cut).enumerate().filter(|(_, tool)| !is_line(page, *tool)).map(|(at, _)| at).last();
        for (at, tool) in self.tools(page).enumerate() {
            let is_kept: bool = at < cut && (!is_line(page, tool) || last_tool_kept.is_some_and(|last| at < last));
            if is_kept {
                continue;
            }
            out.push((if is_line(page, tool) { self.away } else { self.column }, tool));
        }
    }
}

/// Whether `key` is a look of a Toolbar that its "…" list takes too: its
/// plate, its border, its paddings and the space between its tools.
///
/// Needed so the tools that do not fit lie on the same plate as the ones
/// that do, however the Toolbar got it: from its line, a style, a `when`
/// (the build hands these on, `compile/toolbar.rs`) or from code
/// (`Runtime::toolbar_list_for`).
pub(crate) fn is_list_look(key: PropKey) -> bool {
    matches!(
        key,
        PropKey::Background | PropKey::CornerRadius | PropKey::BorderColor | PropKey::BorderThickness | PropKey::Padding | PropKey::PaddingLeft | PropKey::PaddingTop | PropKey::PaddingRight | PropKey::PaddingBottom | PropKey::Spacing
    )
}

/// Closes the open Toolbar list `node` is in: a tool in it was used.
///
/// Needed so a list left open does not cover the page after its tool did
/// its work, as a menu closes after a pick.
pub(crate) fn close_list_of(page: &Page, rt: &mut Runtime, node: NodeId) {
    for more in &page.toolbar_mores {
        if !is_open(rt, more) {
            continue;
        }
        let mut at: NodeId = node;
        while at != NO_NODE && at.index() < rt.resolved.seat.len() {
            if at == more.list {
                rt.set_state(more.more, SELECTED, false);
                break;
            }
            // The list of a DropDown sits on the page's root: what it belongs
            // to is the box it is written in.
            at = if page.nodes[at].kind == Kind::Menu { page.declared_parent(at) } else { rt.resolved.placed_parent(page, at) };
        }
    }
}

/// Closes each open Toolbar list that `at`, where a press lands, is
/// outside of, and outside of its "…" button.
///
/// Needed so a press beside an open list ends it, as a press beside a
/// menu does. The press goes on to what it landed on. A press on the
/// button is the button's: it closes the list itself.
pub(crate) fn close_lists_beside(page: &Page, rt: &mut Runtime, rects: &[RectEpx], at: PointEpx) {
    for more in &page.toolbar_mores {
        let is_beside = |node: NodeId| rects.get(node.index()).is_none_or(|rect| !rect.contains(at));
        if is_open(rt, more) && is_beside(more.list) && is_beside(more.more) {
            rt.set_state(more.more, SELECTED, false);
        }
    }
}

/// Whether `more`'s list shows: its "…" button is on.
fn is_open(rt: &Runtime, more: &ToolbarMore) -> bool {
    rt.states.get(more.more.index()).is_some_and(|state| state & SELECTED != 0)
}

/// Whether a box of a Toolbar is a line between its tools (a `Divider`, a
/// `Rectangle`, a `gap`), and no tool.
fn is_line(page: &Page, node: NodeId) -> bool {
    matches!(page.nodes[node].kind, Kind::Divider | Kind::Rectangle | Kind::Gap)
}

impl Runtime {
    /// The nodes the page's controls seat in boxes of their own: a Dock's
    /// (`dock_seats`), then a Toolbar's (`toolbar_seats`).
    pub(crate) fn host_seats(&self) -> impl Iterator<Item = &(NodeId, NodeId)> + Clone {
        self.dock_seats.iter().chain(self.toolbar_seats.iter())
    }

    /// Reads where the last layout cut each `Toolbar overflow=more`. A cut
    /// that moved seats the Toolbar's tools again; a Toolbar where every
    /// tool fits again closes its list. A Toolbar no layout placed yet
    /// keeps every tool in its row.
    ///
    /// Needed after each layout of the frame road: the cut is known only
    /// once the Toolbar has its width, and the tools sit where it says in
    /// the frame that cut there.
    ///
    /// Returns whether a cut moved: the page is resolved and laid out once
    /// more, in this frame.
    pub(crate) fn settle_toolbars(&mut self, page: &Page) -> bool {
        let mut has_moved: bool = self.toolbar_cuts.len() != page.toolbar_mores.len();
        self.toolbar_cuts.resize(page.toolbar_mores.len(), u32::MAX);
        for (at, more) in page.toolbar_mores.iter().enumerate() {
            let Some(cut) = self.retained_layout.toolbar_cut(more.toolbar) else { continue };
            if cut == self.toolbar_cuts[at] {
                continue;
            }
            self.toolbar_cuts[at] = cut;
            has_moved = true;
            // The "…" button leaves the row: its list closes with it.
            if cut == u32::MAX && is_open(self, more) {
                self.set_state(more.more, SELECTED, false);
            }
        }
        if has_moved {
            self.seat_toolbars(page);
        }
        has_moved
    }

    /// The column of the "…" list of the Toolbar `node`, when `key` is a
    /// look that list takes (`is_list_look`). `None` for every other node
    /// and key.
    ///
    /// Needed by each door code writes a look through: a write to the
    /// Toolbar's `background=` is one to its list's too, or the list would
    /// keep the plate the file wrote.
    #[inline]
    pub(crate) fn toolbar_list_for(&self, node: NodeId, key: PropKey) -> Option<NodeId> {
        if self.toolbar_lists.is_empty() || !is_list_look(key) {
            return None;
        }
        self.toolbar_lists.iter().find(|(toolbar, _)| *toolbar == node).map(|(_, column)| *column)
    }

    /// Writes `toolbar_seats` from the cuts: every tool in its row for a
    /// Toolbar no layout placed yet. Notes each Toolbar's list too
    /// (`toolbar_lists`).
    pub(crate) fn seat_toolbars(&mut self, page: &Page) {
        self.toolbar_lists.clear();
        self.toolbar_lists.extend(page.toolbar_mores.iter().map(|more| (more.toolbar, more.column)));
        self.toolbar_cuts.resize(page.toolbar_mores.len(), u32::MAX);
        let mut seats: Vec<(NodeId, NodeId)> = std::mem::take(&mut self.toolbar_seats);
        seats.clear();
        for (more, cut) in page.toolbar_mores.iter().zip(&self.toolbar_cuts) {
            more.seats(page, *cut, &mut seats);
        }
        self.toolbar_seats = seats;
    }
}
