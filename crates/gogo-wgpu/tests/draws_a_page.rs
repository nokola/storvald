//! End to end on a real GPU: a `.gogo` page compiled, laid out with
//! real text measures, drawn into a texture by `UiRenderer`, read back.
//! One test draws a plate and its text. Another uploads pictures the
//! way a host does, several times over, and reads them back. A third
//! draws the wedge of a dial and checks it against the hit test. Two
//! more draw one text engine's letters with a second renderer, and a
//! second engine's letters with the same renderer. A sixth draws letters
//! new to the atlas and counts the texels of it the renderer sent. Three
//! more draw letters too big for the atlas, each from a texture of its
//! own. One draws a rich text, each run in its format. One swings a
//! tapped picture and reads it back through the swing.
//!
//! Needed because nothing else in this repository runs the shader: the
//! unit tests cover the gradient tables only, and a renderer whose quads
//! are right but whose pipeline draws nothing would pass them all.
//!
//! Ignored unless asked for: all of them need a GPU adapter, which a hosted
//! test machine may not have, and a test that returned early there would
//! count as passed without having run. On a machine with a GPU:
//!
//!     cargo test -p gogo-wgpu -- --include-ignored

use std::cell::RefCell;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use gogo_text::{ATLAS_PAGES_KEPT, AtlasSent, BIG_GLYPH_KEPT_BYTES, BigGlyph, EpxMeasure, GlyphQuad, TextEngine, TextPx, TextWork};
use gogo_ui::draw::GradientKind;
use gogo_ui::layout::RectEpx;
use gogo_ui::runtime::{Runtime, resolve};
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, Compiled, Draw, ImageKey, KeptFrame, NodeId, Page, RichText, TaskMark, TextFormat, compile, cut_path, draw, has_errors};
use gogo_wgpu::{ChangedParts, ContentId, ExternalImage, FrameCells, Parts, Pixels, PrepareStage, PrepareTimings, SurfacePlace, SurfaceTarget, Tex_Image_Straight_Srgb_4xU8_RGBA, Tex_Tile_Premul_Srgb_4xU8_RGBA, UiRenderer, Warmed};
use gogo_ui::{Epx, PointEpx, Px, PxPerEpx, WholeSizePx};

const PAGE: &str = r#"
View card {
    Panel plate width=120, height=60, halign=left, valign=top, background=#E51400 {
        Label hello text="Hi", font_size=32, font_color=#FFFFFF, halign=center, valign=center
    }
}
"#;

const TILE: WholeSizePx = WholeSizePx::new(160, 100);
const FONT_KEY: &str = "assets/Fonts/Roboto Regular.ttf";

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

/// The tile's pixels, RGBA, row by row.
fn read_back(device: &wgpu::Device, queue: &wgpu::Queue, tile: &Tex_Tile_Premul_Srgb_4xU8_RGBA) -> Vec<u8> {
    read_texture(device, queue, &tile.RGBA)
}

/// The pixels of `texture`, four bytes each, row by row.
fn read_texture(device: &wgpu::Device, queue: &wgpu::Queue, texture: &wgpu::Texture) -> Vec<u8> {
    let (w, h) = (texture.width(), texture.height());
    let padded: u32 = (w * 4).div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("tile readback"), size: (padded * h) as u64, usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ, mapped_at_creation: false });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        wgpu::TexelCopyTextureInfo { texture, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
        wgpu::TexelCopyBufferInfo { buffer: &buffer, layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(h) } },
        wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |_| {});
    device.poll(wgpu::PollType::Wait { submission_index: None, timeout: Some(Duration::from_secs(10)) }).expect("the GPU answers within ten seconds");
    let mut pixels: Vec<u8> = Vec::with_capacity((w * h * 4) as usize);
    {
        let data = slice.get_mapped_range().expect("the read is mapped");
        for y in 0..h as usize {
            let start: usize = y * padded as usize;
            pixels.extend_from_slice(&data[start..start + (w * 4) as usize]);
        }
    }
    buffer.unmap();
    pixels
}

/// Writes down what a host's timings are told, to pin the order of the
/// calls.
#[derive(Default)]
struct Told {
    log: Arc<Mutex<Vec<String>>>,
}

impl PrepareTimings for Told {
    fn stage_begins(&mut self, stage: PrepareStage) {
        self.log.lock().expect("the log").push(format!("begin {stage:?}"));
    }

    fn stage_ends(&mut self, stage: PrepareStage) {
        self.log.lock().expect("the log").push(format!("end {stage:?}"));
    }

    fn text_shaped(&mut self, seconds: f32) {
        assert!(seconds >= 0.0);
        self.log.lock().expect("the log").push("text".to_string());
    }
}

#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_page_drawn_to_a_texture_shows_its_plate_and_its_text() {
    let compiled: Compiled = compile(PAGE, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;

    let font: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("the font");
    let text: RefCell<TextEngine> = RefCell::new(TextEngine::new([(FONT_KEY, font)]));
    let runtime: Runtime = Runtime::new(&page);
    let screen: RectEpx = RectEpx::new(0.0, 0.0, TILE.w as f32, TILE.h as f32);
    let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let plate: RectEpx = kept.frame().rects()[page.find("plate").expect("the plate").index()];
    let label: RectEpx = kept.frame().rects()[page.find("hello").expect("the label").index()];
    assert_eq!((plate.x, plate.y, plate.w, plate.h), (Epx(0.0), Epx(0.0), Epx(120.0), Epx(60.0)));
    let draws: Vec<Draw> = draw(&page, kept.frame());

    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    // A renderer can be built on one thread and used on another, with
    // timings installed or without.
    fn crosses_threads<T: Send + Sync>(_: &T) {}
    crosses_threads(&ui);
    let told = Told::default();
    let log = told.log.clone();
    ui.set_prepare_timings(Some(Box::new(told)));
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
    assert_eq!(WholeSizePx::new(tile.width(), tile.height()), TILE);
    let pixels: Vec<u8> = read_back(&device, &queue, &tile);
    let at = |x: u32, y: u32| -> [u8; 4] {
        let i: usize = ((y * TILE.w + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };

    // The plate's own color, away from the letters.
    assert_eq!(at(4, 4), [0xE5, 0x14, 0x00, 0xFF], "the plate's corner");
    // Nothing outside the plate: the clear shows, transparent.
    assert_eq!(at(140, 80), [0, 0, 0, 0], "outside the plate");
    // The letters: white ink somewhere inside the label's rect.
    let (x0, y0, x1, y1) = (label.x.0 as u32, label.y.0 as u32, (label.x + label.w).0 as u32, (label.y + label.h).0 as u32);
    let white: usize = (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| at(x, y) == [0xFF, 0xFF, 0xFF, 0xFF]).count();
    assert!(white > 20, "the label's letters are drawn: {white} white pixels in {label:?}");

    // The timings heard every stage once, in order, with the text time
    // inside the walk.
    assert_eq!(log.lock().expect("the log").as_slice(), ["begin Pass", "text", "end Pass", "begin Atlas", "end Atlas", "begin Upload", "end Upload"]);
}

/// A box 32 by 14 epx at an odd place, (11, 17), its border one long
/// dash all the way round, on white.
const DASHED_BOX: &str = r#"
View v background=#FFFFFF {
    Rectangle r 32x14, margin_left=11, margin_top=17, halign=left, valign=top,
        border_thickness=1, border_color=#000000FF, border_dash=[100]
}
"#;

/// A dashed box drawn at 1.5 pixels an epx: each of its four sides is 2
/// pixels thick (`gogo_ui::draw::line_px_box`).
///
/// Red when the renderer snaps a dash's two edges on their own, as it
/// does a plate's: the box's left and top sides come out 1 pixel thick,
/// its right and bottom 2.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_dashed_box_is_one_thickness_on_all_four_sides() {
    let compiled: Compiled = compile(DASHED_BOX, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;
    let text: RefCell<TextEngine> = engine();
    let px_per_epx: PxPerEpx = PxPerEpx(1.5);
    let runtime: Runtime = Runtime::new(&page);
    let screen: RectEpx = RectEpx::new(0.0, 0.0, TILE.w as f32 / 1.5, TILE.h as f32 / 1.5);
    let measure = EpxMeasure { engine: &text, px_per_epx, font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let draws: Vec<Draw> = draw(&page, kept.frame());
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, px_per_epx, PointEpx::ZERO, TILE);
    let pixels: Vec<u8> = read_back(&device, &queue, &tile);
    let is_dark = |x: u32, y: u32| -> bool {
        let i: usize = ((y * TILE.w + x) * 4) as usize;
        pixels[i] < 0x80 && pixels[i + 1] < 0x80 && pixels[i + 2] < 0x80
    };
    // In pixels the box is 17..65 across and 26..47 down; its middle is
    // (41, 36).
    let top: usize = (20..36).filter(|&y| is_dark(41, y)).count();
    let bottom: usize = (36..55).filter(|&y| is_dark(41, y)).count();
    let left: usize = (10..41).filter(|&x| is_dark(x, 36)).count();
    let right: usize = (41..75).filter(|&x| is_dark(x, 36)).count();
    assert_eq!([top, right, bottom, left], [2, 2, 2, 2], "each side's thickness in pixels: top, right, bottom, left");
}

/// A box 32 by 14 epx at an odd place, (11, 17), with a solid border 1
/// epx thick, on white.
const BORDERED_BOX: &str = r#"
View v background=#FFFFFF {
    Rectangle r 32x14, margin_left=11, margin_top=17, halign=left, valign=top,
        border_thickness=1, border_color=#000000FF
}
"#;

/// The pixels of the row `y` (`is_row`) or the column `x` from `from` to
/// `to` that are not white, and whether each of them is black: a sharp
/// stroke's, with no pixel of it half covered.
fn touched(pixels: &[u8], width: u32, is_row: bool, at: u32, from: u32, to: u32) -> (usize, bool) {
    let pixel = |i: u32| -> [u8; 4] {
        let (x, y): (u32, u32) = if is_row { (i, at) } else { (at, i) };
        let index: usize = ((y * width + x) * 4) as usize;
        [pixels[index], pixels[index + 1], pixels[index + 2], pixels[index + 3]]
    };
    let touched: Vec<[u8; 4]> = (from..to).map(pixel).filter(|p| p[0] < 0xF8 || p[1] < 0xF8 || p[2] < 0xF8).collect();
    (touched.len(), touched.iter().all(|p| p[0] < 0x10 && p[1] < 0x10 && p[2] < 0x10))
}

/// A box's solid border drawn at 1.5 pixels an epx: each of its four sides
/// 2 pixels thick, each pixel all black (`gogo_ui::draw::stroke_px`).
///
/// Red when the renderer hands the shader a border a fraction of a pixel
/// thick: each side a black pixel and a half-strength gray one, soft.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_bordered_box_is_one_sharp_thickness_on_all_four_sides() {
    let compiled: Compiled = compile(BORDERED_BOX, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;
    let text: RefCell<TextEngine> = engine();
    let px_per_epx: PxPerEpx = PxPerEpx(1.5);
    let runtime: Runtime = Runtime::new(&page);
    let screen: RectEpx = RectEpx::new(0.0, 0.0, TILE.w as f32 / 1.5, TILE.h as f32 / 1.5);
    let measure = EpxMeasure { engine: &text, px_per_epx, font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let draws: Vec<Draw> = draw(&page, kept.frame());
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, px_per_epx, PointEpx::ZERO, TILE);
    let pixels: Vec<u8> = read_back(&device, &queue, &tile);
    // In pixels the box is 17..65 across and 26..47 down; its middle is
    // (41, 36).
    let sides = [touched(&pixels, TILE.w, false, 41, 20, 36), touched(&pixels, TILE.w, true, 36, 41, 75), touched(&pixels, TILE.w, false, 41, 36, 55), touched(&pixels, TILE.w, true, 36, 10, 41)];
    assert_eq!(sides, [(2, true); 4], "each side's pixels and whether all are black: top, right, bottom, left");
}

/// Two pictures side by side, each in a rect of 40 x 40 epx. An Image
/// letterboxes its picture unless it says otherwise.
const ALBUM: &str = r#"
View album {
    Row shelf halign=left, valign=top, spacing=20 {
        Image photo 40x40, source="res://photo.png"
        Image other 40x40, source="res://other.png"
    }
}
"#;

/// `width` x `height` pixels of one color, as straight sRGB RGBA rows.
fn solid(color: [u8; 4], width: u32, height: u32) -> Vec<u8> {
    color.repeat((width * height) as usize)
}

