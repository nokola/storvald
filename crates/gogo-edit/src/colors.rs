//! What each word of a line of code is, for its color (`Language::words`):
//! a small scanner that reads a line at a time and needs to know of the
//! lines before it only what this one starts inside of (`LineState`).
//!
//! Not exact on purpose: it knows a language's words, strings and comments
//! from a table (`Language`) and not its grammar, so a line costs a
//! microsecond and a file of any kind comes with its first frame.

use crate::language::{Annotation, Language, Scan};
use crate::languages;

/// What a word of code is, for its color.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CodeWord {
    /// A word the language keeps for itself: `struct`, `pub`, gogo's `View`
    /// and `when`.
    Keyword,
    /// A type: `u32`, `String`. In gogo, what a line makes: `Button`. In a
    /// page of HTML, a tag.
    Kind,
    /// What is called or made here: `main(`. In gogo, a box's name.
    Name,
    /// What belongs to something: `at.x`, a key of JSON, gogo's `width=`.
    Property,
    /// Where the program goes on: `if`, `return`. In gogo, a word after an
    /// `=`.
    Value,
    /// A word that stands for something written elsewhere: `$accent`, an
    /// annotation (`@export`, `#[test]`), a lifetime, a link's address.
    Reference,
    /// A constant (`MAX_SIZE`), a style's name after its `.`.
    Style,
    /// Words in quotes.
    Quoted,
    /// A number, a size, a color written as one.
    Number,
    /// A comment, and in gogo a number's unit (`200ms`), dimmed alike.
    Comment,
    /// A mark between words, in gogo.
    Symbol,
    /// A line a change adds, `+` and all.
    Added,
    /// A line a change takes away, `-` and all.
    Removed,
}

impl CodeWord {
    /// How many kinds of word there are.
    pub const COUNT: usize = 13;
}

/// What a line of code starts inside of: nothing, a comment of many lines,
/// a string, a script in a page. The line before leaves it.
///
/// Needed to color a line with no look at the ones before it, and to know
/// after a change whether the next line reads as it did: when its state is
/// the same, it does, and so do all after it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LineState(pub u16);

/// In code: nothing is open.
const CODE: u16 = 0;
/// In a comment, this deep: `COMMENT + 1` to `COMMENT + 15`.
const COMMENT: u16 = 0;
const MOST_DEEP: u16 = 15;
/// In the string with this place among the language's: `QUOTE + 0` on.
const QUOTE: u16 = 16;
/// In a Rust string with this many `#`.
const RAW: u16 = 32;
/// The states of code end here.
const CODE_STATES: u16 = 48;

/// In a page: in a tag, in a comment, in the tag that starts a script or a
/// sheet of styles.
const TAG: u16 = 1;
const PAGE_COMMENT: u16 = 2;
const SCRIPT_TAG: u16 = 3;
const STYLE_TAG: u16 = 4;
/// In the script or the styles themselves, with the state of their code.
const SCRIPT: u16 = 64;
const STYLES: u16 = 128;

/// In a shell's text that ends at a line with one word (`<<EOF`): 15 bits
/// that stand for the word.
const HERE_TEXT: u16 = 1 << 15;

/// In a block of code of a Markdown text: the place of its language among
/// `languages::ALL` and the `OtherLanguage`s after them (0 for none, from 1),
/// six bits further the state of its code, then its fence.
const FENCED: u16 = 1 << 15;
const FENCE_IS_TILDES: u16 = 1 << 14;
/// The block starts further in than `FENCE_INDENT`, as one in a list does: any
/// line of its marks ends it.
const FENCE_IS_DEEP: u16 = 1 << 13;
const FENCE_LENGTH_AT: u16 = 11;
const FENCE_LANGUAGE_AT: u16 = 6;

/// Whether `byte` goes on a word: a letter of any alphabet, a digit, `_`.
fn is_word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_' || byte >= 0x80
}

/// The byte after the spaces at `at`.
fn after_spaces(bytes: &[u8], at: usize) -> usize {
    at + bytes[at..].iter().take_while(|byte| matches!(byte, b' ' | b'\t')).count()
}

/// The byte after the letters from `at` on that `goes_on` says yes for.
fn run_of(bytes: &[u8], at: usize, goes_on: impl Fn(u8) -> bool) -> usize {
    at + bytes[at..].iter().take_while(|byte| goes_on(**byte)).count()
}

/// The byte after a number that starts at `at`: its digits, `_` and `'`
/// between them, a point before a digit, its exponent's sign, its suffix.
fn end_of_number(bytes: &[u8], at: usize) -> usize {
    let is_hex: bool = bytes[at] == b'0' && matches!(bytes.get(at + 1), Some(b'x' | b'X'));
    let mut end: usize = at + 1;
    while let Some(&byte) = bytes.get(end) {
        let next: u8 = bytes.get(end + 1).copied().unwrap_or(0);
        let goes_on: bool = match byte {
            b'.' | b'\'' => next.is_ascii_digit() && bytes[end - 1] != b'.',
            b'+' | b'-' => !is_hex && matches!(bytes[end - 1], b'e' | b'E') && next.is_ascii_digit(),
            _ => byte.is_ascii_alphanumeric() || byte == b'_',
        };
        if !goes_on {
            break;
        }
        end += 1;
    }
    end
}

