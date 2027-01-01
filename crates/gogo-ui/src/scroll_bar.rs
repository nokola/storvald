//! Scroll bars: where the bar of a box that scrolls is, and when it shows.
//!
//! A bar lies OVER the content and takes no room, so nothing moves when it
//! comes or goes. It fades in while the mouse is over the box or the box
//! scrolls, rests a moment, and fades out. `bars=` says otherwise:
//! `always` keeps it there, `never` draws none, and `always` and `reserve`
//! hold its room beside the content (`layout::holds_lane`).
//!
//! `scrollbar_side=` says at which side of the box a bar lies. With no word
//! the one that goes down is at the right, and the one that goes sideways at
//! the bottom, on a Tabs at the top.
//!
//! The mouse drags a bar by its grabber, and a press beside the grabber scrolls
//! towards it a page at a time (`Input::touch`); a finger drags the content, and
//! sees a thin bar that only shows where the box is.

use crate::layout::{RectEpx, SCROLL_BAR_EPX, scroll_axes_of};
use crate::page::{Kind, NodeId, Page, PropKey};
use crate::prop::{PropValue, ScrollbarSide};
use crate::runtime::Resolved;
use crate::units::{Epx, PointEpx};

/// A bar that only shows where the box is: after a finger, and on a strip
/// too low for a thick one.
const THIN_BAR_EPX: Epx = Epx(4.0);

/// A box less than this across the bar gets the thin bar.
///
/// Needed for a strip of tabs: a thick bar would lie over their words.
const THICK_BAR_FROM_EPX: Epx = Epx(80.0);

/// The shortest grabber, however long the content: one the mouse can hit.
const SHORTEST_GRABBER_EPX: Epx = Epx(20.0);

/// Less than this past the box is no reason for a bar: it is what rounding
/// leaves.
const LEAST_RANGE_EPX: Epx = Epx(0.5);

/// How long a bar takes to fade in.
const FADE_IN_SEC: f32 = 0.1;

/// How long it stays once the mouse left the box and nothing scrolls.
const REST_SEC: f32 = 0.5;

/// How long it takes to fade out after that.
const FADE_OUT_SEC: f32 = 0.8;

/// How much of a page the next one still shows, so that the reader finds the
/// place.
const SHOWN_AGAIN_EPX: Epx = Epx(48.0);

/// How far a page goes in a box that shows `view` of its content: what Page
/// Down and a press beside a grabber scroll by.
pub(crate) fn page_length(view: Epx) -> Epx {
    (view - SHOWN_AGAIN_EPX).max(view / 2.0)
}

/// One bar of a box, in the box's own place on the page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Bar {
    /// It scrolls sideways, and lies along the top or the bottom.
    pub is_sideways: bool,
    /// It lies over a strip: a box too low for a thick bar, with no room held
    /// for this one. A press on it is for what is under it, a drag is for the
    /// bar.
    ///
    /// Needed because the bar covers part of each tab, and a mouse thrown to
    /// a tab's edge means the tab.
    pub is_over_strip: bool,
    /// All of the bar's room, end to end.
    pub track: RectEpx,
    /// The part that says where the view is, and that the mouse drags.
    pub grabber: RectEpx,
    /// How far the content goes along it.
    pub range: Epx,
}

impl Bar {
    /// Where the grabber starts, along the bar.
    pub fn grabber_start(&self) -> Epx {
        if self.is_sideways { self.grabber.x } else { self.grabber.y }
    }

    /// How long the grabber is.
    pub fn grabber_length(&self) -> Epx {
        if self.is_sideways { self.grabber.w } else { self.grabber.h }
    }

    /// `at`'s place along the bar.
    pub fn along(&self, at: PointEpx) -> Epx {
        if self.is_sideways { at.x } else { at.y }
    }

    /// Where the track starts, and how far the grabber can go along it.
    fn travel(&self) -> (Epx, Epx) {
        let (start, length): (Epx, Epx) = if self.is_sideways { (self.track.x, self.track.w) } else { (self.track.y, self.track.h) };
        (start, (length - self.grabber_length()).max(Epx::ZERO))
    }

    /// The offset that puts the grabber's start at `start`, held to the
    /// ends of the content.
    pub fn offset_for(&self, start: Epx) -> Epx {
        let (track_start, travel): (Epx, Epx) = self.travel();
        if travel <= Epx::ZERO { Epx::ZERO } else { self.range * ((start - track_start) / travel).clamp(0.0, 1.0) }
    }

    /// Whether the grabber, with the content at `offset`, has come to `along`, a
    /// place along the bar, on its way to the end (`is_to_end`) or to the start.
    pub fn has_reached(&self, along: Epx, offset: Epx, is_to_end: bool) -> bool {
        let (track_start, travel): (Epx, Epx) = self.travel();
        let start: Epx = track_start + if self.range > Epx::ZERO { travel * (offset / self.range) } else { Epx::ZERO };
        if is_to_end { along < start + self.grabber_length() } else { along >= start }
    }
}

