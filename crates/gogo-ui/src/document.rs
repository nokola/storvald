//! A long text shown a few blocks at a time: the `Document` kind
//! (docs/todo-richtext.md, RT7).
//!
//! Needed because a Label lays its whole text out before its first line
//! shows: a Markdown file of 1 MB laid out whole holds about 40 MB, one of
//! 10 MB about 400 MB. A Document keeps its text as blocks (`Blocks`),
//! lays out only the blocks near its view, and guesses the height of the
//! others from their letters and its width.
//!
//! What a Document shows is kept on its page (`Page::documents`), as a
//! Surface's commands are: the draw and a press read it there. The running
//! program reads a new text before the layout (`Runtime::read_documents`)
//! and lays out the blocks in view after it (`Runtime::lay_out_documents`).
//!
//! Its selection is two places in the text code wrote (`SourceByte`). A
//! press or a drag asks for one (`SelectAsk`); the next frame's lay-out
//! finds the letter under it in the blocks it shows (`DocumentView::
//! resolve`) and marks the selected words (`DocumentView::mark`).

pub(crate) mod edit;
pub(crate) mod color_bars;
mod letter_widths;
mod link;
mod pieces;
mod tops;

use std::cell::Cell;
use std::cmp::Ordering;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::Arc;

use crate::blocks::{BlockKind, Blocks, PictureLooks, SourceByte, SourceMap, number_text};
use crate::text_template::{BulletItem, CodeBlock, TemplateOf, TextPlace, TextTemplate};
use crate::document::letter_widths::LetterWidths;
use crate::document::tops::{BlockTops, FarEpx};
use crate::draw::{Draw, Side, TextAlign};
use crate::font_style::StyledFiles;
use crate::input::SEL_HANDLE_EPX;
use crate::layout::{CodeLook, FoundPicture, Lay, ShownRich, TextMeasure};
use crate::page::{Color_Straight_Srgb_4xU8_RGBA, NO_STR, NodeId, Page, PropKey, RichId, StrId};
use crate::rich::{FormatId, LINE_BOX_LETTER, LineBox, LinkId, NO_RICH, RichStr, RichText};
use crate::runtime::{Resolved, TapPlace};
use crate::syntax::{LineState, Syntax};
use crate::tree::{RowBlock, TextPlaced};
use crate::units::{EdgesEpx, Epx, PointEpx, RectEpx, SizeEpx};

/// How far an item of a list moves in for each list it is in, in ems of
/// the Document's font size, when its text theme writes no `indent=`: its
/// bullet or its number sits in that room.
pub(crate) const LIST_INDENT_EM: f32 = 1.6;

/// The room between an item's bullet or number and its words, in ems.
const MARKER_GAP_EM: f32 = 0.4;

/// The room between a line's number and its words, in ems
/// (`line_numbers=true`).
const LINE_NUMBER_GAP_EM: f32 = 1.2;

/// How much of the text's color a line's number takes, out of 255: dim
/// beside the words, on a light page and a dark one.
const LINE_NUMBER_SHARE: u32 = 115;

/// How thick the frame is around a bracket the caret is at and the one it
/// belongs to.
const BRACKET_FRAME: Epx = Epx(1.0);

/// How far a quote's words move in for each quote they are in, in ems.
const QUOTE_INDENT_EM: f32 = 1.0;

/// The width of a quote's bar, when its text theme writes none.
const QUOTE_BAR: Epx = Epx(3.0);

/// The room around a block of code's lines, inside its plate, when its
/// text theme writes none.
const CODE_PAD: Epx = Epx(8.0);

/// The corners of a block of code's plate, when its text theme writes
/// none.
const CODE_CORNER: Epx = Epx(4.0);

/// The height of a rule, when its text theme writes none.
const RULE_HEIGHT: Epx = Epx(1.0);

/// The room between two blocks when the text theme writes no `spacing=`,
/// and between a Document's statics and its text when the Document
/// writes none, in ems.
pub(crate) const SPACING_EM: f32 = 0.75;

/// An item's bullet when its text theme writes no `bullet=`.
pub(crate) const BULLET: &str = "•";

/// A letter's width, in ems, for the height of a block not laid out yet,
/// guessed from its letters.
const GUESS_LETTER_EM: f32 = 0.5;

/// The width that lines which do not fold are laid out in: wider than any.
pub(crate) const UNFOLDED_WIDTH: Epx = Epx(1.0e7);

/// How many lines out of view one frame lays out to find the widest one
/// (`settle_widest`).
///
/// Needed as a limit: in a text whose guesses are all too wide (letters of a
/// script that `LetterWidths` does not know), each line laid out makes room for
/// the next guess.
const WIDEST_ROUNDS: usize = 8;

/// No further line is laid out for that once those hold this many letters.
///
/// Needed for a megabyte in one line, whose rows hold 4,000 letters each:
/// eight of them a typed letter made each letter 8 ms late.
const WIDEST_LETTERS: usize = 2_000;

/// The room that stays in view beside a caret, or beside a place code selects,
/// in ems.
///
/// Needed so a person sees the letters they type towards.
const ROOM_BESIDE_EM: f32 = 2.0;

/// A line's height, in ems, for a guessed height.
const GUESS_LINE_EM: f32 = 1.25;

/// How much of the view's height above it and below it is laid out with
/// it.
///
/// Needed so a scroll of half a view shows blocks already laid out, and a
/// guessed height is corrected before its block comes into view.
const AROUND_VIEW: f32 = 0.5;

/// How many times one frame lays out the blocks in view again after it
/// corrected a guess.
///
/// Needed because a corrected height moves the blocks under it: blocks
/// that were below the view can come into it. Each round lays out at most
/// what a view and a half holds, so a few rounds settle any view.
const LAY_OUT_ROUNDS: usize = 4;

/// How near the end of its range a Document's offset counts as at its
/// end: a scroll bar dragged to the bottom lands within it.
const END_SLACK: Epx = Epx(0.5);

/// How many rows stay in view beyond a caret that a key moved to another row,
/// on the side it moves to.
///
/// Needed so a person who goes through a text with the arrows reads on before
/// the caret comes to the view's edge.
const ROWS_BEYOND_CARET: f32 = 4.0;

/// How much of the text's color a quote's bar and a rule keep, of 255.
const LINE_SHARE: u32 = 77;

/// A heading's size against the Document's, as gogo's formats make it
/// (`MarkdownFormats::new`), for a guessed height.
const HEADING_RATIOS: [f32; 6] = [2.0, 1.5, 1.17, 1.0, 0.83, 0.67];

/// A shown block's marks when it has none (`ShownBlock::marked`).
const NOT_MARKED: (u32, u32) = (u32::MAX, u32::MAX);

/// A shown block's highlight stamp when its rectangles were never made
/// (`ShownBlock::lit_stamp`).
const NOT_LIT: u32 = u32::MAX;

/// How much a press selects: a letter's place (a click), a word (a double
/// click, a long press) or a block (a triple click).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SelectUnit {
    Letter,
    Word,
    Block,
}

/// What a press, a drag or a key asked of a Document's selection, kept
/// until the next frame's lay-out finds the letters (`DocumentView::
/// resolve`). A place is in the Document's own space: from its top-left.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SelectAsk {
    /// A press at `at`: selects what `unit` selects there, or, when
    /// `is_extending` (a shift click), moves the selection's end there.
    /// `has_handles`: a finger's selection, with two handles to drag.
    /// `carets`: what an editable Document's carets do.
    Press { at: PointEpx, unit: SelectUnit, is_extending: bool, has_handles: bool, carets: PressCarets },
    /// A drag to `at`: the selection's end follows it, by its unit.
    Drag { at: PointEpx },
    /// A handle taken: its end moves with the drags that follow, a letter
    /// at a time; `is_end` the selection's end, else its start.
    Grab { is_end: bool },
    /// The whole text (Ctrl+A, the edit bar's All).
    All,
    /// Nothing selected (a tap on the text, the back key).
    Drop,
    /// A Menu opened at `at`, a right click there: the caret goes there, and
    /// words that are selected under it stay selected. Nothing in a Document
    /// that has no caret.
    Menu { at: PointEpx },
    /// The text between two places, as code asked (`Runtime::select_places`).
    Places { start: SourceByte, end: SourceByte },
}

/// What a press does with the carets of a Document that is typed in
/// (`editable=true`); any other Document has none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum PressCarets {
    /// One caret, where the press is.
    #[default]
    One,
    /// A caret more there, or one less on one there is. Its drag selects from
    /// there in the row of the press, and makes a box in another row (Alt).
    AnotherOrBox,
    /// A caret more there, or one less on one there is. Its drag selects from
    /// there, over as many rows as it goes (Ctrl and Alt).
    Another,
    /// A box of carets, a row each, from the caret there is to the press
    /// and to wherever its drag goes (Shift and Alt).
    Box,
}

/// A Document's selection: places in the text code wrote.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Selection {
    /// What the press that started it selected: a word's or a block's ends
    /// for a double or a triple click; for a click, a letter's place as a
    /// start and as an end, which differ where marks sit between two
    /// pieces of words (`SourceMap::source_at`).
    anchor: (SourceByte, SourceByte),
    /// What the drag selects where it is now, in the same unit.
    focus: (SourceByte, SourceByte),
    unit: SelectUnit,
    /// A finger made it: two handles show at its ends.
    pub(crate) has_handles: bool,
}

impl Selection {
    /// Its start and its end: from the anchor to as far as the focus
    /// reaches, either way.
    pub(crate) fn range(&self) -> (SourceByte, SourceByte) {
        if self.focus.0 >= self.anchor.0 { (self.anchor.0, self.anchor.1.max(self.focus.1)) } else { (self.focus.0, self.anchor.1) }
    }

    /// The same selection in a text that changed: `moved` says where a place
    /// is now.
    ///
    /// Returns `None` when `moved` knows one of its places no more.
    #[cfg(feature = "markdown")]
    pub(crate) fn moved(self, moved: impl Fn(SourceByte) -> Option<SourceByte>) -> Option<Selection> {
        let both = |(start, end): (SourceByte, SourceByte)| Some((moved(start)?, moved(end)?));
        Some(Selection { anchor: both(self.anchor)?, focus: both(self.focus)?, ..self })
    }
}

/// What a Document's blocks' heights depend on, besides their words:
/// another width, font, size, room between blocks, room in a block of
/// code, rule or room for a list's bullets lays every block out again.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Measure {
    /// The width of the text: the Document's inside, less a scroll bar's
    /// lane; `UNFOLDED_WIDTH` for lines that do not fold, so another width of
    /// the Document lays none of them out again.
    pub(crate) width: Epx,
    pub(crate) font_size: Epx,
    pub(crate) font: StrId,
    /// The room between two blocks.
    pub(crate) spacing: Epx,
    /// The room around a block of code's lines, inside its plate.
    pub(crate) code_pad: Epx,
    /// How large a block of code's letters are (`BlockLooks::code_font_size`).
    pub(crate) code_font_size: Option<Epx>,
    pub(crate) rule_height: Epx,
    /// How far an item of a list moves in for each list it is in.
    pub(crate) list_indent: Epx,
    /// The room around a table cell's words, inside its lines.
    pub(crate) table_pad: Epx,
    /// How much larger than written the Document shows (`zoom=`). The lengths
    /// above are at it; what the words' formats and the looks say is not.
    pub(crate) zoom: f32,
}

impl Measure {
    /// Before the first frame: no height was laid out for it.
    const NONE: Measure = Measure { width: Epx(-1.0), font_size: Epx(0.0), font: NO_STR, spacing: Epx(0.0), code_pad: Epx(0.0), code_font_size: None, rule_height: Epx(0.0), list_indent: Epx(0.0), table_pad: Epx(0.0), zoom: 1.0 };

    /// The measures of the text of Document `node`, whose blocks look as
    /// `looks` says, laid out `width` wide: its font and size, the room
    /// between its blocks and in them.
    ///
    /// Needed so its view and a layout that asks how tall its words are
    /// (`hug_height`) lay its blocks out alike.
    pub(crate) fn of(page: &Page, res: &Resolved, node: NodeId, looks: &BlockLooks, width: Epx) -> Measure {
        let font_size: Epx = res.text_size(page, node);
        let zoom: f32 = res.zoom_of(node);
        Measure {
            width,
            font_size,
            font: res.font(page, node).unwrap_or(NO_STR),
            spacing: looks.spacing.map_or(font_size * SPACING_EM, |spacing| spacing * zoom),
            code_pad: looks.code_pad * zoom,
            code_font_size: looks.code_font_size.map(|size| size * zoom),
            rule_height: looks.rule_height * zoom,
            list_indent: looks.list_indent.map_or(font_size * LIST_INDENT_EM, |indent| indent * zoom),
            table_pad: looks.table.padding.map_or(font_size * TABLE_PAD_EM, |padding| padding * zoom),
            zoom,
        }
    }

    /// How far a block of `kind` moves in from the text's left, its plate
    /// too, for the `lists` around it: as far as the words of the item it
    /// belongs to. `lists`: how many lists deep that item is
    /// (`Blocks::lists_around`).
    fn list_room(&self, kind: BlockKind, lists: u8) -> Epx {
        match kind {
            // An item's own words move in by its own depth, and a table's
            // columns take the text's whole width.
            BlockKind::ListItem { .. } | BlockKind::TableRow { .. } => Epx::ZERO,
            _ => self.list_indent * f32::from(lists),
        }
    }

    /// How far a block of `kind`'s words move in from the text's left.
    fn indent(&self, kind: BlockKind, lists: u8) -> Epx {
        self.list_room(kind, lists) + match kind {
            BlockKind::ListItem { depth, .. } => self.list_indent * f32::from(depth.max(1)),
            BlockKind::Quote(depth) => self.font_size * QUOTE_INDENT_EM * f32::from(depth.max(1)),
            BlockKind::Code => self.code_pad,
            BlockKind::Paragraph | BlockKind::Heading(_) | BlockKind::Rule | BlockKind::Line | BlockKind::Picture | BlockKind::TableRow { .. } => Epx::ZERO,
        }
    }

    /// How the words of blocks of code show, for a layout of the boxes of their
    /// templates.
    fn code_look(&self) -> CodeLook {
        CodeLook { font_size: self.font_size, font: self.font, zoom: self.zoom, is_folded: self.is_folded() }
    }

    /// How thick a table's lines are.
    fn table_border(&self) -> Epx {
        TABLE_BORDER * self.zoom
    }

    /// Whether a line too long for the text's width goes on in the next row.
    pub(crate) fn is_folded(&self) -> bool {
        self.width < UNFOLDED_WIDTH
    }

    /// The width a block of `kind`'s words have: a block of code's, all that is
    /// inside its plate, which is also as wide as its template's boxes are.
    ///
    /// Needed on the measures, not on a view: a layout asks a Document
    /// that hugs its words how tall they are at the width it offers
    /// (`hug_height`), before its view laid them out at any width.
    pub(crate) fn words_width(&self, kind: BlockKind, lists: u8) -> Epx {
        let right: Epx = if kind == BlockKind::Code { self.code_pad } else { Epx::ZERO };
        (self.width - self.indent(kind, lists) - right).max(Epx(1.0))
    }
}

/// The looks of a Document's blocks besides their words' formats: its
/// text theme's (`text_theme Reader { code_block background=#222 }`),
/// else gogo's.
///
/// Needed apart from the words' formats: a block of code's plate, a
/// quote's bar, a rule and a list's bullet are drawn beside the words, and
/// some of them change the blocks' heights (`Measure`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlockLooks {
    /// The room between two blocks; `None` for `SPACING_EM` of the font
    /// size.
    pub(crate) spacing: Option<Epx>,
    /// A block of code's plate: `code_block background=`, else the
    /// background of code's words (`MarkdownFormats::code`); `None` for
    /// no plate.
    pub(crate) code_plate: Option<Color_Straight_Srgb_4xU8_RGBA>,
    pub(crate) code_corner: Epx,
    /// The room around a block of code's lines, inside its plate.
    pub(crate) code_pad: Epx,
    /// How large a block of code's letters are; `None` for the size code has
    /// in a line of words (`MarkdownFormats::code`).
    pub(crate) code_font_size: Option<Epx>,
    /// `None` for the text's color, dimmer (`LINE_SHARE`).
    pub(crate) quote_bar: Option<Color_Straight_Srgb_4xU8_RGBA>,
    pub(crate) quote_bar_width: Epx,
    /// `None` for the text's color, dimmer (`LINE_SHARE`).
    pub(crate) rule: Option<Color_Straight_Srgb_4xU8_RGBA>,
    pub(crate) rule_height: Epx,
    /// How far an item of a list moves in for each list it is in; `None`
    /// for `LIST_INDENT_EM` of the font size.
    pub(crate) list_indent: Option<Epx>,
    /// The letters before an item of a list with no number; `NO_STR` for
    /// `BULLET`.
    pub(crate) bullet: StrId,
    /// How its pictures show: their size, corners, and where one alone in
    /// its paragraph sits.
    pub(crate) picture: PictureLooks,
    /// How its tables show: their lines, their head row's plate, the room
    /// in a cell.
    pub(crate) table: TableLooks,
}

impl BlockLooks {
    /// gogo's looks, for a Document whose text theme writes none.
    pub(crate) const GOGO: BlockLooks = BlockLooks { spacing: None, code_plate: None, code_corner: CODE_CORNER, code_pad: CODE_PAD, code_font_size: None, quote_bar: None, quote_bar_width: QUOTE_BAR, rule: None, rule_height: RULE_HEIGHT, list_indent: None, bullet: NO_STR, picture: PictureLooks::GOGO, table: TableLooks::GOGO };
}

/// How a Document's tables show: a text theme's `table` line
/// (`text_theme Reader { table border_color=#CCC, padding=8 }`), else
/// gogo's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct TableLooks {
    /// The lines between and around the cells; `None` for the text's
    /// color, dimmer (`LINE_SHARE`).
    pub(crate) border: Option<Color_Straight_Srgb_4xU8_RGBA>,
    /// Behind the cells of the head row; `None` for nothing.
    pub(crate) header_background: Option<Color_Straight_Srgb_4xU8_RGBA>,
    /// The room around a cell's words, inside its lines; `None` for
    /// `TABLE_PAD_EM` of the font size.
    pub(crate) padding: Option<Epx>,
}

impl TableLooks {
    pub(crate) const GOGO: TableLooks = TableLooks { border: None, header_background: None, padding: None };
}

/// How thick a table's lines are.
const TABLE_BORDER: Epx = Epx(1.0);

/// The room around a table cell's words, in ems of the font size, when
/// the text theme writes none.
pub(crate) const TABLE_PAD_EM: f32 = 0.35;

/// A table's columns not worked out yet (`DocumentView::columns`).
const NO_COLUMNS: (u32, u32) = (u32::MAX, u32::MAX);

/// Where a Document stands this frame, for its blocks' lay-out
/// (`DocumentView::lay_out`).
pub(crate) struct ViewPlace<'a> {
    pub(crate) measure: Measure,
    /// The Checks of the text's tasks: the box of task `i` holds Check
    /// `i` (docs/todo-richtext.md RT25). Empty: each task shows the box
    /// gogo draws.
    pub(crate) task_checks: &'a [NodeId],
    /// The Document's font, by its key, for a run whose format has none.
    pub(crate) font: Option<&'a str>,
    /// The letters before an item of a list with no number
    /// (`BlockLooks::bullet`).
    pub(crate) bullet: &'a str,
    /// The row of the caret that this lay-out brings into view, for a text
    /// that is typed in; `None` when nothing moved it.
    pub(crate) caret: Option<edit::CaretRow>,
    /// How far down the view moves first: Page Down moves it with the
    /// caret. Below 0 for up.
    pub(crate) moves_by: Epx,
    /// The folder its pictures' relative paths are read against
    /// (`Runtime::set_markdown_in`).
    pub(crate) folder: Option<&'a Path>,
    /// The room for the text in the Document's inside, right of its lines'
    /// numbers: how much of it shows.
    pub(crate) view_width: Epx,
    pub(crate) view_height: Epx,
    /// The room over the view and under it that the Document draws in too:
    /// its `padding=`.
    ///
    /// Needed because a block may lie there whole: in a chat that ends 56 over
    /// its foot, the last message went as soon as the person scrolled back.
    pub(crate) room_above: Epx,
    pub(crate) room_below: Epx,
    /// How far across and down the view what shows stays where it is when the
    /// text is laid out anew: under the mouse while the Document zooms, else 0,
    /// its top left.
    pub(crate) keeps_at: PointEpx,
    /// How far the Document's content moved left and up.
    pub(crate) scroll: PointEpx,
    /// The text scrolls on past its end (`scroll_past_end=true`).
    pub(crate) scrolls_past_end: bool,
    /// Where the text starts below the top of the content: under the
    /// Document's statics.
    pub(crate) text_top: Epx,
    /// Each line of plain text shows its number (`line_numbers=true`).
    pub(crate) is_numbered: bool,
}

/// A `template` of a Document, as its view uses it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ViewTemplate {
    /// The `repeat` the build made of it, and its hidden row.
    pub(crate) repeat: NodeId,
    pub(crate) row: NodeId,
    pub(crate) of: TemplateOf,
    /// What `for_type=` says; `None` for what the others leave.
    for_type: Option<Box<str>>,
    /// The language that word colors as (`Syntax::of_tag`), for a block of
    /// code.
    syntax: Syntax,
    /// How wide the file says a bullet is (`template Bullet width=72`), as
    /// written. `None`: as wide as the list's room for a bullet.
    bullet_width: Option<Epx>,
}

impl ViewTemplate {
    pub(crate) fn new(template: &TextTemplate, row: NodeId, for_type: Option<&str>, bullet_width: Option<Epx>) -> ViewTemplate {
        let syntax: Syntax = for_type.filter(|_| template.of == TemplateOf::CodeBlock).map_or(Syntax::None, Syntax::of_tag);
        ViewTemplate { repeat: template.repeat, row, of: template.of, for_type: for_type.map(Box::from), syntax, bullet_width }
    }

    /// The one of `templates` for a block of code in `language`: for that
    /// word, else for another word of the same language (`sh` and `bash`),
    /// else the one with no `for_type=`.
    ///
    /// Returns its place among them.
    fn place_for_code(templates: &[ViewTemplate], language: &str) -> Option<u8> {
        let of_code = |is_it: &dyn Fn(&ViewTemplate) -> bool| templates.iter().position(|template| template.of == TemplateOf::CodeBlock && is_it(template));
        let syntax: Syntax = Syntax::of_tag(language);
        let of_word = || of_code(&|template| template.for_type.as_deref().is_some_and(|word| word.eq_ignore_ascii_case(language)));
        let of_language = || of_code(&|template| syntax != Syntax::None && template.syntax == syntax);
        let of_the_rest = || of_code(&|template| template.for_type.is_none());
        of_word().or_else(of_language).or_else(of_the_rest).map(|place| place as u8)
    }

    /// The one of `templates` for a bullet called `name`, or for a plain one.
    ///
    /// Returns its place among them.
    fn place_for_bullet(templates: &[ViewTemplate], name: Option<&str>) -> Option<u8> {
        templates.iter().position(|template| template.of == TemplateOf::Bullet && template.for_type.as_deref() == name).map(|place| place as u8)
    }
}

/// A block in view that has a template (`DocumentView::shown_templates`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShownTemplate {
    /// The block's place among all blocks.
    pub(crate) block: usize,
    /// The template's place among `DocumentView::templates`.
    pub(crate) template: usize,
    /// Where the template's boxes lie, from the text's left and `shown_from`:
    /// the inside of a block of code's plate, or the room of an item's bullet,
    /// one line high.
    pub(crate) room: RectEpx,
    /// The block's words (`ShownBlock::rich`).
    pub(crate) rich: RichId,
}

