//! The loop of a program that runs inside another one (`turbodot::inside`):
//! what the outer program says takes the place of the window's events, and
//! its pictures that of the window's.

use super::*;

use crate::inside::message::{PointerAt, ToGuest};
use crate::inside::outer::Told;

/// The size of a program inside another one before that one says a size.
const SIZE_BEFORE_TOLD: WholeSizePx = WholeSizePx::new(960, 640);

impl<A: App, H: Hooks<A>> Loop<A, H> {
    /// Whether this program shows in a box of another one now, and has no
    /// window.
    pub(super) fn is_inside(&self) -> bool {
        self.outer.as_ref().is_some_and(|outer| outer.is_inside())
    }

    /// Title of the program's window. For a program another one holds, which
    /// is in a window of its own beside that one: with which saves show in it
    /// (`own_window_title`).
    pub(super) fn window_title(&self) -> String {
        if self.outer.is_none() {
            return self.options.title.clone();
        }
        #[cfg(feature = "live")]
        let is_code_live: bool = crate::live::is_code_live();
        #[cfg(not(feature = "live"))]
        let is_code_live: bool = false;
        own_window_title(&self.options.title, is_code_live, self.ui.program.is_following_page_files())
    }

    /// The outer program, while this one shows in it.
    pub(super) fn outer_if_inside(&mut self) -> Option<&mut Outer> {
        self.outer.as_mut().filter(|outer| outer.is_inside())
    }

    /// Has the next frame drawn soon: by the window's redraw, or inside another
    /// program when its turn comes.
    pub(super) fn ask_for_frame(&mut self) {
        if let Some(outer) = self.outer_if_inside() {
            outer.ask_for_frame();
        } else if let Some(window) = &self.window {
            window.request_redraw();
        }
    }

    /// Finds the program this one was started inside, if any (`Outer::find`).
    /// A `--shot` run and an Android app are programs of their own.
    pub(super) fn look_for_outer_program(&mut self, event_loop: &EventLoop<()>) {
        if self.options.shot.is_none() && !cfg!(target_os = "android") {
            // Not the loop's `Waker`: that one asks for a frame, and a message
            // of the outer program does so only when it changes something.
            self.outer = Outer::find(wakes(event_loop));
        }
    }

    /// Starts the GPU with no window to draw to. As in a window, Direct3D 12
    /// alone is tried first on Windows.
    pub(super) fn start_gpu_inside(&mut self) {
        let backends: Option<wgpu::Backends> = self.options.start_backends();
        let is_dx12_alone: bool = starts_on_dx12_alone(cfg!(target_os = "windows"), backends, wgpu::Backends::from_env(), false, self.has_dx12_alone_failed);
        let asked: Option<wgpu::Backends> = if is_dx12_alone { Some(wgpu::Backends::DX12) } else { backends };
        let gl_debug_calls: gpu_start::GlDebugCalls = self.options.gl_debug_calls;
        self.spawn_gpu_thread(is_dx12_alone, move || (gpu_start::instance(asked, gl_debug_calls), StartSurface::Made(None, PhysicalSize::new(1, 1))));
    }

    /// How large the program is inside the outer one. `None`: it is not inside.
    pub(super) fn size_inside(&self) -> Option<WholeSizePx> {
        let outer: &Outer = self.outer.as_ref().filter(|outer| outer.is_inside())?;
        Some(outer.size().map_or(SIZE_BEFORE_TOLD, |size| size.size_px()))
    }

    /// A picture of the outer program for the next frame, which has its size.
    pub(super) fn picture_of_outer(&mut self) -> Option<PictureToDraw> {
        let (outer, core): (&mut Outer, &mut GfxCore) = (self.outer.as_mut()?, &mut self.gfx.as_mut()?.core);
        let picture: PictureToDraw = outer.picture_to_draw(&core.device, core.config.format)?;
        core.config.width = picture.size.width_px;
        core.config.height = picture.size.height_px;
        Some(picture)
    }

