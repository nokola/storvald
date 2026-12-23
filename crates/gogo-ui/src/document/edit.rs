//! A Document that is typed in (`editable=true`): its text with its carets
//! and its undo (`gogo_edit::TextEdit`), where its rows are, what a key
//! means, and the lines an edit changed read again
//! (docs/todo-richtext.md, RT8.2).
//!
//! Needed apart from the Document that shows a text: none of it is made
//! for a text nobody types in.

use std::cell::RefCell;
use std::iter;
use std::ops::Range;

use gogo_edit::{AddedPress, Caret, Changes, Copied, EditCommand, LineState, Move, RowPlace, SelectBy, TextEdit, TextRows};

use super::pieces::{MOST_WHOLE, piece_end};
use super::{CodeFormats, DocumentView, PressCarets, SelectAsk, SelectUnit, ViewPlace, read_code_line, read_plain_line};
use crate::blocks::{BlockKind, Blocks, SourceByte, SourceMap, number_text};
use crate::field::{CARET_WIDTH, COMPOSED_LINE, CaretPlace, CaretPlaces};
use crate::input::{Key, Mods};
use crate::layout::TextMeasure;
use crate::page::RichId;
use crate::rich::{NO_RICH, RichText};
use crate::syntax::{CodeColors, Syntax};
use crate::units::{Epx, PointEpx, RectEpx};

/// The most places of one frame's edits that are read again one by one; with
/// more the whole text is read.
///
/// Needed because every place moves the letters after it: a letter typed at
/// thousands of carets would move them thousands of times.
const MOST_SPLICES: usize = 64;

/// The most carets in view whose brackets are marked: each one may have the
/// text around it read for its pair.
const MOST_WITH_BRACKETS: usize = 64;

/// The row a caret stands in, for a lay-out that brings it into view: its
/// block, how far across the row the caret is, and where the row is below the
/// block's top.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CaretRow {
    pub(crate) block: usize,
    pub(crate) x: Epx,
    pub(crate) y: Epx,
    pub(crate) h: Epx,
}

/// A Document's text while it is typed in, and what the next frame owes it.
#[derive(Debug)]
pub(crate) struct Editing {
    pub(crate) text: TextEdit,
    /// Changes the Document's highlights know of and its blocks do not yet
    /// (`Runtime::highlight_places` after a key, before the frame).
    pub(crate) unread: Changes,
    /// The caret added last moved by a key: the next frame brings it into
    /// view. A press needs none, it was in view.
    pub(crate) is_reveal_owed: bool,
    /// How many rows the view moves with the carets: Page Down's.
    pub(crate) rows_to_move: isize,
    /// The letters or the carets changed since the last frame marked them.
    pub(crate) is_stale: bool,
    /// A finger selected: two handles show at the selection's ends.
    pub(crate) has_handles: bool,
    /// What the drag of the last press does.
    drag: CaretDrag,
    /// The text's `TextEdit::version` when the Document took the keyboard: at
    /// another one the keyboard leaves a text that changed
    /// (`Runtime::keyboard_left`).
    pub(crate) version_at_focus: u64,
    /// What the main caret selected at the last frame: another one raises
    /// `on:select=`.
    pub(crate) was_selected: (SourceByte, SourceByte),
    /// The carets were drawn at the last frame: the Document has the
    /// keyboard.
    pub(crate) are_carets_shown: bool,
}

/// What a drag does with the carets of a text that is typed in.
#[derive(Clone, Debug)]
enum CaretDrag {
    /// The caret pressed last goes on.
    LastCaret,
    /// A box of carets from this place, which is so far across its row.
    BoxFrom(RowPlace, f32),
    /// A selection more in the row of this press, a box in another.
    AddedOrBox(AddedPress),
}

impl Editing {
    /// `text` to type in, `selected` in it, or its caret at its start.
    pub(crate) fn new(text: String, selected: Option<(SourceByte, SourceByte)>) -> Editing {
        let mut text: TextEdit = TextEdit::new(text);
        if let Some((start, end)) = selected {
            text.set_carets([caret_of(start, end)]);
        }
        let was_selected: (SourceByte, SourceByte) = selected.unwrap_or_default();
        Editing { text, unread: Changes::default(), is_reveal_owed: false, rows_to_move: 0, is_stale: true, has_handles: false, drag: CaretDrag::LastCaret, version_at_focus: 0, was_selected, are_carets_shown: false }
    }

    /// Does `command`. Page Up and Page Down move the view as far as the
    /// caret, so it stays where it is on screen; Ctrl+A and Ctrl+Shift+L
    /// select what is out of view too, and leave the view where it is.
    pub(crate) fn run(&mut self, command: EditCommand, rows: &mut DocumentRows<'_>) {
        match command {
            EditCommand::SelectAll | EditCommand::SelectAllMatches => self.is_reveal_owed = false,
            EditCommand::Move(Move::PageUp) | EditCommand::Select(Move::PageUp) => self.rows_to_move -= rows.rows_in_view() as isize,
            EditCommand::Move(Move::PageDown) | EditCommand::Select(Move::PageDown) => self.rows_to_move += rows.rows_in_view() as isize,
            _ => {}
        }
        self.text.run(command, rows);
    }

    /// Where what the main caret selects starts and ends; both its place
    /// when it selects nothing.
    pub(crate) fn selected(&self) -> (SourceByte, SourceByte) {
        let range: Range<SourceByte> = self.text.main_caret().range();
        (range.start, range.end)
    }

    /// Whether Esc has a selection or carets to take away.
    pub(crate) fn has_selection(&self) -> bool {
        self.text.carets().len() > 1 || !self.text.main_caret().is_empty()
    }
}

/// A caret that selects from `start` to `end`.
pub(crate) fn caret_of(start: SourceByte, end: SourceByte) -> Caret {
    if start == end { Caret::at(start) } else { Caret::selecting(start, end) }
}

thread_local! {
    /// What the last copy or cut from a Document put on the clipboard, and
    /// how it was selected.
    ///
    /// Needed for every page of a program and not a page each, as the
    /// clipboard is one: a line copied in one file comes as a line into
    /// another. Pages live on the window's thread.
    static LAST_COPIED: RefCell<Copied> = RefCell::default();
}

/// Keeps `copied` for the next `paste`.
///
/// Returns its text, for the clipboard.
pub(crate) fn keep_copied(copied: Copied) -> String {
    let text: String = copied.text.clone();
    LAST_COPIED.set(copied);
    text
}

/// Puts the clipboard's `text` at each caret of `edit`.
pub(crate) fn paste(edit: &mut TextEdit, text: &str) {
    LAST_COPIED.with_borrow(|copied| edit.paste(text, Some(copied)));
}

/// What a key does in a Document that is typed in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum EditKey {
    Run(EditCommand),
    Type(char),
}

