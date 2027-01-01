//! What each picture of a window shows, so that a frame paints only what
//! changed in the one it is given.
//!
//! Needed because the GPU's time for a frame goes by the pixels it paints: a
//! ring that turns beside a chat's name painted all of a 4K window sixty times
//! a second.
//!
//! A window has two or three pictures that take turns on the screen, and the
//! one a frame is given shows a frame from two or three before. What each shows
//! is kept here as `FrameCells`, under a number written on the picture itself.
//!
//! On Direct3D 12 alone, and only where a picture keeps its pixels through the
//! others' turns (`keeps_pixels`): turbodot-wgpu asks for that.
//! Anywhere else each frame is painted whole.

use std::time::{Duration, Instant};

use gogo_wgpu::{ChangedParts, FrameCells, Parts, UiRenderer};

use crate::DebugPainting;

/// The most pictures kept. A window has fewer; those of its last size are
/// among them for a while.
const MOST_PICTURES: usize = 6;

/// How long a part flashes, and how strong it starts
/// (`DebugPainting::flash_repaints`).
const FLASH_TIME: Duration = Duration::from_millis(500);
const FLASH_STRENGTH: f32 = 0.35;

/// The pictures of one window (`Gfx::pictures`).
#[derive(Default)]
pub(super) struct WindowPictures {
    /// In the order they were given to a frame: the last one is on the screen.
    pictures: Vec<WindowPicture>,
    /// The number of the picture numbered last.
    last_id: u64,
    /// The cells of the frame being planned. Kept so that a frame allocates
    /// nothing for them.
    cells: FrameCells,
    /// `None` while nobody asks to see what is painted anew.
    flashes: Option<Box<Flashes>>,
}

struct WindowPicture {
    id: u64,
    shows: FrameCells,
}

/// The parts of a window that flash (`DebugPainting::flash_repaints`).
#[derive(Default)]
struct Flashes {
    /// What the last frame showed, without the flashes over it.
    shown: FrameCells,
    /// Each part, and when a frame painted it.
    parts: Vec<([u32; 4], Instant)>,
}

impl Flashes {
    /// Notes that a frame painted `part` anew at `now`: it flashes in place of
    /// the older ones under it.
    fn add(&mut self, part: [u32; 4], now: Instant) {
        let [x, y, w, h] = part;
        self.parts.retain(|([old_x, old_y, old_w, old_h], _)| !(x <= *old_x && y <= *old_y && x + w >= old_x + old_w && y + h >= old_y + old_h));
        self.parts.push((part, now));
    }
}

/// How a frame gets into a picture, and onto the screen with it.
pub(super) struct FramePlan {
    /// The parts of the picture to paint.
    pub paint: ChangedParts,
    /// The parts of the screen that change, for `present`.
    pub damage: ChangedParts,
    /// What to paint over the frame, for `UiRenderer::debug_render_flashes`.
    pub flashes: Vec<([u32; 4], f32)>,
}

impl FramePlan {
    const WHOLE: FramePlan = FramePlan { paint: ChangedParts::Whole, damage: ChangedParts::Whole, flashes: Vec::new() };
}

/// Shows `frame`, the picture a frame was painted into, and tells Windows
/// which parts of the screen it changes (`FramePlan::damage`): it puts only
/// those together again.
pub(super) fn present(queue: &wgpu::Queue, frame: wgpu::SurfaceTexture, damage: &ChangedParts) {
    let ChangedParts::Parts(parts) = damage else {
        queue.present(frame);
        return;
    };
    // With no rectangle wgpu takes the whole window as changed: the first one
    // stays the smallest there is when nothing did.
    let mut rects: [wgpu::Rect<u32>; Parts::MOST] = [wgpu::Rect { x: 0, y: 0, w: 1, h: 1 }; Parts::MOST];
    for (rect, &[x, y, w, h]) in rects.iter_mut().zip(parts.iter()) {
        *rect = wgpu::Rect { x, y, w, h };
    }
    queue.present_with_damage(frame, &rects[..parts.len().max(1)]);
}

/// Whether the parts of a picture can be painted, and the rest left as it is:
/// `ui`'s pages cover every pixel, or `background` under them does, which is
/// then put under each part (`UiRenderer::fill_parts`).
///
/// Gotcha: never in a picture with more than 8 bits a channel, where the color
/// of a clear and the one of a box are not the same.
fn can_paint_parts(ui: &UiRenderer, background: wgpu::Color) -> bool {
    has_8_bits_a_channel(ui) && (ui.is_every_pixel_opaque() || background.a >= 1.0)
}

