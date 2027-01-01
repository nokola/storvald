//! The gogo draw list on wgpu: one instanced draw of UI quads per (clip,
//! texture) batch.
//!
//! Needed so that a whole page costs one buffer write and a handful of
//! draw calls.
//!
//! The page's rects are epx and are scaled to device pixels here
//! (`gogo-ui` never sees a device pixel). Text is shaped by `gogo-text`
//! into glyph quads over the pages of its atlases (a texture per sheet of
//! four pages, `UiRenderer::page_slot`); images are RGBA
//! textures the host uploads by `ImageKey` (`write_image_texture_only`).
//! A gradient is ONE quad whose stops sit in a row of the gradient tables
//! (`GradientTable`); a `RotatePush` turns every quad until its pop about
//! the given center, a `TurnPush` turns them in 3D about a hinge
//! under a perspective camera (the WP7 turnstile), and a
//! `TextStretch` maps one glyph's ink box onto its rect.

use crate::cells::{ContentId, Drawn, FrameCells, mix, number_of};
use crate::hidden::{AreaPx, BigQuad, Pieces, around, is_all_hidden, pieces_left, px_touched_by, px_wholly_in, shared, size_px};
use crate::textures::{Pixels, Tex_Image_Straight_Srgb_4xU8_RGBA, Tex_Tile_Premul_Srgb_4xU8_RGBA};
use crate::timings::{PrepareStage, PrepareTimings};
use std::collections::HashMap;
use std::time::Instant;

use gogo_ui::draw::{ClipText, Draw, Fit, GradientKind, Mark, Sampling, TextAlign, area_px_box, curve_px_box, cut_path, line_px_box, stroke_px};
use gogo_ui::{Epx, PointEpx, Px, PxPerEpx, RectEpx, RectPx, TaskMark, WholeSizePx};
use gogo_ui::locale::Locale;
use gogo_ui::page::{NO_STR, NodeId, Page};
use gogo_ui::ImageKey;
use gogo_text::{ATLAS_PAGES_KEPT, Atlas, AtlasPart, AtlasSent, BigGlyph, BigGlyphId, GlyphQuad, RichInLabel, RunRect, RunRectKind, TextEngine, TextPx, TextWork, text_shape_box};


/// Where `UiRenderer::warm_text` stopped.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Warmed {
    /// Every text of the list is shaped, and its letters are written to
    /// their texture.
    All,
    /// Time was up at this command: next call goes on from it.
    UpTo(usize),
    /// Letters' texture had no room: a text of the list emptied one of
    /// its pages, or made it grow past the pages it keeps
    /// (`gogo_text::ATLAS_PAGES_KEPT`). The walk stopped there.
    ///
    /// Needed so warming never pushes out, text after text, the letters
    /// pages on screen need: a caller stops warming this list.
    Full,
}

/// A frame's draw lists, in draw order, each with the page that owns its
/// strings. A slice, an array or a `Vec` of `(draws, page)` pairs is one.
///
/// Needed so that `UiRenderer::prepare_pages` takes the lists as a walk:
/// a host that keeps its pages in a structure of its own implements this
/// and builds no vector of pairs per frame, so its frame stays free of
/// allocations.
///
/// A page outlives the walk (it lives in the host); a list may be a copy
/// made for the call (a page drawn mid-slide).
///
/// The clips a list opens with, before any other command, frame it: the
/// screen of a page laid out at a size of its own, the box a child page
/// is in. A box of the list that a page transition turns in 3D is cut
/// at the frame as the screen shows it; every other clip turns with the
/// box (`Draw::TurnPush`).
pub trait DrawLists {
    fn for_each_list<'a>(&'a self, f: &mut dyn FnMut(&[Draw], &'a Page));
}

impl DrawLists for [(&[Draw], &Page)] {
    fn for_each_list<'a>(&'a self, f: &mut dyn FnMut(&[Draw], &'a Page)) {
        for (draws, page) in self {
            f(draws, page);
        }
    }
}

impl<const N: usize> DrawLists for [(&[Draw], &Page); N] {
    fn for_each_list<'a>(&'a self, f: &mut dyn FnMut(&[Draw], &'a Page)) {
        self.as_slice().for_each_list(f);
    }
}

impl DrawLists for Vec<(&[Draw], &Page)> {
    fn for_each_list<'a>(&'a self, f: &mut dyn FnMut(&[Draw], &'a Page)) {
        self.as_slice().for_each_list(f);
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Quad {
    rect: [f32; 4],
    color: [f32; 4],
    border_color: [f32; 4],
    /// corner, border, kind, angle.
    params: [f32; 4],
    /// Glyph/image: u0, v0, u1, v1. Gradient: its table row, the slot
    /// count, the tiling period's start and length. Arc: the dash offset,
    /// dash and period. A rect with per-corner radii: the four radii. A mark:
    /// its first two points.
    uv: [f32; 4],
    /// sin, cos of the rotation and its center (device px); `[0, 1, 0, 0]` = none.
    rot: [f32; 4],
    /// Arc-wedge mask: center x, y (device px), from (radians),
    /// span (radians). span < 0 = none; span 0 hides the quad whole.
    wedge: [f32; 4],
    /// The 3D turn about the vertical line: sin, cos of its angle, and
    /// the hinge's x and y (device px).
    turn: [f32; 4],
    /// The turn's camera: on x, y (device px), its distance (device px;
    /// 0 = no turn), and the angle of the turn about the horizontal
    /// line (radians).
    eye: [f32; 4],
}

/// The quad of `mark` across `rect`, its strokes `thickness` wide
/// (`Draw::Mark`, a task done in Markdown), not turned and not masked.
///
/// The mark's three points (`Mark::points`) go with it: two in `uv`, the
/// third in the two numbers of `params` this kind has no other use for.
fn mark_quad(rect: [f32; 4], mark: Mark, color: [f32; 4], thickness: f32) -> Quad {
    let [a, b, c]: [[f32; 2]; 3] = mark.points();
    Quad { rect, color, border_color: [0.0; 4], params: [thickness, c[0], KIND_MARK, c[1]], uv: [a[0], a[1], b[0], b[1]], rot: NO_ROT, wedge: NO_WEDGE, turn: NO_TURN, eye: NO_EYE }
}

/// The quad of a box across `rect` (device px) in `color` alone.
fn flat_quad(rect: [f32; 4], color: [f32; 4]) -> Quad {
    Quad { rect, color, border_color: [0.0; 4], params: [0.0, 0.0, KIND_RECT, 0.0], uv: NO_UV, rot: NO_ROT, wedge: NO_WEDGE, turn: NO_TURN, eye: NO_EYE }
}

const NO_ROT: [f32; 4] = [0.0, 1.0, 0.0, 0.0];
const NO_WEDGE: [f32; 4] = [0.0, 0.0, 0.0, -1.0];
const NO_TURN: [f32; 4] = [0.0, 1.0, 0.0, 0.0];
const NO_EYE: [f32; 4] = [0.0; 4];

/// The fourth number of a quad's mask (`Quad::wedge`) at and under which
/// the mask is a turned clip (`TurnedClip::mask`). A wedge has 0 or more
/// there, and no mask has -1 (`NO_WEDGE`).
const TURNED_CLIP_MASK_W: f32 = -2.0;

/// A clip pushed inside a turn (`Draw::ClipPush` after a
/// `Draw::RotatePush`): its rectangle in the turned box's own axes, in
/// device px before the turn, and the turn it was pushed under.
///
/// Needed because a scissor has screen-straight sides: a Scroll in a
/// card turned by 20 degrees was cut along the rectangle the Scroll had
/// before the turn.
///
/// Mechanism: the scissor takes the screen-straight box around the
/// turned rectangle (`bounds`), and each quad under the clip carries
/// the rectangle in its mask slot (`mask`). Only the `turned_clip`
/// pipeline of a `PipelinePair` reads it there, so a frame with no such
/// clip runs the shaders it ran before.
///
/// A box turned again INSIDE the clip is cut by the scissor's box
/// alone: its quads turn about another center, and the mask is in the
/// clip's axes. A wedge inside the clip keeps its own mask and loses
/// the clip's.
#[derive(Clone, Copy, PartialEq)]
struct TurnedClip {
    /// x, y, width, height.
    rect: [f32; 4],
    /// sin, cos, center x, center y, as `Quad::rot`.
    rot: [f32; 4],
}

impl TurnedClip {
    /// What a quad under this clip carries in its mask slot: the
    /// rectangle's center x and y, its half width, and its half height
    /// as `TURNED_CLIP_MASK_W - half height` (ui_turned_clip.wgsl reads
    /// it back).
    fn mask(&self) -> [f32; 4] {
        let [x, y, w, h] = self.rect;
        [x + w * 0.5, y + h * 0.5, w * 0.5, TURNED_CLIP_MASK_W - h * 0.5]
    }

    /// The screen-straight box around the turned rectangle: left, top,
    /// right, bottom.
    fn bounds(&self) -> [f32; 4] {
        let [sin, cos, cx, cy] = self.rot;
        let [x, y, w, h] = self.rect;
        let mut bounds: [f32; 4] = [f32::MAX, f32::MAX, f32::MIN, f32::MIN];
        for (px, py) in [(x, y), (x + w, y), (x, y + h), (x + w, y + h)] {
            // The vertex stage's own turn (ui.wgsl `vs_main`).
            let (rx, ry): (f32, f32) = (px - cx, py - cy);
            let (tx, ty): (f32, f32) = (cx + rx * cos - ry * sin, cy + rx * sin + ry * cos);
            bounds = [bounds[0].min(tx), bounds[1].min(ty), bounds[2].max(tx), bounds[3].max(ty)];
        }
        bounds
    }

    /// This clip inside `outer`, a clip of the same turn: the part of
    /// the rectangle both have.
    fn within(&self, outer: &TurnedClip) -> TurnedClip {
        let x0: f32 = self.rect[0].max(outer.rect[0]);
        let y0: f32 = self.rect[1].max(outer.rect[1]);
        let x1: f32 = (self.rect[0] + self.rect[2]).min(outer.rect[0] + outer.rect[2]);
        let y1: f32 = (self.rect[1] + self.rect[3]).min(outer.rect[1] + outer.rect[3]);
        TurnedClip { rect: [x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)], rot: self.rot }
    }
}

/// ui.wgsl's `vs_main` and `fs_main`, as written there: the two lines
/// `turned_clip_shader` turns into plain functions.
const VS_MAIN_HEAD: &str = "@vertex\nfn vs_main(@builtin(vertex_index) vi: u32, q: Quad) -> VsOut {";
const FS_MAIN_HEAD: &str = "@fragment\nfn fs_main(in: VsOut) -> @location(0) vec4<f32> {";

/// The shader of a `PipelinePair`'s `turned_clip` pipeline: ui.wgsl
/// with its `vs_main` as the function `place` and its `fs_main` as the
/// function `shade`, and ui_turned_clip.wgsl's two entry points after
/// them.
///
/// Needed so the clip's shader draws every kind of quad with ui.wgsl's
/// own code, with no second copy of it to keep the same, and so ui.wgsl
/// itself stays as it is for every other quad.
fn turned_clip_shader() -> String {
    let base: String = include_str!("ui.wgsl").replace("\r\n", "\n");
    let placed: String = base.replacen(VS_MAIN_HEAD, "fn place(vi: u32, q: Quad) -> VsOut {", 1);
    let shaded: String = placed.replacen(FS_MAIN_HEAD, "fn shade(in: VsOut) -> vec4<f32> {", 1);
    shaded + include_str!("ui_turned_clip.wgsl")
}

/// The largest size (device px) a `text_fit=stretch` glyph is rasterized
/// at: near the rect's larger side below this, so only the squashed axis
/// loses detail; a page-sized bubble stretches a glyph of this size
/// rather than asking the atlas for one bigger than a texture.
pub const STRETCH_RASTER_MAX_PX: Px = Px(1024.0);

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Screen {
    size: [f32; 2],
    _pad: [f32; 2],
}

/// Texture slot: 0 = the first sheet of the glyph coverage atlas, 1 = the
/// first sheet of the emoji color atlas, 2.. = images as they were first
/// written, the atlases' later sheets, and the text engine's big glyphs,
/// each as it was first drawn.
type TexId = u32;
const ATLAS: TexId = 0;
/// The first sheet of the text engine's color atlas (emoji): straight
/// RGBA, drawn as image quads with a white tint.
const COLOR_ATLAS: TexId = 1;

/// One sheet of a text engine's glyph atlas, four pages as its quarters
/// (`gogo_text::Atlas::page_place`), as a renderer holds it.
struct AtlasSheetTexture {
    /// The sheet's texture slot.
    slot: TexId,
    texture: wgpu::Texture,
}

/// What a renderer holds of one glyph atlas of a text engine: a texture
/// per sheet it has drawn from, and what each page's quarter of it holds.
#[derive(Default)]
struct HeldAtlas {
    /// By sheet.
    sheets: Vec<AtlasSheetTexture>,
    /// By page. Only grows: a renderer handed an engine of fewer pages
    /// keeps what its quarters hold, so a page sent later is sent whole.
    sent: Vec<AtlasSent>,
}

/// A big glyph this renderer has a texture for: the slot of the texture,
/// and the `gogo_text::BigGlyph::version` whose texels the texture holds
/// (or is about to, after `sync_atlas`).
///
/// Needed because a picture that plays is drawn anew into the same big
/// glyph each frame: without the version, the texture would keep the
/// picture's first frame.
#[derive(Clone, Copy)]
struct SentBigGlyph {
    slot: TexId,
    version: u32,
}

#[derive(Clone, Copy)]
struct Batch {
    first: u32,
    count: u32,
    scissor: Option<[u32; 4]>,
    tex: TexId,
    /// Sampled by texel (`sampling=pixel`) instead of smoothed.
    pixel: bool,
    /// Every quad of it is one `fs_plain` draws (`UiRenderer::quad_is_plain`),
    /// so it takes a `PipelinePair`'s `plain` pipeline.
    plain: bool,
    /// Every quad of it is under a clip inside a turned box
    /// (`TurnedClip`), so it takes a `PipelinePair`'s `turned_clip`
    /// pipeline.
    turned_clip: bool,
    /// A `Surface draw=gpu`'s place, by its index in
    /// `UiRenderer::gpu_places`: no quads, the program's own draw calls
    /// run here instead.
    gpu_surface: Option<u32>,
}

/// What draws a `draw=gpu` Surface's own pictures, at its place: the
/// code's draw, which `render_with` calls at the Surface's turn, and
/// `render_surface_pictures` for a Surface shown by its picture. The
/// code asks the target for its pass when it has something to draw
/// (`SurfaceTarget::pass`).
pub type GpuDraw<'d> = dyn FnMut(&SurfacePlace, &mut SurfaceTarget<'_, '_>) + 'd;

/// Where the code of a `draw=gpu` Surface draws this frame: it hands
/// out the pass to draw in (`pass`).
///
/// Needed because a Surface that is turned, faded or darkened is drawn
/// into a texture of its own, in a pass of its own, and code with
/// nothing to draw must not pay for either: the texture is made and the
/// pass begun when the code first asks for the pass. Code that returns
/// without asking costs nothing, and the frame leaves the Surface out.
pub struct SurfaceTarget<'t, 'p>(Target<'t, 'p>);

// One lives on the stack for the length of one call of the code: a
// box around the pass would allocate in each frame of a fade.
#[allow(clippy::large_enum_variant)]
enum Target<'t, 'p> {
    /// The pass the pages are drawn in, begun already.
    Begun(&'t mut wgpu::RenderPass<'p>),
    /// The Surface's own picture, `at` in `UiRenderer::surface_pictures`;
    /// `pass` is `None` until the code asks for it.
    Picture { ui: &'t mut UiRenderer, device: &'t wgpu::Device, encoder: &'t mut wgpu::CommandEncoder, at: usize, pass: Option<wgpu::RenderPass<'p>> },
}

impl<'p> SurfaceTarget<'_, 'p> {
    /// The pass to draw the Surface in, with the viewport on the
    /// Surface's rectangle and the scissor on the part of it that shows
    /// (`SurfacePlace`).
    ///
    /// Call it only when there is something to draw: the first call for
    /// a Surface shown by its picture makes the picture's texture and
    /// begins a pass that clears it.
    pub fn pass(&mut self) -> &mut wgpu::RenderPass<'p> {
        match &mut self.0 {
            Target::Begun(pass) => pass,
            Target::Picture { ui, device, encoder, at, pass } => pass.get_or_insert_with(|| ui.begin_picture_pass(device, encoder, *at)),
        }
    }
}

/// The two pipelines ONE target format is drawn through: `full` runs
/// `fs_main`, which draws every kind of quad; `plain` runs `fs_plain`,
/// which draws an image, a glyph or a rect without a border, with the
/// same math.
///
/// Needed because a phone GPU of 2014 pays for ALL of `fs_main` on every
/// pixel, the ones that use none of it included. Measured on a OnePlus
/// One (Adreno 330): through `full` alone the screen pass is one 31-49 ms
/// GPU job and every screen tops out near 20 frames a second; through the
/// pair it is 6-10 ms and a frame lands every screen refresh. Images,
/// glyphs and borderless rects were 97 % and more of the pixels of every
/// screen measured.
struct PipelinePair {
    full: wgpu::RenderPipeline,
    plain: wgpu::RenderPipeline,
    /// For quads under a clip inside a turned box (`TurnedClip`): `full`
    /// with the clip's mask. `None` until a frame has such a clip
    /// (`UiRenderer::make_turned_clip_pipelines`), so a program with
    /// none never compiles it.
    turned_clip: Option<wgpu::RenderPipeline>,
}

/// Which pipeline of a `PipelinePair` a batch takes.
#[derive(Clone, Copy, PartialEq)]
enum PipelineOf {
    Full,
    Plain,
    TurnedClip,
}

/// The quad classes `UiRenderer::debug_set_class_log` counts per frame, in
/// this order.
const QUAD_CLASSES: [&str; 8] = ["image", "glyph", "plain rect", "rounded rect no border", "bordered rect", "circle", "gradient", "arc"];

struct Texture {
    bind_group: wgpu::BindGroup,
    /// The same view through the nearest-texel sampler.
    bind_group_pixel: wgpu::BindGroup,
    width: u32,
    height: u32,
    /// The texture itself, so a same-size re-upload writes in place
    /// (`write_image_texture_only`); None for the externals' entries and
    /// the atlas sheets (`AtlasSheetTexture` holds theirs).
    texture: Option<wgpu::Texture>,
    /// True when the texels' colors are multiplied by their alpha
    /// already (a tile, `set_external_tile`): an Image that shows it is
    /// drawn so (`IMAGE_IS_PREMULTIPLIED`).
    is_premultiplied: bool,
    /// True for the slot of a Surface's picture that the Surface's code
    /// did not draw this frame: the quads that show it are left out
    /// (`UiRenderer::render_surface_pictures`).
    is_blank: bool,
    /// What its texels are: another one each time those of a picture on screen
    /// may have become others. `None` = a program draws into it each frame, and
    /// says nothing of what (`UiRenderer::ask_surface_contents`).
    content: Option<ContentId>,
}

/// The texture a `Surface draw=gpu` is drawn into before the frame's
/// pass, where a viewport cannot show the drawing: the Surface is turned
/// (`rotate`, a 3D turn), cut by a wedge, faded or darkened, or the
/// frame is a tile (`render_pages_to_texture`). The frame then shows the
/// texture as a picture, which takes all of those.
///
/// The texture is made when the Surface's code first asks for its pass
/// (`SurfaceTarget::pass`): a Surface whose code draws nothing has a
/// slot and no texture. Kept while the Surface needs it, let go by the
/// first `prepare` whose frame does not.
struct SurfacePicture {
    /// The page the Surface is of, as `SurfacePlace::is_of` compares it.
    page: usize,
    surface: NodeId,
    /// The size in device pixels the texture has for this frame: the
    /// Surface's, rounded up (`SURFACE_PICTURE_STEP_PX`).
    width: u32,
    height: u32,
    /// The texture's views; `None` until the code first asks for the
    /// pass.
    views: Option<PictureViews>,
    /// The picture's slot in `textures`: blank until the texture is
    /// made (`Texture::is_blank`).
    slot: TexId,
    /// Where the code draws in the texture this frame; `None` for a
    /// frame that does not show the Surface this way.
    place: Option<SurfacePlace>,
    /// What the code draws this frame (`UiRenderer::ask_surface_contents`).
    content: Option<ContentId>,
    /// What the texture holds since the code was last called for it, where the
    /// code said so: with the same in this frame, it is not called again.
    drawn: Option<(ContentId, SurfacePlace)>,
}

/// The texture of a Surface's picture, as a pass draws into it.
struct PictureViews {
    color: wgpu::TextureView,
    /// A depth buffer of the screen pass's depth format, when that pass
    /// has one: the code's pipelines name it.
    depth: Option<wgpu::TextureView>,
    /// The size the texture was made at.
    width: u32,
    height: u32,
}

/// A box of this share of the screen or more is worth a draw call of its
/// own to leave out what is hidden of it (`UiRenderer::leave_out_hidden`).
const BIG_QUAD_SHARE: f32 = 1.0 / 64.0;

/// The most big boxes of a frame that are looked at; the ones after them are
/// painted in full, and hide nothing.
///
/// Needed because each is held against all that are drawn over it: a page
/// of a thousand large see-through boxes must not cost a million looks.
const MOST_BIG_QUADS: usize = 64;

/// A Surface's picture is this many device pixels a side or a multiple
/// of it.
///
/// Needed because a Surface that grows while it turns has another size
/// each frame: a texture of the exact size would be made anew each
/// frame.
const SURFACE_PICTURE_STEP_PX: u32 = 64;

/// One externally-owned image the UI shows (`UiRenderer::external_image`).
struct External {
    /// The Image's `source=` id.
    key: ImageKey,
    /// The texture identity last registered; `None` until the first set.
    texture: Option<wgpu::Texture>,
}

/// The handle `UiRenderer::external_image` opens for one image key; the
/// per-frame `set_external_image` takes it, so showing a live texture
/// hashes no string.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExternalImage(u32);

