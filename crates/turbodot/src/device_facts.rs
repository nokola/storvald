//! Facts of the device a program runs on, as a page reads them
//! (`host.device`): today's date, device's language, its memory, its OS,
//! whether its screen takes fingers, how fast a double click is.
//!
//! Needed apart from the loop's device (`device::Device`: these facts and
//! the OS's calls) so pages built with no window read them too, and a
//! test hands a program fixed ones (`FixedDeviceFacts`).

use std::sync::Arc;
use std::time::Duration;

use crate::Waker;
use crate::pages::PageId;
use crate::windows::WindowId;
use crate::screen::{EdgesEpx, Screen, SizeEpx};
use gogo_ui::{Epx, MOUSE_ID, Mods, OsMotion, Phase, PointEpx, PxPerEpx};

/// A day of the calendar (`DeviceFacts::local_date`): `month` 1 to 12,
/// `day` 1 to 31.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LocalDate {
    pub year: i16,
    pub month: i8,
    pub day: i8,
}

/// Operating system a program runs on (`DeviceFacts::os`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Os {
    Android,
    Ios,
    Linux,
    MacOs,
    Windows,
    /// One with no name here.
    Other,
}

impl Os {
    /// OS this build is for.
    pub const fn current() -> Os {
        if cfg!(target_os = "android") {
            Os::Android
        } else if cfg!(target_os = "ios") {
            Os::Ios
        } else if cfg!(target_os = "linux") {
            Os::Linux
        } else if cfg!(target_os = "macos") {
            Os::MacOs
        } else if cfg!(target_os = "windows") {
            Os::Windows
        } else {
            Os::Other
        }
    }
}

/// What a page reads of the device: `host.device`.
///
/// Needed so a page reads a fact where it uses it (date of a save's
/// suggested name, read as the save screen opens), with no copy kept in
/// the program's state that some code must keep fresh.
///
/// Facts only: each call answers at once and changes nothing. What a
/// page asks of the device (a photo, a save) is `host.platform`.
pub trait DeviceFacts: Send + Sync {
    /// Today's date where the device is (its time zone).
    ///
    /// Needed on the device so a check can fix the day: a name made from
    /// the date (a save's suggested name) is then the same every run.
    fn local_date(&self) -> LocalDate;

    /// Device's memory in MB.
    ///
    /// Returns `None` when the OS does not say.
    fn system_memory_mb(&self) -> Option<u32> {
        None
    }

    /// Device's language as a lowercase id (`de`, `pt-br`).
    ///
    /// Returns `None` for English, and on the PC on purpose: a PC run and
    /// its shots look the same whatever the machine's language.
    fn system_language(&self) -> Option<String> {
        None
    }

    /// OS the program runs on. A test's device may name another, to try
    /// on a PC what a page shows on a phone.
    fn os(&self) -> Os {
        Os::current()
    }

    /// Whether the screen takes fingers: finger input, dp-based epx, the
    /// orientation read each frame.
    fn is_touch_device(&self) -> bool {
        false
    }

    /// How far apart two presses of the mouse may land and still be a double
    /// click: the person's own setting, where the OS says it.
    ///
    /// Needed so a double click that works in every other program works in
    /// this one. gogo's own double clicks follow it by themselves
    /// (`on:double_click=`, a word selected in a text); a page that counts
    /// presses itself (a terminal) reads it here.
    fn double_click_time(&self) -> Duration {
        FixedDeviceFacts::DEFAULT.double_click_time
    }

    /// What the OS asks of motion: the person's own setting there
    /// (Windows' "Animation effects", Android's "Remove animations").
    ///
    /// Needed for a program whose motion follows the OS
    /// (`MotionSetting::OsPreferred`). The program reads it when it gets
    /// its device, when its window gets the keyboard and when it comes
    /// to the front again: the person may have changed it meanwhile.
    ///
    /// `OsMotion::Full` on an OS that is not read yet: macOS, Linux, iOS.
    fn os_motion(&self) -> OsMotion {
        OsMotion::Full
    }
}

/// Facts that are plain values: device of a program with no loop, until
/// `Program::set_device`.
///
/// Needed by a test of a page that reads the device: it sets the day,
/// the language or the OS the page is to see.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FixedDeviceFacts {
    pub local_date: LocalDate,
    pub system_memory_mb: Option<u32>,
    pub system_language: Option<String>,
    pub os: Os,
    pub is_touch_device: bool,
    pub double_click_time: Duration,
    pub os_motion: OsMotion,
}

