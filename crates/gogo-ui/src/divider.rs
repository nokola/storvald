//! Divider: a thin line between the boxes of a Row, a Column or a
//! Toolbar: a separator between groups of tools, a rule between sections.
//!
//! `Toolbar { Button cut text="Cut"  Divider height=16  Button paste text="Paste" }`
//!
//! Its stack says which way it runs: down in a Row or a Toolbar, across in
//! a Column. It is as long as the stack is across, or as its `height=` (in
//! a Row) or its `width=` (in a Column) says, and as thick as its
//! `thickness=`. It is drawn as a stroke (`Draw::Line`): one thickness in
//! pixels wherever it sits.

use crate::draw::Side;
use crate::page::{NO_NODE, NodeId, Page};
use crate::runtime::Resolved;
use crate::units::Epx;

/// How thick a Divider is with no `thickness=`.
pub const DIVIDER_EPX: Epx = Epx(1.0);

/// The side of Divider `divider`'s box its line's thickness is measured
/// from: its left in a Row or a Toolbar, where it runs down; its top in a
/// Column, where it runs across.
pub(crate) fn line_side(page: &Page, res: &Resolved, divider: NodeId) -> Side {
    let stack: NodeId = res.placed_parent(page, divider);
    if stack != NO_NODE && page.nodes[stack].kind.is_sideways_stack() { Side::Left } else { Side::Top }
}
