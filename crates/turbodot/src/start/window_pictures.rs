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
//! others' turns (`keeps_pixels`): turbodot-wgpu asks for that from 31.0.4 on.
//! Anywhere else each frame is painted whole.

use gogo_wgpu::{ChangedParts, FrameCells, Parts, UiRenderer};

/// The most pictures kept. A window has fewer; those of its last size are
/// among them for a while.
const MOST_PICTURES: usize = 6;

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
}

struct WindowPicture {
    id: u64,
    shows: FrameCells,
}

/// How a frame gets into a picture, and onto the screen with it.
pub(super) struct FramePlan {
    /// The parts of the picture to paint.
    pub paint: ChangedParts,
    /// The parts of the screen that change, for `present`.
    pub damage: ChangedParts,
}

impl FramePlan {
    const WHOLE: FramePlan = FramePlan { paint: ChangedParts::Whole, damage: ChangedParts::Whole };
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

impl WindowPictures {
    /// Plans how the frame `ui` prepared gets into `texture`, and notes that
    /// it is there: the caller paints and presents it.
    ///
    /// Needed once a frame, after `UiRenderer::prepare_pages`.
    ///
    /// `surface`: the one `texture` is a picture of; `None` for a picture of
    /// an outer program.
    ///
    /// Gotcha: a picture is painted whole when it is new here (the window's
    /// first frames, a new size), and when the pages leave a pixel of the
    /// window see-through: a part is painted over what is there.
    pub fn plan_frame(&mut self, ui: &UiRenderer, surface: Option<&wgpu::Surface<'static>>, texture: &wgpu::Texture) -> FramePlan {
        // A picture of an outer program may be larger than the pages.
        if (ui.screen().w, ui.screen().h) != (texture.width(), texture.height()) {
            return FramePlan::WHOLE;
        }
        if !surface.is_some_and(keeps_pixels) {
            return FramePlan::WHOLE;
        }
        let Some(id) = number_on(texture, self.last_id + 1) else { return FramePlan::WHOLE };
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
        let paint: ChangedParts = if ui.is_every_pixel_opaque() { self.cells.changed_since(&picture.shows) } else { ChangedParts::Whole };
        std::mem::swap(&mut picture.shows, &mut self.cells);
        if self.pictures.len() >= MOST_PICTURES {
            self.pictures.remove(0);
        }
        self.pictures.push(picture);
        FramePlan { paint, damage }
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
    use std::time::Duration;

    use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, Epx, PxPerEpx, RectEpx, WholeSizePx};
    use windows_sys::Win32::UI::WindowsAndMessaging::{CreateWindowExW, DestroyWindow, WS_POPUP};
    use winit::raw_window_handle::{RawDisplayHandle, RawWindowHandle, Win32WindowHandle, WindowsDisplayHandle};

    use super::*;

    const SIZE: WholeSizePx = WholeSizePx::new(700, 500);

    /// A box that moves over a page, painted in a real window's pictures by
    /// the parts that changed: each picture shows the frame whole, after the
    /// window got another size too.
    ///
    /// Needed because the parts not painted are what Windows and wgpu left in
    /// the picture. Red when either clears a picture between two frames, or
    /// when two pictures are taken for one: the box is then seen in several
    /// places.
    ///
    /// The window has no event loop and is never shown.
    #[test]
    #[ignore = "makes a hidden window, needs a GPU and turbodot-wgpu 31.0.4"]
    fn a_window_painted_by_its_changed_parts_shows_each_frame() {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = wgpu::Backends::DX12;
        let instance = wgpu::Instance::new(descriptor);
        let class: Vec<u16> = "STATIC\0".encode_utf16().collect();
        // SAFETY: a plain window of Windows' own class, destroyed below, after
        // its surface is gone.
        let hwnd: isize = unsafe { CreateWindowExW(0, class.as_ptr(), class.as_ptr(), WS_POPUP, 0, 0, SIZE.w as i32, SIZE.h as i32, 0, 0, 0, std::ptr::null()) };
        let handle = Win32WindowHandle::new(NonZeroIsize::new(hwnd).expect("a window"));
        // SAFETY: the window outlives the surface.
        let surface: wgpu::Surface<'static> = unsafe { instance.create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle { raw_display_handle: Some(RawDisplayHandle::Windows(WindowsDisplayHandle::new())), raw_window_handle: RawWindowHandle::Win32(handle) }) }.expect("a surface");
        let adapter: wgpu::Adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions { compatible_surface: Some(&surface), ..Default::default() })).expect("this test needs a GPU adapter with Direct3D 12");
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("a device of that adapter");