/// What key `k` with `mods` held does in a Document that is typed in: the
/// keys of VS Code on Windows. `None` for a key it has no use for.
///
/// Ctrl+C, Ctrl+X and Ctrl+V do not come here: the clipboard is the host's
/// (`Input::selected_text`, `Input::paste`). A page's own shortcuts were
/// asked before (TurboDot's `Page::shortcut`).
pub(crate) fn edit_key(k: Key, mods: Mods) -> Option<EditKey> {
    let moves = |to: Move| Some(EditKey::Run(if mods.shift { EditCommand::Select(to) } else { EditCommand::Move(to) }));
    let runs = |command: EditCommand| Some(EditKey::Run(command));
    match k {
        Key::Left => moves(if mods.ctrl { Move::WordLeft } else { Move::Left }),
        Key::Right => moves(if mods.ctrl { Move::WordRight } else { Move::Right }),
        Key::Up | Key::Down => {
            let is_down: bool = k == Key::Down;
            match (mods.ctrl, mods.alt, mods.shift) {
                (true, true, _) => runs(if is_down { EditCommand::AddCaretDown } else { EditCommand::AddCaretUp }),
                (false, true, true) => runs(if is_down { EditCommand::CopyLinesDown } else { EditCommand::CopyLinesUp }),
                (false, true, false) => runs(if is_down { EditCommand::MoveLinesDown } else { EditCommand::MoveLinesUp }),
                (true, false, _) => None,
                (false, false, _) => moves(if is_down { Move::Down } else { Move::Up }),
            }
        }
        Key::PageUp => moves(Move::PageUp),
        Key::PageDown => moves(Move::PageDown),
        Key::Home => moves(if mods.ctrl { Move::TextStart } else { Move::RowStart }),
        Key::End => moves(if mods.ctrl { Move::TextEnd } else { Move::RowEnd }),
        Key::Backspace => runs(EditCommand::Delete(if mods.ctrl { Move::WordLeft } else { Move::Left })),
        Key::Delete => runs(EditCommand::Delete(if mods.ctrl { Move::WordRight } else { Move::Right })),
        Key::Enter => runs(match (mods.ctrl, mods.shift) {
            (true, true) => EditCommand::NewLineOver,
            (true, false) => EditCommand::NewLineUnder,
            (false, _) => EditCommand::NewLine,
        }),
        Key::Tab => runs(EditCommand::Tab),
        Key::TabBack => runs(EditCommand::OutdentLines),
        Key::Char(letter) if mods.ctrl && !mods.alt => runs(match (letter.to_ascii_lowercase(), mods.shift) {
            ('a', false) => EditCommand::SelectAll,
            ('d', false) => EditCommand::AddNextMatch,
            ('k', true) => EditCommand::DeleteLines,
            ('l', false) => EditCommand::SelectLines,
            ('l', true) => EditCommand::SelectAllMatches,
            ('u', false) => EditCommand::UndoCaret,
            ('y', false) | ('z', true) => EditCommand::Redo,
            ('z', false) => EditCommand::Undo,
            (']', false) => EditCommand::IndentLines,
            ('[', false) => EditCommand::OutdentLines,
            // On some keyboards the key needs Shift.
            ('/', _) => EditCommand::ToggleComment,
            ('\\' | '|', true) => EditCommand::JumpToBracket,
            _ => return None,
        }),
        // On a Mac, Option with a letter is another letter.
        Key::Char(letter) if !mods.ctrl && (!mods.alt || cfg!(target_os = "macos")) && !letter.is_control() => Some(EditKey::Type(letter)),
        _ => None,
    }
}

/// Where the rows of a text are as a Document folds it, read a line at a
/// time from the text engine: what Up, Down, Home, End, a press and the
/// carets' places ask.
///
/// Needed from the text itself and not from the blocks shown: a caret goes
/// to lines out of view, and to letters typed since the last frame.
pub(crate) struct DocumentRows<'a> {
    measure: &'a dyn TextMeasure,
    font: Option<&'a str>,
    font_size: Epx,
    /// The width the text folds at.
    width: Epx,
    view_height: Epx,
    /// How wide a caret is.
    caret_width: Epx,
    /// The line that `places` is of, as bytes of the text, with no line end:
    /// of a very long one the piece, as the view cuts it (`pieces`).
    line: Option<(usize, usize)>,
    places: CaretPlaces,
    /// The byte of the text each of `places` is before.
    bytes: Vec<usize>,
    /// Each of `places` is at least as far right as the one before it in its
    /// row, as in every text that reads from left to right.
    is_rising: bool,
    /// The line of the text it is a part of, and where its pieces end; none
    /// when it is not cut.
    whole: (usize, usize),
    ends: Vec<usize>,
    /// The piece of that line read before, as `line`, `places`, `bytes` and
    /// `is_rising` have this one.
    ///
    /// Needed for Down at many places of one line: where a piece ends, they
    /// ask for it and the next one by turns.
    before: (Option<(usize, usize)>, CaretPlaces, Vec<usize>, bool),
}

