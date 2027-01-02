//! Touch → the spec's input vocabulary. One finger owns a gesture (others
//! are swallowed while it runs): a press lands on the top-most input-taking
//! node (`hit`), firing `press` at the down and `release` exactly once when
//! the gesture ends, however it ends; a Button holds `held` (slide-off
//! clears, slide-back re-arms) and fires `activate` on a completed tap —
//! with `toggle=true` it
//! also flips `selected` and reports `change(bool)`; Check flips `selected`
//! and reports `change`; a Radio picks one of its `choice` group; a Toggle
//! is dragged or tapped and reports `change` only when it settles on the
//! other side; a Slider streams `edit` while dragged and commits `change`
//! on release when the value actually changed; a drag past the deadzone
//! inside a Scroll cancels the child's press and pans, pulling past the
//! edges with a diminishing give, releasing into a fling that `tick`
//! decays and springs back. `disabled` cascades: nothing under a disabled
//! ancestor takes input. Tab and the arrows move keyboard focus between
//! reachable boxes (GP26): file order for Tab, nearest-in-direction for
//! arrows, unless the focused control claims the key — Enter/Space
//! activate, a Slider's arrows step by `step=`, a Toggle's pick its
//! sides — and a wheel tick steps the steppable control under the
//! pointer. A key grant scrolls its box into view. `hovered` answers a
//! REAL mouse only (D75 — the shell decides the source; touch never
//! hovers): the box under the cursor and EVERY ancestor light, and a
//! press holds the hovered look until release. Coordinates are epx.

mod access;
mod links;
mod menu;
mod reading;

use crate::prop;

use crate::draw::{DrawnShift, hit};
use crate::frame::Frame;
use crate::layout::{RectEpx, SLIDER_KNOB_EPX, TOGGLE_PILL, TextMeasure};
#[cfg(feature = "hot-reload")]
use crate::new_numbers::NewNumbers;
use crate::draw::TOGGLE_KNOB_EPX;
use crate::document::edit::{EditKey, caret_of, edit_key};
use gogo_edit::{Caret, EditCommand, Indent, MonospaceRows, Move, SourceByte, TextEdit, letter_start, word_around};
use std::ops::Range;
use std::time::Duration;
use crate::document::{PressCarets, SelectAsk, SelectUnit};
use crate::field::LineMove;
use crate::prop::{Bars, PropValue};
use crate::scroll_bar::{Bar, BarUnderMouse, ScrollBars, bars_of, is_by_an_edge, page_length};
use crate::splitter::{KeyStep, LastKeyStep, Panes, SplitDrag, SplitStep};
use crate::tab_drag::{Dragged, Landing, TabDrag, TabDrop};
use crate::rich::{LinkId, Tap};
use crate::page::*;
// The baked row shares the trait's name: inside this file the ROW is
// `Behavior_` (the trait is the one a host implements and imports).
use crate::page::Behavior as Behavior_;
use crate::runtime::{FOCUS_WITHIN, FOCUSED, HELD, HOVERED, ItemKey, OPENED, Resolved, RowAt, Runtime, SELECTED};
use crate::units::*;
use crate::zoom::ZoomBy;

/// Release-velocity amplifier (spec `fling_boost=2`).
pub const FLING_BOOST: f32 = 2.0;
/// Exponential decay per second (spec `fling_friction=1.5`).
pub const FLING_FRICTION: f32 = 1.5;
/// Below this speed (epx/s) a fling stops.
pub const FLING_MIN_SPEED_EPX_PER_SEC: f32 = 40.0;
/// A fling never starts faster than this (epx/s).
pub const FLING_MAX_SPEED_EPX_PER_SEC: f32 = 6000.0;
/// Touching a list gliding faster than this stops it WITHOUT pressing the
/// child under the finger; a slower glide just stops and the tap goes on.
/// Epx per second.
pub const CATCH_SPEED_EPX_PER_SEC: f32 = 60.0;
/// Seconds of trailing finger travel that set the release velocity
/// (Android's VelocityTracker uses the same ~100 ms horizon).
pub const FLING_WINDOW: f32 = 0.1;
/// A finger resting this long before the lift means an intentional stop.
pub const FLING_STALE: f32 = 0.12;
/// Overscroll pull-back, epx/s² per epx of excess.
pub const SPRING_STIFFNESS: f32 = 200.0;
/// Under critical (2·√stiffness ≈ 28): one soft bounce.
pub const SPRING_DAMPING: f32 = 24.0;
/// The longest step the glide integrator takes (s); a longer frame is
/// split into equal steps. 24 × 0.01 keeps the damping term well under
/// the sign-flip line (see the glide tick).
pub const GLIDE_MAX_STEP: f32 = 0.01;
/// Finger epx → shown epx at the edge, softening toward a quarter of the viewport.
pub const OVERSCROLL_GIVE: f32 = 0.5;
const VELOCITY_SAMPLES: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Phase {
    Down,
    Move,
    Up,
    Cancel,
}

impl Phase {
    /// The phase of the mouse's press when its buttons go from `before`
    /// to `now`: `Down` when the first one goes down, `Up` when the last
    /// one lifts, `Move` when one changes in between.
    ///
    /// Needed because a mouse is one pointer: its press runs from its
    /// first button to its last, and every host that keeps the buttons
    /// sends the same phases.
    ///
    /// Returns `None` when no button was down and none is: a lift of a
    /// button that went down outside the window.
    pub const fn of_mouse_buttons(before: Buttons, now: Buttons) -> Option<Phase> {
        match (before.is_none(), now.is_none()) {
            (true, false) => Some(Phase::Down),
            (false, true) => Some(Phase::Up),
            (false, false) => Some(Phase::Move),
            (true, true) => None,
        }
    }
}

/// The shape of the mouse's cursor over a page (`Input::mouse_cursor`).
///
/// Needed so a reader sees what a click does before it: open a link,
/// select words, move a bar. A host with a window shows the system's own
/// cursor of that shape.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum MouseCursor {
    /// The system's arrow: over everything but these.
    #[default]
    Arrow,
    /// The system's hand: over a link's words (a `Run` with `url=` or
    /// `on:activate=`, a link code wrote, a Markdown link), and over a `Tab`,
    /// a `Button`, a `Radio` and a `DropDown`.
    Hand,
    /// The system's arrows to the left and the right: over a Splitter of a
    /// Row.
    ResizeColumn,
    /// The system's arrows up and down: over a Splitter of a Column.
    ResizeRow,
    /// The system's text cursor (an I-beam): over words a press and a
    /// drag select, an `Input`'s and a `Document`'s, but a link's.
    Text,
}

/// The cursor the mouse shows over `node` at `at`, as drawn on the frame
/// `f`: the hand on the words of a link a click there would open, on a `Tab`, a
/// `Button`, a `Radio` and a `DropDown`, the text cursor over an `Input` and a
/// `Document`, whose words a drag selects, else the arrow.
///
/// A `WindowButton` keeps the arrow: the system's own have it.
///
/// A `Run` the hit names is one that takes a press (`draw::hit`); a link
/// code wrote is found on its Label or its Document, on its letters
/// alone, with no finger's reach around them. A disabled box, a scroll
/// bar and the words written in a Document (a title over its text) keep
/// the arrow.
fn cursor_over(page: &Page, rt: &Runtime, f: Frame<'_>, node: Option<NodeId>, at: PointEpx) -> MouseCursor {
    let Some(node) = node else { return MouseCursor::Arrow };
    if page.nodes[node].kind == Kind::Splitter {
        return match (rt.disabled(page, node), crate::splitter::is_sideways(page, rt.resolved(), node)) {
            (true, _) => MouseCursor::Arrow,
            (false, true) => MouseCursor::ResizeColumn,
            (false, false) => MouseCursor::ResizeRow,
        };
    }
    let is_link: bool = match page.nodes[node].kind {
        Kind::Run => true,
        Kind::Label | Kind::Document => matches!(crate::draw::words_tap_at(page, f, node, at, Epx::ZERO), Some(Tap::Link(_))),
        _ => false,
    };
    if rt.disabled(page, node) {
        return MouseCursor::Arrow;
    }
    // A Document's text starts under the nodes written in it (a title).
    let is_over_text = || {
        page.documents.iter().find(|view| view.node == node).is_some_and(|view| at.y >= f.rects()[node.index()].y + view.text_origin.y - view.scroll)
    };
    match page.nodes[node].kind {
        _ if is_link => MouseCursor::Hand,
        _ if rt.scroll_bars.under_mouse.is_some() => MouseCursor::Arrow,
        Kind::Button | Kind::Radio | Kind::DropDown => MouseCursor::Hand,
        Kind::Input => MouseCursor::Text,
        Kind::Document if is_over_text() => MouseCursor::Text,
        _ if tab_above(page, node).is_some() => MouseCursor::Hand,
        _ => MouseCursor::Arrow,
    }
}

/// What `on:hover=` tells its box.
///
/// Needed as a type of its own so a handler of `on:pointer=` matches a
/// press's four phases and no other: a press never hovers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HoverPhase {
    /// Pointer is over the box with nothing pressed: mouse with no button
    /// down, pen above screen.
    Over,
    /// Pointer that was over the box is gone from it: over another box,
    /// off the page, off the window.
    Left,
}

/// How far a pressed pointer travels before its travel counts: one
/// kind per question a control asks.
///
/// Needed as one table so every control, gogo's and a program's own,
/// gives a finger and a mouse the same answers. A pressed finger rolls
/// on the glass; a mouse hardly moves. So a mouse's lengths are
/// shorter.
///
/// In `Dp`: the length on the glass stays when a host draws its view
/// smaller. `Runtime::dead_zone` gives it in epx.
///
/// Not the motor unit (`Mpx`): that one measures speed, and counts a
/// finger's travel 5.1 times a mouse's. A dead zone written in it
/// would be longer for a mouse than for a finger.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeadZone {
    /// A `Scroll` or `List` takes the press from the child under it.
    /// Its content then moves by the travel AFTER this length: no
    /// jump to the pointer.
    Pan,
    /// A thing set from the pointer's place (a `Toggle`'s knob, a
    /// handle) starts to follow it, and is then AT the pointer.
    Drag,
    /// A lift this near the press is a tap.
    Tap,
    /// A second press this near the first is the second of a double click
    /// on a text. A finger's two taps land further apart than its lift is
    /// from its press.
    SecondPress,
}

impl DeadZone {
    /// This dead zone's length under a pointer of kind `tool`. A pen
    /// and its eraser take the finger's until they are measured.
    pub const fn dp(self, tool: Tool) -> Dp {
        let is_mouse: bool = matches!(tool, Tool::Mouse);
        match self {
            DeadZone::Pan => Dp(if is_mouse { 4.0 } else { 16.0 }),
            DeadZone::Drag => Dp(if is_mouse { 2.0 } else { 6.0 }),
            DeadZone::Tap => Dp(if is_mouse { 4.0 } else { 12.0 }),
            DeadZone::SecondPress => Dp(if is_mouse { 4.0 } else { 40.0 }),
        }
    }
}

/// What touches the screen.
///
/// Needed so a program tells a pen from a palm. Platform says which;
/// gogo never guesses it from pressure.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Tool {
    #[default]
    Finger,
    Mouse,
    Pen,
    /// Other end of a pen.
    Eraser,
}

/// Buttons down at one sample: any of `PRIMARY`, `SECONDARY`, `MIDDLE`.
///
/// Needed because a mouse is ONE pointer with several buttons: a pan
/// while middle button is down is a move whose `buttons` has `MIDDLE`.
///
/// Finger: always `PRIMARY`. Mouse: left, right, middle. Pen: tip,
/// first side button, second side button.
#[derive(Clone, Copy, PartialEq, Eq, Default)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Buttons(u8);

impl Buttons {
    pub const NONE: Buttons = Buttons(0);
    pub const PRIMARY: Buttons = Buttons(1);
    pub const SECONDARY: Buttons = Buttons(2);
    pub const MIDDLE: Buttons = Buttons(4);

    /// True when every button of `buttons` is down, and `buttons` names
    /// at least one.
    pub const fn has(self, buttons: Buttons) -> bool {
        buttons.0 != 0 && self.0 & buttons.0 == buttons.0
    }

    /// True when no button is down.
    pub const fn is_none(self) -> bool {
        self.0 == 0
    }

    /// These buttons and `buttons`.
    pub const fn with(self, buttons: Buttons) -> Buttons {
        Buttons(self.0 | buttons.0)
    }

    /// These buttons less `buttons`.
    pub const fn without(self, buttons: Buttons) -> Buttons {
        Buttons(self.0 & !buttons.0)
    }
}

impl std::fmt::Debug for Buttons {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let mut list = f.debug_set();
        for (button, name) in [(Buttons::PRIMARY, "primary"), (Buttons::SECONDARY, "secondary"), (Buttons::MIDDLE, "middle")] {
            if self.has(button) {
                list.entry(&format_args!("{name}"));
            }
        }
        list.finish()
    }
}

/// One sample of one pointer, as a host hands it to `Input::touch`:
/// place in page's space.
///
/// A mouse is one pointer (`MOUSE_ID`). Host sends `Down` when its first
/// button goes down and `Up` when its last one lifts; a button that
/// changes in between is a `Move` with another `buttons`. `Down` for a
/// pointer that already presses is read as such a `Move`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub phase: Phase,
    pub at: PointEpx,
    /// Seconds, any monotonic origin. Time platform took the sample.
    pub t: f64,
    /// The finger (the platform's touch id; a mouse is one fixed id —
    /// `MOUSE_ID`).
    pub id: u64,
    pub tool: Tool,
    /// Buttons down at this sample.
    pub buttons: Buttons,
    /// Platform's number, unchanged. 1 when device measures none.
    pub pressure: f32,
    /// Pen's lean from upright, degrees: 0 upright, 90 flat on screen.
    /// 0 when device measures none.
    pub tilt: f32,
    /// Direction pen's upper end leans to, degrees: 0 up on screen,
    /// clockwise, as `rotate=` counts.
    pub tilt_toward: f32,
    /// Keys held at this sample.
    pub mods: Mods,
    /// Place in the window in device pixels, when host has it from the
    /// platform: `PointerSample::window_px` is these numbers, unchanged.
    ///
    /// Needed by a box that works in pixels (a painting): a place a host
    /// divided into epx and the box multiplied back can differ from the
    /// platform's in its last digit.
    ///
    /// `None`: host has the place in epx only. `PointerSample::window_px`
    /// is then `x`, `y` times the scale (`Input::set_px_per_epx`).
    pub window_px: Option<PointPx>,
}

impl Touch {
    /// What a plain touch screen reports beyond place and time: a finger,
    /// pressure 1, upright, no key held. Base for a literal:
    /// `Touch { phase, at, t, id, ..Touch::PLAIN }`.
    pub const PLAIN: Touch = Touch { phase: Phase::Cancel, at: PointEpx::ZERO, t: 0.0, id: 0, tool: Tool::Finger, buttons: Buttons::PRIMARY, pressure: 1.0, tilt: 0.0, tilt_toward: 0.0, mods: Mods::NONE, window_px: None };

    /// Sample of the mouse with `buttons` down.
    pub const fn mouse(phase: Phase, at: PointEpx, t: f64, buttons: Buttons) -> Touch {
        Touch { phase, at, t, id: MOUSE_ID, tool: Tool::Mouse, buttons, ..Touch::PLAIN }
    }
}

/// One sample of one pointer, as a box gets it from `on:pointer=` (beside
/// its `Phase`) and `on:hover=` (beside its `HoverPhase`): place in box's
/// own space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointerSample {
    /// Place in box's own space: (0, 0) is its top left corner.
    pub at: PointEpx,
    /// Move since this pointer's last sample. Zero at `Down`, and for a
    /// captured mouse, which has no place (`mouse_counts`).
    pub step: PointEpx,
    /// A captured mouse's move in the mouse's own counts, as the device
    /// reported it (`CapturedMouse::Move`). (0, 0) for every other
    /// sample.
    ///
    /// Needed apart from `step`: counts are no length on the screen.
    pub mouse_counts: (f32, f32),
    /// Platform's id: same from a finger's landing to its lift.
    /// `MOUSE_ID` for the mouse.
    pub finger: u64,
    pub tool: Tool,
    pub buttons: Buttons,
    /// As `Touch::pressure`.
    pub pressure: f32,
    /// As `Touch::tilt`.
    pub tilt: f32,
    /// As `Touch::tilt_toward`.
    pub tilt_toward: f32,
    /// Seconds: when platform took the sample, not when page got it.
    pub time: f64,
    pub mods: Mods,
    /// Place in the window: the place the host gave in `Touch`.
    ///
    /// Needed by code that moves or turns its own box under the finger
    /// (a turn handle): `at` is measured from the box, so it changes
    /// when the box does; this does not.
    pub window: PointEpx,
    /// Place in the window, device pixels: the numbers the platform gave
    /// when host handed them on (`Touch::window_px`), else `window`
    /// times the scale.
    ///
    /// Needed by a box that works in pixels (a painting, a game's view):
    /// it reads the pixel place here and multiplies nothing. A type of
    /// its own, so it is not handed to a control, which takes epx.
    pub window_px: PointPx,
    /// True when this finger's touch started on a node inside the box,
    /// not on the box itself: a box with `on:pointer_multi=` gets such a
    /// finger once two fingers are down on it or inside it. True on every
    /// sample of that finger, to its lift.
    ///
    /// Needed so the box's code can tell it from a new touch on the box:
    /// the place of its `Down` is where the finger is now.
    pub started_on_descendant: bool,
}

impl PointerSample {
    /// A finger's sample at `place` of a box that says nothing else:
    /// primary button, pressure 1, upright, time 0, no key held, the box
    /// at the window's top left corner.
    ///
    /// Needed by a test that hands a page a pointer event it made by
    /// hand.
    ///
    /// WARNING: assumes one device pixel per epx: `window_px` gets
    /// `place`'s numbers.
    pub const fn at(place: PointEpx) -> PointerSample {
        PointerSample { at: place, step: PointEpx::ZERO, mouse_counts: (0.0, 0.0), finger: 0, tool: Tool::Finger, buttons: Buttons::PRIMARY, pressure: 1.0, tilt: 0.0, tilt_toward: 0.0, time: 0.0, mods: Mods::NONE, window: place, window_px: PointPx::new(place.x.0, place.y.0), started_on_descendant: false }
    }

    /// `t` as box `r` sees it, `step` since pointer's last sample.
    /// `scale`: device pixels per epx, for a `t` with no pixel place.
    fn of(t: &Touch, scale: PxPerEpx, r: RectEpx, step: PointEpx) -> PointerSample {
        let window_px: PointPx = t.window_px.unwrap_or(t.at * scale);
        PointerSample { at: t.at - r.origin(), step, mouse_counts: (0.0, 0.0), finger: t.id, tool: t.tool, buttons: t.buttons, pressure: t.pressure, tilt: t.tilt, tilt_toward: t.tilt_toward, time: t.t, mods: t.mods, window: t.at, window_px, started_on_descendant: false }
    }

    /// `t` as the box of press `p` sees it: `of`, the move since the
    /// press's last sample, and where the press started.
    fn of_press(t: &Touch, scale: PxPerEpx, r: RectEpx, p: &Press) -> PointerSample {
        PointerSample { started_on_descendant: p.started_on_descendant, ..PointerSample::of(t, scale, r, t.at - p.last) }
    }
}

/// What a captured mouse did (`Input::captured_mouse`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CapturedMouse {
    /// It moved by (`dx`, `dy`), in the mouse's own counts: what the
    /// device reported, before the system speeds a cursor up.
    Move { dx: f32, dy: f32 },
    /// A button went down or lifted. `Down`: the first button went down.
    /// `Up`: the last one lifted. `Move`: one changed while another is
    /// held. The buttons down now come beside it.
    Press(Phase),
    /// The wheel turned. Above 0: away from the user.
    Wheel { notches: f32 },
}

/// The mouse's `Touch.id`: touch ids are the platform's, the one mouse
/// rides this fixed id. Mouse-only behaviors key off it — a mouse drag
/// in a field SELECTS, a finger's drag pans the Scroll instead (D75
/// spirit: pointer kinds never blur into each other).
pub const MOUSE_ID: u64 = u64::MAX;

/// Modifier keys as they stood at the keystroke — the shell reads them
/// from the platform and passes them with every key.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Mods {
    pub shift: bool,
    pub ctrl: bool,
    pub alt: bool,
}

impl Mods {
    pub const NONE: Mods = Mods { shift: false, ctrl: false, alt: false };
    pub const SHIFT: Mods = Mods { shift: true, ctrl: false, alt: false };
    pub const CTRL: Mods = Mods { shift: false, ctrl: true, alt: false };
    pub const ALT: Mods = Mods { shift: false, ctrl: false, alt: true };
}

/// How far apart two presses of the mouse may land and still be a double
/// click, until the host says what the system has
/// (`Input::set_double_click_time`): what Windows and macOS start with.
const DOUBLE_CLICK: Duration = Duration::from_millis(500);

/// As `DOUBLE_CLICK`, for a finger's or a pen's two taps.
const DOUBLE_TAP: Duration = Duration::from_millis(350);

/// Seconds a still finger press in a field takes to mature into
/// word-select + the edit bar (the touch door to copy/paste — a phone
/// has no Ctrl).
const LONG_PRESS_S: f32 = 0.5;

/// How fast a drag that selects a Document's words scrolls it once past
/// its top or its bottom: epx a second for each epx past the edge.
const EDGE_SCROLL_PER_SEC: f32 = 10.0;

/// The fastest a drag past a Document's edge scrolls it, epx a second.
const EDGE_SCROLL_MAX_EPX_PER_SEC: f32 = 2400.0;

/// Air between the edit bar and its field, epx.
pub const EDIT_BAR_GAP_EPX: Epx = Epx(4.0);

/// Where the edit bar (the built-in `edit_bar.gogo` page) sits for a
/// field's rectangle: docked just above the field, below it when the
/// top edge would clip it, left edges aligned and clamped into the
/// view. ONE function so every host docks the bar the same way.
/// `bar_w`/`bar_h` = the laid-out bar's size.
///
/// Returns the bar's top-left in the same space as `field`.
pub fn edit_bar_anchor(field: RectEpx, bar_w: Epx, bar_h: Epx, view_w: Epx) -> PointEpx {
    let y: Epx = if field.y - bar_h - EDIT_BAR_GAP_EPX >= Epx::ZERO { field.y - bar_h - EDIT_BAR_GAP_EPX } else { field.y + field.h + EDIT_BAR_GAP_EPX };
    let x: Epx = field.x.min((view_w - bar_w).max(Epx::ZERO)).max(Epx::ZERO);
    PointEpx { x, y }
}

/// A selection drag handle's drawn size (the circle's diameter).
pub const SEL_HANDLE_EPX: Epx = Epx(16.0);
/// Extra grab air around a handle's circle, each side.
const SEL_HANDLE_GRAB_EPX: Epx = Epx(6.0);

/// One selection handle's rectangle: a circle hanging just below the
/// field, centered on the selection edge at `x`. ONE function, so BOTH
/// consumers — the drawer and the grab hit-check — get the same
/// picture.
pub fn sel_handle_rect(field_bottom: Epx, x: Epx, diam: Epx) -> RectEpx {
    let [x, y, w, h]: [Epx; 4] = sel_handle_box(field_bottom, x, diam);
    RectEpx { x, y, w, h }
}

/// `sel_handle_rect` in device pixels.
///
/// Needed by a renderer: it places the circles where the text's glyphs
/// are, which it knows in device pixels only.
pub fn sel_handle_rect_px(field_bottom: Px, x: Px, diam: Px) -> RectPx {
    let [x, y, w, h]: [Px; 4] = sel_handle_box(field_bottom, x, diam);
    RectPx { x, y, w, h }
}

/// A handle's left, top, width and height, in whichever unit asks.
fn sel_handle_box<Length>(field_bottom: Length, x: Length, diam: Length) -> [Length; 4]
where
    Length: Copy + std::ops::Add<Output = Length> + std::ops::Sub<Output = Length> + std::ops::Div<f32, Output = Length>,
{
    [x - diam / 2.0, field_bottom + diam / 8.0, diam, diam]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum EventKind {
    /// Finger down on a press surface or a Slider (`on:press=`); on a
    /// Slider the press/release pair brackets the drag (a host pauses its
    /// live preview between them).
    Press,
    /// The end of a press-surface or Slider gesture (`on:release=`):
    /// exactly one per press, however it ends — lift inside or out, cancel,
    /// a Scroll taking the gesture, the node disabling/hiding under the
    /// finger.
    Release,
    /// One more repeat of a Button held down (`on:autorepeat=`), at the
    /// pace its autorepeat words set, one event for each repeat that fell
    /// due since the frame before. The press's `press` comes first; none
    /// comes after its `release`.
    ///
    /// No finger makes it: `Input::tick` counts the repeats, and
    /// `Input::take_autorepeats` hands them out.
    Autorepeat,
    Activate,
    Change(Value),
    Edit(Value),
    /// A press on an `on:pointer=` node, every sample from landing to
    /// lift: pointer stays with the node until it lifts, wherever it
    /// moves.
    Pointer(Phase, PointerSample),
    /// Pointer over an `on:hover=` node with nothing pressed (`Over`),
    /// and once more when it is gone from the node (`Left`).
    Hover(HoverPhase, PointerSample),
    /// Mouse wheel turned over an `on:wheel=` node. Place in node's own
    /// space, epx. `notches` above 0: away from user.
    Wheel { at: PointEpx, notches: f32, mods: Mods },
    /// The person zooms over an `on:zoom=` node: Ctrl and the wheel, two
    /// fingers on a touchpad, or Ctrl+0. `to`: the zoom to give its `zoom=`,
    /// worked out: a notch of the wheel is a tenth. Nothing is zoomed yet.
    ///
    /// For code that zooms in its own way: what the person did (`by`), to work
    /// out with steps of its own (`crate::zoom::ZoomSteps::zoomed`), and where
    /// the mouse is in the node's own space, epx.
    Zoom { to: f32, by: ZoomBy, at: PointEpx },
    /// A key the root of a focused widget with a `keys` line claimed
    /// (`on:key=`): its code steps its model — traversal never saw the
    /// key.
    Key { key: Key, mods: Mods },
    /// A flip of an arrangement has landed (`on:arrangement_settled=`):
    /// on the root of a widget's instance, that instance's own
    /// arrangement; on the page's root, the page's. Holds the
    /// arrangement landed in: its place among the ones the widget
    /// declares, or the page's own id; `BASE` for base.
    ///
    /// No finger and no key makes it: `Runtime::take_settled_arrangements`
    /// hands it out.
    ArrangementSettled(ArrangementId),
    /// A press lifted on the words of a link code wrote in a Label's rich
    /// text (`RichText::push_link`), with the id code gave the link
    /// (`on:run_activate=`). On the Label: the link's words are no node.
    RunActivate(LinkId),
    /// A tap or a key flipped a task's Check in a Label's or a Document's
    /// Markdown (`on:task_toggle=`), on the Label or the Document: which
    /// task, its new side, and where its mark is in the Markdown.
    TaskToggle(crate::rich::TaskToggle),
    /// The user asked to close a tab (`on:close=`), on the `Tab`: Ctrl+W
    /// for the picked one, the mouse's middle button on any. Nothing is
    /// closed by it: the page's code takes the tab's item away.
    Close,
    /// A Tree's row opened (`true`) or closed (`on:open=`), on the
    /// `TreeItem`: a tap or Enter on a row that is no leaf, Right on a
    /// closed one, Left on an open one. The rows under it are shown or
    /// folded away already; a write from code
    /// (`Runtime::set_opened`) raises none.
    Open(bool),
    /// A tab of a `Tabs` was dragged to another place in its strip
    /// (`on:reorder=`), on the `Tab`: its new place among the tabs its
    /// `repeat` makes, from 0. Nothing has moved yet: the page's code takes
    /// the tab's item out of its list, puts it back in at that place and
    /// hands the `repeat` its items.
    Reorder(usize),
    /// A tab of a `Tabs` was dragged out of its strip (`on:drag_out=`), on
    /// the `Tab`, or a row of a `List` or a `Tree` out of its place, on the
    /// row: where the pointer is, in the page's epx. It comes while the
    /// pointer is still down, once, and gogo's drag is over with it: the tab
    /// or the row is where it was, and the pointer holds nothing. The page's
    /// code takes a tab's item out of its list and does what it leaves for, a
    /// window of its own; a row stays, and its host can go on with the
    /// pointer.
    DragOut(PointEpx),
    /// The person let go of a pane of another page over a Dock
    /// (`on:pane_from_outside=`), on the `Dock`. Nothing has moved: the
    /// page's code adds a pane of its own for what came, and puts it where
    /// the mark was (`Runtime::land_panes_from_outside`). A host raises it
    /// (`Runtime::drop_outside_pane`), for gogo knows one page.
    PaneFromOutside,
    /// Two taps or clicks in a row on one node (`on:double_click=`), right
    /// after the second one's `Activate`: the first tap has raised its own
    /// `Activate` at once, for nothing waits to see if a second one comes.
    ///
    /// Raised only on a node whose file wires it. No key makes it.
    DoubleClick,
    /// A press, or Enter, on the tab of a `Tabs` that is picked already
    /// (`on:reselect=`), on the `Tab`, before its `Activate`: where a press on
    /// another tab raises `Change`. The second click of a double click that
    /// picked the tab is none.
    ///
    /// Raised only on a tab whose file wires it.
    Reselect,
    /// The selection of a Document changed (`on:select=`), on the
    /// Document: a click put it somewhere else, a drag or a key moved it,
    /// or code wrote one (`Runtime::select_places`). The page's code reads
    /// it (`Runtime::selection_start`, `selected_places`).
    ///
    /// Raised after the frame's layout, which finds the letters a press
    /// was on: `Runtime::take_document_events` hands it out, in the same frame.
    Select,
    /// A block of code of a Document's text came into view, or has another text
    /// than before (`on:change=` on a `template CodeBlock`), on the row that
    /// shows it: the handler gets the block (`Runtime::text_place_of`).
    ///
    /// No finger makes it: `Runtime::take_document_events` hands it out.
    CodeChange,
}

/// What happened, on which node, and the `on:` action the file names for
/// it (`None` = the node's own name is the handler, per auto-wiring).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Event {
    pub node: NodeId,
    pub kind: EventKind,
    pub action: Option<Action>,
}

impl Event {
    /// The event `kind` on `node`, with the action the file wires to it,
    /// as the input makes it: the node's `on:` line for that event (a List
    /// row with none takes its List's), a Radio's `change` its choice's.
    ///
    /// Needed by code that makes an event itself (a test that taps a node,
    /// a host that hands one on): a widget's routing reads the action off
    /// the event, so an event made with no action raises none of the
    /// widget's signals and reaches none of its code's handlers.
    pub fn on(page: &Page, node: NodeId, kind: EventKind) -> Event {
        let choice: u16 = page.nodes[node].choice;
        let action: Option<Action> = match kind {
            EventKind::Change(_) if choice != NO_CHOICE => page.choices[choice as usize].action,
            EventKind::Change(_) | EventKind::CodeChange => event_action(page, node, "change"),
            EventKind::Press => event_action(page, node, "press"),
            EventKind::Release => event_action(page, node, "release"),
            EventKind::Autorepeat => event_action(page, node, "autorepeat"),
            EventKind::Activate => event_action(page, node, "activate"),
            EventKind::Edit(_) => event_action(page, node, "edit"),
            EventKind::Pointer(..) => event_action(page, node, "pointer").or_else(|| event_action(page, node, "pointer_multi")),
            EventKind::Hover(..) => event_action(page, node, "hover"),
            EventKind::Wheel { .. } => event_action(page, node, "wheel"),
            EventKind::Zoom { .. } => event_action(page, node, "zoom"),
            EventKind::Close => event_action(page, node, "close"),
            EventKind::Open(_) => event_action(page, node, "open"),
            EventKind::Reorder(_) => event_action(page, node, "reorder"),
            EventKind::DragOut(_) => event_action(page, node, "drag_out"),
            EventKind::PaneFromOutside => event_action(page, node, "pane_from_outside"),
            EventKind::DoubleClick => event_action(page, node, "double_click"),
            EventKind::Reselect => event_action(page, node, "reselect"),
            EventKind::Select => event_action(page, node, "select"),
            EventKind::Key { .. } => event_action(page, node, "key"),
            EventKind::ArrangementSettled(_) => event_action(page, node, "arrangement_settled"),
            EventKind::RunActivate(_) => event_action(page, node, "run_activate"),
            EventKind::TaskToggle(_) => event_action(page, node, "task_toggle"),
        };
        Event { node, kind, action }
    }
}

impl Page {
    /// Name of the handler `event` is for: name its `on:` action gives,
    /// else name of nearest node at or above event's node that page's
    /// file names (a `Button save` with no `on:` line is heard as
    /// `save`).
    ///
    /// Needed in gogo so every host reads an event the same way: which
    /// actions name a handler, and where the walk up stops, are rules
    /// of the language.
    ///
    /// Returns `None` for an action gogo carried out itself (a change
    /// of arrangement, an anim), for an event with no named node above
    /// it, and for one with no action inside a widget: a page hears a
    /// widget only through signals the line that places it wires
    /// (`on:<signal>=Name`). Also `None` for the change of a Button or
    /// of a Radio with no `on:change=` line (`names_no_handler`).
    #[inline]
    pub fn handler_name(&self, event: &Event) -> Option<&str> {
        self.handler_name_id(event).map(|id| self.str(id))
    }

    /// `handler_name` as id of that name in page's strings.
    ///
    /// Needed so a host finds a page's handler by number: by text, 30
    /// handler names cost 15 to 22 ns an event (measured, release build).
    #[inline]
    pub fn handler_name_id(&self, event: &Event) -> Option<StrId> {
        self.handler_name_id_with(event, |name| self.str(name).contains('/'))
    }

    /// `handler_name_id`, with `is_inside_widget` saying which names
    /// belong to a node inside a widget (`volume/thumb`): walk passes
    /// those.
    ///
    /// Needed so a caller with a table by string id reads no name's text.
    #[inline]
    pub fn handler_name_id_with(&self, event: &Event, is_inside_widget: impl Fn(StrId) -> bool) -> Option<StrId> {
        match event.action {
            Some(Action::Named(id)) | Some(Action::Emit(id)) => Some(id),
            Some(Action::Go(_)) | Some(Action::ToggleArrangement(_)) | Some(Action::GoInWidget(_)) | Some(Action::ToggleInWidget(_)) | Some(Action::Play(_)) => None,
            None => {
                if self.names_no_handler(event) {
                    return None;
                }
                let mut at: NodeId = event.node;
                loop {
                    let node = &self.nodes[at];
                    // A widget's root carries the placement's name: the
                    // walk never reports under it.
                    if node.widget != NO_STR {
                        return None;
                    }
                    if node.name != NO_STR && !is_inside_widget(node.name) {
                        return Some(node.name);
                    }
                    if node.parent == NO_NODE {
                        return None;
                    }
                    at = node.parent;
                }
            }
        }
    }
}

impl Page {
    /// Whether `event`, one with no `on:` line, is one a name does not
    /// hear: a Button's (`toggle=true`) new side, a Radio's pick, and
    /// every event of a `Tab`.
    ///
    /// Needed because a tap that changes one raises its change and then
    /// its press, and a Button's or a Radio's name is the handler of its
    /// press: with both heard, `Handler::Pin` ran twice for one tap. A
    /// Check's and a Toggle's name hears its change, a Slider's and an
    /// Input's too.
    ///
    /// A `Tab`'s name says WHICH tab it is (`Tab home` is `Tab::Home` in
    /// Rust), so it is no handler: a tab's press is heard by an
    /// `on:activate=`, its pick by its `Tabs`' `on:change=`, its close
    /// request by `on:close=`. A close request is heard only by an
    /// `on:close=`, whatever names lie above its tab, and a double click
    /// only by an `on:double_click=`.
    ///
    /// A `TreeItem`'s name is its row's key when its file writes the
    /// row out (`TreeItem fonts` is `ItemKey::Str("fonts")`), so it is
    /// no handler either: each event of a Tree's row is heard by an
    /// `on:` line, the row's own or its Tree's.
    ///
    /// A Radio is named for its pick, which its `choice` reports; a
    /// Button that writes `on:change=` reports its new side there: the
    /// press of either is heard only by an `on:activate=`.
    #[inline]
    fn names_no_handler(&self, event: &Event) -> bool {
        match event.kind {
            EventKind::Activate if self.nodes[event.node].kind == Kind::Radio => true,
            EventKind::Activate if self.nodes[event.node].kind == Kind::Button => self.hears(event.node, "change"),
            EventKind::Change(Value::VBool(_)) => self.nodes[event.node].kind == Kind::Button,
            EventKind::Change(Value::VPick(_)) => matches!(self.nodes[event.node].kind, Kind::Radio | Kind::Tab),
            EventKind::Close | EventKind::Open(_) | EventKind::Reorder(_) | EventKind::DragOut(_) | EventKind::PaneFromOutside | EventKind::DoubleClick | EventKind::Reselect => true,
            // A List's new selection, told on the row that changed it.
            EventKind::Change(Value::VIdent(_)) if self.nodes[event.node].kind == Kind::ListItem => true,
            _ => matches!(self.nodes[event.node].kind, Kind::Tab | Kind::TreeItem | Kind::WindowButton),
        }
    }

    /// Whether `node`'s own line hears `event` (`on:change=`).
    ///
    /// Needed at every press of a Button with no action: it reads the
    /// node's own few `on:` lines, where `event_action` looks the word up
    /// among all the page's strings first.
    #[inline]
    pub(crate) fn hears(&self, node: NodeId, event: &str) -> bool {
        let (first, count) = self.nodes[node].handlers;
        self.handlers[first as usize..(first + count) as usize].iter().any(|handler| self.str(handler.event) == event)
    }
}

/// Events one input call caused, in order (`Input::touch`, `key`,
/// `wheel` and the rest return one).
///
/// Needed because a new `Vec` allocates for its first event: a call
/// that caused an event cost one allocation, so every step of a slider
/// drag did, and every tap.
///
/// A list that gets its first event takes the memory of the last list
/// dropped on this thread (`SPARE_EVENTS`), and hands its own back when
/// dropped. So a thread's first event allocates, and no later one does,
/// for as long as one list is alive at a time. Two alive at once: the
/// second allocates.
///
/// A list with no event is as small as an empty `Vec` and costs the
/// same: most input calls return one (a finger move that causes no
/// event).
///
/// Reads like a slice: `for event in &events`, `events.len()`,
/// `events.is_empty()`, `events[0]`.
#[derive(Clone)]
pub struct EventList {
    events: Vec<Event>,
}

thread_local! {
    /// Memory of the last `EventList` dropped on this thread, with no
    /// event in it, for the next list that gets an event.
    static SPARE_EVENTS: std::cell::Cell<Vec<Event>> = const { std::cell::Cell::new(Vec::new()) };
}

impl EventList {
    /// List with no event. Allocates nothing.
    pub const fn new() -> EventList {
        EventList { events: Vec::new() }
    }

    /// Adds `event` after the ones held.
    pub fn push(&mut self, event: Event) {
        if self.events.capacity() == 0 {
            self.events = SPARE_EVENTS.with(|spare| spare.take());
        }
        self.events.push(event);
    }

    /// Events held, in the order they happened.
    pub fn as_slice(&self) -> &[Event] {
        &self.events
    }
}

impl Drop for EventList {
    /// Hands list's memory to the next list of this thread.
    fn drop(&mut self) {
        if self.events.capacity() != 0 {
            self.events.clear();
            // Thread that is ending has no place for it: memory is freed.
            let _ = SPARE_EVENTS.try_with(|spare| spare.set(std::mem::take(&mut self.events)));
        }
    }
}

impl Default for EventList {
    fn default() -> EventList {
        EventList::new()
    }
}

impl std::ops::Deref for EventList {
    type Target = [Event];

    fn deref(&self) -> &[Event] {
        self.as_slice()
    }
}

impl std::fmt::Debug for EventList {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

impl PartialEq for EventList {
    fn eq(&self, other: &EventList) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl Extend<Event> for EventList {
    fn extend<I: IntoIterator<Item = Event>>(&mut self, events: I) {
        for event in events {
            self.push(event);
        }
    }
}

impl<'a> IntoIterator for &'a EventList {
    type Item = &'a Event;
    type IntoIter = std::slice::Iter<'a, Event>;

    fn into_iter(self) -> std::slice::Iter<'a, Event> {
        self.as_slice().iter()
    }
}

impl IntoIterator for EventList {
    type Item = Event;
    type IntoIter = EventListIntoIter;

    fn into_iter(self) -> EventListIntoIter {
        EventListIntoIter { list: self, next: 0 }
    }
}

/// Events of an `EventList` by value, in order (`for event in events`).
pub struct EventListIntoIter {
    list: EventList,
    next: usize,
}

impl Iterator for EventListIntoIter {
    type Item = Event;

    fn next(&mut self) -> Option<Event> {
        let event: Option<Event> = self.list.as_slice().get(self.next).copied();
        self.next += 1;
        event
    }
}

impl Event {
    /// A `Pointer` event's phase and position in `node`'s own epx space
    /// (`None` for any other event). Needed because a code-drawn control
    /// hears the pointer on its touch plate but thinks in a sibling's
    /// space — the gradient bar under its marks' plates, the color wheel
    /// under its slop target — and every one of them re-did the same
    /// subtraction over `rects` by hand.
    #[inline]
    pub fn pointer_in(&self, rects: &[RectEpx], node: impl NodeName) -> Option<(Phase, PointEpx)> {
        self.pointer_in_by_id(rects, node.node())
    }

    /// What `pointer_in` does, by the id of the node.
    fn pointer_in_by_id(&self, rects: &[RectEpx], node: NodeId) -> Option<(Phase, PointEpx)> {
        let EventKind::Pointer(phase, PointerSample { at, .. }) = self.kind else { return None };
        let from: RectEpx = rects[self.node];
        let to: RectEpx = rects[node];
        Some((phase, PointEpx { x: from.x - to.x + at.x, y: from.y - to.y + at.y }))
    }
}

/// Trailing drag deltas for the release velocity (a fixed ring).
#[derive(Clone, Copy, Debug, PartialEq)]
struct Samples {
    dt: [f32; VELOCITY_SAMPLES],
    d: [[Epx; 2]; VELOCITY_SAMPLES],
    head: usize,
    count: usize,
}

impl Samples {
    const EMPTY: Samples = Samples { dt: [0.0; VELOCITY_SAMPLES], d: [[Epx::ZERO; 2]; VELOCITY_SAMPLES], head: 0, count: 0 };

    fn push(&mut self, dt: f32, d: [Epx; 2]) {
        self.dt[self.head] = dt.clamp(0.001, FLING_WINDOW);
        self.d[self.head] = d;
        self.head = (self.head + 1) % VELOCITY_SAMPLES;
        self.count = (self.count + 1).min(VELOCITY_SAMPLES);
    }

    /// Finger velocity over the last ~100 ms of travel, newest backward.
    /// Epx per second.
    fn velocity(&self) -> [f32; 2] {
        let mut d: [Epx; 2] = [Epx::ZERO; 2];
        let mut t = 0.0f32;
        for k in 0..self.count {
            let i = (self.head + 2 * VELOCITY_SAMPLES - 1 - k) % VELOCITY_SAMPLES;
            d[0] += self.d[i][0];
            d[1] += self.d[i][1];
            t += self.dt[i];
            if t >= FLING_WINDOW {
                break;
            }
        }
        // A length over a time is a speed: plain numbers from here.
        if t <= 0.0 { [0.0, 0.0] } else { [d[0].0 / t, d[1].0 / t] }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Press {
    node: NodeId,
    kind: Kind,
    /// The finger that owns this gesture.
    id: u64,
    start: PointEpx,
    /// The Scroll ancestor that may take over the gesture.
    scroll: Option<NodeId>,
    panning: bool,
    last: PointEpx,
    /// Pixel place host gave with the sample at `last`
    /// (`Touch::window_px`). Kept so a sample made later from `last`
    /// (two-finger hand-over) carries the same pixels.
    last_px: Option<PointPx>,
    last_t: f64,
    samples: Samples,
    /// A Scroll that was gliding fast when the finger landed: stopped, and
    /// the press must not activate what is under the finger.
    caught_fling: bool,
    /// The unclamped scroll position while panning (`raw` past the edges).
    accum: [Epx; 2],
    /// The Scroll whose glide or spring this press stopped, with its raw
    /// unclamped position at that moment. A pan that later starts on THAT
    /// Scroll continues from this raw value, not from the softened offset
    /// it shows (B36 — see the pan start).
    caught_raw: Option<(NodeId, [Epx; 2])>,
    /// A Slider's or Toggle's value when the finger landed (a cancelled
    /// drag restores it; a release on it reports nothing).
    value_from: f32,
    /// The `behavior` row this press belongs to (GP52/GP53) — an index
    /// into `Page::behaviors`; the press node is then the instance root.
    behavior: Option<u32>,
    /// The registered behavior answering it (`Registry::get`), found by
    /// name once, at the press.
    registered: u16,
    /// A Toggle press that travelled past the wobble threshold.
    toggle_moved: bool,
    /// The finger went down on a press surface and its `release` has not
    /// fired yet. Cleared when it fires, so no two end paths fire it twice
    /// (a Scroll steal ends the press while the finger keeps moving).
    release_owed: bool,
    /// An `on:pointer=` node owns the finger raw: no held, no scroll steal.
    raw: Option<Action>,
    /// The finger's touch started on a node inside `node`, and `node`
    /// got it by the two-finger rule of `on:pointer_multi=`.
    started_on_descendant: bool,
    /// The link code wrote, or the task's words, that the press landed
    /// on, on the Label or the Document `node` (`draw::words_tap_at`): a
    /// lift on the same link sends its `run_activate`, one on the same
    /// task's words ticks the task.
    tap: Option<Tap>,
    /// When it landed (`Touch::t`): a finger that held a tab still drags it.
    began_at: f64,
}

/// The tab a press picked, kept until the next press on a tab
/// (`Input::tab_pick`).
#[derive(Clone, Copy, Debug)]
struct PickedTab {
    tab: NodeId,
    /// When the press landed (`Touch::t`).
    began_at: f64,
    /// The tab its strip or its group showed before the press.
    shown_before: Option<NodeId>,
}

/// A press on a text, kept until the next one (`Input::follows_text_press`).
#[derive(Clone, Copy, Debug)]
struct TextPress {
    node: NodeId,
    /// When it landed (`Touch::t`), and where in the page.
    t: f64,
    at: PointEpx,
}

/// A tap on a node that wires `on:double_click=`, kept until the next tap
/// (`Input::raise_double_click`).
#[derive(Debug)]
struct LastTap {
    node: NodeId,
    /// The item's key, on a row.
    key: Option<ItemKey>,
    /// When its press landed (`Touch::t`).
    began_at: f64,
}

/// A Button held down that repeats while held: when its next repeat is
/// due, and the waits after it.
///
/// Every wait is counted from the time the repeat before it was due, not
/// from the frame that sent it: the count a second is the one the file
/// writes at any frame rate.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Autorepeat {
    node: NodeId,
    /// The finger whose press repeats.
    finger: u64,
    /// The node's `on:autorepeat=` action.
    action: Action,
    /// Seconds until the next repeat is due; at or under 0, it is due.
    due_in_sec: f32,
    /// The wait after the next repeat.
    next_wait_sec: f32,
    /// How much shorter each wait is than the one before, while the pace
    /// speeds up.
    shorter_by_sec: f32,
    /// The shortest wait: the pace's top.
    shortest_wait_sec: f32,
}

impl Autorepeat {
    /// The repeat of a press on `node` by `finger`: the first after
    /// `after_sec`, then `from_per_sec` repeats a second, the waits
    /// shorter by the same step each time until `to_per_sec` a second,
    /// over `speed_up_sec` seconds.
    ///
    /// The waits while speeding up are a whole number, the one nearest
    /// to what fits in `speed_up_sec`: the speed-up ends within one wait
    /// of the written time.
    fn new(node: NodeId, finger: u64, action: Action, after_sec: f32, from_per_sec: f32, to_per_sec: f32, speed_up_sec: f32) -> Autorepeat {
        let (first_wait_sec, shortest_wait_sec) = (1.0 / from_per_sec, 1.0 / to_per_sec);
        let shorter_by_sec: f32 = if to_per_sec > from_per_sec && speed_up_sec > 0.0 {
            let waits: f32 = (2.0 * speed_up_sec / (first_wait_sec + shortest_wait_sec)).round().max(1.0);
            (first_wait_sec - shortest_wait_sec) / (waits - 1.0).max(1.0)
        } else {
            0.0
        };
        Autorepeat { node, finger, action, due_in_sec: after_sec, next_wait_sec: first_wait_sec, shorter_by_sec, shortest_wait_sec: shortest_wait_sec.min(first_wait_sec) }
    }
}

/// A glide (and/or a spring back from the edge) on one Scroll.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Fling {
    scroll: NodeId,
    /// Content velocity, epx/s (positive = the offset grows).
    v: [f32; 2],
    /// The unclamped position; its excess past the range is the overscroll.
    accum: [Epx; 2],
    /// Offset this machine last wrote for `scroll`. Another value there
    /// means code moved the scroll: glide stands down.
    shown: PointEpx,
}

/// Presses, or glides, alive at once: one kept inline, others in a list.
///
/// Needed because nearly every page has one finger down and one list
/// gliding at most. A plain `Vec` allocates for its first item, once per
/// page; `first` holds that item with no allocation.
#[derive(Debug)]
struct Held<T> {
    first: Option<T>,
    more: Vec<T>,
}

impl<T> Default for Held<T> {
    fn default() -> Held<T> {
        Held { first: None, more: Vec::new() }
    }
}

impl<T: Copy> Held<T> {
    fn is_empty(&self) -> bool {
        self.first.is_none() && self.more.is_empty()
    }

    fn iter(&self) -> impl Iterator<Item = &T> {
        self.first.iter().chain(self.more.iter())
    }

    fn put(&mut self, item: T) {
        if self.first.is_none() {
            self.first = Some(item);
        } else {
            self.more.push(item);
        }
    }

    /// Takes out the first item `is_it` accepts.
    fn take(&mut self, is_it: impl Fn(&T) -> bool) -> Option<T> {
        if self.first.as_ref().is_some_and(&is_it) {
            return self.first.take();
        }
        let at: usize = self.more.iter().position(is_it)?;
        Some(self.more.swap_remove(at))
    }

    /// Takes out any item; `None` when empty.
    fn take_any(&mut self) -> Option<T> {
        self.first.take().or_else(|| self.more.pop())
    }

    fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        self.first.iter_mut().chain(self.more.iter_mut())
    }
}

/// One keyboard event, in gogo's vocabulary — the shell maps the OS
/// keys here and the focused `Input` control consumes them (GPAR112).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum Key {
    Char(char),
    Backspace,
    Delete,
    Left,
    Right,
    Home,
    End,
    Enter,
    /// Focus traversal (GP26): file order, wrapping; `TabBack` is
    /// Shift-Tab.
    Tab,
    TabBack,
    /// Up/Down traverse by direction (Left/Right too, off a text
    /// field — an Input's caret claims those).
    Up,
    Down,
    /// On a row of a List or a Tree: the keyboard's cursor goes to the
    /// last row in view (Page Down) or the first (Page Up), and from
    /// there one view's length on.
    PageUp,
    PageDown,
    /// These three mean nothing to a control: they go to a `Surface` with
    /// `on:key=` alone (`Input::takes_every_key`). A host has its own use
    /// for Escape otherwise (TurboDot goes back, and a `Menu` that is open
    /// closes).
    Escape,
    Insert,
    /// F1 is `F(1)`. Heard by the items of a `Menu` too (`keys=F2`).
    F(u8),
    /// The key between the right Alt and Ctrl that opens the `Menu` of what
    /// has the keyboard, as Shift+F10 does.
    Menu,
}

impl Key {
    /// The keys that have a name, as a person writes them. The others are
    /// written as they are: `s`, `7`, `F2`.
    pub const NAMED: [(&'static str, Key); 16] = [
        ("Delete", Key::Delete),
        ("Backspace", Key::Backspace),
        ("Insert", Key::Insert),
        ("Enter", Key::Enter),
        ("Space", Key::Char(' ')),
        ("Home", Key::Home),
        ("End", Key::End),
        ("PageUp", Key::PageUp),
        ("PageDown", Key::PageDown),
        ("Left", Key::Left),
        ("Right", Key::Right),
        ("Up", Key::Up),
        ("Down", Key::Down),
        ("Escape", Key::Escape),
        ("Tab", Key::Tab),
        ("Menu", Key::Menu),
    ];

    /// The function key of that name: `F1` to `F24`.
    pub fn function_key(name: &str) -> Option<Key> {
        name.strip_prefix('F')?.parse().ok().filter(|number| (1..=24).contains(number)).map(Key::F)
    }
}

/// How a press picks a row of a List or a Tree with `select=many`
/// (`Input::press_row`). Under `select=one` every press is `Flip`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum RowPick {
    /// A finger's tap, Enter and Space: the row flips, and then opens
    /// (a Tree's) and is pressed.
    Flip,
    /// A mouse's plain click: this row alone is picked, and then opens
    /// and is pressed.
    Alone,
    /// A mouse's click with Ctrl: the row flips, and nothing more.
    FlipOnly,
    /// A mouse's click with Shift: the rows from the row picked last
    /// to this one, and nothing more. With Ctrl held too (`is_added`)
    /// the rows picked before stay picked.
    Range { is_added: bool },
}

/// The caret index a press at `x` means: the nearer character boundary
/// of the field's text, measured through the same `TextMeasure` the
/// layout used (the drawn text starts 8 epx into the plate — draw.rs's
/// inset).
fn index_from_x(page: &Page, rt: &Runtime, res: &Resolved, rects: &[RectEpx], measure: &dyn TextMeasure, node: NodeId, x: Epx) -> usize {
    let local: Epx = x - (rects[node].x + res.zoomed(node, crate::field::FIELD_SIDE));
    let font_size: Epx = res.text_size(page, node);
    let font_id = res.font(page, node).unwrap_or(crate::page::NO_STR);
    let font = if font_id == crate::page::NO_STR { None } else { Some(page.str(font_id)) };
    let text: &str = input_text(page, rt, node);
    let ends: Vec<usize> = text.char_indices().map(|(at, letter)| at + letter.len_utf8()).collect();
    let width = |end: usize| if end == 0 { Epx::ZERO } else { measure.measure(&text[..end], font_size, None, font).w };
    // The first letter whose middle is right of the press, by halves: a long
    // text is not measured up to each letter before it.
    let (mut low, mut high): (usize, usize) = (0, ends.len());
    while low < high {
        let at: usize = (low + high) / 2;
        let start: usize = at.checked_sub(1).map_or(0, |before| ends[before]);
        if local < (width(start) + width(ends[at])) / 2.0 {
            high = at;
        } else {
            low = at + 1;
        }
    }
    whole_letter(text, low)
}

/// The caret x for a char index — the inverse of `index_from_x`,
/// through the same shaping, so a drag handle sits exactly where the
/// selection edge draws.
fn x_from_index(page: &Page, rt: &Runtime, res: &Resolved, rects: &[RectEpx], measure: &dyn TextMeasure, node: NodeId, index: usize) -> Epx {
    let font_size: Epx = res.text_size(page, node);
    let font_id = res.font(page, node).unwrap_or(crate::page::NO_STR);
    let font = if font_id == crate::page::NO_STR { None } else { Some(page.str(font_id)) };
    let text: &str = input_text(page, rt, node);
    let w: Epx = measure.measure(&text[..byte_of(text, index)], font_size, None, font).w;
    rects[node].x + res.zoomed(node, crate::field::FIELD_SIDE) + w
}

/// The letter a press at `at` puts the caret of the Input `node` before:
/// on its line in a field of many lines (`crate::field`), `index_from_x`
/// in one of one line.
#[allow(clippy::too_many_arguments)]
fn index_under(page: &Page, rt: &Runtime, res: &Resolved, rects: &[RectEpx], measure: &dyn TextMeasure, node: NodeId, at: PointEpx) -> usize {
    match crate::field::view_of(page, node) {
        Some(view) => whole_letter(input_text(page, rt, node), view.index_at(at - rects[node].origin())),
        None => index_from_x(page, rt, res, rects, measure, node, at.x),
    }
}

/// The point a selection handle at letter `index` of the Input `node`
/// hangs from: the bottom of the letter's line in a field of many lines,
/// the field's bottom in one of one line.
#[allow(clippy::too_many_arguments)]
fn handle_point(page: &Page, rt: &Runtime, res: &Resolved, rects: &[RectEpx], measure: &dyn TextMeasure, node: NodeId, index: usize) -> PointEpx {
    let rect: RectEpx = rects[node];
    match crate::field::view_of(page, node) {
        Some(view) => {
            let caret: RectEpx = view.caret_rect(index);
            PointEpx { x: rect.x + caret.x, y: rect.y + caret.bottom() }
        }
        None => PointEpx { x: x_from_index(page, rt, res, rects, measure, node, index), y: rect.bottom() },
    }
}

/// How `k` moves the caret of a field of many lines between its lines;
/// `None` for a key that does not.
fn line_move(k: Key, mods: Mods) -> Option<LineMove> {
    Some(match k {
        Key::Up => LineMove::Up,
        Key::Down => LineMove::Down,
        Key::PageUp => LineMove::PageUp,
        Key::PageDown => LineMove::PageDown,
        Key::Home if mods.ctrl => LineMove::TextStart,
        Key::End if mods.ctrl => LineMove::TextEnd,
        Key::Home => LineMove::LineStart,
        Key::End => LineMove::LineEnd,
        _ => return None,
    })
}

/// The letters (`char`) of `text` that a double click at place `index`
/// selects: a word, marks or spaces side by side, as in a Document.
fn word_at(text: &str, index: usize) -> (usize, usize) {
    let word: Range<SourceByte> = word_around(text, SourceByte(byte_of(text, index)));
    (letters_before(text, word.start), letters_before(text, word.end))
}

/// The field's text as shown: the last code write, else the file's word.
pub(crate) fn input_text<'a>(page: &'a Page, rt: &Runtime, node: NodeId) -> &'a str {
    match text_value(page, rt, node) {
        Value::VText { text, .. } => page.str(text),
        _ => "",
    }
}

/// The byte of `text` that letter (`char`) `index` starts at; its length for
/// one past the end.
fn byte_of(text: &str, index: usize) -> usize {
    text.char_indices().nth(index).map_or(text.len(), |(byte, _)| byte)
}

/// How many letters (`char`) of `text` are before `at`: `byte_of`, the other
/// way.
fn letters_before(text: &str, at: SourceByte) -> usize {
    text[..at.0].chars().count()
}

/// The place at or before letter (`char`) `index` of `text` where a caret can
/// stand: never inside an emoji of many parts.
fn whole_letter(text: &str, index: usize) -> usize {
    letters_before(text, letter_start(text, SourceByte(byte_of(text, index))))
}

/// The place after the letter at place `index` of `text`, with all an emoji is
/// made of.
fn letter_after(text: &str, index: usize) -> usize {
    (index + 1..text.chars().count()).find(|at| whole_letter(text, *at) == *at).unwrap_or(text.chars().count())
}

/// What key `k` with `mods` held does in a field, as in a Document that is
/// typed in (`document::edit::edit_key`), but for what is about code and for
/// more carets than one. `None` for a key it has no use for.
fn field_key(k: Key, mods: Mods) -> Option<EditKey> {
    if let Key::Char(letter) = k && !mods.ctrl {
        return (!letter.is_control()).then_some(EditKey::Type(letter));
    }
    let EditKey::Run(command) = edit_key(k, mods)? else { return None };
    // A field of one line has one row; one of many lines had its turn
    // (`move_between_lines`).
    let in_one_row = |to: Move| match to {
        Move::RowStart => Move::TextStart,
        Move::RowEnd => Move::TextEnd,
        to => to,
    };
    let command: EditCommand = match command {
        EditCommand::Move(to) => EditCommand::Move(in_one_row(to)),
        EditCommand::Select(to) => EditCommand::Select(in_one_row(to)),
        command => command,
    };
    let is_used: bool = matches!(
        command,
        EditCommand::Move(Move::Left | Move::Right | Move::WordLeft | Move::WordRight | Move::TextStart | Move::TextEnd)
            | EditCommand::Select(Move::Left | Move::Right | Move::WordLeft | Move::WordRight | Move::TextStart | Move::TextEnd)
            | EditCommand::Delete(Move::Left | Move::Right | Move::WordLeft | Move::WordRight)
            | EditCommand::Undo
            | EditCommand::Redo
            | EditCommand::SelectAll
    );
    is_used.then_some(EditKey::Run(command))
}

/// The most characters `field` takes: its `max_length=` as code wrote it
/// last, else as the file says it; no limit when absent or 0.
fn max_length(page: &Page, rt: &Runtime, field: NodeId) -> usize {
    let written: Option<Value> = rt.writes.iter().rev().find(|(n, p)| *n == field && p.key == PropKey::MaxLength).map(|(_, p)| p.value);
    match written.or_else(|| page.prop(field, PropKey::MaxLength)) {
        Some(Value::VNum(n)) if n > 0.0 => n as usize,
        _ => usize::MAX,
    }
}

/// The `Value` the field's events carry.
fn text_value(page: &Page, rt: &Runtime, node: NodeId) -> Value {
    rt.writes.iter().rev().find(|(n, p)| *n == node && p.key == PropKey::Text).map(|(_, p)| p.value).or_else(|| page.prop(node, PropKey::Text)).unwrap_or(Value::VText { text: NO_STR, key: NO_KEY })
}

/// The fixed end of what is selected in a field.
///
/// Needed so whoever selects says at once whether a finger did: kept apart from
/// the selection, that outlived it, and the next one, of a key or of code, had a
/// finger's handles.
#[derive(Clone, Copy, Debug)]
struct Anchor {
    /// In chars into the field's text.
    at: usize,
    /// A finger's selection, with two handles to drag (`Runtime::sel_handles`).
    has_handles: bool,
}

#[derive(Debug, Default)]
pub struct Input {
    /// The input behaviors (GP53): gogo's own, then the host's.
    registry: Registry,
    /// Each Toolbar with the tool the keyboard was on last there: Tab
    /// comes back to it (`tab_past_toolbars`).
    toolbar_tools: Vec<(NodeId, NodeId)>,
    /// One press per pointer that is down (`Press::id`). A node holds one
    /// pointer at a time: second finger on a held node gets no press.
    presses: Held<Press>,
    /// One glide per Scroll that glides.
    flings: Held<Fling>,
    /// One per Button held down that repeats while held.
    autorepeats: Vec<Autorepeat>,
    /// The `autorepeat` events counted by `tick`, until the host takes
    /// them (`take_autorepeats`).
    autorepeat_events: EventList,
    /// The keyboard focus owner — any reachable box (GP26); keystrokes
    /// edit it when it's an Input, and a tap off every reachable box is
    /// the focus-loss commit door (GPAR112).
    focus: Option<NodeId>,
    /// D129 visible focus: the ring (the FOCUSED bit) shows when focus
    /// arrived BY KEY — a tap parks focus without ring residue; caret
    /// controls (Input) always warrant one.
    focus_visible: bool,
    /// The box under the mouse (the hit-test top; its whole ancestor
    /// chain holds the HOVERED bit). None on touch devices — only the
    /// shell's mouse motion sets it.
    hover: Option<NodeId>,
    /// `on:hover=` action of `hover`, read once when `hover` changes: a
    /// mouse move over a box without the word looks up nothing.
    hover_action: Option<Action>,
    /// Where pointer was at its last hover sample, page's space.
    hover_last: PointEpx,
    /// Boxes moved under the mouse while something pressed
    /// (`look_under_mouse`).
    is_hover_late: bool,
    /// The scroll bar the mouse holds.
    bar_drag: Option<BarDrag>,
    /// The box that scrolls a page at a time, after a press beside its bar's
    /// grabber.
    page_scroll: Option<PageScroll>,
    /// The press now fed goes to what is under a strip's bar
    /// (`wait_on_strip_bar`): the bar does not take it again.
    is_pressing_under_bar: bool,
    /// The Splitter a pointer holds.
    split_drag: Option<SplitDrag>,
    /// The last step a key made on a Splitter.
    split_key: Option<LastKeyStep>,
    /// The tab a pointer drags.
    tab_drag: Option<TabDrag>,
    /// The cursor the mouse shows where it hovers (`mouse_cursor`).
    mouse_cursor: MouseCursor,
    /// The cursor the code of a Surface asked for over it
    /// (`set_surface_cursor`).
    surface_cursors: Vec<(NodeId, MouseCursor)>,
    /// Device pixels per epx (`set_px_per_epx`).
    px_per_epx: PxPerEpx,
    /// The host's windows follow the pointer
    /// (`set_can_windows_follow_pointer`).
    can_windows_follow_pointer: bool,
    /// The editor of the field a person typed in last, with its undo, and
    /// which field that is (`edit_of`). Made at the first key that needs it.
    field: Option<(NodeId, Box<TextEdit>)>,
    /// The caret, in CHARS into the field's text.
    caret: usize,
    /// The selection's FIXED end — `None` = nothing selected.
    /// The caret is always the moving end (Shift+arrows, a mouse drag),
    /// so extending and shrinking need no cases: one anchor, one mover.
    anchor: Option<Anchor>,
    /// The row a range starts from under `select=many`: the List or the
    /// Tree, and the key of the row picked last there by a tap, a click,
    /// Enter or Space. A click or an arrow with Shift picks from it to
    /// the row it lands on.
    ///
    /// Kept by key, as the selection is: the row may be handed again in
    /// another place.
    range_anchor: Option<(NodeId, ItemKey)>,
    /// The last press that landed in a field or a Document: a second one on
    /// the same place in a row (`follows_text_press`) selects the word under it.
    last_text_press: Option<TextPress>,
    /// The last tap, when its node wires `on:double_click=`: a second one
    /// on it in a row (`is_in_a_row`) is a double click.
    last_tap: Option<LastTap>,
    /// The tab the last press on one picked. `None`: the last press was on the
    /// tab picked already.
    ///
    /// Needed so a double click on another tab is a pick, and its second click
    /// no `reselect`.
    tab_pick: Option<PickedTab>,
    /// How far apart two presses of the mouse may land and still be a double
    /// click (`set_double_click_time`). `None`: nobody said, `DOUBLE_CLICK`.
    double_click_time: Option<Duration>,
    /// Seconds the current field press has held still — at LONG_PRESS_S
    /// it matures (word-select + the edit bar). Reset on Down.
    hold: f32,
    /// Where the current field press landed (chars) — the long-press
    /// selects the word THERE, not wherever the finger drifted.
    press_index: usize,
    /// How far right Up and Down aim in a field of many lines
    /// (`field::moved_caret`), from the first of them to the next other key.
    goal_x: Option<Epx>,
    /// The grabbed selection handle mid-drag (`true` = the HI end);
    /// `None` between grabs.
    drag_handle: Option<bool>,
    /// How many presses in a row (`follows_text_press`) landed on one place of
    /// a Document: 1 selects a letter's place, 2 a word, 3 a block.
    clicks: u8,
    /// The pointer whose press on a Document selects its words: the
    /// mouse's, a finger's after its long press, a handle's. `None`
    /// between such presses.
    ///
    /// Needed apart from the press's scroll: a finger's sideways drag on
    /// a Document scrolls nothing either, and must select nothing.
    selecting: Option<u64>,
    /// The text at focus (or the last commit): `change` fires once per
    /// genuine transition — the shipped changed-means-CHANGED law.
    committed: String,
    /// A finger that lies still where a Menu opens (`tick_menu_hold`).
    menu_hold: Option<menu::MenuHold>,
}

/// A scroll bar the mouse holds: by its grabber, or beside it.
#[derive(Clone, Copy, Debug)]
struct BarDrag {
    /// The pointer that holds it.
    id: u64,
    /// The box the bar is of.
    node: NodeId,
    is_sideways: bool,
    /// How far from the grabber's start the mouse took it. `None`: it was
    /// pressed beside the grabber, and the box scrolls towards the mouse
    /// (`PageScroll`).
    held_at: Option<Epx>,
    /// The press on a bar over a strip that has not moved yet: let go now, it
    /// is a press on what is under the bar (`Bar::is_over_strip`).
    still: Option<Touch>,
}

/// A box that scrolls towards the mouse, a page at a time, for as long as the
/// bar is pressed beside its grabber. It glides, so the reader sees which way
/// the content went.
#[derive(Clone, Copy, Debug)]
struct PageScroll {
    node: NodeId,
    is_sideways: bool,
    /// Towards the end of the content, and not to its start.
    is_to_end: bool,
    /// The offset it glides to.
    to: Epx,
    /// The offset it last wrote. Another value there means that code or the
    /// wheel moved the box: the glide stands down.
    shown: Epx,
    /// Seconds until the next page. `None`: the mouse let go, and the glide
    /// ends at `to`.
    next_in_sec: Option<f32>,
}

/// How long a press beside a grabber lasts until the second page comes.
const SECOND_PAGE_AFTER_SEC: f32 = 0.4;
/// How long each page after that takes.
const NEXT_PAGE_AFTER_SEC: f32 = 0.08;
/// How soon a page's glide is two thirds of its way.
const PAGE_GLIDE_SEC: f32 = 0.04;

/// How far the mouse moves with a strip's bar pressed before it drags the bar.
const STRIP_BAR_SLOP_EPX: Epx = Epx(3.0);

/// Where the box `node` scrolls to from the offset `from`: a page towards
/// `along`, the mouse's place along its `bar`, and no further once the grabber
/// is there.
fn next_page(page: &Page, rects: &[RectEpx], node: NodeId, bar: &Bar, along: Epx, from: Epx, is_to_end: bool) -> Epx {
    if bar.has_reached(along, from, is_to_end) {
        return from;
    }
    let view: RectEpx = crate::layout::viewport_of(page, rects, node);
    let by: Epx = page_length(if bar.is_sideways { view.w } else { view.h });
    (if is_to_end { from + by } else { from - by }).clamp(Epx::ZERO, bar.range.max(Epx::ZERO))
}

/// The panes of the Splitter `bar`, as the frame `f` has them.
fn panes_of(page: &Page, f: Frame<'_>, bar: NodeId) -> Option<Panes> {
    let split: SplitBar = crate::splitter::bars(page, f.look()).copied().find(|split| split.bar == bar)?;
    Panes::read(page, f.look(), f.rects(), split)
}

/// `at`, a place on the page as drawn, where the layout has it: an anim may
/// have moved `node`.
fn place_in_layout(page: &Page, f: Frame<'_>, node: NodeId, at: PointEpx) -> PointEpx {
    let shift: DrawnShift = crate::draw::drawn_shift(page, f, node);
    PointEpx { x: at.x - shift.offset_x, y: at.y - shift.offset_y }
}

/// The scroll bar under `at`, where `over` is the node the mouse is over:
/// of the innermost box around it that has one there.
///
/// Needed from the node the mouse is over: a plate that lies over a List
/// covers the List's bar too.
fn bar_at(page: &Page, rt: &Runtime, f: Frame<'_>, over: Option<NodeId>, at: PointEpx) -> Option<(NodeId, Bar, PointEpx)> {
    let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
    let mut next: NodeId = over?;
    while next != NO_NODE {
        let node: NodeId = next;
        next = res.placed_parent(page, node);
        if !page.nodes[node].kind.is_scroller() {
            continue;
        }
        let mode: Option<Bars> = Bars::read(res, page, node, PropKey::Bars);
        if mode == Some(Bars::Never) {
            continue;
        }
        // Where the box is drawn, which an anim may have moved.
        let shift: DrawnShift = crate::draw::drawn_shift(page, f, node);
        let at: PointEpx = PointEpx { x: at.x - shift.offset_x, y: at.y - shift.offset_y };
        if !is_by_an_edge(rects[node], res.zoom_of(node), at) {
            continue;
        }
        if let Some(bar) = bars_of(page, res, rects, node, rt.scroll_bars.is_thin, mode == Some(Bars::Always)).into_iter().flatten().find(|bar| bar.track.contains(at)) {
            return Some((node, bar, at));
        }
    }
    None
}

/// The Document whose selection handle is under `at`, and which end it
/// hangs from (`true` the end): a handle's circle and the room around it
/// to grab it. Both ends in reach: the nearer one.
///
/// Needed before a press finds what is under it: a handle hangs below
/// the words, over whatever is there.
fn document_handle_at(page: &Page, rects: &[RectEpx], at: PointEpx) -> Option<(NodeId, bool)> {
    for view in &page.documents {
        let Some(rect) = rects.get(view.node.index()) else { continue };
        let [start, end]: [Option<PointEpx>; 2] = view.handle_points();
        let reach = |point: Option<PointEpx>| -> Option<Epx> {
            let point: PointEpx = point?;
            let circle: RectEpx = sel_handle_rect(rect.y + point.y, rect.x + point.x, SEL_HANDLE_EPX);
            let grab: RectEpx = RectEpx { x: circle.x - SEL_HANDLE_GRAB_EPX, y: circle.y - SEL_HANDLE_GRAB_EPX, w: circle.w + SEL_HANDLE_GRAB_EPX * 2.0, h: circle.h + SEL_HANDLE_GRAB_EPX * 2.0 };
            grab.contains(at).then(|| (at.x - (rect.x + point.x)).abs())
        };
        match (reach(start), reach(end)) {
            (Some(to_start), Some(to_end)) => return Some((view.node, to_end <= to_start)),
            (None, Some(_)) => return Some((view.node, true)),
            (Some(_), None) => return Some((view.node, false)),
            (None, None) => {}
        }
    }
    None
}

/// Whether `node` hears each button of the mouse: it has `on:pointer=` (or
/// `on:pointer_multi=`) and says `mouse_buttons=any`.
///
/// Needed by a host with a use of its own for the middle button: over such a
/// box the button is the box's.
pub fn takes_every_button(page: &Page, look: &Resolved, node: NodeId) -> bool {
    pointer_wire(page, node).is_some() && look.ident(page, node, PropKey::MouseButtons) == Some("any")
}

/// Action of `node`'s pointer wire, and whether that wire takes every
/// finger: `on:pointer=` (false) or `on:pointer_multi=` (true). A node
/// writes one of the two (G0086).
///
/// Needed in one place so a press, the captured mouse and the
/// one-finger rule all read the same two words.
///
/// Returns `None` for a node with neither.
fn pointer_wire(page: &Page, node: NodeId) -> Option<(Action, bool)> {
    match event_action(page, node, "pointer") {
        Some(action) => Some((action, false)),
        None => event_action(page, node, "pointer_multi").map(|action| (action, true)),
    }
}

/// Says once, in a debug build, that a second finger on `node` was
/// dropped, and the word that takes it.
///
/// Needed because the drop is silent: a page whose code wants a pinch
/// on an `on:pointer=` box sees one finger arrive and no reason why.
///
/// Prints nothing in a release build, and nothing after the first time.
fn say_once_a_finger_was_dropped(page: &Page, node: NodeId) {
    #[cfg(debug_assertions)]
    {
        static WAS_SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !WAS_SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
            eprintln!("gogo: a second finger on `{}` was dropped: `on:pointer=` takes one finger at a time. Write `on:pointer_multi=` on its line to take every finger.", page.str(page.nodes[node].name));
        }
    }
    #[cfg(not(debug_assertions))]
    let _ = (page, node);
}

/// Says once, in a debug build, that the press on `held` ended because a
/// second finger came down on `multi_box` or inside it.
///
/// Needed because nothing on screen says why a control let go: the file
/// has the control inside a box with `on:pointer_multi=`.
///
/// Prints nothing in a release build, and nothing after the first time.
fn say_once_a_press_ended_for_two_fingers(page: &Page, multi_box: NodeId, held: NodeId) {
    #[cfg(debug_assertions)]
    {
        static WAS_SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
        if !WAS_SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
            eprintln!("gogo: the press on `{}` ended: a second finger came down on `{}` or inside it, and `on:pointer_multi=` gives that box both fingers. A control that must keep its finger goes beside the box in the file, not inside it.", page.str(page.nodes[held].name), page.str(page.nodes[multi_box].name));
        }
    }
    #[cfg(not(debug_assertions))]
    let _ = (page, multi_box, held);
}

/// The action the file wires to `event` on `node`.
///
/// A List's row with no handler of its own answers with the handler its
/// List names (`List picker on:activate=pick`): one line on the List
/// serves every row, and the event still names the row.
pub(crate) fn event_action(page: &Page, node: NodeId, event: &str) -> Option<Action> {
    let id = page.intern_lookup(event);
    let wired = |n: NodeId| -> Option<Action> {
        let (first, count) = page.nodes[n].handlers;
        page.handlers[first as usize..(first + count) as usize].iter().find(|h| h.event == id).map(|h| h.action)
    };
    let own: Option<Action> = wired(node);
    if own.is_some() || !page.nodes[node].kind.is_row() {
        return own;
    }
    // The List that WROTE the row, by the file's nesting.
    let mut a: NodeId = page.declared_parent(node);
    while a != NO_NODE {
        if page.nodes[a].kind.holds_rows() || page.nodes[a].kind == Kind::Dock {
            return wired(a);
        }
        a = page.declared_parent(a);
    }
    None
}

/// Keyboard-reachable RIGHT NOW: a node that takes the keyboard focus
/// (`Runtime::takes_keys`: the compile-baked `focusable` flag and a
/// `keyboard_target=off` code wrote) minus the runtime facts — disabled
/// (an ancestor's counts) and hidden (own or an ancestor's — the tap
/// path's `gone`/`hidden` pair, so a repeat's template and unshown rows
/// and a presence mark are skipped exactly like a `visibility=` word).
fn reachable(page: &Page, rt: &Runtime, res: &Resolved, node: NodeId) -> bool {
    rt.takes_keys(page, node) && !rt.disabled(page, node) && !is_out_of_sight(page, res, node)
}

/// Whether Tab stops at `node`: it takes the keyboard, or is a Label with a
/// link in it. The arrows go by `reachable` alone: they go from control to
/// control, and a sentence is none.
fn is_tab_stop(page: &Page, rt: &Runtime, res: &Resolved, node: NodeId) -> bool {
    reachable(page, rt, res, node) || (links::has_link(page, rt, res, node) && !rt.disabled(page, node) && !is_out_of_sight(page, res, node))
}

/// The first Tab stop among `nodes`, a walk of the placed tree, with the
/// nodes under `past` left out (`Input::tab_target`).
fn first_stop(page: &Page, rt: &Runtime, res: &Resolved, nodes: impl Iterator<Item = NodeId>, mut past: Option<NodeId>) -> Option<(RowAt, u32)> {
    for node in nodes {
        if past.is_some_and(|box_left| res.tree.is_under(node, box_left)) {
            continue;
        }
        past = None;
        if res.row_window(node).is_some() {
            if let Some(stop) = rt.items_shown(node).find_map(|item| stop_in_item(page, rt, res, item, false)) {
                return Some(stop);
            }
            past = Some(node);
        } else if is_tab_stop(page, rt, res, node) {
            return Some((RowAt::Made(node), 0));
        }
    }
    None
}

/// The Toolbar `node` is a tool of, however deep in it; `None` when it is
/// in none.
fn toolbar_of(page: &Page, res: &Resolved, node: NodeId) -> Option<NodeId> {
    let mut at: NodeId = res.placed_parent(page, node);
    while at != NO_NODE {
        if page.nodes[at].kind == Kind::Toolbar {
            return Some(at);
        }
        at = res.placed_parent(page, at);
    }
    None
}

/// The last Tab stop under `root` before the node `until`; the last of
/// all with no `until`.
fn last_stop(page: &Page, rt: &Runtime, res: &Resolved, root: NodeId, until: Option<NodeId>) -> Option<(RowAt, u32)> {
    let mut last: Option<(RowAt, u32)> = None;
    let mut past: Option<NodeId> = None;
    for node in res.tree.subtree(root) {
        if Some(node) == until {
            break;
        }
        if past.is_some_and(|box_left| res.tree.is_under(node, box_left)) {
            continue;
        }
        past = None;
        if res.row_window(node).is_some() {
            last = rt.items_shown(node).rev().find_map(|item| stop_in_item(page, rt, res, item, true)).or(last);
            past = Some(node);
        } else if is_tab_stop(page, rt, res, node) {
            last = Some((RowAt::Made(node), 0));
        }
    }
    last
}

/// The first Tab stop in the row of `item`, or its last (`is_last`).
///
/// An item out of view has no row to look in. The answer is then read
/// off a row of the same type, which has the same nodes.
fn stop_in_item(page: &Page, rt: &Runtime, res: &Resolved, item: RowAt, is_last: bool) -> Option<(RowAt, u32)> {
    if rt.is_item_disabled(item) == Some(true) {
        return None;
    }
    let Some(row) = rt.row_like(page, item) else { return is_row_reachable(page, rt, res, item).then_some((item, 0)) };
    let mut stops = res.tree.subtree(row).filter(|node| is_tab_stop(page, rt, res, *node));
    let found: NodeId = if is_last { stops.last()? } else { stops.next()? };
    // The nodes of a row lie one after the other, its own first.
    Some((item, (found.index() - row.index()) as u32))
}

/// `reachable` for a row of a List, made or not: one that is not made is
/// passed when its item says it is disabled.
fn is_row_reachable(page: &Page, rt: &Runtime, res: &Resolved, row: RowAt) -> bool {
    match row {
        RowAt::Made(node) => reachable(page, rt, res, node),
        RowAt::Item { .. } => rt.is_item_disabled(row) == Some(false) && rt.takes_item_keys(page, row),
    }
}

/// The row the Down key (`is_down`) or the Up key goes to from `node`, a
/// row of a List with `row_height=`: the next one the keyboard reaches
/// by the order of the items.
///
/// Needed because such a List has no row for an item out of view, so a
/// search among the boxes ends at the view's edge.
///
/// Returns `None` for a row of any other List, and at the last row that
/// way: the search among the boxes goes on from there, to what lies
/// outside the List.
fn row_beside(page: &Page, rt: &Runtime, res: &Resolved, node: NodeId, is_down: bool) -> Option<RowAt> {
    let from: RowAt = rt.row_at(page, node);
    if !page.nodes[node].kind.is_row() || !rt.has_windowed_rows(page, list_ancestor(page, node)?) {
        return None;
    }
    let rows: Vec<RowAt> = rt.rows_in_order(page, list_ancestor(page, node)?);
    let at: usize = rows.iter().position(|row| *row == from)?;
    if is_down { rows[at + 1..].iter().copied().find(|row| is_row_reachable(page, rt, res, *row)) } else { rows[..at].iter().rev().copied().find(|row| is_row_reachable(page, rt, res, *row)) }
}

/// Whether `node` is not shown: gone or hidden by its own line, or
/// inside a box that is.
///
/// Needed because a hidden Panel's Button reads neither gone nor hidden
/// on its own line: a check of the Button alone would let a key reach
/// it, and a held Button go on repeating out of sight.
///
/// The walk follows PLACED parents: a seated box is shown under its
/// host, not under the parent that wrote it (B25).
pub(crate) fn is_out_of_sight(page: &Page, res: &Resolved, node: NodeId) -> bool {
    // A `Run` is shown where its Label is (the one it is written in: a
    // `Run` takes no seat): its own line says `gone`, as it takes no
    // room of its own.
    let mut n: NodeId = if page.nodes[node].kind == Kind::Run { page.declared_parent(node) } else { node };
    loop {
        // `is_off`: a row a List made for an item it has no more.
        if res.gone(page, n) || res.hidden(page, n) || res.tree.is_off(n) {
            return true;
        }
        let p: NodeId = res.placed_parent(page, n);
        if p == NO_NODE {
            return false;
        }
        n = p;
    }
}

/// Does the focused `node` answer a key: it is not disabled, and it is
/// still a keyboard target.
///
/// Needed because both can change while the node holds the focus (code
/// disables it, or writes `keyboard_target=off` on it): the node keeps
/// its place, so Tab goes on from it, and every other key does nothing.
fn hears_keys(page: &Page, rt: &Runtime, node: NodeId) -> bool {
    !rt.disabled(page, node) && rt.takes_keys(page, node)
}

/// Writes a state bit on `node` and every PLACED ancestor — the
/// looking-up states: `focus_within` (D129) and `hovered` (the chain
/// reading, user call 2026-09-02 — the game staple: a settings row
/// lights while its inner slider is key-focused or under the mouse). The
/// chain climbs the drawn tree, so a seat host lights for its seated
/// child (B25); it reads the Runtime's seat copy because `reset` and
/// `unhover` hold no `Resolved`.
fn set_chain(page: &Page, rt: &mut Runtime, node: NodeId, bit: u16, on: bool) {
    let mut n = node;
    loop {
        rt.set_state(n, bit, on);
        let p = rt.placed_parent(page, n);
        if p == NO_NODE {
            return;
        }
        n = p;
    }
}

/// The innermost Scroll/List `node` is laid out inside — placed, so a
/// seated row pans the Scroll it sits in (B25).
fn scroll_ancestor(page: &Page, res: &Resolved, node: NodeId) -> Option<NodeId> {
    let mut n = res.placed_parent(page, node);
    while n != NO_NODE {
        if page.nodes[n].kind.is_scroller() {
            return Some(n);
        }
        n = res.placed_parent(page, n);
    }
    None
}

/// The `Tab` that `node` is, or is in: the tab a press on `node` is on.
pub(crate) fn tab_above(page: &Page, node: NodeId) -> Option<NodeId> {
    let mut at: NodeId = node;
    while at != NO_NODE {
        match page.nodes[at].kind {
            Kind::Tab => return Some(at),
            Kind::Tabs | Kind::Dock => return None,
            _ => at = page.declared_parent(at),
        }
    }
    None
}

/// Whether the user can ask to close `tab`: not a pane a Dock's file writes
/// out, which is there as long as its page.
fn is_closable(page: &Page, tab: NodeId) -> bool {
    let pane: NodeId = page.declared_parent(tab);
    pane == NO_NODE || page.nodes[pane].kind != Kind::Pane || page.nodes[page.declared_parent(pane)].kind == Kind::Repeat
}

/// The List a row belongs to — the selection owner a tap reports to.
/// Declared on purpose: the List that WROTE the row owns its selection,
/// wherever a seat moves the row. A pane's tab belongs to its Dock.
pub(crate) fn list_ancestor(page: &Page, node: NodeId) -> Option<NodeId> {
    let mut n = page.declared_parent(node);
    while n != NO_NODE {
        if page.nodes[n].kind.holds_rows() || page.nodes[n].kind == Kind::Dock {
            return Some(n);
        }
        n = page.declared_parent(n);
    }
    None
}

/// Is `node` inside `root`'s PLACED subtree (`root` itself counts)? The
/// fling-catch uses it: only a touch that lands ON the gliding Scroll
/// stops the glide — chrome drawn over it keeps its own press (D130).
fn within(page: &Page, res: &Resolved, node: NodeId, root: NodeId) -> bool {
    res.placed_is_under(page, node, root)
}

/// The innermost Scroll around `node` (`node` itself counts) that scrolls
/// the way the finger committed to AND has somewhere to go on that axis
/// (an enabled axis with nothing overflowing can't take a drag — GP36:
/// axis inference enables every non-hug axis, so a fitting axis must not
/// steal the press); `None` = nothing here scrolls that way.
fn scroll_taker(page: &Page, res: &Resolved, rects: &[RectEpx], node: NodeId, vertical: bool) -> Option<NodeId> {
    let mut n = node;
    while n != NO_NODE {
        if page.nodes[n].kind.is_scroller() {
            let axes = scroll_axes(page, res, n);
            let range = scroll_range(page, res, rects, n);
            if (if vertical { axes.1 } else { axes.0 }) && (if vertical { range[1] } else { range[0] }) > Epx(0.0) {
                return Some(n);
            }
        }
        // Placed: the finger drags the Scroll the box is laid out in (B25).
        n = res.placed_parent(page, n);
    }
    None
}

/// How far a Scroll's content can move: (max_x, max_y) in epx. The
/// content is the UNION of the children's rects — a Scroll's one content
/// box, or a List's whole stacked body (a `repeat` stands for its rows;
/// statics move with them, one doctrine both ways).
pub(crate) fn scroll_range(page: &Page, res: &Resolved, rects: &[RectEpx], scroll: NodeId) -> [Epx; 2] {
    scroll_range_grown(page, res, rects, scroll, Epx::ZERO)
}

/// `scroll_range` with the rows a List with `row_height=` has now, and
/// not the ones the last layout placed.
fn scroll_range_now(page: &Page, rt: &Runtime, res: &Resolved, rects: &[RectEpx], scroll: NodeId) -> [Epx; 2] {
    scroll_range_grown(page, res, rects, scroll, rt.rows_growth(page, scroll, rects))
}

/// `scroll_range` of content that is `growth` longer than `rects` says.
fn scroll_range_grown(page: &Page, res: &Resolved, rects: &[RectEpx], scroll: NodeId, growth: Epx) -> [Epx; 2] {
    // A Document's text is no node: its lay-out knows how far it goes.
    if page.nodes[scroll].kind == Kind::Document {
        return page.documents.iter().find(|view| view.node == scroll).map_or([Epx::ZERO; 2], |view| [view.sideways_range, view.scroll_range]);
    }
    let viewport = crate::layout::viewport_of(page, rects, scroll);
    // What moves in a Dock's bar with a box after its tabs: the tabs.
    let scroll: NodeId = crate::dock::bar_end(page, scroll).and_then(|_| crate::layout::rows_box(page, scroll)).unwrap_or(scroll);
    let (mut lo, mut hi): ([Epx; 2], [Epx; 2]) = ([Epx(f32::MAX); 2], [Epx(f32::MIN); 2]);
    let mut any = false;
    let mut fold = |c: NodeId| {
        let r = rects[c];
        if r.w <= Epx(0.0) && r.h <= Epx(0.0) {
            return;
        }
        any = true;
        lo[0] = lo[0].min(r.x);
        lo[1] = lo[1].min(r.y);
        hi[0] = hi[0].max(r.right());
        hi[1] = hi[1].max(r.bottom());
    };
    for c in res.children(page, scroll) {
        // The box of a List's `repeat` is all its rows, made or not, when
        // the List has `row_height=`; any other `repeat` has no box.
        if page.nodes[c].kind == Kind::Repeat && res.row_window(c).is_none() {
            res.children(page, c).for_each(&mut fold);
        } else {
            fold(c);
        }
    }
    if !any {
        return [Epx::ZERO; 2];
    }
    let (lane_across, lane_beside): (Epx, Epx) = crate::layout::lanes_of_both_ways(page, res, scroll);
    [(hi[0] - lo[0] - (viewport.w - lane_beside)).max(Epx::ZERO), (hi[1] - lo[1] + growth - (viewport.h - lane_across)).max(Epx::ZERO)]
}

/// Which axes a Scroll pans: `allow=` when present, else the triad reading
/// (`layout::scroll_axes_of`, the one rule).
fn scroll_axes(page: &Page, res: &Resolved, scroll: NodeId) -> (bool, bool) {
    crate::layout::scroll_axes_of(page, res, scroll)
}

/// Diminishing overscroll: excess epx → shown epx. `OVERSCROLL_GIVE` slope
/// at the edge, flattening toward a quarter of the viewport span.
fn soft(raw: Epx, span: Epx) -> Epx {
    if raw == Epx::ZERO {
        return Epx::ZERO;
    }
    let cap: Epx = (span * 0.25).max(Epx(1.0));
    cap * (OVERSCROLL_GIVE * raw / cap).tanh()
}

/// Splits an unclamped position into the clamped offset plus the softened
/// overscroll the content shows; writes it; returns the raw excess.
fn apply_accum(rt: &mut Runtime, rects: &[RectEpx], scroll: NodeId, range: [Epx; 2], axes: (bool, bool), accum: &mut [Epx; 2]) -> [Epx; 2] {
    let viewport = rects[scroll];
    let mut raw: [Epx; 2] = [Epx::ZERO; 2];
    let mut shown: [Epx; 2] = [Epx::ZERO; 2];
    for i in 0..2 {
        let on = if i == 0 { axes.0 } else { axes.1 };
        let clamped: Epx = accum[i].clamp(Epx::ZERO, range[i]);
        if !on {
            // A disabled axis never overscrolls.
            accum[i] = clamped;
        }
        raw[i] = accum[i] - clamped;
        shown[i] = clamped + soft(raw[i], if i == 0 { viewport.w } else { viewport.h });
    }
    let shown: PointEpx = PointEpx::from_array(shown);
    if rt.scroll[scroll] != shown {
        rt.scroll[scroll] = shown;
        rt.dirty = true;
    }
    raw
}

fn slider_value(page: &Page, res: &Resolved, rects: &[RectEpx], node: NodeId, x: Epx) -> f32 {
    let min = res.num(page, node, PropKey::Min).unwrap_or(0.0);
    let max = res.num(page, node, PropKey::Max).unwrap_or(100.0);
    let r = rects[node];
    // Fraction 0 and 1 park the knob's EDGES at the track's ends, so the
    // value tracks the knob's center.
    let knob: Epx = res.zoomed(node, SLIDER_KNOB_EPX);
    let span = r.w - knob;
    let t = if span > Epx(0.0) { ((x - r.x - knob / 2.0) / span).clamp(0.0, 1.0) } else { 0.0 };
    snap_step(page, res, node, min + (max - min) * t)
}

/// `step=`: quantized from `min`, then clamped (Range's rule).
fn snap_step(page: &Page, res: &Resolved, node: NodeId, v: f32) -> f32 {
    res.snap_slider(page, node, v)
}

// ------------------------------------------------------------ input behaviors

/// A control's input behavior — the Godot addon's behavior script
/// (`GogoControlScript`) as a Rust trait (GP53). A `.gogo` control names
/// one (`behavior toggle by $value in $min..$max`); the runtime routes
/// the instance's finger and keys to it and takes back one value write
/// per call through `Cx`.
///
/// Needed so input stays the gogo USER's job: a knob, a range slider or
/// a switch is a few lines of pointer math in the host's crate, never
/// an edit to gogo. The runtime owns the law AROUND the behavior, so a
/// behavior stays small: the gesture bracket (`held`, focus, a second
/// finger swallowed), `edit` per changed write and `change` on a changed
/// release, the restore on a cancelled or reclaimed gesture, the
/// declared `drag_started`/`drag_ended` edges, `selected` derived from
/// the value when the contract declares it, and the `$value`
/// label follow. A behavior never sees nodes: geometry arrives as
/// control-local rects (`Cx::slot`), and its only output is
/// `Cx::set_value`/`Cx::set_fraction`.
///
/// One gesture is live at a time (a second finger is swallowed), so a
/// behavior keeps its gesture scratch in `self` — a toggle's press x, a
/// wobble flag. gogo's own `slider` and `toggle` implement this trait;
/// a host adds its own with `Input::register`, and names it to the
/// compiler through `CompileOptions::behaviors` (the spec is what the
/// `.gogo` file is checked against: the slots read, the keys owned).
pub trait Behavior {
    /// The spec the compiler checked the `behavior` line against: the
    /// slots `Cx::slot` hands over, in order, and the key groups `key`
    /// answers.
    fn spec(&self) -> &'static BehaviorSpec;

    /// Finger down at `at`, measured from the control's corner. `Claim::Take` owns
    /// the gesture (moves and the release come here); `Claim::Pass`
    /// lets the press go on as if there were no behavior (a Scroll above
    /// may take it). The default passes.
    fn began(&mut self, cx: &mut Cx, at: PointEpx) -> Claim {
        let _ = (cx, at);
        Claim::Pass
    }

    /// The finger moved to `at`; a write here streams `edit`.
    fn moved(&mut self, cx: &mut Cx, at: PointEpx) {
        let _ = (cx, at);
    }

    /// The finger lifted at `at` — the settle write goes here; the
    /// runtime then commits `change` when the value differs from the
    /// one the finger found.
    fn ended(&mut self, cx: &mut Cx, at: PointEpx) {
        let _ = (cx, at);
    }

    /// The gesture was cancelled or reclaimed. The runtime restores the
    /// grabbed value itself; this is the behavior's cue to drop its
    /// scratch.
    fn canceled(&mut self) {}

    /// A key or wheel action in a group the spec owns. `true` = handled
    /// (a changed write commits `change` directly, no `edit` — a step
    /// and a programmatic write are one thing at the seam); `false`
    /// lets the key go on to traversal. The default refuses.
    fn key(&mut self, cx: &mut Cx, action: KeyAction) -> bool {
        let _ = (cx, action);
        false
    }
}

/// `Behavior::began`'s answer: take the gesture, or let the press go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Claim {
    Take,
    Pass,
}

/// The logical key actions (the addon's `_key_to_action`) — platform
/// keys stay out of behaviors. Right/Up = `Increment`, Left/Down =
/// `Decrement`, Home/End = `ToMin`/`ToMax`, Enter/Space = `Activate`; a
/// wheel tick is `Increment`/`Decrement` on the instance under the
/// pointer, focus or not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    Activate,
    Increment,
    Decrement,
    ToMin,
    ToMax,
}

/// What a behavior sees and may write during one call (GP53): the value
/// triad as numbers, the control's box and slots as control-local rects
/// (the control's own top-left is (0, 0)), and the one write back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cx {
    value: f32,
    pub min: f32,
    pub max: f32,
    /// `step=`: 0 = continuous.
    pub step: f32,
    /// `key_unit=`: the key/wheel unit of a CONTINUOUS slider, in value
    /// units; 0 = unset.
    pub key_unit: f32,
    /// The control's own box.
    pub width: Epx,
    pub height: Epx,
    /// How far the pointer of this press travels before a thing
    /// follows it (`DeadZone::Drag`): a mouse's is shorter than a
    /// finger's. A key's or a wheel's call reads a finger's.
    pub drag_dead_zone: Epx,
    /// The thumb stands at the left at `max` (`in $max..$min`).
    pub is_reversed: bool,
    slots: [RectEpx; BEHAVIOR_SLOTS],
    out: Option<f32>,
}

impl Cx {
    fn new(page: &Page, rects: &[RectEpx], b: &Behavior_, value: f32, drag_dead_zone: Epx) -> Cx {
        let r = rects[b.root];
        let mut slots = [RectEpx::ZERO; BEHAVIOR_SLOTS];
        for (i, s) in b.slots.iter().enumerate() {
            if *s != NO_NODE {
                let sr = rects[*s];
                slots[i] = RectEpx { x: sr.x - r.x, y: sr.y - r.y, w: sr.w, h: sr.h };
            }
        }
        Cx { value, min: b.min, max: b.max, step: b.step, key_unit: b.key_unit, width: r.w, height: r.h, drag_dead_zone, is_reversed: page.is_reversed(b.root), slots, out: None }
    }

    /// The value now — a write earlier in the same call shows.
    pub fn value(&self) -> f32 {
        self.value
    }

    /// `(value - min) / (max - min)`, 0..1.
    pub fn fraction(&self) -> f32 {
        if self.max > self.min { ((self.value - self.min) / (self.max - self.min)).clamp(0.0, 1.0) } else { 0.0 }
    }

    /// The `i`th slot of the behavior's spec, control-local (`slot(0)`
    /// is `track` for both stock behaviors).
    pub fn slot(&self, i: usize) -> RectEpx {
        self.slots[i]
    }

    /// `v` quantized to `step` from `min` (when stepped) and clamped
    /// to the range — Range's rule, the one law every write follows.
    pub fn snap(&self, v: f32) -> f32 {
        let v = if self.step > 0.0 { self.min + ((v - self.min) / self.step).round() * self.step } else { v };
        v.clamp(self.min.min(self.max), self.min.max(self.max))
    }

    /// The one write: `v` lands snapped; the runtime turns it into the
    /// prop write and the `edit`/`change` it owes.
    pub fn set_value(&mut self, v: f32) {
        let v = self.snap(v);
        self.value = v;
        self.out = Some(v);
    }

    /// `set_value` from a 0..1 fraction.
    pub fn set_fraction(&mut self, f: f32) {
        self.set_value(self.min + f.clamp(0.0, 1.0) * (self.max - self.min));
    }

    /// `set_value` from a place between the left end, 0, and the right
    /// one, 1: the usual last line of pointer math (`(x - track.x) /
    /// track.w`).
    pub fn set_place(&mut self, place: f32) {
        self.set_fraction(if self.is_reversed { 1.0 - place } else { place });
    }

    /// The stock key unit: `step=` when stepped, else `key_unit=`,
    /// else 1.0 (Range's default).
    pub fn key_step(&self) -> f32 {
        if self.step > 0.0 {
            self.step
        } else if self.key_unit > 0.0 {
            self.key_unit
        } else {
            1.0
        }
    }
}

/// The slot indexes the stock behaviors read (their specs' order).
const TRACK: usize = 0;
const THUMB: usize = 1;

/// `behavior slider` (GP52, the addon's slider_behavior.gd +
/// ui/slider_phone_behavior.gd): a press jumps the value under the
/// finger and drags follow it over bare x / track width — shipped
/// SliderPhone drew no thumb, so no knob compensation (its UpdatePercent
/// was `x / width` verbatim); arrows/Home/End/wheel step by the key
/// unit.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct SliderBehavior;

impl SliderBehavior {
    fn apply(cx: &mut Cx, x: Epx) {
        let track = cx.slot(TRACK);
        if track.w > Epx::ZERO {
            cx.set_place((x - track.x) / track.w);
        }
    }
}

impl Behavior for SliderBehavior {
    fn spec(&self) -> &'static BehaviorSpec {
        &SLIDER_SPEC
    }

    fn began(&mut self, cx: &mut Cx, at: PointEpx) -> Claim {
        Self::apply(cx, at.x);
        Claim::Take
    }

    fn moved(&mut self, cx: &mut Cx, at: PointEpx) {
        Self::apply(cx, at.x);
    }

    fn key(&mut self, cx: &mut Cx, action: KeyAction) -> bool {
        match action {
            KeyAction::Increment => cx.set_value(cx.value() + cx.key_step()),
            KeyAction::Decrement => cx.set_value(cx.value() - cx.key_step()),
            KeyAction::ToMin => cx.set_value(cx.min),
            KeyAction::ToMax => cx.set_value(cx.max),
            KeyAction::Activate => return false,
        }
        true
    }
}

/// `behavior toggle` (the addon's toggle_behavior.gd, the effect pages'
/// paint-target switch): a TAP glides the value to the other end; a
/// DRAG past the wobble puts the thumb under the finger (thumb-width
/// compensated over the track) and settles to the nearer end on
/// release. Enter/Space flip, Right/Up/End = on, Left/Down/Home = off.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct ToggleBehavior {
    press_x: Epx,
    moved: bool,
}

impl ToggleBehavior {
    fn apply(cx: &mut Cx, x: Epx) {
        let track = cx.slot(TRACK);
        let thumb_w = cx.slot(THUMB).w;
        let span = track.w - thumb_w;
        if span > Epx(0.0) {
            cx.set_place((x - track.x - thumb_w / 2.0) / span);
        }
    }

    fn flip(cx: &mut Cx) {
        cx.set_value(if cx.fraction() >= 0.5 { cx.min } else { cx.max });
    }
}

impl Behavior for ToggleBehavior {
    fn spec(&self) -> &'static BehaviorSpec {
        &TOGGLE_SPEC
    }

    fn began(&mut self, _cx: &mut Cx, at: PointEpx) -> Claim {
        self.press_x = at.x;
        self.moved = false;
        Claim::Take
    }

    fn moved(&mut self, cx: &mut Cx, at: PointEpx) {
        let x: Epx = at.x;
        if !self.moved && (x - self.press_x).abs() < cx.drag_dead_zone {
            return;
        }
        self.moved = true;
        Self::apply(cx, x);
    }

    fn ended(&mut self, cx: &mut Cx, _at: PointEpx) {
        if self.moved {
            // A drag settles to the side the thumb is on.
            cx.set_value(if cx.fraction() >= 0.5 { cx.max } else { cx.min });
        } else {
            Self::flip(cx);
        }
        self.moved = false;
    }

    fn canceled(&mut self) {
        self.moved = false;
    }

    fn key(&mut self, cx: &mut Cx, action: KeyAction) -> bool {
        match action {
            KeyAction::Activate => Self::flip(cx),
            KeyAction::Increment | KeyAction::ToMax => cx.set_value(cx.max),
            KeyAction::Decrement | KeyAction::ToMin => cx.set_value(cx.min),
        }
        true
    }
}

/// The behaviors an `Input` routes to: gogo's own two inline (no
/// allocation for the stock pages), then the host's in `Input::register`
/// order. Found by name once per gesture (`Behavior::behavior`).
#[derive(Default)]
struct Registry {
    slider: SliderBehavior,
    toggle: ToggleBehavior,
    host: Vec<Box<dyn Behavior>>,
}

impl Registry {
    fn find(&self, name: &str) -> Option<u16> {
        match name {
            "slider" => Some(0),
            "toggle" => Some(1),
            _ => self.host.iter().position(|m| m.spec().name == name).map(|i| i as u16 + 2),
        }
    }

    fn get(&mut self, i: u16) -> &mut dyn Behavior {
        match i {
            0 => &mut self.slider,
            1 => &mut self.toggle,
            _ => self.host[i as usize - 2].as_mut(),
        }
    }
}

impl std::fmt::Debug for Registry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Vec<&str> = BUILTIN_BEHAVIORS.iter().map(|s| s.name).chain(self.host.iter().map(|m| m.spec().name)).collect();
        f.debug_list().entries(names).finish()
    }
}

/// The key action `k` means to a behavior owning the `KEYS_*` groups in
/// `owned` — `None` when the group is not the behavior's (the key goes
/// on to a `keys` claim or traversal). With `is_reversed` the thumb stands
/// at the left at the largest value: Left and Home go there.
fn key_action(k: Key, owned: u8, is_reversed: bool) -> Option<KeyAction> {
    match k {
        Key::Left if is_reversed && owned & KEYS_ARROWS != 0 => Some(KeyAction::Increment),
        Key::Right if is_reversed && owned & KEYS_ARROWS != 0 => Some(KeyAction::Decrement),
        Key::Home if is_reversed && owned & KEYS_HOME_END != 0 => Some(KeyAction::ToMax),
        Key::End if is_reversed && owned & KEYS_HOME_END != 0 => Some(KeyAction::ToMin),
        Key::Right | Key::Up if owned & KEYS_ARROWS != 0 => Some(KeyAction::Increment),
        Key::Left | Key::Down if owned & KEYS_ARROWS != 0 => Some(KeyAction::Decrement),
        Key::Home if owned & KEYS_HOME_END != 0 => Some(KeyAction::ToMin),
        Key::End if owned & KEYS_HOME_END != 0 => Some(KeyAction::ToMax),
        Key::Enter if owned & KEYS_ENTER != 0 => Some(KeyAction::Activate),
        Key::Char(' ') if owned & KEYS_SPACE != 0 => Some(KeyAction::Activate),
        _ => None,
    }
}

/// What a behavior's `change` carries (`Behavior::payload`).
fn change_value(b: &Behavior_, v: f32) -> Value {
    match b.payload {
        Payload::Number => Value::VNum(v),
        Payload::Bool => Value::VBool(v >= (b.min + b.max) / 2.0),
    }
}

/// "changed means CHANGED" for a behavior's commit: the number moved, or
/// (a bool payload) the side did.
fn changed(b: &Behavior_, from: f32, now: f32) -> bool {
    match b.payload {
        Payload::Number => now != from,
        Payload::Bool => (now >= (b.min + b.max) / 2.0) != (from >= (b.min + b.max) / 2.0),
    }
}

/// The `behavior` row whose instance holds `node` (GP52) — an index
/// into `Page::behaviors`, by subtree range (the claim rides the
/// instance root; every descendant is the behavior's surface).
fn behavior_at(page: &Page, node: NodeId) -> Option<u32> {
    // By ancestry, not by index range: a later sibling's subtree shares
    // the control root's `id+1..subtree_end` range (Node::subtree_end).
    page.behaviors.iter().position(|b| page.is_under(node, b.root)).map(|i| i as u32) // declared on purpose: a behavior owns the nodes its root WROTE
}

/// The behavior with the control's LIVE range: a code write of `min=` /
/// `max=` / `step=` on the control root (SliderPhone's Minimum/Maximum
/// setters — an effect row takes its filter's range at every open)
/// overrides the contract's baked numbers, as the addon's slider_behavior
/// read the live params. Needed because the rows are pooled slots: one
/// declared widget serves every filter's range.
pub(crate) fn live_behavior(page: &Page, res: &Resolved, bi: u32) -> Behavior_ {
    let mut b = page.behaviors[bi as usize];
    if let Some(v) = res.num(page, b.root, PropKey::Min) {
        b.min = v;
    }
    if let Some(v) = res.num(page, b.root, PropKey::Max) {
        b.max = v;
    }
    if let Some(v) = res.num(page, b.root, PropKey::Step) {
        b.step = v;
    }
    b
}

/// `step=` on a behavior row: quantized from `min`, then clamped
/// (Range's rule, `snap_slider`'s law over the contract's baked
/// numbers).
fn b_snap(b: &Behavior_, v: f32) -> f32 {
    let v = if b.step > 0.0 { b.min + ((v - b.min) / b.step).round() * b.step } else { v };
    v.clamp(b.min.min(b.max), b.min.max(b.max))
}

/// A behavior slider's value as shown: a this-frame write, the resolved
/// prop, or the baked build-time value before any write lands.
pub(crate) fn b_value_of(rt: &Runtime, res: &Resolved, page: &Page, b: &Behavior_) -> f32 {
    let raw = rt.writes.iter().find(|(n, w)| *n == b.root && w.key == PropKey::Value).and_then(|(_, w)| if let Value::VNum(v) = w.value { Some(v) } else { None }).or_else(|| res.num(page, b.root, PropKey::Value)).unwrap_or(b.rest);
    b_snap(b, raw)
}

/// A Toggle's current side, a this-frame write included (the tap
/// path's derivation): the value when one was ever written, else the
/// `selected` bit.
pub(crate) fn toggle_on(rt: &Runtime, res: &Resolved, page: &Page, node: NodeId) -> bool {
    if rt.writes.iter().any(|(n, w)| *n == node && w.key == PropKey::Value) {
        value_of(rt, res, page, node) >= 0.5
    } else {
        rt.has(node, SELECTED)
    }
}

/// The value as shown: a write this frame (not yet resolved) or the
/// resolved one, quantized either way.
pub(crate) fn value_of(rt: &Runtime, res: &Resolved, page: &Page, node: NodeId) -> f32 {
    let raw = rt.writes.iter().find(|(n, w)| *n == node && w.key == PropKey::Value).and_then(|(_, w)| if let Value::VNum(v) = w.value { Some(v) } else { None }).or_else(|| res.num(page, node, PropKey::Value)).unwrap_or(0.0);
    res.snap_slider(page, node, raw)
}

/// A Toggle's knob fraction under the finger: the pill sits at the node's
/// padded left, the knob's edges park at the pill's ends.
fn toggle_fraction(res: &Resolved, rects: &[RectEpx], node: NodeId, x: Epx) -> f32 {
    let r = rects[node];
    let pad = res.placement_of(node).padding[0];
    let pill_x = r.x + pad;
    let (pill, knob): (Epx, Epx) = (res.zoomed(node, TOGGLE_PILL.w), res.zoomed(node, TOGGLE_KNOB_EPX));
    let span: Epx = pill - knob;
    if span <= Epx::ZERO { 0.0 } else { ((x - pill_x - knob / 2.0) / span).clamp(0.0, 1.0) }
}

impl Input {
    pub fn new() -> Input {
        Input::default()
    }

    /// Says how many device pixels one epx is on the surface the page is
    /// laid out for. 1 until said.
    ///
    /// Needed for `PointerSample::window_px` of a sample whose host gave
    /// no pixel place (`Touch::window_px` is `None`): place in epx times
    /// this. A host says it when it lays the page out.
    pub fn set_px_per_epx(&mut self, px_per_epx: PxPerEpx) {
        self.px_per_epx = px_per_epx;
    }

    /// Says whether a window the host opens for a pane follows the pointer
    /// that dragged the pane's tab out of its Dock, until the person lets
    /// go. False until said.
    ///
    /// Needed for where a dragged tab gets its window
    /// (`can_drag_pane_to_new_window=true`). With such a host a tab has a
    /// window as soon as the pointer takes it out of its strip, and that
    /// window lands where the person lets go. With any other host a new
    /// window stays where the system puts it, so the tab stays in its Dock,
    /// with marks where a drop puts it, until the pointer is out of the
    /// Dock.
    pub fn set_can_windows_follow_pointer(&mut self, can_windows_follow_pointer: bool) {
        self.can_windows_follow_pointer = can_windows_follow_pointer;
    }

    /// Says how far apart two presses of the mouse may land and still be a
    /// double click. Half a second until said.
    ///
    /// Needed because people set it for their own hand in the system's
    /// settings: with a shorter time here, a double click that works in every
    /// other program is two clicks in this one. A finger's two taps keep
    /// gogo's own time.
    pub fn set_double_click_time(&mut self, time: Duration) {
        self.double_click_time = Some(time);
    }

    /// Whether a press of the pointer `id` at `t` follows the one at `before`
    /// fast enough to be the second of a double click. Both are when a press
    /// landed (`Touch::t`).
    fn is_in_a_row(&self, id: u64, before: f64, t: f64) -> bool {
        let most: Duration = if id == MOUSE_ID { self.double_click_time.unwrap_or(DOUBLE_CLICK) } else { DOUBLE_TAP };
        t - before < most.as_secs_f64()
    }

    /// Whether the press `t` on the text of `node` is the next one in a row
    /// there: soon after the one before (`is_in_a_row`), and on the same place
    /// (`DeadZone::SecondPress`). Notes it for the one after.
    ///
    /// Needed because a text is one node: a click on a line and a quick one on
    /// another line are two clicks, and no double click.
    fn follows_text_press(&mut self, rt: &Runtime, node: NodeId, t: &Touch) -> bool {
        let before: Option<TextPress> = self.last_text_press.replace(TextPress { node, t: t.t, at: t.at });
        before.is_some_and(|before| before.node == node && self.is_in_a_row(t.id, before.t, t.t) && (t.at - before.at).length() <= rt.dead_zone(DeadZone::SecondPress, t.tool))
    }


    /// True while any pointer presses on this page, or drags a scroll bar
    /// of it.
    pub fn is_pressed(&self) -> bool {
        !self.presses.is_empty() || self.bar_drag.is_some() || self.split_drag.is_some() || self.tab_drag.is_some()
    }

    /// True when a pointer already holds `node`: presses on it, or pans
    /// it (a Scroll or a List a finger pans is held by that finger).
    ///
    /// Needed for the one-pointer-per-node rule: second finger on a held
    /// node gets no press, and no finger takes a Scroll another one pans.
    /// Press of the pointer being handled is taken out of `presses` for
    /// the call, so it never counts against itself.
    fn is_held(&self, node: NodeId) -> bool {
        self.presses.iter().any(|p| p.node == node || (p.panning && p.scroll == Some(node))) || self.bar_drag.is_some_and(|drag| drag.node == node) || self.split_drag.is_some_and(|drag| drag.bar() == node) || self.tab_drag.is_some_and(|drag| drag.what.node() == node)
    }

    /// The box that gets a finger touching `touched` by the two-finger
    /// rule: the nearest node from `touched` up, `touched` itself too,
    /// that has `on:pointer_multi=` and another finger down on it or on
    /// a node inside it.
    ///
    /// Needed so two fingers on a photo are the photo's pinch when one of
    /// them is on a control drawn on the photo. A control written beside
    /// the box, not inside it, keeps its finger.
    ///
    /// Costs one walk up from `touched` per touch that starts, and
    /// nothing on a page with no finger down.
    ///
    /// Returns `None` when no such box is there: the finger goes to the
    /// node it touched.
    fn box_with_another_finger(&self, page: &Page, rt: &Runtime, res: &Resolved, touched: NodeId) -> Option<NodeId> {
        if self.presses.is_empty() {
            return None;
        }
        let mut node: NodeId = touched;
        while node != NO_NODE {
            if matches!(pointer_wire(page, node), Some((_, true))) && !rt.disabled(page, node) && self.presses.iter().any(|p| within(page, res, p.node, node)) {
                return Some(node);
            }
            node = res.placed_parent(page, node);
        }
        None
    }

    /// Moves every finger that is down on a node inside `multi_box` to
    /// `multi_box`: the press it had ends, and `multi_box` gets a `Down`
    /// for it at the place it is now, marked `started_on_descendant`.
    ///
    /// A press ends as it does when a Scroll takes a drag: a node with
    /// `on:pointer=` gets `Cancel`; a button lets go with its `release`
    /// and no `activate`; a Slider, a Toggle or a behavior goes back to
    /// the value the finger found. A Scroll that finger pans stops.
    ///
    /// `now`: the time of the touch that brought the second finger.
    #[allow(clippy::too_many_arguments)]
    fn give_fingers_inside_to(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], multi_box: NodeId, now: f64, events: &mut EventList) {
        let Some((action, _)) = pointer_wire(page, multi_box) else { return };
        while let Some(mut p) = self.presses.take(|p| p.node != multi_box && within(page, res, p.node, multi_box)) {
            let at: Touch = if p.id == MOUSE_ID { Touch::mouse(Phase::Cancel, p.last, now, Buttons::PRIMARY) } else { Touch { phase: Phase::Cancel, at: p.last, t: now, id: p.id, ..Touch::PLAIN } };
            // Pixel place of that last sample goes with it.
            let at: Touch = Touch { window_px: p.last_px, ..at };
            say_once_a_press_ended_for_two_fingers(page, multi_box, p.node);
            if let Some(held_action) = p.raw {
                self.push_event(page, rt, events, p.node, EventKind::Pointer(Phase::Cancel, PointerSample::of_press(&at, self.px_per_epx, rects[p.node], &p)), Some(held_action));
            } else if !p.panning {
                // (A press a Scroll took has ended this way already, when
                // the Scroll took it.)
                self.restore_press(page, rt, &mut p);
                self.release(page, rt, events, &mut p);
            }
            self.push_event(page, rt, events, multi_box, EventKind::Pointer(Phase::Down, PointerSample { started_on_descendant: true, ..PointerSample::of(&at, self.px_per_epx, rects[multi_box], PointEpx::ZERO) }), Some(action));
            self.presses.put(Press { node: multi_box, kind: page.nodes[multi_box].kind, id: p.id, start: p.last, scroll: None, panning: false, last: p.last, last_px: p.last_px, last_t: now, samples: Samples::EMPTY, caught_fling: false, accum: [Epx(0.0); 2], caught_raw: None, value_from: 0.0, behavior: None, registered: 0, toggle_moved: false, release_owed: false, raw: Some(action), started_on_descendant: true, tap: None, began_at: p.began_at });
        }
    }

    /// Adds a host behavior (GP53): a `behavior <name>` line whose name
    /// the behavior's spec carries routes to it. The compiler must know
    /// the same spec (`CompileOptions::behaviors`) — a page naming a
    /// behavior nobody registered is inert (and a debug assert).
    pub fn register(&mut self, behavior: Box<dyn Behavior>) {
        self.registry.host.push(behavior);
    }

    /// One behavior call's write, landed: the value prop (the
    /// `$value` readers follow at the tick), `selected` derived
    /// when the contract declares it, and an `edit` when asked and the
    /// value moved. Returns the value shown now.
    #[allow(clippy::too_many_arguments)]
    fn land_behavior_write(&self, page: &Page, rt: &mut Runtime, events: &mut EventList, b: &Behavior_, shown: f32, cx: &Cx, edit: bool) -> f32 {
        let Some(v) = cx.out else { return shown };
        if v == shown {
            return shown;
        }
        rt.set_value_deferred(b.root, v);
        if b.selected {
            rt.set_state(b.root, SELECTED, v >= (b.min + b.max) / 2.0);
        }
        if edit {
            self.push_event(page, rt, events, b.root, EventKind::Edit(Value::VNum(v)), event_action(page, b.root, "edit"));
        }
        v
    }

    /// A key or wheel action on a `behavior` instance: the behavior
    /// answers (`true`), a changed write commits `change` directly —
    /// no `edit` (a step and a programmatic write are one thing at the
    /// seam); one landing on the current value says nothing.
    #[allow(clippy::too_many_arguments)]
    fn run_key_action(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], b: &Behavior_, mi: u16, action: KeyAction, events: &mut EventList) -> bool {
        let was = b_value_of(rt, res, page, b);
        let mut cx = Cx::new(page, rects, b, was, rt.dead_zone(DeadZone::Drag, Tool::Finger));
        if !self.registry.get(mi).key(&mut cx, action) {
            return false;
        }
        let v = self.land_behavior_write(page, rt, events, b, was, &cx, false);
        if changed(b, was, v) {
            self.push_event(page, rt, events, b.root, EventKind::Change(change_value(b, v)), event_action(page, b.root, "change"));
        }
        true
    }

    /// Is a Scroll gliding or springing back?
    pub fn is_gliding(&self) -> bool {
        !self.flings.is_empty()
    }

    /// Hands an event to the host, after carrying out the action its
    /// `on:` line wired.
    ///
    /// Needed so the three actions a file can wire by itself work with no
    /// code in the host: `go(x)` and `toggle(x)` flip the view's
    /// arrangement (written in a widget's body, the arrangement of the
    /// instance `node` is in), `play(x)` starts the anim. `emit(X)` and
    /// a handler name are the host's to answer, from the event.
    /// Reports a Check flipped to `on` by a tap or a key: its `change`
    /// and its `activate`; for a task's Check in Markdown
    /// (docs/todo-richtext.md RT25), its Label's or Document's
    /// `task_toggle` alone.
    ///
    /// Needed so a task's Check speaks for its task: it is no node of the
    /// file, and code names the text, not the Check.
    fn push_check_flip(&self, page: &Page, rt: &mut Runtime, events: &mut EventList, check: NodeId, on: bool) {
        if let Some((host, toggle)) = rt.task_toggle(check, on) {
            self.push_event(page, rt, events, host, EventKind::TaskToggle(toggle), event_action(page, host, "task_toggle"));
            return;
        }
        self.push_event(page, rt, events, check, EventKind::Change(Value::VBool(on)), event_action(page, check, "change"));
        self.push_event(page, rt, events, check, EventKind::Activate, event_action(page, check, "activate"));
    }

    pub(crate) fn push_event(&self, page: &Page, rt: &mut Runtime, events: &mut EventList, node: NodeId, kind: EventKind, action: Option<Action>) {
        if let Some(action) = action {
            rt.carry_out(page, node, action);
        }
        if !page.toolbar_mores.is_empty() && matches!(kind, EventKind::Activate | EventKind::Change(_)) {
            crate::toolbar::close_list_of(page, rt, node);
        }
        events.push(Event { node, kind, action });
    }

    /// A back request, asked of the page before its code: hides the
    /// topmost shown Popup that back can hide.
    ///
    /// Needed so every Popup of every page closes on back by one rule,
    /// and no page writes that rule again. gogo has no back key: a host
    /// calls this first and asks its page's code only when it returns
    /// `None`.
    ///
    /// Back hides a Popup by ending what shows it. One that code showed
    /// (`Runtime::set_visible`) is hidden the same way. One that shows
    /// while a control is `selected` (`when selected menu.visibility =
    /// visible` in a Check): the control is unselected and its
    /// `on:change=` raised, as a tap on it would. One the file's own
    /// line shows, or a `when` of another state, is not back's to hide,
    /// and the Popup under it is tried.
    ///
    /// The topmost Popup is the last one in the file that shows.
    ///
    /// Returns the events of what it did (none for a Popup code
    /// showed), or `None` when it hid nothing: the back request is the
    /// page's.
    pub fn hide_top_popup(&self, page: &Page, rt: &mut Runtime) -> Option<EventList> {
        // Over any Popup: the list of a DropDown may be one of a box in it.
        if rt.is_menu_open() {
            rt.close_menu();
            return Some(EventList::new());
        }
        for at in (0..page.popups.len()).rev() {
            let popup: NodeId = page.popups[at];
            match rt.popup_hold(page, popup) {
                None | Some(crate::runtime::PopupHold::NotBacks) => {}
                Some(crate::runtime::PopupHold::Code) => {
                    if let Some(gone) = PropKey::Visibility.word_value("gone") {
                        rt.set_prop_raw(popup, PropKey::Visibility, gone);
                        return Some(EventList::new());
                    }
                }
                Some(crate::runtime::PopupHold::Selected(control)) => {
                    rt.set_state(control, SELECTED, false);
                    let mut events: EventList = EventList::new();
                    self.push_event(page, rt, &mut events, control, EventKind::Change(Value::VBool(false)), event_action(page, control, "change"));
                    return Some(events);
                }
            }
        }
        None
    }

    /// Fires the `release` a press still owes, as the press's last event:
    /// after its result (a Slider's or a behavior's last `change`, a tap's
    /// `change` and `activate`), or after its value went back.
    ///
    /// Needed so a hold-to-repeat host always sees its stop, and so code
    /// that ends a live preview on `release` has the press's last value
    /// first. Every end path (lift, cancel, scroll steal, disable/hide
    /// under the finger, a second finger) comes through here once its
    /// result is sent; the owed flag keeps it to exactly one per press.
    fn release(&self, page: &Page, rt: &mut Runtime, events: &mut EventList, p: &mut Press) {
        if !p.release_owed {
            return;
        }
        p.release_owed = false;
        if let Some(action) = event_action(page, p.node, "release") {
            self.push_event(page, rt, events, p.node, EventKind::Release, Some(action));
        }
    }

    /// A gesture ends without a tap: the press and any half-done value go
    /// back to where the finger found them. The caller sends the
    /// `release` after it.
    fn restore_press(&mut self, page: &Page, rt: &mut Runtime, p: &mut Press) {
        rt.set_state(p.node, HELD, false);
        // GP52/GP53: a reclaimed behavior drag restores the grabbed value
        // (the labels follow at the next tick; never leave a half-drag
        // behind).
        if let Some(bi) = p.behavior {
            self.registry.get(p.registered).canceled();
            let b = page.behaviors[bi as usize];
            rt.set_value_deferred(b.root, p.value_from);
            if b.selected {
                rt.set_state(b.root, SELECTED, p.value_from >= (b.min + b.max) / 2.0);
            }
        }
        match p.kind {
            Kind::Slider => rt.set_prop(p.node, prop::VALUE, p.value_from),
            Kind::Toggle => {
                rt.set_prop(p.node, prop::VALUE, p.value_from);
                rt.set_state(p.node, SELECTED, p.value_from >= 0.5);
            }
            _ => {}
        }
    }

    /// Ends the gesture in flight as if the finger were cancelled: `held`
    /// goes off, a half-dragged Slider/Toggle/behavior value goes back to
    /// where the finger found it, and the owed closing edges (`release`,
    /// `drag_ended`) come back as events for the host to deliver. Focus,
    /// the glide and the caret stay — only the press goes. A host calls
    /// it when it HIDES a page whose rects it then forgets (a child pane):
    /// the finger's Up can no longer be delivered there, and a page the
    /// host hides on `frame(None)` keeps its glide for the re-show (the
    /// paint app's brush-options pane, user 2026-10-11). A page that
    /// merely leaves the screen needs neither this nor `reset` — see
    /// `reset` for that door.
    pub fn cancel_press(&mut self, page: &Page, rt: &mut Runtime) -> EventList {
        let mut events: EventList = EventList::new();
        self.drag_handle = None;
        self.drop_bar(rt);
        if let Some(drag) = self.split_drag.take() {
            drag.put_back(rt);
            rt.set_state(drag.bar(), HELD, false);
        }
        self.let_go_of_tab(rt);
        // Every pointer's press: page's rects are gone for all of them.
        while let Some(mut p) = self.presses.take_any() {
            self.restore_press(page, rt, &mut p);
            self.release(page, rt, &mut events, &mut p);
        }
        events
    }

    /// Forgets the gesture in flight and any glide. A door, not a duty:
    /// a host calls it when a page leaves the screen if it wants a list
    /// closed mid-glide to be still on return; a host may just as well
    /// keep the state so the page picks up where it was (the paint app
    /// chose that, 2026-09-22 — it feels nice). A `held` ghost needs no
    /// reset either way: a host that routes a finger's later phases to
    /// the page that took its Down delivers the Up to the swapped-out
    /// page. Nothing is reported (the finger is not on this page).
    pub fn reset(&mut self, page: &Page, rt: &mut Runtime) {
        while let Some(p) = self.presses.take_any() {
            rt.set_state(p.node, HELD, false);
        }
        self.autorepeats.clear();
        self.bar_drag = None;
        self.page_scroll = None;
        if let Some(drag) = self.split_drag.take() {
            rt.set_state(drag.bar(), HELD, false);
        }
        self.let_go_of_tab(rt);
        rt.bar_lights_in = None;
        rt.scroll_bars = ScrollBars::default();
        while self.flings.take_any().is_some() {}
        // Focus is forgotten WITHOUT a commit: the page left the screen,
        // reporting now would land on nobody.
        if let Some(f) = self.focus.take() {
            rt.set_state(f, FOCUSED, false);
            set_chain(page, rt, f, FOCUS_WITHIN, false);
        }
        if let Some(h) = self.hover.take() {
            set_chain(page, rt, h, HOVERED, false);
        }
        self.hover_action = None;
        rt.is_mouse_over = false;
        self.focus_visible = false;
        rt.caret = None;
        rt.focused_link = None;
        rt.selection = None;
        rt.sel_handles = false;
        rt.edit_bar = None;
        self.anchor = None;
        self.caret = 0;
        self.field = None;
        self.committed.clear();
    }

    /// Goes on over `page`, which took this one's place with other numbers for
    /// its nodes (`numbers`), and over its runtime `rt`: the keyboard stays on
    /// the control it was on, with its caret, its selection and its undo, and a
    /// list that glides goes on.
    ///
    /// WARNING: end the presses first (`cancel_press`, `unhover`), over the
    /// page before: they are of its boxes.
    #[cfg(feature = "hot-reload")]
    pub(crate) fn renumber(&mut self, numbers: &NewNumbers, page: &Page, rt: &mut Runtime) {
        self.toolbar_tools.retain_mut(|(toolbar, tool)| {
            let new: Option<(NodeId, NodeId)> = numbers.of(*toolbar).zip(numbers.of(*tool));
            (*toolbar, *tool) = new.unwrap_or((*toolbar, *tool));
            new.is_some()
        });
        let mut flings: Held<Fling> = Held::default();
        while let Some(fling) = self.flings.take_any() {
            if let Some(scroll) = numbers.of(fling.scroll) {
                flings.put(Fling { scroll, ..fling });
            }
        }
        self.flings = flings;
        numbers.follow_in(&mut self.surface_cursors, |(surface, _)| surface);
        self.field = self.field.take().and_then(|(node, edit)| Some((numbers.of(node)?, edit)));
        self.range_anchor = self.range_anchor.take().and_then(|(list, key)| Some((numbers.of(list)?, key)));
        (self.last_text_press, self.last_tap, self.tab_pick, self.menu_hold, self.selecting) = (None, None, None, None, None);
        self.autorepeats.clear();
        numbers.follow(&mut self.focus);
        self.show_caret(page, rt);
    }

    /// Shows the caret and the selection of the field the keyboard is on in
    /// `rt`, a runtime that took another one's place.
    ///
    /// Needed after a saved file is shown: a caret is no state of the page, and
    /// it would be gone until the next key.
    pub fn show_caret(&self, page: &Page, rt: &mut Runtime) {
        if let Some(field) = self.focus.filter(|field| page.nodes[*field].kind == Kind::Input) {
            self.publish(rt, field);
        }
    }

    /// One keyboard event (GPAR112 + GP26). Tab/Shift-Tab walk the
    /// reachable boxes in FILE order, wrapping; an arrow moves to the
    /// nearest reachable box in its direction — unless the focused
    /// control claims the key (an Input's caret claims Left/Right;
    /// control value steps come with the §5.5 round). To a focused
    /// Input, characters edit at the caret and stream `edit`, Enter
    /// commits `change` once per genuine change (the shipped
    /// changed-means-CHANGED law), Home/End move the caret. An Input
    /// with `on:key=` also hears every Enter and the keys it does not
    /// use (Up, Down, PageUp, PageDown). A Surface with it hears every key
    /// (`takes_every_key`).
    ///
    /// The arrows, the page keys, Home and End scroll a Document that is read
    /// (`scroll_text_by_key`). One that is typed in (`editable=true`) uses every
    /// key but the ones of a Tabs, Tab too, which indents: the keyboard leaves it by the
    /// mouse, or by code (`focus_on`).
    ///
    /// `measure`: as `touch` takes it. Up and Down in such a Document go by
    /// the rows its lines are folded into.
    pub fn key(&mut self, page: &mut Page, rt: &mut Runtime, f: Frame<'_>, measure: &dyn TextMeasure, k: Key, mods: Mods) -> EventList {
        let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
        let mut events: EventList = EventList::new();
        self.follow_runtime(page, rt);
        if rt.is_menu_open() {
            return self.key_in_open_menu(page, rt, k, mods);
        }
        // D129 modality edge: ANY key press means keyboard driving — a
        // parked (ringless) owner gets its ring and its chain lights, in
        // place, even when the key itself does nothing.
        if let Some(f) = self.focus && !self.focus_visible {
            self.focus_visible = true;
            rt.set_state(f, FOCUSED, true);
            set_chain(page, rt, f, FOCUS_WITHIN, true);
            rt.dirty = true;
        }
        let surface: Option<(NodeId, Action)> = self.surface_for_keys(page);
        if (surface.is_none() || Input::is_walk_of_tabs(k, mods))
            && let Some(tab_events) = self.tabs_key(page, rt, k, mods)
        {
            return tab_events;
        }
        if let Some((surface, action)) = surface {
            if hears_keys(page, rt, surface) {
                self.push_event(page, rt, &mut events, surface, EventKind::Key { key: k, mods }, Some(action));
            }
            return events;
        }
        if let Some(menu_events) = self.key_for_menus(page, rt, rects, k, mods) {
            return menu_events;
        }
        let focus_kind = self.focus.map(|f| page.nodes[f].kind);
        if focus_kind == Some(Kind::Document)
            && let Some(document) = self.focus.filter(|document| rt.is_editable(page, *document) && hears_keys(page, rt, *document))
        {
            self.key_in_document(page, rt, measure, document, k, mods, &mut events);
            return events;
        }
        let in_field = focus_kind == Some(Kind::Input);
        // GP52/GP53: a focused `behavior` instance's behavior answers the
        // key groups its spec owns (the compile fence keeps a `keys`
        // claim off them, so no second owner); a refused action goes on
        // to traversal.
        if let Some(f) = self.focus && hears_keys(page, rt, f) && let Some(bi) = page.behaviors.iter().position(|b| b.root == f) {
            let b = live_behavior(page, res, bi as u32);
            if let Some(mi) = self.registry.find(page.str(b.name)) {
                let owned = self.registry.get(mi).spec().keys;
                if let Some(action) = key_action(k, owned, page.is_reversed(f)) && self.run_key_action(page, rt, res, rects, &b, mi, action, &mut events) {
                    return events;
                }
            }
        }
        // GP26: a widget claims key GROUPS by contract (`keys arrows,
        // home_end` — the built-ins' static-claim law, §5.5, extended to
        // declared widgets): a claimed key reaches the code-behind as a
        // `Key` event on the instance root and never traverses. Tab has
        // no claim bit — always the way off. The claim rides the
        // INSTANCE ROOT id (an instance wears its body root's kind, so
        // there is no kind to test).
        if let Some(f) = self.focus && hears_keys(page, rt, f) {
            let mask = page.key_claim(f);
            let claimed = match k {
                Key::Left | Key::Right | Key::Up | Key::Down => mask & crate::page::KEYS_ARROWS != 0,
                Key::Home | Key::End => mask & crate::page::KEYS_HOME_END != 0,
                Key::Enter => mask & crate::page::KEYS_ENTER != 0,
                Key::Char(' ') => mask & crate::page::KEYS_SPACE != 0,
                _ => false,
            };
            if claimed {
                self.push_event(page, rt, &mut events, f, EventKind::Key { key: k, mods }, event_action(page, f, "key"));
                return events;
            }
        }
        // A field of many lines uses the keys that go from line to line.
        if in_field
            && let Some(f) = self.focus
            && let Some(how) = line_move(k, mods)
            && crate::field::view_of(page, f).is_some()
        {
            if hears_keys(page, rt, f) {
                self.move_between_lines(page, rt, f, how, k, mods, &mut events);
            }
            return events;
        }
        self.goal_x = None;
        // A field's keys it does not use, sent to a List or a Tree
        // (`unused_keys_to=`): its rows are picked by them, and the field
        // keeps the keyboard.
        if in_field
            && matches!(k, Key::Up | Key::Down | Key::PageUp | Key::PageDown)
            && let Some(f) = self.focus
            && let Some(list) = res.ident(page, f, PropKey::UnusedKeysTo).and_then(|name| page.find(name))
        {
            if hears_keys(page, rt, f) {
                self.pick_row_by_unused_key(page, rt, res, rects, list, k, &mut events);
            }
            return events;
        }
        // A field with `on:key=` hears the keys it does not use, and
        // keeps the keyboard. Needed so a search field can step through
        // what it found with Up and Down; without the line an arrow
        // moves to the nearest box, as from any other control.
        if in_field
            && matches!(k, Key::Up | Key::Down | Key::PageUp | Key::PageDown)
            && let Some(f) = self.focus
            && let Some(action) = event_action(page, f, "key")
        {
            if hears_keys(page, rt, f) {
                self.push_event(page, rt, &mut events, f, EventKind::Key { key: k, mods }, Some(action));
            }
            return events;
        }
        if self.scroll_text_by_key(page, rt, res, rects, k, mods) {
            return events;
        }
        match k {
            Key::Tab | Key::TabBack => {
                let is_back: bool = k == Key::TabBack;
                if self.tab_inside_text(page, rt, res, rects, is_back) {
                    return events;
                }
                let target: Option<NodeId> = self.tab_stop(page, rt, res, self.focus, is_back);
                let target: Option<NodeId> = self.tab_past_toolbars(page, rt, res, target, is_back).or(self.focus);
                self.grant(page, rt, res, rects, target, true, &mut events);
                if let Some(text) = target {
                    self.tab_into_text(page, rt, res, rects, text, is_back);
                }
                return events;
            }
            Key::Enter if self.press_focused_link(page, rt, res, rects, &mut events) => return events,
            // Section 5.5: the focused control claims its actions BEFORE
            // traversal — a claimed arrow never moves focus (Tab is the
            // way off a Slider or Toggle, matching the shipped router).
            Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End if focus_kind == Some(Kind::Slider) => {
                let f = self.focus.unwrap();
                if hears_keys(page, rt, f) {
                    self.step_slider(page, rt, res, f, k, &mut events);
                }
                return events;
            }
            // The two arrows along the stack move the bar; the other two
            // do nothing, as on a Slider.
            Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End if focus_kind == Some(Kind::Splitter) => {
                let bar = self.focus.unwrap();
                let step: Option<KeyStep> = match (k, crate::splitter::is_sideways(page, res, bar)) {
                    (Key::Left, true) | (Key::Up, false) => Some(KeyStep::Back),
                    (Key::Right, true) | (Key::Down, false) => Some(KeyStep::Forward),
                    (Key::Home, _) => Some(KeyStep::First),
                    (Key::End, _) => Some(KeyStep::Last),
                    _ => None,
                };
                if hears_keys(page, rt, bar)
                    && let (Some(step), Some(panes)) = (step, panes_of(page, f, bar))
                    && let Some(size) = crate::splitter::step_by_key(rt, &panes, step, &mut self.split_key)
                {
                    self.push_event(page, rt, &mut events, bar, EventKind::Change(Value::VNum(size.0)), event_action(page, bar, "change"));
                }
                return events;
            }
            Key::Left | Key::Right | Key::Up | Key::Down | Key::Home | Key::End if focus_kind == Some(Kind::Toggle) => {
                let f = self.focus.unwrap();
                if hears_keys(page, rt, f) {
                    self.set_toggle(page, rt, res, f, matches!(k, Key::Right | Key::Up | Key::End), &mut events);
                }
                return events;
            }
            _ if focus_kind == Some(Kind::DropDown) && self.is_drop_down_key(k, mods) => {
                let f = self.focus.unwrap();
                if hears_keys(page, rt, f) {
                    self.key_on_drop_down(page, rt, rects, f, k, mods, &mut events);
                }
                return events;
            }
            Key::Enter | Key::Char(' ') if matches!(focus_kind, Some(kk) if kk.is_press_surface()) => {
                let f = self.focus.unwrap();
                if hears_keys(page, rt, f) {
                    self.activate_focused(page, rt, res, rects, f, &mut events);
                }
                return events;
            }
            // A Tree's row claims the two side arrows: Right opens a
            // closed row, and on an open one goes to its first row
            // inside; Left closes an open row, and on a closed one or a
            // leaf goes to the row it belongs to.
            Key::Left | Key::Right if focus_kind == Some(Kind::TreeItem) => {
                let f = self.focus.unwrap();
                if !hears_keys(page, rt, f) {
                    return events;
                }
                let is_right: bool = k == Key::Right;
                let is_open: bool = rt.has(f, OPENED);
                let target: Option<RowAt> = if is_right != is_open {
                    if rt.write_opened(page, f, is_right) {
                        self.push_event(page, rt, &mut events, f, EventKind::Open(is_right), event_action(page, f, "open"));
                    }
                    None
                } else {
                    rt.tree_row_beside(page, f, is_right)
                };
                let target: Option<NodeId> = target.and_then(|row| rt.row_node(page, row));
                // No row that way keeps focus put — the ring still
                // upgrades in place, as an arrow's does.
                self.grant(page, rt, res, rects, target.or(self.focus), true, &mut events);
                return events;
            }
            // On a row of a List, a Tree or a Tabs: Home and End go to
            // the first and the last row that shows, the page keys a
            // view's length (a Tabs takes no page key).
            Key::Home | Key::End | Key::PageUp | Key::PageDown if focus_kind.is_some_and(|kind| kind.is_row()) => {
                let f = self.focus.unwrap();
                if !hears_keys(page, rt, f) {
                    return events;
                }
                // No row that way keeps focus put — the ring still
                // upgrades in place, as an arrow's does.
                let target: Option<NodeId> = self.row_key_target(page, rt, res, rects, f, k).and_then(|row| rt.row_node(page, row)).or(self.focus);
                self.grant(page, rt, res, rects, target, true, &mut events);
                if mods.shift && let Some(to) = target {
                    self.pick_range_by_key(page, rt, f, to, &mut events);
                }
                return events;
            }
            // Ctrl+A on a row under `select=many`: every row that shows.
            Key::Char('a' | 'A') if mods.ctrl && matches!(focus_kind, Some(Kind::ListItem | Kind::TreeItem)) => {
                let f = self.focus.unwrap();
                if hears_keys(page, rt, f) && let Some(list) = list_ancestor(page, f) && rt.selects_many(page, list) && rt.pick_all(page, list) {
                    self.push_row_change(page, rt, f, &mut events);
                }
                return events;
            }
            // In a Toolbar: Left and Right go from tool to tool, Home and
            // End to the first and the last tool. A text field keeps them
            // for its caret.
            Key::Left | Key::Right | Key::Home | Key::End if !in_field && self.focus.is_some_and(|f| toolbar_of(page, res, f).is_some()) => {
                let f: NodeId = self.focus.unwrap();
                if !hears_keys(page, rt, f) {
                    return events;
                }
                let tools: Vec<NodeId> = res.tree.subtree(toolbar_of(page, res, f).unwrap()).filter(|node| reachable(page, rt, res, *node)).collect();
                let at: usize = tools.iter().position(|tool| *tool == f).unwrap_or(0);
                let target: Option<NodeId> = match k {
                    Key::Home => tools.first().copied(),
                    Key::End => tools.last().copied(),
                    Key::Left => tools.get((at + tools.len() - 1) % tools.len().max(1)).copied(),
                    _ => tools.get((at + 1) % tools.len().max(1)).copied(),
                };
                self.grant(page, rt, res, rects, target.or(self.focus), true, &mut events);
                return events;
            }
            Key::Up | Key::Down | Key::Left | Key::Right if !(in_field && matches!(k, Key::Left | Key::Right)) => {
                if self.focus.is_none() {
                    return events;
                }
                let (dx, dy) = match k {
                    Key::Left => (-1.0, 0.0),
                    Key::Right => (1.0, 0.0),
                    Key::Up => (0.0, -1.0),
                    _ => (0.0, 1.0),
                };
                // No box that way keeps focus put — the ring still
                // upgrades in place (D129: a key press shows focus).
                let from: Option<NodeId> = self.focus;
                // A List with `row_height=` goes by its items: the next one
                // may have no row yet.
                let beside: Option<RowAt> = if dy == 0.0 { None } else { from.and_then(|f| row_beside(page, rt, res, f, dy > 0.0)) };
                let beside: Option<NodeId> = beside.and_then(|row| rt.row_node(page, row));
                let target = beside.or_else(|| self.arrow_target(page, rt, res, rects, dx, dy)).or(self.focus);
                self.grant(page, rt, res, rects, target, true, &mut events);
                if mods.shift && let (Some(from), Some(to)) = (from, target) {
                    self.pick_range_by_key(page, rt, from, to, &mut events);
                }
                return events;
            }
            _ => {}
        }
        // Ctrl+A on a Document: its whole text.
        if focus_kind == Some(Kind::Document)
            && let Some(f) = self.focus
            && mods.ctrl
            && matches!(k, Key::Char('a' | 'A'))
        {
            rt.ask_select(f, SelectAsk::All);
            return events;
        }
        let Some(f) = self.focus.filter(|f| in_field && hears_keys(page, rt, *f)) else { return events };
        // In a field of many lines one Enter starts a line and another
        // commits: `commit_on_enter=` says which.
        let is_multiline: bool = crate::field::view_of(page, f).is_some();
        let starts_a_line: bool = is_multiline && k == Key::Enter && !mods.ctrl && (mods.shift || !res.bool(page, f, PropKey::CommitOnEnter).unwrap_or(false));
        if k == Key::Enter && !starts_a_line {
            if input_text(page, rt, f) != self.committed {
                self.committed.clear();
                self.committed.push_str(input_text(page, rt, f));
                self.push_event(page, rt, &mut events, f, EventKind::Change(text_value(page, rt, f)), event_action(page, f, "change"));
            }
            // `key` comes at EVERY Enter, after `change`, with Shift
            // told apart. Needed so Enter can act again on the same
            // text (find the next match), which `change` never does.
            if let Some(action) = event_action(page, f, "key") {
                self.push_event(page, rt, &mut events, f, EventKind::Key { key: k, mods }, Some(action));
            }
            return events;
        }
        let Some(key) = (if starts_a_line { Some(EditKey::Type('\n')) } else { field_key(k, mods) }) else { return events };
        let cap: usize = max_length(page, rt, f);
        self.edit_field(page, rt, f, &mut events, |edit| match key {
            // `max_length=` caps typing at that many characters (Godot's
            // LineEdit word; GPAR112). A letter over a selection makes the
            // text no longer.
            EditKey::Type(_) if edit.main_caret().is_empty() && edit.text().chars().count() >= cap => {}
            // A new line here starts at the field's side: no indentation, as
            // in code.
            EditKey::Type('\n') => edit.paste("\n", None),
            EditKey::Type(letter) => edit.type_text(letter.encode_utf8(&mut [0; 4])),
            EditKey::Run(command) => edit.run(command, &mut MonospaceRows::default()),
        });
        events
    }

    /// The editor of the field `f`, its text the one the field shows, its
    /// caret at `caret`, what is selected too.
    ///
    /// Needed so every field undoes and goes by words as a Document does,
    /// and an emoji stays whole. A text that code wrote, or a phone's
    /// keyboard, gets a new editor: there is nothing to undo in it.
    fn edit_of(&mut self, page: &Page, rt: &Runtime, f: NodeId) -> &mut TextEdit {
        let text: &str = input_text(page, rt, f);
        let caret: Caret = {
            let (head, anchor): (usize, usize) = (byte_of(text, self.caret), byte_of(text, self.anchor.map_or(self.caret, |anchor| anchor.at)));
            caret_of(SourceByte(anchor), SourceByte(head))
        };
        if !self.field.as_ref().is_some_and(|(node, edit)| *node == f && edit.text() == text) {
            let mut edit: TextEdit = TextEdit::new(text.to_string());
            // One space a level: Backspace takes one letter, also of the
            // spaces a line starts with.
            edit.set_indent(Indent { width: 1, is_tabs: false });
            self.field = Some((f, Box::new(edit)));
        }
        let (_, edit) = self.field.as_mut().expect("made above");
        edit.set_carets([caret]);
        edit
    }

    /// Edits the text of the field `f` with `work`, and shows what came of it:
    /// the caret, what is selected, the text. One that changed raises `edit`;
    /// a key that left the text as it was (a letter typed into a full field,
    /// Backspace at the start) is no edit.
    fn edit_field(&mut self, page: &mut Page, rt: &mut Runtime, f: NodeId, events: &mut EventList, work: impl FnOnce(&mut TextEdit)) {
        let edit: &mut TextEdit = self.edit_of(page, rt, f);
        let version: u64 = edit.version();
        work(edit);
        let is_changed: bool = edit.version() != version && edit.text() != input_text(page, rt, f);
        let caret: Caret = edit.main_caret();
        let (head, anchor): (usize, usize) = (letters_before(edit.text(), caret.head()), letters_before(edit.text(), caret.anchor()));
        if is_changed {
            rt.set_text(page, f, edit.text());
        }
        (self.caret, self.anchor) = (head, (anchor != head).then_some(Anchor { at: anchor, has_handles: false }));
        self.publish(rt, f);
        rt.dirty = true;
        if is_changed {
            self.push_event(page, rt, events, f, EventKind::Edit(text_value(page, rt, f)), event_action(page, f, "edit"));
        }
    }

    /// A key pressed in the Document `document`, which is typed in: a letter
    /// or a command of the editor (`document::edit::edit_key`). One that
    /// changed the text raises `edit`.
    #[allow(clippy::too_many_arguments)]
    fn key_in_document(&mut self, page: &mut Page, rt: &mut Runtime, measure: &dyn TextMeasure, document: NodeId, k: Key, mods: Mods, events: &mut EventList) {
        let Some(key) = edit_key(k, mods) else { return };
        let is_changed: bool = rt.edit_document(page, document, measure, |editing, rows| match key {
            EditKey::Type(letter) => editing.text.type_text(letter.encode_utf8(&mut [0; 4])),
            EditKey::Run(command) => editing.run(command, rows),
        });
        if is_changed {
            self.push_event_of_text(page, rt, document, false, events);
        }
    }

    /// Raises `edit` on the Document `document`, whose text a person changed,
    /// or `change` (`is_over`) when the keyboard left it, if its line names
    /// who hears it.
    /// The event carries no text, as an Input's does: a file of megabytes
    /// would be copied at each letter. Code reads it (`Runtime::source_of`).
    fn push_event_of_text(&self, page: &Page, rt: &mut Runtime, document: NodeId, is_over: bool, events: &mut EventList) {
        let nothing: Value = Value::VText { text: crate::page::NO_STR, key: crate::page::NO_KEY };
        let (kind, name): (EventKind, &str) = if is_over { (EventKind::Change(nothing), "change") } else { (EventKind::Edit(nothing), "edit") };
        if let Some(action) = event_action(page, document, name) {
            self.push_event(page, rt, events, document, kind, Some(action));
        }
    }

    /// The Document that is typed in and has the keyboard.
    fn document_typed_in(&self, page: &Page, rt: &Runtime) -> Option<NodeId> {
        self.focus.filter(|f| rt.is_editable(page, *f) && hears_keys(page, rt, *f))
    }

    /// Shows `text` at the caret of the field or the Document that has the
    /// keyboard, with a line under it: letters an input method has not decided
    /// on yet (Japanese, an accent typed before its letter). The next call
    /// replaces them, and `end_compose` puts the decided ones.
    ///
    /// Gotcha: they are letters of the text meanwhile, and raise `edit`.
    ///
    /// Returns `None` when nothing that is typed in has the keyboard: a host
    /// then waits for the decided letters and hands them to `key`.
    pub fn compose(&mut self, page: &mut Page, rt: &mut Runtime, text: &str) -> Option<EventList> {
        self.change_by_input_method(page, rt, text, TextEdit::compose)
    }

    /// Types `text` in place of the letters `compose` showed; empty when the
    /// person gave them up.
    ///
    /// Returns `None` when nothing that is typed in has the keyboard.
    pub fn end_compose(&mut self, page: &mut Page, rt: &mut Runtime, text: &str) -> Option<EventList> {
        self.change_by_input_method(page, rt, text, TextEdit::end_compose)
    }

    /// What `compose` and `end_compose` do: `change` with `text`, of which a
    /// field takes as much as its `max_length=` has room for.
    fn change_by_input_method(&mut self, page: &mut Page, rt: &mut Runtime, text: &str, change: fn(&mut TextEdit, &str)) -> Option<EventList> {
        let mut events: EventList = EventList::new();
        if let Some(document) = self.document_typed_in(page, rt) {
            if rt.change_document(document, |edit| change(edit, text)) {
                self.push_event_of_text(page, rt, document, false, &mut events);
            }
            return Some(events);
        }
        let f: NodeId = self.focus.filter(|f| page.nodes[*f].kind == Kind::Input && hears_keys(page, rt, *f))?;
        let cap: usize = max_length(page, rt, f);
        self.edit_field(page, rt, f, &mut events, |edit| {
            let replaced: Range<SourceByte> = edit.composed().unwrap_or(edit.main_caret().range());
            let kept: usize = edit.text().chars().count() - edit.text()[replaced.start.0..replaced.end.0].chars().count();
            let room: String = text.chars().filter(|letter| !letter.is_control()).take(cap.saturating_sub(kept)).collect();
            change(edit, &room);
        });
        Some(events)
    }

    /// Where the caret shows, in the page's space, of the field or the Document
    /// that is typed in and has the keyboard. `None`: it is out of view, or
    /// nothing typed in has the keyboard.
    ///
    /// Needed by a host whose OS shows a list of choices while letters are
    /// composed: it goes beside the caret.
    pub fn caret_box(&self, page: &Page, rt: &Runtime, f: Frame<'_>, measure: &dyn TextMeasure) -> Option<RectEpx> {
        let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
        let node: NodeId = self.focus?;
        if page.nodes[node].kind != Kind::Input {
            return page.caret_box(node, rects);
        }
        let rect: RectEpx = *rects.get(node.index())?;
        let caret: RectEpx = match crate::field::view_of(page, node) {
            Some(view) => {
                let caret: RectEpx = view.caret_rect(self.caret);
                RectEpx { x: rect.x + caret.x, y: rect.y + caret.y, ..caret }
            }
            None => {
                let h: Epx = res.text_size(page, node) * 1.2;
                RectEpx { x: x_from_index(page, rt, res, rects, measure, node, self.caret), y: rect.y + (rect.h - h) / 2.0, w: res.zoomed(node, crate::field::CARET_WIDTH), h }
            }
        };
        (caret.bottom() > rect.y && caret.y < rect.bottom()).then_some(caret)
    }

    /// Moves the caret of the field of many lines `f` as `how` says, `k`
    /// the key that asks; with Shift held the selection follows it.
    ///
    /// Up on the first line and Down on the last one have no line to go
    /// to. A field with `on:key=` hears them, so a prompt can bring back
    /// what was written before; without the line, and with Shift held, the
    /// caret goes to the text's start or its end.
    #[allow(clippy::too_many_arguments)]
    fn move_between_lines(&mut self, page: &Page, rt: &mut Runtime, f: NodeId, how: LineMove, k: Key, mods: Mods, events: &mut EventList) {
        let text: &str = input_text(page, rt, f);
        let len: usize = text.chars().count();
        let caret: usize = self.caret.min(len);
        let Some(view) = crate::field::view_of(page, f) else { return };
        let mut goal: Option<Epx> = self.goal_x.take();
        let to: usize = match crate::field::moved_caret(view, text, caret, how, &mut goal) {
            Some(to) => whole_letter(text, to),
            None if !mods.shift && let Some(action) = event_action(page, f, "key") => {
                self.push_event(page, rt, events, f, EventKind::Key { key: k, mods }, Some(action));
                return;
            }
            None if matches!(how, LineMove::Up | LineMove::PageUp) => 0,
            None => len,
        };
        self.goal_x = goal;
        let from: usize = self.anchor.map_or(caret, |anchor| anchor.at.min(len));
        self.anchor = (mods.shift && from != to).then_some(Anchor { at: from, has_handles: false });
        self.caret = to;
        self.publish(rt, f);
        rt.dirty = true;
    }

    /// Focus leaves: the ring and caret go away; an Input commits once
    /// when its text CHANGED since focus (the focus-loss commit door), and so
    /// does a Document that is typed in.
    fn blur(&mut self, page: &Page, rt: &mut Runtime, events: &mut EventList) {
        let Some(f) = self.focus.take() else { return };
        self.focus_visible = false;
        rt.set_state(f, FOCUSED, false);
        set_chain(page, rt, f, FOCUS_WITHIN, false);
        rt.caret = None;
        rt.selection = None;
        rt.sel_handles = false;
        rt.edit_bar = None;
        self.anchor = None;
        if page.nodes[f].kind == Kind::Input {
            if input_text(page, rt, f) != self.committed {
                self.push_event(page, rt, events, f, EventKind::Change(text_value(page, rt, f)), event_action(page, f, "change"));
            }
        } else if page.nodes[f].kind == Kind::Document && rt.keyboard_left(f) {
            self.push_event_of_text(page, rt, f, true, events);
        }
        self.committed.clear();
    }

    /// The keyboard focus owner, if any.
    pub fn focused(&self) -> Option<NodeId> {
        self.focus
    }

    /// Hands focus over (None = just blur). The old owner blurs (an
    /// Input's pending text commits), the new one takes the FOCUSED bit
    /// by the D129 visible-focus rule: a key grant always shows the
    /// ring, a tap shows it only on caret controls — a tapped Button
    /// parks focus with no ring residue.
    #[allow(clippy::too_many_arguments)]
    fn grant(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], node: Option<NodeId>, by_key: bool, events: &mut EventList) {
        let moved = self.focus != node;
        if moved {
            self.blur(page, rt, events);
        }
        rt.focused_link = None;
        self.tell_kept(rt);
        let Some(n) = node else { return };
        self.focus = Some(n);
        self.tell_kept(rt);
        // The tool Tab comes back to in its Toolbar.
        if let Some(bar) = toolbar_of(page, res, n) {
            match self.toolbar_tools.iter_mut().find(|(of, _)| *of == bar) {
                Some(used) => used.1 = n,
                None => self.toolbar_tools.push((bar, n)),
            }
        }
        self.tell_dock_use(page, rt, n, events);
        // D129 modality: a key grant shows the ring, a pointer press
        // turns it off — re-tapping an already-focused box clears a
        // ring earlier keys put there.
        self.focus_visible = by_key;
        let in_field = page.nodes[n].kind == Kind::Input;
        if in_field {
            if moved {
                self.committed.clear();
                self.committed.push_str(input_text(page, rt, n));
            }
            self.caret = input_text(page, rt, n).chars().count();
            self.anchor = None;
            self.publish(rt, n);
        }
        let is_typed_in: bool = rt.is_editable(page, n);
        if is_typed_in {
            rt.start_editing(n);
            if moved {
                rt.keyboard_came(n);
            }
        }
        let warranted = self.focus_visible || in_field || is_typed_in;
        rt.set_state(n, FOCUSED, warranted);
        set_chain(page, rt, n, FOCUS_WITHIN, warranted);
        // follow_focus (GPAR113): a KEY grant scrolls its box into view
        // — a tap is already in view under the finger.
        if by_key && moved {
            self.scroll_into_view(page, rt, res, rects, n);
        }
        rt.dirty = true;
    }

    /// Nudges every Scroll/List above `node` just enough that its rect
    /// sits inside the viewport (the addon's ScrollContainer
    /// `follow_focus`) — clamped to the pannable range, never an
    /// overscroll; a glide on that Scroll stands down.
    fn scroll_into_view(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], node: NodeId) {
        let at: RectEpx = rt.rect_now(page, node, rects);
        self.scroll_place_into_view(page, rt, res, rects, scroll_ancestor(page, res, node), at);
    }

    /// `scroll_into_view` for a place of the page, `at`, in the Scroll
    /// `scroll` and those around it.
    fn scroll_place_into_view(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], scroll: Option<NodeId>, at: RectEpx) {
        let mut s = scroll;
        while let Some(sc) = s {
            let v = rects[sc];
            let r = at;
            let mut accum: PointEpx = rt.scroll[sc];
            let before: PointEpx = accum;
            if r.bottom() > v.bottom() {
                accum.y += r.bottom() - v.bottom();
            }
            if r.y < v.y {
                accum.y -= v.y - r.y;
            }
            if r.right() > v.right() {
                accum.x += r.right() - v.right();
            }
            if r.x < v.x {
                accum.x -= v.x - r.x;
            }
            if accum != before {
                let range: [Epx; 2] = scroll_range_now(page, rt, res, rects, sc);
                accum.x = accum.x.clamp(Epx::ZERO, range[0]);
                accum.y = accum.y.clamp(Epx::ZERO, range[1]);
                self.flings.take(|fl| fl.scroll == sc);
                if rt.scroll[sc] != accum {
                    rt.scroll[sc] = accum;
                    rt.dirty = true;
                }
            }
            s = scroll_ancestor(page, res, sc);
        }
    }

    /// A focused Slider's steps (the shipped slider_behavior): arrows
    /// move by `step=` (1 with none), Home/End jump to the ends —
    /// quantized from `min` and clamped (Range's rule). A step commits
    /// `change` directly, no `edit` (a step and a programmatic write
    /// are indistinguishable at the seam); one landing on the current
    /// value reports nothing.
    fn step_slider(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, f: NodeId, k: Key, events: &mut EventList) {
        let min = res.num(page, f, PropKey::Min).unwrap_or(0.0);
        let max = res.num(page, f, PropKey::Max).unwrap_or(100.0);
        let step = match res.num(page, f, PropKey::Step) {
            Some(s) if s > 0.0 => s,
            _ => 1.0,
        };
        let was = value_of(rt, res, page, f);
        let v = match k {
            Key::Right | Key::Up => snap_step(page, res, f, was + step),
            Key::Left | Key::Down => snap_step(page, res, f, was - step),
            Key::Home => min,
            _ => max,
        };
        if v != was {
            rt.set_prop(f, prop::VALUE, v);
            self.push_event(page, rt, events, f, EventKind::Change(Value::VNum(v)), event_action(page, f, "change"));
        }
    }

    /// A Toggle's logical sides (the shipped toggle_behavior):
    /// increment/End = on, decrement/Home = off; `selected` follows
    /// live, `change(bool)` once per genuine transition.
    fn set_toggle(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, f: NodeId, on: bool, events: &mut EventList) {
        let was = toggle_on(rt, res, page, f);
        rt.set_prop(f, prop::VALUE, if on { 1.0 } else { 0.0 });
        rt.set_state(f, SELECTED, on);
        if on != was {
            self.push_event(page, rt, events, f, EventKind::Change(Value::VBool(on)), event_action(page, f, "change"));
        }
    }

    /// Enter/Space on the focused control — the completions a finished
    /// tap runs (`change` first, then `activate`, the toggling-surface
    /// order), so a key accept and a tap are one law.
    fn activate_focused(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], f: NodeId, events: &mut EventList) {
        // `tap_pulse=true`: the press feedback plays on the completed tap
        // (the shipped `button.Pressed += Fx.TapPulse` hook — Godot's
        // `pressed` fires on release), a turnstile swing here
        // (`Runtime::tap_pulse`).
        if res.bool(page, f, PropKey::TapPulse).unwrap_or(false) {
            rt.tap_pulse(f);
        }
        match page.nodes[f].kind {
            Kind::Button | Kind::WindowButton => {
                if res.bool(page, f, PropKey::ToggleMode).unwrap_or(false) {
                    let on = !rt.has(f, SELECTED);
                    rt.set_state(f, SELECTED, on);
                    self.push_event(page, rt, events, f, EventKind::Change(Value::VBool(on)), event_action(page, f, "change"));
                }
                self.push_event(page, rt, events, f, EventKind::Activate, event_action(page, f, "activate"));
            }
            Kind::ListItem | Kind::TreeItem => self.press_row(page, rt, f, RowPick::Flip, events),
            Kind::Tab => self.tap_tab(page, rt, f, None, events),
            Kind::Check => {
                let on = !rt.has(f, SELECTED);
                rt.set_state(f, SELECTED, on);
                self.push_check_flip(page, rt, events, f, on);
            }
            Kind::Toggle => {
                let was = toggle_on(rt, res, page, f);
                self.set_toggle(page, rt, res, f, !was, events);
                self.push_event(page, rt, events, f, EventKind::Activate, event_action(page, f, "activate"));
            }
            Kind::Radio => self.pick_radio(page, rt, f, events),
            Kind::DropDown => {
                if let Some(info) = page.drop_down(f) {
                    rt.open_drop_down(page, info, rects);
                }
            }
            _ => {}
        }
    }

    /// Picks `radio`, for a tap and for Enter alike: one of N across its whole
    /// `choice` (nested Rows included); every Radio has one, a lone Radio is
    /// refused at build (G0069). `change` first, then the Radio's own
    /// `activate`. The one picked already stays picked, and reports no
    /// `change`.
    pub(super) fn pick_radio(&mut self, page: &Page, rt: &mut Runtime, radio: NodeId, events: &mut EventList) {
        let was_picked: bool = rt.has(radio, SELECTED);
        let choice: u16 = page.nodes[radio].choice;
        let mut change_action: Option<Action> = None;
        if choice != NO_CHOICE {
            for node in page.node_ids().filter(|node| page.nodes[*node].kind == Kind::Radio && page.nodes[*node].choice == choice) {
                rt.set_state(node, SELECTED, node == radio);
            }
            change_action = page.choices[usize::from(choice)].action;
        }
        if !was_picked {
            self.push_event(page, rt, events, radio, EventKind::Change(Value::VPick(page.nodes[radio].choice_place)), change_action);
        }
        self.push_event(page, rt, events, radio, EventKind::Activate, event_action(page, radio, "activate"));
    }

    /// A finished tap, or Enter, on a List's or a Tree's row.
    ///
    /// Selection is the mode's side effect (spec §5, the List owns it):
    /// `one` selects — never deselects by tap — `many` toggles, `off`
    /// nothing. `change` first, then the row's `activate` (the
    /// toggling-surface order).
    ///
    /// A Tree's row that is no leaf also opens or closes, between the
    /// two: `open` with its new side. All three are raised on the ROW,
    /// so each one's handler carries the row's key; a row with no `on:`
    /// line of its own answers with its List's or its Tree's.
    ///
    /// Under `select=many` a MOUSE picks as a file list's does (`how`):
    /// a plain click picks the row alone, Ctrl flips it, Shift picks
    /// from the row picked last to it. A click with Ctrl or Shift picks
    /// only: it opens no row and raises no `activate`.
    ///
    /// Needed in one place so a tap and a key accept are one law.
    fn press_row(&mut self, page: &Page, rt: &mut Runtime, row: NodeId, how: RowPick, events: &mut EventList) {
        let is_tree_row: bool = page.nodes[row].kind == Kind::TreeItem;
        let list: Option<NodeId> = list_ancestor(page, row);
        // A mouse's ways are `select=many`'s only.
        let how: RowPick = if list.is_some_and(|list| rt.selects_many(page, list)) { how } else { RowPick::Flip };
        if let Some(list) = list {
            let anchor: Option<ItemKey> = self.range_anchor.take().filter(|(of, _)| *of == list).map(|(_, key)| key);
            let is_changed: bool = match (how, &anchor) {
                (RowPick::Range { is_added }, Some(from)) => rt.pick_range(page, list, from, row, is_added),
                // No row picked before: the range is this row.
                (RowPick::Range { .. }, None) | (RowPick::Alone, _) => rt.pick_alone(page, list, row),
                (RowPick::Flip | RowPick::FlipOnly, _) => rt.tap_select(page, list, row),
            };
            // A range keeps the row it starts from, so a second click
            // with Shift grows or shrinks it from the same row.
            self.range_anchor = match (how, anchor) {
                (RowPick::Range { .. }, Some(from)) => Some((list, from)),
                _ => rt.item_key(page, row).cloned().map(|key| (list, key)),
            };
            if is_changed {
                self.push_row_change(page, rt, row, events);
            }
        }
        if matches!(how, RowPick::FlipOnly | RowPick::Range { .. }) {
            return;
        }
        if is_tree_row && let Some(side) = rt.flip_opened(page, row) {
            self.push_event(page, rt, events, row, EventKind::Open(side), event_action(page, row, "open"));
        }
        self.push_event(page, rt, events, row, EventKind::Activate, event_action(page, row, "activate"));
    }

    /// Raises the `change` of a selection that changed with the row
    /// `row`, on the row, so its handler carries the row's key. A row
    /// with no `on:change=` of its own answers with its List's.
    fn push_row_change(&mut self, page: &Page, rt: &mut Runtime, row: NodeId, events: &mut EventList) {
        self.push_event(page, rt, events, row, EventKind::Change(Value::VIdent(page.nodes[row].name)), event_action(page, row, "change"));
    }

    /// After a key with Shift moved the keyboard's cursor from `from`
    /// to `to`: under `select=many`, picks the rows from the row picked
    /// last to `to` (from `from` when no row was picked), and raises
    /// `change` when that changed the selection.
    ///
    /// Does nothing when the two are not rows of one List or Tree, or
    /// its `select=` is not `many`.
    fn pick_range_by_key(&mut self, page: &Page, rt: &mut Runtime, from: NodeId, to: NodeId, events: &mut EventList) {
        if !matches!(page.nodes[to].kind, Kind::ListItem | Kind::TreeItem) || !matches!(page.nodes[from].kind, Kind::ListItem | Kind::TreeItem) {
            return;
        }
        let Some(list) = list_ancestor(page, to).filter(|list| list_ancestor(page, from) == Some(*list) && rt.selects_many(page, *list)) else { return };
        let anchor: Option<ItemKey> = self.range_anchor.take().filter(|(of, _)| *of == list).map(|(_, key)| key).or_else(|| rt.item_key(page, from).cloned());
        let Some(anchor) = anchor else { return };
        let is_changed: bool = rt.pick_range(page, list, &anchor, to, false);
        self.range_anchor = Some((list, anchor));
        if is_changed {
            self.push_row_change(page, rt, to, events);
        }
    }

    /// Picks the row of `list`, a List or a Tree, that a key a field does
    /// not use moves to (`unused_keys_to=`): Up and Down the row before
    /// and after the one picked, Page Up and Page Down a view's length, as
    /// on the list's own rows; with no row picked, Down and Page Down the
    /// first, Up and Page Up the last. The row is scrolled into view, and
    /// a changed pick raises `change` on it, as a tap's does.
    ///
    /// Needed so a field that sorts out a list (Ctrl+P's box) picks in it
    /// while it keeps the keyboard: typing and picking need no press
    /// between them.
    ///
    /// Gotcha: no row that way, a list with `select=off` and a list whose
    /// `repeat` has no `by` pick nothing.
    #[allow(clippy::too_many_arguments)]
    fn pick_row_by_unused_key(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], list: NodeId, k: Key, events: &mut EventList) {
        let rows: Vec<RowAt> = rt.rows_in_order(page, list).into_iter().filter(|row| is_row_reachable(page, rt, res, *row)).collect();
        let picked: Option<ItemKey> = rt.selected_keys(page, list).into_iter().next();
        let at: Option<usize> = picked.as_ref().and_then(|key| rows.iter().position(|row| rt.key_at(page, *row) == Some(key)));
        let target: Option<RowAt> = match (at, k) {
            (None, Key::Down | Key::PageDown) => rows.first().copied(),
            (None, _) => rows.last().copied(),
            (Some(at), Key::Down) => rows.get(at + 1).copied(),
            (Some(at), Key::Up) => at.checked_sub(1).map(|before| rows[before]),
            (Some(at), _) => {
                let one: Option<RowAt> = if k == Key::PageDown { rows.get(at + 1).copied() } else { at.checked_sub(1).map(|before| rows[before]) };
                rt.row_node(page, rows[at]).and_then(|row| self.row_key_target(page, rt, res, rects, row, k)).or(one)
            }
        };
        let Some(key) = target.and_then(|row| rt.key_at(page, row)).cloned() else { return };
        let is_changed: bool = rt.set_selected(page, list, std::slice::from_ref(&key)).unwrap_or(false);
        rt.ask_to_reveal(list, &key, None);
        if is_changed && let Some(row) = target.and_then(|target| rt.row_node(page, target)) {
            self.push_row_change(page, rt, row, events);
        }
    }

    /// The row Home, End, Page Up or Page Down moves the keyboard's
    /// cursor to from the row `row`.
    ///
    /// Home and End: the first and the last row that shows. Page Down:
    /// the last row whole in view; from that row, the last row whose end
    /// is no more than one view's length on. Page Up the same, toward
    /// the first row. The length is along the way the rows scroll: down
    /// for a column, sideways for a strip.
    ///
    /// Returns `None` when no row lies that way, and for a page key on
    /// a `Tabs`.
    fn row_key_target(&self, page: &Page, rt: &Runtime, res: &Resolved, rects: &[RectEpx], row: NodeId, k: Key) -> Option<RowAt> {
        let holder: NodeId = list_ancestor(page, row)?;
        let mut rows: Vec<RowAt> = rt.rows_in_order(page, holder);
        let row: RowAt = rt.row_at(page, row);
        rows.retain(|other| *other == row || is_row_reachable(page, rt, res, *other));
        let at: usize = rows.iter().position(|other| *other == row)?;
        let is_sideways: bool = crate::layout::scroll_axes_of(page, res, holder).0;
        let span = |of: RowAt| -> (Epx, Epx) { rt.span_at(page, of, rects, is_sideways) };
        let (view_start, view_end): (Epx, Epx) = span(RowAt::Made(holder));
        let target: RowAt = match k {
            Key::Home => *rows.first()?,
            Key::End => *rows.last()?,
            _ if matches!(page.nodes[holder].kind, Kind::Tabs | Kind::Dock) => return None,
            Key::PageDown => {
                let after: &[RowAt] = &rows[at + 1..];
                let next: RowAt = *after.first()?;
                let limit: Epx = if span(next).1 <= view_end { view_end } else { span(row).1 + (view_end - view_start) };
                after.iter().rev().copied().find(|other| span(*other).1 <= limit).unwrap_or(next)
            }
            _ => {
                let before: &[RowAt] = &rows[..at];
                let next: RowAt = *before.last()?;
                let limit: Epx = if span(next).0 >= view_start { view_start } else { span(row).0 - (view_end - view_start) };
                before.iter().copied().find(|other| span(*other).0 >= limit).unwrap_or(next)
            }
        };
        (target != row).then_some(target)
    }

    /// Notes that the person uses the group of a Dock that `node` is in, as
    /// a press there does: the tab keys act on it, a new pane opens in it,
    /// and the Dock's `change` says so when another pane is in use now.
    ///
    /// Needed by a host that shows another page in a box of this one
    /// (`ChildPage`): a press there goes to that page, and this one hears
    /// nothing of it. gogo's input does it for every press of its own.
    ///
    /// Returns the Dock's `change`, on the tab of the pane in use, when
    /// that pane is another now; no event otherwise.
    pub fn note_dock_use(&self, page: &Page, rt: &mut Runtime, node: NodeId) -> EventList {
        let mut events: EventList = EventList::new();
        self.tell_dock_use(page, rt, node, &mut events);
        events
    }

    /// `note_dock_use`, its event pushed to `events`.
    fn tell_dock_use(&self, page: &Page, rt: &mut Runtime, node: NodeId, events: &mut EventList) {
        if let Some(tab) = rt.note_dock_use(page, node) {
            self.push_event(page, rt, events, tab, EventKind::Change(Value::VPick(page.nodes[tab].choice_place)), event_action(page, tab, "change"));
        }
    }

    /// Picks the tab `tab`, and sends its `change`, carrying the tab's place.
    /// The `Tabs`' own line answers for a tab that names none.
    ///
    /// `press`: the pointer that pressed it, and when it landed. `None` for
    /// Enter.
    ///
    /// Returns false when `tab` is picked already: no event then.
    fn pick_tab(&mut self, page: &Page, rt: &mut Runtime, tab: NodeId, press: Option<(u64, f64)>, events: &mut EventList) -> bool {
        let Some(tabs) = list_ancestor(page, tab) else { return false };
        let shown_before: Option<NodeId> = rt.tab_shown_beside(page, tabs, tab);
        if !rt.pick_tab_row(page, tabs, tab) {
            return false;
        }
        self.tab_pick = press.map(|(_, began_at)| PickedTab { tab, began_at, shown_before });
        self.push_event(page, rt, events, tab, EventKind::Change(Value::VPick(page.nodes[tab].choice_place)), event_action(page, tab, "change"));
        true
    }

    /// A tap on the tab `tab` ends, or Enter is pressed there: `change` when
    /// that picks it, or `reselect` when it was picked before the press, then
    /// `activate`.
    ///
    /// The mouse picked it as its button went down (`touch_press`), so its
    /// lift picks nothing. Needed because the page may have picked another
    /// tab in between: a tab "+" that opens a new one would take the pick
    /// back.
    ///
    /// `press`: as `pick_tab`'s.
    fn tap_tab(&mut self, page: &Page, rt: &mut Runtime, tab: NodeId, press: Option<(u64, f64)>, events: &mut EventList) {
        let is_mouse: bool = press.is_some_and(|(id, _)| id == MOUSE_ID);
        if is_mouse || !self.pick_tab(page, rt, tab, press, events) {
            // By this very press, or by the first click of a double click.
            let was_just_picked: bool = self.tab_pick.zip(press).is_some_and(|(pick, (id, began_at))| pick.tab == tab && self.is_in_a_row(id, pick.began_at, began_at));
            // Kept through the press that picked, for a second click.
            self.tab_pick.take_if(|pick| press.is_none_or(|(_, began_at)| began_at > pick.began_at));
            if !was_just_picked && let Some(action) = event_action(page, tab, "reselect") {
                self.push_event(page, rt, events, tab, EventKind::Reselect, Some(action));
            }
        }
        self.push_event(page, rt, events, tab, EventKind::Activate, event_action(page, tab, "activate"));
    }

    /// The keys a Tabs takes whoever has the keyboard, a text field
    /// too: Ctrl+Tab picks the next tab and Ctrl+Shift+Tab the one
    /// before (each wraps), Ctrl+W asks to close the picked tab
    /// (`on:close=`).
    ///
    /// The Tabs that takes the key: the innermost one around the node
    /// that has the keyboard, else the first one of the page that
    /// shows.
    ///
    /// Needed apart from `key` so a host that stacks pages (a page in a
    /// tab of another page's Tabs) asks each page from the inside out,
    /// and hands the key on only when no page took it.
    ///
    /// Returns `None` when `k` is no such key, or this page has no Tabs
    /// to take it; the events otherwise (none when one tab is all there
    /// is).
    pub fn tabs_key(&mut self, page: &Page, rt: &mut Runtime, k: Key, mods: Mods) -> Option<EventList> {
        if !Input::is_tabs_key(k, mods) {
            return None;
        }
        let is_close: bool = matches!(k, Key::Char(_));
        let step: isize = match k {
            Key::Tab if !mods.shift => 1,
            _ => -1,
        };
        let tabs: NodeId = self.tabs_for_keys(page, rt)?;
        let mut events: EventList = EventList::new();
        let rows: Vec<NodeId> = rt.tab_rows(page, tabs);
        let picked: Option<NodeId> = rt.picked_tab_row(page, tabs);
        // A Dock hands on what its group has no use for: one pane to walk
        // to, or one that never closes. The keys then act on the tabs the
        // page itself is in.
        if page.nodes[tabs].kind == Kind::Dock && picked.is_none_or(|picked| if is_close { !is_closable(page, picked) } else { rows.len() < 2 }) {
            return None;
        }
        let Some(picked) = picked else { return Some(events) };
        if is_close {
            self.push_event(page, rt, &mut events, picked, EventKind::Close, event_action(page, picked, "close"));
            return Some(events);
        }
        let live: Vec<NodeId> = rows.into_iter().filter(|row| !rt.disabled(page, *row)).collect();
        let Some(at) = live.iter().position(|row| *row == picked) else { return Some(events) };
        let next: NodeId = live[(at as isize + step).rem_euclid(live.len() as isize) as usize];
        if next != picked && rt.pick_tab_row(page, tabs, next) {
            self.push_event(page, rt, &mut events, next, EventKind::Change(Value::VPick(page.nodes[next].choice_place)), event_action(page, next, "change"));
        }
        Some(events)
    }

    /// The Surface with `on:key=` that has the keyboard.
    fn surface_for_keys(&self, page: &Page) -> Option<(NodeId, Action)> {
        let surface: NodeId = self.focus.filter(|f| page.nodes[*f].kind == Kind::Surface)?;
        Some((surface, event_action(page, surface, "key")?))
    }

    /// Whether the keyboard is on a Surface with `on:key=`: its code hears
    /// every key, Tab, Escape and Ctrl+W too. Ctrl+Tab and Ctrl+Shift+Tab
    /// alone still walk the tabs of a Tabs (`is_walk_of_tabs`).
    ///
    /// Needed by a terminal, whose program has a use for each key, and by the
    /// host, which has uses of its own for some: it hands them here instead.
    pub fn takes_every_key(&self, page: &Page) -> bool {
        self.surface_for_keys(page).is_some()
    }

    /// Whether `k` with `mods` held goes to the next tab or the one before:
    /// Ctrl+Tab, Ctrl+Shift+Tab.
    #[inline]
    pub fn is_walk_of_tabs(k: Key, mods: Mods) -> bool {
        mods.ctrl && !mods.alt && matches!(k, Key::Tab | Key::TabBack)
    }

    /// Whether `k` with `mods` held is a key a Tabs takes (`tabs_key`):
    /// Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+W.
    ///
    /// Needed so a host that stacks pages asks them for a Tabs only at
    /// such a key, not at every key typed.
    #[inline]
    pub fn is_tabs_key(k: Key, mods: Mods) -> bool {
        Input::is_walk_of_tabs(k, mods) || (mods.ctrl && !mods.alt && matches!(k, Key::Char('w' | 'W')) && !mods.shift)
    }

    /// The Tabs the tab keys go to (`tabs_key`).
    fn tabs_for_keys(&self, page: &Page, rt: &Runtime) -> Option<NodeId> {
        let mut at: NodeId = self.focus.unwrap_or(NO_NODE);
        while at != NO_NODE {
            if matches!(page.nodes[at].kind, Kind::Tabs | Kind::Dock) {
                return Some(at);
            }
            at = page.declared_parent(at);
        }
        let res: &Resolved = rt.resolved();
        (0..page.nodes.len()).map(NodeId::from_index).find(|node| (page.nodes[*node].kind == Kind::Dock || page.nodes[*node].kind == Kind::Tabs && !crate::dock::is_strip(page, *node)) && !rt.disabled(page, *node) && (res.placement.len() != page.nodes.len() || !is_out_of_sight(page, res, *node)))
    }

    /// A wheel tick rides the same logical pair the arrows use (spec
    /// section 5.5: keyboard, reader and wheel share one path): up =
    /// increment, down = decrement, on the steppable control under the
    /// POINTER (Slider, Toggle) — which also takes focus, parked like
    /// any pointer grant. Panning a Scroll by wheel is the desktop
    /// conveniences round (GP42), not this.
    ///
    /// A box with `on:wheel=` under the pointer takes the turn first, as
    /// a `Wheel` event: what the wheel does there is the code's to say
    /// (zoom at the mouse). `notches` above 0: away from user.
    pub fn wheel(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, at: PointEpx, notches: f32, mods: Mods) -> EventList {
        let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
        let up: bool = notches > 0.0;
        let mut events: EventList = EventList::new();
        let mut n = crate::draw::hit_under_splitters(page, f, at, false, Epx::ZERO);
        // GP52/GP53: a `behavior` instance is steppable anywhere on its
        // surface — found before the kind walk (its root wears a body
        // kind, not Slider). The behavior hears increment/decrement
        // whether or not it owns the arrow keys (the addon's wheel law).
        if let Some(bi) = n.and_then(|h| behavior_at(page, h)) {
            let b = live_behavior(page, res, bi);
            if rt.disabled(page, b.root) {
                return events;
            }
            if let Some(mi) = self.registry.find(page.str(b.name)) {
                self.grant(page, rt, res, rects, Some(b.root), false, &mut events);
                self.run_key_action(page, rt, res, rects, &b, mi, if up { KeyAction::Increment } else { KeyAction::Decrement }, &mut events);
            }
            return events;
        }
        let mut wheel_action: Option<Action> = None;
        while let Some(c) = n {
            if matches!(page.nodes[c].kind, Kind::Slider | Kind::Toggle) {
                break;
            }
            wheel_action = event_action(page, c, "wheel");
            if wheel_action.is_some() {
                break;
            }
            // Placed: the wheel turns the control the pointer is drawn over.
            let p = res.placed_parent(page, c);
            n = if p == NO_NODE { None } else { Some(p) };
        }
        let Some(c) = n else { return events };
        if rt.disabled(page, c) {
            return events;
        }
        if wheel_action.is_some() {
            let r: RectEpx = rects[c];
            self.push_event(page, rt, &mut events, c, EventKind::Wheel { at: at - r.origin(), notches, mods }, wheel_action);
            return events;
        }
        self.grant(page, rt, res, rects, Some(c), false, &mut events);
        match page.nodes[c].kind {
            Kind::Slider => self.step_slider(page, rt, res, c, if up { Key::Up } else { Key::Down }, &mut events),
            _ => self.set_toggle(page, rt, res, c, up, &mut events),
        }
        events
    }

    /// The selected span ordered (lo, hi) in chars; `None` = nothing
    /// selected (a collapsed anchor counts as nothing).
    fn selection(&self) -> Option<(usize, usize)> {
        let a: usize = self.anchor?.at;
        if a == self.caret {
            return None;
        }
        Some((a.min(self.caret), a.max(self.caret)))
    }

    /// The focused field's selected text — the shell's copy door reads
    /// it (gogo never touches a clipboard itself).
    pub fn selected_text(&self, page: &Page, rt: &Runtime) -> Option<String> {
        let f = self.focus?;
        match page.nodes[f].kind {
            Kind::Input => {
                let (lo, hi) = self.selection()?;
                Some(input_text(page, rt, f).chars().skip(lo).take(hi - lo).collect())
            }
            // A Document's words as they show (`Runtime::selected_words`);
            // in one that is typed in, with nothing selected, the line.
            Kind::Document => rt.copied_words(page, f),
            _ => None,
        }
    }

    /// Drops the selection of the Document that has the keyboard: the
    /// back key, or Escape, takes it away before it goes back. In one that
    /// is typed in with many carets, all but the first one put.
    ///
    /// Returns whether there was one to drop.
    pub fn drop_selection(&mut self, page: &Page, rt: &mut Runtime) -> bool {
        let Some(f) = self.focus.filter(|f| page.nodes[*f].kind == Kind::Document && rt.has_document_selection(*f)) else { return false };
        rt.ask_select(f, SelectAsk::Drop);
        if rt.edit_bar == Some(f) {
            rt.edit_bar = None;
        }
        true
    }

    /// Pastes `text` into the focused field — a standing selection is
    /// replaced, else it inserts at the caret. One `edit` when the text
    /// genuinely changes; `max_length=` caps the RESULT like typing (the
    /// paste is trimmed to fit). Control characters are dropped, but for
    /// the line breaks and the tabs of a field of many lines; every line
    /// break is one `\n` there. The clipboard itself is the shell's — gogo
    /// only takes text in.
    ///
    /// Into a Document that is typed in, at each caret, its line breaks made
    /// the file's own. A line `selected_text` gave with nothing selected goes
    /// over the caret's line.
    pub fn paste(&mut self, page: &mut Page, rt: &mut Runtime, paste: &str) -> EventList {
        let mut events: EventList = EventList::new();
        if let Some(document) = self.document_typed_in(page, rt) {
            if rt.change_document(document, |edit| crate::document::edit::paste(edit, paste)) {
                self.push_event_of_text(page, rt, document, false, &mut events);
            }
            return events;
        }
        let Some(f) = self.focus.filter(|f| page.nodes[*f].kind == Kind::Input) else { return events };
        let is_multiline: bool = crate::field::view_of(page, f).is_some();
        let cap: usize = max_length(page, rt, f);
        self.edit_field(page, rt, f, &mut events, |edit| {
            let selected: Range<SourceByte> = edit.main_caret().range();
            let kept: usize = edit.text().chars().count() - edit.text()[selected.start.0..selected.end.0].chars().count();
            let room: usize = cap.saturating_sub(kept);
            let words: String = if is_multiline {
                paste.replace("\r\n", "\n").chars().map(|c| if c == '\r' { '\n' } else { c }).filter(|c| !c.is_control() || matches!(c, '\n' | '\t')).take(room).collect()
            } else {
                paste.chars().filter(|c| !c.is_control()).take(room).collect()
            };
            edit.paste(&words, None);
        });
        events
    }

    /// Removes the selected span (the cut's second half — the shell
    /// copies first, then calls this). One `edit`; nothing selected =
    /// nothing happens, but in a Document that is typed in: there the
    /// carets' lines go, as `selected_text` gave them.
    pub fn delete_selection(&mut self, page: &mut Page, rt: &mut Runtime) -> EventList {
        let mut events: EventList = EventList::new();
        if let Some(document) = self.document_typed_in(page, rt) {
            let is_changed: bool = rt.change_document(document, |edit| {
                crate::document::edit::keep_copied(edit.cut());
            });
            if is_changed {
                self.push_event_of_text(page, rt, document, false, &mut events);
            }
            return events;
        }
        let Some(f) = self.focus.filter(|f| page.nodes[*f].kind == Kind::Input) else { return events };
        if self.selection().is_some() {
            self.edit_field(page, rt, f, &mut events, |edit| edit.run(EditCommand::Delete(Move::Left), &mut MonospaceRows::default()));
        }
        events
    }

    /// Writes the caret + selection into the runtime — the drawer takes
    /// the caret bar and the highlight from these two.
    fn publish(&self, rt: &mut Runtime, f: NodeId) {
        rt.caret = Some((f, self.caret as u32));
        rt.selection = self.selection().map(|(lo, hi)| (f, lo as u32, hi as u32));
        rt.sel_handles = rt.selection.is_some() && self.anchor.is_some_and(|anchor| anchor.has_handles);
        rt.composed = self.field.as_ref().filter(|(node, _)| *node == f).and_then(|(_, edit)| {
            let composed: Range<SourceByte> = edit.composed()?;
            let (lo, hi): (usize, usize) = (letters_before(edit.text(), composed.start), letters_before(edit.text(), composed.end));
            // The caret that left them by a press leaves them as letters.
            (hi == self.caret).then_some((f, lo as u32, hi as u32))
        });
    }

    /// Code hands the keyboard to `node` (the shipped `GrabFocus` — the
    /// text page's edit box takes the caret the moment a callout is
    /// tapped for editing, no second tap on the box); `None` takes it
    /// back (`ReleaseFocus`). The field's caret lands at its end and the
    /// host's IME arm reads the runtime's caret as it would after a tap.
    /// Returns the events the hand-over raises (the old owner's commit).
    pub fn focus_on(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, node: Option<NodeId>) -> EventList {
        let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
        let mut events: EventList = EventList::new();
        // First: a row that lost its item since took the cursor with it, and
        // must not take it off `node` at the next call.
        self.follow_runtime(page, rt);
        self.grant(page, rt, res, rects, node, false, &mut events);
        if node.is_none() {
            rt.caret = None;
            rt.selection = None;
            rt.sel_handles = false;
        }
        events
    }

    /// The focused Input's text + selection span for seeding an IME
    /// (GPAR112): `None` when no Input holds the caret. No selection =
    /// a collapsed span at the caret.
    pub fn ime_seed(&self, page: &Page, rt: &Runtime) -> Option<(String, usize, usize)> {
        let f = self.focus.filter(|f| page.nodes[*f].kind == Kind::Input)?;
        let (lo, hi) = self.selection().unwrap_or((self.caret, self.caret));
        Some((input_text(page, rt, f).to_string(), lo, hi))
    }

    /// One whole-text update FROM an IME (GPAR112, the GameActivity
    /// path): an Android soft keyboard owns the text while a field is
    /// focused — autocorrect and swipe typing rewrite spans, so its
    /// edits arrive as the full text + cursor, never as keys. Applies
    /// `max_length` like typing, moves the caret, streams `edit` once
    /// per genuine change; the commit law is untouched (Enter and the
    /// focus-loss doors still commit once per genuine change).
    pub fn ime_replace(&mut self, page: &mut Page, rt: &mut Runtime, text: &str, start: usize, end: usize) -> EventList {
        let mut events: EventList = EventList::new();
        let Some(f) = self.focus.filter(|f| page.nodes[*f].kind == Kind::Input) else { return events };
        let cap: usize = max_length(page, rt, f);
        let new: String = text.chars().take(cap).collect();
        let len = new.chars().count();
        self.caret = end.min(len);
        // The IME's span becomes the selection (a keyboard's own
        // long-press select shows in the field). A finger's keeps its
        // handles: the IME tells what it was told.
        let at: usize = start.min(len);
        let has_handles: bool = self.anchor.is_some_and(|anchor| anchor.has_handles);
        self.anchor = (at != self.caret).then_some(Anchor { at, has_handles });
        self.publish(rt, f);
        rt.dirty = true;
        if new != input_text(page, rt, f) {
            rt.set_text(page, f, &new);
            self.push_event(page, rt, &mut events, f, EventKind::Edit(text_value(page, rt, f)), event_action(page, f, "edit"));
        }
        events
    }

    /// What a captured mouse did, handed to `surface` with no search for
    /// the node under it: the cursor is hidden and has no place. `surface`
    /// is the page's `Runtime::mouse_capture`.
    ///
    /// A move with no button down goes to the Surface's `on:hover=`, as
    /// `Over`; a move with one down and every change of a button to its
    /// `on:pointer=`; the wheel to its `on:wheel=`. A Surface that does
    /// not write the word hears nothing of that kind.
    ///
    /// `at`: where the mouse was when it was captured, in the page's
    /// space; every sample's `at` says that place inside the Surface.
    /// A move's `dx` and `dy` are in the mouse's own counts and reach the
    /// sample as `mouse_counts`, its `step` zero: counts are not epx, the
    /// program multiplies them by its own sensitivity. Every move the
    /// device reported is one call and one event; none is summed.
    ///
    /// Needed apart from `touch` and `hover_sample`: those look for the
    /// node under a place, and keep a press and a hovered look, none of
    /// which a mouse with no place has.
    ///
    /// Returns the event, or none. Allocates nothing.
    #[allow(clippy::too_many_arguments)]
    #[inline]
    pub fn captured_mouse(&self, page: &Page, rt: &mut Runtime, f: Frame<'_>, surface: impl NodeName, at: PointEpx, what: CapturedMouse, buttons: Buttons, t: f64, mods: Mods) -> EventList {
        self.captured_mouse_by_id(page, rt, f, surface.node(), at, what, buttons, t, mods)
    }

    /// What `captured_mouse` does, by the id of the node.
    #[allow(clippy::too_many_arguments)]
    fn captured_mouse_by_id(&self, page: &Page, rt: &mut Runtime, f: Frame<'_>, surface: NodeId, at: PointEpx, what: CapturedMouse, buttons: Buttons, t: f64, mods: Mods) -> EventList {
        let mut events: EventList = EventList::new();
        let Some(rect) = f.rects().get(surface.index()).copied() else { return events };
        if rt.disabled(page, surface) {
            return events;
        }
        let sample = |dx: f32, dy: f32| PointerSample { mouse_counts: (dx, dy), ..PointerSample::of(&Touch { mods, ..Touch::mouse(Phase::Move, at, t, buttons) }, self.px_per_epx, rect, PointEpx::ZERO) };
        let pointer_action = || pointer_wire(page, surface).map(|(action, _)| action);
        let (action, kind): (Option<Action>, EventKind) = match what {
            CapturedMouse::Move { dx, dy } if buttons.is_none() => (event_action(page, surface, "hover"), EventKind::Hover(HoverPhase::Over, sample(dx, dy))),
            CapturedMouse::Move { dx, dy } => (pointer_action(), EventKind::Pointer(Phase::Move, sample(dx, dy))),
            CapturedMouse::Press(phase) => (pointer_action(), EventKind::Pointer(phase, sample(0.0, 0.0))),
            CapturedMouse::Wheel { notches } => (event_action(page, surface, "wheel"), EventKind::Wheel { at: at - rect.origin(), notches, mods }),
        };
        if let Some(action) = action {
            self.push_event(page, rt, &mut events, surface, kind, Some(action));
        }
        events
    }

    /// One mouse-motion sample — the shell calls this for a REAL mouse
    /// only (D75: touch never hovers). The topmost input-taking box
    /// under the cursor and EVERY ancestor hold `hovered` (the chain
    /// reading, user call 2026-09-02); while a press is active hover is
    /// FROZEN — the capture bracket: slipping off a held button keeps
    /// its hovered look, and nothing new hovers until release. Motion
    /// never changes modality (D129).
    ///
    /// Short for `hover_sample` with a sample of the mouse, no button
    /// down, at time 0.
    ///
    /// Returns `on:hover=` events of the box under the mouse.
    pub fn hover(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, at: PointEpx) -> EventList {
        self.hover_sample(page, rt, f, Touch::mouse(Phase::Move, at, 0.0, Buttons::NONE))
    }

    /// One sample of a pointer that presses nothing: a mouse with no
    /// button down, a pen above the screen. `on:hover=` of the box under
    /// it hears `Over`; the box it was over before hears `Left`.
    /// `t.phase` is not read.
    pub fn hover_sample(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, t: Touch) -> EventList {
        let mut events: EventList = EventList::new();
        // Frozen while any pointer presses on this page: slipping off a
        // held button keeps its hovered look, and nothing new hovers.
        if self.is_pressed() {
            return events;
        }
        rt.is_mouse_over = true;
        rt.is_hover_owed = false;
        rt.scroll_bars.is_thin = false;
        let rects: &[RectEpx] = f.rects();
        let new: Option<NodeId> = self.hit_or_bar(page, rt, f, t.at);
        self.light_menu_item(page, rt, new);
        let is_same_box: bool = self.hover == new;
        self.apply_hover(page, rt, new, rects, &t, &mut events);
        self.mouse_cursor = cursor_over(page, rt, f, new, t.at);
        if let (Some(node), Some(action)) = (new, self.hover_action) {
            let step: PointEpx = if is_same_box { t.at - self.hover_last } else { PointEpx::ZERO };
            self.push_event(page, rt, &mut events, node, EventKind::Hover(HoverPhase::Over, PointerSample::of(&t, self.px_per_epx, rects[node], step)), Some(action));
        }
        self.hover_last = t.at;
        events
    }

    /// The mouse left the window (or this page): nothing hovers here.
    ///
    /// Returns `Left` for the `on:hover=` box it was over. Place in that
    /// event is (0, 0): page's rects are not at hand here.
    pub fn unhover(&mut self, page: &Page, rt: &mut Runtime) -> EventList {
        let mut events: EventList = EventList::new();
        rt.is_mouse_over = false;
        let gone: Touch = Touch::mouse(Phase::Move, self.hover_last, 0.0, Buttons::NONE);
        if self.bar_drag.is_none() && rt.scroll_bars.under_mouse.take().is_some() {
            rt.dirty = true;
        }
        self.apply_hover(page, rt, None, &[], &gone, &mut events);
        self.mouse_cursor = MouseCursor::Arrow;
        events
    }

    /// The cursor the mouse shows where it hovers on this page: the hand
    /// over a link's words, the text cursor over words a drag selects, a
    /// Splitter's arrows, else the arrow. It follows `hover_sample`
    /// and `unhover`; a page the mouse is not over answers the arrow.
    ///
    /// Needed by a host with a window: it shows the system's cursor of
    /// this shape (TurboDot's `start` does).
    pub fn mouse_cursor(&self) -> MouseCursor {
        let of_surface = self.hover.and_then(|under| self.surface_cursors.iter().find(|(surface, _)| *surface == under));
        of_surface.map_or(self.mouse_cursor, |(_, cursor)| *cursor)
    }

    /// Says which cursor the mouse shows over `surface`, from now on.
    ///
    /// Needed because gogo does not know what the code of a Surface drew:
    /// a link there, or words, look to it like the rest.
    pub fn set_surface_cursor(&mut self, surface: impl NodeName, cursor: MouseCursor) {
        let node: NodeId = surface.node();
        match self.surface_cursors.iter_mut().find(|(surface, _)| *surface == node) {
            Some((_, shown)) => *shown = cursor,
            None => self.surface_cursors.push((node, cursor)),
        }
    }

    /// Looks again what a mouse that stands still is over, after a frame
    /// that moved boxes under it (`Runtime::is_hover_owed`).
    ///
    /// Needed because only the mouse's own moves are heard: the wheel
    /// scrolls a List under it, and the row that was lit is then
    /// somewhere else.
    ///
    /// A box with `on:hover=` is left to the next move: its event says
    /// the mouse moved.
    fn look_under_mouse(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>) {
        // Hover stands still while something presses: the look waits for
        // the lift.
        self.is_hover_late = self.is_pressed();
        if self.is_hover_late || !rt.is_mouse_over || self.hover_action.is_some() {
            return;
        }
        let new: Option<NodeId> = self.hit_or_bar(page, rt, f, self.hover_last);
        if new.is_some_and(|node| event_action(page, node, "hover").is_some()) {
            return;
        }
        let still: Touch = Touch::mouse(Phase::Move, self.hover_last, 0.0, Buttons::NONE);
        // Nothing is said: neither box hears the mouse.
        self.apply_hover(page, rt, new, f.rects(), &still, &mut EventList::new());
        self.mouse_cursor = cursor_over(page, rt, f, new, self.hover_last);
    }

    /// The node the mouse is over at `at`: what `hit` finds there, or the
    /// box whose scroll bar is there. Notes which bar that is.
    ///
    /// Needed so the row under a bar is not lit while the mouse is on the
    /// bar: a press there takes the bar. A strip's stays lit: a press there is
    /// for the tab.
    fn hit_or_bar(&self, page: &Page, rt: &mut Runtime, f: Frame<'_>, at: PointEpx) -> Option<NodeId> {
        let over: Option<NodeId> = self.over_with_menu(page, rt, hit(page, f, at, false));
        let found: Option<(NodeId, Bar, PointEpx)> = bar_at(page, rt, f, over, at);
        let bar: Option<BarUnderMouse> = found.map(|(node, bar, _)| BarUnderMouse { node, is_sideways: bar.is_sideways, is_held: false });
        if rt.scroll_bars.under_mouse != bar {
            rt.scroll_bars.under_mouse = bar;
            rt.dirty = true;
        }
        found.filter(|(_, bar, _)| !bar.is_over_strip).map(|(node, ..)| node).or(over)
    }

    /// A press of the mouse on a scroll bar holds the bar. On its grabber, the
    /// bar follows the mouse. Beside it, the box scrolls a page towards the
    /// mouse, and on while it is held until the grabber is there (`PageScroll`).
    /// A strip's bar waits for the mouse to move first (`BarDrag::still`), and is
    /// taken by its grabber alone: beside that, the press is for the tab.
    ///
    /// Moves no keyboard cursor and presses no node: a field being typed in
    /// keeps the keyboard while the page is scrolled.
    ///
    /// Returns whether a bar was there.
    fn take_bar(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, t: &Touch) -> bool {
        let Some((node, bar, at)) = bar_at(page, rt, f, hit(page, f, t.at, false), t.at) else { return false };
        if self.is_held(node) || rt.disabled(page, node) {
            return false;
        }
        let held_at: Option<Epx> = bar.grabber.contains(at).then(|| bar.along(at) - bar.grabber_start());
        if held_at.is_none() && bar.is_over_strip {
            return false;
        }
        self.flings.take(|fling| fling.scroll == node);
        let drag = BarDrag { id: t.id, node, is_sideways: bar.is_sideways, held_at, still: bar.is_over_strip.then_some(*t) };
        self.bar_drag = Some(drag);
        if held_at.is_none() {
            self.start_page_scroll(page, rt, f, node, &bar, at);
            self.hover_last = t.at;
        } else {
            self.page_scroll = None;
        }
        rt.scroll_bars.under_mouse = Some(BarUnderMouse { node, is_sideways: bar.is_sideways, is_held: true });
        rt.dirty = true;
        if drag.still.is_none() && held_at.is_some() {
            self.drag_bar(page, rt, f, drag, t);
        }
        self.tell_kept(rt);
        true
    }

    /// Has the box `node`, whose `bar` was pressed at `at` beside the grabber,
    /// scroll a page towards there. Pressed again while it glides, it goes on
    /// from where that glide ends.
    fn start_page_scroll(&mut self, page: &Page, rt: &Runtime, f: Frame<'_>, node: NodeId, bar: &Bar, at: PointEpx) {
        let is_sideways: bool = bar.is_sideways;
        let shown: Epx = bar.along(rt.scroll[node]);
        let is_to_end: bool = bar.along(at) >= bar.grabber_start();
        let from: Epx = self.page_scroll.filter(|before| before.node == node && before.is_sideways == is_sideways && before.is_to_end == is_to_end).map_or(shown, |before| before.to);
        let to: Epx = next_page(page, f.rects(), node, bar, bar.along(at), from, is_to_end);
        self.page_scroll = Some(PageScroll { node, is_sideways, is_to_end, to, shown, next_in_sec: Some(SECOND_PAGE_AFTER_SEC) });
    }

    /// Moves the box that scrolls by pages on by `dt` seconds, and has the next
    /// page come while the mouse holds the bar.
    ///
    /// Returns whether it scrolls, or waits for the next page.
    #[cold]
    #[inline(never)]
    fn tick_page_scroll(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, dt: f32) -> bool {
        if !rt.scroll_shifts.is_empty() {
            self.follow_scroll_shifts(rt);
        }
        let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
        let Some(mut scroll) = self.page_scroll.take() else { return false };
        let node: NodeId = scroll.node;
        if node.index() >= rects.len() || is_out_of_sight(page, res, node) || rt.disabled(page, node) {
            return false;
        }
        let is_always: bool = Bars::read(res, page, node, PropKey::Bars) == Some(Bars::Always);
        let Some(bar) = bars_of(page, res, rects, node, rt.scroll_bars.is_thin, is_always)[usize::from(!scroll.is_sideways)] else { return false };
        let now: Epx = bar.along(rt.scroll[node]);
        if now != scroll.shown {
            return false;
        }
        if let Some(mut wait) = scroll.next_in_sec {
            let shift: DrawnShift = crate::draw::drawn_shift(page, f, node);
            let at: PointEpx = PointEpx { x: self.hover_last.x - shift.offset_x, y: self.hover_last.y - shift.offset_y };
            wait -= dt;
            while wait <= 0.0 {
                wait += NEXT_PAGE_AFTER_SEC;
                scroll.to = next_page(page, rects, node, &bar, bar.along(at), scroll.to, scroll.is_to_end);
            }
            scroll.next_in_sec = Some(wait);
        }
        // The content may have become shorter.
        scroll.to = scroll.to.clamp(Epx::ZERO, bar.range.max(Epx::ZERO));
        let left: Epx = scroll.to - now;
        let offset: Epx = if left.0.abs() < 0.5 { scroll.to } else { now + left * (1.0 - (-dt / PAGE_GLIDE_SEC).exp()) };
        if offset != now {
            let to: &mut PointEpx = &mut rt.scroll[node];
            *(if scroll.is_sideways { &mut to.x } else { &mut to.y }) = offset;
            rt.dirty = true;
        }
        scroll.shown = offset;
        let goes_on: bool = scroll.next_in_sec.is_some() || offset != scroll.to;
        self.page_scroll = goes_on.then_some(scroll);
        goes_on || offset != now
    }

    /// One sample of the mouse that pressed a strip's bar and has not dragged
    /// it yet. Once it moved it drags the bar; let go where it was pressed, it
    /// pressed what is under the bar.
    ///
    /// Returns what that press did.
    #[cold]
    #[inline(never)]
    fn wait_on_strip_bar(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, measure: &dyn TextMeasure, drag: BarDrag, t: Touch) -> EventList {
        let Some(down) = drag.still else { return EventList::new() };
        if t.phase == Phase::Up {
            self.drop_bar(rt);
            self.is_pressing_under_bar = true;
            let mut events: EventList = self.touch(page, rt, f, measure, down);
            self.is_pressing_under_bar = false;
            events.extend(self.touch(page, rt, f, measure, t));
            return events;
        }
        if t.phase == Phase::Cancel || (t.at - down.at).length() > STRIP_BAR_SLOP_EPX {
            let drag = BarDrag { still: None, ..drag };
            self.bar_drag = Some(drag);
            self.drag_bar(page, rt, f, drag, &t);
        }
        EventList::new()
    }

    /// The bar follows the mouse that holds it, until the button is up.
    ///
    /// The offset comes from the mouse's place alone, not from its last
    /// step: a List's or a Document's length may change under the drag, and
    /// the grabber stays under the mouse.
    #[cold]
    #[inline(never)]
    fn drag_bar(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, drag: BarDrag, t: &Touch) {
        let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
        if matches!(t.phase, Phase::Up | Phase::Cancel) || is_out_of_sight(page, res, drag.node) {
            self.drop_bar(rt);
            self.tell_kept(rt);
            return;
        }
        let Some(held_at) = drag.held_at else {
            // `tick_page_scroll` goes to where the mouse is.
            self.hover_last = t.at;
            return;
        };
        let is_always: bool = Bars::read(res, page, drag.node, PropKey::Bars) == Some(Bars::Always);
        let Some(bar) = bars_of(page, res, rects, drag.node, rt.scroll_bars.is_thin, is_always)[usize::from(!drag.is_sideways)] else { return };
        let shift: DrawnShift = crate::draw::drawn_shift(page, f, drag.node);
        let at: PointEpx = PointEpx { x: t.at.x - shift.offset_x, y: t.at.y - shift.offset_y };
        let offset: Epx = bar.offset_for(bar.along(at) - held_at);
        let mut to: PointEpx = rt.scroll[drag.node];
        if drag.is_sideways {
            to.x = offset;
        } else {
            to.y = offset;
        }
        if rt.scroll[drag.node] != to {
            rt.scroll[drag.node] = to;
            rt.dirty = true;
        }
        self.hover_last = t.at;
    }

    /// Lets go of the bar the mouse drags, and asks for a look at what the
    /// mouse is over now.
    fn drop_bar(&mut self, rt: &mut Runtime) {
        if self.bar_drag.take().is_some() {
            if let Some(scroll) = &mut self.page_scroll {
                scroll.next_in_sec = None;
            }
            rt.scroll_bars.under_mouse = None;
            rt.is_hover_owed = true;
            rt.dirty = true;
        }
    }

    /// A press on a Splitter holds it, until the pointer lifts.
    ///
    /// Moves no keyboard cursor: a person who makes room for a list goes on
    /// in that list.
    ///
    /// Returns whether a bar was there.
    #[cold]
    #[inline(never)]
    fn take_splitter(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, t: &Touch) -> bool {
        let reach: Epx = if t.tool == Tool::Finger && t.id != MOUSE_ID { crate::draw::TAP_REACH_EPX } else { Epx::ZERO };
        let Some(bar) = crate::draw::hit_reaching(page, f, t.at, false, reach).filter(|node| page.nodes[*node].kind == Kind::Splitter) else { return false };
        // A bar that is switched off takes the press and does nothing with
        // it, as a Button does.
        if self.split_drag.is_some() || rt.disabled(page, bar) {
            return true;
        }
        let Some(panes) = panes_of(page, f, bar) else { return true };
        self.split_drag = Some(SplitDrag::new(rt, panes, t.id, place_in_layout(page, f, bar, t.at)));
        rt.set_state(bar, HELD, true);
        self.tell_kept(rt);
        true
    }

    /// The Splitter follows the pointer that holds it.
    #[cold]
    #[inline(never)]
    fn drag_splitter(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, mut drag: SplitDrag, t: &Touch) -> EventList {
        let mut events: EventList = EventList::new();
        let bar: NodeId = drag.bar();
        // Hidden or switched off under the pointer: as if it were
        // cancelled.
        let phase: Phase = if rt.disabled(page, bar) || is_out_of_sight(page, f.look(), bar) { Phase::Cancel } else { t.phase };
        match drag.step(rt, panes_of(page, f, bar), phase, place_in_layout(page, f, bar, t.at)) {
            SplitStep::Nothing => {}
            SplitStep::Moved(size) => self.push_event(page, rt, &mut events, bar, EventKind::Edit(Value::VNum(size.0)), event_action(page, bar, "edit")),
            SplitStep::Ended(size) => {
                self.split_drag = None;
                rt.set_state(bar, HELD, false);
                rt.is_hover_owed = true;
                rt.dirty = true;
                if t.id == MOUSE_ID {
                    self.hover_last = t.at;
                }
                if let Some(size) = size {
                    self.push_event(page, rt, &mut events, bar, EventKind::Change(Value::VNum(size.0)), event_action(page, bar, "change"));
                }
                return events;
            }
        }
        self.split_drag = Some(drag);
        events
    }

    /// Moves `hovered` to `new`, and tells the box it leaves.
    fn apply_hover(&mut self, page: &Page, rt: &mut Runtime, new: Option<NodeId>, rects: &[RectEpx], t: &Touch, events: &mut EventList) {
        // A row that was given another item started fresh: it is lit again.
        // A Splitter is lit a moment after the mouse comes (`tick`).
        if self.hover == new && new.is_none_or(|node| rt.has(node, HOVERED) || page.nodes[node].kind == Kind::Splitter) {
            return;
        }
        rt.bar_lights_in = None;
        if let Some(old) = self.hover {
            set_chain(page, rt, old, HOVERED, false);
            if let Some(action) = self.hover_action {
                let r: RectEpx = rects.get(old.index()).copied().unwrap_or(RectEpx { x: t.at.x, y: t.at.y, w: Epx(0.0), h: Epx(0.0) });
                self.push_event(page, rt, events, old, EventKind::Hover(HoverPhase::Left, PointerSample::of(t, self.px_per_epx, r, PointEpx::ZERO)), Some(action));
            }
        }
        if let Some(n) = new {
            if page.nodes[n].kind == Kind::Splitter {
                rt.bar_lights_in = Some((n, crate::splitter::HOVER_DELAY_SEC));
                set_chain(page, rt, rt.placed_parent(page, n), HOVERED, true);
            } else {
                set_chain(page, rt, n, HOVERED, true);
            }
        }
        // Every box around the mouse that scrolls shows its bars.
        let resolved: &Resolved = &rt.resolved;
        let mut around: NodeId = new.filter(|_| resolved.seat.len() == page.nodes.len()).unwrap_or(NO_NODE);
        let boxes = std::iter::from_fn(|| {
            while around != NO_NODE {
                let node: NodeId = around;
                around = resolved.placed_parent(page, node);
                if page.nodes[node].kind.is_scroller() && Bars::read(resolved, page, node, PropKey::Bars) != Some(Bars::Never) {
                    return Some(node);
                }
            }
            None
        });
        rt.scroll_bars.mouse_over(boxes);
        self.hover = new;
        self.hover_action = new.filter(|n| !rt.disabled(page, *n)).and_then(|n| event_action(page, n, "hover"));
        rt.dirty = true;
    }

    /// Tab's next stop from `from` as a node: `tab_target`'s, the row it
    /// names made.
    fn tab_stop(&self, page: &Page, rt: &mut Runtime, res: &Resolved, from: Option<NodeId>, back: bool) -> Option<NodeId> {
        self.tab_target(page, rt, res, from, back).and_then(|(row, offset)| rt.row_node(page, row).map(|row| NodeId::from_index(row.index() + offset as usize)))
    }

    /// `target`, Tab's next stop, with each Toolbar one stop: a stop in a
    /// Toolbar the focus is not in becomes the tool used last there (the
    /// first, before any); a stop in the Toolbar the focus is in is passed,
    /// to the first stop after it (before it, for Shift-Tab).
    ///
    /// Needed so Tab walks past a row of ten tools in one press, and comes
    /// back to the tool the person left, as in Windows' and the web's
    /// toolbars; the arrows go from tool to tool.
    fn tab_past_toolbars(&self, page: &Page, rt: &mut Runtime, res: &Resolved, target: Option<NodeId>, back: bool) -> Option<NodeId> {
        let from_bar: Option<NodeId> = self.focus.and_then(|f| toolbar_of(page, res, f));
        let mut target: Option<NodeId> = target;
        if let Some(bar) = from_bar {
            // One step a tool: a Toolbar holds no more stops than nodes.
            for _ in 0..page.nodes.len() {
                match target {
                    Some(at) if toolbar_of(page, res, at) == Some(bar) && Some(at) != self.focus => target = self.tab_stop(page, rt, res, Some(at), back),
                    _ => break,
                }
            }
            // Every stop of the page is in this Toolbar.
            if target.is_some_and(|at| toolbar_of(page, res, at) == Some(bar)) {
                return self.focus;
            }
        }
        let to_bar: Option<NodeId> = target.and_then(|at| toolbar_of(page, res, at));
        match to_bar {
            Some(bar) if Some(bar) != from_bar => {
                let used: Option<NodeId> = self.toolbar_tools.iter().find(|(of, _)| *of == bar).map(|(_, tool)| *tool).filter(|tool| reachable(page, rt, res, *tool) && toolbar_of(page, res, *tool) == Some(bar));
                used.or_else(|| res.tree.subtree(bar).find(|node| reachable(page, rt, res, *node)))
            }
            _ => target,
        }
    }

    /// Tab's next stop: the next box that can take the focus, in the
    /// order of the FILE, wrapping at the end; with nothing focused Tab
    /// enters at the first and Shift-Tab at the last.
    ///
    /// The order is the placed tree's walk: a box before the boxes inside
    /// it, a seated box where its seat is, a repeat's rows where the
    /// repeat is written and in the order they show. Needed because the
    /// node table is no such order: it holds a box's children before
    /// their own children, so in table order an Input written after a
    /// Panel comes before the Slider inside that Panel, and the rows a
    /// repeat makes come after everything.
    ///
    /// Tab steps from the focused box to its next stop; Shift-Tab walks
    /// from the top once and keeps the last stop before the focused box.
    /// Neither makes a list.
    ///
    /// The rows of a List with `row_height=` go by its items, the ones out
    /// of view with them: the rows there are stand in no order.
    ///
    /// Returns the row that holds the stop and which of its nodes the stop
    /// is, counted from the row's first (0: the row itself), as an item
    /// out of view has no node yet. A stop in no such row is its own
    /// "row".
    fn tab_target(&self, page: &Page, rt: &Runtime, res: &Resolved, focus: Option<NodeId>, back: bool) -> Option<(RowAt, u32)> {
        if page.nodes.is_empty() {
            return None;
        }
        let root = NodeId::new(0);
        // The focused box, when the walk shows it (a repeat row that is
        // not shown has no place in the walk, but an item does that a
        // closed row of its Tree folds away).
        let of_row: Option<(NodeId, RowAt, NodeId)> = focus.and_then(|from| rt.window_row_around(page, from));
        let Some(from) = focus.filter(|f| of_row.is_some() || (!res.tree.is_off(*f) && res.tree.is_under(*f, root))) else {
            return if back { last_stop(page, rt, res, root, None) } else { first_stop(page, rt, res, res.tree.subtree(root), None) };
        };
        // In a row of a windowed List: first what is in the row itself,
        // then the items that way, then what lies outside the List's rows.
        if let Some((row, of_item, repeat)) = of_row {
            return if back {
                last_stop(page, rt, res, row, Some(from))
                    .or_else(|| rt.items_before(of_item).rev().find_map(|item| stop_in_item(page, rt, res, item, true)))
                    .or_else(|| last_stop(page, rt, res, root, Some(repeat)))
                    .or_else(|| last_stop(page, rt, res, root, None))
            } else {
                first_stop(page, rt, res, res.tree.subtree_from(row, from).skip(1), None)
                    .or_else(|| rt.items_after(of_item).find_map(|item| stop_in_item(page, rt, res, item, false)))
                    .or_else(|| first_stop(page, rt, res, res.tree.subtree_from(root, repeat), Some(repeat)))
                    .or_else(|| first_stop(page, rt, res, res.tree.subtree(root), None))
            };
        }
        if back {
            last_stop(page, rt, res, root, Some(from)).or_else(|| last_stop(page, rt, res, root, None))
        } else {
            first_stop(page, rt, res, res.tree.subtree_from(root, from).skip(1), None).or_else(|| first_stop(page, rt, res, res.tree.subtree(root), None))
        }
    }

    /// An arrow's next stop: the nearest reachable box whose center lies
    /// past the focused box's center in the arrow's direction, scored by
    /// the distance along the arrow plus DOUBLE the sideways offset — an
    /// aligned neighbor beats a nearer diagonal one, so columns stay
    /// columns.
    fn arrow_target(&self, page: &Page, rt: &Runtime, res: &Resolved, rects: &[RectEpx], dx: f32, dy: f32) -> Option<NodeId> {
        let f = self.focus?;
        let fr = rects[f];
        let (cx, cy) = (fr.x + fr.w / 2.0, fr.y + fr.h / 2.0);
        let mut best: Option<(Epx, NodeId)> = None;
        for n in page.node_ids() {
            // A Splitter keeps the arrows: Tab alone goes to one, or a walk
            // through a page with the arrows would end on it.
            if n == f || page.nodes[n].kind == Kind::Splitter || !reachable(page, rt, res, n) {
                continue;
            }
            let r = rects[n.index()];
            let (ex, ey) = (r.x + r.w / 2.0 - cx, r.y + r.h / 2.0 - cy);
            let ahead = ex * dx + ey * dy;
            if ahead <= Epx(0.5) {
                continue;
            }
            let score = ahead + 2.0 * ((ex * dy).abs() + (ey * dx).abs());
            if best.is_none_or(|(b, _)| score < b) {
                best = Some((score, n));
            }
        }
        best.map(|(_, n)| n)
    }

    /// Selects the focused field's whole text, caret at the end, as Ctrl+A
    /// does. For code, and for All on the edit bar (the shell answers that
    /// tap).
    ///
    /// An Input shows a finger's two handles then only while its edit bar is
    /// up: a finger alone brings that.
    ///
    /// Returns false when no field holds focus.
    pub fn select_all(&mut self, page: &Page, rt: &mut Runtime) -> bool {
        if let Some(f) = self.focus.filter(|f| page.nodes[*f].kind == Kind::Document) {
            rt.ask_select(f, SelectAsk::All);
            return true;
        }
        let Some(f) = self.focus.filter(|f| page.nodes[*f].kind == Kind::Input) else { return false };
        let len = input_text(page, rt, f).chars().count();
        self.anchor = (len > 0).then_some(Anchor { at: 0, has_handles: rt.edit_bar == Some(f) });
        self.caret = len;
        self.publish(rt, f);
        rt.dirty = true;
        true
    }

    /// Selects the letters `letters` of the Input that has the keyboard, the
    /// caret after the last one.
    ///
    /// Needed by a field that opens with a name in it: a file's is typed over,
    /// and its ending stays.
    ///
    /// Returns false when no Input has the keyboard.
    pub fn select_letters(&mut self, page: &Page, rt: &mut Runtime, letters: std::ops::Range<usize>) -> bool {
        let Some(f) = self.focus.filter(|f| page.nodes[*f].kind == Kind::Input) else { return false };
        let len: usize = input_text(page, rt, f).chars().count();
        let (from, to): (usize, usize) = (letters.start.min(len), letters.end.min(len));
        self.anchor = (from < to).then_some(Anchor { at: from, has_handles: false });
        self.caret = to;
        self.publish(rt, f);
        rt.dirty = true;
        true
    }

    /// The mark of the tab that is dragged follows the pointer that holds
    /// it, and the lift drops the tab there.
    ///
    /// Returns the events of the drop: in a Dock `change` on the tab of a
    /// pane that shows now and did not before, in a `Tabs` `reorder`.
    #[cold]
    #[inline(never)]
    fn drag_tab(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, drag: TabDrag, t: &Touch) -> EventList {
        let mut events: EventList = EventList::new();
        let node: NodeId = drag.what.node();
        self.tab_drag = Some(drag);
        if t.phase == Phase::Cancel || rt.disabled(page, node) || is_out_of_sight(page, f.look(), node) {
            self.let_go_of_tab(rt);
            return events;
        }
        let at: PointEpx = place_in_layout(page, f, drag.holder, t.at);
        let landing: Option<Landing> = rt.landing_at(page, f.look(), f.rects(), &drag, at);
        if t.phase != Phase::Up {
            // Where the host's windows follow the pointer, a tab leaves at
            // its strip's edge, as far out as a press may shake.
            let out_of_strip: Option<Epx> = self.can_windows_follow_pointer.then(|| rt.dead_zone(DeadZone::Tap, t.tool));
            // Far enough out of a strip that says `on:drag_out=`: the tab
            // leaves, and the drag is over.
            if let Dragged::Tab(tab) = drag.what
                && page.nodes[drag.holder].kind == Kind::Tabs
                && let Some(action) = event_action(page, tab, "drag_out")
                && crate::tab_drag::is_dragged_out(f.rects()[drag.holder], at, out_of_strip)
            {
                self.let_go_of_tab(rt);
                if let Some(shown) = drag.shown_before.filter(|shown| rt.tab_rows(page, drag.holder).contains(shown)) {
                    self.pick_tab(page, rt, shown, None, &mut events);
                }
                self.push_event(page, rt, &mut events, tab, EventKind::DragOut(t.at), Some(action));
                return events;
            }
            // Far enough out of a Dock that says `can_drag_pane_to_new_window=true`: the
            // pane has a pane window, and the drag is over. The host moves
            // that window with the pointer.
            if page.nodes[drag.holder].kind == Kind::Dock
                && f.look().bool(page, drag.holder, PropKey::CanDragPaneToNewWindow).unwrap_or(false)
                && rt.pane_window_of_dragged_out(page, f.rects(), &drag, at, out_of_strip).is_some()
            {
                self.let_go_of_tab(rt);
                rt.show_again_what_drag_hid(page, &drag);
                return events;
            }
            rt.show_drop_mark(drag.holder, landing);
            self.tell_kept(rt);
            return events;
        }
        self.let_go_of_tab(rt);
        if t.id == MOUSE_ID {
            self.hover_last = t.at;
        }
        match (landing.map(|landing| landing.drop), drag.what) {
            // A press that shook: the tab is where it was.
            (None, Dragged::Tab(tab)) if crate::draw::drawn_contains(page, f, tab, t.at) => self.tap_tab(page, rt, tab, Some((t.id, drag.began_at)), &mut events),
            (None, _) => {}
            (Some(TabDrop::Strip { at, .. }), Dragged::Tab(tab)) if page.nodes[drag.holder].kind == Kind::Tabs => {
                if let Some(place) = rt.place_after_drop(page, tab, at) {
                    self.push_event(page, rt, &mut events, tab, EventKind::Reorder(place), event_action(page, tab, "reorder"));
                }
            }
            (Some(drop), what) => {
                if let Some(tab) = rt.drop_in_dock(page, drag.holder, what, drop) {
                    self.push_event(page, rt, &mut events, tab, EventKind::Change(Value::VPick(page.nodes[tab].choice_place)), event_action(page, tab, "change"));
                }
                rt.show_again_what_drag_hid(page, &drag);
            }
        }
        events
    }

    /// The pointer no longer holds the tab it dragged.
    fn let_go_of_tab(&mut self, rt: &mut Runtime) {
        let Some(drag) = self.tab_drag.take() else { return };
        rt.set_state(drag.what.node(), HELD, false);
        rt.show_drop_mark(drag.holder, None);
        rt.is_hover_owed = true;
        rt.dirty = true;
    }

    /// Puts back what a pointer drags: the tab to its place, the bar of a
    /// `Splitter` to where it stood. The pointer holds nothing after it,
    /// until it presses again.
    ///
    /// Needed for Escape: a host asks here before it takes the key as a
    /// request to go back.
    ///
    /// Returns whether something was dragged.
    pub fn cancel_drag(&mut self, rt: &mut Runtime) -> bool {
        if let Some(drag) = self.split_drag.take() {
            drag.put_back(rt);
            rt.set_state(drag.bar(), HELD, false);
            rt.is_hover_owed = true;
            rt.dirty = true;
            return true;
        }
        let is_dragged: bool = self.tab_drag.is_some();
        self.let_go_of_tab(rt);
        is_dragged
    }

    /// Feeds one touch sample; returns the events it completed.
    pub fn touch(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, measure: &dyn TextMeasure, t: Touch) -> EventList {
        if !rt.scroll_shifts.is_empty() {
            self.follow_scroll_shifts(rt);
        }
        self.follow_runtime(page, rt);
        let rects: &[RectEpx] = f.rects();
        // The frame must be THIS page's layout: every arm below indexes
        // `rects` by node. A host that forgot the rects (a hidden child
        // page, `KeptFrame::clear`) and still routes a finger here — the
        // finger it took the Down of, or a new finger reusing that id —
        // gets the press ended and nothing hit, not an index panic (the
        // Moto g60 abort of v59: Move on a hidden clone intro). Loud in
        // a dev build: the host's routing is the bug.
        if rects.len() != page.nodes.len() {
            debug_assert!(false, "Input::touch on a frame of {} rects for a page of {} nodes — the host routed a finger to a page it forgot the layout of", rects.len(), page.nodes.len());
            return if self.presses.iter().any(|p| p.id == t.id) { self.cancel_press(page, rt) } else { EventList::new() };
        }
        if let Some(drag) = self.bar_drag.filter(|drag| drag.id == t.id) {
            if drag.still.is_some() {
                return self.wait_on_strip_bar(page, rt, f, measure, drag, t);
            }
            self.drag_bar(page, rt, f, drag, &t);
            return EventList::new();
        }
        if let Some(drag) = self.split_drag.filter(|drag| drag.id == t.id) {
            return self.drag_splitter(page, rt, f, drag, &t);
        }
        if let Some(drag) = self.tab_drag.filter(|drag| drag.id == t.id) {
            return self.drag_tab(page, rt, f, drag, &t);
        }
        self.follow_menu_hold(&t);
        if t.phase == Phase::Down {
            if !self.presses.iter().any(|press| press.id == t.id) {
                let mut events: EventList = EventList::new();
                if self.press_for_menu(page, rt, f, &t, &mut events) {
                    return events;
                }
            }
            // A press in the open list of a DropDown is in no Toolbar's list,
            // and may be one of a tool in it.
            if !page.toolbar_mores.is_empty() && !rt.is_menu_open() {
                crate::toolbar::close_lists_beside(page, rt, rects, t.at);
            }
            rt.scroll_bars.is_thin = t.tool == Tool::Finger && t.id != MOUSE_ID;
            if crate::splitter::has_bars(page, f.look()) && t.buttons.has(Buttons::PRIMARY) && !self.presses.iter().any(|p| p.id == t.id) && self.take_splitter(page, rt, f, &t) {
                return EventList::new();
            }
            if t.id == MOUSE_ID && t.buttons.has(Buttons::PRIMARY) && !self.is_pressed() && !self.is_pressing_under_bar && self.take_bar(page, rt, f, &t) {
                return EventList::new();
            }
        }
        // This pointer's press, out of `presses` for the call: the arms
        // of `touch_press` read and write it as the one press at hand,
        // and `is_held` then counts the OTHER pointers only.
        let mut press: Option<Press> = self.presses.take(|p| p.id == t.id);
        // `Down` of a pointer that already presses: another button of the
        // mouse went down. It is a move with another `buttons`.
        let t: Touch = if t.phase == Phase::Down && press.is_some() { Touch { phase: Phase::Move, ..t } } else { t };
        let mut events: EventList = self.touch_press(page, rt, f, measure, t, &mut press);
        if let Some(p) = press {
            self.presses.put(p);
        }
        // A press anywhere in a group of a Dock, on a box that takes none
        // too.
        if t.phase == Phase::Down
            && !rt.docks.is_empty()
            && let Some(node) = crate::draw::hit(page, f, t.at, true)
        {
            self.tell_dock_use(page, rt, node, &mut events);
        }
        self.tell_kept(rt);
        events
    }

    /// Forgets the node the keyboard's cursor is on when the runtime took
    /// the cursor off the page (`Runtime::focus_reset_pending`): the page
    /// starts over, or the cursor's row lost its item. No `change` is
    /// sent for a field that had it: there is nobody to send it to.
    ///
    /// Takes a press off a row whose item is gone the same way
    /// (`Runtime::lost_presses`): the finger still scrolls the List, and
    /// its lift taps nothing.
    fn follow_runtime(&mut self, page: &Page, rt: &mut Runtime) {
        if self.tab_drag.is_some_and(|drag| rt.lost_presses.contains(&drag.what.node())) {
            self.let_go_of_tab(rt);
        }
        for node in rt.lost_presses.drain(..) {
            self.autorepeats.retain(|repeat| repeat.node != node);
            let Some(list) = list_ancestor(page, node) else { continue };
            for press in self.presses.iter_mut().filter(|press| press.node == node) {
                // `caught_fling`: the press activates nothing.
                *press = Press { node: list, kind: page.nodes[list].kind, caught_fling: true, behavior: None, toggle_moved: false, release_owed: false, raw: None, tap: None, ..*press };
            }
        }
        if rt.focus_reset_pending {
            rt.focus_reset_pending = false;
            self.focus = None;
            self.focus_visible = false;
            self.anchor = None;
            self.committed.clear();
        }
    }

    /// Tells the runtime which nodes the keyboard's cursor and the
    /// presses are on (`Runtime::kept_nodes`), and which boxes a gesture
    /// scrolls (`Runtime::moving_scrolls`).
    ///
    /// Needed by a List with `row_height=`: a row out of view is given
    /// another item, and the cursor or the finger would then be on that
    /// one.
    fn tell_kept(&self, rt: &mut Runtime) {
        rt.keyboard_node = self.focus;
        rt.kept_nodes.clear();
        rt.kept_nodes.extend(self.focus);
        rt.kept_nodes.extend(self.presses.iter().map(|press| press.node));
        rt.kept_nodes.extend(self.tab_drag.map(|drag| drag.what.node()));
        // Hover stands still while something presses: so does its row.
        if !self.presses.is_empty() {
            rt.kept_nodes.extend(self.hover);
        }
        rt.moving_scrolls.clear();
        rt.moving_scrolls.extend(self.presses.iter().filter(|press| press.panning).filter_map(|press| press.scroll));
        rt.moving_scrolls.extend(self.flings.iter().map(|fling| fling.scroll));
        if let Some(drag) = &self.bar_drag {
            rt.moving_scrolls.push(drag.node);
        }
        if let Some(scroll) = &self.page_scroll {
            rt.moving_scrolls.push(scroll.node);
        }
    }

    /// One sample of one pointer against its own press (`press`: `None`
    /// when it presses nothing yet, and again when its press ended).
    fn touch_press(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, measure: &dyn TextMeasure, t: Touch, press: &mut Option<Press>) -> EventList {
        let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
        let mut events: EventList = EventList::new();
        match t.phase {
            Phase::Down => {
                // A Document's selection handle, as a field's below: the
                // grab comes first, and the drags after it move that end.
                if t.id != MOUSE_ID
                    && !page.documents.is_empty()
                    && let Some((document, is_end)) = document_handle_at(page, rects, t.at)
                {
                    if self.is_held(document) {
                        return events;
                    }
                    self.drag_handle = Some(is_end);
                    self.selecting = Some(t.id);
                    rt.ask_select(document, SelectAsk::Grab { is_end });
                    *press = Some(Press { node: document, kind: Kind::Document, id: t.id, start: t.at, scroll: None, panning: false, last: t.at, last_px: t.window_px, last_t: t.t, samples: Samples::EMPTY, caught_fling: false, accum: [Epx(0.0); 2], caught_raw: None, value_from: 0.0, behavior: None, registered: 0, toggle_moved: false, release_owed: false, raw: None, started_on_descendant: false, tap: None, began_at: t.t });
                    return events;
                }
                // A selection handle grab comes FIRST: the circles hang
                // BELOW the field, over whatever sits there — the press
                // adjusts that end and never reaches the page (the bar
                // stays up; adjusting is not dismissing).
                let mut grabbed: Option<(NodeId, bool)> = None;
                if let Some(f) = self.focus.filter(|f| page.nodes[*f].kind == Kind::Input) && rt.sel_handles && let Some((lo, hi)) = self.selection() {
                    let at_lo: PointEpx = handle_point(page, rt, res, rects, measure, f, lo);
                    let at_hi: PointEpx = handle_point(page, rt, res, rects, measure, f, hi);
                    let grab = |at: PointEpx| {
                        let r = sel_handle_rect(at.y, at.x, SEL_HANDLE_EPX);
                        RectEpx { x: r.x - SEL_HANDLE_GRAB_EPX, y: r.y - SEL_HANDLE_GRAB_EPX, w: r.w + 2.0 * SEL_HANDLE_GRAB_EPX, h: r.h + 2.0 * SEL_HANDLE_GRAB_EPX }.contains(t.at)
                    };
                    grabbed = match (grab(at_lo), grab(at_hi)) {
                        // Both in reach (a short selection): the nearer end.
                        (true, true) => Some((f, (t.at - at_hi).length() <= (t.at - at_lo).length())),
                        (false, true) => Some((f, true)),
                        (true, false) => Some((f, false)),
                        (false, false) => None,
                    };
                }
                if let Some((f, hi_end)) = grabbed {
                    if self.is_held(f) {
                        return events;
                    }
                    self.drag_handle = Some(hi_end);
                    *press = Some(Press { node: f, kind: Kind::Input, id: t.id, start: t.at, scroll: None, panning: false, last: t.at, last_px: t.window_px, last_t: t.t, samples: Samples::EMPTY, caught_fling: false, accum: [Epx(0.0); 2], caught_raw: None, value_from: 0.0, behavior: None, registered: 0, toggle_moved: false, release_owed: false, raw: None, started_on_descendant: false, tap: None, began_at: t.t });
                    return events;
                }
                // A glide is stopped only by a touch that lands ON the
                // gliding Scroll or its content — chrome drawn over it
                // keeps its own press and the list keeps rolling
                // underneath (D130, GPAR4). A FAST catch is "caught": the
                // child under the finger is not pressed by accident.
                // The edit bar lives on its own page above this one — a
                // press reaching THIS machine is off the bar by
                // construction, and any such press dismisses it (the
                // press then runs its normal course).
                // A finger's place on a `Run` is grown to a finger's size.
                let reach: Epx = if t.tool == Tool::Finger { crate::draw::TAP_REACH_EPX } else { Epx::ZERO };
                let hit_node = crate::draw::hit_reaching(page, f, t.at, false, reach);
                // Two fingers on a box with `on:pointer_multi=`, or on
                // nodes inside it, are both that box's: a pinch on a
                // photo works with a finger on a handle drawn on it. The
                // fingers already down inside go to the box first, then
                // this one as a touch on the box.
                let (hit_node, started_on_descendant): (Option<NodeId>, bool) = match hit_node.and_then(|touched| self.box_with_another_finger(page, rt, res, touched)) {
                    Some(multi_box) => {
                        self.give_fingers_inside_to(page, rt, res, rects, multi_box, t.t, &mut events);
                        (Some(multi_box), hit_node != Some(multi_box))
                    }
                    None => (hit_node, false),
                };
                // One pointer per node: a second finger on a node that is
                // held does nothing, from its landing to its lift. It gets
                // no press, so its moves and its lift find none; and it
                // dismisses no edit bar and stops no glide.
                //
                // A node with `on:pointer_multi=` takes every finger that
                // lands on it: the program's code tells one finger (a
                // stroke) from two (a zoom), so each gets a press of its
                // own.
                let landed_on: Option<NodeId> = hit_node.map(|n| behavior_at(page, n).map_or(n, |i| page.behaviors[i as usize].root));
                if let Some(held) = landed_on.filter(|n| self.is_held(*n)) {
                    match pointer_wire(page, held) {
                        Some((_, true)) => {}
                        wire => {
                            if wire.is_some() {
                                say_once_a_finger_was_dropped(page, held);
                            }
                            return events;
                        }
                    }
                }
                if rt.edit_bar.is_some() {
                    rt.edit_bar = None;
                    rt.dirty = true;
                }
                let mut caught_accum: Option<(NodeId, [Epx; 2])> = None;
                let caught = match hit_node.and_then(|n| self.flings.take(|fl| within(page, res, n, fl.scroll))) {
                    Some(f) => {
                        let range = scroll_range(page, res, rects, f.scroll);
                        let raw = [f.accum[0] - f.accum[0].clamp(Epx(0.0), range[0]), f.accum[1] - f.accum[1].clamp(Epx(0.0), range[1])];
                        // The pull stays under the finger (GPAR5, the
                        // shipped catch): freezing a mid-spring bounce
                        // keeps the softened offset — snapping it to the
                        // edge would jump the content on touch.
                        let mut accum = f.accum;
                        let axes = scroll_axes(page, res, f.scroll);
                        apply_accum(rt, rects, f.scroll, range, axes, &mut accum);
                        caught_accum = Some((f.scroll, accum));
                        (f.v[0].powi(2) + f.v[1].powi(2)).sqrt() >= CATCH_SPEED_EPX_PER_SEC || raw != [Epx::ZERO; 2]
                    }
                    None => false,
                };
                let Some(node) = hit_node else {
                    // A tap on nothing still blurs the field (the
                    // focus-loss commit door).
                    self.blur(page, rt, &mut events);
                    return events;
                };
                let kind = page.nodes[node].kind;
                if rt.disabled(page, node) {
                    return events;
                }
                // GP52/GP53: a press anywhere inside a `behavior`
                // instance is the behavior's — the gesture, focus and
                // `held` all land on the instance root (shipped
                // SliderPhone's whole row was the surface). The behavior
                // hears the press FIRST: `Claim::Pass` lets it go on as
                // an ordinary press on the root; a caught fling's press
                // stops the glide and nothing else.
                let mut behavior = behavior_at(page, node);
                let (node, kind) = match behavior {
                    Some(i) => {
                        let root = page.behaviors[i as usize].root;
                        (root, page.nodes[root].kind)
                    }
                    None => (node, kind),
                };
                // A press without the primary button (a mouse's middle or
                // right one) reaches only a box with `on:pointer=` that
                // says `mouse_buttons=any`: every other node reacts to the
                // primary button alone. Dropped here, the press gets no
                // `Press`, so its moves and its lift reach no code either.
                let raw: Option<Action> = pointer_wire(page, node).map(|(action, _)| action);
                if !t.buttons.has(Buttons::PRIMARY) && !takes_every_button(page, res, node) {
                    // The middle button on a tab asks to close it, as in
                    // every browser.
                    if t.buttons.has(Buttons::MIDDLE) && let Some(tab) = tab_above(page, node).filter(|tab| is_closable(page, *tab)) {
                        self.push_event(page, rt, &mut events, tab, EventKind::Close, event_action(page, tab, "close"));
                    }
                    return events;
                }
                let mut registered: u16 = 0;
                let mut value_from = 0.0;
                let mut began: Option<Cx> = None;
                if let Some(bi) = behavior {
                    let b = live_behavior(page, res, bi);
                    match self.registry.find(page.str(b.name)) {
                        Some(mi) if !caught => {
                            value_from = b_value_of(rt, res, page, &b);
                            let mut cx = Cx::new(page, rects, &b, value_from, rt.dead_zone(DeadZone::Drag, t.tool));
                            let r = rects[b.root];
                            if self.registry.get(mi).began(&mut cx, t.at - r.origin()) == Claim::Take {
                                registered = mi;
                                began = Some(cx);
                            } else {
                                behavior = None;
                            }
                        }
                        Some(_) => behavior = None,
                        None => {
                            debug_assert!(false, "`behavior {}` names a behavior nobody registered — Input::register", page.str(b.name));
                            behavior = None;
                        }
                    }
                }
                // A tap moves focus: onto the tapped box when it's
                // keyboard-reachable (an Input also takes the caret;
                // D129 — only caret controls warrant a tap ring), off
                // to nothing otherwise (GPAR112 — the focus-loss commit
                // door: Enter, blur; once per genuine change).
                //
                // A press in an open Menu or a DropDown's list leaves it where
                // it is: what its item does goes on from there.
                if !menu::is_in_open_menu(page, rt, node) {
                    self.grant(page, rt, res, rects, Some(node).filter(|n| rt.takes_keys(page, *n)), false, &mut events);
                }
                if kind == Kind::Input && self.focus == Some(node) {
                    // The press puts the caret where it LANDED (it used
                    // to jump to the end of the text); a second press
                    // in a row selects the word there.
                    let idx = index_under(page, rt, res, rects, measure, node, t.at);
                    if self.follows_text_press(rt, node, &t) {
                        let (lo, hi) = word_at(input_text(page, rt, node), idx);
                        self.anchor = (lo != hi).then_some(Anchor { at: lo, has_handles: t.id != MOUSE_ID });
                        self.caret = hi;
                    } else {
                        self.caret = idx;
                        self.anchor = None;
                    }
                    self.press_index = idx;
                    self.goal_x = None;
                    self.hold = 0.0;
                    self.publish(rt, node);
                }
                if let Some(action) = raw {
                    self.push_event(page, rt, &mut events, node, EventKind::Pointer(Phase::Down, PointerSample { started_on_descendant, ..PointerSample::of(&t, self.px_per_epx, rects[node], PointEpx::ZERO) }), Some(action));
                    *press = Some(Press { node, kind, id: t.id, start: t.at, scroll: None, panning: false, last: t.at, last_px: t.window_px, last_t: t.t, samples: Samples::EMPTY, caught_fling: caught, accum: [Epx(0.0); 2], caught_raw: None, value_from: 0.0, behavior: None, registered: 0, toggle_moved: false, release_owed: false, raw, started_on_descendant, tap: None, began_at: t.t });
                    return events;
                }
                let scroll = if kind.is_scroller() { Some(node) } else { scroll_ancestor(page, res, node) };
                let pressed = (kind.is_press_surface() || kind == Kind::Slider || behavior.is_some()) && !caught;
                // A hit on a Label or a Document is a press on a link of its
                // text or on a task's words: the press keeps which. A task
                // of a text that hears no `on:task_toggle=` takes none.
                let tap: Option<Tap> = if matches!(kind, Kind::Label | Kind::Document) && !caught { crate::draw::words_tap_at(page, f, node, t.at, reach).filter(|tap| !matches!(tap, Tap::Task(_)) || event_action(page, node, "task_toggle").is_some()) } else { None };
                let link: Option<LinkId> = if let Some(Tap::Link(link)) = tap { Some(link) } else { None };
                // A press on a Document's words: the mouse selects, its
                // drag moving the selection's end; a finger scrolls, and
                // selects a word when held still (`tick_document_press`). On a
                // link's words the mouse selects nothing, but in a block of
                // code that is a link all over: its lines are there to be
                // copied.
                let is_on_code = || page.documents.iter().any(|view| view.node == node && view.is_code_at(t.at - rects[node].origin()));
                let is_selecting: bool = kind == Kind::Document && t.id == MOUSE_ID && (link.is_none() || is_on_code()) && !caught;
                if kind == Kind::Document && !caught {
                    self.press_document(rt, rects, node, &t, is_selecting);
                }
                let scroll: Option<NodeId> = if is_selecting { None } else { scroll };
                if pressed {
                    rt.set_state(node, HELD, true);
                    // `press_tilt=true`: the box leans away under the
                    // finger for as long as it is held.
                    if res.bool(page, node, PropKey::PressTilt).unwrap_or(false) {
                        rt.press_tilt(node, t.at, rects[node]);
                    }
                    if let Some(action) = event_action(page, node, "press") {
                        self.push_event(page, rt, &mut events, node, EventKind::Press, Some(action));
                    }
                    if kind == Kind::Button {
                        self.start_autorepeat(page, res, node, t.id);
                    }
                }
                // The mouse opens a list as its button goes down, so a press,
                // a drag onto a row and a lift pick it in one go. A finger
                // opens it as it lifts: it may be about to scroll.
                let opens_list: bool = pressed && kind == Kind::DropDown && t.id == MOUSE_ID;
                if opens_list && let Some(info) = page.drop_down(node) {
                    rt.open_drop_down(page, info, rects);
                }
                let scroll: Option<NodeId> = if opens_list { None } else { scroll };
                // The mouse picks a tab as its button goes down, as browsers
                // and editors do: what the tab shows is there without the wait
                // for the lift. A finger picks as it lifts: it may be about to
                // scroll the strip.
                if pressed && kind == Kind::Tab && t.id == MOUSE_ID {
                    self.pick_tab(page, rt, node, Some((t.id, t.t)), &mut events);
                }
                if kind == Kind::Toggle {
                    value_from = if rt.writes.iter().any(|(n, w)| *n == node && w.key == PropKey::Value) { value_of(rt, res, page, node) } else if rt.has(node, SELECTED) { 1.0 } else { 0.0 };
                }
                if let (Some(bi), Some(cx)) = (behavior, began) {
                    let b = live_behavior(page, res, bi);
                    // After the gesture's opening edge (the root's `press`,
                    // above): whatever the behavior wrote on the press (a
                    // slider jumps under the finger, a toggle writes
                    // nothing).
                    self.land_behavior_write(page, rt, &mut events, &b, value_from, &cx, true);
                }
                if kind == Kind::Slider && !caught {
                    value_from = value_of(rt, res, page, node);
                    let v = slider_value(page, res, rects, node, t.at.x);
                    // `edit` streams CHANGED values only (the shipped
                    // set_param no-change guard, GPAR6): a press on the
                    // current value says nothing.
                    if v != value_from {
                        rt.set_prop(node, prop::VALUE, v);
                        self.push_event(page, rt, &mut events, node, EventKind::Edit(Value::VNum(v)), event_action(page, node, "edit"));
                    }
                }
                // A caught overscroll hands its RAW accum to the press, so
                // the pan continues from the pull, not from the edge.
                let accum = match (scroll, caught_accum) {
                    (Some(s), Some((cs, a))) if s == cs => a,
                    (Some(s), _) => rt.scroll[s].to_array(),
                    (None, _) => [Epx::ZERO; 2],
                };
                *press = Some(Press { node, kind, id: t.id, start: t.at, scroll, panning: false, last: t.at, last_px: t.window_px, last_t: t.t, samples: Samples::EMPTY, caught_fling: caught, accum, caught_raw: caught_accum, value_from, behavior, registered, toggle_moved: false, release_owed: pressed, raw: None, started_on_descendant: false, tap, began_at: t.t });
            }
            Phase::Move => {
                let Some(mut p) = *press else { return events };
                // Gone and hidden by the node's OWN line here. The boxes
                // around it are asked at the lift, once (`is_out_of_sight`
                // below): asked at every move they cost every drag (a
                // Slider's drag step counted 4 % more instructions).
                //
                // So a press under a Panel that hides goes on until the
                // finger lifts, and that lift is no tap.
                let dead = |n: NodeId| rt.disabled(page, n) || res.gone(page, n) || res.hidden(page, n) || res.tree.is_off(n);
                if p.panning {
                    // The Scroll owns the gesture now: only ITS death ends it;
                    // the child the finger landed on may hide under the pan.
                    if p.scroll.is_some_and(dead) {
                        *press = None;
                        return events;
                    }
                } else if dead(p.node) {
                    // Disabled or hidden under the finger: the gesture ends
                    // here, and a raw owner hears the cancel (it would
                    // otherwise keep its grab until the next touch).
                    if let Some(action) = p.raw {
                        self.push_event(page, rt, &mut events, p.node, EventKind::Pointer(Phase::Cancel, PointerSample::of_press(&t, self.px_per_epx, rects[p.node], &p)), Some(action));
                    }
                    self.restore_press(page, rt, &mut p);
                    self.release(page, rt, &mut events, &mut p);
                    *press = None;
                    return events;
                }
                if let Some(action) = p.raw {
                    self.push_event(page, rt, &mut events, p.node, EventKind::Pointer(Phase::Move, PointerSample::of_press(&t, self.px_per_epx, rects[p.node], &p)), Some(action));
                    p.last = t.at;
                    p.last_px = t.window_px;
                    p.last_t = t.t;
                    *press = Some(p);
                    return events;
                }
                // Before a pan of the strip or of the rows, which the mouse's
                // drag and a finger's that waited would start as well.
                let is_drag = |p: &Press| !p.panning && !p.caught_fling && if t.id == MOUSE_ID { (t.at - p.start).length() > rt.dead_zone(DeadZone::Tap, t.tool) } else { p.scroll.is_some() && t.t - p.began_at >= LONG_PRESS_S as f64 };
                if matches!(p.kind, Kind::ListItem | Kind::TreeItem)
                    && is_drag(&p)
                    && let Some(action) = event_action(page, p.node, "drag_out")
                {
                    self.restore_press(page, rt, &mut p);
                    self.release(page, rt, &mut events, &mut p);
                    *press = None;
                    rt.is_hover_owed = true;
                    self.push_event(page, rt, &mut events, p.node, EventKind::DragOut(t.at), Some(action));
                    return events;
                }
                if matches!(p.kind, Kind::Tab | Kind::Tabs)
                    && is_drag(&p)
                    && let Some((holder, what)) = rt.dragged_at(page, p.node)
                {
                    self.restore_press(page, rt, &mut p);
                    self.release(page, rt, &mut events, &mut p);
                    *press = None;
                    // Looks held for as long as the pointer has it.
                    rt.set_state(p.node, HELD, true);
                    let shown_before: Option<NodeId> = self.tab_pick.filter(|pick| pick.tab == p.node && pick.began_at == p.began_at).and_then(|pick| pick.shown_before);
                    events.extend(self.drag_tab(page, rt, f, TabDrag { id: t.id, began_at: p.began_at, holder, what, shown_before }, &t));
                    return events;
                }
                let dt = (t.t - p.last_t).max(1e-4) as f32;
                let delta: PointEpx = t.at - p.last;
                p.samples.push(dt, delta.to_array());
                if !p.panning && p.scroll.is_some() {
                    let dx: Epx = (t.at.x - p.start.x).abs();
                    let dy: Epx = (t.at.y - p.start.y).abs();
                    if (t.at - p.start).length() > rt.dead_zone(DeadZone::Pan, t.tool) {
                        // Decided once, by the direction the finger committed
                        // to: a Slider keeps a sideways drag (its own axis), a
                        // Toggle keeps a drag it already started, otherwise the
                        // innermost Scroll that scrolls THAT way takes the
                        // gesture and the press is cancelled (a Slider's value
                        // goes back to where the finger found it). Nothing
                        // scrolls that way: the child keeps the finger for good.
                        let vertical = dy > dx;
                        let child_keeps = ((p.kind == Kind::Slider || p.behavior.is_some()) && !vertical) || (p.kind == Kind::Toggle && p.toggle_moved) || (p.kind == Kind::Input && (t.id == MOUSE_ID || self.drag_handle.is_some()));
                        // A Scroll another finger holds or pans is not
                        // taken: this finger stays with its child.
                        let taker = if child_keeps { None } else { scroll_taker(page, res, rects, p.node, vertical).filter(|scroll| !self.is_held(*scroll)) };
                        match taker {
                            Some(scroll) => {
                                p.scroll = Some(scroll);
                                p.panning = true;
                                self.restore_press(page, rt, &mut p);
                                self.release(page, rt, &mut events, &mut p);
                                // B36 (user-seen: repeating press-hold-swipe-lift
                                // on the preset strip, every swipe after the
                                // first opened with the strip snapping part-way
                                // back toward the edge before it followed the
                                // finger). A press that catches a mid-spring
                                // bounce keeps the live overscroll (the addon's
                                // `_arm_pan` rule: catching a bounce must not
                                // snap), so the pan continues from the RAW
                                // unclamped position the catch stored. Seeding
                                // from the shown offset instead softens an
                                // already-softened value — raw -60 shows -28.7,
                                // re-seeded from -28.7 it shows -14.2 — halving
                                // the pull on every repeat. The raw value is
                                // only meaningful for the Scroll it was caught
                                // on; any other taker starts from what it shows.
                                p.accum = match p.caught_raw {
                                    Some((caught, raw)) if caught == scroll => raw,
                                    _ => rt.scroll[scroll].to_array(),
                                };
                            }
                            None => p.scroll = None,
                        }
                    }
                }
                if let (Some(bi), false) = (p.behavior, p.panning) {
                    // One `edit` per changed write, none for a same-value
                    // sample (GPAR6, same as the built-in below).
                    let b = live_behavior(page, res, bi);
                    let shown = b_value_of(rt, res, page, &b);
                    let mut cx = Cx::new(page, rects, &b, shown, rt.dead_zone(DeadZone::Drag, t.tool));
                    let r = rects[b.root];
                    self.registry.get(p.registered).moved(&mut cx, t.at - r.origin());
                    self.land_behavior_write(page, rt, &mut events, &b, shown, &cx, true);
                } else if p.kind == Kind::Slider && !p.panning {
                    let v = slider_value(page, res, rects, p.node, t.at.x);
                    // One `edit` per crossed step, none for a same-value
                    // sample (GPAR6).
                    if v != value_of(rt, res, page, p.node) {
                        rt.set_prop(p.node, prop::VALUE, v);
                        self.push_event(page, rt, &mut events, p.node, EventKind::Edit(Value::VNum(v)), event_action(page, p.node, "edit"));
                    }
                } else if p.kind == Kind::Toggle && !p.panning && (p.toggle_moved || (t.at.x - p.start.x).abs() >= rt.dead_zone(DeadZone::Drag, t.tool)) {
                    // Past the wobble the knob follows the finger; `selected`
                    // flips live as it crosses the middle.
                    p.toggle_moved = true;
                    let f = toggle_fraction(res, rects, p.node, t.at.x);
                    rt.set_prop(p.node, prop::VALUE, f);
                    rt.set_state(p.node, SELECTED, f >= 0.5);
                } else if p.kind == Kind::Input && self.drag_handle.is_some() && !p.panning && self.focus == Some(p.node) {
                    // A handle drag moves ITS end; the selection never
                    // collapses — at least one char stays (lift and tap
                    // to place a caret instead).
                    if let Some((lo, hi)) = self.selection() {
                        let idx = index_under(page, rt, res, rects, measure, p.node, t.at);
                        let hi_end = self.drag_handle == Some(true);
                        let text: &str = input_text(page, rt, p.node);
                        let (fixed, moved) = if hi_end { (lo, idx.max(letter_after(text, lo))) } else { (hi, idx.min(whole_letter(text, hi - 1))) };
                        self.anchor = Some(Anchor { at: fixed, has_handles: true });
                        self.caret = moved;
                        self.publish(rt, p.node);
                        rt.dirty = true;
                    }
                } else if p.kind == Kind::Input && t.id == MOUSE_ID && !p.panning && self.focus == Some(p.node) {
                    // The mouse drag selects: the anchor is where the
                    // press landed, the caret follows the cursor. A
                    // FINGER pans the Scroll instead — its selection
                    // door is the long-press (step 3). A drag-born
                    // selection shows no handles.
                    let from: usize = self.anchor.map_or(self.caret, |anchor| anchor.at);
                    self.caret = index_under(page, rt, res, rects, measure, p.node, t.at);
                    self.anchor = (from != self.caret).then_some(Anchor { at: from, has_handles: false });
                    self.publish(rt, p.node);
                    rt.dirty = true;
                } else if p.kind == Kind::Document && !p.panning && self.selecting == Some(p.id) {
                    // The mouse's drag, a finger's after its long press,
                    // or a handle's: the selection's end follows.
                    rt.ask_select(p.node, SelectAsk::Drag { at: t.at - rects[p.node].origin() });
                } else if p.panning && let Some(scroll) = p.scroll {
                    let axes = scroll_axes(page, res, scroll);
                    let range = scroll_range(page, res, rects, scroll);
                    // An enabled axis with no travel takes no pan
                    // (GP36): a diagonal drag on a vertical list must
                    // not rubber-band sideways.
                    let axes = (axes.0 && range[0] > Epx(0.0), axes.1 && range[1] > Epx(0.0));
                    if axes.0 {
                        p.accum[0] -= delta.x;
                    }
                    if axes.1 {
                        p.accum[1] -= delta.y;
                    }
                    apply_accum(rt, rects, scroll, range, axes, &mut p.accum);
                }
                if p.kind == Kind::DropDown && rt.is_menu_open() {
                    let over: Option<NodeId> = self.over_with_menu(page, rt, hit(page, f, t.at, false));
                    self.light_menu_item(page, rt, over);
                }
                if p.kind.is_press_surface() && p.kind != Kind::Toggle && !p.panning && !p.caught_fling {
                    // Slide-off clears the press, slide-back re-arms it. The
                    // node's OWN rect decides, not the top-most hit — a
                    // plate opening over it mid-press is not a slide-off.
                    // A Toggle is left out: its drag leaves its box on
                    // purpose and its release settles it wherever the
                    // finger is, so it stays held until the finger lifts.
                    // Where the node is drawn, as the press took it
                    // (GPAR50): moved and turned with the boxes it is in.
                    let inside = crate::draw::drawn_contains(page, f, p.node, t.at);
                    rt.set_state(p.node, HELD, inside);
                    // The lean follows the finger, and ends with `held`
                    // where the finger slides off.
                    if inside && res.bool(page, p.node, PropKey::PressTilt).unwrap_or(false) {
                        rt.press_tilt(p.node, t.at, rects[p.node]);
                    }
                }
                p.last = t.at;
                p.last_px = t.window_px;
                p.last_t = t.t;
                *press = Some(p);
            }
            Phase::Up | Phase::Cancel => {
                // A handle drag ends where the finger lifts — the
                // selection (and the bar) stand. A lift that is not the
                // field's own leaves a handle drag alone, for as long as
                // some pointer still presses the field.
                if press.is_some_and(|p| matches!(p.kind, Kind::Input | Kind::Document)) || !self.presses.iter().any(|p| matches!(p.kind, Kind::Input | Kind::Document)) {
                    self.drag_handle = None;
                }
                // The hover capture bracket closes here: a mouse that
                // slipped off mid-press re-checks where it is — back
                // over the box keeps hover, anywhere else clears it.
                // Gated on hover being SET at all: only mouse motion
                // sets it, so a finger's release changes nothing (D75).
                // A finger that lifts while the mouse hovers elsewhere
                // moves no hover either: it is not the pointer that hovers.
                if self.hover.is_some() && press.is_some() && (t.tool != Tool::Finger || t.id == MOUSE_ID) {
                    let under: Option<NodeId> = self.over_with_menu(page, rt, hit(page, f, t.at, false));
                    self.apply_hover(page, rt, under, rects, &t, &mut events);
                    self.mouse_cursor = cursor_over(page, rt, f, under, t.at);
                }
                let Some(mut p) = press.take() else { return events };
                // Before the returns below: a lift ends a press that selects.
                let was_selecting: bool = self.selecting.take_if(|id| *id == p.id).is_some();
                if let Some(action) = p.raw {
                    self.push_event(page, rt, &mut events, p.node, EventKind::Pointer(t.phase, PointerSample::of_press(&t, self.px_per_epx, rects[p.node], &p)), Some(action));
                    return events;
                }
                rt.set_state(p.node, HELD, false);
                if p.panning {
                    // Its press ended, with its `release`, when the Scroll
                    // took it.
                    if let Some(scroll) = p.scroll {
                        let axes = scroll_axes(page, res, scroll);
                        let range = scroll_range(page, res, rects, scroll);
                        // An enabled axis with no travel glides nothing (GP36).
                        let axes = (axes.0 && range[0] > Epx(0.0), axes.1 && range[1] > Epx(0.0));
                        // Velocity from the trailing window; a finger that
                        // rested before lifting gives no glide. Masked to
                        // the enabled axes BEFORE anything else, so a
                        // sideways flick never leaves a component the
                        // integrator would drift on.
                        let finger = if (t.t - p.last_t) as f32 > FLING_STALE { [0.0, 0.0] } else { p.samples.velocity() };
                        let mut v = [-finger[0] * FLING_BOOST * if axes.0 { 1.0 } else { 0.0 }, -finger[1] * FLING_BOOST * if axes.1 { 1.0 } else { 0.0 }];
                        let speed = (v[0].powi(2) + v[1].powi(2)).sqrt();
                        if speed > FLING_MAX_SPEED_EPX_PER_SEC {
                            v = [v[0] / speed * FLING_MAX_SPEED_EPX_PER_SEC, v[1] / speed * FLING_MAX_SPEED_EPX_PER_SEC];
                        }
                        let mut accum = p.accum;
                        let raw = apply_accum(rt, rects, scroll, range, axes, &mut accum);
                        self.flings.take(|fl| fl.scroll == scroll);
                        if speed >= FLING_MIN_SPEED_EPX_PER_SEC || raw != [Epx::ZERO; 2] {
                            self.flings.put(Fling { scroll, v, accum, shown: rt.scroll[scroll] });
                        }
                    }
                    return events;
                }
                if t.phase == Phase::Cancel {
                    self.restore_press(page, rt, &mut p);
                    self.release(page, rt, &mut events, &mut p);
                    return events;
                }
                if p.caught_fling {
                    self.release(page, rt, &mut events, &mut p);
                    return events;
                }
                // Released inside = inside the pressed node's OWN rect (a dialog
                // opening under the finger does not turn the tap into a miss),
                // where it is drawn, as the press took it (GPAR50).
                // No tap on a node that is out of sight, by its own line
                // or by a box around it that hid under the finger.
                let inside = crate::draw::drawn_contains(page, f, p.node, t.at) && !(rt.disabled(page, p.node) || is_out_of_sight(page, res, p.node));
                // `tap_pulse=true`: the press feedback plays on the completed
                // tap (the shipped `button.Pressed += Fx.TapPulse` hook —
                // Godot's `pressed` fires on release, inside), a turnstile
                // swing here (`Runtime::tap_pulse`).
                if inside && p.kind.is_press_surface() && res.bool(page, p.node, PropKey::TapPulse).unwrap_or(false) {
                    rt.tap_pulse(p.node);
                }
                // GP52/GP53: the behavior settles (a toggle's tap flips
                // here), then the commit like the built-in — changed
                // means CHANGED (its root wears a body kind, so the
                // match below can't route it). `held` is off by now, so
                // the settle write GLIDES by the control's feel.
                if let Some(bi) = p.behavior {
                    let b = live_behavior(page, res, bi);
                    let shown = b_value_of(rt, res, page, &b);
                    let mut cx = Cx::new(page, rects, &b, shown, rt.dead_zone(DeadZone::Drag, t.tool));
                    let r = rects[b.root];
                    self.registry.get(p.registered).ended(&mut cx, t.at - r.origin());
                    let v = self.land_behavior_write(page, rt, &mut events, &b, shown, &cx, false);
                    if changed(&b, p.value_from, v) {
                        self.push_event(page, rt, &mut events, b.root, EventKind::Change(change_value(&b, v)), event_action(page, b.root, "change"));
                    }
                }
                match p.kind {
                    Kind::Slider => {
                        // changed means CHANGED: a release on the value the
                        // finger found reports nothing.
                        let v = value_of(rt, res, page, p.node);
                        if v != p.value_from {
                            self.push_event(page, rt, &mut events, p.node, EventKind::Change(Value::VNum(v)), event_action(page, p.node, "change"));
                        }
                    }
                    // Order on every toggling surface: `change` first, then
                    // `activate` (Godot's BaseButton emits toggled before
                    // pressed) — an activate handler reads the new value.
                    Kind::Button | Kind::WindowButton | Kind::Run if inside => {
                        if res.bool(page, p.node, PropKey::ToggleMode).unwrap_or(false) {
                            let on = !rt.has(p.node, SELECTED);
                            rt.set_state(p.node, SELECTED, on);
                            self.push_event(page, rt, &mut events, p.node, EventKind::Change(Value::VBool(on)), event_action(page, p.node, "change"));
                        }
                        self.push_event(page, rt, &mut events, p.node, EventKind::Activate, event_action(page, p.node, "activate"));
                    }
                    Kind::ListItem | Kind::TreeItem if inside => {
                        let how: RowPick = match (t.tool == Tool::Mouse, t.mods.shift, t.mods.ctrl) {
                            (false, ..) => RowPick::Flip,
                            (true, true, is_added) => RowPick::Range { is_added },
                            (true, false, true) => RowPick::FlipOnly,
                            (true, false, false) => RowPick::Alone,
                        };
                        self.press_row(page, rt, p.node, how, &mut events);
                    }
                    Kind::Tab if inside => self.tap_tab(page, rt, p.node, Some((p.id, p.began_at)), &mut events),
                    Kind::MenuItem if inside => self.pick_menu_item(page, rt, p.node, &mut events),
                    Kind::Check if inside => {
                        let on = !rt.has(p.node, SELECTED);
                        rt.set_state(p.node, SELECTED, on);
                        self.push_check_flip(page, rt, &mut events, p.node, on);
                    }
                    // A release ALWAYS settles a Toggle (the shipped
                    // input_ended takes no rect test, GPAR8): slide off in
                    // any direction and lift — a drag lands by side, an
                    // unmoved press flips like a tap.
                    Kind::Toggle => {
                        let was = p.value_from >= 0.5;
                        let f = if p.toggle_moved { value_of(rt, res, page, p.node) } else { p.value_from };
                        // A drag settles to the side the knob is on; a tap goes
                        // to the other end.
                        let on = if p.toggle_moved { f >= 0.5 } else { !was };
                        rt.set_prop(p.node, prop::VALUE, if on { 1.0 } else { 0.0 });
                        rt.set_state(p.node, SELECTED, on);
                        if on != was {
                            self.push_event(page, rt, &mut events, p.node, EventKind::Change(Value::VBool(on)), event_action(page, p.node, "change"));
                        }
                        self.push_event(page, rt, &mut events, p.node, EventKind::Activate, event_action(page, p.node, "activate"));
                    }
                    // A row of the open list of a DropDown: the list closes.
                    Kind::Radio if inside && page.nodes[p.node].is_drop_row => self.pick_menu_item(page, rt, p.node, &mut events),
                    Kind::Radio if inside => self.pick_radio(page, rt, p.node, &mut events),
                    Kind::DropDown => self.let_go_of_drop_down(page, rt, f, &p, t.at, inside, &mut events),
                    // A lift on the link the press took, a finger's reach
                    // around its words, as a `Run`'s.
                    Kind::Label | Kind::Document => {
                        // A finger's tap on a Document drops its selection,
                        // as a mouse's click does (`press_document`): a
                        // finger that stayed put and selected nothing.
                        let is_tap: bool = !was_selecting && (p.last - p.start).length() <= rt.dead_zone(DeadZone::Pan, t.tool);
                        if p.kind == Kind::Document && p.id != MOUSE_ID && is_tap {
                            // In one that is typed in it puts the caret there.
                            if rt.is_editable(page, p.node) {
                                rt.ask_select(p.node, SelectAsk::Press { at: p.start - rects[p.node].origin(), unit: SelectUnit::Letter, is_extending: false, has_handles: false, carets: PressCarets::One });
                            } else if rt.has_document_selection(p.node) {
                                rt.ask_select(p.node, SelectAsk::Drop);
                            }
                        }
                        if let Some(tap) = p.tap && crate::draw::words_tap_at(page, f, p.node, t.at, crate::draw::TAP_REACH_EPX) == Some(tap) && !(rt.disabled(page, p.node) || is_out_of_sight(page, res, p.node)) {
                            // In a block of code that is a link all over the
                            // mouse selects too: one that moved, or that
                            // selected a word with a second click, presses
                            // nothing.
                            let has_selected: bool = was_selecting && (self.clicks > 1 || (t.at - p.start).length() > rt.dead_zone(DeadZone::Pan, t.tool));
                            match tap {
                                Tap::Link(_) if has_selected => {}
                                Tap::Link(link) => self.push_event(page, rt, &mut events, p.node, EventKind::RunActivate(link), event_action(page, p.node, "run_activate")),
                                // A tap on a task's words ticks it, as one
                                // on its Check: a pointer that moved away
                                // and back selected words, and ticks none.
                                Tap::Task(index) if (p.last - p.start).length() <= rt.dead_zone(DeadZone::Pan, t.tool) => {
                                    if let Some(check) = rt.task_check(p.node, index) {
                                        let on: bool = !rt.has(check, SELECTED);
                                        rt.set_state(check, SELECTED, on);
                                        self.push_check_flip(page, rt, &mut events, check, on);
                                    }
                                }
                                Tap::Task(_) | Tap::Run(_) => {}
                            }
                        }
                    }
                    _ => {}
                }
                self.raise_double_click(page, rt, &mut events, &p);
                // The press's last event, after its result: a page that
                // ends a live preview on `release` has the last value.
                self.release(page, rt, &mut events, &mut p);
            }
        }
        events
    }

    /// Raises `double_click` for the tap `p` that just raised its
    /// `activate`, when it is the second in a row on its node and the file
    /// wires the event there.
    ///
    /// Needed in one place for every kind that is tapped: a Button, a row, a
    /// tab. A third tap in a row starts over: it is no second double click.
    ///
    /// Two presses count from landing to landing, as they do in a text.
    /// Rows are compared by their items' keys too: a row handed another item
    /// between two taps is another row to the person.
    fn raise_double_click(&mut self, page: &Page, rt: &mut Runtime, events: &mut EventList, p: &Press) {
        let before: Option<LastTap> = self.last_tap.take();
        let Some(action) = event_action(page, p.node, "double_click") else { return };
        if !events.iter().any(|event| event.node == p.node && event.kind == EventKind::Activate) {
            return;
        }
        let key: Option<ItemKey> = rt.item_key(page, p.node).cloned();
        if before.is_some_and(|tap| tap.node == p.node && tap.key == key && self.is_in_a_row(p.id, tap.began_at, p.began_at)) {
            self.push_event(page, rt, events, p.node, EventKind::DoubleClick, Some(action));
        } else {
            self.last_tap = Some(LastTap { node: p.node, key, began_at: p.began_at });
        }
    }

    /// A Button pressed by `finger` starts repeating, when its file says
    /// so (`on:autorepeat=` with its words; the build refuses one without
    /// the other).
    fn start_autorepeat(&mut self, page: &Page, res: &Resolved, node: NodeId, finger: u64) {
        let Some(action) = event_action(page, node, "autorepeat") else { return };
        let (Some(after_sec), Some(per)) = (res.num(page, node, PropKey::AutorepeatAfterSec), res.prop(page, node, PropKey::AutorepeatPerSec)) else { return };
        let (from_per_sec, to_per_sec): (f32, f32) = match (per, page.list(per)) {
            (Value::VNum(n), _) => (n, n),
            (_, [Value::VNum(from), Value::VNum(to)]) => (*from, *to),
            _ => return,
        };
        let speed_up_sec: f32 = res.num(page, node, PropKey::AutorepeatSpeedUpSec).unwrap_or(0.0);
        self.autorepeats.retain(|a| a.finger != finger);
        self.autorepeats.push(Autorepeat::new(node, finger, action, after_sec, from_per_sec, to_per_sec, speed_up_sec));
    }

    /// The `autorepeat` events counted since the last call, oldest first:
    /// the host hands them to the page's code as it hands a finger's.
    pub fn take_autorepeats(&mut self) -> EventList {
        std::mem::take(&mut self.autorepeat_events)
    }

    /// Counts the repeats of the Buttons held down: one `autorepeat`
    /// event for each that fell due in the `dt` seconds just past (a
    /// frame that came late counts every repeat it missed). A Button
    /// whose press ended (lift, cancel) stops before it counts, and so
    /// does one that turned disabled, gone or hidden under the finger,
    /// by its own line or by a box around it (a toolbar that hides).
    ///
    /// The second check is needed because a still finger sends no
    /// samples: the press itself ends only at the finger's next sample,
    /// and an undo button that turns disabled at the history's start
    /// would repeat on until then.
    ///
    /// Returns true while a Button repeats: the frames must keep coming.
    fn tick_autorepeats(&mut self, page: &Page, res: &Resolved, rt: &mut Runtime, dt: f32) -> bool {
        let presses: &Held<Press> = &self.presses;
        let is_dead = |n: NodeId| rt.disabled(page, n) || is_out_of_sight(page, res, n);
        self.autorepeats.retain(|a| !is_dead(a.node) && presses.iter().any(|p| p.id == a.finger && p.node == a.node && p.release_owed));
        for i in 0..self.autorepeats.len() {
            let mut a: Autorepeat = self.autorepeats[i];
            a.due_in_sec -= dt;
            while a.due_in_sec <= 0.0 {
                rt.carry_out(page, a.node, a.action);
                self.autorepeat_events.push(Event { node: a.node, kind: EventKind::Autorepeat, action: Some(a.action) });
                a.due_in_sec += a.next_wait_sec;
                a.next_wait_sec = (a.next_wait_sec - a.shorter_by_sec).max(a.shortest_wait_sec);
            }
            self.autorepeats[i] = a;
        }
        !self.autorepeats.is_empty()
    }

    /// Moves each drag and glide on a Document by what the Document moved
    /// its offset to keep what it shows still
    /// (`Runtime::lay_out_documents`), and forgets those moves.
    ///
    /// Needed before a finger's move and before a glide's step: a drag's
    /// next move would pull the view back by as much, and a glide would
    /// take the move for code's and stand down.
    #[cold]
    #[inline(never)]
    fn follow_scroll_shifts(&mut self, rt: &mut Runtime) {
        for &(node, by) in &rt.scroll_shifts {
            for press in self.presses.iter_mut().filter(|press| press.scroll == Some(node)) {
                press.accum[1] += by;
            }
            for fling in self.flings.iter_mut().filter(|fling| fling.scroll == node) {
                fling.accum[1] += by;
                fling.shown = rt.scroll[node];
            }
            if let Some(scroll) = self.page_scroll.as_mut().filter(|scroll| scroll.node == node && !scroll.is_sideways) {
                scroll.to += by;
                scroll.shown = rt.scroll[node].y;
            }
        }
        rt.scroll_shifts.clear();
    }

    /// Advances a fling / edge spring by `dt` seconds, and counts the
    /// repeats of the Buttons held down (`tick_autorepeats`); true while
    /// something still moves. A scroll offset code moved since the last
    /// write is adopted: the glide stands down rather than fight it.
    pub fn tick(&mut self, page: &Page, rt: &mut Runtime, f: Frame<'_>, dt: f32) -> bool {
        let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
        self.follow_runtime(page, rt);
        self.tell_kept(rt);
        if std::mem::take(&mut rt.is_hover_owed) || (self.is_hover_late && !self.is_pressed()) {
            self.look_under_mouse(page, rt, f);
        }
        if rt.scroll_bars.tick(dt, |node| node.index() < rects.len() && scroll_range(page, res, rects, node) != [Epx::ZERO; 2]) {
            rt.dirty = true;
        }
        if let Some((bar, left)) = rt.bar_lights_in {
            rt.bar_lights_in = (left > dt).then_some((bar, left - dt));
            if left <= dt {
                rt.set_state(bar, HOVERED, true);
            }
        }
        let is_repeating: bool = !self.autorepeats.is_empty() && self.tick_autorepeats(page, res, rt, dt);
        if self.menu_hold.is_some() {
            self.tick_menu_hold(page, rt, f, dt);
        }
        // The long-press door — a FINGER only (the mouse has drag-select
        // and Ctrl): a field press held still for LONG_PRESS_S selects
        // the word it landed on and raises the edit bar.
        // One pointer per node, so at most one press is on the field.
        // One look through the presses for both: a field's and a
        // Document's (`tick_document_press`).
        let on_field: Option<Press> = self.presses.iter().find(|p| (p.kind == Kind::Input && self.focus == Some(p.node)) || p.kind == Kind::Document).copied();
        let mut is_moving: bool = false;
        if let Some(p) = on_field
            && p.kind == Kind::Document
        {
            is_moving = self.tick_document_press(page, rt, res, rects, p, dt);
        } else if let Some(p) = on_field && p.id != MOUSE_ID && !p.panning && (p.last - p.start).length() <= rt.dead_zone(DeadZone::Pan, Tool::Finger) {
            let before = self.hold;
            self.hold += dt;
            if before < LONG_PRESS_S && self.hold >= LONG_PRESS_S {
                let (lo, hi) = word_at(input_text(page, rt, p.node), self.press_index);
                self.anchor = (lo != hi).then_some(Anchor { at: lo, has_handles: true });
                self.caret = hi;
                self.publish(rt, p.node);
                rt.edit_bar = Some(p.node);
                rt.dirty = true;
            }
        }
        // Code-set offsets (`Runtime::set_scroll`) clamp to the content
        // range here, once the node is idle: a pan or glide on it owns
        // the offset until it settles, and stores an out-of-range value
        // on purpose during the rubber band. Layout never clamps (B31).
        if !rt.scroll_clamp_pending.is_empty() {
            let mut i = 0;
            while i < rt.scroll_clamp_pending.len() {
                let node = rt.scroll_clamp_pending[i];
                let is_panned: bool = self.presses.iter().any(|p| p.panning && p.scroll == Some(node));
                let is_gliding: bool = self.flings.iter().any(|fl| fl.scroll == node);
                // Its rows changed after `rects`: the frame that lays them
                // out brings the offset into the new range.
                if rt.rows_changed.contains(&node) && !is_panned && !is_gliding {
                    rt.scroll_clamp_pending.swap_remove(i);
                    continue;
                }
                if is_panned || is_gliding {
                    i += 1;
                    continue;
                }
                rt.scroll_clamp_pending.swap_remove(i);
                if node.index() >= rects.len() {
                    continue;
                }
                let range = scroll_range_now(page, rt, res, rects, node);
                let clamped: PointEpx = PointEpx { x: rt.scroll[node].x.clamp(Epx::ZERO, range[0]), y: rt.scroll[node].y.clamp(Epx::ZERO, range[1]) };
                if rt.scroll[node] != clamped {
                    rt.scroll[node] = clamped;
                    rt.dirty = true;
                }
            }
        }
        if self.flings.first.is_some() || !self.flings.more.is_empty() {
            is_moving |= self.tick_flings(page, rt, res, rects, dt);
        }
        if self.page_scroll.is_some() {
            is_moving |= self.tick_page_scroll(page, rt, f, dt);
        }
        // A menu comes after a wait, with nothing moving.
        is_moving || is_repeating || self.menu_hold.is_some()
    }

    /// Advances each glide by `dt` seconds, after the moves a Document's
    /// lay-out made to its offset (`follow_scroll_shifts`).
    ///
    /// Returns whether one still moves.
    fn tick_flings(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], dt: f32) -> bool {
        // Asked here, not at every tick: a still frame has no glide.
        if !rt.scroll_shifts.is_empty() {
            self.follow_scroll_shifts(rt);
        }
        // Each glide by itself. `first` is stepped in place and the list
        // by index: nothing is allocated for a glide that goes on.
        let mut is_moving: bool = false;
        if let Some(mut fling) = self.flings.first.take() {
            let (is_alive, has_moved) = Self::step_fling(page, rt, res, rects, &mut fling, dt);
            is_moving |= is_alive || has_moved;
            if is_alive {
                self.flings.first = Some(fling);
            }
        }
        let mut i: usize = 0;
        while i < self.flings.more.len() {
            let mut fling: Fling = self.flings.more[i];
            let (is_alive, has_moved) = Self::step_fling(page, rt, res, rects, &mut fling, dt);
            is_moving |= is_alive || has_moved;
            if is_alive {
                self.flings.more[i] = fling;
                i += 1;
            } else {
                self.flings.more.swap_remove(i);
            }
        }
        is_moving
    }

    /// A press on the Document `node`: the mouse's (`is_selecting`) asks
    /// for a letter's place, a word or a block by how many presses came
    /// in a row, and a shift click moves the selection's end; a finger's
    /// starts the count to a long press (`tick_document_press`). In one that
    /// is typed in, Alt adds a caret, and a box of them when it is dragged to
    /// another row; Ctrl and Alt add running text over many rows; Shift and Alt
    /// make a box from the caret there is.
    fn press_document(&mut self, rt: &mut Runtime, rects: &[RectEpx], node: NodeId, t: &Touch, is_selecting: bool) {
        self.hold = 0.0;
        // A press this pointer started before and lost (a cancel that
        // took no lift) selects no more.
        if self.selecting == Some(t.id) {
            self.selecting = None;
        }
        if !is_selecting {
            return;
        }
        self.selecting = Some(t.id);
        self.clicks = if self.follows_text_press(rt, node, t) { self.clicks.saturating_add(1) } else { 1 };
        let unit: SelectUnit = match self.clicks {
            1 => SelectUnit::Letter,
            2 => SelectUnit::Word,
            _ => SelectUnit::Block,
        };
        let carets: PressCarets = match t.mods {
            Mods { alt: false, .. } => PressCarets::One,
            Mods { shift: true, .. } => PressCarets::Box,
            Mods { ctrl: true, .. } => PressCarets::Another,
            _ => PressCarets::AnotherOrBox,
        };
        rt.ask_select(node, SelectAsk::Press { at: t.at - rects[node].origin(), unit, is_extending: t.mods.shift && self.clicks == 1, has_handles: false, carets });
    }

    /// A press on a Document as time goes by: a finger held still for
    /// `LONG_PRESS_S` selects the word under it, with two handles, and
    /// raises the edit bar; a drag that selects, past an edge of the
    /// Document's text, scrolls it, and the selection's end follows.
    ///
    /// Returns whether it scrolled: the host keeps the frames coming.
    #[cold]
    #[inline(never)]
    fn tick_document_press(&mut self, page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], p: Press, dt: f32) -> bool {
        let node: NodeId = p.node;
        if self.selecting != Some(p.id) {
            // A finger that has not selected yet: held still, it selects
            // a word.
            if p.id == MOUSE_ID || p.panning || (p.last - p.start).length() > rt.dead_zone(DeadZone::Pan, Tool::Finger) {
                return false;
            }
            let before: f32 = self.hold;
            self.hold += dt;
            if before < LONG_PRESS_S && self.hold >= LONG_PRESS_S {
                rt.ask_select(node, SelectAsk::Press { at: p.start - rects[node].origin(), unit: SelectUnit::Word, is_extending: false, has_handles: true, carets: PressCarets::One });
                rt.edit_bar = Some(node);
                // The finger now selects: its drag moves the selection's
                // end, and its lift opens no link.
                if let Some(held) = self.presses.iter_mut().find(|held| held.id == p.id) {
                    held.scroll = None;
                    held.tap = None;
                }
                self.selecting = Some(p.id);
            }
            return false;
        }
        let rect: RectEpx = rects[node];
        let past = |at: Epx, from: Epx, to: Epx| if at < from { at - from } else { (at - to).max(Epx::ZERO) };
        // Sideways past the text's own edges, not the Document's: a mouse
        // cannot go past a Document at the side of the screen.
        let across: Epx = page.documents.iter().find(|view| view.node == node).map_or(Epx::ZERO, |view| {
            let left: Epx = rect.x + view.text_origin.x;
            past(p.last.x, left, left + view.view_width())
        });
        let step = |past: Epx| Epx((past.0 * EDGE_SCROLL_PER_SEC).clamp(-EDGE_SCROLL_MAX_EPX_PER_SEC, EDGE_SCROLL_MAX_EPX_PER_SEC) * dt);
        let range: [Epx; 2] = scroll_range(page, res, rects, node);
        let was: PointEpx = rt.scroll[node];
        let now: PointEpx = PointEpx { x: (was.x + step(across)).clamp(Epx::ZERO, range[0]), y: (was.y + step(past(p.last.y, rect.y, rect.bottom()))).clamp(Epx::ZERO, range[1]) };
        if now == was {
            return false;
        }
        rt.scroll[node] = now;
        rt.dirty = true;
        rt.ask_select(node, SelectAsk::Drag { at: p.last - rect.origin() });
        true
    }

    /// Advances one glide by `dt` seconds.
    ///
    /// Returns (glide goes on, scroll moved this step). A glide whose
    /// Scroll code moved since the last step stands down: (false, false).
    fn step_fling(page: &Page, rt: &mut Runtime, res: &Resolved, rects: &[RectEpx], f: &mut Fling, dt: f32) -> (bool, bool) {
        if rt.scroll[f.scroll] != f.shown {
            return (false, false);
        }
        let axes = scroll_axes(page, res, f.scroll);
        let range = scroll_range(page, res, rects, f.scroll);
        let before = rt.scroll[f.scroll];
        // The spring and the friction integrate in steps no longer than
        // GLIDE_MAX_STEP. The addon steps once per Godot frame, which is
        // steady; here a stalled host frame (B36 trace on the S24: 140 ms
        // right after a lift) fed the whole gap into one explicit step —
        // damping × dt above 1 flips the velocity's sign and stiffness ×
        // dt² above 1 overshoots, so a 37 epx pull-back slung the strip
        // to its far end (the user saw the strip go the WRONG way). Same
        // numbers as the addon at a normal frame rate, stable at any.
        let steps: u32 = (dt / GLIDE_MAX_STEP).ceil().max(1.0) as u32;
        let h: f32 = dt / steps as f32;
        for _ in 0..steps {
            for i in 0..2 {
                let on = if i == 0 { axes.0 } else { axes.1 };
                if !on {
                    f.v[i] = 0.0;
                    continue;
                }
                let raw = f.accum[i] - f.accum[i].clamp(Epx(0.0), range[i]);
                if raw != Epx(0.0) {
                    // Beyond an edge: a damped spring pulls the excess back.
                    // The spring's pull is a speed change: the length
                    // enters it as a plain number.
                    f.v[i] += (-SPRING_STIFFNESS * raw.0 - SPRING_DAMPING * f.v[i]) * h;
                } else {
                    f.v[i] *= (-FLING_FRICTION * h).exp();
                }
                // Speed (epx a second) times a time is a length.
                f.accum[i] += Epx(f.v[i] * h);
            }
        }
        let raw = apply_accum(rt, rects, f.scroll, range, axes, &mut f.accum);
        let moved = rt.scroll[f.scroll] != before;
        let speed = (f.v[0].powi(2) + f.v[1].powi(2)).sqrt();
        if speed < FLING_MIN_SPEED_EPX_PER_SEC && PointEpx::from_array(raw).length() < Epx(0.75) {
            // Landed: exactly on the clamped position, nothing left to do.
            let mut accum = [f.accum[0].clamp(Epx(0.0), range[0]), f.accum[1].clamp(Epx(0.0), range[1])];
            apply_accum(rt, rects, f.scroll, range, axes, &mut accum);
            return (false, moved);
        }
        f.shown = rt.scroll[f.scroll];
        (true, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::KeptFrame;
    use crate::compile::compile;
    use crate::layout::FixedAdvance;
    use crate::runtime::{DISABLED, resolve};

    /// `EventList` keeps events in the order pushed, for any count, read
    /// as a slice, by reference and by value; a dropped list hands its
    /// memory to the next list of the thread that gets an event.
    ///
    /// Needed because every input call returns one: an event out of
    /// order or lost is a tap that does the wrong thing or nothing.
    #[test]
    fn an_event_list_keeps_order_and_hands_its_memory_on() {
        let event = |n: u32| Event { node: NodeId::new(n), kind: EventKind::Activate, action: None };
        let mut list: EventList = EventList::new();
        assert!(list.is_empty());
        assert_eq!(list, EventList::new());
        for n in 0..5 {
            list.push(event(n));
        }
        let numbers = |events: &[Event]| -> Vec<usize> { events.iter().map(|e| e.node.index()).collect() };
        assert_eq!(numbers(&list), vec![0, 1, 2, 3, 4]);
        assert_eq!((list.len(), list[4].node.index()), (5, 4));
        assert_eq!((&list).into_iter().map(|e| e.node.index()).collect::<Vec<usize>>(), vec![0, 1, 2, 3, 4], "by reference");
        assert_eq!(list.clone().into_iter().map(|e| e.node.index()).collect::<Vec<usize>>(), vec![0, 1, 2, 3, 4], "by value");
        let mut more: EventList = EventList::new();
        more.extend(list.clone());
        more.push(event(5));
        assert_eq!(numbers(&more), vec![0, 1, 2, 3, 4, 5]);
        assert_ne!(more, list);
        drop(more);

        let memory: *const Event = list.as_slice().as_ptr();
        drop(list);
        let mut next: EventList = EventList::new();
        next.push(event(9));
        assert_eq!(next.as_slice().as_ptr(), memory, "the next list takes the dropped list's memory");
        assert_eq!(numbers(&next), vec![9], "and none of its events");
    }

    struct Fx {
        page: Page,
        rt: Runtime,
        input: Input,
    }

    impl Fx {
        fn new(src: &str) -> Fx {
            let c = compile(src, &|_| None);
            assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
            let rt = Runtime::new(&c.page);
            Fx { page: c.page, rt, input: Input::new() }
        }
        fn lay(&self) -> KeptFrame {
            KeptFrame::fresh(&self.page, resolve(&self.page, &self.rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance)
        }
        fn touch(&mut self, phase: Phase, x: Epx, y: Epx, t: f64) -> EventList {
            self.touch_id(phase, x, y, t, 1)
        }
        fn touch_id(&mut self, phase: Phase, x: Epx, y: Epx, t: f64, id: u64) -> EventList {
            let f = self.lay();
            self.input.touch(&self.page, &mut self.rt, f.frame(), &FixedAdvance, Touch { phase, at: PointEpx { x, y }, t, id, ..Touch::PLAIN })
        }
        fn tick(&mut self, dt: f32) -> bool {
            let f = self.lay();
            self.input.tick(&self.page, &mut self.rt, f.frame(), dt)
        }
    }

    /// `press_tilt=true`: while a box is pressed it leans about its
    /// middle so the place under the finger goes away from the person,
    /// it follows the finger, and it lies flat again 0.18 s after the
    /// press ends, with no transform left.
    ///
    /// Red when a press leans nothing, or when the lean stays after the
    /// finger lifts.
    #[test]
    fn press_tilt_leans_under_the_finger_and_lies_back() {
        let mut fx = Fx::new("View v { Button b press_tilt=true, width=150, height=150 }");
        let b = fx.page.find("b").unwrap();
        let f = fx.lay();
        let rects = f.rects();
        fx.rt.glide(rects.to_vec());
        let r = rects[b];
        // Near the middle of its right edge: 0.4 of the way from the
        // middle, so 8 of the 10 degrees a box this small leans.
        fx.touch(Phase::Down, r.x + r.w * 0.9, r.y + r.h / 2.0, 0.0);
        let (about_x, about_y, scale) = fx.rt.press_tilt_of(b);
        assert!(about_x.abs() < 1e-4 && (about_y - 8.0).abs() < 1e-3 && (scale - 0.979).abs() < 1e-4, "the right side goes away: {about_x} {about_y} {scale}");
        assert!(!fx.rt.animating(), "a lean that is held moves nothing");
        let f = fx.lay();
        let m = f.look().motion[b];
        assert!((m.rotate_y - 8.0).abs() < 1e-3 && (m.scale[0] - 0.979).abs() < 1e-4 && m.scale[0] == m.scale[1], "{m:?}");
        // The draw walk leans it about its middle, by a camera 500 away.
        let draws = crate::draw::draw(&fx.page, f.frame());
        let push = draws.iter().find_map(|d| if let crate::draw::Draw::TurnPush { rotate_x, rotate_y, hinge_x, hinge_y, eye_x, eye_y, focal, .. } = d { Some((*rotate_x, *rotate_y, *hinge_x, *hinge_y, *eye_x, *eye_y, *focal)) } else { None }).expect("a turn");
        let middle = r.center();
        assert!((push.1 - 8.0).abs() < 1e-3 && (push.2 - middle.x).abs() < Epx(1e-3) && (push.3 - middle.y).abs() < Epx(1e-3) && push.4 == push.2 && push.5 == push.3 && push.6 == Epx(500.0), "{push:?}");
        // The finger moves to the top left: the lean follows it.
        fx.touch(Phase::Move, r.x + r.w * 0.1, r.y + r.h * 0.1, 0.05);
        let (about_x, about_y, _) = fx.rt.press_tilt_of(b);
        assert!((about_x - 8.0).abs() < 1e-3 && (about_y + 8.0).abs() < 1e-3, "the top and the left go away: {about_x} {about_y}");
        // Let go: flat again within 0.18 s, and no transform left.
        fx.touch(Phase::Up, r.x + r.w * 0.1, r.y + r.h * 0.1, 0.1);
        assert!(fx.rt.animating(), "it lies back");
        fx.rt.tick(&mut fx.page, 0.05);
        let (about_x, _, _) = fx.rt.press_tilt_of(b);
        assert!(about_x > 0.0 && about_x < 2.0, "most of the way back after 0.05 s: {about_x}");
        fx.rt.tick(&mut fx.page, crate::runtime::PRESS_TILT_BACK_SEC);
        assert_eq!(fx.rt.press_tilt_of(b), (0.0, 0.0, 1.0));
        assert!(!fx.rt.animating());
        let res = resolve(&fx.page, &fx.rt);
        assert_eq!(res.motion[b], crate::anim::Motion::IDENTITY, "no standing transform once it is flat");
    }

    /// `tap_pulse=true`: a completed tap swings the box like a turnstile
    /// door about its LEFT edge — the angle rides the `swing` motion
    /// channel, which the draw walk turns into the 3D push — then it
    /// settles flat and the transform is gone (the D10 disarm law).
    #[test]
    fn tap_pulse_swings_about_the_left_edge_then_disarms() {
        let mut fx = Fx::new("View v { Button b tap_pulse=true, width=200, height=50 }");
        let b = fx.page.find("b").unwrap();
        let f = fx.lay();
        let (_, rects) = (f.look(), f.rects());
        fx.rt.glide(rects.to_vec());
        let r = rects[b];
        let (x, y) = (r.x + r.w / 2.0, r.y + r.h / 2.0);
        fx.touch(Phase::Down, x, y, 0.0);
        assert_eq!(fx.rt.tap_pulse_angle(b), 0.0, "a press alone swings nothing (shipped: the pulse rode `pressed`, the completed tap)");
        fx.touch(Phase::Up, x, y, 0.1);
        assert!(fx.rt.animating(), "the swing is live");
        fx.rt.tick(&mut fx.page, crate::runtime::TAP_PULSE_OUT_SEC);
        let angle = fx.rt.tap_pulse_angle(b);
        assert!((angle - crate::runtime::TAP_PULSE_ANGLE_DEG).abs() < 0.01, "fully out at the end of the out phase: {angle}");
        let f = fx.lay();
        let m = f.look().motion[b];
        assert!((m.rotate_y - angle).abs() < 1e-4, "the angle is the turn about the vertical line: {m:?}");
        assert_eq!((m.scale, m.translate), ([1.0, 1.0], PointEpx::new(0.0, 0.0)), "a turnstile is a swing, not a squash");
        // The draw walk hinges the door on the left edge.
        let draws = crate::draw::draw(&fx.page, f.frame());
        let push = draws.iter().find_map(|d| if let crate::draw::Draw::TurnPush { rotate_y: a, hinge_x, eye_x, eye_y, focal, .. } = d { Some((*a, *hinge_x, *eye_x, *eye_y, *focal)) } else { None }).expect("a TurnPush");
        assert!((push.0 - angle).abs() < 1e-4 && push.1 == r.x && push.2 == r.x + r.w / 2.0 && push.3 == r.y + r.h / 2.0, "{push:?}");
        assert!((push.4 - crate::draw::swing_focal(r.h)).abs() < Epx(1e-4), "the WP7 camera: {} vs {}", push.4, crate::draw::swing_focal(r.h));
        fx.rt.tick(&mut fx.page, crate::runtime::TAP_PULSE_BACK_SEC + 0.01);
        assert_eq!(fx.rt.tap_pulse_angle(b), 0.0, "disarmed");
        assert!(!fx.rt.animating());
        let res = resolve(&fx.page, &fx.rt);
        assert_eq!(res.motion[b], crate::anim::Motion::IDENTITY, "no standing transform after the swing");
        // A second tap mid-swing restarts the node's swing (one live play per target).
        fx.touch(Phase::Down, x, y, 1.0);
        fx.touch(Phase::Up, x, y, 1.1);
        fx.rt.tick(&mut fx.page, 0.03);
        let mid = fx.rt.tap_pulse_angle(b);
        fx.touch(Phase::Down, x, y, 2.0);
        fx.touch(Phase::Up, x, y, 2.1);
        assert!(fx.rt.tap_pulse_angle(b) < mid, "restarted from flat");
        // A button without the word swings nothing.
        let mut plain = Fx::new("View v { Button b width=200, height=50 }");
        let b2 = plain.page.find("b").unwrap();
        let f = plain.lay();
        let (_, rects) = (f.look(), f.rects());
        let r = rects[b2];
        plain.touch(Phase::Down, r.x + Epx(1.0), r.y + Epx(1.0), 0.0);
        plain.touch(Phase::Up, r.x + Epx(1.0), r.y + Epx(1.0), 0.1);
        assert!(!plain.rt.animating());
    }

    /// The arena pushes a parent's children together before their own
    /// children, so a control root's `id+1..subtree_end` range holds its
    /// later siblings' subtrees too. Membership is by ancestry: a press on
    /// the raw surface BESIDE a behavior slider is the surface's, and a
    /// swinging button leaves its neighbour's hit rect alone.
    #[test]
    fn a_control_root_does_not_own_its_later_siblings() {
        let src = "widget S $value=0, $min=0, $max=10 {\n behavior slider by $value in $min..$max\n Layers width=fill, height=20 { slot track width=fill, height=fill { Rectangle width=fill, height=fill } }\n}\nView v {\n Column {\n  S a width=fill\n  Layers b interactive=true, width=fill, height=40, on:pointer=raw\n  Button c tap_pulse=true, width=fill, height=30\n  Button d width=fill, height=30\n }\n}\n";
        let mut fx = Fx::new(src);
        let (a, b, c, d) = (fx.page.find("a").unwrap(), fx.page.find("b").unwrap(), fx.page.find("c").unwrap(), fx.page.find("d").unwrap());
        assert!(fx.page.descendants(a).any(|n| n > b), "the precondition: a's body sits past b in the arena (children-first)");
        assert!(!fx.page.is_under(b, a) && fx.page.is_under(a, a)); // declared on purpose: the arena precondition, no seats here
        let f = fx.lay();
        let (_, rects) = (f.look(), f.rects());
        let rb = rects[b];
        let ev = fx.touch(Phase::Down, rb.x + Epx(5.0), rb.y + Epx(5.0), 0.0);
        assert!(ev.iter().all(|e| e.node == b && matches!(e.kind, EventKind::Pointer(..))), "the raw surface's own pointer, not the slider's drag: {ev:?}");
        fx.touch(Phase::Up, rb.x + Epx(5.0), rb.y + Epx(5.0), 0.1);
        // A swing on c: d's drawn rect stands where the layout put it.
        fx.rt.glide(rects.to_vec());
        let rc = rects[c];
        fx.touch(Phase::Down, rc.x + Epx(5.0), rc.y + Epx(5.0), 1.0);
        fx.touch(Phase::Up, rc.x + Epx(5.0), rc.y + Epx(5.0), 1.1);
        fx.rt.tick(&mut fx.page, 0.04);
        let res = resolve(&fx.page, &fx.rt);
        assert!(res.motion[c].rotate_y > 0.0, "c swings");
        let drawn = crate::draw::moved_rects(&fx.page, &res, rects).expect("something moves");
        assert_eq!(drawn[d], rects[d], "d is not under c");
        assert_ne!(drawn[c], rects[c]);
        assert_eq!((drawn[c].x, drawn[c].h), (rects[c].x, rects[c].h), "the hinge edge and the near height stand; the far edge came in");
        assert!(drawn[c].w < rects[c].w);
    }

    #[test]
    fn tap_slide_off_and_slide_back() {
        let mut fx = Fx::new("View v { Button b width=100, height=40, halign=left, valign=top, on:activate=go_home }");
        let b = fx.page.find("b").unwrap();
        assert!(fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0).is_empty());
        assert!(fx.rt.has(b, HELD));
        fx.touch(Phase::Move, Epx(200.0), Epx(200.0), 0.1);
        assert!(!fx.rt.has(b, HELD), "slide-off clears");
        fx.touch(Phase::Move, Epx(20.0), Epx(20.0), 0.2);
        assert!(fx.rt.has(b, HELD), "slide-back re-arms");
        let ev = fx.touch(Phase::Up, Epx(20.0), Epx(20.0), 0.3);
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].kind, EventKind::Activate);
        assert!(matches!(ev[0].action, Some(Action::Named(id)) if fx.page.str(id) == "go_home"));
        assert!(!fx.rt.has(b, HELD));
        // A release outside fires nothing.
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 1.0);
        assert!(fx.touch(Phase::Up, Epx(300.0), Epx(300.0), 1.1).is_empty());
    }

    /// D103: everything passive is transparent, always — a wired handler
    /// alone (`on:show=`) never claims input, so a full-screen Panel with
    /// one wired handler must not eat the tap meant for the Button under it.
    #[test]
    fn passive_node_with_handler_stays_transparent() {
        let mut fx = Fx::new("anim fade { cover.opacity to=1, duration=0.1 }\nView v { Layers z { Button b width=100, height=40, halign=left, valign=top, on:activate=go_home; Panel cover width=fill, height=fill, on:show=play(fade) } }");
        let b = fx.page.find("b").unwrap();
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
        assert!(fx.rt.has(b, HELD), "the tap lands on the Button, not the covering Panel");
        let ev = fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 0.1);
        assert!(ev.iter().any(|e| e.kind == EventKind::Activate));
    }

    /// `press` fires at the down; its `release` exactly once when the
    /// gesture ends, HOWEVER it ends — a hold-to-repeat host must always
    /// see its stop.
    #[test]
    fn press_release_pair_however_the_gesture_ends() {
        let src = "View v { Button b width=100, height=40, halign=left, valign=top, on:press=start_repeat, on:release=stop_repeat, on:activate=go_home }";
        // Lift inside: the release comes after the tap's activate, as the
        // press's last event.
        let mut fx = Fx::new(src);
        let ev = fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
        assert_eq!(ev.len(), 1);
        assert_eq!(ev[0].kind, EventKind::Press);
        let ev = fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 0.1);
        assert_eq!(ev.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![EventKind::Activate, EventKind::Release]);
        // A lift after a slide-off: no activate, the release still fires.
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 1.0);
        fx.touch(Phase::Move, Epx(300.0), Epx(300.0), 1.1);
        let ev = fx.touch(Phase::Up, Epx(300.0), Epx(300.0), 1.2);
        assert_eq!(ev.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![EventKind::Release]);
        // A cancelled touch releases too.
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 2.0);
        let ev = fx.touch(Phase::Cancel, Epx(10.0), Epx(10.0), 2.1);
        assert_eq!(ev.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![EventKind::Release]);
        // Disabled under the finger mid-gesture: the release fires there.
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 3.0);
        let b = fx.page.find("b").unwrap();
        fx.rt.set_state(b, DISABLED, true);
        let ev = fx.touch(Phase::Move, Epx(12.0), Epx(12.0), 3.1);
        assert_eq!(ev.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![EventKind::Release]);
        // A Scroll steal releases at the steal, and never a second time.
        let mut fx = Fx::new("View v { Scroll s height=200 { Column c { Button a height=100, on:press=start_repeat, on:release=stop_repeat; Button b height=100; Button d height=100; Button e height=100 } } }");
        assert_eq!(fx.touch(Phase::Down, Epx(50.0), Epx(50.0), 0.0).len(), 1);
        let ev = fx.touch(Phase::Move, Epx(50.0), Epx(20.0), 0.02);
        assert_eq!(ev.iter().map(|e| e.kind).collect::<Vec<_>>(), vec![EventKind::Release], "the steal releases");
        assert!(fx.touch(Phase::Up, Epx(50.0), Epx(10.0), 0.03).is_empty(), "the pan's lift releases nothing again");
        // A caught fling pressed nothing, so it releases nothing.
        let s = fx.page.find("s").unwrap();
        fx.input.flings.first = Some(Fling { scroll: s, v: [0.0, -500.0], accum: [Epx(0.0), Epx(100.0)], shown: fx.rt.scroll[s] });
        assert!(fx.touch(Phase::Down, Epx(50.0), Epx(50.0), 2.0).is_empty());
        assert!(fx.touch(Phase::Up, Epx(50.0), Epx(50.0), 2.1).is_empty());
    }

    /// On a lift, every built-in sends its result first and its `release`
    /// last: a page that ends a live preview on `release` has the press's
    /// last value, as a widget with a behavior gives it.
    #[test]
    fn every_press_sends_its_release_last() {
        fn kinds(ev: &EventList) -> Vec<&'static str> {
            ev.iter().map(|e| match e.kind {
                EventKind::Change(_) => "change",
                EventKind::Activate => "activate",
                EventKind::Release => "release",
                _ => "other",
            }).collect()
        }
        let mut fx = Fx::new("View v { Slider s width=200, height=32, halign=left, valign=top, min=0, max=100, on:change=moved, on:release=let_go }");
        fx.touch(Phase::Down, Epx(10.0), Epx(16.0), 0.0);
        fx.touch(Phase::Move, Epx(150.0), Epx(16.0), 0.1);
        assert_eq!(kinds(&fx.touch(Phase::Up, Epx(150.0), Epx(16.0), 0.2)), ["change", "release"], "a Slider: its last change, then the release");
        for kind in ["Check", "Toggle"] {
            let mut fx = Fx::new(&format!("View v {{ {kind} c width=100, height=40, halign=left, valign=top, on:change=flipped, on:activate=tapped, on:release=let_go }}"));
            fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
            assert_eq!(kinds(&fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 0.1)), ["change", "activate", "release"], "a {kind}: change, activate, then the release");
        }
    }

    #[test]
    fn scroll_pan_cancels_the_press_and_flings() {
        let mut fx = Fx::new("View v { Scroll s height=200 { Column c { Button a height=100; Button b height=100; Button d height=100; Button e height=100 } } }");
        let a = fx.page.find("a").unwrap();
        let s = fx.page.find("s").unwrap();
        fx.touch(Phase::Down, Epx(50.0), Epx(50.0), 0.0);
        assert!(fx.rt.has(a, HELD));
        fx.touch(Phase::Move, Epx(50.0), Epx(45.0), 0.01);
        assert!(fx.rt.has(a, HELD), "inside the deadzone the press stands");
        fx.touch(Phase::Move, Epx(50.0), Epx(20.0), 0.02);
        assert!(!fx.rt.has(a, HELD), "past the deadzone the Scroll owns the gesture");
        // The pan starts from where the deadzone broke, not from the press.
        assert_eq!(fx.rt.scroll[s].y, Epx(25.0));
        let ev = fx.touch(Phase::Up, Epx(50.0), Epx(10.0), 0.03);
        assert!(ev.is_empty(), "a pan never activates");
        assert!(fx.input.flings.first.is_some());
        let before = fx.rt.scroll[s].y;
        assert!(fx.tick(0.016));
        assert!(fx.rt.scroll[s].y > before, "the glide keeps going");
        // Content is 400 tall in a 200 viewport: past 200 only by the soft
        // give, and the spring brings it home.
        let mut peak: Epx = Epx::ZERO;
        for _ in 0..400 {
            fx.tick(0.016);
            peak = peak.max(fx.rt.scroll[s].y);
        }
        assert!(peak <= Epx(250.0), "overscroll is capped at a quarter viewport: {peak}");
        assert!(fx.input.flings.first.is_none());
        assert_eq!(fx.rt.scroll[s].y, Epx(200.0), "landed exactly on the edge");
        // Touching a FAST-gliding list stops it without pressing what is under the finger.
        fx.input.flings.first = Some(Fling { scroll: s, v: [0.0, -500.0], accum: [Epx(0.0), Epx(100.0)], shown: fx.rt.scroll[s] });
        fx.touch(Phase::Down, Epx(50.0), Epx(50.0), 2.0);
        assert!(fx.input.flings.first.is_none());
        assert!(fx.touch(Phase::Up, Epx(50.0), Epx(50.0), 2.1).is_empty());
        // A slow glide just stops; the tap goes through.
        fx.input.flings.first = Some(Fling { scroll: s, v: [0.0, -45.0], accum: [Epx(0.0), Epx(100.0)], shown: fx.rt.scroll[s] });
        fx.touch(Phase::Down, Epx(50.0), Epx(50.0), 3.0);
        assert!(fx.input.flings.first.is_none());
        assert_eq!(fx.touch(Phase::Up, Epx(50.0), Epx(50.0), 3.1).len(), 1);
    }

    /// The release velocity is the trailing 100 ms window, a resting finger
    /// gives no glide, and a flick is capped at 6000 epx/s.
    #[test]
    fn release_velocity_window_stale_and_cap() {
        let src = "View v { Scroll s height=200 { Column c { Button a height=100; Button b height=100; Button d height=100; Button e height=100 } } }";
        let mut fx = Fx::new(src);
        fx.touch(Phase::Down, Epx(50.0), Epx(190.0), 0.0);
        fx.touch(Phase::Move, Epx(50.0), Epx(170.0), 0.01);
        fx.touch(Phase::Move, Epx(50.0), Epx(150.0), 0.02);
        fx.touch(Phase::Move, Epx(50.0), Epx(150.0), 0.5);
        fx.touch(Phase::Up, Epx(50.0), Epx(150.0), 0.7);
        assert!(fx.input.flings.first.is_none(), "a finger at rest before the lift means stop");
        let mut fx = Fx::new(src);
        fx.touch(Phase::Down, Epx(50.0), Epx(190.0), 0.0);
        for i in 1..=5 {
            fx.touch(Phase::Move, Epx(50.0), Epx(190.0 - 40.0 * i as f32), 0.001 * i as f64);
        }
        fx.touch(Phase::Up, Epx(50.0), Epx(0.0), 0.006);
        let f = fx.input.flings.first.expect("a flick glides");
        assert!((f.v[1] - FLING_MAX_SPEED_EPX_PER_SEC).abs() < 1.0, "capped: {:?}", f.v);
        // A slanted (mostly vertical) flick on a vertical list leaves no x
        // component; a SIDEWAYS one never scrolls it at all (the button
        // keeps the finger — see `drag_direction_decides_who_gets_the_finger`).
        let mut fx = Fx::new(src);
        fx.touch(Phase::Down, Epx(50.0), Epx(100.0), 0.0);
        fx.touch(Phase::Move, Epx(60.0), Epx(60.0), 0.01);
        fx.touch(Phase::Move, Epx(70.0), Epx(20.0), 0.02);
        fx.touch(Phase::Up, Epx(70.0), Epx(20.0), 0.03);
        let f = fx.input.flings.first.expect("glides");
        assert_eq!(f.v[0], 0.0);
        assert!(f.v[1] > 0.0);
    }

    /// GPAR7: the direction the finger commits to decides who owns the
    /// gesture. On a Slider in a scrolling page a sideways drag is the
    /// slider's (the page never moves); a downward one scrolls the page and
    /// puts the slider back where the finger found it. On a horizontal
    /// strip inside a vertical page, down scrolls the page, sideways the
    /// strip. A sideways drag on a Button in a vertical list scrolls
    /// nothing and the Button keeps its press.
    #[test]
    fn drag_direction_decides_who_gets_the_finger() {
        let src = "View v { Scroll page width=400, height=300, halign=left, valign=top { Column c width=fill { Slider s width=fill, height=40, min=0, max=100, value=50; Button b width=fill, height=40, text=\"x\", on:activate=tap; Rectangle tall width=fill, height=2000 } } }";
        let mut fx = Fx::new(src);
        let page = fx.page.find("page").unwrap();
        let s = fx.page.find("s").unwrap();
        let b = fx.page.find("b").unwrap();
        // Sideways on the slider.
        fx.touch(Phase::Down, Epx(200.0), Epx(20.0), 0.0);
        fx.touch(Phase::Move, Epx(240.0), Epx(22.0), 0.1);
        fx.touch(Phase::Move, Epx(280.0), Epx(24.0), 0.2);
        assert_eq!(fx.rt.scroll[page], PointEpx::new(0.0, 0.0), "a sideways drag never scrolls the page");
        let ev = fx.touch(Phase::Up, Epx(280.0), Epx(24.0), 0.3);
        let changed = ev.iter().find_map(|e| if let EventKind::Change(Value::VNum(v)) = e.kind { Some(v) } else { None }).unwrap_or_else(|| panic!("the slider changed: {ev:?}"));
        assert!(changed > 65.0 && changed < 75.0, "{changed}");
        // Down the slider: the page scrolls, the slider goes back to where the finger found it.
        fx.touch(Phase::Down, Epx(100.0), Epx(30.0), 1.0);
        {
            let f = fx.lay();
            let (res, _) = (f.look(), f.rects());
            let v = value_of(&fx.rt, res, &fx.page, s);
            assert!(v > 20.0 && v < 30.0, "the down jumped the value: {v}");
        }
        fx.touch(Phase::Move, Epx(102.0), Epx(-10.0), 1.1);
        fx.touch(Phase::Move, Epx(104.0), Epx(-50.0), 1.2);
        assert!(fx.rt.scroll[page].y > Epx(0.0), "the page took the drag");
        {
            let f = fx.lay();
            let (res, _) = (f.look(), f.rects());
            assert_eq!(value_of(&fx.rt, res, &fx.page, s), changed, "the slider is back where the finger found it");
        }
        let ev = fx.touch(Phase::Up, Epx(104.0), Epx(-50.0), 1.3);
        assert!(!ev.iter().any(|e| matches!(e.kind, EventKind::Change(_))), "no slider change from a scroll: {ev:?}");
        // Sideways on the button: nothing scrolls, the press survives to the tap.
        let mut fx = Fx::new(src);
        fx.touch(Phase::Down, Epx(100.0), Epx(60.0), 0.0);
        fx.touch(Phase::Move, Epx(130.0), Epx(62.0), 0.1);
        fx.touch(Phase::Move, Epx(160.0), Epx(64.0), 0.2);
        assert!(fx.rt.has(b, HELD), "the button keeps a sideways drag");
        assert_eq!(fx.rt.scroll[page], PointEpx::new(0.0, 0.0));
        let ev = fx.touch(Phase::Up, Epx(160.0), Epx(64.0), 0.3);
        assert!(ev.iter().any(|e| e.kind == EventKind::Activate), "{ev:?}");
        // Nested: a horizontal strip inside the vertical page.
        let nested = "View v { Scroll page width=400, height=300, halign=left, valign=top { Column c width=fill { Scroll strip allow=horizontal, width=fill, height=60 { Row r { Rectangle wide width=1200, height=40 } }; Rectangle tall width=fill, height=2000 } } }";
        let mut fx = Fx::new(nested);
        let page = fx.page.find("page").unwrap();
        let strip = fx.page.find("strip").unwrap();
        fx.touch(Phase::Down, Epx(100.0), Epx(30.0), 0.0);
        fx.touch(Phase::Move, Epx(102.0), Epx(-10.0), 0.1);
        fx.touch(Phase::Move, Epx(104.0), Epx(-50.0), 0.2);
        assert!(fx.rt.scroll[page].y > Epx(0.0), "up on the strip scrolls the page");
        assert_eq!(fx.rt.scroll[strip], PointEpx::new(0.0, 0.0));
        let mut fx = Fx::new(nested);
        fx.touch(Phase::Down, Epx(300.0), Epx(30.0), 0.0);
        fx.touch(Phase::Move, Epx(260.0), Epx(32.0), 0.1);
        fx.touch(Phase::Move, Epx(220.0), Epx(34.0), 0.2);
        assert!(fx.rt.scroll[strip].x > Epx(0.0), "sideways on the strip scrolls the strip");
        assert_eq!(fx.rt.scroll[page], PointEpx::new(0.0, 0.0), "and not the page");
    }

    /// GPAR59: on every toggling surface `change` lands before `activate`
    /// (Godot's BaseButton emits toggled before pressed), so an activate
    /// handler reads the committed value.
    #[test]
    fn change_lands_before_activate() {
        let src = "View v { Column c { Check k text=\"k\", on:activate=a, on:change=c; Button tb text=\"tb\", toggle=true, on:activate=a, on:change=c; Toggle t text=\"t\", on:activate=a, on:change=c; choice pick on:change=c { Radio r1 text=\"1\", on:activate=a; Radio r2 text=\"2\", on:activate=a } } }";
        let mut fx = Fx::new(src);
        let f = fx.lay();
        let (_, rects) = (f.look(), f.rects());
        for name in ["k", "tb", "t", "r2"] {
            let n = fx.page.find(name).unwrap();
            let r = rects[n];
            fx.touch(Phase::Down, r.x + Epx(5.0), r.y + r.h / 2.0, 0.0);
            let ev = fx.touch(Phase::Up, r.x + Epx(5.0), r.y + r.h / 2.0, 0.1);
            let order: Vec<&str> = ev.iter().filter_map(|e| match e.kind { EventKind::Change(_) => Some("change"), EventKind::Activate => Some("activate"), _ => None }).collect();
            assert_eq!(order, vec!["change", "activate"], "{name}: {ev:?}");
        }
    }

    /// GPAR60: `reset` drops the gesture and the glide with no report;
    /// a Slider's declared and code-written values are quantized like a
    /// touch; a release counts inside by the pressed node's OWN rect.
    #[test]
    fn reset_quantized_writes_and_own_rect_release() {
        let src = "View v { Scroll page width=400, height=300, halign=left, valign=top { Column c width=fill { Button b width=fill, height=40, text=\"x\"; Rectangle tall width=fill, height=2000 } } }";
        let mut fx = Fx::new(src);
        fx.touch(Phase::Down, Epx(100.0), Epx(20.0), 0.0);
        for i in 1..=5 {
            fx.touch(Phase::Move, Epx(100.0), Epx(20.0 - 30.0 * i as f32), 0.01 * i as f64);
        }
        fx.touch(Phase::Up, Epx(100.0), Epx(-130.0), 0.06);
        assert!(fx.input.flings.first.is_some(), "gliding");
        fx.input.reset(&fx.page, &mut fx.rt);
        assert!(fx.input.flings.first.is_none() && fx.input.presses.is_empty());
        let mut fx = Fx::new(src);
        let b = fx.page.find("b").unwrap();
        fx.touch(Phase::Down, Epx(100.0), Epx(20.0), 1.0);
        assert!(fx.rt.has(b, HELD));
        fx.input.reset(&fx.page, &mut fx.rt);
        assert!(!fx.rt.has(b, HELD), "no held ghost");
        assert!(fx.touch(Phase::Move, Epx(100.0), Epx(0.0), 1.1).is_empty(), "the gesture is gone");

        let mut fx = Fx::new("View v { Slider s width=200, height=32, halign=left, valign=top, min=0, max=100, step=5, value=33.3 }");
        let s = fx.page.find("s").unwrap();
        {
            let f = fx.lay();
            let (res, _) = (f.look(), f.rects());
            assert_eq!(value_of(&fx.rt, res, &fx.page, s), 35.0, "the declared value sits on a step");
            assert_eq!(res.slider_value(&fx.page, s), 35.0, "and the knob draws there");
        }
        fx.rt.set_prop(s, prop::VALUE, 47.9);
        {
            let f = fx.lay();
            let (res, _) = (f.look(), f.rects());
            assert_eq!(value_of(&fx.rt, res, &fx.page, s), 50.0, "a code write too");
            assert_eq!(res.slider_value(&fx.page, s), 50.0);
        }

        let mut fx = Fx::new("View v { Layers z { Button b width=100, height=40, halign=left, valign=top, on:activate=tap; Panel cover width=fill, height=fill, interactive=true, visibility=gone } }");
        let cover = fx.page.find("cover").unwrap();
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
        fx.rt.set_visible(&mut fx.page, cover, true);
        let ev = fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 0.1);
        assert!(ev.iter().any(|e| e.kind == EventKind::Activate), "a plate opening under the finger is not a miss: {ev:?}");
    }

    /// GPAR13: a Slider brackets its drag with `press`/`release`, exactly
    /// one each, however the gesture ends.
    #[test]
    fn slider_press_and_release_bracket_the_drag() {
        let mut fx = Fx::new("View v { Slider s width=200, height=32, halign=left, valign=top, min=0, max=100, on:press=hold, on:release=let_go }");
        let ev = fx.touch(Phase::Down, Epx(100.0), Epx(16.0), 0.0);
        assert_eq!(ev[0].kind, EventKind::Press, "{ev:?}");
        assert!(matches!(ev[0].action, Some(Action::Named(id)) if fx.page.str(id) == "hold"));
        fx.touch(Phase::Move, Epx(120.0), Epx(16.0), 0.1);
        let ev = fx.touch(Phase::Up, Epx(120.0), Epx(16.0), 0.2);
        assert_eq!(ev.iter().filter(|e| e.kind == EventKind::Release).count(), 1, "{ev:?}");
        assert!(matches!(ev.last().map(|e| (e.kind, e.action)), Some((EventKind::Release, Some(Action::Named(id)))) if fx.page.str(id) == "let_go"), "the release is the press's last event: {ev:?}");
        fx.touch(Phase::Down, Epx(100.0), Epx(16.0), 1.0);
        let ev = fx.touch(Phase::Cancel, Epx(100.0), Epx(16.0), 1.1);
        assert_eq!(ev.iter().filter(|e| e.kind == EventKind::Release).count(), 1, "a cancel releases too: {ev:?}");
    }

    /// GPAR51: a raw `on:pointer` owner hears `Cancel` when its node is
    /// disabled under the finger (else it keeps its grab until the next
    /// touch); a pan outlives the child it started on.
    #[test]
    fn raw_owner_hears_cancel_and_a_pan_outlives_its_child() {
        let mut fx = Fx::new("View v { Panel pad width=200, height=200, halign=left, valign=top, interactive=true, on:pointer=track }");
        let pad = fx.page.find("pad").unwrap();
        fx.touch(Phase::Down, Epx(50.0), Epx(50.0), 0.0);
        fx.rt.set_state(pad, DISABLED, true);
        let ev = fx.touch(Phase::Move, Epx(60.0), Epx(60.0), 0.1);
        assert!(ev.iter().any(|e| matches!(e.kind, EventKind::Pointer(Phase::Cancel, _))), "{ev:?}");
        assert!(fx.touch(Phase::Move, Epx(70.0), Epx(70.0), 0.2).is_empty(), "the gesture is over");
        let mut fx = Fx::new("View v { Scroll page width=400, height=300, halign=left, valign=top { Column c width=fill { Button b width=fill, height=40, text=\"x\"; Rectangle tall width=fill, height=2000 } } }");
        let page = fx.page.find("page").unwrap();
        let b = fx.page.find("b").unwrap();
        fx.touch(Phase::Down, Epx(100.0), Epx(20.0), 0.0);
        fx.touch(Phase::Move, Epx(102.0), Epx(-20.0), 0.1);
        let y0 = fx.rt.scroll[page].y;
        assert!(y0 > Epx(0.0), "panning");
        fx.rt.set_visible(&mut fx.page, b, false);
        fx.touch(Phase::Move, Epx(104.0), Epx(-60.0), 0.2);
        assert!(fx.rt.scroll[page].y > y0, "the pan continues after the child hid");
    }

    #[test]
    fn slider_laws_step_change_and_cancel() {
        let mut fx = Fx::new("View v { Column c { Slider s min=0, max=100, value=50, step=10, width=220, on:change=size_changed; Toggle t text=\"x\" } }");
        let s = fx.page.find("s").unwrap();
        let ev = fx.touch(Phase::Down, Epx(219.0), Epx(16.0), 0.0);
        assert!(matches!(ev[0].kind, EventKind::Edit(Value::VNum(v)) if v == 100.0), "{ev:?}");
        fx.touch(Phase::Move, Epx(100.0), Epx(16.0), 0.1);
        let v = value_of(&fx.rt, fx.lay().look(), &fx.page, s);
        assert_eq!(v % 10.0, 0.0, "quantized to step: {v}");
        fx.touch(Phase::Move, Epx(10.0), Epx(16.0), 0.15);
        let ev = fx.touch(Phase::Up, Epx(10.0), Epx(16.0), 0.2);
        assert!(matches!(ev[0].kind, EventKind::Change(Value::VNum(v)) if v == 0.0), "{ev:?}");
        assert!(matches!(ev[0].action, Some(Action::Named(_))));
        // A tap on the value already there reports nothing (GPAR6): no
        // `edit` on the down, no `change` on the lift.
        let ev = fx.touch(Phase::Down, Epx(8.0), Epx(16.0), 1.0);
        assert!(ev.iter().all(|e| !matches!(e.kind, EventKind::Edit(_))), "{ev:?}");
        assert!(fx.touch(Phase::Up, Epx(8.0), Epx(16.0), 1.1).is_empty(), "changed means changed");
        // A cancelled drag restores the pre-drag value.
        fx.touch(Phase::Down, Epx(8.0), Epx(16.0), 2.0);
        fx.touch(Phase::Move, Epx(150.0), Epx(16.0), 2.1);
        assert!(fx.touch(Phase::Cancel, Epx(150.0), Epx(16.0), 2.2).is_empty());
        assert_eq!(value_of(&fx.rt, fx.lay().look(), &fx.page, s), 0.0);
    }

    /// A Toggle tap goes to the other side and reports; a drag that ends on
    /// the side it started reports nothing (changed means changed).
    #[test]
    fn toggle_tap_drag_and_wiggle() {
        let mut fx = Fx::new("View v { Toggle t text=\"x\", halign=left, valign=top }");
        let t = fx.page.find("t").unwrap();
        let f = fx.lay();
        let (res, rects) = (f.look(), f.rects());
        let tr = rects[t];
        let pad = res.placement[t].padding[0];
        fx.touch(Phase::Down, tr.x + pad + Epx(5.0), tr.y + Epx(5.0), 1.0);
        let ev = fx.touch(Phase::Up, tr.x + pad + Epx(5.0), tr.y + Epx(5.0), 1.1);
        assert!(fx.rt.has(t, SELECTED));
        assert!(ev.iter().any(|e| e.kind == EventKind::Change(Value::VBool(true))));
        // Drag from the on side to the off side: reports once.
        fx.touch(Phase::Down, tr.x + pad + Epx(40.0), tr.y + Epx(5.0), 2.0);
        fx.touch(Phase::Move, tr.x + pad + Epx(20.0), tr.y + Epx(5.0), 2.1);
        fx.touch(Phase::Move, tr.x + pad + Epx(2.0), tr.y + Epx(5.0), 2.2);
        assert!(!fx.rt.has(t, SELECTED), "flips live mid-drag");
        let ev = fx.touch(Phase::Up, tr.x + pad + Epx(2.0), tr.y + Epx(5.0), 2.3);
        assert_eq!(ev.iter().filter(|e| matches!(e.kind, EventKind::Change(_))).count(), 1);
        // A wiggle across the middle and back: zero changes.
        fx.touch(Phase::Down, tr.x + pad + Epx(2.0), tr.y + Epx(5.0), 3.0);
        fx.touch(Phase::Move, tr.x + pad + Epx(40.0), tr.y + Epx(5.0), 3.1);
        assert!(fx.rt.has(t, SELECTED));
        fx.touch(Phase::Move, tr.x + pad + Epx(2.0), tr.y + Epx(5.0), 3.2);
        let ev = fx.touch(Phase::Up, tr.x + pad + Epx(2.0), tr.y + Epx(5.0), 3.3);
        assert!(!ev.iter().any(|e| matches!(e.kind, EventKind::Change(_))));
        assert!(!fx.rt.has(t, SELECTED));
    }

    /// `toggle=true` on a Button flips `selected` and reports `change`.
    #[test]
    fn toggle_button_flips_selected() {
        let mut fx = Fx::new("View v { Button b width=100, height=40, halign=left, valign=top, toggle=true, on:change=brush_toggled }");
        let b = fx.page.find("b").unwrap();
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
        let ev = fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 0.1);
        assert!(fx.rt.has(b, SELECTED));
        assert!(ev.iter().any(|e| e.kind == EventKind::Change(Value::VBool(true))));
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 1.0);
        let ev = fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 1.1);
        assert!(!fx.rt.has(b, SELECTED));
        assert!(ev.iter().any(|e| e.kind == EventKind::Change(Value::VBool(false))));
    }

    /// A `choice` is one exclusive set through nested Rows, carries its
    /// `on:change`, and a re-tap of the pick reports nothing.
    #[test]
    fn choice_scope_handler_and_retap() {
        let mut fx = Fx::new("View v { Column c { choice mode value=a, on:change=ModePicked { Row r { Radio a width=40, height=40; Radio b width=40, height=40 }; Radio d width=40, height=40 } } }");
        let a = fx.page.find("a").unwrap();
        let b = fx.page.find("b").unwrap();
        let d = fx.page.find("d").unwrap();
        assert!(fx.rt.has(a, SELECTED));
        let f = fx.lay();
        let (_, rects) = (f.look(), f.rects());
        let rd = rects[d];
        fx.touch(Phase::Down, rd.x + Epx(5.0), rd.y + Epx(5.0), 0.0);
        let ev = fx.touch(Phase::Up, rd.x + Epx(5.0), rd.y + Epx(5.0), 0.1);
        assert!(fx.rt.has(d, SELECTED) && !fx.rt.has(a, SELECTED), "the cousin in the Row cleared");
        let change = ev.iter().find(|e| matches!(e.kind, EventKind::Change(_))).expect("reports");
        assert!(matches!(change.action, Some(Action::Named(id)) if fx.page.str(id) == "ModePicked"));
        // `d` is the third Radio the file writes, past the Row's two.
        assert_eq!(change.kind, EventKind::Change(Value::VPick(2)), "the pick's place");
        assert_eq!(change.node, d, "the picked Radio");
        // Re-tap: still pressed, no report.
        fx.touch(Phase::Down, rd.x + Epx(5.0), rd.y + Epx(5.0), 1.0);
        let ev = fx.touch(Phase::Up, rd.x + Epx(5.0), rd.y + Epx(5.0), 1.1);
        assert!(fx.rt.has(d, SELECTED));
        assert!(!ev.iter().any(|e| matches!(e.kind, EventKind::Change(_))));
        let _ = b;
    }

    /// `disabled` cascades: a child under a disabled Panel takes no press,
    /// and disabling mid-drag ends the gesture.
    #[test]
    fn disabled_cascades_and_cancels_mid_drag() {
        let mut fx = Fx::new("View v { Panel band disabled=true, halign=left, valign=top { Button b width=100, height=40 } Slider s min=0, max=100, value=0, width=200, halign=left, valign=bottom }");
        let b = fx.page.find("b").unwrap();
        let band = fx.page.find("band").unwrap();
        let s = fx.page.find("s").unwrap();
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
        assert!(!fx.rt.has(b, HELD), "no press under a disabled ancestor");
        assert!(fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 0.1).is_empty());
        fx.rt.set_state(band, DISABLED, false);
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 1.0);
        assert!(fx.rt.has(b, HELD));
        fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 1.1);
        let f = fx.lay();
        let (_, rects) = (f.look(), f.rects());
        let sr = rects[s];
        fx.touch(Phase::Down, sr.x + Epx(8.0), sr.y + Epx(8.0), 2.0);
        fx.touch(Phase::Move, sr.x + Epx(100.0), sr.y + Epx(8.0), 2.1);
        fx.rt.set_state(s, DISABLED, true);
        fx.touch(Phase::Move, sr.x + Epx(150.0), sr.y + Epx(8.0), 2.2);
        assert!(!fx.input.is_pressed(), "disabling mid-drag ends the gesture");
        assert!(!fx.rt.has(s, HELD));
        assert_eq!(value_of(&fx.rt, fx.lay().look(), &fx.page, s), 0.0, "the pre-drag value is back");
    }

    /// A lift is no tap when a box around the pressed node hid under the
    /// finger, as when the node itself hid: nobody sees the Button.
    ///
    /// A move in between does not end the press: it asks the node's own
    /// line alone, so that a drag pays for no walk up its boxes.
    #[test]
    fn a_lift_is_no_tap_when_a_box_around_the_node_hid() {
        const PAGE: &str = "View v { Panel band halign=left, valign=top { Button b width=100, height=40 } }";
        let mut fx = Fx::new(PAGE);
        let b = fx.page.find("b").unwrap();
        let band = fx.page.find("band").unwrap();
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
        assert!(fx.rt.has(b, HELD));
        fx.rt.set_visible(&mut fx.page, band, false);
        let ev = fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 0.1);
        assert!(!ev.iter().any(|e| matches!(e.kind, EventKind::Activate)), "a lift over a hidden Panel's Button is no tap: {ev:?}");

        let mut fx = Fx::new(PAGE);
        let b = fx.page.find("b").unwrap();
        let band = fx.page.find("band").unwrap();
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
        fx.rt.set_visible(&mut fx.page, band, false);
        fx.touch(Phase::Move, Epx(12.0), Epx(10.0), 0.1);
        assert!(fx.input.is_pressed(), "a move does not ask the boxes around the node");
        let ev = fx.touch(Phase::Up, Epx(12.0), Epx(10.0), 0.2);
        assert!(!ev.iter().any(|e| matches!(e.kind, EventKind::Activate)), "and the lift after it is no tap: {ev:?}");
        assert!(!fx.rt.has(b, HELD));

        // Shown, the same press taps: the check above is the hiding's.
        let mut fx = Fx::new(PAGE);
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
        let ev = fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 0.1);
        assert!(ev.iter().any(|e| matches!(e.kind, EventKind::Activate)), "{ev:?}");
    }

    /// A node holds one finger at a time: second finger on a held button
    /// gets no press, so its moves and its lift do nothing.
    #[test]
    fn second_finger_on_a_held_node_does_nothing() {
        let mut fx = Fx::new("View v { Button b width=100, height=40, halign=left, valign=top; Button c width=100, height=40, halign=right, valign=top }");
        let b = fx.page.find("b").unwrap();
        fx.touch_id(Phase::Down, Epx(10.0), Epx(10.0), 0.0, 1);
        assert!(fx.touch_id(Phase::Down, Epx(20.0), Epx(10.0), 0.1, 2).is_empty());
        assert!(fx.rt.has(b, HELD));
        assert!(fx.touch_id(Phase::Move, Epx(300.0), Epx(300.0), 0.15, 2).is_empty(), "its move is no slide-off of the first finger's press");
        assert!(fx.rt.has(b, HELD));
        assert!(fx.touch_id(Phase::Up, Epx(20.0), Epx(10.0), 0.2, 2).is_empty(), "the other finger's lift ends nothing");
        assert!(fx.rt.has(b, HELD));
        assert_eq!(fx.touch_id(Phase::Up, Epx(10.0), Epx(10.0), 0.3, 1).len(), 1);
    }

    /// `on:activate=toggle(x)` flips the arrangement with no host handler.
    #[test]
    fn go_and_toggle_actions_flip_the_arrangement() {
        let mut fx = Fx::new("arrangement open\nView v { Button b width=100, height=40, halign=left, valign=top, on:activate=toggle(open) }");
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
        fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 0.1);
        assert_eq!(fx.rt.arrangement, ArrangementId::new(0));
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 1.0);
        fx.touch(Phase::Up, Epx(10.0), Epx(10.0), 1.1);
        assert_eq!(fx.rt.arrangement, BASE);
    }

    /// `cancel_press` is the hide door: the press ends (held off, the
    /// dragged value back, the owed `release` returned), while the glide
    /// and the focus stay for the re-show. The finger's later samples
    /// are nobody's.
    #[test]
    fn cancel_press_ends_the_press_and_keeps_the_glide() {
        let mut fx = Fx::new("View v { Slider s width=200, height=32, halign=left, valign=top, min=0, max=100, value=50, on:press=hold, on:release=let_go }");
        let s = fx.page.find("s").unwrap();
        fx.touch(Phase::Down, Epx(100.0), Epx(16.0), 0.0);
        fx.touch(Phase::Move, Epx(160.0), Epx(16.0), 0.1);
        let res = resolve(&fx.page, &fx.rt);
        assert!(value_of(&fx.rt, &res, &fx.page, s) > 50.0, "the drag moved the value");
        assert!(fx.rt.has(s, HELD));
        fx.input.flings.first = Some(Fling { scroll: s, v: [0.0, -300.0], accum: [Epx(0.0), Epx(0.0)], shown: fx.rt.scroll[s] });
        fx.input.focus = Some(s);
        let ev = fx.input.cancel_press(&fx.page, &mut fx.rt);
        assert_eq!(ev.iter().filter(|e| e.kind == EventKind::Release).count(), 1, "the owed release comes back: {ev:?}");
        let res = resolve(&fx.page, &fx.rt);
        assert_eq!(value_of(&fx.rt, &res, &fx.page, s), 50.0, "the value is back where the finger found it");
        assert!(!fx.rt.has(s, HELD) && fx.input.presses.is_empty());
        assert!(fx.input.flings.first.is_some() && fx.input.focus == Some(s), "the glide and the focus stay");
        assert!(fx.touch(Phase::Move, Epx(170.0), Epx(16.0), 0.2).is_empty() && fx.touch(Phase::Up, Epx(170.0), Epx(16.0), 0.3).is_empty(), "the finger's later samples are nobody's");
        assert_eq!(fx.input.cancel_press(&fx.page, &mut fx.rt), EventList::new(), "nothing to cancel twice");
    }

    /// A frame that is not this page's layout (a host that forgot the
    /// rects — `KeptFrame::clear` — and still routes a finger) is a host
    /// bug: loud in a dev build.
    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "forgot the layout")]
    fn touch_on_a_forgotten_frame_is_loud_in_dev() {
        let mut fx = Fx::new("View v { Button b width=100, height=40, halign=left, valign=top }");
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
        let mut kept = fx.lay();
        kept.clear();
        fx.input.touch(&fx.page, &mut fx.rt, kept.frame(), &FixedAdvance, Touch { phase: Phase::Move, at: PointEpx::new(20.0, 20.0), t: 0.1, id: 1, ..Touch::PLAIN });
    }

    /// ...and in a store build the same sample ends the press and hits
    /// nothing — never an index panic (the v59 Moto g60 abort).
    #[cfg(not(debug_assertions))]
    #[test]
    fn touch_on_a_forgotten_frame_ends_the_press_in_release() {
        let mut fx = Fx::new("View v { Button b width=100, height=40, halign=left, valign=top, on:release=let_go }");
        let b = fx.page.find("b").unwrap();
        fx.touch(Phase::Down, Epx(10.0), Epx(10.0), 0.0);
        assert!(fx.rt.has(b, HELD));
        let mut kept = fx.lay();
        kept.clear();
        let ev = fx.input.touch(&fx.page, &mut fx.rt, kept.frame(), &FixedAdvance, Touch { phase: Phase::Move, at: PointEpx::new(20.0, 20.0), t: 0.1, id: 1, ..Touch::PLAIN });
        assert_eq!(ev.iter().filter(|e| e.kind == EventKind::Release).count(), 1, "{ev:?}");
        assert!(!fx.rt.has(b, HELD) && fx.input.presses.is_empty());
        let ev = fx.input.touch(&fx.page, &mut fx.rt, kept.frame(), &FixedAdvance, Touch { phase: Phase::Down, at: PointEpx::new(20.0, 20.0), t: 0.2, id: 1, ..Touch::PLAIN });
        assert!(ev.is_empty() && fx.input.presses.is_empty(), "a new finger on the forgotten frame hits nothing");
    }
}