/// 15 bits that stand for `word`, the one that ends a shell's text.
fn mark_of(word: &[u8]) -> u16 {
    word.iter().fold(17u16, |mark, byte| mark.wrapping_mul(31).wrapping_add(u16::from(*byte))) & !HERE_TEXT
}

impl Language {
    /// Calls `each(start, end, word)` for each word of `line` that has a
    /// color, in order, by byte. `line` has no line end. `state`: what it
    /// starts inside of, the default at a text's first line; left as the next
    /// line starts.
    pub fn words(&self, line: &str, state: &mut LineState, each: impl FnMut(usize, usize, CodeWord)) {
        self.words_beside(line, state, &[], each);
    }

    /// `words` of a program that tells the words of `others` apart itself: a
    /// Markdown text's blocks of them have their colors too. The same `others`
    /// at each line of a text: `state` holds a place among them. Those after
    /// the 31st language in all have no colors.
    pub fn words_beside(&self, line: &str, state: &mut LineState, others: &[OtherLanguage], mut each: impl FnMut(usize, usize, CodeWord)) {
        match self.scan {
            Scan::Markdown => markdown_words(line, &mut state.0, others, &mut each),
            _ => self.words_in(line, 0, &mut state.0, &mut each),
        }
    }

    /// `words` of `line` from byte `from` on.
    fn words_in(&self, line: &str, from: usize, state: &mut u16, each: &mut impl FnMut(usize, usize, CodeWord)) {
        match self.scan {
            Scan::None => {}
            Scan::Code => self.code_words(line, from, line.len(), state, each),
            Scan::Yaml => self.yaml_words(line, state, each),
            Scan::Styles => self.style_words(line, from, line.len(), state, each),
            Scan::Page => page_words(line, state, each),
            Scan::Markdown => markdown_words(line, state, &[], each),
        }
    }

    /// Goes to the end of the string `quote` of `bytes`, from `at` in it.
    ///
    /// Returns the byte after it, and whether it ended.
    fn end_of_string(&self, bytes: &[u8], mut at: usize, close: &str, escape: Option<char>) -> (usize, bool) {
        let close: &[u8] = close.as_bytes();
        while at < bytes.len() {
            if escape.is_some_and(|escape| bytes[at] == escape as u8) {
                at += 2;
            } else if bytes[at..].starts_with(close) {
                return (at + close.len(), true);
            } else {
                at += 1;
            }
        }
        (bytes.len(), false)
    }

