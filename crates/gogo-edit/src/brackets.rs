//! Brackets and which one belongs to which.
//!
//! Every search here reads a line once, whatever the number of brackets or
//! carets in it: a file written on one line has thousands of both.

use crate::caret::Caret;
use crate::changes::SourceByte;
use crate::edit::TextEdit;
use crate::language::{BRACKETS, Inside, Language, LineScan};
use crate::letters;
use std::ops::Range;

/// A bracket of code: not a letter of a string or a comment.
#[derive(Clone, Copy)]
struct Bracket {
    at: usize,
    /// Its place in `BRACKETS`.
    kind: usize,
    is_open: bool,
}

/// The brackets of code in the bytes `range` of `text`, in order.
fn brackets_in<'t>(text: &'t str, language: &'t Language, range: Range<usize>) -> impl Iterator<Item = Bracket> + 't {
    let mut scan: LineScan<'t> = LineScan::new(text, language);
    text.as_bytes()[range.clone()].iter().zip(range).filter_map(move |(byte, at)| {
        let kind: usize = BRACKETS.iter().position(|(open, close)| *byte == *open as u8 || *byte == *close as u8)?;
        (scan.inside(at) == Inside::Code).then_some(Bracket { at, kind, is_open: *byte == BRACKETS[kind].0 as u8 })
    })
}

/// How many letters are looked at for a bracket's pair. A text of megabytes
/// with a bracket left open at its start is not read whole each time.
const FAR: usize = 4_000_000;

/// The opening bracket `open` that `at` is inside of, the nearest one.
pub(crate) fn open_before(text: &str, language: &Language, at: usize, open: char) -> Option<usize> {
    open_near(text, language, at, open, FAR)
}

/// `open_before`, no more than `most` letters away (and to its line's start).
fn open_near(text: &str, language: &Language, at: usize, open: char, most: usize) -> Option<usize> {
    let kind: usize = BRACKETS.iter().position(|(a, _)| *a == open)?;
    // How many closing brackets wait for their opening one.
    let mut waiting: usize = 0;
    let mut of_line: Vec<Bracket> = Vec::new();
    let mut end: usize = at;
    loop {
        let start: usize = letters::line_start(text, end);
        of_line.clear();
        of_line.extend(brackets_in(text, language, start..end).filter(|bracket| bracket.kind == kind));
        for bracket in of_line.iter().rev() {
            match (bracket.is_open, waiting) {
                (false, _) => waiting += 1,
                (true, 0) => return Some(bracket.at),
                (true, _) => waiting -= 1,
            }
        }
        if start == 0 || at - start > most {
            return None;
        }
        end = start - 1;
    }
}

/// How far from a caret a bracket without its pair is looked for: further
/// away it is another matter, and a text of megabytes is not read for each
/// bracket typed.
const NEAR: usize = 100_000;

/// The closing brackets of a text that lack their opening one, near the
/// carets of an edit.
pub(crate) struct LoneCloses(Vec<usize>);

impl LoneCloses {
    /// The closing brackets of the kind `open` starts that have no opening
    /// one, for carets between `first` and `last`.
    ///
    /// Found for all carets at once: the text from the first on is read once,
    /// and not from each.
    pub(crate) fn near(text: &str, language: &Language, first: usize, last: usize, open: char) -> LoneCloses {
        let end: usize = (last + NEAR).min(text.len());
        let mut lone: Vec<usize> = Vec::new();
        let mut depth: usize = 0;
        // The opening brackets around the first caret, the nearest first, each
        // taken by one closing bracket after it. `None`: there is none left.
        let mut around: Option<usize> = Some(first);
        for bracket in brackets_in(text, language, first..end).filter(|bracket| BRACKETS[bracket.kind].0 == open) {
            match (bracket.is_open, depth) {
                (true, _) => depth += 1,
                (false, 0) => {
                    around = around.and_then(|before| open_before(text, language, before, open));
                    if around.is_none() {
                        lone.push(bracket.at);
                    }
                }
                (false, _) => depth -= 1,
            }
        }
        LoneCloses(lone)
    }

    /// Whether an opening bracket typed at `at` is the one a closing bracket
    /// after it lacks: then it gets no closing one of its own.
    pub(crate) fn has_one_after(&self, at: usize) -> bool {
        self.0.get(self.0.partition_point(|lone| *lone < at)).is_some_and(|lone| *lone < at + NEAR)
    }
}

