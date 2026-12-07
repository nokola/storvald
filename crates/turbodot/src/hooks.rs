//! What an app adds to its program's loop: its own work at the GPU's
//! start, in each frame, at the OS's calls, and with the input no page
//! took.
//!
//! Needed because a program with work of its own beside its pages (a
//! painting app's canvas, a game's world, a 3D scene's GPU set-up) must
//! reach the loop at those moments, and the loop is the engine's. The app
//! hands the loop one object that implements [`Hooks`]; every hook has a
//! default that does nothing.

use std::sync::Arc;
use std::time::Instant;

use gogo_ui::{Key, Locale, Mods, Phase};
use gogo_wgpu::UiRenderer;
use winit::dpi::{PhysicalPosition, PhysicalSize};
use winit::event_loop::EventLoopProxy;
use winit::window::Window;

use crate::android::{InsetsReading, PlatformEvent, PlatformTouch};
#[cfg(feature = "ads")]
use crate::AdEvent;
#[cfg(feature = "billing")]
use crate::PurchaseEvent;
use crate::SharedImage;
use crate::gpu_start::GpuDriver;
use crate::pages::PageStack;
use crate::screen::{EdgesEpx, Screen, ScreenReadings, ScreenService};
use crate::script_fonts::ScriptFont;
use crate::start::Ui;
use crate::start_options::Shot;
use crate::Program;

/// The app's own work beside its program `A`, called by the loop.
///
/// Every hook but `gpu_start` has a default that does nothing, so an app
/// writes only the ones it needs. Hooks run on the main thread, one at a
/// time, between the loop's own steps; the GPU thread's hooks are
/// [`GpuStartHooks`].
pub trait Hooks<A: 'static>: 'static {
    /// The app's work on the GPU thread at the GPU's start.
    type GpuStart: GpuStartHooks;

    /// Makes the GPU thread's hooks for one GPU start.
    ///
    /// Needed because this object stays on the main thread while the GPU
    /// starts on a thread of its own. A second start comes when Windows'
    /// Direct3D 12 alone gave no GPU.
    fn gpu_start(&mut self) -> Self::GpuStart;

    /// The program is made: no window, no GPU, nothing laid out yet.
    /// What the pages must have at their first layout (a language) is set
    /// here.
    fn started(&mut self, cx: &mut Cx<'_, A>) {
        let _ = cx;
    }

    /// The GPU is adopted: the pages are laid out at the screen's size and
    /// the pictures of their first frame are uploaded. `parts` is what
    /// [`GpuStartHooks::build_parts`] built with this device.
    fn gpu_ready(&mut self, cx: &mut Cx<'_, A>, parts: <Self::GpuStart as GpuStartHooks>::Parts) {
        let _ = (cx, parts);
    }

    /// The first frame is on the screen.
    ///
    /// Used for GPU work that would slow the start down if it ran beside
    /// it (an app's GPU pipelines built on a thread).
    fn first_frame_drawn(&mut self, cx: &mut Cx<'_, A>) {
        let _ = cx;
    }

    /// The OS's events since the last frame (`Device::drain_events`),
    /// before any page or key reads them.
    fn platform_events(&mut self, cx: &mut Cx<'_, A>, events: &[PlatformEvent]) {
        let _ = (cx, events);
    }

    /// An answer of the ads part (`turbodot::android::Ads`): consent
    /// gathered, a banner or a full-screen ad loaded, a full-screen ad
    /// closed, and so on. Comes at the frame after the SDK answered,
    /// before any page reads that frame's input.
    ///
    /// Needed because the ads part answers the app, not a page: consent
    /// and the full-screen ad are the app's flow, and a banner serves every
    /// page's `AdBanner` box.
    ///
    /// WARNING: an app that calls the ads part and leaves this out stops a
    /// debug build at the first answer: the answer would be lost.
    #[cfg(feature = "ads")]
    fn ad_event(&mut self, cx: &mut Cx<'_, A>, event: &AdEvent) {
        let _ = cx;
        debug_assert!(false, "the ads part answered ({event:?}) and the app's hooks have no `Hooks::ad_event`: the answer is lost");
    }

