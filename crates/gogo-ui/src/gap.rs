//! Lists and letters edited at one place again and again: what is after that
//! place moves only when edits go elsewhere.
//!
//! Needed for a text of 100 MB: a letter typed in its middle would move 50 MB of
//! letters, and count up where 700,000 lines start.
//!
//! `#[inline]` is on what a read calls for each line: 1.4 million times for such
//! a text. What takes a gap out is `#[cold]`, so that it is not compiled into them.

use std::ops::{Add, Neg, Range};

/// List with room in its middle, where it was changed last. A change there costs
/// what it changes, one elsewhere what is between the two.
#[derive(Clone, Debug)]
pub(crate) struct GapList<T> {
    /// The items, but for those at `gap`: room, with old items in it.
    items: Vec<T>,
    gap: Range<usize>,
}

impl<T> Default for GapList<T> {
    fn default() -> GapList<T> {
        GapList { items: Vec::new(), gap: 0..0 }
    }
}

impl<T: Copy> GapList<T> {
    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.items.len() - self.gap.len()
    }

    #[inline]
    pub(crate) fn get(&self, index: usize) -> Option<T> {
        self.items.get(if index < self.gap.start { index } else { index + self.gap.len() }).copied()
    }

    /// Items `range`, in one piece.
    ///
    /// WARNING: stops the program for a range the gap is in. The gap is where a
    /// `splice` ended, so a caller that splices whole lines asks for one line's.
    #[inline]
    pub(crate) fn slice(&self, range: Range<usize>) -> &[T] {
        if range.end <= self.gap.start {
            return &self.items[range];
        }
        assert!(range.start >= self.gap.start, "items {range:?}, with the gap at {}", self.gap.start);
        &self.items[range.start + self.gap.len()..range.end + self.gap.len()]
    }

    #[inline]
    pub(crate) fn last(&self) -> Option<T> {
        self.len().checked_sub(1).and_then(|last| self.get(last))
    }

    /// Empties the list, keeping its room.
    pub(crate) fn clear(&mut self) {
        self.items.clear();
        self.gap = 0..0;
    }

    /// Puts `new` in the place of the items `old`.
    pub(crate) fn splice(&mut self, old: Range<usize>, mut new: impl Iterator<Item = T>) {
        self.move_gap(old.end);
        self.gap.start = old.start;
        while let Some(item) = new.next() {
            if self.gap.is_empty() {
                self.widen_gap(1 + new.size_hint().0, item);
            }
            self.items[self.gap.start] = item;
            self.gap.start += 1;
        }
    }

    /// Makes the gap `count` long at least. `filler` is any item.
    ///
    /// A sixteenth of the list more, so the next changes move nothing.
    fn widen_gap(&mut self, count: usize, filler: T) {
        if self.gap.len() >= count {
            return;
        }
        let (was, room): (usize, usize) = (self.items.len(), count + self.len() / 16);
        self.items.reserve_exact(room);
        self.items.resize(was + room, filler);
        self.items.copy_within(self.gap.end..was, self.gap.end + room);
        self.gap.end += room;
    }

    /// Returns the items that changed sides.
    fn move_gap(&mut self, to: usize) -> &mut [T] {
        let Range { start, end } = self.gap;
        let (from, into): (Range<usize>, usize) = if to < start { (to..start, end - (start - to)) } else { (end..end + (to - start), start) };
        // Else each item is where it was: only the side changes.
        if start < end {
            self.items.copy_within(from.clone(), into);
        }
        self.gap = to..to + (end - start);
        &mut self.items[into..into + from.len()]
    }

    /// The items with no gap, to add to at their end.
    ///
    /// Needed by a read, which looks at the last item and adds one for each colored
    /// word of a text: the gap is looked for once.
    #[inline]
    pub(crate) fn in_one_piece(&mut self) -> &mut Vec<T> {
        if !self.gap.is_empty() {
            self.take_gap_out();
        }
        &mut self.items
    }

    #[cold]
    fn take_gap_out(&mut self) {
        self.move_gap(self.len());
        self.items.truncate(self.gap.start);
        self.gap.end = self.gap.start;
    }
}

/// Item that says where something is in a text: an edit before it moves it.
pub(crate) trait Moves: Copy {
    /// How far.
    type By: Copy + Default + PartialEq + Add<Output = Self::By> + Neg<Output = Self::By>;

    fn moved(self, by: Self::By) -> Self;
}

/// How far two places of one item move.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Two(pub(crate) i64, pub(crate) i64);

