//! Markdown read into blocks (`gogo_ui::markdown::read_markdown`), and
//! blocks written as one rich text a Label shows (`Blocks::write_rich`).
#![cfg(feature = "markdown")]

use gogo_ui::markdown::{MarkdownFormats, markdown_words, read_markdown};
use gogo_ui::rich::{FormatId, LinkId, RichText, Tap, TextFormat};
use gogo_ui::syntax::CodeWord;
use gogo_ui::{BlockKind, Blocks, Color_Straight_Srgb_4xU8_RGBA, Epx, TextAlign};

fn ink() -> Color_Straight_Srgb_4xU8_RGBA {
    Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020)
}

fn formats() -> MarkdownFormats {
    MarkdownFormats::new(Epx(15.0), ink())
}

/// Each block's kind, and its words with their formats, a link's with
/// its link (`Blocks::write_block`).
fn read(source: &str) -> Vec<(BlockKind, Vec<(String, TextFormat)>)> {
    let mut blocks: Blocks = Blocks::new();
    read_markdown(source, &formats(), &mut blocks);
    let mut block: RichText = RichText::new();
    (0..blocks.len())
        .map(|index| {
            blocks.write_block(index, &mut block);
            let rich = block.as_rich_str();
            (blocks.block(index).0, rich.spans().map(|(bytes, format)| (rich.text()[bytes].to_string(), rich.format(format).clone())).collect())
        })
        .collect()
}

fn words(text: &str, format: &TextFormat) -> (String, TextFormat) {
    (text.to_string(), format.clone())
}

/// A block of code tagged `gogo` shows each word in gogo's colors over
/// code's look, as a `.gogo` file shown as text does, a string of three
/// quotes too across its lines; a block tagged otherwise or with no tag
/// shows in code's look alone.
///
/// Red when a `gogo` block is one color, a word takes another kind's
/// color, a line ends a string still open, or another block is colored.
#[test]
fn a_gogo_block_of_code_is_colored_as_gogo() {
    let formats: MarkdownFormats = formats();
    let colored = |word: CodeWord| TextFormat { color: formats.code_colors.of(word).color, ..formats.code.clone() };
    let blocks = read("```gogo partial\nButton ok text=\"OK\" // a comment\nLabel l text=\"\"\"one\ntwo\"\"\"\n```\n\n```text\nButton ok\n```\n\n```\nButton ok\n```\n");
    assert_eq!(blocks.len(), 3);
    let gogo: &Vec<(String, TextFormat)> = &blocks[0].1;
    let text: String = gogo.iter().map(|(words, _)| words.as_str()).collect();
    assert_eq!(text, "Button ok text=\"OK\" // a comment\nLabel l text=\"\"\"one\ntwo\"\"\"", "the words as written");
    let format_of = |start: &str| gogo.iter().find(|(words, _)| words.starts_with(start)).map(|(_, format)| format.clone()).unwrap_or_else(|| panic!("no run starts with `{start}`: {gogo:?}"));
    assert_eq!(format_of("Button"), colored(CodeWord::Kind));
    assert_eq!(format_of("ok"), colored(CodeWord::Name));
    assert_eq!(format_of("text"), colored(CodeWord::Property));
    assert_eq!(format_of("\"OK\""), colored(CodeWord::Quoted));
    assert_eq!(format_of("// a comment"), colored(CodeWord::Comment));
    assert_eq!(format_of("two"), colored(CodeWord::Quoted), "a string of three quotes goes on over its line's end");
    assert_eq!(blocks[1].1, vec![words("Button ok", &formats.code)], "`text`: code's look alone");
    assert_eq!(blocks[2].1, vec![words("Button ok", &formats.code)], "no tag: code's look alone");
}

