//! Which items of a List with `row_height=` are in view, and which row
//! shows each.
//!
//! Needed so a List of 10,000 items makes, measures and places the few
//! rows that fit in its box. The rows' heights are written in the file,
//! so where every item lies is a running sum, known with no row made.

use crate::runtime::{Item, ItemKey, key_order};
use crate::units::Epx;

/// A row that shows no item, and an item that has no place.
pub(crate) const NONE: u32 = u32::MAX;

/// How many rows are made past the ones that fit: one above the view and
/// two below.
///
/// Needed so the keyboard's next row and a half-shown one have a row in
/// the frame they are asked for, and a slow scroll gives one row a new
/// item at a time.
const ROWS_PAST_THE_VIEW: u32 = 3;

/// An item of a windowed List.
#[derive(Clone, Debug)]
pub(crate) struct WindowItem {
    pub key: ItemKey,
    pub item: Item,
    /// How tall its type of row is.
    pub height: Epx,
    /// `level=` of a Tree's row; 0 in a List.
    pub level: u16,
    /// The state bits its row has: `SELECTED`, `OPENED`, `LEAF`,
    /// `DISABLED`.
    pub states: u16,
    /// Its place among the items that show (`RowWindow::shown`); `NONE`
    /// under a closed row.
    pub place: u32,
}

/// One row the List has made, and the item it shows.
#[derive(Clone, Copy, Debug)]
pub(crate) struct WindowRow {
    /// The item's index; `NONE` for a row that shows none.
    pub item: u32,
    /// The row has not been written with that item's values yet.
    pub is_stale: bool,
}

/// How much of the List is in view, as the last layout said.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WindowView {
    /// The height of the List's box.
    pub length: Epx,
    /// Where the rows start, from the top of the List's content (the
    /// statics above them).
    pub rows_start: Epx,
    /// `spacing=` between the rows.
    pub spacing: Epx,
}

/// The items of one windowed `repeat`, and its rows.
#[derive(Clone, Debug, Default)]
pub(crate) struct RowWindow {
    /// Every item, in the order code handed them.
    pub items: Vec<WindowItem>,
    /// The items' indices, sorted by key.
    by_key: Vec<u32>,
    /// The items that show, first to last: all of a List's, a Tree's
    /// that are under no closed row.
    pub shown: Vec<u32>,
    /// Per place in `shown`, the heights of the items before it, summed;
    /// one more at the end, the sum of all. The `spacing=` is not in it.
    sums: Vec<Epx>,
    /// Per row the pool made.
    pub rows: Vec<WindowRow>,
    /// The places the rows were last given, first and end.
    pub given: (u32, u32),
    /// Something other than a scroll changed which rows are needed.
    pub is_dirty: bool,
    /// `None` until the first layout.
    pub view: Option<WindowView>,
    /// The lowest height of a type: how many rows can fit.
    pub least_height: Epx,
    /// Scratch of `rows_to_give`: per place of the window, its row.
    row_at: Vec<u32>,
    /// Scratch: the rows free to take another item.
    spare: Vec<u32>,
}

impl RowWindow {
    /// The index of the item with key `key`.
    pub fn find(&self, key: &ItemKey) -> Option<u32> {
        self.by_key.binary_search_by(|at| key_order(&self.items[*at as usize].key, key)).ok().map(|at| self.by_key[at])
    }

    /// Takes `order`, the items' indices sorted by key, after the items
    /// changed (`Runtime::set_items` has sorted them to find two items
    /// with one key).
    pub fn set_key_order(&mut self, order: impl Iterator<Item = u32>) {
        self.by_key.clear();
        self.by_key.extend(order);
    }

    /// Turns `bit` off on every item and on for the items with one of
    /// `keys`. A key with no item is passed.
    pub fn set_bit_by_keys(&mut self, bit: u16, keys: &[ItemKey]) {
        for item in &mut self.items {
            item.states &= !bit;
        }
        for key in keys {
            if let Some(at) = self.find(key) {
                self.items[at as usize].states |= bit;
            }
        }
    }

    /// Starts the list of the items that show again: `show` adds them.
    pub fn start_shown(&mut self) {
        self.shown.clear();
        self.sums.clear();
        self.is_dirty = true;
    }

