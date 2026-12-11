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
//! (`show_with_picture`). Later pictures are copied in as they are drawn
//! (`copy_picture`).
//!
//! Windows erases a window some 20 ms AFTER it puts it on screen, inside
//! the one call that shows it: it gives the window the keyboard in
//! between. A window is white until it is erased. So the window is shown
//! cloaked, which keeps it off the screen (`cloak`); this file's
//! procedure copies the picture or the color in at the first message
//! that finds the window ready for drawing, 2 ms into the call, and takes
//! the cloak off there.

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

/// Keeps `window` off the screen while it is shown, until its first
/// picture (`show_with_picture`) or its color (`fill`) is copied into
/// it.
///
/// Needed because a window is on screen from the start of the call
/// that shows it and is erased some 20 ms later inside that call: for
/// those 20 ms it is white. A cloaked window is shown, takes the
/// keyboard and is drawn into as any other; only the screen does not
/// have it.
///
/// The window's procedure takes the cloak off, at the first message
/// that finds the window ready for drawing.
///
/// WARNING: call it BEFORE the window is shown and after `fill` and
/// `show_with_picture`, and call `uncloak` right after the window is
/// shown: a window left cloaked is never seen.
///
/// Returns false when Windows refused: the window then shows as an
/// uncloaked one does.
#[cfg(target_os = "windows")]
pub(crate) fn cloak(window: &Window) -> bool {
    let Some(hwnd) = hwnd_of(window) else { return false };
    if !set_cloaked(hwnd, true) {
        return false;
    }
    if let Ok(mut shown) = SHOWN_PICTURES.lock() {
        // A window that shows its color alone: the procedure goes in
        // for the cloak's sake.
        if shown.is_none() && put_procedure_in(hwnd) {
            *shown = Some(ShownPictures { first: None, is_showing_pictures: false, is_cloaked: false, uncloaked_at: None });
        }
        if let Some(shown) = shown.as_mut() {
            shown.is_cloaked = true;
        }
    }
    true
}

/// Takes the cloak off `window`, if the window's procedure has not yet:
/// the window is on screen with what was copied into it.
///
/// Needed for a window whose procedure found no moment to draw in, or
/// took no procedure: its erase, inside the call that showed it, has
/// put its color or its picture in by now.
///
/// Returns the moment the cloak came off: the window is on screen from
/// then.
#[cfg(target_os = "windows")]
pub(crate) fn uncloak(window: &Window) -> std::time::Instant {
    use windows_sys::Win32::Graphics::Gdi::GdiFlush;

    if let Ok(mut shown) = SHOWN_PICTURES.lock() {
        if let Some(shown) = shown.as_mut() {
            shown.is_cloaked = false;
            if let Some(at) = shown.uncloaked_at {
                return at;
            }
        }
    }
    // What the erase copied in may still wait in this thread's batch of
    // drawing calls.
    // SAFETY: takes nothing of ours.
    unsafe { GdiFlush() };
    if let Some(hwnd) = hwnd_of(window) {
        set_cloaked(hwnd, false);
    }
    std::time::Instant::now()
}

/// Sets Windows' cloak on `hwnd` or takes it off.
///
/// Returns false when Windows refused.
#[cfg(target_os = "windows")]
fn set_cloaked(hwnd: isize, is_cloaked: bool) -> bool {
    use windows_sys::Win32::Graphics::Dwm::{DWMWA_CLOAK, DwmSetWindowAttribute};

    // Windows' BOOL: four bytes.
    let value: i32 = i32::from(is_cloaked);
    // SAFETY: `hwnd` is this process's live window; `value` is the four
    // bytes the attribute takes and outlives the call.
    let result: i32 = unsafe { DwmSetWindowAttribute(hwnd, DWMWA_CLOAK as u32, std::ptr::from_ref(&value).cast(), 4) };
    result >= 0
}

/// What the window's procedure does from the window's showing until the
/// GPU's first frame.
#[cfg(target_os = "windows")]
struct ShownPictures {
    /// The picture an erase copies in: the first one, from
    /// `show_with_picture` until `first_picture_is_shown`. Rows from the
    /// top; blue, green, red and one more byte a pixel.
    first: Option<(Vec<u8>, i32, i32)>,
    /// CPU-drawn pictures are shown: an erase must not put the class's
    /// color over them. False for a window that shows its color alone,
    /// whose erase is Windows' own.
    is_showing_pictures: bool,
    /// The window is cloaked, with nothing copied into it yet.
    is_cloaked: bool,
    /// When the window's procedure took the cloak off.
    uncloaked_at: Option<std::time::Instant>,
}

