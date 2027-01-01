//! A `Surface draw=gpu` in the renderer: the program's own draw calls run
//! at the Surface's place in the pass, with the viewport on its rectangle
//! and the scissor on the part of it that shows. A Surface that is
//! turned, faded or darkened is drawn into a texture of its own first,
//! and shown as a picture.
//!
//! Every test here needs a GPU adapter and is ignored unless asked for.

use gogo_text::TextEngine;
use gogo_ui::layout::RectEpx;
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Draw, Fit, GpuSurface, ImageKey, Page, PointEpx, Sampling, compile, has_errors};
use gogo_wgpu::{ContentId, SurfacePlace, Tex_Tile_Premul_Srgb_4xU8_RGBA, UiRenderer};
use gogo_ui::{Epx, PxPerEpx, RectPx, WholeSizePx};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// The target, in device pixels.
const TARGET: WholeSizePx = WholeSizePx::new(200, 160);
/// Device pixels per epx in these tests.
const EPX: PxPerEpx = PxPerEpx(2.0);

/// A device on any backend built in (`WGPU_BACKEND` picks one, as in
/// wgpu's own tools).
fn device() -> (wgpu::Device, wgpu::Queue) {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    if let Some(backends) = wgpu::Backends::from_env() {
        desc.backends = backends;
    }
    let instance = wgpu::Instance::new(desc);
    let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default())).expect("this test needs a GPU adapter");
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor::default())).expect("a device of that adapter")
}

/// A page with one `Surface draw=gpu`, and that Surface.
fn page_with_a_gpu_surface() -> (Page, GpuSurface) {
    let compiled = compile("View v { Surface world draw=gpu, width=10, height=10 }", &|_| None);
    assert!(!has_errors(&compiled.diags), "{:#?}", compiled.diags);
    let surface: GpuSurface = GpuSurface::find(&compiled.page, "world").expect("a Surface draw=gpu");
    (compiled.page, surface)
}

/// Prepares `draws` and draws them into a target of `TARGET`. Returns
/// each place `render_with` handed out, in order.
fn places_of(draws: &[Draw], page: &Page) -> Vec<SurfacePlace> {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, FORMAT, None);
    let mut text: TextEngine = TextEngine::without_fonts();
    ui.prepare_pages(&device, &queue, &[(draws, page)], EPX, TARGET, &mut text, None);
    let texture = device.create_texture(&wgpu::TextureDescriptor { label: Some("target"), size: wgpu::Extent3d { width: TARGET.w, height: TARGET.h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: FORMAT, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[], texture_binding_view_dimension: None });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut places: Vec<SurfacePlace> = Vec::new();
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("target"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        ui.render_with(&mut pass, &mut |place, _pass| places.push(*place));
    }
    queue.submit([encoder.finish()]);
    places
}

fn quad(rect: RectEpx) -> Draw {
    Draw::Quad { rect, color: Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF), corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT }
}

/// The code is handed the Surface's rectangle in device pixels and the
/// part of it that shows: what clips the Surface cuts it, and so does the
/// target's edge. A Surface of which nothing shows is not drawn.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_gpu_surface_is_handed_its_rectangle_and_the_part_that_shows() {
    let (page, surface) = page_with_a_gpu_surface();
    let node = surface.node();
    let draws: Vec<Draw> = vec![
        quad(RectEpx::new(0.0, 0.0, 100.0, 80.0)),
        // Whole inside the target.
        Draw::GpuSurface { rect: RectEpx::new(10.0, 20.0, 30.0, 40.0), surface: node, alpha: 1.0, brightness: 1.0 },
        // Past the target's left and top edge: a page that slides in.
        Draw::GpuSurface { rect: RectEpx::new(-20.0, -5.0, 50.0, 30.0), surface: node, alpha: 1.0, brightness: 1.0 },
        // Inside a clip that cuts its right half.
        Draw::ClipPush(RectEpx::new(40.0, 0.0, 20.0, 80.0)),
        Draw::GpuSurface { rect: RectEpx::new(50.0, 10.0, 20.0, 20.0), surface: node, alpha: 1.0, brightness: 1.0 },
        // Inside the same clip, and wholly outside it: not drawn.
        Draw::GpuSurface { rect: RectEpx::new(70.0, 10.0, 20.0, 20.0), surface: node, alpha: 1.0, brightness: 1.0 },
        Draw::ClipPop,
        // Wholly past the target's right edge: not drawn.
        Draw::GpuSurface { rect: RectEpx::new(120.0, 10.0, 20.0, 20.0), surface: node, alpha: 1.0, brightness: 1.0 },
        quad(RectEpx::new(0.0, 0.0, 10.0, 10.0)),
    ];
    let places: Vec<SurfacePlace> = places_of(&draws, &page);
    assert_eq!(places.len(), 3, "{places:#?}");
    for place in &places {
        assert!(place.is_of(&page));
        assert_eq!((place.surface, place.px_per_epx, place.target_format), (node, EPX, FORMAT));
    }
    assert_eq!((places[0].rect_px, places[0].visible_px), (RectPx::new(20.0, 40.0, 60.0, 80.0), [20, 40, 60, 80]));
    assert_eq!((places[1].rect_px, places[1].visible_px), (RectPx::new(-40.0, -10.0, 100.0, 60.0), [0, 0, 60, 50]), "the viewport reaches past the target, the scissor stops at its edge");
    assert_eq!((places[2].rect_px, places[2].visible_px), (RectPx::new(100.0, 20.0, 40.0, 40.0), [100, 20, 20, 40]), "the clip around the Surface cuts it");
    let (other_page, _) = page_with_a_gpu_surface();
    assert!(!places[0].is_of(&other_page), "a place is of one page");
}

