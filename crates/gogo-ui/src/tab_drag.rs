//! A tab that a pointer drags: to another place in its strip, or, in a
//! `Dock`, into another group or to a side of one.
//!
//! Nothing moves until the pointer lifts. While it drags, a mark says what
//! the drop will do: a line between two tabs, or a tint of the room the pane
//! will get. So a step of a drag lays out nothing.

use crate::dock::{DesktopPlace, DesktopPoint, Dock, DockTab, Group, Holds, NO_PART, PANE_WINDOW_BAR_HEIGHT_EPX, OutsidePane, PaneWindow, PaneWindowId, Part, RoomSharing, is_strip, strip_in, with_along};
use crate::draw::{ClipText, Draw, Fit, Sampling, Side, TextAlign, mul_alpha};
use crate::input::{Event, EventKind, event_action};
use crate::layout::{RectEpx, TextMeasure, laying_kind, rows_box};
use crate::page::{Color_Straight_Srgb_4xU8_RGBA, ImageKey, Kind, Len, NO_KEY, NO_NODE, NO_STR, NodeId, NodeName, Page, PropKey, StrId};
use crate::runtime::{Resolved, Runtime};
use crate::units::{Epx, PointEpx, SizeEpx};

/// How near an edge of the whole Dock a drop lands beside everything in it.
const DOCK_EDGE_EPX: Epx = Epx(8.0);
/// The part of a group, from each side, where a drop splits it.
const SPLIT_PART: f32 = 0.1;
/// The least width of that part: a tenth of a narrow group is hard to hit.
const SPLIT_LEAST_EPX: Epx = Epx(20.0);
/// The part of the Dock a pane gets that is dropped at the Dock's own edge.
const DOCK_EDGE_SHARE: f32 = 1.0 / 3.0;
/// A group narrower than this has no room for two.
const SPLIT_ROOM_EPX: Epx = Epx(80.0);
const LINE_EPX: Epx = Epx(2.0);
/// How far out of its strip a pointer drags a tab before the tab leaves it
/// (`on:drag_out=`): nearer, the hand only shook.
const DRAG_OUT_EPX: Epx = Epx(24.0);
const TINT_OPACITY: f32 = 0.25;
const LABEL_FONT_SIZE_EPX: Epx = Epx(13.0);
const HINT_FONT_SIZE_EPX: Epx = Epx(11.0);
const LABEL_PAD_EPX: PointEpx = PointEpx { x: Epx(10.0), y: Epx(5.0) };
/// A longer name is cut: the label covers the marks under it.
const LABEL_MOST_WIDTH_EPX: Epx = Epx(260.0);
/// Clear of the system's arrow, which is about this large.
const LABEL_FROM_POINTER_EPX: PointEpx = PointEpx { x: Epx(12.0), y: Epx(18.0) };
const LABEL_CORNER_EPX: Epx = Epx(4.0);
/// As large as the icon of a file is in a list or on a tab.
const LABEL_ICON_EPX: Epx = Epx(16.0);
const LABEL_ICON_GAP_EPX: Epx = Epx(6.0);
const LABEL_PLATE: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x33, 0x33, 0x33, 0xF5]);
/// Under the title bar of a dragged pane's window: an empty page.
const WINDOW_PLATE: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x22, 0x22, 0x22, 0xFF]);
const LABEL_BORDER: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0xFF, 0xFF, 0xFF, 0x28]);
const LABEL_SHADOW: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 0x50]);
const LABEL_WORDS: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0xFF, 0xFF, 0xFF, 0xFF]);
const HINT_WORDS: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0xFF, 0xFF, 0xFF, 0xA8]);

/// What a pointer drags.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Dragged {
    Tab(NodeId),
    /// A whole group of a Dock, by the empty room of its strip, this node.
    Group(NodeId),
}

impl Dragged {
    pub fn node(self) -> NodeId {
        match self {
            Dragged::Tab(node) | Dragged::Group(node) => node,
        }
    }
}

/// A tab or a group that a pointer holds.
#[derive(Clone, Copy, Debug)]
pub(crate) struct TabDrag {
    /// The pointer that holds it.
    pub id: u64,
    /// When that pointer landed, in seconds (`Touch::t`).
    pub began_at: f64,
    /// The `Tabs` or the `Dock` it is dragged in.
    pub holder: NodeId,
    pub what: Dragged,
    /// The tab its strip or its group showed before the press that began the
    /// drag, when that press picked the dragged tab.
    pub shown_before: Option<NodeId>,
}

impl Side {
    fn is_sideways(self) -> bool {
        matches!(self, Side::Left | Side::Right)
    }

    fn is_before(self) -> bool {
        matches!(self, Side::Left | Side::Top)
    }

    /// The part `share` of `rect` at this side.
    fn part_of(self, rect: RectEpx, share: f32) -> RectEpx {
        let (w, h): (Epx, Epx) = if self.is_sideways() { (rect.w * share, rect.h) } else { (rect.w, rect.h * share) };
        match self {
            Side::Left | Side::Top => RectEpx { w, h, ..rect },
            Side::Right => RectEpx { x: rect.right() - w, w, h, ..rect },
            Side::Bottom => RectEpx { y: rect.bottom() - h, w, h, ..rect },
        }
    }
}

/// Where a drop lands.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum TabDrop {
    /// In a strip, before its tab `at` (its tab count: after the last one).
    /// `group`: the Dock's group, 0 for a `Tabs`.
    Strip { group: u32, at: usize },
    /// In a group, after its tabs.
    Join(u32),
    /// Beside a group, which gives it half of its room, or less to panes that
    /// keep their size (`Dock::size_to_keep`).
    Beside(u32, Side),
    /// Beside everything in the Dock, or in a pane window, this large. Last:
    /// a box of the root it lands in, the Dock's own or that window's.
    Edge(Side, Epx, u32),
    /// In a pane window of its own, whose boxes lie in `place`
    /// (`PaneWindow`). `at_desktop`: where the host's window opens on the
    /// desktop; `None`: where the host puts it.
    Window { id: PaneWindowId, place: RectEpx, held_at: Option<PointEpx>, at_desktop: Option<DesktopPoint> },
}

impl TabDrop {
    /// The Dock's group it lands in or beside.
    pub(crate) fn group(self) -> Option<u32> {
        match self {
            TabDrop::Strip { group, .. } | TabDrop::Join(group) | TabDrop::Beside(group, _) => Some(group),
            TabDrop::Edge(..) | TabDrop::Window { .. } => None,
        }
    }
}

/// What a drop does, and the room its mark shows.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Landing {
    pub drop: TabDrop,
    mark: RectEpx,
    /// `Some`: the mark is a line between two tabs, its thickness measured
    /// in from this side of `mark` (`Draw::Line`). `None`: a tint over the
    /// room the drop fills.
    line: Option<Side>,
}

/// What a page shows while a tab is dragged.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct DropMark {
    rect: RectEpx,
    /// As `Landing::line`.
    line: Option<Side>,
    /// The `Tabs` or the `Dock`: the mark takes its page's `accent`.
    holder: NodeId,
}

/// What a person sees of something they drag which stays where it is, as a row
/// of a `List` (`on:drag_out=`): a name beside the pointer, an icon left of
/// it, and a smaller line under it.
///
/// ```text
/// DragLabel { name: "main.rs", icon: Some(icons::RUST), hint: "Esc to cancel" }
/// DragLabel { name: "main.rs", ..DragLabel::default() }
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct DragLabel<'a> {
    pub name: &'a str,
    /// The icon that stands beside the name where it was taken. `None`: none.
    pub icon: Option<ImageKey>,
    /// What nobody would guess, as how to cancel. `""`: no second line.
    pub hint: &'a str,
}

/// A `DragLabel`, measured and ready to draw: on a dark plate with a shadow, as
/// gogo's edit bar has, so it reads over a light page and a dark one.
///
/// Needed so a person sees what they hold, and how to let it be. A host draws
/// it over all its pages, for the pointer goes over any of them, and where its
/// windows follow the pointer as a window of its own outside them
/// (`window_draws`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragPlate {
    name: StrId,
    of_name: SizeEpx,
    icon: Option<ImageKey>,
    /// `None`: no second line.
    hint: Option<StrId>,
    of_hint: SizeEpx,
    font: StrId,
}