    /// The words of code, from byte `at` to `end` of `line`.
    fn code_words(&self, line: &str, mut at: usize, end: usize, state: &mut u16, each: &mut impl FnMut(usize, usize, CodeWord)) {
        let bytes: &[u8] = &line.as_bytes()[..end];
        if *state & HERE_TEXT != 0 {
            if mark_of(line.trim().as_bytes()) == *state & !HERE_TEXT {
                *state = CODE;
                each(at, bytes.len(), CodeWord::Reference);
            } else if at < bytes.len() {
                each(at, bytes.len(), CodeWord::Quoted);
            }
            return;
        }
        let (mut is_line_start, mut is_after_function): (bool, bool) = (true, false);
        // A text that starts under this line.
        let mut here_text: u16 = CODE;
        while at < bytes.len() {
            let start: usize = at;
            // Inside of something that started before.
            match *state {
                CODE => {}
                depth @ 1..=MOST_DEEP => {
                    at = self.end_of_comment(bytes, at, depth - COMMENT, state);
                    each(start, at, CodeWord::Comment);
                    continue;
                }
                raw @ RAW..CODE_STATES => {
                    at = end_of_raw_string(bytes, at, usize::from(raw - RAW), state);
                    each(start, at, CodeWord::Quoted);
                    continue;
                }
                place => {
                    let Some(quote) = self.quotes.get(usize::from(place.wrapping_sub(QUOTE))) else {
                        *state = CODE;
                        continue;
                    };
                    let (close, has_ended): (usize, bool) = self.end_of_string(bytes, at, quote.close, quote.escape);
                    (at, *state) = (close, if has_ended { CODE } else { place });
                    each(start, at, CodeWord::Quoted);
                    continue;
                }
            }
            let byte: u8 = bytes[at];
            let next: u8 = bytes.get(at + 1).copied().unwrap_or(0);
            if matches!(byte, b' ' | b'\t') {
                at += 1;
                continue;
            }
            let was_line_start: bool = std::mem::take(&mut is_line_start);
            let was_after_function: bool = std::mem::take(&mut is_after_function);
            let rest: &[u8] = &bytes[at..];
            if byte.is_ascii_punctuation() && byte != b'_' {
                if self.line_comments.iter().any(|mark| rest.starts_with(mark.as_bytes())) && (!self.is_comment_after_space || at == 0 || matches!(bytes[at - 1], b' ' | b'\t' | b';')) {
                    each(at, bytes.len(), CodeWord::Comment);
                    break;
                }
                if let Some((open, _)) = self.block_comment.filter(|(open, _)| rest.starts_with(open.as_bytes())) {
                    at = self.end_of_comment(bytes, at + open.len(), 1, state);
                    each(start, at, CodeWord::Comment);
                    continue;
                }
                if byte == b'\'' && self.has_lifetimes && let Some(end) = end_of_lifetime(line, at) {
                    each(at, end, CodeWord::Reference);
                    at = end;
                    continue;
                }
                if let Some(place) = self.quotes.iter().position(|quote| rest.starts_with(quote.open.as_bytes())) {
                    at = self.string_at(bytes, start, at, place, state, each);
                    continue;
                }
                match byte {
                    // `-Path`, `--release`.
                    b'-' if self.has_dash_words && (next.is_ascii_alphabetic() || next == b'-') && (at == 0 || matches!(bytes[at - 1], b' ' | b'\t' | b'(')) => {
                        at = run_of(bytes, at + 1, |byte| is_word_byte(byte) || byte == b'-');
                        each(start, at, CodeWord::Property);
                        continue;
                    }
                    b'$' if self.has_dollar_names && (is_word_byte(next) || matches!(next, b'{' | b'@' | b'?' | b'#')) => {
                        at = match next {
                            b'{' => bytes[at..].iter().position(|byte| *byte == b'}').map_or(bytes.len(), |close| at + close + 1),
                            _ if is_word_byte(next) => run_of(bytes, at + 1, |byte| is_word_byte(byte) || (byte == b':' && self.is_any_case) || (byte == b'/' && self.has_paths)),
                            _ => at + 2,
                        };
                        each(start, at, CodeWord::Reference);
                        continue;
                    }
                    b'@' if matches!(self.annotation, Annotation::At) && is_word_byte(next) => {
                        at = run_of(bytes, at + 1, |byte| is_word_byte(byte) || byte == b'.');
                        each(start, at, CodeWord::Reference);
                        continue;
                    }
                    b'#' if matches!(self.annotation, Annotation::Attribute) && (next == b'[' || next == b'!') => {
                        at = run_of(bytes, at + 1, |byte| is_word_byte(byte) || matches!(byte, b'[' | b'!' | b':'));
                        each(start, at, CodeWord::Reference);
                        continue;
                    }
                    b'#' if self.has_hash_lines && was_line_start => {
                        let word: usize = after_spaces(bytes, at + 1);
                        at = run_of(bytes, word, is_word_byte);
                        each(start, at, CodeWord::Keyword);
                        // `#include <stdio.h>`
                        let path: usize = after_spaces(bytes, at);
                        if &bytes[word..at] == b"include" && bytes.get(path) == Some(&b'<') {
                            at = bytes[path..].iter().position(|byte| *byte == b'>').map_or(bytes.len(), |close| path + close + 1);
                            each(path, at, CodeWord::Quoted);
                        }
                        continue;
                    }
                    // `[package]`, a table of TOML; an attribute of C#.
                    b'[' if was_line_start && matches!(self.annotation, Annotation::Brackets) => {
                        let open: usize = run_of(bytes, at, |byte| byte == b'[');
                        let is_table: bool = self.key_mark == Some(b'=');
                        let close: usize = if is_table { bytes[at..].iter().position(|byte| *byte == b']').map_or(bytes.len(), |close| at + close) } else { run_of(bytes, open, |byte| is_word_byte(byte) || matches!(byte, b'.' | b':')) };
                        if close > open {
                            each(open, close, if is_table { CodeWord::Kind } else { CodeWord::Reference });
                        }
                        at = close.max(open);
                        continue;
                    }
                    b'.' if is_word_byte(next) && !next.is_ascii_digit() && self.colors_names => {
                        let end: usize = run_of(bytes, at + 1, |byte| self.is_in_word(byte));
                        // A call says more than where it lies.
                        each(at + 1, end, if bytes.get(end) == Some(&b'(') { CodeWord::Name } else { CodeWord::Property });
                        at = end;
                        continue;
                    }
                    b'<' if self.has_here_text && next == b'<' && bytes.get(at + 2) != Some(&b'<') => {
                        let word: usize = run_of(bytes, at + 2, |byte| matches!(byte, b'-' | b' ' | b'"' | b'\'' | b'\\'));
                        let end: usize = run_of(bytes, word, is_word_byte);
                        if end > word {
                            here_text = HERE_TEXT | mark_of(&bytes[word..end]);
                            each(word, end, CodeWord::Reference);
                        }
                        // The quote after the word is the word's own.
                        at = end.max(at + 2) + usize::from(end > word && matches!(bytes.get(end), Some(b'"' | b'\'')));
                        continue;
                    }
                    _ if !(self.word_marks.as_bytes().contains(&byte) && is_word_byte(next)) => {
                        // `a | b`, `(b)`: a command starts here too.
                        is_line_start = self.has_commands && matches!(byte, b'|' | b';' | b'&' | b'(' | b'{');
                        at += 1;
                        continue;
                    }
                    _ => {}
                }
            }
            if byte.is_ascii_digit() {
                at = end_of_number(bytes, at);
                // A key of digits, a name that starts with one: `2d = true`.
                let is_key: bool = self.is_key_before(bytes, at);
                each(start, at, if is_key { CodeWord::Property } else { CodeWord::Number });
                continue;
            }
            if !self.is_in_word(byte) {
                at += 1;
                continue;
            }
            at = run_of(bytes, at + 1, |byte| self.is_in_word(byte));
            // A mark at a word's end is none of it: `a-`.
            while at > start + 1 && !is_word_byte(bytes[at - 1]) {
                at -= 1;
            }
            let word: &str = &line[start..at];
            // The letters before a quote belong to it: `b"…"`, `f'…'`, `r#"…"#`.
            if word.len() <= 3 && !self.quote_prefixes.is_empty() && word.bytes().all(|byte| self.quote_prefixes.as_bytes().contains(&byte)) {
                if self.has_raw_strings && word.ends_with('r') {
                    let hashes: usize = bytes[at..].iter().take_while(|byte| **byte == b'#').count();
                    if bytes.get(at + hashes) == Some(&b'"') && hashes < usize::from(CODE_STATES - RAW) {
                        at = end_of_raw_string(bytes, at + hashes + 1, hashes, state);
                        each(start, at, CodeWord::Quoted);
                        continue;
                    }
                }
                if let Some(place) = self.quotes.iter().position(|quote| bytes[at..].starts_with(quote.open.as_bytes())) {
                    at = self.string_at(bytes, start, at, place, state, each);
                    continue;
                }
            }
            let kind: Option<CodeWord> = if self.is_key_before(bytes, at) && (self.is_key_anywhere || was_line_start) {
                Some(CodeWord::Property)
            } else if let Some(kind) = self.word_of(word) {
                is_after_function = kind == CodeWord::Keyword && matches!(word, "fn" | "func" | "def" | "fun" | "function" | "Function" | "fn*");
                Some(kind)
            } else if !self.colors_names {
                None
            } else if was_after_function || matches!(bytes.get(at), Some(b'(')) || (bytes.get(at) == Some(&b'!') && self.has_lifetimes && bytes.get(at + 1) != Some(&b'=')) {
                Some(CodeWord::Name)
            } else if self.has_commands && (was_line_start || (self.is_any_case && word.contains('-'))) {
                // PowerShell's are known by their `-` anywhere: `in Get-Item`.
                Some(CodeWord::Name)
            } else if byte.is_ascii_uppercase() {
                let has_small: bool = word.bytes().any(|byte| byte.is_ascii_lowercase());
                Some(if has_small || word.len() == 1 { CodeWord::Kind } else { CodeWord::Style })
            } else {
                None
            };
            if let Some(kind) = kind {
                each(start, at, kind);
            }
        }
        if here_text != CODE && *state == CODE {
            *state = here_text;
        }
    }

