//! Markdown read into blocks (`Blocks`): a heading, a paragraph, an item
//! of a list, a quote, a block of code and a rule, each a rich text whose
//! words are bold, italic, code or a link (docs/todo-richtext.md, RT9).
//!
//! Needed so a Markdown file and an AI's reply show as they read, not
//! with their stars. Behind the `markdown` feature, on by default: a
//! program that turns it off builds no `pulldown-cmark`.
//!
//! A picture (`![words](address)`) keeps its words in the blocks, with
//! its address beside them (`Blocks::push_picture`): a writer shows the
//! picture in their place once its size is known.
//!
//! Of HTML one thing is read: `<span style="color:red">words</span>` shows
//! its words in that color. Any other HTML shows its source as words.
//!
//! A text a `.gogo` file writes (`rich"…"`) is read here too when it has
//! more of Markdown than a sentence (`sentence::is_markdown_text`), with
//! the file's names (`read_markdown_in_file`). Text that arrives at run
//! time has none: a reply or a file the user opens does not know the
//! page, and must not run its handlers or show its values.

use pulldown_cmark::{CodeBlockKind, CowStr, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::blocks::{BlockKind, Blocks, SourceMap, TaskLook};
use crate::css_color::css_color;
use crate::page::Color_Straight_Srgb_4xU8_RGBA;
use crate::rich::{LINE_BOX_LETTER, LinkId, Tap, TaskMark, TextFormat};
use crate::sentence::{BOXES_COUNTED, SentenceError, is_name};
use crate::syntax::{CodeColors, LineState, Syntax};
use crate::units::Epx;

/// How each part of Markdown is formatted (`read_markdown`): a format a
/// part's words take on top of the text's own, so a bold word in a
/// heading is the heading's size and bold.
///
/// `MarkdownFormats::new` is gogo's: right in any theme with nothing
/// written. A program changes a field, or names a style of its file
/// (`TextFormat::of_style`), which then gives every word of that part.
#[derive(Clone, Debug, PartialEq)]
pub struct MarkdownFormats {
    /// Headings 1 to 6.
    pub headings: [TextFormat; 6],
    /// Code, in a line (`` `code` ``) and in a block.
    pub code: TextFormat,
    /// A link's words.
    pub link: TextFormat,
    /// A quote's words.
    pub quote: TextFormat,
    /// A task's box (`- [ ]`, `- [x]`).
    pub task: TaskLook,
    /// The colors of the words of a block of code tagged `gogo` or `diff`
    /// (```` ```gogo ````), over `code`.
    pub code_colors: CodeColors,
    /// The names of bullets a Document has boxes for (`template Bullet
    /// for_type=worked`): an item that starts `[worked]` shows those boxes as
    /// its bullet. `None`: none, and such an item shows its text as it is.
    pub bullets: Option<std::sync::Arc<[Box<str>]>>,
    /// The files of bold and italic words, for a text whose font is a
    /// `font_family`. `None` for a text in one file: the text engine draws
    /// its bold and its italic. Words with a font of their own (`code
    /// font=`) keep it.
    pub styled_files: Option<crate::font_style::StyledFiles>,
}

impl MarkdownFormats {
    /// gogo's formats for Markdown shown in text of `font_size` and
    /// `color`: headings bold and bigger by a browser's ratios (2, 1.5,
    /// 1.17, 1, 0.83 and 0.67 of the text's size), code on a tint of the
    /// text's color, a link underlined in the text's color, a quote in
    /// the text's color, dimmer, a task's box 0.8 of the text's size, the
    /// words of a block of gogo code in gogo's colors for that color.
    ///
    /// Needed from the text's own size and color, so the parts look right
    /// in a light theme and a dark one, in any size.
    pub fn new(font_size: Epx, color: Color_Straight_Srgb_4xU8_RGBA) -> MarkdownFormats {
        let heading = |ratio: f32| TextFormat { font_size: Some(Epx(font_size.0 * ratio)), is_bold: true, ..TextFormat::PLAIN };
        let [red, green, blue, alpha]: [u8; 4] = color.0;
        let faded = |share: u32| Color_Straight_Srgb_4xU8_RGBA([red, green, blue, ((u32::from(alpha) * share + 127) / 255) as u8]);
        MarkdownFormats {
            headings: [heading(2.0), heading(1.5), heading(1.17), heading(1.0), heading(0.83), heading(0.67)],
            code: TextFormat { background: Some(faded(CODE_TINT_SHARE)), ..TextFormat::PLAIN },
            link: TextFormat { is_underlined: true, ..TextFormat::PLAIN },
            quote: TextFormat { color: Some(faded(QUOTE_SHARE)), ..TextFormat::PLAIN },
            task: TaskLook::new(font_size),
            code_colors: CodeColors::new(color),
            bullets: None,
            styled_files: None,
        }
    }
}

/// How much of the text's color tints code's background, of 255: a light
/// wash in either theme.
const CODE_TINT_SHARE: u32 = 31;

/// How much of the text's color a quote's words keep, of 255.
const QUOTE_SHARE: u32 = 178;

/// The deepest list whose number is kept: an item deeper still counts as
/// that deep.
const LISTS_KEPT: usize = 16;

/// Reads `source`, Markdown (CommonMark, with tables, task lists and
/// strikethrough), into `out`, emptied first: one block for each heading,
/// paragraph, item of a list, quote's paragraph, block of code and rule,
/// its words in `formats`. Each link gets an id, its place among the
/// links from 0 (`LinkId`), and its address (`Blocks::link_url`): on a
/// Label it opens when pressed.
///
/// Needed so Markdown shows as it reads: a Label shows a short text whole
/// (`Blocks::write_rich`), a view a long one a few blocks at a time.
///
/// `out` keeps its room: read again, it allocates no letter, run or block
/// once it has had its most (the reader's own work allocates a little).
pub fn read_markdown(source: &str, formats: &MarkdownFormats, out: &mut Blocks) {
    let _ = read(source, formats, None, out, None);
}

/// The words `source`, Markdown, shows: a line each heading, paragraph, item of
/// a list and row of a table, with no mark and no address. A picture is the
/// words written for it.
///
/// Needed where words are said and not drawn: a screen reader would say each
/// star and each bracket.
pub fn markdown_words(source: &str) -> String {
    let mut blocks: Blocks = Blocks::default();
    read_markdown(source, &MarkdownFormats::new(Epx(16.0), Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF)), &mut blocks);
    let mut words: String = String::with_capacity(source.len());
    for block in 0..blocks.len() {
        let line: String = blocks.letters_of(block).replace(LINE_BOX_LETTER, "");
        if !line.trim().is_empty() {
            words.push_str(if words.is_empty() { "" } else { "\n" });
            words.push_str(line.trim());
        }
    }
    words
}

