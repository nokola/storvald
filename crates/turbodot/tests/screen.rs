//! The screen's measure (`turbodot::screen`): the cache (a quiet frame is
//! a compare), a PC's density and its override, a phone's dp with
//! `UiScale::AtLeast`, the same-size turns that move a cutout, a side bar
//! that is not cutout evidence, the pretend notch and the keyboard's lift.

use turbodot::android::InsetsReading;
use turbodot::gogo::{DeadZone, Dp, Epx, Mpx, Px, PxPerDp, PxPerEpx, ScreenClass, Tool, WholeSizePx};
use turbodot::orientation::{DeviceOrientation, SetOrientation};
use turbodot::screen::{EdgesEpx, FINGER_MPX_PER_DP, Screen, ScreenReadings, ScreenService, SizeEpx, UiScale};

/// The smallest view of an app made for phones down to 4".
const AT_LEAST: UiScale = UiScale::AtLeast { standing: SizeEpx { w: Epx(320.0), h: Epx(568.0) }, lying: SizeEpx { w: Epx(711.111), h: Epx(400.0) } };

fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

fn near_epx(a: Epx, b: Epx) -> bool {
    (a - b).abs() < Epx(1e-3)
}

fn readings(w: u32, h: u32, density: f32, insets: Option<InsetsReading>) -> ScreenReadings {
    ScreenReadings { size_px: WholeSizePx { w, h }, density: PxPerDp(density), set_orientation: SetOrientation::Sensor, insets }
}

/// A pass with the cutout on the given edges, no bars, keyboard down.
fn cutout(left: i32, top: i32, right: i32, bottom: i32, window_w: i32, window_h: i32) -> InsetsReading {
    InsetsReading { cutout_left: left, cutout_top: top, cutout_right: right, cutout_bottom: bottom, window_w, window_h, ..InsetsReading::default() }
}

fn class(s: &Screen) -> ScreenClass {
    ScreenClass::from_view(s.view_epx)
}

#[test]
fn a_desktop_window_lays_out_at_the_os_scale_and_a_quiet_frame_is_a_compare() {
    let mut screens = ScreenService::new(false, AT_LEAST);
    let r: ScreenReadings = readings(720, 1560, 2.0, None);
    assert!(screens.recalculate_if_needed(&r), "the first reading measures");
    let s: Screen = *screens.screen();
    assert!(near_epx(s.view_epx.w, Epx(360.0)) && near_epx(s.view_epx.h, Epx(780.0)), "{:?}", s.view_epx);
    assert!(near(s.px_per_epx.0, 2.0));
    assert_eq!(class(&s), ScreenClass::PortraitMedium);
    assert_eq!(s.orientation, DeviceOrientation::Portrait);
    assert!(!screens.recalculate_if_needed(&r), "the same reading is a compare");
    assert!(screens.recalculate_if_needed(&readings(1560, 720, 2.0, None)), "a resize measures");
    assert_eq!(screens.screen().orientation, DeviceOrientation::LandscapeLeft, "desktop landscape is the aspect, no cutout evidence");
}

#[test]
fn the_desktop_override_replaces_the_os_scale() {
    let mut screens = ScreenService::new(false, AT_LEAST);
    screens.set_desktop_density_override(Some(PxPerDp(2.0)));
    assert!(screens.recalculate_if_needed(&readings(720, 1560, 1.5, None)));
    assert!(near_epx(screens.screen().view_epx.w, Epx(360.0)), "the override's 2 px/epx, not the OS's 1.5");
    assert!(near(screens.screen().px_per_epx.0, 2.0));
}

#[test]
fn a_phone_reads_dp_and_the_at_least_option_grows_the_view() {
    // 900x1800 px at dpi 480 (scale 3) = 300x600 dp, under the 320-epx
    // minimum: the view is grown to 320 wide and px per epx grows with it.
    let mut screens = ScreenService::new(true, AT_LEAST);
    assert!(screens.recalculate_if_needed(&readings(900, 1800, 3.0, None)));
    let s: Screen = *screens.screen();
    assert!(near_epx(s.view_epx.w, Epx(320.0)), "{}", s.view_epx.w);
    assert!(s.at_least_scale > 1.0);
    assert!(near(s.px_per_epx.0, 900.0 / 320.0), "{:?}", s.px_per_epx);
    assert!((s.size_dp().w - Dp(300.0)).abs() < Dp(1e-3), "{:?}", s.size_dp());
    assert_eq!(class(&s), ScreenClass::PortraitSmall);
}