    /// The string `self.quotes[place]` whose opening mark is at `open`, and
    /// whose color starts at `start`.
    ///
    /// Returns the byte after it on this line.
    fn string_at(&self, bytes: &[u8], start: usize, open: usize, place: usize, state: &mut u16, each: &mut impl FnMut(usize, usize, CodeWord)) -> usize {
        let quote = &self.quotes[place];
        let (end, has_ended): (usize, bool) = self.end_of_string(bytes, open + quote.open.len(), quote.close, quote.escape);
        if !has_ended && quote.is_many_lines {
            *state = QUOTE + place as u16;
        }
        let is_key: bool = has_ended && self.is_key_before(bytes, end);
        each(start, end, if is_key { CodeWord::Property } else { CodeWord::Quoted });
        end
    }

    /// Goes to the end of a comment of many lines, `depth` deep, from `at` in
    /// it.
    ///
    /// Returns the byte after it on this line; `state` says what is open then.
    fn end_of_comment(&self, bytes: &[u8], mut at: usize, mut depth: u16, state: &mut u16) -> usize {
        let Some((open, close)) = self.block_comment else {
            *state = CODE;
            return at;
        };
        while at < bytes.len() {
            if bytes[at..].starts_with(close.as_bytes()) {
                at += close.len();
                depth -= 1;
                if depth == 0 {
                    *state = CODE;
                    return at;
                }
            } else if self.nests_comments && depth < MOST_DEEP && bytes[at..].starts_with(open.as_bytes()) {
                at += open.len();
                depth += 1;
            } else {
                at += 1;
            }
        }
        *state = COMMENT + depth;
        at
    }

    /// Whether `byte` goes on a word of this language: `$el`, `Get-Item`.
    fn is_in_word(&self, byte: u8) -> bool {
        is_word_byte(byte) || self.word_marks.as_bytes().contains(&byte)
    }

    /// Whether the word that ends at `at` is a key: the mark after a key
    /// follows it.
    fn is_key_before(&self, bytes: &[u8], at: usize) -> bool {
        let Some(mark) = self.key_mark else { return false };
        let mark_at: usize = after_spaces(bytes, at);
        bytes.get(mark_at) == Some(&mark) && bytes.get(mark_at + 1) != Some(&b'=')
    }