/// Where a `Surface draw=gpu` is drawn this frame: what the program's
/// code needs for its own draw calls there (`UiRenderer::render_with`).
///
/// The viewport is on the Surface's rectangle and the scissor on the
/// part of it that shows, so the code draws as if the Surface were its
/// whole screen: clip space -1 to 1 is the Surface's rectangle.
///
/// A Surface that is turned, faded or darkened is drawn into a texture
/// of its own first (`UiRenderer::render_surface_pictures`): the place
/// is then the texture's top left, and the code draws as it does on the
/// screen. The renderer turns, fades and darkens the picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SurfacePlace {
    /// The page the Surface is of, as `is_of` compares it.
    page: usize,
    /// The Surface's node in its page.
    pub surface: NodeId,
    /// The Surface's rectangle in device pixels: left, top, width,
    /// height. It may reach past the target's edge (a page that slides
    /// in).
    pub rect_px: RectPx,
    /// The part of the rectangle that shows, in device pixels: left,
    /// top, width, height. What clips the Surface cuts it, and so does
    /// the target's edge.
    pub visible_px: [u32; 4],
    /// Device pixels per epx.
    pub px_per_epx: PxPerEpx,
    /// The format of the pass's color target: what the code's pipelines
    /// are made for.
    pub target_format: wgpu::TextureFormat,
    /// The format of the pass's depth buffer, when the pass has one
    /// (`UiRenderer::new`).
    ///
    /// WARNING: with `Some`, EVERY pipeline the code draws with here
    /// names this format in its `depth_stencil`, also the pipeline of a
    /// Surface that does not say `depth=true`: the GPU refuses a pipeline
    /// with no depth format in a pass that has a depth buffer. Such a
    /// Surface leaves depth alone: no depth write, compare `Always`.
    pub depth_format: Option<wgpu::TextureFormat>,
    /// True for a Surface that says `depth=true`: the code's draw calls
    /// test and write depth. The depth inside the Surface's rectangle is
    /// 1.0 (the far end) when the code is called, whatever was drawn
    /// before.
    pub has_depth: bool,
}

impl SurfacePlace {
    /// True when the Surface is a node of `page`.
    ///
    /// Needed because a node's id says nothing of its page: a host with
    /// several pages asks each one.
    pub fn is_of(&self, page: &Page) -> bool {
        self.page == page as *const Page as usize
    }
}

/// A `Surface draw=gpu` whose code draws in the frame's own pass.
struct GpuPlace {
    place: SurfacePlace,
    /// What the code draws (`UiRenderer::ask_surface_contents`).
    content: Option<ContentId>,
}

pub struct UiRenderer {
    /// The screen's pipelines.
    pipelines: PipelinePair,
    /// The quad count per class (`QUAD_CLASSES`) last reported, so the
    /// class log (`debug_set_class_log`) reports a screen once, not every
    /// frame.
    classes_logged: [u32; 8],
    /// The class log is on (`debug_set_class_log`).
    class_log: bool,
    /// The class log's line for a screen whose counts changed, until the
    /// host takes it (`debug_take_quad_classes`).
    classes_line: Option<String>,
    /// Only externally-owned images and host layers are drawn
    /// (`debug_set_no_ui`).
    no_ui: bool,
    /// The host's timings (`set_prepare_timings`); `None` = nobody is
    /// timing, and no clock is read.
    timings: Option<Box<dyn PrepareTimings>>,
    /// What every pipeline of this renderer shares — the screen's
    /// (`pipelines`) and the offscreen tile's, made on the first
    /// `render_to_texture` (a pipeline is bound to ONE target format).
    module: wgpu::ShaderModule,
    pipeline_layout: wgpu::PipelineLayout,
    tile_pipelines: Option<PipelinePair>,
    /// The shader of the `turned_clip` pipelines (`turned_clip_shader`);
    /// `None` until the first frame with a clip inside a turned box.
    turned_clip_module: Option<wgpu::ShaderModule>,
    /// This frame has a clip inside a turned box (`TurnedClip`), from
    /// the clip's push on. Until then no quad of the frame is asked for
    /// a turned clip's mask, and a frame with none never is.
    has_turned_clip: bool,
    /// `prepare_pass`'s scratch stack beside `clips`: for each clip
    /// pushed, the turned clip it is, or `None` for a scissor alone.
    turned_clips: Vec<Option<TurnedClip>>,
    screen_buffer: wgpu::Buffer,
    screen_bind: wgpu::BindGroup,
    /// The size the screen uniform holds on the GPU: written only when
    /// the size changes. Needed because on wgpu's GL backend every buffer
    /// write is an EGL context switch, and most frames keep the size.
    screen_written: Option<WholeSizePx>,
    tex_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    /// Nearest-texel sampling for `sampling=pixel` Images.
    sampler_pixel: wgpu::Sampler,
    quad_buffer: wgpu::Buffer,
    quad_capacity: usize,
    quads: Vec<Quad>,
    batches: Vec<Batch>,
    /// The frame's big boxes, in paint order (`leave_out_hidden`).
    big_quads: Vec<BigQuad>,
    /// A box of this many device pixels or more is big;
    /// `f32::INFINITY` = none is (`debug_set_leaves_out_hidden`).
    big_quad_px: f32,
    /// Off only in a test that compares a frame with the one that paints
    /// every box in full (`debug_set_leaves_out_hidden`).
    leaves_out_hidden: bool,
    // `leave_out_hidden`'s scratch, kept between frames so that a frame
    // allocates nothing once warm: the boxes it cuts, by their place in
    // `quads`, and the batches before the cuts.
    cut_quads: Vec<(u32, Pieces)>,
    whole_batches: Vec<Batch>,
    /// The one quad `fill_parts` draws, and what it was written for: its
    /// color and the screen's size. `None` before the first call.
    parts_fill: Option<(wgpu::Buffer, Option<(wgpu::Color, [f32; 2])>)>,
    /// `render_parts`' scratch: the pixels each of `batches` may touch.
    batch_touches: Vec<AreaPx>,
    /// The quads the GPU buffer holds: `prepare_pages` writes the buffer
    /// only when this frame's quads differ, so an idle frame writes
    /// nothing. Needed because on wgpu's GL backend a buffer write is an
    /// EGL context switch. Emptied when the buffer is remade.
    quads_written: Vec<Quad>,
    /// How many times the quad buffer was written (read by tests).
    quad_writes: u32,
    // The prepare pass's scratch, kept between frames so that a frame
    // allocates nothing once warm: the clip, rotation, wedge and swing
    // stacks, and one label's shaped glyphs.
    clips: Vec<[u32; 4]>,
    rots: Vec<[f32; 4]>,
    wedges: Vec<[f32; 4]>,
    turns: Vec<([f32; 4], [f32; 4], bool)>,
    glyphs: Vec<gogo_text::GlyphQuad>,
    /// One rich label's underlines and backgrounds.
    run_rects: Vec<RunRect>,
    /// A `clip_text=path` text shortened to its box (`cut_path`).
    cut_text: String,
    /// The commands of the `Surface draw=commands` being walked, moved to
    /// where the Surface is and faded with it. Kept so a frame with such
    /// a Surface allocates nothing once warm.
    surface_draws: Vec<Draw>,
    screen: WholeSizePx,
    /// Slots 0 and 1 are the first sheet of the letters' and of the emoji
    /// atlas (a 1x1 blank until the engine's first glyph of each).
    textures: Vec<Texture>,
    /// Slots `release_image` emptied (they hold a 1x1 blank), taken again
    /// by the next picture so a page that comes and goes does not grow
    /// the table.
    free_slots: Vec<TexId>,
    /// What this renderer holds of the engine's letters' atlas.
    letters: HeldAtlas,
    /// `letters`, of the emoji atlas.
    emoji: HeldAtlas,
    /// What `debug_atlas_texels_written` returns.
    atlas_texels_written: u64,
    /// The texture slot of each big glyph of the text engine that this
    /// renderer has drawn (`gogo_text::BigGlyph`): a texture of its own,
    /// held until the engine drops the glyph (`free_dropped_big_glyphs`).
    big_glyphs: HashMap<BigGlyphId, SentBigGlyph>,
    /// Big glyphs whose texture the frame's walk made: `sync_atlas`
    /// writes their texels. Kept between frames so a frame with a new
    /// big glyph allocates nothing for the list once warm.
    big_glyphs_to_send: Vec<BigGlyphId>,
    /// Texture slot by `ImageKey` (the `source=` id); `None` = no pixels
    /// yet. Grows as the host interns pictures past the build's table.
    images: Vec<Option<TexId>>,
    /// Externally-owned textures (`external_image` / `set_external_image`):
    /// the image key and the texture identity last registered, so a
    /// same-texture frame makes no bind group. Indexed by `ExternalImage`.
    externals: Vec<External>,
    /// The `Surface draw=gpu` places of the frame last prepared, in
    /// paint order. Kept so a frame with such a Surface allocates nothing
    /// once warm.
    gpu_places: Vec<GpuPlace>,
    /// The textures of the Surfaces a viewport cannot show
    /// (`SurfacePicture`).
    surface_pictures: Vec<SurfacePicture>,
    /// True while a tile is prepared whose Surfaces the caller draws
    /// (`render_pages_to_texture`): each `draw=gpu` Surface goes by its
    /// picture, as the code's pipelines are made for the screen's
    /// format and not the tile's.
    are_surfaces_by_picture: bool,
    /// True once `render_surface_pictures` ran for the prepared frame.
    are_surface_pictures_drawn: bool,
    /// The widest and tallest viewport the device takes, in device
    /// pixels. A Surface larger than this is not drawn: the device would
    /// refuse the viewport.
    max_viewport_px: f32,
    /// The format of the screen's pass (a `draw=gpu` Surface's pipelines
    /// are made for it).
    target_format: wgpu::TextureFormat,
    /// The format of the screen pass's depth buffer; `None` = the pass
    /// has none (a program with no `Surface depth=true`).
    depth_format: Option<wgpu::TextureFormat>,
    /// Writes depth 1.0 over the scissor and no color; `Some` with a
    /// depth format.
    ///
    /// Needed because two `depth=true` Surfaces in one frame must not
    /// see each other's depth, and a pass clears its depth buffer only
    /// once, when it starts.
    depth_clear: Option<wgpu::RenderPipeline>,
    /// The gradient tables: a row per gradient on screen, cached by
    /// content across frames.
    gradients: GradientTable,
    /// Commands with no texture to draw them (a missing image).
    pub skipped: u32,
    /// Off only in a test that compares a culled frame with the whole one
    /// (`debug_set_culling`).
    cull: bool,
    /// Quads and images of this frame left out because they lie outside
    /// their clip (`quad_is_outside`).
    culled: u32,
    pub draw_calls: u32,
}

const KIND_RECT: f32 = 0.0;
const KIND_CIRCLE: f32 = 1.0;
const KIND_LINEAR: f32 = 2.0;
const KIND_RADIAL: f32 = 3.0;
const KIND_GLYPH: f32 = 4.0;
const KIND_CONIC: f32 = 6.0;
const KIND_ARC: f32 = 7.0;
/// A rect whose four corner radii differ (`corner_radius_top_left=` …);
/// the radii are sent in the uv slot (unused for untextured quads).
const KIND_RECT4: f32 = 8.0;
const KIND_IMAGE: f32 = 5.0;
/// In an image quad's fourth parameter: the texture's colors are
/// multiplied by their alpha already (ui.wgsl, kind 5).
const IMAGE_IS_PREMULTIPLIED: f32 = 1.0;
/// A mark across its quad (`mark_quad`): two strokes through three points.
const KIND_MARK: f32 = 9.0;
const NO_UV: [f32; 4] = [0.0; 4];

/// One triangle over all of the viewport, at depth 1.0, the far end. The
/// pipeline it is drawn with writes no color (`make_depth_clear`).
const DEPTH_CLEAR_SHADER: &str = "
@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corners = array<vec2<f32>, 3>(vec2<f32>(-1.0, -1.0), vec2<f32>(3.0, -1.0), vec2<f32>(-1.0, 3.0));
    return vec4<f32>(corners[index], 1.0, 1.0);
}

@fragment
fn fs_main() -> @location(0) vec4<f32> {
    return vec4<f32>(0.0, 0.0, 0.0, 0.0);
}
";

