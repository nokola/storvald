//! What a programming language asks of an editor: how it writes a comment,
//! which marks come in pairs, and what its words are, for their colors. The
//! languages themselves are in `languages`.

use crate::colors::{CodeWord, end_of_lifetime};
use crate::languages::ALL;
use crate::letters;
use std::ops::Range;

/// Two marks that belong together: typing `open` puts `close` after the
/// caret.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pair {
    pub open: &'static str,
    pub close: &'static str,
    /// Not inside a string or a comment: a quote typed there is a letter of
    /// it.
    pub is_code_only: bool,
}

impl Pair {
    pub const fn new(open: &'static str, close: &'static str) -> Pair {
        Pair { open, close, is_code_only: false }
    }

    pub const fn in_code(open: &'static str, close: &'static str) -> Pair {
        Pair { open, close, is_code_only: true }
    }
}

/// A string of a language: what starts it and what ends it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Quote {
    pub open: &'static str,
    pub close: &'static str,
    /// The mark that takes the next letter's meaning away (`\`), if any.
    pub escape: Option<char>,
    /// With no `close` on its line it goes on in the next one; any other ends
    /// with its line, so a quote left open colors that line alone.
    pub is_many_lines: bool,
}

impl Quote {
    /// A string between two of `mark`, with `\` before a letter that does not
    /// end it, on one line.
    pub const fn new(mark: &'static str) -> Quote {
        Quote { open: mark, close: mark, escape: Some('\\'), is_many_lines: false }
    }

    /// The same, over as many lines as it takes.
    pub const fn many_lines(self) -> Quote {
        Quote { is_many_lines: true, ..self }
    }
}

/// How the words of a language are told apart for their colors.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Scan {
    /// No word has a color.
    None,
    /// Code: words, strings, numbers, comments, as the language's table says.
    Code,
    /// YAML: a key is what stands before a `: `.
    Yaml,
    /// A sheet of styles: selectors, and properties with their values.
    Styles,
    /// A page of HTML or XML, with the script and the styles in it.
    Page,
    /// Markdown as it is written, each block of code in its own language.
    Markdown,
}

/// How a language writes what it says about the code that follows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Annotation {
    None,
    /// `@export`.
    At,
    /// `#[derive(Debug)]`.
    Attribute,
    /// `[Serializable]` at a line's start; in TOML, a table's name.
    Brackets,
}

/// The rules of one language: a table, so a new one is a few lines
/// (`languages`).
pub struct Language {
    /// As a person writes it: "Rust".
    pub name: &'static str,
    /// What its files' names end in, with no point: `rs`.
    pub endings: &'static [&'static str],
    /// Files of it whose names have another ending or none, in small letters.
    pub names: &'static [&'static str],
    /// What a Markdown block of it is tagged, besides its `endings`.
    pub tags: &'static [&'static str],
    /// What starts a comment that goes to the line's end; the first one is
    /// what Ctrl+/ puts.
    pub line_comments: &'static [&'static str],
    /// What starts and what ends a comment of many lines.
    pub block_comment: Option<(&'static str, &'static str)>,
    /// Every string; a longer `open` before a shorter one it starts with.
    pub quotes: &'static [Quote],
    /// The marks that close by themselves when the first one is typed.
    pub closing_pairs: &'static [Pair],
    /// The marks that go around a selection when the first one is typed.
    pub surrounding_pairs: &'static [Pair],
    /// Letters besides an opening bracket that make the next line deeper
    /// when a line ends with one: Python's `:`.
    pub deeper_after: &'static str,

    /// How its words are told apart.
    pub scan: Scan,
    /// Its own words and what each is, in the order of their letters.
    pub words: &'static [(&'static str, CodeWord)],
    /// `words` are in small letters, and their capitals mean nothing.
    pub is_any_case: bool,
    /// Letters besides a letter, a digit and `_` that are part of a word: `$`
    /// in JavaScript, `-` in PowerShell.
    pub word_marks: &'static str,
    /// What is called, what is a type, a constant or a member has a color too.
    pub colors_names: bool,
    /// The mark between a key and its value: `:` in JSON.
    pub key_mark: Option<u8>,
    /// A key stands anywhere, and not only at a line's start.
    pub is_key_anywhere: bool,
    /// Letters that belong to the quote right after them: `f"…"`.
    pub quote_prefixes: &'static str,
    /// `r#"…"#`, with as many `#` as it takes.
    pub has_raw_strings: bool,
    /// `'a` is a name, and not a letter in quotes.
    pub has_lifetimes: bool,
    /// A comment of many lines holds others.
    pub nests_comments: bool,
    /// `line_comments` start one after a space alone: `a#b` is a word.
    pub is_comment_after_space: bool,
    pub annotation: Annotation,
    /// `#include` at a line's start is the language's own.
    pub has_hash_lines: bool,
    /// `$name` stands for a value.
    pub has_dollar_names: bool,
    /// Such a name goes on over `/`: `$Ship/Engine`.
    pub has_paths: bool,
    /// `--release`, `-Path`.
    pub has_dash_words: bool,
    /// A line's first word is a command, and so is the first after a `|`.
    pub has_commands: bool,
    /// `<<EOF` starts a text under its line, up to a line of that word.
    pub has_here_text: bool,
}