/// How many carets an edit has when the brackets of the whole text are read at
/// once for them, and not back from each.
const MANY: usize = 64;

/// The opening brackets that the carets of one edit ask for.
pub(crate) struct Openings<'t> {
    text: &'t str,
    language: &'t Language,
    is_many: bool,
    pairs: Option<Pairs>,
}

impl<'t> Openings<'t> {
    /// For an edit of `caret_count` carets.
    pub(crate) fn new(text: &'t str, language: &'t Language, caret_count: usize) -> Openings<'t> {
        Openings { text, language, is_many: caret_count >= MANY, pairs: None }
    }

    /// The opening bracket of the closing one at `close`, for a caret right
    /// before it: `open_before`, but a file that is one line is not read back
    /// from each caret to its start.
    pub(crate) fn of(&mut self, close: usize) -> Option<usize> {
        if self.is_many {
            let pairs: &Pairs = self.pairs.get_or_insert_with(|| Pairs::of(self.text, self.language));
            return pairs.list.binary_search_by_key(&close, |bracket| bracket.at).ok().and_then(|index| pairs.list[index].other);
        }
        let open: char = BRACKETS.iter().find(|(_, mark)| self.text[close..].starts_with(*mark))?.0;
        open_before(self.text, self.language, close, open)
    }
}

/// Every bracket of code in a text, with the one it belongs to. Each kind is
/// matched by itself: in `(a[b)` the round ones are a pair.
pub(crate) struct Pairs {
    list: Vec<Paired>,
}

struct Paired {
    at: usize,
    is_open: bool,
    /// Where the bracket it belongs to is. `None`: it lacks one.
    other: Option<usize>,
    /// The opening bracket that what comes after this one is inside of, its
    /// place in the list.
    around: Option<usize>,
}

impl Pairs {
    pub(crate) fn of(text: &str, language: &Language) -> Pairs {
        let mut list: Vec<Paired> = Vec::new();
        // The opening brackets of each kind that wait for their closing one.
        let mut open: [Vec<usize>; BRACKETS.len()] = Default::default();
        for bracket in brackets_in(text, language, 0..text.len()) {
            let index: usize = list.len();
            let mut other: Option<usize> = None;
            if bracket.is_open {
                open[bracket.kind].push(index);
            } else if let Some(opening) = open[bracket.kind].pop() {
                other = Some(list[opening].at);
                list[opening].other = Some(bracket.at);
            }
            list.push(Paired { at: bracket.at, is_open: bracket.is_open, other, around: open.iter().filter_map(|of_kind| of_kind.last()).max().copied() });
        }
        Pairs { list }
    }

    /// Where the opening bracket is that `at` is inside of.
    pub(crate) fn around(&self, at: usize) -> Option<usize> {
        let before: usize = self.list.partition_point(|bracket| bracket.at < at).checked_sub(1)?;
        self.list[before].around.map(|around| self.list[around].at)
    }

    /// Where the opening bracket is that a place at `at` is inside of once the
    /// bytes `line` stand before it: what those open and close counts.
    ///
    /// Needed for lines that move over another one: in the text as it is, what
    /// the moving lines open lies between the two.
    pub(crate) fn around_after(&self, at: usize, line: &Range<usize>) -> Option<usize> {
        let mut around: Option<usize> = self.around(at);
        let mut opened: Vec<usize> = Vec::new();
        let first: usize = self.list.partition_point(|bracket| bracket.at < line.start);
        for bracket in self.list[first..].iter().take_while(|bracket| bracket.at < line.end) {
            if bracket.is_open {
                opened.push(bracket.at);
            } else if opened.pop().is_none() {
                around = around.and_then(|around| self.around(around));
            }
        }
        opened.pop().or(around)
    }

    /// The pair of brackets at the caret `at`: the one it stands before or
    /// after, else the one it is inside of.
    fn at(&self, at: usize) -> Option<Range<usize>> {
        let next: usize = self.list.partition_point(|bracket| bracket.at < at);
        let before: Option<&Paired> = next.checked_sub(1).map(|index| &self.list[index]);
        let range = |bracket: &Paired| bracket.other.map(|other| bracket.at.min(other)..bracket.at.max(other));
        self.list
            .get(next)
            .filter(|bracket| bracket.at == at)
            .and_then(range)
            .or_else(|| before.filter(|bracket| bracket.at + 1 == at).and_then(range))
            .or_else(|| before.and_then(|bracket| bracket.around).and_then(|around| range(&self.list[around])))
    }
}

