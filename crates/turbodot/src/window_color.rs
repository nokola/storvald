//! The color a PC's window has before its first frame is drawn.
//!
//! Needed because the first frame comes some 400 ms after the window is
//! shown: a graphics card's driver alone takes 240 ms to make its
//! device. Until then the window showed nothing, a hole in the screen
//! where the program was to be.
//!
//! Windows only. On every other system `fill` and `stop_filling` do
//! nothing, and the window looks as it did.
//!
//! Mechanism: Windows erases a window with its class's brush while it
//! shows it. winit's window class has no brush, so nothing was erased;
//! `fill` gives the class one.

use winit::window::Window;

/// Has Windows erase `window` with `rgb`, from its first showing on.
///
/// WARNING: call it BEFORE the window is shown. Windows erases a window
/// as it shows it, on the same call, and not again until something
/// uncovers it.
///
/// Every window of winit's class in this process gets the color: a
/// TurboDot program has one.
#[cfg(target_os = "windows")]
pub(crate) fn fill(window: &Window, rgb: [u8; 3]) {
    use windows_sys::Win32::Graphics::Gdi::CreateSolidBrush;

    let Some(hwnd) = hwnd_of(window) else { return };
    // SAFETY: a color is any u32; the call owns nothing of ours.
    let brush: isize = unsafe { CreateSolidBrush(colorref(rgb)) };
    // SAFETY: `hwnd` is this process's live window, `brush` a brush or 0.
    let before: isize = unsafe { set_class_brush(hwnd, brush) };
    delete_brush(before);
}

/// Takes the erase color off `window` again and frees its brush.
///
/// Needed so a running program draws as it did before `fill` was
/// written: once the GPU presents frames, what Windows erases a window
/// with is either never seen (Direct3D 12) or would show for a moment
/// where a resize uncovers the window (OpenGL).
#[cfg(target_os = "windows")]
pub(crate) fn stop_filling(window: &Window) {
    let Some(hwnd) = hwnd_of(window) else { return };
    // SAFETY: `hwnd` is this process's live window; 0 is "no brush".
    let before: isize = unsafe { set_class_brush(hwnd, 0) };
    delete_brush(before);
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn fill(_window: &Window, _rgb: [u8; 3]) {}

#[cfg(not(target_os = "windows"))]
pub(crate) fn stop_filling(_window: &Window) {}

/// Windows' form of a color: red in the lowest byte.
#[cfg(any(target_os = "windows", test))]
fn colorref(rgb: [u8; 3]) -> u32 {
    u32::from(rgb[0]) | u32::from(rgb[1]) << 8 | u32::from(rgb[2]) << 16
}

/// The window's Windows handle; None when winit has none to give.
#[cfg(target_os = "windows")]
fn hwnd_of(window: &Window) -> Option<isize> {
    use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};

    match window.window_handle().ok()?.as_raw() {
        RawWindowHandle::Win32(handle) => Some(handle.hwnd.get()),
        _ => None,
    }
}

/// Sets the brush of `hwnd`'s window class.
///
/// Returns the brush the class had, 0 for none.
///
/// SAFETY: `hwnd` must be a live window of this process, `brush` a
/// brush handle or 0.
#[cfg(target_os = "windows")]
unsafe fn set_class_brush(hwnd: isize, brush: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::GCLP_HBRBACKGROUND;

    #[cfg(target_pointer_width = "64")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::SetClassLongPtrW;
        // SAFETY: the caller's.
        unsafe { SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, brush) as isize }
    }
    #[cfg(target_pointer_width = "32")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::SetClassLongW;
        // SAFETY: the caller's.
        unsafe { SetClassLongW(hwnd, GCLP_HBRBACKGROUND, brush as i32) as isize }
    }
}

/// Frees a brush `fill` made; 0 is no brush.
#[cfg(target_os = "windows")]
fn delete_brush(brush: isize) {
    use windows_sys::Win32::Graphics::Gdi::DeleteObject;

    if brush != 0 {
        // SAFETY: the class no longer names the brush, and nothing else
        // ever held it.
        unsafe { DeleteObject(brush) };
    }
}

#[cfg(test)]
mod tests {
    use super::colorref;

    /// Windows reads a color with red lowest; gogo writes it red first.
    #[test]
    fn a_color_goes_to_windows_with_red_in_the_lowest_byte() {
        assert_eq!(colorref([0x17, 0x18, 0x1C]), 0x001C_1817);
        assert_eq!(colorref([0xFF, 0x00, 0x00]), 0x0000_00FF);
    }
}
