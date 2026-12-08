//! The orientation resolver (`turbodot::orientation`) on a phone's
//! readings at dp 3 (a Samsung S24's): held upside down, a landscape side
//! kept through a tie, and a stale safe rect mid-turn.

use turbodot::orientation::{resolve_orientation_and_notch, DeviceOrientation, OrientationAndNotch, WholeRectPx, SetOrientation, WholeSizePx};
use gogo_ui::{Dp, PxPerDp};

fn near_dp(a: Dp, b: Dp) -> bool {
    (a - b).abs() < Dp(1e-4)
}

/// The epx layer tells PortraitUpsideDown from Portrait via the
/// OS's concrete orientation (window aspect alone can't) and hands the
/// metrics the pair that stacks the whole unsafe area at Bottom. 1080x1920
/// window at dp 3; upside-down = cutout merged into the 120 px bottom
/// inset; normal portrait = 132 px top cutout + 120 px bottom bar.
#[test]
fn upside_down_comes_from_the_set_orientation_and_stacks_at_the_bottom() {
    let window = WholeSizePx { w: 1080, h: 1920 };
    let up: OrientationAndNotch = resolve_orientation_and_notch(window, SetOrientation::ReversePortrait, WholeRectPx { x: 0, y: 0, w: 1080, h: 1800 }, window, PxPerDp(3.0), None, None);
    let norm: OrientationAndNotch = resolve_orientation_and_notch(window, SetOrientation::Portrait, WholeRectPx { x: 0, y: 132, w: 1080, h: 1668 }, window, PxPerDp(3.0), None, None);
    assert_eq!(up.orientation, DeviceOrientation::PortraitUpsideDown);
    assert!(near_dp(up.top_notch_dp, Dp(0.0)) && near_dp(up.bottom_notch_dp, Dp(40.0)), "{up:?}");
    assert_eq!(norm.orientation, DeviceOrientation::Portrait);
    assert!(near_dp(norm.top_notch_dp, Dp(44.0)) && near_dp(norm.bottom_notch_dp, Dp(40.0)), "{norm:?}");
}

/// A touch in immersive mode re-lays the window with the side insets
/// zeroed for a frame; that tie reading must KEEP the evidenced landscape
/// side (a tie that picks left mirrors the whole layout in landscape-right
/// for that frame, and it snaps back). The OS rotation value
/// is only compared differentially: flipped since the record → the kept
/// side flips with it. 1920x1080 landscape at dp 3, 132 px right cutout
/// at rest.
#[test]
fn a_tie_keeps_the_evidenced_landscape_side_and_flips_only_with_the_os_value() {
    let win = WholeSizePx { w: 1920, h: 1080 };
    let full = WholeRectPx { x: 0, y: 0, w: 1920, h: 1080 };
    let rest: OrientationAndNotch = resolve_orientation_and_notch(win, SetOrientation::ReverseLandscape, WholeRectPx { x: 0, y: 0, w: 1788, h: 1080 }, win, PxPerDp(3.0), None, None);
    let tie: OrientationAndNotch = resolve_orientation_and_notch(win, SetOrientation::ReverseLandscape, full, win, PxPerDp(3.0), Some(rest.orientation), Some(SetOrientation::ReverseLandscape));
    let tie_flip: OrientationAndNotch = resolve_orientation_and_notch(win, SetOrientation::Landscape, full, win, PxPerDp(3.0), Some(DeviceOrientation::LandscapeRight), Some(SetOrientation::ReverseLandscape));
    let tie_cold: OrientationAndNotch = resolve_orientation_and_notch(win, SetOrientation::Landscape, full, win, PxPerDp(3.0), None, None);

    assert_eq!(rest.orientation, DeviceOrientation::LandscapeRight);
    assert!(near_dp(rest.top_notch_dp, Dp(44.0)) && rest.side_from_insets, "{rest:?}");
    assert_eq!(tie.orientation, DeviceOrientation::LandscapeRight);
    assert!(!tie.side_from_insets);
    assert_eq!(tie_flip.orientation, DeviceOrientation::LandscapeLeft);
    assert_eq!(tie_cold.orientation, DeviceOrientation::LandscapeLeft);
    assert!(!tie_cold.side_from_insets);
}

/// The phantom-inset mismatch (a phone's log, verbatim): a
/// mid-rotation frame pairs the LANDSCAPE window with the still-PORTRAIT
/// safe rect (its end runs past the screen). Unguarded, the stale inset
/// read as a 420-epx cutout and flipped the side to LandscapeRight — the
/// whole layout squeezed by a third for a frame. The guard treats it as
/// no-evidence: kept side, no notch, no side recording.
#[test]
fn a_safe_rect_past_the_screen_is_no_evidence() {
    let win = WholeSizePx { w: 2340, h: 1080 };
    let phantom: OrientationAndNotch = resolve_orientation_and_notch(win, SetOrientation::Landscape, WholeRectPx { x: 0, y: 103, w: 1080, h: 2237 }, win, PxPerDp(3.0), Some(DeviceOrientation::LandscapeLeft), Some(SetOrientation::Landscape));
    assert_eq!(phantom.orientation, DeviceOrientation::LandscapeLeft);
    assert!(near_dp(phantom.top_notch_dp, Dp(0.0)) && !phantom.side_from_insets, "{phantom:?}");
}
