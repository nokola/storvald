//! A GPU device with no window, and a program's pages drawn to a picture.

use std::time::Duration;

use gogo_wgpu::UiRenderer;

use crate::app::App;
use crate::door::door;
use crate::pages::PageStack;
use crate::picture::{Buf_Straight_Srgb_4xU8_RGBA, Picture};
use crate::program::Program;
use gogo_ui::{PxPerEpx, SizeEpx, WholeSizePx};

/// Format of the depth buffer of a program with a `Surface draw=gpu,
/// depth=true`: 32-bit float.
///
/// Needed as one format for every GPU, so a world has the same depth
/// precision on every phone. Direct3D 12, Vulkan, Metal and OpenGL ES 3.0
/// all take it.
pub const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// A depth buffer of `size` device pixels for one pass.
///
/// Needed by a host that draws a program in a window of its own, when
/// the program says a depth format (`Program::depth_format`): its pass
/// takes one of the window's size, made again at each new size.
pub fn depth_buffer(device: &wgpu::Device, format: wgpu::TextureFormat, size: WholeSizePx) -> wgpu::TextureView {
    let texture: wgpu::Texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth"),
        size: wgpu::Extent3d { width: size.w, height: size.h, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    texture.create_view(&Default::default())
}

/// How a pass uses its depth buffer `view`: cleared to 1.0, the far end,
/// when the pass starts, and thrown away when it ends.
///
/// Needed thrown away because nothing reads depth after the pass: a
/// phone's GPU then never writes it out of its tile memory.
pub fn depth_attachment(view: &wgpu::TextureView) -> wgpu::RenderPassDepthStencilAttachment<'_> {
    wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }
}

/// A program's draw lists, then a host's own pages' above them.
struct ProgramUnderHostPages<'p, A> {
    program: &'p Program<A>,
    host_pages: Option<&'p crate::pages::PageStack>,
}

impl<A> gogo_wgpu::DrawLists for ProgramUnderHostPages<'_, A> {
    fn for_each_list<'a>(&'a self, f: &mut dyn FnMut(&[gogo_ui::Draw], &'a gogo_ui::Page)) {
        gogo_wgpu::DrawLists::for_each_list(self.program, f);
        if let Some(host_pages) = self.host_pages {
            host_pages.for_each_draws(&mut |draws, page, _pose| f(draws, page));
        }
    }
}

/// A GPU device that belongs to no window.
///
/// Needed for work that draws with nobody watching: a test that checks a
/// page's pixels, a command that writes a page to a picture file.
pub struct Gpu {
    pub instance: wgpu::Instance,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
}

/// Which picture of a program is drawn (`Program::drawn_by`).
#[derive(Clone, Copy)]
enum Drawn {
    /// The window whose turn it is.
    Pages,
    /// The window of this id, which shows a pane window.
    PaneWindow(crate::WindowId),
    /// The window of what the person drags as a pane, this large.
    DraggedPane(SizeEpx),
}