/// One language is one table, known by its name.
impl PartialEq for Language {
    fn eq(&self, other: &Language) -> bool {
        self.name == other.name
    }
}

impl Eq for Language {}

impl std::fmt::Debug for Language {
    fn fmt(&self, out: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        out.write_str(self.name)
    }
}

/// The brackets every language matches.
pub(crate) const BRACKETS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];

impl Language {
    /// Text of no language: nothing closes by itself, no word has a color.
    pub const PLAIN: Language = Language {
        name: "Plain text",
        endings: &[],
        names: &[],
        tags: &[],
        line_comments: &[],
        block_comment: None,
        quotes: &[],
        closing_pairs: &[],
        surrounding_pairs: &[],
        deeper_after: "",
        scan: Scan::None,
        words: &[],
        is_any_case: false,
        word_marks: "",
        colors_names: false,
        key_mark: None,
        is_key_anywhere: false,
        quote_prefixes: "",
        has_raw_strings: false,
        has_lifetimes: false,
        nests_comments: false,
        is_comment_after_space: false,
        annotation: Annotation::None,
        has_hash_lines: false,
        has_dollar_names: false,
        has_paths: false,
        has_dash_words: false,
        has_commands: false,
        has_here_text: false,
    };

    /// A `.gogo` file, the language of this repository's pages. Its colors
    /// come from gogo itself (`gogo_ui::syntax`), which knows its words.
    pub const GOGO: Language = Language {
        name: "gogo",
        line_comments: &["//"],
        quotes: &[Quote { open: "\"\"\"", close: "\"\"\"", escape: None, is_many_lines: true }, Quote::new("\"")],
        closing_pairs: &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")"), Pair::in_code("\"", "\"")],
        surrounding_pairs: &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")"), Pair::new("\"", "\"")],
        ..Language::PLAIN
    };

    /// The language of a file called `name`, with no notice of capitals.
    /// `None`: none that is known here.
    pub fn of_file(name: &str) -> Option<&'static Language> {
        let name: String = name.to_lowercase();
        let ending: &str = name.rsplit_once('.').map_or("", |(_, ending)| ending);
        ALL.iter().find(|language| language.names.contains(&name.as_str())).or_else(|| ALL.iter().find(|language| language.endings.contains(&ending))).copied()
    }

    /// The language a Markdown block of code tagged `tag` is in: its name in
    /// small letters, or what its files end in.
    pub fn of_tag(tag: &str) -> Option<&'static Language> {
        ALL.iter().find(|language| language.has_tag(tag)).copied()
    }

    pub(crate) fn has_tag(&self, tag: &str) -> bool {
        self.tags.iter().chain(self.endings).any(|known| known.eq_ignore_ascii_case(tag))
    }
}

