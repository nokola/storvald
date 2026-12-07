//! The screen the pages lay out on (`Screen`): its size, device pixels per
//! epx, the view's size in epx, which way the phone is held and the safe
//! edges. How big an epx is (`UiScale`) is a start option; the loop
//! measures the screen each frame (`ScreenService`), and hands it to the
//! program, where a page and the program's state read it (`Host::screen`,
//! `AppHost::screen`).
//!
//! Needed so every page, the engine's and an app's, lays out against one
//! set of facts the engine owns; an app adds its own numbers on top (a
//! paint pixel, a finger's speed).
//!
//! A PC lays out at its window's scale, never a fixed 2.
//!
//! What measures a screen needs a window (feature `window`). The
//! facts themselves need no feature: a program with no window has a
//! screen too, made of its frame's size (`Screen::of_view`), and an
//! app's crate with no pages in it can name them.

#[cfg(feature = "window")]
use crate::android::InsetsReading;
use crate::orientation::{DeviceOrientation, SizePx};
use gogo_ui::ScreenClass;
#[cfg(feature = "window")]
use crate::orientation::{resolve_orientation_and_notch, OrientationAndNotch, RectPx, SetOrientation};

/// A size in epx.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SizeEpx {
    pub w: f32,
    pub h: f32,
}

/// A point in epx, from the view's top left.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointEpx {
    pub x: f32,
    pub y: f32,
}

/// Insets on a screen's four edges, in epx.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EdgesEpx {
    pub left: f32,
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
}

impl EdgesEpx {
    /// The edges as gogo's pages read them: left, top, right, bottom.
    pub fn to_array(self) -> [f32; 4] {
        [self.left, self.top, self.right, self.bottom]
    }

    /// The edges from gogo's order: left, top, right, bottom.
    pub fn from_array(edges: [f32; 4]) -> EdgesEpx {
        EdgesEpx { left: edges[0], top: edges[1], right: edges[2], bottom: edges[3] }
    }
}

/// How big an epx is: a start option.
///
/// Needed because an app made for phones may need a smallest view: on a
/// screen with fewer epx its pages would not fit, so it asks for that many
/// and gets them drawn smaller.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum UiScale {
    /// An epx is the screen's density: a dp on a phone (dpi / 160), the
    /// window's scale on a PC.
    #[default]
    Density,
    /// As `Density`, but a screen with fewer epx than `standing` (taller
    /// than wide) or `lying` (wider than tall) gives the view that many,
    /// all drawn smaller. A screen with more keeps its own.
    AtLeast { standing: SizeEpx, lying: SizeEpx },
}

/// What the loop reads off the window and the device each frame.
///
/// Needed as one value so a pretend notch set during a frame is measured
/// against that frame's readings (`Cx::simulate_notch`).
#[cfg(feature = "window")]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenReadings {
    /// The window in device pixels (on a phone, the screen).
    pub size_px: SizePx,
    /// Device pixels per density unit: Android's dp (dpi / 160), a PC
    /// window's scale.
    pub density: f32,
    /// The orientation the app asked the OS for, never the live rotation
    /// (Android does not report it); `Sensor` until the device answers.
    pub set_orientation: SetOrientation,
    /// The last insets pass, when the OS made one.
    pub insets: Option<InsetsReading>,
}

/// The facts every page lays out against, for one state of the screen.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Screen {
    /// The window in device pixels.
    pub size_px: SizePx,
    /// Device pixels per density unit: a phone's dp, a PC window's scale
    /// or its override (`ScreenService::set_desktop_density_override`).
    pub density: f32,
    /// Device pixels per epx: what the pages are drawn at.
    pub px_per_epx: f32,
    /// The view's size in epx: what the pages lay out in.
    pub view_epx: SizeEpx,
    /// How many view epx one density unit became: above 1 when
    /// `UiScale::AtLeast` grew the view, else 1.
    pub at_least_scale: f32,
    /// Which way the phone is held; a PC's from the window's shape.
    pub orientation: DeviceOrientation,
    /// The screen's own safe edges in epx: a cutout's insets, on the
    /// edges it sits on, or a pretend notch.
    ///
    /// Gotcha: not the edges a page lays out against (`Host::safe`): a
    /// risen keyboard and the system bars are not in it
    /// (`safe_with_ime_lift`).
    pub safe_epx: EdgesEpx,
}