impl FixedDeviceFacts {
    /// 1970-01-01, no memory size, no language (English), the build's
    /// OS, no fingers, half a second for a double click (what Windows and
    /// macOS start with), an OS that asks nothing of motion: the same
    /// every run.
    pub const DEFAULT: FixedDeviceFacts = FixedDeviceFacts { local_date: LocalDate { year: 1970, month: 1, day: 1 }, system_memory_mb: None, system_language: None, os: Os::current(), is_touch_device: false, double_click_time: Duration::from_millis(500), os_motion: OsMotion::Full };
}

/// Facts of a program no device was handed to. Static, so making a
/// program allocates nothing for them.
pub(crate) static NO_DEVICE: FixedDeviceFacts = FixedDeviceFacts::DEFAULT;

/// Device's facts as a page's host holds them: `host.device`. Reads as
/// `&dyn DeviceFacts` does: `host.device.local_date()`. Program's screen
/// and clock are read here too: `host.device.screen()`,
/// `host.device.now_secs()`.
///
/// Needed so a call into a page costs one pointer for the device: which
/// device answers is looked up at a read, and most calls read none. Same
/// pointer leads to program's screen and clock, so those cost a call
/// into a page nothing.
///
/// A field of the host: a page reads it while it holds another field
/// for writing (`host.ui`, `host.app`).
#[derive(Clone, Copy)]
pub struct DeviceRef<'a> {
    pub(crate) facts: &'a ProgramFacts,
    /// Page whose function is running: what it reads of a window is of its
    /// own window. `PageId::NONE` for a call of program's state, which reads
    /// the window whose turn it is.
    pub(crate) page: PageId,
}

impl<'a> DeviceRef<'a> {
    /// True where the host shows one window alone: a phone, a PC whose GPU
    /// is refused, a program shown inside another one. `Nav::show_window`
    /// then opens its page over the page that asks.
    ///
    /// Needed by a page that offers a window only where it gets one: a tab
    /// dragged out of its strip stays in it there.
    pub fn shows_one_window(&self) -> bool {
        self.facts.shows_one_window
    }

    /// Screen every page is laid out against: its size in device
    /// pixels, device pixels per epx, view's size in epx, which way a
    /// phone is held, cutout's insets.
    ///
    /// Needed by a page that works in device pixels or turns with the
    /// phone: a texture as big as the window, a picture that stays
    /// upright. A page told of a change (`Page::screen_changed`) reads
    /// the new screen here. State that keeps its own numbers of the
    /// screen (a paint app's brush pixel) works them out in
    /// `App::gpu_ready` and in `App::screen_changed`, both called with
    /// screen already set.
    ///
    /// Gotcha: `screen().safe_epx` holds cutout alone. Edges a page is
    /// laid out against: `safe`.
    ///
    /// With no window: a screen made of frame's size
    /// (`Screen::of_view`).
    ///
    /// Returned screen borrows program, not the host: a page keeps it
    /// while it writes its nodes, state while it writes itself.
    pub fn screen(&self) -> &'a Screen {
        &self.facts.window_of(self.page).screen
    }

    /// Safe edges every page is laid out against, in epx: what
    /// `padding=safe` reads. Cutout's insets, bottom raised over
    /// system bars and a risen keyboard.
    ///
    /// Needed by a page that sizes a part against an inset in code: a
    /// sheet that ends above the keyboard.
    pub fn safe(&self) -> EdgesEpx {
        self.facts.window_of(self.page).safe
    }

    /// Program's clock, in seconds: time since loop started, in a
    /// window; sum of every frame's `dt` with none, unless host sets
    /// it (`Program::set_now_secs`).
    ///
    /// Needed for a wait that ends whether or not frames are drawn
    /// meanwhile: a row shown three seconds after a tap, a timer state
    /// keeps. A test that steps frames moves the same clock.
    pub fn now_secs(&self) -> f64 {
        self.facts.now_secs
    }

    /// Clock (`now_secs`) at program's last input: a touch sample, a
    /// key, a wheel turn, back, text of the keyboard. 0 before first
    /// input.
    ///
    /// Needed by work that waits for user to rest: an undo history
    /// compressed only a second after last touch.
    pub fn last_input_secs(&self) -> f64 {
        self.facts.last_input_secs
    }

    /// How long user has rested, in seconds: time since program's last
    /// input (`last_input_secs`), and 0 while a finger is on the screen
    /// or a mouse button is held.
    ///
    /// Needed by work that must not run under a finger: a texture made
    /// ahead a frame at a time, which a stroke begun meanwhile would
    /// wait for. `last_input_secs` alone misses a finger held still: it
    /// sends no sample.
    ///
    /// Gotcha: before first input it counts from program's start. Work
    /// that need not wait then reads `last_input_secs() == 0.0`.
    pub fn rest_secs(&self) -> f64 {
        self.facts.rest_secs()
    }

    /// Shift, Ctrl and Alt as they are held now, as the host said last
    /// (`Program::set_mods`).
    ///
    /// Needed by a page that looks different while one is held, with no key
    /// pressed and the mouse at rest: its `frame` reads them here. A frame
    /// comes when one goes down or up.
    pub fn mods(&self) -> Mods {
        self.facts.mods
    }

    /// Where the mouse is in the window; `None` while it is outside, before
    /// its first move, and while a Surface has the mouse.
    ///
    /// Needed with `mods`, to know what a key held is meant for while the
    /// mouse is at rest: no `hover` comes then. And a page hears no `hover`
    /// while the mouse is over a page in one of its boxes.
    ///
    /// Gotcha: it says nothing of what is over the page there (a page on top,
    /// a menu).
    pub fn mouse_at(&self) -> Option<PointEpx> {
        self.facts.window_of(self.page).mouse_at
    }

    /// Whether the window is as large as its screen (a PC).
    ///
    /// Needed by a page whose code follows it: one that draws a frame
    /// around a window that is not. A title bar's button needs no code for
    /// its other sign (`when maximized` in a `WindowButton`'s block). The page
    /// hears of a change in `Page::screen_changed`, the window's size being
    /// another.
    pub fn is_window_maximized(&self) -> bool {
        self.facts.window_of(self.page).is_window_maximized
    }

    /// Whether the window has the keyboard, as the host said last
    /// (`Program::set_window_focused`).
    pub fn is_window_focused(&self) -> bool {
        self.facts.window_of(self.page).is_window_focused
    }
}