/// Whether the bar of `id` that goes sideways lies at its top: written, or
/// on a Tabs with no word, where the bottom is where a tab meets its page.
pub(crate) fn is_at_top(page: &Page, res: &Resolved, id: NodeId) -> bool {
    match ScrollbarSide::read(res, page, id, PropKey::ScrollbarSide) {
        Some(ScrollbarSide::Top) => true,
        Some(ScrollbarSide::Bottom) => false,
        _ => page.nodes[id].kind == Kind::Tabs,
    }
}

/// Whether the bar of `id` that goes down lies at its left.
pub(crate) fn is_at_left(page: &Page, res: &Resolved, id: NodeId) -> bool {
    ScrollbarSide::read(res, page, id, PropKey::ScrollbarSide) == Some(ScrollbarSide::Left)
}

/// The bars the box `id` has now: the sideways one, then the other.
///
/// `is_always`: a bar on each way the box scrolls, with nothing to scroll
/// too; its grabber then fills it. Without, only where the content is
/// longer than the box.
///
/// One answer for the draw and for the mouse, so the mouse takes the bar
/// where it is drawn.
pub(crate) fn bars_of(page: &Page, res: &Resolved, rects: &[RectEpx], id: NodeId, is_thin: bool, is_always: bool) -> [Option<Bar>; 2] {
    let rect: RectEpx = crate::layout::viewport_of(page, rects, id);
    let scrolls: (bool, bool) = scroll_axes_of(page, res, id);
    let range: [Epx; 2] = crate::input::scroll_range(page, res, rects, id);
    let mut offset: PointEpx = res.scroll.get(id.index()).copied().unwrap_or(PointEpx::ZERO);
    // A Document's text is no node: its lay-out settled the offset.
    if page.nodes[id].kind == Kind::Document
        && let Some(view) = page.documents.iter().find(|view| view.node == id)
    {
        offset = PointEpx { x: view.sideways, y: view.scroll };
    }
    let has_bar = |is_on: bool, range: Epx, length: Epx| is_on && length > Epx::ZERO && (range > LEAST_RANGE_EPX || is_always);
    let zoom: f32 = res.zoom_of(id);
    let is_low = |across: Epx| across < THICK_BAR_FROM_EPX * zoom;
    let thick = |across: Epx| if is_thin || is_low(across) { THIN_BAR_EPX * zoom } else { SCROLL_BAR_EPX * zoom };
    let (has_sideways, has_down): (bool, bool) = (has_bar(scrolls.0, range[0], rect.w), has_bar(scrolls.1, range[1], rect.h));
    let (low, wide): (Epx, Epx) = (thick(rect.h), thick(rect.w));
    let is_over_strip = |across: Epx| is_low(across) && !crate::layout::holds_lane(res, page, id);
    let is_top: bool = has_sideways && is_at_top(page, res, id);
    let is_left: bool = has_down && is_at_left(page, res, id);
    // Along a track `length` long, of a box that shows `view` of its
    // content: where the grabber starts and how long it is.
    let grab = |length: Epx, view: Epx, range: Epx, offset: Epx| -> (Epx, Epx) {
        let own: Epx = length.scaled_by(view, view + range).max(SHORTEST_GRABBER_EPX * zoom).min(length);
        ((length - own) * if range > Epx::ZERO { (offset / range).clamp(0.0, 1.0) } else { 0.0 }, own)
    };
    let sideways: Option<Bar> = has_sideways.then(|| {
        // Where both are, neither lies over the other's end.
        let beside: Epx = if has_down { wide } else { Epx::ZERO };
        let track = RectEpx { x: if is_left { rect.x + beside } else { rect.x }, y: if is_top { rect.y } else { rect.bottom() - low }, w: (rect.w - beside).max(Epx::ZERO), h: low };
        let (start, length): (Epx, Epx) = grab(track.w, rect.w, range[0], offset.x);
        Bar { is_sideways: true, is_over_strip: is_over_strip(rect.h), track, grabber: RectEpx { x: track.x + start, w: length, ..track }, range: range[0] }
    });
    let down: Option<Bar> = has_down.then(|| {
        let across: Epx = if has_sideways { low } else { Epx::ZERO };
        let track = RectEpx { x: if is_left { rect.x } else { rect.right() - wide }, y: if is_top { rect.y + across } else { rect.y }, w: wide, h: (rect.h - across).max(Epx::ZERO) };
        let (start, length): (Epx, Epx) = grab(track.h, rect.h, range[1], offset.y);
        Bar { is_sideways: false, is_over_strip: is_over_strip(rect.w), track, grabber: RectEpx { y: track.y + start, h: length, ..track }, range: range[1] }
    });
    [sideways, down]
}

/// Whether `at` is as near an edge of `rect` as a bar there is thick.
///
/// Needed before `bars_of`, which asks every child of the box: the mouse
/// is nearly always elsewhere. `zoom`: the box's (`Resolved::zoom_of`).
pub(crate) fn is_by_an_edge(rect: RectEpx, zoom: f32, at: PointEpx) -> bool {
    let (x, y): (Epx, Epx) = ((at.x - rect.x).min(rect.right() - at.x), (at.y - rect.y).min(rect.bottom() - at.y));
    rect.contains(at) && x.min(y) <= SCROLL_BAR_EPX * zoom
}

