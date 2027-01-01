//! Which part of a big box still shows under the opaque boxes above it.
//!
//! Needed because a window's backgrounds lie on each other (the window's, a
//! page's in it, a pane's in that) and the GPU paints each in full: on a 4K
//! screen a repaint's time is those pixels, and all but the top one are
//! never seen.
//!
//! No GPU here, so tests check it as numbers. `UiRenderer::leave_out_hidden`
//! uses it.

/// A rectangle in whole device pixels: x, y, width, height, as a scissor is.
pub(crate) type AreaPx = [u32; 4];

/// The most pieces one box is drawn in: each is a draw call.
const MOST_PIECES: usize = 8;

/// A box of the frame large enough to be worth cutting, or to cut others.
#[derive(Clone, Copy, Debug)]
pub(crate) struct BigQuad {
    /// Its place in the frame's quads: a later one is drawn over it.
    pub quad: u32,
    /// Every pixel it may touch, inside its clip.
    pub touched: AreaPx,
    /// The pixels where nothing below it shows; no area for a box that is
    /// see-through, rounded or masked.
    pub hides: AreaPx,
}

/// The parts of a box left to draw. They do not overlap.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Pieces {
    areas: [AreaPx; MOST_PIECES],
    count: usize,
}

impl Pieces {
    const NONE: Pieces = Pieces { areas: [[0; 4]; MOST_PIECES], count: 0 };

    pub fn areas(&self) -> &[AreaPx] {
        &self.areas[..self.count]
    }

    /// Adds `area`, unless it is empty.
    ///
    /// Returns false when there is no room for it.
    fn add(&mut self, area: AreaPx) -> bool {
        if size_px(area) == 0 {
            return true;
        }
        let Some(free) = self.areas.get_mut(self.count) else { return false };
        *free = area;
        self.count += 1;
        true
    }

    /// These pieces with `hidden` taken off each.
    ///
    /// Returns `None` when more than `MOST_PIECES` would be left.
    fn without(&self, hidden: AreaPx) -> Option<Pieces> {
        let mut left: Pieces = Pieces::NONE;
        for &piece in self.areas() {
            let cut: AreaPx = shared(piece, hidden);
            let is_added: bool = if size_px(cut) == 0 {
                left.add(piece)
            } else {
                let [x, y, w, h] = piece;
                let [cut_x, cut_y, cut_w, cut_h] = cut;
                // Above and below the cut in full width, then beside it.
                left.add([x, y, w, cut_y - y])
                    && left.add([x, cut_y + cut_h, w, y + h - cut_y - cut_h])
                    && left.add([x, cut_y, cut_x - x, cut_h])
                    && left.add([cut_x + cut_w, cut_y, x + w - cut_x - cut_w, cut_h])
            };
            if !is_added {
                return None;
            }
        }
        Some(left)
    }
}

/// What is left to draw of `quads[at]` under the ones after it, which are
/// drawn over it.
///
/// Gotcha: part of what is left may be hidden too. A box above that hides
/// less than `least_px` of it is passed over, and so is one that would leave
/// too many pieces: a draw call costs more than those pixels.
///
/// Returns `None` when all of it is left: it is drawn as it is.
pub(crate) fn pieces_left(quads: &[BigQuad], at: usize, least_px: u64) -> Option<Pieces> {
    let touched: AreaPx = quads[at].touched;
    let mut left: Pieces = Pieces::NONE;
    left.add(touched);
    let mut is_cut: bool = false;
    for above in &quads[at + 1..] {
        if size_px(shared(touched, above.hides)) < least_px {
            continue;
        }
        if let Some(cut) = left.without(above.hides) {
            left = cut;
            is_cut = true;
        }
        if left.count == 0 {
            break;
        }
    }
    is_cut.then_some(left)
}

/// Whether the opaque boxes among `quads` cover every pixel of `whole`.
///
/// Gotcha: false too where they lie so that `MOST_PIECES` do not describe
/// what is left on the way. Many boxes side by side are such a case, one box
/// over all of it is not.
pub(crate) fn is_all_hidden(whole: AreaPx, quads: &[BigQuad]) -> bool {
    let mut left: Pieces = Pieces::NONE;
    left.add(whole);
    for quad in quads {
        left = left.without(quad.hides).unwrap_or(left);
    }
    left.count == 0
}

pub(crate) fn size_px(area: AreaPx) -> u64 {
    area[2] as u64 * area[3] as u64
}

/// The pixels that lie wholly in `rect` (x, y, width, height).
///
/// Needed because a box's edge may run between two pixels, as the
/// background of a run of text does: the pixels under that edge are
/// see-through.
pub(crate) fn px_wholly_in([x, y, w, h]: [f32; 4]) -> AreaPx {
    area_of(x.ceil(), y.ceil(), (x + w).floor(), (y + h).floor())
}

/// The pixels `rect` (x, y, width, height) may touch, and one more on each
/// side: a circle's smoothed edge.
pub(crate) fn px_touched_by([x, y, w, h]: [f32; 4]) -> AreaPx {
    // `floor` and `ceil` are calls on a PC, and this runs for every letter.
    // A number below 0 becomes 0 as a `u32`.
    let after = |edge: f32| -> u32 { (edge as u32).saturating_add(1 + u32::from(edge > edge as u32 as f32)) };
    let (left, top): (u32, u32) = ((x - 1.0) as u32, (y - 1.0) as u32);
    [left, top, after(x + w).saturating_sub(left), after(y + h).saturating_sub(top)]
}

/// The rectangle between four edges, each a whole number of pixels. An edge
/// left of the screen or above it counts as the screen's own.
fn area_of(left: f32, top: f32, right: f32, bottom: f32) -> AreaPx {
    // A number below 0 becomes 0 as a `u32`.
    let (x, y): (u32, u32) = (left as u32, top as u32);
    [x, y, (right as u32).saturating_sub(x), (bottom as u32).saturating_sub(y)]
}

