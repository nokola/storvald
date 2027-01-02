//! The loop (`Loop`): the window, the GPU, the input, the screen's
//! metrics and the pages.
//!
//! Start: the app theme's `windowBackground` stays up while the GPU
//! starts on a thread. One renderer, no CPU canvas.
//!
//! The loop reaches the OS only through a device (`device::Device`), and
//! the app's own work beside its program only through hooks
//! (`hooks::Hooks`). Idle: while nothing on screen can change
//! (`Awake`), a PC's loop WAITS for an OS event, and Android's parks in
//! the device's wait (`Device::wait_for_user_activity`).

use gogo_ui::prop;

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

use gogo_ui::page::{NO_STR, PropKey, Value};
use gogo_ui::access::AccessAsk;
use gogo_ui::{ImageKey, NodeId};
use gogo_ui::{Buttons, Draw, Event, EventKind, EventList, MOUSE_ID, Mods, Page, Phase, PointPx, RectEpx, Tool, Touch};
use gogo_wgpu::{ChangedParts, UiRenderer};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalSize, PhysicalSize};
use winit::event::{DeviceEvent, DeviceId, ElementState, MouseButton, MouseScrollDelta, StartCause, TouchPhase, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop};
use winit::window::{CursorGrabMode, Window, WindowId};

use crate::access_kit::WindowReader;
// The pages' platform bundle (insets, screen, locale).
use crate::app::App;
use crate::pages::PagePlatform;
use crate::pages::{PageUi, PageId, PageStack, UiAssets};
use crate::{ClipboardAct, EditBarPage, Program, SavedPages};
use crate::alloc_count;
use crate::android::{self, InsetsReading, PlatformEvent, PlatformTouch};
use crate::device::{Device, DialogHost};
use crate::device_asks::{DeviceAsks, WindowAsk};
use crate::four_finger;
use crate::gpu_start::{self, GpuDriver};
use crate::inside::outer::{Outer, PictureToDraw};
use crate::hooks::{Cx, CxGpu, CxParts, FrameFacts, FrameNumbers, FramePart, GpuStartCx, GpuStartHooks, Hooks, Waker};
use crate::orientation::SetOrientation;
use crate::panic::{self, catch_panic};
use crate::screen::{EdgesEpx, Screen, ScreenReadings, ScreenService, SizeEpx};
use crate::start_options::{DrawWith, Shot, StartOptions};
use crate::title_bar;
use crate::window_color;
use gogo_ui::{Epx, PointEpx, Px, PxPerDp, PxPerEpx, SizePx, WholeSizePx, ZoomBy};

#[cfg(target_os = "windows")]
mod dragged_pane_window;
#[cfg(target_os = "windows")]
use dragged_pane_window::DraggedPaneWindow;
mod loop_window;
use loop_window::LoopWindow;
mod more_windows;
use more_windows::MoreWindow;
mod when_inside;
mod window_pictures;
use window_pictures::{FramePlan, WindowPictures, has_8_bits_a_channel};

/// How far a touchpad's scroll goes for one notch of a mouse wheel.
///
/// Needed because a touchpad reports its scroll in pixels and a wheel in
/// notches, and a page reads notches: a two-finger scroll the length of a
/// wheel's notch moves it as far as that notch.
const TOUCHPAD_EPX_PER_NOTCH: Epx = Epx(48.0);

/// The notches of one turn of the wheel, sideways and up: a wheel's lines as
/// they are, a touchpad's pixels at `px_per_epx` divided into notches.
/// Above 0: to what is at the left, and away from the user.
///
/// One of them is 0, the shorter: fingers that go down a page go a little
/// sideways too, and its lines stay still.
fn wheel_notches(delta: MouseScrollDelta, px_per_epx: PxPerEpx) -> (f32, f32) {
    let (sideways, up): (f32, f32) = match delta {
        MouseScrollDelta::LineDelta(sideways, lines) => (sideways, lines),
        MouseScrollDelta::PixelDelta(by) => {
            let notches = |by: f64| Px(by as f32) / (TOUCHPAD_EPX_PER_NOTCH * px_per_epx);
            (notches(by.x), notches(by.y))
        }
    };
    if sideways.abs() > up.abs() { (sideways, 0.0) } else { (0.0, up) }
}

/// When the next try at a window the app cannot draw to is due: no
/// surface yet, a refused configure, a failed acquire.
///
/// Needed because nothing else paces those frames: no present waits for
/// the screen and the idle park needs a drawable surface, so the loop
/// spun a CPU core; and five failed acquires in a row dropped the GPU for
/// the rest of the session, the picture frozen. Tries start `FIRST`
/// apart and double up to `MAX`; the loop
/// sleeps in between (`control_flow_between_frames`), and a drawn frame
/// starts the count over. Nothing ever gives up while the app is in front.
struct DrawRetry {
    delay: Duration,
    at: Option<Instant>,
}

impl DrawRetry {
    const FIRST: Duration = Duration::from_millis(50);
    const MAX: Duration = Duration::from_secs(2);

    fn new() -> DrawRetry {
        DrawRetry { delay: DrawRetry::FIRST, at: None }
    }

    /// Schedules the next try one delay from `now`, and doubles the delay
    /// for the one after.
    fn back_off(&mut self, now: Instant) {
        self.at = Some(now + self.delay);
        self.delay = (self.delay * 2).min(DrawRetry::MAX);
    }

    /// A frame drew, or the window went away: no try pending, and the next
    /// failure starts from `FIRST` again.
    fn reset(&mut self) {
        *self = DrawRetry::new();
    }

    fn is_waiting(&self, now: Instant) -> bool {
        self.at.is_some_and(|at| now < at)
    }
}

/// What the GPU thread hands back.
struct GfxCore {
    instance: wgpu::Instance,
    /// Kept to read a new surface's formats at adopt and resume.
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    /// The window's surface; None until the main thread makes one, and
    /// while the app is in the background.
    ///
    /// None when the GPU thread started without one (the switch to GL:
    /// that thread never touches the window), when the window it was made
    /// for is gone, and from `suspended` to `resumed`: dropped there so its
    /// swapchain's full-screen buffers go with the window. Made and
    /// configured on the main thread only
    /// (`Gfx::attach_surface`): a GL surface keeps the bare Android window,
    /// and a GPU thread that configured it after Android had freed that
    /// window crashed inside libEGL.
    surface: Option<wgpu::Surface<'static>>,
    config: wgpu::SurfaceConfiguration,
    ui_renderer: UiRenderer,
    /// The instance, adapter, device and queue above as the one value
    /// `Program::gpu_draw_beside` takes. wgpu's handles are counted
    /// references: this shares the device, it makes no second one.
    program_gpu: crate::Gpu,
    /// Which backend the adapter is on — GL on a phone with no Vulkan, or
    /// on a Vulkan driver the known-bad list names; an app's settings page
    /// can show it.
    backend: wgpu::Backend,
}

struct Gfx {
    core: GfxCore,
    /// The surface's last `configure_surface` was refused (or never ran):
    /// the next frame configures again before it acquires, and draws
    /// nothing until one takes.
    needs_configure: bool,
    /// The surface's swapchain was told the color to show where a frame
    /// does not cover the window (`window_color::color_behind_frames`).
    /// A new surface has a new swapchain, which was not.
    is_surface_colored: bool,
    /// When a frame that could not draw is tried again.
    retry: DrawRetry,
    /// The depth buffer of a program whose pages ask for one
    /// (`Program::depth_format`), and the surface size it was made for;
    /// None for every other program, and while the app is in the
    /// background.
    depth: Option<(wgpu::TextureView, WholeSizePx)>,
    /// What the surface's last frames showed, so that a frame paints only what
    /// changed (`draw_pages`).
    pictures: WindowPictures,
}

/// How the pass that draws a window's picture of `size` begins: cleared to
/// `background`, or as it is when `ui`'s pages paint every pixel of it.
///
/// Needed because a clear of a window's picture costs a PC's GPU as much as
/// painting all of it: half of the time of a frame of Storvald on a 4K screen.
///
/// Gotcha: Android always clears. A phone's GPU clears in its own small memory
/// at no cost, and on OpenGL a pass that does not clear may first read the
/// whole old picture into it.
fn clear_window_unless_pages_cover_it(ui: &UiRenderer, size: WholeSizePx, background: wgpu::Color) -> wgpu::LoadOp<wgpu::Color> {
    // A picture of an outer program may be larger than the pages.
    if cfg!(target_os = "android") || !has_8_bits_a_channel(ui) || ui.screen() != size || !ui.is_every_pixel_opaque() {
        return wgpu::LoadOp::Clear(background);
    }
    // SAFETY: an opaque box is drawn over every pixel. Blending takes what was
    // there times 0, which is 0 for whatever 8 bits the memory held; a float
    // format could hold a NaN, which stays one.
    wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() })
}

/// Configures `surface` for `config` and says whether that took, instead
/// of letting wgpu report the refusal to the uncaptured-error log.
///
/// Needed because a refused `configure` is not the end of it: wgpu arms a
/// surface's error reporting only when `configure` succeeds, so the next
/// acquire on a never-configured surface panics ("Surface is not
/// configured for presentation") and closes the app. A refused reconfigure
/// (rotate, fold) left the old size on screen while the pages laid out for
/// the new one. The phone refuses when the window is already gone or in
/// use, when it is out of memory, or when the GPU wait inside `configure`
/// gives up (about 2.1 s on GL).
///
/// The error scopes are this thread's; the GPU start thread and the main
/// thread may both call it.
pub(crate) fn configure_surface(device: &wgpu::Device, surface: &wgpu::Surface<'static>, config: &wgpu::SurfaceConfiguration) -> bool {
    let scopes = [wgpu::ErrorFilter::Validation, wgpu::ErrorFilter::OutOfMemory, wgpu::ErrorFilter::Internal].map(|filter| device.push_error_scope(filter));
    surface.configure(device, config);
    let mut took: bool = true;
    // Innermost first: scopes pop in the reverse of their push order.
    for scope in scopes.into_iter().rev() {
        if let Some(e) = pollster::block_on(scope.pop()) {
            log::warn!("TURBODOT_SURFACE configure {}x{} refused: {e}", config.width, config.height);
            took = false;
        }
    }
    took
}

impl Gfx {
    fn new(core: GfxCore) -> Gfx {
        Gfx { core, needs_configure: true, is_surface_colored: false, retry: DrawRetry::new(), depth: None, pictures: WindowPictures::default() }
    }

    /// Makes the depth buffer for this frame's pass when the program's
    /// pages ask for one and the surface has no buffer of its size yet.
    ///
    /// `size`: the size of what the pass draws into.
    ///
    /// Needed at every road to a new size (the GPU's adopt, a resize, a
    /// resume) and made here, at the frame, so each road is one: a
    /// `depth=true` Surface draws against a buffer of the pass's size.
    fn ready_depth(&mut self, size: WholeSizePx) {
        let Some(format) = self.core.ui_renderer.depth_format() else { return };
        if self.depth.as_ref().is_some_and(|(_, made_for)| *made_for == size) {
            return;
        }
        self.depth = Some((crate::depth_buffer(&self.core.device, format, size), size));
    }

    /// Records the frame `UiRenderer::prepare_pages` prepared, of `program`'s
    /// pages, into `picture`: only what changed since that picture was
    /// painted last, where that is known (`WindowPictures`).
    ///
    /// `age`: how many presents ago that was (`WindowPictures::plan_frame`).
    ///
    /// Needed in one place because the first window and the ones after it are
    /// drawn the same way.
    ///
    /// Returns the encoder to submit, and where the screen changes, for
    /// `WindowPictures::present`.
    fn draw_pages<A: App>(&mut self, program: &mut Program<A>, picture: &wgpu::Texture, age: Option<u32>, background: wgpu::Color) -> (wgpu::CommandEncoder, ChangedParts) {
        let size: WholeSizePx = WholeSizePx::new(picture.width(), picture.height());
        self.ready_depth(size);
        let view: wgpu::TextureView = picture.create_view(&Default::default());
        let mut encoder: wgpu::CommandEncoder = self.core.device.create_command_encoder(&Default::default());
        let renderer: &mut UiRenderer = &mut self.core.ui_renderer;
        program.ask_surface_changes(renderer);
        let program: &Program<A> = program;
        // A `draw=gpu` Surface that is turned, faded or darkened: its page
        // draws it into the Surface's own texture, before the pass that shows
        // the texture. A page with nothing to draw there asks for no pass, and
        // no texture is made.
        renderer.render_surface_pictures(&self.core.device, &mut encoder, &mut |place, target| {
            program.draw_gpu_surface(place, target);
        });
        let FramePlan { paint, damage, flashes }: FramePlan = self.pictures.plan_frame(renderer, age, background, program.debug_painting());
        let begins_with: wgpu::LoadOp<wgpu::Color> = match &paint {
            ChangedParts::Whole => clear_window_unless_pages_cover_it(renderer, size, background),
            ChangedParts::Parts(_) => wgpu::LoadOp::Load,
        };
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("present"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: begins_with, store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: self.depth.as_ref().map(|(depth, _)| crate::depth_attachment(depth)),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        // An outer program's picture may be larger than this program.
        let screen: WholeSizePx = renderer.screen();
        if size != screen {
            pass.set_viewport(0.0, 0.0, screen.w as f32, screen.h as f32, 0.0, 1.0);
        }
        match paint {
            ChangedParts::Parts(parts) => {
                if !renderer.is_every_pixel_opaque() {
                    renderer.fill_parts(&self.core.device, &self.core.queue, &mut pass, &parts, background);
                }
                renderer.render_parts(&mut pass, &parts, &mut |place, target| {
                    program.draw_gpu_surface(place, target);
                });
            }
            // A `draw=gpu` Surface is of a page of the program (the stickers
            // page's layer): the program has that page draw it.
            ChangedParts::Whole => renderer.render_with(&mut pass, &mut |place, pass| {
                program.draw_gpu_surface(place, pass);
            }),
        }
        renderer.debug_render_flashes(&self.core.device, &self.core.queue, &mut pass, &flashes);
        drop(pass);
        (encoder, damage)
    }

    /// Whether the next frame can draw without trying anything first: a
    /// configured surface and no try pending. The Android idle park waits
    /// only then; a park would hold back a pending try until the next
    /// touch.
    fn can_draw(&self) -> bool {
        self.core.surface.is_some() && !self.needs_configure && self.retry.at.is_none()
    }

    /// Readies the window's surface to draw, on the main thread: makes one
    /// on `window` when there is none, then configures it. A refused
    /// surface leaves `surface` None and a refused configure sets
    /// `needs_configure`; the frame tries again on `retry`.
    fn attach_surface(&mut self, window: Arc<Window>) {
        if self.core.surface.is_none() {
            // wgpu-hal panics (not Err) when Android refuses the window, as
            // in `start_gpu`.
            match catch_panic(|| self.core.instance.create_surface(window)) {
                Ok(Ok(surface)) => {
                    self.core.surface = Some(surface);
                    self.is_surface_colored = false;
                }
                Ok(Err(e)) => {
                    log::warn!("TURBODOT_SURFACE new surface refused: {e}");
                    return;
                }
                Err(_) => {
                    log::warn!("TURBODOT_SURFACE new surface panicked");
                    return;
                }
            }
        }
        let surface: &wgpu::Surface<'static> = self.core.surface.as_ref().expect("made above");
        // The UI renderer was built for `config.format` before any surface
        // existed on the GL road. Every Android surface offers Rgba8Unorm;
        // one that does not is named here, and its configure is refused
        // (drawing stays stopped) instead of the app closing.
        let caps: wgpu::SurfaceCapabilities = surface.get_capabilities(&self.core.adapter);
        if !caps.formats.is_empty() && !caps.formats.contains(&self.core.config.format) {
            log::error!("TURBODOT_SURFACE the window offers {:?}, not the UI's {:?}", caps.formats, self.core.config.format);
        }
        self.needs_configure = !configure_surface(&self.core.device, surface, &self.core.config);
        log::info!("TURBODOT_SURFACE {}x{} {:?} configured: {}", self.core.config.width, self.core.config.height, self.core.config.format, !self.needs_configure);
    }

    /// An acquire found the surface lost (or its state broken): dropped
    /// now, and a new one attached at the next try (wgpu: a lost surface
    /// is made anew, then configured). `why` names it in the log.
    fn drop_lost_surface(&mut self, now: Instant, why: &str) {
        log::warn!("TURBODOT_SURFACE acquire: surface {why}, making a new one in {:?}", self.retry.delay);
        self.core.surface = None;
        self.retry.back_off(now);
    }

    /// Drops the current surface, whose window Android destroyed, and
    /// attaches one on `window`; the device and the app's GPU work stay.
    fn replace_surface(&mut self, window: Arc<Window>) {
        self.core.surface = None;
        self.attach_surface(window);
    }

    /// Submits `encoder`, whose pass draws `frame`, and saves that picture as
    /// `shot` asks (`--shot`), with where the pages' nodes are.
    fn save_shot<A: App>(&self, mut encoder: wgpu::CommandEncoder, frame: &wgpu::Texture, ui: &Ui<A>, shot: &Shot) {
        // Copy the finished frame out before it goes to the screen.
        let staging = copy_frame_to_buffer(&self.core.device, &mut encoder, frame, self.core.config.width, self.core.config.height);
        self.core.queue.submit([encoder.finish()]);
        save_frame(&self.core.device, &staging, self.core.config.width, self.core.config.height, self.core.config.format, &shot.out);
        // Off-screen nodes next to the shot (`<stem>.offscreen.txt`):
        // the parity run counts them per page — a grown box shoves its
        // anchored children past the edge while a dark page's pixel
        // mean barely moves.
        let viewport: RectEpx = RectEpx::at(PointEpx::ZERO, SizePx::new(self.core.config.width as f32, self.core.config.height as f32) / shot.px_per_epx);
        let mut lines = String::new();
        for (_, p) in ui.stack.iter() {
            for id in gogo_ui::layout::offscreen(&p.page, p.kept.frame(), viewport) {
                let r = p.kept.rects()[id.index()];
                let name = p.page.str(p.page.nodes[id.index()].name);
                lines.push_str(&format!("{} {} {} {} {}\n", if name.is_empty() { "(unnamed)" } else { name }, r.x, r.y, r.w, r.h));
            }
        }
        let sidecar = shot.out.with_extension("offscreen.txt");
        if let Err(e) = std::fs::write(&sidecar, &lines) {
            log::warn!("offscreen sidecar {}: {e}", sidecar.display());
        }
        println!("TURBODOT_OFFSCREEN {}", lines.lines().count());
        if shot.rects {
            for (_, p) in ui.stack.iter() {
                for (i, node) in p.page.nodes.iter().enumerate() {
                    if node.name != NO_STR && i < p.kept.rects().len() {
                        let r = p.kept.rects()[i];
                        println!("TURBODOT_RECT {} {} {} {} {}", p.page.str(node.name), r.x, r.y, r.w, r.h);
                    }
                }
            }
        }
    }
}

/// What one GPU bring-up attempt ended as; `P` the app's GPU parts
/// (`GpuStartHooks::Parts`).
enum GpuStart<P> {
    Ready(Box<GfxCore>, P),
    /// This phone's Vulkan driver is on the known-bad list: start again
    /// on GL.
    UseGl,
    /// Windows, Direct3D 12 asked for alone: it offers only a software
    /// adapter, or the test switch refused it. The GPU starts again
    /// with every backend.
    UseEveryBackend,
    /// No usable GPU at all — the window keeps its theme background.
    Refused,
}

/// What the GPU thread sends the main thread when it is done.
///
/// Kept large (a whole `GfxCore`): one is sent once per GPU start, so a
/// Box would add an allocation and buy nothing.
#[allow(clippy::large_enum_variant)]
enum GpuThreadEnd<P> {
    /// A device and the app's GPU parts, or None when no GPU could be
    /// started.
    Core(Option<(GfxCore, P)>),
    /// Direct3D 12 alone gave no GPU: the main thread starts the GPU
    /// again with every backend.
    ///
    /// Needed because that second start makes an instance and a surface
    /// of its own, and on Windows only the main thread reaches the
    /// window.
    StartAgainWithEveryBackend,
}

/// The window's surface and its size in device pixels, as the main thread
/// sends them to a GPU start that began before the window was made.
type SurfaceAndSize = (wgpu::Surface<'static>, PhysicalSize<u32>);

/// The window's surface for one GPU start (`Loop::create_gfx_core`),
/// with the window's size in device pixels.
///
/// Needed because a start on Direct3D 12 alone begins before the window
/// is made (`Loop::start_gpu_before_window`): its thread makes the
/// adapter and the device with no surface and takes the surface after
/// them.
enum StartSurface {
    /// A surface the main thread made before the GPU's thread started.
    /// None on the switch to GL, whose surface the main thread makes at
    /// adopt (`Gfx::attach_surface`).
    Made(Option<wgpu::Surface<'static>>, PhysicalSize<u32>),
    /// The window is made while the GPU starts: the main thread sends
    /// its surface once it has one (`Loop::start_gpu`). A sender dropped
    /// with nothing sent: the window refused its surface.
    Coming(Receiver<SurfaceAndSize>),
}

/// The main thread's ends of a GPU start that began before the window
/// was made (`Loop::start_gpu_before_window`).
struct GpuBeforeWindow {
    /// The GPU thread's instance, sent as soon as it is made.
    ///
    /// Needed because a surface is made by the instance its device comes
    /// from, and on Windows only the main thread reaches the window.
    instance: Receiver<wgpu::Instance>,
    /// Takes the window's surface and size for the GPU's thread.
    surface: Sender<SurfaceAndSize>,
}

/// The least time between two frames drawn on the CPU.
///
/// Needed because nothing paces them: a GPU frame waits for the screen,
/// a CPU frame is done when it is copied into the window.
const CPU_FRAME_GAP: Duration = Duration::from_millis(16);

/// So long from its start a program lets a change of its live code wait for the
/// GPU (`Loop::take_live_news`).
///
/// Less than the 2 seconds after which Rinko's player takes the project's code
/// for one that hangs, and stops it.
#[cfg(feature = "live")]
const LONGEST_WAIT_FOR_GPU: Duration = Duration::from_millis(1500);

/// The loop's frames drawn on the CPU, until the GPU's first frame
/// (`DrawWith::CpuThenGpuOnWindows`).
#[derive(Default)]
struct CpuFrames {
    #[cfg(not(target_os = "android"))]
    renderer: Option<crate::cpu_frame::CpuRenderer>,
    /// When the last one was drawn.
    last_at: Option<Instant>,
    /// How many were drawn.
    count: u32,
    /// How many times the loop's frame ran while no GPU drew, a CPU
    /// frame drawn in it or not: the GPU's first frame prints it.
    turns: u32,
}

/// What a frame is drawn into.
enum FrameTarget {
    /// The window's next picture.
    Window(wgpu::SurfaceTexture),
    /// A picture of the program this one runs inside.
    Outer(PictureToDraw),
}

impl FrameTarget {
    fn texture(&self) -> &wgpu::Texture {
        match self {
            FrameTarget::Window(frame) => &frame.texture,
            FrameTarget::Outer(picture) => &picture.texture,
        }
    }

    /// How many presents ago this picture was on the screen; 0 when nobody
    /// knows what it shows, `None` for an outer program's.
    fn age(&self) -> Option<u32> {
        match self {
            FrameTarget::Window(frame) => Some(frame.age()),
            FrameTarget::Outer(_) => None,
        }
    }
}

/// What the pages' part of a frame hands the part that draws it
/// (`Loop::frame_ui`).
struct UiFrame {
    px_per_epx: PxPerEpx,
    is_animating: bool,
    /// The state's part and the pages' part, for the frame's numbers.
    app: FramePart,
    pages_frame: FramePart,
    ui_start: Instant,
    ui_allocs_at: u64,
}

/// What a GPU bring-up needs besides the window, instance, surface and
/// the app's hooks: the start options it reads, the test switches.
struct GpuBoot {
    shot: bool,
    /// `StartTests::known_bad_driver`.
    known_bad_driver_test: bool,
    /// `StartOptions::gl_debug_calls`, for the start on GL.
    gl_debug_calls: gpu_start::GlDebugCalls,
    /// `StartOptions::gpu_features`.
    gpu_features: wgpu::Features,
    /// This start asked for Direct3D 12 alone (`starts_on_dx12_alone`).
    is_dx12_alone: bool,
    /// `StartTests::dx12_refused`.
    dx12_refuse_test: bool,
    /// `Program::depth_format`: the UI renderer is made for it.
    depth_format: Option<wgpu::TextureFormat>,
}

/// The format the UI is drawn in when no surface says which: one that every
/// window made later offers.
///
/// Rgba8Unorm on Android and on GL: wgpu's GL lists it first for any window,
/// Android's Vulkan swapchains must have it. Bgra8Unorm elsewhere, as a window
/// has it there on Direct3D 12, Metal and a PC's Vulkan: a program that started
/// inside another one may open a window later.
fn format_with_no_surface(backend: wgpu::Backend) -> wgpu::TextureFormat {
    if cfg!(target_os = "android") || backend == wgpu::Backend::Gl { wgpu::TextureFormat::Rgba8Unorm } else { wgpu::TextureFormat::Bgra8Unorm }
}

/// Whether the GPU start asks wgpu for Direct3D 12 alone.
///
/// Needed because wgpu's own choice on Windows starts Direct3D 12, Vulkan
/// and OpenGL before it draws with one of them: on the dev PC the first
/// frame takes 906 ms that way and 508 ms with Direct3D 12 alone.
///
/// A backend named by the build or the command line (`asked`) or by the
/// `WGPU_BACKEND` variable (`from_env`) is used as named. A `--shot` run
/// keeps wgpu's own choice, so its pictures stay the ones the parity
/// checks compare. After a start on Direct3D 12 alone gave no GPU
/// (`has_failed`), the next start asks for every backend.
fn starts_on_dx12_alone(is_windows: bool, asked: Option<wgpu::Backends>, from_env: Option<wgpu::Backends>, is_shot: bool, has_failed: bool) -> bool {
    is_windows && asked.is_none() && from_env.is_none() && !is_shot && !has_failed
}

/// The frame's draw lists for the UI renderer: the program's pages, the
/// loop's own (the edit bar) on top (`DrawLists`).
struct FrameLists<'a, A: App> {
    ui: &'a Ui<A>,
}

impl<A: App> gogo_wgpu::DrawLists for FrameLists<'_, A> {
    fn for_each_list<'a>(&'a self, f: &mut dyn FnMut(&[Draw], &'a Page)) {
        gogo_wgpu::DrawLists::for_each_list(&self.ui.program, f);
        self.ui.for_each_draws(f);
    }
}

/// The loop's own pages, for the program's picture loader: the pictures
/// they draw this frame, and the ones their live pages name
/// (`turbodot::pages::HostPages`).
struct OwnPages<'a> {
    stack: &'a PageStack,
}

impl crate::pages::HostPages for OwnPages<'_> {
    fn wanted_images(&self, wanted: &mut Vec<ImageKey>) {
        self.stack.wanted_images(wanted);
    }

    fn mark_pictures(&self, live: &mut [bool]) {
        self.stack.mark_pictures(live);
    }
}

pub(crate) struct Ui<A: App> {
    pub(crate) stack: PageStack,
    /// The app's program: its pages, drawn under the loop's own. It owns
    /// the text engine and the picture table every page uses, and loads
    /// every picture.
    pub(crate) program: Program<A>,
    /// True when the program's last frame said its state or one of its
    /// pages still needs frames (a timer of the state's, a tip that
    /// slides or fades).
    is_program_moving: bool,
    /// The built-in Input edit bar (`edit_bar.gogo`), the one page of the
    /// loop's own stack, over every page of the program: the loop shows
    /// and docks it while a field's long-press raise stands and answers
    /// its taps itself — no app handlers.
    edit_bar: PageId,
    /// The bar's page as the program's build compiled it, and the nodes
    /// the loop drives (`Program::edit_bar_page`).
    edit_bar_page: EditBarPage,
    last_tick: Instant,
}

impl<A: App> Ui<A> {
    fn new(program: Program<A>) -> Ui<A> {
        // The edit bar floats over every page of the program, an app's
        // debug overlay included; its see-through root never claims a touch,
        // only its buttons do.
        let mut stack: PageStack = PageStack::new();
        let edit_bar_page: EditBarPage = program.edit_bar_page();
        let edit_bar: PageId = stack.add(PageUi::from_static(edit_bar_page.page));
        Ui { stack, program, is_program_moving: false, edit_bar, edit_bar_page, last_tick: Instant::now() }
    }

    /// The frame's picture work, by the program's loader, which is the
    /// one loader of the renderer. It decodes and uploads every picture
    /// the pages' current draw commands name that the renderer has not
    /// got yet: the loop's own pages' and the program's. The renderer draws nothing for a missing key, so this
    /// runs before `prepare_pages`. A `loading=lazy` picture goes to
    /// TurboDot's decode thread and uploads in a later frame; until then
    /// its box draws empty.
    ///
    /// `was_page_freed`: a page of the loop's own was freed since the last
    /// call. The loader then frees the GPU copy of every `release=unused`
    /// picture no live page names.
    /// Never on an ordinary frame: that walk reads every live page's
    /// pictures.
    ///
    /// Returns how many pictures it uploaded.
    fn load_pictures_for_draws(&mut self, gpu: &crate::Gpu, renderer: &mut UiRenderer, was_page_freed: bool) -> usize {
        let Ui { program, stack, .. } = self;
        if was_page_freed {
            program.host_freed_a_page();
        }
        let to_decode_before: usize = program.assets().images.pending_count();
        program.gpu_draw_beside(renderer, gpu, &OwnPages { stack: &*stack });
        // A freed picture counts as "to decode" again: no upload then.
        to_decode_before.saturating_sub(program.assets().images.pending_count())
    }

    /// In-flight lazy image loads, for a test that waits until they are
    /// done before it reads a picture.
    #[allow(dead_code)]
    pub fn lazy_pending(&self) -> usize {
        self.stack.lazy_pending(self.program.assets())
    }

    /// Lays every page out now (the boot warm, the pins).
    fn relayout_all(&mut self, size: WholeSizePx, px_per_epx: PxPerEpx) {
        let Ui { stack, program, .. } = self;
        let assets: &UiAssets = program.assets();
        for (_, p) in stack.iter_mut() {
            p.relayout(size, px_per_epx, assets);
        }
    }

    /// Hands the program this frame's screen: `screen`, and `safe`, its
    /// safe edges plus the IME lift. First in a frame, before the hooks'
    /// `before_pages`, and before the program's state and its pages hear
    /// of a change (`Program::screen_changed`): all of them read the
    /// frame's screen off the program.
    ///
    /// Returns the platform every page reads, built from them and the
    /// assets' language: the screen class and turn from the view's size.
    fn set_screen(&mut self, screen: &Screen, safe: EdgesEpx) -> PagePlatform {
        let view: SizeEpx = screen.view_epx;
        let mut platform: PagePlatform = PagePlatform::new(safe, gogo_ui::Orientation::from_view(view), gogo_ui::ScreenClass::from_view(view), self.program.assets().locale.clone());
        platform.epx_per_dp = gogo_ui::EpxPerDp(screen.at_least_scale);
        self.program.set_screen(screen, safe);
        platform
    }

    /// The pages' part of a frame, after the program's state had its own
    /// (`Program::app_frame`): advances tweens/anims/flings, then lays
    /// out every page that changed against `platform` (`set_screen`).
    ///
    /// Returns true while a page moves.
    fn frame_pages(&mut self, dt: f32, size: WholeSizePx, px_per_epx: PxPerEpx, platform: &PagePlatform) -> bool {
        let is_program_animating: bool = self.program.frame_after_app(size.to_size_px() / px_per_epx, dt);
        self.is_program_moving = is_program_animating;
        let is_stack_moving: bool = self.stack.frame(dt, size, px_per_epx, platform, self.program.assets());
        is_stack_moving | is_program_animating
    }

    /// A whole frame, as `redraw_gpu` runs it in three steps: the screen,
    /// the program's state, the pages.
    #[cfg(test)]
    fn frame(&mut self, dt: f32, size: WholeSizePx, screen: &Screen, safe: EdgesEpx) -> bool {
        let platform: PagePlatform = self.set_screen(screen, safe);
        self.program.app_frame(dt);
        self.frame_pages(dt, size, screen.px_per_epx, &platform)
    }

    /// True while the program still needs frames with nobody touching
    /// the screen: a page moves, or a `loading=lazy` picture is still on
    /// the decode thread. The app's hooks can ask for frames too
    /// (`Hooks::needs_frames`), and the state and each page are asked
    /// at the frame's end (`App::needs_frames`, `Page::needs_frames`).
    ///
    /// Needed by the loop's sleep (the park on Android, the idle wait on
    /// a PC): asleep, a tip would stop half shown, and a late picture
    /// would show only at the next touch.
    fn is_program_busy(&self) -> bool {
        self.is_program_moving || self.program.is_loading_pictures()
    }

    /// The frame's dt the way `frame` measures it (the hooks' frame shares
    /// it).
    fn frame_dt(&mut self) -> f32 {
        let now = Instant::now();
        let dt = now.duration_since(self.last_tick).as_secs_f32().min(0.1);
        self.last_tick = now;
        dt
    }

    /// Drives the built-in edit-bar page (`edit_bar.gogo`, topmost):
    /// shown while a field's long-press raise (`Runtime::edit_bar`)
    /// stands on a field of any page, hidden otherwise.
    /// Cut/Copy need a selection and All needs text (absent buttons pack
    /// away); the `bar` row docks against the field through
    /// `edit_bar_anchor`. Runs every frame — a same-value write is free,
    /// so a standing bar costs nothing.
    fn sync_edit_bar(&mut self, size: WholeSizePx, px_per_epx: PxPerEpx) {
        let bi: PageId = self.edit_bar;
        let names: EditBarPage = self.edit_bar_page;
        // The loop's own pages first, then the program's: the order they are
        // drawn in from the top.
        let raised: Option<(&PageUi, gogo_ui::NodeId)> = match self.stack.edit_bar_raised().filter(|(id, _)| *id != bi) {
            Some((pi, field)) => Some((self.stack.get(pi), field)),
            None => self.program.edit_bar_raised().and_then(|(pi, field)| self.program.page_ui(pi).map(|p| (p, field))),
        };
        let Some((p, field)) = raised else {
            let b = self.stack.get_mut(bi);
            b.runtime.set_visible(&mut b.page, gogo_ui::NodeId::new(0), false);
            b.relayout(size, px_per_epx, self.program.assets());
            return;
        };
        // A Document's text is read only, unless it is typed in
        // (`editable=true`): Copy and All, no Cut and no Paste, the bar
        // docked at the selection, not at the whole text.
        let (has_sel, has_text, field_rect, is_read_only) = {
            let is_document: bool = p.page.nodes[field].kind == gogo_ui::page::Kind::Document;
            let has_sel = if is_document { p.runtime.selected_places(field).is_some() } else { p.runtime.selection.is_some_and(|(n, _, _)| n == field) };
            let has_text = is_document || matches!(p.kept.look().prop(&p.page, field, PropKey::Text), Some(Value::VText { text, key }) if !(p.page.str(text).is_empty() && key == gogo_ui::page::NO_KEY));
            let field_rect: RectEpx = if is_document { p.page.selection_box(field, p.kept.rects()).unwrap_or(p.kept.rects()[field.index()]) } else { p.kept.rects()[field.index()] };
            (has_sel, has_text, field_rect, is_document && !p.runtime.is_editable(&p.page, field))
        };
        let b = self.stack.get_mut(bi);
        b.runtime.set_visible(&mut b.page, gogo_ui::NodeId::new(0), true);
        b.runtime.set_visible(&mut b.page, names.cut, has_sel && !is_read_only);
        b.runtime.set_visible(&mut b.page, names.copy, has_sel);
        b.runtime.set_visible(&mut b.page, names.paste, !is_read_only);
        b.runtime.set_visible(&mut b.page, names.all, has_text);
        b.relayout(size, px_per_epx, self.program.assets());
        let bar = b.kept.rects()[names.bar.index()];
        let at: PointEpx = gogo_ui::input::edit_bar_anchor(field_rect, bar.w, bar.h, Px(size.w as f32) / px_per_epx);
        b.runtime.set_prop(names.bar, prop::MARGIN_LEFT, at.x);
        b.runtime.set_prop(names.bar, prop::MARGIN_TOP, at.y);
        b.relayout(size, px_per_epx, self.program.assets());
    }

    /// Drops the edit bar wherever a page raised it (a bar button was
    /// answered, or code closes it).
    fn dismiss_edit_bar(&mut self) {
        self.stack.dismiss_edit_bar();
        self.program.dismiss_edit_bar();
    }

    /// Select-all on the page holding focus — the edit bar's All.
    fn select_all_focused(&mut self) {
        self.stack.select_all_focused();
        self.program.select_all();
    }

    /// The loop's own pages' draw lists in draw order, a page mid-slide
    /// as a posed copy (a slide's frames allocate that copy; a still
    /// frame allocates nothing).
    fn for_each_draws<'a>(&'a self, f: &mut dyn FnMut(&[Draw], &'a Page)) {
        self.stack.for_each_draws(&mut |draws, page, pose| match pose {
            Some(p) => {
                let copy: Vec<Draw> = draws.iter().map(|d| d.posed(p.offset_x, p.offset_y, p.alpha)).collect();
                f(&copy, page);
            }
            None => f(draws, page),
        });
    }