/// `render` draws no `draw=gpu` Surface, so a debug build stops when the
/// frame has one: the user would see an empty place and no reason.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
#[cfg_attr(debug_assertions, should_panic(expected = "call `render_with`"))]
fn render_without_the_surfaces_draw_calls_stops_a_debug_build() {
    let (page, surface) = page_with_a_gpu_surface();
    let draws: Vec<Draw> = vec![Draw::GpuSurface { rect: RectEpx::new(10.0, 20.0, 30.0, 40.0), surface: surface.node(), alpha: 1.0, brightness: 1.0 }];
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, FORMAT, None);
    let mut text: TextEngine = TextEngine::without_fonts();
    ui.prepare_pages(&device, &queue, &[(draws.as_slice(), &page)], EPX, TARGET, &mut text, None);
    let texture = device.create_texture(&wgpu::TextureDescriptor { label: Some("target"), size: wgpu::Extent3d { width: TARGET.w, height: TARGET.h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: FORMAT, usage: wgpu::TextureUsages::RENDER_ATTACHMENT, view_formats: &[], texture_binding_view_dimension: None });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("target"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    ui.render(&mut pass);
}

/// Two triangles over the left half of clip space, in one color.
const FILL_SHADER: &str = "
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>, 6>(vec2<f32>(-1.0, -1.0), vec2<f32>(0.0, -1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(-1.0, 1.0), vec2<f32>(0.0, -1.0), vec2<f32>(0.0, 1.0));
    return vec4<f32>(corners[index], 0.0, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 1.0, 0.0, 1.0);
}
";

const GREEN: [u8; 4] = [0, 255, 0, 255];
const WHITE: [u8; 4] = [255, 255, 255, 255];
const CLEAR: [u8; 4] = [0, 0, 0, 0];

/// Code that fills the left half of clip space fills the left half of
/// its Surface and nothing else: the viewport is on the Surface's
/// rectangle, and the scissor cuts what a clip around the Surface cuts.
/// What the pages draw after the Surface is drawn over it, in its own
/// place and with the renderer's own pipeline: the renderer set its
/// state again.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn code_draws_in_a_viewport_on_its_surface() {
    let (page, surface) = page_with_a_gpu_surface();
    let node = surface.node();
    let draws: Vec<Draw> = vec![
        // A quad of the page before the Surfaces: the renderer's own
        // pipeline is set when the code's calls start.
        quad(RectEpx::new(0.0, 0.0, 2.0, 2.0)),
        // In epx; a device pixel is half of one.
        Draw::GpuSurface { rect: RectEpx::new(10.0, 10.0, 30.0, 20.0), surface: node, alpha: 1.0, brightness: 1.0 },
        // A clip that keeps the left quarter of the second Surface.
        Draw::ClipPush(RectEpx::new(50.0, 40.0, 10.0, 30.0)),
        Draw::GpuSurface { rect: RectEpx::new(50.0, 40.0, 40.0, 30.0), surface: node, alpha: 1.0, brightness: 1.0 },
        Draw::ClipPop,
        // A quad of the page over the first Surface's top left corner.
        quad(RectEpx::new(10.0, 10.0, 5.0, 5.0)),
    ];
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, FORMAT, None);
    let mut text: TextEngine = TextEngine::without_fonts();
    ui.prepare_pages(&device, &queue, &[(draws.as_slice(), &page)], EPX, TARGET, &mut text, None);
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("fill"), source: wgpu::ShaderSource::Wgsl(FILL_SHADER.into()) });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("fill"),
        layout: None,
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_main"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
        multiview_mask: None,
        cache: None,
    });
    let texture = device.create_texture(&wgpu::TextureDescriptor { label: Some("target"), size: wgpu::Extent3d { width: TARGET.w, height: TARGET.h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: FORMAT, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[], texture_binding_view_dimension: None });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("target"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        ui.render_with(&mut pass, &mut |_place, target| {
            let pass: &mut wgpu::RenderPass<'_> = target.pass();
            pass.set_pipeline(&pipeline);
            pass.draw(0..6, 0..1);
        });
    }
    // The GPU copies rows at a fixed byte step, wider than a row here.
    let row_bytes: u32 = (TARGET.w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("readback"), size: (row_bytes * TARGET.h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture: &texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row_bytes), rows_per_image: Some(TARGET.h) } },
        wgpu::Extent3d { width: TARGET.w, height: TARGET.h, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(10)) }).expect("the GPU answers within ten seconds");
    let pixels: Vec<u8> = slice.get_mapped_range().expect("the read is mapped").to_vec();
    let at = |x: u32, y: u32| -> [u8; 4] {
        let i: usize = (y * row_bytes + x * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };

    // The first Surface: device pixels 20..80 by 20..60. Its left half
    // is 20..50.
    assert_eq!((at(30, 40), at(49, 59), at(20, 59)), (GREEN, GREEN, GREEN), "the left half of clip space is the left half of the Surface, to its last pixel");
    assert_eq!((at(50, 40), at(79, 59)), (CLEAR, CLEAR), "the right half of the Surface: the viewport is the Surface, not the target");
    for (x, y) in [(19, 30), (30, 19), (30, 60)] {
        assert_eq!(at(x, y), CLEAR, "nothing of the code's drawing at ({x}, {y}), beside the Surface");
    }
    assert_eq!((at(22, 22), at(1, 1)), (WHITE, WHITE), "the page's quads before and after the Surface are drawn, in their own place");
    // The second Surface: device pixels 100..180 by 80..140. Its left
    // half is 100..140, of which the clip keeps 100..120.
    assert_eq!((at(100, 80), at(119, 139)), (GREEN, GREEN), "the part of the Surface inside the clip");
    assert_eq!((at(120, 100), at(139, 100)), (CLEAR, CLEAR), "the clip around the Surface cuts the code's drawing");
}