/// `read_markdown`, with where each piece of the words came from in
/// `source` noted in `sources`, emptied first.
///
/// Needed by a Document: its selection is two places in the text code
/// wrote (`SourceByte`).
pub(crate) fn read_markdown_mapped(source: &str, formats: &MarkdownFormats, out: &mut Blocks, sources: &mut SourceMap) {
    sources.clear();
    let _ = read(source, formats, None, out, Some(&mut *sources));
    sources.end(out.letters_len(), source.len());
}

/// What the names of a text a `.gogo` file writes stand for
/// (`read_markdown_in_file`): `[words](name)`, `{$name}` and `{name}`.
///
/// Needed apart from the reader: the build only collects the names to
/// check them, and the running program fills in the formats, the values'
/// text and the boxes.
pub(crate) trait FileNames {
    /// The format of the words `[words](name)` marks: the Label's `Run`
    /// `name`'s.
    fn run_format(&mut self, name: &str) -> TextFormat;
    /// Adds the text of the value `name` (`{$name}`) to `out`'s last
    /// block, in `format`.
    fn push_value(&mut self, name: &str, format: &TextFormat, out: &mut Blocks);
    /// Adds a box for the Label's child `name` (`{name}`) to `out`'s last
    /// block, in `format`: the `place`-th time the text writes it.
    fn push_child(&mut self, name: &str, place: usize, format: &TextFormat, out: &mut Blocks);
    /// Notes the picture `address` (`![words](res://…)`), one the build
    /// holds.
    ///
    /// Needed by the build, which puts the picture into the program; the
    /// running program finds it by its address.
    fn picture(&mut self, address: &str);
    /// Whether a mark letter that marks nothing (`2 * 3`, a lone `[`) is a
    /// mistake, as in a Label's sentence. A Document's text is Markdown as a
    /// `.md` file has it, where that is a letter.
    fn refuses_lone_marks(&self) -> bool {
        true
    }
}

/// Reads `source`, a text a `.gogo` file writes, as `read_markdown` does,
/// with the file's names: `[words](name)` gives words the format of the
/// Label's `Run` `name` (a link when its target is no name), `{$name}`
/// shows a value's text, `{name}` a box. Every mark letter is a mark, as
/// in a sentence: a `*`, `[`, `]`, `` ` ``, `{` or `}` that marks nothing
/// does not read, and `\n` and `\t` are a line break and a tab.
///
/// Needed so one text means the same whoever reads it: a sentence's
/// reader (`sentence::read_sentence`) and this one read the marks they
/// share alike.
///
/// Returns the first thing that does not read, with the blocks read
/// around it.
pub(crate) fn read_markdown_in_file(source: &str, formats: &MarkdownFormats, names: &mut dyn FileNames, out: &mut Blocks) -> Result<(), SentenceError> {
    read(source, formats, Some(names), out, None)
}

/// The parts of Markdown past CommonMark that gogo reads: tables, a line
/// through words (`~~words~~`) and tasks (`- [ ]`). One set, so
/// `task_spots` finds the tasks the reader reads.
const READ_OPTIONS: Options = Options::ENABLE_TABLES.union(Options::ENABLE_STRIKETHROUGH).union(Options::ENABLE_TASKLISTS);

/// A task in Markdown (`- [ ]`, `- [x]`): whether it is done, and the
/// byte of its `[` in the text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TaskSpot {
    pub(crate) mark: TaskMark,
    pub(crate) at: u32,
}

/// The tasks of `source` into `out`, emptied first, in the order the
/// reader reads them (`read_markdown`): task `i` is the text's `i`th
/// task box.
///
/// Needed before a frame's resolve: a task's Check is made and set
/// checked or not then, and the text itself is read after the resolve
/// (docs/todo-richtext.md RT25).
///
/// WARNING: parses the whole text; call it once for each text code
/// writes, never each frame.
pub(crate) fn task_spots(source: &str, out: &mut Vec<TaskSpot>) {
    out.clear();
    // A text with no `[` holds no task: no parse.
    if !source.contains('[') {
        return;
    }
    for (event, bytes) in Parser::new_ext(source, READ_OPTIONS).into_offset_iter() {
        if let Event::TaskListMarker(is_done) = event {
            let at: u32 = u32::try_from(bytes.start).unwrap_or(u32::MAX);
            out.push(TaskSpot { mark: if is_done { TaskMark::Done } else { TaskMark::ToDo }, at });
        }
    }
}