/// A picture uploaded again keeps its ONE texture slot: at the same size,
/// at a new size, and after a release. Each time the tile shows the new
/// pixels, placed by the new size, and the picture beside it keeps its
/// own.
///
/// Needed because a new size used to move the picture to a fresh slot and
/// leave the old texture in the list until the renderer was dropped: a
/// host that uploaded one picture at changing sizes held more GPU memory
/// with every change, and nothing showed it.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_picture_uploaded_again_keeps_its_one_texture_slot() {
    const RED: [u8; 4] = [255, 0, 0, 255];
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const BLUE: [u8; 4] = [0, 0, 255, 255];
    const YELLOW: [u8; 4] = [255, 255, 0, 255];
    const CLEAR: [u8; 4] = [0, 0, 0, 0];

    let compiled: Compiled = compile(ALBUM, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let photo_key: ImageKey = compiled.images.get("res://photo.png").expect("the photo's key");
    let other_key: ImageKey = compiled.images.get("res://other.png").expect("the other picture's key");
    let page: Page = compiled.page;

    let font: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("the font");
    let text: RefCell<TextEngine> = RefCell::new(TextEngine::new([(FONT_KEY, font)]));
    let runtime: Runtime = Runtime::new(&page);
    let screen: RectEpx = RectEpx::new(0.0, 0.0, TILE.w as f32, TILE.h as f32);
    let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let photo: RectEpx = kept.frame().rects()[page.find("photo").expect("the photo").index()];
    let other: RectEpx = kept.frame().rects()[page.find("other").expect("the other picture").index()];
    assert_eq!((photo.x, photo.y, photo.w, photo.h), (Epx(0.0), Epx(0.0), Epx(40.0), Epx(40.0)));
    assert_eq!((other.x, other.y, other.w, other.h), (Epx(60.0), Epx(0.0), Epx(40.0), Epx(40.0)));
    let draws: Vec<Draw> = draw(&page, kept.frame());

    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    // What the tile shows in the middle and near the top edge of the
    // photo's rect, then of the other picture's rect.
    let shown = |ui: &mut UiRenderer| -> [[u8; 4]; 4] {
        let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
        let pixels: Vec<u8> = read_back(&device, &queue, &tile);
        let at = |x: u32, y: u32| -> [u8; 4] {
            let i: usize = ((y * TILE.w + x) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
        };
        [at(20, 20), at(20, 3), at(80, 20), at(80, 3)]
    };

    // First uploads: each picture gets a slot of its own.
    let before: usize = ui.debug_texture_slot_count();
    ui.write_image_texture_only(&device, &queue, photo_key, &solid(RED, 2, 2), WholeSizePx::new(2, 2));
    ui.write_image_texture_only(&device, &queue, other_key, &solid(YELLOW, 2, 2), WholeSizePx::new(2, 2));
    let slots: usize = ui.debug_texture_slot_count();
    assert_eq!(slots, before + 2, "one slot per picture");
    assert_eq!(shown(&mut ui), [RED, RED, YELLOW, YELLOW], "two squares, each filling its rect");

    // The same size again: written in place.
    ui.write_image_texture_only(&device, &queue, photo_key, &solid(BLUE, 2, 2), WholeSizePx::new(2, 2));
    assert_eq!(ui.debug_texture_slot_count(), slots, "the same size makes no slot");
    assert_eq!(shown(&mut ui), [BLUE, BLUE, YELLOW, YELLOW], "the photo's new pixels");

    // A new size, twice as wide as tall: no new slot, and the photo is
    // letterboxed by its NEW shape, 40 x 20 in the middle of its rect.
    ui.write_image_texture_only(&device, &queue, photo_key, &solid(GREEN, 4, 2), WholeSizePx::new(4, 2));
    assert_eq!(ui.debug_texture_slot_count(), slots, "a new size makes no slot either");
    assert_eq!(shown(&mut ui), [GREEN, CLEAR, YELLOW, YELLOW], "the photo by its new shape, the other picture untouched");

    // Released, the photo draws nothing; uploaded again, it takes the
    // emptied slot back.
    assert!(ui.release_image(&device, photo_key), "the photo's texture is freed");
    assert!(!ui.has_image(photo_key));
    assert_eq!(shown(&mut ui), [CLEAR, CLEAR, YELLOW, YELLOW], "a released picture draws nothing");
    ui.write_image_texture_only(&device, &queue, photo_key, &solid(RED, 2, 2), WholeSizePx::new(2, 2));
    assert_eq!(ui.debug_texture_slot_count(), slots, "the emptied slot is taken again");
    assert_eq!(shown(&mut ui), [RED, RED, YELLOW, YELLOW], "the photo is back, a square again");
}

/// A dial 80 x 80 at the tile's top left. Its wedge opens from 0 for a
/// quarter turn, and at `value=1` it is fully open over a green square
/// that fills the dial.
const DIAL: &str = r#"
widget Dial $value=0, $min=0, $max=1, $step=0, min_size=80x80 {
    state_builtin hovered, focused, disabled
    Layers body {
        slot track width=fill, height=fill {
            slot wedge automatic=arc(from=0, sweep=90) by $value in $min..$max {
                Rectangle green color=#00FF00, width=fill, height=fill
            }
        }
    }
}
View card {
    Dial d 80x80, value=1, halign=left, valign=top
}
"#;

/// The shader cuts a wedge where the hit test says it is: `from=0` is 12
/// o'clock and the sweep runs clockwise, so a quarter wedge from 0 shows
/// the upper right quarter of its box and nothing of the other three.
///
/// Needed because the wedge is worked out twice, in `gogo-ui` for
/// touches and in the shader for pixels, and only a drawn frame shows
/// that the two agree.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_wedge_is_drawn_where_it_takes_touches() {
    const GREEN: [u8; 4] = [0, 255, 0, 255];
    const CLEAR: [u8; 4] = [0, 0, 0, 0];
    // The middle of each quarter of the dial: upper right, lower right,
    // lower left, upper left.
    const QUARTERS: [(u32, u32); 4] = [(60, 20), (60, 60), (20, 60), (20, 20)];

    let compiled: Compiled = compile(DIAL, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;

    let font: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("the font");
    let text: RefCell<TextEngine> = RefCell::new(TextEngine::new([(FONT_KEY, font)]));
    let runtime: Runtime = Runtime::new(&page);
    let screen: RectEpx = RectEpx::new(0.0, 0.0, TILE.w as f32, TILE.h as f32);
    let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let wedge = page.find("d/wedge").expect("the wedge");
    let dial: RectEpx = kept.frame().rects()[wedge.index()];
    assert_eq!((dial.x, dial.y, dial.w, dial.h), (Epx(0.0), Epx(0.0), Epx(80.0), Epx(80.0)));
    let draws: Vec<Draw> = draw(&page, kept.frame());

    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
    let pixels: Vec<u8> = read_back(&device, &queue, &tile);
    let at = |x: u32, y: u32| -> [u8; 4] {
        let i: usize = ((y * TILE.w + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };

    assert_eq!(QUARTERS.map(|(x, y)| at(x, y)), [GREEN, CLEAR, CLEAR, CLEAR], "only the upper right quarter is drawn");
    let touched: [bool; 4] = QUARTERS.map(|(x, y)| gogo_ui::hit(&page, kept.frame(), PointEpx::new(x as f32, y as f32), true).is_some_and(|n| kept.look().placed_is_under(&page, n, wedge)));
    assert_eq!(touched, [true, false, false, false], "and only that quarter takes a touch");
}

/// The plate of `PAGE` with its two letters the other way round: an
/// engine packs this text's glyphs into its atlas in the other order.
const PAGE_LETTERS_SWAPPED: &str = r#"
View card {
    Panel plate width=120, height=60, halign=left, valign=top, background=#E51400 {
        Label hello text="iH", font_size=32, font_color=#FFFFFF, halign=center, valign=center
    }
}
"#;

/// A text engine with the one font these tests draw with.
fn engine() -> RefCell<TextEngine> {
    let font: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/Fonts/Roboto Regular.ttf")).expect("the font");
    RefCell::new(TextEngine::new([(FONT_KEY, font)]))
}

/// `source` laid out on a tile and drawn by `ui` with the letters of
/// `text`.
///
/// Returns the tile's pixels and the rect of the Label named `hello`.
fn drawn_tile(source: &str, ui: &mut UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, text: &RefCell<TextEngine>) -> (Vec<u8>, RectEpx) {
    drawn_tile_of(source, TILE, ui, device, queue, text)
}

/// `drawn_tile`, on a tile of `tile` pixels.
fn drawn_tile_of(source: &str, tile: WholeSizePx, ui: &mut UiRenderer, device: &wgpu::Device, queue: &wgpu::Queue, text: &RefCell<TextEngine>) -> (Vec<u8>, RectEpx) {
    let compiled: Compiled = compile(source, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;
    let runtime: Runtime = Runtime::new(&page);
    let screen: RectEpx = RectEpx::new(0.0, 0.0, tile.w as f32, tile.h as f32);
    let measure = EpxMeasure { engine: text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let label: RectEpx = kept.frame().rects()[page.find("hello").expect("the label").index()];
    let draws: Vec<Draw> = draw(&page, kept.frame());
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(device, queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, tile);
    (read_back(device, queue, &tile), label)
}

/// How many pixels of a tile inside `rect` are opaque white.
fn white_pixels(pixels: &[u8], rect: RectEpx) -> usize {
    let (x0, y0, x1, y1) = (rect.x.0 as u32, rect.y.0 as u32, (rect.x + rect.w).0 as u32, (rect.y + rect.h).0 as u32);
    let is_white = |x: u32, y: u32| -> bool {
        let i: usize = ((y * TILE.w + x) * 4) as usize;
        pixels[i..i + 4] == [0xFF; 4]
    };
    (y0..y1).flat_map(|y| (x0..x1).map(move |x| (x, y))).filter(|&(x, y)| is_white(x, y)).count()
}

/// A Label cut as a path (`clip_text=path`) draws the path with folders
/// dropped from its middle: the same pixels as a Label that shows that
/// shorter text.
///
/// Needed because the page's draws hold the whole path: the renderer,
/// which measures letters, is the one that shortens it.
///
/// Red when the renderer draws the whole path cut at the box's edge.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_path_cut_as_a_path_draws_its_file_name() {
    let path: &str = "FanRust/crates/app/ui/effect_select.gogo";
    let page = |text: &str, clip: &str| format!("View card {{\n    Panel plate width=150, height=40, halign=left, valign=top, background=#E51400 {{\n        Label hello text=\"{text}\", width=fill, font_size=14, font_color=#FFFFFF, clip_text={clip}, valign=center\n    }}\n}}\n");
    let text: RefCell<TextEngine> = engine();
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let (cut, label) = drawn_tile(&page(path, "path"), &mut ui, &device, &queue, &text);
    // The text the cut shows at the label's width, in the engine's letters.
    let size: TextPx = TextPx::from_epx(Epx(14.0), PxPerEpx(1.0));
    let mut out: String = String::new();
    let shorter: String = cut_path(path, label.w.0, |t| text.borrow_mut().measure(t, size, None, None).w.0, &mut out).to_string();
    assert!(shorter.contains('…') && shorter.ends_with("effect_select.gogo"), "the precondition: the path is cut at 150: {shorter}");
    let (shown, _) = drawn_tile(&page(&shorter, "end"), &mut ui, &device, &queue, &text);
    assert!(cut == shown, "the cut path draws as {shorter}");
    let (at_end, _) = drawn_tile(&page(path, "end"), &mut ui, &device, &queue, &text);
    assert!(at_end != cut, "cut at its end, it shows other letters");
}

/// A renderer made after another has drawn with the same text engine
/// draws that engine's letters too.
///
/// Needed because one text engine may meet several renderers over its
/// life: one per picture a host takes, a new one after the GPU was lost.
/// Each must upload the glyph atlas by itself, or its picture has every
/// plate and no letters.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_second_renderer_over_one_text_engine_draws_its_letters() {
    let text: RefCell<TextEngine> = engine();
    let (device, queue) = device();
    let mut first: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let (pixels, label) = drawn_tile(PAGE, &mut first, &device, &queue, &text);
    let first_white: usize = white_pixels(&pixels, label);
    assert!(first_white > 20, "the precondition: the first renderer draws the letters: {first_white} white pixels");

    let mut second: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let (pixels, label) = drawn_tile(PAGE, &mut second, &device, &queue, &text);
    assert_eq!(white_pixels(&pixels, label), first_white, "the second renderer draws the same letters");
}

/// A renderer handed another text engine draws that engine's letters.
///
/// Needed because a renderer keeps the version of the atlas it uploaded
/// (`gogo_text::Atlas::part_to_send`). Two engines that each packed two glyphs
/// would share a count kept per engine: the renderer would keep the first
/// engine's atlas and draw the second engine's letters from the wrong
/// places in it.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_renderer_handed_another_text_engine_draws_that_engines_letters() {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let first_engine: RefCell<TextEngine> = engine();
    drawn_tile(PAGE, &mut ui, &device, &queue, &first_engine);

    let second_engine: RefCell<TextEngine> = engine();
    let (pixels, label) = drawn_tile(PAGE_LETTERS_SWAPPED, &mut ui, &device, &queue, &second_engine);
    assert!(white_pixels(&pixels, label) > 20, "the letters are drawn");
    let mut fresh: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let (want, _) = drawn_tile(PAGE_LETTERS_SWAPPED, &mut fresh, &device, &queue, &second_engine);
    assert!(pixels == want, "the picture of a renderer that only ever saw the second engine");
}

const PAGE_OTHER_LETTERS: &str = r#"
View card {
    Panel plate width=120, height=60, halign=left, valign=top, background=#E51400 {
        Label hello text="ok", font_size=32, font_color=#FFFFFF, halign=center, valign=center
    }
}
"#;

/// A renderer that drew one text and then draws letters new to the
/// atlas sends those letters' rectangle only, and draws them as a
/// renderer that sent the whole atlas does.
///
/// Needed because a frame with one new letter otherwise sends the whole
/// atlas to the GPU, megabytes for a few hundred texels. Red on the
/// texel count when every send is the whole atlas; red on the picture
/// when the rectangle sent is not the one that changed.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_new_letter_sends_only_its_part_of_the_atlas() {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    // 52 letters at 64 px are wider than the atlas: they fill its first
    // shelf, so the letters drawn below land under it and right of its
    // left edge. Needed because a rectangle written at a wrong place,
    // or read from a wrong place, is still right at the atlas's top
    // left corner.
    text.borrow_mut().warm("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz", Px(64.0), None);
    drawn_tile(PAGE, &mut ui, &device, &queue, &text);
    let first_send: u64 = text.borrow().atlas().part_to_send(0, AtlasSent::default()).0.texel_count();
    assert!(first_send < 1024 * 1024, "the precondition: the letters use part of the page, {first_send} texels");
    assert_eq!(ui.debug_atlas_texels_written(), first_send, "the first frame sends the rows of the page its letters use, not the whole page");

    let (pixels, label) = drawn_tile(PAGE_OTHER_LETTERS, &mut ui, &device, &queue, &text);
    let texels_of_new_letters: u64 = ui.debug_atlas_texels_written() - first_send;
    assert!(texels_of_new_letters > 0 && texels_of_new_letters < 100 * 100, "two new letters at 32 px: {texels_of_new_letters} texels sent");
    assert!(white_pixels(&pixels, label) > 20, "the new letters are drawn");
    let new_letter: GlyphQuad = text.borrow_mut().glyph("o", Px(32.0), None).expect("the letter drawn above");
    assert!(new_letter.page == 0 && new_letter.uv[0] * 2048.0 > 2.0 && new_letter.uv[1] * 2048.0 > 20.0, "the precondition: the new letters are below the page's first shelf and right of its left edge: {new_letter:?}");
    let mut fresh: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let (want, _) = drawn_tile(PAGE_OTHER_LETTERS, &mut fresh, &device, &queue, &text);
    assert!(pixels == want, "the picture of a renderer that sent the page in one go");

    drawn_tile(PAGE_OTHER_LETTERS, &mut ui, &device, &queue, &text);
    assert_eq!(ui.debug_atlas_texels_written(), first_send + texels_of_new_letters, "a frame with no new letter sends nothing");
}

/// Three labels with no letter in common size: one line, one wrapped,
/// one centered.
const PAGE_THREE_LABELS: &str = r#"
View card {
    Column halign=left, valign=top, width=150 {
        Label hello text="Warm", font_size=20, font_color=#FFFFFF
        Label second text="ahead of time", font_size=14, font_color=#FFFFFF, wrap=true, width=60
        Label third text="pages", font_size=17, font_color=#FFFFFF, horizontal_alignment=center, width=fill
    }
}
"#;