/// Where the boxes of a template put a block of code.
#[derive(Clone, Copy, Debug)]
struct CodePlace {
    /// The block's place among all blocks.
    block: u32,
    /// Where its lines go, from the boxes' top left (`Kind::CodeLines`); `None`
    /// for a block that does not show them.
    lines: Option<RectEpx>,
}

/// Where `DocumentView::settle` put the text, for `DocumentView::show_settled`.
pub(crate) struct Settled {
    /// What of the text is at the view's top.
    top: FarEpx,
    /// The Document's offset that has it there, down.
    scroll: Epx,
    is_changed: bool,
    /// The text was read again since the last frame, and every block's words
    /// are written again.
    is_read: bool,
    /// The text is laid out for another width, font or size than before.
    is_measure_new: bool,
}

/// What `DocumentView::show_settled` did.
pub(crate) struct LaidOut {
    /// The offset that keeps what shows at the top of the view where it
    /// was, after guessed heights above it were corrected, and that shows the
    /// caret a key moved.
    pub(crate) scroll: PointEpx,
    /// The blocks shown, or where they sit, changed: the Document is
    /// drawn again.
    pub(crate) is_changed: bool,
}

/// A block in a Document's view, as drawn: a whole block, or a cell of a
/// table row, each cell on its own.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ShownBlock {
    pub(crate) index: u32,
    pub(crate) kind: BlockKind,
    /// The block's words, in a rich text of the page's
    /// (`Page::rich_texts`).
    pub(crate) rich: RichId,
    /// An item's bullet or number, in a rich text of the page's;
    /// `NO_RICH` for every other block.
    pub(crate) marker: RichId,
    /// Where the words sit, from the text's top-left.
    pub(crate) words: RectEpx,
    /// Whether the words are drawn: not those of a block of code whose template
    /// has no `CodeLines`. A screen reader says them all the same.
    pub(crate) has_words: bool,
    /// The whole block: a block of code's plate, the height of a quote's
    /// bars, a rule.
    pub(crate) plate: RectEpx,
    /// Its selected words' rectangles, from its words' top-left: these of
    /// `DocumentView::marks`.
    marks: (u32, u32),
    /// The bytes of its words the marks were made for; `NOT_MARKED` when
    /// none were.
    marked: (u32, u32),
    /// Its highlighted words' rectangles, from its words' top-left: these
    /// of `DocumentView::lit`.
    lit: (u32, u32),
    /// The `DocumentView::highlight_stamp` they were made for; `NOT_LIT`
    /// when none were.
    lit_stamp: u32,
    /// The bars under its colors: these of `DocumentView::bars`;
    /// `color_bars::NOT_PLACED` before they are found.
    bars: (u32, u32),
    /// Its bytes of its block's letters, from the block's start: all of
    /// them, or a table cell's.
    letters: (u32, u32),
    /// Where its words sit across their width: a table cell's as its
    /// column says, a picture alone in its paragraph as its text theme
    /// says.
    halign: TextAlign,
}

/// What a Document shows, and where, kept between frames on its page.
#[derive(Clone, Debug)]
pub(crate) struct DocumentView {
    pub(crate) node: NodeId,
    pub(crate) blocks: Blocks,
    /// The blocks the read before made: a block the new read left as it
    /// was keeps its laid-out height.
    before: Blocks,
    /// Each block's height, laid out or guessed, and where it starts. Stale
    /// after a read, until the next lay-out (`is_guess_owed`).
    tops: BlockTops,
    /// Whether each block's height was laid out for `measure`, not
    /// guessed.
    is_laid_out: Vec<bool>,
    /// How wide each line is, laid out or guessed; empty for a text that folds.
    widths: Vec<Epx>,
    /// The widest line, and how wide the text is by it: no line is wider, and
    /// that one is narrower by a digit at most.
    widest: (usize, Epx),
    /// `widest` is to be looked for among all of `widths`: its line got
    /// narrower than that, or went.
    is_widest_owed: bool,
    /// How high a row is, and how wide each letter, in a text that does not
    /// fold: what lines not laid out are guessed from.
    row_height: Epx,
    letters: Option<LetterWidths>,
    /// What the laid-out heights were laid out for.
    measure: Measure,
    /// The heights not laid out are owed a guess: after a read, or for
    /// another `measure`.
    is_guess_owed: bool,
    /// The blocks were read again since the last lay-out: every shown
    /// block's words are written again.
    is_read: bool,
    /// Lines were read again in their places (`edit::splice`) since the last
    /// lay-out: the shown blocks' words are written already, but for theirs.
    is_spliced: bool,
    /// The block at the top of the view when the text was read again, where
    /// it is among the new blocks, and its top among the old ones; `None`
    /// when the read moved it nowhere, or it is gone.
    moved: Option<(usize, FarEpx)>,
    /// `ViewPlace::text_top` of the last lay-out.
    text_top: Epx,
    /// `ViewPlace::view_height` of the last lay-out.
    view_height: Epx,
    /// The places of the text, from one to another, that the next lay-out brings
    /// into view, a third down from the view's top when they are not in view
    /// already (`Runtime::select_places`).
    pub(crate) reveal: Option<(SourceByte, SourceByte)>,
    /// The block the next lay-out puts at the view's top, and how much of it
    /// is over that edge, 0 to 1 (`Runtime::set_place_at_top`).
    pub(crate) top_block: Option<(usize, f32)>,
    /// What shows stays where it is in the next lay-out, also at the text's
    /// end (`Runtime::keep_view_still`).
    pub(crate) is_still: bool,
    /// The looks of its blocks this frame (`Runtime::read_documents`).
    pub(crate) looks: BlockLooks,
    /// The files of bold and italic words in the Document's font family; each
    /// block's words are written with them.
    styled_files: Option<Arc<StyledFiles>>,
    /// The Document's `template` lines; `None` until they are read from the
    /// page.
    templates: Option<Vec<ViewTemplate>>,
    /// Each block with a template: the block, and the template's place among
    /// `templates`, in the order of the text.
    template_blocks: Vec<(u32, u8)>,
    /// The names of its bullets, for the reader of its text
    /// (`MarkdownFormats::bullets`).
    #[cfg(feature = "markdown")]
    pub(crate) bullet_names: Option<std::sync::Arc<[Box<str>]>>,
    /// How high a line of the text is: as high as the room of an item's bullet.
    /// 0 with no `template Bullet`.
    line_height: Epx,
    /// The blocks of code that have a row of their template by now: the block,
    /// the template's place among `templates`, the row. By the block.
    code_rows: Vec<(u32, u8, NodeId)>,
    /// Where the boxes of their templates put the blocks of code laid out since
    /// one of those boxes last changed (`forget_code_places`). By the block.
    code_places: Vec<CodePlace>,
    /// What the last reads did to the blocks' places: of the blocks that came
    /// after the text's last change, the first one's place before and after
    /// (`Runtime::seat_template_rows`).
    blocks_moved: Vec<(u32, u32)>,
    /// Counts the reads of the text, from 1.
    pub(crate) text_serial: u64,
    pub(crate) shown: Vec<ShownBlock>,
    /// `shown` of the frame before, kept so a frame allocates nothing.
    shown_before: Vec<ShownBlock>,
    /// The page's rich texts this Document used and no block shows now.
    free: Vec<RichId>,
    /// Where each run of the shown blocks' words sits, from the text's
    /// top-left, and what a press there presses: a link's words, and the
    /// other words that keep a finger's reach off them.
    pub(crate) taps: Vec<TapPlace>,
    /// The letters code made a link (`Runtime::link_place`), and whether they
    /// are to be found among the shown blocks; they are the first `link_taps`
    /// of `taps`.
    link: Option<(SourceByte, SourceByte, LinkId)>,
    is_link_owed: bool,
    link_taps: usize,
    /// Where the shown blocks' tasks' Checks sit, each from the top left
    /// of its block's words (`place_tasks`).
    pub(crate) task_places: Vec<(NodeId, RectEpx)>,
    /// The top left of the words of each of `task_places`' blocks, in
    /// the space a shown block's words are in.
    ///
    /// Needed apart from the place: a renderer rounds a block's corner
    /// to a whole pixel, and the Check is placed from that rounded
    /// corner (`TextMeasure::on_pixel`), as the block's letters are.
    pub(crate) task_blocks: Vec<PointEpx>,
    /// Which of the text's tasks those are, `start..end`.
    pub(crate) task_range: (u32, u32),
    /// The Checks the blocks were written with (`ViewPlace::task_checks`):
    /// the first and how many. Others write every shown block again.
    task_checks_key: (NodeId, usize),
    /// Counts the times `taps` was made again: part of the key of the
    /// page's press places (`Runtime::place_taps`).
    pub(crate) taps_serial: u64,
    /// Where the text's top-left sits in the Document's own space, with
    /// its content at offset 0: inside its padding and border, under its
    /// statics, right of its lines' numbers.
    pub(crate) text_origin: PointEpx,
    /// The room left of the text that its lines' numbers take
    /// (`line_numbers=true`); 0 without them.
    pub(crate) gutter: Epx,
    /// The digits and the font size `gutter` was measured for.
    gutter_for: (usize, Epx),
    /// The shown blocks' markers are lines' numbers: shown blocks are
    /// written again when it turns.
    is_numbered: bool,
    /// The offset the shown blocks were placed for: the draw reads this,
    /// not the look's offset, which learns of a correction a frame later.
    pub(crate) scroll: Epx,
    /// Where the places of the shown blocks are counted from, below the text's
    /// top (`FarEpx::part_start`): their words, marks, carets and links.
    shown_from: FarEpx,
    /// How far left the lines moved, as `scroll` is how far up; 0 for a text
    /// that folds. The lines' numbers and the Document's statics do not move.
    pub(crate) sideways: Epx,
    /// How far left the lines can move: until the end of the widest one is at
    /// the right of the view.
    pub(crate) sideways_range: Epx,
    /// `ViewPlace::view_width` of the last lay-out.
    view_width: Epx,
    /// How far the content can move up: to `words_end`, and on with
    /// `scroll_past_end=true` (`range_for`).
    pub(crate) scroll_range: Epx,
    /// The offset that has the text's last words at the bottom of the view; 0
    /// for a text that fits its view.
    words_end: FarEpx,
    /// The height of the content: the statics, the room after them, the
    /// text.
    pub(crate) content_height: Epx,
    /// Where each piece of the blocks' words came from in the text code
    /// wrote.
    pub(crate) sources: SourceMap,
    /// The rectangles of the shown blocks' selected words
    /// (`ShownBlock::marks`).
    marks: Vec<RectEpx>,
    /// `marks` of the frame before, kept so a block that stays in view
    /// keeps its marks without asking the text engine again.
    marks_before: Vec<RectEpx>,
    /// The bytes of the blocks' letters the marks were made for: the
    /// selection's, or every selection's of a text that is typed in, in
    /// order.
    pub(crate) marked_for: Vec<(usize, usize)>,
    /// The marks were made for another width or font: each is made again.
    are_marks_stale: bool,
    /// The places code highlighted (`Runtime::highlight_places`): bytes
    /// of the blocks' letters, in order.
    highlights: Vec<(usize, usize)>,
    /// The rectangles of the shown blocks' highlighted words
    /// (`ShownBlock::lit`).
    lit: Vec<RectEpx>,
    /// `lit` of the frame before, kept so a block that stays in view
    /// keeps its rectangles without asking the text engine again.
    lit_before: Vec<RectEpx>,
    /// Counts each change of `highlights` and of the width or font: a
    /// shown block whose rectangles carry another count makes them again.
    highlight_stamp: u32,
    /// The `highlight_stamp` that `lit` was made for.
    lit_stamp: u32,
    /// What tells the colors of the lines (`Runtime::show_colors`).
    colors: Option<color_bars::LineColors>,
    /// The bars under the shown lines' colors, each with its color, from its
    /// words' top-left (`ShownBlock::bars`).
    bars: Vec<(RectEpx, Color_Straight_Srgb_4xU8_RGBA)>,
    /// `bars` of the frame before, as `marks_before`.
    bars_before: Vec<(RectEpx, Color_Straight_Srgb_4xU8_RGBA)>,
    /// A block written since the last `pictures_landed` had a picture
    /// still loading. A `Cell`: blocks are written through a shared
    /// reference.
    saw_loading: Cell<bool>,
    /// Where the selection's handles hang from, from the text's top-left:
    /// the bottom of its first letter and of its last; `None` for an end
    /// not in view, or when the selection has no handles.
    handles: [Option<PointEpx>; 2],
    /// Each table's columns, by its place among the tables: these of
    /// `column_places`, `NO_COLUMNS` until worked out for `measure`.
    ///
    /// Needed apart from the rows' heights: every row of a table takes
    /// its columns from all its rows' words, worked out once.
    columns: Vec<(u32, u32)>,
    /// Each worked-out column's words' left, from the text's left, and
    /// width.
    column_places: Vec<(Epx, Epx)>,
    /// `columns` and `column_places` of the read before, kept so a read
    /// allocates nothing (`keep_same_tables`).
    columns_before: Vec<(u32, u32)>,
    column_places_before: Vec<(Epx, Epx)>,
    /// The carets in view of a text that is typed in, from the text's
    /// top-left.
    carets: Vec<RectEpx>,
    /// The blocks in view that are lines with a caret that selects nothing,
    /// in order: each part of a line cut in pieces.
    caret_lines: Vec<u32>,
    /// The brackets in view that the carets stand at, and those they belong
    /// to, from the text's top-left.
    brackets: Vec<RectEpx>,
    /// The line under the letters being composed, from the text's top-left:
    /// one rectangle for each row they are in.
    composed: Vec<RectEpx>,
    /// The caret added last, when it is in view: where a window shows the
    /// list of choices for the letters being composed.
    newest_caret: Option<RectEpx>,
    /// The row that caret was in when it was last in view. A key that moved it
    /// to another row since then moves the view earlier (`room_beyond`).
    newest_caret_row: Option<edit::CaretRow>,
    /// Where an edit's lines came from, beside `before`, which holds their
    /// words meanwhile (`edit::splice`).
    fresh_sources: SourceMap,
}

impl DocumentView {
    pub(crate) fn new(node: NodeId) -> DocumentView {
        DocumentView {
            node,
            blocks: Blocks::new(),
            before: Blocks::new(),
            tops: BlockTops::default(),
            is_laid_out: Vec::new(),
            widths: Vec::new(),
            widest: (0, Epx::ZERO),
            is_widest_owed: false,
            row_height: Epx::ZERO,
            letters: None,
            measure: Measure::NONE,
            is_guess_owed: true,
            is_read: true,
            is_spliced: false,
            moved: None,
            text_top: Epx::ZERO,
            view_height: Epx::ZERO,
            reveal: None,
            top_block: None,
            is_still: false,
            looks: BlockLooks::GOGO,
            styled_files: None,
            templates: None,
            template_blocks: Vec::new(),
            #[cfg(feature = "markdown")]
            bullet_names: None,
            line_height: Epx::ZERO,
            code_rows: Vec::new(),
            code_places: Vec::new(),
            blocks_moved: Vec::new(),
            text_serial: 1,
            shown: Vec::new(),
            shown_before: Vec::new(),
            free: Vec::new(),
            taps: Vec::new(),
            link: None,
            is_link_owed: false,
            link_taps: 0,
            task_places: Vec::new(),
            task_blocks: Vec::new(),
            task_range: (0, 0),
            task_checks_key: (crate::page::NO_NODE, 0),
            taps_serial: 0,
            text_origin: PointEpx::ZERO,
            gutter: Epx::ZERO,
            gutter_for: (0, Epx::ZERO),
            is_numbered: false,
            scroll: Epx::ZERO,
            sideways: Epx::ZERO,
            sideways_range: Epx::ZERO,
            view_width: Epx::ZERO,
            scroll_range: Epx::ZERO,
            words_end: FarEpx::ZERO,
            shown_from: FarEpx::ZERO,
            content_height: Epx::ZERO,
            sources: SourceMap::default(),
            marks: Vec::new(),
            marks_before: Vec::new(),
            marked_for: Vec::new(),
            are_marks_stale: false,
            highlights: Vec::new(),
            lit: Vec::new(),
            lit_before: Vec::new(),
            highlight_stamp: 0,
            lit_stamp: 0,
            colors: None,
            bars: Vec::new(),
            bars_before: Vec::new(),
            saw_loading: Cell::new(false),
            handles: [None, None],
            columns: Vec::new(),
            column_places: Vec::new(),
            columns_before: Vec::new(),
            column_places_before: Vec::new(),
            carets: Vec::new(),
            caret_lines: Vec::new(),
            brackets: Vec::new(),
            composed: Vec::new(),
            newest_caret: None,
            newest_caret_row: None,
            fresh_sources: SourceMap::default(),
        }
    }

    /// The view on another page that took this one's place, where the Document
    /// is `node` and `font` the font it was laid out in.
    ///
    /// Needed so a saved `.gogo` file lays out no text again: the blocks, their
    /// heights and where the view is stay. What is of the page before goes: its
    /// rich texts, and the Checks of its tasks. The next lay-out writes the
    /// shown blocks again.
    pub(crate) fn moved_to(mut self, node: NodeId, font: StrId) -> DocumentView {
        self.node = node;
        self.measure.font = font;
        self.shown.clear();
        self.shown_before.clear();
        self.free.clear();
        self.task_places.clear();
        self.task_blocks.clear();
        self.task_checks_key = (crate::page::NO_NODE, 0);
        self.templates = None;
        self
    }

    /// Whether the Document's `template` lines were not read yet.
    pub(crate) fn is_templates_owed(&self) -> bool {
        self.templates.is_none()
    }

    /// Takes the Document's `template` lines, and finds the one of each block.
    pub(crate) fn set_templates(&mut self, templates: Vec<ViewTemplate>) {
        self.templates = Some(templates);
        let before: Vec<(u32, u8)> = std::mem::take(&mut self.template_blocks);
        self.find_template_blocks();
        if self.template_blocks != before {
            self.is_laid_out.iter_mut().for_each(|is_laid_out| *is_laid_out = false);
            self.is_guess_owed = true;
            self.is_read = true;
        }
    }

    /// The Document's `template` lines: those of blocks of code first.
    pub(crate) fn templates(&self) -> &[ViewTemplate] {
        self.templates.as_deref().unwrap_or(&[])
    }

    /// Lists the blocks that have a template (`template_blocks`).
    fn find_template_blocks(&mut self) {
        self.template_blocks.clear();
        let Some(templates) = self.templates.as_deref().filter(|templates| !templates.is_empty()) else { return };
        self.template_blocks.extend(self.blocks.code_blocks().filter_map(|(block, language)| ViewTemplate::place_for_code(templates, language).map(|template| (block as u32, template))));
        let of_plain: Option<u8> = ViewTemplate::place_for_bullet(templates, None);
        let of_bullet = |(block, name): (usize, Option<&str>)| -> Option<(u32, u8)> { if name.is_some() { ViewTemplate::place_for_bullet(templates, name) } else { of_plain }.map(|template| (block as u32, template)) };
        match of_plain {
            // Few items have a name, and every one a plain bullet.
            None => self.template_blocks.extend(self.blocks.named_bullets().map(|(block, name)| (block, Some(name))).filter_map(of_bullet)),
            Some(_) => self.template_blocks.extend(self.blocks.bullets().filter_map(of_bullet)),
        }
        self.template_blocks.sort_unstable();
    }

    /// The place among `templates` of the template that block `index` has.
    fn template_of(&self, index: usize) -> Option<u8> {
        self.template_blocks.binary_search_by_key(&(index as u32), |(block, _)| *block).ok().map(|at| self.template_blocks[at].1)
    }

    /// Whether block `index` has the template at `place` among `templates`.
    pub(crate) fn has_template(&self, index: u32, place: usize) -> bool {
        self.template_of(index as usize).is_some_and(|template| usize::from(template) == place)
    }

    /// Takes which rows of their templates the blocks of code have, from
    /// `text_placed`.
    ///
    /// Needed here too: a block is as tall as its own row, and a layout that
    /// asks a Document how tall it is has the page alone.
    pub(crate) fn set_code_rows(&mut self, text_placed: &[TextPlaced]) {
        self.code_rows.clear();
        for (place, template) in self.templates.iter().flatten().enumerate().filter(|(_, template)| template.of == TemplateOf::CodeBlock) {
            for group in text_placed.iter().filter(|group| group.template == template.row) {
                self.code_rows.extend(group.blocks.iter().zip(&group.nodes).filter(|(of, _)| of.block != RowBlock::NONE).map(|(of, row)| (of.block, place as u8, *row)));
            }
        }
        self.code_rows.sort_unstable_by_key(|(block, ..)| *block);
    }

    /// The boxes that the block of code `index` shows: its own row of its
    /// template, or the template's hidden one before it has any.
    ///
    /// Returns `None` for a block with no template.
    fn code_row(&self, index: usize) -> Option<NodeId> {
        let template: u8 = self.template_of(index).filter(|_| self.blocks.kind(index) == BlockKind::Code)?;
        let first: usize = self.code_rows.partition_point(|(block, ..)| (*block as usize) < index);
        let own = self.code_rows[first..].iter().take_while(|(block, ..)| *block as usize == index).find(|(_, of, _)| *of == template);
        Some(own.map_or(self.templates()[usize::from(template)].row, |(.., row)| *row))
    }

    /// Has the boxes of the blocks of code laid out again.
    ///
    /// Needed once one of them changed: a page that opens under the code makes
    /// its block taller.
    pub(crate) fn forget_code_places(&mut self) {
        self.code_places.clear();
    }

    /// Where the template's boxes put the block of code `index`; `None` for a
    /// block with no template, and before it is laid out.
    fn code_place(&self, index: usize) -> Option<&CodePlace> {
        self.code_places.binary_search_by_key(&(index as u32), |place| place.block).ok().map(|at| &self.code_places[at])
    }

    /// Whether block `index` is a block of code whose boxes were not laid out since
    /// one of a template's boxes last changed.
    fn has_boxes_owed(&self, index: usize) -> bool {
        self.template_of(index).is_some() && self.blocks.kind(index) == BlockKind::Code && self.code_place(index).is_none()
    }

    /// How the words of its blocks of code show, for a layout of their boxes.
    pub(crate) fn code_look(&self) -> CodeLook {
        self.measure.code_look()
    }

    /// What the block of code `index` says and its language, as one number:
    /// another one for another text.
    pub(crate) fn code_key(&self, index: usize) -> u64 {
        let mut hasher: std::hash::DefaultHasher = std::hash::DefaultHasher::new();
        (self.blocks.info_of(index), self.blocks.block(index).1.text()).hash(&mut hasher);
        hasher.finish()
    }

    /// The places that blocks moved to since the last call (`blocks_moved`), each
    /// for a read of the text.
    pub(crate) fn take_moved_blocks(&mut self) -> Vec<(u32, u32)> {
        std::mem::take(&mut self.blocks_moved)
    }