/// A block of code tagged with a language gogo knows shows each word in its
/// colors, a comment of many lines too, by any of the language's tags: in
/// the docs of a project, in a reply of Claude.
///
/// Red when such a block is one color, a comment ends with its line, or the
/// next block starts inside what the one before left open.
#[test]
fn a_block_of_code_is_colored_as_its_language() {
    let formats: MarkdownFormats = formats();
    let colored = |word: CodeWord| TextFormat { color: formats.code_colors.of(word).color, ..formats.code.clone() };
    let blocks = read("```rust\nfn go(at: u32) { /* one\ntwo */ }\n```\n\n```rs\n/* open\n```\n\n```json\n{ \"a\": 1 }\n```\n\n```brainfuck\nfn go\n```\n");
    let format_of = |block: usize, start: &str| blocks[block].1.iter().find(|(words, _)| words.starts_with(start)).map(|(_, format)| format.clone()).unwrap_or_else(|| panic!("no run starts with `{start}`: {:?}", blocks[block]));
    let text: String = blocks[0].1.iter().map(|(words, _)| words.as_str()).collect();
    assert_eq!(text, "fn go(at: u32) { /* one\ntwo */ }", "the words as written");
    assert_eq!([format_of(0, "fn"), format_of(0, "go"), format_of(0, "u32"), format_of(0, "two")], [CodeWord::Keyword, CodeWord::Name, CodeWord::Kind, CodeWord::Comment].map(colored));
    assert_eq!(format_of(1, "/* open"), colored(CodeWord::Comment), "by another of its tags");
    assert_eq!([format_of(2, "\"a\""), format_of(2, "1")], [CodeWord::Property, CodeWord::Number].map(colored));
    assert_eq!(blocks[3].1, vec![words("fn go", &formats.code)], "a language gogo does not know: code's look alone");
}

/// A block of code tagged `diff` shows a change: the lines it adds in one
/// color, the ones it takes away in another, the files' names and the
/// places dimmed, and the lines around them in code's look alone.
#[test]
fn a_diff_block_shows_the_lines_added_and_taken() {
    let formats: MarkdownFormats = formats();
    let blocks = read("```diff\n--- a/boss.rs\n+++ b/boss.rs\n@@ -8,3 +8,3 @@\n fn fire() {\n-    one();\n+    ring(8);\n+\n }\n```\n");
    let line = |text: &str, word: Option<CodeWord>| (text.to_string(), word.and_then(|word| formats.code_colors.of(word).color));
    let found: Vec<(String, Option<Color_Straight_Srgb_4xU8_RGBA>)> = blocks[0].1.iter().filter(|(words, _)| words != "\n").map(|(words, format)| (words.trim_matches('\n').to_string(), format.color)).collect();
    let expected = [
        line("--- a/boss.rs", Some(CodeWord::Comment)),
        line("+++ b/boss.rs", Some(CodeWord::Comment)),
        line("@@ -8,3 +8,3 @@", Some(CodeWord::Comment)),
        line(" fn fire() {", None),
        line("-    one();", Some(CodeWord::Removed)),
        line("+    ring(8);", Some(CodeWord::Added)),
        line("+", Some(CodeWord::Added)),
        line(" }", None),
    ];
    assert_eq!(found, expected);
    assert_ne!(formats.code_colors.of(CodeWord::Added).color, formats.code_colors.of(CodeWord::Removed).color);
}