/// What `read_markdown` and `read_markdown_in_file` do.
fn read<'a>(source: &'a str, formats: &'a MarkdownFormats, names: Option<&'a mut dyn FileNames>, out: &'a mut Blocks, sources: Option<&'a mut SourceMap>) -> Result<(), SentenceError> {
    out.clear();
    let mut reader: Reader<'a> = Reader { out, formats, source, names, sources, at: 0, is_exact: false, error: None, base: Base::Plain, quote_depth: 0, lists: [None; LISTS_KEPT], list_depth: 0, is_item_open: false, strong: 0, emphasis: 0, strikes: 0, spans: Vec::new(), links: 0, link: None, run_link: None, link_count: 0, written: [""; BOXES_COUNTED], box_count: 0, is_in_code_block: false, code_link: None, code_syntax: Syntax::None, code_state: LineState::default(), is_newline_owed: false, table_cells: 0, is_table_head: false, picture: None, picture_depth: 0, picture_words: String::new(), words_from: 0 };
    for (event, bytes) in Parser::new_ext(source, READ_OPTIONS).into_offset_iter() {
        reader.read(event, bytes);
    }
    // Once every word has its whole format: bold code keeps its bold, which
    // a file written earlier would take with it when code's own font
    // replaces that file.
    if let Some(files) = &formats.styled_files {
        reader.out.formats_mut().iter_mut().for_each(|format| files.write_on(format));
    }
    reader.error.map_or(Ok(()), Err)
}

/// The format a block gives its words before a word's own (bold, a
/// link).
#[derive(Clone, Copy, PartialEq)]
enum Base {
    Plain,
    Heading(usize),
    Quote,
    Code,
}

/// A `<span …>` whose end is still to come.
#[derive(Clone, Copy)]
struct Span {
    /// The color of its words. `None`: it says none, so it shows as it is
    /// written, and so does its end.
    color: Option<Color_Straight_Srgb_4xU8_RGBA>,
    /// It is inside a link: its color goes over the link's. A link inside
    /// it keeps the link's own.
    is_in_link: bool,
}

