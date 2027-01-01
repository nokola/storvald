//! The boxes a `Document` puts over each block of code of its Markdown text:
//! a `Copy` button in its corner (`template CodeBlock for_type=sh { … }`).
//!
//! Needed apart from the Document's own children: how many blocks of code a
//! text has, and where they sit, is known only once it is laid out.
//!
//! The build makes each template the hidden row of a `repeat` of its own
//! (`Page::code_block_templates`). The running program makes a copy of that
//! row for each block of code in view, as large as the block's plate. The
//! copies are nodes the Document's text places (`TextPlaced`), as the Checks
//! of its tasks are: they are in no layout, and are drawn and pressed over
//! the words.

use crate::document::{CodeTemplate, DocumentView};
use crate::layout::TextMeasure;
use crate::page::{NO_NODE, NO_STR, NodeId, NodeName, Page, StrId};
use crate::runtime::Runtime;
use crate::tree::TextPlaced;
use crate::units::{Epx, PointEpx, RectEpx};

/// One `template CodeBlock` of a `Document` (`Page::code_block_templates`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeBlockTemplate {
    pub document: NodeId,
    /// The `repeat` the build made of it: its hidden row holds the template's
    /// boxes.
    pub repeat: NodeId,
    /// What `for_type=` says; `NO_STR` for a template that serves every block
    /// of code the others leave.
    pub language: StrId,
}

/// The block of code a handler written in a `template CodeBlock` is about:
/// `Handler::CopyCode(code)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CodeBlock {
    /// The word after the three backticks, as the text has it: `sh`. Empty for
    /// a block that says none.
    pub language: String,
    /// Its lines, as the text has them, with no line end after the last one.
    pub text: String,
}

/// The room a template's boxes take of each block of code they lie over.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct ControlsRoom {
    /// What its `halign=right` boxes take at the block's right side, their
    /// margins in: the code's lines fold before it.
    pub(crate) right: Epx,
    /// The height that holds the tallest one: no block is lower.
    pub(crate) height: Epx,
}

/// The most `template CodeBlock` lines one Document holds.
///
/// Needed as a limit: the rooms of all of them are part of what the heights of
/// a text's blocks were laid out for (`document::Measure`), which every frame
/// compares.
pub(crate) const MOST_TEMPLATES: usize = 8;

/// The rooms of a Document's templates, each at its place among them.
pub(crate) type ControlsRooms = [ControlsRoom; MOST_TEMPLATES];

/// The block a row that shows none was last over (`TextPlaced::blocks`).
const NO_BLOCK: u32 = u32::MAX;

impl Runtime {
    /// Reads the room each `template CodeBlock` takes of its blocks, for this
    /// frame's look.
    ///
    /// Needed before the layout: a Document that hugs its words is as tall as
    /// its blocks are, and a block's lines fold before its buttons.
    pub(crate) fn measure_code_controls(&mut self, page: &mut Page, text: &dyn TextMeasure) {
        let mut views: Vec<DocumentView> = std::mem::take(&mut page.documents);
        for view in &mut views {
            let mut rooms: ControlsRooms = ControlsRooms::default();
            for (room, template) in rooms.iter_mut().zip(view.code_templates()) {
                *room = self.retained_layout.room_of_controls(page, &self.resolved, text, template.row);
            }
            view.controls_rooms = rooms;
        }
        page.documents = views;
    }

    /// Gives each block of code in view a row of its template, and hides the
    /// other rows. A block keeps its row while it is in view, so a button in it
    /// stays lit under the mouse.
    ///
    /// Returns whether rows were made: they have no look and no place in the
    /// tree before the next resolve.
    pub(crate) fn seat_code_rows(&mut self, page: &mut Page) -> bool {
        let views: Vec<DocumentView> = std::mem::take(&mut page.documents);
        let mut has_made: bool = false;
        for view in &views {
            let mut is_moved: bool = false;
            for (place, template) in view.code_templates().iter().enumerate() {
                let count: usize = view.shown_code_blocks().filter(|shown| shown.template == place).count();
                let group: usize = match self.text_placed.iter().position(|group| group.template == template.row) {
                    Some(group) => group,
                    None if count == 0 => continue,
                    None => {
                        // The rows a page kept over a hot reload are there
                        // already, as rows of the `repeat` that do not show:
                        // the next resolve takes them out of it.
                        let nodes: Vec<NodeId> = self.row_slots(template.repeat).to_vec();
                        has_made |= !nodes.is_empty();
                        self.text_placed.push(TextPlaced { host: view.node, is_laid_out: false, template: template.row, blocks: vec![NO_BLOCK; nodes.len()], nodes, shown: (0, 0) });
                        self.text_placed.len() - 1
                    }
                };
                while self.text_placed[group].nodes.len() < count {
                    let row: NodeId = self.make_row(page, template.repeat);
                    self.text_placed[group].nodes.push(row);
                    self.text_placed[group].blocks.push(NO_BLOCK);
                    has_made = true;
                }
                is_moved |= give_rows(&mut self.text_placed[group], count, || view.shown_code_blocks().filter(move |shown| shown.template == place).map(|shown| shown.block as u32));
            }
            if is_moved && !has_made {
                self.relink_text_placed(view.node);
            }
        }
        page.documents = views;
        self.is_text_placed_moved |= has_made;
        has_made
    }

