//! `zoom=`: a box and all in it at another size, laid out again.
//!
//! `Tree lists zoom=1.25` shows each length in the tree a quarter larger:
//! letters, icons, padding, gaps, row heights, corners. Lines wrap anew and
//! rows get taller. A zoomed box in a zoomed box multiplies.
//!
//! How:
//!
//! - **One number a node** (`ZoomLook::zoom_of`): the zooms of the box and of
//!   every box it sits in, multiplied. The rectangles of a page stay in the
//!   page's own layout units, so a press needs no conversion.
//! - **A length is multiplied where it is read** (`Resolved::prop`,
//!   `Resolved::placement_of`), and a length gogo has of its own, such as a
//!   Button's padding, by `Resolved::zoomed`. Layout, draw and input read
//!   the same numbers, so a press lands on what is drawn.
//! - **The person zooms** with Ctrl and the wheel: a box with an `on:zoom=`
//!   line hears the zoom to take (`Input::zoom`), and the page's code writes
//!   it. What is under the mouse stays under it (`hold_places`).
//! - **It glides.** A new zoom is reached in `GLIDE_SEC`, each frame laid
//!   out at the zoom it shows (`ZoomGlides`).
//! - **A page with no zoom** keeps two empty tables, and a read of a length
//!   does one compare.
//!
//! WARNING: a length that is read past those three calls stays at the size
//! its file writes in a zoomed box. `tests/zoom.rs` lays every example page
//! out at twice the size and compares it with the page as written.

use crate::anim::{Easing, Motion};
use crate::frame::Frame;
use crate::input::{EventKind, EventList, Input, event_action};
use crate::layout::RectEpx;
use crate::page::{Kind, Len, NO_NODE, NodeId, Page, Placement, Prop, PropKey, Value};
use crate::runtime::{Resolved, Runtime};
use crate::units::*;

/// The least and the most a zoom multiplies by, whoever wrote it.
const LEAST: f32 = 0.1;
const MOST: f32 = 10.0;

/// The ends of what the person zooms to, unless a page has its own
/// (`ZoomSteps`).
pub const WHEEL_LEAST: f32 = 0.5;
pub const WHEEL_MOST: f32 = 3.0;

/// How many times as large one notch of the wheel makes a box, unless a page
/// has its own (`ZoomSteps`).
pub const NOTCH: f32 = 1.1;

/// How long a box takes to its new zoom.
const GLIDE_SEC: f32 = 0.1;

/// How a box zooms as the person turns the wheel: how far for a notch, and
/// where it ends. `EventKind::Zoom` says the zoom worked out with the default
/// ones (a tenth, `WHEEL_LEAST` and `WHEEL_MOST`).
///
/// Needed for a page with ones of its own: a picture that is looked at
/// closely, a program whose person sets how far a notch goes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZoomSteps {
    /// How many times as large one notch of the wheel makes it: 1.1 for a
    /// tenth.
    pub notch: f32,
    /// The ends.
    pub least: f32,
    pub most: f32,
}

impl Default for ZoomSteps {
    fn default() -> ZoomSteps {
        ZoomSteps { notch: NOTCH, least: WHEEL_LEAST, most: WHEEL_MOST }
    }
}

impl ZoomSteps {
    /// The zoom of a box that is at `from`, once the person did `by`.
    ///
    /// 1 is hit exactly on the way past it, so a box gets back to the size its
    /// file writes.
    pub fn zoomed(self, from: f32, by: ZoomBy) -> f32 {
        let to: f32 = match by {
            ZoomBy::Notches(notches) => from * self.notch.powf(notches),
            ZoomBy::Factor(factor) => from * factor.max(0.01),
            ZoomBy::Reset => return 1.0,
        };
        let is_past_one: bool = (from < 1.0) != (to < 1.0) && from != 1.0;
        // Three notches up and three down end a hair beside 1.
        let is_at_one: bool = (to - 1.0).abs() < 0.001 && (to - 1.0).abs() < (from - 1.0).abs();
        if is_past_one || is_at_one { 1.0 } else { to.clamp(self.least, self.most) }
    }
}