impl DragPlate {
    /// The plate of `label`, in the font of `page`, which keeps its words among
    /// its texts. `look`: the page's, of its last frame.
    pub fn new(page: &mut Page, look: &Resolved, label: &DragLabel<'_>, measure: &dyn TextMeasure) -> DragPlate {
        let font: StrId = look.font(page, NodeId::new(0)).unwrap_or(NO_STR);
        let size_of = |words: &str, font_size: Epx| if words.is_empty() { SizeEpx { w: Epx::ZERO, h: Epx::ZERO } } else { measure.measure(words, font_size, None, Some(page.str(font)).filter(|font| !font.is_empty())) };
        let (of_name, of_hint): (SizeEpx, SizeEpx) = (size_of(label.name, LABEL_FONT_SIZE_EPX), size_of(label.hint, HINT_FONT_SIZE_EPX));
        DragPlate { name: page.intern(label.name), of_name, icon: label.icon, hint: (!label.hint.is_empty()).then(|| page.intern(label.hint)), of_hint, font }
    }

    /// The room the icon takes from the words, with the gap after it.
    fn icon_room(&self) -> Epx {
        if self.icon.is_some() { LABEL_ICON_EPX + LABEL_ICON_GAP_EPX } else { Epx::ZERO }
    }

    /// How high the line of the name is: no lower than the icon.
    fn name_height(&self) -> Epx {
        if self.icon.is_some() { self.of_name.h.max(LABEL_ICON_EPX) } else { self.of_name.h }
    }

    fn size(&self) -> SizeEpx {
        SizeEpx { w: (self.icon_room() + self.of_name.w.max(self.of_hint.w) + LABEL_PAD_EPX.x * 2.0).min(LABEL_MOST_WIDTH_EPX), h: self.name_height() + self.of_hint.h + LABEL_PAD_EPX.y * 2.0 }
    }

    fn line(&self, rect: RectEpx, text: StrId, font_size: Epx, color: Color_Straight_Srgb_4xU8_RGBA) -> Draw {
        Draw::Text { rect, text, key: NO_KEY, font_size, color, halign: TextAlign::Start, valign: TextAlign::Center, wrap: false, font: self.font, clip: ClipText::End }
    }

    /// The icon, at the left of `line` and in the middle of its height.
    fn icon_in(&self, line: RectEpx) -> Option<Draw> {
        let rect: RectEpx = RectEpx { x: line.x, y: line.y + (line.h - LABEL_ICON_EPX) / 2.0, w: LABEL_ICON_EPX, h: LABEL_ICON_EPX };
        self.icon.map(|image| Draw::Image { rect, image, tint: LABEL_WORDS, fit: Fit::Contain, window: None, sampling: Sampling::Smooth })
    }

    /// Hands `draw` the label's own commands, below and right of a pointer at
    /// `at`, and whole inside `room`. `at` may be outside `room`: the label
    /// then lies at the nearest edge.
    ///
    /// WARNING: draw them with the page `new` got: it has the words.
    pub fn draws(&self, at: PointEpx, room: RectEpx, draw: impl FnOnce(&[Draw])) {
        let inside = |wanted: Epx, start: Epx, end: Epx, size: Epx| wanted.min(end - size).max(start);
        let size: SizeEpx = self.size();
        let plate: RectEpx = RectEpx { x: inside(at.x + LABEL_FROM_POINTER_EPX.x, room.x, room.right(), size.w), y: inside(at.y + LABEL_FROM_POINTER_EPX.y, room.y, room.bottom(), size.h), w: size.w, h: size.h };
        let shadow: RectEpx = RectEpx { x: plate.x - Epx(1.0), y: plate.y + Epx(1.0), w: plate.w + Epx(2.0), h: plate.h + Epx(2.0) };
        let inner: RectEpx = RectEpx { x: plate.x + LABEL_PAD_EPX.x, y: plate.y + LABEL_PAD_EPX.y, w: plate.w - LABEL_PAD_EPX.x * 2.0, h: plate.h - LABEL_PAD_EPX.y * 2.0 };
        let words: RectEpx = RectEpx { x: inner.x + self.icon_room(), w: inner.w - self.icon_room(), ..inner };
        let of_name: RectEpx = RectEpx { h: self.name_height(), ..words };
        let of_hint: RectEpx = RectEpx { y: words.y + of_name.h, h: words.h - of_name.h, ..words };
        let all = [
            Some(Draw::Quad { rect: shadow, color: LABEL_SHADOW, corner: LABEL_CORNER_EPX + Epx(1.0), border: Epx::ZERO, border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT }),
            Some(Draw::Quad { rect: plate, color: LABEL_PLATE, corner: LABEL_CORNER_EPX, border: Epx(1.0), border_color: LABEL_BORDER }),
            self.icon_in(RectEpx { h: of_name.h, ..inner }),
            Some(Draw::ClipPush(words)),
            Some(self.line(of_name, self.name, LABEL_FONT_SIZE_EPX, LABEL_WORDS)),
            self.hint.map(|hint| self.line(of_hint, hint, HINT_FONT_SIZE_EPX, HINT_WORDS)),
            Some(Draw::ClipPop),
        ];
        hand_on(all, draw);
    }

    /// Hands `draw` the label as a window `size` large, from its top left: a
    /// title bar with the icon and the name, where the first tab of a window
    /// of a `Dock` is, and an empty page under it with the hint in its middle.
    ///
    /// Needed by a host that shows what is dragged outside its windows: a
    /// person sees the window they get, and where, before they let go.
    ///
    /// WARNING: as `draws`.
    pub fn window_draws(&self, size: SizeEpx, draw: impl FnOnce(&[Draw])) {
        let window: RectEpx = RectEpx { x: Epx::ZERO, y: Epx::ZERO, w: size.w, h: size.h };
        let bar: RectEpx = RectEpx { h: PANE_WINDOW_BAR_HEIGHT_EPX, ..window };
        let in_bar: RectEpx = RectEpx { x: LABEL_ICON_GAP_EPX * 2.0, w: size.w - LABEL_ICON_GAP_EPX * 4.0, ..bar };
        let words: RectEpx = RectEpx { x: in_bar.x + self.icon_room(), w: in_bar.w - self.icon_room(), ..in_bar };
        let under: RectEpx = RectEpx { y: bar.h, h: size.h - bar.h, ..window };
        let plate = |rect: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA| Draw::Quad { rect, color, corner: Epx::ZERO, border: Epx::ZERO, border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT };
        let of_hint: RectEpx = RectEpx { x: ((size.w - self.of_hint.w) / 2.0).max(Epx::ZERO), y: under.y + (under.h - self.of_hint.h) / 2.0, w: self.of_hint.w, h: self.of_hint.h };
        let all = [
            Some(plate(window, WINDOW_PLATE)),
            Some(plate(bar, LABEL_PLATE)),
            self.icon_in(in_bar),
            Some(self.line(words, self.name, LABEL_FONT_SIZE_EPX, LABEL_WORDS)),
            self.hint.map(|hint| self.line(of_hint, hint, HINT_FONT_SIZE_EPX, HINT_WORDS)),
        ];
        hand_on(all, draw);
    }
}

/// Hands `draw` those of `all` that are there, in their order.
///
/// Needed so a step of a drag allocates nothing.
fn hand_on<const COUNT: usize>(all: [Option<Draw>; COUNT], draw: impl FnOnce(&[Draw])) {
    let mut draws: [Draw; COUNT] = [Draw::ClipPop; COUNT];
    let mut count: usize = 0;
    for made in all.into_iter().flatten() {
        draws[count] = made;
        count += 1;
    }
    draw(&draws[..count]);
}

