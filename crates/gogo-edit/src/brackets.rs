//! Brackets and which one belongs to which.

use crate::caret::Caret;
use crate::changes::SourceByte;
use crate::edit::TextEdit;
use crate::language::{BRACKETS, Inside, Language};
use crate::letters;
use std::ops::Range;

/// A line longer than this is not read to tell a bracket in a string from
/// one in code: a file written on one line has thousands of brackets in it,
/// and each would read the line up to it.
const LONG_LINE: usize = 10_000;

/// Whether the bracket at `at` is code, not a letter of a string or a
/// comment.
fn is_code(text: &str, language: &Language, at: usize) -> bool {
    let start: usize = letters::line_start(text, at);
    at - start > LONG_LINE || language.inside(&text[start..at]) == Inside::Code
}

/// How many letters are looked at for a bracket's pair. A text of megabytes
/// with a bracket left open at its start is not read whole each time.
const FAR: usize = 4_000_000;

/// The opening bracket `at` is inside of, the nearest one: of any kind, or of
/// the kind `open`.
pub(crate) fn open_before(text: &str, language: &Language, at: usize, open: Option<char>) -> Option<usize> {
    // How many closing brackets of each kind wait for their opening one.
    let mut waiting: [usize; BRACKETS.len()] = [0; BRACKETS.len()];
    for (index, byte) in text.as_bytes()[..at].iter().enumerate().rev().take(FAR) {
        let Some(kind) = BRACKETS.iter().position(|(a, b)| *byte == *a as u8 || *byte == *b as u8) else { continue };
        if open.is_some_and(|open| open != BRACKETS[kind].0) || !is_code(text, language, index) {
            continue;
        }
        if *byte == BRACKETS[kind].1 as u8 {
            waiting[kind] += 1;
        } else if waiting[kind] > 0 {
            waiting[kind] -= 1;
        } else {
            return Some(index);
        }
    }
    None
}

/// The closing bracket that belongs to the opening one at `at`.
fn close_after(text: &str, language: &Language, at: usize) -> Option<usize> {
    let (open, close) = BRACKETS.into_iter().find(|(open, _)| text[at..].starts_with(*open))?;
    let mut depth: usize = 0;
    for (index, byte) in text.bytes().enumerate().skip(at) {
        if (byte != open as u8 && byte != close as u8) || (index != at && !is_code(text, language, index)) {
            continue;
        }
        if byte == open as u8 {
            depth += 1;
        } else {
            depth -= 1;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

/// The pair of brackets at the caret `at`: the one it stands before or
/// after, else the one it is inside of.
pub(crate) fn pair_at(text: &str, language: &Language, at: usize) -> Option<Range<usize>> {
    let pair_of = |index: usize| {
        let byte: char = char::from(*text.as_bytes().get(index)?);
        let (open, close) = BRACKETS.into_iter().find(|(open, close)| *open == byte || *close == byte)?;
        if !is_code(text, language, index) {
            return None;
        }
        if byte == close { Some(open_before(text, language, index, Some(open))?..index) } else { Some(index..close_after(text, language, index)?) }
    };
    let around = || {
        let open: usize = open_before(text, language, at, None)?;
        Some(open..close_after(text, language, open)?)
    };
    pair_of(at).or_else(|| at.checked_sub(1).and_then(pair_of)).or_else(around)
}

/// How far from the caret a bracket without its pair is looked for: further
/// away it is another matter, and a text of megabytes is not read for each
/// bracket typed.
const NEAR: usize = 100_000;

/// Whether an opening bracket typed at `at` is the one a closing bracket
/// after it lacks: then it gets no closing one of its own.
pub(crate) fn is_missing(text: &str, language: &Language, at: usize, open: char, close: char) -> bool {
    let mut depth: usize = 0;
    // The opening brackets around `at`, the nearest first, each taken by one
    // closing bracket after it.
    let mut around: usize = at;
    for (index, byte) in text.bytes().enumerate().skip(at).take(NEAR) {
        if (byte != open as u8 && byte != close as u8) || !is_code(text, language, index) {
            continue;
        }
        if byte == open as u8 {
            depth += 1;
        } else if depth > 0 {
            depth -= 1;
        } else {
            match open_before(text, language, around, Some(open)) {
                Some(opening) => around = opening,
                None => return true,
            }
        }
    }
    false
}

impl TextEdit {
    /// Each caret goes to the bracket that belongs to the one it is at; from
    /// inside a pair to its closing one, and from outside to the next one.
    pub(crate) fn jump_to_bracket(&mut self) {
        let carets = self.carets.each(|_, caret| {
            let at: usize = caret.head().0;
            let Some(pair) = pair_at(&self.text, self.language, at) else {
                let next: Option<usize> = self.text[at..].find(['(', '[', '{', ')', ']', '}']);
                return next.map_or(*caret, |next| Caret::at(SourceByte(at + next)));
            };
            let is_at_close: bool = at == pair.end || at == pair.end + 1;
            Caret::at(SourceByte(if is_at_close { pair.start } else { pair.end }))
        });
        self.put_carets(carets);
    }

    /// The brackets to mark at the main caret: the pair it stands at, `None`
    /// when it stands at none.
    pub fn brackets_at_caret(&self) -> Option<(SourceByte, SourceByte)> {
        let caret: Caret = self.main_caret();
        let at: usize = caret.head().0;
        let is_bracket = |index: usize| self.text.as_bytes().get(index).is_some_and(|byte| BRACKETS.iter().any(|(open, close)| *byte == *open as u8 || *byte == *close as u8));
        if !caret.is_empty() || !(is_bracket(at) || at > 0 && is_bracket(at - 1)) {
            return None;
        }
        pair_at(&self.text, self.language, at).filter(|pair| [pair.start, pair.start + 1, pair.end, pair.end + 1].contains(&at)).map(|pair| (SourceByte(pair.start), SourceByte(pair.end)))
    }
}
