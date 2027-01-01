//! What a screen reader is told of a text: the lines and the caret of a field
//! that is typed in, the headings, words and links of a Document that is
//! read, the links of a Label.
//!
//! Of a Document only what shows: a file of 50,000 lines is as few nodes as
//! the lines in view. A reader hears the next ones once it is scrolled.

use super::{AccessCaret, AccessId, AccessLine, AccessNode, AccessPoint, AccessRole, AccessValue, Reader};
use crate::SourceByte;
use crate::blocks::BlockKind;
use crate::document::{DocumentView, ShownBlock};
use crate::layout::RectEpx;
use crate::{Epx, PointEpx};
use crate::page::{Kind, NodeId, PropKey, Value};
use crate::rich::{LinkId, NO_RICH, RichStr, Tap};

/// The most letters of a field, and of a block of a Document, that are told.
///
/// Needed so a page is not slow to read for a text nobody listens to whole.
const MOST_LETTERS: usize = 10_000;

/// What stands in a text for a box in it: a task's Check, a picture.
const BOX_LETTER: char = '\u{FFFC}';

impl Reader<'_> {
    /// The lines of the field `node`, and its caret, when it has one and it
    /// is on one of them.
    pub(super) fn lines_of(&self, node: NodeId) -> (Vec<AccessLine>, Option<AccessCaret>) {
        if self.page.nodes[node].kind == Kind::Document { self.lines_of_document(node) } else { self.lines_of_input(node) }
    }

    fn lines_of_input(&self, node: NodeId) -> (Vec<AccessLine>, Option<AccessCaret>) {
        let text: &str = crate::input::input_text(self.page, self.rt, node);
        let end: usize = text.char_indices().nth(MOST_LETTERS).map_or(text.len(), |(at, _)| at);
        let mut lines: Vec<AccessLine> = text[..end].split_inclusive('\n').enumerate().map(|(number, line)| AccessLine { text: line.to_string(), rect: self.rects[node.index()], number }).collect();
        // The caret can stand on a line with nothing on it.
        if text[..end].is_empty() || text[..end].ends_with('\n') {
            lines.push(AccessLine { text: String::new(), rect: self.rects[node.index()], number: lines.len() });
        }
        let caret: Option<AccessCaret> = self.rt.caret.filter(|(of, _)| *of == node).and_then(|(_, head)| {
            let head: usize = head as usize;
            let selected: Option<(usize, usize)> = self.rt.selection.filter(|(of, ..)| *of == node).map(|(_, from, to)| (from as usize, to as usize));
            let anchor: usize = selected.map_or(head, |(from, to)| if head == from { to } else { from });
            Some(AccessCaret { anchor: point_of(&lines, anchor)?, head: point_of(&lines, head)? })
        });
        (lines, caret)
    }

    fn lines_of_document(&self, node: NodeId) -> (Vec<AccessLine>, Option<AccessCaret>) {
        let Some(view) = self.page.documents.iter().find(|view| view.node == node) else { return Default::default() };
        let lines: Vec<AccessLine> = view.shown.iter().map(|shown| {
            let index: usize = shown.index as usize;
            let is_ended: bool = index + 1 < view.blocks.len() && !view.sources.goes_on(index + 1);
            let mut text: String = view.blocks.letters_of(index).trim_end_matches(['\r', '\n']).to_string();
            if is_ended {
                text.push('\n');
            }
            AccessLine { text, rect: self.rect_of_block(view, shown), number: index }
        }).collect();
        let place = |at: SourceByte| -> Option<AccessPoint> {
            let number: usize = view.sources.line_of(at);
            let line: usize = lines.iter().position(|line| line.number == number)?;
            let byte: usize = (at.0 - view.sources.line_start(number).0).min(lines[line].text.trim_end_matches('\n').len());
            Some(AccessPoint { line, byte })
        };
        let caret: Option<AccessCaret> = self.rt.newest_caret(node).and_then(|(anchor, head)| {
            let head: AccessPoint = place(head)?;
            // A selection that starts out of view: from the first line told.
            Some(AccessCaret { anchor: place(anchor).unwrap_or(AccessPoint { line: 0, byte: 0 }), head })
        });
        (lines, caret)
    }

    /// Where a block of a Document shows, in the page's space.
    fn rect_of_block(&self, view: &DocumentView, shown: &ShownBlock) -> RectEpx {
        let document: RectEpx = self.rects[view.node.index()];
        let origin: PointEpx = document.origin() + view.text_place();
        RectEpx { x: origin.x + shown.words.x, y: origin.y + shown.words.y, ..shown.words }
    }

    /// Reads what shows of the Document `node`, the node at `parent`.
    pub(super) fn read_blocks(&mut self, node: NodeId, parent: usize) {
        let Some(view) = self.page.documents.iter().find(|view| view.node == node) else { return };
        for shown in &view.shown {
            let words: RichStr<'_> = self.page.rich(shown.rich);
            let end: usize = words.text().char_indices().nth(MOST_LETTERS).map_or(words.text().len(), |(at, _)| at);
            let mut name: String = words.text()[..end].replace(BOX_LETTER, "").trim().to_string();
            let origin: PointEpx = PointEpx { x: shown.words.x, y: shown.words.y };
            // What is in place of an item's bullet, before its words.
            if let BlockKind::ListItem { .. } = shown.kind && let Some(row) = self.rt.row_of_block(node, shown.index) {
                self.read(row, Some(parent), false);
            }
            let place: usize = self.nodes.len();
            if let Some(at) = view.task_blocks.iter().position(|block| *block == origin) {
                // A task is its Check, by the words beside it.
                let check: NodeId = view.task_places[at].0;
                self.task_names.push((check, name));
                self.read(check, Some(parent), false);
            } else {
                let role: AccessRole = match shown.kind {
                    BlockKind::Rule => continue,
                    BlockKind::Heading(_) => AccessRole::Heading,
                    BlockKind::Picture => AccessRole::Image,
                    _ => AccessRole::Text,
                };
                if let BlockKind::ListItem { number: Some(_), .. } = shown.kind && shown.marker != NO_RICH {
                    name = format!("{} {name}", self.page.rich(shown.marker).text().trim());
                }
                if name.is_empty() {
                    continue;
                }
                let level: Option<u16> = if let BlockKind::Heading(level) = shown.kind { Some(u16::from(level).saturating_sub(1)) } else { None };
                let id: AccessId = self.part_id(node, (shown.index, words.text().len() as u32, origin.x.0.to_bits()));
                self.nodes.push(AccessNode { rect: self.rect_of_block(view, shown), level, ..self.part(id, node, parent, role, name) });
            }
            // The buttons over a block of code, after the code.
            if shown.kind == BlockKind::Code && let Some(row) = self.rt.row_of_block(node, shown.index) {
                self.read(row, Some(parent), false);
            }
            if place < self.nodes.len() {
                let rect: RectEpx = self.rect_of_block(view, shown);
                self.add_links(node, words, place, shown.index, |link| rect.y < link.bottom() && link.y < rect.bottom());
            }
        }
    }

    /// Reads the links in the words of the Label `node`, the node at `parent`.
    pub(super) fn read_links(&mut self, node: NodeId, parent: usize) {
        if let Some(Value::VRich(rich)) = self.res.prop_as_written(self.page, node, PropKey::Text) {
            self.add_links(node, self.page.rich(rich), parent, 0, |_| true);
        }
    }

    /// Adds the links among `words`, the text of `node` or its block `block`.
    /// `is_there`: whether a place of the page is one of those words'.
    fn add_links(&mut self, node: NodeId, words: RichStr<'_>, parent: usize, block: u32, is_there: impl Fn(&RectEpx) -> bool) {
        let mut links: Vec<(Tap, String)> = Vec::new();
        let mut before: Option<Tap> = None;
        for (bytes, format) in words.spans() {
            let tap: Option<Tap> = words.format(format).tap.filter(|tap| !matches!(tap, Tap::Task(_)));
            if let Some(tap) = tap {
                let piece: &str = &words.text()[bytes];
                match links.last_mut().filter(|(last, _)| before == Some(tap) && *last == tap) {
                    // Bold words in it are the same link.
                    Some((_, link)) => link.push_str(piece),
                    None => links.push((tap, piece.to_string())),
                }
            }
            before = tap;
        }
        let of: RectEpx = self.rects[node.index()];
        for (at, (tap, name)) in links.into_iter().enumerate() {
            let places = self.res.tap_places.iter().filter(|place| place.label == node && place.tap == Some(tap)).map(|place| RectEpx { x: of.x + place.rect.x, y: of.y + place.rect.y, ..place.rect }).filter(&is_there);
            let place: Option<RectEpx> = places.reduce(RectEpx::around);
            let rect: RectEpx = place.unwrap_or(RectEpx { w: Epx::ZERO, h: Epx::ZERO, ..of });
            let takes_keys: bool = place.is_some();
            let link: AccessNode = match tap {
                Tap::Run(run) => AccessNode { rect, takes_keys, name: self.own_name(run).unwrap_or(name), ..self.node_of(run, Some(parent), AccessRole::Link) },
                Tap::Link(link) => {
                    let id: AccessId = self.part_id(node, (block, at as u32, link.0));
                    let value: AccessValue = self.url_of(node, words, link).map_or(AccessValue::Nothing, |url| AccessValue::Words(url.to_string()));
                    AccessNode { rect, value, takes_keys, link: Some(link), ..self.part(id, node, parent, AccessRole::Link, name) }
                }
                Tap::Task(_) => continue,
            };
            self.nodes.push(link);
        }
    }

    fn url_of<'w>(&'w self, node: NodeId, words: RichStr<'w>, link: LinkId) -> Option<&'w str> {
        words.link_url(link).or_else(|| self.page.documents.iter().find(|view| view.node == node)?.link_url(link))
    }

    /// A part of the text of `node`: no box of its own.
    fn part(&self, id: AccessId, node: NodeId, parent: usize, role: AccessRole, name: String) -> AccessNode {
        AccessNode {
            id,
            node,
            parent: Some(parent),
            role,
            name,
            value: AccessValue::Nothing,
            rect: self.rects[node.index()],
            is_disabled: self.rt.disabled(self.page, node),
            takes_keys: false,
            is_on: None,
            is_picked: None,
            is_open: None,
            takes_many: false,
            level: None,
            place: None,
            keys: String::new(),
            lines: Vec::new(),
            caret: None,
            link: None,
        }
    }

    fn part_id(&self, node: NodeId, part: (u32, u32, u32)) -> AccessId {
        use std::hash::{Hash as _, Hasher as _};
        let mut id = std::hash::DefaultHasher::new();
        (self.rt.lasting_id(self.page, node), part).hash(&mut id);
        AccessId(id.finish())
    }
}

/// The place of the letter `letter` of the text `lines` are, from its start.
fn point_of(lines: &[AccessLine], letter: usize) -> Option<AccessPoint> {
    let mut before: usize = 0;
    for (line, AccessLine { text, .. }) in lines.iter().enumerate() {
        let letters: usize = text.chars().count();
        let is_last: bool = line + 1 == lines.len();
        if letter < before + letters || (is_last && letter == before + letters) {
            let byte: usize = text.char_indices().nth(letter - before).map_or(text.len(), |(at, _)| at);
            return Some(AccessPoint { line, byte });
        }
        before += letters;
    }
    None
}

