//! A program's windows beside its first, as the loop shows them: each a real
//! window with its own surface, opened when a page asks (`Nav::show_window`).
//!
//! Needed so a page shows beside the window the person works in, in the same
//! program. Every window draws with the one GPU device and the one renderer:
//! letters and pictures are uploaded once.
//!
//! The loop keeps one window in turn (`Loop::in_turn`), the first one between
//! events. An input for another window gives that window the turn, runs the
//! code the first window's input runs, and gives the turn back. A frame of the
//! program draws the first window, then each of these.
//!
//! A window that shows a pane window of a page (`Program::pane_window_view`)
//! has no pages of its own. In its turn the program's turn goes to the window
//! of that page: the loop moves the mouse's place by the pane window's corner
//! and draws that page's draw commands moved the other way.

use super::*;
use crate::windows::{StaysOver, WindowName, WindowOptions, WindowsAsk};

/// One more window of the program.
pub(super) struct MoreWindow {
    /// The program's id for it.
    id: crate::WindowId,
    name: WindowName,
    /// What a screen reader says the window is. For a window that shows a
    /// pane window: the title the system shows for it
    /// (`title_of_pane_window`).
    title: String,
    /// The name of the pane window it shows, as `title` says it
    /// (`Program::pane_window_name`). Empty for a window with pages, and
    /// until a pane's window has a name.
    pane_name: String,
    /// What the loop keeps of this window. While this window has the turn,
    /// what the loop keeps of the first one is here instead.
    kept: LoopWindow,
    /// This window's surface. While this window has the turn, the first
    /// one's is here instead.
    surface: WindowSurface,
    /// The id winit gives its events. Kept apart from `kept`, which holds the
    /// first window during this one's turn.
    winit_id: WindowId,
    /// How many pictures of it were shown.
    frames_drawn: u64,
    /// What its pages looked like at its last picture
    /// (`Program::picture_stamp_of_turn`).
    picture_stamp: u64,
    /// True from an event of the window until its next picture: the event
    /// may have changed what it shows, or uncovered it.
    is_picture_due: bool,
    /// Whether something in it moved at its last picture. The frame after
    /// the last move still draws: it shows where the move ended.
    was_moving: bool,
    /// True for a window that shows a pane window of a page
    /// (`WindowsAsk::OpenPaneWindow`): the program has no window `id` with
    /// pages.
    is_pane_window: bool,
    /// True while the loop keeps a pane window's window off the screen: its
    /// page is not among its window's pages, as under a page that covers
    /// the whole window (`Program::is_pane_window_shown`).
    is_hidden: bool,
    /// True while the window is see-through: the pointer holds it over a
    /// place its pane window can land in (`held_pane_window_moved`).
    #[cfg(target_os = "windows")]
    is_see_through: bool,
}

/// The title of a window that shows the pane named `pane`, in a program
/// with the title `program`: "notes.txt - Storvald".
///
/// Needed so the taskbar and the list of open windows tell a pane's window
/// from the program's first one, and two panes' windows from each other.
///
/// Returns the program's title alone for a pane with no name.
fn title_of_pane_window(pane: &str, program: &str) -> String {
    match (pane.is_empty(), program.is_empty()) {
        (true, _) => program.to_string(),
        (false, true) => pane.to_string(),
        (false, false) => format!("{pane} - {program}"),
    }
}

/// The name of every window that shows a pane window, for the log.
const PANE_WINDOW: WindowName = WindowName::new("pane window");
/// Where the mouse is in a window that opens for a pane let go on the desktop:
/// on its first tab.
const NEW_PANE_WINDOW_GRAB_EPX: PointEpx = PointEpx { x: gogo_ui::Epx(60.0), y: gogo_ui::Epx(18.0) };

/// Where a window opens for a pane let go on the desktop
/// (`new_pane_window_place`).
pub(super) struct NewPaneWindowPlace {
    /// Of the window with its frame, in px of the desktop.
    pub(super) corner: gogo_ui::dock::DesktopPoint,
    /// Of its inside, as the system counts on the display the mouse is on.
    size: SizeEpx,
    /// `size` in px.
    #[cfg(target_os = "windows")]
    pub(super) inside_px: PhysicalSize<u32>,
}

impl NewPaneWindowPlace {
    pub(super) fn to_gogo(&self) -> gogo_ui::dock::DesktopPlace {
        gogo_ui::dock::DesktopPlace { corner: self.corner, size: self.size }
    }
}

/// What a window but the first draws (`present_window_in_turn`).
#[derive(Clone, Copy)]
pub(super) enum Shows {
    Pages,
    /// The pane window of this id: its page's draw commands from the pane
    /// window's corner (`Program::pane_window_lists`). None of a page's GPU
    /// work runs: the page's own window did that in this frame.
    PaneWindow(crate::WindowId),
    /// What the person drags as a pane (`Program::dragged_pane_lists`).
    #[cfg(target_os = "windows")]
    DraggedPane,
}

/// The size of a window that opens under the mouse, no larger than `most`, and
/// the point of it the mouse holds: `grab`, or further left where the smaller
/// window ends before it.
#[cfg(any(test, target_os = "windows"))]
fn held_at_most(size: SizeEpx, grab: PointEpx, most: SizeEpx) -> (SizeEpx, PointEpx) {
    let size: SizeEpx = SizeEpx { w: size.w.min(most.w), h: size.h.min(most.h) };
    (size, PointEpx { x: grab.x.min(size.w - NEW_PANE_WINDOW_GRAB_EPX.x), y: grab.y })
}

/// The corner of a new window whose point `grab` is under the mouse at
/// `pointer`, on a display that ends at `right` and has the system's `scale`;
/// all in px of the desktop.
///
/// Gotcha: within some px of the display's right edge the mouse is further in
/// on the title bar. Needed because a window whose title shows less than
/// `LEAST_TITLE_WIDTH_EPX` opens where the system puts it, not where the
/// person let go.
fn corner_under_pointer(pointer: (i32, i32), grab: PointPx, right: i32, scale: f64) -> gogo_ui::dock::DesktopPoint {
    let least_title: i32 = (crate::windows::LEAST_TITLE_WIDTH_EPX * scale).ceil() as i32;
    gogo_ui::dock::DesktopPoint { x: (pointer.0 - grab.x.0.round() as i32).min(right - least_title), y: pointer.1 - grab.y.0.round() as i32 }
}

/// What the pointer is over while it holds a window that shows a pane
/// window (`under_held_pane_window`).
#[cfg(target_os = "windows")]
#[derive(Clone, Copy)]
struct UnderHeldPaneWindow {
    /// The window under the pointer.
    window: crate::WindowId,
    /// Where the pointer is in that window, in its pixels.
    pointer: gogo_ui::PointPx,
    /// Where the pointer is in the held pane window's own page, as
    /// `Program::drop_pane_window` takes it. `None`: `window` shows nothing
    /// of that page, so the panes can only go to another page there.
    in_own_page: Option<PointEpx>,
}

/// A window's surface, and what the loop knows of it.
pub(super) struct WindowSurface {
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    needs_configure: bool,
    is_surface_colored: bool,
    retry: DrawRetry,
    depth: Option<(wgpu::TextureView, WholeSizePx)>,
    pictures: WindowPictures,
}

impl MoreWindow {
    /// The first window, which this one keeps during its own turn.
    pub(super) fn first_window(&self) -> Option<&Arc<Window>> {
        self.kept.window.as_ref()
    }

    #[cfg(target_os = "windows")]
    pub(super) fn id(&self) -> crate::WindowId {
        self.id
    }

    /// Whether it shows a pane window and was opened after the window whose
    /// id has the number `newest`.
    #[cfg(target_os = "windows")]
    pub(super) fn is_pane_window_after(&self, newest: u32) -> bool {
        self.is_pane_window && self.id.0 > newest
    }

    #[cfg(target_os = "windows")]
    pub(super) fn has_picture(&self) -> bool {
        self.frames_drawn > 0
    }

    #[cfg(all(test, target_os = "windows"))]
    pub(super) fn inside_size(&self) -> Option<PhysicalSize<u32>> {
        self.kept.window.as_ref().map(|window| window.inner_size())
    }
}

impl WindowSurface {
    /// The surface of a new window: made and configured as `config` says at
    /// its first picture, or by `Gfx::attach_surface`.
    pub(super) fn new(config: wgpu::SurfaceConfiguration) -> WindowSurface {
        WindowSurface { surface: None, config, needs_configure: true, is_surface_colored: false, retry: DrawRetry::new(), depth: None, pictures: WindowPictures::default() }
    }

    #[cfg(target_os = "windows")]
    pub(super) fn size(&self) -> PhysicalSize<u32> {
        PhysicalSize::new(self.config.width, self.config.height)
    }

    /// Has the next picture be `size` large.
    #[cfg(target_os = "windows")]
    pub(super) fn set_size(&mut self, size: PhysicalSize<u32>) {
        let size: PhysicalSize<u32> = PhysicalSize::new(size.width.max(1), size.height.max(1));
        if self.size() != size {
            (self.config.width, self.config.height) = (size.width, size.height);
            self.needs_configure = true;
        }
    }

    /// Swaps this with the surface `gfx` draws to.
    pub(super) fn swap_with(&mut self, gfx: &mut Gfx) {
        std::mem::swap(&mut self.surface, &mut gfx.core.surface);
        std::mem::swap(&mut self.config, &mut gfx.core.config);
        std::mem::swap(&mut self.needs_configure, &mut gfx.needs_configure);
        std::mem::swap(&mut self.is_surface_colored, &mut gfx.is_surface_colored);
        std::mem::swap(&mut self.retry, &mut gfx.retry);
        std::mem::swap(&mut self.depth, &mut gfx.depth);
        std::mem::swap(&mut self.pictures, &mut gfx.pictures);
    }
}

impl<A: App, H: Hooks<A>> Loop<A, H> {
    /// Which of the program's other windows winit's `id` is.
    pub(super) fn more_window_at(&self, id: WindowId) -> Option<usize> {
        self.more_windows.iter().position(|more| more.winit_id == id)
    }

    /// Gives the turn to the other window at `at`: the loop's input and draw
    /// code, and the program's, then work on that window.
    ///
    /// WARNING: the first window must have the turn, and `turn_to_first`
    /// follows before the loop goes on.
    fn turn_to_more(&mut self, at: usize) {
        debug_assert!(self.more_in_turn.is_none(), "one window has the turn at a time");
        let more: &mut MoreWindow = &mut self.more_windows[at];
        std::mem::swap(&mut self.in_turn, &mut more.kept);
        if let Some(gfx) = self.gfx.as_mut() {
            more.surface.swap_with(gfx);
        }
        // A pane window's pages are those of its page's window.
        let pages_of: crate::WindowId = if more.is_pane_window { self.ui.program.pane_window_view(more.id).map_or(crate::WindowId::FIRST, |view| view.of) } else { more.id };
        self.ui.program.turn_to(pages_of);
        self.more_in_turn = Some(at);
    }

    /// Gives the turn back to the first window.
    fn turn_to_first(&mut self) {
        let Some(at) = self.more_in_turn.take() else { return };
        let more: &mut MoreWindow = &mut self.more_windows[at];
        std::mem::swap(&mut self.in_turn, &mut more.kept);
        if let Some(gfx) = self.gfx.as_mut() {
            more.surface.swap_with(gfx);
        }
        self.ui.program.turn_to(crate::WindowId::FIRST);
    }