/// What the reader knows between two events of `pulldown-cmark`.
struct Reader<'a> {
    out: &'a mut Blocks,
    formats: &'a MarkdownFormats,
    source: &'a str,
    /// A `.gogo` file's names, for a text the file writes; `None` for text
    /// that arrives at run time.
    names: Option<&'a mut dyn FileNames>,
    /// Where each piece of the words came from (`read_markdown_mapped`);
    /// `None` when nobody asked.
    sources: Option<&'a mut SourceMap>,
    /// Where the next words come from in the source: the event's own
    /// letters, or its start.
    at: usize,
    /// The next words are the source's own letters at `at`.
    is_exact: bool,
    /// The first thing of a file's text that does not read.
    error: Option<SentenceError>,
    base: Base,
    quote_depth: u8,
    /// Each open list's next number, `None` for a list of bullets.
    lists: [Option<u64>; LISTS_KEPT],
    list_depth: usize,
    /// An item's block was started and has no paragraph yet: its first
    /// paragraph goes into it.
    is_item_open: bool,
    strong: u32,
    emphasis: u32,
    /// How many `~~` are open around the words being read.
    strikes: u32,
    /// The `<span>`s open around the words being read, outermost first.
    spans: Vec<Span>,
    links: u32,
    /// The link whose words are being read: the outermost one open.
    link: Option<LinkId>,
    /// The format of the `Run` whose words are being read, in a file's
    /// text (`[words](name)`): the outermost link open names it.
    run_link: Option<TextFormat>,
    /// How many links were read: the next link's id.
    link_count: u32,
    /// The boxes a file's text wrote so far, to count each one's place:
    /// the third `{save}` is `save#3`.
    written: [&'a str; BOXES_COUNTED],
    box_count: usize,
    is_in_code_block: bool,
    /// The language the block of code being read is tagged with: its words
    /// show in that language's colors (`gogo`, `rust`).
    code_syntax: Syntax,
    /// The line that opens the block of code being read, after its marks, when
    /// it leads somewhere (`fence_link`): `diff [48 more lines](all.diff)`.
    code_link: Option<CowStr<'a>>,
    /// What the next line of a block of code starts inside of
    /// (`Syntax::words`).
    code_state: LineState,
    /// A block of code's last line end, held back: written before its
    /// next line, dropped at its end.
    is_newline_owed: bool,
    /// The cells of the table row being read, so far; 0 outside a table.
    table_cells: u32,
    /// The table's head row is being read: its words are bold.
    is_table_head: bool,
    /// The picture whose words are being read (`![words](address)`): its
    /// address, and where it starts and ends in the source.
    picture: Option<(CowStr<'a>, std::ops::Range<usize>)>,
    /// How many pictures are open: a picture inside a picture's words
    /// gives its words to the outer one.
    picture_depth: u32,
    /// The open picture's words, read so far.
    picture_words: String,
    /// What the source has before this byte shows no words: the name of a
    /// bullet stands there (`read_bullet`).
    words_from: usize,
}

impl<'a> Reader<'a> {
    fn read(&mut self, event: Event<'a>, bytes: std::ops::Range<usize>) {
        if bytes.start < self.words_from && matches!(event, Event::Text(_) | Event::SoftBreak | Event::Start(Tag::Link { .. }) | Event::End(TagEnd::Link)) {
            // The words after the name begin in the same piece as the space
            // before them.
            if let Event::Text(text) = event
                && bytes.end > self.words_from
            {
                let words: CowStr<'a> = if self.source.get(bytes.clone()) == Some(&*text) { CowStr::Borrowed(&self.source[self.words_from..bytes.end]) } else { text.trim_start().to_string().into() };
                self.read(Event::Text(words), self.words_from..bytes.end);
            }
            return;
        }
        if self.sources.is_some() {
            self.note_event(&event, &bytes);
        }
        if self.picture_depth > 0 {
            return self.read_picture_words(event);
        }
        match event {
            Event::Start(tag) => self.start(tag, bytes),
            Event::End(tag) => self.end(tag, bytes),
            // A file's text is read for its names where its letters are
            // the source's own: an entity read into a letter holds none.
            Event::Text(text) if self.names.is_some() && !self.is_in_code_block => match self.source.get(bytes.clone()) {
                Some(written) if written == &*text => self.file_words(written, bytes.start),
                _ => self.words(&text),
            },
            Event::Text(text) => self.words(&text),
            Event::Code(text) | Event::InlineMath(text) | Event::DisplayMath(text) => {
                let mut format: TextFormat = self.format();
                overlay(&mut format, &self.formats.code);
                self.open_block_if_none();
                self.push_words(&text, &format);
            }
            Event::InlineHtml(tag) if self.is_colored_span(&tag) => {}
            Event::Html(text) | Event::InlineHtml(text) => self.words(text.trim_end_matches('\n')),
            Event::FootnoteReference(name) => {
                self.words("[");
                self.words(&name);
                self.words("]");
            }
            Event::SoftBreak => self.words(" "),
            Event::HardBreak => self.words("\n"),
            Event::Rule => {
                let lists: u8 = self.lists_around();
                self.out.push_block_in_lists(BlockKind::Rule, lists);
            }
            Event::TaskListMarker(is_done) => self.task(if is_done { TaskMark::Done } else { TaskMark::ToDo }),
        }
    }

    /// How many lists are open around what is read now.
    fn lists_around(&self) -> u8 {
        self.list_depth.min(usize::from(u8::MAX)) as u8
    }

    fn start(&mut self, tag: Tag<'a>, bytes: std::ops::Range<usize>) {
        match tag {
            Tag::Paragraph => {
                if self.is_item_open {
                    self.is_item_open = false;
                } else {
                    let lists: u8 = self.lists_around();
                    self.out.push_block_in_lists(if self.quote_depth > 0 { BlockKind::Quote(self.quote_depth) } else { BlockKind::Paragraph }, lists);
                }
                self.base = if self.quote_depth > 0 { Base::Quote } else { Base::Plain };
            }
            Tag::Heading { level, .. } => {
                let level: usize = match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    HeadingLevel::H4 => 4,
                    HeadingLevel::H5 => 5,
                    HeadingLevel::H6 => 6,
                };
                self.is_item_open = false;
                let lists: u8 = self.lists_around();
                self.out.push_block_in_lists(BlockKind::Heading(level as u8), lists);
                self.base = Base::Heading(level - 1);
            }
            Tag::BlockQuote(_) => self.quote_depth = self.quote_depth.saturating_add(1),
            Tag::CodeBlock(kind) => {
                self.is_item_open = false;
                let lists: u8 = self.lists_around();
                self.base = Base::Code;
                self.is_in_code_block = true;
                self.is_newline_owed = false;
                let info: CowStr<'a> = match kind {
                    CodeBlockKind::Fenced(info) => info,
                    CodeBlockKind::Indented => "".into(),
                };
                let language: &str = info.split_whitespace().next().unwrap_or("");
                self.code_syntax = Syntax::of_tag(language);
                // In a file's text a link's name is a `Run`'s.
                let is_link: bool = self.names.is_none() && fence_link(&info).is_some();
                // A press anywhere on a block that is a link follows it: no box
                // of a `template CodeBlock` lies over one.
                if is_link {
                    self.out.push_block_in_lists(BlockKind::Code, lists);
                } else {
                    self.out.push_code_block(&info, lists);
                }
                self.code_link = is_link.then_some(info);
                self.code_state = LineState::default();
            }
            Tag::HtmlBlock => {
                self.is_item_open = false;
                let lists: u8 = self.lists_around();
                self.out.push_block_in_lists(BlockKind::Paragraph, lists);
                self.base = Base::Plain;
            }
            Tag::List(first) => {
                if self.list_depth < LISTS_KEPT {
                    self.lists[self.list_depth] = first;
                }
                self.list_depth += 1;
            }
            Tag::Item => {
                let kept: usize = self.list_depth.clamp(1, LISTS_KEPT) - 1;
                let number: Option<u64> = self.lists[kept];
                if let Some(next) = &mut self.lists[kept] {
                    *next += 1;
                }
                self.out.push_block(BlockKind::ListItem { depth: self.lists_around(), number });
                if number.is_none() {
                    self.read_bullet(bytes);
                }
                self.base = Base::Plain;
                self.is_item_open = true;
            }
            Tag::Table(aligns) => {
                self.is_item_open = false;
                // In a quote, its words take a quote's look, as a
                // paragraph's do.
                self.base = if self.quote_depth > 0 { Base::Quote } else { Base::Plain };
                self.out.push_table(aligns.iter().map(|align| match align {
                    pulldown_cmark::Alignment::Center => crate::draw::TextAlign::Center,
                    pulldown_cmark::Alignment::Right => crate::draw::TextAlign::End,
                    pulldown_cmark::Alignment::Left | pulldown_cmark::Alignment::None => crate::draw::TextAlign::Start,
                }));
            }
            Tag::TableHead | Tag::TableRow => {
                self.is_table_head = matches!(tag, Tag::TableHead);
                self.out.push_block(BlockKind::TableRow { is_head: self.is_table_head });
                self.table_cells = 0;
            }
            Tag::TableCell => {
                // A tab between two cells: a copy hands the row on as
                // its cells, a tab apart.
                if self.table_cells > 0 {
                    if let Some(sources) = &mut self.sources {
                        sources.note(self.out.letters_len(), bytes.start, false);
                    }
                    self.out.push("\t");
                }
                self.table_cells += 1;
            }
            Tag::Emphasis => self.emphasis += 1,
            Tag::Strong => self.strong += 1,
            Tag::Strikethrough => self.strikes += 1,
            Tag::Link { dest_url, .. } => {
                if self.links == 0 {
                    // In a file's text a name is a `Run`'s; at run time
                    // every target is an address.
                    if let Some(names) = &mut self.names
                        && is_name(&dest_url)
                    {
                        self.run_link = Some(names.run_format(&dest_url));
                    } else {
                        let link: LinkId = LinkId(self.link_count);
                        self.link_count += 1;
                        self.out.set_link_url(link, &dest_url);
                        self.link = Some(link);
                    }
                }
                self.links += 1;
            }
            Tag::Image { dest_url, .. } => {
                // A file's text shows the build's pictures alone: the
                // build puts them into the program.
                if let Some(names) = &mut self.names {
                    if dest_url.starts_with("res://") {
                        names.picture(&dest_url);
                    } else {
                        self.fail(bytes.start, format!("`{dest_url}` — a picture in a file's text is one the build holds, `res://…`; a picture from a file or the web is shown from code (`set_markdown_in`)"));
                    }
                }
                self.picture = Some((dest_url, bytes));
                self.picture_depth = 1;
                self.picture_words.clear();
            }
            // Raw HTML and the rest show their words as they are.
            _ => {}
        }
    }

    /// Reads the name that `item`, an item with a bullet, starts with in square
    /// brackets (`- [worked] Build it`), where the Document has boxes for it
    /// (`MarkdownFormats::bullets`). The item's words start after it.
    ///
    /// Gotcha: a space or the line's end stands after the bracket, so a link
    /// (`[worked](https://…)`) stays one.
    fn read_bullet(&mut self, item: std::ops::Range<usize>) {
        let Some(bullets) = &self.formats.bullets else { return };
        let source: &'a str = self.source;
        // After the list's own mark: `-`, `*` or `+`.
        let Some(words) = source.get(item.start..item.end).and_then(|item| item.trim_start().get(1..)) else { return };
        let Some((name, rest)) = words.trim_start().strip_prefix('[').and_then(|named| named.split_once(']')) else { return };
        if (rest.is_empty() || rest.starts_with(char::is_whitespace)) && bullets.iter().any(|bullet| **bullet == *name) {
            self.out.name_bullet(name);
            self.words_from = item.end - rest.trim_start().len();
        }
    }

    fn end(&mut self, tag: TagEnd, bytes: std::ops::Range<usize>) {
        // A `<span>` nobody ended colors its own block and no more.
        if matches!(tag, TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::TableCell | TagEnd::Item) {
            self.spans.clear();
        }
        match tag {
            TagEnd::Paragraph => {
                self.out.mark_picture_block();
                self.base = if self.quote_depth > 0 { Base::Quote } else { Base::Plain };
            }
            TagEnd::TableHead => self.is_table_head = false,
            TagEnd::Table => self.table_cells = 0,
            TagEnd::Heading(_) | TagEnd::HtmlBlock => self.base = if self.quote_depth > 0 { Base::Quote } else { Base::Plain },
            TagEnd::BlockQuote(_) => self.quote_depth = self.quote_depth.saturating_sub(1),
            TagEnd::CodeBlock => {
                if let Some(info) = self.code_link.take() {
                    self.push_code_link(&info, bytes.end);
                }
                self.is_in_code_block = false;
                self.is_newline_owed = false;
                self.base = Base::Plain;
            }
            TagEnd::List(_) => self.list_depth = self.list_depth.saturating_sub(1),
            TagEnd::Item => self.is_item_open = false,
            TagEnd::Emphasis => self.emphasis = self.emphasis.saturating_sub(1),
            TagEnd::Strong => self.strong = self.strong.saturating_sub(1),
            TagEnd::Strikethrough => self.strikes = self.strikes.saturating_sub(1),
            TagEnd::Link => {
                self.links = self.links.saturating_sub(1);
                if self.links == 0 {
                    self.link = None;
                    self.run_link = None;
                }
            }
            _ => {}
        }
    }

    /// Reads `event`, inside a picture's words: its letters join the
    /// words, its marks are dropped, and the picture's end adds it to the
    /// block (`push_picture`).
    ///
    /// Needed apart from `read`: a picture's words are what shows while
    /// it loads and what a copy takes, one piece of plain words.
    #[cold]
    #[inline(never)]
    fn read_picture_words(&mut self, event: Event<'a>) {
        match event {
            Event::Start(Tag::Image { .. }) => self.picture_depth += 1,
            Event::End(TagEnd::Image) => {
                self.picture_depth -= 1;
                if self.picture_depth == 0 {
                    self.push_picture();
                }
            }
            Event::Text(text) | Event::Code(text) | Event::InlineMath(text) | Event::DisplayMath(text) | Event::Html(text) | Event::InlineHtml(text) => self.picture_words.push_str(&text),
            Event::SoftBreak | Event::HardBreak => self.picture_words.push(' '),
            _ => {}
        }
    }

    /// Whether `tag` starts or ends a colored `<span>`, which is read and
    /// not shown.
    ///
    /// Needed because Markdown has no color of its own, and a file that
    /// colors words (a todo list's red TODO) writes them in a `<span>`,
    /// which GitHub and VS Code show.
    ///
    /// A `<span>` that says no color is counted too, so its `</span>` ends
    /// it and not the colored one around it.
    fn is_colored_span(&mut self, tag: &str) -> bool {
        if tag.eq_ignore_ascii_case("</span>") {
            return self.spans.pop().is_some_and(|span| span.color.is_some());
        }
        let Some(words) = tag.get(..5).filter(|start| start.eq_ignore_ascii_case("<span")).map(|_| &tag[5..]) else { return false };
        if !words.starts_with(|next: char| next == '>' || next.is_whitespace()) {
            return false;
        }
        let color: Option<Color_Straight_Srgb_4xU8_RGBA> = span_color(words);
        self.spans.push(Span { color, is_in_link: self.links > 0 });
        color.is_some()
    }

    /// Adds the picture whose words were read to the block being read: its
    /// words, or with none its address's file name, in the format of the
    /// words around it (a link's, when a link holds it).
    fn push_picture(&mut self) {
        let Some((address, bytes)) = self.picture.take() else { return };
        self.open_block_if_none();
        let format: TextFormat = self.format();
        if self.picture_words.trim().is_empty() {
            self.picture_words.clear();
            self.picture_words.push_str(file_name(&address));
        }
        if let Some(sources) = &mut self.sources {
            sources.note(self.out.letters_len(), bytes.start, false);
        }
        self.out.push_picture(&self.picture_words, &address, &format);
        // A selection that ends at its words' end ends at its `)`.
        if let Some(sources) = &mut self.sources {
            sources.note(self.out.letters_len(), bytes.end, false);
        }
    }

    /// Adds the words of the link that `info` ends with, the line that opened
    /// the block of code read last, as the block's last line, in the text's own
    /// font. The whole block presses the link (`DocumentView::place_taps`).
    ///
    /// `ends_at`: where the block ends in the source: the words stand there
    /// for a selection, after the code's.
    fn push_code_link(&mut self, info: &str, ends_at: usize) {
        let Some((words, address)) = fence_link(info) else { return };
        let link: LinkId = LinkId(self.link_count);
        self.link_count += 1;
        self.out.set_link_url(link, address);
        if let Some(sources) = &mut self.sources {
            sources.note(self.out.letters_len(), ends_at, false);
        }
        if self.out.letters_start(self.out.len() - 1) < self.out.letters_len() {
            self.out.push_with("\n", &self.formats.code);
        }
        let mut format: TextFormat = TextFormat::PLAIN;
        overlay(&mut format, &self.formats.link);
        self.out.push_link(words, link, &format);
    }

    /// Adds `text` to the block being read, in the format its block and
    /// its marks give it.
    fn words(&mut self, text: &str) {
        self.open_block_if_none();
        let format: TextFormat = self.format();
        if self.is_in_code_block {
            if self.is_newline_owed {
                // The line end of the line before: it carries on that
                // line's piece of the source.
                self.out.push_with("\n", &format);
            }
            self.is_newline_owed = text.ends_with('\n');
            let lines: &str = text.strip_suffix('\n').unwrap_or(text);
            match self.code_syntax {
                Syntax::None => self.push_words(lines, &format),
                _ => self.push_code(lines, &format),
            }
        } else {
            self.push_words(text, &format);
        }
    }

    /// Adds `text`, lines of a block of code in a language with colors, to
    /// the last block: each word in its color over `format`
    /// (`Syntax::words`), what is between the words in `format`.
    ///
    /// Needed so an example reads as code wherever Markdown shows it (a
    /// project's docs in Storvald, an AI's reply, the explanation of an
    /// error), and a change as a change (an edit in a chat).
    fn push_code(&mut self, text: &str, format: &TextFormat) {
        for (index, line) in text.split('\n').enumerate() {
            if index > 0 {
                self.push_words("\n", format);
            }
            let mut state: LineState = self.code_state;
            let mut done: usize = 0;
            self.code_syntax.words(line, &mut state, |start, end, word| {
                if start > done {
                    self.push_words(&line[done..start], format);
                }
                let colored: TextFormat = TextFormat { color: self.formats.code_colors.of(word).color, ..format.clone() };
                self.push_words(&line[start..end], &colored);
                done = end;
            });
            if done < line.len() {
                self.push_words(&line[done..], format);
            }
            self.code_state = state;
        }
    }

    /// Adds `text` to the last block in `format`, noting where its letters
    /// came from (`sources`, `at`).
    fn push_words(&mut self, text: &str, format: &TextFormat) {
        if let Some(sources) = &mut self.sources {
            sources.note(self.out.letters_len(), self.at, self.is_exact);
        }
        if self.table_cells > 0 && text.contains('\t') {
            // A tab in a cell is a space: a row's tabs part its cells.
            for (at, piece) in text.split('\t').enumerate() {
                if at > 0 {
                    self.out.push_with(" ", format);
                }
                self.out.push_with(piece, format);
            }
        } else {
            self.out.push_with(text, format);
        }
        if self.is_exact {
            self.at += text.len();
        }
    }

    /// Notes where the words `event` adds come from (`at`, `is_exact`):
    /// a text's own letters where they are the source's, else the place
    /// of what they stand for.
    ///
    /// Needed only when someone asked where the words came from
    /// (`sources`): a Label's text is read with none.
    fn note_event(&mut self, event: &Event<'_>, bytes: &std::ops::Range<usize>) {
        let text: Option<&str> = match event {
            Event::Text(text) | Event::Code(text) | Event::InlineMath(text) | Event::DisplayMath(text) | Event::Html(text) | Event::InlineHtml(text) => Some(text),
            _ => None,
        };
        (self.at, self.is_exact) = match text.and_then(|text| place_in(self.source, text)) {
            Some(at) => (at, true),
            None => (bytes.start, false),
        };
    }

    /// Adds `text`, letters of a file's text at byte `start` of the
    /// source, reading its names (`{$name}`, `{name}`) and the escapes a
    /// `.gogo` string has that Markdown has not (`\n`, `\t`). A mark
    /// letter left here marked nothing (Markdown leaves it as a letter),
    /// and does not read.
    fn file_words(&mut self, text: &'a str, start: usize) {
        let bytes: &[u8] = text.as_bytes();
        let mut from: usize = 0;
        let refuses_lone_marks: bool = self.names.as_ref().is_some_and(|names| names.refuses_lone_marks());
        let mut at: usize = 0;
        while at < bytes.len() {
            let byte: u8 = bytes[at];
            if !matches!(byte, b'{' | b'}' | b'*' | b'[' | b']' | b'`' | b'\\') {
                at += 1;
                continue;
            }
            // `pulldown-cmark` starts an escaped letter's text right after
            // its `\`: that letter is a letter.
            if at == 0 && start > 0 && self.source.as_bytes()[start - 1] == b'\\' {
                at += 1;
                continue;
            }
            self.words(&text[from..at]);
            let problem: Option<String> = match byte {
                b'{' => match text[at..].find('}') {
                    None => Some("a `{` with no `}` — write `\\{` for a brace".to_string()),
                    Some(close) => {
                        let inner: &'a str = &text[at + 1..at + close];
                        match inner.strip_prefix('$') {
                            Some(name) if is_name(name) => {
                                self.value(name);
                                at += close + 1;
                                None
                            }
                            None if is_name(inner) => {
                                self.child(inner);
                                at += close + 1;
                                None
                            }
                            _ => Some(format!("`{{{inner}}}` is no place — `{{$name}}` shows a value, `{{name}}` a child of the Label; write `\\{{` for a brace")),
                        }
                    }
                },
                b'\\' => match bytes.get(at + 1) {
                    Some(b'n' | b't') if !refuses_lone_marks => {
                        self.fail(start + at, format!("`{}` shows as it is in a Document's text — write the text over several lines, between three quotes", &text[at..at + 2]));
                        at += 2;
                        None
                    }
                    Some(b'n') => {
                        self.words("\n");
                        at += 2;
                        None
                    }
                    Some(b't') => {
                        self.words("\t");
                        at += 2;
                        None
                    }
                    Some(_) => Some(format!("unknown escape `{}`", &text[at..text[at..].char_indices().nth(2).map_or(text.len(), |(end, _)| at + end)])),
                    None => Some("a `\\` at the end escapes nothing — write `\\\\` for a backslash".to_string()),
                },
                b'}' => Some("a `}` with no `{` — write `\\}` for a brace".to_string()),
                b'*' => Some("a `*` that marks nothing — Markdown's marks start right before a word and end right after one; write `\\*` for a star".to_string()),
                b'`' => Some("a `` ` `` with no end — write ``\\` `` for a backtick".to_string()),
                _ => Some(format!("a `{}` that marks nothing — `[words](name)` gives words a `Run`'s format, `[words](https://…)` links them; write `\\{}` for a bracket", byte as char, byte as char)),
            };
            if let Some(message) = problem {
                if !refuses_lone_marks {
                    (from, at) = (at, at + 1);
                    continue;
                }
                self.fail(start + at, message);
                self.words(&text[at..]);
                return;
            }
            from = at;
        }
        self.words(&text[from..]);
    }

    /// Adds the text of the value `name` of a file's text, in a run kept
    /// apart from the words around it (`TextFormat::is_isolated`).
    fn value(&mut self, name: &str) {
        let mut format: TextFormat = self.format();
        format.is_isolated = true;
        self.open_block_if_none();
        if let Some(names) = &mut self.names {
            names.push_value(name, &format, self.out);
        }
    }

    /// Adds a box for the Label's child `name`, which a file's text writes.
    fn child(&mut self, name: &'a str) {
        let place: usize = 1 + self.written[..self.box_count.min(BOXES_COUNTED)].iter().filter(|before| **before == name).count();
        if self.box_count < BOXES_COUNTED {
            self.written[self.box_count] = name;
        }
        self.box_count += 1;
        let format: TextFormat = self.format();
        self.open_block_if_none();
        if let Some(names) = &mut self.names {
            names.push_child(name, place, &format, self.out);
        }
    }

    /// Keeps the first thing of a file's text that does not read.
    fn fail(&mut self, at: usize, message: String) {
        if self.error.is_none() {
            self.error = Some(SentenceError { at, message });
        }
    }

    /// Adds a task's box (`- [ ]`, `- [x]`) and a space: its letter, "☐"
    /// or "☑", which a writer shows as a box gogo draws, in the text
    /// theme's `task` look.
    fn task(&mut self, mark: TaskMark) {
        self.open_block_if_none();
        let format: TextFormat = self.format();
        if let Some(sources) = &mut self.sources {
            sources.note(self.out.letters_len(), self.at, self.is_exact);
        }
        self.out.push_task(mark, &self.formats.task, &format);
        self.words(" ");
    }

    /// Starts a paragraph for words that come before any block: text
    /// `pulldown-cmark` hands out with no paragraph around it.
    fn open_block_if_none(&mut self) {
        if self.out.is_empty() {
            self.out.push_block(BlockKind::Paragraph);
        }
    }

    /// The format of the next words: their block's, then a link's or
    /// code's on top, then bold and italic.
    fn format(&self) -> TextFormat {
        let mut format: TextFormat = match self.base {
            Base::Plain => TextFormat::PLAIN,
            Base::Heading(index) => self.formats.headings[index].clone(),
            Base::Quote => self.formats.quote.clone(),
            Base::Code => self.formats.code.clone(),
        };
        let span_color = |is_in_link: bool| self.spans.iter().rev().find(|span| span.color.is_some() && span.is_in_link == is_in_link).and_then(|span| span.color);
        if let Some(color) = span_color(false) {
            format.color = Some(color);
        }
        if self.links > 0 {
            match &self.run_link {
                Some(run) => {
                    overlay(&mut format, run);
                    format.tap = run.tap;
                }
                None => {
                    overlay(&mut format, &self.formats.link);
                    format.tap = self.link.map(Tap::Link);
                }
            }
            if let Some(color) = span_color(true) {
                format.color = Some(color);
            }
        }
        format.is_bold |= self.strong > 0 || self.is_table_head;
        format.is_italic |= self.emphasis > 0;
        format.is_struck_through |= self.strikes > 0;
        format
    }
}