/// What a place in a line is part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Inside {
    Code,
    String,
    Comment,
}

impl Language {
    /// What the end of `before`, a line up to a place in it, is inside of, and
    /// where that string or comment starts. Reads that line alone: a string or
    /// a comment that started on a line above is not known.
    #[cfg(test)]
    fn last_piece(&self, before: &str) -> (Inside, usize) {
        let mut from: usize = 0;
        while let Some(piece) = self.next_piece(before, from) {
            if piece.is_open {
                return (piece.is, piece.start);
            }
            from = piece.end;
        }
        (Inside::Code, before.len())
    }

    /// The first string or comment of `line` from byte `from` on, which is in
    /// code. `None`: code to the end.
    fn next_piece(&self, line: &str, from: usize) -> Option<Piece> {
        let mut at: usize = from;
        while at < line.len() {
            let rest: &str = &line[at..];
            if let Some(mark) = self.line_comments.iter().find(|mark| rest.starts_with(**mark)) {
                return Some(Piece { is: Inside::Comment, start: at, inner: at + mark.len(), end: line.len(), is_open: true });
            }
            if let Some((open, close)) = self.block_comment.filter(|(open, _)| rest.starts_with(open)) {
                let inner: usize = at + open.len();
                let end: Option<usize> = line[inner..].find(close).map(|end| inner + end + close.len());
                return Some(Piece { is: Inside::Comment, start: at, inner, end: end.unwrap_or(line.len()), is_open: end.is_none() });
            }
            if self.has_lifetimes && rest.starts_with('\'') && let Some(end) = end_of_lifetime(line, at) {
                at = end;
                continue;
            }
            let Some(quote) = self.quotes.iter().find(|quote| rest.starts_with(quote.open)) else {
                at += rest.chars().next().map_or(0, char::len_utf8);
                continue;
            };
            let inner: usize = at + quote.open.len();
            let mut end: usize = inner;
            while let Some(letter) = line[end..].chars().next() {
                if Some(letter) == quote.escape {
                    end += line[end..].chars().take(2).map(char::len_utf8).sum::<usize>();
                } else if line[end..].starts_with(quote.close) {
                    return Some(Piece { is: Inside::String, start: at, inner, end: end + quote.close.len(), is_open: false });
                } else {
                    end += letter.len_utf8();
                }
            }
            return Some(Piece { is: Inside::String, start: at, inner, end: line.len(), is_open: true });
        }
        None
    }
}

/// A string or a comment in a line.
struct Piece {
    is: Inside,
    start: usize,
    /// After its opening mark.
    inner: usize,
    /// After its closing mark; the line's end when it has none there.
    end: usize,
    /// It has no closing mark in the line.
    is_open: bool,
}

/// Says what places of a text are part of, asked for in the order of the
/// text: a line is read once, however many places of it are asked for.
///
/// Needed because a file written on one line has thousands of brackets in it,
/// and as many carets: each would read the line up to it.
pub(crate) struct LineScan<'t> {
    text: &'t str,
    language: &'t Language,
    /// The line the last place was in. `None` before the first.
    line: Option<Range<usize>>,
    /// The string or comment of that line at the last place or after it.
    piece: Option<Piece>,
}