impl<'a> DocumentRows<'a> {
    pub(crate) fn new(measure: &'a dyn TextMeasure, font: Option<&'a str>, font_size: Epx, width: Epx, view_height: Epx) -> DocumentRows<'a> {
        DocumentRows { measure, font, font_size, width, view_height, caret_width: CARET_WIDTH, line: None, places: CaretPlaces::default(), bytes: Vec::new(), is_rising: true, whole: (0, 0), ends: Vec::new(), before: (None, CaretPlaces::default(), Vec::new(), true) }
    }

    /// These rows in a Document at `zoom`: their carets are as much wider. The
    /// size of the letters is at the zoom already.
    pub(crate) fn zoomed(mut self, zoom: f32) -> DocumentRows<'a> {
        self.caret_width = CARET_WIDTH * zoom;
        self
    }

    /// Whether the line read is a piece that another one follows, and one that
    /// follows another.
    fn is_cut_after(&self) -> bool {
        self.line.is_some_and(|(_, end)| end < self.whole.1)
    }

    fn is_cut_before(&self) -> bool {
        self.line.is_some_and(|(start, _)| start > self.whole.0)
    }

    /// Reads the line of `place` into `places`, when they are another's. Where
    /// two pieces of a line meet, a place at a row's end is in the first.
    ///
    /// Asked about the line read, it looks for no line end: a line of a
    /// megabyte may have a caret at each of its words. So `text` is the same
    /// one at every question.
    fn read_line(&mut self, text: &str, place: RowPlace) {
        let at: usize = place.at.0;
        let is_in_next: bool = !place.is_row_end && self.is_cut_after();
        let is_in_before: bool = place.is_row_end && self.is_cut_before();
        if self.line.is_some_and(|(start, end)| (start..=end).contains(&at) && !(at == end && is_in_next) && !(at == start && is_in_before)) {
            return;
        }
        if self.line.is_none() || self.ends.is_empty() || !(self.whole.0..=self.whole.1).contains(&at) {
            let start: usize = text[..at].rfind('\n').map_or(0, |end| end + 1);
            let end: usize = text[at..].find('\n').map_or(text.len(), |len| at + len);
            let line: &str = &text[start..end];
            let line: &str = line.strip_suffix('\r').unwrap_or(line);
            self.whole = (start, start + line.len());
            self.before.0 = None;
            self.ends.clear();
            if line.len() > MOST_WHOLE {
                let mut to: usize = 0;
                while to < line.len() {
                    to = piece_end(line, to);
                    self.ends.push(start + to);
                }
            }
        }
        let (start, end): (usize, usize) = if self.ends.is_empty() {
            self.whole
        } else {
            let piece: usize = self.ends.partition_point(|end| *end < at || (*end == at && !place.is_row_end)).min(self.ends.len() - 1);
            (piece.checked_sub(1).map_or(self.whole.0, |before| self.ends[before]), self.ends[piece])
        };
        if !self.ends.is_empty() && self.line.is_some_and(|(_, end)| end <= self.whole.1) {
            std::mem::swap(&mut self.line, &mut self.before.0);
            std::mem::swap(&mut self.places, &mut self.before.1);
            std::mem::swap(&mut self.bytes, &mut self.before.2);
            std::mem::swap(&mut self.is_rising, &mut self.before.3);
            if self.line == Some((start, end)) {
                return;
            }
        }
        let line: &str = &text[start..end];
        self.line = Some((start, end));
        self.places.clear();
        self.measure.caret_places(line, self.font_size, self.width, self.font, &mut self.places);
        self.bytes.clear();
        self.bytes.extend(line.char_indices().map(|(byte, _)| start + byte));
        self.bytes.push(start + line.len());
        self.is_rising = self.places.places.is_sorted_by(|place, next| (place.line, place.x) <= (next.line, next.x));
    }

    /// The place of byte `at` in the line read.
    fn index(&self, at: usize) -> usize {
        self.bytes.partition_point(|byte| *byte < at).min(self.bytes.len() - 1)
    }

    /// The row of `place` in the line read, from 0.
    fn row(&self, place: RowPlace) -> u32 {
        let index: usize = self.index(place.at.0);
        match index.checked_sub(1) {
            Some(before) if place.is_row_end => self.places.places[before].line,
            _ => self.places.places[index].line,
        }
    }

    /// How many rows the line read folds into.
    fn row_count(&self) -> u32 {
        (self.places.line_widths.len() as u32).max(1)
    }

    /// The end of row `row` of the line read.
    fn row_end(&self, row: u32) -> RowPlace {
        let next: usize = self.places.places.partition_point(|place| place.line <= row);
        match self.bytes.get(next) {
            Some(byte) => RowPlace { at: SourceByte(*byte), is_row_end: true },
            None => self.last_place(),
        }
    }

    /// The place after the last letter of the line read.
    fn last_place(&self) -> RowPlace {
        RowPlace { at: SourceByte(self.bytes[self.bytes.len() - 1]), is_row_end: self.is_cut_after() }
    }

    /// The place in row `row` of the line read that is nearest to `x`.
    ///
    /// In a row that reads from left to right it looks at the places around `x`
    /// alone. Needed for Down with thousands of carets in rows of 4,000
    /// letters, which do not fold.
    fn nearest(&self, row: u32, x: Epx) -> RowPlace {
        let places: &[CaretPlace] = &self.places.places;
        let mut first: usize = places.partition_point(|place| place.line < row).min(self.bytes.len() - 1);
        if self.is_rising {
            let before: Option<&CaretPlace> = places.partition_point(|place| (place.line, place.x) < (row, x)).checked_sub(1).map(|before| &places[before]).filter(|before| before.line == row);
            first = before.map_or(first, |before| places.partition_point(|place| (place.line, place.x) < (row, before.x)));
        }
        let mut best: (f32, RowPlace) = (f32::INFINITY, RowPlace::new(SourceByte(self.bytes[first])));
        for (place, byte) in places[first..].iter().zip(&self.bytes[first..]).take_while(|(place, _)| place.line == row) {
            let far: f32 = (place.x - x).abs().0;
            if far < best.0 {
                best = (far, RowPlace::new(SourceByte(*byte)));
            } else if self.is_rising && far > best.0 {
                break;
            }
        }
        if best.1.at == self.last_place().at {
            return self.last_place();
        }
        let end: RowPlace = self.row_end(row);
        if end.is_row_end && (self.places.line_widths[row as usize] - x).abs().0 < best.0 {
            return end;
        }
        best.1
    }

    /// From one row's top to the next one's, in a text with a line read.
    fn pitch(&self) -> Epx {
        self.places.pitch.max(Epx(1.0))
    }

    /// The place at `at`, from the top-left of the words of the line that
    /// starts at `line`.
    fn place_at(&mut self, text: &str, line: SourceByte, at: PointEpx) -> RowPlace {
        self.read_line(text, RowPlace::new(line));
        let row: u32 = ((at.y / self.pitch()).floor().max(0.0) as u32).min(self.row_count() - 1);
        self.nearest(row, at.x)
    }

    /// The rectangle of a caret at `place`, from the top-left of its line's
    /// words.
    fn caret_rect(&mut self, text: &str, place: RowPlace) -> RectEpx {
        let x: f32 = self.x_of(text, place);
        let row: u32 = self.row(place);
        RectEpx { x: Epx(x).min((self.width - self.caret_width).max(Epx::ZERO)), y: self.places.pitch * row as f32, w: self.caret_width, h: self.places.line_height }
    }

    /// The row of a caret at `place`, whose line is block `block`.
    fn caret_row(&mut self, text: &str, place: RowPlace, block: usize) -> CaretRow {
        let rect: RectEpx = self.caret_rect(text, place);
        CaretRow { block, x: rect.x, y: rect.y, h: self.pitch() }
    }

    /// How tall `rows` rows are; below 0 for rows up.
    pub(crate) fn rows_height(&mut self, text: &str, rows: isize) -> Epx {
        if self.line.is_none() {
            self.read_line(text, RowPlace::new(SourceByte(0)));
        }
        self.pitch() * rows as f32
    }
}

impl TextRows for DocumentRows<'_> {
    fn x_of(&mut self, text: &str, place: RowPlace) -> f32 {
        self.read_line(text, place);
        let (row, at): (u32, CaretPlace) = (self.row(place), self.places.places[self.index(place.at.0)]);
        if at.line == row { at.x.0 } else { self.places.line_widths[row as usize].0 }
    }

    fn row_of(&mut self, text: &str, place: RowPlace) -> (RowPlace, RowPlace) {
        self.read_line(text, place);
        let row: u32 = self.row(place);
        let first: usize = self.places.places.partition_point(|place| place.line < row).min(self.bytes.len() - 1);
        (RowPlace::new(SourceByte(self.bytes[first])), self.row_end(row))
    }

    fn place_in_row(&mut self, text: &str, place: RowPlace, rows: isize, x: f32) -> Option<RowPlace> {
        self.read_line(text, place);
        let mut row: isize = self.row(place) as isize + rows;
        while row < 0 {
            // The line before, or the piece before of this one: its rows count
            // from its last one up.
            let (start, _): (usize, usize) = self.line?;
            self.read_line(text, RowPlace::new(SourceByte(start.checked_sub(1)?)));
            row += self.row_count() as isize;
        }
        while row >= self.row_count() as isize {
            row -= self.row_count() as isize;
            let (_, end): (usize, usize) = self.line?;
            let next: usize = if self.is_cut_after() { end } else { text[end..].find('\n').map(|len| end + len + 1)? };
            self.read_line(text, RowPlace::new(SourceByte(next)));
        }
        Some(self.nearest(row as u32, Epx(x)))
    }

    fn rows_in_view(&mut self) -> usize {
        let row: Epx = self.rows_height("", 1);
        // One row of the page before stays in view.
        ((self.view_height / row) as usize).saturating_sub(1).max(1)
    }
}

/// Lines an edit changed: the ones that were, and the bytes of the text as
/// it is now that took their place.
struct ChangedLines {
    old: Range<usize>,
    bytes: Range<usize>,
    /// How many lines came.
    count: usize,
    /// Where the line after them was, the pieces of a very long line that stay
    /// as they were among them.
    old_end: usize,
    /// What the line after them starts inside of.
    leaves: LineState,
}

/// How the lines of a text that is typed in are colored.
#[derive(Clone, Copy)]
pub(crate) struct LineLook<'a> {
    pub(crate) syntax: Syntax,
    /// `None` for a text with no colors.
    pub(crate) colors: Option<&'a CodeColors>,
}