/// How much larger than its file writes it each node of a page shows.
///
/// Both tables are empty on a page where every box shows at 1.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct ZoomLook {
    zooms: Vec<f32>,
    /// `Resolved::placement` with its lengths multiplied: read by value it
    /// would be worked out at each of the many reads of a layout.
    placement: Vec<Placement>,
}

/// By hand, so a kept frame copies into the tables it has.
impl Clone for ZoomLook {
    fn clone(&self) -> ZoomLook {
        ZoomLook { zooms: self.zooms.clone(), placement: self.placement.clone() }
    }

    fn clone_from(&mut self, from: &ZoomLook) {
        self.zooms.clone_from(&from.zooms);
        self.placement.clone_from(&from.placement);
    }
}

impl ZoomLook {
    /// Whether every box shows at the size its file writes.
    #[inline]
    pub(crate) fn is_none(&self) -> bool {
        self.zooms.is_empty()
    }

    /// The zoom `node` shows at.
    #[inline]
    pub(crate) fn zoom_of(&self, node: NodeId) -> f32 {
        self.zooms.get(node.index()).copied().unwrap_or(1.0)
    }

    /// `value` of `node`'s `key` at its zoom: a length multiplied, any other
    /// value as it is.
    ///
    /// Out of line: a page with no zoom never calls it.
    #[cold]
    #[inline(never)]
    pub(crate) fn value_at(&self, node: NodeId, key: PropKey, value: Value) -> Value {
        let zoom: f32 = self.zoom_of(node);
        match value {
            Value::VLen(length) if key.is_length() => Value::VLen(length * zoom),
            Value::VSize(w, h) if key.is_length_pair() => Value::VSize(w.map(|w| w * zoom), h.map(|h| h * zoom)),
            _ => value,
        }
    }

    /// Works the tables out for `look`, whose placed tree and placements are
    /// as this frame has them, from the zoom each box of `boxes` shows now.
    /// `outer`: the zoom of the box the whole page is shown in.
    ///
    /// Returns whether a node shows at another zoom than before.
    fn fill(&mut self, page: &Page, look: &Resolved, outer: f32, boxes: &[(NodeId, f32)]) -> bool {
        if outer == 1.0 && boxes.iter().all(|(_, zoom)| *zoom == 1.0) {
            let was_zoomed: bool = !self.is_none();
            self.zooms.clear();
            self.placement.clear();
            return was_zoomed;
        }
        let zooms: Vec<f32> = zooms_of(page, look, outer, boxes);
        let is_changed: bool = self.zooms != zooms;
        if is_changed {
            self.zooms = zooms;
        }
        self.placement.clear();
        self.placement.extend(look.placement.iter().zip(&self.zooms).map(|(placement, zoom)| placement.zoomed(*zoom)));
        is_changed
    }

    /// Brings this copy up to `from`, which is as the resolve before left it
    /// but for the placements of `moved`.
    pub(crate) fn follow(&mut self, from: &ZoomLook, moved: &[NodeId]) {
        for node in moved.iter().filter(|_| !from.is_none()) {
            self.placement[node.index()] = from.placement[node.index()];
        }
    }

    /// The placements of `nodes` worked out again: a resolve changed them,
    /// and no zoom.
    fn follow_placements(&mut self, look: &Resolved, nodes: &[NodeId]) {
        for node in nodes {
            self.placement[node.index()] = look.placement[node.index()].zoomed(self.zooms[node.index()]);
        }
    }
}