/// One window a process: a TurboDot program has one.
#[cfg(target_os = "windows")]
static SHOWN_PICTURES: std::sync::Mutex<Option<ShownPictures>> = std::sync::Mutex::new(None);

/// winit's procedure while `picture_proc` is before it; 0 while it is
/// not.
///
/// Apart from `SHOWN_PICTURES` so that a message that comes while that
/// is held, from inside one of this file's own calls to Windows, still
/// finds its way to winit.
#[cfg(target_os = "windows")]
static PROC_BEFORE: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);

/// Puts `picture_proc` before the procedure `hwnd` has, once.
///
/// Returns false when Windows refused.
#[cfg(target_os = "windows")]
fn put_procedure_in(hwnd: isize) -> bool {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GWLP_WNDPROC, SetWindowLongPtrW};

    if PROC_BEFORE.load(Ordering::Relaxed) != 0 {
        return true;
    }
    // SAFETY: `hwnd` is this process's live window; `picture_proc` hands
    // every message it does not answer to the procedure that was there.
    let proc_before: isize = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, picture_proc as *const () as isize) };
    PROC_BEFORE.store(proc_before, Ordering::Relaxed);
    proc_before != 0
}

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
    let Some(hwnd) = hwnd_of(window) else { return false };
    if bgrx.len() != (width as usize) * (height as usize) * 4 {
        return false;
    }
    let Ok(mut shown) = SHOWN_PICTURES.lock() else { return false };
    if shown.is_some() || !put_procedure_in(hwnd) {
        return false;
    }
    *shown = Some(ShownPictures { first: Some((bgrx.to_vec(), width as i32, height as i32)), is_showing_pictures: true, is_cloaked: false, uncloaked_at: None });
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
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::UI::WindowsAndMessaging::{GWLP_WNDPROC, SetWindowLongPtrW};

    if let Ok(mut shown) = SHOWN_PICTURES.lock() {
        *shown = None;
    }
    let proc_before: isize = PROC_BEFORE.swap(0, Ordering::Relaxed);
    if proc_before == 0 {
        return;
    }
    if let Some(hwnd) = hwnd_of(window) {
        // SAFETY: `proc_before` is the procedure this window had.
        unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, proc_before) };
    }
}

/// Copies a cloaked window's first picture, or else its class's color,
/// into `hwnd`, if the window is ready for drawing.
///
/// Needed because the erase that would copy it in comes 20 ms into the
/// call that shows the window; the window is ready 2 ms into it.
///
/// Returns true when it was copied in, false when the window is not
/// shown yet or no part of it can be drawn into.
///
/// SAFETY: `hwnd` must be a live window of this process.
#[cfg(target_os = "windows")]
unsafe fn copy_first_in(hwnd: isize, first: Option<&(Vec<u8>, i32, i32)>) -> bool {
    use windows_sys::Win32::Foundation::RECT;
    use windows_sys::Win32::Graphics::Gdi::{FillRect, GetClipBox, GetDC, NULLREGION, ReleaseDC};
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetClientRect, IsWindowVisible};

    // SAFETY: the caller's.
    if unsafe { IsWindowVisible(hwnd) } == 0 {
        return false;
    }
    // SAFETY: the caller's.
    let dc: isize = unsafe { GetDC(hwnd) };
    if dc == 0 {
        return false;
    }
    let mut rect: RECT = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // What of the window can be drawn into: nothing, before Windows has
    // made the window's place on the screen.
    // SAFETY: `dc` is live, `rect` is ours.
    let can_draw: bool = unsafe { GetClipBox(dc, &mut rect) } > NULLREGION;
    if can_draw {
        match first {
            // SAFETY: `dc` is the window's; the picture is `width * height` pixels.
            Some((bgrx, width, height)) => unsafe { copy_to_dc(dc, bgrx, *width, *height) },
            None => {
                // SAFETY: the caller's.
                let brush: isize = unsafe { class_brush(hwnd) };
                // SAFETY: the caller's; `rect` is ours.
                if brush != 0 && unsafe { GetClientRect(hwnd, &mut rect) } != 0 {
                    // SAFETY: `dc` and `brush` are live.
                    unsafe { FillRect(dc, &rect, brush) };
                }
            }
        }
    }
    // SAFETY: `dc` came from `GetDC(hwnd)` above.
    unsafe { ReleaseDC(hwnd, dc) };
    can_draw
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

