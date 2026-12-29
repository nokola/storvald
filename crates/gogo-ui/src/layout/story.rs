//! Why a box of a page is as big as it is, and where its room comes from
//! (`size_story`): what a tool shows beside a box picked in a preview.
//!
//! Needed so a size can be understood without reading the layout's rules:
//! "236 wide: narrower than its words, 412, for its Row has 300 and the
//! button after it takes 64". The story is worked out with the layout's
//! own measures, after a layout, so it never tells another rule than the
//! one that placed the box.

use super::*;

/// Why a box of a laid-out page has its size (`size_story`).
#[derive(Clone, Debug, PartialEq)]
pub struct SizeStory {
    /// The box's rectangle as its parent placed it, in epx of the page,
    /// before a Scroll above it pans it.
    pub rect: RectEpx,
    pub width: AxisStory,
    pub height: AxisStory,
    /// The box that placed it and the room it had; `None` for the page's
    /// root, which the viewport places.
    pub parent: Option<ParentRoom>,
}

/// Why a box is as wide, or as tall, as it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AxisStory {
    pub size: Epx,
    /// What the box holds along this side, its padding in: its words, its
    /// picture, the boxes in it. Measured at the room it was given, so a
    /// text that wraps counts the lines it has there.
    pub holds: Epx,
    pub why: SizeWhy,
}

/// The rule that gave a box its size along one side.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SizeWhy {
    /// A number written for it: `width=120`, `size=40x40`.
    Written,
    /// Raised to the `min_width=` (`min_height=`) written for it.
    Floor,
    /// Cut to the `max_width=` (`max_height=`) written for it, or to the
    /// room its parent gives, for `max_width=fill`.
    Cap,
    /// As big as what it holds: `hug`, an alignment with no size word, or
    /// no size word along a Row's or a Column's line.
    Hugs,
    /// All of `room`, the room its parent gives it: `fill`, or
    /// (`is_stretched`) no size word and no alignment.
    FillsRoom { room: Epx, is_stretched: bool },
    /// `fill` along its Row's or Column's line: `left` is what the other
    /// boxes and the spacing leave, shared by weight with `sharers` other
    /// boxes that fill.
    FillsLine { left: Epx, sharers: u32 },
    /// A cut label (`clip_text=`) in a Row, narrower than its words
    /// (`words` wide, its padding in): the Row is short, and it is the
    /// box that gives way.
    GivesWay { words: Epx },
    /// Larger than `room`, the room it was given: a box that fills is
    /// never smaller than what it holds, unless the room is a number
    /// written above it.
    Content { room: Epx },
    /// Worked out from its other side by `aspect=`.
    Aspect,
    /// Its parent gives it a place of its own making: a Seat, a Dock, a
    /// Grid's cell, a Tiles' tile, a Flow's line, a List's row.
    ByParent,
}

/// The box that placed a box, and the room it gave.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ParentRoom {
    pub node: NodeId,
    /// The kind it lays its boxes out as: a List with a `layout Row`
    /// block lays them as a Row.
    pub kind: Kind,
    /// Its rectangle less its padding and border: the room its boxes
    /// share.
    pub room: SizeEpx,
    /// Set when it lays its boxes in a line: a Row, a Column, a Toolbar.
    pub line: Option<StackLine>,
}

/// A box's place in the line of a Row, a Column or a Toolbar.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StackLine {
    /// The line runs across (a Row, a Toolbar), else down.
    pub is_across: bool,
    /// The box's place in the line, from 0, and how many boxes it holds.
    pub place: u32,
    pub count: u32,
    /// What the other boxes of the line take along it, the spacing out.
    pub others: Epx,
    pub spacing: Epx,
}

/// How near two sizes are to be the same: layout's numbers come out of
/// sums and splits, and a half epx is less than a pixel shows.
const SAME_EPX: f32 = 0.5;

fn same(a: Epx, b: Epx) -> bool {
    (a.0 - b.0).abs() <= SAME_EPX
}

/// Why box `id` of `page`, laid out in `viewport` with `res` and `text`
/// as a frame lays it out, has the size it has.
///
/// Needed by a tool that answers "why is it this size, here?" for a box
/// picked in a preview.
///
/// WARNING: lays the whole page out once more, in tables of its own: call
/// it for a box picked, not in every frame.
pub fn size_story(page: &Page, res: &Resolved, viewport: RectEpx, text: &dyn TextMeasure, id: NodeId) -> SizeStory {
    let n: usize = page.nodes.len();
    let tables: Tables = Tables { rects: vec![RectEpx::ZERO; n], written: vec![[false; 2]; n], memo: std::iter::repeat_with(Vec::new).take(n).collect(), is_placed: vec![false; n], ..Tables::default() };
    let mut lay: Lay<'_> = Lay::new(page, res, text, tables);
    lay.place_root(viewport);
    let rect: RectEpx = lay.rects[id];
    let parent: Option<NodeId> = placing_parent(&lay, id);
    let room: Option<ParentRoom> = parent.map(|parent| parent_room(&lay, parent, id));
    SizeStory { rect, width: axis_story(&lay, id, parent, Axis::X, rect, viewport), height: axis_story(&lay, id, parent, Axis::Y, rect, viewport), parent: room }
}