    /// One frame drawn on the CPU into the outer program's memory, while the GPU
    /// has drawn none (`draws_on_cpu`).
    #[cfg(not(target_os = "android"))]
    pub(super) fn redraw_cpu_inside(&mut self) {
        let Some(size) = self.outer_if_inside().and_then(|outer| outer.size_to_draw_on_cpu()) else { return };
        let Some(picture) = self.draw_on_cpu(size) else { return };
        if let Some(outer) = self.outer_if_inside() {
            outer.hand_over_from_cpu(picture.bgrx());
        }
        self.keep_cpu_picture(picture);
    }

    /// An Android app is inside no other program.
    #[cfg(target_os = "android")]
    pub(super) fn redraw_cpu_inside(&mut self) {}

    /// Draws the frame that was asked for when its turn has come, and sets the
    /// time the loop wakes by itself. Runs when the loop has nothing else to do.
    pub(super) fn draw_inside_if_due(&mut self, event_loop: &ActiveEventLoop) {
        let due_at = |outer: Option<&mut Outer>| outer.and_then(|outer| outer.frame_due_at(Instant::now()));
        if !self.is_inside() {
            return;
        }
        if due_at(self.outer_if_inside()).is_some_and(|due| due <= Instant::now()) {
            if let Some(outer) = self.outer_if_inside() {
                outer.frame_begins();
            }
            self.redraw();
            self.hold_or_free_the_cursor();
            self.show_the_mouse_cursor();
            self.tell_caret_to_outer();
            if self.exit_requested {
                event_loop.exit();
            }
        }
        if self.idle_wait && let Some(outer) = self.outer.as_mut().filter(|outer| outer.is_inside()) {
            outer.tell_at_rest(self.gpu_refused);
        }
        let wake_at: Option<Instant> = due_at(self.outer_if_inside()).or_else(|| self.wake_at());
        event_loop.set_control_flow(control_flow_between_frames(cfg!(target_os = "android"), true, wake_at));
    }

    /// Takes in all the outer program said since the last call.
    pub(super) fn hear_outer(&mut self, event_loop: &ActiveEventLoop) {
        while let Some(told) = self.outer.as_mut().and_then(|outer| outer.take_told()) {
            self.stamp_clock();
            match told {
                Told::Gone => {
                    self.say_goodbye();
                    event_loop.exit();
                    // Its connection says no more.
                    self.outer_before = self.outer.take();
                }
                Told::Message(message) => {
                    self.take_told(event_loop, message);
                    self.idle_piece_at = None;
                    self.ask_for_frame();
                }
            }
        }
    }

    fn take_told(&mut self, event_loop: &ActiveEventLoop, message: ToGuest) {
        match message {
            ToGuest::AskToClose => {
                if self.close_asked() {
                    event_loop.exit();
                }
            }
            ToGuest::OpenWindow => self.go_to_own_window(event_loop),
            ToGuest::CloseWindow => self.come_back_inside(),
            // The rest is for the box: with a window of its own the program
            // hears that one's mouse and keys.
            input if self.is_inside() => self.take_input(input),
            _ => {}
        }
    }

    /// What the person did over the box.
    fn take_input(&mut self, input: ToGuest) {
        match input {
            ToGuest::Pointer(sample) => self.pointer_from_outer(&sample),
            ToGuest::HeldMouse { dx, dy, buttons, mods } => {
                self.set_mods(mods);
                self.press_mouse_buttons(buttons);
                self.held_mouse_moved(dx, dy);
            }
            ToGuest::MouseLeft => self.mouse_left(),
            ToGuest::Wheel { x_px, y_px, notches, mods } => {
                self.set_mods(mods);
                self.cursor = PointPx::new(x_px, y_px);
                self.wheel_turned(0.0, notches);
            }
            ToGuest::Key { key, mods } => {
                self.set_mods(mods);
                self.key_pressed(key, mods);
            }
            ToGuest::WheelSideways { x_px, y_px, notches } => {
                self.cursor = PointPx::new(x_px, y_px);
                self.wheel_turned(notches, 0.0);
            }
            ToGuest::Pinch { x_px, y_px, factor } => {
                self.cursor = PointPx::new(x_px, y_px);
                self.pinched(factor);
            }
            ToGuest::Composing(text) => self.input_method(winit::event::Ime::Preedit(text, None)),
            ToGuest::Text(text) => self.input_method(winit::event::Ime::Commit(text)),
            ToGuest::Files { files, at_px } => {
                let files: Vec<PathBuf> = files.into_iter().map(PathBuf::from).collect();
                self.give_files(&files, at_px.map(|(x_px, y_px)| PointPx::new(x_px, y_px)));
            }
            ToGuest::Focused(is_focused) => self.set_focused(is_focused),
            // `Outer` and `take_told` have done their part.
            _ => {}
        }
    }