    /// What the table says `word` is.
    fn word_of(&self, word: &str) -> Option<CodeWord> {
        if !self.is_any_case {
            return self.words.binary_search_by(|(known, _)| (*known).cmp(word)).ok().map(|at| self.words[at].1);
        }
        let lower = || word.bytes().map(|byte| byte.to_ascii_lowercase());
        self.words.binary_search_by(|(known, _)| known.bytes().cmp(lower())).ok().map(|at| self.words[at].1)
    }

    /// The words of a line of YAML: its keys, its strings, its numbers, the
    /// names that stand for another value (`&base`, `*base`).
    fn yaml_words(&self, line: &str, state: &mut u16, each: &mut impl FnMut(usize, usize, CodeWord)) {
        let bytes: &[u8] = line.as_bytes();
        let mut at: usize = 0;
        if *state != CODE {
            self.code_words(line, 0, bytes.len(), state, each);
            return;
        }
        if line.starts_with("---") || line.starts_with("...") {
            each(0, 3, CodeWord::Symbol);
            at = 3;
        }
        // At a key's place: the line's start, after `- `, `{` and `,`.
        let mut is_key_place: bool = true;
        while at < bytes.len() {
            let byte: u8 = bytes[at];
            let next: u8 = bytes.get(at + 1).copied().unwrap_or(b' ');
            let start: usize = at;
            match byte {
                b' ' | b'\t' => at += 1,
                b'-' if next == b' ' && is_key_place => at += 1,
                b'#' if at == 0 || matches!(bytes[at - 1], b' ' | b'\t') => {
                    each(at, bytes.len(), CodeWord::Comment);
                    return;
                }
                b'{' | b'[' | b',' => {
                    is_key_place = true;
                    at += 1;
                }
                b'}' | b']' => at += 1,
                b':' if matches!(next, b' ' | b'\t') => at += 1,
                b'"' | b'\'' => {
                    let place: usize = self.quotes.iter().position(|quote| quote.open.as_bytes()[0] == byte).unwrap_or(0);
                    at = self.string_at(bytes, at, at, place, state, each);
                    is_key_place = false;
                }
                b'&' | b'*' if is_word_byte(next) => {
                    at = run_of(bytes, at + 1, |byte| is_word_byte(byte) || byte == b'-');
                    each(start, at, CodeWord::Reference);
                }
                b'!' => {
                    at = run_of(bytes, at + 1, |byte| !matches!(byte, b' ' | b'\t'));
                    each(start, at, CodeWord::Reference);
                }
                _ => {
                    // Up to what ends a plain value, or a key's `: `.
                    let is_end = |at: usize| match bytes[at] {
                        b':' => matches!(bytes.get(at + 1), None | Some(b' ' | b'\t')),
                        b'#' => matches!(bytes[at - 1], b' ' | b'\t'),
                        b',' | b'}' | b']' => true,
                        _ => false,
                    };
                    at = (at + 1..bytes.len()).find(|at| is_end(*at)).unwrap_or(bytes.len());
                    let end: usize = start + line[start..at].trim_end().len();
                    let word: &str = &line[start..end];
                    if bytes.get(at) == Some(&b':') && is_key_place {
                        each(start, end, CodeWord::Property);
                    } else if let Some(kind) = self.word_of(word) {
                        each(start, end, kind);
                    } else if byte.is_ascii_digit() && end_of_number(bytes, start) >= end {
                        each(start, end, CodeWord::Number);
                    }
                    is_key_place = false;
                }
            }
        }
    }

