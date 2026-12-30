//! A window with no title bar of Windows' own: its page fills it to the top,
//! and what of the page is the title bar (`title_bar`) Windows takes for one.
//!
//! Needed as a procedure before winit's: winit knows a window with a title
//! bar, and one with no frame at all, which has no edges to resize it by
//! outside of its page and no shadow.
//!
//! Mechanism: the window keeps the style of one with a title bar, so Windows
//! snaps it, shows its animations, draws its shadow and resizes it at its
//! left, right and lower edge as any other. The procedure gives the title
//! bar's room to the page (`WM_NCCALCSIZE`), and says what lies under the
//! mouse (`WM_NCHITTEST`). "Title bar" for the free room has Windows move the
//! window, snap it and take a double click, with the mouse, a finger or a pen.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicIsize, Ordering};

use gogo_ui::{PointPx, PxPerEpx};
use windows_sys::Win32::Foundation::{POINT, RECT};
use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MONITOR_DEFAULTTONEAREST, MONITORINFO, MonitorFromRect, RDW_INTERNALPAINT, RedrawWindow, ScreenToClient};
use windows_sys::Win32::UI::Controls::WM_MOUSELEAVE;
use windows_sys::Win32::UI::HiDpi::{AdjustWindowRectExForDpi, GetDpiForWindow};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TME_NONCLIENT, TRACKMOUSEEVENT, TrackMouseEvent};
use windows_sys::Win32::UI::Shell::{ABE_BOTTOM, ABE_LEFT, ABE_RIGHT, ABE_TOP, ABM_GETAUTOHIDEBAREX, APPBARDATA, SHAppBarMessage};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CallWindowProcW, DefWindowProcW, EnableMenuItem, GWL_EXSTYLE, GWL_STYLE, GWLP_WNDPROC, GetClientRect, GetSystemMenu, GetWindowLongPtrW, GetWindowLongW, HTCAPTION, HTCLIENT, HTMAXBUTTON, HTTOP, HTTOPLEFT, HTTOPRIGHT, IsIconic, IsZoomed, MF_BYCOMMAND, MF_ENABLED, MF_GRAYED, NCCALCSIZE_PARAMS, PostMessageW, SC_CLOSE, SC_MAXIMIZE, SC_MOVE, SC_RESTORE, SC_SIZE,
    SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SetMenuDefaultItem, SetWindowLongPtrW, SetWindowPos, TPM_RETURNCMD, TrackPopupMenu, WINDOWPOS, WM_DPICHANGED, WM_EXITMENULOOP, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOVING, WM_NCCALCSIZE, WM_NCHITTEST, WM_NCLBUTTONDBLCLK, WM_NCLBUTTONDOWN, WM_NCLBUTTONUP, WM_NCMOUSELEAVE, WM_NCMOUSEMOVE,
    WM_NCRBUTTONUP, WM_SYSCOMMAND, WM_WINDOWPOSCHANGING, WNDPROC, WS_THICKFRAME,
};
use winit::dpi::PhysicalSize;
use winit::window::Window;

use super::{TitleBarPart, TitleBarPlace};
use crate::Program;
use crate::window_color::hwnd_of;

/// How far into the page the window's upper edge is taken to resize it, in px
/// at 100 %. The other three edges are taken outside of the page.
///
/// Less than Windows' own 8: the tabs and the window's buttons start there.
const TOP_EDGE: i32 = 5;

/// How far from a corner the upper edge resizes the window both ways, in px at
/// 100 %.
const CORNER: i32 = 16;

/// What a window as large as its screen leaves free where a taskbar hides, in
/// px: the mouse brings the taskbar out there.
const HIDDEN_TASKBAR: i32 = 2;

/// The procedure the windows had: winit gives all of its windows the same
/// one. 0 while every window has Windows' title bar.
///
/// WARNING: ONE for every window. A window that has another procedure when
/// its title bar is taken off keeps Windows' title bar
/// (`take_title_bar_off`).
static PROC_BEFORE: AtomicIsize = AtomicIsize::new(0);