/// Whether the pictures `ui` draws into hold 8 bits a channel.
pub(super) fn has_8_bits_a_channel(ui: &UiRenderer) -> bool {
    matches!(ui.target_format(), wgpu::TextureFormat::Rgba8Unorm | wgpu::TextureFormat::Bgra8Unorm)
}

impl WindowPictures {
    /// Plans how the frame `ui` prepared gets into `texture`, and notes that
    /// it is there: the caller paints and presents it.
    ///
    /// Needed once a frame, after `UiRenderer::prepare_pages`.
    ///
    /// `surface`: the one `texture` is a picture of; `None` for a picture of
    /// an outer program.
    ///
    /// `background`: the color behind the pages.
    ///
    /// Gotcha: a picture is painted whole when it is new here (the window's
    /// first frames, a new size), and when what is behind the window shows
    /// through the pages (`can_paint_parts`).
    pub fn plan_frame(&mut self, ui: &UiRenderer, surface: Option<&wgpu::Surface<'static>>, texture: &wgpu::Texture, background: wgpu::Color, debug: DebugPainting) -> FramePlan {
        let mut plan: FramePlan = match self.plan_parts(ui, surface.filter(|_| !debug.repaint_everything), texture, background) {
            Some(plan) => plan,
            // Nobody notes what the pictures show now.
            None => {
                self.pictures.clear();
                FramePlan::WHOLE
            }
        };
        if debug.flash_repaints {
            self.flash(ui, &mut plan);
        } else {
            self.flashes = None;
        }
        plan
    }

    /// Whether a part of the window flashes: the next frame has it fainter, or
    /// gone.
    pub fn is_flashing(&self) -> bool {
        self.flashes.as_ref().is_some_and(|flashes| !flashes.parts.is_empty())
    }

    /// Has the parts flash that `plan` paints because the pages changed there.
    ///
    /// Gotcha: a part painted because a flash on it fades does not flash again,
    /// or none would ever end.
    ///
    /// Mechanism: what lies under a flash is counted as unknown in the picture
    /// that gets it, so that picture's next turn paints it clean.
    fn flash(&mut self, ui: &UiRenderer, plan: &mut FramePlan) {
        let now: Instant = Instant::now();
        let flashes: &mut Flashes = self.flashes.get_or_insert_default();
        let mut shows = FrameCells::default();
        ui.fill_frame_cells(&mut shows);
        match (shows.changed_since(&flashes.shown), &plan.paint) {
            (ChangedParts::Parts(parts), _) if parts.is_empty() => {}
            (ChangedParts::Parts(parts), ChangedParts::Parts(_)) => parts.iter().for_each(|part| flashes.add(*part, now)),
            _ => flashes.add([0, 0, ui.screen().w, ui.screen().h], now),
        }
        flashes.shown = shows;
        flashes.parts.retain(|(_, since)| now - *since < FLASH_TIME);
        plan.flashes = flashes.parts.iter().map(|(part, since)| (*part, FLASH_STRENGTH * (1.0 - (now - *since).as_secs_f32() / FLASH_TIME.as_secs_f32()))).collect();
        if let Some(picture) = self.pictures.last_mut() {
            plan.flashes.iter().for_each(|(part, _)| picture.shows.forget(*part));
        }
    }

    /// `plan_frame`, with no debug view.
    ///
    /// Returns `None` where it cannot be known what a picture shows.
    fn plan_parts(&mut self, ui: &UiRenderer, surface: Option<&wgpu::Surface<'static>>, texture: &wgpu::Texture, background: wgpu::Color) -> Option<FramePlan> {
        // A picture of an outer program may be larger than the pages.
        let is_as_large: bool = (ui.screen().w, ui.screen().h) == (texture.width(), texture.height());
        if !is_as_large || !surface.is_some_and(keeps_pixels) {
            return None;
        }
        let id: u64 = number_on(texture, self.last_id + 1)?;
        self.last_id = self.last_id.max(id);
        ui.fill_frame_cells(&mut self.cells);
        let known: Option<usize> = self.pictures.iter().position(|picture| picture.id == id);
        let damage: ChangedParts = match self.pictures.last() {
            Some(on_screen) if known.is_some() => self.cells.changed_since(&on_screen.shows),
            _ => ChangedParts::Whole,
        };
        let mut picture: WindowPicture = match known {
            Some(at) => self.pictures.remove(at),
            None => WindowPicture { id, shows: FrameCells::default() },
        };
        let paint: ChangedParts = if can_paint_parts(ui, background) { self.cells.changed_since(&picture.shows) } else { ChangedParts::Whole };
        std::mem::swap(&mut picture.shows, &mut self.cells);
        if self.pictures.len() >= MOST_PICTURES {
            self.pictures.remove(0);
        }
        self.pictures.push(picture);
        Some(FramePlan { paint, damage, flashes: Vec::new() })
    }
}

