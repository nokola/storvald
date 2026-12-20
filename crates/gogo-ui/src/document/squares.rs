//! A small square beside each color a code text says, filled with that color
//! (`Runtime::show_colors`): `■#5B8CFF`, `■$accent`.
//!
//! The square stands in room left after the letter before the color
//! (`LetterRoom`), not in a letter of its own: the text keeps its letters, and
//! a caret, a selection and a copy know nothing of it.
//!
//! What says a color is the language's to know: the program hands over a
//! `ColorsInLine`, and this file asks it a line at a time, for the lines in
//! view.

use std::ops::Range;
use std::sync::Arc;

use super::{DocumentView, ShownBlock, ViewPlace};
use crate::blocks::BlockKind;
use crate::layout::TextMeasure;
use crate::page::Color_Straight_Srgb_4xU8_RGBA;
use crate::rich::{LetterRoom, NO_RICH, RichText};
use crate::syntax::ColorsInLine;
use crate::units::{Epx, RectEpx};

/// The room a square stands in, its side, and the gap between it and the
/// color's first letter, in ems of the text's size.
const ROOM_EM: f32 = 1.0;
const SIDE_EM: f32 = 0.7;
const GAP_EM: f32 = 0.2;

/// How rounded a square's corners are.
pub(super) const CORNER: Epx = Epx(2.0);

/// `ShownBlock::squares` of a block whose squares are not placed yet.
pub(super) const NOT_PLACED: (u32, u32) = (u32::MAX, u32::MAX);

/// What tells the colors of a Document's lines.
pub(crate) type Colors = Arc<dyn ColorsInLine>;

/// Calls `each` with the bytes of the letter before each color of `line`, which
/// the square's room is after, and the color. A color that starts the line has
/// no letter before it, and no square.
fn each_color(colors: &Colors, line: &str, mut each: impl FnMut(Range<usize>, Color_Straight_Srgb_4xU8_RGBA)) {
    colors.colors_in(line, &mut |start, color| {
        if let Some((before, _)) = line[..start].char_indices().next_back() {
            each(before..start, color);
        }
    });
}

/// The rooms of the squares of `line`, a text of `font_size`, added to `out`.
///
/// Needed as the one place that says how much room there is: the drawn words
/// and the places of the carets are laid out apart, and must agree.
pub(super) fn push_rooms(colors: &Colors, line: &str, font_size: Epx, out: &mut Vec<LetterRoom>) {
    each_color(colors, line, |before, _| out.push(LetterRoom { at: before.start as u32, room: font_size * ROOM_EM }));
}

impl DocumentView {
    /// Shows squares beside the colors that `colors` finds from the next
    /// lay-out on; none for `None`.
    ///
    /// A line whose colors stay as they were keeps its words and its height:
    /// a color changed in a theme redraws the lines that say it.
    ///
    /// Returns whether a line changed.
    pub(crate) fn set_colors(&mut self, colors: Option<&Colors>) -> bool {
        let is_same: bool = match (&self.colors, colors) {
            (None, None) => true,
            (Some(now), Some(new)) => Arc::ptr_eq(now, new),
            _ => false,
        };
        if is_same {
            return false;
        }
        let before: Option<Colors> = std::mem::replace(&mut self.colors, colors.cloned());
        let find = |colors: &Option<Colors>, line: &str| -> Vec<(usize, Color_Straight_Srgb_4xU8_RGBA)> {
            let mut found: Vec<(usize, Color_Straight_Srgb_4xU8_RGBA)> = Vec::new();
            if let Some(colors) = colors {
                colors.colors_in(line, &mut |start, color| found.push((start, color)));
            }
            found
        };
        let mut is_changed: bool = false;
        for index in 0..self.blocks.len() {
            // A line that is not laid out has no words yet: it gets its squares
            // with them. So a long file that opens costs the lines in view.
            if self.blocks.kind(index) != BlockKind::Line || !self.is_laid_out[index] {
                continue;
            }
            let line: &str = &self.blocks.letters()[self.blocks.letters_start(index)..self.blocks.letters_end(index)];
            if find(&before, line) != find(&self.colors, line) {
                self.is_laid_out[index] = false;
                is_changed = true;
                self.forget_shown(index..index + 1);
            }
        }
        self.is_spliced |= is_changed;
        is_changed
    }

    /// Gives the shown words of the blocks `gone` back: the next lay-out writes
    /// theirs again.
    pub(super) fn forget_shown(&mut self, gone: Range<usize>) {
        let free = &mut self.free;
        self.shown.retain(|shown| {
            let is_kept: bool = !gone.contains(&(shown.index as usize));
            if !is_kept {
                free.extend([shown.rich, shown.marker].into_iter().filter(|rich| *rich != NO_RICH));
            }
            is_kept
        });
    }

    /// Finds the squares of the shown lines (`squares`). A line that was shown
    /// before keeps its own.
    pub(super) fn place_squares(&mut self, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure) {
        let Some(colors) = self.colors.clone() else {
            self.squares.clear();
            self.shown.iter_mut().for_each(|shown| shown.squares = (0, 0));
            return;
        };
        std::mem::swap(&mut self.squares, &mut self.squares_before);
        self.squares.clear();
        let (mut squares, mut rects): (Vec<(RectEpx, Color_Straight_Srgb_4xU8_RGBA)>, Vec<RectEpx>) = (std::mem::take(&mut self.squares), Vec::new());
        for place in 0..self.shown.len() {
            let shown: ShownBlock = self.shown[place];
            let first: usize = squares.len();
            if shown.squares != NOT_PLACED {
                squares.extend_from_slice(&self.squares_before[shown.squares.0 as usize..shown.squares.1 as usize]);
            } else if shown.kind == BlockKind::Line {
                let (start, end): (usize, usize) = self.letters_of(&shown);
                let line: &str = &self.blocks.letters()[start..end];
                let em: Epx = at.measure.font_size;
                let side: Epx = Epx((em * SIDE_EM).0.round());
                each_color(&colors, line, |before, color| {
                    rects.clear();
                    self.range_rects(&shown, std::iter::once((before.start, before.end)), at, rich_texts, text, &mut rects);
                    // The room is the last part of the letter. For a color that
                    // starts a row of a folded line that is the end of the row
                    // before, where there may be no room left in the view.
                    let Some(letter) = rects.first() else { return };
                    let right: Epx = letter.right() - em * GAP_EM;
                    if right <= shown.words.w {
                        squares.push((RectEpx { x: right - side, y: letter.y + (letter.h - side) / 2.0, w: side, h: side }, color));
                    }
                });
            }
            self.shown[place].squares = (first as u32, squares.len() as u32);
        }
        self.squares = squares;
    }
}