#[test]
fn density_never_grows_the_view() {
    // The same 300x600 dp phone with no smallest view: an epx is a dp.
    let mut screens = ScreenService::new(true, UiScale::Density);
    assert!(screens.recalculate_if_needed(&readings(900, 1800, 3.0, None)));
    let s: Screen = *screens.screen();
    assert!(near_epx(s.view_epx.w, Epx(300.0)) && near_epx(s.view_epx.h, Epx(600.0)), "{:?}", s.view_epx);
    assert_eq!(s.at_least_scale, 1.0);
    assert!(near(s.px_per_epx.0, 3.0));
}

#[test]
fn a_same_size_landscape_flip_recalculates_from_the_cutout_side() {
    // 1920x1080 at dp 3 = 640x360 epx, under the 400-epx landscape
    // minimum: the view grows by 400/360 and the notch with it (44 dp
    // of cutout become 44 × at_least_scale view epx).
    let mut screens = ScreenService::new(true, AT_LEAST);
    let right_cutout: ScreenReadings = readings(1920, 1080, 3.0, Some(cutout(0, 0, 132, 0, 1920, 1080)));
    assert!(screens.recalculate_if_needed(&right_cutout));
    assert_eq!(screens.screen().orientation, DeviceOrientation::LandscapeRight);
    let at_least_scale: f32 = screens.screen().at_least_scale;
    assert!(near(at_least_scale, 400.0 / 360.0), "{at_least_scale}");
    assert!(near_epx(screens.screen().safe_epx.right, Epx(44.0 * at_least_scale)), "{:?}", screens.screen().safe_epx);
    assert!(!screens.recalculate_if_needed(&right_cutout), "the same reading is a compare");

    // The phone turns 180°: same window size, the cutout is now on the left.
    let left_cutout: ScreenReadings = readings(1920, 1080, 3.0, Some(cutout(132, 0, 0, 0, 1920, 1080)));
    assert!(screens.recalculate_if_needed(&left_cutout), "a same-size flip must measure");
    assert_eq!(screens.screen().orientation, DeviceOrientation::LandscapeLeft);
    assert!(near_epx(screens.screen().safe_epx.left, Epx(44.0 * at_least_scale)) && near_epx(screens.screen().safe_epx.right, Epx(0.0)), "{:?}", screens.screen().safe_epx);

    // An immersive-mode tie (insets zeroed for a frame) keeps the side.
    let tie: ScreenReadings = readings(1920, 1080, 3.0, Some(cutout(0, 0, 0, 0, 1920, 1080)));
    screens.recalculate_if_needed(&tie);
    assert_eq!(screens.screen().orientation, DeviceOrientation::LandscapeLeft);
}

/// A phone (Samsung S24) turned upside down and back. Same size, same
/// orientation word (the SET orientation is Sensor under `fullSensor`, so
/// PortraitUpsideDown never fires), only the cutout edge moved: a key of
/// size and orientation alone skips the measure, and the top inset stays
/// on the bottom. The notch pair in the key catches it.
#[test]
fn a_same_size_portrait_flip_moves_the_notch() {
    let mut screens = ScreenService::new(true, AT_LEAST);
    let top: ScreenReadings = readings(1080, 2340, 3.0, Some(cutout(0, 103, 0, 0, 1080, 2340)));
    let bottom: ScreenReadings = readings(1080, 2340, 3.0, Some(cutout(0, 0, 0, 103, 1080, 2340)));
    assert!(screens.recalculate_if_needed(&top));
    assert!(near_epx(screens.screen().safe_epx.top, Epx(103.0 / 3.0)));
    assert!(screens.recalculate_if_needed(&bottom), "the cutout moved edges: measure");
    assert!(near_epx(screens.screen().safe_epx.top, Epx(0.0)) && near_epx(screens.screen().safe_epx.bottom, Epx(103.0 / 3.0)), "{:?}", screens.screen().safe_epx);
    assert!(screens.recalculate_if_needed(&top), "and back");
    assert!(near_epx(screens.screen().safe_epx.top, Epx(103.0 / 3.0)) && near_epx(screens.screen().safe_epx.bottom, Epx(0.0)), "{:?}", screens.screen().safe_epx);
    assert!(!screens.recalculate_if_needed(&top), "the same reading is still a compare");
}