    /// An event of the other window at `at`. Its keys and its mouse go the
    /// way the first window's do, in its turn.
    pub(super) fn more_window_event(&mut self, at: usize, event: WindowEvent) {
        let more: &mut MoreWindow = &mut self.more_windows[at];
        more.is_picture_due = true;
        if let (Some(reader), Some(window)) = (&mut more.kept.reader, &more.kept.window) {
            reader.window_event(window, &event);
        }
        self.stamp_clock();
        // As for the first window: an event ends a wait, and the next frame
        // draws what it changed.
        if self.idle_wait && !matches!(event, WindowEvent::RedrawRequested) {
            self.idle_piece_at = None;
            self.ask_for_frame();
        }
        match event {
            // A frame of the program draws every window.
            WindowEvent::RedrawRequested => self.ask_for_frame(),
            WindowEvent::CloseRequested => {
                let id: crate::WindowId = self.more_windows[at].id;
                if self.more_windows[at].is_pane_window {
                    self.ui.program.close_pane_window(id);
                } else {
                    self.ask_window_to_close(id);
                }
                self.carry_out_asks();
                self.ask_for_frame();
            }
            WindowEvent::Resized(size) => {
                let more: &mut MoreWindow = &mut self.more_windows[at];
                more.surface.config.width = size.width.max(1);
                more.surface.config.height = size.height.max(1);
                more.surface.needs_configure = true;
                Self::note_place_of(more);
                // Before the frame that draws it: its page lays the panes
                // out for the new size in that frame.
                if more.is_pane_window {
                    // The button of its title bar that maximizes shows what
                    // a press does now.
                    let (id, is_maximized): (crate::WindowId, bool) = (more.id, more.kept.window.as_ref().is_some_and(|window| window.is_maximized()));
                    self.ui.program.set_pane_window_maximized(id, is_maximized);
                    self.tell_pane_window_size(at);
                }
                if draws_inside_resize_step(cfg!(target_os = "windows"), self.frames_drawn) {
                    self.redraw();
                } else {
                    self.ask_for_frame();
                }
            }
            WindowEvent::Moved(_) => {
                Self::note_place_of(&mut self.more_windows[at]);
                if self.more_windows[at].is_pane_window {
                    self.tell_pane_window_desktop_place(at);
                }
                // The person moves a pane window by the free room of its
                // title bar: the pointer holds it as one dragged by its tab,
                // until Windows says the lift (`title_bar::say_when_let_go`).
                #[cfg(target_os = "windows")]
                if self.held_window.is_none() && self.more_windows[at].is_pane_window && self.more_windows[at].kept.window.as_ref().is_some_and(|window| title_bar::is_moved_by_its_bar(window)) {
                    self.held_window = Some(self.more_windows[at].id);
                }
                if self.held_window == Some(self.more_windows[at].id) {
                    if self.more_windows[at].is_pane_window {
                        self.held_pane_window_moved(at);
                    } else {
                        self.held_window_moved(at);
                    }
                }
            }
            // The system's move of a window that the pointer held is over:
            // winit says so with a lift of the button that no press came
            // before. The pages under the pointer hear where the window was
            // let go, and this window's pages hear nothing of the lift.
            WindowEvent::MouseInput { state: ElementState::Released, button: MouseButton::Left, .. } if self.held_window == Some(self.more_windows[at].id) => {
                self.held_window = None;
                if self.more_windows[at].is_pane_window {
                    self.held_pane_window_let_go(at);
                } else {
                    self.held_window_let_go(at);
                }
                self.carry_out_asks();
                self.ask_for_frame();
            }
            event => {
                let Some(event) = self.moved_for_pane_window(at, event) else { return };
                // A press in a window that counts as held: the system never
                // moved it, and the lift after this press is a click's.
                if matches!(event, WindowEvent::MouseInput { state: ElementState::Pressed, .. }) && self.held_window == Some(self.more_windows[at].id) {
                    self.held_window = None;
                }
                self.turn_to_more(at);
                match event {
                    WindowEvent::Focused(is_focused) => self.set_focused(is_focused),
                    WindowEvent::DroppedFile(file) => {
                        self.in_turn.dropped_files.push(file);
                        self.hand_dropped_files();
                    }
                    event => self.key_or_mouse_event(event),
                }
                self.turn_to_first();
                self.ask_for_frame();
            }
        }
    }

    /// Writes down where the window is now, for its kept place.
    fn note_place_of(more: &mut MoreWindow) {
        #[cfg(not(target_os = "android"))]
        if let (Some(place), Some(window)) = (&mut more.kept.window_place, &more.kept.window) {
            place.note(window);
        }
        #[cfg(target_os = "android")]
        let _ = more;
    }

    /// Keeps the place of every other window for the next start.
    pub(super) fn keep_more_window_places(&mut self) {
        #[cfg(not(target_os = "android"))]
        for more in &mut self.more_windows {
            if let (Some(place), Some(window)) = (&mut more.kept.window_place, &more.kept.window) {
                place.write(window);
            }
        }
    }

    /// Closes the program's window `id` when its pages let it
    /// (`Page::may_close`): at `carry_out_windows_asks`, not here, where one
    /// of its pages may be running.
    pub(super) fn ask_window_to_close(&mut self, id: crate::WindowId) {
        if self.ui.program.may_close_window(id) {
            self.ui.program.ask_to_close_window(id);
        }
    }

    /// What a page asked of a window that is not the first
    /// (`Platform::close_window`, `Platform::minimize_window`).
    pub(super) fn carry_out_more_window_ask(&mut self, ask: WindowAsk, id: crate::WindowId) {
        // During its own turn the window is in `in_turn`.
        let window = |app: &Loop<A, H>| -> Option<Arc<Window>> {
            let at: usize = app.more_windows.iter().position(|more| more.id == id)?;
            if app.more_in_turn == Some(at) { app.in_turn.window.clone() } else { app.more_windows[at].kept.window.clone() }
        };
        match ask {
            WindowAsk::Close => self.ui.program.ask_to_close_window(id),
            WindowAsk::AskToClose => self.ask_window_to_close(id),
            WindowAsk::Minimize => {
                if let Some(window) = window(self) {
                    window.set_minimized(true);
                }
            }
            WindowAsk::MaximizeOrRestore => {
                if let Some(window) = window(self) {
                    window.set_maximized(!window.is_maximized());
                }
            }
            // One clipboard and one voice for the program.
            WindowAsk::Announce(_) | WindowAsk::Clipboard(_) => self.carry_out_window_ask(ask),
        }
    }

    /// Opens, brings to the front and closes windows as the program asked
    /// (`Program::take_windows_ask`).
    ///
    /// Needed apart from the other asks: a window is made with the event
    /// loop, and closed only while no call for it runs.
    pub(super) fn carry_out_windows_asks(&mut self, event_loop: &ActiveEventLoop) {
        if self.more_in_turn.is_some() {
            return;
        }
        // A window needs the GPU: what was asked waits for it.
        if self.gfx.is_none() && !self.gpu_refused {
            return;
        }
        while let Some(ask) = self.ui.program.take_windows_ask() {
            match ask {
                WindowsAsk::Open { id, name, options, opener } => self.open_more_window(event_loop, id, name, options, opener, false, None),
                WindowsAsk::OpenPaneWindow { id, of, options, at_desktop } => self.open_more_window(event_loop, id, PANE_WINDOW, options, of, true, at_desktop),
                WindowsAsk::FollowPointer { id } => self.follow_pointer(id),
                WindowsAsk::Minimize { id } => self.carry_out_more_window_ask(WindowAsk::Minimize, id),
                WindowsAsk::MaximizeOrRestore { id } => self.carry_out_more_window_ask(WindowAsk::MaximizeOrRestore, id),
                WindowsAsk::BringToFront { id } => {
                    if let Some(window) = self.more_windows.iter().find(|more| more.id == id).and_then(|more| more.kept.window.as_ref()) {
                        window.set_minimized(false);
                        window.focus_window();
                    }
                }
                WindowsAsk::Close { id } => {
                    if self.held_window == Some(id) {
                        self.held_window = None;
                        self.tell_held_window_left(id);
                    }
                    if let Some(at) = self.more_windows.iter().position(|more| more.id == id) {
                        let mut more: MoreWindow = self.more_windows.remove(at);
                        #[cfg(not(target_os = "android"))]
                        if let (Some(place), Some(window)) = (&mut more.kept.window_place, &more.kept.window) {
                            place.write(window);
                        }
                        if let Some(window) = &more.kept.window {
                            title_bar::forget(window);
                        }
                        // The surface before its window.
                        more.surface.surface = None;
                        drop(more);
                    }
                }
            }
            self.ask_for_frame();
        }
        #[cfg(target_os = "windows")]
        self.follow_dragged_pane(event_loop);
    }