/// A heading, a paragraph with bold, code and a link, a list with a
/// numbered list in it, a quote, a block of code and a rule: one block
/// each, the words in the formats their marks give.
///
/// Red when a block is lost or merged, a list's depth or number is
/// wrong, or a mark gives its words no format.
#[test]
fn markdown_reads_into_blocks_with_their_formats() {
    let f: MarkdownFormats = formats();
    let plain: TextFormat = TextFormat::PLAIN;
    let bold: TextFormat = TextFormat { is_bold: true, ..TextFormat::PLAIN };
    let source: &str = "# Notes\n\nSaved **notes.md** with `cargo`, see [the guide](https://example.com).\n\n- one\n- two\n  1. first\n  2. second\n\n> quoted *words*\n\n```\nlet a = 1;\nlet b = 2;\n```\n\n---\n";
    let blocks = read(source);
    let kinds: Vec<BlockKind> = blocks.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, vec![
        BlockKind::Heading(1),
        BlockKind::Paragraph,
        BlockKind::ListItem { depth: 1, number: None },
        BlockKind::ListItem { depth: 1, number: None },
        BlockKind::ListItem { depth: 2, number: Some(1) },
        BlockKind::ListItem { depth: 2, number: Some(2) },
        BlockKind::Quote(1),
        BlockKind::Code,
        BlockKind::Rule,
    ]);
    assert_eq!(blocks[0].1, vec![words("Notes", &f.headings[0])]);
    assert_eq!(blocks[1].1, vec![words("Saved ", &plain), words("notes.md", &bold), words(" with ", &plain), words("cargo", &f.code), words(", see ", &plain), words("the guide", &TextFormat { tap: Some(Tap::Link(LinkId(0))), ..f.link.clone() }), words(".", &plain)]);
    assert_eq!(blocks[2].1, vec![words("one", &plain)]);
    assert_eq!(blocks[5].1, vec![words("second", &plain)]);
    assert_eq!(blocks[6].1, vec![words("quoted ", &f.quote), words("words", &TextFormat { is_italic: true, ..f.quote.clone() })]);
    assert_eq!(blocks[7].1, vec![words("let a = 1;\nlet b = 2;", &f.code)]);
    assert!(blocks[8].1.is_empty(), "a rule has no words");
}

/// gogo's formats follow the text's size and color: a heading 1 twice the
/// size and bold, code on a tint of the color, a quote dimmer.
///
/// Red when a format stops following the text it is in.
#[test]
fn gogo_formats_follow_the_texts_size_and_color() {
    let f: MarkdownFormats = MarkdownFormats::new(Epx(20.0), Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF));
    assert_eq!((f.headings[0].font_size, f.headings[0].is_bold), (Some(Epx(40.0)), true));
    assert_eq!(f.headings[3].font_size, Some(Epx(20.0)));
    assert_eq!(f.code.background, Some(Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 31])));
    assert_eq!(f.quote.color, Some(Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 178])));
    assert!(f.link.is_underlined && f.link.color.is_none(), "a link in the text's own color");
}

/// A table reads a block a row, its cells' words with a tab between
/// them: its head row bold, a short row filled out with empty cells, a
/// tab inside a cell's words a space. Its columns keep their alignments
/// (`:-:` centered, `--:` at the right); a second table keeps its own.
///
/// Red when a table shows its source, a row's cells run together, a
/// cell's tab splits it in two, a tab after the table is a space, or a
/// table takes another's columns.
#[test]
fn a_table_reads_a_block_a_row_with_a_tab_between_its_cells() {
    let source: &str = "Before.\n\n| a | b | c |\n|---|:-:|--:|\n| 1 | **2** |\n| x\ty | z | w |\n\n| one |\n|--:|\n| two |\n\n```\na\tb\n```\n";
    let blocks = read(source);
    let texts: Vec<(BlockKind, String)> = blocks.iter().map(|(kind, words)| (*kind, words.iter().map(|(text, _)| text.as_str()).collect())).collect();
    let row = |is_head: bool, words: &str| (BlockKind::TableRow { is_head }, words.to_string());
    assert_eq!(texts, vec![
        (BlockKind::Paragraph, "Before.".to_string()),
        row(true, "a\tb\tc"),
        row(false, "1\t2\t"),
        row(false, "x y\tz\tw"),
        row(true, "one"),
        row(false, "two"),
        (BlockKind::Code, "a\tb".to_string()),
    ]);
    let bold: TextFormat = TextFormat { is_bold: true, ..TextFormat::PLAIN };
    assert_eq!(blocks[1].1[0], words("a", &bold), "the head row is bold");
    assert_eq!(blocks[2].1[..2], [words("1\t", &TextFormat::PLAIN), words("2", &bold)], "a tab in the words' format");
    let mut table: Blocks = Blocks::new();
    read_markdown(source, &formats(), &mut table);
    assert_eq!(table.table_columns(2), &[TextAlign::Start, TextAlign::Center, TextAlign::End]);
    assert_eq!(table.table_columns(5), &[TextAlign::End], "the second table's own column");
    assert!(table.table_columns(0).is_empty(), "a paragraph is no row");
}