    /// An answer of the store (`turbodot::android::Billing`): a product
    /// bought, also one bought earlier and found at the start (the
    /// restore), or a purchase that did not go through. Comes at the
    /// frame after the store answered.
    ///
    /// Needed because a purchase comes back to the app, not to a page:
    /// at the start no page asked for it.
    ///
    /// WARNING: an app that calls the billing part and leaves this out
    /// stops a debug build at the first answer: the user's purchase would
    /// be lost.
    #[cfg(feature = "billing")]
    fn purchase_event(&mut self, cx: &mut Cx<'_, A>, event: &PurchaseEvent) {
        let _ = cx;
        debug_assert!(false, "the store answered ({event:?}) and the app's hooks have no `Hooks::purchase_event`: the purchase is lost");
    }

    /// A photo another app shared into this one ("share", "open with"),
    /// or `SharedImage::Unreadable` when that app did not let this one
    /// read it. Comes once the second frame is drawn, and at each resume
    /// (`Device::shared_image`).
    ///
    /// Needed because a shared photo comes to the app, not to a page: the
    /// app decides where it opens.
    ///
    /// Not called when `StartOptions::hears_earlier_runs` is off.
    fn image_shared_in(&mut self, cx: &mut Cx<'_, A>, image: SharedImage) {
        let _ = (cx, image);
    }

    /// A touch sample the device logged, before the pages get it.
    fn touch_sample(&mut self, sample: &PlatformTouch) {
        let _ = sample;
    }

    /// Before the pages' frame: the app's own frame. The pages lay out
    /// after it, so what it wrote shows in this frame.
    fn before_pages(&mut self, cx: &mut Cx<'_, A>, frame: &FrameFacts<'_>) {
        let _ = (cx, frame);
    }

    /// After the pages' frame: the pages are laid out.
    fn after_pages(&mut self, cx: &mut Cx<'_, A>) {
        let _ = cx;
    }

    /// A frame is on the screen: what each part of it cost, in time and
    /// heap allocations.
    ///
    /// Used by an app that measures itself: its perf log lines, its debug
    /// overlay. The loop keeps no averages of its own.
    ///
    /// WARNING: called after every drawn frame's present: what it costs
    /// adds to every frame.
    fn frame_drawn(&mut self, cx: &mut Cx<'_, A>, numbers: &FrameNumbers) {
        let _ = (cx, numbers);
    }


    /// Input reached the program: a touch, a key, a wheel turn, back, the
    /// clipboard or the keyboard's text. What a page asked of the app with
    /// it is answered here.
    fn after_program_input(&mut self, cx: &mut Cx<'_, A>) {
        let _ = cx;
    }

    /// A key while no field has focus (the app's shortcuts).
    ///
    /// Returns whether the app took it; a Tab nobody took then enters the
    /// topmost page's first reachable box.
    fn key(&mut self, cx: &mut Cx<'_, A>, key: Key, mods: Mods) -> bool {
        let _ = (cx, key, mods);
        false
    }

    /// Back (Escape on a PC, the back key or gesture on Android) that the
    /// program did not use: its first page is showing.
    ///
    /// Unless an app writes its own, the app goes to the background, as
    /// Android does with an app's first screen; a PC's device does nothing
    /// (`Device::move_to_background`).
    ///
    /// Needed so back on an app's first page is never a key that does
    /// nothing on a phone.
    fn back(&mut self, cx: &mut Cx<'_, A>) {
        cx.program.ask_device(crate::PlatformAsk::MoveToBackground);
    }