/// The place among `tabs` a drop at `at` goes to, and the line that shows
/// it, with the side of it its thickness is measured from. `is_down`: the
/// tabs lie one under the other.
fn place_between(rects: &[RectEpx], strip: RectEpx, tabs: &[NodeId], is_down: bool, at: PointEpx) -> Option<(usize, RectEpx, Side)> {
    let distance = |node: &NodeId| -> Epx {
        let rect: RectEpx = rects[*node];
        (rect.x - at.x).max(at.x - rect.right()).max(Epx::ZERO) + (rect.y - at.y).max(at.y - rect.bottom()).max(Epx::ZERO)
    };
    let nearest: usize = (0..tabs.len()).min_by(|a, b| distance(&tabs[*a]).0.total_cmp(&distance(&tabs[*b]).0))?;
    let rect: RectEpx = rects[tabs[nearest]];
    let is_after: bool = if is_down { at.y > rect.center().y } else { at.x > rect.center().x };
    let place: usize = nearest + usize::from(is_after);
    let mut line: RectEpx = if is_down {
        RectEpx { y: if is_after { rect.bottom() } else { rect.y } - LINE_EPX / 2.0, h: LINE_EPX, ..rect }
    } else {
        RectEpx { x: if is_after { rect.right() } else { rect.x } - LINE_EPX / 2.0, w: LINE_EPX, ..rect }
    };
    // Whole at the ends of the strip, and for a tab that is scrolled half
    // out of it.
    line.x = line.x.min(strip.right() - line.w).max(strip.x);
    line.y = line.y.min(strip.bottom() - line.h).max(strip.y);
    Some((place, line, if is_down { Side::Top } else { Side::Left }))
}

/// Whether a pointer at `at` has dragged a tab out of the strip `strip`.
///
/// `out_of_strip`: how far out of the strip a tab leaves it, where the
/// host's windows follow the pointer: as far as a press may shake. `None`:
/// as far as no hand shakes (`DRAG_OUT_EPX`).
pub(crate) fn is_dragged_out(strip: RectEpx, at: PointEpx, out_of_strip: Option<Epx>) -> bool {
    is_farther_out(strip, at, out_of_strip.unwrap_or(DRAG_OUT_EPX))
}

/// Whether `at` is farther than `far` outside `rect`, to any side.
fn is_farther_out(rect: RectEpx, at: PointEpx, far: Epx) -> bool {
    let across: Epx = (rect.x - at.x).max(at.x - rect.right());
    let down: Epx = (rect.y - at.y).max(at.y - rect.bottom());
    across.max(down) > far
}

/// Whether the tabs of `strip` lie one under the other.
fn lies_down(page: &Page, res: &Resolved, strip: NodeId) -> bool {
    rows_box(page, strip).is_some_and(|rows| laying_kind(page, res, rows) == Kind::Column)
}

impl Runtime {
    /// What a drag that starts on `node` moves: a tab of a Dock or of a
    /// `Tabs` with an `on:reorder=` line, or a Dock's group by the empty room
    /// of its strip.
    ///
    /// Returns it with its `Tabs` or its `Dock`, or `None` when nothing there
    /// drags: a tab the file writes into a `Tabs` keeps its place, so does a
    /// pane that says `can_drag=false` and the group it is in, and the one
    /// group of a Dock has nowhere to go.
    pub(crate) fn dragged_at(&self, page: &Page, node: NodeId) -> Option<(NodeId, Dragged)> {
        if page.nodes[node].kind == Kind::Tabs {
            let (dock, group) = self.docks.iter().find_map(|dock| dock.group_of_strip(page, node).map(|group| (dock, group)))?;
            let has_fixed: bool = dock.group(group).is_some_and(|group| group.tabs.iter().any(|tab| is_fixed(page, &self.resolved, tab)));
            return (dock.group_count(page) > 1 && !has_fixed).then_some((page.docks[dock.plan].dock, Dragged::Group(node)));
        }
        if page.nodes[node].kind != Kind::Tab {
            return None;
        }
        if let Some((dock, group, at)) = self.docks.iter().find_map(|dock| dock.place_of(node).map(|(group, at)| (dock, group, at))) {
            let has_place: bool = dock.group(group).is_some_and(|group| is_fixed(page, &self.resolved, &group.tabs[at]));
            return (!has_place).then_some((page.docks[dock.plan].dock, Dragged::Tab(node)));
        }
        let (tabs, rows) = self.movable_tabs(page, node)?;
        // One tab alone has no other place in its strip, but can leave it.
        let can_move: bool = rows.len() > 1 && event_action(page, node, "reorder").is_some();
        (can_move || event_action(page, node, "drag_out").is_some()).then_some((tabs, Dragged::Tab(node)))
    }

    /// The `Tabs` that `tab` is made in by a `repeat`, and all the tabs of
    /// that `repeat` in their order.
    fn movable_tabs(&self, page: &Page, tab: NodeId) -> Option<(NodeId, Vec<NodeId>)> {
        let repeat: NodeId = page.declared_parent(tab);
        if repeat == NO_NODE || page.nodes[repeat].kind != Kind::Repeat {
            return None;
        }
        let mut tabs: NodeId = repeat;
        while tabs != NO_NODE && page.nodes[tabs].kind != Kind::Tabs {
            tabs = page.declared_parent(tabs);
        }
        if tabs == NO_NODE || is_strip(page, tabs) {
            return None;
        }
        let rows: Vec<NodeId> = self.tab_rows(page, tabs).into_iter().filter(|row| page.declared_parent(*row) == repeat).collect();
        Some((tabs, rows))
    }

    /// Where a drop of `drag` at `at` lands.
    ///
    /// Returns `None` where it would change nothing.
    pub(crate) fn landing_at(&self, page: &Page, res: &Resolved, rects: &[RectEpx], drag: &TabDrag, at: PointEpx) -> Option<Landing> {
        if let Some(dock) = self.docks.iter().find(|dock| page.docks[dock.plan].dock == drag.holder) {
            return dock.landing_at(page, res, rects, drag.what, at);
        }
        let strip: RectEpx = rects[drag.holder];
        let (_, rows) = self.movable_tabs(page, drag.what.node())?;
        if !strip.contains(at) {
            return None;
        }
        let from: usize = rows.iter().position(|row| *row == drag.what.node())?;
        let (place, mark, side) = place_between(rects, strip, &rows, lies_down(page, res, drag.holder), at)?;
        (place != from && place != from + 1).then_some(Landing { drop: TabDrop::Strip { group: 0, at: place }, mark, line: Some(side) })
    }

    /// Shows the mark of `landing`, or none.
    pub(crate) fn show_drop_mark(&mut self, holder: NodeId, landing: Option<Landing>) {
        let mark: Option<DropMark> = landing.map(|landing| DropMark { rect: landing.mark, line: landing.line, holder });
        if self.drop_mark != mark {
            self.drop_mark = mark;
            self.dirty = true;
        }
    }

    /// Shows the line of a drop among `tabs`, tabs of the strip `holder` (a
    /// `Tabs`): where what is let go at `at` goes. `None` takes the line
    /// away.
    ///
    /// Needed for what comes to a strip from outside it, as the tabs of a
    /// window dropped on another window's strip: gogo drags no tab then, and
    /// only the page's code knows that a drop lands.
    ///
    /// `rects`: the last frame's. `at`: in the page's epx.
    ///
    /// Returns the place among `tabs` the line is at, `tabs.len()` after the
    /// last one. `None` with no line: no `at`, or no tab.
    pub fn show_drop_line(&mut self, page: &Page, rects: &[RectEpx], holder: NodeId, tabs: &[NodeId], at: Option<PointEpx>) -> Option<usize> {
        let found = at.and_then(|at| place_between(rects, rects[holder], tabs, lies_down(page, &self.resolved, holder), at));
        self.show_drop_mark(holder, found.map(|(place, mark, side)| Landing { drop: TabDrop::Strip { group: 0, at: place }, mark, line: Some(side) }));
        found.map(|(place, ..)| place)
    }

    /// The mark of a tab that is dragged: where it goes when the pointer
    /// lifts, in the page's `accent`: a line between two tabs, one
    /// thickness in pixels wherever it sits (`Draw::Line`), or a tint over
    /// the room a drop fills. In the page's own epx.
    ///
    /// A host draws it over the page AND over the pages it shows in boxes of
    /// this one, for a pane is often filled by such a page. So it is no part
    /// of the page's own draw commands.
    ///
    /// Returns `None` while no tab is dragged, or where a drop does nothing.
    pub fn drop_mark(&self, page: &Page) -> Option<Draw> {
        let mark: DropMark = self.drop_mark?;
        let accent = self.resolved().color(page, mark.holder, PropKey::Color).or_else(|| page.default_accent())?;
        Some(match mark.line {
            Some(side) => Draw::Line { rect: mark.rect, color: accent, side },
            None => Draw::Quad { rect: mark.rect, color: mul_alpha(accent, TINT_OPACITY), corner: Epx::ZERO, border: Epx(1.0), border_color: accent },
        })
    }