/// A table first in an item of a list leaves the item's next paragraph a
/// block of its own; a table in a quote keeps the quote's look; a table
/// with a head row alone leaves the next paragraph plain.
///
/// Red when the paragraph's words join the table's last row, a quoted
/// table's words show as plain words, or the words after a head row are
/// bold.
#[test]
fn a_table_in_an_item_or_a_quote_keeps_its_place() {
    let blocks = read("- | a |\n  |---|\n  | 1 |\n\n  after\n");
    let texts: Vec<(BlockKind, String)> = blocks.iter().map(|(kind, words)| (*kind, words.iter().map(|(text, _)| text.as_str()).collect())).collect();
    assert_eq!(texts.last(), Some(&(BlockKind::Paragraph, "after".to_string())), "{texts:?}");
    assert!(texts.iter().any(|(kind, words)| *kind == (BlockKind::TableRow { is_head: false }) && words == "1"), "{texts:?}");
    let quoted = read("> | a |\n> |---|\n> | 1 |\n");
    assert_eq!(quoted[1].1, vec![words("1", &formats().quote)], "{quoted:?}");
    let head_alone = read("| a |\n|---|\n\nAfter.\n");
    assert_eq!(head_alone[1].1, vec![words("After.", &TextFormat::PLAIN)], "a head row with no row after it ends: {head_alone:?}");
}

/// A Label shows a table a line a row, its cells' words with a bar
/// between them, its rows with no empty line between them; the head row
/// bold, the bars not.
///
/// Red when a Label shows a table's tabs, an empty line between its rows,
/// or its bars bold.
#[test]
fn a_labels_table_is_a_line_a_row_with_a_bar_between_its_cells() {
    let mut blocks: Blocks = Blocks::new();
    read_markdown("Text.\n\n| a | b |\n|---|---|\n| 1 | 2 |\n| 3 | 4 |\n\nAfter.", &formats(), &mut blocks);
    let mut rich: RichText = RichText::new();
    blocks.write_rich(&mut rich);
    let shown = rich.as_rich_str();
    assert_eq!(shown.text(), "Text.\n\na  |  b\n1  |  2\n3  |  4\n\nAfter.");
    let format_of = |words: &str| shown.spans().find(|(bytes, _)| &shown.text()[bytes.clone()] == words).map(|(_, format)| shown.format(format).clone());
    assert_eq!(format_of("a"), Some(TextFormat { is_bold: true, ..TextFormat::PLAIN }));
    assert!(shown.spans().filter(|(bytes, _)| shown.text()[bytes.clone()].contains('|')).all(|(_, format)| !shown.format(format).is_bold), "the bars are not bold");
}

/// `~~words~~` draws a line through its words: their format says so, and
/// the words around them have none. A part whose own format has a line
/// through (`MarkdownFormats::link`) draws it on its words.
///
/// Red when strikethrough reads as plain words, its line reaches the
/// words after it, or a part's own line through is dropped.
#[test]
fn strikethrough_marks_its_words_with_a_line_through() {
    let struck_links: MarkdownFormats = MarkdownFormats { link: TextFormat { is_struck_through: true, ..TextFormat::PLAIN }, ..formats() };
    let mut blocks: Blocks = Blocks::new();
    read_markdown("a [gone](u) link", &struck_links, &mut blocks);
    let (_, rich) = blocks.block(0);
    let gone: Vec<bool> = rich.spans().filter(|(bytes, _)| &rich.text()[bytes.clone()] == "gone").map(|(_, format)| rich.format(format).is_struck_through).collect();
    assert_eq!(gone, vec![true], "the link's own line through");
    let blocks = read("keep ~~gone **now**~~ here");
    let struck: TextFormat = TextFormat { is_struck_through: true, ..TextFormat::PLAIN };
    assert_eq!(blocks[0].1, vec![
        words("keep ", &TextFormat::PLAIN),
        words("gone ", &struck),
        words("now", &TextFormat { is_bold: true, ..struck.clone() }),
        words(" here", &TextFormat::PLAIN),
    ]);
}

