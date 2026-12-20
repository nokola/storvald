//! Where a caret stands in a text whose letters are all as wide, counted with
//! no letter shaped: code in a code font.
//!
//! Needed because a key with many carets asks for the rows of the whole text:
//! Down with a caret at each of 28,000 places in a line of a megabyte shaped
//! every letter of it, a fifth of a second. Where a row ends is the same here
//! as in `parley`: the same crate says where a line may end (`icu_segmenter`),
//! and the rest is adding up (docs/todo-richtext.md/RT8.14).

use gogo_ui::field::{CaretPlace, CaretPlaces};
use gogo_ui::{Epx, LetterRoom, Px, PxPerEpx};
use icu_segmenter::LineSegmenter;
use icu_segmenter::options::LineBreakOptions;

/// Every letter that is counted: those of ASCII that are drawn.
const LETTERS: std::ops::RangeInclusive<u8> = b' '..=b'~';

/// What a face is asked to tell whether its letters are all as wide: each of
/// them, then what code fonts draw as one sign (`->`).
pub(crate) const SAMPLE: &str = " !\"#$%&'()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[\\]^_`abcdefghijklmnopqrstuvwxyz{|}~ -> => <- <= >= == != === !== // /* */ :: .. ... && || ++ -- ** ## __ ~~ |> <| www fi fl ffi";

/// How many faces and sizes are remembered: a window has a few.
const MOST_KEPT: usize = 16;

/// How wide a letter is in each face and size that was asked for, in pixels.
/// `None`: its letters have widths of their own.
#[derive(Default)]
pub(crate) struct FixedPitches(Vec<(Option<String>, Px, Option<f32>)>);

impl FixedPitches {
    /// What was found for the face `font` at `size`. `None`: it was not asked
    /// yet.
    pub(crate) fn get(&self, font: Option<&str>, size: Px) -> Option<Option<f32>> {
        self.0.iter().find(|(kept, at, _)| kept.as_deref() == font && *at == size).map(|(_, _, pitch)| *pitch)
    }

    pub(crate) fn keep(&mut self, font: Option<&str>, size: Px, pitch: Option<f32>) {
        if self.0.len() == MOST_KEPT {
            self.0.clear();
        }
        self.0.push((font.map(str::to_string), size, pitch));
    }
}

/// Whether `paragraph` has no other letters than those counted. A tab is one:
/// it goes to the next column.
pub(crate) fn is_counted(paragraph: &str) -> bool {
    paragraph.bytes().all(|letter| LETTERS.contains(&letter))
}

/// Adds the places of `paragraph` to `out`, as `TextEngine::caret_places` does:
/// each letter is `pitch` pixels wide, and a row holds `max_width`. `rooms`:
/// those after its letters, by their places in it.
///
/// Gotcha: the widths are added up letter by letter, as `parley` does.
/// `pitch * count` is another number in its last digits, and a row that is
/// just full would end a letter apart.
pub(crate) fn add_places(paragraph: &str, pitch: f32, max_width: Px, px_per_epx: PxPerEpx, rooms: &[LetterRoom], out: &mut CaretPlaces) {
    let letters: &[u8] = paragraph.as_bytes();
    let first: usize = out.places.len();
    out.places.reserve(letters.len() + 1);
    // Asked from the first row that is full on: most lines of code have none.
    let mut ends = None;
    let (mut line, mut row_start, mut word_start): (u32, usize, usize) = (out.line_widths.len() as u32, 0, 0);
    let (mut at, mut x): (usize, f32) = (0, 0.0);
    // The room of the next letter that has one: a row that starts again takes
    // its letters' rooms again.
    let mut room_at: usize = 0;
    while at < letters.len() {
        let room: Option<&LetterRoom> = rooms.get(room_at).filter(|room| room.at as usize == at);
        let next: f32 = x + room.map_or(pitch, |room| pitch + (room.room * px_per_epx).0);
        // A space goes over the edge, and a row has one letter at least.
        if next > max_width.0 && letters[at] != b' ' && at > row_start {
            let ends = ends.get_or_insert_with(|| LineSegmenter::new_for_non_complex_scripts(LineBreakOptions::default()).segment_latin1(letters).peekable());
            while let Some(place) = ends.next_if(|place| *place <= at) {
                word_start = place;
            }
            // A word wider than the row is cut where the row is full.
            let start: usize = if word_start > row_start { word_start } else { at };
            let spaces: usize = letters[row_start..start].iter().rev().take_while(|letter| **letter == b' ').count();
            let width: Epx = out.places.get(first + start - spaces).map_or(Px(x) / px_per_epx, |place| place.x);
            out.line_widths.push(width);
            out.places.truncate(first + start);
            (line, row_start, at, x) = (line + 1, start, start, 0.0);
            room_at = rooms.partition_point(|room| (room.at as usize) < start);
            continue;
        }
        out.places.push(CaretPlace { line, x: Px(x) / px_per_epx });
        (at, x) = (at + 1, next);
        room_at += usize::from(room.is_some());
    }
    out.line_widths.push(Px(x) / px_per_epx);
    out.places.push(CaretPlace { line, x: Px(x) / px_per_epx });
}