    /// Flips every page that declares the arrangement `name` to it, the
    /// program's and the loop's own: a shot's `--go`.
    ///
    /// Needed so a shot pictures a page in one of its arrangements with
    /// no code of the page running; a `--page` shot's page stands on the
    /// program's layer. A miss prints a TURBODOT_SHOT line, because a
    /// silent miss would shoot the page's first arrangement and read as
    /// a mystery diff.
    ///
    /// Returns whether any page declares it.
    fn go(&mut self, name: &str) -> bool {
        let is_on_program: bool = self.program.go_arrangement(name);
        let is_on_own_pages: bool = self.stack.go(name);
        let has_any: bool = is_on_program || is_on_own_pages;
        if !has_any {
            println!("TURBODOT_SHOT go: no page declares arrangement `{name}`");
        }
        has_any
    }

    /// Keyboard events go to the page holding focus; with focus nowhere,
    /// Tab enters the topmost page that has a reachable box and other
    /// keys land on no one.
    fn key(&mut self, k: gogo_ui::Key, mods: Mods) -> Option<(PageId, EventList)> {
        self.stack.key(k, mods, self.program.assets())
    }

    /// Mouse motion: the topmost page under the cursor hovers, every
    /// other page un-hovers. Mouse ONLY — touch never reaches this, so a
    /// finger leaves no sticky hover look.
    ///
    /// A page of the program hovers when no page of the loop's own is
    /// under the cursor.
    fn hover(&mut self, at: PointEpx, t: f64, mods: Mods) {
        let top = self.stack.top_under(at);
        let sample: Touch = Touch { mods, ..Touch::mouse(Phase::Move, at, t, Buttons::NONE) };
        // No page of the loop's own has `on:hover=`: nothing is heard.
        let mut heard: Vec<(PageId, Event)> = Vec::new();
        self.stack.hover(top, sample, &mut heard);
        if top.is_some() {
            self.program.unhover();
        } else {
            self.program.hover_sample(sample);
        }
    }

    /// The cursor the mouse shows where it is, as a page of the loop's own
    /// or one of the program's asks for it.
    fn mouse_cursor(&self) -> gogo_ui::MouseCursor {
        match self.stack.mouse_cursor() {
            gogo_ui::MouseCursor::Arrow => self.program.mouse_cursor(),
            cursor => cursor,
        }
    }

    /// The mouse left the window: nothing hovers anywhere.
    fn unhover(&mut self) {
        let mut heard: Vec<(PageId, Event)> = Vec::new();
        self.stack.unhover(&mut heard);
        self.program.unhover();
    }

    /// A turn of the wheel by `notches` goes to the topmost page under
    /// the pointer — it steps the steppable control there; never a pan.
    fn wheel(&mut self, at: PointEpx, notches: f32, mods: Mods) -> EventList {
        let Some(i) = self.stack.top_under(at) else { return EventList::new() };
        self.stack.wheel_to(i, at, notches, mods)
    }

    /// Routes a pointer's sample (epx) to the top-most page under it,
    /// with its buttons and keys held; returns the page that took it and
    /// its events, or `None` when no page did (an untaken sample goes on
    /// to the program's pages).
    fn pointer(&mut self, touch: Touch, px_per_epx: PxPerEpx) -> Option<(PageId, EventList)> {
        if touch.phase == Phase::Down && let Some(i) = self.stack.pick(touch.at).or_else(|| self.stack.focused()) {
            log::info!("TURBODOT_INPUT down page {i:?} at ({:.0}, {:.0}) node {:?}", touch.at.x, touch.at.y, self.stack.get(i).hit(touch.at));
        }
        self.stack.pointer(touch, px_per_epx, self.program.assets())
    }

}

/// Whose page a field belongs to: the loop's own pages (the edit bar) or
/// a page of the app's program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Owner {
    OwnPages,
    /// A page of the app's program (the save screen's name box). The
    /// program keeps its pages to itself: the keyboard's text, the
    /// clipboard and a key go through its own functions.
    Program,
}


/// The app's GPU parts, as its hooks build them on the GPU thread.
type PartsOf<A, H> = <<H as Hooks<A>>::GpuStart as GpuStartHooks>::Parts;

/// What is left of a program whose loop has ended and whose state is dropped.
#[must_use]
pub(crate) struct Saved {
    outer: Option<Outer>,
    gfx: Option<Gfx>,
}

impl Saved {
    /// Tells the outer program that this one has saved, and lets go of the GPU.
    /// That takes a tenth of a second, and on a busy PC up to two.
    ///
    /// WARNING: the outer program starts another one meanwhile, on the same files.
    /// So nothing is written from here on: the window's place, the pages and the
    /// state are, and the log and the note of a crash take nothing any more. Only a
    /// thread that the program itself started could still write.
    pub(crate) fn let_go(self) {
        #[cfg(not(target_os = "android"))]
        crate::notes_on_disk::write_no_more();
        if let Some(mut outer) = self.outer {
            outer.tell_saved();
        }
        drop(self.gfx);
    }
}

/// The loop: the window, the GPU, the input, the screen's metrics and the
/// pages, with the app's own work beside its program reached through its
/// hooks `H`.
pub struct Loop<A: App, H: Hooks<A>> {
    hooks: H,
    /// The OS's calls the loop makes itself; an app's own services stay
    /// in its hooks.
    device: Arc<dyn Device>,
    options: StartOptions,
    boot: Instant,
    /// The program this one runs inside (`turbodot::inside`), in place of a
    /// window. `None`: a program of its own.
    outer: Option<Outer>,
    /// The same one once it is gone, or wants this one to end: it still waits for
    /// `Outer::tell_saved`.
    outer_before: Option<Outer>,
    /// The window has shown no GPU frame yet: Windows fills it with the
    /// program's color, or a picture drawn on the CPU.
    is_window_new: bool,
    /// A thread woke the loop with its `Waker` since the last frame.
    is_woken: Arc<AtomicBool>,
    gfx_rx: Option<Receiver<GpuThreadEnd<PartsOf<A, H>>>>,
    /// A GPU start that began before the window was made, until the
    /// window's surface is handed to it (`start_gpu`).
    gpu_before_window: Option<GpuBeforeWindow>,
    cpu: CpuFrames,
    gfx: Option<Gfx>,
    gpu_refused: bool,
    /// Windows: a start on Direct3D 12 alone gave no GPU, so the next
    /// start asks for every backend.
    has_dx12_alone_failed: bool,
    /// Between `suspended` and the next `resumed`: Android has taken the
    /// window away, and nothing may draw to its surface.
    is_suspended: bool,
    /// A suspend came while the GPU thread was still starting, so the
    /// surface that thread was handed belongs to a destroyed window.
    /// Needed because `suspended` can only mark a surface dead on a `Gfx`,
    /// and there is none yet: without this the first frames went to the
    /// dead window, the swap failed, and on GL the blit pipelines thread
    /// then crashed (Redmi Note 13, v55). Read once, at `adopt_gpu_if_ready`.
    is_gpu_surface_stale: bool,
    /// Frames drawn so far.
    frames_drawn: u64,
    /// Pointer samples (touch or mouse) that went on to the pages since
    /// the last drawn frame (`FrameNumbers::touch_samples`).
    touch_samples: u64,
    /// Whether the soft keyboard is up, as last asked or as the OS
    /// reported (`ImeVisibility` keeps it honest after a Back dismiss).
    keyboard_shown: bool,
    /// The OS's SET orientation, read ONCE when the device first answers
    /// (never the live rotation, which Android does not report).
    set_orientation: Option<SetOrientation>,
    /// The window whose turn it is, as the loop keeps it: the window an
    /// input is handed to and a frame is drawn for (`LoopWindow`).
    in_turn: LoopWindow,
    /// The program's windows beside the first (`Nav::show_window`).
    more_windows: Vec<MoreWindow>,
    /// Which of `more_windows` has the turn. `None`: the first window, as
    /// between two events.
    more_in_turn: Option<usize>,
    /// True while a page of another window than the first needs frames.
    is_more_window_moving: bool,
    /// The window that the system moves with the pointer since the window
    /// opened (`WindowOptions::held_at`), until the pointer lets go of it.
    held_window: Option<crate::WindowId>,
    /// The window whose pages were told last that the pointer holds
    /// `held_window` over them (`Page::window_held_here`): they hear when
    /// the pointer leaves, and when the window is let go.
    held_over: Option<crate::WindowId>,
    /// The window of a dragged pane outside the program's windows
    /// (`follow_dragged_pane`), kept hidden while the mouse is back over one.
    #[cfg(target_os = "windows")]
    dragged_pane_window: Option<DraggedPaneWindow>,
    /// The step of the last frame, for the other windows' frames.
    last_dt: f32,
    ui: Ui<A>,
    /// What `rinko ask` wants of the program.
    #[cfg(feature = "live")]
    asks: crate::live::ask::Asks,
    /// Clock for the time of a pointer sample from winit
    /// (`touch_from_winit`).
    touch_clock: Instant,
    /// True when the device logs every touch sample
    /// (`Device::has_touch_log`): the loop takes the samples from the
    /// device at a frame's start and reads no touch from winit.
    takes_touch_from_device: bool,
    /// The samples of one take (`hand_device_touch_samples`): kept so a
    /// frame allocates no list.
    device_touch_samples: Vec<PlatformTouch>,
    /// Counts the samples from a first finger's down to the last one's
    /// lift, for the log.
    touch_run: TouchRun,
    /// Frames presented so far in a `--shot` run.
    shot_frames: u32,
    exit_requested: bool,
    /// Desktop idle: the loop waits for an OS event while nothing on
    /// screen can change (`Awake::may_sleep`).
    idle_wait: bool,
    /// Desktop idle: when state's next piece of idle work is due
    /// (`App::idle_work`). `None`: no piece is left, or the loop does
    /// not wait.
    idle_piece_at: Option<Instant>,
    /// When the last frame winit asked for was drawn, or a frame was asked
    /// for again (`ask_again_for_a_lost_frame`).
    redrawn_at: Instant,
    /// Wakes the event loop from `Loop::run` on: an app's wake from
    /// another thread (`Cx::waker`) ends an idle wait, and so does the
    /// GPU's thread when it is done (`spawn_gpu_thread`).
    wake: Waker,
    /// The four-finger tap, one door of the developer's switch
    /// (`Hooks::debug_switch`).
    four_finger: four_finger::FourFingerTap,
    /// The pages' asks on their way to the device, and its answers on
    /// their way back.
    device_asks: DeviceAsks,
    /// Plays what the pages ask to hear.
    #[cfg(all(feature = "sound", not(target_os = "android")))]
    sound_player: crate::sound_player::SoundPlayer,
    /// Watches the folders the pages asked for.
    #[cfg(all(feature = "file_watch", not(target_os = "android")))]
    file_watcher: crate::file_watcher::FileWatcher,
    /// Finds the program's new versions and puts them in place.
    #[cfg(all(feature = "updates", not(target_os = "android")))]
    updates: crate::updates::LoopUpdates,
    /// From before the window is shown as large as its screen until it is
    /// (Windows): its first picture is drawn at that size.
    opens_maximized: bool,
    /// Until the second frame is drawn: an answer an earlier run left and
    /// a shared photo wait for it (`StartOptions::hears_earlier_runs`), and
    /// the look for a new version.
    ///
    /// Needed so the first layout settles before an answer opens a page,
    /// and so the loop does not park before it hands them.
    is_earlier_run_pending: bool,
    /// What keeps frames coming while nothing moves: the fingers that
    /// are down, a short time after an input.
    awake: Awake,
}

impl<A: App, H: Hooks<A>> Loop<A, H> {
    /// Makes the loop that shows `program`, with `hooks` for the app's
    /// own work beside it; `Loop::run` shows it.
    pub fn new(device: Arc<dyn Device>, options: StartOptions, mut program: Program<A>, hooks: H) -> Loop<A, H> {
        // Pages read the loop's device (`host.device`).
        program.set_device(device.clone());
        program.set_debug_painting(options.debug_painting);
        let ui: Ui<A> = Ui::new(program);
        let takes_touch_from_device: bool = device.has_touch_log();
        {
            // Emoji: the OS's emoji font joins the
            // engine as a fallback face so an emoji SHAPES against it
            // (mapped, not copied — a header read), and the OS paints
            // each one through the device.
            let mut text = ui.program.assets().text.borrow_mut();
            for path in device.emoji_font_files() {
                let loaded: bool = text.add_fallback_font_file(&path);
                log::info!("TURBODOT_BOOT emoji font {}: {}", path.display(), if loaded { "loaded" } else { "NOT loaded" });
            }
            let painter: Arc<dyn Device> = device.clone();
            text.set_host_color_glyph_painter(Some(Box::new(move |cluster: &str, size: Px| painter.render_color_glyph(cluster, size))));
        }
        let mut screen_service = ScreenService::new(device.is_touch_device(), options.ui_scale);
        let hears_earlier_runs: bool = options.hears_earlier_runs;
        if let Some(shot) = &options.shot {
            // A shot's `--epx` is its px per epx and `--safe` its insets
            // (view epx): the desktop density override and the four-edge
            // pretend notch, measured once at the shot's size so the first
            // frame already lays out against them.
            screen_service.set_desktop_density_override(Some(PxPerDp(shot.px_per_epx.0)));
            let edges: Option<EdgesEpx> = (shot.safe != EdgesEpx::default()).then_some(shot.safe);
            let readings = ScreenReadings { size_px: shot.size, density: PxPerDp(shot.px_per_epx.0), set_orientation: SetOrientation::Sensor, insets: None };
            screen_service.set_notch_simulation(None, edges, &readings);
        }
        let wake: Waker = ui.program.waker();
        #[cfg(all(feature = "updates", not(target_os = "android")))]
        let updates = crate::updates::LoopUpdates::new(Arc::new(crate::updates::RunningProgram), options.updates_from.clone(), &device.data_dir(), wake.clone());
        #[cfg(not(any(feature = "updates", target_os = "android")))]
        if options.updates_from.is_some() {
            log::warn!("TURBODOT_UPDATE no new version is looked for: build turbodot with its cargo feature `updates`");
        }
        let mut app = Loop {
            hooks,
            device,
            options,
            boot: Instant::now(),
            outer: None,
            outer_before: None,
            is_window_new: false,
            is_woken: Arc::default(),
            gfx_rx: None,
            gpu_before_window: None,
            cpu: CpuFrames::default(),
            gfx: None,
            gpu_refused: false,
            has_dx12_alone_failed: false,
            is_suspended: false,
            is_gpu_surface_stale: false,
            frames_drawn: 0,
            touch_samples: 0,
            keyboard_shown: false,
            set_orientation: None,
            more_windows: Vec::new(),
            more_in_turn: None,
            is_more_window_moving: false,
            held_window: None,
            held_over: None,
            #[cfg(target_os = "windows")]
            dragged_pane_window: None,
            last_dt: 0.0,
            in_turn: LoopWindow {
                window: None,
                reader: None,
                mouse_buttons: Buttons::NONE,
                mods: Mods::NONE,
                keys_from_elsewhere: KeysFromElsewhere::default(),
                is_cursor_held: false,
                cursor_shown: gogo_ui::MouseCursor::Arrow,
                caret_told: None,
                screen_service,
                last_readings: None,
                insets: None,
                ime_field: None,
                ime_seeded: (String::new(), 0, 0),
                ime_barrier: false,
                ime_barrier_drops: 0,
                cursor: PointPx::ZERO,
                dropped_files: Vec::new(),
                #[cfg(not(target_os = "android"))]
                window_place: None,
            },
            ui,
            #[cfg(feature = "live")]
            asks: crate::live::ask::Asks::of_rinko(),
            touch_clock: Instant::now(),
            takes_touch_from_device,
            device_touch_samples: Vec::with_capacity(64),
            touch_run: TouchRun::default(),
            shot_frames: 0,
            exit_requested: false,
            idle_wait: false,
            idle_piece_at: None,
            redrawn_at: Instant::now(),
            wake,
            four_finger: four_finger::FourFingerTap::default(),
            device_asks: DeviceAsks::default(),
            #[cfg(all(feature = "sound", not(target_os = "android")))]
            sound_player: crate::sound_player::SoundPlayer::default(),
            #[cfg(all(feature = "file_watch", not(target_os = "android")))]
            file_watcher: crate::file_watcher::FileWatcher::default(),
            #[cfg(all(feature = "updates", not(target_os = "android")))]
            updates,
            opens_maximized: false,
            is_earlier_run_pending: hears_earlier_runs,
            awake: Awake::default(),
        };
        app.with_hooks(|h, cx| h.started(cx));
        // Read now, before the device sends the same answer as an event
        // (`DeviceAsks::hand_answers` drops that copy); handed at the
        // second frame. The pages that wait for it came back in `started`.
        if hears_earlier_runs {
            app.device_asks.read_kept_answer(&*app.device);
        }
        app.carry_out_asks();
        app
    }

    /// Test instrument: one frame with no window and no GPU, so its input
    /// and the device's events are taken and nothing is drawn.
    pub fn debug_redraw(&mut self) {
        self.redraw();
    }

    /// Test instrument: how many pointer samples went on to the pages
    /// since the last drawn frame.
    pub fn debug_touch_sample_count(&self) -> u64 {
        self.touch_samples
    }

    /// Shows the program until the loop ends: the window is closed, or
    /// the app asks (`Cx::exit`).
    ///
    /// Needed as the one door to `event_loop`: the loop's wake from
    /// another thread is made from it. A saved page file wakes the loop
    /// (`Program::on_page_file_saved`), and so does an app's
    /// `Cx::waker`.
    pub fn run(self, event_loop: EventLoop<()>) {
        self.run_and_save(event_loop).let_go();
    }

    /// `run`, up to the moment when all of the program is saved.
    pub(crate) fn run_and_save(mut self, event_loop: EventLoop<()>) -> Saved {
        // Before the GPU's start: its thread wakes the loop with it.
        let (is_woken, wakes): (Arc<AtomicBool>, _) = (self.is_woken.clone(), wakes(&event_loop));
        self.wake.wake_with(move |is_frame_due| {
            if is_frame_due {
                is_woken.store(true, Ordering::Relaxed);
            }
            wakes();
        });
        self.look_for_outer_program(&event_loop);
        // First of the work: the driver's slow start runs while the
        // window is made.
        if self.is_inside() {
            self.start_gpu_inside();
        } else {
            self.start_gpu_before_window();
            if self.options.shot.is_none() {
                WindowReader::warm_up();
            }
        }
        let waker: Waker = self.wake.clone();
        self.ui.program.on_page_file_saved(move || waker.wake());
        let waker: Waker = self.wake.clone();
        self.ui.program.on_text_picture_landed(move || waker.wake());
        #[cfg(all(feature = "file_watch", not(target_os = "android")))]
        {
            let waker: Waker = self.wake.clone();
            self.file_watcher.wake_with(move || waker.wake());
        }
        event_loop.run_app(&mut self).expect("event loop");
        // The rest goes first: the program's state may write as it is dropped.
        Saved { outer: self.outer.take().or(self.outer_before.take()), gfx: self.gfx.take() }
    }

    /// Test instrument: whether the PC's loop waits for the OS's next
    /// event, as the last `debug_redraw` decided.
    pub fn debug_is_waiting(&self) -> bool {
        self.idle_wait
    }

    /// Test instrument: whether the PC's waiting loop wakes for a piece
    /// of the state's idle work.
    pub fn debug_is_idle_piece_due(&self) -> bool {
        self.idle_piece_at.is_some()
    }

    /// Test instrument: the time the waiting loop woke for has come, as
    /// winit says it (`StartCause::ResumeTimeReached`).
    ///
    /// Returns true when the loop did a piece of idle work and waits on,
    /// false when it asks for a frame.
    pub fn debug_wait_time_reached(&mut self) -> bool {
        self.wait_time_reached()
    }

    /// Sets the program's clock to the seconds since the loop started
    /// (`Program::set_now_secs`).
    ///
    /// Needed at a frame's start and before each input from winit: the
    /// program's state reads the clock for its timers, and the time of
    /// the last input is taken from it.
    fn stamp_clock(&mut self) {
        self.ui.program.set_now_secs(self.boot.elapsed().as_secs_f64());
    }

    /// Keeps frames coming for `secs` from now, with nothing moving.
    fn keep_frames_for(&mut self, secs: f64) {
        self.awake.keep_frames(self.boot.elapsed().as_secs_f64(), secs);
    }

    /// One piece of idle work, for a loop that waits: Android's in
    /// `park`, a PC's at `idle_piece_at`. A piece of warming while one
    /// is left (`Program::warm_piece`), else one of the state's
    /// (`App::idle_work`).
    ///
    /// Needed as the one place both waits do a piece: the state's work
    /// reads the clock (how long the user has rested), which grows while
    /// the loop waits, so the clock is set first.
    ///
    /// Returns true while more work is left.
    fn do_idle_piece(&mut self) -> bool {
        self.stamp_clock();
        // Pages marked to be warmed ahead first: their pieces are
        // short, and the page a user opens next may be among them.
        if let Some(gfx) = self.gfx.as_mut() && self.ui.program.warm_piece(&mut gfx.core.ui_renderer, &gfx.core.program_gpu) {
            return true;
        }
        self.ui.program.idle_work()
    }

    /// A PC's waiting loop: the time it woke for has come. With a piece
    /// of idle work due, does it and stays waiting, to the next piece's
    /// time or, with none left, to the OS's next event.
    ///
    /// Returns true when it did a piece, false when the time was a
    /// frame's (`DrawRetry`): the caller asks for the redraw.
    fn wait_time_reached(&mut self) -> bool {
        if !self.idle_wait || self.idle_piece_at.is_none() || self.draw_retry_at().is_some() {
            return false;
        }
        self.idle_piece_at = self.do_idle_piece().then(|| Instant::now() + IDLE_PIECE_GAP);
        true
    }

    /// When the waiting loop wakes with no OS event: a frame that could
    /// not draw is tried again, or a piece of idle work is due.
    fn wake_at(&self) -> Option<Instant> {
        self.draw_retry_at().or(self.idle_piece_at)
    }

    /// Android: sleeps on the loop's thread until the user acts. First
    /// the program's state does its idle work (`App::idle_work`), one
    /// piece between waits of `IDLE_PIECE_GAP`, until none is left or
    /// the user acts.
    ///
    /// Needed because a still screen drawn 60 or 120 times a second
    /// drains the battery and warms the phone; called at a frame's end
    /// once nothing on screen can change (`Awake::may_sleep`).
    ///
    /// While the program's pages follow their files the sleep is in
    /// half-second pieces, each ended by a save: a touch alone ends the
    /// device's wait.
    fn park(&mut self) {
        if !self.device.can_wait_for_user_activity() {
            return;
        }
        let mut has_user_acted: bool = false;
        while !has_user_acted {
            if !self.do_idle_piece() {
                break;
            }
            has_user_acted = self.device.wait_for_user_activity_or_timeout(IDLE_PIECE_GAP.as_millis() as i32);
        }
        if !has_user_acted {
            let parked_at: Instant = Instant::now();
            if self.ui.program.follows_page_files() {
                while !has_user_acted && !self.ui.program.has_saved_page_file() {
                    has_user_acted = self.device.wait_for_user_activity_or_timeout(500);
                }
            } else {
                self.device.wait_for_user_activity();
            }
            let parked_ms: u128 = parked_at.elapsed().as_millis();
            if parked_ms > 1000 {
                log::info!("TURBODOT_IDLE woke after {parked_ms} ms");
            }
        }
        // What woke the loop is still queued (it came while the loop
        // slept, and the next frame takes it): frames keep coming a
        // moment, or the loop would sleep again before that frame and
        // the touch would wait for another one.
        self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
    }

    /// The file the program's pages are kept in while the app is away.
    fn saved_pages_path(&self) -> std::path::PathBuf {
        self.device.data_dir().join(SAVED_PAGES_FILE)
    }

    /// Writes the pages the user has open (`Program::save_pages`) to
    /// their file, for a start after the OS ended the app in the
    /// background (`restore_pages`). Called when the app is sent away and
    /// when a PC's window closes.
    ///
    /// Needed because a phone's OS may end an app it does not show (the
    /// gallery, the camera, another app in front) and expects the user to
    /// come back to the screen they left.
    ///
    /// Not in a run that hears no earlier run
    /// (`StartOptions::hears_earlier_runs`): a check's run leaves nothing
    /// for the user's own run to come back to.
    fn save_pages(&mut self) {
        if !self.options.hears_earlier_runs {
            return;
        }
        let start: Instant = Instant::now();
        let pages: SavedPages = self.ui.program.save_pages();
        let json_ms: f64 = start.elapsed().as_secs_f64() * 1000.0;
        let written: std::io::Result<()> = pages.write(&self.saved_pages_path());
        let total_ms: f64 = start.elapsed().as_secs_f64() * 1000.0;
        match written {
            Ok(()) => log::info!("TURBODOT_PAGES saved ({} bytes) in {total_ms:.2} ms: JSON {json_ms:.3} ms, file {:.3} ms", pages.as_json().len(), total_ms - json_ms),
            Err(error) => log::warn!("TURBODOT_PAGES not saved: {error}"),
        }
    }

    /// Notes where the window is, when it is remembered
    /// (`KeptWindowPlace::note`).
    fn note_window_place(&mut self) {
        #[cfg(not(target_os = "android"))]
        if let (Some(place), Some(window)) = (&mut self.in_turn.window_place, &self.in_turn.window) {
            place.note(window);
        }
    }

    /// Writes where the window is, when it is remembered.
    fn keep_window_place(&mut self) {
        #[cfg(not(target_os = "android"))]
        if let (Some(place), Some(window)) = (&mut self.in_turn.window_place, &self.in_turn.window) {
            place.write(window);
        }
    }

    /// Brings back the pages the user had open when the OS ended the app
    /// in the background (`Program::restore_pages`), from the file the
    /// last `save_pages` wrote. A start that is not one after such an end
    /// deletes that file: a start from the launcher opens on the first
    /// page.
    ///
    /// Runs once the program's state heard of the GPU (`App::gpu_ready`),
    /// before the first frame: the state holds what the pages are made
    /// from, and the first frame shows them.
    fn restore_pages(&mut self) {
        if !self.options.hears_earlier_runs {
            return;
        }
        let path: std::path::PathBuf = self.saved_pages_path();
        if !self.device.was_recreated() {
            let _ = std::fs::remove_file(&path);
            return;
        }
        let Ok(pages) = SavedPages::read(&path) else {
            log::info!("TURBODOT_PAGES no saved pages to bring back");
            return;
        };
        let start: Instant = Instant::now();
        let count: usize = self.ui.program.restore_pages(&pages);
        log::info!("TURBODOT_PAGES {count} pages came back in {:.2} ms", start.elapsed().as_secs_f64() * 1000.0);
    }