    /// The place the tab `tab` of a `Tabs` gets among the tabs of its
    /// `repeat` when it is dropped before the one at `before`.
    pub(crate) fn place_after_drop(&self, page: &Page, tab: NodeId, before: usize) -> Option<usize> {
        let (_, rows) = self.movable_tabs(page, tab)?;
        let from: usize = rows.iter().position(|row| *row == tab)?;
        Some(if from < before { before - 1 } else { before })
    }

    /// Moves `pane`, a pane of a Dock, into a new group of tabs at the side
    /// `side` of the group `beside` is in, which gives it half of its room: as
    /// the person does who drags its tab there. It shows there.
    ///
    /// Needed by a program that opens something to be seen together with what
    /// led to it: a file beside the list of its mistakes.
    ///
    /// Returns false, and moves nothing, for a node that is no pane with a tab
    /// in that Dock, or when `beside` is `pane`.
    pub fn move_pane_beside(&mut self, page: &Page, pane: impl NodeName, beside: impl NodeName, side: Side) -> bool {
        let (pane, beside): (NodeId, NodeId) = (pane.node(), beside.node());
        let tab_of = |dock: &Dock, pane: NodeId| {
            let part = dock.find(&|part| part.group().is_some_and(|group| group.tabs.iter().any(|tab| tab.pane == pane && tab.tab != NO_NODE)))?;
            Some((part.id, part.group()?.tabs.iter().find(|tab| tab.pane == pane)?.tab))
        };
        let found = self.docks.iter().find_map(|dock| Some((page.docks[dock.plan].dock, tab_of(dock, pane)?.1, tab_of(dock, beside)?.0)));
        let Some((dock, tab, group)) = found.filter(|_| pane != beside) else { return false };
        self.drop_in_dock(page, dock, Dragged::Tab(tab), TabDrop::Beside(group, side));
        true
    }

    /// Moves what the pointer drags out of the Dock `drag.holder` into a
    /// pane window that the pointer holds. Called while the pointer is down,
    /// with its place `at` in the page.
    ///
    /// Needed for a pane the person drags to another monitor: a host shows
    /// the pane window in a window of its own, under the pointer
    /// (`take_held_pane_window`).
    ///
    /// What is dragged may be every pane a pane window shows: its one tab,
    /// or its one strip. Then the pointer holds that window again. Needed
    /// to bring a pane back: the host moves the window with the pointer,
    /// and lands it where the person lets go (`drop_pane_window_at`).
    ///
    /// Gotcha: every pane the Dock itself shows stays in it: such a drag
    /// goes on.
    ///
    /// `out_of_strip`: how far out of its strip the pointer takes a tab
    /// before the tab has a window, where the host's windows follow the
    /// pointer (`Input::set_can_windows_follow_pointer`): along its strip a
    /// tab goes to another place there, and anywhere else its window lands
    /// where the person lets go. The one tab of a pane window takes its
    /// window along at once. `None`, where a new window stays where the
    /// system puts it: what is dragged leaves once `at` is farther than a
    /// hand shakes (`DRAG_OUT_EPX`) from the Dock and from each of its pane
    /// windows, and a pane window's one tab once it is that far from the
    /// tab. Until then the drag shows its marks in the Dock.
    ///
    /// WARNING: call only for a Dock whose line says `can_drag_pane_to_new_window=true`.
    ///
    /// Returns the pane window; `None` when the drag goes on.
    #[cold]
    #[inline(never)]
    pub(crate) fn pane_window_of_dragged_out(&mut self, page: &Page, rects: &[RectEpx], drag: &TabDrag, at: PointEpx, out_of_strip: Option<Epx>) -> Option<PaneWindowId> {
        let dock_at: usize = self.docks.iter().position(|dock| page.docks[dock.plan].dock == drag.holder)?;
        let dock: &Dock = &self.docks[dock_at];
        let source: u32 = dock.group_dragged(page, drag.what)?;
        if dock.is_all_of_its_root(source, drag.what) {
            let root: usize = dock.root_of(source);
            if root == 0 || (out_of_strip.is_none() && !is_dragged_out(rects[drag.what.node()], at, None)) {
                return None;
            }
            return Some(self.docks[dock_at].hold_window_again(root, at));
        }
        let source_node: NodeId = dock.find(&|part| part.id == source)?.node;
        let has_left: bool = match out_of_strip {
            Some(far) => {
                let strip: NodeId = strip_in(page, source_node);
                strip != NO_NODE && is_farther_out(rects[strip], at, far)
            }
            None => is_dragged_out(rects[drag.holder], at, None) && dock.windows.iter().all(|window| is_dragged_out(window.place, at, None)),
        };
        if !has_left {
            return None;
        }
        let group: RectEpx = rects[source_node];
        // The window's title bar lies over its first strip of tabs, or
        // holds that strip, which stands on the bar's lower edge.
        let plan: &crate::dock::DockPlan = &page.docks[dock.plan];
        let bar: Epx = dock.pane_window_bar_height(page, &self.resolved);
        let strip: Epx = rects[strip_in(page, source_node)].h;
        let top_of = |tall: Epx| if plan.has_tabs_in_bar { (bar - tall).max(Epx::ZERO) } else { bar };
        let held_at: PointEpx = match drag.what {
            // Its tab is the window's first: the middle of that tab.
            Dragged::Tab(tab) => PointEpx { x: rects[tab].w / 2.0, y: top_of(rects[tab].h) + rects[tab].h / 2.0 },
            // The strip comes whole: the point of it the pointer is at.
            Dragged::Group(strip) => PointEpx { x: (at.x - group.x).max(Epx::ZERO).min(group.w), y: top_of(rects[strip].h) + rects[strip].h / 2.0 },
        };
        // The group's panes keep their size: the bar lies over the group,
        // or takes the room of its strip.
        let size: crate::units::SizeEpx = crate::units::SizeEpx { w: group.w, h: group.h + bar - if plan.has_tabs_in_bar { strip } else { Epx::ZERO } };
        self.move_to_pane_window(page, drag.holder, drag.what, size, Some(held_at))
    }

    /// Shows where the pane window `id` lands if its window is let go with
    /// the pointer at `at` of the page: the mark a group dragged there shows
    /// (`Runtime::drop_mark`). `None`: the window is let go or left, and the
    /// mark goes.
    ///
    /// Needed because a person who moves a pane's window over the Dock
    /// cannot tell otherwise whether it joins a group, takes half of a place,
    /// or lies beside everything.
    ///
    /// `rects`: the last frame's.
    ///
    /// Returns whether a mark shows: a drop there lands.
    pub fn show_pane_window_landing(&mut self, page: &Page, rects: &[RectEpx], id: PaneWindowId, at: Option<PointEpx>) -> bool {
        let found = self.docks.iter().find_map(|dock| {
            let window: usize = dock.windows.iter().position(|window| window.id == id)?;
            Some((page.docks[dock.plan].dock, at.and_then(|at| dock.landing_of_window(page, &self.resolved, rects, window, at))))
        });
        let Some((dock, landing)) = found else { return false };
        self.show_drop_mark(dock, landing);
        landing.is_some()
    }

    /// Lands the pane window `id` at `at` of the page, where the person let
    /// go of its window: over the Dock, or over another pane window of it.
    /// It goes where a group dragged there by its strip goes: behind the
    /// tabs of the group under `at`, into half of that group's room, or
    /// beside everything. A window with several groups keeps how they lie,
    /// but behind the tabs of a group its panes are tabs there, one after
    /// the other.
    ///
    /// Needed for a pane in a window of its own to come back among the
    /// others, and for two such panes to share one window.
    ///
    /// `rects`: the last frame's.
    ///
    /// Returns whether it landed: its window is gone then
    /// (`take_pane_windows_news`).
    pub fn drop_pane_window_at(&mut self, page: &Page, rects: &[RectEpx], id: PaneWindowId, at: PointEpx) -> bool {
        let found = self.docks.iter().enumerate().find_map(|(dock_at, dock)| {
            let window: usize = dock.windows.iter().position(|window| window.id == id)?;
            let landing: Landing = dock.landing_of_window(page, &self.resolved, rects, window, at)?;
            Some((dock_at, window, landing.drop))
        });
        let Some((dock_at, window, drop)) = found else { return false };
        let mut docks: Vec<Dock> = std::mem::take(&mut self.docks);
        docks[dock_at].land_window(page, window, drop);
        docks[dock_at].write_looks_of_panes(self, page);
        let dock: NodeId = page.docks[docks[dock_at].plan].dock;
        self.docks = docks;
        self.show_drop_mark(dock, None);
        self.dirty = true;
        true
    }