/// Per node of `page`: the zooms of the boxes in `boxes` it sits in,
/// itself one of them, multiplied, and `outer`. `boxes`: in the order of their
/// nodes.
fn zooms_of(page: &Page, look: &Resolved, outer: f32, boxes: &[(NodeId, f32)]) -> Vec<f32> {
    let count: usize = page.nodes.len();
    // Not a number: not known yet.
    let mut zooms: Vec<f32> = vec![f32::NAN; count];
    let mut above: Vec<NodeId> = Vec::new();
    for at in 0..count {
        let mut node: NodeId = NodeId::from_index(at);
        let mut zoom: f32 = loop {
            if node == NO_NODE || node.index() >= count {
                break outer;
            }
            let known: f32 = zooms[node.index()];
            if !known.is_nan() {
                break known;
            }
            above.push(node);
            node = zoom_parent(page, look, node);
        };
        while let Some(node) = above.pop() {
            if let Ok(at) = boxes.binary_search_by_key(&node, |(zoomed, _)| *zoomed) {
                zoom *= boxes[at].1;
            }
            zooms[node.index()] = zoom;
        }
    }
    zooms
}

/// The box `node` takes its zoom from: the one it is laid out in, and for
/// what opens above the page, a Popup, a Menu, the list of a DropDown, the
/// one it is written in.
///
/// Needed because those lie on the page's root, where nothing is zoomed: the
/// menu of a zoomed tree would open small.
fn zoom_parent(page: &Page, look: &Resolved, node: NodeId) -> NodeId {
    match page.nodes[node].kind {
        Kind::Popup | Kind::Menu => page.declared_parent(node),
        _ => look.placed_parent(page, node),
    }
}

impl Placement {
    /// This placement with each length multiplied by `zoom`. A share of the
    /// room (`fill`, `hug`) and what the platform insets (`safe`) stay.
    pub(crate) fn zoomed(&self, zoom: f32) -> Placement {
        if zoom == 1.0 {
            return *self;
        }
        let size = |len: Len| if let Len::Exact(length) = len { Len::Exact(length * zoom) } else { len };
        Placement {
            width: size(self.width),
            height: size(self.height),
            min_width: self.min_width * zoom,
            min_height: self.min_height * zoom,
            max_width: self.max_width.map(|most| most * zoom),
            max_height: self.max_height.map(|most| most * zoom),
            margin: self.margin.map(|side| side.map(|length| length * zoom)),
            padding: self.padding.map(|length| length * zoom),
            ..*self
        }
    }
}

impl Resolved {
    /// How much larger than its file writes it `node` shows: its own
    /// `zoom=` and those of the boxes it sits in, multiplied. 1 with none.
    ///
    /// Needed by code that draws a box itself (`Surface draw=commands`): its
    /// letters are as large as those around it at its own size times this.
    #[inline]
    pub fn zoom_of(&self, node: impl crate::page::NodeName) -> f32 {
        self.zoom.zoom_of(node.node())
    }

    /// Where and how big `node` is to be, at its zoom.
    ///
    /// `Resolved::placement` has it as the file writes it: for what compares
    /// two looks, or writes one.
    #[inline]
    pub(crate) fn placement_of(&self, node: NodeId) -> &Placement {
        if self.zoom.is_none() { &self.placement[node] } else { &self.zoom.placement[node.index()] }
    }

    /// A length gogo has of its own in `node`, a Button's padding say, at
    /// the node's zoom.
    #[inline]
    pub(crate) fn zoomed(&self, node: NodeId, length: Epx) -> Epx {
        if self.zoom.is_none() { length } else { length * self.zoom.zoom_of(node) }
    }

    /// How `node`'s picture is moved, at its zoom.
    #[inline]
    pub(crate) fn motion_of(&self, node: NodeId) -> Motion {
        let mut motion: Motion = self.motion[node];
        if !self.zoom.is_none() {
            motion.translate = motion.translate * self.zoom.zoom_of(node);
        }
        motion
    }
}

/// A box with a `zoom=`, on its way to it.
#[derive(Clone, Copy, Debug)]
struct ZoomGlide {
    node: NodeId,
    from: f32,
    to: f32,
    shown: f32,
    elapsed: f32,
    /// No frame had it yet: it starts at its zoom.
    is_new: bool,
}