    /// Adds item `at` to the items that show, below the ones before it,
    /// or (`is_shown` false) takes its place away.
    pub fn show(&mut self, at: u32, is_shown: bool) {
        let item: &mut WindowItem = &mut self.items[at as usize];
        if !is_shown {
            item.place = NONE;
            return;
        }
        item.place = self.shown.len() as u32;
        let height: Epx = item.height;
        if self.sums.is_empty() {
            self.sums.push(Epx::ZERO);
        }
        let end: Epx = self.sums[self.sums.len() - 1] + height;
        self.sums.push(end);
        self.shown.push(at);
    }

    /// The heights of the items that show, summed, with no `spacing=`.
    pub fn heights(&self) -> Epx {
        self.sums.last().copied().unwrap_or(Epx::ZERO)
    }

    /// The length of all the rows that show, with `spacing` between them.
    pub fn length(&self, spacing: Epx) -> Epx {
        rows_length(self.heights(), self.shown.len() as u32, spacing)
    }

    /// The heights of the items before `place`, summed.
    pub fn sum_before(&self, place: u32) -> Epx {
        self.sums[place as usize]
    }

    /// Where the row at `place` starts and ends, from the top of the
    /// first row.
    pub fn span(&self, place: u32, spacing: Epx) -> (Epx, Epx) {
        let gaps: Epx = spacing * place as f32;
        (self.sums[place as usize] + gaps, self.sums[place as usize + 1] + gaps)
    }

    /// The first place whose row ends past `at`, or the last place.
    fn place_at(&self, at: Epx, spacing: Epx) -> u32 {
        let (mut low, mut high): (u32, u32) = (0, self.shown.len() as u32);
        while low < high {
            let middle: u32 = low + (high - low) / 2;
            if self.span(middle, spacing).1 > at {
                high = middle;
            } else {
                low = middle + 1;
            }
        }
        low.min((self.shown.len() as u32).saturating_sub(1))
    }

    /// The places to have rows for at the List's offset `scroll`: the
    /// ones in view and a few past them, first and end.
    ///
    /// Always as many places as the view can need at its fullest, so a
    /// scroll makes no row: it gives the ones there are other items.
    pub fn places_in_view(&self, scroll: Epx) -> (u32, u32) {
        let count: u32 = self.shown.len() as u32;
        let Some(view) = self.view.filter(|view| view.length > Epx::ZERO) else { return (0, 0) };
        let step: Epx = (self.least_height + view.spacing).max(Epx(1.0));
        let most: u32 = ((view.length / step).ceil() as u32).saturating_add(ROWS_PAST_THE_VIEW).min(count);
        let first: u32 = self.place_at(scroll - view.rows_start, view.spacing).saturating_sub(1).min(count - most);
        (first, first + most)
    }

    /// Gives the places `first..end` a row each: one that shows the
    /// place's item already, else one that no place needs. `is_kept`
    /// says which rows must keep the item they show (the keyboard's
    /// cursor or a press is in them).
    ///
    /// Calls `give(row, item)` for each row that gets another item. A
    /// `row` one past the last is to be made.
    pub fn give_rows(&mut self, first: u32, end: u32, is_kept: impl Fn(u32) -> bool, mut give: impl FnMut(&mut RowWindow, u32, u32)) {
        let mut row_at: Vec<u32> = std::mem::take(&mut self.row_at);
        let mut spare: Vec<u32> = std::mem::take(&mut self.spare);
        row_at.clear();
        row_at.resize((end - first) as usize, NONE);
        spare.clear();
        for (row, shows) in self.rows.iter().enumerate() {
            let place: u32 = if shows.item == NONE { NONE } else { self.items[shows.item as usize].place };
            if place != NONE && (first..end).contains(&place) {
                row_at[(place - first) as usize] = row as u32;
            } else if !is_kept(row as u32) {
                spare.push(row as u32);
            }
        }
        // The rows that show nothing go first: the others stay where they
        // are, for a scroll back.
        spare.sort_unstable_by_key(|row| self.rows[*row as usize].item == NONE);
        for (at, row) in row_at.iter().enumerate() {
            if *row == NONE {
                let row: u32 = spare.pop().unwrap_or(self.rows.len() as u32);
                let item: u32 = self.shown[first as usize + at];
                give(self, row, item);
            }
        }
        self.given = (first, end);
        self.is_dirty = false;
        self.row_at = row_at;
        self.spare = spare;
    }

