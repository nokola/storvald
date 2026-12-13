//! Markdown read into blocks (`Blocks`): a heading, a paragraph, an item
//! of a list, a quote, a block of code and a rule, each a rich text whose
//! words are bold, italic, code or a link (docs/todo-richtext.md, RT9).
//!
//! Needed so a Markdown file and an AI's reply show as they read, not
//! with their stars. Behind the `markdown` feature, on by default: a
//! program that turns it off builds no `pulldown-cmark`.
//!
//! A table, a picture's file and raw HTML show their source as words: a
//! table and a picture are rows between the paragraphs of a view, later.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use crate::blocks::{BlockKind, Blocks};
use crate::page::Color_Straight_Srgb_4xU8_RGBA;
use crate::rich::{LinkId, Tap, TextFormat};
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
}

impl MarkdownFormats {
    /// gogo's formats for Markdown shown in text of `font_size` and
    /// `color`: headings bold and bigger by a browser's ratios (2, 1.5,
    /// 1.17, 1, 0.83 and 0.67 of the text's size), code on a tint of the
    /// text's color, a link underlined in the text's color, a quote in
    /// the text's color, dimmer.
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
    out.clear();
    let mut reader: Reader<'_> = Reader { out, formats, source, base: Base::Plain, quote_depth: 0, lists: [None; LISTS_KEPT], list_depth: 0, is_item_open: false, strong: 0, emphasis: 0, links: 0, link: None, link_count: 0, is_in_code_block: false, is_newline_owed: false, skips_to_table_end: false };
    let options: Options = Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    for (event, bytes) in Parser::new_ext(source, options).into_offset_iter() {
        reader.read(event, bytes);
    }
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

/// What the reader knows between two events of `pulldown-cmark`.
struct Reader<'a> {
    out: &'a mut Blocks,
    formats: &'a MarkdownFormats,
    source: &'a str,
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
    links: u32,
    /// The link whose words are being read: the outermost one open.
    link: Option<LinkId>,
    /// How many links were read: the next link's id.
    link_count: u32,
    is_in_code_block: bool,
    /// A block of code's last line end, held back: written before its
    /// next line, dropped at its end.
    is_newline_owed: bool,
    /// Inside a table, shown as its source: its events are skipped.
    skips_to_table_end: bool,
}

impl Reader<'_> {
    fn read(&mut self, event: Event<'_>, bytes: std::ops::Range<usize>) {
        if self.skips_to_table_end {
            if matches!(event, Event::End(TagEnd::Table)) {
                self.skips_to_table_end = false;
            }
            return;
        }
        match event {
            Event::Start(tag) => self.start(tag, bytes),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => self.words(&text),
            Event::Code(text) | Event::InlineMath(text) | Event::DisplayMath(text) => {
                let mut format: TextFormat = self.format();
                overlay(&mut format, &self.formats.code);
                self.open_block_if_none();
                self.out.push_with(&text, &format);
            }
            Event::Html(text) | Event::InlineHtml(text) => self.words(text.trim_end_matches('\n')),
            Event::FootnoteReference(name) => {
                self.words("[");
                self.words(&name);
                self.words("]");
            }
            Event::SoftBreak => self.words(" "),
            Event::HardBreak => self.words("\n"),
            Event::Rule => self.out.push_block(BlockKind::Rule),
            Event::TaskListMarker(is_done) => self.words(if is_done { "☑ " } else { "☐ " }),
        }
    }

    fn start(&mut self, tag: Tag<'_>, bytes: std::ops::Range<usize>) {
        match tag {
            Tag::Paragraph => {
                if self.is_item_open {
                    self.is_item_open = false;
                } else {
                    self.out.push_block(if self.quote_depth > 0 { BlockKind::Quote(self.quote_depth) } else { BlockKind::Paragraph });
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
                self.out.push_block(BlockKind::Heading(level as u8));
                self.base = Base::Heading(level - 1);
            }
            Tag::BlockQuote(_) => self.quote_depth = self.quote_depth.saturating_add(1),
            Tag::CodeBlock(_) => {
                self.is_item_open = false;
                self.out.push_block(BlockKind::Code);
                self.base = Base::Code;
                self.is_in_code_block = true;
                self.is_newline_owed = false;
            }
            Tag::HtmlBlock => {
                self.is_item_open = false;
                self.out.push_block(BlockKind::Paragraph);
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
                self.out.push_block(BlockKind::ListItem { depth: self.list_depth.min(usize::from(u8::MAX)) as u8, number });
                self.base = Base::Plain;
                self.is_item_open = true;
            }
            Tag::Table(_) => {
                self.is_item_open = false;
                self.out.push_block(BlockKind::Paragraph);
                self.base = Base::Plain;
                self.out.push(self.source[bytes].trim_end_matches('\n'));
                self.skips_to_table_end = true;
            }
            Tag::Emphasis => self.emphasis += 1,
            Tag::Strong => self.strong += 1,
            Tag::Link { dest_url, .. } => {
                if self.links == 0 {
                    let link: LinkId = LinkId(self.link_count);
                    self.link_count += 1;
                    self.out.set_link_url(link, &dest_url);
                    self.link = Some(link);
                }
                self.links += 1;
            }
            // A strikethrough, a picture's words and the rest show their
            // words as they are.
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::Heading(_) | TagEnd::HtmlBlock => self.base = if self.quote_depth > 0 { Base::Quote } else { Base::Plain },
            TagEnd::BlockQuote(_) => self.quote_depth = self.quote_depth.saturating_sub(1),
            TagEnd::CodeBlock => {
                self.is_in_code_block = false;
                self.is_newline_owed = false;
                self.base = Base::Plain;
            }
            TagEnd::List(_) => self.list_depth = self.list_depth.saturating_sub(1),
            TagEnd::Item => self.is_item_open = false,
            TagEnd::Emphasis => self.emphasis = self.emphasis.saturating_sub(1),
            TagEnd::Strong => self.strong = self.strong.saturating_sub(1),
            TagEnd::Link => {
                self.links = self.links.saturating_sub(1);
                if self.links == 0 {
                    self.link = None;
                }
            }
            _ => {}
        }
    }

    /// Adds `text` to the block being read, in the format its block and
    /// its marks give it.
    fn words(&mut self, text: &str) {
        self.open_block_if_none();
        let format: TextFormat = self.format();
        if self.is_in_code_block {
            if self.is_newline_owed {
                self.out.push_with("\n", &format);
            }
            self.is_newline_owed = text.ends_with('\n');
            self.out.push_with(text.strip_suffix('\n').unwrap_or(text), &format);
        } else {
            self.out.push_with(text, &format);
        }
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
        if self.links > 0 {
            overlay(&mut format, &self.formats.link);
            format.tap = self.link.map(Tap::Link);
        }
        format.is_bold |= self.strong > 0;
        format.is_italic |= self.emphasis > 0;
        format
    }
}

/// Puts `over`'s own words on `format`: each field `over` has, and its
/// bold, italic and underline added. A format that names a style takes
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
}