/// A phone (Samsung S24): in landscape the navigation bar sits on the side
/// OPPOSITE the cutout (bars right 144 px, cutout left 103 px). Only the
/// cutout may decide the side: folded together, the wider bar won and
/// the layout mirrored.
#[test]
fn a_side_navigation_bar_is_not_cutout_evidence() {
    let mut screens = ScreenService::new(true, AT_LEAST);
    let pass = InsetsReading { cutout_left: 103, bars_right: 144, window_w: 2340, window_h: 1080, ..InsetsReading::default() };
    assert!(screens.recalculate_if_needed(&readings(2340, 1080, 3.0, Some(pass))));
    let s: Screen = *screens.screen();
    assert_eq!(s.orientation, DeviceOrientation::LandscapeLeft);
    // 780x360 epx is under the 400-epx landscape minimum: the notch
    // grows with the view (34.3 dp × at_least_scale).
    assert!(near_epx(s.safe_epx.left, Epx(103.0 / 3.0 * s.at_least_scale)) && near_epx(s.safe_epx.right, Epx(0.0)), "{:?}", s.safe_epx);
    // The bars' bottom (0 here) adds nothing; a side bar is not in `safe`.
    assert!(near_epx(s.safe_with_ime_lift(Some(pass)).bottom, Epx(0.0)));
}

#[test]
fn the_notch_simulation_forces_a_measure_and_the_edges_apply_verbatim() {
    let mut screens = ScreenService::new(false, AT_LEAST);
    let r: ScreenReadings = readings(720, 1560, 2.0, None);
    screens.recalculate_if_needed(&r);
    assert!(screens.set_notch_simulation(Some((Dp(34.33), Dp(0.0))), None, &r), "the simulation is not in the cache key: it forces the measure");
    assert!(near_epx(screens.screen().safe_epx.top, Epx(34.33)), "{:?}", screens.screen().safe_epx);
    assert_eq!(screens.notch_simulation_dp(), Some((Dp(34.33), Dp(0.0))));
    let edges = EdgesEpx { left: Epx(30.0), top: Epx(50.0), right: Epx(40.0), bottom: Epx(20.0) };
    assert!(screens.set_notch_simulation(None, Some(edges), &r));
    assert_eq!(screens.screen().safe_epx, edges, "all four edges as given, no turning, no scale");
    assert!(screens.set_notch_simulation(None, None, &r));
    assert_eq!(screens.screen().safe_epx, EdgesEpx::default());
}

#[test]
fn the_keyboard_lifts_the_safe_bottom_above_the_bars() {
    let mut screens = ScreenService::new(true, AT_LEAST);
    // 60 px of bottom bars, no cutout there, keyboard down: the bars are
    // not a notch (the safe bottom stays 0) but they ARE the lifted safe
    // bottom, 20 view epx.
    let down: InsetsReading = InsetsReading { bars_bottom: 60, window_w: 1080, window_h: 2340, ..InsetsReading::default() };
    screens.recalculate_if_needed(&readings(1080, 2340, 3.0, Some(down)));
    assert!(near_epx(screens.screen().safe_epx.bottom, Epx(0.0)));
    assert!(near_epx(screens.screen().safe_with_ime_lift(Some(down)).bottom, Epx(20.0)));
    // Keyboard up to 900 px: the taller of bars and keyboard, 300 epx.
    let up: InsetsReading = InsetsReading { ime_bottom: 900, ..down };
    assert!(near_epx(screens.screen().safe_with_ime_lift(Some(up)).bottom, Epx(300.0)));
    // A bottom cutout of 247 px (the phone upside down) taller than the
    // bars: the notch wins, no sum.
    let flipped: InsetsReading = InsetsReading { cutout_bottom: 247, bars_bottom: 60, window_w: 1080, window_h: 2340, ..InsetsReading::default() };
    screens.recalculate_if_needed(&readings(1080, 2340, 3.0, Some(flipped)));
    let s: Screen = *screens.screen();
    assert!(near_epx(s.safe_with_ime_lift(Some(flipped)).bottom, s.safe_epx.bottom.max(Epx(20.0))));
    assert!(near_epx(s.safe_with_ime_lift(None).bottom, s.safe_epx.bottom));
}

/// A screen turns epx into device pixels and back, and names its class
/// by gogo's ruler.
#[test]
fn a_screen_converts_epx_and_names_its_class() {
    let s: Screen = Screen::of_view(SizeEpx { w: Epx(360.0), h: Epx(800.0) }, PxPerEpx(3.0), EdgesEpx::default());
    assert!((s.px_from_epx(Epx(10.0)) - Px(30.0)).abs() < Px(1e-3));
    assert!(near_epx(s.epx_from_px(Px(30.0)), Epx(10.0)));
    assert_eq!(s.class(), ScreenClass::PortraitMedium);
    assert_eq!(s.class(), class(&s));
    assert!(s.is_portrait());
    let lying: Screen = Screen::of_view(SizeEpx { w: Epx(800.0), h: Epx(360.0) }, PxPerEpx(3.0), EdgesEpx::default());
    assert_eq!(lying.class(), ScreenClass::LandscapeSmall);
    assert!(!lying.is_portrait());
}