    /// A finger (or the mouse) no page over the program took went to the
    /// program.
    ///
    /// Counted for every sample, taken by a page of the program or by
    /// none, so the app never sees a finger stay down.
    fn finger_to_program(&mut self, cx: &mut Cx<'_, A>, phase: Phase, finger: u64) {
        let _ = (cx, phase, finger);
    }

    /// A wheel turn went to a page of the program.
    fn wheel_to_program(&mut self, cx: &mut Cx<'_, A>) {
        let _ = cx;
    }

    /// The developer's switch: F12 on a PC, four fingers down at once on a
    /// phone while `is_four_finger_tap_on` says so.
    ///
    /// Used to show or hide an app's debug overlay. The four fingers'
    /// touch reaches no page: the fingers already down get a Cancel, so a
    /// pinch two of them began is undone, not finished.
    fn debug_switch(&mut self, cx: &mut Cx<'_, A>) {
        let _ = cx;
    }

    /// Whether four fingers down at once flip the developer's switch
    /// (`debug_switch`). Read at each finger's press.
    ///
    /// Needed so an app keeps the gesture behind a setting: a user whose
    /// hand lands on the screen must not open a debug overlay.
    fn is_four_finger_tap_on(&self, program: &Program<A>) -> bool {
        let _ = program;
        false
    }

    /// The app is leaving the screen, and the OS may end it while it is
    /// away: what must survive is saved here.
    fn paused(&mut self, cx: &mut Cx<'_, A>) {
        let _ = cx;
    }

    /// The app is back on the screen after `paused`.
    fn resumed(&mut self, cx: &mut Cx<'_, A>) {
        let _ = cx;
    }

    /// The window is closing (a PC).
    fn quitting(&mut self, cx: &mut Cx<'_, A>) {
        let _ = cx;
    }

    /// The window lost the keyboard's focus (a PC).
    fn focus_lost(&mut self, cx: &mut Cx<'_, A>) {
        let _ = cx;
    }

    /// The OS is short of memory while the app is in front: what can be
    /// made again is freed here.
    fn memory_low(&mut self, cx: &mut Cx<'_, A>) {
        let _ = cx;
    }

    /// Whether the app needs frames although no page moves: the loop
    /// neither parks nor waits while it does.
    fn needs_frames(&self, program: &Program<A>) -> bool {
        let _ = program;
        false
    }

    /// Whether the PC's loop may wait for the OS's next event: nothing on
    /// screen can change before it.
    fn may_wait(&self, program: &Program<A>, now_secs: f64, keyboard_shown: bool) -> bool {
        let _ = (program, now_secs, keyboard_shown);
        true
    }

    /// The Android loop's park at a frame's end, while a surface can draw
    /// and nothing moves: the app's idle work, then the wait for the next
    /// touch. `clock` reads the loop's seconds since start.
    fn park(&mut self, cx: &mut Cx<'_, A>, keyboard_shown: bool, clock: &mut dyn FnMut() -> f64) {
        let _ = (cx, keyboard_shown, clock);
    }

    /// Whether a shot's picture can be taken at frame `frame`, the first
    /// frame drawn being 1: the app shows what the shot is for.
    ///
    /// Needed for an app that poses itself for a picture: a state of its
    /// own, ready after a number of frames nobody knows ahead. By default
    /// the shot waits its frames (`Shot::is_due`).
    fn is_ready_for_shot(&self, frame: u32, shot: &Shot) -> bool {
        shot.is_due(frame)
    }
}