impl Screen {
    /// The screen of a program no window measures (a test, a page drawn
    /// to a picture): a view of `view_epx` at `px_per_epx` device pixels
    /// per epx, with `safe_epx` as its safe edges.
    ///
    /// Needed so a page reads its screen the same way with a window and
    /// without one (`Host::screen`).
    ///
    /// A view wider than tall is held with the portrait top on the left
    /// (`LandscapeLeft`), as a PC's window is. Its density is
    /// `px_per_epx`: nothing grew the view.
    pub fn of_view(view_epx: SizeEpx, px_per_epx: f32, safe_epx: EdgesEpx) -> Screen {
        let size_px = SizePx { w: (view_epx.w * px_per_epx).round() as i32, h: (view_epx.h * px_per_epx).round() as i32 };
        let orientation: DeviceOrientation = if view_epx.w > view_epx.h { DeviceOrientation::LandscapeLeft } else { DeviceOrientation::Portrait };
        Screen { size_px, density: px_per_epx, px_per_epx, view_epx, at_least_scale: 1.0, orientation, safe_epx }
    }

    /// Device pixels from epx: a length the pages lay out in, as the
    /// GPU draws it.
    #[inline]
    pub fn px_from_epx(&self, epx: f32) -> f32 {
        epx * self.px_per_epx
    }

    /// Epx from device pixels: a touch's place or a texture's size, as
    /// the pages lay it out.
    #[inline]
    pub fn epx_from_px(&self, px: f32) -> f32 {
        px / self.px_per_epx
    }

    /// True when the view is not wider than tall: the shape a page's
    /// `when screen.portrait` lines follow (`Orientation::from_view`).
    /// `orientation` tells the four ways a phone is held.
    #[inline]
    pub fn is_portrait(&self) -> bool {
        self.view_epx.w <= self.view_epx.h
    }

    /// The screen's class, by gogo's ruler (`ScreenClass::from_view`):
    /// the one a page's `when screen.<class>` lines follow.
    ///
    /// Needed by code that picks a size by the class the page's file
    /// is laid out for: a pane's width, a list's columns.
    pub fn class(&self) -> ScreenClass {
        ScreenClass::from_view(self.view_epx.w, self.view_epx.h)
    }

    /// The screen for one set of readings: the view's size in epx under
    /// `ui_scale`, px per epx, and the notch's two insets (raw epx: a
    /// cutout's at the portrait top, the OS's at the bottom) turned onto
    /// the edges they sit on for `orientation`, in view epx.
    ///
    /// Needed in the open, not only by the loop's `ScreenService`: a
    /// test hands its page the screen a phone would measure, by the
    /// loop's own math.
    pub fn measure(size_px: SizePx, density: f32, ui_scale: UiScale, orientation: DeviceOrientation, top_notch_epx: f32, bottom_notch_epx: f32) -> Screen {
        let width_epx: f32 = size_px.w as f32 / density;
        let height_epx: f32 = size_px.h as f32 / density;
        let at_least_scale: f32 = match ui_scale {
            UiScale::Density => 1.0,
            UiScale::AtLeast { standing, lying } => {
                let least: SizeEpx = if size_px.w > size_px.h { lying } else { standing };
                let scale_width: f32 = if width_epx < least.w { least.w / width_epx } else { 1.0 };
                let scale_height: f32 = if height_epx < least.h { least.h / height_epx } else { 1.0 };
                scale_width.max(scale_height)
            }
        };

        let mut view_epx: SizeEpx = SizeEpx { w: width_epx * at_least_scale, h: height_epx * at_least_scale };
        if view_epx.w < 0.1 {
            view_epx.w = 1.0;
        }

        if view_epx.h < 0.1 {
            view_epx.h = 1.0;
        }

        // A phone upside down: its cutout is already in the bottom reading
        // (the resolver hands a top of 0), and both stack at the bottom.
        let bottom: f32 = bottom_notch_epx * at_least_scale;
        let top: f32 = top_notch_epx * at_least_scale;
        let safe_epx: EdgesEpx = match orientation {
            DeviceOrientation::Portrait => EdgesEpx { top, bottom, ..EdgesEpx::default() },
            DeviceOrientation::PortraitUpsideDown => EdgesEpx { bottom: (bottom_notch_epx + top_notch_epx) * at_least_scale, ..EdgesEpx::default() },
            DeviceOrientation::LandscapeLeft => EdgesEpx { left: top, bottom, ..EdgesEpx::default() },
            DeviceOrientation::LandscapeRight => EdgesEpx { right: top, bottom, ..EdgesEpx::default() },
        };

        Screen { size_px, density, px_per_epx: size_px.w as f32 / view_epx.w, view_epx, at_least_scale, orientation, safe_epx }
    }

    /// The screen's size in density units: the view's size before
    /// `UiScale::AtLeast` grew it (an app's "raw epx").
    ///
    /// Needed by an app whose numbers follow the finger rather than the
    /// view: a paint app's brush pixel or a snap's distance, for one.
    pub fn raw_epx(&self) -> SizeEpx {
        SizeEpx { w: self.size_px.w as f32 / self.density, h: self.size_px.h as f32 / self.density }
    }

