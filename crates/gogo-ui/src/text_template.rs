//! The boxes a `Document` puts into its Markdown text: what each block of code
//! shows, as its lines with a `Copy` button beside them (`template CodeBlock
//! for_type=sh { Row { CodeLines  Button copy … } }`), and what an item has in
//! place of its bullet, as a green dot (`template Bullet for_type=worked { … }`).
//!
//! Needed apart from the Document's own children: how many blocks of code and
//! items a text has, and where they sit, is known only once it is laid out.
//!
//! The build makes each template the hidden row of a `repeat` of its own
//! (`Page::text_templates`). The running program makes a copy of that row for
//! each block of code that comes into view, and for each item in view, as large
//! as the room of its bullet. The copies are nodes the Document's text places
//! (`TextPlaced`), as the Checks of its tasks are: they are in no layout, and
//! are drawn and pressed over the words.
//!
//! A block of code is as tall as its copy is. Its `CodeLines` says where the
//! lines go: the Document draws and selects them there, as all of its words.

use crate::document::{DocumentView, ViewTemplate};
use crate::input::EventKind;
use crate::layout::{CodeLook, TextMeasure};
use crate::page::{Len, NO_NODE, NO_STR, NodeId, NodeName, Page, RichId, StrId};
use crate::repeat::RepeatName;
use crate::runtime::{ResolveChanges, Runtime};
use crate::tree::{RowBlock, TextPlaced};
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CodeBlock {
    /// The word after the three backticks, as the text has it: `sh`. Empty for
    /// a block that says none.
    pub language: String,
    /// What that line says after the language: `ignore` for ```` ```rust
    /// ignore ````. Empty for most.
    pub info: String,
    /// Its lines, as the text has them, with no line end after the last one.
    pub text: String,
    /// The boxes it shows, its own copy of the template's: `NAMES` has them by
    /// name, `NAMES.docs_gogo_code.at(code.row).preview` for the box `preview`
    /// of `template CodeBlock for_type=gogo` in `Document docs`.
    pub row: NodeId,
}

/// The item a handler written in a `template Bullet` is about:
/// `Handler::TryAgain(item)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BulletItem {
    /// The name it starts with: `failed` for `- [failed] Build it`. Empty for
    /// an item that has none.
    pub bullet: String,
    /// Its words, with no mark of Markdown. What is under it in the list is not
    /// among them.
    pub text: String,
    /// The boxes it shows, its own copy of the template's: `NAMES` has them by
    /// name, `NAMES.talk_failed_bullet.at(item.row).again` for the box `again`
    /// of `template Bullet for_type=failed` in `Document talk`.
    pub row: NodeId,
}

/// What a handler written in a Document's `template` is about.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TextPlace {
    CodeBlock(CodeBlock),
    Bullet(BulletItem),
}

/// The most `template CodeBlock` lines one Document holds.
pub(crate) const MOST_CODE_TEMPLATES: usize = 8;

/// The most `template Bullet` lines one Document holds: a block names its
/// template in a byte.
pub(crate) const MOST_BULLET_TEMPLATES: usize = 64;

impl Runtime {
    /// Notes whether the last resolve may have changed the size of a box in a
    /// row of a Document's template: its block of code is laid out again then.
    ///
    /// Needed after each resolve, and a frame can have two: a hovered button of
    /// another width, a page that code shows under the code.
    pub(crate) fn note_changed_template_boxes(&mut self) {
        let changes: &ResolveChanges = &self.resolve_changes;
        let have_changed = || changes.full || changes.has_rebuilt_tree || changes.moved.iter().chain(&changes.rewritten).any(|node| self.resolved.tree.is_in_text_placed(*node));
        self.have_template_boxes_changed = self.have_template_boxes_changed || have_changed();
    }