impl Add for Two {
    type Output = Two;
    fn add(self, other: Two) -> Two {
        Two(self.0 + other.0, self.1 + other.1)
    }
}

impl Neg for Two {
    type Output = Two;
    fn neg(self) -> Two {
        Two(-self.0, -self.1)
    }
}

/// `GapList` of places, those after its gap all moved at once.
#[derive(Clone, Debug)]
pub(crate) struct PlaceList<T: Moves> {
    list: GapList<T>,
    /// Still to be added to each item after the gap.
    by: T::By,
}

impl<T: Moves> Default for PlaceList<T> {
    fn default() -> PlaceList<T> {
        PlaceList { list: GapList::default(), by: T::By::default() }
    }
}

impl<T: Moves> PlaceList<T> {
    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.list.len()
    }

    #[inline]
    pub(crate) fn get(&self, index: usize) -> Option<T> {
        let item: T = self.list.get(index)?;
        Some(if index < self.list.gap.start { item } else { item.moved(self.by) })
    }

    /// WARNING: stops the program for an index past the last item.
    #[inline]
    pub(crate) fn at(&self, index: usize) -> T {
        self.get(index).expect("an item of the list")
    }

    #[inline]
    pub(crate) fn last(&self) -> Option<T> {
        self.len().checked_sub(1).map(|last| self.at(last))
    }

    #[inline]
    pub(crate) fn last_mut(&mut self) -> Option<&mut T> {
        self.in_one_piece().last_mut()
    }

    #[inline]
    pub(crate) fn push(&mut self, item: T) {
        self.in_one_piece().push(item);
    }

    /// Empties the list, keeping its room.
    pub(crate) fn clear(&mut self) {
        self.list.clear();
        self.by = T::By::default();
    }

    /// Puts `new` in the place of the items `old`, and moves those after them by
    /// `by`.
    pub(crate) fn splice(&mut self, old: Range<usize>, new: impl Iterator<Item = T>, by: T::By) {
        self.move_gap(old.end);
        self.list.splice(old, new);
        self.by = self.by + by;
    }

    /// Moves the items from `index` on by `by`.
    pub(crate) fn move_from(&mut self, index: usize, by: T::By) {
        self.move_gap(index);
        self.by = self.by + by;
    }

    /// How many items at the list's start `is_before` says yes to: no item after
    /// the first "no" gets a yes.
    pub(crate) fn partition_point(&self, is_before: impl Fn(&T) -> bool) -> usize {
        let gap: &Range<usize> = &self.list.gap;
        let before: &[T] = &self.list.items[..gap.start];
        if before.last().is_some_and(|last| !is_before(last)) {
            return before.partition_point(is_before);
        }
        before.len() + self.list.items[gap.end..].partition_point(|item| is_before(&item.moved(self.by)))
    }

    /// `GapList::in_one_piece`, with nothing left to be added to any item.
    #[inline]
    pub(crate) fn in_one_piece(&mut self) -> &mut Vec<T> {
        if self.by != T::By::default() || !self.list.gap.is_empty() {
            self.take_gap_out();
        }
        &mut self.list.items
    }

    #[cold]
    fn take_gap_out(&mut self) {
        self.move_gap(self.len());
        self.by = T::By::default();
        self.list.take_gap_out();
    }

    fn move_gap(&mut self, to: usize) {
        let is_back: bool = to < self.list.gap.start;
        let crossed: &mut [T] = self.list.move_gap(to);
        if self.by == T::By::default() {
            return;
        }
        let by: T::By = if is_back { -self.by } else { self.by };
        crossed.iter_mut().for_each(|item| *item = item.moved(by));
    }
}

/// Letters with a gap where they were changed last, as `GapList` keeps items.
#[derive(Clone, Debug, Default)]
pub(crate) struct GapText {
    /// Bytes, as what is in the gap is no text.
    bytes: GapList<u8>,
}

impl GapText {
    #[inline]
    pub(crate) fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Letters `range`.
    ///
    /// WARNING: stops the program for a range the gap is in (`GapList::slice`),
    /// and for one that starts or ends inside a letter.
    #[inline]
    pub(crate) fn slice(&self, range: Range<usize>) -> &str {
        std::str::from_utf8(self.bytes(range)).expect("whole letters")
    }

    /// Letters `range` as the bytes they are.
    ///
    /// WARNING: stops the program for a range the gap is in.
    #[inline]
    pub(crate) fn bytes(&self, range: Range<usize>) -> &[u8] {
        self.bytes.slice(range)
    }