    /// Tells the outer program where letters are composed: it tells the OS.
    fn tell_caret_to_outer(&mut self) {
        let px_per_epx: PxPerEpx = self.px_per_epx();
        let in_px = |caret: RectEpx| [caret.x, caret.y, caret.w, caret.h].map(|side| (side * px_per_epx).0);
        let caret: Option<[f32; 4]> = self.ui.program.caret_box().map(in_px);
        if let Some(outer) = self.outer_if_inside() {
            outer.tell_caret(caret);
        }
    }

    fn pointer_from_outer(&mut self, sample: &PointerAt) {
        self.set_mods(sample.mods);
        if sample.finger != MOUSE_ID {
            self.touch(PlatformTouch { phase: sample.phase, finger: sample.finger, window_px: sample.at(), time_secs: self.touch_clock.elapsed().as_secs_f64(), pressure: sample.pressure, tool: sample.tool });
            return;
        }
        self.mouse_moved_to(sample.at());
        if sample.phase == Phase::Cancel {
            self.touch_from_winit(Phase::Cancel, sample.at(), MOUSE_ID);
            self.mouse_buttons = Buttons::NONE;
        }
        self.press_mouse_buttons(sample.buttons);
    }

    /// Presses and lifts the mouse's buttons until `buttons` are the ones down.
    fn press_mouse_buttons(&mut self, buttons: Buttons) {
        for button in [Buttons::PRIMARY, Buttons::SECONDARY, Buttons::MIDDLE] {
            if self.mouse_buttons.has(button) != buttons.has(button) {
                self.mouse_button_at(button, buttons.has(button), self.cursor);
            }
        }
    }

    /// Moves the program into a window of its own; its GPU, its pages and all
    /// they hold stay as they are.
    fn go_to_own_window(&mut self, event_loop: &ActiveEventLoop) {
        if !self.is_inside() {
            return;
        }
        self.forget_mouse();
        if let Some(outer) = self.outer.as_mut() {
            outer.tell_cursor(gogo_ui::MouseCursor::Arrow);
            outer.tell_holds_mouse(false);
            outer.set_inside(false);
        }
        self.open_window(event_loop);
        let Some(window) = self.window.clone() else { return };
        window.focus_window();
        if let Some(gfx) = self.gfx.as_mut() {
            let size: PhysicalSize<u32> = window.inner_size();
            gfx.core.config.width = size.width.max(1);
            gfx.core.config.height = size.height.max(1);
            gfx.replace_surface(window);
        }
        if let Some(outer) = self.outer.as_mut() {
            outer.tell_place();
        }
    }

    /// Takes the program back into the outer one, and closes its window.
    fn come_back_inside(&mut self) {
        if self.is_inside() || self.outer.is_none() {
            return;
        }
        self.keep_window_place();
        self.forget_mouse();
        if let Some(gfx) = self.gfx.as_mut() {
            gfx.core.surface = None;
            gfx.retry.reset();
        }
        self.reader = None;
        self.window = None;
        if let Some(outer) = self.outer.as_mut() {
            outer.set_inside(true);
            outer.tell_place();
        }
    }

    /// The mouse and what it held are in another window from here on.
    fn forget_mouse(&mut self) {
        self.mouse_left();
        self.mouse_buttons = Buttons::NONE;
        self.awake.drop_fingers();
        self.cursor_shown = gogo_ui::MouseCursor::Arrow;
        self.is_cursor_held = false;
        self.caret_told = None;
    }
}