/// Each window whose page draws its title bar: where that bar is, and how
/// many px an epx of it is.
static PLACES: Mutex<Vec<PlaceOfWindow>> = Mutex::new(Vec::new());

/// One window's title bar as its last frame laid it out.
struct PlaceOfWindow {
    hwnd: isize,
    place: TitleBarPlace,
    px_per_epx: PxPerEpx,
    /// The loop hears when the person lets go of the window after a move
    /// by its title bar (`say_when_let_go`).
    says_when_let_go: bool,
}

/// The window Windows moves right now because the person pressed the free
/// room of its title bar, when that window says when it is let go
/// (`say_when_let_go`); 0 for none.
static MOVED_BY_BAR: AtomicIsize = AtomicIsize::new(0);

/// Whether Windows moved `MOVED_BY_BAR` at all since the press: a click on
/// the bar moves nothing.
static DID_MOVE: AtomicBool = AtomicBool::new(false);

/// The window whose button that makes it as large as its screen the mouse is
/// on; 0 for none. Windows tells of it as of a button of its own, and the page
/// hears it as of any other.
static ON_MAXIMIZE_OF: AtomicIsize = AtomicIsize::new(0);

/// The window that comes to a screen of another scale right now; 0 for none.
static TOO_HIGH_WINDOW: AtomicIsize = AtomicIsize::new(0);

/// How much too high the size is that winit gives `TOO_HIGH_WINDOW`: it counts
/// Windows' title bar.
static TOO_HIGH: AtomicI32 = AtomicI32::new(0);

/// Whether the title bar of the window `hwnd` is its page's.
pub(crate) fn is_on(hwnd: isize) -> bool {
    PLACES.lock().is_ok_and(|places| places.iter().any(|of| of.hwnd == hwnd))
}

/// Forgets a window that closes.
pub(crate) fn forget(window: &Window) {
    let Some(hwnd) = hwnd_of(window) else { return };
    if let Ok(mut places) = PLACES.lock() {
        places.retain(|of| of.hwnd != hwnd);
    }
}

/// Takes the mouse off the button of `hwnd` that makes it as large as its
/// screen.
///
/// Returns whether it was on it.
fn take_off_maximize(hwnd: isize) -> bool {
    ON_MAXIMIZE_OF.compare_exchange(hwnd, 0, Ordering::Relaxed, Ordering::Relaxed).is_ok()
}

/// Takes Windows' title bar off `window`. The inside keeps its size, so the
/// window is lower by the title bar's height.
///
/// Called before the window is shown, and before `window_color` puts its own
/// procedure in: that one is taken out again, and leaves this one.
///
/// WARNING: also before anything else puts a procedure into the window (a
/// reader's, `WindowReader::new`). A window that has another procedure than
/// the windows before it had is refused: handed on to the one procedure
/// kept, its messages would reach a procedure that is not in this window, or
/// one that hands them back here without end.
///
/// Returns false when Windows refused, or the window was refused as above:
/// the window has its title bar.
pub(crate) fn take_title_bar_off(window: &Window) -> bool {
    let Some(hwnd) = hwnd_of(window) else { return false };
    let kept: isize = PROC_BEFORE.load(Ordering::Relaxed);
    // SAFETY: `hwnd` is this process's live window.
    if kept != 0 && unsafe { GetWindowLongPtrW(hwnd, GWLP_WNDPROC) } != kept {
        log::warn!("TURBODOT_TITLE_BAR window keeps the system's title bar: another procedure was put into it before its title bar was taken off");
        return false;
    }
    let inside: PhysicalSize<u32> = window.inner_size();
    // SAFETY: `hwnd` is this process's live window; `title_bar_proc` hands
    // every message it does not answer to the procedure that was there.
    let before: isize = unsafe { SetWindowLongPtrW(hwnd, GWLP_WNDPROC, title_bar_proc as *const () as isize) };
    if before == 0 {
        return false;
    }
    PROC_BEFORE.store(before, Ordering::Relaxed);
    if let Ok(mut places) = PLACES.lock() {
        places.push(PlaceOfWindow { hwnd, place: TitleBarPlace::default(), px_per_epx: PxPerEpx::ONE, says_when_let_go: false });
    }
    let (across, down): (i32, i32) = frame_size(hwnd);
    // SAFETY: `hwnd` is live. `FRAMECHANGED` has Windows ask for the page's
    // room anew.
    unsafe { SetWindowPos(hwnd, 0, 0, 0, inside.width as i32 + across, inside.height as i32 + down, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE) };
    true
}