impl DocumentView {
    /// Reads the lines `changes` touched again, and puts them in the place
    /// of the old ones: `source` is the text with the changes in it. Every
    /// other line keeps its words, its colors and its height, but for code
    /// after a string that is open now, or is not any more: it gets its
    /// colors again, to the line that starts as it did.
    ///
    /// Needed so a letter typed into a file of a megabyte reads one line.
    ///
    /// Returns false, and changes nothing, when the changes touch so many
    /// places that a read of the whole text is faster.
    pub(crate) fn splice(&mut self, source: &str, changes: &Changes, look: LineLook<'_>, rich_texts: &mut [RichText]) -> bool {
        let mut lines: Vec<ChangedLines> = Vec::new();
        for place in changes.places() {
            // Of a very long line, every piece: where it is cut may change.
            let first: usize = self.sources.whole_line(self.sources.line_of(place.old.start)).start;
            let last: usize = self.sources.whole_line(self.sources.line_of(place.old.end)).end - 1;
            let end: usize = place.new.end.0 + (self.sources.line_start(last + 1).0 - place.old.end.0);
            match lines.last_mut() {
                // Two changes in one line.
                Some(before) if first < before.old.end => {
                    before.old.end = last + 1;
                    before.old_end = last + 1;
                    before.bytes.end = end;
                }
                _ => {
                    if lines.len() == MOST_SPLICES {
                        return false;
                    }
                    let start: usize = place.new.start.0 - (place.old.start.0 - self.sources.line_start(first).0);
                    lines.push(ChangedLines { old: first..last + 1, bytes: start..end, count: 0, old_end: last + 1, leaves: LineState::default() });
                }
            }
        }
        let top: Option<(usize, Epx)> = self.top_of_view();
        // From the last one, so the numbers of the lines before it stay.
        for changed in lines.iter_mut().rev() {
            let starts_in: LineState = self.sources.starts_in(changed.old.start);
            let is_last: bool = changed.old.end == self.sources.line_count();
            let words: &str = &source[changed.bytes.clone()];
            let words: &str = if is_last { words } else { words.strip_suffix('\n').unwrap_or(words) };
            changed.leaves = read_lines(words, changed.bytes.len(), starts_in, look, &mut self.before, &mut self.fresh_sources);
            let new: Range<usize> = self.leave_same_pieces(&mut changed.old);
            changed.count = new.len();
            self.put_lines(changed.old.clone(), new, true, rich_texts);
        }
        self.moved = top.and_then(|(line, was_at)| line_now(&lines, line).map(|line| (line, was_at)));
        // Then, from the first one, the colors of the lines after.
        let (mut by, mut colored_to): (isize, usize) = (0, 0);
        for changed in &lines {
            by += changed.count as isize - changed.old.len() as isize;
            let after: usize = (changed.old_end as isize + by) as usize;
            // Lines that were colored again on the way from the change before
            // are right to their end, and so is the one after them.
            if after > colored_to {
                colored_to = self.color_on(source, after, changed.leaves, look, rich_texts);
            }
        }
        true
    }

    /// Takes out of `old`, the lines an edit touched, the pieces of a very long
    /// line at its start and its end that the lines just read (`before`) have
    /// as they were.
    ///
    /// Needed so a letter typed into a file that is one line lays out the piece
    /// it went into.
    ///
    /// Returns the lines of `before` that come in the place of those left.
    fn leave_same_pieces(&self, old: &mut Range<usize>) -> Range<usize> {
        let count: usize = self.before.len();
        if old.len() == 1 || count == 1 {
            return 0..count;
        }
        // As long in the text too: a `\r` before its end shows nowhere.
        let len = |map: &SourceMap, line: usize| map.line_start(line + 1).0 - map.line_start(line).0;
        let is_same = |was: usize, new: usize| len(&self.sources, was) == len(&self.fresh_sources, new) && self.sources.goes_on(was) == self.fresh_sources.goes_on(new) && self.sources.starts_in(was) == self.fresh_sources.starts_in(new) && self.blocks.is_same_block(was, &self.before, new);
        let most: usize = old.len().min(count);
        let at_start: usize = (0..most).take_while(|index| is_same(old.start + index, *index)).count();
        let at_end: usize = (0..most - at_start).take_while(|back| is_same(old.end - 1 - back, count - 1 - back)).count();
        *old = old.start + at_start..old.end - at_end;
        at_start..count - at_end
    }

    /// Colors the lines from `line` on again, which start inside of `leaves`
    /// now, up to the first that starts as it did.
    ///
    /// Returns that line.
    fn color_on(&mut self, source: &str, line: usize, mut leaves: LineState, look: LineLook<'_>, rich_texts: &mut [RichText]) -> usize {
        let Some(mut formats) = look.colors.map(CodeFormats::new) else { return line };
        let count: usize = self.sources.line_count();
        let start: usize = self.sources.line_start(line).0;
        let mut end: usize = line;
        while end < count && self.sources.starts_in(end) != leaves {
            if end == line {
                self.before.clear();
                self.fresh_sources.clear();
            }
            let at: usize = self.sources.line_start(end).0;
            let next: usize = self.sources.whole_line(end).end;
            let words: &str = &source[at..self.sources.line_start(next).0];
            let words: &str = words.strip_suffix('\n').unwrap_or(words);
            read_code_line(words.strip_suffix('\r').unwrap_or(words), at - start, look.syntax, &mut formats, &mut leaves, &mut self.before, &mut self.fresh_sources);
            end = next;
        }
        if end > line {
            self.fresh_sources.end(self.before.letters().len(), self.sources.line_start(end).0 - start);
            self.put_lines(line..end, 0..end - line, false, rich_texts);
        }
        end
    }

    /// The line at the top of the view, and where it was: when a change
    /// above moves it, the view goes with it (`moved`). `None` for a text
    /// not laid out since it was read, or at its start.
    fn top_of_view(&self) -> Option<(usize, Epx)> {
        if self.is_read || self.tops_from <= self.blocks.len() || self.scroll <= self.text_top {
            return self.moved;
        }
        let top: usize = self.block_at(self.scroll - self.text_top);
        Some((top, self.tops[top]))
    }

    /// Puts the lines `new` of those read into `before` and `fresh_sources` in
    /// the place of the lines `old`. `are_words_new`: their words changed, and
    /// so may their heights; else their colors alone did.
    fn put_lines(&mut self, old: Range<usize>, new: Range<usize>, are_words_new: bool, rich_texts: &mut [RichText]) {
        let count: usize = new.len();
        self.blocks.splice_lines(old.clone(), &self.before, new.clone());
        self.sources.splice_lines(old.clone(), &self.fresh_sources, new);
        self.is_spliced = true;
        if are_words_new {
            // A line is as tall as the one in its place was, until it is laid
            // out: a letter typed moves nothing.
            let kept: usize = old.start + old.len().min(count);
            self.is_laid_out[old.start..kept].fill(false);
            if count > old.len() {
                let more: Range<usize> = kept..old.start + count;
                self.is_laid_out.splice(kept..kept, more.clone().map(|_| false));
                let guesses: Vec<Epx> = more.map(|line| self.guess_line(line)).collect();
                self.heights.splice(kept..kept, guesses);
            } else if count < old.len() {
                self.is_laid_out.drain(kept..old.end);
                self.heights.drain(kept..old.end);
            }
            if !self.widths.is_empty() {
                if count != old.len() {
                    self.widths.splice(kept..old.end, (kept..old.start + count).map(|_| Epx::ZERO));
                    if self.widest.0 >= old.end {
                        self.widest.0 = self.widest.0 + count - old.len();
                    } else if self.widest.0 >= kept {
                        self.is_widest_owed = true;
                    }
                }
                for line in old.start..old.start + count {
                    self.note_width(line, self.guess_width(line));
                }
            }
            if count != old.len() {
                self.tops.resize(self.blocks.len() + 1, Epx::ZERO);
                self.tops_from = self.tops_from.min(kept);
            }
        }
        // The lines shown: theirs are written again, and those after them
        // keep their words under another number.
        let (free, sources): (&mut Vec<RichId>, &SourceMap) = (&mut self.free, &self.sources);
        self.shown.retain_mut(|shown| {
            let line: usize = shown.index as usize;
            if old.contains(&line) {
                free.extend([shown.rich, shown.marker].into_iter().filter(|rich| *rich != NO_RICH));
                return false;
            }
            if line >= old.end && count != old.len() {
                shown.index = (line - old.len() + count) as u32;
                if shown.marker != NO_RICH
                    && let Some(number) = sources.number_of(shown.index as usize)
                {
                    let out: &mut RichText = &mut rich_texts[shown.marker.index()];
                    out.clear();
                    out.push(number_text(number as u64, &mut [0; 24]));
                }
            }
            true
        });
    }