/// The app's work at the GPU's start, on the GPU thread.
///
/// Needed because the GPU starts on a thread of its own (the window keeps
/// its theme background meanwhile), and the app's GPU parts are built
/// there with the device. A start that switches to GL (a Vulkan driver
/// the known-bad list names) calls these twice: the parts of the first
/// attempt are dropped with its device.
pub trait GpuStartHooks: Send + 'static {
    /// What the app builds with the device, handed to
    /// [`Hooks::gpu_ready`] on the main thread.
    type Parts: Send + 'static;

    /// The GPU thread has started: called first on it, before the app's
    /// other GPU hooks.
    ///
    /// Needed so an app can mark the thread before its own code runs
    /// there: a guard that its thread-local state is never read on it.
    fn thread_started(&mut self) {}

    /// Whether the app can run on `adapter`.
    ///
    /// Returns why it cannot: the GPU is then refused, with that line in
    /// the log.
    fn check_adapter(&mut self, adapter: &wgpu::Adapter) -> Result<(), String> {
        let _ = adapter;
        Ok(())
    }

    /// The device is made; nothing of the app's is built on it yet.
    fn device_made(&mut self, device: &wgpu::Device, adapter_line: &str) {
        let _ = (device, adapter_line);
    }

    /// The pages' renderer is made.
    fn renderer_made(&mut self, renderer: &mut UiRenderer) {
        let _ = renderer;
    }

    /// Builds the app's GPU parts with the device.
    fn build_parts(&mut self, gpu: &GpuStartCx<'_>) -> Self::Parts;
}

/// What the GPU thread lends [`GpuStartHooks::build_parts`].
pub struct GpuStartCx<'a> {
    pub device: &'a wgpu::Device,
    pub queue: &'a wgpu::Queue,
    pub driver: &'a GpuDriver<'a>,
    /// When the loop started: the boot log's times count from it.
    pub started: Instant,
    pub(crate) surface: Option<&'a wgpu::Surface<'static>>,
    pub(crate) config: &'a wgpu::SurfaceConfiguration,
}

impl GpuStartCx<'_> {
    /// The window's surface, configured from the GPU thread, for a dev run
    /// that presents from there (an app's GPU bench, say).
    ///
    /// WARNING: only for a dev run. Every other configure is the main
    /// thread's: a user who leaves the app during a configure on this
    /// thread can crash it inside libEGL (seen on the OnePlus A0001).
    ///
    /// Returns None when there is no surface (the start on GL makes none
    /// here) or the configure was refused.
    pub fn configured_surface(&self) -> Option<&wgpu::Surface<'static>> {
        self.surface.filter(|s| crate::start::configure_surface(self.device, s, self.config))
    }
}

/// The frame's facts for [`Hooks::before_pages`].
pub struct FrameFacts<'a> {
    /// Seconds since the last frame, at most 0.1.
    pub dt: f32,
    /// Seconds since the loop started.
    pub now_secs: f64,
    /// The window in device pixels.
    pub size_px: (u32, u32),
    /// The screen every page lays out against this frame.
    pub screen: &'a Screen,
    /// The screen was measured again this frame: one of its facts changed.
    pub screen_changed: bool,
    /// The safe area's edges in epx: the screen's insets plus the lift
    /// over a risen keyboard.
    pub safe: EdgesEpx,
    /// The on-screen keyboard is up.
    pub keyboard_shown: bool,
}

/// What a drawn frame cost, part by part, for [`Hooks::frame_drawn`].
///
/// Needed so an app can tell which part of a frame is slow or allocates,
/// not only that a frame is: its own frame, the pages, the submit, the
/// wait for the display.
#[derive(Clone, Copy, Debug, Default)]
pub struct FrameNumbers {
    /// From the frame's start to its present's end.
    pub frame_ms: f32,
    /// Of `frame_ms`, the wait for the display: the surface's next
    /// picture taken, and the present.
    pub wait_ms: f32,
    /// The app's own frame ([`Hooks::before_pages`]).
    pub app: FramePart,
    /// The pages, from the window's reading to the renderer's prepare,
    /// the app's own frame left out. Of it: `pages_frame`, `pictures`
    /// and `prepare`.
    pub pages: FramePart,
    /// The pages' frame: their motion and layout, [`Hooks::after_pages`],
    /// the edit bar placed.
    pub pages_frame: FramePart,
    /// The pictures the pages' draws name, read and sent to the GPU.
    pub pictures: FramePart,
    /// The renderer's prepare: the pages' quads and text, sent to the GPU.
    pub prepare: FramePart,
    /// The frame's pass recorded and handed to the GPU, with a shot's
    /// copy in a shot run.
    pub submit: FramePart,
    /// Pointer samples (touch or mouse) that went to the pages since the
    /// frame before.
    pub touch_samples: u64,
    /// Whether a page still moves: a tween, an animation, a fling.
    pub is_animating: bool,
}