/// The box that places `id`: its parent in the placed tree (a seat move
/// counts), a `repeat` or a Grid's row between them skipped.
fn placing_parent(lay: &Lay<'_>, id: NodeId) -> Option<NodeId> {
    let mut parent: NodeId = lay.res.tree.parent(id);
    while parent != NO_NODE && matches!(lay.page.nodes[parent].kind, Kind::Repeat | Kind::GridRow) {
        parent = lay.res.tree.parent(parent);
    }
    (parent != NO_NODE).then_some(parent)
}

/// The room `parent` gave its boxes, and `id`'s place among them when it
/// lays them in a line.
fn parent_room(lay: &Lay<'_>, parent: NodeId, id: NodeId) -> ParentRoom {
    let kind: Kind = lay.laying_kind(parent);
    let inner: RectEpx = lay.inner_of(parent, lay.rects[parent]);
    let is_across: Option<bool> = match kind {
        Kind::Row | Kind::Toolbar | Kind::TitleBar => Some(true),
        Kind::Column | Kind::Choice | Kind::List | Kind::Document => Some(false),
        _ => None,
    };
    let line: Option<StackLine> = is_across.map(|is_across| {
        let along = |rect: RectEpx| if is_across { rect.w } else { rect.h };
        let boxes: Vec<NodeId> = lay.visible_children(parent).collect();
        let place: usize = boxes.iter().position(|c| *c == id).unwrap_or(0);
        let others: Epx = boxes.iter().filter(|c| **c != id).map(|c| along(lay.rects[*c])).fold(Epx::ZERO, |sum, size| sum + size);
        StackLine { is_across, place: place as u32, count: boxes.len() as u32, others, spacing: lay.spacing(parent) }
    });
    ParentRoom { node: parent, kind, room: SizeEpx::new(inner.w.0, inner.h.0), line }
}

/// The words of `id` along `axis`: its size word, its alignment, its
/// floor, its cap and whether the cap is `fill`.
fn words_along(lay: &Lay<'_>, id: NodeId, axis: Axis) -> (Len, Align, Epx, Option<Epx>, bool) {
    let p: &Placement = lay.placement(id);
    if axis == Axis::X { (p.width, p.halign, p.min_width, p.max_width, p.max_width_fill) } else { (p.height, p.valign, p.min_height, p.max_height, p.max_height_fill) }
}