impl UiRenderer {
    /// A renderer whose screen pass draws into `target_format`.
    ///
    /// `depth_format`: the format of the pass's depth buffer, for a
    /// program with a `Surface draw=gpu, depth=true` (the build's
    /// `HAS_DEPTH_SURFACE`); `None` for a pass with no depth buffer.
    /// Needed here because the GPU takes a pipeline only in a pass with
    /// the depth format the pipeline names, so this renderer's pipelines
    /// are made for it. They never test or write depth.
    ///
    /// WARNING: `target_format` must not be an `*Srgb` format. The shader
    /// writes sRGB-ENCODED values, so such a target would encode them a
    /// second time and every color would come out too bright.
    pub fn new(device: &wgpu::Device, target_format: wgpu::TextureFormat, depth_format: Option<wgpu::TextureFormat>) -> UiRenderer {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ui"), source: wgpu::ShaderSource::Wgsl(include_str!("ui.wgsl").into()) });
        let screen_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui screen"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None },
                count: None,
            }],
        });
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui texture"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering), count: None },
            ],
        });
        let screen_buffer = device.create_buffer(&wgpu::BufferDescriptor { label: Some("ui screen"), size: std::mem::size_of::<Screen>() as u64, usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false });
        let screen_bind = device.create_bind_group(&wgpu::BindGroupDescriptor { label: Some("ui screen"), layout: &screen_layout, entries: &[wgpu::BindGroupEntry { binding: 0, resource: screen_buffer.as_entire_binding() }] });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("ui"), mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
        let sampler_pixel = device.create_sampler(&wgpu::SamplerDescriptor { label: Some("ui pixel"), mag_filter: wgpu::FilterMode::Nearest, min_filter: wgpu::FilterMode::Nearest, ..Default::default() });
        let gradients = GradientTable::new(device, GRAD_ROWS_INITIAL);
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { label: Some("ui"), bind_group_layouts: &[Some(&screen_layout), Some(&tex_layout), Some(&gradients.layout)], immediate_size: 0 });
        let pipelines = Self::make_pipelines(device, &module, &pipeline_layout, target_format, depth_format);
        let depth_clear: Option<wgpu::RenderPipeline> = depth_format.map(|depth_format| Self::make_depth_clear(device, target_format, depth_format));
        let quad_capacity = 1024;
        let quad_buffer = Self::make_quad_buffer(device, quad_capacity);
        let mut r = UiRenderer {
            pipelines,
            classes_logged: [0; 8],
            class_log: false,
            classes_line: None,
            no_ui: false,
            timings: None,
            module,
            pipeline_layout,
            tile_pipelines: None,
            turned_clip_module: None,
            has_turned_clip: false,
            turned_clips: Vec::new(),
            screen_buffer,
            screen_bind,
            screen_written: None,
            tex_layout,
            sampler,
            sampler_pixel,
            quad_buffer,
            quad_capacity,
            quads: Vec::new(),
            batches: Vec::new(),
            big_quads: Vec::new(),
            big_quad_px: f32::INFINITY,
            leaves_out_hidden: true,
            cut_quads: Vec::new(),
            whole_batches: Vec::new(),
            parts_fill: None,
            batch_touches: Vec::new(),
            quads_written: Vec::new(),
            quad_writes: 0,
            clips: Vec::new(),
            rots: Vec::new(),
            wedges: Vec::new(),
            turns: Vec::new(),
            glyphs: Vec::new(),
            run_rects: Vec::new(),
            cut_text: String::new(),
            surface_draws: Vec::new(),
            screen: WholeSizePx::new(1, 1),
            textures: Vec::new(),
            free_slots: Vec::new(),
            letters: HeldAtlas::default(),
            emoji: HeldAtlas::default(),
            atlas_texels_written: 0,
            big_glyphs: HashMap::new(),
            big_glyphs_to_send: Vec::new(),
            images: Vec::new(),
            externals: Vec::new(),
            gpu_places: Vec::new(),
            surface_pictures: Vec::new(),
            are_surfaces_by_picture: false,
            are_surface_pictures_drawn: false,
            max_viewport_px: device.limits().max_texture_dimension_2d as f32,
            target_format,
            depth_format,
            depth_clear,
            gradients,
            skipped: 0,
            cull: true,
            culled: 0,
            draw_calls: 0,
        };
        // Slot 0: a 1×1 blank until the text engine's first letter makes
        // the letters' first sheet (`page_slot`).
        let (tex, mut entry) = r.make_texture(device, 1, 1, wgpu::TextureFormat::R8Unorm);
        entry.texture = Some(tex);
        r.textures.push(entry);
        // Slot 1: the emoji atlas's first sheet, the same way.
        let (tex, mut entry) = r.make_texture(device, 1, 1, wgpu::TextureFormat::Rgba8Unorm);
        entry.texture = Some(tex);
        r.textures.push(entry);
        r
    }

    /// The pipeline pair for one target format — the screen's swapchain
    /// format, or a tile's — and the depth format of its pass (`None`:
    /// the pass has no depth buffer).
    fn make_pipelines(device: &wgpu::Device, module: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, format: wgpu::TextureFormat, depth_format: Option<wgpu::TextureFormat>) -> PipelinePair {
        PipelinePair { full: Self::make_pipeline(device, module, layout, format, depth_format, "vs_main", "fs_main"), plain: Self::make_pipeline(device, module, layout, format, depth_format, "vs_main", "fs_plain"), turned_clip: None }
    }

    /// Makes the `turned_clip` pipeline of the screen's pair, and of the
    /// tile's pair if there is one, where it is not made yet.
    ///
    /// Needed at the first frame that has a clip inside a turned box,
    /// and not before: the shader's compile is that frame's, and a
    /// program with no such clip never pays it.
    fn make_turned_clip_pipelines(&mut self, device: &wgpu::Device) {
        if self.pipelines.turned_clip.is_some() && self.tile_pipelines.as_ref().is_none_or(|tile: &PipelinePair| tile.turned_clip.is_some()) {
            return;
        }
        let module: &wgpu::ShaderModule = self.turned_clip_module.get_or_insert_with(|| device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ui turned clip"), source: wgpu::ShaderSource::Wgsl(turned_clip_shader().into()) }));
        if self.pipelines.turned_clip.is_none() {
            self.pipelines.turned_clip = Some(Self::make_pipeline(device, module, &self.pipeline_layout, self.target_format, self.depth_format, "vs_turned_clip", "fs_turned_clip"));
        }
        if let Some(tile) = self.tile_pipelines.as_mut()
            && tile.turned_clip.is_none()
        {
            tile.turned_clip = Some(Self::make_pipeline(device, module, &self.pipeline_layout, Self::TILE_FORMAT, None, "vs_turned_clip", "fs_turned_clip"));
        }
    }

    /// A pipeline that writes depth 1.0, the far end, over all of the
    /// viewport and no color, for a pass with `target_format` and
    /// `depth_format`. The scissor says where.
    fn make_depth_clear(device: &wgpu::Device, target_format: wgpu::TextureFormat, depth_format: wgpu::TextureFormat) -> wgpu::RenderPipeline {
        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor { label: Some("ui depth clear"), source: wgpu::ShaderSource::Wgsl(DEPTH_CLEAR_SHADER.into()) });
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui depth clear"),
            layout: None,
            vertex: wgpu::VertexState { module: &module, entry_point: Some("vs_main"), compilation_options: Default::default(), buffers: &[] },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: Some(wgpu::DepthStencilState { format: depth_format, depth_write_enabled: Some(true), depth_compare: Some(wgpu::CompareFunction::Always), stencil: wgpu::StencilState::default(), bias: wgpu::DepthBiasState::default() }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState { module: &module, entry_point: Some("fs_main"), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: target_format, blend: None, write_mask: wgpu::ColorWrites::empty() })] }),
            multiview_mask: None,
            cache: None,
        })
    }

    /// One UI pipeline for one target format, with `vertex_entry` and
    /// `fragment_entry` of `module` as its two stages. With a `depth_format` it names
    /// that format and leaves depth alone: gogo draws in paint order.
    fn make_pipeline(device: &wgpu::Device, module: &wgpu::ShaderModule, layout: &wgpu::PipelineLayout, format: wgpu::TextureFormat, depth_format: Option<wgpu::TextureFormat>, vertex_entry: &str, fragment_entry: &str) -> wgpu::RenderPipeline {
        device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ui"),
            layout: Some(layout),
            vertex: wgpu::VertexState {
                module,
                entry_point: Some(vertex_entry),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Quad>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4, 7 => Float32x4, 8 => Float32x4],
                })],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: depth_format.map(|format| wgpu::DepthStencilState { format, depth_write_enabled: Some(false), depth_compare: Some(wgpu::CompareFunction::Always), stencil: wgpu::StencilState::default(), bias: wgpu::DepthBiasState::default() }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module,
                entry_point: Some(fragment_entry),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState { format, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })],
            }),
            multiview_mask: None,
            cache: None,
        })
    }

    fn make_quad_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor { label: Some("ui quads"), size: (capacity * std::mem::size_of::<Quad>()) as u64, usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST, mapped_at_creation: false })
    }

    fn make_texture(&self, device: &wgpu::Device, width: u32, height: u32, format: wgpu::TextureFormat) -> (wgpu::Texture, Texture) {
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ui texture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let entry = self.make_entry(device, &tex, width, height);
        (tex, entry)
    }

    /// A slot over any 2D texture the UI may sample: one bind group per
    /// sampler (smooth, and the pixel one a `sampling=pixel` Image draws
    /// with).
    fn make_entry(&self, device: &wgpu::Device, tex: &wgpu::Texture, width: u32, height: u32) -> Texture {
        let view = tex.create_view(&Default::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui texture"),
            layout: &self.tex_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler) }],
        });
        let bind_group_pixel = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui texture pixel"),
            layout: &self.tex_layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&self.sampler_pixel) }],
        });
        Texture { bind_group, bind_group_pixel, width, height, texture: None, is_premultiplied: false, is_blank: false, content: Some(ContentId::next()) }
    }

    /// Opens the image `key` (the `source=` id) for a texture the HOST
    /// owns and hands back its handle.
    ///
    /// Needed for live GPU content inside a gogo Image (a preview the
    /// host renders itself): the host keeps the texture and redraws it
    /// when it changes, and the UI samples it like any uploaded image,
    /// with no copy through the CPU.
    ///
    /// Open once, then `set_external_image` per frame: the handle
    /// remembers the texture identity, so a frame that shows the same
    /// texture makes no bind group. Opening a key twice returns the same
    /// handle.
    pub fn external_image(&mut self, key: ImageKey) -> ExternalImage {
        if let Some(i) = self.externals.iter().position(|e| e.key == key) {
            return ExternalImage(i as u32);
        }
        self.externals.push(External { key, texture: None });
        ExternalImage((self.externals.len() - 1) as u32)
    }

    /// The format of the screen's pass: the pipelines a `draw=gpu`
    /// Surface is drawn with are made for it.
    pub fn target_format(&self) -> wgpu::TextureFormat {
        self.target_format
    }

    /// The format of the screen pass's depth buffer, as `new` was told;
    /// `None` = the pass has none. With `Some`, every pipeline a
    /// `draw=gpu` Surface is drawn with names it
    /// (`SurfacePlace::depth_format`).
    pub fn depth_format(&self) -> Option<wgpu::TextureFormat> {
        self.depth_format
    }

    /// The texture slot `key` shows, if it has pixels.
    fn slot(&self, key: ImageKey) -> Option<TexId> {
        self.images.get(key.index()).copied().flatten()
    }

    /// Points `key` at texture slot `tex` (growing the table past the
    /// build's images for a host-interned key).
    fn set_slot(&mut self, key: ImageKey, tex: TexId) {
        if self.images.len() <= key.index() {
            self.images.resize(key.index() + 1, None);
        }
        self.images[key] = Some(tex);
    }

    /// Shows `texture` as the opened image. Another texture replaces the
    /// slot (a host that draws into two textures in turn hands the other
    /// one each time); the SAME texture again does nothing, so no bind
    /// group is made per frame.
    ///
    /// `pixels`: whether the host drew into the texture since it was last handed
    /// over. A texture drawn into again is handed over again: until then the
    /// renderer counts it as unchanged, and the screen keeps the old pixels.
    /// Another texture counts as changed, whatever `pixels` says.
    ///
    /// Takes the typed texture: what its texels hold is said once, where
    /// the host wraps it (`Tex_Image_Straight_Srgb_4xU8_RGBA`).
    ///
    /// Returns true when it registered the texture, false when that
    /// texture was already the one shown.
    pub fn set_external_image(&mut self, device: &wgpu::Device, image: ExternalImage, texture: Tex_Image_Straight_Srgb_4xU8_RGBA<'_>, pixels: Pixels) -> bool {
        self.set_external(device, image, texture.RGBA, pixels, false)
    }

    /// `set_external_image` for a tile this renderer drew
    /// (`render_to_texture`): its colors are multiplied by their alpha,
    /// and an Image that shows it is drawn so.
    ///
    /// Needed because a tile read as not multiplied is multiplied a
    /// second time: every half clear pixel of it comes out darker, such
    /// as the edges of the letters of a page with no background.
    pub fn set_external_tile(&mut self, device: &wgpu::Device, image: ExternalImage, tile: &Tex_Tile_Premul_Srgb_4xU8_RGBA, pixels: Pixels) -> bool {
        self.set_external(device, image, &tile.RGBA, pixels, true)
    }

    fn set_external(&mut self, device: &wgpu::Device, image: ExternalImage, raw: &wgpu::Texture, pixels: Pixels, is_premultiplied: bool) -> bool {
        let external: &External = &self.externals[image.0 as usize];
        let key: ImageKey = external.key;
        if external.texture.as_ref() == Some(raw) {
            if let (Pixels::Changed, Some(slot)) = (pixels, self.slot(key)) {
                self.textures[slot as usize].content = Some(ContentId::next());
            }
            return false;
        }
        let (width, height) = (raw.width(), raw.height());
        let entry: Texture = Texture { is_premultiplied, ..self.make_entry(device, raw, width, height) };
        match self.slot(key) {
            Some(slot) if slot != ATLAS => self.textures[slot as usize] = entry,
            _ => {
                let slot: TexId = self.take_slot(entry);
                self.set_slot(key, slot);
            }
        }
        self.externals[image.0 as usize].texture = Some(raw.clone());
        true
    }

    /// Drops the texture an opened image shows: the slot points at a
    /// blank 1x1 until the next `set_external_image`.
    ///
    /// Needed because the bind group here holds the texture alive: a
    /// full-size photo the host let go of (hundreds of MB) would otherwise
    /// stay on the GPU until the next open replaced it.
    pub fn release_external_image(&mut self, device: &wgpu::Device, image: ExternalImage) {
        let external: &External = &self.externals[image.0 as usize];
        if external.texture.is_none() {
            return;
        }
        let key: ImageKey = external.key;
        let (_, entry) = self.make_texture(device, 1, 1, wgpu::TextureFormat::Rgba8Unorm);
        if let Some(slot) = self.slot(key)
            && slot != ATLAS
        {
            self.textures[slot as usize] = entry;
        }
        self.externals[image.0 as usize].texture = None;
    }

    /// For tests: how many opened images hold a texture right now.
    ///
    /// Needed so that a test of a page's close can check that its
    /// pictures left the GPU.
    pub fn debug_held_external_count(&self) -> usize {
        self.externals.iter().filter(|e| e.texture.is_some()).count()
    }

    /// For tests: how many texture slots this renderer has made so far,
    /// the glyph atlases' pages and the slots `release_image` emptied
    /// included.
    ///
    /// Needed so that a test can check that a picture uploaded again, at
    /// the same size or a new one, makes no new slot.
    pub fn debug_texture_slot_count(&self) -> usize {
        self.textures.len()
    }

    fn write(queue: &wgpu::Queue, tex: &wgpu::Texture, data: &[u8], width: u32, height: u32, bytes_per_pixel: u32) {
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d::ZERO, aspect: wgpu::TextureAspect::All },
            data,
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(width * bytes_per_pixel), rows_per_image: Some(height) },
            wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        );
    }

    /// Writes the rectangle `part` of `data`, the pixels of a page `width`
    /// wide, into `tex` with the page's top left texel at `origin`.
    ///
    /// Needed for the glyph atlases: a new letter changes a small
    /// rectangle of a page, and a sheet of four pages is megabytes.
    fn write_part(queue: &wgpu::Queue, tex: &wgpu::Texture, data: &[u8], width: u32, part: &AtlasPart, bytes_per_pixel: u32, origin: (u32, u32)) {
        let row_bytes: u32 = width * bytes_per_pixel;
        let column_count: u32 = part.columns.end - part.columns.start;
        let row_count: u32 = part.rows.end - part.rows.start;
        // The bytes handed over keep the atlas's row length: they start
        // at the part's first texel and end with its last row.
        let first: usize = (part.rows.start * row_bytes + part.columns.start * bytes_per_pixel) as usize;
        let length: usize = ((row_count - 1) * row_bytes + column_count * bytes_per_pixel) as usize;
        queue.write_texture(
            wgpu::TexelCopyTextureInfo { texture: tex, mip_level: 0, origin: wgpu::Origin3d { x: origin.0 + part.columns.start, y: origin.1 + part.rows.start, z: 0 }, aspect: wgpu::TextureAspect::All },
            &data[first..first + length],
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row_bytes), rows_per_image: Some(row_count) },
            wgpu::Extent3d { width: column_count, height: row_count, depth_or_array_layers: 1 },
        );
    }

    /// A fresh RGBA8 texture holding `rgba`, as the slot entry of an
    /// uploaded picture. `write_image_texture_only` puts it in a slot.
    fn make_image(&self, device: &wgpu::Device, queue: &wgpu::Queue, rgba: &[u8], width: u32, height: u32) -> Texture {
        // sRGB bytes in, sRGB bytes out. Needed because the shader writes
        // sRGB-encoded values to a target whose format is not `*Srgb`
        // (`UiRenderer::new`): an sRGB texture here would be decoded on
        // sample and never encoded again, and every image would come out
        // too dark.
        let (tex, mut entry) = self.make_texture(device, width, height, wgpu::TextureFormat::Rgba8Unorm);
        Self::write(queue, &tex, rgba, width, height, 4);
        entry.texture = Some(tex);
        entry
    }

    /// The picture of `surface` of `page` for this frame, `size` device
    /// pixels: its place in `surface_pictures`. Makes no texture: a new
    /// picture gets a blank slot, and its texture when the code asks
    /// for the pass (`begin_picture_pass`).
    ///
    /// A Surface drawn twice in a frame has one picture, of the first
    /// size asked.
    fn surface_picture(&mut self, device: &wgpu::Device, page: &Page, surface: NodeId, size: [u32; 2], has_depth: bool, px_per_epx: PxPerEpx) -> usize {
        let page_id: usize = page as *const Page as usize;
        let step = |side: u32| -> u32 { side.div_ceil(SURFACE_PICTURE_STEP_PX) * SURFACE_PICTURE_STEP_PX };
        let (width, height): (u32, u32) = (step(size[0]).min(self.max_viewport_px as u32), step(size[1]).min(self.max_viewport_px as u32));
        let place: SurfacePlace = SurfacePlace { page: page_id, surface, rect_px: RectPx::new(0.0, 0.0, size[0] as f32, size[1] as f32), visible_px: [0, 0, size[0], size[1]], px_per_epx, target_format: self.target_format, depth_format: self.depth_format, has_depth };
        match self.surface_pictures.iter().position(|picture| picture.page == page_id && picture.surface == surface) {
            Some(kept) => {
                let picture: &mut SurfacePicture = &mut self.surface_pictures[kept];
                if picture.place.is_none() {
                    (picture.width, picture.height, picture.place) = (width, height, Some(place));
                }
                kept
            }
            None => {
                let (_, blank) = self.make_texture(device, 1, 1, wgpu::TextureFormat::Rgba8Unorm);
                let slot: TexId = self.take_slot(Texture { is_blank: true, content: None, ..blank });
                self.surface_pictures.push(SurfacePicture { page: page_id, surface, width, height, views: None, slot, place: Some(place), content: None, drawn: None });
                self.surface_pictures.len() - 1
            }
        }
    }

    /// Begins the pass that draws the picture `at` in `surface_pictures`,
    /// cleared, with the viewport and the scissor on the Surface's
    /// place. Makes the picture's texture first when it has none, or
    /// one of another size than this frame asks: a color texture, and a
    /// depth texture of the screen pass's depth format when that pass
    /// has one.
    ///
    /// The pass does not borrow `encoder`: the caller drops it before
    /// it uses `encoder` again.
    fn begin_picture_pass(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, at: usize) -> wgpu::RenderPass<'static> {
        let (width, height): (u32, u32) = (self.surface_pictures[at].width, self.surface_pictures[at].height);
        let is_made: bool = self.surface_pictures[at].views.as_ref().is_some_and(|views| (views.width, views.height) == (width, height));
        if !is_made {
            let make = |label: &str, format: wgpu::TextureFormat, usage: wgpu::TextureUsages| -> wgpu::Texture {
                device.create_texture(&wgpu::TextureDescriptor { label: Some(label), size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[], texture_binding_view_dimension: None })
            };
            let color: wgpu::Texture = make("a Surface's picture", self.target_format, wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING);
            let depth: Option<wgpu::TextureView> = self.depth_format.map(|format| make("a Surface's picture, depth", format, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default()));
            let entry: Texture = Texture { is_premultiplied: true, content: None, ..self.make_entry(device, &color, width, height) };
            let picture: &mut SurfacePicture = &mut self.surface_pictures[at];
            picture.views = Some(PictureViews { color: color.create_view(&Default::default()), depth, width, height });
            self.textures[picture.slot as usize] = entry;
        }
        let picture: &SurfacePicture = &self.surface_pictures[at];
        let views: &PictureViews = picture.views.as_ref().expect("made above");
        let mut pass: wgpu::RenderPass<'static> = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("a Surface's picture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &views.color, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: views.depth.as_ref().map(|view| wgpu::RenderPassDepthStencilAttachment { view, depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(1.0), store: wgpu::StoreOp::Discard }), stencil_ops: None }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime();
        if let Some(place) = picture.place.as_ref() {
            let [x, y, width, height] = place.visible_px;
            pass.set_viewport(0.0, 0.0, width as f32, height as f32, 0.0, 1.0);
            pass.set_scissor_rect(x, y, width, height);
        }
        pass
    }

    /// Lets go of the picture of each Surface the prepared frame does
    /// not show by one.
    fn release_unused_surface_pictures(&mut self, device: &wgpu::Device) {
        let mut at: usize = 0;
        while at < self.surface_pictures.len() {
            if self.surface_pictures[at].place.is_some() {
                at += 1;
                continue;
            }
            let slot: TexId = self.surface_pictures.swap_remove(at).slot;
            self.free_slot(device, slot);
        }
    }

    /// Has the code draw each `Surface draw=gpu` of the prepared frame
    /// that a viewport cannot show (turned, cut by a wedge, faded,
    /// darkened) into the Surface's own texture: `draw_gpu` is called
    /// once for each. When the code asks its target for the pass
    /// (`SurfaceTarget::pass`), the texture is made if the Surface has
    /// none, and one pass begins in `encoder`, cleared, with a depth
    /// buffer of the screen pass's depth format when that pass has one.
    /// `render_with` then shows each texture as a picture at the
    /// Surface's place.
    ///
    /// A Surface whose code does not ask for the pass gets no texture
    /// and no pass, and `render_with` draws nothing at its place.
    ///
    /// Call it after `prepare_pages`, before the pass `render_with`
    /// draws in. A frame with no such Surface does nothing here.
    ///
    /// A Surface whose code said that it draws the same as in the frame before
    /// (`ask_surface_contents`) keeps its texture: `draw_gpu` is not called for
    /// it.
    ///
    /// WARNING: what the code writes as alpha is how see-through the
    /// picture is, and its colors are read as multiplied by that alpha.
    /// Code that draws solid shapes with no blending writes alpha 1.
    pub fn render_surface_pictures(&mut self, device: &wgpu::Device, encoder: &mut wgpu::CommandEncoder, draw_gpu: &mut GpuDraw<'_>) {
        self.are_surface_pictures_drawn = true;
        for at in 0..self.surface_pictures.len() {
            let SurfacePicture { place: Some(place), content, drawn, .. } = self.surface_pictures[at] else { continue };
            let now: Option<(ContentId, SurfacePlace)> = content.map(|content| (content, place));
            if now.is_some() && now == drawn {
                continue;
            }
            let mut target: SurfaceTarget<'_, 'static> = SurfaceTarget(Target::Picture { ui: &mut *self, device, encoder: &mut *encoder, at, pass: None });
            draw_gpu(&place, &mut target);
            let has_drawn: bool = matches!(target.0, Target::Picture { pass: Some(_), .. });
            // Ends the pass, if one began.
            drop(target);
            self.surface_pictures[at].drawn = now;
            let texture: &mut Texture = &mut self.textures[self.surface_pictures[at].slot as usize];
            (texture.is_blank, texture.content) = (!has_drawn, content);
        }
    }

    /// For tests: how many Surfaces have a texture of their own right
    /// now.
    pub fn debug_surface_picture_count(&self) -> usize {
        self.surface_pictures.iter().filter(|picture| picture.views.is_some()).count()
    }

    /// Puts `entry` in a slot `release_image` emptied, else a new one.
    fn take_slot(&mut self, entry: Texture) -> TexId {
        match self.free_slots.pop() {
            Some(slot) => {
                self.textures[slot as usize] = entry;
                slot
            }
            None => {
                self.textures.push(entry);
                (self.textures.len() - 1) as TexId
            }
        }
    }

    /// Frees an uploaded picture's texture: `key` shows nothing until its
    /// pixels are uploaded again.
    ///
    /// Needed because built-in pictures would otherwise stay on the GPU
    /// for the whole session once any page showed them (a gallery's
    /// photos, sheets of stickers): the host calls this for pictures no
    /// live page shows.
    ///
    /// An opened external image is left alone (its owner releases it with
    /// `release_external_image`).
    ///
    /// Returns whether a texture was freed.
    pub fn release_image(&mut self, device: &wgpu::Device, key: ImageKey) -> bool {
        let Some(slot) = self.slot(key) else { return false };
        if slot == ATLAS || self.externals.iter().any(|e| e.key == key) {
            return false;
        }
        self.free_slot(device, slot);
        self.images[key] = None;
        true
    }

    /// Frees the texture in `slot` and leaves the slot to the next
    /// picture or big glyph (`take_slot`).
    ///
    /// A 1x1 blank stands in the slot meanwhile, so a batch that still
    /// names it draws nothing.
    fn free_slot(&mut self, device: &wgpu::Device, slot: TexId) {
        let (_, blank) = self.make_texture(device, 1, 1, wgpu::TextureFormat::Rgba8Unorm);
        self.textures[slot as usize] = blank;
        self.free_slots.push(slot);
    }

    /// The texture slot of the big glyph `id` of `text`, with a texture
    /// of the glyph's size made in it the first time. `sync_atlas`
    /// writes the texels, with the atlases, after the walk.
    ///
    /// Needed because a big glyph is in neither atlas: the engine keeps
    /// its raster alone, and each renderer gives it a texture of its
    /// own (`gogo_text::BigGlyph`).
    ///
    /// Returns `None` when the engine does not keep the glyph. That does
    /// not happen for a quad shaped in this frame: the engine drops big
    /// glyphs only in `start_frame`, which `prepare_pages` calls before
    /// the walk.
    fn big_glyph_slot(&mut self, device: &wgpu::Device, text: &TextEngine, id: BigGlyphId) -> Option<TexId> {
        if let Some(sent) = self.big_glyphs.get_mut(&id) {
            // A picture that plays is drawn anew into the same glyph:
            // its texels go to the texture again.
            let version: u32 = text.big_glyph(id).map_or(sent.version, |glyph| glyph.version);
            if version != sent.version {
                sent.version = version;
                self.big_glyphs_to_send.push(id);
            }
            return Some(sent.slot);
        }
        let glyph: BigGlyph = text.big_glyph(id)?;
        let format = if glyph.is_color { wgpu::TextureFormat::Rgba8Unorm } else { wgpu::TextureFormat::R8Unorm };
        let (tex, mut entry) = self.make_texture(device, glyph.width, glyph.height, format);
        entry.texture = Some(tex);
        let slot: TexId = self.take_slot(entry);
        self.big_glyphs.insert(id, SentBigGlyph { slot, version: glyph.version });
        self.big_glyphs_to_send.push(id);
        Some(slot)
    }

    /// Frees the texture of every big glyph `text` no longer keeps: one
    /// the engine dropped, or one of another engine this renderer drew
    /// with before.
    ///
    /// Needed because a glyph stretched over a box is a new big glyph
    /// at every size of the box: without this a box resized by a drag
    /// leaves a texture behind per frame, for the whole session.
    fn free_dropped_big_glyphs(&mut self, device: &wgpu::Device, text: &TextEngine) {
        if self.big_glyphs.is_empty() {
            return;
        }
        // The table steps out of self while its slots are freed.
        let mut big_glyphs: HashMap<BigGlyphId, SentBigGlyph> = std::mem::take(&mut self.big_glyphs);
        big_glyphs.retain(|id, sent| {
            let is_kept: bool = text.big_glyph(*id).is_some();
            if !is_kept {
                self.free_slot(device, sent.slot);
            }
            is_kept
        });
        self.big_glyphs = big_glyphs;
    }

    /// The texture slot of the sheet that holds page `page` of `text`'s
    /// letters' atlas, or of its emoji atlas when `is_color`, with a
    /// texture of the sheet's size made in it the first time.
    /// `sync_atlas` sends the pages' texels after the walk.
    ///
    /// Needed because the engine adds pages as glyphs fill them, and a
    /// batch names its texture slot while the frame is walked. The first
    /// sheet of each atlas takes slot 0 or 1; later sheets take any free
    /// slot.
    ///
    /// A texture made here holds zeros: the first send of each of its
    /// pages is what the page holds so far (`AtlasSent::default()`).
    fn page_slot(&mut self, device: &wgpu::Device, text: &TextEngine, is_color: bool, page: u32) -> TexId {
        let (atlas, format): (&Atlas, wgpu::TextureFormat) = if is_color { (text.color_atlas(), wgpu::TextureFormat::Rgba8Unorm) } else { (text.atlas(), wgpu::TextureFormat::R8Unorm) };
        let (sheet, _, _): (usize, u32, u32) = atlas.page_place(page as usize);
        loop {
            let held: &HeldAtlas = if is_color { &self.emoji } else { &self.letters };
            if let Some(texture) = held.sheets.get(sheet) {
                return texture.slot;
            }
            let held_count: usize = held.sheets.len();
            let (texture, entry) = self.make_texture(device, atlas.sheet_side(), atlas.sheet_side(), format);
            let slot: TexId = match (held_count, is_color) {
                (0, false) => {
                    self.textures[ATLAS as usize] = entry;
                    ATLAS
                }
                (0, true) => {
                    self.textures[COLOR_ATLAS as usize] = entry;
                    COLOR_ATLAS
                }
                _ => self.take_slot(entry),
            };
            let held: &mut HeldAtlas = if is_color { &mut self.emoji } else { &mut self.letters };
            held.sheets.push(AtlasSheetTexture { slot, texture });
        }
    }

    /// Where one glyph quad draws from: its texture slot, the kind of
    /// quad, and its tint for text of `color`.
    ///
    /// An emoji is an image quad: its own colors, the text's alpha (so a
    /// label that fades out fades its emoji too). A letter is coverage
    /// tinted by the text color. Either comes from its page of its
    /// atlas, or from its own texture when it is a big glyph.
    ///
    /// Returns `None` for a big glyph the engine does not keep
    /// (`big_glyph_slot`): the quad is not drawn.
    fn glyph_source(&mut self, device: &wgpu::Device, text: &TextEngine, glyph: &GlyphQuad, color: [f32; 4]) -> Option<(TexId, f32, [f32; 4])> {
        let (kind, tint) = if glyph.color { (KIND_IMAGE, [1.0, 1.0, 1.0, color[3]]) } else { (KIND_GLYPH, color) };
        let slot: TexId = match glyph.big_glyph {
            Some(id) => self.big_glyph_slot(device, text, id)?,
            None => self.page_slot(device, text, glyph.color, glyph.page),
        };
        Some((slot, kind, tint))
    }

    /// Writes an image's pixels (straight sRGB RGBA8 rows): the TEXTURE
    /// ONLY. A picture keeps ONE slot however often it is written: the
    /// same size is written into its texture IN PLACE, and a new size
    /// puts a fresh texture in the slot and frees the old one. A key
    /// never written, or released since, takes a slot.
    ///
    /// Needed because a picture that refreshes while shown (a thumbnail
    /// redrawn after every edit, or redrawn in the shape of a new photo)
    /// would otherwise leave a texture behind per refresh, for the whole
    /// session.
    ///
    /// WARNING: the layout needs the picture's size as well
    /// (`gogo_text::EpxMeasure::images`), so a host keeps one place of its
    /// own that does both: an Image sized by its picture
    /// (`aspect=natural`) is 0 wide while only the texture is written.
    pub fn write_image_texture_only(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, key: ImageKey, rgba: &[u8], size: WholeSizePx) {
        let WholeSizePx { w: width, h: height } = size;
        // The slot that holds a texture written HERE for the key. An image
        // opened with `external_image` has its host's texture in its slot
        // (`texture: None`): a write to such a key leaves that slot alone
        // and takes one like a key never written.
        let own: Option<TexId> = self.slot(key).filter(|slot| self.textures[*slot as usize].texture.is_some());
        if let Some(slot) = own {
            let entry: &mut Texture = &mut self.textures[slot as usize];
            if let (true, Some(tex)) = (entry.width == width && entry.height == height, &entry.texture) {
                Self::write(queue, tex, rgba, width, height, 4);
                entry.content = Some(ContentId::next());
                return;
            }
        }
        let entry: Texture = self.make_image(device, queue, rgba, width, height);
        match own {
            // A new size: the entry that was in the slot is dropped here,
            // and its texture and bind groups with it.
            Some(slot) => self.textures[slot as usize] = entry,
            None => {
                let slot: TexId = self.take_slot(entry);
                self.set_slot(key, slot);
            }
        }
    }

    /// Sends, for each atlas page of `text` on a sheet this renderer has
    /// a texture of, the part of its quarter that texture lacks: the
    /// rectangle of the glyphs new since its last send, what the page
    /// holds for a texture made this frame, or the whole page when the
    /// quarter holds another. Then the texels of the big glyphs the
    /// frame's walk made a texture for.
    ///
    /// Needed per renderer (`AtlasSent`): a text engine may meet several
    /// renderers (one per picture a host takes, a new one after the GPU
    /// was lost), and a renderer may be handed another engine. Each of
    /// them must end up with the pages its glyph quads point into.
    fn sync_atlas(&mut self, queue: &wgpu::Queue, text: &TextEngine) {
        Self::send_pages(queue, text.atlas(), &mut self.letters, &mut self.textures, &mut self.atlas_texels_written);
        Self::send_pages(queue, text.color_atlas(), &mut self.emoji, &mut self.textures, &mut self.atlas_texels_written);
        // The list steps out of self for the loop and goes back empty,
        // with its capacity.
        let mut to_send: Vec<BigGlyphId> = std::mem::take(&mut self.big_glyphs_to_send);
        for id in to_send.drain(..) {
            let (Some(glyph), Some(sent)) = (text.big_glyph(id), self.big_glyphs.get(&id)) else { continue };
            let entry: &mut Texture = &mut self.textures[sent.slot as usize];
            if let Some(tex) = &entry.texture {
                Self::write(queue, tex, glyph.texels, glyph.width, glyph.height, if glyph.is_color { 4 } else { 1 });
                entry.content = Some(ContentId::next());
                self.atlas_texels_written += u64::from(glyph.width) * u64::from(glyph.height);
            }
        }
        self.big_glyphs_to_send = to_send;
    }

    /// Writes into each sheet texture of `held` the part of each of its
    /// pages of `atlas` that its quarter lacks (`Atlas::part_to_send`),
    /// and counts the texels in `texels_written`. A sheet with a page that was
    /// emptied since has other letters where a quad drawn before points: its
    /// slot in `textures` gets a new `Texture::content`. New letters beside
    /// the ones it had change nothing that is on screen.
    ///
    /// Needed in one place because the letters' and the emoji atlas are
    /// sent the same way.
    ///
    /// Allocates only when the atlas has a page more than the last call.
    fn send_pages(queue: &wgpu::Queue, atlas: &Atlas, held: &mut HeldAtlas, textures: &mut [Texture], texels_written: &mut u64) {
        if held.sent.len() < atlas.page_count() {
            held.sent.resize(atlas.page_count(), AtlasSent::default());
        }
        for index in 0..atlas.page_count() {
            let (sheet, x, y): (usize, u32, u32) = atlas.page_place(index);
            let Some(texture) = held.sheets.get(sheet) else { continue };
            let (part, sent): (AtlasPart, AtlasSent) = atlas.part_to_send(index, held.sent[index]);
            if sent.replaces_letters_of(&held.sent[index]) {
                textures[texture.slot as usize].content = Some(ContentId::next());
            }
            held.sent[index] = sent;
            if !part.is_empty() {
                Self::write_part(queue, &texture.texture, atlas.page(index), atlas.side(), &part, atlas.texel_bytes(), (x, y));
                *texels_written += part.texel_count();
            }
        }
    }

    /// Turns the draw list into instances (epx × `px_per_epx` = device px), shapes
    /// text, uploads. `screen` = the target size in device pixels.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, draws: &[Draw], px_per_epx: PxPerEpx, screen: WholeSizePx, page: &Page, text: &mut TextEngine) {
        self.prepare_pages(device, queue, &[(draws, page)], px_per_epx, screen, text, None);
    }

    /// Several pages' draw lists in paint order, each with the page that
    /// owns its strings. `locale`: the language keyed text shows — the same
    /// table the pages laid out with, so a label is shaped at the width it
    /// was measured (`None` = the literals).
    #[allow(clippy::too_many_arguments)]
    pub fn prepare_pages<L: DrawLists + ?Sized>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pages: &L, px_per_epx: PxPerEpx, screen: WholeSizePx, text: &mut TextEngine, locale: Option<&Locale>) {
        self.stage_begins(PrepareStage::Pass);
        // Before the walk, never during it: a big glyph a quad of this
        // frame names keeps its raster until `sync_atlas` has sent it, and
        // no atlas page a quad of this frame names is emptied.
        text.start_frame();
        self.free_dropped_big_glyphs(device, text);
        self.prepare_pass(device, pages, px_per_epx, screen, text, locale);
        self.release_unused_surface_pictures(device);
        if self.has_turned_clip {
            self.make_turned_clip_pipelines(device);
        }
        self.stage_ends(PrepareStage::Pass);
        self.stage_begins(PrepareStage::Atlas);
        self.sync_atlas(queue, text);
        self.gradients.flush(queue);
        self.stage_ends(PrepareStage::Atlas);
        if self.class_log {
            self.note_quad_classes();
        }
        self.stage_begins(PrepareStage::Upload);

        if self.quads.len() > self.quad_capacity {
            self.quad_capacity = self.quads.len().next_power_of_two();
            self.quad_buffer = Self::make_quad_buffer(device, self.quad_capacity);
            self.quads_written.clear(); // a fresh buffer holds nothing yet
        }
        let unchanged: bool = bytemuck::cast_slice::<Quad, u8>(&self.quads) == bytemuck::cast_slice::<Quad, u8>(&self.quads_written);
        if !self.quads.is_empty() && !unchanged {
            queue.write_buffer(&self.quad_buffer, 0, bytemuck::cast_slice(&self.quads));
            self.quads_written.clone_from(&self.quads); // keeps its capacity: no allocation once warm
            self.quad_writes += 1;
        }
        if self.screen_written != Some(screen) {
            queue.write_buffer(&self.screen_buffer, 0, bytemuck::bytes_of(&Screen { size: [screen.w as f32, screen.h as f32], _pad: [0.0; 2] }));
            self.screen_written = Some(screen);
        }
        self.stage_ends(PrepareStage::Upload);
    }

    /// Shapes the texts of `draws` ahead of the frame that first draws
    /// them, from command `from` until time `until`: each `Text` and
    /// `TextStretch` as `prepare_pages` would (same words, font, size,
    /// width and `locale`), its letters drawn and written to their
    /// texture. Makes no quad.
    ///
    /// Needed for a page a host made ahead of its first showing: that
    /// frame then finds every text kept, and shapes and draws none.
    ///
    /// `draws`: the page's list as it will be drawn, laid out for the
    /// same screen and `px_per_epx`. A text code draws on a `Surface` is not
    /// in it, and is not warmed.
    ///
    /// The clock is read after each text: a call takes `until` plus one
    /// text at most. Letters reach the GPU with the host's next
    /// `Queue::submit`: a host that draws no frame soon submits an
    /// empty list.
    ///
    /// WARNING: call it between frames, never between `prepare_pages`
    /// and the pass that draws its quads.
    ///
    /// Returns where it stopped.
    #[allow(clippy::too_many_arguments)]
    pub fn warm_text(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, draws: &[Draw], page: &Page, from: usize, px_per_epx: PxPerEpx, text: &mut TextEngine, locale: Option<&Locale>, until: Instant) -> Warmed {
        let mut glyphs: Vec<GlyphQuad> = std::mem::take(&mut self.glyphs);
        let mut cut: String = std::mem::take(&mut self.cut_text);
        let work_before: TextWork = text.work();
        let mut stopped: Warmed = Warmed::All;
        let mut at: usize = from;
        while at < draws.len() {
            let draw: &Draw = &draws[at];
            at += 1;
            match draw {
                Draw::Text { rect, text: text_id, key, font_size, halign, wrap, font, clip, .. } => {
                    let shown: &str = gogo_ui::locale::display(page, locale, *text_id, *key);
                    let font_key: Option<&str> = if *font == NO_STR { None } else { Some(page.str(*font)) };
                    let size: TextPx = TextPx::from_epx(*font_size, px_per_epx).spaced(gogo_ui::draw::text_letter_spacing(draws, at - 1) * px_per_epx);
                    let s: &str = if *clip == ClipText::Path { cut_path(shown, (rect.w * px_per_epx).0, |t| text.measure(t, size, None, font_key).w.0, &mut cut) } else { shown };
                    let (max_w, box_w, h) = text_shape_box(rect.w * px_per_epx, *wrap, *halign);
                    let _ = text.measure(s, size, max_w, font_key);
                    glyphs.clear();
                    text.shape_into(s, size, max_w, font_key, Px(0.0), Px(0.0), box_w, h, &mut glyphs);
                    for glyph in &glyphs {
                        // Makes the texture the letter's page or big
                        // glyph is sent to below.
                        let _ = self.glyph_source(device, text, glyph, [0.0; 4]);
                    }
                }
                Draw::RichText { rect, rich, font_size, scale, halign, wrap, font, .. } => {
                    let font_key: Option<&str> = if *font == NO_STR { None } else { Some(page.str(*font)) };
                    let in_label: RichInLabel<'_> = RichInLabel { rich: page.rich(*rich), size: TextPx::from_epx(*font_size, px_per_epx), font: font_key, px_per_epx, scale: *scale };
                    let (max_w, box_w, h) = text_shape_box(rect.w * px_per_epx, *wrap, *halign);
                    let _ = text.measure_rich(in_label, max_w);
                    glyphs.clear();
                    self.run_rects.clear();
                    text.shape_rich_into(in_label, max_w, Px(0.0), Px(0.0), box_w, h, &mut glyphs, &mut self.run_rects);
                    for glyph in &glyphs {
                        let _ = self.glyph_source(device, text, glyph, [0.0; 4]);
                    }
                }
                Draw::TextStretch { rect, text: text_id, key, font, .. } => {
                    let s: &str = gogo_ui::locale::display(page, locale, *text_id, *key);
                    let font_key: Option<&str> = if *font == NO_STR { None } else { Some(page.str(*font)) };
                    let size_px: Px = (rect.w * px_per_epx).max(rect.h * px_per_epx).clamp(Px(8.0), STRETCH_RASTER_MAX_PX);
                    if let Some(glyph) = text.glyph(s, size_px, font_key) {
                        let _ = self.glyph_source(device, text, &glyph, [0.0; 4]);
                    }
                }
                _ => continue,
            }
            let work: TextWork = text.work();
            let has_grown_past_kept: bool = work.pages_added != work_before.pages_added && (text.atlas().page_count() > ATLAS_PAGES_KEPT || text.color_atlas().page_count() > ATLAS_PAGES_KEPT);
            if work.pages_emptied != work_before.pages_emptied || has_grown_past_kept {
                stopped = Warmed::Full;
                break;
            }
            if at < draws.len() && Instant::now() >= until {
                stopped = Warmed::UpTo(at);
                break;
            }
        }
        self.glyphs = glyphs;
        self.cut_text = cut;
        self.sync_atlas(queue, text);
        stopped
    }

    fn stage_begins(&mut self, stage: PrepareStage) {
        if let Some(timings) = self.timings.as_mut() {
            timings.stage_begins(stage);
        }
    }

    fn stage_ends(&mut self, stage: PrepareStage) {
        if let Some(timings) = self.timings.as_mut() {
            timings.stage_ends(stage);
        }
    }

    /// Installs the host's timings, or removes them (`None`).
    ///
    /// Needed so a host can see where a frame's `prepare_pages` time goes
    /// (the walk, text shaping, the atlas, the upload) with its own clock
    /// and counters, while a host that does not ask pays nothing.
    pub fn set_prepare_timings(&mut self, timings: Option<Box<dyn PrepareTimings>>) {
        self.timings = timings;
    }

    /// Measuring switch: draws NO UI, only the images of externally-owned
    /// textures (`set_external_image`) and the host layers. Taps and
    /// swipes still land, since only the drawing is skipped.
    ///
    /// Needed to read what a host's own drawing costs with no UI on
    /// screen: the same scene with this on and off.
    pub fn debug_set_no_ui(&mut self, on: bool) {
        self.no_ui = on;
    }

    /// Measuring switch: counts, per quad class, the quads of each frame
    /// and the share of the screen their rects cover
    /// (`debug_take_quad_classes` hands the line out).
    ///
    /// Needed to see WHERE a screen's pixels are before moving a kind of
    /// quad between the two fragment shaders (`quad_is_plain`).
    pub fn debug_set_class_log(&mut self, on: bool) {
        self.class_log = on;
    }

    /// The class log's line for the screen last prepared, once per screen:
    /// `None` until a class's quad count changes again.
    pub fn debug_take_quad_classes(&mut self) -> Option<String> {
        self.classes_line.take()
    }

    /// One pass over the draw lists into `quads` and `batches` — shapes
    /// the text, claims the gradient rows; `prepare_pages` uploads after.
    fn prepare_pass<L: DrawLists + ?Sized>(&mut self, device: &wgpu::Device, pages: &L, px_per_epx: PxPerEpx, screen: WholeSizePx, text: &mut TextEngine, locale: Option<&Locale>) {
        // GPU's numbers are plain: a length leaves its unit here, as
        // device pixels.
        let to_px = |length: Epx| -> f32 { (length * px_per_epx).0 };
        self.quads.clear();
        self.batches.clear();
        self.big_quads.clear();
        self.big_quad_px = if self.leaves_out_hidden { (screen.w as f32 * screen.h as f32 * BIG_QUAD_SHARE).max(1.0) } else { f32::INFINITY };
        self.has_turned_clip = false;
        self.gpu_places.clear();
        for picture in &mut self.surface_pictures {
            (picture.place, picture.content) = (None, None);
        }
        self.are_surface_pictures_drawn = false;
        self.skipped = 0;
        self.culled = 0;
        self.screen = screen;
        // Each rect's origin snaps to a whole device pixel here, at draw
        // time, so that a fractional size upstream (`Image height=205.7`)
        // never blurs the glyph runs and quads below it. The layout keeps
        // its fractions: each node is rounded once, from its true
        // position. Rounding node by node down the tree would add the
        // errors up.
        //
        // `px` keeps the size's fraction: for text, which must keep its
        // measure.
        let px = |r: &RectEpx| [(to_px(r.x)).round(), (to_px(r.y)).round(), to_px(r.w), to_px(r.h)];
        // `px_box` snaps a box's far edges too, each from its true
        // place (`gogo_ui::draw::area_px_box`); a border's thickness is a
        // stroke's, whole pixels (`stroke_px`); a `Draw::Line` goes where
        // `line_px_box` says, a circle and an arc where `curve_px_box` does.
        // TurboDot's CPU first frame calls the same four.
        //
        // WARNING: a new draw places itself with one of them, never with
        // rounding of its own, or this renderer and the CPU's draw it a
        // pixel apart.
        let px_box = |r: &RectEpx| -> [f32; 4] { area_px_box(r, px_per_epx.0) };
        let stroke = |thickness: Epx| -> f32 { stroke_px(thickness, px_per_epx.0) };
        // The scratch stacks step out of self for the pass (push_quad and
        // close_batch borrow self) and go back at its end.
        let mut clips: Vec<[u32; 4]> = std::mem::take(&mut self.clips);
        let mut rots: Vec<[f32; 4]> = std::mem::take(&mut self.rots);
        let mut wedges: Vec<[f32; 4]> = std::mem::take(&mut self.wedges);
        let mut turns: Vec<([f32; 4], [f32; 4], bool)> = std::mem::take(&mut self.turns);
        let mut turned: Vec<Option<TurnedClip>> = std::mem::take(&mut self.turned_clips);
        turned.clear();
        // The mask of the innermost clip inside a turned box, for a
        // quad of that same turn; `NO_WEDGE` with none. A wedge's mask
        // goes over it.
        let mut clip_mask: [f32; 4] = NO_WEDGE;
        let mut glyphs: Vec<gogo_text::GlyphQuad> = std::mem::take(&mut self.glyphs);
        let mut run_rects: Vec<RunRect> = std::mem::take(&mut self.run_rects);
        let mut cut: String = std::mem::take(&mut self.cut_text);
        let mut surface_draws: Vec<Draw> = std::mem::take(&mut self.surface_draws);
        clips.clear();
        rots.clear();
        wedges.clear();
        turns.clear();
        let mut rot: [f32; 4] = NO_ROT;
        let mut wedge: [f32; 4] = NO_WEDGE;
        let mut turn: [f32; 4] = NO_TURN;
        // How many turns in force turn the clips with them.
        let mut turned_clip_depth: u32 = 0;
        let mut eye: [f32; 4] = NO_EYE;
        let mut batch_first = 0u32;
        let mut current: Option<[u32; 4]> = None;
        let mut current_tex: TexId = ATLAS;
        let mut current_pixel: bool = false;
        let mut text_secs: f32 = 0.0;
        // Text is timed only when a host asked: otherwise no clock is read.
        let text_is_timed: bool = self.timings.is_some();
        pages.for_each_list(&mut |page_draws: &[Draw], page: &Page| {
        // A `Draw::Surface` mark stops the walk of the page's list: the
        // commands code wrote for that Surface are walked from
        // `surface_draws`, then the page's list goes on at `resume`. The
        // clip, the turn and the swing in force at the mark hold for
        // them, as for any command at that place.
        let mut is_in_surface: bool = false;
        let mut resume: usize = 0;
        let mut mark: Option<(NodeId, Epx, Epx, f32)> = None;
        // The list's frame: the clips it opens with, before any other
        // command (`DrawLists`). It stays straight on the screen while a
        // box of the list turns.
        let mut list_frame: Option<[u32; 4]> = None;
        let mut is_list_start: bool = true;
        // Indexed: a Gradient entry owns the stop records after it.
        let mut i: usize = 0;
        loop {
        let draws: &[Draw] = if is_in_surface { &surface_draws } else { page_draws };
        while i < draws.len() {
            let d = &draws[i];
            i += 1;
            let is_frame_clip: bool = is_list_start && matches!(d, Draw::ClipPush(_));
            is_list_start = is_frame_clip;
            // What code wrote for a Surface is no UI of gogo's.
            if self.no_ui && !is_in_surface && !self.drawn_without_ui(d) {
                continue;
            }
            match d {
                Draw::Surface { rect, surface, alpha } => {
                    // A mark among a Surface's own commands shows
                    // nothing: code writes commands, not other Surfaces.
                    if !is_in_surface {
                        mark = Some((*surface, rect.x, rect.y, *alpha));
                        break;
                    }
                }
                Draw::Quad { rect, color, corner, border, border_color } => {
                    self.push_quad(current, Quad { rect: px_box(rect), color: color.to_f32(), border_color: border_color.to_f32(), params: [to_px(*corner), stroke(*border), KIND_RECT, 0.0], uv: NO_UV, rot, wedge, turn, eye });
                }
                Draw::QuadCorners { rect, color, corners, border, border_color } => {
                    self.push_quad(current, Quad { rect: px_box(rect), color: color.to_f32(), border_color: border_color.to_f32(), params: [0.0, stroke(*border), KIND_RECT4, 0.0], uv: [to_px(corners[0]), to_px(corners[1]), to_px(corners[2]), to_px(corners[3])], rot, wedge, turn, eye });
                }
                Draw::Line { rect, color, side } => {
                    self.push_quad(current, Quad { rect: line_px_box(rect, *side, px_per_epx.0), color: color.to_f32(), border_color: [0.0; 4], params: [0.0, 0.0, KIND_RECT, 0.0], uv: NO_UV, rot, wedge, turn, eye });
                }
                Draw::Arc { rect, color, from, sweep, thickness, dash } => {
                    // uv: the dash mask (offset, dash, period) in radians —
                    // period 0 = solid. One quad per dash/gap pair.
                    let (offset, dash_len, period) = dash;
                    self.push_quad(current, Quad { rect: curve_px_box(rect, px_per_epx.0), color: color.to_f32(), border_color: [0.0; 4], params: [to_px(*thickness), from.to_radians(), KIND_ARC, sweep.to_radians()], uv: [offset.to_radians(), dash_len.to_radians(), period.to_radians(), 0.0], rot, wedge, turn, eye });
                }
                Draw::Circle { rect, color, border, border_color } => {
                    self.push_quad(current, Quad { rect: curve_px_box(rect, px_per_epx.0), color: color.to_f32(), border_color: border_color.to_f32(), params: [0.0, to_px(*border), KIND_CIRCLE, 0.0], uv: NO_UV, rot, wedge, turn, eye });
                }
                Draw::Mark { rect, mark, color, thickness } => {
                    self.push_quad(current, Quad { rot, wedge, turn, eye, ..mark_quad(px_box(rect), *mark, color.to_f32(), to_px(*thickness)) });
                }
                Draw::Gradient { rect, kind, angle, corner, period, stops } => {
                    let count: usize = *stops as usize;
                    let list: &[Draw] = &draws[i..(i + count).min(draws.len())];
                    i += count;
                    let k = match kind {
                        GradientKind::Radial => KIND_RADIAL,
                        GradientKind::Conic => KIND_CONIC,
                        GradientKind::Linear => KIND_LINEAR,
                    };
                    // ONE quad: the stops go to the table row this
                    // gradient's content owns, and the shader looks each
                    // pixel's pair up. params.x is the rounded-rect radius
                    // the shader masks EVERY quad by (a Gradient's
                    // `corner_radius`). The compass (0 = to top,
                    // clockwise) becomes the shader's direction angle (0 =
                    // to the right): a quarter turn back. uv: the row, the
                    // slot count, then the tiling period (start, length in
                    // run units; 0 length = no tiling).
                    let r = px_box(rect);
                    if self.cull && Self::quad_is_outside(&r, &rot, &eye, current, screen) {
                        self.culled += 1;
                        continue;
                    }
                    let n_slots: u32 = GradientTable::slots_for(r[2].max(r[3]), *period);
                    let row: u32 = self.gradients.row_for(device, list, n_slots, *kind, *period);
                    self.push_quad(current, Quad { rect: r, color: [0.0; 4], border_color: [0.0; 4], params: [to_px(*corner), 0.0, k, (angle - 90.0).to_radians()], uv: [row as f32, n_slots as f32, period.0, period.1], rot, wedge, turn, eye });
                }
                // A stop without its Gradient ahead of it (never emitted
                // by the draw pass; skipped, not drawn).
                Draw::GradientStop { .. } => {}
                // Read by the Image after them.
                Draw::PictureLook { .. } | Draw::PicturePart { .. } => {}
                // Read by the Text after it.
                Draw::TextLook { .. } => {}
                Draw::Text { rect, text: text_id, key, font_size, color, halign, valign, wrap, font, clip } => {
                    let text_start: Option<Instant> = text_is_timed.then(Instant::now);
                    let shown: &str = gogo_ui::locale::display(page, locale, *text_id, *key);
                    let font_key = if *font == NO_STR { None } else { Some(page.str(*font)) };
                    let r = px(rect);
                    // The size `gogo_text::EpxMeasure` measured the label
                    // at: both ask `TextPx::from_epx`.
                    let size: TextPx = TextPx::from_epx(*font_size, px_per_epx).spaced(gogo_ui::draw::text_letter_spacing(draws, i - 1) * px_per_epx);
                    let s: &str = if *clip == ClipText::Path { cut_path(shown, r[2], |t| text.measure(t, size, None, font_key).w.0, &mut cut) } else { shown };
                    let (max_w, box_w, h) = text_shape_box(Px(r[2]), *wrap, *halign);
                    let x: f32 = r[0];
                    let th: f32 = text.measure(s, size, max_w, font_key).h.0;
                    let y = match valign {
                        TextAlign::Start => r[1],
                        TextAlign::Center => r[1] + (r[3] - th) / 2.0,
                        TextAlign::End => r[1] + r[3] - th,
                    };
                    let color = color.to_f32();
                    // Each glyph is judged on its own ink box: text may hang
                    // out of its rect (no wrap, a tall line), so the rect
                    // says nothing about what shows. The batch turns to the
                    // atlas at the first glyph that shows - text that is all
                    // outside must not split the batch around it.
                    //
                    // The engine is asked for the lines in the rows that
                    // show alone: a long text's other lines get no quad
                    // here, and their letters are not drawn.
                    glyphs.clear();
                    match Self::rows_in_view(self.cull, &rot, &eye, current, screen) {
                        Some((top, bottom)) => text.shape_visible_into(s, size, max_w, font_key, Px(x), Px(y), box_w, h, Px(top), Px(bottom), &mut glyphs),
                        None => text.shape_into(s, size, max_w, font_key, Px(x), Px(y), box_w, h, &mut glyphs),
                    }
                    if let Some(start) = text_start {
                        text_secs += start.elapsed().as_secs_f32();
                    }
                    for g in &glyphs {
                        let glyph_rect: [f32; 4] = [g.x.0, g.y.0, g.w.0, g.h.0];
                        if self.cull && Self::quad_is_outside(&glyph_rect, &rot, &eye, current, screen) {
                            self.culled += 1;
                            continue;
                        }
                        let Some((tex, kind, tint)) = self.glyph_source(device, text, g, color) else { continue };
                        if current_tex != tex || current_pixel {
                            self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                            current_tex = tex;
                            current_pixel = false;
                        }
                        self.quads.push(Quad { rect: glyph_rect, color: tint, border_color: [0.0; 4], params: [0.0, 0.0, kind, 0.0], uv: g.uv, rot, wedge, turn, eye });
                    }
                }
                Draw::RichText { rect, rich, font_size, scale, color, halign, valign, wrap, font } => {
                    let text_start: Option<Instant> = text_is_timed.then(Instant::now);
                    let rich = page.rich(*rich);
                    let font_key: Option<&str> = if *font == NO_STR { None } else { Some(page.str(*font)) };
                    let r = px(rect);
                    // The size `gogo_text::EpxMeasure` measured the label
                    // at: both ask `TextPx::from_epx`.
                    let in_label: RichInLabel<'_> = RichInLabel { rich, size: TextPx::from_epx(*font_size, px_per_epx), font: font_key, px_per_epx, scale: *scale };
                    let (max_w, box_w, h) = text_shape_box(Px(r[2]), *wrap, *halign);
                    let th: f32 = text.measure_rich(in_label, max_w).h.0;
                    let y = match valign {
                        TextAlign::Start => r[1],
                        TextAlign::Center => r[1] + (r[3] - th) / 2.0,
                        TextAlign::End => r[1] + r[3] - th,
                    };
                    glyphs.clear();
                    run_rects.clear();
                    text.shape_rich_into(in_label, max_w, Px(r[0]), Px(y), box_w, h, &mut glyphs, &mut run_rects);
                    if let Some(start) = text_start {
                        text_secs += start.elapsed().as_secs_f32();
                    }
                    // Under the letters: every background, then every
                    // underline. A plain quad, with no texture.
                    for kind in [RunRectKind::Background, RunRectKind::Underline] {
                        for run_rect in run_rects.iter().filter(|run_rect| run_rect.kind == kind) {
                            let format = rich.format(run_rect.format);
                            let fill = if kind == RunRectKind::Background { format.background_in(*color) } else { Some(format.color_in(*color)) };
                            let Some(fill) = fill else { continue };
                            self.push_quad(current, Quad { rect: [run_rect.x.0, run_rect.y.0, run_rect.w.0, run_rect.h.0], color: fill.to_f32(), border_color: [0.0; 4], params: [0.0, 0.0, KIND_RECT, 0.0], uv: NO_UV, rot, wedge, turn, eye });
                        }
                    }
                    // A picture in a line (Markdown's `![words](address)`):
                    // under the letters, where the text engine placed its
                    // box.
                    if rich.boxes().iter().any(|line_box| line_box.is_picture()) {
                        for run_rect in run_rects.iter() {
                            let RunRectKind::LineBox(index) = run_rect.kind else { continue };
                            let Some(line_box) = rich.boxes().get(index as usize).filter(|line_box| line_box.is_picture()) else { continue };
                            let Some(tex) = self.slot(line_box.image) else {
                                self.skipped += 1;
                                continue;
                            };
                            let picture_rect: [f32; 4] = [run_rect.x.0, run_rect.y.0, run_rect.w.0, run_rect.h.0];
                            if self.cull && Self::quad_is_outside(&picture_rect, &rot, &eye, current, screen) {
                                self.culled += 1;
                                continue;
                            }
                            if current_tex != tex || current_pixel {
                                self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                                current_tex = tex;
                                current_pixel = false;
                            }
                            // As an emoji's: the text color's alpha, so
                            // the picture fades with its words.
                            self.quads.push(Quad { rect: picture_rect, color: [1.0, 1.0, 1.0, color.to_f32()[3]], border_color: [0.0; 4], params: [to_px(line_box.corner) * *scale, 0.0, KIND_IMAGE, 0.0], uv: [0.0, 0.0, 1.0, 1.0], rot, wedge, turn, eye });
                        }
                    }
                    // A task's box in a line (Markdown's `- [ ]`): a square's
                    // outline in its letter's color, a check mark in it
                    // once done.
                    // Plain quads, with no texture.
                    if rich.boxes().iter().any(|line_box| line_box.task.is_some()) {
                        for run_rect in run_rects.iter() {
                            let RunRectKind::LineBox(index) = run_rect.kind else { continue };
                            let Some(line_box) = rich.boxes().get(index as usize) else { continue };
                            // A task whose box holds a Check is drawn by
                            // that Check.
                            let Some(mark) = line_box.task.filter(|_| !line_box.is_node()) else { continue };
                            let ink: [f32; 4] = rich.format(rich.format_at(line_box.at as usize)).color_in(*color).to_f32();
                            let box_rect: [f32; 4] = [run_rect.x.0, run_rect.y.0, run_rect.w.0, run_rect.h.0];
                            let line: f32 = (run_rect.w.0 * TaskMark::LINE_SHARE).max(1.0);
                            self.push_quad(current, Quad { rect: box_rect, color: [0.0; 4], border_color: ink, params: [to_px(line_box.corner) * *scale, line, KIND_RECT, 0.0], uv: NO_UV, rot, wedge, turn, eye });
                            if mark == TaskMark::Done {
                                self.push_quad(current, Quad { rot, wedge, turn, eye, ..mark_quad(box_rect, Mark::Check, ink, (run_rect.w.0 * gogo_ui::draw::CHECK_MARK_LINE_SHARE).max(1.0)) });
                            }
                        }
                    }
                    // As a plain text's letters, each tinted by its format.
                    for g in &glyphs {
                        let glyph_rect: [f32; 4] = [g.x.0, g.y.0, g.w.0, g.h.0];
                        if self.cull && Self::quad_is_outside(&glyph_rect, &rot, &eye, current, screen) {
                            self.culled += 1;
                            continue;
                        }
                        let Some((tex, kind, tint)) = self.glyph_source(device, text, g, rich.format(g.format).color_in(*color).to_f32()) else { continue };
                        if current_tex != tex || current_pixel {
                            self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                            current_tex = tex;
                            current_pixel = false;
                        }
                        self.quads.push(Quad { rect: glyph_rect, color: tint, border_color: [0.0; 4], params: [0.0, 0.0, kind, 0.0], uv: g.uv, rot, wedge, turn, eye });
                    }
                    // Over the letters: each line through them
                    // (`~~words~~`), in its format's color.
                    for run_rect in run_rects.iter().filter(|run_rect| run_rect.kind == RunRectKind::Strikethrough) {
                        let fill = rich.format(run_rect.format).color_in(*color);
                        self.push_quad(current, Quad { rect: [run_rect.x.0, run_rect.y.0, run_rect.w.0, run_rect.h.0], color: fill.to_f32(), border_color: [0.0; 4], params: [0.0, 0.0, KIND_RECT, 0.0], uv: NO_UV, rot, wedge, turn, eye });
                    }
                }
                Draw::TextStretch { rect, text: text_id, key, color, font, flip } => {
                    let r = px(rect);
                    if self.cull && Self::quad_is_outside(&r, &rot, &eye, current, screen) {
                        self.culled += 1;
                        continue;
                    }
                    let s = gogo_ui::locale::display(page, locale, *text_id, *key);
                    let font_key = if *font == NO_STR { None } else { Some(page.str(*font)) };
                    let size_px: Px = Px(r[2].max(r[3])).clamp(Px(8.0), STRETCH_RASTER_MAX_PX);
                    if let Some((g, (tex, kind, tint))) = text.glyph(s, size_px, font_key).and_then(|g| Some((g, self.glyph_source(device, text, &g, color.to_f32())?))) {
                        if current_tex != tex || current_pixel {
                            self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                            current_tex = tex;
                            current_pixel = false;
                        }
                        // The ink box IS the quad; a flip swaps the uv ends.
                        let (u0, u1) = if flip.0 { (g.uv[2], g.uv[0]) } else { (g.uv[0], g.uv[2]) };
                        let (v0, v1) = if flip.1 { (g.uv[3], g.uv[1]) } else { (g.uv[1], g.uv[3]) };
                        self.push_quad(current, Quad { rect: r, color: tint, border_color: [0.0; 4], params: [0.0, 0.0, kind, 0.0], uv: [u0, v0, u1, v1], rot, wedge, turn, eye });
                    }
                }
                Draw::Selection { rect, text: text_id, key, font_size, font, lo, hi, is_line, color } => {
                    // The highlight between the two shaped prefixes —
                    // measured here because glyph positions live here.
                    let s = gogo_ui::locale::display(page, locale, *text_id, *key);
                    let font_key = if *font == NO_STR { None } else { Some(page.str(*font)) };
                    let r = px(rect);
                    let size: TextPx = TextPx::from_epx(*font_size, px_per_epx);
                    let byte = |i: u32| s.char_indices().nth(i as usize).map(|(b, _)| b).unwrap_or(s.len());
                    let xlo: f32 = text.measure(&s[..byte(*lo)], size, None, font_key).w.0;
                    let xhi: f32 = text.measure(&s[..byte(*hi)], size, None, font_key).w.0;
                    let h: f32 = size.font_size.0 * 1.2;
                    let y = r[1] + (r[3] - h) / 2.0;
                    let thin: f32 = to_px(Epx(1.0)).round().max(1.0);
                    let (y, h): (f32, f32) = if *is_line { ((y + h - thin).round(), thin) } else { (y, h) };
                    self.push_quad(current, Quad { rect: [r[0] + xlo, y, (xhi - xlo).max(0.0), h], color: color.to_f32(), border_color: [0.0; 4], params: [0.0, 0.0, KIND_RECT, 0.0], uv: NO_UV, rot, wedge, turn, eye });
                }
                Draw::SelHandles { rect, text: text_id, key, font_size, font, lo, hi, color } => {
                    // The grab circles below the selection's ends —
                    // measured here like the highlight (glyph positions
                    // live here); the input machine grab-checks the
                    // same `sel_handle_rect` in epx.
                    let s = gogo_ui::locale::display(page, locale, *text_id, *key);
                    let font_key = if *font == NO_STR { None } else { Some(page.str(*font)) };
                    let r = px(rect);
                    let size: TextPx = TextPx::from_epx(*font_size, px_per_epx);
                    let byte = |i: u32| s.char_indices().nth(i as usize).map(|(b, _)| b).unwrap_or(s.len());
                    let xlo: f32 = text.measure(&s[..byte(*lo)], size, None, font_key).w.0;
                    let xhi: f32 = text.measure(&s[..byte(*hi)], size, None, font_key).w.0;
                    let color = color.to_f32();
                    for x in [r[0] + xlo, r[0] + xhi] {
                        let handle: RectPx = gogo_ui::input::sel_handle_rect_px(Px(r[1] + r[3]), Px(x), gogo_ui::input::SEL_HANDLE_EPX * px_per_epx);
                        self.push_quad(current, Quad { rect: [handle.x.0, handle.y.0, handle.w.0, handle.h.0], color, border_color: [0.0; 4], params: [0.0, 0.0, KIND_CIRCLE, 0.0], uv: NO_UV, rot, wedge, turn, eye });
                    }
                }
                Draw::Caret { rect, text: text_id, key, font_size, font, index, color } => {
                    // A thin solid bar after the shaped prefix — shaping
                    // happens here because glyph positions live here.
                    let s = gogo_ui::locale::display(page, locale, *text_id, *key);
                    let font_key = if *font == NO_STR { None } else { Some(page.str(*font)) };
                    let r = px(rect);
                    let size: TextPx = TextPx::from_epx(*font_size, px_per_epx);
                    let byte = s.char_indices().nth(*index as usize).map(|(b, _)| b).unwrap_or(s.len());
                    let pw: f32 = text.measure(&s[..byte], size, None, font_key).w.0;
                    let h: f32 = size.font_size.0 * 1.2;
                    let x = r[0] + pw;
                    let y = r[1] + (r[3] - h) / 2.0;
                    self.push_quad(current, Quad { rect: [x, y, to_px(Epx(1.5)).max(1.0), h], color: color.to_f32(), border_color: [0.0; 4], params: [0.0, 0.0, KIND_RECT, 0.0], uv: NO_UV, rot, wedge, turn, eye });
                }
                Draw::GpuSurface { rect, surface, alpha, brightness } => {
                    // The file's line alone says `depth=true`, so the
                    // page knows it.
                    let has_depth: bool = page.is_depth_surface(*surface);
                    debug_assert!(!has_depth || self.depth_format.is_some(), "Surface `{}` says `depth=true`, and this renderer was made for a pass with no depth buffer: hand `UiRenderer::new` the depth format when the build's `HAS_DEPTH_SURFACE` is true, and give the pass a depth buffer of that format", page.str(page.nodes[*surface].name));
                    let r = px_box(rect);
                    // A viewport is an upright rectangle that shows the
                    // code's drawing as the code made it. A Surface that
                    // is turned, cut by a wedge, faded or darkened is
                    // drawn into its own texture before the pass, and
                    // shown here as a picture, which takes all of those.
                    let is_by_picture: bool = self.are_surfaces_by_picture || rot != NO_ROT || eye[2] > 0.0 || wedge != NO_WEDGE || *alpha < 1.0 || *brightness != 1.0;
                    if is_by_picture {
                        let size: [f32; 2] = [r[2].ceil(), r[3].ceil()];
                        let is_texture_legal: bool = size[0] >= 1.0 && size[1] >= 1.0 && size[0] <= self.max_viewport_px && size[1] <= self.max_viewport_px;
                        if !is_texture_legal || (self.cull && Self::quad_is_outside(&r, &rot, &eye, current, screen)) {
                            continue;
                        }
                        let picture: usize = self.surface_picture(device, page, *surface, [size[0] as u32, size[1] as u32], has_depth, px_per_epx);
                        let (tex, width, height): (TexId, f32, f32) = (self.surface_pictures[picture].slot, self.surface_pictures[picture].width as f32, self.surface_pictures[picture].height as f32);
                        if current_tex != tex || current_pixel {
                            self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                            current_tex = tex;
                            current_pixel = false;
                        }
                        // The part of the texture the code drew in: the
                        // texture is larger (`SURFACE_PICTURE_STEP_PX`).
                        let uv: [f32; 4] = [0.0, 0.0, size[0] / width, size[1] / height];
                        self.push_quad(current, Quad { rect: [r[0], r[1], size[0], size[1]], color: [*brightness, *brightness, *brightness, *alpha], border_color: [0.0; 4], params: [0.0, 0.0, KIND_IMAGE, IMAGE_IS_PREMULTIPLIED], uv, rot, wedge, turn, eye });
                        // A batch of its own: `record` leaves out the
                        // picture of a Surface whose code drew nothing,
                        // and a box in the same batch would be left out
                        // with it.
                        self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                        current_tex = ATLAS;
                        continue;
                    }
                    // The program's own draw calls run here, between what
                    // was drawn before and what comes after: a batch of
                    // no quads marks the place.
                    self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                    let (clip_left, clip_top, clip_right, clip_bottom): (f32, f32, f32, f32) = match current {
                        Some(clip) => (clip[0] as f32, clip[1] as f32, (clip[0] + clip[2]) as f32, (clip[1] + clip[3]) as f32),
                        None => (0.0, 0.0, screen.w as f32, screen.h as f32),
                    };
                    let left: f32 = r[0].max(clip_left).max(0.0).floor();
                    let top: f32 = r[1].max(clip_top).max(0.0).floor();
                    let right: f32 = (r[0] + r[2]).min(clip_right).min(screen.w as f32).ceil();
                    let bottom: f32 = (r[1] + r[3]).min(clip_bottom).min(screen.h as f32).ceil();
                    let is_viewport_legal: bool = r[2] <= self.max_viewport_px && r[3] <= self.max_viewport_px;
                    if right > left && bottom > top && is_viewport_legal {
                        self.gpu_places.push(GpuPlace { content: None, place: SurfacePlace { page: page as *const Page as usize, surface: *surface, rect_px: RectPx::new(r[0], r[1], r[2], r[3]), visible_px: [left as u32, top as u32, (right - left) as u32, (bottom - top) as u32], px_per_epx, target_format: self.target_format, depth_format: self.depth_format, has_depth: has_depth && self.depth_format.is_some() } });
                        self.batches.push(Batch { first: batch_first, count: 0, scissor: current, tex: ATLAS, pixel: false, plain: false, turned_clip: false, gpu_surface: Some((self.gpu_places.len() - 1) as u32) });
                    }
                }
                Draw::Image { rect, image, tint, fit, .. } if text.has_outlines(*image) => {
                    // A picture made of outlines: its pixels are made at
                    // the size shown, into the color atlas, and drawn as
                    // an emoji is (`TextEngine::outline_quad`). One that
                    // plays has a texture of its own, drawn anew when
                    // its time moves.
                    let r = px_box(rect);
                    if self.cull && Self::quad_is_outside(&r, &rot, &eye, current, screen) {
                        self.culled += 1;
                        continue;
                    }
                    let Some(size) = text.outlines_size(*image) else { continue };
                    let (whole, shown) = fit.place_px(rect, size, px_per_epx.0);
                    // The command right before an Image may say more of
                    // its picture (`Draw::PictureLook`).
                    let look: gogo_ui::PictureLook = match i.checked_sub(2).map(|before| &draws[before]) {
                        Some(Draw::PictureLook { look }) => *look,
                        _ => gogo_ui::PictureLook::AT_REST,
                    };
                    // And what the page gives the picture's parts
                    // (`Draw::PicturePart`), which come before the look.
                    // The room for them is made only for an Image that
                    // has some: most have none.
                    let has_look: bool = matches!(i.checked_sub(2).map(|before| &draws[before]), Some(Draw::PictureLook { .. }));
                    let before_look: Option<usize> = i.checked_sub(if has_look { 3 } else { 2 });
                    let mut room: [gogo_ui::outlines::motion::PartGiven<'_>; gogo_ui::MAX_PICTURE_PART_WORDS];
                    let given: &[gogo_ui::outlines::motion::PartGiven<'_>] = match before_look.map(|before| &draws[before]) {
                        Some(Draw::PicturePart { .. }) => {
                            room = [gogo_ui::outlines::motion::PartGiven { id: "", word: gogo_ui::outlines::motion::PartWord::Opacity, value: 0.0 }; gogo_ui::MAX_PICTURE_PART_WORDS];
                            gogo_ui::picture_parts(page, draws, i - 1, &mut room)
                        }
                        _ => &[],
                    };
                    let Some(glyph) = text.outline_quad(*image, whole, look, given) else { continue };
                    let Some((tex, _, _)) = self.glyph_source(device, text, &glyph, [1.0; 4]) else { continue };
                    if current_tex != tex || current_pixel {
                        self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                        current_tex = tex;
                        current_pixel = false;
                    }
                    let (rect, uv) = glyph.shown_part(shown);
                    // A picture with a color of its own drew that color
                    // into its pixels: only the fade is left to apply.
                    let fade: [f32; 4] = if look.current_color.is_some() { [1.0, 1.0, 1.0, tint.to_f32()[3]] } else { tint.to_f32() };
                    self.push_quad(current, Quad { rect, color: fade, border_color: [0.0; 4], params: [0.0, 0.0, KIND_IMAGE, 0.0], uv, rot, wedge, turn, eye });
                }
                Draw::Image { rect, image, tint, fit, window, sampling } => {
                    let Some(tex) = self.slot(*image) else {
                        self.skipped += 1;
                        continue;
                    };
                    // Judged on the Image's rect BEFORE the batch turns to
                    // its texture (every fit draws inside the rect).
                    // Needed because on a long list of pictures each
                    // texture is a draw call of its own, and the ones
                    // scrolled out were a third of a frame's CPU on a
                    // phone of 2014.
                    if self.cull && Self::quad_is_outside(&px_box(rect), &rot, &eye, current, screen) {
                        self.culled += 1;
                        continue;
                    }
                    let pixel: bool = *sampling == Sampling::Pixel;
                    if current_tex != tex || current_pixel != pixel {
                        self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                        current_tex = tex;
                        current_pixel = pixel;
                    }
                    let t = &self.textures[tex as usize];
                    let r = px_box(rect);
                    let (tw, th) = (t.width as f32, t.height as f32);
                    // The window is the picture the fit maps (the whole
                    // texture when unset); its uv corners are the
                    // window's fraction of the texture.
                    let [wx, wy, ww, wh] = window.unwrap_or([0.0, 0.0, tw, th]);
                    // Contain letterboxes the bitmap into the rect; cover
                    // fills the rect and crops the bitmap's overflow
                    // (centered); distort stretches it to the rect.
                    let (whole, uv) = fit.place_px(rect, [ww, wh], px_per_epx.0);
                    let fitted: [f32; 4] = if *fit == Fit::Cover { r } else { whole };
                    let uv = [(wx + uv[0] * ww) / tw, (wy + uv[1] * wh) / th, (wx + uv[2] * ww) / tw, (wy + uv[3] * wh) / th];
                    let multiplied: f32 = if t.is_premultiplied { IMAGE_IS_PREMULTIPLIED } else { 0.0 };
                    self.push_quad(current, Quad { rect: fitted, color: tint.to_f32(), border_color: [0.0; 4], params: [0.0, 0.0, KIND_IMAGE, multiplied], uv, rot, wedge, turn, eye });
                }
                Draw::ClipPush(rect) if turned_clip_depth > 0 && rot == NO_ROT => {
                    // Inside a 3D turn that turns its clips: the clip's
                    // box as laid out goes into the mask slot, which the
                    // quad's own turn carries along. The scissor stays.
                    self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                    let mut own = TurnedClip { rect: px_box(rect), rot: NO_ROT };
                    if let Some(outer) = turned.iter().rev().flatten().next().filter(|outer: &&TurnedClip| outer.rot == NO_ROT) {
                        own = own.within(outer);
                    }
                    turned.push(Some(own));
                    self.has_turned_clip = true;
                    clips.push(current.unwrap_or([0, 0, screen.w, screen.h]));
                    clip_mask = Self::turned_clip_mask(&turned, rot);
                    if wedges.is_empty() {
                        wedge = clip_mask;
                    }
                }
                Draw::ClipPush(rect) => {
                    self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                    let r = px_box(rect);
                    // A clip inside a turn is turned with it
                    // (`TurnedClip`): the scissor takes the box around
                    // it. Sin 0 with cos 1 is no turn.
                    let mut bounds: [f32; 4] = [r[0], r[1], r[0] + r[2], r[1] + r[3]];
                    if rot[0] != 0.0 || rot[1] < 0.0 {
                        let mut own = TurnedClip { rect: r, rot };
                        if let Some(outer) = turned.iter().rev().flatten().next().filter(|outer: &&TurnedClip| outer.rot == rot) {
                            own = own.within(outer);
                        }
                        bounds = own.bounds();
                        turned.push(Some(own));
                        self.has_turned_clip = true;
                    } else {
                        turned.push(None);
                    }
                    clip_mask = Self::turned_clip_mask(&turned, rot);
                    if wedges.is_empty() {
                        wedge = clip_mask;
                    }
                    let x = bounds[0].max(0.0).floor() as u32;
                    let y = bounds[1].max(0.0).floor() as u32;
                    let right = bounds[2].min(screen.w as f32).ceil() as u32;
                    let bottom = bounds[3].min(screen.h as f32).ceil() as u32;
                    let mut clip = [x, y, right.saturating_sub(x), bottom.saturating_sub(y)];
                    if let Some(outer) = current {
                        let x2 = clip[0].max(outer[0]);
                        let y2 = clip[1].max(outer[1]);
                        let r2 = (clip[0] + clip[2]).min(outer[0] + outer[2]);
                        let b2 = (clip[1] + clip[3]).min(outer[1] + outer[3]);
                        clip = [x2, y2, r2.saturating_sub(x2), b2.saturating_sub(y2)];
                    }
                    clips.push(clip);
                    current = Some(clip);
                    if is_frame_clip {
                        list_frame = current;
                    }
                }
                Draw::ClipPop => {
                    self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                    clips.pop();
                    turned.pop();
                    current = clips.last().copied();
                    clip_mask = Self::turned_clip_mask(&turned, rot);
                    if wedges.is_empty() {
                        wedge = clip_mask;
                    }
                }
                Draw::RotatePush { angle, cx, cy } => {
                    let (sin, cos) = angle.to_radians().sin_cos();
                    rots.push([sin, cos, to_px(*cx), to_px(*cy)]);
                    rot = *rots.last().unwrap();
                    clip_mask = Self::turned_clip_mask(&turned, rot);
                    if wedges.is_empty() {
                        wedge = clip_mask;
                    }
                }
                Draw::WedgePush { cx, cy, from, span } => {
                    // The mask discards fragments outside the wedge; a
                    // nested wedge keeps only the innermost (the page
                    // never nests them today).
                    wedges.push([to_px(*cx), to_px(*cy), from.to_radians(), span.max(0.0).to_radians()]);
                    wedge = *wedges.last().unwrap();
                }
                Draw::WedgePop => {
                    wedges.pop();
                    wedge = wedges.last().copied().unwrap_or(clip_mask);
                }
                Draw::RotatePop => {
                    rots.pop();
                    rot = rots.last().copied().unwrap_or(NO_ROT);
                    clip_mask = Self::turned_clip_mask(&turned, rot);
                    if wedges.is_empty() {
                        wedge = clip_mask;
                    }
                }
                Draw::TurnPush { rotate_x, rotate_y, hinge_x, hinge_y, eye_x, eye_y, focal, is_clip_turned } => {
                    // A nested turn keeps only the innermost (the page
                    // never nests them today).
                    let (sin, cos) = rotate_y.to_radians().sin_cos();
                    turns.push(([sin, cos, to_px(*hinge_x), to_px(*hinge_y)], [to_px(*eye_x), to_px(*eye_y), to_px(*focal), rotate_x.to_radians()], *is_clip_turned));
                    (turn, eye) = (turns.last().unwrap().0, turns.last().unwrap().1);
                    if *is_clip_turned {
                        // What cut the node at rest turns with it: the
                        // scissor's box goes into each quad's mask slot
                        // (`TurnedClip`), and the scissor lets through
                        // the list's frame, else the whole screen. The
                        // frame does not turn: it is the window's edge
                        // for the list, the sides of the box its page
                        // is in.
                        self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                        let outer: Option<TurnedClip> = current.filter(|c: &[u32; 4]| Some(*c) != list_frame).map(|c: [u32; 4]| TurnedClip { rect: [c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32], rot: NO_ROT });
                        self.has_turned_clip |= outer.is_some();
                        turned.push(outer);
                        let whole: [u32; 4] = list_frame.unwrap_or([0, 0, screen.w, screen.h]);
                        clips.push(whole);
                        current = Some(whole);
                        turned_clip_depth += 1;
                        clip_mask = Self::turned_clip_mask(&turned, rot);
                        if wedges.is_empty() {
                            wedge = clip_mask;
                        }
                    }
                }
                Draw::TurnPop => {
                    if turns.pop().is_some_and(|(_, _, is_clip_turned)| is_clip_turned) {
                        self.close_batch(&mut batch_first, current, current_tex, current_pixel);
                        clips.pop();
                        turned.pop();
                        current = clips.last().copied();
                        turned_clip_depth -= 1;
                        clip_mask = Self::turned_clip_mask(&turned, rot);
                        if wedges.is_empty() {
                            wedge = clip_mask;
                        }
                    }
                    (turn, eye) = turns.last().map_or((NO_TURN, NO_EYE), |kept| (kept.0, kept.1));
                }
            }
        }
        match mark.take() {
            Some((surface, dx, dy, alpha)) => {
                resume = i;
                surface_draws.clear();
                surface_draws.extend(page.surface_commands(surface).iter().map(|command| command.posed(dx, dy, alpha)));
                is_in_surface = true;
                i = 0;
            }
            None if is_in_surface => {
                is_in_surface = false;
                i = resume;
            }
            None => break,
        }
        }
        });
        self.close_batch(&mut batch_first, current, current_tex, current_pixel);
        self.leave_out_hidden();
        self.surface_draws = surface_draws;
        self.clips = clips;
        self.rots = rots;
        self.wedges = wedges;
        self.turns = turns;
        self.turned_clips = turned;
        self.glyphs = glyphs;
        self.run_rects = run_rects;
        self.cut_text = cut;
        if let Some(timings) = self.timings.as_mut() {
            timings.text_shaped(text_secs);
        }
    }

    /// Adds `q` to this frame's quads unless it lies outside `clip`
    /// (`quad_is_outside`). Every plain quad of `prepare_pass` comes
    /// through here; text, images and gradients ask the same rule
    /// themselves, before the work a quad that shows needs.
    ///
    /// Needed so the rule is spelled once: a new kind of command that
    /// pushed its quad straight onto the list would be drawn off screen
    /// again.
    fn push_quad(&mut self, clip: Option<[u32; 4]>, q: Quad) {
        if self.cull && Self::quad_is_outside(&q.rect, &q.rot, &q.eye, clip, self.screen) {
            self.culled += 1;
            return;
        }
        if q.rect[2] * q.rect[3] >= self.big_quad_px && self.big_quads.len() < MOST_BIG_QUADS {
            self.note_big_quad(clip, &q);
        }
        self.quads.push(q);
    }

    /// Adds `q`, the next quad of the frame, to `big_quads`, unless it is
    /// turned or swung: such a quad is not where its rect says.
    fn note_big_quad(&mut self, clip: Option<[u32; 4]>, q: &Quad) {
        if q.rot != NO_ROT || q.eye[2] > 0.0 {
            return;
        }
        let whole: AreaPx = [0, 0, self.screen.w, self.screen.h];
        let shown: AreaPx = clip.map_or(whole, |clip| shared(clip, whole));
        let is_square: bool = q.params[2] == KIND_RECT && q.params[0] == 0.0;
        let is_opaque: bool = q.color[3] >= 1.0 && (q.params[1] == 0.0 || q.border_color[3] >= 1.0);
        self.big_quads.push(BigQuad {
            quad: self.quads.len() as u32,
            touched: shared(px_touched_by(q.rect), shown),
            hides: if is_square && is_opaque && q.wedge == NO_WEDGE { shared(px_wholly_in(q.rect), shown) } else { [0; 4] },
        });
    }

    /// Cuts this frame's batches so that no big box is painted where an
    /// opaque one drawn later hides it (`pieces_left`): each piece that
    /// shows is the same quad again under a smaller scissor.
    ///
    /// Needed because a repaint's time on the GPU is the pixels painted,
    /// and backgrounds lie on each other: without it a chat in Storvald
    /// paints its window 3.2 times a frame.
    ///
    /// Gotcha: a small box, a letter and a picture made by a text stay as
    /// they are, hidden or not.
    ///
    /// The scissor, not a smaller quad: every pixel keeps its place in the
    /// box, so gradients, borders and smoothed edges are the same.
    fn leave_out_hidden(&mut self) {
        self.cut_quads.clear();
        for at in 0..self.big_quads.len() {
            if let Some(left) = pieces_left(&self.big_quads, at, self.big_quad_px as u64) {
                self.cut_quads.push((self.big_quads[at].quad, left));
            }
        }
        if self.cut_quads.is_empty() {
            return;
        }
        std::mem::swap(&mut self.batches, &mut self.whole_batches);
        self.batches.clear();
        let mut cuts = self.cut_quads.iter().peekable();
        for batch in &self.whole_batches {
            let end: u32 = batch.first + batch.count;
            let mut first: u32 = batch.first;
            while let Some((quad, left)) = cuts.next_if(|(quad, _)| *quad < end) {
                if *quad > first {
                    self.batches.push(Batch { first, count: *quad - first, ..*batch });
                }
                self.batches.extend(left.areas().iter().map(|piece| Batch { first: *quad, count: 1, scissor: Some(*piece), ..*batch }));
                first = *quad + 1;
            }
            // A Surface's place has no quads.
            if first < end || batch.gpu_surface.is_some() {
                self.batches.push(Batch { first, count: end - first, ..*batch });
            }
        }
    }

    /// Whether a quad at `rect` (device px) can show no pixel: it shares
    /// no area with `clip` - the scissor it would be drawn under, the
    /// whole screen when there is none. A clip of no area hides every
    /// quad under it.
    ///
    /// Needed because the GPU throws such a quad away only AFTER the CPU
    /// paid for it: its bytes in the quad upload and, for a picture with a
    /// texture of its own, a draw call. A list many screens long sends
    /// all of itself every frame: on a OnePlus One the scrolled-out
    /// pictures of a long list were a third of the frame's CPU.
    ///
    /// A TURNED or SWUNG quad is never outside: its rect is where it was
    /// laid out, not where the vertex stage puts it. A rect with a NaN in
    /// it is never outside either (every comparison with it is false).
    fn quad_is_outside(rect: &[f32; 4], rot: &[f32; 4], eye: &[f32; 4], clip: Option<[u32; 4]>, screen: WholeSizePx) -> bool {
        if *rot != NO_ROT || eye[2] > 0.0 {
            return false;
        }
        let [x, y, w, h] = match clip {
            Some(c) => [c[0] as f32, c[1] as f32, c[2] as f32, c[3] as f32],
            None => [0.0, 0.0, screen.w as f32, screen.h as f32],
        };
        let (right, bottom) = ((x + w).min(screen.w as f32), (y + h).min(screen.h as f32));
        rect[0] >= right || rect[0] + rect[2] <= x || rect[1] >= bottom || rect[1] + rect[3] <= y
    }

    /// The rows of the screen a quad can show in, top and bottom in
    /// device px: those of `clip`, the scissor it would be drawn under,
    /// or the whole screen's when there is none.
    ///
    /// Needed to ask the text engine for the lines of a text that show
    /// (`gogo_text::TextEngine::shape_visible_into`), by the rule
    /// `quad_is_outside` drops a glyph's quad by.
    ///
    /// Returns `None` when no rows can be told: `cull` is off, or the
    /// quad is turned or swung, so it is not drawn where it was laid
    /// out.
    fn rows_in_view(cull: bool, rot: &[f32; 4], eye: &[f32; 4], clip: Option<[u32; 4]>, screen: WholeSizePx) -> Option<(f32, f32)> {
        if !cull || *rot != NO_ROT || eye[2] > 0.0 {
            return None;
        }
        Some(match clip {
            Some(c) => (c[1] as f32, ((c[1] + c[3]) as f32).min(screen.h as f32)),
            None => (0.0, screen.h as f32),
        })
    }

    fn close_batch(&mut self, first: &mut u32, scissor: Option<[u32; 4]>, tex: TexId, pixel: bool) {
        let end = self.quads.len() as u32;
        if end > *first {
            self.push_batch_split_by_plain(*first, end, scissor, tex, pixel);
        }
        *first = end;
    }

    /// Whether `debug_set_no_ui` keeps `d`: an image of an externally-owned
    /// texture, a Surface, or a clip / rotate / wedge / swing push or pop — the state
    /// such an image is drawn under. A skipped Gradient's stops fall to the
    /// stray-stop arm, which draws nothing.
    fn drawn_without_ui(&self, d: &Draw) -> bool {
        match d {
            Draw::Image { image, .. } => self.externals.iter().any(|e| e.key == *image),
            Draw::ClipPush(_) | Draw::ClipPop | Draw::RotatePush { .. } | Draw::RotatePop | Draw::WedgePush { .. } | Draw::WedgePop | Draw::TurnPush { .. } | Draw::TurnPop => true,
            // The program's code draws a Surface, not gogo.
            Draw::Surface { .. } | Draw::GpuSurface { .. } => true,
            _ => false,
        }
    }

    /// Whether `fs_plain` draws `q` exactly as `fs_main` does: an image, a
    /// glyph, or a rect without a border (square or rounded corners),
    /// outside any wedge mask.
    ///
    /// WARNING: it does not look for a turned clip's mask
    /// (`quad_is_under_turned_clip`); `push_batch_split_by_plain` asks
    /// that first, in a frame that has such a clip.
    ///
    /// Needed because `fs_plain` has no code for a border, a circle, a
    /// gradient, an arc, per-corner radii or a wedge mask: such a quad sent
    /// to it would draw as a flat rect.
    ///
    /// `debug_render_through_fs_main` lets a test hold the two shaders to
    /// the same pixels for the quads this admits.
    fn quad_is_plain(q: &Quad) -> bool {
        let kind: f32 = q.params[2];
        let borderless_rect: bool = kind == KIND_RECT && q.params[1] == 0.0;
        // `fs_plain` reads a picture's colors as not multiplied by alpha.
        let plain_image: bool = kind == KIND_IMAGE && q.params[3] != IMAGE_IS_PREMULTIPLIED;
        q.wedge[3] < 0.0 && (plain_image || kind == KIND_GLYPH || borderless_rect)
    }

    /// Whether `q` carries a turned clip in its mask slot
    /// (`TurnedClip::mask`): only a `PipelinePair`'s `turned_clip`
    /// pipeline cuts it.
    fn quad_is_under_turned_clip(q: &Quad) -> bool {
        q.wedge[3] <= TURNED_CLIP_MASK_W
    }

    /// The mask a quad turned by `rot` gets from the clips pushed so
    /// far (`turned`): the innermost turned clip's, when that clip was
    /// pushed under the same turn; `NO_WEDGE` otherwise.
    fn turned_clip_mask(turned: &[Option<TurnedClip>], rot: [f32; 4]) -> [f32; 4] {
        match turned.iter().rev().flatten().next() {
            Some(clip) if clip.rot == rot => clip.mask(),
            _ => NO_WEDGE,
        }
    }

    /// Notes, per quad class, the quads of this frame and the share of the
    /// screen their rects cover (overlaps count twice; clips are ignored) —
    /// once per screen: only when a class's quad count changed. The host
    /// takes the line with `debug_take_quad_classes`.
    ///
    /// Needed to see WHERE a screen's pixels are before moving a kind of
    /// quad between `fs_main` and `fs_plain`.
    fn note_quad_classes(&mut self) {
        let mut counts: [u32; 8] = [0; 8];
        let mut areas: [f32; 8] = [0.0; 8];
        let (sw, sh) = (self.screen.w as f32, self.screen.h as f32);
        for q in &self.quads {
            let kind: f32 = q.params[2];
            let class: usize = if kind == KIND_IMAGE {
                0
            } else if kind == KIND_GLYPH {
                1
            } else if kind == KIND_RECT && q.params[1] == 0.0 {
                if q.params[0] == 0.0 { 2 } else { 3 }
            } else if kind == KIND_RECT || kind == KIND_RECT4 {
                4
            } else if kind == KIND_CIRCLE {
                5
            } else if kind == KIND_ARC {
                7
            } else {
                6
            };
            let w: f32 = (q.rect[0] + q.rect[2]).min(sw) - q.rect[0].max(0.0);
            let h: f32 = (q.rect[1] + q.rect[3]).min(sh) - q.rect[1].max(0.0);
            counts[class] += 1;
            areas[class] += w.max(0.0) * h.max(0.0);
        }
        if counts == self.classes_logged {
            return;
        }
        self.classes_logged = counts;
        let line: Vec<String> = (0..8).filter(|&c| counts[c] > 0).map(|c| format!("{} {} quads {:.1} %", QUAD_CLASSES[c], counts[c], 100.0 * areas[c] / (sw * sh))).collect();
        self.classes_line = Some(line.join("; "));
    }

    /// One batch per run of quads of one pipeline (plain, under a turned
    /// clip, or neither) in `first..end`, in draw order, so each run
    /// takes its own pipeline of a `PipelinePair`.
    fn push_batch_split_by_plain(&mut self, first: u32, end: u32, scissor: Option<[u32; 4]>, tex: TexId, pixel: bool) {
        // (plain, under a turned clip). A frame with no turned clip so
        // far asks each quad the one question it was asked before there
        // were such clips.
        let has_turned_clip: bool = self.has_turned_clip;
        let pipeline_of = |q: &Quad| -> (bool, bool) {
            let is_turned: bool = has_turned_clip && Self::quad_is_under_turned_clip(q);
            (!is_turned && Self::quad_is_plain(q), is_turned)
        };
        let mut run_first: u32 = first;
        let mut run: (bool, bool) = pipeline_of(&self.quads[first as usize]);
        for i in first + 1..=end {
            let next: (bool, bool) = if i < end { pipeline_of(&self.quads[i as usize]) } else { run };
            if i == end || next != run {
                self.batches.push(Batch { first: run_first, count: i - run_first, scissor, tex, pixel, plain: run.0, turned_clip: run.1, gpu_surface: None });
                run_first = i;
                run = next;
            }
        }
    }

    /// Records the quads into `pass` (the caller owns the pass). For a
    /// host none of whose pages has a `Surface draw=gpu`.
    ///
    /// WARNING: a debug build stops when the frame has a `draw=gpu`
    /// Surface: nothing would draw it. `render_with` draws those.
    pub fn render(&mut self, pass: &mut wgpu::RenderPass<'_>) {
        debug_assert!(self.gpu_places.is_empty() && self.surface_pictures.is_empty(), "this frame has {} `Surface draw=gpu`, and `UiRenderer::render` draws none: call `render_with` and make the Surface's draw calls there", self.gpu_places.len() + self.surface_pictures.len());
        let calls: u32 = self.record(pass, &self.pipelines, false, None, None);
        self.draw_calls = calls;
    }

    /// `render`, with the program's own draw calls for each `Surface
    /// draw=gpu` of the frame: `draw_gpu` is called once for each, in
    /// paint order, at its place among the quads: over what the pages
    /// drew before it, under what comes after it. No pass of its own
    /// and no copy.
    ///
    /// Before each call the viewport is on the Surface's rectangle and
    /// the scissor on the part of it that shows (`SurfacePlace`). After
    /// it the renderer sets its own state again, so `draw_gpu` leaves
    /// the pass in any state it likes.
    ///
    /// A Surface that is turned, faded or darkened is shown by its
    /// picture: `render_surface_pictures` draws those, before this pass.
    pub fn render_with(&mut self, pass: &mut wgpu::RenderPass<'_>, draw_gpu: &mut GpuDraw<'_>) {
        debug_assert!(self.are_surface_pictures_drawn || self.surface_pictures.is_empty(), "this frame has {} `Surface draw=gpu` that is turned, faded or darkened, and nothing drew its picture: call `render_surface_pictures` after `prepare_pages`, before the pass", self.surface_pictures.len());
        let calls: u32 = self.record(pass, &self.pipelines, false, Some(draw_gpu), None);
        self.draw_calls = calls;
    }

    /// Asks `content_of`, once for each `Surface draw=gpu` the prepared frame
    /// shows, what the host's code draws there: the same id as in the frame
    /// before when it draws the same, and `None` when nobody knows.
    ///
    /// Needed because the renderer cannot see what the code draws: one it is told
    /// nothing of counts as changed in every frame. A Surface that stayed the same
    /// is not painted again (`fill_frame_cells`), nor drawn into its picture again
    /// (`render_surface_pictures`).
    ///
    /// Call it after `prepare_pages`, before the other two.
    pub fn ask_surface_contents(&mut self, content_of: &mut dyn FnMut(&SurfacePlace) -> Option<ContentId>) {
        for picture in &mut self.surface_pictures {
            picture.content = picture.place.as_ref().and_then(&mut *content_of);
        }
        for shown in &mut self.gpu_places {
            shown.content = content_of(&shown.place);
        }
    }

    /// What the frame last prepared shows, written into `cells`: a host
    /// that keeps it with the picture it paints the frame into asks
    /// `FrameCells::changed_since` which parts of that picture a later frame
    /// has to paint, and paints them with `render_parts`.
    ///
    /// Needed because the GPU's time for a frame goes by the pixels it
    /// paints, and a ring that turns is a few hundred of eight million.
    ///
    /// Gotcha: a `Surface draw=gpu` counts as changed in every frame, unless the
    /// host's code said that it stayed the same (`ask_surface_contents`).
    ///
    /// Call it after `prepare_pages`. Costs a look at every quad of the frame.
    pub fn fill_frame_cells(&self, cells: &mut FrameCells) {
        cells.begin(self.screen);
        let whole: AreaPx = [0, 0, self.screen.w, self.screen.h];
        // The boxes before `leave_out_hidden` cut them: where it cuts says
        // nothing of what shows.
        let batches: &[Batch] = if self.cut_quads.is_empty() { &self.batches } else { &self.whole_batches };
        for batch in batches {
            if let Some(index) = batch.gpu_surface {
                let GpuPlace { place, content } = &self.gpu_places[index as usize];
                let RectPx { x, y, w, h } = place.rect_px;
                let seen: [f32; 6] = [x.0, y.0, w.0, h.0, place.px_per_epx.0, f32::from(u8::from(place.has_depth))];
                cells.add_code(place.visible_px, mix(number_of(bytemuck::bytes_of(&seen)), content.unwrap_or_else(ContentId::next).number()));
                continue;
            }
            let clip: AreaPx = batch.scissor.map_or(whole, |clip| shared(clip, whole));
            if size_px(clip) == 0 {
                continue;
            }
            for quad in &self.quads[batch.first as usize..(batch.first + batch.count) as usize] {
                cells.add(Self::px_touched_by_quad(quad, whole), clip, self.drawn_by(quad, batch));
            }
        }
    }

    /// What decides the pixels of `quad`, one of `batch`'s, besides its clip.
    fn drawn_by(&self, quad: &Quad, batch: &Batch) -> Drawn {
        let kind: f32 = quad.params[2];
        let is_straight: bool = quad.rot == NO_ROT && quad.eye[2] <= 0.0 && quad.wedge == NO_WEDGE;
        if kind == KIND_RECT && is_straight && quad.params[0] == 0.0 && quad.params[1] == 0.0 {
            let [x, y, w, h] = quad.rect;
            return Drawn::Flat { edges: [x, y, x + w, y + h], color: number_of(bytemuck::bytes_of(&quad.color)), is_opaque: quad.color[3] >= 1.0 };
        }
        let number: u64 = number_of(bytemuck::bytes_of(quad));
        Drawn::Other(if kind == KIND_GLYPH || kind == KIND_IMAGE {
            let content: ContentId = self.textures[batch.tex as usize].content.unwrap_or_else(ContentId::next);
            mix(mix(number, content.number()), u64::from(batch.pixel))
        } else if kind == KIND_LINEAR || kind == KIND_RADIAL || kind == KIND_CONIC {
            // Its row of the table may have held another gradient before.
            mix(number, self.gradients.content_of(quad.uv[0]))
        } else {
            number
        })
    }

    /// Every pixel `quad` may touch, unclipped: all of `whole` for one in a 3D
    /// turn.
    fn px_touched_by_quad(quad: &Quad, whole: AreaPx) -> AreaPx {
        if quad.eye[2] > 0.0 {
            return whole;
        }
        let [x, y, w, h] = quad.rect;
        let [sin, cos, center_x, center_y] = quad.rot;
        if quad.rot == NO_ROT {
            return px_touched_by(quad.rect);
        }
        let corners: [[f32; 2]; 4] = [[x, y], [x + w, y], [x, y + h], [x + w, y + h]].map(|[x, y]| {
            let (x, y): (f32, f32) = (x - center_x, y - center_y);
            [center_x + x * cos - y * sin, center_y + x * sin + y * cos]
        });
        let least = |axis: usize| corners.iter().map(|corner| corner[axis]).fold(f32::INFINITY, f32::min);
        let most = |axis: usize| corners.iter().map(|corner| corner[axis]).fold(f32::NEG_INFINITY, f32::max);
        let (left, top): (f32, f32) = (least(0) - 1.0, least(1) - 1.0);
        px_touched_by([left, top, most(0) + 1.0 - left, most(1) + 1.0 - top])
    }

    /// `render`, for the pixels in `parts` alone (x, y, width, height in
    /// device pixels; none may overlap): the rest of the pass's picture stays
    /// as it is, so the pass begins with `LoadOp::Load`. WARNING: wgpu counts a
    /// window's own picture as new in every frame, and `Load` clears it. Begin
    /// with `LoadOp::DontCare` there, where the backend keeps the pixels.
    ///
    /// Needed to bring a picture that shows an earlier frame to this one
    /// (`fill_frame_cells`).
    ///
    /// Gotcha: a part is painted over what is there, not cleared first. Where
    /// the frame lets something through (`is_every_pixel_opaque`), the old
    /// picture shows: call `fill_parts` before.
    ///
    /// `draw_gpu` is what `render_with` takes. It is called once for each part
    /// that reaches into the Surface, with the scissor and
    /// `SurfacePlace::visible_px` on what both share, and the viewport on the whole
    /// Surface. The parts `FrameCells::changed_since` gives reach into a Surface
    /// once at most.
    ///
    /// WARNING: code that sets a scissor of its own stays inside `visible_px`, or
    /// it paints over a part that is not painted anew.
    pub fn render_parts(&mut self, pass: &mut wgpu::RenderPass<'_>, parts: &[[u32; 4]], draw_gpu: &mut GpuDraw<'_>) {
        debug_assert!(self.are_surface_pictures_drawn || self.surface_pictures.is_empty(), "this frame has {} `Surface draw=gpu` that is turned, faded or darkened, and nothing drew its picture: call `render_surface_pictures` after `prepare_pages`, before the pass", self.surface_pictures.len());
        let whole: AreaPx = [0, 0, self.screen.w, self.screen.h];
        let mut batch_touches: Vec<AreaPx> = std::mem::take(&mut self.batch_touches);
        batch_touches.clear();
        batch_touches.extend(self.batches.iter().map(|batch| {
            if let Some(index) = batch.gpu_surface {
                return self.gpu_places[index as usize].place.visible_px;
            }
            let quads: &[Quad] = &self.quads[batch.first as usize..(batch.first + batch.count) as usize];
            let touched: AreaPx = quads.iter().map(|quad| Self::px_touched_by_quad(quad, whole)).reduce(around).unwrap_or([0; 4]);
            batch.scissor.map_or(touched, |scissor| shared(touched, scissor))
        }));
        self.batch_touches = batch_touches;
        self.draw_calls = parts.iter().map(|part| self.record(pass, &self.pipelines, false, Some(&mut *draw_gpu), Some(shared(*part, whole)))).sum();
    }

    /// Fills `parts` with `color`, for `render_parts` to paint over: what a
    /// clear of the pass is for a whole frame.
    ///
    /// Needed where the frame lets something through (`is_every_pixel_opaque`),
    /// as a page does whose `Surface draw=gpu` fills the window. Without it the
    /// old picture shows there, and a clear is of all of the picture.
    ///
    /// Gotcha: for a target of 8 bits a channel, and a `color` with no
    /// transparency: the old picture shows through another.
    ///
    /// Allocates a buffer at the first call, and none after it.
    pub fn fill_parts(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pass: &mut wgpu::RenderPass<'_>, parts: &[[u32; 4]], color: wgpu::Color) {
        let size: [f32; 2] = [self.screen.w as f32, self.screen.h as f32];
        let (buffer, written) = self.parts_fill.get_or_insert_with(|| (Self::make_quad_buffer(device, 1), None));
        if *written != Some((color, size)) {
            *written = Some((color, size));
            queue.write_buffer(buffer, 0, bytemuck::bytes_of(&flat_quad([0.0, 0.0, size[0], size[1]], [color.r, color.g, color.b, color.a].map(|part| part as f32))));
        }
        let buffer: wgpu::Buffer = buffer.clone();
        self.begin_flat_quads(pass, &buffer);
        for &[x, y, w, h] in parts {
            pass.set_scissor_rect(x, y, w, h);
            pass.draw(0..6, 0..1);
        }
    }

    /// Readies `pass` to draw the quads in `buffer`, each in one color.
    fn begin_flat_quads(&self, pass: &mut wgpu::RenderPass<'_>, buffer: &wgpu::Buffer) {
        pass.set_pipeline(&self.pipelines.plain);
        pass.set_bind_group(0, &self.screen_bind, &[]);
        pass.set_bind_group(1, &self.textures[ATLAS as usize].bind_group, &[]);
        pass.set_bind_group(2, &self.gradients.bind_group, &[]);
        pass.set_vertex_buffer(0, buffer.slice(..));
    }

    /// Paints each of `flashes` over what `pass` shows, in one see-through
    /// color: x, y, width, height in device pixels, and how strong, 0 to 1.
    ///
    /// Needed by a host's debug view of what a frame painted anew. Call it
    /// after the frame, in its pass.
    ///
    /// Allocates a buffer in each call.
    pub fn debug_render_flashes(&self, device: &wgpu::Device, queue: &wgpu::Queue, pass: &mut wgpu::RenderPass<'_>, flashes: &[([u32; 4], f32)]) {
        if flashes.is_empty() {
            return;
        }
        let quads: Vec<Quad> = flashes.iter().map(|(area, strength)| flat_quad(area.map(|edge| edge as f32), [1.0, 0.0, 0.6, strength.clamp(0.0, 1.0)])).collect();
        let buffer: wgpu::Buffer = Self::make_quad_buffer(device, quads.len());
        queue.write_buffer(&buffer, 0, bytemuck::cast_slice(&quads));
        pass.set_scissor_rect(0, 0, self.screen.w, self.screen.h);
        self.begin_flat_quads(pass, &buffer);
        pass.draw(0..6, 0..quads.len() as u32);
    }

    /// For tests: `render` with EVERY batch through `fs_main`.
    ///
    /// Needed so that a test can hold `fs_plain` to `fs_main`'s pixels: it
    /// draws one frame both ways and compares.
    pub fn debug_render_through_fs_main(&mut self, pass: &mut wgpu::RenderPass<'_>) {
        let calls: u32 = self.record(pass, &self.pipelines, true, None, None);
        self.draw_calls = calls;
    }

    /// For tests: (plain batches, all batches) of the last `prepare`.
    pub fn debug_plain_batches(&self) -> (usize, usize) {
        (self.batches.iter().filter(|b| b.plain).count(), self.batches.len())
    }

    /// The prepared batches through `pipelines` (the screen's or a tile's):
    /// a plain batch through `plain`, the rest through `full` — or all of
    /// them through `full` when `full_only`. A `draw=gpu` Surface is
    /// drawn only with `draw_gpu` (the screen: the code's pipelines are
    /// made for its format; a tile skips them). With `part`, no pixel
    /// outside it is painted. Returns the draw calls made.
    fn record(&self, pass: &mut wgpu::RenderPass<'_>, pipelines: &PipelinePair, full_only: bool, mut draw_gpu: Option<&mut GpuDraw<'_>>, part: Option<AreaPx>) -> u32 {
        if self.batches.is_empty() {
            return 0;
        }
        let mut draw_calls: u32 = 0;
        let mut pipeline_set: PipelineOf = PipelineOf::Full;
        let bind = |pass: &mut wgpu::RenderPass<'_>| {
            pass.set_pipeline(&pipelines.full);
            pass.set_bind_group(0, &self.screen_bind, &[]);
            pass.set_bind_group(2, &self.gradients.bind_group, &[]);
            pass.set_vertex_buffer(0, self.quad_buffer.slice(..));
        };
        bind(pass);
        // True once the program's own draw calls ran in this pass: they
        // may have written depth.
        let mut has_code_drawn: bool = false;
        let whole: AreaPx = part.unwrap_or([0, 0, self.screen.w, self.screen.h]);
        for (at, b) in self.batches.iter().enumerate() {
            if part.is_some_and(|part| size_px(shared(self.batch_touches[at], part)) == 0) {
                continue;
            }
            if let Some(index) = b.gpu_surface {
                if let Some(draw_gpu) = draw_gpu.as_deref_mut() {
                    let mut place: SurfacePlace = self.gpu_places[index as usize].place;
                    place.visible_px = shared(place.visible_px, whole);
                    let [x, y, w, h] = place.visible_px;
                    pass.set_viewport(place.rect_px.x.0, place.rect_px.y.0, place.rect_px.w.0, place.rect_px.h.0, 0.0, 1.0);
                    pass.set_scissor_rect(x, y, w, h);
                    // The pass cleared its depth when it started, so the
                    // first code to draw finds it clear. Later code with
                    // `depth=true` gets its part of it cleared again: it
                    // must not see what other code left there.
                    if let (true, true, Some(depth_clear)) = (place.has_depth, has_code_drawn, &self.depth_clear) {
                        pass.set_pipeline(depth_clear);
                        pass.draw(0..3, 0..1);
                        draw_calls += 1;
                    }
                    has_code_drawn = true;
                    draw_gpu(&place, &mut SurfaceTarget(Target::Begun(&mut *pass)));
                    draw_calls += 1;
                    // The code left the pass in a state of its own: the
                    // whole target and this renderer's pipeline again.
                    pass.set_viewport(0.0, 0.0, self.screen.w as f32, self.screen.h as f32, 0.0, 1.0);
                    bind(pass);
                    pipeline_set = PipelineOf::Full;
                }
                continue;
            }
            let t = &self.textures[b.tex as usize];
            // The picture of a Surface whose code drew nothing this
            // frame.
            if t.is_blank {
                continue;
            }
            let [x, y, w, h]: AreaPx = match (b.scissor, part) {
                (Some(scissor), Some(part)) => shared(scissor, part),
                (Some(scissor), None) => scissor,
                (None, _) => whole,
            };
            if w == 0 || h == 0 {
                continue;
            }
            pass.set_scissor_rect(x, y, w, h);
            let wanted: PipelineOf = if b.turned_clip {
                PipelineOf::TurnedClip
            } else if b.plain && !full_only {
                PipelineOf::Plain
            } else {
                PipelineOf::Full
            };
            if wanted != pipeline_set {
                pass.set_pipeline(match wanted {
                    PipelineOf::Plain => &pipelines.plain,
                    // Made by the `prepare` of this frame; without it
                    // the quads draw uncut inside the scissor's box.
                    PipelineOf::TurnedClip => pipelines.turned_clip.as_ref().unwrap_or(&pipelines.full),
                    PipelineOf::Full => &pipelines.full,
                });
                pipeline_set = wanted;
            }
            pass.set_bind_group(1, if b.pixel { &t.bind_group_pixel } else { &t.bind_group }, &[]);
            pass.draw(0..6, b.first..b.first + b.count);
            draw_calls += 1;
        }
        pass.set_scissor_rect(0, 0, self.screen.w, self.screen.h);
        draw_calls
    }

    /// The format a tile is stored in: the shader writes sRGB-ENCODED
    /// premultiplied values, so a plain Unorm target keeps them as written
    /// (an `*Srgb` format would encode them a second time). The screen's
    /// format follows the same rule (`UiRenderer::new`).
    const TILE_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

    /// Draws `draws` (page epx: one node's list from
    /// `gogo_ui::draw_subtree`) into a NEW texture of `size_px`.
    /// `origin_epx` lands on the tile's top-left, at `px_per_epx` device px per
    /// epx.
    ///
    /// Needed so that a host can keep a piece of UI as a picture (a text
    /// box burned into a painting, at the painting's scale) drawn by the
    /// ONE code path the screen uses: the same walk, shaping, atlas and
    /// shader, so what the user sees is what is kept. A CPU rasterizer
    /// would be a second renderer to keep in step.
    ///
    /// The tile is PREMULTIPLIED sRGB8, the pipeline's output over a
    /// transparent clear; the typed return says so, so that a host does
    /// not read it as straight color. Uses the renderer's quad and screen
    /// buffers in queue order, so it may run any time between two frames
    /// (the frame's own `prepare` rewrites both). `locale`: the table the
    /// page laid out with (`prepare_pages`).
    #[allow(clippy::too_many_arguments)]
    pub fn render_to_texture(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, draws: &[Draw], page: &Page, text: &mut TextEngine, locale: Option<&Locale>, px_per_epx: PxPerEpx, origin_epx: PointEpx, size_px: WholeSizePx) -> Tex_Tile_Premul_Srgb_4xU8_RGBA {
        self.render_pages_to_texture(device, queue, &[(draws, page)], text, locale, px_per_epx, origin_epx, size_px, None)
    }

    /// `render_to_texture` for several pages' draw lists in paint order,
    /// each with the page that owns its strings (`prepare_pages`), and
    /// with the program's own draw calls for each `Surface draw=gpu` in
    /// them: `draw_gpu` is called once for each, as
    /// `render_surface_pictures` calls it, and the tile shows the
    /// Surface's picture at its place. With `None` the tile leaves such
    /// a Surface out.
    ///
    /// Needed for a page shown as strips of its picture, with the pages
    /// in its boxes in the picture. The code's pipelines are made for
    /// the screen's format and not a tile's, so the code cannot draw in
    /// the tile's own pass.
    #[allow(clippy::too_many_arguments)]
    pub fn render_pages_to_texture<L: DrawLists + ?Sized>(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, pages: &L, text: &mut TextEngine, locale: Option<&Locale>, px_per_epx: PxPerEpx, origin_epx: PointEpx, size_px: WholeSizePx, draw_gpu: Option<&mut GpuDraw<'_>>) -> Tex_Tile_Premul_Srgb_4xU8_RGBA {
        let mut shifted: Vec<(Vec<Draw>, &Page)> = Vec::new();
        pages.for_each_list(&mut |draws, page| shifted.push((draws.iter().map(|d| d.posed(-origin_epx.x, -origin_epx.y, 1.0)).collect(), page)));
        let lists: Vec<(&[Draw], &Page)> = shifted.iter().map(|(draws, page)| (draws.as_slice(), *page)).collect();
        let size: WholeSizePx = size_px.at_least_one();
        self.are_surfaces_by_picture = draw_gpu.is_some();
        self.prepare_pages(device, queue, lists.as_slice(), px_per_epx, size, text, locale);
        self.are_surfaces_by_picture = false;
        if self.tile_pipelines.is_none() {
            self.tile_pipelines = Some(Self::make_pipelines(device, &self.module, &self.pipeline_layout, Self::TILE_FORMAT, None));
        }
        if self.has_turned_clip {
            self.make_turned_clip_pipelines(device);
        }
        let tex = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("ui tile"),
            size: wgpu::Extent3d { width: size.w, height: size.h, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: Self::TILE_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = tex.create_view(&Default::default());
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some("ui tile") });
        if let Some(draw_gpu) = draw_gpu {
            self.render_surface_pictures(device, &mut encoder, draw_gpu);
        }
        let calls: u32 = {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("ui tile"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &view, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT), store: wgpu::StoreOp::Store } })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            self.record(&mut pass, self.tile_pipelines.as_ref().expect("made above"), false, None, None)
        };
        self.draw_calls = calls;
        queue.submit([encoder.finish()]);
        Tex_Tile_Premul_Srgb_4xU8_RGBA::new(tex)
    }

    /// For tests: gradient table rows in use after the last frame.
    pub fn debug_gradient_rows(&self) -> usize {
        self.gradients.debug_rows_in_use()
    }

    /// Culling off or on (`quad_is_outside`), for a test that holds a
    /// culled frame to the pixels of the whole one.
    pub fn debug_set_culling(&mut self, on: bool) {
        self.cull = on;
    }

    /// The size of the frame last prepared, in device pixels.
    pub fn screen(&self) -> WholeSizePx {
        self.screen
    }

    /// Whether solid boxes of the frame last prepared lie over every pixel of
    /// the screen, so that nothing drawn there before shows through.
    ///
    /// Needed by a host that begins the pass: such a frame needs no clear
    /// (`wgpu::LoadOp::DontCare`), and on a PC's GPU a clear of a window's
    /// picture costs as much as painting all of it.
    ///
    /// Gotcha: may be false though every pixel is opaque, where small boxes or
    /// many side by side make it so: only big ones are looked at
    /// (`leave_out_hidden`). True is always right.
    pub fn is_every_pixel_opaque(&self) -> bool {
        is_all_hidden([0, 0, self.screen.w, self.screen.h], &self.big_quads)
    }

    /// For tests: off, every box is painted in full, hidden or not
    /// (`leave_out_hidden`), to hold a frame to the pixels of that one.
    pub fn debug_set_leaves_out_hidden(&mut self, on: bool) {
        self.leaves_out_hidden = on;
    }

    /// For tests and for measuring: how many pixels the frame last prepared
    /// paints, a pixel painted twice counted twice. A turned quad counts as
    /// it lies unturned, and a pixel under an edge does not count.
    ///
    /// Needed because a GPU's time for a frame of UI goes by this number.
    pub fn debug_painted_px(&self) -> u64 {
        let whole: AreaPx = [0, 0, self.screen.w, self.screen.h];
        let painted = |batch: &Batch| -> u64 {
            let clip: AreaPx = batch.scissor.map_or(whole, |clip| shared(clip, whole));
            let quads: &[Quad] = &self.quads[batch.first as usize..(batch.first + batch.count) as usize];
            quads.iter().map(|q| size_px(shared(px_wholly_in(q.rect), clip))).sum()
        };
        self.batches.iter().map(painted).sum()
    }

    /// The quads and images the last `prepare` left out as outside their
    /// clip.
    pub fn debug_culled(&self) -> u32 {
        self.culled
    }

    pub fn quad_count(&self) -> usize {
        self.quads.len()
    }

    /// How many frames wrote the quad buffer so far, for a test that an
    /// unchanged frame writes nothing.
    pub fn debug_quad_writes(&self) -> u32 {
        self.quad_writes
    }

    /// How many texels of the glyph atlases this renderer sent to the
    /// GPU so far, both atlases and the big glyphs' own textures
    /// together, for a test that a new letter sends its own rectangle
    /// and not the whole atlas.
    pub fn debug_atlas_texels_written(&self) -> u64 {
        self.atlas_texels_written
    }

    pub fn has_image(&self, key: ImageKey) -> bool {
        self.slot(key).is_some()
    }
}