    /// The words of a line of a sheet of styles, from byte `at` to `end`.
    ///
    /// A word before a `:` is a property when the line goes on as one does
    /// (`color: red;`), and a selector when it opens a block (`a:hover {`).
    fn style_words(&self, line: &str, mut at: usize, end: usize, state: &mut u16, each: &mut impl FnMut(usize, usize, CodeWord)) {
        let bytes: &[u8] = &line.as_bytes()[..end];
        let ends_in_comma: bool = line[at..end].trim_end().ends_with(',');
        // The next `{`, `}` or `;`, looked for once each.
        let mut mark_at: usize = at;
        let mut is_value: bool = false;
        while at < bytes.len() {
            let start: usize = at;
            if *state != CODE {
                at = self.end_of_comment(bytes, at, *state, state);
                each(start, at, CodeWord::Comment);
                continue;
            }
            let byte: u8 = bytes[at];
            let next: u8 = bytes.get(at + 1).copied().unwrap_or(0);
            let is_name = |byte: u8| is_word_byte(byte) || byte == b'-';
            match byte {
                b'/' if next == b'*' => {
                    at = self.end_of_comment(bytes, at + 2, 1, state);
                    each(start, at, CodeWord::Comment);
                }
                b'/' if next == b'/' && self.line_comments.contains(&"//") && (at == 0 || bytes[at - 1] != b':') => {
                    each(at, bytes.len(), CodeWord::Comment);
                    return;
                }
                b'"' | b'\'' => {
                    let place: usize = usize::from(byte == b'\'');
                    at = self.string_at(bytes, at, at, place.min(self.quotes.len() - 1), state, each);
                }
                b'@' | b'$' if is_name(next) => {
                    at = run_of(bytes, at + 1, is_name);
                    each(start, at, if byte == b'@' { CodeWord::Keyword } else { CodeWord::Reference });
                }
                b'#' if is_name(next) => {
                    at = run_of(bytes, at + 1, is_name);
                    each(start, at, if is_value { CodeWord::Number } else { CodeWord::Reference });
                }
                b'.' if is_name(next) && !next.is_ascii_digit() => {
                    at = run_of(bytes, at + 1, is_name);
                    each(start, at, CodeWord::Style);
                }
                b'{' | b'}' | b';' => {
                    is_value = false;
                    at += 1;
                }
                b'0'..=b'9' | b'.' if byte != b'.' || next.is_ascii_digit() => {
                    at = run_of(bytes, at, |byte| byte.is_ascii_digit() || byte == b'.');
                    each(start, at, CodeWord::Number);
                    let unit: usize = run_of(bytes, at, |byte| byte.is_ascii_alphabetic() || byte == b'%');
                    if unit > at {
                        each(at, unit, CodeWord::Comment);
                        at = unit;
                    }
                }
                b'-' if next.is_ascii_digit() => at += 1,
                _ if is_name(byte) => {
                    at = run_of(bytes, at, is_name);
                    let word: &str = &line[start..at];
                    let colon: usize = after_spaces(bytes, at);
                    let is_property: bool = !is_value && bytes.get(colon) == Some(&b':') && {
                        if mark_at <= at {
                            mark_at = run_of(bytes, at, |byte| !matches!(byte, b'{' | b'}' | b';'));
                        }
                        match bytes.get(mark_at) {
                            Some(mark) => *mark != b'{',
                            // One of many selectors, or of many values.
                            None => !ends_in_comma || matches!(bytes.get(colon + 1), Some(b' ' | b'\t')),
                        }
                    };
                    if is_property {
                        is_value = true;
                        each(start, at, CodeWord::Property);
                    } else if word.starts_with("--") {
                        each(start, at, CodeWord::Reference);
                    } else if bytes.get(at) == Some(&b'(') {
                        each(start, at, CodeWord::Name);
                    } else if is_value {
                        each(start, at, CodeWord::Value);
                    } else {
                        // After a `:`, what the selector asks for: `a:hover`.
                        each(start, at, if start > 0 && bytes[start - 1] == b':' { CodeWord::Keyword } else { CodeWord::Kind });
                    }
                }
                _ => at += 1,
            }
        }
    }
}

/// The byte after a lifetime of Rust that starts at `at` (`'a`), or after a
/// letter in quotes that says so itself. `None`: a letter in quotes follows.
pub(crate) fn end_of_lifetime(line: &str, at: usize) -> Option<usize> {
    let bytes: &[u8] = line.as_bytes();
    let letter: char = line[at + 1..].chars().next()?;
    if !(letter.is_alphabetic() || letter == '_') || bytes.get(at + 1 + letter.len_utf8()) == Some(&b'\'') {
        return None;
    }
    Some(run_of(bytes, at + 1, is_word_byte))
}

/// The byte after a Rust string with this many `#`, from `at` in it; `state`
/// says whether it goes on in the next line.
fn end_of_raw_string(bytes: &[u8], at: usize, hashes: usize, state: &mut u16) -> usize {
    let is_close = |at: usize| bytes[at] == b'"' && run_of(bytes, at + 1, |byte| byte == b'#') > at + hashes;
    let close: Option<usize> = (at..bytes.len()).find(|at| is_close(*at));
    *state = if close.is_some() { CODE } else { RAW + hashes as u16 };
    close.map_or(bytes.len(), |quote| quote + 1 + hashes)
}

/// Where `mark` is in `line` from byte `at` on, with no notice of capitals.
fn find_any_case(line: &str, at: usize, mark: &str) -> Option<usize> {
    let (bytes, mark): (&[u8], &[u8]) = (line.as_bytes(), mark.as_bytes());
    (at..(bytes.len() + 1).saturating_sub(mark.len())).find(|at| bytes[*at..*at + mark.len()].eq_ignore_ascii_case(mark))
}