/// The pixels of a target of `TARGET`, as read back from the GPU.
struct Pixels {
    bytes: Vec<u8>,
    row_bytes: u32,
}

impl Pixels {
    fn at(&self, x: u32, y: u32) -> [u8; 4] {
        let i: usize = (y * self.row_bytes + x * 4) as usize;
        [self.bytes[i], self.bytes[i + 1], self.bytes[i + 2], self.bytes[i + 3]]
    }

    /// Reads `texture`, of `TARGET`, after `encoder`'s commands.
    fn read(device: &wgpu::Device, queue: &wgpu::Queue, mut encoder: wgpu::CommandEncoder, texture: &wgpu::Texture) -> Pixels {
        // The GPU copies rows at a fixed byte step, wider than a row here.
        let row_bytes: u32 = (TARGET.w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("readback"), size: (row_bytes * TARGET.h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row_bytes), rows_per_image: Some(TARGET.h) } },
            wgpu::Extent3d { width: TARGET.w, height: TARGET.h, depth_or_array_layers: 1 },
        );
        queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(std::time::Duration::from_secs(10)) }).expect("the GPU answers within ten seconds");
        let bytes: Vec<u8> = slice.get_mapped_range().expect("the read is mapped").to_vec();
        Pixels { bytes, row_bytes }
    }
}

/// A pipeline of `FILL_SHADER` for a target of `FORMAT`: the code of a
/// Surface in these tests.
fn fill_pipeline(device: &wgpu::Device) -> wgpu::RenderPipeline {
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("fill"), source: wgpu::ShaderSource::Wgsl(FILL_SHADER.into()) });
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some("fill"),
        layout: None,
        vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_main"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: FORMAT, blend: None, write_mask: wgpu::ColorWrites::ALL })] }),
        multiview_mask: None,
        cache: None,
    })
}