/// The boxes of a running page that have a `zoom=`, each with the zoom it
/// shows.
#[derive(Debug)]
pub(crate) struct ZoomGlides {
    boxes: Vec<ZoomGlide>,
    /// The zoom of the box the whole page is shown in
    /// (`Runtime::set_outer_zoom`).
    outer: f32,
    /// A box shows another zoom than at the last resolve.
    is_stepped: bool,
    /// The last resolve gave a node another zoom, and no layout followed yet.
    is_changed: bool,
    /// Where the mouse is while the person zooms with it.
    at: Option<PointEpx>,
    /// What stays where it is on the screen while its box zooms.
    held: Vec<Held>,
}

/// A place in a box that scrolls, kept where it is on the screen while the box
/// or what is in it zooms.
#[derive(Clone, Copy, Debug)]
struct Held {
    scroller: NodeId,
    /// The innermost box there, and how far across it and down it the place is,
    /// 0 to 1.
    node: NodeId,
    share: (f32, f32),
    at: PointEpx,
    /// The ways it is kept: a list at its start stays at its start.
    keeps: (bool, bool),
    /// The offset it was given. With another one the person scrolled, and the
    /// place is looked for again.
    offset: PointEpx,
}

impl Default for ZoomGlides {
    fn default() -> ZoomGlides {
        ZoomGlides { boxes: Vec::new(), outer: 1.0, is_stepped: false, is_changed: false, at: None, held: Vec::new() }
    }
}

impl ZoomGlides {
    /// Whether a box is on its way to another zoom.
    pub(crate) fn is_moving(&self) -> bool {
        self.boxes.iter().any(|zoomed| zoomed.shown != zoomed.to)
    }

    /// Notes where the mouse is that zooms.
    fn zoom_at(&mut self, at: PointEpx) {
        if self.at != Some(at) {
            self.at = Some(at);
            self.held.clear();
        }
    }

    /// Where the mouse is that zooms, until the boxes are at their zooms.
    pub(crate) fn held_at(&self) -> Option<PointEpx> {
        self.at
    }

    /// Whether the last resolve gave a node another zoom. Asked once.
    pub(crate) fn take_changed(&mut self) -> bool {
        std::mem::take(&mut self.is_changed)
    }

    /// Lets go of what stayed under the mouse, once every box is at its zoom.
    pub(crate) fn rest(&mut self) {
        if (self.at.is_some() || !self.held.is_empty()) && !self.is_moving() {
            self.at = None;
            self.held.clear();
        }
    }

    /// Moves each box `dt` seconds on. Returns whether one moved.
    pub(crate) fn tick(&mut self, dt: f32) -> bool {
        let mut is_moved: bool = false;
        for zoomed in self.boxes.iter_mut().filter(|zoomed| zoomed.shown != zoomed.to) {
            zoomed.elapsed += dt;
            let part: f32 = (zoomed.elapsed / GLIDE_SEC).clamp(0.0, 1.0);
            zoomed.shown = if part >= 1.0 { zoomed.to } else { zoomed.from + (zoomed.to - zoomed.from) * Easing::CUBIC_OUT.apply(part) };
            is_moved = true;
        }
        self.is_stepped |= is_moved;
        is_moved
    }

    /// Notes that code wrote `node`'s zoom. A box the page shows already
    /// glides from the size it has.
    pub(crate) fn wrote(&mut self, node: NodeId) {
        if !self.boxes.iter().any(|zoomed| zoomed.node == node) {
            self.boxes.push(ZoomGlide { node, from: 1.0, to: 1.0, shown: 1.0, elapsed: 0.0, is_new: false });
        }
    }