    /// Each block in view that has a template, in the order of the text.
    pub(crate) fn shown_templates(&self) -> impl Iterator<Item = ShownTemplate> + '_ {
        let shown: &[ShownBlock] = if self.template_blocks.is_empty() { &[] } else { &self.shown };
        shown.iter().filter(|shown| matches!(shown.kind, BlockKind::Code | BlockKind::ListItem { .. })).filter_map(|shown| {
            let room: RectEpx = if shown.kind == BlockKind::Code { shown.plate.inset(EdgesEpx::all(self.measure.code_pad)) } else { RectEpx { h: self.line_height, ..self.bullet_room(shown.index as usize, shown.words) } };
            self.template_of(shown.index as usize).map(|template| ShownTemplate { block: shown.index as usize, template: usize::from(template), room, rich: shown.rich })
        })
    }

    /// Where the bullet or the number of the item `index` is, whose words are at
    /// `words`: left of them, and as high.
    fn bullet_room(&self, index: usize, words: RectEpx) -> RectEpx {
        let room: Epx = self.measure.list_indent + self.bullet_adds(index, &self.measure);
        RectEpx { x: words.x - room, w: (room - self.measure.font_size * MARKER_GAP_EM).max(Epx::ZERO), ..words }
    }

    /// How much further the words of block `index` move in than its list says,
    /// for the width its bullet's template has (`template Bullet width=72`).
    ///
    /// Needed so a wide bullet, a small drawing, does not cover the item's first
    /// words.
    ///
    /// Gotcha: of that item's own words alone. What is under it in the list
    /// stays where the list has it.
    ///
    /// Returns 0 for any other block, and below 0 for a bullet narrower than the
    /// list's room.
    fn bullet_adds(&self, index: usize, measure: &Measure) -> Epx {
        let width: Option<Epx> = self.template_of(index).and_then(|template| self.templates()[usize::from(template)].bullet_width);
        width.map_or(Epx::ZERO, |width| width * measure.zoom + measure.font_size * MARKER_GAP_EM - measure.list_indent)
    }

    /// The width that block `index`'s words have in `measure`: what its kind
    /// leaves (`Measure::words_width`), less what its own bullet takes.
    fn words_width(&self, index: usize, measure: &Measure) -> Epx {
        (measure.words_width(self.blocks.kind(index), self.blocks.lists_around(index)) - self.bullet_adds(index, measure)).max(Epx(1.0))
    }

    /// The width that block `index`'s words fold at in `measure`; `None` when
    /// they do not.
    fn fold_width(&self, index: usize, measure: &Measure) -> Option<Epx> {
        measure.is_folded().then(|| self.words_width(index, measure))
    }

    /// What a handler of a template's box is about: the block at `index` among
    /// all blocks, which shows the boxes of `row`. `None` for a block that is no
    /// code and no item.
    pub(crate) fn text_place_at(&self, index: usize, row: NodeId) -> Option<TextPlace> {
        let text = || self.blocks.block(index).1.text().to_string();
        match (index < self.blocks.len()).then(|| self.blocks.kind(index))? {
            BlockKind::Code => {
                let (language, info): (&str, &str) = self.blocks.info_of(index)?;
                Some(TextPlace::CodeBlock(CodeBlock { language: language.to_string(), info: info.to_string(), text: text(), row }))
            }
            BlockKind::ListItem { .. } => Some(TextPlace::Bullet(BulletItem { bullet: self.blocks.bullet_of(index).unwrap_or_default().to_string(), text: text(), row })),
            _ => None,
        }
    }

    /// The place among all blocks of the item `index`, counted among those with
    /// a bullet alone.
    pub(crate) fn place_of_bullet(&self, index: usize) -> Option<u32> {
        self.blocks.bullets().nth(index).map(|(block, _)| block as u32)
    }

    /// The place among all blocks of the block of code `index`, counted among
    /// those alone.
    pub(crate) fn place_of_code_block(&self, index: usize) -> Option<u32> {
        self.blocks.code_blocks().nth(index).map(|(block, _)| block as u32)
    }

    /// The blocks to read a new text into, emptied, and the map of where
    /// their words come from: the old blocks are kept for `end_read` to
    /// compare.
    pub(crate) fn start_read(&mut self) -> (&mut Blocks, &mut SourceMap) {
        std::mem::swap(&mut self.blocks, &mut self.before);
        self.blocks.clear();
        (&mut self.blocks, &mut self.sources)
    }

    /// `start_read` for blocks read on another thread
    /// (`Runtime::set_read_text`): they take the place of the view's, and
    /// the old blocks are kept for `end_read` to compare.
    pub(crate) fn start_read_from(&mut self, blocks: Blocks, sources: SourceMap) {
        self.before = std::mem::replace(&mut self.blocks, blocks);
        self.sources = sources;
    }

    /// After a read: each block equal to the one at its place before keeps
    /// its laid-out height, a table's rows when the whole table is; every
    /// other one is owed a guess. Places are counted from the text's end
    /// for the blocks after its last change, and from its start for the
    /// others.
    ///
    /// The block at the top of the view is noted when it is one of those at
    /// the end (`moved`), or no block came and none went: the next lay-out
    /// scrolls by as much as it moved. Needed for a file that another program
    /// saves while someone reads it, and for a heading that a theme makes
    /// larger: what is above the view moves nothing they look at.
    pub(crate) fn end_read(&mut self) {
        let (n, was): (usize, usize) = (self.blocks.len(), self.before.len());
        let least: usize = n.min(was);
        // Looked for from the end first: a text that grew at its end, as a
        // reply does at each word, has another last block, and that one
        // compare is all it costs.
        let mut same_end: usize = if n == was { 0 } else { (0..least).take_while(|back| self.blocks.is_same_block(n - 1 - back, &self.before, was - 1 - back)).count() };
        if same_end > 0 {
            let same_start: usize = (0..least).take_while(|index| self.blocks.is_same_block(*index, &self.before, *index)).count();
            same_end = same_end.min(least - same_start);
        }
        self.moved = None;
        // `tops` are of the blocks before when those were laid out.
        if n > 0 && was > 0 && !self.is_read {
            let top: usize = self.tops.block_at(self.top_of_view());
            if n == was || top >= was - same_end {
                self.moved = Some((top + n - was, self.tops.top(top)));
            }
        }
        let room: usize = n.max(was);
        self.is_laid_out.resize(room, false);
        self.is_laid_out.copy_within(was - same_end..was, n - same_end);
        self.is_laid_out.truncate(n);
        self.tops.resize(n, same_end);
        if !self.widths.is_empty() {
            self.widths.resize(room, Epx::ZERO);
            self.widths.copy_within(was - same_end..was, n - same_end);
            self.widths.truncate(n);
        }
        // Where the block at `index` was before the read.
        let place_before = |index: usize| if index < n - same_end { index } else { index + was - n };
        self.keep_same_tables(place_before);
        for index in 0..n {
            let is_kept: bool = self.is_laid_out[index]
                && place_before(index) < was
                && match self.blocks.table_of(index) {
                    // A row laid out is in a table whose columns were
                    // worked out: kept, they say the table is the same.
                    Some(table) => self.columns.get(table).is_some_and(|kept| *kept != NO_COLUMNS),
                    None => self.blocks.is_same_block(index, &self.before, place_before(index)),
                };
            self.is_laid_out[index] = is_kept;
        }
        self.text_serial += 1;
        self.code_places.clear();
        if same_end > 0 && !self.code_rows.is_empty() {
            self.blocks_moved.push(((was - same_end) as u32, (n - same_end) as u32));
        }
        self.find_template_blocks();
        self.is_guess_owed = true;
        self.is_read = true;
    }

    /// Keeps the columns of each table the read left as it was
    /// (`Blocks::is_same_table`); every other table's are worked out again
    /// when one of its rows is laid out.
    ///
    /// Needed so a reply that grows below a table does not lay the table
    /// out again at each word: its rows keep their heights, and the scroll
    /// bar stays still.
    ///
    /// `place_before`: where a block was before the read.
    fn keep_same_tables(&mut self, place_before: impl Fn(usize) -> usize) {
        std::mem::swap(&mut self.columns, &mut self.columns_before);
        std::mem::swap(&mut self.column_places, &mut self.column_places_before);
        self.columns.clear();
        self.column_places.clear();
        for table in 0..self.blocks.table_count() {
            let kept: Option<(u32, u32)> = self.blocks.is_same_table(table, &self.before, place_before(self.blocks.table_rows(table).start)).and_then(|before| self.columns_before.get(before).copied()).filter(|kept| *kept != NO_COLUMNS);
            let columns: (u32, u32) = match kept {
                Some((first, end)) => {
                    let start: usize = self.column_places.len();
                    self.column_places.extend_from_slice(&self.column_places_before[first as usize..end as usize]);
                    (start as u32, self.column_places.len() as u32)
                }
                None => NO_COLUMNS,
            };
            self.columns.push(columns);
        }
    }

    /// The font, its size, the width a line folds at and the height of the
    /// view, as last laid out: where a text's rows are (`edit::DocumentRows`).
    pub(crate) fn rows_look(&self) -> (StrId, Epx, Epx, Epx) {
        // Before the first lay-out nothing folds.
        if self.measure == Measure::NONE { (NO_STR, crate::layout::DEFAULT_FONT_SIZE, UNFOLDED_WIDTH, UNFOLDED_WIDTH) } else { (self.measure.font, self.measure.font_size, self.measure.words_width(BlockKind::Line, 0), self.view_height) }
    }

    /// Whether its lines fold at its width: with `wrap=true`, and in a Markdown
    /// text whatever the word says.
    ///
    /// Needed apart from `Measure::is_folded`: a layout asks before the text is
    /// laid out.
    pub(crate) fn is_folded(&self, page: &Page, res: &Resolved) -> bool {
        self.blocks.is_empty() || self.blocks.kind(0) != BlockKind::Line || res.bool(page, self.node, PropKey::Wrap).unwrap_or(false)
    }

    /// Where the places of what is shown are counted from (`shown_from`), in the
    /// Document's own space: moved left and up by the offset.
    pub(crate) fn text_place(&self) -> PointEpx {
        PointEpx { x: self.text_origin.x - self.sideways, y: self.text_origin.y - (FarEpx::from(self.scroll) - self.shown_from) }
    }

    /// Where the view starts, below the text's top: above it while the
    /// Document's statics show.
    fn top_of_view(&self) -> FarEpx {
        FarEpx::from(self.scroll) - self.text_top
    }

    /// How much of the width of its text shows, by the last lay-out.
    pub(crate) fn view_width(&self) -> Epx {
        self.view_width
    }

    /// Whether `rect`, in the Document's own space, is under its lines' numbers
    /// or past its right side, whole.
    pub(crate) fn is_beside_view(&self, rect: RectEpx) -> bool {
        self.sideways_range > Epx::ZERO && (rect.right() <= self.text_origin.x || rect.x > self.text_origin.x + self.view_width)
    }

    /// Whether carets are placed, or letters composed.
    pub(crate) fn has_carets(&self) -> bool {
        !self.carets.is_empty() || !self.composed.is_empty()
    }

    /// Takes the carets away: the text is typed in no more.
    ///
    /// Returns whether there were any.
    pub(crate) fn drop_carets(&mut self) -> bool {
        let had_carets: bool = self.has_carets();
        self.carets.clear();
        self.brackets.clear();
        self.composed.clear();
        self.newest_caret = None;
        had_carets
    }

    /// Takes `looks` for its blocks.
    ///
    /// Needed every frame, before the lay-out: a theme that turns dark or
    /// picks another text theme gives the blocks other looks with the same
    /// words.
    ///
    /// Returns whether they changed, and so the Document is drawn again.
    /// Another bullet, or another size of code's letters, writes each shown
    /// block again at the next lay-out; the looks that change heights reach it through `Measure`.
    pub(crate) fn set_looks(&mut self, looks: BlockLooks) -> bool {
        if looks == self.looks {
            return false;
        }
        if looks.bullet != self.looks.bullet || looks.code_font_size != self.looks.code_font_size {
            self.is_read = true;
        }
        if looks.picture != self.looks.picture {
            // Other sizes of pictures.
            self.lay_out_all_again();
        }
        self.looks = looks;
        true
    }

    /// Shows its bold and italic words in `files`, its font family's
    /// (`RichText::set_styled_files`).
    ///
    /// Returns whether they are others than before. Every block is then laid
    /// out again: bold letters of another file are as wide as that file says.
    pub(crate) fn set_styled_files(&mut self, files: Option<Arc<StyledFiles>>) -> bool {
        if StyledFiles::are_same(self.styled_files.as_ref(), files.as_ref()) {
            return false;
        }
        self.styled_files = files;
        self.lay_out_all_again();
        true
    }

    /// Has the next lay-out measure and write every block again, and work
    /// out the columns of each table.
    fn lay_out_all_again(&mut self) {
        self.is_read = true;
        self.is_laid_out.iter_mut().for_each(|is_laid_out| *is_laid_out = false);
        self.is_guess_owed = true;
        self.columns.clear();
        self.column_places.clear();
    }

    /// Whether a block written since the last `pictures_landed` had a
    /// picture still loading.
    pub(crate) fn is_picture_loading(&self) -> bool {
        self.saw_loading.get()
    }

    /// After a picture a block was loading may have landed: each block
    /// with a picture is laid out and written again, the view kept still
    /// (`lay_out`), and the next `lay_out` says the Document changed, so
    /// it is drawn again. A Document with no picture loading keeps all.
    pub(crate) fn pictures_landed(&mut self) {
        if !self.saw_loading.replace(false) {
            return;
        }
        for index in 0..self.blocks.len() {
            if !self.blocks.pictures_of(index).is_empty() {
                self.is_laid_out[index] = false;
            }
        }
        // A picture in a cell can widen its column: its table's columns
        // are worked out again, and all its rows laid out in them.
        for table in 0..self.columns.len() {
            let rows: std::ops::Range<usize> = self.blocks.table_rows(table);
            if rows.clone().any(|row| !self.blocks.pictures_of(row).is_empty()) {
                self.columns[table] = NO_COLUMNS;
                for row in rows {
                    self.is_laid_out[row] = false;
                }
            }
        }
        self.is_guess_owed = true;
        self.is_read = true;
    }

    /// Lays out the blocks in view, and around it, that are not laid out
    /// yet, keeping what shows at the top of the view still.
    ///
    /// Needed once a frame, after the layout gave the Document its size:
    /// a guess is corrected before its block shows, and the text above the
    /// view can grow or shrink without moving what the reader looks at. Apart
    /// from `show_settled`, which writes into the page: `boxes` read it.
    ///
    /// `boxes` lay out what blocks of code show by their templates; `None` for a
    /// Document with no template. `scratch` holds a block measured but not
    /// shown.
    pub(crate) fn settle(&mut self, at: &ViewPlace<'_>, text: &dyn TextMeasure, mut boxes: Option<&mut Lay<'_>>, scratch: &mut RichText) -> Settled {
        let n: usize = self.blocks.len();
        let mut is_changed: bool = self.is_read | std::mem::take(&mut self.is_spliced);
        self.view_height = at.view_height;
        let is_measure_new: bool = at.measure != self.measure;
        // The letters are so many times as large as before.
        let grown: f32 = if self.measure == Measure::NONE { 1.0 } else { at.measure.font_size / self.measure.font_size };
        // Read before the heights change. After an edit `moved` says what stays
        // where it was, and a new text has no place yet.
        let part_at_top: Option<(usize, f32)> = if is_measure_new && self.moved.is_none() && !self.is_guess_owed { self.part_at(FarEpx::from(at.scroll.y) - self.text_top + at.keeps_at.y) } else { None };
        if is_measure_new {
            self.is_laid_out.iter_mut().for_each(|is_laid_out| *is_laid_out = false);
            self.code_places.clear();
            self.columns.clear();
            self.column_places.clear();
            self.measure = at.measure;
            self.line_height = Epx::ZERO;
            self.is_guess_owed = true;
            self.are_marks_stale = true;
            self.restamp_highlights();
            self.shown.iter_mut().for_each(|shown| shown.bars = color_bars::NOT_PLACED);
            is_changed = true;
        }
        if self.line_height == Epx::ZERO && self.templates().iter().any(|template| template.of == TemplateOf::Bullet) {
            self.line_height = text.measure("x", at.measure.font_size, None, at.font).h;
        }
        if self.is_guess_owed {
            self.guess_heights(at, text);
            self.is_guess_owed = false;
        }
        // Scrolled to its end, the Document stays at its end: a guess
        // corrected near the end, or a reply that grew, does not leave
        // the last words below the view. Only for a text that scrolled:
        // one that fit its view keeps its start in view as it grows.
        let (range_before, end_before): (Epx, FarEpx) = (self.scroll_range, self.words_end);
        let is_still: bool = std::mem::take(&mut self.is_still);
        let is_at_end: bool = !is_still && n > 0 && end_before > FarEpx::ZERO && at.scroll.y >= end_before.to_epx() - END_SLACK;
        // Else what shows at the top of the view stays where it is: the
        // first block in view whose height was laid out, so a guess above
        // it that is corrected moves nothing the reader sees. A text that
        // fit its view keeps its start in view here too: an empty file that
        // gets its first lines shows them, not the blank line at its end.
        let moved: Epx = self.moved.take().filter(|_| end_before > FarEpx::ZERO || at.scroll.y > at.text_top).map_or(Epx::ZERO, |(index, was_at)| self.tops.top(index) - was_at);
        self.text_top = at.text_top;
        let mut view_top: FarEpx = FarEpx::from(at.scroll.y) - at.text_top + if is_at_end { Epx::ZERO } else { moved };
        let text_start: FarEpx = FarEpx::ZERO - at.text_top;
        let mut is_at_end: bool = is_at_end && at.caret.is_none();
        // In another width, or letters of another size, every block has other
        // rows: what was at the view's top stays there, as far into its block.
        if let Some((block, over)) = part_at_top.filter(|_| !is_at_end || at.scrolls_past_end || at.keeps_at.y > Epx::ZERO) {
            let height: Epx = self.measure_block(block, at, text, &mut boxes, scratch);
            self.tops.set_height(block, height);
            self.is_laid_out[block] = true;
            view_top = self.tops.top(block) + height * over - at.keeps_at.y;
            if at.keeps_at.y > Epx::ZERO {
                // Its start and its end stay where they are when nothing is past
                // them.
                is_at_end = false;
                view_top = view_top.min(self.range_for(at) - at.text_top).max(text_start);
            }
        }
        if at.moves_by != Epx::ZERO {
            // No further than the last words, unless the view is past them.
            let furthest: FarEpx = (self.tops.end() - at.view_height).max(view_top);
            view_top = (view_top + at.moves_by).min(furthest).max(FarEpx::ZERO);
        }
        // As far as the view goes down.
        let last_top: FarEpx = self.range_for(at) - at.text_top;
        // A part code selected: its block in view, where it shows now if
        // it shows whole, else a third down from the view's top.
        let revealed: Option<(usize, (usize, usize))> = self.reveal.take().filter(|_| n > 0).map(|(start, end)| {
            let (block, letter): (usize, usize) = self.block_and_letter(start);
            (block.min(n - 1), (letter, self.block_and_letter(end).1))
        });
        let is_at_end: bool = match revealed {
            Some((block, _)) => {
                let (top, bottom): (FarEpx, FarEpx) = (self.tops.top(block), self.tops.top(block) + self.tops.height(block));
                if top < view_top || bottom > view_top + at.view_height {
                    view_top = (top - at.view_height / 3.0).min(last_top).max(FarEpx::ZERO);
                }
                false
            }
            None => is_at_end,
        };
        // A place code put at the view's top.
        let top_block: Option<usize> = self.top_block.take().filter(|(block, _)| *block < n).map(|(block, over)| {
            view_top = if (block, over) == (0, 0.0) { text_start } else { (self.tops.top(block) + self.tops.height(block) * over).min(last_top).max(FarEpx::ZERO) };
            block
        });
        let is_at_end: bool = is_at_end && top_block.is_none();
        // A caret that moved out of view: as little as shows its row and the
        // rows beyond it (`room_beyond`), or to the middle of the view when it
        // is far.
        let caret: Option<edit::CaretRow> = at.caret.filter(|caret| caret.block < n);
        if let Some(row) = caret {
            let (top, bottom): (FarEpx, FarEpx) = (self.tops.top(row.block) + row.y, self.tops.top(row.block) + row.y + row.h);
            let (above, below): (Epx, Epx) = self.room_beyond(row, at.view_height);
            let wanted: FarEpx = if top - above < view_top {
                (top - above).max(text_start).min(view_top)
            } else if bottom + below > view_top + at.view_height {
                (bottom + below - at.view_height).min(last_top).max(view_top)
            } else {
                view_top
            };
            if wanted != view_top {
                let is_far: bool = (wanted - view_top).abs() > at.view_height;
                // Near the text's end no further than it must: the last words
                // and not half a view of nothing.
                let furthest: FarEpx = (self.tops.end() - at.view_height).max(wanted);
                view_top = if is_far { (top - (at.view_height - row.h) / 2.0).min(furthest).max(FarEpx::ZERO) } else { wanted };
            }
        }
        let anchor: Option<(usize, FarEpx)> = if let Some(row) = caret
            && view_top > FarEpx::ZERO
        {
            // The caret's line stays where it is now, whatever is corrected
            // above it.
            Some((row.block, self.tops.top(row.block)))
        } else if let Some(block) = top_block.filter(|_| view_top > FarEpx::ZERO) {
            Some((block, self.tops.top(block)))
        } else if (!is_at_end || at.scrolls_past_end) && n > 0 && view_top > FarEpx::ZERO {
            let first: usize = self.tops.block_at(view_top);
            // A block that is cut off at the view's top, and whose boxes may have
            // another height now, is none to hold on to: a person who scrolls up
            // into a block of code reads what is under it, which a page that
            // opens in the block would push down. But what was pressed in it stays.
            let may_grow = |index: usize| boxes.is_some() && !is_still && self.tops.top(index) < view_top && self.has_boxes_owed(index);
            let laid_out: Option<usize> = (first..n).take_while(|index| self.tops.top(*index) < view_top + at.view_height).find(|index| self.is_laid_out[*index] && !may_grow(*index));
            let anchor: usize = laid_out.unwrap_or(first);
            Some((anchor, self.tops.top(anchor)))
        } else {
            None
        };
        // The view's top with the heights as they stand.
        let top_now = |view: &DocumentView| -> FarEpx {
            let end: FarEpx = view.words_end_for(at);
            let mut top: FarEpx = match anchor {
                Some((anchor, was_at)) => view_top + (view.tops.top(anchor) - was_at),
                None if is_at_end => view_top + (end - end_before),
                None => view_top,
            };
            if is_at_end && at.scrolls_past_end {
                // Past its end: what was added shows in the room there, and
                // moves the text once it is full.
                top = top.max(end - at.text_top);
            }
            // A text that got shorter than where it was scrolled to. A finger
            // that pulls it past its end is further than it goes already.
            let range: FarEpx = view.range_for(at);
            if range.to_epx() < range_before && at.scroll.y <= range_before + END_SLACK { top.min(range - at.text_top) } else { top }
        };
        for _ in 0..LAY_OUT_ROUNDS {
            let top: FarEpx = top_now(self);
            let from: FarEpx = (top - (at.view_height * AROUND_VIEW).max(at.room_above)).max(FarEpx::ZERO);
            let to: FarEpx = top + at.view_height + (at.view_height * AROUND_VIEW).max(at.room_below);
            let mut has_laid_out: bool = false;
            // Found before a height is corrected, which moves the blocks after it.
            for index in self.tops.block_at(from)..self.tops.count_above(to) {
                let is_known: bool = self.is_laid_out[index];
                // A block of code whose boxes may have changed is mostly as tall
                // as before.
                if is_known && !(boxes.is_some() && self.has_boxes_owed(index)) {
                    continue;
                }
                let height: Epx = self.measure_block(index, at, text, &mut boxes, scratch);
                if !is_known || height != self.tops.height(index) {
                    self.is_laid_out[index] = true;
                    self.tops.set_height(index, height);
                    has_laid_out = true;
                }
            }
            if !has_laid_out {
                break;
            }
            is_changed = true;
        }
        let top: FarEpx = top_now(self);
        let scroll: Epx = (top + at.text_top).to_epx();
        self.content_height = (self.tops.end() + at.text_top).to_epx();
        self.words_end = self.words_end_for(at);
        self.scroll_range = self.range_for(at).to_epx();
        let was_at: (Epx, Epx) = (self.scroll, self.sideways);
        self.scroll = scroll;
        self.shown_from = top.part_start();
        self.settle_sideways(at, grown, revealed, text, scratch);
        is_changed |= was_at != (self.scroll, self.sideways);
        let task_checks_key: (NodeId, usize) = (at.task_checks.first().copied().unwrap_or(crate::page::NO_NODE), at.task_checks.len());
        if task_checks_key != self.task_checks_key {
            self.task_checks_key = task_checks_key;
            self.is_read = true;
        }
        if at.is_numbered != self.is_numbered {
            self.is_numbered = at.is_numbered;
            self.is_read = true;
        }
        Settled { top, scroll, is_changed, is_read: std::mem::take(&mut self.is_read), is_measure_new }
    }

    /// Lists the blocks to draw (`shown`) where `settle` put them, with their
    /// words written into the page's rich texts.
    ///
    /// `found` holds the places of a block's runs, as the text engine hands them
    /// out.
    pub(crate) fn show_settled(&mut self, settled: Settled, at: &ViewPlace<'_>, text: &dyn TextMeasure, rich_texts: &mut Vec<RichText>, found: &mut Vec<(FormatId, RectEpx)>) -> LaidOut {
        let Settled { top, scroll, mut is_changed, is_read, is_measure_new } = settled;
        let is_shown_changed: bool = self.show(top, at, text, rich_texts, is_read);
        if is_shown_changed {
            is_changed = true;
            self.place_taps(at, rich_texts, text, found);
            self.place_tasks(at, rich_texts, text);
        }
        if is_shown_changed || is_measure_new {
            self.place_bars(at, rich_texts, text);
        }
        LaidOut { scroll: PointEpx { x: self.sideways, y: scroll }, is_changed }
    }

    /// `settle` and `show_settled`, for a text with no template.
    #[cfg(test)]
    pub(crate) fn lay_out(&mut self, at: &ViewPlace<'_>, text: &dyn TextMeasure, rich_texts: &mut Vec<RichText>, scratch: &mut RichText, found: &mut Vec<(FormatId, RectEpx)>) -> LaidOut {
        let settled: Settled = self.settle(at, text, None, scratch);
        self.show_settled(settled, at, text, rich_texts, found)
    }

    /// Settles how far left the lines are (`sideways`): where the Document's
    /// offset says, but what a key or code asks for is in view, and no line's
    /// end is further from the right side than it has to be.
    ///
    /// `grown`: how many times as large as before the letters are, for a
    /// Document that zooms. `revealed`: a block, and the letters of it that code
    /// selected.
    fn settle_sideways(&mut self, at: &ViewPlace<'_>, grown: f32, revealed: Option<(usize, (usize, usize))>, text: &dyn TextMeasure, scratch: &mut RichText) {
        self.view_width = at.view_width;
        if !at.measure.is_folded() {
            self.settle_widest(at, text, scratch);
        }
        if at.measure.is_folded() || self.blocks.is_empty() {
            (self.sideways, self.sideways_range) = (Epx::ZERO, Epx::ZERO);
            return;
        }
        let caret_width: Epx = crate::field::CARET_WIDTH * at.measure.zoom;
        // A caret after the spaces a line ends with is past the line's width.
        let caret: Option<Epx> = at.caret.map(|caret| caret.x).or(self.newest_caret.filter(|_| grown == 1.0).map(|caret| caret.x));
        let end: Epx = caret.map_or(self.widest.1, |caret| caret.max(self.widest.1)) + caret_width;
        let range: Epx = (end - at.view_width).max(Epx::ZERO);
        let mut x: Epx = at.scroll.x;
        if grown != 1.0 && x + at.keeps_at.x > Epx::ZERO {
            x = ((x + at.keeps_at.x) * grown - at.keeps_at.x).clamp(Epx::ZERO, range);
        }
        // A finger that pulls the lines past their end is further than they go
        // already.
        if range < self.sideways_range && x <= self.sideways_range + END_SLACK {
            x = x.min(range);
        }
        let wanted: Option<(Epx, Epx)> = match (at.caret, revealed) {
            (Some(caret), _) => Some((caret.x, caret.x + caret_width)),
            (None, Some((line, letters))) => Some(self.letters_across(line, letters, at, text)),
            (None, None) => None,
        };
        if let Some((left, right)) = wanted {
            let room: Epx = (at.measure.font_size * ROOM_BESIDE_EM).min(at.view_width / 4.0);
            x = x.max(right + room - at.view_width);
            // What is wider than the view shows its start.
            x = x.min(left - room).clamp(Epx::ZERO, range);
        }
        (self.sideways, self.sideways_range) = (x, range);
    }

    /// Finds the widest line. One that is the widest by a guess alone is laid
    /// out, so the scroll bar is as long as the text is wide; the guess stands
    /// when that would take many (`WIDEST_ROUNDS`, `WIDEST_LETTERS`).
    fn settle_widest(&mut self, at: &ViewPlace<'_>, text: &dyn TextMeasure, scratch: &mut RichText) {
        let mut letters: usize = 0;
        for _ in 0..WIDEST_ROUNDS {
            if std::mem::take(&mut self.is_widest_owed) {
                self.widest = self.widths.iter().copied().enumerate().fold((0, Epx::ZERO), |widest, line| if line.1 > widest.1 { line } else { widest });
            }
            let line: usize = self.widest.0;
            if self.is_laid_out.get(line) != Some(&false) || letters >= WIDEST_LETTERS {
                return;
            }
            letters += self.blocks.letters_end(line) - self.blocks.letters_start(line);
            self.measure_block(line, at, text, &mut None, scratch);
            self.is_laid_out[line] = true;
        }
    }

    /// Notes that line `line` is `width` wide.
    ///
    /// The widest line may get a digit narrower before another one is looked
    /// for.
    ///
    /// Needed because a guess is off by a little: without that room, each letter
    /// typed in code of 20,000 lines looked through all of them, eight times.
    fn note_width(&mut self, line: usize, width: Epx) {
        self.widths[line] = width;
        if width >= self.widest.1 {
            self.widest = (line, width);
        } else if line == self.widest.0 {
            let room: Epx = self.letters.as_ref().map_or(Epx::ZERO, LetterWidths::digit);
            self.is_widest_owed |= width + room < self.widest.1;
        }
    }

    /// How wide line `line` is by its letters.
    fn guess_width(&self, line: usize) -> Epx {
        self.letters.as_ref().map_or(Epx::ZERO, |widths| widths.of(self.blocks.letter_bytes_of(line)))
    }

    /// How far the content moves up until its last words are at the bottom of
    /// the view, with the heights as they stand: its height less the view's.
    fn words_end_for(&self, at: &ViewPlace<'_>) -> FarEpx {
        (self.tops.end() + at.text_top - at.view_height).max(FarEpx::ZERO)
    }

    /// How far the content can move up with the heights as they stand: until
    /// its last words are at the bottom of the view, and with
    /// `scroll_past_end=true` on until the last row of plain text, or the last
    /// block of Markdown, is at the top of it.
    fn range_for(&self, at: &ViewPlace<'_>) -> FarEpx {
        let end: FarEpx = self.words_end_for(at);
        match self.blocks.len().checked_sub(1) {
            Some(last) if at.scrolls_past_end => {
                let height: Epx = self.tops.height(last);
                let rows: f32 = if self.blocks.kind(last) == BlockKind::Line { (height / (at.measure.font_size * GUESS_LINE_EM)).round().max(1.0) } else { 1.0 };
                (self.tops.top(last) + at.text_top + height - height / rows).max(end)
            }
            _ => end,
        }
    }

    /// How much of the text above the caret's row `row` and below it stays in
    /// view with it: `ROWS_BEYOND_CARET` rows on the side it moved to since it
    /// was last in view, fewer in a low view.
    ///
    /// Nothing for a caret that is in the row it was in: a letter typed in the
    /// view's last row does not move the text. And nothing on the side it
    /// comes from: Down in the view's first row does not move the text down.
    fn room_beyond(&self, row: edit::CaretRow, view_height: Epx) -> (Epx, Epx) {
        let Some(was) = self.newest_caret_row else { return (Epx::ZERO, Epx::ZERO) };
        let rows: f32 = ((view_height / row.h - 1.0) / 2.0).floor().clamp(0.0, ROWS_BEYOND_CARET);
        let room: Epx = row.h * rows;
        match (row.block, row.y).partial_cmp(&(was.block, was.y)) {
            Some(Ordering::Less) => (room, Epx::ZERO),
            Some(Ordering::Greater) => (Epx::ZERO, room),
            _ => (Epx::ZERO, Epx::ZERO),
        }
    }

    /// Lists the blocks the view from `top` shows (`shown`), and those in the
    /// Document's padding over it and under it: a block shown
    /// the frame before keeps its rich texts, a new one is written into
    /// one this Document no longer uses or a new one of the page's.
    ///
    /// Returns whether the list changed.
    fn show(&mut self, top: FarEpx, at: &ViewPlace<'_>, text: &dyn TextMeasure, rich_texts: &mut Vec<RichText>, is_read: bool) -> bool {
        std::mem::swap(&mut self.shown, &mut self.shown_before);
        self.shown.clear();
        let bottom: FarEpx = top + at.view_height + at.room_below;
        // The blocks in view, `first..end`.
        let first: usize = self.tops.block_at((top - at.room_above).max(FarEpx::ZERO));
        let end: usize = if bottom > FarEpx::ZERO { self.tops.count_above(bottom).max(first) } else { first };
        // A block that left the view, or every block after a read, gives
        // its rich texts back before a new block takes one.
        let mut is_changed: bool = false;
        for shown in self.shown_before.iter_mut() {
            if is_read || !(first..end).contains(&(shown.index as usize)) {
                for rich in [shown.rich, shown.marker] {
                    if rich != NO_RICH {
                        self.free.push(rich);
                    }
                }
                shown.rich = NO_RICH;
                shown.marker = NO_RICH;
                is_changed = true;
            }
        }
        let mut before: usize = 0;
        for index in first..end {
            let kind: BlockKind = self.blocks.kind(index);
            let (words, plate): (RectEpx, RectEpx) = self.block_rects(index);
            if let BlockKind::TableRow { .. } = kind {
                is_changed |= self.show_row(index, plate, at, text, rich_texts, &mut before);
                continue;
            }
            let has_words: bool = self.code_place(index).is_none_or(|place| place.lines.is_some());
            let block: ShownBlock = match self.shown_before_at(&mut before, index, 0) {
                Some(shown) if shown.words.w == words.w && shown.has_words == has_words => ShownBlock { words, plate, ..shown },
                // The boxes beside its lines took another room: its rows, and
                // what lies under its letters, are others.
                Some(shown) => ShownBlock { words, has_words, plate, marked: NOT_MARKED, lit_stamp: NOT_LIT, bars: color_bars::NOT_PLACED, ..shown },
                None => {
                    let rich: RichId = self.take_rich(rich_texts);
                    self.write_words(index, at, text, &mut rich_texts[rich.index()]);
                    // A task in a list of bullets shows its box alone
                    // (`Blocks::is_task`), and an item with a template
                    // (`shown_templates`) that one's.
                    let marker: RichId = match kind {
                        BlockKind::ListItem { number, .. } if number.is_some() || !self.blocks.is_task(index) && self.template_of(index).is_none() => {
                            let marker: RichId = self.take_rich(rich_texts);
                            write_marker(number, at.bullet, &mut rich_texts[marker.index()]);
                            marker
                        }
                        BlockKind::Line if at.is_numbered => match self.sources.number_of(index) {
                            Some(number) => {
                                let marker: RichId = self.take_rich(rich_texts);
                                let out: &mut RichText = &mut rich_texts[marker.index()];
                                out.clear();
                                let mut digits: [u8; 24] = [0; 24];
                                out.push(number_text(number as u64, &mut digits));
                                marker
                            }
                            None => NO_RICH,
                        },
                        _ => NO_RICH,
                    };
                    is_changed = true;
                    let letters: (u32, u32) = (0, (self.blocks.letters_end(index) - self.blocks.letters_start(index)) as u32);
                    ShownBlock { index: index as u32, kind, rich, marker, words, has_words, plate, marks: (0, 0), marked: NOT_MARKED, lit: (0, 0), lit_stamp: NOT_LIT, bars: color_bars::NOT_PLACED, letters, halign: self.halign_of(kind) }
                }
            };
            self.shown.push(block);
        }
        is_changed || self.shown.iter().zip(&self.shown_before).any(|(now, was)| (now.words, now.plate, now.has_words) != (was.words, was.plate, was.has_words))
    }

    /// Lists each cell of table row `index` as a shown block of its own,
    /// in `row`, the row's rectangle: a cell shown the frame before keeps
    /// its rich text, a new one is written into one.
    ///
    /// Needed apart from a block's words: each cell wraps in its own
    /// column, and takes a press, a link and a selection on its own.
    ///
    /// Returns whether a cell was written.
    fn show_row(&mut self, index: usize, row: RectEpx, at: &ViewPlace<'_>, text: &dyn TextMeasure, rich_texts: &mut Vec<RichText>, before: &mut usize) -> bool {
        let kind: BlockKind = self.blocks.kind(index);
        let (start, end): (usize, usize) = (self.blocks.letters_start(index), self.blocks.letters_end(index));
        let count: usize = self.blocks.table_columns(index).len();
        let mut is_written: bool = false;
        let mut from: usize = 0;
        for column in 0..count {
            if start + from > end {
                break;
            }
            let to: usize = self.blocks.letters(start + from..end).find('\t').map_or(end - start, |tab| from + tab);
            let words: RectEpx = self.cell_words(index, column, row);
            let shown: ShownBlock = match self.shown_before_at(before, index, from as u32) {
                Some(kept) => ShownBlock { words, plate: row, ..kept },
                None => {
                    let rich: RichId = self.take_rich(rich_texts);
                    self.write_cell_words(index, from, to, at, text, &mut rich_texts[rich.index()]);
                    is_written = true;
                    let halign: TextAlign = self.blocks.table_columns(index)[column];
                    ShownBlock { index: index as u32, kind, rich, marker: NO_RICH, words, has_words: true, plate: row, marks: (0, 0), marked: NOT_MARKED, lit: (0, 0), lit_stamp: NOT_LIT, bars: color_bars::NOT_PLACED, letters: (from as u32, to as u32), halign }
                }
            };
            self.shown.push(shown);
            from = to + 1;
        }
        is_written
    }

    /// The block shown the frame before for block `index`'s letters from
    /// byte `from` on, a whole block's or a cell's, when it still holds
    /// its rich text; `before` moves on past the ones ahead of it.
    ///
    /// Needed so a block that stays in view keeps its written words: a
    /// scroll writes no rich text again.
    fn shown_before_at(&self, before: &mut usize, index: usize, from: u32) -> Option<ShownBlock> {
        while self.shown_before.get(*before).is_some_and(|shown| (shown.index as usize, shown.letters.0) < (index, from)) {
            *before += 1;
        }
        self.shown_before.get(*before).copied().filter(|shown| shown.index as usize == index && shown.letters.0 == from && shown.rich != NO_RICH)
    }

    /// A rich text of the page's for a block's words: one this Document
    /// no longer uses, else a new one.
    fn take_rich(&mut self, rich_texts: &mut Vec<RichText>) -> RichId {
        match self.free.pop() {
            Some(rich) => rich,
            None => {
                rich_texts.push(RichText::new());
                RichId::from_index(rich_texts.len() - 1)
            }
        }
    }

    /// Lists where the runs of the shown blocks' words sit (`taps`), when
    /// a shown block has a link: a press finds the link there. A block of code
    /// that leads somewhere is its link all over, plate and all.
    fn place_taps(&mut self, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure, found: &mut Vec<(FormatId, RectEpx)>) {
        self.taps.clear();
        self.link_taps = 0;
        self.taps_serial += 1;
        for shown in &self.shown {
            let rich = rich_texts[shown.rich.index()].as_rich_str().zoomed(at.measure.zoom);
            if !rich.formats().iter().any(|format| format.tap.is_some()) {
                continue;
            }
            if shown.kind == BlockKind::Code {
                self.taps.push(TapPlace { tap: rich.formats().iter().find_map(|format| format.tap), label: self.node, rect: shown.plate });
                continue;
            }
            found.clear();
            text.rich_places(ShownRich { rich, font_size: at.measure.font_size, rect: shown.words, halign: shown.halign, valign: TextAlign::Start, is_wrapped: at.measure.is_folded(), font: at.font }, found);
            for &(format, place) in found.iter() {
                self.taps.push(TapPlace { tap: rich.format(format).tap, label: self.node, rect: place });
            }
        }
    }

    /// Lists where the shown blocks' tasks' Checks sit (`task_places`),
    /// and which of the text's tasks they are (`task_range`).
    ///
    /// Needed after the shown blocks change: the running program places
    /// each Check at its place every frame, moved by the offset.
    fn place_tasks(&mut self, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure) {
        self.task_places.clear();
        self.task_blocks.clear();
        self.task_range = (0, 0);
        if at.task_checks.is_empty() {
            return;
        }
        let mut range: Option<(u32, u32)> = None;
        for shown in &self.shown {
            if shown.rich == NO_RICH {
                continue;
            }
            let rich: RichStr<'_> = rich_texts[shown.rich.index()].as_rich_str().zoomed(at.measure.zoom);
            let count: u32 = rich.boxes().iter().filter(|line_box| line_box.task.is_some() && line_box.is_node()).count() as u32;
            if count == 0 {
                continue;
            }
            text.rich_boxes(ShownRich { rich, font_size: at.measure.font_size, rect: RectEpx { x: Epx::ZERO, y: Epx::ZERO, ..shown.words }, halign: shown.halign, valign: TextAlign::Start, is_wrapped: at.measure.is_folded(), font: at.font }, &mut self.task_places);
            self.task_blocks.resize(self.task_places.len(), PointEpx { x: shown.words.x, y: shown.words.y });
            let first: u32 = self.blocks.first_task_of(shown.index as usize);
            range = Some(range.map_or((first, first + count), |(start, end)| (start.min(first), end.max(first + count))));
        }
        self.task_range = range.unwrap_or((0, 0));
    }

    /// Where block `index`'s letters start and end in `blocks`.
    fn block_letters(&self, index: usize) -> (usize, usize) {
        let end: usize = if index + 1 < self.blocks.len() { self.blocks.letters_start(index + 1) } else { self.blocks.letters_len() };
        (self.blocks.letters_start(index), end)
    }

    /// The place in the text of what shows at the view's top, by the last
    /// lay-out: in a paragraph of many rows, as far into its letters as the
    /// view is into its rows.
    ///
    /// May be in the middle of a letter of many bytes.
    ///
    /// Returns the place, and whether the view starts with a whole block: the
    /// place is then of its first words, and the signs before them (`## `)
    /// show nothing.
    pub(crate) fn place_at_top(&self) -> (SourceByte, bool) {
        let Some((block, over)) = self.part_at(self.top_of_view()) else { return (SourceByte(0), true) };
        let (start, end): (usize, usize) = self.block_letters(block);
        let into: usize = ((end - start) as f32 * over) as usize;
        let place: SourceByte = if self.blocks.kind(block) == BlockKind::Line { SourceByte(self.sources.line_start(block).0 + into) } else { self.sources.source_at(start + into, false) };
        (place, into == 0)
    }

    /// The block that `y` below the text's top is in, and how far into it that
    /// is, 0 to 1. `None` at the text's top, and for an empty text.
    fn part_at(&self, y: FarEpx) -> Option<(usize, f32)> {
        if self.blocks.is_empty() || y <= FarEpx::ZERO {
            return None;
        }
        let block: usize = self.tops.block_at(y);
        Some((block, ((y - self.tops.top(block)) / self.tops.height(block).max(Epx(1.0))).clamp(0.0, 1.0)))
    }

    /// The block that shows `place` of the text, or what comes first after it,
    /// and how far into the block's letters that is, 0 to 1: what `top_block`
    /// takes. The way back from `place_at_top`.
    pub(crate) fn block_with(&self, place: SourceByte) -> (usize, f32) {
        if self.blocks.is_empty() {
            return (0, 0.0);
        }
        let (block, letter): (usize, usize) = self.block_and_letter(place);
        let (start, end): (usize, usize) = self.block_letters(block);
        (block, if end == start { 0.0 } else { ((letter - start) as f32 / (end - start) as f32).min(1.0) })
    }

    /// The block that shows `place` of the text, or what comes first after it,
    /// and which of all blocks' letters is there. The end of a line of plain
    /// text is that line's own, though the next one's letters start at the same
    /// place among the letters.
    ///
    /// Needed because the end of a long line was taken for the start of the
    /// next one: a caret that code put there stayed past the pane's edge.
    fn block_and_letter(&self, place: SourceByte) -> (usize, usize) {
        if self.blocks.kind(0) == BlockKind::Line {
            let line: usize = self.sources.line_of(place);
            (line, self.blocks.letters_start(line) + (place.0 - self.sources.line_start(line).0))
        } else {
            // For the signs before a heading, the end of the words before:
            // the heading's start, as blocks' letters follow each other.
            let letter: usize = self.sources.words_at(place);
            (self.blocks.block_of_letter(letter), letter)
        }
    }

    /// Guesses the height of each block not laid out, from its letters,
    /// its kind and the width; a picture's from its size, once known. And
    /// places all blocks.
    ///
    /// A line that does not fold is a row high, known with no lay-out; its
    /// width is guessed then.
    fn guess_heights(&mut self, at: &ViewPlace<'_>, text: &dyn TextMeasure) {
        if at.measure.is_folded() || self.blocks.is_empty() || self.blocks.kind(0) != BlockKind::Line {
            self.widths.clear();
        } else {
            let size: Epx = at.measure.font_size;
            self.row_height = text.measure(" ", size, None, at.font).h;
            self.letters = Some(LetterWidths::measured(text, size, at.font));
            self.widths.resize(self.blocks.len(), Epx::ZERO);
            for line in 0..self.blocks.len() {
                if !self.is_laid_out[line] {
                    self.widths[line] = self.guess_width(line);
                }
            }
            self.is_widest_owed = true;
        }
        let mut tops: BlockTops = std::mem::take(&mut self.tops);
        let (last, are_lines_unfolded): (usize, bool) = (self.blocks.len().saturating_sub(1), !self.widths.is_empty());
        let height_of = |index: usize, was: Epx| {
            if self.is_laid_out[index] {
                was
            } else if are_lines_unfolded {
                self.row_height
            } else {
                self.guess(index, at, text)
            }
        };
        tops.place_all(height_of, |index| if index < last && !are_lines_unfolded { gap_between(self.blocks.kind(index), self.blocks.kind(index + 1), self.measure.spacing) } else { Epx::ZERO });
        self.tops = tops;
    }

    /// Block `index`'s height guessed from its letters: as many lines as
    /// its letters fill at half an em each, a line 1.25 ems tall. A
    /// picture alone in its paragraph is as tall as its picture shows,
    /// when its size is known.
    fn guess(&self, index: usize, at: &ViewPlace<'_>, text: &dyn TextMeasure) -> Epx {
        let (kind, rich) = self.blocks.block(index);
        if kind == BlockKind::Picture
            && let Some(picture) = self.blocks.pictures_of(index).first()
            && let Some(shown) = self.looks.picture.picture_box(text.find_picture(self.blocks.picture_address(picture), at.folder))
        {
            let line_box: crate::rich::LineBox = crate::rich::LineBox { at: 0, node: crate::page::NO_NODE, size: shown.size * at.measure.zoom, is_centered: false, image: shown.image, corner: shown.corner, task: None };
            return crate::rich::picture_box_size(&line_box, self.fold_width(index, &at.measure)).h;
        }
        if let BlockKind::TableRow { .. } = kind {
            return at.measure.font_size * GUESS_LINE_EM + self.row_frame(index, &at.measure);
        }
        let size: Epx = match kind {
            BlockKind::Heading(level) => at.measure.font_size * HEADING_RATIOS[(level.clamp(1, 6) - 1) as usize],
            BlockKind::Code => at.measure.code_font_size.unwrap_or(at.measure.font_size),
            _ => at.measure.font_size,
        };
        let line: Epx = size * GUESS_LINE_EM;
        let per_line: usize = (self.words_width(index, &at.measure) / (size * GUESS_LETTER_EM)).floor().max(1.0) as usize;
        let lines_of = |letters: usize| letters.div_ceil(per_line).max(1);
        match kind {
            BlockKind::Rule => at.measure.rule_height,
            BlockKind::Code => line * rich.text().split('\n').map(|row| lines_of(row.len())).sum::<usize>() as f32 + at.measure.code_pad * 2.0,
            _ => line * lines_of(rich.text().len()) as f32,
        }
    }

    /// Block `index`'s height laid out by the text engine: its words in the
    /// width they take. The width of a line that does not fold is noted.
    fn measure_block(&mut self, index: usize, at: &ViewPlace<'_>, text: &dyn TextMeasure, boxes: &mut Option<&mut Lay<'_>>, scratch: &mut RichText) -> Epx {
        if let BlockKind::TableRow { .. } = self.blocks.kind(index) {
            return self.measure_row(index, at, text, scratch);
        }
        if let (Some(row), Some(boxes)) = (self.code_row(index), boxes.as_deref_mut()) {
            return self.measure_code(index, row, at, text, boxes);
        }
        let size: SizeEpx = self.words_size(index, at, text, None, scratch);
        if !self.widths.is_empty() {
            self.note_width(index, size.w);
        }
        size.h
    }

    /// The height of the block of code `index`, which shows the boxes of `row`:
    /// as tall as `boxes` lay them out, with the room around them. Where its
    /// lines go is noted (`code_places`).
    fn measure_code(&mut self, index: usize, row: NodeId, at: &ViewPlace<'_>, text: &dyn TextMeasure, boxes: &mut Lay<'_>) -> Epx {
        boxes.write_code(at.measure.code_look(), |words| self.write_words(index, at, text, words));
        let (height, lines): (Epx, Option<RectEpx>) = boxes.place_template(row, at.measure.words_width(BlockKind::Code, self.blocks.lists_around(index)));
        let place: CodePlace = CodePlace { block: index as u32, lines };
        match self.code_places.binary_search_by_key(&place.block, |other| other.block) {
            Ok(known) => self.code_places[known] = place,
            Err(new) => self.code_places.insert(new, place),
        }
        height + at.measure.code_pad * 2.0
    }

    /// Block `index`'s size laid out by the text engine, for a block
    /// that is no table row: a rule's height, or its words' size in the width
    /// they take, a block of code's height with the room around its lines.
    /// `boxes` measure a block of code that has a template.
    fn words_size(&self, index: usize, at: &ViewPlace<'_>, text: &dyn TextMeasure, boxes: Option<&Lay<'_>>, scratch: &mut RichText) -> SizeEpx {
        let kind: BlockKind = self.blocks.kind(index);
        if kind == BlockKind::Rule {
            return SizeEpx { w: Epx::ZERO, h: at.measure.rule_height };
        }
        if let (Some(row), Some(boxes)) = (self.code_row(index), boxes) {
            boxes.write_code(at.measure.code_look(), |words| self.write_words(index, at, text, words));
            return SizeEpx { w: Epx::ZERO, h: boxes.template_height(row, at.measure.words_width(kind, self.blocks.lists_around(index))) + at.measure.code_pad * 2.0 };
        }
        self.write_words(index, at, text, scratch);
        let size: SizeEpx = if scratch.text().is_empty() {
            // An empty line is one line tall.
            SizeEpx { w: Epx::ZERO, h: text.measure(" ", at.measure.font_size, None, at.font).h }
        } else {
            text.measure_rich(scratch.as_rich_str().zoomed(at.measure.zoom), at.measure.font_size, self.fold_width(index, &at.measure), at.font)
        };
        if kind == BlockKind::Code { SizeEpx { h: size.h + at.measure.code_pad * 2.0, ..size } } else { size }
    }

    /// How tall this view's text is laid out in `at`, its blocks one by one
    /// as `lay_out` lays them, up to `cap`: past the cap, the rest is not
    /// laid out.
    ///
    /// Gotcha: a table's rows take their guessed heights: their columns are
    /// worked out as the view lays them out.
    fn text_height(&self, at: &ViewPlace<'_>, text: &dyn TextMeasure, boxes: &Lay<'_>, cap: Epx) -> Epx {
        let mut scratch: RichText = RichText::new();
        let mut height: Epx = Epx::ZERO;
        for index in 0..self.blocks.len() {
            if index > 0 {
                height += gap_between(self.blocks.kind(index - 1), self.blocks.kind(index), at.measure.spacing);
            }
            height += match self.blocks.kind(index) {
                BlockKind::TableRow { .. } => self.guess(index, at, text),
                _ => self.words_size(index, at, text, Some(boxes), &mut scratch).h,
            };
            if height >= cap {
                return cap;
            }
        }
        height
    }

    /// Writes block `index`'s words into `out`, as drawn: a block of code's
    /// runs with no background of their own, its plate shows behind them, and
    /// in their own size (`BlockLooks::code_font_size`);
    /// each picture whose size is known in its words' place; the colors a line
    /// says in their letters.
    fn write_words(&self, index: usize, at: &ViewPlace<'_>, text: &dyn TextMeasure, out: &mut RichText) {
        out.set_styled_files(self.styled_files.as_ref(), None);
        if self.blocks.pictures_of(index).is_empty() {
            self.blocks.write_block(index, out);
        } else {
            let pictures = |address: &str| {
                let found: FoundPicture = text.find_picture(address, at.folder);
                if found == FoundPicture::Loading {
                    self.saw_loading.set(true);
                }
                self.looks.picture.picture_box(found)
            };
            self.blocks.write_block_with(index, out, &pictures);
        }
        // A task's box holds its Check (`ViewPlace::task_checks`).
        if !at.task_checks.is_empty() && out.as_rich_str().boxes().iter().any(|line_box| line_box.task.is_some()) {
            let first: usize = self.blocks.first_task_of(index) as usize;
            for (place, line_box) in out.boxes_mut().iter_mut().filter(|line_box| line_box.task.is_some()).enumerate() {
                if let Some(&check) = at.task_checks.get(first + place) {
                    line_box.node = check;
                }
            }
        }
        match (self.blocks.kind(index), &self.colors) {
            (BlockKind::Code, _) => {
                for format in out.formats_mut() {
                    format.background = None;
                    format.font_size = self.looks.code_font_size.or(format.font_size);
                }
            }
            (BlockKind::Line, Some(colors)) => {
                colors.tint(out);
            }
            _ => {}
        }
    }

    /// Table row `index`'s height: its tallest cell's words, at least a
    /// line, each in its column's width, with the room and the lines
    /// around them (`row_frame`).
    fn measure_row(&mut self, index: usize, at: &ViewPlace<'_>, text: &dyn TextMeasure, scratch: &mut RichText) -> Epx {
        let Some(table) = self.blocks.table_of(index) else { return Epx::ZERO };
        let (first, end): (usize, usize) = self.table_columns(table, at, text, scratch);
        let mut tallest: Epx = text.measure(" ", at.measure.font_size, None, at.font).h;
        for (column, (from, to)) in self.blocks.cells_of(index).enumerate().take(end - first) {
            if from == to {
                continue;
            }
            self.write_cell_words(index, from, to, at, text, scratch);
            tallest = tallest.max(text.measure_rich(scratch.as_rich_str().zoomed(at.measure.zoom), at.measure.font_size, Some(self.column_places[first + column].1), at.font).h);
        }
        tallest + self.row_frame(index, &at.measure)
    }

    /// The height table row `index` takes besides its words, at
    /// `measure`: the line above it, the room above and below its words,
    /// and the line below the table's last row.
    fn row_frame(&self, index: usize, measure: &Measure) -> Epx {
        measure.table_border() + measure.table_pad * 2.0 + if self.is_table_end(index) { measure.table_border() } else { Epx::ZERO }
    }

    /// Whether table row `index` is its table's last: a line below it
    /// closes the table.
    fn is_table_end(&self, index: usize) -> bool {
        !(index + 1 < self.blocks.len() && self.blocks.kind(index + 1) == (BlockKind::TableRow { is_head: false }))
    }

    /// Where the words of cell `column` of table row `index` sit, from the
    /// text's top-left, in `row`, the row's rectangle: in its column,
    /// inside the lines and the room around them.
    fn cell_words(&self, index: usize, column: usize, row: RectEpx) -> RectEpx {
        let (pad, border): (Epx, Epx) = (self.measure.table_pad, self.measure.table_border());
        let kept: Option<(u32, u32)> = self.blocks.table_of(index).and_then(|table| self.columns.get(table).copied()).filter(|kept| *kept != NO_COLUMNS);
        let (x, w): (Epx, Epx) = match kept {
            Some((first, _)) => self.column_places[first as usize + column],
            // A row shown before its table was laid out (`table_columns`):
            // the columns share the width.
            None => {
                let step: Epx = (self.measure.width - border) / self.blocks.table_columns(index).len().max(1) as f32;
                (border + pad + step * column as f32, (step - border - pad * 2.0).max(Epx::ZERO))
            }
        };
        RectEpx { x, y: row.y + border + pad, w, h: (row.h - self.row_frame(index, &self.measure)).max(Epx::ZERO) }
    }

    /// Where table `table`'s columns sit (`column_places`), worked out
    /// once for `measure`: each as wide as its widest cell on one line
    /// when they all fit the text's width; else each its narrowest, and a
    /// share of the room left as it would be wider on one line, as a web
    /// page lays a table out.
    ///
    /// Returns the table's columns in `column_places`.
    fn table_columns(&mut self, table: usize, at: &ViewPlace<'_>, text: &dyn TextMeasure, scratch: &mut RichText) -> (usize, usize) {
        if self.columns.len() <= table {
            self.columns.resize(table + 1, NO_COLUMNS);
        }
        let kept: (u32, u32) = self.columns[table];
        if kept != NO_COLUMNS {
            return (kept.0 as usize, kept.1 as usize);
        }
        let rows: std::ops::Range<usize> = self.blocks.table_rows(table);
        let count: usize = self.blocks.table_columns(rows.start).len();
        let start: usize = self.column_places.len();
        // First each column's narrowest width and its width on one line.
        self.column_places.resize(start + count, (Epx::ZERO, Epx::ZERO));
        for row in rows {
            for (column, (from, to)) in self.blocks.cells_of(row).enumerate().take(count) {
                if from == to {
                    continue;
                }
                self.write_cell_words(row, from, to, at, text, scratch);
                let (narrowest, natural): (Epx, Epx) = cell_widths(scratch, at, text);
                let place: &mut (Epx, Epx) = &mut self.column_places[start + column];
                place.0 = place.0.max(narrowest);
                place.1 = place.1.max(natural).max(place.0);
            }
        }
        let (pad, border): (Epx, Epx) = (self.measure.table_pad, self.measure.table_border());
        let room: Epx = (self.measure.width - border * (count as f32 + 1.0) - pad * 2.0 * count as f32).max(Epx::ZERO);
        let (least, most): (Epx, Epx) = self.column_places[start..].iter().fold((Epx::ZERO, Epx::ZERO), |(least, most), place| (least + place.0, most + place.1));
        let share: f32 = if most <= room {
            1.0
        } else if least >= room || most <= least {
            0.0
        } else {
            ((room - least) / (most - least)).clamp(0.0, 1.0)
        };
        let mut x: Epx = border + pad;
        for place in &mut self.column_places[start..] {
            let w: Epx = place.0 + (place.1 - place.0) * share;
            *place = (x, w);
            x += w + pad * 2.0 + border;
        }
        self.columns[table] = (start as u32, (start + count) as u32);
        (start, start + count)
    }

    /// Writes the words of block `index` from byte `from` to `to` of its
    /// letters, one table cell, into `out`, as `write_words` writes a
    /// block.
    fn write_cell_words(&self, index: usize, from: usize, to: usize, at: &ViewPlace<'_>, text: &dyn TextMeasure, out: &mut RichText) {
        let pictures = |address: &str| {
            let found: FoundPicture = text.find_picture(address, at.folder);
            if found == FoundPicture::Loading {
                self.saw_loading.set(true);
            }
            self.looks.picture.picture_box(found)
        };
        out.set_styled_files(self.styled_files.as_ref(), None);
        self.blocks.write_cell_with(index, from, to, out, &pictures);
    }

    /// The width of table row `index`, from the text's left: from its
    /// first line to its last; the text's width before its columns are
    /// worked out.
    fn row_width(&self, index: usize) -> Epx {
        let last: Option<(Epx, Epx)> = self.blocks.table_of(index).and_then(|table| self.columns.get(table)).filter(|kept| **kept != NO_COLUMNS && kept.1 > kept.0).map(|kept| self.column_places[kept.1 as usize - 1]);
        match last {
            Some((x, w)) => x + w + self.measure.table_pad + self.measure.table_border(),
            None => self.measure.width,
        }
    }

    /// Where a block of `kind`'s words sit across their width: a picture
    /// alone in its paragraph where its text theme puts it, every other
    /// block at the left.
    fn halign_of(&self, kind: BlockKind) -> TextAlign {
        if kind == BlockKind::Picture { self.looks.picture.halign } else { TextAlign::Start }
    }

    /// Where byte `letter` of `shown`'s letters, from their start, sits in
    /// its words as written into `rich`: a picture shown in its words'
    /// place is one letter (U+FFFC), so a byte after it moves. A byte
    /// inside a shown picture's words is its letter's end; at their start,
    /// its letter's start.
    ///
    /// Needed by a selection: its places are bytes of the blocks' letters,
    /// and the text engine knows the words as written.
    fn written_at(&self, shown: &ShownBlock, letter: usize, rich: &RichText) -> usize {
        let (start, end): (usize, usize) = self.letters_of(shown);
        let mut shift: isize = 0;
        for picture in self.blocks.pictures_in(start, end) {
            let (from, to): (usize, usize) = (picture.start as usize - start, picture.end as usize - start);
            if letter < from {
                break;
            }
            let written: usize = (from as isize + shift) as usize;
            if !is_picture_shown(rich, written) {
                continue;
            }
            if letter == from {
                return written;
            }
            if letter <= to {
                return written + LINE_BOX_LETTER.len();
            }
            shift += LINE_BOX_LETTER.len() as isize - (to - from) as isize;
        }
        (letter as isize + shift).max(0) as usize
    }

    /// `written_at` the other way: the byte of `shown`'s letters, from
    /// their start, of byte `written` of its words as written into `rich`.
    /// A shown picture's letter's end is its words' end.
    fn letter_at_written(&self, shown: &ShownBlock, written: usize, rich: &RichText) -> usize {
        let (start, end): (usize, usize) = self.letters_of(shown);
        let mut shift: isize = 0;
        for picture in self.blocks.pictures_in(start, end) {
            let (from, to): (usize, usize) = (picture.start as usize - start, picture.end as usize - start);
            let at: usize = (from as isize + shift) as usize;
            if written < at {
                break;
            }
            if !is_picture_shown(rich, at) {
                continue;
            }
            if written == at {
                return from;
            }
            if written <= at + LINE_BOX_LETTER.len() {
                return to;
            }
            shift += LINE_BOX_LETTER.len() as isize - (to - from) as isize;
        }
        (written as isize - shift).max(0) as usize
    }

    /// Where `shown`'s letters start and end in the blocks' letters: its
    /// block's, or its cell's.
    fn letters_of(&self, shown: &ShownBlock) -> (usize, usize) {
        let start: usize = self.blocks.letters_start(shown.index as usize);
        (start + shown.letters.0 as usize, start + shown.letters.1 as usize)
    }

    /// Block `index`'s words and its whole block, from the text's left and
    /// `shown_from`.
    fn block_rects(&self, index: usize) -> (RectEpx, RectEpx) {
        let kind: BlockKind = self.blocks.kind(index);
        let (top, height): (Epx, Epx) = (self.tops.top(index) - self.shown_from, self.tops.height(index));
        if let BlockKind::TableRow { .. } = kind {
            let row: RectEpx = RectEpx { x: Epx::ZERO, y: top, w: self.row_width(index), h: height };
            return (row, row);
        }
        let lists: u8 = self.blocks.lists_around(index);
        let list_room: Epx = self.measure.list_room(kind, lists);
        let plate: RectEpx = RectEpx { x: list_room, y: top, w: (self.measure.width - list_room).max(Epx::ZERO), h: height };
        let pad: Epx = if kind == BlockKind::Code { self.measure.code_pad } else { Epx::ZERO };
        if let Some(place) = self.code_place(index) {
            let lines: RectEpx = place.lines.unwrap_or(RectEpx::ZERO);
            return (RectEpx { x: plate.x + pad + lines.x, y: plate.y + pad + lines.y, ..lines }, plate);
        }
        let width: Epx = self.widths.get(index).copied().unwrap_or_else(|| self.words_width(index, &self.measure));
        let words: RectEpx = RectEpx { x: self.measure.indent(kind, lists) + self.bullet_adds(index, &self.measure), y: top + pad, w: width, h: (height - pad * 2.0).max(Epx::ZERO) };
        (words, plate)
    }

    /// Whether a block holds the link `link`'s address: `None` for a link
    /// the text has none for.
    pub(crate) fn link_url(&self, link: crate::rich::LinkId) -> Option<&str> {
        self.blocks.link_url(link)
    }

    /// Carries out what presses, drags and keys asked of `selection` since
    /// the last frame, in their order, against the blocks shown now.
    ///
    /// Needed after the lay-out, which places the blocks the press saw:
    /// a drag past the view's edge scrolls, and its place is found in the
    /// blocks scrolled into view.
    pub(crate) fn resolve(&self, asks: &[SelectAsk], selection: &mut Option<Selection>, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure) {
        for ask in asks {
            match *ask {
                SelectAsk::Press { at: point, unit, is_extending, has_handles, carets: _ } => {
                    let Some(found) = self.unit_at(self.text_point(point), unit, at, rich_texts, text) else { continue };
                    let places: (SourceByte, SourceByte) = (self.sources.source_at(found.0, false), self.sources.source_at(found.1, true));
                    match selection {
                        Some(kept) if is_extending => {
                            kept.focus = places;
                            kept.unit = unit;
                        }
                        _ => *selection = Some(Selection { anchor: places, focus: places, unit, has_handles }),
                    }
                }
                SelectAsk::Drag { at: point } => {
                    let Some(kept) = selection.as_mut() else { continue };
                    if let Some(found) = self.unit_at(self.text_point(point), kept.unit, at, rich_texts, text) {
                        kept.focus = (self.sources.source_at(found.0, false), self.sources.source_at(found.1, true));
                    }
                }
                SelectAsk::Grab { is_end } => {
                    let Some(kept) = selection.as_mut() else { continue };
                    let (start, end): (SourceByte, SourceByte) = kept.range();
                    // The other end stays: as a start, or as an end.
                    kept.anchor = if is_end { (start, start) } else { (end, end) };
                    kept.focus = if is_end { (end, end) } else { (start, start) };
                    kept.unit = SelectUnit::Letter;
                }
                SelectAsk::All => {
                    let (start, end): (SourceByte, SourceByte) = (SourceByte(0), SourceByte(self.sources.source_len()));
                    let has_handles: bool = selection.is_some_and(|kept| kept.has_handles);
                    *selection = Some(Selection { anchor: (start, start), focus: (end, end), unit: SelectUnit::Letter, has_handles });
                }
                SelectAsk::Drop => *selection = None,
                SelectAsk::Menu { .. } => {}
                SelectAsk::Places { start, end } => {
                    let has_handles: bool = selection.is_some_and(|kept| kept.has_handles);
                    *selection = Some(Selection { anchor: (start, start), focus: (end, end), unit: SelectUnit::Letter, has_handles });
                }
            }
        }
    }

    /// `point`, in the Document's own space, as the places of what is shown are
    /// counted (`text_place`). Beside the view of lines that go on past it, it is
    /// at the view's edge: a drag there scrolls, and a press on a line's number is
    /// at the first letter that shows.
    fn text_point(&self, point: PointEpx) -> PointEpx {
        let mut x: Epx = point.x - self.text_origin.x;
        if self.sideways_range > Epx::ZERO {
            x = x.max(Epx::ZERO).min(self.view_width);
        }
        PointEpx { x: x + self.sideways, y: point.y - self.text_place().y }
    }

    /// The bytes of the blocks' letters that `unit` selects at `point`,
    /// from the text's top-left, in the blocks shown: a point above or
    /// below them is in the nearest one. `None` when no block shows.
    fn unit_at(&self, point: PointEpx, unit: SelectUnit, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure) -> Option<(usize, usize)> {
        let after: usize = self.shown.partition_point(|shown| shown.plate.y <= point.y);
        let mut place: usize = after.saturating_sub(1);
        // A table row's cells share its top: the cell under the point, the
        // first one when the point is left of every cell.
        while place > 0 && place < self.shown.len() && self.shown[place - 1].index == self.shown[place].index && point.x < self.shown[place].words.x - self.measure.table_pad {
            place -= 1;
        }
        let shown: &ShownBlock = self.shown.get(place)?;
        let (start, end): (usize, usize) = self.letters_of(shown);
        if unit == SelectUnit::Block && shown.kind == BlockKind::Line {
            let line: std::ops::Range<usize> = self.sources.whole_line(shown.index as usize);
            return Some((self.blocks.letters_start(line.start), self.blocks.letters_end(line.end - 1)));
        }
        if unit == SelectUnit::Block || start == end || !shown.has_words {
            return Some((if unit == SelectUnit::Block { start } else { end }, end));
        }
        let written: &RichText = &rich_texts[shown.rich.index()];
        let rich: ShownRich<'_> = ShownRich { rich: written.as_rich_str().zoomed(at.measure.zoom), font_size: at.measure.font_size, rect: shown.words, halign: shown.halign, valign: TextAlign::Start, is_wrapped: at.measure.is_folded(), font: at.font };
        // Above the first block shown, the start of its first line.
        let point: PointEpx = if point.y < shown.words.y { PointEpx { x: shown.words.x, y: shown.words.y } } else { point };
        if unit == SelectUnit::Word {
            let word: std::ops::Range<usize> = text.rich_word_at(rich, point);
            let (from, to): (usize, usize) = (self.letter_at_written(shown, word.start, written), self.letter_at_written(shown, word.end, written));
            return Some((start + from.min(end - start), start + to.min(end - start)));
        }
        let letter: usize = start + self.letter_at_written(shown, text.rich_index_at(rich, point), written).min(end - start);
        Some((letter, letter))
    }

    /// Makes the rectangles of the selected words of the shown blocks
    /// (`marks`), `selected` bytes of the blocks' letters in their order,
    /// one selection or many, and the places of the selection's handles when
    /// it has them.
    ///
    /// `breaks`: for a text that is typed in, the places in the text that are
    /// selected, so a blank line whose end is selected shows a mark.
    ///
    /// Needed after each lay-out that changed the shown blocks or the
    /// selection: a block that stays in view keeps its marks, so a scroll
    /// asks the text engine nothing.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn mark(&mut self, selected: &[(usize, usize)], breaks: &[(SourceByte, SourceByte)], has_handles: bool, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure) {
        std::mem::swap(&mut self.marks, &mut self.marks_before);
        self.marks.clear();
        self.handles = [None, None];
        for place in 0..self.shown.len() {
            let shown: ShownBlock = self.shown[place];
            let (start, end): (usize, usize) = self.letters_of(&shown);
            // The selections in this block: one, as a rule.
            let here: usize = selected.partition_point(|(_, to)| *to <= start);
            let here: &[(usize, usize)] = &selected[here..];
            let here: &[(usize, usize)] = &here[..here.partition_point(|(from, _)| *from < end)];
            let part = |(from, to): (usize, usize)| ((from.max(start) - start) as u32, (to.min(end) - start) as u32);
            let wanted: (u32, u32) = match here {
                [one] => part(*one),
                _ => NOT_MARKED,
            };
            let first: usize = self.marks.len();
            // A blank line has no words to keep the marks of.
            if start < end && wanted != NOT_MARKED && shown.marked == wanted && !self.are_marks_stale {
                self.marks.extend_from_slice(&self.marks_before[shown.marks.0 as usize..shown.marks.1 as usize]);
            } else if !here.is_empty() {
                let mut marks: Vec<RectEpx> = std::mem::take(&mut self.marks);
                self.range_rects(&shown, here.iter().map(|(from, to)| ((*from).max(start) - start, (*to).min(end) - start)), at, rich_texts, text, &mut marks);
                self.marks = marks;
            }
            if start == end && !breaks.is_empty() {
                let line: SourceByte = self.sources.line_start(shown.index as usize);
                if breaks.get(breaks.partition_point(|(_, to)| *to <= line)).is_some_and(|(from, _)| *from <= line) {
                    self.marks.push(RectEpx { x: Epx::ZERO, y: Epx::ZERO, w: shown.words.h * crate::field::EMPTY_LINE_MARK, h: shown.words.h });
                }
            }
            let marks: &[RectEpx] = &self.marks[first..];
            if has_handles && let Some(&(from, to)) = selected.first() {
                let origin: PointEpx = PointEpx { x: shown.words.x, y: shown.words.y };
                // A selection from the tab before a cell starts in the cell.
                let tab: usize = usize::from(shown.letters.0 > 0);
                if (start - tab..end).contains(&from)
                    && let Some(first_mark) = marks.first()
                {
                    self.handles[0] = Some(PointEpx { x: origin.x + first_mark.x, y: origin.y + first_mark.bottom() });
                }
                if to > start
                    && to <= end
                    && let Some(last_mark) = marks.last()
                {
                    self.handles[1] = Some(PointEpx { x: origin.x + last_mark.right(), y: origin.y + last_mark.bottom() });
                }
            }
            self.shown[place].marks = (first as u32, self.marks.len() as u32);
            self.shown[place].marked = wanted;
        }
        self.are_marks_stale = false;
        self.marked_for.clear();
        self.marked_for.extend_from_slice(selected);
    }

    /// Highlights `places` of the text code wrote, as `sources` maps them
    /// to bytes of the blocks' letters: their words get rectangles at the
    /// next `light`.
    pub(crate) fn set_highlights(&mut self, places: &[(SourceByte, SourceByte)]) {
        self.highlights.clear();
        for (start, end) in places {
            let (from, to): (usize, usize) = (self.sources.words_at(*start), self.sources.words_at(*end));
            if from < to {
                self.highlights.push((from, to));
            }
        }
        self.restamp_highlights();
    }

    /// Makes every shown block's highlight rectangles stale.
    fn restamp_highlights(&mut self) {
        self.highlight_stamp = (self.highlight_stamp + 1) % NOT_LIT;
    }

    /// Whether `light` has work: the shown blocks changed
    /// (`is_shown_changed`), or the highlights, the width or the font did,
    /// and there are highlights to show or to take away.
    pub(crate) fn is_light_owed(&self, is_shown_changed: bool) -> bool {
        (is_shown_changed || self.lit_stamp != self.highlight_stamp) && !(self.highlights.is_empty() && self.lit.is_empty())
    }

    /// Makes the rectangles of the highlighted words of the shown blocks
    /// (`lit`).
    ///
    /// Needed after each lay-out that changed the shown blocks or the
    /// highlights: a block that stays in view keeps its rectangles, so a
    /// scroll asks the text engine nothing.
    pub(crate) fn light(&mut self, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure) {
        let before: Vec<RectEpx> = std::mem::take(&mut self.lit);
        let mut lit: Vec<RectEpx> = std::mem::take(&mut self.lit_before);
        lit.clear();
        for place in 0..self.shown.len() {
            let shown: ShownBlock = self.shown[place];
            let first: usize = lit.len();
            if shown.lit_stamp == self.highlight_stamp {
                lit.extend_from_slice(&before[shown.lit.0 as usize..shown.lit.1 as usize]);
            } else {
                let (start, end): (usize, usize) = self.letters_of(&shown);
                let from: usize = self.highlights.partition_point(|(_, to)| *to <= start);
                let here = self.highlights[from..].iter().take_while(|(place_start, _)| *place_start < end);
                self.range_rects(&shown, here.map(|(from, to)| ((*from).max(start) - start, (*to).min(end) - start)), at, rich_texts, text, &mut lit);
            }
            self.shown[place].lit = (first as u32, lit.len() as u32);
            self.shown[place].lit_stamp = self.highlight_stamp;
        }
        self.lit = lit;
        self.lit_before = before;
        self.lit_stamp = self.highlight_stamp;
    }

    /// Adds to `out` the rectangles of `places` of `shown`'s letters, each
    /// the bytes it starts and ends at, from the letters' start, in their
    /// order. The rectangles are from the words' top-left.
    fn range_rects(&self, shown: &ShownBlock, places: impl Iterator<Item = (usize, usize)>, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure, out: &mut Vec<RectEpx>) {
        if !shown.has_words {
            return;
        }
        let written: &RichText = &rich_texts[shown.rich.index()];
        let rich: ShownRich<'_> = ShownRich { rich: written.as_rich_str().zoomed(at.measure.zoom), font_size: at.measure.font_size, rect: RectEpx { x: Epx::ZERO, y: Epx::ZERO, ..shown.words }, halign: shown.halign, valign: TextAlign::Start, is_wrapped: at.measure.is_folded(), font: at.font };
        let ranges: Vec<std::ops::Range<usize>> = places.map(|(from, to)| self.written_at(shown, from, written)..self.written_at(shown, to, written)).collect();
        if !ranges.is_empty() {
            text.rich_range_rects(rich, &ranges, out);
        }
    }

    /// Where the selection's handles hang from, in the Document's own
    /// space: the bottom of its first letter and of its last, each `None`
    /// when its end is not in view or the selection has none.
    pub(crate) fn handle_points(&self) -> [Option<PointEpx>; 2] {
        self.handles.map(|handle| handle.map(|point| point + self.text_place()))
    }

    /// Every place whose words show `words` (`Runtime::find_words`), each in
    /// one block: two blocks' letters follow each other with nothing between.
    pub(crate) fn find_words(&self, words: &str) -> Vec<std::ops::Range<SourceByte>> {
        let mut found: Vec<std::ops::Range<SourceByte>> = Vec::new();
        for index in 0..self.blocks.len() {
            let start: usize = self.blocks.letters_start(index);
            found.extend(crate::runtime::places_in(self.blocks.letters_of(index), words).map(|place| self.sources.source_at(start + place.start, false)..self.sources.source_at(start + place.end, true)));
        }
        found
    }

    /// The words of the blocks' letters `from` to `to`, as a copy hands
    /// them on: as shown, with no bullet, no number and no mark; a line
    /// break between two lines of plain text, two items of a list or two
    /// rows of a table, an empty line between other blocks; a tab between
    /// two cells of a row, so a spreadsheet takes a table pasted as one. A
    /// rule gives nothing.
    pub(crate) fn selected_words(&self, from: usize, to: usize) -> String {
        let mut out: String = String::new();
        if from >= to || self.blocks.is_empty() {
            return out;
        }
        let mut before: Option<BlockKind> = None;
        for index in self.blocks.block_of_letter(from)..self.blocks.len() {
            let (start, end): (usize, usize) = (self.blocks.letters_start(index), self.blocks.letters_end(index));
            if start >= to && before.is_some() {
                break;
            }
            let kind: BlockKind = self.blocks.kind(index);
            if kind == BlockKind::Rule {
                continue;
            }
            if let Some(before) = before {
                let is_tight: bool = matches!((before, kind), (BlockKind::Line, BlockKind::Line) | (BlockKind::ListItem { .. }, BlockKind::ListItem { .. }) | (BlockKind::TableRow { .. }, BlockKind::TableRow { is_head: false }));
                if kind != BlockKind::Line || !self.sources.goes_on(index) {
                    out.push_str(if is_tight { "\n" } else { "\n\n" });
                }
            }
            out.push_str(self.blocks.letters(from.max(start)..to.min(end).max(from.max(start))));
            before = Some(kind);
        }
        out
    }
}