/// `source` laid out for a tile of `tile` pixels at one pixel per epx.
///
/// Returns the page and its draw list.
fn laid_out(source: &str, tile: WholeSizePx, text: &RefCell<TextEngine>) -> (Page, Vec<Draw>) {
    let compiled: Compiled = compile(source, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;
    let runtime: Runtime = Runtime::new(&page);
    let screen: RectEpx = RectEpx::new(0.0, 0.0, tile.w as f32, tile.h as f32);
    let measure = EpxMeasure { engine: text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let draws: Vec<Draw> = draw(&page, kept.frame());
    (page, draws)
}

/// A list whose texts were warmed ahead leaves the frame that first
/// draws it no text to shape, no letter to draw and no texel to send,
/// and that frame's picture is the one a renderer that warmed nothing
/// draws.
///
/// Needed for a page a host makes ahead of its first showing. Red on
/// the counts when `warm_text` asks the text engine for another shape
/// than the frame's walk does (another width, another alignment): the
/// frame then shapes every text a second time.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_list_warmed_ahead_leaves_its_first_frame_no_text_work() {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    let (page, draws) = laid_out(PAGE_THREE_LABELS, TILE, &text);
    let _ = text.borrow_mut().take_work();
    let far: Instant = Instant::now() + Duration::from_secs(60);
    assert_eq!(ui.warm_text(&device, &queue, &draws, &page, 0, PxPerEpx(1.0), &mut text.borrow_mut(), None, far), Warmed::All);
    let warmed: TextWork = text.borrow_mut().take_work();
    assert!(warmed.shapes_to_draw == 3 && warmed.letters_drawn >= 12, "three texts shaped, their letters drawn: {warmed:?}");
    let texels_sent: u64 = ui.debug_atlas_texels_written();
    assert!(texels_sent > 0, "the letters are written to their texture");

    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
    assert_eq!(text.borrow_mut().take_work(), TextWork::default(), "the frame finds every text kept");
    assert_eq!(ui.debug_atlas_texels_written(), texels_sent, "and sends no texel");
    let pixels: Vec<u8> = read_back(&device, &queue, &tile);
    assert!(white_pixels(&pixels, RectEpx::new(0.0, 0.0, TILE.w as f32, TILE.h as f32)) > 60, "the letters are drawn");

    let fresh_text: RefCell<TextEngine> = engine();
    let mut fresh: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let (fresh_page, fresh_draws) = laid_out(PAGE_THREE_LABELS, TILE, &fresh_text);
    let want: Tex_Tile_Premul_Srgb_4xU8_RGBA = fresh.render_to_texture(&device, &queue, &fresh_draws, &fresh_page, &mut fresh_text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
    assert!(pixels == read_back(&device, &queue, &want), "the picture of a renderer that warmed nothing");
}

/// A call whose time is up stops after one text and says where; calls
/// from there on shape the rest, one text each.
///
/// Needed so a host's piece of warming is short: a touch that comes
/// meanwhile waits for one text at most past the piece's time.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_warm_call_stops_at_its_time_and_goes_on_from_there() {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    let (page, draws) = laid_out(PAGE_THREE_LABELS, TILE, &text);
    let _ = text.borrow_mut().take_work();
    let mut from: usize = 0;
    let mut texts_shaped: u32 = 0;
    for call in 0..draws.len() + 1 {
        // A time already reached: the call does one text.
        let stopped: Warmed = ui.warm_text(&device, &queue, &draws, &page, from, PxPerEpx(1.0), &mut text.borrow_mut(), None, Instant::now());
        let shaped: u32 = text.borrow_mut().take_work().shapes_to_draw;
        assert!(shaped <= 1, "call {call} shaped {shaped} texts");
        texts_shaped += shaped;
        match stopped {
            Warmed::UpTo(next) => {
                assert!(next > from && next < draws.len(), "it goes on: {from} to {next} of {}", draws.len());
                from = next;
            }
            Warmed::All => break,
            Warmed::Full => panic!("three small labels do not fill the letters' texture"),
        }
    }
    assert_eq!(texts_shaped, 3, "every text is shaped in the end");
}

/// A list whose letters do not fit the pages the letters' texture
/// keeps stops being warmed at the text that made the texture grow past
/// them, and at the text that emptied one of its pages.
///
/// Needed so warming a page nobody sees never pushes out, text after
/// text, the letters the pages on screen need.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn warming_stops_when_the_letters_texture_is_full() {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    // 40 labels of 52 letters, each at a size of its own near the
    // biggest letter the atlas takes: more than its kept pages hold.
    let labels: String = (0..40).map(|i| format!("        Label l{i} text=\"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz\", font_size={}\n", 80 + i)).collect();
    let source: String = format!("View card {{\n    Column halign=left, valign=top {{\n{labels}    }}\n}}\n");
    let (page, draws) = laid_out(&source, WholeSizePx::new(8000, 8000), &text);
    let _ = text.borrow_mut().take_work();
    let far: Instant = Instant::now() + Duration::from_secs(60);
    let stopped: Warmed = ui.warm_text(&device, &queue, &draws, &page, 0, PxPerEpx(1.0), &mut text.borrow_mut(), None, far);
    let grown: TextWork = text.borrow_mut().take_work();
    assert_eq!(stopped, Warmed::Full, "{grown:?}, {} pages, {} commands", text.borrow().atlas().page_count(), draws.len());
    assert_eq!(text.borrow().atlas().page_count(), ATLAS_PAGES_KEPT + 1, "it stopped at the first page past the kept ones");
    assert!(grown.shapes_to_draw < 40 && grown.pages_emptied == 0, "{grown:?}");

    // A frame later every page is older than the frame. The labels not
    // shaped yet fill the page added last, and the next letter empties
    // the page used longest ago.
    text.borrow_mut().start_frame();
    let shaped: usize = grown.shapes_to_draw as usize;
    let last_shaped: usize = draws.iter().enumerate().filter(|(_, draw)| matches!(draw, Draw::Text { .. })).nth(shaped - 1).expect("the label warming stopped at").0;
    assert_eq!(ui.warm_text(&device, &queue, &draws, &page, last_shaped + 1, PxPerEpx(1.0), &mut text.borrow_mut(), None, far), Warmed::Full);
    assert_eq!(text.borrow().atlas().page_count(), ATLAS_PAGES_KEPT + 1, "no page more");
    assert_eq!(text.borrow_mut().take_work().pages_emptied, 1);
}

/// Two labels: "Hi" at the top left, "ok" at the bottom right.
const PAGE_TWO_LABELS: &str = r#"
View card {
    Panel plate width=160, height=100, halign=left, valign=top, background=#E51400 {
        Label hello text="Hi", font_size=32, font_color=#FFFFFF, halign=left, valign=top
        Label other text="ok", font_size=32, font_color=#FFFFFF, halign=right, valign=bottom
    }
}
"#;

/// A frame whose letters are on two pages of the letters' atlas draws
/// each letter from its own page's quarter of the sheet, in as many draw
/// calls as an engine that has all those letters on one page, and the
/// same picture.
///
/// Needed because a full page starts a new one (`gogo_text::Atlas`).
/// Red on the picture when a quad is drawn from another page's texels:
/// the user sees pieces of other letters where the letters are. Red on
/// the calls when each page is a texture of its own: a label on the
/// other page changes texture, and a list of names in many scripts
/// panned 1.1 to 1.5 ms slower a frame on an old phone.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn letters_on_two_pages_are_drawn_each_from_its_page() {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    drawn_tile(PAGE, &mut ui, &device, &queue, &text);
    {
        let mut engine = text.borrow_mut();
        let mut font_size: f32 = 120.0;
        while engine.atlas().page_count() < 2 {
            assert!(font_size > 30.0, "the precondition: the sizes fill the first page");
            engine.warm("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz", Px(font_size), None);
            font_size -= 1.0;
        }
    }
    let (pixels, label) = drawn_tile(PAGE_TWO_LABELS, &mut ui, &device, &queue, &text);
    let calls: u32 = ui.draw_calls;
    let old_letter: GlyphQuad = text.borrow_mut().glyph("H", Px(32.0), None).expect("ink");
    let new_letter: GlyphQuad = text.borrow_mut().glyph("k", Px(32.0), None).expect("ink");
    assert_eq!((old_letter.page, new_letter.page), (0, 1), "the precondition: \"Hi\" on the first page, \"ok\" on the second");
    assert!(white_pixels(&pixels, label) > 20, "the letters are drawn");
    let one_page: RefCell<TextEngine> = engine();
    let mut fresh: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let (want, _) = drawn_tile(PAGE_TWO_LABELS, &mut fresh, &device, &queue, &one_page);
    assert_eq!(one_page.borrow().atlas().page_count(), 1, "the precondition: the other engine has one page");
    assert!(pixels == want, "the picture of an engine with every letter on one page");
    assert_eq!(calls, fresh.draw_calls, "as many draw calls as with every letter on one page");
}

/// `PAGE` turned 25 degrees about the plate's center, drawn by a new
/// renderer with the letters of `text`.
fn turned_tile(text: &RefCell<TextEngine>, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    let compiled: Compiled = compile(PAGE, &|_| None);
    let page: Page = compiled.page;
    let runtime: Runtime = Runtime::new(&page);
    let screen: RectEpx = RectEpx::new(0.0, 0.0, TILE.w as f32, TILE.h as f32);
    let measure = EpxMeasure { engine: text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let mut draws: Vec<Draw> = vec![Draw::RotatePush { angle: 25.0, cx: Epx(60.0), cy: Epx(30.0) }];
    draws.extend(draw(&page, kept.frame()));
    draws.push(Draw::RotatePop);
    let mut ui: UiRenderer = UiRenderer::new(device, wgpu::TextureFormat::Rgba8Unorm, None);
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(device, queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
    read_back(device, queue, &tile)
}

/// A turned label draws the same whether its letters are the first ones
/// of a page or sit deep inside it.
///
/// Needed because a turned glyph is sampled between texels, the texels
/// around it included. Red when the first glyphs sit against the page's
/// top and left edge: there the texture repeats its edge, and the turned
/// letters show a hard edge (seen on an old phone: up to 101 of 255 at
/// the edges of a turned text bubble).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_turned_label_draws_the_same_wherever_its_letters_sit() {
    let (device, queue) = device();
    let first_letters: RefCell<TextEngine> = engine();
    let deep_inside: RefCell<TextEngine> = engine();
    deep_inside.borrow_mut().warm("ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz", Px(64.0), None);
    deep_inside.borrow_mut().warm("Q", Px(40.0), None);
    let at_corner: Vec<u8> = turned_tile(&first_letters, &device, &queue);
    let inside: Vec<u8> = turned_tile(&deep_inside, &device, &queue);
    let first_h: GlyphQuad = first_letters.borrow_mut().shape("Hi", TextPx::from_epx(Epx(32.0), PxPerEpx(1.0)), None, None, Px(0.0), Px(0.0), Px(0.0), 0)[0];
    let inner_h: GlyphQuad = deep_inside.borrow_mut().shape("Hi", TextPx::from_epx(Epx(32.0), PxPerEpx(1.0)), None, None, Px(0.0), Px(0.0), Px(0.0), 0)[0];
    assert!(first_h.uv[0] * 2048.0 < 2.0 && inner_h.uv[0] * 2048.0 > 100.0, "the precondition: the label's first letter at the page's corner in one engine, inside in the other: {first_h:?} {inner_h:?}");
    // A texel's place in the texture moves where a sample between texels
    // rounds: 1 of 255 in a pixel or two is that, not an edge.
    let differing: usize = at_corner.as_chunks::<4>().0.iter().zip(inside.as_chunks::<4>().0).filter(|(a, b)| a.iter().zip(b.iter()).any(|(p, q)| p.abs_diff(*q) > ROUNDING_OF_255)).count();
    assert!(white_pixels(&inside, RectEpx::new(0.0, 0.0, TILE.w as f32, TILE.h as f32)) > 20, "the precondition: the turned letters are drawn");
    assert_eq!(differing, 0, "pixels that differ by more than {ROUNDING_OF_255} of 255 between the two engines' turned labels");
}

/// How far a pixel may differ, of 255, between two drawings of the same
/// texels from other places in a texture.
const ROUNDING_OF_255: u8 = 2;

/// The tile the big letters are drawn on.
const BIG_TILE: WholeSizePx = WholeSizePx::new(256, 256);

/// One letter of 200 px: its raster is wider and taller than
/// `gogo_text::ATLAS_GLYPH_MAX_PX`, so it is a big glyph.
const PAGE_BIG_LETTER: &str = r#"
View card {
    Label hello text="W", font_size=200, font_color=#FFFFFF, halign=left, valign=top
}
"#;

/// A letter too big for the atlas is drawn from a texture of its own,
/// texel for texel where the text engine's raster has it; the renderer
/// sends that raster once, and a second renderer and a second engine
/// each get the letter too.
///
/// Needed because a big glyph is in no atlas (`gogo_text::BigGlyph`).
/// Red when the renderer draws its quad from the atlas: the user sees
/// nothing, or a piece of other letters, where the big letter is. Red
/// when the uv or the texture is off by a texel: the letter is cut at
/// one edge and has a line of nothing at the other.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_letter_too_big_for_the_atlas_is_drawn_from_a_texture_of_its_own() {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    let (pixels, label) = drawn_tile_of(PAGE_BIG_LETTER, BIG_TILE, &mut ui, &device, &queue, &text);
    let texels_sent: u64 = ui.debug_atlas_texels_written();
    {
        // Where the renderer put the letter: the label's corner.
        let quad: GlyphQuad = text.borrow_mut().shape("W", TextPx::from_epx(Epx(200.0), PxPerEpx(1.0)), None, None, label.x * PxPerEpx(1.0), label.y * PxPerEpx(1.0), label.w * PxPerEpx(1.0), 0)[0];
        let engine = text.borrow();
        let glyph: BigGlyph = engine.big_glyph(quad.big_glyph.expect("the precondition: a big glyph")).expect("the engine keeps it");
        assert_eq!(texels_sent, u64::from(glyph.width * glyph.height), "the first frame sends the big letter's raster only: no letter went into an atlas");
        // The texel one right and one down of the raster's corner is
        // the quad's first pixel: the raster has an empty border.
        let (mut covered, mut empty): (u32, u32) = (0, 0);
        for y in 0..BIG_TILE.h {
            for x in 0..BIG_TILE.w {
                let (column, row): (i32, i32) = (x as i32 - quad.x.0 as i32 + 1, y as i32 - quad.y.0 as i32 + 1);
                let is_in_raster: bool = (0..glyph.width as i32).contains(&column) && (0..glyph.height as i32).contains(&row);
                let coverage: u8 = if is_in_raster { glyph.texels[(row as u32 * glyph.width + column as u32) as usize] } else { 0 };
                let pixel: &[u8] = &pixels[((y * BIG_TILE.w + x) * 4) as usize..][..4];
                match coverage {
                    0 => {
                        assert_eq!(pixel, [0; 4], "nothing at {x},{y}");
                        empty += 1;
                    }
                    255 => {
                        assert_eq!(pixel, [255; 4], "the letter's white at {x},{y}");
                        covered += 1;
                    }
                    _ => assert!(pixel[3] > 0, "the letter's edge at {x},{y}: coverage {coverage}"),
                }
            }
        }
        assert!(covered > 4000 && empty > 20_000, "the precondition: a letter with an inside and an outside, {covered} and {empty} pixels");
    }

    let (again, _) = drawn_tile_of(PAGE_BIG_LETTER, BIG_TILE, &mut ui, &device, &queue, &text);
    assert!(again == pixels);
    assert_eq!(ui.debug_atlas_texels_written(), texels_sent, "a frame with no new letter sends nothing");

    let mut second: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let (pixels_of_second, _) = drawn_tile_of(PAGE_BIG_LETTER, BIG_TILE, &mut second, &device, &queue, &text);
    assert!(pixels_of_second == pixels, "a second renderer over the same engine draws the big letter");

    // Another engine's big letter has another id: the renderer makes its
    // texture in the slot of the first engine's letter, which it frees.
    let slots: usize = ui.debug_texture_slot_count();
    let other_engine: RefCell<TextEngine> = engine();
    let (pixels_of_other, _) = drawn_tile_of(PAGE_BIG_LETTER, BIG_TILE, &mut ui, &device, &queue, &other_engine);
    assert!(pixels_of_other == pixels, "a renderer handed another engine draws that engine's big letter");
    assert_eq!(ui.debug_texture_slot_count(), slots, "in the slot of the first engine's letter");
}

/// One letter stretched over a box 200 by 150: the renderer asks for
/// the glyph at 200 px, a big glyph.
const PAGE_STRETCHED_LETTER: &str = r#"
View card {
    Label hello text="W", text_fit=stretch, font_color=#FFFFFF, width=200, height=150, halign=left, valign=top
}
"#;