// ---- The gradient tables ---------------------------------------------------------

/// Slots per index-map row: a gradient uses as many as its box has device
/// pixels along the run (see `slots_for`), at most this.
const GRAD_MAP_WIDTH: u32 = 1024;
/// Stops per table row (two texels each). A gradient with more stops is
/// cut at this many (`GradientTable::fill`).
const GRAD_MAX_STOPS: u32 = 128;
const GRAD_STOP_TEXELS: u32 = GRAD_MAX_STOPS * 2;
const GRAD_ROWS_INITIAL: u32 = 64;

/// One cached gradient: what its row holds, and whether this frame drew it.
struct GradEntry {
    hash: u64,
    row: u32,
    seen: bool,
}

/// The two tables a gradient quad reads (ui.wgsl group 2): the index map
/// (which stop pair covers each slot along the run) and the stops
/// (premultiplied Oklab color, then position). One row per gradient on
/// screen, owned across frames by content: a row refills only when its
/// stops, slot count or period change, so a still gradient uploads
/// nothing, and the frame's refills go up in ONE write per table. Never
/// filtered: both are read by exact texel.
///
/// Both tables are INTEGER textures (R8Uint, Rgba16Uint). Needed because a
/// float32 texture bound without a filter is an INCOMPLETE texture on GLES
/// 3.0 drivers without OES_texture_float_linear (seen on an Adreno 330)
/// and samples as opaque black: every gradient on that phone was a black
/// box while the desktop tests passed. Integer textures can never filter,
/// so every driver fetches them by texel. The stops are 16-bit fixed
/// point over -1..1 (step 3e-5, well under the 8-bit encode), the
/// position two 16-bit halves of a 32-bit fraction.
pub struct GradientTable {
    layout: wgpu::BindGroupLayout,
    bind_group: wgpu::BindGroup,
    map_tex: wgpu::Texture,
    stops_tex: wgpu::Texture,
    rows: u32,
    /// Staging, table-shaped: `rows × GRAD_MAP_WIDTH` bytes.
    map: Vec<u8>,
    /// Staging: `rows × GRAD_STOP_TEXELS` texels, fixed point (see `encode_unit`).
    stops: Vec<[u16; 4]>,
    entries: Vec<GradEntry>,
    free: Vec<u32>,
    next_row: u32,
    /// By row: the hash of the gradient it holds (`GradEntry::hash`).
    row_hashes: Vec<u64>,
    /// Rows written since the last flush (inclusive range).
    dirty: Option<(u32, u32)>,
    /// The positions of the row being filled (reused, never reallocated
    /// past its high-water mark).
    positions: Vec<f32>,
}