impl<'t> LineScan<'t> {
    pub(crate) fn new(text: &'t str, language: &'t Language) -> LineScan<'t> {
        LineScan { text, language, line: None, piece: None }
    }

    /// The line of `at`, without its line end: `at` is at the last place asked
    /// for or after it.
    pub(crate) fn line(&mut self, at: usize) -> Range<usize> {
        match &self.line {
            Some(line) if at <= line.end => line.clone(),
            _ => {
                let line: Range<usize> = letters::line_start(self.text, at)..letters::line_end(self.text, at);
                self.piece = self.language.next_piece(&self.text[line.clone()], 0);
                self.line = Some(line.clone());
                line
            }
        }
    }

    /// The code of its line before `at`, without the comment at its end;
    /// nothing when `at` is in a string or in a comment of many lines. `at` is
    /// at the last place asked for or after it.
    pub(crate) fn code_before(&mut self, at: usize) -> &'t str {
        let inside: Inside = self.inside(at);
        let line: Range<usize> = self.line(at);
        let before: &'t str = &self.text[line.start..at];
        match (inside, &self.piece) {
            (Inside::Code, _) => before,
            (Inside::Comment, Some(piece)) if self.language.line_comments.iter().any(|mark| before[piece.start..].starts_with(mark)) => &before[..piece.start],
            _ => "",
        }
    }

    /// What `at` is inside of: a place at the last one or after it.
    pub(crate) fn inside(&mut self, at: usize) -> Inside {
        let line: Range<usize> = self.line(at);
        let at: usize = at - line.start;
        while let Some(piece) = self.piece.take_if(|piece| !piece.is_open && piece.end <= at) {
            self.piece = self.language.next_piece(&self.text[line.clone()], piece.end);
        }
        match &self.piece {
            Some(piece) if at >= piece.inner => piece.is,
            _ => Inside::Code,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANGUAGE: Language = Language { line_comments: &["//"], block_comment: Some(("/*", "*/")), quotes: &[Quote::new("\"")], ..Language::PLAIN };

    #[test]
    fn the_end_of_a_line_is_in_code_a_string_or_a_comment() {
        let inside = |before: &str| LANGUAGE.last_piece(before).0;
        assert_eq!(inside("let a = "), Inside::Code);
        assert_eq!(inside("let a = \"b"), Inside::String);
        assert_eq!(inside("let a = \"b\\\""), Inside::String);
        assert_eq!(inside("let a = \"b\\\\\""), Inside::Code);
        assert_eq!(inside("a(\"//\", "), Inside::Code);
        assert_eq!(inside("a /* \" */ b"), Inside::Code);
        assert_eq!(inside("a /* b"), Inside::Comment);
        let code_before = |before: &str| LineScan::new(before, &LANGUAGE).code_before(before.len()).to_string();
        assert_eq!(["fn a() { // \"b\"", "a(\"b", "a /* b", "a /* b */ c"].map(code_before), ["fn a() { ", "", "", "a /* b */ c"]);
        assert_eq!(crate::languages::RUST.last_piece("fn a(b: &'a str, c: char) { ").0, Inside::Code, "a lifetime is no quote");
    }

    /// Each place of a text, asked for in order, is inside of what it is when
    /// its line is read up to it alone.
    #[test]
    fn a_line_read_once_says_the_same() {
        let text: &str = "a /* \" */ \"b\\\" /*\" c // \"d\"\n\"open é\n/* x */ y /* z\nlast \"";
        let mut scan: LineScan<'_> = LineScan::new(text, &LANGUAGE);
        for (at, _) in text.char_indices() {
            let start: usize = letters::line_start(text, at);
            assert_eq!(scan.inside(at), LANGUAGE.last_piece(&text[start..at]).0, "{at} in {text:?}");
        }
    }

    #[test]
    fn a_file_is_known_by_its_name() {
        let of = |name: &str| Language::of_file(name).map(|language| language.name);
        assert_eq!([of("main.rs"), of("MAIN.RS"), of("Cargo.lock"), of(".bashrc"), of("a.test.ts"), of("App.xaml.cs")], [Some("Rust"), Some("Rust"), Some("TOML"), Some("Shell"), Some("TypeScript"), Some("C#")]);
        assert_eq!([of("LICENSE"), of("notes.txt"), of("rs"), of("a.gogo")], [None; 4]);
        let tagged = |tag: &str| Language::of_tag(tag).map(|language| language.name);
        assert_eq!([tagged("rust"), tagged("rs"), tagged("Bash"), tagged("c#"), tagged("jsonc"), tagged("xml")], [Some("Rust"), Some("Rust"), Some("Shell"), Some("C#"), Some("JSON"), Some("HTML")]);
        assert_eq!([tagged(""), tagged("text"), tagged("gogo")], [None; 3]);
    }
}
