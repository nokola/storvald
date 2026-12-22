//! Carets that move: one letter, one word, one row, or by the mouse.

use crate::caret::{Caret, Carets};
use crate::changes::SourceByte;
use crate::edit::TextEdit;
use crate::letters::{self, LetterKind, Word};
use crate::rows::{RowPlace, TextRows};
use std::ops::Range;

/// Where a caret goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Move {
    Left,
    Right,
    /// The start of the word, or of the one before.
    WordLeft,
    /// The end of the word, or of the next one.
    WordRight,
    /// A row up, across from where the caret started.
    Up,
    Down,
    PageUp,
    PageDown,
    /// The first letter of the row that is no space; from there the row's
    /// start. Home.
    RowStart,
    /// End.
    RowEnd,
    TextStart,
    TextEnd,
}

/// What a click selects: a place, a word, a line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SelectBy {
    #[default]
    Letter,
    /// A double click.
    Word,
    /// A triple click.
    Line,
}

/// Where `WordLeft` goes from `at`. `is_alone`: there is one caret.
pub(crate) fn word_left(text: &str, at: usize, is_alone: bool) -> usize {
    // From a line's start on to the end of the line before.
    let at: usize = if letters::is_line_start(text, at) { letters::letter_before(text, at) } else { at };
    let Some(word) = letters::word_before(text, at) else { return letters::line_start(text, at) };
    // Over one mark next to a word: `foo.bar` is two stops, not three. With
    // more carets each stops at it, so they stay side by side.
    let is_mark_by_word: bool = word.kind == LetterKind::Mark && word.range.len() == 1 && text[..word.range.start].chars().next_back().is_some_and(|c| letters::kind_of(c) == LetterKind::Word);
    if is_alone && is_mark_by_word {
        return letters::word_before(text, word.range.start).map_or_else(|| letters::line_start(text, at), |before| before.range.start);
    }
    word.range.start
}

/// Where `WordRight` goes from `at`.
pub(crate) fn word_right(text: &str, at: usize) -> usize {
    let at: usize = if letters::is_line_end(text, at) { letters::next_letter(text, at) } else { at };
    let Some(word) = letters::word_after(text, at) else { return letters::line_end(text, at) };
    let is_mark_by_word: bool = word.kind == LetterKind::Mark && word.range.len() == 1 && text[word.range.end..].chars().next().is_some_and(|c| letters::kind_of(c) == LetterKind::Word);
    let word: Word = if is_mark_by_word { letters::word_after(text, word.range.end).expect("a word starts there") } else { word };
    word.range.end
}

/// A press with Alt while its button is down (`TextEdit::press_added`).
#[derive(Clone, Debug)]
pub struct AddedPress {
    from: RowPlace,
    from_x: f32,
    /// The carets a drag adds a selection to: those before the press, but for
    /// the one it was on.
    others: Carets,
    /// The carets the press alone leaves.
    pressed: Carets,
}

impl TextEdit {
    /// Moves each caret by `to`, and with `is_selecting` selects the letters
    /// on the way.
    pub(crate) fn move_carets(&mut self, to: Move, is_selecting: bool, rows: &mut dyn TextRows) {
        let text: &str = &self.text;
        let is_alone: bool = self.carets.len() == 1;
        let carets: Carets = self.carets.each(|_, caret| {
            let at: usize = caret.head().0;
            // Without Shift a selection is left at one of its ends.
            let leaves: Option<Range<usize>> = (!is_selecting && !caret.is_empty()).then(|| caret.bytes());
            let target: usize = match to {
                Move::Left => leaves.map_or_else(|| letters::letter_before(text, at), |range| range.start),
                Move::Right => leaves.map_or_else(|| letters::next_letter(text, at), |range| range.end),
                Move::WordLeft => word_left(text, at, is_alone),
                Move::WordRight => word_right(text, at),
                Move::TextStart => 0,
                Move::TextEnd => text.len(),
                Move::RowStart => row_start(text, caret, rows),
                Move::RowEnd => {
                    let place: RowPlace = caret.row_place();
                    let (_, end) = rows.row_of(text, place);
                    // At the end of a folded row already: on to the line's.
                    let end: RowPlace = if end == place { RowPlace::new(SourceByte(letters::line_end(text, at))) } else { end };
                    return caret.moved(end.at.0, is_selecting).at_row_end(end.is_row_end);
                }
                Move::Up | Move::PageUp | Move::Down | Move::PageDown => return by_rows(text, caret, to, is_selecting, rows),
            };
            caret.moved(target, is_selecting)
        });
        self.put_carets(carets);
    }