    /// Finds the boxes whose file writes a `zoom`, on its line, in a `when`
    /// or in the theme, after the page's nodes changed.
    fn find(&mut self, page: &Page) {
        let is_zoom = |props: (u32, u32)| page.props[props.0 as usize..(props.0 + props.1) as usize].iter().any(|prop| prop.key == PropKey::Zoom);
        if !page.props.iter().any(|prop| prop.key == PropKey::Zoom) {
            return;
        }
        for (at, node) in page.nodes.iter().enumerate() {
            let id: NodeId = NodeId::from_index(at);
            let is_written: bool = is_zoom(node.props)
                || page.whens[node.whens.0 as usize..(node.whens.0 + node.whens.1) as usize].iter().any(|when| is_zoom(when.props))
                || page.kind_defaults.iter().any(|default| default.kind == node.themed_kind() && is_zoom(default.props));
            if is_written && !self.boxes.iter().any(|zoomed| zoomed.node == id) {
                self.boxes.push(ZoomGlide { node: id, from: 1.0, to: 1.0, shown: 1.0, elapsed: 0.0, is_new: true });
            }
        }
    }

    /// Turns each box toward the zoom `look` has for it. One nobody saw yet
    /// (`is_first`: no frame of the page was shown), one that does not show,
    /// and one whose zoom code wrote as instant is there at once.
    fn steer(&mut self, page: &Page, look: &Resolved, is_first: bool, shows: impl Fn(NodeId) -> bool, is_instant: impl Fn(NodeId) -> bool) {
        for zoomed in &mut self.boxes {
            let to: f32 = zoom_written(page, look, zoomed.node);
            if is_first || std::mem::take(&mut zoomed.is_new) || !shows(zoomed.node) || is_instant(zoomed.node) {
                self.is_stepped |= zoomed.shown != to;
                *zoomed = ZoomGlide { from: to, to, shown: to, elapsed: 0.0, is_new: false, ..*zoomed };
            } else if to != zoomed.to {
                *zoomed = ZoomGlide { from: zoomed.shown, to, elapsed: 0.0, ..*zoomed };
            }
        }
    }

    /// The zoom each box shows, in the order of the nodes.
    fn shown(&self) -> Vec<(NodeId, f32)> {
        let mut shown: Vec<(NodeId, f32)> = self.boxes.iter().map(|zoomed| (zoomed.node, zoomed.shown)).collect();
        shown.sort_unstable_by_key(|(node, _)| *node);
        shown
    }
}

/// The zoom that is written for `node`: the one it glides to.
pub(crate) fn zoom_written(page: &Page, look: &Resolved, node: NodeId) -> f32 {
    let zoom: f32 = look.num(page, node, PropKey::Zoom).unwrap_or(1.0);
    if zoom.is_finite() { zoom.clamp(LEAST, MOST) } else { 1.0 }
}

/// What a resolve knows of its frame, for `settle`.
pub(crate) struct ZoomFrame<'a> {
    /// The page's nodes may be others than in the frame before.
    pub(crate) is_rebuilt: bool,
    /// A node may sit in another box than in the frame before.
    pub(crate) is_tree_rebuilt: bool,
    /// No frame of the page was shown yet.
    pub(crate) is_first: bool,
    /// Per node: whether it shows.
    pub(crate) shows: &'a [bool],
    /// The boxes whose zoom code wrote to land at once
    /// (`Runtime::set_prop_instant`).
    pub(crate) at_once: &'a [NodeId],
    /// The nodes whose placement may be another than in the frame before.
    pub(crate) moved: &'a [NodeId],
}

/// Brings `zoom`, the tables of `look`, up to a resolve's `look`, which has
/// none of its own while it is worked out.
///
/// Returns whether a node shows at another zoom than in the frame before:
/// every length in it changed, so the page is laid out and drawn anew.
pub(crate) fn settle(page: &Page, look: &Resolved, glides: &mut ZoomGlides, zoom: &mut ZoomLook, frame: ZoomFrame<'_>) -> bool {
    if frame.is_rebuilt {
        glides.find(page);
    }
    if glides.boxes.is_empty() && glides.outer == 1.0 && !glides.is_stepped {
        return false;
    }
    let shows = |node: NodeId| frame.shows.get(node.index()).copied().unwrap_or(false);
    let is_instant = |node: NodeId| frame.at_once.contains(&node);
    glides.steer(page, look, frame.is_first, shows, is_instant);
    if std::mem::take(&mut glides.is_stepped) || frame.is_rebuilt || frame.is_tree_rebuilt {
        let is_changed: bool = zoom.fill(page, look, glides.outer, &glides.shown());
        glides.is_changed |= is_changed && !frame.is_first;
        return is_changed;
    }
    if !zoom.is_none() {
        zoom.follow_placements(look, frame.moved);
    }
    false
}