/// The bar the mouse is on.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct BarUnderMouse {
    /// The box the bar is of.
    pub node: NodeId,
    /// The bar that goes sideways.
    pub is_sideways: bool,
    /// The mouse drags it.
    pub is_held: bool,
}

/// How the bars of one box look in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BarLook {
    /// 0 clear, 1 as solid as a bar gets.
    pub(crate) opacity: f32,
    pub(crate) is_thin: bool,
    pub(crate) under_mouse: Option<BarUnderMouse>,
}

impl BarLook {
    /// A bar that is always there, with no mouse near.
    pub(crate) const STILL: BarLook = BarLook { opacity: 1.0, is_thin: false, under_mouse: None };

    /// How much of its color `bar` has: denser under the mouse, most while
    /// the mouse drags it.
    pub(crate) fn alpha_of(&self, bar: &Bar) -> f32 {
        self.opacity
            * match self.under_mouse {
                Some(under) if under.is_sideways == bar.is_sideways => if under.is_held { 0.9 } else { 0.7 },
                _ => 0.4,
            }
    }
}

/// A box whose bars show, or fade.
#[derive(Clone, Copy, Debug)]
struct Shown {
    node: NodeId,
    opacity: f32,
    /// Seconds its bars stay with no mouse over it.
    rest: f32,
    is_mouse_over: bool,
    /// Its content is longer than it, as the last tick found.
    can_scroll: bool,
}

/// Which boxes of a page show their bars, and how far each has faded.
#[derive(Debug, Default)]
pub(crate) struct ScrollBars {
    shown: Vec<Shown>,
    /// A finger was the last to touch the page: the bars are thin.
    pub is_thin: bool,
    pub under_mouse: Option<BarUnderMouse>,
}

impl ScrollBars {
    /// The mouse is now over the boxes `boxes` and over no other.
    pub fn mouse_over(&mut self, boxes: impl Iterator<Item = NodeId>) {
        for shown in &mut self.shown {
            shown.is_mouse_over = false;
        }
        for node in boxes {
            self.entry(node).is_mouse_over = true;
        }
    }

    /// The box `node` was scrolled: by the wheel, a finger, a key or code.
    pub fn scrolled(&mut self, node: NodeId) {
        self.entry(node).rest = REST_SEC;
    }

    fn entry(&mut self, node: NodeId) -> &mut Shown {
        let at: usize = match self.shown.iter().position(|shown| shown.node == node) {
            Some(at) => at,
            None => {
                self.shown.push(Shown { node, opacity: 0.0, rest: 0.0, is_mouse_over: false, can_scroll: true });
                self.shown.len() - 1
            }
        };
        &mut self.shown[at]
    }

    /// Whether the bars of `shown` stay for as long as the mouse does.
    fn is_kept(under_mouse: Option<BarUnderMouse>, shown: &Shown) -> bool {
        shown.is_mouse_over || under_mouse.is_some_and(|under| under.is_held && under.node == shown.node)
    }

    /// `dt` seconds go by. `can_scroll`: the content of a box is longer
    /// than it, asked only of a box whose bars do not show yet.
    ///
    /// Returns whether a bar looks another way than before.
    pub fn tick(&mut self, dt: f32, can_scroll: impl Fn(NodeId) -> bool) -> bool {
        let mut is_changed: bool = false;
        let under_mouse: Option<BarUnderMouse> = self.under_mouse;
        self.shown.retain_mut(|shown| {
            let is_kept: bool = ScrollBars::is_kept(under_mouse, shown);
            if shown.opacity == 0.0 {
                shown.can_scroll = can_scroll(shown.node);
                if !shown.can_scroll {
                    return is_kept;
                }
            }
            if is_kept {
                shown.rest = REST_SEC;
            }
            let before: f32 = shown.opacity;
            if shown.rest > 0.0 {
                shown.opacity = (shown.opacity + dt / FADE_IN_SEC).min(1.0);
                if !is_kept {
                    shown.rest -= dt;
                }
            } else {
                shown.opacity = (shown.opacity - dt / FADE_OUT_SEC).max(0.0);
            }
            is_changed |= shown.opacity != before;
            is_kept || shown.opacity > 0.0
        });
        is_changed
    }

    /// Whether time alone changes a bar: the page needs its next frame.
    pub fn is_moving(&self) -> bool {
        self.shown.iter().any(|shown| if ScrollBars::is_kept(self.under_mouse, shown) { shown.can_scroll && shown.opacity < 1.0 } else { true })
    }

    /// Writes how the bars of each box look now into `out`.
    pub fn looks(&self, out: &mut Vec<(NodeId, BarLook)>) {
        out.clear();
        out.extend(self.shown.iter().map(|shown| (shown.node, BarLook { opacity: shown.opacity, is_thin: self.is_thin, under_mouse: self.under_mouse.filter(|under| under.node == shown.node) })));
    }
}
