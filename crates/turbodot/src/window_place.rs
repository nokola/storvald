//! Where a PC's window was when the program ended, kept in a file for the
//! next start (`StartOptions::remembers_window`): its size, its place on
//! the desktop, and whether it was maximized.
//!
//! Needed here and not in an app: the place must be known before the
//! window is made, or the window opens in one place and jumps to another.
//! And a place is only good while a screen shows it, which the engine
//! asks the OS for.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

/// The file in the program's data folder.
const FILE_NAME: &str = "window.json";

/// The least a window opens at, in epx: a smaller one in the file is a
/// mistake, not a size a person works in.
const LEAST_SIDE_EPX: f64 = 120.0;

/// How much of a window's title bar a screen must show, in epx, across
/// and down: enough to take the window by.
const LEAST_TITLE_EPX: (f64, f64) = (crate::windows::LEAST_TITLE_WIDTH_EPX, 16.0);

/// A title bar's height, about, in epx.
const TITLE_EPX: f64 = 30.0;

/// A window's size and place. For a maximized window, the ones it goes
/// back to.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct WindowPlace {
    /// The top left corner of the window with its frame, in px of the
    /// desktop. `None` where the OS does not say (Wayland): the OS places
    /// the window.
    at_px: Option<(i32, i32)>,
    /// Width and height inside the frame, in epx of the screen's own
    /// scale: a screen of another scale shows as much.
    size_epx: (f64, f64),
    is_maximized: bool,
}

/// One screen of the desktop, in px.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ScreenArea {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    scale: f64,
}

impl ScreenArea {
    /// How much of the rectangle `x`, `y`, `w`, `h` it shows: across and
    /// down.
    fn shown(&self, x: f64, y: f64, w: f64, h: f64) -> (f64, f64) {
        let along = |from: f64, to: f64, start: f64, end: f64| (to.min(end) - from.max(start)).max(0.0);
        (along(x, x + w, self.x, self.x + self.w), along(y, y + h, self.y, self.y + self.h))
    }
}

impl WindowPlace {
    /// The place as `screens` can show it, the main one first: its corner
    /// taken out when no screen shows enough of the title bar there (the
    /// screen it was on is gone), and its size no bigger than its screen.
    ///
    /// Returns `None` for a size that is no window's.
    fn on_screens(mut self, screens: &[ScreenArea]) -> Option<WindowPlace> {
        let (w, h): (f64, f64) = self.size_epx;
        if !(w >= LEAST_SIDE_EPX && h >= LEAST_SIDE_EPX && w.is_finite() && h.is_finite()) {
            return None;
        }
        // How much of the title bar a screen shows, across; `None`: too
        // little to take the window by.
        let title_shown = |screen: &ScreenArea| -> Option<f64> {
            let (x, y): (i32, i32) = self.at_px?;
            let (across, down): (f64, f64) = screen.shown(f64::from(x), f64::from(y), w * screen.scale, TITLE_EPX * screen.scale);
            (across >= LEAST_TITLE_EPX.0 * screen.scale && down >= LEAST_TITLE_EPX.1 * screen.scale).then_some(across)
        };
        // The one that shows the most of it.
        let of: Option<&ScreenArea> = screens.iter().filter_map(|screen| Some((screen, title_shown(screen)?))).max_by(|a, b| a.1.total_cmp(&b.1)).map(|(screen, _)| screen);
        if of.is_none() {
            self.at_px = None;
        }
        if let Some(screen) = of.or(screens.first()) {
            self.size_epx = (w.min(screen.w / screen.scale), h.min(screen.h / screen.scale));
        }
        Some(self)
    }

    /// Where `window` is now. `before` is the last answer.
    ///
    /// Returns `before` for a minimized window, and for a maximized one
    /// off Windows, whose OS does not say what it goes back to.
    fn of(window: &Window, before: Option<WindowPlace>) -> Option<WindowPlace> {
        let scale: f64 = window.scale_factor();
        let is_maximized: bool = window.is_maximized();
        if !is_maximized && window.is_minimized() != Some(true) {
            let size: LogicalSize<f64> = window.inner_size().to_logical(scale);
            if size.width < 1.0 || size.height < 1.0 {
                return before;
            }
            let at_px: Option<(i32, i32)> = window.outer_position().ok().map(|at| (at.x, at.y));
            return Some(WindowPlace { at_px, size_epx: (size.width, size.height), is_maximized });
        }
        #[cfg(target_os = "windows")]
        if let Some(place) = on_windows::place_to_go_back_to(window) {
            return Some(place);
        }
        before.map(|before| WindowPlace { is_maximized: is_maximized || before.is_maximized, ..before })
    }
}