    /// Lends the hooks the program, the GPU once it is adopted, and the
    /// loop's own services, for one call.
    fn with_hooks<R>(&mut self, f: impl FnOnce(&mut H, &mut Cx<'_, A>) -> R) -> R {
        let Loop { hooks, gfx, ui, in_turn, wake, boot, exit_requested, .. } = self;
        let LoopWindow { screen_service, last_readings, insets, window, .. } = in_turn;
        let gpu: Option<CxGpu<'_>> = gfx.as_mut().map(|g| CxGpu { gpu: &g.core.program_gpu, renderer: &mut g.core.ui_renderer, backend: g.core.backend, size_px: WholeSizePx::new(g.core.config.width, g.core.config.height) });
        let mut cx = Cx::new(ui, gpu, CxParts { screen: screen_service, readings: last_readings.as_ref(), insets: *insets, window: window.as_ref(), wake, started: *boot, exit_requested });
        f(hooks, &mut cx)
    }

    /// The field holding the caret, whoever's page it is on (the IME's
    /// seat): the loop's own pages first, then the program's, the order
    /// they are drawn in from the top.
    fn caret_holder_any(&self) -> Option<(Owner, PageId, gogo_ui::NodeId)> {
        if let Some((p, n)) = self.ui.stack.caret_holder() {
            return Some((Owner::OwnPages, p, n));
        }
        if let Some((p, n)) = self.ui.program.caret_holder() {
            return Some((Owner::Program, p, n));
        }
        None
    }

    /// The color a PC's window shows where no frame covers it: all of it
    /// until its first frame, and the strip a resize uncovers until the
    /// next frame. First page's own `background=` when it is opaque,
    /// else the color behind the pages (`StartOptions::background`).
    ///
    /// Needed so the window is the program's color from its first
    /// moment on screen and through a resize, with no line in the app
    /// for it.
    ///
    /// The first page's color also after the program went to another
    /// page.
    fn color_with_no_frame(&self) -> [u8; 3] {
        if let Some(color) = self.ui.program.first_page_background() {
            return [color.0[0], color.0[1], color.0[2]];
        }
        rgb_of(self.options.background)
    }

    /// The loop's own stack. `None` for the program: it has no stack to
    /// hand out, a caller goes through its functions.
    fn stack_of(&mut self, owner: Owner) -> Option<&mut PageStack> {
        match owner {
            Owner::OwnPages => Some(&mut self.ui.stack),
            Owner::Program => None,
        }
    }

    /// The text of the field holding the caret on page `i` of `owner`,
    /// with its selection (character counts): what the on-screen
    /// keyboard is seeded with.
    fn ime_seed_of(&mut self, owner: Owner, i: PageId) -> Option<(String, usize, usize)> {
        match self.stack_of(owner) {
            Some(stack) => {
                let p = stack.get(i);
                p.input.ime_seed(&p.page, &p.runtime)
            }
            None => self.ui.program.ime_text(),
        }
    }

    /// Whose page holds keyboard focus, if any: the loop's own first, then
    /// the program's (the order they are drawn in from the top).
    fn focused_owner(&self) -> Option<Owner> {
        if self.ui.stack.focused().is_some() {
            return Some(Owner::OwnPages);
        }
        if self.ui.program.has_focus() {
            return Some(Owner::Program);
        }
        None
    }

    /// Page events of the loop's own pages to their answerer. The program
    /// hands its own pages their events, so for it the hooks only hear
    /// that an input came (`Hooks::after_program_input`).
    fn dispatch_owned(&mut self, owner: Owner, events: &EventList) {
        match owner {
            Owner::OwnPages => self.dispatch(events),
            Owner::Program => self.after_program_input(),
        }
    }

    /// The GPU start, off the main thread: adapter, device, the app's GPU
    /// parts. `start_surface` holds the window's surface and size, both
    /// read on the main thread; one that is still coming is waited for
    /// once the device is made.
    ///
    /// Never touches the window: the surface (made on the main thread, None
    /// on the switch to GL) is only asked for its formats here, and the main
    /// thread configures it at adopt (`Gfx::attach_surface`). Needed
    /// because the user may leave the app during this start, and Android
    /// frees the window then; a configure here crashed inside libEGL on the
    /// OnePlus A0001, and a GL surface made here failed for good. The one
    /// exception is an app's GPU bench (`GpuStartCx::configured_surface`),
    /// which presents from here.
    ///
    /// Returns the core, `UseGl` when this phone's Vulkan driver cannot be
    /// trusted with pixels, or `Refused` when a step failed.
    fn create_gfx_core<G: GpuStartHooks>(instance: wgpu::Instance, start_surface: StartSurface, opts: &GpuBoot, boot: Instant, hooks: &mut G) -> GpuStart<G::Parts> {
        let (mut surface, mut size, coming): (Option<wgpu::Surface<'static>>, PhysicalSize<u32>, Option<Receiver<SurfaceAndSize>>) = match start_surface {
            StartSurface::Made(surface, size) => (surface, size, None),
            StartSurface::Coming(coming) => (None, PhysicalSize::new(1, 1), Some(coming)),
        };
        let request = |compatible_surface: Option<&wgpu::Surface<'static>>| pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface, ..Default::default() }));
        // A surface whose window Android already freed can match no adapter;
        // the phone's one GPU is then asked for without it.
        let adapter = match request(surface.as_ref()).or_else(|e| if surface.is_some() { log::warn!("TURBODOT_BOOT adapter for the window: {e}; asking without it"); request(None) } else { Err(e) }) {
            Ok(a) => a,
            Err(e) => {
                log::warn!("TURBODOT_BOOT gpu refused: adapter: {e}");
                return GpuStart::Refused;
            }
        };
        let adapter_line = gpu_start::adapter_line(&adapter);
        log::info!("TURBODOT_GPU {adapter_line} (adapter at {} ms)", boot.elapsed().as_millis());
        // Once per start: what this GPU class lacks, by name.
        log::info!("TURBODOT_GPU caps: {}", gpu_start::capability_line(&adapter));
        let info: wgpu::AdapterInfo = adapter.get_info();
        let gpu: GpuDriver = GpuDriver::from_adapter(&adapter, &info);
        // Direct3D 12 asked for alone: a PC whose GPU has no Direct3D 12
        // driver offers only Windows' software adapter there, and may
        // still have its GPU on Vulkan or OpenGL. With every backend
        // asked, wgpu ranks a GPU before a software adapter, so that PC
        // starts again that way.
        if opts.is_dx12_alone && info.backend == wgpu::Backend::Dx12 && (info.device_type == wgpu::DeviceType::Cpu || opts.dx12_refuse_test) {
            let why: &str = if opts.dx12_refuse_test { "refused by --dx12-refuse-test" } else { "it offers only a software adapter" };
            log::warn!("TURBODOT_BOOT gpu backend: Direct3D 12 alone not used ({why}) — starting again with every backend");
            return GpuStart::UseEveryBackend;
        }
        // A known-bad Vulkan driver starts on GL here, before the Vulkan
        // device and swapchain exist. Needed because such a driver reports
        // no error: it draws noise on screen only (the Nokia 3.1 Plus) or
        // crashes on the first submit that draws (the Nokia C32).
        // `--known-bad-driver-test` counts any
        // Vulkan driver as known bad, so this switch can be tried on a
        // phone whose driver is fine.
        //
        // WARNING: Vulkan only, the test switch too: the start on GL comes
        // back here, and GL sent to GL is a GPU refused.
        let known_bad: Option<&str> = match gpu_start::known_bad_driver(&gpu) {
            Some(bad) => Some(bad.why()),
            None if opts.known_bad_driver_test && gpu.backend == wgpu::Backend::Vulkan => Some("--known-bad-driver-test"),
            None => None,
        };
        if let Some(why) = known_bad {
            log::warn!("TURBODOT_BOOT gpu backend: GL — this Vulkan driver is known bad ({why}), Vulkan not started");
            return GpuStart::UseGl;
        }
        // An adapter the app cannot run on refuses HERE, named.
        if let Err(why) = hooks.check_adapter(&adapter) {
            log::error!("TURBODOT_BOOT gpu refused: {why}");
            return GpuStart::Refused;
        }
        let descriptor: wgpu::DeviceDescriptor<'static> = gpu_start::device_descriptor(&adapter, opts.gpu_features);
        let (device, queue) = match pollster::block_on(adapter.request_device(&descriptor)) {
            Ok(d) => d,
            Err(e) => {
                log::warn!("TURBODOT_BOOT gpu refused: device: {e}");
                return GpuStart::Refused;
            }
        };
        log::info!("TURBODOT_BOOT gpu device at {} ms", boot.elapsed().as_millis());
        // Errors (a swapchain the window refuses, for one) must reach the
        // log, not panic the process.
        device.on_uncaptured_error(Arc::new(|e: wgpu::Error| log::warn!("TURBODOT_GPU error: {e:?}")));
        // A driver reset is named, not recovered (user 2026-09-30: log it
        // and see how often Play shows it first): the line, and the flag the
        // panic hook puts into the crash's abort message.
        device.set_device_lost_callback(|reason: wgpu::DeviceLostReason, message: String| {
            log::error!("TURBODOT_GPU device lost ({reason:?}): {message}");
            if reason == wgpu::DeviceLostReason::Unknown {
                panic::note_gpu_device_lost();
            }
        });
        hooks.device_made(&device, &adapter_line);

        // A start that began before the window: the main thread made the
        // window's surface while the adapter and the device were made here.
        if let Some(coming) = coming {
            match coming.recv() {
                Ok((made, window_size)) => {
                    surface = Some(made);
                    size = window_size;
                }
                Err(_) => {
                    log::warn!("TURBODOT_BOOT gpu refused: the window gave no surface");
                    return GpuStart::Refused;
                }
            }
        }

        // The surface's own answer when there is one to ask: none on the
        // switch to GL, and a surface whose window is gone may list nothing.
        let caps: Option<wgpu::SurfaceCapabilities> = surface.as_ref().map(|s| s.get_capabilities(&adapter)).filter(|c| !c.formats.is_empty());
        // A non-sRGB surface view: the UI renderer writes sRGB-encoded color
        // and the surface must store it as is, not encode it twice.
        let format: wgpu::TextureFormat = caps.as_ref().map_or(format_with_no_surface(info.backend), |c| c.formats.iter().copied().find(|f| !f.has_srgb_suffix()).unwrap_or(c.formats[0]));
        let alpha_mode: wgpu::CompositeAlphaMode = caps.as_ref().and_then(|c| c.alpha_modes.first().copied()).unwrap_or(wgpu::CompositeAlphaMode::Auto);
        // A `--shot` run copies the presented frame out (COPY_SRC).
        let usage = if opts.shot { wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC } else { wgpu::TextureUsages::RENDER_ATTACHMENT };
        let config = wgpu::SurfaceConfiguration {
            usage,
            format,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
            color_space: Default::default(),
        };
        log::info!("TURBODOT_SURFACE format {format:?} chosen {} a surface, at {} ms", if caps.is_some() { "from" } else { "without" }, boot.elapsed().as_millis());

        let mut ui_renderer = UiRenderer::new(&device, format, opts.depth_format);
        hooks.renderer_made(&mut ui_renderer);
        let parts: G::Parts = hooks.build_parts(&GpuStartCx { device: &device, queue: &queue, driver: &gpu, started: boot, surface: surface.as_ref(), config: &config });
        let program_gpu: crate::Gpu = crate::Gpu { instance: instance.clone(), adapter: adapter.clone(), device: device.clone(), queue: queue.clone() };
        GpuStart::Ready(Box::new(GfxCore { instance, adapter, device, queue, surface, config, ui_renderer, program_gpu, backend: gpu.backend }), parts)
    }

    /// The second attempt after [`GpuStart::UseGl`]: a GL instance and
    /// device with no surface; the main thread makes the GL surface at
    /// adopt, when the window is there (`Gfx::attach_surface`).
    ///
    /// Needed because the Vulkan surface must be gone before EGL takes the
    /// window — it is dropped by the caller with the failed attempt — and
    /// because this thread never touches the window: a GL surface made
    /// here after the user left the app refused the GPU for the whole
    /// session.
    ///
    /// Returns None when GL is refused too (the window then keeps its
    /// theme background, as with any refused GPU).
    fn start_on_gl<G: GpuStartHooks>(size: PhysicalSize<u32>, opts: &GpuBoot, boot: Instant, hooks: &mut G) -> Option<(GfxCore, G::Parts)> {
        let instance = gpu_start::instance(Some(wgpu::Backends::GL), opts.gl_debug_calls);
        match Self::create_gfx_core(instance, StartSurface::Made(None, size), opts, boot, hooks) {
            GpuStart::Ready(core, parts) => Some((*core, parts)),
            // GL is never sent back for another backend: no check applies to it.
            GpuStart::UseGl | GpuStart::Refused | GpuStart::UseEveryBackend => None,
        }
    }

    /// Starts the GPU's thread before the window is made, when the start
    /// asks for Direct3D 12 alone (`starts_on_dx12_alone`). Every other
    /// start waits for its window (`start_gpu`).
    ///
    /// Needed because the driver takes about 300 ms to make its adapter
    /// and its device, and on Direct3D 12 neither needs the window: the
    /// window is made and shown meanwhile.
    ///
    /// The thread makes the instance and sends it to the main thread at
    /// once; the main thread makes the window's surface with it and
    /// sends that back (`start_gpu`).
    fn start_gpu_before_window(&mut self) {
        let backends: Option<wgpu::Backends> = self.options.start_backends();
        if !starts_on_dx12_alone(cfg!(target_os = "windows"), backends, wgpu::Backends::from_env(), self.options.shot.is_some(), self.has_dx12_alone_failed) {
            return;
        }
        let (instance_tx, instance_rx) = mpsc::channel();
        let (surface_tx, surface_rx) = mpsc::channel();
        self.gpu_before_window = Some(GpuBeforeWindow { instance: instance_rx, surface: surface_tx });
        let gl_debug_calls: gpu_start::GlDebugCalls = self.options.gl_debug_calls;
        let boot: Instant = self.boot;
        self.spawn_gpu_thread(true, move || {
            let instance: wgpu::Instance = gpu_start::instance(Some(wgpu::Backends::DX12), gl_debug_calls);
            log::info!("TURBODOT_BOOT gpu instance at {} ms", boot.elapsed().as_millis());
            let _ = instance_tx.send(instance.clone());
            (instance, StartSurface::Coming(surface_rx))
        });
    }

    /// Makes the window's surface with the instance of a GPU thread that
    /// started before the window, and sends it to that thread. A window
    /// that refuses its surface leaves the GPU refused.
    ///
    /// Needed because a surface is made by the instance its device comes
    /// from, and on Windows only the main thread reaches the window.
    ///
    /// Returns false when that thread ended before it made an instance:
    /// the GPU then starts as it does with the window made first.
    fn hand_surface_to_gpu_thread(&mut self, before: GpuBeforeWindow, window: &Arc<Window>) -> bool {
        // Waits for the instance, which the thread makes in its first
        // 20 ms: a window takes longer.
        let Ok(instance) = before.instance.recv() else {
            log::warn!("TURBODOT_BOOT the GPU's thread ended with no instance — starting the GPU again");
            self.gfx_rx = None;
            return false;
        };
        // wgpu-hal panics (not Err) when a window is refused, as in
        // `start_gpu`. The surface's sender is dropped with `before`:
        // the thread then ends refused.
        match catch_panic(|| instance.create_surface(window.clone())) {
            Ok(Ok(surface)) => {
                log::info!("TURBODOT_BOOT gpu surface at {} ms", self.boot.elapsed().as_millis());
                let _ = before.surface.send((surface, window.inner_size()));
            }
            Ok(Err(e)) => {
                log::warn!("TURBODOT_BOOT gpu refused: surface: {e}");
                self.gpu_refused = true;
                self.gfx_rx = None;
            }
            Err(_) => {
                log::warn!("TURBODOT_BOOT gpu refused: surface creation panicked (window in use by the CPU API?)");
                self.gpu_refused = true;
                self.gfx_rx = None;
            }
        }
        true
    }

    /// Instance and surface on the main thread (the window handle is only
    /// reachable there on Windows), the slow rest on a thread. A start
    /// that began before the window (`start_gpu_before_window`) gets the
    /// window's surface here and nothing else.
    ///
    /// On Windows with no backend named, the instance is Direct3D 12
    /// alone; when that gives no GPU, `adopt_gpu_if_ready` calls this
    /// once more and the instance holds every backend.
    fn start_gpu(&mut self, window: Arc<Window>) {
        if let Some(before) = self.gpu_before_window.take() && self.hand_surface_to_gpu_thread(before, &window) {
            return;
        }
        let backends: Option<wgpu::Backends> = self.options.start_backends();
        let is_dx12_alone: bool = starts_on_dx12_alone(cfg!(target_os = "windows"), backends, wgpu::Backends::from_env(), self.options.shot.is_some(), self.has_dx12_alone_failed);
        let mut instance = gpu_start::instance(if is_dx12_alone { Some(wgpu::Backends::DX12) } else { backends }, self.options.gl_debug_calls);
        // Old Android without Vulkan (GLES-only GPUs, ~API 23): the
        // Vulkan-only default finds no adapter and the app would show
        // nothing. The probe is a cheap enumerate on the already-built
        // instance, so modern phones keep the Vulkan-only fast boot (no
        // EGL init) and only a Vulkan-less device pays for the GL retry.
        if cfg!(target_os = "android") && backends == Some(wgpu::Backends::VULKAN) && pollster::block_on(instance.enumerate_adapters(wgpu::Backends::VULKAN)).is_empty() {
            log::warn!("TURBODOT_BOOT no Vulkan adapter — falling back to GL");
            instance = gpu_start::instance(Some(wgpu::Backends::GL), self.options.gl_debug_calls);
        }
        log::info!("TURBODOT_BOOT gpu instance at {} ms", self.boot.elapsed().as_millis());
        // wgpu-hal panics (not Err) when Android refuses the window; a
        // refusal must be logged, not end the activity.
        let created = catch_panic(|| instance.create_surface(window.clone()));
        let surface = match created {
            Ok(Ok(s)) => s,
            Ok(Err(e)) => {
                log::warn!("TURBODOT_BOOT gpu refused: surface: {e}");
                self.gpu_refused = true;
                return;
            }
            Err(_) => {
                log::warn!("TURBODOT_BOOT gpu refused: surface creation panicked (window in use by the CPU API?)");
                self.gpu_refused = true;
                return;
            }
        };
        log::info!("TURBODOT_BOOT gpu surface at {} ms", self.boot.elapsed().as_millis());
        // Read here: the thread never touches the window (`create_gfx_core`).
        let size: PhysicalSize<u32> = window.inner_size();
        self.spawn_gpu_thread(is_dx12_alone, move || (instance, StartSurface::Made(Some(surface), size)));
    }

    /// Starts the GPU's thread. `instance_and_surface` runs first on it;
    /// the adapter, the device and the app's GPU parts are made there
    /// after it, and what they ended as comes back through `gfx_rx`
    /// (`adopt_gpu_if_ready`).
    ///
    /// Needed as the one place both starts go through: a start before
    /// the window makes its instance on the thread, a start after it
    /// brings an instance and a surface made on the main thread.
    fn spawn_gpu_thread(&mut self, is_dx12_alone: bool, instance_and_surface: impl FnOnce() -> (wgpu::Instance, StartSurface) + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.gfx_rx = Some(rx);
        let mut gpu_hooks: H::GpuStart = self.hooks.gpu_start();
        let opts = GpuBoot {
            shot: self.options.shot.is_some(),
            known_bad_driver_test: self.options.tests.known_bad_driver,
            gl_debug_calls: self.options.gl_debug_calls,
            gpu_features: self.options.gpu_features,
            is_dx12_alone,
            dx12_refuse_test: self.options.tests.dx12_refused,
            depth_format: self.ui.program.depth_format(),
        };
        let boot = self.boot;
        let wake: Option<Waker> = self.is_woken_by_gpu_thread().then(|| self.wake.clone());
        std::thread::Builder::new()
            .name("turbodot-gpu".into())
            .spawn(move || {
                gpu_hooks.thread_started();
                let (instance, start_surface): (wgpu::Instance, StartSurface) = instance_and_surface();
                // For the switch to GL, which makes no surface here. A
                // start before the window is Direct3D 12's, never sent
                // to GL.
                let size: PhysicalSize<u32> = match &start_surface {
                    StartSurface::Made(_, size) => *size,
                    StartSurface::Coming(_) => PhysicalSize::new(1, 1),
                };
                let end: GpuThreadEnd<PartsOf<A, H>> = match Self::create_gfx_core(instance, start_surface, &opts, boot, &mut gpu_hooks) {
                    GpuStart::Ready(core, parts) => GpuThreadEnd::Core(Some((*core, parts))),
                    // Direct3D 12 alone gave no GPU: every backend is
                    // tried before the window is left without one. The
                    // attempt above is dropped HERE, with its surface.
                    GpuStart::UseEveryBackend => GpuThreadEnd::StartAgainWithEveryBackend,
                    GpuStart::Refused if opts.is_dx12_alone => {
                        log::warn!("TURBODOT_BOOT gpu backend: Direct3D 12 alone did not start — starting again with every backend");
                        GpuThreadEnd::StartAgainWithEveryBackend
                    }
                    GpuStart::Refused => GpuThreadEnd::Core(None),
                    // The Vulkan attempt above is dropped HERE, with its
                    // surface, before EGL takes the window.
                    GpuStart::UseGl => GpuThreadEnd::Core(Self::start_on_gl(size, &opts, boot, &mut gpu_hooks)),
                };
                let _ = tx.send(end);
                // After the send: the loop's next frame finds the GPU.
                if let Some(wake) = wake {
                    wake.wake();
                }
            })
            .expect("gpu thread");
    }

    /// Whether the GPU's thread wakes this loop when it is done
    /// (`gpu_thread_wakes_loop`).
    fn is_woken_by_gpu_thread(&self) -> bool {
        gpu_thread_wakes_loop(self.wake.has_a_loop(), self.options.shot.is_some())
    }

    /// Adopts the GPU when its thread is done.
    fn adopt_gpu_if_ready(&mut self) {
        let Some(rx) = &self.gfx_rx else { return };
        let Ok(end) = rx.try_recv() else { return };
        self.gfx_rx = None;
        let started: Option<(GfxCore, PartsOf<A, H>)> = match end {
            GpuThreadEnd::Core(started) => started,
            GpuThreadEnd::StartAgainWithEveryBackend => {
                self.has_dx12_alone_failed = true;
                if self.is_inside() {
                    self.start_gpu_inside();
                } else if let Some(window) = self.in_turn.window.clone() {
                    self.start_gpu(window);
                }
                return;
            }
        };
        let Some((core, parts)) = started else {
            self.gpu_refused = true;
            return;
        };
        log::info!("TURBODOT_BOOT gpu adopted at {} ms", self.boot.elapsed().as_millis());
        let mut core = core;
        // The window changed while the GPU started: the surface it came
        // with names a window Android freed (never configure it).
        if std::mem::take(&mut self.is_gpu_surface_stale) {
            log::info!("TURBODOT_SURFACE the window changed while the GPU started: its surface dropped");
            core.surface = None;
        }
        // The size the thread was given may be old: a `Resized` with no
        // `gfx` yet went nowhere. Away: the next `resumed` brings its own.
        if !self.is_suspended && let Some(window) = self.in_turn.window.as_ref() {
            let size: PhysicalSize<u32> = window.inner_size();
            core.config.width = size.width.max(1);
            core.config.height = size.height.max(1);
        }
        if let Some(size) = self.size_inside() {
            core.config.width = size.w;
            core.config.height = size.h;
        }
        let mut gfx = Gfx::new(core);
        // First, before the boot below: GL's configure waits for the GPU,
        // and the boot queues uploads it would wait for too. Away: the next
        // `resumed` attaches it (`gfx` exists by then).
        if !self.is_suspended && let Some(window) = self.in_turn.window.clone() {
            gfx.attach_surface(window);
        }
        let core: &mut GfxCore = &mut gfx.core;
        let start = Instant::now();
        // The real screen before anything reads it: the warm below and the
        // hooks' `gpu_ready` (a canvas set up at a default scale of 1
        // showed its picture about 3x zoomed on the S24 until a gesture
        // posed it again).
        self.recalc_screen(WholeSizePx::new(core.config.width, core.config.height));
        // The program has it from here: the hooks' `gpu_ready` and the
        // state's read it there (`Program::screen`, `DeviceRef::screen`).
        let screen_now: Screen = *self.in_turn.screen_service.screen();
        self.ui.program.set_screen(&screen_now, screen_now.safe_with_ime_lift(self.in_turn.insets));
        // Warm the boot page's images: lay the pages out at the real size
        // once and decode what their draw lists name (not `loading=lazy`),
        // so the first frame decodes nothing.
        {
            let screen: WholeSizePx = WholeSizePx::new(core.config.width, core.config.height);
            let px_per_epx = self.px_per_epx();
            self.ui.relayout_all(screen, px_per_epx);
            let warmed = self.ui.load_pictures_for_draws(&core.program_gpu, &mut core.ui_renderer, false);
            log::info!("TURBODOT_BOOT {warmed} images warmed for the first frame");
        }
        // A shot pictures the rest pose: no entrance anims.
        if self.options.shot.is_none() {
            for (_, p) in self.ui.stack.iter_mut() {
                p.runtime.play_entrances(&p.page);
            }
        }
        log::info!("TURBODOT_BOOT ui ready (images warmed) in {} ms, at {} ms", start.elapsed().as_millis(), self.boot.elapsed().as_millis());
        self.gfx = Some(gfx);
        self.with_hooks(move |h, cx| h.gpu_ready(cx, parts));
        // The program's state next: it has what the hooks handed it.
        // Then the pages the user left, which are made from that state.
        self.stamp_clock();
        if let Some(gfx) = self.gfx.as_ref() {
            self.ui.program.gpu_ready(&gfx.core.program_gpu);
        }
        self.restore_pages();
        self.carry_out_asks();
    }

    /// Device px per view epx, as the screen was last measured (a shot's
    /// `--epx` reaches it through the desktop density override).
    fn px_per_epx(&self) -> PxPerEpx {
        self.in_turn.screen_service.screen().px_per_epx
    }

    /// Offers a key to the menus of the program's pages
    /// (`Program::menu_key`): an open one takes every key, whatever has the
    /// keyboard.
    ///
    /// Returns whether one took it.
    fn menu_key(&mut self, k: gogo_ui::Key, mods: Mods) -> bool {
        self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
        // Key is user's input whoever takes it, hooks included.
        self.ui.program.note_input();
        let is_taken: bool = self.ui.stack.focused().is_none() && self.ui.program.menu_key(k, mods);
        if is_taken {
            self.after_program_input();
        }
        is_taken
    }

    /// One keyboard event: the stack holding focus takes it (the loop's
    /// own first; typing streams `edit`, Enter or blur commit `change`);
    /// with focus nowhere the hooks get it (`Hooks::key`), and a Tab
    /// nobody took enters the topmost reachable box, of the loop's own
    /// pages first and then of the program's.
    fn key(&mut self, k: gogo_ui::Key, mods: Mods) {
        if self.menu_key(k, mods) {
            return;
        }
        // A control of a program page has the keyboard (a tap gave it).
        if self.ui.stack.focused().is_none() && self.ui.program.has_focus() {
            self.ui.program.key(k, mods);
            self.after_program_input();
            return;
        }
        match self.focused_owner() {
            Some(Owner::OwnPages) => {
                if let Some((_, events)) = self.ui.key(k, mods) {
                    self.dispatch(&events);
                }
            }
            Some(Owner::Program) => {
                self.ui.program.key(k, mods);
                self.after_program_input();
            }
            None => {
                if self.ui.program.shortcut(k, mods) {
                    self.after_program_input();
                    return;
                }
                let taken: bool = self.with_hooks(|h, cx| h.key(cx, k, mods));
                if taken || !matches!(k, gogo_ui::Key::Tab | gogo_ui::Key::TabBack) {
                    return;
                }
                if let Some((_, events)) = self.ui.key(k, mods) {
                    self.dispatch(&events);
                } else {
                    self.ui.program.key(k, mods);
                    self.after_program_input();
                }
            }
        }
    }

    /// Tells the hooks that the program just got input: a touch, a key,
    /// back, a wheel turn, the clipboard or the keyboard's text. What a
    /// page asked of the app with it is answered there.
    fn after_program_input(&mut self) {
        self.with_hooks(|h, cx| h.after_program_input(cx));
        self.carry_out_asks();
    }

    /// Carries out what the program's pages asked of the device
    /// (`turbodot::PlatformAsk`) and asked to hear (`turbodot::SoundAsk`)
    /// since the last call, and the folders they asked to hear of
    /// (`turbodot::FilesAsk`). A loop with no sound player (a build
    /// without the cargo feature `sound`, Android) takes the sound asks
    /// and plays nothing; one with no file watcher (`file_watch`) takes
    /// those asks and watches nothing. The same with the program's versions
    /// (`turbodot::UpdatesAsk`, `updates`).
    fn carry_out_asks(&mut self) {
        while let Some(ask) = self.ui.program.take_sound_ask() {
            #[cfg(all(feature = "sound", not(target_os = "android")))]
            self.sound_player.carry_out(ask);
            #[cfg(not(all(feature = "sound", not(target_os = "android"))))]
            log::info!("TURBODOT_SOUND {ask:?}: this build plays no sound");
        }
        while let Some(ask) = self.ui.program.take_files_ask() {
            #[cfg(all(feature = "file_watch", not(target_os = "android")))]
            self.file_watcher.carry_out(ask);
            #[cfg(not(all(feature = "file_watch", not(target_os = "android"))))]
            log::info!("TURBODOT_FILES {ask:?}: this build watches no folder");
        }
        while let Some(ask) = self.ui.program.take_updates_ask() {
            #[cfg(all(feature = "updates", not(target_os = "android")))]
            match self.updates.carry_out(ask) {
                Ok(true) => self.carry_out_window_ask(WindowAsk::Close),
                Ok(false) => {}
                Err(why) => {
                    log::warn!("TURBODOT_UPDATE the other version is not in place: {why}");
                    self.ui.program.set_update_problem(why);
                    self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
                }
            }
            #[cfg(not(all(feature = "updates", not(target_os = "android"))))]
            log::info!("TURBODOT_UPDATE {ask:?}: this build updates nothing");
        }
        let dialog: DialogHost<'_> = DialogHost { window: self.in_turn.window.as_deref(), wake: self.wake.has_a_loop().then_some(&self.wake) };
        self.device_asks.carry_out(&*self.device, &mut self.ui.program, &dialog);
        while let Some((ask, window)) = self.device_asks.take_window_ask() {
            if window == crate::WindowId::FIRST {
                self.carry_out_window_ask(ask);
            } else {
                self.carry_out_more_window_ask(ask, window);
            }
        }
    }

    /// Does to the window what a page asked (`host.platform`).
    fn carry_out_window_ask(&mut self, ask: WindowAsk) {
        match ask {
            WindowAsk::Announce(words) => {
                if self.in_turn.reader.as_mut().is_some_and(|reader| reader.announce(words)) {
                    self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
                }
            }
            WindowAsk::Clipboard(act) => self.clipboard(act),
            WindowAsk::Close if !self.exit_requested => {
                self.say_goodbye();
                self.exit_after_next_frame();
            }
            WindowAsk::AskToClose if !self.exit_requested => {
                if self.close_asked() {
                    self.exit_after_next_frame();
                }
            }
            WindowAsk::Close | WindowAsk::AskToClose => {}
            WindowAsk::Minimize => {
                if let Some(window) = self.first_window() {
                    window.set_minimized(true);
                }
            }
            WindowAsk::MaximizeOrRestore => {
                if let Some(window) = self.first_window() {
                    window.set_maximized(!window.is_maximized());
                }
            }
        }
    }

    fn exit_after_next_frame(&mut self) {
        self.exit_requested = true;
        self.ask_for_frame();
    }

    /// The window closes: the pages and the state hear it, and how the pages
    /// and the window are is kept for the next start.
    fn say_goodbye(&mut self) {
        self.ui.program.quitting();
        self.save_pages();
        self.keep_window_place();
        self.keep_more_window_places();
    }

    /// The person closed the window. Returns whether it closes: a page that
    /// said no (`Page::may_close`) shows its question instead, in a window
    /// that is in view and in front.
    fn close_asked(&mut self) -> bool {
        if self.ui.program.may_close() {
            self.say_goodbye();
            return true;
        }
        self.carry_out_asks();
        if let Some(window) = &self.in_turn.window {
            // Closed from the taskbar, it may be minimized.
            window.set_minimized(false);
            window.focus_window();
        }
        self.ask_for_frame();
        false
    }

    /// Hands a photo another app shared into this one to the program's
    /// state (`App::image_shared_in`), if one came.
    fn hand_shared_image(&mut self) {
        let Some(image) = self.device.shared_image() else { return };
        log::info!("TURBODOT_PLATFORM shared image: {image:?}");
        self.ui.program.image_shared_in(image);
        self.carry_out_asks();
    }

    /// The desktop Escape / the Android back key: the program's first,
    /// then the hooks'.
    fn back_key(&mut self) {
        self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
        // A page of the program answers first.
        // On its first page the program says the request is not used.
        if self.ui.program.back() {
            self.after_program_input();
            return;
        }
        self.with_hooks(|h, cx| h.back(cx));
        // The hook may have asked the device (the app to the background).
        self.carry_out_asks();
    }

    /// Hands the files dropped on the window to the page they were dropped on.
    fn hand_dropped_files(&mut self) {
        if self.in_turn.dropped_files.is_empty() {
            return;
        }
        let files: Vec<PathBuf> = std::mem::take(&mut self.in_turn.dropped_files);
        let at: Option<PointPx> = self.in_turn.window.as_ref().and_then(|window| crate::dropped::mouse_in(window));
        self.give_files(&files, at);
    }

    /// Hands `files` to the page they were dropped on (`Program::give_files`).
    fn give_files(&mut self, files: &[PathBuf], at: Option<PointPx>) {
        let at: Option<PointEpx> = at.map(|at| at / self.px_per_epx());
        self.ui.program.give_files(files, at);
        self.after_program_input();
    }

    /// Ctrl+C/X/V (the edit bar's taps and a Menu's items too) on the stack
    /// holding focus:
    /// gogo hands the selected text out and takes pasted text in — the
    /// clipboard IO is the device's (gogo stays clipboard-free).
    fn clipboard(&mut self, act: ClipboardAct) {
        let Some(owner) = self.focused_owner() else { return };
        let device = self.device.clone();
        self.ui.program.settle_presses();
        let Some(stack) = self.stack_of(owner) else {
            // A field of a page of the program: the program writes the
            // field and hands its page the change.
            match act {
                ClipboardAct::Copy => {
                    if let Some(t) = self.ui.program.selected_text() {
                        device.clipboard_set(&t);
                    }
                }
                ClipboardAct::Cut => {
                    if let Some(t) = self.ui.program.cut_selected_text() {
                        device.clipboard_set(&t);
                    }
                }
                ClipboardAct::Paste => {
                    let files: Vec<PathBuf> = device.clipboard_files();
                    if !files.is_empty() && self.ui.program.give_files(&files, None) {
                    } else if let Some(t) = device.clipboard_get() {
                        self.ui.program.paste(&t);
                    } else if let Some(picture) = device.clipboard_picture() {
                        self.ui.program.paste_picture(picture);
                    }
                }
            }
            self.after_program_input();
            return;
        };
        let heard: Option<(PageId, EventList)> = {
            match act {
                ClipboardAct::Copy => {
                    if let Some(t) = stack.selected_text() {
                        device.clipboard_set(&t);
                    }
                    None
                }
                ClipboardAct::Cut => match stack.selected_text() {
                    Some(t) => {
                        device.clipboard_set(&t);
                        stack.delete_selection()
                    }
                    None => None,
                },
                ClipboardAct::Paste => match device.clipboard_get() {
                    Some(t) => stack.paste(&t),
                    None => None,
                },
            }
        };
        if let Some((_, events)) = heard {
            self.dispatch_owned(owner, &events);
        }
    }

    /// Events of the loop's own page (the edit bar) from a key, the
    /// keyboard's text or a wheel turn: the bar names no handler, so they
    /// go to the log alone. The bar's taps are answered in `forward_touch`.
    fn dispatch(&mut self, events: &EventList) {
        for ev in events {
            log::info!("TURBODOT_INPUT {:?} on node {:?} -> None", ev.kind, ev.node);
        }
    }

    /// A key of the window went down. `is_repeat`: it is held, and the OS says it
    /// again.
    ///
    /// Needed so a held Esc is one back request: the repeats closed page after
    /// page, and answered what the first one asked. A Surface that hears every
    /// key gets them: a program in a terminal has its own use for them.
    fn key_down(&mut self, key: winit::keyboard::Key, is_repeat: bool) {
        use winit::keyboard::{Key as W, NamedKey};
        let goes_back: bool = matches!(key, W::Named(NamedKey::Escape | NamedKey::GoBack | NamedKey::BrowserBack));
        if is_repeat && goes_back && !self.is_every_key_taken() {
            return;
        }
        self.key_raw(key);
    }

    /// winit's key → the gogo vocabulary; unmapped keys drop. The Android back
    /// key goes back.
    fn key_raw(&mut self, k: winit::keyboard::Key) {
        use winit::keyboard::{Key as W, NamedKey};
        let mods: Mods = self.in_turn.mods;
        match k {
            W::Named(NamedKey::GoBack | NamedKey::BrowserBack) if !self.is_every_key_taken() => self.back_key(),
            W::Named(named) => {
                if let Some(key) = gogo_key(named, mods).or_else(|| key_no_control_takes(named)) {
                    self.key_pressed(key, mods);
                }
            }
            W::Character(s) => s.chars().for_each(|ch| self.key_pressed(gogo_ui::Key::Char(letter_of(ch, mods)), mods)),
            _ => {}
        }
    }

    /// Whether a Surface that hears every key (a terminal) has the keyboard.
    fn is_every_key_taken(&self) -> bool {
        self.ui.stack.focused().is_none() && self.ui.program.takes_every_key()
    }

    /// A key in gogo's words, from the window or from the outer program:
    /// Escape goes back (`back_key`), Ctrl+C, X and V are the clipboard's.
    fn key_pressed(&mut self, key: gogo_ui::Key, mods: Mods) {
        // Before every use the loop has for a key.
        if self.is_every_key_taken() {
            self.key(key, mods);
            return;
        }
        let act: Option<ClipboardAct> = match key {
            gogo_ui::Key::Char('c') => Some(ClipboardAct::Copy),
            gogo_ui::Key::Char('x') => Some(ClipboardAct::Cut),
            gogo_ui::Key::Char('v') => Some(ClipboardAct::Paste),
            _ => None,
        };
        match (key, act.filter(|_| mods.ctrl)) {
            (_, Some(act)) => {
                if !self.menu_key(key, mods) && !(self.ui.stack.focused().is_none() && self.ui.program.offer_first(key, mods)) {
                    self.clipboard(act);
                }
            }
            (gogo_ui::Key::Escape, _) => self.back_key(),
            (gogo_ui::Key::Insert | gogo_ui::Key::F(_) | gogo_ui::Key::Menu, _) => self.spare_key(key, mods),
            _ => self.key(key, mods),
        }
    }

    /// A key no control takes (`key_no_control_takes`): a menu's, else a
    /// shortcut of the program's pages (`Page::shortcut`). F12 that no page
    /// took is the desktop's way to the developer's switch (the phone's is the
    /// four-finger tap).
    fn spare_key(&mut self, key: gogo_ui::Key, mods: Mods) {
        if self.menu_key(key, mods) {
            return;
        }
        if self.ui.stack.focused().is_none() && self.ui.program.shortcut(key, mods) {
            self.after_program_input();
        } else if key == gogo_ui::Key::F(12) {
            self.with_hooks(|h, cx| h.debug_switch(cx));
        }
    }

    /// What an input method says: letters being composed show in the field or
    /// the Document that is typed in (`Program::compose`), and decided ones are
    /// typed. A page of the host's own stack gets the decided ones alone, as
    /// keys.
    fn input_method(&mut self, ime: winit::event::Ime) {
        use winit::event::Ime;
        let is_taken: bool = self.ui.stack.focused().is_none()
            && match &ime {
                // Given up, or decided: then the commit comes next.
                Ime::Preedit(composing, _) if composing.is_empty() => self.ui.program.end_compose(""),
                Ime::Preedit(composing, _) => self.ui.program.compose(composing),
                Ime::Commit(decided) => self.ui.program.end_compose(decided),
                Ime::Enabled | Ime::Disabled => return,
            };
        if is_taken {
            self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
            self.after_program_input();
        } else if let Ime::Commit(decided) = ime {
            for ch in decided.chars() {
                self.key(gogo_ui::Key::Char(ch), Mods::NONE);
            }
        }
    }

    /// A pointer sample. The four-finger switch reads it first
    /// (`four_finger.rs`): while the hooks say the gesture is on
    /// (`Hooks::is_four_finger_tap_on`), the fourth finger down flips the
    /// developer's switch (`Hooks::debug_switch`) and that whole touch is
    /// swallowed until
    /// every finger lifts — the fingers already forwarded get a Cancel, so
    /// a pinch two of them began is undone, not finished. Everything else
    /// goes to `forward_touch`.
    fn touch(&mut self, sample: PlatformTouch) {
        self.touch_run.note(&sample);
        let id: u64 = sample.finger;
        let swallowing: bool = self.four_finger.swallowing();
        let fired: bool = match sample.phase {
            Phase::Down => self.four_finger.down(id, self.hooks.is_four_finger_tap_on(&self.ui.program)),
            Phase::Up | Phase::Cancel => {
                self.four_finger.up(id);
                false
            }
            Phase::Move => false,
        };
        if fired {
            let others: Vec<u64> = self.four_finger.fingers().iter().copied().filter(|f| *f != id).collect();
            for f in others {
                self.forward_touch(PlatformTouch { phase: Phase::Cancel, finger: f, ..sample });
            }
            self.with_hooks(|h, cx| h.debug_switch(cx));
            return;
        }
        if swallowing {
            return;
        }
        self.forward_touch(sample);
    }

    /// A sample of the mouse, or of a finger winit reports: at `window_px`,
    /// taken now.
    ///
    /// Needed on a desktop, where winit is the one source of pointer
    /// input and gives no time of the OS's: the time is when the
    /// app got the event.
    fn touch_from_winit(&mut self, phase: Phase, window_px: PointPx, id: u64) {
        let tool: Tool = if id == MOUSE_ID { Tool::Mouse } else { Tool::Finger };
        if id == MOUSE_ID && self.ui.program.is_pane_dragged() {
            self.tell_window_under_dragged_pane();
        }
        self.touch(PlatformTouch { phase, finger: id, window_px, time_secs: self.touch_clock.elapsed().as_secs_f64(), pressure: 1.0, tool });
    }

    /// One button of the mouse went down or lifted, at `window_px`.
    ///
    /// Needed because the mouse is one pointer with a set of buttons: its
    /// press starts with the first button down and ends with the last one
    /// up, and a button in between is a move with another set
    /// (`Phase::of_mouse_buttons`). Every button goes to the page under
    /// the mouse that way; the page reads which are down.
    ///
    /// While a Surface has the mouse (`Program::is_mouse_captured`) the
    /// button goes to that Surface, wherever the cursor was.
    fn mouse_button_at(&mut self, button: Buttons, is_down: bool, window_px: PointPx) {
        let before: Buttons = self.in_turn.mouse_buttons;
        self.in_turn.mouse_buttons = if is_down { before.with(button) } else { before.without(button) };
        // A lift with nothing down: a button that went down outside the
        // window.
        let Some(phase) = Phase::of_mouse_buttons(before, self.in_turn.mouse_buttons) else { return };
        if self.ui.program.is_mouse_captured() {
            let px_per_epx: PxPerEpx = self.px_per_epx();
            let t: f64 = self.touch_clock.elapsed().as_secs_f64();
            self.ui.program.mouse_button(button, is_down, window_px / px_per_epx, t, self.in_turn.mods);
            self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
            self.after_program_input();
            return;
        }
        self.touch_from_winit(phase, window_px, MOUSE_ID);
    }

    /// The mouse is at `at`, in the window's device pixels.
    fn mouse_moved_to(&mut self, at: PointPx) {
        self.in_turn.cursor = at;
        if !self.in_turn.mouse_buttons.is_none() {
            self.touch_from_winit(Phase::Move, at, MOUSE_ID);
        }
        // Hover rides every mouse move — a press freezes it
        // inside the input machine (the capture bracket).
        let px_per_epx: PxPerEpx = self.px_per_epx();
        let t: f64 = self.touch_clock.elapsed().as_secs_f64();
        self.ui.hover(at / px_per_epx, t, self.in_turn.mods);
        self.show_the_mouse_cursor();
    }

    fn mouse_left(&mut self) {
        self.ui.unhover();
        self.show_the_mouse_cursor();
    }

    /// A captured mouse moved by so many of its own counts.
    fn held_mouse_moved(&mut self, dx: f32, dy: f32) {
        let t: f64 = self.touch_clock.elapsed().as_secs_f64();
        if self.ui.program.captured_mouse_moved(dx, dy, t, self.in_turn.mods) {
            self.after_program_input();
        }
    }

    /// A turn of the wheel where the mouse is (`wheel_notches`).
    fn wheel_turned(&mut self, sideways: f32, notches: f32) {
        let at: PointEpx = self.in_turn.cursor / self.px_per_epx();
        if sideways != 0.0 && self.ui.stack.top_under(at).is_none() && self.ui.program.scroll_sideways(at, sideways) {
            self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
            self.after_program_input();
        }
        if notches == 0.0 {
            return;
        }
        if !self.ui.program.is_mouse_captured() && self.ui.stack.top_under(at).is_some() {
            // The edit bar is under the pointer: the turn is
            // its own, and the program's pages never see it.
            let events: EventList = self.ui.wheel(at, notches, self.in_turn.mods);
            self.dispatch(&events);
        } else if self.ui.program.wheel(at, notches, self.in_turn.mods) {
            // A page of the program is under the pointer, or a
            // Surface has the mouse: it got the turn.
            self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
            self.after_program_input();
        }
    }

    /// Two fingers on a touchpad went `factor` times as far apart.
    fn pinched(&mut self, factor: f32) {
        let at: PointEpx = self.in_turn.cursor / self.px_per_epx();
        if !self.ui.program.is_mouse_captured() && self.ui.program.zoom(at, ZoomBy::Factor(factor)) {
            self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
            self.after_program_input();
        }
    }

    /// The keys held with a key, a click or a turn of the wheel changed.
    fn set_mods(&mut self, mods: Mods) {
        self.in_turn.mods = mods;
        self.ui.program.set_mods(mods);
    }

    /// The program got the keyboard, or lost it to another window. One that
    /// lost it frees a captured mouse, and has it again with the keyboard.
    fn set_focused(&mut self, is_focused: bool) {
        self.ui.program.set_window_focused(is_focused);
        if !is_focused {
            self.ui.program.focus_lost();
            self.carry_out_asks();
            self.keep_window_place();
        }
    }

    /// Shows the system's cursor of the shape the pages ask for where
    /// the mouse is: its hand over a link's words, its text cursor over
    /// words a drag selects, its resize arrows over a `Splitter`, else its
    /// arrow.
    ///
    /// Needed after each move of the mouse, and after each frame: a
    /// click's lift reads again what is under the mouse.
    fn show_the_mouse_cursor(&mut self) {
        let wanted: gogo_ui::MouseCursor = self.ui.mouse_cursor();
        if wanted == self.in_turn.cursor_shown {
            return;
        }
        if let Some(outer) = self.outer_if_inside() {
            outer.tell_cursor(wanted);
            self.in_turn.cursor_shown = wanted;
            return;
        }
        let Some(window) = self.in_turn.window.as_ref() else { return };
        window.set_cursor(match wanted {
            gogo_ui::MouseCursor::Arrow => winit::window::CursorIcon::Default,
            gogo_ui::MouseCursor::Hand => winit::window::CursorIcon::Pointer,
            gogo_ui::MouseCursor::ResizeColumn => winit::window::CursorIcon::ColResize,
            gogo_ui::MouseCursor::ResizeRow => winit::window::CursorIcon::RowResize,
            gogo_ui::MouseCursor::Text => winit::window::CursorIcon::Text,
        });
        self.in_turn.cursor_shown = wanted;
    }

    /// Tells the window where the caret of a Document that is typed in is
    /// (`Program::caret_box`), when it moved.
    ///
    /// Needed by an input method: its list of choices shows beside the
    /// letters being composed, and not in a corner of the window.
    fn tell_where_letters_are_composed(&mut self) {
        let caret: Option<RectEpx> = self.ui.program.caret_box();
        if caret == self.in_turn.caret_told || caret.is_none() {
            return;
        }
        let (Some(window), Some(caret)) = (self.in_turn.window.as_ref(), caret) else { return };
        let px_per_epx: PxPerEpx = self.in_turn.screen_service.screen().px_per_epx;
        let corner: PointPx = PointEpx { x: caret.x, y: caret.y } * px_per_epx;
        window.set_ime_cursor_area(winit::dpi::PhysicalPosition::new(corner.x.0, corner.y.0), PhysicalSize::new((caret.w * px_per_epx).0.max(1.0), (caret.h * px_per_epx).0));
        self.in_turn.caret_told = Some(caret);
    }

    /// Holds the cursor or frees it, as the program says after a frame:
    /// a Surface has the mouse (`Program::is_mouse_captured`), or none
    /// has.
    ///
    /// Held: hidden and kept in place, or kept inside the window where the
    /// system cannot keep it in place. The mouse's moves then come as the
    /// device reports them (`device_event`).
    fn hold_or_free_the_cursor(&mut self) {
        let is_wanted: bool = self.ui.program.is_mouse_captured();
        if is_wanted == self.in_turn.is_cursor_held {
            return;
        }
        if let Some(outer) = self.outer_if_inside() {
            outer.tell_holds_mouse(is_wanted);
            self.in_turn.is_cursor_held = is_wanted;
            return;
        }
        let Some(window) = self.in_turn.window.as_ref() else { return };
        if is_wanted {
            // A system that can do neither: the cursor stays free, and the
            // Surface still gets the mouse's moves.
            let _ = window.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| window.set_cursor_grab(CursorGrabMode::Confined));
            window.set_cursor_visible(false);
        } else {
            let _ = window.set_cursor_grab(CursorGrabMode::None);
            window.set_cursor_visible(true);
        }
        self.in_turn.is_cursor_held = is_wanted;
    }