/// A reply that arrives word by word grows its last block's last run, in
/// its format; a new block starts with no words.
///
/// Red when appended words make a run of their own, or go into the block
/// before.
#[test]
fn a_reply_that_arrives_word_by_word_grows_its_last_block() {
    let bold: TextFormat = TextFormat { is_bold: true, ..TextFormat::PLAIN };
    let mut blocks: Blocks = Blocks::new();
    blocks.push_block(BlockKind::Paragraph);
    blocks.push("Saved ");
    blocks.push_with("notes", &bold);
    blocks.append(".md");
    blocks.push_block(BlockKind::Paragraph);
    blocks.append("Next");
    let (_, first) = blocks.block(0);
    assert_eq!(first.text(), "Saved notes.md");
    assert_eq!(first.runs().len(), 2);
    assert_eq!(first.format(first.runs()[1].format), &bold);
    let (_, second) = blocks.block(1);
    assert_eq!((second.text(), second.runs().len()), ("Next", 1));
    assert_eq!(second.format(second.runs()[0].format), &TextFormat::PLAIN);
}

/// Blocks written as one rich text a Label shows: an empty line between
/// blocks, a line break between items of a list, a bullet, a quote's
/// bar, a rule's dashes; each run keeps its format.
///
/// Red when a block's words or format are lost in the writing.
#[test]
fn blocks_write_one_rich_text_a_label_shows() {
    let mut blocks: Blocks = Blocks::new();
    read_markdown("# Notes\n\nText **here**.\n\n- one\n- two\n\n> quoted\n\n---\n", &formats(), &mut blocks);
    let mut rich: RichText = RichText::new();
    blocks.write_rich(&mut rich);
    let shown = rich.as_rich_str();
    assert_eq!(shown.text(), "Notes\n\nText here.\n\n• one\n• two\n\n▍ quoted\n\n———");
    let here: Vec<TextFormat> = shown.spans().filter(|(bytes, _)| &shown.text()[bytes.clone()] == "here").map(|(_, format)| shown.format(format).clone()).collect();
    assert_eq!(here, vec![TextFormat { is_bold: true, ..TextFormat::PLAIN }]);
}

/// A list with an empty line between its items, whose items are
/// paragraphs, is still one block an item, the item's paragraph in it.
///
/// Red when an item's paragraph starts a block of its own.
#[test]
fn an_item_of_a_list_with_empty_lines_is_one_block() {
    let blocks = read("- one\n\n- two\n");
    let kinds: Vec<BlockKind> = blocks.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, vec![BlockKind::ListItem { depth: 1, number: None }, BlockKind::ListItem { depth: 1, number: None }]);
    assert_eq!(blocks[0].1, vec![words("one", &TextFormat::PLAIN)]);
}

/// The words alone, as a screen reader says them.
#[test]
fn the_words_of_a_markdown_text() {
    let source: &str = "# Trip\n\nBook a **train** or [a boat](https://example.com/boat).\n\n- [ ] Tickets\n- `Map`\n\n![a photo](photo.png)\n\n| Day | Town |\n|---|---|\n| 1 | Oslo |\n\n---\n\n```rust\nfn main() {}\n```\n";
    assert_eq!(markdown_words(source), "Trip\nBook a train or a boat.\n☐ Tickets\nMap\na photo\nDay\tTown\n1\tOslo\nfn main() {}");
}

