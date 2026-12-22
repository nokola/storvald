//! A caret more at each of the same words: Ctrl+D and Ctrl+Shift+L.

use crate::caret::{Caret, Carets};
use crate::changes::SourceByte;
use crate::edit::TextEdit;
use crate::letters::{self, LetterKind};
use std::ops::Range;

/// What "the same words" compares.
///
/// Needed to last while carets are added: the first Ctrl+D with nothing
/// selected takes the word at the caret, and from then on only whole words
/// count, in the same case.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct SameWords {
    words: String,
    /// Started from a caret in a word: whole words of the same case alone.
    is_whole_word: bool,
}

impl SameWords {
    /// The first place the words are at in `text` from `from` on, before
    /// `to`.
    fn find(&self, text: &str, from: usize, to: usize) -> Option<Range<usize>> {
        let mut at: usize = from;
        while at < to {
            let found: Range<usize> = if self.is_whole_word {
                let start: usize = at + text[at..].find(&self.words)?;
                start..start + self.words.len()
            } else {
                find_any_case(text, &self.words, at)?
            };
            if found.start >= to {
                return None;
            }
            // Not a part of a letter: an `e` whose accent follows it, the
            // second half of a Windows line end.
            let is_whole: bool = letters::snap(text, found.start) == found.start && letters::snap(text, found.end) == found.end;
            if is_whole && (!self.is_whole_word || is_whole_word(text, &found)) {
                return Some(found);
            }
            at = letters::next_letter(text, found.start);
        }
        None
    }
}

/// The first place `text` says `words` from byte `from` on, big and small
/// letters taken as the same: what a find bar means by it.
///
/// Returns `None` for no words.
pub fn find_any_case(text: &str, words: &str, from: usize) -> Option<Range<usize>> {
    let first: char = words.chars().next()?;
    let is_same = |a: char, b: char| if a.is_ascii() && b.is_ascii() { a.eq_ignore_ascii_case(&b) } else { a == b || a.to_lowercase().eq(b.to_lowercase()) };
    text[from..].char_indices().filter(|(_, c)| is_same(*c, first)).find_map(|(start, _)| {
        let start: usize = from + start;
        let mut letters = text[start..].char_indices();
        let is_found: bool = words.chars().all(|word| letters.next().is_some_and(|(_, c)| is_same(c, word)));
        is_found.then(|| start..start + letters.offset())
    })
}

fn is_whole_word(text: &str, range: &Range<usize>) -> bool {
    let is_word = |c: Option<char>| c.is_some_and(|c| letters::kind_of(c) == LetterKind::Word);
    let is_cut_before: bool = is_word(text[..range.start].chars().next_back()) && is_word(text[range.start..].chars().next());
    let is_cut_after: bool = is_word(text[range.end..].chars().next()) && is_word(text[..range.end].chars().next_back());
    !is_cut_before && !is_cut_after
}

impl TextEdit {
    /// Ctrl+D: with nothing selected, selects the word at each caret; else a
    /// caret more at the next place with the same words, from the last one
    /// added on and then from the text's start.
    pub(crate) fn add_next_match(&mut self) {
        if self.carets().iter().any(Caret::is_empty) {
            self.select_words();
            return;
        }
        let Some(same) = self.same_words_now() else { return };
        let newest: Range<usize> = self.newest_caret().bytes();
        let found: Option<Range<usize>> = same.find(&self.text, newest.end, self.text.len()).or_else(|| same.find(&self.text, 0, newest.start));
        if let Some(found) = found.filter(|found| self.carets().iter().all(|caret| caret.bytes() != *found)) {
            let carets: Carets = self.carets.with(Caret::selecting(SourceByte(found.start), SourceByte(found.end)));
            self.put_carets(carets);
        }
        self.same_words = Some(same);
    }

    /// Ctrl+Shift+L: a caret at every place with the same words.
    pub(crate) fn select_all_matches(&mut self) {
        if self.main_caret().is_empty() {
            let caret: Caret = self.word_caret(&self.main_caret());
            if caret.is_empty() {
                return;
            }
            self.put_carets(Carets::one(caret));
            self.same_words = Some(SameWords { words: self.text[caret.bytes()].to_string(), is_whole_word: true });
        }
        let Some(same) = self.same_words_now() else { return };
        let main: Range<usize> = self.main_caret().bytes();
        let (mut list, mut main_index): (Vec<Caret>, usize) = (Vec::new(), 0);
        let mut at: usize = 0;
        while let Some(found) = same.find(&self.text, at, self.text.len()) {
            if found == main {
                main_index = list.len();
            }
            at = found.end;
            list.push(Caret::selecting(SourceByte(found.start), SourceByte(found.end)));
        }
        if !list.is_empty() {
            self.put_carets(Carets::new(list, main_index, main_index));
        }
        self.same_words = Some(same);
    }

    /// What the carets select, when they all select the same.
    fn same_words_now(&self) -> Option<SameWords> {
        if let Some(same) = &self.same_words {
            return Some(same.clone());
        }
        let words: &str = &self.text[self.main_caret().bytes()];
        let small: String = words.to_lowercase();
        let is_same: bool = self.carets().iter().all(|caret| self.text[caret.bytes()] == *words || self.text[caret.bytes()].to_lowercase() == small);
        (!words.is_empty() && is_same).then(|| SameWords { words: words.to_string(), is_whole_word: false })
    }

    /// Selects the word at each caret that has nothing selected.
    fn select_words(&mut self) {
        let carets: Carets = self.carets.each(|_, caret| self.word_caret(caret));
        let is_found: bool = carets.as_slice().iter().all(|caret| !caret.is_empty());
        let words: String = self.text[carets.main().bytes()].to_string();
        let is_same: bool = carets.as_slice().iter().all(|caret| self.text[caret.bytes()] == words);
        self.put_carets(carets);
        self.same_words = (is_found && is_same).then_some(SameWords { words, is_whole_word: true });
    }

    /// `caret` with the word it stands at selected; as it is at no word.
    fn word_caret(&self, caret: &Caret) -> Caret {
        let range: Range<usize> = letters::word_at(&self.text, caret.head().0);
        let is_word: bool = self.text[range.clone()].chars().next().is_some_and(|c| letters::kind_of(c) == LetterKind::Word);
        if caret.is_empty() && is_word { Caret::selecting(SourceByte(range.start), SourceByte(range.end)) } else { *caret }
    }
}