/// A big glyph stretched over a box (`text_fit=stretch`) covers the box
/// from edge to edge and draws nothing outside it.
///
/// Red when the stretched quad is drawn from the atlas, where a big
/// glyph is not: the box stays empty.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_big_glyph_stretched_over_a_box_covers_the_box() {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    let (pixels, label) = drawn_tile_of(PAGE_STRETCHED_LETTER, BIG_TILE, &mut ui, &device, &queue, &text);
    assert_eq!((label.x, label.y, label.w, label.h), (Epx(0.0), Epx(0.0), Epx(200.0), Epx(150.0)));
    assert!(text.borrow_mut().glyph("W", Px(200.0), None).expect("ink").big_glyph.is_some(), "the precondition: a big glyph");
    let inked: Vec<(u32, u32)> = (0..BIG_TILE.h).flat_map(|y| (0..BIG_TILE.w).map(move |x| (x, y))).filter(|&(x, y)| pixels[((y * BIG_TILE.w + x) * 4 + 3) as usize] > 0).collect();
    assert!(inked.len() > 4000, "the letter is drawn: {} pixels", inked.len());
    let (left, right): (u32, u32) = (inked.iter().map(|p| p.0).min().expect("ink"), inked.iter().map(|p| p.0).max().expect("ink"));
    let (top, bottom): (u32, u32) = (inked.iter().map(|p| p.1).min().expect("ink"), inked.iter().map(|p| p.1).max().expect("ink"));
    assert!(left <= 1 && top <= 1 && (198..200).contains(&right) && (148..150).contains(&bottom), "the ink reaches the box's edges and stays inside: {left}..{right} x {top}..{bottom}");
}

/// One letter stretched over a Label 100 by 60 in the tile's middle,
/// inside a box turned 30 degrees: the letter's corners turn out of the
/// Label's unturned rectangle (rows 98 to 158).
const PAGE_TURNED_STRETCHED_LETTER: &str = r#"
View card {
    Layers turned width=100, height=60, halign=center, valign=center, rotate=30 {
        Label hello text="W", text_fit=stretch, font_color=#FFFFFF, width=100, height=60, halign=left, valign=top
    }
}
"#;

/// A stretched glyph in a turned box is drawn whole: its ink reaches
/// past the rectangle its Label has before the turn.
///
/// Red when the Label clips to its own rectangle: a clip is a
/// screen-straight rectangle that does not turn, so a turned speech
/// bubble's round side ended in a straight line and its tail lost its
/// tip.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_stretched_glyph_in_a_turned_box_is_not_cut_at_its_unturned_rectangle() {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    let (pixels, label) = drawn_tile_of(PAGE_TURNED_STRETCHED_LETTER, BIG_TILE, &mut ui, &device, &queue, &text);
    assert_eq!((label.x, label.y, label.w, label.h), (Epx(78.0), Epx(98.0), Epx(100.0), Epx(60.0)));
    let inked_rows: Vec<u32> = (0..BIG_TILE.h).filter(|&y| (0..BIG_TILE.w).any(|x| pixels[((y * BIG_TILE.w + x) * 4 + 3) as usize] > 0)).collect();
    let (top, bottom): (u32, u32) = (*inked_rows.first().expect("ink"), *inked_rows.last().expect("ink"));
    // The W's two upper corners turn to rows 77 and 127, its lower
    // points to about row 178: 20 rows above and below the unturned
    // rectangle.
    assert!(top < 90 && bottom > 166, "the turned letter's ink reaches past rows 98 to 158 of its unturned rectangle: rows {top} to {bottom}");
}

/// The texture of a big glyph is freed once the text engine dropped the
/// glyph, and its slot serves the next one: a letter shown at a new
/// size every frame, as in a box resized by a drag, ends with a steady
/// number of textures.
///
/// Red when the renderer keeps every texture it made: half a megabyte
/// of GPU memory a frame, for the whole session.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn the_texture_of_a_big_glyph_the_engine_dropped_is_freed() {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    // A letter of 900 px is half a megabyte: the engine keeps eight.
    let page = |frame: u32| -> String { format!("View card {{\n    Label hello text=\"W\", font_size={}, font_color=#FFFFFF, halign=left, valign=top\n}}\n", 900 + frame) };
    let mut slots: Vec<usize> = Vec::new();
    let mut last: Vec<u8> = Vec::new();
    for frame in 0..24 {
        (last, _) = drawn_tile_of(&page(frame), BIG_TILE, &mut ui, &device, &queue, &text);
        slots.push(ui.debug_texture_slot_count());
    }
    let raster_bytes: usize = {
        let quad: GlyphQuad = text.borrow_mut().glyph("W", Px(923.0), None).expect("ink");
        text.borrow().big_glyph(quad.big_glyph.expect("a big glyph")).expect("kept").texels.len()
    };
    assert!(raster_bytes * 24 > 2 * BIG_GLYPH_KEPT_BYTES, "the precondition: the 24 sizes are more than twice what the engine keeps");
    assert!(slots[2] > slots[1] && slots[1] > slots[0], "the precondition: each new size takes a slot at first: {slots:?}");
    assert_eq!(slots[23], slots[16], "then a freed slot serves each new size: {slots:?}");
    assert!((slots[23] - slots[0]) * raster_bytes <= BIG_GLYPH_KEPT_BYTES + 2 * raster_bytes, "the renderer holds textures for what the engine keeps: {slots:?}");

    let mut fresh: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let (want, _) = drawn_tile_of(&page(23), BIG_TILE, &mut fresh, &device, &queue, &text);
    assert!(last == want, "a slot used again holds the new size's letter");
    assert!(last.as_chunks::<4>().0.iter().filter(|pixel| **pixel == [255; 4]).count() > 4000, "and the letter is drawn");
}

/// A picture whose square goes 30 pixels to the right in 2 seconds, in
/// the color its page gives it (`currentColor`), 40 x 20.
fn sliding_square() -> Vec<u8> {
    use gogo_ui::outlines::motion::{Affine, Direction, Key, KeyEasing, Motion, MotionTrack, Outside, Part, PartId, Seconds, Timing, TrackKeys, TransformStep};
    use gogo_ui::outlines::{Command, Fill, Outlines, Paint, Path, Shape, Verb};
    let square = Fill {
        shape: Shape { path: Path { verbs: vec![Verb::Move, Verb::Line, Verb::Line, Verb::Line, Verb::Close], points: vec![[0.0, 5.0], [10.0, 5.0], [10.0, 15.0], [0.0, 15.0]] }, even_odd: false, crisp: false },
        paint: Paint::Current { opacity: 1.0 },
    };
    let slide = MotionTrack {
        timing: Timing { length: Seconds(2.0), delay: Seconds(0.0), repeats: 1.0, direction: Direction::Forward, outside: Outside::HoldEnd, starts_again_every: None },
        keys: TrackKeys::PartTransform(PartId(0), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: vec![TransformStep::Translate(0.0, 0.0)] }, Key { at: 1.0, easing: KeyEasing::Linear, value: vec![TransformStep::Translate(30.0, 0.0)] }]),
    };
    let part = Part { id: String::new(), to_parent: Affine::IDENTITY, origin: [0.0, 0.0], rest_transform: Affine::IDENTITY, rest_opacity: 1.0, turns_about: [0.0, 0.0] };
    Outlines { size: [40.0, 20.0], commands: vec![Command::Part(PartId(0)), Command::Fill(square), Command::End], motion: Motion { parts: vec![part], tracks: vec![slide] }, accessibility_name: None }.to_bytes()
}