/// One part of a frame: how long it took, and the heap allocations made
/// meanwhile (`turbodot::alloc_count`).
///
/// Gotcha: the allocation counter counts every thread, so a worker that
/// allocates meanwhile (a picture's decode) lands in the part too.
#[derive(Clone, Copy, Debug, Default)]
pub struct FramePart {
    pub ms: f32,
    pub allocations: u64,
}

/// What the loop lends a hook: the program, the GPU once it is ready, and
/// the loop's own services.
pub struct Cx<'a, A: 'static> {
    /// The program: its pages and its state `A`.
    pub program: &'a mut Program<A>,
    /// None until [`Hooks::gpu_ready`].
    pub gpu: Option<CxGpu<'a>>,
    own_pages: &'a mut PageStack,
    screen: &'a mut ScreenService,
    readings: Option<&'a ScreenReadings>,
    insets: Option<InsetsReading>,
    window: Option<&'a Arc<Window>>,
    wake: Option<&'a EventLoopProxy<()>>,
    started: Instant,
    exit_requested: &'a mut bool,
}

/// The GPU, as [`Cx`] lends it.
pub struct CxGpu<'a> {
    /// The instance, adapter, device and queue.
    pub gpu: &'a crate::Gpu,
    /// The pages' renderer, which draws a picture the app hands it too.
    pub renderer: &'a mut UiRenderer,
    pub backend: wgpu::Backend,
    /// The window's surface in device pixels.
    pub size_px: (u32, u32),
}

/// The loop's own parts a [`Cx`] is made of, besides the program and the
/// GPU.
pub(crate) struct CxParts<'a> {
    pub screen: &'a mut ScreenService,
    pub readings: Option<&'a ScreenReadings>,
    pub insets: Option<InsetsReading>,
    pub window: Option<&'a Arc<Window>>,
    pub wake: Option<&'a EventLoopProxy<()>>,
    pub started: Instant,
    pub exit_requested: &'a mut bool,
}

impl<'a, A: 'static> Cx<'a, A> {
    pub(crate) fn new(ui: &'a mut Ui<A>, gpu: Option<CxGpu<'a>>, parts: CxParts<'a>) -> Self {
        let Ui { program, stack, .. } = ui;
        let CxParts { screen, readings, insets, window, wake, started, exit_requested } = parts;
        Cx { program, gpu, own_pages: stack, screen, readings, insets, window, wake, started, exit_requested }
    }
}

impl<A: 'static> Cx<'_, A> {
    /// When the loop started: the boot log's times count from it.
    pub fn started(&self) -> Instant {
        self.started
    }

