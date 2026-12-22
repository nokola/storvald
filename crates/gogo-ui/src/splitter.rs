//! Splitter: the bar between two panes of a Row or a Column, dragged to
//! give one pane more room and the other less.
//!
//! `Row { Panel files width=260 {…} Splitter Panel preview width=fill {…} }`
//!
//! The bar moves the pane whose size is a number. Between two `fill` panes
//! it trades their shares. The other panes of the stack keep their sizes.
//!
//! What a person drags is a write of the pane's `width=` (its `height=` in
//! a Column), as code makes one: it wins over the file, and
//! `Runtime::save_layout` finds it again.

use crate::input::Phase;
use crate::layout::RectEpx;
use crate::page::{Kind, Len, NO_NODE, NodeId, Page, Placement, PropKey, Value};
use crate::prop::{PropValue, Sizing};
use crate::runtime::{Resolved, Runtime};
use crate::units::{Epx, PointEpx};

/// How thick a bar is with no `thickness=`.
pub const SPLITTER_EPX: Epx = Epx(1.0);

/// How far beside its line the mouse takes a bar, over the edges of the
/// panes.
///
/// Needed because a line as thin as a Splitter's cannot be hit.
const GRAB_EPX: Epx = Epx(4.0);

/// How far beside its line a finger takes a bar.
const FINGER_GRAB_EPX: Epx = Epx(12.0);

/// The least size of a pane with no `min_width=` (`min_height=` in a
/// Column).
///
/// Needed so a pane dragged small can still be seen and dragged back.
const LEAST_PANE_EPX: Epx = Epx(40.0);

/// How far an arrow key moves a bar.
const KEY_STEP_EPX: Epx = Epx(10.0);

/// How long the mouse is over a bar before `when hovered` is true.
///
/// Needed so a mouse that crosses a bar on its way does not make it blink.
pub(crate) const HOVER_DELAY_SEC: f32 = 0.3;

/// A `Splitter` and the two panes it sits between.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SplitBar {
    /// The Splitter itself.
    pub bar: NodeId,
    /// The pane written before it: at its left in a Row, above it in a
    /// Column.
    pub before: NodeId,
    /// The pane written after it.
    pub after: NodeId,
    /// The Row or the Column the three are in. Needed because a Dock's bars
    /// and groups are children of the Dock in the file's tree, and stand in
    /// the stack the person's layout says.
    pub stack: NodeId,
}

impl SplitBar {
    /// Whether its panes sit side by side, in a Row: it then moves left and
    /// right.
    pub(crate) fn is_sideways(&self, page: &Page) -> bool {
        page.nodes[self.stack].kind == Kind::Row
    }
}

/// Whether the Splitter `bar` stands in a Row.
pub(crate) fn is_sideways(page: &Page, res: &Resolved, bar: NodeId) -> bool {
    let stack: NodeId = res.placed_parent(page, bar);
    stack != NO_NODE && page.nodes[stack].kind == Kind::Row
}

/// Every bar of the page: the `Splitter` lines of the file, then the ones
/// between the groups of its Docks, as the look `res` has them.
pub(crate) fn bars<'a>(page: &'a Page, res: &'a Resolved) -> impl Iterator<Item = &'a SplitBar> {
    page.splitters.iter().chain(&res.dock_bars)
}

/// Whether the page has a bar: one check for the code a page with none
/// passes at every press and every stack.
#[inline]
pub(crate) fn has_bars(page: &Page, res: &Resolved) -> bool {
    !page.splitters.is_empty() || !res.dock_bars.is_empty()
}

/// The bar `node` is a pane of, if it is beside one.
pub(crate) fn bar_of_pane(page: &Page, res: &Resolved, node: NodeId) -> Option<SplitBar> {
    bars(page, res).copied().find(|split| split.before == node || split.after == node)
}

/// The property a bar writes on its panes.
fn size_key(is_sideways: bool) -> PropKey {
    if is_sideways { PropKey::Width } else { PropKey::Height }
}

fn length_of(placement: &Placement, is_sideways: bool) -> Len {
    if is_sideways { placement.width } else { placement.height }
}

