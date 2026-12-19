//! What an edit changed: the places, the letters that left and the letters
//! that came.

use std::ops::Range;

/// A byte of a text: where a caret stands, where a selection starts or
/// ends.
///
/// Needed as a type of its own because the letters shown can be others
/// than the text's: Markdown's stars are not shown, so a byte of what a
/// person sees is not a byte of the text code wrote.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SourceByte(pub usize);

/// One place a `Changes` changed: `old` in the text before, `new` in the
/// text after.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChangedPlace<'a> {
    pub old: Range<SourceByte>,
    pub new: Range<SourceByte>,
    /// The letters that left.
    pub old_text: &'a str,
    /// The letters that came.
    pub new_text: &'a str,
}

/// Every place that changed between one text and another, in the order of
/// the text.
///
/// Needed as the one form every edit takes: the text is changed by it, undo
/// is the same list turned round (`reversed`), a run of typing is many lists
/// put together (`then`), and whoever shows the text reads the changed
/// places alone (`TextEdit::take_changes`).
///
/// At least one unchanged letter stands between two places: places that
/// touch are one. So two lists that say the same are equal.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    places: Vec<Place>,
    /// The letters that left, one place after another.
    old_text: String,
    /// The letters that came, one place after another.
    new_text: String,
}

/// A place of a `Changes`, with where its letters start in the two strings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Place {
    old_start: usize,
    old_len: usize,
    new_start: usize,
    new_len: usize,
    old_text_start: usize,
    new_text_start: usize,
}

impl Place {
    fn old_end(&self) -> usize {
        self.old_start + self.old_len
    }

    fn new_end(&self) -> usize {
        self.new_start + self.new_len
    }
}

/// One of the two texts a `Changes` stands between.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Side {
    Old,
    New,
}

impl Changes {
    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    /// How many places changed.
    pub fn len(&self) -> usize {
        self.places.len()
    }