    /// Lays out the row of each block of code in view in the block's plate.
    ///
    /// Needed each frame, after the text's lay-out: the plates move as the
    /// text scrolls and grows.
    pub(crate) fn place_code_rows(&mut self, page: &Page, text: &dyn TextMeasure, rects: &mut [RectEpx]) {
        for view in &page.documents {
            if view.code_templates().is_empty() || self.resolved.gone(page, view.node) || self.resolved.hidden(page, view.node) {
                continue;
            }
            let origin: PointEpx = rects[view.node].origin() + view.text_place();
            for (place, template) in view.code_templates().iter().enumerate() {
                let Some(group) = self.text_placed.iter().find(|group| group.template == template.row) else { continue };
                for (row, shown) in group.nodes.iter().zip(view.shown_code_blocks().filter(|shown| shown.template == place)) {
                    // A renderer rounds the plate's corner to a whole pixel.
                    let room: RectEpx = RectEpx { x: text.on_pixel(shown.plate.x + origin.x), y: text.on_pixel(shown.plate.y + origin.y), ..shown.plate };
                    self.retained_layout.place_apart(page, &self.resolved, text, *row, room, rects);
                }
            }
        }
    }

    /// The block of code that `node`, a box of a `template CodeBlock`, lies
    /// over.
    ///
    /// Needed by an engine for the handlers written there
    /// (`HandlerName::TAKES_CODE`), and by a test that presses one.
    ///
    /// Returns `None` for any other node, and for one whose block is out of
    /// view.
    pub fn code_block_of(&self, page: &Page, node: impl NodeName) -> Option<CodeBlock> {
        let (group, place): (&TextPlaced, usize) = page.node_and_around(node.node()).find_map(|at| self.text_placed.iter().find_map(|group| group.shown_code_rows().iter().position(|row| *row == at).map(|place| (group, place))))?;
        let view: &DocumentView = page.documents.iter().find(|view| view.node == group.host)?;
        view.code_block(group.blocks[place] as usize)
    }

    /// The row of a `template CodeBlock` that lies over the block of code
    /// `index` of `document`, from 0 among its text's blocks of code.
    ///
    /// Needed so a test presses a button in one: such a row is no node of the
    /// file, with no name to find it by.
    ///
    /// Returns `None` for a block with no template, and for one out of view.
    pub fn code_block_row(&self, page: &Page, document: impl NodeName, index: usize) -> Option<NodeId> {
        let document: NodeId = document.node();
        self.row_over_code(document, page.documents.iter().find(|view| view.node == document)?.place_of_code_block(index)?)
    }

    /// The row that lies over the block `block` of `document`, by its place
    /// among all blocks of the text; `None` for a block with none in view.
    pub(crate) fn row_over_code(&self, document: NodeId, block: u32) -> Option<NodeId> {
        self.text_placed.iter().filter(|group| group.host == document).find_map(|group| group.shown_code_rows().iter().zip(&group.blocks).find(|(_, of)| **of == block).map(|(row, _)| *row))
    }
}

/// Puts the rows of the `count` blocks that `blocks` names first in `group`, in
/// the blocks' order: a block's own row where it has one, else one that no
/// other of them has.
///
/// Returns whether other rows show than before, or in another order.
fn give_rows<I: Iterator<Item = u32>>(group: &mut TextPlaced, count: usize, blocks: impl Fn() -> I) -> bool {
    let mut is_moved: bool = group.shown != (0, count as u32);
    for (place, block) in blocks().enumerate() {
        if group.blocks[place] == block {
            continue;
        }
        is_moved = true;
        let from: usize = match (place..group.nodes.len()).find(|at| group.blocks[*at] == block) {
            Some(own) => own,
            None => (place..group.nodes.len()).find(|at| !blocks().any(|wanted| wanted == group.blocks[*at])).expect("there is a row for each block in view"),
        };
        group.nodes.swap(place, from);
        group.blocks.swap(place, from);
        group.blocks[place] = block;
    }
    group.shown = (0, count as u32);
    is_moved
}

/// The templates of `document`, as its view reads them
/// (`DocumentView::set_code_templates`).
pub(crate) fn templates_of(page: &Page, document: NodeId) -> Vec<CodeTemplate> {
    let of_document = page.code_block_templates.iter().filter(|template| template.document == document);
    of_document.map(|template| CodeTemplate::new(template.repeat, page.repeats.iter().find(|repeat| repeat.node == template.repeat).map_or(NO_NODE, |repeat| repeat.template), (template.language != NO_STR).then(|| page.str(template.language)))).collect()
}