/// What the frame of a window with a page's title bar adds to its page, across
/// and down, while it is not as large as its screen.
pub(crate) fn frame_size(hwnd: isize) -> (i32, i32) {
    // SAFETY: the caller's window.
    let frame: RECT = systems_frame(hwnd, unsafe { GetDpiForWindow(hwnd) });
    (frame.right - frame.left, frame.bottom)
}

/// Notes where the title bar is in `window`, the window of `program` whose
/// turn it is, as its last frame laid it out. Nothing for a window with
/// Windows' title bar.
///
/// Called at each frame. It allocates nothing once its lists have grown.
pub(crate) fn note_place<A: crate::App>(program: &Program<A>, window: &Window) {
    if PROC_BEFORE.load(Ordering::Relaxed) == 0 {
        return;
    }
    let Some(hwnd) = hwnd_of(window) else { return };
    let Ok(mut places) = PLACES.lock() else { return };
    let Some(of) = places.iter_mut().find(|of| of.hwnd == hwnd) else { return };
    program.read_title_bar_place(&mut of.place);
    of.px_per_epx = program.px_per_epx();
}

/// Notes where the title bar is that a Dock draws on the pane window which
/// `window` shows, the program's window `id`, as the last frame laid it out
/// (`Program::read_pane_window_title_bar_place`). `px_per_epx`: that
/// window's scale. Nothing for a window with Windows' title bar.
///
/// Called when the window gets a picture. It allocates nothing once its
/// lists have grown.
pub(crate) fn note_pane_window_place<A: crate::App>(program: &Program<A>, id: crate::WindowId, window: &Window, px_per_epx: PxPerEpx) {
    if PROC_BEFORE.load(Ordering::Relaxed) == 0 {
        return;
    }
    let Some(hwnd) = hwnd_of(window) else { return };
    let Ok(mut places) = PLACES.lock() else { return };
    let Some(of) = places.iter_mut().find(|of| of.hwnd == hwnd) else { return };
    program.read_pane_window_title_bar_place(id, &mut of.place);
    of.px_per_epx = px_per_epx;
}

/// From now on the loop hears when the person lets go of `window` after
/// Windows moved it by the free room of its title bar: winit says a lift
/// of the mouse's left button that no press came before, as it does for a
/// window it has Windows move itself (`Window::drag_window`).
///
/// Needed for a window that lands where it is let go, as a pane window
/// over its Dock: Windows moves a window inside one call, and tells nobody
/// when that is over.
///
/// WARNING: after `take_title_bar_off` said true for the window.
pub(crate) fn say_when_let_go(window: &Window) {
    let Some(hwnd) = hwnd_of(window) else { return };
    if let Ok(mut places) = PLACES.lock()
        && let Some(of) = places.iter_mut().find(|of| of.hwnd == hwnd)
    {
        of.says_when_let_go = true;
    }
}

/// Whether Windows moves `window` right now because the person pressed the
/// free room of its title bar, for a window that says when it is let go
/// (`say_when_let_go`).
pub(crate) fn is_moved_by_its_bar(window: &Window) -> bool {
    hwnd_of(window).is_some_and(|hwnd| MOVED_BY_BAR.load(Ordering::Relaxed) == hwnd)
}