/// What a page gives a part of an Image's picture (`part.<id>.<word>`)
/// is drawn: the part moved and faded, and drawn again when the page
/// gives another value, also in a picture that no anim plays.
///
/// Needed because a picture at rest is drawn once and kept: a renderer
/// that did not hand the page's words to the drawer, or a drawer that
/// kept the first pixels, would show the part where the file draws it.
///
/// Red when the square stays at the left, when a second value shows
/// the first one's pixels, or when the picture with no words is not at
/// rest again.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_part_a_page_places_is_drawn_where_the_page_puts_it() {
    use gogo_ui::outlines::Outlines;
    use gogo_ui::{Fit, PropKey, Sampling, StrId};
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    let key: ImageKey = ImageKey::new(0);
    // The square of `sliding_square`, named `sq`, with no motion of its own.
    let mut still: Outlines = Outlines::from_bytes(&sliding_square()).expect("reads");
    still.motion.parts[0].id = "sq".to_string();
    still.motion.tracks.clear();
    text.borrow_mut().set_outlines(key, gogo_text::OutlinesBytes::Read(still.to_bytes().into()));
    let compiled: Compiled = compile("View v { Image pic 40x20, source=\"res://square.svg\", part.sq.translate.x=30, part.sq.opacity=0.5 }", &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;
    let lane = |word: &str| -> StrId {
        let pic = page.find("pic").expect("the Image");
        page.node_props(pic).iter().find_map(|prop| match prop.key {
            PropKey::Other(lane) if page.str(lane) == word => Some(lane),
            _ => None,
        }).expect("the word on the Image's line")
    };
    let (moved, faded): (StrId, StrId) = (lane("part.sq.translate.x"), lane("part.sq.opacity"));
    let white: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([255; 4]);
    let image: Draw = Draw::Image { rect: RectEpx::new(0.0, 0.0, 40.0, 20.0), image: key, tint: white, fit: Fit::Distort, window: None, sampling: Sampling::Smooth };
    let mut drawn = |draws: &[Draw]| -> Vec<u8> {
        let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
        read_back(&device, &queue, &tile)
    };
    let at = |pixels: &[u8], x: u32, y: u32| -> [u8; 4] {
        let i: usize = ((y * TILE.w + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    const BLACK: [u8; 4] = [0, 0, 0, 255];

    let pixels: Vec<u8> = drawn(&[image]);
    assert_eq!((at(&pixels, 5, 10), at(&pixels, 35, 10)), (BLACK, [0; 4]), "with no word, where the file draws it");
    let pixels: Vec<u8> = drawn(&[Draw::PicturePart { lane: moved, value: 30.0 }, image]);
    assert_eq!((at(&pixels, 5, 10), at(&pixels, 35, 10)), ([0; 4], BLACK), "moved to the right");
    let pixels: Vec<u8> = drawn(&[Draw::PicturePart { lane: moved, value: 15.0 }, image]);
    assert_eq!((at(&pixels, 5, 10), at(&pixels, 20, 10), at(&pixels, 35, 10)), ([0; 4], BLACK, [0; 4]), "another value is drawn again");
    let pixels: Vec<u8> = drawn(&[Draw::PicturePart { lane: faded, value: 0.5 }, Draw::PicturePart { lane: moved, value: 15.0 }, image]);
    assert!(at(&pixels, 20, 10)[3].abs_diff(128) <= 1 && at(&pixels, 5, 10) == [0; 4], "moved and half see-through: {:?}", at(&pixels, 20, 10));
    let pixels: Vec<u8> = drawn(&[image]);
    assert_eq!((at(&pixels, 5, 10), at(&pixels, 35, 10)), (BLACK, [0; 4]), "with no word again, at rest again");
}

/// A picture that plays shows each time its draw names, in the color its
/// draw names, from one texture that the renderer writes again.
///
/// Needed because the text engine draws such a picture anew into the
/// same pixels each frame (`gogo_text::BigGlyph::version`): a renderer
/// that sent them once would show the picture's first frame for as long
/// as it plays.
///
/// Red when the square stays where the first frame drew it, when it is
/// not in the Image's color, or when each time takes a texture more.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_picture_that_plays_is_drawn_again_at_each_time() {
    use gogo_ui::outlines::motion::Seconds;
    use gogo_ui::{Fit, PictureLook, Sampling};
    const GREEN: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([20, 250, 20, 255]);
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    let key: ImageKey = ImageKey::new(0);
    text.borrow_mut().set_outlines(key, gogo_text::OutlinesBytes::Read(sliding_square().into()));
    let compiled: Compiled = compile(PAGE, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;
    let image = |tint: Color_Straight_Srgb_4xU8_RGBA| Draw::Image { rect: RectEpx::new(0.0, 0.0, 40.0, 20.0), image: key, tint, fit: Fit::Distort, window: None, sampling: Sampling::Smooth };
    let mut slots: Vec<usize> = Vec::new();
    let mut drawn = |draws: &[Draw]| -> Vec<u8> {
        let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
        slots.push(ui.debug_texture_slot_count());
        read_back(&device, &queue, &tile)
    };
    let at = |pixels: &[u8], x: u32, y: u32| -> [u8; 4] {
        let i: usize = ((y * TILE.w + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    let playing = |seconds: f32| [Draw::PictureLook { look: PictureLook { current_color: Some(GREEN), time: Some(Seconds(seconds)) } }, image(GREEN)];

    let pixels: Vec<u8> = drawn(&playing(0.0));
    assert_eq!((at(&pixels, 5, 10), at(&pixels, 35, 10)), (GREEN.0, [0; 4]), "at its start the square is at the left, in the Image's color");
    let pixels: Vec<u8> = drawn(&playing(1.0));
    assert_eq!((at(&pixels, 5, 10), at(&pixels, 20, 10), at(&pixels, 35, 10)), ([0; 4], GREEN.0, [0; 4]), "half way");
    let pixels: Vec<u8> = drawn(&playing(2.0));
    assert_eq!((at(&pixels, 5, 10), at(&pixels, 35, 10)), ([0; 4], GREEN.0), "at its end the square is at the right");
    // Half see-through: the fade is the tint's alpha, the color stays.
    let faded: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([20, 250, 20, 128]);
    let pixels: Vec<u8> = drawn(&[Draw::PictureLook { look: PictureLook { current_color: Some(GREEN), time: Some(Seconds(2.0)) } }, image(faded)]);
    let [red, green, blue, alpha] = at(&pixels, 35, 10);
    assert!(red.abs_diff(10) <= 1 && green.abs_diff(125) <= 1 && blue.abs_diff(10) <= 1 && alpha == 128, "the color at half: ({red}, {green}, {blue}, {alpha})");
    drop(drawn);
    assert_eq!(slots[1..], [slots[0]; 3], "one texture, written again: {slots:?}");

    // With no look before it, the picture is at rest: the square where
    // the file draws it, black as an SVG with no color given.
    let white: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([255; 4]);
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &[image(white)], &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
    let pixels: Vec<u8> = read_back(&device, &queue, &tile);
    assert_eq!((at(&pixels, 5, 10), at(&pixels, 35, 10)), ([0, 0, 0, 255], [0; 4]));
}

/// Two boxes that share an edge leave no row and no column between them
/// part open, wherever the edge falls inside a pixel. A box thinner than
/// half a pixel is still drawn.
///
/// Needed because the renderer snaps a box to whole pixels: with only
/// its start snapped, the first box ended inside a pixel, drawn as part
/// cover, and the second started at the next whole pixel. What lay under
/// showed through as a hairline (a crop page's picture, left of its crop
/// rectangle).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn two_boxes_that_share_an_edge_leave_no_seam() {
    const WHITE: [u8; 4] = [255; 4];
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    let compiled: Compiled = compile(PAGE, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;
    let white = |x: f32, y: f32, w: f32, h: f32| -> Draw {
        Draw::Quad { rect: RectEpx::new(x, y, w, h), color: Color_Straight_Srgb_4xU8_RGBA::opaque(0xFFFFFF), corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT }
    };
    let mut drawn = |draws: &[Draw]| -> Vec<u8> {
        let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
        read_back(&device, &queue, &tile)
    };
    let at = |pixels: &[u8], x: u32, y: u32| -> [u8; 4] {
        let i: usize = ((y * TILE.w + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    // The shared edge in each quarter of a pixel, and on its middle.
    for edge in [10.125_f32, 10.5, 10.625, 10.875] {
        let pixels: Vec<u8> = drawn(&[
            // One above the other.
            white(0.0, 0.0, 40.0, edge),
            white(0.0, edge, 40.0, 40.0 - edge),
            // Side by side.
            white(50.0, 0.0, edge, 40.0),
            white(50.0 + edge, 0.0, 40.0 - edge, 40.0),
        ]);
        for i in 0..40 {
            assert_eq!(at(&pixels, 20, i), WHITE, "row {i} of the two boxes one above the other, edge at {edge}");
            assert_eq!(at(&pixels, 50 + i, 20), WHITE, "column {i} of the two boxes side by side, edge at {edge}");
        }
    }
    let pixels: Vec<u8> = drawn(&[white(0.0, 10.3, 40.0, 0.2)]);
    assert_eq!(at(&pixels, 20, 10), WHITE, "a box a fifth of a pixel high keeps one row");
    assert_eq!((at(&pixels, 20, 9), at(&pixels, 20, 11)), ([0; 4], [0; 4]), "and only one");
}

/// Boxes stacked at random, as backgrounds are: the renderer paints a big
/// one only where no opaque box above hides it, and every pixel is the one it
/// is with each box painted in full. And where it says that the frame covers
/// the whole screen, no pixel lets anything through.
///
/// Red when a rounded, a see-through or a turned box counts as hiding all
/// that is under it: a hole beside its corner or its side.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_box_painted_only_where_it_shows_gives_the_same_pixels() {
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let text: RefCell<TextEngine> = engine();
    let page: Page = compile(PAGE, &|_| None).page;
    let mut seed: u32 = 11;
    let mut below = |end: u32| -> u32 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % end
    };
    let (mut in_full, mut cut): (u64, u64) = (0, 0);
    let mut covered_count: usize = 0;
    for scene in 0..120 {
        let mut draws: Vec<Draw> = Vec::new();
        for _ in 0..8 {
            // Quarters of a unit: edges between two pixels too.
            let (x, y): (f32, f32) = (below(320) as f32 / 4.0 - 20.0, below(200) as f32 / 4.0 - 10.0);
            let rect = RectEpx::new(x, y, 20.0 + below(400) as f32 / 4.0, 15.0 + below(260) as f32 / 4.0);
            let mut color = |is_opaque: bool| Color_Straight_Srgb_4xU8_RGBA([below(256) as u8, below(256) as u8, below(256) as u8, if is_opaque { 255 } else { 90 }]);
            let (fill, other): (Color_Straight_Srgb_4xU8_RGBA, Color_Straight_Srgb_4xU8_RGBA) = (color(true), color(true));
            let see_through: Color_Straight_Srgb_4xU8_RGBA = color(false);
            let square = |color, border: f32, border_color| Draw::Quad { rect, color, corner: Epx(0.0), border: Epx(border), border_color };
            match below(14) {
                0 => draws.push(square(see_through, 0.0, other)),
                1 => draws.push(square(fill, 3.0, see_through)),
                2 => draws.push(square(fill, 3.0, other)),
                3 => draws.push(Draw::Quad { rect, color: fill, corner: Epx(12.0), border: Epx(0.0), border_color: other }),
                4 => draws.push(Draw::Circle { rect, color: fill, border: Epx(0.0), border_color: other }),
                5 => draws.extend([Draw::Gradient { rect, kind: GradientKind::Linear, angle: 30.0, corner: Epx(0.0), period: (0.0, 0.0), stops: 2 }, Draw::GradientStop { pos: 0.0, color: fill }, Draw::GradientStop { pos: 1.0, color: see_through }]),
                6 => draws.extend([Draw::RotatePush { angle: 20.0, cx: rect.center().x, cy: rect.center().y }, square(fill, 0.0, other), Draw::RotatePop]),
                7 => draws.extend([Draw::ClipPush(RectEpx::new(30.0, 20.0, 70.0, 50.0)), square(fill, 0.0, other), Draw::ClipPop]),
                8 => draws.push(Draw::Quad { rect: RectEpx::new(0.0, 0.0, 160.0, 100.0), color: fill, corner: Epx(0.0), border: Epx(0.0), border_color: other }),
                9 => draws.push(Draw::Quad { rect: RectEpx::new(0.0, 0.0, 160.0, 100.0), color: fill, corner: Epx(6.0), border: Epx(0.0), border_color: other }),
                _ => draws.push(square(fill, 0.0, other)),
            }
        }
        for px_per_epx in [1.0, 1.5] {
            let mut drawn = |leaves_out_hidden: bool| -> (Vec<u8>, u64) {
                ui.debug_set_leaves_out_hidden(leaves_out_hidden);
                let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(px_per_epx), PointEpx::ZERO, TILE);
                (read_back(&device, &queue, &tile), ui.debug_painted_px())
            };
            let (want, want_px): (Vec<u8>, u64) = drawn(false);
            let (got, got_px): (Vec<u8>, u64) = drawn(true);
            let differs: Option<usize> = got.iter().zip(&want).position(|(got, want)| got != want);
            assert_eq!(differs.map(|at| (at as u32 / 4 % TILE.w, at as u32 / 4 / TILE.w)), None, "scene {scene} at {px_per_epx}: {draws:?}");
            (in_full, cut) = (in_full + want_px, cut + got_px);
            if ui.is_every_pixel_opaque() {
                covered_count += 1;
                assert!(got.as_chunks::<4>().0.iter().all(|pixel| pixel[3] == 255), "scene {scene} at {px_per_epx} does not cover the screen: {draws:?}");
            }
        }
    }
    assert!((20..220).contains(&covered_count), "{covered_count} of 240 frames cover the screen");
    assert!(cut * 10 < in_full * 8, "{cut} pixels painted, {in_full} with every box in full");
}

/// A text of thirty lines, a word a line: the last ten are digits, which
/// no line above has.
const PAGE_TALL_TEXT: &str = r#"
View card {
    Label hello text="aa bb aa bb aa bb aa bb aa bb aa bb aa bb aa bb aa bb aa bb 11 22 33 44 55 66 77 88 99 00", font_size=14, font_color=#FFFFFF, wrap=true, width=30, halign=left, valign=top
}
"#;

/// Of a text taller than the screen only the lines that show are
/// shaped, and only their letters are drawn; the picture is the one with
/// every line shaped.
///
/// Needed for a file's text in a window: red when the renderer asks the
/// text engine for the whole text, whose every letter is then drawn and
/// whose every quad is made before the frame, to be thrown away glyph by
/// glyph.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_text_taller_than_the_screen_shapes_the_lines_in_view_alone() {
    let (device, queue) = device();
    let text: RefCell<TextEngine> = engine();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let (page, draws) = laid_out(PAGE_TALL_TEXT, TILE, &text);
    let _ = text.borrow_mut().take_work();
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
    let work: TextWork = text.borrow_mut().take_work();
    assert_eq!((work.texts_laid_out, work.shapes_to_draw), (0, 1), "laid out by the layout's measure, shaped once: {work:?}");
    assert!((2..=6).contains(&work.letters_drawn), "a and b, each at a few parts of a pixel, and no digit: {work:?}");
    assert!((8..=20).contains(&ui.quad_count()), "the letters of the lines in view: {} quads", ui.quad_count());
    let pixels: Vec<u8> = read_back(&device, &queue, &tile);
    assert!(white_pixels(&pixels, RectEpx::new(0.0, 0.0, TILE.w as f32, TILE.h as f32)) > 20, "the letters are drawn");

    // With every line shaped: more letters drawn, the same picture.
    let whole_text: RefCell<TextEngine> = engine();
    let mut whole: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    whole.debug_set_culling(false);
    let (whole_page, whole_draws) = laid_out(PAGE_TALL_TEXT, TILE, &whole_text);
    let _ = whole_text.borrow_mut().take_work();
    let want: Tex_Tile_Premul_Srgb_4xU8_RGBA = whole.render_to_texture(&device, &queue, &whole_draws, &whole_page, &mut whole_text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, TILE);
    let whole_work: TextWork = whole_text.borrow_mut().take_work();
    assert!(whole_work.letters_drawn >= work.letters_drawn + 10 && whole.quad_count() == 60, "the digits under the screen's end are drawn too: {whole_work:?}, {} quads", whole.quad_count());
    assert!(pixels == read_back(&device, &queue, &want), "the picture with every line shaped");
}

/// A card that clips, 200 px a side in the middle of a 400 px tile,
/// with white ink twice its size inside it.
const PAGE_CLIPPING_CARD: &str = r#"
View card background=#000000 {
    Panel hello width=200, height=200, halign=center, valign=center, clip_contents=true {
        Rectangle ink width=400, height=400, color=#FFFFFF
    }
}
"#;

/// The tile the clipping card is drawn on.
const CARD_TILE: WholeSizePx = WholeSizePx::new(400, 400);

/// `PAGE_CLIPPING_CARD` on `CARD_TILE`, its card turned by `angle`
/// degrees about its center; the pixels, and whether a pixel is white.
fn clipping_card_tile(angle: f32, device: &wgpu::Device, queue: &wgpu::Queue) -> Vec<u8> {
    let compiled: Compiled = compile(PAGE_CLIPPING_CARD, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;
    let mut runtime: Runtime = Runtime::new(&page);
    runtime.set_prop(page.find("hello").expect("the card"), gogo_ui::prop::ROTATE, angle);
    let text: RefCell<TextEngine> = engine();
    let screen: RectEpx = RectEpx::new(0.0, 0.0, CARD_TILE.w as f32, CARD_TILE.h as f32);
    let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let draws: Vec<Draw> = draw(&page, kept.frame());
    let mut ui: UiRenderer = UiRenderer::new(device, wgpu::TextureFormat::Rgba8Unorm, None);
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(device, queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, CARD_TILE);
    read_back(device, queue, &tile)
}

/// The red of the pixel at (`x`, `y`) of a `CARD_TILE` picture.
fn card_red(pixels: &[u8], x: u32, y: u32) -> u8 {
    pixels[((y * CARD_TILE.w + x) * 4) as usize]
}

/// A clip inside a turned box cuts along the turned box's sides.
///
/// Needed because a scissor has screen-straight sides: the card turned
/// by 45 degrees was cut along the square it was before the turn, so
/// its four tips were missing and its ink showed in the corners the
/// turned card does not reach.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_clip_inside_a_turned_box_cuts_along_the_turned_sides() {
    let (device, queue) = device();
    let turned: Vec<u8> = clipping_card_tile(45.0, &device, &queue);
    // The card turned about (200, 200) is a diamond with its tips 141 px
    // from the center.
    assert_eq!(card_red(&turned, 200, 330), 0xFF, "ink under the lower tip: outside the square before the turn, inside the turned card");
    assert_eq!(card_red(&turned, 200, 70), 0xFF, "ink under the upper tip");
    assert_eq!(card_red(&turned, 295, 295), 0x00, "no ink in a corner of the square before the turn");
    assert_eq!(card_red(&turned, 105, 105), 0x00, "no ink in the opposite corner");
    assert_eq!(card_red(&turned, 200, 200), 0xFF, "ink in the middle");
    // A side of the diamond runs through (270, 270): half covered, the
    // ramp a turned side has.
    let on_the_side: u8 = card_red(&turned, 270, 271);
    assert!(on_the_side > 0x10 && on_the_side < 0xF0, "a turned side is a ramp, not a step: {on_the_side}");
    // Not turned, the same card is cut by the scissor, as before.
    let straight: Vec<u8> = clipping_card_tile(0.0, &device, &queue);
    assert_eq!(card_red(&straight, 200, 330), 0x00, "no ink under the square");
    assert_eq!(card_red(&straight, 295, 295), 0xFF, "ink in the square's corner");
}

/// A Label on a black plate, for a rich text code writes on it.
const PAGE_RICH: &str = r#"
View card {
    Panel plate width=300, height=60, halign=left, valign=top, background=#000000 {
        Label hello text="plain", font_size=32, font_color=#FFFFFF, halign=left, valign=center
    }
}
"#;

/// A rich label draws each run in its format: letters in the label's
/// white and in a run's red, and a run's blue background with its white
/// underline under its letters.
///
/// Red when the renderer tints every letter by the label's color, or
/// leaves out the rects of a run's background and underline.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_rich_label_draws_each_run_in_its_format() {
    const RICH_TILE: WholeSizePx = WholeSizePx::new(320, 80);
    let compiled: Compiled = compile(PAGE_RICH, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let mut page: Page = compiled.page;
    let text: RefCell<TextEngine> = engine();
    let mut runtime: Runtime = Runtime::new(&page);
    let hello = page.find("hello").expect("the label");
    let mut rich: RichText = RichText::new();
    rich.push("Hi ");
    rich.push_with("Red", &TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000)), ..TextFormat::PLAIN });
    rich.push(" ");
    rich.push_with("Blue", &TextFormat { background: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x0000FF)), is_underlined: true, ..TextFormat::PLAIN });
    runtime.set_rich(&mut page, hello, rich.as_rich_str());
    let screen: RectEpx = RectEpx::new(0.0, 0.0, RICH_TILE.w as f32, RICH_TILE.h as f32);
    let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let draws: Vec<Draw> = draw(&page, kept.frame());
    assert!(draws.iter().any(|draw| matches!(draw, Draw::RichText { .. })), "{draws:#?}");
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, RICH_TILE);
    let pixels: Vec<u8> = read_back(&device, &queue, &tile);
    let at = |x: u32, y: u32| -> [u8; 4] {
        let i: usize = ((y * RICH_TILE.w + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    let every = || (0..RICH_TILE.h).flat_map(|y| (0..RICH_TILE.w).map(move |x| (x, y)));
    let count = |color: [u8; 4]| every().filter(|&(x, y)| at(x, y) == color).count();
    assert!(count([0xFF, 0xFF, 0xFF, 0xFF]) > 40, "white letters");
    assert!(count([0xFF, 0x00, 0x00, 0xFF]) > 20, "red letters");
    let blue: Vec<(u32, u32)> = every().filter(|&(x, y)| at(x, y) == [0x00, 0x00, 0xFF, 0xFF]).collect();
    assert!(blue.len() > 200, "a blue background: {} pixels", blue.len());
    let (left, right): (u32, u32) = (blue.iter().map(|p| p.0).min().unwrap_or(0), blue.iter().map(|p| p.0).max().unwrap_or(0));
    let (top, bottom): (u32, u32) = (blue.iter().map(|p| p.1).min().unwrap_or(0), blue.iter().map(|p| p.1).max().unwrap_or(0));
    // The underline: one white row across most of the blue, which no
    // letter of "Blue" has.
    let longest_white_row: u32 = (top..=bottom)
        .map(|y| {
            let (mut longest, mut run): (u32, u32) = (0, 0);
            for x in left..=right {
                run = if at(x, y) == [0xFF, 0xFF, 0xFF, 0xFF] { run + 1 } else { 0 };
                longest = longest.max(run);
            }
            longest
        })
        .max()
        .unwrap_or(0);
    assert!(longest_white_row * 10 > (right - left) * 7, "an underline across the run: {longest_white_row} of {} pixels", right - left);
}

/// Two native Checks on a light plate: a checked one, 40 epx with no
/// text, and an unchecked one beside it.
const PAGE_CHECKS: &str = r#"
theme {
    accent = #2060FF
}
View card {
    Panel plate width=160, height=100, background=#F0F0F0, halign=left, valign=top {
        Row row spacing=20, halign=left, valign=top {
            Check hello 40x40, selected=true
            Check off 40x40, font_color=#202020
        }
    }
}
"#;

/// A native Check draws on a light plate: checked, an accent box with a
/// white check mark through its lower middle; unchecked, a box edged in
/// its dark text color with the plate inside.
///
/// Red when the renderer leaves a check mark out, or an unchecked box is
/// edged in white (it vanishes on the plate).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_native_check_draws_a_check_mark_and_shows_on_a_light_plate() {
    const PLATE: [u8; 4] = [0xF0, 0xF0, 0xF0, 0xFF];
    const ACCENT: [u8; 4] = [0x20, 0x60, 0xFF, 0xFF];
    const WHITE: [u8; 4] = [0xFF, 0xFF, 0xFF, 0xFF];
    let (device, queue) = device();
    let text: RefCell<TextEngine> = engine();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let (pixels, on) = drawn_tile(PAGE_CHECKS, &mut ui, &device, &queue, &text);
    let at = |x: f32, y: f32| -> [u8; 4] {
        let i: usize = ((y as u32 * TILE.w + x as u32) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    // The 20 box sits at the Check's left, in the middle of its height.
    let (left, top): (f32, f32) = (on.x.0, on.y.0 + 10.0);
    let [[_, _], [x, y], [_, _]] = gogo_ui::draw::CHECK_MARK_POINTS;
    assert_eq!(at(left + x * 20.0, top + y * 20.0), WHITE, "a white check mark where its strokes meet");
    assert_eq!(at(left + 10.0, top + 4.0), ACCENT, "accent around the check mark");
    // The unchecked Check, 20 to the right: its box's left edge is dark,
    // its middle is the plate.
    let off_left: f32 = left + 60.0;
    let edge: [u8; 4] = at(off_left + 0.5, top + 10.0);
    assert!(edge[0] < 0x90 && edge[1] < 0x90 && edge[2] < 0x90, "a dark edge on the light plate: {edge:?}");
    assert_eq!(at(off_left + 10.0, top + 10.0), PLATE, "the plate inside an unchecked box");
}

/// A task's box in a line (Markdown's `- [ ]`, `- [x]`) is drawn in its
/// letter's color: a square's outline with the plate showing inside, and
/// for a task done a check mark through the square's lower middle.
///
/// Red when the renderer leaves a task's box out, fills it, or draws no
/// check mark in a task done.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_tasks_box_is_drawn_with_its_check_mark_once_done() {
    const RICH_TILE: WholeSizePx = WholeSizePx::new(320, 80);
    const RED: [u8; 4] = [0xFF, 0x00, 0x00, 0xFF];
    const GREEN: [u8; 4] = [0x00, 0xFF, 0x00, 0xFF];
    const PLATE: [u8; 4] = [0x00, 0x00, 0x00, 0xFF];
    let compiled: Compiled = compile(PAGE_RICH, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let mut page: Page = compiled.page;
    let text: RefCell<TextEngine> = engine();
    let mut runtime: Runtime = Runtime::new(&page);
    let hello = page.find("hello").expect("the label");
    let mut rich: RichText = RichText::new();
    rich.push_task(TaskMark::ToDo, Epx(24.0), Epx::ZERO, &TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000)), ..TextFormat::PLAIN });
    rich.push(" to do ");
    rich.push_task(TaskMark::Done, Epx(24.0), Epx::ZERO, &TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0x00FF00)), ..TextFormat::PLAIN });
    rich.push(" done");
    runtime.set_rich(&mut page, hello, rich.as_rich_str());
    let screen: RectEpx = RectEpx::new(0.0, 0.0, RICH_TILE.w as f32, RICH_TILE.h as f32);
    let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let draws: Vec<Draw> = draw(&page, kept.frame());
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, RICH_TILE);
    let pixels: Vec<u8> = read_back(&device, &queue, &tile);
    let at = |x: u32, y: u32| -> [u8; 4] {
        let i: usize = ((y * RICH_TILE.w + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    // Each box's edges, from the pixels in its color: left, top, right,
    // bottom.
    let edges = |color: [u8; 4]| -> [u32; 4] {
        let shown: Vec<(u32, u32)> = (0..RICH_TILE.h).flat_map(|y| (0..RICH_TILE.w).map(move |x| (x, y))).filter(|&(x, y)| at(x, y) == color).collect();
        assert!(shown.len() > 40, "a box in {color:?}: {} pixels", shown.len());
        [shown.iter().map(|p| p.0).min().unwrap_or(0), shown.iter().map(|p| p.1).min().unwrap_or(0), shown.iter().map(|p| p.0).max().unwrap_or(0), shown.iter().map(|p| p.1).max().unwrap_or(0)]
    };
    // The check mark's lowest point, where its two strokes meet.
    let corner_of_check = |[left, top, right, bottom]: [u32; 4]| -> (u32, u32) {
        let [[_, _], [x, y], [_, _]] = gogo_ui::draw::CHECK_MARK_POINTS;
        (left + (x * (right - left) as f32).round() as u32, top + (y * (bottom - top) as f32).round() as u32)
    };
    let to_do: [u32; 4] = edges(RED);
    assert!((22..=26).contains(&(to_do[2] - to_do[0] + 1)) && (22..=26).contains(&(to_do[3] - to_do[1] + 1)), "a square 24 pixels wide: {to_do:?}");
    assert_eq!(at((to_do[0] + to_do[2]) / 2, (to_do[1] + to_do[3]) / 2), PLATE, "the plate inside a task's box");
    let (x, y) = corner_of_check(to_do);
    assert_eq!(at(x, y), PLATE, "no check mark in a task to do");
    let done: [u32; 4] = edges(GREEN);
    assert!((22..=26).contains(&(done[2] - done[0] + 1)), "a square 24 pixels wide: {done:?}");
    let (x, y) = corner_of_check(done);
    assert_eq!(at(x, y), GREEN, "a check mark in a task done");
    assert_eq!(at((done[0] + done[2]) / 2, done[1] + (done[3] - done[1]) / 5), PLATE, "the plate around a check mark, not a filled box");
}

/// A run struck through (`~~words~~`) draws a line through its letters in
/// their color: a row of red across most of the word, between its
/// letters' top and bottom.
///
/// Red when the renderer leaves out the line through a run.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_struck_run_draws_a_line_through_its_letters() {
    const RICH_TILE: WholeSizePx = WholeSizePx::new(320, 80);
    let compiled: Compiled = compile(PAGE_RICH, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let mut page: Page = compiled.page;
    let text: RefCell<TextEngine> = engine();
    let mut runtime: Runtime = Runtime::new(&page);
    let hello = page.find("hello").expect("the label");
    let mut rich: RichText = RichText::new();
    rich.push("Hi ");
    rich.push_with("Gone", &TextFormat { color: Some(Color_Straight_Srgb_4xU8_RGBA::opaque(0xFF0000)), is_struck_through: true, ..TextFormat::PLAIN });
    runtime.set_rich(&mut page, hello, rich.as_rich_str());
    let screen: RectEpx = RectEpx::new(0.0, 0.0, RICH_TILE.w as f32, RICH_TILE.h as f32);
    let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let draws: Vec<Draw> = draw(&page, kept.frame());
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, RICH_TILE);
    let pixels: Vec<u8> = read_back(&device, &queue, &tile);
    let at = |x: u32, y: u32| -> [u8; 4] {
        let i: usize = ((y * RICH_TILE.w + x) * 4) as usize;
        [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
    };
    const RED: [u8; 4] = [0xFF, 0x00, 0x00, 0xFF];
    let red: Vec<(u32, u32)> = (0..RICH_TILE.h).flat_map(|y| (0..RICH_TILE.w).map(move |x| (x, y))).filter(|&(x, y)| at(x, y) == RED).collect();
    assert!(red.len() > 40, "red letters: {} pixels", red.len());
    let (left, right): (u32, u32) = (red.iter().map(|p| p.0).min().unwrap_or(0), red.iter().map(|p| p.0).max().unwrap_or(0));
    let (top, bottom): (u32, u32) = (red.iter().map(|p| p.1).min().unwrap_or(0), red.iter().map(|p| p.1).max().unwrap_or(0));
    // No row of "Gone"'s letters runs red across the word: only a line
    // through them does.
    let longest_red_row: u32 = (top + 2..bottom.saturating_sub(1))
        .map(|y| {
            let (mut longest, mut run): (u32, u32) = (0, 0);
            for x in left..=right {
                run = if at(x, y) == RED { run + 1 } else { 0 };
                longest = longest.max(run);
            }
            longest
        })
        .max()
        .unwrap_or(0);
    assert!(longest_red_row * 10 > (right - left) * 7, "a line through the run: {longest_red_row} of {} pixels", right - left);
}

const RADIOS: &str = r#"
View card background=#FFFFFF {
    Row halign=left, valign=top, spacing=3.3, padding=1.3 {
        choice first value=a { Radio a text="A" }
        choice second value=b { Radio b text="B" }
        choice third value=c { Radio c text="C" }
    }
}
"#;

/// A picked Radio's dot is drawn at the middle of its ring on a screen
/// of 1.25 and of 1.5 pixels an epx, wherever the Radio sits: the middle of
/// what the dot covers is the ring's.
///
/// Red when the dot is placed apart from the ring, by a rounding of its own: it
/// lands up to three quarters of a pixel right of and below the ring's middle.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_picked_radios_dot_is_at_its_rings_middle_on_a_scaled_screen() {
    const TILE_EPX: (u32, u32) = (160, 40);
    let compiled: Compiled = compile(RADIOS, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;
    let (device, queue) = device();
    for scale in [1.25_f32, 1.5] {
        let text: RefCell<TextEngine> = engine();
        let runtime: Runtime = Runtime::new(&page);
        let screen: RectEpx = RectEpx::new(0.0, 0.0, TILE_EPX.0 as f32, TILE_EPX.1 as f32);
        let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(scale), font: None, images: &[] };
        let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
        let draws: Vec<Draw> = draw(&page, kept.frame());
        // A Radio's ring: a circle with an edge that shows.
        let rings: Vec<RectEpx> = draws.iter().filter_map(|d| if let Draw::Circle { rect, border, border_color, .. } = d { (*border > Epx::ZERO && border_color.0[3] != 0).then_some(*rect) } else { None }).collect();
        assert_eq!(rings.len(), 3, "each Radio draws its ring: {draws:#?}");
        let tile_px: WholeSizePx = WholeSizePx::new((TILE_EPX.0 as f32 * scale) as u32, (TILE_EPX.1 as f32 * scale) as u32);
        let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
        let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(scale), PointEpx::ZERO, tile_px);
        let pixels: Vec<u8> = read_back(&device, &queue, &tile);
        let at = |x: u32, y: u32| -> [u8; 4] {
            let i: usize = ((y * tile_px.w + x) * 4) as usize;
            [pixels[i], pixels[i + 1], pixels[i + 2], pixels[i + 3]]
        };
        for ring in rings {
            let middle: (f32, f32) = ((ring.x + ring.w / 2.0).0 * scale, (ring.y + ring.h / 2.0).0 * scale);
            // The dot is 5 epx from its middle to its edge, and the ring's inner
            // edge is 8.5 from there.
            let reach: f32 = 7.0 * scale;
            let (mut x_sum, mut y_sum, mut sum): (f32, f32, f32) = (0.0, 0.0, 0.0);
            for y in (middle.1 - reach) as u32..=(middle.1 + reach) as u32 {
                for x in (middle.0 - reach) as u32..=(middle.0 + reach) as u32 {
                    let (across, down): (f32, f32) = (x as f32 + 0.5, y as f32 + 0.5);
                    if (across - middle.0).hypot(down - middle.1) < reach {
                        // The dot's blue has less red than the white plate.
                        let ink: f32 = f32::from(255 - at(x, y)[0]);
                        (x_sum, y_sum, sum) = (x_sum + across * ink, y_sum + down * ink, sum + ink);
                    }
                }
            }
            assert!(sum > 40.0 * 100.0, "scale {scale}: the dot is drawn, {sum} of its ink");
            let dot: (f32, f32) = (x_sum / sum, y_sum / sum);
            assert!((dot.0 - middle.0).abs() < 0.1 && (dot.1 - middle.1).abs() < 0.1, "scale {scale}, the ring at {ring:?}: the dot is about {dot:?}, the ring about {middle:?}");
        }
    }
}