    /// Seconds since the loop started.
    pub fn now_secs(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// The screen every page lays out against, as last measured.
    pub fn screen(&self) -> &Screen {
        self.screen.screen()
    }

    /// The safe area's edges in epx: the screen's insets plus the lift
    /// over a risen keyboard.
    pub fn safe(&self) -> EdgesEpx {
        self.screen.screen().safe_with_ime_lift(self.insets)
    }

    /// The window's own scale (winit's), or None before the window exists.
    pub fn window_scale(&self) -> Option<f32> {
        self.window.map(|w| w.scale_factor() as f32)
    }

    /// A handle that wakes the loop from any thread, or None when the loop
    /// is not running (`Loop::run`): a test's loop.
    pub fn waker(&self) -> Option<Waker> {
        self.wake.cloned().map(Waker)
    }

    /// Ends the loop after this frame.
    pub fn exit(&mut self) {
        *self.exit_requested = true;
    }

    /// Switches every page to `locale` (one layout again each: a page
    /// reads its strings at layout) and the text engine to `bcp47` (line
    /// breaking, a script's fallback). Allocates nothing beyond the
    /// `Arc`'s count: the table was built by the caller.
    ///
    /// A program that handed its languages over
    /// (`Program::set_translations`) calls `Program::set_language`: the
    /// loop's own pages follow it at their next frame.
    pub fn set_locale(&mut self, locale: Option<Arc<Locale>>, bcp47: &str) {
        self.own_pages.set_locale(locale.clone());
        self.program.set_locale(locale, bcp47);
    }

    /// Loads the face the language `id`'s script needs into the text
    /// engine, once per script. `may_scan`: whether a script with no known
    /// file may scan the OS's fonts (hundreds of ms). A page calls
    /// `host.fonts.load_script_font`.
    pub fn load_script_font(&mut self, id: &str, may_scan: bool) -> ScriptFont {
        self.program.load_script_font(id, may_scan)
    }

    /// A pretend notch over the screen (a PC; dev): `device` a phone's
    /// cutout, `edges` four insets, None for none. Every page lays out
    /// again when that changes the safe area.
    pub fn simulate_notch(&mut self, device: Option<(f32, f32)>, edges: Option<EdgesEpx>) {
        let Some(readings) = self.readings else { return };
        if self.screen.set_notch_simulation(device, edges, readings) {
            for (_, p) in self.own_pages.iter_mut() {
                p.runtime.dirty = true;
            }
        }
    }

    /// Sizes the window to `size_epx` (a PC; dev: a phone's screen),
    /// centered on its monitor.
    ///
    /// A maximized window ignores size writes, and the OS refuses a window
    /// beyond the work area while every phone preset is taller than a
    /// 1080p monitor at the window's own scale: so the window takes the
    /// largest px per epx, up to the OS's scale (a PC lays out at its own
    /// density, never a fixed 2), at which it fits; the epx size stays
    /// exact and only the picture gets smaller. The 24/80 slack covers the
    /// window's borders and title bar.
    ///
    /// Returns the window's new size in device pixels and its px per epx,
    /// or None with no window.
    pub fn set_window_size_epx(&mut self, size_epx: (i32, i32)) -> Option<((u32, u32), f32)> {
        let window: &Arc<Window> = self.window?;
        window.set_maximized(false);
        let monitor: (u32, u32) = window.current_monitor().map(|m| (m.size().width, m.size().height)).unwrap_or((1920, 1080));
        let usable: (f32, f32) = (monitor.0.saturating_sub(24) as f32, monitor.1.saturating_sub(80) as f32);
        let os_scale: f32 = window.scale_factor() as f32;
        let scale: f32 = os_scale.min((usable.0 / size_epx.0 as f32).min(usable.1 / size_epx.1 as f32));
        self.screen.set_desktop_density_override(Some(scale));
        let size_px: (u32, u32) = ((size_epx.0 as f32 * scale).round() as u32, (size_epx.1 as f32 * scale).round() as u32);
        let _ = window.request_inner_size(PhysicalSize::new(size_px.0, size_px.1));
        window.set_outer_position(PhysicalPosition::new(monitor.0.saturating_sub(size_px.0) as i32 / 2, monitor.1.saturating_sub(size_px.1) as i32 / 2));
        Some((size_px, scale))
    }

    /// Back to the OS's own px per epx after `set_window_size_epx`.
    pub fn drop_desktop_epx_scale(&mut self) {
        self.screen.set_desktop_density_override(None);
    }
}

/// Wakes the loop from any thread: the loop draws a frame.
#[derive(Clone)]
pub struct Waker(EventLoopProxy<()>);

impl Waker {
    pub fn wake(&self) {
        let _ = self.0.send_event(());
    }
}