/// The least and the most size of `pane`, a pane beside a Splitter.
pub(crate) fn limits_of(page: &Page, res: &Resolved, pane: NodeId, is_sideways: bool) -> (Epx, Option<Epx>) {
    let placement: &Placement = res.placement_of(pane);
    let (least, most): (Epx, Option<Epx>) = if is_sideways { (placement.min_width, placement.max_width) } else { (placement.min_height, placement.max_height) };
    if least > Epx::ZERO {
        return (least, most);
    }
    // A pane the file itself makes smaller may be that small.
    match length_of(&page.nodes[pane].placement, is_sideways) {
        Len::Exact(written) => (res.zoomed(pane, LEAST_PANE_EPX.min(written)), most),
        _ => (res.zoomed(pane, LEAST_PANE_EPX), most),
    }
}

/// The bar under `at`: the nearest one whose line is within a pointer's
/// reach. `over`: the node that takes input there with no bar counted.
///
/// Needed apart from the walk that finds `over`: the place to grab a bar
/// lies over the edges of its panes, which are drawn after it or before.
/// What lies over the whole stack (a Popup, a dialog's button) still wins.
pub(crate) fn bar_under(page: &Page, res: &Resolved, rects: &[RectEpx], at: PointEpx, over: Option<NodeId>, is_finger: bool) -> Option<NodeId> {
    let grab: Epx = if is_finger { FINGER_GRAB_EPX } else { GRAB_EPX };
    let mut nearest: Option<(Epx, NodeId)> = None;
    for split in bars(page, res) {
        let rect: RectEpx = rects[split.bar];
        let stack: NodeId = split.stack;
        let (along, across): (Epx, Epx) = ((rect.x - at.x).max(at.x - rect.right()), (rect.y - at.y).max(at.y - rect.bottom()));
        let (beside, past_end): (Epx, Epx) = if split.is_sideways(page) { (along, across) } else { (across, along) };
        if beside > grab || past_end > Epx::ZERO || nearest.is_some_and(|(distance, _)| distance <= beside) {
            continue;
        }
        if !rects[stack].contains(at) || over.is_some_and(|node| !res.placed_is_under(page, node, stack)) || crate::input::is_out_of_sight(page, res, split.bar) {
            continue;
        }
        if res.bool(page, split.bar, PropKey::Interactive) == Some(false) {
            continue;
        }
        nearest = Some((beside, split.bar));
    }
    nearest.map(|(_, bar)| bar)
}

/// A bar's two panes as the last layout has them, and how far each goes.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Panes {
    pub split: SplitBar,
    pub is_sideways: bool,
    /// Where the bar stands with the first pane at no size.
    origin: Epx,
    /// The size of each pane: the one before the bar, the one after.
    sizes: [Epx; 2],
    least: [Epx; 2],
    most: [Option<Epx>; 2],
    /// The pane's size is a number, and no share.
    is_number: [bool; 2],
    /// The weight of one epx of a `fill` pane of this stack.
    share_of_epx: f32,
    /// The stack holds a `fill` box beside these two.
    has_other_share: bool,
    /// What each pane's size as written is multiplied by (`zoom=`).
    zooms: [f32; 2],
}

impl Panes {
    /// Returns `None` when a pane is as large as its content: code wrote
    /// `hug` on it, and there is no size to move.
    pub fn read(page: &Page, res: &Resolved, rects: &[RectEpx], split: SplitBar) -> Option<Panes> {
        let is_sideways: bool = split.is_sideways(page);
        let start = |node: NodeId| -> Epx { if is_sideways { rects[node].x } else { rects[node].y } };
        let size = |node: NodeId| -> Epx { if is_sideways { rects[node].w } else { rects[node].h } };
        let both: [NodeId; 2] = [split.before, split.after];
        let mut is_number: [bool; 2] = [false; 2];
        let mut weight: f32 = 0.0;
        let mut shared: Epx = Epx::ZERO;
        for (side, pane) in both.into_iter().enumerate() {
            match length_of(res.placement_of(pane), is_sideways) {
                Len::Exact(_) => is_number[side] = true,
                Len::Fill(share) => {
                    weight += share;
                    shared += size(pane);
                }
                Len::Unset | Len::Hug(_) => return None,
            }
        }
        let mut has_other_share: bool = false;
        let mut largest: Epx = Epx::ZERO;
        for other in res.children(page, split.stack) {
            if both.contains(&other) || res.gone(page, other) {
                continue;
            }
            let node = &page.nodes[other];
            let share: f32 = match length_of(res.placement_of(other), is_sideways) {
                _ if node.kind == Kind::Gap => if node.gap_fill { node.gap } else { 0.0 },
                Len::Fill(share) | Len::Hug(share) => share,
                _ => 0.0,
            };
            if share <= 0.0 {
                continue;
            }
            has_other_share = true;
            // Beside a number, the pane's own share changes with each
            // step: what an epx weighs is read from a box that stands
            // still, so a step made before the next frame counts right.
            if is_number != [false; 2] && size(other) > largest {
                largest = size(other);
                weight = share;
                shared = largest;
            }
        }
        let limits: [(Epx, Option<Epx>); 2] = both.map(|pane| limits_of(page, res, pane, is_sideways));
        Some(Panes {
            split,
            is_sideways,
            origin: start(split.bar) - size(split.before),
            sizes: both.map(size),
            least: limits.map(|(least, _)| least),
            most: limits.map(|(_, most)| most),
            is_number,
            share_of_epx: if shared > Epx::ZERO { weight / shared.0 } else { 1.0 },
            has_other_share,
            zooms: both.map(|pane| res.zoom_of(pane)),
        })
    }