        let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Bgra8Unorm, None);
        let mut pictures = WindowPictures::default();
        let page: gogo_ui::Page = gogo_ui::compile("View page { }", &|_| None).page;
        let mut text = gogo_text::TextEngine::without_fonts();
        let square = |rect: RectEpx, color: [u8; 4]| Draw::Quad { rect, color: Color_Straight_Srgb_4xU8_RGBA(color), corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA(color) };
        let mut by_parts: usize = 0;
        for frame in 0..40_u32 {
            // A size more on the way: new pictures.
            let size = if frame < 20 { SIZE } else { WholeSizePx::new(640, 420) };
            if frame % 20 == 0 {
                let config = wgpu::SurfaceConfiguration { usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, format: wgpu::TextureFormat::Bgra8Unorm, color_space: wgpu::SurfaceColorSpace::Auto, width: size.w, height: size.h, present_mode: wgpu::PresentMode::Fifo, desired_maximum_frame_latency: 2, alpha_mode: wgpu::CompositeAlphaMode::Opaque, view_formats: Vec::new() };
                assert!(crate::start::configure_surface(&device, &surface, &config));
            }
            let at: [u32; 2] = [20 + frame % 7 * 90, 30 + frame % 5 * 80];
            let whole = RectEpx::new(0.0, 0.0, size.w as f32, size.h as f32);
            let draws: [Draw; 2] = [square(whole, [20, 60, 90, 255]), square(RectEpx::new(at[0] as f32, at[1] as f32, 30.0, 30.0), [250, 200, 10, 255])];
            ui.prepare(&device, &queue, &draws, PxPerEpx(1.0), size, &page, &mut text);
            let shown = match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(shown) | wgpu::CurrentSurfaceTexture::Suboptimal(shown) => shown,
                other => panic!("frame {frame}: {other:?}"),
            };
            let FramePlan { paint, damage }: FramePlan = pictures.plan_frame(&ui, Some(&surface), &shown.texture);
            assert_eq!(paint == ChangedParts::Whole, frame % 20 < 3, "frame {frame}: {paint:?}");
            assert_eq!(damage == ChangedParts::Whole, frame % 20 < 3, "frame {frame}: {damage:?}");
            let mut encoder: wgpu::CommandEncoder = device.create_command_encoder(&Default::default());
            {
                let view: wgpu::TextureView = shown.texture.create_view(&Default::default());
                // SAFETY: every pixel is painted, now or in a frame before.
                let load: wgpu::LoadOp<wgpu::Color> = wgpu::LoadOp::DontCare(unsafe { wgpu::LoadOpDontCare::enabled() });
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor { label: None, color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })], depth_stencil_attachment: None, timestamp_writes: None, occlusion_query_set: None, multiview_mask: None });
                match &paint {
                    ChangedParts::Whole => ui.render(&mut pass),
                    ChangedParts::Parts(parts) => {
                        by_parts += 1;
                        ui.render_parts(&mut pass, parts);
                    }
                }
            }
            let buffer: wgpu::Buffer = crate::start::copy_frame_to_buffer(&device, &mut encoder, &shown.texture, size.w, size.h);
            queue.submit([encoder.finish()]);
            present(&queue, shown, &damage);
            buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
            device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(10)) }).expect("the GPU answers within ten seconds");
            let bytes = buffer.slice(..).get_mapped_range().expect("the read is mapped");
            let row_bytes: usize = bytes.len() / size.h as usize;
            for y in 0..size.h {
                for x in 0..size.w {
                    let i: usize = y as usize * row_bytes + x as usize * 4;
                    let is_in_box: bool = (at[0]..at[0] + 30).contains(&x) && (at[1]..at[1] + 30).contains(&y);
                    let want: [u8; 4] = if is_in_box { [10, 200, 250, 255] } else { [90, 60, 20, 255] };
                    assert_eq!(bytes[i..i + 4], want, "frame {frame} at {x},{y}, painted {paint:?}");
                }
            }
        }
        assert_eq!(by_parts, 34);
        drop(surface);
        // SAFETY: the window made above, on this thread.
        unsafe { DestroyWindow(hwnd) };
    }
}
