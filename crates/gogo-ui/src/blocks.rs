//! A long text cut into blocks, each a rich text of its own: a paragraph,
//! a heading, an item of a list, a block of code (docs/todo-richtext.md,
//! RT7, RT9).
//!
//! Needed because a long text is not laid out whole: a view lays out the
//! blocks in view, one rich text each. A Markdown file or an AI's reply
//! is read into blocks (`markdown::read_markdown`).
//!
//! Kept as one string and two lists for every block, not a `RichText` a
//! block: a file of megabytes is thousands of blocks, and one allocation
//! a block would be thousands. The blocks share one table of formats.

use crate::draw::TextAlign;
use crate::gap::{GapList, GapText, Moves, PlaceList, Two};
use crate::layout::FoundPicture;
use crate::page::{ImageKey, NodeId, NodeName};
use crate::rich::{FormatId, LINE_BOX_LETTER, LinkId, RichStr, RichText, Tap, TaskMark, TextFormat, TextRun};
use crate::units::{Epx, SizeEpx};
use gogo_edit::LineState;
pub use gogo_edit::SourceByte;

/// What a block is: how a view lays it out, and what it draws beside its
/// words (a bullet, a number, a quote's bar).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockKind {
    /// Words.
    Paragraph,
    /// A heading, its level 1 to 6.
    Heading(u8),
    /// Words inside a quote, `depth` quotes deep (1 or more).
    Quote(u8),
    /// An item of a list, `depth` lists deep (1 or more): its number in a
    /// numbered list, else `None` (a bullet).
    ListItem { depth: u8, number: Option<u64> },
    /// Lines of code, as written.
    Code,
    /// A rule across the text: no words.
    Rule,
    /// A line of plain text, as written: a Document shows plain text
    /// (`Runtime::set_text`) a block a line, with no room between lines.
    Line,
    /// A picture alone in its paragraph (`![words](address)`): its words
    /// until the picture's size is known, then the picture, as wide as
    /// the text at most.
    Picture,
    /// A row of a table (`| a | b |`): its cells' words, a tab between
    /// two cells, as many cells as its table has columns
    /// (`Blocks::table_columns`). `is_head`: the table's first row, its
    /// words bold.
    TableRow { is_head: bool },
}

/// What a Label shows between two cells of a table's row: it lays its
/// text out as one, with no columns.
pub(crate) const TABLE_CELL_GAP: &str = "  |  ";

/// Adds `text` to `out` in `format`, each tab in it as `tab` when given.
fn push_text(out: &mut RichText, text: &str, format: &TextFormat, tab: Option<&str>) {
    match tab {
        Some(tab) if text.contains('\t') => {
            for (at, piece) in text.split('\t').enumerate() {
                if at > 0 {
                    out.push_with(tab, format);
                }
                out.push_with(piece, format);
            }
        }
        _ => out.push_with(text, format),
    }
}

/// A table of a text's (Markdown's `| a | b |`): its rows are the blocks
/// from `first_block` on, while they are rows, each starting a table only
/// when it is a head; its columns' alignments, `aligns` in
/// `Blocks::table_aligns`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct BlockTable {
    first_block: u32,
    aligns: (u32, u32),
}

/// A picture as a text shows it in place of its words: its key, its own
/// size (a text theme's `picture max_width=` and `max_height=` already
/// taken), its rounded corners.
///
/// Needed by the writers of a text (`Blocks::write_block_with`,
/// `Blocks::write_rich_with`), which ask for each picture's by its
/// address: a picture whose size is not known yet shows its words.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureBox {
    pub image: ImageKey,
    pub size: SizeEpx,
    pub corner: Epx,
}

/// How a text shows its pictures: its text theme's `picture` line
/// (`text_theme Reader { picture max_width=480 corner_radius=8 }`), else
/// gogo's.
///
/// Needed apart from the words' formats: a picture's size and corners
/// come from it, and a Document places a picture alone in its paragraph
/// by it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PictureLooks {
    /// The widest a picture shows, its shape kept; `None` for as wide as
    /// its own pixels.
    pub(crate) max_width: Option<Epx>,
    /// The tallest a picture shows, its shape kept.
    pub(crate) max_height: Option<Epx>,
    pub(crate) corner: Epx,
    /// Where a picture alone in its paragraph sits across a Document.
    pub(crate) halign: TextAlign,
}

impl PictureLooks {
    /// gogo's: a picture as big as its pixels, one pixel a layout unit,
    /// square corners, at the left.
    pub(crate) const GOGO: PictureLooks = PictureLooks { max_width: None, max_height: None, corner: Epx::ZERO, halign: TextAlign::Start };

    /// The box a picture `found` shows in, made smaller to `max_width`
    /// and `max_height` with its shape kept; `None` while it shows its
    /// words (`Loading`, `Missing`).
    ///
    /// Needed by every writer of a text with pictures: a Label's, a
    /// sentence's and a Document's block.
    pub(crate) fn picture_box(&self, found: FoundPicture) -> Option<PictureBox> {
        let FoundPicture::Ready { image, size } = found else { return None };
        let (w, h): (Epx, Epx) = (Epx(size.w as f32), Epx(size.h as f32));
        let mut scale: f32 = 1.0;
        if let Some(max) = self.max_width
            && w > max
            && w > Epx::ZERO
        {
            scale = scale.min(max.max(Epx::ZERO) / w);
        }
        if let Some(max) = self.max_height
            && h > max
            && h > Epx::ZERO
        {
            scale = scale.min(max.max(Epx::ZERO) / h);
        }
        Some(PictureBox { image, size: SizeEpx { w: w * scale, h: h * scale }, corner: self.corner })
    }
}

/// A picture's words in a text's letters, and its address (`Blocks::
/// push_picture`); or a task's letter and its box (`Blocks::push_task`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlockPicture {
    /// Where its words start and end in the letters.
    pub(crate) start: u32,
    pub(crate) end: u32,
    /// Its address's bytes in `Blocks::urls`; none for a task.
    address: (u32, u32),
    /// The task's box shown in the letter's place, by any writer: it needs
    /// no host to find it.
    pub(crate) task: Option<BlockTask>,
}

/// A task's box as a writer shows it (`RichText::push_task`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BlockTask {
    mark: TaskMark,
    side: Epx,
    corner: Epx,
    /// Its place among the text's tasks: the Check that shows it
    /// (docs/todo-richtext.md RT25).
    index: u32,
}

/// How big a text shows a task's box (`- [ ]`, `- [x]`): its text
/// theme's `task` line (`text_theme Reader { task size=14 }`), else
/// gogo's, made from the text's size.
///
/// Needed apart from the words' formats: the box's room in its line is
/// no letter's. It is drawn in its letter's color.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TaskLook {
    /// The square's side.
    pub side: Epx,
    /// Its rounded corners: a fifth of its side.
    pub corner: Epx,
}

impl TaskLook {
    /// gogo's look for a text of `font_size`: a square 0.8 of the size.
    pub fn new(font_size: Epx) -> TaskLook {
        TaskLook::of_side(Epx(font_size.0 * TASK_SIDE_EM))
    }

    /// A square `side` wide, its corners rounded by a fifth of it.
    pub fn of_side(side: Epx) -> TaskLook {
        TaskLook { side, corner: Epx(side.0 * 0.2) }
    }
}

/// A task's box's side, in ems of its text: about a capital letter's
/// height, so it reads at a glance beside the words.
const TASK_SIDE_EM: f32 = 0.8;

