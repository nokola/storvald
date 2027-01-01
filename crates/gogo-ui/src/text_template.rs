//! The boxes a `Document` puts into its Markdown text: over each block of code,
//! as a `Copy` button in its corner (`template CodeBlock for_type=sh { … }`),
//! and in place of an item's bullet, as a green dot (`template Bullet
//! for_type=worked { … }`).
//!
//! Needed apart from the Document's own children: how many blocks of code and
//! items a text has, and where they sit, is known only once it is laid out.
//!
//! The build makes each template the hidden row of a `repeat` of its own
//! (`Page::text_templates`). The running program makes a copy of that row for
//! each block of code in view, as large as the block's plate, and for each item
//! in view, as large as the room of its bullet. The copies are nodes the
//! Document's text places (`TextPlaced`), as the Checks of its tasks are: they
//! are in no layout, and are drawn and pressed over the words.

use crate::document::{DocumentView, ViewTemplate};
use crate::layout::TextMeasure;
use crate::page::{NO_NODE, NO_STR, NodeId, NodeName, Page, StrId};
use crate::runtime::Runtime;
use crate::tree::TextPlaced;
use crate::units::{Epx, PointEpx, RectEpx};

/// One `template` of a `Document` (`Page::text_templates`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TextTemplate {
    pub document: NodeId,
    /// The `repeat` the build made of it: its hidden row holds the template's
    /// boxes.
    pub repeat: NodeId,
    pub of: TemplateOf,
    /// What `for_type=` says; `NO_STR` for a template that serves what the
    /// others leave.
    pub for_type: StrId,
}

/// Which part of a text a template's boxes are for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TemplateOf {
    /// Each block of code: `for_type=` is its language.
    CodeBlock,
    /// The bullet of each item: `for_type=` is the name the item starts with,
    /// as `- [worked] Build it`.
    Bullet,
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

/// The item a handler written in a `template Bullet` is about:
/// `Handler::TryAgain(item)`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BulletItem {
    /// The name it starts with: `failed` for `- [failed] Build it`. Empty for
    /// an item that has none.
    pub bullet: String,
    /// Its words, with no mark of Markdown. What is under it in the list is not
    /// among them.
    pub text: String,
}

/// What a handler written in a Document's `template` is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextPlace {
    CodeBlock(CodeBlock),
    Bullet(BulletItem),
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
pub(crate) const MOST_CODE_TEMPLATES: usize = 8;

/// The most `template Bullet` lines one Document holds: a block names its
/// template in a byte.
pub(crate) const MOST_BULLET_TEMPLATES: usize = 64;

