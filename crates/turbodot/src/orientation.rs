//! Which way the phone is held, and the cutout's insets, from one frame's
//! readings: the window's shape, the orientation the app asked the OS for,
//! and the safe area.
//!
//! Needed because Android reports no live rotation: the screen math tells
//! the four ways apart itself, to put a cutout's inset on the edge it sits
//! on.
//!
//! The OS's values arrive as plain enums and ints, so the pins run without
//! a window.

/// Which way the phone is held, named by where the screen's portrait top
/// (where a cutout sits) ends up.
///
/// Needed because a cutout's inset goes on the edge it sits on, and a
/// canvas locked to the phone turns by the change between two of these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceOrientation {
    Portrait,
    /// Turned half way round: only the SET orientation tells it from
    /// `Portrait`.
    PortraitUpsideDown,
    /// The portrait top on the left, the home button on the right.
    LandscapeLeft,
    /// The portrait top on the right, the home button on the left.
    LandscapeRight,
}

/// The orientation the app ASKED the OS for (Android's
/// `requestedOrientation`) — never the live rotation, which Android does
/// not report through it. The resolver reads only `ReversePortrait` (the one
/// case aspect cannot tell from `Portrait`) and the two landscape values
/// (compared DIFFERENTIALLY against a recorded one); every other value
/// behaves as `Sensor`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SetOrientation {
    Landscape,
    Portrait,
    ReverseLandscape,
    ReversePortrait,
    SensorLandscape,
    SensorPortrait,
    /// Any rotation the sensor picks — the manifest's `fullUser`, and the
    /// value while the platform has not answered yet.
    Sensor,
}

/// A size in physical px.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SizePx {
    pub w: i32,
    pub h: i32,
}

/// A rectangle in physical px, position + size.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RectPx {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl RectPx {
    pub fn end_x(self) -> i32 {
        self.x + self.w
    }

    pub fn end_y(self) -> i32 {
        self.y + self.h
    }
}

/// What [`resolve_orientation_and_notch`] decides for one reading.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OrientationAndNotch {
    pub orientation: DeviceOrientation,
    /// The cutout inset in raw epx, on the edge the metrics rotate it onto.
    pub top_notch_epx: f32,
    /// The bottom inset in raw epx (home bar), any orientation.
    pub bottom_notch_epx: f32,
    /// True only when the landscape side came from a NONZERO inset — the
    /// caller records (side, concrete) exactly then.
    pub side_from_insets: bool,
}

/// Window aspect + the OS's concrete screen orientation + safe-area readings
/// → the epx orientation and the (cutout, bottom) inset pair the metrics
/// expect. Safe-area insets are measured in CURRENT view coordinates while
/// the recalculation rotates the portrait-top cutout onto an edge itself —
/// so this hands it the pair that maps back to the edge measured.
///
/// PortraitUpsideDown: only the SET orientation can
/// tell it from Portrait (aspect can't); the physical cutout then sits at
/// the VIEW bottom and is already merged into the bottom reading, so the
/// cutout argument is 0 and the metrics stack everything at Bottom.
/// Desktop: the SET orientation is never ReversePortrait, so the aspect
/// inference wins.
///
/// Landscape side: the cutout inset comparison decides while either side
/// inset is nonzero. On a tie (normally both 0) there is NO cutout evidence
/// — that reading is either a cutout-less device or a mid-relayout
/// transient (a touch in immersive mode re-lays the window with the insets
/// zeroed for a frame) — so the previously evidenced side is kept instead
/// of defaulting to LandscapeLeft, which is what mirrored the layout on tap
/// and back (S24, 2026-08-10). `concrete` is only compared DIFFERENTIALLY
/// against the value recorded with that side: if the OS flipped Landscape
/// <-> ReverseLandscape since, the kept side flips with it — no absolute
/// rotation-to-cutout-side mapping is assumed.
pub fn resolve_orientation_and_notch(
    size_px: SizePx,
    concrete: SetOrientation,
    mut safe: RectPx,
    screen: SizePx,
    dp_scale: f32,
    previous_side: Option<DeviceOrientation>,
    previous_concrete: Option<SetOrientation>,
) -> OrientationAndNotch {
    // A safe rect that doesn't FIT the screen it came with is a
    // mid-rotation mismatch: Android updates the two readings on different
    // ticks, and one frame arrives with the landscape window paired with
    // the still-portrait safe rect. The inset math read that as a 420-epx
    // cutout and flipped the side to LandscapeRight — the whole layout
    // squeezed by a third for one frame (S24 logcat, 2026-08-17; the tie
    // guard below misses it because the stale inset is NONZERO). Treat the
    // pair as no-evidence: full-screen safe area, so the tie legs keep the
    // previously evidenced side.
    if safe.end_x() > screen.w || safe.end_y() > screen.h {
        safe = RectPx { x: 0, y: 0, w: screen.w, h: screen.h };
    }

    let left_inset_epx: f32 = safe.x as f32 / dp_scale;
    let right_inset_epx: f32 = (screen.w - safe.end_x()).max(0) as f32 / dp_scale;
    let bottom_notch_epx: f32 = (screen.h - safe.end_y()).max(0) as f32 / dp_scale;

    if size_px.h >= size_px.w {
        if concrete == SetOrientation::ReversePortrait {
            return OrientationAndNotch { orientation: DeviceOrientation::PortraitUpsideDown, top_notch_epx: 0.0, bottom_notch_epx, side_from_insets: false };
        }

        return OrientationAndNotch { orientation: DeviceOrientation::Portrait, top_notch_epx: safe.y as f32 / dp_scale, bottom_notch_epx, side_from_insets: false };
    }

    if right_inset_epx > left_inset_epx {
        // cutout on the right edge of the rotated screen
        return OrientationAndNotch { orientation: DeviceOrientation::LandscapeRight, top_notch_epx: right_inset_epx, bottom_notch_epx, side_from_insets: true };
    }

    if left_inset_epx > right_inset_epx {
        return OrientationAndNotch { orientation: DeviceOrientation::LandscapeLeft, top_notch_epx: left_inset_epx, bottom_notch_epx, side_from_insets: true };
    }

    // Tie — no cutout evidence. Keep the evidenced side; flip it only if the
    // OS orientation value flipped landscape sides since that side was recorded.
    if let Some(previous @ (DeviceOrientation::LandscapeLeft | DeviceOrientation::LandscapeRight)) = previous_side {
        let mut side: DeviceOrientation = previous;
        let concrete_is_landscape: bool = matches!(concrete, SetOrientation::Landscape | SetOrientation::ReverseLandscape);
        let recorded_is_landscape: bool = matches!(previous_concrete, Some(SetOrientation::Landscape) | Some(SetOrientation::ReverseLandscape));
        if concrete_is_landscape && recorded_is_landscape && Some(concrete) != previous_concrete {
            side = if side == DeviceOrientation::LandscapeLeft { DeviceOrientation::LandscapeRight } else { DeviceOrientation::LandscapeLeft };
        }

        return OrientationAndNotch { orientation: side, top_notch_epx: left_inset_epx, bottom_notch_epx, side_from_insets: false };
    }

    OrientationAndNotch { orientation: DeviceOrientation::LandscapeLeft, top_notch_epx: left_inset_epx, bottom_notch_epx, side_from_insets: false }
}
