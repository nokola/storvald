//! SavedLayout: what a person changed of a page's layout, as one value a
//! program keeps between runs.
//!
//! gogo keeps nothing on disk. A program asks for the value when it saves
//! its own things (`Runtime::save_layout`) and hands it back before the
//! page is first laid out (`Runtime::restore_layout`), so the page opens as
//! it was left, with no second layout.

use std::collections::BTreeMap;

use crate::page::{Len, NO_STR, NodeId, Page, PropKey, Value};
use crate::prop::{PropValue, Sizing};
use crate::runtime::Runtime;
use crate::units::Epx;

/// What a person changed of a page's layout: one part for each pane they
/// moved with a `Splitter`, and one for each `Dock`, by its name in the
/// `.gogo` file.
///
/// Holds only what was changed, so a size the file gives another value
/// later still reaches everyone who never touched it.
///
/// With the feature `serde` it is written and read as plain words:
/// `{"fileList":{"width":312.0}}`.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(transparent))]
pub struct SavedLayout {
    /// By name, in the order of the alphabet: the same layout is always
    /// written as the same text.
    pub parts: BTreeMap<String, SavedPart>,
}

/// What was changed of one pane, or of a Dock.
#[derive(Clone, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(rename_all = "snake_case"))]
pub enum SavedPart {
    /// A pane of a Row, in epx.
    Width(f32),
    /// A pane of a Column, in epx.
    Height(f32),
    /// A `fill` pane's share of the room, beside the shares of the other
    /// `fill` panes there.
    Fill(f32),
    /// A Dock whose groups lie side by side: its boxes, left to right.
    Row(Vec<SavedBox>),
    /// A Dock whose groups lie one over the other, top to bottom.
    Column(Vec<SavedBox>),
}

/// One box of a Dock's layout: a group of panes (`tabs`), or a split
/// (`row`, `column`).
///
/// ```text
/// { "width": 260, "tabs": ["files"] }
/// { "fill": 1, "name": "editors", "tabs": ["file:src/main.rs"] }
/// ```
///
/// Every field may be missing: a person may edit the text it is kept as.
#[derive(Clone, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct SavedBox {
    /// Its size in a Row, in epx.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub width: Option<f32>,
    /// Its size in a Column, in epx.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub height: Option<f32>,
    /// Its share of the room, beside the shares of the other `fill` boxes
    /// there. With no size at all it is 1.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub fill: Option<f32>,
    /// The name of the `Tabs` the file writes this group as.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub name: Option<String>,
    /// The group's panes in their order: the name of a `Pane`, with its
    /// item's key after a `:` for a pane of a `repeat`.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Vec::is_empty"))]
    pub tabs: Vec<String>,
    /// The picked one's place in `tabs`. Missing: the first.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub picked: Option<usize>,
    /// Those of `tabs` that are hidden: each keeps its place until code
    /// shows it again.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Vec::is_empty"))]
    pub hidden: Vec<String>,
    /// A split side by side.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Vec::is_empty"))]
    pub row: Vec<SavedBox>,
    /// A split one over the other.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Vec::is_empty"))]
    pub column: Vec<SavedBox>,
    /// The box is no part of the Dock's own layout: it is a pane window's,
    /// in this window (`can_drag_pane_to_new_window=`). Such boxes come last in the
    /// Dock's list.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub window: Option<SavedWindow>,
}

/// The window of a pane window's boxes (`SavedBox::window`).
///
/// ```text
/// { "window": { "width": 600, "height": 400, "x": 2100, "y": 80 }, "tabs": ["file:src/main.rs"] }
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize), serde(default))]
pub struct SavedWindow {
    /// Its inside, in epx.
    pub width: f32,
    pub height: f32,
    /// The top left corner of the window with its frame on the desktop, in
    /// the host's own pixels (`crate::dock::DesktopPoint`). Missing: the
    /// host places the window.
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub x: Option<i32>,
    #[cfg_attr(feature = "serde", serde(skip_serializing_if = "Option::is_none"))]
    pub y: Option<i32>,
}

impl SavedLayout {
    /// Nothing was changed: the page is as its file says.
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }
}