impl crate::page::Page {
    /// Where the caret added last to the Document `node`, which is typed in,
    /// shows in the page's space (`rects`, the page's last layout). `None`
    /// when it is out of view, or the Document has not the keyboard.
    ///
    /// Needed by a host whose OS shows a list of choices while letters are
    /// composed: it goes beside the caret.
    pub fn caret_box(&self, node: NodeId, rects: &[RectEpx]) -> Option<RectEpx> {
        let view: &DocumentView = self.documents.iter().find(|view| view.node == node)?;
        let (rect, caret): (RectEpx, RectEpx) = (*rects.get(node.index())?, view.newest_caret?);
        let place: PointEpx = view.text_place();
        let own: RectEpx = RectEpx { x: place.x + caret.x, y: place.y + caret.y, ..caret };
        let shown: RectEpx = RectEpx { x: rect.x + own.x, y: rect.y + own.y, ..own };
        (shown.bottom() > rect.y && shown.y < rect.bottom() && !view.is_beside_view(own)).then_some(shown)
    }

    /// Where the selected words of the Document `node` show, in the
    /// page's space: the box around their marks in view, inside the
    /// Document's rectangle (`rects`, the page's last layout). `None`
    /// when no selected word shows.
    ///
    /// Needed by a host that docks its edit bar (copy, all) at a
    /// selection: a Document can be taller than the window.
    pub fn selection_box(&self, node: NodeId, rects: &[RectEpx]) -> Option<RectEpx> {
        let view: &DocumentView = self.documents.iter().find(|view| view.node == node)?;
        let rect: RectEpx = *rects.get(node.index())?;
        let origin: PointEpx = rect.origin() + view.text_place();
        let (mut left, mut top, mut right, mut bottom): (Epx, Epx, Epx, Epx) = (Epx(f32::MAX), Epx(f32::MAX), Epx(f32::MIN), Epx(f32::MIN));
        for shown in &view.shown {
            for mark in &view.marks[shown.marks.0 as usize..shown.marks.1 as usize] {
                let (x, y): (Epx, Epx) = (origin.x + shown.words.x + mark.x, origin.y + shown.words.y + mark.y);
                left = left.min(x);
                top = top.min(y);
                right = right.max(x + mark.w);
                bottom = bottom.max(y + mark.h);
            }
        }
        let (left, top, right, bottom): (Epx, Epx, Epx, Epx) = (left.max(rect.x), top.max(rect.y), right.min(rect.right()), bottom.min(rect.bottom()));
        (left < right && top < bottom).then_some(RectEpx { x: left, y: top, w: right - left, h: bottom - top })
    }
}