/// What Windows is told lies at `at`, a point of the inside of `window` in
/// px: the answer of the window's own procedure to Windows' question.
#[cfg(test)]
pub(crate) fn part_told_at(window: &Window, at: (i32, i32)) -> Option<TitleBarPart> {
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::SendMessageW;
    let hwnd: isize = hwnd_of(window)?;
    let mut point: POINT = POINT { x: at.0, y: at.1 };
    // SAFETY: this process's live window; `point` is ours.
    unsafe { ClientToScreen(hwnd, &mut point) };
    let on_screen: isize = (u32::from(point.x as i16 as u16) | u32::from(point.y as i16 as u16) << 16) as isize;
    // SAFETY: as above; the message holds no pointer.
    match unsafe { SendMessageW(hwnd, WM_NCHITTEST, 0, on_screen) } as u32 {
        HTCAPTION => Some(TitleBarPart::MovesWindow),
        HTMAXBUTTON => Some(TitleBarPart::Maximize),
        _ => None,
    }
}

/// Has `window` count as moved by Windows by its title bar, or no longer:
/// a test has no person who presses that bar.
#[cfg(test)]
pub(crate) fn count_as_moved_by_its_bar(window: &Window, is_moved: bool) {
    MOVED_BY_BAR.store(if is_moved { hwnd_of(window).unwrap_or(0) } else { 0 }, Ordering::Relaxed);
}

/// Whether the window `hwnd` says when it is let go (`say_when_let_go`).
/// False while a frame notes the places: never waited for.
fn says_when_let_go(hwnd: isize) -> bool {
    PLACES.try_lock().is_ok_and(|places| places.iter().any(|of| of.hwnd == hwnd && of.says_when_let_go))
}

/// What Windows puts around the inside of a window with a title bar, at `dpi`:
/// its left and top are below zero. The top is the title bar with the edge over
/// it, the other three an edge each.
fn systems_frame(hwnd: isize, dpi: u32) -> RECT {
    let mut frame: RECT = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: the caller's window; `frame` is ours.
    unsafe { AdjustWindowRectExForDpi(&mut frame, GetWindowLongW(hwnd, GWL_STYLE) as u32, 0, GetWindowLongW(hwnd, GWL_EXSTYLE) as u32, dpi) };
    frame
}

