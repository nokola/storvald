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

use crate::page::{NodeId, NodeName};
use crate::rich::{FormatId, LINE_BOX_LETTER, LinkId, RichStr, RichText, Tap, TextFormat, TextRun};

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
}

/// Where one block starts in the shared letters and runs: it ends where
/// the next one starts.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Block {
    kind: BlockKind,
    text_start: u32,
    runs_start: u32,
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
    text: String,
    runs: Vec<TextRun>,
    formats: Vec<TextFormat>,
    blocks: Vec<Block>,
    /// Each link's address (`set_link_url`), its bytes in `urls`.
    links: Vec<(LinkId, u32, u32)>,
    urls: String,
    /// Each box (`push_box_with`): the byte its letter sits at in `text`,
    /// and its node, in the order of the text.
    boxes: Vec<(u32, NodeId)>,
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
    }

    pub fn len(&self) -> usize {
        self.blocks.len()
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    /// Starts a block of `kind`: the words pushed next go into it.
    ///
    /// WARNING: stops the program past 4 GB of letters or of runs.
    pub fn push_block(&mut self, kind: BlockKind) {
        let text_start: u32 = u32::try_from(self.text.len()).expect("blocks of 4 GB of letters or less");
        let runs_start: u32 = u32::try_from(self.runs.len()).expect("blocks of 4 G runs or less");
        self.blocks.push(Block { kind, text_start, runs_start });
    }

    /// Adds `text` to the last block, in the label's own format.
    pub fn push(&mut self, text: &str) {
        self.push_with(text, &TextFormat::PLAIN);
    }

    /// Adds `text` to the last block in `format`, as `RichText::push_with`
    /// adds it: a format equal to one the blocks have is that one, and
    /// text in the format of the block's last run makes that run longer.
    ///
    /// WARNING: stops the program when no block was started
    /// (`push_block`), and past 65,536 formats.
    pub fn push_with(&mut self, text: &str, format: &TextFormat) {
        if text.is_empty() {
            return;
        }
        let id: FormatId = self.format_id(format);
        self.push_run(text, id, !format.is_isolated);
    }

    /// Adds `text` to the last block as words of the link `link`, in
    /// `format`, as `RichText::push_link` adds them.
    ///
    /// WARNING: stops the program when no block was started.
    pub fn push_link(&mut self, text: &str, link: LinkId, format: &TextFormat) {
        self.push_with(text, &TextFormat { tap: Some(Tap::Link(link)), ..format.clone() });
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

    /// The address of the link `link` (`set_link_url`); `None` for a link
    /// with none.
    pub fn link_url(&self, link: LinkId) -> Option<&str> {
        let &(_, start, len) = self.links.iter().rev().find(|(kept, _, _)| *kept == link)?;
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
    /// formats of every block (a run names its format by its place).
    ///
    /// WARNING: stops the program for an index past the last block.
    pub fn block(&self, index: usize) -> (BlockKind, RichStr<'_>) {
        let block: Block = self.blocks[index];
        let (text_end, runs_end): (usize, usize) = match self.blocks.get(index + 1) {
            Some(next) => (next.text_start as usize, next.runs_start as usize),
            None => (self.text.len(), self.runs.len()),
        };
        let rich: RichStr<'_> = RichStr::from_parts(&self.text[block.text_start as usize..text_end], &self.runs[block.runs_start as usize..runs_end], &self.formats);
        (block.kind, rich)
    }

    /// Every block in order, as `block` gives it.
    pub fn iter(&self) -> impl Iterator<Item = (BlockKind, RichStr<'_>)> + '_ {
        (0..self.blocks.len()).map(|index| self.block(index))
    }

    /// Writes the blocks into `out`, emptied first, as one rich text a
    /// Label shows: a line break after an item of a list, an empty line
    /// after every other block; a bullet or a number before an item, a
    /// bar before a quote's words, a line of dashes for a rule.
    ///
    /// Needed for a short text, a reply of a few paragraphs, which a Label
    /// shows whole: a long one is a view's, a few blocks at a time.
    ///
    /// The links keep their ids and their addresses: a Markdown link on a
    /// Label opens its address when pressed.
    pub fn write_rich(&self, out: &mut RichText) {
        out.clear();
        let mut previous: Option<BlockKind> = None;
        // The next box to hand on, by its place in `boxes`.
        let mut next_box: usize = 0;
        for index in 0..self.blocks.len() {
            let (kind, rich): (BlockKind, RichStr<'_>) = self.block(index);
            let text_start: usize = self.blocks[index].text_start as usize;
            if let Some(before) = previous {
                let is_list: bool = matches!(before, BlockKind::ListItem { .. }) && matches!(kind, BlockKind::ListItem { .. });
                out.push(if is_list { "\n" } else { "\n\n" });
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
                        None => out.push("• "),
                    }
                }
                BlockKind::Quote(depth) => {
                    for _ in 0..depth {
                        out.push("▍ ");
                    }
                }
                BlockKind::Rule => out.push("———"),
                BlockKind::Paragraph | BlockKind::Heading(_) | BlockKind::Code => {}
            }
            for (bytes, format) in rich.spans() {
                let format: &TextFormat = rich.format(format);
                let end: usize = text_start + bytes.end;
                let mut from: usize = text_start + bytes.start;
                while let Some(&(at, node)) = self.boxes.get(next_box).filter(|(at, _)| (*at as usize) < end) {
                    out.push_with(&self.text[from..at as usize], format);
                    out.push_box_with(node, format);
                    from = at as usize + LINE_BOX_LETTER.len();
                    next_box += 1;
                }
                out.push_with(&self.text[from..end], format);
            }
        }
        for &(link, start, len) in &self.links {
            out.set_link_url(link, &self.urls[start as usize..(start + len) as usize]);
        }
    }

    /// The format of the last block's last run: `None` when that block
    /// has no words yet.
    fn last_run(&self) -> Option<FormatId> {
        let block: &Block = self.blocks.last().expect("a block started with `push_block`");
        (self.runs.len() as u32 > block.runs_start).then(|| self.runs[self.runs.len() - 1].format)
    }

    /// `format`'s place in the shared table, added at its end when the
    /// table has no equal format.
    fn format_id(&mut self, format: &TextFormat) -> FormatId {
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
        let block_runs: u32 = self.blocks.last().expect("a block started with `push_block`").runs_start;
        let len: u32 = u32::try_from(text.len()).expect("a run of 4 GB or less");
        let has_run: bool = self.runs.len() as u32 > block_runs;
        match self.runs.last_mut() {
            Some(last) if has_run && may_grow && last.format == format => last.len = last.len.checked_add(len).expect("a run of 4 GB or less"),
            _ => self.runs.push(TextRun { len, format }),
        }
        self.text.push_str(text);
    }
}

/// `number` in decimal digits, written into `digits`.
fn number_text(mut number: u64, digits: &mut [u8; 24]) -> &str {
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