/// Whether `rich`, a block's words as written, shows a picture at byte
/// `at`: a picture's box sits there.
fn is_picture_shown(rich: &RichText, at: usize) -> bool {
    rich.as_rich_str().boxes().iter().any(|line_box| line_box.at as usize == at && line_box.is_picture())
}

/// The room above a block of `kind` that follows one of `before`: none
/// between two lines of plain text, a third of `spacing` between two
/// items of a list, half as much again above a heading.
fn gap_between(before: BlockKind, kind: BlockKind, spacing: Epx) -> Epx {
    match (before, kind) {
        (BlockKind::Line, BlockKind::Line) | (BlockKind::TableRow { .. }, BlockKind::TableRow { is_head: false }) => Epx::ZERO,
        (BlockKind::ListItem { .. }, BlockKind::ListItem { .. }) => spacing / 3.0,
        (_, BlockKind::Heading(_)) => spacing * 1.5,
        _ => spacing,
    }
}

/// A table cell's words, written into `rich`: the narrowest width they
/// fold to, each picture in them 0 wide (a picture is made smaller to any
/// width), and their width on one line.
fn cell_widths(rich: &RichText, at: &ViewPlace<'_>, text: &dyn TextMeasure) -> (Epx, Epx) {
    let words: RichStr<'_> = rich.as_rich_str().zoomed(at.measure.zoom);
    let natural: Epx = text.measure_rich(words, at.measure.font_size, None, at.font).w;
    let narrowest: Epx = if words.boxes().iter().any(|line_box| line_box.is_picture()) { narrowest_with_pictures(words, at, text) } else { text.narrowest_wrap_rich(words, at.measure.font_size, at.font) };
    (narrowest, natural)
}