/// The pixels `a` and `b` share; no area when there are none.
pub(crate) fn shared(a: AreaPx, b: AreaPx) -> AreaPx {
    let (x, y): (u32, u32) = (a[0].max(b[0]), a[1].max(b[1]));
    let (right, bottom): (u32, u32) = ((a[0] + a[2]).min(b[0] + b[2]), (a[1] + a[3]).min(b[1] + b[3]));
    [x, y, right.saturating_sub(x), bottom.saturating_sub(y)]
}

/// The smallest rectangle that holds `a` and `b`, each of some area.
pub(crate) fn around(a: AreaPx, b: AreaPx) -> AreaPx {
    let (x, y): (u32, u32) = (a[0].min(b[0]), a[1].min(b[1]));
    [x, y, (a[0] + a[2]).max(b[0] + b[2]) - x, (a[1] + a[3]).max(b[1] + b[3]) - y]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn opaque(quad: u32, area: AreaPx) -> BigQuad {
        BigQuad { quad, touched: area, hides: area }
    }

    /// A window with a page under its title bar, and two panes with a line
    /// between them in that page: the window is drawn as its title bar alone,
    /// the page as the line alone.
    #[test]
    fn a_background_is_drawn_where_it_shows_alone() {
        let quads: [BigQuad; 4] = [opaque(0, [0, 0, 1000, 800]), opaque(1, [0, 40, 1000, 760]), opaque(5, [0, 40, 299, 760]), opaque(9, [300, 40, 700, 760])];
        let left = |at: usize| pieces_left(&quads, at, 1000).map(|left| left.areas().to_vec());
        assert_eq!(left(0), Some(vec![[0, 0, 1000, 40]]));
        assert_eq!(left(1), Some(vec![[299, 40, 1, 760]]));
        assert_eq!(left(2), None);
        assert_eq!(left(3), None);
    }

    /// What is under a box that hides nothing is drawn in full, and a box
    /// below hides nothing of the one above.
    #[test]
    fn a_see_through_box_hides_nothing() {
        let see_through = BigQuad { quad: 1, touched: [0, 0, 100, 100], hides: [0; 4] };
        assert!(pieces_left(&[opaque(0, [0, 0, 100, 100]), see_through], 0, 1).is_none());
        assert!(pieces_left(&[opaque(0, [0, 0, 100, 100]), see_through], 1, 1).is_none());
    }

    /// Two panes side by side cover the window, and do not with a line of
    /// one pixel between them.
    #[test]
    fn a_window_is_covered_when_no_pixel_is_left() {
        let window: AreaPx = [0, 0, 1000, 800];
        assert!(is_all_hidden(window, &[opaque(0, window)]));
        assert!(is_all_hidden(window, &[opaque(0, [0, 0, 300, 800]), opaque(1, [300, 0, 700, 800])]));
        assert!(!is_all_hidden(window, &[opaque(0, [0, 0, 299, 800]), opaque(1, [300, 0, 700, 800])]));
        assert!(!is_all_hidden(window, &[BigQuad { quad: 0, touched: window, hides: [0; 4] }]));
        assert!(!is_all_hidden(window, &[]));
    }

    /// A pixel an edge runs through is touched and not covered, and a box that
    /// begins outside the screen ends where it does.
    #[test]
    fn a_pixel_under_an_edge_is_not_hidden() {
        assert_eq!(px_wholly_in([10.5, 20.0, 30.0, 40.25]), [11, 20, 29, 40]);
        assert_eq!(px_touched_by([10.5, 20.0, 30.0, 40.25]), [9, 19, 33, 43]);
        assert_eq!(px_wholly_in([-10.0, -5.5, 30.0, 40.0]), [0, 0, 20, 34]);
        assert_eq!(size_px(px_wholly_in([10.25, 0.0, 0.5, 100.0])), 0);
    }

    /// Boxes at random places: each pixel of the lowest is in one piece when
    /// it shows, and in no two; one that is in none is hidden.
    #[test]
    fn no_pixel_that_shows_is_left_out() {
        const SIDE: u32 = 24;
        let mut seed: u32 = 7;
        let mut below = |end: u32| -> u32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 16) % end
        };
        let mut cut_count: usize = 0;
        for _ in 0..2000 {
            let quads: Vec<BigQuad> = (0..6)
                .map(|quad| {
                    let (x, y): (u32, u32) = (below(SIDE), below(SIDE));
                    opaque(quad, [x, y, 1 + below(SIDE - x), 1 + below(SIDE - y)])
                })
                .collect();
            let Some(left) = pieces_left(&quads, 0, 1) else { continue };
            cut_count += 1;
            let is_in = |area: AreaPx, x: u32, y: u32| size_px(shared(area, [x, y, 1, 1])) == 1;
            for (x, y) in (0..SIDE).flat_map(|y| (0..SIDE).map(move |x| (x, y))) {
                let is_shown: bool = is_in(quads[0].touched, x, y) && !quads[1..].iter().any(|above| is_in(above.hides, x, y));
                let times_drawn: usize = left.areas().iter().filter(|piece| is_in(**piece, x, y)).count();
                assert!(times_drawn <= 1, "{x},{y} is drawn {times_drawn} times: {quads:?}");
                assert!(!is_shown || times_drawn == 1, "{x},{y} shows and is not drawn: {quads:?}");
                assert!(times_drawn == 0 || is_in(quads[0].touched, x, y), "{x},{y} is outside: {quads:?}");
            }
        }
        assert!(cut_count > 1000, "{cut_count}");
    }
}