    /// A caret more a row up or down from each, where there is one.
    pub(crate) fn add_carets_by_rows(&mut self, is_down: bool, rows: &mut dyn TextRows) {
        let text: &str = &self.text;
        let mut list: Vec<Caret> = Vec::with_capacity(self.carets.len() * 2);
        let (main, newest) = (self.main_caret(), self.newest_caret());
        let (mut main_index, mut newest_index) = (0, 0);
        for caret in self.carets.as_slice() {
            if caret.is_same_place(&main) {
                main_index = list.len();
            }
            list.push(*caret);
            let step: isize = if is_down { 1 } else { -1 };
            let mut by_row = |at: SourceByte, is_row_end: bool| {
                let from: RowPlace = RowPlace { at, is_row_end };
                let x: f32 = rows.x_of(text, from);
                rows.place_in_row(text, from, step, x)
            };
            if let (Some(head), Some(anchor)) = (by_row(caret.head(), caret.is_row_end()), by_row(caret.anchor(), false)) {
                if caret.is_same_place(&newest) {
                    newest_index = list.len();
                }
                list.push(if caret.is_empty() { Caret::at(head.at) } else { Caret::selecting(anchor.at, head.at) }.at_row_end(head.is_row_end));
            }
        }
        self.put_carets(Carets::new(list, main_index, newest_index));
    }

    /// A press at `place`: one caret there, or with `by` what a double or a
    /// triple click selects. `is_adding` (Alt) keeps the carets there are;
    /// pressed on one of them, it goes away.
    pub fn press(&mut self, place: RowPlace, by: SelectBy, is_adding: bool) {
        let caret: Caret = self.caret_by(place, by);
        if !is_adding {
            self.put_carets(Carets::one(caret));
            self.pressed_by = by;
            return;
        }
        let here: Option<usize> = self.carets.as_slice().iter().position(|old| caret.is_empty() && old.is_same_place(&caret)).filter(|_| self.carets.len() > 1);
        match here {
            Some(index) => {
                let mut list: Vec<Caret> = self.carets.as_slice().to_vec();
                list.remove(index);
                let newest: usize = list.len() - 1;
                self.put_carets(Carets::new(list, 0, newest));
            }
            None => self.put_carets(self.carets.with(caret)),
        }
        self.pressed_by = by;
    }

    /// A press with Alt at `place`, which is `x` across its row: a caret more,
    /// or one less, as `press` with `is_adding`.
    ///
    /// Returns what its drag goes on from (`drag_added`).
    pub fn press_added(&mut self, place: RowPlace, x: f32) -> AddedPress {
        let before: Carets = self.carets.clone();
        let place: RowPlace = self.at_a_letter(place);
        self.press(place, SelectBy::Letter, true);
        let is_one_less: bool = self.carets.len() < before.len();
        AddedPress { from: place, from_x: x, others: if is_one_less { self.carets.clone() } else { before }, pressed: self.carets.clone() }
    }

    /// The drag of `press` is at `to`, `to_x` across its row. In the row of the
    /// press it selects from there, beside the carets there were; in another
    /// row it is a box from the press, alone.
    ///
    /// Needed as one drag for both: people add a word from a row, or take a
    /// column from many.
    ///
    /// Gotcha: the box drops the other carets, so what is typed in it goes to
    /// no caret out of view. Back in the row of the press they are there again.
    pub fn drag_added(&mut self, press: &AddedPress, to: RowPlace, to_x: f32, rows: &mut dyn TextRows) {
        let to: RowPlace = self.at_a_letter(to);
        if rows.row_of(&self.text, press.from).0 != rows.row_of(&self.text, to).0 {
            self.select_box(press.from, press.from_x, to, to_x, rows);
            return;
        }
        // A hand that shakes over one letter is a click still.
        let carets: Carets = if press.from.at == to.at { press.pressed.clone() } else { press.others.with(Caret::selecting(press.from.at, to.at).at_row_end(to.is_row_end)) };
        self.put_carets(carets);
    }

    /// `place`, moved out of a letter of many bytes (an emoji) to its start.
    fn at_a_letter(&self, place: RowPlace) -> RowPlace {
        RowPlace { at: SourceByte(letters::snap(&self.text, place.at.0)), ..place }
    }

    /// The caret pressed last goes on to `place`: a drag, or a click with
    /// Shift. After a double click whole words are selected, after a triple
    /// one whole lines.
    pub fn drag_to(&mut self, place: RowPlace) {
        let by: SelectBy = self.pressed_by;
        let newest: Caret = self.newest_caret();
        let at: usize = letters::snap(&self.text, place.at.0);
        let first: Range<usize> = newest.first();
        let caret: Caret = match by {
            SelectBy::Letter => newest.moved(at, true).at_row_end(place.is_row_end),
            by => {
                let here: Range<usize> = self.caret_by(place, by).bytes();
                // Between words and over marks the drag goes by letters.
                let is_inside: bool = by == SelectBy::Line || (here.start < at && at < here.end && text_is_word(&self.text[here.clone()]));
                let head: usize = if !is_inside { at } else if at < first.start { here.start } else { here.end };
                Caret::selecting_from(first.clone(), if at < first.start { head } else { head.max(first.end) })
            }
        };
        let carets: Carets = self.carets.each(|_, old| if old.is_same_place(&newest) { caret } else { *old });
        self.put_carets(carets);
        self.pressed_by = by;
    }