/// What a call into a page or into program's state reads of the program
/// itself: its device (`host.device`), its screen and its clock
/// (`DeviceRef::screen`, `DeviceRef::now_secs`).
///
/// Needed as one struct program keeps: a host holds one pointer to it,
/// so a call into a page costs the same however much a host can read.
/// What a page reads of the window it is in (`DeviceRef::screen`,
/// `DeviceRef::mouse_at`).
///
/// Needed apart from the program's other facts: a program with two windows
/// has two of these, and a page reads its own window's.
#[derive(Clone)]
pub(crate) struct WindowFacts {
    /// Screen pages are laid out against (`Program::set_screen`), or
    /// one made of the frame's size (`Screen::of_view`).
    pub(crate) screen: Screen,
    /// Safe edges pages are laid out against: `screen.safe_epx`, bottom
    /// raised over system bars and a risen keyboard.
    pub(crate) safe: EdgesEpx,
    /// Where the mouse is in the window (`DeviceRef::mouse_at`).
    pub(crate) mouse_at: Option<PointEpx>,
    /// The window is as large as its screen (`DeviceRef::is_window_maximized`).
    pub(crate) is_window_maximized: bool,
    /// The window has the keyboard (`DeviceRef::is_window_focused`).
    pub(crate) is_window_focused: bool,
}

impl WindowFacts {
    /// Facts of a window before its first frame: an empty screen at one
    /// device pixel per epx, with the keyboard.
    pub(crate) fn new() -> WindowFacts {
        let no_edges: EdgesEpx = EdgesEpx::default();
        WindowFacts { screen: Screen::of_view(SizeEpx { w: Epx(0.0), h: Epx(0.0) }, PxPerEpx(1.0), no_edges), safe: no_edges, mouse_at: None, is_window_maximized: false, is_window_focused: true }
    }
}

pub(crate) struct ProgramFacts {
    /// Program's device: the loop's, or one a test handed over
    /// (`Program::set_device`). `None`: fixed facts (`NO_DEVICE`).
    pub(crate) device: Option<Arc<dyn DeviceFacts>>,
    /// What pages read of the window whose turn it is.
    pub(crate) window: WindowFacts,
    /// The window whose turn it is (`Program::turn_to`).
    pub(crate) window_in_turn: WindowId,
    /// What pages read of each other window. Empty in a program with one
    /// window.
    pub(crate) windows_waiting: Vec<(WindowId, WindowFacts)>,
    /// By page's id: the window it is in. A page past the list's end is in
    /// the first window: a program with one window allocates none.
    pub(crate) window_of_page: Vec<WindowId>,
    /// True where the host shows one window alone
    /// (`Program::set_shows_one_window`).
    pub(crate) shows_one_window: bool,
    /// Program's clock, in seconds (`Program::now_secs`).
    pub(crate) now_secs: f64,
    /// Clock at program's last input (`Program::last_input_secs`).
    pub(crate) last_input_secs: f64,
    /// Fingers down, a bit each. A finger numbered 32 or more shares bit
    /// 31: that risks a bit cleared early, never one that stays set.
    pub(crate) fingers_down: u32,
    /// True while a button of the mouse is held: program sets it with
    /// its own set of the mouse's buttons.
    pub(crate) is_mouse_held: bool,
    /// Shift, Ctrl and Alt as held now (`Program::set_mods`).
    pub(crate) mods: Mods,
    /// What the device's OS asked of motion when the program last read
    /// it (`DeviceFacts::os_motion`).
    pub(crate) os_motion: OsMotion,
    /// Wakes the loop that runs the program (`Host::waker`).
    pub(crate) waker: Waker,
}

