//! Colors for the words of a code file a Document shows as text, and of a
//! Markdown block of code tagged with its language: what each word of a line
//! is (`CodeWord`), read by a small scanner of the language (`Syntax`), and
//! the look of each (`CodeColors`).
//!
//! Needed so code reads as code, in a file shown as text, in the docs'
//! examples and in a reply of an AI: its keywords, its names, its strings
//! and its comments apart at a glance.
//!
//! The scanners of `.gogo` and of a change are here, beside the parser whose
//! keywords the first one reads; every other language is a table of
//! `gogo_edit::languages`.
//!
//! Colors only paint: a colored line takes the room the plain one takes,
//! so a file colors with no other layout.

use std::ops::Range;

use crate::page::Color_Straight_Srgb_4xU8_RGBA;
use crate::parser::KEYWORDS;
use crate::rich::TextFormat;
use gogo_edit::{Language, OtherLanguage};
pub use gogo_edit::{CodeWord, LineState};

/// The languages read here, for the blocks of them in a Markdown text as it
/// is written (`Language::words_beside`).
const READ_HERE: [OtherLanguage; 2] = [OtherLanguage { tags: &["gogo"], words: |line, state, each| gogo_words(line, state, each) }, OtherLanguage { tags: DIFF_TAGS, words: |line, _, each| diff_words(line, each) }];

/// What a Markdown block of a change is tagged.
const DIFF_TAGS: &[&str] = &["diff", "patch"];

/// The language a Document colors its plain text as
/// (`TextReader::read_code`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Syntax {
    /// No colors: the text as written.
    #[default]
    None,
    /// A `.gogo` file (`gogo_words`).
    Gogo,
    /// The lines a change adds and takes away, as `git diff` writes them
    /// (`diff_words`).
    Diff,
    /// Any other language (`gogo_edit::languages`): Rust, C#, JSON.
    Language(&'static Language),
}

impl Syntax {
    /// What typing in this language asks of the editor: its comments, its
    /// brackets.
    pub(crate) fn language(self) -> &'static Language {
        match self {
            Syntax::Gogo => &Language::GOGO,
            Syntax::None | Syntax::Diff => &Language::PLAIN,
            Syntax::Language(language) => language,
        }
    }

    /// The language a Markdown block of code tagged `tag` is colored as:
    /// `rust` and `rs`, `c#` and `cs`.
    pub fn of_tag(tag: &str) -> Syntax {
        match tag {
            "gogo" => Syntax::Gogo,
            _ if DIFF_TAGS.contains(&tag) => Syntax::Diff,
            _ => Language::of_tag(tag).map_or(Syntax::None, Syntax::Language),
        }
    }

    /// The language the file called `name` is colored as, by its name's
    /// ending. `Syntax::None` for one gogo does not know.
    pub fn of_file(name: &str) -> Syntax {
        let is_a = |ending: &str| name.len() > ending.len() && name.is_char_boundary(name.len() - ending.len()) && name[name.len() - ending.len()..].eq_ignore_ascii_case(ending);
        if is_a(".gogo") {
            Syntax::Gogo
        } else if is_a(".diff") || is_a(".patch") {
            Syntax::Diff
        } else {
            Language::of_file(name).map_or(Syntax::None, Syntax::Language)
        }
    }

    /// Calls `each(start, end, word)` for each colored word of `line`, in
    /// order, by byte; none for `Syntax::None`. `state`: what the line starts
    /// inside of, the default at a text's first line; left as the next line
    /// starts.
    pub fn words(self, line: &str, state: &mut LineState, each: impl FnMut(usize, usize, CodeWord)) {
        match self {
            Syntax::None => {}
            Syntax::Gogo => gogo_words(line, state, each),
            Syntax::Diff => diff_words(line, each),
            Syntax::Language(language) => language.words_beside(line, state, &READ_HERE, each),
        }
    }
}

/// A color that a line of code says (`ColorsInLine`).
#[derive(Clone, Debug, PartialEq)]
pub struct ColorInLine {
    /// The bytes of the line that say it, its opacity with them: `alpha(black, 0.5)`.
    /// A bar of the color lies under them.
    pub bytes: Range<usize>,
    pub color: Color_Straight_Srgb_4xU8_RGBA,
    /// Those of the letters that show in the color, where it reads well:
    /// `black`. Empty for a name that stands for a color (`$accent`): it looks
    /// as every name does.
    pub tinted: Range<usize>,
}

