//! What a frame shows, cell by cell, and which parts of a window differ
//! between two frames.
//!
//! Needed because a GPU's time for a frame of UI is the pixels it paints, and
//! most frames change few of them: a ring of 20 epx that turns painted eight
//! million pixels sixty times a second on a 4K screen.
//!
//! The screen is cut into cells. Each holds one number made of all that is
//! drawn in it, in order: two frames with the same number in a cell show the
//! same pixels there. So a box that comes or goes in one place changes no
//! cell elsewhere, whatever it does to the order of the quads.
//!
//! No GPU here, so tests check it as numbers.

use std::sync::atomic::{AtomicU64, Ordering};

use gogo_ui::WholeSizePx;

use crate::hidden::{AreaPx, around, shared, size_px};

/// The side of a cell, in device pixels.
///
/// Smaller cells paint less around a small change, and cost more numbers for
/// each large box.
const CELL_PX: u32 = 128;

/// The most parts a frame is painted in: each goes through the frame's draw
/// calls again.
const MOST_PARTS: usize = 8;

/// A frame with more of it changed than this share is painted whole.
const WHOLE_FROM_SHARE: f32 = 0.5;

/// What the frame last prepared shows, cell by cell (`UiRenderer::cells`).
///
/// A host keeps a copy with each picture it paints into (a window has two or
/// three that take turns), and asks `changed_since` before it paints into
/// that picture again.
#[derive(Clone, Debug, Default)]
pub struct FrameCells {
    screen: WholeSizePx,
    cells: Vec<u64>,
    /// Where the program's own draw calls draw (`add_code`).
    code_areas: Vec<AreaPx>,
}

/// Which parts of a picture to paint, so that it shows a frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangedParts {
    /// All of it.
    Whole,
    /// These; none when the picture shows the frame already.
    Parts(Parts),
}

/// Rectangles in device pixels (x, y, width, height) that do not overlap, a
/// few at most.
///
/// Needed in place of a `Vec`, so that a frame allocates nothing for them.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub struct Parts {
    /// The ones from `count` on are zeros.
    areas: [AreaPx; MOST_PARTS],
    count: usize,
}

impl std::ops::Deref for Parts {
    type Target = [AreaPx];

    fn deref(&self) -> &[AreaPx] {
        &self.areas[..self.count]
    }
}

impl std::fmt::Debug for Parts {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.iter()).finish()
    }
}

impl Parts {
    /// The most there can be.
    pub const MOST: usize = MOST_PARTS;

    /// Adds `run`, changed cells beside each other in one row, which lies
    /// under all that were added before or beside them: to the part that ends
    /// right above it with the same sides, when there is one.
    ///
    /// With no room for one more, the two parts that follow each other and
    /// cost the fewest pixels more as one are joined first. They may then
    /// reach over others (`join_overlapping`).
    fn add_run(&mut self, run: AreaPx) {
        let count: usize = self.count;
        if let Some(above) = self.areas[..count].iter_mut().rev().find(|part| part[0] == run[0] && part[2] == run[2] && part[1] + part[3] == run[1]) {
            above[3] += run[3];
            return;
        }
        if count == MOST_PARTS {
            let cost = |at: &usize| -> u64 {
                let (a, b): (AreaPx, AreaPx) = (self.areas[*at], self.areas[*at + 1]);
                size_px(around(a, b)).saturating_sub(size_px(a) + size_px(b))
            };
            let at: usize = (0..count - 1).min_by_key(cost).unwrap_or(0);
            self.join(at, at + 1);
        }
        self.areas[self.count] = run;
        self.count += 1;
    }

    /// Makes one part of those at `a` and `b`, which comes later.
    fn join(&mut self, a: usize, b: usize) {
        self.areas[a] = around(self.areas[a], self.areas[b]);
        self.areas.copy_within(b + 1..self.count, b);
        self.count -= 1;
        self.areas[self.count] = [0; 4];
    }

    /// Makes one part of those that touch `area`.
    ///
    /// Returns true when there were two or more.
    fn join_touching(&mut self, area: AreaPx) -> bool {
        let count_before: usize = self.count;
        let touches = |part: &AreaPx| size_px(shared(*part, area)) > 0;
        if let Some(first) = self.iter().position(touches) {
            while let Some(next) = self[first + 1..].iter().position(touches) {
                self.join(first, first + 1 + next);
            }
        }
        self.count < count_before
    }

    /// Joins the parts that overlap.
    ///
    /// Needed because a pixel painted in two parts would get its see-through
    /// boxes twice.
    fn join_overlapping(&mut self) {
        let overlaps = |parts: &Parts| (0..parts.len()).flat_map(|a| (a + 1..parts.len()).map(move |b| (a, b))).find(|&(a, b)| size_px(shared(parts[a], parts[b])) > 0);
        while let Some((a, b)) = overlaps(self) {
            self.join(a, b);
        }
    }
}