/// Whether a picture of `surface` still holds, when it is handed out again,
/// what was painted into it.
///
/// Needed because Windows promises it for one kind of window alone
/// (`DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL`), and wgpu makes another
/// (`FLIP_DISCARD`): there a part that was not painted may show anything.
/// Many drivers keep the pixels all the same, so a try on one PC tells nothing.
#[cfg(target_os = "windows")]
fn keeps_pixels(surface: &wgpu::Surface<'static>) -> bool {
    // SAFETY: the swapchain is asked how it was made, and nothing else.
    let Some(dx12_surface) = (unsafe { surface.as_hal::<wgpu::hal::api::Dx12>() }) else { return false };
    let Some(swapchain) = dx12_surface.swap_chain() else { return false };
    // SAFETY: `swapchain` is wgpu's live swapchain.
    unsafe { swapchain.GetDesc1() }.is_ok_and(|made| made.SwapEffect == windows::Win32::Graphics::Dxgi::DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL)
}

#[cfg(not(target_os = "windows"))]
fn keeps_pixels(_surface: &wgpu::Surface<'static>) -> bool {
    false
}

/// The number written on `texture`'s Direct3D 12 resource, `next` when it had
/// none: it has it from here on.
///
/// Needed to tell a window's pictures from each other: wgpu hands out a new
/// `wgpu::Texture` each frame. The address of the resource would not do: a
/// window of a new size has new pictures, which may lie where the old ones
/// did.
///
/// Returns `None` on another backend, and when the driver refuses.
#[cfg(target_os = "windows")]
fn number_on(texture: &wgpu::Texture, next: u64) -> Option<u64> {
    use std::ffi::c_void;
    use windows::core::GUID;

    /// The name of the number among the data programs put on a resource.
    const WINDOW_PICTURE: GUID = GUID::from_u128(0x5b0e_4c1a_93d2_4f7e_a1c6_2d84_f09b_7e35);
    // SAFETY: a number is read from the resource or put on it: nothing of
    // wgpu's is destroyed, or put in a state wgpu does not know.
    let hal_texture = unsafe { texture.as_hal::<wgpu::hal::api::Dx12>() }?;
    let resource = unsafe { hal_texture.raw_resource() };
    let mut number: u64 = 0;
    let mut size: u32 = size_of::<u64>() as u32;
    // SAFETY: `number` has the `size` bytes the call may write, and both live
    // through it.
    let is_read: bool = unsafe { resource.GetPrivateData(&WINDOW_PICTURE, &mut size, Some((&raw mut number).cast::<c_void>())) }.is_ok();
    if is_read && size == size_of::<u64>() as u32 && number != 0 {
        return Some(number);
    }
    // SAFETY: the call copies the number, which lives through it.
    unsafe { resource.SetPrivateData(&WINDOW_PICTURE, size_of::<u64>() as u32, Some((&raw const next).cast::<c_void>())) }.ok()?;
    Some(next)
}

#[cfg(not(target_os = "windows"))]
fn number_on(_texture: &wgpu::Texture, _next: u64) -> Option<u64> {
    None
}

#[cfg(all(test, target_os = "windows"))]
mod tests {
    use std::num::NonZeroIsize;