/// The words and the address of the link that `info` ends with, the line that
/// opens a block of code, after its marks: `diff [48 more lines](all.diff)`. An
/// address with a space is in `<>`, as in any link.
///
/// Returns `None` when it ends with no link: `rust`, `rust ignore`.
fn fence_link(info: &str) -> Option<(&str, &str)> {
    let (_, link) = info.split_once('[')?;
    let (words, address) = link.trim_end().strip_suffix(')')?.split_once("](")?;
    let address: &str = address.strip_prefix('<').and_then(|address| address.strip_suffix('>')).unwrap_or(address);
    (!words.trim().is_empty() && !address.is_empty()).then_some((words, address))
}

/// The color a `<span>`'s `style` says, from what follows `<span` in its
/// tag: ` style="color: red">`. The style's other words are passed over.
///
/// Returns `None` when it has no `style`, or one with no color that reads
/// (`css_color`).
fn span_color(words: &str) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
    let at: usize = words.to_ascii_lowercase().find("style")?;
    let value: &str = words[at + "style".len()..].trim_start().strip_prefix('=')?.trim_start();
    let quote: char = value.chars().next().filter(|first| matches!(first, '"' | '\''))?;
    let (style, _) = value[1..].split_once(quote)?;
    // The last one counts, as in CSS.
    style.split(';').rev().find_map(|word| word.split_once(':').filter(|(name, _)| name.trim().eq_ignore_ascii_case("color")).and_then(|(_, color)| css_color(color)))
}

