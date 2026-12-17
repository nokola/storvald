//! Colors for the words of a code file a Document shows as text: what
//! each word of a line is (`CodeWord`), read by a small scanner of the
//! file's language (`Syntax`), and the look of each (`CodeColors`).
//!
//! Needed so a `.gogo` file shown as text reads as code: its kinds, its
//! properties, its values and its comments apart at a glance.
//!
//! Colors only paint: a colored line takes the room the plain one takes,
//! so a file colors with no other layout.

use crate::page::Color_Straight_Srgb_4xU8_RGBA;
use crate::parser::KEYWORDS;
use crate::rich::TextFormat;

/// The language a Document colors its plain text as
/// (`TextReader::read_code`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Syntax {
    /// No colors: the text as written.
    #[default]
    None,
    /// A `.gogo` file (`gogo_words`).
    Gogo,
}

/// What a word of code is, for its color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeWord {
    /// A word the language reads as a keyword: `View`, `when`, `style`.
    Keyword,
    /// The kind a line makes: `Button`, `Label`, a widget's name.
    Kind,
    /// A property's word before its `=`: `width=`, `on:activate=`.
    Property,
    /// A value of the file's theme: `$accent`, `$item.title`.
    Value,
    /// A style a box wears: `.ToolPick`.
    Style,
    /// Words in quotes: `"Copy"`, `rich"""…"""`.
    Quoted,
    /// A number, a size, a color written as one: `12`, `48x48`,
    /// `#2C2F38`, `true`.
    Number,
    /// A comment: `// …` to the end of its line.
    Comment,
}

impl CodeWord {
    /// How many kinds of word there are.
    pub const COUNT: usize = 8;
}

/// The look of each kind of word of code, by its place in `CodeWord`.
#[derive(Clone, Debug, PartialEq)]
pub struct CodeColors {
    pub formats: [TextFormat; CodeWord::COUNT],
}

impl CodeColors {
    /// gogo's colors for code shown in text of `color`: a dark page's set
    /// for light text, a light page's for dark text.
    ///
    /// Needed from the text's own color, so code reads on a light page
    /// and a dark one with no words written.
    pub fn new(color: Color_Straight_Srgb_4xU8_RGBA) -> CodeColors {
        let [red, green, blue, _]: [u8; 4] = color.0;
        let is_dark_page: bool = u32::from(red) * 299 + u32::from(green) * 587 + u32::from(blue) * 114 > 128_000;
        // Keyword, Kind, Property, Value, Style, Quoted, Number, Comment.
        let rgb: [u32; CodeWord::COUNT] = if is_dark_page {
            [0xC586C0, 0x4EC9B0, 0x9CDCFE, 0x4FC1FF, 0xD7BA7D, 0xCE9178, 0xB5CEA8, 0x6A9955]
        } else {
            [0xAF00DB, 0x267F99, 0x0451A5, 0x0070C1, 0x795E26, 0xA31515, 0x098658, 0x008000]
        };
        CodeColors { formats: rgb.map(|rgb| TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(rgb)), ..TextFormat::PLAIN }) }
    }

    /// The look of `word`.
    pub fn of(&self, word: CodeWord) -> &TextFormat {
        &self.formats[word as usize]
    }
}