/// The window's place between the program's runs.
pub(crate) struct KeptWindowPlace {
    file: PathBuf,
    /// Where the window is, as far as was noted.
    now: Option<WindowPlace>,
    /// What the file holds.
    written: Option<WindowPlace>,
}

impl KeptWindowPlace {
    /// Reads the place an earlier run left in `folder`. A file that is not
    /// there or is no place: the window opens as the program asks.
    pub(crate) fn read(folder: &Path) -> KeptWindowPlace {
        KeptWindowPlace::read_file(folder.join(FILE_NAME))
    }

    /// The place of the program's window named `name` (`Nav::show_window`),
    /// as its last run left it in `folder`: in a file of its own.
    pub(crate) fn read_named(folder: &Path, name: &str) -> KeptWindowPlace {
        // A name may be a path or a title: only what every disk takes.
        let in_file_name: String = name.chars().map(|letter| if letter.is_ascii_alphanumeric() || letter == '-' { letter } else { '_' }).collect();
        KeptWindowPlace::read_file(folder.join(format!("window-{in_file_name}.json")))
    }

    /// A place that the caller knows: the corner of the window with its
    /// frame in px of the desktop, and its inside in epx. `apply` gives it to
    /// a window as far as the screens of now show it.
    ///
    /// Needed for a window whose place a page's saved layout holds.
    ///
    /// WARNING: it has no file: do not `write` it.
    pub(crate) fn told(at_px: (i32, i32), size_epx: (f64, f64)) -> KeptWindowPlace {
        let place: Option<WindowPlace> = Some(WindowPlace { at_px: Some(at_px), size_epx, is_maximized: false });
        KeptWindowPlace { file: PathBuf::new(), now: place, written: place }
    }

    fn read_file(file: PathBuf) -> KeptWindowPlace {
        let place: Option<WindowPlace> = std::fs::read_to_string(&file).ok().and_then(|json| serde_json::from_str(&json).ok());
        KeptWindowPlace { file, now: place, written: place }
    }

    /// Writes the place into `attributes`, for a window about to be made.
    /// Nothing when no place is kept, or no screen can show it.
    ///
    /// Off Windows the window is made maximized; on Windows
    /// `show_maximized` does it, so the window is shown once.
    pub(crate) fn apply(&mut self, mut attributes: WindowAttributes, event_loop: &ActiveEventLoop) -> WindowAttributes {
        let main = event_loop.primary_monitor();
        let screens: Vec<ScreenArea> = main
            .iter()
            .cloned()
            .chain(event_loop.available_monitors().filter(|monitor| Some(monitor) != main.as_ref()))
            .map(|monitor| ScreenArea {
                x: f64::from(monitor.position().x),
                y: f64::from(monitor.position().y),
                w: f64::from(monitor.size().width),
                h: f64::from(monitor.size().height),
                scale: monitor.scale_factor(),
            })
            .collect();
        self.now = self.now.and_then(|place| place.on_screens(&screens));
        let Some(place) = self.now else { return attributes };
        attributes = attributes.with_inner_size(LogicalSize::new(place.size_epx.0, place.size_epx.1));
        if let Some((x, y)) = place.at_px {
            attributes = attributes.with_position(PhysicalPosition::new(x, y));
        }
        if cfg!(not(target_os = "windows")) {
            attributes = attributes.with_maximized(place.is_maximized);
        }
        attributes
    }

    /// Gives the window just made its size once more, if it has another.
    ///
    /// Needed on Windows, where a window is made on the main screen, at
    /// that screen's scale, and moved to its place after.
    pub(crate) fn settle(&self, window: &Window) {
        let Some(place) = self.now else { return };
        let wanted: PhysicalSize<u32> = LogicalSize::new(place.size_epx.0, place.size_epx.1).to_physical(window.scale_factor());
        if cfg!(target_os = "windows") && window.inner_size() != wanted {
            let _ = window.request_inner_size(wanted);
        }
    }

    /// Whether the window is to open maximized.
    #[cfg(target_os = "windows")]
    pub(crate) fn is_maximized(&self) -> bool {
        self.now.is_some_and(|place| place.is_maximized)
    }