/// Where each piece of a `Blocks`' words came from in the text they were
/// read from (`markdown::read_markdown_mapped`, `document::read_plain`).
///
/// Needed so a selection is two places in the text code wrote: it
/// stays right when a reply grows, and code reads the text between them
/// as written.
///
/// A piece's words are the text's own letters there (`is_exact`), or
/// stand for other letters: an entity (`&amp;` is `&`), a line end read
/// as a space. A place inside such a piece maps to the piece's start.
#[derive(Clone, Debug, Default)]
pub(crate) struct SourceMap {
    /// The pieces in the order of the words, and so of the text.
    pieces: PlaceList<SourcePiece>,
    /// The lines that go on the one before, in order: a very long line is cut
    /// (`document::pieces`). The `starts_in` of each is its whole line's.
    ///
    /// Needed as a list of its own, short in every text: a line's number is its
    /// place less those before it, and a flag on each line would be counted from
    /// the text's start for each number shown.
    cut_parts: Vec<u32>,
    /// The words' length when the map was ended (`end`).
    words_len: usize,
    /// The text's length when the map was ended.
    source_len: usize,
}

/// One piece of a `SourceMap`: it ends where the next one starts.
#[derive(Clone, Copy, Debug)]
struct SourcePiece {
    /// Where its words start, a byte of the blocks' letters.
    words_at: u32,
    /// Where its letters start in the text.
    source_at: u32,
    /// Its words are the text's own letters there.
    is_exact: bool,
    /// A line of code: what it starts inside of, as the line before left
    /// it (`Syntax::words`); the default for nothing, and for any other
    /// piece.
    ///
    /// Needed so an edit colors its line alone: the lines before it are not
    /// read to learn whether a string is open there.
    starts_in: LineState,
}

impl Moves for SourcePiece {
    /// Its words, and its place in the text.
    type By = Two;

    fn moved(self, by: Two) -> SourcePiece {
        SourcePiece { words_at: (i64::from(self.words_at) + by.0) as u32, source_at: (i64::from(self.source_at) + by.1) as u32, ..self }
    }
}

impl SourceMap {
    pub(crate) fn clear(&mut self) {
        self.pieces.clear();
        self.cut_parts.clear();
        self.words_len = 0;
        self.source_len = 0;
    }

    /// Notes that the words added from `words_at` on come from `source_at`
    /// of the text, as its own letters (`is_exact`) or not. Words that
    /// carry on the piece before are no new piece. A piece that gets no
    /// words stays: it marks where the piece before ends in the text, for
    /// a selection that ends there (a picture's `)`, not the blank lines
    /// after it).
    ///
    /// WARNING: stops the program past 4 GB of words or of text.
    pub(crate) fn note(&mut self, words_at: usize, source_at: usize, is_exact: bool) {
        let words_at: u32 = u32::try_from(words_at).expect("words of 4 GB or less");
        let source_at: u32 = u32::try_from(source_at).expect("a text of 4 GB or less");
        if let Some(last) = self.pieces.last()
            && last.is_exact
            && is_exact
            && words_at - last.words_at == source_at.wrapping_sub(last.source_at)
        {
            return;
        }
        self.pieces.push(SourcePiece { words_at, source_at, is_exact, starts_in: LineState::default() });
    }

    /// Notes a line of the text: its words from `words_at` on come from
    /// `source_at` of the text, as its own letters. Always a piece of its
    /// own, so line `i` is piece `i` (`line_of`). `starts_in`: what a line of
    /// code starts inside of. `goes_on`: it is the next part of a line that is
    /// cut, and counts as a line in every other way.
    ///
    /// WARNING: stops the program past 4 GB of words or of text.
    pub(crate) fn note_line(&mut self, words_at: usize, source_at: usize, starts_in: LineState, goes_on: bool) {
        let words_at: u32 = u32::try_from(words_at).expect("words of 4 GB or less");
        let source_at: u32 = u32::try_from(source_at).expect("a text of 4 GB or less");
        if goes_on {
            self.cut_parts.push(self.pieces.len() as u32);
        }
        self.pieces.push(SourcePiece { words_at, source_at, is_exact: true, starts_in });
    }

    /// Ends the map: the words are `words_len` bytes long, the text
    /// `source_len`.
    pub(crate) fn end(&mut self, words_len: usize, source_len: usize) {
        self.words_len = words_len;
        self.source_len = source_len;
    }

    /// The place in the text that byte `words_at` of the words stands
    /// for, as a selection's start (`is_end` false) or its end: inside a
    /// piece of the text's own letters, the same letter; inside any other
    /// piece, its start, or for an end, its end.
    ///
    /// At the place where two pieces meet, a start is the next piece's
    /// start and an end the end of the piece before: a selected **bold**
    /// word ends before its closing stars, and the next word starts after
    /// them.
    pub(crate) fn source_at(&self, words_at: usize, is_end: bool) -> SourceByte {
        let index: usize = if is_end { self.pieces.partition_point(|piece| (piece.words_at as usize) < words_at) } else { self.pieces.partition_point(|piece| piece.words_at as usize <= words_at) };
        let Some(at) = index.checked_sub(1) else {
            return SourceByte(self.pieces.get(0).map_or(words_at.min(self.source_len), |first| first.source_at as usize));
        };
        let piece: SourcePiece = self.pieces.at(at);
        if piece.is_exact {
            SourceByte((piece.source_at as usize + (words_at - piece.words_at as usize)).min(self.source_len))
        } else if is_end && words_at > piece.words_at as usize {
            SourceByte(self.pieces.get(at + 1).map_or(self.source_len, |next| next.source_at as usize))
        } else {
            SourceByte(piece.source_at as usize)
        }
    }

    /// The byte of the words that `place` in the text stands at: inside a
    /// piece of the text's own letters, the same letter; at a piece's
    /// start, its words' start; anywhere else (a mark, an entity's later
    /// letters), the end of the words before.
    pub(crate) fn words_at(&self, place: SourceByte) -> usize {
        let index: usize = self.pieces.partition_point(|piece| piece.source_at as usize <= place.0);
        let Some(piece) = index.checked_sub(1).map(|index| self.pieces.at(index)) else { return 0 };
        let next: usize = self.pieces.get(index).map_or(self.words_len, |next| next.words_at as usize);
        let into: usize = place.0 - piece.source_at as usize;
        if piece.is_exact && into <= next - piece.words_at as usize {
            piece.words_at as usize + into
        } else if into == 0 {
            piece.words_at as usize
        } else {
            next
        }
    }

    /// The text's length when the map was ended: the place after its
    /// last letter.
    pub(crate) fn source_len(&self) -> usize {
        self.source_len
    }

    /// The line of the text that `place` is in, from 0. Only for a text
    /// read a block a line (`note_line`).
    pub(crate) fn line_of(&self, place: SourceByte) -> usize {
        self.pieces.partition_point(|piece| piece.source_at as usize <= place.0).saturating_sub(1)
    }

    /// Where line `line` starts in the text, as `line_of` counts; past the
    /// last line, the text's length.
    pub(crate) fn line_start(&self, line: usize) -> SourceByte {
        SourceByte(self.pieces.get(line).map_or(self.source_len, |piece| piece.source_at as usize))
    }

    /// How many lines the text has, as `line_of` counts.
    pub(crate) fn line_count(&self) -> usize {
        self.pieces.len()
    }

    /// What line `line` of code starts inside of (`note_line`).
    pub(crate) fn starts_in(&self, line: usize) -> LineState {
        self.pieces.at(line).starts_in
    }

    /// Whether line `line` is the next part of the one before it
    /// (`note_line`).
    pub(crate) fn goes_on(&self, line: usize) -> bool {
        self.cut_parts.binary_search(&(line as u32)).is_ok()
    }

    /// The parts of the line of the text that `line` is a part of: itself
    /// alone, when that line is not cut.
    pub(crate) fn whole_line(&self, line: usize) -> std::ops::Range<usize> {
        let after: usize = self.parts_before(line + 1);
        let up: usize = self.cut_parts[..after].iter().rev().zip(0..).take_while(|(part, up)| **part as usize == line - up).count();
        let down: usize = self.cut_parts[after..].iter().zip(line + 1..).take_while(|(part, next)| **part as usize == *next).count();
        line - up..line + 1 + down
    }

