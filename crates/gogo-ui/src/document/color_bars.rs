//! How the colors a code text says show in it (`Runtime::show_colors`): a thick
//! bar of the color under its letters, and the letters of `#5B8CFF` in that
//! color where it reads well on what is behind them. As gogo's Godot plugin
//! showed them (its `gogo_highlight.gd` and `gogo_editor_panel.gd`).
//!
//! The text keeps its letters and their places: a list lined up by hand stays
//! lined up.
//!
//! What says a color is the language's to know: the program hands over a
//! `ColorsInLine`, and this file asks it a line at a time, for the lines in
//! view.

use std::sync::Arc;

use super::{DocumentView, ShownBlock, ViewPlace};
use crate::blocks::BlockKind;
use crate::layout::TextMeasure;
use crate::page::Color_Straight_Srgb_4xU8_RGBA;
use crate::rich::{NO_RICH, RichText};
use crate::syntax::{ColorInLine, ColorsInLine};
use crate::units::{Epx, RectEpx};

/// How thick a bar is.
const THICKNESS: Epx = Epx(2.0);

/// `ShownBlock::bars` of a block whose bars are not placed yet.
pub(super) const NOT_PLACED: (u32, u32) = (u32::MAX, u32::MAX);

/// What tells the colors of a Document's lines, and the color behind its text.
#[derive(Clone, Debug)]
pub(crate) struct LineColors {
    pub(crate) colors: Arc<dyn ColorsInLine>,
    pub(crate) behind: Color_Straight_Srgb_4xU8_RGBA,
}

impl LineColors {
    /// The colors of `line`, in their order.
    fn of(&self, line: &str) -> Vec<ColorInLine> {
        let mut found: Vec<ColorInLine> = Vec::new();
        self.colors.colors_in(line, &mut |color| found.push(color));
        found
    }

    /// Shows the letters of `words`, a whole line, in the colors they say,
    /// where those read well.
    pub(super) fn tint(&self, words: &mut RichText) {
        for said in self.of(words.text()) {
            let color: Color_Straight_Srgb_4xU8_RGBA = said.color.with_opacity(1.0);
            if reads_on(color, self.behind) {
                words.recolor(said.tinted, color);
            }
        }
    }
}

/// Whether letters in `color` read well on `behind`.
///
/// A distance in red, green and blue, and a little one in brightness: pure red
/// on a dark page and blue on a light one read, though they are about as bright
/// as the page. A murky color near the page's does not.
fn reads_on(color: Color_Straight_Srgb_4xU8_RGBA, behind: Color_Straight_Srgb_4xU8_RGBA) -> bool {
    let ([r, g, b, _], [page_r, page_g, page_b, _]): ([f32; 4], [f32; 4]) = (color.to_f32(), behind.to_f32());
    let brightness = |r: f32, g: f32, b: f32| 0.2126 * r + 0.7152 * g + 0.0722 * b;
    let distance: f32 = ((r - page_r).powi(2) + (g - page_g).powi(2) + (b - page_b).powi(2)).sqrt();
    distance >= 0.4 && (brightness(r, g, b) - brightness(page_r, page_g, page_b)).abs() >= 0.08
}