/// Stands for what a texture holds, or for what a program's own draw calls
/// show: where a frame has the id an earlier one had, it shows the same pixels.
///
/// Needed because neither a texture's handle nor the place of a `Surface
/// draw=gpu` says that other pixels are in it now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ContentId(u64);

impl ContentId {
    /// An id that no other call gives: for pixels that may be like none
    /// before.
    pub fn next() -> ContentId {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        ContentId(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    pub(crate) fn number(self) -> u64 {
        self.0
    }
}

/// One number made of `value` and what `before` was made of. Not the same for
/// the two the other way round.
pub(crate) fn mix(before: u64, value: u64) -> u64 {
    let mixed: u64 = add_word(before, value);
    mixed ^ (mixed >> 32)
}

/// `mix` in fewer steps, for many words after each other: `mix` the last
/// number, so that its lower bits too are of every word.
fn add_word(before: u64, word: u64) -> u64 {
    (before.rotate_left(5) ^ word).wrapping_mul(0x9E37_79B9_7F4A_7C15)
}

/// One number made of `bytes`.
///
/// Mechanism: four numbers side by side, each of every fourth eight bytes,
/// made one at the end. A processor works out the four at once: this runs for
/// every letter of every frame.
pub(crate) fn number_of(bytes: &[u8]) -> u64 {
    let (words, rest) = bytes.as_chunks::<8>();
    let (fours, last) = words.as_chunks::<4>();
    let mut numbers: [u64; 4] = [bytes.len() as u64, 1, 2, 3];
    for four in fours {
        for (number, word) in numbers.iter_mut().zip(four) {
            *number = add_word(*number, u64::from_ne_bytes(*word));
        }
    }
    let whole: u64 = numbers.into_iter().chain(last.iter().map(|word| u64::from_ne_bytes(*word))).reduce(mix).unwrap_or(0);
    rest.iter().fold(whole, |number, byte| mix(number, u64::from(*byte)))
}

/// A thing drawn, as `FrameCells::add` takes it.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Drawn {
    /// One color over `edges` (left, top, right, bottom), square and with no
    /// border: in a cell only the color and the part of the box in that cell
    /// count.
    Flat { edges: [f32; 4], color: u64, is_opaque: bool },
    /// Anything else, by the number of all that decides its pixels.
    Other(u64),
}

impl FrameCells {
    /// Forgets the frame before, for one of `screen`.
    pub(crate) fn begin(&mut self, screen: WholeSizePx) {
        let count: u32 = screen.w.div_ceil(CELL_PX) * screen.h.div_ceil(CELL_PX);
        self.screen = screen;
        self.code_areas.clear();
        self.cells.clear();
        self.cells.resize(count as usize, 0);
    }

    /// Adds `drawn`, over all that was added before: it touches no pixel
    /// outside `touched`, and none outside `clip`.
    pub(crate) fn add(&mut self, touched: AreaPx, clip: AreaPx, drawn: Drawn) {
        let area: AreaPx = shared(shared(touched, clip), [0, 0, self.screen.w, self.screen.h]);
        if size_px(area) == 0 {
            return;
        }
        let column_count: u32 = self.screen.w.div_ceil(CELL_PX);
        for row in area[1] / CELL_PX..=(area[1] + area[3] - 1) / CELL_PX {
            for column in area[0] / CELL_PX..=(area[0] + area[2] - 1) / CELL_PX {
                let cell: AreaPx = [column * CELL_PX, row * CELL_PX, CELL_PX, CELL_PX];
                let number: &mut u64 = &mut self.cells[(row * column_count + column) as usize];
                let clip_here: AreaPx = shared(clip, cell);
                let is_clipped: bool = clip_here != cell;
                match drawn {
                    Drawn::Flat { edges: [left, top, right, bottom], color, is_opaque } => {
                        let [cell_left, cell_top, cell_right, cell_bottom]: [f32; 4] = [cell[0] as f32, cell[1] as f32, (cell[0] + CELL_PX) as f32, (cell[1] + CELL_PX) as f32];
                        if left <= cell_left && top <= cell_top && right >= cell_right && bottom >= cell_bottom {
                            // All of the cell: what is under an opaque one
                            // does not count.
                            *number = mix(if is_opaque && !is_clipped { 1 } else { *number }, color);
                        } else {
                            let here: [f32; 4] = [left.max(cell_left), top.max(cell_top), right.min(cell_right), bottom.min(cell_bottom)];
                            *number = here.iter().fold(mix(*number, color), |number, edge| mix(number, u64::from(edge.to_bits())));
                        }
                    }
                    Drawn::Other(value) => *number = mix(*number, value),
                }
                if is_clipped {
                    *number = clip_here.iter().fold(*number, |number, edge| mix(number, u64::from(*edge)));
                }
            }
        }
    }