/// The tables of `look`, resolved from scratch: each box at its zoom, or at
/// the one it glides through.
pub(crate) fn fresh(page: &Page, look: &Resolved, glides: &ZoomGlides, writes: &[(NodeId, Prop)]) -> ZoomLook {
    let mut found: ZoomGlides = ZoomGlides::default();
    found.find(page);
    for (node, _) in writes.iter().filter(|(_, prop)| prop.key == PropKey::Zoom) {
        found.wrote(*node);
    }
    for zoomed in &mut found.boxes {
        let gliding: Option<&ZoomGlide> = glides.boxes.iter().find(|kept| kept.node == zoomed.node && kept.shown != kept.to);
        zoomed.shown = gliding.map_or_else(|| zoom_written(page, look, zoomed.node), |kept| kept.shown);
    }
    let mut zoom: ZoomLook = ZoomLook::default();
    zoom.fill(page, look, glides.outer, &found.shown());
    zoom
}

/// Finds, in each box that scrolls, what is to stay where it is while the page's
/// zooms change: what is under the mouse that zooms, else what is at the box's
/// top left. `rects`: the boxes before the layout at the new zooms.
///
/// A Document finds its own (`document::ViewPlace::keeps_at`): its words are no
/// boxes.
pub(crate) fn hold_places(rt: &mut Runtime, page: &Page, rects: &[RectEpx]) {
    if rects.len() != page.nodes.len() {
        return;
    }
    let mut held: Vec<Held> = std::mem::take(&mut rt.zooms.held);
    held.retain(|held| rt.scroll[held.scroller] == held.offset);
    let look: &Resolved = rt.resolved();
    for (at, node) in page.nodes.iter().enumerate() {
        let scroller: NodeId = NodeId::from_index(at);
        if !node.kind.is_scroller() || node.kind == Kind::Document || held.iter().any(|held| held.scroller == scroller) || look.gone(page, scroller) || look.hidden(page, scroller) {
            continue;
        }
        let (view, offset): (RectEpx, PointEpx) = (rects[at], rt.scroll[scroller]);
        let mouse: Option<PointEpx> = rt.zooms.at.filter(|mouse| view.contains(*mouse));
        // At its start, and no mouse in it: it stays at its start.
        let keeps: (bool, bool) = (mouse.is_some() || offset.x != Epx::ZERO, mouse.is_some() || offset.y != Epx::ZERO);
        if keeps == (false, false) || view.w <= Epx::ZERO || view.h <= Epx::ZERO {
            continue;
        }
        let at: PointEpx = mouse.unwrap_or(view.origin());
        if let Some(node) = innermost_at(page, look, rects, scroller, at) {
            let rect: RectEpx = rects[node];
            let share: (f32, f32) = ((at.x - rect.x) / rect.w.max(Epx(1.0)), (at.y - rect.y) / rect.h.max(Epx(1.0)));
            held.push(Held { scroller, node, share, at, keeps, offset });
        }
    }
    rt.zooms.held = held;
}