    /// Gives each block in view that has a template a row of it, and hides the
    /// other rows. A row of a block of code stays its block's while the text has
    /// it, so what code or the person did to its boxes is there when the block
    /// comes into view again. Any other row goes to another item once its own is
    /// out of view.
    ///
    /// Returns whether rows were made: they have no look and no place in the
    /// tree before the next resolve.
    pub(crate) fn seat_template_rows(&mut self, page: &mut Page) -> bool {
        let mut views: Vec<DocumentView> = std::mem::take(&mut page.documents);
        let mut has_made: bool = false;
        for view in &mut views {
            let (mut is_moved, has_made_before): (bool, bool) = (self.move_rows_with_blocks(view), has_made);
            for (place, template) in view.templates().iter().enumerate() {
                let group: usize = match self.text_placed.iter().position(|group| group.template == template.row) {
                    Some(group) => group,
                    None if !view.shown_templates().any(|shown| shown.template == place) => continue,
                    None => {
                        // The rows a page kept over a hot reload are there
                        // already, as rows of the `repeat` that do not show:
                        // the next resolve takes them out of it.
                        let nodes: Vec<NodeId> = self.row_slots(template.repeat).to_vec();
                        has_made |= !nodes.is_empty();
                        self.text_placed.push(TextPlaced { host: view.node, is_laid_out: false, template: template.row, blocks: vec![RowBlock::of(RowBlock::NONE); nodes.len()], nodes, shown: (0, 0) });
                        self.text_placed.len() - 1
                    }
                };
                let is_free = |row: &RowBlock| match template.of {
                    TemplateOf::CodeBlock => !view.has_template(row.block, place),
                    TemplateOf::Bullet => !view.shown_templates().any(|shown| shown.template == place && shown.block as u32 == row.block),
                };
                let mut count: usize = 0;
                for shown in view.shown_templates().filter(|shown| shown.template == place) {
                    let block: u32 = shown.block as u32;
                    let rows: &[RowBlock] = &self.text_placed[group].blocks;
                    let own: Option<usize> = rows.iter().position(|row| row.block == block);
                    let at: usize = own.or_else(|| rows.iter().position(is_free)).unwrap_or(rows.len());
                    if at == rows.len() {
                        let row: NodeId = self.make_row(page, template.repeat);
                        self.text_placed[group].nodes.push(row);
                        self.text_placed[group].blocks.push(RowBlock::of(RowBlock::NONE));
                        has_made = true;
                    }
                    let rows: &mut TextPlaced = &mut self.text_placed[group];
                    if own.is_none() {
                        rows.blocks[at] = RowBlock::of(block);
                    }
                    is_moved |= own != Some(count);
                    // The rows that show come first, in the blocks' order.
                    rows.nodes.swap(count, at);
                    rows.blocks.swap(count, at);
                    count += 1;
                }
                let shown: (u32, u32) = (0, count as u32);
                is_moved |= std::mem::replace(&mut self.text_placed[group].shown, shown) != shown;
                if template.of == TemplateOf::CodeBlock {
                    tell_changed_code(&mut self.document_events_owed, &mut self.text_placed[group], page, view);
                }
            }
            if is_moved || has_made != has_made_before {
                view.set_code_rows(&self.text_placed);
            }
            if is_moved && !has_made {
                self.relink_text_placed(view.node);
            }
        }
        page.documents = views;
        self.is_text_placed_moved |= has_made;
        has_made
    }

    /// Has the rows of the blocks of code of `view` follow their blocks, which
    /// other places among the blocks since text was read that came before them.
    ///
    /// Returns whether any block moved.
    fn move_rows_with_blocks(&mut self, view: &mut DocumentView) -> bool {
        let moves: Vec<(u32, u32)> = view.take_moved_blocks();
        for (was, now) in &moves {
            for group in self.text_placed.iter_mut().filter(|group| group.host == view.node) {
                for row in group.blocks.iter_mut().filter(|row| row.block != RowBlock::NONE) {
                    // A block before them is where it was, or is gone.
                    row.block = if row.block >= *was { row.block - was + now } else if row.block >= *now { RowBlock::NONE } else { row.block };
                }
            }
        }
        !moves.is_empty()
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
                    let code: Option<(RichId, CodeLook)> = (template.of == TemplateOf::CodeBlock).then(|| (shown.rich, view.code_look()));
                    self.retained_layout.place_apart(page, &self.resolved, text, *row, room, code, rects);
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
        view.text_place_at(group.blocks[place].block as usize, group.nodes[place])
    }