/// Each link gets an id, its place among the links from 0, and keeps its
/// address; a bold word inside a link is the same link. A block written
/// alone and the blocks written on a Label keep the links' ids and
/// addresses.
///
/// Red when a link's words press nothing, two links share an id, or
/// `write_block` or `write_rich` drops the addresses.
#[test]
fn a_markdown_link_has_an_id_and_its_address() {
    let mut blocks: Blocks = Blocks::new();
    read_markdown("Read [the **guide**](https://example.com/guide) or [why](https://example.com/why).", &formats(), &mut blocks);
    let mut block: RichText = RichText::new();
    blocks.write_block(0, &mut block);
    let rich = block.as_rich_str();
    let taps: Vec<(&str, Option<Tap>)> = rich.spans().map(|(bytes, format)| (&rich.text()[bytes], rich.format(format).tap)).collect();
    let link = |id: u32| Some(Tap::Link(LinkId(id)));
    assert_eq!(taps, vec![("Read ", None), ("the ", link(0)), ("guide", link(0)), (" or ", None), ("why", link(1)), (".", None)]);
    assert_eq!(rich.link_url(LinkId(1)), Some("https://example.com/why"));
    assert_eq!(blocks.link_url(LinkId(0)), Some("https://example.com/guide"));
    assert_eq!(blocks.link_url(LinkId(1)), Some("https://example.com/why"));
    assert_eq!(blocks.link_url(LinkId(2)), None);
    let mut out: RichText = RichText::new();
    blocks.write_rich(&mut out);
    assert_eq!(out.as_rich_str().link_url(LinkId(1)), Some("https://example.com/why"));
    // Read again: the ids start from 0 again, the old addresses are gone.
    read_markdown("[only](https://example.com/only)", &formats(), &mut blocks);
    assert_eq!(blocks.link_url(LinkId(0)), Some("https://example.com/only"));
    assert_eq!(blocks.link_url(LinkId(1)), None);
}

/// A link whose words look like the words beside it (the link's format
/// with no underline) keeps its words apart: the words before it and
/// after it are no link.
///
/// Red when plain words grow a link's run, or a link's words grow the
/// plain run before them.
#[test]
fn a_link_that_looks_plain_keeps_its_words_apart() {
    let plain_links: MarkdownFormats = MarkdownFormats { link: TextFormat::PLAIN, ..formats() };
    let mut blocks: Blocks = Blocks::new();
    read_markdown("before [link](u) after", &plain_links, &mut blocks);
    let mut block: RichText = RichText::new();
    blocks.write_block(0, &mut block);
    let rich = block.as_rich_str();
    let taps: Vec<(&str, Option<Tap>)> = rich.spans().map(|(bytes, format)| (&rich.text()[bytes], rich.format(format).tap)).collect();
    assert_eq!(taps, vec![("before ", None), ("link", Some(Tap::Link(LinkId(0)))), (" after", None)]);
}

/// A text with more links than a rich text has formats reads, a
/// paragraph a link, each link with its own id and address, and its
/// blocks keep a format for each look, not one for each link.
///
/// Red when a link's id goes into its format again: the formats grow
/// with the links, and past 65,536 the program stops.
#[test]
fn a_text_with_70000_links_reads_with_few_formats() {
    let mut source: String = String::new();
    for _ in 0..70_000 {
        source.push_str("[a](u)\n\n");
    }
    let mut blocks: Blocks = Blocks::new();
    read_markdown(&source, &formats(), &mut blocks);
    let (_, rich) = blocks.block(0);
    assert!(rich.formats().len() <= 2, "{} formats", rich.formats().len());
    assert_eq!(blocks.len(), 70_000);
    assert_eq!(blocks.link_url(LinkId(69_999)), Some("u"));
    let mut block: RichText = RichText::new();
    blocks.write_block(69_999, &mut block);
    let last: FormatId = block.as_rich_str().runs()[0].format;
    assert_eq!(block.as_rich_str().format(last).tap, Some(Tap::Link(LinkId(69_999))));
    assert_eq!(block.as_rich_str().link_url(LinkId(69_999)), Some("u"));
}