/// One frame of `draws` with `ui`, the code of each Surface filling the
/// left half of its clip space green: the Surfaces' pictures first, then
/// the pass. Returns the target's pixels, and how many times the code
/// was called for a picture and in the pass.
fn frame_of(ui: &mut UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, draws: &[Draw], page: &Page) -> (Pixels, u32, u32) {
    frame_with(ui, device, queue, draws, page, true)
}

/// `frame_of`, with code that has nothing to draw when
/// `is_code_drawing` is false: it is called, and returns without asking
/// its target for the pass.
fn frame_with(ui: &mut UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, draws: &[Draw], page: &Page, is_code_drawing: bool) -> (Pixels, u32, u32) {
    let mut text: TextEngine = TextEngine::without_fonts();
    ui.prepare_pages(device, queue, &[(draws, page)], EPX, TARGET, &mut text, None);
    let pipeline = fill_pipeline(device);
    let texture = device.create_texture(&wgpu::TextureDescriptor { label: Some("target"), size: wgpu::Extent3d { width: TARGET.w, height: TARGET.h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: FORMAT, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[], texture_binding_view_dimension: None });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    let (mut for_pictures, mut in_pass): (u32, u32) = (0, 0);
    ui.render_surface_pictures(device, &mut encoder, &mut |_place, target| {
        for_pictures += 1;
        if !is_code_drawing {
            return;
        }
        let pass: &mut wgpu::RenderPass<'_> = target.pass();
        pass.set_pipeline(&pipeline);
        pass.draw(0..6, 0..1);
    });
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("target"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        ui.render_with(&mut pass, &mut |_place, target| {
            in_pass += 1;
            if !is_code_drawing {
                return;
            }
            let pass: &mut wgpu::RenderPass<'_> = target.pass();
            pass.set_pipeline(&pipeline);
            pass.draw(0..6, 0..1);
        });
    }
    (Pixels::read(device, queue, encoder, &texture), for_pictures, in_pass)
}

/// True when each part of `got` is within 2 of `want`: a color blended
/// on the GPU is rounded once more than the number worked out here.
fn is_near(got: [u8; 4], want: [u8; 4]) -> bool {
    got.iter().zip(&want).all(|(got, want)| got.abs_diff(*want) <= 2)
}

/// A `draw=gpu` Surface turned half way round shows the code's drawing
/// turned with it: the left half the code fills is on the Surface's
/// right, and where the code drew nothing the page behind shows. The
/// code is asked once, for the Surface's picture, and its place is the
/// picture's top left at the Surface's size. The frame after, at rest,
/// the code draws in the pass again and the picture is let go.
///
/// Red when the Surface is drawn in a viewport whatever turn is in
/// force: the green half stays on the left.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_turned_gpu_surface_shows_its_drawing_turned() {
    let (page, surface) = page_with_a_gpu_surface();
    let node = surface.node();
    // The Surface: device pixels 20..80 by 20..60, its middle at 50, 40.
    let at_rest: Draw = Draw::GpuSurface { rect: RectEpx::new(10.0, 10.0, 30.0, 20.0), surface: node, alpha: 1.0, brightness: 1.0 };
    let turned: Vec<Draw> = vec![quad(RectEpx::new(0.0, 0.0, 100.0, 80.0)), Draw::RotatePush { angle: 180.0, cx: Epx(25.0), cy: Epx(20.0) }, at_rest, Draw::RotatePop];
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, FORMAT, None);
    let mut places: Vec<SurfacePlace> = Vec::new();
    {
        let mut text: TextEngine = TextEngine::without_fonts();
        ui.prepare_pages(&device, &queue, &[(turned.as_slice(), &page)], EPX, TARGET, &mut text, None);
        let mut encoder = device.create_command_encoder(&Default::default());
        ui.render_surface_pictures(&device, &mut encoder, &mut |place, _target| places.push(*place));
        queue.submit([encoder.finish()]);
    }
    assert_eq!(places.len(), 1);
    assert_eq!((places[0].rect_px, places[0].visible_px, places[0].surface), (RectPx::new(0.0, 0.0, 60.0, 40.0), [0, 0, 60, 40], node), "the code draws at the picture's top left, at the Surface's size");
    let (pixels, for_pictures, in_pass) = frame_of(&mut ui, &device, &queue, &turned, &page);
    assert_eq!((for_pictures, in_pass, ui.debug_surface_picture_count()), (1, 0, 1), "the code draws the picture, and nothing in the pass");
    assert_eq!((pixels.at(65, 40), pixels.at(79, 21), pixels.at(51, 58)), (GREEN, GREEN, GREEN), "the half the code fills is on the right: the drawing turned with its Surface");
    assert_eq!((pixels.at(35, 40), pixels.at(21, 58), pixels.at(48, 22)), (WHITE, WHITE, WHITE), "where the code drew nothing, the page behind shows");
    assert_eq!((pixels.at(85, 40), pixels.at(50, 65)), (WHITE, WHITE), "nothing of the picture beside the Surface");

    let rest: Vec<Draw> = vec![quad(RectEpx::new(0.0, 0.0, 100.0, 80.0)), at_rest];
    let (pixels, for_pictures, in_pass) = frame_of(&mut ui, &device, &queue, &rest, &page);
    assert_eq!((for_pictures, in_pass, ui.debug_surface_picture_count()), (0, 1, 0), "at rest the code draws in the pass, and the picture is let go");
    assert_eq!((pixels.at(35, 40), pixels.at(65, 40)), (GREEN, WHITE));
}

