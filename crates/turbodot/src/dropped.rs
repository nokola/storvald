//! Where the mouse is as files are dropped on the window.
//!
//! Needed because winit says which files were dropped and not where, and says
//! nothing of the mouse while something is dragged over the window.

use gogo_ui::PointPx;
use winit::window::Window;

/// Where the mouse is now in `window`, from its page's top left corner.
///
/// Returns `None` where the system is not asked: every one but Windows.
#[cfg(windows)]
pub(crate) fn mouse_in(window: &Window) -> Option<PointPx> {
    use windows_sys::Win32::Foundation::POINT;
    use windows_sys::Win32::Graphics::Gdi::ScreenToClient;
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let hwnd: isize = crate::window_color::hwnd_of(window)?;
    let mut at: POINT = POINT { x: 0, y: 0 };
    // SAFETY: a live window, and `at` is ours.
    let is_known: bool = unsafe { GetCursorPos(&mut at) != 0 && ScreenToClient(hwnd, &mut at) != 0 };
    is_known.then(|| PointPx::new(at.x as f32, at.y as f32))
}

#[cfg(not(windows))]
pub(crate) fn mouse_in(_window: &Window) -> Option<PointPx> {
    None
}