impl GradientTable {
    fn new(device: &wgpu::Device, rows: u32) -> GradientTable {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ui gradients"),
            entries: &[
                wgpu::BindGroupLayoutEntry { binding: 0, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
                wgpu::BindGroupLayoutEntry { binding: 1, visibility: wgpu::ShaderStages::FRAGMENT, ty: wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Uint, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }, count: None },
            ],
        });
        let (map_tex, stops_tex, bind_group) = Self::make_tables(device, &layout, rows);
        GradientTable {
            layout,
            bind_group,
            map_tex,
            stops_tex,
            rows,
            map: vec![0; (rows * GRAD_MAP_WIDTH) as usize],
            stops: vec![[0; 4]; (rows * GRAD_STOP_TEXELS) as usize],
            entries: Vec::new(),
            free: Vec::new(),
            next_row: 0,
            row_hashes: Vec::new(),
            dirty: None,
            positions: Vec::new(),
        }
    }

    fn make_tables(device: &wgpu::Device, layout: &wgpu::BindGroupLayout, rows: u32) -> (wgpu::Texture, wgpu::Texture, wgpu::BindGroup) {
        let make = |label: &str, width: u32, format: wgpu::TextureFormat| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d { width, height: rows, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let map_tex = make("ui gradient map", GRAD_MAP_WIDTH, wgpu::TextureFormat::R8Uint);
        let stops_tex = make("ui gradient stops", GRAD_STOP_TEXELS, wgpu::TextureFormat::Rgba16Uint);
        let map_view = map_tex.create_view(&Default::default());
        let stops_view = stops_tex.create_view(&Default::default());
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("ui gradients"),
            layout,
            entries: &[wgpu::BindGroupEntry { binding: 0, resource: wgpu::BindingResource::TextureView(&map_view) }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&stops_view) }],
        });
        (map_tex, stops_tex, bind_group)
    }

    /// How many slots a gradient over a box whose longer side is
    /// `max_side_px` uses: one per device pixel along the run, times 1.5
    /// for a diagonal run (the longest a box holds), at most the row.
    /// Tiled, the run is the period, so the fraction scales it.
    pub fn slots_for(max_side_px: f32, period: (f32, f32)) -> u32 {
        let run: f32 = if period.1 > 0.0 { max_side_px * 1.5 * period.1 } else { max_side_px * 1.5 };
        (run.ceil().max(2.0) as u32).min(GRAD_MAP_WIDTH)
    }

    /// The row holding `stops` at `n_slots`: the cached one, else a fresh
    /// fill. `stops` are the `Draw::GradientStop` records of one gradient.
    fn row_for(&mut self, device: &wgpu::Device, stops: &[Draw], n_slots: u32, kind: GradientKind, period: (f32, f32)) -> u32 {
        let hash: u64 = Self::hash(stops, n_slots, kind, period);
        if let Some(e) = self.entries.iter_mut().find(|e| e.hash == hash) {
            e.seen = true;
            return e.row;
        }
        let row: u32 = match self.free.pop() {
            Some(r) => r,
            None => {
                if self.next_row >= self.rows {
                    self.grow(device);
                }
                self.next_row += 1;
                self.next_row - 1
            }
        };
        self.fill(row, stops, n_slots);
        if self.row_hashes.len() <= row as usize {
            self.row_hashes.resize(row as usize + 1, 0);
        }
        self.row_hashes[row as usize] = hash;
        self.entries.push(GradEntry { hash, row, seen: true });
        row
    }

    /// A number for the gradient in `row`, as a quad names it (`Quad::uv`).
    fn content_of(&self, row: f32) -> u64 {
        self.row_hashes.get(row as usize).copied().unwrap_or(0)
    }

    /// FNV-1a over what the row holds: the stops' positions and colors,
    /// the slot count, the kind and the period.
    fn hash(stops: &[Draw], n_slots: u32, kind: GradientKind, period: (f32, f32)) -> u64 {
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let mut eat = |bytes: &[u8]| {
            for b in bytes {
                h ^= *b as u64;
                h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        eat(&n_slots.to_le_bytes());
        eat(&[kind as u8]);
        eat(&period.0.to_bits().to_le_bytes());
        eat(&period.1.to_bits().to_le_bytes());
        for d in stops {
            if let Draw::GradientStop { pos, color } = d {
                eat(&pos.to_bits().to_le_bytes());
                eat(&color.0);
            }
        }
        h
    }

    /// Writes one row: the stops as premultiplied Oklab + position texels,
    /// then the map slots. Beyond `GRAD_MAX_STOPS` the stops are cut.
    fn fill(&mut self, row: u32, stops: &[Draw], n_slots: u32) {
        self.positions.clear();
        let base: usize = (row * GRAD_STOP_TEXELS) as usize;
        for d in stops {
            if self.positions.len() as u32 >= GRAD_MAX_STOPS {
                break;
            }
            if let Draw::GradientStop { pos, color } = d {
                let i: usize = self.positions.len();
                let lab: [f32; 4] = gogo_ui::color::oklab_pm_from_rgba(*color).0;
                self.stops[base + 2 * i] = [encode_unit(lab[0]), encode_unit(lab[1]), encode_unit(lab[2]), encode_unit(lab[3])];
                let (hi, lo) = encode_pos(*pos);
                self.stops[base + 2 * i + 1] = [hi, lo, 0, 0];
                self.positions.push(*pos);
            }
        }
        let map_base: usize = (row * GRAD_MAP_WIDTH) as usize;
        fill_map(&mut self.map[map_base..map_base + n_slots as usize], &self.positions);
        self.dirty = Some(match self.dirty {
            Some((lo, hi)) => (lo.min(row), hi.max(row)),
            None => (row, row),
        });
    }

    /// Twice the rows: new textures, the staging kept, every row re-uploaded.
    fn grow(&mut self, device: &wgpu::Device) {
        let rows: u32 = self.rows * 2;
        let (map_tex, stops_tex, bind_group) = Self::make_tables(device, &self.layout, rows);
        self.map_tex = map_tex;
        self.stops_tex = stops_tex;
        self.bind_group = bind_group;
        self.map.resize((rows * GRAD_MAP_WIDTH) as usize, 0);
        self.stops.resize((rows * GRAD_STOP_TEXELS) as usize, [0; 4]);
        self.dirty = Some((0, self.rows.max(1) - 1));
        self.rows = rows;
    }

    /// End of frame: the dirty rows go up as one write per table, rows no
    /// gradient used this frame are freed, the seen marks reset.
    fn flush(&mut self, queue: &wgpu::Queue) {
        if let Some((lo, hi)) = self.dirty.take() {
            let count: u32 = hi - lo + 1;
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.map_tex, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: lo, z: 0 }, aspect: wgpu::TextureAspect::All },
                &self.map[(lo * GRAD_MAP_WIDTH) as usize..((hi + 1) * GRAD_MAP_WIDTH) as usize],
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(GRAD_MAP_WIDTH), rows_per_image: Some(count) },
                wgpu::Extent3d { width: GRAD_MAP_WIDTH, height: count, depth_or_array_layers: 1 },
            );
            queue.write_texture(
                wgpu::TexelCopyTextureInfo { texture: &self.stops_tex, mip_level: 0, origin: wgpu::Origin3d { x: 0, y: lo, z: 0 }, aspect: wgpu::TextureAspect::All },
                bytemuck::cast_slice(&self.stops[(lo * GRAD_STOP_TEXELS) as usize..((hi + 1) * GRAD_STOP_TEXELS) as usize]),
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(GRAD_STOP_TEXELS * 8), rows_per_image: Some(count) },
                wgpu::Extent3d { width: GRAD_STOP_TEXELS, height: count, depth_or_array_layers: 1 },
            );
        }
        let mut i: usize = 0;
        while i < self.entries.len() {
            if self.entries[i].seen {
                self.entries[i].seen = false;
                i += 1;
            } else {
                let gone = self.entries.swap_remove(i);
                self.free.push(gone.row);
            }
        }
    }

    /// For tests: the gradient rows in use.
    pub fn debug_rows_in_use(&self) -> usize {
        self.entries.len()
    }
}