    /// Line `line`'s height guessed from its letters, for the last lay-out's
    /// measures (`guess`).
    fn guess_line(&self, line: usize) -> Epx {
        if !self.widths.is_empty() {
            return self.row_height;
        }
        let size: Epx = self.measure.font_size;
        let per_line: usize = (self.measure.words_width(BlockKind::Line) / (size * super::GUESS_LETTER_EM).max(Epx(0.1))).floor().max(1.0) as usize;
        let letters: usize = self.blocks.letters_end(line) - self.blocks.letters_start(line);
        size * super::GUESS_LINE_EM * letters.div_ceil(per_line).max(1) as f32
    }

    /// Carries out what presses and drags asked of the carets of `editing`,
    /// in their order, on the lines as they were shown.
    pub(crate) fn press_carets(&mut self, asks: &[SelectAsk], editing: &mut Editing, rows: &mut DocumentRows<'_>) {
        self.fix_tops();
        let edit: &mut TextEdit = &mut editing.text;
        for ask in asks {
            match *ask {
                SelectAsk::Press { at, unit, is_extending, has_handles, carets } => {
                    let (place, x): (RowPlace, f32) = self.caret_under(at, edit.text(), rows);
                    let by: SelectBy = match unit {
                        SelectUnit::Letter => SelectBy::Letter,
                        SelectUnit::Word => SelectBy::Word,
                        SelectUnit::Block => SelectBy::Line,
                    };
                    editing.has_handles = has_handles;
                    editing.drag = CaretDrag::LastCaret;
                    match carets {
                        PressCarets::Box => {
                            let from: RowPlace = RowPlace::new(edit.newest_caret().anchor());
                            let from_x: f32 = rows.x_of(edit.text(), from);
                            editing.drag = CaretDrag::BoxFrom(from, from_x);
                            edit.select_box(from, from_x, place, x, rows);
                        }
                        PressCarets::AnotherOrBox if unit == SelectUnit::Letter => editing.drag = CaretDrag::AddedOrBox(edit.press_added(place, x)),
                        // A double click's drag goes by words, a box by
                        // letters: words are added over every row.
                        PressCarets::AnotherOrBox | PressCarets::Another => edit.press(place, by, true),
                        PressCarets::One if is_extending => edit.drag_to(place),
                        PressCarets::One => edit.press(place, by, false),
                    }
                }
                SelectAsk::Drag { at } => {
                    let (place, x): (RowPlace, f32) = self.caret_under(at, edit.text(), rows);
                    match &editing.drag {
                        CaretDrag::LastCaret => edit.drag_to(place),
                        CaretDrag::BoxFrom(from, from_x) => edit.select_box(*from, *from_x, place, x, rows),
                        CaretDrag::AddedOrBox(press) => edit.drag_added(press, place, x, rows),
                    }
                }
                SelectAsk::Grab { is_end } => {
                    let range: Range<SourceByte> = edit.main_caret().range();
                    edit.set_carets([if is_end { caret_of(range.start, range.end) } else { caret_of(range.end, range.start) }]);
                }
                SelectAsk::All => edit.run(EditCommand::SelectAll, rows),
                SelectAsk::Drop => edit.run(EditCommand::OneCaret, rows),
                SelectAsk::Menu { at } => {
                    let (place, _): (RowPlace, f32) = self.caret_under(at, edit.text(), rows);
                    let is_selected: bool = edit.carets().iter().map(Caret::range).any(|range| range.start < range.end && range.start <= place.at && place.at <= range.end);
                    if !is_selected {
                        editing.drag = CaretDrag::LastCaret;
                        edit.press(place, SelectBy::Letter, false);
                    }
                }
                SelectAsk::Places { start, end } => edit.set_carets([caret_of(start, end)]),
            }
        }
        editing.is_stale = true;
    }

    /// The place in `text` nearest to `point`, in the Document's own space,
    /// and how far across its row the point is. A point above or below the
    /// view is at its edge: a drag past it scrolls.
    fn caret_under(&self, point: PointEpx, text: &str, rows: &mut DocumentRows<'_>) -> (RowPlace, f32) {
        let point: PointEpx = self.text_point(point);
        let top: Epx = self.scroll - self.text_top;
        let y: Epx = point.y.min(top + self.view_height - Epx(1.0)).max(top).max(Epx::ZERO);
        let line: usize = self.block_at(y);
        (rows.place_at(text, self.sources.line_start(line), PointEpx { x: point.x, y: y - self.tops[line] }), point.x.0)
    }

    /// The block that `place` is in. Where two pieces of a very long line meet,
    /// a place at a row's end is in the first.
    fn block_of(&self, place: RowPlace) -> usize {
        let line: usize = self.sources.line_of(place.at);
        if place.is_row_end && self.sources.goes_on(line) && self.sources.line_start(line) == place.at { line - 1 } else { line }
    }

    /// The row of the caret of `edit` added last, for the next lay-out to
    /// bring into view.
    pub(crate) fn caret_row(&self, edit: &TextEdit, rows: &mut DocumentRows<'_>) -> CaretRow {
        let caret: Caret = edit.newest_caret();
        rows.caret_row(edit.text(), caret.row_place(), self.block_of(caret.row_place()))
    }

    /// How far across line `line`, which does not fold, the letters from one to
    /// another start and end; `letters` as the blocks' letters are counted.
    pub(super) fn letters_across(&self, line: usize, letters: (usize, usize), at: &ViewPlace<'_>, text: &dyn TextMeasure) -> (Epx, Epx) {
        let (start, end): (usize, usize) = (self.blocks.letters_start(line), self.blocks.letters_end(line));
        let words: &str = &self.blocks.letters()[start..end];
        let mut rows: DocumentRows<'_> = DocumentRows::new(text, at.font, at.measure.font_size, at.measure.words_width(BlockKind::Line), at.view_height);
        let mut across = |letter: usize| Epx(rows.x_of(words, RowPlace::new(SourceByte(letter.clamp(start, end) - start))));
        (across(letters.0), across(letters.1))
    }

    /// Where a caret at `place` of `text`, the Document's, shows, in the
    /// Document's own space by the last lay-out. `font`: the Document's, by
    /// its key. `None` when its line is not among those shown.
    pub(crate) fn place_rect(&self, text: &str, place: SourceByte, font: Option<&str>, measure: &dyn TextMeasure) -> Option<RectEpx> {
        let place: RowPlace = RowPlace::new(place);
        let line: usize = self.block_of(place);
        let words: RectEpx = self.shown.iter().find(|shown| shown.index as usize == line)?.words;
        let mut rows: DocumentRows<'_> = DocumentRows::new(measure, font, self.measure.font_size, self.measure.words_width(BlockKind::Line), Epx::ZERO).zoomed(self.measure.zoom);
        let rect: RectEpx = rows.caret_rect(text, place);
        let origin: PointEpx = self.text_place();
        Some(RectEpx { x: origin.x + words.x + rect.x, y: origin.y + words.y + rect.y, ..rect })
    }

