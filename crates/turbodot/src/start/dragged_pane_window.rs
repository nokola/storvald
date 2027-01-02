//! The window that goes along with the mouse while a person drags a row or a
//! tab as a pane outside the program's windows
//! (`Program::is_pane_dragged_as_window`): a title bar with the pane's icon and
//! name, and an empty page.
//!
//! Needed so the person sees what they hold over the desktop, where it opens
//! and how large, as with a tab dragged out. Nothing is opened for it before
//! the person lets go: a terminal dragged out and given up with Esc never ran.
//!
//! Windows alone: no other system lets a program place its window at the mouse
//! at every step.
//!
//! Mechanism: the system goes on sending the mouse to the window the drag began
//! in, so the loop moves this one itself. The mouse, and the question which
//! window is under it, pass through this window.

use super::more_windows::{NewPaneWindowPlace, Shows, WindowSurface};
use super::*;

/// How long the window stays after the person let go when no window comes for
/// the pane: the page took it, and opened nothing.
const STAYS_WITH_NO_WINDOW: Duration = Duration::from_millis(150);
/// How long it waits for the first picture of the window that came.
const STAYS_FOR_FIRST_PICTURE: Duration = Duration::from_secs(1);

pub(super) struct DraggedPaneWindow {
    surface: WindowSurface,
    /// During its own draw the first window is here instead. `None`: the
    /// system gave none, and none is asked for again in this drag.
    window: Option<Arc<Window>>,
    is_shown: bool,
    is_picture_due: bool,
    /// The newest of the program's windows while the drag went on: one opened
    /// after it is the pane's own.
    newest_window: u32,
    /// When the drag ended; `None` while it goes on.
    ended_at: Option<Instant>,
}

/// Whether the window of a dragged pane goes, `since_end` after the drag ended.
/// `has_picture`: whether the pane's own window, which came since, shows its
/// first picture; `None`: none came. `is_opening`: one may still come
/// (`Program::is_dragged_pane_opening`).
///
/// Needed so the person who lets go sees the pane's window in place of this
/// one, with no moment of bare desktop between the two.
fn is_done(has_picture: Option<bool>, is_opening: bool, since_end: Duration) -> bool {
    match has_picture {
        Some(has_picture) => has_picture || since_end > STAYS_FOR_FIRST_PICTURE,
        None => !is_opening || since_end > STAYS_WITH_NO_WINDOW,
    }
}

impl<A: App, H: Hooks<A>> Loop<A, H> {
    /// Opens, moves, hides or closes the window of a dragged pane, as the drag
    /// stands now. Called after every event, with the first window in turn.
    pub(super) fn follow_dragged_pane(&mut self, event_loop: &ActiveEventLoop) {
        if self.ui.program.is_pane_dragged_as_window() {
            return self.move_dragged_pane_window(event_loop);
        }
        let Some(dragged) = self.dragged_pane_window.as_mut() else { return };
        if self.ui.program.is_pane_dragged() {
            // Over a window of the program: the name beside the mouse shows
            // there.
            if let Some(window) = dragged.window.as_ref().filter(|_| dragged.is_shown) {
                crate::window_place::hide(window);
            }
            dragged.is_shown = false;
            return;
        }
        let newest_before: u32 = dragged.newest_window;
        let of_pane: Option<&MoreWindow> = self.more_windows.iter().find(|more| more.is_pane_window_after(newest_before));
        let since_end: Duration = dragged.ended_at.get_or_insert_with(Instant::now).elapsed();
        if dragged.is_shown && !is_done(of_pane.map(MoreWindow::has_picture), self.ui.program.is_dragged_pane_opening(), since_end) {
            return self.ask_for_frame();
        }
        if let Some(window) = &dragged.window {
            title_bar::forget(window);
        }
        self.dragged_pane_window = None;
    }

    fn move_dragged_pane_window(&mut self, event_loop: &ActiveEventLoop) {
        let Some(place) = crate::window_place::pointer_on_screen().and_then(|pointer| self.new_pane_window_place(pointer)) else { return };
        if self.dragged_pane_window.is_none() {
            self.dragged_pane_window = self.open_dragged_pane_window(event_loop, &place);
        }
        let newest_window: u32 = self.more_windows.iter().map(|more| more.id().0).max().unwrap_or(0);
        let Some(dragged) = self.dragged_pane_window.as_mut() else { return };
        dragged.newest_window = newest_window;
        // Left from a drag that just ended: it has that one's name.
        if dragged.ended_at.take().is_some() {
            dragged.is_picture_due = true;
        }
        let Some(window) = &dragged.window else { return };
        crate::window_place::show_over_all(window, (place.corner.x, place.corner.y), place.inside_px);
        dragged.is_shown = true;
        if dragged.is_picture_due || dragged.surface.size() != window.inner_size() {
            dragged.is_picture_due = true;
            self.ask_for_frame();
        }
    }