/// The rooms of a Document's `template CodeBlock` lines, each at its place among
/// its templates: those of code come first (`templates_of`).
pub(crate) type ControlsRooms = [ControlsRoom; MOST_CODE_TEMPLATES];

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
            for (room, template) in rooms.iter_mut().zip(view.templates()).filter(|(_, template)| template.of == TemplateOf::CodeBlock) {
                *room = self.retained_layout.room_of_controls(page, &self.resolved, text, template.row);
            }
            view.controls_rooms = rooms;
        }
        page.documents = views;
    }

    /// Gives each block in view that has a template a row of it, and hides the
    /// other rows. A block keeps its row while it is in view, so a button in it
    /// stays lit under the mouse, and a ring turns on.
    ///
    /// Returns whether rows were made: they have no look and no place in the
    /// tree before the next resolve.
    pub(crate) fn seat_template_rows(&mut self, page: &mut Page) -> bool {
        let views: Vec<DocumentView> = std::mem::take(&mut page.documents);
        let mut has_made: bool = false;
        for view in &views {
            let mut is_moved: bool = false;
            for (place, template) in view.templates().iter().enumerate() {
                let count: usize = view.shown_templates().filter(|shown| shown.template == place).count();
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
                is_moved |= give_rows(&mut self.text_placed[group], count, || view.shown_templates().filter(move |shown| shown.template == place).map(|shown| shown.block as u32));
            }
            if is_moved && !has_made {
                self.relink_text_placed(view.node);
            }
        }
        page.documents = views;
        self.is_text_placed_moved |= has_made;
        has_made
    }

    /// Lays out the row of each block in view that has a template: in the plate
    /// of a block of code, in the room of an item's bullet.
    ///
    /// Needed each frame, after the text's lay-out: they move as the text
    /// scrolls and grows.
    pub(crate) fn place_template_rows(&mut self, page: &Page, text: &dyn TextMeasure, rects: &mut [RectEpx]) {
        for view in &page.documents {
            if view.templates().is_empty() || self.resolved.gone(page, view.node) || self.resolved.hidden(page, view.node) {
                continue;
            }
            let origin: PointEpx = rects[view.node].origin() + view.text_place();
            for (place, template) in view.templates().iter().enumerate() {
                let Some(group) = self.text_placed.iter().find(|group| group.template == template.row) else { continue };
                for (row, shown) in group.nodes.iter().zip(view.shown_templates().filter(|shown| shown.template == place)) {
                    // A renderer rounds the plate's corner to a whole pixel.
                    let room: RectEpx = RectEpx { x: text.on_pixel(shown.room.x + origin.x), y: text.on_pixel(shown.room.y + origin.y), ..shown.room };
                    self.retained_layout.place_apart(page, &self.resolved, text, *row, room, rects);
                }
            }
        }
    }

    /// What `node`, a box of a Document's `template`, is about: the block of
    /// code it lies over, or the item whose bullet it is.
    ///
    /// Needed by an engine for the handlers written there
    /// (`HandlerName::TAKES_TEXT_PLACE`), and by a test that presses one.
    ///
    /// Returns `None` for any other node, and for one whose block is out of
    /// view.
    pub fn text_place_of(&self, page: &Page, node: impl NodeName) -> Option<TextPlace> {
        let (group, place): (&TextPlaced, usize) = page.node_and_around(node.node()).find_map(|at| self.text_placed.iter().find_map(|group| group.shown_template_rows().iter().position(|row| *row == at).map(|place| (group, place))))?;
        let view: &DocumentView = page.documents.iter().find(|view| view.node == group.host)?;
        view.text_place_at(group.blocks[place] as usize)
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
        self.row_of_block(document, page.documents.iter().find(|view| view.node == document)?.place_of_code_block(index)?)
    }

    /// The row of a `template Bullet` that is the bullet of the item `index` of
    /// `document`, from 0 among its text's items with a bullet.
    ///
    /// Needed as `code_block_row` is.
    ///
    /// Returns `None` for an item that shows a plain bullet, and for one out of
    /// view.
    pub fn bullet_row(&self, page: &Page, document: impl NodeName, index: usize) -> Option<NodeId> {
        let document: NodeId = document.node();
        self.row_of_block(document, page.documents.iter().find(|view| view.node == document)?.place_of_bullet(index)?)
    }

    /// The row of a template that the block `block` of `document` has, by its
    /// place among all blocks of the text; `None` for a block with none in view.
    pub(crate) fn row_of_block(&self, document: NodeId, block: u32) -> Option<NodeId> {
        self.text_placed.iter().filter(|group| group.host == document).find_map(|group| group.shown_template_rows().iter().zip(&group.blocks).find(|(_, of)| **of == block).map(|(row, _)| *row))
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
/// (`DocumentView::set_templates`): those of blocks of code first.
pub(crate) fn templates_of(page: &Page, document: NodeId) -> Vec<ViewTemplate> {
    let of_kind = |of: TemplateOf| page.text_templates.iter().filter(move |template| template.document == document && template.of == of);
    of_kind(TemplateOf::CodeBlock).chain(of_kind(TemplateOf::Bullet)).map(|template| ViewTemplate::new(template, page.repeats.iter().find(|repeat| repeat.node == template.repeat).map_or(NO_NODE, |repeat| repeat.template), (template.for_type != NO_STR).then(|| page.str(template.for_type)))).collect()
}

/// The names of the bullets that `document` has boxes for, for the reader of its
/// text (`MarkdownFormats::bullets`); `None` when it has none.
#[cfg(feature = "markdown")]
pub(crate) fn bullet_names(page: &Page, document: NodeId) -> Option<std::sync::Arc<[Box<str>]>> {
    let names: Vec<Box<str>> = page.text_templates.iter().filter(|template| template.document == document && template.of == TemplateOf::Bullet && template.for_type != NO_STR).map(|template| Box::from(page.str(template.for_type))).collect();
    (!names.is_empty()).then(|| names.into())
}
