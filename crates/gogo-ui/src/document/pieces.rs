//! A very long line of a text, cut for the view: a block for each piece, so
//! what is laid out is what shows.
//!
//! Needed for a file with no line ends (JSON or JavaScript made small): a line
//! laid out whole takes half a second a megabyte, at every letter typed in it.
//!
//! The text knows nothing of it. A piece ends a row early, where a word ends,
//! and shows no line number but the first; carets, selections and copies go
//! over the cut as over a fold.
//!
//! Where a line is cut follows from its letters alone, so the view and the
//! carets agree with nothing kept (`DocumentRows`), and a letter typed leaves
//! most other pieces as they were: each cut stays at its word.

use gogo_edit::{SourceByte, letter_start};

/// The longest line that stays whole: a paragraph of a book is shorter.
pub(super) const MOST_WHOLE: usize = 6000;

/// About how long a piece is: 20 to 40 rows of a pane, so few rows end early
/// and a piece is laid out in less than a millisecond.
const PIECE: usize = 4000;

/// How far before that a word's end is looked for.
const LOOK_BACK: usize = 400;

/// Where the piece of `line` that starts at byte `from` ends: the line's end
/// when the rest of it stays whole.
///
/// After a space, else after a mark (`,`, `}`), else between two letters.
pub(super) fn piece_end(line: &str, from: usize) -> usize {
    if line.len() - from <= MOST_WHOLE {
        return line.len();
    }
    let bytes: &[u8] = line.as_bytes();
    let (first, last): (usize, usize) = (from + PIECE - LOOK_BACK, from + PIECE);
    let after = |is_end: fn(u8) -> bool| (first..last).rev().find(|at| is_end(bytes[*at]) && bytes[at + 1].is_ascii()).map(|at| at + 1);
    after(|byte| byte == b' ').or_else(|| after(|byte| byte.is_ascii_punctuation() && byte != b'_')).unwrap_or_else(|| letter_start(line, SourceByte(last)).0.max(first))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pieces(line: &str) -> Vec<&str> {
        let mut out: Vec<&str> = Vec::new();
        let mut from: usize = 0;
        loop {
            let end: usize = piece_end(line, from);
            out.push(&line[from..end]);
            if end == line.len() {
                return out;
            }
            from = end;
        }
    }

    /// Red when a piece ends inside a word or an emoji, letters are lost, or a
    /// line of a usual length is cut.
    #[test]
    fn a_long_line_is_cut_where_a_word_ends() {
        assert_eq!(pieces(""), [""]);
        assert_eq!(pieces(&"word ".repeat(1200)).len(), 1);
        for (part, end) in [("word and, more ", ' '), ("word,", ','), ("\u{1F468}\u{200D}\u{1F469}\u{1F3FD}", '\u{1F3FD}'), ("\u{4E00}", '\u{4E00}'), ("abc_", '_')] {
            let line: String = part.repeat(30_000 / part.len());
            let cut: Vec<&str> = pieces(&line);
            assert_eq!(cut.concat(), line);
            assert!(cut.len() >= 6 && cut.iter().all(|piece| piece.len() <= MOST_WHOLE) && cut[..cut.len() - 1].iter().all(|piece| piece.len() >= PIECE - LOOK_BACK), "{part}: {:?}", cut.iter().map(|piece| piece.len()).collect::<Vec<_>>());
            if end != '_' {
                assert!(cut.iter().all(|piece| piece.ends_with(end)), "{part}");
            }
        }
    }

    /// A letter typed changes its own piece; the others hold the same words.
    ///
    /// Red when every piece after it is laid out again at each key.
    #[test]
    fn a_letter_typed_leaves_most_pieces_as_they_were() {
        let line: String = (0..20_000).map(|word| format!("{},", word * 7919 % 100_003)).collect();
        let before: Vec<&str> = pieces(&line);
        let mut changed: usize = 0;
        for at in (0..100).map(|at| at * 11) {
            let mut typed: String = line.clone();
            typed.insert(at, 'x');
            changed += pieces(&typed).iter().filter(|piece| !before.contains(piece)).count();
        }
        assert!(changed < 100 * before.len() / 4, "{changed} pieces of {} changed by 100 letters", before.len() * 100);
    }
}