/// The file name at the end of `address`, with no `?` or `#` part:
/// `cat.png` of `https://example.com/pets/cat.png?size=2`.
///
/// Needed for a picture written with no words: its file name shows while
/// it loads, and a copy takes it.
fn file_name(address: &str) -> &str {
    let path: &str = address.split(['?', '#']).next().unwrap_or(address);
    path.rsplit(['/', '\\']).find(|part| !part.is_empty()).unwrap_or(path)
}

/// Where `text` sits in `source`, when it is a piece of it.
///
/// Needed to tell a text's own letters from letters made for it in one
/// step: `pulldown-cmark` hands out a text's own letters as a piece of
/// the source (code's letters inside its backticks too), and letters it
/// made (an entity's `&`, a line end read as a space) as a string of
/// their own, which is never inside the source.
fn place_in(source: &str, text: &str) -> Option<usize> {
    let offset: usize = (text.as_ptr() as usize).wrapping_sub(source.as_ptr() as usize);
    (offset <= source.len() && text.len() <= source.len() - offset).then_some(offset)
}

/// Puts `over`'s own words on `format`: each field `over` has, and its
/// bold, italic, underline and line through added. A format that names a style takes
/// that style whole (`TextFormat::of_style`).
fn overlay(format: &mut TextFormat, over: &TextFormat) {
    if over.style.is_some() {
        *format = over.clone();
        return;
    }
    if over.font.is_some() {
        format.font = over.font.clone();
    }
    format.font_size = over.font_size.or(format.font_size);
    format.color = over.color.or(format.color);
    format.background = over.background.or(format.background);
    format.is_bold |= over.is_bold;
    format.is_italic |= over.is_italic;
    format.is_underlined |= over.is_underlined;
    format.is_struck_through |= over.is_struck_through;
}