    /// The size of the pane before the bar.
    pub fn before(&self) -> Epx {
        self.sizes[0]
    }

    /// Where the bar starts, along the stack.
    pub fn bar_start(&self) -> Epx {
        self.origin + self.sizes[0]
    }

    /// `at`'s place along the stack.
    pub fn along(&self, at: PointEpx) -> Epx {
        if self.is_sideways { at.x } else { at.y }
    }

    /// The size of the pane before the bar that puts the bar's start at
    /// `start`, held to what both panes allow.
    pub fn before_for(&self, start: Epx) -> Epx {
        self.held(start - self.origin)
    }

    /// `before`, held to what both panes allow. Panes with no room for
    /// both limits stay as they are.
    pub fn held(&self, before: Epx) -> Epx {
        let (first, last): (Epx, Epx) = self.ends();
        if last < first { self.sizes[0] } else { before.max(first).min(last) }
    }

    /// The least and the most size of the pane before the bar, with what
    /// the pane after it allows.
    fn ends(&self) -> (Epx, Epx) {
        let both: Epx = self.sizes[0] + self.sizes[1];
        let first: Epx = self.most[1].map_or(self.least[0], |most| self.least[0].max(both - most));
        let last: Epx = self.most[0].map_or(both - self.least[1], |most| most.min(both - self.least[1]));
        (first, last)
    }

    /// What `on:edit=` and `on:change=` carry with the first pane at
    /// `before`: the size of the pane whose size is a number, or of the
    /// first one between two `fill` panes. As the file writes it, whatever
    /// zoom the pane shows at.
    pub fn reported(&self, before: Epx) -> Epx {
        if !self.is_number[0] && self.is_number[1] { (self.sizes[0] + self.sizes[1] - before) / self.zooms[1] } else { before / self.zooms[0] }
    }

    /// Whether a step of the bar writes the pane at `side` (0 before, 1
    /// after): not the one `fill` box of its stack, which takes what is
    /// left.
    fn is_written(&self, side: usize) -> bool {
        self.is_number[side] || !self.is_number[1 - side] || self.has_other_share
    }

    /// Writes the panes' sizes with the first one at `before`.
    pub fn write(&self, rt: &mut Runtime, before: Epx) {
        let sizes: [Epx; 2] = [before, self.sizes[0] + self.sizes[1] - before];
        for (side, pane) in [self.split.before, self.split.after].into_iter().enumerate() {
            if self.is_written(side) {
                let size: Sizing = if self.is_number[side] { Sizing::Exact(sizes[side] / self.zooms[side]) } else { Sizing::Fill(sizes[side].0 * self.share_of_epx) };
                rt.write_pane_size(pane, size_key(self.is_sideways), size.into_value());
            }
        }
    }

    /// What code or a person wrote for the two sizes, to put back.
    fn written(&self, rt: &Runtime) -> [WrittenSize; 2] {
        let key: PropKey = size_key(self.is_sideways);
        [self.split.before, self.split.after].map(|pane| WrittenSize { pane, key, value: rt.written_value(pane, key), is_persons: rt.pane_sizes.contains(&(pane, key)) })
    }
}

/// A pane's size as it was written before a drag.
#[derive(Clone, Copy, Debug)]
struct WrittenSize {
    pane: NodeId,
    key: PropKey,
    /// `None`: the file's holds.
    value: Option<Value>,
    /// A person moved it, and code did not write it.
    is_persons: bool,
}