/// A turned `draw=gpu` Surface whose code says that it draws the same as
/// before keeps its picture: the code is not called, and the picture shows.
/// Code that says so of another drawing, says nothing, or has another size to
/// draw at, is called.
///
/// Needed because such a Surface costs a pass of its own.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_turned_gpu_surface_that_stayed_the_same_is_not_drawn_again() {
    let (page, surface) = page_with_a_gpu_surface();
    let turned = |width: f32| vec![Draw::RotatePush { angle: 180.0, cx: Epx(25.0), cy: Epx(20.0) }, Draw::GpuSurface { rect: RectEpx::new(10.0, 10.0, width, 20.0), surface: surface.node(), alpha: 1.0, brightness: 1.0 }, Draw::RotatePop];
    let (device, queue) = device();
    let pipeline = fill_pipeline(&device);
    let mut ui: UiRenderer = UiRenderer::new(&device, FORMAT, None);
    let mut text: TextEngine = TextEngine::without_fonts();
    let mut call_count = |draws: &[Draw], content: Option<ContentId>| -> u32 {
        ui.prepare_pages(&device, &queue, &[(draws, &page)], EPX, TARGET, &mut text, None);
        ui.ask_surface_contents(&mut |_| content);
        let mut encoder = device.create_command_encoder(&Default::default());
        let mut count: u32 = 0;
        ui.render_surface_pictures(&device, &mut encoder, &mut |_, target| {
            count += 1;
            target.pass().set_pipeline(&pipeline);
            target.pass().draw(0..6, 0..1);
        });
        queue.submit([encoder.finish()]);
        count
    };
    let (first, second): (ContentId, ContentId) = (ContentId::next(), ContentId::next());
    assert_eq!([Some(first), Some(first), Some(second), Some(second), None, None, Some(second)].map(|content| call_count(&turned(30.0), content)), [1, 0, 1, 0, 1, 1, 1]);
    assert_eq!([30.0, 32.0, 32.0].map(|width| call_count(&turned(width), Some(second))), [0, 1, 0], "another size");
    // The picture of the frame the code was not called for.
    let draws: Vec<Draw> = turned(32.0);
    ui.prepare_pages(&device, &queue, &[(draws.as_slice(), &page)], EPX, TARGET, &mut text, None);
    ui.ask_surface_contents(&mut |_| Some(second));
    let texture = device.create_texture(&wgpu::TextureDescriptor { label: Some("target"), size: wgpu::Extent3d { width: TARGET.w, height: TARGET.h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format: FORMAT, usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC, view_formats: &[], texture_binding_view_dimension: None });
    let view = texture.create_view(&Default::default());
    let mut encoder = device.create_command_encoder(&Default::default());
    ui.render_surface_pictures(&device, &mut encoder, &mut |_, _| panic!("the Surface stayed the same"));
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("target"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        ui.render_with(&mut pass, &mut |_, _| panic!("its picture shows it"));
    }
    let pixels: Pixels = Pixels::read(&device, &queue, encoder, &texture);
    // Device pixels 20..84, turned around 50: 16..80, the code's half on the right.
    assert_eq!((pixels.at(70, 40), pixels.at(30, 40)), (GREEN, CLEAR));
}

