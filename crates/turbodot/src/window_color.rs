//! The color a PC's window has before its first frame is drawn, and the
//! CPU-drawn pictures it shows until the GPU's first frame
//! (`DrawWith::CpuThenGpuOnWindows`).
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
//!
//! A CPU-drawn picture goes the same road: while pictures are shown the
//! window has a procedure of this file's before winit's own, which
//! answers Windows' erase by copying the first picture in
//! (`show_with_picture`). So the page is in the window from the moment
//! it is shown. Later pictures are copied in as they are drawn
//! (`copy_picture`).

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

/// What the window's procedure does while CPU-drawn pictures are shown.
#[cfg(target_os = "windows")]
struct ShownPictures {
    /// winit's procedure, which gets every message but the erase.
    proc_before: isize,
    /// The picture an erase copies in: the first one, from
    /// `show_with_picture` until `first_picture_is_shown`. Rows from the
    /// top; blue, green, red and one more byte a pixel.
    first: Option<(Vec<u8>, i32, i32)>,
}

/// One window a process: a TurboDot program has one.
#[cfg(target_os = "windows")]
static SHOWN_PICTURES: std::sync::Mutex<Option<ShownPictures>> = std::sync::Mutex::new(None);

/// Has `window` copy `bgrx` into itself when Windows erases it: a
/// picture of the window's own size (`width`, `height`), rows from the
/// top, blue, green, red and one more byte a pixel.
///
/// Needed because Windows erases a window inside the call that shows
/// it, before the loop gets a turn to draw: a picture copied in there is
/// on screen with the window.
///
/// WARNING: call it BEFORE the window is shown, and
/// `first_picture_is_shown` right after.
///
/// Copies the picture (7 MB for a window of 1650 by 1080).
///
/// Returns false when the window took no procedure: it keeps what `fill`
/// gave it.
#[cfg(target_os = "windows")]
pub(crate) fn show_with_picture(window: &Window, bgrx: &[u8], width: u32, height: u32) -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GWLP_WNDPROC, SetWindowLongPtrW};

    let Some(hwnd) = hwnd_of(window) else { return false };
    if bgrx.len() != (width as usize) * (height as usize) * 4 || SHOWN_PICTURES.lock().is_ok_and(|shown| shown.is_some()) {
        return false;
    }
    // SAFETY: `hwnd` is this process's live window; `picture_proc` hands
    // every message but the erase to the procedure that was there.
    let proc_before: isize = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, picture_proc as *const () as isize) };
    if proc_before == 0 {
        return false;
    }
    if let Ok(mut shown) = SHOWN_PICTURES.lock() {
        *shown = Some(ShownPictures { proc_before, first: Some((bgrx.to_vec(), width as i32, height as i32)) });
    }
    true
}

/// The window is shown: the first picture is in it, and its copy is
/// freed. An erase from here on copies nothing in and leaves the window
/// as it is, until the next `copy_picture`.
#[cfg(target_os = "windows")]
pub(crate) fn first_picture_is_shown() {
    if let Ok(mut shown) = SHOWN_PICTURES.lock() {
        if let Some(shown) = shown.as_mut() {
            shown.first = None;
        }
    }
}

/// Copies a picture into `window` now (`bgrx` as in
/// `show_with_picture`).
#[cfg(target_os = "windows")]
pub(crate) fn copy_picture(window: &Window, bgrx: &[u8], width: u32, height: u32) {
    use windows_sys::Win32::Graphics::Gdi::{GetDC, ReleaseDC};

    let Some(hwnd) = hwnd_of(window) else { return };
    if bgrx.len() != (width as usize) * (height as usize) * 4 {
        return;
    }
    // SAFETY: `hwnd` is this process's live window.
    let dc: isize = unsafe { GetDC(hwnd) };
    if dc == 0 {
        return;
    }
    // SAFETY: `dc` is the window's, `bgrx` holds `width * height` pixels.
    unsafe { copy_to_dc(dc, bgrx, width as i32, height as i32) };
    // SAFETY: `dc` came from `GetDC(hwnd)` above.
    unsafe { ReleaseDC(hwnd, dc) };
}

/// The window's own procedure is winit's again. Called when the GPU's
/// first frame is on screen.
///
/// Needed because a GPU frame is not something an erase may leave half
/// done: from here on Windows erases the window as it did before.
#[cfg(target_os = "windows")]
pub(crate) fn stop_showing_pictures(window: &Window) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GWLP_WNDPROC, SetWindowLongPtrW};

    let Some(shown) = SHOWN_PICTURES.lock().ok().and_then(|mut shown| shown.take()) else { return };
    if let Some(hwnd) = hwnd_of(window) {
        // SAFETY: `proc_before` is the procedure this window had.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, shown.proc_before) };
    }
}

/// Copies `bgrx` to the top left of `dc`.
///
/// SAFETY: `dc` must be a live device context, `bgrx` `width * height`
/// pixels of four bytes.
#[cfg(target_os = "windows")]
unsafe fn copy_to_dc(dc: isize, bgrx: &[u8], width: i32, height: i32) {
    use windows_sys::Win32::Graphics::Gdi::{BI_RGB, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, SetDIBitsToDevice};

    // SAFETY: all zeros is a valid BITMAPINFO.
    let mut info: BITMAPINFO = unsafe { std::mem::zeroed() };
    info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = width;
    // Negative: the rows come from the top.
    info.bmiHeader.biHeight = -height;
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    info.bmiHeader.biCompression = BI_RGB as u32;
    // SAFETY: the caller's.
    unsafe { SetDIBitsToDevice(dc, 0, 0, width as u32, height as u32, 0, 0, 0, height as u32, bgrx.as_ptr().cast(), &info, DIB_RGB_COLORS) };
}

/// The window's procedure while CPU-drawn pictures are shown: an erase
/// copies the first picture in, or leaves the window as it is once that
/// picture is shown; every other message goes to winit's procedure.
#[cfg(target_os = "windows")]
unsafe extern "system" fn picture_proc(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::{CallWindowProcW, DefWindowProcW, WM_ERASEBKGND, WNDPROC};

    let mut proc_before: isize = 0;
    if let Ok(shown) = SHOWN_PICTURES.lock() {
        if let Some(shown) = shown.as_ref() {
            if message == WM_ERASEBKGND {
                if let Some((bgrx, width, height)) = shown.first.as_ref() {
                    // SAFETY: `wparam` is the device context Windows
                    // erases with; the picture is `width * height` pixels.
                    unsafe { copy_to_dc(wparam as isize, bgrx, *width, *height) };
                }
                // "Erased": Windows must not put the class's color over
                // a picture.
                return 1;
            }
            proc_before = shown.proc_before;
        }
    }
    if proc_before == 0 {
        // SAFETY: the message as it came.
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    }
    // SAFETY: `proc_before` is the procedure Windows handed out for this
    // window when ours went in.
    let winit_proc: WNDPROC = unsafe { std::mem::transmute::<isize, WNDPROC>(proc_before) };
    // SAFETY: the message as it came, to the procedure it was meant for.
    unsafe { CallWindowProcW(winit_proc, hwnd, message, wparam, lparam) }
}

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