    /// Whether a Dock of the page takes a pane that is none of its own: its
    /// line says `on:pane_from_outside=`.
    pub fn takes_panes_from_outside(&self, page: &Page) -> bool {
        self.docks.iter().any(|dock| event_action(page, page.docks[dock.plan].dock, "pane_from_outside").is_some())
    }

    /// Where a pane of another page lands when it is let go at `at` of this
    /// page: in a Dock whose line says `on:pane_from_outside=`, as one tab
    /// dragged there lands.
    fn outside_landing_at(&self, page: &Page, rects: &[RectEpx], at: PointEpx) -> Option<(NodeId, Landing)> {
        self.docks.iter().find_map(|dock| {
            let node: NodeId = page.docks[dock.plan].dock;
            event_action(page, node, "pane_from_outside")?;
            let landing: Landing = dock.landing_of(page, &self.resolved, rects, Moved { source: NO_PART, from: 0, is_all: true, is_tab: true }, at)?;
            Some((node, landing))
        })
    }

    /// Shows where a pane of another page lands if it is let go with the
    /// pointer at `at` of this page: the mark of a Dock whose line says
    /// `on:pane_from_outside=`. `None`, or a point over no such Dock, takes
    /// the mark away.
    ///
    /// Needed by a host whose pointer holds a pane of one page over another
    /// page: gogo knows one page, so the host asks each page under the
    /// pointer.
    ///
    /// `rects`: the last frame's.
    ///
    /// Returns whether a mark shows: a drop there is one this page hears
    /// (`drop_outside_pane`).
    pub fn show_outside_pane_landing(&mut self, page: &Page, rects: &[RectEpx], at: Option<PointEpx>) -> bool {
        match at.and_then(|at| self.outside_landing_at(page, rects, at)) {
            Some((dock, landing)) => {
                self.show_drop_mark(dock, Some(landing));
                true
            }
            None => {
                // The mark of an earlier call, not one of a tab dragged in
                // another strip of the page.
                if let Some(holder) = self.drop_mark.map(|mark| mark.holder).filter(|holder| event_action(page, *holder, "pane_from_outside").is_some()) {
                    self.show_drop_mark(holder, None);
                }
                false
            }
        }
    }

    /// The person let go of a pane of another page with the pointer at `at`
    /// of this page. Over a Dock whose line says `on:pane_from_outside=`,
    /// the place is kept for the page's code
    /// (`land_panes_from_outside`), and the mark goes.
    ///
    /// Returns the event for the page's handler, which the host hands on:
    /// `pane_from_outside` on that Dock. `None`: nothing here takes it.
    pub fn drop_outside_pane(&mut self, page: &Page, rects: &[RectEpx], at: PointEpx) -> Option<Event> {
        let (dock, landing) = self.outside_landing_at(page, rects, at)?;
        self.show_drop_mark(dock, None);
        if let Some(of) = self.docks.iter_mut().find(|of| page.docks[of.plan].dock == dock) {
            of.outside_drop = Some(landing.drop);
        }
        Some(Event { node: dock, kind: EventKind::PaneFromOutside, action: event_action(page, dock, "pane_from_outside") })
    }

    /// Whether a Dock of the page gives a pane of another page that is let go
    /// outside every window one of its own (`drop_outside_pane_in_window`).
    pub fn gives_outside_panes_a_window(&self, page: &Page) -> bool {
        self.docks.iter().any(|dock| {
            let plan: &crate::dock::DockPlan = &page.docks[dock.plan];
            plan.windows != NO_NODE && event_action(page, plan.dock, "pane_from_outside").is_some()
        })
    }

    /// The person let go of a pane of another page outside every window of
    /// the program. The first Dock whose line says both
    /// `on:pane_from_outside=` and `can_drag_pane_to_new_window=true` takes it
    /// into a pane window of its own. `place`: where the host's window opens,
    /// and how large; `None`: where the host puts it, as large as the group
    /// used last.
    ///
    /// Needed so that such a drop ends as a tab's does that is dragged out of
    /// the window.
    ///
    /// Returns the event for the page's handler, as `drop_outside_pane` does:
    /// `land_panes_from_outside` in it makes the window. `None`: no Dock here
    /// takes it.
    pub fn drop_outside_pane_in_window(&mut self, page: &Page, rects: &[RectEpx], place: Option<DesktopPlace>) -> Option<Event> {
        for at in 0..self.docks.len() {
            let dock: NodeId = page.docks[self.docks[at].plan].dock;
            let Some(action) = event_action(page, dock, "pane_from_outside") else { continue };
            if let Some(drop) = self.new_pane_window_drop(page, rects, dock, place) {
                self.docks[at].outside_drop = Some(drop);
                return Some(Event { node: dock, kind: EventKind::PaneFromOutside, action: Some(action) });
            }
        }
        None
    }

    /// Forgets the place a pane from outside was let go at
    /// (`drop_outside_pane`). Called by the host once the page's handler
    /// returned: a handler that took nothing leaves it behind.
    pub fn forget_outside_landing(&mut self) {
        self.docks.iter_mut().for_each(|dock| dock.outside_drop = None);
    }

    /// The panes in the pane window `id`, in the order of its groups and
    /// their tabs: a row of a `repeat` by its key, a pane the file writes by
    /// itself by its node.
    ///
    /// Needed by a host that offers a held pane window to another page: that
    /// page's code asks the page they are of about each pane.
    pub fn pane_window_panes(&self, id: PaneWindowId) -> Vec<OutsidePane> {
        let mut panes: Vec<OutsidePane> = Vec::new();
        if let Some(window) = self.docks.iter().find_map(|dock| dock.windows.iter().find(|window| window.id == id)) {
            let of = |tab: &DockTab| tab.key.clone().map_or(OutsidePane::Written(tab.pane), OutsidePane::Row);
            window.root.each(&mut |part| panes.extend(part.group().into_iter().flat_map(|group| group.tabs.iter().filter(|tab| tab.is_here()).map(of))));
        }
        panes
    }

    /// Puts `panes`, panes of the Dock that just heard `pane_from_outside`,
    /// where the pane from outside was let go: the first one there, each
    /// next one a tab behind it. Called by the page's code in that handler,
    /// after it made the panes (`set_items`), which open where any new pane
    /// does.
    ///
    /// Needed because only the page's code can make a pane for what came
    /// from another page, and only gogo knows where the mark was.
    ///
    /// Returns false, with nothing moved, when no drop waits, or none of
    /// `panes` is a pane of that Dock.
    pub fn land_panes_from_outside(&mut self, page: &Page, panes: &[NodeId]) -> bool {
        let Some((at, mut drop)) = self.docks.iter_mut().enumerate().find_map(|(at, dock)| Some((at, dock.outside_drop.take()?))) else { return false };
        let mut docks: Vec<Dock> = std::mem::take(&mut self.docks);
        let mut has_landed: bool = false;
        for pane in panes {
            if let Some(next) = docks[at].land_pane(page, *pane, drop) {
                (drop, has_landed) = (next, true);
            }
        }
        docks[at].write_looks_of_panes(self, page);
        self.docks = docks;
        self.dirty = true;
        has_landed
    }

    /// Moves what was dragged in the Dock `holder` to where it was dropped,
    /// and picks it there.
    ///
    /// Returns the tab of the pane that shows now and did not before.
    pub(crate) fn drop_in_dock(&mut self, page: &Page, holder: NodeId, what: Dragged, drop: TabDrop) -> Option<NodeId> {
        let at: usize = self.docks.iter().position(|dock| page.docks[dock.plan].dock == holder)?;
        let mut docks: Vec<Dock> = std::mem::take(&mut self.docks);
        let news: Option<NodeId> = docks[at].move_to(page, what, drop);
        docks[at].write_looks_of_panes(self, page);
        self.docks = docks;
        self.dirty = true;
        news
    }