    /// Marks what the carets of `editing` select in the lines shown, and
    /// places the carets and the line under the letters being composed. The
    /// carets show when `are_carets_shown`.
    ///
    /// Needed after each lay-out that changed the lines shown, the letters or
    /// the carets.
    pub(crate) fn show_carets(&mut self, editing: &mut Editing, are_carets_shown: bool, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure) {
        editing.is_stale = false;
        editing.are_carets_shown = are_carets_shown;
        self.carets.clear();
        self.brackets.clear();
        self.composed.clear();
        self.newest_caret = None;
        let edit: &TextEdit = &editing.text;
        let lines: Range<usize> = match (self.shown.first(), self.shown.last()) {
            (Some(first), Some(last)) => first.index as usize..last.index as usize + 1,
            _ => 0..0,
        };
        // The carets that show: of thousands, a view's.
        let (from, to): (SourceByte, SourceByte) = (self.sources.line_start(lines.start), self.sources.line_start(lines.end));
        let carets: &[Caret] = edit.carets();
        let carets: &[Caret] = &carets[carets.partition_point(|caret| caret.range().end < from)..];
        let carets: &[Caret] = &carets[..carets.partition_point(|caret| caret.range().start <= to)];
        let breaks: Vec<(SourceByte, SourceByte)> = carets.iter().filter(|caret| !caret.is_empty()).map(|caret| (caret.range().start, caret.range().end)).collect();
        let selected: Vec<(usize, usize)> = breaks.iter().map(|(start, end)| (self.sources.words_at(*start), self.sources.words_at(*end))).filter(|(start, end)| start < end).collect();
        self.mark(&selected, &breaks, editing.has_handles, at, rich_texts, text);
        self.caret_lines.clear();
        for caret in carets {
            let whole: Range<usize> = self.sources.whole_line(self.block_of(caret.row_place()));
            // Two carets may be on one line.
            let first: usize = self.caret_lines.last().map_or(0, |last| *last as usize + 1).max(whole.start).max(lines.start);
            self.caret_lines.extend((first..whole.end.min(lines.end)).map(|line| line as u32));
        }
        if are_carets_shown {
            let mut rows: DocumentRows<'_> = DocumentRows::new(text, at.font, at.measure.font_size, at.measure.words_width(BlockKind::Line), at.view_height).zoomed(at.measure.zoom);
            let newest: Caret = edit.newest_caret();
            for caret in carets {
                let line: usize = self.block_of(caret.row_place());
                let Some(shown) = line.checked_sub(lines.start).and_then(|place| self.shown.get(place)) else { continue };
                let rect: RectEpx = rows.caret_rect(edit.text(), caret.row_place());
                let rect: RectEpx = RectEpx { x: shown.words.x + rect.x, y: shown.words.y + rect.y, ..rect };
                self.carets.push(rect);
                if caret.is_same_place(&newest) {
                    self.newest_caret = Some(rect);
                    self.newest_caret_row = Some(rows.caret_row(edit.text(), caret.row_place(), line));
                }
            }
        }
        if are_carets_shown && carets.len() <= MOST_WITH_BRACKETS {
            let mut brackets: Vec<RectEpx> = std::mem::take(&mut self.brackets);
            let mut places: Vec<SourceByte> = carets.iter().filter(|caret| caret.is_empty()).filter_map(|caret| edit.brackets_at(caret.head())).flatten().collect();
            // Two carets may be at one pair.
            places.sort_unstable();
            places.dedup();
            for place in places {
                self.letter_rects(place..SourceByte(place.0 + 1), at, rich_texts, text, &mut brackets);
            }
            self.brackets = brackets;
        }
        if let Some(composed) = edit.composed() {
            let mut rects: Vec<RectEpx> = std::mem::take(&mut self.composed);
            self.letter_rects(composed, at, rich_texts, text, &mut rects);
            let line: Epx = COMPOSED_LINE * at.measure.zoom;
            for rect in &mut rects {
                *rect = RectEpx { y: rect.bottom() - line, h: line, ..*rect };
            }
            self.composed = rects;
        }
    }

    /// Adds the rectangles of the letters `range`, all of one line, from the
    /// text's top-left, to `out`: one for each row they are in, none when their
    /// line does not show.
    pub(super) fn letter_rects(&self, range: Range<SourceByte>, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure, out: &mut Vec<RectEpx>) {
        let (from, to): (usize, usize) = (self.sources.words_at(range.start), self.sources.words_at(range.end));
        let first: usize = self.shown.partition_point(|shown| self.blocks.letters_end(shown.index as usize) <= from);
        // More than one where the line is cut in the middle of them.
        for shown in self.shown[first..].iter().take_while(|shown| self.blocks.letters_start(shown.index as usize) < to) {
            let (start, end): (usize, usize) = (self.blocks.letters_start(shown.index as usize), self.blocks.letters_end(shown.index as usize));
            let before: usize = out.len();
            self.range_rects(shown, iter::once((from.max(start) - start, to.min(end) - start)), at, rich_texts, text, out);
            for rect in &mut out[before..] {
                *rect = RectEpx { x: shown.words.x + rect.x, y: shown.words.y + rect.y, ..*rect };
            }
        }
    }
}

/// Where line `line` is after `lines` changed; `None` for one of them.
fn line_now(lines: &[ChangedLines], line: usize) -> Option<usize> {
    let mut now: isize = line as isize;
    for changed in lines {
        if changed.old.contains(&line) {
            return None;
        }
        if changed.old.end <= line {
            now += changed.count as isize - changed.old.len() as isize;
        }
    }
    Some(now as usize)
}

