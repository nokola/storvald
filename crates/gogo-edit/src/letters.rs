//! Letters, lines, words and columns of a text: where the next one starts.
//!
//! Every function takes the whole text and a byte of it, and looks at the
//! letters around that byte alone, so a text of megabytes costs no more than
//! a short one.

use std::ops::Range;
use crate::changes::SourceByte;
use unicode_segmentation::GraphemeCursor;

/// The end of the letter that starts at `at`. Letters that belong together
/// (an emoji of many parts, a letter and its accent, the two of a Windows
/// line end) are one letter here.
pub(crate) fn next_letter(text: &str, at: usize) -> usize {
    let bytes: &[u8] = text.as_bytes();
    match (bytes.get(at), bytes.get(at + 1)) {
        (None, _) => at,
        // Two plain letters in a row never belong together, but a Windows
        // line end.
        (Some(a), None) if a.is_ascii() => at + 1,
        (Some(a), Some(b)) if a.is_ascii() && b.is_ascii() && *a != b'\r' => at + 1,
        _ => GraphemeCursor::new(at, text.len(), true).next_boundary(text, 0).ok().flatten().unwrap_or(text.len()),
    }
}

/// The letters of `text`, one after the other, as a caret goes over them.
pub fn letters(text: &str) -> impl Iterator<Item = &str> {
    let mut at: usize = 0;
    std::iter::from_fn(move || {
        let start: usize = at;
        (start < text.len()).then(|| {
            at = next_letter(text, start);
            &text[start..at]
        })
    })
}

/// The start of the letter that ends at `at` (`next_letter`).
pub(crate) fn letter_before(text: &str, at: usize) -> usize {
    let bytes: &[u8] = text.as_bytes();
    match at {
        0 => 0,
        1 => 0,
        _ if bytes[at - 1].is_ascii() && bytes[at - 2].is_ascii() && bytes[at - 2] != b'\r' => at - 1,
        _ => GraphemeCursor::new(at, text.len(), true).prev_boundary(text, 0).ok().flatten().unwrap_or(0),
    }
}

/// The nearest place at or before `at` where a caret can stand in `text`:
/// its end at most, never inside a letter. An emoji of many parts is one
/// letter, and so is a letter with its accent.
///
/// Needed by whoever finds a place by its looks, under a press: the engine
/// that drew the text tells of each part of an emoji.
pub fn letter_start(text: &str, at: SourceByte) -> SourceByte {
    SourceByte(snap(text, at.0))
}

/// `letter_start`, by byte.
pub(crate) fn snap(text: &str, at: usize) -> usize {
    if at >= text.len() {
        return text.len();
    }
    let mut at: usize = at;
    while !text.is_char_boundary(at) {
        at -= 1;
    }
    let bytes: &[u8] = text.as_bytes();
    if at == 0 || (bytes[at].is_ascii() && bytes[at - 1].is_ascii() && !(bytes[at] == b'\n' && bytes[at - 1] == b'\r')) {
        return at;
    }
    let mut cursor = GraphemeCursor::new(at, text.len(), true);
    match cursor.is_boundary(text, 0) {
        Ok(false) => cursor.prev_boundary(text, 0).ok().flatten().unwrap_or(0),
        _ => at,
    }
}

/// Where Backspace at `at` deletes from.
///
/// An emoji goes whole, as it was put in by one press. Of a letter with
/// marks typed after it (Thai, Tamil, a typed accent) the last mark goes
/// alone, so a wrong mark is typed again without its letter.
pub(crate) fn backspace_from(text: &str, at: usize) -> usize {
    let start: usize = letter_before(text, at);
    let letter: &str = &text[start..at];
    if letter == "\r\n" || is_emoji(letter) {
        return start;
    }
    letter.char_indices().next_back().map_or(start, |(last, _)| start + last)
}