/// `narrowest_wrap_rich` of `words` with each picture 0 wide.
#[cold]
#[inline(never)]
fn narrowest_with_pictures(words: RichStr<'_>, at: &ViewPlace<'_>, text: &dyn TextMeasure) -> Epx {
    let mut boxes: Vec<LineBox> = words.boxes().to_vec();
    for line_box in boxes.iter_mut().filter(|line_box| line_box.is_picture()) {
        line_box.size.w = Epx::ZERO;
    }
    text.narrowest_wrap_rich(words.with_boxes(&boxes), at.measure.font_size, at.font)
}

/// The room left of a Document's text that the numbers of its `lines`
/// lines take (`line_numbers=true`): the largest number's width, then the
/// room before the words. Measured again only when the count of digits or
/// the font size changed since `view`'s last.
///
/// Needed so the text moves right by as much as its numbers need: a file
/// of 9 lines and one of 12,000 differ by four digits.
pub(crate) fn line_number_room(view: &mut DocumentView, lines: usize, font_size: Epx, font: Option<&str>, text: &dyn TextMeasure) -> Epx {
    let digits: usize = line_number_digits(lines);
    if view.gutter_for != (digits, font_size) {
        view.gutter_for = (digits, font_size);
        view.gutter = line_number_width(digits, font_size, font, text);
    }
    view.gutter
}

/// The most digits a line's number has a margin for: the count of digits
/// of the number of the last of `lines` lines.
fn line_number_digits(lines: usize) -> usize {
    (lines.max(1).ilog10() as usize + 1).min(LINE_NUMBER_ZEROS.len())
}

/// The digits the widest line number is measured as.
const LINE_NUMBER_ZEROS: &str = "00000000000000000000";

/// The room left of the text that numbers of `digits` digits take: their
/// width, then the room before the words.
fn line_number_width(digits: usize, font_size: Epx, font: Option<&str>, text: &dyn TextMeasure) -> Epx {
    text.measure(&LINE_NUMBER_ZEROS[..digits], font_size, None, font).w + font_size * LINE_NUMBER_GAP_EM
}

/// How tall Document `node` is with all of its text: its statics
/// (`statics` tall), its `spacing=` under them, and its text's blocks laid
/// out one by one as its view lays them out, `width` wide inside, up to
/// `cap`. `None` for the width: as wide as the words are.
///
/// Needed so a Document that hugs its words (`height=hug`, capped with
/// `max_height=`) is as tall as they are in the frame its text changes,
/// not the next: its view lays its text out after the layout. `boxes`: the
/// layout that asks, which measures the boxes of its templates too.
///
/// Gotcha: a table's rows take their guessed heights; a picture by a path
/// relative to the text's folder, and a task's Check, take the room they
/// take with no picture and no Check of the page's.
#[allow(clippy::too_many_arguments)]
pub(crate) fn hug_height(page: &Page, res: &Resolved, node: NodeId, width: Option<Epx>, statics: Epx, cap: Epx, text: &dyn TextMeasure, boxes: &Lay<'_>) -> Epx {
    let Some(view) = page.documents.iter().find(|view| view.node == node) else { return statics.min(cap) };
    if view.blocks.is_empty() {
        return statics.min(cap);
    }
    let font_size: Epx = res.text_size(page, node);
    let text_top: Epx = if statics > Epx::ZERO { statics + res.length(page, node, PropKey::Spacing).unwrap_or(font_size * SPACING_EM) } else { Epx::ZERO };
    let font_key: StrId = res.font(page, node).unwrap_or(NO_STR);
    let font: Option<&str> = (font_key != NO_STR).then(|| &*page.strings[font_key]);
    // A Document asked for its widest: nothing folds.
    let width: Epx = if view.is_folded(page, res) { width.unwrap_or(UNFOLDED_WIDTH) } else { UNFOLDED_WIDTH };
    let is_numbered: bool = res.bool(page, node, PropKey::LineNumbers).unwrap_or(false) && view.blocks.kind(0) == BlockKind::Line;
    let gutter: Epx = if is_numbered { line_number_width(line_number_digits(view.blocks.len()), font_size, font, text) } else { Epx::ZERO };
    let at: ViewPlace<'_> = ViewPlace {
        measure: Measure::of(page, res, node, &view.looks, if width < UNFOLDED_WIDTH { (width - gutter).max(Epx::ZERO) } else { width }),
        task_checks: &[],
        font,
        bullet: if view.looks.bullet == NO_STR { BULLET } else { &page.strings[view.looks.bullet] },
        caret: None,
        moves_by: Epx::ZERO,
        folder: None,
        view_width: width,
        view_height: cap,
        room_above: Epx::ZERO,
        room_below: Epx::ZERO,
        keeps_at: PointEpx::ZERO,
        scroll: PointEpx::ZERO,
        scrolls_past_end: false,
        text_top,
        is_numbered,
    };
    (text_top + view.text_height(&at, text, boxes, (cap - text_top).max(Epx::ZERO))).min(cap)
}

/// Writes an item's bullet, or its number and a dot, into `out`.
fn write_marker(number: Option<u64>, bullet: &str, out: &mut RichText) {
    out.clear();
    match number {
        Some(number) => {
            let mut digits: [u8; 24] = [0; 24];
            out.push(number_text(number, &mut digits));
            out.push(".");
        }
        None => out.push(bullet),
    }
}

/// What a Document's text needs to be read into blocks on another thread:
/// the formats of its Markdown parts, from the Document's size, color and
/// text theme (`Runtime::text_reader`). A value that goes to any thread.
///
/// Needed so a long text is read away from the window's thread: a file of
/// 8 MB takes about 70 ms to read into blocks, and the window would stop
/// that long at its open and at each save.
///
/// Gotcha: its formats are the ones of the frame it was taken at. A read
/// shown after the Document's looks changed (a theme turned dark) is read
/// again on the window's thread (`Runtime::set_read_text`).
///
/// ```ignore
/// let reader: TextReader = runtime.text_reader(&page, doc);
/// std::thread::spawn(move || to_page.send(reader.read_markdown(text)));
/// // Back on the window's thread:
/// runtime.set_read_text(&mut page, doc, read);
/// ```
#[derive(Clone, Debug)]
pub struct TextReader {
    #[cfg(feature = "markdown")]
    pub(crate) formats: crate::markdown::MarkdownFormats,
    /// The colors of code's words (`read_code`), from the Document's
    /// text color.
    pub(crate) code: crate::syntax::CodeColors,
}

impl TextReader {
    /// `text`, Markdown, read into blocks as `Runtime::set_markdown` reads
    /// it.
    #[cfg(feature = "markdown")]
    pub fn read_markdown(&self, text: String) -> ReadText {
        let mut read: ReadBlocks = ReadBlocks { formats: Some(self.formats.clone()), ..ReadBlocks::default() };
        crate::markdown::read_markdown_mapped(&text, &self.formats, &mut read.blocks, &mut read.sources);
        ReadText { text, read }
    }

    /// `text`, plain, read into blocks as `Runtime::set_text` reads it on
    /// a Document: a block a line.
    pub fn read_plain(&self, text: String) -> ReadText {
        let mut read: ReadBlocks = ReadBlocks::default();
        read_plain(&text, &mut read.blocks, &mut read.sources);
        ReadText { text, read }
    }

    /// `text`, code in `syntax`'s language, read as `read_plain` reads
    /// it, each word in its color (`syntax::CodeColors`, Godot's script
    /// editor's): its keywords, its names, its strings and its comments
    /// apart at a glance. `Syntax::of_file` knows a file's language by its
    /// name. With `Syntax::None`, `read_plain`.
    ///
    /// Gotcha: when the Document's colors changed since its reader was
    /// taken (its text turned light), the next frame reads the text
    /// again itself, in the new colors.
    pub fn read_code(&self, text: String, syntax: crate::syntax::Syntax) -> ReadText {
        self.read_code_start(text, syntax, usize::MAX)
    }

    /// `text` as `read_code` reads it, with the colors of its first `colored`
    /// bytes alone: what comes after them is plain until `read_code`'s read of
    /// the same text is shown.
    ///
    /// Needed for a large file: its colors take 10 to 20 ms a megabyte, its
    /// lines alone 2. A thread hands out this read first and the whole one
    /// after it, and the first screen shows at once. Nothing moves when the
    /// other colors come: a color takes no room.
    ///
    /// Gotcha: once the text is typed in, or its colors change, the next frame
    /// reads all of it itself.
    pub fn read_code_start(&self, text: String, syntax: crate::syntax::Syntax, colored: usize) -> ReadText {
        let is_code: bool = syntax != crate::syntax::Syntax::None;
        let mut read: ReadBlocks = ReadBlocks { syntax, code: is_code.then(|| self.code.clone()), is_start: is_code && colored < text.len(), ..ReadBlocks::default() };
        read_code(&text, syntax, &self.code, colored, &mut read.blocks, &mut read.sources);
        ReadText { text, read }
    }
}

/// A text read into blocks by a `TextReader`, on any thread, for
/// `Runtime::set_read_text` to show on its Document.
#[derive(Clone, Debug)]
pub struct ReadText {
    pub(crate) text: String,
    pub(crate) read: ReadBlocks,
}

impl ReadText {
    /// The text as it was written: Markdown's marks and all.
    pub fn text(&self) -> &str {
        &self.text
    }

    /// Whether the text was read as Markdown (`TextReader::read_markdown`),
    /// and not as plain text.
    pub fn is_markdown(&self) -> bool {
        self.read.is_markdown()
    }
}

/// The blocks of a `ReadText`, apart from its text: what a Document keeps
/// until its next frame shows them (`Runtime::read_documents`).
#[derive(Clone, Debug, Default)]
pub(crate) struct ReadBlocks {
    pub(crate) blocks: Blocks,
    pub(crate) sources: SourceMap,
    /// The formats a Markdown text was read in; `None` for plain text.
    #[cfg(feature = "markdown")]
    pub(crate) formats: Option<crate::markdown::MarkdownFormats>,
    /// The language a plain text was colored as (`TextReader::read_code`).
    pub(crate) syntax: crate::syntax::Syntax,
    /// The colors it was colored in; `None` for a text not colored.
    pub(crate) code: Option<crate::syntax::CodeColors>,
    /// Only its first part has its colors (`TextReader::read_code_start`).
    pub(crate) is_start: bool,
}

impl ReadBlocks {
    pub(crate) fn is_markdown(&self) -> bool {
        #[cfg(feature = "markdown")]
        return self.formats.is_some();
        #[cfg(not(feature = "markdown"))]
        false
    }
}

/// Reads `source`, plain text, into `out`, emptied first: a block a line
/// (`BlockKind::Line`), or one for each piece of a very long one (`pieces`),
/// its letters as written, a `\r` before a line's end dropped. Where each line
/// came from goes into `sources`, emptied first.
pub(crate) fn read_plain(source: &str, out: &mut Blocks, sources: &mut SourceMap) {
    out.clear();
    sources.clear();
    let mut at: usize = 0;
    for line in source.split('\n') {
        read_plain_line(line.strip_suffix('\r').unwrap_or(line), at, out, sources);
        at += line.len() + 1;
    }
    sources.end(out.letters_len(), source.len());
}