impl Gpu {
    /// Starts a device on any backend built in. The `WGPU_BACKEND` variable
    /// picks one (`vulkan`, `dx12`, `gl`, `metal`), as in wgpu's own tools.
    ///
    /// Returns `None` when this machine has no GPU adapter, as a hosted
    /// test machine may not.
    pub fn new() -> Option<Gpu> {
        let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
        if let Some(backends) = wgpu::Backends::from_env() {
            desc.backends = backends;
        }
        let instance = wgpu::Instance::new(desc);
        let adapter: wgpu::Adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).ok()?;
        let (device, queue) = pollster::block_on(adapter.request_device(&crate::gpu_start::device_descriptor(&adapter, wgpu::Features::empty()))).ok()?;
        Some(Gpu { instance, adapter, device, queue })
    }

    /// Draws the pages of `program` as its last frame laid them out, to
    /// a picture: every page that shows, bottom first, a page on its
    /// way where it is.
    ///
    /// The same renderer and shader a window uses draw it, so the picture
    /// is what a user would see. Where no page paints, the picture is
    /// transparent. Pages' own GPU drawing runs first, as in a window's
    /// frame (`Page::before_draw`).
    ///
    /// WARNING: builds a renderer on every call, about 70 ms on Direct3D 12
    /// (it compiles the shader each time). Fine for a test, too slow for a
    /// picture per frame.
    ///
    /// Returns why the GPU did not hand the pixels back, or that
    /// `program` has had no frame yet.
    pub fn draw_program<A: App>(&self, program: &mut Program<A>) -> Result<Picture, String> {
        program.drawn_by(self, None, Drawn::Pages)
    }

    /// The picture of the window `id` of `program`, which shows a pane
    /// window of a page (`Program::pane_window_view`): as large as that
    /// window, at the scale of the window whose pages it shows.
    ///
    /// Needed by a test of panes in a window of their own: the numbers of a
    /// layout do not say what another window draws of it.
    ///
    /// WARNING: as `draw_program`, builds a renderer on every call.
    ///
    /// Returns what `draw_program` returns, and that `id` shows no pane
    /// window. The window whose pages it shows must have the turn.
    pub fn draw_pane_window<A: App>(&self, program: &mut Program<A>, id: crate::WindowId) -> Result<Picture, String> {
        if program.pane_window_view(id).is_none() {
            return Err("that window shows no pane window".to_string());
        }
        program.drawn_by(self, None, Drawn::PaneWindow(id))
    }

    /// The picture of the window, `size` large, that goes along with what the
    /// person drags as a pane outside the windows of `program`
    /// (`Program::is_pane_dragged_as_window`).
    ///
    /// Needed by a test: with no real window, nothing else draws it.
    ///
    /// WARNING: as `draw_program`, builds a renderer on every call.
    ///
    /// Returns what `draw_program` returns, and that no pane is dragged.
    pub fn draw_dragged_pane<A: App>(&self, program: &mut Program<A>, size: SizeEpx) -> Result<Picture, String> {
        if !program.is_pane_dragged() {
            return Err("no pane is dragged".to_string());
        }
        program.drawn_by(self, None, Drawn::DraggedPane(size))
    }

    /// `draw_program`, with the pages of `host_pages` drawn above the
    /// program's, each where its own last layout put it.
    ///
    /// Needed by a host that lays out pages of its own beside a
    /// program's (`turbodot::pages`): its picture shows both, as its
    /// window does. A sliding page of `host_pages` is drawn in place.
    ///
    /// Returns what `draw_program` returns.
    pub fn draw_program_with_host_pages<A: App>(&self, program: &mut Program<A>, host_pages: &crate::pages::PageStack) -> Result<Picture, String> {
        program.drawn_by(self, Some(host_pages), Drawn::Pages)
    }

    fn draw_program_and<A: App>(&self, program: &mut Program<A>, host_pages: Option<&crate::pages::PageStack>, drawn: Drawn) -> Result<Picture, String> {
        if program.size() == SizeEpx::ZERO {
            return Err("the program has had no frame yet: call `Program::frame` first".to_string());
        }
        let px_per_epx: PxPerEpx = program.px_per_epx();
        let shown: SizeEpx = match drawn {
            Drawn::Pages => program.size(),
            Drawn::PaneWindow(id) => program.pane_window_view(id).map_or(program.size(), |view| view.place.size()),
            Drawn::DraggedPane(size) => size,
        };
        let size: WholeSizePx = (shown * px_per_epx).to_whole().at_least_one();
        // A format that stores colors as written: the renderer writes
        // sRGB-encoded values.
        let format: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
        let depth_format: Option<wgpu::TextureFormat> = program.depth_format();
        let mut renderer: UiRenderer = UiRenderer::new(&self.device, format, depth_format);
        // Renderer is new: it has no picture yet (the letters it uploads
        // by itself, `gogo_text::Atlas::part_to_send`). And a picture of the
        // pages shows the lazy ones too.
        program.forget_uploads();
        program.gpu_draw_as(&mut renderer, self, crate::pictures::LazyPictures::Now, host_pages.map(|pages| pages as &dyn crate::pages::HostPages));
        let mut prepare = |lists: &dyn gogo_wgpu::DrawLists| renderer.prepare_pages(&self.device, &self.queue, lists, px_per_epx, size, &mut program.assets.text.borrow_mut(), None);
        match drawn {
            Drawn::Pages => prepare(&ProgramUnderHostPages { program: &*program, host_pages }),
            Drawn::PaneWindow(id) => prepare(&program.pane_window_lists(id).ok_or("that window shows no pane window")?),
            Drawn::DraggedPane(size) => prepare(&program.dragged_pane_lists(size).ok_or("no pane is dragged")?),
        }
        let texture: wgpu::Texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("a program's picture"),
            size: wgpu::Extent3d { width: size.w, height: size.h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let depth: Option<wgpu::TextureView> = depth_format.map(|depth_format| depth_buffer(&self.device, depth_format, size));
        let mut encoder = self.device.create_command_encoder(&Default::default());
        renderer.render_surface_pictures(&self.device, &mut encoder, &mut |place, target| {
            program.draw_gpu_surface(place, target);
        });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a program's picture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: depth.as_ref().map(depth_attachment),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            // A `draw=gpu` Surface of a page of `host_pages` is not
            // drawn here: the host makes those calls in its own frame.
            renderer.render_with(&mut pass, &mut |place, pass| {
                program.draw_gpu_surface(place, pass);
            });
        }
        self.queue.submit([encoder.finish()]);
        let mut bytes: Vec<u8> = read_back(&self.device, &self.queue, &texture, size)?;
        straight_from_premul(&mut bytes);
        Ok(Picture { width: size.w, height: size.h, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: bytes.into_boxed_slice() } })
    }
}