/// Whether `letter`, all that `next_letter` takes as one, is an emoji: a
/// picture, a flag, a key with its box.
fn is_emoji(letter: &str) -> bool {
    let first: char = letter.chars().next().unwrap_or(' ');
    matches!(first, '\u{1F000}'..='\u{1FBFF}' | '\u{2190}'..='\u{2BFF}' | '\u{3030}' | '\u{303D}' | '\u{3297}' | '\u{3299}')
        // A letter with the mark that asks for its picture, or the key's
        // box.
        || letter.chars().skip(1).any(|c| matches!(c, '\u{FE0F}' | '\u{20E3}'))
}

/// Where the line of `at` starts.
pub(crate) fn line_start(text: &str, at: usize) -> usize {
    text[..at].rfind('\n').map_or(0, |found| found + 1)
}

/// Where the line of `at` ends, before its line end.
pub(crate) fn line_end(text: &str, at: usize) -> usize {
    match text[at..].find('\n') {
        Some(found) => {
            let end: usize = at + found;
            if end > at && text.as_bytes()[end - 1] == b'\r' { end - 1 } else { end }
        }
        None => text.len(),
    }
}

/// Whether a line starts at `at`: `line_start` without a look for it.
pub(crate) fn is_line_start(text: &str, at: usize) -> bool {
    at == 0 || text.as_bytes()[at - 1] == b'\n'
}

/// Whether a line ends at `at`, before its line end (`line_end`).
pub(crate) fn is_line_end(text: &str, at: usize) -> bool {
    let after: &[u8] = &text.as_bytes()[at..];
    after.is_empty() || after.starts_with(b"\n") || after.starts_with(b"\r\n")
}

/// Where the line after the one of `at` starts; `None` in the last line.
pub(crate) fn next_line(text: &str, at: usize) -> Option<usize> {
    text[at..].find('\n').map(|found| at + found + 1)
}

/// Where the line before the one of `at` starts; `None` in the first line.
pub(crate) fn line_before(text: &str, at: usize) -> Option<usize> {
    let start: usize = line_start(text, at);
    (start > 0).then(|| line_start(text, start - 1))
}

/// The starts of the lines that `range` touches, and one that only its end
/// touches left out: a selection down to the start of a line does not take
/// that line.
pub(crate) fn lines_of(text: &str, range: &Range<usize>) -> Vec<usize> {
    let mut starts: Vec<usize> = vec![line_start(text, range.start)];
    let mut at: usize = range.start;
    while let Some(next) = next_line(text, at).filter(|next| *next < range.end) {
        starts.push(next);
        at = next;
    }
    starts
}

/// Where the spaces and tabs that start the line `start` end: the line's
/// end, when it has nothing else.
pub(crate) fn indent_end(text: &str, start: usize) -> usize {
    start + text.as_bytes()[start..].iter().take_while(|byte| matches!(byte, b' ' | b'\t')).count()
}

/// Whether the line `start` holds nothing but spaces and tabs.
pub(crate) fn is_blank_line(text: &str, start: usize) -> bool {
    indent_end(text, start) == line_end(text, start)
}

/// The line end most lines of `text` have: Windows' or everyone else's.
pub(crate) fn line_break_of(text: &str) -> &'static str {
    let (mut windows, mut plain) = (0usize, 0usize);
    let mut at: usize = 0;
    // The first lines say it: a file seldom mixes the two, and one that
    // does has no right answer.
    while let Some(found) = text[at..].find('\n') {
        if at + found > 0 && text.as_bytes()[at + found - 1] == b'\r' { windows += 1 } else { plain += 1 }
        at += found + 1;
        if windows + plain == 100 {
            break;
        }
    }
    if windows > plain { "\r\n" } else { "\n" }
}

/// `new` with every line end written as `line_break`.
pub(crate) fn with_line_breaks<'t>(new: &'t str, line_break: &str) -> std::borrow::Cow<'t, str> {
    let is_same: bool = if line_break == "\n" { !new.contains('\r') } else { !new.contains(['\r', '\n']) };
    if is_same {
        return std::borrow::Cow::Borrowed(new);
    }
    let mut out: String = String::with_capacity(new.len());
    let mut letters = new.chars().peekable();
    while let Some(c) = letters.next() {
        match c {
            '\r' => {
                letters.next_if_eq(&'\n');
                out.push_str(line_break);
            }
            '\n' => out.push_str(line_break),
            c => out.push(c),
        }
    }
    std::borrow::Cow::Owned(out)
}