/// Reads `source`, code in `syntax`'s language, into `out` as `read_plain`
/// does, each word that is a keyword, a kind, a property and so on in its
/// format of `colors`: those in its first `colored` bytes.
pub(crate) fn read_code(source: &str, syntax: crate::syntax::Syntax, colors: &crate::syntax::CodeColors, colored: usize, out: &mut Blocks, sources: &mut SourceMap) {
    if syntax == crate::syntax::Syntax::None {
        return read_plain(source, out, sources);
    }
    out.clear();
    sources.clear();
    let mut at: usize = 0;
    let mut state: LineState = LineState::default();
    let mut formats: CodeFormats<'_> = CodeFormats::new(colors);
    for raw in source.split('\n') {
        let line: &str = raw.strip_suffix('\r').unwrap_or(raw);
        if at < colored {
            read_start_of_code_line(line, colored - at, at, syntax, &mut formats, &mut state, out, sources);
        } else {
            read_plain_line(line, at, out, sources);
        }
        at += raw.len() + 1;
    }
    sources.end(out.letters_len(), source.len());
}

/// Adds `line`, a line of plain text with no line end, to `out` as a block;
/// one at byte `at` of the text, for `sources`.
fn read_plain_line(line: &str, at: usize, out: &mut Blocks, sources: &mut SourceMap) {
    if line.len() > pieces::MOST_WHOLE {
        PiecesOut::new(line, at, LineState::default(), out, sources).push(0, line.len(), None);
        return;
    }
    out.push_block(BlockKind::Line);
    sources.note_line(out.letters_len(), at, LineState::default(), false);
    out.push(line);
}

/// A very long line on its way into blocks, a block for each piece.
struct PiecesOut<'a> {
    line: &'a str,
    /// Where the line starts in the text, and what it starts inside of.
    at: usize,
    starts_in: LineState,
    /// Where the piece being written ends in the line.
    end: usize,
    out: &'a mut Blocks,
    sources: &'a mut SourceMap,
}

impl<'a> PiecesOut<'a> {
    fn new(line: &'a str, at: usize, starts_in: LineState, out: &'a mut Blocks, sources: &'a mut SourceMap) -> PiecesOut<'a> {
        out.push_block(BlockKind::Line);
        sources.note_line(out.letters_len(), at, starts_in, false);
        PiecesOut { line, at, starts_in, end: pieces::piece_end(line, 0), out, sources }
    }

    /// Writes the bytes `from` to `to` of the line, right after those written
    /// before, in `format`.
    fn push(&mut self, mut from: usize, to: usize, format: Option<FormatId>) {
        let line: &str = self.line;
        let write = |out: &mut Blocks, from: usize, to: usize| match format {
            _ if from == to => {}
            Some(format) => out.push_in(&line[from..to], format),
            None => out.push(&line[from..to]),
        };
        while to > self.end {
            write(self.out, from, self.end);
            from = self.end;
            self.sources.note_line(self.out.letters_len(), self.at + from, self.starts_in, true);
            self.out.push_block(BlockKind::Line);
            self.end = pieces::piece_end(line, from);
        }
        write(self.out, from, to);
    }
}

/// Adds `line`, a line of code with no line end, to `out` as a block, its
/// words in their colors. `state`: as `Syntax::words` takes and leaves it.
/// `at`: the byte of the text it starts at, for `sources`.
fn read_code_line(line: &str, at: usize, syntax: crate::syntax::Syntax, formats: &mut CodeFormats<'_>, state: &mut LineState, out: &mut Blocks, sources: &mut SourceMap) {
    read_start_of_code_line(line, usize::MAX, at, syntax, formats, state, out, sources);
}

/// `read_code_line`, with the colors of the line's first `colored` bytes
/// alone.
#[allow(clippy::too_many_arguments)]
fn read_start_of_code_line(line: &str, colored: usize, at: usize, syntax: crate::syntax::Syntax, formats: &mut CodeFormats<'_>, state: &mut LineState, out: &mut Blocks, sources: &mut SourceMap) {
    let colored: &str = &line[..line.floor_char_boundary(colored)];
    if line.len() > pieces::MOST_WHOLE {
        // Read whole, and cut after: a piece may start in the middle of a
        // string or of a word.
        let mut cut: PiecesOut<'_> = PiecesOut::new(line, at, *state, out, sources);
        let mut written: usize = 0;
        syntax.words(colored, state, |start, end, word| {
            let plain: FormatId = formats.plain(cut.out);
            cut.push(written, start, Some(plain));
            let colored: FormatId = formats.of(word, cut.out);
            cut.push(start, end, Some(colored));
            written = end;
        });
        let plain: FormatId = formats.plain(cut.out);
        cut.push(written, line.len(), Some(plain));
        return;
    }
    sources.note_line(out.letters_len(), at, *state, false);
    out.push_block(BlockKind::Line);
    let mut written: usize = 0;
    syntax.words(colored, state, |start, end, word| {
        if written < start {
            let plain: FormatId = formats.plain(out);
            out.push_in(&line[written..start], plain);
        }
        let colored: FormatId = formats.of(word, out);
        out.push_in(&line[start..end], colored);
        written = end;
    });
    if written < line.len() {
        let plain: FormatId = formats.plain(out);
        out.push_in(&line[written..], plain);
    }
}

/// Where the formats of code's words are among those of the `Blocks` it is
/// read into: each is looked for once, at its first word.
///
/// Needed because a megabyte of code has 50,000 colored words: a look through
/// the formats at each took half of the time to read it.
///
/// WARNING: good for one `Blocks`, until it is cleared.
struct CodeFormats<'a> {
    colors: &'a crate::syntax::CodeColors,
    ids: [Option<FormatId>; crate::syntax::CodeWord::COUNT],
    plain: Option<FormatId>,
}

impl<'a> CodeFormats<'a> {
    fn new(colors: &'a crate::syntax::CodeColors) -> CodeFormats<'a> {
        CodeFormats { colors, ids: [None; crate::syntax::CodeWord::COUNT], plain: None }
    }

    fn of(&mut self, word: crate::syntax::CodeWord, blocks: &mut Blocks) -> FormatId {
        *self.ids[word as usize].get_or_insert_with(|| blocks.format_id(self.colors.of(word)))
    }

    /// The format of what is between the words.
    fn plain(&mut self, blocks: &mut Blocks) -> FormatId {
        *self.plain.get_or_insert_with(|| blocks.format_id(&crate::rich::TextFormat::PLAIN))
    }
}

/// How a Document draws its blocks: its own text's words, and the colors
/// of what it draws beside them.
pub(crate) struct DocumentLook {
    pub(crate) font_size: Epx,
    /// How much larger than written it shows; `font_size` is at it.
    pub(crate) zoom: f32,
    pub(crate) font: StrId,
    /// The text's color, the node's opacity in it.
    pub(crate) color: Color_Straight_Srgb_4xU8_RGBA,
    /// The node's opacity, for a block of code's plate.
    pub(crate) opacity: f32,
    /// The highlight under selected words (`selection_color=`).
    pub(crate) selection: Color_Straight_Srgb_4xU8_RGBA,
    /// The color under the words code highlighted (`highlight_color=`).
    pub(crate) highlight: Color_Straight_Srgb_4xU8_RGBA,
    /// The color behind the lines the carets are on (`caret_line_color=`).
    pub(crate) caret_line: Option<Color_Straight_Srgb_4xU8_RGBA>,
    /// The Document's box, inside its border.
    pub(crate) inside: RectEpx,
}

/// Pushes the draws of `view`'s shown blocks onto `out`, the text's
/// top-left at `origin` on screen: a block of code's plate, a quote's
/// bars, a rule, an item's bullet or number, a table's lines and its head
/// row's plate, and each block's words.
///
/// Lines that moved left are cut where their numbers end, which stay in place.
pub(crate) fn push_draws(view: &DocumentView, origin: PointEpx, look: &DocumentLook, out: &mut Vec<Draw>) {
    let moved = |rect: RectEpx| RectEpx { x: rect.x + origin.x, y: rect.y + origin.y, ..rect };
    let [red, green, blue, alpha]: [u8; 4] = look.color.0;
    let line: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([red, green, blue, ((u32::from(alpha) * LINE_SHARE + 127) / 255) as u8]);
    let looks: &BlockLooks = &view.looks;
    let quote_bar: Color_Straight_Srgb_4xU8_RGBA = looks.quote_bar.map_or(line, |color| crate::draw::mul_alpha(color, look.opacity));
    let rule: Color_Straight_Srgb_4xU8_RGBA = looks.rule.map_or(line, |color| crate::draw::mul_alpha(color, look.opacity));
    let table_line: Color_Straight_Srgb_4xU8_RGBA = looks.table.border.map_or(line, |color| crate::draw::mul_alpha(color, look.opacity));
    let no_border: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT;
    let em: Epx = look.font_size;
    let table_border: Epx = view.measure.table_border();
    // What of a line does not move left with it: what is behind the caret's
    // line, and its number, at the right of the room left of the text, on the
    // line's first row.
    let push_still = |shown: &ShownBlock, out: &mut Vec<Draw>| {
        let (x, plate): (Epx, RectEpx) = (origin.x + view.sideways, moved(shown.plate));
        let caret_line: Option<Color_Straight_Srgb_4xU8_RGBA> = look.caret_line.filter(|_| view.caret_lines.contains(&shown.index));
        if let Some(color) = caret_line {
            crate::draw::push_shown(out, Draw::Quad { rect: RectEpx { x, w: (look.inside.right() - x).max(Epx::ZERO), ..plate }, color, corner: Epx::ZERO, border: Epx::ZERO, border_color: no_border });
        }
        if shown.kind == BlockKind::Line && shown.marker != NO_RICH {
            let room: Epx = (view.gutter - em * LINE_NUMBER_GAP_EM).max(Epx::ZERO);
            let marker: RectEpx = RectEpx { x: x - view.gutter, w: room, ..plate };
            let dim: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([red, green, blue, ((u32::from(alpha) * LINE_NUMBER_SHARE + 127) / 255) as u8]);
            let color: Color_Straight_Srgb_4xU8_RGBA = if caret_line.is_some() { look.color } else { dim };
            crate::draw::push_shown(out, Draw::RichText { rect: marker, rich: shown.marker, font_size: look.font_size, scale: look.zoom, color, halign: TextAlign::End, valign: TextAlign::Start, wrap: false, font: look.font });
        }
    };
    // With no numbers, the Document's own edge cuts its lines.
    let is_cut: bool = view.sideways > Epx::ZERO && view.gutter > Epx::ZERO;
    if is_cut {
        for shown in &view.shown {
            push_still(shown, out);
        }
        let left: Epx = origin.x + view.sideways;
        out.push(Draw::ClipPush(RectEpx { x: left, w: (look.inside.right() - left).max(Epx::ZERO), ..look.inside }));
    }
    for shown in &view.shown {
        let plate: RectEpx = moved(shown.plate);
        let words: RectEpx = moved(shown.words);
        if !is_cut {
            push_still(shown, out);
        }
        match shown.kind {
            BlockKind::Code => {
                if let Some(color) = looks.code_plate {
                    crate::draw::push_shown(out, Draw::Quad { rect: plate, color: crate::draw::mul_alpha(color, look.opacity), corner: looks.code_corner * look.zoom, border: Epx::ZERO, border_color: no_border });
                }
            }
            BlockKind::Quote(depth) => {
                for level in 0..depth.max(1) {
                    let bar: RectEpx = RectEpx { x: plate.x + em * QUOTE_INDENT_EM * f32::from(level), y: plate.y, w: looks.quote_bar_width * look.zoom, h: plate.h };
                    crate::draw::push_shown(out, Draw::Line { rect: bar, color: quote_bar, side: Side::Left });
                }
            }
            BlockKind::Rule => {
                crate::draw::push_shown(out, Draw::Line { rect: plate, color: rule, side: Side::Top });
                continue;
            }
            BlockKind::ListItem { .. } if shown.marker != NO_RICH => {
                let marker: RectEpx = view.bullet_room(shown.index as usize, words);
                crate::draw::push_shown(out, Draw::RichText { rect: marker, rich: shown.marker, font_size: look.font_size, scale: look.zoom, color: look.color, halign: TextAlign::End, valign: TextAlign::Start, wrap: false, font: look.font });
            }
            BlockKind::TableRow { is_head } => {
                // Each line names the side of the row or cell it lies on,
                // so it keeps that edge in pixels (`Draw::Line`).
                let thin = |rect: RectEpx, side: Side| Draw::Line { rect, color: table_line, side };
                // A row's first cell draws what the row has once: the head's
                // plate, the line above and the one at the left, and below
                // a table's last row its closing line.
                if shown.letters.0 == 0 {
                    if is_head && let Some(color) = looks.table.header_background {
                        crate::draw::push_shown(out, Draw::Quad { rect: plate, color: crate::draw::mul_alpha(color, look.opacity), corner: Epx::ZERO, border: Epx::ZERO, border_color: no_border });
                    }
                    crate::draw::push_shown(out, thin(RectEpx { h: table_border, ..plate }, Side::Top));
                    crate::draw::push_shown(out, thin(RectEpx { w: table_border, ..plate }, Side::Left));
                    if view.is_table_end(shown.index as usize) {
                        crate::draw::push_shown(out, thin(RectEpx { y: plate.bottom() - table_border, h: table_border, ..plate }, Side::Bottom));
                    }
                }
                crate::draw::push_shown(out, thin(RectEpx { x: words.right() + view.measure.table_pad, w: table_border, ..plate }, Side::Right));
            }
            // A task's item, with no bullet: its box is in its words.
            BlockKind::ListItem { .. } | BlockKind::Paragraph | BlockKind::Heading(_) | BlockKind::Line | BlockKind::Picture => {}
        }
        if !shown.has_words {
            continue;
        }
        // Under the selection: a highlighted place that is selected too
        // shows the two colors over each other.
        for lit in &view.lit[shown.lit.0 as usize..shown.lit.1 as usize] {
            crate::draw::push_shown(out, Draw::Quad { rect: RectEpx { x: words.x + lit.x, y: words.y + lit.y, ..*lit }, color: look.highlight, corner: Epx::ZERO, border: Epx::ZERO, border_color: no_border });
        }
        for mark in &view.marks[shown.marks.0 as usize..shown.marks.1 as usize] {
            crate::draw::push_shown(out, Draw::Quad { rect: RectEpx { x: words.x + mark.x, y: words.y + mark.y, ..*mark }, color: look.selection, corner: Epx::ZERO, border: Epx::ZERO, border_color: no_border });
        }
        for (bar, color) in &view.bars[shown.bars.0 as usize..shown.bars.1 as usize] {
            crate::draw::push_shown(out, Draw::Line { rect: RectEpx { x: words.x + bar.x, y: words.y + bar.y, ..*bar }, color: crate::draw::mul_alpha(*color, look.opacity), side: Side::Bottom });
        }
        crate::draw::push_shown(out, Draw::RichText { rect: words, rich: shown.rich, font_size: look.font_size, scale: look.zoom, color: look.color, halign: shown.halign, valign: TextAlign::Start, wrap: view.measure.is_folded(), font: look.font });
    }
    // Over the words: the line under the letters that are a link now, a frame
    // around each bracket of a pair a caret is at, the line under the letters
    // being composed, and the carets.
    for link in &view.taps[..view.link_taps] {
        let line: Epx = link::UNDERLINE * look.zoom;
        let under: RectEpx = RectEpx { y: link.rect.bottom() - line, h: line, ..link.rect };
        crate::draw::push_shown(out, Draw::Line { rect: moved(under), color: look.color, side: Side::Bottom });
    }
    for bracket in &view.brackets {
        let frame: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([red, green, blue, ((u32::from(alpha) * LINE_NUMBER_SHARE + 127) / 255) as u8]);
        crate::draw::push_shown(out, Draw::Quad { rect: moved(*bracket), color: no_border, corner: Epx::ZERO, border: BRACKET_FRAME * look.zoom, border_color: frame });
    }
    for bar in view.composed.iter().chain(&view.carets) {
        crate::draw::push_shown(out, Draw::Quad { rect: moved(*bar), color: look.color, corner: Epx::ZERO, border: Epx::ZERO, border_color: no_border });
    }
    if is_cut {
        out.push(Draw::ClipPop);
    }
    // A finger's selection: a handle hangs under each end, in the
    // highlight's color made solid, as an Input's.
    let mut handle_color: Color_Straight_Srgb_4xU8_RGBA = look.selection;
    handle_color.0[3] = (255.0 * look.opacity).round() as u8;
    for point in view.handles.iter().flatten() {
        let circle: RectEpx = crate::input::sel_handle_rect(point.y + origin.y, point.x + origin.x, SEL_HANDLE_EPX);
        crate::draw::push_shown(out, Draw::Circle { rect: circle, color: handle_color, border: Epx::ZERO, border_color: no_border });
    }
}

#[cfg(all(test, feature = "markdown"))]
mod tests {
    use super::*;
    use crate::page::ImageKey;
    use crate::runtime::TapPlace;
    use crate::units::{SizeEpx, WholeSizePx};

    /// `FixedAdvance` that finds every picture 100 by 300 pixels.
    struct TallPictures;

    impl TextMeasure for TallPictures {
        fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
            crate::layout::FixedAdvance.measure(text, font_size, max_width, font)
        }
        fn measure_rich(&self, rich: crate::rich::RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
            crate::layout::FixedAdvance.measure_rich(rich, font_size, max_width, font)
        }
        fn find_picture(&self, _address: &str, _folder: Option<&Path>) -> FoundPicture {
            FoundPicture::Ready { image: ImageKey::new(1), size: WholeSizePx::new(100, 300) }
        }
    }