    /// Makes the real window for the program's window `id` and shows it.
    /// Where none can be made (a phone, a program with no GPU), the program's
    /// window closes again.
    ///
    /// `is_pane_window`: the window shows a pane window of a page of window
    /// `opener` (`WindowsAsk::OpenPaneWindow`). Its title bar is the one the
    /// page's Dock draws where the system's can be taken off (Windows), and
    /// the system's elsewhere. It has the program's title until its first
    /// picture names its pane (`title_pane_window_in_turn`), and no screen
    /// reader.
    ///
    /// `at_desktop`: where a pane window's window was when its page's layout
    /// was saved. It opens there when a screen of now shows enough of its
    /// title bar to take it by, and no larger than that screen: a monitor
    /// may be gone since.
    ///
    /// A window of a pane that the pointer holds, as of a tab dragged out, is
    /// no larger than any new one of a dragged pane (`new_pane_window_place`).
    #[allow(clippy::too_many_arguments)]
    fn open_more_window(&mut self, event_loop: &ActiveEventLoop, id: crate::WindowId, name: WindowName, #[allow(unused_mut)] mut options: WindowOptions, opener: crate::WindowId, is_pane_window: bool, at_desktop: Option<gogo_ui::dock::DesktopPoint>) {
        let close = |app: &mut Self| if is_pane_window { app.ui.program.close_pane_window(id) } else { app.ui.program.close_window(id) };
        let Some(gfx) = self.gfx.as_ref().filter(|_| !cfg!(target_os = "android") && !self.is_inside()) else {
            close(self);
            return;
        };
        let config: wgpu::SurfaceConfiguration = gfx.core.config.clone();
        #[cfg(target_os = "windows")]
        if let Some(grab) = options.held_at.as_mut().filter(|_| is_pane_window)
            && let Some(most) = crate::window_place::pointer_on_screen().and_then(|pointer| self.new_pane_window_place(pointer))
        {
            (options.size, *grab) = held_at_most(options.size, *grab, most.size);
        }
        let title: &str = if is_pane_window { self.options.title.as_str() } else { options.title.as_str() };
        #[allow(unused_mut)]
        let mut attrs = Window::default_attributes().with_title(title).with_visible(false).with_inner_size(LogicalSize::new(f64::from(options.size.w.0), f64::from(options.size.h.0)));
        #[cfg(target_os = "windows")]
        if options.stays_over == StaysOver::Opener {
            let opener_window: Option<&Arc<Window>> = if opener == crate::WindowId::FIRST { self.in_turn.window.as_ref() } else { self.more_windows.iter().find(|more| more.id == opener).and_then(|more| more.kept.window.as_ref()) };
            if let Some(owner) = opener_window.and_then(|window| window_color::hwnd_of(window)) {
                attrs = winit::platform::windows::WindowAttributesExtWindows::with_owner_window(attrs, owner);
            }
        }
        #[cfg(not(target_os = "windows"))]
        let _ = (opener, StaysOver::Opener);
        #[cfg(not(target_os = "android"))]
        let mut place: Option<crate::window_place::KeptWindowPlace> = match at_desktop {
            Some(at) => Some(crate::window_place::KeptWindowPlace::told((at.x, at.y), (f64::from(options.size.w.0), f64::from(options.size.h.0)))),
            None => (options.remembers_place && self.options.hears_earlier_runs).then(|| crate::window_place::KeptWindowPlace::read_named(&self.device.data_dir(), name.as_str())),
        };
        // A window that opens in the person's hand (`WindowOptions::held_at`):
        // where on the screen its outside is, so that its point is under the
        // pointer. It takes no kept place: that one may be another screen's,
        // or a maximized window's. Its own place is kept when it closes.
        #[cfg(target_os = "windows")]
        let held_at: Option<winit::dpi::PhysicalPosition<i32>> = options.held_at.and_then(|grab| self.place_under_pointer(opener, grab));
        #[cfg(not(target_os = "windows"))]
        let held_at: Option<winit::dpi::PhysicalPosition<i32>> = None;
        #[cfg(not(target_os = "android"))]
        if let Some(place) = place.as_mut().filter(|_| held_at.is_none()) {
            attrs = place.apply(attrs, event_loop);
        }
        if let Some(at) = held_at {
            attrs = attrs.with_position(at);
        }
        let window: Arc<Window> = match event_loop.create_window(attrs) {
            Ok(window) => Arc::new(window),
            Err(why) => {
                log::warn!("TURBODOT_WINDOW window `{}` does not open: {why}", name.as_str());
                close(self);
                return;
            }
        };
        #[cfg(not(target_os = "android"))]
        if let Some(place) = place.as_ref().filter(|_| held_at.is_none()) {
            place.settle(&window);
        }
        let size: PhysicalSize<u32> = window.inner_size();
        let config: wgpu::SurfaceConfiguration = wgpu::SurfaceConfiguration { width: size.width.max(1), height: size.height.max(1), ..config };
        let kept: LoopWindow = LoopWindow {
            window: Some(window.clone()),
            // Made with what every new window gets
            // (`set_up_new_window_in_turn`).
            reader: None,
            mouse_buttons: Buttons::NONE,
            mods: self.in_turn.mods,
            keys_from_elsewhere: KeysFromElsewhere::default(),
            is_cursor_held: false,
            cursor_shown: gogo_ui::MouseCursor::Arrow,
            caret_told: None,
            screen_service: ScreenService::new(self.device.is_touch_device(), self.options.ui_scale),
            last_readings: None,
            insets: None,
            ime_field: None,
            ime_seeded: (String::new(), 0, 0),
            ime_barrier: false,
            ime_barrier_drops: 0,
            cursor: PointPx::ZERO,
            dropped_files: Vec::new(),
            #[cfg(not(target_os = "android"))]
            // A pane window's place is kept by its page's layout, in no file.
            window_place: place.filter(|_| !is_pane_window),
        };
        let surface: WindowSurface = WindowSurface::new(config);
        let title: String = if is_pane_window { self.options.title.clone() } else { options.title };
        self.more_windows.push(MoreWindow { id, name, title, pane_name: String::new(), kept, surface, winit_id: window.id(), frames_drawn: 0, picture_stamp: 0, is_picture_due: true, was_moving: false, is_pane_window, is_hidden: false, #[cfg(target_os = "windows")] is_see_through: false });
        let at: usize = self.more_windows.len() - 1;
        self.turn_to_more(at);
        if is_pane_window {
            // The title bar first, as for a window with pages
            // (`set_up_new_window_in_turn`). Where the system's stays, the
            // one the page's Dock draws goes.
            if title_bar::take_title_bar_off(&window) {
                #[cfg(target_os = "windows")]
                title_bar::say_when_let_go(&window);
            } else {
                self.ui.program.leave_pane_window_bar_to_system(id);
            }
            // What a screen reader hears is its page's window's.
            window_color::fill(&window, self.color_with_no_frame());
        } else {
            self.set_up_new_window_in_turn(event_loop, &window);
        }
        if let Some(gfx) = self.gfx.as_mut() {
            gfx.attach_surface(window.clone());
            // No wait for this window's screen: the first window's frames set
            // the pace, and two waits a frame would halve it.
            if let Some(surface) = gfx.core.surface.as_ref() {
                let offered: Vec<wgpu::PresentMode> = surface.get_capabilities(&gfx.core.adapter).present_modes;
                if offered.contains(&wgpu::PresentMode::Mailbox) && gfx.core.config.present_mode != wgpu::PresentMode::Mailbox {
                    gfx.core.config.present_mode = wgpu::PresentMode::Mailbox;
                    gfx.needs_configure = true;
                }
            }
        }
        self.turn_to_first();
        // The system may have made it another size than asked: its page lays
        // the panes out for the real one before the window's first picture.
        if is_pane_window {
            self.tell_pane_window_size(at);
            self.tell_pane_window_desktop_place(at);
        }
        // A pane window whose page is not among its window's pages, as
        // under a page that covers the whole window, stays off the screen
        // (`redraw_pane_window` shows it with its page).
        let is_shown: bool = !is_pane_window || self.ui.program.is_pane_window_shown(id);
        self.more_windows[at].is_hidden = !is_shown;
        window.set_visible(is_shown);
        window.set_ime_allowed(true);
        // The system moves the window with the pointer from here on, until
        // its button lifts. That lift never reaches the window the pointer
        // came from: what it held there is let go now.
        #[cfg(target_os = "windows")]
        if held_at.is_some() {
            self.cancel_mouse_press_in(opener);
            match window.drag_window() {
                Ok(()) => self.held_window = Some(id),
                Err(why) => log::warn!("TURBODOT_WINDOW window `{}` does not follow the pointer: {why}", self.more_windows[at].name.as_str()),
            }
        }
        log::info!("TURBODOT_WINDOW window `{}` opened", self.more_windows[at].name.as_str());
    }

    /// Where on the screen a new window's outside is, so that its point `grab`
    /// (epx from the top left of its inside) is under the pointer. With the
    /// first window in turn.
    ///
    /// The pointer's place is the system's: the window that holds the
    /// pointer may be `opener` or a window that shows a pane window of one
    /// of its pages.
    ///
    /// Returns `None` when `opener` has no real window, or the system does
    /// not say where the pointer is.
    #[cfg(target_os = "windows")]
    fn place_under_pointer(&self, opener: crate::WindowId, grab: gogo_ui::PointEpx) -> Option<winit::dpi::PhysicalPosition<i32>> {
        let of_opener: &LoopWindow = if opener == crate::WindowId::FIRST { &self.in_turn } else { &self.more_windows.iter().find(|more| more.id == opener)?.kept };
        // The opener's scale: the new window opens on its screen.
        let px_per_epx: f64 = of_opener.window.as_ref()?.scale_factor();
        let pointer: winit::dpi::PhysicalPosition<i32> = crate::window_place::pointer_on_screen()?;
        let grab_px = |epx: gogo_ui::Epx| (f64::from(epx.0) * px_per_epx).round() as i32;
        Some(winit::dpi::PhysicalPosition::new(pointer.x - grab_px(grab.x), pointer.y - grab_px(grab.y)))
    }

    /// Lets go of what the mouse holds in window `window`, for the loop and
    /// for the window's pages. With the first window in turn.
    ///
    /// The mouse may hold it in a window that shows a pane window of one of
    /// those pages: each such window forgets its buttons too.
    #[cfg(target_os = "windows")]
    fn cancel_mouse_press_in(&mut self, window: crate::WindowId) {
        for more in self.more_windows.iter_mut().filter(|more| more.is_pane_window) {
            more.kept.mouse_buttons = Buttons::NONE;
        }
        if window == crate::WindowId::FIRST {
            self.in_turn.mouse_buttons = Buttons::NONE;
            self.ui.program.cancel_mouse_press();
        } else if let Some(more) = self.more_windows.iter_mut().find(|more| more.id == window) {
            more.kept.mouse_buttons = Buttons::NONE;
            self.ui.program.in_window(window, |program| program.cancel_mouse_press());
        }
    }

    /// Tells the pages of the window under the pointer that the person let
    /// go of the other window at `at`, which the system moved with the
    /// pointer (`Program::window_dropped_here`). With the first window in
    /// turn.
    ///
    /// Needed for a window dropped on a part of another window that takes
    /// it, as a strip of tabs takes a tab's window.
    #[cfg(target_os = "windows")]
    fn held_window_let_go(&mut self, at: usize) {
        let id: crate::WindowId = self.more_windows[at].id;
        self.tell_held_window_left(id);
        self.set_see_through(at, false);
        let Some((under, pointer)) = self.window_under_held(at) else { return };
        if let Some(under) = under {
            self.turn_to_more(under);
        }
        let in_window: PointEpx = pointer / self.px_per_epx();
        // Over a window that shows a pane window: a point beside its page,
        // where that pane window's boxes lie, not one of the page's window.
        let corner: PointEpx = under.and_then(|under| self.ui.program.pane_window_view(self.more_windows[under].id)).map_or(PointEpx::ZERO, |view| view.place.origin());
        self.ui.program.window_dropped_here(id, PointEpx { x: in_window.x + corner.x, y: in_window.y + corner.y });
        if under.is_some() {
            self.turn_to_first();
        }
    }

    /// Which window of the program the pointer is over, under the other
    /// window at `at`, which the pointer holds: its place among
    /// `more_windows`, `None` for the first window, and where the pointer is
    /// in it, in its pixels. A window that shows a pane window counts, one
    /// the loop hides does not.
    ///
    /// Returns `None` when the pointer is over no other window of the
    /// program.
    #[cfg(target_os = "windows")]
    fn window_under_held(&self, at: usize) -> Option<(Option<usize>, gogo_ui::PointPx)> {
        let held: Arc<Window> = self.more_windows[at].kept.window.clone()?;
        // The first window, then each other one: with its place among
        // `more_windows`, `None` for the first.
        let first = self.in_turn.window.iter().map(|window| (None, window.clone()));
        let more = self.more_windows.iter().enumerate().filter(|(other, more)| *other != at && !more.is_hidden).filter_map(|(other, more)| Some((Some(other), more.kept.window.clone()?)));
        let others: Vec<(Option<usize>, Arc<Window>)> = first.chain(more).collect();
        let windows: Vec<&Window> = others.iter().map(|(_, window)| &**window).collect();
        let (under, pointer) = crate::window_place::window_under_pointer(&held, &windows)?;
        Some((others[under].0, pointer))
    }

    /// The system moved the other window at `at`, which the pointer holds
    /// and which has pages: the pages of the window under the pointer hear
    /// where it is (`Program::window_held_here`), and the held window is
    /// see-through while one of them says that a drop there lands. The
    /// window the pointer was over before hears that it left. With the
    /// first window in turn.
    ///
    /// Needed because a tab's window held over a strip of tabs covers the
    /// strip: without a mark there, and a window that lets it show, a
    /// person cannot tell that letting go puts the tab into the strip.
    #[cfg(target_os = "windows")]
    fn held_window_moved(&mut self, at: usize) {
        let id: crate::WindowId = self.more_windows[at].id;
        let under: Option<(Option<usize>, gogo_ui::PointPx)> = self.window_under_held(at);
        let over: Option<crate::WindowId> = under.map(|(under, _)| under.map_or(crate::WindowId::FIRST, |under| self.more_windows[under].id));
        if self.held_over != over {
            self.tell_held_window_left(id);
        }
        let lands: bool = match (over, under) {
            (Some(over), Some((_, pointer))) => self.tell_window_held(over, id, Some(pointer), false),
            _ => false,
        };
        self.held_over = over;
        self.set_see_through(at, lands);
        self.ask_for_frame();
    }

    /// No other system moves a window with the pointer.
    #[cfg(not(target_os = "windows"))]
    fn held_window_moved(&mut self, _at: usize) {}

    /// Tells the program which of its windows is under the mouse, which drags
    /// a pane (`Program::tell_window_under_dragged_pane`), and outside all of
    /// them where on the desktop the pane's window opens
    /// (`new_pane_window_place`). Called before each sample of that mouse, with
    /// any window in turn.
    ///
    /// Nothing for a program with no window of its own, which another program
    /// shows: the program itself knows its one window.
    ///
    /// Gotcha: on Linux and macOS, of two windows at the same place the one
    /// the drag began in counts, then the one opened first: no system there
    /// says which is on top. On Wayland no window knows its place, and the
    /// program takes all but the window the drag began in as outside.
    pub(super) fn tell_window_under_dragged_pane(&mut self) {
        let windows: Vec<(crate::WindowId, Arc<Window>, gogo_ui::PxPerEpx)> = self.windows_on_screen();
        let Some(pointer) = self.mouse_on_screen().filter(|_| !windows.is_empty()) else { return };
        #[cfg(target_os = "windows")]
        let under: Option<(usize, gogo_ui::PointPx)> = {
            let of: Vec<&Window> = windows.iter().map(|(_, window, _)| &**window).collect();
            crate::window_place::topmost_window_at(pointer, &of)
        };
        #[cfg(not(target_os = "windows"))]
        let under: Option<(usize, gogo_ui::PointPx)> = windows.iter().enumerate().find_map(|(at, (_, window, _))| {
            // With the title the system draws: over it a person gives the drag
            // up, and gets no new window.
            let (frame, size) = (window.outer_position().ok()?, window.outer_size());
            let is_over: bool = (frame.x..frame.x + size.width as i32).contains(&pointer.x) && (frame.y..frame.y + size.height as i32).contains(&pointer.y);
            let corner = window.inner_position().ok()?;
            is_over.then(|| (at, gogo_ui::PointPx::new((pointer.x - corner.x) as f32, (pointer.y - corner.y) as f32)))
        });
        let outside: Option<NewPaneWindowPlace> = if under.is_none() { self.new_pane_window_place(pointer) } else { None };
        self.ui.program.tell_window_under_dragged_pane(under.map(|(at, inside)| (windows[at].0, inside / windows[at].2)), outside.map(|place| place.to_gogo()));
    }

    /// Where a window opens for a pane dragged to `pointer` of the desktop: its
    /// first tab under the mouse, and a quarter of the display there, half as
    /// wide and half as high. With any window in turn.
    ///
    /// Needed because a window as large as the pane was, dragged out of a
    /// maximized program, covers all the person wants to put it beside.
    ///
    /// Returns `None` when the system names no display.
    pub(super) fn new_pane_window_place(&self, pointer: winit::dpi::PhysicalPosition<i32>) -> Option<NewPaneWindowPlace> {
        let window: &Arc<Window> = self.in_turn.window.as_ref()?;
        let is_on = |display: &winit::monitor::MonitorHandle| {
            let (corner, size) = (display.position(), display.size());
            (corner.x..corner.x + size.width as i32).contains(&pointer.x) && (corner.y..corner.y + size.height as i32).contains(&pointer.y)
        };
        let display = window.available_monitors().find(is_on).or_else(|| window.current_monitor())?;
        let (size, scale): (PhysicalSize<u32>, f64) = (display.size(), display.scale_factor());
        let inside_px: PhysicalSize<u32> = PhysicalSize::new((size.width / 2).max(1), (size.height / 2).max(1));
        let grab: PointPx = NEW_PANE_WINDOW_GRAB_EPX * self.px_per_epx_at_scale(scale);
        Some(NewPaneWindowPlace {
            corner: corner_under_pointer((pointer.x, pointer.y), grab, display.position().x + size.width as i32, scale),
            size: SizeEpx::new((f64::from(inside_px.width) / scale) as f32, (f64::from(inside_px.height) / scale) as f32),
            #[cfg(target_os = "windows")]
            inside_px,
        })
    }

    /// Device px per epx of a window on a display of the system's `scale`, as
    /// large as the person has the window whose turn it is.
    pub(super) fn px_per_epx_at_scale(&self, scale: f64) -> PxPerEpx {
        let here: f64 = self.in_turn.window.as_ref().map_or(scale, |window| window.scale_factor());
        PxPerEpx(self.px_per_epx().0 * (scale / here) as f32)
    }

    /// Every window of the program that shows, the one in turn first, each
    /// with its scale.
    fn windows_on_screen(&self) -> Vec<(crate::WindowId, Arc<Window>, gogo_ui::PxPerEpx)> {
        // While another window has the turn, its place among `more_windows`
        // keeps what is the first one's.
        let id_of = |at: usize| if self.more_in_turn == Some(at) { crate::WindowId::FIRST } else { self.more_windows[at].id };
        let in_turn: crate::WindowId = self.more_in_turn.map_or(crate::WindowId::FIRST, |at| self.more_windows[at].id);
        let others = self.more_windows.iter().enumerate().filter(|(at, more)| !more.is_hidden || self.more_in_turn == Some(*at)).map(|(at, more)| (id_of(at), &more.kept));
        std::iter::once((in_turn, &self.in_turn)).chain(others).filter_map(|(id, kept)| Some((id, kept.window.clone()?, kept.screen_service.screen().px_per_epx))).collect()
    }

    /// Where the mouse is on the screen, in the screen's pixels.
    #[cfg(target_os = "windows")]
    fn mouse_on_screen(&self) -> Option<winit::dpi::PhysicalPosition<i32>> {
        crate::window_place::pointer_on_screen()
    }

    /// As on Windows, from the place of the window in turn, which has the
    /// mouse. `None` where no window knows its place (Wayland).
    #[cfg(not(target_os = "windows"))]
    fn mouse_on_screen(&self) -> Option<winit::dpi::PhysicalPosition<i32>> {
        let corner = self.in_turn.window.as_ref()?.inner_position().ok()?;
        // A point of a window that shows a pane window is moved by the pane
        // window's corner (`moved_for_pane_window`).
        let moved_by: PointEpx = self.more_in_turn.and_then(|at| self.ui.program.pane_window_view(self.more_windows[at].id)).map_or(PointEpx::ZERO, |view| view.place.origin());
        let px_per_epx: f32 = self.px_per_epx().0;
        let inside = |at: f32, moved_by: gogo_ui::Epx| (at - moved_by.0 * px_per_epx).round() as i32;
        Some(winit::dpi::PhysicalPosition::new(corner.x + inside(self.in_turn.cursor.x.0, moved_by.x), corner.y + inside(self.in_turn.cursor.y.0, moved_by.y)))
    }

    /// Tells the pages of the window that heard of the held window `held`
    /// last that the pointer left it, or let go: their mark goes.
    fn tell_held_window_left(&mut self, held: crate::WindowId) {
        if let Some(before) = self.held_over.take() {
            self.tell_window_held(before, held, None, false);
        }
    }

    /// Tells the pages of window `over` that the pointer holds window `held`
    /// over them at `pointer`, in `over`'s pixels; `None`: no more.
    /// `is_let_go`: the person let go there. A window with pages is told to
    /// the pages (`Program::window_held_here`; let go, the loop tells
    /// `window_dropped_here` itself); one that shows a pane window is
    /// offered to the Docks of other pages
    /// (`Program::show_outside_pane_landing`,
    /// `Program::drop_pane_window_outside`): those of `over`, or the page
    /// whose pane window `over` shows. With the first window in turn.
    ///
    /// Returns whether a page said a drop there lands, or took the drop.
    fn tell_window_held(&mut self, over: crate::WindowId, held: crate::WindowId, pointer: Option<gogo_ui::PointPx>, is_let_go: bool) -> bool {
        let more: Option<usize> = self.more_windows.iter().position(|more| more.id == over);
        if more.is_none() && over != crate::WindowId::FIRST {
            return false;
        }
        if let Some(more) = more {
            self.turn_to_more(more);
        }
        let at: Option<PointEpx> = pointer.map(|pointer| pointer / self.px_per_epx());
        let is_pane_window: bool = self.ui.program.pane_window_view(held).is_some();
        // In the page whose pane window `over` shows, a point of that pane
        // window lies beside the page, at the pane window's corner.
        let corner: PointEpx = self.ui.program.pane_window_view(over).map_or(PointEpx::ZERO, |view| view.place.origin());
        let in_page = |at: PointEpx| PointEpx { x: at.x + corner.x, y: at.y + corner.y };
        let lands: bool = match (is_pane_window, is_let_go, at) {
            (true, true, Some(at)) => self.ui.program.drop_pane_window_outside(held, in_page(at)),
            (true, ..) => self.ui.program.show_outside_pane_landing(held, at.map(in_page)),
            (false, ..) => self.ui.program.window_held_here(held, at.map(in_page)),
        };
        if more.is_some() {
            self.turn_to_first();
        }
        lands
    }

    /// No other system moves a window with the pointer
    /// (`WindowOptions::held_at`).
    #[cfg(not(target_os = "windows"))]
    fn held_window_let_go(&mut self, _at: usize) {}

    /// What the pointer is over, under the other window at `at`, which shows
    /// a pane window and which the pointer holds: the topmost other window
    /// of the program there, one that shows a pane window too.
    ///
    /// Needed while the system moves the window at `at` with the pointer,
    /// and when the person lets go of it: no window of the program hears
    /// where the pointer is then.
    ///
    /// Returns `None` when the pointer is over no other window of the
    /// program.
    #[cfg(target_os = "windows")]
    fn under_held_pane_window(&self, at: usize) -> Option<UnderHeldPaneWindow> {
        let (under, pointer) = self.window_under_held(at)?;
        let window: crate::WindowId = under.map_or(crate::WindowId::FIRST, |under| self.more_windows[under].id);
        let in_own_page: Option<PointEpx> = self.ui.program.is_page_of_pane_window_seen_in(self.more_windows[at].id, window).then(|| {
            let kept: &LoopWindow = under.map_or(&self.in_turn, |under| &self.more_windows[under].kept);
            let in_window: PointEpx = pointer / kept.screen_service.screen().px_per_epx;
            // A pane window's boxes lie beside the page, at its corner.
            let corner: PointEpx = self.ui.program.pane_window_view(window).map_or(PointEpx::ZERO, |view| view.place.origin());
            PointEpx { x: in_window.x + corner.x, y: in_window.y + corner.y }
        });
        Some(UnderHeldPaneWindow { window, pointer, in_own_page })
    }

    /// The system moved the other window at `at`, which shows a pane window
    /// and which the pointer holds: the page shows where the pane window
    /// lands if the person lets go now (`Program::show_pane_window_landing`),
    /// or another page under the pointer does, whose Dock takes panes from
    /// outside (`Program::show_outside_pane_landing`): a page of another
    /// window, or of a pane window of another page. The held window is
    /// see-through while it can land. With the first window in turn.
    ///
    /// Needed because the held window covers the place it lands in: without
    /// the mark, and the window that lets it show, a person drops a pane
    /// blind.
    #[cfg(target_os = "windows")]
    fn held_pane_window_moved(&mut self, at: usize) {
        let id: crate::WindowId = self.more_windows[at].id;
        let Some(view) = self.ui.program.pane_window_view(id) else { return };
        let under: Option<UnderHeldPaneWindow> = self.under_held_pane_window(at);
        let in_own_page: Option<PointEpx> = under.and_then(|under| under.in_own_page);
        let mut lands: bool = self.ui.program.in_window(view.of, |program| program.show_pane_window_landing(id, in_own_page)).unwrap_or(false);
        // Where its own page takes nothing: another page of the window
        // under the pointer may take its panes.
        let outside: Option<UnderHeldPaneWindow> = under.filter(|_| !lands);
        let outside_window: Option<crate::WindowId> = outside.map(|under| under.window);
        if self.held_over != outside_window {
            self.tell_held_window_left(id);
        }
        if let Some(under) = outside {
            lands |= self.tell_window_held(under.window, id, Some(under.pointer), false);
        }
        self.held_over = outside_window;
        self.set_see_through(at, lands);
        self.ask_for_frame();
    }

    /// No other system moves a window with the pointer.
    #[cfg(not(target_os = "windows"))]
    fn held_pane_window_moved(&mut self, _at: usize) {}

    /// Makes the other window at `at` see-through, or solid again
    /// (`window_place::set_see_through`). Nothing when it is that already.
    #[cfg(target_os = "windows")]
    fn set_see_through(&mut self, at: usize, is_see_through: bool) {
        let more: &mut MoreWindow = &mut self.more_windows[at];
        if more.is_see_through == is_see_through {
            return;
        }
        let Some(window) = more.kept.window.as_ref() else { return };
        if crate::window_place::set_see_through(window, is_see_through) {
            more.is_see_through = is_see_through;
            // Solid again, its picture is to be drawn anew.
            more.is_picture_due = true;
            window.request_redraw();
        }
    }

    /// The person let go of the other window at `at`, which shows a pane
    /// window and which the system moved with the pointer: over the window
    /// of its page, or over another pane window of that page, its panes land
    /// there (`Program::drop_pane_window`). Over another page, in its
    /// window or in a pane window of it, a Dock of that page that takes
    /// panes from outside hears of them
    /// (`Program::drop_pane_window_outside`). Anywhere else it stays a
    /// window. The mark of where it lands goes, and the window is solid
    /// again. With the first window in turn.
    ///
    /// Needed for a pane dragged out of its Dock to go into a pane window
    /// that is open already, its own page's or another's, and back into
    /// the Dock.
    #[cfg(target_os = "windows")]
    fn held_pane_window_let_go(&mut self, at: usize) {
        let id: crate::WindowId = self.more_windows[at].id;
        let Some(view) = self.ui.program.pane_window_view(id) else { return };
        let under: Option<UnderHeldPaneWindow> = self.under_held_pane_window(at);
        self.set_see_through(at, false);
        self.tell_held_window_left(id);
        let has_landed: Option<bool> = self.ui.program.in_window(view.of, |program| {
            program.show_pane_window_landing(id, None);
            under.and_then(|under| under.in_own_page).is_some_and(|in_own_page| program.drop_pane_window(id, in_own_page))
        });
        // Where its own page took nothing: a Dock of another page under
        // the pointer may take the panes.
        if let Some(under) = under.filter(|_| has_landed != Some(true)) {
            self.tell_window_held(under.window, id, Some(under.pointer), true);
        }
    }

    /// No other system moves a window with the pointer.
    #[cfg(not(target_os = "windows"))]
    fn held_pane_window_let_go(&mut self, _at: usize) {}

    /// One frame of each other window, after the first window's: its pages'
    /// frame, then its picture. `dt`: the frame's step, the first window's.
    pub(super) fn redraw_more_windows(&mut self, dt: f32) {
        self.is_more_window_moving = false;
        let mut has_pane_window: bool = false;
        for at in 0..self.more_windows.len() {
            if self.more_windows[at].is_pane_window {
                has_pane_window = true;
                continue;
            }
            self.turn_to_more(at);
            let frame: Option<bool> = self.redraw_window_in_turn(dt);
            self.is_more_window_moving |= frame == Some(true);
            self.show_the_mouse_cursor();
            self.tell_where_letters_are_composed();
            self.turn_to_first();
        }
        // After every window with pages: each pane window draws what its
        // page laid out in this frame, whichever window that page is in.
        if has_pane_window {
            for at in 0..self.more_windows.len() {
                if self.more_windows[at].is_pane_window {
                    self.redraw_pane_window(at);
                }
            }
        }
    }

    /// The mouse's place in an event of the other window at `at`, moved by
    /// the corner of the pane window that window shows: its page hears the
    /// place among its own boxes. Any other event, and any event of a window
    /// with pages, as it came.
    ///
    /// Returns `None` for an event of a pane window that is closed in the
    /// program already: nothing hears it.
    fn moved_for_pane_window(&self, at: usize, event: WindowEvent) -> Option<WindowEvent> {
        let more: &MoreWindow = &self.more_windows[at];
        if !more.is_pane_window {
            return Some(event);
        }
        let corner: PointPx = self.ui.program.pane_window_view(more.id)?.place.origin() * more.kept.screen_service.screen().px_per_epx;
        Some(match event {
            WindowEvent::CursorMoved { device_id, position } => WindowEvent::CursorMoved { device_id, position: winit::dpi::PhysicalPosition::new(position.x + f64::from(corner.x.0), position.y + f64::from(corner.y.0)) },
            event => event,
        })
    }

    /// Tells the program where on the desktop the other window at `at` is,
    /// which shows a pane window (`Program::set_pane_window_desktop_place`):
    /// its page's saved layout keeps the place for the next run. A
    /// minimized window says nothing: Windows puts it far off the desktop.
    fn tell_pane_window_desktop_place(&mut self, at: usize) {
        let more: &MoreWindow = &self.more_windows[at];
        let Some(window) = more.kept.window.as_ref().filter(|window| window.is_minimized() != Some(true)) else { return };
        let Ok(corner) = window.outer_position() else { return };
        self.ui.program.set_pane_window_desktop_place(more.id, Some(gogo_ui::dock::DesktopPoint { x: corner.x, y: corner.y }));
    }

    /// Has the other window `id` follow the pointer, which holds a button
    /// down in it (`WindowsAsk::FollowPointer`). With the first window in
    /// turn.
    ///
    /// The system moves the window from here on. The lift of the button
    /// reaches no page: what the pointer held is let go now.
    #[cfg(target_os = "windows")]
    fn follow_pointer(&mut self, id: crate::WindowId) {
        let Some(at) = self.more_windows.iter().position(|more| more.id == id) else { return };
        let Some(window) = self.more_windows[at].kept.window.clone() else { return };
        let of: crate::WindowId = self.ui.program.pane_window_view(id).map_or(id, |view| view.of);
        self.cancel_mouse_press_in(of);
        self.more_windows[at].kept.mouse_buttons = Buttons::NONE;
        match window.drag_window() {
            Ok(()) => self.held_window = Some(id),
            Err(why) => log::warn!("TURBODOT_WINDOW window `{}` does not follow the pointer: {why}", self.more_windows[at].name.as_str()),
        }
    }

    /// No other system moves a window with the pointer.
    #[cfg(not(target_os = "windows"))]
    fn follow_pointer(&mut self, _id: crate::WindowId) {}

    /// Measures the other window at `at`, which shows a pane window, and
    /// tells the program its size (`Program::set_pane_window_size`). With
    /// the first window in turn.
    ///
    /// Returns whether the window's measure changed.
    fn tell_pane_window_size(&mut self, at: usize) -> bool {
        let id: crate::WindowId = self.more_windows[at].id;
        self.turn_to_more(at);
        let is_changed: bool = self.measure_pane_window_in_turn(id);
        self.turn_to_first();
        is_changed
    }

    /// `tell_pane_window_size` for the window whose turn it is.
    fn measure_pane_window_in_turn(&mut self, id: crate::WindowId) -> bool {
        let Some(at) = self.more_in_turn else { return false };
        // During its turn the window's surface is the one `gfx` draws to.
        let config: &wgpu::SurfaceConfiguration = match self.gfx.as_ref() {
            Some(gfx) => &gfx.core.config,
            None => &self.more_windows[at].surface.config,
        };
        let screen: WholeSizePx = WholeSizePx::new(config.width, config.height);
        let readings: ScreenReadings = self.screen_readings(screen);
        self.in_turn.last_readings = Some(readings);
        let is_changed: bool = self.in_turn.screen_service.recalculate_if_needed(&readings);
        self.ui.program.set_pane_window_size(id, self.in_turn.screen_service.screen().view_epx);
        is_changed
    }

    /// One frame of the other window at `at`, which shows a pane window:
    /// it comes on the screen or leaves it with its page, and gets a picture
    /// when that may differ from the one it shows. With the first window in
    /// turn, after the frame of every window with pages.
    fn redraw_pane_window(&mut self, at: usize) {
        let id: crate::WindowId = self.more_windows[at].id;
        // Closed in the program: the loop closes its window with the next
        // asks.
        let Some(view) = self.ui.program.pane_window_view(id) else { return };
        let is_shown: bool = self.ui.program.is_pane_window_shown(id);
        let more: &mut MoreWindow = &mut self.more_windows[at];
        if more.is_hidden == is_shown {
            more.is_hidden = !is_shown;
            more.is_picture_due = true;
            if let Some(window) = &more.kept.window {
                window.set_visible(is_shown);
            }
        }
        if !is_shown {
            return;
        }
        let is_page_moving: bool = if view.of == crate::WindowId::FIRST { self.ui.is_program_busy() } else { self.more_windows.iter().any(|more| more.id == view.of && more.was_moving) };
        self.turn_to_more(at);
        self.draw_pane_window_in_turn(id, is_page_moving);
        self.show_the_mouse_cursor();
        self.tell_where_letters_are_composed_in_pane_window(view.place);
        self.turn_to_first();
    }

    /// `tell_where_letters_are_composed` for the window whose turn it is,
    /// which shows the pane window at `place`: the caret's place in that
    /// window. A caret in a part of the page that another window shows is
    /// not told.
    fn tell_where_letters_are_composed_in_pane_window(&mut self, place: RectEpx) {
        let caret: Option<RectEpx> = self.ui.program.caret_box().filter(|caret| place.contains(PointEpx { x: caret.x, y: caret.y }));
        if caret == self.in_turn.caret_told {
            return;
        }
        let (Some(window), Some(caret)) = (self.in_turn.window.as_ref(), caret) else { return };
        let px_per_epx: PxPerEpx = self.in_turn.screen_service.screen().px_per_epx;
        let corner: PointPx = PointEpx { x: caret.x - place.x, y: caret.y - place.y } * px_per_epx;
        window.set_ime_cursor_area(winit::dpi::PhysicalPosition::new(corner.x.0, corner.y.0), PhysicalSize::new((caret.w * px_per_epx).0.max(1.0), (caret.h * px_per_epx).0));
        self.in_turn.caret_told = Some(caret);
    }

    /// The picture of the window whose turn it is, which shows the pane
    /// window `id`, when that may differ from the one it shows: its page was
    /// laid out again or moves (`is_page_moving`), an event came for the
    /// window, or its surface is new or of another size.
    ///
    /// It runs no frame of any page: the page's own window did in this
    /// frame.
    fn draw_pane_window_in_turn(&mut self, id: crate::WindowId, is_page_moving: bool) -> Option<()> {
        if self.in_turn.window.as_ref().is_some_and(|window| window.is_minimized() == Some(true)) {
            return None;
        }
        let is_screen_changed: bool = self.measure_pane_window_in_turn(id);
        let gfx: &Gfx = self.gfx.as_ref()?;
        let screen: WholeSizePx = WholeSizePx::new(gfx.core.config.width, gfx.core.config.height);
        let px_per_epx: PxPerEpx = self.in_turn.screen_service.screen().px_per_epx;
        let stamp: u64 = self.ui.program.picture_stamp_of_turn();
        let more: &MoreWindow = &self.more_windows[self.more_in_turn?];
        let is_surface_new: bool = gfx.needs_configure || gfx.core.surface.is_none() || !gfx.is_surface_colored;
        if !(more.is_picture_due || gfx.pictures.is_flashing() || more.frames_drawn == 0 || is_page_moving || more.was_moving || is_screen_changed || is_surface_new || more.picture_stamp != stamp) {
            return Some(());
        }
        // Where the title bar its Dock draws is now: Windows asks at each
        // move of the mouse what is under it.
        if let Some(window) = &self.in_turn.window {
            title_bar::note_pane_window_place(&self.ui.program, id, window, px_per_epx);
        }
        self.title_pane_window_in_turn(id);
        self.present_window_in_turn(px_per_epx, screen, Shows::PaneWindow(id))?;
        let more: &mut MoreWindow = &mut self.more_windows[self.more_in_turn?];
        if more.frames_drawn == 0 {
            log::info!("TURBODOT_WINDOW window `{}`: first picture, {}x{} px", more.name.as_str(), screen.w, screen.h);
        }
        more.frames_drawn += 1;
        more.picture_stamp = stamp;
        more.is_picture_due = false;
        more.was_moving = is_page_moving;
        Some(())
    }

    /// Gives the window whose turn it is, which shows the pane window `id`,
    /// the title "<pane's name> - <program's title>" when the pane it
    /// shows has another name than at its last picture.
    ///
    /// Needed because the taskbar and the list of open windows show a
    /// window's title also where its page draws the title bar: each pane's
    /// window was named as the program there.
    ///
    /// Allocates only when the name changed.
    fn title_pane_window_in_turn(&mut self, id: crate::WindowId) {
        let Some(at) = self.more_in_turn else { return };
        let name: &str = self.ui.program.pane_window_name(id).unwrap_or("");
        let more: &mut MoreWindow = &mut self.more_windows[at];
        if more.pane_name == name {
            return;
        }
        more.pane_name.clear();
        more.pane_name.push_str(name);
        more.title = title_of_pane_window(name, &self.options.title);
        if let Some(window) = &self.in_turn.window {
            window.set_title(&more.title);
        }
    }

    /// The frame of the window whose turn it is, which is not the first, and
    /// its picture when that may differ from the one it shows
    /// (`is_picture_due_in_turn`).
    ///
    /// Returns whether its pages need another frame; `None` when a picture was
    /// due and none was shown: the window is minimized, or its screen had no
    /// room for one.
    fn redraw_window_in_turn(&mut self, dt: f32) -> Option<bool> {
        if self.in_turn.window.as_ref().is_some_and(|window| window.is_minimized() == Some(true)) {
            return None;
        }
        self.carry_out_readers_asks();
        self.sync_ime_focus();
        let gfx: &Gfx = self.gfx.as_ref()?;
        let screen: WholeSizePx = WholeSizePx::new(gfx.core.config.width, gfx.core.config.height);
        let readings: ScreenReadings = self.screen_readings(screen);
        self.in_turn.last_readings = Some(readings);
        let is_screen_changed: bool = self.in_turn.screen_service.recalculate_if_needed(&readings);
        let screen_now: Screen = *self.in_turn.screen_service.screen();
        let px_per_epx: PxPerEpx = screen_now.px_per_epx;
        let safe: EdgesEpx = screen_now.safe_with_ime_lift(self.in_turn.insets);
        self.ui.program.set_screen(&screen_now, safe);
        if is_screen_changed {
            let is_maximized: bool = self.in_turn.window.as_ref().is_some_and(|window| window.is_maximized());
            self.ui.program.set_window_maximized(is_maximized);
            self.ui.program.window_screen_changed();
        }
        let is_moving: bool = self.ui.program.frame_window_pages(screen_now.view_epx, dt);
        self.carry_out_asks();
        if let Some(window) = &self.in_turn.window {
            title_bar::note_place(&self.ui.program, window);
        }
        // Its pages, as a screen reader hears them.
        if let (Some(at), Some(reader)) = (self.more_in_turn, &mut self.in_turn.reader)
            && reader.tell(&self.ui.program, &self.more_windows[at].title)
        {
            self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
        }
        let stamp: u64 = self.ui.program.picture_stamp_of_turn();
        if !self.is_picture_due_in_turn(stamp, is_moving, is_screen_changed) {
            return Some(false);
        }
        self.present_window_in_turn(px_per_epx, screen, Shows::Pages)?;
        if let Some(at) = self.more_in_turn {
            let more: &mut MoreWindow = &mut self.more_windows[at];
            if more.frames_drawn == 0 {
                log::info!("TURBODOT_WINDOW window `{}`: first picture, {}x{} px", more.name.as_str(), screen.w, screen.h);
            }
            more.frames_drawn += 1;
            more.picture_stamp = stamp;
            more.is_picture_due = false;
            more.was_moving = is_moving;
        }
        Some(is_moving)
    }

    /// Draws the picture of the window whose turn it is, which is not the
    /// first, and shows it: `screen` px, at `px_per_epx`.
    ///
    /// Returns `None` when no picture was shown: the window's screen had no
    /// room for one, or the pane window is closed, or no pane is dragged.
    pub(super) fn present_window_in_turn(&mut self, px_per_epx: PxPerEpx, screen: WholeSizePx, shows: Shows) -> Option<()> {
        let frame: wgpu::SurfaceTexture = self.acquire_window_frame()?;
        if !self.gfx.as_ref().is_some_and(|gfx| gfx.is_surface_colored) {
            let color: [u8; 3] = self.color_with_no_frame();
            if let Some(gfx) = self.gfx.as_mut() {
                if let Some(surface) = gfx.core.surface.as_ref() {
                    window_color::color_behind_frames(surface, color);
                }
                gfx.is_surface_colored = true;
            }
        }
        let gfx: &mut Gfx = self.gfx.as_mut()?;
        match shows {
            Shows::PaneWindow(id) => {
                let lists = self.ui.program.pane_window_lists(id)?;
                gfx.core.ui_renderer.prepare_pages(&gfx.core.device, &gfx.core.queue, &lists, px_per_epx, screen, &mut self.ui.program.assets().text.borrow_mut(), self.ui.program.assets().locale.as_deref());
            }
            #[cfg(target_os = "windows")]
            Shows::DraggedPane => {
                let lists = self.ui.program.dragged_pane_lists(screen.to_size_px() / px_per_epx)?;
                gfx.core.ui_renderer.prepare_pages(&gfx.core.device, &gfx.core.queue, &lists, px_per_epx, screen, &mut self.ui.program.assets().text.borrow_mut(), self.ui.program.assets().locale.as_deref());
            }
            Shows::Pages => {
                self.ui.program.gpu_draw(&mut gfx.core.ui_renderer, &gfx.core.program_gpu);
                gfx.core.ui_renderer.prepare_pages(&gfx.core.device, &gfx.core.queue, &self.ui.program, px_per_epx, screen, &mut self.ui.program.assets().text.borrow_mut(), self.ui.program.assets().locale.as_deref());
            }
        }
        let (encoder, damage): (wgpu::CommandEncoder, ChangedParts) = gfx.draw_pages(&mut self.ui.program, &frame.texture, Some(frame.age()), self.options.background);
        gfx.core.queue.submit([encoder.finish()]);
        gfx.pictures.present(&gfx.core.queue, frame, &damage);
        if gfx.pictures.is_flashing() {
            self.awake.keep_frames(self.boot.elapsed().as_secs_f64(), FRAMES_AFTER_INPUT_SECS);
        }
        Some(())
    }

    /// Whether the window whose turn it is, which is not the first, needs a
    /// new picture: its pages look other than at its last one (`stamp`),
    /// something in it moves or just stopped, an event came for it, or its
    /// surface is new or of another size.
    ///
    /// Needed so a window that rests costs the GPU nothing while the first
    /// window draws: with Settings open, each frame of work in Storvald's
    /// window drew Settings again.
    fn is_picture_due_in_turn(&self, stamp: u64, is_moving: bool, is_screen_changed: bool) -> bool {
        let Some(more) = self.more_in_turn.map(|at| &self.more_windows[at]) else { return true };
        let is_surface_new: bool = self.gfx.as_ref().is_none_or(|gfx| gfx.needs_configure || gfx.core.surface.is_none() || !gfx.is_surface_colored);
        // A flash on it (`DebugPainting`) has to fade.
        let is_flashing: bool = self.gfx.as_ref().is_some_and(|gfx| gfx.pictures.is_flashing());
        more.is_picture_due || is_flashing || more.frames_drawn == 0 || is_moving || more.was_moving || is_screen_changed || is_surface_new || more.picture_stamp != stamp
    }
}

// The ignored tests each open real windows. Run them one at a time
// (`cargo test -p turbodot --lib <name> -- --ignored`): winit makes one event
// loop a process, and a second test fails at "an event loop".
#[cfg(test)]
mod tests {
    use std::time::{Duration, Instant};

    use winit::event_loop::EventLoop;
    use winit::platform::pump_events::EventLoopExtPumpEvents;
    #[cfg(target_os = "windows")]
    use winit::platform::windows::EventLoopBuilderExtWindows;

    use super::super::tests::{HasTitleBar, KeepsClipboard, NoHooks, test_program, ui};
    use super::*;
    use crate::screen::SizeEpx;
    use crate::{FileOnlyPage, StaysOver, WindowName, WindowOptions};

    const TOOLS: WindowName = WindowName::new("tools");

    /// Turns the loop until `is_done` says so, for twenty seconds at most.
    fn pump(event_loop: &mut EventLoop<()>, app: &mut Loop<(), NoHooks>, what: &str, is_done: impl Fn(&Loop<(), NoHooks>) -> bool) {
        let started: Instant = Instant::now();
        while !is_done(app) {
            assert!(started.elapsed() < Duration::from_secs(20), "waited twenty seconds for {what}");
            let _ = event_loop.pump_app_events(Some(Duration::from_millis(20)), app);
            app.ask_for_frame();
        }
    }

    /// A pane's window is titled by its pane, then by the program; with no
    /// name of one of the two, by the other alone.
    ///
    /// Red when the taskbar shows " - Storvald" for a pane with no name.
    #[test]
    fn a_pane_windows_title_names_the_pane_then_the_program() {
        assert_eq!(title_of_pane_window("notes.txt", "Storvald"), "notes.txt - Storvald");
        assert_eq!(title_of_pane_window("", "Storvald"), "Storvald");
        assert_eq!(title_of_pane_window("notes.txt", ""), "notes.txt");
    }

    /// A new window's title is under the mouse, and near the right edge of the
    /// display as much of it shows as a window needs to open there.
    ///
    /// Red when a file let go at the edge of the screen opens somewhere else.
    #[test]
    fn a_new_windows_title_is_under_the_mouse_and_on_the_display() {
        use gogo_ui::dock::DesktopPoint;
        let corner = |x: i32, scale: f32| corner_under_pointer((x, 300), NEW_PANE_WINDOW_GRAB_EPX * PxPerEpx(scale), 1920, f64::from(scale));
        assert_eq!(corner(1000, 1.0), DesktopPoint { x: 940, y: 282 });
        assert_eq!(corner(1000, 1.5), DesktopPoint { x: 910, y: 273 });
        assert_eq!((corner(1919, 1.0).x, corner(1919, 1.5).x), (1840, 1800), "80 and 120 px of it show");
    }

    /// The window of a tab dragged out is as large as its pane was, and no
    /// larger than a quarter of the display. The mouse stays on it.
    ///
    /// Red when a tab dragged out of a maximized program covers the screen, or
    /// its window opens beside the mouse that holds it.
    #[test]
    fn a_window_dragged_out_is_no_larger_than_said() {
        let most: SizeEpx = SizeEpx::new(960.0, 540.0);
        let held = |w: f32, h: f32, grab_x: f32| held_at_most(SizeEpx::new(w, h), PointEpx::new(grab_x, 12.0), most);
        assert_eq!(held(1800.0, 1000.0, 70.0), (most, PointEpx::new(70.0, 12.0)));
        assert_eq!(held(300.0, 1000.0, 70.0), (SizeEpx::new(300.0, 540.0), PointEpx::new(70.0, 12.0)), "one side alone");
        assert_eq!(held(1800.0, 1000.0, 1500.0).1, PointEpx::new(900.0, 12.0));
    }

    /// How long a frame of the first window takes with no second window,
    /// with one that rests, and with one whose page changes in every frame.
    /// It prints the three; it fails only when a second window that changes
    /// makes a frame take half as long again.
    ///
    /// Needed because two windows that each wait for their screen's next
    /// picture, on one thread, would draw at half the speed
    /// (docs/todo-windows.md/WN5).
    #[test]
    #[ignore = "opens two real windows, needs a GPU, and times frames"]
    fn two_windows_draw_as_fast_as_one() {
        const FRAMES: u64 = 120;
        let options: StartOptions = StartOptions { hears_earlier_runs: false, window_size: Some(SizeEpx::new(480.0, 360.0)), ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options, test_program(), NoHooks);
        #[cfg(target_os = "windows")]
        let mut event_loop: EventLoop<()> = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        #[cfg(not(target_os = "windows"))]
        let mut event_loop: EventLoop<()> = EventLoop::builder().build().expect("an event loop");
        pump(&mut event_loop, &mut app, "the first window's pictures", |app| app.frames_drawn >= 10);
        // Milliseconds a frame of the first window, over `FRAMES` of them.
        // `changes`: writes another text into the second window's page
        // before each frame.
        let mut time = |app: &mut Loop<(), NoHooks>, changes: Option<crate::WindowId>| -> f64 {
            let (from, started): (u64, Instant) = (app.frames_drawn, Instant::now());
            let mut wrote: u64 = 0;
            while app.frames_drawn < from + FRAMES {
                assert!(started.elapsed() < Duration::from_secs(30), "waited thirty seconds for {FRAMES} frames");
                if let Some(id) = changes.filter(|_| wrote <= app.frames_drawn) {
                    wrote = app.frames_drawn + 1;
                    let words: String = format!("Frame {wrote}");
                    app.ui.program.in_window(id, |program| program.with_page::<FileOnlyPage>(|_, host| host.ui.set_text(ui::loop_test_page::NAMES.words, &words)));
                }
                let _ = event_loop.pump_app_events(Some(Duration::ZERO), app);
                app.ask_for_frame();
            }
            started.elapsed().as_secs_f64() * 1000.0 / FRAMES as f64
        };
        let alone_ms: f64 = time(&mut app, None);
        let tools: WindowOptions = WindowOptions { title: "Tools".to_string(), size: SizeEpx::new(400.0, 500.0), stays_over: StaysOver::Opener, remembers_place: false, held_at: None };
        assert!(app.ui.program.with_page::<FileOnlyPage>(|_, host| host.nav.show_window(TOOLS, tools, || FileOnlyPage::new(&ui::loop_test_page::PAGE))));
        let _ = time(&mut app, None);
        let id: crate::WindowId = app.more_windows[0].id;
        let second_before: u64 = app.more_windows[0].frames_drawn;
        let resting_ms: f64 = time(&mut app, None);
        let rested: u64 = app.more_windows[0].frames_drawn - second_before;
        let second_before: u64 = app.more_windows[0].frames_drawn;
        let changing_ms: f64 = time(&mut app, Some(id));
        let changed: u64 = app.more_windows[0].frames_drawn - second_before;
        println!("TURBODOT_TWO_WINDOWS ms a frame of the first window: alone {alone_ms:.2}, second resting {resting_ms:.2} ({rested} pictures of it), second changing {changing_ms:.2} ({changed} pictures of it)");
        assert!(changed >= FRAMES / 2, "the second window got {changed} pictures in {FRAMES} frames");
        assert!(changing_ms < alone_ms * 1.5, "a second window that changes: {changing_ms:.2} ms a frame, {alone_ms:.2} alone");
    }

    /// Two windows whose pages each draw their title bar both draw on.
    ///
    /// Needed because Storvald closed at a click on Settings: the second
    /// window got its reader's procedure under its title bar's, the first
    /// window has them the other way round, and the title bar's procedure
    /// keeps ONE procedure to hand messages on to. The first window's two
    /// then called each other without end.
    ///
    /// Red, as a test run that ends with no result (stack overflow), when the
    /// two windows get their procedures in different orders.
    #[test]
    #[ignore = "opens two real windows and needs a GPU"]
    fn two_windows_each_draw_their_title_bar() {
        let options: StartOptions = StartOptions { hears_earlier_runs: false, window_size: Some(SizeEpx::new(480.0, 360.0)), ..StartOptions::default() };
        let program: Program<()> = Program::new(&ui::BUILT, (), HasTitleBar).expect("the test page can be shown");
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options, program, NoHooks);
        #[cfg(target_os = "windows")]
        let mut event_loop: EventLoop<()> = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        #[cfg(not(target_os = "windows"))]
        let mut event_loop: EventLoop<()> = EventLoop::builder().build().expect("an event loop");
        pump(&mut event_loop, &mut app, "the first window's pictures", |app| app.frames_drawn >= 3);
        let tools: WindowOptions = WindowOptions { title: "Tools".to_string(), size: SizeEpx::new(400.0, 500.0), stays_over: StaysOver::Opener, remembers_place: false, held_at: None };
        assert!(app.ui.program.with_page::<HasTitleBar>(|_, host| host.nav.show_window(TOOLS, tools, || HasTitleBar)));
        pump(&mut event_loop, &mut app, "the second window's picture", |app| app.more_windows.first().is_some_and(|more| more.frames_drawn >= 1));
        let first_before: u64 = app.frames_drawn;
        pump(&mut event_loop, &mut app, "the first window drawing on", |app| app.frames_drawn >= first_before + 5);
        assert!(app.in_turn.reader.is_some() && app.more_windows[0].kept.reader.is_some(), "both windows have a reader: the order of the procedures is what this test is for");
        #[cfg(target_os = "windows")]
        {
            let hwnd = |window: Option<&Arc<Window>>| window_color::hwnd_of(window.expect("a window")).expect("its handle");
            assert!(title_bar::is_on(hwnd(app.in_turn.window.as_ref())) && title_bar::is_on(hwnd(app.more_windows[0].kept.window.as_ref())));
        }
    }

    /// A pane moved into a pane window gets a real window: the loop draws the
    /// pane there, a click in it reaches the page in the pane, the window
    /// sized lays the pane out again, and the window closed puts the pane
    /// back into its Dock. The program has one window with pages all along.
    ///
    /// Red when a pane dragged to another monitor shows no window, a click
    /// in that window does nothing, or the pane is gone with its window.
    #[test]
    #[ignore = "opens two real windows and needs a GPU"]
    fn a_pane_window_opens_takes_a_click_and_closes() {
        use crate::program::pane_windows_test::{DockPage, InsidePage};
        const DOCK: ui::dock_test_page::Names = ui::dock_test_page::NAMES;
        let options: StartOptions = StartOptions { hears_earlier_runs: false, window_size: Some(SizeEpx::new(640.0, 480.0)), ..StartOptions::default() };
        let program: Program<()> = Program::new(&ui::BUILT, (), DockPage).expect("the test page can be shown");
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options, program, NoHooks);
        #[cfg(target_os = "windows")]
        let mut event_loop: EventLoop<()> = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        #[cfg(not(target_os = "windows"))]
        let mut event_loop: EventLoop<()> = EventLoop::builder().build().expect("an event loop");
        pump(&mut event_loop, &mut app, "the first window's pictures", |app| app.frames_drawn >= 3);
        // Where the page in the pane "Shown" is laid out: its corner.
        let inside = |app: &Loop<(), NoHooks>| -> PointEpx { app.ui.program.child_page_ui(DOCK.content).expect("the page in the pane").layout().expect("laid out").rect(gogo_ui::NodeId::new(0)).origin() };
        assert!(app.ui.program.with_page::<DockPage>(|_, host| host.ui.set_visible(DOCK.notes, false)));
        let first_before: u64 = app.frames_drawn;
        pump(&mut event_loop, &mut app, "the pane \"Shown\" in the Dock", |app| app.frames_drawn >= first_before + 3);
        let in_dock: PointEpx = inside(&app);
        assert!(in_dock.x < Epx(640.0), "{in_dock:?}");

        assert!(app.ui.program.with_page::<DockPage>(|_, host| assert!(host.ui.move_pane_to_window(DOCK.shown, SizeEpx::new(400.0, 500.0)).is_some())));
        pump(&mut event_loop, &mut app, "the pane window's picture", |app| app.more_windows.first().is_some_and(|more| more.frames_drawn >= 1));
        assert_eq!((app.more_windows.len(), app.ui.program.window_count(), app.more_in_turn), (1, 1, None));
        let id: crate::WindowId = app.more_windows[0].id;
        let view: crate::PaneWindowView = app.ui.program.pane_window_view(id).expect("the window shows a pane window");
        let window: Arc<Window> = app.more_windows[0].kept.window.clone().expect("its window");
        let scale: f32 = window.scale_factor() as f32;
        let px = |epx: Epx| (epx.0 * scale).round();
        assert_eq!((px(view.place.w), px(view.place.h)), (window.inner_size().width as f32, window.inner_size().height as f32), "the pane window is as large as the inside of its window");
        assert!(view.place.x >= Epx(gogo_ui::dock::PANE_WINDOWS_APART_EPX) && inside(&app).x == view.place.x, "the page in the pane lies in the pane window: {:?}", inside(&app));

        // A click on the field of the page in the pane, where the window
        // shows it.
        let field: PointEpx = app.ui.program.child_page_ui(DOCK.content).expect("the page in the pane").layout().expect("laid out").rect(ui::loop_test_page::NAMES.field).center();
        let in_window = winit::dpi::PhysicalPosition::new(f64::from(px(field.x - view.place.x)), f64::from(px(field.y - view.place.y)));
        let device_id: winit::event::DeviceId = winit::event::DeviceId::dummy();
        app.more_window_event(0, WindowEvent::CursorMoved { device_id, position: in_window });
        app.more_window_event(0, WindowEvent::MouseInput { device_id, state: ElementState::Pressed, button: MouseButton::Left });
        app.more_window_event(0, WindowEvent::MouseInput { device_id, state: ElementState::Released, button: MouseButton::Left });
        let first_before: u64 = app.frames_drawn;
        pump(&mut event_loop, &mut app, "the frame after the click", |app| app.frames_drawn >= first_before + 2);
        assert_eq!(app.ui.program.child_page_ui(DOCK.content).expect("the page in the pane").input.focused(), Some(ui::loop_test_page::NAMES.field), "the click reached the field");
        assert!(app.ui.program.page::<InsidePage>().is_none(), "the page in the pane is a child page, not one of a window");

        // The window made larger: the pane window follows.
        let _ = window.request_inner_size(PhysicalSize::new(window.inner_size().width + 120, window.inner_size().height));
        let wide: Epx = view.place.w + Epx(100.0 / scale);
        pump(&mut event_loop, &mut app, "the wider pane window", |app| app.ui.program.pane_window_view(id).is_some_and(|view| view.place.w > wide));

        // The person closes the window: the pane is back in its Dock.
        app.more_window_event(0, WindowEvent::CloseRequested);
        pump(&mut event_loop, &mut app, "the pane window's window to close", |app| app.more_windows.is_empty());
        let first_before: u64 = app.frames_drawn;
        pump(&mut event_loop, &mut app, "the Dock's layout", |app| app.frames_drawn >= first_before + 3);
        assert!(app.ui.program.pane_window_views().is_empty());
        assert_eq!(inside(&app), in_dock, "back where it was");
    }