    /// Shows the pane again that a group of a Dock showed before the mouse
    /// picked another one there, which `drag` has taken out of the group.
    ///
    /// Needed because the mouse picks a tab as its button goes down: a person
    /// who looks at a.rs and drags the tab of c.rs beside it would find b.rs
    /// at the place of a.rs, the tab before the one that left.
    ///
    /// Changes nothing while the dragged pane is still in that group.
    pub(crate) fn show_again_what_drag_hid(&mut self, page: &Page, drag: &TabDrag) {
        let Some(shown) = drag.shown_before else { return };
        let Some(at) = self.docks.iter().position(|dock| page.docks[dock.plan].dock == drag.holder) else { return };
        let mut docks: Vec<Dock> = std::mem::take(&mut self.docks);
        if docks[at].show_after_other_left(shown, drag.what.node()) {
            docks[at].write_looks_of_panes(self, page);
            self.dirty = true;
        }
        self.docks = docks;
    }
}

/// What a drop moves, as the search for its landing needs it.
#[derive(Clone, Copy)]
struct Moved {
    /// Its group. `NO_PART`: a pane window with several groups, which is in
    /// none.
    source: u32,
    /// A tab's place in `source`.
    from: usize,
    /// Whether nothing of `source` stays behind.
    is_all: bool,
    /// One tab, which lands between two tabs of a strip. Else all of a
    /// group or of a pane window, which lands behind a strip's tabs.
    is_tab: bool,
}

impl Dock {
    /// How many groups have room on screen, those of pane windows too.
    fn group_count(&self, page: &Page) -> usize {
        self.roots().map(|root| groups_open_in(page, root)).sum()
    }

    /// The id of the group whose strip of tabs is `strip`.
    fn group_of_strip(&self, page: &Page, strip: NodeId) -> Option<u32> {
        if !is_strip(page, strip) {
            return None;
        }
        self.find(&|part| part.node == page.nodes[strip].parent && part.group().is_some()).map(|part| part.id)
    }

    fn landing_at(&self, page: &Page, res: &Resolved, rects: &[RectEpx], what: Dragged, at: PointEpx) -> Option<Landing> {
        // Where it comes from: its group, its place there, and whether the
        // group goes with it.
        let moved: Moved = match what {
            Dragged::Tab(tab) => {
                let (id, from) = self.place_of(tab)?;
                let group: &Group = self.group(id)?;
                // Hidden while it was dragged: it drops nowhere.
                if !group.tabs[from].is_here() {
                    return None;
                }
                Moved { source: id, from, is_all: group.tabs.iter().filter(|tab| tab.is_here()).count() == 1, is_tab: true }
            }
            Dragged::Group(strip) => Moved { source: self.group_of_strip(page, strip)?, from: 0, is_all: true, is_tab: false },
        };
        self.landing_of(page, res, rects, moved, at)
    }

    /// Where the pane window at `window` of `self.windows` lands when its
    /// window is let go with the pointer at `at`.
    ///
    /// Returns `None` where it would change nothing: off the Dock and its
    /// other pane windows, or over its own boxes.
    fn landing_of_window(&self, page: &Page, res: &Resolved, rects: &[RectEpx], window: usize, at: PointEpx) -> Option<Landing> {
        let root: &Part = &self.windows[window].root;
        if root.node != NO_NODE && rects[root.node].contains(at) {
            return None;
        }
        // One group lands as its strip dragged there does; several are in
        // no group that a drop could be a drop back into. One pane alone
        // lands as its tab does: between two tabs of a strip.
        let source: u32 = if root.group().is_some() { root.id } else { NO_PART };
        let is_tab: bool = root.group().is_some_and(|group| group.tabs.iter().filter(|tab| tab.is_here()).count() == 1);
        self.landing_of(page, res, rects, Moved { source, from: 0, is_all: true, is_tab }, at)
    }