/// The innermost box in `scroller` at `at`, or the nearest one below it: a gap
/// between two rows is in neither.
fn innermost_at(page: &Page, look: &Resolved, rects: &[RectEpx], scroller: NodeId, at: PointEpx) -> Option<NodeId> {
    let mut found: Option<NodeId> = None;
    let mut into: NodeId = scroller;
    loop {
        let far = |rect: &RectEpx| -> Epx { (rect.y - at.y).max(at.y - rect.bottom()).max(Epx::ZERO) + (rect.x - at.x).max(at.x - rect.right()).max(Epx::ZERO) };
        let mut nearest: Option<(Epx, NodeId)> = None;
        let mut look_at = |node: NodeId| {
            let distance: Epx = far(&rects[node]);
            if !look.gone(page, node) && rects[node].h > Epx::ZERO && nearest.is_none_or(|(least, _)| distance < least) {
                nearest = Some((distance, node));
            }
        };
        for node in look.children(page, into) {
            // The rows of a `repeat` are boxes of the list; it is one itself
            // only where the list makes the rows in view alone.
            if page.nodes[node].kind == Kind::Repeat && look.row_window(node).is_none() {
                look.children(page, node).for_each(&mut look_at);
            } else {
                look_at(node);
            }
        }
        // In a box with none at `at`, the box itself.
        match nearest {
            Some((distance, node)) if found.is_none() || distance == Epx::ZERO => {
                found = Some(node);
                into = node;
            }
            _ => return found,
        }
    }
}

/// Scrolls each box so that what it held (`hold_places`) is where it was on the
/// screen, after the layout that gave the boxes `rects`.
///
/// Returns whether one scrolled: the frame is then resolved and laid out once
/// more.
pub(crate) fn scroll_back(rt: &mut Runtime, page: &Page, rects: &[RectEpx]) -> bool {
    let mut is_moved: bool = false;
    let mut held: Vec<Held> = std::mem::take(&mut rt.zooms.held);
    for held in &mut held {
        let rect: RectEpx = rects[held.node];
        let range: [Epx; 2] = crate::input::scroll_range(page, rt.resolved(), rects, held.scroller);
        let was: PointEpx = rt.scroll[held.scroller];
        let to = |is_kept: bool, was: Epx, now: Epx, at: Epx, most: Epx| if is_kept { (was + now - at).clamp(Epx::ZERO, most.max(Epx::ZERO)) } else { was.min(most.max(Epx::ZERO)) };
        let offset: PointEpx = PointEpx {
            x: to(held.keeps.0, was.x, rect.x + rect.w * held.share.0, held.at.x, range[0]),
            y: to(held.keeps.1, was.y, rect.y + rect.h * held.share.1, held.at.y, range[1]),
        };
        held.offset = offset;
        if offset != was {
            rt.scroll[held.scroller] = offset;
            rt.dirty = true;
            is_moved = true;
        }
    }
    rt.zooms.held = held;
    is_moved
}

impl Runtime {
    /// Shows the whole page `zoom` times as large: it is in a box of another
    /// page that shows at that zoom.
    ///
    /// Needed by a host that shows a page in a `ChildPage`: all in a zoomed box
    /// is larger, the pages in it too.
    pub fn set_outer_zoom(&mut self, zoom: f32) {
        if self.zooms.outer != zoom {
            self.zooms.outer = zoom;
            self.zooms.is_stepped = true;
            self.dirty = true;
        }
    }
}

/// What the person does to zoom.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ZoomBy {
    /// Turns the wheel by so many notches with Ctrl held. More than 0: larger.
    /// Windows says two fingers on a touchpad so too, in parts of a notch.
    Notches(f32),
    /// Moves two fingers on a Mac's touchpad: so many times as far apart. What
    /// they are on follows them, however far a notch of the wheel goes.
    Factor(f32),
    /// Presses Ctrl+0: back to the size as written.
    Reset,
}