/// A screen says how many motor units one device pixel is under each
/// kind of pointer: under a mouse a density unit is one motor unit,
/// under a finger, a pen and its eraser `FINGER_MPX_PER_DP` of them.
#[test]
fn a_screen_converts_motor_units_by_the_pointers_kind() {
    let s: Screen = Screen::of_view(SizeEpx { w: Epx(360.0), h: Epx(800.0) }, PxPerEpx(3.0), EdgesEpx::default());
    assert!(near(s.mpx_per_px(Tool::Mouse).0, 1.0 / 3.0));
    for tool in [Tool::Finger, Tool::Pen, Tool::Eraser] {
        assert!(near(s.mpx_per_px(tool).0, FINGER_MPX_PER_DP / 3.0), "{tool:?}");
    }
    assert!((s.px_from_mpx(Mpx(10.0), Tool::Mouse) - Px(30.0)).abs() < Px(1e-3));
    assert!((s.px_from_mpx(Mpx(17.0), Tool::Finger) - Px(10.0)).abs() < Px(1e-3));
    assert!((s.mpx_from_px(Px(30.0), Tool::Mouse) - Mpx(10.0)).abs() < Mpx(1e-3));
    assert!((s.mpx_from_px(Px(10.0), Tool::Finger) - Mpx(17.0)).abs() < Mpx(1e-3));
}

/// A dead zone has one length on the glass: 16 density units for a
/// finger's pan, 4 for a mouse's. In a view drawn smaller, where a
/// density unit is more than one epx, it is that many more epx.
///
/// Needed because a dead zone follows how a finger rolls on the glass,
/// not what the eye reads: written in epx it would shrink on a small
/// phone, where the view is drawn smaller.
#[test]
fn a_dead_zone_keeps_its_length_on_the_glass_in_a_view_drawn_smaller() {
    let plain: Screen = Screen::of_view(SizeEpx { w: Epx(360.0), h: Epx(800.0) }, PxPerEpx(3.0), EdgesEpx::default());
    assert_eq!((plain.dead_zone(DeadZone::Pan, Tool::Finger), plain.dead_zone(DeadZone::Pan, Tool::Mouse)), (Epx(16.0), Epx(4.0)));
    assert_eq!((plain.dead_zone(DeadZone::Drag, Tool::Pen), plain.dead_zone(DeadZone::Tap, Tool::Finger)), (Epx(6.0), Epx(12.0)));
    // 300 dp wide, grown to 320 epx: a density unit is 320 / 300 epx.
    let mut screens = ScreenService::new(true, AT_LEAST);
    assert!(screens.recalculate_if_needed(&readings(900, 1800, 3.0, None)));
    let grown: Screen = *screens.screen();
    assert!(near_epx(grown.dead_zone(DeadZone::Pan, Tool::Finger), Epx(16.0 * 320.0 / 300.0)), "{:?}", grown.dead_zone(DeadZone::Pan, Tool::Finger));
    // The same 48 device pixels on both screens.
    assert!((grown.px_from_epx(grown.dead_zone(DeadZone::Pan, Tool::Finger)) - Px(48.0)).abs() < Px(1e-3));
    assert!((plain.px_from_epx(plain.dead_zone(DeadZone::Pan, Tool::Finger)) - Px(48.0)).abs() < Px(1e-3));
}

/// A screen measured in the open is the one the loop's service measures
/// for the same readings: a test's page gets a phone's screen.
#[test]
fn a_screen_measured_in_the_open_is_the_services() {
    let mut screens = ScreenService::new(true, AT_LEAST);
    assert!(screens.recalculate_if_needed(&readings(480, 800, 1.5, None)));
    let measured: Screen = Screen::measure(WholeSizePx { w: 480, h: 800 }, PxPerDp(1.5), AT_LEAST, DeviceOrientation::Portrait, Dp(0.0), Dp(0.0));
    assert_eq!(*screens.screen(), measured);
    assert!(measured.at_least_scale > 1.0, "a 320 x 533 epx screen is grown to the smallest view: {measured:?}");
}

#[test]
fn a_density_change_at_the_same_window_size_recalculates() {
    // A fold to a panel of another density, or the display-size setting:
    // the window keeps its px while the dp scale moves (420 -> 240 dpi).
    let mut screens = ScreenService::new(true, AT_LEAST);
    assert!(screens.recalculate_if_needed(&readings(1080, 2340, 420.0 / 160.0, None)));
    let before: PxPerEpx = screens.screen().px_per_epx;
    assert!(screens.recalculate_if_needed(&readings(1080, 2340, 240.0 / 160.0, None)), "the same px at another density measures");
    assert!(screens.screen().px_per_epx < before, "{:?} < {:?}", screens.screen().px_per_epx, before);
    assert!(near_epx(screens.screen().view_epx.w, Epx(720.0)), "{}", screens.screen().view_epx.w);
}