/// A faded `draw=gpu` Surface shows the code's drawing that much
/// see-through, and a darkened one that much darker: gogo applies both,
/// and the code draws as it always does.
///
/// Red when `opacity` or `brightness` does not reach what the code
/// draws: the green is at full strength.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_faded_or_darkened_gpu_surface_shows_its_drawing_so() {
    let (page, surface) = page_with_a_gpu_surface();
    let node = surface.node();
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, FORMAT, None);
    let rect: RectEpx = RectEpx::new(10.0, 10.0, 30.0, 20.0);
    let faded: Vec<Draw> = vec![quad(RectEpx::new(0.0, 0.0, 100.0, 80.0)), Draw::GpuSurface { rect, surface: node, alpha: 0.5, brightness: 1.0 }];
    let (pixels, for_pictures, in_pass) = frame_of(&mut ui, &device, &queue, &faded, &page);
    assert_eq!((for_pictures, in_pass), (1, 0));
    assert!(is_near(pixels.at(35, 40), [128, 255, 128, 255]), "half green over white: {:?}", pixels.at(35, 40));
    assert_eq!(pixels.at(65, 40), WHITE, "the half the code left empty");
    let darkened: Vec<Draw> = vec![quad(RectEpx::new(0.0, 0.0, 100.0, 80.0)), Draw::GpuSurface { rect, surface: node, alpha: 1.0, brightness: 0.5 }];
    let (pixels, for_pictures, in_pass) = frame_of(&mut ui, &device, &queue, &darkened, &page);
    assert_eq!((for_pictures, in_pass), (1, 0));
    assert!(is_near(pixels.at(35, 40), [0, 128, 0, 255]), "green at half its brightness: {:?}", pixels.at(35, 40));
    assert_eq!(pixels.at(65, 40), WHITE);
}

/// A faded `draw=gpu` Surface whose code has nothing to draw costs no
/// texture: the code is called, returns without asking for the pass,
/// and the frame shows the page behind at the Surface's place. The
/// frame after, the code draws: the texture is made and its drawing
/// shows faded. Then it draws nothing again, and what it drew the frame
/// before does not show.
///
/// Red when the texture is made before the code is asked: one texture
/// in the first frame.
///
/// Red when a picture the code did not draw this frame is still shown:
/// half green in the third frame.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_faded_gpu_surface_whose_code_draws_nothing_gets_no_texture() {
    let (page, surface) = page_with_a_gpu_surface();
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, FORMAT, None);
    let faded: Vec<Draw> = vec![quad(RectEpx::new(0.0, 0.0, 100.0, 80.0)), Draw::GpuSurface { rect: RectEpx::new(10.0, 10.0, 30.0, 20.0), surface: surface.node(), alpha: 0.5, brightness: 1.0 }];
    let (pixels, for_pictures, in_pass) = frame_with(&mut ui, &device, &queue, &faded, &page, false);
    assert_eq!((for_pictures, in_pass, ui.debug_surface_picture_count()), (1, 0, 0), "the code is asked once, and no texture is made");
    assert_eq!((pixels.at(35, 40), pixels.at(65, 40)), (WHITE, WHITE), "the page behind shows at the Surface's place");
    let (pixels, ..) = frame_with(&mut ui, &device, &queue, &faded, &page, true);
    assert_eq!(ui.debug_surface_picture_count(), 1, "the code drew: the texture is made");
    assert!(is_near(pixels.at(35, 40), [128, 255, 128, 255]), "half green over white: {:?}", pixels.at(35, 40));
    let (pixels, ..) = frame_with(&mut ui, &device, &queue, &faded, &page, false);
    assert_eq!(pixels.at(35, 40), WHITE, "what the code drew the frame before does not show");
}

/// A box right after a faded Surface whose code draws nothing is drawn.
///
/// Needed because the renderer leaves out the Surface's picture then: a box
/// drawn in one call with it went too, and a page showed a hole where a
/// plate was, or, once the box counted as hiding what is below it, nothing
/// at all.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_box_after_a_surface_that_draws_nothing_is_drawn() {
    let (page, surface) = page_with_a_gpu_surface();
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, FORMAT, None);
    let draws: Vec<Draw> = vec![Draw::GpuSurface { rect: RectEpx::new(10.0, 10.0, 30.0, 20.0), surface: surface.node(), alpha: 0.5, brightness: 1.0 }, quad(RectEpx::new(0.0, 0.0, 100.0, 80.0))];
    let (pixels, ..) = frame_with(&mut ui, &device, &queue, &draws, &page, false);
    assert_eq!((pixels.at(35, 40), pixels.at(150, 80)), (WHITE, WHITE));
}