impl Input {
    /// The person zooms with the mouse at `at`: the innermost box there with an
    /// `on:zoom=` line hears it, with the zoom to take (`EventKind::Zoom`).
    ///
    /// Nothing is zoomed by it. The page's code writes the box's `zoom=`, on as
    /// many boxes as are to have one zoom, and what is under the mouse stays
    /// under it.
    ///
    /// Returns no event where no box hears it: a host then scrolls, as it does
    /// without Ctrl.
    pub fn zoom(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, at: PointEpx, by: ZoomBy) -> EventList {
        let mut events: EventList = EventList::new();
        if page.intern_lookup("zoom") == crate::page::NO_STR {
            return events;
        }
        let Some(node) = box_that_zooms(page, f, at) else { return events };
        let written: f32 = match rt.written_value(node, PropKey::Zoom) {
            // Of two notches in one frame the second starts where the first
            // went.
            Some(Value::VNum(zoom)) => zoom,
            _ => zoom_written(page, f.look(), node),
        };
        rt.zooms.zoom_at(at);
        let kind: EventKind = EventKind::Zoom { to: ZoomSteps::default().zoomed(written, by), by, at: at - f.rects()[node].origin() };
        self.push_event(page, rt, &mut events, node, kind, event_action(page, node, "zoom"));
        events
    }
}

/// The box with an `on:zoom=` line that a zoom at `at` is for: the box drawn on
/// top there, or the nearest one it sits in. A box that shows nothing and has
/// none around it (an empty `Layers` over the page) is passed over.
fn box_that_zooms(page: &Page, f: Frame<'_>, at: PointEpx) -> Option<NodeId> {
    let mut boxes: Vec<NodeId> = Vec::new();
    crate::draw::boxes_at(page, f, at, &mut boxes);
    for shown in boxes {
        let mut node: NodeId = shown;
        while node != NO_NODE {
            if page.hears(node, "zoom") {
                return Some(node);
            }
            node = zoom_parent(page, f.look(), node);
        }
        if crate::draw::shows_itself(page, f, shown) {
            return None;
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stepped(from: f32, notches: f32) -> f32 {
        ZoomSteps::default().zoomed(from, ZoomBy::Notches(notches))
    }

    #[test]
    fn a_notch_is_a_tenth_and_one_is_hit_exactly() {
        assert!((stepped(1.0, 1.0) - 1.1).abs() < 1e-6);
        assert!((stepped(1.0, -1.0) - 1.0 / 1.1).abs() < 1e-6);
        let three_up: f32 = (0..3).fold(1.0, |zoom, _| stepped(zoom, 1.0));
        assert_eq!((0..3).fold(three_up, |zoom, _| stepped(zoom, -1.0)), 1.0, "up and down again");
        assert_eq!(stepped(0.95, 1.0), 1.0, "past 1 stops at it");
        assert_eq!(stepped(1.05, -1.0), 1.0);
        assert_eq!((stepped(2.95, 1.0), stepped(0.51, -1.0)), (WHEEL_MOST, WHEEL_LEAST));
    }

    /// Two fingers move what is under them as far as they go, whatever a notch
    /// is worth.
    #[test]
    fn a_page_has_steps_and_ends_of_its_own() {
        let steps: ZoomSteps = ZoomSteps { notch: 1.01, least: 0.25, most: 8.0 };
        assert!((steps.zoomed(2.0, ZoomBy::Notches(1.0)) - 2.02).abs() < 1e-5);
        assert_eq!((steps.zoomed(7.99, ZoomBy::Notches(1.0)), steps.zoomed(0.251, ZoomBy::Notches(-1.0))), (8.0, 0.25));
        assert_eq!((steps.zoomed(2.0, ZoomBy::Factor(1.5)), steps.zoomed(2.0, ZoomBy::Factor(0.1)), steps.zoomed(2.0, ZoomBy::Reset)), (3.0, 1.0, 1.0));
        let up: f32 = (0..30).fold(1.0, |zoom, _| steps.zoomed(zoom, ZoomBy::Notches(1.0)));
        assert_eq!((0..30).fold(up, |zoom, _| steps.zoomed(zoom, ZoomBy::Notches(-1.0))), 1.0, "up and down again");
    }

    /// A touchpad sends many small parts of a notch: none may be lost at 1.
    #[test]
    fn small_turns_leave_one() {
        let zoom: f32 = (0..400).fold(1.0, |zoom, _| stepped(zoom, 0.005));
        assert!((zoom - NOTCH.powf(2.0)).abs() < 1e-3, "{zoom}");
    }
}