/// Tells the colors that lines of code say, which a Document shows
/// (`Runtime::show_colors`): `written::ColorNames` those of a `.gogo` file.
///
/// Needed apart from the Document: what says a color, and what a name stands
/// for, is each language's own (`#5B8CFF`, `$accent`, CSS's `rebeccapurple`).
pub trait ColorsInLine: std::fmt::Debug + Send + Sync {
    /// Calls `each` with each color of `line`, in their order.
    ///
    /// WARNING: asked for every line that comes into view, and twice: it must
    /// find the same in the same line.
    fn colors_in(&self, line: &str, each: &mut dyn FnMut(ColorInLine));
}

/// The look of each kind of word of code, by its place in `CodeWord`.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeColors {
    pub formats: [TextFormat; CodeWord::COUNT],
}

impl CodeColors {
    /// gogo's colors for code shown in text of `color`: Godot's script
    /// editor's, its dark theme's for light text and its light theme's for
    /// dark text, each kind of word in the color Godot gives its nearest
    /// kind (a kind in an engine type's, a property in a member's, a `$name`
    /// in an annotation's), as gogo's Godot plugin colored it. A change's
    /// lines are green and red.
    ///
    /// Needed from the text's own color, so code reads on a light page
    /// and a dark one with no words written.
    pub fn new(color: Color_Straight_Srgb_4xU8_RGBA) -> CodeColors {
        let is_dark_page: bool = CodeColors::is_light(color);
        // Keyword, Kind, Name, Property, Value, Reference, Style, Quoted,
        // Number, Comment, Symbol, Added, Removed; red, green, blue, alpha.
        let rgba: [u32; CodeWord::COUNT] = if is_dark_page {
            [0xFF7085FF, 0x8FFFDBFF, 0x57B3FFFF, 0xBCE0FFFF, 0xFF8CCCFF, 0xFFB373FF, 0xC7FFEDFF, 0xFFEDA1FF, 0xA1FFE0FF, 0xFFFFFF80, 0xABC9FFFF, 0x7EE787FF, 0xFF7B72FF]
        } else {
            [0xE62282FF, 0x1C8C66FF, 0x0039E6FF, 0x0066ADFF, 0xBD1FCCFF, 0xBF5900FF, 0x2E7366FF, 0x996B00FF, 0x008C47FF, 0x14141480, 0x00009CFF, 0x1A7F37FF, 0xCF222EFF]
        };
        CodeColors { formats: rgba.map(|rgba| TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA(rgba.to_be_bytes())), ..TextFormat::PLAIN }) }
    }

    /// Whether text of `color` is light, and so the page behind it dark.
    pub(crate) fn is_light(color: Color_Straight_Srgb_4xU8_RGBA) -> bool {
        let [red, green, blue, _]: [u8; 4] = color.0;
        u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114 > 128_000
    }

    /// The look of `word`.
    pub fn of(&self, word: CodeWord) -> &TextFormat {
        &self.formats[word as usize]
    }
}

/// Calls `each(start, end, word)` for `line`, a line of a change as `git
/// diff` writes it: the whole line is one word. A line with neither mark
/// stands in both texts and has no color.
///
/// Needed so a change reads at a glance wherever Markdown shows one: the
/// edits in a chat.
///
/// Gotcha: `+++ b/boss.rs` and `--- a/boss.rs` name the files, and are
/// dimmed with the lines that start with `@@`. A taken line of text that
/// starts with `-- ` reads as such a name too.
pub fn diff_words(line: &str, mut each: impl FnMut(usize, usize, CodeWord)) {
    let is_a_name = |mark: &str| line.strip_prefix(mark).is_some_and(|rest| rest.is_empty() || rest.starts_with(' '));
    let word: CodeWord = match line.as_bytes().first() {
        Some(b'+') if !is_a_name("+++") => CodeWord::Added,
        Some(b'-') if !is_a_name("---") => CodeWord::Removed,
        Some(b'+' | b'-' | b'@') => CodeWord::Comment,
        _ => return,
    };
    each(0, line.len(), word);
}