    use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, Epx, PxPerEpx, RectEpx, WholeSizePx};
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP};
    use winit::raw_window_handle::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};

    use super::*;

    const SIZE: WholeSizePx = WholeSizePx::new(700, 500);
    /// The page's color and the box's, as the window's pictures hold them.
    const PAGE_BGRA: [u8; 4] = [90, 60, 20, 255];
    const BOX_BGRA: [u8; 4] = [10, 200, 250, 255];

    /// A window of this process that is never shown, with a page of one color
    /// and a box of 30 px on it: the color is the page's own box, or the one
    /// behind the page. It has no event loop.
    struct HiddenWindow {
        hwnd: isize,
        /// `None` once dropped: it goes before its window.
        surface: Option<wgpu::Surface<'static>>,
        device: wgpu::Device,
        queue: wgpu::Queue,
        size: WholeSizePx,
        has_page_box: bool,
        ui: UiRenderer,
        pictures: WindowPictures,
        page: gogo_ui::Page,
        text: gogo_text::TextEngine,
    }

    impl HiddenWindow {
        fn new() -> HiddenWindow {
            let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
            descriptor.backends = wgpu::Backends::DX12;
            let instance = wgpu::Instance::new(descriptor);
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            // SAFETY: a plain window of Windows' own class, destroyed when
            // this is dropped, on the same thread.
            let hwnd: isize = unsafe { CreateWindowExW(0, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, SIZE.w as i32, SIZE.h as i32, 0, 0, 0, std::ptr::null()) };
            let handle = Win32WindowHandle::new(NonZeroIsize::new(hwnd).expect("a window"));
            // SAFETY: the window outlives the surface.
            let surface: wgpu::Surface<'static> = unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(RawDisplayHandle::Windows(WindowsDisplayHandle::new())), raw_window_handle: RawWindowHandle::Win32(handle) }) }.expect("a surface");
            let adapter: wgpu::Adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })).expect("this test needs a GPU adapter with Direct3D 12");
            let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("a device of that adapter");
            let ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Bgra8Unorm, None);
            let mut window = HiddenWindow { hwnd, surface: Some(surface), device, queue, size: SIZE, has_page_box: true, ui, pictures: WindowPictures::default(), page: gogo_ui::compile("View page { }", &|_| None).page, text: gogo_text::TextEngine::without_fonts() };
            window.resize(SIZE);
            window
        }

        fn resize(&mut self, size: WholeSizePx) {
            self.size = size;
            let config = wgpu::SurfaceConfiguration { usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, format: wgpu::TextureFormat::Bgra8Unorm, color_space: wgpu::SurfaceColorSpace::Auto, width: size.w, height: size.h, present_mode: wgpu::PresentMode::Fifo, desired_maximum_frame_latency: 2, alpha_mode: wgpu::CompositeAlphaMode::Opaque, view_formats: Vec::new() };
            assert!(crate::start::configure_surface(&self.device, self.surface.as_ref().expect("a surface"), &config));
        }

        /// Shows a frame with the box at `at`, painted as its plan says.
        ///
        /// Returns the plan, and the picture's pixels, four bytes each.
        fn show_frame(&mut self, at: [u32; 2], debug: DebugPainting) -> (FramePlan, Vec<[u8; 4]>) {
            let size: WholeSizePx = self.size;
            let square = |rect: RectEpx, [blue, green, red, alpha]: [u8; 4]| Draw::Quad { rect, color: Color_Straight_Srgb_4xU8_RGBA([red, green, blue, alpha]), corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA([0; 4]) };
            let draws: [Draw; 2] = [square(RectEpx::new(0.0, 0.0, size.w as f32, size.h as f32), PAGE_BGRA), square(RectEpx::new(at[0] as f32, at[1] as f32, 30.0, 30.0), BOX_BGRA)];
            let draws: &[Draw] = &draws[usize::from(!self.has_page_box)..];
            let [blue, green, red, _]: [f64; 4] = PAGE_BGRA.map(|part| f64::from(part) / 255.0);
            let background = wgpu::Color { r: red, g: green, b: blue, a: 1.0 };
            self.ui.prepare(&self.device, &self.queue, draws, PxPerEpx(1.0), size, &self.page, &mut self.text);
            let surface: &wgpu::Surface<'static> = self.surface.as_ref().expect("a surface");
            let shown: wgpu::SurfaceTexture = match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(shown) | wgpu::CurrentSurfaceTexture::Suboptimal(shown) => shown,
                other => panic!("{other:?}"),
            };
            let plan: FramePlan = self.pictures.plan_frame(&self.ui, Some(surface), &shown.texture, background, debug);
            let mut encoder: wgpu::CommandEncoder = self.device.create_command_encoder(&Default::default());
            {
                let view: wgpu::TextureView = shown.texture.create_view(&Default::default());
                let load: wgpu::LoadOp<wgpu::Color> = match &plan.paint {
                    ChangedParts::Whole if !self.ui.is_every_pixel_opaque() => wgpu::LoadOp::Clear(background),
                    // SAFETY: every pixel is painted, now or in a frame before.
                    _ => wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() }),
                };
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
                match &plan.paint {
                    ChangedParts::Whole => self.ui.render(&mut pass),
                    ChangedParts::Parts(parts) => {
                        if !self.ui.is_every_pixel_opaque() {
                            self.ui.fill_parts(&self.device, &self.queue, &mut pass, parts, background);
                        }
                        self.ui.render_parts(&mut pass, parts, &mut |_, _| {});
                    }
                }
                self.ui.debug_render_flashes(&self.device, &self.queue, &mut pass, &plan.flashes);
            }
            let buffer: wgpu::Buffer = crate::start::copy_frame_to_buffer(&self.device, &mut encoder, &shown.texture, size.w, size.h);
            self.queue.submit([encoder.finish()]);
            present(&self.queue, shown, &plan.damage);
            buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(10)) }).expect("the GPU answers within ten seconds");
            let bytes = buffer.slice(..).get_mapped_range().expect("the read is mapped");
            let rows = bytes.chunks(bytes.len() / size.h as usize);
            let pixels: Vec<[u8; 4]> = rows.flat_map(|row| row[..size.w as usize * 4].as_chunks::<4>().0.to_vec()).collect();
            (plan, pixels)
        }

        /// The first pixel of `pixels` that is not the page's or the box's at
        /// `at`, whichever is there.
        fn first_wrong(&self, pixels: &[[u8; 4]], at: [u32; 2]) -> Option<(u32, u32)> {
            let wrong: usize = pixels.iter().enumerate().position(|(i, pixel)| {
                let (x, y): (u32, u32) = (i as u32 % self.size.w, i as u32 / self.size.w);
                let is_in_box: bool = (at[0]..at[0] + 30).contains(&x) && (at[1]..at[1] + 30).contains(&y);
                *pixel != if is_in_box { BOX_BGRA } else { PAGE_BGRA }
            })?;
            Some((wrong as u32 % self.size.w, wrong as u32 / self.size.w))
        }
    }

    impl Drop for HiddenWindow {
        fn drop(&mut self) {
            self.surface = None;
            // SAFETY: the window `new` made, on this thread.
            unsafe { DestroyWindow(self.hwnd) };
        }
    }

    /// A box that moves over a page, painted in a real window's pictures by
    /// the parts that changed: each picture shows the frame whole, after the
    /// window got another size too. The same for a page with no box of its own,
    /// over the color behind it.
    ///
    /// Needed because the parts not painted are what Windows and wgpu left in
    /// the picture. Red when either clears a picture between two frames, or
    /// when two pictures are taken for one: the box is then seen in several
    /// places.
    #[test]
    #[ignore = "makes a hidden window, needs a GPU"]
    fn a_window_painted_by_its_changed_parts_shows_each_frame() {
        let mut window = HiddenWindow::new();
        for frame in 0..60_u32 {
            if frame == 20 {
                window.resize(WholeSizePx::new(640, 420));
            }
            if frame == 40 {
                window.has_page_box = false;
                window.resize(SIZE);
            }
            let at: [u32; 2] = [20 + frame % 7 * 90, 30 + frame % 5 * 80];
            let (plan, pixels): (FramePlan, Vec<[u8; 4]>) = window.show_frame(at, DebugPainting::default());
            // The three pictures of a size are new once.
            let is_new: bool = frame % 20 < 3;
            assert_eq!((plan.paint == ChangedParts::Whole, plan.damage == ChangedParts::Whole), (is_new, is_new), "frame {frame}: {:?}", plan.paint);
            assert_eq!(window.first_wrong(&pixels, at), None, "frame {frame}, painted {:?}", plan.paint);
        }
    }

    /// A page that leaves a strip free is painted by its parts over a solid
    /// color, and whole over a see-through one and in a picture of more than 8
    /// bits a channel: there the strip would keep an older frame.
    #[test]
    #[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
    fn a_page_is_painted_by_its_parts_over_a_solid_color() {
        let gpu: crate::gpu::Gpu = crate::gpu::Gpu::new().expect("this test needs a GPU adapter");
        let page: gogo_ui::Page = gogo_ui::compile("View page { }", &|_| None).page;
        let color = Color_Straight_Srgb_4xU8_RGBA(BOX_BGRA);
        let can = |format: wgpu::TextureFormat, height: f32, alpha: f64| -> bool {
            let mut ui: UiRenderer = UiRenderer::new(&gpu.device, format, None);
            let page_color = Draw::Quad { rect: RectEpx::new(0.0, 0.0, SIZE.w as f32, height), color, corner: Epx(0.0), border: Epx(0.0), border_color: color };
            ui.prepare(&gpu.device, &gpu.queue, &[page_color], PxPerEpx(1.0), SIZE, &page, &mut gogo_text::TextEngine::without_fonts());
            can_paint_parts(&ui, wgpu::Color { a: alpha, ..wgpu::Color::BLACK })
        };
        let (format, height): (wgpu::TextureFormat, f32) = (wgpu::TextureFormat::Bgra8Unorm, SIZE.h as f32);
        assert!(can(format, height, 1.0) && can(format, height, 0.0), "the page covers all of it");
        assert!(can(format, height - 10.0, 1.0), "the color behind the page fills the strip");
        assert!(!can(format, height - 10.0, 0.5), "what was there shows through it");
        assert!(!can(wgpu::TextureFormat::Rgba16Float, height, 1.0));
    }

    /// The parts a frame painted anew flash, each for half a second, and leave
    /// nothing behind. A frame that changes nothing adds no flash, and with
    /// everything repainted the whole window flashes.
    ///
    /// Red when the picture under a flash counts as clean: the color stays on
    /// the window.
    #[test]
    #[ignore = "makes a hidden window, needs a GPU"]
    fn the_parts_painted_anew_flash_and_leave_nothing() {
        const FLASH: DebugPainting = DebugPainting { repaint_everything: false, flash_repaints: true };
        let mut window = HiddenWindow::new();
        let whole: [u32; 4] = [0, 0, SIZE.w, SIZE.h];
        for _ in 0..4 {
            window.show_frame([20, 30], DebugPainting::default());
        }
        let parts = |plan: &FramePlan| -> Vec<[u32; 4]> { plan.flashes.iter().map(|(part, _)| *part).collect() };
        // All of it once, as the view is turned on.
        assert_eq!(parts(&window.show_frame([20, 30], FLASH).0), [whole]);
        std::thread::sleep(FLASH_TIME);
        let (plan, pixels): (FramePlan, Vec<[u8; 4]>) = window.show_frame([20, 30], FLASH);
        assert!(plan.flashes.is_empty() && !window.pictures.is_flashing());
        assert_eq!(window.first_wrong(&pixels, [20, 30]), None, "the flash is gone");

        let (plan, pixels): (FramePlan, Vec<[u8; 4]>) = window.show_frame([50, 30], FLASH);
        assert_eq!(parts(&plan), [[0, 0, 128, 128]], "the box moved within one cell");
        assert_eq!(window.first_wrong(&pixels, [50, 30]), Some((0, 0)), "the part has the flash's color");
        assert_eq!(pixels[300], PAGE_BGRA, "and the rest has not");
        let strength: f32 = plan.flashes[0].1;
        let (plan, _): (FramePlan, Vec<[u8; 4]>) = window.show_frame([50, 30], FLASH);
        assert_eq!(parts(&plan), [[0, 0, 128, 128]], "no change, no flash more");
        assert!(plan.flashes[0].1 < strength, "it fades");
        std::thread::sleep(FLASH_TIME);
        for picture in 0..3 {
            let (_, pixels): (FramePlan, Vec<[u8; 4]>) = window.show_frame([50, 30], FLASH);
            assert_eq!(window.first_wrong(&pixels, [50, 30]), None, "picture {picture}");
        }

        let everything = DebugPainting { repaint_everything: true, ..FLASH };
        let (plan, _): (FramePlan, Vec<[u8; 4]>) = window.show_frame([20, 30], everything);
        assert_eq!((plan.paint == ChangedParts::Whole, parts(&plan)), (true, vec![whole]));
        // Turned off in the middle of a flash.
        for picture in 0..3 {
            let (_, pixels): (FramePlan, Vec<[u8; 4]>) = window.show_frame([20, 30], DebugPainting::default());
            assert_eq!(window.first_wrong(&pixels, [20, 30]), None, "picture {picture}");
        }
    }
}