    /// The safe edges every page lays out against: `safe_epx` with the
    /// bottom raised to the system bars or a risen soft keyboard when
    /// either stands taller there.
    ///
    /// Needed so a bottom-anchored field sits above the gesture bar and
    /// never types blind under the keyboard.
    ///
    /// Gotcha: the taller of the three, not a sum: bars, keyboard and a
    /// bottom cutout cover the same edge.
    #[cfg(feature = "window")]
    pub fn safe_with_ime_lift(&self, insets: Option<InsetsReading>) -> EdgesEpx {
        let bottom_px: f32 = insets.map(|i| i.ime_bottom.max(i.bars_bottom).max(0) as f32).unwrap_or(0.0);
        EdgesEpx { bottom: self.safe_epx.bottom.max(bottom_px / self.px_per_epx), ..self.safe_epx }
    }
}

/// Measures the screen each frame (`recalculate_if_needed`) and keeps the
/// last answer (`screen`).
///
/// Needed so pages lay out again only when a fact changed: a quiet frame
/// costs a compare.
#[cfg(feature = "window")]
pub struct ScreenService {
    screen: Screen,
    ui_scale: UiScale,
    /// Whether the screen takes fingers: the density is the phone's dp,
    /// and the orientation comes from the cutout.
    is_touch_device: bool,
    /// A pretend notch (dev, `Cx::simulate_notch`): (top, bottom) in raw epx,
    /// in place of the OS's readings; the top turns onto the cutout's edge
    /// like a real one.
    ///
    /// Needed so a PC, where the OS reports no insets, shows the framing
    /// and chrome a notched phone gets.
    notch_simulation_epx: Option<(f32, f32)>,
    /// A pretend inset on each of the four edges, in view epx, taking the
    /// place of the safe edges as given: no turning, no min-size scaling.
    /// A `--shot`'s `--safe` is one.
    ///
    /// Needed to try an inset on every edge at once, which no phone has.
    notch_simulation_edges_epx: Option<EdgesEpx>,
    /// A PC's px per density unit in place of the window's scale (dev:
    /// `Cx::set_window_size_epx`, a `--shot`'s `--epx`).
    ///
    /// Needed because a big phone's size in epx makes a window taller than
    /// most monitors at the OS's scale, and the OS refuses it: the keys
    /// lower the scale until the window fits. A phone ignores it.
    desktop_density_override: Option<f32>,
    // The cache: whole raw epx, px, the orientation and the notch pair.
    //
    // Needed because under the manifest's `fullSensor` the SET orientation
    // is always Sensor, so a phone turned upside down keeps its size and
    // orientation word and only the cutout's edge moves; without the notch
    // in the key the safe edges stayed on the old edge (S24 2026-09-05).
    last_width_epx: i32,
    last_height_epx: i32,
    last_width_px: i32,
    last_height_px: i32,
    last_orientation: Option<DeviceOrientation>,
    last_top_notch_epx: f32,
    last_bottom_notch_epx: f32,
    // The last landscape side chosen from real cutout evidence, with the
    // OS's orientation value at that moment.
    //
    // Needed because a touch in immersive mode can lay the window out
    // again for a frame with the side insets zeroed: without this, that
    // reading turned LandscapeRight into LandscapeLeft and the whole
    // layout mirrored and snapped back (S24, 2026-08-10).
    last_landscape_side: Option<DeviceOrientation>,
    last_landscape_concrete: Option<SetOrientation>,
}

#[cfg(feature = "window")]
impl ScreenService {
    /// A service with no reading yet: the screen is a 1152 x 648 window at
    /// 1 px per epx until the first `recalculate_if_needed`, so a page laid
    /// out before the first frame gets a size.
    pub fn new(is_touch_device: bool, ui_scale: UiScale) -> ScreenService {
        let size_px: SizePx = SizePx { w: 1152, h: 648 };
        ScreenService {
            screen: Screen::measure(size_px, 1.0, ui_scale, DeviceOrientation::LandscapeLeft, 0.0, 0.0),
            ui_scale,
            is_touch_device,
            notch_simulation_epx: None,
            notch_simulation_edges_epx: None,
            desktop_density_override: None,
            last_width_epx: 0,
            last_height_epx: 0,
            last_width_px: 0,
            last_height_px: 0,
            last_orientation: None,
            last_top_notch_epx: 0.0,
            last_bottom_notch_epx: 0.0,
            last_landscape_side: None,
            last_landscape_concrete: None,
        }
    }

    /// The screen as last measured.
    pub fn screen(&self) -> &Screen {
        &self.screen
    }

    /// The pretend notch's (top, bottom), or None for the OS's readings.
    pub fn notch_simulation_epx(&self) -> Option<(f32, f32)> {
        self.notch_simulation_epx
    }