    fn landing_of(&self, page: &Page, res: &Resolved, rects: &[RectEpx], moved: Moved, at: PointEpx) -> Option<Landing> {
        let Moved { source, from, is_all, is_tab } = moved;
        // The Dock itself or the pane window the pointer is over: a drop
        // lands among the boxes of that one. A strip first: the one of a
        // pane window's tabs may sit in that window's title bar, over the
        // window's boxes.
        let has_strip_at = |part: &Part| -> bool {
            let strip: NodeId = if part.node != NO_NODE && part.group().is_some_and(|group| group.shown().is_some()) { strip_in(page, part.node) } else { NO_NODE };
            strip != NO_NODE && rects[strip].contains(at)
        };
        let by_strip: Option<(&Part, &Part)> = self.roots().find_map(|root| Some((root, root.find(&has_strip_at)?)));
        let (root, part): (&Part, &Part) = match by_strip {
            Some(found) => found,
            None => {
                let root: &Part = self.roots().find(|root| root.node != NO_NODE && rects[root.node].contains(at))?;
                (root, root.find(&|part| part.group().is_some() && part.node != NO_NODE && rects[part.node].contains(at))?)
            }
        };
        let whole: RectEpx = rects[root.node];
        let group: &Group = part.group()?;
        let room: RectEpx = rects[part.node];
        let strip: NodeId = strip_in(page, part.node);
        let has_strip: bool = group.shown().is_some();
        if has_strip && rects[strip].contains(at) {
            if !is_tab {
                return (part.id != source).then_some(Landing { drop: TabDrop::Join(part.id), mark: room, line: None });
            }
            // A pane that is hidden, or whose item has not come, has no tab
            // to show a line at.
            let tabs: Vec<usize> = (0..group.tabs.len()).filter(|at| group.tabs[*at].is_here()).collect();
            let nodes: Vec<NodeId> = tabs.iter().map(|at| group.tabs[*at].tab).collect();
            // Not before a pane that keeps its place: after the last such one.
            let fixed: usize = tabs.iter().take_while(|at| is_fixed(page, res, &group.tabs[**at])).count();
            let at: PointEpx = if fixed == 0 { at } else { PointEpx { x: at.x.max(rects[nodes[fixed - 1]].right()), y: at.y } };
            let (place, mark, side) = place_between(rects, rects[strip], &nodes, lies_down(page, res, strip), at)?;
            let is_same: bool = part.id == source && tabs.iter().position(|at| *at == from).is_some_and(|from| place == from || place == from + 1);
            let place: usize = tabs.get(place).copied().unwrap_or(group.tabs.len());
            return (!is_same).then_some(Landing { drop: TabDrop::Strip { group: part.id, at: place }, mark, line: Some(side) });
        }
        // After the strips: the tabs of the topmost groups lie at the Dock's
        // edge, and a drag along them is for a place between them.
        if groups_open_in(page, root) > 1 {
            let near = [(Side::Left, at.x - whole.x), (Side::Right, whole.right() - at.x), (Side::Top, at.y - whole.y), (Side::Bottom, whole.bottom() - at.y)];
            let nearest = near.into_iter().min_by(|a, b| a.1.0.total_cmp(&b.1.0)).filter(|(_, distance)| *distance < DOCK_EDGE_EPX);
            if let Some((side, _)) = nearest {
                let mark: RectEpx = side.part_of(whole, self.share_of_moved(page, rects, moved, side, whole, DOCK_EDGE_SHARE));
                return Some(Landing { drop: TabDrop::Edge(side, if side.is_sideways() { mark.w } else { mark.h }, root.id), mark, line: None });
            }
        }
        let body: RectEpx = if has_strip { RectEpx { y: rects[strip].bottom(), h: room.bottom() - rects[strip].bottom(), ..room } } else { room };
        // How deep the pointer is in from each side, in parts of the strip
        // of room where a drop there splits the group.
        let depth = |distance: Epx, size: Epx| -> f32 { distance / (size * SPLIT_PART).max(SPLIT_LEAST_EPX) };
        let sides = [(Side::Left, depth(at.x - body.x, body.w)), (Side::Right, depth(body.right() - at.x, body.w)), (Side::Top, depth(at.y - body.y, body.h)), (Side::Bottom, depth(body.bottom() - at.y, body.h))];
        let nearest = sides.into_iter().filter(|(side, _)| if side.is_sideways() { room.w } else { room.h } > SPLIT_ROOM_EPX).min_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, depth)| *depth < 1.0);
        if let Some((side, _)) = nearest {
            // All of a group beside itself is where it was.
            return (part.id != source || !is_all).then_some(Landing { drop: TabDrop::Beside(part.id, side), mark: side.part_of(room, self.share_of_moved(page, rects, moved, side, room, 0.5)), line: None });
        }
        (part.id != source).then_some(Landing { drop: TabDrop::Join(part.id), mark: body, line: None })
    }

    /// The part of `room` that `moved` gets at its side `side`: `most`, or as
    /// much as its panes have now where they keep their size
    /// (`size_to_keep`).
    fn share_of_moved(&self, page: &Page, rects: &[RectEpx], moved: Moved, side: Side, room: RectEpx, most: f32) -> f32 {
        let of = |rect: RectEpx| -> Epx { if side.is_sideways() { rect.w } else { rect.h } };
        let source: Option<&Part> = self.find(&|part| part.id == moved.source && part.node != NO_NODE);
        let Some((source, group)) = source.and_then(|part| Some((part, part.group()?))) else { return most };
        let tabs: &[DockTab] = if moved.is_tab { &group.tabs[moved.from..=moved.from] } else { &group.tabs };
        match self.size_to_keep(page, source.id, tabs, side.is_sideways()) {
            Some(_) => most.min(of(rects[source.node]) / of(room).max(Epx(1.0))),
            None => most,
        }
    }

    /// Shows the pane whose tab is `shown` in its group, once the pane whose
    /// tab is `left` is in another one. The group in use stays the one it is.
    ///
    /// Returns whether it did.
    fn show_after_other_left(&mut self, shown: NodeId, left: NodeId) -> bool {
        let Some((id, at)) = self.place_of(shown) else { return false };
        if self.place_of(left).is_none_or(|(other, _)| other == id) {
            return false;
        }
        let Some((_, group)) = self.group_mut(|part, _| part.id == id) else { return false };
        group.picked = at;
        (self.is_changed, self.is_stale) = (true, true);
        true
    }

    /// Moves `what` to where it was dropped, and picks it there.
    ///
    /// Returns the tab of the pane that shows now and did not before.
    fn move_to(&mut self, page: &Page, what: Dragged, drop: TabDrop) -> Option<NodeId> {
        let source: u32 = match what {
            Dragged::Tab(tab) => self.place_of(tab)?.0,
            Dragged::Group(strip) => self.group_of_strip(page, strip)?,
        };
        let shown: Option<NodeId> = {
            let group: &Group = self.group(source)?;
            group.shown().map(|at| group.tabs[at].tab)
        };
        let size: Option<Epx> = match (drop, self.group(source)?) {
            (TabDrop::Beside(_, side), group) => match what {
                Dragged::Tab(tab) => self.size_to_keep(page, source, &group.tabs.iter().filter(|other| other.tab == tab).cloned().collect::<Vec<DockTab>>(), side.is_sideways()),
                Dragged::Group(_) => self.size_to_keep(page, source, &group.tabs, side.is_sideways()),
            },
            _ => None,
        };
        // Taken out of its group: its tabs, and which of them is picked.
        let (tabs, picked, from, home): (Vec<DockTab>, usize, usize, u32) = match what {
            Dragged::Tab(tab) => {
                let from: usize = self.place_of(tab)?.1;
                let (_, group) = self.group_mut(|part, _| part.id == source)?;
                (vec![group.take(from)], 0, from, NO_PART)
            }
            Dragged::Group(_) => {
                // Beside another it stays the group it is (its name in the
                // file, its `empty` block); joined to another, only its tabs
                // go.
                let is_kept: bool = matches!(drop, TabDrop::Beside(..) | TabDrop::Edge(..) | TabDrop::Window { .. });
                let (_, group) = self.group_mut(|part, _| part.id == source)?;
                let home: u32 = if is_kept { std::mem::replace(&mut group.home, NO_PART) } else { NO_PART };
                (std::mem::take(&mut group.tabs), std::mem::take(&mut group.picked), 0, home)
            }
        };
        let used: u32 = match drop {
            TabDrop::Strip { group: id, at } => {
                let at: usize = if id == source && from < at { at - 1 } else { at };
                let (_, group) = self.group_mut(|part, _| part.id == id)?;
                for (place, tab) in tabs.into_iter().enumerate() {
                    group.tabs.insert((at + place).min(group.tabs.len()), tab);
                }
                group.picked = (at + picked).min(group.tabs.len() - 1);
                id
            }
            TabDrop::Join(id) => {
                let (_, group) = self.group_mut(|part, _| part.id == id)?;
                group.picked = group.tabs.len() + picked;
                group.tabs.extend(tabs);
                id
            }
            TabDrop::Beside(..) | TabDrop::Edge(..) | TabDrop::Window { .. } => {
                let id: u32 = self.new_id();
                let made = Part::new(id, Len::Fill(1.0), Holds::Group(Group { home, tabs, picked }));
                match drop {
                    TabDrop::Beside(beside, side) => self.put_beside(page, beside, side, made, size),
                    TabDrop::Edge(side, size, in_root) => self.put_at_edge(page, self.root_of(in_root), side, size, made),
                    TabDrop::Window { id, place, held_at, at_desktop } => self.open_window(PaneWindow::new(id, made, place, held_at, at_desktop)),
                    TabDrop::Strip { .. } | TabDrop::Join(_) => {}
                }
                // What opened in the group it was opens in the one it is.
                if matches!(what, Dragged::Group(_)) {
                    for entry in self.used.iter_mut().filter(|entry| entry.1 == source) {
                        entry.1 = id;
                    }
                }
                id
            }
        };
        self.prune(page);
        self.note_use(used);
        self.is_changed = true;
        self.is_stale = true;
        let group: &Group = self.group(used)?;
        group.shown().map(|at| group.tabs[at].tab).filter(|tab| Some(*tab) != shown)
    }

    /// Moves the pane `pane` to where `drop` says, and picks it there. By the
    /// pane, not by its tab: a pane made in this frame has no tab yet.
    ///
    /// Returns where a pane that follows it goes: a tab behind it. `None`,
    /// with nothing moved, for a node that is no pane of this Dock, and when
    /// the group the drop is for is gone.
    fn land_pane(&mut self, page: &Page, pane: NodeId, drop: TabDrop) -> Option<TabDrop> {
        if drop.group().is_some_and(|id| self.group(id).is_none()) {
            return None;
        }
        let source: u32 = self.find(&|part| part.group().is_some_and(|group| group.tabs.iter().any(|tab| tab.pane == pane)))?.id;
        let (_, group) = self.group_mut(|part, _| part.id == source)?;
        let from: usize = group.tabs.iter().position(|tab| tab.pane == pane)?;
        let tab: DockTab = group.take(from);
        let (used, next): (u32, TabDrop) = match drop {
            TabDrop::Strip { group: id, at } => {
                let at: usize = if id == source && from < at { at - 1 } else { at };
                let (_, group) = self.group_mut(|part, _| part.id == id)?;
                let at: usize = at.min(group.tabs.len());
                group.tabs.insert(at, tab);
                group.picked = at;
                (id, TabDrop::Strip { group: id, at: at + 1 })
            }
            TabDrop::Join(id) => {
                let (_, group) = self.group_mut(|part, _| part.id == id)?;
                group.tabs.push(tab);
                group.picked = group.tabs.len() - 1;
                (id, TabDrop::Join(id))
            }
            TabDrop::Beside(..) | TabDrop::Edge(..) | TabDrop::Window { .. } => {
                let id: u32 = self.new_id();
                let made = Part::new(id, Len::Fill(1.0), Holds::Group(Group { home: NO_PART, tabs: vec![tab], picked: 0 }));
                match drop {
                    TabDrop::Beside(beside, side) => self.put_beside(page, beside, side, made, None),
                    TabDrop::Edge(side, size, in_root) => self.put_at_edge(page, self.root_of(in_root), side, size, made),
                    TabDrop::Window { id, place, held_at, at_desktop } => self.open_window(PaneWindow::new(id, made, place, held_at, at_desktop)),
                    TabDrop::Strip { .. } | TabDrop::Join(_) => {}
                }
                (id, TabDrop::Join(id))
            }
        };
        self.prune(page);
        self.note_use(used);
        (self.is_changed, self.is_stale) = (true, true);
        Some(next)
    }

    /// Puts the boxes of the pane window at `window` of `self.windows` where
    /// `drop` says, in the Dock itself or in another pane window, and closes
    /// that window. Beside a group or beside everything its boxes stay as
    /// they lie; in a group its panes are tabs, in the order of its groups.
    fn land_window(&mut self, page: &Page, window: usize, drop: TabDrop) {
        let size: Option<Epx> = match (drop, &self.windows[window].root) {
            (TabDrop::Beside(_, side), root) => root.group().and_then(|group| self.size_to_keep(page, root.id, &group.tabs, side.is_sideways())),
            _ => None,
        };
        let PaneWindow { root, .. } = self.take_window(window);
        let mut first: Option<u32> = None;
        root.each(&mut |part| first = first.or(part.group().map(|_| part.id)));
        // What joins a group: every tab, and which of the first group's
        // shows.
        let tabs_of = |root: &Part| -> (Vec<DockTab>, usize) {
            let (mut tabs, mut picked): (Vec<DockTab>, Option<usize>) = (Vec::new(), None);
            root.each(&mut |part| {
                if let Some(group) = part.group() {
                    picked = picked.or(Some(group.picked));
                    tabs.extend(group.tabs.iter().cloned());
                }
            });
            (tabs, picked.unwrap_or(0))
        };
        let used: Option<u32> = match drop {
            TabDrop::Strip { group: id, at } => {
                let (tabs, picked) = tabs_of(&root);
                self.group_mut(|part, _| part.id == id).map(|(_, group)| {
                    let at: usize = at.min(group.tabs.len());
                    group.tabs.splice(at..at, tabs);
                    group.picked = (at + picked).min(group.tabs.len().saturating_sub(1));
                    id
                })
            }
            TabDrop::Join(id) => {
                let (tabs, picked) = tabs_of(&root);
                self.group_mut(|part, _| part.id == id).map(|(_, group)| {
                    group.picked = group.tabs.len() + picked;
                    group.tabs.extend(tabs);
                    id
                })
            }
            TabDrop::Beside(beside, side) => {
                self.put_beside(page, beside, side, root, size);
                first
            }
            TabDrop::Edge(side, size, in_root) => {
                self.put_at_edge(page, self.root_of(in_root), side, size, root);
                first
            }
            // No landing of a window is a window.
            TabDrop::Window { .. } => None,
        };
        self.prune(page);
        if let Some(used) = used {
            self.note_use(used);
        }
        (self.is_changed, self.is_stale) = (true, true);
    }

    /// Puts `made` at the side `side` of the group `id`, which gives it half
    /// of its room, or `size` where that is less (`size_to_keep`). No other box
    /// changes its size.
    fn put_beside(&mut self, page: &Page, id: u32, side: Side, mut made: Part, size: Option<Epx>) {
        let root: usize = self.root_of(id);
        if self.root_at(root).id == id {
            self.wrap_root_at(root, side.is_sideways());
        }
        let next: u32 = self.new_id();
        let sharing: RoomSharing<'_> = self.sharing(page);
        let along: usize = usize::from(!side.is_sideways());
        // Sizes of a pane window it comes from say nothing here.
        made.forget_rooms();
        let around: Option<&mut Part> = self.find_mut(&|part| matches!(&part.holds, Holds::Split { parts, .. } if parts.iter().any(|part| part.id == id)));
        let Some((Holds::Split { is_sideways, parts }, whole)) = around.map(|part| (&mut part.holds, part.room)) else { return };
        let Some(at) = parts.iter().position(|part| part.id == id) else { return };
        let half_of = |size: Epx| -> Epx { ((size - sharing.bar) * 0.5).max(Epx::ZERO) };
        // What `made` takes, and what the group is left with.
        let taken_of = |whole: Epx| -> Epx { size.map_or(half_of(whole), |size| size.min(half_of(whole))) };
        let left_of = |whole: Epx| -> Epx { (whole - sharing.bar - taken_of(whole)).max(Epx::ZERO) };
        let [made_room, left_room] = [parts[at].room.map(|room| with_along(room, along, taken_of(room[along]))), parts[at].room.map(|room| with_along(room, along, left_of(room[along])))];
        if *is_sideways == side.is_sideways() {
            let has_rooms: bool = sharing.are_rooms_known(along, whole, parts);
            give_rest_to_last(page, parts);
            let keeps_size: bool = sharing.keeps_size(&parts[at], *is_sideways);
            let beside: &mut Part = &mut parts[at];
            let [left, taken]: [Len; 2] = match beside.size {
                Len::Exact(whole) => [Len::Exact(left_of(whole)), Len::Exact(taken_of(whole))],
                Len::Fill(share) => [Len::Fill(share * 0.5); 2],
                other => [other; 2],
            };
            if keeps_size && let Len::Exact(size) = beside.size {
                beside.own_size = beside.own_size.or(Some(size));
            }
            (beside.size, beside.room) = (left, left_room);
            (made.size, made.room, made.origin) = (taken, made_room, Some(id));
            parts.insert(if side.is_before() { at } else { at + 1 }, made);
            if has_rooms {
                let keep_size: Vec<bool> = parts.iter().map(|part| sharing.keeps_size(part, *is_sideways)).collect();
                sharing.size_by_rooms(along, parts, &keep_size, None, 0.0);
            }
            return;
        }
        let mut beside: Part = std::mem::replace(&mut parts[at], Part::new(next, Len::Fill(1.0), Holds::Split { is_sideways: side.is_sideways(), parts: Vec::new() }));
        // The new split has the place of the group: what belongs to that goes
        // to it.
        let around: &mut Part = &mut parts[at];
        (around.size, around.room, around.origin, around.own_size) = (beside.size, beside.room, beside.origin.take(), beside.own_size.take());
        (beside.size, beside.room) = (Len::Fill(1.0), left_room);
        (made.room, made.origin) = (made_room, Some(id));
        // Beside one that fills, it has its own size.
        if let (Some(_), Some(room)) = (size, made_room) {
            made.size = Len::Exact(room[along]);
        }
        if let Holds::Split { parts: inside, .. } = &mut around.holds {
            *inside = if side.is_before() { vec![made, beside] } else { vec![beside, made] };
        }
    }

    /// Puts `made`, `size` large, at the side `side` of everything in the
    /// root `root` (`Dock::root_at`).
    fn put_at_edge(&mut self, page: &Page, root: usize, side: Side, size: Epx, mut made: Part) {
        if !matches!(&self.root_at(root).holds, Holds::Split { is_sideways, .. } if *is_sideways == side.is_sideways()) {
            self.wrap_root_at(root, side.is_sideways());
        }
        let sharing: RoomSharing<'_> = self.sharing(page);
        let along: usize = usize::from(!side.is_sideways());
        made.forget_rooms();
        let root: &mut Part = self.root_at_mut(root);
        let whole: Option<[Epx; 2]> = root.room;
        let Holds::Split { parts, .. } = &mut root.holds else { return };
        give_rest_to_last(page, parts);
        // The `fill` boxes give the room, each by its share.
        let given: Epx = size + sharing.bar;
        let filled = |part: &Part| -> bool { matches!(part.size, Len::Fill(_)) && !part.is_folded(page) };
        let total: Epx = parts.iter().filter(|part| filled(part)).filter_map(|part| part.room).fold(Epx::ZERO, |sum, room| sum + room[along]);
        for part in parts.iter_mut().filter(|part| filled(part)) {
            part.room = part.room.map(|room| with_along(room, along, room[along] * (1.0 - given.0 / total.0.max(1.0)).max(0.0)));
        }
        made.size = Len::Exact(size);
        made.room = whole.map(|whole| with_along(whole, along, size));
        parts.insert(if side.is_before() { 0 } else { parts.len() }, made);
    }
}

/// Whether the pane of `tab` keeps the place the file gives it: its line says
/// `can_drag=false`.
fn is_fixed(page: &Page, res: &Resolved, tab: &DockTab) -> bool {
    tab.pane != NO_NODE && res.bool(page, tab.pane, PropKey::CanDrag) == Some(false)
}

/// How many groups of `root` have room on screen.
fn groups_open_in(page: &Page, root: &Part) -> usize {
    let mut count: usize = 0;
    root.each_open(page, &mut |part| count += usize::from(part.group().is_some()));
    count
}

/// With no `fill` box among those of `parts` that show, the last one is shown
/// as large as what is left: makes it `fill`, so it goes on taking that when
/// it is no longer the last.
fn give_rest_to_last(page: &Page, parts: &mut [Part]) {
    let has_share: bool = parts.iter().any(|part| matches!(part.size, Len::Fill(_)) && !part.is_folded(page));
    if !has_share && let Some(last) = parts.iter_mut().rfind(|part| !part.is_folded(page)) {
        last.size = Len::Fill(1.0);
    }
}