impl<A: App> Program<A> {
    /// `Gpu::draw_program_and` of `gpu`.
    fn drawn_by(&mut self, gpu: &Gpu, host_pages: Option<&PageStack>, drawn: Drawn) -> Result<Picture, String> {
        door!(self.drawn_by_body(gpu: &Gpu, host_pages: Option<&PageStack>, drawn: Drawn) -> Result<Picture, String>)
    }

    fn drawn_by_body(&mut self, gpu: &Gpu, host_pages: Option<&PageStack>, drawn: Drawn) -> Result<Picture, String> {
        gpu.draw_program_and(self, host_pages, drawn)
    }
}

/// The bytes of the top left `size` pixels of `texture`, row by row, as they
/// are in it.
///
/// WARNING: waits for the GPU.
///
/// Returns why the GPU did not hand them back.
pub(crate) fn read_back(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture, size: WholeSizePx) -> Result<Vec<u8>, String> {
    let WholeSizePx { w, h } = size;
    // The GPU copies rows at a fixed byte step, wider than the row.
    let padded: u32 = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("a page's picture"), size: (padded * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(10)) }).map_err(|e| format!("the GPU did not answer within ten seconds: {e}"))?;
    let mut bytes: Vec<u8> = Vec::with_capacity((w * h * 4) as usize);
    {
        let data = slice.get_mapped_range().map_err(|e| format!("the picture's bytes cannot be read: {e}"))?;
        for y in 0..h as usize {
            let start: usize = y * padded as usize;
            bytes.extend_from_slice(&data[start..start + (w * 4) as usize]);
        }
    }
    buffer.unmap();
    Ok(bytes)
}

/// Divides each pixel's color by its alpha, in place.
///
/// Needed because the renderer's tile holds colors multiplied by alpha and
/// a PNG holds them as they are: saved unchanged, every half-transparent
/// edge would come out too dark.
pub(crate) fn straight_from_premul(bytes: &mut [u8]) {
    for pixel in bytes.as_chunks_mut::<4>().0 {
        let alpha: u32 = pixel[3] as u32;
        if alpha == 0 || alpha == 255 {
            continue;
        }
        for channel in &mut pixel[..3] {
            *channel = ((*channel as u32 * 255 + alpha / 2) / alpha).min(255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A half-transparent white pixel comes back white, an opaque and a
    /// clear pixel stay as they are.
    #[test]
    fn a_premultiplied_color_is_divided_by_its_alpha() {
        let mut bytes: Vec<u8> = vec![128, 128, 128, 128, 10, 20, 30, 255, 0, 0, 0, 0, 64, 0, 32, 128];
        straight_from_premul(&mut bytes);
        assert_eq!(bytes, [255, 255, 255, 128, 10, 20, 30, 255, 0, 0, 0, 0, 128, 0, 64, 128]);
    }
}