/// The words of a line of HTML or XML: its tags, what they say of
/// themselves, and the script and the styles in it, each as its own
/// language.
fn page_words(line: &str, state: &mut u16, each: &mut impl FnMut(usize, usize, CodeWord)) {
    let bytes: &[u8] = line.as_bytes();
    let mut at: usize = 0;
    while at < bytes.len() {
        let start: usize = at;
        match *state {
            PAGE_COMMENT => {
                match line[at..].find("-->") {
                    Some(end) => (at, *state) = (at + end + 3, CODE),
                    None => at = bytes.len(),
                }
                each(start, at, CodeWord::Comment);
            }
            TAG | SCRIPT_TAG | STYLE_TAG => {
                let byte: u8 = bytes[at];
                match byte {
                    b'>' => {
                        let is_closed: bool = at > 0 && bytes[at - 1] == b'/';
                        *state = match *state {
                            SCRIPT_TAG if !is_closed => SCRIPT,
                            STYLE_TAG if !is_closed => STYLES,
                            _ => CODE,
                        };
                        at += 1;
                    }
                    b'"' | b'\'' => {
                        at = bytes[at + 1..].iter().position(|other| *other == byte).map_or(bytes.len(), |close| at + close + 2);
                        each(start, at, CodeWord::Quoted);
                    }
                    _ if is_word_byte(byte) || byte == b'-' => {
                        at = run_of(bytes, at, |byte| is_word_byte(byte) || matches!(byte, b'-' | b':' | b'.'));
                        each(start, at, CodeWord::Property);
                    }
                    _ => at += 1,
                }
            }
            inside @ SCRIPT.. => {
                let (language, base, close): (&Language, u16, &str) = if inside >= STYLES { (&languages::CSS, STYLES, "</style") } else { (&languages::JAVASCRIPT, SCRIPT, "</script") };
                let end: usize = find_any_case(line, at, close).unwrap_or(bytes.len());
                let mut code: u16 = inside - base;
                if language.scan == Scan::Styles { language.style_words(line, at, end, &mut code, each) } else { language.code_words(line, at, end, &mut code, each) }
                at = end;
                *state = if end < bytes.len() { CODE } else { base + code };
            }
            _ => {
                let Some(open) = line[at..].find(['<', '&']).map(|open| at + open) else { return };
                let rest: &str = &line[open..];
                if rest.starts_with("<!--") {
                    (at, *state) = (open, PAGE_COMMENT);
                    continue;
                }
                if rest.starts_with('&') {
                    let end: usize = run_of(bytes, open + 1, |byte| byte.is_ascii_alphanumeric() || byte == b'#');
                    at = end.max(open + 1);
                    if bytes.get(end) == Some(&b';') {
                        at = end + 1;
                        each(open, at, CodeWord::Number);
                    }
                    continue;
                }
                let name: usize = run_of(bytes, open + 1, |byte| matches!(byte, b'/' | b'!' | b'?'));
                at = run_of(bytes, name, |byte| is_word_byte(byte) || matches!(byte, b'-' | b':' | b'.'));
                if at == name {
                    at = at.max(open + 1);
                    continue;
                }
                each(name, at, CodeWord::Kind);
                let is_opening: bool = name == open + 1;
                *state = match &line[name..at] {
                    tag if is_opening && tag.eq_ignore_ascii_case("script") => SCRIPT_TAG,
                    tag if is_opening && tag.eq_ignore_ascii_case("style") => STYLE_TAG,
                    _ => TAG,
                };
            }
        }
    }
}

/// How many spaces may stand before the marks that end a block of code, as
/// Markdown has it. With more they are a line of the code: a Markdown text in a
/// `.gogo` file, with a block of code of its own.
const FENCE_INDENT: usize = 3;

/// How many `mark`s the block of code that `line` starts or ends is fenced
/// with, at its start: three or more of "`" or `~`. Then the byte after them.
fn fence_of(line: &str) -> Option<(u8, usize, usize)> {
    let start: usize = line.len() - line.trim_start().len();
    let mark: u8 = *line.as_bytes().get(start)?;
    let end: usize = run_of(line.as_bytes(), start, |byte| byte == mark);
    (matches!(mark, b'`' | b'~') && end - start >= 3).then_some((mark, end - start, end))
}

/// What is called for each word of a line: where it starts and ends, and what
/// it is.
pub type EachWord<'a> = dyn FnMut(usize, usize, CodeWord) + 'a;

/// A language whose words another crate tells apart (`Language::words_beside`):
/// gogo's, whose words its own parser knows.
pub struct OtherLanguage {
    /// What a Markdown block of it is tagged.
    pub tags: &'static [&'static str],
    /// `Language::words` of it. A state over 47 does not fit a block's line:
    /// the next one starts in code.
    pub words: fn(&str, &mut LineState, &mut EachWord<'_>),
}