/// A premultiplied Oklab component (L, a, b or alpha, all within -1..1) as
/// 16-bit fixed point: 0 = -1, 65535 = +1. The shader's twin divides by
/// 32767.5 and subtracts 1.
fn encode_unit(v: f32) -> u16 {
    ((v.clamp(-1.0, 1.0) + 1.0) * 32767.5).round() as u16
}

/// A 0..1 stop position as the two 16-bit halves of a 32-bit fraction —
/// the shader rebuilds `(hi * 65536 + lo) / 4294967295`, exact to 1e-7.
fn encode_pos(pos: f32) -> (u16, u16) {
    let p: u32 = (pos.clamp(0.0, 1.0) as f64 * 4_294_967_295.0).round() as u32;
    ((p >> 16) as u16, (p & 0xFFFF) as u16)
}

/// Fills `map` (one byte per slot) with the stop pair covering each slot:
/// slot s covers run positions [s/n, (s+1)/n), and takes the pair whose
/// [p_i, p_i+1) contains s/n — the SAME floor the shader applies
/// (slot = floor(run × n)), so the two never disagree at a slot edge.
/// Before the first stop the first pair holds (the shader clamps t to 0),
/// past the last the last pair (t to 1); a zero-width pair contains
/// nothing and is never chosen — a hard edge.
fn fill_map(map: &mut [u8], positions: &[f32]) {
    let n: usize = map.len();
    let pairs: usize = positions.len().saturating_sub(1);
    if pairs == 0 {
        map.fill(0);
        return;
    }
    for (s, slot) in map.iter_mut().enumerate() {
        let run: f32 = s as f32 / n as f32;
        let mut pair: usize = if run < positions[0] { 0 } else { pairs - 1 };
        for i in 0..pairs {
            if positions[i] <= run && run < positions[i + 1] {
                pair = i;
                break;
            }
        }
        *slot = pair.min(255) as u8;
    }
}