    #[inline]
    pub(crate) fn push_str(&mut self, text: &str) {
        self.bytes.in_one_piece().extend_from_slice(text.as_bytes());
    }

    /// Empties the text, keeping its room.
    pub(crate) fn clear(&mut self) {
        self.bytes.clear();
    }

    /// Puts `new` in the place of the letters `old`.
    pub(crate) fn splice(&mut self, old: Range<usize>, new: &str) {
        let bytes: &mut GapList<u8> = &mut self.bytes;
        bytes.move_gap(old.end);
        bytes.gap.start = old.start;
        bytes.widen_gap(new.len(), 0);
        bytes.items[bytes.gap.start..][..new.len()].copy_from_slice(new.as_bytes());
        bytes.gap.start += new.len();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    impl Moves for i64 {
        type By = i64;
        fn moved(self, by: i64) -> i64 {
            self + by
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

    /// Changes at random places leave what they leave in a plain list.
    ///
    /// Red when an item is lost, doubled or moved by a change before it only once
    /// the gap comes by.
    #[test]
    fn a_list_with_a_gap_is_the_plain_list() {
        let mut random: Numbers = Numbers(3);
        let (mut list, mut plain): (PlaceList<i64>, Vec<i64>) = (PlaceList::default(), Vec::new());
        for step in 0..20_000_i64 {
            let start: usize = random.below(plain.len() + 1);
            let end: usize = start + random.below((plain.len() - start).min(5) + 1);
            match random.below(12) {
                0 => {
                    list.push(step);
                    plain.push(step);
                }
                1 if step % 97 == 0 => {
                    list.clear();
                    plain.clear();
                }
                2 => {
                    if let Some(last) = list.last_mut() {
                        *last += 7;
                        *plain.last_mut().expect("as long") += 7;
                    }
                }
                3..6 => {
                    list.move_from(start, step);
                    plain[start..].iter_mut().for_each(|item| *item += step);
                }
                _ => {
                    let new: Vec<i64> = (0..random.below(7) as i64).map(|add| step * 10 + add).collect();
                    list.splice(start..end, new.iter().copied(), -step);
                    plain.splice(start..end, new.iter().copied());
                    plain[start + new.len()..].iter_mut().for_each(|item| *item -= step);
                }
            }
            if step % 7 == 0 {
                assert_eq!((0..list.len()).map(|index| list.at(index)).collect::<Vec<i64>>(), plain, "after step {step}");
                assert_eq!((list.last(), list.get(plain.len())), (plain.last().copied(), None));
            }
        }
        assert!(plain.len() > 100, "a list to speak of: {}", plain.len());
    }

    /// The item looked for is found on both sides of the gap.
    #[test]
    fn a_place_is_found_wherever_the_gap_is() {
        for gap in 0..=20 {
            let mut list: PlaceList<i64> = PlaceList::default();
            (0..20).for_each(|item| list.push(item));
            list.move_from(gap, 100);
            for at in -1..=121 {
                let plain: usize = (0..20).filter(|index| list.at(*index) <= at).count();
                assert_eq!(list.partition_point(|item| *item <= at), plain, "{at} with the gap at {gap}");
            }
        }
    }

    /// Lines of letters of one to four bytes changed at random places are the
    /// plain text's.
    ///
    /// Red when a letter is cut in two, or what is in the gap is read as text.
    #[test]
    fn a_text_with_a_gap_is_the_plain_text() {
        let mut random: Numbers = Numbers(11);
        let (mut text, mut lines): (GapText, Vec<String>) = (GapText::default(), Vec::new());
        let start_of = |lines: &[String], line: usize| lines[..line].iter().map(String::len).sum::<usize>();
        for step in 0..6_000 {
            let first: usize = random.below(lines.len() + 1);
            let last: usize = first + random.below((lines.len() - first).min(2) + 1);
            let new: Vec<String> = (0..random.below(4)).map(|_| "aé漢🙂".chars().cycle().skip(random.below(4)).take(random.below(30)).collect()).collect();
            text.splice(start_of(&lines, first)..start_of(&lines, last), &new.concat());
            lines.splice(first..last, new);
            if step % 50 == 0 {
                let mut at: usize = 0;
                for line in &lines {
                    assert_eq!(text.slice(at..at + line.len()), line);
                    at += line.len();
                }
                assert_eq!(text.len(), at);
            }
        }
        assert!(text.len() > 10_000, "a text to speak of: {}", text.len());
    }
}