impl ProgramFacts {
    /// Facts of a program before its first frame: no device of its own,
    /// an empty screen at one device pixel per epx, clock at 0. `waker`:
    /// wakes loop that runs program, once one does.
    pub(crate) fn new(waker: Waker) -> ProgramFacts {
        ProgramFacts { device: None, window: WindowFacts::new(), window_in_turn: WindowId::FIRST, windows_waiting: Vec::new(), shows_one_window: false, window_of_page: Vec::new(), now_secs: 0.0, last_input_secs: 0.0, fingers_down: 0, is_mouse_held: false, mods: Mods::NONE, os_motion: OsMotion::Full, waker }
    }

    /// The window page `page` is in; the first window for a page past
    /// the list's end, and the window whose turn it is for no page.
    #[inline]
    pub(crate) fn window_id_of(&self, page: PageId) -> WindowId {
        if page == PageId::NONE {
            return self.window_in_turn;
        }
        self.window_of_page.get(page.index()).copied().unwrap_or(WindowId::FIRST)
    }

    /// Whether the program has had one window alone: no page was ever put
    /// in another, so every page is in the window whose turn it is.
    ///
    /// Needed by a frame's loops over pages: they ask this once, where
    /// `is_in_turn` of each page cost a program with one window 11
    /// instructions a frame.
    #[inline]
    pub(crate) fn has_one_window(&self) -> bool {
        self.window_of_page.is_empty()
    }

    /// Whether page `page` is in the window whose turn it is: the window a
    /// frame lays out.
    #[inline]
    pub(crate) fn is_in_turn(&self, page: PageId) -> bool {
        self.window_of_page.get(page.index()).copied().unwrap_or(WindowId::FIRST) == self.window_in_turn
    }

    /// What page `page` reads of its window. One compare in a program with
    /// one window.
    #[inline]
    pub(crate) fn window_of(&self, page: PageId) -> &WindowFacts {
        if self.windows_waiting.is_empty() {
            return &self.window;
        }
        let id: WindowId = self.window_id_of(page);
        self.windows_waiting.iter().find(|(waiting, _)| *waiting == id).map_or(&self.window, |(_, facts)| facts)
    }

    /// `DeviceRef::rest_secs`.
    pub(crate) fn rest_secs(&self) -> f64 {
        if self.fingers_down != 0 || self.is_mouse_held {
            return 0.0;
        }
        self.now_secs - self.last_input_secs
    }

    /// Counts a sample of a finger: down from its `Down` to its `Up` or
    /// `Cancel`. The mouse is not counted here (`is_mouse_held`).
    pub(crate) fn note_finger(&mut self, id: u64, phase: Phase) {
        if id == MOUSE_ID {
            return;
        }
        let bit: u32 = 1 << id.min(31);
        match phase {
            Phase::Down => self.fingers_down |= bit,
            Phase::Up | Phase::Cancel => self.fingers_down &= !bit,
            Phase::Move => {}
        }
    }
}

impl std::ops::Deref for DeviceRef<'_> {
    type Target = dyn DeviceFacts;

    fn deref(&self) -> &(dyn DeviceFacts + 'static) {
        self.facts.device.as_deref().unwrap_or(&NO_DEVICE)
    }
}

impl Default for FixedDeviceFacts {
    /// `FixedDeviceFacts::DEFAULT`.
    fn default() -> FixedDeviceFacts {
        FixedDeviceFacts::DEFAULT
    }
}

impl DeviceFacts for FixedDeviceFacts {
    fn local_date(&self) -> LocalDate {
        self.local_date
    }

    fn system_memory_mb(&self) -> Option<u32> {
        self.system_memory_mb
    }

    fn system_language(&self) -> Option<String> {
        self.system_language.clone()
    }

    fn os(&self) -> Os {
        self.os
    }

    fn is_touch_device(&self) -> bool {
        self.is_touch_device
    }

    fn double_click_time(&self) -> Duration {
        self.double_click_time
    }

    fn os_motion(&self) -> OsMotion {
        self.os_motion
    }
}