    /// The row that shows item `item`.
    pub fn row_of_item(&self, item: u32) -> Option<u32> {
        self.rows.iter().position(|row| row.item == item).map(|row| row as u32)
    }
}

/// The length of `count` rows whose heights sum to `heights`, with
/// `spacing` between them.
pub(crate) fn rows_length(heights: Epx, count: u32, spacing: Epx) -> Epx {
    heights + spacing * count.saturating_sub(1) as f32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::ItemValue;

    /// `heights` as a window's items, all shown, in a view of `length`.
    fn window(heights: &[f32], length: f32, spacing: f32) -> RowWindow {
        let mut window = RowWindow { view: Some(WindowView { length: Epx(length), rows_start: Epx::ZERO, spacing: Epx(spacing) }), least_height: Epx(heights.iter().copied().fold(f32::MAX, f32::min)), ..RowWindow::default() };
        window.items = heights
            .iter()
            .enumerate()
            .map(|(i, height)| WindowItem { key: ItemKey::Int(i as i64), item: Item::Value(ItemValue::Int(i as i64)), height: Epx(*height), level: 0, states: 0, place: NONE })
            .collect();
        window.set_key_order(0..heights.len() as u32);
        window.start_shown();
        for at in 0..heights.len() as u32 {
            window.show(at, true);
        }
        window
    }

    /// The places given rows hold every place that is in view, at every
    /// offset, with rows of two heights; and there are as many at each.
    #[test]
    fn the_places_given_rows_cover_the_view() {
        let heights: Vec<f32> = (0..200).map(|i| if i % 7 == 0 { 44.0 } else { 20.0 }).collect();
        for spacing in [0.0, 3.0] {
            let window: RowWindow = window(&heights, 190.0, spacing);
            let range: f32 = window.length(Epx(spacing)).0 - 190.0;
            let mut counts: Vec<u32> = Vec::new();
            let mut offset: f32 = -30.0;
            while offset < range + 30.0 {
                let (first, end): (u32, u32) = window.places_in_view(Epx(offset));
                counts.push(end - first);
                for place in 0..200u32 {
                    let (top, bottom): (Epx, Epx) = window.span(place, Epx(spacing));
                    let is_in_view: bool = bottom.0 > offset && top.0 < offset + 190.0;
                    assert!(!is_in_view || (first..end).contains(&place), "offset {offset}: place {place} is in view and gets no row ({first}..{end})");
                }
                offset += 7.3;
            }
            assert!(counts.iter().all(|count| *count == counts[0]), "a scroll never needs more rows than another: {counts:?}");
        }
    }

    /// Scrolling one row on gives one row another item.
    #[test]
    fn one_step_gives_one_row() {
        let mut window: RowWindow = window(&[20.0; 100], 100.0, 0.0);
        let given = |window: &mut RowWindow, scroll: f32| -> Vec<(u32, u32)> {
            let (first, end): (u32, u32) = window.places_in_view(Epx(scroll));
            let mut out: Vec<(u32, u32)> = Vec::new();
            window.give_rows(first, end, |_| false, |window, row, item| {
                let shows: WindowRow = WindowRow { item, is_stale: true };
                match window.rows.get_mut(row as usize) {
                    Some(have) => *have = shows,
                    None => window.rows.push(shows),
                }
                out.push((row, item));
            });
            out
        };
        assert_eq!(given(&mut window, 0.0).len(), 8, "five in view and three past them");
        assert!(given(&mut window, 19.0).is_empty(), "the same rows are in view");
        assert!(given(&mut window, 21.0).is_empty(), "row 1 is at the top: the row above it is kept");
        assert_eq!(given(&mut window, 41.0), [(0, 8)], "the row of item 0 takes item 8");
    }

    #[test]
    fn items_are_found_by_key_and_empty_windows_have_no_place() {
        let mut window: RowWindow = window(&[20.0; 5], 100.0, 0.0);
        assert_eq!(window.find(&ItemKey::Int(3)), Some(3));
        assert_eq!(window.find(&ItemKey::Int(9)), None);
        window.start_shown();
        assert_eq!(window.places_in_view(Epx::ZERO), (0, 0));
        assert_eq!(window.length(Epx(4.0)), Epx::ZERO);
    }
}