    /// The number of line `line` in the text, from 1; `None` for a part that
    /// goes on the one before.
    pub(crate) fn number_of(&self, line: usize) -> Option<usize> {
        (!self.goes_on(line)).then(|| line + 1 - self.parts_before(line))
    }

    /// How many of the lines before line `line` go on the one before them.
    fn parts_before(&self, line: usize) -> usize {
        self.cut_parts.partition_point(|part| (*part as usize) < line)
    }

    /// Puts the lines `lines` of `new` in the place of the lines `old`:
    /// `new`'s places count from its first line, with `new.source_len` the
    /// length of all of them, the line end after the last one in it.
    ///
    /// Needed so an edit maps the lines it touched again, and not a whole
    /// file.
    pub(crate) fn splice_lines(&mut self, old: std::ops::Range<usize>, new: &SourceMap, lines: std::ops::Range<usize>) {
        let words_end = |map: &SourceMap, line: usize| map.pieces.get(line).map_or(map.words_len, |piece| piece.words_at as usize);
        self.splice_cut_parts(old.clone(), new, lines.clone());
        let (words_from, words_to): (usize, usize) = (words_end(self, old.start), words_end(self, old.end));
        let (from, to): (usize, usize) = (self.line_start(old.start).0, self.line_start(old.end).0);
        let (new_words, new_from): (usize, usize) = (words_end(new, lines.start), new.line_start(lines.start).0);
        let (new_words_len, new_len): (usize, usize) = (words_end(new, lines.end) - new_words, new.line_start(lines.end).0 - new_from);
        let moved: Two = Two(words_from as i64 - new_words as i64, from as i64 - new_from as i64);
        let by: Two = Two(new_words_len as i64 - (words_to - words_from) as i64, new_len as i64 - (to - from) as i64);
        self.pieces.splice(old, lines.map(|line| new.pieces.at(line).moved(moved)), by);
        let grown = |len: usize, new: usize, old: usize| u32::try_from(len - old + new).expect("a text of 4 GB or less") as usize;
        self.words_len = grown(self.words_len, new_words_len, words_to - words_from);
        self.source_len = grown(self.source_len, new_len, to - from);
    }

    /// `splice_lines`, of `cut_parts`.
    fn splice_cut_parts(&mut self, old: std::ops::Range<usize>, new: &SourceMap, lines: std::ops::Range<usize>) {
        if self.cut_parts.is_empty() && new.cut_parts.is_empty() {
            return;
        }
        let (from, to): (usize, usize) = (self.parts_before(old.start), self.parts_before(old.end));
        for part in &mut self.cut_parts[to..] {
            *part = (*part as usize - old.len() + lines.len()) as u32;
        }
        let parts: &[u32] = &new.cut_parts[new.parts_before(lines.start)..new.parts_before(lines.end)];
        self.cut_parts.splice(from..to, parts.iter().map(|part| (*part as usize - lines.start + old.start) as u32));
    }
}

/// Where a writer reads `Blocks::boxes`, `pictures` and `link_runs` from
/// (`Blocks::push_words`).
struct Nexts<'a> {
    next_box: &'a mut usize,
    next_picture: &'a mut usize,
    next_link: &'a mut usize,
}

/// Where one block starts in the shared letters and runs: it ends where
/// the next one starts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Block {
    kind: BlockKind,
    text_start: u32,
    runs_start: u32,
}

impl Moves for Block {
    /// Its letters, and its runs.
    type By = Two;

    fn moved(self, by: Two) -> Block {
        Block { text_start: (i64::from(self.text_start) + by.0) as u32, runs_start: (i64::from(self.runs_start) + by.1) as u32, ..self }
    }
}

/// A long text as blocks, each a rich text (`Blocks::block`).
///
/// ```
/// use gogo_ui::{BlockKind, Blocks, TextFormat};
/// let mut blocks: Blocks = Blocks::new();
/// blocks.push_block(BlockKind::Heading(1));
/// blocks.push_with("Notes", &TextFormat { is_bold: true, ..TextFormat::PLAIN });
/// blocks.push_block(BlockKind::Paragraph);
/// blocks.push("Saved today.");
/// assert_eq!(blocks.len(), 2);
/// assert_eq!(blocks.block(1).1.text(), "Saved today.");
/// ```
///
/// `clear` keeps what the parts allocated: blocks filled again with as
/// many letters, runs and formats allocate nothing.
#[derive(Clone, Debug, Default)]
pub struct Blocks {
    text: GapText,
    runs: GapList<TextRun>,
    formats: Vec<TextFormat>,
    blocks: PlaceList<Block>,
    /// Each link's address (`set_link_url`), its bytes in `urls`.
    links: Vec<(LinkId, u32, u32)>,
    urls: String,
    /// Each box (`push_box_with`): the byte its letter sits at in `text`,
    /// and its node, in the order of the text.
    boxes: Vec<(u32, NodeId)>,
    /// Each picture's words and address (`push_picture`), in the order of
    /// the text.
    pictures: Vec<BlockPicture>,
    /// Each run that is a link's words (`push_link`): its place in `runs`,
    /// and the link, in the order of the runs.
    ///
    /// Needed apart from the formats: a link in a format of its own made
    /// a format for every link, so a file of 10 MB with a link a paragraph
    /// held 25,000 formats, each new run searched them all (1.3 s to read
    /// it), and a file with more than 65,536 links stopped the program.
    link_runs: Vec<(u32, LinkId)>,
    /// Whether some address was set out of the order of the links' ids
    /// (`set_link_url`): link `n` is not the `n`-th set, or was set twice.
    ///
    /// Needed so `link_url` finds a link by its place while it is not: a
    /// press on one of a long text's 25,000 links searches none of them.
    are_links_out_of_id_order: bool,
    /// Each table (`push_table`), in the order of the text.
    tables: Vec<BlockTable>,
    /// Each table's columns' alignments, the tables one after another.
    table_aligns: Vec<TextAlign>,
    /// Each block that belongs to an item of a list and is not the item's own
    /// words (`push_block_in_lists`): its place, and how many lists deep the
    /// item is, in the order of the text.
    ///
    /// Needed apart from the blocks: most texts have none, and a long file is
    /// a block a line.
    in_lists: Vec<(u32, u8)>,
    /// Each block of code that says what it is written in
    /// (`push_code_block`): its place, and the bytes of what it says in
    /// `names`, in the order of the text.
    code_blocks: Vec<(u32, u32, u32)>,
    /// Each item whose bullet has a name (`name_bullet`): its block, and where
    /// its name starts and ends in `names`, in the order of the text.
    named_bullets: Vec<(u32, u32, u32)>,
    names: String,
}

/// Whether the runs of `rich` and `other` are as long, each in an equal format.
///
/// Needed apart because a long line of code has a hundred thousand runs, and a
/// format is long to compare: where both tables of formats are equal, a run's
/// number says it. The tables are compared only when a text has more runs than
/// formats, which a short block of a large file has not.
fn are_same_runs(rich: RichStr<'_>, other: RichStr<'_>) -> bool {
    let (runs, other_runs): (&[TextRun], &[TextRun]) = (rich.runs(), other.runs());
    if runs.len() != other_runs.len() {
        return false;
    }
    if runs.len() > rich.formats().len() && rich.formats() == other.formats() {
        return runs == other_runs;
    }
    runs.iter().zip(other_runs).all(|(run, other_run)| run.len == other_run.len && rich.format(run.format) == other.format(other_run.format))
}

impl Blocks {
    pub fn new() -> Blocks {
        Blocks::default()
    }

    /// Empties the blocks, keeping their room.
    pub fn clear(&mut self) {
        self.text.clear();
        self.runs.clear();
        self.formats.clear();
        self.blocks.clear();
        self.links.clear();
        self.urls.clear();
        self.boxes.clear();
        self.pictures.clear();
        self.link_runs.clear();
        self.are_links_out_of_id_order = false;
        self.tables.clear();
        self.table_aligns.clear();
        self.in_lists.clear();
        self.code_blocks.clear();
        self.named_bullets.clear();
        self.names.clear();
    }