/// How many columns `letter` takes when every letter has one width: a
/// Chinese, Japanese or Korean letter and an emoji take two.
fn columns_of(letter: &str) -> usize {
    let first: char = letter.chars().next().unwrap_or(' ');
    let is_wide: bool = matches!(first, '\u{1100}'..='\u{115F}' | '\u{2E80}'..='\u{D7A3}' | '\u{F900}'..='\u{FAFF}' | '\u{FE30}'..='\u{FE6F}' | '\u{FF00}'..='\u{FF60}' | '\u{FFE0}'..='\u{FFE6}' | '\u{20000}'..='\u{3FFFD}');
    if is_wide || is_emoji(letter) { 2 } else { 1 }
}

/// The column of `at` in the line that starts at `start`, from 0, a tab
/// going to the next whole `tab_width`.
pub(crate) fn column_at(text: &str, start: usize, at: usize, tab_width: usize) -> usize {
    let mut column: usize = 0;
    let mut letter: usize = start;
    while letter < at {
        let next: usize = next_letter(text, letter);
        column = column_after(&text[letter..next], column, tab_width);
        letter = next;
    }
    column
}

/// The column after `letter`, which starts at `column`.
pub(crate) fn column_after(letter: &str, column: usize, tab_width: usize) -> usize {
    if letter == "\t" { (column / tab_width + 1) * tab_width } else { column + columns_of(letter) }
}

/// The place in the line that starts at `start` nearest to `column`; the
/// line's end, when it is shorter.
pub(crate) fn place_at_column(text: &str, start: usize, column: usize, tab_width: usize) -> usize {
    let end: usize = line_end(text, start);
    let mut here: usize = 0;
    let mut at: usize = start;
    while at < end {
        let next: usize = next_letter(text, at);
        let after: usize = column_after(&text[at..next], here, tab_width);
        if after >= column {
            return if after - column < column - here.min(column) { next } else { at };
        }
        here = after;
        at = next;
    }
    end
}

/// What a letter is to a word.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LetterKind {
    Space,
    /// A bracket, a dot, a sign.
    Mark,
    Word,
}

/// The marks that end a word, VS Code's list.
const MARKS: &str = "`~!@#$%^&*()-=+[{]}\\|;:'\",.<>/?";

pub(crate) fn kind_of(letter: char) -> LetterKind {
    match letter {
        ' ' | '\t' | '\r' | '\n' => LetterKind::Space,
        c if c.is_ascii() && MARKS.contains(c) => LetterKind::Mark,
        _ => LetterKind::Word,
    }
}

/// Letters of one kind in a row, on one line: a word, or marks.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Word {
    pub range: Range<usize>,
    pub kind: LetterKind,
}

/// The word on the line of `at` that ends at `at`, or the last one before it.
/// Its range reaches past `at` when `at` is inside it.
pub(crate) fn word_before(text: &str, at: usize) -> Option<Word> {
    let letters: &str = text[..at].trim_end_matches([' ', '\t', '\r']);
    let last: char = letters.chars().next_back().filter(|last| *last != '\n')?;
    Some(run_around(text, letters.len() - last.len_utf8(), kind_of(last)))
}

/// The word on the line of `at` that starts at `at`, or the first one after
/// it. Its range starts before `at` when `at` is inside it.
pub(crate) fn word_after(text: &str, at: usize) -> Option<Word> {
    let first: usize = indent_end(text, at);
    if is_line_end(text, first) {
        return None;
    }
    Some(run_around(text, first, kind_of(text[first..].chars().next()?)))
}

/// The word that holds the letter at `at`, all of it of `kind`.
fn run_around(text: &str, at: usize, kind: LetterKind) -> Word {
    let start: usize = text[..at].char_indices().rev().take_while(|(_, c)| kind_of(*c) == kind).last().map_or(at, |(first, _)| first);
    let end: usize = text[at..].char_indices().find(|(_, c)| kind_of(*c) != kind).map_or(text.len(), |(after, _)| at + after);
    Word { range: start..end, kind }
}

