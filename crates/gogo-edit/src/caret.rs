//! Carets: where typed letters go, and what is selected.

use crate::changes::{Changes, SourceByte};
use crate::rows::RowPlace;
use std::ops::Range;

/// A caret, with what it has selected.
///
/// What it selected first stays selected, whichever way it goes on: a double
/// click takes a word, and a drag from there back over the text before keeps
/// that word. After a plain click that first part is empty, the place
/// clicked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caret {
    /// What was selected first: an empty place, a word, a line.
    first_start: usize,
    first_end: usize,
    head: usize,
    /// A caret at a fold of a long line is in two places on screen: after
    /// the last letter of the upper row, and before the first one of the
    /// lower. This is the upper one.
    is_row_end: bool,
    /// How far across the rows Up and Down keep to, so a caret that goes
    /// over a short line comes back to where it was. `None` until the first
    /// Up or Down.
    pub(crate) wanted_x: Option<f32>,
}

impl Caret {
    /// A caret at `at` with nothing selected.
    pub fn at(at: SourceByte) -> Caret {
        Caret::selecting(at, at)
    }

    /// A caret at `head` with the letters from `anchor` on selected.
    pub fn selecting(anchor: SourceByte, head: SourceByte) -> Caret {
        Caret { first_start: anchor.0, first_end: anchor.0, head: head.0, is_row_end: false, wanted_x: None }
    }

    /// A caret that selected `first` (a word, a line) and then went to
    /// `head`.
    pub(crate) fn selecting_from(first: Range<usize>, head: usize) -> Caret {
        Caret { first_start: first.start, first_end: first.end, head, is_row_end: false, wanted_x: None }
    }

    /// Where the caret is drawn and letters go: one end of what is selected.
    pub fn head(&self) -> SourceByte {
        SourceByte(self.head)
    }

    /// The other end.
    pub fn anchor(&self) -> SourceByte {
        SourceByte(self.anchor_byte())
    }

    fn anchor_byte(&self) -> usize {
        if self.head > self.first_start || self.first_start == self.first_end { self.first_start } else { self.first_end }
    }

    /// What is selected, from its first letter to its last; empty for a
    /// caret alone.
    pub fn range(&self) -> Range<SourceByte> {
        let range: Range<usize> = self.bytes();
        SourceByte(range.start)..SourceByte(range.end)
    }

    pub fn is_empty(&self) -> bool {
        self.head == self.anchor_byte()
    }

    /// Whether the caret at a fold of a long line stands at the end of the
    /// upper row (`TextRows`).
    pub fn is_row_end(&self) -> bool {
        self.is_row_end
    }

    /// Where it stands in the rows of the text.
    pub fn row_place(&self) -> RowPlace {
        RowPlace { at: self.head(), is_row_end: self.is_row_end() }
    }

    /// `range` as bytes.
    pub(crate) fn bytes(&self) -> Range<usize> {
        let anchor: usize = self.anchor_byte();
        anchor.min(self.head)..anchor.max(self.head)
    }

    pub(crate) fn first(&self) -> Range<usize> {
        self.first_start..self.first_end
    }

    /// The caret moved to `to`; with `is_selecting` the letters on the way
    /// are selected.
    pub(crate) fn moved(&self, to: usize, is_selecting: bool) -> Caret {
        if is_selecting { Caret::selecting_from(self.first(), to) } else { Caret::at(SourceByte(to)) }
    }

    pub(crate) fn at_row_end(mut self, is_row_end: bool) -> Caret {
        self.is_row_end = is_row_end;
        self
    }

    pub(crate) fn wanting(mut self, x: Option<f32>) -> Caret {
        self.wanted_x = x;
        self
    }

    /// The caret after an edit it had no part in. Letters put at its place
    /// come before a caret alone, and stay out of a selection.
    pub(crate) fn mapped(&self, changes: &Changes) -> Caret {
        let map = |at: usize, is_after: bool| changes.map(SourceByte(at), is_after).0;
        if self.is_empty() {
            return Caret::at(SourceByte(map(self.head, true)));
        }
        let range: Range<usize> = self.bytes();
        let (start, end) = (map(range.start, true), map(range.end, false));
        let end: usize = end.max(start);
        if self.head == range.start { Caret::selecting(SourceByte(end), SourceByte(start)) } else { Caret::selecting(SourceByte(start), SourceByte(end)) }
    }

    /// Whether both carets stand in the same places, whatever `wanted_x` they
    /// keep.
    pub fn is_same_place(&self, other: &Caret) -> bool {
        self.head == other.head && self.anchor_byte() == other.anchor_byte() && self.first() == other.first() && self.is_row_end == other.is_row_end
    }
}