    /// Makes the window, hidden, at `place`.
    ///
    /// Returns `None` with no GPU to draw it.
    fn open_dragged_pane_window(&mut self, event_loop: &ActiveEventLoop, place: &NewPaneWindowPlace) -> Option<DraggedPaneWindow> {
        use winit::platform::windows::WindowAttributesExtWindows;

        let config: wgpu::SurfaceConfiguration = self.gfx.as_ref()?.core.config.clone();
        let attrs = Window::default_attributes()
            .with_title(self.options.title.as_str())
            .with_visible(false)
            .with_active(false)
            .with_skip_taskbar(true)
            .with_inner_size(place.inside_px)
            .with_position(winit::dpi::PhysicalPosition::new(place.corner.x, place.corner.y));
        let window: Option<Arc<Window>> = match event_loop.create_window(attrs) {
            Ok(window) => Some(Arc::new(window)),
            Err(why) => {
                log::warn!("TURBODOT_WINDOW the window of a dragged pane does not open: {why}");
                None
            }
        };
        if let Some(window) = &window {
            // The frame the pane's own window gets, so that one takes this
            // one's place to the pixel.
            title_bar::take_title_bar_off(window);
            window_color::fill(window, self.color_with_no_frame());
            crate::window_place::let_mouse_through(window);
        }
        Some(DraggedPaneWindow { surface: WindowSurface::new(config), window, is_shown: false, is_picture_due: true, newest_window: 0, ended_at: None })
    }

    /// Draws the window of a dragged pane when it shows and its picture is due:
    /// at its first showing, and on a screen of another size or scale. Called
    /// after the frame of every other window.
    pub(super) fn redraw_dragged_pane_window(&mut self) {
        let Some(mut dragged) = self.dragged_pane_window.take() else { return };
        if dragged.is_shown && dragged.is_picture_due && self.ui.program.is_pane_dragged() {
            dragged.is_picture_due = self.draw_dragged_pane(&mut dragged).is_none();
            if dragged.is_picture_due {
                self.ask_for_frame();
            }
        }
        self.dragged_pane_window = Some(dragged);
    }

    /// Returns `None` when no picture was shown.
    fn draw_dragged_pane(&mut self, dragged: &mut DraggedPaneWindow) -> Option<()> {
        let (size, scale): (PhysicalSize<u32>, f64) = dragged.window.as_ref().map(|window| (window.inner_size(), window.scale_factor()))?;
        dragged.surface.set_size(size);
        let px_per_epx: PxPerEpx = self.px_per_epx_at_scale(scale);
        let mut swap = |app: &mut Self| {
            std::mem::swap(&mut app.in_turn.window, &mut dragged.window);
            if let Some(gfx) = app.gfx.as_mut() {
                dragged.surface.swap_with(gfx);
            }
        };
        swap(self);
        let drawn: Option<()> = self.present_window_in_turn(px_per_epx, WholeSizePx::new(size.width, size.height).at_least_one(), Shows::DraggedPane);
        swap(self);
        drawn
    }
}

// The ignored test opens real windows, as those of `more_windows`.
#[cfg(test)]
mod tests {
    use winit::event_loop::EventLoop;
    use winit::platform::pump_events::EventLoopExtPumpEvents;
    use winit::platform::windows::EventLoopBuilderExtWindows;

    use super::super::tests::{KeepsClipboard, NoHooks, ui};
    use super::*;
    use crate::Program;
    use crate::program::pane_drag_test::{DeskPage, RIGHT_OF_FILES, files, take_c};

    /// The window of a dragged pane goes once the pane's own window shows a
    /// picture, or when none comes: at once after Esc.
    ///
    /// Red when the desktop shows for a moment as a person lets go, or a window
    /// with nothing in it stays over everything after Esc.
    #[test]
    fn it_goes_when_the_panes_own_window_is_there() {
        let ms = Duration::from_millis;
        assert!(is_done(None, false, ms(0)), "Esc");
        assert!(!is_done(None, true, ms(50)), "the page may still open one");
        assert!(is_done(None, true, ms(200)));
        assert!(!is_done(Some(false), false, ms(200)), "it came, and is empty");
        assert!(is_done(Some(true), false, ms(20)) && is_done(Some(false), false, ms(1100)));
    }