/// Title of the window that a program held by another one opens for itself:
/// its own `title`, and which saves show in it with no new start.
///
/// Needed because that window is away from the pane that says so: the person
/// then saves a Rust file and waits for a change that never comes.
///
/// `is_code_live`: Rinko puts each change of the Rust code into the program.
/// `is_following_page_files`: a save of a `.gogo` file shows in it.
///
/// Returns `title` alone for a program that no save changes.
fn own_window_title(title: &str, is_code_live: bool, is_following_page_files: bool) -> String {
    match (is_code_live, is_following_page_files) {
        (true, _) => format!("{title} - Hot reload: On"),
        (false, true) => format!("{title} - Hot reload: On for Gogo only"),
        (false, false) => title.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::{NoHooks, SIZE_PX, test_program, test_screen, ui};
    use super::*;
    use crate::guest_input::{ForGuest, GuestInput};

    /// Red when the title promises a reload that does not come, or says none
    /// where a save shows.
    #[test]
    fn the_own_windows_title_says_which_saves_show() {
        assert_eq!(own_window_title("Notes", true, true), "Notes - Hot reload: On");
        assert_eq!(own_window_title("Notes", true, false), "Notes - Hot reload: On", "live code has its pages follow their files");
        assert_eq!(own_window_title("Notes", false, true), "Notes - Hot reload: On for Gogo only");
        assert_eq!(own_window_title("Notes", false, false), "Notes");
    }

    /// What the outer program tells of the person reaches the page: here a page
    /// that shows a program in its turn, which is told all of it again.
    #[test]
    fn what_no_event_tells_goes_from_program_to_program() {
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(crate::device::DesktopDevice::new(std::env::temp_dir())), options, test_program(), NoHooks);
        app.ui.frame(0.016, SIZE_PX, &test_screen(SIZE_PX), EdgesEpx::default());
        let grid: gogo_ui::NodeId = gogo_ui::NodeName::node(ui::loop_test_page::NAMES.grid);
        let inner: GuestInput = GuestInput::default();
        app.ui.program.ui_mut().guest_inputs.set(grid, Some(inner.clone()));
        let place: RectEpx = app.ui.program.ui().kept.rects()[grid.index()];
        let px_per_epx: PxPerEpx = app.px_per_epx();
        let at_px: PointPx = PointEpx { x: place.x + Epx(10.0), y: place.y + Epx(20.0) } * px_per_epx;
        let (x_px, y_px): (f32, f32) = (at_px.x.0, at_px.y.0);
        let at: PointEpx = PointEpx::new(10.0, 20.0);

        app.take_input(ToGuest::WheelSideways { x_px, y_px, notches: 2.0 });
        app.take_input(ToGuest::Pinch { x_px, y_px, factor: 1.5 });
        let files: Vec<PathBuf> = vec![PathBuf::from("a.png")];
        app.take_input(ToGuest::Files { files: vec!["a.png".to_string()], at_px: Some((x_px, y_px)) });
        assert_eq!(inner.take(), [ForGuest::WheelSideways { at, notches: 2.0 }, ForGuest::Pinch { at, factor: 1.5 }, ForGuest::Files { files: files.clone(), at: Some(at) }]);
        app.take_input(ToGuest::Composing("k".to_string()));
        app.take_input(ToGuest::Files { files: vec!["a.png".to_string()], at_px: None });
        assert_eq!((inner.take(), app.ui.program.caret_box()), (Vec::new(), None), "the box has no keyboard");

        app.ui.program.pointer(Touch::mouse(Phase::Down, place.center(), 1.0, Buttons::PRIMARY));
        app.ui.program.pointer(Touch::mouse(Phase::Up, place.center(), 1.1, Buttons::NONE));
        app.take_input(ToGuest::Composing("k".to_string()));
        app.take_input(ToGuest::Text("か".to_string()));
        app.take_input(ToGuest::Files { files: vec!["a.png".to_string()], at_px: None });
        assert_eq!(inner.take(), [ForGuest::Composing("k".to_string()), ForGuest::Composed("か".to_string()), ForGuest::Files { files, at: None }]);
        inner.set_caret(Some(RectEpx { x: Epx(5.0), y: Epx(6.0), w: Epx(1.0), h: Epx(12.0) }));
        assert_eq!(app.ui.program.caret_box(), Some(RectEpx { x: place.x + Epx(5.0), y: place.y + Epx(6.0), w: Epx(1.0), h: Epx(12.0) }), "where the OS shows its choices");
    }
}