#[cfg(test)]
mod turned_clip_tests {
    use super::*;

    /// The turned clip's shader has ui.wgsl's two entry points as plain
    /// functions, once each, and its own two entry points.
    ///
    /// Needed because the two are found by their first lines as text: a
    /// change to either line in ui.wgsl would leave the shader with two
    /// `vs_main` or none, and the first clip inside a turned box would
    /// stop the program.
    #[test]
    fn the_turned_clip_shader_takes_both_of_ui_wgsls_stages_as_functions() {
        let base: String = include_str!("ui.wgsl").replace("\r\n", "\n");
        assert_eq!(base.matches(VS_MAIN_HEAD).count(), 1, "ui.wgsl's `vs_main` line");
        assert_eq!(base.matches(FS_MAIN_HEAD).count(), 1, "ui.wgsl's `fs_main` line");
        let shader: String = turned_clip_shader();
        assert_eq!(shader.matches("fn place(vi: u32, q: Quad) -> VsOut {").count(), 1);
        assert_eq!(shader.matches("fn shade(in: VsOut) -> vec4<f32> {").count(), 1);
        assert_eq!(shader.matches("fn vs_main(").count(), 0);
        assert_eq!(shader.matches("fn fs_main(").count(), 0);
        assert_eq!(shader.matches("fn vs_turned_clip(").count(), 1);
        assert_eq!(shader.matches("fn fs_turned_clip(").count(), 1);
    }