/// A frame with a turned `draw=gpu` Surface whose picture nothing drew
/// stops a debug build: the user would see an empty place and no reason.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
#[cfg_attr(debug_assertions, should_panic(expected = "call `render_surface_pictures`"))]
fn render_with_without_the_surfaces_pictures_stops_a_debug_build() {
    let (page, surface) = page_with_a_gpu_surface();
    let draws: Vec<Draw> = vec![Draw::RotatePush { angle: 30.0, cx: Epx(50.0), cy: Epx(40.0) }, Draw::GpuSurface { rect: RectEpx::new(10.0, 20.0, 30.0, 40.0), surface: surface.node(), alpha: 1.0, brightness: 1.0 }, Draw::RotatePop];
    places_of(&draws, &page);
}

/// A tile drawn with the code of its Surfaces (`render_pages_to_texture`)
/// shows a `draw=gpu` Surface's drawing at its place, and a tile drawn
/// without leaves the Surface out. An Image that shows such a tile
/// (`set_external_tile`) draws its half clear pixels as they are: a tile
/// read as an ordinary picture is multiplied by its alpha a second time.
///
/// Red when a tile skips the Surface, and when `set_external_tile` shows
/// the tile as `set_external_image` does: the half clear quad comes out
/// at a quarter.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_tile_shows_its_gpu_surface_and_is_shown_as_multiplied() {
    let (page, surface) = page_with_a_gpu_surface();
    let node = surface.node();
    let half_white: Draw = Draw::Quad { rect: RectEpx::new(60.0, 10.0, 20.0, 20.0), color: Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 128]), corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT };
    let draws: Vec<Draw> = vec![Draw::GpuSurface { rect: RectEpx::new(10.0, 10.0, 30.0, 20.0), surface: node, alpha: 1.0, brightness: 1.0 }, half_white];
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, FORMAT, None);
    let pipeline = fill_pipeline(&device);
    let mut text: TextEngine = TextEngine::without_fonts();
    let mut calls: u32 = 0;
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_pages_to_texture(&device, &queue, &[(draws.as_slice(), &page)], &mut text, None, EPX, PointEpx::ZERO, TARGET, Some(&mut |_place, target| {
        calls += 1;
        let pass: &mut wgpu::RenderPass<'_> = target.pass();
        pass.set_pipeline(&pipeline);
        pass.draw(0..6, 0..1);
    }));
    assert_eq!(calls, 1, "the code draws the Surface's picture for the tile");
    let pixels: Pixels = Pixels::read(&device, &queue, device.create_command_encoder(&Default::default()), &tile.RGBA);
    assert_eq!((pixels.at(35, 40), pixels.at(65, 40)), (GREEN, CLEAR), "the tile has the code's drawing, in the Surface's left half");
    assert!(is_near(pixels.at(140, 40), [128, 128, 128, 128]), "half white, multiplied by its alpha: {:?}", pixels.at(140, 40));
    let without: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text, None, EPX, PointEpx::ZERO, TARGET);
    let pixels: Pixels = Pixels::read(&device, &queue, device.create_command_encoder(&Default::default()), &without.RGBA);
    assert_eq!(pixels.at(35, 40), CLEAR, "a tile drawn without the code leaves the Surface out");

    // The tile shown by an Image, over nothing: each pixel as the tile
    // has it.
    let key: ImageKey = ImageKey::new(0);
    let external = ui.external_image(key);
    ui.set_external_tile(&device, external, &tile, gogo_wgpu::Pixels::Changed);
    let shown: Vec<Draw> = vec![Draw::Image { rect: RectEpx::new(0.0, 0.0, 100.0, 80.0), image: key, tint: Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF), fit: Fit::Distort, window: None, sampling: Sampling::Smooth }];
    let (pixels, _, _) = frame_of(&mut ui, &device, &queue, &shown, &page);
    assert!(is_near(pixels.at(140, 40), [128, 128, 128, 128]), "the half clear quad, as the tile has it: {:?}", pixels.at(140, 40));
    assert_eq!(pixels.at(35, 40), GREEN);
}
