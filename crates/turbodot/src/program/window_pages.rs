//! What belongs to one window of a program: the pages that show in it, its
//! size, and where its mouse is.
//!
//! Needed apart from `Program` so a program can have more than one window,
//! each with its own back stack, while every page is in the one program.

use gogo_ui::{Buttons, Event, NodeId, PointEpx, PxPerEpx};

use super::{CapturedBy, MiddleDrag, PageOnItsWay, SharedFlight, WaitingEnter};
use crate::pages::PageId;
use crate::screen::SizeEpx;

/// One window's pages, size and mouse (`Program::window`).
pub(crate) struct WindowPages {
    /// Pages user went through, oldest first. Last one is on screen.
    pub(crate) back_stack: Vec<PageId>,
    /// Pages whose `page_transition` plays their way in or out.
    pub(super) on_their_way: Vec<PageOnItsWay>,
    /// Pages that come onto screen once another page's exit is over.
    pub(super) waiting_to_enter: Vec<WaitingEnter>,
    /// Pairs of pages whose shared items are held or fly.
    pub(super) shared_flights: Vec<SharedFlight>,
    /// Where the person pressed last, in the window: a finger or the
    /// mouse. `None` once a key was pressed after it.
    ///
    /// Needed for `order=from_tap` of a `page_transition`: the items
    /// of both pages start from where the press was.
    pub(crate) pressed_at: Option<PointEpx>,
    /// True once host said the screen's facts
    /// (`set_screen_and_insets`): `frame` then leaves them alone.
    pub(crate) is_screen_from_host: bool,
    /// Device pixels per epx.
    pub(crate) px_per_epx: PxPerEpx,
    /// Mouse buttons down, as the last sample of the mouse said
    /// (`mouse_button`, or one a host handed to `pointer`).
    pub(crate) mouse_buttons: Buttons,
    /// Where the mouse is, as its last sample said, in epx. It stays when
    /// the mouse leaves the window (`ProgramFacts::mouse_at` does not).
    pub(crate) mouse_at: PointEpx,
    /// Surface that has the mouse (`is_mouse_captured`).
    pub(super) captured: Option<CapturedBy>,
    /// What the mouse's middle button drags while it is down.
    pub(super) middle_drag: Option<MiddleDrag>,
    /// The window has the title bar its system draws: the pages' own buttons
    /// for it are gone (`keep_systems_title_bar`).
    pub(crate) has_systems_title_bar: bool,
    /// `on:hover=` events of one mouse move, each with its page. Kept
    /// between moves: a move allocates nothing.
    pub(crate) hover_events: Vec<(PageId, Event)>,
    /// Width and height of last frame, in epx.
    pub(crate) size: SizeEpx,
    /// Page on screen that got its `arrived` call. `None` from an open
    /// or a back until no page is on its way.
    pub(crate) arrived: Option<PageId>,
    /// The window's frames drawn on a GPU so far.
    ///
    /// Needed so a page is asked anew about a `Surface draw=gpu` that a frame
    /// left out (`Program::ask_surface_changes`).
    #[cfg(feature = "gpu")]
    pub(super) gpu_frames: u64,
    /// Layers above every page, in the order added (`Nav::add_layer`).
    pub(crate) layers: Vec<PageId>,
    /// Backdrop page (`Nav::set_backdrop`): drawn at the bottom while a
    /// drawn page's file says `backdrop`. Not on the back stack.
    pub(crate) backdrop: Option<PageId>,
    /// Page whose file says `backdrop in=<box>`, and that box, while
    /// that page says where backdrop page shows: topmost page on the
    /// backdrop that is not leaving (`order_drawn_pages`). `None`:
    /// backdrop page shows in the whole window.
    pub(crate) backdrop_box: Option<(PageId, NodeId)>,
    /// Page on top of the backdrop, and its root: last page of the back
    /// stack whose file says `backdrop` (`order_drawn_pages`). It gets
    /// the backdrop page's signals (`Host::emit`). A closed page is off
    /// the back stack while it slides away, so the page under it gets
    /// them at once. `None`: no page on the back stack says `backdrop`.
    pub(crate) backdrop_hearer: Option<(PageId, NodeId)>,
    /// True while a drawn page is on backdrop page and none covers it:
    /// backdrop page is drawn, when the box it shows in is
    /// (`frame_backdrop_in_its_box`).
    pub(crate) is_backdrop_shown: bool,
    /// True once host set a measured screen (`set_screen`): `frame`
    /// then makes none of its size.
    pub(crate) is_screen_measured: bool,
}

impl WindowPages {
    /// A window that shows no page yet, of no size.
    pub(crate) fn new() -> WindowPages {
        WindowPages {
            back_stack: Vec::new(),
            on_their_way: Vec::new(),
            waiting_to_enter: Vec::new(),
            shared_flights: Vec::new(),
            pressed_at: None,
            is_screen_from_host: false,
            px_per_epx: PxPerEpx(1.0),
            mouse_buttons: Buttons::NONE,
            mouse_at: PointEpx::ZERO,
            captured: None,
            middle_drag: None,
            has_systems_title_bar: false,
            hover_events: Vec::new(),
            size: SizeEpx::ZERO,
            arrived: None,
            #[cfg(feature = "gpu")]
            gpu_frames: 0,
            layers: Vec::new(),
            backdrop: None,
            backdrop_box: None,
            backdrop_hearer: None,
            is_backdrop_shown: false,
            is_screen_measured: false,
        }
    }
}