/// `<span style="color:…">` colors its words and shows no tag: in a
/// paragraph, an item, a heading and a table's cell, as a todo list writes
/// its statuses. A copy, and the blocks' letters, have the words alone.
#[test]
fn a_span_colors_its_words() {
    let colored = |hex: u32| TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(hex)), ..TextFormat::PLAIN };
    let plain: TextFormat = TextFormat::PLAIN;
    let blocks = read("- <span style='color:red'>TODO</span> Paint\n- <SPAN class=\"a\" style=\"font-size: 9px; color: #0F8;\">DONE</span> Draw");
    assert_eq!(blocks[0].1, [words("TODO", &colored(0xFF0000)), words(" Paint", &plain)]);
    assert_eq!(blocks[1].1, [words("DONE", &colored(0x00FF88)), words(" Draw", &plain)]);

    let blocks = read("| a | b |\n|---|---|\n| <span style='color:orange'>LATER</span> | **x** |");
    assert_eq!(blocks[1].1[0], words("LATER", &colored(0xFFA500)));

    // Bold words in it keep the color; the next paragraph does not, though
    // nobody ended the span.
    let blocks = read("<span style='color:gray'>a **b**\n\nc");
    assert_eq!(blocks[0].1, [words("a ", &colored(0x808080)), words("b", &TextFormat { is_bold: true, ..colored(0x808080) })]);
    assert_eq!(blocks[1].1, [words("c", &plain)]);
}

/// The innermost color counts, of a link and the spans around and in it.
#[test]
fn a_span_and_a_link_take_turns() {
    let formats: MarkdownFormats = MarkdownFormats { link: TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x2060FF)), ..TextFormat::PLAIN }, ..formats() };
    let mut blocks = Blocks::default();
    read_markdown("<span style='color:red'>a [b](x) <span style='color:lime'>c</span> d</span> [e<span style='color:red'>f</span>](y)", &formats, &mut blocks);
    let mut text = RichText::default();
    blocks.write_rich(&mut text);
    let colors: Vec<(String, Option<u32>)> = text.as_rich_str().spans().map(|(bytes, format)| (text.as_rich_str().text()[bytes].to_string(), text.as_rich_str().format(format).color.map(|color| u32::from_be_bytes(color.0) >> 8))).collect();
    let wanted = [("a ", Some(0xFF0000)), ("b", Some(0x2060FF)), (" ", Some(0xFF0000)), ("c", Some(0x00FF00)), (" d", Some(0xFF0000)), (" ", None), ("e", Some(0x2060FF)), ("f", Some(0xFF0000))];
    assert_eq!(colors, wanted.map(|(words, color)| (words.to_string(), color)));
}

/// Any other HTML shows as it is written, a span that says no color too,
/// and its end does not end the colored one around it.
#[test]
fn other_html_shows_its_source() {
    let shown = |source: &str| -> String { read(source).into_iter().flat_map(|(_, runs)| runs.into_iter().map(|(words, _)| words)).collect() };
    assert_eq!(shown("a <b>bold</b> <spanner style='color:red'>c"), "a <b>bold</b> <spanner style='color:red'>c");
    assert_eq!(shown("<span id='x'>a</span> <span style='color:rgb(1,2,3)'>b</span> </span>"), "<span id='x'>a</span> <span style='color:rgb(1,2,3)'>b</span> </span>");
    let blocks = read("<span style='color:red'>a <span>b</span> c</span>d");
    let red = TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000)), ..TextFormat::PLAIN };
    assert_eq!(blocks[0].1, [words("a <span>b</span> c", &red), words("d", &TextFormat::PLAIN)]);
}
