//! What a window's last frames showed, so that a frame paints only what changed
//! in the picture it is given.
//!
//! Needed because the GPU's time for a frame goes by the pixels it paints: a
//! ring that turns beside a chat's name painted all of a 4K window sixty times
//! a second.
//!
//! A window has one picture or several that take turns on the screen, and the
//! one a frame is given shows an earlier frame: wgpu says which
//! (`wgpu::SurfaceTexture::age`). What each of the last ones showed is kept
//! here as `FrameCells`.

use std::time::{Duration, Instant};

use gogo_wgpu::{ChangedParts, FrameCells, Parts, UiRenderer};

use crate::DebugPainting;

/// How many frames are kept. A window has fewer pictures, so none of them shows
/// an older one.
const FRAMES_KEPT: usize = 6;

/// How long a part flashes, and how strong it starts
/// (`DebugPainting::flash_repaints`).
const FLASH_TIME: Duration = Duration::from_millis(500);
const FLASH_STRENGTH: f32 = 0.35;

/// What the last frames of one window showed (`Gfx::pictures`).
#[derive(Default)]
pub(super) struct WindowPictures {
    /// One for each frame presented, the last one at the end: it is on the
    /// screen.
    shown: Vec<FrameCells>,
    /// The cells of the frame being painted.
    cells: FrameCells,
    /// `None` while nobody asks to see what is painted anew.
    flashes: Option<Box<Flashes>>,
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
    /// Plans how the frame `ui` prepared gets into a window's picture.
    ///
    /// Needed once a frame, after `UiRenderer::prepare_pages`. `present` notes
    /// that the frame is shown.
    ///
    /// `age`: the picture's (`wgpu::SurfaceTexture::age`); `None` for a picture of an outer
    /// program, which is always painted whole.
    ///
    /// `background`: the color behind the pages.
    ///
    /// Gotcha: a picture is painted whole when nobody knows what it shows (the
    /// window's first frames, a new size), and when what is behind the window
    /// shows through the pages (`can_paint_parts`).
    pub fn plan_frame(&mut self, ui: &UiRenderer, age: Option<u32>, background: wgpu::Color, debug: DebugPainting) -> FramePlan {
        let mut plan: FramePlan = FramePlan::WHOLE;
        if let Some(age) = age {
            ui.fill_frame_cells(&mut self.cells);
            let in_picture: Option<&FrameCells> = (age as usize).checked_sub(1).and_then(|newer| self.shown.iter().nth_back(newer));
            if !debug.repaint_everything && let (Some(in_picture), Some(on_screen)) = (in_picture, self.shown.last()) {
                plan.damage = self.cells.changed_since(on_screen);
                if can_paint_parts(ui, background) {
                    plan.paint = self.cells.changed_since(in_picture);
                }
            }
        }
        if debug.flash_repaints {
            self.flash(ui, &mut plan);
        } else {
            self.flashes = None;
        }
        plan
    }

    /// Shows `frame`, the picture `plan_frame`'s frame was painted into, and
    /// tells the system which parts of the screen it changes
    /// (`FramePlan::damage`): it puts only those together again.
    pub fn present(&mut self, queue: &wgpu::Queue, frame: wgpu::SurfaceTexture, damage: &ChangedParts) {
        // The oldest one's memory holds the next frame's cells.
        let mut cells: FrameCells = if self.shown.len() < FRAMES_KEPT { FrameCells::default() } else { self.shown.remove(0) };
        std::mem::swap(&mut cells, &mut self.cells);
        self.shown.push(cells);
        let ChangedParts::Parts(parts) = damage else {
            queue.present(frame);
            return;
        };
        // With no rectangle wgpu takes the whole window as changed: the first
        // one stays the smallest there is when nothing did.
        let mut rects: [wgpu::Rect<u32>; Parts::MOST] = [wgpu::Rect { x: 0, y: 0, w: 1, h: 1 }; Parts::MOST];
        for (rect, &[x, y, w, h]) in rects.iter_mut().zip(parts.iter()) {
            *rect = wgpu::Rect { x, y, w, h };
        }
        queue.present_with_damage(frame, &rects[..parts.len().max(1)]);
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
        for (part, _) in &plan.flashes {
            self.cells.forget(*part);
        }
    }
}