/// Whether `byte` goes on a word: a letter, a digit, `_`.
fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Calls `each(start, end, word)` for each colored word of `line`, a line
/// of a `.gogo` file, in order, by byte. `state` is the count of quotes
/// that close a string of three or more quotes (`"""`) still open at the
/// line's start, 0 for none, and is left as the line's end leaves it.
///
/// Needed by `read_code` and by a Markdown block of gogo code, a line at
/// a time: a file's first screen colors with no look at the rest.
///
/// Gotcha: it reads a line by the part each word plays, not as the
/// language's own reader does: a word is a `Property` when an `=` follows
/// it, else a `Keyword` when it is one of the parser's keywords, a `Value`
/// after an `=`, a `Kind` when it begins its line (or follows `{`), and a
/// `Name` anywhere else.
pub fn gogo_words(line: &str, state: &mut LineState, mut each: impl FnMut(usize, usize, CodeWord)) {
    let bytes: &[u8] = line.as_bytes();
    let mut at: usize = 0;
    // A string of three or more quotes from a line before.
    if state.0 > 0 {
        let Some(end) = close_of_quotes(bytes, 0, usize::from(state.0)) else {
            each(0, bytes.len(), CodeWord::Quoted);
            return;
        };
        *state = LineState::default();
        each(0, end, CodeWord::Quoted);
        at = end;
    }
    // At a line's start, or after `{`: the next word starts a line.
    let mut is_line_start: bool = at == 0;
    // Right after an `=`: the next word is a value.
    let mut is_after_equals: bool = false;
    while at < bytes.len() {
        let byte: u8 = bytes[at];
        let next: u8 = bytes.get(at + 1).copied().unwrap_or(0);
        let was_after_equals: bool = std::mem::take(&mut is_after_equals);
        match byte {
            b' ' | b'\t' | b'\r' => {
                is_after_equals = was_after_equals;
                at += 1;
                continue;
            }
            b'/' if next == b'/' => {
                each(at, bytes.len(), CodeWord::Comment);
                return;
            }
            b'"' => {
                let count: usize = bytes[at..].iter().take_while(|byte| **byte == b'"').count();
                let start: usize = if at >= 4 && &bytes[at - 4..at] == b"rich" { at - 4 } else { at };
                let end: usize = if count >= 3 {
                    match close_of_quotes(bytes, at + count, count) {
                        Some(end) => end,
                        None => {
                            *state = LineState(count.min(usize::from(u16::MAX)) as u16);
                            bytes.len()
                        }
                    }
                } else {
                    end_of_string(bytes, at + 1)
                };
                each(start, end, CodeWord::Quoted);
                at = end;
                // A translation key after it: `"Copy"/copyText`.
                if bytes.get(at) == Some(&b'/') && bytes.get(at + 1).is_some_and(|byte| is_word_byte(*byte)) {
                    let end: usize = at + 1 + bytes[at + 1..].iter().take_while(|byte| is_word_byte(**byte)).count();
                    each(at, end, CodeWord::Reference);
                    at = end;
                }
            }
            b'#' if next.is_ascii_hexdigit() => {
                let end: usize = at + 1 + bytes[at + 1..].iter().take_while(|byte| byte.is_ascii_hexdigit()).count();
                each(at, end, CodeWord::Number);
                at = end;
            }
            b'$' if is_word_byte(next) => {
                let end: usize = at + 1 + bytes[at + 1..].iter().take_while(|byte| is_word_byte(**byte) || **byte == b'.').count();
                each(at, end, CodeWord::Reference);
                at = end;
            }
            b'.' if is_word_byte(next) && !next.is_ascii_digit() => {
                each(at, at + 1, CodeWord::Symbol);
                let end: usize = at + 1 + bytes[at + 1..].iter().take_while(|byte| is_word_byte(**byte)).count();
                each(at + 1, end, CodeWord::Style);
                at = end;
            }
            b'0'..=b'9' | b'-' if byte != b'-' || next.is_ascii_digit() => {
                let end: usize = end_of_number(bytes, at + 1);
                each(at, end, CodeWord::Number);
                // Its unit, dimmed: `200ms`, `5%`.
                let unit: usize = end + bytes[end..].iter().take_while(|byte| byte.is_ascii_alphabetic()).count();
                let unit: usize = if bytes.get(unit) == Some(&b'%') { unit + 1 } else { unit };
                if unit > end {
                    each(end, unit, CodeWord::Comment);
                }
                at = unit;
            }
            _ if is_word_byte(byte) => {
                let end: usize = at + bytes[at..].iter().take_while(|byte| is_word_byte(**byte) || **byte == b'.' || **byte == b':').count();
                let word: &str = &line[at..end];
                // A rich text's word: its quotes take it in.
                if word == "rich" && bytes.get(end) == Some(&b'"') {
                    at = end;
                    continue;
                }
                let equals: usize = end + bytes[end..].iter().take_while(|byte| matches!(byte, b' ' | b'\t')).count();
                let kind: CodeWord = if bytes.get(equals) == Some(&b'=') && bytes.get(equals + 1) != Some(&b'=') {
                    CodeWord::Property
                } else if KEYWORDS.contains(&word) || (is_line_start && word == "View") {
                    CodeWord::Keyword
                } else if word.len() > 1 && word.starts_with('x') && word[1..].bytes().all(|byte| byte.is_ascii_digit()) {
                    // A size with no width: `x110`.
                    CodeWord::Number
                } else if was_after_equals {
                    CodeWord::Value
                } else if is_line_start {
                    CodeWord::Kind
                } else {
                    CodeWord::Name
                };
                each(at, end, kind);
                at = end;
            }
            _ if byte.is_ascii_punctuation() => {
                each(at, at + 1, CodeWord::Symbol);
                is_after_equals = byte == b'=';
                at += 1;
                if byte == b'{' {
                    is_line_start = true;
                    continue;
                }
            }
            _ => at += 1,
        }
        is_line_start = false;
    }
}