/// Three shapes about one middle, each in a color channel of its own on black, in
/// a box that starts between two pixels at most scales.
const ROUND_SHAPES: &str = r#"
View card background=#000000 {
    Layers shapes halign=left, valign=top, margin_left=7.3, margin_top=5.7, width=30, height=30 {
        Circle ring width=30, height=30, border_color=#FF0000, border_thickness=2
        Circle disc width=9, height=9, halign=center, valign=center, color=#00FF00
        Arc round width=21, height=21, halign=center, valign=center, color=#0000FF, thickness=2, from=0, sweep=360
    }
}
"#;

/// A disc in the middle of a ring in the file is there on the screen too, and so
/// is an Arc, at every scale: each is drawn where layout put it, whole, with no
/// rounding to a pixel. Measured as the middle of what each covers, and how much
/// that is.
///
/// Red when a circle's corner rounds to a whole pixel by itself (at 1.5 a disc of
/// 20 in a ring of 30 has 8 pixels on one side and 7 on the other), and when the
/// smoothed edge that reaches past a circle's box is cut off.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn round_shapes_about_one_middle_are_drawn_about_it_at_every_scale() {
    const TILE_EPX: u32 = 44;
    let compiled: Compiled = compile(ROUND_SHAPES, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let page: Page = compiled.page;
    let (device, queue) = device();
    for scale in [1.0_f32, 1.25, 1.5, 1.6, 1.75, 2.0, 2.625, 3.0] {
        let text: RefCell<TextEngine> = engine();
        let runtime: Runtime = Runtime::new(&page);
        let screen: RectEpx = RectEpx::new(0.0, 0.0, TILE_EPX as f32, TILE_EPX as f32);
        let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(scale), font: None, images: &[] };
        let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
        let draws: Vec<Draw> = draw(&page, kept.frame());
        let side: u32 = (TILE_EPX as f32 * scale) as u32;
        let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
        let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(scale), PointEpx::ZERO, WholeSizePx::new(side, side));
        let pixels: Vec<u8> = read_back(&device, &queue, &tile);
        // Where the middle of what a channel covers is, and how many pixels that
        // is.
        let covered = |channel: usize| -> (f32, f32, f32) {
            let (mut x_sum, mut y_sum, mut sum): (f32, f32, f32) = (0.0, 0.0, 0.0);
            for (at, pixel) in pixels.chunks(4).enumerate() {
                let cover: f32 = f32::from(pixel[channel]) / 255.0;
                let (x, y): (f32, f32) = ((at as u32 % side) as f32 + 0.5, (at as u32 / side) as f32 + 0.5);
                (x_sum, y_sum, sum) = (x_sum + x * cover, y_sum + y * cover, sum + cover);
            }
            (x_sum / sum, y_sum / sum, sum)
        };
        let middle: (f32, f32) = ((7.3 + 15.0) * scale, (5.7 + 15.0) * scale);
        let band = |outer: f32, thick: f32| std::f32::consts::PI * ((outer * scale).powi(2) - ((outer - thick) * scale).powi(2));
        for (name, channel, area) in [("ring", 0, band(15.0, 2.0)), ("disc", 1, band(4.5, 4.5)), ("arc", 2, band(10.5, 2.0))] {
            let (x, y, covers): (f32, f32, f32) = covered(channel);
            assert!((x - middle.0).abs() < 0.06 && (y - middle.1).abs() < 0.06, "at {scale} the {name} is about {x}, {y}, not {middle:?}");
            assert!((covers - area).abs() < area * 0.03, "at {scale} the {name} covers {covers} pixels, not {area}");
        }
    }
}