impl DocumentView {
    /// Shows the colors that `colors` tells from the next lay-out on; none for
    /// `None`.
    ///
    /// A line whose colors stay as they were keeps its words: a color changed
    /// in a theme redraws the lines that say it.
    ///
    /// Returns whether a shown line changed.
    pub(crate) fn set_colors(&mut self, colors: Option<LineColors>) -> bool {
        let is_same: bool = match (&self.colors, &colors) {
            (None, None) => true,
            (Some(now), Some(new)) => Arc::ptr_eq(&now.colors, &new.colors) && now.behind == new.behind,
            _ => false,
        };
        if is_same {
            return false;
        }
        let before: Option<LineColors> = std::mem::replace(&mut self.colors, colors);
        let (blocks, now, free) = (&self.blocks, &self.colors, &mut self.free);
        let is_behind_same: bool = before.as_ref().map(|colors| colors.behind) == now.as_ref().map(|colors| colors.behind);
        let of = |colors: &Option<LineColors>, line: &str| colors.as_ref().map_or_else(Vec::new, |colors| colors.of(line));
        let count: usize = self.shown.len();
        // The next lay-out writes the words of those taken out again.
        self.shown.retain(|shown| {
            let index: usize = shown.index as usize;
            if shown.kind != BlockKind::Line {
                return true;
            }
            let line: &str = &blocks.letters()[blocks.letters_start(index)..blocks.letters_end(index)];
            let (was, is): (Vec<ColorInLine>, Vec<ColorInLine>) = (of(&before, line), of(now, line));
            let is_kept: bool = was == is && (is.is_empty() || is_behind_same);
            if !is_kept {
                free.extend([shown.rich, shown.marker].into_iter().filter(|rich| *rich != NO_RICH));
            }
            is_kept
        });
        let is_changed: bool = self.shown.len() < count;
        self.is_spliced |= is_changed;
        is_changed
    }

    /// Finds the bars of the shown lines (`bars`). A line that was shown before
    /// keeps its own.
    pub(super) fn place_bars(&mut self, at: &ViewPlace<'_>, rich_texts: &[RichText], text: &dyn TextMeasure) {
        let Some(colors) = self.colors.clone() else {
            self.bars.clear();
            self.shown.iter_mut().for_each(|shown| shown.bars = (0, 0));
            return;
        };
        std::mem::swap(&mut self.bars, &mut self.bars_before);
        self.bars.clear();
        let (mut bars, mut rects): (Vec<(RectEpx, Color_Straight_Srgb_4xU8_RGBA)>, Vec<RectEpx>) = (std::mem::take(&mut self.bars), Vec::new());
        for place in 0..self.shown.len() {
            let shown: ShownBlock = self.shown[place];
            let first: usize = bars.len();
            if shown.bars != NOT_PLACED {
                bars.extend_from_slice(&self.bars_before[shown.bars.0 as usize..shown.bars.1 as usize]);
            } else if shown.kind == BlockKind::Line {
                let (start, end): (usize, usize) = self.letters_of(&shown);
                for said in colors.of(&self.blocks.letters()[start..end]) {
                    rects.clear();
                    self.range_rects(&shown, std::iter::once((said.bytes.start, said.bytes.end)), at, rich_texts, text, &mut rects);
                    // The letters are a pixel taller than their line at some sizes.
                    let thickness: Epx = THICKNESS * at.measure.zoom;
                    bars.extend(rects.iter().map(|letters| (RectEpx { y: letters.bottom().min(shown.words.h) - thickness, h: thickness, ..*letters }, said.color)));
                }
            }
            self.shown[place].bars = (first as u32, bars.len() as u32);
        }
        self.bars = bars;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The colors of the screenshot the rule came with, on the dark page they
    /// were shown on, and the same on a light one.
    ///
    /// Red when a dark gray is written on a dark page, or pure blue is not.
    #[test]
    fn a_color_shows_in_its_letters_where_it_reads() {
        let reads = |color: u32, page: u32| reads_on(Color_Straight_Srgb_4xU8_RGBA::opaque(color), Color_Straight_Srgb_4xU8_RGBA::opaque(page));
        let colors: [u32; 8] = [0xE51400, 0xFFFFFF, 0x1F1F1F, 0x000000, 0x2F2F2F, 0x5B8CFF, 0x0000FF, 0x202040];
        assert_eq!(colors.map(|color| reads(color, 0x1D1D1D)), [true, true, false, false, false, true, false, false]);
        assert_eq!(colors.map(|color| reads(color, 0xFFFFFF)), [true, false, true, true, true, true, true, true]);
    }
}
