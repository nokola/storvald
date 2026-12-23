//! How tall each block of a Document is, and where it starts below the text's
//! top.

use std::ops::{Add, Range, Sub};

use crate::gap::{Moves, PlaceList};
use crate::units::Epx;

/// Distance from the top of a Document's text, exact in a text of any length.
///
/// Needed because an `Epx` holds whole numbers up to 16 million, which 880,000
/// rows of code reach: the rows after them would lie 20 apart instead of 19.
#[derive(Clone, Copy, Debug, Default, PartialEq, PartialOrd)]
pub(crate) struct FarEpx(f64);

impl FarEpx {
    pub(super) const ZERO: FarEpx = FarEpx(0.0);

    pub(super) fn min(self, other: FarEpx) -> FarEpx {
        FarEpx(self.0.min(other.0))
    }

    pub(super) fn max(self, other: FarEpx) -> FarEpx {
        FarEpx(self.0.max(other.0))
    }

    /// The nearest `Epx`, 2 away at most in a text of 60 million.
    pub(super) fn to_epx(self) -> Epx {
        Epx(self.0 as f32)
    }

    /// The start of the part of the text, 1,048,576 a part, that this is in.
    ///
    /// Needed for what a Document shows: counted from there it is an `Epx`,
    /// exact to an eighth, and stays the same while a person scrolls.
    pub(super) fn part_start(self) -> FarEpx {
        const PART: f64 = 1_048_576.0;
        FarEpx((self.0 / PART).floor().max(0.0) * PART)
    }
}

impl From<Epx> for FarEpx {
    fn from(epx: Epx) -> FarEpx {
        FarEpx(f64::from(epx.0))
    }
}

impl Add<Epx> for FarEpx {
    type Output = FarEpx;
    fn add(self, by: Epx) -> FarEpx {
        FarEpx(self.0 + f64::from(by.0))
    }
}

impl Sub<Epx> for FarEpx {
    type Output = FarEpx;
    fn sub(self, by: Epx) -> FarEpx {
        FarEpx(self.0 - f64::from(by.0))
    }
}

/// How far apart two places are.
impl Sub for FarEpx {
    type Output = Epx;
    fn sub(self, other: FarEpx) -> Epx {
        Epx((self.0 - other.0) as f32)
    }
}

impl Moves for FarEpx {
    type By = f64;
    fn moved(self, by: f64) -> FarEpx {
        FarEpx(self.0 + by)
    }
}

/// The heights and the tops of all blocks. A block that gets another height
/// moves those after it at no cost (`PlaceList`).
#[derive(Clone, Debug)]
pub(super) struct BlockTops {
    heights: Vec<Epx>,
    /// One more than there are blocks: the last is where the text ends.
    tops: PlaceList<FarEpx>,
}

impl Default for BlockTops {
    fn default() -> BlockTops {
        let mut tops: PlaceList<FarEpx> = PlaceList::default();
        tops.push(FarEpx::ZERO);
        BlockTops { heights: Vec::new(), tops }
    }
}

impl BlockTops {
    pub(super) fn len(&self) -> usize {
        self.heights.len()
    }

    pub(super) fn height(&self, block: usize) -> Epx {
        self.heights[block]
    }

    /// Where `block` starts; for one past the last, where the text ends.
    pub(super) fn top(&self, block: usize) -> FarEpx {
        self.tops.at(block)
    }

    /// Where the text ends.
    pub(super) fn end(&self) -> FarEpx {
        self.top(self.len())
    }

    /// The block at `y`: the last one that starts at or above it, 0 for a text
    /// with none.
    pub(super) fn block_at(&self, y: FarEpx) -> usize {
        self.tops.partition_point(|top| *top <= y).saturating_sub(1).min(self.len().saturating_sub(1))
    }

    /// How many blocks start above `y`.
    pub(super) fn count_above(&self, y: FarEpx) -> usize {
        self.tops.partition_point(|top| *top < y).min(self.len())
    }

    pub(super) fn set_height(&mut self, block: usize, height: Epx) {
        let was: Epx = std::mem::replace(&mut self.heights[block], height);
        if was != height {
            self.tops.move_from(block + 1, f64::from(height.0) - f64::from(was.0));
        }
    }