    fn caret_by(&self, place: RowPlace, by: SelectBy) -> Caret {
        let text: &str = &self.text;
        let at: usize = letters::snap(text, place.at.0);
        let range: Range<usize> = match by {
            SelectBy::Letter => return Caret::at(SourceByte(at)).at_row_end(place.is_row_end),
            SelectBy::Word => letters::word_at(text, at),
            SelectBy::Line => letters::line_start(text, at)..letters::next_line(text, at).unwrap_or(text.len()),
        };
        Caret::selecting_from(range.clone(), range.end)
    }

    /// A box of carets, one a row: from the row of `from` to the row of `to`,
    /// each selecting what is between `from_x` and `to_x` across it. A row
    /// too short for the box gets none.
    pub fn select_box(&mut self, from: RowPlace, from_x: f32, to: RowPlace, to_x: f32, rows: &mut dyn TextRows) {
        let text: &str = &self.text;
        let step: isize = if to.at < from.at { -1 } else { 1 };
        let last_row: (RowPlace, RowPlace) = rows.row_of(text, to);
        let mut list: Vec<Caret> = Vec::new();
        let mut ends: Vec<Caret> = Vec::new();
        let mut row: RowPlace = rows.row_of(text, from).0;
        loop {
            let (start, end) = rows.row_of(text, row);
            let anchor: RowPlace = rows.place_in_row(text, start, 0, from_x).unwrap_or(end);
            let head: RowPlace = rows.place_in_row(text, start, 0, to_x).unwrap_or(end);
            let (anchor_x, head_x) = (rows.x_of(text, anchor), rows.x_of(text, head));
            let is_too_short: bool = if from_x < to_x { anchor_x > to_x || head_x < from_x } else if from_x > to_x { head_x > from_x || anchor_x < to_x } else { false };
            let caret = |head: RowPlace| Caret::selecting(anchor.at, head.at).at_row_end(head.is_row_end);
            if is_too_short { ends.push(Caret::at(end.at).at_row_end(end.is_row_end)) } else { list.push(caret(head)) }
            if start == last_row.0 {
                break;
            }
            match rows.place_in_row(text, start, step, 0.0) {
                Some(next) => row = next,
                None => break,
            }
        }
        // Every row is too short: a caret at the end of each.
        let list: Vec<Caret> = if list.is_empty() { ends } else { list };
        let newest: usize = list.len() - 1;
        self.put_carets(Carets::new(list, 0, newest));
    }
}

/// Whether `word`, letters of one kind, is no marks and no spaces.
fn text_is_word(word: &str) -> bool {
    word.chars().next().is_some_and(|c| letters::kind_of(c) == LetterKind::Word)
}

/// Home: the row's first letter that is no space, and from there its start;
/// in a lower row of a folded line its start, and from there on as in the
/// line's first row.
fn row_start(text: &str, caret: &Caret, rows: &mut dyn TextRows) -> usize {
    let at: usize = caret.head().0;
    let (start, _) = rows.row_of(text, caret.row_place());
    let is_lower_row: bool = !letters::is_line_start(text, start.at.0);
    if is_lower_row && start.at.0 != at {
        return start.at.0;
    }
    let line: usize = if is_lower_row { letters::line_start(text, at) } else { start.at.0 };
    let first: usize = letters::indent_end(text, line);
    if letters::is_line_end(text, first) || first == at { line } else { first }
}

/// A caret moved by rows, kept across from where it started.
fn by_rows(text: &str, caret: &Caret, to: Move, is_selecting: bool, rows: &mut dyn TextRows) -> Caret {
    let count: isize = match to {
        Move::PageUp => -(rows.rows_in_view() as isize),
        Move::PageDown => rows.rows_in_view() as isize,
        Move::Up => -1,
        _ => 1,
    };
    let from: RowPlace = if is_selecting || caret.is_empty() {
        caret.row_place()
    } else {
        let range: Range<usize> = caret.bytes();
        RowPlace::new(SourceByte(if count < 0 { range.start } else { range.end }))
    };
    let x: f32 = caret.wanted_x.unwrap_or_else(|| rows.x_of(text, from));
    // Past the first or the last row: the text's start or end.
    let target: RowPlace = rows.place_in_row(text, from, count, x).unwrap_or(RowPlace::new(SourceByte(if count < 0 { 0 } else { text.len() })));
    let moved: Caret = caret.moved(target.at.0, is_selecting).at_row_end(target.is_row_end);
    // A caret that could go no further forgets where it wanted to be.
    moved.wanting((!moved.is_same_place(caret)).then_some(x))
}