/// Every caret of a text, in the order of the text; one at least.
#[derive(Clone, Debug)]
pub(crate) struct Carets {
    list: Vec<Caret>,
    /// The first one put, which stays when the others go (Esc).
    main: usize,
    /// The last one added: the next of the same word is looked for after it,
    /// and the view follows it.
    newest: usize,
}

impl Carets {
    pub fn one(caret: Caret) -> Carets {
        Carets { list: vec![caret], main: 0, newest: 0 }
    }

    /// The carets of `list` in any order, at least one: `main` and `newest`
    /// are indexes of it. Those that overlap become one.
    ///
    /// A caret alone is taken in by a selection it touches; two selections
    /// side by side stay two.
    pub fn new(list: Vec<Caret>, main: usize, newest: usize) -> Carets {
        if let [caret] = list[..] {
            return Carets::one(caret);
        }
        let mut order: Vec<(usize, Caret)> = list.into_iter().enumerate().collect();
        order.sort_by_key(|(_, caret)| (caret.bytes().start, caret.bytes().end));
        let mut out: Carets = Carets { list: Vec::with_capacity(order.len()), main: 0, newest: 0 };
        // Which of the carets given the last one kept came from: when two
        // become one, the newest says which end its caret is at.
        let mut kept_from: usize = 0;
        for (from, caret) in order {
            let range: Range<usize> = caret.bytes();
            let joined: Option<Range<usize>> = out.list.last().map(Caret::bytes).filter(|last| if last.is_empty() || range.is_empty() { range.start <= last.end } else { range.start < last.end });
            match joined {
                None => {
                    out.list.push(caret);
                    kept_from = from;
                }
                Some(last) => {
                    let kept: &mut Caret = out.list.last_mut().expect("joined to the last one");
                    let union: Range<usize> = last.start..last.end.max(range.end);
                    if last != range {
                        let leads: &Caret = if from == newest || (from == main && kept_from != newest) { &caret } else { kept };
                        let is_head_first: bool = leads.head < leads.anchor_byte();
                        *kept = if is_head_first { Caret::selecting(SourceByte(union.end), SourceByte(union.start)) } else { Caret::selecting(SourceByte(union.start), SourceByte(union.end)) };
                    }
                    if from == newest || from == main {
                        kept_from = from;
                    }
                }
            }
            let index: usize = out.list.len() - 1;
            if from == main {
                out.main = index;
            }
            if from == newest {
                out.newest = index;
            }
        }
        out
    }

    pub fn as_slice(&self) -> &[Caret] {
        &self.list
    }

    pub fn len(&self) -> usize {
        self.list.len()
    }

    pub fn main(&self) -> &Caret {
        &self.list[self.main]
    }

    pub fn newest(&self) -> &Caret {
        &self.list[self.newest]
    }

    /// Every caret changed by `change`, which gets its index too.
    pub fn each(&self, mut change: impl FnMut(usize, &Caret) -> Caret) -> Carets {
        Carets::new(self.list.iter().enumerate().map(|(index, caret)| change(index, caret)).collect(), self.main, self.newest)
    }

    /// These carets and one more, the newest.
    pub fn with(&self, caret: Caret) -> Carets {
        let mut list: Vec<Caret> = self.list.clone();
        list.push(caret);
        let newest: usize = list.len() - 1;
        Carets::new(list, self.main, newest)
    }

    pub fn is_same_place(&self, other: &Carets) -> bool {
        self.len() == other.len() && self.main == other.main && self.list.iter().zip(&other.list).all(|(a, b)| a.is_same_place(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn caret(anchor: usize, head: usize) -> Caret {
        Caret::selecting(SourceByte(anchor), SourceByte(head))
    }

    #[test]
    fn a_word_stays_selected_when_the_caret_goes_back_over_it() {
        let word = Caret::selecting_from(4..7, 7);
        assert_eq!(word.bytes(), 4..7);
        assert_eq!(word.moved(12, true).bytes(), 4..12);
        let back = word.moved(1, true);
        assert_eq!((back.bytes(), back.anchor().0, back.head().0), (1..7, 7, 1));
    }

    #[test]
    fn carets_that_overlap_become_one() {
        let carets = Carets::new(vec![caret(5, 9), caret(1, 6), caret(20, 20)], 0, 2);
        assert_eq!(carets.as_slice().iter().map(Caret::bytes).collect::<Vec<_>>(), [1..9, 20..20]);
        assert_eq!((carets.main, carets.newest), (0, 1));
        // Side by side they stay two, but a caret alone is taken in.
        assert_eq!(Carets::new(vec![caret(1, 3), caret(3, 5)], 0, 1).len(), 2);
        assert_eq!(Carets::new(vec![caret(1, 3), caret(3, 3)], 0, 1).len(), 1);
    }
}