    /// Takes every touch sample the device logged since the last call
    /// and hands each one on, oldest first, as `touch` does.
    ///
    /// Needed on Android, where winit hands on one place per touch event
    /// and no time: here a page gets every sample the screen took, with
    /// the time the screen took it. Called at a frame's start, so one
    /// frame sees all the input before it; and before a key from winit,
    /// so a tap and a key that follows it keep their order.
    ///
    /// Allocates nothing: the list is kept and filled again.
    fn hand_device_touch_samples(&mut self) {
        if !self.takes_touch_from_device {
            return;
        }
        let mut samples: Vec<PlatformTouch> = std::mem::take(&mut self.device_touch_samples);
        self.device.take_touch_samples(&mut samples);
        for sample in samples.drain(..) {
            if sample.phase == Phase::Down {
                log::info!("TURBODOT_INPUT touch down at ({:.1}, {:.1}) gfx={}", sample.window_px.x, sample.window_px.y, self.gfx.is_some());
            }
            self.hooks.touch_sample(&sample);
            self.touch(sample);
        }
        self.device_touch_samples = samples;
    }

    /// A pointer sample to the pages: the loop's own page (the edit bar)
    /// picks first; what it leaves goes to the program's pages, the top
    /// one first (a canvas page at the bottom gets a finger no page over
    /// it took).
    fn forward_touch(&mut self, sample: PlatformTouch) {
        let PlatformTouch { phase, finger: id, window_px, time_secs: t, pressure, tool } = sample;
        let px_per_epx = self.px_per_epx();
        self.touch_samples += 1;
        // Counted for every sample, before any page gets it and whoever
        // takes it: a lift no page holds any more still counts, so a
        // finger never stays "down" for the loop's sleep.
        self.awake.note_finger(phase, id);
        self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
        // The mouse goes as the mouse with the buttons down now; a finger
        // or a pen as the device gave it. Both with the keys held.
        let touch: Touch = if id == MOUSE_ID {
            Touch { mods: self.in_turn.mods, ..Touch::mouse(phase, window_px / px_per_epx, t, self.in_turn.mouse_buttons) }
        } else {
            Touch { phase, at: window_px / px_per_epx, t, id, tool, pressure, mods: self.in_turn.mods, ..Touch::PLAIN }
        };
        let taken: Option<(PageId, EventList)> = self.ui.pointer(touch, px_per_epx);
        if taken.is_none() {
            // Then the program's pages: they get all the sample says, and
            // its place in the window's pixels as the device gave it, so
            // a page that works in pixels (a canvas) reads them as they
            // are.
            self.ui.program.pointer_px(window_px, touch);
        }
        self.after_program_input();
        if phase == Phase::Up && self.caret_holder_any().is_some() {
            // A tap landing on the focused field re-raises a keyboard the
            // user dismissed with Back — the edge sync in redraw stays
            // quiet because the caret never moved (Android ignores the
            // call when the keyboard is already up).
            self.keyboard_shown = true;
            self.device.show_soft_keyboard(true);
        }
        // A tap on the edit bar, the one page of the loop's own stack: the
        // loop answers it here, through the SAME doors as Ctrl+C/X/V (the
        // clipboard IO and the &mut text write both live here) — gogo
        // never touches a clipboard. All keeps the bar up (Copy is the
        // natural next tap); the other three drop it.
        let Some((page, events)) = taken else { return };
        for ev in &events {
            if page != self.ui.edit_bar || ev.kind != EventKind::Activate {
                continue;
            }
            let names: EditBarPage = self.ui.edit_bar_page;
            let act = [(names.cut, ClipboardAct::Cut), (names.copy, ClipboardAct::Copy), (names.paste, ClipboardAct::Paste)].into_iter().find(|(button, _)| *button == ev.node);
            if let Some((_, act)) = act {
                self.clipboard(act);
                self.ui.dismiss_edit_bar();
            } else if ev.node == names.all {
                self.ui.select_all_focused();
            }
        }
    }

    /// Measures the screen from this moment's readings, the math only when
    /// one changed. Runs once BEFORE the app's `gpu_ready` too
    /// (`adopt_gpu_if_ready`).
    ///
    /// Needed because the image warm and the app's boot lay out against
    /// the screen, and the start's stand-in (a 1152 x 648 window at 1 px
    /// per epx) is not the phone's.
    ///
    /// Returns whether the screen changed.
    fn recalc_screen(&mut self, screen: WholeSizePx) -> bool {
        if self.in_turn.window.is_none() && !self.is_inside() {
            return false;
        }
        let readings: ScreenReadings = self.screen_readings(screen);
        self.in_turn.screen_service.recalculate_if_needed(&readings)
    }

    /// This moment's window readings (px size, density, the set
    /// orientation, insets): what the screen's measure and a pretend
    /// notch read.
    fn screen_readings(&mut self, screen: WholeSizePx) -> ScreenReadings {
        if self.set_orientation.is_none() && self.device.is_touch_device() {
            self.set_orientation = self.device.set_orientation();
        }
        ScreenReadings {
            size_px: screen,
            density: self.device.dp_scale().unwrap_or(self.window_scale()),
            set_orientation: self.set_orientation.unwrap_or(SetOrientation::Sensor),
            insets: self.in_turn.insets,
        }
    }

    /// The scale of the screen the window is on, or the one the outer program
    /// says.
    fn window_scale(&self) -> PxPerDp {
        match (&self.outer, &self.in_turn.window) {
            (Some(outer), _) if outer.is_inside() => PxPerDp(outer.size().map_or(1.0, |size| size.px_per_epx)),
            (_, Some(window)) => PxPerDp(window.scale_factor() as f32),
            _ => PxPerDp(1.0),
        }
    }

    /// Whether the CPU draws the frames until the GPU's first
    /// (`DrawWith::CpuThenGpuOnWindows`): in a window on Windows, inside
    /// another program everywhere, and not in a `--shot` run, whose picture is
    /// the GPU's.
    fn draws_on_cpu(&self) -> bool {
        (cfg!(target_os = "windows") || self.is_inside()) && self.options.draw_with == DrawWith::CpuThenGpuOnWindows && self.options.shot.is_none()
    }

    /// The pages' part of a frame, the same whoever draws it: the
    /// screen measured, the hooks' frame, the state's, the pages' laid
    /// out and their draw lists made.
    ///
    /// `screen` is the window's size in device pixels.
    fn frame_ui(&mut self, screen: WholeSizePx) -> UiFrame {
        let ui_start = Instant::now();
        let ui_allocs_at: u64 = alloc_count::allocations();
        let readings: ScreenReadings = self.screen_readings(screen);
        self.in_turn.last_readings = Some(readings);
        let screen_changed: bool = self.in_turn.screen_service.recalculate_if_needed(&readings);
        if screen_changed {
            // Every page lays out again against the new screen.
            for (_, p) in self.ui.stack.iter_mut() {
                p.runtime.dirty = true;
            }
        }
        let px_per_epx: PxPerEpx = self.in_turn.screen_service.screen().px_per_epx;
        let safe: EdgesEpx = self.in_turn.screen_service.screen().safe_with_ime_lift(self.in_turn.insets);
        let dt: f32 = self.ui.frame_dt();
        self.last_dt = dt;
        // The hooks' frame before the pages': the
        // clock, the screen, the insets, the keyboard state. The screen is
        // copied out for the call (the hooks borrow the loop).
        let screen_now: Screen = *self.in_turn.screen_service.screen();
        let now_secs: f64 = self.boot.elapsed().as_secs_f64();
        let keyboard_shown: bool = self.keyboard_shown;
        let app_start = Instant::now();
        let app_allocs_at: u64 = alloc_count::allocations();
        let facts = FrameFacts { dt, now_secs, size_px: screen, screen: &screen_now, screen_changed, safe, keyboard_shown };
        // The program has the frame's screen before the hooks' frame,
        // and before its state and its pages hear that it changed; both
        // hear it before their frame.
        let platform: PagePlatform = self.ui.set_screen(&screen_now, safe);
        self.with_hooks(|h, cx| h.before_pages(cx, &facts));
        if screen_changed {
            // A window about to open as large as its screen is not yet.
            let is_maximized: bool = self.in_turn.window.as_ref().is_some_and(|window| window.is_maximized());
            self.ui.program.set_window_maximized(self.opens_maximized || is_maximized);
            self.ui.program.screen_changed();
            // A turn's new layout settles over the next frames (the
            // insets come after the size), and the device may sleep
            // again once the turn is handled.
            self.keep_frames_for(FRAMES_AFTER_SCREEN_CHANGE_SECS);
            self.device.confirm_handled_orientation_change();
        }
        self.ui.program.app_frame(dt);
        let app: FramePart = part_since(app_start, app_allocs_at);
        let pages_frame_start = Instant::now();
        let pages_frame_allocs_at: u64 = alloc_count::allocations();
        let is_animating: bool = self.ui.frame_pages(dt, screen, px_per_epx, &platform);
        self.with_hooks(|h, cx| h.after_pages(cx));
        self.ui.sync_edit_bar(screen, px_per_epx);
        let pages_frame: FramePart = part_since(pages_frame_start, pages_frame_allocs_at);
        if let Some(window) = &self.in_turn.window {
            title_bar::note_place(&self.ui.program, window);
        }
        self.tell_reader();
        self.tell_outer_what_follows();
        UiFrame { px_per_epx, is_animating, app, pages_frame, ui_start, ui_allocs_at }
    }

    /// Tells the program that holds this one whether pages follow their files,
    /// in its pane and in a window of this one's own.
    fn tell_outer_what_follows(&mut self) {
        if let Some(outer) = self.outer.as_mut() {
            outer.tell_follows_page_files(self.ui.program.is_following_page_files());
        }
    }

    /// Tells the window's screen reader what this frame changed.
    fn tell_reader(&mut self) {
        let Some(reader) = &mut self.in_turn.reader else { return };
        if reader.tell(&self.ui.program, &self.options.title) {
            self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
        }
    }

    /// Does what the window's screen reader asked since the last frame.
    fn carry_out_readers_asks(&mut self) {
        let Some(reader) = &mut self.in_turn.reader else { return };
        let asks: Vec<(PageId, NodeId, AccessAsk)> = reader.take_asks(&self.ui.program);
        if asks.is_empty() {
            return;
        }
        for (id, node, ask) in &asks {
            self.ui.program.carry_out_ask(*id, *node, ask);
        }
        self.after_program_input();
        self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
    }

    /// One frame drawn on the CPU and copied into the window, while the
    /// GPU has drawn none (`draws_on_cpu`).
    ///
    /// `size_to_show`: the window is not shown yet and will be of this
    /// size, and the picture is handed to Windows to copy in as it shows
    /// the window. `None`, every later frame: copied in here.
    ///
    /// At most one in `CPU_FRAME_GAP`: a call sooner draws nothing.
    #[cfg(target_os = "windows")]
    fn redraw_cpu(&mut self, size_to_show: Option<PhysicalSize<u32>>) {
        let Some(window) = self.in_turn.window.clone() else { return };
        if self.is_suspended || self.cpu.last_at.is_some_and(|at| at.elapsed() < CPU_FRAME_GAP) {
            return;
        }
        let size: PhysicalSize<u32> = size_to_show.unwrap_or_else(|| window.inner_size());
        // A minimized window has no pixels.
        if size.width == 0 || size.height == 0 {
            return;
        }
        let Some(picture) = self.draw_on_cpu(WholeSizePx::new(size.width, size.height)) else { return };
        if size_to_show.is_some() {
            // The renderer has it again once the window is shown (`resumed`).
            window_color::show_with_picture(&window, picture);
        } else {
            window_color::copy_picture(&window, &picture);
            self.keep_cpu_picture(picture);
        }
        self.cpu.last_at = Some(Instant::now());
    }

    /// No CPU frames in a window off Windows (`draws_on_cpu` is false there).
    #[cfg(not(target_os = "windows"))]
    fn redraw_cpu(&mut self, _size_to_show: Option<PhysicalSize<u32>>) {}

    /// One frame of `screen` device pixels, drawn on the CPU. Give the picture
    /// back once it is shown (`keep_cpu_picture`).
    ///
    /// WARNING: does not draw everything (`cpu_frame::NotDrawn`); the
    /// first frame's start line names what it left out.
    #[cfg(not(target_os = "android"))]
    fn draw_on_cpu(&mut self, screen: WholeSizePx) -> Option<crate::cpu_frame::CpuPicture> {
        let start: Instant = Instant::now();
        let ui_frame: UiFrame = self.frame_ui(screen);
        let laid_out_ms: f32 = start.elapsed().as_secs_f32() * 1000.0;
        // What the GPU's frame clears to, where no page draws.
        let behind: wgpu::Color = self.options.background;
        let background: [u8; 3] = [behind.r, behind.g, behind.b].map(|part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8);
        let draw_start: Instant = Instant::now();
        let renderer: &mut crate::cpu_frame::CpuRenderer = self.cpu.renderer.get_or_insert_with(crate::cpu_frame::CpuRenderer::new);
        let facts: crate::cpu_frame::CpuFrameFacts = {
            let lists = FrameLists { ui: &self.ui };
            let assets: &UiAssets = self.ui.program.assets();
            renderer.draw(&lists, &mut assets.text.borrow_mut(), assets.locale.as_deref(), ui_frame.px_per_epx, screen, background)
        };
        let drawn_ms: f32 = draw_start.elapsed().as_secs_f32() * 1000.0;
        let picture: crate::cpu_frame::CpuPicture = renderer.take_picture()?;
        if self.cpu.count == 0 {
            let (width, height): (i32, i32) = picture.size();
            let left_out: String = facts.not_drawn.line().map_or(String::new(), |kinds| format!("; not drawn until the GPU's frame: {kinds}"));
            log::info!("TURBODOT_BOOT cpu frame at {} ms: {width}x{height}, laid out {laid_out_ms:.1} ms, drawn {drawn_ms:.1} ms, {} letters{left_out}", self.boot.elapsed().as_millis(), facts.letters);
        }
        self.cpu.count += 1;
        Some(picture)
    }

    /// The renderer draws the next frame into `picture`.
    #[cfg(not(target_os = "android"))]
    fn keep_cpu_picture(&mut self, picture: crate::cpu_frame::CpuPicture) {
        if let Some(renderer) = self.cpu.renderer.as_mut() {
            renderer.keep_picture(picture);
        }
    }

    /// What the next frame is drawn into: the window's next picture, or one of
    /// the program this one runs inside.
    ///
    /// Returns `None` when there is none now: the frame is skipped.
    fn next_frame_target(&mut self) -> Option<FrameTarget> {
        if self.is_inside() { self.picture_of_outer().map(FrameTarget::Outer) } else { self.acquire_window_frame().map(FrameTarget::Window) }
    }

    /// The window's next picture, once the screen has room for one.
    ///
    /// Returns `None` when the window has none to give; the next try is on
    /// `Gfx::retry`.
    fn acquire_window_frame(&mut self) -> Option<wgpu::SurfaceTexture> {
        let window: Arc<Window> = self.in_turn.window.clone()?;
        let gfx: &mut Gfx = self.gfx.as_mut()?;
        let now: Instant = Instant::now();
        if gfx.retry.is_waiting(now) {
            return None;
        }
        // The app is in front with no surface: the one made at adopt or
        // resume was refused, or an acquire found it lost. Made again.
        if gfx.core.surface.is_none() {
            gfx.attach_surface(window);
        }
        let Some(surface) = gfx.core.surface.as_ref() else {
            gfx.retry.back_off(now);
            return None;
        };
        if gfx.needs_configure {
            if !configure_surface(&gfx.core.device, surface, &gfx.core.config) {
                gfx.retry.back_off(now);
                return None;
            }
            gfx.needs_configure = false;
        }
        let frame = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(f) | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
            // What each failure needs before the next try. A Timeout
            // already waited (a second on Vulkan): the next frame simply
            // tries again. None of them gives up: dropping the GPU would
            // take the picture on screen with it.
            wgpu::CurrentSurfaceTexture::Timeout => {
                log::warn!("TURBODOT_SURFACE acquire timed out");
                return None;
            }
            wgpu::CurrentSurfaceTexture::Occluded => {
                log::warn!("TURBODOT_SURFACE acquire: window occluded, next try in {:?}", gfx.retry.delay);
                gfx.retry.back_off(now);
                return None;
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                log::warn!("TURBODOT_SURFACE acquire: surface outdated, configuring again");
                gfx.needs_configure = !configure_surface(&gfx.core.device, surface, &gfx.core.config);
                if gfx.needs_configure {
                    gfx.retry.back_off(now);
                }
                return None;
            }
            // wgpu: a lost surface is made anew, then configured. A
            // Validation error means the surface's state is broken the same
            // way (a configure that failed after wgpu took the old
            // swapchain). The next try attaches a new one.
            wgpu::CurrentSurfaceTexture::Lost => {
                gfx.drop_lost_surface(now, "lost");
                return None;
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                gfx.drop_lost_surface(now, "refused (validation)");
                return None;
            }
        };
        if self.options.tests.surface_lost && self.frames_drawn == 300 {
            // Once: a skipped frame does not count, so the 300th would
            // come again at every try.
            self.options.tests.surface_lost = false;
            // The frame is given back unpresented before its surface goes.
            drop(frame);
            gfx.drop_lost_surface(now, "lost (--surface-lost-test)");
            return None;
        }
        gfx.retry.reset();
        Some(frame)
    }

    fn redraw_gpu(&mut self) {
        let frame_start = Instant::now();
        // In the background there is no surface to draw to; `resumed`
        // attaches one.
        if self.gfx.is_none() || self.is_suspended {
            return;
        }
        let acquire_start = Instant::now();
        let Some(target) = self.next_frame_target() else { return };
        let Some(gfx) = self.gfx.as_mut() else { return };
        let _gl_hold = GlFrameHold::begin(&gfx.core.device);
        let acquire_ms = acquire_start.elapsed().as_secs_f32() * 1000.0;

        let shot: Option<Shot> = self.options.shot.clone();
        let screen: WholeSizePx = WholeSizePx::new(gfx.core.config.width, gfx.core.config.height);
        let UiFrame { px_per_epx, is_animating, app, pages_frame, ui_start, ui_allocs_at }: UiFrame = self.frame_ui(screen);
        // Once a surface, here: its swapchain exists (a frame of it was
        // just acquired), and this frame's present shows the color.
        if self.gfx.as_ref().is_some_and(|gfx| !gfx.is_surface_colored) {
            let color: [u8; 3] = self.color_with_no_frame();
            if let Some(gfx) = self.gfx.as_mut() {
                if let Some(surface) = gfx.core.surface.as_ref() {
                    window_color::color_behind_frames(surface, color);
                }
                gfx.is_surface_colored = true;
            }
        }
        let Some(gfx) = self.gfx.as_mut() else { return };
        let pictures_start = Instant::now();
        let pictures_allocs_at: u64 = alloc_count::allocations();
        let was_page_freed: bool = self.ui.stack.take_freed();
        self.ui.load_pictures_for_draws(&gfx.core.program_gpu, &mut gfx.core.ui_renderer, was_page_freed);
        let pictures: FramePart = part_since(pictures_start, pictures_allocs_at);
        let prepare_start = Instant::now();
        let prepare_allocs_at: u64 = alloc_count::allocations();
        // The program's pages under the loop's own; strings live per page —
        // the renderer resolves them through the page that owns each
        // command.
        let lists = FrameLists { ui: &self.ui };
        gfx.core.ui_renderer.prepare_pages(&gfx.core.device, &gfx.core.queue, &lists, px_per_epx, screen, &mut self.ui.program.assets().text.borrow_mut(), self.ui.program.assets().locale.as_deref());
        let prepare: FramePart = part_since(prepare_start, prepare_allocs_at);
        let app_and_pages: FramePart = part_since(ui_start, ui_allocs_at);
        let pages = FramePart { ms: app_and_pages.ms - app.ms, allocations: app_and_pages.allocations - app.allocations };

        let submit_start = Instant::now();
        let submit_allocs_at: u64 = alloc_count::allocations();
        let (encoder, damage): (wgpu::CommandEncoder, ChangedParts) = gfx.draw_pages(&mut self.ui.program, target.texture(), target.age(), self.options.background);
        if gfx.pictures.is_flashing() {
            self.awake.keep_frames(self.boot.elapsed().as_secs_f64(), FRAMES_AFTER_INPUT_SECS);
        }
        let frame: Option<wgpu::SurfaceTexture> = match target {
            FrameTarget::Outer(picture) => {
                if let Some(outer) = self.outer.as_mut() {
                    outer.submit(&gfx.core.device, &gfx.core.queue, encoder, picture);
                }
                None
            }
            FrameTarget::Window(frame) => {
                // The picture lands when the hooks say the app shows what the
                // shot is for; by default after the shot's frames.
                match shot.as_ref().filter(|shot| self.hooks.is_ready_for_shot(self.shot_frames + 1, shot)) {
                    Some(shot) => {
                        gfx.save_shot(encoder, &frame.texture, &self.ui, shot);
                        self.exit_requested = true;
                    }
                    None => _ = gfx.core.queue.submit([encoder.finish()]),
                }
                Some(frame)
            }
        };
        let submit: FramePart = part_since(submit_start, submit_allocs_at);
        let present_start = Instant::now();
        if let Some(frame) = frame {
            gfx.pictures.present(&gfx.core.queue, frame, &damage);
        }
        let present_ms = present_start.elapsed().as_secs_f32() * 1000.0;
        if std::mem::take(&mut self.is_window_new) && let Some(window) = &self.in_turn.window {
            #[cfg(target_os = "windows")]
            window_color::stop_showing_pictures(window);
            window_color::stop_filling(window);
        }
        if self.frames_drawn == 0 {
            log::info!("TURBODOT_BOOT first gpu frame at {} ms, after {} frames drawn on the CPU in {} turns of the loop", self.boot.elapsed().as_millis(), self.cpu.count, self.cpu.turns);
            // The GPU draws from here on: the CPU's picture and its
            // renderer are freed.
            self.cpu = CpuFrames::default();
            self.with_hooks(|h, cx| h.first_frame_drawn(cx));
            if self.options.tests.panic {
                panic!("--panic-test: deliberate panic on the first GPU frame");
            }
        }
        self.frames_drawn += 1;
        let numbers = FrameNumbers {
            frame_ms: frame_start.elapsed().as_secs_f32() * 1000.0,
            wait_ms: acquire_ms + present_ms,
            app,
            pages,
            pages_frame,
            pictures,
            prepare,
            submit,
            touch_samples: std::mem::take(&mut self.touch_samples),
            is_animating,
        };
        self.with_hooks(|h, cx| h.frame_drawn(cx, &numbers));
        if let Some(shot) = shot {
            self.shot_frames += 1;
            let px_per_epx: PxPerEpx = shot.px_per_epx;
            // The gesture lands after the first laid-out frame; a hold stays
            // down through the shot, a tap lifts on the next frame.
            if self.shot_frames == 2 {
                if let Some(name) = shot.arrangement.as_deref() {
                    self.ui.go(name);
                }
                if let Some(at) = shot.hold.or(shot.tap) {
                    self.mouse_button_at(Buttons::PRIMARY, true, at * px_per_epx);
                }
            }
            if self.shot_frames == 3 && let Some(at) = shot.tap {
                self.mouse_button_at(Buttons::PRIMARY, false, at * px_per_epx);
            }
        }
    }

    /// The soft keyboard follows the caret's EDGES: show when a field
    /// takes the caret, hide when it goes away, whatever moved it — tap,
    /// Tab, wheel, blur, page
    /// reset. Edges, NOT the level: syncing the level re-raised a
    /// keyboard the user had dismissed with Back (the caret was still
    /// set — found on device 2026-09-02); after a Back dismiss the
    /// keyboard now stays down until the field is tapped again (the
    /// re-raise in `touch`). Runs every redraw AND right after a
    /// hardware key in the pump — a Tab moves the caret MID-BATCH, and
    /// the barrier must be up before the next queued IME push lands in
    /// the new field (S24, 2026-09-02).
    fn sync_ime_focus(&mut self) {
        let holder = self.caret_holder_any();
        if holder != self.in_turn.ime_field {
            self.in_turn.ime_field = holder;
            self.in_turn.ime_seeded = (String::new(), 0, 0);
            self.in_turn.ime_barrier = holder.is_some();
            self.in_turn.ime_barrier_drops = 0;
            self.keyboard_shown = holder.is_some();
            self.device.show_soft_keyboard(holder.is_some());
            // The IME edits a WHOLE text state, not keys (GameActivity's
            // GameTextInput): seed it from the field taking the caret so
            // backspace and autocorrect act on the real text.
            if let Some((owner, i, _)) = holder && let Some((text, lo, hi)) = self.ime_seed_of(owner, i) {
                self.in_turn.ime_seeded = (text.clone(), lo, hi);
                self.device.ime_seed(&text, lo, hi);
            }
        } else if let Some((owner, i, _)) = holder {
            // A LOCAL change moved the field under the IME (a long-press
            // select, the bar's All, a paste): re-seed, or the IME's next
            // state push reverts it. Ordinary typing never lands here —
            // each push updates `ime_seeded` in the pump, so composing
            // (autocorrect spans) is never restarted.
            if let Some((text, lo, hi)) = self.ime_seed_of(owner, i) && self.in_turn.ime_seeded != (text.clone(), lo, hi) {
                self.in_turn.ime_seeded = (text.clone(), lo, hi);
                self.device.ime_seed(&text, lo, hi);
            }
        }
    }

    /// Takes in what Rinko sent since the last frame (`live::between_frames`):
    /// new code of the project's, or the ask to end.
    ///
    /// Gotcha: it waits while the GPU starts (`LONGEST_WAIT_FOR_GPU`). The
    /// project's parts are made on the GPU's thread meanwhile, by the code of
    /// now, and go to that code.
    ///
    /// Returns whether a frame is due. None is for a question that is answered
    /// already: who points at the program with a mouse asks again for each new
    /// picture, and would never come to an end.
    #[cfg(feature = "live")]
    fn take_live_news(&mut self) -> bool {
        if self.gfx_rx.is_some() && self.boot.elapsed() < LONGEST_WAIT_FOR_GPU {
            return crate::live::has_news();
        }
        let (Some(program), Some(hooks)) = (crate::live::live_part(&mut self.ui.program), crate::live::live_part(&mut self.hooks)) else { return false };
        let news: crate::live::News = crate::live::between_frames(program, hooks);
        let is_asked: bool = self.asks.is_busy(program);
        if news.shall_quit {
            // With no question of a page's (`Page::may_close`): Rinko ends the
            // program after a while, answered or not, and what was not saved by
            // then is lost.
            self.carry_out_window_ask(WindowAsk::Close);
        }
        if is_asked {
            self.carry_out_live_asks();
        }
        news.is_frame_due || is_asked
    }

    /// Goes on with what `rinko ask` wants of the program (`live::ask`).
    #[cfg(feature = "live")]
    fn carry_out_live_asks(&mut self) {
        use crate::live::ask::ForLoop;
        self.keep_frames_for(FRAMES_AFTER_INPUT_SECS);
        let is_moving: bool = self.ui.is_program_busy() || self.hooks.needs_frames(&self.ui.program) || self.ui.program.needs_frames();
        let can_draw: bool = self.gfx.is_some() || self.gpu_refused;
        let Some(program) = crate::live::live_part(&mut self.ui.program) else { return };
        match self.asks.go_on(program, is_moving, can_draw) {
            Some(ForLoop::Pressed) => self.after_program_input(),
            Some(ForLoop::Key(key, mods)) => self.key_pressed(key, mods),
            Some(ForLoop::Text(text)) => self.input_method(winit::event::Ime::Commit(text)),
            Some(ForLoop::Picture(file)) => {
                let saved: Result<(u32, u32), String> = self.save_picture(&file);
                self.asks.picture_saved(saved);
            }
            None => {}
        }
    }

    /// Draws the pages as they are now into a PNG file, of the window's size.
    ///
    /// Returns how many pixels it is wide and high.
    #[cfg(feature = "live")]
    fn save_picture(&mut self, file: &std::path::Path) -> Result<(u32, u32), String> {
        let gfx: &Gfx = self.gfx.as_ref().ok_or("There is no graphics card to draw a picture with.")?;
        let picture: crate::Picture = gfx.core.program_gpu.draw_program_with_host_pages(&mut self.ui.program, &self.ui.stack)?;
        // The window's renderer needs again what the picture's own one was
        // handed.
        self.ui.program.forget_uploads();
        let picture: crate::Picture = picture.over(rgb_of(self.options.background));
        picture.save_png(file)?;
        Ok((picture.width, picture.height))
    }

    fn redraw(&mut self) {
        self.stamp_clock();
        let shows_one_window: bool = cfg!(target_os = "android") || self.gpu_refused || self.is_inside();
        self.ui.program.set_shows_one_window(shows_one_window);
        // Windows alone moves a window with the pointer that holds it.
        self.ui.program.set_can_windows_follow_pointer(cfg!(target_os = "windows") && !shows_one_window);
        #[cfg(feature = "live")]
        self.take_live_news();
        // First in the frame: every touch since the last frame, before
        // anything of this frame reads what a touch changed.
        self.hand_device_touch_samples();
        self.sync_ime_focus();
        // The OS's answers and notices (a gallery save, a pick, the
        // keyboard, the insets) queued since the last frame, each in the
        // log.
        let platform_events = self.device.drain_events();
        for e in &platform_events {
            log::info!("TURBODOT_PLATFORM {e:?}");
        }
        // The hooks take them first (an app's own services answer there).
        self.with_hooks(|h, cx| h.platform_events(cx, &platform_events));
        // The parts' answers (ads, billing) to their own hooks.
        #[cfg(any(feature = "ads", feature = "billing"))]
        for e in &platform_events {
            let PlatformEvent::App { name, args } = e else { continue };
            #[cfg(feature = "ads")]
            if let Some(event) = crate::AdEvent::parse(name, args) {
                self.with_hooks(|h, cx| h.ad_event(cx, &event));
                continue;
            }
            #[cfg(feature = "billing")]
            if let Some(event) = crate::PurchaseEvent::parse(name, args) {
                self.with_hooks(|h, cx| h.purchase_event(cx, &event));
            }
        }
        #[cfg(all(feature = "updates", not(target_os = "android")))]
        if let Some(new_version) = self.updates.take_new_version() {
            self.ui.program.set_new_version(Some(new_version));
        }
        // What changed on the disk, to the pages that asked.
        #[cfg(all(feature = "file_watch", not(target_os = "android")))]
        {
            let changed: Vec<std::path::PathBuf> = self.file_watcher.take_changed();
            if !changed.is_empty() && self.ui.program.files_changed(&changed) {
                self.carry_out_asks();
            }
        }
        self.carry_out_readers_asks();
        // The device's answers to the pages that asked.
        self.device_asks.hand_answers(&*self.device, &mut self.ui.program, &platform_events);
        // The second frame: the GPU's, or the CPU's on a PC whose GPU
        // never started, which has no other.
        if self.is_earlier_run_pending && (self.frames_drawn >= 2 || (self.gpu_refused && self.cpu.count >= 2)) {
            self.is_earlier_run_pending = false;
            self.device_asks.hand_kept_answer(&*self.device, &mut self.ui.program);
            self.hand_shared_image();
            #[cfg(all(feature = "updates", not(target_os = "android")))]
            self.updates.start();
        }
        // The IME pump: every IME edit arrives as a whole text
        // state (TurboDotActivity's stateChanged forward), Done commits like
        // Enter, and a Back-dismiss keeps the flip state honest.
        for e in &platform_events {
            match e {
                PlatformEvent::ImeState { text, start, end, .. } => {
                    if let Some((owner, i, _)) = self.in_turn.ime_field {
                        // Java's span is UTF-16 code units; gogo takes
                        // chars (the device is the unit boundary).
                        let (start, end) = (android::chars_from_utf16(text, *start), android::chars_from_utf16(text, *end));
                        // The cross-field barrier: a push in flight from
                        // the field focus LEFT must not land in this one.
                        // The seed's echo (or the valve) lifts it.
                        if self.in_turn.ime_barrier {
                            if self.in_turn.ime_seeded == (text.clone(), start, end) {
                                self.in_turn.ime_barrier = false;
                            } else {
                                self.in_turn.ime_barrier_drops += 1;
                                if self.in_turn.ime_barrier_drops <= 32 {
                                    log::info!("TURBODOT_INPUT ime push dropped at the focus-move barrier");
                                    if self.in_turn.ime_barrier_drops.is_multiple_of(8) {
                                        // Still no echo: drive the IME to
                                        // the seed again.
                                        let (t, lo, hi) = self.in_turn.ime_seeded.clone();
                                        self.device.ime_seed(&t, lo, hi);
                                    }
                                    continue;
                                }
                                self.in_turn.ime_barrier = false;
                            }
                        }
                        let events = match self.stack_of(owner) {
                            Some(stack) => {
                                let p = stack.get_mut(i);
                                p.input.ime_replace(&mut p.page, &mut p.runtime, text, start, end)
                            }
                            // The program writes its page's field and
                            // hands that page the change itself.
                            None => {
                                self.ui.program.ime_replace(text, start, end);
                                Default::default()
                            }
                        };
                        // The push is now what the IME saw — remember the
                        // field's RESULTING state (max_length may trim), so
                        // the local-change re-seed stays quiet through
                        // ordinary typing.
                        if let Some(seed) = self.ime_seed_of(owner, i) {
                            self.in_turn.ime_seeded = seed;
                        }
                        self.dispatch_owned(owner, &events);
                    }
                }
                // EditorInfo's IME_ACTION_DONE — the soft keyboard's
                // Enter: the field commits through the one Enter door.
                PlatformEvent::ImeAction { action: 6 } => self.key(gogo_ui::Key::Enter, Mods::NONE),
                PlatformEvent::ImeVisibility { visible } => self.keyboard_shown = *visible,
                // Breadcrumb only: the device holds the value (`dp_scale`)
                // and the next frame's readings recalculate from it.
                PlatformEvent::DensityChanged { dpi } => log::info!("DENSITY-PASS {dpi} dpi"),
                // What can be made again is ballast, but only at the
                // level that matters while the app is in front: a
                // background level would be answered on the resume after
                // the squeeze, freeing for nothing.
                PlatformEvent::TrimMemory { level } => {
                    if android::is_memory_pressure(*level) {
                        let cached: usize = self.ui.program.cached_page_count();
                        self.ui.program.memory_low();
                        log::info!("TURBODOT_MEMORY low: the program's state and pages told, {cached} cached pages freed");
                    }
                }
                PlatformEvent::Insets(reading) => {
                    // Device breadcrumb: every pass, whole. Needed because
                    // EPX-RECALC prints the cutout only — the bars and IME
                    // bottom that lift the safe edge were invisible in
                    // logcat, and a hidden nav bar reported as 144 px went
                    // undiagnosed for a week (OnePlus, 2026-09-13). Passes
                    // are rare (rotation, keyboard), so the log stays quiet.
                    log::info!("INSETS-PASS {:?}", reading);
                    self.in_turn.insets = Some(*reading);
                }
                PlatformEvent::HardwareKey { code, meta, unicode } => {
                    if let Some((k, mods)) = android::keys::key_from_key_event(*code, *meta, *unicode) {
                        self.key(k, mods);
                        // A Tab just moved the caret MID-BATCH: arm the
                        // focus-move barrier NOW, or the IME pushes queued
                        // behind this key land in the new field.
                        self.sync_ime_focus();
                    }
                }
                _ => {}
            }
        }
        if self.gfx.is_none() && !self.gpu_refused {
            self.adopt_gpu_if_ready();
            // What waited for it.
            #[cfg(feature = "live")]
            self.take_live_news();
        }
        if self.gfx.is_none() {
            self.cpu.turns += 1;
        }
        if self.gfx.is_some() {
            self.redraw_gpu();
            if !self.more_windows.is_empty() {
                self.redraw_more_windows(self.last_dt);
            }
            #[cfg(target_os = "windows")]
            self.redraw_dragged_pane_window();
        } else if self.draws_on_cpu() && self.is_inside() {
            self.redraw_cpu_inside();
        } else if self.draws_on_cpu() {
            self.redraw_cpu(None);
        }
        // Idle at the frame's end: Android parks in the device's wait
        // until user activity; the desktop WAITS for an OS event instead
        // of pumping. One rule decides both (`Awake::may_sleep`). Scripted
        // runs (shots, a hook's fixture) keep the always-pumping loop.
        let now_secs: f64 = self.boot.elapsed().as_secs_f64();
        // Android: the keyboard's text comes through the IME, which ends
        // no park, so the loop stays awake while a field is being typed
        // in. A caret in a field of a page of the program counts too: the
        // loop must not park while the keyboard rises over that field. A
        // PC's keys are OS events, which end its wait.
        let is_typing: bool = cfg!(target_os = "android") && (self.keyboard_shown || self.ui.program.caret_holder().is_some());
        // The Android park runs ONLY while a window surface is alive.
        //
        // Needed because the OS hands a new surface over on the UI thread
        // and blocks it, with no timeout, until THIS loop adopts the window
        // (the glue's android_app_set_window): an engine parked between the
        // resume and that handover never polls, the UI thread never
        // returns, and the user sees a frozen screen, then "app isn't
        // responding". TurboDotActivity.surfaceCreated wakes the park too; this
        // gate covers every road to a surface, named there or not.
        //
        // A surface that cannot draw yet (a refused configure, a failed
        // acquire, none made) waits out `DrawRetry` instead: the loop sleeps
        // to its time (`control_flow_between_frames`), where a park would
        // hold the try back until the next touch. A paused activity gets no
        // redraw at all and its loop sleeps.
        let can_draw: bool = self.gfx.as_ref().is_some_and(|g| g.can_draw());
        // A page of the program still moves, lazy pictures are still on
        // the decode thread, or the hooks need frames: parked, they would
        // show only at the next touch.
        self.carry_out_asks();
        // A page waits for the device's answer on a PC: the stand-in
        // answers inside the ask, and no OS event comes to wake a waiting
        // loop for it. Android's answer wakes the park itself
        // (`IdleWait.noteSignalQueued`).
        // A dialog's answer wakes the loop itself (`DialogHost::wake`),
        // where the loop has a waker.
        let is_answer_due: bool = !cfg!(target_os = "android") && (self.ui.program.is_waiting_for_answer() || (!self.wake.has_a_loop() && self.ui.program.is_waiting_for_path()));
        // `rinko ask` waits for this program's answer, which comes a few frames
        // after what it asked for.
        #[cfg(feature = "live")]
        let is_answer_due: bool = is_answer_due || self.asks.is_answer_due();
        // A GPU that is still starting keeps the loop awake where
        // nothing wakes a waiting loop when its thread is done: a
        // scripted run, a loop with no waker (`gpu_thread_wakes_loop`).
        let is_gpu_starting: bool = self.gfx_rx.is_some();
        let is_woken_for_gpu: bool = self.is_woken_by_gpu_thread();
        let is_program_busy: bool = self.ui.is_program_busy() || self.is_more_window_moving || self.hooks.needs_frames(&self.ui.program) || self.is_earlier_run_pending || is_answer_due || (is_gpu_starting && !is_woken_for_gpu);
        // The state and the pages are asked last, by a loop that would
        // sleep: their word now, after every page's frame, where one may
        // have started work of the state's or of another page's
        // (`App::needs_frames`, `Page::needs_frames`).
        let may_sleep: bool = !is_program_busy && self.options.shot.is_none() && self.awake.may_sleep(now_secs, !self.in_turn.mouse_buttons.is_none(), is_typing) && !self.ui.program.needs_frames();
        if cfg!(target_os = "android") && can_draw && may_sleep {
            self.park();
        }
        // A loop with no GPU yet and no CPU frames has nothing to draw
        // with: whatever moves, it waits for the GPU's thread to wake it.
        // Not while a page waits for the device's answer, which the
        // loop's next turn brings.
        //
        // A PC waits in its idle wait. Android has none: its loop asks
        // for no next frame (below) and sleeps in winit's own wait for
        // the OS's next event, which still takes a new surface from
        // the OS; `park` would not, and is not used here.
        let has_nothing_to_draw_with: bool = is_gpu_starting && is_woken_for_gpu && !self.draws_on_cpu() && !is_answer_due;
        self.idle_wait = !cfg!(target_os = "android") && (may_sleep || has_nothing_to_draw_with);
        // A PC's wait does the state's idle work too: a piece now, the
        // next ones from `new_events`, `IDLE_PIECE_GAP` apart, until none
        // is left or an OS event ends the wait. Not while the GPU
        // starts: the state has not been told of a GPU yet.
        self.idle_piece_at = None;
        if self.idle_wait && !is_gpu_starting && self.draw_retry_at().is_none() && self.do_idle_piece() {
            self.idle_piece_at = Some(Instant::now() + IDLE_PIECE_GAP);
        }
        if !self.idle_wait && !has_nothing_to_draw_with && self.draw_retry_at().is_none() {
            self.ask_for_frame();
        }
    }

    /// Asks for a frame again when the loop turns without rest and the frame
    /// it asked for never came.
    ///
    /// Needed because Windows drops a window's ask for a paint when a menu of
    /// the window closes (a right click on the title bar, Alt+Space): the
    /// loop then turned without rest, a CPU core 100 % busy, and the window
    /// drew nothing more (seen 2026-12-20, with "Move" picked in that menu).
    /// Asked again, it draws within `FRAME_LOST_AFTER`.
    fn ask_again_for_a_lost_frame(&mut self, cause: StartCause) {
        let now: Instant = Instant::now();
        if is_frame_lost(cause, now.saturating_duration_since(self.redrawn_at)) && let Some(window) = &self.in_turn.window {
            log::info!("TURBODOT_FRAME no frame came for {:?}: asked again", now.saturating_duration_since(self.redrawn_at));
            window.request_redraw();
            self.redrawn_at = now;
        }
    }

    /// When a frame that could not draw is tried again, if one is pending:
    /// the loop sleeps until then instead of redrawing at once.
    fn draw_retry_at(&self) -> Option<Instant> {
        self.gfx.as_ref().and_then(|g| g.retry.at).or_else(|| self.cpu_frame_due_at())
    }

    /// When the next CPU frame may be drawn, while that is later than
    /// now and no GPU draws: the loop sleeps until then.
    ///
    /// Needed because nothing else paces a loop that draws on the CPU:
    /// without it the loop turns without rest, one CPU core busy, from
    /// the window's showing to the GPU's first frame.
    ///
    /// None for a loop that waits for the OS's next event, which wants
    /// no frame; while a GPU is starting whose thread does not wake the
    /// loop (`gpu_thread_wakes_loop`), whose end the loop must not sleep
    /// through; and while a page waits for the device's answer, which
    /// the loop's next turn brings.
    fn cpu_frame_due_at(&self) -> Option<Instant> {
        let is_gpu_end_unheard: bool = self.gfx_rx.is_some() && !self.is_woken_by_gpu_thread();
        let is_answer_due: bool = !cfg!(target_os = "android") && (self.ui.program.is_waiting_for_answer() || (!self.wake.has_a_loop() && self.ui.program.is_waiting_for_path()));
        if self.gfx.is_some() || !self.draws_on_cpu() || self.idle_wait || is_gpu_end_unheard || is_answer_due {
            return None;
        }
        self.cpu.last_at.map(|at| at + CPU_FRAME_GAP).filter(|due| *due > Instant::now())
    }
}