/// Why `id`, placed at `rect` by `parent` (`None`: the root, in
/// `viewport`), has its size along `axis`.
fn axis_story(lay: &Lay<'_>, id: NodeId, parent: Option<NodeId>, axis: Axis, rect: RectEpx, viewport: RectEpx) -> AxisStory {
    let size: Epx = if axis == Axis::X { rect.w } else { rect.h };
    let (len, align, floor, cap, cap_fill) = words_along(lay, id, axis);
    // The room its parent gave it along `axis`, and whether that room is
    // a number written above it (`Lay::written`).
    let (frame, is_frame_written): (RectEpx, [bool; 2]) = match parent {
        None => (viewport, [false; 2]),
        Some(parent) => {
            let inner: RectEpx = lay.inner_of(parent, lay.rects[parent]);
            let written: [bool; 2] = if lay.page.nodes[parent].kind == Kind::Pane { [true; 2] } else { lay.written[parent] };
            (inner, written)
        }
    };
    let holds_at = |room: Option<Epx>| -> Epx {
        let (w, h) = lay.content_min(id, room);
        if axis == Axis::X { w } else { h }
    };
    let story = |holds: Epx, why: SizeWhy| AxisStory { size, holds, why };
    let drives: Option<AspectDrive> = lay.aspect_drive(id).map(|(_, drive)| drive);
    let is_derived: bool = match drives {
        Some(AspectDrive::Fit) => true,
        Some(AspectDrive::Height) => axis == Axis::X,
        Some(AspectDrive::Width) => axis == Axis::Y,
        None => false,
    };
    let kind: Option<Kind> = parent.map(|parent| lay.laying_kind(parent));
    let along_line: bool = match kind {
        Some(Kind::Row | Kind::Toolbar | Kind::TitleBar) => axis == Axis::X,
        Some(Kind::Column | Kind::Choice | Kind::List | Kind::Document) => axis == Axis::Y,
        _ => false,
    };
    // What it holds: across a Row's line at no width (a Row asks how wide
    // each box wants to be), down at the width it got.
    let holds: Epx = if axis == Axis::Y { holds_at(Some(rect.w)) } else if along_line { holds_at(None) } else { holds_at(Some(frame.w)) };
    if is_derived {
        return story(holds, SizeWhy::Aspect);
    }
    let is_placed_whole: bool = match kind {
        Some(Kind::Seat | Kind::Flow | Kind::Tiles | Kind::Grid) => true,
        Some(Kind::Dock) => lay.page.nodes[id].kind != Kind::Rectangle,
        _ => false,
    };
    // A row of a List with `row_height=`: the List gives each its place.
    let row_of: NodeId = lay.res.tree.parent(id);
    let is_windowed_row: bool = row_of != NO_NODE && lay.page.nodes[row_of].kind == Kind::Repeat && lay.res.row_window(row_of).is_some();
    if is_placed_whole || is_windowed_row {
        return story(holds, SizeWhy::ByParent);
    }
    if let Len::Exact(n) = len {
        let why: SizeWhy = if same(size, n) { SizeWhy::Written } else if same(size, floor) { SizeWhy::Floor } else { SizeWhy::ByParent };
        return story(holds, why);
    }
    let room: Epx = if axis == Axis::X { frame.w } else { frame.h };
    let cap: Option<Epx> = if cap_fill { Some(room) } else { cap };
    let is_capped: bool = cap.is_some_and(|cap| same(size, cap) && holds > cap + Epx(SAME_EPX));
    let is_floored: bool = floor > Epx::ZERO && same(size, floor) && floor > holds + Epx(SAME_EPX);
    if along_line {
        return story(holds, line_why(lay, id, parent, axis, size, holds, len, is_capped, is_floored));
    }
    // A free side (`free_axis`): an alignment with no size word hugs.
    let len: Len = if len == Len::Unset && align != Align::AlignUnset { Len::Hug(0.0) } else { len };
    if is_capped {
        return story(holds, SizeWhy::Cap);
    }
    if is_floored {
        return story(holds, SizeWhy::Floor);
    }
    let why: SizeWhy = match len {
        Len::Hug(_) if same(size, holds) => SizeWhy::Hugs,
        Len::Unset | Len::Fill(_) => {
            // What its own margins leave of the room.
            let m: [Option<Epx>; 4] = lay.margins(id);
            let (near, far): (Option<Epx>, Option<Epx>) = if axis == Axis::X { (m[0], m[2]) } else { (m[1], m[3]) };
            let filled: Epx = room - near.unwrap_or(Epx::ZERO) - far.unwrap_or(Epx::ZERO);
            let is_written: bool = if axis == Axis::X { is_frame_written[0] } else { is_frame_written[1] };
            if same(size, filled) || (is_written && size <= filled) {
                SizeWhy::FillsRoom { room: filled, is_stretched: len == Len::Unset }
            } else if size > filled && same(size, holds) {
                SizeWhy::Content { room: filled }
            } else {
                SizeWhy::ByParent
            }
        }
        _ => SizeWhy::ByParent,
    };
    story(holds, why)
}

/// Why `id` has its size along the line of `parent`, a Row's, a
/// Column's or a Toolbar's (`Lay::place_stack`).
#[allow(clippy::too_many_arguments)]
fn line_why(lay: &Lay<'_>, id: NodeId, parent: Option<NodeId>, axis: Axis, size: Epx, holds: Epx, len: Len, is_capped: bool, is_floored: bool) -> SizeWhy {
    if axis == Axis::X && lay.gives_way(id) {
        let words: Epx = lay.size_at(id, None).0;
        if size + Epx(SAME_EPX) < words {
            return SizeWhy::GivesWay { words };
        }
    }
    match len {
        Len::Fill(_) => {
            let Some(parent) = parent else { return SizeWhy::ByParent };
            let along = |rect: RectEpx| if axis == Axis::X { rect.w } else { rect.h };
            let inner: RectEpx = lay.inner_of(parent, lay.rects[parent]);
            let boxes: Vec<NodeId> = lay.visible_children(parent).collect();
            let spacing: Epx = lay.spacing(parent) * boxes.len().saturating_sub(1) as f32;
            let fills = |c: NodeId| matches!(lay.main_len(c, axis), Len::Fill(_)) || (lay.page.nodes[c].kind == Kind::Gap && lay.page.nodes[c].gap_fill);
            let fixed: Epx = boxes.iter().filter(|c| !fills(**c)).map(|c| along(lay.rects[*c])).fold(Epx::ZERO, |sum, size| sum + size);
            let sharers: u32 = boxes.iter().filter(|c| **c != id && fills(**c)).count() as u32;
            let left: Epx = (along(inner) - spacing - fixed).max(Epx::ZERO);
            if is_floored {
                SizeWhy::Floor
            } else if size > left + Epx(SAME_EPX) && same(size, holds) {
                SizeWhy::Content { room: left }
            } else {
                SizeWhy::FillsLine { left, sharers }
            }
        }
        _ if is_capped => SizeWhy::Cap,
        _ if is_floored => SizeWhy::Floor,
        _ if same(size, holds) => SizeWhy::Hugs,
        _ => SizeWhy::ByParent,
    }
}
