//! Where letters stand on screen: what Up, Down, Home, End and a box of
//! carets ask.

use crate::changes::SourceByte;
use crate::letters;

/// A place in the rows on screen.
///
/// Needed beside a `SourceByte` because a line too long for the view folds
/// into rows: at the fold one byte is in two places, after the last letter
/// of the upper row and before the first one of the lower.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RowPlace {
    pub at: SourceByte,
    /// The end of the upper row is meant.
    pub is_row_end: bool,
}

impl RowPlace {
    pub fn new(at: SourceByte) -> RowPlace {
        RowPlace { at, is_row_end: false }
    }
}

/// Whoever lays the text out answers where its letters stand.
///
/// Needed because a `TextEdit` knows no font and no width, and Up, Down,
/// Page Up, Page Down, and Home and End of a folded line depend on both.
///
/// Distances across a row are in whatever the answerer measures in (gogo's
/// epx, columns): they are only handed back to it.
pub trait TextRows {
    /// How far across its row `place` stands.
    fn x_of(&mut self, text: &str, place: RowPlace) -> f32;

    /// The start and the end of the row `place` stands in.
    fn row_of(&mut self, text: &str, place: RowPlace) -> (RowPlace, RowPlace);

    /// The place nearest to `x` in the row `rows` rows under the one of
    /// `place`, or over it when negative. `None` when there are not that many
    /// rows.
    fn place_in_row(&mut self, text: &str, place: RowPlace, rows: isize, x: f32) -> Option<RowPlace>;

    /// How many rows Page Up and Page Down go.
    fn rows_in_view(&mut self) -> usize;

    /// How wide a column is: a digit, in a text whose letters are not all as
    /// wide.
    fn column_width(&mut self) -> f32;
}

/// Rows of letters of one width, as in a terminal: a tab goes to the next
/// stop, and Chinese, Japanese and Korean letters and emoji take two
/// columns.
///
/// Used by tests, and by a program that edits text and shows none.
#[derive(Clone, Copy, Debug)]
pub struct MonospaceRows {
    /// The columns between two tab stops.
    pub tab_width: usize,
    /// The columns of a row; a longer line folds, between words where it
    /// can. `None` folds nothing.
    pub columns: Option<usize>,
    /// The rows Page Up and Page Down go.
    pub rows_in_view: usize,
}

impl Default for MonospaceRows {
    fn default() -> MonospaceRows {
        MonospaceRows { tab_width: 4, columns: None, rows_in_view: 20 }
    }
}

impl MonospaceRows {
    /// Where the rows of the line that starts at `start` start.
    fn folds(&self, text: &str, start: usize) -> Vec<usize> {
        let mut rows: Vec<usize> = vec![start];
        let Some(columns) = self.columns else { return rows };
        let end: usize = letters::line_end(text, start);
        let (mut column, mut at) = (0, start);
        // After the last space of the row: where it folds.
        let mut word: usize = start;
        while at < end {
            let next: usize = letters::next_letter(text, at);
            let after: usize = letters::column_after(&text[at..next], column, self.tab_width);
            let row: usize = *rows.last().expect("starts with one");
            if after > columns && at > row {
                let fold: usize = if word > row { word } else { at };
                rows.push(fold);
                column = 0;
                at = fold;
                word = fold;
                continue;
            }
            column = after;
            at = next;
            if text.as_bytes()[at - 1] == b' ' {
                word = at;
            }
        }
        rows
    }

    /// The row of `place`: its start, its end, and whether the line goes on
    /// after it.
    fn row(&self, text: &str, place: RowPlace) -> (usize, usize, bool) {
        let at: usize = place.at.0;
        let start: usize = letters::line_start(text, at);
        let rows: Vec<usize> = self.folds(text, start);
        let after: usize = rows.partition_point(|row| if place.is_row_end { *row < at } else { *row <= at }).max(1);
        let end: Option<usize> = rows.get(after).copied();
        (rows[after - 1], end.unwrap_or_else(|| letters::line_end(text, at)), end.is_some())
    }
}

impl TextRows for MonospaceRows {
    fn x_of(&mut self, text: &str, place: RowPlace) -> f32 {
        let (start, _, _) = self.row(text, place);
        letters::column_at(text, start, place.at.0, self.tab_width) as f32
    }

    fn row_of(&mut self, text: &str, place: RowPlace) -> (RowPlace, RowPlace) {
        let (start, end, is_folded) = self.row(text, place);
        (RowPlace::new(SourceByte(start)), RowPlace { at: SourceByte(end), is_row_end: is_folded })
    }

    fn place_in_row(&mut self, text: &str, place: RowPlace, rows: isize, x: f32) -> Option<RowPlace> {
        let (mut start, mut end, mut is_folded) = self.row(text, place);
        for _ in 0..rows.unsigned_abs() {
            let next: RowPlace = if rows > 0 {
                RowPlace::new(SourceByte(if is_folded { end } else { letters::next_line(text, end)? }))
            } else if start == letters::line_start(text, start) {
                let line: usize = letters::line_before(text, start)?;
                RowPlace::new(SourceByte(letters::line_end(text, line)))
            } else {
                RowPlace { at: SourceByte(start), is_row_end: true }
            };
            (start, end, is_folded) = self.row(text, next);
        }
        let at: usize = letters::place_at_column(text, start, x.max(0.0).round() as usize, self.tab_width).min(end);
        Some(RowPlace { at: SourceByte(at), is_row_end: is_folded && at == end })
    }

    fn rows_in_view(&mut self) -> usize {
        self.rows_in_view
    }

    fn column_width(&mut self) -> f32 {
        1.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_folds_between_words() {
        let text = "Word1 Word2 Word3\nshort";
        let mut rows = MonospaceRows { columns: Some(12), ..MonospaceRows::default() };
        let (start, end) = rows.row_of(text, RowPlace::new(SourceByte(3)));
        assert_eq!((start.at.0, end.at.0, end.is_row_end), (0, 12, true));
        // The fold: the start of the lower row, and the end of the upper.
        assert_eq!(rows.x_of(text, RowPlace::new(SourceByte(12))), 0.0);
        assert_eq!(rows.x_of(text, end), 12.0);
        let down = rows.place_in_row(text, RowPlace::new(SourceByte(3)), 1, 3.0).unwrap();
        assert_eq!(down.at.0, 15);
        assert_eq!(rows.place_in_row(text, down, 1, 3.0).unwrap().at.0, 21);
        assert_eq!(rows.place_in_row(text, down, 2, 3.0), None);
        assert_eq!(rows.place_in_row(text, RowPlace::new(SourceByte(21)), -2, 3.0).unwrap().at.0, 3);
    }
}