/// The word of `text` that a double click at `at` selects, as `TextEdit::press`
/// does: for a text that is shown with no editor of its own.
pub fn word_around(text: &str, at: SourceByte) -> Range<SourceByte> {
    let word: Range<usize> = word_at(text, snap(text, at.0));
    SourceByte(word.start)..SourceByte(word.end)
}

/// The word a double click at `at` selects: the letters of a word, the marks
/// or the spaces in a row there. At a word's end the word is meant, not what
/// follows it.
pub(crate) fn word_at(text: &str, at: usize) -> Range<usize> {
    let (start, end) = (line_start(text, at), line_end(text, at));
    let before: Option<LetterKind> = text[start..at].chars().next_back().map(kind_of);
    let after: Option<LetterKind> = text[at..end].chars().next().map(kind_of);
    match (before, after) {
        (None, None) => at..at,
        (Some(LetterKind::Word), after) if after != Some(LetterKind::Word) => run_around(text, at - text[..at].chars().next_back().map_or(0, char::len_utf8), LetterKind::Word).range,
        (_, Some(LetterKind::Space)) | (Some(LetterKind::Space), None) => {
            let from: usize = start + text[start..at].trim_end_matches([' ', '\t']).len();
            let to: usize = end - text[at..end].trim_start_matches([' ', '\t']).len();
            from..to
        }
        (_, Some(kind)) => run_around(text, at, kind).range,
        // Past the marks that end a line.
        (Some(_), None) => at..at,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_emoji_is_one_letter() {
        let text = "a👨‍👩🏽‍👧‍👦b🇧🇬e\u{301}";
        let mut at = 0;
        let mut letters = Vec::new();
        while at < text.len() {
            let next = next_letter(text, at);
            letters.push(&text[at..next]);
            assert_eq!(letter_before(text, next), at);
            at = next;
        }
        assert_eq!(letters, ["a", "👨‍👩🏽‍👧‍👦", "b", "🇧🇬", "e\u{301}"]);
        // Backspace takes the family whole, the accent alone.
        assert_eq!(backspace_from(text, 1 + letters[1].len()), 1);
        assert_eq!(&text[backspace_from(text, text.len())..], "\u{301}");
    }

    #[test]
    fn a_windows_line_end_is_one_letter() {
        let text = "a\r\nb";
        assert_eq!(next_letter(text, 1), 3);
        assert_eq!(letter_before(text, 3), 1);
        assert_eq!(snap(text, 2), 1);
        assert_eq!((line_end(text, 0), next_line(text, 0)), (1, Some(3)));
        assert_eq!([0, 1, 3, 4].map(|at| (is_line_start(text, at), is_line_end(text, at))), [(true, false), (false, true), (true, false), (false, true)]);
        assert_eq!(word_after(text, 1), None, "the line ends there");
        assert_eq!(line_break_of(text), "\r\n");
        assert_eq!(with_line_breaks("x\ny\r\nz", "\r\n"), "x\r\ny\r\nz");
    }

    #[test]
    fn a_tab_goes_to_the_next_stop() {
        let text = "\ta\t中b";
        assert_eq!(column_at(text, 0, 1, 4), 4);
        assert_eq!(column_at(text, 0, 3, 4), 8);
        assert_eq!(column_at(text, 0, 6, 4), 10);
        assert_eq!(place_at_column(text, 0, 1, 4), 0);
        assert_eq!(place_at_column(text, 0, 3, 4), 1);
        assert_eq!(place_at_column(text, 0, 99, 4), text.len());
    }

    #[test]
    fn a_double_click_takes_the_word_marks_or_spaces() {
        let text = "let x  = foo(a);";
        let word = |at: usize| &text[word_at(text, at)];
        assert_eq!(word(0), "let");
        assert_eq!(word(3), "let");
        assert_eq!(word(6), "  ");
        assert_eq!(word(7), "=");
        assert_eq!(word(12), "foo");
        assert_eq!(word(14), "a");
        assert_eq!(word(15), ");");
        // Past the marks that end a line there is nothing.
        assert_eq!(word(16), "");
    }
}
