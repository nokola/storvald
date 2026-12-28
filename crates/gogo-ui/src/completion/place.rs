//! Where in a `.gogo` text a person types: which word, of which line, in
//! which block. `completion` says from it what fits there.
//!
//! Reads the words as the colors of the text do (`gogo_words`), not as the
//! compiler does: the line typed in is half a line, and the compiler gives
//! such a line up.

use std::ops::Range;

use super::FileSort;
use crate::page::PropKey;
use crate::syntax::{CodeWord, LineState, gogo_words};

/// A word of the text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Word<'t> {
    pub text: &'t str,
    pub sort: CodeWord,
    /// Its first byte in the text.
    pub at: usize,
}

impl Word<'_> {
    fn end(&self) -> usize {
        self.at + self.text.len()
    }

    fn is_sign(&self, sign: &str) -> bool {
        self.sort == CodeWord::Symbol && self.text == sign
    }
}

/// What the word at the caret begins with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum TypedAs {
    /// Letters, or nothing yet.
    Word,
    /// `$accent`.
    Reference,
    /// `.Primary`, after a space.
    Style,
    /// A text between `"`. `is_closed`: it has its second one.
    Quoted { is_closed: bool },
}

/// What a word at the caret can be.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Place<'t> {
    /// The first word of a line: what a block holds.
    LineStart,
    /// `menu.` at a line's start: a property of the box `menu`.
    PropertyOf { name: &'t str },
    /// A word of a line after its first: a property, an event.
    Member,
    /// After `key=`, also inside its `[ ]`.
    Value { key: &'t str },
    /// After `go(`.
    Argument { call: &'t str },
    /// After `$task.`.
    ItemField { item: &'t str },
    /// After a `$` that says a value. `key`: the property that gets it.
    Reference { key: Option<&'t str> },
    /// After a `.` that names a style.
    Style,
    /// The states of a `when` and of a `transition`.
    Condition,
    /// Between the `"` of a file's name. `is_closed`: the second one is there.
    File { sort: FileSort, is_closed: bool },
    /// After `uses`, with no `"` typed: a part of gogo itself
    /// (`gogo.page_transitions`), or a file, which a pick puts in quotes.
    Used,
}

/// The place of the caret in a text (`Spot::read`).
#[derive(Debug)]
pub(super) struct Spot<'t> {
    /// The words of the lines that hold the caret's line, outermost first,
    /// then those of that line up to the word at the caret.
    words: Vec<Word<'t>>,
    /// The line each open block belongs to, as places in `words`, the
    /// innermost last.
    blocks: Vec<Range<usize>>,
    /// Where the caret's line starts in `words`.
    line: usize,
    /// The next word starts a new line.
    is_over: bool,
    /// The properties of the caret's line after the caret.
    keys_after: Vec<&'t str>,
    /// The line of the text the caret is in, from 1.
    pub number: u32,
    typed_as: TypedAs,
    /// The bytes of the word at the caret, without its `$`, `.` or `"`.
    pub bytes: Range<usize>,
    /// Its letters before the caret.
    pub typed: &'t str,
}

impl<'t> Spot<'t> {
    /// The place of byte `at` of `text`. `None` in a comment and in a number:
    /// nothing is picked there.
    pub fn read(text: &'t str, at: usize) -> Option<Spot<'t>> {
        text.get(..at)?;
        let mut spot: Spot<'t> = Spot { words: Vec::new(), blocks: Vec::new(), line: 0, is_over: false, keys_after: Vec::new(), number: 0, typed_as: TypedAs::Word, bytes: at..at, typed: "" };
        let mut state: LineState = LineState::default();
        let mut found: Vec<Word<'t>> = Vec::new();
        let mut start: usize = 0;
        loop {
            let end: usize = text[start..].find('\n').map_or(text.len(), |length| start + length);
            let is_in_quotes: bool = state != LineState::default();
            if at > end && !is_in_quotes && (spot.is_over || spot.line().is_empty()) && is_whole(&text[start..end]) {
                spot.words.truncate(spot.line);
                (spot.number, start) = (spot.number + 1, end + 1);
                continue;
            }
            found.clear();
            gogo_words(&text[start..end], &mut state, |from, to, sort| found.push(Word { text: &text[start + from..start + to], sort, at: start + from }));
            spot.number += 1;
            if at > end {
                found.iter().for_each(|word| spot.push(*word));
                spot.end_line();
                start = end + 1;
                continue;
            }
            // The first words of the caret's line are of a text of several
            // lines (`"""`).
            if is_in_quotes && found.first().is_some_and(|word| at <= word.end()) {
                return None;
            }
            let split: usize = spot.take_typed(&found, at)?;
            spot.read_keys_after(text, &found[split..], end, state);
            return Some(spot);
        }
    }

    /// Takes the words of the caret's line before the one at the caret, and
    /// that one. Returns where the words after it start in `found`.
    fn take_typed(&mut self, found: &[Word<'t>], at: usize) -> Option<usize> {
        let place: usize = found.iter().position(|word| word.end() >= at).unwrap_or(found.len());
        let under: Option<Word<'t>> = found.get(place).copied().filter(|word| word.at < at);
        // The `.` of a style is a word of its own before it.
        let before: usize = if under.is_some_and(|word| word.sort == CodeWord::Style) { place.saturating_sub(1) } else { place };
        found[..before].iter().for_each(|word| self.push(*word));
        if let Some(word) = under {
            self.take_word(word, found[..before].last().map(Word::end), at)?;
        }
        // The caret's line has no word before the caret: a line of its own,
        // also after `Layers stage`, unless a `key=` goes on with that one.
        let goes_on: bool = under.is_some_and(|word| self.goes_on_with(&word));
        if std::mem::take(&mut self.is_over) && !goes_on {
            self.words.truncate(self.line);
        }
        Some(if under.is_some() { place + 1 } else { place })
    }

    /// Takes `word`, the one that byte `at` is in or right after. `last`:
    /// where the word before it ends.
    ///
    /// Returns `None` where nothing is picked.
    fn take_word(&mut self, word: Word<'t>, last: Option<usize>, at: usize) -> Option<()> {
        let letters = |from: usize| &word.text[from..at - word.at];
        match word.sort {
            CodeWord::Number => return None,
            CodeWord::Comment if word.text.starts_with("//") => return None,
            // The unit of a number.
            CodeWord::Comment | CodeWord::Added | CodeWord::Removed => self.push(word),
            CodeWord::Symbol if word.text == "$" => self.typed_as = TypedAs::Reference,
            CodeWord::Symbol if word.text == "." && last != Some(word.at) => self.typed_as = TypedAs::Style,
            CodeWord::Symbol => self.push(word),
            // A text's translation key: `"Copy"/copyText`.
            CodeWord::Reference if !word.text.starts_with('$') => return None,
            CodeWord::Reference => {
                self.typed_as = TypedAs::Reference;
                let mut from: usize = 1;
                if let Some(dot) = letters(1).rfind('.') {
                    // `$task.`: whose field it is, is the word before it.
                    self.push(Word { text: &word.text[..1 + dot], ..word });
                    from = dot + 2;
                }
                (self.bytes, self.typed) = (word.at + from..word.end(), letters(from));
            }
            CodeWord::Style => (self.typed_as, self.bytes, self.typed) = (TypedAs::Style, word.at..word.end(), letters(0)),
            CodeWord::Quoted => {
                let is_closed: bool = word.text.len() > 1 && word.text.ends_with('"');
                if is_closed && at == word.end() {
                    self.push(word);
                } else if !word.text.starts_with('"') || (word.text.starts_with("\"\"") && word.text != "\"\"") {
                    // A sentence with marks, or a text of several lines.
                    return None;
                } else {
                    self.typed_as = TypedAs::Quoted { is_closed };
                    (self.bytes, self.typed) = (word.at + 1..if is_closed { word.end() - 1 } else { at }, letters(1));
                }
            }
            CodeWord::Keyword | CodeWord::Kind | CodeWord::Name | CodeWord::Property | CodeWord::Value => (self.bytes, self.typed) = (word.at..word.end(), letters(0)),
        }
        Some(())
    }

    /// Reads on after the caret, to the end of its line: which properties it
    /// has there.
    fn read_keys_after(&mut self, text: &'t str, rest: &[Word<'t>], mut end: usize, mut state: LineState) {
        let mut words: Vec<Word<'t>> = rest.to_vec();
        loop {
            for word in &words {
                if matches!(word.text, "{" | "}" | ";") && word.sort == CodeWord::Symbol {
                    return;
                }
                if word.sort == CodeWord::Property {
                    self.keys_after.push(word.text);
                }
            }
            if !words.last().is_some_and(|word| word.is_sign(",")) || end >= text.len() {
                return;
            }
            let start: usize = end + 1;
            end = text[start..].find('\n').map_or(text.len(), |length| start + length);
            words.clear();
            gogo_words(&text[start..end], &mut state, |from, to, sort| words.push(Word { text: &text[start + from..start + to], sort, at: start + from }));
        }
    }

    /// Takes the next word of the text.
    fn push(&mut self, word: Word<'t>) {
        if word.sort == CodeWord::Comment && word.text.starts_with("//") {
            return;
        }
        let goes_on: bool = self.goes_on_with(&word);
        if std::mem::take(&mut self.is_over) && !goes_on {
            self.words.truncate(self.line);
        }
        if word.is_sign("{") {
            self.blocks.push(self.line..self.words.len());
            self.line = self.words.len();
        } else if word.is_sign("}") {
            self.line = self.blocks.pop().map_or(0, |block| block.start);
            self.words.truncate(self.line);
        } else if word.is_sign(";") {
            self.words.truncate(self.line);
        } else {
            self.words.push(word);
        }
    }

    /// Whether `word`, the first on its line of the text, goes on with the line
    /// before: `Layers stage` alone on its line, then `width=fill`.
    fn goes_on_with(&self, word: &Word<'t>) -> bool {
        word.sort == CodeWord::Property && self.line().len() == 2 && self.name().is_some()
    }

    /// The end of a line of the text: of a line of the file too, but after a
    /// comma and inside a list.
    fn end_line(&mut self) {
        let line: &[Word<'t>] = &self.words[self.line..];
        let is_list_open: bool = line.iter().rev().find(|word| word.is_sign("[") || word.is_sign("]")).is_some_and(|word| word.is_sign("["));
        self.is_over = !is_list_open && !line.last().is_some_and(|word| word.is_sign(","));
    }

    /// The words of the caret's line before the one at the caret.
    pub fn line(&self) -> &[Word<'t>] {
        &self.words[self.line..]
    }

    /// The first word of the caret's line, and its name.
    pub fn head(&self) -> Option<&'t str> {
        self.line().first().map(|word| word.text)
    }

    fn name(&self) -> Option<&'t str> {
        name_of(self.line())
    }

    /// The line of the block that the caret's line is in, `out` blocks
    /// further out: 0 the nearest.
    pub fn block(&self, out: usize) -> Option<&[Word<'t>]> {
        let block: &Range<usize> = self.blocks.iter().rev().nth(out)?;
        Some(&self.words[block.clone()])
    }

    /// The first word of `block(out)`.
    pub fn block_head(&self, out: usize) -> Option<&'t str> {
        self.block(out)?.first().map(|word| word.text)
    }

    /// What the rows of the repeats the caret is in are called, with no `$`,
    /// the innermost first: `task` of `repeat tasks as $task`, else `item`.
    pub fn items(&self) -> impl Iterator<Item = &'t str> {
        self.blocks.iter().rev().map(|block| &self.words[block.clone()]).filter(|line| line.first().is_some_and(|head| head.text == "repeat")).map(|line| {
            let named: Option<&Word<'t>> = line.iter().position(|word| word.text == "as").and_then(|at| line.get(at + 1));
            named.and_then(|word| word.text.strip_prefix('$')).unwrap_or("item")
        })
    }

    /// Whether the caret's line has the property `key` already.
    pub fn has_key(&self, key: &str) -> bool {
        self.line().iter().any(|word| word.sort == CodeWord::Property && word.text == key) || self.keys_after.contains(&key)
    }

    /// Whether the word at the caret may be the line's name: the second word
    /// of `Button ok`.
    pub fn may_be_name(&self) -> bool {
        self.line().len() == 1
    }

    /// Where a comma is missing before the word at the caret: after the
    /// property before it. `None`: none is.
    pub fn missing_comma(&self) -> Option<usize> {
        let line: &[Word<'t>] = self.line();
        let last: &Word<'t> = line.last()?;
        let is_named: bool = line.len() == 1 || (line.len() == 2 && self.name().is_some());
        let needs_none: bool = is_named || last.is_sign(",") || last.sort == CodeWord::Style || last.text == "signals";
        (!needs_none).then(|| last.end())
    }

    /// The files that a text of the caret's line can name; `None` for a text
    /// that names none.
    fn file_sort(&self, asked: Option<Asked<'t>>) -> Option<FileSort> {
        if self.head() == Some("uses") {
            return Some(FileSort::Gogo);
        }
        let Asked::Value { key } = asked? else { return None };
        match PropKey::from_word(key.rsplit('.').next()?)? {
            PropKey::PageFile => Some(FileSort::Gogo),
            PropKey::Source if self.head() == Some("atlas") => Some(FileSort::AtlasPicture),
            PropKey::Source => Some(FileSort::Picture),
            PropKey::Font => Some(FileSort::Font),
            _ => None,
        }
    }

    /// What the word at the caret can be.
    pub fn place(&self) -> Option<Place<'t>> {
        let line: &[Word<'t>] = self.line();
        let is_start: bool = line.is_empty();
        let asked: Option<Asked<'t>> = asked_by(line);
        match self.typed_as {
            TypedAs::Quoted { is_closed } => self.file_sort(asked).map(|sort| Place::File { sort, is_closed }),
            TypedAs::Style => (!is_start && asked.is_none()).then_some(Place::Style),
            TypedAs::Reference => {
                if let Some(item) = line.last().filter(|last| last.sort == CodeWord::Reference && last.end() + 1 == self.bytes.start) {
                    return Some(Place::ItemField { item: item.text });
                }
                match asked? {
                    Asked::Value { key } => Some(Place::Reference { key: Some(key) }),
                    Asked::Argument { .. } | Asked::Number => Some(Place::Reference { key: None }),
                }
            }
            TypedAs::Word if is_start => match self.typed.split_once('.') {
                Some((name, _)) if !name.is_empty() => Some(Place::PropertyOf { name }),
                _ => Some(Place::LineStart),
            },
            TypedAs::Word => match asked {
                Some(Asked::Value { key }) => Some(Place::Value { key }),
                Some(Asked::Argument { call }) => Some(Place::Argument { call }),
                Some(Asked::Number) => None,
                None if matches!(self.head(), Some("when" | "transition")) && !line.iter().any(|word| word.sort == CodeWord::Property) => Some(Place::Condition),
                // A `uses` line names one thing.
                None if self.head() == Some("uses") => (line.len() == 1).then_some(Place::Used),
                None => Some(Place::Member),
            },
        }
    }
}

/// Whether `line`, the first of a line of the file, is all of it and opens and
/// closes no block: the lines after it are the same without it.
///
/// Needed because the text is read at each letter typed, down to the caret:
/// most lines are such ones, and a look at their signs costs a tenth of their
/// words.
fn is_whole(line: &str) -> bool {
    let line: &str = line.trim_end();
    // With no `=` it may be `Layers stage`, which the next line goes on with.
    line.contains('=') && !line.ends_with(',') && !line.bytes().any(|byte| matches!(byte, b'{' | b'}' | b'[')) && !line.contains("//") && !line.contains("\"\"\"")
}

/// What the end of a line asks for.
enum Asked<'t> {
    /// A value of `key`.
    Value { key: &'t str },
    /// An argument of `call`.
    Argument { call: &'t str },
    /// One end of a range, or what a `by` goes by.
    Number,
}

/// What `line`, up to the word at the caret, asks for; `None` for a new word
/// of the line.
fn asked_by<'t>(line: &[Word<'t>]) -> Option<Asked<'t>> {
    let last: &Word<'t> = line.last()?;
    if last.is_sign("=") {
        return Some(Asked::Value { key: line.get(line.len().checked_sub(2)?)?.text });
    }
    if matches!(last.text, "by" | "in") && last.sort == CodeWord::Keyword || last.text.ends_with("..") {
        return Some(Asked::Number);
    }
    // The innermost `(` or `[` that is open.
    let mut depth: usize = 0;
    for (place, word) in line.iter().enumerate().rev() {
        if word.sort != CodeWord::Symbol {
            continue;
        }
        match word.text {
            ")" | "]" => depth += 1,
            "(" | "[" if depth > 0 => depth -= 1,
            "(" => return Some(Asked::Argument { call: line.get(place.checked_sub(1)?)?.text }),
            "[" => return Some(Asked::Value { key: line.get(place.checked_sub(2)?)?.text }),
            _ => {}
        }
    }
    None
}

/// The name that `line` gives what it makes: `ok` of `Button ok`.
fn name_of<'t>(line: &[Word<'t>]) -> Option<&'t str> {
    let word: &Word<'t> = line.get(1)?;
    let is_call: bool = line.get(2).is_some_and(|next| next.is_sign("("));
    (matches!(word.sort, CodeWord::Name | CodeWord::Keyword | CodeWord::Kind) && !is_call).then_some(word.text)
}

/// The value `line` gives `key`: one word.
pub(super) fn value_of<'t>(line: &[Word<'t>], key: &str) -> Option<&'t str> {
    let at: usize = line.iter().position(|word| word.sort == CodeWord::Property && word.text == key)?;
    line.get(at + 2).map(|word| word.text)
}