    /// Sets the pretend notch (`device`: a phone's cutout as (top, bottom)
    /// raw epx; `edges`: four insets as given) and measures again at once.
    ///
    /// Returns whether the screen was measured again; it always is, since
    /// the pretend notch is not in the cache's key.
    pub fn set_notch_simulation(&mut self, device: Option<(f32, f32)>, edges: Option<EdgesEpx>, readings: &ScreenReadings) -> bool {
        self.notch_simulation_epx = device;
        self.notch_simulation_edges_epx = edges;
        self.last_width_px = 0;
        self.recalculate_if_needed(readings)
    }

    /// Sets a PC's px per density unit (None: the window's own scale). It
    /// takes hold at the next measure: a window resize follows a Q/W press.
    pub fn set_desktop_density_override(&mut self, density: Option<f32>) {
        self.desktop_density_override = density;
    }

    /// Measures the screen from this frame's readings when one of them
    /// changed.
    ///
    /// Returns whether it measured: every page lays out again then.
    pub fn recalculate_if_needed(&mut self, readings: &ScreenReadings) -> bool {
        let size_px: SizePx = readings.size_px;
        let touch: bool = self.is_touch_device;
        let density: f32 = if touch { readings.density } else { self.desktop_density_override.unwrap_or(readings.density) };
        let width_epx: f32 = size_px.w as f32 / density;
        let height_epx: f32 = size_px.h as f32 / density;

        let (safe, screen) = safe_rect(readings);
        let orientation: DeviceOrientation;
        let mut top_notch_epx: f32 = 0.0;
        let mut bottom_notch_epx: f32 = 0.0;
        if touch {
            let concrete: SetOrientation = readings.set_orientation;
            let resolved: OrientationAndNotch = resolve_orientation_and_notch(size_px, concrete, safe, screen, density, self.last_landscape_side, self.last_landscape_concrete);
            orientation = resolved.orientation;
            top_notch_epx = resolved.top_notch_epx;
            bottom_notch_epx = resolved.bottom_notch_epx;
            if resolved.side_from_insets {
                self.last_landscape_side = Some(orientation);
                self.last_landscape_concrete = Some(concrete);
            }
        } else {
            orientation = if size_px.h >= size_px.w { DeviceOrientation::Portrait } else { DeviceOrientation::LandscapeLeft };
        }

        if let Some((top, bottom)) = self.notch_simulation_epx {
            top_notch_epx = top;
            bottom_notch_epx = bottom;
        }

        if self.last_width_epx == width_epx as i32
            && self.last_height_epx == height_epx as i32
            && self.last_width_px == size_px.w
            && self.last_height_px == size_px.h
            && self.last_orientation == Some(orientation)
            && self.last_top_notch_epx == top_notch_epx
            && self.last_bottom_notch_epx == bottom_notch_epx
        {
            return false;
        }

        self.last_width_epx = width_epx as i32;
        self.last_height_epx = height_epx as i32;
        self.last_width_px = size_px.w;
        self.last_height_px = size_px.h;
        self.last_orientation = Some(orientation);
        self.last_top_notch_epx = top_notch_epx;
        self.last_bottom_notch_epx = bottom_notch_epx;

        self.screen = Screen::measure(size_px, density, self.ui_scale, orientation, top_notch_epx, bottom_notch_epx);

        // A phone's line, so an orientation defect can be read from
        // logcat: a measure happens on a turn or a window change, so the
        // log stays quiet. A PC skips it: dragging a window's edge
        // resizes in bursts.
        if touch {
            log::info!(
                "EPX-RECALC window={}x{} dp={:.3} -> {:?} topNotch={:.1} bottomNotch={:.1} safe={:?} screen={:?} set={:?}",
                size_px.w, size_px.h, density, orientation, top_notch_epx, bottom_notch_epx, safe, screen, readings.set_orientation
            );
        }

        if let Some(edges) = self.notch_simulation_edges_epx {
            self.screen.safe_epx = edges;
        }

        true
    }
}

/// The safe rect and screen the resolver reads: the display CUTOUT's rect
/// from the last insets pass, at that pass's window size; the screen is the
/// surface now. So a stale pass paired with a turned surface runs past the
/// screen, which is the mismatch the resolver guards. No pass yet: the
/// whole screen. A system bar is not cutout evidence, so the bars stay out.
#[cfg(feature = "window")]
fn safe_rect(readings: &ScreenReadings) -> (RectPx, SizePx) {
    let screen: SizePx = readings.size_px;
    match readings.insets {
        Some(i) if i.window_w > 0 && i.window_h > 0 => (
            RectPx { x: i.cutout_left, y: i.cutout_top, w: i.window_w - i.cutout_left - i.cutout_right, h: i.window_h - i.cutout_top - i.cutout_bottom },
            screen,
        ),
        _ => (RectPx { x: 0, y: 0, w: screen.w, h: screen.h }, screen),
    }
}