/// The window's procedure from its showing until the GPU's first frame.
///
/// While the window is cloaked, the first message that finds it ready
/// for drawing copies its first picture or its color in and takes the
/// cloak off. While CPU-drawn pictures are shown, an erase copies the
/// first picture in, or leaves the window as it is once that picture is
/// shown. Every other message, and a color-alone window's erase, goes to
/// winit's procedure.
#[cfg(target_os = "windows")]
unsafe extern "system" fn picture_proc(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> isize {
    use std::sync::atomic::Ordering;
    use windows_sys::Win32::Graphics::Gdi::GdiFlush;
    use windows_sys::Win32::UI::WindowsAndMessaging::{CallWindowProcW, DefWindowProcW, WM_ERASEBKGND, WNDPROC};

    // Not taken by a message that comes from inside one of the calls
    // below: that one goes on to winit.
    if let Ok(mut shown) = SHOWN_PICTURES.try_lock() {
        if let Some(shown) = shown.as_mut() {
            // SAFETY: `hwnd` is the live window this message is for.
            if shown.is_cloaked && unsafe { copy_first_in(hwnd, shown.first.as_ref()) } {
                shown.is_cloaked = false;
                // SAFETY: takes nothing of ours.
                unsafe { GdiFlush() };
                set_cloaked(hwnd, false);
                shown.uncloaked_at = Some(std::time::Instant::now());
            }
            if message == WM_ERASEBKGND && shown.is_showing_pictures {
                if let Some((bgrx, width, height)) = shown.first.as_ref() {
                    // SAFETY: `wparam` is the device context Windows
                    // erases with; the picture is `width * height` pixels.
                    unsafe { copy_to_dc(wparam as isize, bgrx, *width, *height) };
                }
                // "Erased": Windows must not put the class's color over
                // a picture.
                return 1;
            }
        }
    }
    let proc_before: isize = PROC_BEFORE.load(Ordering::Relaxed);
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

/// Sets the color `surface`'s swapchain shows where its last frame does
/// not cover the window.
///
/// Needed while a window is resized: turbodot-wgpu makes a window's
/// Direct3D 12 swapchain unscaled, so the last frame keeps its size
/// until the next one, and the strip a growing window uncovers would be
/// black for that time.
///
/// Does nothing on another backend than Direct3D 12, and before the
/// surface's first configure: there is no swapchain yet.
///
/// The color shows with the next frame presented.
#[cfg(target_os = "windows")]
pub(crate) fn color_behind_frames(surface: &wgpu::Surface<'static>, rgb: [u8; 3]) {
    use windows::Win32::Graphics::Dxgi::DXGI_RGBA;

    // SAFETY: the swapchain is told a color and nothing else: no
    // resource of wgpu's is destroyed or put in a state wgpu does not
    // know.
    let Some(dx12_surface) = (unsafe { surface.as_hal::<wgpu::hal::api::Dx12>() }) else { return };
    let Some(swapchain) = dx12_surface.swap_chain() else { return };
    let [r, g, b]: [f32; 3] = rgb.map(|part: u8| f32::from(part) / 255.0);
    let color = DXGI_RGBA { r, g, b, a: 1.0 };
    // SAFETY: `swapchain` is wgpu's live swapchain, and `color` lives
    // through the call.
    if let Err(e) = unsafe { swapchain.SetBackgroundColor(&color) } {
        log::warn!("TURBODOT_SURFACE the swapchain's background color was refused: {e}");
    }
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn color_behind_frames(_surface: &wgpu::Surface<'static>, _rgb: [u8; 3]) {}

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

/// The brush of `hwnd`'s window class, 0 for none.
///
/// SAFETY: `hwnd` must be a live window of this process.
#[cfg(target_os = "windows")]
unsafe fn class_brush(hwnd: isize) -> isize {
    use windows_sys::Win32::UI::WindowsAndMessaging::GCLP_HBRBACKGROUND;

    #[cfg(target_pointer_width = "64")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetClassLongPtrW;
        // SAFETY: the caller's.
        unsafe { GetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND) as isize }
    }
    #[cfg(target_pointer_width = "32")]
    {
        use windows_sys::Win32::UI::WindowsAndMessaging::GetClassLongW;
        // SAFETY: the caller's.
        unsafe { GetClassLongW(hwnd, GCLP_HBRBACKGROUND) as isize }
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