/// How long a waiting loop rests between two pieces of the state's idle
/// work (`App::idle_work`).
///
/// Needed so the work takes a small share of one CPU core, and a touch
/// that comes meanwhile waits a piece at most.
const IDLE_PIECE_GAP: Duration = Duration::from_millis(5);

fn rgb_of(color: wgpu::Color) -> [u8; 3] {
    [color.r, color.g, color.b].map(|part: f64| (part.clamp(0.0, 1.0) * 255.0).round() as u8)
}

/// How long a loop that turns without rest waits for the frame it asked for
/// before it asks again (`Loop::ask_again_for_a_lost_frame`).
///
/// Far over a slow frame's time: an ask too early only costs a frame.
const FRAME_LOST_AFTER: Duration = Duration::from_millis(100);

/// Whether a loop asks again for a frame it asked for: it turns without rest
/// (`ControlFlow::Poll`, which it takes only with a frame asked for), and no
/// frame came for longer than `FRAME_LOST_AFTER`.
fn is_frame_lost(cause: StartCause, since_last_frame: Duration) -> bool {
    matches!(cause, StartCause::Poll) && since_last_frame > FRAME_LOST_AFTER
}

/// How long frames keep coming after an input, with nothing moving.
///
/// Needed because what an input changes may show a frame later (an event
/// still queued, an answer on its way from another thread).
const FRAMES_AFTER_INPUT_SECS: f64 = 0.05;

/// How long frames keep coming after the screen changed: a turn's new
/// layout settles over several frames (the insets come after the size).
const FRAMES_AFTER_SCREEN_CHANGE_SECS: f64 = 1.0;

/// How long frames keep coming after the app was sent away or came back:
/// the OS hands the new surface and its insets over the next seconds.
const FRAMES_AFTER_PAUSE_OR_RESUME_SECS: f64 = 3.0;

/// Name of the file the program's pages are kept in while the app is
/// away, in the device's data folder (`Device::data_dir`): JSON, a few
/// KB (`SavedPages`).
const SAVED_PAGES_FILE: &str = "saved_pages.json";

/// What keeps frames coming while nothing on screen moves: the fingers
/// that are down, and a time frames keep coming until.
///
/// Needed so every app sleeps by one rule with no code of its own: the
/// loop draws no frame while nothing can change, and never stops under a
/// finger. What only the app knows it adds itself: its state's, its
/// pages' and its hooks' `needs_frames`.
#[derive(Default)]
struct Awake {
    /// Fingers down, a bit each. A finger numbered 32 or more shares bit
    /// 31: that risks a bit cleared early, never one that stays set.
    fingers_down: u32,
    /// Clock time (seconds since the loop started) frames keep coming
    /// until.
    frames_until_secs: f64,
}

impl Awake {
    /// Counts a sample of a finger: down at its press, up at its lift or
    /// cancel. The mouse is not counted here: the loop keeps its buttons.
    fn note_finger(&mut self, phase: Phase, finger: u64) {
        if finger == MOUSE_ID {
            return;
        }
        let bit: u32 = 1 << finger.min(31);
        match phase {
            Phase::Down => self.fingers_down |= bit,
            Phase::Up | Phase::Cancel => self.fingers_down &= !bit,
            Phase::Move => {}
        }
    }

    /// Forgets every finger: the app is sent away, and no lift comes for
    /// a finger that is down.
    fn drop_fingers(&mut self) {
        self.fingers_down = 0;
    }

    /// Keeps frames coming until `secs` after `now_secs`, unless they
    /// already come longer.
    fn keep_frames(&mut self, now_secs: f64, secs: f64) {
        self.frames_until_secs = self.frames_until_secs.max(now_secs + secs);
    }

    /// Whether the loop may sleep at `now_secs`: no finger and no mouse
    /// button is down, nobody types, and the time frames keep coming
    /// until is over. The caller adds what the program and the hooks say.
    fn may_sleep(&self, now_secs: f64, is_mouse_down: bool, is_typing: bool) -> bool {
        self.fingers_down == 0 && !is_mouse_down && !is_typing && now_secs >= self.frames_until_secs
    }
}

/// The samples from a first finger's down until every finger is up.
///
/// Needed for one log line a run (`TURBODOT_INPUT touch run`): how many
/// samples the pages got and how long the run took by the samples' own
/// times. On a phone it shows whether every sample the screen took came
/// through (a fast swipe has far more samples than frames) and whether
/// the times are the screen's.
#[derive(Default)]
struct TouchRun {
    fingers_down: u32,
    sample_count: u32,
    first_time_secs: f64,
}

impl TouchRun {
    fn note(&mut self, sample: &PlatformTouch) {
        if self.fingers_down == 0 && sample.phase != Phase::Down {
            return; // a sample of no run: its down came before the app took touches
        }
        if self.fingers_down == 0 {
            self.sample_count = 0;
            self.first_time_secs = sample.time_secs;
        }
        self.sample_count += 1;
        match sample.phase {
            Phase::Down => self.fingers_down += 1,
            Phase::Up | Phase::Cancel => self.fingers_down -= 1,
            Phase::Move => {}
        }
        if self.fingers_down == 0 {
            log::info!("TURBODOT_INPUT touch run: {} samples in {:.1} ms", self.sample_count, (sample.time_secs - self.first_time_secs) * 1000.0);
        }
    }
}

/// What wakes `event_loop` from any thread (`Waker`).
fn wakes(event_loop: &EventLoop<()>) -> impl Fn() + Send + Sync + 'static {
    let loop_of_window = event_loop.create_proxy();
    // An error: the loop has ended.
    move || _ = loop_of_window.send_event(())
}

/// Whether the GPU's thread wakes the loop when it is done.
///
/// Needed because a loop that the thread does not wake has to turn
/// without rest until the GPU is there, to look for it.
///
/// A loop with a waker (`Loop::run`) is woken, on every system. A
/// scripted run (`--shot`) is not: it always turns. A loop with no
/// waker cannot be.
fn gpu_thread_wakes_loop(has_waker: bool, is_scripted_run: bool) -> bool {
    has_waker && !is_scripted_run
}

/// Whether a resize step draws its frame before the step is over, ahead
/// of the redraw request that follows it.
///
/// Needed on Windows, where a window dragged by an edge shows, until the
/// next frame, its last frame at the old size and the window's color in
/// the strip it grew by: drawn inside the step, the next frame is there
/// sooner (0.2 ms in a measured drag, and the strip showed less to the
/// eye).
///
/// Not before the GPU's first frame: a start's frames keep their own
/// order. Not on other systems: not seen there.
fn draws_inside_resize_step(is_windows: bool, gpu_frames_drawn: u64) -> bool {
    is_windows && gpu_frames_drawn > 0
}

/// Picks the event loop's control flow for the time between two frames.
///
/// Needed because winit's Android loop delivers no redraw while the
/// activity is paused, and under `ControlFlow::Poll` it then polls with a
/// zero timeout for as long as the app stays in the background: the main
/// thread kept a CPU core 100 % busy with the app off screen — a warm
/// phone and a draining battery (OnePlus A0001, 499 of 500 CPU ticks in
/// 5 s). Under `Wait` the loop sleeps until
/// Android sends a lifecycle or window command, a new surface included.
///
/// `Wait` does NOT slow an Android frame: every `Loop::redraw` ends in
/// `request_redraw`, and winit polls without waiting while a redraw is
/// pending and the activity runs.
///
/// `wake_at` (`Loop::wake_at`): a frame that could not draw is tried
/// again then (`DrawRetry`), where `Loop::redraw` skips its
/// `request_redraw` and `new_events` asks for the redraw at that time;
/// or a PC's waiting loop does the state's next piece of idle work then.
///
/// Returns `WaitUntil` for a time to wake at, `Wait` on Android and for
/// a desktop idle wait, `Poll` otherwise.
fn control_flow_between_frames(on_android: bool, idle_wait: bool, wake_at: Option<Instant>) -> ControlFlow {
    if let Some(at) = wake_at {
        ControlFlow::WaitUntil(at)
    } else if on_android || idle_wait {
        ControlFlow::Wait
    } else {
        ControlFlow::Poll
    }
}

/// Keeps wgpu's GL context current on this thread from a frame's acquire
/// until the guard drops after present: wgpu-hal's `hold_current`, which
/// only turbodot-wgpu (wgpu with TurboDot's GL changes) has.
///
/// Needed because wgpu's GL backend makes the context current and releases
/// it around every call, EGL flushes at every release, and on the OnePlus
/// A0001 that was two GPU jobs a call, about 7 calls a frame.
///
/// Holds nothing on Vulkan, and nothing while any pipeline build thread
/// runs (`crate::build_threads`): such a thread needs the context for
/// every pipeline, and a frame waiting for it would wait forever. A thread
/// started inside a held frame is covered by its waiter letting go first.
struct GlFrameHold {
    device: wgpu::Device,
    held: bool,
}

impl GlFrameHold {
    fn begin(device: &wgpu::Device) -> GlFrameHold {
        let held: bool = !crate::build_threads::any_running() && hold_gl_context(device);
        GlFrameHold { device: device.clone(), held }
    }
}

impl Drop for GlFrameHold {
    fn drop(&mut self) {
        if self.held {
            crate::build_threads::let_go_of_frame_hold(&self.device);
        }
    }
}

/// Makes wgpu's GL context current until it is let go of
/// (`build_threads::let_go_of_frame_hold`).
///
/// Needed so `GlFrameHold` names wgpu's GL backend only where wgpu builds
/// one: on Apple's systems it does not, and the name does not compile.
///
/// Returns false on Vulkan, and when the context would not hold.
#[cfg(any(windows, target_os = "android", target_os = "linux"))]
fn hold_gl_context(device: &wgpu::Device) -> bool {
    // SAFETY: only the hal device's context is read; nothing is created or
    // destroyed through it.
    unsafe { device.as_hal::<wgpu::hal::api::Gles>() }.is_some_and(|hal| hal.context().hold_current())
}

/// Holds nothing: wgpu has no GL backend here (Apple, the web), so no
/// frame has a context to hold.
#[cfg(not(any(windows, target_os = "android", target_os = "linux")))]
fn hold_gl_context(_device: &wgpu::Device) -> bool {
    false
}

/// Copies the presented frame into a mapped-readable buffer (rows padded
/// to wgpu's alignment).
fn copy_frame_to_buffer(device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, texture: &wgpu::Texture, width: u32, height: u32) -> wgpu::Buffer {
    let bytes_per_row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let staging = device.create_buffer(&wgpu::BufferDescriptor { label: Some("shot"), size: (bytes_per_row * height) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &staging, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(bytes_per_row), rows_per_image: None } },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
    staging
}