    /// A row dragged outside the program's window, with real windows: a window
    /// half as wide and half as high as the display shows under the mouse. It
    /// takes neither the keyboard nor the mouse. Back over the program it hides,
    /// Esc closes it, and let go the pane's own window opens where it was, as
    /// large.
    ///
    /// Red when the window of a dragged row takes the keyboard (Esc then goes
    /// nowhere), lies under the mouse for the system (a row can be dropped
    /// nowhere any more), stays on the screen, or is gone before the pane's own
    /// window came.
    #[test]
    #[ignore = "opens three real windows and needs a GPU"]
    fn a_dragged_row_is_a_real_window_outside() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindowVisible};

        const OUTSIDE: PointEpx = PointEpx { x: Epx(1500.0), y: Epx(200.0) };
        fn pump(event_loop: &mut EventLoop<()>, app: &mut Loop<(), NoHooks>, what: &str, is_done: impl Fn(&Loop<(), NoHooks>) -> bool) {
            let started: Instant = Instant::now();
            while !is_done(app) {
                assert!(started.elapsed() < Duration::from_secs(20), "waited twenty seconds for {what}");
                let _ = event_loop.pump_app_events(Some(Duration::from_millis(5)), app);
                app.ask_for_frame();
            }
        }
        let window_of = |app: &Loop<(), NoHooks>| -> Arc<Window> { app.dragged_pane_window.as_ref().and_then(|dragged| dragged.window.clone()).expect("the window of the row") };
        // SAFETY: asks the system about a live window of this process.
        let is_visible = |window: &Window| unsafe { IsWindowVisible(window_color::hwnd_of(window).expect("its handle")) } != 0;

        let options: StartOptions = StartOptions { hears_earlier_runs: false, window_size: Some(SizeEpx::new(800.0, 600.0)), ..StartOptions::default() };
        let program: Program<()> = Program::new(&ui::BUILT, (), DeskPage::of(&["a", "b"])).expect("the test page can be shown");
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options, program, NoHooks);
        let mut event_loop: EventLoop<()> = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        pump(&mut event_loop, &mut app, "the first window's pictures", |app| app.frames_drawn >= 3);
        // SAFETY: takes nothing of ours.
        let keyboard = || unsafe { GetForegroundWindow() };

        // Out of the window, back over it, out again, and Esc.
        let has_keyboard: isize = keyboard();
        take_c(&mut app.ui.program);
        app.ui.program.touch(Phase::Move, OUTSIDE, 1.2);
        let is_drawn = |app: &Loop<(), NoHooks>| app.dragged_pane_window.as_ref().is_some_and(|dragged| dragged.is_shown && !dragged.is_picture_due);
        pump(&mut event_loop, &mut app, "the window of the row", is_drawn);
        let window: Arc<Window> = window_of(&app);
        assert!(is_visible(&window));
        assert_eq!(keyboard(), has_keyboard, "the keyboard stays where it was");
        let display: PhysicalSize<u32> = window.current_monitor().expect("it is on a display").size();
        assert_eq!(window.inner_size(), PhysicalSize::new(display.width / 2, display.height / 2));
        let middle = window.outer_position().expect("Windows says where a window is");
        let middle = winit::dpi::PhysicalPosition::new(middle.x + display.width as i32 / 4, middle.y + display.height as i32 / 4);
        assert!(crate::window_place::topmost_window_at(middle, &[&window]).is_none(), "the mouse passes through it");
        app.ui.program.touch(Phase::Move, RIGHT_OF_FILES, 1.3);
        pump(&mut event_loop, &mut app, "the window to hide", |_| !is_visible(&window));
        app.ui.program.touch(Phase::Move, OUTSIDE, 1.4);
        pump(&mut event_loop, &mut app, "the window to show again", |_| is_visible(&window));
        assert_eq!(keyboard(), has_keyboard, "nor does it take the keyboard the second time");
        drop(window);
        assert!(app.ui.program.back(), "Esc ends the drag");
        pump(&mut event_loop, &mut app, "the window to close", |app| app.dragged_pane_window.is_none());
        assert!(app.more_windows.is_empty() && files(&app.ui.program) == ["a", "b"]);

        // Let go outside.
        take_c(&mut app.ui.program);
        app.ui.program.touch(Phase::Move, OUTSIDE, 2.2);
        pump(&mut event_loop, &mut app, "the window of the row", is_drawn);
        // As the loop says it of the mouse, which this test does not move.
        let pointer = crate::window_place::pointer_on_screen().expect("Windows says where the mouse is");
        let place: NewPaneWindowPlace = app.new_pane_window_place(pointer).expect("on a display");
        app.ui.program.tell_window_under_dragged_pane(None, Some(place.to_gogo()));
        let of_row: PhysicalSize<u32> = window_of(&app).inner_size();
        app.ui.program.touch(Phase::Up, OUTSIDE, 2.3);
        pump(&mut event_loop, &mut app, "the pane's own window", |app| app.dragged_pane_window.is_none());
        assert!(app.more_windows.len() == 1 && app.more_windows[0].has_picture(), "it was there before the other one closed");
        assert_eq!(files(&app.ui.program), ["a", "b", "c"]);
        assert_eq!(app.more_windows[0].inside_size(), Some(of_row), "as large");
    }
}