    /// Whether `row`, the boxes of a block of code or of an item's bullet
    /// (`CodeBlock::row`), shows: the block is in view.
    ///
    /// Needed so what follows its boxes in each frame, a page under the code,
    /// costs nothing for the blocks a long text has out of view.
    pub fn is_row_in_view(&self, row: NodeId) -> bool {
        self.text_placed.iter().any(|group| group.shown_template_rows().contains(&row))
    }

    /// The boxes of each block of code, or of each bullet, that `template`, one
    /// of a Document's, shows in view, from the top down.
    ///
    /// Needed so code reaches the boxes that change with the time and not with
    /// the text, such as a drawing in a bullet: `NAMES` has those of each by
    /// name, `NAMES.talk_busy_bullet.at(row).drawing`.
    pub fn rows_in_view(&self, page: &Page, template: impl RepeatName) -> &[NodeId] {
        let row: Option<NodeId> = page.repeats.iter().find(|repeat| repeat.node == template.repeat_node()).map(|repeat| repeat.template);
        self.text_placed.iter().find(|group| Some(group.template) == row).map_or(&[], TextPlaced::shown_template_rows)
    }

    /// The row of a `template CodeBlock` that the block of code `index` shows of
    /// `document`, from 0 among its text's blocks of code.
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
        self.text_placed.iter().filter(|group| group.host == document).find_map(|group| group.shown_template_rows().iter().zip(&group.blocks).find(|(_, of)| of.block == block).map(|(row, _)| *row))
    }
}

/// Adds to `owed` the `on:change=` of each row of `group` that shows, the rows
/// of a `template CodeBlock` of `view`, whose block says something else than the
/// row last heard of.
fn tell_changed_code(owed: &mut Vec<(NodeId, EventKind)>, group: &mut TextPlaced, page: &Page, view: &DocumentView) {
    if crate::input::event_action(page, group.template, "change").is_none() {
        return;
    }
    let shown: std::ops::Range<usize> = group.shown.0 as usize..group.shown.1 as usize;
    for (row, node) in group.blocks[shown.clone()].iter_mut().zip(&group.nodes[shown]) {
        // A text that was not read again says the same.
        if row.told_at == view.text_serial {
            continue;
        }
        row.told_at = view.text_serial;
        let says: u64 = view.code_key(row.block as usize);
        if std::mem::replace(&mut row.told, says) != says {
            owed.push((*node, EventKind::CodeChange));
        }
    }
}

/// The templates of `document`, as its view reads them
/// (`DocumentView::set_templates`): those of blocks of code first.
pub(crate) fn templates_of(page: &Page, document: NodeId) -> Vec<ViewTemplate> {
    let of_kind = |of: TemplateOf| page.text_templates.iter().filter(move |template| template.document == document && template.of == of);
    of_kind(TemplateOf::CodeBlock).chain(of_kind(TemplateOf::Bullet)).map(|template| {
        let row: NodeId = page.repeats.iter().find(|repeat| repeat.node == template.repeat).map_or(NO_NODE, |repeat| repeat.template);
        let bullet_width: Option<Epx> = if row == NO_NODE { None } else { bullet_width(page, template, row) };
        ViewTemplate::new(template, row, (template.for_type != NO_STR).then(|| page.str(template.for_type)), bullet_width)
    }).collect()
}

/// How wide `template`'s line says its bullets are (`width=72`), which the build
/// writes on `row`, the template's hidden row.
///
/// Returns `None` for a line that does not say it, and for a block of code.
pub(crate) fn bullet_width(page: &Page, template: &TextTemplate, row: NodeId) -> Option<Epx> {
    match page.nodes[row].placement.width {
        Len::Exact(width) if template.of == TemplateOf::Bullet => Some(width),
        _ => None,
    }
}

/// The names of the bullets that `document` has boxes for, for the reader of its
/// text (`MarkdownFormats::bullets`); `None` when it has none.
#[cfg(feature = "markdown")]
pub(crate) fn bullet_names(page: &Page, document: NodeId) -> Option<std::sync::Arc<[Box<str>]>> {
    let names: Vec<Box<str>> = page.text_templates.iter().filter(|template| template.document == document && template.of == TemplateOf::Bullet && template.for_type != NO_STR).map(|template| Box::from(page.str(template.for_type))).collect();
    (!names.is_empty()).then(|| names.into())
}