    /// Starts a table whose columns sit as `aligns` says: the next block
    /// is its head row (`BlockKind::TableRow`), and the rows after it are
    /// its own.
    ///
    /// WARNING: stops the program past 4 G blocks or columns.
    pub fn push_table(&mut self, aligns: impl Iterator<Item = TextAlign>) {
        let first_block: u32 = u32::try_from(self.blocks.len()).expect("4 G blocks or less");
        let start: u32 = u32::try_from(self.table_aligns.len()).expect("4 G columns or less");
        self.table_aligns.extend(aligns);
        let end: u32 = u32::try_from(self.table_aligns.len()).expect("4 G columns or less");
        self.tables.push(BlockTable { first_block, aligns: (start, end) });
    }

    /// The table block `index` is a row of, by its place among the tables;
    /// `None` for a block that is no row.
    pub(crate) fn table_of(&self, index: usize) -> Option<usize> {
        if !matches!(self.blocks.get(index)?.kind, BlockKind::TableRow { .. }) {
            return None;
        }
        self.tables.partition_point(|table| table.first_block as usize <= index).checked_sub(1)
    }

    /// The columns' alignments of the table block `index` is a row of:
    /// as many as each of its rows has cells. Empty for a block that is
    /// no row.
    pub fn table_columns(&self, index: usize) -> &[TextAlign] {
        match self.table_of(index) {
            Some(table) => {
                let (start, end): (u32, u32) = self.tables[table].aligns;
                &self.table_aligns[start as usize..end as usize]
            }
            None => &[],
        }
    }

    /// The blocks that are the rows of table `table`, head first.
    pub(crate) fn table_rows(&self, table: usize) -> std::ops::Range<usize> {
        let first: usize = self.tables[table].first_block as usize;
        let mut end: usize = first + 1;
        while end < self.blocks.len() && self.blocks.at(end).kind == (BlockKind::TableRow { is_head: false }) {
            end += 1;
        }
        first..end.min(self.blocks.len())
    }