    /// The places, in the order of the text.
    pub fn places(&self) -> impl ExactSizeIterator<Item = ChangedPlace<'_>> + DoubleEndedIterator {
        self.places.iter().map(|place| ChangedPlace {
            old: SourceByte(place.old_start)..SourceByte(place.old_end()),
            new: SourceByte(place.new_start)..SourceByte(place.new_end()),
            old_text: &self.old_text[place.old_text_start..][..place.old_len],
            new_text: &self.new_text[place.new_text_start..][..place.new_len],
        })
    }

    /// Adds one place after those already in the list: the letters `at` of
    /// `text`, the text before, become `new`. Returns where `new` starts in
    /// the text after.
    ///
    /// WARNING: the places come in the order of the text and do not overlap;
    /// anything else panics.
    pub(crate) fn add(&mut self, text: &str, at: Range<usize>, new: &str) -> usize {
        let new_start: usize = match self.places.last() {
            Some(last) => {
                assert!(at.start >= last.old_end(), "edits come in the order of the text and do not overlap: {at:?} after {}", last.old_end());
                at.start - last.old_end() + last.new_end()
            }
            None => at.start,
        };
        let old: &str = &text[at.clone()];
        if old == new {
            return new_start;
        }
        self.push(at.start, new_start, old, new);
        new_start
    }

    /// Adds one place, or makes the last one longer when they touch.
    fn push(&mut self, old_start: usize, new_start: usize, old: &str, new: &str) {
        match self.places.last_mut() {
            Some(last) if last.old_end() == old_start => {
                last.old_len += old.len();
                last.new_len += new.len();
            }
            _ => self.places.push(Place { old_start, old_len: old.len(), new_start, new_len: new.len(), old_text_start: self.old_text.len(), new_text_start: self.new_text.len() }),
        }
        self.old_text.push_str(old);
        self.new_text.push_str(new);
    }

    /// Changes `text`, the text before, into the text after.
    pub fn apply(&self, text: &mut String) {
        match self.places.as_slice() {
            [] => {}
            [place] => text.replace_range(place.old_start..place.old_end(), &self.new_text),
            places => {
                let mut out: String = String::with_capacity(text.len() + self.new_text.len());
                let mut at: usize = 0;
                for place in places {
                    out.push_str(&text[at..place.old_start]);
                    out.push_str(&self.new_text[place.new_text_start..][..place.new_len]);
                    at = place.old_end();
                }
                out.push_str(&text[at..]);
                *text = out;
            }
        }
    }

    /// The list that brings the text before back.
    pub fn reversed(&self) -> Changes {
        Changes {
            places: self.places.iter().map(|place| Place { old_start: place.new_start, old_len: place.new_len, new_start: place.old_start, new_len: place.old_len, old_text_start: place.new_text_start, new_text_start: place.old_text_start }).collect(),
            old_text: self.new_text.clone(),
            new_text: self.old_text.clone(),
        }
    }

    /// This list and then `next`, as one: from the text before this one to
    /// the text after `next`.
    ///
    /// Used to undo a typed word in one step, and to read the changed places
    /// once after many edits.
    ///
    /// Both lists are walked over the text between them. Places of the two
    /// that touch there become one place.
    pub fn then(&self, next: &Changes) -> Changes {
        if self.is_empty() {
            return next.clone();
        }
        let mut out: Changes = Changes::default();
        let (first, second) = (&self.places, &next.places);
        let (mut a, mut b) = (0, 0);
        let (mut old, mut new) = (String::new(), String::new());
        while a < first.len() || b < second.len() {
            let start: usize = match (first.get(a), second.get(b)) {
                (Some(x), Some(y)) => x.new_start.min(y.old_start),
                (Some(x), None) => x.new_start,
                (None, Some(y)) => y.old_start,
                (None, None) => unreachable!("the loop ends with both lists"),
            };
            // The letters between the two texts this place covers.
            let mut end: usize = start;
            let (a_from, b_from) = (a, b);
            loop {
                if let Some(x) = first.get(a).filter(|x| x.new_start <= end) {
                    end = end.max(x.new_end());
                    a += 1;
                } else if let Some(y) = second.get(b).filter(|y| y.old_start <= end) {
                    end = end.max(y.old_end());
                    b += 1;
                } else {
                    break;
                }
            }
            let (a_here, b_here) = (&first[a_from..a], &second[b_from..b]);
            // What was there before: the letters the first list took out,
            // and between them letters it left alone, which the second list
            // took out.
            old.clear();
            let mut at: usize = start;
            for x in a_here {
                next.copy(Side::Old, at..x.new_start, &mut old);
                old.push_str(&self.old_text[x.old_text_start..][..x.old_len]);
                at = x.new_end();
            }
            next.copy(Side::Old, at..end, &mut old);
            // What is there after: the letters the second list put in, and
            // between them letters of the first it left alone.
            new.clear();
            at = start;
            for y in b_here {
                self.copy(Side::New, at..y.old_start, &mut new);
                new.push_str(&next.new_text[y.new_text_start..][..y.new_len]);
                at = y.old_end();
            }
            self.copy(Side::New, at..end, &mut new);
            if old != new {
                let old_start: usize = first[..a_from].last().map_or(start, |x| start - x.new_end() + x.old_end());
                let new_start: usize = second[..b_from].last().map_or(start, |y| start - y.old_end() + y.new_end());
                out.push(old_start, new_start, &old, &new);
            }
        }
        out
    }

    /// Copies the letters `range` of the old or the new text to `out`; each
    /// of them is inside a place of the list.
    fn copy(&self, side: Side, range: Range<usize>, out: &mut String) {
        if range.is_empty() {
            return;
        }
        let start_of = |place: &Place| if side == Side::Old { place.old_start } else { place.new_start };
        let index: usize = self.places.partition_point(|place| start_of(place) <= range.start) - 1;
        let place: &Place = &self.places[index];
        let (text, text_start) = if side == Side::Old { (&self.old_text, place.old_text_start) } else { (&self.new_text, place.new_text_start) };
        out.push_str(&text[text_start + range.start - start_of(place)..][..range.len()]);
    }

    /// Where the place `at` of the text before is in the text after. A place
    /// at an edge of changed letters, or inside them, goes to their start, or
    /// with `is_after` to their end.
    pub fn map(&self, at: SourceByte, is_after: bool) -> SourceByte {
        let at: usize = at.0;
        // The last place that starts at `at` or before.
        let index: usize = self.places.partition_point(|place| place.old_start <= at);
        let Some(place) = index.checked_sub(1).map(|i| &self.places[i]) else { return SourceByte(at) };
        if at > place.old_end() {
            return SourceByte(at - place.old_end() + place.new_end());
        }
        // At an edge, or inside.
        SourceByte(if is_after { place.new_end() } else { place.new_start })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A list from `(start, end, new letters)`.
    fn changes(text: &str, edits: &[(usize, usize, &str)]) -> Changes {
        let mut out = Changes::default();
        for (start, end, new) in edits {
            out.add(text, *start..*end, new);
        }
        out
    }

    fn applied(text: &str, changes: &Changes) -> String {
        let mut out = text.to_string();
        changes.apply(&mut out);
        out
    }

    #[test]
    fn a_list_changes_the_text_and_back() {
        let text = "one two three";
        let list = changes(text, &[(0, 3, "1"), (4, 4, "and "), (8, 13, "")]);
        assert_eq!(applied(text, &list), "1 and two ");
        assert_eq!(applied("1 and two ", &list.reversed()), text);
        assert_eq!(list.reversed().reversed(), list);
    }

    #[test]
    fn places_that_touch_are_one_place() {
        let list = changes("abcdef", &[(1, 2, "X"), (2, 3, "Y")]);
        assert_eq!(list.len(), 1);
        assert_eq!(applied("abcdef", &list), "aXYdef");
    }

    #[test]
    fn an_edit_that_changes_nothing_is_left_out() {
        assert!(changes("abc", &[(0, 2, "ab")]).is_empty());
    }

    #[test]
    fn two_lists_become_one() {
        let text = "hello";
        let first = changes(text, &[(5, 5, " w")]);
        let second = changes("hello w", &[(7, 7, "orld")]);
        let both = first.then(&second);
        assert_eq!(both, changes(text, &[(5, 5, " world")]));
        // Typed and taken back: nothing is left.
        let back = changes("hello w", &[(5, 7, "")]);
        assert!(first.then(&back).is_empty());
    }

    #[test]
    fn a_place_in_the_old_text_is_found_in_the_new_one() {
        let list = changes("abcdef", &[(2, 4, "XYZ")]);
        let at = |at: usize, is_after: bool| list.map(SourceByte(at), is_after).0;
        assert_eq!((at(1, false), at(1, true)), (1, 1));
        assert_eq!((at(2, false), at(2, true)), (2, 5));
        assert_eq!((at(3, false), at(3, true)), (2, 5));
        assert_eq!((at(4, false), at(4, true)), (2, 5));
        assert_eq!((at(5, false), at(6, true)), (6, 7));
        let insert = changes("ab", &[(1, 1, "__")]);
        assert_eq!((insert.map(SourceByte(1), false).0, insert.map(SourceByte(1), true).0), (1, 3));
    }
}