/// A tile 140 x 140 whose picture fills it, and that swings when tapped.
const SWUNG_TILE: &str = r#"
View card background=#303030 {
    Button tile tap_pulse=true, width=140, height=140, halign=left, valign=top, margin=30, background=#00000000 {
        Image pic source="res://pic.png", width=fill, height=fill
    }
}
"#;

/// A picture in a tile that swings under a tap shows its own pixels all
/// through the swing.
///
/// Needed because the shader picks what a pixel draws by the quad's kind,
/// and under a swing's perspective a blended kind of 5.0 (a picture)
/// reached some pixels as 4.9999: those drew as a white rectangle, and
/// every tapped picture flashed white stripes for its swing's first frames.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_swung_picture_shows_its_pixels_through_the_swing() {
    const SWING_TILE: WholeSizePx = WholeSizePx::new(240, 200);
    const PICTURE_BLUE: u8 = 90;
    let compiled: Compiled = compile(SWUNG_TILE, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let key: ImageKey = compiled.images.get("res://pic.png").expect("the picture's key");
    let mut page: Page = compiled.page;
    let text: RefCell<TextEngine> = engine();
    let mut runtime: Runtime = Runtime::new(&page);
    let tile_node = page.find("tile").expect("the tile");
    let (device, queue) = device();
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    // Three bands that change color across, one blue all over, no white.
    let side: u32 = 100;
    let picture: Vec<u8> = (0..side).flat_map(|y| (0..side).flat_map(move |x| [(x * 2) as u8, [40u8, 140, 240][(y * 3 / side) as usize], PICTURE_BLUE, 255])).collect();
    ui.write_image_texture_only(&device, &queue, key, &picture, WholeSizePx::new(side, side));

    runtime.tap_pulse(tile_node);
    // Out to the widest swing, then on the way back.
    for step in [0.02, 0.03, 0.04, 0.05] {
        runtime.tick(&mut page, step);
        let angle: f32 = runtime.tap_pulse_angle(tile_node);
        let screen: RectEpx = RectEpx::new(0.0, 0.0, SWING_TILE.w as f32, SWING_TILE.h as f32);
        let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
        let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
        let draws: Vec<Draw> = draw(&page, kept.frame());
        assert!(draws.iter().any(|d| matches!(d, Draw::TurnPush { .. })), "at {angle} degrees the tile is drawn swung");
        let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, SWING_TILE);
        let pixels: Vec<u8> = read_back(&device, &queue, &tile);
        let white: usize = pixels.chunks(4).filter(|p| p[0] > 245 && p[1] > 245 && p[2] > 245).count();
        let shown: usize = pixels.chunks(4).filter(|p| p[2].abs_diff(PICTURE_BLUE) <= 3).count();
        assert_eq!(white, 0, "at {angle} degrees no pixel is white");
        assert!(shown > 10_000, "at {angle} degrees the picture shows: {shown} of its pixels");
    }
}


/// A white square in the middle of a black card, turned by an anim
/// about the horizontal line through its center.
const PAGE_TURNED_BACK: &str = r#"
anim tip { ink.rotate.x from=0, to=120, duration=1, easing=linear }
View card background=#000000 {
    Rectangle ink width=200, height=200, halign=center, valign=center, color=#FFFFFF
}
"#;

/// `rotate.x` turns a box about the horizontal line through its pivot:
/// its top goes away from the viewer and draws smaller, its bottom comes
/// nearer and draws larger.
///
/// Red when the shader turns about the vertical line alone, or the wrong
/// side goes away.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_box_turned_about_the_horizontal_line_shrinks_at_its_far_side() {
    let (device, queue) = device();
    let compiled: Compiled = compile(PAGE_TURNED_BACK, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let mut page: Page = compiled.page;
    let mut runtime: Runtime = Runtime::new(&page);
    let tip = page.intern_lookup("tip");
    runtime.play_id(&page, tip, gogo_ui::Finish::Nothing);
    // Half way: 60 degrees.
    runtime.tick(&mut page, 0.5);
    let text: RefCell<TextEngine> = engine();
    let screen: RectEpx = RectEpx::new(0.0, 0.0, CARD_TILE.w as f32, CARD_TILE.h as f32);
    let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &runtime), screen, &measure);
    let draws: Vec<Draw> = draw(&page, kept.frame());
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let tile: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, CARD_TILE);
    let pixels: Vec<u8> = read_back(&device, &queue, &tile);
    assert_eq!(card_red(&pixels, 200, 200), 0xFF, "the middle stays where it was");
    // The top edge, at y 100 flat, is drawn at about y 166.
    assert_eq!(card_red(&pixels, 200, 150), 0x00, "the top went away: nothing where it was");
    assert_eq!(card_red(&pixels, 200, 180), 0xFF, "and is drawn nearer the middle");
    assert_eq!(card_red(&pixels, 120, 170), 0x00, "narrower there than the square was");
    // The bottom edge, 200 wide flat, is about 377 wide at y 294.
    assert_eq!(card_red(&pixels, 40, 285), 0xFF, "the bottom came nearer: wider than the square was");
    assert_eq!(card_red(&pixels, 200, 310), 0x00, "and ends where the turn puts it");
}

/// White ink twice the size of the box that cuts it, on a black card.
/// The ink is one item of the page, and the page's `forward_exit` turns
/// it about the page's left edge.
const PAGE_TURNED_ITEM: &str = r#"
page_transition door pivot_page=0x0.5 {
    forward_enter { }
    forward_exit { each page_item { rotate.y to=120, duration=1, easing=linear } }
    back_exit { }
    back_enter { }
}
View card background=#000000, page_transition=door {
    Panel hole width=200, height=200, halign=center, valign=center, clip_contents=true {
        Rectangle ink page_item=true, width=400, height=400, color=#FFFFFF
    }
}
"#;

/// What cuts an item of a page at rest turns with the item: a row half
/// under a list's edge stays cut along that edge as it turns away.
///
/// Red when the cut stays straight on the screen (the item's turned part
/// is lost where it leaves the list's box), or is not made at all (the
/// item shows what the list hid).
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn what_cuts_a_pages_item_turns_with_it() {
    let (device, queue) = device();
    let compiled: Compiled = compile(PAGE_TURNED_ITEM, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let mut page: Page = compiled.page;
    let mut runtime: Runtime = Runtime::new(&page);
    let text: RefCell<TextEngine> = engine();
    let screen: RectEpx = RectEpx::new(0.0, 0.0, CARD_TILE.w as f32, CARD_TILE.h as f32);
    let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let (mut rects, mut draws): (Vec<RectEpx>, Vec<Draw>) = (Vec::new(), Vec::new());
    runtime.frame_retained(&mut page, screen, &measure, &mut rects, &mut draws, None);
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let flat: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, CARD_TILE);
    let flat: Vec<u8> = read_back(&device, &queue, &flat);
    assert_eq!((card_red(&flat, 85, 200), card_red(&flat, 250, 200)), (0x00, 0xFF), "flat: cut to the box, x 100 to 300");

    assert!(runtime.play_page_slot(&page, gogo_ui::page::PageSlot::ForwardExit, None));
    // Half way: 60 degrees.
    runtime.tick(&mut page, 0.5);
    runtime.frame_retained(&mut page, screen, &measure, &mut rects, &mut draws, None);
    assert!(draws.iter().any(|d| matches!(d, Draw::TurnPush { is_clip_turned: true, .. })), "the item turns, and its clips with it");
    let turned: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, CARD_TILE);
    let turned: Vec<u8> = read_back(&device, &queue, &turned);
    // The box's sides at x 100 and 300 are drawn at about x 78 and 171.
    assert_eq!(card_red(&turned, 85, 200), 0xFF, "the cut's left side turned with the ink: ink left of where the box is");
    assert_eq!(card_red(&turned, 150, 200), 0xFF, "ink in the turned box");
    assert_eq!(card_red(&turned, 185, 200), 0x00, "the cut's right side turned too: no ink the box hid");
    assert_eq!(card_red(&turned, 250, 200), 0x00, "nothing where the box was");
    assert_eq!(card_red(&turned, 120, 110), 0x00, "above the turned box, which is lower at its near side than the square");
}

/// `CARD_TILE` drawn from `source` at rest, and again `seconds` into
/// its page's `forward_exit`.
fn card_at_rest_and_in_forward_exit(source: &str, seconds: f32) -> (Vec<u8>, Vec<u8>) {
    let (device, queue) = device();
    let compiled: Compiled = compile(source, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let mut page: Page = compiled.page;
    let mut runtime: Runtime = Runtime::new(&page);
    let text: RefCell<TextEngine> = engine();
    let screen: RectEpx = RectEpx::new(0.0, 0.0, CARD_TILE.w as f32, CARD_TILE.h as f32);
    let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
    let (mut rects, mut draws): (Vec<RectEpx>, Vec<Draw>) = (Vec::new(), Vec::new());
    runtime.frame_retained(&mut page, screen, &measure, &mut rects, &mut draws, None);
    let mut ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
    let at_rest: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, CARD_TILE);
    let at_rest: Vec<u8> = read_back(&device, &queue, &at_rest);
    assert!(runtime.play_page_slot(&page, gogo_ui::page::PageSlot::ForwardExit, None));
    runtime.tick(&mut page, seconds);
    runtime.frame_retained(&mut page, screen, &measure, &mut rects, &mut draws, None);
    let played: Tex_Tile_Premul_Srgb_4xU8_RGBA = ui.render_to_texture(&device, &queue, &draws, &page, &mut text.borrow_mut(), None, PxPerEpx(1.0), PointEpx::ZERO, CARD_TILE);
    (at_rest, read_back(&device, &queue, &played))
}

/// White ink 100 wide in the middle of a black card. The page's
/// `forward_exit` brings it toward the person, as far as the page's
/// camera is (368.35 for a page 400 high) in one second.
const PAGE_ITEM_COMES_NEARER: &str = r#"
page_transition nearer {
    forward_enter { }
    forward_exit { each page_item { translate.z to=368.35, duration=1, easing=linear } }
    back_exit { }
    back_enter { }
}
View card background=#000000, page_transition=nearer {
    Rectangle ink page_item=true, width=100, height=100, halign=center, valign=center, color=#FFFFFF
}
"#;

/// `translate.z` is seen in the pixels: half way to the camera the ink
/// covers twice the width and height.
///
/// Red when the draw list says larger and the renderer draws the ink as
/// it was.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn an_item_brought_nearer_covers_more_of_the_page() {
    let (at_rest, nearer) = card_at_rest_and_in_forward_exit(PAGE_ITEM_COMES_NEARER, 0.5);
    assert_eq!((card_red(&at_rest, 120, 200), card_red(&at_rest, 200, 200)), (0x00, 0xFF), "at rest: x 150 to 250");
    assert_eq!((card_red(&nearer, 120, 200), card_red(&nearer, 200, 120)), (0xFF, 0xFF), "half way: x and y 100 to 300");
    assert_eq!((card_red(&nearer, 90, 200), card_red(&nearer, 200, 310)), (0x00, 0x00), "and no further");
}

/// White ink that fills a black card, as one face of a cube: the page's
/// `forward_exit` turns it a quarter turn about the cube's middle, half
/// the page's width behind the page.
const PAGE_CUBE_FACE: &str = r#"
page_transition cube pivot_page=0.5x0.5, pivot_depth=0.5 {
    forward_enter { }
    forward_exit { each page_item { rotate.y to=90, duration=1, easing=linear } }
    back_exit { }
    back_enter { }
}
View card background=#000000, page_transition=cube {
    Rectangle ink page_item=true, width=fill, height=fill, color=#FFFFFF
}
"#;

/// `pivot_depth=` is seen in the pixels. An eighth of a turn about the
/// cube's middle takes the face's left edge to the middle of the page
/// and nearer, and its right edge to the right and away: the face is
/// drawn from x 200 to about x 383, 259 high at its right edge.
///
/// Red when the face turns about its own middle: ink would be left of
/// the page's middle too.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_page_with_pivot_depth_turns_as_a_face_of_a_cube() {
    let (at_rest, turned) = card_at_rest_and_in_forward_exit(PAGE_CUBE_FACE, 0.5);
    assert_eq!((card_red(&at_rest, 150, 200), card_red(&at_rest, 395, 200)), (0xFF, 0xFF), "at rest: all of the card");
    assert_eq!(card_red(&turned, 150, 200), 0x00, "no ink left of the page's middle");
    assert_eq!((card_red(&turned, 210, 200), card_red(&turned, 300, 200), card_red(&turned, 375, 200)), (0xFF, 0xFF, 0xFF), "the face, from the middle to the right");
    assert_eq!(card_red(&turned, 395, 200), 0x00, "the right edge is nearer the middle than the card's side");
    assert_eq!((card_red(&turned, 370, 40), card_red(&turned, 370, 100)), (0x00, 0xFF), "the far side is lower than the card");
    assert_eq!(card_red(&turned, 210, 5), 0xFF, "the near side is taller than the card");
}

/// The labels, the uploaded picture and the picture the host draws into, of
/// `a_frame_painted_by_its_changed_parts_is_the_whole_frame`.
const PAGE_OF_PARTS: &str = r#"
View card {
    Row shelf halign=left, valign=top, spacing=20 {
        Image photo 40x40, source="res://photo.png"
        Image live 40x40, source="res://live.png"
        Label hello text="Hello there", font_size=32, font_color=#FFFFFF
        Label typed text="Typed by hand", font_size=14, font_color=#20FF60
        Surface world draw=gpu, width=10, height=10
        Surface faded draw=gpu, width=10, height=10
    }
}
"#;

/// What the code of both Surfaces of `PAGE_OF_PARTS` draws: a triangle that
/// gets lighter to the right, over a part of the Surface's rectangle.
const WORLD_SHADER: &str = "
override blue: f32;
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(1.0, -0.2), vec2<f32>(-0.3, 1.0));
    return vec4<f32>(corners[index], 0.0, 1.0);
}
@fragment
fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return vec4<f32>(at.x / 1000.0, at.y / 700.0, blue, 1.0);
}
";

/// Paints frames into pictures that take turns and keep what is in them, as a
/// window's do, by the parts that changed since; and each into a picture of
/// its own.
struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    ui: UiRenderer,
    /// In turn, each with the frame it shows.
    kept: Vec<(wgpu::Texture, FrameCells)>,
    own: wgpu::Texture,
    /// What the code of the page's Surfaces can draw, which of them it draws,
    /// and its id.
    worlds: Vec<wgpu::RenderPipeline>,
    world: usize,
    world_id: ContentId,
}

impl Painter {
    const SIZE: WholeSizePx = WholeSizePx::new(1000, 700);
    /// The color behind the page: 51, 102 and 204 of 255.
    const BACKGROUND: wgpu::Color = wgpu::Color { r: 0.2, g: 0.4, b: 0.8, a: 1.0 };