    /// Where each cell of row `index` sits in its letters, from the
    /// block's start: the words between two tabs.
    pub(crate) fn cells_of(&self, index: usize) -> impl Iterator<Item = (usize, usize)> + '_ {
        let start: usize = self.letters_start(index);
        let letters: &str = self.text.slice(start..self.letters_end(index));
        let mut from: usize = 0;
        letters.split('\t').map(move |cell| {
            let at: (usize, usize) = (from, from + cell.len());
            from += cell.len() + 1;
            at
        })
    }

    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Starts a block of `kind`: the words pushed next go into it.
    ///
    /// WARNING: stops the program past 4 GB of letters or of runs.
    pub fn push_block(&mut self, kind: BlockKind) {
        let text_start: u32 = u32::try_from(self.text.len()).expect("blocks of 4 GB of letters or less");
        let runs_start: u32 = u32::try_from(self.runs.len()).expect("blocks of 4 G runs or less");
        self.blocks.push(Block { kind, text_start, runs_start });
    }

    /// As `push_block`, for a block that belongs to an item of a list, after
    /// the item's own words: a block of code under a step. A Document moves it
    /// in as far as those words.
    ///
    /// `lists`: how many lists deep the item is; 0 for a block in no list.
    ///
    /// Gotcha: a table's row stays at the text's left edge.
    pub fn push_block_in_lists(&mut self, kind: BlockKind, lists: u8) {
        if lists > 0 {
            self.in_lists.push((u32::try_from(self.blocks.len()).expect("4 G blocks or less"), lists));
        }
        self.push_block(kind);
    }

    /// As `push_block_in_lists`, for a block of code whose text says `info`
    /// after the three backticks: its language, and what comes after it. Empty
    /// for a block that says none.
    ///
    /// Needed so a Document shows the boxes of its `template CodeBlock
    /// for_type=sh` for it. A block of code started by `push_block` has none.
    pub fn push_code_block(&mut self, info: &str, lists: u8) {
        let start: u32 = self.names.len() as u32;
        self.names.push_str(info.trim());
        self.code_blocks.push((u32::try_from(self.blocks.len()).expect("4 G blocks or less"), start, self.names.len() as u32));
        self.push_block_in_lists(BlockKind::Code, lists);
    }

    /// What block `index`, one of `push_code_block`, says after its three
    /// backticks: its language, and the rest of the line. `None` for any other
    /// block.
    pub(crate) fn info_of(&self, index: usize) -> Option<(&str, &str)> {
        let at: usize = self.code_blocks.binary_search_by_key(&(index as u32), |(block, ..)| *block).ok()?;
        Some(self.code_info(at))
    }

    /// `info_of` the block at `at` among `code_blocks`.
    fn code_info(&self, at: usize) -> (&str, &str) {
        let (_, start, end): (u32, u32, u32) = self.code_blocks[at];
        let info: &str = &self.names[start as usize..end as usize];
        info.split_once(char::is_whitespace).map_or((info, ""), |(language, rest)| (language, rest.trim_start()))
    }

    /// Each block of `push_code_block`, with what it is written in.
    pub(crate) fn code_blocks(&self) -> impl Iterator<Item = (usize, &str)> {
        self.code_blocks.iter().enumerate().map(|(at, (block, ..))| (*block as usize, self.code_info(at).0))
    }

    /// How many lists deep the item is that block `index` belongs to; 0 for a
    /// block in no list, and for an item's own words (`BlockKind::ListItem`).
    pub(crate) fn lists_around(&self, index: usize) -> u8 {
        self.in_lists.binary_search_by_key(&(index as u32), |(block, _)| *block).map_or(0, |at| self.in_lists[at].1)
    }

    /// Says that the last block, an item of a list, starts with the name
    /// `bullet` in square brackets (`- [worked] Build it`), which is not among
    /// its words.
    ///
    /// Needed so a Document shows its `template Bullet for_type=worked` in
    /// place of the item's bullet.
    ///
    /// WARNING: stops the program when no block was started.
    pub fn name_bullet(&mut self, bullet: &str) {
        let block: u32 = u32::try_from(self.blocks.len().checked_sub(1).expect("a block started with `push_block`")).expect("4 G blocks or less");
        let start: u32 = self.names.len() as u32;
        self.names.push_str(bullet);
        self.named_bullets.push((block, start, self.names.len() as u32));
    }

    /// The name block `index` starts with in square brackets; `None` for an
    /// item with a plain bullet, and for any other block.
    pub(crate) fn bullet_of(&self, index: usize) -> Option<&str> {
        let at: usize = self.named_bullets.binary_search_by_key(&(index as u32), |(block, ..)| *block).ok()?;
        let (_, start, end): (u32, u32, u32) = self.named_bullets[at];
        Some(&self.names[start as usize..end as usize])
    }

    /// Each item whose bullet has a name, with the name.
    pub(crate) fn named_bullets(&self) -> impl Iterator<Item = (usize, &str)> {
        self.named_bullets.iter().map(|&(block, start, end)| (block as usize, &self.names[start as usize..end as usize]))
    }

    /// Each item with a bullet: its block, and its name when it has one. A
    /// task has its box instead, and an item of a numbered list its number.
    pub(crate) fn bullets(&self) -> impl Iterator<Item = (usize, Option<&str>)> {
        (0..self.blocks.len()).filter(|index| matches!(self.kind(*index), BlockKind::ListItem { number: None, .. }) && !self.is_task(*index)).map(|index| (index, self.bullet_of(index)))
    }

    /// Adds `text` to the last block, in the label's own format.
    pub fn push(&mut self, text: &str) {
        self.push_with(text, &TextFormat::PLAIN);
    }

    /// Adds `text` to the last block in `format`, as `RichText::push_with`
    /// adds it: a format equal to one the blocks have is that one, and
    /// text in the format of the block's last run makes that run longer.
    /// A format that presses a link (`Tap::Link`) adds the words of that
    /// link (`push_link`).
    ///
    /// WARNING: stops the program when no block was started
    /// (`push_block`), and past 65,536 formats.
    pub fn push_with(&mut self, text: &str, format: &TextFormat) {
        if text.is_empty() {
            return;
        }
        if let Some(Tap::Link(link)) = format.tap {
            return self.push_link(text, link, format);
        }
        let id: FormatId = self.format_id(format);
        let may_grow: bool = !format.is_isolated && !self.is_last_run_a_link();
        self.push_run(text, id, may_grow);
    }

    /// Adds `text` to the last block in the format `id` (`format_id`), one
    /// with no link and not isolated.
    ///
    /// Needed by a reader of code, whose words are many and their formats
    /// few: `push_with` looks for its format among them at every word.
    pub(crate) fn push_in(&mut self, text: &str, id: FormatId) {
        if !text.is_empty() {
            self.push_run(text, id, true);
        }
    }

    /// Adds `text` to the last block as words of the link `link`, in
    /// `format`, as `RichText::push_link` adds them. The link is kept
    /// beside the run, not in its format (`link_runs`): `block` shows its
    /// words without it, `write_block` and `write_rich` with it.
    ///
    /// WARNING: stops the program when no block was started.
    pub fn push_link(&mut self, text: &str, link: LinkId, format: &TextFormat) {
        if text.is_empty() {
            return;
        }
        let id: FormatId = self.format_id(&TextFormat { tap: None, ..format.clone() });
        // A link's words grow only the run of the same link.
        let is_same_link: bool = self.is_last_run_a_link() && self.link_runs.last().is_some_and(|&(_, kept)| kept == link);
        let runs_before: usize = self.runs.len();
        self.push_run(text, id, !format.is_isolated && is_same_link);
        if self.runs.len() > runs_before {
            self.link_runs.push(((self.runs.len() - 1) as u32, link));
        }
    }

    /// Whether the last run is a link's words (`link_runs`), so plain words
    /// after it start a run of their own.
    fn is_last_run_a_link(&self) -> bool {
        self.link_runs.last().is_some_and(|&(run, _)| run as usize + 1 == self.runs.len())
    }

    /// Adds `text` to the last block as words of the link `link` to the
    /// address `url`, in `format`, as `RichText::push_link_to` adds them:
    /// `push_link` and `set_link_url` in one call.
    ///
    /// WARNING: stops the program when no block was started, and past
    /// 4 GB of addresses.
    pub fn push_link_to(&mut self, text: &str, link: LinkId, url: &str, format: &TextFormat) {
        self.push_link(text, link, format);
        self.set_link_url(link, url);
    }

    /// Gives the link `link` an address, as `RichText::set_link_url` does:
    /// `write_rich` hands it on, and a view of blocks reads it with
    /// `link_url`. Set again, the last address counts.
    ///
    /// WARNING: stops the program past 4 GB of addresses.
    pub fn set_link_url(&mut self, link: LinkId, url: &str) {
        let start: u32 = u32::try_from(self.urls.len()).expect("addresses of 4 GB or less");
        let len: u32 = u32::try_from(url.len()).expect("an address of 4 GB or less");
        if link.0 as usize != self.links.len() {
            self.are_links_out_of_id_order = true;
        }
        self.urls.push_str(url);
        self.links.push((link, start, len));
    }

    /// Adds a box for `node` to the last block, in `format`, as
    /// `RichText::push_box_with` adds one: one letter in the line, as wide
    /// and as tall as the layout measures `node`.
    ///
    /// Needed for a picture between the words of a text a `.gogo` file
    /// writes with Markdown's blocks (`{name}` in a heading or a list):
    /// `write_rich` hands it on as a box. A block read alone (`block`)
    /// shows its letter, not the box.
    ///
    /// WARNING: stops the program when no block was started.
    pub fn push_box_with(&mut self, node: impl NodeName, format: &TextFormat) {
        let at: u32 = u32::try_from(self.text.len()).expect("blocks of 4 GB of letters or less");
        self.push_with(LINE_BOX_LETTER, format);
        self.boxes.push((at, node.node()));
    }

    /// Adds a picture to the last block, in `format`: its `words`, shown
    /// until its size is known, and its `address`, kept beside them. A
    /// writer that knows the picture shows it in their place
    /// (`write_block_with`).
    ///
    /// Needed for Markdown's `![words](address)`: the words are what a
    /// copy takes and what shows while the picture loads, or when it does
    /// not.
    ///
    /// WARNING: stops the program when no block was started, and past
    /// 4 GB of letters or of addresses.
    pub fn push_picture(&mut self, words: &str, address: &str, format: &TextFormat) {
        let start: u32 = u32::try_from(self.text.len()).expect("blocks of 4 GB of letters or less");
        self.push_with(words, format);
        let end: u32 = u32::try_from(self.text.len()).expect("blocks of 4 GB of letters or less");
        let address_start: u32 = u32::try_from(self.urls.len()).expect("addresses of 4 GB or less");
        self.urls.push_str(address);
        self.pictures.push(BlockPicture { start, end, address: (address_start, address.len() as u32), task: None });
    }

    /// Adds a task's box to the last block, in `format`: its letter, "☐"
    /// or "☑", which every writer shows as a box gogo draws, `look` big
    /// (`RichText::push_task`).
    ///
    /// Needed for Markdown's `- [ ]` and `- [x]`: the letter is what a
    /// copy takes, and the box shows in any font.
    ///
    /// WARNING: stops the program when no block was started, and past
    /// 4 GB of letters.
    pub fn push_task(&mut self, mark: TaskMark, look: &TaskLook, format: &TextFormat) {
        let start: u32 = u32::try_from(self.text.len()).expect("blocks of 4 GB of letters or less");
        self.push_with(mark.letter(), format);
        let end: u32 = u32::try_from(self.text.len()).expect("blocks of 4 GB of letters or less");
        let index: u32 = self.pictures.iter().rev().find_map(|picture| picture.task).map_or(0, |task| task.index + 1);
        self.pictures.push(BlockPicture { start, end, address: (0, 0), task: Some(BlockTask { mark, side: look.side, corner: look.corner, index }) });
    }

    /// The place among the text's tasks of block `index`'s first task, or
    /// of the next block's when it has none.
    ///
    /// Needed by a Document: it writes a few blocks at a time, and the
    /// box of task `i` holds the Document's Check `i`.
    pub(crate) fn first_task_of(&self, index: usize) -> u32 {
        let start: u32 = self.blocks.at(index).text_start;
        let at: usize = self.pictures.partition_point(|picture| picture.start < start);
        self.pictures[at..].iter().find_map(|picture| picture.task).map_or_else(|| self.pictures.iter().rev().find_map(|picture| picture.task).map_or(0, |task| task.index + 1), |task| task.index)
    }

    /// Makes the last block a picture's (`BlockKind::Picture`) when its
    /// words are one picture's and nothing else.
    ///
    /// Needed at a paragraph's end, by Markdown's reader: a picture alone
    /// in its paragraph is a block of its own.
    #[cfg(feature = "markdown")]
    pub(crate) fn mark_picture_block(&mut self) {
        let Some(block) = self.blocks.last() else { return };
        if block.kind != BlockKind::Paragraph {
            return;
        }
        let (start, end): (u32, u32) = (block.text_start, self.text.len() as u32);
        if let Some(picture) = self.pictures.last()
            && picture.task.is_none()
            && picture.start == start
            && picture.end == end
            && end > start
            && let Some(block) = self.blocks.last_mut()
        {
            block.kind = BlockKind::Picture;
        }
    }

    /// The address of `picture`.
    pub(crate) fn picture_address(&self, picture: &BlockPicture) -> &str {
        &self.urls[picture.address.0 as usize..(picture.address.0 + picture.address.1) as usize]
    }

    /// The pictures of block `index`, in the order of its words.
    pub(crate) fn pictures_of(&self, index: usize) -> &[BlockPicture] {
        self.pictures_in(self.letters_start(index), self.letters_end(index))
    }

    /// The pictures whose words start in bytes `start` to `end` of
    /// `letters`, in the order of the words: a block's, or a table
    /// cell's.
    pub(crate) fn pictures_in(&self, start: usize, end: usize) -> &[BlockPicture] {
        let first: usize = self.pictures.partition_point(|picture| (picture.start as usize) < start);
        let last: usize = self.pictures.partition_point(|picture| (picture.start as usize) < end);
        &self.pictures[first..last.max(first)]
    }

    /// The address of the link `link` (`set_link_url`); `None` for a link
    /// with none.
    ///
    /// Found at once when every link was set once, in the order of its id,
    /// as a Markdown text sets them (`are_links_out_of_id_order`);
    /// searched for, the last one set first, otherwise.
    pub fn link_url(&self, link: LinkId) -> Option<&str> {
        let &(_, start, len) = if self.are_links_out_of_id_order { self.links.iter().rev().find(|(kept, _, _)| *kept == link)? } else { self.links.get(link.0 as usize)? };
        Some(&self.urls[start as usize..(start + len) as usize])
    }

    /// Adds `text` to the last run of the last block, in its format: a
    /// reply that arrives word by word. To a block with no words yet, in
    /// the label's own format.
    ///
    /// WARNING: stops the program when no block was started.
    pub fn append(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        match self.last_run() {
            Some(format) => self.push_run(text, format, true),
            None => self.push(text),
        }
    }

    /// Block `index`: its kind and its words as a rich text, with the
    /// formats of every block (a run names its format by its place). A
    /// link's words show in their format, without the link: `write_block`
    /// gives the block with its links.
    ///
    /// WARNING: stops the program for an index past the last block.
    pub fn block(&self, index: usize) -> (BlockKind, RichStr<'_>) {
        let block: Block = self.blocks.at(index);
        let (text_end, runs_end): (usize, usize) = self.ends(index);
        let rich: RichStr<'_> = RichStr::from_parts(self.text.slice(block.text_start as usize..text_end), self.runs.slice(block.runs_start as usize..runs_end), &self.formats);
        (block.kind, rich)
    }

    /// Block `index`'s kind.
    ///
    /// WARNING: stops the program for an index past the last block.
    pub fn kind(&self, index: usize) -> BlockKind {
        self.blocks.at(index).kind
    }

    /// Letters `range` of one block or a part of one, as all blocks' letters are
    /// counted: one after the other, with nothing between two blocks.
    ///
    /// WARNING: stops the program for a range over two blocks
    /// (`GapText::slice`).
    pub(crate) fn letters(&self, range: std::ops::Range<usize>) -> &str {
        self.text.slice(range)
    }

    /// Block `index`'s letters.
    pub(crate) fn letters_of(&self, index: usize) -> &str {
        self.text.slice(self.letters_start(index)..self.letters_end(index))
    }

    /// Block `index`'s letters as the bytes they are.
    ///
    /// Needed for what looks at every line of a text: `letters_of` checks that
    /// they are whole letters.
    pub(crate) fn letter_bytes_of(&self, index: usize) -> &[u8] {
        self.text.bytes(self.letters_start(index)..self.letters_end(index))
    }

    /// How long all blocks' letters are.
    pub(crate) fn letters_len(&self) -> usize {
        self.text.len()
    }

    /// Where block `index`'s letters start, as all blocks' letters are counted.
    ///
    /// WARNING: stops the program for an index past the last block.
    pub(crate) fn letters_start(&self, index: usize) -> usize {
        self.blocks.at(index).text_start as usize
    }

    /// Whether block `index` starts with a task's box (`- [ ] a task`).
    ///
    /// Needed so an item of a list of bullets that is a task shows its
    /// box alone: the box marks the item, and a bullet before it says the
    /// same thing twice.
    ///
    /// WARNING: stops the program for an index past the last block.
    pub(crate) fn is_task(&self, index: usize) -> bool {
        let start: u32 = self.blocks.at(index).text_start;
        let at: usize = self.pictures.partition_point(|picture| picture.start < start);
        self.pictures.get(at).is_some_and(|picture| picture.start == start && picture.task.is_some())
    }

    /// Where block `index`'s letters end in `letters`.
    pub(crate) fn letters_end(&self, index: usize) -> usize {
        self.ends(index).0
    }

    /// The block whose letters hold byte `at` of `letters`: the last one
    /// that starts at or before it; 0 when there is none.
    pub(crate) fn block_of_letter(&self, at: usize) -> usize {
        self.blocks.partition_point(|block| block.text_start as usize <= at).saturating_sub(1)
    }

    /// Whether block `index` shows as block `other_index` of `other`
    /// does: the same kind, letters and runs, each run in an equal format,
    /// the same pictures in the same places, the same name for its bullet, which
    /// may be wider than another's (`template Bullet width=72`).
    ///
    /// Needed so a text read again keeps the laid-out height of each block
    /// it left as it was (`Document`): a reply that grows changes its
    /// last block, not the ones before.
    ///
    /// WARNING: a table's row the same alone is not enough to keep it:
    /// another row's words can move its columns (`is_same_table`).
    pub(crate) fn is_same_block(&self, index: usize, other: &Blocks, other_index: usize) -> bool {
        let (kind, rich): (BlockKind, RichStr<'_>) = self.block(index);
        let (other_kind, other_rich): (BlockKind, RichStr<'_>) = other.block(other_index);
        kind == other_kind
            && self.lists_around(index) == other.lists_around(other_index)
            && self.info_of(index) == other.info_of(other_index)
            && self.bullet_of(index) == other.bullet_of(other_index)
            && rich.text() == other_rich.text()
            && are_same_runs(rich, other_rich)
            && self.are_same_pictures(index, other, other_index)
    }

    /// Whether table `table` lays out as a table of `other` does, whose
    /// first row is block `other_start` there: the same rows, each with the
    /// same words. Its columns' alignments move no word to another line.
    ///
    /// Returns `other`'s place for the table among its tables; `None` when
    /// it is not the same.
    pub(crate) fn is_same_table(&self, table: usize, other: &Blocks, other_start: usize) -> Option<usize> {
        let rows: std::ops::Range<usize> = self.table_rows(table);
        let other_table: usize = other.table_of(other_start)?;
        let is_same: bool = other.table_rows(other_table) == (other_start..other_start + rows.len()) && rows.clone().all(|row| self.is_same_block(row, other, other_start + row - rows.start));
        is_same.then_some(other_table)
    }

    /// How many tables the text has.
    pub(crate) fn table_count(&self) -> usize {
        self.tables.len()
    }

    /// Whether block `index`'s pictures are block `other_index`'s of
    /// `other`: the same addresses, their words at the same places in
    /// their blocks.
    fn are_same_pictures(&self, index: usize, other: &Blocks, other_index: usize) -> bool {
        let (pictures, other_pictures): (&[BlockPicture], &[BlockPicture]) = (self.pictures_of(index), other.pictures_of(other_index));
        let (start, other_start): (u32, u32) = (self.blocks.at(index).text_start, other.blocks.at(other_index).text_start);
        pictures.len() == other_pictures.len()
            && pictures.iter().zip(other_pictures).all(|(picture, other_picture)| picture.start - start == other_picture.start - other_start && picture.end - start == other_picture.end - other_start && picture.task == other_picture.task && self.picture_address(picture) == other.picture_address(other_picture))
    }

    /// Writes block `index` into `out`, emptied first, as a rich text of
    /// its own: its words, each link's words pressing their link, with
    /// the link's address, and its boxes. A picture shows its words
    /// (`write_block_with` shows a picture whose size is known).
    ///
    /// Needed by a view that lays out and draws a long text a block at a
    /// time (`Document`): the block's formats are its own, and a press on
    /// a link's words finds the link.
    ///
    /// WARNING: stops the program for an index past the last block.
    pub fn write_block(&self, index: usize, out: &mut RichText) {
        self.write_block_with(index, out, &|_| None);
    }

    /// `write_block`, each picture `pictures` knows by its address shown
    /// in its words' place (`PictureBox`); one it does not, by its words.
    pub fn write_block_with(&self, index: usize, out: &mut RichText, pictures: &dyn Fn(&str) -> Option<PictureBox>) {
        out.clear();
        let block: Block = self.blocks.at(index);
        let mut next_box: usize = self.boxes.partition_point(|(at, _)| *at < block.text_start);
        let mut next_picture: usize = self.pictures.partition_point(|picture| picture.start < block.text_start);
        let first_link: usize = self.link_runs.partition_point(|(run, _)| *run < block.runs_start);
        let mut next_link: usize = first_link;
        let mut next: Nexts = Nexts { next_box: &mut next_box, next_picture: &mut next_picture, next_link: &mut next_link };
        self.push_words(index, (block.text_start as usize, usize::MAX), out, &mut next, pictures, None);
        let mut set: Option<LinkId> = None;
        for &(_, link) in &self.link_runs[first_link..next_link] {
            if set != Some(link)
                && let Some(url) = self.link_url(link)
            {
                out.set_link_url(link, url);
            }
            set = Some(link);
        }
    }

    /// `write_block_with` of the words of block `index` from byte `from`
    /// to `to` of its letters, from the block's start: one cell of a
    /// table's row (`cells_of`).
    ///
    /// Needed by a Document, which lays each cell of a row out in its
    /// column.
    pub(crate) fn write_cell_with(&self, index: usize, from: usize, to: usize, out: &mut RichText, pictures: &dyn Fn(&str) -> Option<PictureBox>) {
        out.clear();
        let block: Block = self.blocks.at(index);
        let (lo, hi): (usize, usize) = (block.text_start as usize + from, block.text_start as usize + to);
        let mut next_box: usize = self.boxes.partition_point(|(at, _)| (*at as usize) < lo);
        let mut next_picture: usize = self.pictures.partition_point(|picture| (picture.start as usize) < lo);
        let first_link: usize = self.link_runs.partition_point(|(run, _)| *run < block.runs_start);
        let mut next_link: usize = first_link;
        let mut next: Nexts = Nexts { next_box: &mut next_box, next_picture: &mut next_picture, next_link: &mut next_link };
        self.push_words(index, (lo, hi), out, &mut next, pictures, None);
        let mut set: Option<LinkId> = None;
        for &(_, link) in &self.link_runs[first_link..next_link] {
            if set != Some(link)
                && let Some(url) = self.link_url(link)
            {
                out.set_link_url(link, url);
            }
            set = Some(link);
        }
    }

    /// Where block `index` ends: its letters' end in `text`, its runs' in
    /// `runs`.
    fn ends(&self, index: usize) -> (usize, usize) {
        match self.blocks.get(index + 1) {
            Some(next) => (next.text_start as usize, next.runs_start as usize),
            None => (self.text.len(), self.runs.len()),
        }
    }

    /// Adds block `index`'s words from byte `range.0` to `range.1` of
    /// `letters` (past its end: to the block's end) to `out`: each run in
    /// its format, a link's words pressing their link (`Tap::Link`), a
    /// task's words ticking their task (`Tap::Task`), a box
    /// at its letter, a picture `pictures` knows in its words' place, and
    /// each tab as `tab` when given (a Label's table row). `next` holds
    /// where `boxes`, `pictures` and `link_runs` are read from, at or
    /// before the range's first; each is left past its last.
    fn push_words(&self, index: usize, range: (usize, usize), out: &mut RichText, next: &mut Nexts<'_>, pictures: &dyn Fn(&str) -> Option<PictureBox>, tab: Option<&str>) {
        let block: Block = self.blocks.at(index);
        // A task's words tick it (`Tap::Task`); a link among them keeps
        // its own press.
        let task: Option<Tap> = self.is_task(index).then(|| Tap::Task(self.first_task_of(index)));
        let (_, runs_end): (usize, usize) = self.ends(index);
        let (lo, hi): (usize, usize) = range;
        let mut start: usize = block.text_start as usize;
        for run_index in block.runs_start as usize..runs_end {
            let run: TextRun = self.runs.get(run_index).expect("a run of the block");
            let run_end: usize = start + run.len as usize;
            if start >= hi {
                break;
            }
            if run_end <= lo {
                start = run_end;
                continue;
            }
            let end: usize = run_end.min(hi);
            while self.link_runs.get(*next.next_link).is_some_and(|(run, _)| (*run as usize) < run_index) {
                *next.next_link += 1;
            }
            let link: Option<LinkId> = match self.link_runs.get(*next.next_link) {
                Some(&(run, link)) if run as usize == run_index => {
                    *next.next_link += 1;
                    Some(link)
                }
                _ => None,
            };
            let plain: &TextFormat = &self.formats[run.format.index()];
            let pressed: TextFormat;
            let format: &TextFormat = match link.map(Tap::Link).or(task) {
                Some(tap) => {
                    pressed = TextFormat { tap: Some(tap), ..plain.clone() };
                    &pressed
                }
                None => plain,
            };
            let mut from: usize = start.max(lo);
            loop {
                let next_box: Option<(u32, NodeId)> = self.boxes.get(*next.next_box).copied().filter(|(at, _)| (*at as usize) < end);
                let next_picture: Option<BlockPicture> = self.pictures.get(*next.next_picture).copied().filter(|picture| (picture.start as usize) < end);
                match (next_box, next_picture) {
                    (Some((at, node)), picture) if picture.is_none_or(|picture| at < picture.start) => {
                        out.push_with(self.text.slice(from..at as usize), format);
                        out.push_box_with(node, format);
                        from = at as usize + LINE_BOX_LETTER.len();
                        *next.next_box += 1;
                    }
                    (_, Some(picture)) => {
                        *next.next_picture += 1;
                        // Words in two runs (a reader of this crate writes
                        // a picture's words in one) show as words.
                        if picture.end as usize > end {
                            continue;
                        }
                        out.push_with(self.text.slice(from..picture.start as usize), format);
                        match picture.task {
                            Some(task) => out.push_task(task.mark, task.side, task.corner, format),
                            None => match pictures(self.picture_address(&picture)) {
                                Some(shown) => out.push_picture(shown.image, shown.size, shown.corner, format),
                                None => out.push_with(self.text.slice(picture.start as usize..picture.end as usize), format),
                            },
                        }
                        from = picture.end as usize;
                    }
                    _ => break,
                }
            }
            push_text(out, self.text.slice(from..end), format, tab);
            start = run_end;
        }
    }

    /// Every block in order, as `block` gives it.
    pub fn iter(&self) -> impl Iterator<Item = (BlockKind, RichStr<'_>)> + '_ {
        (0..self.blocks.len()).map(|index| self.block(index))
    }

    /// Writes the blocks into `out`, emptied first, as one rich text a
    /// Label shows: a line break between two items of a list and between
    /// two lines, an empty line between other blocks; a bullet or a number before an item (a
    /// task's box in place of a bullet), a bar before a quote's words, a line of dashes for a rule; a picture's
    /// words.
    ///
    /// Needed for a short text, a reply of a few paragraphs, which a Label
    /// shows whole: a long one is a view's, a few blocks at a time.
    ///
    /// The links keep their ids and their addresses: a Markdown link on a
    /// Label opens its address when pressed.
    pub fn write_rich(&self, out: &mut RichText) {
        self.write_rich_with(out, crate::document::BULLET, &|_| None);
    }

    /// `write_rich`, with `bullet` before an item of a list with no number
    /// in place of gogo's `•`, and each picture `pictures` knows by its
    /// address shown in its words' place.
    ///
    /// Needed by a Label whose text theme writes a bullet (`text_theme
    /// Reader { list bullet="–" }`), so its lists look as a Document's do,
    /// and whose text holds pictures.
    pub fn write_rich_with(&self, out: &mut RichText, bullet: &str, pictures: &dyn Fn(&str) -> Option<PictureBox>) {
        out.clear();
        let mut previous: Option<BlockKind> = None;
        // The next box, picture and link's run to hand on, by their places
        // in `boxes`, `pictures` and `link_runs`.
        let mut next_box: usize = 0;
        let mut next_picture: usize = 0;
        let mut next_link: usize = 0;
        for index in 0..self.blocks.len() {
            let kind: BlockKind = self.blocks.at(index).kind;
            if let Some(before) = previous {
                let is_tight: bool = matches!((before, kind), (BlockKind::ListItem { .. }, BlockKind::ListItem { .. }) | (BlockKind::Line, BlockKind::Line) | (BlockKind::TableRow { .. }, BlockKind::TableRow { is_head: false }));
                out.push(if is_tight { "\n" } else { "\n\n" });
            }
            previous = Some(kind);
            match kind {
                BlockKind::ListItem { depth, number } => {
                    for _ in 1..depth {
                        out.push("    ");
                    }
                    match number {
                        Some(number) => {
                            let mut digits: [u8; 24] = [0; 24];
                            out.push(number_text(number, &mut digits));
                            out.push(". ");
                        }
                        None if self.is_task(index) => {}
                        None => {
                            out.push(bullet);
                            out.push(" ");
                        }
                    }
                }
                BlockKind::Quote(depth) => {
                    for _ in 0..depth {
                        out.push("▍ ");
                    }
                }
                BlockKind::Rule => out.push("———"),
                BlockKind::Paragraph | BlockKind::Heading(_) | BlockKind::Code | BlockKind::Line | BlockKind::Picture | BlockKind::TableRow { .. } => {}
            }
            let mut next: Nexts = Nexts { next_box: &mut next_box, next_picture: &mut next_picture, next_link: &mut next_link };
            // A Label lays its text out as one: a row's cells on one line,
            // apart.
            let tab: Option<&str> = matches!(kind, BlockKind::TableRow { .. }).then_some(TABLE_CELL_GAP);
            self.push_words(index, (self.blocks.at(index).text_start as usize, usize::MAX), out, &mut next, pictures, tab);
        }
        for &(link, start, len) in &self.links {
            out.set_link_url(link, &self.urls[start as usize..(start + len) as usize]);
        }
    }

    /// The format of the last block's last run: `None` when that block
    /// has no words yet.
    fn last_run(&self) -> Option<FormatId> {
        let block: Block = self.blocks.last().expect("a block started with `push_block`");
        self.runs.last().filter(|_| self.runs.len() as u32 > block.runs_start).map(|run| run.format)
    }

    /// `format`'s place in the shared table, added at its end when the
    /// table has no equal format.
    pub(crate) fn format_id(&mut self, format: &TextFormat) -> FormatId {
        if let Some(place) = self.formats.iter().position(|kept| kept == format) {
            return FormatId::new(place as u16);
        }
        assert!(self.formats.len() <= u16::MAX as usize, "blocks have at most 65,536 formats");
        self.formats.push(format.clone());
        FormatId::new((self.formats.len() - 1) as u16)
    }

    /// Adds `text` in `format` to the last block: to its last run when
    /// that run is in `format` and `may_grow`, else as a run of its own.
    fn push_run(&mut self, text: &str, format: FormatId, may_grow: bool) {
        let block_runs: u32 = self.blocks.last_mut().expect("a block started with `push_block`").runs_start;
        let len: u32 = u32::try_from(text.len()).expect("a run of 4 GB or less");
        let runs: &mut Vec<TextRun> = self.runs.in_one_piece();
        let has_run: bool = runs.len() as u32 > block_runs;
        match runs.last_mut() {
            Some(last) if has_run && may_grow && last.format == format => last.len = last.len.checked_add(len).expect("a run of 4 GB or less"),
            _ => runs.push(TextRun { len, format }),
        }
        self.text.push_str(text);
    }

    /// Puts the blocks `lines` of `new` in the place of the blocks `old`: lines of
    /// plain text or of code (`BlockKind::Line`), with no link, no box, no
    /// picture and no table in either.
    ///
    /// Needed so a letter typed into a long file reads its line again, and
    /// not the file. The letters and the places between two edits move, those
    /// after them do not (`gap`).
    ///
    /// WARNING: stops the program past 4 GB of letters or of runs.
    pub(crate) fn splice_lines(&mut self, old: std::ops::Range<usize>, new: &Blocks, lines: std::ops::Range<usize>) {
        debug_assert!([&*self, new].iter().all(|blocks| blocks.link_runs.is_empty() && blocks.boxes.is_empty() && blocks.pictures.is_empty() && blocks.tables.is_empty() && blocks.in_lists.is_empty() && blocks.code_blocks.is_empty() && blocks.named_bullets.is_empty()), "only lines are put in another's place");
        let start = |blocks: &Blocks, index: usize| blocks.blocks.get(index).map_or((blocks.text.len(), blocks.runs.len()), |block| (block.text_start as usize, block.runs_start as usize));
        let ((text_from, runs_from), (text_to, runs_to)): ((usize, usize), (usize, usize)) = (start(self, old.start), start(self, old.end));
        let ((new_text, new_runs), (new_text_end, new_runs_end)): ((usize, usize), (usize, usize)) = (start(new, lines.start), start(new, lines.end));
        // A run names its format by its place in its own blocks' list.
        let formats: Vec<FormatId> = new.formats.iter().map(|format| self.format_id(format)).collect();
        self.text.splice(text_from..text_to, new.text.slice(new_text..new_text_end));
        self.runs.splice(runs_from..runs_to, new.runs.slice(new_runs..new_runs_end).iter().map(|run| TextRun { len: run.len, format: formats[run.format.index()] }));
        let moved: Two = Two(text_from as i64 - new_text as i64, runs_from as i64 - new_runs as i64);
        let by: Two = Two((new_text_end - new_text) as i64 - (text_to - text_from) as i64, (new_runs_end - new_runs) as i64 - (runs_to - runs_from) as i64);
        self.blocks.splice(old, lines.map(|line| new.blocks.at(line).moved(moved)), by);
        u32::try_from(self.text.len()).expect("blocks of 4 GB of letters or less");
        u32::try_from(self.runs.len()).expect("blocks of 4 G runs or less");
    }
}

/// `number` in decimal digits, written into `digits`.
pub(crate) fn number_text(mut number: u64, digits: &mut [u8; 24]) -> &str {
    let mut at: usize = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + (number % 10) as u8;
        number /= 10;
        if number == 0 {
            break;
        }
    }
    std::str::from_utf8(&digits[at..]).expect("ASCII digits")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two texts of the same letters are the same only with the same words bold,
    /// with many runs of two formats and with few.
    ///
    /// Red when a text whose other words turned bold keeps the height it had, and
    /// its last line is cut.
    #[test]
    fn runs_are_the_same_in_equal_formats_alone() {
        let bold: TextFormat = TextFormat { is_bold: true, ..TextFormat::PLAIN };
        let underlined: TextFormat = TextFormat { is_underlined: true, ..TextFormat::PLAIN };
        let words = |formats: &[&TextFormat]| {
            let mut text: RichText = RichText::new();
            for format in formats {
                text.push_with("word ", format);
            }
            text
        };
        let same = |one: &[&TextFormat], other: &[&TextFormat]| are_same_runs(words(one).as_rich_str(), words(other).as_rich_str());
        let (b, u, p): (&TextFormat, &TextFormat, &TextFormat) = (&bold, &underlined, &TextFormat::PLAIN);
        assert!(same(&[b, p, b, p], &[b, p, b, p]) && same(&[b, p], &[b, p]));
        // The same table of formats, and runs as long.
        assert!(!same(&[b, p, u, b, u], &[b, p, u, b, p]));
        // Another table: its numbers say other formats.
        assert!(!same(&[b, p, b, p], &[p, b, p, b]) && !same(&[b, p], &[p, b]));
    }
}