    /// `add`, for what the program's own draw calls draw in `area`.
    ///
    /// Needed apart because each part that reaches into `area` runs all of those
    /// calls: a part there takes in the others (`changed_since`), so that a 3D
    /// world is drawn once a frame.
    pub(crate) fn add_code(&mut self, area: AreaPx, value: u64) {
        self.add(area, area, Drawn::Other(value));
        self.code_areas.push(area);
    }

    /// Counts what shows in `area` as unlike any frame: whatever is compared
    /// with these cells is painted anew there.
    ///
    /// Needed by a host that painted something of its own over the frame, as
    /// a debug view does.
    pub fn forget(&mut self, area: [u32; 4]) {
        let whole: AreaPx = [0, 0, self.screen.w, self.screen.h];
        self.add(area, whole, Drawn::Other(ContentId::next().number()));
    }

    /// Which parts of a picture that shows `before` to paint, so that it
    /// shows this frame.
    pub fn changed_since(&self, before: &FrameCells) -> ChangedParts {
        if self.screen != before.screen || self.cells.len() != before.cells.len() {
            return ChangedParts::Whole;
        }
        let column_count: usize = self.screen.w.div_ceil(CELL_PX) as usize;
        let mut parts = Parts::default();
        for (row, (cells, cells_before)) in self.cells.chunks(column_count.max(1)).zip(before.cells.chunks(column_count.max(1))).enumerate() {
            let mut column: usize = 0;
            while column < cells.len() {
                let first: usize = column;
                while column < cells.len() && cells[column] != cells_before[column] {
                    column += 1;
                }
                if column > first {
                    parts.add_run([first as u32 * CELL_PX, row as u32 * CELL_PX, (column - first) as u32 * CELL_PX, CELL_PX]);
                }
                column += 1;
            }
        }
        parts.join_overlapping();
        while self.code_areas.iter().fold(false, |is_joined, area| parts.join_touching(*area) || is_joined) {
            parts.join_overlapping();
        }
        for part in &mut parts.areas {
            *part = shared(*part, [0, 0, self.screen.w, self.screen.h]);
        }
        let painted: u64 = parts.iter().map(|part| size_px(*part)).sum();
        let whole: u64 = u64::from(self.screen.w) * u64::from(self.screen.h);
        if painted as f32 > whole as f32 * WHOLE_FROM_SHARE { ChangedParts::Whole } else { ChangedParts::Parts(parts) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: WholeSizePx = WholeSizePx::new(1280, 1000);
    const ALL: AreaPx = [0, 0, 1280, 1000];

    fn frame(draw: impl FnOnce(&mut FrameCells)) -> FrameCells {
        let mut cells = FrameCells::default();
        cells.begin(SCREEN);
        cells.add(ALL, ALL, flat(ALL, 7, true));
        draw(&mut cells);
        cells
    }

    fn flat([x, y, w, h]: AreaPx, color: u64, is_opaque: bool) -> Drawn {
        Drawn::Flat { edges: [x as f32, y as f32, (x + w) as f32, (y + h) as f32], color, is_opaque }
    }

    fn parts(of: &FrameCells, since: &FrameCells) -> Parts {
        match of.changed_since(since) {
            ChangedParts::Parts(parts) => parts,
            ChangedParts::Whole => panic!("the whole frame"),
        }
    }

    /// A ring that turns changes the cell it is in, and a letter more before
    /// it in the order of the quads changes only its own.
    #[test]
    fn a_small_change_is_one_small_part() {
        let ring: AreaPx = [300, 10, 30, 30];
        let before: FrameCells = frame(|cells| cells.add(ring, ALL, Drawn::Other(1)));
        let turned: FrameCells = frame(|cells| cells.add(ring, ALL, Drawn::Other(2)));
        assert_eq!(*parts(&turned, &before), [[256, 0, 128, 128]]);
        assert!(parts(&before, &before.clone()).is_empty());
        let typed: FrameCells = frame(|cells| {
            cells.add([1000, 900, 10, 20], ALL, Drawn::Other(9));
            cells.add(ring, ALL, Drawn::Other(1));
        });
        assert_eq!(*parts(&typed, &before), [[896, 896, 128, 104]]);
    }

    /// What an opaque box covers does not count, and of a flat box only the
    /// cells its edges move in do.
    #[test]
    fn only_what_shows_counts() {
        let pane: AreaPx = [0, 100, 1280, 900];
        let under = |value: u64| frame(|cells| {
            cells.add([600, 600, 30, 30], ALL, Drawn::Other(value));
            cells.add(pane, ALL, flat(pane, 3, true));
        });
        assert!(parts(&under(1), &under(2)).is_empty(), "under the pane");
        let see_through = |value: u64| frame(|cells| {
            cells.add([600, 600, 30, 30], ALL, Drawn::Other(value));
            cells.add(pane, ALL, flat(pane, 3, false));
        });
        assert_eq!(*parts(&see_through(1), &see_through(2)), [[512, 512, 128, 128]]);
        let wide = |width: u32| frame(|cells| cells.add([0, 0, width, 1000], ALL, flat([0, 0, width, 1000], 5, true)));
        assert_eq!(*parts(&wide(300), &wide(310)), [[256, 0, 128, 1000]], "the pane's side moved");
    }

    /// Two things the other way round are another picture, and so is one under
    /// another clip.
    #[test]
    fn order_and_clip_count() {
        let at: AreaPx = [200, 200, 20, 20];
        let two = |first: u64, second: u64| frame(|cells| {
            cells.add(at, ALL, Drawn::Other(first));
            cells.add(at, ALL, Drawn::Other(second));
        });
        assert_eq!(*parts(&two(1, 2), &two(2, 1)), [[128, 128, 128, 128]]);
        let clipped = |height: u32| frame(|cells| cells.add(at, [0, 0, 1280, height], Drawn::Other(1)));
        assert_eq!(*parts(&clipped(210), &clipped(212)), [[128, 128, 128, 128]]);
        assert!(parts(&clipped(600), &clipped(700)).is_empty(), "the clip's side is in other cells");
    }

    /// A part something was painted over is painted anew, by a frame that
    /// shows the same.
    #[test]
    fn a_forgotten_part_is_painted_anew() {
        let frame: FrameCells = frame(|_| {});
        let mut shown: FrameCells = frame.clone();
        shown.forget([300, 10, 30, 30]);
        assert_eq!(*parts(&frame, &shown), [[256, 0, 128, 128]]);
    }

    /// The program's own draw calls run once for a frame: two parts that reach
    /// into what they draw are one, with the part between them too.
    #[test]
    fn parts_that_reach_into_what_code_draws_are_one() {
        let world: AreaPx = [0, 0, 700, 128];
        let dots = |value: u64, worlds: u64| frame(|cells| {
            cells.add_code(world, worlds);
            for x in [10, 400, 900] {
                cells.add([x, 100, 8, 8], ALL, Drawn::Other(value));
            }
            cells.add([10, 600, 8, 8], ALL, Drawn::Other(value));
        });
        assert_eq!(*parts(&dots(2, 1), &dots(1, 1)), [[0, 0, 512, 128], [896, 0, 128, 128], [0, 512, 128, 128]]);
        assert_eq!(*parts(&dots(1, 2), &dots(1, 1)), [[0, 0, 768, 128]], "what the code draws changed");
    }

    /// Changes all over are few parts that do not overlap and hold them all;
    /// most of the window changed, or another size: whole.
    #[test]
    fn many_changes_are_few_parts() {
        let mut seed: u32 = 5;
        let mut below = |end: u32| -> u32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % end
        };
        let mut part_count: usize = 0;
        for _ in 0..500 {
            let dots: Vec<AreaPx> = (0..1 + below(14)).map(|_| [below(1270), below(990), 8, 8]).collect();
            let dotted: FrameCells = frame(|cells| dots.iter().for_each(|dot| cells.add(*dot, ALL, Drawn::Other(1))));
            let ChangedParts::Parts(parts) = dotted.changed_since(&frame(|_| {})) else { continue };
            part_count += parts.len();
            assert!(!parts.is_empty() && parts.len() <= MOST_PARTS, "{parts:?}");
            for (at, part) in parts.iter().enumerate() {
                assert!(parts[at + 1..].iter().all(|other| size_px(shared(*part, *other)) == 0), "{parts:?}");
            }
            for dot in &dots {
                let inside: u64 = parts.iter().map(|part| size_px(shared(*part, *dot))).sum();
                assert_eq!(inside, size_px(shared(*dot, ALL)), "{dot:?} in {parts:?}");
            }
        }
        assert!(part_count > 500, "{part_count}");
        let other: FrameCells = frame(|cells| cells.add(ALL, ALL, flat(ALL, 8, true)));
        assert_eq!(other.changed_since(&frame(|_| {})), ChangedParts::Whole);
        assert_eq!(frame(|_| {}).changed_since(&FrameCells::default()), ChangedParts::Whole);
    }
}