impl TextEdit {
    /// The bracket that the caret at `at` stands before, else the one it stands
    /// after, and the one that belongs to it, in the order of the text: what an
    /// editor marks as the caret moves. `None`: it is at no bracket of code, or
    /// the other one is missing or more than 100,000 letters away.
    pub fn brackets_at(&self, at: SourceByte) -> Option<[SourceByte; 2]> {
        let (text, language): (&str, &Language) = (&self.text, self.language);
        let bytes: &[u8] = text.as_bytes();
        let bracket_at = |at: usize| brackets_in(text, language, at..at + 1).next().filter(|_| at < bytes.len());
        let pair_of = |bracket: Bracket| -> Option<[SourceByte; 2]> {
            if !bracket.is_open {
                let open: usize = open_near(text, language, bracket.at, BRACKETS[bracket.kind].0, NEAR)?;
                return Some([SourceByte(open), SourceByte(bracket.at)]);
            }
            let mut depth: usize = 0;
            for other in brackets_in(text, language, bracket.at + 1..(bracket.at + NEAR).min(text.len())).filter(|other| other.kind == bracket.kind) {
                match (other.is_open, depth) {
                    (true, _) => depth += 1,
                    (false, 0) => return Some([SourceByte(bracket.at), SourceByte(other.at)]),
                    (false, _) => depth -= 1,
                }
            }
            None
        };
        let is_bracket = |at: &usize| bytes.get(*at).is_some_and(|byte| BRACKETS.iter().any(|(open, close)| *byte == *open as u8 || *byte == *close as u8));
        let here = Some(at.0).into_iter().chain(at.0.checked_sub(1)).filter(is_bracket);
        here.filter_map(bracket_at).find_map(pair_of)
    }

    /// Each caret goes to the bracket that belongs to the one it is at; from
    /// inside a pair to its closing one, and from outside to the next one.
    pub(crate) fn jump_to_bracket(&mut self) {
        let pairs: Pairs = Pairs::of(&self.text, self.language);
        let carets = self.carets.each(|_, caret| {
            let at: usize = caret.head().0;
            let Some(pair) = pairs.at(at) else {
                let next: Option<&Paired> = pairs.list.get(pairs.list.partition_point(|bracket| bracket.at < at));
                return next.map_or(*caret, |next| Caret::at(SourceByte(next.at)));
            };
            let is_at_close: bool = at == pair.end || at == pair.end + 1;
            Caret::at(SourceByte(if is_at_close { pair.start } else { pair.end }))
        });
        self.put_carets(carets);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::languages::RUST;

    /// Red when a bracket of a string counts, or one kind waits for another.
    #[test]
    fn brackets_find_the_ones_they_belong_to() {
        let pair = |text: &str| {
            let at: usize = text.find('|').expect("a caret");
            Pairs::of(&text.replace('|', ""), &RUST).at(at).map(|pair| (pair.start, pair.end))
        };
        assert_eq!(pair("a|(b)"), Some((1, 3)));
        assert_eq!(pair("a(b)|"), Some((1, 3)));
        assert_eq!(pair("a(b|b[c])"), Some((1, 7)), "inside");
        assert_eq!(pair("a(b[c]d|)"), Some((1, 7)));
        assert_eq!(pair("(a[b|b)"), None, "the nearest one around lacks its pair");
        assert_eq!(pair("a(b|"), None, "no closing one");
        assert_eq!(pair("f(\"(\"|)"), Some((1, 5)), "the second is a letter of a string");
        assert_eq!(open_before("a(b(c)\nd", &RUST, 8, '('), Some(1));
        assert_eq!(open_before("a(b(c)\n// (\nd", &RUST, 13, '('), Some(1));
        assert_eq!(open_before("a(b)\nd", &RUST, 6, '('), None);
    }

    /// Each caret's answer is the one it would get alone.
    #[test]
    fn a_bracket_that_lacks_its_pair_is_found_for_every_caret() {
        let text: &str = "a(b) c) (d) e)\n\")\" f";
        let lone = |first: usize, last: usize| LoneCloses::near(text, &RUST, first, last, '(');
        assert_eq!(lone(0, text.len()).0, [6, 13]);
        let all: LoneCloses = lone(0, text.len());
        for at in 0..=text.len() {
            assert_eq!(all.has_one_after(at), lone(at, at).has_one_after(at), "{at}");
        }
        assert!(all.has_one_after(13) && !all.has_one_after(14));
    }
}