    /// A turned clip's mask is told from a wedge and from no mask by
    /// its fourth number, whatever the clip's size.
    #[test]
    fn a_turned_clips_mask_is_told_from_a_wedge_and_from_none() {
        let rot: [f32; 4] = [0.5, 0.866, 10.0, 10.0];
        for rect in [[0.0, 0.0, 0.0, 0.0], [5.0, 7.0, 100.0, 40.0], [-50.0, -60.0, 3000.0, 2000.0]] {
            let mask: [f32; 4] = TurnedClip { rect, rot }.mask();
            assert!(mask[3] <= TURNED_CLIP_MASK_W, "{mask:?}");
            assert_eq!([mask[0], mask[1], mask[2], TURNED_CLIP_MASK_W - mask[3]], [rect[0] + rect[2] * 0.5, rect[1] + rect[3] * 0.5, rect[2] * 0.5, rect[3] * 0.5]);
        }
        const { assert!(NO_WEDGE[3] > TURNED_CLIP_MASK_W && NO_WEDGE[3] < 0.0) };
    }

    /// The scissor's box of a clip turned a quarter about its own
    /// center is the rectangle with its sides swapped.
    #[test]
    fn a_turned_clips_scissor_is_the_box_around_the_turned_rectangle() {
        let quarter: TurnedClip = TurnedClip { rect: [100.0, 100.0, 200.0, 100.0], rot: [1.0, 0.0, 200.0, 150.0] };
        let bounds: [f32; 4] = quarter.bounds();
        for (got, want) in bounds.iter().zip([150.0, 50.0, 250.0, 250.0]) {
            assert!((got - want).abs() < 0.001, "{bounds:?}");
        }
    }
}

#[cfg(test)]
mod gradient_table_tests {
    use super::*;

    /// The shader's slot for a run position — the CPU rule's twin.
    fn shader_slot(run: f32, n: usize) -> usize {
        ((run * n as f32).floor() as isize).clamp(0, n as isize - 1) as usize
    }

    #[test]
    fn the_map_names_the_pair_that_contains_each_slot_start() {
        let mut map = vec![0u8; 100];
        fill_map(&mut map, &[0.0, 0.94, 1.0]);
        assert!(map[..94].iter().all(|p| *p == 0) && map[94..].iter().all(|p| *p == 1), "{map:?}");
        // The shader's floor lands a pixel at 0.945 in slot 94 → pair 1,
        // and one at 0.935 in slot 93 → pair 0.
        assert_eq!(map[shader_slot(0.945, 100)], 1);
        assert_eq!(map[shader_slot(0.935, 100)], 0);
    }

    #[test]
    fn edges_hold_and_a_zero_width_pair_is_a_hard_edge() {
        let mut map = vec![0u8; 10];
        // Stops start at 0.3: slots before it take the first pair (the
        // shader clamps t to 0 → the first color holds).
        fill_map(&mut map, &[0.3, 0.6]);
        assert_eq!(map, vec![0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        // A hard edge at 0.3: pair (0.3→0.3) is never chosen; slot 3 (run
        // 0.3) goes straight to the pair after it.
        fill_map(&mut map, &[0.0, 0.3, 0.3, 1.0]);
        assert_eq!(map, vec![0, 0, 0, 2, 2, 2, 2, 2, 2, 2]);
        // A lone pair: everything is it.
        fill_map(&mut map, &[0.0, 1.0]);
        assert!(map.iter().all(|p| *p == 0));
    }

    #[test]
    fn slots_follow_the_box_and_the_period() {
        assert_eq!(GradientTable::slots_for(100.0, (0.0, 0.0)), 150);
        assert_eq!(GradientTable::slots_for(100.0, (0.0, 0.25)), 38);
        assert_eq!(GradientTable::slots_for(2000.0, (0.0, 0.0)), GRAD_MAP_WIDTH);
        assert_eq!(GradientTable::slots_for(0.5, (0.0, 0.0)), 2);
    }

    #[test]
    fn the_fixed_point_encodings_round_trip_under_the_pins_tolerance() {
        for v in [-1.0f32, -0.4, -0.01, 0.0, 0.3, 0.999, 1.0] {
            let back: f32 = encode_unit(v) as f32 / 32767.5 - 1.0;
            assert!((back - v).abs() <= 1.0 / 32767.5, "{v} -> {back}");
        }
        for p in [0.0f32, 0.3, 0.4915, 0.5, 0.94, 1.0] {
            let (hi, lo) = encode_pos(p);
            let back: f32 = (hi as f32 * 65536.0 + lo as f32) / 4_294_967_295.0;
            assert!((back - p).abs() < 1e-6, "{p} -> {back}");
        }
    }

    #[test]
    fn the_hash_follows_the_content() {
        let a = [Draw::GradientStop { pos: 0.0, color: gogo_ui::Color_Straight_Srgb_4xU8_RGBA([1, 2, 3, 4]) }, Draw::GradientStop { pos: 1.0, color: gogo_ui::Color_Straight_Srgb_4xU8_RGBA([5, 6, 7, 8]) }];
        let mut b = a;
        let h = GradientTable::hash(&a, 10, GradientKind::Linear, (0.0, 0.0));
        assert_eq!(h, GradientTable::hash(&b, 10, GradientKind::Linear, (0.0, 0.0)));
        assert_ne!(h, GradientTable::hash(&a, 11, GradientKind::Linear, (0.0, 0.0)), "the slot count is content");
        assert_ne!(h, GradientTable::hash(&a, 10, GradientKind::Radial, (0.0, 0.0)));
        if let Draw::GradientStop { pos, .. } = &mut b[1] {
            *pos = 0.5;
        }
        assert_ne!(h, GradientTable::hash(&b, 10, GradientKind::Linear, (0.0, 0.0)));
    }
}