/// Reads `words`, whole lines with no line end after the last one, into
/// `out`, a block a line (or a piece of one), and where they came from into
/// `sources`: places from 0, `len` in all with that last line end. Both are
/// emptied first.
///
/// Returns what the line after them starts inside of.
fn read_lines(words: &str, len: usize, mut starts_in: LineState, look: LineLook<'_>, out: &mut Blocks, sources: &mut SourceMap) -> LineState {
    out.clear();
    sources.clear();
    let mut at: usize = 0;
    let mut formats: Option<CodeFormats<'_>> = look.colors.map(CodeFormats::new);
    for raw in words.split('\n') {
        let line: &str = raw.strip_suffix('\r').unwrap_or(raw);
        match &mut formats {
            Some(formats) => read_code_line(line, at, look.syntax, formats, &mut starts_in, out, sources),
            None => read_plain_line(line, at, out, sources),
        }
        at += raw.len() + 1;
    }
    sources.end(out.letters().len(), len);
    starts_in
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::document::Measure;
    use crate::layout::FixedAdvance;
    use crate::page::{Color_Straight_Srgb_4xU8_RGBA, NO_STR, NodeId};
    use crate::rich::FormatId;

    /// The place nearest to an `x` is the one a look at each place of the row
    /// finds: in one row, in rows that fold, with places one over another, and
    /// left of, between and right of them.
    ///
    /// Red when a click or Down goes to another letter than the one under it.
    #[test]
    fn the_nearest_place_is_the_one_a_look_at_each_finds() {
        for (text, width) in [("", 300.0), ("a", 300.0), ("some words of one row", 1.0e7), ("some words that go on in more rows than one", 90.0)] {
            let mut rows: DocumentRows<'_> = DocumentRows::new(&FixedAdvance, None, Epx(20.0), Epx(width), Epx(120.0));
            rows.read_line(text, RowPlace::new(SourceByte(0)));
            // As a mark over a letter has: no room of its own.
            if let [.., before, last] = &mut rows.places.places[..] {
                last.x = if last.line == before.line { before.x } else { last.x };
            }
            for row in 0..rows.row_count() {
                for tenth in -30..3_000 {
                    let x: Epx = Epx(tenth as f32 / 10.0);
                    rows.is_rising = true;
                    let found: RowPlace = rows.nearest(row, x);
                    rows.is_rising = false;
                    assert_eq!(found, rows.nearest(row, x), "{x:?} in row {row} of {text:?}");
                }
            }
        }
    }

    /// Numbers that look random and are the same in every run.
    struct Numbers(u64);

    impl Numbers {
        fn below(&mut self, end: usize) -> usize {
            self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
            (self.0 >> 33) as usize % end.max(1)
        }
    }

    /// A view of `text`, laid out 200 wide and 120 tall at `scroll`.
    struct Laid {
        view: DocumentView,
        rich_texts: Vec<RichText>,
        syntax: Syntax,
        colors: CodeColors,
    }

    impl Laid {
        fn new(text: &str, syntax: Syntax) -> Laid {
            let mut laid: Laid = Laid { view: DocumentView::new(NodeId::from_index(0)), rich_texts: Vec::new(), syntax, colors: CodeColors::new(Color_Straight_Srgb_4xU8_RGBA::opaque(0x202020)) };
            laid.read(text);
            laid.lay_out(Epx::ZERO);
            laid
        }

        fn read(&mut self, text: &str) {
            let (blocks, sources): (&mut Blocks, &mut SourceMap) = self.view.start_read();
            crate::document::read_code(text, self.syntax, &self.colors, usize::MAX, blocks, sources);
            self.view.end_read();
        }

        fn at(scroll: Epx) -> ViewPlace<'static> {
            ViewPlace {
                measure: Measure { width: Epx(200.0), font_size: Epx(20.0), font: NO_STR, spacing: Epx(15.0), code_pad: Epx(8.0), rule_height: Epx(1.0), list_indent: Epx(32.0), table_pad: Epx(7.0), zoom: 1.0 },
                task_checks: &[],
                font: None,
                bullet: "•",
                caret: None,
                moves_by: Epx::ZERO,
                folder: None,
                view_width: Epx(300.0),
                view_height: Epx(120.0),
                keeps_at: PointEpx::ZERO,
                scroll: PointEpx { x: Epx::ZERO, y: scroll },
                scrolls_past_end: false,
                text_top: Epx::ZERO,
                is_numbered: true,
            }
        }

        fn lay_out(&mut self, scroll: Epx) {
            let (mut scratch, mut found): (RichText, Vec<(FormatId, RectEpx)>) = (RichText::new(), Vec::new());
            self.view.lay_out(&Laid::at(scroll), &FixedAdvance, &mut self.rich_texts, &mut scratch, &mut found);
        }

        /// Every line: its letters and their colors, where it starts in the
        /// text, and what it starts inside of.
        #[allow(clippy::type_complexity)]
        fn lines(&self) -> Vec<(String, Vec<(usize, Option<Color_Straight_Srgb_4xU8_RGBA>)>, usize, LineState)> {
            let blocks: &Blocks = &self.view.blocks;
            (0..blocks.len())
                .map(|line| {
                    let (_, rich) = blocks.block(line);
                    let runs: Vec<(usize, Option<Color_Straight_Srgb_4xU8_RGBA>)> = rich.runs().iter().map(|run| (run.len as usize, rich.format(run.format).color)).collect();
                    (rich.text().to_string(), runs, self.view.sources.line_start(line).0, self.view.sources.starts_in(line))
                })
                .collect()
        }

        /// What shows: each line's number, its words and where they are.
        fn shown(&self) -> Vec<(String, String, RectEpx)> {
            let text = |rich: RichId| if rich == NO_RICH { String::new() } else { self.rich_texts[rich.index()].text().to_string() };
            self.view.shown.iter().map(|shown| (text(shown.marker), text(shown.rich), shown.words)).collect()
        }
    }

    /// Edits at random places of a file of code, some of which open or close
    /// a string or a comment of many lines, a script in a page, a block of
    /// code in Markdown: after each, the lines read again in their places are
    /// the ones a read of the whole text gives, with the same colors, and
    /// what shows is the same.
    ///
    /// Red when an edit leaves a line's letters, its place in the text, its
    /// number or its color as they were.
    #[test]
    fn an_edit_reads_the_lines_a_whole_read_gives() {
        const PIECES: [&str; 20] = ["a", "\n", "Label x text=\"Go\"", "\"\"\"", "\r\n", "", "", "  ", "// note\n", "é", "\n\n\n", "a long line that is folded into rows of its own\n", "/*", "*/", "<script>", "</script>", "<<a\n", "\na\n", "\n```rust\n", "\n```\n"];
        use gogo_edit::languages::{HTML, MARKDOWN, RUST, SHELL};
        const SYNTAXES: [Syntax; 6] = [Syntax::None, Syntax::Gogo, Syntax::Language(&RUST), Syntax::Language(&HTML), Syntax::Language(&MARKDOWN), Syntax::Language(&SHELL)];
        for seed in 0..300 {
            let mut numbers: Numbers = Numbers(seed);
            let syntax: Syntax = SYNTAXES[seed as usize % SYNTAXES.len()];
            let mut start: String = (0..numbers.below(30)).map(|_| PIECES[numbers.below(PIECES.len())]).collect();
            // A line so long that the view cuts it.
            if seed % 10 == 0 {
                start.insert_str(0, &"{\"a\":[1,22,333],\"b\":\"c d\"},".repeat(300 + numbers.below(500)));
            }
            let mut edit: TextEdit = TextEdit::new(start);
            let mut laid: Laid = Laid::new(edit.text(), syntax);
            for step in 0..12 {
                // One edit, or a few at once, as many carets make.
                let mut places: Vec<(Range<SourceByte>, &str)> = Vec::new();
                let mut from: usize = 0;
                for _ in 0..1 + numbers.below(4) {
                    let text: &str = edit.text();
                    let snap = |at: usize| (0..=at.min(text.len())).rev().find(|at| text.is_char_boundary(*at)).unwrap_or(0);
                    let start: usize = snap(from + numbers.below(text.len() + 1 - from.min(text.len()))).max(from);
                    let end: usize = snap(start + numbers.below(9)).max(start);
                    places.push((SourceByte(start)..SourceByte(end), PIECES[numbers.below(PIECES.len())]));
                    from = end;
                }
                edit.edit(places).expect("places in order, at letters");
                let look: LineLook<'_> = LineLook { syntax, colors: (syntax != Syntax::None).then_some(&laid.colors) };
                let changes: Changes = edit.take_changes();
                assert!(changes.is_empty() || laid.view.splice(edit.text(), &changes, look, &mut laid.rich_texts));
                let scroll: Epx = Epx(numbers.below(200) as f32);
                laid.lay_out(scroll);
                let whole: Laid = {
                    let mut whole: Laid = Laid::new(edit.text(), syntax);
                    whole.lay_out(laid.view.scroll);
                    whole
                };
                let about: String = format!("seed {seed}, step {step}, text {:?}", edit.text());
                for (line, (mine, right)) in laid.lines().iter().zip(&whole.lines()).enumerate() {
                    assert_eq!(mine, right, "line {line}, {about}");
                }
                assert_eq!(laid.lines().len(), whole.lines().len(), "{about}");
                assert_eq!(laid.view.sources.source_len(), edit.text().len(), "{about}");
                assert_eq!((laid.view.heights.len(), laid.view.is_laid_out.len(), laid.view.tops.len()), (whole.view.heights.len(), whole.view.is_laid_out.len(), whole.view.tops.len()), "{about}");
                let words = |laid: &Laid| laid.shown().into_iter().map(|(number, words, _)| (number, words)).collect::<Vec<_>>();
                let (mine, others) = (words(&laid), words(&whole));
                // The guessed heights above differ: the same lines, but for
                // one more or less at the view's edges.
                let common: Option<usize> = mine.first().and_then(|first| others.iter().position(|other| other == first));
                if let Some(common) = common {
                    let count: usize = mine.len().min(others.len() - common);
                    assert_eq!(mine[..count], others[common..common + count], "{about}");
                }
                for (shown, (number, words)) in laid.view.shown.iter().zip(&mine) {
                    let (index, sources): (usize, &SourceMap) = (shown.index as usize, &whole.view.sources);
                    let is_right: bool = if sources.goes_on(index) { number.is_empty() } else { number.parse::<usize>().expect("a line's number") == 1 + edit.text()[..sources.line_start(index).0].matches('\n').count() };
                    assert!(is_right, "{number:?}: {about}");
                    assert_eq!(*words, whole.view.blocks.block(index).1.text(), "{about}");
                }
            }
        }
    }

    /// A letter typed into a file lays out its own line, and no line under
    /// it moves.
    ///
    /// Red when an edit lays out or measures another line, or takes the
    /// height a line had.
    #[test]
    fn a_letter_typed_keeps_every_other_line() {
        let text: String = (0..1000).map(|line| format!("Label l{line} x=1\n")).collect();
        let mut edit: TextEdit = TextEdit::new(text);
        let mut laid: Laid = Laid::new(edit.text(), Syntax::Gogo);
        let laid_out: usize = laid.view.is_laid_out.iter().filter(|is_laid_out| **is_laid_out).count();
        let riches: Vec<RichId> = laid.view.shown.iter().map(|shown| shown.rich).collect();
        edit.set_carets([Caret::at(SourceByte(19))]);
        edit.type_text("x");
        let changes: Changes = edit.take_changes();
        let look: LineLook<'_> = LineLook { syntax: Syntax::Gogo, colors: Some(&laid.colors) };
        assert!(laid.view.splice(edit.text(), &changes, look, &mut laid.rich_texts));
        assert_eq!(laid.view.is_laid_out.iter().filter(|is_laid_out| **is_laid_out).count(), laid_out - 1, "the line typed in is owed a lay-out");
        assert!(laid.view.tops_from > laid.view.blocks.len(), "nothing under it moved");
        laid.lay_out(Epx::ZERO);
        assert_eq!(laid.view.is_laid_out.iter().filter(|is_laid_out| **is_laid_out).count(), laid_out);
        let written: Vec<usize> = laid.view.shown.iter().zip(&riches).filter(|(shown, rich)| shown.rich != **rich).map(|(shown, _)| shown.index as usize).collect();
        assert!(written.iter().all(|line| *line == 1), "each other line shown keeps its rich text: {written:?}");
        assert_eq!(laid.shown()[1].1, "Label xl1 x=1", "{:?}", laid.shown());
    }

    /// A letter typed into a line of 200,000 letters lays out the piece it went
    /// into, and the other pieces stay.
    ///
    /// Red when an edit of a file that is one line lays out all of it.
    #[test]
    fn a_letter_typed_into_a_very_long_line_keeps_its_other_pieces() {
        let text: String = (0..20_000).map(|word| format!("{},", word * 7919 % 100_003)).collect();
        let mut edit: TextEdit = TextEdit::new(text);
        let mut laid: Laid = Laid::new(edit.text(), Syntax::None);
        let pieces: usize = laid.view.blocks.len();
        assert!(pieces > 20, "{pieces}");
        laid.view.is_laid_out.fill(true);
        let mut owed: usize = 0;
        for at in (1000..101_000).step_by(1000) {
            edit.set_carets([Caret::at(SourceByte(at))]);
            edit.type_text("x");
            let changes: Changes = edit.take_changes();
            assert!(laid.view.splice(edit.text(), &changes, LineLook { syntax: Syntax::None, colors: None }, &mut laid.rich_texts));
            owed += laid.view.is_laid_out.iter().filter(|is_laid_out| !**is_laid_out).count();
            laid.view.is_laid_out.fill(true);
        }
        assert!(owed < 100 * 8, "{owed} pieces laid out for 100 letters");
    }

    /// Rows of a folded line: a caret at the fold is at the end of the upper
    /// row or at the start of the lower one, and goes up and down over folds
    /// and line ends alike.
    ///
    /// Red when a row's end or start is another's, or a move by rows skips
    /// one.
    #[test]
    fn rows_go_over_folds_and_line_ends() {
        // 11 a letter in 20 epx text: 18 letters a row, and the space after.
        let text: &str = "one two three four five six\r\nshort\n\nlast";
        let mut rows: DocumentRows<'_> = DocumentRows::new(&FixedAdvance, None, Epx(20.0), Epx(200.0), Epx(100.0));
        let fold: usize = 19;
        let (start, end): (RowPlace, RowPlace) = rows.row_of(text, RowPlace::new(SourceByte(3)));
        assert_eq!((start, end), (RowPlace::new(SourceByte(0)), RowPlace { at: SourceByte(fold), is_row_end: true }));
        assert_eq!(rows.row_of(text, end), (start, end), "its own end is in it");
        let lower: RowPlace = RowPlace::new(SourceByte(fold));
        assert_eq!(rows.row_of(text, lower), (lower, RowPlace::new(SourceByte(27))), "the line end is not a letter of it");
        assert_eq!(rows.x_of(text, lower), 0.0);
        assert!(rows.x_of(text, end) > 100.0);
        // Down from the third letter: the row under, the next line, the
        // empty one, the last one, and no further.
        let x: f32 = rows.x_of(text, RowPlace::new(SourceByte(2)));
        let down: Vec<Option<usize>> = (0..6).map(|count| rows.place_in_row(text, RowPlace::new(SourceByte(2)), count, x).map(|place| place.at.0)).collect();
        assert_eq!(down, [Some(2), Some(fold + 2), Some(31), Some(35), Some(38), None]);
        let up: Vec<Option<usize>> = (0..6).map(|count| rows.place_in_row(text, RowPlace::new(SourceByte(38)), -count, x).map(|place| place.at.0)).collect();
        assert_eq!(up, [Some(38), Some(35), Some(31), Some(fold + 2), Some(2), None]);
        assert_eq!(rows.rows_in_view(), 3, "four rows show, and one stays");
    }

    /// The rows of a very long line go on over where the view cuts it, and each
    /// stands where the view shows it.
    ///
    /// Red when Down or Up stops at a cut, skips a row or sees one twice, or
    /// the end of the row before a cut is the start of the one after it.
    #[test]
    fn rows_go_over_the_cuts_of_a_very_long_line() {
        let words: String = (0..4000).map(|word| format!("{}, ", word * 7919 % 100_003)).collect();
        // No word of the second ends where it is cut: a piece ends with a letter
        // of two bytes.
        for line in [words, format!("{} ", "é".repeat(500)).repeat(24)] {
            rows_go_over_the_cuts_of(&line);
        }
    }

    fn rows_go_over_the_cuts_of(line: &str) {
        let text: String = format!("a\n{line}\r\nb");
        let mut rows: DocumentRows<'_> = DocumentRows::new(&FixedAdvance, None, Epx(20.0), Epx(200.0), Epx(100.0));
        let laid: Laid = Laid::new(&text, Syntax::None);
        let cuts: Vec<usize> = (0..laid.view.blocks.len()).filter(|block| laid.view.sources.goes_on(*block)).map(|block| laid.view.sources.line_start(block).0).collect();
        assert!(cuts.len() > 4, "{cuts:?}");
        let mut starts: Vec<usize> = Vec::new();
        let mut place: Option<RowPlace> = Some(RowPlace::new(SourceByte(0)));
        while let Some(at) = place {
            let (start, end): (RowPlace, RowPlace) = rows.row_of(&text, at);
            assert_eq!(rows.row_of(&text, end), (start, end), "its own end is in it");
            if let Some(before) = starts.last() {
                let up: RowPlace = rows.place_in_row(&text, at, -1, 0.0).expect("a row above");
                assert_eq!(up.at.0, *before);
            }
            starts.push(start.at.0);
            place = rows.place_in_row(&text, at, 1, 0.0);
            // The next row starts where this one ends, but for a line end.
            if let Some(next) = place {
                assert_eq!(text[end.at.0..next.at.0].trim_matches(['\r', '\n']), "", "a row between {end:?} and {next:?}");
                assert_eq!(end.is_row_end, next.at == end.at);
            }
        }
        assert_eq!(starts.last(), Some(&(text.len() - 1)), "the last line");
        assert!(cuts.iter().all(|cut| starts.contains(cut)), "a piece starts a row");
        for cut in &cuts {
            let (after, before): (RowPlace, RowPlace) = (RowPlace::new(SourceByte(*cut)), RowPlace { at: SourceByte(*cut), is_row_end: true });
            let block: usize = laid.view.block_of(after);
            assert_eq!(laid.view.block_of(before), block - 1);
            assert_eq!(rows.caret_rect(&text, after).y, Epx::ZERO);
            assert!(rows.caret_rect(&text, before).y > Epx::ZERO && rows.x_of(&text, before) > 0.0);
            // Asked again, with the other piece read last.
            assert_eq!(rows.row_of(&text, after).0, after);
        }
    }
}