    /// A picture alone in its paragraph far below the view is not laid
    /// out, and its height is guessed from its size, not from its words:
    /// the scroll bar and a jump to the end count it as tall as it shows.
    ///
    /// Red when a picture's block is guessed a line high.
    #[test]
    fn a_picture_blocks_height_is_guessed_from_its_size() {
        let mut view: DocumentView = DocumentView::new(NodeId::from_index(0));
        let mut text: String = String::new();
        for index in 0..60 {
            text.push_str(&format!("Paragraph {index} of the text.\n\n"));
        }
        text.push_str("![Tall](tall.png)\n\nAfter.");
        let formats: crate::markdown::MarkdownFormats = crate::markdown::MarkdownFormats::new(Epx(20.0), Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020));
        let (blocks, sources): (&mut Blocks, &mut SourceMap) = view.start_read();
        crate::markdown::read_markdown_mapped(&text, &formats, blocks, sources);
        view.end_read();
        let at: ViewPlace<'_> = ViewPlace {
            task_checks: &[],
            is_numbered: false,
            measure: Measure { width: Epx(400.0), font_size: Epx(20.0), font: NO_STR, spacing: Epx(15.0), code_pad: CODE_PAD, code_font_size: None, rule_height: RULE_HEIGHT, list_indent: Epx(32.0), table_pad: Epx(7.0), zoom: 1.0 },
            font: None,
            bullet: BULLET,
            caret: None,
            moves_by: Epx::ZERO,
            folder: None,
            view_width: Epx(300.0),
            view_height: Epx(300.0),
            room_above: Epx::ZERO,
            room_below: Epx::ZERO,
            keeps_at: PointEpx::ZERO,
            scroll: PointEpx::ZERO,
            scrolls_past_end: false,
            text_top: Epx::ZERO,
        };
        let (mut rich_texts, mut scratch, mut found): (Vec<RichText>, RichText, Vec<(FormatId, RectEpx)>) = (Vec::new(), RichText::new(), Vec::new());
        view.lay_out(&at, &TallPictures, &mut rich_texts, &mut scratch, &mut found);
        let picture: usize = view.blocks.len() - 2;
        assert_eq!(view.blocks.kind(picture), BlockKind::Picture);
        assert!(!view.is_laid_out[picture], "far below the view");
        assert_eq!(view.tops.height(picture), Epx(300.0), "100 by 300 in a text 400 wide");
    }

    /// A Document read from Markdown and laid out once, in a view 600
    /// tall, at 20 epx: 11 a letter and 25 a line (`FixedAdvance`), 7 of
    /// room in a table's cell.
    struct Laid {
        view: DocumentView,
        rich_texts: Vec<RichText>,
        scratch: RichText,
        found: Vec<(FormatId, RectEpx)>,
        width: f32,
    }

    impl Laid {
        fn new(markdown: &str, width: f32, text: &dyn TextMeasure) -> Laid {
            let mut view: DocumentView = DocumentView::new(NodeId::from_index(0));
            let formats: crate::markdown::MarkdownFormats = crate::markdown::MarkdownFormats::new(Epx(20.0), Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020));
            let (blocks, sources): (&mut Blocks, &mut SourceMap) = view.start_read();
            crate::markdown::read_markdown_mapped(markdown, &formats, blocks, sources);
            view.end_read();
            let mut laid: Laid = Laid { view, rich_texts: Vec::new(), scratch: RichText::new(), found: Vec::new(), width };
            laid.lay_out(text);
            laid
        }

        fn at(&self) -> ViewPlace<'static> {
            ViewPlace {
                task_checks: &[],
            is_numbered: false,
                measure: Measure { width: Epx(self.width), font_size: Epx(20.0), font: NO_STR, spacing: Epx(15.0), code_pad: CODE_PAD, code_font_size: None, rule_height: RULE_HEIGHT, list_indent: Epx(32.0), table_pad: Epx(7.0), zoom: 1.0 },
                font: None,
                bullet: BULLET,
                caret: None,
                moves_by: Epx::ZERO,
                folder: None,
                view_width: Epx(300.0),
                view_height: Epx(600.0),
                room_above: Epx::ZERO,
                room_below: Epx::ZERO,
                keeps_at: PointEpx::ZERO,
                scroll: PointEpx::ZERO,
                scrolls_past_end: false,
                text_top: Epx::ZERO,
            }
        }

        fn lay_out(&mut self, text: &dyn TextMeasure) -> LaidOut {
            let at: ViewPlace<'static> = self.at();
            self.view.lay_out(&at, text, &mut self.rich_texts, &mut self.scratch, &mut self.found)
        }

        /// Each shown table cell: where its words sit, their alignment,
        /// and the words.
        fn cells(&self) -> Vec<(RectEpx, TextAlign, &str)> {
            self.view.shown.iter().filter(|shown| matches!(shown.kind, BlockKind::TableRow { .. })).map(|shown| (shown.words, shown.halign, self.rich_texts[shown.rich.index()].text())).collect()
        }

        fn heights(&self) -> Vec<Epx> {
            (0..self.view.tops.len()).map(|block| self.view.tops.height(block)).collect()
        }

        /// Where `words` start and end in the blocks' letters.
        fn letters_of(&self, words: &str) -> (usize, usize) {
            let blocks: &Blocks = &self.view.blocks;
            let letters: String = (0..blocks.len()).map(|block| blocks.letters_of(block)).collect();
            let start: usize = letters.find(words).unwrap_or_else(|| panic!("no {words:?}"));
            (start, start + words.len())
        }
    }

    /// A table whose cells fit the width has each column as wide as its
    /// widest cell's words on one line, inside its lines and room: a row
    /// a line high, a line above each row and below the last. Its head
    /// row is bold, a `--:` column at the right, and the table only as
    /// wide as its columns. Laid out again, it keeps its cells' rich
    /// texts.
    ///
    /// Red when a table shows as one paragraph, its columns share the
    /// width evenly, a row's height leaves out its lines or room, or a
    /// frame writes its cells again.
    #[test]
    fn a_tables_columns_are_as_wide_as_their_widest_cell() {
        let mut laid: Laid = Laid::new("| name | n |\n|---|--:|\n| apple | 1 |\n| kiwi | 22 |\n\nAfter.", 400.0, &crate::layout::FixedAdvance);
        assert_eq!(laid.heights()[..3], [Epx(40.0), Epx(40.0), Epx(41.0)], "a line, its room above and below, the line above; the last row's line below");
        assert_eq!(laid.view.tops.top(3), FarEpx::from(Epx(121.0 + 15.0)), "the room between blocks after the table");
        let cells: Vec<(RectEpx, TextAlign, &str)> = laid.cells();
        assert_eq!(cells.len(), 6);
        assert_eq!(cells[0], (RectEpx::new(8.0, 8.0, 55.0, 25.0), TextAlign::Start, "name"), "after the line at the left and the room");
        assert_eq!(cells[5], (RectEpx::new(78.0, 88.0, 22.0, 25.0), TextAlign::End, "22"), "past the first column, its room and the line between");
        assert_eq!(laid.view.shown[0].plate, RectEpx::new(0.0, 0.0, 108.0, 40.0), "the row as wide as its columns");
        assert_eq!(laid.view.column_places.len(), 2, "worked out once for the whole table");
        let head: RichStr<'_> = laid.rich_texts[laid.view.shown[0].rich.index()].as_rich_str();
        assert!(head.format(head.runs()[0].format).is_bold, "the head row is bold");
        let riches: Vec<RichId> = laid.view.shown.iter().map(|shown| shown.rich).collect();
        let again: LaidOut = laid.lay_out(&crate::layout::FixedAdvance);
        assert!(!again.is_changed, "nothing changed");
        assert_eq!(laid.view.shown.iter().map(|shown| shown.rich).collect::<Vec<RichId>>(), riches, "each cell keeps its rich text");
    }

    /// A table too wide for the text gives each column its narrowest
    /// width, its longest word, and shares the room left as a column would
    /// be wider on one line: a long cell's words wrap, a short cell keeps
    /// its width, and the table fills the width. A table laid out wider
    /// first is worked out again for the new width.
    ///
    /// Red when the columns run past the text, a short column is squeezed
    /// under its word, a wrapped cell's row stays a line high, or a new
    /// width keeps the old columns.
    #[test]
    fn a_tables_columns_share_the_width_when_too_wide() {
        let mut laid: Laid = Laid::new("| a | b |\n|---|---|\n| one two three four five six | x |", 400.0, &crate::layout::FixedAdvance);
        assert_eq!(laid.cells()[2].0.w, Epx(297.0), "on one line in 400");
        laid.width = 200.0;
        laid.lay_out(&crate::layout::FixedAdvance);
        let cells: Vec<(RectEpx, TextAlign, &str)> = laid.cells();
        // 200, less 3 lines and 4 rooms of 7: 169 to share; the first
        // column 55 to 297 wide, the second 11.
        assert!((cells[2].0.w - Epx(158.0)).0.abs() < 0.01, "{:?}", cells[2]);
        assert_eq!(cells[3].0.w, Epx(11.0));
        assert_eq!(laid.view.tops.height(1), Epx(50.0 + 16.0), "two lines, the room, a line above and below");
        assert!((laid.view.shown[2].plate.w - Epx(200.0)).0.abs() < 0.01, "the table fills the width");
    }

    /// A picture in a cell counts 0 wide in its column's narrowest width,
    /// as a picture is made smaller to any width: a column with a picture
    /// wider than the text takes the room, and the picture is made smaller
    /// to it.
    ///
    /// Red when a picture's whole width is its column's narrowest: the
    /// table runs past the text.
    #[test]
    fn a_picture_in_a_cell_is_made_smaller_to_its_column() {
        let laid: Laid = Laid::new("| ![p](p.png) |\n|---|\n| x |", 60.0, &TallPictures);
        let cells: Vec<(RectEpx, TextAlign, &str)> = laid.cells();
        assert!((cells[0].0.w - Epx(44.0)).0.abs() < 0.01, "60, less 2 lines and 2 rooms of 7: {:?}", cells[0]);
        assert!((laid.view.tops.height(0) - Epx(132.0 + 15.0)).0.abs() < 0.01, "100 by 300 made 44 wide, and the frame: {:?}", laid.view.tops.height(0));
    }

    /// A table the read left as it was keeps its laid-out rows and its
    /// columns; a table with a row more or less, or a cell's other words,
    /// is laid out again, each row in the new columns, a row whose words
    /// did not change too.
    ///
    /// Red when a reply that grows below a table lays the table out again,
    /// or a row of a changed table keeps its height from the old columns.
    #[test]
    fn a_table_read_again_keeps_its_rows_only_when_left_as_it_was() {
        let table: &str = "| h | h |\n|---|---|\n| one two three | 2 |";
        let mut laid: Laid = Laid::new(&format!("{table}\n\nAfter."), 200.0, &crate::layout::FixedAdvance);
        assert_eq!(laid.view.tops.height(1), Epx(41.0), "one line, as the last row");
        let read_again = |laid: &mut Laid, markdown: &str| {
            let formats: crate::markdown::MarkdownFormats = crate::markdown::MarkdownFormats::new(Epx(20.0), Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020));
            let (blocks, sources): (&mut Blocks, &mut SourceMap) = laid.view.start_read();
            crate::markdown::read_markdown_mapped(markdown, &formats, blocks, sources);
            laid.view.end_read();
        };
        read_again(&mut laid, &format!("{table}\n\nAfter. More."));
        assert_eq!(laid.view.is_laid_out[..2], [true, true], "the table's rows stay laid out");
        assert_ne!(laid.view.columns[0], NO_COLUMNS, "and its columns");
        laid.lay_out(&crate::layout::FixedAdvance);
        assert_eq!(laid.view.tops.height(1), Epx(41.0));
        // A row less: the row before it is the last now, with the line
        // below.
        read_again(&mut laid, &format!("{table}\n| x | y |\n\nAfter."));
        laid.lay_out(&crate::layout::FixedAdvance);
        assert_eq!(laid.view.tops.height(1), Epx(40.0), "no longer the last row");
        read_again(&mut laid, &format!("{table}\n\nAfter."));
        laid.lay_out(&crate::layout::FixedAdvance);
        assert_eq!(laid.view.tops.height(1), Epx(41.0), "the last row again");
        // A row more, its second cell wide: the first column narrows to
        // 72, and "one two three" takes three lines.
        read_again(&mut laid, &format!("{table}\n| x | wide wide wide wide wide wide |\n\nAfter."));
        assert!(!laid.view.is_laid_out[1], "the table changed");
        laid.lay_out(&crate::layout::FixedAdvance);
        assert_eq!(laid.view.tops.height(1), Epx(75.0 + 15.0), "three lines, no longer the last row");
        // The same rows, the last one's words longer: its column 108
        // wide, two words a line, nine lines.
        read_again(&mut laid, &format!("{table}\n| x | wide wide wide wide wide wide wide wide wide wide wide wide wide wide wide wide wide wide |\n\nAfter."));
        laid.lay_out(&crate::layout::FixedAdvance);
        assert_eq!(laid.view.tops.height(2), Epx(225.0 + 16.0), "other words, the same rows");
    }

    /// A picture that lands in a cell widens its column, and narrows the
    /// others: its table is worked out again, each row laid out again in
    /// the new columns, a row with no picture too.
    ///
    /// Red when a table keeps the columns it had while its picture loaded,
    /// or a row with no picture keeps its height from them.
    #[test]
    fn a_picture_that_lands_in_a_cell_lays_its_table_out_again() {
        let pictures: LandingPictures = LandingPictures { is_landed: Cell::new(false) };
        let mut laid: Laid = Laid::new("| ![p](p.png) | h |\n|---|---|\n| x | aa bb cc dd |", 120.0, &pictures);
        // 89 to share: "p" 11, the words 22 to 121 wide, 78 of it.
        assert_eq!(laid.view.tops.height(1), Epx(50.0 + 16.0), "the words on two lines while the picture loads");
        assert!(laid.view.is_picture_loading());
        pictures.is_landed.set(true);
        laid.view.pictures_landed();
        laid.lay_out(&pictures);
        // The picture 11 to 100 wide now: 37.5 of it, the words 51.5.
        assert!((laid.cells()[0].0.w - Epx(37.51)).0.abs() < 0.01, "{:?}", laid.cells()[0]);
        assert_eq!(laid.view.tops.height(1), Epx(100.0 + 16.0), "a word a line in the narrower column");
    }

    /// Other picture looks (a text theme's `picture max_width=`) work a
    /// table's columns out again.
    ///
    /// Red when a table keeps the columns its pictures had before.
    #[test]
    fn other_picture_looks_work_a_tables_columns_out_again() {
        let mut laid: Laid = Laid::new("| ![p](p.png) |\n|---|\n| x |", 60.0, &TallPictures);
        assert!((laid.cells()[0].0.w - Epx(44.0)).0.abs() < 0.01, "{:?}", laid.cells()[0]);
        laid.view.set_looks(BlockLooks { picture: PictureLooks { max_width: Some(Epx(20.0)), ..PictureLooks::GOGO }, ..BlockLooks::GOGO });
        laid.lay_out(&TallPictures);
        assert_eq!(laid.cells()[0].0.w, Epx(20.0), "a picture 20 wide at most");
    }

    /// `FixedAdvance` that finds every picture loading until it lands, then
    /// 100 by 300 pixels.
    struct LandingPictures {
        is_landed: Cell<bool>,
    }

    impl TextMeasure for LandingPictures {
        fn measure(&self, text: &str, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
            crate::layout::FixedAdvance.measure(text, font_size, max_width, font)
        }
        fn measure_rich(&self, rich: crate::rich::RichStr<'_>, font_size: Epx, max_width: Option<Epx>, font: Option<&str>) -> SizeEpx {
            crate::layout::FixedAdvance.measure_rich(rich, font_size, max_width, font)
        }
        fn narrowest_wrap_rich(&self, rich: crate::rich::RichStr<'_>, font_size: Epx, font: Option<&str>) -> Epx {
            crate::layout::FixedAdvance.narrowest_wrap_rich(rich, font_size, font)
        }
        fn find_picture(&self, _address: &str, _folder: Option<&Path>) -> FoundPicture {
            if self.is_landed.get() { FoundPicture::Ready { image: ImageKey::new(1), size: WholeSizePx::new(100, 300) } } else { FoundPicture::Loading }
        }
    }

    /// A press in a table's cell finds its words in that cell: a word in
    /// the second column is that word, a press left of every cell the
    /// first cell's start. Marks are made per cell, each from its own
    /// words' top-left, and a selection's handles hang under its first
    /// and last letters. A selection from the tab before a cell starts at
    /// the cell, its handle and its place in the source.
    ///
    /// Red when a press in a cell selects in the row's first cell, a
    /// cell's marks sit in another cell, a handle goes missing, or the
    /// selected source starts with the bar before the cell.
    #[test]
    fn a_press_and_a_selection_find_their_cell() {
        let mut laid: Laid = Laid::new("| alpha | beta |\n|---|---|\n| gamma | delta |", 400.0, &crate::layout::FixedAdvance);
        let at: ViewPlace<'static> = laid.at();
        let text: &dyn TextMeasure = &crate::layout::FixedAdvance;
        let (gamma, delta): ((usize, usize), (usize, usize)) = (laid.letters_of("gamma"), laid.letters_of("delta"));
        // The body row's words start 48 down; its second column 78 in.
        assert_eq!(laid.view.unit_at(PointEpx { x: Epx(90.0), y: Epx(55.0) }, SelectUnit::Word, &at, &laid.rich_texts, text), Some(delta));
        assert_eq!(laid.view.unit_at(PointEpx { x: Epx(30.0), y: Epx(55.0) }, SelectUnit::Word, &at, &laid.rich_texts, text), Some(gamma));
        assert_eq!(laid.view.unit_at(PointEpx { x: Epx(2.0), y: Epx(55.0) }, SelectUnit::Letter, &at, &laid.rich_texts, text), Some((gamma.0, gamma.0)));
        assert_eq!(laid.view.unit_at(PointEpx { x: Epx(90.0), y: Epx(55.0) }, SelectUnit::Block, &at, &laid.rich_texts, text), Some(delta), "a cell is its own block");
        laid.view.mark(&[(gamma.0, delta.1)], &[], true, &at, &laid.rich_texts, text);
        let marks_of = |place: usize| -> Vec<RectEpx> {
            let shown: ShownBlock = laid.view.shown[place];
            laid.view.marks[shown.marks.0 as usize..shown.marks.1 as usize].to_vec()
        };
        assert_eq!(marks_of(2), vec![RectEpx::new(0.0, 0.0, 55.0, 25.0)], "gamma");
        assert_eq!(marks_of(3), vec![RectEpx::new(0.0, 0.0, 55.0, 25.0)], "delta");
        assert!(marks_of(0).is_empty() && marks_of(1).is_empty(), "the head row is not selected");
        assert_eq!(laid.view.handles, [Some(PointEpx { x: Epx(8.0), y: Epx(73.0) }), Some(PointEpx { x: Epx(133.0), y: Epx(73.0) })]);
        laid.view.mark(&[(gamma.1, delta.1)], &[], true, &at, &laid.rich_texts, text);
        assert_eq!(laid.view.handles[0], Some(PointEpx { x: Epx(78.0), y: Epx(73.0) }), "from the tab before delta");
        // In the source too: past the bar before delta's cell.
        let bar: usize = "| alpha | beta |\n|---|---|\n| gamma | delta |".rfind("| delta").unwrap_or(0);
        assert!(laid.view.sources.source_at(gamma.1, false).0 > bar, "{:?}", laid.view.sources.source_at(gamma.1, false));
    }

    /// A table's row far below the view is guessed a line high, with its
    /// lines and the room around its words: the scroll bar counts a table
    /// nearly as tall as it shows.
    ///
    /// Red when a row's guess leaves out its lines and room.
    #[test]
    fn a_rows_guess_counts_its_lines_and_room() {
        let mut text: String = String::new();
        for index in 0..60 {
            text.push_str(&format!("Paragraph {index} of the text.\n\n"));
        }
        text.push_str("| a |\n|---|\n| 1 |\n");
        let laid: Laid = Laid::new(&text, 400.0, &crate::layout::FixedAdvance);
        let head: usize = laid.view.blocks.len() - 2;
        assert!(!laid.view.is_laid_out[head], "far below the view");
        assert_eq!(laid.heights()[head..], [Epx(25.0 + 15.0), Epx(25.0 + 16.0)]);
    }

    /// A table copies as tab-separated rows, a line each, an empty line
    /// before and after the table: a spreadsheet takes it as a table.
    ///
    /// Red when a copy joins a table's cells with no tab, or puts an
    /// empty line between its rows.
    #[test]
    fn a_table_copies_as_tab_separated_rows() {
        let laid: Laid = Laid::new("Before.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\nAfter.", 400.0, &crate::layout::FixedAdvance);
        let all: usize = laid.view.blocks.letters_len();
        assert_eq!(laid.view.selected_words(0, all), "Before.\n\na\tb\n1\t2\n3\t4\n\nAfter.");
    }

    /// A link in a table's cell is pressed where its cell draws it.
    ///
    /// Red when a cell's links are not listed, or listed where the row's
    /// first cell would draw them.
    #[test]
    fn a_link_in_a_cell_is_pressed_in_its_cell() {
        let laid: Laid = Laid::new("| a | [go](u) |\n|---|---|\n| 1 | 2 |", 400.0, &crate::layout::FixedAdvance);
        let links: Vec<&TapPlace> = laid.view.taps.iter().filter(|place| place.tap.is_some()).collect();
        assert_eq!(links.len(), 1, "{:?}", laid.view.taps);
        assert_eq!(links[0].tap, Some(crate::rich::Tap::Link(crate::rich::LinkId(0))));
        assert_eq!(links[0].rect, RectEpx::new(8.0 + 11.0 + 14.0 + 1.0, 8.0, 22.0, 25.0), "in the second column");
    }

    /// A table draws a line above each row, at its left, at each cell's
    /// right and below its last row, in its text theme's `border_color=`;
    /// its head row on its `header_background=`, under the lines.
    ///
    /// Red when a line goes missing or is drawn twice, or the head's plate
    /// is not the head row's.
    #[test]
    fn a_table_draws_its_lines_and_its_heads_plate() {
        let mut laid: Laid = Laid::new("| a | b |\n|---|---|\n| 1 | 2 |", 400.0, &crate::layout::FixedAdvance);
        let (line, plate): (Color_Straight_Srgb_4xU8_RGBA, Color_Straight_Srgb_4xU8_RGBA) = (Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000), Color_Straight_Srgb_4xU8_RGBA::opaque(0x00FF00));
        laid.view.set_looks(BlockLooks { table: TableLooks { border: Some(line), header_background: Some(plate), padding: None }, ..BlockLooks::GOGO });
        laid.lay_out(&crate::layout::FixedAdvance);
        let look: DocumentLook = DocumentLook { font_size: Epx(20.0), zoom: 1.0, font: NO_STR, color: Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020), opacity: 1.0, selection: Color_Straight_Srgb_4xU8_RGBA::opaque(0x0000FF), highlight: Color_Straight_Srgb_4xU8_RGBA::opaque(0x00FF00), caret_line: None, inside: RectEpx::new(0.0, 0.0, 400.0, 800.0) };
        let mut draws: Vec<Draw> = Vec::new();
        push_draws(&laid.view, PointEpx { x: Epx(10.0), y: Epx(20.0) }, &look, &mut draws);
        let quads_in = |color: Color_Straight_Srgb_4xU8_RGBA| -> Vec<RectEpx> { draws.iter().filter_map(|draw| match draw { Draw::Quad { rect, color: drawn, .. } if *drawn == color => Some(*rect), _ => None }).collect() };
        // Each row: above, left, and right of each of its 2 cells; below
        // the last.
        let lines: Vec<RectEpx> = draws.iter().filter_map(|draw| match draw { Draw::Line { rect, color, .. } if *color == line => Some(*rect), _ => None }).collect();
        assert_eq!(lines.len(), 2 * 4 + 1, "{lines:?}");
        assert!(lines.contains(&RectEpx::new(10.0, 20.0 + 40.0 + 41.0 - 1.0, 53.0, 1.0)), "below the last row: {lines:?}");
        assert!(lines.contains(&RectEpx::new(10.0 + 8.0 + 11.0 + 7.0, 20.0, 1.0, 40.0)), "between the head's cells: {lines:?}");
        assert_eq!(quads_in(plate), vec![RectEpx::new(10.0, 20.0, 53.0, 40.0)], "the head row's plate");
        let plate_at: usize = draws.iter().position(|draw| matches!(draw, Draw::Quad { color, .. } if *color == plate)).unwrap_or(usize::MAX);
        let first_line_at: usize = draws.iter().position(|draw| matches!(draw, Draw::Line { color, .. } if *color == line)).unwrap_or(0);
        assert!(plate_at < first_line_at, "the plate under the lines");
    }

    /// At 1.5 pixels an epx, every line of a table and a rule is 2 pixels
    /// thick (`crate::draw::line_px_box`), and the table's right and bottom
    /// lines end on its right and bottom edges in pixels, though its text
    /// starts at an odd place, (11, 17).
    ///
    /// Red when a table's line or a rule is drawn as a plain quad (its two
    /// edges snap on their own: one line 1 pixel, the next 2), or a line
    /// keeps the wrong edge (a cell's right line one pixel past the
    /// table's right edge).
    #[test]
    fn a_tables_lines_and_a_rule_keep_one_thickness_in_pixels() {
        let mut laid: Laid = Laid::new("| a | b |\n|---|---|\n| 1 | 2 |\n\n---", 400.0, &crate::layout::FixedAdvance);
        let (line, rule): (Color_Straight_Srgb_4xU8_RGBA, Color_Straight_Srgb_4xU8_RGBA) = (Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000), Color_Straight_Srgb_4xU8_RGBA::opaque(0x0000FF));
        laid.view.set_looks(BlockLooks { rule: Some(rule), table: TableLooks { border: Some(line), header_background: None, padding: None }, ..BlockLooks::GOGO });
        laid.lay_out(&crate::layout::FixedAdvance);
        let look: DocumentLook = DocumentLook { font_size: Epx(20.0), zoom: 1.0, font: NO_STR, color: Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020), opacity: 1.0, selection: Color_Straight_Srgb_4xU8_RGBA::opaque(0x0000FF), highlight: Color_Straight_Srgb_4xU8_RGBA::opaque(0x00FF00), caret_line: None, inside: RectEpx::new(0.0, 0.0, 400.0, 800.0) };
        let mut draws: Vec<Draw> = Vec::new();
        push_draws(&laid.view, PointEpx { x: Epx(11.0), y: Epx(17.0) }, &look, &mut draws);
        let lines_in = |color: Color_Straight_Srgb_4xU8_RGBA| -> Vec<(RectEpx, Side)> { draws.iter().filter_map(|draw| match draw { Draw::Line { rect, color: drawn, side } if *drawn == color => Some((*rect, *side)), _ => None }).collect() };
        let table: Vec<(RectEpx, Side)> = lines_in(line);
        let rules: Vec<(RectEpx, Side)> = lines_in(rule);
        assert_eq!((table.len(), rules.len()), (9, 1), "a table's lines and a rule, each a line: {draws:?}");
        let right: Epx = table.iter().map(|(rect, _)| rect.right()).fold(Epx(f32::MIN), Epx::max);
        let bottom: Epx = table.iter().map(|(rect, _)| rect.bottom()).fold(Epx(f32::MIN), Epx::max);
        for (rect, side) in table.iter().chain(&rules) {
            let [x, y, w, h]: [f32; 4] = crate::draw::line_px_box(rect, *side, 1.5);
            let thickness: f32 = if matches!(side, Side::Top | Side::Bottom) { h } else { w };
            assert_eq!(thickness, 2.0, "{side:?} {rect:?}: [{x}, {y}, {w}, {h}]");
            if rect.right() == right {
                assert_eq!(x + w, (right.0 * 1.5).round(), "on the table's right edge: {side:?} {rect:?}");
            }
            if rect.bottom() == bottom {
                assert_eq!(y + h, (bottom.0 * 1.5).round(), "on the table's bottom edge: {side:?} {rect:?}");
            }
        }
    }

    /// At 1.5 pixels an epx, each bar of a quote in a quote is 5 pixels
    /// thick (3 epx, `crate::draw::line_px_box`), though the inner bar
    /// starts half a pixel off the outer one: 21 epx to its right, the
    /// text's em, from an odd place, (11, 17).
    ///
    /// Red when a quote's bar is drawn as a plain quad: its two edges snap
    /// on their own, the outer bar 4 pixels, the inner one 5.
    #[test]
    fn a_quotes_bars_keep_one_thickness_in_pixels() {
        let mut laid: Laid = Laid::new("> one\n>\n> > two", 400.0, &crate::layout::FixedAdvance);
        let bar: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000);
        laid.view.set_looks(BlockLooks { quote_bar: Some(bar), ..BlockLooks::GOGO });
        laid.lay_out(&crate::layout::FixedAdvance);
        let look: DocumentLook = DocumentLook { font_size: Epx(21.0), zoom: 1.0, font: NO_STR, color: Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020), opacity: 1.0, selection: Color_Straight_Srgb_4xU8_RGBA::opaque(0x0000FF), highlight: Color_Straight_Srgb_4xU8_RGBA::opaque(0x00FF00), caret_line: None, inside: RectEpx::new(0.0, 0.0, 400.0, 800.0) };
        let mut draws: Vec<Draw> = Vec::new();
        push_draws(&laid.view, PointEpx { x: Epx(11.0), y: Epx(17.0) }, &look, &mut draws);
        let bars: Vec<RectEpx> = draws.iter().filter_map(|draw| match draw { Draw::Line { rect, color, side: Side::Left } if *color == bar => Some(*rect), _ => None }).collect();
        assert!(bars.len() == 3 && bars.iter().any(|rect| rect.x == Epx(32.0)), "the outer quote's bar, then both bars of the inner one, each a line: {draws:?}");
        for rect in &bars {
            let [x, y, w, h]: [f32; 4] = crate::draw::line_px_box(rect, Side::Left, 1.5);
            assert_eq!(w, 5.0, "{rect:?}: [{x}, {y}, {w}, {h}]");
        }
    }
}