/// The byte after a number whose second byte is at `from`: its digits,
/// a point between digits, and a size's `x` (`48x48`, `220x`).
fn end_of_number(bytes: &[u8], mut from: usize) -> usize {
    while let Some(byte) = bytes.get(from) {
        let next: Option<u8> = bytes.get(from + 1).copied();
        let goes_on: bool = match byte {
            b'0'..=b'9' => true,
            b'.' => next.is_some_and(|next| next.is_ascii_digit()),
            b'x' => !next.is_some_and(|next| next.is_ascii_alphabetic() || next == b'_'),
            _ => false,
        };
        if !goes_on {
            break;
        }
        from += 1;
    }
    from
}

/// The byte after the quote that closes a string whose letters start at
/// `from`, past its escapes (`\"`); the line's end when none closes it.
fn end_of_string(bytes: &[u8], mut from: usize) -> usize {
    while from < bytes.len() {
        match bytes[from] {
            b'\\' => from += 2,
            b'"' => return from + 1,
            _ => from += 1,
        }
    }
    bytes.len()
}

/// The byte after `count` quotes in a row at or after `from`: the end of
/// a string of three or more quotes. `None` when the line has none.
fn close_of_quotes(bytes: &[u8], from: usize, count: usize) -> Option<usize> {
    let mut at: usize = from;
    while at + count <= bytes.len() {
        if bytes[at..at + count].iter().all(|byte| *byte == b'"') {
            return Some(at + count);
        }
        at += 1;
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of `lines`, each with what it is, a line after another.
    fn words_of(lines: &[&str]) -> Vec<(String, CodeWord)> {
        let mut state: LineState = LineState::default();
        let mut out: Vec<(String, CodeWord)> = Vec::new();
        for line in lines {
            gogo_words(line, &mut state, |start, end, word| out.push((line[start..end].to_string(), word)));
        }
        out
    }

    /// Red when a Markdown text as it is written shows a block of gogo or of
    /// a change with no colors, a long string in one ends at its line, or the
    /// block's colors go on after it.
    #[test]
    fn a_markdown_texts_blocks_of_gogo_have_their_words() {
        let lines: [&str; 10] = ["```gogo", "View a {", "    Label b text=\"\"\"one", "two\"\"\"", "```", "a View", "~~~diff", "+new", "~~~", "# View"];
        let mut state: LineState = LineState::default();
        let mut out: Vec<(String, CodeWord)> = Vec::new();
        for line in lines {
            Syntax::of_file("notes.md").words(line, &mut state, |start, end, word| out.push((line[start..end].to_string(), word)));
        }
        let inside: Vec<(String, CodeWord)> = words_of(&lines[1..4]);
        assert_eq!(out[1..=inside.len()], inside);
        let after: Vec<(&str, CodeWord)> = out[1 + inside.len()..].iter().map(|(word, is)| (word.as_str(), *is)).collect();
        assert_eq!(after, [("```", CodeWord::Symbol), ("~~~diff", CodeWord::Symbol), ("+new", CodeWord::Added), ("~~~", CodeWord::Symbol), ("# View", CodeWord::Keyword)]);
    }

    /// A `.gogo` file's words come out as what they are, by the part they
    /// play: keywords anywhere, kinds that begin a line, names,
    /// properties before their `=`, values after it, references, styles
    /// after their `.`, quoted words with their key, numbers with their
    /// units, colors, sizes, comments and the marks between. A string of
    /// three quotes runs on over its lines.
    ///
    /// Red when a word is read as another kind, a comment's `//` inside
    /// quotes starts a comment, or a long string ends at its line.
    #[test]
    fn a_gogo_lines_words_are_what_they_are() {
        use CodeWord::*;
        let words = words_of(&[
            "View menu {",
            "    // The tools.",
            "    Button copy .Tool, text=\"Copy // all\"/copyText, width=48x48, background=#2C2F38, halign=center",
            "    when hovered copy.opacity = 0.5",
            "    EffectTile btnColorize label=$item.title, on:tapped=Tapped, is_on=true, delay=200ms, height=x110",
            "    repeat rows by $item.id { Label text=\"a\" }",
            "        Label notes text=rich\"\"\"",
            "            A line // not a comment",
            "        \"\"\", padding=-4",
        ]);
        let expected: Vec<(&str, CodeWord)> = vec![
            ("View", Keyword),
            ("menu", Name),
            ("{", Symbol),
            ("// The tools.", Comment),
            ("Button", Kind),
            ("copy", Name),
            (".", Symbol),
            ("Tool", Style),
            (",", Symbol),
            ("text", Property),
            ("=", Symbol),
            ("\"Copy // all\"", Quoted),
            ("/copyText", Reference),
            (",", Symbol),
            ("width", Property),
            ("=", Symbol),
            ("48x48", Number),
            (",", Symbol),
            ("background", Property),
            ("=", Symbol),
            ("#2C2F38", Number),
            (",", Symbol),
            ("halign", Property),
            ("=", Symbol),
            ("center", Value),
            ("when", Keyword),
            ("hovered", Keyword),
            ("copy.opacity", Property),
            ("=", Symbol),
            ("0.5", Number),
            ("EffectTile", Kind),
            ("btnColorize", Name),
            ("label", Property),
            ("=", Symbol),
            ("$item.title", Reference),
            (",", Symbol),
            ("on:tapped", Property),
            ("=", Symbol),
            ("Tapped", Value),
            (",", Symbol),
            ("is_on", Property),
            ("=", Symbol),
            ("true", Keyword),
            (",", Symbol),
            ("delay", Property),
            ("=", Symbol),
            ("200", Number),
            ("ms", Comment),
            (",", Symbol),
            ("height", Property),
            ("=", Symbol),
            ("x110", Number),
            ("repeat", Keyword),
            ("rows", Name),
            ("by", Keyword),
            ("$item.id", Reference),
            ("{", Symbol),
            ("Label", Kind),
            ("text", Property),
            ("=", Symbol),
            ("\"a\"", Quoted),
            ("}", Symbol),
            ("Label", Kind),
            ("notes", Name),
            ("text", Property),
            ("=", Symbol),
            ("rich\"\"\"", Quoted),
            ("            A line // not a comment", Quoted),
            ("        \"\"\"", Quoted),
            (",", Symbol),
            ("padding", Property),
            ("=", Symbol),
            ("-4", Number),
        ];
        assert_eq!(words, expected.into_iter().map(|(text, word)| (text.to_string(), word)).collect::<Vec<_>>());
    }

    /// The words of a `page_transition` are keywords where they start a
    /// line or follow `each`, and a property where a node writes them.
    ///
    /// Red when `page_item=true` on a node is colored as a keyword.
    #[test]
    fn a_page_transitions_words_are_keywords_and_a_nodes_are_properties() {
        use CodeWord::*;
        let words = words_of(&["page_transition slide {", "    forward_enter { each page_item { opacity to=1 } }", "Label title page_item=true, page_transition=slide"]);
        let kind_of = |word: &str, nth: usize| words.iter().filter(|(own, _)| own == word).nth(nth).map(|(_, kind)| *kind);
        assert_eq!((kind_of("page_transition", 0), kind_of("forward_enter", 0), kind_of("each", 0), kind_of("page_item", 0)), (Some(Keyword), Some(Keyword), Some(Keyword), Some(Keyword)));
        assert_eq!((kind_of("page_item", 1), kind_of("page_transition", 1)), (Some(Property), Some(Property)));
    }

    /// The colors are Godot's script editor's: its dark theme's for light
    /// text, its light theme's for dark text.
    ///
    /// Red when a kind of word wears another color than Godot gives it.
    #[test]
    fn code_wears_godots_colors() {
        let color_of = |text: u32, word: CodeWord| CodeColors::new(Color_Straight_Srgb_4xU8_RGBA::opaque(text)).of(word).color.map(|color| color.0);
        // Godot's keyword_color (1, 0.44, 0.52); comment_color white at
        // half.
        assert_eq!(color_of(0xE0E0E0, CodeWord::Keyword), Some([0xFF, 0x70, 0x85, 0xFF]));
        assert_eq!(color_of(0xE0E0E0, CodeWord::Comment), Some([0xFF, 0xFF, 0xFF, 0x80]));
        // Its light theme's keyword_color (0.9, 0.135, 0.51).
        assert_eq!(color_of(0x202020, CodeWord::Keyword), Some([0xE6, 0x22, 0x82, 0xFF]));
    }
}
