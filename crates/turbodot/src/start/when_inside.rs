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
            if self.exit_requested {
                event_loop.exit();
            }
        }
        if self.idle_wait && let Some(outer) = self.outer_if_inside() {
            outer.tell_at_rest();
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
                    self.outer = None;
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
            _ if !self.is_inside() => {}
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
            ToGuest::Text(text) => self.input_method(winit::event::Ime::Commit(text)),
            ToGuest::Focused(is_focused) => self.set_focused(is_focused),
            // `Outer` has done its part.
            ToGuest::Welcome | ToGuest::NotYou | ToGuest::Pictures(_) | ToGuest::Size(_) | ToGuest::Free { .. } | ToGuest::Seen => {}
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