/// A bar a pointer holds.
#[derive(Clone, Copy, Debug)]
pub(crate) struct SplitDrag {
    /// The pointer that holds it.
    pub id: u64,
    panes: Panes,
    /// How far from the bar's start the pointer took it.
    held_at: Epx,
    /// The size of the pane before the bar, as the drag has it now.
    now: Epx,
    was: [WrittenSize; 2],
}

/// What a step of a drag changed.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum SplitStep {
    Nothing,
    /// The size `on:edit=` carries.
    Moved(Epx),
    /// The pointer let go: the size `on:change=` carries, when the bar
    /// stands elsewhere than before the drag.
    Ended(Option<Epx>),
}

impl SplitDrag {
    pub fn new(rt: &Runtime, panes: Panes, id: u64, at: PointEpx) -> SplitDrag {
        SplitDrag { id, panes, held_at: panes.along(at) - panes.bar_start(), now: panes.before(), was: panes.written(rt) }
    }

    /// The bar it holds.
    pub fn bar(&self) -> NodeId {
        self.panes.split.bar
    }

    /// Follows the pointer, now at `at` of the stack as the layout placed
    /// it. `panes`: the two as the last layout has them.
    ///
    /// The size comes from the pointer's place alone, not from its last
    /// step: several moves between two frames, or one at a limit, leave the
    /// bar under the pointer.
    pub fn step(&mut self, rt: &mut Runtime, panes: Option<Panes>, phase: Phase, at: PointEpx) -> SplitStep {
        // The window was resized under the drag: the two have another room
        // between them.
        if let Some(panes) = panes
            && (panes.sizes[0] + panes.sizes[1] - self.panes.sizes[0] - self.panes.sizes[1]).abs() > Epx(0.5)
        {
            self.panes = panes;
            self.now = panes.before();
        }
        if phase == Phase::Cancel {
            self.put_back(rt);
            return SplitStep::Ended(None);
        }
        let to: Epx = self.panes.before_for(self.panes.along(at) - self.held_at);
        let is_moved: bool = to != self.now;
        if is_moved {
            self.now = to;
            self.panes.write(rt, to);
        }
        if phase == Phase::Up {
            if self.now == self.panes.before() {
                // Back where it was taken: nobody sized these panes.
                self.put_back(rt);
                return SplitStep::Ended(None);
            }
            return SplitStep::Ended(Some(self.panes.reported(self.now)));
        }
        if is_moved { SplitStep::Moved(self.panes.reported(to)) } else { SplitStep::Nothing }
    }

    /// Puts both panes back to what they were before the drag.
    pub fn put_back(&self, rt: &mut Runtime) {
        for was in self.was {
            match was.value {
                Some(value) => rt.write_pane_size(was.pane, was.key, value),
                None => rt.clear_prop(was.pane, was.key),
            }
            if !was.is_persons {
                rt.pane_sizes.retain(|entry| *entry != (was.pane, was.key));
            }
        }
    }
}

/// Which way a key moves a bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyStep {
    /// Toward the start of the stack: Left in a Row, Up in a Column.
    Back,
    Forward,
    /// Home: the pane before it as small as it goes.
    First,
    /// End: as large as it goes.
    Last,
}

/// The last step a key made on a bar.
///
/// Needed because two keys may come before one frame: the second starts
/// from where the first put the bar, which no layout shows yet.
#[derive(Clone, Copy, Debug)]
pub(crate) struct LastKeyStep {
    bar: NodeId,
    /// The size of the pane before the bar, as the layout showed it at the
    /// step.
    shown: Epx,
    /// What the step made of it.
    made: Epx,
}

/// Moves the bar of `panes` by a key.
///
/// Returns the size `on:change=` carries, `None` when the bar is as far as
/// it goes.
pub(crate) fn step_by_key(rt: &mut Runtime, panes: &Panes, step: KeyStep, last: &mut Option<LastKeyStep>) -> Option<Epx> {
    let bar: NodeId = panes.split.bar;
    let from: Epx = last.filter(|last| last.bar == bar && last.shown == panes.before()).map_or(panes.before(), |last| last.made);
    let (first, end): (Epx, Epx) = panes.ends();
    let to: Epx = panes.held(match step {
        KeyStep::Back => from - KEY_STEP_EPX,
        KeyStep::Forward => from + KEY_STEP_EPX,
        KeyStep::First => first,
        KeyStep::Last => end,
    });
    *last = Some(LastKeyStep { bar, shown: panes.before(), made: to });
    if to == from {
        return None;
    }
    panes.write(rt, to);
    Some(panes.reported(to))
}