impl Runtime {
    /// Writes the size a bar gave `pane`, and notes that a person chose
    /// it. Lands at once, past a `transition` of that size: the pane's
    /// edge is under the pointer.
    pub(crate) fn write_pane_size(&mut self, pane: NodeId, key: PropKey, value: Value) {
        let is_docks: bool = !self.docks.is_empty() && self.note_dock_size(pane, value);
        if !is_docks && !self.pane_sizes.contains(&(pane, key)) {
            self.pane_sizes.push((pane, key));
        }
        self.set_prop_raw_instant(pane, key, value);
    }

    /// What a person changed of the page's layout: the size of each pane
    /// they moved with a `Splitter`, and the layout of each `Dock` they
    /// moved, sized or picked a pane of. Keep it with what the program
    /// saves.
    ///
    /// Gotcha: a pane with no name in the file is left out (the build
    /// warns of one, G7027), and so is one in a `repeat`'s row.
    pub fn save_layout(&self, page: &Page) -> SavedLayout {
        let mut saved = SavedLayout::default();
        for &(pane, key) in &self.pane_sizes {
            let Some(name) = saved_name(page, pane) else { continue };
            let part: SavedPart = match self.written_value(pane, key).and_then(|value| Sizing::from_value(value, page, key)) {
                Some(Sizing::Exact(size)) if key == PropKey::Width => SavedPart::Width(size.0),
                Some(Sizing::Exact(size)) => SavedPart::Height(size.0),
                Some(Sizing::Fill(share)) => SavedPart::Fill(share),
                Some(Sizing::Hug(_)) | None => continue,
            };
            saved.parts.insert(name.to_string(), part);
        }
        self.save_docks(page, &mut |name, part| {
            saved.parts.insert(name.to_string(), part);
        });
        saved
    }

    /// Puts the page's layout back to `saved`, a value of `save_layout`.
    /// What it does not name goes back to what the file says.
    ///
    /// Call it as the page loads, before its first frame: the page is then
    /// laid out once, as it was left. Before or after the items of a Dock's
    /// `repeat`: a pane whose item has not come keeps its place until the
    /// `repeat` next gets its items.
    ///
    /// A part is left out when the file has changed since: no pane of that
    /// name beside a `Splitter`, or a number where the file now says
    /// `fill`. A size the window has no room for is shown as large as it
    /// fits, and kept as saved.
    pub fn restore_layout(&mut self, page: &Page, saved: &SavedLayout) {
        self.reset_layout(page);
        for (name, part) in &saved.parts {
            match part {
                SavedPart::Row(boxes) => self.restore_dock(page, name, true, boxes),
                SavedPart::Column(boxes) => self.restore_dock(page, name, false, boxes),
                SavedPart::Width(_) | SavedPart::Height(_) | SavedPart::Fill(_) => {}
            }
            let Some(pane) = page.find(name) else { continue };
            let Some(split) = page.splitters.iter().find(|split| split.before == pane || split.after == pane) else { continue };
            let is_sideways: bool = split.is_sideways(page);
            let written: Len = if is_sideways { page.nodes[pane].placement.width } else { page.nodes[pane].placement.height };
            let key: PropKey = if is_sideways { PropKey::Width } else { PropKey::Height };
            let size: Sizing = match (part.clone(), written) {
                (SavedPart::Width(size), Len::Exact(_)) if is_sideways && size > 0.0 => Sizing::Exact(Epx(size)),
                (SavedPart::Height(size), Len::Exact(_)) if !is_sideways && size > 0.0 => Sizing::Exact(Epx(size)),
                (SavedPart::Fill(share), Len::Fill(_)) if share > 0.0 => Sizing::Fill(share),
                _ => continue,
            };
            self.write_pane_size(pane, key, size.into_value());
        }
    }

    /// Puts the page's layout back to what its file says: each pane a
    /// person moved has the file's size again, and each `Dock` the layout
    /// its file writes, with the panes it has now.
    pub fn reset_layout(&mut self, page: &Page) {
        for (pane, key) in std::mem::take(&mut self.pane_sizes) {
            self.clear_prop(pane, key);
        }
        self.reset_docks(page);
    }
}

/// The name `pane` is saved under. `None` for a pane with none, and for one
/// in a row a `repeat` made: its name is every row's.
fn saved_name(page: &Page, pane: NodeId) -> Option<&str> {
    let name = page.nodes[pane].name;
    (name != NO_STR && page.find(page.str(name)) == Some(pane)).then(|| page.str(name))
}
