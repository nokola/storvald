//! A program's windows beside its first: how a page names one, what it opens
//! with, and what the program asks of the loop that has the real windows.
//!
//! Needed so a program shows a page in a window of its own (a settings window
//! beside the one the person works in) while every page stays in the one
//! program: one state, one `Host::with_page`, one set of fonts and pictures.

use std::borrow::Cow;

use gogo_ui::PointEpx;

use crate::screen::SizeEpx;

/// Which window of a running program (`Program::in_window`).
///
/// Needed apart from `WindowName`: the first window has no name, and a test
/// or the loop hands a touch to a window it already found.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct WindowId(pub(crate) u32);

impl WindowId {
    /// The window a program starts with.
    pub const FIRST: WindowId = WindowId(0);
}

/// The name a program gives a window it opens (`Nav::show_window`).
///
/// Needed as a name and not a handle: the window's place is kept under it for
/// the next start, and any page opens or closes the window without holding
/// anything.
///
/// ```
/// use turbodot::WindowName;
/// const SETTINGS_WINDOW: WindowName = WindowName::new("settings");
/// assert_eq!(SETTINGS_WINDOW.as_str(), "settings");
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct WindowName(Cow<'static, str>);

impl WindowName {
    /// A name written in the code.
    pub const fn new(name: &'static str) -> WindowName {
        WindowName(Cow::Borrowed(name))
    }

    /// The name as written: the key of the window's kept place.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl From<String> for WindowName {
    /// A name made while the program runs: one window a project, a document.
    fn from(name: String) -> WindowName {
        WindowName(Cow::Owned(name))
    }
}

/// Which window a new window stays over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StaysOver {
    /// The window of the page that opened it. The new window is minimized
    /// and closed with that one, and has no place of its own in the taskbar.
    Opener,
    /// No window: any window can cover it.
    Nothing,
}

/// What a window opens with (`Nav::show_window`).
#[derive(Clone, Debug, PartialEq)]
pub struct WindowOptions {
    /// What the system shows for the window: in its title bar where the
    /// system draws one, and to a screen reader.
    pub title: String,
    /// Its first size inside its frame. A kept place wins over it
    /// (`remembers_place`).
    pub size: SizeEpx,
    pub stays_over: StaysOver,
    /// Whether its size and place are kept for the next start, under the
    /// window's name.
    pub remembers_place: bool,
    /// The point of the new window, in epx from the top left of its inside,
    /// that opens under the pointer while a button of it is down. The window
    /// then follows the pointer until the button lifts, as one dragged by
    /// its title bar. `None`: the window opens where the system puts it, or
    /// at its kept place.
    ///
    /// Needed for a tab dragged out of its strip (`on:drag_out=`): the
    /// window the tab gets is in the person's hand at once.
    ///
    /// What the pointer pressed in the window it came from is cancelled:
    /// the lift of its button goes to the system.
    ///
    /// Gotcha: on Windows alone. Elsewhere, and where one window alone
    /// shows, the window opens as with `None`.
    pub held_at: Option<PointEpx>,
}

/// What a program asks of the loop that shows its windows
/// (`Program::take_windows_ask`).
///
/// Needed because the program has the pages and the loop has the real
/// windows.
#[derive(Clone, Debug, PartialEq)]
pub enum WindowsAsk {
    /// Open a window for `id`, whose first page is made and laid out for
    /// `options.size`. `opener`: the window of the page that asked.
    Open { id: WindowId, name: WindowName, options: WindowOptions, opener: WindowId },
    /// Bring the window to the front: a page asked to show one that is open.
    BringToFront { id: WindowId },
    /// Close the window: its pages are gone.
    Close { id: WindowId },
}