#[cfg(all(test, any(target_os = "windows", target_os = "macos")))]
mod tests {
    use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, Epx, PxPerEpx, RectEpx, WholeSizePx};

    use super::*;

    const SIZE: WholeSizePx = WholeSizePx::new(700, 500);
    /// The page's color and the box's, as the window's pictures hold them.
    const PAGE_BGRA: [u8; 4] = [90, 60, 20, 255];
    const BOX_BGRA: [u8; 4] = [10, 200, 250, 255];

    /// What a surface lies on: a window of this process that is never shown.
    #[cfg(target_os = "windows")]
    struct Unseen(isize);

    #[cfg(target_os = "windows")]
    impl Unseen {
        fn new() -> Unseen {
            use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, WS_POPUP};
            let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
            // SAFETY: a plain window of Windows' own class, destroyed when
            // this is dropped, on the same thread.
            Unseen(unsafe { CreateWindowExW(0, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, SIZE.w as i32, SIZE.h as i32, 0, 0, 0, std::ptr::null()) })
        }

        fn target(&self) -> wgpu::SurfaceTargetUnsafe {
            use std::num::NonZeroIsize;
            use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
            use winit::raw_window_handle::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};
            let mut handle = Win32WindowHandle::new(NonZeroIsize::new(self.0).expect("a window"));
            // SAFETY: asks for the program's own module. Vulkan wants it.
            handle.hinstance = NonZeroIsize::new(unsafe { GetModuleHandleW(std::ptr::null()) } as isize);
            wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(RawDisplayHandle::Windows(WindowsDisplayHandle::new())), raw_window_handle: RawWindowHandle::Win32(handle) }
        }
    }

    #[cfg(target_os = "windows")]
    impl Drop for Unseen {
        fn drop(&mut self) {
            // SAFETY: the window `new` made, on this thread.
            unsafe { windows_sys::Win32::UI::WindowsAndMessaging::DestroyWindow(self.0) };
        }
    }

    /// What a surface lies on: a layer that is in no window.
    ///
    /// Gotcha: its pictures do not take turns as a window's do
    /// (`note_the_pictures_of_a_mac`).
    #[cfg(target_os = "macos")]
    struct Unseen(objc2::rc::Retained<objc2_quartz_core::CAMetalLayer>);

    #[cfg(target_os = "macos")]
    impl Unseen {
        fn new() -> Unseen {
            Unseen(objc2_quartz_core::CAMetalLayer::new())
        }

        fn target(&self) -> wgpu::SurfaceTargetUnsafe {
            wgpu::SurfaceTargetUnsafe::CoreAnimationLayer(objc2::rc::Retained::as_ptr(&self.0).cast_mut().cast())
        }
    }

    /// A surface nobody sees (`Unseen`), with a page of one color and a box of
    /// 30 px on it: the color is the page's own box, or the one behind the page.
    /// It has no event loop.
    struct HiddenWindow {
        surface: wgpu::Surface<'static>,
        device: wgpu::Device,
        queue: wgpu::Queue,
        size: WholeSizePx,
        has_page_box: bool,
        /// Of the window's pictures: OpenGL's have red first.
        format: wgpu::TextureFormat,
        ui: UiRenderer,
        pictures: WindowPictures,
        page: gogo_ui::Page,
        text: gogo_text::TextEngine,
        /// Of each frame's picture, the first one at the start.
        ages: Vec<u32>,
        /// Each frame's texture, and the memory it lies in.
        #[cfg(target_os = "macos")]
        textures: Vec<(usize, u32)>,
        /// Last: it goes after its surface.
        _under: Unseen,
    }

    impl HiddenWindow {
        fn new(backend: wgpu::Backends) -> HiddenWindow {
            let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
            descriptor.backends = backend;
            let instance = wgpu::Instance::new(descriptor);
            let under: Unseen = Unseen::new();
            // SAFETY: what is under the surface outlives it.
            let surface: wgpu::Surface<'static> = unsafe { instance.create_surface_unsafe(under.target()) }.expect("a surface");
            let adapter: wgpu::Adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })).expect("this test needs a GPU adapter of the backend");
            let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("a device of that adapter");
            let format: wgpu::TextureFormat = if backend == wgpu::Backends::GL { wgpu::TextureFormat::Rgba8Unorm } else { wgpu::TextureFormat::Bgra8Unorm };
            let ui: UiRenderer = UiRenderer::new(&device, format, None);
            let mut window = HiddenWindow { surface, device, queue, size: SIZE, has_page_box: true, format, ui, pictures: WindowPictures::default(), page: gogo_ui::compile("View page { }", &|_| None).page, text: gogo_text::TextEngine::without_fonts(), ages: Vec::new(), #[cfg(target_os = "macos")] textures: Vec::new(), _under: under };
            window.resize(SIZE);
            window
        }

        fn resize(&mut self, size: WholeSizePx) {
            self.size = size;
            // OpenGL's picture can be drawn into and nothing else.
            let usage: wgpu::TextureUsages = if self.is_opengl() { wgpu::TextureUsages::RENDER_ATTACHMENT } else { wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC };
            let config = wgpu::SurfaceConfiguration { usage, format: self.format, color_space: wgpu::SurfaceColorSpace::Auto, width: size.w, height: size.h, present_mode: wgpu::PresentMode::Fifo, desired_maximum_frame_latency: 2, alpha_mode: wgpu::CompositeAlphaMode::Opaque, view_formats: Vec::new() };
            assert!(crate::start::configure_surface(&self.device, &self.surface, &config));
        }

        /// Shows a frame with the box at `at`, painted as its plan says.
        ///
        /// Returns the plan, and the picture's pixels, four bytes each.
        #[cfg(target_os = "windows")]
        fn show_frame(&mut self, at: [u32; 2], debug: DebugPainting) -> (FramePlan, Vec<[u8; 4]>) {
            let (plan, pixels): (FramePlan, Option<Vec<[u8; 4]>>) = self.show(at, debug, true);
            (plan, pixels.expect("the frame was read"))
        }

        /// `show_frame`, whose picture is read only where `is_read` says so.
        ///
        /// Needed because reading waits for the GPU, and Vulkan then hands out
        /// the same picture again and again.
        fn show(&mut self, at: [u32; 2], debug: DebugPainting, is_read: bool) -> (FramePlan, Option<Vec<[u8; 4]>>) {
            let size: WholeSizePx = self.size;
            let square = |rect: RectEpx, [blue, green, red, alpha]: [u8; 4]| Draw::Quad { rect, color: Color_Straight_Srgb_4xU8_RGBA([red, green, blue, alpha]), corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA([0; 4]) };
            let draws: [Draw; 2] = [square(RectEpx::new(0.0, 0.0, size.w as f32, size.h as f32), PAGE_BGRA), square(RectEpx::new(at[0] as f32, at[1] as f32, 30.0, 30.0), BOX_BGRA)];
            let draws: &[Draw] = &draws[usize::from(!self.has_page_box)..];
            let [blue, green, red, _]: [f64; 4] = PAGE_BGRA.map(|part| f64::from(part) / 255.0);
            let background = wgpu::Color { r: red, g: green, b: blue, a: 1.0 };
            self.ui.prepare(&self.device, &self.queue, draws, PxPerEpx(1.0), size, &self.page, &mut self.text);
            let shown: wgpu::SurfaceTexture = match self.surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(shown) | wgpu::CurrentSurfaceTexture::Suboptimal(shown) => shown,
                other => panic!("{other:?}"),
            };
            self.ages.push(shown.age());
            #[cfg(target_os = "macos")]
            self.textures.push(texture_and_memory(&shown.texture));
            let plan: FramePlan = self.pictures.plan_frame(&self.ui, Some(shown.age()), background, debug);
            let mut encoder: wgpu::CommandEncoder = self.device.create_command_encoder(&Default::default());
            {
                let view: wgpu::TextureView = shown.texture.create_view(&Default::default());
                let load: wgpu::LoadOp<wgpu::Color> = if plan.paint == ChangedParts::Whole { wgpu::LoadOp::Clear(background) } else { wgpu::LoadOp::Load };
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
            let pixels: Option<Vec<[u8; 4]>> = if !is_read {
                self.queue.submit([encoder.finish()]);
                None
            } else if self.is_opengl() {
                self.queue.submit([encoder.finish()]);
                Some(self.read_opengl_picture(&shown.texture))
            } else {
                let buffer: wgpu::Buffer = crate::start::copy_frame_to_buffer(&self.device, &mut encoder, &shown.texture, size.w, size.h);
                self.queue.submit([encoder.finish()]);
                buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
                self.device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(10)) }).expect("the GPU answers within ten seconds");
                let bytes = buffer.slice(..).get_mapped_range().expect("the read is mapped");
                let rows = bytes.chunks(bytes.len() / size.h as usize);
                Some(rows.flat_map(|row| row[..size.w as usize * 4].as_chunks::<4>().0.to_vec()).collect())
            };
            self.pictures.present(&self.queue, shown, &plan.damage);
            (plan, pixels)
        }

        fn is_opengl(&self) -> bool {
            self.format == wgpu::TextureFormat::Rgba8Unorm
        }

        /// The pixels of `picture`, in the order Direct3D 12's have: blue
        /// first. wgpu copies nothing out of an OpenGL window's picture.
        #[cfg(target_os = "windows")]
        fn read_opengl_picture(&self, picture: &wgpu::Texture) -> Vec<[u8; 4]> {
            use glow::HasContext as _;
            let mut pixels: Vec<u8> = vec![0; self.size.w as usize * self.size.h as usize * 4];
            // SAFETY: a framebuffer is made, read and deleted under wgpu's own
            // lock, and no texture or buffer of wgpu's is changed.
            unsafe {
                let device = self.device.as_hal::<wgpu::hal::api::Gles>().expect("an OpenGL device");
                let picture = picture.as_hal::<wgpu::hal::api::Gles>().expect("an OpenGL texture");
                let wgpu::hal::gles::TextureInner::Renderbuffer { raw } = picture.inner else { panic!("{:?}", picture.inner) };
                let gl = device.context().lock();
                let framebuffer = gl.create_framebuffer().expect("a framebuffer");
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, Some(framebuffer));
                gl.framebuffer_renderbuffer(glow::READ_FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::RENDERBUFFER, Some(raw));
                gl.read_pixels(0, 0, self.size.w as i32, self.size.h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut pixels)));
                gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
                gl.delete_framebuffer(framebuffer);
                assert_eq!(gl.get_error(), glow::NO_ERROR);
            }
            pixels.as_chunks::<4>().0.iter().map(|&[red, green, blue, alpha]| [blue, green, red, alpha]).collect()
        }

        #[cfg(target_os = "macos")]
        fn read_opengl_picture(&self, _picture: &wgpu::Texture) -> Vec<[u8; 4]> {
            unreachable!("no OpenGL window on a Mac")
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

    /// The address of `picture`'s Metal texture, and the number of the memory
    /// it lies in: two textures can lie in the same.
    #[cfg(target_os = "macos")]
    fn texture_and_memory(picture: &wgpu::Texture) -> (usize, u32) {
        #[repr(C)]
        struct IoSurface([u8; 0]);
        // SAFETY: how Apple's headers declare `IOSurfaceRef`.
        unsafe impl objc2::RefEncode for IoSurface {
            const ENCODING_REF: objc2::Encoding = objc2::Encoding::Pointer(&objc2::Encoding::Struct("__IOSurface", &[]));
        }
        #[link(name = "IOSurface", kind = "framework")]
        unsafe extern "C" {
            fn IOSurfaceGetID(surface: *const IoSurface) -> u32;
        }
        // SAFETY: the texture lives as long as `picture`, and so does the
        // memory it names.
        unsafe {
            let texture = picture.as_hal::<wgpu::hal::api::Metal>().expect("a Metal texture");
            let memory: *const IoSurface = objc2::msg_send![texture.raw_handle(), iosurface];
            (std::ptr::from_ref(texture.raw_handle()).addr(), if memory.is_null() { 0 } else { IOSurfaceGetID(memory) })
        }
    }

    /// Writes into the notes of GitHub's run how `window`'s pictures took
    /// turns. Does nothing elsewhere.
    ///
    /// `is_whole`: of each frame, whether all of it was painted.
    ///
    /// Needed because no Mac is at hand, and a layer in no window has frames
    /// painted whole that could be painted by their parts: the note tells
    /// whether its pictures come back late, or are new to wgpu
    /// (docs/todo-draw-perf.md/DP11).
    #[cfg(target_os = "macos")]
    fn note_the_pictures_of_a_mac(window: &HiddenWindow, is_whole: &[bool]) {
        use std::{collections::BTreeSet, io::Write as _};
        if std::env::var_os("GITHUB_ACTIONS").is_none() {
            return;
        }
        let textures: BTreeSet<usize> = window.textures.iter().map(|(texture, _)| *texture).collect();
        let memories: BTreeSet<u32> = window.textures.iter().map(|(_, memory)| *memory).collect();
        let known: usize = window.ages.iter().filter(|age| **age > 0).count();
        let by_parts: usize = is_whole.iter().filter(|is_whole| !**is_whole).count();
        let frames: Vec<String> = window.textures.iter().zip(&window.ages).zip(is_whole).map(|(((texture, memory), age), is_whole)| format!("{age}t{}m{}{}", textures.range(..texture).count(), memories.range(..memory).count(), if *is_whole { "W" } else { "" })).collect();
        // Past the test harness, which keeps what a passing test prints.
        let _ = writeln!(std::io::stdout(), "\n::notice title=Pictures of a Mac's layer::{} frames, {by_parts} painted by parts, {known} with a known age, {} textures, {} memories. Each frame's age, texture, memory, W = whole: {}", frames.len(), textures.len(), memories.len(), frames.join(" "));
    }

    /// A box that moves over a page, painted in a real window's pictures by
    /// the parts that changed: each picture shows the frame whole, after the
    /// window got another size too. The same for a page with no box of its own,
    /// over the color behind it.
    ///
    /// Needed because the parts not painted are what the system and wgpu left
    /// in the picture. Red when either clears a picture between two frames, or
    /// says a wrong age for it: the box is then seen in several places.
    ///
    /// Gotcha: on a Mac it proves only that no frame is wrong. There any picture
    /// may be new, or come back after more frames than are kept, and is then
    /// painted whole.
    fn each_frame_shows_when_painted_by_its_changed_parts(backend: wgpu::Backends) {
        /// More than the pictures of a window: each of them is new once.
        const NEW_FRAMES: u32 = 5;
        let mut window = HiddenWindow::new(backend);
        let mut is_whole_of_each: Vec<bool> = Vec::new();
        for frame in 0..180_u32 {
            if frame == 60 {
                window.resize(WholeSizePx::new(640, 420));
            }
            if frame == 120 {
                window.has_page_box = false;
                window.resize(SIZE);
            }
            let at: [u32; 2] = [20 + frame % 7 * 90, 30 + frame % 5 * 80];
            let (plan, pixels): (FramePlan, Option<Vec<[u8; 4]>>) = window.show(at, DebugPainting::default(), frame % 4 == 3);
            let is_whole: bool = plan.paint == ChangedParts::Whole;
            assert_eq!(is_whole, plan.damage == ChangedParts::Whole, "frame {frame}");
            assert!(is_whole || frame % 60 > 0, "frame {frame}: the first picture of a size is new");
            assert!(!is_whole || frame % 60 < NEW_FRAMES || cfg!(target_os = "macos"), "frame {frame} is painted whole");
            is_whole_of_each.push(is_whole);
            if let Some(pixels) = pixels {
                assert_eq!(window.first_wrong(&pixels, at), None, "frame {frame}, painted {:?}", plan.paint);
            }
        }
        #[cfg(target_os = "macos")]
        note_the_pictures_of_a_mac(&window, &is_whole_of_each);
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

    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "makes a hidden window, needs a GPU"]
    fn a_direct3d_12_window_painted_by_its_changed_parts_shows_each_frame() {
        each_frame_shows_when_painted_by_its_changed_parts(wgpu::Backends::DX12);
    }

    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "makes a hidden window, needs a GPU"]
    fn a_vulkan_window_painted_by_its_changed_parts_shows_each_frame() {
        each_frame_shows_when_painted_by_its_changed_parts(wgpu::Backends::VULKAN);
    }

    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "makes a hidden window, needs a GPU"]
    fn an_opengl_window_painted_by_its_changed_parts_shows_each_frame() {
        each_frame_shows_when_painted_by_its_changed_parts(wgpu::Backends::GL);
    }

    /// Not ignored: GitHub's Mac is where this is tried, and it has a GPU.
    #[cfg(target_os = "macos")]
    #[test]
    fn a_metal_layer_painted_by_its_changed_parts_shows_each_frame() {
        each_frame_shows_when_painted_by_its_changed_parts(wgpu::Backends::METAL);
    }

    /// The parts a frame painted anew flash, each for half a second, and leave
    /// nothing behind. A frame that changes nothing adds no flash, and with
    /// everything repainted the whole window flashes.
    ///
    /// Red when the picture under a flash counts as clean: the color stays on
    /// the window.
    ///
    /// Not on a Mac: a layer in no window may have any frame painted whole there
    /// (`note_the_pictures_of_a_mac`), and a flash is then the whole window's.
    #[cfg(target_os = "windows")]
    #[test]
    #[ignore = "makes a hidden window, needs a GPU"]
    fn the_parts_painted_anew_flash_and_leave_nothing() {
        const FLASH: DebugPainting = DebugPainting { repaint_everything: false, flash_repaints: true };
        let mut window = HiddenWindow::new(wgpu::Backends::DX12);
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
