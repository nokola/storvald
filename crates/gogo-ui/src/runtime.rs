//! The runtime part of a page: which states hold, the active arrangement
//! and theme variant, scroll positions. `resolve` overlays the active
//! `when` responses onto the base props in the spec's priority order; the
//! layout and draw passes read only the `Resolved` result.

use crate::prop;
use crate::prop::{Bars, PropValue};

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::anim::{Channel, ChannelMove, Easing, Finish, Motion, MotionSettings, OsMotion, PictureClock, Player, SlotLines, Tween, get_pval, lerp_value};
use crate::outlines::MotionEnd;
use crate::blocks::SourceByte;
use crate::document::edit::{DocumentRows, Editing};
use crate::document::{SelectAsk, Selection};
use crate::drop_down::PickOne;
use crate::draw::{Draw, DrawCache, DrawStats};
use crate::layout::{LayoutCache, LayoutStats, RectEpx, ShownRich, TextMeasure};
use crate::locale::{KeyName, Locale};
use crate::new_numbers::NewNumbers;
use crate::font_style::{FontKey, FontWeight, StyledFiles};
use crate::page::*;
use crate::reload::{ShapeChange, Why, first_changed_node};
use crate::repeat::RepeatName;
use crate::row_window::{NONE, RowWindow, WindowItem, WindowRow, WindowView};
use crate::scroll_bar::{BarLook, ScrollBars};
use crate::rich::{FormatId, LinkId, NO_RICH, RichStr, RichText, Tap, TextFormat};
use crate::tree::{Children, PlacedTree, TextPlaced};
use crate::units::*;
pub use gogo_edit::EditError;
use gogo_edit::TextEdit;

/// What the last resolve tells the retained layout, the retained draw
/// list and a host's copy of the look (B36-DES stage 3;
/// `Runtime::resolve_changes`): which nodes it may have changed since
/// the resolve before.
///
/// Needed so a frame that changes one box costs the same on a page of
/// 100 nodes and on one of 3000, hidden or shown: the three compare
/// the look with the copy they kept (`layout::LookCopy`) at the nodes
/// named here and at no other. Comparing every node cost about 60 ns
/// a node and frame.
///
/// The lists name where to LOOK, not what changed: a node named here
/// may show the same as before, and the compare finds that. A node not
/// named shows what it showed after the resolve before. The lists are
/// not filled when `full` is set.
#[derive(Clone, Debug, Default)]
pub struct ResolveChanges {
    /// Counts the resolves, from a start no other Runtime of the process
    /// counts from (`first_serial`). A cache that last compared at
    /// serial k may patch at k (nothing resolved since) or k + 1;
    /// anything else is a resolve it never compared against, or another
    /// Runtime's, so it takes the full road.
    pub serial: u64,
    /// This resolve rebuilt the whole look (`full_rebuild_needed`).
    pub full: bool,
    /// Nodes whose text was rewritten IN PLACE since the resolve before
    /// (`set_text` on a slot the node owns): the look shows the same
    /// string id before and after, so only this list says the words
    /// changed.
    pub rewritten: Vec<NodeId>,
    /// Nodes whose placement, words, motion or anim ownership this
    /// resolve may have changed: the ones that ran their `when` ladder,
    /// and the ones a code write, a tween or an anim stood on in this
    /// resolve or in the one before. Sorted, each once.
    pub moved: Vec<NodeId>,
    /// Nodes whose motion `Runtime::compose_motion` changed after this
    /// resolve.
    pub restamped: Vec<NodeId>,
    /// Nodes whose state bits (`Resolved::states`) differ from the
    /// resolve before.
    pub flipped: Vec<NodeId>,
    /// Nodes whose scroll offset (`Resolved::scroll`) differs from the
    /// resolve before.
    pub scrolled: Vec<NodeId>,
    /// This resolve rewrote a node's `when` entries in the override
    /// list: the entries after them, and their spans, may sit elsewhere.
    pub has_rewritten_ladder: bool,
    /// A node sits under another placed parent than after the resolve
    /// before (`Resolved::seat`).
    pub has_moved_seat: bool,
    /// A repeat shows other rows than after the resolve before
    /// (`Resolved::repeat_rows`).
    pub has_changed_rows: bool,
    /// The paint-order bumps differ from the resolve before
    /// (`Resolved::raised`).
    pub has_changed_raise: bool,
    /// This resolve built the placed tree again (`Resolved::tree`).
    pub has_rebuilt_tree: bool,
}

/// The serial a new Runtime's resolves count from: a block of 2^32
/// serials no other Runtime of the process uses.
///
/// Needed because a host's copy of the look (`KeptFrame`) follows a
/// look by the serial alone: a copy last brought up to date from one
/// Runtime must never read another Runtime's next resolve as the one
/// after its own.
fn first_serial() -> u64 {
    static NEXT_BLOCK: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT_BLOCK.fetch_add(1, std::sync::atomic::Ordering::Relaxed) << 32
}

pub const HELD: u16 = 1;

/// How far a `tap_pulse` turnstile swings (degrees about the left edge).
/// 25°: cos = 0.906, about the shipped scale pulse's 0.9 in lost width, so
/// the feedback reads as the same weight of motion.
pub const TAP_PULSE_ANGLE_DEG: f32 = 25.0;
/// The swing out — the shipped `Fx.TapPulse` first track (0.05 s, quad out).
pub const TAP_PULSE_OUT_SEC: f32 = 0.05;
/// The swing back — the shipped second track (0.12 s, back out 0.5).
pub const TAP_PULSE_BACK_SEC: f32 = 0.12;

/// How long a `press_tilt` box takes to lie flat again once let go.
pub const PRESS_TILT_BACK_SEC: f32 = 0.18;

/// One `press_tilt` box that is pressed, or on its way back to flat.
#[derive(Clone, Copy, Debug)]
struct Tilt {
    node: NodeId,
    /// As `Motion::rotate_x` and `Motion::rotate_y`, while pressed.
    rotate_x: f32,
    rotate_y: f32,
    /// As both of `Motion::scale`, while pressed.
    scale: f32,
    /// Seconds since the press ended. `None`: still pressed.
    let_go_for_sec: Option<f32>,
}

impl Tilt {
    /// How much of the lean is left: 1 while pressed, 0 once flat. It
    /// lies back fast and settles (`bezier(0.16, 1, 0.3, 1)`).
    fn left(&self) -> f32 {
        const BACK: Easing = Easing { curve: crate::anim::Curve::Bezier, mode: crate::anim::Mode::Out, params: [Some(0.16), Some(1.0), Some(0.3), Some(1.0)] };
        self.let_go_for_sec.map_or(1.0, |sec| 1.0 - BACK.apply((sec / PRESS_TILT_BACK_SEC).min(1.0)))
    }

    /// What the box's motion takes now: `rotate.x`, `rotate.y`, and its
    /// scale on both sides.
    fn lanes(&self) -> [(Channel, f32); 4] {
        let left: f32 = self.left();
        let scale: f32 = 1.0 + (self.scale - 1.0) * left;
        [(Channel::RotateX, self.rotate_x * left), (Channel::RotateY, self.rotate_y * left), (Channel::ScaleX, scale), (Channel::ScaleY, scale)]
    }
}

/// One `tap_pulse` swing in flight on a node.
#[derive(Clone, Copy, Debug)]
struct Pulse {
    node: NodeId,
    elapsed: f32,
}

impl Pulse {
    /// The swing angle at `elapsed`: out on quad-out, back on back-out
    /// (amplitude 0.5 — the shipped `new BackEase(0.5)`; its small
    /// overshoot past flat reads as a hair of swing the other way, the
    /// door settling).
    fn angle(&self) -> f32 {
        if self.elapsed < TAP_PULSE_OUT_SEC {
            let t: f32 = self.elapsed / TAP_PULSE_OUT_SEC;
            let e = Easing { curve: crate::anim::Curve::Quad, mode: crate::anim::Mode::Out, params: [None; 4] };
            TAP_PULSE_ANGLE_DEG * e.apply(t)
        } else {
            let t: f32 = ((self.elapsed - TAP_PULSE_OUT_SEC) / TAP_PULSE_BACK_SEC).clamp(0.0, 1.0);
            let e = Easing { curve: crate::anim::Curve::Back, mode: crate::anim::Mode::Out, params: [Some(0.5), None, None, None] };
            TAP_PULSE_ANGLE_DEG * (1.0 - e.apply(t))
        }
    }
}
pub const HOVERED: u16 = 2;
pub const FOCUSED: u16 = 4;
pub const FOCUS_WITHIN: u16 = 8;
pub const SELECTED: u16 = 16;
pub const DISABLED: u16 = 32;
/// A Tree's row that is open (`when opened`).
pub const OPENED: u16 = 64;
/// A Tree's row under a row that is not open: it takes no room
/// (`State::Folded`). Its Tree writes it; no file and no code does.
pub const FOLDED: u16 = 128;
/// A Tree's row that does not open (`leaf=true`, `when leaf`).
pub const LEAF: u16 = 256;
/// The `Menu` written in the node is open for it (`when menu_opened`).
pub const MENU_OPENED: u16 = 512;
/// State of an `AdBanner` box while an ad is loaded in it: the word a
/// `when ad_loaded` line in the box's block names
/// (`Runtime::set_ad_loaded`).
pub const AD_LOADED: &str = "ad_loaded";
/// State of a `WindowButton` while its window is as large as its screen:
/// the word a `when maximized` line in the button's block names
/// (`Runtime::set_window_maximized`).
pub const MAXIMIZED: &str = "maximized";

/// `base` — no arrangement active.
pub use crate::page::{ArrangementId, BASE};

/// A page build's typed arrangement handle (`enum Arrangement` in the
/// generated module) — `Runtime::go`/`toggle` take one, so a misspelled
/// arrangement is a rustc error (GPAR27, the E7 typed-handles design;
/// `Key`/`KeyName` is the translation-key half).
pub trait ArrangementName: Copy {
    fn id(self) -> ArrangementId;

    /// The arrangement with that id; `Base` for `BASE` and for an id the
    /// page does not declare.
    fn from_id(id: ArrangementId) -> Self;
}

/// A typed arrangement of one widget (`enum <Widget>Arrangement` of the
/// build): `Runtime::go_in` takes one.
///
/// Needed apart from `ArrangementName` so a widget's arrangement cannot
/// be handed to `Runtime::go`, which sets the page's: that is a rustc
/// error.
pub trait WidgetArrangementName: Copy {
    /// The arrangement's place among the ones the widget declares
    /// (`BASE` for `Base`).
    fn id(self) -> ArrangementId;

    /// The arrangement at that place; `Base` for `BASE` and for a place
    /// the widget does not declare.
    fn from_id(id: ArrangementId) -> Self;
}

/// The names of one instance of a widget that declares arrangements
/// (`<Widget>Names` of the build).
///
/// Needed so `Runtime::go_in(&NAMES.restore_switch, …)` takes the
/// arrangements of that widget and no other widget's.
pub trait HasArrangements {
    /// The widget's `enum <Widget>Arrangement`.
    type Arrangement: WidgetArrangementName;

    /// The instance's root node.
    fn root(&self) -> NodeId;
}

/// A typed anim of one widget (`enum <Widget>Anim` of the build):
/// `Runtime::play_in` takes one.
///
/// Needed apart from `AnimName` because a widget's anim is not one anim:
/// each instance has its own copy, so the name alone says which anim of
/// the widget and the instance says which copy.
pub trait WidgetAnimName: Copy {
    /// The anim's place among the ones the widget declares.
    fn place(self) -> u32;
}

/// The names of one instance of a widget that declares anims
/// (`<Widget>Names` of the build).
///
/// Needed so `Runtime::play_in(page, &NAMES.restore_switch, …)` takes the
/// anims of that widget and no other widget's.
pub trait HasAnims {
    /// The widget's `enum <Widget>Anim`.
    type Anim: WidgetAnimName;

    /// The instance's root node.
    fn root(&self) -> NodeId;
}

/// The arrangement one widget instance is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct WidgetPose {
    /// The instance's root.
    root: NodeId,
    /// The arrangement in force, as a `State::WidgetArrangement` holds
    /// it (a place in `Page::widget_arrangement_names`), or `BASE`.
    arrangement: ArrangementId,
    /// `WidgetArrangements::first` and `count` of the instance: the
    /// places the widget's own arrangements have.
    first: u32,
    count: u32,
}

/// A page build's typed theme-value handle (`enum Theme` in the generated
/// module, one variant per `$name = value` the page sees) — code reads
/// the file's colors through `Runtime::theme_color`, so a renamed theme
/// value is a rustc error instead of a node's color read on the side.
pub trait ThemeName: Copy {
    fn id(self) -> StrId;
}

/// A page build's typed name of a style that gives text a format (`enum
/// TextStyle` in the generated module), for `Runtime::style_format`: a
/// renamed style is a rustc error.
pub trait TextStyleName: Copy {
    fn id(self) -> StrId;
}

/// How much wider or taller than the other of the two a box that flies
/// may get, for each of its sides to be scaled by itself
/// (`flight_between`).
const FLY_STRETCH_MOST: f32 = 1.6;

/// Of a flight, how far along its way the box that comes is still
/// clear, and how far along it is solid.
const FLY_IN_FADE: (f32, f32) = (0.18, 0.45);

/// Of a flight, how far along its way the box that leaves is still
/// solid, and how far along it is gone.
const FLY_OUT_FADE: (f32, f32) = (0.22, 0.5);

/// What takes a node laid out at `node`, which scales about its `pivot`
/// (shares of that box), so that `own`, its animation box
/// (`draw::animation_box`), lies on the box `other`: how far it moves,
/// x then y, and how much it scales, across then down. The two centers
/// are one.
///
/// Where the two shapes are close (`FLY_STRETCH_MOST`), each side is
/// scaled by itself and `own` lies exactly on `other`: a photo lands
/// on a photo of a slightly other shape with no edge left over.
/// Further apart, and for `is_shape_kept` (a text, whose letters must
/// not be squeezed), one scale: as large as fits inside `other`.
///
/// Returns `None` for a box of no size.
fn flight_between(node: RectEpx, pivot: (f32, f32), own: RectEpx, other: RectEpx, is_shape_kept: bool) -> Option<(f32, f32, f32, f32)> {
    if own.w <= Epx::ZERO || own.h <= Epx::ZERO || other.w <= Epx::ZERO || other.h <= Epx::ZERO {
        return None;
    }
    let (across, down): (f32, f32) = (other.w.0 / own.w.0, other.h.0 / own.h.0);
    let is_close: bool = across.max(down) <= across.min(down) * FLY_STRETCH_MOST;
    let (scale_x, scale_y): (f32, f32) = if is_close && !is_shape_kept { (across, down) } else { (across.min(down), across.min(down)) };
    // A scale about the pivot moves the center, unless the pivot is the
    // center: the move makes up for it.
    let (pivot_x, pivot_y): (f32, f32) = (node.x.0 + node.w.0 * pivot.0, node.y.0 + node.h.0 * pivot.1);
    let (center_x, center_y): (f32, f32) = (own.x.0 + own.w.0 / 2.0, own.y.0 + own.h.0 / 2.0);
    let (to_x, to_y): (f32, f32) = (other.x.0 + other.w.0 / 2.0, other.y.0 + other.h.0 / 2.0);
    Some((to_x - pivot_x - scale_x * (center_x - pivot_x), to_y - pivot_y - scale_y * (center_y - pivot_y), scale_x, scale_y))
}

/// The shares of a play's time at which `easing` has come `fade.0` and
/// `fade.1` of its way: a flight's fade is written by how far the box
/// has flown, and a move is timed by the clock (`ChannelMove::span`).
fn fade_span(easing: Easing, fade: (f32, f32)) -> (f32, f32) {
    const STEPS: u32 = 64;
    let reached = |share: f32| -> f32 { (0..=STEPS).map(|step| step as f32 / STEPS as f32).find(|t| easing.apply(*t) >= share).unwrap_or(1.0) };
    (reached(fade.0), reached(fade.1))
}

/// True for a node that flies as its text (`draw::animation_box`): a
/// Label, and a Button with a text and no body. Its letters keep their
/// shape.
fn flies_as_text(page: &Page, resolved: &Resolved, node: NodeId) -> bool {
    match page.nodes[node].kind {
        Kind::Label => true,
        Kind::Button | Kind::WindowButton => !page.has_body(node) && matches!(resolved.prop_as_written(page, node, PropKey::Text), Some(Value::VText { .. } | Value::VRich(_))),
        _ => false,
    }
}

/// What ends a slot of a `page_transition`: `PageSlot::BackExit` puts
/// back what it moved, as host takes page off screen in that frame.
/// Each other slot leaves page as its last step has it.
///
/// `stays_for_flight`: page holds a shared item that still flies to
/// the page that comes back, so page stays on screen after the slot.
/// Then it is left as the slot's last step has it too: put back, its
/// items would show again under the item that flies.
/// A slot's `each page_strip` while it plays, and after an exit slot's
/// end until the page's slots rest: the page is shown as a picture of
/// itself, cut into strips that the slot's steps move.
///
/// Needed apart from the players of the page's nodes because a strip
/// is no node: its motion is kept here, by the strip's place.
struct StripPlay {
    slot: PageSlot,
    /// Plays the slot's steps on the strips. Strip `at` stands at
    /// `at + 1` of the two lists below, as a node would.
    player: Player,
    /// What the player wrote for each strip. The first is not used.
    layer: Vec<Motion>,
    /// The page's box, then each strip's.
    rects: Vec<RectEpx>,
    /// The picture of the page host made, and its size in pixels. None
    /// until host hands one: the page is drawn as it is till then.
    picture: Option<(ImageKey, WholeSizePx)>,
    /// The slot's last step is over.
    has_ended: bool,
}

fn page_slot_finish(slot: PageSlot, stays_for_flight: bool) -> Finish {
    if slot == PageSlot::BackExit && !stays_for_flight { Finish::PutBack } else { Finish::Nothing }
}

/// Puts `items` in the order `order` says, by where each one's box is in
/// `rects`. `pressed_at`: where the person pressed, for
/// `ItemOrder::FromTap`. `seed` differs from play to play, for
/// `ItemOrder::Random`.
fn order_page_items(items: &mut [(NodeId, f32)], rects: &[RectEpx], order: crate::page::ItemsOrder, pressed_at: Option<PointEpx>, seed: u32) {
    // Each item's place in the file, in its number until the caller
    // writes the item's start there: two items at one place stay in the
    // file's order, and the sort needs no list of its own.
    for (place, item) in items.iter_mut().enumerate() {
        item.1 = place as f32;
    }
    let top_left = |node: NodeId| -> (f32, f32) { (rects[node.index()].x.0, rects[node.index()].y.0) };
    type Item = (NodeId, f32);
    match (order.by, pressed_at) {
        (ItemOrder::File, _) => {}
        (ItemOrder::TopDown, _) | (ItemOrder::FromTap, None) => items.sort_unstable_by(|a: &Item, b: &Item| {
            let ((ax, ay), (bx, by)) = (top_left(a.0), top_left(b.0));
            ay.total_cmp(&by).then(ax.total_cmp(&bx)).then(a.1.total_cmp(&b.1))
        }),
        (ItemOrder::BottomUp, _) => items.sort_unstable_by(|a: &Item, b: &Item| {
            let ((ax, ay), (bx, by)) = (top_left(a.0), top_left(b.0));
            by.total_cmp(&ay).then(ax.total_cmp(&bx)).then(a.1.total_cmp(&b.1))
        }),
        (ItemOrder::LeftRight, _) => items.sort_unstable_by(|a: &Item, b: &Item| {
            let ((ax, ay), (bx, by)) = (top_left(a.0), top_left(b.0));
            ax.total_cmp(&bx).then(ay.total_cmp(&by)).then(a.1.total_cmp(&b.1))
        }),
        (ItemOrder::RightLeft, _) => items.sort_unstable_by(|a: &Item, b: &Item| {
            let ((ax, ay), (bx, by)) = (top_left(a.0), top_left(b.0));
            bx.total_cmp(&ax).then(ay.total_cmp(&by)).then(a.1.total_cmp(&b.1))
        }),
        (ItemOrder::Diagonal, _) => items.sort_unstable_by(|a: &Item, b: &Item| {
            let ((ax, ay), (bx, by)) = (top_left(a.0), top_left(b.0));
            (ax + ay).total_cmp(&(bx + by)).then(a.1.total_cmp(&b.1))
        }),
        (ItemOrder::FromTap, Some(pressed_at)) => {
            let far = |node: NodeId| -> f32 {
                let at: PointEpx = rects[node.index()].center();
                (at.x.0 - pressed_at.x.0).hypot(at.y.0 - pressed_at.y.0)
            };
            items.sort_unstable_by(|a: &Item, b: &Item| far(a.0).total_cmp(&far(b.0)).then(a.1.total_cmp(&b.1)));
        }
        (ItemOrder::Random, _) => {
            // Xorshift: any order will do, as long as it is another one
            // each play.
            let mut state: u32 = seed.wrapping_mul(0x9E37_79B9) | 1;
            for last in (1..items.len()).rev() {
                state ^= state << 13;
                state ^= state >> 17;
                state ^= state << 5;
                items.swap(last, state as usize % (last + 1));
            }
        }
    }
    if order.is_reversed {
        items.reverse();
    }
}

/// A build's typed handle of a `page_transition` block: `enum
/// PageTransition` in the generated module of the file that writes the
/// block, one variant per block. `Runtime::set_page_transition` takes
/// one, so a misspelled name does not build, and the same value names
/// the block on every page whose file uses that file. One of gogo's own
/// is an `OwnPageTransition`, which names it on every page.
pub trait PageTransitionName: Copy {
    /// The block's name, as its file writes it.
    fn name(self) -> &'static str;
}

/// The block's name itself, for a page compiled while the program runs:
/// no build wrote an enum for it.
impl PageTransitionName for &'static str {
    fn name(self) -> &'static str {
        self
    }
}

/// A page build's typed anim handle (`enum Anim` in the generated module,
/// one variant per `anim` the file declares) — `Runtime::play` / `stop` /
/// `is_playing` take one, so a misspelled anim is a rustc error and no
/// code-behind interns an anim name per frame. The `*_id` forms take the
/// anim's `StrId` for a runtime-compiled page (tests, hot reload).
pub trait AnimName: Copy {
    fn id(self) -> StrId;
}

/// Built page's `Handler` enum: one variant per handler name in page's
/// file, and one per instance of a widget with code that reports,
/// carrying its report.
///
/// Needed so code that runs any page (an engine) turns event's handler
/// name into that page's own enum, and page code matches on variants:
/// handler gone from file does not compile, new one with no arm stops
/// build.
pub trait HandlerName: Clone {
    /// True when the page's file places a widget with code (a `code`
    /// line): its events go to that code first, through the page's
    /// generated `Widgets`.
    ///
    /// Needed so an engine can stop a page that forgot to hand over its
    /// `Widgets`: its widgets would look right and do nothing.
    const HAS_WIDGET_CODE: bool = false;

    /// The handler names whose variant carries a value taken from the
    /// event (`Handler::OpacityChanged(f64)`): `from_name` makes none of
    /// them, `from_event` does.
    ///
    /// Needed so an engine that keeps the variants by name knows which
    /// ones to make at each event.
    const TAKES_VALUE: &'static [&'static str] = &[];

    /// Variant for handler name as file writes it, for a variant that
    /// carries no value. `None`: file has no such name, or its variant
    /// carries a value.
    fn from_name(name: &str) -> Option<Self>;

    /// Variant for handler name as file writes it, with the value `kind`
    /// carries when the variant takes one. `None`: file has no such name,
    /// or the event carries no value of the variant's type.
    fn from_event(name: &str, kind: &crate::input::EventKind) -> Option<Self> {
        let _ = kind;
        Self::from_name(name)
    }

    /// The handler names written on nodes in a repeat's row: their
    /// variant carries the row first (`Handler::CellPicked(usize)`), so
    /// `from_name` and `from_event` make none of them, `from_row_event`
    /// does.
    ///
    /// Needed so an engine that keeps the variants by name knows which
    /// ones to make at each event, with the row the event's node is in
    /// (`Runtime::row_of`).
    const TAKES_ROW: &'static [&'static str] = &[];

    /// Variant for a handler name written in a repeat's row, with `row`
    /// first and the value `kind` carries when the variant takes one.
    /// `None`: no such name in a row, or the event carries no value of the
    /// variant's type.
    fn from_row_event(name: &str, kind: &crate::input::EventKind, row: usize) -> Option<Self> {
        let _ = (name, kind, row);
        None
    }

    /// The handler names of a `Tree` (`on:change=`, `on:open=`,
    /// `on:activate=`) and of every `on:` line inside a `TreeItem`: their
    /// variant carries the row's key first
    /// (`Handler::FilePressed(ItemKey)`), so `from_name`, `from_event`
    /// and `from_row_event` make none of them, `from_key_event` does.
    ///
    /// Needed so an engine that keeps the variants by name knows which
    /// ones to make at each event, with the key of the row the event's
    /// node is in (`Runtime::item_key`).
    const TAKES_KEY: &'static [&'static str] = &[];

    /// Variant for a handler name of a `Tree` or written inside a
    /// `TreeItem`, with the row's key first and the value `kind` carries
    /// when the variant takes one.
    ///
    /// Returns `None` for no such name, and for an event that carries no
    /// value of the variant's type.
    fn from_key_event(name: &str, kind: &crate::input::EventKind, key: ItemKey) -> Option<Self> {
        let _ = (name, kind, key);
        None
    }

    /// The handler names written in a Document's `template`: their variant
    /// carries the block of code or the item it is about first
    /// (`Handler::CopyCode(CodeBlock)`, `Handler::TryAgain(BulletItem)`), so
    /// `from_name` and `from_event` make none of them, `from_text_event` does.
    ///
    /// Needed so an engine that keeps the variants by name knows which
    /// ones to make at each event, with what the event's node is about
    /// (`Runtime::text_place_of`).
    const TAKES_TEXT_PLACE: &'static [&'static str] = &[];

    /// Variant for a handler name written in a Document's `template`, with the
    /// block of code or the item first and the value `kind` carries when the
    /// variant takes one.
    ///
    /// Returns `None` for no such name, and for an event that carries no
    /// value of the variant's type.
    fn from_text_event(name: &str, kind: &crate::input::EventKind, place: crate::text_template::TextPlace) -> Option<Self> {
        let _ = (name, kind, place);
        None
    }

    /// The handler names of a `Tabs` (`on:change=`, `on:close=`) and of
    /// every `on:` line inside a `Tab`: their variant carries the tab
    /// first (`Handler::TabClosed(Tab)`), so `from_name`, `from_event`
    /// and `from_row_event` make none of them, `from_tab_event` does.
    ///
    /// Needed so an engine that keeps the variants by name knows which
    /// ones to make at each event, with the tab the event's node is in
    /// (`Runtime::tab_of`).
    const TAKES_TAB: &'static [&'static str] = &[];

    /// Variant for a handler name of a `Tabs` or written inside a `Tab`,
    /// with the tab first and the value `kind` carries when the variant
    /// takes one. `tab_place` and `tab_key`: the tab's place among its
    /// `Tabs`' `Tab` lines and its row's key (`Runtime::tab_of`).
    ///
    /// Returns `None` for no such name, and for an event that carries no
    /// value of the variant's type.
    fn from_tab_event(name: &str, kind: &crate::input::EventKind, tab_place: u16, tab_key: Option<ItemKey>) -> Option<Self> {
        let _ = (name, kind, tab_place, tab_key);
        None
    }

    /// True when the page's file wires a signal of a child page to a
    /// handler (`ChildPage welcome page="welcome.gogo",
    /// on:start_pressed=StartPressed`).
    ///
    /// Needed so an engine keeps room for those signals only for a page
    /// that hears some.
    const HEARS_CHILD_PAGES: bool = false;

    /// Variant the page's file wires `signal` to, for the child page in
    /// box `node`. `signal`: a value of that child page's `Signal` enum.
    /// `None`: the box's line wires no handler to it, or `signal` is of
    /// another page's enum.
    fn from_child_page_signal(node: NodeId, signal: &dyn std::any::Any) -> Option<Self> {
        let _ = (node, signal);
        None
    }

    /// True when the page's file wires a signal of the backdrop page to
    /// a handler (`backdrop page="board_page.gogo", on:tapped=BoardTapped`).
    ///
    /// Needed so an engine keeps room for those signals only for a page
    /// that hears some.
    const HEARS_BACKDROP: bool = false;

    /// Variant the page's `backdrop` line wires `signal` to. `signal`: a
    /// value of the backdrop page's `Signal` enum. `None`: the line wires
    /// no handler to it, or `signal` is of another page's enum (the
    /// program's backdrop page is not a page of the file `page=` names).
    fn from_backdrop_signal(signal: &dyn std::any::Any) -> Option<Self> {
        let _ = signal;
        None
    }
}

/// One field value a repeat item carries — the leaf types the shipped
/// addon binds (gogo_repeat.gd: String, number, bool, Color; structures
/// don't bind whole).
#[derive(Clone, Debug, PartialEq)]
pub enum ItemValue {
    Str(String),
    Int(i64),
    Num(f32),
    /// A length, for a field a length property reads
    /// (`width=$item.w`): `PropKey::is_length`.
    ///
    /// Needed as its own kind so a row's width is written in epx, as
    /// code writes any length: a plain number there is refused.
    Len(Epx),
    Bool(bool),
    Color(Color_Straight_Srgb_4xU8_RGBA),
    /// The font of a row's text (`font=$item.<field>`): a key a text
    /// engine handed out, or `None` for the font the row's file says.
    ///
    /// Needed as its own kind because a font given as text draws in
    /// the engine's first font when no face is under it, with no
    /// error: `font=` takes this kind alone.
    Font(Option<FontKey>),
    /// The picture of a row's Image (`source=$item.<field>`): a key of the
    /// program's picture table, as its typed names give them
    /// (`assets::icons::FOLDER`), or `NO_IMAGE` for none.
    ///
    /// Needed as its own kind because a picture named by text would be
    /// looked up while the program runs, and a misspelled one would show
    /// an empty place: a key is checked when the program builds.
    Picture(ImageKey),
}

/// One row of a keyed repeat's data: a record (field → value), or a
/// plain value where `by $item` makes the item its own key.
#[derive(Clone, Debug, PartialEq)]
pub enum Item {
    Value(ItemValue),
    Record(Vec<(String, ItemValue)>),
}

/// A row's identity across `set_items` calls — a string or a whole
/// number, never a float (float equality is no identity; the shipped
/// path refuses float keys too).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ItemKey {
    Str(String),
    Int(i64),
}

/// Where a List or a Tree is scrolled to, as a place among its items: the
/// first row in view (`Runtime::row_at_top`).
#[derive(Clone, Debug, PartialEq)]
pub struct RowAtTop {
    /// The row's key.
    pub key: ItemKey,
    /// How much of the row is over the list's top edge. Below 0: how far
    /// under that edge it starts (the list's padding).
    pub hidden: Epx,
}

impl From<i64> for ItemKey {
    fn from(key: i64) -> ItemKey {
        ItemKey::Int(key)
    }
}

impl From<&str> for ItemKey {
    fn from(key: &str) -> ItemKey {
        ItemKey::Str(key.to_string())
    }
}

impl From<String> for ItemKey {
    fn from(key: String) -> ItemKey {
        ItemKey::Str(key)
    }
}

/// One repeat's live rows: slots cloned from the template (slot index
/// = stable identity; a slot's nodes are named `<repeat>/<index>/…`),
/// the display order, and — keyed form — each slot's key with a frozen
/// copy of its data (same key + same data next time = the slot is kept
/// untouched, the shipped `_data_equal` diff). Freed slots are REUSED,
/// never abandoned, so memory and per-frame cost stay at the high-water
/// row count (`capacity=`, user design 2026-08-31).
#[derive(Clone, Debug)]
struct Pool {
    repeat: NodeId,
    /// Every slot ever cloned, in slot order.
    slots: Vec<NodeId>,
    /// Slot indices shown right now, in display order.
    live: Vec<u32>,
    /// Per slot: the keyed row it holds (`None` = counted form, or free).
    keyed: Vec<Option<(ItemKey, Item)>>,
    /// The next `live` is built here and swapped in — the buffer keeps
    /// its capacity, so a steady `set_items` allocates nothing.
    scratch: Vec<u32>,
    /// Per slot, during one `set_items`: an item of the call took it.
    /// Kept here for its capacity, like `scratch`.
    taken: Vec<bool>,
    /// During one `set_items`: first each item, its index in the low half
    /// and where its key field sits in its record in the high half
    /// (`NO_FIELD`: nowhere), sorted by key to find two items with one
    /// key; then, when the items came in another order than the rows
    /// shown, the slots that hold a key, sorted by that key. Kept here for
    /// its capacity, like `scratch`.
    by_key: Vec<u64>,
    /// The repeat's `empty { }` children (found once — the per-call scan
    /// would allocate).
    empties: Vec<NodeId>,
    /// A List with `row_height=`: its items, and which row shows which
    /// (`RepeatInfo::is_windowed`). `keyed` then holds what each row was
    /// last written with. `None` for any other repeat: a row an item.
    window: Option<Box<RowWindow>>,
}

/// The rows of one repeat on their way to the page that takes this one's
/// place (`Runtime::carried_by`).
#[derive(Clone, Copy)]
struct CarriedPool<'a> {
    from: &'a Pool,
    /// The place of the same repeat's pool in the new runtime.
    to: usize,
    /// The repeat on the page before, and on the new one.
    was: RepeatInfo,
    is: RepeatInfo,
}

/// One row of a List as the keyboard walks them: a row that is made, or
/// an item of a List that makes rows only for the items in view.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum RowAt {
    Made(NodeId),
    Item { pool: u32, item: u32 },
}

/// The value `item` has in its field `field`, or the plain value itself
/// for no field.
fn field_of<'a>(page: &Page, item: &'a Item, field: StrId) -> Option<&'a ItemValue> {
    match item {
        Item::Record(r) if field != NO_STR => {
            let name: &str = page.str(field);
            r.iter().find(|(k, _)| *k == name).map(|(_, v)| v)
        }
        Item::Record(_) => None,
        Item::Value(v) => (field == NO_STR).then_some(v),
    }
}

/// Which of the bodies of `info`'s rows shows `item`: its place among the
/// repeat's `types`, 0 for rows with one body.
///
/// Returns why not, for an item with no type or with one no template is
/// for.
fn type_of_item(page: &Page, info: &RepeatInfo, item: &Item) -> Result<u32, String> {
    let (first, count): (u32, u32) = info.types;
    if count == 0 || info.type_by == NO_STR {
        return Ok(0);
    }
    let types: &[crate::page::RowTypeInfo] = &page.row_types[first as usize..(first + count) as usize];
    let word: &str = match field_of(page, item, info.type_by) {
        Some(ItemValue::Str(word)) => word,
        Some(_) => return Err(format!("field `{}` is no text where `type=` takes the name of a type", page.str(info.type_by))),
        None => return Err(format!("no field `{}`", page.str(info.type_by))),
    };
    let found: Option<usize> = types.iter().position(|of| of.name != NO_STR && page.str(of.name) == word).or_else(|| types.iter().position(|of| of.name == NO_STR));
    found.map(|at| at as u32).ok_or_else(|| {
        let names: Vec<String> = types.iter().map(|of| format!("`{}`", page.str(of.name))).collect();
        format!("its type is `{word}`, and no template is for it ({}) — write one with `for_type={word}`, or one with no `for_type=` for every other type", names.join(", "))
    })
}

/// The fields a windowed List reads of each item to lay out rows it has
/// not made: the ones the row's line gives `level=`, `leaf=` and
/// `disabled=`, or what the line writes for every row.
struct RowFacts {
    level: (Option<StrId>, u16),
    leaf: (Option<StrId>, bool),
    disabled: (Option<StrId>, bool),
}

/// How tall a row of the type `of_type` is, in a List with `row_height=`:
/// what the type's template says, else the List's.
fn row_height_of(page: &Page, info: &RepeatInfo, of_type: u32) -> Epx {
    let types: &[crate::page::RowTypeInfo] = &page.row_types[info.types.0 as usize..(info.types.0 + info.types.1) as usize];
    types.get(of_type as usize).map(|of| of.height).filter(|height| *height > Epx::ZERO).unwrap_or(info.row_height)
}

impl RowFacts {
    fn of(page: &Page, info: &RepeatInfo) -> RowFacts {
        let root: &Node = &page.nodes[info.template];
        let field = |key: PropKey| -> Option<StrId> {
            let (first, count): (u32, u32) = info.sites;
            page.bind_sites[first as usize..(first + count) as usize].iter().find(|site| site.node_off == 0 && page.props[(root.props.0 + site.prop_off) as usize].key == key).map(|site| site.field)
        };
        RowFacts {
            level: (field(PropKey::Level), level_of(page.prop(info.template, PropKey::Level))),
            leaf: (field(PropKey::LeafProp), root.initial_states & LEAF != 0),
            disabled: (field(PropKey::Disabled), root.initial_states & DISABLED != 0),
        }
    }

    /// The level and the state bits `item`'s row has from its line.
    fn read(&self, page: &Page, item: &Item) -> (u16, u16) {
        let is_on = |(field, of_line): (Option<StrId>, bool)| -> bool {
            match field {
                Some(field) => matches!(field_of(page, item, field), Some(ItemValue::Bool(true))),
                None => of_line,
            }
        };
        let level: u16 = match self.level.0.and_then(|field| field_of(page, item, field)) {
            Some(ItemValue::Int(v)) => (*v).clamp(0, i64::from(u16::MAX)) as u16,
            Some(ItemValue::Num(v)) => v.max(0.0).round() as u16,
            Some(_) => 0,
            None => self.level.1,
        };
        (level, if is_on(self.leaf) { LEAF } else { 0 } | if is_on(self.disabled) { DISABLED } else { 0 })
    }
}

impl Pool {
    /// Whether `node` is the root of a row of this repeat that shows no item.
    fn is_spare_row(&self, node: NodeId) -> bool {
        // The rows' roots rise: each is copied onto the end of the arena.
        let Ok(at) = self.slots.binary_search(&node) else { return false };
        let has_item = |window: &RowWindow| window.items.get(window.rows[at].item as usize).is_some_and(|item| item.place != NONE);
        !self.live.contains(&(at as u32)) || !self.window.as_deref().is_none_or(has_item)
    }

    /// The roots of the rows that show, first to last. (`live` of a
    /// windowed repeat is in the order the rows were made.)
    fn rows_shown(&self) -> Vec<NodeId> {
        let mut live: Vec<u32> = self.live.clone();
        if let Some(window) = &self.window {
            let place = |row: &u32| -> u32 { window.items.get(window.rows[*row as usize].item as usize).map_or(NONE, |item| item.place) };
            live.retain(|row| place(row) != NONE);
            live.sort_unstable_by_key(place);
        }
        live.into_iter().map(|row| self.slots[row as usize]).collect()
    }
}

/// One row of a Tree, in the order the rows lie (`Runtime::tree_rows`):
/// its node, and where its key is kept.
#[derive(Clone, Copy, Debug)]
struct TreeRow {
    node: NodeId,
    /// The pool of the `repeat` that made the row; `WRITTEN_ROW` for a
    /// row the file writes out.
    pool: u32,
    /// The row's slot in its pool; a written row's place in
    /// `Runtime::tree_written`.
    at: u32,
}

/// `TreeRow::pool` of a row the file writes out: no `repeat` made it.
const WRITTEN_ROW: u32 = u32::MAX;

/// The key of a `TreeItem` line a file writes out: its name, as
/// written (a name inside a widget's body comes with the instance's
/// name before a `/`, which is no part of the key).
fn written_row_key(name: &str) -> ItemKey {
    ItemKey::Str(name.rsplit('/').next().unwrap_or(name).to_string())
}

/// A `level=` value as a level: a whole number from 0.
fn level_of(value: Option<Value>) -> u16 {
    match value {
        Some(Value::VNum(v)) => v.max(0.0).round() as u16,
        _ => 0,
    }
}

/// The weight a `font_weight=` holds; `None` for a value that is no weight.
fn weight_of(value: Value) -> Option<FontWeight> {
    match value {
        Value::VNum(number) => FontWeight::from_number(number),
        _ => None,
    }
}

/// The Tree that WROTE `node` (a row, or its `repeat`), by the file's
/// nesting.
pub(crate) fn tree_above(page: &Page, node: NodeId) -> Option<NodeId> {
    let mut at: NodeId = page.declared_parent(node);
    while at != NO_NODE {
        if page.nodes[at].kind == Kind::Tree {
            return Some(at);
        }
        if page.nodes[at].kind.holds_rows() {
            return None;
        }
        at = page.declared_parent(at);
    }
    None
}

/// The List, Tree or Tabs that WROTE `node` (a row, or the `repeat` of its
/// rows), by the file's nesting.
pub(crate) fn row_holder_above(page: &Page, node: NodeId) -> Option<NodeId> {
    let mut at: NodeId = page.declared_parent(node);
    while at != NO_NODE {
        if page.nodes[at].kind.holds_rows() {
            return Some(at);
        }
        at = page.declared_parent(at);
    }
    None
}

/// A repeat's pool, created on first touch.
fn new_pool(page: &Page, repeat: NodeId) -> Pool {
    let mut empties: Vec<NodeId> = page.children(repeat).filter(|c| page.nodes[*c].kind == Kind::Empty).collect();
    // A List-level `empty { }` (D128) is this repeat's zero-items view
    // too: it hides once rows exist — and its spacing slot goes with it —
    // exactly like the repeat's own block (GPAR96). Declared on purpose:
    // the List that WROTE the repeat owns it, wherever a seat moves it.
    let mut a = page.declared_parent(repeat);
    while a != NO_NODE {
        if page.nodes[a].kind.holds_rows() {
            empties.extend(page.children(a).filter(|c| page.nodes[*c].kind == Kind::Empty));
            break;
        }
        a = page.declared_parent(a);
    }
    Pool { repeat, slots: Vec::new(), live: Vec::new(), keyed: Vec::new(), scratch: Vec::new(), taken: Vec::new(), by_key: Vec::new(), empties, window: None }
}

/// The nodes of the row rooted at `root`, as places in `Page::nodes`: a
/// row is a copy of its template's nodes, one run of them.
fn row_nodes(page: &Page, root: NodeId) -> std::ops::Range<usize> {
    root.index()..page.nodes[root].subtree_end.index()
}

/// A key leaf `set_items` has checked, as a key.
fn key_of_leaf(leaf: &ItemValue) -> ItemKey {
    match leaf {
        ItemValue::Str(s) => ItemKey::Str(s.clone()),
        ItemValue::Int(v) => ItemKey::Int(*v),
        _ => unreachable!("set_items validated the key type"),
    }
}

/// In `Pool::by_key`'s high half: an item with no key field.
const NO_FIELD: u32 = u32::MAX;

/// The key leaf of `item` (validated by `set_items` before use).
fn key_leaf<'a>(page: &'a Page, by: StrId, item: &'a Item) -> &'a ItemValue {
    match item {
        Item::Value(v) => v,
        Item::Record(r) => r.iter().find(|(k, _)| *k == page.str(by)).map(|(_, v)| v).expect("validated by set_items"),
    }
}

/// The value an item is known by (`by $item.<field>`, or the item
/// itself); `None` when the item has no such field.
fn item_key_field<'a>(page: &Page, by: StrId, item: &'a Item) -> Option<&'a ItemValue> {
    match item {
        Item::Value(v) => (by == NO_STR).then_some(v),
        Item::Record(_) => (by != NO_STR).then(|| field_of(page, item, by))?,
    }
}

/// An order over row keys: whole numbers before strings, each by its own
/// value. Any total order would do; it lets `set_items` find a key's row
/// by a search and not by reading every row.
pub(crate) fn key_order(a: &ItemKey, b: &ItemKey) -> std::cmp::Ordering {
    match (a, b) {
        (ItemKey::Int(x), ItemKey::Int(y)) => x.cmp(y),
        (ItemKey::Str(x), ItemKey::Str(y)) => x.cmp(y),
        (ItemKey::Int(_), ItemKey::Str(_)) => std::cmp::Ordering::Less,
        (ItemKey::Str(_), ItemKey::Int(_)) => std::cmp::Ordering::Greater,
    }
}

/// `key_order` of a stored key against an item's key leaf (a leaf that is
/// no key sorts after every key; `set_items` has refused those by then).
fn leaf_order(k: &ItemKey, leaf: &ItemValue) -> std::cmp::Ordering {
    match (k, leaf) {
        (ItemKey::Int(x), ItemValue::Int(y)) => x.cmp(y),
        (ItemKey::Str(x), ItemValue::Str(y)) => x.as_str().cmp(y.as_str()),
        (ItemKey::Int(_), ItemValue::Str(_)) => std::cmp::Ordering::Less,
        (ItemKey::Str(_), ItemValue::Int(_)) => std::cmp::Ordering::Greater,
        _ => std::cmp::Ordering::Less,
    }
}

/// Does a stored key name the same row as this item's key leaf?
fn key_matches(k: &ItemKey, leaf: &ItemValue) -> bool {
    match (k, leaf) {
        (ItemKey::Str(a), ItemValue::Str(b)) => a == b,
        (ItemKey::Int(a), ItemValue::Int(b)) => a == b,
        _ => false,
    }
}

/// Writes `src` over `dst` reusing `dst`'s buffers — a rebind must not
/// allocate for data of the same shape (the zero-alloc churn contract).
fn assign_item(dst: &mut Item, src: &Item) {
    match (dst, src) {
        (Item::Record(d), Item::Record(s)) if d.len() == s.len() => {
            for ((dk, dv), (sk, sv)) in d.iter_mut().zip(s) {
                if dk != sk {
                    dk.clear();
                    dk.push_str(sk);
                }
                assign_value(dv, sv);
            }
        }
        (d, s) => *d = s.clone(),
    }
}

/// Whether an item's field can feed the property `key` of a `kind`: text
/// for a text word, a number for a number, true or false for a switch, a
/// color for a color, one of its words for a word key.
///
/// Needed because a field of another type shows nothing (a whole number
/// in `text=`, text in `color=`), with no word about it; `set_items`
/// refuses the whole call instead. A property with no fixed type takes
/// any field (the `value=` of a `choice`, which is a Radio's name; any
/// other control's is a number).
///
/// Returns what is wrong, naming the field and the property.
fn item_fits(kind: Kind, key: PropKey, field: &str, v: &ItemValue) -> Result<(), String> {
    let is: &str = match v {
        ItemValue::Str(_) => "text",
        ItemValue::Int(_) => "a whole number",
        ItemValue::Num(_) => "a number",
        ItemValue::Len(_) => "a length",
        ItemValue::Bool(_) => "true or false",
        ItemValue::Color(_) => "a color",
        ItemValue::Font(_) => "a font",
        ItemValue::Picture(_) => "a picture",
    };
    let number: bool = matches!(v, ItemValue::Int(_) | ItemValue::Num(_));
    let (takes, fits): (&str, bool) = if key.is_color() {
        ("a color", matches!(v, ItemValue::Color(_)))
    } else if key.is_bool() {
        ("true or false", matches!(v, ItemValue::Bool(_)))
    } else if let Some(words) = key.closed_words() {
        return match v {
            ItemValue::Str(s) if words.contains(&s.as_str()) => Ok(()),
            ItemValue::Str(s) => Err(format!("field `{field}` is `{s}` where `{}=` takes {}", key.word(), words.join("/"))),
            _ => Err(format!("field `{field}` is {is} where `{}=` takes {}", key.word(), words.join("/"))),
        };
    } else if key.is_length() && key.is_placement() {
        ("a length (`ItemValue::Len`) or a size word", matches!(v, ItemValue::Len(_) | ItemValue::Str(_)))
    } else if key.is_length() {
        ("a length (`ItemValue::Len`)", matches!(v, ItemValue::Len(_)))
    } else if key.is_number() || (key == PropKey::Value && kind != Kind::Choice) {
        ("a number", number)
    } else if key == PropKey::Font {
        ("a font (`ItemValue::Font`)", matches!(v, ItemValue::Font(_)))
    } else if key == PropKey::Source {
        ("a picture (`ItemValue::Picture`)", matches!(v, ItemValue::Picture(_)))
    } else if matches!(key, PropKey::Text | PropKey::PlaceholderText | PropKey::AccessibilityName | PropKey::Url) {
        ("text", matches!(v, ItemValue::Str(_)))
    } else {
        return Ok(());
    };
    if fits { Ok(()) } else { Err(format!("field `{field}` is {is} where `{}=` takes {takes}", key.word())) }
}

/// Why `item` cannot fill a row of `info`'s repeat, if it cannot: a field
/// the row binds that the item lacks, or one of another type than its
/// property takes.
///
/// Needed in two places that must agree: `set_items`, which refuses the
/// whole call, and a hot reload, which fills the rows on screen again
/// through the file's new row (`Runtime::carried_to`).
///
/// Returns the reason, naming the field and the property.
fn item_refusal(page: &Page, info: &RepeatInfo, item: &Item) -> Option<String> {
    let of_type: u32 = match type_of_item(page, info, item) {
        Ok(of_type) => of_type,
        Err(why) => return Some(why),
    };
    for (root, site) in page.sites_of(info) {
        // Another type's body: the item is not shown in it.
        if site.of_type != BindSite::ROW && site.of_type != of_type {
            continue;
        }
        let fname: &str = page.str(site.field);
        let value: Option<&ItemValue> = match item {
            Item::Record(r) if !fname.is_empty() => r.iter().find(|(k, _)| *k == fname).map(|(_, v)| v),
            Item::Record(_) => None,
            Item::Value(v) => fname.is_empty().then_some(v),
        };
        let Some(value) = value else {
            return Some(if fname.is_empty() { "structures don't bind whole — bind a field (`$item.<field>`)".to_string() } else { format!("no field `{fname}`") });
        };
        // The field is of the type its property takes. Checked when the
        // items arrive, because the build cannot know an item's types.
        let node: NodeId = root.offset(site.node_off);
        let key: PropKey = page.props[(page.nodes[node].props.0 + site.prop_off) as usize].key;
        if let Err(why) = item_fits(page.nodes[node].kind, key, fname, value) {
            return Some(why);
        }
    }
    None
}

fn assign_value(d: &mut ItemValue, s: &ItemValue) {
    match (d, s) {
        (ItemValue::Str(d), ItemValue::Str(s)) => {
            d.clear();
            d.push_str(s);
        }
        (d, s) => *d = s.clone(),
    }
}

/// `assign_item`'s twin for the stored key.
fn assign_key(k: &mut ItemKey, leaf: &ItemValue) {
    match (k, leaf) {
        (ItemKey::Str(d), ItemValue::Str(s)) => {
            d.clear();
            d.push_str(s);
        }
        (ItemKey::Int(d), ItemValue::Int(s)) => *d = *s,
        (k, ItemValue::Str(s)) => *k = ItemKey::Str(s.clone()),
        (k, ItemValue::Int(s)) => *k = ItemKey::Int(*s),
        _ => unreachable!("set_items validated the key type"),
    }
}

/// How long the knob of a built-in Toggle takes to the other end, with
/// `cubic_out`, when the Toggle has no bare `transition` rule of its own.
pub const TOGGLE_GLIDE_SEC: f32 = 0.12;

/// Does this Toggle draw its own pill and knob: a built-in Toggle with no
/// body of its own?
fn draws_own_knob(page: &Page, node: NodeId) -> bool {
    page.nodes[node].kind == Kind::Toggle && !page.has_body(node)
}

#[derive(Clone, Debug)]
/// One automatic slot's fraction glide (GP33, the addon's GogoDriver):
/// a value flip travels in FRACTION space by the control's default feel;
/// landing writes the rest truth (disarm HOLDS — the driven layout keeps
/// its last value, because it is truth, not displacement). The knob of a
/// built-in Toggle glides the same way, under the Toggle's own node.
struct AutoGlide {
    node: NodeId,
    from: f32,
    to: f32,
    elapsed: f32,
    duration: f32,
    easing: Easing,
    /// The eased value this frame — what layout shows mid-flight.
    shown: f32,
}

/// How many ended players a runtime keeps for their lists
/// (`Runtime::spare_players`): more than the anims a page starts in one
/// turn, and few enough to weigh nothing.
const SPARE_PLAYERS_KEPT: usize = 8;

pub struct Runtime {
    /// The pose in force (`BASE` = the rest pose); ask `arrangement_is`.
    pub arrangement: ArrangementId,
    pub variant: StrId,
    /// Active `screen.<class>` words.
    pub screen: Vec<StrId>,
    /// The screen `set_screen` was last told of, its words found in this
    /// page: `None` before the first call and after a hot reload.
    ///
    /// Needed so the call of every frame, with the same screen, looks no
    /// word up in the page's strings.
    screen_asked: Option<(Orientation, ScreenClass)>,
    /// Per node: the state bits above.
    pub states: Vec<u16>,
    /// Per node: scroll offset (Scroll nodes). Code writes it through
    /// `set_scroll`; a raw write never dirties or clamps (B31).
    pub scroll: Vec<PointEpx>,
    /// Set by anything that changes what layout/draw would produce.
    pub dirty: bool,
    /// True when host draws the root's `translate.x`, `translate.y` and
    /// `opacity` anim lanes itself: it reads them from `root_pose` and
    /// moves and fades the page's finished picture. In the look such a
    /// lane is at rest (in place, solid) while an anim has it.
    ///
    /// Needed for a page that slides in: with the lanes in the look,
    /// every node of the page is drawn again on each frame of the
    /// slide (7 times the frame's page time on a 2014 phone).
    ///
    /// An anim's value REPLACES what a file or code wrote on the root,
    /// as an anim does on any node: host lays it over a picture drawn
    /// with the lane at rest, never over the written value.
    ///
    /// A touch during the slide lands where the page is laid out, not
    /// where its picture is.
    pub is_root_posed_by_host: bool,
    /// Scroll nodes whose offset code just set (`set_scroll`): the input
    /// tick clamps each to its content range once the node is idle and
    /// drops it from here. Not clamped at the write — the range needs a
    /// layout — and never at layout, which holds a copy of this runtime
    /// and cannot write back (B31).
    pub(crate) scroll_clamp_pending: Vec<NodeId>,
    /// The Lists whose rows changed since the last layout: their offset
    /// is brought into its range right after the next one, in the same
    /// frame (`bring_offsets_into_range`).
    ///
    /// Needed because a List with fewer rows than before would stay
    /// scrolled past its end, showing nothing there.
    pub(crate) rows_changed: Vec<NodeId>,
    /// The Scrolls, Lists and strips of tabs that stand scrolled. One that is
    /// back at its start leaves with the next layout.
    ///
    /// Needed so that a frame asks these few whether they still hold as much as
    /// they are scrolled by (`bring_scrolled_into_range`), and not every box of
    /// the page.
    scrolled_boxes: Vec<NodeId>,
    /// The boxes a finger pans or a glide moves now. Written by `Input`
    /// (`Input::tell_kept`): their offset is the gesture's.
    pub(crate) moving_scrolls: Vec<NodeId>,
    /// Which boxes show their scroll bars. The input machine says where the
    /// mouse is and lets time go by (`Input::tick`); a scroll is found here,
    /// whoever made it (`frame_retained`).
    pub(crate) scroll_bars: ScrollBars,
    /// Each pane whose size a person chose with a Splitter, with the
    /// property it is written in: `save_layout` saves these writes alone,
    /// and none that code made.
    pub(crate) pane_sizes: Vec<(NodeId, PropKey)>,
    /// The page's Docks as they are now, in the order of `Page::docks`
    /// (`crate::dock`).
    pub(crate) docks: Vec<crate::dock::Dock>,
    /// The number the last pane window made got (`dock::PaneWindowId`).
    pub(crate) next_pane_window: u32,
    /// Where the boxes, panes, tabs and bars of the Docks sit: the box each
    /// is in, and itself, the ones of a box in the order they lie there.
    ///
    /// Needed as a list: a Dock's nodes are no children of the boxes they
    /// lie in (`Resolved::seat` says only which box), and a strip's tabs
    /// have an order the person gave them.
    pub(crate) dock_seats: Vec<(NodeId, NodeId)>,
    /// Where each `Toolbar overflow=more` cuts its row, one a Toolbar in
    /// `Page::toolbar_mores`' order: the tools before the cut stay in the
    /// row, the ones from it on are in the "…" list (`crate::toolbar`).
    /// `u32::MAX`: every tool fits.
    pub(crate) toolbar_cuts: Vec<u32>,
    /// Where the cuts seat the Toolbars' boxes: a tool that does not fit
    /// in the "…" list's column, a line between tools or the "…" button
    /// that shows not in the Toolbar's hidden box (`ToolbarMore::away`).
    pub(crate) toolbar_seats: Vec<(NodeId, NodeId)>,
    /// Each `Toolbar overflow=more` with the column of its "…" list, as
    /// `Page::toolbar_mores` has them. Kept here because the doors code
    /// writes a look through have no page (`toolbar_list_for`).
    pub(crate) toolbar_lists: Vec<(NodeId, NodeId)>,
    /// The bars between the groups of the Docks.
    pub(crate) dock_bars: Vec<crate::splitter::SplitBar>,
    /// The Splitter the mouse came over, and the seconds until its
    /// `hovered` is true (`splitter::HOVER_DELAY_SEC`).
    pub(crate) bar_lights_in: Option<(NodeId, f32)>,
    /// Where a tab that is dragged goes when the pointer lifts
    /// (`Runtime::drop_mark`).
    pub(crate) drop_mark: Option<crate::tab_drag::DropMark>,
    /// `reset_view_state` asked the input machine to forget its focus
    /// owner; `Input::tick` reads and clears it. The owner lives on
    /// `Input`, the focus bits and caret here — so the reset has two
    /// halves.
    pub(crate) focus_reset_pending: bool,
    /// A plain copy of `Resolved::seat` from the last resolve
    /// (`resolve_retained`, the road every host's frame takes;
    /// `resolve_animated` wraps it). `disabled` and the state
    /// chains walk PLACED parents from it (B25), because they run inside
    /// the resolve that builds the next table, or from doors that hold
    /// no `Resolved` (`Input::reset`, `unhover`). Empty until the first
    /// frame: every node at its declared home.
    pub(crate) last_seat: Vec<NodeId>,
    /// The language every `text="x"/key` on this page shows (`set_locale`);
    /// `None` = the literals as written. Shared between pages — one table,
    /// swapped whole, so a switch is one relayout and never a half state.
    pub locale: Option<Arc<Locale>>,
    /// Safe-area insets in epx (left, top, right, bottom) for `padding=safe`.
    pub safe: EdgesEpx,
    /// Epx one density unit is in the view the page is laid out for. 1
    /// until a host says.
    ///
    /// Needed by a host that draws its view smaller than the screen's
    /// density (more epx on a small screen): a dead zone keeps its
    /// length on the glass there (`dead_zone`). Changes no layout.
    pub epx_per_dp: crate::units::EpxPerDp,
    /// Whether program shows ads now (`set_shows_ads`). False: every
    /// `AdBanner` box is gone.
    pub(crate) shows_ads: bool,
    /// Props written from code (`set_prop`); win over everything.
    pub writes: Vec<(NodeId, Prop)>,
    /// Code wrote `bold=` or `italic=` on a node, at any time. From then
    /// on every box's font key is read with the two words
    /// (`Resolved::font`), not only the boxes whose file writes them
    /// (`Node::text_styles`).
    is_text_styled_by_code: bool,
    /// Code wrote a touch margin (`touch_margin=` or a side's word) on
    /// a node, at any time. From then on the walk that finds the box
    /// under a pointer reads those words of every box, not only of the
    /// boxes whose file writes one (`Node::has_touch_margin`).
    is_touch_margin_written_by_code: bool,
    /// State changes since the last `resolve_animated`: (node or NO_NODE
    /// for the view, from, to) — what `transition` rules match against.
    pub changes: Vec<(NodeId, Option<State>, Option<State>)>,
    /// Time ticked since a change was recorded and before its resolve — a
    /// tween born at that resolve starts this far in, so a flip that
    /// happened between frames animates from the FLIP, not the resolve.
    pending_change_dt: f32,
    /// The same flip-time credit for rect glides: `glide` seeds its rect
    /// tweens this far in (set beside `glide_start`).
    glide_late: f32,
    pub tweens: Vec<Tween>,
    /// Per property rule (`Page::prop_transitions`, same index): the
    /// standing value the last resolve saw — a change from it starts the
    /// rule's slide. `None` = not seen yet (the first value never slides).
    prop_standing: Vec<Option<Value>>,
    /// `set_prop_instant` writes since the last resolve: the value their
    /// property rule's slide starts from instead of the shown one.
    instant_props: Vec<(NodeId, PropKey, Value)>,
    /// The rows that got another item since the last resolve, as the
    /// nodes of each (first, end): the value-driven parts in them
    /// (`automatic=`, a Toggle's knob) are at their new place at once.
    ///
    /// Needed because such a part glides when its value changes, and a
    /// row's bar would slide from what the item before it said.
    instant_rows: Vec<(u32, u32)>,
    pub players: Vec<Player>,
    /// How long the motion of each picture that moves lasts, as the host
    /// said (`set_picture_motion_ends`); `None` until it does.
    picture_motion_ends: Option<Vec<(ImageKey, MotionEnd)>>,
    /// `picture_motion_ends` was set since the last `tick`: the clocks
    /// that play start again there.
    are_picture_motion_ends_new: bool,
    /// What each picture that says so shows, in words, as the host said
    /// (`set_picture_accessibility_names`).
    picture_accessibility_names: Vec<(ImageKey, Box<str>)>,
    /// The ANIM LAYER: per node, what players wrote. Only the channels a
    /// player owns (or `held` keeps) reach the picture — `resolve`
    /// composes them over the `when` ladder.
    pub motion: Vec<Motion>,
    /// Finished anims' end poses still standing (WPF HoldEnd): (node,
    /// channel, value). A held value stays on top of the ladder until the
    /// next writer of that property — a `when` flip that writes it, a code
    /// write, another anim — or `stop(restore)`.
    pub held: Vec<(NodeId, Channel, f32)>,
    /// The prop-lane ANIM LAYER (GP40 color/non-motion lanes): per
    /// (node, key), what players wrote. Same law as `motion` — only
    /// entries a player owns (or `held_props` keeps) reach the picture.
    pub prop_anim: Vec<(NodeId, PropKey, Value)>,
    /// Finished prop lanes' end poses still standing (WPF HoldEnd) — the
    /// prop half of `held`. An alpha-only lane holds a `VNum`.
    pub held_props: Vec<(NodeId, PropKey, Value)>,
    /// Control roots whose value was written and whose readers (the
    /// properties written `$value` in the control's body,
    /// `Page::value_follows`) have not been written yet.
    ///
    /// Needed because a value is written by callers holding only `&Page`
    /// (the input machine, a plain `set_prop`), and rewriting a label
    /// needs `&mut Page`: the readers wait for `tick`, the frame door
    /// that has it. One frame late at most — a drag streams anyway.
    pub value_follow: Vec<NodeId>,
    /// Lists whose `select` was written from code and whose selection has
    /// not been brought in line with the new mode yet.
    ///
    /// Needed because `set_prop` holds no page and a List's rows are
    /// found through one: the selection waits for `tick`, as a value's
    /// readers do.
    pub select_follow: Vec<NodeId>,
    /// The pick of each Tabs whose pick was made or kept by this
    /// runtime (a tap, a key, code, a `set_items`). A Tabs with no entry
    /// shows the tab its file starts on.
    tab_picks: Vec<TabPick>,
    /// Tabs whose picked tab is to be brought into view in the next
    /// frame, once it is laid out (`reveal_picked_tabs`).
    tab_reveal: Vec<NodeId>,
    /// The Lists that raise a state for their layout
    /// (`follow_layouts`): the ones with a `template` a layout. Empty on
    /// a page with none.
    layout_follow: Vec<LayoutFollow>,
    /// The string a following label's number is written into before it
    /// is copied to the label. Kept so a value written on every finger
    /// move of a drag allocates nothing.
    follow_text: String,
    /// Live repeat rows, one pool per touched repeat (`set_count` /
    /// `set_items`).
    pools: Vec<Pool>,
    /// How many arrangements the page declares — `go_id`'s refusal
    /// bound (an unknown index keeps the pose, GPAR27).
    arrangement_count: usize,
    /// Raised control states: (control root, declared state name) —
    /// `set_custom` writes, `when <name>` conditions read (GPAR116).
    customs: Vec<(NodeId, StrId)>,
    /// Each List's selection, the keys in the order they entered
    /// (repeat/List spec §5; `one` holds at most one). Kept BY KEY so a
    /// `set_items` reconcile re-finds the rows; a key with no present
    /// item is INERT — it renders nothing and reads back until
    /// reassigned or the item arrives (select-then-load).
    list_sel: Vec<(NodeId, Vec<ItemKey>)>,
    /// Each Tree's open rows, by key, in the order they opened. Kept BY
    /// KEY, as a List's selection is: rows handed again in another order
    /// stay open, and a key with no row now is kept for when its row
    /// comes back.
    tree_open: Vec<(NodeId, Vec<ItemKey>)>,
    /// A row's `level=` or `leaf=` was written since the Trees' rows
    /// were last folded: `tick` folds them again.
    is_tree_stale: bool,
    /// Some List has `row_height=` and its items (`Pool::window`). False
    /// on most pages: they pay one check a frame.
    has_windows: bool,
    /// The nodes whose row keeps its item out of view: the one with the
    /// keyboard's cursor and each one under a press. Written by `Input`
    /// (`Input::tell_kept`).
    pub(crate) kept_nodes: Vec<NodeId>,
    /// The node with the keyboard's cursor. Written by `Input`
    /// (`Input::tell_kept`).
    pub(crate) keyboard_node: Option<NodeId>,
    /// The Menu opened last (`crate::menu`); `None` before the first one.
    pub(crate) menu: Option<crate::menu::OpenedMenu>,
    /// Nodes a finger pressed in a row whose item is gone. `Input` takes
    /// the press off them at its next call (`Input::follow_runtime`).
    pub(crate) lost_presses: Vec<NodeId>,
    /// The mouse is over this page. Written by `Input`.
    pub(crate) is_mouse_over: bool,
    /// The last frame moved boxes under a mouse that stands still: it
    /// scrolled, or rows took other items. The input tick looks again
    /// what the mouse is over.
    pub(crate) is_hover_owed: bool,
    /// The rows code asked to scroll to (`scroll_to_key`,
    /// `set_row_at_top`), for the next frame: the list, the row's key, and
    /// how much of it is over the list's top; `None`: just in view.
    row_reveals: Vec<(NodeId, ItemKey, Option<Epx>)>,
    /// `settle_window`'s list of the rows that got another item, kept for
    /// its storage.
    rows_given: Vec<(u32, u32)>,
    /// Scratch of `read_tree_rows`, by node: a Tree's row's level.
    /// Kept for its room.
    tree_levels: Vec<u16>,
    /// Scratch of `read_tree_rows`: one Tree's rows in the order they
    /// lie. Kept for its room.
    tree_rows: Vec<TreeRow>,
    /// Every `TreeItem` line a file writes out in a Tree's body: the
    /// row, its Tree, and its key, which is its name. Made once, with
    /// the runtime: such a row is a node of the page from the start.
    tree_written: Vec<(NodeId, NodeId, ItemKey)>,
    /// Per node: the drawn/not-drawn state the visibility triggers last
    /// answered (GP19). Needed so `on:show`/`on:hide` fire on a real flip
    /// only — the first resolve baselines silently (initial visibility is
    /// state, not a trigger — the shipped armed gate), and nodes appended
    /// later (repeat clones) baseline the same way.
    vis_seen: Vec<bool>,
    /// The focused Input's caret (node, chars) — written by the input
    /// machine, drawn by the renderer (GPAR112).
    pub caret: Option<(NodeId, u32)>,
    /// The link the keyboard is on, and the text it is in
    /// (`focused_link()`). Written by `Input`, drawn with a ring.
    pub(crate) focused_link: Option<(NodeId, Tap)>,
    /// The focused Input's selected span (node, lo, hi in chars) — the
    /// drawer paints the highlight under the glyphs from it.
    pub selection: Option<(NodeId, u32, u32)>,
    /// The letters of a field that an input method has not decided on yet, as
    /// `selection` has what is selected: a line shows under them.
    pub(crate) composed: Option<(NodeId, u32, u32)>,
    /// The selection was born of TOUCH (long-press, the bar's All):
    /// the drawer hangs the two drag circles below it. A mouse or
    /// keyboard selection shows none — those have drag-select and
    /// Shift+arrows.
    pub sel_handles: bool,
    /// The field whose edit bar (Cut/Copy/Paste/All) is up — raised by a
    /// long-press, dropped by blur or any press off the bar.
    pub edit_bar: Option<NodeId>,
    /// `transition … anim=<name>` players in flight or held (GPAR109):
    /// who flipped, the condition entered, the anim, and what it displaced
    /// at play start — the condition's end restores the displaced
    /// channels (gogo_states.gd `_cancel_state_anim`).
    state_anims: Vec<StateAnim>,
    /// Anims that ended on their own since the last `take_finished`
    /// (one entry per anim that ran out since the last take, however
    /// many times it did: a page nobody takes the list from keeps a list
    /// no longer than its anims). Needed because a host
    /// sequencing on an anim's end (Godot's `finished`) otherwise polls
    /// `is_playing` every frame and misses a finish that re-plays the
    /// same frame. `stop()` never reports (WPF Storyboard.Stop skips
    /// Completed).
    finished: Vec<StrId>,
    /// Players that ended, kept for their lists: the next play empties
    /// and fills them in place of making new ones (`Player::new`).
    ///
    /// Needed so an anim that played before allocates nothing when it
    /// starts again. At most `SPARE_PLAYERS_KEPT` are kept.
    spare_players: Vec<Player>,
    /// `tick`'s list of the players that ended in one call, kept between
    /// calls for its storage.
    ended_players: Vec<Player>,
    /// `play_id`'s copy of what every node shows, kept between plays for
    /// its storage.
    play_live: Vec<Motion>,
    /// `play_entrances`' list of the nodes to play, kept between calls
    /// for its storage.
    entrance_nodes: Vec<NodeId>,
    /// Per node, what SHOWED after the last resolve: the
    /// composed motion, the node's own opacity and the fill's alpha — the
    /// live value a new play starts from.
    pub shown: Vec<Motion>,
    /// A timed arrangement flip started this frame: every box whose laid-out
    /// rectangle changes glides there over (duration, easing) — alignment,
    /// fill, hug, cap and seat moves all tween through their final rects.
    pub glide_start: Option<(f32, Easing)>,
    /// Per-node pose-pair timing for the CURRENT flip: a node-scope
    /// `transition <pose> -> <pose>` rule times that node's share of the
    /// rect glide, duration 0 = snap; everyone else takes the view rule
    /// (GPAR72, the shipped _node_pose_timing).
    pub glide_node_rules: Vec<(NodeId, f32, Easing)>,
    /// RectEpx tweens in flight: (node, from, to, elapsed, duration, easing).
    pub rect_tweens: Vec<(NodeId, RectEpx, RectEpx, f32, f32, Easing)>,
    /// The rects shown last frame (the `from` of the next glide).
    pub last_rects: Vec<RectEpx>,
    /// The `tap_pulse` swings in flight (`tap_pulse`), one per node — a
    /// second tap restarts the node's swing, Storyboard-style.
    pulses: Vec<Pulse>,
    /// The `press_tilt` boxes that lean now: pressed, or on their way
    /// back to flat. One a node.
    tilts: Vec<Tilt>,
    /// Name of the `page_transition` code picked for the page
    /// (`set_page_transition`). `NO_STR`: the root's `page_transition=`
    /// says which.
    page_transition_picked: StrId,
    /// Slot whose `each page_item` waits for the page's first layout,
    /// with where the person pressed. Which boxes are items, and where
    /// they are, is not known before.
    pending_page_slot: Option<(PageSlot, Option<PointEpx>)>,
    /// Anims the page's slots played since the page was last at rest
    /// (`rest_page_slots`).
    page_slot_anims: Vec<StrId>,
    /// Channels those anims moved.
    page_slot_lanes: Vec<(NodeId, Channel)>,
    /// Prop lanes those anims moved.
    page_slot_props: Vec<(NodeId, PropKey)>,
    /// How many slots the page played: the seed of `order=random`.
    page_slot_plays: u32,
    /// The slot that shows the page as strips of its picture
    /// (`each page_strip`), while it does.
    page_strip_play: Option<StripPlay>,
    /// The page's file writes `brightness` somewhere: on a node, in a
    /// `when`, in a style or a theme. Asked once, here, so no frame
    /// looks through the page's words for it (`Resolved::brightness`).
    page_writes_brightness: bool,
    /// The same for `letter_spacing` (`Resolved::letter_spacing`).
    page_writes_letter_spacing: bool,
    /// The same for `outline_thickness` (`Resolved::outline_thickness`).
    page_writes_outline_thickness: bool,
    /// The items the slot that plays shows as the mirror image of the
    /// others (`every_other_item=mirrored`).
    page_items_mirrored: Vec<NodeId>,
    /// Node code named as the page's shared item
    /// (`set_page_shared_item`).
    page_shared_picked: Option<NodeId>,
    /// Each `page_shared_as` label with the node that flew last, or is
    /// held to fly, and that node's animation box at that moment.
    page_shared_flown: Vec<(StrId, NodeId, RectEpx)>,
    /// The flights in of the slot beside it wait for the page's next
    /// frame (`play_pending_page_slot`): where a Label's text is drawn
    /// takes the frame's text measure.
    pending_page_flights: Option<(PageSlot, SharedFly)>,
    /// Shared items drawn above the rest of the page, free of what cuts
    /// and turns the boxes they are in: held for a flight, or flying.
    page_shared_lifted: Vec<NodeId>,
    /// What host handed for the flight in: each label with the box of
    /// the other page's node, in this page's epx
    /// (`set_page_shared_boxes`).
    page_shared_from: Vec<(StrId, RectEpx)>,
    /// Each label whose flight in started, with the box of this page's
    /// node at rest: host takes them (`take_page_shared_arrivals`).
    page_shared_arrivals: Vec<(StrId, RectEpx)>,
    /// True once an enter slot looked for the nodes that fly in:
    /// `page_shared_arrivals` is whole.
    are_page_shared_arrivals_ready: bool,
    /// Name the flight that plays goes by. `NO_STR`: none plays.
    page_shared_flight: StrId,
    /// The roots the draw leaves out of the page's own list, kept so a
    /// frame of a flight makes no list anew.
    page_shared_skip: Vec<NodeId>,
    /// Which motion the program plays (`set_motion`).
    motion_settings: MotionSettings,
    /// What a tool turns on top of the blocks' own numbers
    /// (`set_page_transition_tuning`).
    page_transition_tuning: crate::anim::PageTransitionTuning,
    /// What the device's OS asks of motion (`set_motion`).
    os_motion: OsMotion,
    /// Anims that never end, asked to play while the program plays no
    /// anims, each with what its end does. They start once it plays
    /// anims again.
    anims_waiting_for_motion: Vec<(StrId, Finish)>,
    /// The items of the last slot played, each with the seconds it
    /// started after the first. Kept so a play makes no list anew.
    page_items: Vec<(NodeId, f32)>,
    /// Paint-order bumps among siblings (the Canvas.ZIndex port): (node,
    /// raise) — higher paints later (on top), lower earlier (below);
    /// absent = 0, the file's order. Layout never moves.
    pub raised: Vec<(NodeId, i32)>,
    /// GP33: each value-driven automatic slot's fraction at REST (the
    /// last landed or snapped value; glides start from it).
    auto_rest: Vec<(NodeId, f32)>,
    auto_glides: Vec<AutoGlide>,
    /// The boxes with a `zoom=`, and the zoom each shows (`crate::zoom`).
    pub(crate) zooms: crate::zoom::ZoomGlides,
    /// Per node: a Radio's `choice` group (`NO_CHOICE` elsewhere) — a
    /// code write of `selected` clears the group like a tap (GP37).
    pub(crate) radio_choice: Vec<u16>,
    /// A row of a DropDown was picked or has other words: the next frame
    /// writes the boxes again (`settle_drop_downs`).
    pub(crate) are_drop_downs_due: bool,
    /// Per node: is it a Toggle — its `selected` and value derive from
    /// each other on code writes (GP37).
    toggle: Vec<bool>,
    /// The built-in Toggles that draw their own knob (`draws_own_knob`).
    /// Each resolve steers their knobs (`steer_glide`), so the list keeps
    /// that off the other nodes.
    knobs: Vec<NodeId>,
    /// Whether the page has an Image. Known from the start: a repeat's rows
    /// are copies of boxes the page has.
    ///
    /// Needed so a page with none pays one compare a frame for
    /// `is_playing=` (`play_pictures`), and no walk of its nodes.
    has_image: bool,
    /// Arrangements flipped by `go_instant` whose changes have not yet
    /// resolved — their flip arms no tweens, glides or rule anims.
    instant_flips: Vec<ArrangementId>,
    /// The flip awaiting `arrangement_settled` (the shipped signal).
    pending_settle: Option<ArrangementId>,
    /// The arrangement of every widget instance whose widget declares
    /// some (`Page::widget_arrangements`, same order: lowest root
    /// first). Empty on a page with no such control.
    widget_poses: Vec<WidgetPose>,
    /// Control flips made by `go_in_instant` and not resolved yet: (the
    /// instance's root, the arrangement gone to). Such a flip arms no
    /// tweens, glides or rule anims.
    instant_widget_flips: Vec<(NodeId, ArrangementId)>,
    /// A timed flip of a control's arrangement started this frame: the
    /// nodes of that instance, each with the timing its box glides by.
    /// A box outside the instance is not listed and does not glide.
    glide_widget_rules: Vec<(NodeId, f32, Easing)>,
    /// True when a line of the page hears a flip land
    /// (`on:arrangement_settled=`). False on most pages: a flip there
    /// keeps nothing for `take_settled_arrangements`.
    hears_settled_arrangements: bool,
    /// Flips whose `arrangement_settled` event is not handed out yet:
    /// the instance's root, or `NO_NODE` for the page's own arrangement.
    /// One entry per root, however often it flipped.
    settles_owed: Vec<NodeId>,
    /// Documents whose selection changed in a layout and whose
    /// `on:select` event is not handed out yet (`take_document_events`).
    pub(crate) document_events_owed: Vec<(NodeId, crate::input::EventKind)>,
    /// The states a tool holds on a node (`force_states`): input does not
    /// take them away.
    forced_states: Vec<(NodeId, u16)>,
    /// Per node: the string slot a code `set_text` owns (`NO_STR` = none
    /// yet). Needed so a label that changes every few frames (a stats
    /// line) rewrites ONE string in place instead of interning a new one
    /// each time — `Page::strings` would grow without bound and every
    /// `intern` scans it.
    pub owned_text: Vec<StrId>,
    /// Per node: the rich text a code `set_rich` owns (`NO_RICH` = none
    /// yet), written again in place by the next `set_rich`, so a label
    /// whose rich text changes every frame adds none to the page.
    ///
    /// Empty until code first writes a rich text, then as long as the
    /// last node that has one needs: a page with no rich text pays no
    /// allocation for it, at its start or when its list grows rows.
    owned_rich: Vec<RichId>,
    /// Each page value code wrote (`set_theme_text`), and the page's own
    /// string its text is in, written in place after its first write.
    theme_texts: Vec<(StrId, StrId)>,
    /// Counts code's writes of page values (`set_theme_text`): a resolve
    /// that saw another count lays out again whole, as for a new
    /// language.
    theme_writes: u64,
    /// Counts what changes a sentence's words: the language, the theme
    /// variant, a page value written (`build_sentences`).
    pub(crate) sentence_words: u64,
    /// `sentence_words` when the file's texts of its Documents were last taken
    /// (`take_file_texts`); `u64::MAX`: not since the language was set.
    pub(crate) file_texts_words: u64,
    /// Per sentence of the page (`Page::sentences`): what it was last
    /// built for. Empty until the first frame road.
    sentences_built: Vec<SentenceBuilt>,
    /// The resolve the sentences' formats were last checked after
    /// (`ResolveChanges::serial`).
    sentences_checked: u64,
    /// The theme variant the formats of code's rich texts that name a
    /// style were last read in (`TextFormat::of_style`).
    styled_variant: StrId,
    /// The accent they were last read in (`Page::accent`).
    styled_accent: Option<Color_Straight_Srgb_4xU8_RGBA>,
    /// The format of each `Run` of the sentence being built
    /// (`build_sentences`), by the name its sentence gives it. Kept so
    /// a build allocates nothing.
    run_formats: Vec<(StrId, TextFormat)>,
    /// The face key of each `font=` a `Run` writes, made once
    /// (`run_format`).
    run_fonts: Vec<(StrId, FontKey)>,
    /// The files for bold and italic words of each font family a text was
    /// shown in, at each weight and slant of its box, made once
    /// (`styled_files_of`).
    styled_files: Vec<(TextFamily, Arc<StyledFiles>)>,
    /// The places the text engine handed out for one Label
    /// (`place_taps`), kept so a frame allocates nothing.
    tap_scratch: Vec<(FormatId, RectEpx)>,
    /// A key of everything the `Run` places in `Resolved::tap_places`
    /// were found from: each Label with a link, its size and text box,
    /// its sentence's build, and the text engine. `None` before the
    /// first frame.
    ///
    /// Needed so a frame that moves no letter of a link asks the text
    /// engine nothing.
    tap_key: Option<u64>,
    /// Each Label whose rich text code wrote holds a link
    /// (`RichText::push_link`), for `place_taps` to place its words.
    ///
    /// Needed as a list so a page whose code writes no link pays one
    /// check a frame.
    link_labels: Vec<NodeId>,
    /// Counts code's writes of rich texts (`set_rich`, `append_rich`, a
    /// theme's styles read again): part of `tap_key`, so the words of a
    /// link code wrote again are placed again.
    rich_writes: u64,
    /// The Markdown code wrote on each Label (`set_markdown`), kept so the
    /// frame reads it in the shown theme, and again when the theme
    /// changes. Empty on a page whose code writes none.
    markdown_sources: Vec<MarkdownSource>,
    /// The Checks of each Label's and Document's Markdown tasks: a group
    /// for each host and template (docs/todo-richtext.md RT25).
    pub(crate) text_placed: Vec<TextPlaced>,
    /// Each host's tasks, as its text was last scanned (`task_spots`).
    #[cfg(feature = "markdown")]
    task_spots: Vec<(NodeId, Vec<crate::markdown::TaskSpot>)>,
    /// The hosts whose text changed since its tasks were scanned: scanned
    /// before the next resolve (`prepare_task_checks`).
    #[cfg(feature = "markdown")]
    tasks_owed: Vec<NodeId>,
    /// A host's Checks show or hide since the placed tree was built: the
    /// next resolve builds it again.
    pub(crate) is_text_placed_moved: bool,
    /// A box of a Document's `template` may have another size than when its
    /// blocks of code were laid out (`note_changed_template_boxes`).
    pub(crate) have_template_boxes_changed: bool,
    /// `sentence_words` when the Markdown was last read: another count
    /// reads every Markdown Label again.
    #[cfg(feature = "markdown")]
    markdown_words: u64,
    /// The blocks and the rich text a Markdown read fills, kept for their
    /// room.
    #[cfg(feature = "markdown")]
    markdown_blocks: crate::blocks::Blocks,
    #[cfg(feature = "markdown")]
    markdown_rich: RichText,
    /// The text code wrote on each Document (`set_markdown`, `set_text`),
    /// read into its view on the page (`Page::documents`) before the next
    /// layout, and again when the formats of its parts change. Empty on a
    /// page whose code writes none.
    document_sources: Vec<DocumentSource>,
    /// The rich text a Document's block is measured in when it is laid out
    /// but not shown, kept for its room.
    document_scratch: RichText,
    /// `TextMeasure::pictures_serial` at the last frame: another number
    /// writes again each text whose pictures were loading.
    pictures_serial: u64,
    /// Each move a Document made of its offset to keep what it shows
    /// still (`lay_out_documents`), for the input's next tick to move a
    /// drag or a glide on it by as much.
    pub(crate) scroll_shifts: Vec<(NodeId, Epx)>,
    /// The current look (B36-DES stage 2): what the last
    /// `resolve_retained` left, kept between frames and patched in
    /// place by the next one — so a flip re-resolves the nodes it
    /// reaches and nothing else, and no snapshot is rebuilt per frame.
    /// It is also "what was shown": a state flip's tween seeding starts
    /// from the values in here before the flip is applied. Empty until
    /// the first resolve. Hosts read it through `resolved()`.
    pub(crate) resolved: Resolved,
    /// The retained resolve's bookkeeping: the reverse table (which
    /// nodes a flip reaches), the ladder's own per-node answers before
    /// the tail, what the last resolve saw, and the scratch buffers.
    retained: Retained,
    /// B36-DES stage (1): per node, can nothing at run time change its
    /// resolved look? `true` = static: its placement, overrides, seat,
    /// motion and visibility word are the file's, so every per-node loop
    /// in `resolve` skips it and fills the declared result. The rule is
    /// `static_nodes`; the switch is `debug_set_static_mask`; the
    /// question every loop asks is `is_static`.
    static_node: Vec<bool>,
    /// Per node: a code write stands on it (`writes` holds an entry for
    /// it). Kept beside `writes` (set in `set_prop`, cleared in
    /// `clear_prop`) because a static node with a write is promoted to
    /// dynamic for as long as the write stands, and the loops need a
    /// flag, not a scan of `writes` per node.
    written: Vec<bool>,
    /// The gate's switch: off = every node dynamic, the road before the
    /// mask (the equivalence pin runs both).
    static_mask_on: bool,
    /// The declared looks the skipped loops fill in for static nodes,
    /// derived once per page and theme variant (`refresh_static_look`).
    static_look: DeclaredLook,
    /// The last resolve's report for the retained layout and draw list
    /// (B36-DES stage 3): `resolve_changes`.
    pub(crate) resolve_changes: ResolveChanges,
    /// Nodes whose text `set_text` rewrote in place since the last
    /// resolve — moved into `resolve_changes.rewritten` there.
    pub(crate) pending_rewrites: Vec<NodeId>,
    /// The retained layout and draw list (B36-DES stage 3):
    /// `layout_retained`, `draw_retained`.
    pub(crate) retained_layout: LayoutCache,
    retained_draw: DrawCache,
    /// The page's `Surface draw=commands` nodes, found once for
    /// `command_surfaces_for` nodes: a page with none pays one compare a
    /// frame.
    command_surfaces: Vec<NodeId>,
    /// The page's node count `command_surfaces` was found for;
    /// `usize::MAX` before the first frame. A `repeat` that gains rows
    /// adds nodes, and with them Surfaces.
    command_surfaces_for: usize,
    /// The page's Inputs, found once for `inputs_for` nodes as
    /// `command_surfaces` is: the ones of many lines are laid out each
    /// frame (`lay_out_fields`).
    inputs: Vec<NodeId>,
    inputs_for: usize,
    /// The Surfaces whose commands code must write, as the last
    /// `frame_retained` found them, less the ones taken since
    /// (`next_surface_to_draw`).
    surface_asks: Vec<crate::surface::SurfaceAsk>,
    /// The page's Surfaces that may ask for the mouse: their line or a
    /// `when` of theirs writes `capture_mouse=`, or code wrote it
    /// (`set_capture_mouse`). Found with `command_surfaces`.
    capture_surfaces: Vec<NodeId>,
    /// The Surface that asks for the mouse, as the last `frame_retained`
    /// found it (`mouse_capture`).
    mouse_capture: Option<NodeId>,
    /// True when two Surfaces asked for the mouse in that frame
    /// (`has_two_mouse_captures`).
    has_two_mouse_captures: bool,
}

impl Runtime {
    /// Dead zone `zone` in epx on this page, under a pointer of kind
    /// `tool`: how far a pressed pointer travels before a pan or a
    /// drag starts, or how near its lift must be for a tap
    /// (`DeadZone::dp`, times `epx_per_dp`).
    ///
    /// Needed as one call for gogo's own controls and for a widget's
    /// or a page's gesture code, so all answer a finger and a mouse
    /// alike.
    #[inline]
    pub fn dead_zone(&self, zone: crate::input::DeadZone, tool: crate::input::Tool) -> Epx {
        zone.dp(tool) * self.epx_per_dp
    }

    pub fn new(page: &Page) -> Runtime {
        // The three properties a frame asks every node for and almost no
        // page writes: found in one pass over the page's words, where
        // one pass for each made a page slower to open with each such
        // property.
        let (mut writes_brightness, mut writes_letter_spacing, mut writes_outline_thickness): (bool, bool, bool) = (false, false, false);
        for prop in &page.props {
            match prop.key {
                PropKey::Brightness => writes_brightness = true,
                PropKey::LetterSpacing => writes_letter_spacing = true,
                PropKey::OutlineThickness => writes_outline_thickness = true,
                _ => {}
            }
        }
        let mut rt = Runtime {
            arrangement: BASE,
            variant: NO_STR,
            screen: Vec::new(),
            screen_asked: None,
            // The file's start states (`selected=true`, `disabled=true`, a
            // `choice`'s `value=`).
            states: page.nodes.iter().map(|n| n.initial_states).collect(),
            scroll: vec![PointEpx::ZERO; page.nodes.len()],
            scroll_clamp_pending: Vec::new(),
            rows_changed: Vec::new(),
            scrolled_boxes: Vec::new(),
            moving_scrolls: Vec::new(),
            scroll_bars: ScrollBars::default(),
            pane_sizes: Vec::new(),
            docks: Vec::new(),
            next_pane_window: 0,
            dock_seats: Vec::new(),
            toolbar_cuts: Vec::new(),
            toolbar_seats: Vec::new(),
            toolbar_lists: Vec::new(),
            dock_bars: Vec::new(),
            bar_lights_in: None,
            drop_mark: None,
            focus_reset_pending: false,
            last_seat: Vec::new(),
            // GP33: each driven slot's fraction at rest starts at the
            // baked value; drivers move it.
            auto_rest: page.drivers.iter().filter(|d| d.state == NO_STR).map(|d| (d.node, baked_frac(page, d.node))).collect(),
            auto_glides: Vec::new(),
            zooms: Default::default(),
            are_drop_downs_due: !page.drop_downs.is_empty(),
            radio_choice: page.nodes.iter().map(|n| if n.kind == Kind::Radio { n.choice } else { NO_CHOICE }).collect(),
            toggle: page.nodes.iter().map(|n| n.kind == Kind::Toggle).collect(),
            knobs: page.node_ids().filter(|n| draws_own_knob(page, *n)).collect(),
            has_image: page.nodes.iter().any(|node| node.kind == Kind::Image),
            instant_flips: Vec::new(),
            pending_settle: None,
            // No allocation on a page with no such control: an empty
            // list collects into an empty `Vec`.
            widget_poses: page.widget_arrangements.iter().map(|c| WidgetPose { root: c.root, arrangement: c.start, first: c.first, count: c.count }).collect(),
            instant_widget_flips: Vec::new(),
            glide_widget_rules: Vec::new(),
            hears_settled_arrangements: page.intern_lookup("arrangement_settled") != NO_STR,
            settles_owed: Vec::new(),
            document_events_owed: Vec::new(),
            forced_states: Vec::new(),
            dirty: true,
            is_root_posed_by_host: false,
            locale: None,
            safe: EdgesEpx::ZERO,
            epx_per_dp: crate::units::EpxPerDp::ONE,
            shows_ads: false,
            writes: Vec::new(),
            is_text_styled_by_code: false,
            is_touch_margin_written_by_code: false,
            changes: Vec::new(),
            pending_change_dt: 0.0,
            glide_late: 0.0,
            tweens: Vec::new(),
            prop_standing: Vec::new(),
            instant_props: Vec::new(),
            instant_rows: Vec::new(),
            held: Vec::new(),
            prop_anim: Vec::new(),
            held_props: Vec::new(),
            value_follow: Vec::new(),
            select_follow: Vec::new(),
            tab_picks: Vec::new(),
            tab_reveal: Vec::new(),
            layout_follow: LayoutFollow::of_page(page),
            follow_text: String::new(),
            shown: vec![Motion::IDENTITY; page.nodes.len()],
            players: Vec::new(),
            picture_motion_ends: None,
            are_picture_motion_ends_new: false,
            picture_accessibility_names: Vec::new(),
            state_anims: Vec::new(),
            finished: Vec::new(),
            spare_players: Vec::new(),
            ended_players: Vec::new(),
            play_live: Vec::new(),
            entrance_nodes: Vec::new(),
            pools: Vec::new(),
            arrangement_count: page.arrangements.len(),
            customs: Vec::new(),
            list_sel: Vec::new(),
            tree_open: Vec::new(),
            is_tree_stale: false,
            has_windows: false,
            kept_nodes: Vec::new(),
            keyboard_node: None,
            menu: None,
            lost_presses: Vec::new(),
            is_mouse_over: false,
            is_hover_owed: false,
            row_reveals: Vec::new(),
            rows_given: Vec::new(),
            tree_levels: Vec::new(),
            tree_rows: Vec::new(),
            tree_written: (0..page.nodes.len())
                .map(|at| page.node_in_order(at))
                .filter(|row| page.nodes[*row].kind == Kind::TreeItem && page.nodes[*row].name != NO_STR)
                .filter_map(|row| {
                    let tree: NodeId = page.declared_parent(row);
                    (tree != NO_NODE && page.nodes[tree].kind == Kind::Tree).then(|| (row, tree, written_row_key(page.str(page.nodes[row].name))))
                })
                .collect(),
            vis_seen: Vec::new(),
            caret: None,
            focused_link: None,
            selection: None,
            composed: None,
            sel_handles: false,
            edit_bar: None,
            motion: vec![Motion::IDENTITY; page.nodes.len()],
            owned_text: vec![NO_STR; page.nodes.len()],
            owned_rich: Vec::new(),
            theme_texts: Vec::new(),
            theme_writes: 0,
            sentence_words: 0,
            file_texts_words: u64::MAX,
            sentences_built: Vec::new(),
            sentences_checked: u64::MAX,
            run_formats: Vec::new(),
            styled_variant: NO_STR,
            styled_accent: None,
            run_fonts: Vec::new(),
            styled_files: Vec::new(),
            tap_scratch: Vec::new(),
            tap_key: None,
            link_labels: Vec::new(),
            rich_writes: 0,
            markdown_sources: Vec::new(),
            text_placed: Vec::new(),
            #[cfg(feature = "markdown")]
            task_spots: Vec::new(),
            #[cfg(feature = "markdown")]
            tasks_owed: Vec::new(),
            is_text_placed_moved: false,
            have_template_boxes_changed: false,
            #[cfg(feature = "markdown")]
            markdown_words: 0,
            #[cfg(feature = "markdown")]
            markdown_blocks: crate::blocks::Blocks::new(),
            #[cfg(feature = "markdown")]
            markdown_rich: RichText::new(),
            document_sources: Vec::new(),
            document_scratch: RichText::new(),
            pictures_serial: 0,
            scroll_shifts: Vec::new(),
            resolved: Resolved::default(),
            retained: Retained::new(page),
            static_node: static_nodes(page, 0),
            written: vec![false; page.nodes.len()],
            static_mask_on: true,
            static_look: DeclaredLook::default(),
            resolve_changes: ResolveChanges { serial: first_serial(), ..ResolveChanges::default() },
            pending_rewrites: Vec::new(),
            retained_layout: LayoutCache::default(),
            retained_draw: DrawCache::default(),
            command_surfaces: Vec::new(),
            command_surfaces_for: usize::MAX,
            inputs: Vec::new(),
            inputs_for: usize::MAX,
            surface_asks: Vec::new(),
            capture_surfaces: Vec::new(),
            mouse_capture: None,
            has_two_mouse_captures: false,
            glide_start: None,
            glide_node_rules: Vec::new(),
            rect_tweens: Vec::new(),
            last_rects: Vec::new(),
            raised: Vec::new(),
            pulses: Vec::new(),
            tilts: Vec::new(),
            page_transition_picked: NO_STR,
            pending_page_slot: None,
            page_slot_anims: Vec::new(),
            page_slot_lanes: Vec::new(),
            page_slot_props: Vec::new(),
            page_items_mirrored: Vec::new(),
            page_shared_picked: None,
            page_shared_flown: Vec::new(),
            pending_page_flights: None,
            page_shared_lifted: Vec::new(),
            page_shared_from: Vec::new(),
            page_shared_arrivals: Vec::new(),
            are_page_shared_arrivals_ready: false,
            page_shared_flight: NO_STR,
            page_shared_skip: Vec::new(),
            motion_settings: MotionSettings::default(),
            page_transition_tuning: crate::anim::PageTransitionTuning::default(),
            os_motion: OsMotion::Full,
            anims_waiting_for_motion: Vec::new(),
            page_slot_plays: 0,
            page_strip_play: None,
            page_writes_brightness: writes_brightness,
            page_writes_letter_spacing: writes_letter_spacing,
            page_writes_outline_thickness: writes_outline_thickness,
            page_items: Vec::new(),
        };
        // A List with a template a layout shows the template of the
        // layout its block writes from the first look, on every road
        // (`resolve` reads the states as they stand). That state is where
        // the page starts: no flip, so nothing is left in `changes`.
        if !rt.layout_follow.is_empty() {
            rt.follow_layouts(page);
            rt.changes.clear();
        }
        // The tab a Tabs starts on is drawn over its neighbours from the
        // first frame, as a picked tab is.
        for (index, node) in page.nodes.iter().enumerate() {
            if node.kind == Kind::Tab && node.initial_states & SELECTED != 0 {
                rt.raised.push((NodeId::from_index(index), 1));
            }
        }
        // The rows a Tree's file writes out are folded from the first
        // look: no row is open yet, so the rows of the first level show
        // and no other. That is where the page starts: no flip.
        if !rt.tree_written.is_empty() {
            rt.fold_trees(page);
            rt.changes.clear();
        }
        if !page.docks.is_empty() {
            rt.make_docks(page);
            rt.changes.clear();
        }
        // Every tool in its Toolbar's row, the "…" buttons away, until a
        // layout cuts a row (`settle_toolbars`).
        if !page.toolbar_mores.is_empty() {
            rt.seat_toolbars(page);
        }
        if !page.document_texts.is_empty() {
            rt.take_file_texts(page);
            rt.file_texts_words = u64::MAX;
        }
        rt
    }

    /// A runtime for `new_page` — a fresh compile of this page's source
    /// that declares the same node list (`reload::same_shape`), or one whose
    /// nodes got this page's numbers (`crate::reshape`) — carrying
    /// THIS runtime's state, so a hot reload lands on the same screen in
    /// the same state: the locale and safe insets, every scroll offset,
    /// every node's state bits, the theme variant and screen words, the
    /// arrangement, every raised control state, every code write
    /// (`writes`), and the rows of every repeat with a List's selection.
    ///
    /// The rows are made again on `new_page` in the order they were first
    /// made, so every row node keeps its number: a row node the code
    /// remembered, and what it wrote on one, still lands on that row. A
    /// keyed row is filled again from the item it held, through the
    /// file's new row, so an edit of the row shows at once; what the
    /// item wrote on the row before is not carried.
    ///
    /// Strings the carried values hold index the OLD page's pool and are
    /// re-interned into the new one; a write whose value indexes the old
    /// page's value pool (`VList`, `VCall`) cannot move and is dropped.
    ///
    /// Every field is named below on purpose: a field added to `Runtime`
    /// does not compile until it is listed as carried or as reset, so a
    /// reload never silently forgets a new piece of state.
    ///
    /// Gotcha: the texts code wrote on Documents and Markdown on Labels stay
    /// in this runtime, as a long one is moved and not copied: `reload::swap`
    /// brings them too.
    ///
    /// Returns `Err` when the rows cannot be carried: the file's row
    /// holds other nodes than the rows on screen, its repeat keys rows
    /// another way, or an item on screen cannot fill the new row (a field
    /// it lacks, or one of another type). `new_page` is then half made
    /// and the caller drops it; this runtime is untouched.
    pub fn carried_to(&self, old_page: &Page, new_page: &mut Page) -> Result<Runtime, Why> {
        self.carried_by(old_page, new_page, &mut NewNumbers::same())
    }

    /// `carried_to`, onto a page whose nodes have other numbers: `numbers`
    /// says them, and learns the rows' here.
    ///
    /// With other numbers nothing is refused, as the program's code is new
    /// too: what the new page has no place for stays behind, and rows that do
    /// not fit it are left for the code to give again.
    pub(crate) fn carried_by(&self, old_page: &Page, new_page: &mut Page, numbers: &mut NewNumbers) -> Result<Runtime, Why> {
        let Runtime {
            // Carried: what the user and the code-behind put here.
            arrangement,
            variant,
            screen,
            // Reset — the new page's strings are looked up again.
            screen_asked: _,
            states,
            scroll,
            locale,
            safe,
            epx_per_dp,
            shows_ads,
            is_root_posed_by_host,
            writes,
            // Reset: a carried write of `bold=` or `italic=` sets it again.
            is_text_styled_by_code: _,
            // Reset as well: a carried write of a touch margin sets it again.
            is_touch_margin_written_by_code: _,
            customs,
            forced_states,
            widget_poses,
            pools,
            list_sel,
            tree_open,
            // Reset: the rows are folded again below.
            is_tree_stale: _,
            has_windows: _,
            kept_nodes: _,
            keyboard_node: _,
            // Closed below.
            menu,
            lost_presses: _,
            is_mouse_over: _,
            is_hover_owed: _,
            row_reveals: _,
            rows_given: _,
            tree_levels: _,
            tree_rows: _,
            tree_written: _,
            // Reset — rebuilt from the new page by `new`.
            arrangement_count: _,
            radio_choice: _,
            are_drop_downs_due: _,
            toggle: _,
            knobs: _,
            has_image: _,
            auto_rest: _,
            owned_text: _,
            owned_rich: _,
            // Carried after the new runtime is made: written again into
            // the new page's own values.
            theme_texts: _,
            theme_writes: _,
            sentence_words: _,
            // Reset: the file's texts are taken again, in the carried language.
            file_texts_words: _,
            // Reset — derived again by the next resolve, layout and draw.
            sentences_built: _,
            sentences_checked: _,
            styled_variant: _,
            styled_accent: _,
            run_formats: _,
            run_fonts: _,
            styled_files: _,
            tap_scratch: _,
            tap_key: _,
            link_labels: _,
            rich_writes: _,
            // Moved with the Documents' texts (`take_texts`).
            markdown_sources: _,
            // The new page holds none of the old one's Checks: a text
            // code writes again makes its own.
            text_placed: _,
            #[cfg(feature = "markdown")]
            task_spots: _,
            #[cfg(feature = "markdown")]
            tasks_owed: _,
            is_text_placed_moved: _,
            have_template_boxes_changed: _,
            #[cfg(feature = "markdown")]
            markdown_words: _,
            #[cfg(feature = "markdown")]
            markdown_blocks: _,
            #[cfg(feature = "markdown")]
            markdown_rich: _,
            // Moved after the new page is known to take this one's place
            // (`take_texts`).
            document_sources: _,
            document_scratch: _,
            pictures_serial: _,
            scroll_shifts: _,
            dirty: _,
            last_seat: _,
            resolved: _,
            retained: _,
            retained_layout: _,
            retained_draw: _,
            static_node: _,
            static_look: _,
            static_mask_on: _,
            written: _,
            resolve_changes: _,
            pending_rewrites: _,
            command_surfaces: _,
            command_surfaces_for: _,
            inputs: _,
            inputs_for: _,
            surface_asks: _,
            capture_surfaces: _,
            mouse_capture: _,
            has_two_mouse_captures: _,
            shown: _,
            last_rects: _,
            vis_seen: _,
            prop_standing: _,
            // Reset — motion and gestures in flight end with the old page.
            changes: _,
            pending_change_dt: _,
            glide_late: _,
            tweens: _,
            instant_props: _,
            instant_rows: _,
            players: _,
            // Reset too: the new page's file says its transition, and its
            // code picks another again if it wants one.
            page_transition_picked: _,
            pending_page_slot: _,
            page_slot_anims: _,
            page_slot_lanes: _,
            page_slot_props: _,
            page_slot_plays: _,
            // The strips are of the page as it was.
            page_strip_play: _,
            // Of the new page, asked as its runtime was made.
            page_writes_brightness: _,
            page_writes_letter_spacing: _,
            page_writes_outline_thickness: _,
            page_items_mirrored: _,
            // Reset: a flight is between two pages as they were.
            page_shared_picked: _,
            page_shared_flown: _,
            pending_page_flights: _,
            page_shared_lifted: _,
            page_shared_from: _,
            page_shared_arrivals: _,
            are_page_shared_arrivals_ready: _,
            page_shared_flight: _,
            page_shared_skip: _,
            anims_waiting_for_motion: _,
            page_items: _,
            // Carried: the program's, not the page's.
            motion_settings,
            page_transition_tuning,
            os_motion,
            motion: _,
            held: _,
            prop_anim: _,
            held_props: _,
            value_follow: _,
            select_follow: _,
            tab_picks,
            // Reset: the carried picks are shown where they were.
            tab_reveal: _,
            // Reset — made from the new page by `new`.
            layout_follow: _,
            follow_text: _,
            state_anims: _,
            // Carried: the host's pictures are the same ones.
            picture_motion_ends,
            are_picture_motion_ends_new: _,
            picture_accessibility_names,
            finished: _,
            spare_players: _,
            ended_players: _,
            play_live: _,
            entrance_nodes: _,
            pulses: _,
            tilts: _,
            glide_start: _,
            glide_node_rules: _,
            rect_tweens: _,
            instant_flips: _,
            instant_widget_flips: _,
            glide_widget_rules: _,
            hears_settled_arrangements: _,
            settles_owed: _,
            document_events_owed: _,
            pending_settle: _,
            scroll_clamp_pending: _,
            rows_changed: _,
            // Reset: the first resolve finds them by their offsets.
            scrolled_boxes: _,
            moving_scrolls: _,
            scroll_bars: _,
            pane_sizes,
            docks,
            next_pane_window,
            // Reset: placed again by the next frame.
            dock_seats: _,
            toolbar_cuts: _,
            toolbar_seats: _,
            toolbar_lists: _,
            dock_bars: _,
            bar_lights_in: _,
            drop_mark: _,
            focus_reset_pending: _,
            auto_glides: _,
            // Reset: found in the new page, and each at its zoom at once.
            zooms: _,
            raised: _,
            // Reset — not carried (the D113 limits): the focused Input's
            // caret, selection and edit bar.
            caret: _,
            focused_link: _,
            selection: _,
            composed: _,
            sel_handles: _,
            edit_bar: _,
        } = self;
        let mut rt = Runtime::new(new_page);
        // The rows first: the tables below are as long as the node list,
        // rows included.
        let carried_pools: Vec<CarriedPool<'_>> = rt.remake_rows(old_page, new_page, pools, numbers)?;
        let numbers: &NewNumbers = numbers;
        rt.set_locale(locale.clone());
        rt.safe = *safe;
        rt.epx_per_dp = *epx_per_dp;
        rt.shows_ads = *shows_ads;
        rt.is_root_posed_by_host = *is_root_posed_by_host;
        rt.picture_motion_ends = picture_motion_ends.clone();
        rt.picture_accessibility_names = picture_accessibility_names.clone();
        rt.motion_settings = *motion_settings;
        rt.page_transition_tuning = *page_transition_tuning;
        rt.os_motion = *os_motion;
        // A node the file gained starts as the file says.
        if numbers.are_same() {
            rt.scroll[..scroll.len()].copy_from_slice(scroll);
            rt.states[..states.len()].copy_from_slice(states);
        } else {
            for (at, (scroll, states)) in scroll.iter().zip(states).enumerate() {
                let Some(node) = numbers.of(NodeId::from_index(at)) else { continue };
                rt.scroll[node.index()] = *scroll;
                rt.states[node.index()] = *states;
            }
            rt.let_new_nodes_give_way(new_page, numbers);
        }
        // After the states: an item may set one (`selected=$item.done`).
        rt.refill_rows(new_page, &carried_pools)?;
        rt.variant = reintern(old_page, new_page, *variant);
        rt.set_accent(new_page, old_page.accent);
        rt.screen = screen.iter().map(|s| reintern(old_page, new_page, *s)).collect();
        rt.customs = customs.iter().filter_map(|(node, state)| Some((numbers.of(*node)?, reintern(old_page, new_page, *state)))).collect();
        rt.forced_states = forced_states.clone();
        numbers.follow_in(&mut rt.forced_states, |(node, _)| node);
        // By its place, which the program's code knows it by; new code may have
        // others before it.
        let place: Option<usize> = if numbers.are_same() {
            Some(arrangement.index()).filter(|at| *at < new_page.arrangements.len())
        } else {
            old_page.arrangements.get(arrangement.index()).and_then(|name| new_page.arrangements.iter().position(|new| new_page.str(*new) == old_page.str(*name)))
        };
        if let Some(place) = place {
            rt.go_instant_id(ArrangementId::from_index(place));
        }
        // A control code or a tap moved keeps its arrangement, by its
        // place among the ones its widget declares; `go_in_instant_id`
        // refuses a place the new file no longer has. One still where its
        // placement line started it takes the new line's start (`new` put
        // it there), so an edited `arrangement=` shows at once.
        for pose in widget_poses {
            let old_start: ArrangementId = old_page.widget_arrangements_of(pose.root).map_or(BASE, |c| c.start);
            if pose.arrangement != old_start && let Some(root) = numbers.of(pose.root) {
                rt.go_in_instant_id(root, self.arrangement_in_id(pose.root));
            }
        }
        // What the items wrote on the old rows: `refill_rows` wrote it
        // again through the new file's row, so the old copy stays behind.
        let mut from_items: std::collections::HashSet<(NodeId, PropKey)> = std::collections::HashSet::new();
        for pool in pools {
            let Some(info) = old_page.repeats.iter().find(|r| r.node == pool.repeat).filter(|r| r.keyed) else { continue };
            let (s0, sc) = info.sites;
            for root in &pool.slots {
                for si in s0..s0 + sc {
                    let site: BindSite = old_page.bind_sites[si as usize];
                    let node: NodeId = root.offset(site.node_off);
                    from_items.insert((node, old_page.props[(old_page.nodes[node].props.0 + site.prop_off) as usize].key));
                }
            }
        }
        // A row's Menu reads its item again when it opens.
        for info in &old_page.menus {
            for site in &old_page.bind_sites[info.sites.0 as usize..(info.sites.0 + info.sites.1) as usize] {
                let node: NodeId = info.menu.offset(site.node_off);
                from_items.insert((node, old_page.props[(old_page.nodes[node].props.0 + site.prop_off) as usize].key));
            }
        }
        // A page value code wrote: the new page's own entry is written
        // again, while it still has one.
        for (name, slot) in &self.theme_texts {
            let name: StrId = reintern(old_page, new_page, *name);
            if new_page.theme.iter().any(|entry| entry.name == name) {
                rt.set_theme_text_by_id(new_page, name, old_page.str(*slot));
            }
        }
        for (node, prop) in writes {
            if from_items.contains(&(*node, prop.key)) {
                continue;
            }
            let Some(node) = numbers.of(*node) else { continue };
            if let Value::VRich(rich) = prop.value {
                rt.set_rich(new_page, node, old_page.rich(rich));
                continue;
            }
            let value = match prop.value {
                Value::VText { text, key } => Value::VText { text: reintern(old_page, new_page, text), key },
                Value::VIdent(s) => Value::VIdent(reintern(old_page, new_page, s)),
                Value::VRef { name, opacity } => Value::VRef { name: reintern(old_page, new_page, name), opacity },
                Value::VList(..) | Value::VCall { .. } => continue,
                other => other,
            };
            // A font key code wrote is a font key of the new page too.
            if let (PropKey::Font, Value::VText { text, .. } | Value::VIdent(text)) = (prop.key, value) {
                new_page.note_font(text);
            }
            rt.set_prop_raw_instant(node, prop.key, value);
        }
        // The writes and states above hold an open Menu's: it closes.
        if let Some(opened) = menu {
            rt.menu = opened.renumbered(numbers);
            rt.close_menu();
            rt.menu = None;
            if let Some(host) = numbers.of(opened.host) {
                rt.set_state(host, MENU_OPENED, false);
            }
        }
        rt.pane_sizes = pane_sizes.clone();
        numbers.follow_in(&mut rt.pane_sizes, |(pane, _)| pane);
        // A node that is gone from the file left its number to nobody.
        let still_there = |node: NodeId| -> Option<NodeId> { numbers.of(node).filter(|new| new_page.nodes[*new].kind == old_page.nodes[node].kind) };
        rt.list_sel = list_sel.iter().filter_map(|(list, keys)| Some((still_there(*list)?, keys.clone()))).collect();
        // A Tree keeps its open rows; the next `tick` folds the rows by
        // them (the states above hold each row's side already).
        rt.tree_open = tree_open.clone();
        numbers.follow_in(&mut rt.tree_open, |(tree, _)| tree);
        rt.is_tree_stale = true;
        // A List that makes rows for the items in view keeps the picked
        // side of each item beside it: read from the keys again.
        for at in 0..rt.list_sel.len() {
            let list: NodeId = rt.list_sel[at].0;
            if rt.window_pool(new_page, list).is_some() {
                rt.apply_selected(new_page, list);
            }
        }
        if rt.has_windows {
            rt.fold_trees(new_page);
        }
        // A Tabs keeps its pick, and the picked tab its place on top:
        // rows keep their numbers, and the states above hold the pick.
        rt.tab_picks = tab_picks.iter().filter_map(|pick| pick.renumbered(new_page, still_there(pick.tabs)?, numbers)).collect();
        rt.raised.retain(|(node, _)| new_page.nodes[*node].kind != Kind::Tab);
        for pick in &rt.tab_picks {
            if pick.row != NO_NODE && pick.row.index() < new_page.nodes.len() {
                rt.raised.push((pick.row, 1));
            }
        }
        // A pane window made after the reload gets a number none had.
        rt.next_pane_window = *next_pane_window;
        if !numbers.are_same() {
            rt.carry_docks_by_name(new_page, self, old_page, numbers);
        } else if !docks.is_empty() {
            rt.carry_docks(new_page, docks);
        }
        rt.dirty = true;
        Ok(rt)
    }

    /// Moves the texts code wrote on the Documents of `old_page` and as
    /// Markdown on its Labels, with what the person typed in them, to `page`,
    /// which takes its place, from `old`, its runtime.
    ///
    /// Needed because code writes such a text once, when it has it: a file that
    /// was open showed nothing after a save of any `.gogo` file its page uses.
    ///
    /// A Document's laid-out blocks move along: its text is neither read nor
    /// laid out again, but where the file gave it another look, and what is at
    /// the top of its view stays there.
    ///
    /// A row whose item has another text now keeps the item's.
    pub(crate) fn take_texts(&mut self, page: &mut Page, old: &mut Runtime, old_page: &mut Page, numbers: &NewNumbers) {
        let place_of = |page: &Page, node: NodeId, kind: Kind| -> Option<NodeId> { numbers.of(node).filter(|new| page.nodes.get(new.index()).is_some_and(|node| node.kind == kind)) };
        let mut views: Vec<crate::document::DocumentView> = std::mem::take(&mut old_page.documents);
        for mut kept in std::mem::take(&mut old.document_sources) {
            let view: Option<crate::document::DocumentView> = views.iter().position(|view| view.node == kept.node).map(|at| views.swap_remove(at));
            let Some(node) = place_of(page, kept.node, Kind::Document) else { continue };
            let is_from_file: bool = kept.is_from_file && kept.edit.is_none();
            match self.document_sources.iter().position(|new| new.node == node) {
                Some(at) => {
                    let new: DocumentSource = self.document_sources.swap_remove(at);
                    if is_from_file {
                        // The file's own words, as it has them now: what is at the
                        // top of the view stays there.
                        if !kept.is_same(new.text(), new.is_markdown, new.syntax, None) {
                            kept.source = new.source;
                            kept.wrote(new.is_markdown, new.syntax, None, None);
                            kept.is_from_file = true;
                        }
                    } else if !new.is_from_file && !kept.is_same(new.text(), new.is_markdown, new.syntax, new.folder.as_deref()) {
                        self.document_sources.push(new);
                        continue;
                    }
                }
                // The file has no text for it any more.
                None if is_from_file => continue,
                None => {}
            }
            kept.node = node;
            match view {
                Some(view) => {
                    let font: StrId = reintern(old_page, page, view.rows_look().0);
                    page.documents.push(view.moved_to(node, font));
                }
                // Not shown yet.
                None => kept.is_owed = true,
            }
            #[cfg(feature = "markdown")]
            if kept.is_markdown {
                self.owe_tasks(node);
            }
            self.document_sources.push(kept);
        }
        #[cfg(feature = "markdown")]
        for mut kept in std::mem::take(&mut old.markdown_sources) {
            let Some(label) = place_of(page, kept.label, Kind::Label) else { continue };
            if self.markdown_sources.iter().any(|of_item| of_item.label == label) {
                continue;
            }
            (kept.label, kept.is_owed) = (label, true);
            self.owe_tasks(label);
            self.markdown_sources.push(kept);
        }
        self.dirty = true;
    }

    /// Turns off what the file says at first of a node `page` gained, where a
    /// node from before (`numbers`) has it already: of the radios of a choice
    /// and the tabs of a Tabs one is picked, and that one is the person's.
    fn let_new_nodes_give_way(&mut self, page: &Page, numbers: &NewNumbers) {
        let mut is_from_before: Vec<bool> = vec![false; self.states.len()];
        for new in (0..numbers.len()).filter_map(|old| numbers.of(NodeId::from_index(old))) {
            is_from_before[new.index()] = true;
        }
        let is_picked = |rt: &Runtime, node: NodeId| -> bool { rt.states[node.index()] & SELECTED != 0 };
        let group_of = |node: NodeId| -> Option<(Kind, NodeId, u16)> {
            match page.nodes[node].kind {
                Kind::Radio if page.nodes[node].choice != NO_CHOICE => Some((Kind::Radio, NO_NODE, page.nodes[node].choice)),
                Kind::Tab => Some((Kind::Tab, page.node_and_around(node).find(|at| page.nodes[*at].kind == Kind::Tabs)?, NO_CHOICE)),
                _ => None,
            }
        };
        let picked: Vec<NodeId> = (0..page.nodes.len()).map(NodeId::from_index).filter(|node| is_picked(self, *node) && group_of(*node).is_some()).collect();
        for node in picked.iter().filter(|node| !is_from_before[node.index()]) {
            if picked.iter().any(|other| is_from_before[other.index()] && group_of(*other) == group_of(*node)) {
                self.states[node.index()] &= !SELECTED;
            }
        }
    }

    /// Makes the rows of `pools` (another runtime's, over `old_page`) again
    /// on `new_page`, in the order they were first made.
    ///
    /// Needed because a row is a copy of its repeat's row node, appended
    /// to the node list when the row was first shown: made again in the
    /// same order from a row of the same size, every row lands on the
    /// number it had, and the host's code may go on using the row nodes
    /// it knows.
    ///
    /// Returns `Err` when that does not hold: a repeat keys its rows
    /// another way, or its row holds other nodes than before. With other
    /// `numbers` such a repeat has no rows, and those of the others land after
    /// the page's nodes: `numbers` learns them.
    fn remake_rows<'a>(&mut self, old_page: &Page, new_page: &mut Page, pools: &'a [Pool], numbers: &mut NewNumbers) -> Result<Vec<CarriedPool<'a>>, Why> {
        if !numbers.are_same() {
            let carried: Vec<CarriedPool<'a>> = self.remake_fitting_rows(old_page, new_page, pools, numbers);
            self.know_rows_made_again(new_page);
            return Ok(carried);
        }
        let name_of = |repeat: NodeId| -> String { old_page.str(old_page.nodes[repeat].name).to_string() };
        let by = |page: &Page, info: &RepeatInfo| -> Option<String> { (info.by != NO_STR).then(|| page.str(info.by).to_string()) };
        let mut made: Vec<(NodeId, usize)> = Vec::new();
        let mut carried: Vec<CarriedPool<'a>> = Vec::new();
        for pool in pools {
            let (was, is) = (old_page.repeats.iter().find(|r| r.node == pool.repeat), new_page.repeats.iter().find(|r| r.node == pool.repeat));
            // The rows of a Document's `template` that is gone, or holds other
            // boxes now: no code knows them, and the next frame makes new ones
            // (`seat_template_rows`).
            let is_in_text: bool = old_page.text_templates.iter().any(|template| template.repeat == pool.repeat);
            if is_in_text && was.map(|was| was.template) != is.map(|is| is.template) {
                continue;
            }
            let (Some(was), Some(is)) = (was, is) else {
                return Err(Why::Shape(ShapeChange::Row { repeat: name_of(pool.repeat) }));
            };
            if was.keyed != is.keyed || by(old_page, was) != by(new_page, is) {
                return Err(Why::Shape(ShapeChange::RowKey { repeat: name_of(pool.repeat) }));
            }
            if was.is_windowed != is.is_windowed {
                return Err(Why::Shape(ShapeChange::RowHeight { repeat: name_of(pool.repeat) }));
            }
            // The same order of repeats as before: the rows of a List
            // with several repeats are listed in it (`list_rows`).
            let at: usize = self.pool_of(new_page, pool.repeat);
            made.extend(pool.slots.iter().map(|root| (*root, carried.len())));
            carried.push(CarriedPool { from: pool, to: at, was: *was, is: *is });
        }
        made.sort_unstable();
        for (root, at) in made {
            let CarriedPool { to, is, .. } = carried[at];
            new_page.land_next_row_at(root);
            self.grow_pool(new_page, to, &is);
            if self.pools[to].slots.last() != Some(&root) {
                return Err(Why::Shape(ShapeChange::Row { repeat: name_of(is.node) }));
            }
        }
        if new_page.is_reshaped() {
            // Its templates were compared before (`reshape::numbered_as`).
            self.know_rows_made_again(new_page);
            return Ok(carried);
        }
        if new_page.nodes.len() != old_page.nodes.len() {
            return Err(Why::Shape(ShapeChange::Count { old: old_page.nodes.len(), new: new_page.nodes.len() }));
        }
        match first_changed_node(old_page, new_page, new_page.file_node_count(), new_page.nodes.len()) {
            Some(change) => Err(Why::Shape(change)),
            None => Ok(carried),
        }
    }

    /// Makes this runtime anew over a page whose rows filled free places among
    /// the nodes it was made over: it then knows them as it would any other.
    /// Nothing on a page with the nodes it was built with.
    fn know_rows_made_again(&mut self, page: &mut Page) {
        if page.is_reshaped() {
            page.sort_instances();
            let pools: Vec<Pool> = std::mem::take(&mut self.pools);
            *self = Runtime::new(page);
            self.pools = pools;
        }
    }

    /// `remake_rows` with other `numbers`: the rows of the repeats that can
    /// show them. A row whose template is what it was keeps its place, when the
    /// page left it free.
    fn remake_fitting_rows<'a>(&mut self, old_page: &Page, new_page: &mut Page, pools: &'a [Pool], numbers: &mut NewNumbers) -> Vec<CarriedPool<'a>> {
        let mut carried: Vec<CarriedPool<'a>> = Vec::new();
        let mut made: Vec<(NodeId, usize)> = Vec::new();
        for from in pools {
            // A Dock makes its boxes again (`carry_docks_by_name`).
            if old_page.docks.iter().any(|dock| dock.pools().contains(&from.repeat)) {
                continue;
            }
            let Some(was) = old_page.repeats.iter().find(|r| r.node == from.repeat) else { continue };
            let Some(is) = numbers.of(from.repeat).and_then(|repeat| new_page.repeats.iter().find(|r| r.node == repeat)).copied() else { continue };
            let is_keyed_alike: bool = was.keyed == is.keyed && was.is_windowed == is.is_windowed && old_page.str(was.by) == new_page.str(is.by);
            let mut items = from.keyed.iter().flatten().map(|(_, item)| item).chain(from.window.iter().flat_map(|window| window.items.iter().map(|item| &item.item)));
            if !is_keyed_alike || items.any(|item| item_refusal(new_page, &is, item).is_some()) {
                continue;
            }
            let to: usize = self.pool_of(new_page, is.node);
            made.extend(from.slots.iter().map(|root| (*root, carried.len())));
            carried.push(CarriedPool { from, to, was: *was, is });
        }
        made.sort_unstable();
        for (root, at) in made {
            let CarriedPool { to, was, is, .. } = carried[at];
            let is_same_row: bool = row_nodes(old_page, was.template).len() == row_nodes(new_page, is.template).len() && row_nodes(old_page, was.template).all(|node| numbers.of(NodeId::from_index(node)).is_some_and(|new| new.index() == node));
            if is_same_row && new_page.has_place_for_row(root, row_nodes(old_page, was.template).len()) {
                new_page.land_next_row_at(root);
            }
            self.grow_pool(new_page, to, &is);
            let new_root: NodeId = *self.pools[to].slots.last().expect("a row was made");
            for (at, node) in row_nodes(old_page, was.template).enumerate() {
                if let Some(of_template) = numbers.of(NodeId::from_index(node)) {
                    numbers.note(root.offset(at as u32), new_root.offset((of_template.index() - is.template.index()) as u32));
                }
            }
        }
        carried
    }

    /// Shows the rows `pools` showed and fills every keyed row again from
    /// the item it held, through `new_page`'s row.
    ///
    /// Needed so an edit of a row's bindings (`text=$item.title` changed
    /// to `text=$item.note`) shows on the rows already on screen, without
    /// the host handing its items over again.
    ///
    /// Returns `Err` with the message `set_items` gives when an item
    /// cannot fill the new row.
    fn refill_rows(&mut self, new_page: &mut Page, pools: &[CarriedPool<'_>]) -> Result<(), Why> {
        for &CarriedPool { from: pool, to: pi, is: info, .. } in pools {
            self.pools[pi].live.clone_from(&pool.live);
            self.pools[pi].window.clone_from(&pool.window);
            for (slot, kept) in pool.keyed.iter().enumerate() {
                let Some((_, item)) = kept else { continue };
                if let Some(why) = item_refusal(new_page, &info, item) {
                    let shown: usize = pool.live.iter().position(|s| *s as usize == slot).unwrap_or(slot);
                    return Err(Why::Items(format!("G9101: repeat `{}` cannot show its rows through the file's new row — the item template failed for item {shown}: {why}", new_page.str(new_page.nodes[info.node].name))));
                }
                self.bind_slot(new_page, pi, slot as u32, &info, item);
            }
            self.read_window_again(new_page, pi, &info)?;
        }
        // What the items wrote lands at once, like the code's own writes
        // (`set_prop_instant`): a reload slides nothing.
        for i in 0..self.writes.len() {
            let (node, prop) = self.writes[i];
            self.instant_props.push((node, prop.key, prop.value));
        }
        Ok(())
    }

    /// Reads the items of a windowed repeat again, through `page`'s row: a
    /// saved file may say other heights, or other templates.
    ///
    /// Needed after a hot reload. Returns `Err` with the message
    /// `set_items` gives when an item fits the new file no more.
    fn read_window_again(&mut self, page: &Page, pi: usize, info: &RepeatInfo) -> Result<(), Why> {
        let Some(window) = &self.pools[pi].window else { return Ok(()) };
        let items: Vec<Item> = window.items.iter().map(|item| item.item.clone()).collect();
        for (at, item) in items.iter().enumerate() {
            if let Some(why) = item_refusal(page, info, item) {
                return Err(Why::Items(format!("G9101: repeat `{}` cannot show its rows through the file's new row — the item template failed for item {at}: {why}", page.str(page.nodes[info.node].name))));
            }
        }
        let mut order: Vec<u64> = (0..items.len() as u64).collect();
        order.sort_unstable_by(|a, b| key_order(&window.items[*a as usize].key, &window.items[*b as usize].key));
        self.pools[pi].by_key = order;
        self.take_window_items(page, pi, info, &items);
        Ok(())
    }

    /// Something is moving: keep redrawing.
    pub fn animating(&self) -> bool {
        !self.tweens.is_empty() || !self.players.is_empty() || !self.rect_tweens.is_empty() || !self.auto_glides.is_empty() || !self.pulses.is_empty() || self.tilts.iter().any(|tilt| tilt.let_go_for_sec.is_some())
    }

    /// Starts a press surface's `tap_pulse` feedback: the WP turnstile
    /// swing (user call 2026-09-05 — the name stays `tap_pulse`, the
    /// motion is a turnstile, not the shipped scale pulse). The box swings
    /// about its LEFT edge like a door: out to `TAP_PULSE_ANGLE_DEG` over
    /// `TAP_PULSE_OUT_SEC` (quad out), back to flat over `TAP_PULSE_BACK_SEC`
    /// (back out, amplitude 0.5) — the shipped `Fx.TapPulse` timings and
    /// easings on the angle instead of a uniform scale. Drawn in 3D
    /// (user call 2026-09-06: WP7's turnstile has perspective): the angle
    /// rides the `swing` motion channel and the draw walk wraps the node
    /// in a `SwingPush` — the far side of the door shrinks toward the
    /// center as it turns. One swing per node: a tap mid-swing restarts
    /// it (shipped: a new play kills the old one). The input layer calls
    /// this on `activate` for every node whose `tap_pulse=true` (the
    /// shipped `button.Pressed` hook).
    #[inline]
    pub fn tap_pulse(&mut self, node: impl NodeName) {
        self.tap_pulse_by_id(node.node())
    }

    /// What `tap_pulse` does, by the id of the node.
    fn tap_pulse_by_id(&mut self, node: NodeId) {
        if !self.plays_other_anims() {
            return;
        }
        self.pulses.retain(|p| p.node != node);
        self.pulses.push(Pulse { node, elapsed: 0.0 });
        self.dirty = true;
    }

    /// A `press_tilt` box is pressed at `at`, or the finger on it moved
    /// there: the box, laid out at `rect`, leans about its middle so the
    /// place under the finger goes away from the person, and is a little
    /// smaller. The input layer calls it for every node whose
    /// `press_tilt=true`, and the lean ends with the node's `held`.
    ///
    /// The numbers are Windows Phone's tilt: a small box leans up to 10
    /// degrees at its edge, a box 1000 wide up to 1.5, so a wide row
    /// does not fold away; a press in the middle leans nothing and
    /// shrinks the box most, to 0.955.
    pub fn press_tilt(&mut self, node: impl NodeName, at: PointEpx, rect: RectEpx) {
        let node: NodeId = node.node();
        if !self.plays_other_anims() || rect.w.0 <= 0.0 || rect.h.0 <= 0.0 {
            return;
        }
        // Where the finger is in the box, from -0.5 to 0.5 each way.
        let (across, down): (f32, f32) = (((at.x - rect.x) / rect.w).clamp(0.0, 1.0) - 0.5, ((at.y - rect.y) / rect.h).clamp(0.0, 1.0) - 0.5);
        let (most_y, most_x): (f32, f32) = ((1500.0 / rect.w.0).clamp(1.5, 10.0), (1500.0 / rect.h.0).clamp(1.5, 10.0));
        let middle: f32 = 1.0 - (across.hypot(down) * 2.0).min(1.0);
        let tilt = Tilt { node, rotate_x: -down * 2.0 * most_x, rotate_y: across * 2.0 * most_y, scale: 0.985 - 0.03 * middle, let_go_for_sec: None };
        match self.tilts.iter_mut().find(|tilt| tilt.node == node) {
            Some(known) => *known = tilt,
            None => self.tilts.push(tilt),
        }
        self.dirty = true;
    }

    /// The press on a `press_tilt` box ended: it lies flat again over
    /// `PRESS_TILT_BACK_SEC`.
    fn let_go_press_tilt(&mut self, node: NodeId) {
        if let Some(tilt) = self.tilts.iter_mut().find(|tilt| tilt.node == node && tilt.let_go_for_sec.is_none()) {
            tilt.let_go_for_sec = Some(0.0);
            self.dirty = true;
        }
    }

    /// How `node` leans now by its `press_tilt`: degrees of `rotate.x`
    /// and `rotate.y`, and its scale. Flat and 1 for a box that does
    /// not lean.
    pub fn press_tilt_of(&self, node: impl NodeName) -> (f32, f32, f32) {
        let node: NodeId = node.node();
        self.tilts.iter().find(|tilt| tilt.node == node).map_or((0.0, 0.0, 1.0), |tilt| {
            let lanes: [(Channel, f32); 4] = tilt.lanes();
            (lanes[0].1, lanes[1].1, lanes[2].1)
        })
    }

    /// The `tap_pulse` swing angle on `node` right now, degrees about its
    /// left edge; 0 when no swing is live (a finished swing is disarmed —
    /// the D10 law: a node has a transform only WHILE it animates).
    #[inline]
    pub fn tap_pulse_angle(&self, node: impl NodeName) -> f32 {
        self.tap_pulse_angle_by_id(node.node())
    }

    /// What `tap_pulse_angle` does, by the id of the node.
    fn tap_pulse_angle_by_id(&self, node: NodeId) -> f32 {
        self.pulses.iter().find(|p| p.node == node).map(|p| p.angle()).unwrap_or(0.0)
    }

    /// The rects to SHOW this frame: the laid-out ones, except boxes still
    /// gliding from a timed arrangement flip, which sit between where they
    /// were and where the layout put them. Call once per layout, after
    /// `tick`. A flip mid-glide retargets from the shown rect.
    pub fn glide(&mut self, rects: Vec<RectEpx>) -> Vec<RectEpx> {
        let mut shown: Vec<RectEpx> = rects;
        self.glide_in_place(&mut shown);
        shown
    }

    /// `glide` over the caller's buffer: `rects` holds the laid-out rects
    /// on entry and the shown ones on exit — the frame road's version
    /// (`frame_retained`), one copy fewer than `glide` (audit finding 7).
    pub fn glide_in_place(&mut self, rects: &mut Vec<RectEpx>) {
        let view: Option<(f32, Easing)> = self.glide_start.take();
        if (view.is_some() || !self.glide_widget_rules.is_empty()) && self.last_rects.len() == rects.len() {
            match view {
                // A flip of the page's arrangement: every box that moved.
                Some((duration, easing)) => {
                    for i in 0..rects.len() {
                        // A node its host's text places glides with its
                        // host (`move_text_placed_with_hosts`).
                        if self.last_rects[i] != rects[i] && !self.resolved.tree.is_in_text_placed(NodeId::from_index(i)) {
                            let node: NodeId = NodeId::from_index(i);
                            // The node's own pose-pair rule times its
                            // share, duration 0 snaps (GPAR72); a node of
                            // a control that flipped in the same frame
                            // takes that control's timing.
                            let (d, e) = self.glide_node_rules.iter().chain(&self.glide_widget_rules).find(|(n, _, _)| *n == node).map(|(_, d, e)| (*d, *e)).unwrap_or((duration, easing));
                            self.start_rect_glide(node, rects[i], d, e);
                        }
                    }
                }
                // A flip of a control's arrangement alone: the boxes of
                // that instance. A box outside it that the flip moved
                // jumps, and one still gliding from a flip of the page
                // goes on gliding.
                None => {
                    for at in 0..self.glide_widget_rules.len() {
                        let (node, d, e) = self.glide_widget_rules[at];
                        if self.last_rects[node] != rects[node] {
                            self.start_rect_glide(node, rects[node], d, e);
                        }
                    }
                }
            }
        }
        self.glide_widget_rules.clear();
        for (node, from, to, elapsed, duration, easing) in &mut self.rect_tweens {
            // A relayout (a resize, a text change) moves the target with it
            // — `rects[node]` is still the laid-out rect here, each node
            // tweens once.
            *to = rects[*node];
            let t = easing.apply((*elapsed / *duration).min(1.0));
            rects[*node] = RectEpx { x: from.x.lerp(to.x, t), y: from.y.lerp(to.y, t), w: from.w.lerp(to.w, t), h: from.h.lerp(to.h, t) };
        }
        if !self.text_placed.is_empty() && !self.rect_tweens.is_empty() {
            self.move_text_placed_with_hosts(rects);
        }
        self.glide_late = 0.0;
        self.rect_tweens.retain(|t| t.3 < t.4);
        self.last_rects.clone_from(rects);
        // A `%` anim endpoint on a node that had no box at play (hidden
        // then) reads its fraction now that the node laid out — into the
        // anim layer; `compose_motion` carries it to the look this frame.
        for p in &mut self.players {
            if p.resolve_pending_percent(&self.last_rects, &mut self.motion) {
                self.dirty = true;
            }
        }
    }

    /// Moves each shown node a host's text places (a task's Check), with what
    /// it holds, by as much as its host's glide moves the host this frame.
    ///
    /// Needed so a task's Check stays in its line while its Label or its
    /// Document glides: the Check is placed where the layout puts its
    /// host, and is in no widget's list of boxes that glide.
    fn move_text_placed_with_hosts(&self, rects: &mut [RectEpx]) {
        for group in &self.text_placed {
            let Some(&(_, _, laid, ..)) = self.rect_tweens.iter().find(|tween| tween.0 == group.host) else { continue };
            let (dx, dy): (Epx, Epx) = (rects[group.host.index()].x - laid.x, rects[group.host.index()].y - laid.y);
            let shown: &[NodeId] = group.nodes.get(group.shown.0 as usize..group.shown.1 as usize).unwrap_or(&[]);
            for node in shown.iter().flat_map(|node| self.resolved.tree.subtree(*node)) {
                let rect: &mut RectEpx = &mut rects[node.index()];
                rect.x += dx;
                rect.y += dy;
            }
        }
    }

    /// Starts `node`'s box gliding from where it showed last frame to
    /// `to`, where the layout put it now, over `duration` seconds; a
    /// duration of 0 drops a glide in flight and the box jumps.
    ///
    /// A node that had NO box (gone last frame, or gone now) jumps: a
    /// gone node's rect is the zero rect at the origin, and gliding from
    /// it inflates the node out of the screen's top-left corner (the
    /// brush page's color wheel, todo-bugs.md #2). Shipped tweened only
    /// placement-posed nodes from their live offsets, so an appearing
    /// plate never moved there either.
    fn start_rect_glide(&mut self, node: NodeId, to: RectEpx, duration: f32, easing: Easing) {
        let from: RectEpx = self.last_rects[node];
        self.rect_tweens.retain(|t| t.0 != node);
        if from == RectEpx::ZERO || to == RectEpx::ZERO {
            return;
        }
        if duration > 0.0 && self.plays_other_anims() {
            self.rect_tweens.push((node, from, to, self.glide_late.min(duration), duration, easing));
        }
    }

    /// Says which motion this page plays: the program's `settings`, and
    /// what the device's OS asks (`os`).
    ///
    /// Needed by host, which holds the settings for every page and reads
    /// the OS: a runtime knows neither.
    ///
    /// When anims stop playing: each that plays goes to its end with the
    /// next `tick`, and one that never ends stands where it is. When
    /// they play again: one that stood goes on, and one asked to play
    /// meanwhile starts.
    pub fn set_motion(&mut self, page: &Page, settings: MotionSettings, os: OsMotion) {
        let did_play_other_anims: bool = self.plays_other_anims();
        self.motion_settings = settings;
        self.os_motion = os;
        let plays_other_anims: bool = self.plays_other_anims();
        if did_play_other_anims == plays_other_anims {
            return;
        }
        self.dirty = true;
        if plays_other_anims {
            let mut waiting: Vec<(StrId, Finish)> = std::mem::take(&mut self.anims_waiting_for_motion);
            for (anim, finish) in waiting.drain(..) {
                self.play_id(page, anim, finish);
            }
            self.anims_waiting_for_motion = waiting;
            return;
        }
        // Each lands where it was going: a tween and a glide of a box
        // that is dropped shows its end, a glide of a size lands with
        // the next `tick`.
        self.tweens.clear();
        self.rect_tweens.clear();
        self.pulses.clear();
        self.tilts.clear();
        for glide in &mut self.auto_glides {
            glide.elapsed = glide.duration;
        }
    }

    /// Says what a tool turns on top of the numbers page's
    /// `page_transition` blocks write, from the next slot played on.
    ///
    /// Needed by host, which holds the tuning for every page: a lab's
    /// sliders, a preview's.
    pub fn set_page_transition_tuning(&mut self, tuning: crate::anim::PageTransitionTuning) {
        if self.page_transition_tuning != tuning {
            self.page_transition_tuning = tuning;
            self.dirty = true;
        }
    }

    /// The camera's field of view for the boxes `transition` turns, in
    /// degrees: its `field_of_view=`, or what a tool wrote in its place.
    fn page_field_of_view_deg(&self, transition: &PageTransition) -> f32 {
        let written: f32 = self.page_transition_tuning.field_of_view_deg.unwrap_or(transition.field_of_view_deg);
        written.clamp(*PageTransition::FIELD_OF_VIEW_DEG.start(), *PageTransition::FIELD_OF_VIEW_DEG.end())
    }

    /// True when a page's `page_transition` plays as written. False:
    /// each slot plays its `opacity` lines alone
    /// (`SlotLines::OpacityAtOnce`).
    #[inline]
    pub fn plays_page_transitions(&self) -> bool {
        self.motion_settings.page_transitions.is_played(self.os_motion)
    }

    /// True when anims other than a `page_transition` play
    /// (`MotionSettings::other_anims`).
    #[inline]
    pub fn plays_other_anims(&self) -> bool {
        self.motion_settings.other_anims.is_played(self.os_motion)
    }

    /// Plays `anim` on this page (`play(name)`); a newer player owns the
    /// channels it animates (WPF SnapshotAndReplace).
    pub fn play<A: AnimName>(&mut self, page: &Page, anim: A, finish: Finish) {
        self.play_id(page, anim.id(), finish);
    }

    /// `play` by the anim's string id, for a runtime-compiled page.
    ///
    /// While the program plays no anims (`set_motion`), the anim shows
    /// its end at once, and one with `repeat=forever` waits: it starts
    /// when the program plays anims again.
    pub fn play_id(&mut self, page: &Page, anim: StrId, finish: Finish) {
        if self.plays_other_anims() {
            self.start_player(page, anim, finish);
            return;
        }
        let repeats_forever: bool = page.anim_heads.iter().any(|head| head.anim == anim && head.repeat);
        if repeats_forever {
            if !self.anims_waiting_for_motion.iter().any(|(waiting, _)| *waiting == anim) {
                self.anims_waiting_for_motion.push((anim, finish));
            }
            return;
        }
        self.start_player(page, anim, finish);
        // A picture's length is not known yet: `tick` takes it to its
        // end, or leaves it standing.
        if let Some(player) = self.players.last_mut().filter(|player| player.anim == anim && player.picture.is_none()) {
            player.go_to_end(&mut self.motion, &mut self.prop_anim);
        }
    }

    /// Starts a player of `anim`, whatever motion the program plays.
    fn start_player(&mut self, page: &Page, anim: StrId, finish: Finish) {
        // What each channel shows right now: a held end pose, else the
        // layer of the player that owns it, else what the last resolve
        // showed (the ladder). Computed here so a play needs no frame in
        // between to know where it starts.
        // The list is kept between plays: no copy of every node's pose
        // is made anew.
        let live: Vec<Motion> = self.live_motion(page);
        // GP40 prop lanes: what each lane SHOWS right now. One resolve
        // answers it all (`compose_anim` already lays held poses and
        // owned lanes over the ladder), and it runs only when this anim
        // has prop lanes at all.
        let mut plive: Vec<(NodeId, PropKey, Value)> = Vec::new();
        let lanes: Vec<(NodeId, PropKey, bool)> = page.anims.iter().filter(|t| t.anim == anim).filter_map(|t| { let w = page.str(t.channel); if Channel::parse(w).is_some() { None } else { crate::anim::lane_of(page, t.channel).map(|(k, a)| (t.node, k, a)) } }).collect();
        if !lanes.is_empty() {
            let r = resolve_as_written(page, self);
            for (node, key, alpha) in lanes {
                if plive.iter().any(|(n, k, _)| *n == node && *k == key) {
                    continue;
                }
                let v = if alpha {
                    Value::VNum(r.color(page, node, key).map(|c| c.0[3] as f32 / 255.0).unwrap_or(1.0))
                } else if key.is_color() {
                    Value::VColor(r.color(page, node, key).unwrap_or(Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT))
                } else if key.is_placement() {
                    // What the layout holds: the written number; for a
                    // `fill` or `hug` side the size the box was last laid
                    // out at; else 0 (a margin or padding nobody wrote).
                    let laid_out: Option<&RectEpx> = self.last_rects.get(node.index());
                    placement_value(&r.placement[node.index()], key)
                        .or_else(|| match key {
                            PropKey::Width => laid_out.map(|b| Value::VLen(b.w / self.resolved.zoom_of(node))),
                            PropKey::Height => laid_out.map(|b| Value::VLen(b.h / self.resolved.zoom_of(node))),
                            _ => None,
                        })
                        .unwrap_or(Value::VNum(0.0).for_key(key))
                } else {
                    r.prop(page, node, key).unwrap_or_else(|| crate::anim::lane_at_rest(page, key, false))
                };
                plive.push((node, key, v));
            }
        }
        let lists_of: Option<Player> = self.spare_players.pop();
        let mut player = Player::new(page, anim, &mut self.motion, &live, &self.held, &mut self.prop_anim, &plive, &self.held_props, self.variant, finish, &self.last_rects, lists_of);
        self.play_live = live;
        // The channels move to the new player; the older ones keep their
        // clocks (a deferred hide still hides on time) and hand over the
        // true base, so `stop(restore)` lands where the FIRST play found
        // the channel. A held end pose on the channel is the new play's
        // base (a standing value the author chose) and is no longer held.
        self.take_channels_for(&mut player);
        for at in 0..player.owns_props.len() {
            let (node, key): (NodeId, PropKey) = player.owns_props[at];
            for p in &mut self.players {
                if let Some(base) = p.hand_over_prop(node, key) {
                    player.inherit_base_prop(node, key, base);
                }
            }
            self.held_props.retain(|h| !(h.0 == node && h.1 == key));
        }
        // Anim beats transition (GP40, user call): a tween flying on a
        // lane this play now owns is cut — two writers would fight.
        self.tweens.retain(|t| !player.owns_props.contains(&(t.node, t.key)));
        self.players.push(player);
        self.dirty = true;
    }

    /// What each channel of each node shows right now: a held end pose,
    /// else the layer of the player that owns it, else what the last
    /// resolve showed. A play starts from it.
    ///
    /// The list is `play_live`, kept between plays: hand it back there
    /// after the play, so no copy of every node's pose is made anew.
    #[inline]
    fn live_motion(&mut self, page: &Page) -> Vec<Motion> {
        let mut live: Vec<Motion> = std::mem::take(&mut self.play_live);
        live.clear();
        live.extend_from_slice(&self.shown);
        live.resize(page.nodes.len(), Motion::IDENTITY);
        for p in self.players.iter().filter(|p| !p.stopped) {
            for (node, channel) in &p.owns {
                live[*node].set(*channel, self.motion[*node].get(*channel));
            }
        }
        for (node, channel, v) in &self.held {
            live[*node].set(*channel, *v);
        }
        live
    }

    /// Gives `player`, which is about to play, each channel it owns:
    /// an older player that moved it hands it over with the value the
    /// channel had before any play, and a held end pose on it goes.
    #[inline]
    fn take_channels_for(&mut self, player: &mut Player) {
        for at in 0..player.owns.len() {
            let (node, channel): (NodeId, Channel) = player.owns[at];
            for p in &mut self.players {
                if let Some(base) = p.hand_over(node, channel) {
                    player.inherit_base(node, channel, base);
                }
            }
            self.held.retain(|h| !(h.0 == node && h.1 == channel));
        }
    }

    /// Plays one widget instance's own copy of an anim its widget
    /// declares (`rt.play_in(page, &NAMES.restore_switch,
    /// CompactSwitchAnim::ToastFade, Finish::Nothing)`).
    ///
    /// Needed because a widget's anim is copied per instance: two
    /// switches on a page each fade their own toast, and `play` takes the
    /// page's own anims.
    ///
    /// Nothing plays when the instance has no such anim (`Page::anim_in`).
    pub fn play_in<C: HasAnims>(&mut self, page: &Page, control: &C, anim: C::Anim, finish: Finish) {
        if let Some(name) = page.anim_in(control, anim) {
            self.play_id(page, name, finish);
        }
    }

    /// `stop` for one widget instance's own copy of an anim its widget
    /// declares.
    pub fn stop_in<C: HasAnims>(&mut self, page: &Page, control: &C, anim: C::Anim, restore: bool) {
        if let Some(name) = page.anim_in(control, anim) {
            self.stop_id(name, restore);
        }
    }

    /// Is one widget instance's own copy of an anim its widget declares
    /// mid-play?
    pub fn is_playing_in<C: HasAnims>(&self, page: &Page, control: &C, anim: C::Anim) -> bool {
        page.anim_in(control, anim).is_some_and(|name| self.is_playing_id(name))
    }

    /// The anim that `anim`, as a line of the file on `node` names it, is for
    /// that node: in a row of a repeat the row's own copy (`grow_pool`), which
    /// moves its own boxes.
    ///
    /// Needed because a row has the lines of the template it is a copy of: a
    /// picture in a row that is to move with `on:show=play(turn)` stood still,
    /// and the template's moved, which never shows.
    fn anim_for(&self, page: &Page, node: NodeId, anim: StrId) -> StrId {
        let Some((row, _)) = page.row_around(node) else { return anim };
        // The template itself is no row.
        let Some((_, number)) = self.row_made_at(row) else { return anim };
        let repeat: &str = page.str(page.nodes[page.declared_parent(row)].name);
        // An anim of the page is no row's.
        let Some(of_row) = page.str(anim).strip_prefix(repeat).and_then(|rest| rest.strip_prefix("/item/")) else { return anim };
        let own: StrId = page.intern_lookup(&format!("{repeat}/{number}/{of_row}"));
        if own == NO_STR { anim } else { own }
    }

    fn play_action(&mut self, page: &Page, node: NodeId, event: &str, finish: Finish) -> bool {
        let n = &page.nodes[node];
        let id = page.intern_lookup(event);
        let action = page.handlers[n.handlers.0 as usize..(n.handlers.0 + n.handlers.1) as usize].iter().find(|h| h.event == id).map(|h| h.action);
        if let Some(Action::Play(anim)) = action {
            self.play_id(page, self.anim_for(page, node, anim), finish);
            return true;
        }
        false
    }

    /// Shows or hides with the node's `on:show` / `on:hide` anims: a hide
    /// plays first and hides on finish (deferred hide); showing during a
    /// hide cancels it.
    #[inline]
    pub fn show(&mut self, page: &mut Page, node: impl NodeName, visible: bool) {
        self.show_by_id(page, node.node(), visible)
    }

    /// What `show` does, by the id of the node.
    fn show_by_id(&mut self, page: &mut Page, node: NodeId, visible: bool) {
        // Entrances play on a REAL flip only (the shipped
        // visibility_changed gate, GPAR53): an overlay calling
        // `show(x, true)` every frame settles instead of restarting. A
        // show mid-hide still cancels the hide below.
        let hiding = self.players.iter().any(|p| p.finish == Finish::Hide(node) && !p.stopped);
        // A pane behind another tab is gone by its Dock's word, and shown
        // by code's.
        let is_pane: bool = page.nodes[node].kind == Kind::Pane;
        let word: Visibility = self.visibility_now(page, node);
        let is_shown: bool = if is_pane { !self.is_pane_hidden(node) } else { word == Visibility::Visible };
        if !hiding && is_shown == visible {
            // A box that only keeps its room is hidden already: its room
            // is let go with no `on:hide`, as `set_visible` does.
            if !is_pane && !visible && word == Visibility::SpaceOnly {
                self.set_visible(page, node, false);
            }
            return;
        }
        if visible {
            self.players.retain(|p| p.finish != Finish::Hide(node) && p.finish != Finish::HideWhen(node));
            self.set_visible(page, node, true);
            self.play_action(page, node, "show", Finish::Nothing);
        } else if !self.play_action(page, node, "hide", Finish::Hide(node)) {
            self.set_visible(page, node, false);
        }
        // This flip is answered — the `when`-flip watcher in
        // `resolve_animated` (GP19) must not play the anims a second time.
        if let Some(seen) = self.vis_seen.get_mut(node.index()) {
            *seen = visible;
        }
    }

    /// True when the node AND every PLACED ancestor (the tree it draws
    /// under) say `visible` (`visibility_now`): a node under a hidden
    /// parent is off screen whatever its own visibility says.
    ///
    /// Needed by an anim's finish, which holds its end pose only for a
    /// target on screen (GPAR85) — a child of a hidden pooled item held its
    /// pose otherwise.
    fn shown_with_ancestors(&self, page: &Page, node: NodeId) -> bool {
        let mut n: NodeId = node;
        while n != NO_NODE && n.index() < page.nodes.len() {
            if self.visibility_now(page, n) != Visibility::Visible {
                return false;
            }
            n = self.placed_parent(page, n);
        }
        true
    }

    /// What the node's `visibility=` says right now: the last code write,
    /// else the file's word.
    ///
    /// Needed so `show` can tell a real flip from a repeat call.
    ///
    /// A `when`'s word is not read: `show` is the code-side door and gates
    /// only its own writes.
    fn visibility_now(&self, page: &Page, node: NodeId) -> Visibility {
        let value: Option<Value> = self.writes.iter().rev().find(|(n, p)| *n == node && p.key == PropKey::Visibility).map(|(_, p)| p.value).or_else(|| page.prop(node, PropKey::Visibility));
        value.and_then(|v| crate::prop::PropValue::from_value(v, page, PropKey::Visibility)).unwrap_or(Visibility::Visible)
    }

    /// Plays every visible node's `on:show` once (the entrance on first
    /// build). A node the page does not DRAW at boot — `gone`,
    /// `space_only`/`hidden`, or a `when` posing either in the boot state,
    /// on it or an ancestor — gets none: its anim would burn off-screen
    /// (GPAR56). Nor does a node of a repeat's template, which its rows are
    /// copies of: with `repeat=forever` a page asked for frames without end,
    /// and nothing on the screen moved.
    ///
    /// A page none of whose nodes has an `on:show` costs one walk of its
    /// handlers. Else the look kept from the last frame says which nodes
    /// are drawn, when nothing changed since; only a page that changed,
    /// or has had no frame, is resolved for it.
    pub fn play_entrances(&mut self, page: &Page) {
        let event: StrId = page.intern_lookup("show");
        let plays = |h: &crate::page::OnHandler| h.event == event && matches!(h.action, Action::Play(_));
        if !page.handlers.iter().any(plays) {
            return;
        }
        let mut nodes: Vec<NodeId> = std::mem::take(&mut self.entrance_nodes);
        nodes.clear();
        {
            let is_look_current: bool = !self.dirty && self.resolved.motion.len() == page.nodes.len();
            let fresh: Option<Resolved> = if is_look_current { None } else { Some(resolve(page, self)) };
            let res: &Resolved = fresh.as_ref().unwrap_or(&self.resolved);
            for i in 0..page.nodes.len() {
                let node: NodeId = NodeId::from_index(i);
                let n = &page.nodes[node];
                if !page.handlers[n.handlers.0 as usize..(n.handlers.0 + n.handlers.1) as usize].iter().any(plays) || page.is_in_template(node) {
                    continue;
                }
                // Placed parents: a node seated under a hidden host is
                // not drawn either, whatever its declared ancestors show
                // (B25).
                let mut at: NodeId = node;
                let is_drawn: bool = loop {
                    if matches!(res.ident(page, at, PropKey::Visibility), Some("gone") | Some("hidden") | Some("space_only")) {
                        break false;
                    }
                    let parent: NodeId = res.placed_parent(page, at);
                    if parent == NO_NODE {
                        break true;
                    }
                    at = parent;
                };
                if is_drawn {
                    nodes.push(node);
                }
            }
        }
        for &node in &nodes {
            self.play_action(page, node, "show", Finish::Nothing);
        }
        self.entrance_nodes = nodes;
    }

    /// True while the anim of node's own `on:show=play(…)` plays.
    ///
    /// Needed by code that waits for a box to come in before it does
    /// the next thing.
    #[inline]
    pub fn is_on_show_playing(&self, page: &Page, node: impl NodeName) -> bool {
        self.is_event_anim_playing_by_id(page, node.node(), "show")
    }

    /// True while the anim of node's own `on:hide=play(…)` plays: node
    /// is on its way out and still drawn.
    #[inline]
    pub fn is_on_hide_playing(&self, page: &Page, node: impl NodeName) -> bool {
        self.is_event_anim_playing_by_id(page, node.node(), "hide")
    }

    /// True while the anim that `on:<event>=play(…)` of `node` names
    /// plays.
    fn is_event_anim_playing_by_id(&self, page: &Page, node: NodeId, event: &str) -> bool {
        let n = &page.nodes[node];
        let event: StrId = page.intern_lookup(event);
        page.handlers[n.handlers.0 as usize..(n.handlers.0 + n.handlers.1) as usize].iter().any(|h| h.event == event && matches!(h.action, Action::Play(anim) if self.is_playing_id(self.anim_for(page, node, anim))))
    }

    /// True for an anim lane host draws itself (`is_root_posed_by_host`).
    fn is_root_pose_lane(&self, node: NodeId, channel: Channel) -> bool {
        self.is_root_posed_by_host && node.index() == 0 && matches!(channel, Channel::TranslateX | Channel::TranslateY | Channel::Opacity)
    }

    /// True for a play that moves nothing but lanes host draws itself.
    fn is_root_pose_only(&self, owns: &[(NodeId, Channel)], owns_props: &[(NodeId, PropKey)]) -> bool {
        owns_props.is_empty() && owns.iter().all(|(node, channel)| self.is_root_pose_lane(*node, *channel))
    }

    /// Where anims have the root now and how solid, for host that
    /// draws that itself (`is_root_posed_by_host`). `DrawnShift::NONE`
    /// when it does not, and when no anim moves the root.
    pub fn root_pose(&self) -> crate::draw::DrawnShift {
        let mut pose: crate::draw::DrawnShift = crate::draw::DrawnShift::NONE;
        if !self.is_root_posed_by_host {
            return pose;
        }
        let mut set = |channel: Channel, v: f32| match channel {
            Channel::TranslateX => pose.offset_x = Epx(v),
            Channel::TranslateY => pose.offset_y = Epx(v),
            Channel::Opacity => pose.opacity = v.clamp(0.0, 1.0),
            _ => {}
        };
        for (node, channel, v) in &self.held {
            if node.index() == 0 {
                set(*channel, *v);
            }
        }
        for p in self.players.iter().filter(|p| !p.stopped) {
            for (node, channel) in &p.owns {
                if node.index() == 0 {
                    set(*channel, self.motion[*node].get(*channel));
                }
            }
        }
        pose
    }

    /// The `page_transition` block page plays: the one code picked
    /// (`set_page_transition`), else the one its root's
    /// `page_transition=` names. `None`: page has none.
    pub fn page_transition<'p>(&self, page: &'p Page) -> Option<&'p PageTransition> {
        let name: StrId = if self.page_transition_picked != NO_STR {
            self.page_transition_picked
        } else {
            match page.prop(NodeId::new(0), PropKey::PageTransitionProp) {
                Some(Value::VIdent(name)) => name,
                _ => return None,
            }
        };
        page.page_transitions.iter().find(|transition| transition.name == name)
    }

    /// Picks the `page_transition` block page plays from now on, in
    /// place of the one its root's `page_transition=` names.
    ///
    /// Needed by code that knows more than the file: a page that opens
    /// one way from a list and another way from a notification.
    ///
    /// One of gogo's own (`OwnPageTransition`) works on any page: page
    /// takes a copy of the block the first time code gives it that one
    /// (`Page::take_page_transitions`), which is why page is `&mut`. A
    /// block of page's own files with the same name is picked in its
    /// place.
    ///
    /// WARNING: a debug build stops when the name is none of gogo's own
    /// and page's file does not see the block (it has no `uses` line for
    /// the file that writes it); a release build keeps the block page
    /// had.
    pub fn set_page_transition<T: PageTransitionName>(&mut self, page: &mut Page, transition: T) {
        self.set_page_transition_named(page, transition.name());
    }

    /// `set_page_transition` for a block's name: one body for every type
    /// that names a block.
    fn set_page_transition_named(&mut self, page: &mut Page, name: &str) {
        let seen: Option<StrId> = page.page_transitions.iter().find(|block| page.str(block.name) == name).map(|block| block.name);
        let picked: Option<StrId> = seen.or_else(|| crate::own_page_transitions::own_page_transition(name)?.with_compiled(|block| page.take_page_transitions(block)));
        match picked {
            Some(block) => self.page_transition_picked = block,
            None => debug_assert!(false, "page `{}` does not see `page_transition {name}`: its file needs a `uses` line for the file that writes the block", page.nodes.first().map_or("", |root| page.str(root.name))),
        }
    }

    /// True when `slot` of page's `page_transition` says the other page
    /// waits for it (`wait_for_completion=true`).
    ///
    /// False while page transitions are off: nothing moves, and two
    /// pages that fade do it together.
    pub fn must_page_slot_complete_first(&self, page: &Page, slot: PageSlot) -> bool {
        self.plays_page_transitions() && self.page_transition(page).is_some_and(|transition| transition.slot(slot).must_complete_first)
    }

    /// Plays `slot` of page's `page_transition`. `pressed_at`: where the
    /// person pressed to cause it, for `order=from_tap`.
    ///
    /// Needed by host that opens and closes pages: only host knows when
    /// a page comes onto screen and leaves it, and which way.
    ///
    /// An enter slot first puts back what an earlier slot of page moved
    /// (`rest_page_slots`): page whose exit turned its items away would
    /// else come back with them still turned away. So page with an
    /// empty enter slot shows at rest.
    ///
    /// `PageSlot::BackExit`: when it ends, what it moved goes back to
    /// what the file says. Host takes page off screen in that frame.
    /// `PageSlot::ForwardExit` leaves page as its last step has it:
    /// page stays under the one that opened.
    ///
    /// `each page_item` of page that has had no frame starts in its
    /// first frame, before that frame is drawn: where its items are is
    /// not known before. The flights of `each page_shared_item` start
    /// in page's next frame, before that frame is drawn: the frame
    /// measures the text of a Label that flies.
    ///
    /// While page transitions are off (`set_motion`), the slot plays
    /// its `opacity` lines and nothing else
    /// (`SlotLines::OpacityAtOnce`): no box moves, no shared item flies.
    ///
    /// Returns false when nothing plays: page has no `page_transition`,
    /// `slot` is empty, or page transitions are off and `slot` has no
    /// `opacity` line.
    pub fn play_page_slot(&mut self, page: &Page, slot: PageSlot, pressed_at: Option<PointEpx>) -> bool {
        self.pending_page_slot = None;
        self.pending_page_flights = None;
        if !slot.is_exit() {
            self.rest_page_slots();
        }
        let Some(transition) = self.page_transition(page).copied() else { return false };
        let plan: PageSlotPlan = *transition.slot(slot);
        let lines: SlotLines = self.page_slot_lines();
        let plays = |anim: StrId| anim != NO_STR && (lines == SlotLines::All || page.anims.iter().any(|t| t.anim == anim && page.str(t.channel) == "opacity"));
        let (plays_page_steps, plays_item_steps): (bool, bool) = (plays(plan.page_anim), plays(plan.item_anim));
        let fly: Option<SharedFly> = plan.fly.filter(|_| lines == SlotLines::All);
        if !plays_page_steps && !plays_item_steps && fly.is_none() {
            return false;
        }
        self.page_slot_plays = self.page_slot_plays.wrapping_add(1);
        if plays_page_steps {
            let finish: Finish = self.page_slot_finish(slot);
            match lines {
                SlotLines::All => self.start_player(page, plan.page_anim, finish),
                // The steps are on the root, which is the one item here.
                SlotLines::OpacityAtOnce => self.play_item_steps(page, plan.page_anim, &[(NodeId::new(0), 0.0)], crate::anim::ItemScene { pressed_at: None, seed: 0 }, crate::anim::ItemSpread::AS_WRITTEN, lines, false, finish, &[]),
            }
            self.note_page_slot_lanes(plan.page_anim);
        }
        if plays_item_steps || fly.is_some() {
            if self.last_rects.len() == page.nodes.len() {
                let rects: Vec<RectEpx> = std::mem::take(&mut self.last_rects);
                self.play_page_items(page, &transition, slot, pressed_at, &rects);
                self.last_rects = rects;
                match fly {
                    Some(fly) if !self.page_shared_from.is_empty() => self.pending_page_flights = Some((slot, fly)),
                    _ => self.drop_page_shared_flights_in(),
                }
            } else {
                self.pending_page_slot = Some((slot, pressed_at));
            }
        }
        true
    }

    /// Which lines of a slot play now: all of them, or its `opacity`
    /// lines alone while page transitions are off.
    #[inline]
    fn page_slot_lines(&self) -> SlotLines {
        if self.plays_page_transitions() { SlotLines::All } else { SlotLines::OpacityAtOnce }
    }

    /// Starts a player of `anim`, the steps of a slot, on `items`
    /// (`Player::for_items`). `scene`: what the items are measured
    /// against. `rects`: the page's layout.
    #[allow(clippy::too_many_arguments)]
    fn play_item_steps(&mut self, page: &Page, anim: StrId, items: &[(NodeId, f32)], scene: crate::anim::ItemScene, spread: crate::anim::ItemSpread, lines: SlotLines, is_every_other_item_mirrored: bool, finish: Finish, rects: &[RectEpx]) {
        let live: Vec<Motion> = self.live_motion(page);
        let lists_of: Option<Player> = self.spare_players.pop();
        let mut player = Player::for_items(page, anim, items, scene, spread, lines, is_every_other_item_mirrored, &mut self.motion, &live, &self.held, finish, rects, lists_of);
        self.play_live = live;
        self.take_channels_for(&mut player);
        self.players.push(player);
        self.dirty = true;
    }

    /// Names `node` as the page's shared item: of the boxes that carry
    /// its `page_shared_as=` label, this one flies.
    ///
    /// Needed where the page knows more than a press says: a row chosen
    /// with a key, a page opened by code for one of many rows.
    pub fn set_page_shared_item(&mut self, node: impl NodeName) {
        self.page_shared_picked = Some(node.node());
    }

    /// The shared items drawn above the rest of the page now
    /// (`hold_page_shared_items`, a flight). Host hands the first as the
    /// frame's `split` when it has no node of its own to hand.
    #[inline]
    pub fn page_shared_lifted(&self) -> &[NodeId] {
        &self.page_shared_lifted
    }

    /// How long the flight of `slot` of page's `page_transition` takes
    /// and its curve, when the slot holds `each page_shared_item { fly }`
    /// and page transitions play.
    pub fn page_shared_fly(&self, page: &Page, slot: PageSlot) -> Option<(f32, Easing)> {
        if !self.plays_page_transitions() {
            return None;
        }
        let fly: SharedFly = self.page_transition(page)?.slot(slot).fly?;
        let easing: Easing = if fly.easing == NO_STR { Easing::LINEAR } else { Easing::parse(page.str(fly.easing)).unwrap_or(Easing::LINEAR) };
        Some((fly.duration, easing))
    }

    /// Holds page's shared item of each of `labels` for a flight to
    /// another page: from this call on it is drawn above the rest of
    /// the page, lit, where it is at rest, whatever its box does (an
    /// item that turns away, a list that cuts it).
    ///
    /// Needed by host when another page comes that shows the same
    /// thing: the item stays while its page exits, then flies
    /// (`fly_page_shared_items_out`).
    ///
    /// `pressed_at`: where the person pressed, in page's epx. Of several
    /// boxes with one label (each row of a list) the one in the item
    /// pressed is the shared one.
    ///
    /// `text`: what page is laid out with.
    ///
    /// `held` gets each label that has a node on screen, with that
    /// node's animation box: the box of what it draws
    /// (`draw::animation_box`).
    pub fn hold_page_shared_items(&mut self, page: &Page, labels: &[StrId], pressed_at: Option<PointEpx>, text: &dyn TextMeasure, held: &mut Vec<(StrId, RectEpx)>) {
        held.clear();
        if self.last_rects.len() != page.nodes.len() {
            return;
        }
        let rects: Vec<RectEpx> = std::mem::take(&mut self.last_rects);
        for &label in labels {
            let Some(node) = self.page_shared_node(page, &rects, label, pressed_at) else { continue };
            let own: RectEpx = crate::draw::animation_box(page, &self.resolved, node, rects[node.index()], text);
            self.page_shared_flown.retain(|(flown, _, _)| *flown != label);
            self.page_shared_flown.push((label, node, own));
            if !self.page_shared_lifted.contains(&node) {
                self.page_shared_lifted.push(node);
            }
            self.take_from_page_slots(node);
            held.push((label, own));
        }
        self.last_rects = rects;
        if !held.is_empty() {
            self.dirty = true;
        }
    }

    /// Hands page the boxes its shared items fly in from: each label
    /// with the box of the other page's node, in page's epx. The enter
    /// slot played next starts the flights, when it holds
    /// `each page_shared_item { fly }`.
    pub fn set_page_shared_boxes(&mut self, from: &[(StrId, RectEpx)]) {
        self.page_shared_from.clear();
        self.page_shared_from.extend_from_slice(from);
        self.page_shared_arrivals.clear();
        self.are_page_shared_arrivals_ready = false;
    }

    /// Each label whose flight in started, with the animation box of
    /// page's node at rest, into `arrivals`.
    ///
    /// Needed by host: the other page's node flies to that box
    /// (`fly_page_shared_items_out`).
    ///
    /// Returns false until page's enter slot looked for its nodes: a
    /// page that waits for an exit, or for its first layout, has not
    /// yet. True once, with what started; then false again.
    pub fn take_page_shared_arrivals(&mut self, arrivals: &mut Vec<(StrId, RectEpx)>) -> bool {
        if !self.are_page_shared_arrivals_ready {
            return false;
        }
        self.are_page_shared_arrivals_ready = false;
        arrivals.clear();
        arrivals.append(&mut self.page_shared_arrivals);
        true
    }

    /// The held shared item of each label of `to` flies to the box
    /// beside it (in page's epx) and fades out, in `seconds` along
    /// `easing`. A held item with no box in `to` is let go: it is a box
    /// of the page again.
    ///
    /// Needed by host once the other page's flights in started: both
    /// nodes go the same way, one fades in and this one out.
    ///
    /// `starts_in`: what the other page's `page_shared_flight_starts_in`
    /// says, so both fly side by side. Host hears of the flights in a
    /// frame after they started: begun from zero, this one flew a frame
    /// behind, and two boxes showed where one flies.
    pub fn fly_page_shared_items_out(&mut self, page: &Page, to: &[(StrId, RectEpx)], starts_in: f32, seconds: f32, easing: Easing) {
        let mut moves: Vec<ChannelMove> = Vec::new();
        let mut flying: Vec<NodeId> = Vec::new();
        for &(label, other) in to {
            let Some(&(_, node, own)) = self.page_shared_flown.iter().find(|(flown, _, _)| *flown == label) else { continue };
            if !self.page_shared_lifted.contains(&node) {
                continue;
            }
            let Some(&laid_out) = self.last_rects.get(node.index()) else { continue };
            let Some((dx, dy, scale_x, scale_y)) = flight_between(laid_out, crate::draw::pivot_frac(page, &self.resolved, node), own, other, flies_as_text(page, &self.resolved, node)) else { continue };
            // Solid for the first part of the way, gone before the
            // middle: one thing that turns into the other, not two
            // that fade through each other.
            let fade: (f32, f32) = fade_span(easing, FLY_OUT_FADE);
            moves.extend([
                ChannelMove { node, channel: Channel::TranslateX, from: None, to: dx, span: None },
                ChannelMove { node, channel: Channel::TranslateY, from: None, to: dy, span: None },
                ChannelMove { node, channel: Channel::ScaleX, from: None, to: scale_x, span: None },
                ChannelMove { node, channel: Channel::ScaleY, from: None, to: scale_y, span: None },
                ChannelMove { node, channel: Channel::Opacity, from: None, to: 0.0, span: Some(fade) },
            ]);
            flying.push(node);
        }
        self.page_shared_lifted.retain(|lifted| flying.contains(lifted));
        self.dirty = true;
        if moves.is_empty() {
            return;
        }
        self.play_moves(page, PAGE_FLIGHT_ANIM, &moves, starts_in, seconds, easing);
    }

    /// Seconds until the flight of page's shared items starts to move;
    /// below zero, how long it has flown. Zero with no flight.
    pub fn page_shared_flight_starts_in(&self) -> f32 {
        self.players.iter().find(|player| player.anim == self.page_shared_flight && !player.stopped).map_or(0.0, |player| player.starts_in())
    }

    /// True while a shared item of page flies, in or out.
    pub fn is_page_shared_flight_playing(&self) -> bool {
        self.page_shared_flight != NO_STR && self.is_playing_id(self.page_shared_flight)
    }

    /// Starts the flights in of an enter slot whose `each
    /// page_shared_item` is `fly`: for each box host handed
    /// (`set_page_shared_boxes`), page's node of that label starts with
    /// its animation box on that box, as large as fits inside it,
    /// clear, and ends at its own, solid. `rects`: page's layout, `text`
    /// what it was laid out with.
    fn play_page_shared_flights_in(&mut self, page: &Page, fly: SharedFly, text: &dyn TextMeasure, rects: &[RectEpx]) {
        let mut from: Vec<(StrId, RectEpx)> = std::mem::take(&mut self.page_shared_from);
        self.are_page_shared_arrivals_ready = true;
        let easing: Easing = if fly.easing == NO_STR { Easing::LINEAR } else { Easing::parse(page.str(fly.easing)).unwrap_or(Easing::LINEAR) };
        // Clear for the first part of the way, solid before the middle
        // (`fly_page_shared_items_out`).
        let fade: (f32, f32) = fade_span(easing, FLY_IN_FADE);
        let mut moves: Vec<ChannelMove> = Vec::new();
        for (label, other) in from.drain(..) {
            let Some(node) = self.page_shared_node(page, rects, label, None) else { continue };
            self.take_from_page_slots(node);
            let laid_out: RectEpx = rects[node.index()];
            let own: RectEpx = crate::draw::animation_box(page, &self.resolved, node, laid_out, text);
            let Some((dx, dy, scale_x, scale_y)) = flight_between(laid_out, crate::draw::pivot_frac(page, &self.resolved, node), own, other, flies_as_text(page, &self.resolved, node)) else { continue };
            moves.extend([
                ChannelMove { node, channel: Channel::TranslateX, from: Some(dx), to: 0.0, span: None },
                ChannelMove { node, channel: Channel::TranslateY, from: Some(dy), to: 0.0, span: None },
                ChannelMove { node, channel: Channel::ScaleX, from: Some(scale_x), to: 1.0, span: None },
                ChannelMove { node, channel: Channel::ScaleY, from: Some(scale_y), to: 1.0, span: None },
                ChannelMove { node, channel: Channel::Opacity, from: Some(0.0), to: 1.0, span: Some(fade) },
            ]);
            self.page_shared_flown.retain(|(flown, _, _)| *flown != label);
            self.page_shared_flown.push((label, node, own));
            if !self.page_shared_lifted.contains(&node) {
                self.page_shared_lifted.push(node);
            }
            self.page_shared_arrivals.push((label, own));
        }
        self.page_shared_from = from;
        if moves.is_empty() {
            return;
        }
        self.play_moves(page, fly.anim, &moves, fly.start, fly.duration, easing);
    }

    /// The enter slot that plays starts no flight in: the boxes host
    /// handed are forgotten, and host hears that none arrives
    /// (`take_page_shared_arrivals`).
    fn drop_page_shared_flights_in(&mut self) {
        self.page_shared_from.clear();
        self.are_page_shared_arrivals_ready = true;
    }

    /// What ends `slot` when page plays it now (`page_slot_finish`).
    #[inline]
    fn page_slot_finish(&self, slot: PageSlot) -> Finish {
        page_slot_finish(slot, !self.page_shared_lifted.is_empty())
    }

    /// Takes `node`, a shared item, out of what the page's slots play
    /// on it: it is where the file has it, and no slot moves it.
    ///
    /// Needed for a box that is a `page_item` and a shared item at once:
    /// the slot turns it away with the other items, and the item that
    /// flies must stay lit where it is.
    fn take_from_page_slots(&mut self, node: NodeId) {
        for player in self.players.iter_mut().filter(|player| !player.stopped && self.page_slot_anims.contains(&player.anim)) {
            while let Some(&(_, channel)) = player.owns.iter().find(|(owner, _)| *owner == node) {
                player.hand_over(node, channel);
                self.motion[node].set(channel, Motion::IDENTITY.get(channel));
            }
        }
        // No lane of a slot is left on it: the look marks a box that a
        // slot turns, and this one does not turn.
        self.page_slot_lanes.retain(|(owner, _)| *owner != node);
        self.page_items_mirrored.retain(|mirrored| *mirrored != node);
    }

    /// Plays `moves` as one flight named `anim`, a slot's anim: it ends
    /// and rests with the page's slots.
    fn play_moves(&mut self, page: &Page, anim: StrId, moves: &[ChannelMove], starts_after: f32, seconds: f32, easing: Easing) {
        let live: Vec<Motion> = self.live_motion(page);
        let lists_of: Option<Player> = self.spare_players.pop();
        let mut player = Player::of_moves(anim, moves, starts_after, seconds, easing, &mut self.motion, &live, &self.held, Finish::Nothing, lists_of);
        self.play_live = live;
        self.take_channels_for(&mut player);
        self.players.push(player);
        self.page_shared_flight = anim;
        self.note_page_slot_lanes(anim);
        self.dirty = true;
    }

    /// Page's node that is the shared item of `label`: of the boxes on
    /// screen that carry the label, the one code named
    /// (`set_page_shared_item`), else the one in the item pressed, else
    /// the one that flew last, else the first on screen, in the file's
    /// order: a tile that opens a list flies to the list's first row.
    /// `None` when no such box is on screen.
    fn page_shared_node(&self, page: &Page, rects: &[RectEpx], label: StrId, pressed_at: Option<PointEpx>) -> Option<NodeId> {
        let mut candidates: Vec<NodeId> = Vec::new();
        if let Some(view) = rects.first() {
            self.find_page_shared(page, rects, NodeId::new(0), *view, label, &mut candidates);
        }
        if let Some(picked) = self.page_shared_picked.filter(|picked| candidates.contains(picked)) {
            return Some(picked);
        }
        if let Some(at) = pressed_at {
            // Each candidate with the first box, from itself up, that
            // holds the press: the smallest such box is the item
            // pressed, when one candidate alone is in it.
            let around = |node: NodeId| -> Option<(NodeId, f32)> {
                let mut n: NodeId = node;
                while n != NO_NODE {
                    let rect: RectEpx = rects[n.index()];
                    if rect.contains(at) {
                        return Some((n, rect.w.0 * rect.h.0));
                    }
                    n = self.placed_parent(page, n);
                }
                None
            };
            let smallest: Option<(NodeId, f32)> = candidates.iter().filter_map(|node| around(*node)).min_by(|a, b| a.1.total_cmp(&b.1));
            if let Some((item, _)) = smallest {
                let mut inside = candidates.iter().copied().filter(|node| around(*node).is_some_and(|(found, _)| found == item));
                if let (Some(only), None) = (inside.next(), inside.next()) {
                    return Some(only);
                }
            }
        }
        if let Some(&(_, flown, _)) = self.page_shared_flown.iter().find(|(flown_label, node, _)| *flown_label == label && candidates.contains(node)) {
            return Some(flown);
        }
        candidates.first().copied()
    }

    /// Adds to `found` each box at and under `node` that carries
    /// `page_shared_as=<label>`, shows, and has a part inside `view`
    /// (as `find_page_items`).
    fn find_page_shared(&self, page: &Page, rects: &[RectEpx], node: NodeId, view: RectEpx, label: StrId, found: &mut Vec<NodeId>) {
        if self.resolved.gone(page, node) || self.resolved.hidden(page, node) {
            return;
        }
        let Some(rect) = rects.get(node.index()) else { return };
        if self.resolved.prop(page, node, PropKey::PageSharedAs) == Some(Value::VIdent(label)) {
            let shown: RectEpx = rect.intersect(&view);
            if shown.w > Epx::ZERO && shown.h > Epx::ZERO {
                found.push(node);
            }
        }
        let kind: Kind = page.nodes[node].kind;
        let view: RectEpx = if kind.holds_rows() || matches!(kind, Kind::Scroll | Kind::Document) { view.intersect(rect) } else { view };
        for child in self.resolved.children(page, node) {
            self.find_page_shared(page, rects, child, view, label, found);
        }
    }

    /// True while `slot` of page's `page_transition` plays, or waits for
    /// page's first frame to start.
    pub fn is_page_slot_playing(&self, page: &Page, slot: PageSlot) -> bool {
        if self.pending_page_slot.is_some_and(|(pending, _)| pending == slot) || self.pending_page_flights.is_some_and(|(pending, _)| pending == slot) {
            return true;
        }
        if self.page_strip_play.as_ref().is_some_and(|play| play.slot == slot && !play.has_ended) {
            return true;
        }
        self.page_transition(page).is_some_and(|transition| {
            let plan: &PageSlotPlan = transition.slot(slot);
            [plan.page_anim, plan.item_anim, plan.fly.map_or(NO_STR, |fly| fly.anim)].into_iter().any(|anim| anim != NO_STR && self.is_playing_id(anim))
        })
    }

    /// Takes every slot of page's `page_transition` that plays to its
    /// end, in this call: what it moved is where its last step has it,
    /// and what follows its end has run.
    ///
    /// Needed by host when the person goes on while a transition plays:
    /// the next one starts from a page that has arrived, not from one
    /// caught half way.
    pub fn end_page_slots_now(&mut self, page: &mut Page) {
        self.pending_page_slot = None;
        if self.pending_page_flights.take().is_some() {
            self.drop_page_shared_flights_in();
        }
        let mut is_any_ended: bool = false;
        for player in self.players.iter_mut().filter(|player| !player.stopped && self.page_slot_anims.contains(&player.anim)) {
            player.elapsed = player.length();
            is_any_ended = true;
        }
        if let Some(play) = self.page_strip_play.as_mut().filter(|play| !play.has_ended) {
            play.player.elapsed = play.player.length();
            is_any_ended = true;
        }
        if is_any_ended {
            // No time passes: each other player stays where it is.
            self.tick(page, 0.0);
        }
    }

    /// Puts back what the slots of page's `page_transition` moved, and
    /// stops those that still play: page shows as its file says.
    pub fn rest_page_slots(&mut self) {
        // A shared item held for a flight that never came is let go too.
        if !self.page_shared_lifted.is_empty() {
            self.page_shared_lifted.clear();
            self.dirty = true;
        }
        self.page_shared_flight = NO_STR;
        self.pending_page_flights = None;
        self.page_items_mirrored.clear();
        // The page is drawn as it is again.
        if self.page_strip_play.take().is_some() {
            self.dirty = true;
        }
        if self.page_slot_anims.is_empty() {
            return;
        }
        for player in self.players.iter_mut().filter(|player| self.page_slot_anims.contains(&player.anim)) {
            player.stopped = true;
        }
        self.retire_stopped_players();
        // A lane another anim took since is that anim's.
        let mut lanes: Vec<(NodeId, Channel)> = std::mem::take(&mut self.page_slot_lanes);
        for (node, channel) in lanes.drain(..) {
            if node.index() >= self.motion.len() || self.players.iter().any(|player| player.owns.contains(&(node, channel))) {
                continue;
            }
            self.held.retain(|held| !(held.0 == node && held.1 == channel));
            self.motion[node].set(channel, Motion::IDENTITY.get(channel));
        }
        self.page_slot_lanes = lanes;
        let mut props: Vec<(NodeId, PropKey)> = std::mem::take(&mut self.page_slot_props);
        for (node, key) in props.drain(..) {
            if self.players.iter().any(|player| player.owns_props.contains(&(node, key))) {
                continue;
            }
            self.held_props.retain(|held| !(held.0 == node && held.1 == key));
            self.prop_anim.retain(|entry| !(entry.0 == node && entry.1 == key));
        }
        self.page_slot_props = props;
        self.page_slot_anims.clear();
        self.dirty = true;
    }

    /// Notes the lanes the newest player of `anim`, an anim of a slot,
    /// owns: `rest_page_slots` puts them back.
    fn note_page_slot_lanes(&mut self, anim: StrId) {
        if !self.page_slot_anims.contains(&anim) {
            self.page_slot_anims.push(anim);
        }
        let Some(player) = self.players.iter().rev().find(|player| player.anim == anim) else { return };
        for lane in &player.owns {
            if !self.page_slot_lanes.contains(lane) {
                self.page_slot_lanes.push(*lane);
            }
        }
        for lane in &player.owns_props {
            if !self.page_slot_props.contains(lane) {
                self.page_slot_props.push(*lane);
            }
        }
    }

    /// Starts what of a slot waited for a frame of page: its `each
    /// page_item` where page had no layout yet, and its flights in.
    /// `rects`: page's layout, `text` what it was laid out with.
    fn play_pending_page_slot(&mut self, page: &Page, text: &dyn TextMeasure, rects: &[RectEpx]) {
        if let Some((_, fly)) = self.pending_page_flights.take() {
            self.play_page_shared_flights_in(page, fly, text, rects);
        }
        let Some((slot, pressed_at)) = self.pending_page_slot.take() else { return };
        if let Some(transition) = self.page_transition(page).copied() {
            self.play_page_items(page, &transition, slot, pressed_at, rects);
            match transition.slot(slot).fly.filter(|_| self.plays_page_transitions() && !self.page_shared_from.is_empty()) {
                Some(fly) => self.play_page_shared_flights_in(page, fly, text, rects),
                None => self.drop_page_shared_flights_in(),
            }
            // This frame's look is made already: the items that turn are
            // marked in it here, as the next resolve marks them. Else
            // their first frame would be drawn by a camera each.
            self.resolved.page_item_pivot = transition.item_pivot;
            self.resolved.page_field_of_view_deg = self.page_field_of_view_deg(&transition);
            self.resolved.page_pivot_depth = transition.pivot_depth;
            self.resolved.page_hides_back_side = transition.is_back_side_hidden;
            for (node, channel) in &self.page_slot_lanes {
                if matches!(channel, Channel::RotateX | Channel::RotateY | Channel::TranslateZ) && node.index() < self.resolved.anim_owned.len() {
                    self.resolved.anim_owned[*node] |= crate::anim::PAGE_TURN_BIT;
                    if self.page_items_mirrored.contains(node) {
                        self.resolved.anim_owned[*node] |= crate::anim::PAGE_MIRROR_BIT;
                    }
                    // The next resolve takes the mark back with the
                    // marks of the nodes this one touched.
                    if !self.retained.tail_touched.contains(node) {
                        self.retained.tail_touched.push(*node);
                    }
                }
            }
        }
    }

    /// Plays the body of `slot`'s `each page_item` on page's items, each
    /// later than the one before by the slot's `stagger_by=`, in the
    /// order `transition` says.
    ///
    /// The items are the boxes marked `page_item=true` that show now, in
    /// view. Page that marks none is one item, its root.
    ///
    /// While page transitions are off, every item plays the body's
    /// `opacity` lines at once (`SlotLines::OpacityAtOnce`).
    fn play_page_items(&mut self, page: &Page, transition: &PageTransition, slot: PageSlot, pressed_at: Option<PointEpx>, rects: &[RectEpx]) {
        let plan: &PageSlotPlan = transition.slot(slot);
        let lines: SlotLines = self.page_slot_lines();
        let has_lines: bool = lines == SlotLines::All || page.anims.iter().any(|t| t.anim == plan.item_anim && page.str(t.channel) == "opacity");
        if plan.item_anim == NO_STR || rects.is_empty() || !has_lines {
            return;
        }
        if !plan.strips.is_none() {
            // With page transitions off the page is shown as it is: a
            // strip has no look of its own to fade.
            if lines == SlotLines::All {
                self.play_page_strips(page, transition, slot, pressed_at, rects[0]);
            }
            return;
        }
        let root: NodeId = NodeId::new(0);
        let mut items: Vec<(NodeId, f32)> = std::mem::take(&mut self.page_items);
        items.clear();
        self.find_page_items(page, rects, root, rects[0], &mut items);
        if items.is_empty() {
            items.push((root, 0.0));
        }
        // A shared item that is held stays lit where it is: no slot
        // moves it.
        items.retain(|(item, _)| !self.page_shared_lifted.contains(item));
        if items.is_empty() {
            self.page_items = items;
            return;
        }
        order_page_items(&mut items, rects, plan.order.unwrap_or(transition.order), pressed_at, self.page_slot_plays);
        self.stagger_page_items(&mut items, plan, transition);
        let is_every_other_item_mirrored: bool = transition.is_every_other_item_mirrored && lines == SlotLines::All;
        self.page_items_mirrored.clear();
        if is_every_other_item_mirrored {
            self.page_items_mirrored.extend(items.iter().skip(1).step_by(2).map(|(item, _)| *item));
        }
        let finish: Finish = self.page_slot_finish(slot);
        // The item the person pressed, for a block that has it leave
        // last: the smallest item their finger was on. On Back nothing
        // of the page was pressed: the item that holds the box about to
        // fly to the page that comes back takes that place.
        let pressed: Option<NodeId> = match slot {
            PageSlot::ForwardExit if transition.is_pressed_item_last => pressed_at.and_then(|at| {
                let area = |item: &NodeId| -> f32 { rects[item.index()].w.0 * rects[item.index()].h.0 };
                items.iter().map(|(item, _)| *item).filter(|item| rects[item.index()].contains(at)).min_by(|a, b| area(a).total_cmp(&area(b)))
            }),
            PageSlot::BackExit if transition.is_pressed_item_last => {
                let holds = |item: NodeId| -> bool {
                    self.page_shared_lifted.iter().any(|lifted| {
                        let mut node: NodeId = *lifted;
                        while node != NO_NODE && node != item {
                            node = self.placed_parent(page, node);
                        }
                        node == item
                    })
                };
                items.iter().map(|(item, _)| *item).find(|item| holds(*item))
            }
            _ => None,
        };
        let spread: crate::anim::ItemSpread = self.item_spread(plan, transition, pressed);
        self.play_item_steps(page, plan.item_anim, &items, crate::anim::ItemScene { pressed_at, seed: self.page_slot_plays }, spread, lines, is_every_other_item_mirrored, finish, rects);
        self.page_items = items;
        self.note_page_slot_lanes(plan.item_anim);
    }

    /// How the items of a slot of `transition` are spread in time, on
    /// top of `stagger_page_items`: a tool's stagger and the block's
    /// `stagger_max_total=` for the steps whose `offset=` is a
    /// calculation, and `pressed`, the item that leaves last.
    ///
    /// The last item starts two of the slot's `stagger_by` after the
    /// one before it, and no sooner than 0.06 s after: a block with no
    /// `stagger_by` still shows it leave by itself.
    fn item_spread(&self, plan: &PageSlotPlan, transition: &PageTransition, pressed: Option<NodeId>) -> crate::anim::ItemSpread {
        let scale: f32 = self.page_transition_tuning.stagger_scale.max(0.0);
        crate::anim::ItemSpread { scale, max_total_sec: transition.stagger_max_total.map(|max_total| max_total * scale), last: pressed.map(|item| (item, 2.0 * (plan.stagger_by * scale).max(0.03))) }
    }

    /// Writes each item's start into `items`, which are in the order
    /// they play: each starts the slot's `stagger_by` after the one
    /// before, and the last no later than the block's
    /// `stagger_max_total`.
    fn stagger_page_items(&self, items: &mut [(NodeId, f32)], plan: &PageSlotPlan, transition: &PageTransition) {
        let gaps: f32 = items.len().saturating_sub(1) as f32;
        // A tool's scale stretches both, so a stagger at its cap grows
        // too.
        let scale: f32 = self.page_transition_tuning.stagger_scale.max(0.0);
        let stagger_by: f32 = plan.stagger_by * scale;
        let gap: f32 = match transition.stagger_max_total.map(|max_total| max_total * scale) {
            Some(max_total) if gaps > 0.0 && stagger_by * gaps > max_total => max_total / gaps,
            _ => stagger_by,
        };
        for (place, item) in items.iter_mut().enumerate() {
            item.1 = place as f32 * gap;
        }
    }

    /// Starts `slot`'s `each page_strip`: the page, whose box is
    /// `page_box`, is cut into the strips the slot says, and the slot's
    /// steps play on each, in the block's `order=` and `stagger_by=`
    /// apart.
    ///
    /// The page is drawn as it is until host hands a picture of it
    /// (`page_strips_want_picture`, `set_page_strip_picture`), and from
    /// then on as that picture's strips (`page_strip_draws`).
    fn play_page_strips(&mut self, page: &Page, transition: &PageTransition, slot: PageSlot, pressed_at: Option<PointEpx>, page_box: RectEpx) {
        let plan: &PageSlotPlan = transition.slot(slot);
        let count: usize = plan.strips.count();
        let mut rects: Vec<RectEpx> = Vec::with_capacity(count + 1);
        rects.push(page_box);
        rects.extend((0..count).map(|at| plan.strips.rect(page_box, at)));
        // A strip stands in the lists as a node would, after the page.
        let mut items: Vec<(NodeId, f32)> = (1..=count).map(|at| (NodeId::from_index(at), 0.0)).collect();
        order_page_items(&mut items, &rects, plan.order.unwrap_or(transition.order), pressed_at, self.page_slot_plays);
        self.stagger_page_items(&mut items, plan, transition);
        let mut layer: Vec<Motion> = vec![Motion::IDENTITY; count + 1];
        let live: Vec<Motion> = layer.clone();
        let scene = crate::anim::ItemScene { pressed_at, seed: self.page_slot_plays };
        let spread: crate::anim::ItemSpread = self.item_spread(plan, transition, None);
        let player = Player::for_items(page, plan.item_anim, &items, scene, spread, SlotLines::All, transition.is_every_other_item_mirrored, &mut layer, &live, &[], Finish::Nothing, &rects, None);
        // No picture yet, though a play before this one had one: the
        // page may have changed since, while another page covered it.
        self.page_strip_play = Some(StripPlay { slot, player, layer, rects, picture: None, has_ended: false });
        self.dirty = true;
    }

    /// True while a slot shows the page as strips and has no picture of
    /// the page yet: host draws the page into a texture, as it is at
    /// rest, and hands it over with `set_page_strip_picture`, before it
    /// draws the frame.
    pub fn page_strips_want_picture(&self) -> bool {
        self.page_strip_play.as_ref().is_some_and(|play| play.picture.is_none())
    }

    /// True while a slot shows the page as strips of its picture, and
    /// after an exit slot's end until the page's slots rest. Host keeps
    /// the picture for as long.
    pub fn has_page_strips(&self) -> bool {
        self.page_strip_play.is_some()
    }

    /// Hands the picture of the page that its strips are cut from:
    /// `picture` shows the whole page as it is at rest, `size` pixels
    /// large. Does nothing when no slot shows strips.
    pub fn set_page_strip_picture(&mut self, picture: ImageKey, size: WholeSizePx) {
        if let Some(play) = &mut self.page_strip_play {
            play.picture = Some((picture, size));
            self.dirty = true;
        }
    }

    /// Host's picture of the page is gone (a new renderer): the strips
    /// want one again.
    pub fn forget_page_strip_picture(&mut self) {
        if let Some(play) = &mut self.page_strip_play {
            play.picture = None;
            self.dirty = true;
        }
    }

    /// What host draws in the page's place while a slot shows the page
    /// as strips of its picture: one `Draw::Image` for each strip that
    /// shows, with the part of the picture it holds, moved, turned,
    /// faded and darkened as the slot's steps have it.
    ///
    /// Empties `out` first. Returns true when `out` is what host draws
    /// in the page's place, though it may be empty: the strips of a
    /// page that comes are not to be seen until each is due. Returns
    /// false when no slot shows strips, or host has handed no picture
    /// yet: host then draws the page's own list.
    ///
    /// A strip is turned about its own middle, or about the block's
    /// `pivot_page=` or `pivot_item=` point, under the page's camera,
    /// as a `page_item` is. A step's 2D `rotate` is not read.
    pub fn page_strip_draws(&self, page: &Page, out: &mut Vec<Draw>) -> bool {
        out.clear();
        let Some(play) = &self.page_strip_play else { return false };
        let (Some((picture, size)), Some(transition)) = (play.picture, self.page_transition(page)) else { return false };
        let page_box: RectEpx = play.rects[0];
        if page_box.w <= Epx::ZERO || page_box.h <= Epx::ZERO {
            return false;
        }
        let camera = crate::draw::PageCamera { page: page_box, item_pivot: transition.item_pivot, field_of_view_deg: self.page_field_of_view_deg(transition), pivot_depth: transition.pivot_depth, hides_back_side: transition.is_back_side_hidden, is_mirrored: false };
        // Pixels of the picture for each epx of the page.
        let (across, down): (f32, f32) = (size.w as f32 / page_box.w.0, size.h as f32 / page_box.h.0);
        const MIDDLE: (f32, f32) = (0.5, 0.5);
        for at in 1..play.rects.len() {
            let base: RectEpx = play.rects[at];
            let written: Motion = play.layer[at];
            let (alpha, light): (f32, f32) = (written.opacity.clamp(0.0, 1.0), written.brightness.clamp(0.0, 1.0));
            if alpha <= 0.0 {
                continue;
            }
            let Some((motion, turn)) = crate::draw::seen_by(Some(&camera), written, base, MIDDLE) else { continue };
            let rect: RectEpx = crate::draw::moved(base, &motion, MIDDLE);
            let shade: u8 = (light * 255.0).round() as u8;
            let window: [f32; 4] = [(base.x - page_box.x).0 * across, (base.y - page_box.y).0 * down, base.w.0 * across, base.h.0 * down];
            out.extend(turn);
            out.push(Draw::Image { rect, image: picture, tint: Color_Straight_Srgb_4xU8_RGBA([shade, shade, shade, (alpha * 255.0).round() as u8]), fit: crate::draw::Fit::Distort, window: Some(window), sampling: crate::draw::Sampling::Smooth });
            if turn.is_some() {
                out.push(Draw::TurnPop);
            }
        }
        true
    }

    /// Adds to `items` each box at and under `node` that is marked
    /// `page_item=true`, shows, and has a part inside `view`, in the
    /// order the file lists them.
    ///
    /// `view`: what of the page shows around `node`. A box that scrolls
    /// its content narrows it for the boxes inside: a row scrolled out
    /// of its list is not on screen, though it is inside the page.
    fn find_page_items(&self, page: &Page, rects: &[RectEpx], node: NodeId, view: RectEpx, items: &mut Vec<(NodeId, f32)>) {
        if self.resolved.gone(page, node) || self.resolved.hidden(page, node) {
            return;
        }
        let Some(rect) = rects.get(node.index()) else { return };
        if self.resolved.bool(page, node, PropKey::PageItem) == Some(true) {
            let shown: RectEpx = rect.intersect(&view);
            if shown.w > Epx::ZERO && shown.h > Epx::ZERO {
                items.push((node, 0.0));
            }
            return;
        }
        let kind: Kind = page.nodes[node].kind;
        let view: RectEpx = if kind.holds_rows() || matches!(kind, Kind::Scroll | Kind::Document) { view.intersect(rect) } else { view };
        for child in self.resolved.children(page, node) {
            self.find_page_items(page, rects, child, view, items);
        }
    }

    /// Every row `repeat` ever made, shown or hidden, in the order they
    /// were made: a row is never taken away, so this list only grows.
    ///
    /// Needed by the build's `Rows`: one struct per row, kept as long as
    /// the row, found by its place here. Nothing allocated.
    #[inline]
    pub fn row_slots(&self, repeat: impl RepeatName) -> &[NodeId] {
        self.row_slots_by_id(repeat.repeat_node())
    }

    /// What `row_slots` does, by the id of the repeat.
    fn row_slots_by_id(&self, repeat: NodeId) -> &[NodeId] {
        self.pools.iter().find(|p| p.repeat == repeat).map(|p| p.slots.as_slice()).unwrap_or(&[])
    }

    /// A repeat's live rows, in display order (its `empty { }` child is
    /// not one). A List with `row_height=` has rows for the items in view
    /// only, and a few past them, from its first frame on. Rows exist once `set_count`/`set_items`/`reserve` built
    /// them — slots cloned from the hidden template, reused ever after.
    #[inline]
    pub fn items(&self, page: &Page, repeat: impl RepeatName) -> Vec<NodeId> {
        self.items_by_id(page, repeat.repeat_node())
    }

    /// What `items` does, by the id of the repeat.
    fn items_by_id(&self, page: &Page, repeat: NodeId) -> Vec<NodeId> {
        let _ = page;
        self.rows_shown(repeat)
    }

    /// The rows `repeat` shows, top to bottom.
    pub(crate) fn rows_shown(&self, repeat: NodeId) -> Vec<NodeId> {
        self.pools.iter().find(|p| p.repeat == repeat).map(Pool::rows_shown).unwrap_or_default()
    }

    /// The place among its repeat's rows of the innermost row `node` sits
    /// in, counted in the order the rows were made (a reused row keeps its
    /// place; `row_slots` lists them in that order). `None` outside every
    /// row.
    ///
    /// Needed to make the handler of an event on a node in a row, which
    /// carries the row first (`Handler::CellPicked(row)`,
    /// `HandlerName::from_row_event`).
    pub fn row_of(&self, page: &Page, node: NodeId) -> Option<usize> {
        let mut at: NodeId = node;
        while at != NO_NODE && at.index() < page.nodes.len() {
            // A row's root is copied onto the end of the arena: each
            // pool's slots rise.
            for pool in &self.pools {
                if let Ok(place) = pool.slots.binary_search(&at) {
                    return Some(place);
                }
            }
            if let Some((_, row)) = self.row_of_menu(at) {
                return row;
            }
            at = page.declared_parent(at);
        }
        None
    }

    /// The keyed-repeat row `node` sits in, if any — the key the shipped
    /// addon binds as a handler's trailing argument; a Rust host reads
    /// it off an event's node instead (`rt.item_key(&page, ev.node)`).
    #[inline]
    pub fn item_key(&self, page: &Page, node: impl NodeName) -> Option<&ItemKey> {
        self.item_key_by_id(page, node.node())
    }

    /// What `item_key` does, by the id of the node.
    fn item_key_by_id(&self, page: &Page, node: NodeId) -> Option<&ItemKey> {
        // Declared on purpose: a row's key is what the template WROTE
        // under it, seats aside.
        let mut at: NodeId = node;
        while at != NO_NODE && at.index() < page.nodes.len() {
            if let Some((pool, slot)) = self.row_made_at(at) {
                let pool: &Pool = &self.pools[pool];
                return match &pool.window {
                    Some(window) => window.items.get(window.rows[slot as usize].item as usize).map(|item| &item.key),
                    None => pool.keyed[slot as usize].as_ref().map(|(key, _)| key),
                };
            }
            // A row a Tree's file writes out: its name is its key.
            if page.nodes[at].kind == Kind::TreeItem && let Some((.., key)) = self.tree_written.iter().find(|(row, ..)| *row == at) {
                return Some(key);
            }
            if let Some((key, _)) = self.row_of_menu(at) {
                return key;
            }
            at = page.declared_parent(at);
        }
        None
    }

    /// The item of the innermost `repeat`'s row `node` is in, if it is in one
    /// that has items.
    pub(crate) fn item_over(&self, page: &Page, node: NodeId) -> Option<&Item> {
        let mut at: NodeId = node;
        while at != NO_NODE {
            if let Some((pool, slot)) = self.row_made_at(at) {
                let pool: &Pool = &self.pools[pool];
                return match &pool.window {
                    Some(window) => window.items.get(window.rows[slot as usize].item as usize).map(|item| &item.item),
                    None => pool.keyed[slot as usize].as_ref().map(|(_, item)| item),
                };
            }
            at = page.declared_parent(at);
        }
        None
    }

    /// A number for the thing `node` shows, the same for as long as this
    /// Runtime runs: in a `repeat`'s row, the row's key and where the node is
    /// in the row, whichever of the pool's boxes the row has now.
    pub(crate) fn lasting_id(&self, page: &Page, node: NodeId) -> u64 {
        use std::hash::{Hash as _, Hasher as _};
        let mut id = std::hash::DefaultHasher::new();
        let mut from: NodeId = node;
        let mut at: NodeId = node;
        while at != NO_NODE {
            let parent: NodeId = page.declared_parent(at);
            if let Some((_, slot)) = self.row_made_at(at) {
                // A row's nodes are a copy of its template's, in its order.
                (from.index() - at.index()).hash(&mut id);
                match self.item_key_by_id(page, at) {
                    Some(key) => key.hash(&mut id),
                    None => slot.hash(&mut id),
                }
                from = parent;
            }
            at = parent;
        }
        from.index().hash(&mut id);
        id.finish()
    }

    /// The pool and the place in it of the row whose root is `node`.
    fn row_made_at(&self, node: NodeId) -> Option<(usize, u32)> {
        // A row's root is copied onto the end of the arena: each pool's
        // slots rise.
        self.pools.iter().enumerate().find_map(|(pi, pool)| pool.slots.binary_search(&node).ok().map(|slot| (pi, slot as u32)))
    }

    /// Sizes every per-node table to the arena — the arena grows when
    /// `set_items` clones a template; ids never re-mean, so existing
    /// entries stay put.
    fn grow(&mut self, page: &Page) {
        let n = page.nodes.len();
        while self.states.len() < n {
            self.states.push(page.nodes[self.states.len()].initial_states);
        }
        self.scroll.resize(n, PointEpx::ZERO);
        self.motion.resize(n, Motion::IDENTITY);
        self.shown.resize(n, Motion::IDENTITY);
        self.owned_text.resize(n, NO_STR);
        // A cloned Radio joins its template's group and a cloned Toggle
        // derives like its template (GP37). Both tables must stay as long as
        // the arena: a code pick walks every node to clear its group — on
        // a page with a `choice` whose repeat had cloned any rows (a
        // capacity reserves room, it builds none — the stickers page's
        // sheet cells) the walk indexed past their end.
        let from = self.radio_choice.len();
        self.radio_choice.extend(page.nodes[from..].iter().map(|nd| if nd.kind == Kind::Radio { nd.choice } else { NO_CHOICE }));
        let from = self.toggle.len();
        self.toggle.extend(page.nodes[from..].iter().map(|nd| nd.kind == Kind::Toggle));
        self.knobs.extend((from..page.nodes.len()).map(NodeId::from_index).filter(|n| draws_own_knob(page, *n)));
        // The new rows take the static rule like the template did — the
        // clone copies the template's `when`s, shares its props and
        // handlers, and the slot's anims and drivers are already pushed
        // (`grow_pool` runs this last); a slot's bound values arrive as
        // code writes, the promotion case.
        if self.static_node.len() < n {
            let from = self.static_node.len();
            self.static_node.extend(static_nodes(page, from));
        }
        self.written.resize(n, false);
        // A cloned control starts where its template's line starts it,
        // not where code moved the template. The page lists the clones
        // after the entries it had, lowest root first.
        for c in &page.widget_arrangements[self.widget_poses.len()..] {
            self.widget_poses.push(WidgetPose { root: c.root, arrangement: c.start, first: c.first, count: c.count });
        }
        // The new rows' `when`s join the reverse table; the row count
        // change itself makes the next resolve a full rebuild
        // (`full_rebuild_needed`).
        self.retained.watchers.extend(page);
    }

    /// Hands a keyed repeat (`repeat x by $item.<field>`) its rows,
    /// reconciled by key like the shipped addon (gogo_repeat.gd
    /// `assign`): a kept key with the same data keeps its slot
    /// untouched, changed data re-binds a slot in place, absent keys
    /// free their slot for reuse, order follows `items`. Bad data
    /// refuses the WHOLE assignment (`Err` carrying the G-code) and the
    /// shown rows do not change. The `empty { }` content shows exactly
    /// at zero rows. A steady call allocates nothing; the pool grows
    /// past `capacity=` only when the data does.
    #[inline]
    pub fn set_items(&mut self, page: &mut Page, repeat: impl RepeatName, items: &[Item]) -> Result<(), String> {
        self.set_items_by_id(page, repeat.repeat_node(), items)
    }

    /// Hands one item of a keyed repeat anew: the item with the same key
    /// is replaced, in its place, and its row alone is written.
    ///
    /// Needed by a page that hears of one change at a time, a file that
    /// was saved: handing every item again for it costs the building and
    /// the comparing of all of them.
    ///
    /// Nothing moves: an item that changes its place, comes or goes is
    /// handed with `set_items`. In a Tree an item with another `level=`
    /// or `leaf=` folds its rows anew.
    ///
    /// Returns whether an item has that key, or `Err` with the message
    /// `set_items` gives when the item does not fit the row.
    #[inline]
    pub fn set_item(&mut self, page: &mut Page, repeat: impl RepeatName, item: &Item) -> Result<bool, String> {
        self.set_item_by_id(page, repeat.repeat_node(), item)
    }

    /// What `set_item` does, by the id of the repeat.
    fn set_item_by_id(&mut self, page: &mut Page, repeat: NodeId, item: &Item) -> Result<bool, String> {
        let name = || page.str(page.nodes[repeat].name).to_string();
        let Some(info) = page.repeats.iter().find(|r| r.node == repeat).copied() else {
            return Err(format!("G9101: `{}` is not a repeat with a template", name()));
        };
        if !info.keyed {
            return Err(format!("G9101: `{}` is not a keyed repeat — its rows are written by their place (`set_count`)", name()));
        }
        let key: ItemKey = match item_key_field(page, info.by, item) {
            Some(leaf @ (ItemValue::Str(_) | ItemValue::Int(_))) => key_of_leaf(leaf),
            _ => return Err(format!("G9102: repeat `{}` refused the item — it has no `{}` that is a string or a whole number", name(), page.str(info.by))),
        };
        if let Some(why) = item_refusal(page, &info, item) {
            return Err(format!("G9101: repeat `{}` refused the item — the item template failed: {why}", name()));
        }
        let pi: usize = self.pool_of(page, repeat);
        if info.is_windowed {
            return Ok(self.set_window_item(page, pi, &info, &key, item));
        }
        let Some(slot) = self.pools[pi].live.iter().copied().find(|slot| self.pools[pi].keyed[*slot as usize].as_ref().is_some_and(|(of, _)| *of == key)) else { return Ok(false) };
        let Some((_, shown)) = &self.pools[pi].keyed[slot as usize] else { return Ok(false) };
        if shown == item {
            return Ok(true);
        }
        let facts: RowFacts = RowFacts::of(page, &info);
        let is_fold_changed: bool = facts.read(page, shown) != facts.read(page, item);
        let was_tree_stale: bool = self.is_tree_stale;
        self.bind_slot(page, pi, slot, &info, item);
        if is_fold_changed && let Some(tree) = tree_above(page, repeat) {
            self.fold_tree(page, tree, true);
        }
        self.is_tree_stale = was_tree_stale;
        self.dirty = true;
        Ok(true)
    }

    /// `set_item` in a List that makes rows only for the items in view.
    fn set_window_item(&mut self, page: &Page, pi: usize, info: &RepeatInfo, key: &ItemKey, item: &Item) -> bool {
        let Some(window) = &mut self.pools[pi].window else { return false };
        let Some(at) = window.find(key) else { return false };
        if window.items[at as usize].item == *item {
            return true;
        }
        let facts: RowFacts = RowFacts::of(page, info);
        let of_type: u32 = type_of_item(page, info, item).expect("checked by the caller");
        let (level, states): (u16, u16) = facts.read(page, item);
        let height: Epx = row_height_of(page, info, of_type);
        let kept: &mut WindowItem = &mut window.items[at as usize];
        // What the List keeps by key stays: picked, open.
        let states: u16 = states | (kept.states & (SELECTED | OPENED));
        let is_shape_changed: bool = (kept.level, kept.height, kept.states) != (level, height, states);
        assign_item(&mut kept.item, item);
        (kept.level, kept.height, kept.states) = (level, height, states);
        for row in &mut window.rows {
            if row.item == at {
                row.is_stale = true;
            }
        }
        if is_shape_changed {
            // Every row after it lies elsewhere.
            let holder: NodeId = row_holder_above(page, info.node).expect("a windowed repeat is a List's or a Tree's");
            if page.nodes[holder].kind == Kind::Tree {
                self.fold_tree(page, holder, true);
            } else if let Some(window) = &mut self.pools[pi].window {
                window.start_shown();
                for at in 0..window.items.len() as u32 {
                    window.show(at, true);
                }
            }
            self.note_rows_changed(holder);
        }
        self.dirty = true;
        true
    }

    /// What `set_items` does, by the id of the repeat.
    ///
    /// The keyboard's cursor and a press are on an item: when that item is
    /// gone, so are they. Its row is free then, and the next item to take
    /// it would show a cursor nobody put there, or look pressed and be
    /// tapped as the finger lifts.
    fn set_items_by_id(&mut self, page: &mut Page, repeat: NodeId, items: &[Item]) -> Result<(), String> {
        let is_in = |node: &&NodeId| -> bool { page.is_under(**node, repeat) }; // declared on purpose: the repeat's own rows
        // Empty, and no allocation, while nothing is on these rows.
        let were_on: Vec<(NodeId, ItemKey)> = self.kept_nodes.iter().filter(is_in).filter_map(|node| Some((*node, self.item_key_by_id(page, *node)?.clone()))).collect();
        self.take_items(page, repeat, items)?;
        for (node, key) in were_on {
            if self.item_key_by_id(page, node) == Some(&key) {
                continue;
            }
            if self.keyboard_node == Some(node) {
                self.drop_keyboard_cursor();
            }
            self.write_state(node, HELD, false, false);
            self.lost_presses.push(node);
        }
        Ok(())
    }

    /// `set_items_by_id` for the rows themselves.
    fn take_items(&mut self, page: &mut Page, repeat: NodeId, items: &[Item]) -> Result<(), String> {
        let Some(info) = page.repeats.iter().find(|r| r.node == repeat).copied() else {
            return Err(format!("G9101: `{}` is not a repeat with a template", page.str(page.nodes[repeat].name)));
        };
        if !info.keyed {
            return Err(format!("G9101: `{}` is not a keyed repeat — a counted repeat takes `set_count`", page.str(page.nodes[repeat].name)));
        }
        // Keys first; every refusal returns before anything mutates, so
        // the last good rows stand.
        //
        // Each item's key field is found once, and kept with the item's
        // index (`Pool::by_key`): the checks and the sort below read each
        // key many times over, and a search by name compares strings.
        let pi = self.pool_of(page, repeat);
        // The rows written below mark every Tree stale; this call folds
        // its own Tree at its end, so the mark is put back as it was.
        let was_tree_stale: bool = self.is_tree_stale;
        let by_name: &str = page.str(info.by);
        let mut order: Vec<u64> = std::mem::take(&mut self.pools[pi].by_key);
        order.clear();
        order.extend(items.iter().enumerate().map(|(i, item)| {
            let at: u32 = match item {
                Item::Record(r) if info.by != NO_STR => r.iter().position(|(k, _)| k == by_name).map_or(NO_FIELD, |at| at as u32),
                _ => NO_FIELD,
            };
            (u64::from(at) << 32) | i as u64
        }));
        let leaf = |entry: u64| -> Result<&ItemValue, String> {
            let (i, at): (usize, u32) = (entry as u32 as usize, (entry >> 32) as u32);
            match (&items[i], info.by) {
                (Item::Value(v), by) if by == NO_STR => Ok(v),
                (Item::Record(_), by) if by == NO_STR => Err(format!("G9102: repeat `{}` refused items — `by $item` keys the item itself; a record keys by field (`by $item.<field>`)", page.str(page.nodes[repeat].name))),
                (Item::Record(r), by) => match at {
                    NO_FIELD => Err(format!("G9102: repeat `{}` refused items — item {i} has no `{}` field", page.str(page.nodes[repeat].name), page.str(by))),
                    at => Ok(&r[at as usize].1),
                },
                (Item::Value(_), by) => Err(format!("G9102: repeat `{}` refused items — `by` walks `{}` into a plain value; field access needs a record", page.str(page.nodes[repeat].name), page.str(by))),
            }
        };
        // The first item whose key is wrong, and why. A duplicate among
        // the items before it is reported first, as when the items were
        // read one by one.
        let mut stop: Option<(usize, String)> = None;
        for (i, &entry) in order.iter().enumerate() {
            let wrong: Option<String> = match leaf(entry) {
                Err(why) => Some(why),
                Ok(ItemValue::Str(_)) | Ok(ItemValue::Int(_)) if i > 0 && std::mem::discriminant(leaf(order[0])?) != std::mem::discriminant(leaf(entry)?) => Some(format!("G9102: repeat `{}` refused items — mixed key types (strings and whole numbers)", page.str(page.nodes[repeat].name))),
                Ok(ItemValue::Str(_)) | Ok(ItemValue::Int(_)) => None,
                Ok(ItemValue::Num(_)) => Some(format!("G9102: repeat `{}` refused items — item {i}'s key is a float; keys are strings or whole numbers", page.str(page.nodes[repeat].name))),
                Ok(_) => Some(format!("G9102: repeat `{}` refused items — item {i}'s key must be a string or a whole number", page.str(page.nodes[repeat].name))),
            };
            if let Some(why) = wrong {
                stop = Some((i, why));
                break;
            }
        }
        // Duplicates: the items with a good key, sorted by key once, then
        // neighbours compared. Reading every pair took a second for 1000
        // rows in a debug build.
        let checked: usize = stop.as_ref().map_or(items.len(), |(i, _)| *i);
        order.truncate(checked);
        let leaf_cmp = |x: u64, y: u64| -> std::cmp::Ordering {
            match (leaf(x), leaf(y)) {
                (Ok(ItemValue::Int(a)), Ok(ItemValue::Int(b))) => a.cmp(b),
                (Ok(ItemValue::Str(a)), Ok(ItemValue::Str(b))) => a.as_str().cmp(b.as_str()),
                _ => std::cmp::Ordering::Equal,
            }
        };
        // An entry's low half is its item's index: items with one key
        // keep their order.
        order.sort_unstable_by(|x, y| leaf_cmp(*x, *y).then((*x as u32).cmp(&(*y as u32))));
        // Of every pair that shares a key, the one whose second item
        // comes first in the list.
        let mut twice: Option<(u64, u64)> = None;
        for pair in order.windows(2) {
            if leaf_cmp(pair[0], pair[1]) == std::cmp::Ordering::Equal && twice.is_none_or(|(_, i)| (pair[1] as u32) < (i as u32)) {
                twice = Some((pair[0], pair[1]));
            }
        }
        self.pools[pi].by_key = order;
        if let Some((j, i)) = twice {
            let v: &ItemValue = leaf(i)?;
            let (j, i): (u32, u32) = (j as u32, i as u32);
            return Err(format!("G9103: repeat `{}` refused items — duplicate key {v:?} (items {j} and {i}); every row keys uniquely", page.str(page.nodes[repeat].name)));
        }
        if let Some((_, why)) = stop {
            return Err(why);
        }
        // A Tree's written rows are keyed by their names: an item with
        // one of those keys would be a second row of that key.
        if !self.tree_written.is_empty() && let Some(tree) = tree_above(page, repeat) {
            for (i, item) in items.iter().enumerate() {
                let lv: &ItemValue = key_leaf(page, info.by, item);
                if self.tree_written.iter().any(|(_, of, key)| *of == tree && key_matches(key, lv)) {
                    return Err(format!("G9103: repeat `{}` refused items — item {i}'s key {lv:?} is the name of a `TreeItem` line of the same Tree; every row keys uniquely", page.str(page.nodes[repeat].name)));
                }
            }
        }
        // Every bound field must resolve on every item, with the type its
        // property takes: one failed item refuses the assignment whole.
        for (i, item) in items.iter().enumerate() {
            if let Some(why) = item_refusal(page, &info, item) {
                return Err(format!("G9101: repeat `{}` refused items — the item template failed for item {i}: {why}", page.str(page.nodes[repeat].name)));
            }
        }
        if info.is_windowed {
            self.take_window_items(page, pi, &info, items);
            self.show_empties(page, pi, items.is_empty());
            let holder: NodeId = row_holder_above(page, repeat).expect("a windowed repeat is a List's or a Tree's");
            self.note_rows_changed(holder);
            self.apply_selected(page, holder);
            if page.nodes[holder].kind == Kind::Tree {
                self.fold_tree(page, holder, true);
                self.is_tree_stale = was_tree_stale;
            }
            self.dirty = true;
            return Ok(());
        }
        // Commit — cannot fail. A row follows its KEY: an item whose key
        // is on a row keeps that row, bound again when its data changed,
        // so what is on the row (a pressed, selected or focused look)
        // stays with its item through an edit or a re-sort. A new key
        // takes a free row.
        let mut next: Vec<u32> = std::mem::take(&mut self.pools[pi].scratch);
        let mut taken: Vec<bool> = std::mem::take(&mut self.pools[pi].taken);
        let mut by_key: Vec<u64> = std::mem::take(&mut self.pools[pi].by_key);
        next.clear();
        taken.clear();
        taken.resize(self.pools[pi].slots.len(), false);
        by_key.clear();
        let mut sorted: bool = false;
        for (i, item) in items.iter().enumerate() {
            let lv: &ItemValue = key_leaf(page, info.by, item);
            let pool: &Pool = &self.pools[pi];
            let key_of = |s: u32| -> &ItemKey { &pool.keyed[s as usize].as_ref().expect("a slot in the index holds a key").0 };
            // First guess: the row shown at this place last time. Items
            // that kept their order are matched in one pass, with no
            // search.
            let mut found: Option<u32> = pool.live.get(i).copied().filter(|s| pool.keyed[*s as usize].as_ref().is_some_and(|(k, _)| key_matches(k, lv)));
            if found.is_none() {
                // Another order: the rows that hold a key, sorted once,
                // and one search per item.
                if !sorted {
                    by_key.extend((0..pool.slots.len() as u32).filter(|s| pool.keyed[*s as usize].is_some()).map(u64::from));
                    by_key.sort_unstable_by(|x, y| key_order(key_of(*x as u32), key_of(*y as u32)));
                    sorted = true;
                }
                found = by_key.binary_search_by(|s| leaf_order(key_of(*s as u32), lv)).ok().map(|at| by_key[at] as u32);
            }
            match found.filter(|s| !taken[*s as usize]) {
                Some(s) => {
                    taken[s as usize] = true;
                    next.push(s);
                }
                None => next.push(u32::MAX),
            }
        }
        let mut free: usize = 0;
        for i in 0..items.len() {
            let s: u32 = if next[i] != u32::MAX {
                // The key's own row: untouched when the data is the same.
                if self.pools[pi].keyed[next[i] as usize].as_ref().is_some_and(|(_, d)| d == &items[i]) {
                    continue;
                }
                next[i]
            } else {
                while free < taken.len() && taken[free] {
                    free += 1;
                }
                let s: u32 = if free < taken.len() {
                    // The mouse or a finger may be on the item that had
                    // this row: the new one is not lit by them.
                    for node in row_nodes(page, self.pools[pi].slots[free]) {
                        self.states[NodeId::from_index(node)] &= !(HELD | HOVERED);
                    }
                    free as u32
                } else {
                    let s: u32 = self.grow_pool(page, pi, &info);
                    taken.resize(self.pools[pi].slots.len(), false);
                    s
                };
                taken[s as usize] = true;
                next[i] = s;
                self.note_another_item(page, self.pools[pi].slots[s as usize]);
                s
            };
            self.bind_slot(page, pi, s, &info, &items[i]);
        }
        // A row no item took is free and forgets its key, so a key is
        // on one row at most.
        for (s, was_taken) in taken.iter().enumerate() {
            if !*was_taken {
                self.pools[pi].keyed[s] = None;
            }
        }
        self.pools[pi].taken = taken;
        self.pools[pi].by_key = by_key;
        let zero = next.is_empty();
        let prev = std::mem::replace(&mut self.pools[pi].live, next);
        self.pools[pi].scratch = prev;
        self.show_empties(page, pi, zero);
        if let Some(holder) = row_holder_above(page, repeat) {
            self.note_rows_changed(holder);
        }
        // The selection is kept BY KEY across reconciles (list.reorder-keeps):
        // re-assert it over the fresh rows; absent keys stay INERT in the
        // List's memory and re-attach when their item returns. Declared
        // on purpose: the List that WROTE the repeat owns its selection.
        let mut a = page.declared_parent(repeat);
        while a != NO_NODE {
            if page.nodes[a].kind.selects_rows() {
                if self.list_sel.iter().any(|(n, _)| *n == a) {
                    self.apply_selected(page, a);
                }
                // A Tree keeps its open rows BY KEY as well: each fresh
                // row is open or not by its key, and folded by the rows
                // above it.
                if page.nodes[a].kind == Kind::Tree {
                    self.fold_tree(page, a, true);
                    self.is_tree_stale = was_tree_stale;
                }
                break;
            }
            // A Tabs keeps its pick by key, and always has one.
            if page.nodes[a].kind == Kind::Tabs {
                self.settle_tab_pick(page, a);
                break;
            }
            if page.nodes[a].kind == Kind::Dock {
                self.take_dock_rows(page, a, repeat);
                break;
            }
            a = page.declared_parent(a);
        }
        self.dirty = true;
        Ok(())
    }

    /// Takes `items` (checked by `set_items`) as the items of a windowed
    /// repeat: each with its type, its height and its level. The rows
    /// made so far keep the item with their key, wherever it lies now;
    /// one whose item is gone shows none.
    ///
    /// No row is written here: which items are in view is known when the
    /// page is laid out (`settle_windows`).
    ///
    /// Items of the same shape as the ones before allocate nothing.
    fn take_window_items(&mut self, page: &Page, pi: usize, info: &RepeatInfo, items: &[Item]) {
        let mut window: Box<RowWindow> = self.pools[pi].window.take().unwrap_or_default();
        // A row that was given an item and not written yet is known by
        // the item alone: its key is kept before the items change.
        let asked: Vec<(usize, ItemKey)> = window.rows.iter().enumerate().filter(|(_, row)| row.is_stale && row.item != NONE).map(|(row, shows)| (row, window.items[shows.item as usize].key.clone())).collect();
        let height_of = |of_type: u32| -> Epx { row_height_of(page, info, of_type) };
        window.least_height = (0..info.types.1.max(1)).map(height_of).fold(Epx(f32::MAX), Epx::min);
        let facts: RowFacts = RowFacts::of(page, info);
        window.items.truncate(items.len());
        for (at, item) in items.iter().enumerate() {
            let leaf: &ItemValue = key_leaf(page, info.by, item);
            let of_type: u32 = type_of_item(page, info, item).expect("validated by set_items");
            let (level, states): (u16, u16) = facts.read(page, item);
            let height: Epx = height_of(of_type);
            match window.items.get_mut(at) {
                Some(have) => {
                    if !key_matches(&have.key, leaf) {
                        assign_key(&mut have.key, leaf);
                    }
                    if have.item != *item {
                        assign_item(&mut have.item, item);
                    }
                    (have.height, have.level, have.states) = (height, level, states);
                }
                None => window.items.push(WindowItem { key: key_of_leaf(leaf), item: item.clone(), height, level, states, place: NONE }),
            }
        }
        window.set_key_order(self.pools[pi].by_key.iter().map(|entry| *entry as u32));
        for row in 0..window.rows.len() {
            let found: Option<u32> = match asked.iter().find(|(of, _)| *of == row) {
                Some((_, key)) => window.find(key),
                None => self.pools[pi].keyed[row].as_ref().and_then(|(key, _)| window.find(key)),
            };
            let is_same: bool = found.is_some_and(|at| self.pools[pi].keyed[row].as_ref().is_some_and(|(_, shown)| *shown == window.items[at as usize].item));
            window.rows[row] = WindowRow { item: found.unwrap_or(NONE), is_stale: found.is_some() && !is_same };
            if found.is_none() {
                self.pools[pi].keyed[row] = None;
            }
        }
        // Every item of a List shows. A Tree's are folded by the caller.
        window.start_shown();
        for at in 0..window.items.len() as u32 {
            window.show(at, true);
        }
        self.pools[pi].window = Some(window);
        self.has_windows = true;
    }

    /// Notes that `list`'s rows changed (`Runtime::rows_changed`).
    fn note_rows_changed(&mut self, list: NodeId) {
        if !self.rows_changed.contains(&list) {
            self.rows_changed.push(list);
        }
    }

    /// Brings the offset of each List whose rows changed into its range,
    /// by `rects`, the layout of its rows as they are now.
    ///
    /// An offset a finger or a glide moves is left to it, and is looked
    /// at again when it has come to rest.
    ///
    /// Returns whether one moved: the frame is then resolved and laid out
    /// once more.
    fn bring_offsets_into_range(&mut self, page: &Page, rects: &[RectEpx]) -> bool {
        let mut is_moved: bool = false;
        let mut at: usize = 0;
        while at < self.rows_changed.len() {
            let list: NodeId = self.rows_changed[at];
            if self.moving_scrolls.contains(&list) {
                at += 1;
                continue;
            }
            self.rows_changed.swap_remove(at);
            is_moved |= self.bring_into_range(page, rects, list);
        }
        is_moved
    }

    /// Brings the offset of each scrolled box into its range, by `rects`, a
    /// layout that placed a box anew.
    ///
    /// Needed for a box that grew, and for one whose content got smaller: with
    /// the window wide again, the tabs of a strip scrolled before stayed out of
    /// view at its left, with room for them at its right.
    ///
    /// Not asked: a box a finger or a glide moves, which brings it back itself;
    /// one that is gone, which shows again where it was; and a Document, whose
    /// own lay-out follows this one.
    ///
    /// Returns whether one moved: the frame is then resolved and laid out once
    /// more.
    fn bring_scrolled_into_range(&mut self, page: &Page, rects: &[RectEpx]) -> bool {
        let mut is_moved: bool = false;
        let mut at: usize = 0;
        while at < self.scrolled_boxes.len() {
            let node: NodeId = self.scrolled_boxes[at];
            if self.scroll[node] == PointEpx::ZERO {
                self.scrolled_boxes.swap_remove(at);
                continue;
            }
            at += 1;
            let is_shown: bool = rects[node].w > Epx::ZERO && rects[node].h > Epx::ZERO;
            if is_shown && page.nodes[node].kind != Kind::Document && !self.moving_scrolls.contains(&node) {
                is_moved |= self.bring_into_range(page, rects, node);
            }
        }
        is_moved
    }

    /// Brings the offset of `node` into its range, by `rects`, along the ways it
    /// scrolls now. A strip that an arrangement turned into a column keeps how
    /// far it was sideways, for when it is a strip again.
    ///
    /// Returns whether it moved.
    fn bring_into_range(&mut self, page: &Page, rects: &[RectEpx], node: NodeId) -> bool {
        let offset: PointEpx = self.scroll[node];
        if offset == PointEpx::ZERO {
            return false;
        }
        let range: [Epx; 2] = crate::input::scroll_range(page, &self.resolved, rects, node);
        let (pans_x, pans_y): (bool, bool) = crate::layout::scroll_axes_of(page, &self.resolved, node);
        let inside: PointEpx = PointEpx { x: if pans_x { offset.x.clamp(Epx::ZERO, range[0]) } else { offset.x }, y: if pans_y { offset.y.clamp(Epx::ZERO, range[1]) } else { offset.y } };
        if inside == offset {
            return false;
        }
        self.scroll[node] = inside;
        self.dirty = true;
        true
    }

    /// Notes the boxes the last resolve found at another offset than before
    /// (`Runtime::scrolled_boxes`).
    fn note_scrolled_boxes(&mut self) {
        // A whole resolve names none.
        if self.resolve_changes.full {
            self.scrolled_boxes.clear();
            self.scrolled_boxes.extend(self.scroll.iter().enumerate().filter(|(_, offset)| **offset != PointEpx::ZERO).map(|(at, _)| NodeId::from_index(at)));
            return;
        }
        for node in &self.resolve_changes.scrolled {
            if !self.scrolled_boxes.contains(node) {
                self.scrolled_boxes.push(*node);
            }
        }
    }

    /// Gives the items in view their rows, in every List with
    /// `row_height=`: a row that left the view takes an item that came
    /// into it, and is written with its values. Makes rows only when the
    /// view, the items or the open rows grew.
    ///
    /// Needed before a frame's resolve, so a scroll shows in the frame
    /// it happens in; and after its layout when the List's box was not
    /// known before (`read_window_views`).
    ///
    /// A scroll step allocates nothing, and leaves the page's tree as it
    /// is: the rows stay in one order, and only where each lies changes.
    ///
    /// Returns whether any row changed.
    fn settle_windows(&mut self, page: &mut Page) -> bool {
        let mut is_changed: bool = false;
        for pi in 0..self.pools.len() {
            let Some(mut window) = self.pools[pi].window.take() else { continue };
            is_changed |= self.settle_window(page, pi, &mut window);
            self.pools[pi].window = Some(window);
        }
        is_changed
    }

    /// `settle_windows` for the repeat of pool `pi`, whose window is out
    /// of the pool for the call.
    fn settle_window(&mut self, page: &mut Page, pi: usize, window: &mut RowWindow) -> bool {
        let repeat: NodeId = self.pools[pi].repeat;
        let Some(info) = page.repeats.iter().find(|r| r.node == repeat).copied() else { return false };
        let Some(holder) = row_holder_above(page, repeat) else { return false };
        let mut is_changed: bool = false;
        // The window counts in lengths as the file writes them.
        let (first, end): (u32, u32) = window.places_in_view(self.scroll[holder].y / self.resolved.zoom_of(repeat));
        if window.is_dirty || (first, end) != window.given {
            let mut given: Vec<(u32, u32)> = std::mem::take(&mut self.rows_given);
            given.clear();
            {
                let (slots, kept): (&[NodeId], &[NodeId]) = (&self.pools[pi].slots, &self.kept_nodes);
                let is_kept = |row: u32| -> bool { kept.iter().any(|node| page.is_under(*node, slots[row as usize])) }; // declared on purpose: what the row's file wrote in it
                window.give_rows(first, end, is_kept, |window, row, item| {
                    let shows: WindowRow = WindowRow { item, is_stale: true };
                    match window.rows.get_mut(row as usize) {
                        Some(have) => *have = shows,
                        None => window.rows.push(shows),
                    }
                    given.push((row, item));
                });
            }
            while self.pools[pi].slots.len() < window.rows.len() {
                self.grow_pool(page, pi, &info);
            }
            for &(row, item) in &given {
                self.start_row(page, self.pools[pi].slots[row as usize], window.items[item as usize].states);
            }
            is_changed = !given.is_empty();
            self.rows_given = given;
            // The rows that show an item, in the order they were made: one
            // order whatever they show, so a scroll changes no tree.
            let is_shown = |row: &WindowRow| -> bool { row.item != NONE && window.items[row.item as usize].place != NONE };
            let live = || window.rows.iter().enumerate().filter(|(_, row)| is_shown(row)).map(|(row, _)| row as u32);
            if !live().eq(self.pools[pi].live.iter().copied()) {
                self.pools[pi].live.clear();
                self.pools[pi].live.extend(live());
                is_changed = true;
            }
        }
        // A row's `level=` is written from its item: the Tree has folded
        // its items by it already.
        let was_tree_stale: bool = self.is_tree_stale;
        for row in 0..window.rows.len() {
            let shows: WindowRow = window.rows[row];
            if !shows.is_stale || shows.item == NONE || window.items[shows.item as usize].place == NONE {
                continue;
            }
            let item: &WindowItem = &window.items[shows.item as usize];
            let is_another: bool = self.pools[pi].keyed[row].as_ref().is_none_or(|(key, _)| *key != item.key);
            if is_another {
                self.forget_rows_writes(page, self.pools[pi].slots[row], &info);
            }
            let changes: usize = self.changes.len();
            self.bind_slot(page, pi, row as u32, &info, &item.item);
            if is_another {
                // What the item says is how its row starts: no state of
                // it slides in from the item the row showed before.
                self.changes.truncate(changes);
                let root: NodeId = self.pools[pi].slots[row];
                self.note_another_item(page, root);
                self.states[root] |= item.states;
                if !page.prop_transitions.is_empty() {
                    let nodes: std::ops::Range<usize> = row_nodes(page, root);
                    self.instant_props.extend(self.writes.iter().filter(|(node, _)| nodes.contains(&node.index())).map(|(node, prop)| (*node, prop.key, prop.value)));
                }
            }
            window.rows[row].is_stale = false;
            is_changed = true;
        }
        self.is_tree_stale = was_tree_stale;
        is_changed
    }

    /// Notes that the row rooted at `root` shows another item now
    /// (`Runtime::instant_rows`). Nothing on a page with no part that
    /// follows a value.
    fn note_another_item(&mut self, page: &Page, root: NodeId) {
        if page.drivers.is_empty() && self.knobs.is_empty() {
            return;
        }
        let nodes: std::ops::Range<usize> = row_nodes(page, root);
        self.instant_rows.push((nodes.start as u32, nodes.end as u32));
    }

    /// Whether `node` is in a row that got another item since the last
    /// resolve.
    ///
    /// WARNING: `instant_rows` must be sorted: a list of thousands of
    /// rows asks this for each bar in them.
    fn is_in_another_item(&self, node: NodeId) -> bool {
        let at: u32 = node.index() as u32;
        let after: usize = self.instant_rows.partition_point(|(first, _)| *first <= at);
        after > 0 && at < self.instant_rows[after - 1].1
    }

    /// Starts the row rooted at `root` again, for another item: every
    /// node in it in the states the file starts it in, nothing scrolled,
    /// nothing moving. `states`: what the item says of the row itself.
    ///
    /// Needed because a row is used again as its List scrolls: without
    /// it the item that comes in would look pressed, hovered or picked as
    /// the one that left.
    fn start_row(&mut self, page: &Page, root: NodeId, states: u16) {
        let nodes: std::ops::Range<usize> = row_nodes(page, root);
        for at in nodes.clone().map(NodeId::from_index) {
            self.states[at] = page.nodes[at].initial_states;
            self.scroll[at] = PointEpx::ZERO;
        }
        self.states[root] |= states;
        let is_in = |node: &NodeId| nodes.contains(&node.index());
        self.changes.retain(|(node, ..)| !is_in(node));
        self.tweens.retain(|t| !is_in(&t.node));
        self.pulses.retain(|p| !is_in(&p.node));
        self.tilts.retain(|tilt| !is_in(&tilt.node));
        self.auto_glides.retain(|g| !is_in(&g.node));
        self.customs.retain(|(node, _)| !is_in(node));
        for at in 0..self.widget_poses.len() {
            let (pose, now): (NodeId, ArrangementId) = (self.widget_poses[at].root, self.widget_poses[at].arrangement);
            if is_in(&pose) && let Some(start) = page.widget_arrangements_of(pose).map(|c| c.start).filter(|start| *start != now) {
                self.go_in_instant_id(pose, start);
            }
        }
        self.dirty = true;
    }

    /// Takes back every value in the row rooted at `root` that no item
    /// wrote: what a person typed into a field or moved in it, and what
    /// code wrote.
    fn forget_rows_writes(&mut self, page: &mut Page, root: NodeId, info: &RepeatInfo) {
        let nodes: std::ops::Range<usize> = row_nodes(page, root);
        let from: usize = self.retained.write_flips.len();
        {
            let sites: &[BindSite] = &page.bind_sites[info.sites.0 as usize..(info.sites.0 + info.sites.1) as usize];
            let is_items = |node: NodeId, key: PropKey| -> bool {
                let off: u32 = (node.index() - root.index()) as u32;
                let is_body = |at: u32| page.row_types[(info.types.0 + at) as usize].body == off;
                (key == PropKey::Visibility && (0..info.types.1).any(is_body)) || sites.iter().any(|site| site.node_off == off && page.props[(page.nodes[node].props.0 + site.prop_off) as usize].key == key)
            };
            let Runtime { writes, retained, .. } = self;
            writes.retain(|(node, prop)| {
                let is_kept: bool = !nodes.contains(&node.index()) || is_items(*node, prop.key);
                if !is_kept {
                    retained.write_flips.push(*node);
                }
                is_kept
            });
        }
        for at in from..self.retained.write_flips.len() {
            let node: NodeId = self.retained.write_flips[at];
            self.written[node] = self.writes.iter().any(|(n, _)| *n == node);
            // The text code wrote there stays the node's own string: no
            // text is equal to this one, so the next `set_text` writes.
            let owned: StrId = self.owned_text[node];
            if owned != NO_STR && !self.writes.iter().any(|(n, p)| *n == node && p.key == PropKey::Text) {
                let text: &mut String = page.strings[owned].to_mut();
                text.clear();
                text.push('\0');
            }
        }
    }

    /// Reads from the layout how much of each List with `row_height=` is
    /// in view: `rects`, as laid out. A List that is not shown keeps what
    /// it had.
    fn read_window_views(&mut self, page: &Page, rects: &[RectEpx]) {
        let Runtime { pools, resolved, .. } = self;
        for pool in pools {
            let Some(window) = &mut pool.window else { continue };
            let Some(holder) = row_holder_above(page, pool.repeat) else { continue };
            let (list, rows): (RectEpx, RectEpx) = (rects[holder], rects[pool.repeat]);
            if list.h <= Epx::ZERO || window.shown.is_empty() {
                continue;
            }
            let scrolled: Epx = resolved.scroll.get(holder.index()).map_or(Epx::ZERO, |offset| offset.y);
            let zoom: f32 = resolved.zoom_of(pool.repeat);
            window.view = Some(WindowView { length: list.h / zoom, rows_start: (rows.y + scrolled - list.y) / zoom, spacing: crate::layout::rows_spacing(page, resolved, pool.repeat) / zoom });
        }
    }

    /// Copies which row lies where, in every List with `row_height=`,
    /// into the look `r`: the layout reads it there.
    fn show_windows(&self, r: &mut Resolved) {
        r.row_windows.clear();
        r.window_rows.clear();
        if !self.has_windows {
            return;
        }
        for pool in &self.pools {
            let Some(window) = &pool.window else { continue };
            let first: u32 = r.window_rows.len() as u32;
            for slot in &pool.live {
                let Some(item) = window.items.get(window.rows[*slot as usize].item as usize).filter(|item| item.place != NONE) else { continue };
                r.window_rows.push(WindowRowLook { node: pool.slots[*slot as usize], place: item.place, before: window.sum_before(item.place), height: item.height });
            }
            r.row_windows.push(RowWindowLook { repeat: pool.repeat, count: window.shown.len() as u32, heights: window.heights(), rows: (first, r.window_rows.len() as u32 - first) });
        }
    }

    /// The row with the key `key` in `list` (a List or a Tree): its root.
    ///
    /// Returns `None` when no item has the key, and, in a List with
    /// `row_height=`, when the item is out of view and has no row now:
    /// `scroll_to_key` brings it in.
    pub fn row_for_key(&self, page: &Page, list: impl NodeName, key: &ItemKey) -> Option<NodeId> {
        self.list_rows(page, list.node()).into_iter().find(|row| self.item_key_by_id(page, *row) == Some(key))
    }

    /// Scrolls `list` (a List or a Tree) in the next frame just enough
    /// that the row with the key `key` is in view.
    ///
    /// Needed by code that picks a row: `set_selected` scrolls nothing,
    /// and a row out of view of a List with `row_height=` has no node to
    /// scroll to.
    ///
    /// Returns whether the list has a row with that key that shows: a
    /// Tree's row under a closed one does not.
    pub fn scroll_to_key(&mut self, page: &Page, list: impl NodeName, key: &ItemKey) -> bool {
        let list: NodeId = list.node();
        let is_there: bool = self.rows_in_order(page, list).iter().any(|row| self.key_at(page, *row) == Some(key));
        if is_there {
            self.ask_to_reveal(list, key, None);
        }
        is_there
    }

    /// Scrolls `list` in the next frame to the row of `key`: to `hidden`
    /// of it above the view's top, or, with `None`, the least that brings
    /// it whole into view.
    pub(crate) fn ask_to_reveal(&mut self, list: NodeId, key: &ItemKey, hidden: Option<Epx>) {
        self.row_reveals.retain(|(of, _, _)| *of != list);
        self.row_reveals.push((list, key.clone(), hidden));
        self.dirty = true;
    }

    /// The first row of `list` (a List or a Tree that scrolls up and down)
    /// in view, by `rects`, the
    /// page's last layout: where the list is scrolled to, as a place among
    /// its items.
    ///
    /// Needed to come back to that place when items above it came, went or
    /// changed their height since: the next start of a program, a list
    /// filled again. `scroll_of` is a distance, and then shows other rows.
    ///
    /// After `set_row_at_top` it is the place asked for, until the next
    /// frame has scrolled there: items may change twice before a frame.
    ///
    /// Returns `None` when no row is in view: an empty list, one not laid
    /// out yet.
    pub fn row_at_top(&self, page: &Page, list: impl NodeName, rects: &[RectEpx]) -> Option<RowAtTop> {
        let list: NodeId = list.node();
        if let Some((_, key, Some(hidden))) = self.row_reveals.iter().find(|(of, _, _)| *of == list) {
            return Some(RowAtTop { key: key.clone(), hidden: *hidden });
        }
        let view: RectEpx = *rects.get(list.index())?;
        if view.h <= Epx::ZERO {
            return None;
        }
        self.rows_in_order(page, list).into_iter().find_map(|row| {
            let (start, end): (Epx, Epx) = self.span_at(page, row, rects, false);
            (end > view.y && end > start && start < view.bottom()).then(|| self.key_at(page, row)).flatten().map(|key| RowAtTop { key: key.clone(), hidden: view.y - start })
        })
    }

    /// Scrolls `list` (a List or a Tree) in the next frame so that it
    /// shows what it showed when `row_at_top` said `at`.
    ///
    /// Gotcha: a list with too few rows under that one stops at its end,
    /// and one a finger or a glide moves stays with it.
    ///
    /// Returns whether the list has that row and shows it: false changes
    /// nothing.
    pub fn set_row_at_top(&mut self, page: &Page, list: impl NodeName, at: &RowAtTop) -> bool {
        let list: NodeId = list.node();
        let is_there: bool = self.rows_in_order(page, list).iter().any(|row| self.key_at(page, *row) == Some(&at.key));
        if is_there {
            self.ask_to_reveal(list, &at.key, Some(at.hidden));
        }
        is_there
    }

    /// Scrolls to the rows code asked for (`scroll_to_key`,
    /// `set_row_at_top`), by this frame's `rects`. Returns whether anything
    /// scrolled.
    ///
    /// A list with no room, as in a pane behind another tab, scrolls once it has
    /// some: how far depends on how much of it shows.
    fn reveal_rows(&mut self, page: &Page, rects: &[RectEpx]) -> bool {
        let mut is_panned: bool = false;
        for (list, key, hidden) in std::mem::take(&mut self.row_reveals) {
            if hidden.is_some() && self.moving_scrolls.contains(&list) {
                continue;
            }
            let Some(row) = self.rows_in_order(page, list).into_iter().find(|row| self.key_at(page, *row) == Some(&key)) else { continue };
            let is_sideways: bool = crate::layout::scroll_axes_of(page, &self.resolved, list).0;
            let (start, end): (Epx, Epx) = self.span_at(page, row, rects, is_sideways);
            let view: RectEpx = rects[list];
            let (view_start, view_end): (Epx, Epx) = if is_sideways { (view.x, view.right()) } else { (view.y, view.bottom()) };
            if view_end <= view_start {
                self.row_reveals.push((list, key, hidden));
                continue;
            }
            let by: Epx = if let Some(hidden) = hidden {
                self.note_rows_changed(list);
                start + hidden - view_start
            } else if start < view_start {
                start - view_start
            } else {
                (end - view_end).max(Epx::ZERO).min(start - view_start)
            };
            if by != Epx::ZERO {
                let offset: &mut PointEpx = &mut self.scroll[list];
                if is_sideways {
                    offset.x += by;
                } else {
                    offset.y += by;
                }
                self.dirty = true;
                is_panned = true;
            }
        }
        is_panned
    }

    /// The row `node` is or sits in, as the keyboard walks them: an item
    /// of a List with `row_height=`, else `node` itself.
    pub(crate) fn row_at(&self, page: &Page, node: NodeId) -> RowAt {
        self.window_row_around(page, node).map_or(RowAt::Made(node), |(_, item, _)| item)
    }

    /// The window item a `RowAt::Item` names.
    fn window_item(&self, pool: u32, item: u32) -> Option<&WindowItem> {
        self.pools.get(pool as usize)?.window.as_ref()?.items.get(item as usize)
    }

    /// The key of the row `row`.
    pub(crate) fn key_at(&self, page: &Page, row: RowAt) -> Option<&ItemKey> {
        match row {
            RowAt::Made(node) => self.item_key_by_id(page, node),
            RowAt::Item { pool, item } => self.window_item(pool, item).map(|item| &item.key),
        }
    }

    /// Whether the keyboard passes the row `row` by what its item says
    /// (`disabled=$item.is_off`); `None` for a row that is made, whose
    /// node says it.
    pub(crate) fn is_item_disabled(&self, row: RowAt) -> Option<bool> {
        match row {
            RowAt::Made(_) => None,
            RowAt::Item { pool, item } => self.window_item(pool, item).map(|item| item.states & DISABLED != 0),
        }
    }

    /// Where the row `row` starts and ends on screen by `rects`, along
    /// the way its List scrolls.
    pub(crate) fn span_at(&self, page: &Page, row: RowAt, rects: &[RectEpx], is_sideways: bool) -> (Epx, Epx) {
        match row {
            RowAt::Made(node) => {
                let rect: RectEpx = rects.get(node.index()).copied().unwrap_or(RectEpx::ZERO);
                if is_sideways { (rect.x, rect.right()) } else { (rect.y, rect.bottom()) }
            }
            RowAt::Item { pool, item } => {
                let pool: &Pool = &self.pools[pool as usize];
                let Some(window) = &pool.window else { return (Epx::ZERO, Epx::ZERO) };
                let place: u32 = window.items[item as usize].place;
                if place == NONE {
                    return (Epx::ZERO, Epx::ZERO);
                }
                let zoom: f32 = self.resolved.zoom_of(pool.repeat);
                let (start, end): (Epx, Epx) = window.span(place, crate::layout::rows_spacing(page, &self.resolved, pool.repeat) / zoom);
                let top: Epx = rects[pool.repeat].y;
                (top + start * zoom, top + end * zoom)
            }
        }
    }

    /// The box of `node` as the items are now: `rects[node]`, moved by as
    /// much as its row has moved since that layout.
    ///
    /// Needed in a List with `row_height=`: a row lies where its item
    /// does, and the keyboard has just given it another one.
    pub(crate) fn rect_now(&self, page: &Page, node: NodeId, rects: &[RectEpx]) -> RectEpx {
        let was: RectEpx = rects[node];
        let Some((row, item, repeat)) = self.window_row_around(page, node) else { return was };
        let (top, bottom): (Epx, Epx) = self.span_at(page, item, rects, false);
        // The row itself, and a node the last layout gave no box.
        if node == row || was.h <= Epx::ZERO {
            return RectEpx { x: rects[repeat].x, y: top, w: rects[repeat].w, h: bottom - top };
        }
        RectEpx { y: was.y + (top - rects[row].y), ..was }
    }

    /// The row `node` is or sits in, in a List with `row_height=`: its
    /// root, the item it shows, and the `repeat` it came from.
    pub(crate) fn window_row_around(&self, page: &Page, node: NodeId) -> Option<(NodeId, RowAt, NodeId)> {
        if !self.has_windows {
            return None;
        }
        let mut at: NodeId = node;
        while at != NO_NODE && at.index() < page.nodes.len() {
            if let Some((pool, slot)) = self.row_made_at(at) {
                let window: &RowWindow = self.pools[pool].window.as_ref()?;
                let item: u32 = window.rows[slot as usize].item;
                return (item != NONE).then(|| (at, RowAt::Item { pool: pool as u32, item }, self.pools[pool].repeat));
            }
            at = page.declared_parent(at);
        }
        None
    }

    /// The items of the windowed `repeat` that show, first to last.
    pub(crate) fn items_shown(&self, repeat: NodeId) -> impl DoubleEndedIterator<Item = RowAt> + '_ {
        let pool: usize = self.pools.iter().position(|pool| pool.repeat == repeat).unwrap_or(0);
        self.items_at(pool, 0, u32::MAX)
    }

    /// The items that show after the item `row`, first to last. `row`
    /// itself may be under a closed row.
    pub(crate) fn items_after(&self, row: RowAt) -> impl DoubleEndedIterator<Item = RowAt> + '_ {
        let (pool, from): (usize, u32) = self.place_from(row, true);
        self.items_at(pool, from, u32::MAX)
    }

    /// The items that show before the item `row`, first to last. `row`
    /// itself may be under a closed row.
    pub(crate) fn items_before(&self, row: RowAt) -> impl DoubleEndedIterator<Item = RowAt> + '_ {
        let (pool, to): (usize, u32) = self.place_from(row, false);
        self.items_at(pool, 0, to)
    }

    /// The pool of the item `row`, and how many items that show come
    /// before it, itself counted too with `is_itself`.
    fn place_from(&self, row: RowAt, is_itself: bool) -> (usize, u32) {
        let RowAt::Item { pool, item } = row else { return (0, 0) };
        let shown: &[u32] = self.pools[pool as usize].window.as_ref().map_or(&[], |window| &window.shown);
        (pool as usize, shown.partition_point(|at| *at < item || (is_itself && *at == item)) as u32)
    }

    /// The items at the places `from..to` of pool `pool`.
    fn items_at(&self, pool: usize, from: u32, to: u32) -> impl DoubleEndedIterator<Item = RowAt> + '_ {
        let shown: &[u32] = self.pools.get(pool).and_then(|pool| pool.window.as_ref()).map_or(&[], |window| &window.shown);
        let to: usize = (to as usize).min(shown.len());
        shown[(from as usize).min(to)..to].iter().map(move |item| RowAt::Item { pool: pool as u32, item: *item })
    }

    /// A row with the nodes the row of the item `row` has: the one that
    /// shows it, else one that shows an item of the same type that is not
    /// disabled.
    ///
    /// Returns `None` when no such row is made.
    pub(crate) fn row_like(&self, page: &Page, row: RowAt) -> Option<NodeId> {
        let RowAt::Item { pool, item } = row else { return None };
        let of: &Pool = &self.pools[pool as usize];
        let window: &RowWindow = of.window.as_ref()?;
        let is_written = |row: u32| -> bool { !window.rows[row as usize].is_stale && of.live.contains(&row) };
        if let Some(row) = window.row_of_item(item).filter(|row| is_written(*row)) {
            return Some(of.slots[row as usize]);
        }
        let info: &RepeatInfo = page.repeats.iter().find(|r| r.node == of.repeat)?;
        let type_of = |at: u32| -> Option<u32> { type_of_item(page, info, &window.items[at as usize].item).ok() };
        let wanted: u32 = type_of(item)?;
        let found: u32 = of.live.iter().copied().find(|row| {
            let shows: u32 = window.rows[*row as usize].item;
            is_written(*row) && window.items[shows as usize].states & DISABLED == 0 && type_of(shows) == Some(wanted)
        })?;
        Some(of.slots[found as usize])
    }

    /// Whether the rows of the List of the item `row` take the keyboard's
    /// cursor.
    pub(crate) fn takes_item_keys(&self, page: &Page, row: RowAt) -> bool {
        let RowAt::Item { pool, .. } = row else { return false };
        self.pools[pool as usize].slots.first().is_some_and(|row| page.nodes[*row].focusable)
    }

    /// How much longer the rows of `list` are now than the last layout
    /// (`rects`) placed them; 0 for a List that makes every row.
    ///
    /// Needed where an offset is kept in its range between two layouts:
    /// a folder that opened has made the range longer already.
    pub(crate) fn rows_growth(&self, page: &Page, list: NodeId, rects: &[RectEpx]) -> Epx {
        let Some(pool) = self.window_pool(page, list).map(|pi| &self.pools[pi]) else { return Epx::ZERO };
        let Some(window) = &pool.window else { return Epx::ZERO };
        let zoom: f32 = self.resolved.zoom_of(pool.repeat);
        window.length(crate::layout::rows_spacing(page, &self.resolved, pool.repeat) / zoom) * zoom - rects[pool.repeat].h
    }

    /// The node of the row `row`. An item with no row gets one now: a row
    /// out of view, which the frame writes with the item's values before
    /// it shows.
    ///
    /// Needed by the keyboard, whose cursor sits on a node: the row it
    /// moves to may be far out of view.
    ///
    /// Returns `None` when no row can be given (every row is under a
    /// press).
    pub(crate) fn row_node(&mut self, page: &Page, row: RowAt) -> Option<NodeId> {
        let (pi, item): (usize, u32) = match row {
            RowAt::Made(node) => return Some(node),
            RowAt::Item { pool, item } => (pool as usize, item),
        };
        let mut window: Box<RowWindow> = self.pools[pi].window.take()?;
        let (first, end): (u32, u32) = window.given;
        let is_kept = |row: usize| -> bool { self.kept_nodes.iter().any(|node| page.is_under(*node, self.pools[pi].slots[row])) }; // declared on purpose: what the row's file wrote in it
        // The row farthest from the ones in view goes first.
        let found: Option<u32> = window.row_of_item(item).or_else(|| {
            let middle: u32 = first + (end - first) / 2;
            let distance = |row: &WindowRow| -> u32 { window.items.get(row.item as usize).map_or(u32::MAX, |item| item.place.abs_diff(middle)) };
            (0..window.rows.len()).filter(|row| !is_kept(*row)).max_by_key(|row| distance(&window.rows[*row])).map(|row| row as u32)
        });
        if let Some(row) = found && window.rows[row as usize].item != item {
            window.rows[row as usize] = WindowRow { item, is_stale: true };
            window.is_dirty = true;
            self.start_row(page, self.pools[pi].slots[row as usize], window.items[item as usize].states);
        }
        self.pools[pi].window = Some(window);
        found.map(|row| self.pools[pi].slots[row as usize])
    }

    /// Writes the states a List keeps by key (`SELECTED`, `OPENED`) from
    /// its items onto the rows that show them.
    fn show_window_states(&mut self, pi: usize) {
        let Some(window) = self.pools[pi].window.take() else { return };
        for (row, shows) in window.rows.iter().enumerate() {
            let Some(item) = window.items.get(shows.item as usize) else { continue };
            let root: NodeId = self.pools[pi].slots[row];
            self.write_state(root, SELECTED, item.states & SELECTED != 0, false);
            self.write_state(root, OPENED, item.states & OPENED != 0, false);
        }
        self.pools[pi].window = Some(window);
    }

    /// Whether `list` makes rows only for the items in view.
    pub(crate) fn has_windowed_rows(&self, page: &Page, list: NodeId) -> bool {
        self.window_pool(page, list).is_some()
    }

    /// The pool of `list`'s rows when it makes rows only for the items in
    /// view.
    fn window_pool(&self, page: &Page, list: NodeId) -> Option<usize> {
        if !self.has_windows {
            return None;
        }
        self.pools.iter().position(|pool| pool.window.is_some() && row_holder_above(page, pool.repeat) == Some(list))
    }

    /// The pool of the `repeat` a Tree's rows come from.
    fn tree_pool(&self, page: &Page, tree: NodeId) -> Option<usize> {
        self.pools.iter().position(|p| p.repeat != tree && page.is_under(p.repeat, tree)) // declared on purpose: a repeat belongs to the Tree that wrote it
    }

    /// Reads the rows of `tree` into `tree_rows`, in the order they lie
    /// (each `TreeItem` line the file writes out, and the rows of its
    /// `repeat` where the `repeat` is written), and the `level=` of each
    /// into `tree_levels`, by the row's node: what the file writes on
    /// the row's line, then what an item or code wrote over it.
    ///
    /// Needed so a pass over a Tree's rows reads each row's level in one
    /// step: read one row at a time, each read walks every write of the
    /// page.
    ///
    /// Allocates nothing once the two lists have their room.
    fn read_tree_rows(&mut self, page: &Page, tree: NodeId) {
        let mut rows: Vec<TreeRow> = std::mem::take(&mut self.tree_rows);
        rows.clear();
        for child in page.children(tree) {
            match page.nodes[child].kind {
                Kind::TreeItem => {
                    if let Some(at) = self.tree_written.iter().position(|(row, ..)| *row == child) {
                        rows.push(TreeRow { node: child, pool: WRITTEN_ROW, at: at as u32 });
                    }
                }
                Kind::Repeat => {
                    // A windowed repeat's rows are its items, read where
                    // they are folded.
                    if let Some(pi) = self.pools.iter().position(|p| p.repeat == child && p.window.is_none()) {
                        let pool: &Pool = &self.pools[pi];
                        rows.extend(pool.live.iter().map(|slot| TreeRow { node: pool.slots[*slot as usize], pool: pi as u32, at: *slot }));
                    }
                }
                _ => {}
            }
        }
        self.tree_levels.clear();
        self.tree_levels.resize(page.nodes.len(), 0);
        // Every row of a `repeat` is a copy of one line, so one row's
        // file word is every row's.
        let mut of_repeat: Option<u16> = None;
        for row in &rows {
            self.tree_levels[row.node.index()] = if row.pool == WRITTEN_ROW { level_of(page.prop(row.node, PropKey::Level)) } else { *of_repeat.get_or_insert_with(|| level_of(page.prop(row.node, PropKey::Level))) };
        }
        for (node, prop) in &self.writes {
            if prop.key == PropKey::Level && let Some(level) = self.tree_levels.get_mut(node.index()) {
                *level = level_of(Some(prop.value));
            }
        }
        self.tree_rows = rows;
    }

    /// Brings every row of `tree` in line with the rows that are open:
    /// a row is `opened` when it is no leaf and is open, and folded
    /// away (`FOLDED`, no room) when a row above it that it belongs to
    /// is not open. A row belongs to the nearest row before it of a
    /// smaller `level=`.
    ///
    /// `from_keys`: each row is open when its key is among the Tree's
    /// open keys (after `set_items`, after code wrote the keys). Without
    /// it a row is open when its state says so (after a tap flipped
    /// one), and no key is compared.
    ///
    /// Needed in one place so every road that changes what is open (a
    /// tap, a key, code, fresh rows) shows the same rows.
    ///
    /// Allocates nothing once `tree_rows` and `tree_levels` have their
    /// room.
    fn fold_tree(&mut self, page: &Page, tree: NodeId, from_keys: bool) {
        self.note_rows_changed(tree);
        self.read_tree_rows(page, tree);
        if let Some(pi) = self.window_pool(page, tree) {
            return self.fold_windowed_tree(page, tree, pi, from_keys);
        }
        if self.tree_rows.is_empty() {
            return;
        }
        let at: Option<usize> = self.tree_open.iter().position(|(n, _)| *n == tree);
        let open: Vec<ItemKey> = at.map(|at| std::mem::take(&mut self.tree_open[at].1)).unwrap_or_default();
        // The level of the nearest row above that is shown and not open:
        // every deeper row after it is folded away.
        let mut closed_level: Option<u16> = None;
        for place in 0..self.tree_rows.len() {
            let TreeRow { node: row, pool, at: kept } = self.tree_rows[place];
            let level: u16 = self.tree_levels[row.index()];
            let opens: bool = !self.has(row, LEAF);
            let is_folded: bool = closed_level.is_some_and(|closed| level > closed);
            if !is_folded {
                closed_level = None;
            }
            let is_open: bool = opens
                && if from_keys {
                    let key: Option<&ItemKey> = if pool == WRITTEN_ROW { Some(&self.tree_written[kept as usize].2) } else { self.pools[pool as usize].keyed[kept as usize].as_ref().map(|(key, _)| key) };
                    key.is_some_and(|key| open.contains(key))
                } else {
                    self.has(row, OPENED)
                };
            self.write_state(row, OPENED, is_open, false);
            self.write_state(row, FOLDED, is_folded, false);
            if !is_folded && opens && !is_open {
                closed_level = Some(level);
            }
        }
        if let Some(at) = at {
            self.tree_open[at].1 = open;
        }
    }

    /// `fold_tree` for a Tree that makes rows only for the items in view
    /// (`row_height=`): the rows its file writes out fold as any, and the
    /// items that show are listed anew, each where it lies.
    ///
    /// One pass over the items, with no node of theirs read: 10,000 files
    /// in closed folders cost a few compares each.
    fn fold_windowed_tree(&mut self, page: &Page, tree: NodeId, pi: usize, from_keys: bool) {
        let mut window: Box<RowWindow> = self.pools[pi].window.take().expect("asked by the caller");
        let at: Option<usize> = self.tree_open.iter().position(|(n, _)| *n == tree);
        let open: Vec<ItemKey> = at.map(|at| std::mem::take(&mut self.tree_open[at].1)).unwrap_or_default();
        if from_keys {
            window.set_bit_by_keys(OPENED, &open);
        }
        window.start_shown();
        let mut closed_level: Option<u16> = None;
        // Whether a row at `level` is folded away, and what a row that is
        // not means for the rows after it.
        let mut fold = |level: u16, is_open: bool, opens: bool| -> bool {
            let is_folded: bool = closed_level.is_some_and(|closed| level > closed);
            if !is_folded {
                closed_level = (opens && !is_open).then_some(level);
            }
            is_folded
        };
        let mut written: usize = 0;
        for child in page.children(tree) {
            match page.nodes[child].kind {
                Kind::TreeItem => {
                    let Some(TreeRow { node: row, at: kept, .. }) = self.tree_rows.get(written).copied() else { continue };
                    written += 1;
                    let opens: bool = !self.has(row, LEAF);
                    let is_open: bool = opens && if from_keys { open.contains(&self.tree_written[kept as usize].2) } else { self.has(row, OPENED) };
                    let is_folded: bool = fold(self.tree_levels[row.index()], is_open, opens);
                    self.write_state(row, OPENED, is_open, false);
                    self.write_state(row, FOLDED, is_folded, false);
                }
                Kind::Repeat => {
                    for at in 0..window.items.len() as u32 {
                        let item: &mut WindowItem = &mut window.items[at as usize];
                        let opens: bool = item.states & LEAF == 0;
                        // Its key may be among the open ones: code, or an
                        // item that was a folder before.
                        if !opens {
                            item.states &= !OPENED;
                        }
                        let is_folded: bool = fold(item.level, item.states & OPENED != 0, opens);
                        window.show(at, !is_folded);
                    }
                }
                _ => {}
            }
        }
        if let Some(at) = at {
            self.tree_open[at].1 = open;
        }
        self.pools[pi].window = Some(window);
        self.show_window_states(pi);
        self.dirty = true;
    }

    /// `fold_tree` for every Tree of the page that has rows: each Tree
    /// with a `repeat` that has been handed items, and each Tree with a
    /// row its file writes out.
    fn fold_trees(&mut self, page: &Page) {
        for pi in 0..self.pools.len() {
            if let Some(tree) = tree_above(page, self.pools[pi].repeat) {
                self.fold_tree(page, tree, true);
            }
        }
        for at in 0..self.tree_written.len() {
            let tree: NodeId = self.tree_written[at].1;
            // Once a Tree: its written rows lie one after the other. A
            // Tree whose `repeat` has a pool was folded above.
            let is_first: bool = at == 0 || self.tree_written[at - 1].1 != tree;
            if is_first && self.tree_pool(page, tree).is_none() {
                self.fold_tree(page, tree, true);
            }
        }
    }

    /// The keys of the rows of `tree` that are open, in the order they
    /// opened. A key whose row is not among the rows now is kept: its
    /// row is open when it comes back.
    ///
    /// Needed by code that saves which folders are open, and hands them
    /// back with `set_opened_keys` at the next start.
    pub fn opened_keys(&self, tree: impl NodeName) -> &[ItemKey] {
        let tree: NodeId = tree.node();
        self.tree_open.iter().find(|(n, _)| *n == tree).map_or(&[], |(_, keys)| keys.as_slice())
    }

    /// Whether the row of `tree` with key `key` is open.
    pub fn is_opened(&self, tree: impl NodeName, key: &ItemKey) -> bool {
        self.opened_keys(tree).contains(key)
    }

    /// Opens (`on`) or closes the row of `tree` with key `key`, from
    /// code. Raises no event: `on:open=` is a tap's and a key's.
    ///
    /// A key with no row now is kept, and its row is open when it comes
    /// (open a folder, then hand its rows).
    ///
    /// Returns whether anything changed.
    pub fn set_opened(&mut self, page: &Page, tree: impl NodeName, key: &ItemKey, on: bool) -> bool {
        let tree: NodeId = tree.node();
        let at: usize = match self.tree_open.iter().position(|(n, _)| *n == tree) {
            Some(at) => at,
            None => {
                self.tree_open.push((tree, Vec::new()));
                self.tree_open.len() - 1
            }
        };
        let keys: &mut Vec<ItemKey> = &mut self.tree_open[at].1;
        let was: bool = keys.contains(key);
        if was == on {
            return false;
        }
        if on {
            keys.push(key.clone());
        } else {
            keys.retain(|k| k != key);
        }
        self.fold_tree(page, tree, true);
        true
    }

    /// Makes `keys` the open rows of `tree`, and closes every other row.
    /// Raises no event.
    ///
    /// Needed to put a tree back as it was saved (`opened_keys`) in
    /// one call, before or after its rows are handed.
    pub fn set_opened_keys(&mut self, page: &Page, tree: impl NodeName, keys: &[ItemKey]) {
        let tree: NodeId = tree.node();
        match self.tree_open.iter_mut().find(|(n, _)| *n == tree) {
            Some((_, open)) => {
                open.clear();
                open.extend_from_slice(keys);
            }
            None => self.tree_open.push((tree, keys.to_vec())),
        }
        self.fold_tree(page, tree, true);
    }

    /// What a tap or Enter does to the open side of `row`, a Tree's row:
    /// a row that is no leaf flips, and the rows under it show or fold
    /// away.
    ///
    /// Returns the row's new side, or `None` for a leaf (nothing
    /// changed).
    pub(crate) fn flip_opened(&mut self, page: &Page, row: NodeId) -> Option<bool> {
        let on: bool = !self.has(row, OPENED);
        self.write_opened(page, row, on).then_some(on)
    }

    /// Opens or closes `row` as a tap or a key does. Returns whether the
    /// row changed: `false` for a leaf, a row with no key, and a row on
    /// that side already.
    pub(crate) fn write_opened(&mut self, page: &Page, row: NodeId, on: bool) -> bool {
        let Some(tree) = tree_above(page, row) else { return false };
        if self.has(row, LEAF) || self.has(row, OPENED) == on {
            return false;
        }
        let Some(key) = self.item_key_by_id(page, row).cloned() else { return false };
        let at: usize = match self.tree_open.iter().position(|(n, _)| *n == tree) {
            Some(at) => at,
            None => {
                self.tree_open.push((tree, Vec::new()));
                self.tree_open.len() - 1
            }
        };
        let keys: &mut Vec<ItemKey> = &mut self.tree_open[at].1;
        if on {
            if !keys.contains(&key) {
                keys.push(key);
            }
        } else {
            keys.retain(|k| k != &key);
        }
        self.write_state(row, OPENED, on, false);
        if let RowAt::Item { pool, item } = self.row_at(page, row) && let Some(window) = &mut self.pools[pool as usize].window {
            let states: &mut u16 = &mut window.items[item as usize].states;
            *states = if on { *states | OPENED } else { *states & !OPENED };
        }
        // The rows' own states say what is open: no key is compared.
        self.fold_tree(page, tree, false);
        true
    }

    /// The row a Tree's row belongs to (the nearest row before it of a
    /// smaller level), or the first row that belongs to it (`inside`:
    /// the next row, when it is deeper).
    ///
    /// Needed by the Left and Right keys: Left on a closed row goes to
    /// the row it belongs to, Right on an open one to its first row.
    ///
    /// Returns `None` for a row of the Tree's first level (no row it
    /// belongs to), and for a row with no row inside.
    pub(crate) fn tree_row_beside(&mut self, page: &Page, row: NodeId, inside: bool) -> Option<RowAt> {
        let tree: NodeId = tree_above(page, row)?;
        self.read_tree_rows(page, tree);
        let level_at = |row: RowAt| -> u16 {
            match row {
                RowAt::Made(node) => self.tree_levels[node.index()],
                RowAt::Item { pool, item } => self.window_item(pool, item).map_or(0, |item| item.level),
            }
        };
        let rows: Vec<RowAt> = self.rows_in_order(page, tree);
        let from: RowAt = self.row_at(page, row);
        let place: usize = rows.iter().position(|other| *other == from)?;
        let level: u16 = level_at(from);
        if inside {
            return rows.get(place + 1).copied().filter(|next| level_at(*next) > level);
        }
        rows[..place].iter().rev().copied().find(|above| level_at(*above) < level)
    }

    /// The tabs of `tabs` as they lie, first to last: each `Tab` its
    /// file writes out, and the rows of its `repeat` where the `repeat`
    /// is written.
    ///
    /// Allocates the list: for a pick, a key, a test; never each frame.
    pub fn tab_rows(&self, page: &Page, tabs: impl NodeName) -> Vec<NodeId> {
        if let Some((rows, _)) = self.dock_tabs(page, tabs.node()) {
            return rows;
        }
        let mut out: Vec<NodeId> = Vec::new();
        let Some(rows) = crate::layout::rows_box(page, tabs.node()) else { return out };
        for c in page.children(rows) {
            match page.nodes[c].kind {
                Kind::Tab => out.push(c),
                Kind::Repeat => {
                    if let Some(pool) = self.pools.iter().find(|p| p.repeat == c) {
                        out.extend(pool.live.iter().map(|s| pool.slots[*s as usize]));
                    }
                }
                _ => {}
            }
        }
        out
    }

    /// The tab that shows where `tab` is: of the `Tabs` `tabs`, or in the
    /// group of the Dock `tabs` that has `tab`.
    pub(crate) fn tab_shown_beside(&self, page: &Page, tabs: NodeId, tab: NodeId) -> Option<NodeId> {
        if page.nodes[tabs].kind == Kind::Dock {
            return self.docks.iter().find_map(|dock| dock.shown_beside(tab));
        }
        self.tab_rows(page, tabs).into_iter().find(|row| self.has(*row, SELECTED))
    }

    /// Which tab `node` is, or sits in: its place among the `Tab` lines of
    /// its `Tabs`, and its row's key when its `repeat` made it.
    ///
    /// Needed to make the handler of an event on a tab or on a node
    /// inside one, which carries the tab first (`Handler::TabClosed(Tab)`,
    /// `HandlerName::from_tab_event`).
    ///
    /// Returns `None` for a node in no tab.
    pub fn tab_of(&self, page: &Page, node: NodeId) -> Option<(u16, Option<ItemKey>)> {
        // A menu's item is in the tab its menu was opened on, whose item is
        // the one it was opened with.
        let of_menu: Option<(NodeId, Option<&ItemKey>)> = page.node_and_around(node).find_map(|at| self.row_of_menu(at).map(|(key, _)| (self.written_in(page, at), key)));
        let (node, key): (NodeId, Option<&ItemKey>) = of_menu.unwrap_or((node, None));
        let tab: NodeId = crate::input::tab_above(page, node)?;
        Some((page.nodes[tab].choice_place, key.or_else(|| self.item_key_by_id(page, tab)).cloned()))
    }

    /// The picked tab of `tabs`: its `Tab` node.
    ///
    /// Returns `None` for a Tabs with no tab.
    pub fn picked_tab_row(&self, page: &Page, tabs: impl NodeName) -> Option<NodeId> {
        let tabs: NodeId = tabs.node();
        if let Some((_, picked)) = self.dock_tabs(page, tabs) {
            return picked;
        }
        if let Some(pick) = self.tab_picks.iter().find(|p| p.tabs == tabs) && pick.row != NO_NODE {
            return Some(pick.row);
        }
        self.tab_rows(page, tabs).into_iter().find(|row| self.has(*row, SELECTED))
    }

    /// The picked tab of `tabs`, as the enum the build wrote for it.
    ///
    /// Returns `None` for a Tabs with no tab.
    pub fn picked_tab<T: crate::tabs::TabName>(&self, page: &Page, tabs: crate::tabs::TabsName<T>) -> Option<T> {
        let row: NodeId = self.picked_tab_row(page, tabs)?;
        T::from_tab(page.nodes[row].choice_place, self.item_key(page, row).cloned())
    }

    /// Picks `tab` of `tabs` from code: `rt.pick_tab(&page, NAMES.tabs,
    /// &Tab::Open(key))`. The tab is drawn over its neighbours and
    /// brought into view in the next frame.
    ///
    /// A tab of the `repeat` whose row is not there yet (code picks a
    /// project, then hands the list its items) is kept in mind: it is
    /// picked when its row arrives (`set_items`), and the tab picked
    /// now stays until then.
    ///
    /// A hidden pane of a Dock shows again when it is picked.
    ///
    /// Raises no event: a write from code never does.
    ///
    /// Returns true when the picked tab changed now.
    pub fn pick_tab<T: crate::tabs::TabName>(&mut self, page: &Page, tabs: crate::tabs::TabsName<T>, tab: &T) -> bool {
        let tabs: NodeId = tabs.node();
        let (place, key): (u16, Option<&ItemKey>) = (tab.place(), tab.key());
        if page.nodes[tabs].kind == Kind::Dock {
            return match (self.dock_tab(page, tabs, place, key), key) {
                (Some(tab), _) => self.pick_dock_tab(page, tabs, tab),
                (None, Some(key)) => {
                    self.want_dock_tab(page, tabs, place, key.clone());
                    false
                }
                (None, None) => false,
            };
        }
        let row: Option<NodeId> = self.tab_rows(page, tabs).into_iter().find(|row| page.nodes[*row].choice_place == place && self.item_key(page, *row) == key);
        match row {
            Some(row) => self.pick_tab_row(page, tabs, row),
            None => {
                let order: usize = self.tab_picks.iter().find(|p| p.tabs == tabs).map_or(0, |p| p.order);
                self.tab_picks.retain(|p| p.tabs != tabs);
                self.tab_picks.push(TabPick { tabs, row: NO_NODE, place, key: key.cloned(), order });
                false
            }
        }
    }

    /// Picks the tab `row` of `tabs`: it holds `selected`, the tab
    /// picked before lets go of it, `row` is drawn over its neighbours
    /// and is brought into view in the next frame. A tap, a key and code
    /// pick through here.
    ///
    /// Returns false when `row` was the picked tab already.
    pub(crate) fn pick_tab_row(&mut self, page: &Page, tabs: NodeId, row: NodeId) -> bool {
        if page.nodes[tabs].kind == Kind::Dock {
            return self.pick_dock_tab(page, tabs, row);
        }
        let rows: Vec<NodeId> = self.tab_rows(page, tabs);
        let was: Option<NodeId> = rows.iter().copied().find(|r| self.has(*r, SELECTED));
        let is_kept: bool = self.tab_picks.iter().any(|p| p.tabs == tabs && p.row == row);
        if was == Some(row) && is_kept {
            return false;
        }
        self.show_tab_pick(page, tabs, &rows, Some(row));
        was != Some(row)
    }

    /// Brings a Tabs' pick in line with its tabs after its `repeat` got
    /// its rows (`set_items`): the tab picked by key is picked on the row
    /// that holds the key now; when that item is gone, the tab before
    /// it is picked (the first, when it was the first); a Tabs with no
    /// pick gets its first tab.
    ///
    /// Needed because a row is reused for another item, so `selected`
    /// stays with a row's node and not with its key, and because one
    /// tab is always picked.
    fn settle_tab_pick(&mut self, page: &Page, tabs: NodeId) {
        let rows: Vec<NodeId> = self.tab_rows(page, tabs);
        let kept: Option<TabPick> = self.tab_picks.iter().find(|p| p.tabs == tabs).cloned();
        let row: Option<NodeId> = match &kept {
            Some(pick) => {
                let found: Option<NodeId> = rows.iter().copied().find(|r| page.nodes[*r].choice_place == pick.place && self.item_key(page, *r) == pick.key.as_ref());
                match found {
                    Some(row) => Some(row),
                    // A pick whose row never came stays in mind; what is
                    // shown now is kept.
                    None if pick.row == NO_NODE => {
                        let shown: Option<NodeId> = rows.iter().copied().find(|r| self.has(*r, SELECTED) && self.item_key(page, *r).is_none()).or(rows.first().copied());
                        self.show_tab_rows(tabs, &rows, shown);
                        return;
                    }
                    None if rows.is_empty() => None,
                    None => Some(rows[pick.order.saturating_sub(1).min(rows.len() - 1)]),
                }
            }
            // No pick made yet: the written tab the file starts on, else
            // the first tab.
            None => rows.iter().copied().find(|r| self.has(*r, SELECTED) && self.item_key(page, *r).is_none()).or(rows.first().copied()),
        };
        self.show_tab_pick(page, tabs, &rows, row);
    }

    /// Makes `row` the picked tab of `tabs` and keeps it: by its place
    /// and key, and by where it lies among `rows`.
    fn show_tab_pick(&mut self, page: &Page, tabs: NodeId, rows: &[NodeId], row: Option<NodeId>) {
        self.show_tab_rows(tabs, rows, row);
        self.tab_picks.retain(|p| p.tabs != tabs);
        let Some(row) = row else { return };
        let order: usize = rows.iter().position(|r| *r == row).unwrap_or(0);
        self.tab_picks.push(TabPick { tabs, row, place: page.nodes[row].choice_place, key: self.item_key(page, row).cloned(), order });
    }

    /// Shows `row` as the picked tab among `rows`: it alone holds
    /// `selected` and is drawn over the others, and it is brought into
    /// view in the next frame.
    fn show_tab_rows(&mut self, tabs: NodeId, rows: &[NodeId], row: Option<NodeId>) {
        for r in rows {
            let on: bool = Some(*r) == row;
            self.set_state_by_id(*r, SELECTED, on);
            self.set_raise_by_id(*r, if on { 1 } else { 0 });
        }
        if row.is_some() && !self.tab_reveal.contains(&tabs) {
            self.tab_reveal.push(tabs);
        }
    }

    /// Brings the picked tab of each Tabs whose pick changed into view,
    /// with the rectangles of the frame being made.
    ///
    /// Needed in the frame the pick changed, after its layout: a tab
    /// opened this frame has no rectangle before.
    ///
    /// Returns true when a Tabs was panned: the frame is resolved and
    /// laid out once more before it is drawn.
    fn reveal_picked_tabs(&mut self, page: &Page, rects: &[RectEpx]) -> bool {
        let mut is_panned: bool = false;
        let mut owed: Vec<NodeId> = std::mem::take(&mut self.tab_reveal);
        for tabs in owed.drain(..) {
            if let Some(row) = self.picked_tab_row(page, tabs) {
                // Along the way the tabs lie only: sideways for a strip.
                let pans: (bool, bool) = crate::layout::scroll_axes_of(page, self.resolved(), tabs);
                is_panned |= self.scroll_into_view_along(tabs, crate::layout::viewport_of(page, rects, tabs), row, rects, Epx::ZERO, pans);
            }
        }
        self.tab_reveal = owed;
        is_panned
    }

    /// The rows a List owns right now, display order: every live row of
    /// every repeat under it (statics are never rows), but not those of a
    /// List or a Tree inside it, which owns its own. A Tree's: each
    /// `TreeItem` line its file writes out too, where it lies among
    /// them.
    pub fn list_rows(&self, page: &Page, list: NodeId) -> Vec<NodeId> {
        let mut out = Vec::new();
        if page.nodes[list].kind == Kind::Tree {
            for child in page.children(list) {
                match page.nodes[child].kind {
                    Kind::TreeItem => out.push(child),
                    Kind::Repeat => {
                        if let Some(pool) = self.pools.iter().find(|p| p.repeat == child) {
                            out.extend(pool.rows_shown());
                        }
                    }
                    _ => {}
                }
            }
            return out;
        }
        // Needed for a Dock with a List in one of its panes: a key both have
        // led to the List's row.
        let is_own = |repeat: NodeId| -> bool { std::iter::successors(Some(page.declared_parent(repeat)), |node| Some(page.declared_parent(*node))).take_while(|node| *node != list && *node != NO_NODE).all(|node| !page.nodes[node].kind.holds_rows()) };
        for p in &self.pools {
            if p.repeat != list && page.is_under(p.repeat, list) && is_own(p.repeat) { // declared on purpose: a repeat belongs to the List that wrote it
                out.extend(p.rows_shown());
            }
        }
        out
    }

    /// The rows of `holder` (a List, a Tree or a Tabs) that the keyboard
    /// walks, first to last: a Tree's rows under a closed row are left
    /// out.
    ///
    /// Allocates the list: for a key or a click, never each frame.
    pub(crate) fn rows_in_order(&self, page: &Page, holder: NodeId) -> Vec<RowAt> {
        let Some(pi) = self.window_pool(page, holder) else {
            let rows: Vec<NodeId> = if matches!(page.nodes[holder].kind, Kind::Tabs | Kind::Dock) { self.tab_rows(page, holder) } else { self.list_rows(page, holder) };
            return rows.into_iter().filter(|row| !self.has(*row, FOLDED)).map(RowAt::Made).collect();
        };
        let Some(window) = &self.pools[pi].window else { return Vec::new() };
        let items = window.shown.iter().map(|item| RowAt::Item { pool: pi as u32, item: *item });
        if page.nodes[holder].kind != Kind::Tree {
            return items.collect();
        }
        // A Tree's own lines lie among its items.
        let mut rows: Vec<RowAt> = Vec::with_capacity(window.shown.len());
        for child in page.children(holder) {
            match page.nodes[child].kind {
                Kind::TreeItem if !self.has(child, FOLDED) => rows.push(RowAt::Made(child)),
                Kind::Repeat => rows.extend(items.clone()),
                _ => {}
            }
        }
        rows
    }

    /// Whether `list` takes many rows picked at once (`select=many`).
    pub(crate) fn selects_many(&self, page: &Page, list: NodeId) -> bool {
        self.select_mode(page, list) == "many"
    }

    /// Puts `keys` in place of `list`'s selection and lights the rows
    /// that have one of them.
    ///
    /// The caller vouches for `keys`: each once, and no more than the
    /// List's `select=` takes.
    ///
    /// Returns whether the selection changed.
    fn write_selection(&mut self, page: &Page, list: NodeId, keys: Vec<ItemKey>) -> bool {
        match self.list_sel.iter_mut().find(|(n, _)| *n == list) {
            Some(entry) if entry.1 == keys => return false,
            Some(entry) => entry.1 = keys,
            None if keys.is_empty() => return false,
            None => self.list_sel.push((list, keys)),
        }
        self.apply_selected(page, list);
        true
    }

    /// Picks `row` and no other row of `list`: a mouse's plain click
    /// under `select=many`.
    ///
    /// Returns whether the selection changed.
    pub(crate) fn pick_alone(&mut self, page: &Page, list: NodeId, row: NodeId) -> bool {
        match self.item_key_by_id(page, row).cloned() {
            Some(key) => self.write_selection(page, list, vec![key]),
            None => false,
        }
    }

    /// Picks every row that shows from the row with the key `from` to
    /// the row `to`, both with them: a click or an arrow with Shift under
    /// `select=many`. With `is_added` the rows picked before stay
    /// picked; without it the range is the whole selection.
    ///
    /// A `from` with no row that shows (its item gone, or folded away)
    /// picks `to` alone.
    ///
    /// Returns whether the selection changed.
    pub(crate) fn pick_range(&mut self, page: &Page, list: NodeId, from: &ItemKey, to: NodeId, is_added: bool) -> bool {
        let rows: Vec<RowAt> = self.rows_in_order(page, list);
        let to: RowAt = self.row_at(page, to);
        let Some(end) = rows.iter().position(|row| *row == to) else { return false };
        let start: usize = rows.iter().position(|row| self.key_at(page, *row) == Some(from)).unwrap_or(end);
        let mut keys: Vec<ItemKey> = if is_added { self.list_sel.iter().find(|(n, _)| *n == list).map(|(_, kept)| kept.clone()).unwrap_or_default() } else { Vec::new() };
        // The keys of a range are each once already: only the rows
        // picked before can hold one of them.
        let kept: usize = keys.len();
        for row in &rows[start.min(end)..=start.max(end)] {
            if let Some(key) = self.key_at(page, *row) && !keys[..kept].contains(key) {
                keys.push(key.clone());
            }
        }
        self.write_selection(page, list, keys)
    }

    /// Picks every row of `list` that shows: Ctrl+A under `select=many`.
    ///
    /// Returns whether the selection changed.
    pub(crate) fn pick_all(&mut self, page: &Page, list: NodeId) -> bool {
        let keys: Vec<ItemKey> = self.rows_in_order(page, list).into_iter().filter_map(|row| self.key_at(page, row).cloned()).collect();
        self.write_selection(page, list, keys)
    }

    /// Writes a List's selection from code — one write path with the tap
    /// (the addon's `_write_selected`). Refusals (G9104) keep the last
    /// good selection, never a half-applied write: `select=off` has no
    /// selection to write, `one` takes at most one key, duplicates are
    /// refused. Key SHAPE is the type's own guarantee (`ItemKey` is a
    /// string or a whole number — the addon checks that at its Variant
    /// surface).
    ///
    /// Returns whether the selection actually changed — the addon fires
    /// `change` exactly then and a same-value write is silent; a host
    /// notifies off this bool the same way.
    pub fn set_selected(&mut self, page: &Page, list: NodeId, keys: &[ItemKey]) -> Result<bool, String> {
        let mode: &str = self.select_mode(page, list);
        let name = page.str(page.nodes[list].name);
        if mode == "off" {
            return Err(format!("G9104: `{name}` has select=off — no selection to write (activation still fires)"));
        }
        if mode == "one" && keys.len() > 1 {
            return Err(format!("G9104: `{name}` has select=one — write one key or none, got {}", keys.len()));
        }
        for (i, k) in keys.iter().enumerate() {
            if keys[..i].contains(k) {
                return Err(format!("G9104: duplicate key {k:?} in `{name}`'s selection"));
            }
        }
        let cur = self.list_sel.iter().find(|(n, _)| *n == list).map(|(_, k)| k.as_slice()).unwrap_or(&[]);
        if cur == keys {
            return Ok(false);
        }
        match self.list_sel.iter_mut().find(|(n, _)| *n == list) {
            Some(e) => e.1 = keys.to_vec(),
            None => self.list_sel.push((list, keys.to_vec())),
        }
        self.apply_selected(page, list);
        Ok(true)
    }

    /// A List's `select` mode: the word code wrote last, else the file's,
    /// else `one`.
    pub(crate) fn select_mode<'p>(&self, page: &'p Page, list: NodeId) -> &'p str {
        let written: Option<Value> = self.writes.iter().rev().find(|(n, p)| *n == list && p.key == PropKey::Select).map(|(_, p)| p.value);
        written.or_else(|| page.prop(list, PropKey::Select)).and_then(|v| v.word(page, PropKey::Select)).unwrap_or("one")
    }

    /// Brings a List's selection in line with its `select` mode after
    /// code changed the mode: `off` holds no selection, `one` holds the
    /// first selected row in the List's order, `many` keeps them all.
    ///
    /// Needed because a tap only ever adds or flips one row: without this
    /// the rows picked under the old mode stay picked for good under
    /// `off`, and two stay picked under `one`.
    fn settle_selection(&mut self, page: &Page, list: NodeId) {
        let keep: usize = match self.select_mode(page, list) {
            "off" => 0,
            "one" => 1,
            _ => return,
        };
        let keys: Vec<ItemKey> = self.selected_keys(page, list);
        if keys.len() <= keep {
            return;
        }
        if let Some(e) = self.list_sel.iter_mut().find(|(n, _)| *n == list) {
            e.1 = keys[..keep].to_vec();
        }
        self.apply_selected(page, list);
    }

    /// A List's live selection (the addon's `selected` read-back):
    /// present keys in collection order, then inert keys in the order
    /// they entered the selection.
    pub fn selected_keys(&self, page: &Page, list: NodeId) -> Vec<ItemKey> {
        let Some((_, sel)) = self.list_sel.iter().find(|(n, _)| *n == list) else { return Vec::new() };
        let mut out: Vec<ItemKey> = Vec::new();
        // The items, made rows or not, each with its picked side.
        if let Some(window) = self.window_pool(page, list).and_then(|pi| self.pools[pi].window.as_ref()) {
            out.extend(self.tree_written.iter().filter(|(row, tree, _)| *tree == list && self.has(*row, SELECTED)).map(|(.., key)| key.clone()));
            out.extend(window.items.iter().filter(|item| item.states & SELECTED != 0).map(|item| item.key.clone()));
            out.extend(sel.iter().filter(|key| window.find(key).is_none() && !self.tree_written.iter().any(|(_, tree, written)| *tree == list && written == *key)).cloned());
            return out;
        }
        for row in self.list_rows(page, list) {
            if let Some(k) = self.item_key(page, row) && sel.contains(k) && !out.contains(k) {
                out.push(k.clone());
            }
        }
        for k in sel {
            if !out.contains(k) {
                out.push(k.clone());
            }
        }
        out
    }

    /// A tap's selection side effect on `row` (spec §5, user call
    /// 2026-07-15): `one` selects it — a re-tap stays selected, the radio
    /// doctrine — `many` toggles it, `off` nothing. Returns whether the
    /// selection changed (the caller fires `change` exactly then).
    pub fn tap_select(&mut self, page: &Page, list: NodeId, row: NodeId) -> bool {
        let mode: &str = self.select_mode(page, list);
        let was = self.has(row, SELECTED);
        let flips = match mode {
            "one" => !was,
            "many" => true,
            _ => false,
        };
        if !flips {
            return false;
        }
        let on = !was;
        if let Some(k) = self.item_key(page, row).cloned() {
            let e = match self.list_sel.iter_mut().find(|(n, _)| *n == list) {
                Some(e) => e,
                None => {
                    self.list_sel.push((list, Vec::new()));
                    self.list_sel.last_mut().unwrap()
                }
            };
            if mode == "one" {
                e.1.clear();
                e.1.push(k);
            } else if on {
                if !e.1.contains(&k) {
                    e.1.push(k);
                }
            } else {
                e.1.retain(|x| x != &k);
            }
        }
        if self.window_pool(page, list).is_some() {
            self.apply_selected(page, list);
            return true;
        }
        if mode == "one" {
            for r in self.list_rows(page, list) {
                if r != row {
                    self.set_state(r, SELECTED, false);
                }
            }
        }
        self.set_state(row, SELECTED, on);
        true
    }

    /// Sets each row's SELECTED to its key's membership in the List's
    /// selection — the state IS the look (`when selected`), so styles
    /// re-assert wherever this runs (code write, reconcile). Rows with
    /// no key (the counted `set_count` form) clear here: keyed memory
    /// cannot vouch for them.
    fn apply_selected(&mut self, page: &Page, list: NodeId) {
        // Sorted once, so each row is one search: a range of a thousand
        // rows is no million compares.
        let mut keys: Vec<ItemKey> = self.list_sel.iter().find(|(n, _)| *n == list).map(|(_, k)| k.clone()).unwrap_or_default();
        if let Some(pi) = self.window_pool(page, list) {
            if let Some(window) = &mut self.pools[pi].window {
                window.set_bit_by_keys(SELECTED, &keys);
            }
            for at in 0..self.tree_written.len() {
                let (row, tree, key): &(NodeId, NodeId, ItemKey) = &self.tree_written[at];
                if *tree == list {
                    let (row, is_picked): (NodeId, bool) = (*row, keys.contains(key));
                    self.set_state(row, SELECTED, is_picked);
                }
            }
            return self.show_window_states(pi);
        }
        keys.sort_unstable_by(key_order);
        for row in self.list_rows(page, list) {
            let on = self.item_key(page, row).is_some_and(|k| keys.binary_search_by(|have| key_order(have, k)).is_ok());
            self.set_state(row, SELECTED, on);
        }
    }

    /// Writes one item's `$item.<field>` values onto a slot through the
    /// write layer (`set_text` for text — the owned string mutates in
    /// place, so equal-shape churn allocates nothing) and freezes the
    /// item for the next diff.
    fn bind_slot(&mut self, page: &mut Page, pi: usize, slot: u32, info: &RepeatInfo, item: &Item) {
        let root = self.pools[pi].slots[slot as usize];
        let of_type: u32 = type_of_item(page, info, item).expect("validated by set_items");
        // A row holds a body a type: its item's shows, the others are
        // gone (no room, not drawn, no touch).
        if info.types.1 > 1 {
            for at in 0..info.types.1 {
                let body: NodeId = root.offset(page.row_types[(info.types.0 + at) as usize].body);
                let word = if at == of_type { Visibility::Visible } else { Visibility::Gone };
                self.set_prop_by_id(body, PropKey::Visibility, crate::prop::PropValue::into_value(word));
            }
        }
        let (s0, sc) = info.sites;
        for si in s0..s0 + sc {
            let site = page.bind_sites[si as usize];
            if site.of_type != BindSite::ROW && site.of_type != of_type {
                continue;
            }
            self.write_site(page, root, &site, item);
        }
        let lv = key_leaf(page, info.by, item);
        match &mut self.pools[pi].keyed[slot as usize] {
            Some((k, d)) => {
                assign_key(k, lv);
                assign_item(d, item);
            }
            e => *e = Some((key_of_leaf(lv), item.clone())),
        }
    }

    /// Writes the field of `item` that `site` reads: onto the node it is on,
    /// counted from `root` (a row, or a row's Menu).
    pub(crate) fn write_site(&mut self, page: &mut Page, root: NodeId, site: &BindSite, item: &Item) {
        let node = root.offset(site.node_off);
        let key = page.props[(page.nodes[node.index()].props.0 + site.prop_off) as usize].key;
        let lv_idx = match item {
            Item::Record(r) => {
                let fname = page.str(site.field);
                r.iter().position(|(k, _)| *k == fname)
            }
            Item::Value(_) => None,
        };
        let lv: &ItemValue = match item {
            Item::Record(r) => &r[lv_idx.expect("validated by set_items")].1,
            Item::Value(v) => v,
        };
        match lv {
            ItemValue::Str(s) => {
                if key == PropKey::Text {
                    self.set_text(page, node, s);
                } else {
                    // A word key (`visibility=`, `halign=`) takes a
                    // word of its closed set, and a size word
                    // (`width=fill`) a bare word: neither is text.
                    let value: Value = match key.word_value(s) {
                        Some(word) => word,
                        None => {
                            let id = page.intern(s);
                            let word: bool = key.closed_words().is_some() || key.is_placement();
                            if word { Value::VIdent(id) } else { Value::VText { text: id, key: NO_KEY } }
                        }
                    };
                    self.set_prop_raw(node, key, value);
                }
            }
            // What reads a control's `$value` is written with it, so
            // the row's words and its bar change in one frame.
            ItemValue::Int(v) if key == PropKey::Value => self.set_value(page, node, *v as f32),
            ItemValue::Num(v) if key == PropKey::Value => self.set_value(page, node, *v),
            ItemValue::Int(v) => self.set_prop_raw(node, key, Value::VNum(*v as f32)),
            ItemValue::Num(v) => self.set_prop_raw(node, key, Value::VNum(*v)),
            ItemValue::Len(length) => self.set_prop_raw(node, key, Value::VLen(*length)),
            ItemValue::Bool(b) => self.set_prop_raw(node, key, Value::VBool(*b)),
            ItemValue::Color(c) => self.set_prop_raw(node, key, Value::VColor(*c)),
            ItemValue::Font(Some(font)) => {
                let text: StrId = page.intern(font.as_str());
                page.note_font(text);
                self.set_prop_raw(node, key, Value::VText { text, key: NO_KEY });
            }
            // A row is reused: the font an item before wrote is taken
            // off, and the row shows the font its file says.
            ItemValue::Font(None) => self.clear_prop_by_id(node, key),
            ItemValue::Picture(picture) => self.set_prop_raw(node, key, Value::VImage(*picture)),
        }
    }

    /// Shows the first `n` rows of a counted repeat (`set_text` fills
    /// them); its `empty { }` content shows exactly at zero. The first
    /// call clones slots out to `capacity=` (or `n`, whichever is more)
    /// — never a ceiling: a bigger `n` grows the pool.
    #[inline]
    pub fn set_count(&mut self, page: &mut Page, repeat: impl RepeatName, n: usize) {
        self.set_count_by_id(page, repeat.repeat_node(), n)
    }

    /// What `set_count` does, by the id of the repeat.
    fn set_count_by_id(&mut self, page: &mut Page, repeat: NodeId, n: usize) {
        let Some(info) = page.repeats.iter().find(|r| r.node == repeat).copied() else { return };
        let pi = self.pool_of(page, repeat);
        let target = n.max(info.capacity as usize);
        while self.pools[pi].slots.len() < target {
            self.grow_pool(page, pi, &info);
        }
        self.pools[pi].live.clear();
        self.pools[pi].live.extend(0..n as u32);
        self.show_empties(page, pi, n == 0);
        if let Some(holder) = row_holder_above(page, repeat) {
            self.note_rows_changed(holder);
        }
        self.dirty = true;
    }

    /// Builds a counted repeat out to its `capacity=` and shows every
    /// slot — for a host that drives the rows itself (GradientEdit hides
    /// and places marks per stop). Returns the slot count.
    #[inline]
    pub fn reserve(&mut self, page: &mut Page, repeat: impl RepeatName) -> usize {
        self.reserve_by_id(page, repeat.repeat_node())
    }

    /// What `reserve` does, by the id of the repeat.
    fn reserve_by_id(&mut self, page: &mut Page, repeat: NodeId) -> usize {
        let cap = page.repeats.iter().find(|r| r.node == repeat).map(|r| r.capacity as usize).unwrap_or(0);
        self.set_count(page, repeat, cap);
        cap
    }

    /// A row of the counted `repeat` that is not in `in_use`: the first one
    /// made that is free, else a new one.
    ///
    /// Needed by a Dock, whose boxes are such rows and keep theirs while
    /// others come and go.
    pub(crate) fn free_row(&mut self, page: &mut Page, repeat: NodeId, in_use: &[NodeId]) -> NodeId {
        let pi: usize = self.pool_of(page, repeat);
        if let Some(row) = self.pools[pi].slots.iter().find(|row| !in_use.contains(row)) {
            return *row;
        }
        let info: RepeatInfo = *page.repeats.iter().find(|r| r.node == repeat).expect("the build lists a Dock's pools as repeats");
        let slot: u32 = self.grow_pool(page, pi, &info);
        self.pools[pi].slots[slot as usize]
    }

    /// One more row of the counted `repeat`, which shows nowhere yet.
    ///
    /// Needed for a Document's `template`, whose rows a text places.
    pub(crate) fn make_row(&mut self, page: &mut Page, repeat: NodeId) -> NodeId {
        let pool: usize = self.pool_of(page, repeat);
        let info: RepeatInfo = *page.repeats.iter().find(|r| r.node == repeat).expect("the build lists a template's rows as a repeat");
        let slot: u32 = self.grow_pool(page, pool, &info);
        self.pools[pool].slots[slot as usize]
    }

    /// Shows the rows `rows` of a counted `repeat`, and no others.
    pub(crate) fn show_rows(&mut self, page: &Page, repeat: NodeId, rows: &[NodeId]) {
        let pi: usize = self.pool_of(page, repeat);
        let pool: &mut Pool = &mut self.pools[pi];
        pool.live.clear();
        pool.live.extend((0..pool.slots.len() as u32).filter(|slot| rows.contains(&pool.slots[*slot as usize])));
        self.dirty = true;
    }

    /// The rows of a keyed `repeat` as they show, each with its key.
    pub(crate) fn keyed_rows(&self, repeat: NodeId) -> Vec<(ItemKey, NodeId)> {
        let Some(pool) = self.pools.iter().find(|pool| pool.repeat == repeat) else { return Vec::new() };
        pool.live.iter().filter_map(|slot| pool.keyed[*slot as usize].as_ref().map(|(key, _)| (key.clone(), pool.slots[*slot as usize]))).collect()
    }

    /// The item the row with key `key` of the keyed `repeat` shows.
    ///
    /// Needed by a Dock: the title bar of a pane's window shows fields of
    /// the item its pane was made for.
    pub(crate) fn keyed_item(&self, repeat: NodeId, key: &ItemKey) -> Option<&Item> {
        let pool: &Pool = self.pools.iter().find(|pool| pool.repeat == repeat)?;
        pool.live.iter().find_map(|slot| pool.keyed[*slot as usize].as_ref().filter(|(of, _)| of == key).map(|(_, item)| item))
    }

    /// Lights `tab` as a picked one, over its neighbours, or puts it out.
    pub(crate) fn light_tab(&mut self, tab: NodeId, is_picked: bool) {
        self.set_state_by_id(tab, SELECTED, is_picked);
        self.set_raise_by_id(tab, if is_picked { 1 } else { 0 });
    }

    /// Brings the picked tab of the strip `tabs` into view in the next
    /// frame.
    pub(crate) fn reveal_tab_of(&mut self, tabs: NodeId) {
        if !self.tab_reveal.contains(&tabs) {
            self.tab_reveal.push(tabs);
        }
    }

    /// The pool for `repeat`, created on first touch.
    fn pool_of(&mut self, page: &Page, repeat: NodeId) -> usize {
        match self.pools.iter().position(|p| p.repeat == repeat) {
            Some(i) => i,
            None => {
                self.pools.push(new_pool(page, repeat));
                self.pools.len() - 1
            }
        }
    }

    /// The `empty { }` content shows exactly at zero rows.
    fn show_empties(&mut self, page: &mut Page, pi: usize, zero: bool) {
        self.are_drop_downs_due |= !page.drop_downs.is_empty();
        for k in 0..self.pools[pi].empties.len() {
            let e = self.pools[pi].empties[k];
            self.set_visible(page, e, zero);
        }
    }

    /// Clones one more slot from the template — the pool's only
    /// allocation event. The clone lands at the arena's end (contiguous
    /// buffers, amortized `Vec` growth — never per-control heap
    /// objects), and its nodes take the slot's name (`<repeat>/<i>/…`)
    /// so per-slot parts stay addressable (GradientEdit's marks).
    fn grow_pool(&mut self, page: &mut Page, pi: usize, info: &RepeatInfo) -> u32 {
        let idx = self.pools[pi].slots.len() as u32;
        let cloned: Cloned = page.clone_subtree(info.template);
        let root: NodeId = cloned.root;
        let rep = page.str(page.nodes[info.node].name).to_string();
        let from = format!("{rep}/item");
        let to = format!("{rep}/{idx}");
        // The clone's driven slots start at their baked rest like the
        // template's did at `Runtime::new` — a landed glide writes its
        // rest here, and without an entry the next resolve re-armed the
        // glide from the baked fraction, forever.
        let rests: Vec<(NodeId, f32)> = page.drivers.iter().filter(|d| d.state == NO_STR && cloned.contains(d.node)).map(|d| (d.node, baked_frac(page, d.node))).collect();
        self.auto_rest.extend(rests);
        for ni in cloned.ids() {
            let nm = page.nodes[ni].name;
            if nm == NO_STR {
                continue;
            }
            let s = page.str(nm);
            let renamed = if s == from {
                to.clone()
            } else if s.len() > from.len() && s.starts_with(&from) && s.as_bytes()[from.len()] == b'/' {
                format!("{to}{}", &s[from.len()..])
            } else {
                continue;
            };
            let id = page.intern(&renamed);
            page.nodes[ni].name = id;
        }
        // The template's own anims (a mark's delete/appear) exist once,
        // aimed at template nodes — each slot takes its copy, aimed at
        // its own nodes under the slot's name. Needed because a host
        // plays them per row (`play("<rep>/2/item/delete")`); without
        // the copy the play finds nothing and "finishes" the same frame.
        let delta: u32 = root.index() as u32 - info.template.index() as u32;
        let heads: Vec<AnimHead> = page.anim_heads.iter().filter(|h| {
            let s = page.str(h.anim);
            s.starts_with(&from) && s.as_bytes().get(from.len()).is_none_or(|b| *b == b'/')
        }).copied().collect();
        for h in heads {
            let renamed = format!("{to}{}", &page.str(h.anim)[from.len()..]);
            let id = page.intern(&renamed);
            let tracks: Vec<AnimTrack> = page.anims.iter().filter(|t| t.anim == h.anim).copied().collect();
            for mut t in tracks {
                t.anim = id;
                if page.is_under(t.node, info.template) { // declared on purpose: the template's own body, as written
                    t.node = t.node.offset(delta);
                }
                page.anims.push(t);
            }
            page.anim_heads.push(AnimHead { anim: id, ..h });
        }
        // A cloned instance of a widget that declares anims names the
        // copies made above. Needed so `play_in` with a row's names moves
        // that row: without its entry the row has no anim to play.
        //
        // The length check is needed so a page with no such widget pays
        // one compare per cloned row.
        if !page.widget_anims.is_empty() {
            let of_template: Vec<WidgetAnims> = page.widget_anims.iter().filter(|c| c.root >= info.template && cloned.contains(c.root.offset(delta))).copied().collect();
            for entry in of_template {
                let first: u32 = page.widget_anim_names.len() as u32;
                for at in entry.first..entry.first + entry.count {
                    let of_template_row: StrId = page.widget_anim_names[at as usize];
                    let of_slot: StrId = if of_template_row == NO_STR {
                        NO_STR
                    } else {
                        let renamed: String = format!("{to}{}", &page.str(of_template_row)[from.len()..]);
                        page.intern(&renamed)
                    };
                    page.widget_anim_names.push(of_slot);
                }
                page.widget_anims.push(WidgetAnims { root: entry.root.offset(delta), first, count: entry.count });
            }
        }
        // A choice the row holds is the row's own: its radios move to a
        // copy of it. Needed so a pick in one row turns off no other row's
        // radio (a tap, `set_state`). A choice around the repeat (its level
        // is no row's) keeps every row's radios in it. The copy keeps the
        // template's names: no row is cloned from a copy, since a repeat
        // inside a repeat's row is refused (G9018).
        {
            let in_row = |page: &Page, scope: StrId| -> bool {
                let s: &str = page.str(scope);
                s == from || (s.len() > from.len() && s.starts_with(&from) && s.as_bytes()[from.len()] == b'/')
            };
            // (the template's choice, the row's). Empty, it allocates
            // nothing: a row with no Radio pays one pass over its nodes.
            let mut copies: Vec<(u16, u16)> = Vec::new();
            for ni in cloned.ids() {
                let template_choice: u16 = page.nodes[ni].choice;
                if template_choice == NO_CHOICE {
                    continue;
                }
                let row_choice: u16 = match copies.iter().find(|(t, _)| *t == template_choice) {
                    Some((_, row)) => *row,
                    None => {
                        let group: ChoiceGroup = page.choices[usize::from(template_choice)];
                        // A page holds at most `NO_CHOICE` choices: past
                        // them a row's radios stay in the template's.
                        let row: u16 = match u16::try_from(page.choices.len()) {
                            Ok(at) if at != NO_CHOICE && in_row(page, group.scope) => {
                                page.choices.push(group);
                                at
                            }
                            _ => template_choice,
                        };
                        copies.push((template_choice, row));
                        row
                    }
                };
                page.nodes[ni].choice = row_choice;
            }
        }
        self.grow(page);
        self.pools[pi].slots.push(root);
        self.pools[pi].keyed.push(None);
        idx
    }

    /// Is `anim` mid-play?
    pub fn is_playing<A: AnimName>(&self, anim: A) -> bool {
        self.is_playing_id(anim.id())
    }

    /// `is_playing` by the anim's string id, for a runtime-compiled page.
    pub fn is_playing_id(&self, anim: StrId) -> bool {
        self.players.iter().any(|p| p.anim == anim && !p.stopped)
    }

    /// Is a prop lane (GP40) an anim's right now — a live player's, or a
    /// finished one's held end pose? The tween spawner asks BEFORE
    /// `compose_anim` has stamped the resolved copy.
    #[inline]
    pub fn anim_owns_prop_now(&self, node: impl NodeName, key: PropKey) -> bool {
        self.anim_owns_prop_now_by_id(node.node(), key)
    }

    /// What `anim_owns_prop_now` does, by the id of the node.
    fn anim_owns_prop_now_by_id(&self, node: NodeId, key: PropKey) -> bool {
        self.held_props.iter().any(|h| h.0 == node && h.1 == key) || self.players.iter().filter(|p| !p.stopped).any(|p| p.owns_props.contains(&(node, key)))
    }

    /// The anims that ended on their own since the last call, drained
    /// (GP20's `finished`). `stop()` never lands here.
    pub fn take_finished(&mut self) -> Vec<StrId> {
        std::mem::take(&mut self.finished)
    }

    /// Takes the stopped players off the list. Each keeps its lists for a
    /// later play (`spare_players`), as a player that ended does.
    fn retire_stopped_players(&mut self) {
        let mut at: usize = 0;
        while at < self.players.len() {
            if self.players[at].stopped {
                let stopped: Player = self.players.remove(at);
                if self.spare_players.len() < SPARE_PLAYERS_KEPT {
                    self.spare_players.push(stopped);
                }
            } else {
                at += 1;
            }
        }
    }

    /// Stops `anim` (WPF Storyboard.Stop): `restore` puts every channel it
    /// owns back to its pre-play value; the player's finish action does
    /// not run. Nothing happens when it is not playing.
    pub fn stop<A: AnimName>(&mut self, anim: A, restore: bool) {
        self.stop_id(anim.id(), restore);
    }

    /// `stop` by the anim's string id, for a runtime-compiled page.
    pub fn stop_id(&mut self, anim: StrId, restore: bool) {
        self.anims_waiting_for_motion.retain(|(waiting, _)| *waiting != anim);
        let mut any = false;
        for p in self.players.iter_mut().filter(|p| p.anim == anim) {
            p.stop(restore, &mut self.motion, &mut self.prop_anim);
            if restore {
                // Release the channels: the ladder shows again — except
                // where the play found a held end pose, which comes back.
                for &(node, channel) in &p.owns {
                    if let Some((base, true)) = p.base_of(node, channel) {
                        self.held.push((node, channel, base));
                    }
                }
                for &(node, key) in &p.owns_props {
                    if let Some((base, true)) = p.base_of_prop(node, key) {
                        self.held_props.push((node, key, base));
                    }
                }
            } else {
                // Left where it is: the current values stand as held ends.
                for (node, channel) in &p.owns {
                    self.held.push((*node, *channel, self.motion[*node].get(*channel)));
                }
                for (node, key) in &p.owns_props {
                    if let Some(v) = get_pval(&self.prop_anim, *node, *key) {
                        self.held_props.push((*node, *key, v));
                    }
                }
            }
            any = true;
        }
        if any {
            self.retire_stopped_players();
            let players = &self.players;
            self.prop_anim.retain(|e| players.iter().any(|p| p.owns_props.contains(&(e.0, e.1))));
            self.dirty = true;
        }
    }

    /// Ends a condition's `transition anim=` play (GPAR109): the player
    /// stops and every channel it displaced goes back to the base it had
    /// at play start — Godot tweens them home with the exit rule's
    /// timing, here they snap (no shipped page glides one yet). A channel
    /// a LIVE player owns is that player's; it is left alone.
    fn end_state_anims(&mut self, who: NodeId, state: State) {
        let ended: Vec<StateAnim> = {
            let (out, keep) = self.state_anims.drain(..).partition(|e| e.who == who && e.state == state);
            self.state_anims = keep;
            out
        };
        for StateAnim { anim, displaced, displaced_props, .. } in ended {
            for p in self.players.iter_mut().filter(|p| p.anim == anim) {
                p.stop(false, &mut self.motion, &mut self.prop_anim);
            }
            self.retire_stopped_players();
            for (n, channel, base, base_held) in displaced {
                if self.players.iter().any(|p| p.owns.contains(&(n, channel))) {
                    continue;
                }
                self.held.retain(|h| !(h.0 == n && h.1 == channel));
                self.motion[n].set(channel, base);
                if base_held {
                    self.held.push((n, channel, base));
                }
            }
            for (n, key, base, base_held) in displaced_props {
                if self.players.iter().any(|p| p.owns_props.contains(&(n, key))) {
                    continue;
                }
                self.held_props.retain(|h| !(h.0 == n && h.1 == key));
                self.prop_anim.retain(|e| !(e.0 == n && e.1 == key));
                if base_held {
                    self.held_props.push((n, key, base));
                }
            }
            self.dirty = true;
        }
    }

    /// Tells this runtime how long the motion of each picture that moves
    /// lasts: `ends` holds every such picture a page may show, and a
    /// picture not in it has no motion.
    ///
    /// Needed because an `anim … for=` plays a picture for as long as
    /// the picture's file says, and only the host reads files
    /// (`outlines::Outlines::motion_end_of`).
    ///
    /// Call it before the first `tick`, and again when a picture's file
    /// changes: the clocks that play start again from their beginning.
    /// Until the first call, a play of a picture waits and asks for no
    /// frame.
    pub fn set_picture_motion_ends(&mut self, ends: impl Iterator<Item = (ImageKey, MotionEnd)>) {
        let list: &mut Vec<(ImageKey, MotionEnd)> = self.picture_motion_ends.get_or_insert_with(Vec::new);
        list.clear();
        list.extend(ends);
        self.are_picture_motion_ends_new = true;
    }

    /// Tells this runtime what each picture shows, in words: `names`
    /// holds every picture whose file says so (an SVG's `aria-label`,
    /// `outlines::Outlines::accessibility_name_of`).
    ///
    /// Needed because an `Image` with no `accessibility_name=` is told
    /// to a screen reader by its picture's words, and only the host
    /// reads files.
    ///
    /// Call it again when a picture's file changes.
    pub fn set_picture_accessibility_names<'name>(&mut self, names: impl Iterator<Item = (ImageKey, &'name str)>) {
        self.picture_accessibility_names.clear();
        self.picture_accessibility_names.extend(names.map(|(picture, name)| (picture, Box::from(name))));
    }

    /// What `picture` shows, in words, when its file says so.
    pub fn picture_accessibility_name(&self, picture: ImageKey) -> Option<&str> {
        self.picture_accessibility_names.iter().find(|(named, _)| *named == picture).map(|(_, name)| &**name)
    }

    /// Whether the clock of a picture on `node` runs: the host said how
    /// long pictures last, `node` and every node it sits in are visible in
    /// the last look, and a row it sits in shows an item, or a part of a text
    /// in view (`template CodeBlock`).
    ///
    /// Needed for the last: a row whose item is gone is kept for a later one,
    /// with no word that hides it.
    fn is_picture_played(&self, page: &Page, node: NodeId) -> bool {
        if self.picture_motion_ends.is_none() {
            return false;
        }
        let mut n: NodeId = node;
        while n != NO_NODE && n.index() < page.nodes.len() {
            let visibility: Option<Visibility> = self.resolved.prop_as_written(page, n, PropKey::Visibility).and_then(|v| PropValue::from_value(v, page, PropKey::Visibility));
            if visibility.is_some_and(|v| v != Visibility::Visible) || self.pools.iter().any(|pool| pool.is_spare_row(n)) && !self.text_placed.iter().any(|group| group.shown_template_rows().contains(&n)) {
                return false;
            }
            n = self.placed_parent(page, n);
        }
        true
    }

    /// Whether the clock of the picture on `node` stands for the player of
    /// `anim`: the Image is not on screen, or the picture has no motion and
    /// the player is one of `is_playing=true`.
    ///
    /// Needed for the second: such a player never ends, so on a picture that
    /// stands still it would ask for a frame again and again.
    fn is_picture_standing(&self, page: &Page, anim: StrId, node: NodeId) -> bool {
        if !self.is_picture_played(page, node) {
            return true;
        }
        anim == PLAYING_PICTURE_ANIM && self.motion_end_of(self.resolved.picture_of(page, node)).is_none_or(|end| matches!(end, MotionEnd::At(end) if end.0 <= 0.0))
    }

    /// How long the motion of `picture` lasts, as the host said
    /// (`set_picture_motion_ends`); `None` for one with no motion.
    fn motion_end_of(&self, picture: ImageKey) -> Option<MotionEnd> {
        self.picture_motion_ends.as_ref()?.iter().find(|(key, _)| *key == picture).map(|(_, end)| *end)
    }

    /// True while the picture of `image` moves because of its
    /// `is_playing=true`: false for an Image that is hidden, and for a
    /// picture with no motion.
    pub fn is_picture_moving(&self, image: impl NodeName) -> bool {
        let node: NodeId = image.node();
        self.players.iter().any(|player| player.anim == PLAYING_PICTURE_ANIM && !player.is_clock_standing() && player.picture.is_some_and(|picture| picture.node == node))
    }

    /// Before a tick of `player`, which plays `picture`: starts its
    /// clock for the picture its Image shows now, when that is another
    /// one than the clock was started for (or the host gave new lengths),
    /// and notes whether the Image is on screen.
    fn follow_picture(&mut self, page: &Page, player: &mut Player, picture: PictureClock) {
        player.is_picture_off_screen = self.is_picture_standing(page, player.anim, picture.node);
        // With no anims played, one that never ran shows its picture at rest.
        if player.anim == PLAYING_PICTURE_ANIM && !self.plays_other_anims() {
            return;
        }
        let Some(ends) = &self.picture_motion_ends else { return };
        let source: ImageKey = self.resolved.picture_of(page, picture.node);
        if source != picture.source || self.are_picture_motion_ends_new {
            let end: Option<MotionEnd> = ends.iter().find(|(key, _)| *key == source).map(|(_, end)| *end);
            player.start_picture(source, end, &mut self.prop_anim);
        }
    }

    /// Advances tweens and players by `dt` seconds; true while anything moves.
    /// Is any motion pump armed — a `when`/arrangement glide, a driven
    /// slot's glide, a tween, an anim player, a tap pulse, a flip not
    /// yet resolved? Needed by the frame loop's idle gate AFTER the
    /// layout pass: glides are armed there (`resolve_animated`, `glide`),
    /// so what `tick` reported at the frame's start misses a glide this
    /// frame's write started — and a desktop loop that then WAITS for an
    /// OS event froze it mid-flight (the effect page's switch settle, a
    /// code-opened band). The Godot addon polled its `gogo_anims` group
    /// the same way: every pump keeps its membership current.
    pub fn is_moving(&self) -> bool {
        !self.rect_tweens.is_empty() || !self.auto_glides.is_empty() || !self.tweens.is_empty() || self.players.iter().any(|p| !p.is_clock_standing()) || !self.pulses.is_empty() || self.tilts.iter().any(|tilt| tilt.let_go_for_sec.is_some()) || !self.changes.is_empty() || self.is_hover_owed || self.scroll_bars.is_moving() || self.bar_lights_in.is_some() || self.zooms.is_moving() || self.page_strip_play.as_ref().is_some_and(|play| !play.has_ended)
    }

    pub fn tick(&mut self, page: &mut Page, dt: f32) -> bool {
        let mut moving = false;
        // The controls whose value was written since the last tick: their
        // `$value` readers are written now (`value_follow`).
        if !self.value_follow.is_empty() {
            let mut roots: Vec<NodeId> = std::mem::take(&mut self.value_follow);
            for root in roots.drain(..) {
                let v = self.writes.iter().find(|(n, w)| *n == root && w.key == PropKey::Value).and_then(|(_, w)| if let Value::VNum(v) = w.value { Some(v) } else { None });
                if let Some(v) = v {
                    self.follow_value(page, root, v);
                }
            }
            // The emptied list goes back, so its room is kept for the
            // next write.
            if self.value_follow.is_empty() {
                self.value_follow = roots;
            }
        }
        // The Lists whose `select` was written since the last tick: their
        // selection is brought in line with the new mode.
        if !self.select_follow.is_empty() {
            let mut lists: Vec<NodeId> = std::mem::take(&mut self.select_follow);
            for list in lists.drain(..) {
                self.settle_selection(page, list);
            }
            self.select_follow = lists;
        }
        // A row's `level=` or `leaf=` was written since the last
        // tick: the Trees' rows are folded by the new words.
        if self.is_tree_stale {
            self.is_tree_stale = false;
            self.fold_trees(page);
        }
        if !self.changes.is_empty() {
            // A flip already recorded but not yet resolved: this frame's
            // time belongs to its tweens-to-be.
            self.pending_change_dt += dt;
        }
        // `MotionSetting::AtSpeed`: each kind of motion has its own clock.
        let (slot_dt, other_dt): (f32, f32) = (dt * self.motion_settings.page_transitions.speed(), dt * self.motion_settings.other_anims.speed());
        for t in &mut self.tweens {
            t.elapsed += other_dt;
        }
        for t in &mut self.rect_tweens {
            t.3 += other_dt;
        }
        moving |= !self.rect_tweens.is_empty() || !self.auto_glides.is_empty();
        moving |= self.zooms.tick(dt);
        let glides = std::mem::take(&mut self.auto_glides);
        for mut g in glides {
            g.elapsed += dt;
            let raw = if g.duration <= 0.0 { 1.0 } else { (g.elapsed / g.duration).clamp(0.0, 1.0) };
            g.shown = g.from + (g.to - g.from) * g.easing.apply(raw);
            if g.elapsed >= g.duration {
                // Landed: the written fraction HOLDS (disarm-holds, §4.5).
                if let Some(e) = self.auto_rest.iter_mut().find(|(n, _)| *n == g.node) {
                    e.1 = g.to;
                }
            } else {
                self.auto_glides.push(g);
            }
        }
        if !self.pulses.is_empty() {
            for p in &mut self.pulses {
                p.elapsed += other_dt;
            }
            self.pulses.retain(|p| p.elapsed < TAP_PULSE_OUT_SEC + TAP_PULSE_BACK_SEC);
            moving = true;
        }
        if self.tilts.iter().any(|tilt| tilt.let_go_for_sec.is_some()) {
            for sec in self.tilts.iter_mut().filter_map(|tilt| tilt.let_go_for_sec.as_mut()) {
                *sec += other_dt;
            }
            self.tilts.retain(|tilt| tilt.let_go_for_sec.is_none_or(|sec| sec < PRESS_TILT_BACK_SEC));
            moving = true;
        }
        let before = self.tweens.len();
        self.tweens.retain(|t| t.elapsed < t.duration);
        moving |= before > 0;
        // A player that ends in this call moves to `ended` with its
        // lists, in the order the players have: nothing is copied, and
        // the lists serve a later play.
        let mut ended: Vec<Player> = std::mem::take(&mut self.ended_players);
        let mut players = std::mem::take(&mut self.players);
        let mut at: usize = 0;
        let plays_other_anims: bool = self.plays_other_anims();
        while at < players.len() {
            if let Some(picture) = players[at].picture {
                self.follow_picture(page, &mut players[at], picture);
            }
            // The program plays no anims: one that never ends stands,
            // each other is at its end. A page's slots are not such
            // anims.
            let player: &mut Player = &mut players[at];
            let is_of_page_slot: bool = self.page_slot_anims.contains(&player.anim);
            let is_held_back: bool = !plays_other_anims && !is_of_page_slot;
            player.is_stopped_for_less_motion = is_held_back && player.is_endless();
            if is_held_back && !player.is_endless() {
                player.elapsed = player.length();
            }
            // A picture off screen: its clock stands.
            if player.is_clock_standing() || player.tick(if is_of_page_slot { slot_dt } else { other_dt }, &mut self.motion, &mut self.prop_anim) {
                at += 1;
            } else {
                ended.push(players.remove(at));
            }
        }
        // The strips of a page's picture: no node's lane, so their
        // player writes a list of its own.
        if let Some(play) = self.page_strip_play.as_mut().filter(|play| !play.has_ended) {
            play.has_ended = !play.player.tick(slot_dt, &mut play.layer, &mut self.prop_anim);
            moving = true;
            self.dirty = true;
        }
        // A page that came in as strips is drawn as it is from here on.
        // One that went stays as its last step has it until its slots
        // rest.
        if self.page_strip_play.as_ref().is_some_and(|play| play.has_ended && !play.slot.is_exit()) {
            self.page_strip_play = None;
        }
        self.are_picture_motion_ends_new = false;
        // A play that moves only lanes host draws itself changes no
        // node's look: page is not resolved and drawn again for it. One
        // that ends and puts its lanes back does: what was written on
        // the root shows again.
        let is_look_moving: bool = moving || players.iter().any(|p| !p.is_clock_standing() && !self.is_root_pose_only(&p.owns, &p.owns_props)) || ended.iter().any(|p| p.finish != Finish::Nothing || !self.is_root_pose_only(&p.owns, &p.owns_props));
        moving |= players.iter().any(|p| !p.is_clock_standing()) || !ended.is_empty();
        self.players = players;
        for p in &ended {
            let f: Finish = p.finish;
            // A shared item's flight out and an Image's `is_playing=` are no
            // anims of the file: no code hears of them.
            if p.anim != PAGE_FLIGHT_ANIM && p.anim != PLAYING_PICTURE_ANIM && !self.finished.contains(&p.anim) {
                self.finished.push(p.anim);
            }
            if f != Finish::Nothing {
                if let Finish::Hide(node) = f {
                    // The code door hides by writing the prop; a `when`-
                    // driven hide (HideWhen) writes NOTHING — the `when`'s
                    // own gone takes over as `Resolved::hiding` lifts, and
                    // a code write here would outrank it forever (GPAR57).
                    self.set_visible(page, node, false);
                }
                if let Finish::Hide(node) | Finish::HideWhen(node) = f {
                    self.motion[node] = Motion::IDENTITY;
                }
                // The hide anim may have moved DESCENDANTS too — every
                // driven channel goes back to identity, or the re-show
                // finds them displaced (GPAR110, gogo_visibility_fx.gd).
                for &(n, channel) in &p.owns {
                    self.motion[n].set(channel, Motion::IDENTITY.get(channel));
                }
                // Prop lanes release outright on a hide: the layer entry
                // goes and the ladder look comes back for the re-show.
                for &(n, key) in &p.owns_props {
                    self.prop_anim.retain(|e| !(e.0 == n && e.1 == key));
                }
            } else {
                // A finished anim's end pose is a standing value the author
                // chose (WPF HoldEnd): it stays until the next writer. A
                // target HIDDEN mid-anim keeps nothing — its pose means
                // nothing off screen, and holding it would show a
                // displaced box on the next show (GPAR85).
                for &(node, channel) in &p.owns {
                    self.held.retain(|h| !(h.0 == node && h.1 == channel));
                    if self.shown_with_ancestors(page, node) {
                        self.held.push((node, channel, self.motion[node].get(channel)));
                    } else {
                        self.motion[node].set(channel, Motion::IDENTITY.get(channel));
                    }
                }
                for &(node, key) in &p.owns_props {
                    self.held_props.retain(|h| !(h.0 == node && h.1 == key));
                    let v = get_pval(&self.prop_anim, node, key);
                    self.prop_anim.retain(|e| !(e.0 == node && e.1 == key));
                    if let Some(v) = v && self.shown_with_ancestors(page, node) {
                        self.held_props.push((node, key, v));
                    }
                }
            }
        }
        // An ended player keeps its lists for a later play; a few are
        // enough.
        while let Some(p) = ended.pop() {
            if self.spare_players.len() < SPARE_PLAYERS_KEPT {
                self.spare_players.push(p);
            }
        }
        self.ended_players = ended;
        // A flight that is over: its items are boxes of the page again,
        // drawn where the page's own list has them.
        if self.page_shared_flight != NO_STR && !self.is_playing_id(self.page_shared_flight) {
            self.page_shared_flight = NO_STR;
            self.page_shared_lifted.clear();
            self.dirty = true;
        }
        if is_look_moving {
            self.dirty = true;
        }
        moving
    }

    /// A code write of a stored value, for a key with no constant in
    /// `prop`: a widget's own parameter, a list (`stops=`), a seat
    /// (`PropKey::SeatOf`). Replaces an earlier write of the same key; a
    /// same-value write changes nothing.
    ///
    /// Needed because such a key's value has no one Rust type for
    /// `set_prop` to check.
    ///
    /// `value` is a `Value`, or what becomes one: `Epx(120.0)` for a
    /// length (`PropKey::is_length`), a plain number for a key that
    /// takes one, `true`/`false`.
    ///
    /// WARNING: stops the program when the value's kind is not the
    /// key's: a plain number for a length key
    /// (`set_prop_raw(node, PropKey::Width, 120.0)`), or a length for a
    /// key that takes none. The check runs when the call does.
    #[inline]
    pub fn set_prop_raw(&mut self, node: impl NodeName, key: PropKey, value: impl Into<Value>) {
        self.set_prop_by_id(node.node(), key, value.into())
    }

    /// A code write to a property, through a key that knows its value's
    /// type: `rt.set_prop(node, prop::WIDTH, Epx(120.0))`,
    /// `rt.set_prop(node, prop::OPACITY, 0.5)`,
    /// `rt.set_prop(node, prop::HALIGN, Halign::Left)`. Replaces an
    /// earlier write of the same key; a same-value write changes nothing.
    ///
    /// Needed so a value of the wrong kind does not build: a plain
    /// number for a length, a color for an opacity, a word its key does
    /// not take.
    ///
    /// A key with no constant in `prop` (a widget's own parameter, a
    /// list) goes through `set_prop_raw`.
    #[inline]
    pub fn set_prop<T: crate::prop::PropValue>(&mut self, node: impl NodeName, key: crate::prop::Key<T>, value: impl crate::prop::WriteAs<T>) {
        self.write_prop_by_id(node.node(), key.key(), value.write_as().into_value())
    }

    /// What `set_prop_raw` does, by the id of the node.
    fn set_prop_by_id(&mut self, node: NodeId, key: PropKey, value: Value) {
        match value {
            Value::VNum(_) if key.is_length() => panic!("`{key:?}` takes a length, and got a plain number: write `set_prop(node, PropKey::{key:?}, Epx(..))`"),
            Value::VLen(_) if !key.is_length() => panic!("`{key:?}` takes no length, and got one: write a plain number, `set_prop(node, PropKey::{key:?}, 0.5)`"),
            Value::VPair(..) if key.is_length_pair() => panic!("`{key:?}` takes two lengths, and got a plain pair: write `Value::VSize(Some(Epx(..)), Some(Epx(..)))`"),
            Value::VSize(..) if !key.is_length_pair() => panic!("`{key:?}` takes no pair of lengths, and got one: write `Value::VPair(..)`"),
            Value::VRich(_) if key != PropKey::Text => panic!("`{key:?}` takes no rich text: a rich text is a Label's `text=`, written with `set_rich`"),
            _ => {}
        }
        self.write_prop_by_id(node, key, value)
    }

    /// Stores a code write whose value is of its key's kind: the typed
    /// call's by its key's type, the untyped call's by its check.
    fn write_prop_by_id(&mut self, node: NodeId, key: PropKey, value: Value) {
        // A Toolbar's plate is its "…" list's too.
        if let Some(list) = self.toolbar_list_for(node, key) {
            self.write_prop_by_id(list, key, value);
        }
        // `disabled` and `selected` are STATES. The file's word is read
        // once, at build, into the node's starting state, so a write that
        // only stored the value changed nothing on screen. The write sets
        // the state: one store, the one `set_state` writes, so the two
        // calls cannot disagree.
        match key {
            PropKey::Disabled => return self.set_state(node, DISABLED, value == Value::VBool(true)),
            PropKey::SelectedProp => return self.set_state(node, SELECTED, value == Value::VBool(true)),
            PropKey::LeafProp => {
                self.is_tree_stale = true;
                return self.set_state(node, LEAF, value == Value::VBool(true));
            }
            PropKey::FontWeight | PropKey::Italic => self.is_text_styled_by_code = true,
            PropKey::Level => self.is_tree_stale = true,
            PropKey::Zoom => self.zooms.wrote(node),
            // A Dock's pane: whether it is hidden is the Dock's to keep.
            PropKey::Visibility if !self.docks.is_empty() && self.hide_dock_pane(node, value != crate::prop::PropValue::into_value(Visibility::Visible)) => return,
            PropKey::Text | PropKey::Visibility => self.note_radio(node),
            key if key.is_touch_margin() => self.is_touch_margin_written_by_code = true,
            _ => {}
        }
        // GP37: `selected` DERIVES from a Toggle's value — a code write
        // of `value=1` selects (the shipped tgl.derive-on).
        if key == PropKey::Value && self.toggle.get(node.index()).copied().unwrap_or(false) && let Value::VNum(v) = value {
            let on = v >= 0.5;
            if self.has(node, SELECTED) != on {
                let s = &mut self.states[node];
                if on { *s |= SELECTED } else { *s &= !SELECTED }
                self.dirty = true;
                self.changes.push(if on { (node, None, Some(State::Selected)) } else { (node, Some(State::Selected), None) });
            }
        }
        // A code write is the next writer: a held anim end on that
        // property yields to it.
        let channels: &[Channel] = Channel::of_key(key);
        if !channels.is_empty() {
            self.held.retain(|h| !(h.0 == node && channels.contains(&h.1)));
        }
        if let Some(w) = self.writes.iter_mut().find(|(n, p)| *n == node && p.key == key) {
            if w.1.value == value {
                return;
            }
            w.1.value = value;
        } else {
            self.writes.push((node, Prop { key, value }));
            // The write promotes the node: a static node with a code
            // write resolves the long way while the write stands.
            if self.written.len() <= node.index() {
                self.written.resize(node.index() + 1, false);
            }
            self.written[node] = true;
        }
        // A write is a flip on its own node for the retained resolve:
        // the node re-runs its ladder (its static/dynamic standing may
        // have changed) and its shown values are re-read.
        self.retained.write_flips.push(node);
        self.dirty = true;
        // A changed value: the properties written `$value` in this
        // control's body are owed a write, at the next `tick`. Needed so
        // every road that writes a value moves its readers, not only
        // `set_value`.
        if key == PropKey::Value && !self.value_follow.contains(&node) {
            self.value_follow.push(node);
        }
        // A changed `select`: the rows the new mode could not have picked
        // let go at the next `tick` (`select_follow`).
        if key == PropKey::Select && !self.select_follow.contains(&node) {
            self.select_follow.push(node);
        }
    }

    /// A theme color as the page shows it now — the active variant's value
    /// (`theme dark { $accent = … }`), else the default, `$refs` followed
    /// the way `color=$accent` in the file follows them. Needed so code
    /// that paints with the file's colors (an outline drawn on the GPU)
    /// follows theme switches.
    ///
    /// Returns `None` when the value isn't a color.
    pub fn theme_color<T: ThemeName>(&self, page: &Page, name: T) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        match deref(page, self.variant, Value::VRef { name: name.id(), opacity: None }) {
            Value::VColor(c) => Some(c),
            _ => None,
        }
    }

    /// `theme_color`'s number twin: the active variant's number for the
    /// value (else the default block's), `$refs` followed; `None` when it
    /// is not a number. So code that sizes by the file's numbers
    /// (`$backBoxHeight`) reads them by name instead of repeating them.
    pub fn theme_number<T: ThemeName>(&self, page: &Page, name: T) -> Option<f32> {
        match deref(page, self.variant, Value::VRef { name: name.id(), opacity: None }) {
            Value::VNum(n) => Some(n),
            _ => None,
        }
    }

    /// `set_prop_raw` that lands at once, even where a property rule
    /// (`transition commandBar.opacity duration=0.4`) would slide it: the
    /// `go_instant` of property writes. A write of the same property
    /// before the next frame slides from this value. Without a rule it is
    /// `set_prop_raw`.
    ///
    /// WARNING: stops the program for a value of the wrong kind, as
    /// `set_prop_raw`.
    #[inline]
    pub fn set_prop_raw_instant(&mut self, node: impl NodeName, key: PropKey, value: impl Into<Value>) {
        self.set_prop_instant_by_id(node.node(), key, value.into(), true)
    }

    /// `set_prop` that lands at once, even where a property rule would
    /// slide it: a bar shown faded out and then faded in is
    /// `set_prop_instant(bar, prop::OPACITY, 0.0)` and then
    /// `set_prop(bar, prop::OPACITY, 1.0)`. Without a rule it is
    /// `set_prop`.
    #[inline]
    pub fn set_prop_instant<T: crate::prop::PropValue>(&mut self, node: impl NodeName, key: crate::prop::Key<T>, value: impl crate::prop::WriteAs<T>) {
        self.set_prop_instant_by_id(node.node(), key.key(), value.write_as().into_value(), false)
    }

    /// What the two instant writes do, by the id of the node.
    /// `is_checked`: the untyped call's value is checked against its key.
    fn set_prop_instant_by_id(&mut self, node: NodeId, key: PropKey, value: Value, is_checked: bool) {
        // A Toolbar's plate is its "…" list's too, and lands there at once
        // as well.
        if let Some(list) = self.toolbar_list_for(node, key) {
            self.set_prop_instant_by_id(list, key, value, is_checked);
        }
        match self.instant_props.iter_mut().find(|(n, k, _)| *n == node && *k == key) {
            Some(e) => e.2 = value,
            None => self.instant_props.push((node, key, value)),
        }
        if is_checked {
            self.set_prop_by_id(node, key, value);
        } else {
            self.write_prop_by_id(node, key, value);
        }
        // A same-value write changes no write, but a slide toward it must
        // still stop.
        self.dirty = true;
    }

    /// Takes a code write back: `node`'s `key` reads the file's value
    /// again (the shipped "fixed_w = -1 = unset" — a Tiles cell that was a
    /// 72x72 square becomes a full row with no width of its own). A key
    /// never written is a no-op.
    ///
    /// `key`: a constant of `prop` (`prop::WIDTH`) or a `PropKey`.
    #[inline]
    pub fn clear_prop(&mut self, node: impl NodeName, key: impl Into<PropKey>) {
        self.clear_prop_by_id(node.node(), key.into())
    }

    /// What code wrote for `node`'s `key`, as it stands. `None`: the file's
    /// value holds.
    pub(crate) fn written_value(&self, node: NodeId, key: PropKey) -> Option<Value> {
        self.writes.iter().find(|(n, p)| *n == node && p.key == key).map(|(_, p)| p.value)
    }

    /// What `clear_prop` does, by the id of the node.
    fn clear_prop_by_id(&mut self, node: NodeId, key: PropKey) {
        // A Toolbar's plate is its "…" list's too.
        if let Some(list) = self.toolbar_list_for(node, key) {
            self.clear_prop_by_id(list, key);
        }
        let before = self.writes.len();
        self.writes.retain(|(n, p)| !(*n == node && p.key == key));
        if self.writes.len() != before {
            self.dirty = true;
            if matches!(key, PropKey::Text | PropKey::Visibility) {
                self.note_radio(node);
            }
            // A row's level is back to its line's: the Trees fold again.
            if key == PropKey::Level {
                self.is_tree_stale = true;
            }
            // The last write gone = the node is back to its declared look.
            if let Some(w) = self.written.get_mut(node.index()) {
                *w = self.writes.iter().any(|(n, _)| *n == node);
            }
            self.retained.write_flips.push(node);
        }
    }

    /// Writes the font `node`'s text shows in. The same key written
    /// again changes nothing.
    ///
    /// Needed beside `set_prop`: that call takes a font as any text of
    /// the page's string table, and a text no face is under draws in
    /// the engine's first font with no error. This one takes only a
    /// key a text engine handed out.
    ///
    /// Allocates the first time `page` meets this key (its text and
    /// its three styled keys go into the page's string table).
    #[inline]
    pub fn set_font(&mut self, page: &mut Page, node: impl NodeName, key: &FontKey) {
        self.set_font_by_id(page, node.node(), key)
    }

    /// What `set_font` does, by the id of the node.
    fn set_font_by_id(&mut self, page: &mut Page, node: NodeId, key: &FontKey) {
        let text: StrId = page.intern(key.as_str());
        page.note_font(text);
        self.set_prop_raw(node, PropKey::Font, Value::VText { text, key: NO_KEY });
    }

    /// Takes `set_font` back: `node` shows its text in the font its
    /// file says again (its own `font=`, else the one it inherits).
    #[inline]
    pub fn clear_font(&mut self, node: impl NodeName) {
        self.clear_prop_by_id(node.node(), PropKey::Font)
    }

    /// A code write of a label's text. The first write pushes a fresh
    /// string slot the node owns (never a shared interned one — another
    /// node may show the same words); later writes rewrite that slot in
    /// place. A same-text write changes nothing.
    pub fn set_text(&mut self, page: &mut Page, node: NodeId, text: &str) {
        if page.nodes[node].kind == Kind::Document {
            return self.set_document_source(node, text, false, None);
        }
        if !self.markdown_sources.is_empty() {
            self.forget_markdown(node);
        }
        let owned = self.owned_text[node];
        let id = if owned != NO_STR {
            if page.strings[owned] == text {
                return;
            }
            // The slot is the node's own, pushed on its first write
            // below, so `to_mut` copies nothing here.
            let slot: &mut String = page.strings[owned].to_mut();
            slot.clear();
            slot.push_str(text);
            self.dirty = true;
            // The look keeps the same string id: the retained layout
            // learns of the new words from this list alone.
            self.pending_rewrites.push(node);
            owned
        } else {
            if page.strings.is_empty() {
                page.strings.push(std::borrow::Cow::Borrowed(""));
            }
            page.strings.push(std::borrow::Cow::Owned(text.to_string()));
            let id = StrId::from_index(page.strings.len() - 1);
            self.owned_text[node] = id;
            id
        };
        self.set_prop_raw(node, PropKey::Text, Value::VText { text: id, key: NO_KEY });
    }

    /// The text `node` shows: code's last `set_text`, else the declared
    /// `text=` (a `when` write is not read here). For a code-behind that
    /// needs the typed words at a tap (the caption page's name box) —
    /// read off the writes, no look built, nothing allocated; the free
    /// `resolve` for one string was the pattern the frame road ended (D43).
    pub fn text_of<'a>(&self, page: &'a Page, node: NodeId) -> Option<&'a str> {
        let written: Option<Value> = self.writes.iter().rev().find(|(n, p)| *n == node && p.key == PropKey::Text).map(|(_, p)| p.value);
        match written.or_else(|| page.prop(node, PropKey::Text))? {
            Value::VText { text, .. } => Some(page.str(text)),
            Value::VRich(rich) => Some(page.rich(rich).text()),
            // `text=$name`: the page value's text, as code last wrote it
            // (`set_theme_text`).
            value @ Value::VRef { .. } => match deref(page, self.variant, value) {
                Value::VText { text, .. } => Some(page.str(text)),
                _ => None,
            },
            _ => None,
        }
    }

    /// Shows `rich` on the Label `node`: its letters in runs of formats
    /// (`RichText`, `TextFormat`). The first write gives the node a rich
    /// text of its own in the page; later writes copy into it, in the
    /// room it has. A write of the same rich text changes nothing.
    ///
    /// Needed beside `set_text` for words in more than one format: a bold
    /// file name, a link's color, a word in another font. The letters are
    /// shown as written, never read for marks: a file name with a star in
    /// it shows its star.
    ///
    /// A rich text written again with no more letters, runs and formats
    /// than the node's had allocates nothing.
    ///
    /// A box in the text (`RichText::push_box`) shows a child of the
    /// Label in the line; a child no box places is not shown.
    ///
    /// WARNING: stops the program for a node that is not a Label (no
    /// other kind shows a rich text yet), and for a box that holds no
    /// child of the Label, holds a `Run`, or holds a child another box
    /// holds.
    #[inline]
    pub fn set_rich(&mut self, page: &mut Page, node: impl NodeName, rich: RichStr<'_>) {
        let node: NodeId = node.node();
        if !self.markdown_sources.is_empty() {
            self.forget_markdown(node);
        }
        self.set_rich_by_id(page, node, rich)
    }

    /// Shows `source`, Markdown, on the Label or the Document `node`: its
    /// headings, lists, quotes, code and links in formats
    /// (`markdown::read_markdown`). Each part takes the looks the node's
    /// text theme gives it (`text_theme Reader { h1 font_size=28 }`), over
    /// gogo's, which follow the node's own size and color. A Label lays the
    /// whole text out; a Document the blocks in its view.
    ///
    /// Needed for text made at run time, a Markdown file or an AI's reply,
    /// shown as it reads and not with its stars. Its marks are a file's
    /// `rich"…"` marks, but not the file's names: `{name}`, `{$name}` show
    /// as written and a link's target is always an address, because the
    /// text's writer does not know the page.
    ///
    /// Read before the next frame's layout, so the new text shows in that
    /// frame; `text_of` and `rich_of` return the old text until the next
    /// `tick`, then an empty rich text until the frame writes it. A
    /// reply that grows word by word, written at every word, is read once a
    /// frame. Read again when the theme variant changes.
    ///
    /// The same text written again changes nothing. `set_text` or
    /// `set_rich` after it shows that text, and the Markdown is dropped.
    ///
    /// WARNING: stops the program for a node that is not a Label or a
    /// Document.
    #[cfg(feature = "markdown")]
    pub fn set_markdown(&mut self, page: &mut Page, node: impl NodeName, source: &str) {
        self.set_markdown_by_id(page, node.node(), source, None)
    }

    /// `set_markdown`, with the folder a picture's relative path is read
    /// against: `![map](maps/north.png)` in a file of `C:/notes` shows
    /// `C:/notes/maps/north.png`.
    ///
    /// Needed for a Markdown file the user opens: its pictures sit beside
    /// it. With `set_markdown` a relative path shows the picture's words.
    #[cfg(feature = "markdown")]
    pub fn set_markdown_in(&mut self, page: &mut Page, node: impl NodeName, source: &str, folder: &Path) {
        self.set_markdown_by_id(page, node.node(), source, Some(folder))
    }

    /// What `set_markdown` and `set_markdown_in` do, by the id of the
    /// node.
    #[cfg(feature = "markdown")]
    fn set_markdown_by_id(&mut self, page: &mut Page, node: NodeId, source: &str, folder: Option<&Path>) {
        if page.nodes[node].kind == Kind::Document {
            return self.set_document_source(node, source, true, folder);
        }
        assert!(page.nodes[node].kind == Kind::Label, "`set_markdown` shows Markdown on a Label or a Document, and node {node:?} is a {:?}", page.nodes[node].kind);
        match self.markdown_sources.iter_mut().find(|kept| kept.label == node) {
            Some(kept) if kept.source == source && kept.folder.as_deref() == folder => return,
            Some(kept) => {
                kept.source.clear();
                kept.source.push_str(source);
                if kept.folder.as_deref() != folder {
                    kept.folder = folder.map(Path::to_path_buf);
                }
                kept.is_owed = true;
            }
            None => self.markdown_sources.push(MarkdownSource { label: node, source: source.to_string(), folder: folder.map(Path::to_path_buf), is_owed: true, theme: NO_STR, is_loading: false }),
        }
        self.owe_tasks(node);
        self.show_own_rich(page, node);
        self.dirty = true;
    }

    /// What the Document `node`'s text needs to be read into blocks on
    /// another thread: its Markdown parts' formats, from its size, color
    /// and text theme, as its next frame reads them in. `set_read_text`
    /// then shows the read.
    ///
    /// Needed for a long text: a file of 8 MB takes about 70 ms to read
    /// into blocks, and on the window's thread it would stop the window
    /// that long, at the file's open and at each save.
    ///
    /// Gotcha: a page that was never resolved (a page's `loaded`, before
    /// its first frame) is resolved first, so the reader has the page's
    /// looks and not gogo's defaults. A reader taken later has the last
    /// frame's looks.
    ///
    /// WARNING: stops the program for a node that is not a Document.
    pub fn text_reader(&mut self, page: &Page, node: impl NodeName) -> crate::document::TextReader {
        let node: NodeId = node.node();
        assert!(page.nodes[node].kind == Kind::Document, "`text_reader` reads a Document's text, and node {node:?} is a {:?}", page.nodes[node].kind);
        // Its first frame resolves it whole anyway, and that frame's layout
        // is a whole one: the frame's own resolve then patches only what
        // was written after.
        if self.resolved.placement.len() != page.nodes.len() {
            self.resolve_retained(page);
        }
        let code: crate::syntax::CodeColors = self.code_colors(page, node);
        #[cfg(feature = "markdown")]
        {
            let theme: Option<TextThemeDef> = self.text_theme_of(page, node).copied();
            crate::document::TextReader { formats: self.markdown_formats(page, node, theme.as_ref()), code }
        }
        #[cfg(not(feature = "markdown"))]
        crate::document::TextReader { code }
    }

    /// The colors of code's words on the Document `node`
    /// (`TextReader::read_code`): gogo's for its text color.
    fn code_colors(&self, page: &Page, node: NodeId) -> crate::syntax::CodeColors {
        crate::syntax::CodeColors::new(self.resolved.font_color(page, node).unwrap_or(crate::draw::DEFAULT_TEXT_COLOR))
    }

    /// What shows behind the letters of `node`: the `background=` of the boxes
    /// around it, its own first, each over the next one out, and behind the
    /// last one black for a light text and white for a dark one.
    ///
    /// Needed to know which colors read well as letters there
    /// (`document::color_bars`).
    ///
    /// Gotcha: it sees no picture, and not the page a ChildPage's page lies on.
    fn color_behind(&self, page: &Page, node: NodeId) -> Color_Straight_Srgb_4xU8_RGBA {
        let text: Color_Straight_Srgb_4xU8_RGBA = self.resolved.font_color(page, node).unwrap_or(crate::draw::DEFAULT_TEXT_COLOR);
        let last = Color_Straight_Srgb_4xU8_RGBA::opaque(if crate::syntax::CodeColors::is_light(text) { 0x000000 } else { 0xFFFFFF });
        let (mut behind, mut left): ([f32; 3], f32) = ([0.0; 3], 1.0);
        let mut add = |color: Color_Straight_Srgb_4xU8_RGBA| {
            let [red, green, blue, alpha]: [f32; 4] = color.to_f32();
            for (sum, part) in behind.iter_mut().zip([red, green, blue]) {
                *sum += part * alpha * left;
            }
            left *= 1.0 - alpha;
            left > 0.0
        };
        let mut around: NodeId = node;
        while around != NO_NODE && self.resolved.color(page, around, PropKey::Background).is_none_or(&mut add) {
            around = self.resolved.placed_parent(page, around);
        }
        add(last);
        let [red, green, blue]: [u8; 3] = behind.map(|part| (part * 255.0).round() as u8);
        Color_Straight_Srgb_4xU8_RGBA([red, green, blue, 255])
    }

    /// Shows `read`, a text read into blocks on another thread
    /// (`TextReader::read_markdown`, `TextReader::read_plain`), on the
    /// Document `node`: what `set_markdown` or `set_text` shows, with no
    /// read on the window's thread. From the next frame's layout.
    ///
    /// Needed for a long text (`text_reader`).
    ///
    /// Gotcha: when the Document's formats changed since its reader was
    /// taken (a theme turned dark, a text theme written), the next frame
    /// reads the text again itself: what shows is never in old looks.
    ///
    /// The same text written again changes nothing.
    ///
    /// WARNING: stops the program for a node that is not a Document.
    pub fn set_read_text(&mut self, page: &mut Page, node: impl NodeName, read: crate::document::ReadText) {
        self.set_read_text_by_id(page, node.node(), read, None)
    }

    /// `set_read_text`, with the folder a picture's relative path is read
    /// against, as `set_markdown_in`: `![map](maps/north.png)` in a file of
    /// `C:/notes` shows `C:/notes/maps/north.png`.
    pub fn set_read_text_in(&mut self, page: &mut Page, node: impl NodeName, read: crate::document::ReadText, folder: &Path) {
        self.set_read_text_by_id(page, node.node(), read, Some(folder))
    }

    /// What `set_read_text` and `set_read_text_in` do, by the id of the
    /// node.
    fn set_read_text_by_id(&mut self, page: &Page, node: NodeId, read: crate::document::ReadText, folder: Option<&Path>) {
        assert!(page.nodes[node].kind == Kind::Document, "`set_read_text` shows a text on a Document, and node {node:?} is a {:?}", page.nodes[node].kind);
        let crate::document::ReadText { text, read } = read;
        let is_markdown: bool = read.is_markdown();
        let syntax: crate::syntax::Syntax = read.syntax;
        match self.document_sources.iter_mut().find(|kept| kept.node == node) {
            // The colors of the rest of it (`TextReader::read_code_start`): what
            // was selected and typed in it stays.
            Some(kept) if kept.is_same(&text, is_markdown, syntax, folder) => {
                kept.is_from_file = false;
                if !kept.is_start || read.is_start {
                    return;
                }
                kept.is_start = false;
                kept.read = Some(read);
            }
            Some(kept) => {
                kept.source = text;
                kept.wrote(is_markdown, syntax, folder, Some(read));
            }
            None => self.document_sources.push(DocumentSource::new(node, text, is_markdown, syntax, folder, Some(read))),
        }
        #[cfg(feature = "markdown")]
        self.owe_tasks(node);
        self.dirty = true;
    }

    /// Makes Label `node` show a rich text of its own from the next
    /// resolve, empty when it showed another text: the one the frame fills
    /// with Markdown in place (`write_markdowns`).
    ///
    /// Needed so a Label's first Markdown shows in the frame after
    /// `set_markdown`: the frame writes Markdown after its resolve, and
    /// that frame's layout reads only a rich text the Label already shows.
    #[cfg(feature = "markdown")]
    fn show_own_rich(&mut self, page: &mut Page, node: NodeId) {
        let owned: RichId = self.owned_rich.get(node.index()).copied().unwrap_or(NO_RICH);
        let is_shown: bool = owned != NO_RICH && self.writes.iter().rev().find(|(n, p)| *n == node && p.key == PropKey::Text).is_some_and(|(_, p)| p.value == Value::VRich(owned));
        if !is_shown {
            self.set_rich_by_id(page, node, RichText::new().as_rich_str());
        }
    }

    /// Whether a text of `page` waits for a picture that was loading when
    /// it was written (`TextMeasure::find_picture` said `Loading`).
    ///
    /// Needed by a host whose picture landed: it lays out again only the
    /// pages that wait for one.
    pub fn is_picture_loading(&self, page: &Page) -> bool {
        #[cfg(feature = "markdown")]
        if self.markdown_sources.iter().any(|kept| kept.is_loading) {
            return true;
        }
        page.documents.iter().any(|view| view.is_picture_loading())
    }

    /// Drops the Markdown code wrote on `label` (`set_markdown`): another
    /// write of its text came after it.
    ///
    /// Needed so a theme change does not write the old Markdown over the
    /// text code wrote since.
    #[cold]
    #[inline(never)]
    fn forget_markdown(&mut self, label: NodeId) {
        self.markdown_sources.retain(|kept| kept.label != label);
        #[cfg(feature = "markdown")]
        self.owe_tasks(label);
    }

    /// Adds `more`, Markdown, to the end of the text the Document or the
    /// Label `node` shows (`set_markdown`): read with the rest before the
    /// next frame's layout. A Document lays out again only the blocks whose
    /// words changed; a Label lays its whole text out again. On a Document
    /// that shows plain text (`set_text`), the whole text reads as
    /// Markdown from then on.
    ///
    /// Needed for a reply that arrives a few words at a time: code hands
    /// over the new words alone.
    ///
    /// WARNING: stops the program for a node that is not a Label or a
    /// Document.
    #[cfg(feature = "markdown")]
    pub fn append_markdown(&mut self, page: &mut Page, node: impl NodeName, more: &str) {
        self.replace_markdown_end(page, node, 0, more);
    }

    /// As `append_markdown`, in place of the last `bytes` bytes of the text the
    /// Document or the Label `node` shows.
    ///
    /// Needed for a text whose end changes while it grows, such as a line for a
    /// command that runs and then ended: with all of it written again
    /// (`set_markdown`) the reader loses what they selected.
    ///
    /// Gotcha: a selection of nothing but letters that differ from those there is
    /// gone. Any other stays on its letters, and one around those that differ goes
    /// around the new ones.
    ///
    /// WARNING: stops the program for a node that is not a Label or a Document,
    /// and for `bytes` that end inside a letter.
    #[cfg(feature = "markdown")]
    pub fn replace_markdown_end(&mut self, page: &mut Page, node: impl NodeName, bytes: usize, more: &str) {
        let node: NodeId = node.node();
        if bytes == 0 && more.is_empty() {
            return;
        }
        if page.nodes[node].kind == Kind::Document {
            let Some(kept) = self.document_sources.iter_mut().find(|kept| kept.node == node) else { return self.set_document_source(node, more, true, None) };
            kept.stop_editing();
            kept.replace_end(bytes, more);
            kept.is_markdown = true;
            kept.is_owed = true;
            kept.is_from_file = false;
            // Blocks read on another thread are of the text before.
            kept.read = None;
        } else {
            let Some(kept) = self.markdown_sources.iter_mut().find(|kept| kept.label == node) else { return self.set_markdown_by_id(page, node, more, None) };
            kept.source.truncate(kept.source.len().saturating_sub(bytes));
            kept.source.push_str(more);
            kept.is_owed = true;
        }
        self.owe_tasks(node);
        self.dirty = true;
    }

    /// The text of the Document `node`, its line's (`text=`) or the one code
    /// wrote (`set_markdown`, `set_text`, `append_markdown`), or the Markdown
    /// code wrote on the Label `node` (`set_markdown`), as written: marks and
    /// all.
    ///
    /// Needed to read back what a Document shows: its text is kept apart
    /// from the page's texts, so `text_of` does not see it.
    ///
    /// What was typed into a Document that is typed in (`editable=true`) is
    /// in it, from the key that typed it.
    ///
    /// Returns `None` for a Document with no text, and for a Label with no
    /// Markdown from code, or whose Markdown a later `set_text` or `set_rich`
    /// replaced.
    pub fn source_of(&self, node: impl NodeName) -> Option<&str> {
        let node: NodeId = node.node();
        if let Some(kept) = self.document_sources.iter().find(|kept| kept.node == node) {
            return Some(kept.text());
        }
        #[cfg(feature = "markdown")]
        return self.markdown_sources.iter().find(|kept| kept.label == node).map(|kept| kept.source.as_str());
        #[cfg(not(feature = "markdown"))]
        None
    }

    /// Where the selection of the Document `node` starts and ends in the
    /// text code wrote on it (`set_markdown`, `set_text`,
    /// `append_markdown`): `None` when nothing is selected, or `node` is
    /// no Document.
    ///
    /// Needed by code that acts on what the reader selected: quotes it,
    /// looks it up, asks about it. The places stay right while a reply
    /// grows; a new text drops the selection. With many carets in a
    /// Document that is typed in: what the first one put selects.
    pub fn selected_places(&self, node: impl NodeName) -> Option<std::ops::Range<SourceByte>> {
        let node: NodeId = node.node();
        let kept: &DocumentSource = self.document_sources.iter().find(|kept| kept.node == node)?;
        let (start, end): (SourceByte, SourceByte) = kept.selected()?;
        let len: usize = kept.text().len();
        let (start, end): (SourceByte, SourceByte) = (SourceByte(start.0.min(len)), SourceByte(end.0.min(len)));
        (start < end).then_some(start..end)
    }

    /// The text code wrote on the Document `node` between its selection's
    /// places (`selected_places`), as written: a Markdown text's marks and
    /// all. `None` when nothing is selected.
    pub fn selected_source(&self, node: impl NodeName) -> Option<&str> {
        let node: NodeId = node.node();
        let places: std::ops::Range<SourceByte> = self.selected_places(node)?;
        let kept: &DocumentSource = self.document_sources.iter().find(|kept| kept.node == node)?;
        kept.text().get(places.start.0..places.end.0)
    }

    /// Where the selection of the Document `node` starts in the text code
    /// wrote on it, also when it is empty: the place a click put it. `None`
    /// when it has none, or `node` is no Document.
    ///
    /// Needed by code that follows where the reader is in a text: a click
    /// on a line selects nothing, and `selected_places` says nothing of it.
    pub fn selection_start(&self, node: impl NodeName) -> Option<SourceByte> {
        let node: NodeId = node.node();
        let kept: &DocumentSource = self.document_sources.iter().find(|kept| kept.node == node)?;
        Some(SourceByte(kept.selected()?.0.0.min(kept.text().len())))
    }

    /// Where the caret of the Document `node` is in its text, when it is
    /// typed in with one caret and nothing selected.
    ///
    /// Needed by code that offers what fits there: with words selected, or
    /// with several carets, one place says nothing of the others.
    pub fn lone_caret(&self, node: impl NodeName) -> Option<SourceByte> {
        let node: NodeId = node.node();
        let editing: &crate::document::edit::Editing = self.document_sources.iter().find(|kept| kept.node == node)?.edit.as_deref()?;
        let [caret] = editing.text.carets() else { return None };
        (!editing.has_selection()).then(|| caret.head())
    }

    /// Where the caret added last to the Document `node`, which is typed in,
    /// selects from, and where it is. `None` while it has not the keyboard.
    pub(crate) fn newest_caret(&self, node: NodeId) -> Option<(SourceByte, SourceByte)> {
        let editing: &crate::document::edit::Editing = self.document_sources.iter().find(|kept| kept.node == node)?.edit.as_deref()?;
        let caret: gogo_edit::Caret = editing.text.newest_caret();
        self.has(node, FOCUSED).then(|| (caret.anchor(), caret.head()))
    }

    /// Selects the text between `places` in the Document `node` and
    /// brings it into view: where it shows when it shows whole, else a
    /// third down from the view's top. On the next frame's layout, which
    /// raises the Document's `on:select` when that is another selection.
    ///
    /// Needed to show the reader a part of a text: a line an error names,
    /// a box picked in a page the text makes.
    ///
    /// Does nothing on a node that has no text from code.
    pub fn select_places(&mut self, node: impl NodeName, places: std::ops::Range<SourceByte>) {
        let node: NodeId = node.node();
        let Some(kept) = self.document_sources.iter_mut().find(|kept| kept.node == node) else { return };
        let len: usize = kept.text().len();
        let (start, end): (SourceByte, SourceByte) = (SourceByte(places.start.0.min(len)), SourceByte(places.end.0.min(len)));
        kept.reveal = Some((start, end.max(start)));
        kept.top = None;
        self.ask_select(node, SelectAsk::Places { start, end: end.max(start) });
    }

    /// The place in the text code wrote on the Document `node` of what shows
    /// at the top of its view, by the last frame: 0 for one not scrolled.
    /// After `set_place_at_top`, the place asked for until the next frame has
    /// scrolled there.
    ///
    /// Needed to show the same part of a text another way, or at a program's
    /// next start: a Markdown file as it reads and as it is written. A
    /// distance (`scroll_of`) shows other lines there.
    ///
    /// Returns `None` for a node with no text from code.
    pub fn place_at_top(&self, page: &Page, node: impl NodeName) -> Option<SourceByte> {
        let node: NodeId = node.node();
        let kept: &DocumentSource = self.document_sources.iter().find(|kept| kept.node == node)?;
        let (place, is_whole): (SourceByte, bool) = kept.top.map(|top| (top, false)).or_else(|| page.documents.iter().find(|view| view.node == node).map(|view| view.place_at_top())).unwrap_or_default();
        let text: &str = kept.text();
        let place: usize = (0..=place.0.min(text.len())).rev().find(|at| text.is_char_boundary(*at)).unwrap_or(0);
        // With the signs before a heading, an item, a quote.
        Some(SourceByte(if is_whole { text[..place].rfind('\n').map_or(0, |end| end + 1) } else { place }))
    }

    /// Leaves what the Document `node` shows where it is at the next frame,
    /// though its text is another one then: write that text (`set_markdown`)
    /// in the same frame.
    ///
    /// Needed for a change in the middle of a text that is scrolled to its
    /// end, such as a part that unfolds: a Document at its end follows its end
    /// as the text grows, and what the person pressed would go up and away.
    ///
    /// Gotcha: a text that is shorter now shows more above, as far as it has
    /// to. Does nothing on a node that has no text from code.
    pub fn keep_view_still(&mut self, node: impl NodeName) {
        let node: NodeId = node.node();
        let Some(kept) = self.document_sources.iter_mut().find(|kept| kept.node == node) else { return };
        kept.is_still = true;
    }

    /// Scrolls the Document `node` at the next frame so that what `place` in
    /// its text shows is at the top of its view, what `place_at_top` said. A
    /// new text written before that frame (`set_text`, `set_read_text`) is
    /// the one it is a place of. The selection stays.
    ///
    /// Gotcha: near the text's end the view stops there, so more shows above
    /// it. A Document that does not show (`visibility=gone`) scrolls once it
    /// does.
    ///
    /// Does nothing on a node that has no text from code.
    pub fn set_place_at_top(&mut self, node: impl NodeName, place: SourceByte) {
        let node: NodeId = node.node();
        let Some(kept) = self.document_sources.iter_mut().find(|kept| kept.node == node) else { return };
        kept.top = Some(place);
        kept.reveal = None;
        self.dirty = true;
    }

    /// Highlights `places` in the text code wrote on the Document `node`,
    /// each from where its words start to where they end: their words
    /// show over the Document's `highlight_color=`, until the next call
    /// or a new text. An empty list highlights nothing.
    ///
    /// Needed to show at once every place a search found, the one
    /// selected among them.
    ///
    /// Does nothing on a node that has no text from code.
    pub fn highlight_places(&mut self, node: impl NodeName, places: &[std::ops::Range<SourceByte>]) {
        let node: NodeId = node.node();
        let Some(kept) = self.document_sources.iter_mut().find(|kept| kept.node == node) else { return };
        if kept.highlights.is_empty() && places.is_empty() {
            return;
        }
        let len: usize = kept.text().len();
        // The places are of the text as it is now: what was typed before this
        // call moves them no more.
        if let Some(editing) = kept.edit.as_deref_mut() {
            let typed: gogo_edit::Changes = editing.text.take_changes();
            editing.unread = editing.unread.then(&typed);
        }
        kept.highlights.clear();
        kept.highlights.extend(places.iter().map(|place| (SourceByte(place.start.0.min(len)), SourceByte(place.end.0.min(len)))));
        kept.highlights.sort_unstable_by_key(|(start, _)| *start);
        kept.are_highlights_owed = true;
        self.dirty = true;
    }

    /// Every place where the Document `node` shows `words`, in order, big and
    /// small letters taken as the same: ranges of the text code wrote, as
    /// `highlight_places` and `select_places` take them.
    ///
    /// Needed by a find bar (Ctrl+F). The text itself, searched, finds what
    /// nobody sees in a Markdown one: the address of a link.
    ///
    /// Gotcha: words that start in one paragraph and end in the next are not
    /// found.
    ///
    /// Returns `None` for a Markdown text written since the last frame, which
    /// has not shown yet: ask again after the next layout.
    pub fn find_words(&self, page: &Page, node: impl NodeName, words: &str) -> Option<Vec<std::ops::Range<SourceByte>>> {
        let node: NodeId = node.node();
        let Some(kept) = self.document_sources.iter().find(|kept| kept.node == node) else { return Some(Vec::new()) };
        if !kept.is_markdown {
            return Some(places_in(kept.text(), words).map(|place| SourceByte(place.start)..SourceByte(place.end)).collect());
        }
        page.documents.iter().find(|view| view.node == node && !kept.is_owed).map(|view| view.find_words(words))
    }

    /// Shows the colors that `colors` finds in the text of the Document `node`,
    /// from the next frame on, in a text that shows as it is written
    /// (`set_text`, `TextReader::read_code`): a thick bar of its color under
    /// each one, and the letters of one written out (`#5B8CFF`) in that color,
    /// where it reads well on the Document's background. `None`: none of them.
    /// A new text keeps them.
    ///
    /// Needed so a person sees the color that `#5B8CFF` and `$accent` are. The
    /// letters keep their places.
    ///
    /// Call it again with another value when a name stands for another color;
    /// only the lines that say it are drawn again.
    ///
    /// Does nothing on a node that has no text from code.
    pub fn show_colors(&mut self, node: impl NodeName, colors: Option<Arc<dyn crate::syntax::ColorsInLine>>) {
        let node: NodeId = node.node();
        let Some(kept) = self.document_sources.iter_mut().find(|kept| kept.node == node) else { return };
        kept.colors = colors;
        self.dirty = true;
    }

    /// Makes the letters `place` of the text of the Document `node` a link, in
    /// place of the one it made before: a line shows under them, the mouse is a
    /// hand over them, and a press on them sends the Document's
    /// `on:run_activate=` handler the link's id and selects nothing. `None`: no
    /// link. An edit of the text takes it away.
    ///
    /// Needed for what leads somewhere only while a key is held: a name in code
    /// with Ctrl (`letter_at` says which one the mouse is on).
    ///
    /// Does nothing on a node that has no text from code.
    pub fn link_place(&mut self, node: impl NodeName, link: Option<(std::ops::Range<SourceByte>, LinkId)>) {
        let node: NodeId = node.node();
        let Some(kept) = self.document_sources.iter_mut().find(|kept| kept.node == node) else { return };
        let len: usize = kept.text().len();
        let link = link.map(|(place, link)| (SourceByte(place.start.0.min(len)), SourceByte(place.end.0.min(len)), link));
        if link == kept.link {
            return;
        }
        kept.link = link;
        kept.is_link_owed = true;
        self.dirty = true;
    }

    /// The letter of the Document `node`'s text that shows at `at`, a point of
    /// the page, by its last layout (`rects`): its place in the text.
    ///
    /// Returns `None` for a point beside the letters, over a picture, and for a
    /// node with no text from code.
    pub fn letter_at(&self, page: &Page, rects: &[RectEpx], node: impl NodeName, at: PointEpx, text: &dyn TextMeasure) -> Option<SourceByte> {
        let node: NodeId = node.node();
        let view = page.documents.iter().find(|view| view.node == node)?;
        let rect: RectEpx = *rects.get(node.index())?;
        if !rect.contains(at) {
            return None;
        }
        let (font, _, _, _): (StrId, Epx, Epx, Epx) = view.rows_look();
        view.letter_at(at - rect.origin(), (font != NO_STR).then(|| &*page.strings[font]), &page.rich_texts, text)
    }

    /// Where a caret at `place` of the text of the Document `node`, which is
    /// typed in, shows in the page, by its last layout (`rects`).
    ///
    /// Returns `None` while that is scrolled out of view.
    pub fn place_box(&self, page: &Page, rects: &[RectEpx], node: impl NodeName, place: SourceByte, text: &dyn TextMeasure) -> Option<RectEpx> {
        let node: NodeId = node.node();
        let editing: &crate::document::edit::Editing = self.document_sources.iter().find(|kept| kept.node == node)?.edit.as_deref()?;
        let view = page.documents.iter().find(|view| view.node == node)?;
        let rect: RectEpx = *rects.get(node.index())?;
        let (font, _, _, _): (StrId, Epx, Epx, Epx) = view.rows_look();
        let own: RectEpx = view.place_rect(editing.text.text(), place, (font != NO_STR).then(|| &*page.strings[font]), text)?;
        let shown: RectEpx = RectEpx { x: rect.x + own.x, y: rect.y + own.y, ..own };
        (shown.bottom() > rect.y && shown.y < rect.bottom() && !view.is_beside_view(own)).then_some(shown)
    }

    /// Whether the last layout of the page's Documents owes an event
    /// (`take_document_events`).
    ///
    /// Needed so a host asks every page each frame for the price of one
    /// test: nearly no frame owes one.
    #[inline]
    pub fn has_document_events(&self) -> bool {
        !self.document_events_owed.is_empty()
    }

    /// The events that the last layout of the page's Documents raised: the
    /// `on:select=` of each whose selection changed, and the `on:change=` of a
    /// `template CodeBlock` for each block of code that came into view or has
    /// another text. Its line's action is carried out first, as an input call
    /// does.
    ///
    /// Needed after the layout: it finds the letters a press was on, and the
    /// blocks in view. A host hands the events to the page's code and lays the
    /// page out again in the same frame.
    ///
    /// Returns no event, and allocates nothing, while none is owed.
    pub fn take_document_events(&mut self, page: &Page) -> crate::input::EventList {
        let mut events: crate::input::EventList = crate::input::EventList::new();
        for (node, kind) in std::mem::take(&mut self.document_events_owed) {
            let event: crate::input::Event = crate::input::Event::on(page, node, kind);
            let Some(action) = event.action else { continue };
            self.carry_out(page, node, action);
            events.push(event);
        }
        events
    }

    /// The selected words of the Document `node`, as they show: what a
    /// copy puts on the clipboard (`Input::selected_text`). No bullet, no
    /// number and no mark; a line break between two items of a list or
    /// two lines of plain text, an empty line between other blocks.
    /// `None` when nothing is selected.
    pub fn selected_words(&self, page: &Page, node: impl NodeName) -> Option<String> {
        let node: NodeId = node.node();
        let places: std::ops::Range<SourceByte> = self.selected_places(node)?;
        if self.document_sources.iter().any(|kept| kept.node == node && kept.edit.is_some()) {
            // A text that is typed in shows as it is written.
            return self.selected_source(node).map(str::to_string);
        }
        let view: &crate::document::DocumentView = page.documents.iter().find(|view| view.node == node)?;
        let words: String = view.selected_words(view.sources.words_at(places.start), view.sources.words_at(places.end));
        (!words.is_empty()).then_some(words)
    }

    /// Keeps what a press, a drag or a key asked of the selection of the
    /// Document `node`, for the next frame's lay-out to carry out
    /// (`DocumentView::resolve`). A drag asked after a drag replaces it.
    /// A Document with no text keeps nothing.
    pub(crate) fn ask_select(&mut self, node: NodeId, ask: SelectAsk) {
        let Some(kept) = self.document_sources.iter_mut().find(|kept| kept.node == node) else { return };
        if matches!((kept.asks.last(), ask), (Some(SelectAsk::Drag { .. }), SelectAsk::Drag { .. })) {
            kept.asks.pop();
        }
        kept.asks.push(ask);
        self.dirty = true;
    }

    /// Whether the Document `node` has a selection, or a press asked for
    /// one: what a tap on it or the back key drops.
    pub(crate) fn has_document_selection(&self, node: NodeId) -> bool {
        self.document_sources.iter().any(|kept| {
            let is_selected: bool = match &kept.edit {
                Some(editing) => editing.has_selection(),
                None => kept.selection.is_some_and(|selection| selection.range().0 < selection.range().1),
            };
            kept.node == node && (is_selected || !kept.asks.is_empty())
        })
    }

    /// Whether the Document `node` is typed in: it says `editable=true`, and
    /// its text is plain or code. One that shows Markdown is read: its marks
    /// do not show.
    pub fn is_editable(&self, page: &Page, node: impl NodeName) -> bool {
        let node: NodeId = node.node();
        page.nodes[node].kind == Kind::Document && self.resolved.bool(page, node, PropKey::Editable).unwrap_or(false) && !self.document_sources.iter().any(|kept| kept.node == node && kept.is_markdown)
    }

    /// Makes the text of the Document `node` one that is typed in: with a
    /// caret and undo (`Editing`). A Document with no text yet gets an empty
    /// one. Done already: nothing happens.
    ///
    /// Needed at the first press, key or edit, and not when the text comes: a
    /// file that is only read keeps none of it.
    ///
    /// Returns `None` for a text that shows as Markdown.
    pub(crate) fn start_editing(&mut self, node: NodeId) -> Option<&mut Editing> {
        let at: usize = match self.document_sources.iter().position(|kept| kept.node == node) {
            Some(at) => at,
            None => {
                self.document_sources.push(DocumentSource::new(node, String::new(), false, crate::syntax::Syntax::None, None, None));
                self.dirty = true;
                self.document_sources.len() - 1
            }
        };
        let kept: &mut DocumentSource = &mut self.document_sources[at];
        if kept.is_markdown {
            return None;
        }
        if kept.edit.is_none() {
            let mut editing: Editing = Editing::new(std::mem::take(&mut kept.source), kept.selection.take().map(|selection| selection.range()));
            editing.text.set_language(kept.syntax.language());
            kept.edit = Some(Box::new(editing));
        }
        kept.edit.as_deref_mut()
    }

    /// The Document `node` took the keyboard: what is typed from now on is
    /// heard when it leaves (`keyboard_left`).
    pub(crate) fn keyboard_came(&mut self, node: NodeId) {
        if let Some(editing) = self.start_editing(node) {
            editing.version_at_focus = editing.text.version();
        }
    }

    /// The keyboard leaves the Document `node`. Returns whether its text is
    /// another than when it came.
    pub(crate) fn keyboard_left(&self, node: NodeId) -> bool {
        self.document_sources.iter().find(|kept| kept.node == node).and_then(|kept| kept.edit.as_deref()).is_some_and(|editing| editing.text.version() != editing.version_at_focus)
    }

    /// Runs `run` on the text of the Document `node` and its carets, as a key
    /// does: the next frame shows the change and brings the caret added last
    /// into view (`Editing::run` says for which commands it does not). What
    /// presses asked before comes first.
    ///
    /// Returns whether the text changed.
    pub(crate) fn edit_document(&mut self, page: &mut Page, node: NodeId, measure: &dyn TextMeasure, run: impl FnOnce(&mut Editing, &mut DocumentRows<'_>)) -> bool {
        self.settle_presses(page, measure);
        let Some(editing) = self.start_editing(node) else { return false };
        let version: u64 = editing.text.version();
        let mut rows: DocumentRows<'_> = document_rows(page, node, measure);
        editing.is_reveal_owed = true;
        run(editing, &mut rows);
        editing.is_stale = true;
        editing.has_handles = false;
        let is_changed: bool = editing.text.version() != version;
        self.dirty = true;
        is_changed
    }

    /// `edit_document` for a change that asks no rows: a paste, letters
    /// composed.
    pub(crate) fn change_document(&mut self, node: NodeId, run: impl FnOnce(&mut TextEdit)) -> bool {
        let Some(editing) = self.start_editing(node) else { return false };
        let version: u64 = editing.text.version();
        run(&mut editing.text);
        editing.is_stale = true;
        editing.is_reveal_owed = true;
        editing.has_handles = false;
        let is_changed: bool = editing.text.version() != version;
        self.dirty = true;
        is_changed
    }

    /// Whether a press in a Document that is typed in waits for the next
    /// frame to say where its caret goes (`settle_presses`).
    pub fn has_presses_to_settle(&self) -> bool {
        self.document_sources.iter().any(|kept| !kept.asks.is_empty() && kept.edit.is_some())
    }

    /// Puts the carets of each Document that is typed in where the presses
    /// since the last frame were, as the next frame would.
    ///
    /// Needed before a paste, a cut or a copy that comes in the same frame as
    /// a click (the program was busy): it goes where the click was.
    /// `Input::key` does it by itself.
    pub fn settle_presses(&mut self, page: &mut Page, measure: &dyn TextMeasure) {
        for kept in self.document_sources.iter_mut().filter(|kept| !kept.asks.is_empty() && kept.edit.is_some()) {
            let Some(at) = page.documents.iter().position(|view| view.node == kept.node) else { continue };
            read_edits(kept, &mut page.documents[at], &mut page.rich_texts);
            if kept.is_owed {
                // The whole text is read by the frame, and the presses after.
                continue;
            }
            let mut view: crate::document::DocumentView = page.documents.swap_remove(at);
            let mut rows: DocumentRows<'_> = rows_of(page, &view, measure);
            if let Some(editing) = kept.edit.as_deref_mut() {
                view.press_carets(&kept.asks, editing, &mut rows);
            }
            kept.asks.clear();
            page.documents.push(view);
            self.dirty = true;
        }
    }

    /// Changes the text of the Document `node` from code, in one step of
    /// undo: the letters of each place become the new ones. The places are of
    /// the text as it is now (`source_of`), in any order; the carets and the
    /// selections stay at the letters they were at. Every line that did not
    /// change keeps its lay-out, and no `on:edit=` is raised.
    ///
    /// Needed to change a text someone may be typing in: `set_text` is
    /// another text, with no undo.
    ///
    /// `Err` for two places that overlap, and for one that is not in the text
    /// or starts inside a letter: nothing changes then.
    ///
    /// WARNING: stops the program for a node that is not a Document, or one
    /// that shows Markdown.
    pub fn edit_text<'t>(&mut self, page: &Page, node: impl NodeName, edits: impl IntoIterator<Item = (std::ops::Range<SourceByte>, &'t str)>) -> Result<(), EditError> {
        let node: NodeId = node.node();
        assert!(page.nodes[node].kind == Kind::Document, "`edit_text` changes a Document's text, and node {node:?} is a {:?}", page.nodes[node].kind);
        let Some(editing) = self.start_editing(node) else { panic!("`edit_text` changes a text with undo, and Document {node:?} shows Markdown: write it with `set_markdown`") };
        editing.text.edit(edits)?;
        editing.is_stale = true;
        self.dirty = true;
        Ok(())
    }

    /// Takes the last change of the Document `node`'s text back, as Ctrl+Z
    /// does, and shows the place. No `on:edit=` is raised.
    ///
    /// Returns false when there is none.
    pub fn undo(&mut self, node: impl NodeName) -> bool {
        self.undo_or_redo(node.node(), TextEdit::undo)
    }

    /// Makes the change `undo` took back again, as Ctrl+Y does.
    ///
    /// Returns false when there is none.
    pub fn redo(&mut self, node: impl NodeName) -> bool {
        self.undo_or_redo(node.node(), TextEdit::redo)
    }

    /// What `undo` and `redo` do.
    fn undo_or_redo(&mut self, node: NodeId, run: fn(&mut TextEdit) -> bool) -> bool {
        let Some(editing) = self.document_sources.iter_mut().find(|kept| kept.node == node).and_then(|kept| kept.edit.as_deref_mut()) else { return false };
        let is_changed: bool = run(&mut editing.text);
        editing.is_stale |= is_changed;
        editing.is_reveal_owed |= is_changed;
        self.dirty |= is_changed;
        is_changed
    }

    /// Whether the text of the Document `node` is another than code wrote, or
    /// than at the last `mark_saved`. Typed and taken back, it is not.
    ///
    /// Needed to show that a file has changes nobody saved.
    pub fn is_changed(&self, node: impl NodeName) -> bool {
        let node: NodeId = node.node();
        self.document_sources.iter().find(|kept| kept.node == node).and_then(|kept| kept.edit.as_deref()).is_some_and(|editing| editing.text.is_changed())
    }

    /// Says that the text of the Document `node` is saved as it is now
    /// (`is_changed`). Ctrl+Z still goes back past it.
    pub fn mark_saved(&mut self, node: impl NodeName) {
        let node: NodeId = node.node();
        if let Some(editing) = self.document_sources.iter_mut().find(|kept| kept.node == node).and_then(|kept| kept.edit.as_deref_mut()) {
            editing.text.mark_saved();
        }
    }

    /// The text a copy from the Document `node` puts on the clipboard: what
    /// is selected, as it shows; in one that is typed in what its carets
    /// select, or with nothing selected their whole lines. `None` when there
    /// is nothing to copy.
    pub(crate) fn copied_words(&self, page: &Page, node: NodeId) -> Option<String> {
        let editing: Option<&Editing> = self.document_sources.iter().find(|kept| kept.node == node).and_then(|kept| kept.edit.as_deref());
        let Some(editing) = editing.filter(|editing| editing.has_selection() || self.is_editable(page, node)) else { return self.selected_words(page, node) };
        let text: String = crate::document::edit::keep_copied(editing.text.copied());
        (!text.is_empty()).then_some(text)
    }

    /// Keeps `source` as the text the Document `node` shows, Markdown or
    /// plain, for the next frame to read (`read_documents`). The same text
    /// written again changes nothing.
    fn set_document_source(&mut self, node: NodeId, source: &str, is_markdown: bool, folder: Option<&Path>) {
        let syntax: crate::syntax::Syntax = crate::syntax::Syntax::None;
        match self.document_sources.iter_mut().find(|kept| kept.node == node) {
            Some(kept) if kept.is_same(source, is_markdown, syntax, folder) => return kept.is_from_file = false,
            Some(kept) => {
                kept.source.clear();
                kept.source.push_str(source);
                kept.wrote(is_markdown, syntax, folder, None);
            }
            None => self.document_sources.push(DocumentSource::new(node, source.to_string(), is_markdown, syntax, folder, None)),
        }
        #[cfg(feature = "markdown")]
        self.owe_tasks(node);
        self.dirty = true;
    }

    /// Whether the Document `node` shows the text its file gives it, as the file
    /// has it: code wrote no other, and nobody typed in it. `None`: it has no text
    /// yet.
    pub(crate) fn is_document_text_from_file(&self, node: NodeId) -> Option<bool> {
        self.document_sources.iter().find(|kept| kept.node == node).map(|kept| kept.is_from_file && kept.edit.is_none())
    }

    /// Writes the text a file gives the Document `node` (`take_file_texts`).
    pub(crate) fn write_file_text(&mut self, node: NodeId, text: &str, is_markdown: bool) {
        self.set_document_source(node, text, is_markdown, None);
        if let Some(kept) = self.document_sources.iter_mut().find(|kept| kept.node == node) {
            kept.is_from_file = true;
        }
    }

    /// Reads the text code wrote on each Document since the last frame
    /// into its view (`Page::documents`), and again a Markdown text whose
    /// parts' formats changed (a theme turned dark, picked another text
    /// theme), and gives each view its blocks' looks.
    ///
    /// Needed in the frame road between the resolve and the layout: the
    /// formats are the ones this frame resolved, and the blocks are laid
    /// out in the same frame.
    fn read_documents(&mut self, page: &mut Page) {
        let mut sources: Vec<DocumentSource> = std::mem::take(&mut self.document_sources);
        for kept in sources.iter_mut() {
            let theme: Option<TextThemeDef> = self.text_theme_of(page, kept.node).copied();
            // Code is read again in the colors of this frame's text color.
            if kept.syntax != crate::syntax::Syntax::None {
                let colors: crate::syntax::CodeColors = self.code_colors(page, kept.node);
                if kept.code.as_ref() != Some(&colors) {
                    kept.code = Some(colors);
                    kept.is_owed = true;
                }
            }
            #[cfg_attr(not(feature = "markdown"), allow(unused_mut))]
            let mut code_background: Option<Color_Straight_Srgb_4xU8_RGBA> = None;
            #[cfg(feature = "markdown")]
            {
                if kept.is_markdown {
                    let formats: crate::markdown::MarkdownFormats = self.markdown_formats(page, kept.node, theme.as_ref());
                    code_background = formats.code.background;
                    if kept.formats.as_ref() != Some(&formats) {
                        kept.formats = Some(formats);
                        kept.is_owed = true;
                    }
                }
            }
            let looks: crate::document::BlockLooks = self.block_looks(page, theme.as_ref(), code_background);
            let at: usize = match page.documents.iter().position(|view| view.node == kept.node) {
                Some(at) => at,
                None => {
                    page.documents.push(crate::document::DocumentView::new(kept.node));
                    page.documents.len() - 1
                }
            };
            if !page.text_templates.is_empty() && page.documents[at].is_templates_owed() {
                let templates: Vec<crate::document::ViewTemplate> = crate::text_template::templates_of(page, kept.node);
                page.documents[at].set_templates(templates);
                #[cfg(feature = "markdown")]
                {
                    page.documents[at].bullet_names = crate::text_template::bullet_names(page, kept.node);
                }
            }
            let colors = kept.colors.as_ref().map(|colors| crate::document::color_bars::LineColors { colors: colors.clone(), behind: self.color_behind(page, kept.node) });
            let view: &mut crate::document::DocumentView = &mut page.documents[at];
            if view.set_looks(looks) | view.set_colors(colors) {
                self.resolve_changes.rewritten.push(kept.node);
            }
            // Blocks read on another thread (`set_read_text`) show as they
            // are, unless they were read in other formats than this
            // frame's: then the text is read again here.
            let is_code_read_as_now = |read: &crate::document::ReadBlocks| read.syntax == kept.syntax && read.code.as_ref() == kept.code.as_ref().filter(|_| kept.syntax != crate::syntax::Syntax::None);
            #[cfg(feature = "markdown")]
            let read: Option<crate::document::ReadBlocks> = kept.read.take().filter(|read| read.formats.as_ref() == kept.formats.as_ref().filter(|_| kept.is_markdown) && is_code_read_as_now(read));
            #[cfg(not(feature = "markdown"))]
            let read: Option<crate::document::ReadBlocks> = kept.read.take().filter(is_code_read_as_now);
            if let Some(read) = read {
                view.start_read_from(read.blocks, read.sources);
                view.end_read();
                kept.is_owed = false;
                self.resolve_changes.rewritten.push(kept.node);
            }
            // After those blocks: they are of the text before its first edit.
            if read_edits(kept, view, &mut page.rich_texts) {
                self.resolve_changes.rewritten.push(kept.node);
            }
            if !kept.is_owed {
                continue;
            }
            (kept.is_owed, kept.is_start) = (false, false);
            let source: &str = kept.text();
            let (blocks, sources): (&mut crate::blocks::Blocks, &mut crate::blocks::SourceMap) = view.start_read();
            let code: Option<&crate::syntax::CodeColors> = kept.code.as_ref().filter(|_| kept.syntax != crate::syntax::Syntax::None);
            #[cfg(feature = "markdown")]
            match (kept.formats.as_ref().filter(|_| kept.is_markdown), code) {
                (Some(formats), _) => crate::markdown::read_markdown_mapped(source, formats, blocks, sources),
                (None, Some(code)) => crate::document::read_code(source, kept.syntax, code, usize::MAX, blocks, sources),
                (None, None) => crate::document::read_plain(source, blocks, sources),
            }
            #[cfg(not(feature = "markdown"))]
            match code {
                Some(code) => crate::document::read_code(source, kept.syntax, code, usize::MAX, blocks, sources),
                None => crate::document::read_plain(source, blocks, sources),
            }
            view.end_read();
            self.resolve_changes.rewritten.push(kept.node);
        }
        self.document_sources = sources;
    }

    /// The text theme `node`'s rich text takes its parts' looks from: its
    /// own `text_theme=`, one a box above it picks for everything under it
    /// (`theme text_theme=…`), or the page's (`theme { text_theme = … }`),
    /// in the shown variant. `None` for gogo's looks.
    ///
    /// Needed each time a Label's or a Document's text is built: the
    /// variant picks among a page's text themes.
    fn text_theme_of<'a>(&self, page: &'a Page, node: NodeId) -> Option<&'a TextThemeDef> {
        // A page with no text theme walks no tree.
        if page.text_themes.is_empty() {
            return None;
        }
        match self.resolved.inherited(page, node, PropKey::TextTheme)? {
            Value::VIdent(name) => page.text_themes.iter().find(|theme| theme.name == name),
            _ => None,
        }
    }

    /// The looks of a Document's blocks from `theme`, in the shown
    /// variant: gogo's for each word it does not write.
    /// `code_background`: the background of code's words, a block of
    /// code's plate when `theme` writes no `code_block background=`.
    fn block_looks(&self, page: &Page, theme: Option<&TextThemeDef>, code_background: Option<Color_Straight_Srgb_4xU8_RGBA>) -> crate::document::BlockLooks {
        let mut looks: crate::document::BlockLooks = crate::document::BlockLooks { code_plate: code_background, ..crate::document::BlockLooks::GOGO };
        let Some(theme) = theme else { return looks };
        looks.picture = self.picture_looks(page, Some(theme));
        for part in [TextPart::CodeBlock, TextPart::QuoteBar, TextPart::Rule, TextPart::List, TextPart::Table, TextPart::Text] {
            for &(key, value) in theme.words(page, part) {
                let value: Value = shown_for_key(page, self.variant, value, key);
                let color: Option<Color_Straight_Srgb_4xU8_RGBA> = match value {
                    Value::VColor(color) => Some(color),
                    _ => None,
                };
                match (part, key) {
                    (TextPart::CodeBlock, PropKey::Background) => looks.code_plate = color.or(looks.code_plate),
                    (TextPart::CodeBlock, PropKey::CornerRadius) => looks.code_corner = value.as_len().unwrap_or(looks.code_corner),
                    (TextPart::CodeBlock, PropKey::Padding) => looks.code_pad = value.as_len().unwrap_or(looks.code_pad),
                    (TextPart::CodeBlock, PropKey::FontSize) => looks.code_font_size = value.as_len(),
                    (TextPart::QuoteBar, PropKey::Color) => looks.quote_bar = color,
                    (TextPart::QuoteBar, PropKey::Width) => looks.quote_bar_width = value.as_len().unwrap_or(looks.quote_bar_width),
                    (TextPart::Rule, PropKey::Color) => looks.rule = color,
                    (TextPart::Rule, PropKey::Height) => looks.rule_height = value.as_len().unwrap_or(looks.rule_height),
                    (TextPart::List, PropKey::Indent) => looks.list_indent = value.as_len(),
                    (TextPart::List, PropKey::Bullet) => {
                        if let Value::VText { text, .. } = value {
                            looks.bullet = text;
                        }
                    }
                    (TextPart::Table, PropKey::BorderColor) => looks.table.border = color,
                    (TextPart::Table, PropKey::HeaderBackground) => looks.table.header_background = color,
                    (TextPart::Table, PropKey::Padding) => looks.table.padding = value.as_len(),
                    (TextPart::Text, PropKey::Spacing) => looks.spacing = value.as_len(),
                    _ => {}
                }
            }
        }
        looks
    }

    /// How a text in `theme` shows its pictures: its `picture` line's
    /// words, in the shown variant, else gogo's.
    fn picture_looks(&self, page: &Page, theme: Option<&TextThemeDef>) -> crate::blocks::PictureLooks {
        let mut looks: crate::blocks::PictureLooks = crate::blocks::PictureLooks::GOGO;
        let Some(theme) = theme else { return looks };
        for &(key, value) in theme.words(page, TextPart::Picture) {
            let value: Value = shown_for_key(page, self.variant, value, key);
            match key {
                PropKey::MaxWidth => looks.max_width = value.as_len(),
                PropKey::MaxHeight => looks.max_height = value.as_len(),
                PropKey::CornerRadius => looks.corner = value.as_len().unwrap_or(Epx::ZERO),
                PropKey::Halign => {
                    looks.halign = match value.word(page, key) {
                        Some("center") => crate::draw::TextAlign::Center,
                        Some("right") => crate::draw::TextAlign::End,
                        _ => crate::draw::TextAlign::Start,
                    }
                }
                _ => {}
            }
        }
        looks
    }

    /// Notes that a picture a text was loading may have landed
    /// (`TextMeasure::pictures_serial` changed): each Label whose Markdown
    /// had one loading is read again, and each Document lays its blocks
    /// with pictures out again, its view kept still.
    ///
    /// Needed so a picture shows as soon as it lands, not at the next
    /// change of the text.
    #[cold]
    #[inline(never)]
    fn pictures_landed(&mut self, page: &mut Page) {
        #[cfg(feature = "markdown")]
        for kept in self.markdown_sources.iter_mut().filter(|kept| kept.is_loading) {
            kept.is_owed = true;
        }
        for view in page.documents.iter_mut() {
            view.pictures_landed();
        }
    }

    /// The letters before an item of a list with no number: `theme`'s
    /// `list bullet=`, in the shown variant, else gogo's.
    #[cfg(feature = "markdown")]
    fn bullet_of<'a>(&self, page: &'a Page, theme: Option<&TextThemeDef>) -> &'a str {
        let written: Option<Value> = theme.and_then(|theme| theme.words(page, TextPart::List).iter().find(|(key, _)| *key == PropKey::Bullet)).map(|&(key, value)| shown_for_key(page, self.variant, value, key));
        match written {
            Some(Value::VText { text, .. }) => page.str(text),
            _ => crate::document::BULLET,
        }
    }

    /// Lays out the blocks in view of each Document that shows
    /// (`DocumentView::lay_out`), at the width and the offset the layout
    /// gave it, and moves its offset by what keeps its view still.
    ///
    /// Needed in the frame road after the layout, which gives a Document
    /// its size and places its statics, and before the draw, which draws
    /// the blocks this lists.
    fn lay_out_documents(&mut self, page: &mut Page, text: &dyn TextMeasure, rects: &mut [RectEpx]) {
        let mut views: Vec<crate::document::DocumentView> = std::mem::take(&mut page.documents);
        let mut scratch: RichText = std::mem::take(&mut self.document_scratch);
        let mut found: Vec<(FormatId, RectEpx)> = std::mem::take(&mut self.tap_scratch);
        // Out of `self` while the views lay out: a view reads its text's
        // folder, and its selection is written.
        let mut sources: Vec<DocumentSource> = std::mem::take(&mut self.document_sources);
        let have_boxes_changed: bool = std::mem::take(&mut self.have_template_boxes_changed);
        for view in views.iter_mut() {
            if have_boxes_changed {
                view.forget_code_places();
            }
            let node: NodeId = view.node;
            let Some(&rect) = rects.get(node.index()) else { continue };
            let res: &Resolved = &self.resolved;
            if res.gone(&*page, node) || res.hidden(&*page, node) {
                continue;
            }
            let border: Epx = res.length(page, node, PropKey::BorderThickness).unwrap_or(Epx::ZERO);
            let pad: [Epx; 4] = res.placement_of(node).padding;
            let inner: RectEpx = RectEpx {
                x: rect.x + pad[0] + border,
                y: rect.y + pad[1] + border,
                w: rect.w - pad[0] - pad[2] - border * 2.0,
                h: (rect.h - pad[1] - pad[3] - border * 2.0).max(Epx::ZERO),
            };
            let is_folded: bool = view.is_folded(page, res);
            let inner: RectEpx = crate::layout::document_view(page, res, node, inner, !is_folded);
            let font_size: Epx = res.text_size(page, node);
            // The Document's `spacing=` is the room under its statics, as a
            // Column's is between its children; the room between blocks is
            // its text theme's.
            let spacing: Epx = res.length(page, node, PropKey::Spacing).unwrap_or(font_size * crate::document::SPACING_EM);
            let looks: crate::document::BlockLooks = view.looks;
            let zoom: f32 = res.zoom_of(node);
            // The statics' bottom, from the top of the content: the layout
            // placed them moved up by the offset the resolve took.
            let placed_at: Epx = res.scroll.get(node.index()).map_or(Epx::ZERO, |offset| offset.y);
            let mut statics_bottom: Option<Epx> = None;
            for child in res.children(page, node) {
                // Nor the hidden rows of its `template` lines.
                if page.nodes[child].kind == Kind::Run || res.gone(page, child) || view.templates().iter().any(|template| template.repeat == child) {
                    continue;
                }
                let bottom: Epx = rects[child].bottom() + placed_at - inner.y;
                statics_bottom = Some(statics_bottom.map_or(bottom, |was| was.max(bottom)));
            }
            let text_top: Epx = statics_bottom.map_or(Epx::ZERO, |bottom| bottom + spacing);
            let font: StrId = res.font(page, node).unwrap_or(NO_STR);
            let scroll: PointEpx = self.scroll_of(node);
            // Moved out while the view lays out, and back after: the view
            // reads it, and the selection below writes its source.
            let folder: Option<PathBuf> = sources.iter_mut().find(|kept| kept.node == node).and_then(|kept| kept.folder.take());
            if let Some(kept) = sources.iter_mut().find(|kept| kept.node == node) {
                view.reveal = kept.reveal.take();
                view.top_block = kept.top.take().map(|place| view.block_with(place));
                view.is_still = std::mem::take(&mut kept.is_still);
            }
            // The Checks of its tasks, by its text theme's template: Check
            // `i` for task `i`.
            let template: NodeId = self.task_template_of(page, node);
            let task_checks: &[NodeId] = self.text_placed.iter().find(|group| group.host == node && group.template == template).map_or(&[], |group| group.nodes.as_slice());
            // Each line's number left of the text, for plain text: a
            // Markdown text's blocks are no lines.
            let is_numbered: bool = res.bool(page, node, PropKey::LineNumbers).unwrap_or(false) && !view.blocks.is_empty() && view.blocks.kind(0) == crate::blocks::BlockKind::Line;
            let font_name: Option<&str> = (font != NO_STR).then(|| &*page.strings[font]);
            let gutter: Epx = if is_numbered { crate::document::line_number_room(view, view.blocks.len(), font_size, font_name, text) } else { Epx::ZERO };
            view.gutter = gutter;
            let inner: RectEpx = RectEpx { x: inner.x + gutter, w: (inner.w - gutter).max(Epx::ZERO), ..inner };
            let measure: crate::document::Measure = crate::document::Measure::of(page, res, node, &looks, if is_folded { inner.w } else { crate::document::UNFOLDED_WIDTH });
            let rows_width: Epx = measure.words_width(crate::blocks::BlockKind::Line, 0);
            // Out while the view lays out, as the folder is.
            let mut editing: Option<Box<Editing>> = sources.iter_mut().find(|kept| kept.node == node).and_then(|kept| kept.edit.take());
            let (mut caret, mut moves_by): (Option<crate::document::edit::CaretRow>, Epx) = (None, Epx::ZERO);
            if let Some(editing) = editing.as_deref_mut().filter(|editing| editing.is_reveal_owed) {
                let mut rows: DocumentRows<'_> = DocumentRows::new(text, font_name, font_size, rows_width, inner.h).zoomed(zoom);
                caret = Some(view.caret_row(&editing.text, &mut rows));
                moves_by = rows.rows_height(editing.text.text(), std::mem::take(&mut editing.rows_to_move));
                editing.is_reveal_owed = false;
            }
            let at: crate::document::ViewPlace<'_> = crate::document::ViewPlace {
                measure,
                font: font_name,
                caret,
                moves_by,
                bullet: if looks.bullet == NO_STR { crate::document::BULLET } else { &page.strings[looks.bullet] },
                folder: folder.as_deref(),
                view_width: inner.w,
                view_height: inner.h,
                room_above: (inner.y - rect.y).max(Epx::ZERO),
                room_below: (rect.bottom() - inner.bottom()).max(Epx::ZERO),
                keeps_at: self.zooms.held_at().filter(|at| rect.contains(*at)).map_or(PointEpx::ZERO, |at| PointEpx { x: (at.x - inner.x).max(Epx::ZERO), y: (at.y - inner.y).max(Epx::ZERO) }),
                scroll,
                scrolls_past_end: res.bool(page, node, PropKey::ScrollPastEnd).unwrap_or(false),
                text_top,
                task_checks,
                is_numbered,
            };
            let settled: crate::document::Settled = if view.templates().is_empty() { view.settle(&at, text, None, &mut scratch) } else { self.retained_layout.with_templates(page, res, text, |boxes| view.settle(&at, text, Some(boxes), &mut scratch)) };
            let laid: crate::document::LaidOut = view.show_settled(settled, &at, text, &mut page.rich_texts, &mut found);
            view.text_origin = PointEpx { x: inner.x - rect.x, y: inner.y - rect.y + text_top };
            // Each shown task's Check where its box is, as the Document's
            // blocks are drawn (`document::push_draws`): from its block's
            // top left, which a renderer rounds to a whole pixel.
            let origin: PointEpx = rect.origin() + view.text_place();
            for (&(check, place), block) in view.task_places.iter().zip(&view.task_blocks) {
                if let Some(at) = rects.get_mut(check.index()) {
                    *at = RectEpx { x: text.on_pixel(block.x + origin.x) + place.x, y: text.on_pixel(block.y + origin.y) + place.y, w: place.w, h: place.h };
                }
            }

            let mut is_changed: bool = laid.is_changed;
            // The selection: what presses asked since the last frame, in
            // the blocks shown now, then the marks of its words.
            if let Some(editing) = editing.as_deref_mut() {
                if let Some(kept) = sources.iter_mut().find(|kept| kept.node == node && !kept.asks.is_empty()) {
                    let mut rows: DocumentRows<'_> = DocumentRows::new(text, font_name, font_size, rows_width, inner.h).zoomed(zoom);
                    view.press_carets(&kept.asks, editing, &mut rows);
                    kept.asks.clear();
                }
                let are_carets_shown: bool = self.has(node, FOCUSED) && res.bool(page, node, PropKey::Editable).unwrap_or(false);
                if editing.is_stale || laid.is_changed || editing.are_carets_shown != are_carets_shown {
                    view.show_carets(editing, are_carets_shown, &at, &page.rich_texts, text);
                    is_changed = true;
                }
                let selected: (SourceByte, SourceByte) = editing.selected();
                if std::mem::replace(&mut editing.was_selected, selected) != selected && !self.document_events_owed.iter().any(|(owed, _)| *owed == node) && crate::input::event_action(page, node, "select").is_some() {
                    self.document_events_owed.push((node, crate::input::EventKind::Select));
                }
            } else if let Some(kept) = sources.iter_mut().find(|kept| kept.node == node)
                && (kept.selection.is_some() || !kept.asks.is_empty() || !view.marked_for.is_empty() || view.has_carets())
            {
                let was: Option<Selection> = kept.selection;
                if !kept.asks.is_empty() {
                    view.resolve(&kept.asks, &mut kept.selection, &at, &page.rich_texts, text);
                    kept.asks.clear();
                }
                let selected: Option<(usize, usize)> = kept.selection.map(|selection| selection.range()).map(|(start, end)| (view.sources.words_at(start), view.sources.words_at(end))).filter(|(from, to)| from < to);
                let are_carets_gone: bool = view.drop_carets();
                if was != kept.selection && !self.document_events_owed.iter().any(|(owed, _)| *owed == node) && crate::input::event_action(page, node, "select").is_some() {
                    self.document_events_owed.push((node, crate::input::EventKind::Select));
                }
                if selected.as_slice() != view.marked_for || laid.is_changed || was != kept.selection || are_carets_gone {
                    let has_handles: bool = kept.selection.is_some_and(|selection| selection.has_handles);
                    view.mark(selected.as_slice(), &[], has_handles, &at, &page.rich_texts, text);
                    is_changed = true;
                }
            }
            // The highlights: mapped to the blocks once each change, then
            // the rectangles of their words in the blocks shown.
            if let Some(kept) = sources.iter_mut().find(|kept| kept.node == node)
                && kept.are_highlights_owed
            {
                kept.are_highlights_owed = false;
                view.set_highlights(&kept.highlights);
            }
            if view.is_light_owed(laid.is_changed) {
                view.light(&at, &page.rich_texts, text);
                is_changed = true;
            }
            if let Some(kept) = sources.iter_mut().find(|kept| kept.node == node && kept.is_link_owed) {
                kept.is_link_owed = false;
                view.set_link(kept.link);
            }
            is_changed |= view.place_link(laid.is_changed, &at, &page.rich_texts, text);
            self.scroll[node].x = laid.scroll.x;
            if laid.scroll.y != scroll.y {
                self.scroll[node].y = laid.scroll.y;
                // One sum a Document: a drag or a glide that hears of the
                // moves late hears all of them, and the list stays short.
                match self.scroll_shifts.iter_mut().find(|(shifted, _)| *shifted == node) {
                    Some((_, shift)) => *shift += laid.scroll.y - scroll.y,
                    None => self.scroll_shifts.push((node, laid.scroll.y - scroll.y)),
                }
            }
            if is_changed {
                self.resolve_changes.rewritten.push(node);
            }
            if let Some(kept) = sources.iter_mut().find(|kept| kept.node == node) {
                kept.folder = folder;
                kept.edit = editing;
            }
            if self.text_placed.iter().any(|group| group.host == node) {
                self.show_text_placed(node, template, view.task_range);
            }
        }
        page.documents = views;
        self.document_sources = sources;
        self.document_scratch = scratch;
        self.tap_scratch = found;
    }

    /// Reads where the letters of each Input of many lines are
    /// (`FieldView::lay_out`), and notes the ones drawn another way than
    /// before. A page with no such Input pays a look at each of its Inputs.
    ///
    /// Needed in the frame road where `lay_out_documents` is: after the
    /// layout, which says how wide a field is, and before the draw.
    fn lay_out_fields(&mut self, page: &mut Page, text: &dyn TextMeasure, rects: &[RectEpx]) {
        if self.inputs_for != page.nodes.len() {
            self.inputs_for = page.nodes.len();
            self.inputs.clear();
            self.inputs.extend(page.node_ids().filter(|node| page.nodes[*node].kind == Kind::Input));
        }
        for &node in &self.inputs {
            let res: &Resolved = &self.resolved;
            let kept: Option<usize> = page.fields.iter().position(|view| view.node == node);
            if !crate::field::is_multiline(page, res, node) {
                if let Some(at) = kept {
                    page.fields.swap_remove(at);
                }
                continue;
            }
            let Some(&rect) = rects.get(node.index()) else { continue };
            if res.gone(page, node) || res.hidden(page, node) {
                continue;
            }
            // Out of the page while it lays out: it reads the page's words.
            let mut view: crate::field::FieldView = kept.map_or_else(|| crate::field::FieldView::new(node), |at| page.fields.swap_remove(at));
            if view.lay_out(page, res, rect, text) {
                self.resolve_changes.rewritten.push(node);
            }
            page.fields.push(view);
        }
    }

    /// Moves the words of the Input `node` up by `by`, as far as they go;
    /// down for a `by` below 0. Only an Input of many lines
    /// (`multiline=true`) with more words than it shows has anything to
    /// move.
    ///
    /// Needed by a host for a turn of the mouse's wheel: a field is no
    /// `Scroll`, and one that shows all its words leaves the wheel to the
    /// box around it.
    ///
    /// Returns whether the field has more words than it shows.
    pub fn scroll_input(&mut self, page: &mut Page, node: impl NodeName, by: Epx) -> bool {
        let node: NodeId = node.node();
        let Some(view) = page.fields.iter_mut().find(|view| view.node == node) else { return false };
        let is_the_fields: bool = view.scroll_by(by);
        self.dirty |= is_the_fields;
        is_the_fields
    }

    /// Reads the Markdown of each Label `set_markdown` wrote since the
    /// last frame, or of every one when the words changed (the theme
    /// variant, the language, a page value), into its rich text, and notes
    /// its Label as rewritten.
    ///
    /// Needed in the frame road, between the resolve and the layout: the
    /// parts' formats are the `Run`s' as this frame resolved them, and the
    /// layout measures the new letters in the same frame.
    #[cfg(feature = "markdown")]
    fn write_markdowns(&mut self, page: &mut Page, text: &dyn TextMeasure) {
        let has_new_words: bool = self.markdown_words != self.sentence_words;
        // A text theme code picked since the last read, or another
        // family, weight or italic of the Label: the text is read again
        // in it.
        if !page.text_themes.is_empty() {
            let mut sources: Vec<MarkdownSource> = std::mem::take(&mut self.markdown_sources);
            for kept in sources.iter_mut() {
                let theme: StrId = self.text_theme_of(page, kept.label).map_or(NO_STR, |theme| theme.name);
                kept.is_owed |= theme != kept.theme;
            }
            self.markdown_sources = sources;
        }
        if !has_new_words && !self.markdown_sources.iter().any(|kept| kept.is_owed) {
            return;
        }
        self.markdown_words = self.sentence_words;
        let mut sources: Vec<MarkdownSource> = std::mem::take(&mut self.markdown_sources);
        let mut blocks: crate::blocks::Blocks = std::mem::take(&mut self.markdown_blocks);
        let mut rich: RichText = std::mem::take(&mut self.markdown_rich);
        for kept in sources.iter_mut().filter(|kept| kept.is_owed || has_new_words) {
            kept.is_owed = false;
            let theme: Option<TextThemeDef> = self.text_theme_of(page, kept.label).copied();
            kept.theme = theme.map_or(NO_STR, |theme| theme.name);
            let formats: crate::markdown::MarkdownFormats = self.markdown_formats(page, kept.label, theme.as_ref());
            crate::markdown::read_markdown(&kept.source, &formats, &mut blocks);
            let looks: crate::blocks::PictureLooks = self.picture_looks(page, theme.as_ref());
            let folder: Option<&Path> = kept.folder.as_deref();
            let is_loading: std::cell::Cell<bool> = std::cell::Cell::new(false);
            let pictures = |address: &str| {
                let found: crate::layout::FoundPicture = text.find_picture(address, folder);
                is_loading.set(is_loading.get() | (found == crate::layout::FoundPicture::Loading));
                looks.picture_box(found)
            };
            blocks.write_rich_with(&mut rich, self.bullet_of(page, theme.as_ref()), &pictures);
            kept.is_loading = is_loading.get();
            self.set_rich_by_id(page, kept.label, rich.as_rich_str());
            self.attach_label_tasks(page, kept.label);
        }
        self.markdown_sources = sources;
        self.markdown_blocks = blocks;
        self.markdown_rich = rich;
        // This frame's resolve has taken its rewrites: the layout reads
        // these from the frame's list.
        self.resolve_changes.rewritten.append(&mut self.pending_rewrites);
    }

    /// Notes that `host`'s text changed: its tasks are scanned again
    /// before the next resolve (`prepare_task_checks`).
    #[cfg(feature = "markdown")]
    fn owe_tasks(&mut self, host: NodeId) {
        if !self.tasks_owed.contains(&host) {
            self.tasks_owed.push(host);
        }
    }

    /// Scans each text that changed for its tasks (`task_spots`), and
    /// makes and sets their Checks (`reserve_task_checks`).
    ///
    /// Needed before the resolve: a Check made after it would miss that
    /// resolve's tables, and its `when selected` look would show a frame
    /// late (docs/todo-richtext.md RT25).
    #[cfg(feature = "markdown")]
    fn prepare_task_checks(&mut self, page: &mut Page) {
        let mut owed: Vec<NodeId> = std::mem::take(&mut self.tasks_owed);
        for &host in &owed {
            let at: Option<usize> = self.task_spots.iter().position(|(of, _)| *of == host);
            let mut spots: Vec<crate::markdown::TaskSpot> = at.map(|at| std::mem::take(&mut self.task_spots[at].1)).unwrap_or_default();
            let source: Option<&str> = self.markdown_sources.iter().find(|kept| kept.label == host).map(|kept| kept.source.as_str()).or_else(|| self.document_sources.iter().find(|kept| kept.node == host && kept.is_markdown).map(|kept| kept.source.as_str()));
            match source {
                Some(text) => crate::markdown::task_spots(text, &mut spots),
                None => spots.clear(),
            }
            let cap: usize = if page.nodes[host].kind == Kind::Document { DOCUMENT_TASK_CHECKS } else { usize::MAX };
            self.reserve_task_checks(page, host, &spots, cap);
            match at {
                Some(at) => self.task_spots[at].1 = spots,
                None => self.task_spots.push((host, spots)),
            }
        }
        owed.clear();
        self.tasks_owed = owed;
    }

    /// Makes sure `host` has, for each template of the page, a Check for
    /// each of its first `cap` tasks, and sets Check `i` checked as task
    /// `i` is done.
    ///
    /// Needed for every template, not only the one the host's text theme
    /// picks now: a theme variant may pick another, and the Checks of a
    /// template are made and set before the resolve that first shows
    /// them. Past `cap`, a task shows the drawn box.
    #[cfg(feature = "markdown")]
    fn reserve_task_checks(&mut self, page: &mut Page, host: NodeId, spots: &[crate::markdown::TaskSpot], cap: usize) {
        let count: usize = spots.len().min(cap);
        // The page's first task: the hidden Checks join its nodes.
        if count != 0 && page.attach_task_tail() {
            self.grow(page);
        }
        for at in 0..page.task_templates.len() {
            let template: NodeId = page.task_templates[at];
            let group: usize = match self.text_placed.iter().position(|group| group.host == host && group.template == template) {
                Some(group) => group,
                None if count == 0 => continue,
                None => {
                    self.text_placed.push(TextPlaced { host, is_laid_out: page.nodes[host].kind == Kind::Label, template, nodes: Vec::new(), shown: (0, 0), blocks: Vec::new() });
                    self.text_placed.len() - 1
                }
            };
            while self.text_placed[group].nodes.len() < count {
                let check: NodeId = self.clone_task_check(page, template, host);
                self.text_placed[group].nodes.push(check);
            }
            for (place, spot) in spots.iter().take(count).enumerate() {
                let check: NodeId = self.text_placed[group].nodes[place];
                self.write_state(check, SELECTED, spot.mark == crate::rich::TaskMark::Done, false);
            }
            // Fewer tasks than before: the Checks past them hide.
            let (start, end): (u32, u32) = self.text_placed[group].shown;
            if end as usize > count {
                self.text_placed[group].shown = (start.min(count as u32), count as u32);
                self.is_text_placed_moved = true;
            }
        }
    }

    /// A Check cloned from `template` for a task of `host`'s text, under
    /// `host`; it takes a tap only when `host` hears `on:task_toggle=`.
    #[cfg(feature = "markdown")]
    fn clone_task_check(&mut self, page: &mut Page, template: NodeId, host: NodeId) -> NodeId {
        let check: NodeId = page.clone_subtree(template).root;
        page.nodes[check].parent = host; // declared on purpose: the host its text places it in, in no node's children
        self.grow(page);
        // A text whose host hears no tap on a task stays read-only: its
        // Checks take no tap, and the host's words take it.
        if crate::input::event_action(page, host, "task_toggle").is_none() {
            self.write_prop_by_id(check, PropKey::Interactive, Value::VBool(false));
        }
        check
    }

    /// The task a tap flipped, when `check` is a task's Check: its host
    /// and the event its `on:task_toggle=` hears.
    ///
    /// Returns `None` for any other Check.
    pub(crate) fn task_toggle(&self, check: NodeId, is_done: bool) -> Option<(NodeId, crate::rich::TaskToggle)> {
        #[cfg(feature = "markdown")]
        {
            let (host, index): (NodeId, usize) = self.text_placed.iter().find_map(|group| group.nodes.iter().position(|node| *node == check).map(|index| (group.host, index)))?;
            let at: u32 = self.task_spots.iter().find(|(of, _)| *of == host).and_then(|(_, spots)| spots.get(index)).map(|spot| spot.at)?;
            Some((host, crate::rich::TaskToggle { index: index as u32, is_done, at }))
        }
        #[cfg(not(feature = "markdown"))]
        {
            let _ = (check, is_done);
            None
        }
    }

    /// The Check that shows task `index` of `host`'s Markdown (`- [ ]`),
    /// from 0 among its text's tasks.
    ///
    /// Needed so a test taps a task, and code finds where one shows: a
    /// task's Check is no node of the file, with no name to find it by.
    ///
    /// Returns `None` when the task shows no Check now: no such task, a
    /// Document's task out of view or past its first 1,024.
    pub fn task_check(&self, host: impl NodeName, index: u32) -> Option<NodeId> {
        let host: NodeId = host.node();
        let group: &TextPlaced = self.text_placed.iter().find(|group| group.host == host && (group.shown.0..group.shown.1).contains(&index))?;
        group.nodes.get(index as usize).copied()
    }

    /// The template `host`'s tasks' Checks are cloned from: its text
    /// theme's, else gogo's.
    fn task_template_of(&self, page: &Page, host: NodeId) -> NodeId {
        self.text_theme_of(page, host).and_then(|theme| page.task_templates.get(theme.task_template as usize).copied()).or_else(|| page.task_templates.first().copied()).unwrap_or(NO_NODE)
    }

    /// Hands the task boxes of `label`'s rich text their Checks: the box
    /// of task `i` holds Check `i` of the group of the Label's template
    /// now, and only those show.
    ///
    /// Needed after the Markdown is written: the boxes are made then, and
    /// a theme variant may have picked another template since the Checks
    /// were made.
    fn attach_label_tasks(&mut self, page: &mut Page, label: NodeId) {
        if !self.text_placed.iter().any(|group| group.host == label) {
            return;
        }
        let template: NodeId = self.task_template_of(page, label);
        let owned: RichId = self.owned_rich.get(label.index()).copied().unwrap_or(NO_RICH);
        let mut shown: u32 = 0;
        if owned != NO_RICH
            && let Some(group) = self.text_placed.iter().find(|group| group.host == label && group.template == template)
        {
            for line_box in page.rich_texts[owned.index()].boxes_mut().iter_mut().filter(|line_box| line_box.task.is_some()) {
                let Some(&check) = group.nodes.get(shown as usize) else { break };
                line_box.node = check;
                shown += 1;
            }
        }
        self.show_text_placed(label, template, (0, shown));
    }

    /// Shows the Checks `shown.0..shown.1` of `host`'s group for
    /// `template` and hides its other groups', in this frame's placed
    /// tree too.
    fn show_text_placed(&mut self, host: NodeId, template: NodeId, shown: (u32, u32)) {
        let mut is_moved: bool = false;
        for group in self.text_placed.iter_mut().filter(|group| group.host == host && group.blocks.is_empty()) {
            let now: (u32, u32) = if group.template == template { shown } else { (0, 0) };
            if group.shown != now {
                group.shown = now;
                is_moved = true;
            }
        }
        if is_moved {
            self.relink_text_placed(host);
        }
    }

    /// Takes what `text_placed` says shows on `host` into this frame's placed
    /// tree.
    pub(crate) fn relink_text_placed(&mut self, host: NodeId) {
        self.resolved.tree.relink_text_placed(host, &self.text_placed);
        self.resolve_changes.has_rebuilt_tree = true;
    }

    /// The formats of Markdown on `node`, a Label or a Document: gogo's
    /// for its size and color, each word of its text theme's parts
    /// (`text_theme Reader { h1 bold=false }`) in place of gogo's.
    #[cfg(feature = "markdown")]
    fn markdown_formats(&mut self, page: &Page, node: NodeId, theme: Option<&TextThemeDef>) -> crate::markdown::MarkdownFormats {
        // As written: its texts are multiplied when they are laid out
        // (`RichStr::zoomed`), so a zoom writes none of them again.
        let font_size: Epx = self.resolved.font_size_as_written(page, node).unwrap_or(crate::layout::DEFAULT_FONT_SIZE);
        let color: Color_Straight_Srgb_4xU8_RGBA = self.resolved.font_color(page, node).unwrap_or(crate::draw::DEFAULT_TEXT_COLOR);
        let mut formats: crate::markdown::MarkdownFormats = crate::markdown::MarkdownFormats::new(font_size, color);
        if !page.text_templates.is_empty() {
            // Kept in the view: this runs each frame.
            formats.bullets = match page.documents.iter().find(|view| view.node == node && !view.is_templates_owed()) {
                Some(view) => view.bullet_names.clone(),
                None => crate::text_template::bullet_names(page, node),
            };
        }
        let Some(theme) = theme else { return formats };
        for (level, part) in TextPart::HEADINGS.into_iter().enumerate() {
            self.write_text_words(page, theme.words(page, part), &mut formats.headings[level]);
        }
        self.write_text_words(page, theme.words(page, TextPart::Code), &mut formats.code);
        self.write_text_words(page, theme.words(page, TextPart::Link), &mut formats.link);
        self.write_text_words(page, theme.words(page, TextPart::Quote), &mut formats.quote);
        for &(key, value) in theme.words(page, TextPart::Task) {
            if let (PropKey::Size, Value::VLen(side) | Value::VSize(Some(side), _)) = (key, shown_for_key(page, self.variant, value, key)) {
                formats.task = crate::blocks::TaskLook::of_side(side);
            }
        }
        formats
    }

    /// The format of a link's words in a Label's file text
    /// (`[words](https://…)`): underlined, each word of its text theme's
    /// `link` in place of gogo's, as Markdown's links are
    /// (`markdown::MarkdownFormats::link`).
    fn link_format(&mut self, page: &Page, theme: Option<&TextThemeDef>) -> TextFormat {
        let mut format: TextFormat = TextFormat { is_underlined: true, ..TextFormat::PLAIN };
        if let Some(theme) = theme {
            self.write_text_words(page, theme.words(page, TextPart::Link), &mut format);
        }
        format
    }

    /// Writes into `format` each text word of `words` (`font`,
    /// `font_size`, `font_color`, `background`, `bold`, `italic`,
    /// `underline`), in the shown variant, in place of the format's own.
    ///
    /// Needed by a style's format (`style_format`) and by a text theme's
    /// parts alike: both keep their words as written, `$tokens` and all.
    fn write_text_words(&mut self, page: &Page, words: &[(PropKey, Value)], format: &mut TextFormat) {
        // The words' own `font=` and `font_weight=`: a family among
        // them is one of its files, picked once every word is read.
        let (mut written_font, mut weight): (Option<StrId>, Option<FontWeight>) = (None, None);
        for &(key, value) in words {
            match (key, shown_for_key(page, self.variant, value, key)) {
                (PropKey::Font, Value::VText { text, .. } | Value::VIdent(text)) => {
                    written_font = Some(text);
                    format.font = Some(self.run_font(page, text));
                }
                (PropKey::FontSize, value) => format.font_size = value.as_len().or(format.font_size),
                (PropKey::FontColor, Value::VColor(color)) => format.color = Some(color),
                (PropKey::Background, Value::VColor(color)) => format.background = Some(color),
                (PropKey::FontWeight, Value::VNum(number)) => {
                    weight = FontWeight::from_number(number);
                    format.is_bold = weight.is_some_and(FontWeight::is_heavy);
                }
                (PropKey::Italic, Value::VBool(is_on)) => format.is_italic = is_on,
                (PropKey::Underline, Value::VBool(is_on)) => format.is_underlined = is_on,
                _ => {}
            }
        }
        if let Some(family) = written_font.filter(|font| page.is_font_family(*font)) {
            let (file, is_bold, is_italic): (Option<StrId>, bool, bool) = page.font_look(Some(family), weight, format.is_italic);
            format.font = file.map(|file| self.run_font(page, file));
            (format.is_bold, format.is_italic) = (is_bold, is_italic);
        }
    }

    /// What `set_rich` does, by the id of the node.
    fn set_rich_by_id(&mut self, page: &mut Page, node: NodeId, rich: RichStr<'_>) {
        assert!(page.nodes[node].kind == Kind::Label, "`set_rich` shows a rich text on a Label, and node {node:?} is a {:?}", page.nodes[node].kind);
        if !rich.boxes().is_empty() {
            Self::check_code_boxes(page, node, rich);
        }
        let owned: RichId = self.owned_rich.get(node.index()).copied().unwrap_or(NO_RICH);
        let id: RichId = if owned != NO_RICH {
            if crate::rich::is_written_as(page.rich(owned), rich) && self.writes.iter().rev().find(|(n, p)| *n == node && p.key == PropKey::Text).is_some_and(|(_, p)| p.value == Value::VRich(owned)) {
                return;
            }
            page.rich_texts[owned].copy_from(rich);
            self.dirty = true;
            // The look keeps the same id: the retained layout learns of
            // the new letters from this list alone.
            self.pending_rewrites.push(node);
            owned
        } else {
            page.rich_texts.push(RichText::from(rich));
            let id: RichId = RichId::from_index(page.rich_texts.len() - 1);
            if self.owned_rich.len() <= node.index() {
                self.owned_rich.resize(node.index() + 1, NO_RICH);
            }
            self.owned_rich[node] = id;
            id
        };
        self.read_styles(page, id);
        self.set_prop_raw(node, PropKey::Text, Value::VRich(id));
        self.rich_writes += 1;
        self.list_link_label(node, rich);
    }

    /// Lists `label` in `link_labels` when `rich` holds a link code wrote
    /// or a task's words, and takes it off when it holds none.
    ///
    /// WARNING: stops the program for a rich text that presses a `Run`
    /// (`Tap::Run`): a `Run`'s words are its sentence's alone.
    fn list_link_label(&mut self, label: NodeId, rich: RichStr<'_>) {
        let mut has_links: bool = false;
        for format in rich.formats() {
            match format.tap {
                Some(Tap::Link(_) | Tap::Task(_)) => has_links = true,
                Some(Tap::Run(run)) => panic!("a rich text code writes presses links (`RichText::push_link`), not a `Run` ({run:?}): a `Run`'s words are its sentence's"),
                None => {}
            }
        }
        let at: Option<usize> = self.link_labels.iter().position(|kept| *kept == label);
        match (has_links, at) {
            (true, None) => self.link_labels.push(label),
            (false, Some(at)) => {
                self.link_labels.swap_remove(at);
            }
            _ => {}
        }
    }

    /// Stops the program for a box of `rich` that the Label `label` cannot
    /// show: one that holds no child of `label`, holds a `Run`, or holds a
    /// child another box holds. A picture's box holds no node.
    ///
    /// Needed at the write, where the mistake is: a node from elsewhere
    /// on the page would be placed in two places, and a child in two
    /// boxes in one of them.
    #[cold]
    #[inline(never)]
    fn check_code_boxes(page: &Page, label: NodeId, rich: RichStr<'_>) {
        for (index, line_box) in rich.boxes().iter().enumerate().filter(|(_, line_box)| line_box.is_node()) {
            let node: NodeId = line_box.node;
            assert!(node.index() < page.nodes.len() && page.declared_parent(node) == label && page.nodes[node].kind != Kind::Run, "a box in a rich text holds a child of its Label that is no `Run`, and node {node:?} is not one of Label {label:?}");
            assert!(!rich.boxes()[..index].iter().any(|before| before.node == node), "a rich text places node {node:?} in two boxes: give each place a child of its own");
        }
    }

    /// Fills each format of the rich text `id` that names a style with the
    /// words the style gives in the shown theme variant
    /// (`TextFormat::of_style`).
    ///
    /// Needed so the page's copy holds words a renderer reads: a renderer
    /// knows no style.
    ///
    /// Returns whether any format names a style.
    fn read_styles(&mut self, page: &mut Page, id: RichId) -> bool {
        let mut has_style: bool = false;
        for index in 0..page.rich_texts[id].as_rich_str().formats().len() {
            let format: &TextFormat = &page.rich_texts[id].as_rich_str().formats()[index];
            let Some(style) = format.style else { continue };
            let tap: Option<Tap> = format.tap;
            let mut read: TextFormat = self.style_format_by_name(page, style);
            read.style = Some(style);
            read.tap = tap;
            page.rich_texts[id].formats_mut()[index] = read;
            has_style = true;
        }
        has_style
    }

    /// Reads the styles of every rich text code wrote again, in the theme
    /// variant now shown, and marks the Labels whose text had one to be
    /// laid out again.
    ///
    /// Needed so a theme change recolors code's text as it recolors a
    /// sentence's `Run`s (`TextFormat::of_style`).
    #[cold]
    #[inline(never)]
    fn read_styles_again(&mut self, page: &mut Page) {
        (self.styled_variant, self.styled_accent) = (self.variant, page.accent);
        for node in 0..self.owned_rich.len() {
            let id: RichId = self.owned_rich[node];
            if id != NO_RICH && self.read_styles(page, id) {
                self.dirty = true;
                self.rich_writes += 1;
                self.pending_rewrites.push(NodeId::new(node as u32));
            }
        }
    }

    /// Adds `text` to the last run of the rich text `node` shows, in that
    /// run's format (`RichText::append`); to a Label with no rich text of
    /// its own, starts one in the label's own format.
    ///
    /// Needed for a reply that arrives word by word: code hands over the
    /// new words alone, and the page copies no letter it has.
    ///
    /// WARNING: stops the program for a node that is not a Label.
    #[inline]
    pub fn append_rich(&mut self, page: &mut Page, node: impl NodeName, text: &str) {
        let node: NodeId = node.node();
        if !self.markdown_sources.is_empty() {
            self.forget_markdown(node);
        }
        self.append_rich_by_id(page, node, text)
    }

    /// What `append_rich` does, by the id of the node.
    fn append_rich_by_id(&mut self, page: &mut Page, node: NodeId, text: &str) {
        let owned: RichId = self.owned_rich.get(node.index()).copied().unwrap_or(NO_RICH);
        if owned == NO_RICH {
            let mut started: RichText = RichText::new();
            started.append(text);
            return self.set_rich_by_id(page, node, started.as_rich_str());
        }
        if !text.is_empty() {
            page.rich_texts[owned].append(text);
            self.dirty = true;
            self.rich_writes += 1;
            self.pending_rewrites.push(node);
        }
        self.set_prop_raw(node, PropKey::Text, Value::VRich(owned));
    }

    /// The rich text `node` shows: code's last `set_rich`, unless a
    /// `set_text` or `set_key` came after it; with no write, the sentence
    /// its file writes (`text=rich"…"`), as the last frame built it.
    pub fn rich_of<'a>(&self, page: &'a Page, node: impl NodeName) -> Option<RichStr<'a>> {
        let node: NodeId = node.node();
        let written: Option<Value> = self.writes.iter().rev().find(|(n, p)| *n == node && p.key == PropKey::Text).map(|(_, p)| p.value);
        match written.or_else(|| page.prop(node, PropKey::Text))? {
            Value::VRich(rich) => Some(page.rich(rich)),
            _ => None,
        }
    }

    /// Shows the translation key `key` on `node` — the string follows the
    /// locale (`set_locale`). Takes only a build-emitted `Key`, so a key no
    /// page declares is a rustc error. `set_text` is the other write: a
    /// literal shown as given, never translated.
    #[inline]
    pub fn set_key<K: KeyName>(&mut self, node: impl NodeName, key: K) {
        self.set_key_by_id(node.node(), key)
    }

    /// What `set_key` does, by the id of the node.
    fn set_key_by_id<K: KeyName>(&mut self, node: NodeId, key: K) {
        if !self.markdown_sources.is_empty() {
            self.forget_markdown(node);
        }
        self.set_prop_raw(node, PropKey::Text, Value::VText { text: NO_STR, key: key.id() });
    }

    /// Switches the language: every keyed text re-measures and redraws in
    /// the new strings (one relayout — the table is read at layout time,
    /// nothing per node is rewritten). `None` = literals as written.
    pub fn set_locale(&mut self, locale: Option<Arc<Locale>>) {
        self.locale = locale;
        // The widest row may be another one in this language.
        self.are_drop_downs_due = true;
        self.sentence_words += 1;
        self.dirty = true;
    }

    /// Code-side lookup for a dynamic string (a toast, a formatted
    /// message) — the shipped `GogoBridge.Translate(key, fallback)`: the
    /// active language's text for `key`, else `fallback` (the English the
    /// caller passes; an empty fallback falls back to the key itself, the
    /// shipped `gogo.translate` rule). No locale set = `fallback`. The
    /// key must be one this build knows (`KEYS` — pages' `/key`s plus the
    /// host's seeded code keys); an unknown key shows the fallback.
    pub fn translate<'a>(&'a self, key: &'a str, fallback: &'a str) -> &'a str {
        match &self.locale {
            Some(l) => l.translate(key, fallback),
            None if fallback.is_empty() => key,
            None => fallback,
        }
    }

    #[inline]
    pub fn set_visible(&mut self, page: &mut Page, node: impl NodeName, visible: bool) {
        self.set_visibility_by_id(page, node.node(), if visible { Visibility::Visible } else { Visibility::Gone })
    }

    /// Writes `node`'s `visibility=`: shown, its room kept with nothing
    /// drawn (`Visibility::SpaceOnly`), or gone. At once, with no
    /// `on:show` or `on:hide` anim (`show` plays those).
    ///
    /// Needed for the third word: `set_visible` says shown or gone.
    #[inline]
    pub fn set_visibility(&mut self, page: &mut Page, node: impl NodeName, visibility: Visibility) {
        self.set_visibility_by_id(page, node.node(), visibility)
    }

    /// What `set_visibility` does, by the id of the node.
    fn set_visibility_by_id(&mut self, page: &mut Page, node: NodeId, visibility: Visibility) {
        if visibility != Visibility::Visible {
            // A hidden node's standing anim values mean nothing: on the
            // next show the ladder shows. Its DESCENDANTS' too — a pooled
            // item hidden after its delete anim came back with the anim's
            // squashed child still held (a gradient mark's short rope).
            let seat: &[NodeId] = &self.last_seat;
            self.held.retain(|h| !placed_under_in(seat, page, h.0, node));
            self.held_props.retain(|h| !placed_under_in(seat, page, h.0, node));
        }
        self.set_prop_raw(node, PropKey::Visibility, PropKey::Visibility.word_value(visibility.word()).expect("a word of the closed set"));
    }

    /// Says whether program shows ads now. While it does not, every
    /// `AdBanner` box is gone: no room, nothing of it drawn.
    ///
    /// Needed because only the host knows: user bought the ad-free
    /// version, platform has no ad service, program was built without
    /// ads. A page run with no such host shows none.
    pub fn set_shows_ads(&mut self, shows_ads: bool) {
        if self.shows_ads != shows_ads {
            self.shows_ads = shows_ads;
            self.dirty = true;
        }
    }

    /// Says whether an ad is loaded in `ad_banner`'s box: its `ad_loaded`
    /// state, which a `when ad_loaded` line in the box's block reads.
    ///
    /// Needed so the file can hide what it shows in the box while no ad
    /// is there (a plate that says the app is free with ads).
    pub fn set_ad_loaded(&mut self, page: &Page, ad_banner: impl NodeName, is_loaded: bool) {
        let node: NodeId = ad_banner.node();
        debug_assert!(page.nodes[node].kind == Kind::AdBanner, "`set_ad_loaded` takes an AdBanner box");
        let _ = self.set_custom(page, node, AD_LOADED, is_loaded);
    }

    /// Says whether the window `window_button`'s page is in is as large as
    /// its screen: the button's `maximized` state, which a `when maximized`
    /// line in its block reads.
    ///
    /// Needed so the button that maximizes shows what a press does now: the
    /// sign of a window that goes back to its size. The program that shows
    /// the page calls it; gogo knows no window.
    pub fn set_window_maximized(&mut self, page: &Page, window_button: impl NodeName, is_maximized: bool) {
        let node: NodeId = window_button.node();
        debug_assert!(page.nodes[node].kind == Kind::WindowButton, "`set_window_maximized` takes a WindowButton");
        let _ = self.set_custom(page, node, MAXIMIZED, is_maximized);
    }

    /// Raises or clears one of a control's declared states (`state a, b`
    /// in its body) — the code seam the addon's control scripts use
    /// (gogo_control_root.declared_states / set_state). `when <name>`
    /// blocks in that control restyle on the flip; `transition` rules
    /// naming the state time it.
    ///
    /// An undeclared name is refused (`Err` naming the control), so a
    /// typo cannot silently do nothing.
    pub fn set_custom(&mut self, page: &Page, root: NodeId, state: &str, on: bool) -> Result<(), String> {
        let sid = page.intern_lookup(state);
        let name = page.str(page.nodes[root].name);
        if sid == NO_STR || !page.custom_states.iter().any(|(n, s)| *n == root && *s == sid) {
            return Err(format!("`{state}` is not a declared state of `{name}` — its `state` line names them"));
        }
        let has = self.customs.contains(&(root, sid));
        if has == on {
            return Ok(());
        }
        if on {
            self.customs.push((root, sid));
        } else {
            self.customs.retain(|e| *e != (root, sid));
        }
        self.changes.push(if on { (root, None, Some(State::Custom(sid))) } else { (root, Some(State::Custom(sid)), None) });
        self.dirty = true;
        Ok(())
    }

    /// Raises, on each List with a `template` a layout, the state of the
    /// layout the List has now, and lets the state of another layout go.
    ///
    /// Needed because each such row holds every template's body, and the
    /// bodies show by that state (`when` lines the build writes on their
    /// roots): the state must follow a `when` or a code write of the
    /// List's `layout` before the frame that shows it is resolved, or the
    /// rows would show the old body for a frame.
    ///
    /// Costs one length check on a page with no such List.
    pub(crate) fn follow_layouts(&mut self, page: &Page) {
        if self.layout_follow.is_empty() {
            return;
        }
        for at in 0..self.layout_follow.len() {
            let follow: LayoutFollow = self.layout_follow[at];
            let now: Option<crate::prop::Layout> = self.layout_now(page, follow.list);
            for (place, state) in follow.states.iter().enumerate() {
                if *state == NO_STR {
                    continue;
                }
                let on: bool = now.is_some_and(|layout| layout as usize == place);
                let entry: (NodeId, StrId) = (follow.list, *state);
                if self.customs.contains(&entry) == on {
                    continue;
                }
                if on {
                    self.customs.push(entry);
                } else {
                    self.customs.retain(|e| *e != entry);
                }
                self.changes.push(if on { (follow.list, None, Some(State::Custom(*state))) } else { (follow.list, Some(State::Custom(*state)), None) });
                self.dirty = true;
            }
        }
    }

    /// How `list` lays out its rows now: what code wrote
    /// (`prop::LAYOUT`), else what the last of its `when`s that holds
    /// writes, else the kind its `layout` block writes.
    ///
    /// Needed before a resolve, where the look that would answer is not
    /// made yet.
    ///
    /// Returns `None` for a List with no `layout` block.
    fn layout_now(&self, page: &Page, list: NodeId) -> Option<crate::prop::Layout> {
        use crate::prop::{Layout, PropValue};
        let mut written: Option<Value> = self.writes.iter().rev().find(|(n, p)| *n == list && p.key == PropKey::Layout).map(|(_, p)| p.value);
        if written.is_none() {
            let node: &Node = &page.nodes[list];
            for w in &page.whens[node.whens.0 as usize..(node.whens.0 + node.whens.1) as usize] {
                if !self.state_active_by_id(page, if w.of == NO_NODE { list } else { w.of }, w.state) {
                    continue;
                }
                if let Some(p) = page.props[w.props.0 as usize..(w.props.0 + w.props.1) as usize].iter().find(|p| p.key == PropKey::Layout) {
                    written = Some(p.value);
                }
            }
        }
        if let Some(layout) = written.and_then(|value| Layout::from_value(value, page, PropKey::Layout)) {
            return Some(layout);
        }
        match page.nodes[crate::layout::rows_box(page, list)?].kind {
            Kind::Row => Some(Layout::Row),
            Kind::Column => Some(Layout::Column),
            Kind::Flow => Some(Layout::Flow),
            Kind::Tiles => Some(Layout::Tiles),
            _ => None,
        }
    }

    /// Reads a declared custom state back (`set_custom` is the write).
    pub fn custom(&self, page: &Page, root: NodeId, state: &str) -> bool {
        let sid = page.intern_lookup(state);
        sid != NO_STR && self.customs.contains(&(root, sid))
    }

    /// Writes a control's value from code, and everything that shows it
    /// at once.
    ///
    /// Needed when the code reads the page back in the same frame (a
    /// test, a layout it measures): the value lands (reads and `when`
    /// conditions see it), and every property written `$value` in the
    /// control's body is written now, not at the next `tick`.
    ///
    /// The automatic slots' fractions follow on the next
    /// `resolve_animated`, gliding by the control's default feel.
    ///
    /// Of a switch (a widget with `behavior toggle`) `selected` follows, as
    /// after a tap.
    pub fn set_value(&mut self, page: &mut Page, root: NodeId, v: f32) {
        self.set_prop(root, prop::VALUE, v);
        if let Some(switch) = page.switch(root).filter(|switch| switch.selected) {
            self.set_state(root, SELECTED, v >= (switch.min + switch.max) / 2.0);
        }
        self.follow_value(page, root, v);
        // Followed here, so the `tick` owes this control nothing.
        self.value_follow.retain(|n| *n != root);
    }

    /// Writes every property that reads `root`'s `$value`
    /// (`Page::value_follows`): a `text=` gets the number as a label
    /// shows it, any other property gets the number.
    ///
    /// Used by `set_value` and by `tick` for the values written since
    /// the last one. Allocates nothing once each label has its own
    /// string: the rows are read by index and the text is built in
    /// `follow_text`.
    fn follow_value(&mut self, page: &mut Page, root: NodeId, v: f32) {
        let mut text: String = std::mem::take(&mut self.follow_text);
        self.follow_value_with(page, root, v, &mut text);
        self.follow_text = text;
    }

    /// `follow_value` with the text buffer passed in, so a control that
    /// follows another control's value (`Inner value=$value` in a control
    /// body) passes the write on to its own readers with the same buffer.
    fn follow_value_with(&mut self, page: &mut Page, root: NodeId, v: f32, text: &mut String) {
        for i in 0..page.value_follows.len() {
            let f: ValueFollow = page.value_follows[i];
            // A row naming its own control would pass the write on forever.
            if f.root != root || f.node == root {
                continue;
            }
            let shown: f32 = crate::page::snap_to_step(v, f.step);
            match f.key {
                PropKey::Text => {
                    crate::page::value_text_into(v, f.step, text);
                    self.set_text(page, f.node, text);
                }
                PropKey::Value => {
                    self.set_prop_raw(f.node, f.key, Value::VNum(shown));
                    self.follow_value_with(page, f.node, shown, text);
                    // Followed here, so the `tick` owes that control nothing.
                    self.value_follow.retain(|n| *n != f.node);
                }
                // A control's number followed into a length property
                // (`width`) is that many epx.
                _ => self.set_prop_raw(f.node, f.key, Value::VNum(shown).for_key(f.key)),
            }
        }
    }

    /// Turns a Check, a Toggle, a Radio or a switch (a widget with
    /// `behavior toggle`) on or off, as a tap would leave it. Raises no
    /// event.
    ///
    /// Needed because a switch shows its value and the others their state:
    /// code asks for "on" alone.
    pub fn set_checked(&mut self, page: &mut Page, control: NodeId, is_checked: bool) {
        match page.switch(control).copied() {
            Some(switch) => self.set_value(page, control, if is_checked { switch.max } else { switch.min }),
            None => self.set_state(control, SELECTED, is_checked),
        }
    }

    /// `set_value` for a caller holding only `&Page` — the touch and
    /// wheel paths: the value lands now (reads, `when` conditions and
    /// the automatic slots see it), and the properties written `$value`
    /// in the control's body follow at the next `tick`.
    pub fn set_value_deferred(&mut self, root: NodeId, v: f32) {
        self.set_prop(root, prop::VALUE, v);
    }

    #[inline]
    pub fn set_state(&mut self, node: impl NodeName, bit: u16, on: bool) {
        self.set_state_by_id(node.node(), bit, on)
    }

    /// Picks `pick` in `choice`, a `choice` or a `DropDown`: its Radio turns
    /// on, the choice's other radios off. Reports nothing: a pick code writes is no tap.
    ///
    /// Needed so code writes a pick by the choice's own enum
    /// (`rt.pick(self.names.mode, PaintModeRowMode::Rainbow)`), never by
    /// a Radio's node.
    ///
    /// Touches the choice's own radios only: in a repeat's row, that
    /// row's.
    pub fn pick<C: PickOne>(&mut self, choice: C, pick: C::Pick) {
        let picked: NodeId = choice.radio(pick);
        for radio in choice.radios() {
            if *radio != picked {
                self.write_state(*radio, SELECTED, false, false);
            }
        }
        self.write_state(picked, SELECTED, true, false);
    }

    /// What `set_state` does, by the id of the node.
    fn set_state_by_id(&mut self, node: NodeId, bit: u16, on: bool) {
        self.write_state(node, bit, on, true);
        // A `press_tilt` box leans for as long as it is held.
        if bit & HELD != 0 && !on && !self.tilts.is_empty() {
            self.let_go_press_tilt(node);
        }
    }

    /// Holds states `bits` on `node` (`HOVERED | HELD`, …): the node shows
    /// them, its `when` looks and its kind's own, and the mouse, a finger
    /// or a key cannot take them away. `0` lets them go: each is off until
    /// the mouse or a key sets it again.
    ///
    /// Needed by a tool that shows how a box looks pressed, hovered or off
    /// with no mouse on it.
    pub fn force_states(&mut self, node: impl NodeName, bits: u16) {
        let node: NodeId = node.node();
        let was: u16 = self.forced_states.iter().find(|(of, _)| *of == node).map_or(0, |(_, held)| *held);
        self.forced_states.retain(|(of, _)| *of != node);
        if bits != 0 {
            self.forced_states.push((node, bits));
        }
        for bit in [HELD, HOVERED, FOCUSED, FOCUS_WITHIN, SELECTED, DISABLED] {
            if bits & bit != 0 {
                self.write_state(node, bit, true, false);
            } else if was & bit != 0 {
                self.write_state(node, bit, false, false);
            }
        }
    }

    /// The states a tool holds on `node` (`force_states`).
    pub fn forced_states(&self, node: impl NodeName) -> u16 {
        let node: NodeId = node.node();
        self.forced_states.iter().find(|(of, _)| *of == node).map_or(0, |(_, held)| *held)
    }

    /// Writes state `bit` of `node`. `clears_group`: a Radio turned on
    /// turns off every other Radio of its choice (what `set_state` does);
    /// `pick` turns off the choice's radios itself.
    fn write_state(&mut self, node: NodeId, bit: u16, on: bool, clears_group: bool) {
        // A state a tool holds stays (`force_states`).
        if !on && self.forced_states.iter().any(|(of, held)| *of == node && held & bit != 0) {
            return;
        }
        let s = &mut self.states[node];
        let before = *s;
        if on {
            *s |= bit;
        } else {
            *s &= !bit;
        }
        if *s != before {
            self.dirty = true;
            if bit == SELECTED {
                self.note_radio(node);
                // GP37: a Radio picked from code behaves like a tap — the
                // old pick clears, silently (this pick's flip is the one
                // genuine transition, the shipped code-write-reports read).
                if on && clears_group {
                    let choice = self.radio_choice.get(node.index()).copied().unwrap_or(NO_CHOICE);
                    if choice != NO_CHOICE {
                        for i in 0..self.states.len() {
                            if NodeId::from_index(i) != node && self.radio_choice[i] == choice {
                                self.states[i] &= !SELECTED;
                            }
                        }
                    }
                }
                // GP37: a Toggle's value derives from the bool — a code
                // `selected=false` puts the value back to 0. Only a
                // wrong-side code-written value is rewritten, so a live
                // drag's fraction (already on the right side) keeps.
                if self.toggle.get(node.index()).copied().unwrap_or(false) {
                    let wrong_side = self.writes.iter().any(|(n, p)| *n == node && p.key == PropKey::Value && matches!(p.value, Value::VNum(v) if (v >= 0.5) != on));
                    if wrong_side {
                        self.set_prop(node, prop::VALUE, if on { 1.0 } else { 0.0 });
                    }
                }
            }
            let state = match bit {
                HELD => State::Held,
                HOVERED => State::Hovered,
                FOCUSED => State::Focused,
                FOCUS_WITHIN => State::FocusWithin,
                SELECTED => State::Selected,
                OPENED => State::Opened,
                FOLDED => State::Folded,
                LEAF => State::Leaf,
                MENU_OPENED => State::MenuOpened,
                _ => State::StateDisabled,
            };
            self.changes.push(if on { (node, None, Some(state)) } else { (node, Some(state), None) });
        }
    }

    #[inline]
    pub fn has(&self, node: impl NodeName, bit: u16) -> bool {
        self.has_by_id(node.node(), bit)
    }

    /// What `has` does, by the id of the node.
    fn has_by_id(&self, node: NodeId, bit: u16) -> bool {
        self.states[node] & bit != 0
    }

    /// Bumps `node`'s paint order among its siblings (the shipped
    /// Canvas.ZIndex): higher draws on top and takes the touch first, 0 =
    /// back to the file's order. Layout is untouched — only paint and hit.
    #[inline]
    pub fn set_raise(&mut self, node: impl NodeName, raise: i32) {
        self.set_raise_by_id(node.node(), raise)
    }

    /// What `set_raise` does, by the id of the node.
    fn set_raise_by_id(&mut self, node: NodeId, raise: i32) {
        let before = self.raised.iter().find(|(n, _)| *n == node).map(|(_, r)| *r).unwrap_or(0);
        if before == raise {
            return;
        }
        self.raised.retain(|(n, _)| *n != node);
        if raise != 0 {
            self.raised.push((node, raise));
        }
        self.dirty = true;
    }

    /// Can `node` take the keyboard focus: what the build decided for it
    /// (`Node::focusable`: its kind, with the file's `keyboard_target=off`
    /// counted), unless code wrote `keyboard_target=off` on it. Asked when
    /// Tab or an arrow moves the focus, when a tap gives it, and when a
    /// key goes to the focused node.
    ///
    /// Needed so code can take a control out of the Tab order without
    /// disabling it, which would also dim it and block touch.
    ///
    /// The file has the one word `off`, so a write can only switch a node
    /// off; `clear_prop` gives the file's answer back.
    #[inline]
    pub fn takes_keys(&self, page: &Page, node: impl NodeName) -> bool {
        self.takes_keys_by_id(page, node.node())
    }

    /// The link the keyboard is on, and the Label or the Document it is in,
    /// which has the focus (`Input::focused`). Tab goes from link to link,
    /// Enter presses the one it is on.
    pub fn focused_link(&self) -> Option<(NodeId, Tap)> {
        self.focused_link
    }

    /// What `takes_keys` does, by the id of the node.
    fn takes_keys_by_id(&self, page: &Page, node: NodeId) -> bool {
        page.nodes[node].focusable && !self.writes.iter().any(|(n, w)| *n == node && w.key == PropKey::KeyboardTarget && w.value.word(page, PropKey::KeyboardTarget) == Some("off"))
    }

    /// EFFECTIVE `disabled`: the node's own flag or any PLACED ancestor's
    /// — the WPF IsEnabled law; a child cannot re-enable under a disabled
    /// parent, and a button seated into a disabled panel is disabled
    /// (B25). The placed parents come from the last frame's seat table
    /// (`last_seat`).
    #[inline]
    pub fn disabled(&self, page: &Page, node: impl NodeName) -> bool {
        self.disabled_by_id(page, node.node())
    }

    /// What `disabled` does, by the id of the node.
    fn disabled_by_id(&self, page: &Page, node: NodeId) -> bool {
        let mut n = node;
        loop {
            if self.has(n, DISABLED) {
                return true;
            }
            let parent = self.placed_parent(page, n);
            if parent == NO_NODE {
                return false;
            }
            n = parent;
        }
    }

    /// The parent `n` is laid out and drawn under, from the last frame's
    /// seat table (`last_seat`) — for the walks that run without a
    /// `Resolved` in hand; everything that holds one asks
    /// `Resolved::placed_parent`.
    pub(crate) fn placed_parent(&self, page: &Page, n: NodeId) -> NodeId {
        placed_parent_in(&self.last_seat, page, n)
    }

    /// Writes a Scroll's offset from code — the one door for it (B31).
    /// Not for a Document that got a new text in the same frame: the range is
    /// still the old text's, and a short one holds it at the top
    /// (`set_place_at_top` goes there).
    ///
    /// Gotcha: a List with an offset far past its end (`1.0e9`) stops some
    /// epx short of its end or past it: its rows are placed there first, and
    /// so far up an `f32` counts in steps of 64. To show the last row:
    /// `scroll_to_key`.
    ///
    /// Marks the page dirty (a raw `scroll[n] = …` never did, so the
    /// strip drew stale) and asks the input tick to clamp the value to
    /// the content range once the node is idle. The clamp waits because
    /// the range needs a layout, and a pan or spring in flight on the
    /// node owns the offset until it settles (the rubber band stores an
    /// out-of-range offset on purpose).
    pub fn set_scroll(&mut self, node: NodeId, offset: PointEpx) {
        self.scroll[node] = offset;
        if !self.scroll_clamp_pending.contains(&node) {
            self.scroll_clamp_pending.push(node);
        }
        self.dirty = true;
    }

    /// Scrolls `scroll` the least that puts `item` fully inside its
    /// viewport, on each axis on its own: nothing when it already is; an
    /// item past the far edge lands on that edge, one before the near edge
    /// on that edge, each with `margin` epx of air past it so a neighbor
    /// peeks in (0 = flush). `rects` are the frame's drawn rects, which
    /// carry the current offset, so the write is the current offset plus
    /// the overshoot. Clamped at 0 here; the far end clamps on the next
    /// idle tick like every `set_scroll`. Returns whether it wrote.
    ///
    /// The one door for "show me this row" from code (a list opening on
    /// its selection, a strip following a pick) — each page spelled its own
    /// before, with its own edge rule (D116).
    #[inline]
    pub fn scroll_into_view(&mut self, scroll: NodeId, item: impl NodeName, rects: &[RectEpx], margin: Epx) -> bool {
        self.scroll_into_view_by_id(scroll, item.node(), rects, margin)
    }

    /// What `scroll_into_view` does, by the id of the node.
    fn scroll_into_view_by_id(&mut self, scroll: NodeId, item: NodeId, rects: &[RectEpx], margin: Epx) -> bool {
        let Some(view) = rects.get(scroll.index()).copied() else { return false };
        self.scroll_into_view_along(scroll, view, item, rects, margin, (true, true))
    }

    /// `scroll_into_view` along the ways `pans` names only: sideways,
    /// down. `v`: the part of `scroll` that its content shows in.
    ///
    /// Needed for a strip of tabs: a tab taller than its strip moved the
    /// strip down by what did not fit, on a box that pans sideways only,
    /// and nothing moved it back.
    fn scroll_into_view_along(&mut self, scroll: NodeId, v: RectEpx, item: NodeId, rects: &[RectEpx], margin: Epx, pans: (bool, bool)) -> bool {
        let Some(r) = rects.get(item.index()).copied() else { return false };
        if v.w <= Epx(0.0) || v.h <= Epx(0.0) || r.w <= Epx(0.0) || r.h <= Epx(0.0) {
            return false; // no box yet (hidden, not laid out)
        }
        let overshoot = |near: Epx, far: Epx, item_near: Epx, item_far: Epx| -> Epx {
            if item_near < near {
                item_near - near - margin
            } else if item_far > far {
                item_far - far + margin
            } else {
                Epx::ZERO
            }
        };
        let step: PointEpx = PointEpx { x: if pans.0 { overshoot(v.x, v.x + v.w, r.x, r.x + r.w) } else { Epx::ZERO }, y: if pans.1 { overshoot(v.y, v.y + v.h, r.y, r.y + r.h) } else { Epx::ZERO } };
        if step == PointEpx::ZERO {
            return false;
        }
        let now: PointEpx = self.scroll_of(scroll);
        let target: PointEpx = PointEpx { x: (now.x + step.x).max(Epx::ZERO), y: (now.y + step.y).max(Epx::ZERO) };
        if target == now {
            return false;
        }
        self.set_scroll(scroll, target);
        true
    }

    /// A Scroll's offset: how far its content moved left (`x`) and up
    /// (`y`).
    pub fn scroll_of(&self, node: NodeId) -> PointEpx {
        self.scroll.get(node.index()).copied().unwrap_or(PointEpx::ZERO)
    }

    /// Forgets the view state the ENGINE holds, for a page reuse (B31):
    /// every scroll offset back to 0 (through `set_scroll`, so the page
    /// dirties), keyboard focus, caret, selection and the edit bar. A
    /// page's own reset list is built from its fields and never sees
    /// these — a reused effect page showed the preset strip where the
    /// last effect left it. The focus OWNER sits on `Input`; the flag
    /// asks its next tick to drop it.
    pub fn reset_view_state(&mut self) {
        for i in 0..self.scroll.len() {
            if self.scroll[i] != PointEpx::ZERO {
                self.set_scroll(NodeId::from_index(i), PointEpx::ZERO);
            }
        }
        self.drop_keyboard_cursor();
    }

    /// Takes the keyboard's cursor off the page: its ring, its caret and
    /// what it has selected. The input machine, which holds the node it
    /// is on, forgets it at its next call (`focus_reset_pending`).
    fn drop_keyboard_cursor(&mut self) {
        for s in &mut self.states {
            *s &= !(FOCUSED | FOCUS_WITHIN);
        }
        self.focus_reset_pending = true;
        self.keyboard_node = None;
        self.caret = None;
        self.focused_link = None;
        self.selection = None;
        self.sel_handles = false;
        self.edit_bar = None;
        self.dirty = true;
    }

    /// Moves the view to an arrangement by its typed handle — the
    /// `enum Arrangement` a page's build emits (GPAR27): an unknown
    /// arrangement is a rustc error, never a silent no-op.
    pub fn go<A: ArrangementName>(&mut self, arrangement: A) {
        self.go_id(arrangement.id());
    }

    /// Is `arrangement` the pose in force? (`rt.arrangement_is(Arrangement::Wide)`.)
    pub fn arrangement_is<A: ArrangementName>(&self, arrangement: A) -> bool {
        self.arrangement == arrangement.id()
    }

    /// `go` by the arrangement's id — a pose saved earlier from
    /// `Runtime::arrangement`, or an index on a runtime-compiled page
    /// (tests, hot reload). An index the page never declared is refused
    /// and the pose KEEPS (the addon's printerr + early return, GPAR27).
    pub fn go_id(&mut self, arrangement: ArrangementId) {
        if arrangement != BASE && arrangement.index() >= self.arrangement_count {
            return;
        }
        if self.arrangement != arrangement {
            let from = self.arrangement;
            self.arrangement = arrangement;
            self.dirty = true;
            self.changes.push((NO_NODE, Some(State::Arrangement(from)), Some(State::Arrangement(arrangement))));
            // The awaitable for hosts sequencing work after a pose change.
            self.pending_settle = Some(arrangement);
            self.owe_settle(NO_NODE);
        }
    }

    /// Keeps the flip of `root`'s arrangement (`NO_NODE`: the page's) for
    /// `take_settled_arrangements`, when a line of the page hears one.
    fn owe_settle(&mut self, root: NodeId) {
        if self.hears_settled_arrangements && !self.settles_owed.contains(&root) {
            self.settles_owed.push(root);
        }
    }

    /// The flips of arrangements that have landed since the last call,
    /// each as the event its `on:arrangement_settled=` line hears: on the
    /// root of a widget's instance for that instance's arrangement, on
    /// the page's root for the page's.
    ///
    /// Needed because no finger and no key ends a flip: the tweens and
    /// glides of its `transition` do, so no input call can hand this
    /// event out. A host asks once a frame, after the frame's layout:
    /// code that waits for a flip then runs in the frame the flip lands,
    /// and what it writes is laid out again before the frame is drawn.
    /// `turbodot::Program` does that for its pages.
    ///
    /// A widget's flip has landed when no node of that instance still
    /// moves for it: no tween, no glide of a box, no anim its
    /// `transition` rule plays. The page's own flip has landed when
    /// nothing on the page moves. A flip with no motion (no `transition`
    /// rule, `go_in_instant`) lands in the frame it was asked. A flip to
    /// the arrangement already in force is no flip. An instance flipped
    /// again before it landed gives one event, for where it ended.
    ///
    /// Carries out the line's own action first (`go`, `toggle`, `play`),
    /// as an input call does.
    ///
    /// Returns no event, and allocates nothing, while no flip is owed or
    /// the page waits for its next layout.
    pub fn take_settled_arrangements(&mut self, page: &Page) -> crate::input::EventList {
        let mut events: crate::input::EventList = crate::input::EventList::new();
        if self.settles_owed.is_empty() || self.dirty || !self.changes.is_empty() || self.glide_start.is_some() || !self.glide_widget_rules.is_empty() {
            return events;
        }
        let mut at: usize = 0;
        while at < self.settles_owed.len() {
            let owed: NodeId = self.settles_owed[at];
            if self.is_flip_still_moving(page, owed) {
                at += 1;
                continue;
            }
            self.settles_owed.remove(at);
            let (node, arrangement): (NodeId, ArrangementId) = if owed == NO_NODE { (NodeId::new(0), self.arrangement) } else { (owed, self.arrangement_in_id(owed)) };
            // A root with no such line: only another instance hears.
            let Some(action) = crate::input::event_action(page, node, "arrangement_settled") else { continue };
            self.carry_out(page, node, action);
            events.push(crate::input::Event { node, kind: crate::input::EventKind::ArrangementSettled(arrangement), action: Some(action) });
        }
        events
    }

    /// Whether the flip owed for `root` (`NO_NODE`: the page's own) still
    /// moves something.
    fn is_flip_still_moving(&self, page: &Page, root: NodeId) -> bool {
        if root == NO_NODE {
            return self.animating();
        }
        self.tweens.iter().any(|t| page.is_under(t.node, root)) // declared on purpose: the instance's own nodes, as its widget's body wrote them
            || self.rect_tweens.iter().any(|t| page.is_under(t.0, root)) // declared on purpose: as above, a seat elsewhere changes nothing
            || self.state_anims.iter().any(|s| s.who == root && self.is_playing_id(s.anim))
    }

    /// Selects the active theme variant (the shipped
    /// `gogo.set_theme_variant`): `theme <variant> { … }` overrides win
    /// over the defaults — tokens, color-pair halves and kind entries all
    /// pick by it on the next resolve. `""` = defaults only; a variant no
    /// file defines simply keeps the defaults.
    pub fn set_theme_variant(&mut self, page: &Page, variant: &str) {
        let v = if variant.is_empty() { NO_STR } else { page.intern_lookup(variant) };
        if self.variant != v {
            self.variant = v;
            self.sentence_words += 1;
            self.dirty = true;
        }
    }

    /// Shows the page in the accent `color`: all that says `accent` in its file,
    /// gogo's own widgets and marks, and each `$value` that is `accent`. Over
    /// what the file says, under every theme variant. `None`: the file's own.
    ///
    /// Needed for an accent the person picks: from a list, a color picker or
    /// the OS. An app that has two or three of its own can write a `theme
    /// <name> { }` for each.
    ///
    /// Gotcha: a use with an alpha of its own (`alpha(accent, 0.3)`) keeps it. A
    /// gradient's stop with a place (`accent@0.5`) keeps the file's color, and so
    /// does an override made of a faded accent (`theme { danger = alpha(accent,
    /// 0.5) }`).
    ///
    /// Costs one whole resolve and draw, as another theme variant does. The same
    /// color written again changes nothing.
    pub fn set_accent(&mut self, page: &mut Page, color: impl Into<Option<Color_Straight_Srgb_4xU8_RGBA>>) {
        let color: Option<Color_Straight_Srgb_4xU8_RGBA> = color.into();
        if page.accent != color {
            page.accent = color;
            self.theme_writes += 1;
            self.sentence_words += 1;
            self.dirty = true;
        }
    }

    /// Writes the text of the page value `name` (`$name = "…"` at the top
    /// of a file): every sentence's `{$name}` and every `text=$name` shows
    /// `text` from the next frame.
    ///
    /// Needed for words the program knows only when it runs: a file's
    /// name, a person's name.
    ///
    /// A write costs one whole resolve and layout, as a new language
    /// does: a text that changes every frame is `set_text` or `set_rich`
    /// on its node. The same text written again changes nothing, and a
    /// text no longer than the longest written before allocates nothing.
    #[inline]
    pub fn set_theme_text<T: ThemeName>(&mut self, page: &mut Page, name: T, text: &str) {
        self.set_theme_text_by_id(page, name.id(), text)
    }

    /// What `set_theme_text` does, by the name's id.
    fn set_theme_text_by_id(&mut self, page: &mut Page, name: StrId, text: &str) {
        assert!(page.theme.iter().any(|entry| entry.name == name), "`set_theme_text` writes a page value the page has (`${} = \"…\"`)", page.str(name));
        // A row's words may be this value.
        self.are_drop_downs_due = true;
        match self.theme_texts.iter().find(|(written, _)| *written == name) {
            Some(&(_, slot)) => {
                if page.strings[slot] == text {
                    return;
                }
                // The slot is the value's own, pushed on its first write
                // below, so `to_mut` copies nothing here.
                let own: &mut String = page.strings[slot].to_mut();
                own.clear();
                own.push_str(text);
            }
            None => {
                if page.strings.is_empty() {
                    page.strings.push(std::borrow::Cow::Borrowed(""));
                }
                page.strings.push(std::borrow::Cow::Owned(text.to_string()));
                let slot: StrId = StrId::from_index(page.strings.len() - 1);
                self.theme_texts.push((name, slot));
                for entry in page.theme.iter_mut().filter(|entry| entry.name == name) {
                    entry.value = Value::VText { text: slot, key: NO_KEY };
                }
            }
        }
        self.theme_writes += 1;
        self.sentence_words += 1;
        self.dirty = true;
    }

    /// Builds each sentence of `page` (`Page::sentences`) whose words or
    /// formats changed since it was last built: into its rich text, in the
    /// shown language, each `Run`'s format as the last resolve left it. A
    /// built sentence's Label is noted as rewritten, so the layout
    /// measures it again.
    ///
    /// Needed in the frame road, between the resolve and the layout:
    /// the words follow the language, the theme and the page's values,
    /// and the formats follow their `Run`s' `when`s, so a frame never draws
    /// a sentence of the frame before.
    ///
    /// A translation that does not stand for its English sentence
    /// (`crate::sentence::check_translation`) shows the English one.
    ///
    /// Allocates nothing once each sentence has been built at its
    /// longest, but for the check of a new language's translations.
    // `text` finds the pictures of a Markdown text: with no `markdown`
    // feature a sentence has none.
    #[cfg_attr(not(feature = "markdown"), allow(unused_variables))]
    fn build_sentences(&mut self, page: &mut Page, text: &dyn TextMeasure) {
        if page.sentences.is_empty() {
            return;
        }
        if self.sentences_built.len() != page.sentences.len() {
            self.sentences_built.clear();
            self.sentences_built.resize(page.sentences.len(), SentenceBuilt::NEVER);
        }
        let serial: u64 = self.resolve_changes.serial;
        // No resolve since the last check, and no new words: nothing of
        // any sentence can have changed.
        if serial == self.sentences_checked && self.sentences_built.iter().all(|built| built.words == self.sentence_words) {
            return;
        }
        self.sentences_checked = serial;
        for index in 0..page.sentences.len() {
            let sentence: Sentence = page.sentences[index];
            let theme: Option<TextThemeDef> = self.text_theme_of(page, sentence.label).copied();
            let formats: u64 = self.fill_run_formats(page, &sentence, theme.map_or(NO_STR, |theme| theme.name));
            #[cfg(feature = "markdown")]
            let looks: crate::blocks::PictureLooks = self.picture_looks(page, theme.as_ref());
            // Another picture look builds a text with pictures again.
            #[cfg(feature = "markdown")]
            let formats: u64 = if sentence.is_markdown { formats ^ looks_key(&looks) } else { formats };
            let built: SentenceBuilt = self.sentences_built[index];
            let has_new_words: bool = built.words != self.sentence_words;
            if !has_new_words && built.formats == formats {
                continue;
            }
            let link: TextFormat = self.link_format(page, theme.as_ref());
            #[cfg(feature = "markdown")]
            let parts: Option<crate::markdown::MarkdownFormats> = sentence.is_markdown.then(|| self.markdown_formats(page, sentence.label, theme.as_ref()));
            #[cfg(feature = "markdown")]
            let mut blocks: crate::blocks::Blocks = std::mem::take(&mut self.markdown_blocks);
            let mut rich: RichText = std::mem::take(&mut page.rich_texts[sentence.rich.index()]);
            let is_translated: bool = {
                let page: &Page = page;
                let english: &str = page.str(sentence.english);
                let translation: Option<&str> = if sentence.key == NO_KEY { None } else { self.locale.as_deref().and_then(|locale| locale.text(sentence.key)) };
                let is_translated: bool = match translation {
                    Some(translated) if has_new_words => crate::sentence::check_translation(english, translated).is_ok(),
                    Some(_) => built.is_translated,
                    None => false,
                };
                let run_formats: &[(StrId, TextFormat)] = &self.run_formats;
                let run_format = |name: &str| run_formats.iter().find(|(run, _)| page.str(*run) == name).map_or(TextFormat::PLAIN, |(_, format)| format.clone());
                let value = |name: &str| self.sentence_value(page, &sentence, name);
                // A box in the line: the Label's child of that name that
                // is no `Run` (the build checked there is one).
                let child = |name: &str, place: usize| page.children(sentence.label).find(|child| page.nodes[*child].kind != Kind::Run && crate::sentence::is_box_place(page.str(page.nodes[*child].name), name, place));
                let shown: &str = if is_translated { translation.unwrap_or(english) } else { english };
                #[cfg(feature = "markdown")]
                let bullet: &str = self.bullet_of(page, theme.as_ref());
                // A text with more of Markdown than a sentence goes
                // through Markdown's reader, with the file's names.
                #[cfg_attr(not(feature = "markdown"), allow(unused_mut))]
                let mut build = |rich: &mut RichText, words: &str| -> Result<(), crate::sentence::SentenceError> {
                    #[cfg(feature = "markdown")]
                    if let Some(parts) = &parts {
                        let mut names: SentenceNames<'_> = SentenceNames { runtime: self, page, sentence: &sentence };
                        let read: Result<(), crate::sentence::SentenceError> = crate::markdown::read_markdown_in_file(words, parts, &mut names, &mut blocks);
                        // A file's text shows the build's pictures alone.
                        blocks.write_rich_with(rich, bullet, &|address: &str| looks.picture_box(text.find_picture(address, None)));
                        return read;
                    }
                    crate::sentence::build_sentence(rich, words, run_format, value, child, &link)
                };
                let read: Result<(), crate::sentence::SentenceError> = build(&mut rich, shown);
                // The build checked the English sentence: only a
                // translation can fail to read here, and it shows the
                // English one.
                if read.is_err() && is_translated {
                    let _ = build(&mut rich, english);
                    false
                } else {
                    is_translated
                }
            };
            #[cfg(feature = "markdown")]
            {
                self.markdown_blocks = blocks;
            }
            page.rich_texts[sentence.rich.index()] = rich;
            self.sentences_built[index] = SentenceBuilt { words: self.sentence_words, formats, is_translated };
            self.resolve_changes.rewritten.push(sentence.label);
        }
    }

    /// Fills `run_formats` with the format of each `Run` `sentence` names, as
    /// the last resolve left it.
    ///
    /// Returns a key of those formats and of the text theme `theme` the
    /// sentence's Label takes: two equal keys, the same formats.
    fn fill_run_formats(&mut self, page: &Page, sentence: &Sentence, theme: StrId) -> u64 {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        theme.hash(&mut hasher);
        let label: Option<TextFamily> = self.text_family(page, sentence.label);
        self.run_formats.clear();
        let (first, count): (u32, u32) = sentence.runs;
        for &(name, run) in &page.sentence_runs[first as usize..(first + count) as usize] {
            let font: Option<StrId> = match self.resolved.prop(page, run, PropKey::Font) {
                Some(Value::VText { text, .. } | Value::VIdent(text)) => Some(text),
                _ => None,
            };
            let font_size: Option<Epx> = self.resolved.prop_as_written(page, run, PropKey::FontSize).and_then(|value| value.as_len());
            let is_on = |key: PropKey| self.resolved.prop(page, run, key) == Some(Value::VBool(true));
            let color_of = |key: PropKey| match self.resolved.prop(page, run, key) {
                Some(Value::VColor(color)) => Some(color),
                _ => None,
            };
            let weight: Option<FontWeight> = match self.resolved.prop(page, run, PropKey::FontWeight) {
                Some(Value::VNum(number)) => FontWeight::from_number(number),
                _ => None,
            };
            // A `Run` whose own `font=` is a family: the family's file
            // for the `Run`'s weight and italic. A `Run` with no font
            // of its own that writes a weight or italic, in a Label of
            // a family: that family's file, for the `Run`'s weight (the
            // Label's when it writes none).
            let (has_own_font, own_family): (bool, Option<StrId>) = (font.is_some(), font.filter(|font| page.is_font_family(*font)));
            let (font, is_bold, is_italic): (Option<StrId>, bool, bool) = match (own_family, label) {
                (Some(family), _) => page.font_look(Some(family), weight, is_on(PropKey::Italic)),
                (None, Some(label)) if font.is_none() && (weight.is_some() || is_on(PropKey::Italic)) => page.font_look(Some(label.family), weight.or(label.weight), is_on(PropKey::Italic) || label.is_italic),
                _ => (font, weight.is_some_and(FontWeight::is_heavy), is_on(PropKey::Italic)),
            };
            let is_underlined: bool = is_on(PropKey::Underline);
            let (color, background) = (color_of(PropKey::FontColor), color_of(PropKey::Background));
            // A `Run` with `url=` or `on:activate=` is pressed where its
            // words are drawn.
            let tap: Option<Tap> = (self.resolved.prop(page, run, PropKey::Url).is_some() || crate::input::event_action(page, run, "activate").is_some()).then_some(Tap::Run(run));
            // A `when` of the `Run` can turn its words bold or italic:
            // they keep that look's room (`TextFormat::can_turn_bold`).
            let rooms: u8 = page.nodes[run].text_styles;
            let (can_turn_bold, can_turn_italic): (bool, bool) = (rooms & Node::BOLD_ROOM != 0, rooms & Node::ITALIC_ROOM != 0);
            // In a family that look is another file.
            let family: Option<StrId> = own_family.or_else(|| label.filter(|_| !has_own_font).map(|label| label.family));
            let room_font: Option<StrId> = match family {
                Some(family) if can_turn_bold || can_turn_italic => {
                    let (file, is_bold, is_italic) = self.resolved.lines_look_of_family(page, run, family, weight, is_on(PropKey::Italic) || (own_family.is_none() && label.is_some_and(|label| label.is_italic)));
                    page.styled_font(file.unwrap_or(NO_STR), is_bold, is_italic)
                }
                _ => None,
            };
            (font, room_font, font_size.map(|size| size.0.to_bits()), is_bold, is_italic, is_underlined, color.map(|c| c.0), background.map(|c| c.0), tap, rooms).hash(&mut hasher);
            let font: Option<FontKey> = font.map(|font| self.run_font(page, font));
            let room_font: Option<FontKey> = room_font.map(|font| self.run_font(page, font));
            self.run_formats.push((name, TextFormat { font, font_size, is_bold, is_italic, can_turn_bold, can_turn_italic, room_font, color, is_underlined, is_struck_through: false, background, is_isolated: false, tap, style: None }));
        }
        hasher.finish()
    }

    /// The format a `.gogo` style gives text, in the shown theme variant:
    /// `style Link font_color=$accent, underline=true` read as a
    /// `TextFormat`, for a rich text code writes (`set_rich`).
    ///
    /// Needed so code's text takes its formats from the theme, as a
    /// sentence's `Run` does: a theme that recolors links recolors the
    /// ones code writes.
    ///
    /// Reads the style's text words (`font`, `font_size`, `font_color`,
    /// `background`, `bold`, `italic`, `underline`), those of a style it
    /// starts from first; its `when` blocks are not read. Allocates only the
    /// first time a font is named.
    pub fn style_format<S: TextStyleName>(&mut self, page: &Page, style: S) -> TextFormat {
        self.style_format_by_name(page, style.id())
    }

    /// What `style_format` does, by the id of the style's name.
    fn style_format_by_name(&mut self, page: &Page, name: StrId) -> TextFormat {
        let Some(&StyleFormat { words: (first, count), .. }) = page.style_formats.iter().find(|format| format.name == name) else {
            panic!("`style_format` reads a style of this page, `{}` is none of them", page.str(name));
        };
        let mut format: TextFormat = TextFormat::PLAIN;
        self.write_text_words(page, &page.style_format_words[first as usize..(first + count) as usize], &mut format);
        format
    }

    /// The address a `Run`'s `url=` opens, in the shown language: `None`
    /// for a node with none.
    ///
    /// Needed by a host that opens a link a press on a sentence's words
    /// reaches (an `activate` of the `Run`).
    pub fn url_of<'a>(&'a self, page: &'a Page, node: impl NodeName) -> Option<&'a str> {
        match deref(page, self.variant, self.resolved.prop(page, node.node(), PropKey::Url)?) {
            Value::VText { text, key } => Some(crate::locale::display(page, self.locale.as_deref(), text, key)),
            _ => None,
        }
    }

    /// The address the link `link` of the rich text `label` shows opens:
    /// one code wrote (`RichText::set_link_url`), one Markdown wrote
    /// (`set_markdown`), or one the Label's file text writes
    /// (`[words](https://…)`); on a Document, one its Markdown wrote.
    /// `None` for a link with none, and for a Label that shows no rich
    /// text.
    ///
    /// Needed by a host that opens a link a press on a Label's words reaches
    /// (`EventKind::RunActivate`); TurboDot opens it by itself. Read off
    /// what the Label shows (`rich_of`), so a link Markdown wrote this
    /// frame has its address before the next frame's resolve.
    pub fn link_url<'a>(&self, page: &'a Page, label: impl NodeName, link: LinkId) -> Option<&'a str> {
        let node: NodeId = label.node();
        if page.nodes.get(node.index()).is_some_and(|shown| shown.kind == Kind::Document) {
            return page.documents.iter().find(|view| view.node == node)?.link_url(link);
        }
        self.rich_of(page, node)?.link_url(link)
    }

    /// Writes into each sentence's rich text the room each box in its
    /// lines took at the last layout (`LayoutCache::box_room`).
    ///
    /// Needed because a renderer and a hit lay a Label's words out from
    /// the page's rich text: with the layout's sizes they break its lines
    /// where the layout did, around boxes of the same size.
    ///
    /// A page with no box in a line reads each sentence's boxes, none.
    fn size_line_boxes(&self, page: &mut Page) {
        for index in 0..page.sentences.len() {
            let sentence: &Sentence = &page.sentences[index];
            self.size_boxes(page, sentence.rich.index(), self.resolved.zoom_of(sentence.label));
        }
        // Code's rich texts (`RichText::push_box`).
        for at in 0..page.box_labels.len() {
            let label: NodeId = page.box_labels[at];
            let owned: RichId = self.owned_rich.get(label.index()).copied().unwrap_or(NO_RICH);
            if owned != NO_RICH {
                self.size_boxes(page, owned.index(), self.resolved.zoom_of(label));
            }
        }
    }

    /// Writes into the page's rich text `rich` the room each of its nodes'
    /// boxes took at the last layout (`size_line_boxes`). A picture's box
    /// keeps its picture's size. `zoom`: the Label's, which a text's boxes are
    /// multiplied by (`RichStr::zoomed`).
    fn size_boxes(&self, page: &mut Page, rich: usize, zoom: f32) {
        let count: usize = page.rich_texts.get(rich).map_or(0, |text| text.as_rich_str().boxes().len());
        for at in 0..count {
            let line_box: crate::rich::LineBox = page.rich_texts[rich].as_rich_str().boxes()[at];
            if !line_box.is_node() {
                continue;
            }
            let node: NodeId = line_box.node;
            // A `gone` box takes no room. Its Label may have no box
            // left to place, which would keep the room it had.
            let room: crate::layout::BoxRoom = if self.resolved.gone(page, node) { crate::layout::BoxRoom::default() } else { self.retained_layout.box_room(node) };
            let line_box: &mut crate::rich::LineBox = &mut page.rich_texts[rich].boxes_mut()[at];
            line_box.size = room.size / zoom;
            line_box.is_centered = room.is_centered;
        }
    }

    /// Finds where each `Run` that can be pressed sits, as its Label was
    /// just laid out, for a hit to read (`Resolved::tap_places`).
    ///
    /// Needed because only the text engine knows where a run's words
    /// fall: a hit asks the frame instead.
    ///
    /// A page with no such `Run` and no link code wrote reads each
    /// sentence's formats and asks nothing; a frame that changed none of
    /// the things the places come from (`tap_key`) asks nothing either.
    fn place_taps(&mut self, page: &Page, text: &dyn TextMeasure, rects: &[RectEpx]) {
        use std::hash::{Hash, Hasher};
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let mut has_taps: bool = false;
        for (index, sentence) in page.sentences.iter().enumerate() {
            let Some(shown) = self.tap_shown(page, sentence.label, sentence.rich, rects) else { continue };
            has_taps = true;
            let built: SentenceBuilt = self.sentences_built.get(index).copied().unwrap_or(SentenceBuilt::NEVER);
            (index, built.words, built.formats).hash(&mut hasher);
            hash_shown(&shown, &mut hasher);
        }
        for &label in &self.link_labels {
            let Some(shown) = self.code_tap_shown(page, label, rects) else { continue };
            has_taps = true;
            label.hash(&mut hasher);
            hash_shown(&shown, &mut hasher);
        }
        if !self.link_labels.is_empty() {
            self.rich_writes.hash(&mut hasher);
        }
        for view in page.documents.iter().filter(|view| !view.taps.is_empty()) {
            has_taps = true;
            view.node.hash(&mut hasher);
            view.taps_serial.hash(&mut hasher);
            view.scroll.0.to_bits().hash(&mut hasher);
            view.sideways.0.to_bits().hash(&mut hasher);
            view.text_origin.x.0.to_bits().hash(&mut hasher);
            view.text_origin.y.0.to_bits().hash(&mut hasher);
        }
        if !has_taps {
            self.resolved.tap_places.clear();
            self.tap_key = None;
            return;
        }
        text.identity().hash(&mut hasher);
        let key: u64 = hasher.finish();
        if self.tap_key == Some(key) && !self.resolved.tap_places.is_empty() {
            return;
        }
        self.tap_key = Some(key);
        let mut places: Vec<TapPlace> = std::mem::take(&mut self.resolved.tap_places);
        places.clear();
        let mut found: Vec<(FormatId, RectEpx)> = std::mem::take(&mut self.tap_scratch);
        let shown_labels = page.sentences.iter().map(|sentence| (sentence.label, self.tap_shown(page, sentence.label, sentence.rich, rects)));
        let code_labels = self.link_labels.iter().map(|&label| (label, self.code_tap_shown(page, label, rects)));
        for (label, shown) in shown_labels.chain(code_labels) {
            let Some(shown) = shown else { continue };
            let rich: RichStr<'_> = shown.rich;
            found.clear();
            text.rich_places(shown, &mut found);
            for &(format, place) in &found {
                places.push(TapPlace { tap: rich.format(format).tap, label, rect: place });
            }
        }
        // A Document's, kept from the text's top-left: moved to where the
        // text sits in the Document at its offset.
        for view in &page.documents {
            let origin: PointEpx = view.text_place();
            places.extend(view.taps.iter().map(|place| TapPlace { rect: RectEpx { x: place.rect.x + origin.x, y: place.rect.y + origin.y, ..place.rect }, ..*place }).filter(|place| !view.is_beside_view(place.rect)));
        }
        self.tap_scratch = found;
        self.resolved.tap_places = places;
    }

    /// How `label` shows the rich text `rich`, as a draw places it: inside
    /// its padding and border, in its Label's own space.
    ///
    /// Needed by `place_taps` twice: once for its key, once to ask the
    /// text engine.
    ///
    /// Returns `None` for a rich text with nothing that can be pressed.
    fn tap_shown<'p>(&'p self, page: &'p Page, label: NodeId, rich: RichId, rects: &[RectEpx]) -> Option<ShownRich<'p>> {
        let rich: RichStr<'p> = page.rich(rich);
        if !rich.formats().iter().any(|format| format.tap.is_some()) {
            return None;
        }
        let rect: RectEpx = *rects.get(label.index())?;
        let res: &Resolved = &self.resolved;
        let border: Epx = res.length(page, label, PropKey::BorderThickness).unwrap_or(Epx::ZERO);
        let pad: [Epx; 4] = res.placement_of(label).padding;
        let (halign, valign) = crate::draw::label_text_align(page, res, label);
        Some(ShownRich {
            rich: rich.zoomed(res.zoom_of(label)),
            font_size: res.text_size(page, label),
            rect: RectEpx::new(0.0, 0.0, rect.w.0, rect.h.0).inset(EdgesEpx::from_array(pad.map(|side| side + border))),
            halign,
            valign,
            is_wrapped: res.bool(page, label, PropKey::Wrap).unwrap_or(false),
            font: res.font(page, label).map(|font| page.str(font)),
        })
    }

    /// `tap_shown` for a Label in `link_labels`: `None` when it shows
    /// another text than the rich text code wrote (a `set_text` after it).
    fn code_tap_shown<'p>(&'p self, page: &'p Page, label: NodeId, rects: &[RectEpx]) -> Option<ShownRich<'p>> {
        let owned: RichId = self.owned_rich.get(label.index()).copied().unwrap_or(NO_RICH);
        if owned == NO_RICH || self.resolved.prop(page, label, PropKey::Text) != Some(Value::VRich(owned)) {
            return None;
        }
        self.tap_shown(page, label, owned, rects)
    }

    /// The family that the `font=` of `node`, a Label or a Document, names,
    /// its own or the nearest above it, with the node's weight and italic.
    /// `None` for a text whose font is one file, and on a page with no
    /// `font_family`.
    fn text_family(&self, page: &Page, node: NodeId) -> Option<TextFamily> {
        if page.font_family_rows.is_empty() {
            return None;
        }
        let family: StrId = self.resolved.plain_font(page, node).filter(|font| page.is_font_family(*font))?;
        Some(TextFamily { family, weight: self.resolved.font_weight(page, node), is_italic: self.resolved.is_italic(page, node) })
    }

    /// Gives every rich text of the page the files its box's font family has
    /// for bold and italic words: a text its file writes, one code writes
    /// (`set_rich`, `set_markdown`), and a Document's. Each that gets others
    /// than it had is laid out again.
    ///
    /// Needed as one step, after every text is written and before the layout
    /// measures it: whoever wrote a text says "bold" alone, so no writer can
    /// forget the family, and a bold word is never the regular file drawn
    /// thicker beside titles in the real bold.
    ///
    /// Does nothing on a page with no `font_family`. Allocates only the first
    /// time a family shows at a weight: it runs each frame.
    fn give_family_files(&mut self, page: &mut Page) {
        if page.font_family_rows.is_empty() {
            return;
        }
        page.note_family_lines();
        for index in 0..page.sentences.len() {
            let sentence: Sentence = page.sentences[index];
            self.give_files(page, sentence.label, sentence.rich);
        }
        for index in 0..self.owned_rich.len() {
            let rich: RichId = self.owned_rich[index];
            if rich != NO_RICH {
                self.give_files(page, NodeId::new(index as u32), rich);
            }
        }
        for index in 0..page.documents.len() {
            let node: NodeId = page.documents[index].node;
            let files: Option<Arc<StyledFiles>> = self.text_family(page, node).map(|family| self.styled_files_of(page, family));
            if page.documents[index].set_styled_files(files) {
                self.resolve_changes.rewritten.push(node);
            }
        }
    }

    /// Gives `rich`, a text of the Label `label`, the files of the Label's
    /// font family (`give_family_files`).
    fn give_files(&mut self, page: &mut Page, label: NodeId, rich: RichId) {
        let family: Option<TextFamily> = self.text_family(page, label);
        let files: Option<Arc<StyledFiles>> = family.map(|family| self.styled_files_of(page, family));
        // A `when` turns the Label to another look, whose line ends it takes.
        let lines: Option<Arc<StyledFiles>> = match family {
            Some(family) if page.nodes[label].text_styles & (Node::BOLD_ROOM | Node::ITALIC_ROOM) != 0 => {
                let (weight, is_italic): (Option<FontWeight>, bool) = self.resolved.weight_of_lines_look(page, label, family.weight, family.is_italic);
                Some(self.styled_files_of(page, TextFamily { weight, is_italic, ..family }))
            }
            _ => None,
        };
        if page.rich_texts[rich].set_styled_files(files.as_ref(), lines.as_ref()) {
            self.resolve_changes.rewritten.push(label);
        }
    }

    /// The files of `text`'s font family for bold and italic words: a
    /// `**bold**` word is in the family's bold file, an `*italic*` one in its
    /// italic file. Made once for each family, weight and slant.
    ///
    /// A bold word asks for weight 700, or the text's own weight where that is
    /// heavier. A look the family has no file for is left to the text engine
    /// to draw (`Page::font_look`).
    fn styled_files_of(&mut self, page: &Page, text: TextFamily) -> Arc<StyledFiles> {
        use crate::font_style::StyledFile;
        if let Some((_, files)) = self.styled_files.iter().find(|(family, _)| *family == text) {
            return files.clone();
        }
        let bold: FontWeight = text.weight.map_or(FontWeight::BOLD, |weight| weight.max(FontWeight::BOLD));
        let mut file_for = |weight: Option<FontWeight>, is_italic: bool| {
            let (file, is_bold, is_italic): (Option<StrId>, bool, bool) = page.font_look(Some(text.family), weight, is_italic);
            StyledFile { file: file.map(|file| self.run_font(page, file)), is_bold, is_italic }
        };
        let files: Arc<StyledFiles> = Arc::new(StyledFiles { bold: file_for(Some(bold), text.is_italic), italic: file_for(text.weight, true), bold_italic: file_for(Some(bold), true) });
        self.styled_files.push((text, files.clone()));
        files
    }

    /// The face key of a `Run`'s `font=`, made on its first use and kept.
    ///
    /// Needed so a sentence built again with a `Run` in its own font
    /// allocates nothing.
    fn run_font(&mut self, page: &Page, font: StrId) -> FontKey {
        if let Some((_, key)) = self.run_fonts.iter().find(|(written, _)| *written == font) {
            return key.clone();
        }
        // A `.gogo` file's font is a face the build gave the text engine
        // under that key, as a Label's own `font=` is.
        let key: FontKey = FontKey::of_face_in_engine(page.str(font));
        self.run_fonts.push((font, key.clone()));
        key
    }

    /// The text `sentence` shows for its `{$name}`: its value in the
    /// shown variant and language; empty for a value that holds none.
    fn sentence_value<'a>(&'a self, page: &'a Page, sentence: &Sentence, name: &str) -> &'a str {
        let (first, count): (u32, u32) = sentence.values;
        let Some(&(_, value)) = page.sentence_values[first as usize..(first + count) as usize].iter().find(|(written, _)| page.str(*written) == name) else {
            return "";
        };
        match deref(page, self.variant, value) {
            Value::VText { text, key } => crate::locale::display(page, self.locale.as_deref(), text, key),
            _ => "",
        }
    }

    /// `go` without the motion (the shipped `set_arrangement(name, true)`):
    /// the pose flips and every `when <arrangement>` restyles, but no
    /// transition rule times it — no tweens, no rect glides, no rule anim.
    pub fn go_instant<A: ArrangementName>(&mut self, arrangement: A) {
        self.go_instant_id(arrangement.id());
    }

    /// `go_instant` by id, for a runtime-compiled page.
    pub fn go_instant_id(&mut self, arrangement: ArrangementId) {
        let before = self.arrangement;
        self.go_id(arrangement);
        if self.arrangement != before {
            self.instant_flips.push(arrangement);
        }
    }

    /// The settled flip, once (the shipped `arrangement_settled` signal,
    /// polled): `Some(arrangement)` on the first call after the flip's
    /// tweens and glides have all landed — an instant flip settles on the
    /// first call after its resolve. `None` while motion is still going
    /// (or nothing flipped).
    pub fn arrangement_settled(&mut self) -> Option<ArrangementId> {
        if self.pending_settle.is_some() && self.changes.is_empty() && !self.animating() {
            return self.pending_settle.take();
        }
        None
    }

    /// `go`-or-back-to-base on the typed handle (the addon's toggle).
    pub fn toggle<A: ArrangementName>(&mut self, arrangement: A) {
        self.toggle_id(arrangement.id());
    }

    /// `toggle` by id, for a runtime-compiled page.
    pub fn toggle_id(&mut self, arrangement: ArrangementId) {
        let target = if self.arrangement == arrangement { BASE } else { arrangement };
        self.go_id(target);
    }

    /// Moves one widget instance to an arrangement its widget declares
    /// (`rt.go_in(&NAMES.restore_switch, CompactSwitchArrangement::Option1)`).
    ///
    /// Needed because a widget's arrangements are one set per instance:
    /// two switches on a page flip one at a time, and `go` sets the
    /// page's own.
    ///
    /// The `when <name>` blocks of the widget's body restyle that
    /// instance; a `transition` rule of the body times the flip, and the
    /// boxes of the instance glide to their new places. A box outside the
    /// instance that the flip moves jumps.
    pub fn go_in<C: HasArrangements>(&mut self, control: &C, arrangement: C::Arrangement) {
        self.go_in_id(control.root(), arrangement.id());
    }

    /// `go_in` without the motion: the instance restyles, and no
    /// transition rule times it (no tweens, no glides, no rule anim).
    pub fn go_in_instant<C: HasArrangements>(&mut self, control: &C, arrangement: C::Arrangement) {
        self.go_in_instant_id(control.root(), arrangement.id());
    }

    /// `go_in`, or back to `Base` when the instance is in `arrangement`.
    pub fn toggle_in<C: HasArrangements>(&mut self, control: &C, arrangement: C::Arrangement) {
        self.toggle_in_id(control.root(), arrangement.id());
    }

    /// The arrangement one widget instance is in (`Base` when none).
    pub fn arrangement_in<C: HasArrangements>(&self, control: &C) -> C::Arrangement {
        C::Arrangement::from_id(self.arrangement_in_id(control.root()))
    }

    /// `go_in` by the instance's root and the arrangement's place among
    /// the ones the widget declares (`Page::widget_arrangement`), for a
    /// page compiled at run time (a test, a hot reload).
    ///
    /// A root that is no such instance, or a place the widget does not
    /// declare, is refused and the instance keeps its arrangement, as
    /// `go_id` does.
    pub fn go_in_id(&mut self, root: NodeId, arrangement: ArrangementId) {
        let Ok(at) = self.widget_poses.binary_search_by_key(&root, |p| p.root) else { return };
        let pose: WidgetPose = self.widget_poses[at];
        let to: ArrangementId = if arrangement == BASE {
            BASE
        } else if arrangement.index() < pose.count as usize {
            ArrangementId::from_index(pose.first as usize + arrangement.index())
        } else {
            return;
        };
        if pose.arrangement != to {
            self.widget_poses[at].arrangement = to;
            self.dirty = true;
            self.changes.push((root, Some(State::WidgetArrangement(pose.arrangement)), Some(State::WidgetArrangement(to))));
            self.owe_settle(root);
        }
    }

    /// `go_in_instant` by id, as `go_in_id` is `go_in` by id.
    pub fn go_in_instant_id(&mut self, root: NodeId, arrangement: ArrangementId) {
        let before: Option<ArrangementId> = self.widget_arrangement_at(root);
        self.go_in_id(root, arrangement);
        match self.widget_arrangement_at(root) {
            Some(now) if Some(now) != before => self.instant_widget_flips.push((root, now)),
            _ => {}
        }
    }

    /// `toggle_in` by id, as `go_in_id` is `go_in` by id.
    pub fn toggle_in_id(&mut self, root: NodeId, arrangement: ArrangementId) {
        let target: ArrangementId = if self.arrangement_in_id(root) == arrangement { BASE } else { arrangement };
        self.go_in_id(root, target);
    }

    /// The arrangement the widget instance rooted at `root` is in, as
    /// its place among the ones the widget declares; `BASE` when it is in
    /// none, and for a root that is no such instance.
    pub fn arrangement_in_id(&self, root: NodeId) -> ArrangementId {
        let Ok(at) = self.widget_poses.binary_search_by_key(&root, |p| p.root) else { return BASE };
        let pose: WidgetPose = self.widget_poses[at];
        if pose.arrangement == BASE { BASE } else { ArrangementId::from_index(pose.arrangement.index() - pose.first as usize) }
    }

    /// Carries out `action` when it is one a file wires by itself, raised
    /// on `node`: `go(x)` and `toggle(x)` flip the view's arrangement
    /// (written in a widget's body, the arrangement of the instance `node`
    /// is in), `play(x)` starts the anim. A handler name or `emit(X)` is
    /// the host's to answer, and does nothing here.
    pub(crate) fn carry_out(&mut self, page: &Page, node: NodeId, action: Action) {
        match action {
            Action::Go(a) => self.go_id(a),
            Action::ToggleArrangement(a) => self.toggle_id(a),
            Action::GoInWidget(place) => self.act_in_widget(page, node, place, false),
            Action::ToggleInWidget(place) => self.act_in_widget(page, node, place, true),
            Action::Play(anim) => self.play_id(page, self.anim_for(page, node, anim), Finish::Nothing),
            Action::Named(_) | Action::Emit(_) => {}
        }
    }

    /// Carries out the action the line that places a widget wires to one
    /// of its signals (`on:changed=go(wide)`), once the widget's code has
    /// raised `signal`; `root` is that instance's root.
    ///
    /// Needed so a placement wires a signal of a widget with code to the
    /// same actions as one of a widget with no code: the page's file says
    /// what happens, with no page code. The routing the build writes calls
    /// it after the widget's code returns, before the page's handlers.
    ///
    /// Reads the action from the page, so a hot reload that changes it
    /// takes effect. A signal wired to a handler does nothing here.
    pub fn carry_out_signal_action(&mut self, page: &Page, root: NodeId, signal: &str) {
        let (first, count) = page.nodes[root].handlers;
        let wired: Option<Action> = page.handlers[first as usize..(first + count) as usize].iter().find(|h| page.str(h.event) == signal).map(|h| h.action);
        if let Some(action) = wired {
            self.carry_out(page, root, action);
        }
    }

    /// Carries out `go(<name>)` or `toggle(<name>)` written in a widget's
    /// body, raised on `node`: sets the arrangement of the nearest
    /// instance around `node` (or `node` itself) whose widget declares
    /// `place`.
    ///
    /// Needed because a handler is shared by every clone of its node (a
    /// control in a `repeat` row), so it cannot hold the instance's
    /// root: the root is found from the node the event is on.
    ///
    /// `place` is what the `Action` holds: a place in
    /// `Page::widget_arrangement_names`; the one after the widget's last
    /// name stands for `go(base)`.
    pub(crate) fn act_in_widget(&mut self, page: &Page, node: NodeId, place: ArrangementId, is_toggle: bool) {
        let mut at_node: NodeId = node;
        while at_node != NO_NODE {
            if let Ok(at) = self.widget_poses.binary_search_by_key(&at_node, |p| p.root) {
                let pose: WidgetPose = self.widget_poses[at];
                let first: usize = pose.first as usize;
                let end: usize = first + pose.count as usize;
                if place.index() >= first && place.index() <= end {
                    let arrangement: ArrangementId = if place.index() == end { BASE } else { ArrangementId::from_index(place.index() - first) };
                    if is_toggle {
                        self.toggle_in_id(at_node, arrangement);
                    } else {
                        self.go_in_id(at_node, arrangement);
                    }
                    return;
                }
            }
            // Declared on purpose: the instance that WROTE the node owns
            // the handler, wherever a seat moves the node.
            at_node = page.declared_parent(at_node);
        }
    }

    /// The arrangement of the widget instance rooted at `root`, as a
    /// `State::WidgetArrangement` holds it; `None` when `root` is no
    /// instance of a widget that declares arrangements.
    fn widget_arrangement_at(&self, root: NodeId) -> Option<ArrangementId> {
        self.widget_poses.binary_search_by_key(&root, |p| p.root).ok().map(|at| self.widget_poses[at].arrangement)
    }

    /// The host names the live screen orientation and class; every `when
    /// screen.*` re-poses at once, instantly (no transition, like a
    /// rotation). A word the page never mentions is simply not active.
    pub fn set_screen(&mut self, page: &Page, orientation: Orientation, class: ScreenClass) {
        if self.screen_asked == Some((orientation, class)) {
            return;
        }
        self.screen_asked = Some((orientation, class));
        let mut words: Vec<StrId> = Vec::new();
        for w in [orientation.word(), class.word()] {
            let id = page.intern_lookup(w);
            if id != NO_STR {
                words.push(id);
            }
        }
        words.sort();
        if words != self.screen {
            self.screen = words;
            self.dirty = true;
        }
    }

    /// Can `resolve` skip this node and fill its declared look (B36-DES
    /// stage 1)? True when the page's rule says static (`static_nodes`)
    /// and no code write stands on it — a write promotes the node to
    /// dynamic until `clear_prop` takes the last one back. One question
    /// for every per-node loop, so they all skip by the same rule.
    /// With the mask switched off (`debug_set_static_mask`) every node
    /// is dynamic.
    ///
    /// A node past the tables (the page grew and `grow` has not run)
    /// answers dynamic — the safe side.
    #[inline]
    pub fn is_static(&self, node: impl NodeName) -> bool {
        self.is_static_by_id(node.node())
    }

    /// What `is_static` does, by the id of the node.
    #[inline]
    fn is_static_by_id(&self, node: NodeId) -> bool {
        self.static_mask_on && self.static_node.get(node.index()).copied().unwrap_or(false) && !self.written.get(node.index()).copied().unwrap_or(true)
    }

    /// Switches the static-node mask (B36-DES stage 1) — on by default;
    /// off = every node resolves the long way, the road before the mask.
    /// For the equivalence pin (both roads must give the same `Resolved`)
    /// and for bisecting a look that differs between them.
    pub fn debug_set_static_mask(&mut self, on: bool) {
        self.static_mask_on = on;
        self.dirty = true;
    }

    /// Switches the retained resolve (B36-DES stage 2) — on by default;
    /// off = every resolve rebuilds the whole snapshot (the stage-1
    /// road, every node through its ladder). For the equivalence pin
    /// (the retained result must equal a full rebuild) and for
    /// bisecting a look that differs between them.
    pub fn debug_set_retained(&mut self, on: bool) {
        self.retained.on = on;
        self.dirty = true;
    }

    /// The current look: what the last `resolve_retained` (or
    /// `resolve_animated`) left. Empty (no nodes) before the first
    /// resolve. Layout, draw and hit read it; a host that must hold it
    /// beside `&mut Runtime` copies it (`Resolved::clone_from` reuses
    /// the copy's buffers).
    pub fn resolved(&self) -> &Resolved {
        &self.resolved
    }

    /// How many nodes the last resolve ran through their `when` ladder
    /// — the whole page on a full rebuild, the reached set on the
    /// retained road. For the pin that proves a flip stays local.
    pub fn debug_laddered(&self) -> u32 {
        self.retained.laddered
    }

    /// The last resolve's report for the retained layout and draw list
    /// (B36-DES stage 3): its serial, whether it rebuilt everything, and
    /// the strings rewritten in place since the one before.
    pub fn resolve_changes(&self) -> &ResolveChanges {
        &self.resolve_changes
    }

    /// The retained layout (B36-DES stage 3): the rects of the current
    /// look (`resolved()`) in `viewport` — the same answer `layout`
    /// gives, re-laid only where the look changed since the last call
    /// (`layout::LayoutCache`). Call once per frame after
    /// `resolve_retained`; hand the answer to `glide`.
    pub fn layout_retained(&mut self, page: &Page, viewport: RectEpx, text: &dyn TextMeasure) -> &[RectEpx] {
        self.retained_layout.run(page, &self.resolved, &self.resolve_changes, viewport, text)
    }

    /// The retained draw list (B36-DES stage 3): brings `out` — the list
    /// this runtime handed out last time — up to date with the current
    /// look and the shown `rects` (after `glide`): the same list `draw`
    /// gives, every clean subtree's commands copied from last frame's
    /// (`draw::DrawCache`). The `above_children` split (`draw_except`,
    /// `draw_subtree`) has no retained road.
    pub fn draw_retained(&mut self, page: &Page, rects: &[RectEpx], out: &mut Vec<Draw>) {
        self.retained_draw.run(page, &self.resolved, &self.resolve_changes, rects, out);
    }

    /// Where `node`'s commands sit in the draw list of the last frame
    /// (`frame_retained`, `draw_retained`): its own and those of
    /// everything inside it, as a range of that list.
    ///
    /// Needed by a host that draws something of its own at a node's
    /// place in the paint order: what the list holds before the range's
    /// end is under it, what comes after is over it. A box that draws
    /// nothing has an empty range at its place.
    ///
    /// A clip or a turn the node itself makes ends inside the range. One
    /// that a box above the node makes is still open at the range's end.
    ///
    /// Returns `None` for a node that is not drawn: it, or a box above
    /// it, is gone or hidden. Also `None` before the first frame, and
    /// after a frame drawn with the `above_children` split.
    pub fn draw_run(&self, page: &Page, node: NodeId) -> Option<std::ops::Range<usize>> {
        if self.resolved.gone(page, node) || self.resolved.hidden(page, node) {
            return None;
        }
        self.retained_draw.run_of(node)
    }

    /// Stamps the anim layer's motion channels — translate, scale, rotate,
    /// swing: the held end poses, the live players, the tap pulses — onto
    /// the kept look's `motion`, after the glide. The resolve stamped them
    /// too, but a `%` endpoint on a node that had no box at play lands in
    /// the glide, after that resolve (B38: the settings sheet drew at its
    /// seat for one frame, then jumped below the screen and slid). Players
    /// × owned channels: no allocation, no second resolve, no change serial
    /// bumped — a node whose motion changes here is named in
    /// `ResolveChanges::restamped`, where the draw cache and a host's
    /// copy of the look find it.
    pub fn compose_motion(&mut self) {
        let Runtime { resolved, held, players, motion, pulses, tilts, is_root_posed_by_host, resolve_changes, retained, .. } = self;
        let n: usize = resolved.motion.len();
        let mut stamp = |node: NodeId, channel: Channel, v: f32| {
            // Host draws these itself (`is_root_posed_by_host`).
            if *is_root_posed_by_host && node.index() == 0 && matches!(channel, Channel::TranslateX | Channel::TranslateY) {
                return;
            }
            if node.index() < n && !matches!(channel, Channel::Opacity | Channel::Brightness | Channel::ColorA | Channel::RevealX | Channel::RevealY) {
                // Bits, so a value that is not a number counts as kept.
                if resolved.motion[node].get(channel).to_bits() != v.to_bits() {
                    resolved.motion[node].set(channel, v);
                    resolve_changes.restamped.push(node);
                    // The next resolve reads this node again, whether or
                    // not an anim still stands on it then.
                    retained.tail_touched.push(node);
                }
            }
        };
        for (node, channel, v) in held.iter() {
            stamp(*node, *channel, *v);
        }
        for p in players.iter().filter(|p| !p.stopped) {
            for (node, channel) in &p.owns {
                stamp(*node, *channel, motion[*node].get(*channel));
            }
        }
        for p in pulses.iter() {
            stamp(p.node, Channel::Swing, p.angle());
        }
        // The same boxes as the resolve leaned: one that an anim turns
        // or scales now is the anim's.
        for tilt in tilts.iter() {
            if resolved.press_tilted.contains(&tilt.node) {
                for (channel, v) in tilt.lanes() {
                    stamp(tilt.node, channel, v);
                }
            }
        }
    }

    /// One frame's look, layout and draw list in the one order that is
    /// right — resolve, the retained layout, glide, the anim motion, the
    /// retained draw list — into the caller's buffers, kept between frames
    /// so nothing allocates once warm. Every host draws through here (or
    /// through `KeptFrame::frame_retained`, which adds the look's copy a
    /// host with an input machine needs): the order is the runtime's, never
    /// a host's to get wrong (B38 was a host drawing from the resolve taken
    /// before the glide; three hosts spelled the sequence by hand). A hit
    /// or a draw off this road is unspellable: `draw` and `hit` take a
    /// `Frame`, made only by the roads (D43). `split`: the `above_children`
    /// road — the page without that subtree into `draws`, the subtree into
    /// the second buffer; no retained road there, the full walk each frame
    /// as before. Call after `tick` and the input tick; clears `dirty`.
    pub fn frame_retained(&mut self, page: &mut Page, viewport: RectEpx, text: &dyn TextMeasure, rects: &mut Vec<RectEpx>, draws: &mut Vec<Draw>, split: Option<(NodeId, &mut Vec<Draw>)>) {
        // Before the resolve, so the Labels it marks are laid out this
        // frame.
        if self.styled_variant != self.variant || self.styled_accent != page.accent {
            self.read_styles_again(page);
        }
        self.follow_file_texts(page);
        #[cfg(feature = "markdown")]
        if !self.tasks_owed.is_empty() {
            self.prepare_task_checks(page);
        }
        if self.menu.is_some() {
            self.fill_menu(page);
        }
        self.settle_drop_downs(page);
        let mut are_rows_changed: bool = !self.rows_changed.is_empty();
        if !self.docks.is_empty() {
            are_rows_changed |= self.settle_docks(page);
        }
        // The rows of the items in view, before the resolve: a scroll shows
        // in this frame.
        if self.has_windows {
            are_rows_changed |= self.settle_windows(page);
        }
        self.resolve_retained(page);
        let is_zoomed: bool = self.zooms.take_changed();
        if is_zoomed {
            crate::zoom::hold_places(self, page, rects);
        }
        let pictures_serial: u64 = text.pictures_serial();
        if pictures_serial != self.pictures_serial {
            self.pictures_serial = pictures_serial;
            self.pictures_landed(page);
        }
        self.build_sentences(page, text);
        #[cfg(feature = "markdown")]
        if !self.markdown_sources.is_empty() {
            self.write_markdowns(page, text);
        }
        if !self.document_sources.is_empty() {
            self.read_documents(page);
        }
        self.give_family_files(page);
        rects.clear();
        rects.extend_from_slice(self.layout_retained(page, viewport, text));
        let (is_scrolled, is_placed): (bool, bool) = (self.debug_layout_stats().moved > 0, self.debug_layout_stats().placed > 0);
        self.show_scrolled_bars(page);
        // A Tabs whose pick changed pans to its picked tab in this frame:
        // the pan is a change of the look, so the frame is resolved and
        // laid out once more, and drawn whole (the draw that follows the
        // changes of one resolve would miss the first one's).
        //
        // The same for a row code scrolls to, for a List that has fewer
        // rows and was scrolled past its new end, for a scrolled box that
        // grew or holds less, and for a List with
        // `row_height=` whose box the layout found another size than
        // before (its first frame): its rows are made now and shown in
        // this frame.
        let mut is_again: bool = !self.tab_reveal.is_empty() && self.reveal_picked_tabs(page, rects);
        // A Toolbar whose cut moved: its tools sit where the cut says, in
        // this frame.
        is_again |= !page.toolbar_mores.is_empty() && self.settle_toolbars(page);
        // The open list of a DropDown, at the row Enter takes.
        is_again |= self.menu.is_some() && self.scroll_to_menu_item(page, rects);
        is_again |= !self.row_reveals.is_empty() && self.reveal_rows(page, rects);
        is_again |= !self.rows_changed.is_empty() && self.bring_offsets_into_range(page, rects);
        is_again |= is_placed && self.bring_scrolled_into_range(page, rects);
        // What was under the mouse, in a box that zoomed.
        is_again |= is_zoomed && crate::zoom::scroll_back(self, page, rects);
        if self.has_windows {
            self.read_window_views(page, rects);
            is_again |= self.settle_windows(page);
        }
        self.is_hover_owed |= self.is_mouse_over && (is_scrolled || are_rows_changed || is_again);
        if is_again {
            self.resolve_and_lay_out_again(page, viewport, text, rects);
        }
        if !page.documents.is_empty() {
            self.lay_out_documents(page, text, rects.as_mut_slice());
            if !page.text_templates.is_empty() {
                // More blocks of code came into view than did before: the new
                // rows get their looks, and show in this frame.
                if self.seat_template_rows(page) {
                    self.resolve_and_lay_out_again(page, viewport, text, rects);
                    self.lay_out_documents(page, text, rects.as_mut_slice());
                }
                self.place_template_rows(page, text, rects.as_mut_slice());
            }
        }
        self.lay_out_fields(page, text, rects);
        // A page with no sentence has no box in a line and no link: one
        // check a frame.
        let has_sentences: bool = !page.sentences.is_empty();
        if has_sentences || !page.box_labels.is_empty() {
            self.size_line_boxes(page);
        }
        let page: &Page = page;
        if !self.docks.is_empty() {
            self.note_dock_rooms(page, rects);
        }
        self.glide_in_place(rects);
        if !self.docks.is_empty() && self.docks.iter().any(|dock| !dock.windows.is_empty()) {
            self.seat_pane_windows(rects);
        }
        if !page.popups.is_empty() {
            crate::popup::seat_popups(page, &self.resolved, self.menu_place(), viewport, &self.docks, rects);
        }
        // The places of the links before too: a Label written again without
        // its links would take presses where they were.
        if has_sentences || !self.link_labels.is_empty() || !page.documents.is_empty() || !self.resolved.tap_places.is_empty() {
            self.place_taps(page, text, rects);
        }
        if self.pending_page_slot.is_some() || self.pending_page_flights.is_some() {
            self.play_pending_page_slot(page, text, rects);
        }
        self.compose_motion();
        match split {
            Some((top, above)) => {
                // Host's own node first, then each shared item that is
                // held or flies: all of them leave the page's own list.
                let mut skip: Vec<NodeId> = std::mem::take(&mut self.page_shared_skip);
                skip.clear();
                skip.push(top);
                skip.extend(self.page_shared_lifted.iter().copied().filter(|lifted| *lifted != top));
                let f = crate::frame::Frame::new(&self.resolved, rects);
                crate::draw::draw_without_into(page, f, &skip, draws);
                above.clear();
                for root in &skip {
                    crate::draw::draw_subtree_onto(page, f, *root, above);
                }
                self.page_shared_skip = skip;
                self.retained_draw.forget();
            }
            None => self.retained_draw.run(page, &self.resolved, &self.resolve_changes, rects, draws),
        }
        self.find_surface_asks(page, rects);
        self.zooms.rest();
        self.dirty = false;
    }

    /// Resolves and lays out the page once more in this frame, after a step of
    /// the frame road changed what the first resolve read. The frame is then
    /// drawn whole: the draw that follows the changes of one resolve would miss
    /// the first one's.
    fn resolve_and_lay_out_again(&mut self, page: &mut Page, viewport: RectEpx, text: &dyn TextMeasure, rects: &mut Vec<RectEpx>) {
        self.resolve_retained(page);
        self.build_sentences(page, text);
        #[cfg(feature = "markdown")]
        if !self.markdown_sources.is_empty() {
            self.write_markdowns(page, text);
        }
        self.give_family_files(page);
        rects.clear();
        rects.extend_from_slice(self.layout_retained(page, viewport, text));
        self.retained_draw.forget();
    }

    /// Shows the scroll bars of each box this frame's resolve found at
    /// another offset. They fade in from the next frame on.
    fn show_scrolled_bars(&mut self, page: &Page) {
        for &node in &self.resolve_changes.scrolled {
            if Bars::read(&self.resolved, page, node, PropKey::Bars) != Some(Bars::Never) {
                self.scroll_bars.scrolled(node);
            }
        }
    }

    /// Why `popup` shows, as far as a back request cares. Read from the
    /// last frame's look.
    ///
    /// Needed by `Input::hide_top_popup`: back hides a Popup by ending
    /// what shows it, and what shows it is a write from code, a `when`
    /// of a control's `selected`, or something back does not end.
    ///
    /// Returns `None` for a Popup that does not show.
    pub(crate) fn popup_hold(&self, page: &Page, popup: NodeId) -> Option<PopupHold> {
        if self.resolved.gone(page, popup) || self.resolved.hidden(page, popup) {
            return None;
        }
        // A write from code wins over every `when`.
        if self.writes.iter().any(|(node, prop)| *node == popup && prop.key == PropKey::Visibility) {
            return Some(PopupHold::Code);
        }
        let n = &page.nodes[popup];
        let mut hold: PopupHold = PopupHold::NotBacks;
        // The Popup's `when`s are stored weakest first: the last one
        // that holds and writes `visibility=` is the one in force.
        for when in &page.whens[n.whens.0 as usize..(n.whens.0 + n.whens.1) as usize] {
            let of: NodeId = if when.of == NO_NODE { popup } else { when.of };
            let writes_visibility: bool = page.props[when.props.0 as usize..(when.props.0 + when.props.1) as usize].iter().any(|prop| prop.key == PropKey::Visibility);
            if writes_visibility && self.state_active(page, of, when.state) {
                hold = if when.state == State::Selected { PopupHold::Selected(of) } else { PopupHold::NotBacks };
            }
        }
        Some(hold)
    }

    /// Fills `surface_asks`: each `Surface draw=commands` that shows
    /// and has no commands for the size it has now.
    ///
    /// Needed in the frame road so no host can draw a Surface with
    /// commands written for another size: every host's frame passes here.
    fn find_surface_asks(&mut self, page: &Page, rects: &[RectEpx]) {
        if self.command_surfaces_for != page.nodes.len() {
            self.command_surfaces_for = page.nodes.len();
            self.command_surfaces.clear();
            self.capture_surfaces.clear();
            for node in page.node_ids() {
                if page.nodes[node].kind != Kind::Surface {
                    continue;
                }
                if crate::surface::SurfaceDraw::of(page, node) == Some(crate::surface::SurfaceDraw::Commands) {
                    self.command_surfaces.push(node);
                }
                if crate::surface::may_capture_mouse(page, node) || self.resolved.override_of(node, PropKey::CaptureMouse).is_some() {
                    self.capture_surfaces.push(node);
                }
            }
        }
        self.find_mouse_capture(page);
        self.surface_asks.clear();
        for i in 0..self.command_surfaces.len() {
            let node: NodeId = self.command_surfaces[i];
            let Some(rect) = rects.get(node.index()) else { continue };
            if rect.w <= Epx(0.0) || rect.h <= Epx(0.0) || self.resolved.gone(page, node) || self.resolved.hidden(page, node) {
                continue;
            }
            let zoom: f32 = self.resolved.zoom_of(node);
            let is_current: bool = page.surface_list(node).is_some_and(|list| list.is_written && !list.is_stale && list.size == rect.size() && list.zoom == zoom);
            if !is_current && let Some(surface) = crate::surface::CommandSurface::of(page, node) {
                self.surface_asks.push(crate::surface::SurfaceAsk { surface, width: rect.w, height: rect.h, zoom });
            }
        }
    }

    /// Fills `mouse_capture`: the first Surface in the file that shows
    /// and whose `capture_mouse=` is true now.
    ///
    /// Needed in the frame road, where the words a `when` writes are
    /// resolved: a host reads the answer every frame, and a frame in
    /// which nothing changed has nothing to find again.
    fn find_mouse_capture(&mut self, page: &Page) {
        let mut found: Option<NodeId> = None;
        let mut has_two: bool = false;
        for i in 0..self.capture_surfaces.len() {
            let node: NodeId = self.capture_surfaces[i];
            if self.resolved.bool(page, node, PropKey::CaptureMouse) != Some(true) || self.resolved.gone(page, node) || self.resolved.hidden(page, node) {
                continue;
            }
            found = match found {
                None => Some(node),
                Some(other) => {
                    has_two = true;
                    // The first of the two in the file, which the node
                    // table's order does not say.
                    self.resolved.tree.subtree(NodeId::new(0)).find(|n| *n == other || *n == node)
                }
            };
        }
        self.mouse_capture = found;
        self.has_two_mouse_captures = has_two;
    }

    /// The Surface that asks for the mouse: the first in the file that
    /// shows and whose `capture_mouse=` is true, as the last
    /// `frame_retained` found it. `None`: no Surface of the page asks.
    ///
    /// Needed by a host, each frame: while this names a Surface, the
    /// page is the top page and the window has the keyboard, the host
    /// hides the cursor, holds it in place and hands what the mouse does
    /// to `Input::captured_mouse`. gogo has no window, so it cannot.
    pub fn mouse_capture(&self) -> Option<NodeId> {
        self.mouse_capture
    }

    /// True when two Surfaces of the page asked for the mouse in the
    /// last frame: the first in the file has it. For a host to say so in
    /// a debug build.
    pub fn has_two_mouse_captures(&self) -> bool {
        self.has_two_mouse_captures
    }

    /// Writes `capture_mouse=` on `surface` from code: true when play
    /// starts, false at a pause. The next frame finds it
    /// (`mouse_capture`).
    ///
    /// Needed as a call of its own, beside `set_prop`: a Surface whose
    /// file never writes the word is not among those a frame asks, and
    /// this call adds it.
    #[inline]
    pub fn set_capture_mouse(&mut self, surface: impl NodeName, is_captured: bool) {
        self.set_capture_mouse_by_id(surface.node(), is_captured)
    }

    /// What `set_capture_mouse` does, by the id of the node.
    fn set_capture_mouse_by_id(&mut self, surface: NodeId, is_captured: bool) {
        if !self.capture_surfaces.contains(&surface) {
            self.capture_surfaces.push(surface);
        }
        self.set_prop(surface, prop::CAPTURE_MOUSE, is_captured);
    }

    /// Takes the next `Surface draw=commands` whose draw commands code
    /// must write before this frame is drawn (`Page::write_surface`): it
    /// shows for the first time, has another size than its commands
    /// were written for, or had `surface_changed` called. A host calls
    /// it after `frame_retained` until it returns `None`.
    ///
    /// A Surface that is not shown, or has no area, is not asked for.
    ///
    /// Needed as a take: a host that lays a page out only when something
    /// changed calls this every frame, and is asked once.
    pub fn next_surface_to_draw(&mut self) -> Option<crate::surface::SurfaceAsk> {
        if self.surface_asks.is_empty() { None } else { Some(self.surface_asks.remove(0)) }
    }

    /// True while `next_surface_to_draw` has a Surface to hand out.
    pub fn has_surface_to_draw(&self) -> bool {
        !self.surface_asks.is_empty()
    }

    /// Says the content of `surface` changed: the next frame asks for
    /// its draw commands again (`next_surface_to_draw`).
    ///
    /// Needed because gogo keeps the commands and cannot know that what
    /// they show is out of date: a score that rose, a board after a move.
    pub fn surface_changed(&mut self, page: &mut Page, surface: crate::surface::CommandSurface) {
        let at: usize = page.surface_list_index(surface.node());
        page.surface_lists[at].is_stale = true;
        self.dirty = true;
    }

    /// Shows `picture` in `surface`, as an Image shows its file: the
    /// Surface's `fit=`, `window=` and `sampling=` apply. `NO_IMAGE`
    /// shows nothing.
    ///
    /// `picture` is a key of the host's image table; the host hands the
    /// renderer the texture under that key.
    pub fn set_picture(&mut self, surface: crate::surface::PictureSurface, picture: ImageKey) {
        self.set_prop(surface.node(), prop::SOURCE, picture);
    }

    /// Switches the retained layout and draw list (B36-DES stage 3) —
    /// on by default; off = the full roads every frame. For the
    /// equivalence pin (the retained rects and list must equal the full
    /// roads') and for bisecting a picture that differs between them.
    pub fn debug_set_retained_layout(&mut self, on: bool) {
        self.retained_layout.set_on(on);
        self.retained_draw.set_on(on);
        self.dirty = true;
    }

    /// What the last `layout_retained` did — for the pin that proves a
    /// change stays local.
    pub fn debug_layout_stats(&self) -> LayoutStats {
        self.retained_layout.stats()
    }

    /// What the last `draw_retained` did.
    pub fn debug_draw_stats(&self) -> DrawStats {
        self.retained_draw.stats()
    }

    /// The retained resolve (B36-DES stage 2): brings `resolved()` up to
    /// date with the runtime and returns it. Call once per frame after
    /// `tick`. After it returns, `resolved()` is the current look — the
    /// `when` ladder for every node a change since the last call can
    /// reach (see `Watchers`), the code writes, the in-flight tweens and
    /// the anim layer on top, and the tweens a `transition` rule starts
    /// for this frame's state changes are seeded from what the previous
    /// look showed.
    ///
    /// The snapshot is patched in place: only the reached nodes re-run
    /// their ladder, the rest keep last frame's answers. A full rebuild
    /// happens when the patch cannot be trusted (`full_rebuild_needed`:
    /// the first resolve, a node-count change, a theme-variant or locale
    /// switch, a mask switch, or the road switched off).
    pub fn resolve_retained(&mut self, page: &Page) -> &Resolved {
        // The snapshot leaves the runtime for the duration so the
        // resolve can read `&self` and write `&mut Resolved` at once; a
        // move of the struct's headers, no copy of its buffers.
        let mut r: Resolved = std::mem::take(&mut self.resolved);
        resolve_into(page, self, &mut r);
        self.resolved = r;
        self.note_scrolled_boxes();
        if !page.text_templates.is_empty() {
            self.note_changed_template_boxes();
        }
        // With this frame's look: an Image shown in this frame plays
        // from this frame on, and `is_moving` asks for the next.
        if self.players.iter().any(|player| player.picture.is_some()) {
            let mut players: Vec<Player> = std::mem::take(&mut self.players);
            for player in &mut players {
                if let Some(picture) = player.picture {
                    player.is_picture_off_screen = self.is_picture_standing(page, player.anim, picture.node);
                }
            }
            self.players = players;
        }
        &self.resolved
    }

    /// Brings the declared-look table up to date with the page and the
    /// theme variant. Needed because `deref` and `kind_default` read the
    /// variant: a dark-mode switch changes what a static node's declared
    /// `color=$ink` means, so the table is keyed by the variant it was
    /// derived under and rebuilt on a mismatch, or when rows were added.
    fn refresh_static_look(&mut self, page: &Page) {
        if self.static_look.variant == self.variant && self.static_look.accent == page.accent && self.static_look.opacity.len() == page.nodes.len() {
            return;
        }
        self.static_look = DeclaredLook::build(page, self.variant);
    }

    #[inline]
    pub fn state_active(&self, page: &Page, node: impl NodeName, state: State) -> bool {
        self.state_active_by_id(page, node.node(), state)
    }

    /// What `state_active` does, by the id of the node.
    fn state_active_by_id(&self, page: &Page, node: NodeId, state: State) -> bool {
        match state {
            State::Held => self.has(node, HELD),
            State::Hovered => self.has(node, HOVERED),
            State::Focused => self.has(node, FOCUSED),
            State::FocusWithin => self.has(node, FOCUS_WITHIN),
            State::Selected => self.has(node, SELECTED),
            State::Opened => self.has(node, OPENED),
            State::Leaf => self.has(node, LEAF),
            State::MenuOpened => self.has(node, MENU_OPENED),
            State::Folded => self.has(node, FOLDED),
            State::StateDisabled => self.disabled(page, node),
            State::Arrangement(i) => self.arrangement == i,
            // Raised on the control root; a `when <name>` anywhere in
            // that control responds — the walk finds the root above.
            // Declared on purpose: the root that WROTE the node raises
            // its states, wherever a seat moves the node.
            State::Custom(s) => {
                let mut n = node;
                while n != NO_NODE {
                    if self.customs.iter().any(|(cn, cs)| *cn == n && *cs == s) {
                        return true;
                    }
                    n = page.declared_parent(n);
                }
                false
            }
            State::ScreenOrientation(w) | State::ScreenClass(w) => self.screen.contains(&w),
            State::ArrangementScreen(i, w) => self.arrangement == i && self.screen.contains(&w),
            State::ScreenPair(o, c) => self.screen.contains(&o) && self.screen.contains(&c),
            // `node` is the instance's root: the build writes it as the
            // `of` of every such `when`.
            State::WidgetArrangement(i) => self.widget_arrangement_at(node) == Some(i),
            State::WidgetArrangementScreen(i, w) => self.widget_arrangement_at(node) == Some(i) && self.screen.contains(&w),
        }
    }
}

/// The static rule (B36-DES stage 1): a node is STATIC when nothing that
/// runs at run time can change what `resolve` answers for it — it keeps
/// its declared look, so every per-node loop in `resolve` skips it. All
/// of these must hold:
/// - no `when` block responds on it (its own `whens` range is empty;
///   another node's `when x.held` watches x's STATE, not x's look);
/// - it declares no seat word and no motion word on its own line (the
///   keys `fold_seats_and_motion` reads: `seat`, `scale`, `translate`,
///   `rotate`) — those set the seat table and the draw transform;
/// - it has no `on:` handler (`on:show`/`on:hide` play anims, and the
///   visibility watcher fires them — kept dynamic, conservatively);
/// - no anim lane in the page aims at it (a player would own channels
///   and prop lanes on it);
/// - no driver (GP33) targets it or is rooted on it (the fraction and
///   presence loops write it);
/// - it is not a `repeat`, a repeat's direct child (the template root,
///   a pool slot's root, the `empty` content) or a repeat template.
///
/// Slot notes: a slot restyle on an instance line is stamped at compile
/// time, so slot nodes bake like any other; a run-time slot change is a
/// code write or a `set_items` — the promotion case, `Runtime::written`.
///
/// Answers for the nodes from index `from` on (the whole page at
/// `Runtime::new`, the appended rows at `grow`); the anim and driver
/// targets are gathered in one walk, not one per node.
fn static_nodes(page: &Page, from: usize) -> Vec<bool> {
    let n = page.nodes.len();
    let mut targeted: Vec<bool> = vec![false; n];
    for t in &page.anims {
        if let Some(slot) = targeted.get_mut(t.node.index()) {
            *slot = true;
        }
    }
    for d in &page.drivers {
        if let Some(slot) = targeted.get_mut(d.node.index()) {
            *slot = true;
        }
        if let Some(slot) = targeted.get_mut(d.root.index()) {
            *slot = true;
        }
    }
    for rp in &page.repeats {
        if let Some(slot) = targeted.get_mut(rp.template.index()) {
            *slot = true;
        }
        if let Some(slot) = targeted.get_mut(rp.node.index()) {
            *slot = true;
        }
    }
    (from..n)
        .map(|i| {
            let id = NodeId::from_index(i);
            let node = &page.nodes[i];
            !targeted[i]
                && node.whens.1 == 0
                && node.handlers.1 == 0
                && node.kind != Kind::Repeat
                // Declared on purpose: the repeat that WROTE the row is
                // what makes it a slot, wherever a seat moves it.
                && { let parent = page.declared_parent(id); parent == NO_NODE || page.nodes[parent].kind != Kind::Repeat }
                && !page.node_props(id).iter().any(|p| matches!(p.key, PropKey::SeatOf | PropKey::Scale | PropKey::ScaleX | PropKey::ScaleY | PropKey::TranslateX | PropKey::TranslateY | PropKey::Rotate))
        })
        .collect()
}

/// A node's declared value for `key` — the file's word, else the kind's
/// theme default, `$refs` followed — exactly what `Resolved::prop`
/// answers once the override walk finds nothing. For the tables a static
/// node's skipped loops read from.
fn declared_value(page: &Page, variant: StrId, node: NodeId, key: PropKey) -> Option<Value> {
    let raw = page.prop(node, key).or_else(|| page.kind_default(page.nodes[node].themed_kind(), key, variant))?;
    Some(shown_for_key(page, variant, raw, key))
}

/// What a static node's skipped loops fill in (B36-DES stage 1): the
/// three answers `resolve_animated` otherwise looks up per node per
/// frame — its own visibility word, its opacity and its fill's alpha —
/// derived once from the declared props under one theme `variant`
/// (`Runtime::refresh_static_look` rebuilds on a variant switch or new
/// rows). Dynamic nodes' entries are filled too but never read.
#[derive(Clone, Debug, Default)]
struct DeclaredLook {
    variant: StrId,
    /// The accent code picked, whose alpha `color_a` may hold.
    accent: Option<Color_Straight_Srgb_4xU8_RGBA>,
    /// Per node: the node's own word shows it (not `gone`/`space_only`)
    /// — the `own` half of the visibility fold.
    own_visible: Vec<bool>,
    /// Per node: `opacity=` (1 when unspoken) — `Motion::opacity` in `shown`.
    opacity: Vec<f32>,
    /// The nodes that write `brightness=`, with what they write, by node:
    /// `Motion::brightness` in `shown`. A list of those few, because most
    /// pages have none and then it takes no memory.
    brightness: Vec<(NodeId, f32)>,
    /// Per node: the declared `color=`'s alpha (1 when unspoken) —
    /// `Motion::color_a` in `shown`.
    color_a: Vec<f32>,
}

impl DeclaredLook {
    fn build(page: &Page, variant: StrId) -> DeclaredLook {
        let n = page.nodes.len();
        let mut look = DeclaredLook { variant, accent: page.accent, own_visible: Vec::with_capacity(n), opacity: Vec::with_capacity(n), brightness: Vec::new(), color_a: Vec::with_capacity(n) };
        // Asked once, not for each node: almost no page writes it.
        let writes_brightness: bool = page.props.iter().any(|prop| prop.key == PropKey::Brightness);
        for i in 0..n {
            let id = NodeId::from_index(i);
            let word: Option<&str> = declared_value(page, variant, id, PropKey::Visibility).and_then(|v| v.word(page, PropKey::Visibility));
            look.own_visible.push(!matches!(word, Some("gone") | Some("space_only")));
            look.opacity.push(match declared_value(page, variant, id, PropKey::Opacity) {
                Some(Value::VNum(o)) => o,
                _ => 1.0,
            });
            if writes_brightness && let Some(Value::VNum(brightness)) = declared_value(page, variant, id, PropKey::Brightness) {
                look.brightness.push((id, brightness));
            }
            look.color_a.push(match declared_value(page, variant, id, PropKey::Color) {
                Some(Value::VColor(c)) | Some(Value::VStop { color: c, .. }) => c.0[3] as f32 / 255.0,
                _ => 1.0,
            });
        }
        look
    }
}

/// The reverse table (B36-DES stage 2): for each thing a flip can land
/// on, the nodes whose `when` blocks watch it — built once per page at
/// `Runtime::new`, extended with the rows `grow` appends, never rebuilt.
/// A flip on node W re-runs the ladder of `by_owner[W]` and of no other
/// node, because a node's ladder reads only the states of the owners its
/// own `when`s name (`state_active`).
struct Watchers {
    /// Per owner node: the nodes with a `when` on its built-in state
    /// (`when held` on the node itself, `when x.held` on x) or on a
    /// custom state it declares (`when dragging` anywhere inside the
    /// control whose `state` line names it — registered under every
    /// declared ancestor that declares that state, the roots
    /// `set_custom` raises it on).
    by_owner: Vec<Vec<NodeId>>,
    /// The nodes with an arrangement or `screen.` `when`: a view-level
    /// flip (`go`, `set_screen`) reaches them all.
    view: Vec<NodeId>,
    /// The nodes with a `when disabled`: `disabled` folds the owner's
    /// PLACED ancestors, so a DISABLED flip anywhere, or a seat move,
    /// reaches every one of them — the safe side, and the list is short.
    disabled: Vec<NodeId>,
}

impl Watchers {
    fn new(page: &Page) -> Watchers {
        let mut w = Watchers { by_owner: Vec::new(), view: Vec::new(), disabled: Vec::new() };
        w.extend(page);
        w
    }

    /// Registers the `when`s of every node past the table's end (the
    /// whole page the first time, the appended rows after a `grow`).
    fn extend(&mut self, page: &Page) {
        let from = self.by_owner.len();
        let n = page.nodes.len();
        self.by_owner.resize_with(n, Vec::new);
        for i in from..n {
            let id = NodeId::from_index(i);
            let node = &page.nodes[i];
            for w in &page.whens[node.whens.0 as usize..(node.whens.0 + node.whens.1) as usize] {
                let owner: NodeId = if w.of == NO_NODE { id } else { w.of };
                match w.state {
                    State::Held | State::Hovered | State::Focused | State::FocusWithin | State::Selected | State::Opened | State::Leaf | State::Folded | State::MenuOpened => self.by_owner[owner].push(id),
                    State::StateDisabled => self.disabled.push(id),
                    State::Arrangement(_) | State::ArrangementScreen(..) | State::ScreenOrientation(_) | State::ScreenClass(_) | State::ScreenPair(..) => self.view.push(id),
                    // A flip of the instance's arrangement lands on its
                    // root (`w.of`); the composed form also follows the
                    // screen.
                    State::WidgetArrangement(_) => self.by_owner[owner].push(id),
                    State::WidgetArrangementScreen(..) => {
                        self.by_owner[owner].push(id);
                        self.view.push(id);
                    }
                    // Declared on purpose: the root that WROTE the node
                    // raises its states (`state_active`'s walk).
                    State::Custom(s) => {
                        let mut a = owner;
                        while a != NO_NODE {
                            if page.custom_states.iter().any(|(root, st)| *root == a && *st == s) {
                                self.by_owner[a].push(id);
                            }
                            a = page.declared_parent(a);
                        }
                    }
                }
            }
        }
        // Every list, not only the new owners': an appended row may watch
        // an older node.
        for list in &mut self.by_owner {
            list.sort();
            list.dedup();
        }
        self.view.sort();
        self.view.dedup();
        self.disabled.sort();
        self.disabled.dedup();
    }
}

/// One concerned node's values before a flip — what its animatable
/// keys showed, read from the retained look before the ladder moves it;
/// the `from` of the tweens the flip's `transition` rule starts.
#[derive(Clone, Copy)]
struct Before {
    node: NodeId,
    /// Bit k set = an anim owns `ANIMATABLE[k]` on this node: no tween is
    /// born on it (GP40: anim beats transition).
    owned: u64,
    /// Per `ANIMATABLE` key: the value shown (an in-flight tween's, else
    /// the look's); `None` = nothing shown yet, the key's rest default
    /// applies.
    current: [Option<Value>; ANIMATABLE_COUNT],
}

/// The retained resolve's bookkeeping (B36-DES stage 2). The per-node
/// tables hold the LADDER's answers — the file's placement and words
/// with the active `when`s applied, before the tail (code writes,
/// tweens, the anim layer) — so a resolve can put a node the tail
/// touched last frame back to its ladder look and re-apply this frame's
/// tail, without re-running the ladder.
struct Retained {
    /// Has a resolve filled the snapshot yet? `false` = the next one is
    /// a full rebuild.
    valid: bool,
    /// The switch (`debug_set_retained`): off = every resolve is a full
    /// rebuild.
    on: bool,
    watchers: Watchers,
    /// Per node: the placement after the active `when`s (before writes
    /// and placement tweens).
    ladder_placement: Vec<Placement>,
    /// Per node: the motion words declared on the node with the active
    /// `when`s' on top (before tail motion words and the anim layer).
    ladder_motion: Vec<Motion>,
    /// Per node: the seat the active `when`s say (before a code write
    /// of `seat`).
    ladder_seat: Vec<NodeId>,
    /// Per node: does the node's own visibility word show it — the
    /// `own` half of the visibility fold (GP19), kept so the fold over
    /// ancestors runs only when some word or seat changed.
    own_visible: Vec<bool>,
    /// The nodes whose final placement, motion, seat or override list
    /// the tail touched last resolve — put back to the ladder tables
    /// before the tail is rebuilt, and re-read into `shown`.
    tail_touched: Vec<NodeId>,
    /// Nodes with a code write added, changed or taken back since the
    /// last resolve (`set_prop`, `clear_prop`) — each is a flip on
    /// itself.
    write_flips: Vec<NodeId>,
    /// What the last resolve saw, diffed against the runtime to find
    /// the flips (the state bits are diffed against `Resolved::states`,
    /// the copy the last resolve took).
    seen_arrangement: ArrangementId,
    seen_screen: Vec<StrId>,
    seen_customs: Vec<(NodeId, StrId)>,
    /// The arrangement of every control (`Runtime::widget_poses`, same
    /// order) as the last resolve saw it.
    seen_widget_arrangements: Vec<ArrangementId>,
    seen_mask_on: bool,
    /// `Runtime::theme_writes` as the last resolve saw it.
    seen_theme_writes: u64,
    /// The last resolve moved a seat: the `when disabled` watchers re-run
    /// next time, because `disabled` reads placed parents from
    /// `last_seat` — one resolve late, on every road.
    seat_moved: bool,
    /// Nodes the last resolve ran through their ladder (`debug_laddered`).
    laddered: u32,
    /// The nodes the last resolve kept out of a seat another node won
    /// (`settle_seats`), each with the seat it was sent to. Needed because
    /// `Resolved::seat` holds them at home, and the next resolve must see
    /// what they ask for again: the winner may have left.
    outbid: Vec<(NodeId, NodeId)>,
    // Scratch buffers, kept so a steady frame allocates nothing.
    seat_claims: Vec<(NodeId, NodeId)>,
    reach: Vec<NodeId>,
    entries: Vec<(NodeId, Prop)>,
    before: Vec<Before>,
    now: Vec<bool>,
    touched: Vec<NodeId>,
    presence: Vec<(NodeId, bool)>,
    fixes: Vec<(usize, i64)>,
}

impl Retained {
    fn new(page: &Page) -> Retained {
        Retained {
            valid: false,
            on: true,
            watchers: Watchers::new(page),
            ladder_placement: Vec::new(),
            ladder_motion: Vec::new(),
            ladder_seat: Vec::new(),
            own_visible: Vec::new(),
            tail_touched: Vec::new(),
            write_flips: Vec::new(),
            seen_arrangement: BASE,
            seen_screen: Vec::new(),
            seen_customs: Vec::new(),
            seen_widget_arrangements: Vec::new(),
            seen_mask_on: true,
            seen_theme_writes: 0,
            seat_moved: false,
            laddered: 0,
            outbid: Vec::new(),
            seat_claims: Vec::new(),
            reach: Vec::new(),
            entries: Vec::new(),
            before: Vec::new(),
            now: Vec::new(),
            touched: Vec::new(),
            presence: Vec::new(),
            fixes: Vec::new(),
        }
    }
}

/// What shows a Popup, as far as a back request cares
/// (`Runtime::popup_hold`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PopupHold {
    /// Code wrote its `visibility=` (`set_visible`).
    Code,
    /// A `when selected` of this control writes its `visibility=`.
    Selected(NodeId),
    /// The file's own line, or a `when` of a state back does not end
    /// (`held`, a screen class, an arrangement).
    NotBacks,
}

/// The parent `n` is laid out and drawn under, read from a seat table
/// (`Resolved::seat`, or the Runtime's copy of it): the seat host while
/// a `when … n.seat = name` holds, else the parent that wrote `n`. A
/// table shorter than the arena (rows cloned since) means "at home".
/// One List that makes rows only for the items in view, as the layout
/// reads it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct RowWindowLook {
    pub repeat: NodeId,
    /// How many items show.
    pub count: u32,
    /// The heights of all of them, summed.
    pub heights: Epx,
    /// Its rows in `Resolved::window_rows` (first, count), in the order
    /// they were made.
    pub rows: (u32, u32),
}

/// One made row of such a List: where it lies.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct WindowRowLook {
    pub node: NodeId,
    /// Its item's place among the items that show.
    pub place: u32,
    /// The heights of the items before it, summed.
    pub before: Epx,
    pub height: Epx,
}

impl Resolved {
    /// The window of the rows of `repeat`, when its List makes rows only
    /// for the items in view.
    #[inline]
    pub(crate) fn row_window(&self, repeat: NodeId) -> Option<&RowWindowLook> {
        self.row_windows.iter().find(|window| window.repeat == repeat)
    }
}

/// Copies a resolve's repeat rows into `to`, into the memory `to` holds.
///
/// Needed because `Vec::clone_from` on this table makes every inner row
/// list new: one allocation per repeat, in every frame that resolves a
/// page with a list again.
pub(crate) fn copy_repeat_rows(to: &mut Vec<(NodeId, Vec<NodeId>)>, from: &[(NodeId, Vec<NodeId>)]) {
    to.truncate(from.len());
    for (k, (repeat, rows)) in from.iter().enumerate() {
        match to.get_mut(k) {
            Some((to_repeat, to_rows)) => {
                *to_repeat = *repeat;
                to_rows.clone_from(rows);
            }
            None => to.push((*repeat, rows.clone())),
        }
    }
}

fn placed_parent_in(seat: &[NodeId], page: &Page, n: NodeId) -> NodeId {
    match seat.get(n.index()).copied().unwrap_or(NO_NODE) {
        NO_NODE => page.declared_parent(n),
        host => host,
    }
}

/// Whether `node` is `root` or draws anywhere under it — the PLACED tree
/// (`placed_parent_in`), read from a seat table.
fn placed_under_in(seat: &[NodeId], page: &Page, node: NodeId, root: NodeId) -> bool {
    let mut n: NodeId = node;
    while n != NO_NODE && n.index() < page.nodes.len() {
        if n == root {
            return true;
        }
        n = placed_parent_in(seat, page, n);
    }
    false
}

/// The picked tab of a Tabs, as the runtime keeps it.
#[derive(Clone, Debug)]
struct TabPick {
    tabs: NodeId,
    /// The picked `Tab` node; `NO_NODE` for a pick code made of a row
    /// that has not come yet.
    row: NodeId,
    /// The tab's place among its Tabs' `Tab` lines (`Node::choice_place`).
    place: u16,
    /// The row's key, for a tab the `repeat` made.
    key: Option<ItemKey>,
    /// Where the picked tab lay among its Tabs' tabs, from 0: the tab
    /// before it is picked when its item goes away.
    order: usize,
}

impl TabPick {
    /// The pick on `page`, which has other nodes: `tabs` is the Tabs there.
    /// `None` when the picked tab is gone.
    fn renumbered(&self, page: &Page, tabs: NodeId, numbers: &NewNumbers) -> Option<TabPick> {
        if numbers.are_same() {
            return Some(self.clone());
        }
        // A pick code made of a tab that has not come yet stays one.
        let row: NodeId = if self.row == NO_NODE { NO_NODE } else { numbers.of(self.row)? };
        let place: u16 = if row == NO_NODE { self.place } else { page.nodes[row].choice_place };
        Some(TabPick { tabs, row, place, ..self.clone() })
    }
}

/// A List that raises a state for its layout, and the states: one a
/// word of `prop::Layout`, in its order, `NO_STR` where the List declares
/// none (no template is for that layout).
#[derive(Clone, Copy)]
struct LayoutFollow {
    list: NodeId,
    states: [StrId; 4],
}

impl LayoutFollow {
    /// Every such List of `page`, from the states the build declared on
    /// it (`layout Row`: a name no file can write).
    fn of_page(page: &Page) -> Vec<LayoutFollow> {
        let mut out: Vec<LayoutFollow> = Vec::new();
        for (node, state) in &page.custom_states {
            let Some(word) = page.str(*state).strip_prefix("layout ") else { continue };
            let Some(place) = crate::prop::Layout::WORDS.iter().position(|w| *w == word) else { continue };
            let at: usize = match out.iter().position(|f| f.list == *node) {
                Some(at) => at,
                None => {
                    out.push(LayoutFollow { list: *node, states: [NO_STR; 4] });
                    out.len() - 1
                }
            };
            out[at].states[place] = *state;
        }
        out
    }
}

/// The current values: base placement with active poses applied, and the
/// prop overrides the active states contribute.
#[derive(Debug, Default, PartialEq)]
pub struct Resolved {
    /// Per node: the channels an anim owns right now (`Channel::bit`) —
    /// playing, or a finished anim's held end. Draw reads it to let an anim
    /// outrank the built-in disabled dim on opacity.
    pub anim_owned: Vec<u16>,
    /// Prop lanes an anim owns right now (GP40) — playing, or a held end
    /// pose. `when` writes and `transition` tweens yield to these.
    pub anim_owned_props: Vec<(NodeId, PropKey)>,
    /// As the file and code write it: `placement_of` has it at its zoom.
    pub placement: Vec<Placement>,
    /// (node, prop) — later entries win.
    pub overrides: Vec<(NodeId, Prop)>,
    /// Per node: where its own `when` overrides sit in `overrides`
    /// (start, len) — the ladder pushes them node by node, so a lookup
    /// reads a node's few entries instead of walking the whole list
    /// (B36 trace: 30 thousand walks over a few hundred entries were the
    /// 14 ms resolve on the effect page). Entries from `override_tail`
    /// on are the code writes, anim channels and tweens, pushed after the
    /// ladder in no node order; they win, so a lookup reads them first.
    pub override_span: Vec<(u32, u32)>,
    pub override_tail: u32,
    /// `Runtime::is_text_styled_by_code`, copied at each resolve.
    pub is_text_styled_by_code: bool,
    /// The point the items of the page's `page_transition` turn about
    /// (`pivot_page=`, `pivot_item=`). Read only for a node with
    /// `PAGE_TURN_BIT`.
    pub page_item_pivot: ItemPivot,
    /// How wide the camera sees the items of the page's
    /// `page_transition`, in degrees (`field_of_view=`). Read only for a
    /// node with `PAGE_TURN_BIT`.
    pub page_field_of_view_deg: f32,
    /// How far behind the page the point of `page_item_pivot` is, in
    /// widths of the page (`pivot_depth=`). Read only for a node with
    /// `PAGE_TURN_BIT`.
    pub page_pivot_depth: f32,
    /// The page's block says `back_side=hidden`: a node with
    /// `PAGE_TURN_BIT` that the camera sees from behind is not drawn.
    pub page_hides_back_side: bool,
    /// The page's file writes `brightness` somewhere: on a node, in a
    /// `when`, in a style or a theme.
    pub(crate) page_writes_brightness: bool,
    /// Code, an anim or a `transition` writes `brightness` now: the tail
    /// of `overrides` holds it.
    pub(crate) tail_writes_brightness: bool,
    /// The same two for `letter_spacing`.
    pub(crate) page_writes_letter_spacing: bool,
    pub(crate) tail_writes_letter_spacing: bool,
    /// The same two for `outline_thickness`.
    pub(crate) page_writes_outline_thickness: bool,
    pub(crate) tail_writes_outline_thickness: bool,
    /// The boxes a press leans now (`press_tilt=true`): the draw walk
    /// sees each by a camera of its own (`draw::press_tilt_focal`).
    pub(crate) press_tilted: Vec<NodeId>,
    /// `Runtime::is_touch_margin_written_by_code`, copied at each
    /// resolve.
    pub is_touch_margin_written_by_code: bool,
    /// Per node: where the newest entry it has in the tail sits, counted
    /// from `override_tail`; `NO_TAIL_ENTRY` when it has none.
    ///
    /// Needed because the tail holds every word code wrote on the page:
    /// a list of 100 rows with two bound labels each puts 200 texts
    /// there, and a lookup that read the whole tail first read them all
    /// for every word of every box (0.9 ms to make that page's draw
    /// list, against 0.08 ms for a page of 115 boxes with one written
    /// word).
    ///
    /// With `tail_older` it is a chain per node, newest entry first, so
    /// a lookup reads the node's own entries and nobody else's. Written
    /// by `push_override` and `clear_tail` alone: an entry pushed onto
    /// `overrides` past them is one no lookup finds.
    tail_newest: Vec<u32>,
    /// Per tail entry: the entry the same node pushed before it, counted
    /// from `override_tail`; `NO_TAIL_ENTRY` for the node's first.
    tail_older: Vec<u32>,
    pub variant: StrId,
    /// Per node: the Scroll offset (copied from the Runtime).
    pub scroll: Vec<PointEpx>,
    pub safe: EdgesEpx,
    /// Copied from the Runtime (`Runtime::set_shows_ads`).
    pub(crate) shows_ads: bool,
    /// Per node: the motion channels the draw walk applies.
    pub motion: Vec<Motion>,
    /// Per node: the `seat` socket it sits in (`NO_NODE` = its declared home).
    pub seat: Vec<NodeId>,
    /// Per node: the state bits (`SELECTED`, `DISABLED` …) — the native
    /// looks draw the mark from them.
    pub states: Vec<u16>,
    /// Paint-order bumps (`Runtime::set_raise`), copied for draw and hit.
    pub raised: Vec<(NodeId, i32)>,
    /// Keyed repeats' live row roots, in shown order (copied from the
    /// Runtime) — `children` hands them to layout, draw and hit.
    pub repeat_rows: Vec<(NodeId, Vec<NodeId>)>,
    /// The Lists that make rows only for the items in view
    /// (`row_height=`): how long all their rows are.
    pub(crate) row_windows: Vec<RowWindowLook>,
    /// Where the rows of `row_windows` lie (`RowWindowLook::rows`).
    pub(crate) window_rows: Vec<WindowRowLook>,
    /// Where the nodes a control seats in a box of its own sit: a Dock's
    /// (`Runtime::dock_seats`), then a Toolbar's (`Runtime::toolbar_seats`).
    /// And the bars between a Dock's groups (copied from the Runtime).
    pub(crate) host_seats: Vec<(NodeId, NodeId)>,
    pub(crate) dock_bars: Vec<crate::splitter::SplitBar>,
    /// The placed tree as tables (`PlacedTree`): every walk's children,
    /// parents and subtrees — built once per resolve that moved a seat,
    /// changed a repeat's rows or a raise, or grew the page.
    pub tree: PlacedTree,
    /// Nodes mid deferred hide (GP19): a `when` flipped them hidden but
    /// their `on:hide` anim still plays — layout, draw and input keep them
    /// until the player finishes (`gone`/`hidden` answer false for them).
    pub hiding: Vec<NodeId>,
    /// GP33: each value-driven automatic slot's SHOWN fraction this
    /// frame (rest, re-derived target, or a glide's eased value).
    pub auto: Vec<(NodeId, f32)>,
    /// GP33: each presence slot and whether its driving state holds.
    pub presence: Vec<(NodeId, bool)>,
    /// The knobs of built-in Toggles on their way to the other end: how
    /// far along each shows, 0 at the off end and 1 at the on end. A
    /// Toggle that is not listed shows its knob at its value.
    pub knob: Vec<(NodeId, f32)>,
    /// The boxes whose scroll bars show or fade, and how each looks now. A
    /// box that is not listed shows none, but for `bars=always`.
    pub(crate) bars: Vec<(NodeId, BarLook)>,
    /// The focused Input's caret (copied from the Runtime).
    pub caret: Option<(NodeId, u32)>,
    /// The link the keyboard is on (copied from the Runtime).
    pub(crate) focused_link: Option<(NodeId, Tap)>,
    /// The focused Input's selected span (copied from the Runtime).
    pub selection: Option<(NodeId, u32, u32)>,
    /// The letters of a field that an input method has not decided on yet, as
    /// `selection` has what is selected: a line shows under them.
    pub(crate) composed: Option<(NodeId, u32, u32)>,
    /// The selection is touch-born and shows drag handles (copied).
    pub sel_handles: bool,
    /// The language keyed text shows (copied from the Runtime; one Arc
    /// bump per pass, no allocation).
    pub locale: Option<Arc<Locale>>,
    /// Where each `Run` that can be pressed sits, as the last frame laid
    /// its Label out (`TapPlace`). Empty on a page with none.
    pub tap_places: Vec<TapPlace>,
    /// How much larger than its file writes it each node shows (`zoom=`).
    pub(crate) zoom: crate::zoom::ZoomLook,
}

/// What a file's names stand for in a sentence Markdown's reader reads
/// (`Runtime::build_sentences`): its `Run`s' formats as the last resolve
/// left them, its values in the shown variant and language, its boxes.
#[cfg(feature = "markdown")]
struct SentenceNames<'p> {
    runtime: &'p Runtime,
    page: &'p Page,
    sentence: &'p Sentence,
}

#[cfg(feature = "markdown")]
impl crate::markdown::FileNames for SentenceNames<'_> {
    fn run_format(&mut self, name: &str) -> TextFormat {
        let page: &Page = self.page;
        self.runtime.run_formats.iter().find(|(run, _)| page.str(*run) == name).map_or(TextFormat::PLAIN, |(_, format)| format.clone())
    }

    fn push_value(&mut self, name: &str, format: &TextFormat, out: &mut crate::blocks::Blocks) {
        out.push_with(self.runtime.sentence_value(self.page, self.sentence, name), format);
    }

    fn push_child(&mut self, name: &str, place: usize, format: &TextFormat, out: &mut crate::blocks::Blocks) {
        let page: &Page = self.page;
        // The Label's child of that name that is no `Run` (the build
        // checked there is one).
        if let Some(node) = page.children(self.sentence.label).find(|child| page.nodes[*child].kind != Kind::Run && crate::sentence::is_box_place(page.str(page.nodes[*child].name), name, place)) {
            out.push_box_with(node, format);
        }
    }

    // The running program finds the build's pictures by their addresses.
    fn picture(&mut self, _: &str) {}
}

/// Adds to `hasher` how `shown` is laid out: its size, its box, its
/// alignment, its wrap and its font (`Runtime::place_taps`'s key).
fn hash_shown(shown: &ShownRich<'_>, hasher: &mut impl std::hash::Hasher) {
    use std::hash::Hash;
    [shown.font_size.0, shown.rect.x.0, shown.rect.y.0, shown.rect.w.0, shown.rect.h.0].map(f32::to_bits).hash(hasher);
    (shown.halign as u8, shown.valign as u8, shown.is_wrapped, shown.font).hash(hasher);
}

/// One rectangle of the words of a run of a rich text that has words
/// that can be pressed (a `Run` with `on:activate=` or `url=`, a link code
/// wrote): its letters on one line, from the line's top to its bottom,
/// in its Label's own space (the Label's top left at 0, 0).
///
/// Needed so a hit finds a part of a text with no text engine at hand:
/// the frame keeps where its runs sat.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TapPlace {
    /// What a press here presses; `None` on words that are no link, which
    /// keep a finger's reach off theirs.
    pub tap: Option<Tap>,
    pub label: NodeId,
    pub rect: RectEpx,
}

/// The font family the text of a Label or a Document is in, with that
/// box's own weight and italic (`Runtime::text_family`).
///
/// Needed by a bold or italic word inside the text: such a word is drawn
/// in the family's file for that look (`Runtime::styled_files_of`), not in
/// the box's own file drawn thicker.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct TextFamily {
    /// The family's key (`Page::is_font_family`).
    family: StrId,
    /// The box's `font_weight=`, its own or the nearest above it.
    weight: Option<FontWeight>,
    /// The box's own `italic=true`.
    is_italic: bool,
}

/// Markdown code wrote on a Label (`Runtime::set_markdown`).
#[derive(Clone, Debug)]
struct MarkdownSource {
    label: NodeId,
    #[cfg(feature = "markdown")]
    source: String,
    /// The folder a picture's relative path is read against
    /// (`Runtime::set_markdown_in`).
    #[cfg(feature = "markdown")]
    folder: Option<PathBuf>,
    /// A picture of it was loading when it was last written: it is
    /// written again when one lands (`Runtime::pictures_landed`).
    #[cfg(feature = "markdown")]
    is_loading: bool,
    /// Written since the last frame: the frame reads it.
    #[cfg(feature = "markdown")]
    is_owed: bool,
    /// The name of the text theme it was last read in; `NO_STR` for
    /// none.
    #[cfg(feature = "markdown")]
    theme: StrId,
}

/// Reads the lines that edits of `kept` changed since the last call into
/// `view`, where the others stay as they are (`DocumentView::splice`); with
/// very many changes, owes a read of the whole text. The highlights move with
/// their words.
///
/// Returns whether the lines shown may have changed.
fn read_edits(kept: &mut DocumentSource, view: &mut crate::document::DocumentView, rich_texts: &mut [RichText]) -> bool {
    let Some(editing) = kept.edit.as_deref_mut() else { return false };
    let typed: gogo_edit::Changes = editing.text.take_changes();
    if !kept.highlights.is_empty() && !typed.is_empty() {
        for (start, end) in &mut kept.highlights {
            (*start, *end) = (typed.map(*start, true), typed.map(*end, false));
        }
        kept.are_highlights_owed = true;
    }
    let changes: gogo_edit::Changes = if editing.unread.is_empty() { typed } else { std::mem::take(&mut editing.unread).then(&typed) };
    if changes.is_empty() {
        return false;
    }
    kept.is_link_owed |= kept.link.take().is_some();
    // What the lines after its colored part start inside of is not known.
    kept.is_owed |= kept.is_start;
    if !kept.is_owed {
        let look: crate::document::edit::LineLook<'_> = crate::document::edit::LineLook { syntax: kept.syntax, colors: kept.code.as_ref().filter(|_| kept.syntax != crate::syntax::Syntax::None) };
        kept.is_owed = !view.splice(editing.text.text(), &changes, look, rich_texts);
    }
    true
}

/// Where the rows of the text of the Document that shows `view` are, as its
/// last lay-out folded it.
fn rows_of<'a>(page: &'a Page, view: &crate::document::DocumentView, measure: &'a dyn TextMeasure) -> DocumentRows<'a> {
    let (font, font_size, width, height): (StrId, Epx, Epx, Epx) = view.rows_look();
    DocumentRows::new(measure, (font != NO_STR).then(|| &*page.strings[font]), font_size, width, height)
}

/// `rows_of` the Document `node`; with a width that folds nothing before its
/// first lay-out.
fn document_rows<'a>(page: &'a Page, node: NodeId, measure: &'a dyn TextMeasure) -> DocumentRows<'a> {
    match page.documents.iter().find(|view| view.node == node) {
        Some(view) => rows_of(page, view, measure),
        None => DocumentRows::new(measure, None, crate::layout::DEFAULT_FONT_SIZE, crate::document::UNFOLDED_WIDTH, crate::document::UNFOLDED_WIDTH),
    }
}

/// Every place `text` says `words`, big and small letters taken as the same,
/// none over another.
pub(crate) fn places_in<'a>(text: &'a str, words: &'a str) -> impl Iterator<Item = std::ops::Range<usize>> + 'a {
    let mut from: usize = 0;
    std::iter::from_fn(move || {
        let found: std::ops::Range<usize> = gogo_edit::find_any_case(text, words, from)?;
        from = found.end;
        Some(found)
    })
}

/// The text code wrote on a Document (`Runtime::set_markdown`,
/// `Runtime::set_text`).
#[derive(Debug)]
struct DocumentSource {
    node: NodeId,
    source: String,
    /// The folder a picture's relative path is read against
    /// (`Runtime::set_markdown_in`).
    folder: Option<PathBuf>,
    /// Markdown (`set_markdown`), else plain text (`set_text`).
    is_markdown: bool,
    /// The language a plain text is colored as (`TextReader::read_code`).
    syntax: crate::syntax::Syntax,
    /// The colors code was last read in: others read it again.
    code: Option<crate::syntax::CodeColors>,
    /// Only its first part has its colors (`TextReader::read_code_start`).
    is_start: bool,
    /// Written since the last frame: the frame reads it.
    is_owed: bool,
    /// The file's own (`text=`), which follows the language until code writes
    /// another.
    is_from_file: bool,
    /// The formats of its parts it was last read in: others read it again.
    #[cfg(feature = "markdown")]
    formats: Option<crate::markdown::MarkdownFormats>,
    /// What the reader selected: places in `source`.
    selection: Option<Selection>,
    /// The text with its carets and its undo, from the first press, key or
    /// edit on (`Runtime::start_editing`): `source` and `selection` are empty
    /// from then on.
    edit: Option<Box<Editing>>,
    /// What presses, drags and keys asked of the selection since the last
    /// frame (`Runtime::ask_select`).
    asks: Vec<SelectAsk>,
    /// A place the next frame brings into view (`Runtime::select_places`).
    reveal: Option<(SourceByte, SourceByte)>,
    /// A place the next frame puts at the view's top
    /// (`Runtime::set_place_at_top`).
    top: Option<SourceByte>,
    /// What shows stays where it is as the next text comes
    /// (`Runtime::keep_view_still`).
    is_still: bool,
    /// The places code highlighted (`Runtime::highlight_places`), in
    /// `source`, in order.
    highlights: Vec<(SourceByte, SourceByte)>,
    /// `highlights` changed since the last frame, or the text did: the
    /// frame maps them to its blocks again.
    are_highlights_owed: bool,
    /// The letters code made a link (`Runtime::link_place`), and whether the
    /// next frame is to hear of it.
    link: Option<(SourceByte, SourceByte, LinkId)>,
    is_link_owed: bool,
    /// What tells the colors of its lines (`Runtime::show_colors`).
    colors: Option<Arc<dyn crate::syntax::ColorsInLine>>,
    /// Blocks read on another thread (`Runtime::set_read_text`), for the
    /// next frame to show in place of a read of `source`.
    read: Option<crate::document::ReadBlocks>,
}

impl DocumentSource {
    /// The text as it is now: what code wrote, or what was typed since.
    fn text(&self) -> &str {
        self.edit.as_ref().map_or(&self.source, |editing| editing.text.text())
    }

    /// Where the selection, or what the main caret selects, starts and ends.
    fn selected(&self) -> Option<(SourceByte, SourceByte)> {
        match &self.edit {
            Some(editing) => Some(editing.selected()),
            None => self.selection.map(|selection| selection.range()),
        }
    }

    /// Makes a text that was typed in plain again, with no carets and no
    /// undo: it goes on as another kind of text.
    #[cfg(feature = "markdown")]
    fn stop_editing(&mut self) {
        if let Some(editing) = self.edit.take() {
            self.source = editing.text.into_text();
        }
    }

    /// Writes `more` in place of the last `bytes` bytes of `source`. What is
    /// selected, highlighted or a link there stays on its letters, where those
    /// are in `more` too: before the first letter that differs, or after the
    /// last one. A place around the letters that differ goes on around the new
    /// ones; one with no other letter in it goes.
    #[cfg(feature = "markdown")]
    fn replace_end(&mut self, bytes: usize, more: &str) {
        let from: usize = self.source.len().saturating_sub(bytes);
        let old: &str = &self.source[from..];
        let same_start: usize = old.chars().zip(more.chars()).take_while(|(old, new)| old == new).map(|(letter, _)| letter.len_utf8()).sum();
        let same_end: usize = old[same_start..].chars().rev().zip(more[same_start..].chars().rev()).take_while(|(old, new)| old == new).map(|(letter, _)| letter.len_utf8()).sum();
        let (gone_from, gone_to): (usize, usize) = (from + same_start, self.source.len() - same_end);
        let old_len: usize = self.source.len();
        self.source.truncate(from);
        self.source.push_str(more);
        // Nothing but new letters after the old ones: every place stands.
        if gone_from == old_len {
            return;
        }
        let new_len: usize = self.source.len();
        let moved = |place: SourceByte| -> Option<SourceByte> {
            if place.0 <= gone_from { Some(place) } else { (place.0 >= gone_to).then(|| SourceByte(new_len - (old_len - place.0))) }
        };
        let has_letters_left = |start: SourceByte, end: SourceByte| start.0 < gone_from || end.0 > gone_to;
        self.selection = self.selection.filter(|selection| has_letters_left(selection.range().0, selection.range().1)).and_then(|selection| selection.moved(moved));
        self.are_highlights_owed |= !self.highlights.is_empty();
        self.highlights = std::mem::take(&mut self.highlights).into_iter().filter(|(start, end)| has_letters_left(*start, *end)).filter_map(|(start, end)| Some((moved(start)?, moved(end)?))).collect();
        if let Some((start, end, link)) = self.link {
            self.link = moved(start).zip(moved(end)).filter(|_| has_letters_left(start, end)).map(|(start, end)| (start, end, link));
            self.is_link_owed = true;
        }
    }

    fn new(node: NodeId, source: String, is_markdown: bool, syntax: crate::syntax::Syntax, folder: Option<&Path>, read: Option<crate::document::ReadBlocks>) -> DocumentSource {
        DocumentSource {
            node,
            source,
            folder: folder.map(Path::to_path_buf),
            is_markdown,
            code: read.as_ref().and_then(|read| read.code.clone()),
            is_start: read.as_ref().is_some_and(|read| read.is_start),
            syntax,
            is_owed: true,
            is_from_file: false,
            #[cfg(feature = "markdown")]
            formats: None,
            selection: None,
            edit: None,
            asks: Vec::new(),
            reveal: None,
            top: None,
            is_still: false,
            highlights: Vec::new(),
            are_highlights_owed: false,
            link: None,
            is_link_owed: false,
            colors: None,
            read,
        }
    }

    /// Whether `source`, read as `is_markdown` and `syntax` say, with
    /// pictures in `folder`, is what it already shows.
    fn is_same(&self, source: &str, is_markdown: bool, syntax: crate::syntax::Syntax, folder: Option<&Path>) -> bool {
        self.text() == source && self.is_markdown == is_markdown && self.syntax == syntax && self.folder.as_deref() == folder
    }

    /// After a new `source` was written: it is read at the next frame,
    /// from `read` when blocks were read on another thread.
    fn wrote(&mut self, is_markdown: bool, syntax: crate::syntax::Syntax, folder: Option<&Path>, read: Option<crate::document::ReadBlocks>) {
        self.is_markdown = is_markdown;
        self.syntax = syntax;
        if let Some(code) = read.as_ref().and_then(|read| read.code.clone()) {
            self.code = Some(code);
        }
        if self.folder.as_deref() != folder {
            self.folder = folder.map(Path::to_path_buf);
        }
        self.is_owed = true;
        self.is_from_file = false;
        self.is_start = read.as_ref().is_some_and(|read| read.is_start);
        self.read = read;
        // Its places were places of the text before, and so was its undo.
        self.edit = None;
        self.selection = None;
        self.asks.clear();
        self.are_highlights_owed |= !self.highlights.is_empty();
        self.highlights.clear();
        self.is_link_owed |= self.link.take().is_some();
    }
}

/// A key of `looks`, mixed into a text's key of its formats: another
/// picture look builds a sentence with pictures again.
#[cfg(feature = "markdown")]
fn looks_key(looks: &crate::blocks::PictureLooks) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher: std::collections::hash_map::DefaultHasher = std::collections::hash_map::DefaultHasher::new();
    [looks.max_width.map_or(-1.0, |w| w.0), looks.max_height.map_or(-1.0, |h| h.0), looks.corner.0].map(f32::to_bits).hash(&mut hasher);
    hasher.finish()
}

/// What a sentence (`Page::sentences`) was last built for
/// (`Runtime::build_sentences`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SentenceBuilt {
    /// `Runtime::sentence_words` when it was built.
    words: u64,
    /// The key of its `Run`s' formats when it was built
    /// (`Runtime::fill_run_formats`).
    formats: u64,
    /// It shows the translation of the shown language, not the English.
    is_translated: bool,
}

impl SentenceBuilt {
    /// A sentence never built.
    const NEVER: SentenceBuilt = SentenceBuilt { words: u64::MAX, formats: 0, is_translated: false };
}

/// An anim a `transition … anim=` rule plays while its condition holds
/// (`Runtime::state_anims`), with what it took over when it started.
///
/// Needed so the condition's end can give back what the anim took: each
/// channel and prop lane, with the value it had and whether it was held.
#[derive(Clone, Debug)]
struct StateAnim {
    /// The node whose condition flipped.
    who: NodeId,
    /// The condition entered.
    state: State,
    anim: StrId,
    /// The motion channels it took over: the value each had, and whether
    /// it was held.
    displaced: Vec<(NodeId, Channel, f32, bool)>,
    /// The prop lanes it took over, the same way.
    displaced_props: Vec<(NodeId, PropKey, Value, bool)>,
}

/// In `Resolved::tail_newest` and `tail_older`: no entry.
const NO_TAIL_ENTRY: u32 = u32::MAX;

/// How many entries the tail has at most when a debug build checks a lookup
/// against all of it (`Resolved::override_of`).
#[cfg(debug_assertions)]
const TAIL_CHECKED_UP_TO: usize = 256;

/// Written by hand so `clone_from` copies INTO a host's existing buffers
/// (a derived `Clone` would allocate a fresh snapshot per frame, which
/// the retained resolve exists to avoid — B36-DES stage 2).
impl Clone for Resolved {
    fn clone(&self) -> Resolved {
        let mut out = Resolved::default();
        out.clone_from(self);
        out
    }

    fn clone_from(&mut self, from: &Resolved) {
        self.anim_owned.clone_from(&from.anim_owned);
        self.anim_owned_props.clone_from(&from.anim_owned_props);
        self.page_item_pivot = from.page_item_pivot;
        self.page_field_of_view_deg = from.page_field_of_view_deg;
        self.page_pivot_depth = from.page_pivot_depth;
        self.page_hides_back_side = from.page_hides_back_side;
        self.page_writes_brightness = from.page_writes_brightness;
        self.tail_writes_brightness = from.tail_writes_brightness;
        self.page_writes_letter_spacing = from.page_writes_letter_spacing;
        self.tail_writes_letter_spacing = from.tail_writes_letter_spacing;
        self.page_writes_outline_thickness = from.page_writes_outline_thickness;
        self.tail_writes_outline_thickness = from.tail_writes_outline_thickness;
        self.press_tilted.clone_from(&from.press_tilted);
        self.placement.clone_from(&from.placement);
        self.overrides.clone_from(&from.overrides);
        self.override_span.clone_from(&from.override_span);
        self.override_tail = from.override_tail;
        self.tail_newest.clone_from(&from.tail_newest);
        self.tail_older.clone_from(&from.tail_older);
        self.variant = from.variant;
        self.scroll.clone_from(&from.scroll);
        self.safe = from.safe;
        self.shows_ads = from.shows_ads;
        self.motion.clone_from(&from.motion);
        self.seat.clone_from(&from.seat);
        self.states.clone_from(&from.states);
        self.raised.clone_from(&from.raised);
        copy_repeat_rows(&mut self.repeat_rows, &from.repeat_rows);
        self.row_windows.clone_from(&from.row_windows);
        self.window_rows.clone_from(&from.window_rows);
        self.host_seats.clone_from(&from.host_seats);
        self.dock_bars.clone_from(&from.dock_bars);
        self.tree.clone_from(&from.tree);
        self.hiding.clone_from(&from.hiding);
        self.auto.clone_from(&from.auto);
        self.knob.clone_from(&from.knob);
        self.bars.clone_from(&from.bars);
        self.presence.clone_from(&from.presence);
        self.caret = from.caret;
        self.focused_link = from.focused_link;
        self.selection = from.selection;
        self.composed = from.composed;
        self.sel_handles = from.sel_handles;
        self.locale.clone_from(&from.locale);
        self.tap_places.clone_from(&from.tap_places);
        self.zoom.clone_from(&from.zoom);
    }
}

impl Resolved {
    /// Brings this copy of a look up to `from`, writing only what
    /// `changes` says may differ. This copy must hold the look as the
    /// resolve before `changes` left it, or as this one did.
    ///
    /// Needed by a host's kept frame (`KeptFrame`), which copies the
    /// look every frame: `clone_from` writes about 200 bytes a node, on
    /// a page of any size, for a frame that moved one box.
    pub(crate) fn follow(&mut self, from: &Resolved, changes: &ResolveChanges) {
        debug_assert!(!changes.full, "a look made anew is copied whole");
        let same_chains: bool = self.tail_newest.len() == from.tail_newest.len();
        for id in changes.moved.iter().chain(&changes.restamped) {
            let i = id.index();
            self.anim_owned[i] = from.anim_owned[i];
            self.placement[i] = from.placement[i];
            self.motion[i] = from.motion[i];
            if same_chains {
                self.tail_newest[i] = from.tail_newest[i];
            }
        }
        if !same_chains {
            self.tail_newest.clone_from(&from.tail_newest);
        }
        self.anim_owned_props.clone_from(&from.anim_owned_props);
        if changes.has_rewritten_ladder || self.override_tail != from.override_tail {
            self.overrides.clone_from(&from.overrides);
            self.override_span.clone_from(&from.override_span);
        } else {
            // The code writes, tweens and anim values: made anew by
            // every resolve.
            self.overrides.truncate(self.override_tail as usize);
            self.overrides.extend_from_slice(&from.overrides[from.override_tail as usize..]);
        }
        self.override_tail = from.override_tail;
        self.tail_older.clone_from(&from.tail_older);
        self.variant = from.variant;
        for id in &changes.scrolled {
            self.scroll[id.index()] = from.scroll[id.index()];
        }
        self.safe = from.safe;
        self.shows_ads = from.shows_ads;
        if changes.has_moved_seat {
            self.seat.clone_from(&from.seat);
        }
        for id in &changes.flipped {
            self.states[id.index()] = from.states[id.index()];
        }
        if changes.has_changed_raise {
            self.raised.clone_from(&from.raised);
        }
        if changes.has_changed_rows {
            copy_repeat_rows(&mut self.repeat_rows, &from.repeat_rows);
            self.host_seats.clone_from(&from.host_seats);
            self.dock_bars.clone_from(&from.dock_bars);
        }
        self.row_windows.clone_from(&from.row_windows);
        self.window_rows.clone_from(&from.window_rows);
        if changes.has_rebuilt_tree {
            self.tree.clone_from(&from.tree);
        }
        self.hiding.clone_from(&from.hiding);
        self.auto.clone_from(&from.auto);
        self.knob.clone_from(&from.knob);
        self.bars.clone_from(&from.bars);
        self.presence.clone_from(&from.presence);
        self.caret = from.caret;
        self.focused_link = from.focused_link;
        self.selection = from.selection;
        self.composed = from.composed;
        self.sel_handles = from.sel_handles;
        self.tap_places.clone_from(&from.tap_places);
        self.zoom.follow(&from.zoom, &changes.moved);
        let same_locale: bool = match (&self.locale, &from.locale) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        if !same_locale {
            self.locale.clone_from(&from.locale);
        }
        debug_assert!(self.same_tables(from), "a copy of the look differs from the look at a node the resolve did not name");
    }

    /// Whether every table of this look equals `from`'s; the language
    /// is compared by which one it is, not word by word.
    ///
    /// Needed by `follow`'s check in a debug build.
    fn same_tables(&self, from: &Resolved) -> bool {
        let same_locale: bool = match (&self.locale, &from.locale) {
            (None, None) => true,
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            _ => false,
        };
        same_locale
            && self.anim_owned == from.anim_owned
            && self.anim_owned_props == from.anim_owned_props
            && self.placement == from.placement
            && self.overrides == from.overrides
            && self.override_span == from.override_span
            && self.override_tail == from.override_tail
            && self.tail_newest == from.tail_newest
            && self.tail_older == from.tail_older
            && self.variant == from.variant
            && self.scroll == from.scroll
            && self.safe == from.safe
            && self.shows_ads == from.shows_ads
            && self.motion == from.motion
            && self.seat == from.seat
            && self.states == from.states
            && self.raised == from.raised
            && self.repeat_rows == from.repeat_rows
            && self.host_seats == from.host_seats
            && self.dock_bars == from.dock_bars
            && self.row_windows == from.row_windows
            && self.window_rows == from.window_rows
            && self.tree == from.tree
            && self.tree.paint_order() == from.tree.paint_order()
            && self.hiding == from.hiding
            && self.auto == from.auto
            && self.presence == from.presence
            && self.knob == from.knob
            && self.bars == from.bars
            && self.caret == from.caret
            && self.focused_link == from.focused_link
            && self.selection == from.selection
            && self.sel_handles == from.sel_handles
            && self.zoom == from.zoom
    }

    /// How the scroll bars of `node` look now. `None`: it shows none, but
    /// for `bars=always`.
    pub(crate) fn bar_look(&self, node: NodeId) -> Option<BarLook> {
        self.bars.iter().find(|(of, _)| *of == node).map(|(_, look)| *look)
    }

    /// The prop's current value: state overrides → node props → kind
    /// defaults. `$refs` are followed through the theme.
    /// The override that wins for `key` on `node`, if any: the tail (code
    /// writes, anims, tweens — pushed last, so they win) newest first,
    /// then the node's own `when` entries newest first.
    #[inline]
    pub fn override_of(&self, node: impl NodeName, key: PropKey) -> Option<Value> {
        self.override_of_by_id(node.node(), key)
    }

    /// What `override_of` does, by the id of the node.
    fn override_of_by_id(&self, node: NodeId, key: PropKey) -> Option<Value> {
        let tail = self.override_tail as usize;
        let mut at: u32 = self.tail_newest.get(node.index()).copied().unwrap_or(NO_TAIL_ENTRY);
        let mut in_tail: Option<Value> = None;
        while at != NO_TAIL_ENTRY {
            let (_, p) = &self.overrides[tail + at as usize];
            if p.key == key {
                in_tail = Some(p.value);
                break;
            }
            // A chain runs from a node's newest entry to its oldest.
            let older: u32 = self.tail_older[at as usize];
            debug_assert!(older == NO_TAIL_ENTRY || older < at, "the tail's chain of node {} goes forward: {at} to {older}", node.index());
            at = older;
        }
        // The chain against the whole tail read back to front, at the
        // lookups of a debug build: an entry pushed past `push_override`
        // shows here, in whichever test reads it first. Not for a long tail:
        // a page whose code wrote a thousand values made each frame of a
        // debug build nine times slower with this check.
        #[cfg(debug_assertions)]
        if let Some(entries) = self.overrides.get(tail..).filter(|entries| entries.len() <= TAIL_CHECKED_UP_TO) {
            let read_back: Option<Value> = entries.iter().rev().find(|(n, p)| *n == node && p.key == key).map(|(_, p)| p.value);
            assert_eq!(in_tail, read_back, "the tail's chain of node {} disagrees with the tail for {key:?}", node.index());
        }
        if in_tail.is_some() {
            return in_tail;
        }
        let (start, len) = *self.override_span.get(node.index())?;
        self.overrides[start as usize..(start + len) as usize].iter().rev().find(|(_, p)| p.key == key).map(|(_, p)| p.value)
    }

    /// Calls `each` with every word the page gives a part of the
    /// picture of the Image `node` (`part.<id>.<word>`), and its value
    /// now: written on the Image's line, answered by a `when`, or moved
    /// by an anim. Each word once.
    ///
    /// Needed because such a word is no key the draw knows by name: it
    /// is a prop named by its whole text (`PropKey::Other`), and the
    /// picture's drawer needs them all.
    ///
    /// It makes no allocation, and reads only the node's own props and
    /// overrides: an Image with none costs one look at each.
    pub(crate) fn for_each_part_word(&self, page: &Page, node: NodeId, mut each: impl FnMut(StrId, f32)) {
        let part_word = |prop: &Prop| -> Option<StrId> {
            match prop.key {
                PropKey::Other(word) if crate::outlines::motion::PartWord::of_lane(page.str(word)).is_some() => Some(word),
                _ => None,
            }
        };
        let own: &[Prop] = page.node_props(node);
        let answered: &[(NodeId, Prop)] = self.override_span.get(node.index()).map_or(&[], |(start, len)| &self.overrides[*start as usize..(*start + *len) as usize]);
        let give = |word: StrId, each: &mut dyn FnMut(StrId, f32)| {
            if let Some(Value::VNum(value)) = self.prop_as_written(page, node, PropKey::Other(word)) {
                each(word, value);
            }
        };
        for (at, word) in own.iter().enumerate().filter_map(|(at, prop)| Some((at, part_word(prop)?))) {
            if !own[..at].iter().any(|before| part_word(before) == Some(word)) {
                give(word, &mut each);
            }
        }
        let is_own = |word: StrId| own.iter().any(|prop| part_word(prop) == Some(word));
        for (at, word) in answered.iter().enumerate().filter_map(|(at, (_, prop))| Some((at, part_word(prop)?))) {
            if !is_own(word) && !answered[..at].iter().any(|(_, before)| part_word(before) == Some(word)) {
                give(word, &mut each);
            }
        }
        // The tail's chain of the node: newest first.
        let tail: usize = self.override_tail as usize;
        let mut entry: u32 = self.tail_newest.get(node.index()).copied().unwrap_or(NO_TAIL_ENTRY);
        while entry != NO_TAIL_ENTRY {
            let older: u32 = self.tail_older[entry as usize];
            if let Some(word) = part_word(&self.overrides[tail + entry as usize].1) {
                // Given already where a newer entry of the chain, the
                // node's line or a `when` names the word.
                let mut newer: u32 = self.tail_newest[node.index()];
                let mut is_given: bool = is_own(word) || answered.iter().any(|(_, prop)| part_word(prop) == Some(word));
                while !is_given && newer != entry {
                    is_given = part_word(&self.overrides[tail + newer as usize].1) == Some(word);
                    newer = self.tail_older[newer as usize];
                }
                if !is_given {
                    give(word, &mut each);
                }
            }
            entry = older;
        }
    }

    /// Adds one entry to the tail: a code write, a tween's or an anim's
    /// value. It wins over every entry `node` has for that key.
    ///
    /// The one door into the tail, so the chain a lookup follows
    /// (`tail_newest`) always holds what the tail holds.
    fn push_override(&mut self, node: NodeId, prop: Prop) {
        let at: u32 = self.overrides.len() as u32 - self.override_tail;
        if node.index() >= self.tail_newest.len() {
            self.tail_newest.resize(node.index() + 1, NO_TAIL_ENTRY);
        }
        self.tail_older.push(self.tail_newest[node.index()]);
        self.tail_newest[node.index()] = at;
        self.tail_writes_brightness |= prop.key == PropKey::Brightness;
        self.tail_writes_letter_spacing |= prop.key == PropKey::LetterSpacing;
        self.tail_writes_outline_thickness |= prop.key == PropKey::OutlineThickness;
        self.overrides.push((node, prop));
    }

    /// A node's `outline_thickness`; 0 when nothing writes it.
    ///
    /// Needed apart from `length` because the draw walk asks for every
    /// node it draws, and almost no page writes an outline: on such a
    /// page this reads nothing.
    #[inline]
    pub fn outline_thickness(&self, page: &Page, node: NodeId) -> Epx {
        if !self.page_writes_outline_thickness && !self.tail_writes_outline_thickness {
            return Epx::ZERO;
        }
        self.length(page, node, PropKey::OutlineThickness).unwrap_or(Epx::ZERO)
    }

    /// A node's own `brightness`, 0 to 1; 1 when nothing writes it.
    ///
    /// Needed apart from `num` because the draw walk asks for every node
    /// it draws, and almost no page writes `brightness`: on such a page
    /// this reads nothing, where `num` would look through the node's
    /// words and the theme's for each node.
    #[inline]
    pub fn brightness(&self, page: &Page, node: NodeId) -> f32 {
        if !self.page_writes_brightness && !self.tail_writes_brightness {
            return 1.0;
        }
        self.num(page, node, PropKey::Brightness).map_or(1.0, |written| written.clamp(0.0, 1.0))
    }

    /// Empties the tail and its chains; the ladder part stays.
    ///
    /// Only the nodes the tail names have a chain to forget, so a page
    /// with nothing written pays nothing here.
    fn clear_tail(&mut self) {
        let tail = (self.override_tail as usize).min(self.overrides.len());
        for (node, _) in &self.overrides[tail..] {
            self.tail_newest[node.index()] = NO_TAIL_ENTRY;
        }
        self.overrides.truncate(tail);
        self.tail_older.clear();
        self.tail_writes_brightness = false;
        self.tail_writes_letter_spacing = false;
        self.tail_writes_outline_thickness = false;
    }

    /// The chains of an empty tail, for a page of `n` nodes. Called
    /// where the whole list was made again and the old tail went with
    /// it: `clear_tail` cannot find its nodes there.
    fn start_tail(&mut self, n: usize) {
        debug_assert_eq!(self.override_tail as usize, self.overrides.len(), "the tail is empty when its chains start over");
        self.tail_newest.clear();
        self.tail_newest.resize(n, NO_TAIL_ENTRY);
        self.tail_older.clear();
        self.tail_writes_brightness = false;
        self.tail_writes_letter_spacing = false;
        self.tail_writes_outline_thickness = false;
    }

    #[inline]
    pub fn prop(&self, page: &Page, node: impl NodeName, key: PropKey) -> Option<Value> {
        self.prop_by_id(page, node.node(), key)
    }

    /// What `prop` does, by the id of the node.
    pub(crate) fn prop_by_id(&self, page: &Page, node: NodeId, key: PropKey) -> Option<Value> {
        let shown: Value = self.prop_as_written(page, node, key)?;
        Some(if self.zoom.is_none() { shown } else { self.zoom.value_at(node, key, shown) })
    }

    /// The picture that `image` shows; `NO_IMAGE` when it shows none.
    fn picture_of(&self, page: &Page, image: NodeId) -> ImageKey {
        match self.prop_as_written(page, image, PropKey::Source) {
            Some(Value::VImage(key)) => key,
            _ => NO_IMAGE,
        }
    }

    /// `prop`, a length as it is written, whatever zoom `node` shows at.
    ///
    /// Read here too by what is never a length: a color, a word, a yes or no.
    /// Those are most reads of a frame, and none has to ask for the zoom.
    pub(crate) fn prop_as_written(&self, page: &Page, node: NodeId, key: PropKey) -> Option<Value> {
        #[cfg(test)]
        note_key_read(key);
        let raw = self
            .override_of(node, key)
            .or_else(|| page.prop(node, key))
            .or_else(|| page.kind_default(page.nodes[node].themed_kind(), key, self.variant))?;
        Some(shown_for_key(page, self.variant, raw, key))
    }

    #[inline]
    pub(crate) fn color(&self, page: &Page, node: impl NodeName, key: PropKey) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        self.color_by_id(page, node.node(), key)
    }

    /// What `color` does, by the id of the node.
    pub(crate) fn color_by_id(&self, page: &Page, node: NodeId, key: PropKey) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        let mut c = match self.prop_as_written(page, node, key) {
            Some(Value::VColor(c)) => c,
            Some(Value::VStop { color, .. }) => color,
            None if let PropKey::StopColor(n) = key => self.color_of_written_stop(page, node, n)?,
            _ => return None,
        };
        // `color.a = 0.5` in a `when`: the fill keeps its hue, alpha alone moves.
        if key == PropKey::Color && let Some(Value::VNum(a)) = self.override_of(node, PropKey::ColorA) {
            c = c.with_opacity(a);
        }
        Some(c)
    }

    /// The color of entry `n`, from 1, of the `stops=` that `node`'s line writes.
    ///
    /// Needed for a stop that code and anims set no color on yet: an anim of its
    /// opacity starts from the color the Gradient draws, and code reads that one.
    ///
    /// A function of its own, never inlined, because `color_by_id` runs for every
    /// box in a frame and this for almost none: inlined it doubled what each of
    /// those calls costs.
    #[inline(never)]
    fn color_of_written_stop(&self, page: &Page, node: NodeId, n: u8) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        let list = self.prop_as_written(page, node, PropKey::Stops)?;
        Some(self.stop(page, *page.list(list).get((n as usize).checked_sub(1)?)?)?.0)
    }

    /// The color of one entry of a Gradient's `stops=`, and where it is when
    /// the entry says so (`@0.24`).
    ///
    /// Needed because an entry may name a color of the theme
    /// (`stops=[$top, $foot]`), which the build leaves as a name so that it
    /// follows the theme.
    ///
    /// Gotcha: a name with a place (`$top@0`) has its color from the build
    /// (`Compiler::ref_stop`), and keeps that one when the theme changes.
    ///
    /// Returns `None` for an entry that is no color.
    pub(crate) fn stop(&self, page: &Page, entry: Value) -> Option<(Color_Straight_Srgb_4xU8_RGBA, Option<f32>)> {
        match shown_for_key(page, self.variant, entry, PropKey::Stops) {
            Value::VStop { color, pos } => Some((color, pos)),
            Value::VColor(color) => Some((color, None)),
            _ => None,
        }
    }

    /// The rectangle of its picture an Image or a `Surface draw=picture`
    /// shows, from its file's `window=[left, top, width, height]` or a code
    /// write, in the picture's pixels.
    ///
    /// Needed by the draw and the layout, which must agree: the draw maps
    /// this rectangle onto the box, and the layout gives `aspect=natural`
    /// and `hug` its shape.
    ///
    /// Returns `None` for the whole picture.
    pub(crate) fn window(&self, page: &Page, node: impl NodeName) -> Option<[f32; 4]> {
        let v: Value = self.prop(page, node, PropKey::Window)?;
        // Four numbers into a fixed array: the draw reads this for every
        // shown Image every frame, so no heap list.
        let mut nums: [f32; 4] = [0.0; 4];
        let mut count: usize = 0;
        for x in page.list(v) {
            if let Value::VNum(n) = x {
                if count < 4 {
                    nums[count] = *n;
                }
                count += 1;
            }
        }
        (count == 4).then_some(nums)
    }

    /// A Slider value the way the control shows it: snapped to `step`
    /// from `min` and clamped. One quantizer for every writer — the file's
    /// `value=`, a code write and the finger all land on a step.
    pub fn snap_slider(&self, page: &Page, node: NodeId, v: f32) -> f32 {
        let min = self.num(page, node, PropKey::Min).unwrap_or(0.0);
        let max = self.num(page, node, PropKey::Max).unwrap_or(100.0);
        // Default 1: a fresh Godot Range steps by whole numbers
        // (GPAR92); `step=0` written in the file turns snapping off.
        let step = self.num(page, node, PropKey::Step).unwrap_or(1.0);
        let v = if step > 0.0 { min + ((v - min) / step).round() * step } else { v };
        v.clamp(min.min(max), max.max(min))
    }

    /// The Slider's shown value (`value=` or the last write, quantized).
    pub fn slider_value(&self, page: &Page, node: NodeId) -> f32 {
        let min = self.num(page, node, PropKey::Min).unwrap_or(0.0);
        self.snap_slider(page, node, self.num(page, node, PropKey::Value).unwrap_or(min))
    }

    #[inline]
    pub(crate) fn num(&self, page: &Page, node: impl NodeName, key: PropKey) -> Option<f32> {
        self.num_by_id(page, node.node(), key)
    }

    /// A property of `node` as its key's type:
    /// `res.get(page, node, prop::OPACITY)` is an `Option<f32>`,
    /// `res.get(page, node, prop::HALIGN)` an `Option<Halign>`.
    ///
    /// Returns `None` when nothing wrote the property, and when what is
    /// stored is not of the type (`width=fill` read through a key of
    /// lengths).
    #[inline]
    pub fn get<T: crate::prop::PropValue>(&self, page: &Page, node: impl NodeName, key: crate::prop::Key<T>) -> Option<T> {
        T::read(self, page, node.node(), key.key())
    }

    /// A length property of `node` (`PropKey::is_length`), as epx.
    ///
    /// Returns `None` for a key that holds no length, and for a length
    /// key that holds a word (`width=fill`).
    #[inline]
    pub(crate) fn length(&self, page: &Page, node: impl NodeName, key: PropKey) -> Option<Epx> {
        self.prop_by_id(page, node.node(), key)?.as_len()
    }

    /// What `num` does, by the id of the node.
    fn num_by_id(&self, page: &Page, node: NodeId, key: PropKey) -> Option<f32> {
        match self.prop_as_written(page, node, key)? {
            Value::VNum(n) => Some(n),
            _ => None,
        }
    }

    #[inline]
    pub(crate) fn ident<'p>(&self, page: &'p Page, node: impl NodeName, key: PropKey) -> Option<&'p str> {
        self.ident_by_id(page, node.node(), key)
    }

    /// The place of `node`'s word in `key`'s closed set (`halign=right`
    /// is 2).
    ///
    /// Needed as the one read behind every word enum: the stored number
    /// is compared as it is, and a word kept as a text of its page (the
    /// rare form) is looked up in a function of its own, so this read
    /// stays a call and a compare where it is folded in.
    ///
    /// Returns `None` when nothing wrote the property, and for a word
    /// that is not of the set.
    #[inline]
    pub(crate) fn word_place_by_id(&self, page: &Page, node: NodeId, key: PropKey) -> Option<u8> {
        match self.prop_as_written(page, node, key)? {
            Value::VWord(place) => Some(place),
            other => crate::prop::place_of_page_word(other, page, key),
        }
    }

    /// What `ident` does, by the id of the node.
    fn ident_by_id<'p>(&self, page: &'p Page, node: NodeId, key: PropKey) -> Option<&'p str> {
        self.prop_as_written(page, node, key)?.word(page, key)
    }

    #[inline]
    pub(crate) fn bool(&self, page: &Page, node: impl NodeName, key: PropKey) -> Option<bool> {
        self.bool_by_id(page, node.node(), key)
    }

    /// What `bool` does, by the id of the node.
    fn bool_by_id(&self, page: &Page, node: NodeId, key: PropKey) -> Option<bool> {
        match self.prop_as_written(page, node, key)? {
            Value::VBool(b) => Some(b),
            _ => None,
        }
    }

    /// The font key `node`'s text is drawn in: its own `font=`, else the
    /// nearest ancestor's, else the kind default (`theme { font = … }`),
    /// with the node's own `bold=` and `italic=` as a style ending on
    /// the key (`Page::styled_font`).
    pub fn font(&self, page: &Page, node: NodeId) -> Option<StrId> {
        let font: Option<StrId> = self.plain_font(page, node);
        // A box whose file writes neither word, on a page code wrote
        // neither on, with no family to pick a file of: no look at the
        // two words.
        if page.nodes[node].text_styles == 0 && !self.is_text_styled_by_code && page.font_family_rows.is_empty() {
            return font;
        }
        self.font_in_look(page, node, font, self.font_weight(page, node), self.is_italic(page, node))
    }

    /// The font key `node`'s text is drawn in while its `font_weight=` is
    /// `weight` and its `italic=` is `is_italic`. `font`: what its `font=`
    /// holds, a file or a family (`plain_font`).
    ///
    /// Needed as the one way from a look to a key: the layout measures the
    /// looks a `when` can turn a text to (`fonts_of_looks`), and each has to
    /// be the key that look is drawn in.
    fn font_in_look(&self, page: &Page, node: NodeId, font: Option<StrId>, weight: Option<FontWeight>, is_italic: bool) -> Option<StrId> {
        let (written_font, is_asked_italic): (Option<StrId>, bool) = (font, is_italic);
        let (font, is_bold, is_italic): (Option<StrId>, bool, bool) = page.font_look(font, weight, is_italic);
        let rooms: u8 = page.nodes[node].text_styles & (Node::BOLD_ROOM | Node::ITALIC_ROOM);
        let styled: Option<StrId> = if is_bold || is_italic { page.styled_font(font.unwrap_or(NO_STR), is_bold, is_italic).or(font) } else { font };
        if rooms == 0 {
            return styled;
        }
        let lines: Option<StrId> = match written_font.filter(|font| page.is_font_family(*font)) {
            Some(family) => self.family_lines_font(page, node, styled.unwrap_or(NO_STR), family, weight, is_asked_italic),
            None => self.lines_font(page, node, font, (is_bold, is_italic), rooms),
        };
        lines.or(styled)
    }

    /// `lines_font` for a text of a `font_family`, whose bolder look is
    /// another file: `shown`, the font key it shows in at `weight` and
    /// `is_italic`, with that look's line ends.
    #[cold]
    #[inline(never)]
    fn family_lines_font(&self, page: &Page, node: NodeId, shown: StrId, family: StrId, weight: Option<FontWeight>, is_italic: bool) -> Option<StrId> {
        if self.bool_by_id(page, node, PropKey::Wrap) != Some(true) {
            return None;
        }
        let (file, is_bold, is_italic): (Option<StrId>, bool, bool) = self.lines_look_of_family(page, node, family, weight, is_italic);
        page.family_lines_font(shown, page.styled_font(file.unwrap_or(NO_STR), is_bold, is_italic)?)
    }

    /// The look whose line ends `node`'s text takes, and whose room its words
    /// keep: (its weight, italic). The heaviest of the weights its `when`s turn
    /// it to, the one with no `when` on and `weight`, the one shown; not italic
    /// when a `when` can turn it italic. So it is one look, whichever shows
    /// (`Page::lines_look`).
    ///
    /// Needed by a Label, its bold and italic words, and a `Run` of its
    /// sentence alike: a word stays in its place only when all mean one look.
    fn weight_of_lines_look(&self, page: &Page, node: NodeId, weight: Option<FontWeight>, is_italic: bool) -> (Option<FontWeight>, bool) {
        let rooms: u8 = page.nodes[node].text_styles;
        let heaviest: Option<FontWeight> = if rooms & Node::BOLD_ROOM != 0 { self.weights_of_looks(page, node).chain([weight]).map(|weight| weight.unwrap_or(FontWeight::REGULAR)).max() } else { weight };
        (heaviest, is_italic && rooms & Node::ITALIC_ROOM == 0)
    }

    /// `weight_of_lines_look` in `family`: (the file, bold, italic), as
    /// `Page::font_look` answers.
    fn lines_look_of_family(&self, page: &Page, node: NodeId, family: StrId, weight: Option<FontWeight>, is_italic: bool) -> (Option<StrId>, bool, bool) {
        let (weight, is_italic): (Option<FontWeight>, bool) = self.weight_of_lines_look(page, node, weight, is_italic);
        page.font_look(Some(family), weight, is_italic)
    }

    /// The `font_weight=` of `node` with no `when` on, its own or the nearest
    /// above it, then each that a `when` of its file writes. `None` for none
    /// written.
    fn weights_of_looks<'a>(&'a self, page: &'a Page, node: NodeId) -> impl Iterator<Item = Option<FontWeight>> + 'a {
        let at_rest: Option<Value> = page.prop(node, PropKey::FontWeight).map(|value| shown_for_key(page, self.variant, value, PropKey::FontWeight)).or_else(|| self.inherited_above(page, node, PropKey::FontWeight));
        std::iter::once(at_rest.and_then(weight_of)).chain(self.words_of_whens(page, node, PropKey::FontWeight).map(weight_of))
    }

    /// The key a wrapped text of `node` is drawn in when its lines end
    /// as another look's do (`Page::lines_look`): `font`, the node's
    /// plain key, in the look `shown`, with that look's lines ending.
    ///
    /// Needed so a wrapped text that a `when` turns bold keeps every
    /// word on its line: each look ends its lines where the widest one
    /// does.
    ///
    /// Returns `None` for a text with `wrap` off, which has no line to
    /// end, and for a text shown in the look its lines are taken from.
    #[cold]
    #[inline(never)]
    fn lines_font(&self, page: &Page, node: NodeId, font: Option<StrId>, shown: (bool, bool), rooms: u8) -> Option<StrId> {
        if self.bool_by_id(page, node, PropKey::Wrap) != Some(true) {
            return None;
        }
        page.lines_font(font.unwrap_or(NO_STR), shown, Page::lines_look(shown, rooms)?)
    }

    /// `font` with no style from the node's `bold=` and `italic=`.
    fn plain_font(&self, page: &Page, node: NodeId) -> Option<StrId> {
        match self.inherited(page, node, PropKey::Font) {
            Some(Value::VText { text, .. }) => Some(text),
            Some(Value::VIdent(id)) => Some(id),
            _ => None,
        }
    }

    /// True while `node`'s own `italic=` is on: the word is not taken from a
    /// box above it.
    fn is_italic(&self, page: &Page, node: NodeId) -> bool {
        self.bool_by_id(page, node, PropKey::Italic) == Some(true)
    }

    /// `font_weight=` of `node`, its own or the nearest above it
    /// (`inherited`); `None` when none is written.
    fn font_weight(&self, page: &Page, node: NodeId) -> Option<FontWeight> {
        self.inherited(page, node, PropKey::FontWeight).and_then(weight_of)
    }

    /// The font key of each look `node`'s text has: the one with no `when`
    /// on, and each that a `when` of its file turns it to (`font_weight=`,
    /// `italic=`), in every pairing of the two words.
    ///
    /// Needed by the layout, which gives a text that a `when` can turn bold
    /// the room of its widest look (`Node::BOLD_ROOM`): a picked tab then
    /// pushes no tab. In a `font_family` a bolder look is another file, with
    /// other letters.
    ///
    /// Gotcha: a look comes more than once when two `when`s write the same
    /// weight, and the look shown now is among them. A weight that code
    /// wrote is not.
    pub(crate) fn fonts_of_looks<'a>(&'a self, page: &'a Page, node: NodeId) -> impl Iterator<Item = Option<StrId>> + 'a {
        let font: Option<StrId> = self.plain_font(page, node);
        let italic: Option<Value> = page.prop(node, PropKey::Italic).or_else(|| page.kind_default(page.nodes[node].themed_kind(), PropKey::Italic, self.variant)).map(|value| shown_for_key(page, self.variant, value, PropKey::Italic));
        self.weights_of_looks(page, node).flat_map(move |weight| {
            let italics = std::iter::once(italic).chain(self.words_of_whens(page, node, PropKey::Italic).map(Some));
            italics.map(move |italic| self.font_in_look(page, node, font, weight, italic == Some(Value::VBool(true))))
        })
    }

    /// What each `when` of `node` writes for `key`, in the shown variant,
    /// whether the `when` is on or not.
    fn words_of_whens<'a>(&'a self, page: &'a Page, node: NodeId, key: PropKey) -> impl Iterator<Item = Value> + 'a {
        let (first, count): (u32, u32) = page.nodes[node].whens;
        let whens: &[When] = &page.whens[first as usize..(first + count) as usize];
        let words = whens.iter().flat_map(|when| &page.props[when.props.0 as usize..(when.props.0 + when.props.1) as usize]);
        words.filter(move |word| word.key == key).map(move |word| shown_for_key(page, self.variant, word.value, key))
    }

    /// A text default that flows down the tree: the node's own value,
    /// else the nearest ancestor's, else the kind default (`theme {
    /// font_size = … }`, kept on Label).
    ///
    /// Needed so `theme font_size=$x` inside a block reaches every Label
    /// under it (the shipped addon's theme propagation) — without the
    /// walk it lands on the block alone and the Labels draw at the 15
    /// default.
    fn inherited(&self, page: &Page, node: NodeId, key: PropKey) -> Option<Value> {
        self.written_from(page, node, key).or_else(|| self.kind_default_of(page, node, key))
    }

    /// What `node` shows for an inherited word when it writes none of its
    /// own: the word of the nearest box above it, else its kind's default.
    ///
    /// Needed for the value a timed rule slides from and back to: with the
    /// node's own word in force (`when held font_color=…`), `inherited`
    /// answers that word, and a slide from it to itself is no slide.
    fn inherited_above(&self, page: &Page, node: NodeId, key: PropKey) -> Option<Value> {
        let parent = self.placed_parent(page, node);
        let above = if parent == NO_NODE { None } else { self.written_from(page, parent, key) };
        above.or_else(|| self.kind_default_of(page, node, key))
    }

    /// `key` as `from` or the nearest box above it writes it.
    fn written_from(&self, page: &Page, from: NodeId, key: PropKey) -> Option<Value> {
        #[cfg(test)]
        note_key_read(key);
        let mut n = from;
        loop {
            let own = self.override_of(n, key).or_else(|| page.prop(n, key));
            if let Some(v) = own {
                return Some(shown_for_key(page, self.variant, v, key));
            }
            // Placed: a seated Label takes its host's font words, the
            // way the addon's theme propagation follows the live tree.
            let parent = self.placed_parent(page, n);
            if parent == NO_NODE {
                return None;
            }
            n = parent;
        }
    }

    /// The theme's default of `key` for `node`'s kind (a `theme { }`
    /// block's defaults are kept on Label too).
    fn kind_default_of(&self, page: &Page, node: NodeId, key: PropKey) -> Option<Value> {
        page.kind_default(page.nodes[node].themed_kind(), key, self.variant).or_else(|| page.kind_default(Kind::Label, key, self.variant)).map(|v| shown_for_key(page, self.variant, v, key))
    }

    /// `font_size=`: own, inherited, or the kind default, at `node`'s zoom.
    pub fn font_size(&self, page: &Page, node: NodeId) -> Option<Epx> {
        Some(self.zoomed(node, self.font_size_as_written(page, node)?))
    }

    /// `font_size`, whatever zoom `node` shows at.
    pub(crate) fn font_size_as_written(&self, page: &Page, node: NodeId) -> Option<Epx> {
        self.inherited(page, node, PropKey::FontSize)?.as_len()
    }

    /// `font_size`, or gogo's own size of a text where nothing writes one.
    pub(crate) fn text_size(&self, page: &Page, node: NodeId) -> Epx {
        self.font_size(page, node).unwrap_or_else(|| self.zoomed(node, crate::layout::DEFAULT_FONT_SIZE))
    }

    /// A Label's `letter_spacing=`, in epx as it is drawn: `length`
    /// has a Zoom's scale in it. `None`: none written, or zero.
    ///
    /// One read for a Label alone: no other kind takes the word. And
    /// none on a page that writes the word nowhere, as `brightness`:
    /// layout and the draw walk ask for every Label, and almost no page
    /// writes it.
    #[inline]
    pub(crate) fn letter_spacing(&self, page: &Page, node: NodeId) -> Option<Epx> {
        if !self.page_writes_letter_spacing && !self.tail_writes_letter_spacing {
            return None;
        }
        if page.nodes[node].kind != Kind::Label {
            return None;
        }
        self.length(page, node, PropKey::LetterSpacing).filter(|spacing| *spacing != Epx::ZERO)
    }

    /// `font_color=`: own, inherited, or the kind default.
    pub fn font_color(&self, page: &Page, node: NodeId) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        match self.inherited(page, node, PropKey::FontColor)? {
            Value::VColor(c) => Some(c),
            _ => None,
        }
    }

    /// `visibility=gone` — out of layout. An `automatic=presence` slot
    /// whose state is off is gone too.
    #[inline]
    pub fn gone(&self, page: &Page, node: impl NodeName) -> bool {
        self.gone_by_id(page, node.node())
    }

    /// What `gone` does, by the id of the node.
    fn gone_by_id(&self, page: &Page, node: NodeId) -> bool {
        // A keyed repeat's template never shows — only its clones do; nor
        // does a task's Check template.
        if page.repeats.iter().any(|r| r.template == node) || page.task_templates.contains(&node) {
            return true;
        }
        // An ad's box takes no room while program shows no ads.
        if !self.shows_ads && page.nodes[node].kind == Kind::AdBanner {
            return true;
        }
        // Mid deferred hide (GP19): the `when` or the presence state
        // already says gone but the `on:hide` anim still plays — the node
        // stays until it finishes. Asked BEFORE the presence state, so a
        // presence slot leaves the way every other node does.
        if self.hiding.contains(&node) {
            return false;
        }
        if let Auto::Presence(baked) = page.nodes[node].auto {
            // GP33: the mark exists iff its driving state holds — live,
            // through `set_custom` on the control root.
            let on = self.presence.iter().find(|(n, _)| *n == node).map(|(_, b)| *b).unwrap_or(baked);
            if !on {
                return true;
            }
        }
        Visibility::read(self, page, node, PropKey::Visibility) == Some(Visibility::Gone)
    }

    /// The parent `n` is LAID OUT and DRAWN under: its seat host while a
    /// `when … n.seat = name` holds, else the parent that wrote it
    /// (`Page::declared_parent`).
    ///
    /// Why a named accessor: a running page has two trees — the declared
    /// tree (the file's nesting) and this placed tree (after seat moves).
    /// Layout and paint follow the placed one, so a walk that reads the
    /// parent field bare picks the declared tree by accident, and a
    /// seated button's taps, focus and clips then follow a parent it no
    /// longer sits in (todo-bugs B25). Every walk names its tree: hit,
    /// clip, focus, hover, scroll ancestor, disabled, presence, entrances,
    /// inherited props and moved rects want this one.
    #[inline]
    pub fn placed_parent(&self, page: &Page, n: impl NodeName) -> NodeId {
        self.placed_parent_by_id(page, n.node())
    }

    /// What `placed_parent` does, by the id of the node.
    fn placed_parent_by_id(&self, page: &Page, n: NodeId) -> NodeId {
        placed_parent_in(&self.seat, page, n)
    }

    /// Whether `node` is `ancestor` or sits anywhere under it in the
    /// PLACED tree (`placed_parent`); the declared one is
    /// `Page::is_under`. `NO_NODE` is under nothing.
    #[inline]
    pub fn placed_is_under(&self, page: &Page, node: impl NodeName, ancestor: impl NodeName) -> bool {
        self.placed_is_under_by_id(page, node.node(), ancestor.node())
    }

    /// What `placed_is_under` does, by the id of the node.
    fn placed_is_under_by_id(&self, page: &Page, node: NodeId, ancestor: NodeId) -> bool {
        let mut n: NodeId = node;
        loop {
            if n == ancestor {
                return true;
            }
            if n == NO_NODE || n.index() >= page.nodes.len() {
                return false;
            }
            n = self.placed_parent(page, n);
        }
    }

    /// The nodes laid out and drawn under `id`: its own children that no
    /// `when` seated elsewhere, plus whoever is seated here.
    pub fn children(&self, page: &Page, id: NodeId) -> Children<'_> {
        let _ = page; // the tree was built from it; kept so every caller reads the same
        self.tree.children(id)
    }

    /// `children` in PAINT order: siblings sorted by their raise (stable,
    /// so equal raises keep the file's order). Draw and hit use this;
    /// layout keeps the file's order.
    pub fn paint_children(&self, page: &Page, id: NodeId) -> Children<'_> {
        let _ = page;
        self.tree.paint_children(id)
    }

    /// `visibility=space_only` — laid out (the slot holds), not drawn,
    /// no input.
    #[inline]
    pub fn hidden(&self, page: &Page, node: impl NodeName) -> bool {
        self.hidden_by_id(page, node.node())
    }

    /// What `hidden` does, by the id of the node.
    fn hidden_by_id(&self, page: &Page, node: NodeId) -> bool {
        !self.hiding.contains(&node) && Visibility::read(self, page, node, PropKey::Visibility) == Some(Visibility::SpaceOnly)
    }
}

/// Follows `$refs` through the theme (variant first, then defaults) and
/// applies a ref's alpha (`alpha($a, 0.3)`) to the color it lands on.
/// The first alpha met is the slot's own and it is the one that counts:
/// it replaces the alpha of the value it is written on, so
/// `alpha($a, 0.3)` over `$a = alpha($b, 0.5)` draws 0.3 (decided
/// 2026-08-31, E6). GPAR31 had this the other way
/// round — the theme's number drew, under a clean build.
pub fn deref(page: &Page, variant: StrId, v: Value) -> Value {
    let mut v = v;
    let mut opacity: Option<f32> = None;
    for _ in 0..8 {
        match v {
            Value::VRef { name, opacity: o } => {
                if opacity.is_none() {
                    opacity = o;
                }
                match page.theme_value(name, variant) {
                    Some(next) => v = next,
                    None => return v,
                }
            }
            _ => break,
        }
    }
    // A variant-flipping word collapses to the half the active variant
    // reads: `dark` takes the dark half, anything else the light one.
    if let Value::VColorPair { light, dark } = v {
        v = Value::VColor(if page.str(variant) == "dark" { dark } else { light });
    }
    // The accent: the one code picked, at the alpha of this use, else the
    // file's.
    if let Value::VAccent { light, dark, is_faded } = v {
        v = Value::VColor(match page.accent {
            Some(picked) if is_faded => picked.with_opacity(f32::from(light.0[3]) / 255.0),
            Some(picked) => picked,
            None if page.str(variant) == "dark" => dark,
            None => light,
        });
    }
    match (v, opacity) {
        (Value::VColor(c), Some(o)) => Value::VColor(c.with_opacity(o)),
        _ => v,
    }
}

/// A value as written for `key`, as the property shows it: a `$ref`
/// followed through the theme, a color pair as the active variant's half.
///
/// Needed because a theme entry names no property (`$gap = 8`), so its
/// number is plain until a property reads it: a length key turns it into
/// a length here.
///
/// Only a `$ref` and a color pair pay for `deref`: any other value was
/// compiled for its key and is shown as it is. This read runs for every
/// node in every layout and draw.
#[inline]
pub(crate) fn shown_for_key(page: &Page, variant: StrId, raw: Value, key: PropKey) -> Value {
    match raw {
        Value::VRef { .. } => deref(page, variant, raw).for_key(key),
        Value::VColorPair { .. } | Value::VAccent { .. } => deref(page, variant, raw),
        _ => raw,
    }
}

/// The `when` ladder plus the anim layer on top (see `compose_anim`),
/// built from scratch — no tweens, no visibility triggers, nothing kept.
/// For code that holds `&Runtime` only (tests, `draw` self-checks); a
/// frame takes `Runtime::resolve_retained`.
pub fn resolve(page: &Page, rt: &Runtime) -> Resolved {
    let mut r: Resolved = resolve_as_written(page, rt);
    r.zoom = crate::zoom::fresh(page, &r, &rt.zooms, &rt.writes);
    r
}

/// `resolve` with each length as it is written, whatever zoom it shows at.
///
/// Needed by a play, which writes the lengths it reads: read at a zoom, they
/// would be multiplied twice.
fn resolve_as_written(page: &Page, rt: &Runtime) -> Resolved {
    let mut r = resolve_ladder(page, rt);
    let mut touched: Vec<NodeId> = Vec::new();
    compose_anim(page, rt, &mut r, &mut touched);
    rt.show_windows(&mut r);
    r.tree.build(page, &r.seat, &r.host_seats, &r.repeat_rows, &rt.text_placed, &r.raised);
    r
}

/// The most tasks of a Document's text that get a Check
/// (docs/todo-richtext.md RT25): a task past them shows the box gogo
/// draws.
///
/// Needed as a bound: a Document's Checks are made before the resolve,
/// one for each task, whether its block shows or not. 1024 Checks are a
/// few hundred KB.
#[cfg(feature = "markdown")]
pub(crate) const DOCUMENT_TASK_CHECKS: usize = 1024;

/// One property, one writer (decided 2026-08-30): an anim that owns a
/// channel — playing, or a finished one whose end pose still stands — is
/// the top of the ladder for that channel. Motion channels land in
/// `Resolved::motion` over the `when` responses; `opacity` and `color.a`
/// land as the LAST override, so `Resolved::num`/`color` answer with the
/// anim's value like any other writer. Nothing multiplies. Every node
/// written is listed in `touched` (the retained resolve puts them back
/// to their ladder look next frame).
fn compose_anim(page: &Page, rt: &Runtime, r: &mut Resolved, touched: &mut Vec<NodeId>) {
    let mut apply = |node: NodeId, channel: Channel, v: f32| {
        // Host draws these itself, with the anim's value
        // (`Runtime::root_pose`). In the look the lane is at rest while
        // an anim has it: the anim's value replaces what a file or code
        // wrote there, and host lays it over the page's picture, so the
        // written value must not be in that picture too. A lane written
        // at rest, as a sliding page's root has it, is left alone: its
        // slide changes no node's look.
        let v: f32 = if rt.is_root_pose_lane(node, channel) {
            let at_rest: f32 = Motion::IDENTITY.get(channel);
            let written: f32 = match channel {
                Channel::Opacity => r.num(page, node, PropKey::Opacity).unwrap_or(at_rest),
                _ => r.motion[node].get(channel),
            };
            if written == at_rest {
                return;
            }
            at_rest
        } else {
            v
        };
        match channel {
            Channel::Opacity => r.push_override(node, Prop { key: PropKey::Opacity, value: Value::VNum(v) }),
            Channel::Brightness => r.push_override(node, Prop { key: PropKey::Brightness, value: Value::VNum(v) }),
            Channel::ColorA => r.push_override(node, Prop { key: PropKey::ColorA, value: Value::VNum(v) }),
            Channel::RevealX => r.push_override(node, Prop { key: PropKey::RevealX, value: Value::VNum(v) }),
            Channel::RevealY => r.push_override(node, Prop { key: PropKey::RevealY, value: Value::VNum(v) }),
            _ => r.motion[node].set(channel, v),
        }
        r.anim_owned[node] |= channel.bit();
        touched.push(node);
    };
    for (node, channel, v) in &rt.held {
        apply(*node, *channel, *v);
    }
    for p in rt.players.iter().filter(|p| !p.stopped) {
        for (node, channel) in &p.owns {
            apply(*node, *channel, rt.motion[*node].get(*channel));
        }
    }
    // The `tap_pulse` turnstile: the swing angle on the node's `swing`
    // channel; the draw walk turns it into the 3D push about the left
    // edge (`Draw::SwingPush`).
    for p in &rt.pulses {
        apply(p.node, Channel::Swing, p.angle());
    }
    // A `press_tilt` box leans. One that an anim turns or scales now is
    // the anim's: the page that leaves takes the pressed tile with it.
    // So is one an ended anim holds away from rest, as a page under
    // another holds its items turned away. A lane held at rest is not:
    // a page's enter slot leaves each item's turn held at 0 when it
    // ends, and such an item stands as its file says.
    //
    // Written into the motion with no mark in `anim_owned`: a mark
    // there would have the page's camera take the lean for a turn of
    // the page's block.
    r.press_tilted.clear();
    for tilt in &rt.tilts {
        let lanes: [(Channel, f32); 4] = tilt.lanes();
        let is_an_anims = |channel: Channel| {
            rt.players.iter().any(|player| !player.stopped && player.owns.contains(&(tilt.node, channel))) || rt.held.iter().any(|held| held.0 == tilt.node && held.1 == channel && held.2 != Motion::IDENTITY.get(channel))
        };
        if tilt.node.index() < r.anim_owned.len() && !lanes.iter().any(|(channel, _)| is_an_anims(*channel)) {
            for (channel, v) in lanes {
                r.motion[tilt.node].set(channel, v);
            }
            touched.push(tilt.node);
            r.press_tilted.push(tilt.node);
        }
    }
    r.page_writes_brightness = rt.page_writes_brightness;
    r.page_writes_letter_spacing = rt.page_writes_letter_spacing;
    r.page_writes_outline_thickness = rt.page_writes_outline_thickness;
    // A node that a `page_transition` turns is seen by the page's
    // camera (`draw::seen_in_depth`).
    if !rt.page_slot_lanes.is_empty() {
        // One look at the page's block for the three.
        let transition: Option<&PageTransition> = rt.page_transition(page);
        r.page_item_pivot = transition.map_or(ItemPivot::Own, |transition| transition.item_pivot);
        r.page_field_of_view_deg = transition.map_or(crate::draw::SWING_FOV_DEG, |transition| rt.page_field_of_view_deg(transition));
        r.page_pivot_depth = transition.map_or(0.0, |transition| transition.pivot_depth);
        r.page_hides_back_side = transition.is_some_and(|transition| transition.is_back_side_hidden);
        // Only a turn an anim holds now, which the loops above marked:
        // a slot that ended and put its lanes back turns nothing, and
        // its page may stay on screen (a shared item still flies).
        let turns: u16 = Channel::RotateX.bit() | Channel::RotateY.bit() | Channel::TranslateZ.bit();
        for (node, channel) in &rt.page_slot_lanes {
            // A box that leans under a press is no turn of the block,
            // though the slot's ended anim still holds its turn at 0.
            if matches!(channel, Channel::RotateX | Channel::RotateY | Channel::TranslateZ) && node.index() < r.anim_owned.len() && r.anim_owned[*node] & turns != 0 && !r.press_tilted.contains(node) {
                r.anim_owned[*node] |= crate::anim::PAGE_TURN_BIT;
                if rt.page_items_mirrored.contains(node) {
                    r.anim_owned[*node] |= crate::anim::PAGE_MIRROR_BIT;
                }
            }
        }
    }
    for (node, key, v) in &rt.held_props {
        apply_prop_lane(page, r, *node, *key, *v);
        touched.push(*node);
    }
    for p in rt.players.iter().filter(|p| !p.stopped) {
        for (node, key) in &p.owns_props {
            if let Some(v) = get_pval(&rt.prop_anim, *node, *key) {
                apply_prop_lane(page, r, *node, *key, v);
                touched.push(*node);
            }
        }
    }
}

/// Lands one prop lane's value as the LAST override (GP40) — the anim is
/// the top of the ladder for its lane, like the motion channels. An
/// alpha-only lane arrives as a `VNum` on a color key: the ladder's hue
/// with the anim's alpha, so a `when` can restyle the hue mid-play.
fn apply_prop_lane(page: &Page, r: &mut Resolved, node: NodeId, key: PropKey, v: Value) {
    // A size, a margin or a padding lives in the placement the layout
    // reads, not among the look's values: written there the box follows
    // the lane, the road a `transition card.width` tween takes.
    if key.is_placement() {
        apply_placement(&mut r.placement[node], page, Prop { key, value: v }, r.variant);
        r.anim_owned_props.push((node, key));
        return;
    }
    let value = match v {
        Value::VNum(a) if key.is_color() => match r.color(page, node, key) {
            Some(c) => Value::VColor(c.with_opacity(a)),
            // No declared color to fade: nothing to show.
            None => return,
        },
        v => v,
    };
    r.push_override(node, Prop { key, value });
    r.anim_owned_props.push((node, key));
}

impl Resolved {
    /// Does an anim own this channel on this node right now?
    #[inline]
    pub fn anim_owns(&self, node: impl NodeName, channel: Channel) -> bool {
        self.anim_owns_by_id(node.node(), channel)
    }

    /// What `anim_owns` does, by the id of the node.
    fn anim_owns_by_id(&self, node: NodeId, channel: Channel) -> bool {
        self.anim_owned.get(node.index()).is_some_and(|b| b & channel.bit() != 0)
    }

    /// Does an anim own this PROP lane (GP40) right now?
    #[inline]
    pub fn anim_owns_prop(&self, node: impl NodeName, key: PropKey) -> bool {
        self.anim_owns_prop_by_id(node.node(), key)
    }

    /// What `anim_owns_prop` does, by the id of the node.
    fn anim_owns_prop_by_id(&self, node: NodeId, key: PropKey) -> bool {
        self.anim_owned_props.contains(&(node, key))
    }

    /// An automatic slot's SHOWN fraction (GP33): the driver's value this
    /// frame, or the compile-baked rest where nothing drives it.
    pub fn auto_frac(&self, page: &Page, node: NodeId) -> f32 {
        if let Some((_, f)) = self.auto.iter().find(|(n, _)| *n == node) {
            return *f;
        }
        match page.nodes[node].auto {
            Auto::Length(f) | Auto::Position(f) | Auto::Arc { frac: f, .. } | Auto::Angle { frac: f, .. } => f,
            _ => 1.0,
        }
    }
}

/// One of the two `ladder_node`s.
type LadderNode = fn(&Page, &Runtime, NodeId, &mut Vec<(NodeId, Prop)>) -> Placement;

/// `ladder_node` for the theme variant in force, or for none.
///
/// Needed so a page with no variant in force pays nothing per node for
/// the `$value` sizes a variant reads again: the test is made once a
/// pass over the nodes, not once a node.
fn ladder_of(rt: &Runtime) -> LadderNode {
    if rt.variant == NO_STR { ladder_node::<false> } else { ladder_node::<true> }
}

fn resolve_ladder(page: &Page, rt: &Runtime) -> Resolved {
    let mut r = Resolved { anim_owned: vec![0; page.nodes.len()], anim_owned_props: Vec::new(), page_item_pivot: ItemPivot::Own, page_field_of_view_deg: crate::draw::SWING_FOV_DEG, page_pivot_depth: 0.0, page_hides_back_side: false, page_writes_brightness: rt.page_writes_brightness, tail_writes_brightness: false, page_writes_letter_spacing: rt.page_writes_letter_spacing, tail_writes_letter_spacing: false, page_writes_outline_thickness: rt.page_writes_outline_thickness, tail_writes_outline_thickness: false, press_tilted: Vec::new(), placement: Vec::with_capacity(page.nodes.len()), overrides: Vec::new(), override_span: Vec::with_capacity(page.nodes.len()), override_tail: 0, is_text_styled_by_code: rt.is_text_styled_by_code, is_touch_margin_written_by_code: rt.is_touch_margin_written_by_code, tail_newest: Vec::new(), tail_older: Vec::new(), variant: rt.variant, scroll: rt.scroll.clone(), safe: rt.safe, shows_ads: rt.shows_ads, motion: vec![Motion::IDENTITY; page.nodes.len()], seat: vec![NO_NODE; page.nodes.len()], states: rt.states.clone(), raised: rt.raised.clone(), locale: rt.locale.clone(), row_windows: Vec::new(), window_rows: Vec::new(), host_seats: rt.host_seats().copied().collect(), dock_bars: rt.dock_bars.clone(), repeat_rows: rt.pools.iter().map(|p| (p.repeat, p.live.iter().map(|s| p.slots[*s as usize]).collect())).collect(), tree: PlacedTree::default(), hiding: rt.players.iter().filter(|p| !p.stopped).filter_map(|p| match p.finish { Finish::HideWhen(n) => Some(n), _ => None }).collect(), auto: Vec::new(), presence: Vec::new(), knob: Vec::new(), bars: Vec::new(), caret: rt.caret, focused_link: rt.focused_link, selection: rt.selection, composed: rt.composed, sel_handles: rt.sel_handles, tap_places: Vec::new(), zoom: Default::default() };
    let ladder = ladder_of(rt);
    for i in 0..page.nodes.len() {
        let id = NodeId::from_index(i);
        let span_start: u32 = r.overrides.len() as u32;
        let placement: Placement = ladder(page, rt, id, &mut r.overrides);
        r.override_span.push((span_start, r.overrides.len() as u32 - span_start));
        r.placement.push(placement);
    }
    r.override_tail = r.overrides.len() as u32;
    r.start_tail(page.nodes.len());
    // Code writes win over states.
    for (id, p) in &rt.writes {
        if p.key.is_placement() {
            apply_placement(&mut r.placement[*id], page, *p, rt.variant);
        } else {
            r.push_override(*id, *p);
        }
    }
    if !page.box_labels.is_empty() {
        hide_unplaced(page, &mut r, &mut Vec::new());
    }
    if !page.splitters.is_empty() {
        hide_lone_bars(page, &mut r, &mut Vec::new());
    }
    // GP33: the driver — each control's live value maps onto its
    // automatic slots' shown fraction (a glide in flight shows its eased
    // value); a presence slot follows its custom state on the control.
    let mut auto: Vec<(NodeId, f32)> = Vec::new();
    for d in &page.drivers {
        if d.state != NO_STR {
            r.presence.push((d.node, rt.customs.contains(&(d.root, d.state))));
            continue;
        }
        let shown = if let Some(g) = rt.auto_glides.iter().find(|g| g.node == d.node) {
            g.shown
        } else if let Some(v) = r.num(page, d.root, PropKey::Value) {
            driver_fraction(page, &r, d, v)
        } else {
            rt.auto_rest.iter().find(|(n, _)| *n == d.node).map(|(_, f)| *f).unwrap_or_else(|| baked_frac(page, d.node))
        };
        auto.push((d.node, shown));
    }
    r.auto = auto;
    knobs_in_flight(rt, &mut r.knob);
    rt.scroll_bars.looks(&mut r.bars);
    fold_seats_and_motion(page, rt, &mut r);
    settle_seats(page, rt, &mut r, &mut Vec::new(), &mut Vec::new());
    r
}

/// One node through its `when` ladder: the declared placement with the
/// active `when`s' placement words applied is returned; their other
/// words are pushed onto `out` in the order they win. That order is the
/// order the compiler stored the node's `when`s in (lowest rank first;
/// within a rank a style's before the node's own, the later line last),
/// so nothing is collected or sorted here. The one per-node rule every
/// road shares — the from-scratch `resolve_ladder`, the retained full
/// fill and the retained patch.
///
/// A static node (B36-DES stage 1) keeps its declared placement and has
/// no `when` to scan: nothing pushed, nothing asked of the states.
///
/// `IN_VARIANT`: a theme variant is in force (`ladder_of` picks).
fn ladder_node<const IN_VARIANT: bool>(page: &Page, rt: &Runtime, id: NodeId, out: &mut Vec<(NodeId, Prop)>) -> Placement {
    let node = &page.nodes[id];
    let mut placement = node.placement;
    // A `$value` in a size word of the node's line (`height=$tall`), read
    // again in the theme variant in force: the build read the defaults.
    if IN_VARIANT {
        for p in &page.props[node.props.0 as usize..(node.props.0 + node.props.1) as usize] {
            if p.key.is_placement() && matches!(p.value, Value::VRef { .. }) {
                apply_placement(&mut placement, page, *p, rt.variant);
            }
        }
    }
    if rt.is_static(id) {
        return placement;
    }
    for w in &page.whens[node.whens.0 as usize..(node.whens.0 + node.whens.1) as usize] {
        if !rt.state_active(page, if w.of == NO_NODE { id } else { w.of }, w.state) {
            continue;
        }
        for p in &page.props[w.props.0 as usize..(w.props.0 + w.props.1) as usize] {
            if p.key.is_placement() {
                apply_placement(&mut placement, page, *p, rt.variant);
            } else {
                out.push((id, *p));
            }
        }
    }
    placement
}

/// One node's motion and seat from its ladder alone: the motion words
/// DECLARED on the node line are its resting transform (`Image
/// pickerImage rotate=90` — every box takes the motion words,
/// docs/gogo-design.md "Every box takes"; a declared `rotate=` once
/// compiled clean and drew flat, todo-bugs.md #1), then the node's
/// `when` entries on top, in ladder order. The tail (a code write of a
/// motion word or `seat`, a motion tween, the anim layer) is applied
/// after, by whoever holds the tail. A static node (B36-DES stage 1)
/// sits at home with no motion words of its own — the rule refuses a
/// node that declares any — so its props are not read.
fn ladder_motion_and_seat(page: &Page, rt: &Runtime, id: NodeId, entries: &[(NodeId, Prop)]) -> (Motion, NodeId) {
    let mut m = Motion::IDENTITY;
    let mut seat = NO_NODE;
    if !rt.is_static(id) {
        for p in page.node_props(id) {
            set_motion_word(&mut m, p.key, p.value);
        }
    }
    for (_, p) in entries {
        match p.key {
            PropKey::SeatOf => seat = seat_of(page, id, p.value),
            _ => set_motion_word(&mut m, p.key, p.value),
        }
    }
    (m, seat)
}

/// The seat a `seat = <name>` word names for `node`: `home` (or a
/// non-word) = the parent `node`'s line declares.
///
/// Needed because a seat written from code is checked nowhere else: a
/// file's `node.seat = name` is checked at build (G1016), a code write
/// takes any name. A name that is no declared seat, or a seat inside
/// `node`, stops a debug build with a message and leaves `node` at home
/// in a release build. A node seated inside itself never finishes laying
/// out.
fn seat_of(page: &Page, node: NodeId, value: Value) -> NodeId {
    let Value::VIdent(name) = value else { return NO_NODE };
    let word: &str = page.str(name);
    if word == "home" {
        return NO_NODE;
    }
    let Some(seat) = page.find(word).filter(|s| page.nodes[*s].kind == Kind::Seat) else {
        debug_assert!(false, "`{}.seat = {word}`: `{word}` is not a declared seat (a `seat {word}` line of the file)", page.str(page.nodes[node].name));
        return NO_NODE;
    };
    if page.is_under(seat, node) { // declared on purpose: the file's nesting, as G1016 reads it
        debug_assert!(false, "`{0}.seat = {word}`: seat `{word}` sits inside `{0}` — a node can't move into its own subtree", page.str(page.nodes[node].name));
        return NO_NODE;
    }
    seat
}

/// One occupant per seat: of the nodes sent to one seat, the one with the
/// strongest claim takes it and the others stay where their lines are.
///
/// Needed because an arrangement and a screen condition can each send a
/// node to the same seat and both hold at once (the build allows the
/// pair; one page of the first host needs it). Two nodes in one seat draw
/// on top of each other.
///
/// The strongest claim is the one the placement rule picks between two
/// `when` blocks on one node (`seat_claim_rank`): a code write, then the
/// block with more conditions, then the later line.
///
/// `Resolved::seat` is the table of what every node asks for and leaves as
/// the table of where every node sits; `outbid` takes each node kept at home
/// with the seat it asked for. `claims` is scratch.
fn settle_seats(page: &Page, rt: &Runtime, r: &mut Resolved, outbid: &mut Vec<(NodeId, NodeId)>, claims: &mut Vec<(NodeId, NodeId)>) {
    settle_seat_claims(page, rt, &mut r.seat, outbid, claims);
    // Every Popup sits on the page's root, after the root's own
    // children: drawn above the page, asked first for a finger, cut by
    // no node between it and the root (`crate::popup`). Written after
    // the claims are settled: the root is no seat, and any number of
    // Popups sit on it.
    //
    // One in a box that is gone stays there, and is gone with it: a row has
    // the bodies of every type, and shows one of them.
    for &popup in &page.popups {
        if popup.index() < r.seat.len() {
            let is_gone_with_its_box: bool = !r.gone(page, popup) && page.node_and_around(page.declared_parent(popup)).any(|around| r.gone(page, around));
            r.seat[popup] = if is_gone_with_its_box { NO_NODE } else { NodeId::new(0) };
        }
    }
    // So are a Dock's nodes, and a Toolbar's: any number sit in one box
    // of it.
    for &(host, node) in rt.host_seats() {
        r.seat[node] = host;
    }
}

/// What `settle_seats` does for the nodes a `when` or the code sent to a
/// `seat`.
fn settle_seat_claims(page: &Page, rt: &Runtime, seat: &mut [NodeId], outbid: &mut Vec<(NodeId, NodeId)>, claims: &mut Vec<(NodeId, NodeId)>) {
    claims.clear();
    // Read in blocks: most pages send no node to a seat, and a block
    // that holds none costs one compare.
    for (block, seats) in seat.chunks(crate::layout::FOLLOW_BLOCK_ENTRIES).enumerate() {
        let mut apart: u32 = 0;
        for s in seats {
            apart |= crate::layout::SameBits::bits_apart(s, &NO_NODE);
        }
        if apart == 0 {
            continue;
        }
        claims.extend(seats.iter().enumerate().filter(|(_, s)| **s != NO_NODE).map(|(at, s)| (*s, NodeId::from_index(block * crate::layout::FOLLOW_BLOCK_ENTRIES + at))));
    }
    if claims.len() < 2 {
        return;
    }
    claims.sort_unstable();
    let mut at: usize = 0;
    while at < claims.len() {
        let wanted: NodeId = claims[at].0;
        let end: usize = at + claims[at..].iter().take_while(|(s, _)| *s == wanted).count();
        if end - at > 1 {
            let winner: NodeId = claims[at..end].iter().map(|(_, node)| *node).max_by_key(|node| (seat_claim_rank(page, rt, *node), *node)).unwrap_or(NO_NODE);
            for (_, node) in &claims[at..end] {
                if *node != winner {
                    seat[*node] = NO_NODE;
                    outbid.push((*node, wanted));
                }
            }
        }
        at = end;
    }
}

/// How strongly `node` holds the seat it asks for, greater = stronger: a
/// code write above every `when` (the later write above an earlier one);
/// between `when` blocks the one with more conditions (`State::priority`),
/// then the later line.
fn seat_claim_rank(page: &Page, rt: &Runtime, node: NodeId) -> (u8, u32) {
    if let Some(at) = rt.writes.iter().rposition(|(id, p)| *id == node && p.key == PropKey::SeatOf) {
        return (u8::MAX, at as u32);
    }
    let n = &page.nodes[node];
    let mut rank: (u8, u32) = (0, 0);
    // The node's `when`s are stored weakest first, so the last active one
    // that names a seat is the one in force.
    for w in &page.whens[n.whens.0 as usize..(n.whens.0 + n.whens.1) as usize] {
        if rt.state_active(page, if w.of == NO_NODE { node } else { w.of }, w.state) && page.props[w.props.0 as usize..(w.props.0 + w.props.1) as usize].iter().any(|p| p.key == PropKey::SeatOf) {
            rank = (w.state.priority(), w.line);
        }
    }
    rank
}

/// The keys that are not props but placement facts: `x.seat = name`
/// re-parents for layout, the motion words set the draw transform.
/// Folds every node from its declared words and the whole override
/// list in order (the from-scratch road); the retained road keeps the
/// ladder half per node (`ladder_motion_and_seat`) and applies the tail
/// as it pushes it.
fn fold_seats_and_motion(page: &Page, rt: &Runtime, r: &mut Resolved) {
    r.seat[..page.nodes.len()].fill(NO_NODE);
    for id in page.node_ids() {
        if rt.is_static(id) {
            continue;
        }
        for p in page.node_props(id) {
            set_motion_word(&mut r.motion[id], p.key, p.value);
        }
    }
    for (id, p) in &r.overrides {
        match p.key {
            PropKey::SeatOf => r.seat[*id] = seat_of(page, *id, p.value),
            _ => set_motion_word(&mut r.motion[*id], p.key, p.value),
        }
    }
}

/// Writes one motion word's number into the node's transform; any other
/// key or a non-number is left alone.
fn set_motion_word(m: &mut Motion, key: PropKey, value: Value) {
    match (key, value) {
        (PropKey::Scale, Value::VNum(n)) => m.scale = [n, n],
        (PropKey::ScaleX, Value::VNum(n)) => m.scale[0] = n,
        (PropKey::ScaleY, Value::VNum(n)) => m.scale[1] = n,
        (PropKey::TranslateX, Value::VLen(length)) => m.translate.x = length,
        (PropKey::TranslateY, Value::VLen(length)) => m.translate.y = length,
        (PropKey::Rotate, Value::VNum(n)) => m.rotate = n,
        _ => {}
    }
}

/// A motion key's value when no response holds it: the identity.
/// The value a key SHOWS before anything writes it — the renderer's
/// resting look. Needed so a `when held background=` on an undecorated
/// Button TWEENS from its theme gray instead of popping (the shipped
/// capture reads the theme's resting stylebox; GPAR71); opacity rests
/// at 1.
fn kind_visual_default(page: &Page, r: &Resolved, node: NodeId, key: PropKey) -> Option<Value> {
    match key {
        PropKey::Opacity | PropKey::Brightness => Some(Value::VNum(1.0)),
        PropKey::Background if matches!(page.nodes[node].kind, Kind::Button | Kind::WindowButton | Kind::DropDown) => Some(Value::VColor(crate::draw::DEFAULT_BUTTON_BACKGROUND)),
        // The ink a text shows when its node wrote no `font_color`: the
        // one a box above it or the theme gives, else gogo's own. Needed
        // so a timed `when held font_color=…` slides from it and back to
        // it, where it used to change at once.
        PropKey::FontColor => match r.inherited_above(page, node, PropKey::FontColor) {
            Some(Value::VColor(ink)) => Some(Value::VColor(ink)),
            _ => Some(Value::VColor(crate::draw::DEFAULT_TEXT_COLOR)),
        },
        _ => None,
    }
}

fn motion_default(key: PropKey) -> Option<Value> {
    match key {
        PropKey::Scale | PropKey::ScaleX | PropKey::ScaleY => Some(Value::VNum(1.0)),
        PropKey::TranslateX | PropKey::TranslateY => Some(Value::VLen(Epx::ZERO)),
        PropKey::Rotate => Some(Value::VNum(0.0)),
        PropKey::RevealX | PropKey::RevealY => Some(Value::VNum(1.0)),
        _ => None,
    }
}

/// Writes a placement word that arrives while the page runs (a
/// view-level `when`, a code write, an anim line) into a node's placement,
/// with the reader a node's line is read by (`Placement::write`).
///
/// A value that reader cannot read can only come from code; the field
/// then holds the reader's fallback: no size, 0, no alignment.
fn apply_placement(p: &mut Placement, page: &Page, prop: Prop, variant: StrId) {
    let _ = p.write(page, prop, variant);
}

/// The keys a `transition` rule can move — and (GP40, user call) exactly
/// what the `anim` door may drive too: ONE list, two doors.
const ANIMATABLE: &[PropKey] = &[
    PropKey::Background,
    PropKey::Color,
    PropKey::BorderColor,
    PropKey::Opacity,
    PropKey::Brightness,
    PropKey::CornerRadius,
    PropKey::BorderThickness,
    PropKey::FontSize,
    PropKey::Width,
    PropKey::Height,
    PropKey::MinWidth,
    PropKey::MinHeight,
    PropKey::MarginLeft,
    PropKey::MarginTop,
    PropKey::MarginRight,
    PropKey::RevealX,
    PropKey::RevealY,
    PropKey::MarginBottom,
    PropKey::PaddingLeft,
    PropKey::PaddingTop,
    PropKey::PaddingRight,
    PropKey::PaddingBottom,
    PropKey::ColorA,
    PropKey::Scale,
    PropKey::ScaleX,
    PropKey::ScaleY,
    PropKey::TranslateX,
    PropKey::TranslateY,
    PropKey::Rotate,
    PropKey::FontColor,
    PropKey::Angle,
];

/// The `ANIMATABLE` list's length — the width of a `Before` row (one
/// slot per key) and of its owned-keys bitmask (`u64`, so at most 64).
const ANIMATABLE_COUNT: usize = ANIMATABLE.len();
const _: () = assert!(ANIMATABLE_COUNT <= 64, "the owned-keys mask is a u64");

/// May the anim door drive this key (GP40)? The `transition` list, plus
/// the live stop family — their numbers ride in the key, so the const
/// list can't carry them.
pub fn animatable(key: PropKey) -> bool {
    matches!(key, PropKey::StopColor(_) | PropKey::StopOffset(_)) || ANIMATABLE.contains(&key)
}

/// What a property rule compares: `node`'s `key` as the ladder and the
/// code writes leave it, before any slide. An unset margin or padding is
/// 0, so the first write to one slides from where the node sits.
fn standing_value(page: &Page, r: &Resolved, node: NodeId, key: PropKey) -> Option<Value> {
    if key.is_placement() {
        let edge: bool = matches!(key, PropKey::MarginLeft | PropKey::MarginTop | PropKey::MarginRight | PropKey::MarginBottom | PropKey::PaddingLeft | PropKey::PaddingTop | PropKey::PaddingRight | PropKey::PaddingBottom);
        placement_value(&r.placement[node.index()], key).or_else(|| edge.then_some(Value::VLen(Epx::ZERO)))
    } else {
        r.prop(page, node, key).or_else(|| motion_default(key)).or_else(|| kind_visual_default(page, r, node, key))
    }
}

/// A placement field as a prop value (`None` where the file did not speak).
fn placement_value(p: &Placement, key: PropKey) -> Option<Value> {
    let num = |length: Epx| Value::VLen(length);
    let len = |l: Len| match l {
        Len::Exact(n) => Some(num(n)),
        _ => None,
    };
    match key {
        PropKey::Width => len(p.width),
        PropKey::Height => len(p.height),
        PropKey::MinWidth => Some(num(p.min_width)),
        PropKey::MinHeight => Some(num(p.min_height)),
        PropKey::MarginLeft => p.margin[0].map(num),
        PropKey::MarginTop => p.margin[1].map(num),
        PropKey::MarginRight => p.margin[2].map(num),
        PropKey::MarginBottom => p.margin[3].map(num),
        PropKey::PaddingLeft => Some(num(p.padding[0])),
        PropKey::PaddingTop => Some(num(p.padding[1])),
        PropKey::PaddingRight => Some(num(p.padding[2])),
        PropKey::PaddingBottom => Some(num(p.padding[3])),
        _ => None,
    }
}

/// An automatic slot's compile-baked rest fraction (GP33).
/// A driven slot's fraction for value `v`: over the control's LIVE
/// `min=`/`max=` when code wrote them on the root, else the contract's
/// baked numbers — the same rule the behavior reads (`live_behavior`).
/// Needed because the effect page's rows are pooled: one declared
/// control serves every filter's range, written at open. Colorize's
/// Saturation runs 0..1, and against the contract's baked 0..10 the
/// fill showed 7% at 70% (todo-bugs.md #6).
/// Fills `out` with the built-in Toggle knobs on their way
/// (`Resolved::knob`): the glides in flight whose node is a Toggle.
fn knobs_in_flight(rt: &Runtime, out: &mut Vec<(NodeId, f32)>) {
    out.clear();
    out.extend(rt.auto_glides.iter().filter(|g| rt.toggle.get(g.node.index()).copied().unwrap_or(false)).map(|g| (g.node, g.shown)));
}

/// The bare `transition` rule written on `node` (no `from -> to`), as
/// its duration and easing: a control's default feel.
fn bare_rule(page: &Page, node: NodeId) -> Option<(f32, Easing)> {
    let rule = page.transitions.iter().find(|t| t.node == node && t.from.is_none() && t.to.is_none())?;
    let easing = if rule.easing == NO_STR { Easing::LINEAR } else { Easing::parse(page.str(rule.easing)).unwrap_or(Easing::LINEAR) };
    Some((rule.duration, easing))
}

/// Records `f` as where the value-driven part `node` rests.
fn set_rest(rt: &mut Runtime, node: NodeId, f: f32) {
    match rt.auto_rest.iter_mut().find(|(n, _)| *n == node) {
        Some(e) => e.1 = f,
        None => rt.auto_rest.push((node, f)),
    }
}

/// Sends one value-driven part toward `target`, the fraction its
/// control's value asks for now. The part is `node`: an automatic slot,
/// or a built-in Toggle standing for its knob.
///
/// Needed so a value that changes in one step (a tap, a key, a code
/// write) moves its part over a few frames, while a part under a finger
/// stays under it.
///
/// - `held`, the finger is on the control: the part is at the target at
///   once and a glide in flight ends there.
/// - A glide in flight turns toward a target that moved, from where it
///   shows.
/// - A target that moved off the part's rest starts a glide by `feel`
///   (a duration over 0 and an easing); with no `feel` the part is at
///   the target at once.
///
/// `first` is the rest of a part this function has not seen before.
///
/// Returns the fraction the part shows this frame when the look does not
/// hold it yet: the target under a finger, and the rest on the frame a
/// glide starts.
fn steer_glide(rt: &mut Runtime, node: NodeId, target: f32, held: bool, first: f32, feel: impl FnOnce() -> Option<(f32, Easing)>) -> Option<f32> {
    if held {
        rt.auto_glides.retain(|g| g.node != node);
        set_rest(rt, node, target);
        return Some(target);
    }
    if let Some(g) = rt.auto_glides.iter_mut().find(|g| g.node == node) {
        if (g.to - target).abs() > 1e-6 {
            g.from = g.shown;
            g.to = target;
            g.elapsed = 0.0;
        }
        return None;
    }
    let rest: f32 = match rt.auto_rest.iter().find(|(n, _)| *n == node) {
        Some((_, f)) => *f,
        None => {
            rt.auto_rest.push((node, first));
            first
        }
    };
    if (target - rest).abs() <= 1e-6 {
        return None;
    }
    match feel().filter(|(duration, _)| *duration > 0.0 && rt.plays_other_anims()) {
        Some((duration, easing)) => {
            rt.auto_glides.push(AutoGlide { node, from: rest, to: target, elapsed: 0.0, duration, easing, shown: rest });
            Some(rest)
        }
        None => {
            set_rest(rt, node, target);
            None
        }
    }
}

fn driver_fraction(page: &Page, r: &Resolved, d: &crate::page::AutoDriver, v: f32) -> f32 {
    let min = r.num(page, d.root, PropKey::Min).unwrap_or(d.min);
    let max = r.num(page, d.root, PropKey::Max).unwrap_or(d.max);
    d.fraction_of(v, min, max)
}

fn baked_frac(page: &Page, node: NodeId) -> f32 {
    match page.nodes[node].auto {
        Auto::Length(f) | Auto::Position(f) | Auto::Arc { frac: f, .. } | Auto::Angle { frac: f, .. } => f,
        _ => 0.0,
    }
}

/// The rule for a change on `node` (built-in state) or the view
/// (arrangements): exact pair > entering > leaving > bare. Going home with
/// no rule of its own mirrors the entering rule's timing, never its
/// `anim=`: an anim describes one journey, and played again on the way
/// back it would end at the far end.
fn find_rule(page: &Page, node: NodeId, from: Option<State>, to: Option<State>) -> Option<Transition> {
    // Needed so `transition base -> held` on a node matches a press: a
    // built-in flip comes in as from/to NOTHING (`None`), and `base` written
    // on a node rule means exactly that rest state (GPAR9). The view's
    // `base` is its own arrangement and never meets a `None` end.
    let rest = |x: Option<State>| x == Some(State::Arrangement(BASE)) && node != NO_NODE;
    let same = |a: Option<State>, b: Option<State>| match (a, b) {
        (Some(State::Arrangement(x)), Some(State::Arrangement(y))) => x == y,
        (a, None) if rest(a) => true,
        (None, b) if rest(b) => true,
        (a, b) => a == b,
    };
    // An entering rule to mirror: `any -> X` or `base -> X` (at the view
    // `base` is the home arrangement, on a node the rest state).
    let from_rest = |t: &Transition| t.from.is_none() || t.from == Some(State::Arrangement(BASE)) || t.from == Some(State::WidgetArrangement(BASE));
    let rules: Vec<&Transition> = page.transitions.iter().filter(|t| t.node == node).collect();
    let score = |t: &Transition| -> Option<u8> {
        match (t.from, t.to) {
            (Some(f), Some(tt)) => (same(Some(f), from) && same(Some(tt), to)).then_some(4),
            (None, Some(tt)) => same(Some(tt), to).then_some(3),
            (Some(f), None) => same(Some(f), from).then_some(2),
            (None, None) => Some(1),
        }
    };
    let best = rules.iter().filter_map(|t| score(t).map(|s| (s, **t))).max_by_key(|(s, _)| *s).map(|(_, t)| t);
    if best.is_none() {
        // Home (base) with no rule: mirror the entering rule of where we came from.
        if matches!(to, Some(State::Arrangement(BASE)) | Some(State::WidgetArrangement(BASE))) {
            return rules.iter().find(|t| from_rest(t) && same(t.to, from)).map(|t| Transition { anim: NO_STR, ..**t });
        }
        // Leaving a built-in state with no rule: mirror its entering rule
        // (`any -> held` or `base -> held`).
        if to.is_none() {
            return rules.iter().find(|t| from_rest(t) && same(t.to, from)).map(|t| Transition { anim: NO_STR, ..**t });
        }
    }
    best
}

/// `when_writes`, for a PROP lane (GP40): does the flip's `when` write
/// this very key?
fn when_writes_key(page: &Page, node: NodeId, key: PropKey, who: NodeId) -> bool {
    let n = &page.nodes[node];
    page.whens[n.whens.0 as usize..(n.whens.0 + n.whens.1) as usize].iter().any(|w| {
        let owner = if w.of == NO_NODE { node } else { w.of };
        // A control's arrangement flips on its root, as a state does.
        let node_state = matches!(w.state, State::Held | State::Hovered | State::Focused | State::FocusWithin | State::Selected | State::Opened | State::Leaf | State::Folded | State::MenuOpened | State::StateDisabled) || w.state.is_widget_arrangement();
        let flipped = if who == NO_NODE { !node_state } else { node_state && owner == who };
        flipped && page.props[w.props.0 as usize..(w.props.0 + w.props.1) as usize].iter().any(|p| p.key == key)
    })
}

/// Does a `when` on `node` for either end of an arrangement flip (`from`
/// or `to`) set `key`? Tells the own responses of a `go_instant` or
/// `go_in_instant` flip from other changes in the same frame.
///
/// `who` is `NO_NODE` for a flip of the page's arrangement, and the
/// instance's root for one of a control's: two instances of one widget
/// hold the same conditions, and only the one that flipped counts.
fn when_sets_key(page: &Page, node: NodeId, key: PropKey, who: NodeId, from: Option<State>, to: Option<State>) -> bool {
    let n = &page.nodes[node];
    page.whens[n.whens.0 as usize..(n.whens.0 + n.whens.1) as usize].iter().any(|w| (Some(w.state) == from || Some(w.state) == to) && (who == NO_NODE || w.of == who) && page.props[w.props.0 as usize..(w.props.0 + w.props.1) as usize].iter().any(|p| p.key == key))
}

/// Does a `when` on `node` that the flip on `who` (`NO_NODE` = the view:
/// an arrangement or screen word) turns on or off write `channel`?
fn when_writes(page: &Page, node: NodeId, channel: Channel, who: NodeId) -> bool {
    let n = &page.nodes[node];
    page.whens[n.whens.0 as usize..(n.whens.0 + n.whens.1) as usize].iter().any(|w| {
        let owner = if w.of == NO_NODE { node } else { w.of };
        // A control's arrangement flips on its root, as a state does.
        let node_state = matches!(w.state, State::Held | State::Hovered | State::Focused | State::FocusWithin | State::Selected | State::Opened | State::Leaf | State::Folded | State::MenuOpened | State::StateDisabled) || w.state.is_widget_arrangement();
        let flipped = if who == NO_NODE { !node_state } else { node_state && owner == who };
        flipped && page.props[w.props.0 as usize..(w.props.0 + w.props.1) as usize].iter().any(|p| Channel::of_key(p.key).contains(&channel))
    })
}

/// `resolve` plus motion: starts tweens for the state changes since the
/// last call (where a `transition` rule times them) and overlays the
/// in-flight tween values. Call once per frame after `tick`. The
/// by-value door: runs `Runtime::resolve_retained` and hands back a copy
/// of the look — for tests and one-off reads; a host that resolves every
/// frame borrows `Runtime::resolved()` instead.
pub fn resolve_animated(page: &Page, rt: &mut Runtime) -> Resolved {
    rt.resolve_retained(page).clone()
}

/// May this resolve patch the retained look `r` in place? `false` = a
/// full rebuild. The one list of the fallbacks (B36-DES stage 2):
/// - the road is switched off (`debug_set_retained`);
/// - nothing has been resolved yet;
/// - the node count changed (`grow` under `set_items`/`set_count`, or
///   any table out of step with the page);
/// - the theme variant changed (every declared color re-derefs; the
///   static look table is rebuilt);
/// - the locale changed;
/// - code wrote a page value (`set_theme_text`): a `text=$name` Label
///   measures its new text;
/// - the static mask was switched.
///
/// Everything else — a state, custom-state, arrangement or screen flip,
/// a code write or its clearing, a tick — is found by diffing the
/// runtime against what the last resolve saw (`gather_reach`).
fn full_rebuild_needed(rt: &Runtime, r: &Resolved, n: usize) -> bool {
    let t = &rt.retained;
    let same_locale: bool = match (&r.locale, &rt.locale) {
        (None, None) => true,
        (Some(a), Some(b)) => Arc::ptr_eq(a, b),
        _ => false,
    };
    !t.on || !t.valid || r.placement.len() != n || r.override_span.len() != n || r.states.len() != n || t.ladder_placement.len() != n || t.watchers.by_owner.len() != n || r.variant != rt.variant || !same_locale || t.seen_mask_on != rt.static_mask_on || t.seen_theme_writes != rt.theme_writes
}

/// Starts a player for each Image of `nodes` that says `is_playing=true` in
/// the look `r` and has none, and ends each whose Image says it no more: that
/// picture is at rest again.
///
/// `nodes`: every node whose look may differ from the last resolve's. A node
/// may be in it twice.
///
/// Needed because `is_playing=` is a value as any other: a `when`, a row's
/// field and code turn it on and off, and no event says so.
///
/// Gotcha: an `anim … for=` that plays on an Image whose `is_playing=` code
/// set has the picture's clock until it ends (the compiler refuses the two in
/// one file).
fn play_pictures(page: &Page, rt: &mut Runtime, r: &Resolved, nodes: impl Iterator<Item = NodeId>) {
    if !rt.has_image {
        return;
    }
    let is_playing = |node: NodeId| r.bool(page, node, PropKey::IsPlaying) == Some(true);
    rt.players.retain(|player| match player.picture {
        Some(picture) if player.anim == PLAYING_PICTURE_ANIM && !is_playing(picture.node) => {
            rt.prop_anim.retain(|(node, key, _)| (*node, *key) != (picture.node, PropKey::PictureTime));
            false
        }
        _ => true,
    });
    for node in nodes {
        let clock: (NodeId, PropKey) = (node, PropKey::PictureTime);
        if page.nodes[node].kind != Kind::Image || !is_playing(node) || page.is_in_template(node) || rt.players.iter().any(|player| !player.stopped && player.owns_props.contains(&clock)) {
            continue;
        }
        // Where an anim that is over left the picture.
        rt.held_props.retain(|(node, key, _)| (*node, *key) != clock);
        let mut player: Player = Player::of_playing_picture(PLAYING_PICTURE_ANIM, node, rt.spare_players.pop());
        if rt.plays_other_anims() && rt.picture_motion_ends.is_some() {
            let source: ImageKey = r.picture_of(page, node);
            let end: Option<MotionEnd> = rt.motion_end_of(source);
            player.start_picture(source, end, &mut rt.prop_anim);
        }
        rt.players.push(player);
    }
}

/// The retained resolve's body (`Runtime::resolve_retained`): `r` is the
/// look the last resolve left (empty before the first), patched into
/// the current one. The order is the shape of the old from-scratch
/// road, each pass narrowed to the nodes it can change:
/// 1. the rule anims for this frame's state changes (whole page, small);
/// 2. what the concerned nodes SHOWED, captured before anything moves —
///    the `from` of the tweens seeded in step 7;
/// 3. the `when` ladder: every node on a full rebuild, else the reached
///    set (`gather_reach`, `reladder`);
/// 4. the per-resolve copies (states, scroll, raised, rows, …);
/// 5. the tail's first half — the code writes — over the ladder tables,
///    then the drivers (GP33);
/// 6. the visibility triggers (GP19), folded only when some own word or
///    seat changed;
/// 7. the rect glides and the tween seeding, then the driver glides;
/// 8. the tail's second half — the in-flight tweens and the anim layer;
/// 9. `shown`, re-read for the reached and tail-touched nodes.
fn resolve_into(page: &Page, rt: &mut Runtime, r: &mut Resolved) {
    // Every length below is read, slid and kept as it is written: the zooms
    // come back at the end, over what this resolve made.
    let mut zoom: crate::zoom::ZoomLook = std::mem::take(&mut r.zoom);
    let is_first: bool = !rt.retained.valid;
    // Before the changes are taken: a List's layout that changed flips a
    // state, and that flip is one of this resolve's changes.
    rt.follow_layouts(page);
    // The declared looks the static nodes' skipped loops read (B36-DES
    // stage 1) follow the theme variant and the row count.
    rt.refresh_static_look(page);
    let changes = std::mem::take(&mut rt.changes);
    // Tweens born this resolve start at the FLIP's time, not the
    // resolve's (the ticks in between counted toward them).
    let late = std::mem::take(&mut rt.pending_change_dt);
    // A state flip whose `when` writes a property is that property's next
    // writer: a held anim end on it yields (a faded-out box that is then
    // pressed shows its `when held` look).
    if !changes.is_empty() && !rt.held.is_empty() {
        rt.held.retain(|(node, channel, _)| !changes.iter().any(|(who, _, _)| when_writes(page, *node, *channel, *who)));
    }
    if !changes.is_empty() && !rt.held_props.is_empty() {
        rt.held_props.retain(|(node, key, _)| !changes.iter().any(|(who, _, _)| when_writes_key(page, *node, *key, *who)));
    }
    // `transition … anim=<name>` (GPAR109): entering the rule's `to`
    // condition plays the named anim; leaving the condition ends it and
    // restores what it displaced (gogo_states.gd _play_state_anim).
    for (who, from, to) in &changes {
        if let Some(f) = from {
            rt.end_state_anims(*who, *f);
        }
        // `go_instant` (GP37): an instant flip's rule plays no anim.
        if *who == NO_NODE && matches!(to, Some(State::Arrangement(a)) if rt.instant_flips.contains(a)) {
            continue;
        }
        if matches!(to, Some(State::WidgetArrangement(a)) if rt.instant_widget_flips.contains(&(*who, *a))) {
            continue;
        }
        if let Some(state) = *to && let Some(rule) = find_rule(page, *who, *from, *to) && rule.anim != NO_STR {
            rt.end_state_anims(*who, state);
            let anim: StrId = rt.anim_for(page, *who, rule.anim);
            rt.play_id(page, anim, Finish::Nothing);
            let displaced = rt.players.last().map(|p| p.owned_bases()).unwrap_or_default();
            let displaced_props = rt.players.last().map(|p| p.owned_bases_props()).unwrap_or_default();
            rt.state_anims.push(StateAnim { who: *who, state, anim, displaced, displaced_props });
        }
    }
    let n = page.nodes.len();
    let full: bool = full_rebuild_needed(rt, r, n);
    rt.resolve_changes.moved.clear();
    rt.resolve_changes.restamped.clear();
    rt.resolve_changes.flipped.clear();
    rt.resolve_changes.scrolled.clear();
    let mut has_rewritten_ladder: bool = false;
    // `go_instant` (GP37): the flip restyles but times nothing — its
    // change never meets a rule.
    let instant_flips = std::mem::take(&mut rt.instant_flips);
    let instant_widget_flips = std::mem::take(&mut rt.instant_widget_flips);
    // True for a flip of the page's arrangement made by `go_instant`,
    // and for one of a control's made by `go_in_instant`.
    let instant_view = |who: NodeId, to: &Option<State>| match to {
        Some(State::Arrangement(a)) => who == NO_NODE && instant_flips.contains(a),
        Some(State::WidgetArrangement(a)) => instant_widget_flips.contains(&(who, *a)),
        _ => false,
    };
    // What the concerned nodes showed before this frame's flips — read
    // from the retained look now, before the ladder moves it. Only a
    // node the flip can reach is worth the per-key lookups: its own
    // state, a watched owner's, or the view's (the same `watches` test
    // the rule search below makes). A tile's HELD flip touches the tile
    // and its watchers, not all 1175 nodes — asking every node × key
    // first cost 10-17 ms per press on the effect page (B36 trace).
    // A static node (B36-DES stage 1) shows the same declared value
    // before and after any flip — no tween can be born on it — unless
    // the theme variant changed since the last look, when its declared
    // colors DO differ and the long road decides (it never spawns one
    // either way in practice; the fallback keeps the roads identical).
    let prev_variant: StrId = r.variant;
    let mut before: Vec<Before> = std::mem::take(&mut rt.retained.before);
    before.clear();
    if !changes.is_empty() && rt.retained.valid {
        for (i, node) in page.nodes.iter().enumerate() {
            let id = NodeId::from_index(i);
            if rt.is_static(id) && prev_variant == rt.variant {
                continue;
            }
            let concerned: bool = changes.iter().any(|(who, _, to)| !instant_view(*who, to) && (*who == NO_NODE || *who == id || page.whens[node.whens.0 as usize..(node.whens.0 + node.whens.1) as usize].iter().any(|w| w.of == *who)));
            if !concerned {
                continue;
            }
            let mut b = Before { node: id, owned: 0, current: [None; ANIMATABLE_COUNT] };
            for (k, key) in ANIMATABLE.iter().enumerate() {
                // GP40, user call: anim beats transition — a lane a
                // player owns (or a held pose keeps) spawns no tween.
                if rt.anim_owns_prop_now(id, *key) {
                    b.owned |= 1u64 << k;
                    continue;
                }
                b.current[k] = rt.tweens.iter().find(|t| t.node == id && t.key == *key).map(|t| t.value()).or_else(|| if key.is_placement() { r.placement.get(i).and_then(|p| placement_value(p, *key)) } else { r.prop(page, id, *key) });
            }
            before.push(b);
        }
    }
    // The ladder. The tail (everything from `override_tail` on) is
    // rebuilt below; the ladder part is rebuilt whole or patched for
    // the reached nodes.
    let mut reach: Vec<NodeId> = std::mem::take(&mut rt.retained.reach);
    reach.clear();
    // A node the last resolve kept out of a seat asks for it again: the
    // seat table gets its claim back before the ladder is patched.
    let mut outbid: Vec<(NodeId, NodeId)> = std::mem::take(&mut rt.retained.outbid);
    if !full {
        for (node, seat) in &outbid {
            r.seat[*node] = *seat;
        }
    }
    outbid.clear();
    if full {
        fill_ladder_full(page, rt, r);
    } else {
        r.clear_tail();
        rt.gather_reach(r, &mut reach);
        has_rewritten_ladder = reladder(page, rt, r, &reach);
    }
    rt.retained.laddered = if full { n as u32 } else { reach.len() as u32 };
    // The per-resolve copies. `states` AFTER `gather_reach`, which diffs
    // the copy the last resolve took against the runtime's.
    r.variant = rt.variant;
    r.is_text_styled_by_code = rt.is_text_styled_by_code;
    r.is_touch_margin_written_by_code = rt.is_touch_margin_written_by_code;
    if full || r.scroll.len() != rt.scroll.len() {
        r.scroll.clone_from(&rt.scroll);
    } else {
        crate::layout::follow_table(&mut r.scroll, &rt.scroll, &mut rt.resolve_changes.scrolled);
    }
    r.safe = rt.safe;
    r.shows_ads = rt.shows_ads;
    if full || r.states.len() != rt.states.len() {
        r.states.clone_from(&rt.states);
    } else {
        // `gather_reach` found the nodes whose bits differ.
        for id in &rt.resolve_changes.flipped {
            r.states[id.index()] = rt.states[id.index()];
        }
        debug_assert!(r.states == rt.states, "a state bit differs on a node `gather_reach` did not name");
    }
    let raised_changed: bool = r.raised != rt.raised;
    r.raised.clone_from(&rt.raised);
    r.locale.clone_from(&rt.locale);
    r.caret = rt.caret;
    r.focused_link = rt.focused_link;
    r.selection = rt.selection;
    r.composed = rt.composed;
    r.sel_handles = rt.sel_handles;
    rt.show_windows(r);
    let mut rows_changed: bool = r.repeat_rows.len() != rt.pools.len();
    r.repeat_rows.truncate(rt.pools.len());
    for (k, p) in rt.pools.iter().enumerate() {
        let rows = p.live.iter().map(|s| p.slots[*s as usize]);
        match r.repeat_rows.get_mut(k) {
            Some(e) => {
                if e.0 != p.repeat || !e.1.iter().copied().eq(rows.clone()) {
                    rows_changed = true;
                    e.0 = p.repeat;
                    e.1.clear();
                    e.1.extend(rows);
                }
            }
            None => {
                rows_changed = true;
                r.repeat_rows.push((p.repeat, rows.collect()));
            }
        }
    }
    // A Dock's layout changed: boxes, panes or tabs sit elsewhere, or in
    // another order. The seats of the last look are given back first: a box
    // of a Dock holds many nodes, where a file's `seat` holds one.
    for (_, node) in &r.host_seats {
        r.seat[*node] = NO_NODE;
    }
    if !r.host_seats.iter().eq(rt.host_seats()) || r.dock_bars != rt.dock_bars {
        rows_changed = true;
        r.host_seats.clear();
        r.host_seats.extend(rt.host_seats().copied());
        r.dock_bars.clone_from(&rt.dock_bars);
    }
    // The tail, first half: the code writes win over states. A node the
    // tail touched last frame goes back to its ladder look first.
    let prev_touched: Vec<NodeId> = std::mem::take(&mut rt.retained.tail_touched);
    if full || r.anim_owned.len() != n {
        r.anim_owned.clear();
        r.anim_owned.resize(n, 0);
    } else {
        // Every node an anim owned a channel on is one the tail touched.
        for id in &prev_touched {
            r.anim_owned[id.index()] = 0;
        }
        debug_assert!(r.anim_owned.iter().all(|bits| *bits == 0), "an anim owned a channel on a node the tail did not touch");
    }
    r.anim_owned_props.clear();
    let mut touched: Vec<NodeId> = std::mem::take(&mut rt.retained.touched);
    touched.clear();
    if !full {
        for id in &prev_touched {
            let i = id.index();
            r.placement[i] = rt.retained.ladder_placement[i];
            r.motion[i] = rt.retained.ladder_motion[i];
            r.seat[i] = rt.retained.ladder_seat[i];
        }
    }
    for (id, p) in &rt.writes {
        if p.key.is_placement() {
            apply_placement(&mut r.placement[*id], page, *p, rt.variant);
        } else {
            push_tail(page, r, *id, *p);
        }
        touched.push(*id);
    }
    if !page.box_labels.is_empty() {
        hide_unplaced(page, r, &mut touched);
    }
    if !page.splitters.is_empty() {
        hide_lone_bars(page, r, &mut touched);
    }
    let mut seat_claims: Vec<(NodeId, NodeId)> = std::mem::take(&mut rt.retained.seat_claims);
    settle_seats(page, rt, r, &mut outbid, &mut seat_claims);
    rt.retained.seat_claims = seat_claims;
    rt.retained.outbid = outbid;
    // GP33: the driver — each control's live value maps onto its
    // automatic slots' shown fraction (a glide in flight shows its eased
    // value); a presence slot follows its custom state on the control.
    // The presence list is compared with last frame's: a flip there
    // changes a presence slot's own visibility word below.
    let mut old_presence: Vec<(NodeId, bool)> = std::mem::take(&mut rt.retained.presence);
    std::mem::swap(&mut old_presence, &mut r.presence);
    r.presence.clear();
    r.auto.clear();
    for d in &page.drivers {
        if d.state != NO_STR {
            r.presence.push((d.node, rt.customs.contains(&(d.root, d.state))));
            continue;
        }
        let shown = if let Some(g) = rt.auto_glides.iter().find(|g| g.node == d.node) {
            g.shown
        } else if let Some(v) = r.num(page, d.root, PropKey::Value) {
            driver_fraction(page, r, d, v)
        } else {
            rt.auto_rest.iter().find(|(n, _)| *n == d.node).map(|(_, f)| *f).unwrap_or_else(|| baked_frac(page, d.node))
        };
        r.auto.push((d.node, shown));
    }
    let presence_changed: bool = old_presence != r.presence;
    rt.retained.presence = old_presence;
    // `on:show` / `on:hide` fire on ANY writer of visibility (GP19, the
    // shipped visibility_changed door in gogo_visibility_fx.gd) — a `when`
    // response, an arrangement pose or a raw code write all count; the
    // `Runtime::show` door syncs `vis_seen` so its own plays don't double.
    // What flips is what a user SEES: the node's own word folded with its
    // ancestors'. A hide defers — the node keeps drawing
    // (`Resolved::hiding`) while its `on:hide` anim plays and really hides
    // on the player's finish; a show mid-hide cancels the hide and plays
    // the show anim from the current values.
    {
        // The ladder's own word, before the mid-hide override — the
        // override must not hide the flip it exists to serve. Kept per
        // node between resolves (`own_visible`): re-read for the reached
        // nodes, and for every node after a rebuild or a presence flip.
        let mut own: Vec<bool> = std::mem::take(&mut rt.retained.own_visible);
        let mut own_changed: bool = false;
        if full || presence_changed || own.len() != n {
            own.clear();
            own.extend((0..n).map(|i| own_word(page, rt, r, NodeId::from_index(i))));
            own_changed = true;
        } else {
            for id in &reach {
                let word: bool = own_word(page, rt, r, *id);
                if own[id.index()] != word {
                    own[id.index()] = word;
                    own_changed = true;
                }
            }
        }
        // What the user sees is the node's own word folded with its
        // placed ancestors' — unchanged for every node when no own word
        // and no seat changed since the last resolve, so the fold and
        // the trigger scan run only then (or while nodes still await
        // their baseline).
        let seat_changed: bool = seat_table_moved(&rt.last_seat, &r.seat);
        let mut now: Vec<bool> = std::mem::take(&mut rt.retained.now);
        now.clear();
        if own_changed || seat_changed || rt.vis_seen.len() < n {
            for i in 0..n {
                let mut a = NodeId::from_index(i);
                now.push(loop {
                    if !own[a] {
                        break false;
                    }
                    // Placed: what the user sees folds the host a seat
                    // moved the node under, not the parent that wrote
                    // it (B25).
                    let parent = r.placed_parent(page, a);
                    if parent == NO_NODE {
                        break true;
                    }
                    a = parent;
                });
            }
        }
        rt.retained.own_visible = own;
        let baselined = rt.vis_seen.len().min(n);
        for i in 0..now.len() {
            let id = NodeId::from_index(i);
            let now: bool = now[i];
            if i >= baselined {
                // First sight of this node (first resolve, or a repeat
                // clone appended since): its visibility is state, not a
                // trigger — the shipped armed gate.
                if i < rt.vis_seen.len() {
                    rt.vis_seen[i] = now;
                } else {
                    rt.vis_seen.push(now);
                }
                continue;
            }
            if rt.vis_seen[i] == now {
                continue;
            }
            let when_hiding = rt.players.iter().any(|p| !p.stopped && p.finish == Finish::HideWhen(id));
            let code_hiding = rt.players.iter().any(|p| !p.stopped && p.finish == Finish::Hide(id));
            if now {
                if code_hiding {
                    // The code door owns this window (its finish writes
                    // gone) — the shipped fx documents the same no-op.
                    continue;
                }
                rt.vis_seen[i] = true;
                rt.players.retain(|p| p.finish != Finish::HideWhen(id));
                rt.play_action(page, id, "show", Finish::Nothing);
            } else {
                if when_hiding || code_hiding {
                    // Already hiding on its own clock.
                    continue;
                }
                rt.vis_seen[i] = false;
                rt.play_action(page, id, "hide", Finish::HideWhen(id));
            }
        }
        rt.retained.now = now;
        // A hide fired or cancelled just above changes who defers — the
        // kept list predates it.
        r.hiding.clear();
        r.hiding.extend(rt.players.iter().filter(|p| !p.stopped).filter_map(|p| match p.finish {
            Finish::HideWhen(h) => Some(h),
            _ => None,
        }));
    }
    // An arrangement flip with a timed view rule: the boxes it re-poses
    // glide to their new rects (`Runtime::glide`).
    for (who, from, to) in &changes {
        if *who == NO_NODE && instant_view(*who, to) {
            continue;
        }
        if *who == NO_NODE {
            let ease_of = |t: &Transition| if t.easing == NO_STR { Easing::LINEAR } else { Easing::parse(page.str(t.easing)).unwrap_or(Easing::LINEAR) };
            // A node's own EXACT pose-pair rule times that node's share
            // of the flip (GPAR72) — collected here, read by `glide`.
            rt.glide_node_rules.clear();
            for i in 0..page.nodes.len() {
                if let Some(nr) = find_rule(page, NodeId::from_index(i), *from, *to).filter(|t| t.from.is_some() && t.to.is_some()) {
                    rt.glide_node_rules.push((NodeId::from_index(i), nr.duration, ease_of(&nr)));
                }
            }
            let view = find_rule(page, NO_NODE, *from, *to);
            let (vd, ve) = view.map(|r| (r.duration, ease_of(&r))).unwrap_or((0.0, Easing::LINEAR));
            if vd > 0.0 || !rt.glide_node_rules.is_empty() {
                rt.glide_start = Some((vd, ve));
                rt.glide_late = late;
            }
        } else if matches!(to, Some(State::WidgetArrangement(_))) && !instant_view(*who, to) {
            // A timed flip of one control's arrangement: the boxes of
            // that instance glide to their new rects, each by its own
            // exact pair rule (duration 0 = it jumps), else by the rule
            // of the instance's root. With no rule at all nothing is
            // listed and the flip lands at once.
            let ease_of = |t: &Transition| if t.easing == NO_STR { Easing::LINEAR } else { Easing::parse(page.str(t.easing)).unwrap_or(Easing::LINEAR) };
            let root_rule: Option<Transition> = find_rule(page, *who, *from, *to);
            let listed: usize = rt.glide_widget_rules.len();
            let mut is_timed: bool = false;
            for node in std::iter::once(*who).chain(page.descendants(*who)) {
                let own: Option<Transition> = if node == *who { None } else { find_rule(page, node, *from, *to).filter(|t| t.from.is_some() && t.to.is_some()) };
                if let Some(rule) = own.or(root_rule) {
                    is_timed |= rule.duration > 0.0;
                    rt.glide_widget_rules.push((node, rule.duration, ease_of(&rule)));
                }
            }
            if is_timed {
                rt.glide_late = late;
            } else {
                rt.glide_widget_rules.truncate(listed);
            }
        }
    }
    // The tween seeding: for every concerned node (captured above), a
    // key whose value the flip moved gets a tween from what showed to
    // the new ladder value, timed by the rule the flip meets. The
    // targets read the ladder with the code writes on it — the anim
    // layer lands later.
    for b in &before {
        let id: NodeId = b.node;
        let i = id.index();
        let node = &page.nodes[i];
        for (k, key) in ANIMATABLE.iter().enumerate() {
            if b.owned & (1u64 << k) != 0 {
                continue;
            }
            // A property rule times this key's every change (below); the
            // load check refuses a timed state rule over it.
            if page.prop_transitions.iter().any(|t| t.node == id && t.key == *key) {
                continue;
            }
            let target = if key.is_placement() { placement_value(&r.placement[i], *key) } else { r.prop(page, id, *key).or_else(|| motion_default(*key)).or_else(|| kind_visual_default(page, r, id, *key)) };
            let Some(target) = target else { continue };
            let current = b.current[k].or_else(|| motion_default(*key)).or_else(|| kind_visual_default(page, r, id, *key));
            let Some(current) = current else { continue };
            if current == target {
                continue;
            }
            // Which change moved this node: its own state, a watched owner's, or the view's.
            let mut rule: Option<Transition> = None;
            for (who, from, to) in &changes {
                if instant_view(*who, to) {
                    continue;
                }
                let scope = if *who == NO_NODE { NO_NODE } else { *who };
                let watches = *who == NO_NODE
                    || *who == id
                    || page.whens[node.whens.0 as usize..(node.whens.0 + node.whens.1) as usize].iter().any(|w| w.of == *who);
                if !watches {
                    continue;
                }
                // A node-level exact pose pair overrides the view rule for this node.
                // A watched owner's flip is timed by the DECLARING
                // scope's rules (GPAR10, the shipped one-timing-per-
                // flip); the target's own rules are the fallback.
                // A flip of a control's arrangement is timed as one of
                // the page's is: the node's own exact pair first, then
                // the rule of the scope that flipped (the instance's
                // root).
                let is_arrangement_flip: bool = scope == NO_NODE || matches!(to, Some(State::WidgetArrangement(_)));
                let node_rule = if is_arrangement_flip { find_rule(page, id, *from, *to).filter(|t| t.from.is_some() && t.to.is_some()) } else { find_rule(page, scope, *from, *to).or_else(|| find_rule(page, id, *from, *to)) };
                rule = node_rule.or_else(|| if is_arrangement_flip { find_rule(page, scope, *from, *to) } else { None });
                if rule.is_some() {
                    break;
                }
            }
            let Some(rule) = rule else { continue };
            if rule.duration <= 0.0 || !rt.plays_other_anims() {
                continue;
            }
            let easing = if rule.easing == NO_STR { Easing::LINEAR } else { Easing::parse(page.str(rule.easing)).unwrap_or(Easing::LINEAR) };
            rt.tweens.retain(|t| !(t.node == id && t.key == *key));
            rt.tweens.push(Tween { node: id, key: *key, from: current, to: target, elapsed: late.min(rule.duration), duration: rule.duration, easing });
        }
    }
    // Property rules (`transition commandBar.opacity duration=0.4`): a
    // standing value (the ladder with the code writes on it) that moved
    // since the last resolve slides there from what shows — an in-flight
    // slide turns around from where it is. Snaps instead: the first value
    // seen, a node that doesn't show (nothing to watch), a lane an anim
    // owns (anim beats transition), a `set_prop_instant` value, and a
    // `go_instant` flip's own `when` responses (it times nothing).
    rt.prop_standing.resize(page.prop_transitions.len(), None);
    for (k, pt) in page.prop_transitions.iter().enumerate() {
        let id: NodeId = pt.node;
        let Some(target) = standing_value(page, r, id, pt.key) else { continue };
        if let Some((_, _, v)) = rt.instant_props.iter().find(|(n, key, _)| *n == id && *key == pt.key) {
            rt.prop_standing[k] = Some(*v);
            rt.tweens.retain(|t| !(t.node == id && t.key == pt.key));
        }
        let Some(standing) = rt.prop_standing[k] else {
            rt.prop_standing[k] = Some(target);
            continue;
        };
        if standing == target {
            continue;
        }
        rt.prop_standing[k] = Some(target);
        let from: Value = rt.tweens.iter().find(|t| t.node == id && t.key == pt.key).map(|t| t.value()).unwrap_or(standing);
        rt.tweens.retain(|t| !(t.node == id && t.key == pt.key));
        let shows: bool = rt.vis_seen.get(id.index()).copied().unwrap_or(false);
        let by_instant_flip: bool = changes.iter().any(|(who, from, to)| instant_view(*who, to) && when_sets_key(page, id, pt.key, *who, *from, *to));
        if !shows || by_instant_flip || rt.anim_owns_prop_now(id, pt.key) || !rt.plays_other_anims() {
            continue;
        }
        let easing = if pt.easing == NO_STR { Easing::LINEAR } else { Easing::parse(page.str(pt.easing)).unwrap_or(Easing::LINEAR) };
        rt.tweens.push(Tween { node: id, key: pt.key, from, to: target, elapsed: 0.0, duration: pt.duration, easing });
    }
    let zooms_at_once: Vec<NodeId> = rt.instant_props.iter().filter(|(_, key, _)| *key == PropKey::Zoom).map(|(node, ..)| *node).collect();
    rt.instant_props.clear();
    rt.instant_rows.sort_unstable();
    // GP33: a driver target that moved re-arms the fraction glide by the
    // control's default feel (the endpoint-less `transition` on the
    // instance root); no rule or duration 0 snaps. A glide already
    // flying retargets from its shown value.
    for d in &page.drivers {
        if d.state != NO_STR {
            continue;
        }
        let Some(v) = r.num(page, d.root, PropKey::Value) else { continue };
        let target = driver_fraction(page, r, d, v);
        // GP53: while the finger holds the control (`held` on its root)
        // a write lands DIRECT — the thumb stays under the finger, and a
        // glide in flight is dropped at the value; the release's settle
        // glides again, `held` being off by then (the addon's mid-drag
        // rule: "mid-drag writes land directly, discrete changes
        // glide"). Without this the effect page's switch, feel 0.3 s,
        // trailed the finger by a glide per sample.
        // The same in a row that got another item.
        let held: bool = rt.has(d.root, HELD) || rt.is_in_another_item(d.node);
        let shows: Option<f32> = steer_glide(rt, d.node, target, held, baked_frac(page, d.node), || bare_rule(page, d.root));
        // Under a finger the slot is at its target; on the frame a glide
        // starts it still shows its rest — the glide owns the travel
        // from there.
        if let (Some(f), Some(e)) = (shows, r.auto.iter_mut().find(|(n, _)| *n == d.node)) {
            e.1 = f;
        }
    }
    // The knob of a built-in Toggle travels the same way. Its target is
    // the Toggle's value, or the selected end where no value is written;
    // the Toggle's own bare `transition` rule times it (`duration=0` is
    // the jump), and without one it takes `TOGGLE_GLIDE_SEC`. A knob seen
    // for the first time, and one on a Toggle that does not show, is at
    // its target at once.
    for k in 0..rt.knobs.len() {
        let t: NodeId = rt.knobs[k];
        let target: f32 = r.num(page, t, PropKey::Value).map(|v| v.clamp(0.0, 1.0)).unwrap_or(if rt.has(t, SELECTED) { 1.0 } else { 0.0 });
        let shows: bool = rt.vis_seen.get(t.index()).copied().unwrap_or(false);
        let held: bool = rt.has(t, HELD) || rt.is_in_another_item(t);
        steer_glide(rt, t, target, held, target, || if shows { bare_rule(page, t).or(Some((TOGGLE_GLIDE_SEC, Easing::CUBIC_OUT))) } else { None });
    }
    rt.instant_rows.clear();
    knobs_in_flight(rt, &mut r.knob);
    rt.scroll_bars.looks(&mut r.bars);
    if full {
        play_pictures(page, rt, r, (0..n).map(NodeId::from_index));
    } else {
        play_pictures(page, rt, r, reach.iter().chain(&touched).chain(&prev_touched).copied());
    }
    // The tail, second half. In-flight tweens overlay (they retarget
    // from live values by construction); a motion tween lands in the
    // node's transform as it is pushed.
    for t in &rt.tweens {
        let v = t.value();
        if t.key.is_placement() {
            apply_placement(&mut r.placement[t.node], page, Prop { key: t.key, value: v }, rt.variant);
        } else {
            push_tail(page, r, t.node, Prop { key: t.key, value: v });
        }
        touched.push(t.node);
    }
    // The anim layer goes on last: an owning anim outranks a tween too.
    compose_anim(page, rt, r, &mut touched);
    // The Runtime's copy of the seat table (`last_seat`): the walks that
    // run without this snapshot read placed parents from it. A move
    // since the last copy sends the `when disabled` watchers through
    // their ladder next resolve (`gather_reach`).
    rt.retained.seat_moved = seat_table_moved(&rt.last_seat, &r.seat);
    if rt.retained.seat_moved || rt.last_seat.len() != r.seat.len() {
        rt.last_seat.clone_from(&r.seat);
    }
    // The placed tree the walks read (`Resolved::tree`): rebuilt only when
    // something that shapes it moved — a seat, a repeat's rows, a raise,
    // the node count — else last resolve's tables stand.
    let has_rebuilt_tree: bool = full || raised_changed || rows_changed || rt.retained.seat_moved || rt.is_text_placed_moved || r.tree.len() != n;
    if has_rebuilt_tree {
        r.tree.build(page, &r.seat, &r.host_seats, &r.repeat_rows, &rt.text_placed, &r.raised);
        rt.is_text_placed_moved = false;
    }
    // What shows now, per node — the live value a new play starts from.
    // Re-read for the nodes this resolve moved: the reached ones and
    // the ones the tail touched, last frame or this; every node after
    // a rebuild.
    // A static node (B36-DES stage 1) shows its declared opacity and
    // fill alpha, read from the table instead of two override walks;
    // its motion is kept as is — a `tap_pulse` swing lands there through
    // `compose_anim` whatever the node's rule. The one exception is a
    // tween standing on a static node (born on the variant-switch road
    // above): that node reads the long way while the tween lives.
    rt.shown.resize(n, Motion::IDENTITY);
    let shown_of = |rt: &Runtime, r: &Resolved, id: NodeId| -> Motion {
        let i = id.index();
        let mut m = r.motion[i];
        if rt.is_static(id) && !rt.tweens.iter().any(|t| t.node == id) {
            m.opacity = rt.static_look.opacity[i];
            m.color_a = rt.static_look.color_a[i];
            let written: &[(NodeId, f32)] = &rt.static_look.brightness;
            m.brightness = written.binary_search_by_key(&id, |(node, _)| *node).map_or(1.0, |at| written[at].1);
        } else {
            m.opacity = r.num(page, id, PropKey::Opacity).unwrap_or(1.0);
            m.brightness = r.brightness(page, id);
            m.color_a = r.color(page, id, PropKey::Color).map(|c| c.0[3] as f32 / 255.0).unwrap_or(1.0);
        }
        m
    };
    if full {
        for i in 0..n {
            let m = shown_of(rt, r, NodeId::from_index(i));
            rt.shown[i] = m;
        }
    } else {
        for k in 0..reach.len() + prev_touched.len() + touched.len() {
            let id: NodeId = if k < reach.len() {
                reach[k]
            } else if k < reach.len() + prev_touched.len() {
                prev_touched[k - reach.len()]
            } else {
                touched[k - reach.len() - prev_touched.len()]
            };
            let m = shown_of(rt, r, id);
            rt.shown[id] = m;
        }
    }
    // The report for the retained layout and draw list (B36-DES stage 3).
    rt.resolve_changes.serial = rt.resolve_changes.serial.wrapping_add(1);
    rt.resolve_changes.full = full;
    rt.resolve_changes.rewritten.clear();
    rt.resolve_changes.rewritten.append(&mut rt.pending_rewrites);
    rt.resolve_changes.has_rewritten_ladder = has_rewritten_ladder;
    rt.resolve_changes.has_moved_seat = rt.retained.seat_moved;
    rt.resolve_changes.has_changed_rows = rows_changed;
    rt.resolve_changes.has_changed_raise = raised_changed;
    rt.resolve_changes.has_rebuilt_tree = has_rebuilt_tree;
    if !full {
        // The same three lists `shown` was read again for, above.
        let moved: &mut Vec<NodeId> = &mut rt.resolve_changes.moved;
        moved.extend_from_slice(&reach);
        moved.extend_from_slice(&prev_touched);
        moved.extend_from_slice(&touched);
        moved.sort_unstable();
        moved.dedup();
    }
    let frame = crate::zoom::ZoomFrame { is_rebuilt: full, is_tree_rebuilt: has_rebuilt_tree, is_first, shows: &rt.vis_seen, at_once: &zooms_at_once, moved: &rt.resolve_changes.moved };
    if crate::zoom::settle(page, r, &mut rt.zooms, &mut zoom, frame) {
        rt.resolve_changes.full = true;
    }
    r.zoom = zoom;
    // What the next resolve diffs against, and the scratch buffers back.
    rt.retained.valid = true;
    rt.retained.seen_arrangement = rt.arrangement;
    rt.retained.seen_screen.clone_from(&rt.screen);
    rt.retained.seen_customs.clone_from(&rt.customs);
    rt.retained.seen_widget_arrangements.clear();
    rt.retained.seen_widget_arrangements.extend(rt.widget_poses.iter().map(|p| p.arrangement));
    rt.retained.seen_mask_on = rt.static_mask_on;
    rt.retained.seen_theme_writes = rt.theme_writes;
    rt.retained.tail_touched = touched;
    rt.retained.touched = prev_touched;
    rt.retained.reach = reach;
    rt.retained.before = before;
    // Change list goes back too, emptied, for the next state flip.
    // Needed because a list made new for every flip is an allocation at
    // every finger down, hover and focus move. A flip this resolve itself
    // caused has made its own list: that one stays.
    if rt.changes.capacity() == 0 {
        let mut changes = changes;
        changes.clear();
        rt.changes = changes;
    }
    let _ = lerp_value;
}

/// The nodes a resolve must run through their ladder, from what changed
/// since the last one (B36-DES stage 2): the runtime's state bits
/// against the copy the last look took (a changed bit on W reaches
/// `by_owner[W]`; a changed DISABLED bit anywhere, or a seat move last
/// resolve, reaches every `when disabled`), the arrangement and screen
/// words against what was seen (a change reaches every view `when`),
/// the raised custom states against what was seen (a root raised or
/// cleared reaches `by_owner[root]`), plus the nodes with a write added
/// or taken back. Sorted, no duplicates.
///
/// Diffed, not logged, on purpose: `states`, `arrangement` and `screen`
/// are public fields and tests write `variant` bare; the data is the
/// truth, whoever wrote it. The write list is the exception (it can be
/// hundreds of entries on a pooled page), and its only doors are
/// `set_prop` and `clear_prop`, which log.
impl Runtime {
    fn gather_reach(&mut self, r: &Resolved, out: &mut Vec<NodeId>) {
        let t = &mut self.retained;
        // A seat move changes which ancestors `disabled` folds — it
        // matters only while some node carries DISABLED at all.
        let mut disabled_flip: bool = std::mem::take(&mut t.seat_moved) && self.states.iter().any(|s| s & DISABLED != 0);
        // The two tables as a whole first: no bit flips in most frames,
        // and that compare reads many nodes at a time.
        if self.states != r.states {
            for (i, (now, seen)) in self.states.iter().zip(&r.states).enumerate() {
                let flipped: u16 = now ^ seen;
                if flipped == 0 {
                    continue;
                }
                self.resolve_changes.flipped.push(NodeId::from_index(i));
                out.extend_from_slice(&t.watchers.by_owner[i]);
                if flipped & DISABLED != 0 {
                    disabled_flip = true;
                }
            }
        }
        if self.arrangement != t.seen_arrangement || self.screen != t.seen_screen {
            out.extend_from_slice(&t.watchers.view);
        }
        for e in self.customs.iter().chain(&t.seen_customs) {
            if !(self.customs.contains(e) && t.seen_customs.contains(e)) {
                out.extend_from_slice(&t.watchers.by_owner[e.0]);
            }
        }
        // A control whose arrangement changed reaches the nodes of that
        // instance that watch it. The two lists as a whole first: equal
        // in most frames, and both empty on a page with no such control.
        if !self.widget_poses.iter().map(|p| p.arrangement).eq(t.seen_widget_arrangements.iter().copied()) {
            for (at, pose) in self.widget_poses.iter().enumerate() {
                if t.seen_widget_arrangements.get(at) != Some(&pose.arrangement) {
                    out.extend_from_slice(&t.watchers.by_owner[pose.root]);
                }
            }
        }
        out.append(&mut t.write_flips);
        if disabled_flip {
            out.extend_from_slice(&t.watchers.disabled);
        }
        out.sort();
        out.dedup();
    }
}

/// The full rebuild of the ladder part, in place: every node through
/// `ladder_node`, the override list in node order with the spans, and
/// the ladder tables refilled. The buffers keep their capacity.
fn fill_ladder_full(page: &Page, rt: &mut Runtime, r: &mut Resolved) {
    let n = page.nodes.len();
    r.overrides.clear();
    r.override_span.clear();
    r.placement.clear();
    r.motion.clear();
    r.seat.clear();
    let mut ladder_placement: Vec<Placement> = std::mem::take(&mut rt.retained.ladder_placement);
    let mut ladder_motion: Vec<Motion> = std::mem::take(&mut rt.retained.ladder_motion);
    let mut ladder_seat: Vec<NodeId> = std::mem::take(&mut rt.retained.ladder_seat);
    ladder_placement.clear();
    ladder_motion.clear();
    ladder_seat.clear();
    let ladder = ladder_of(rt);
    for i in 0..n {
        let id = NodeId::from_index(i);
        let start: usize = r.overrides.len();
        let placement: Placement = ladder(page, rt, id, &mut r.overrides);
        r.override_span.push((start as u32, (r.overrides.len() - start) as u32));
        let (m, seat) = ladder_motion_and_seat(page, rt, id, &r.overrides[start..]);
        r.placement.push(placement);
        ladder_placement.push(placement);
        r.motion.push(m);
        ladder_motion.push(m);
        r.seat.push(seat);
        ladder_seat.push(seat);
    }
    r.override_tail = r.overrides.len() as u32;
    r.start_tail(n);
    rt.retained.ladder_placement = ladder_placement;
    rt.retained.ladder_motion = ladder_motion;
    rt.retained.ladder_seat = ladder_seat;
    // Everything is fresh: nothing to put back, no write left to reach.
    rt.retained.tail_touched.clear();
    rt.retained.write_flips.clear();
}

/// Patches the reached nodes' ladder answers in place. `r.overrides`
/// holds the ladder part only (the tail was cut off) in node order, so
/// a node whose entries changed has its span spliced — the entries
/// after it shift by the difference, and one pass at the end moves
/// every later span start by the deltas before it, so the list reads
/// exactly as a full rebuild would write it (`override_of` stays a read
/// of the node's own few entries).
///
/// Returns true when a node's entries were written again: a copy of
/// the list kept elsewhere is then out of date as a whole.
fn reladder(page: &Page, rt: &mut Runtime, r: &mut Resolved, reach: &[NodeId]) -> bool {
    let mut entries: Vec<(NodeId, Prop)> = std::mem::take(&mut rt.retained.entries);
    let mut fixes: Vec<(usize, i64)> = std::mem::take(&mut rt.retained.fixes);
    fixes.clear();
    let mut has_rewritten: bool = false;
    // The sum of the deltas spliced so far: the recorded start of every
    // later span is stale by this much until the pass below.
    let mut shift: i64 = 0;
    let ladder = ladder_of(rt);
    for id in reach {
        let i = id.index();
        entries.clear();
        let placement: Placement = ladder(page, rt, *id, &mut entries);
        let (start0, len) = r.override_span[i];
        let start: usize = (start0 as i64 + shift) as usize;
        let len: usize = len as usize;
        if r.overrides[start..start + len] != entries[..] {
            has_rewritten = true;
            r.overrides.splice(start..start + len, entries.iter().copied());
            let delta: i64 = entries.len() as i64 - len as i64;
            if delta != 0 {
                fixes.push((i, delta));
                shift += delta;
            }
            r.override_span[i].1 = entries.len() as u32;
        }
        let (m, seat) = ladder_motion_and_seat(page, rt, *id, &entries);
        r.placement[i] = placement;
        rt.retained.ladder_placement[i] = placement;
        r.motion[i] = m;
        rt.retained.ladder_motion[i] = m;
        r.seat[i] = seat;
        rt.retained.ladder_seat[i] = seat;
    }
    // Any splice moves the spans after it, even when the deltas sum to
    // nothing (+2 then -2 leaves the spans between them shifted).
    if !fixes.is_empty() {
        let mut k: usize = 0;
        let mut run: i64 = 0;
        for (j, span) in r.override_span.iter_mut().enumerate() {
            while k < fixes.len() && fixes[k].0 < j {
                run += fixes[k].1;
                k += 1;
            }
            if run != 0 {
                span.0 = (span.0 as i64 + run) as u32;
            }
        }
        r.override_tail = (r.override_tail as i64 + shift) as u32;
    }
    rt.retained.entries = entries;
    rt.retained.fixes = fixes;
    has_rewritten
}

/// The node's own visibility word: does it show itself (the `own` half
/// of the GP19 fold — the ancestors are folded by the caller). A static
/// node's word is its declared one (B36-DES stage 1), read from the
/// table with no override walk; a repeat template never shows; a
/// presence slot follows its live state, not the bake (GP33).
fn own_word(page: &Page, rt: &Runtime, r: &Resolved, id: NodeId) -> bool {
    let i = id.index();
    if rt.is_static(id) {
        return rt.static_look.own_visible[i];
    }
    !page.repeats.iter().any(|rp| rp.template == id)
        && !page.task_templates.contains(&id)
        && match page.nodes[i].auto {
            Auto::Presence(baked) => r.presence.iter().find(|(n, _)| *n == id).map(|(_, b)| *b).unwrap_or(baked),
            _ => true,
        }
        && !matches!(Visibility::read(r, page, id, PropKey::Visibility), Some(Visibility::Gone | Visibility::SpaceOnly))
}

/// Does any node sit under a different placed parent in `now` than in
/// `last` (the seat table a previous resolve left)? A table shorter
/// than the arena — empty before the first resolve, or behind a `grow`
/// — reads as "at home" for the missing rows, the way
/// `placed_parent_in` reads it.
fn seat_table_moved(last: &[NodeId], now: &[NodeId]) -> bool {
    // Tables of one length, as they are from the second resolve on,
    // are compared in blocks.
    if last.len() == now.len() {
        return !crate::layout::same_table(last, now);
    }
    now.iter().enumerate().any(|(i, s)| last.get(i).copied().unwrap_or(NO_NODE) != *s)
}

/// Pushes one tail entry (a code write, a tween value) and lands what
/// it means for the placed tree and the draw transform at once — the
/// seat word re-parents, a motion word sets the transform — over the
/// node's ladder look. Placement keys never come here (they apply to
/// `Resolved::placement`).
/// Writes `gone` on each child of a Label in `page.box_labels` that no
/// box of its Label's shown text places, after the code writes, and
/// names it in `touched`.
///
/// Needed because a Label's child sits in its line or nowhere: code's
/// text places the children it names (`RichText::push_box`), a plain
/// text none, and a child left out must not be drawn, pressed or reached
/// by Tab. Written as `gone`, every road that asks `gone` skips it, and
/// a child that comes back plays its `on:show`.
fn hide_unplaced(page: &Page, r: &mut Resolved, touched: &mut Vec<NodeId>) {
    let gone: Prop = Prop { key: PropKey::Visibility, value: Visibility::Gone.into_value() };
    for &label in &page.box_labels {
        let rich: RichId = match r.prop(page, label, PropKey::Text) {
            Some(Value::VRich(rich)) => rich,
            _ => NO_RICH,
        };
        // A sentence places every child, in every language (G2036,
        // `check_translation`); its boxes are built later in the frame.
        if rich != NO_RICH && page.sentences.iter().any(|sentence| sentence.rich == rich) {
            continue;
        }
        for child in page.children(label) {
            let is_placed: bool = rich != NO_RICH && page.rich(rich).boxes().iter().any(|line_box| line_box.node == child);
            if page.nodes[child].kind != Kind::Run && !is_placed {
                r.push_override(child, gone);
                touched.push(child);
            }
        }
    }
}

/// Writes `gone` on each `Splitter` with a pane that is `gone`, after the
/// code writes, and names it in `touched`.
///
/// Needed so a page that hides a pane hides its bar with it: a line with
/// nothing on one side would take the mouse and move nothing.
fn hide_lone_bars(page: &Page, r: &mut Resolved, touched: &mut Vec<NodeId>) {
    for split in &page.splitters {
        if r.gone(page, split.before) || r.gone(page, split.after) {
            r.push_override(split.bar, Prop { key: PropKey::Visibility, value: Visibility::Gone.into_value() });
            touched.push(split.bar);
        }
    }
}

fn push_tail(page: &Page, r: &mut Resolved, id: NodeId, p: Prop) {
    r.push_override(id, p);
    match p.key {
        PropKey::SeatOf => r.seat[id] = seat_of(page, id, p.value),
        _ => set_motion_word(&mut r.motion[id], p.key, p.value),
    }
}

#[cfg(test)]
thread_local! {
    /// While `keys_read_by` runs: every key read off a look on this thread.
    static KEYS_READ: std::cell::RefCell<Option<Vec<PropKey>>> = const { std::cell::RefCell::new(None) };
}

/// Runs `f` and returns every key it read off a look (`Resolved::prop`
/// and the words a node takes from the boxes above it), each once.
///
/// Needed by the test that keeps `layout::layout_reads` complete: the
/// layout pass reads keys through wrappers in this file, where a search
/// of the layout's own text cannot see them.
#[cfg(test)]
pub(crate) fn keys_read_by(f: impl FnOnce()) -> Vec<PropKey> {
    KEYS_READ.with(|k| *k.borrow_mut() = Some(Vec::new()));
    f();
    KEYS_READ.with(|k| k.borrow_mut().take().unwrap_or_default())
}

#[cfg(test)]
fn note_key_read(key: PropKey) {
    KEYS_READ.with(|k| {
        if let Some(list) = k.borrow_mut().as_mut()
            && !list.contains(&key)
        {
            list.push(key);
        }
    });
}

/// `s` (a string of `old_page`) as an id in `new_page`'s pool — a hot
/// reload's carry (`Runtime::carried_to`). `NO_STR` stays `NO_STR`.
fn reintern(old_page: &Page, new_page: &mut Page, s: StrId) -> StrId {
    if s == NO_STR {
        return NO_STR;
    }
    new_page.intern(old_page.str(s))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compile::compile;

    /// A Document in the text color `$ink`, which a dark theme changes.
    #[cfg(feature = "markdown")]
    const READ_PAGE: &str = "$ink = #202020\ntheme dark { $ink = #E0E0E0 }\nView v { Document doc height=300, font_color=$ink }";

    /// The words of the texts a frame of `page` draws.
    #[cfg(feature = "markdown")]
    fn drawn_words(rt: &mut Runtime, page: &mut Page, kept: &mut crate::frame::KeptFrame) -> Vec<String> {
        let mut draws: Vec<Draw> = Vec::new();
        rt.tick(page, 0.0);
        kept.frame_retained(rt, page, RectEpx::new(0.0, 0.0, 400.0, 800.0), &crate::layout::FixedAdvance, &mut draws, None);
        draws
            .iter()
            .filter_map(|draw| match draw {
                Draw::RichText { rich, .. } => Some(page.rich(*rich).text().to_string()),
                _ => None,
            })
            .collect()
    }

    /// A Markdown text read on another thread, by a reader taken before
    /// the page's first frame in a dark theme (as a page's `loaded` takes
    /// it), shows as it was read: the window's thread does not read it
    /// again. Its blocks are made to hold other words than its text, so
    /// which of the two shows tells.
    ///
    /// Red when the frame reads the text again, and when the reader takes
    /// gogo's colors and not the dark theme's because the page was never
    /// resolved.
    #[cfg(feature = "markdown")]
    #[test]
    fn a_text_read_on_another_thread_is_not_read_again() {
        let c = compile(READ_PAGE, &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let mut page: Page = c.page;
        let doc: NodeId = page.find("doc").unwrap();
        let mut rt: Runtime = Runtime::new(&page);
        let mut kept: crate::frame::KeptFrame = crate::frame::KeptFrame::default();
        rt.set_theme_variant(&page, "dark");
        let reader: crate::document::TextReader = rt.text_reader(&page, doc);
        let mut read: crate::document::ReadText = std::thread::spawn(move || reader.read_markdown("# Read\n\nOn a thread.".to_string())).join().unwrap();
        read.text = "# Written\n\nOn a thread.".to_string();
        rt.set_read_text(&mut page, doc, read);
        let words: Vec<String> = drawn_words(&mut rt, &mut page, &mut kept);
        assert!(words.contains(&"Read".to_string()) && !words.contains(&"Written".to_string()), "{words:?}");
        assert_eq!(rt.source_of(doc), Some("# Written\n\nOn a thread."));
    }

    /// A read whose formats are no longer the Document's (the theme turned
    /// dark after its reader was taken) is read again from its text; so is
    /// one that more Markdown was added to.
    ///
    /// Red when blocks in old colors show, and when added words are lost.
    #[cfg(feature = "markdown")]
    #[test]
    fn a_read_text_in_old_looks_or_added_to_is_read_again() {
        let c = compile(READ_PAGE, &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let mut page: Page = c.page;
        let doc: NodeId = page.find("doc").unwrap();
        let mut rt: Runtime = Runtime::new(&page);
        let mut kept: crate::frame::KeptFrame = crate::frame::KeptFrame::default();
        let read_as = |rt: &mut Runtime, page: &Page, words: &str, text: &str| -> crate::document::ReadText {
            let mut read: crate::document::ReadText = rt.text_reader(page, doc).read_markdown(words.to_string());
            read.text = text.to_string();
            read
        };
        let read: crate::document::ReadText = read_as(&mut rt, &page, "# Read", "# Written");
        rt.set_theme_variant(&page, "dark");
        rt.set_read_text(&mut page, doc, read);
        let words: Vec<String> = drawn_words(&mut rt, &mut page, &mut kept);
        assert!(words.contains(&"Written".to_string()) && !words.contains(&"Read".to_string()), "{words:?}");
        let read: crate::document::ReadText = read_as(&mut rt, &page, "# Read again", "# Written again");
        rt.set_read_text(&mut page, doc, read);
        rt.append_markdown(&mut page, doc, "\n\nAdded.");
        let words: Vec<String> = drawn_words(&mut rt, &mut page, &mut kept);
        assert!(words.contains(&"Written again".to_string()) && words.contains(&"Added.".to_string()), "{words:?}");
    }

    /// Plain text read on another thread shows a line a block, as
    /// `set_text` shows it, with no read on the window's thread; the same
    /// text written again changes nothing.
    ///
    /// Red when plain text read elsewhere is read again, or shows as
    /// Markdown.
    #[cfg(feature = "markdown")]
    #[test]
    fn plain_text_read_on_another_thread_shows_a_line_a_block() {
        let c = compile(READ_PAGE, &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let mut page: Page = c.page;
        let doc: NodeId = page.find("doc").unwrap();
        let mut rt: Runtime = Runtime::new(&page);
        let mut kept: crate::frame::KeptFrame = crate::frame::KeptFrame::default();
        let mut read: crate::document::ReadText = rt.text_reader(&page, doc).read_plain("# one\ntwo".to_string());
        assert!(!read.is_markdown());
        read.text = "# uno\ndos".to_string();
        rt.set_read_text(&mut page, doc, read);
        assert_eq!(drawn_words(&mut rt, &mut page, &mut kept), ["# one", "two"]);
        rt.dirty = false;
        let same: crate::document::ReadText = rt.text_reader(&page, doc).read_plain("# uno\ndos".to_string());
        rt.set_read_text(&mut page, doc, same);
        assert!(!rt.dirty, "the same text written again changes nothing");
    }

    /// A stats label rewritten every few frames must not grow the page's
    /// string table (1000 writes = 1 slot), must not steal a shared
    /// string (another label showing the same words keeps them), and a
    /// same-text write leaves the page clean.
    #[test]
    fn set_text_rewrites_one_owned_slot() {
        let c = compile("View v { Label a text=\"same\"\n Label b text=\"same\" }", &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let mut page = c.page;
        let a = page.find("a").unwrap();
        let b = page.find("b").unwrap();
        let mut rt = Runtime::new(&page);
        let before = page.strings.len();
        rt.set_text(&mut page, a, "same");
        let r = resolve_animated(&page, &mut rt);
        let text_of = |page: &Page, r: &Resolved, n: NodeId| -> String { match r.prop(page, n, PropKey::Text) { Some(Value::VText { text, .. }) => page.str(text).to_string(), _ => String::new() } };
        assert_eq!(text_of(&page, &r, a), "same");
        assert_eq!(page.strings.len(), before + 1, "the first write owns a fresh slot");
        for i in 0..1000 {
            rt.set_text(&mut page, a, &format!("frame {i}"));
        }
        assert_eq!(page.strings.len(), before + 1, "later writes reuse the slot");
        let r = resolve_animated(&page, &mut rt);
        assert_eq!(text_of(&page, &r, a), "frame 999");
        assert_eq!(text_of(&page, &r, b), "same", "the shared string was never touched");
        rt.dirty = false;
        rt.set_text(&mut page, a, "frame 999");
        assert!(!rt.dirty, "a same-text write changes nothing");
    }

    #[test]
    fn held_transition_tweens_the_background_and_retargets() {
        let c = compile("View v { Button b text=\"x\", background=#000000FF { transition any -> held duration=1, easing=linear\n when held background=#FFFFFFFF } }", &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let mut page = c.page;
        let b = page.find("b").unwrap();
        let mut rt = Runtime::new(&page);
        let r = resolve_animated(&page, &mut rt);
        assert_eq!(r.color(&page, b, PropKey::Background), Some(Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 255])));
        rt.set_state(b, HELD, true);
        let r = resolve_animated(&page, &mut rt);
        assert_eq!(rt.tweens.len(), 1);
        assert_eq!(r.color(&page, b, PropKey::Background), Some(Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 255])), "starts from the current value");
        rt.tick(&mut page, 0.5);
        let r = resolve_animated(&page, &mut rt);
        // Half-way black->white under the one mixing law (premultiplied
        // Oklab): the perceptual middle, 99, not the byte middle.
        assert_eq!(r.color(&page, b, PropKey::Background), Some(Color_Straight_Srgb_4xU8_RGBA([99, 99, 99, 255])));
        // Releasing mid-flight: the leaving change mirrors the entering rule and retargets from 99.
        rt.set_state(b, HELD, false);
        let r = resolve_animated(&page, &mut rt);
        assert_eq!(r.color(&page, b, PropKey::Background), Some(Color_Straight_Srgb_4xU8_RGBA([99, 99, 99, 255])));
        rt.tick(&mut page, 0.5);
        let r = resolve_animated(&page, &mut rt);
        assert_eq!(r.color(&page, b, PropKey::Background), Some(Color_Straight_Srgb_4xU8_RGBA([33, 33, 33, 255])));
        rt.tick(&mut page, 0.6);
        assert!(!rt.animating());
    }

    #[test]
    fn arrangement_pose_glides_and_player_moves_channels() {
        let c = compile("arrangement wide\ntransition base -> wide duration=1\nwhen wide { bar.width = 300 }\nanim pop { bar.translate.x from=-40, to=0, duration=0.5\n and bar.opacity to=1, duration=0.5 }\nView v { Panel bar width=100, height=20, halign=left, valign=top, on:show=play(pop) }", &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let mut page = c.page;
        let bar = page.find("bar").unwrap();
        let mut rt = Runtime::new(&page);
        resolve_animated(&page, &mut rt);
        rt.go_id(ArrangementId::new(0));
        resolve_animated(&page, &mut rt);
        rt.tick(&mut page, 0.5);
        let r = resolve_animated(&page, &mut rt);
        assert_eq!(r.placement[bar].width, Len::Exact(Epx(200.0)));
        // The entrance: translate pinned at -40 from play start, halfway at 0.25 s.
        rt.play_entrances(&page);
        assert_eq!(rt.motion[bar].translate.x, Epx(-40.0));
        rt.tick(&mut page, 0.25);
        assert!((rt.motion[bar].translate.x + Epx(20.0)).abs() < Epx(0.01));
        rt.tick(&mut page, 0.3);
        assert_eq!(rt.motion[bar].translate.x, Epx(0.0));
        assert!(rt.players.is_empty());
    }
}