/// The procedure of a window whose page draws its title bar. What it does not
/// answer goes to the procedure that was there.
unsafe extern "system" fn title_bar_proc(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> isize {
    // SAFETY: the message as it came, or one made from it, for this window.
    let hand_on = |message: u32, wparam: usize, lparam: isize| unsafe { call_before(hwnd, message, wparam, lparam) };
    match message {
        WM_NCCALCSIZE if wparam != 0 => {
            // SAFETY: what Windows sends with this message.
            let top: i32 = unsafe { (*(lparam as *const NCCALCSIZE_PARAMS)).rgrc[0].top };
            let answer: isize = hand_on(message, wparam, lparam);
            // A minimized window has no inside.
            // SAFETY: `hwnd` is the live window this message is for, and
            // `lparam` is as above.
            if unsafe { IsIconic(hwnd) } == 0 {
                unsafe { give_the_title_bars_room(hwnd, top, &mut (*(lparam as *mut NCCALCSIZE_PARAMS)).rgrc[0]) };
            }
            answer
        }
        WM_NCHITTEST => {
            let answer: isize = hand_on(message, wparam, lparam);
            if answer == HTCLIENT as isize { hit(hwnd, point_of(lparam)) as isize } else { answer }
        }
        // The button that makes the window as large as its screen is Windows'
        // for as long as the mouse is on it: the page hears of the mouse here.
        WM_NCMOUSEMOVE if wparam == HTMAXBUTTON as usize => {
            let was_on_it: bool = ON_MAXIMIZE_OF.swap(hwnd, Ordering::Relaxed) == hwnd;
            let answer: isize = hand_on(WM_MOUSEMOVE, 0, in_page(hwnd, lparam));
            // After winit's own ask, which is for the page: the last ask is
            // the one Windows answers.
            if !was_on_it {
                track_leaving(hwnd, TME_LEAVE | TME_NONCLIENT);
            }
            answer
        }
        WM_NCLBUTTONDOWN | WM_NCLBUTTONDBLCLK if wparam == HTMAXBUTTON as usize => hand_on(WM_LBUTTONDOWN, 0, in_page(hwnd, lparam)),
        WM_NCLBUTTONUP if wparam == HTMAXBUTTON as usize => hand_on(WM_LBUTTONUP, 0, in_page(hwnd, lparam)),
        WM_NCMOUSEMOVE | WM_NCMOUSELEAVE if take_off_maximize(hwnd) => {
            hand_on(WM_MOUSELEAVE, 0, 0);
            hand_on(message, wparam, lparam)
        }
        // winit asks to hear when the mouse leaves the page, and Windows says
        // at once that it has: that button is none of the page's to it.
        WM_MOUSELEAVE if ON_MAXIMIZE_OF.load(Ordering::Relaxed) == hwnd => 0,
        WM_MOUSEMOVE => {
            if take_off_maximize(hwnd) {
                track_leaving(hwnd, TME_LEAVE);
            }
            hand_on(message, wparam, lparam)
        }
        // A press on the free room of the bar: Windows moves the window
        // inside this call, and comes back when the person lets go.
        WM_NCLBUTTONDOWN if wparam == HTCAPTION as usize && says_when_let_go(hwnd) => {
            DID_MOVE.store(false, Ordering::Relaxed);
            MOVED_BY_BAR.store(hwnd, Ordering::Relaxed);
            let answer: isize = hand_on(message, wparam, lparam);
            MOVED_BY_BAR.store(0, Ordering::Relaxed);
            if DID_MOVE.swap(false, Ordering::Relaxed) {
                // SAFETY: the live window this message was for. winit
                // makes the lift of a button from it.
                unsafe { PostMessageW(hwnd, WM_LBUTTONUP, 0, 0) };
            }
            answer
        }
        WM_MOVING if MOVED_BY_BAR.load(Ordering::Relaxed) == hwnd => {
            DID_MOVE.store(true, Ordering::Relaxed);
            hand_on(message, wparam, lparam)
        }
        WM_NCRBUTTONUP if wparam == HTCAPTION as usize => {
            show_window_menu(hwnd, point_of(lparam));
            0
        }
        // Windows drops the window's ask for a paint as a menu of the window
        // closes: asked again, the page goes on moving while the window is
        // moved with the keys ("Move" in that menu). The loop asks again too,
        // but only once the move is over (`Loop::ask_again_for_a_lost_frame`).
        WM_EXITMENULOOP => {
            let answer: isize = hand_on(message, wparam, lparam);
            // SAFETY: the live window this message is for.
            unsafe { RedrawWindow(hwnd, std::ptr::null(), 0, RDW_INTERNALPAINT) };
            answer
        }
        WM_DPICHANGED => {
            TOO_HIGH.store(-systems_frame(hwnd, (wparam & 0xFFFF) as u32).top, Ordering::Relaxed);
            TOO_HIGH_WINDOW.store(hwnd, Ordering::Relaxed);
            let answer: isize = hand_on(message, wparam, lparam);
            TOO_HIGH_WINDOW.store(0, Ordering::Relaxed);
            answer
        }
        WM_WINDOWPOSCHANGING => {
            // SAFETY: what Windows sends with this message.
            let pos: &mut WINDOWPOS = unsafe { &mut *(lparam as *mut WINDOWPOS) };
            if pos.flags & SWP_NOSIZE == 0 && TOO_HIGH_WINDOW.load(Ordering::Relaxed) == hwnd {
                pos.cy -= TOO_HIGH.load(Ordering::Relaxed);
            }
            hand_on(message, wparam, lparam)
        }
        _ => hand_on(message, wparam, lparam),
    }
}

/// Hands a message to the procedure the window had.
///
/// SAFETY: `hwnd` must be the live window, the rest a message as Windows sends
/// it.
unsafe fn call_before(hwnd: isize, message: u32, wparam: usize, lparam: isize) -> isize {
    let before: isize = PROC_BEFORE.load(Ordering::Relaxed);
    if before == 0 {
        // SAFETY: the caller's.
        return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
    }
    // SAFETY: `before` is the procedure Windows handed out for this window
    // when ours went in.
    let before: WNDPROC = unsafe { std::mem::transmute::<isize, WNDPROC>(before) };
    // SAFETY: the caller's.
    unsafe { CallWindowProcW(before, hwnd, message, wparam, lparam) }
}

/// Gives the page the title bar's room: `inside` is what Windows leaves the
/// page under a title bar, `top` the window's upper edge.
///
/// A window as large as its screen has its edges past the screen's: its page
/// starts an edge lower, at the screen's top.
fn give_the_title_bars_room(hwnd: isize, top: i32, inside: &mut RECT) {
    inside.top = top;
    // SAFETY: the live window this message is for.
    if unsafe { IsZoomed(hwnd) } == 0 {
        return;
    }
    // SAFETY: as above.
    inside.top -= systems_frame(hwnd, unsafe { GetDpiForWindow(hwnd) }).left;
    // SAFETY: all zeros is a valid MONITORINFO.
    let mut screen: MONITORINFO = unsafe { std::mem::zeroed() };
    screen.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    // SAFETY: both rectangles are ours.
    let is_known: bool = unsafe { GetMonitorInfoW(MonitorFromRect(&*inside, MONITOR_DEFAULTTONEAREST), &mut screen) } != 0;
    // A taskbar in view takes its room from the window. One that hides does
    // not, and stays hidden under a window that leaves it no place.
    if !is_known || !is_same(&screen.rcMonitor, &screen.rcWork) {
        return;
    }
    if has_hidden_taskbar(ABE_TOP, screen.rcMonitor) {
        inside.top += HIDDEN_TASKBAR;
    } else if has_hidden_taskbar(ABE_BOTTOM, screen.rcMonitor) {
        inside.bottom -= HIDDEN_TASKBAR;
    } else if has_hidden_taskbar(ABE_LEFT, screen.rcMonitor) {
        inside.left += HIDDEN_TASKBAR;
    } else if has_hidden_taskbar(ABE_RIGHT, screen.rcMonitor) {
        inside.right -= HIDDEN_TASKBAR;
    }
}

fn is_same(a: &RECT, b: &RECT) -> bool {
    (a.left, a.top, a.right, a.bottom) == (b.left, b.top, b.right, b.bottom)
}

/// Whether a taskbar hides at the edge `edge` of the screen at `screen`.
fn has_hidden_taskbar(edge: u32, screen: RECT) -> bool {
    // SAFETY: all zeros is a valid APPBARDATA.
    let mut asked: APPBARDATA = unsafe { std::mem::zeroed() };
    asked.cbSize = std::mem::size_of::<APPBARDATA>() as u32;
    asked.uEdge = edge;
    asked.rc = screen;
    // SAFETY: `asked` is ours and outlives the call.
    unsafe { SHAppBarMessage(ABM_GETAUTOHIDEBAREX, &mut asked) != 0 }
}

/// What lies at `at`, a point of the screen that is the page's, in Windows'
/// words.
fn hit(hwnd: isize, at: POINT) -> u32 {
    let mut at: POINT = at;
    let mut page: RECT = RECT { left: 0, top: 0, right: 0, bottom: 0 };
    // SAFETY: the live window this message is for; the rest is ours.
    let (is_resizable, scale): (bool, i32) = unsafe {
        ScreenToClient(hwnd, &mut at);
        GetClientRect(hwnd, &mut page);
        (IsZoomed(hwnd) == 0 && GetWindowLongW(hwnd, GWL_STYLE) as u32 & WS_THICKFRAME != 0, GetDpiForWindow(hwnd) as i32)
    };
    let px = |at_100: i32| at_100 * scale / 96;
    if is_resizable && at.y < px(TOP_EDGE) {
        return match at.x {
            x if x < px(CORNER) => HTTOPLEFT,
            x if x >= page.right - px(CORNER) => HTTOPRIGHT,
            _ => HTTOP,
        };
    }
    // Held by the frame that notes it: that frame is ours, on this thread, and
    // the place of the frame before is as good. Never waited for.
    let Ok(places) = PLACES.try_lock() else { return HTCLIENT };
    let part: Option<TitleBarPart> = places.iter().find(|of| of.hwnd == hwnd).and_then(|of| of.place.part_at(PointPx::new(at.x as f32, at.y as f32) / of.px_per_epx));
    match part {
        Some(TitleBarPart::MovesWindow) => HTCAPTION,
        Some(TitleBarPart::Maximize) => HTMAXBUTTON,
        None => HTCLIENT,
    }
}

/// The point of the screen a message of the mouse holds.
fn point_of(lparam: isize) -> POINT {
    POINT { x: i32::from(lparam as u16 as i16), y: i32::from((lparam >> 16) as u16 as i16) }
}

/// The point of the screen in `lparam`, as a point of the page in the form a
/// message of the mouse has it.
fn in_page(hwnd: isize, lparam: isize) -> isize {
    let mut at: POINT = point_of(lparam);
    // SAFETY: the live window this message is for; `at` is ours.
    unsafe { ScreenToClient(hwnd, &mut at) };
    (u32::from(at.x as i16 as u16) | u32::from(at.y as i16 as u16) << 16) as isize
}

/// Has Windows say when the mouse leaves, as `flags` say what.
fn track_leaving(hwnd: isize, flags: u32) {
    let mut asked: TRACKMOUSEEVENT = TRACKMOUSEEVENT { cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32, dwFlags: flags, hwndTrack: hwnd, dwHoverTime: 0 };
    // SAFETY: the live window this message is for; `asked` is ours.
    unsafe { TrackMouseEvent(&mut asked) };
}

/// Shows the window's own menu (Move, Size, Minimize, …) at `at`, a point of
/// the screen, and does what is picked.
///
/// Needed because Windows opens it by itself on a title bar it draws alone.
fn show_window_menu(hwnd: isize, at: POINT) {
    // SAFETY: the live window this message is for, and its own menu.
    unsafe {
        let menu: isize = GetSystemMenu(hwnd, 0);
        if menu == 0 {
            return;
        }
        let is_maximized: bool = IsZoomed(hwnd) != 0;
        for (item, is_for_maximized) in [(SC_RESTORE, true), (SC_MOVE, false), (SC_SIZE, false), (SC_MAXIMIZE, false)] {
            EnableMenuItem(menu, item, MF_BYCOMMAND | if is_maximized == is_for_maximized { MF_ENABLED } else { MF_GRAYED });
        }
        SetMenuDefaultItem(menu, SC_CLOSE, 0);
        let picked: i32 = TrackPopupMenu(menu, TPM_RETURNCMD, at.x, at.y, 0, hwnd, std::ptr::null());
        if picked != 0 {
            PostMessageW(hwnd, WM_SYSCOMMAND, picked as usize, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::point_of;

    /// A screen at the left of the main one has places below zero.
    #[test]
    fn a_point_left_of_the_main_screen_is_below_zero() {
        let at = point_of((0x0010_u32 << 16 | u32::from(-5_i16 as u16)) as isize);
        assert_eq!((at.x, at.y), (-5, 16));
    }
}
