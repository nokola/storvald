//! One frame's look and rects, as one thing.
//!
//! A draw or a hit needs a look (`Resolved`) and the rects that look was
//! laid out to. Handed over as two values, nothing ties them together: a
//! host once drew from a look taken BEFORE the glide, so the settings
//! sheet flashed at its seat for a frame (B38); a look and rects of two
//! different frames would draw stale boxes or read past the slice. So
//! the pair travels as a `Frame`, and only this crate makes one — from
//! the runtime's road (`KeptFrame::frame_retained`) or, for pins, the
//! fresh road (`KeptFrame::fresh`). `draw`, `hit`, the input machine and
//! the debug walks take a `Frame`, never a look and a slice on their own
//! (D43).

use std::sync::Arc;

use crate::draw::Draw;
use crate::layout::{RectEpx, TextMeasure, layout};
use crate::page::{NodeId, Page};
use crate::runtime::{ResolveChanges, Resolved, Runtime};
use crate::{Epx, PointEpx};

/// A look and the rects it was laid out to, borrowed together. Two
/// borrows, `Copy`: pass it by value. Made only inside this crate, so a
/// consumer can trust the pair came from one road on one frame.
#[derive(Clone, Copy)]
pub struct Frame<'a> {
    look: &'a Resolved,
    rects: &'a [RectEpx],
}

impl<'a> Frame<'a> {
    /// The one door — the runtime's roads and `KeptFrame` use it; a look
    /// and rects sized for different pages are a bug on the road.
    pub(crate) fn new(look: &'a Resolved, rects: &'a [RectEpx]) -> Frame<'a> {
        debug_assert!(rects.is_empty() || look.motion.is_empty() || rects.len() == look.motion.len(), "a look and rects of different pages: {} nodes vs {} rects", look.motion.len(), rects.len());
        Frame { look, rects }
    }

    /// The look: every node's resolved props, states, motion and tree.
    pub fn look(self) -> &'a Resolved {
        self.look
    }

    /// The rects the look was laid out to, one per node (page epx).
    pub fn rects(self) -> &'a [RectEpx] {
        self.rects
    }
}

/// The frame a host keeps: its own copy of the look (the input machine
/// reads it while the runtime is borrowed mutably) and the rects the
/// road laid out. The road writes both in one call, so they cannot
/// drift apart; the buffers are reused, nothing allocates once warm.
///
/// The rects sit behind a shared pointer, so a reader can hold them
/// while the host's code writes the page (`share_rects`). The road
/// writes them in place while nobody else holds them.
#[derive(Default)]
pub struct KeptFrame {
    look: Resolved,
    rects: Arc<Vec<RectEpx>>,
    /// The resolve `look` was last brought up to (`ResolveChanges::serial`);
    /// 0 = none, a look laid out fresh.
    seen_serial: u64,
}

impl KeptFrame {
    /// The frame road into this kept frame — `Runtime::frame_retained`
    /// into `rects` and `draws`, then the look brought up to the
    /// runtime's: where the resolve says it may have changed
    /// (`Resolved::follow`) when this frame holds the look of the
    /// resolve before, else copied whole (`clone_from`, buffers reused).
    /// `split`: the `above_children` road, see there.
    pub fn frame_retained(&mut self, rt: &mut Runtime, page: &mut Page, viewport: RectEpx, text: &dyn TextMeasure, draws: &mut Vec<Draw>, split: Option<(NodeId, &mut Vec<Draw>)>) {
        rt.frame_retained(page, viewport, text, Arc::make_mut(&mut self.rects), draws, split);
        let changes: &ResolveChanges = rt.resolve_changes();
        let from: &Resolved = rt.resolved();
        let is_seen: bool = changes.serial == self.seen_serial || changes.serial == self.seen_serial.wrapping_add(1);
        if is_seen && !changes.full && self.look.placement.len() == from.placement.len() {
            self.look.follow(from, changes);
        } else {
            self.look.clone_from(from);
        }
        self.seen_serial = changes.serial;
    }

    /// The fresh road, for pins: `look` (a `resolve` or `resolve_animated`)
    /// laid out in `viewport` from scratch. Not a host's road — a host's
    /// frame comes from `frame_retained`, with the glide and the anim
    /// motion of the frame; this is the plain look, and the host crates'
    /// lint (`frame_road_lint.rs`) keeps them off it.
    pub fn fresh(page: &Page, look: Resolved, viewport: RectEpx, text: &dyn TextMeasure) -> KeptFrame {
        let mut rects: Vec<RectEpx> = layout(page, &look, viewport, text);
        crate::popup::seat_popups(page, &look, None, viewport, &[], &mut rects);
        KeptFrame { look, rects: Arc::new(rects), seen_serial: 0 }
    }

    /// The glide over this frame's rects (`Runtime::glide_in_place`): the
    /// rect tweens of the frame, for a pin that laid out fresh and wants
    /// the shown rects.
    pub fn glide(&mut self, rt: &mut Runtime) {
        rt.glide_in_place(Arc::make_mut(&mut self.rects));
    }

    /// The borrowed pair — what `draw`, `hit` and the input machine take.
    pub fn frame(&self) -> Frame<'_> {
        Frame::new(&self.look, &self.rects)
    }

    /// How far the content of `scroll` (a Scroll, a List, a Document) can
    /// move in this kept frame: `x` left, `y` up. Zero when all of it
    /// shows.
    ///
    /// Needed beside `Runtime::scroll_of`, so code can tell a text at its
    /// end from one the person scrolled back in.
    pub fn scroll_range(&self, page: &Page, scroll: NodeId) -> PointEpx {
        if scroll.index() >= self.rects.len() {
            return PointEpx::ZERO;
        }
        let [x, y]: [Epx; 2] = crate::input::scroll_range(page, &self.look, &self.rects, scroll);
        PointEpx { x, y }
    }

    /// The draw list of ONE node's subtree from this kept frame, into
    /// `out` (cleared first) — what a host draws into a texture
    /// (`draw_subtree`'s rules: paint order as on screen, rects in page
    /// epx, the root at full opacity).
    ///
    /// Needed so a bake reads the frame the road laid out last, with its
    /// glide and motion; a hand-made look could draw a box where the
    /// screen never showed it (B38).
    pub fn subtree_draws(&self, page: &Page, root: NodeId, out: &mut Vec<Draw>) {
        crate::draw::draw_subtree_into(page, self.frame(), root, out);
    }

    pub fn look(&self) -> &Resolved {
        &self.look
    }

    pub fn rects(&self) -> &[RectEpx] {
        &self.rects
    }

    /// The rects, held by the caller too: no borrow of this frame.
    ///
    /// Needed by a host that hands the rects of a layout to code which
    /// writes the page in the same call (TurboDot's `Layout`): a borrowed
    /// slice would lock the frame's owner for that call.
    ///
    /// WARNING: drop it before the next layout. While a caller holds it,
    /// the road writes a copy of the list, and the caller's is of the
    /// layout before.
    pub fn share_rects(&self) -> Arc<Vec<RectEpx>> {
        Arc::clone(&self.rects)
    }

    /// True once a road laid this frame out; a host with no frame yet
    /// (or hidden, see `clear`) has nothing to hit or draw.
    pub fn is_laid_out(&self) -> bool {
        !self.rects.is_empty()
    }

    /// Forgets the rects (a hidden child page): `is_laid_out` goes false;
    /// the buffers stay for the next road.
    pub fn clear(&mut self) {
        Arc::make_mut(&mut self.rects).clear();
    }
}