    /// Notes where `window` is now. Called as it moves or takes another
    /// size.
    ///
    /// Needed before it is maximized: after that only Windows says what it
    /// goes back to.
    pub(crate) fn note(&mut self, window: &Window) {
        self.now = WindowPlace::of(window, self.now);
    }

    /// Writes where `window` is into the file, if it is elsewhere than
    /// the file says (`write_whole`).
    pub(crate) fn write(&mut self, window: &Window) {
        self.note(window);
        if self.now == self.written {
            return;
        }
        let Some(place) = self.now else { return };
        let json: String = serde_json::to_string(&place).expect("three plain fields");
        match crate::write_whole(&self.file, json) {
            Ok(()) => self.written = self.now,
            Err(why) => log::warn!("TURBODOT_WINDOW its place is not kept: {why}"),
        }
    }
}

#[cfg(target_os = "windows")]
#[cfg(test)]
pub(crate) use on_windows::is_see_through;
#[cfg(target_os = "windows")]
pub(crate) use on_windows::{hide, let_mouse_through, maximized_size, pointer_on_screen, set_see_through, show_maximized, show_over_all, topmost_window_at, window_under_pointer};

#[cfg(target_os = "windows")]
mod on_windows {
    use windows_sys::Win32::Foundation::{POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromWindow, ScreenToClient};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GA_ROOT, GW_HWNDNEXT, GWL_EXSTYLE, GetAncestor, GetClientRect, GetCursorPos, GetWindow, GetWindowLongPtrW, GetWindowPlacement, HWND_TOPMOST, IsIconic, LWA_ALPHA, SW_HIDE, SW_SHOWMAXIMIZED, SWP_NOACTIVATE, SWP_SHOWWINDOW, SetLayeredWindowAttributes, SetWindowLongPtrW, SetWindowPos, ShowWindow, WINDOWPLACEMENT, WPF_RESTORETOMAXIMIZED, WS_EX_LAYERED, WindowFromPoint};
    use winit::dpi::{LogicalSize, PhysicalSize};
    use winit::window::Window;

    use super::WindowPlace;
    use crate::title_bar;
    use crate::window_color::hwnd_of;

    /// How much of a see-through window covers what is under it, of 255
    /// (`set_see_through`): the window can still be read, and a mark under
    /// it shows.
    const SEE_THROUGH_ALPHA: u8 = 140;

    /// Makes all of `window` see-through, or solid again.
    ///
    /// Needed while the pointer holds a window over a place it can land in:
    /// the window covers that place, and the mark that shows where it lands.
    ///
    /// Returns false when the system refuses: the window is as it was.
    pub(crate) fn set_see_through(window: &Window, is_see_through: bool) -> bool {
        let Some(hwnd) = hwnd_of(window) else { return false };
        // SAFETY: `hwnd` is this process's live window.
        unsafe {
            let style: isize = GetWindowLongPtrW(hwnd, GWL_EXSTYLE);
            if is_see_through {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style | WS_EX_LAYERED as isize);
                SetLayeredWindowAttributes(hwnd, 0, SEE_THROUGH_ALPHA, LWA_ALPHA) != 0
            } else {
                SetWindowLongPtrW(hwnd, GWL_EXSTYLE, style & !(WS_EX_LAYERED as isize));
                true
            }
        }
    }

    /// Has the mouse pass through `window` to what is under it, and the window
    /// come and go at once, with no fade. Called before it is shown.
    ///
    /// Needed for a window the loop moves with the mouse: the system would
    /// name that window as the one under the mouse, and a pane could be let go
    /// over nothing else.
    pub(crate) fn let_mouse_through(window: &Window) {
        use windows_sys::Win32::Graphics::Dwm::{DWMWA_TRANSITIONS_FORCEDISABLED, DwmSetWindowAttribute};

        if let Err(why) = window.set_cursor_hittest(false) {
            log::warn!("TURBODOT_WINDOW the mouse does not pass through a window: {why}");
        }
        let Some(hwnd) = hwnd_of(window) else { return };
        // Windows' BOOL: four bytes.
        let is_disabled: i32 = 1;
        // SAFETY: `hwnd` is this process's live window; `is_disabled` outlives
        // the call. The style above shows no window before its alpha is said.
        unsafe {
            SetLayeredWindowAttributes(hwnd, 0, 255, LWA_ALPHA);
            DwmSetWindowAttribute(hwnd, DWMWA_TRANSITIONS_FORCEDISABLED as u32, std::ptr::from_ref(&is_disabled).cast(), 4);
        }
    }

    /// Shows `window` over every other one with its corner at `corner` of the
    /// desktop and its inside `inside` large, and leaves the keyboard where it
    /// is.
    ///
    /// Needed in place of winit's calls: those give a window the keyboard as
    /// they show it, and the window the person drags from would lose Esc.
    ///
    /// WARNING: for a window with no title bar of the system's
    /// (`title_bar::take_title_bar_off`).
    pub(crate) fn show_over_all(window: &Window, corner: (i32, i32), inside: PhysicalSize<u32>) {
        let Some(hwnd) = hwnd_of(window) else { return };
        let (across, down): (i32, i32) = title_bar::frame_size(hwnd);
        // SAFETY: `hwnd` is this process's live window.
        unsafe { SetWindowPos(hwnd, HWND_TOPMOST, corner.0, corner.1, inside.width as i32 + across, inside.height as i32 + down, SWP_NOACTIVATE | SWP_SHOWWINDOW) };
    }

    /// Takes a window off the screen that `show_over_all` showed.
    pub(crate) fn hide(window: &Window) {
        if let Some(hwnd) = hwnd_of(window) {
            // SAFETY: `hwnd` is this process's live window.
            unsafe { ShowWindow(hwnd, SW_HIDE) };
        }
    }

    /// Whether `window` is see-through now (`set_see_through`), as the
    /// system says it.
    #[cfg(test)]
    pub(crate) fn is_see_through(window: &Window) -> bool {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetLayeredWindowAttributes;
        let Some(hwnd) = hwnd_of(window) else { return false };
        let (mut alpha, mut flags): (u8, u32) = (255, 0);
        // SAFETY: `hwnd` is this process's live window; `alpha` and `flags`
        // are ours.
        let is_layered: bool = unsafe { GetWindowLongPtrW(hwnd, GWL_EXSTYLE) & WS_EX_LAYERED as isize != 0 && GetLayeredWindowAttributes(hwnd, std::ptr::null_mut(), &mut alpha, &mut flags) != 0 };
        is_layered && flags & LWA_ALPHA != 0 && alpha < 255
    }

    /// Where the pointer is on the screen, in the screen's pixels.
    ///
    /// Needed for a window that opens under the pointer: the pointer may be
    /// held by any window of the program, and outside every one of them.
    ///
    /// Returns `None` when the system does not say.
    pub(crate) fn pointer_on_screen() -> Option<winit::dpi::PhysicalPosition<i32>> {
        let mut on_screen: POINT = POINT { x: 0, y: 0 };
        // SAFETY: `on_screen` is ours.
        (unsafe { GetCursorPos(&mut on_screen) } != 0).then_some(winit::dpi::PhysicalPosition::new(on_screen.x, on_screen.y))
    }

    /// Which of `windows` is under `on_screen`, a point of the screen in its
    /// pixels, with nothing over it there.
    ///
    /// Needed while the mouse drags a pane: the system sends the mouse to the
    /// window the drag began in, wherever it is.
    ///
    /// Returns the window's place in `windows`, and the point in it, in pixels
    /// from the top left corner of its inside. `None` over the desktop, and
    /// where another program's window lies over it.
    pub(crate) fn topmost_window_at(on_screen: winit::dpi::PhysicalPosition<i32>, windows: &[&Window]) -> Option<(usize, gogo_ui::PointPx)> {
        let mut inside: POINT = POINT { x: on_screen.x, y: on_screen.y };
        // SAFETY: the system names a window of any program there, or 0.
        let hwnd: isize = unsafe { GetAncestor(WindowFromPoint(inside), GA_ROOT) };
        let at: usize = windows.iter().position(|window| hwnd_of(window).is_some_and(|own| own == hwnd))?;
        // SAFETY: `hwnd` is this process's live window; `inside` is ours.
        (unsafe { ScreenToClient(hwnd, &mut inside) } != 0).then_some((at, gogo_ui::PointPx::new(inside.x as f32, inside.y as f32)))
    }

    /// Which of `windows` the pointer is over, of those that lie under
    /// window `over` on the screen: the one nearest to the person.
    ///
    /// Needed when the person lets go of a window the pointer held: `over`
    /// is that window, and the pointer is in it.
    ///
    /// Gotcha: another program's window between `over` and a window of
    /// `windows` does not count: the window behind it is found.
    ///
    /// Returns the window's place in `windows`, and where the pointer is in
    /// it, in pixels from the top left corner of its inside. `None` when
    /// the pointer is over none, or the system does not say.
    pub(crate) fn window_under_pointer(over: &Window, windows: &[&Window]) -> Option<(usize, gogo_ui::PointPx)> {
        let mut on_screen: POINT = POINT { x: 0, y: 0 };
        // SAFETY: `on_screen` is ours.
        if unsafe { GetCursorPos(&mut on_screen) } == 0 {
            return None;
        }
        let handles: Vec<Option<isize>> = windows.iter().map(|window| hwnd_of(window)).collect();
        // SAFETY: `over` is this process's live window.
        let mut hwnd: isize = unsafe { GetWindow(hwnd_of(over)?, GW_HWNDNEXT) };
        while hwnd != 0 {
            if let Some(at) = handles.iter().position(|of| *of == Some(hwnd)) {
                let mut inside: POINT = on_screen;
                let mut room: RECT = RECT { left: 0, top: 0, right: 0, bottom: 0 };
                // SAFETY: `hwnd` is this process's live window; `inside` and
                // `room` are ours.
                let is_under: bool = unsafe { IsIconic(hwnd) == 0 && ScreenToClient(hwnd, &mut inside) != 0 && GetClientRect(hwnd, &mut room) != 0 };
                if is_under && (0..room.right).contains(&inside.x) && (0..room.bottom).contains(&inside.y) {
                    return Some((at, gogo_ui::PointPx::new(inside.x as f32, inside.y as f32)));
                }
            }
            // SAFETY: `hwnd` is a window the system just named.
            hwnd = unsafe { GetWindow(hwnd, GW_HWNDNEXT) };
        }
        None
    }

    /// The screen `hwnd` is on, whole, and what of it the taskbar leaves.
    fn screen_of(hwnd: isize) -> Option<(RECT, RECT)> {
        // SAFETY: all zeros is a valid MONITORINFO.
        let mut info: MONITORINFO = unsafe { std::mem::zeroed() };
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        // SAFETY: `hwnd` is this process's live window; `info` is ours.
        let is_known: bool = unsafe { GetMonitorInfoW(MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST), &mut info) } != 0;
        is_known.then_some((info.rcMonitor, info.rcWork))
    }

    /// What the window's frame adds across and down. Across it is two
    /// edges; down, two edges and the title bar, or the lower edge alone where
    /// a page draws the title bar (`title_bar`).
    fn frame_of(window: &Window) -> (i32, i32) {
        if let Some(hwnd) = hwnd_of(window)
            && title_bar::is_on(hwnd)
        {
            return title_bar::frame_size(hwnd);
        }
        // The frame of a maximized window is the same: the OS puts its
        // edges past the screen's.
        let (outer, inner): (PhysicalSize<u32>, PhysicalSize<u32>) = (window.outer_size(), window.inner_size());
        (outer.width as i32 - inner.width as i32, outer.height as i32 - inner.height as i32)
    }

    /// The size and place a maximized or minimized window goes back to.
    pub(super) fn place_to_go_back_to(window: &Window) -> Option<WindowPlace> {
        let hwnd: isize = hwnd_of(window)?;
        // SAFETY: all zeros is a valid WINDOWPLACEMENT.
        let mut placement: WINDOWPLACEMENT = unsafe { std::mem::zeroed() };
        placement.length = std::mem::size_of::<WINDOWPLACEMENT>() as u32;
        // SAFETY: `hwnd` is this process's live window; `placement` is ours.
        if unsafe { GetWindowPlacement(hwnd, &mut placement) } == 0 {
            return None;
        }
        let rect: RECT = placement.rcNormalPosition;
        // Windows counts this rectangle from the corner the taskbar
        // leaves free, not from the screen's.
        let (screen, free): (RECT, RECT) = screen_of(hwnd)?;
        let is_minimized: bool = window.is_minimized() == Some(true);
        // A minimized window has no inside to measure the frame by.
        if is_minimized {
            return None;
        }
        let (frame_w, frame_h): (i32, i32) = frame_of(window);
        let size: LogicalSize<f64> = PhysicalSize::new(rect.right - rect.left - frame_w, rect.bottom - rect.top - frame_h).to_logical(window.scale_factor());
        let is_maximized: bool = window.is_maximized() || placement.flags & WPF_RESTORETOMAXIMIZED != 0;
        Some(WindowPlace { at_px: Some((rect.left + free.left - screen.left, rect.top + free.top - screen.top)), size_epx: (size.width, size.height), is_maximized })
    }

    /// The size inside `window`'s frame once it is maximized. `window` is
    /// not shown yet.
    ///
    /// Needed because the first picture is drawn before the window is
    /// shown: drawn at the smaller size, the window would open with a
    /// small page in a corner of it.
    ///
    /// Mechanism: a maximized window's edges lie past the screen's, so its
    /// inside is the free part of the screen less the title bar.
    pub(crate) fn maximized_size(window: &Window) -> Option<PhysicalSize<u32>> {
        let hwnd: isize = hwnd_of(window)?;
        let (_, free): (RECT, RECT) = screen_of(hwnd)?;
        let (frame_w, frame_h): (i32, i32) = frame_of(window);
        let title_bar: i32 = if title_bar::is_on(hwnd) { 0 } else { frame_h - frame_w };
        Some(PhysicalSize::new(u32::try_from(free.right - free.left).ok()?, u32::try_from(free.bottom - free.top - title_bar).ok()?))
    }

    /// Shows `window` maximized, in one call to Windows.
    ///
    /// Needed in place of winit's `set_maximized`, which shows a hidden
    /// window and hides it again, and hands the keyboard to another
    /// program as it does.
    ///
    /// WARNING: call `Window::set_visible(true)` right after: winit must
    /// know that the window is shown.
    pub(crate) fn show_maximized(window: &Window) {
        if let Some(hwnd) = hwnd_of(window) {
            // SAFETY: `hwnd` is this process's live window.
            unsafe { ShowWindow(hwnd, SW_SHOWMAXIMIZED) };
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: ScreenArea = ScreenArea { x: 0.0, y: 0.0, w: 2560.0, h: 1440.0, scale: 1.0 };
    /// At the main screen's left, at 150 %.
    const LEFT: ScreenArea = ScreenArea { x: -2880.0, y: 0.0, w: 2880.0, h: 1800.0, scale: 1.5 };

    fn place(x: i32, y: i32, w: f64, h: f64) -> WindowPlace {
        WindowPlace { at_px: Some((x, y)), size_epx: (w, h), is_maximized: false }
    }

    /// A place a screen shows is used as it is, one no screen shows any
    /// more is the OS's to pick, and no window is bigger than its screen.
    #[test]
    fn a_kept_place_is_one_a_screen_shows() {
        let on_the_left: WindowPlace = place(-2000, 100, 1100.0, 720.0);
        assert_eq!(on_the_left.on_screens(&[MAIN, LEFT]), Some(on_the_left));
        assert_eq!(on_the_left.on_screens(&[MAIN]), Some(WindowPlace { at_px: None, ..on_the_left }), "that screen is gone");
        // Half out at the right: its title bar can still be taken.
        let half_out: WindowPlace = place(2000, 900, 1100.0, 720.0);
        assert_eq!(half_out.on_screens(&[MAIN]), Some(half_out));
        // Its title bar above the screen, or a sliver of it in view.
        for out in [place(100, -60, 1100.0, 720.0), place(2500, 100, 1100.0, 720.0)] {
            assert_eq!(out.on_screens(&[MAIN]).and_then(|place| place.at_px), None, "{out:?}");
        }
        assert_eq!(place(-2880, 0, 4000.0, 4000.0).on_screens(&[MAIN, LEFT]), Some(place(-2880, 0, 1920.0, 1200.0)));
        for broken in [place(0, 0, 0.0, 700.0), place(0, 0, f64::NAN, 700.0)] {
            assert_eq!(broken.on_screens(&[MAIN]), None);
        }
    }

    /// A folder with no file, and a file that holds something else: no
    /// place is kept.
    #[test]
    fn a_missing_or_broken_file_keeps_no_place() {
        let folder: PathBuf = std::env::temp_dir().join(format!("turbodot_window_place_{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        assert_eq!(KeptWindowPlace::read(&folder).now, None);
        std::fs::write(folder.join(FILE_NAME), "{\"at_px\":[1,").expect("the file is written");
        assert_eq!(KeptWindowPlace::read(&folder).now, None);
        let kept: WindowPlace = WindowPlace { is_maximized: true, ..place(-5, 7, 900.5, 600.0) };
        std::fs::write(folder.join(FILE_NAME), serde_json::to_string(&kept).expect("plain fields")).expect("the file is written");
        assert_eq!(KeptWindowPlace::read(&folder).now, Some(kept));
        let _ = std::fs::remove_dir_all(&folder);
    }
}