/// Whether `byte` goes on a word: a letter, a digit, `_`.
fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Calls `each(start, end, word)` for each colored word of `line`, a line
/// of a `.gogo` file, in order, by byte. `quotes` is the count of quotes
/// that close a string of three or more quotes (`"""`) still open at the
/// line's start, 0 for none, and is left as the line's end leaves it.
///
/// Needed by `read_code`, a line at a time: a file's first screen colors
/// with no look at the rest.
///
/// Gotcha: it reads a line as the language's own reader does in the
/// common case, not in every case: a word is a `Property` when an `=`
/// follows it, a `Kind` when it begins its line with a capital, and a
/// `Keyword` when it is one of the parser's keywords and begins its line
/// (or follows `{`), or is `by`.
pub fn gogo_words(line: &str, quotes: &mut u8, mut each: impl FnMut(usize, usize, CodeWord)) {
    let bytes: &[u8] = line.as_bytes();
    let mut at: usize = 0;
    // A string of three or more quotes from a line before.
    if *quotes > 0 {
        let Some(end) = close_of_quotes(bytes, 0, *quotes) else {
            each(0, bytes.len(), CodeWord::Quoted);
            return;
        };
        *quotes = 0;
        each(0, end, CodeWord::Quoted);
        at = end;
    }
    // At a line's start, or after `{`: the next word starts a line.
    let mut is_line_start: bool = at == 0;
    while at < bytes.len() {
        let byte: u8 = bytes[at];
        let next: u8 = bytes.get(at + 1).copied().unwrap_or(0);
        match byte {
            b' ' | b'\t' | b'\r' => at += 1,
            b'/' if next == b'/' => {
                each(at, bytes.len(), CodeWord::Comment);
                return;
            }
            b'{' => {
                is_line_start = true;
                at += 1;
            }
            b'"' => {
                let count: usize = bytes[at..].iter().take_while(|byte| **byte == b'"').count();
                let start: usize = if at >= 4 && &bytes[at - 4..at] == b"rich" { at - 4 } else { at };
                let end: usize = if count >= 3 {
                    match close_of_quotes(bytes, at + count, count as u8) {
                        Some(end) => end,
                        None => {
                            *quotes = count.min(u8::MAX as usize) as u8;
                            bytes.len()
                        }
                    }
                } else {
                    end_of_string(bytes, at + 1)
                };
                // A translation key after it: `"Copy"/copyText`.
                let end: usize = if bytes.get(end) == Some(&b'/') { end + 1 + bytes[end + 1..].iter().take_while(|byte| is_word_byte(**byte)).count() } else { end };
                each(start, end, CodeWord::Quoted);
                is_line_start = false;
                at = end;
            }
            b'#' if next.is_ascii_hexdigit() => {
                let end: usize = at + 1 + bytes[at + 1..].iter().take_while(|byte| byte.is_ascii_hexdigit()).count();
                each(at, end, CodeWord::Number);
                is_line_start = false;
                at = end;
            }
            b'$' if is_word_byte(next) => {
                let end: usize = at + 1 + bytes[at + 1..].iter().take_while(|byte| is_word_byte(**byte) || **byte == b'.').count();
                each(at, end, CodeWord::Value);
                is_line_start = false;
                at = end;
            }
            b'.' if next.is_ascii_uppercase() && (at == 0 || matches!(bytes[at - 1], b' ' | b'\t' | b',')) => {
                let end: usize = at + 1 + bytes[at + 1..].iter().take_while(|byte| is_word_byte(**byte)).count();
                each(at, end, CodeWord::Style);
                is_line_start = false;
                at = end;
            }
            b'0'..=b'9' | b'-' if byte != b'-' || next.is_ascii_digit() => {
                let end: usize = at + 1 + bytes[at + 1..].iter().take_while(|byte| is_word_byte(**byte) || **byte == b'.' || **byte == b'%').count();
                each(at, end, CodeWord::Number);
                is_line_start = false;
                at = end;
            }
            _ if is_word_byte(byte) => {
                let end: usize = at + bytes[at..].iter().take_while(|byte| is_word_byte(**byte) || **byte == b'.' || **byte == b':').count();
                let word: &str = &line[at..end];
                let equals: usize = end + bytes[end..].iter().take_while(|byte| matches!(byte, b' ' | b'\t')).count();
                let kind: Option<CodeWord> = if bytes.get(equals) == Some(&b'=') && bytes.get(equals + 1) != Some(&b'=') {
                    Some(CodeWord::Property)
                } else if matches!(word, "true" | "false") {
                    Some(CodeWord::Number)
                } else if word == "by" || (is_line_start && KEYWORDS.contains(&word)) || (is_line_start && word == "View") {
                    Some(CodeWord::Keyword)
                } else if is_line_start && byte.is_ascii_uppercase() {
                    Some(CodeWord::Kind)
                } else {
                    None
                };
                if let Some(kind) = kind {
                    each(at, end, kind);
                }
                is_line_start = false;
                at = end;
            }
            _ => {
                is_line_start = false;
                at += 1;
            }
        }
    }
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
fn close_of_quotes(bytes: &[u8], from: usize, count: u8) -> Option<usize> {
    let count: usize = usize::from(count);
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
        let mut quotes: u8 = 0;
        let mut out: Vec<(String, CodeWord)> = Vec::new();
        for line in lines {
            gogo_words(line, &mut quotes, |start, end, word| out.push((line[start..end].to_string(), word)));
        }
        out
    }

    /// A `.gogo` file's words come out as what they are: keywords and
    /// kinds that begin a line, properties before their `=`, values,
    /// styles, quoted words with their key, numbers, colors, sizes and
    /// comments. A string of three quotes runs on over its lines.
    ///
    /// Red when a word is read as another kind, a comment's `//` inside
    /// quotes starts a comment, or a long string ends at its line.
    #[test]
    fn a_gogo_lines_words_are_what_they_are() {
        use CodeWord::*;
        let words = words_of(&[
            "View menu {",
            "    // The tools.",
            "    Button copy .Tool, text=\"Copy // all\"/copyText, width=48x48, background=#2C2F38",
            "    when hovered copy.opacity = 0.5",
            "    EffectTile btnColorize label=$item.title, on:tapped=btnColorize, is_on=true",
            "    repeat rows by $item.id {",
            "        Label notes text=rich\"\"\"",
            "            A line // not a comment",
            "        \"\"\", padding=-4",
        ]);
        let expected: Vec<(&str, CodeWord)> = vec![
            ("View", Keyword),
            ("// The tools.", Comment),
            ("Button", Kind),
            (".Tool", Style),
            ("text", Property),
            ("\"Copy // all\"/copyText", Quoted),
            ("width", Property),
            ("48x48", Number),
            ("background", Property),
            ("#2C2F38", Number),
            ("when", Keyword),
            ("copy.opacity", Property),
            ("0.5", Number),
            ("EffectTile", Kind),
            ("label", Property),
            ("$item.title", Value),
            ("on:tapped", Property),
            ("is_on", Property),
            ("true", Number),
            ("repeat", Keyword),
            ("by", Keyword),
            ("$item.id", Value),
            ("Label", Kind),
            ("text", Property),
            ("rich\"\"\"", Quoted),
            ("            A line // not a comment", Quoted),
            ("        \"\"\"", Quoted),
            ("padding", Property),
            ("-4", Number),
        ];
        assert_eq!(words, expected.into_iter().map(|(text, word)| (text.to_string(), word)).collect::<Vec<_>>());
    }
}
