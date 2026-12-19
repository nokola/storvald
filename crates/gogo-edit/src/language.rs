//! What a programming language asks of an editor: how it writes a comment,
//! which marks come in pairs.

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
}

/// The rules of one language.
#[derive(Debug)]
pub struct Language {
    /// As a person writes it: "Rust".
    pub name: &'static str,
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
}

/// The brackets every language matches.
pub(crate) const BRACKETS: [(char, char); 3] = [('(', ')'), ('[', ']'), ('{', '}')];

impl Language {
    /// Text of no language: nothing closes by itself.
    pub const PLAIN: Language = Language { name: "Plain text", line_comments: &[], block_comment: None, quotes: &[], closing_pairs: &[], surrounding_pairs: &[], deeper_after: "" };

    /// A `.gogo` file, the language of this repository's pages.
    pub const GOGO: Language = Language {
        name: "gogo",
        line_comments: &["//"],
        block_comment: None,
        quotes: &[Quote { open: "\"\"\"", close: "\"\"\"", escape: None }, Quote { open: "\"", close: "\"", escape: Some('\\') }],
        closing_pairs: &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")"), Pair::in_code("\"", "\"")],
        surrounding_pairs: &[Pair::new("{", "}"), Pair::new("[", "]"), Pair::new("(", ")"), Pair::new("\"", "\"")],
        deeper_after: "",
    };
}

/// What a place in a line is part of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Inside {
    Code,
    String,
    Comment,
}

impl Language {
    /// What the end of `before`, a line up to a place in it, is inside of.
    /// Reads that line alone: a string or a comment that started on a line
    /// above is not known.
    pub(crate) fn inside(&self, before: &str) -> Inside {
        self.last_piece(before).0
    }

    /// `before`, a line up to a place in it, without the comment at its end;
    /// nothing when the place is in a string or in a comment of many lines.
    pub(crate) fn code_of<'b>(&self, before: &'b str) -> &'b str {
        match self.last_piece(before) {
            (Inside::Code, _) => before,
            (Inside::Comment, start) if self.line_comments.iter().any(|mark| before[start..].starts_with(mark)) => &before[..start],
            _ => "",
        }
    }

    /// What the end of `before` is inside of, and where that string or
    /// comment starts.
    fn last_piece(&self, before: &str) -> (Inside, usize) {
        let mut at: usize = 0;
        'code: while at < before.len() {
            let rest: &str = &before[at..];
            if self.line_comments.iter().any(|mark| rest.starts_with(mark)) {
                return (Inside::Comment, at);
            }
            if let Some((open, close)) = self.block_comment.filter(|(open, _)| rest.starts_with(open)) {
                match rest[open.len()..].find(close) {
                    Some(end) => at += open.len() + end + close.len(),
                    None => return (Inside::Comment, at),
                }
                continue;
            }
            let letter: usize = rest.chars().next().map_or(0, char::len_utf8);
            let Some(quote) = self.quotes.iter().find(|quote| rest.starts_with(quote.open)) else {
                at += letter;
                continue;
            };
            let mut end: usize = at + quote.open.len();
            while let Some(letter) = before[end..].chars().next() {
                if Some(letter) == quote.escape {
                    end += before[end..].chars().take(2).map(char::len_utf8).sum::<usize>();
                } else if before[end..].starts_with(quote.close) {
                    at = end + quote.close.len();
                    continue 'code;
                } else {
                    end += letter.len_utf8();
                }
            }
            return (Inside::String, at);
        }
        (Inside::Code, at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LANGUAGE: Language = Language { line_comments: &["//"], block_comment: Some(("/*", "*/")), quotes: &[Quote { open: "\"", close: "\"", escape: Some('\\') }], ..Language::PLAIN };

    #[test]
    fn the_end_of_a_line_is_in_code_a_string_or_a_comment() {
        let inside = |before: &str| LANGUAGE.inside(before);
        assert_eq!(inside("let a = "), Inside::Code);
        assert_eq!(inside("let a = \"b"), Inside::String);
        assert_eq!(inside("let a = \"b\\\""), Inside::String);
        assert_eq!(inside("let a = \"b\\\\\""), Inside::Code);
        assert_eq!(inside("a(\"//\", "), Inside::Code);
        assert_eq!(inside("a /* \" */ b"), Inside::Code);
        assert_eq!(inside("a /* b"), Inside::Comment);
        assert_eq!(LANGUAGE.code_of("fn a() { // \"b\""), "fn a() { ");
    }
}