/// The words of a line of Markdown as it is written: its headings, the marks
/// of its lists and quotes, strong words, code, links; and the lines of a
/// block of code in their own language, one of `languages::ALL` or of
/// `others`.
fn markdown_words(line: &str, state: &mut u16, others: &[OtherLanguage], each: &mut impl FnMut(usize, usize, CodeWord)) {
    let bytes: &[u8] = line.as_bytes();
    if *state & FENCED != 0 {
        let (mark, least): (u8, usize) = (if *state & FENCE_IS_TILDES != 0 { b'~' } else { b'`' }, usize::from(*state >> FENCE_LENGTH_AT & 0b11) + 3);
        if fence_of(line).is_some_and(|(found, length, end)| found == mark && length >= least && (end - length <= FENCE_INDENT || *state & FENCE_IS_DEEP != 0) && line[end..].trim().is_empty()) {
            *state = CODE;
            each(0, bytes.len(), CodeWord::Symbol);
            return;
        }
        let place: usize = usize::from(*state >> FENCE_LANGUAGE_AT & 0b11111);
        let Some(place) = place.checked_sub(1) else { return };
        let mut code: u16 = *state & 0b111111;
        if let Some(language) = languages::ALL.get(place) {
            language.words_in(line, 0, &mut code, each);
        } else if let Some(other) = others.get(place - languages::ALL.len()) {
            let mut inner: LineState = LineState(code);
            (other.words)(line, &mut inner, &mut *each);
            code = inner.0;
        }
        *state = *state & !0b111111 | if code < CODE_STATES { code } else { CODE };
        return;
    }
    if let Some((mark, length, end)) = fence_of(line).filter(|(mark, _, end)| *mark == b'~' || !line[*end..].contains('`')) {
        let tag: &str = line[end..].trim().split([' ', ',', '{']).next().unwrap_or_default();
        // Code whose lines need more than six bits to say where they start
        // has no colors here: a page, a Markdown text in a Markdown text.
        let own = languages::ALL.iter().map(|language| language.has_tag(tag) && !matches!(language.scan, Scan::Page | Scan::Markdown));
        let place: usize = own.chain(others.iter().map(|other| other.tags.contains(&tag))).take(0b11111).position(|is_it| is_it).map_or(0, |place| place + 1);
        *state = FENCED | if mark == b'~' { FENCE_IS_TILDES } else { 0 } | if end - length > FENCE_INDENT { FENCE_IS_DEEP } else { 0 } | ((length - 3).min(3) as u16) << FENCE_LENGTH_AT | (place as u16) << FENCE_LANGUAGE_AT;
        each(0, bytes.len(), CodeWord::Symbol);
        return;
    }
    let mut at: usize = after_spaces(bytes, 0);
    // A heading is its whole line.
    let marks: usize = bytes[at..].iter().take_while(|byte| **byte == b'#').count();
    if (1..=6).contains(&marks) && matches!(bytes.get(at + marks), None | Some(b' ' | b'\t')) {
        each(at, bytes.len(), CodeWord::Keyword);
        return;
    }
    // The marks a line starts with: quotes, then a list's.
    while bytes.get(at) == Some(&b'>') {
        each(at, at + 1, CodeWord::Comment);
        at = after_spaces(bytes, at + 1);
    }
    let digits: usize = bytes[at..].iter().take_while(|byte| byte.is_ascii_digit()).count();
    let list_mark: usize = match bytes.get(at + digits) {
        Some(b'-' | b'*' | b'+') if digits == 0 => 1,
        Some(b'.' | b')') if digits > 0 => digits + 1,
        _ => 0,
    };
    if list_mark > 0 && matches!(bytes.get(at + list_mark), Some(b' ' | b'\t')) {
        each(at, at + list_mark, CodeWord::Reference);
        at = after_spaces(bytes, at + list_mark);
        if let Some(b"[ ]" | b"[x]" | b"[X]") = bytes.get(at..at + 3) {
            each(at, at + 3, CodeWord::Reference);
            at += 3;
        }
    }
    while at < bytes.len() {
        let start: usize = at;
        match bytes[at] {
            b'\\' => at += 2,
            b'`' => {
                let count: usize = bytes[at..].iter().take_while(|byte| **byte == b'`').count();
                at += count;
                // Its end has as many marks as its start.
                let mut end: usize = at;
                while let Some(mark) = bytes[end..].iter().position(|byte| *byte == b'`').map(|mark| end + mark) {
                    end = run_of(bytes, mark, |byte| byte == b'`');
                    if end - mark == count {
                        each(start, end, CodeWord::Quoted);
                        at = end;
                        break;
                    }
                }
            }
            byte @ (b'*' | b'_') => {
                // Strong and slanted words, with their marks.
                let count: usize = bytes[at..].iter().take_while(|other| **other == byte).count();
                let open: usize = at + count;
                at = open;
                let is_open: bool = count <= 3 && bytes.get(open).is_some_and(|byte| !matches!(byte, b' ' | b'\t')) && (byte == b'*' || start == 0 || !is_word_byte(bytes[start - 1]));
                let close: &str = &line[start..open];
                if is_open && let Some(end) = line[open..].find(close).map(|end| open + end).filter(|end| bytes[end - 1] != b' ') {
                    at = run_of(bytes, end, |other| other == byte);
                    each(start, at, if count == 1 { CodeWord::Style } else { CodeWord::Kind });
                }
            }
            b']' if matches!(bytes.get(at + 1), Some(b'(')) => {
                let close: usize = bytes[at..].iter().position(|byte| *byte == b')').map_or(bytes.len(), |close| at + close);
                if close > at + 2 {
                    each(at + 2, close, CodeWord::Reference);
                }
                at = close;
            }
            b'h' if line[at..].starts_with("http://") || line[at..].starts_with("https://") => {
                at = run_of(bytes, at, |byte| !matches!(byte, b' ' | b'\t' | b')' | b'>' | b']' | b'"'));
                each(start, at, CodeWord::Reference);
            }
            b'<' if line[at..].starts_with("<!--") => {
                at = line[at..].find("-->").map_or(bytes.len(), |end| at + end + 3);
                each(start, at, CodeWord::Comment);
            }
            _ => at += 1,
        }
    }
}