    /// Lines of plain text, `new` high each, in the place of the lines `old`.
    /// Only for lines, which have no room between them.
    pub(super) fn splice_lines(&mut self, old: Range<usize>, new: impl Iterator<Item = Epx> + Clone) {
        let (start, was_end): (FarEpx, FarEpx) = (self.top(old.start), self.top(old.end));
        let end: FarEpx = new.clone().fold(start, |top, height| top + height);
        let tops = new.clone().scan(start, |top, height| Some(std::mem::replace(top, *top + height)));
        self.tops.splice(old.clone(), tops, end.0 - was_end.0);
        self.heights.splice(old, new);
    }

    /// Makes it `count` blocks, after a read that left the last `same_end` as
    /// they were. The tops are stale until `place_all`.
    pub(super) fn resize(&mut self, count: usize, same_end: usize) {
        let was: usize = self.len();
        self.heights.resize(count.max(was), Epx::ZERO);
        self.heights.copy_within(was - same_end..was, count - same_end);
        self.heights.truncate(count);
        let end: FarEpx = self.top(was);
        self.tops.splice(count.min(was)..was + 1, (count.min(was)..count + 1).map(|_| end), 0.0);
    }

    /// Places every block anew: `height_of` says how tall one is, by how tall it
    /// was, and `room_after` how much room is under it.
    pub(super) fn place_all(&mut self, height_of: impl Fn(usize, Epx) -> Epx, room_after: impl Fn(usize) -> Epx) {
        self.tops.clear();
        let mut top: FarEpx = FarEpx::ZERO;
        for (block, height) in self.heights.iter_mut().enumerate() {
            *height = height_of(block, *height);
            self.tops.push(top);
            top = top + *height + room_after(block);
        }
        self.tops.push(top);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A million and a half rows of 19 are 19 apart to the last one, however they
    /// came to be.
    ///
    /// Red when rows of a long file lie over each other or apart, or the view at
    /// its end shows other lines than the last ones.
    #[test]
    fn rows_are_as_far_apart_at_the_end_of_a_long_text() {
        let mut tops: BlockTops = BlockTops::default();
        tops.resize(1_500_000, 0);
        tops.place_all(|_, _| Epx(17.0), |_| Epx::ZERO);
        for row in 0..1_500_000 {
            tops.set_height(row, Epx(19.0));
        }
        assert_eq!(tops.end(), FarEpx(28_500_000.0));
        assert!((1_499_000..1_500_000).all(|row| tops.top(row + 1) - tops.top(row) == Epx(19.0)));
        assert_eq!((tops.block_at(FarEpx(28_499_999.5)), tops.block_at(FarEpx(28_499_980.0))), (1_499_999, 1_499_998));
        // Lines put in and taken out near its start move the end.
        tops.splice_lines(10..12, [Epx(19.0), Epx(38.0), Epx(19.0)].into_iter());
        assert_eq!((tops.len(), tops.top(11), tops.top(12), tops.end()), (1_500_001, FarEpx(209.0), FarEpx(247.0), FarEpx(28_500_038.0)));
        tops.splice_lines(0..1_400_000, std::iter::empty());
        assert_eq!((tops.len(), tops.top(0), tops.end()), (100_001, FarEpx::ZERO, FarEpx(1_900_019.0)));
    }

    #[test]
    fn a_read_keeps_the_heights_it_can() {
        let mut tops: BlockTops = BlockTops::default();
        tops.resize(3, 0);
        tops.place_all(|block, _| Epx(block as f32 + 1.0), |_| Epx(0.5));
        for (count, same_end, heights) in [(5, 2, [1.0, 2.0, 3.0, 2.0, 3.0].as_slice()), (2, 1, &[1.0, 3.0]), (0, 0, &[]), (1, 0, &[0.0])] {
            tops.resize(count, same_end);
            tops.place_all(|_, was| was, |_| Epx::ZERO);
            assert_eq!((0..tops.len()).map(|block| tops.height(block).0).collect::<Vec<f32>>(), heights);
            assert_eq!(tops.end(), FarEpx(heights.iter().map(|height| f64::from(*height)).sum()));
        }
    }
}