    fn new(kept_count: usize) -> Painter {
        let (device, queue) = device();
        let ui: UiRenderer = UiRenderer::new(&device, wgpu::TextureFormat::Rgba8Unorm, None);
        let picture = || {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some("a frame"),
                size: wgpu::Extent3d { width: Painter::SIZE.w, height: Painter::SIZE.h, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let kept: Vec<(wgpu::Texture, FrameCells)> = (0..kept_count).map(|_| (picture(), FrameCells::default())).collect();
        let own: wgpu::Texture = picture();
        let shader: wgpu::ShaderModule = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(WORLD_SHADER.into()) });
        let worlds: Vec<wgpu::RenderPipeline> = [0.1, 0.5, 0.9]
            .iter()
            .map(|blue| {
                let constants: [(&str, f64); 1] = [("blue", *blue)];
                let compilation_options = wgpu::PipelineCompilationOptions { constants: &constants, ..Default::default() };
                device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: None,
                    layout: None,
                    vertex: wgpu::VertexState { module: &shader, entry_point: Some("vs_main"), compilation_options: compilation_options.clone(), buffers: &[] },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState { module: &shader, entry_point: Some("fs_main"), compilation_options, targets: &[Some(wgpu::TextureFormat::Rgba8Unorm.into())] }),
                    multiview_mask: None,
                    cache: None,
                })
            })
            .collect();
        Painter { device, queue, ui, kept, own, worlds, world: 0, world_id: ContentId::next() }
    }

    /// Paints `draws` both ways. Returns the parts it painted of the picture
    /// whose turn it was, and the first pixel where the two pictures differ.
    fn paint(&mut self, draws: &[Draw], page: &Page, text: &RefCell<TextEngine>) -> (ChangedParts, Option<(u32, u32)>) {
        self.ui.prepare(&self.device, &self.queue, draws, PxPerEpx(1.0), Painter::SIZE, page, &mut text.borrow_mut());
        self.ui.ask_surface_contents(&mut |_| Some(self.world_id));
        let world: &wgpu::RenderPipeline = &self.worlds[self.world];
        let draw_world = |target: &mut SurfaceTarget<'_, '_>| {
            target.pass().set_pipeline(world);
            target.pass().draw(0..3, 0..1);
        };
        let mut encoder: wgpu::CommandEncoder = self.device.create_command_encoder(&Default::default());
        self.ui.render_surface_pictures(&self.device, &mut encoder, &mut |_, target| draw_world(target));
        self.queue.submit([encoder.finish()]);
        let mut shows = FrameCells::default();
        self.ui.fill_frame_cells(&mut shows);
        self.kept.rotate_left(1);
        let (kept, kept_shows): &mut (wgpu::Texture, FrameCells) = &mut self.kept[0];
        let changed: ChangedParts = shows.changed_since(kept_shows);
        *kept_shows = shows;
        for (picture, changed) in [(&*kept, &changed), (&self.own, &ChangedParts::Whole)] {
            let view: wgpu::TextureView = picture.create_view(&Default::default());
            let load: wgpu::LoadOp<wgpu::Color> = if *changed == ChangedParts::Whole { wgpu::LoadOp::Clear(Painter::BACKGROUND) } else { wgpu::LoadOp::Load };
            let mut encoder: wgpu::CommandEncoder = self.device.create_command_encoder(&Default::default());
            let mut call_count: usize = 0;
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: None,
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load, store: wgpu::StoreOp::Store } })],
                    depth_stencil_attachment: None,
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                let mut draw_gpu = |_: &SurfacePlace, target: &mut SurfaceTarget<'_, '_>| {
                    call_count += 1;
                    draw_world(target);
                };
                match changed {
                    ChangedParts::Whole => self.ui.render_with(&mut pass, &mut draw_gpu),
                    ChangedParts::Parts(parts) => {
                        if !self.ui.is_every_pixel_opaque() {
                            self.ui.fill_parts(&self.device, &self.queue, &mut pass, parts, Painter::BACKGROUND);
                        }
                        self.ui.render_parts(&mut pass, parts, &mut draw_gpu);
                    }
                }
            }
            assert!(call_count <= 1, "the code of one Surface ran {call_count} times for {changed:?}");
            self.queue.submit([encoder.finish()]);
        }
        let (kept, own): (Vec<u8>, Vec<u8>) = (read_texture(&self.device, &self.queue, kept), read_texture(&self.device, &self.queue, &self.own));
        let differs: Option<usize> = if kept == own { None } else { kept.iter().zip(&own).position(|(kept, own)| kept != own) };
        (changed, differs.map(|at| (at as u32 / 4 % Painter::SIZE.w, at as u32 / 4 / Painter::SIZE.w)))
    }
}

/// Frame after frame, each with one or two things of the one before changed,
/// painted by its changed parts into a picture that shows the third before:
/// every pixel is the one of the frame painted whole. A picture whose pixels alone
/// change, with its box as it was, is a change too, and so is a Surface whose
/// code draws something else.
///
/// Needed because a part that is missed stays on screen as it was: half of a
/// moved card, or a ring that stopped. The later half of the frames has no box
/// behind its things, as a page over a canvas: the color behind the page shows
/// between them, and a part that is not filled first keeps what moved away.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn a_frame_painted_by_its_changed_parts_is_the_whole_frame() {
    use gogo_ui::outlines::motion::Seconds;
    use gogo_ui::{Fit, PictureLook, Sampling};
    let mut painter: Painter = Painter::new(3);
    let text: RefCell<TextEngine> = engine();
    let compiled: Compiled = compile(PAGE_OF_PARTS, &|_| None);
    assert!(!has_errors(&compiled.diags), "{:?}", compiled.diags);
    let photo: ImageKey = compiled.images.get("res://photo.png").expect("the photo's key");
    let live: ImageKey = compiled.images.get("res://live.png").expect("the live picture's key");
    let ring: ImageKey = ImageKey::new(live.index().max(photo.index()) as u32 + 1);
    text.borrow_mut().set_outlines(ring, gogo_text::OutlinesBytes::Read(sliding_square().into()));
    let page: Page = compiled.page;
    let [world, faded]: [NodeId; 2] = ["world", "faded"].map(|name| page.find(name).expect("a Surface of the page"));
    let labels: Vec<Draw> = {
        let measure = EpxMeasure { engine: &text, px_per_epx: PxPerEpx(1.0), font: None, images: &[] };
        let kept: KeptFrame = KeptFrame::fresh(&page, resolve(&page, &Runtime::new(&page)), RectEpx::new(0.0, 0.0, 1000.0, 700.0), &measure);
        draw(&page, kept.frame()).into_iter().filter(|draw| matches!(draw, Draw::Text { .. })).collect()
    };
    assert_eq!(labels.len(), 2);
    let live_texture: wgpu::Texture = painter.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("the program's own picture"),
        size: wgpu::Extent3d { width: 8, height: 8, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let external: ExternalImage = painter.ui.external_image(live);
    painter.ui.set_external_image(&painter.device, external, Tex_Image_Straight_Srgb_4xU8_RGBA::new(&live_texture), Pixels::Changed);

    let mut seed: u32 = 3;
    let mut below = |end: u32| -> u32 {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 16) % end
    };
    // One thing of a frame; its box is in quarters of a unit, some of it
    // outside the window.
    let thing = |below: &mut dyn FnMut(u32) -> u32| -> Vec<Draw> {
        let rect = RectEpx::new(below(4200) as f32 / 4.0 - 40.0, below(3000) as f32 / 4.0 - 40.0, 10.0 + below(500) as f32 / 4.0, 10.0 + below(500) as f32 / 4.0);
        let mut color = |alpha: u8| Color_Straight_Srgb_4xU8_RGBA([below(256) as u8, below(256) as u8, below(256) as u8, alpha]);
        let (fill, other, see_through): (Color_Straight_Srgb_4xU8_RGBA, Color_Straight_Srgb_4xU8_RGBA, Color_Straight_Srgb_4xU8_RGBA) = (color(255), color(255), color(90));
        let square = |color| Draw::Quad { rect, color, corner: Epx(0.0), border: Epx(0.0), border_color: other };
        match below(12) {
            0 => vec![square(see_through)],
            1 => vec![Draw::Quad { rect, color: fill, corner: Epx(9.0), border: Epx(2.0), border_color: see_through }],
            2 => vec![Draw::Circle { rect, color: fill, border: Epx(3.0), border_color: other }],
            3 => vec![Draw::RotatePush { angle: below(360) as f32, cx: rect.center().x + Epx(30.0), cy: rect.center().y }, square(fill), Draw::RotatePop],
            4 => vec![Draw::ClipPush(RectEpx::new(rect.x.0 + 5.0, rect.y.0 + 7.0, 40.0, 30.0)), Draw::Circle { rect, color: fill, border: Epx(0.0), border_color: other }, Draw::ClipPop],
            5 => vec![Draw::Arc { rect, color: fill, from: below(360) as f32, sweep: 200.0, thickness: Epx(4.0), dash: (0.0, 0.0, 0.0) }],
            6 | 7 => match labels[below(2) as usize] {
                Draw::Text { rect: own, text, key, font_size, halign, valign, wrap, font, clip, .. } => vec![Draw::Text { rect: RectEpx::new(rect.x.0, rect.y.0, own.w.0, own.h.0), text, key, font_size, color: fill, halign, valign, wrap, font, clip }],
                other => panic!("{other:?}"),
            },
            8 => vec![Draw::Quad { rect: RectEpx::new(below(1000) as f32, 0.0, 300.0, 700.0), color: fill, corner: Epx(0.0), border: Epx(0.0), border_color: other }],
            _ => vec![square(fill)],
        }
    };
    let mut things: Vec<Vec<Draw>> = (0..30).map(|_| thing(&mut below)).collect();
    let (mut whole_count, mut painted, mut frame_count): (usize, u64, u64) = (0, 0, 0);
    let mut gradient: [u8; 2] = [10, 200];
    let mut playing: f32 = 0.0;
    let mut world_at: (f32, f32) = (560.0, 390.0);
    let (mut same_left, mut same_count): (usize, usize) = (0, 0);
    let mut photo_color: [u8; 4] = [200, 30, 30, 255];
    painter.ui.write_image_texture_only(&painter.device, &painter.queue, photo, &solid(photo_color, 8, 8), WholeSizePx::new(8, 8));
    for frame in 0..400 {
        // What changes is one thing, or the pixels of one of the four whose
        // box and place stay.
        let at: usize = below(things.len() as u32) as usize;
        let is_same: bool = match below(15) {
            _ if same_left > 0 => {
                same_left -= 1;
                true
            }
            0 => {
                things.remove(at);
                false
            }
            1 | 2 => {
                things.insert(at, thing(&mut below));
                false
            }
            3 => {
                let last: usize = things.len() - 1;
                things.swap(at, last);
                false
            }
            4 => {
                gradient = [below(256) as u8, below(256) as u8];
                false
            }
            5 => {
                playing = below(20) as f32 / 10.0;
                false
            }
            6 => {
                photo_color = [below(256) as u8, 30, 30, 255];
                painter.ui.write_image_texture_only(&painter.device, &painter.queue, photo, &solid(photo_color, 8, 8), WholeSizePx::new(8, 8));
                false
            }
            // Four frames with nothing else changed: all three pictures.
            7 => {
                same_left = 3;
                true
            }
            // The program draws into its own picture, and says so.
            8 => {
                let live_pixels: Vec<u8> = solid([below(256) as u8, 90, 90, 255], 8, 8);
                painter.queue.write_texture(live_texture.as_image_copy(), &live_pixels, wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(32), rows_per_image: Some(8) }, wgpu::Extent3d { width: 8, height: 8, depth_or_array_layers: 1 });
                painter.ui.set_external_image(&painter.device, external, Tex_Image_Straight_Srgb_4xU8_RGBA::new(&live_texture), Pixels::Changed);
                false
            }
            // The Surfaces' code draws something else, and says so.
            9 => {
                painter.world = below(3) as usize;
                painter.world_id = ContentId::next();
                false
            }
            // The Surface moves, and its code draws what it drew.
            10 => {
                world_at = (540.0 + below(200) as f32 / 4.0, 380.0 + below(100) as f32 / 4.0);
                false
            }
            _ => {
                things[at] = thing(&mut below);
                false
            }
        };

        let white = Color_Straight_Srgb_4xU8_RGBA([255; 4]);
        let image = |x: f32, image: ImageKey| Draw::Image { rect: RectEpx::new(x, 300.0, 40.0, 40.0), image, tint: white, fit: Fit::Distort, window: None, sampling: Sampling::Smooth };
        let mut draws: Vec<Draw> = vec![Draw::Quad { rect: RectEpx::new(0.0, 0.0, 1000.0, 700.0), color: Color_Straight_Srgb_4xU8_RGBA([20, 22, 30, 255]), corner: Epx(0.0), border: Epx(0.0), border_color: white }];
        if frame >= 200 {
            draws.clear();
        }
        // The Surfaces are between the things: over some and under the others.
        let (under, over): (&[Vec<Draw>], &[Vec<Draw>]) = things.split_at(things.len() / 2);
        draws.extend(under.iter().flatten().cloned());
        draws.push(Draw::GpuSurface { rect: RectEpx::new(world_at.0, world_at.1, 300.0, 280.5), surface: world, alpha: 1.0, brightness: 1.0 });
        draws.push(Draw::GpuSurface { rect: RectEpx::new(40.0, 400.0, 130.0, 140.0), surface: faded, alpha: 0.6, brightness: 1.0 });
        draws.extend(over.iter().flatten().cloned());
        draws.extend([
            image(20.0, photo),
            image(200.0, live),
            Draw::PictureLook { look: PictureLook { current_color: Some(white), time: Some(Seconds(playing)) } },
            image(420.0, ring),
            Draw::Gradient { rect: RectEpx::new(700.0, 300.0, 60.0, 60.0), kind: GradientKind::Linear, angle: 30.0, corner: Epx(0.0), period: (0.0, 0.0), stops: 2 },
            Draw::GradientStop { pos: 0.0, color: Color_Straight_Srgb_4xU8_RGBA([gradient[0], 0, 0, 255]) },
            Draw::GradientStop { pos: 1.0, color: Color_Straight_Srgb_4xU8_RGBA([0, gradient[1], 0, 255]) },
        ]);
        let (changed, differs): (ChangedParts, Option<(u32, u32)>) = painter.paint(&draws, &page, &text);
        assert_eq!(differs, None, "frame {frame}, painted {changed:?}");
        match changed {
            ChangedParts::Whole => whole_count += 1,
            ChangedParts::Parts(parts) => {
                frame_count += 1;
                painted += parts.iter().map(|[_, _, width, height]| u64::from(width * height)).sum::<u64>();
                same_count = if is_same { same_count + 1 } else { 0 };
                assert!(same_count < 3 || parts.is_empty(), "frame {frame}: nothing changed, {parts:?}");
            }
        }
    }
    assert!(whole_count < 40, "{whole_count} of 400 frames painted whole");
    assert!(painted < frame_count * 1000 * 700 / 4, "{painted} pixels in {frame_count} frames");
}

/// The same page with another text engine is painted again where its letters
/// are: the texture they are drawn from holds that engine's now.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn letters_of_another_engine_are_a_change() {
    let mut painter: Painter = Painter::new(1);
    let (page, draws): (Page, Vec<Draw>) = laid_out(PAGE_OTHER_LETTERS, TILE, &engine());
    let first: RefCell<TextEngine> = engine();
    assert_eq!(painter.paint(&draws, &page, &first), (ChangedParts::Whole, None));
    assert_eq!(painter.paint(&draws, &page, &first), (ChangedParts::Parts(Parts::default()), None));
    let (changed, differs): (ChangedParts, Option<(u32, u32)>) = painter.paint(&draws, &page, &engine());
    assert_ne!(changed, ChangedParts::Parts(Parts::default()));
    assert_eq!(differs, None);
}