    /// A pane window's real window has the title bar its Dock draws, and
    /// none of Windows': Windows is told that the bar's free room moves the
    /// window, that its button that maximizes is one, and that the rest is
    /// the page's. Moved by that bar, the window counts as held by the
    /// pointer until the lift. Its title, which the taskbar shows, names
    /// the pane and then the program.
    ///
    /// Red when a pane's window keeps Windows' title bar over the Dock's
    /// one, when the Dock's bar does not move the window, when a window
    /// moved by its bar over the Dock shows no mark and lands nowhere, and
    /// when the taskbar names a pane's window as the program.
    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "opens two real windows and needs a GPU"]
    fn a_pane_windows_real_window_has_its_docks_title_bar() {
        use crate::program::pane_windows_test::DockPage;
        use crate::title_bar::TitleBarPart;
        const DOCK: ui::dock_test_page::Names = ui::dock_test_page::NAMES;

        let options: StartOptions = StartOptions { hears_earlier_runs: false, window_size: Some(SizeEpx::new(640.0, 480.0)), ..StartOptions::default() };
        let program: Program<()> = Program::new(&ui::BUILT, (), DockPage).expect("the test page can be shown");
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options, program, NoHooks);
        let mut event_loop: EventLoop<()> = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        pump(&mut event_loop, &mut app, "the first window's pictures", |app| app.frames_drawn >= 3);
        assert!(app.ui.program.with_page::<DockPage>(|_, host| assert!(host.ui.move_pane_to_window(DOCK.shown, SizeEpx::new(400.0, 300.0)).is_some())));
        pump(&mut event_loop, &mut app, "the pane window's pictures", |app| app.more_windows.first().is_some_and(|more| more.frames_drawn >= 2));
        let id: crate::WindowId = app.more_windows[0].id;
        let window: Arc<Window> = app.more_windows[0].kept.window.clone().expect("its window");
        assert!(title_bar::is_on(window_color::hwnd_of(&window).expect("its handle")), "Windows' title bar is off");
        assert!(!title_bar::is_on(window_color::hwnd_of(app.in_turn.window.as_ref().expect("the first window")).expect("its handle")), "the first window's page draws none, and keeps Windows'");
        assert_eq!(window.title(), "Shown - TurboDot", "the taskbar names the pane, then the program");

        // Points of the bar, in epx of the window: it is as wide as its
        // window, its three buttons 46 epx each at its right.
        let view: crate::PaneWindowView = app.ui.program.pane_window_view(id).expect("the window shows a pane window");
        let scale: f32 = window.scale_factor() as f32;
        let told = |x: f32, y: f32| title_bar::part_told_at(&window, ((x * scale).round() as i32, (y * scale).round() as i32));
        let right: f32 = view.place.w.0;
        assert_eq!(told(100.0, 18.0), Some(TitleBarPart::MovesWindow), "the free room of the bar");
        assert_eq!(told(right - 69.0, 18.0), Some(TitleBarPart::Maximize));
        assert_eq!((told(right - 115.0, 18.0), told(right - 23.0, 18.0)), (None, None), "the buttons that minimize and close take their own press");
        assert_eq!(told(100.0, 100.0), None, "under the bar");

        // Windows moves the window by its bar: the pointer holds it.
        assert_eq!(app.held_window, None);
        title_bar::count_as_moved_by_its_bar(&window, true);
        app.more_window_event(0, WindowEvent::Moved(winit::dpi::PhysicalPosition::new(40, 40)));
        assert_eq!(app.held_window, Some(id));
        title_bar::count_as_moved_by_its_bar(&window, false);
        let device_id: winit::event::DeviceId = winit::event::DeviceId::dummy();
        app.more_window_event(0, WindowEvent::MouseInput { device_id, state: ElementState::Released, button: MouseButton::Left });
        assert_eq!((app.held_window, app.more_windows.len()), (None, 1), "let go where no Dock is: it stays a window");
        // A move that is none by its bar, as by the keys.
        app.more_window_event(0, WindowEvent::Moved(winit::dpi::PhysicalPosition::new(60, 60)));
        assert_eq!(app.held_window, None);
    }

    /// A pane window's window made see-through says so, goes on getting
    /// pictures, and is solid again after.
    ///
    /// Red when the system refuses a see-through window that the GPU draws
    /// into, or when such a window gets no picture any more: a person who
    /// holds a pane's window over the Dock then sees a window that froze.
    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "opens two real windows and needs a GPU"]
    fn a_pane_window_made_see_through_is_drawn_on() {
        use crate::program::pane_windows_test::DockPage;
        use crate::window_place::is_see_through;
        const DOCK: ui::dock_test_page::Names = ui::dock_test_page::NAMES;

        let options: StartOptions = StartOptions { hears_earlier_runs: false, window_size: Some(SizeEpx::new(640.0, 480.0)), ..StartOptions::default() };
        let program: Program<()> = Program::new(&ui::BUILT, (), DockPage).expect("the test page can be shown");
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options, program, NoHooks);
        let mut event_loop: EventLoop<()> = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        pump(&mut event_loop, &mut app, "the first window's pictures", |app| app.frames_drawn >= 3);
        assert!(app.ui.program.with_page::<DockPage>(|_, host| assert!(host.ui.move_pane_to_window(DOCK.shown, SizeEpx::new(400.0, 300.0)).is_some())));
        pump(&mut event_loop, &mut app, "the pane window's picture", |app| app.more_windows.first().is_some_and(|more| more.frames_drawn >= 1));
        let window: Arc<Window> = app.more_windows[0].kept.window.clone().expect("its window");
        assert!(!is_see_through(&window));

        for (is_on, what) in [(true, "a picture of the see-through window"), (false, "a picture of the window solid again")] {
            app.set_see_through(0, is_on);
            assert_eq!((is_see_through(&window), app.more_windows[0].is_see_through), (is_on, is_on));
            let before: u64 = app.more_windows[0].frames_drawn;
            pump(&mut event_loop, &mut app, what, |app| app.more_windows[0].frames_drawn > before);
        }
    }

    /// A pane window opens where its page's saved layout says its window
    /// was, when a screen shows that place. A place that no screen shows,
    /// as after a monitor was taken away, is not taken: the window opens on
    /// a screen.
    ///
    /// Red when a pane that was on a second monitor opens in a corner at the
    /// next start, or opens where no screen is and cannot be reached.
    #[test]
    #[ignore = "opens two real windows and needs a GPU"]
    fn a_pane_window_opens_at_its_saved_place_when_a_screen_shows_it() {
        use gogo_ui::dock::DesktopPoint;
        use winit::dpi::PhysicalPosition;

        use crate::program::pane_windows_test::DockPage;
        const DOCK: ui::dock_test_page::Names = ui::dock_test_page::NAMES;

        /// Moves the pane "Shown" into a pane window, saves the page's layout
        /// with that window at `at`, closes the window and puts the layout
        /// back.
        ///
        /// Returns where the window that then opens is, which it closes.
        fn opened_at(app: &mut Loop<(), NoHooks>, event_loop: &mut EventLoop<()>, at: DesktopPoint) -> PhysicalPosition<i32> {
            assert!(app.ui.program.with_page::<DockPage>(|_, host| assert!(host.ui.move_pane_to_window(DOCK.shown, SizeEpx::new(400.0, 300.0)).is_some())));
            pump(event_loop, app, "the pane window's picture", |app| app.more_windows.first().is_some_and(|more| more.frames_drawn >= 1));
            let id: crate::WindowId = app.more_windows[0].id;
            app.ui.program.set_pane_window_desktop_place(id, Some(at));
            let mut saved: Option<gogo_ui::SavedLayout> = None;
            assert!(app.ui.program.with_page::<DockPage>(|_, host| saved = Some(host.ui.save_layout())));
            app.ui.program.close_pane_window(id);
            pump(event_loop, app, "the pane window's window to close", |app| app.more_windows.is_empty());
            let saved: gogo_ui::SavedLayout = saved.expect("the page was there");
            assert!(app.ui.program.with_page::<DockPage>(|_, host| host.ui.restore_layout(&saved)));
            pump(event_loop, app, "the pane window of the saved layout", |app| app.more_windows.first().is_some_and(|more| more.frames_drawn >= 1));
            let corner: PhysicalPosition<i32> = app.more_windows[0].kept.window.as_ref().expect("its window").outer_position().expect("Windows says where a window is");
            let id: crate::WindowId = app.more_windows[0].id;
            app.ui.program.close_pane_window(id);
            pump(event_loop, app, "the second pane window's window to close", |app| app.more_windows.is_empty());
            corner
        }

        let options: StartOptions = StartOptions { hears_earlier_runs: false, window_size: Some(SizeEpx::new(640.0, 480.0)), ..StartOptions::default() };
        let program: Program<()> = Program::new(&ui::BUILT, (), DockPage).expect("the test page can be shown");
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options, program, NoHooks);
        #[cfg(target_os = "windows")]
        let mut event_loop: EventLoop<()> = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        #[cfg(not(target_os = "windows"))]
        let mut event_loop: EventLoop<()> = EventLoop::builder().build().expect("an event loop");
        pump(&mut event_loop, &mut app, "the first window's pictures", |app| app.frames_drawn >= 3);
        assert!(app.ui.program.with_page::<DockPage>(|_, host| host.ui.set_visible(DOCK.notes, false)));
        let first_before: u64 = app.frames_drawn;
        pump(&mut event_loop, &mut app, "the pane \"Shown\" in the Dock", |app| app.frames_drawn >= first_before + 3);

        let screen = app.in_turn.window.as_ref().expect("the first window").current_monitor().expect("it is on a screen");
        let on_screen: DesktopPoint = DesktopPoint { x: screen.position().x + 160, y: screen.position().y + 120 };
        let corner: PhysicalPosition<i32> = opened_at(&mut app, &mut event_loop, on_screen);
        assert_eq!((corner.x, corner.y), (on_screen.x, on_screen.y), "where the layout says");

        let nowhere: DesktopPoint = DesktopPoint { x: -30_000, y: -30_000 };
        let corner: PhysicalPosition<i32> = opened_at(&mut app, &mut event_loop, nowhere);
        let is_on_a_screen: bool = app.in_turn.window.as_ref().expect("the first window").available_monitors().any(|screen| {
            let (from, size) = (screen.position(), screen.size());
            // A window's frame reaches some pixels past what it shows.
            (from.x - 16..from.x + size.width as i32).contains(&corner.x) && (from.y - 16..from.y + size.height as i32).contains(&corner.y)
        });
        assert!(is_on_a_screen, "a place no screen shows is not taken: {corner:?}");
    }

    /// The flash of a part painted anew (`DebugPainting::flash_repaints`) fades
    /// with nobody at the program, in its first window and in a second one.
    /// Then the program rests.
    ///
    /// Red when no frame comes after the one that flashed: the color stays on
    /// the window; and when the fading flashes again: the program never rests.
    #[test]
    #[ignore = "opens two real windows and needs a GPU"]
    fn a_flash_fades_and_the_program_rests() {
        let debug_painting = crate::DebugPainting { repaint_everything: false, flash_repaints: true };
        let options: StartOptions = StartOptions { hears_earlier_runs: false, window_size: Some(SizeEpx::new(480.0, 600.0)), debug_painting, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options, test_program(), NoHooks);
        #[cfg(target_os = "windows")]
        let mut event_loop: EventLoop<()> = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        #[cfg(not(target_os = "windows"))]
        let mut event_loop: EventLoop<()> = EventLoop::builder().build().expect("an event loop");
        pump(&mut event_loop, &mut app, "the first window's pictures", |app| app.frames_drawn >= 3);
        let tools: WindowOptions = WindowOptions { title: "Tools".to_string(), size: SizeEpx::new(400.0, 500.0), stays_over: StaysOver::Opener, remembers_place: false, held_at: None };
        assert!(app.ui.program.with_page::<FileOnlyPage>(|_, host| host.nav.show_window(TOOLS, tools, || FileOnlyPage::new(&ui::loop_test_page::PAGE))));
        pump(&mut event_loop, &mut app, "the second window's picture", |app| app.more_windows.first().is_some_and(|more| more.frames_drawn >= 1));
        // Whether the first window and the second flash.
        let flashing = |app: &Loop<(), NoHooks>| (app.gfx.as_ref().is_some_and(|gfx| gfx.pictures.is_flashing()), app.more_windows[0].surface.pictures.is_flashing());
        // Until both rest, with no frame asked for; then a while more.
        let mut rest = |app: &mut Loop<(), NoHooks>, what: &str| {
            let (started, mut last): (Instant, (u64, Instant)) = (Instant::now(), (0, Instant::now()));
            while last.1.elapsed() < Duration::from_millis(400) {
                assert!(started.elapsed() < Duration::from_secs(20), "{what}: frames never stop, flashing {:?}", flashing(app));
                let _ = event_loop.pump_app_events(Some(Duration::from_millis(20)), app);
                if app.frames_drawn != last.0 {
                    last = (app.frames_drawn, Instant::now());
                }
            }
            assert_eq!(flashing(app), (false, false), "{what}");
        };
        rest(&mut app, "after the start");
        let id: crate::WindowId = app.more_windows[0].id;
        for window in [crate::WindowId::FIRST, id] {
            let before: (u64, u64) = (app.frames_drawn, app.more_windows[0].frames_drawn);
            assert_eq!(app.ui.program.in_window(window, |program| program.with_page::<FileOnlyPage>(|_, host| host.ui.set_text(ui::loop_test_page::NAMES.words, "Changed"))), Some(true));
            app.ask_for_frame();
            rest(&mut app, "after a change");
            let drawn: (u64, u64) = (app.frames_drawn - before.0, app.more_windows[0].frames_drawn - before.1);
            // Half a second of frames of the window that changed.
            assert!(if window == id { drawn.1 } else { drawn.0 } > 10, "window {window:?} drew {drawn:?} frames");
        }
    }

    /// A page opens a second window: the loop makes a real one, draws the
    /// window's page into it frame after frame, and closes it when a page of
    /// it asks.
    ///
    /// Red when the window never opens, gets no picture, or stays open.
    #[test]
    #[ignore = "opens two real windows and needs a GPU"]
    fn a_second_window_opens_gets_pictures_and_closes() {
        let options: StartOptions = StartOptions { hears_earlier_runs: false, window_size: Some(SizeEpx::new(480.0, 360.0)), ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options, test_program(), NoHooks);
        #[cfg(target_os = "windows")]
        let mut event_loop: EventLoop<()> = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        #[cfg(not(target_os = "windows"))]
        let mut event_loop: EventLoop<()> = EventLoop::builder().build().expect("an event loop");
        pump(&mut event_loop, &mut app, "the first window's pictures", |app| app.frames_drawn >= 3);
        let tools: WindowOptions = WindowOptions { title: "Tools".to_string(), size: SizeEpx::new(400.0, 500.0), stays_over: StaysOver::Opener, remembers_place: false, held_at: None };
        assert!(app.ui.program.with_page::<FileOnlyPage>(|_, host| host.nav.show_window(TOOLS, tools, || FileOnlyPage::new(&ui::loop_test_page::PAGE))));
        pump(&mut event_loop, &mut app, "the second window's picture", |app| app.more_windows.first().is_some_and(|more| more.frames_drawn >= 1));
        let first_before: u64 = app.frames_drawn;
        pump(&mut event_loop, &mut app, "the first window drawing on", |app| app.frames_drawn >= first_before + 3);
        assert_eq!((app.more_windows.len(), app.ui.program.window_count(), app.more_in_turn), (1, 2, None));
        let id: crate::WindowId = app.more_windows[0].id;
        // A window that rests gets no picture while the first one draws on.
        // The page's way in may still play: until two frames of the first
        // window pass with none of the second.
        let rests = |app: &mut Loop<(), NoHooks>, event_loop: &mut EventLoop<()>| -> bool {
            let (first, second): (u64, u64) = (app.frames_drawn, app.more_windows[0].frames_drawn);
            pump(event_loop, app, "two more frames of the first window", |app| app.frames_drawn >= first + 2);
            app.more_windows[0].frames_drawn == second
        };
        let started: Instant = Instant::now();
        while !rests(&mut app, &mut event_loop) {
            assert!(started.elapsed() < Duration::from_secs(20), "the second window never rests: it is drawn in every frame of the first");
        }
        // What a page of it shows changes: its next picture comes.
        let rested: u64 = app.more_windows[0].frames_drawn;
        assert_eq!(app.ui.program.in_window(id, |program| program.with_page::<FileOnlyPage>(|_, host| host.ui.set_text(ui::loop_test_page::NAMES.words, "Changed"))), Some(true));
        pump(&mut event_loop, &mut app, "the changed window's picture", |app| app.more_windows[0].frames_drawn > rested);
        // A page of the second window closes its own window.
        assert_eq!(app.ui.program.in_window(id, |program| program.with_page::<FileOnlyPage>(|_, host| host.platform.close_window())), Some(true));
        app.carry_out_asks();
        pump(&mut event_loop, &mut app, "the second window to close", |app| app.more_windows.is_empty());
        assert_eq!(app.ui.program.window_count(), 1);
        let first_after: u64 = app.frames_drawn;
        pump(&mut event_loop, &mut app, "the first window drawing on", |app| app.frames_drawn >= first_after + 2);

        // A window whose page draws its title bar has no title bar of
        // Windows' own, while the first window, whose page draws none, keeps
        // its.
        let tools: WindowOptions = WindowOptions { title: "Tools".to_string(), size: SizeEpx::new(400.0, 500.0), stays_over: StaysOver::Opener, remembers_place: false, held_at: None };
        assert!(app.ui.program.with_page::<FileOnlyPage>(|_, host| host.nav.show_window(TOOLS, tools, || HasTitleBar)));
        pump(&mut event_loop, &mut app, "the window with its own title bar", |app| app.more_windows.first().is_some_and(|more| more.frames_drawn >= 1));
        #[cfg(target_os = "windows")]
        {
            let hwnd = |window: Option<&Arc<Window>>| window_color::hwnd_of(window.expect("a window")).expect("its handle");
            let (first, tools): (isize, isize) = (hwnd(app.in_turn.window.as_ref()), hwnd(app.more_windows[0].kept.window.as_ref()));
            assert!(title_bar::is_on(tools) && !title_bar::is_on(first));
            let id: crate::WindowId = app.more_windows[0].id;
            app.ui.program.close_window(id);
            app.ui.program.in_window(crate::WindowId::FIRST, |program| program.with_page::<FileOnlyPage>(|_, host| host.nav.close_window(&TOOLS)));
            // The program's window is gone already: the loop drops its own.
            assert_eq!(app.ui.program.window_count(), 1);
            let _ = tools;
        }
    }
}