/// Waits for the copy and writes the frame as an RGBA PNG (BGRA surfaces
/// are swapped on the way).
fn save_frame(device: &wgpu::Device, staging: &wgpu::Buffer, width: u32, height: u32, format: wgpu::TextureFormat, out: &std::path::Path) {
    let bytes_per_row = (width * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let slice = staging.slice(..);
    let (tx, rx) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    crate::gpu_wait::wait_for_gpu(device, "save_frame");
    rx.recv().expect("map callback").expect("map");
    let data = slice.get_mapped_range().expect("mapped range");
    let bgra = matches!(format, wgpu::TextureFormat::Bgra8Unorm | wgpu::TextureFormat::Bgra8UnormSrgb);
    let mut pixels: Vec<u8> = Vec::with_capacity((width * height * 4) as usize);
    // One copy per row out of the mapped buffer (lint crates/lint/tests/mapped_buffer_reads.rs).
    let mut row: Vec<u8> = vec![0; (width * 4) as usize];
    for y in 0..height {
        row.copy_from_slice(&data[(y * bytes_per_row) as usize..(y * bytes_per_row + width * 4) as usize]);
        for px in row.as_chunks::<4>().0 {
            if bgra {
                pixels.extend_from_slice(&[px[2], px[1], px[0], 255]);
            } else {
                pixels.extend_from_slice(&[px[0], px[1], px[2], 255]);
            }
        }
    }
    drop(data);
    staging.unmap();
    if let Some(dir) = out.parent() {
        let _ = std::fs::create_dir_all(dir);
    }
    match image::save_buffer(out, &pixels, width, height, image::ColorType::Rgba8) {
        Ok(()) => log::info!("TURBODOT_SHOT {} {}x{}", out.display(), width, height),
        Err(e) => log::error!("TURBODOT_SHOT {}: {e}", out.display()),
    }
}

/// Gives a PC's window the icon inside its program (as
/// `turbodot::build::windows_program` puts it there): a small picture for
/// the title bar, a big one for Alt+Tab, each at `scale`, the window's
/// screen scale. Called when the window is made, and again when it moves
/// to a screen of another scale.
///
/// Needed because winit's window class has no icon, so a window shows
/// Windows' blank program icon even when its program has one; and
/// because Windows stretches a picture loaded for another scale, which
/// blurs.
///
/// A program with no icon: each load fails and the window keeps the blank
/// one.
#[cfg(target_os = "windows")]
fn set_icon_from_program(window: &Window, scale: f64) {
    use winit::platform::windows::{IconExtWindows, WindowExtWindows};
    use winit::window::Icon;
    // Windows' own sizes at 100 %: 16 for a small icon, 32 for a big one.
    let side = |at_100: f64| -> u32 { (at_100 * scale).round() as u32 };
    let load = |at_100: f64| Icon::from_resource(crate::build::ICON_GROUP, Some(PhysicalSize::new(side(at_100), side(at_100))));
    if let Ok(small) = load(16.0) {
        window.set_window_icon(Some(small));
    }
    if let Ok(big) = load(32.0) {
        window.set_taskbar_icon(Some(big));
    }
}

impl<A: App, H: Hooks<A>> Loop<A, H> {
    /// Gives new window `window`, whose turn it is, what every window of the
    /// program gets before it is shown: its page's title bar in place of the
    /// system's, its reader, the program's color.
    ///
    /// Needed as the ONE place for the first window and every later one,
    /// because the title bar's procedure hands messages on to one procedure
    /// for every window (`title_bar/on_windows.rs`, `PROC_BEFORE`): each
    /// window must get its procedures in the same order. A second window
    /// that got its reader first ended the program on Windows: the first
    /// window's two procedures called each other without end.
    ///
    /// The order: title bar first; reader before `window_color::fill`
    /// (`WindowReader::new` says why); the fill before the window is shown,
    /// since Windows erases a window as it shows it.
    ///
    /// WARNING: call before the window is shown, and before it is measured:
    /// without Windows' title bar its inside keeps its size, and its outside
    /// is lower.
    fn set_up_new_window_in_turn(&mut self, event_loop: &ActiveEventLoop, window: &Window) {
        // The first window of a program that was inside another one: its
        // pages' own buttons are gone already (`resumed`). A later window's
        // pages are new.
        let are_buttons_gone: bool = self.more_in_turn.is_none() && self.outer.is_some();
        if are_buttons_gone || !(self.ui.program.has_title_bar() && title_bar::take_title_bar_off(window)) {
            self.ui.program.keep_systems_title_bar();
        }
        if self.options.shot.is_none() {
            self.in_turn.reader = WindowReader::new(event_loop, window, self.wake.clone());
        }
        window_color::fill(window, self.color_with_no_frame());
    }

    /// Makes the program's window and shows it: with its first picture, drawn
    /// on the CPU, or with the program's color.
    fn open_window(&mut self, event_loop: &ActiveEventLoop) {
        // Made hidden, shown below once it has its size. Needed on
        // Windows, where a window made shown is on screen at a size
        // Windows picks before it gets the size asked for here: a
        // start showed a big window, then a smaller one in its place.
        let mut attrs = Window::default_attributes().with_title(self.options.title.as_str()).with_visible(false);
        if let Some(shot) = &self.options.shot {
            attrs = attrs.with_inner_size(PhysicalSize::new(shot.size.w, shot.size.h)).with_resizable(false);
        } else if let Some(size) = self.options.window_size {
            attrs = attrs.with_inner_size(LogicalSize::new(size.w.0 as f64, size.h.0 as f64));
        }
        #[cfg(not(target_os = "android"))]
        if self.options.remembers_window && self.options.hears_earlier_runs && self.options.shot.is_none() {
            let mut place = crate::window_place::KeptWindowPlace::read(&self.device.data_dir());
            attrs = place.apply(attrs, event_loop);
            self.in_turn.window_place = Some(place);
        }
        let window = Arc::new(event_loop.create_window(attrs).expect("window"));
        #[cfg(not(target_os = "android"))]
        if let Some(place) = &self.in_turn.window_place {
            place.settle(&window);
        }
        // Before the window is measured: its inside keeps its size.
        self.set_up_new_window_in_turn(event_loop, &window);
        #[cfg(target_os = "windows")]
        {
            self.opens_maximized = self.in_turn.window_place.as_ref().is_some_and(|place| place.is_maximized());
        }
        #[cfg(target_os = "windows")]
        set_icon_from_program(&window, window.scale_factor());
        self.in_turn.window = Some(window.clone());
        self.is_window_new = true;
        // The first frame, drawn on the CPU before the window is
        // shown: Windows copies it in as it shows the window.
        if self.draws_on_cpu() && self.gfx.is_none() {
            #[cfg(target_os = "windows")]
            let maximized: Option<PhysicalSize<u32>> = if self.opens_maximized { crate::window_place::maximized_size(&window) } else { None };
            #[cfg(not(target_os = "windows"))]
            let maximized: Option<PhysicalSize<u32>> = None;
            self.redraw_cpu(Some(maximized.unwrap_or_else(|| window.inner_size())));
        }
        // Off the screen until its picture or its color is in it:
        // Windows erases a window 20 ms after it puts it on screen.
        #[cfg(target_os = "windows")]
        let is_cloaked: bool = window_color::cloak(&window);
        #[cfg(target_os = "windows")]
        if self.opens_maximized {
            crate::window_place::show_maximized(&window);
        }
        window.set_visible(true);
        self.opens_maximized = false;
        #[cfg(target_os = "windows")]
        {
            if let (Some(picture), Some(renderer)) = (window_color::first_picture_is_shown(), self.cpu.renderer.as_mut()) {
                renderer.keep_picture(picture);
            }
            if is_cloaked {
                let on_screen_at: Instant = window_color::uncloak(&window);
                log::info!("TURBODOT_BOOT on screen at {} ms", on_screen_at.duration_since(self.boot).as_millis());
            }
            // An update started this program in place of the one before, whose
            // window has closed: Windows would open this one behind the window
            // of another program.
            #[cfg(feature = "updates")]
            if crate::updates::was_restarted_for_update() {
                window.focus_window();
            }
        }
        // Dead keys / IME composition reach the pages as commits.
        window.set_ime_allowed(true);
        log::info!("TURBODOT_BOOT window at {} ms", self.boot.elapsed().as_millis());
    }
}

impl<A: App, H: Hooks<A>> Loop<A, H> {
    /// A key, the keyboard's text or the mouse of the window whose turn it
    /// is: the same for every window of the program.
    fn key_or_mouse_event(&mut self, event: WindowEvent) {
        match event {
            WindowEvent::KeyboardInput { event, is_synthetic, .. } => {
                if self.in_turn.keys_from_elsewhere.is_press_here(event.physical_key, event.state, is_synthetic, event.repeat) {
                    self.key_down(event.logical_key.clone(), event.repeat);
                }
            }
            WindowEvent::ModifiersChanged(m) => self.set_mods(Mods { shift: m.state().shift_key(), ctrl: m.state().control_key(), alt: m.state().alt_key() }),
            WindowEvent::Ime(ime) => self.input_method(ime),
            // A held cursor has no place: its moves come from the device
            // (`device_event`).
            WindowEvent::CursorMoved { .. } if self.in_turn.is_cursor_held => {}
            WindowEvent::CursorMoved { position, .. } => self.mouse_moved_to(PointPx::new(position.x as f32, position.y as f32)),
            WindowEvent::CursorLeft { .. } => self.mouse_left(),
            WindowEvent::MouseWheel { delta, .. } => {
                let (sideways, notches): (f32, f32) = wheel_notches(delta, self.px_per_epx());
                self.wheel_turned(sideways, notches);
            }
            // Two fingers on a Mac's touchpad. Windows says it as Ctrl and the
            // wheel.
            WindowEvent::PinchGesture { delta, .. } if delta.is_finite() => self.pinched(1.0 + delta as f32),
            WindowEvent::MouseInput { state, button: button @ (MouseButton::Left | MouseButton::Right | MouseButton::Middle), .. } => {
                let button: Buttons = match button {
                    MouseButton::Right => Buttons::SECONDARY,
                    MouseButton::Middle => Buttons::MIDDLE,
                    _ => Buttons::PRIMARY,
                };
                self.mouse_button_at(button, state == ElementState::Pressed, self.in_turn.cursor);
            }
            // The mouse's own back button: the back request, as Escape is.
            WindowEvent::MouseInput { state: ElementState::Pressed, button: MouseButton::Back, .. } => self.back_key(),
            _ => {}
        }
    }

    /// The first window, also while another one has the turn.
    fn first_window(&self) -> Option<&Arc<Window>> {
        match self.more_in_turn {
            Some(at) => self.more_windows[at].first_window(),
            None => self.in_turn.window.as_ref(),
        }
    }
}

impl<A: App, H: Hooks<A>> ApplicationHandler for Loop<A, H> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.is_inside() {
            self.ui.program.keep_systems_title_bar();
            event_loop.set_control_flow(control_flow_between_frames(cfg!(target_os = "android"), true, None));
            self.ask_for_frame();
            return;
        }
        let first = self.in_turn.window.is_none();
        if first {
            self.open_window(event_loop);
        }
        let window = self.in_turn.window.clone().expect("window");
        event_loop.set_control_flow(control_flow_between_frames(cfg!(target_os = "android"), false, None));
        self.is_suspended = false;

        if first {
            self.start_gpu(window.clone());
        } else if let Some(gfx) = self.gfx.as_mut() {
            // Android resume after suspend: the surface is new, the device
            // and the app's GPU work stay.
            gfx.replace_surface(window.clone());
        }
        if !first {
            self.stamp_clock();
            self.ui.program.resumed();
            self.carry_out_asks();
            // The new surface and its insets come over the next frames.
            self.keep_frames_for(FRAMES_AFTER_PAUSE_OR_RESUME_SECS);
            // A photo shared while the app was in the background; the
            // start's own waits for the second frame.
            if self.options.hears_earlier_runs && !self.is_earlier_run_pending {
                self.hand_shared_image();
            }
        }
        log::info!("TURBODOT_BOOT resumed at {} ms", self.boot.elapsed().as_millis());
        window.request_redraw();
    }

    fn suspended(&mut self, event_loop: &ActiveEventLoop) {
        // What must survive is saved before the OS may end the process:
        // by the program's pages and state, then the pages themselves.
        self.stamp_clock();
        self.ui.program.paused();
        self.save_pages();
        self.carry_out_asks();
        // No lift comes for a finger that is down now: one still counted
        // would keep the loop awake for good.
        self.awake.drop_fingers();
        self.in_turn.mouse_buttons = Buttons::NONE;
        self.keep_frames_for(FRAMES_AFTER_PAUSE_OR_RESUME_SECS);
        self.is_suspended = true;
        match self.gfx.as_mut() {
            Some(gfx) => {
                // The window is gone: its surface goes with it, and so do
                // the swapchain's full-screen buffers (36–54 MB on an
                // S24-class screen) that made the background app a likelier
                // kill, and a depth buffer of the same size. `resumed`
                // attaches a new surface; the next frame makes the depth.
                gfx.core.surface = None;
                gfx.depth = None;
                gfx.retry.reset();
            }
            None => self.is_gpu_surface_stale = true,
        }
        // A try that was pending would keep waking the loop in the
        // background, where no redraw comes to use it.
        event_loop.set_control_flow(control_flow_between_frames(cfg!(target_os = "android"), false, None));
        log::info!("TURBODOT_BOOT suspended");
    }

    /// A wake from another thread (`Cx::waker`): one frame, in which the
    /// hooks take what woke them (a saved page file, say).
    fn user_event(&mut self, event_loop: &ActiveEventLoop, _event: ()) {
        self.hear_outer(event_loop);
        let is_frame_due: bool = self.is_woken.swap(false, Ordering::Relaxed);
        // Here too: a window that is minimized gets no frame.
        #[cfg(feature = "live")]
        let is_frame_due: bool = self.take_live_news() || is_frame_due;
        if is_frame_due {
            self.ask_for_frame();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        self.draw_inside_if_due(event_loop);
        self.carry_out_windows_asks(event_loop);
    }

    fn new_events(&mut self, event_loop: &ActiveEventLoop, cause: StartCause) {
        self.ask_again_for_a_lost_frame(cause);
        if !matches!(cause, StartCause::ResumeTimeReached { .. }) {
            return;
        }
        // A waiting PC's loop: a piece of the state's idle work, and the
        // wait goes on with no frame drawn.
        if self.wait_time_reached() {
            event_loop.set_control_flow(control_flow_between_frames(cfg!(target_os = "android"), self.idle_wait, self.wake_at()));
            return;
        }
        // A `DrawRetry`'s time came: the frame tries again. The loop falls
        // back to its plain control flow first, so a redraw Android does not
        // deliver cannot leave it waking at a time already past.
        event_loop.set_control_flow(control_flow_between_frames(cfg!(target_os = "android"), self.idle_wait, None));
        self.ask_for_frame();
    }

    fn memory_warning(&mut self, _event_loop: &ActiveEventLoop) {
        // Ignored on purpose. The Android glue turns EVERY
        // onTrimMemory level into this one event, including the "UI
        // hidden" notice of every stop, so answering it freed the parked
        // effects catalog on each background trip. TurboDotActivity forwards
        // the level itself (`PlatformEvent::TrimMemory`, in `redraw`'s
        // pump) and that arm is the only one that frees anything.
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        if let Some(at) = self.more_window_at(id) {
            self.more_window_event(at, event);
            self.carry_out_windows_asks(event_loop);
            return;
        }
        // The last words of a window that was closed as the program went back
        // inside another one.
        if self.in_turn.window.as_ref().is_some_and(|window| window.id() != id) || self.is_inside() {
            return;
        }
        if let (Some(reader), Some(window)) = (&mut self.in_turn.reader, &self.in_turn.window) {
            reader.window_event(window, &event);
        }
        // An input of this event carries this moment's time.
        self.stamp_clock();
        if let WindowEvent::Touch(t) = &event && t.phase == TouchPhase::Started && !self.takes_touch_from_device {
            log::info!("TURBODOT_INPUT touch down at {:?} gfx={}", t.location, self.gfx.is_some());
        }
        // A key after a tap: the tap's samples first.
        if matches!(event, WindowEvent::KeyboardInput { .. } | WindowEvent::Ime(_)) {
            self.hand_device_touch_samples();
        }
        // An OS event while the loop waits (desktop idle): the next frame
        // draws it, and the state's idle work stops until the loop waits
        // again.
        if self.idle_wait && !matches!(event, WindowEvent::RedrawRequested) {
            self.idle_piece_at = None;
            if let Some(window) = &self.in_turn.window {
                window.request_redraw();
            }
        }
        match event {
            WindowEvent::CloseRequested => {
                if self.close_asked() {
                    event_loop.exit();
                }
            }
            WindowEvent::Focused(is_focused) => self.set_focused(is_focused),
            WindowEvent::Resized(size) => {
                if let Some(gfx) = self.gfx.as_mut() {
                    gfx.core.config.width = size.width.max(1);
                    gfx.core.config.height = size.height.max(1);
                    if let Some(surface) = gfx.core.surface.as_ref() {
                        gfx.needs_configure = !configure_surface(&gfx.core.device, surface, &gfx.core.config);
                    }
                }
                self.note_window_place();
                if draws_inside_resize_step(cfg!(target_os = "windows"), self.frames_drawn) {
                    self.redraw();
                }
            }
            WindowEvent::Moved(_) => self.note_window_place(),
            #[cfg(target_os = "windows")]
            WindowEvent::ScaleFactorChanged { scale_factor, .. } => {
                if let Some(window) = &self.in_turn.window {
                    set_icon_from_program(window, scale_factor);
                }
            }
            WindowEvent::DroppedFile(file) => {
                self.in_turn.dropped_files.push(file);
                if let Some(window) = &self.in_turn.window {
                    window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => {
                self.hand_dropped_files();
                self.redraw();
                self.redrawn_at = Instant::now();
                self.hold_or_free_the_cursor();
                self.show_the_mouse_cursor();
                self.tell_where_letters_are_composed();
                if self.exit_requested {
                    self.keep_window_place();
                    event_loop.exit();
                }
                event_loop.set_control_flow(control_flow_between_frames(cfg!(target_os = "android"), self.idle_wait, self.wake_at()));
            }
            // On Android the device's log has every sample of this
            // event and more (`hand_device_touch_samples`): winit's one
            // place per event is not read, or a page would get it twice.
            WindowEvent::Touch(_) if self.takes_touch_from_device => {}
            WindowEvent::Touch(touch) => match touch.phase {
                TouchPhase::Started => self.touch_from_winit(Phase::Down, PointPx::new(touch.location.x as f32, touch.location.y as f32), touch.id),
                TouchPhase::Moved => self.touch_from_winit(Phase::Move, PointPx::new(touch.location.x as f32, touch.location.y as f32), touch.id),
                TouchPhase::Ended => self.touch_from_winit(Phase::Up, PointPx::new(touch.location.x as f32, touch.location.y as f32), touch.id),
                TouchPhase::Cancelled => self.touch_from_winit(Phase::Cancel, PointPx::new(touch.location.x as f32, touch.location.y as f32), touch.id),
            },
            event => self.key_or_mouse_event(event),
        }
        self.carry_out_windows_asks(event_loop);
    }

    /// What the mouse itself reported: its move in its own counts, before
    /// the system speeds a cursor up. Read only while the cursor is held
    /// for a Surface that has the mouse; a free mouse comes as
    /// `CursorMoved`.
    fn device_event(&mut self, _event_loop: &ActiveEventLoop, _id: DeviceId, event: DeviceEvent) {
        let (true, DeviceEvent::MouseMotion { delta }) = (self.in_turn.is_cursor_held, event) else { return };
        self.stamp_clock();
        self.held_mouse_moved(delta.0 as f32, delta.1 as f32);
        // A move while the loop waits (desktop idle): the next frame draws it.
        if self.idle_wait {
            self.idle_piece_at = None;
            if let Some(window) = &self.in_turn.window {
                window.request_redraw();
            }
        }
    }
}

/// The keys that went down in another window and are held still as this one
/// gets the keyboard: the Esc that closed a dialog of the OS.
///
/// Needed because such a key is not for this window, and it hears it all the
/// same: winit reports each held key as pressed when the keyboard comes, and
/// Windows repeats it while it stays down. The Esc that closed a folder dialog
/// went back a page too.
#[derive(Default)]
struct KeysFromElsewhere(Vec<winit::keyboard::PhysicalKey>);

impl KeysFromElsewhere {
    /// Takes in one key event of the window. `is_synthetic`: winit made it up
    /// from what is held; `is_repeat`: the OS says a held key again.
    ///
    /// Returns whether it is a press for this window.
    fn is_press_here(&mut self, key: winit::keyboard::PhysicalKey, state: ElementState, is_synthetic: bool, is_repeat: bool) -> bool {
        let held: Option<usize> = self.0.iter().position(|held| *held == key);
        if state == ElementState::Pressed && (is_synthetic || (is_repeat && held.is_some())) {
            if held.is_none() {
                self.0.push(key);
            }
            return false;
        }
        // Released, or pressed anew with its release unheard.
        if let Some(at) = held {
            self.0.swap_remove(at);
        }
        state == ElementState::Pressed
    }
}

/// gogo's word for one of winit's named keys a page's field reads: the
/// arrows, Home and End, the page keys, Enter, Backspace, Delete, Space
/// as a character, and Tab, which Shift turns into its way back.
///
/// Needed so every key a page hears is in gogo's words; the loop takes the
/// keys gogo has no word for itself (Escape and the back keys go back).
///
/// Returns None for a key gogo has no word for.
fn gogo_key(key: winit::keyboard::NamedKey, mods: Mods) -> Option<gogo_ui::Key> {
    use winit::keyboard::NamedKey;
    match key {
        NamedKey::Backspace => Some(gogo_ui::Key::Backspace),
        NamedKey::Delete => Some(gogo_ui::Key::Delete),
        NamedKey::ArrowLeft => Some(gogo_ui::Key::Left),
        NamedKey::ArrowRight => Some(gogo_ui::Key::Right),
        NamedKey::Home => Some(gogo_ui::Key::Home),
        NamedKey::End => Some(gogo_ui::Key::End),
        NamedKey::Enter => Some(gogo_ui::Key::Enter),
        NamedKey::Space => Some(gogo_ui::Key::Char(' ')),
        NamedKey::ArrowUp => Some(gogo_ui::Key::Up),
        NamedKey::ArrowDown => Some(gogo_ui::Key::Down),
        NamedKey::PageUp => Some(gogo_ui::Key::PageUp),
        NamedKey::PageDown => Some(gogo_ui::Key::PageDown),
        NamedKey::Tab => Some(if mods.shift { gogo_ui::Key::TabBack } else { gogo_ui::Key::Tab }),
        _ => None,
    }
}

/// The letter of the key that gave `ch`. With Ctrl held Windows gives the
/// control character (Ctrl+C is `\u{3}`): folded back to the letter, so one
/// match handles both spellings.
fn letter_of(ch: char, mods: Mods) -> char {
    if mods.ctrl && (1..=26).contains(&(ch as u32)) { char::from(b'a' + ch as u8 - 1) } else { ch }
}

/// A key only a Surface that hears every key has a use for, and a `Menu`
/// (`keys=F2`, the menu key).
fn key_no_control_takes(key: winit::keyboard::NamedKey) -> Option<gogo_ui::Key> {
    use winit::keyboard::NamedKey as N;
    const F_KEYS: [N; 12] = [N::F1, N::F2, N::F3, N::F4, N::F5, N::F6, N::F7, N::F8, N::F9, N::F10, N::F11, N::F12];
    match key {
        N::Escape => Some(gogo_ui::Key::Escape),
        N::Insert => Some(gogo_ui::Key::Insert),
        N::ContextMenu => Some(gogo_ui::Key::Menu),
        _ => F_KEYS.iter().position(|f| *f == key).map(|at| gogo_ui::Key::F(at as u8 + 1)),
    }
}

/// The time and heap allocations since `start`, when the allocation
/// counter read `allocations_at`: one part of a frame (`FramePart`).
fn part_since(start: Instant, allocations_at: u64) -> FramePart {
    FramePart { ms: start.elapsed().as_secs_f32() * 1000.0, allocations: alloc_count::allocations() - allocations_at }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::screen::UiScale;

    /// The loop's test page (`tests/loop_page/loop_test_page.gogo`): a
    /// field, a lazy picture and an arrangement.
    ///
    /// Built into a checked-in file because the crate has no build script;
    /// `tests/loop_page.rs` fails when that file is out of date.
    #[allow(dead_code, unused_imports, clippy::all)]
    pub mod ui {
        include!("../tests/loop_page/built.rs");
    }

    /// Window size of the tests that frame a program, px.
    pub(super) const SIZE_PX: WholeSizePx = WholeSizePx::new(720, 1600);

    /// A program that shows the loop's test page, with no app state.
    pub(crate) fn test_program() -> Program<()> {
        Program::new(&ui::BUILT, (), crate::FileOnlyPage::new(&ui::loop_test_page::PAGE)).expect("the test page can be shown")
    }

    /// The loop of a live program, for the tests of `crate::live`. The ones
    /// below reach into it for them.
    #[cfg(feature = "live")]
    pub(crate) fn live_loop(program: Program<crate::live::LiveApp>, hooks: crate::live::LiveHooks) -> Loop<crate::live::LiveApp, crate::live::LiveHooks> {
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        Loop::new(Arc::new(CountsBackground::default()), options, program, hooks)
    }

    #[cfg(feature = "live")]
    pub(crate) fn parts_of<A: App, H: Hooks<A>>(app: &mut Loop<A, H>) -> (&mut Program<A>, &mut H) {
        (&mut app.ui.program, &mut app.hooks)
    }

    /// The loop hears what `asks` hands it, in place of Rinko. It waits for no
    /// GPU: until one is there it looks at the asks twice a frame.
    #[cfg(feature = "live")]
    pub(crate) fn hand_asks<A: App, H: Hooks<A>>(app: &mut Loop<A, H>, asks: crate::live::ask::Asks) {
        (app.asks, app.gpu_refused) = (asks, true);
    }

    /// What the loop does when Rinko wakes it. Whether it draws a frame after.
    #[cfg(feature = "live")]
    pub(crate) fn take_live_news<A: App, H: Hooks<A>>(app: &mut Loop<A, H>) -> bool {
        app.take_live_news()
    }

    #[cfg(feature = "live")]
    pub(crate) fn press_key<A: App, H: Hooks<A>>(app: &mut Loop<A, H>, key: gogo_ui::Key) {
        app.key(key, Mods::NONE);
    }

    /// What `hooks` build at a GPU's start, on this thread. `None`, and a line
    /// that says so: there is no GPU here.
    #[cfg(feature = "live")]
    pub(crate) fn gpu_parts<G: GpuStartHooks>(hooks: &mut G) -> Option<G::Parts> {
        let opts = GpuBoot { shot: false, known_bad_driver_test: false, gl_debug_calls: gpu_start::GlDebugCalls::On, gpu_features: wgpu::Features::empty(), is_dx12_alone: false, dx12_refuse_test: false, depth_format: None };
        let surface = StartSurface::Made(None, PhysicalSize::new(64, 64));
        match Loop::<(), NoHooks>::create_gfx_core(gpu_start::instance(None, gpu_start::GlDebugCalls::On), surface, &opts, Instant::now(), hooks) {
            GpuStart::Ready(_, parts) => Some(parts),
            _ => {
                eprintln!("SKIP: no GPU: what a project's hooks build with it was not tried");
                None
            }
        }
    }

    #[cfg(feature = "live")]
    pub(crate) fn hand_gpu_parts<A: App, H: Hooks<A>>(app: &mut Loop<A, H>, parts: PartsOf<A, H>) {
        app.with_hooks(|hooks, cx| hooks.gpu_ready(cx, parts));
    }

    /// A GPU start that builds no parts of an app's own.
    pub(super) struct NoParts;

    impl GpuStartHooks for NoParts {
        type Parts = ();

        fn build_parts(&mut self, _gpu: &GpuStartCx<'_>) -> Self::Parts {}
    }

    /// An app with no work beside its program.
    pub(super) struct NoHooks;

    impl Hooks<()> for NoHooks {
        type GpuStart = NoParts;

        fn gpu_start(&mut self) -> NoParts {
            NoParts
        }
    }

    /// Held by a test while it starts the GPU.
    ///
    /// Needed because a graphics driver can lock up when one program starts it
    /// on several threads at once: the test program then never ends.
    static GPU_STARTS_ONE_AT_A_TIME: std::sync::Mutex<()> = std::sync::Mutex::new(());

    fn gpu_start_turn() -> std::sync::MutexGuard<'static, ()> {
        GPU_STARTS_ONE_AT_A_TIME.lock().unwrap_or_else(|left| left.into_inner())
    }

    /// `--known-bad-driver-test` sends a good Vulkan GPU to GL before its
    /// device exists, as a driver on the known-bad list is, and the start
    /// on GL that follows keeps GL; without the switch that GPU starts on
    /// Vulkan.
    #[test]
    fn the_known_bad_driver_test_sends_a_good_vulkan_gpu_to_gl() {
        let _turn = gpu_start_turn();
        let opts = |known_bad_driver_test: bool| GpuBoot { shot: false, known_bad_driver_test, gl_debug_calls: gpu_start::GlDebugCalls::On, gpu_features: wgpu::Features::empty(), is_dx12_alone: false, dx12_refuse_test: false, depth_format: None };
        let on_vulkan = |opts: &GpuBoot| Loop::<(), NoHooks>::create_gfx_core(gpu_start::instance(Some(wgpu::Backends::VULKAN), gpu_start::GlDebugCalls::On), StartSurface::Made(None, PhysicalSize::new(64, 64)), opts, Instant::now(), &mut NoParts);
        if !matches!(on_vulkan(&opts(false)), GpuStart::Ready(..)) {
            eprintln!("SKIP: no Vulkan GPU off the known-bad list — the known-bad test pin did not run");
            return;
        }
        assert!(matches!(on_vulkan(&opts(true)), GpuStart::UseGl), "the switch counts a good Vulkan driver as known bad");
        let on_gl = |opts: &GpuBoot| Loop::<(), NoHooks>::start_on_gl(PhysicalSize::new(64, 64), opts, Instant::now(), &mut NoParts).is_some();
        if !on_gl(&opts(false)) {
            eprintln!("SKIP: no GL GPU — the start on GL with the switch did not run");
            return;
        }
        assert!(on_gl(&opts(true)), "the start on GL keeps GL with the switch on");
    }

    /// The GPU start asks for the adapter's own limits and the app's
    /// features (`StartOptions::gpu_features`, here the one every backend
    /// has), so an OpenGL ES 3.0 phone gets a device and an app's
    /// pipelines get theirs.
    #[test]
    fn the_gpu_start_asks_for_the_adapter_s_limits_and_the_app_s_features() {
        let _turn = gpu_start_turn();
        let features: wgpu::Features = wgpu::Features::IMMEDIATES;
        let opts: GpuBoot = GpuBoot { shot: false, known_bad_driver_test: false, gl_debug_calls: gpu_start::GlDebugCalls::On, gpu_features: features, is_dx12_alone: false, dx12_refuse_test: false, depth_format: None };
        let instance: wgpu::Instance = gpu_start::instance(None, gpu_start::GlDebugCalls::On);
        let core: GfxCore = match Loop::<(), NoHooks>::create_gfx_core(instance, StartSurface::Made(None, PhysicalSize::new(64, 64)), &opts, Instant::now(), &mut NoParts) {
            GpuStart::Ready(core, ()) => *core,
            _ => {
                eprintln!("SKIP: no usable GPU adapter — the device request pin did not run");
                return;
            }
        };
        assert_eq!(core.device.limits(), core.adapter.limits(), "the adapter's own limits");
        assert!(core.device.features().contains(features), "the app's features");
    }

    /// A GPU start that began before its window ends refused when the
    /// window gives no surface (the main thread dropped its sender), and
    /// does not wait for one for good.
    #[test]
    fn a_gpu_start_before_the_window_is_refused_when_no_surface_comes() {
        let _turn = gpu_start_turn();
        let opts: GpuBoot = GpuBoot { shot: false, known_bad_driver_test: false, gl_debug_calls: gpu_start::GlDebugCalls::On, gpu_features: wgpu::Features::empty(), is_dx12_alone: false, dx12_refuse_test: false, depth_format: None };
        let instance: wgpu::Instance = gpu_start::instance(None, gpu_start::GlDebugCalls::On);
        if !matches!(Loop::<(), NoHooks>::create_gfx_core(instance.clone(), StartSurface::Made(None, PhysicalSize::new(64, 64)), &opts, Instant::now(), &mut NoParts), GpuStart::Ready(..)) {
            eprintln!("SKIP: no usable GPU adapter — the start before the window did not run");
            return;
        }
        let (sender, coming) = mpsc::channel();
        drop(sender);
        assert!(matches!(Loop::<(), NoHooks>::create_gfx_core(instance, StartSurface::Coming(coming), &opts, Instant::now(), &mut NoParts), GpuStart::Refused), "no surface came");
    }

    /// A PC window of `size_px` at 2 px per epx, as measured.
    pub(super) fn test_screen(size_px: WholeSizePx) -> Screen {
        let mut screens: ScreenService = ScreenService::new(false, UiScale::Density);
        screens.recalculate_if_needed(&ScreenReadings { size_px, density: PxPerDp(2.0), set_orientation: SetOrientation::Sensor, insets: None });
        *screens.screen()
    }

    /// A device that counts the times it sent the app to the background.
    #[derive(Default)]
    struct CountsBackground {
        times: std::sync::atomic::AtomicU32,
    }

    impl crate::DeviceFacts for CountsBackground {
        fn local_date(&self) -> crate::LocalDate {
            crate::LocalDate { year: 2026, month: 12, day: 6 }
        }
    }

    impl Device for CountsBackground {
        fn name(&self) -> &'static str {
            "test device"
        }

        fn data_dir(&self) -> std::path::PathBuf {
            std::env::temp_dir()
        }

        fn select_image(&self) {}

        fn capture_camera(&self) {}

        fn save_image_to_gallery(&self, _file_name: &str, _mime_type: &str, _album: &str, _bytes: &[u8]) {}

        fn save_image_to_chosen_place(&self, _file_name: &str, _mime_type: &str, _bytes: &[u8]) {}

        fn move_to_background(&self) {
            self.times.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        }
    }

    /// Back on the program's first page, with hooks that write no `back`
    /// of their own, sends the app to the background at once, once.
    #[test]
    fn back_on_the_first_page_sends_the_app_to_the_background() {
        let device: Arc<CountsBackground> = Arc::new(CountsBackground::default());
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(device.clone(), options, test_program(), NoHooks);
        assert_eq!(device.times.load(std::sync::atomic::Ordering::Relaxed), 0, "made: nothing sent yet");
        app.back_key();
        assert_eq!(device.times.load(std::sync::atomic::Ordering::Relaxed), 1, "the back went to the device with no frame between");
    }

    /// The loop looks for news of the project's live code before its frame:
    /// what a panic said shows in a box over the page.
    #[cfg(feature = "live")]
    #[test]
    fn a_frame_shows_what_a_panic_in_live_code_said() {
        let mut app = live_loop(crate::live::tests::program_that_panicked(), crate::live::LiveHooks::none());
        // Nothing goes in while the GPU starts.
        let (_gpu_thread, gfx_rx) = mpsc::channel();
        app.gfx_rx = Some(gfx_rx);
        app.debug_redraw();
        assert!(app.ui.program.panic_layer().is_none());

        app.gfx_rx = None;
        app.debug_redraw();
        assert!(app.ui.program.panic_layer().is_some());
    }

    /// A device that keeps the text a field copied, as a system
    /// clipboard does.
    #[derive(Default)]
    pub(super) struct KeepsClipboard {
        text: std::sync::Mutex<Option<String>>,
        picture: std::sync::Mutex<Option<crate::Picture>>,
        files: std::sync::Mutex<Vec<PathBuf>>,
    }

    impl crate::DeviceFacts for KeepsClipboard {
        fn local_date(&self) -> crate::LocalDate {
            crate::LocalDate { year: 2026, month: 12, day: 10 }
        }
    }

    impl Device for KeepsClipboard {
        fn name(&self) -> &'static str {
            "test device"
        }

        fn data_dir(&self) -> std::path::PathBuf {
            std::env::temp_dir()
        }

        fn select_image(&self) {}

        fn capture_camera(&self) {}

        fn save_image_to_gallery(&self, _file_name: &str, _mime_type: &str, _album: &str, _bytes: &[u8]) {}

        fn save_image_to_chosen_place(&self, _file_name: &str, _mime_type: &str, _bytes: &[u8]) {}

        fn clipboard_set(&self, text: &str) {
            *self.text.lock().unwrap() = Some(text.to_string());
        }

        fn clipboard_get(&self) -> Option<String> {
            self.text.lock().unwrap().clone()
        }

        fn clipboard_picture(&self) -> Option<crate::Picture> {
            self.picture.lock().unwrap().clone()
        }

        fn clipboard_files(&self) -> Vec<PathBuf> {
            self.files.lock().unwrap().clone()
        }
    }

    /// Ctrl+C then Ctrl+V in a field of a program's page doubles the
    /// field's text, and Ctrl+X moves all of it to the clipboard.
    ///
    /// Needed because gogo reads and writes no clipboard: the loop
    /// carries a field's text between the program and its device. A
    /// loop that stopped carrying it leaves the three keys dead in every
    /// TurboDot window.
    #[test]
    fn ctrl_c_then_ctrl_v_doubles_a_fields_text() {
        use winit::keyboard::Key as WinitKey;
        let device: Arc<KeepsClipboard> = Arc::new(KeepsClipboard::default());
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(device.clone(), options, test_program(), NoHooks);
        let screen: Screen = test_screen(SIZE_PX);
        app.ui.frame(0.016, SIZE_PX, &screen, EdgesEpx::default());
        // Inside the field: 8 epx of padding, a gap of 120 and 8 of
        // spacing above it; it is 320 by 40.
        let at: PointEpx = PointEpx { x: Epx(20.0), y: Epx(150.0) };
        app.ui.program.pointer(Touch::mouse(Phase::Down, at, 0.0, Buttons::PRIMARY));
        app.ui.program.pointer(Touch::mouse(Phase::Up, at, 0.1, Buttons::NONE));
        assert!(app.ui.program.has_focus(), "the tap gave the field the keyboard");
        for c in "hello".chars() {
            app.key(gogo_ui::Key::Char(c), Mods::NONE);
        }
        let field_text = |app: &Loop<(), NoHooks>| -> String { app.ui.program.ime_text().expect("the field holds the caret").0 };
        let clipboard = |device: &KeepsClipboard| -> Option<String> { device.text.lock().unwrap().clone() };
        assert_eq!(field_text(&app), "hello");

        app.ui.program.select_all();
        app.in_turn.mods = Mods::CTRL;
        app.key_raw(WinitKey::Character("c".into()));
        assert_eq!(clipboard(&device).as_deref(), Some("hello"), "Ctrl+C: the selection is on the device's clipboard");
        assert_eq!(field_text(&app), "hello", "a copy changes no text");

        // The caret to the end, so the paste adds and replaces nothing.
        app.key(gogo_ui::Key::End, Mods::NONE);
        // Windows sends Ctrl+V as a control character (22).
        app.key_raw(WinitKey::Character("\u{16}".into()));
        assert_eq!(field_text(&app), "hellohello", "Ctrl+V: the clipboard's text after the field's");

        app.ui.program.select_all();
        app.key_raw(WinitKey::Character("x".into()));
        assert_eq!(field_text(&app), "", "Ctrl+X: the field is empty");
        assert_eq!(clipboard(&device).as_deref(), Some("hellohello"), "and its text is on the clipboard");
    }

    /// A Document that is typed in gets from the window what a code editor
    /// does: letters, composed ones with the place of their list of choices,
    /// the clipboard's line copied with nothing selected, and Esc. With the
    /// text engine's own letters, Up and Down go by the rows a line folds
    /// into. Over a word a finger selected, the edit bar shows all four
    /// buttons.
    ///
    /// Red when the loop hands a Document's keys, composed letters or
    /// clipboard to nobody, or the bar has no Cut and no Paste for it.
    #[test]
    fn a_document_is_typed_in_from_the_window() {
        use winit::event::Ime;
        use winit::keyboard::{Key as WinitKey, NamedKey};
        let device: Arc<KeepsClipboard> = Arc::new(KeepsClipboard::default());
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(device.clone(), options, test_program(), NoHooks);
        let screen: Screen = test_screen(SIZE_PX);
        let frame = |app: &mut Loop<(), NoHooks>| app.ui.frame(0.016, SIZE_PX, &screen, EdgesEpx::default());
        frame(&mut app);
        let notes = ui::loop_test_page::NAMES.notes;
        let line: &str = "a line that is far too long for the box it is in, so it folds into rows";
        app.ui.program.ui_mut().set_text(notes, &format!("{line}\nend"));
        frame(&mut app);
        let rect: RectEpx = app.ui.program.ui().kept.rects()[notes];
        let click = |app: &mut Loop<(), NoHooks>, at: PointEpx, t: f64| {
            app.ui.program.pointer(Touch::mouse(Phase::Down, at, t, Buttons::PRIMARY));
            app.ui.program.pointer(Touch::mouse(Phase::Up, at, t + 0.1, Buttons::NONE));
        };
        click(&mut app, PointEpx { x: rect.x + Epx(1.0), y: rect.y + Epx(5.0) }, 1.0);
        let source = |app: &Loop<(), NoHooks>| app.ui.program.ui().source_of(notes).unwrap().to_string();
        // Before a frame: the key comes after the click.
        app.key_raw(WinitKey::Character("x".into()));
        assert_eq!(source(&app), format!("x{line}\nend"));
        frame(&mut app);
        let caret: RectEpx = app.ui.program.caret_box().expect("the caret shows");
        app.input_method(Ime::Preedit("か".into(), None));
        frame(&mut app);
        assert_eq!(source(&app), format!("xか{line}\nend"), "composed letters show");
        assert!(app.ui.program.caret_box().expect("the caret shows").x > caret.x, "and the caret goes after them");
        app.input_method(Ime::Preedit(String::new(), None));
        app.input_method(Ime::Commit("蚊".into()));
        assert_eq!(source(&app), format!("x蚊{line}\nend"));
        frame(&mut app);
        // Down by a row, in the same line.
        app.key_raw(WinitKey::Named(NamedKey::ArrowDown));
        app.key_raw(WinitKey::Character("!".into()));
        let typed: String = source(&app);
        let at: usize = typed.find('!').expect("typed");
        assert!(at > 10 && at < typed.find('\n').unwrap(), "in the line's second row: {typed:?}");
        app.in_turn.mods = Mods::CTRL;
        app.key_raw(WinitKey::Named(NamedKey::End));
        app.key_raw(WinitKey::Character("\u{3}".into()));
        assert_eq!(device.text.lock().unwrap().as_deref(), Some("end\n"), "nothing selected: the line");
        app.key_raw(WinitKey::Character("\u{16}".into()));
        assert!(source(&app).ends_with("\nend\nend"), "over the caret's line");
        app.key_raw(WinitKey::Character("\u{18}".into()));
        app.key_raw(WinitKey::Character("z".into()));
        assert!(source(&app).ends_with("\nend\nend"), "cut, and undone");
        // A word selected, dropped by Esc.
        app.key_raw(WinitKey::Character("\u{4}".into()));
        frame(&mut app);
        assert_eq!(app.ui.program.selected_text().as_deref(), Some("end"));
        app.key_raw(WinitKey::Named(NamedKey::Escape));
        frame(&mut app);
        assert_eq!(app.ui.program.ui().selected_places(notes), None);
        app.in_turn.mods = Mods::NONE;
        // A finger held still on a word.
        app.ui.program.ui_mut().runtime.edit_bar = Some(notes);
        app.ui.sync_edit_bar(SIZE_PX, PxPerEpx(1.0));
        let names: EditBarPage = app.ui.edit_bar_page;
        let shown = |app: &Loop<(), NoHooks>, button: gogo_ui::NodeId| {
            let bar: &PageUi = app.ui.stack.get(app.ui.edit_bar);
            !bar.kept.look().gone(&bar.page, button)
        };
        assert_eq!([names.cut, names.copy, names.paste, names.all].map(|button| shown(&app, button)), [false, false, true, true], "nothing selected: a paste goes to the caret");
        // A field too: the letters at once, its list of choices beside them.
        let field = ui::loop_test_page::NAMES.field;
        let rect: RectEpx = app.ui.program.ui().kept.rects()[field];
        click(&mut app, rect.center(), 9.0);
        frame(&mut app);
        app.input_method(Ime::Preedit("か".into(), None));
        frame(&mut app);
        assert_eq!(app.ui.program.ui().text_of(field), Some("か"));
        let caret: RectEpx = app.ui.program.caret_box().expect("the caret shows");
        assert!(caret.x > rect.x && caret.y > rect.y && caret.bottom() < rect.bottom(), "{caret:?} in {rect:?}");
        app.input_method(Ime::Preedit(String::new(), None));
        app.input_method(Ime::Commit("蚊".into()));
        assert_eq!(app.ui.program.ui().text_of(field), Some("蚊"));
    }

    /// The loop's test page with code that notes what it hears: its Surface's
    /// keys, the pasted text, and whether Back or a shortcut came. It takes one
    /// shortcut.
    #[derive(Default)]
    struct HearsKeys(Arc<std::sync::Mutex<Vec<String>>>, Option<gogo_ui::Key>);

    impl HearsKeys {
        fn note(&self, heard: String) {
            self.0.lock().unwrap().push(heard);
        }
    }

    impl crate::Page<()> for HearsKeys {
        const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
        type Handler = ui::loop_test_page::Handler;

        fn handle(&mut self, host: &mut crate::Host<'_, ()>, event: crate::PageEvent<Self::Handler>) {
            if let gogo_ui::EventKind::Key { key, mods } = event.kind {
                self.note(format!("{}{key:?}", if mods.ctrl { "Ctrl+" } else { "" }));
                if key == gogo_ui::Key::Char('v') && mods.ctrl {
                    host.platform.paste_text();
                }
            }
        }

        fn shortcut(&mut self, _host: &mut crate::Host<'_, ()>, key: gogo_ui::Key, _mods: Mods) -> bool {
            self.note(format!("shortcut {key:?}"));
            self.1 == Some(key)
        }

        fn back(&mut self, _host: &mut crate::Host<'_, ()>) -> crate::Back {
            self.note("back".to_string());
            crate::Back::Stay
        }

        fn text_pasted(&mut self, _host: &mut crate::Host<'_, ()>, text: Option<String>) {
            self.note(format!("pasted {text:?}"));
        }

        fn picture_pasted(&mut self, _host: &mut crate::Host<'_, ()>, picture: crate::Picture) {
            self.note(format!("a picture {} x {}", picture.width, picture.height));
        }

        fn files_given(&mut self, _host: &mut crate::Host<'_, ()>, files: &[PathBuf]) -> bool {
            self.note(format!("files {files:?}"));
            !files.contains(&PathBuf::from("not this"))
        }
    }

    /// Ctrl+V in a field with a picture on the clipboard: the field's page
    /// hears it. With a text there too the field takes the text, and with no
    /// field in use nobody hears of it.
    ///
    /// Red when a pasted screenshot is dropped, or comes beside a text.
    #[test]
    fn a_pasted_picture_comes_to_the_page_of_the_field() {
        use winit::keyboard::Key as WinitKey;
        let device: Arc<KeepsClipboard> = Arc::new(KeepsClipboard::default());
        *device.picture.lock().unwrap() = Some(crate::Picture { width: 3, height: 2, pixels: crate::Buf_Straight_Srgb_4xU8_RGBA { Bytes: vec![255; 24].into_boxed_slice() } });
        let page: HearsKeys = HearsKeys::default();
        let heard: Arc<std::sync::Mutex<Vec<String>>> = page.0.clone();
        let take = || std::mem::take(&mut *heard.lock().unwrap());
        let program: Program<()> = Program::new(&ui::BUILT, (), page).expect("the test page can be shown");
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(device.clone(), options, program, NoHooks);
        app.ui.frame(0.016, SIZE_PX, &test_screen(SIZE_PX), EdgesEpx::default());
        app.in_turn.mods = Mods::CTRL;
        let paste = |app: &mut Loop<(), NoHooks>| app.key_raw(WinitKey::Character("v".into()));
        paste(&mut app);
        assert!(!take().iter().any(|note| note.starts_with("a picture")), "no field has the keyboard");
        let at: PointEpx = PointEpx { x: Epx(20.0), y: Epx(150.0) };
        app.ui.program.pointer(Touch::mouse(Phase::Down, at, 0.0, Buttons::PRIMARY));
        app.ui.program.pointer(Touch::mouse(Phase::Up, at, 0.1, Buttons::NONE));
        assert!(app.ui.program.has_focus());
        take();
        paste(&mut app);
        assert_eq!(take(), ["a picture 3 x 2"]);
        device.clipboard_set("hello");
        paste(&mut app);
        assert_eq!(app.ui.program.ime_text().expect("the field holds the caret").0, "hello");
        assert!(!take().iter().any(|note| note.starts_with("a picture")), "the text alone");
        *device.files.lock().unwrap() = vec!["a.png".into(), "b.png".into()];
        paste(&mut app);
        assert_eq!((take(), app.ui.program.ime_text().expect("the caret").0), (vec![r#"files ["a.png", "b.png"]"#.to_string()], "hello".to_string()), "the files alone");
        *device.files.lock().unwrap() = vec!["not this".into()];
        paste(&mut app);
        assert_eq!(app.ui.program.ime_text().expect("the caret").0, "hellohello", "the page takes none: the field gets the text");
    }

    /// Files dropped on the window come to the page under the mouse, all of one
    /// drop together, whether a field has the keyboard or not.
    #[test]
    fn dropped_files_come_to_the_page_under_the_mouse() {
        let page: HearsKeys = HearsKeys::default();
        let heard: Arc<std::sync::Mutex<Vec<String>>> = page.0.clone();
        let mut program: Program<()> = Program::new(&ui::BUILT, (), page).expect("the test page can be shown");
        program.frame(SizeEpx { w: Epx(400.0), h: Epx(300.0) }, 0.016);
        let files: [PathBuf; 2] = ["a.png".into(), "b.png".into()];
        assert!(program.give_files(&files, Some(PointEpx { x: Epx(20.0), y: Epx(20.0) })));
        assert_eq!(std::mem::take(&mut *heard.lock().unwrap()), [r#"files ["a.png", "b.png"]"#]);
        assert!(!program.give_files(&files, Some(PointEpx { x: Epx(-20.0), y: Epx(20.0) })), "beside the window");
        assert!(!program.give_files(&files, None), "no field has the keyboard");
    }

    /// The Esc that closed a dialog is held a moment longer: the window hears it
    /// as it gets the keyboard back, then as a repeat, and goes back no page.
    /// Once released, Esc is this window's again.
    ///
    /// Red when a folder dialog closed with Esc closes the page under it too.
    #[test]
    fn a_key_held_since_another_window_is_not_pressed_here() {
        use winit::keyboard::{KeyCode, PhysicalKey};
        let (esc, letter): (PhysicalKey, PhysicalKey) = (PhysicalKey::Code(KeyCode::Escape), PhysicalKey::Code(KeyCode::KeyA));
        let (down, up): (ElementState, ElementState) = (ElementState::Pressed, ElementState::Released);
        let mut keys: KeysFromElsewhere = KeysFromElsewhere::default();
        assert!(!keys.is_press_here(esc, down, true, false), "held as the keyboard came");
        assert!(!keys.is_press_here(esc, down, false, true) && !keys.is_press_here(esc, down, false, true), "still held");
        assert!(keys.is_press_here(letter, down, false, false) && keys.is_press_here(letter, down, false, true), "another key types, and repeats");
        assert!(!keys.is_press_here(esc, up, false, false));
        assert!(keys.is_press_here(esc, down, false, false) && keys.is_press_here(esc, down, false, true), "pressed here");
        // The dialog took its release.
        keys.is_press_here(esc, down, true, false);
        assert!(keys.is_press_here(esc, down, false, false));
    }

    /// While a Surface with `on:key=` has the keyboard, the loop hands its
    /// page every key: Esc does not go back, F12 flips no switch, Ctrl+C
    /// leaves the clipboard as it is, and no shortcut is asked for. The
    /// clipboard's text comes when the page asks for it.
    ///
    /// Red when a terminal cannot be told Ctrl+C or Esc.
    #[test]
    fn a_surface_that_hears_every_key_gets_the_loops_own_too() {
        use winit::keyboard::{Key as WinitKey, NamedKey};
        let device: Arc<KeepsClipboard> = Arc::new(KeepsClipboard::default());
        device.clipboard_set("a text");
        let page: HearsKeys = HearsKeys::default();
        let heard: Arc<std::sync::Mutex<Vec<String>>> = page.0.clone();
        let take = || std::mem::take(&mut *heard.lock().unwrap());
        let program: Program<()> = Program::new(&ui::BUILT, (), page).expect("the test page can be shown");
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(device.clone(), options, program, NoHooks);
        let screen: Screen = test_screen(SIZE_PX);
        app.ui.frame(0.016, SIZE_PX, &screen, EdgesEpx::default());

        // Nothing has the keyboard: the loop's uses of the keys.
        app.key_raw(WinitKey::Named(NamedKey::Escape));
        assert_eq!(take(), ["back"]);
        let at: PointEpx = app.ui.program.page_ui(app.ui.program.top()).expect("the page").layout().expect("laid out").rect(ui::loop_test_page::NAMES.grid).center();
        app.ui.program.pointer(Touch::mouse(Phase::Down, at, 0.0, Buttons::PRIMARY));
        app.ui.program.pointer(Touch::mouse(Phase::Up, at, 0.1, Buttons::NONE));
        assert!(app.ui.program.takes_every_key(), "the press gave the Surface the keyboard");
        for key in [NamedKey::Escape, NamedKey::F12, NamedKey::Insert, NamedKey::Tab, NamedKey::Space] {
            app.key_raw(WinitKey::Named(key));
        }
        assert_eq!(take(), ["Escape", "F(12)", "Insert", "Tab", "Char(' ')"]);
        app.in_turn.mods = Mods::CTRL;
        // Windows sends Ctrl+C as a control character (3).
        app.key_raw(WinitKey::Character("\u{3}".into()));
        app.key_raw(WinitKey::Character("w".into()));
        assert_eq!(take(), ["Ctrl+Char('c')", "Ctrl+Char('w')"], "and no shortcut was asked for");
        assert_eq!(device.clipboard_get().as_deref(), Some("a text"));
        app.key_raw(WinitKey::Character("v".into()));
        assert_eq!(take(), ["Ctrl+Char('v')", "pasted Some(\"a text\")"]);
    }

    /// Esc held down goes back once, though the OS says it again and again. A
    /// letter repeats, and so does Esc in a Surface that hears every key.
    ///
    /// Red when a held Esc closes page after page, or answers yes to what its
    /// own first press asked.
    #[test]
    fn a_held_esc_goes_back_once() {
        use winit::keyboard::{Key as WinitKey, NamedKey};
        let page: HearsKeys = HearsKeys::default();
        let heard: Arc<std::sync::Mutex<Vec<String>>> = page.0.clone();
        let take = || std::mem::take(&mut *heard.lock().unwrap());
        let program: Program<()> = Program::new(&ui::BUILT, (), page).expect("the test page can be shown");
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options, program, NoHooks);
        app.ui.frame(0.016, SIZE_PX, &test_screen(SIZE_PX), EdgesEpx::default());
        let hold = |app: &mut Loop<(), NoHooks>, key: WinitKey| [false, true, true].into_iter().for_each(|is_repeat| app.key_down(key.clone(), is_repeat));
        hold(&mut app, WinitKey::Named(NamedKey::Escape));
        assert_eq!(take(), ["back"]);
        let at: PointEpx = app.ui.program.ui().layout().expect("laid out").rect(ui::loop_test_page::NAMES.grid).center();
        app.ui.program.pointer(Touch::mouse(Phase::Down, at, 0.0, Buttons::PRIMARY));
        app.ui.program.pointer(Touch::mouse(Phase::Up, at, 0.1, Buttons::NONE));
        for (key, says) in [(WinitKey::Named(NamedKey::Escape), "Escape"), (WinitKey::Character("a".into()), "Char('a')")] {
            hold(&mut app, key);
            assert_eq!(take(), [says; 3], "a terminal's program has its own use for it");
        }
    }

    /// A page that asked for it hears every key once, before the field that has
    /// the keyboard, whatever is held; the key then does what it does: a letter
    /// is typed, Ctrl+C copies. One the page takes does nothing more.
    ///
    /// Red when a hint that says "any other key to dismiss" stays after one.
    #[test]
    fn a_page_hears_every_key_first_when_it_asks() {
        use winit::keyboard::{Key as WinitKey, NamedKey};
        let device: Arc<KeepsClipboard> = Arc::new(KeepsClipboard::default());
        let page: HearsKeys = HearsKeys::default();
        let heard: Arc<std::sync::Mutex<Vec<String>>> = page.0.clone();
        let take = || std::mem::take(&mut *heard.lock().unwrap());
        let program: Program<()> = Program::new(&ui::BUILT, (), page).expect("the test page can be shown");
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(device.clone(), options, program, NoHooks);
        app.ui.frame(0.016, SIZE_PX, &test_screen(SIZE_PX), EdgesEpx::default());
        let field: NodeId = ui::loop_test_page::NAMES.field;
        let set = |app: &mut Loop<(), NoHooks>, is_on: bool, takes: Option<gogo_ui::Key>| {
            assert!(app.ui.program.with_page(|page: &mut HearsKeys, host| {
                host.focus(field);
                host.ui.hear_every_key_first(is_on);
                page.1 = takes;
            }));
        };
        set(&mut app, true, None);
        app.ui.frame(0.016, SIZE_PX, &test_screen(SIZE_PX), EdgesEpx::default());
        for key in [WinitKey::Character("a".into()), WinitKey::Named(NamedKey::ArrowLeft), WinitKey::Named(NamedKey::F5)] {
            app.key_raw(key);
        }
        assert_eq!(take(), ["shortcut Char('a')", "shortcut Left", "shortcut F(5)"], "each once");
        assert_eq!(app.ui.program.ui().text_of(field), Some("a"));
        app.ui.program.select_all();
        app.in_turn.mods = Mods::CTRL;
        app.key_raw(WinitKey::Character("c".into()));
        assert_eq!((take(), device.clipboard_get().as_deref()), (vec!["shortcut Char('c')".to_string()], Some("a")));
        app.in_turn.mods = Mods::NONE;
        set(&mut app, true, Some(gogo_ui::Key::Char('b')));
        app.key_raw(WinitKey::Character("b".into()));
        assert_eq!((take(), app.ui.program.ui().text_of(field)), (vec!["shortcut Char('b')".to_string()], Some("a")), "the page took it");
        set(&mut app, false, None);
        app.key_raw(WinitKey::Named(NamedKey::ArrowLeft));
        assert!(take().is_empty(), "no longer");
    }

    /// Red when a person without a mouse can't get into a page before something
    /// on it was pressed.
    #[test]
    fn tab_enters_a_page_of_the_program_when_nothing_has_the_keyboard() {
        use winit::keyboard::{Key as WinitKey, NamedKey};
        let program: Program<()> = Program::new(&ui::BUILT, (), HearsKeys::default()).expect("the test page can be shown");
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options, program, NoHooks);
        app.ui.frame(0.016, SIZE_PX, &test_screen(SIZE_PX), EdgesEpx::default());
        app.key_raw(WinitKey::Named(NamedKey::Enter));
        assert!(!app.ui.program.has_focus(), "another key goes nowhere");
        app.key_raw(WinitKey::Named(NamedKey::Tab));
        assert!(app.ui.program.has_focus());
    }

    /// Counts the turns of the developer's switch.
    #[derive(Default)]
    struct CountsSwitch(u32);

    impl Hooks<()> for CountsSwitch {
        type GpuStart = NoParts;

        fn gpu_start(&mut self) -> NoParts {
            NoParts
        }

        fn debug_switch(&mut self, _cx: &mut Cx<'_, ()>) {
            self.0 += 1;
        }
    }

    /// A function key is offered to the pages, and F12 turns the developer's
    /// switch when no page takes it.
    ///
    /// Red when a page's F12 never comes, or turns the switch too.
    #[test]
    fn a_page_hears_a_function_key_before_the_developers_switch() {
        use winit::keyboard::{Key as WinitKey, NamedKey};
        for (takes, switches) in [(None, 1), (Some(gogo_ui::Key::F(12)), 0)] {
            let page: HearsKeys = HearsKeys(Arc::default(), takes);
            let heard: Arc<std::sync::Mutex<Vec<String>>> = page.0.clone();
            let program: Program<()> = Program::new(&ui::BUILT, (), page).expect("the test page can be shown");
            let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
            let mut app: Loop<(), CountsSwitch> = Loop::new(Arc::new(KeepsClipboard::default()), options, program, CountsSwitch::default());
            app.ui.frame(0.016, SIZE_PX, &test_screen(SIZE_PX), EdgesEpx::default());
            for key in [NamedKey::F5, NamedKey::F12, NamedKey::Insert] {
                app.key_raw(WinitKey::Named(key));
            }
            assert_eq!(*heard.lock().unwrap(), ["shortcut F(5)", "shortcut F(12)"]);
            assert_eq!(app.hooks.0, switches, "{takes:?}");
        }
    }

    /// A device that notes what the loop asks of the on-screen keyboard
    /// and hands the loop the events a test queued.
    #[derive(Default)]
    struct NotesKeyboard {
        /// Each `show_soft_keyboard` call's word, in order.
        shown: std::sync::Mutex<Vec<bool>>,
        /// Each `ime_seed` call's text and selection, in order.
        seeds: std::sync::Mutex<Vec<(String, usize, usize)>>,
        events: std::sync::Mutex<Vec<PlatformEvent>>,
    }

    impl NotesKeyboard {
        fn shown(&self) -> Vec<bool> {
            self.shown.lock().unwrap().clone()
        }

        fn seeds(&self) -> Vec<(String, usize, usize)> {
            self.seeds.lock().unwrap().clone()
        }

        /// The keyboard's whole text with the caret after its last
        /// letter, as Android hands it: counted in UTF-16 units.
        fn push_text(&self, text: &str) {
            let end: usize = text.encode_utf16().count();
            self.events.lock().unwrap().push(PlatformEvent::ImeState { text: text.to_string(), start: end, end, dismissed: false });
        }
    }

    impl crate::DeviceFacts for NotesKeyboard {
        fn local_date(&self) -> crate::LocalDate {
            crate::LocalDate { year: 2026, month: 12, day: 10 }
        }
    }

    impl Device for NotesKeyboard {
        fn name(&self) -> &'static str {
            "test device"
        }

        fn data_dir(&self) -> std::path::PathBuf {
            std::env::temp_dir()
        }

        fn select_image(&self) {}

        fn capture_camera(&self) {}

        fn save_image_to_gallery(&self, _file_name: &str, _mime_type: &str, _album: &str, _bytes: &[u8]) {}

        fn save_image_to_chosen_place(&self, _file_name: &str, _mime_type: &str, _bytes: &[u8]) {}

        fn drain_events(&self) -> Vec<PlatformEvent> {
            std::mem::take(&mut *self.events.lock().unwrap())
        }

        fn show_soft_keyboard(&self, is_shown: bool) {
            self.shown.lock().unwrap().push(is_shown);
        }

        fn ime_seed(&self, text: &str, start: usize, end: usize) {
            self.seeds.lock().unwrap().push((text.to_string(), start, end));
        }
    }

    /// A loop over `device` with the test page laid out.
    fn keyboard_loop(device: &Arc<NotesKeyboard>) -> Loop<(), NoHooks> {
        keyboard_loop_of(device, test_program())
    }

    /// A loop over `device` and `program`, its pages laid out and
    /// standing still.
    fn keyboard_loop_of(device: &Arc<NotesKeyboard>, program: Program<()>) -> Loop<(), NoHooks> {
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(device.clone(), options, program, NoHooks);
        app.in_turn.screen_service.recalculate_if_needed(&ScreenReadings { size_px: SIZE_PX, density: PxPerDp(2.0), set_orientation: SetOrientation::Sensor, insets: None });
        settle(&mut app);
        app
    }

    /// Half a second of the program's frames: a page that came in or
    /// left has stopped sliding.
    fn settle(app: &mut Loop<(), NoHooks>) {
        let screen: Screen = *app.in_turn.screen_service.screen();
        for _ in 0..32 {
            app.ui.frame(0.016, SIZE_PX, &screen, EdgesEpx::default());
        }
    }

    /// The loop's test page as a page of the program that notes what
    /// happens to its first field.
    struct NotesFieldEvents {
        seen: Arc<std::sync::Mutex<Vec<EventKind>>>,
    }

    impl crate::Page<()> for NotesFieldEvents {
        const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
        // The test page has no background: the program's first page
        // shows under it.
        const KIND: crate::PageKind = crate::PageKind::Overlay;
        type Handler = ui::loop_test_page::Handler;

        fn handle(&mut self, _host: &mut crate::Host<'_, ()>, event: crate::PageEvent<ui::loop_test_page::Handler>) {
            if event.handler == ui::loop_test_page::Handler::Field {
                self.seen.lock().unwrap().push(event.kind);
            }
        }
    }

    /// The keyboard's Done key commits the field's text as Enter does:
    /// its page hears one change, and a second Done with nothing typed
    /// between hears none.
    ///
    /// Needed because a phone's keyboard has no Enter of its own in a
    /// one-line field: Done is how the user says the text is finished.
    #[test]
    fn the_keyboards_done_key_commits_the_field_as_enter_does() {
        let device: Arc<NotesKeyboard> = Arc::new(NotesKeyboard::default());
        let seen: Arc<std::sync::Mutex<Vec<EventKind>>> = Arc::default();
        let mut program: Program<()> = test_program();
        program.go(NotesFieldEvents { seen: seen.clone() });
        let mut app: Loop<(), NoHooks> = keyboard_loop_of(&device, program);
        let changes = || -> usize { seen.lock().unwrap().iter().filter(|kind| matches!(kind, EventKind::Change(_))).count() };
        tap_the_field(&mut app, 1.0);
        app.redraw();
        device.push_text("");
        device.push_text("done");
        app.redraw();
        assert_eq!(caret_field_text(&app), "done");
        assert_eq!(changes(), 0, "typing edits; it commits nothing");
        // Android's EditorInfo.IME_ACTION_DONE is 6.
        device.events.lock().unwrap().push(PlatformEvent::ImeAction { action: 6 });
        app.redraw();
        assert_eq!(changes(), 1, "Done commits the text");
        device.events.lock().unwrap().push(PlatformEvent::ImeAction { action: 6 });
        app.redraw();
        assert_eq!(changes(), 1, "nothing typed since: nothing to commit");
    }

    /// Load group of `GROUPED`: the loop's test page's lazy picture.
    const LEVEL: crate::LoadGroup = crate::LoadGroup::from_index(0);

    /// The loop's test page's build, with its lazy picture in the load
    /// group `level`, as an `assets.toml` with `load_group = "level"`
    /// makes it.
    static GROUPED: crate::Built = crate::Built {
        fonts: ui::FONTS,
        tables: &ui::BUILD,
        release_unused: ui::RELEASE_UNUSED,
        loads: crate::PictureLoads { pictures: &[("res://tests/loop_page/lazy.png", crate::PictureLoad { loading: gogo_ui::prop::Loading::Eager, load_group: Some(LEVEL) })], groups: &["level"] },
        folder: "",
        has_depth_surface: ui::HAS_DEPTH_SURFACE,
        edit_bar: crate::EditBarPage { page: &ui::gogo_edit_bar::PAGE, bar: ui::gogo_edit_bar::NAMES.bar, cut: ui::gogo_edit_bar::NAMES.cut, copy: ui::gogo_edit_bar::NAMES.copy, paste: ui::gogo_edit_bar::NAMES.paste, all: ui::gogo_edit_bar::NAMES.all },
    };

    /// The loop's test page as a page that asks for `LEVEL` when it is
    /// made, and notes the groups it hears are loaded.
    struct AsksForLevel {
        heard: Arc<std::sync::Mutex<Vec<crate::LoadGroup>>>,
    }

    impl crate::Page<()> for AsksForLevel {
        const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
        type Handler = ui::loop_test_page::Handler;

        fn loaded(&mut self, host: &mut crate::Host<'_, ()>) {
            host.assets.load_group(LEVEL);
            assert_eq!(host.assets.group_progress(LEVEL), crate::GroupProgress { loaded: 0, total: 1 });
        }

        fn handle(&mut self, _host: &mut crate::Host<'_, ()>, _event: crate::PageEvent<ui::loop_test_page::Handler>) {}

        fn group_loaded(&mut self, host: &mut crate::Host<'_, ()>, group: crate::LoadGroup) {
            assert!(host.assets.group_progress(group).is_loaded());
            self.heard.lock().unwrap().push(group);
        }
    }

    /// A window whose page paints all of it is not cleared first; one whose
    /// page leaves a strip free is, and so is a picture larger than the pages.
    ///
    /// Needed because a clear that hides nothing doubled a frame's GPU time,
    /// and one left out where it shows leaves pixels of an older frame.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_window_is_cleared_unless_its_page_covers_it() {
        let gpu: crate::gpu::Gpu = crate::gpu::Gpu::new().expect("this test needs a GPU adapter");
        let program: Program<()> = Program::new(&GROUPED, (), AsksForLevel { heard: Arc::default() }).expect("the test page can be shown");
        let window = WholeSizePx::new(300, 200);
        let is_cleared = |format: wgpu::TextureFormat, height: f32, size: WholeSizePx| -> bool {
            let mut renderer: UiRenderer = UiRenderer::new(&gpu.device, format, None);
            let color = gogo_ui::Color_Straight_Srgb_4xU8_RGBA([20, 30, 40, 255]);
            let page_color = gogo_ui::Draw::Quad { rect: gogo_ui::RectEpx::new(0.0, 0.0, 300.0, height), color, corner: Epx(0.0), border: Epx(0.0), border_color: color };
            renderer.prepare(&gpu.device, &gpu.queue, &[page_color], PxPerEpx(1.0), window, &program.ui().page, &mut gogo_text::TextEngine::without_fonts());
            matches!(clear_window_unless_pages_cover_it(&renderer, size, wgpu::Color::BLACK), wgpu::LoadOp::Clear(_))
        };
        let format = wgpu::TextureFormat::Bgra8Unorm;
        assert!(!is_cleared(format, 200.0, window), "covered");
        assert!(is_cleared(format, 199.0, window), "a row at the bottom shows");
        assert!(is_cleared(format, 200.0, WholeSizePx::new(300, 240)), "the picture is larger");
        assert!(is_cleared(wgpu::TextureFormat::Rgba16Float, 200.0, window), "a NaN of the old picture would stay");
    }

    /// A page that asks for a load group hears it loaded once GPU frames
    /// uploaded its pictures, once, and frames keep coming until then.
    ///
    /// Ignored unless asked for: needs a GPU adapter.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_page_hears_its_load_group_loaded_after_frames_upload_its_pictures() {
        let gpu: crate::gpu::Gpu = crate::gpu::Gpu::new().expect("this test needs a GPU adapter");
        let mut renderer: gogo_wgpu::UiRenderer = gogo_wgpu::UiRenderer::new(&gpu.device, wgpu::TextureFormat::Rgba8Unorm, None);
        let heard: Arc<std::sync::Mutex<Vec<crate::LoadGroup>>> = Arc::default();
        let mut program: Program<()> = Program::new(&GROUPED, (), AsksForLevel { heard: heard.clone() }).expect("the test page can be shown");
        assert!(program.is_loading_pictures(), "asked for: frames come");
        let deadline: Instant = Instant::now() + Duration::from_secs(5);
        while heard.lock().unwrap().is_empty() {
            assert!(Instant::now() < deadline, "the page never heard its group loaded");
            program.frame(SizeEpx::new(360.0, 800.0), 0.016);
            program.gpu_draw(&mut renderer, &gpu);
            std::thread::yield_now();
        }
        program.frame(SizeEpx::new(360.0, 800.0), 0.016);
        program.gpu_draw(&mut renderer, &gpu);
        assert_eq!(*heard.lock().unwrap(), [LEVEL], "heard once");
        assert!(!program.is_loading_pictures(), "nothing left to load");
    }

    /// The loop's test page as a page of the program that notes its
    /// first field's commits and its `left`, cached when it is left.
    struct CachedFieldPage {
        seen: Arc<std::sync::Mutex<Vec<&'static str>>>,
    }

    impl crate::CachedPage<()> for CachedFieldPage {
        const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
        // The test page has no background: the program's first page
        // shows under it.
        const KIND: crate::PageKind = crate::PageKind::Overlay;
        type Handler = ui::loop_test_page::Handler;

        fn handle(&mut self, _host: &mut crate::Host<'_, ()>, event: crate::PageEvent<ui::loop_test_page::Handler>) {
            if event.handler == ui::loop_test_page::Handler::Field && matches!(event.kind, EventKind::Change(_)) {
                self.seen.lock().unwrap().push("change");
            }
        }

        fn left(&mut self, _host: &mut crate::Host<'_, ()>) {
            self.seen.lock().unwrap().push("left");
        }

        fn reopened(&mut self, _fresh: CachedFieldPage) {}
    }

    /// A cached page that was left with the caret in its field holds no
    /// caret when it opens again, so the keyboard stays down until the
    /// field is tapped. The keyboard goes down at Back.
    ///
    /// Needed because a keyboard that rose by itself at a page's open
    /// covers half the page the user came to read.
    #[test]
    fn a_cached_page_left_with_the_caret_opens_again_with_none() {
        let device: Arc<NotesKeyboard> = Arc::new(NotesKeyboard::default());
        let seen: Arc<std::sync::Mutex<Vec<&'static str>>> = Arc::default();
        let mut app: Loop<(), NoHooks> = keyboard_loop(&device);
        app.ui.program.go(CachedFieldPage { seen: seen.clone() });
        settle(&mut app);
        tap_the_field(&mut app, 1.0);
        app.redraw();
        assert!(app.ui.program.caret_holder().is_some());
        assert_eq!(device.shown().last(), Some(&true));
        app.back_key();
        app.redraw();
        assert_eq!(device.shown().last(), Some(&false), "Back took the keyboard down");
        settle(&mut app);
        assert_eq!(app.ui.program.cached_page_count(), 1, "the page was cached");
        let calls: usize = device.shown().len();
        app.ui.program.go(CachedFieldPage { seen: seen.clone() });
        settle(&mut app);
        app.redraw();
        assert_eq!(app.ui.program.caret_holder(), None, "the page came back with no caret");
        assert_eq!(device.shown().len(), calls, "and nothing raised the keyboard");
        tap_the_field(&mut app, 2.0);
        app.redraw();
        assert_eq!(device.shown().last(), Some(&true), "a tap does");
    }

    /// A page that leaves while its field holds text typed since the
    /// field took the caret commits that text: its page hears the
    /// field's `change`, then its `left`. A cached page and a page that
    /// is freed alike; text not changed commits nothing.
    ///
    /// Needed because the user who typed a name and pressed Back expects
    /// it kept, as a tap beside the field keeps it: without the commit
    /// the page's code never heard the text.
    #[test]
    fn a_leaving_page_hears_its_fields_change_before_its_left() {
        let device: Arc<NotesKeyboard> = Arc::new(NotesKeyboard::default());
        let seen: Arc<std::sync::Mutex<Vec<&'static str>>> = Arc::default();
        let mut app: Loop<(), NoHooks> = keyboard_loop(&device);
        app.ui.program.go(CachedFieldPage { seen: seen.clone() });
        settle(&mut app);
        tap_the_field(&mut app, 1.0);
        app.redraw();
        device.push_text("");
        device.push_text("kept");
        app.redraw();
        assert_eq!(*seen.lock().unwrap(), Vec::<&str>::new(), "typing commits nothing");
        app.back_key();
        settle(&mut app);
        assert_eq!(*seen.lock().unwrap(), ["change", "left"], "the text committed before the page left");

        // Opened again, tapped, left with nothing typed: no commit.
        app.ui.program.go(CachedFieldPage { seen: seen.clone() });
        settle(&mut app);
        tap_the_field(&mut app, 2.0);
        app.redraw();
        app.back_key();
        settle(&mut app);
        assert_eq!(*seen.lock().unwrap(), ["change", "left", "left"], "nothing typed: nothing committed");

        // A page that is freed when it leaves.
        let freed: Arc<std::sync::Mutex<Vec<EventKind>>> = Arc::default();
        app.ui.program.go(NotesFieldEvents { seen: freed.clone() });
        settle(&mut app);
        tap_the_field(&mut app, 3.0);
        app.redraw();
        device.push_text("");
        device.push_text("also kept");
        app.redraw();
        app.back_key();
        let changes: usize = freed.lock().unwrap().iter().filter(|kind| matches!(kind, EventKind::Change(_))).count();
        assert_eq!(changes, 1, "a freed page hears the commit too");
    }

    /// A finger's tap inside the test page's field (8 epx of padding, a
    /// gap of 120 and 8 of spacing above it; it is 320 by 40).
    fn tap_the_field(app: &mut Loop<(), NoHooks>, time_secs: f64) {
        tap_at(app, PointEpx { x: Epx(20.0), y: Epx(150.0) }, time_secs);
    }

    /// A finger's tap at `at` of the loop's window.
    fn tap_at(app: &mut Loop<(), NoHooks>, at: PointEpx, time_secs: f64) {
        let window_px: PointPx = at * app.px_per_epx();
        for (phase, at_secs) in [(Phase::Down, time_secs), (Phase::Up, time_secs + 0.05)] {
            app.forward_touch(PlatformTouch { phase, finger: 0, window_px, time_secs: at_secs, pressure: 1.0, tool: gogo_ui::Tool::Finger });
        }
    }

    /// The text of the field that holds the caret.
    fn caret_field_text(app: &Loop<(), NoHooks>) -> String {
        app.ui.program.ime_text().expect("a field holds the caret").0
    }

    /// The on-screen keyboard comes up, with the field's text, when a
    /// field takes the caret, and goes down when no field holds it; a
    /// frame in which the caret did not move asks nothing.
    ///
    /// Needed because a phone has no other way to type into a field, and
    /// a loop that asked at every frame raised a keyboard again that the
    /// user had closed.
    #[test]
    fn the_keyboard_comes_up_when_a_field_takes_the_caret_and_goes_down_when_none_holds_it() {
        let device: Arc<NotesKeyboard> = Arc::new(NotesKeyboard::default());
        let mut app: Loop<(), NoHooks> = keyboard_loop(&device);
        app.redraw();
        assert_eq!(device.shown(), Vec::<bool>::new(), "no caret, no call");
        tap_the_field(&mut app, 1.0);
        app.redraw();
        assert_eq!(device.shown().last(), Some(&true), "the field took the caret: up");
        assert_eq!(device.seeds(), vec![(String::new(), 0, 0)], "and the keyboard is handed the field's text, empty here");
        let calls: usize = device.shown().len();
        app.redraw();
        app.redraw();
        assert_eq!(device.shown().len(), calls, "the caret stood still: nothing asked");
        // A tap on the page beside the field takes the caret out of it.
        tap_at(&mut app, PointEpx { x: Epx(20.0), y: Epx(60.0) }, 2.0);
        assert_eq!(app.ui.program.caret_holder(), None);
        app.redraw();
        assert_eq!(device.shown().last(), Some(&false), "no field holds the caret: down");
        assert_eq!(device.shown().len(), calls + 1);
    }

    /// The keyboard's text is written into the field once the keyboard
    /// has answered with the text it was handed, with the caret counted
    /// in letters where Android counts UTF-16 units.
    ///
    /// Needed because the keyboard edits a whole text, not keys: its
    /// every edit comes as the text it now holds.
    #[test]
    fn the_keyboards_text_is_written_into_the_field() {
        let device: Arc<NotesKeyboard> = Arc::new(NotesKeyboard::default());
        let mut app: Loop<(), NoHooks> = keyboard_loop(&device);
        tap_the_field(&mut app, 1.0);
        app.redraw();
        device.push_text("");
        device.push_text("hi \u{1F600}");
        app.redraw();
        // Four letters; the face is two UTF-16 units, so Android's caret
        // said 5.
        assert_eq!(app.ui.program.ime_text(), Some(("hi \u{1F600}".to_string(), 4, 4)));
        assert_eq!(device.seeds().len(), 1, "typing hands the keyboard nothing back");
    }

    /// A text the keyboard sends before it answered with the text it was
    /// handed is dropped: it was on its way from the field the caret
    /// left. Every eighth drop hands the keyboard the field's text again.
    ///
    /// Needed because the keyboard's edits come late: one sent for the
    /// field before would overwrite the field the caret is in now.
    #[test]
    fn a_text_from_before_the_caret_moved_is_dropped() {
        let device: Arc<NotesKeyboard> = Arc::new(NotesKeyboard::default());
        let mut app: Loop<(), NoHooks> = keyboard_loop(&device);
        tap_the_field(&mut app, 1.0);
        app.redraw();
        for _ in 0..8 {
            device.push_text("the field before");
        }
        app.redraw();
        assert_eq!(caret_field_text(&app), "", "none of the eight landed");
        assert_eq!(device.seeds(), vec![(String::new(), 0, 0); 2], "the eighth drop handed the keyboard the field's text again");
        // The answer, then an edit of this field.
        device.push_text("");
        device.push_text("a");
        app.redraw();
        assert_eq!(caret_field_text(&app), "a");
    }

    /// Tab on a hardware keyboard moves the caret to the next field, and
    /// a text the on-screen keyboard sent for the field before, which
    /// comes behind the Tab in the same frame, does not land in the new
    /// field.
    ///
    /// Needed because a frame hands the loop all of the keyboard's
    /// events at once: the Tab moves the caret in the middle of them.
    #[test]
    fn a_text_behind_a_tab_does_not_land_in_the_next_field() {
        let device: Arc<NotesKeyboard> = Arc::new(NotesKeyboard::default());
        let mut app: Loop<(), NoHooks> = keyboard_loop(&device);
        tap_the_field(&mut app, 1.0);
        app.redraw();
        device.push_text("");
        device.push_text("first");
        app.redraw();
        let first_field = app.ui.program.caret_holder();
        // Android's key code of Tab is 61.
        device.events.lock().unwrap().push(PlatformEvent::HardwareKey { code: 61, meta: 0, unicode: 0 });
        device.push_text("first!");
        app.redraw();
        assert!(app.ui.program.caret_holder().is_some() && app.ui.program.caret_holder() != first_field, "the caret is in the second field");
        assert_eq!(caret_field_text(&app), "", "the text sent for the first field was dropped");
        assert_eq!(device.seeds().last(), Some(&(String::new(), 0, 0)), "the keyboard was handed the second field's text");
    }

    /// A keyboard that never answers with the text it was handed is
    /// believed after 32 dropped texts.
    ///
    /// Needed because some keyboards do not answer a text they are
    /// handed: without an end to the drops such a field could never be
    /// typed in.
    #[test]
    fn a_keyboard_that_never_answers_is_believed_after_32_drops() {
        let device: Arc<NotesKeyboard> = Arc::new(NotesKeyboard::default());
        let mut app: Loop<(), NoHooks> = keyboard_loop(&device);
        tap_the_field(&mut app, 1.0);
        app.redraw();
        for _ in 0..32 {
            device.push_text("x");
        }
        app.redraw();
        assert_eq!(caret_field_text(&app), "", "32 dropped");
        device.push_text("xy");
        app.redraw();
        assert_eq!(caret_field_text(&app), "xy", "the 33rd lands");
    }

    /// A keyboard the user closed with Back stays down while the caret
    /// stands in its field, and a tap on the field brings it up again.
    ///
    /// Needed because the caret stays in the field when Back closes the
    /// keyboard: a loop that asked by where the caret is raised the
    /// keyboard again at the next frame.
    #[test]
    fn a_keyboard_closed_with_back_stays_down_until_the_field_is_tapped() {
        let device: Arc<NotesKeyboard> = Arc::new(NotesKeyboard::default());
        let mut app: Loop<(), NoHooks> = keyboard_loop(&device);
        tap_the_field(&mut app, 1.0);
        app.redraw();
        assert!(app.keyboard_shown);
        let calls: usize = device.shown().len();
        device.events.lock().unwrap().push(PlatformEvent::ImeVisibility { visible: false });
        app.redraw();
        app.redraw();
        assert!(!app.keyboard_shown, "the loop knows the keyboard is down");
        assert!(app.ui.program.caret_holder().is_some(), "the caret is still in the field");
        assert_eq!(device.shown().len(), calls, "and nothing raised it again");
        tap_the_field(&mut app, 2.0);
        assert_eq!(device.shown().len(), calls + 1, "the tap asks once");
        assert_eq!(device.shown().last(), Some(&true));
        assert!(app.keyboard_shown);
    }

    /// A change the field made itself (here: all of its text selected)
    /// is handed to the keyboard at the next frame.
    ///
    /// Needed because the keyboard holds its own copy of the text and
    /// the selection: left with the old one, its next edit would put the
    /// old selection back.
    #[test]
    fn a_change_made_in_the_field_is_handed_to_the_keyboard() {
        let device: Arc<NotesKeyboard> = Arc::new(NotesKeyboard::default());
        let mut app: Loop<(), NoHooks> = keyboard_loop(&device);
        tap_the_field(&mut app, 1.0);
        app.redraw();
        device.push_text("");
        device.push_text("hello");
        app.redraw();
        assert_eq!(device.seeds().len(), 1);
        app.ui.program.select_all();
        app.redraw();
        assert_eq!(device.seeds().last(), Some(&("hello".to_string(), 0, 5)));
        assert_eq!(device.seeds().len(), 2);
    }

    /// Key pressed with the keyboard on no page goes to the hooks, and
    /// still counts as program's last input.
    #[test]
    fn a_key_no_page_takes_counts_as_the_programs_last_input() {
        let device: Arc<CountsBackground> = Arc::new(CountsBackground::default());
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(device, options, test_program(), NoHooks);
        app.ui.program.set_now_secs(5.0);
        assert_eq!(app.ui.program.last_input_secs(), 0.0, "no input yet");
        app.key(gogo_ui::Key::Char('j'), Mods::NONE);
        assert_eq!(app.ui.program.last_input_secs(), 5.0);
    }

    /// Page of a program in the loop reads the loop's device.
    #[test]
    fn a_page_reads_the_loops_device() {
        let device: Arc<CountsBackground> = Arc::new(CountsBackground::default());
        let options: StartOptions = StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let app: Loop<(), NoHooks> = Loop::new(device, options, test_program(), NoHooks);
        assert_eq!(app.ui.program.device().local_date(), crate::LocalDate { year: 2026, month: 12, day: 6 });
    }

    /// winit's named keys map to gogo's words; Shift turns Tab back; a
    /// key gogo has no word for maps to none.
    #[test]
    fn keys_map_to_gogos_words() {
        use winit::keyboard::NamedKey;
        assert_eq!(gogo_key(NamedKey::Tab, Mods::NONE), Some(gogo_ui::Key::Tab));
        assert_eq!(gogo_key(NamedKey::Tab, Mods::SHIFT), Some(gogo_ui::Key::TabBack));
        assert_eq!(gogo_key(NamedKey::ArrowDown, Mods::NONE), Some(gogo_ui::Key::Down));
        assert_eq!(gogo_key(NamedKey::Space, Mods::NONE), Some(gogo_ui::Key::Char(' ')));
        assert_eq!(gogo_key(NamedKey::F5, Mods::NONE), None);
        assert_eq!(gogo_key(NamedKey::Escape, Mods::NONE), None, "Escape goes back: the loop's, not a page's");
        // What only a Surface that hears every key, and a Menu, take.
        assert_eq!([NamedKey::F2, NamedKey::ContextMenu, NamedKey::Insert].map(key_no_control_takes), [Some(gogo_ui::Key::F(2)), Some(gogo_ui::Key::Menu), Some(gogo_ui::Key::Insert)]);
    }

    /// Keeps the window open once, and notes what it hears.
    struct KeepsTheWindow(Arc<std::sync::Mutex<Vec<&'static str>>>);

    impl crate::Page<()> for KeepsTheWindow {
        const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
        type Handler = ui::loop_test_page::Handler;

        fn handle(&mut self, _host: &mut crate::Host<'_, ()>, _event: crate::PageEvent<Self::Handler>) {}

        fn may_close(&mut self, _host: &mut crate::Host<'_, ()>) -> bool {
            let mut heard = self.0.lock().unwrap();
            heard.push("may it close");
            heard.len() > 1
        }

        fn quitting(&mut self, _host: &mut crate::Host<'_, ()>) {
            self.0.lock().unwrap().push("quitting");
        }
    }

    /// A page that says no keeps the window: nobody hears that the program
    /// ends. At the next close it is asked again. A page that closes the
    /// window itself ends the loop after the next frame, with no page asked,
    /// and everyone hears the end once.
    ///
    /// Red when the window closes over a page's question, or when a page's
    /// own close loses how the program was left.
    #[test]
    fn a_page_keeps_the_window_open_to_ask() {
        let heard: Arc<std::sync::Mutex<Vec<&'static str>>> = Arc::default();
        let program = || Program::new(&ui::BUILT, (), KeepsTheWindow(heard.clone())).expect("the test page can be shown");
        let options = || StartOptions { hears_earlier_runs: false, ..StartOptions::default() };
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options(), program(), NoHooks);
        assert!(!app.close_asked());
        assert_eq!(*heard.lock().unwrap(), ["may it close"]);
        assert!(app.close_asked(), "asked again");
        assert_eq!(std::mem::take(&mut *heard.lock().unwrap()), ["may it close", "may it close", "quitting"]);

        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), options(), program(), NoHooks);
        for _ in 0..2 {
            // Asked again before the loop has ended.
            app.ui.program.with_page::<KeepsTheWindow>(|_, host| host.platform.close_window());
            app.carry_out_asks();
            assert!(app.exit_requested);
        }
        assert_eq!(*heard.lock().unwrap(), ["quitting"]);
    }

    /// A press on Update closes the window with no page asked, and everyone
    /// hears the end; when the OS refuses, the window stays and the page says
    /// why.
    ///
    /// Red when the window closes over a version that is not in place.
    #[cfg(feature = "updates")]
    #[test]
    fn an_update_closes_the_window_once_it_is_in_place() {
        use crate::updates::{LoopUpdates, in_loop::tests::StandIn};
        let heard: Arc<std::sync::Mutex<Vec<&'static str>>> = Arc::default();
        let press = |refuses: &str| -> Loop<(), NoHooks> {
            let program = Program::new(&ui::BUILT, (), KeepsTheWindow(heard.clone())).expect("the test page can be shown");
            let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), StartOptions { hears_earlier_runs: false, ..StartOptions::default() }, program, NoHooks);
            app.updates = LoopUpdates::new(Arc::new(StandIn { refuses: refuses.to_string(), ..StandIn::default() }), None, std::path::Path::new("."), Waker::with_no_loop());
            app.ui.program.with_page::<KeepsTheWindow>(|_, host| host.updates.install());
            app.carry_out_asks();
            app
        };
        let mut refused: Loop<(), NoHooks> = press("it is in use");
        assert!(!refused.exit_requested && heard.lock().unwrap().is_empty());
        let mut said: Option<String> = None;
        refused.ui.program.with_page::<KeepsTheWindow>(|_, host| said = host.updates.problem().map(str::to_string));
        assert_eq!(said.as_deref(), Some("it is in use"));
        assert!(press("").exit_requested);
        assert_eq!(*heard.lock().unwrap(), ["quitting"]);
    }

    /// A loop that turns without rest asks again for the frame it asked for
    /// once none came for a while; a frame that is just slow, or a loop that
    /// waits, asks for nothing.
    #[test]
    fn a_frame_that_never_came_is_asked_for_again() {
        let now: Instant = Instant::now();
        assert!(is_frame_lost(StartCause::Poll, FRAME_LOST_AFTER * 2));
        assert!(!is_frame_lost(StartCause::Poll, Duration::from_millis(17)));
        assert!(!is_frame_lost(StartCause::ResumeTimeReached { start: now, requested_resume: now }, FRAME_LOST_AFTER * 2));
        assert!(!is_frame_lost(StartCause::WaitCancelled { start: now, requested_resume: None }, FRAME_LOST_AFTER * 2));
    }

    /// A page that draws its window's title bar
    /// (`tests/loop_page/title_bar_test_page.gogo`).
    pub(crate) struct HasTitleBar;

    impl crate::Page<()> for HasTitleBar {
        const PAGE: &'static crate::BuiltPage = &ui::title_bar_test_page::PAGE;
        type Handler = ui::title_bar_test_page::Handler;
        const KIND: crate::PageKind = crate::PageKind::Overlay;

        fn handle(&mut self, _host: &mut crate::Host<'_, ()>, _event: crate::PageEvent<Self::Handler>) {}
    }

    /// A window none of whose pages in view draws a title bar has none, also
    /// after a page was closed.
    ///
    /// Needed because Storvald ended with "a live page": its Settings page
    /// was saved with no title bar while its window was open, a page had
    /// been closed before, and the search for a bar that a page covers read
    /// the closed page.
    ///
    /// Red when that search reads a page that is gone.
    #[test]
    fn a_window_with_no_title_bar_has_none_after_a_page_closed() {
        let mut program: Program<()> = test_program();
        let view: SizeEpx = SizeEpx::new(360.0, 640.0);
        let frames = |program: &mut Program<()>| {
            for _ in 0..4 {
                program.frame(view, 1.0);
            }
        };
        frames(&mut program);
        program.go(crate::FileOnlyPage::new(&ui::loop_test_page::PAGE));
        frames(&mut program);
        assert!(program.back());
        frames(&mut program);
        assert_eq!(program.depth(), 1, "the page that was opened is closed");
        assert_eq!(program.title_bar_part_at(crate::screen::PointEpx::new(100.0, 10.0)), None);
    }

    /// Where the system draws the title bar, the page's buttons for it are
    /// gone, also of a page opened later. A bar that says it stays, stays.
    ///
    /// Red when a window has two rows of them.
    #[test]
    fn a_pages_window_buttons_are_gone_under_the_systems_title_bar() {
        const NAMES: ui::title_bar_test_page::Names = ui::title_bar_test_page::NAMES;
        let mut program: Program<()> = Program::new(&ui::BUILT, (), HasTitleBar).expect("the test page can be shown");
        let view: SizeEpx = SizeEpx::new(360.0, 640.0);
        let heights = |program: &Program<()>| {
            let layout = program.ui().layout().expect("laid out");
            [NAMES.bar, NAMES.minimize, NAMES.maximize, NAMES.close].map(|node| layout.rect(node).h)
        };
        program.frame(view, 0.0);
        assert!(program.has_title_bar());
        assert_eq!(heights(&program), [Epx(40.0); 4]);
        program.keep_systems_title_bar();
        program.frame(view, 0.0);
        assert_eq!(heights(&program), [Epx(40.0), Epx::ZERO, Epx::ZERO, Epx::ZERO], "the bar stays, with no button");
        program.go(HasTitleBar);
        program.frame(view, 0.0);
        assert_eq!((program.depth(), heights(&program)), (2, [Epx(40.0), Epx::ZERO, Epx::ZERO, Epx::ZERO]));
    }

    /// A title bar that says `show_under_system_title_bar_macos_linux=false` takes no room
    /// where the system draws the window's title bar.
    ///
    /// Red when a window shows its title twice: in the system's bar and in
    /// the page's own under it.
    #[test]
    fn a_title_bar_that_says_so_is_gone_under_the_systems_title_bar() {
        const NAMES: ui::dialog_test_page::Names = ui::dialog_test_page::NAMES;
        let mut program: Program<()> = Program::new(&ui::BUILT, (), crate::FileOnlyPage::new(&ui::dialog_test_page::PAGE)).expect("the test page can be shown");
        let view: SizeEpx = SizeEpx::new(360.0, 640.0);
        let tops = |program: &Program<()>| {
            let layout = program.ui().layout().expect("laid out");
            (layout.rect(NAMES.bar).h, layout.rect(NAMES.body).y)
        };
        program.frame(view, 0.0);
        assert_eq!(tops(&program), (Epx(40.0), Epx(40.0)));
        program.keep_systems_title_bar();
        program.frame(view, 0.0);
        assert_eq!(tops(&program), (Epx::ZERO, Epx::ZERO), "the page starts at the window's top");
    }

    /// A press on a title bar's button does what the button says to the
    /// window, with no handler in the page's code. A handler written on the
    /// button (`on:activate=`) runs first.
    ///
    /// Red when a `WindowButton` does nothing: a window with no title bar of
    /// the system's could not be minimized or closed with the mouse.
    #[test]
    fn a_window_buttons_press_does_its_action() {
        const NAMES: ui::title_bar_test_page::Names = ui::title_bar_test_page::NAMES;
        /// Counts the presses its close button's handler heard.
        struct Hears(Arc<std::sync::Mutex<u32>>);
        impl crate::Page<()> for Hears {
            const PAGE: &'static crate::BuiltPage = &ui::title_bar_test_page::PAGE;
            type Handler = ui::title_bar_test_page::Handler;
            fn handle(&mut self, _host: &mut crate::Host<'_, ()>, event: crate::PageEvent<Self::Handler>) {
                match event.handler {
                    ui::title_bar_test_page::Handler::ClosePressed => *self.0.lock().expect("the count") += 1,
                }
            }
        }
        let heard: Arc<std::sync::Mutex<u32>> = Arc::default();
        let mut program: Program<()> = Program::new(&ui::BUILT, (), Hears(heard.clone())).expect("the test page can be shown");
        let view: SizeEpx = SizeEpx::new(360.0, 640.0);
        program.frame(view, 0.0);
        let mut t: f64 = 0.0;
        let mut press = |program: &mut Program<()>, button: gogo_ui::NodeId| {
            t += 1.0;
            program.tap(button, t);
            program.frame(view, 0.0);
            program.take_platform_ask_of_window().map(|(ask, _)| ask)
        };
        assert_eq!(press(&mut program, NAMES.minimize), Some(crate::PlatformAsk::MinimizeWindow));
        assert_eq!(press(&mut program, NAMES.maximize), Some(crate::PlatformAsk::MaximizeOrRestoreWindow));
        assert_eq!(*heard.lock().expect("the count"), 0);
        assert_eq!(press(&mut program, NAMES.close), Some(crate::PlatformAsk::AskToCloseWindow));
        assert_eq!(*heard.lock().expect("the count"), 1, "the button's own handler ran too");
    }

    /// The button that maximizes shows its other sign while the window is as
    /// large as its screen (`when maximized`), also on a page made then.
    ///
    /// Red when the button shows the sign of a window that grows while a
    /// press makes it small again.
    #[test]
    fn a_maximized_window_shows_in_its_title_bars_button() {
        const NAMES: ui::title_bar_test_page::Names = ui::title_bar_test_page::NAMES;
        let mut program: Program<()> = Program::new(&ui::BUILT, (), HasTitleBar).expect("the test page can be shown");
        let view: SizeEpx = SizeEpx::new(360.0, 640.0);
        let signs = |program: &Program<()>| {
            let layout = program.ui().layout().expect("laid out");
            (layout.rect(NAMES.grow).w, layout.rect(NAMES.back).w)
        };
        program.frame(view, 0.0);
        assert_eq!(signs(&program), (Epx(10.0), Epx::ZERO));
        program.set_window_maximized(true);
        program.frame(view, 0.0);
        assert_eq!(signs(&program), (Epx::ZERO, Epx(10.0)));
        program.go(HasTitleBar);
        program.frame(view, 0.0);
        assert_eq!(signs(&program), (Epx::ZERO, Epx(10.0)), "a page made in a maximized window");
        program.set_window_maximized(false);
        program.frame(view, 0.0);
        assert_eq!(signs(&program), (Epx(10.0), Epx::ZERO));
    }

    /// A page asks the window's X of itself: every page is asked, and a yes
    /// ends the loop after the next frame.
    #[test]
    fn a_pages_own_x_asks_the_pages() {
        let heard: Arc<std::sync::Mutex<Vec<&'static str>>> = Arc::default();
        let program = Program::new(&ui::BUILT, (), KeepsTheWindow(heard.clone())).expect("the test page can be shown");
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsClipboard::default()), StartOptions { hears_earlier_runs: false, ..StartOptions::default() }, program, NoHooks);
        for is_yes in [false, true] {
            app.ui.program.with_page::<KeepsTheWindow>(|_, host| host.platform.ask_to_close_window());
            app.carry_out_asks();
            assert_eq!(app.exit_requested, is_yes);
        }
        assert_eq!(*heard.lock().unwrap(), ["may it close", "may it close", "quitting"]);
    }

    /// A waker an app takes in `Hooks::started`, when no loop runs yet,
    /// wakes the loop from another thread once it runs. On Windows, where a
    /// test may have an event loop on its own thread.
    ///
    /// Red when `started` gets a waker that wakes nothing: what a program's
    /// thread had to say then showed at the next move of the mouse.
    #[cfg(windows)]
    #[test]
    fn a_waker_taken_before_the_loop_runs_wakes_it() {
        use winit::platform::pump_events::EventLoopExtPumpEvents;
        use winit::platform::windows::EventLoopBuilderExtWindows;

        struct KeepsWaker(Arc<std::sync::Mutex<Option<Waker>>>);
        impl Hooks<()> for KeepsWaker {
            type GpuStart = NoParts;

            fn gpu_start(&mut self) -> NoParts {
                NoParts
            }

            fn started(&mut self, cx: &mut Cx<'_, ()>) {
                *self.0.lock().unwrap() = Some(cx.waker());
            }
        }

        /// Counts the wakes, in place of the loop's own frames: those need a
        /// window.
        #[derive(Default)]
        struct Counts(u32);
        impl ApplicationHandler<()> for Counts {
            fn resumed(&mut self, _event_loop: &ActiveEventLoop) {}
            fn window_event(&mut self, _event_loop: &ActiveEventLoop, _id: WindowId, _event: WindowEvent) {}
            fn user_event(&mut self, _event_loop: &ActiveEventLoop, _event: ()) {
                self.0 += 1;
            }
        }

        let kept: Arc<std::sync::Mutex<Option<Waker>>> = Arc::default();
        let app: Loop<(), KeepsWaker> = Loop::new(Arc::new(KeepsClipboard::default()), StartOptions { hears_earlier_runs: false, ..StartOptions::default() }, test_program(), KeepsWaker(kept.clone()));
        let waker: Waker = kept.lock().unwrap().take().expect("`started` ran");
        let of_the_program: Waker = app.ui.program.waker();
        waker.wake();
        of_the_program.wake();
        let mut event_loop: EventLoop<()> = EventLoop::builder().with_any_thread(true).build().expect("an event loop");
        let wakes = wakes(&event_loop);
        app.wake.wake_with(move |_| wakes());
        std::thread::spawn(move || {
            waker.wake();
            of_the_program.wake();
        }).join().expect("the thread ends");
        let mut counts: Counts = Counts::default();
        let started: Instant = Instant::now();
        while counts.0 < 2 && started.elapsed() < Duration::from_secs(10) {
            let _ = event_loop.pump_app_events(Some(Duration::from_millis(50)), &mut counts);
        }
        assert_eq!(counts.0, 2, "those before the loop did nothing, those after it came");
    }

    /// Waker that `Program::new_with_waker` hands to `make_app` is program's
    /// own: state that keeps it wakes loop that runs program.
    ///
    /// Red when state gets another waker than program's: what first page
    /// starts with state's waker (a thread, a program inside) then wakes
    /// nothing, and its news shows at next move of mouse.
    #[test]
    fn state_made_with_the_waker_wakes_the_programs_loop() {
        struct KeepsWaker(Waker);
        impl crate::App for KeepsWaker {}

        let program: Program<KeepsWaker> = Program::new_with_waker(&ui::BUILT, KeepsWaker, crate::FileOnlyPage::new(&ui::loop_test_page::PAGE)).expect("the test page can be shown");
        let wake_count: Arc<std::sync::atomic::AtomicU32> = Arc::default();
        let counted: Arc<std::sync::atomic::AtomicU32> = wake_count.clone();
        program.waker().wake_with(move |_| _ = counted.fetch_add(1, Ordering::Relaxed));
        program.app().0.wake();
        assert_eq!(wake_count.load(Ordering::Relaxed), 1, "state's waker is the one the loop wires");
    }

    /// A made program follows its pages' files once told to
    /// (`Program::follow_page_files`), in the folder the build read them from.
    ///
    /// Red when the call follows nothing: a save of a page's file then shows
    /// only after the program is built again.
    #[test]
    fn a_made_program_follows_its_page_files_once_told() {
        let mut program: Program<()> = test_program();
        assert!(!program.follows_page_files(), "a new program reads no file");
        program.follow_page_files();
        // False in a build that follows no file: a release build, or one without
        // the cargo feature `hot-reload`.
        let can_follow: bool = cfg!(debug_assertions) && gogo_ui::reload::Reloader::new(ui::BUILT.tables, gogo_ui::reload::Sources::dir(ui::BUILT.folder)).is_on();
        assert_eq!(program.follows_page_files(), can_follow);
    }

    /// Red when the PC's own font of signs is not found: "a → b" then shows an
    /// empty box.
    #[cfg(any(windows, target_os = "macos"))]
    #[test]
    fn a_pc_has_the_signs_a_page_font_lacks() {
        let mut program: Program<()> = test_program();
        let has_arrow = |program: &Program<()>| program.assets.text.borrow_mut().has_glyph('→');
        assert!(!has_arrow(&program));
        assert!(program.add_symbol_font() && has_arrow(&program));
        assert!(program.add_symbol_font(), "once is enough");
    }

    /// The GPU's thread wakes a loop that has a waker. A scripted run
    /// and a loop with no waker turn until the GPU is there, as they
    /// did.
    #[test]
    fn the_gpu_thread_wakes_a_loop_that_has_a_waker() {
        assert!(gpu_thread_wakes_loop(true, false));
        assert!(!gpu_thread_wakes_loop(false, false), "nothing to wake it with");
        assert!(!gpu_thread_wakes_loop(true, true), "a `--shot` run always turns");
    }

    /// A resize step draws its own frame on Windows once the GPU has
    /// drawn one, and nowhere else.
    #[test]
    fn a_resize_step_draws_its_frame_on_windows_once_the_gpu_draws() {
        assert!(draws_inside_resize_step(true, 1));
        assert!(!draws_inside_resize_step(true, 0), "a start's frames keep their own order");
        assert!(!draws_inside_resize_step(false, 1), "not seen on another system");
    }

    /// Windows starts on Direct3D 12 alone only when nobody named a
    /// backend, the run takes no picture, and that start has not
    /// already failed; no other system does.
    #[test]
    fn windows_starts_on_dx12_alone_unless_a_backend_is_named() {
        let vulkan: Option<wgpu::Backends> = Some(wgpu::Backends::VULKAN);
        assert!(starts_on_dx12_alone(true, None, None, false, false));
        assert!(!starts_on_dx12_alone(false, None, None, false, false), "another system keeps its own start");
        assert!(!starts_on_dx12_alone(true, vulkan, None, false, false), "`--backend vulkan` is used as named");
        assert!(!starts_on_dx12_alone(true, Some(wgpu::Backends::DX12), None, false, false), "a named Direct3D 12 is a plain start, with no second one");
        assert!(!starts_on_dx12_alone(true, None, vulkan, false, false), "`WGPU_BACKEND` is used as named");
        assert!(!starts_on_dx12_alone(true, None, None, true, false), "a `--shot` run keeps wgpu's own choice");
        assert!(!starts_on_dx12_alone(true, None, None, false, true), "a failed start is not tried again");
    }

    /// Android's loop never polls: in the background a polling loop keeps a
    /// CPU core 100 % busy. The desktop
    /// polls between frames and waits only for its idle wait.
    #[test]
    fn the_android_loop_waits_between_frames_and_the_desktop_polls_unless_idle() {
        assert_eq!(control_flow_between_frames(true, false, None), ControlFlow::Wait);
        assert_eq!(control_flow_between_frames(true, true, None), ControlFlow::Wait);
        assert_eq!(control_flow_between_frames(false, true, None), ControlFlow::Wait);
        assert_eq!(control_flow_between_frames(false, false, None), ControlFlow::Poll);
    }

    /// A wheel's notch is one notch, at any screen scale; a touchpad's
    /// 48 epx of travel are one notch, so on a 2x screen 24 pixels are a
    /// quarter of one.
    #[test]
    fn a_touchpad_turns_by_parts_of_a_notch() {
        assert_eq!(wheel_notches(MouseScrollDelta::LineDelta(1.0, -2.0), PxPerEpx(2.0)), (0.0, -2.0), "down, and a little sideways");
        assert_eq!(wheel_notches(MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(-48.0, 24.0)), PxPerEpx(2.0)), (-0.5, 0.0));
        assert_eq!(wheel_notches(MouseScrollDelta::PixelDelta(winit::dpi::PhysicalPosition::new(0.0, 48.0)), PxPerEpx(1.0)), (0.0, 1.0));
    }

    /// A frame that could not draw sleeps to its next try on every road,
    /// never polls: the unpaced loop spun a core.
    #[test]
    fn a_pending_draw_retry_sleeps_the_loop_to_its_time() {
        let at: Instant = Instant::now() + Duration::from_millis(50);
        for (on_android, idle_wait) in [(true, false), (false, false), (false, true)] {
            assert_eq!(control_flow_between_frames(on_android, idle_wait, Some(at)), ControlFlow::WaitUntil(at));
        }
    }

    /// Tries back off from 50 ms, doubling to a 2 s cap, and a drawn frame
    /// starts over — a window that stays undrawable costs one try every
    /// 2 s, and one that recovers is tried again quickly next time.
    #[test]
    fn draw_retries_double_to_two_seconds_and_a_drawn_frame_starts_over() {
        let now: Instant = Instant::now();
        let mut retry: DrawRetry = DrawRetry::new();
        assert!(!retry.is_waiting(now));
        let mut gaps: Vec<u128> = Vec::new();
        for _ in 0..8 {
            retry.back_off(now);
            gaps.push((retry.at.expect("scheduled") - now).as_millis());
        }
        assert_eq!(gaps, [50, 100, 200, 400, 800, 1600, 2000, 2000]);
        assert!(retry.is_waiting(now));
        assert!(!retry.is_waiting(now + Duration::from_secs(3)));
        retry.reset();
        assert_eq!(retry.at, None);
        retry.back_off(now);
        assert_eq!((retry.at.expect("scheduled") - now).as_millis(), 50);
    }

    /// The `lazy_pending()` contract: a lazy image counts from the
    /// frame a draw names it until its pixels are uploaded; nothing else
    /// counts.
    #[test]
    fn lazy_pending_counts_named_lazy_images_until_uploaded() {
        let mut ui = Ui::new(test_program());
        assert_eq!(ui.lazy_pending(), 0, "no draw lists yet — nothing in flight");
        let Some(image) = (0..ui.program.assets().images.len()).map(ImageKey::from_index).find(|k| ui.program.assets().images.is_lazy(*k)) else { panic!("the test page's picture is lazy") };
        assert!(ui.program.assets().images.pending_bytes(image).is_some(), "every lazy image starts as file bytes");
        // A draw naming it puts it in flight …
        let white = gogo_ui::Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 255]);
        let bar: PageId = ui.edit_bar;
        ui.stack.get_mut(bar).draws.push(Draw::Image { rect: gogo_ui::RectEpx::new(0.0, 0.0, 10.0, 10.0), image, tint: white, fit: gogo_ui::Fit::Contain, window: None, sampling: gogo_ui::Sampling::Smooth });
        assert_eq!(ui.lazy_pending(), 1);
        // … and its upload takes it out (the renderer holds the pixels).
        let _ = ui.program.assets_mut().images.take_pending(image);
        assert_eq!(ui.lazy_pending(), 0);
    }

    /// The edit bar is the built-in `edit_bar.gogo` page, composed
    /// topmost. A matured field long-press makes `sync` show
    /// it docked against the field with every button up (a selection
    /// stands, text stands); dropping the raise hides it again. The
    /// field is the loop's test page's, put on the loop's own stack under
    /// the bar for this test.
    #[test]
    fn the_edit_bar_page_shows_docks_and_hides() {
        let mut ui = Ui::new(test_program());
        let size: WholeSizePx = WholeSizePx::new(1080, 2340);
        let px_per_epx: PxPerEpx = PxPerEpx(3.0);
        let bi: PageId = ui.edit_bar;
        let field_page: PageId = ui.stack.add(PageUi::from_static(&ui::loop_test_page::PAGE));
        ui.stack.order_below(field_page, bi);
        ui.relayout_all(size, px_per_epx);
        assert!(ui.stack.get(bi).kept.look().gone(&ui.stack.get(bi).page, gogo_ui::NodeId::new(0)), "the bar boots hidden");
        let field = ui.stack.get(field_page).page.find("field").unwrap();
        let fr = ui.stack.get(field_page).kept.rects()[field.index()];
        let at: PointEpx = PointEpx { x: fr.x + Epx(4.0), y: fr.y + fr.h / 2.0 };
        ui.pointer(Touch::mouse(Phase::Down, at, 0.0, Buttons::PRIMARY), px_per_epx);
        ui.pointer(Touch::mouse(Phase::Up, at, 0.1, Buttons::NONE), px_per_epx);
        for c in "hello world".chars() {
            ui.key(gogo_ui::Key::Char(c), Mods::NONE);
        }
        ui.relayout_all(size, px_per_epx);
        // The long-press door, matured by hand (finger id 7; the
        // machine's own pins cover the timing).
        ui.pointer(Touch { phase: Phase::Down, at, t: 1.0, id: 7, ..Touch::PLAIN }, px_per_epx);
        {
            let p = ui.stack.get_mut(field_page);
            p.input.tick(&p.page, &mut p.runtime, p.kept.frame(), 0.6);
        }
        ui.pointer(Touch { phase: Phase::Up, at, t: 1.7, id: 7, ..Touch::PLAIN }, px_per_epx);
        assert_eq!(ui.stack.get(field_page).runtime.edit_bar, Some(field));
        ui.relayout_all(size, px_per_epx);
        ui.sync_edit_bar(size, px_per_epx);
        let b = ui.stack.get(bi);
        assert!(!b.kept.look().gone(&b.page, gogo_ui::NodeId::new(0)), "the raise shows the bar page");
        let names: EditBarPage = ui.edit_bar_page;
        for n in [names.cut, names.copy, names.paste, names.all] {
            assert!(!b.kept.look().gone(&b.page, n), "selection + text = every button up");
        }
        let bar = b.kept.rects()[names.bar.index()];
        assert!((bar.y + bar.h + gogo_ui::input::EDIT_BAR_GAP_EPX - fr.y).abs() < Epx(0.5), "docked just above the field: bar {bar:?} field {fr:?}");
        assert!((bar.x - fr.x).abs() < Epx(0.5), "left edges aligned");
        // The raise drops (a press elsewhere, blur, an answered button):
        // the bar page hides again.
        ui.dismiss_edit_bar();
        ui.sync_edit_bar(size, px_per_epx);
        let b = ui.stack.get(bi);
        assert!(b.kept.look().gone(&b.page, gogo_ui::NodeId::new(0)), "no raise, no bar");
    }

    /// A shot's `--go` flips a page of the program to the arrangement it
    /// names, and a name no page declares is a miss.
    ///
    /// Needed because a `--page` shot's page stands on the program's
    /// layer: a flip that reached the loop's own pages alone would
    /// picture the page's first arrangement.
    #[test]
    fn go_flips_a_page_of_the_program() {
        use ui::loop_test_page::Arrangement;
        let screen: Screen = test_screen(SIZE_PX);
        let mut ui = Ui::new(test_program());
        ui.frame(0.016, SIZE_PX, &screen, EdgesEpx::default());
        let is_wide = |ui: &Ui<()>| ui.program.ui().runtime.arrangement_is(Arrangement::Wide);
        assert!(!is_wide(&ui), "the page starts in its first arrangement");
        assert!(ui.go("wide"), "the test page declares it");
        assert!(is_wide(&ui), "and is flipped to it");
        assert!(!ui.go("noSuchArrangement"), "a name no page declares is a miss");
    }

    /// A frame hands the program the loop's screen and safe edges, and
    /// the edges alone when only they changed.
    ///
    /// Needed because the program's state and its pages read both off
    /// the program (`DeviceRef::screen`, `DeviceRef::safe`).
    #[test]
    fn a_frame_hands_the_program_the_loops_screen() {
        let screen: Screen = test_screen(SIZE_PX);
        let mut ui = Ui::new(test_program());
        ui.frame(0.016, SIZE_PX, &screen, EdgesEpx::default());
        assert_eq!((*ui.program.screen(), ui.program.safe()), (screen, EdgesEpx::default()));
        let lifted = EdgesEpx { bottom: Epx(120.0), ..EdgesEpx::default() };
        ui.frame(0.016, SIZE_PX, &screen, lifted);
        assert_eq!((*ui.program.screen(), ui.program.safe()), (screen, lifted), "a risen keyboard lifts the safe bottom with no change of the screen");
    }

    /// A page of the program that moves keeps the program busy until it
    /// stands still, and a still program is not busy.
    ///
    /// Needed because the loop sleeps while nothing is busy: asleep, a
    /// page's slide or a tip would stop half way until the next touch.
    #[test]
    fn a_moving_page_keeps_the_program_busy_until_it_stands_still() {
        let screen: Screen = test_screen(SIZE_PX);
        let mut ui = Ui::new(test_program());
        for _ in 0..3 {
            ui.frame(0.016, SIZE_PX, &screen, EdgesEpx::default());
        }
        assert!(!ui.is_program_busy(), "a still page: the loop may sleep");
        assert!(ui.go("wide"));
        ui.frame(0.016, SIZE_PX, &screen, EdgesEpx::default());
        assert!(ui.is_program_busy(), "the field widens over 0.2 s");
        for _ in 0..(0.5_f32 / 0.016) as usize {
            ui.frame(0.016, SIZE_PX, &screen, EdgesEpx::default());
        }
        assert!(!ui.is_program_busy(), "the flip landed: the loop may sleep again");
    }

    /// The loop may sleep only with no finger down, no mouse button
    /// down, nobody typing, and the time frames keep coming until over.
    #[test]
    fn the_loop_may_sleep_with_no_pointer_down_nobody_typing_and_no_input_just_now() {
        let mut awake: Awake = Awake::default();
        assert!(awake.may_sleep(0.0, false, false), "a loop nothing touched");
        assert!(!awake.may_sleep(0.0, true, false), "a mouse button is down");
        assert!(!awake.may_sleep(0.0, false, true), "a field is being typed in");

        // Two fingers: the loop stays awake until both are up, also when
        // the second lift comes as a cancel.
        awake.note_finger(Phase::Down, 0);
        awake.note_finger(Phase::Down, 1);
        awake.note_finger(Phase::Move, 0);
        assert!(!awake.may_sleep(100.0, false, false));
        awake.note_finger(Phase::Up, 0);
        assert!(!awake.may_sleep(100.0, false, false), "one finger is still down");
        awake.note_finger(Phase::Cancel, 1);
        assert!(awake.may_sleep(100.0, false, false));

        // The mouse is the loop's own count, not a finger's bit.
        awake.note_finger(Phase::Down, MOUSE_ID);
        assert!(awake.may_sleep(100.0, false, false));

        // A lift with no press (its down came before the app took
        // touches) clears nothing that is set.
        awake.note_finger(Phase::Down, 3);
        awake.note_finger(Phase::Up, 7);
        assert!(!awake.may_sleep(100.0, false, false));

        // The app is sent away with fingers down: no lift comes.
        awake.drop_fingers();
        assert!(awake.may_sleep(100.0, false, false));

        // Frames keep coming a time after an input; a shorter time asked
        // meanwhile does not cut a longer one short.
        awake.keep_frames(100.0, 3.0);
        awake.keep_frames(100.5, 0.05);
        assert!(!awake.may_sleep(102.9, false, false));
        assert!(awake.may_sleep(103.0, false, false));
    }

    /// A device with a data folder of its own, which says whether the
    /// OS made the app again after it ended it.
    struct KeepsPages {
        folder: std::path::PathBuf,
        was_recreated: bool,
    }

    impl crate::DeviceFacts for KeepsPages {
        fn local_date(&self) -> crate::LocalDate {
            crate::LocalDate { year: 2026, month: 12, day: 6 }
        }
    }

    impl Device for KeepsPages {
        fn name(&self) -> &'static str {
            "test device"
        }

        fn data_dir(&self) -> std::path::PathBuf {
            self.folder.clone()
        }

        fn select_image(&self) {}

        fn capture_camera(&self) {}

        fn save_image_to_gallery(&self, _file_name: &str, _mime_type: &str, _album: &str, _bytes: &[u8]) {}

        fn save_image_to_chosen_place(&self, _file_name: &str, _mime_type: &str, _bytes: &[u8]) {}

        fn was_recreated(&self) -> bool {
            self.was_recreated
        }
    }

    /// The loop's test page as a page that comes back after the OS ended
    /// the program. It keeps nothing.
    struct ComesBack;

    impl crate::Page<()> for ComesBack {
        const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
        type Handler = ui::loop_test_page::Handler;

        fn handle(&mut self, _host: &mut crate::Host<'_, ()>, _event: crate::PageEvent<ui::loop_test_page::Handler>) {}
    }

    impl crate::Restorable<()> for ComesBack {
        type Saved = ();

        fn save(&self, _host: &crate::SaveHost<'_, ()>) {}

        fn restore(_saved: (), _app: &mut ()) -> Option<ComesBack> {
            Some(ComesBack)
        }
    }

    /// The loop writes the program's pages to a file in the device's
    /// data folder when the app is sent away, and a start after the OS
    /// ended the app makes them again from it. A start that is not one
    /// deletes the file, and a run that hears no earlier run neither
    /// writes nor reads it.
    #[test]
    fn the_loop_keeps_the_programs_pages_in_a_file_for_a_start_after_the_os_ended_the_app() {
        let folder: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_saved_pages_test_{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        let file: std::path::PathBuf = folder.join(SAVED_PAGES_FILE);
        let _ = std::fs::remove_file(&file);
        let a_loop = |was_recreated: bool, hears_earlier_runs: bool| -> Loop<(), NoHooks> {
            let mut program: Program<()> = test_program();
            program.restorable::<ComesBack, _>();
            let options: StartOptions = StartOptions { hears_earlier_runs, ..StartOptions::default() };
            Loop::new(Arc::new(KeepsPages { folder: folder.clone(), was_recreated }), options, program, NoHooks)
        };

        // A check's run leaves no file.
        let mut check: Loop<(), NoHooks> = a_loop(false, false);
        check.ui.program.go(ComesBack);
        check.save_pages();
        assert!(!file.exists(), "a run that hears no earlier run writes no file");

        // The user's run: a page over the first one, then the app is
        // sent away.
        let mut first: Loop<(), NoHooks> = a_loop(false, true);
        first.ui.program.go(ComesBack);
        assert_eq!(first.ui.program.depth(), 2);
        first.save_pages();
        assert!(file.exists(), "the pages are written when the app is sent away");

        // A check's run meanwhile does not touch the user's file.
        let mut check: Loop<(), NoHooks> = a_loop(true, false);
        check.restore_pages();
        assert_eq!(check.ui.program.depth(), 1, "a run that hears no earlier run brings no page back");
        assert!(file.exists());

        // The OS ended the app and made it again: the page is back.
        let mut again: Loop<(), NoHooks> = a_loop(true, true);
        assert_eq!(again.ui.program.depth(), 1, "a start opens on the first page");
        again.restore_pages();
        assert_eq!(again.ui.program.depth(), 2, "the page the user left came back");
        assert!(again.ui.program.page::<ComesBack>().is_some());

        // A start from the launcher: the first page alone, and the file
        // is gone, so no later start brings old pages back.
        let mut fresh: Loop<(), NoHooks> = a_loop(false, true);
        fresh.restore_pages();
        assert_eq!(fresh.ui.program.depth(), 1);
        assert!(!file.exists(), "a start that follows no such end deletes the file");

        // The OS made the app again and there is no file: nothing to do.
        let mut none: Loop<(), NoHooks> = a_loop(true, true);
        none.restore_pages();
        assert_eq!(none.ui.program.depth(), 1);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// A page that asks to hear of a folder as it loads, and keeps what
    /// it hears.
    #[cfg(feature = "file_watch")]
    struct HearsOfFiles {
        folder: std::path::PathBuf,
        heard: Vec<std::path::PathBuf>,
    }

    #[cfg(feature = "file_watch")]
    impl crate::Page<()> for HearsOfFiles {
        const PAGE: &'static crate::BuiltPage = &ui::loop_test_page::PAGE;
        type Handler = ui::loop_test_page::Handler;

        fn loaded(&mut self, host: &mut crate::Host<'_, ()>) {
            host.files.watch(&self.folder);
        }

        fn files_changed(&mut self, _host: &mut crate::Host<'_, ()>, changed: &[std::path::PathBuf]) {
            self.heard.extend_from_slice(changed);
        }

        fn handle(&mut self, _host: &mut crate::Host<'_, ()>, _event: crate::PageEvent<ui::loop_test_page::Handler>) {}
    }

    /// The loop watches the folder a page asks for, the program's first
    /// page too, which asks before the loop runs, and a frame tells the
    /// page what another program wrote there.
    #[cfg(feature = "file_watch")]
    #[test]
    fn the_loop_tells_a_page_which_files_changed_on_the_disk() {
        let folder: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_loop_files_test_{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        let program: Program<()> = Program::new(&ui::BUILT, (), HearsOfFiles { folder: folder.clone(), heard: Vec::new() }).expect("the test page can be shown");
        let mut app: Loop<(), NoHooks> = Loop::new(Arc::new(KeepsPages { folder: folder.clone(), was_recreated: false }), StartOptions::default(), program, NoHooks);
        let plan: std::path::PathBuf = folder.join("plan.md");
        std::fs::write(&plan, "# Plan").expect("the file is written");
        let started: std::time::Instant = std::time::Instant::now();
        let mut hear = |wanted: &std::path::PathBuf| {
            while !app.ui.program.page::<HearsOfFiles>().expect("the first page").heard.contains(wanted) {
                assert!(started.elapsed() < std::time::Duration::from_secs(20), "the page heard nothing of {wanted:?}");
                std::thread::sleep(std::time::Duration::from_millis(10));
                app.debug_redraw();
            }
        };
        // A file written before the watch began is in the folder the page
        // is told to look at; one written after it is named.
        hear(&folder);
        std::fs::write(&plan, "# Plan, again").expect("the file is written");
        hear(&plan);
        let _ = std::fs::remove_dir_all(&folder);
    }

    /// Red when a program that has told the outer one that it saved still writes: the
    /// next run, on the same files, has started by then.
    #[test]
    fn a_program_that_has_saved_writes_no_more() {
        const INTO: &str = "TURBODOT_TEST_SAVED_INTO";
        if let Some(folder) = std::env::var_os(INTO).map(std::path::PathBuf::from) {
            // The program that ends, which is this test again.
            crate::panic::note_panics(folder.join(crate::notes_on_disk::CRASH_FILE));
            crate::notes_on_disk::log_to_folder(&folder);
            log::warn!("it ends");
            Saved { outer: None, gfx: None }.let_go();
            log::warn!("the GPU is gone");
            let _ = std::thread::spawn(|| panic!("too late")).join();
            return;
        }
        let folder: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_saved_test_{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        let run = std::process::Command::new(std::env::current_exe().unwrap()).args(["--exact", "start::tests::a_program_that_has_saved_writes_no_more"]).env(INTO, &folder).output().expect("the test starts again");
        assert!(run.status.success(), "{run:?}");
        let written: Vec<(String, String)> = std::fs::read_dir(&folder).unwrap().map(|file| file.unwrap().path()).map(|file| (file.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&file).unwrap())).collect();
        assert!(matches!(&written[..], [(name, log)] if name == "log.txt" && log.ends_with("it ends\n") && log.lines().count() == 1), "{written:?}");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
