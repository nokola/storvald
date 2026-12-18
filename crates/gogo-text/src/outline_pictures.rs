//! Pictures made of outlines (`gogo_ui::outlines`, what an SVG becomes at
//! the build) drawn as letters are: their pixels made once for each size
//! a box shows them at, kept in the color atlas next to emoji, and drawn
//! as one more glyph quad.
//!
//! Needed so a page with many icons costs what a page with many letters
//! costs: one texture for all of them, quads drawn in batches, no texture
//! and no draw call for each picture. And so the CPU's first frame and the
//! GPU's frames draw the same pixels: both copy them from the same atlas.
//!
//! The pixels are made by `vello_cpu` at the size shown, so an icon is
//! sharp at every scale. While a picture's size changes from frame to
//! frame (a zoom), the nearest size already made is stretched instead,
//! and the exact size is made once the size stays the same for a frame.

use std::collections::HashMap;
use std::sync::Arc;

use gogo_ui::ImageKey;
use gogo_ui::outlines::{Command, Outlines, Paint, PastEnds, Pixels, Shape, Stops, Verb};
use vello_cpu::color::{AlphaColor, DynamicColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath};
use vello_cpu::peniko::{ColorStop, Extend, Fill, Gradient, InterpolationAlphaSpace};
use vello_cpu::{Level, Pixmap, RenderContext, RenderSettings, Resources};

use crate::{ATLAS_GLYPH_MAX_PX, FormatId, GlyphQuad, Px, Slot, TextEngine, page_bit, straight_from_premultiplied};

/// An outlines picture's bytes: written into the program by its build,
/// or read while it runs (a page Storvald previews). Neither is copied.
#[derive(Clone, Debug)]
pub enum OutlinesBytes {
    Built(&'static [u8]),
    Read(Arc<[u8]>),
}

impl std::ops::Deref for OutlinesBytes {
    type Target = [u8];
    fn deref(&self) -> &[u8] {
        match self {
            OutlinesBytes::Built(bytes) => bytes,
            OutlinesBytes::Read(bytes) => bytes,
        }
    }
}

/// The largest side, in pixels, a picture's pixels are made at. A box
/// bigger than this shows them stretched.
///
/// Needed so a huge box (a zoomed-in map) can't ask for gigabytes of
/// pixels.
pub const OUTLINES_MAX_PX: u32 = 4096;

/// One outlines picture a text engine was given.
struct OutlinePicture {
    bytes: OutlinesBytes,
    /// The picture read from `bytes` the first time it was drawn: `None`
    /// until then, `Some(None)` when the bytes are damaged (said once in
    /// the log).
    read: Option<Option<Arc<Outlines>>>,
}

/// What a text engine keeps of the outlines pictures it was given.
#[derive(Default)]
pub(crate) struct OutlinePictures {
    /// By key index.
    pictures: Vec<Option<OutlinePicture>>,
    /// (key index, width, height) → where those pixels are.
    slots: HashMap<(u32, u32, u32), Slot>,
    /// By key index: the sizes drawn in the last frame that drew the
    /// picture, and in the frame before it.
    sizes_drawn: HashMap<u32, SizesDrawn>,
    /// vello_cpu's context, kept for its memory while the size it was
    /// made for comes again (icons of one size, one after another).
    ctx: Option<RenderContext>,
    resources: Option<Resources>,
    /// This frame drew a picture stretched from another size: a host
    /// draws one more frame, which makes the exact size.
    is_stretched_in_frame: bool,
    /// What `TextEngine::take_outline_work` returns.
    work: OutlineWork,
}

/// What the engine did for outlines pictures since a host last asked
/// (`TextEngine::take_outline_work`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OutlineWork {
    /// Pictures whose pixels were made, each at one size.
    pub pictures_drawn: u32,
    pub seconds_drawing: f32,
    /// Pictures shown stretched from another size, while their size
    /// changed.
    pub pictures_stretched: u32,
}

#[derive(Default)]
struct SizesDrawn {
    frame: u64,
    now: Vec<[u32; 2]>,
    before: Vec<[u32; 2]>,
}

impl TextEngine {
    /// Gives the engine the outlines picture of `key`. Its bytes are read
    /// the first time a page draws it, not now.
    ///
    /// Needed because a picture made of outlines has no texture of its
    /// own: its pixels are made here, into the color atlas, at the size a
    /// box shows it (`outline_quad`).
    pub fn set_outlines(&mut self, key: ImageKey, bytes: OutlinesBytes) {
        let at: usize = key.index();
        let pictures = &mut self.outlines.pictures;
        if pictures.len() <= at {
            pictures.resize_with(at + 1, || None);
        }
        pictures[at] = Some(OutlinePicture { bytes, read: None });
        let index: u32 = at as u32;
        self.outlines.slots.retain(|(k, _, _), _| *k != index);
    }

    /// Whether `key` names an outlines picture this engine was given.
    pub fn has_outlines(&self, key: ImageKey) -> bool {
        matches!(self.outlines.pictures.get(key.index()), Some(Some(_)))
    }

    /// The outlines picture's own size in pixels, read from its bytes'
    /// header. `None` for a key with no outlines.
    pub fn outlines_size(&self, key: ImageKey) -> Option<[f32; 2]> {
        let picture: &OutlinePicture = self.outlines.pictures.get(key.index())?.as_ref()?;
        Outlines::size_of(&picture.bytes).ok()
    }

    /// The quad that draws the outlines picture `key` over `rect`
    /// (device pixels: x, y, width, height), its pixels made for that
    /// size unless the engine has them: in the color atlas, or as a big
    /// glyph when a side is over `ATLAS_GLYPH_MAX_PX`.
    ///
    /// The rect's corner and size are rounded to whole pixels, so each
    /// pixel made shows as one pixel of the screen.
    ///
    /// WARNING: call it between `start_frame` and the renderer's sending
    /// of the atlas, as a text's quads are made: pixels made after that
    /// show a frame late.
    ///
    /// Returns `None` for a key with no outlines, bytes that are not a
    /// picture, or an empty rect.
    pub fn outline_quad(&mut self, key: ImageKey, rect: [f32; 4]) -> Option<GlyphQuad> {
        let (x, y): (f32, f32) = (rect[0].round(), rect[1].round());
        let w: u32 = (rect[2].round().max(0.0) as u32).min(OUTLINES_MAX_PX);
        let h: u32 = (rect[3].round().max(0.0) as u32).min(OUTLINES_MAX_PX);
        if w == 0 || h == 0 {
            return None;
        }
        let outlines: Arc<Outlines> = self.read_outlines(key)?;
        let index: u32 = key.index() as u32;
        let frame: u64 = self.frame;
        let drawn = self.outlines.sizes_drawn.entry(index).or_default();
        if drawn.frame != frame {
            drawn.before = if drawn.frame + 1 == frame { std::mem::take(&mut drawn.now) } else { Vec::new() };
            drawn.now.clear();
            drawn.frame = frame;
        }
        if !drawn.now.contains(&[w, h]) {
            drawn.now.push([w, h]);
        }
        // Moving: drawn in the frame before, at other sizes only.
        let is_moving: bool = !drawn.before.is_empty() && !drawn.before.contains(&[w, h]);
        let slot: Slot = match self.outlines.slots.get(&(index, w, h)).copied() {
            Some(slot) => slot,
            None => match is_moving.then(|| self.nearest_outline_slot(index, w, h)).flatten() {
                Some(nearest) => {
                    self.outlines.is_stretched_in_frame = true;
                    self.outlines.work.pictures_stretched += 1;
                    nearest
                }
                None => {
                    let slot: Slot = self.draw_outlines(&outlines, w, h);
                    self.outlines.slots.insert((index, w, h), slot);
                    slot
                }
            },
        };
        if slot.big_glyph.is_none() {
            self.emoji.note_used(page_bit(slot.page), frame);
        } else if let Some(id) = slot.big_glyph
            && let Some(kept) = self.big_glyphs.get_mut(&id)
        {
            self.big_glyph_clock += 1;
            kept.shaped_at = self.big_glyph_clock;
        }
        Some(GlyphQuad { x: Px(x), y: Px(y), w: Px(w as f32), h: Px(h as f32), uv: [slot.u0, slot.v0, slot.u1, slot.v1], color: true, page: slot.page, big_glyph: slot.big_glyph, format: FormatId::FIRST })
    }

    /// Whether the last frame showed an outlines picture stretched from
    /// another size (its size was changing). A host that draws no frame
    /// while nothing moves draws one more: that frame makes the exact
    /// size, or the picture stays stretched until the next touch.
    pub fn has_stretched_outlines(&self) -> bool {
        self.outlines.is_stretched_in_frame
    }

    /// What the engine did for outlines pictures since the last call, and
    /// starts counting anew.
    pub fn take_outline_work(&mut self) -> OutlineWork {
        std::mem::take(&mut self.outlines.work)
    }

    /// The start of a frame for outlines pictures (`start_frame`).
    pub(crate) fn start_outlines_frame(&mut self) {
        self.outlines.is_stretched_in_frame = false;
        let big_glyphs = &self.big_glyphs;
        self.outlines.slots.retain(|_, slot| slot.big_glyph.is_none_or(|id| big_glyphs.contains_key(&id)));
    }

    /// Drops the slots on color-atlas page `page`, which was emptied for
    /// other pixels.
    pub(crate) fn drop_outline_slots_on(&mut self, page: usize) {
        self.outlines.slots.retain(|_, slot| !slot.is_on_page(page));
    }

    /// The picture `key` names, read from its bytes the first time.
    fn read_outlines(&mut self, key: ImageKey) -> Option<Arc<Outlines>> {
        let OutlinePicture { bytes, read } = self.outlines.pictures.get_mut(key.index())?.as_mut()?;
        if read.is_none() {
            *read = Some(match Outlines::from_bytes(bytes) {
                Ok(outlines) => Some(Arc::new(outlines)),
                Err(e) => {
                    eprintln!("gogo-text: picture {}: {e}", key.index());
                    None
                }
            });
        }
        read.as_ref().and_then(|r| r.clone())
    }

    /// The slot of `index` whose size is nearest `w` x `h`, a bigger one
    /// before a smaller one as near.
    fn nearest_outline_slot(&self, index: u32, w: u32, h: u32) -> Option<Slot> {
        let distance = |sw: u32, sh: u32| -> (u32, bool) { (sw.abs_diff(w) + sh.abs_diff(h), sw < w) };
        self.outlines.slots.iter().filter(|((k, _, _), _)| *k == index).min_by_key(|((_, sw, sh), _)| distance(*sw, *sh)).map(|(_, slot)| *slot)
    }

    /// Makes the pixels of `outlines` at `w` x `h` and puts them into the
    /// color atlas, or keeps them as a big glyph when a side is over
    /// `ATLAS_GLYPH_MAX_PX`.
    fn draw_outlines(&mut self, outlines: &Outlines, w: u32, h: u32) -> Slot {
        let start = std::time::Instant::now();
        let mut rgba: Vec<u8> = outline_pixels(&mut self.outlines.ctx, &mut self.outlines.resources, outlines, w, h);
        self.outlines.work.pictures_drawn += 1;
        self.outlines.work.seconds_drawing += start.elapsed().as_secs_f32();
        if w.max(h) > ATLAS_GLYPH_MAX_PX {
            straight_from_premultiplied(&mut rgba);
            return self.keep_big_glyph(&rgba, w, h, 0, 0, true);
        }
        self.pack_color(&rgba, w, h, 0, 0, true)
    }
}

impl GlyphQuad {
    /// The part `shown` of this quad (fractions of it: left, top, right,
    /// bottom, as `gogo_ui::Fit::place` gives them): its rect (x, y,
    /// width, height) and its uv.
    ///
    /// Needed for a picture an Image shows with `fit=cover`: its pixels
    /// are made whole, and the part outside the Image's box is cut off.
    pub fn shown_part(&self, shown: [f32; 4]) -> ([f32; 4], [f32; 4]) {
        let [x, y, w, h] = [self.x.0, self.y.0, self.w.0, self.h.0];
        let [u0, v0, u1, v1] = self.uv;
        let rect: [f32; 4] = [x + shown[0] * w, y + shown[1] * h, (shown[2] - shown[0]) * w, (shown[3] - shown[1]) * h];
        let uv: [f32; 4] = [u0 + shown[0] * (u1 - u0), v0 + shown[1] * (v1 - v0), u0 + shown[2] * (u1 - u0), v0 + shown[3] * (v1 - v0)];
        (rect, uv)
    }
}

/// The pixels of `outlines` drawn at `w` x `h`: premultiplied sRGB RGBA,
/// row by row. `ctx` and `resources` are vello_cpu's, kept by the caller
/// between calls for their memory.
///
/// Needed in one place for every renderer, so a picture is the same
/// pixels on the CPU's first frame and the GPU's.
pub fn outline_pixels(ctx: &mut Option<RenderContext>, resources: &mut Option<Resources>, outlines: &Outlines, w: u32, h: u32) -> Vec<u8> {
    if let [Command::Pixels(sizes)] = outlines.commands.as_slice() {
        return scaled_pixels(sizes, w, h);
    }
    let (w16, h16): (u16, u16) = (w.clamp(1, u16::MAX as u32) as u16, h.clamp(1, u16::MAX as u32) as u16);
    if !ctx.as_ref().is_some_and(|c| c.width() == w16 && c.height() == h16) {
        // One thread: an icon takes microseconds, and a thread costs more.
        *ctx = Some(RenderContext::new_with(w16, h16, RenderSettings { level: Level::new(), num_threads: 0 }));
    }
    let ctx: &mut RenderContext = ctx.as_mut().expect("made above");
    ctx.reset();
    let [own_w, own_h] = outlines.size;
    let scale: Affine = Affine::scale_non_uniform(w as f64 / own_w.max(f32::MIN_POSITIVE) as f64, h as f64 / own_h.max(f32::MIN_POSITIVE) as f64);
    // The points go in already scaled and their curves already cut into
    // lines (`bez_path`): vello_cpu draws in pixels with no transform.
    ctx.reset_transform();
    for command in &outlines.commands {
        match command {
            Command::Fill(fill) => {
                set_shape_rule(ctx, &fill.shape);
                match &fill.paint {
                    Paint::Solid(c) => {
                        ctx.reset_paint_transform();
                        ctx.set_paint(AlphaColor::<Srgb>::from_rgba8(c.0[0], c.0[1], c.0[2], c.0[3]));
                    }
                    Paint::Linear(g) => {
                        let gradient = Gradient::new_linear((g.start[0] as f64, g.start[1] as f64), (g.end[0] as f64, g.end[1] as f64));
                        set_gradient(ctx, gradient, &g.stops, scale);
                    }
                    Paint::Radial(g) => {
                        let gradient = Gradient::new_two_point_radial((g.focal.center[0] as f64, g.focal.center[1] as f64), g.focal.radius, (g.outer.center[0] as f64, g.outer.center[1] as f64), g.outer.radius);
                        set_gradient(ctx, gradient, &g.stops, scale);
                    }
                }
                ctx.fill_path(&bez_path(&fill.shape, scale));
                ctx.set_aliasing_threshold(None);
            }
            Command::Group(group) => {
                let clip: Option<BezPath> = group.clip.as_ref().map(|shape| {
                    set_shape_rule(ctx, shape);
                    bez_path(shape, scale)
                });
                ctx.push_layer(clip.as_ref(), None, (group.opacity < 1.0).then_some(group.opacity), None, None);
                ctx.set_aliasing_threshold(None);
            }
            Command::End => ctx.pop_layer(),
            // Alone in a picture, drawn above; never with other commands.
            Command::Pixels(_) => {}
        }
    }
    ctx.flush();
    let mut pixmap: Pixmap = Pixmap::new(w16, h16);
    ctx.render(&mut pixmap, resources.get_or_insert_with(Resources::new));
    pixmap.data_as_u8_slice().to_vec()
}

/// A picture kept as pixels (`Command::Pixels`) at `w` x `h`: the
/// smallest size made that is as big or bigger (else the biggest),
/// scaled to it. Smaller: each pixel the mean of the ones it covers.
/// Bigger: each pixel mixed from the four nearest.
fn scaled_pixels(sizes: &[Pixels], w: u32, h: u32) -> Vec<u8> {
    let Some(from) = sizes.iter().filter(|p| p.size[0] >= w && p.size[1] >= h).min_by_key(|p| p.size[0]).or_else(|| sizes.iter().max_by_key(|p| p.size[0])) else {
        return vec![0; (w * h * 4) as usize];
    };
    let [fw, fh] = from.size;
    if [fw, fh] == [w, h] {
        return from.rgba.clone();
    }
    let mut out: Vec<u8> = vec![0; (w * h * 4) as usize];
    let (sx, sy): (f32, f32) = (fw as f32 / w as f32, fh as f32 / h as f32);
    let texel = |x: u32, y: u32, c: usize| from.rgba[((y.min(fh - 1) * fw + x.min(fw - 1)) * 4) as usize + c] as f32;
    for y in 0..h {
        for x in 0..w {
            for c in 0..4 {
                let value: f32 = if sx >= 1.0 && sy >= 1.0 {
                    // The mean over the pixels this one covers, each by
                    // how much of it it covers.
                    let (x0, x1, y0, y1) = (x as f32 * sx, (x + 1) as f32 * sx, y as f32 * sy, (y + 1) as f32 * sy);
                    let mut sum: f32 = 0.0;
                    let mut area: f32 = 0.0;
                    for ty in y0.floor() as u32..(y1.ceil() as u32).min(fh) {
                        let cover_y: f32 = (y1.min(ty as f32 + 1.0) - y0.max(ty as f32)).max(0.0);
                        for tx in x0.floor() as u32..(x1.ceil() as u32).min(fw) {
                            let cover: f32 = cover_y * (x1.min(tx as f32 + 1.0) - x0.max(tx as f32)).max(0.0);
                            sum += texel(tx, ty, c) * cover;
                            area += cover;
                        }
                    }
                    if area > 0.0 { sum / area } else { 0.0 }
                } else {
                    let (fx, fy) = (((x as f32 + 0.5) * sx - 0.5).max(0.0), ((y as f32 + 0.5) * sy - 0.5).max(0.0));
                    let (x0, y0) = (fx.floor() as u32, fy.floor() as u32);
                    let (ax, ay) = (fx - x0 as f32, fy - y0 as f32);
                    let top: f32 = texel(x0, y0, c) * (1.0 - ax) + texel(x0 + 1, y0, c) * ax;
                    let bottom: f32 = texel(x0, y0 + 1, c) * (1.0 - ax) + texel(x0 + 1, y0 + 1, c) * ax;
                    top * (1.0 - ay) + bottom * ay
                };
                out[((y * w + x) * 4) as usize + c] = value.round().clamp(0.0, 255.0) as u8;
            }
        }
    }
    out
}

fn set_shape_rule(ctx: &mut RenderContext, shape: &Shape) {
    ctx.set_fill_rule(if shape.even_odd { Fill::EvenOdd } else { Fill::NonZero });
    // Half covered or more is a whole pixel: SVG's `crispEdges`.
    ctx.set_aliasing_threshold(shape.crisp.then_some(127));
}

/// `scale`: from the picture's own pixels to the pixels drawn.
fn set_gradient(ctx: &mut RenderContext, mut gradient: Gradient, stops: &Stops, scale: Affine) {
    // As SVG renderers do (resvg, browsers): a stop's color is mixed
    // apart from its alpha, so a stop that fades out keeps its color.
    gradient.interpolation_alpha_space = InterpolationAlphaSpace::Unpremultiplied;
    gradient.extend = match stops.past_ends {
        PastEnds::Pad => Extend::Pad,
        PastEnds::Repeat => Extend::Repeat,
        PastEnds::Reflect => Extend::Reflect,
    };
    let color_stops: Vec<ColorStop> = stops.stops.iter().map(|(offset, c)| ColorStop { offset: *offset, color: DynamicColor::from_alpha_color(AlphaColor::<Srgb>::from_rgba8(c.0[0], c.0[1], c.0[2], c.0[3])) }).collect();
    let gradient: Gradient = gradient.with_stops(color_stops.as_slice());
    let [a, b, c, d, e, f] = stops.transform;
    ctx.set_paint_transform(scale * Affine::new([a as f64, b as f64, c as f64, d as f64, e as f64, f as f64]));
    ctx.set_paint(gradient);
}

/// How far, in pixels drawn, a curve may stray from the lines it is
/// cut into.
///
/// Needed because vello_cpu cuts curves 0.25 pixels off by itself, inside
/// them: a 16-pixel circle's edge came out a third lighter than resvg
/// draws it. Cut this fine before it, an edge is where the curve is.
const CURVE_TOLERANCE_PX: f64 = 0.02;

/// `shape`'s path in the pixels drawn (`scale` from its own), its curves
/// cut into lines `CURVE_TOLERANCE_PX` close.
fn bez_path(shape: &Shape, scale: Affine) -> BezPath {
    let mut path: BezPath = BezPath::new();
    let mut points = shape.path.points.iter().map(|p| (p[0] as f64, p[1] as f64));
    for verb in &shape.path.verbs {
        match verb {
            Verb::Move => path.move_to(points.next().unwrap_or_default()),
            Verb::Line => path.line_to(points.next().unwrap_or_default()),
            Verb::Quad => {
                let (c, p) = (points.next().unwrap_or_default(), points.next().unwrap_or_default());
                path.quad_to(c, p);
            }
            Verb::Cubic => {
                let (c1, c2, p) = (points.next().unwrap_or_default(), points.next().unwrap_or_default(), points.next().unwrap_or_default());
                path.curve_to(c1, c2, p);
            }
            Verb::Close => path.close_path(),
        }
    }
    path.apply_affine(scale);
    let mut lines: BezPath = BezPath::new();
    vello_cpu::kurbo::flatten(&path, CURVE_TOLERANCE_PX, |element| lines.push(element));
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A circle 200 px wide covers its own area, a tenth of a percent near:
    /// its curves are cut into pieces short enough to follow it
    /// (`CURVE_TOLERANCE_PX`).
    ///
    /// Needed because pieces as long as `vello_cpu`'s own tolerance cut
    /// inside every curve, and an icon's round edges showed lighter than
    /// `resvg` draws them.
    #[test]
    fn a_big_circle_covers_its_own_area() {
        let (c, r): (f32, f32) = (128.0, 100.0);
        // The four cubics that make a circle in an SVG.
        let k: f32 = 0.552_284_8 * r;
        let points: Vec<[f32; 2]> = vec![[c + r, c], [c + r, c + k], [c + k, c + r], [c, c + r], [c - k, c + r], [c - r, c + k], [c - r, c], [c - r, c - k], [c - k, c - r], [c, c - r], [c + k, c - r], [c + r, c - k], [c + r, c]];
        let verbs: Vec<Verb> = vec![Verb::Move, Verb::Cubic, Verb::Cubic, Verb::Cubic, Verb::Cubic, Verb::Close];
        let fill = gogo_ui::outlines::Fill { shape: Shape { path: gogo_ui::outlines::Path { verbs, points }, even_odd: false, crisp: false }, paint: Paint::Solid(gogo_ui::Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 255])) };
        let outlines: Outlines = Outlines { size: [256.0, 256.0], commands: vec![Command::Fill(fill)] };
        let rgba: Vec<u8> = outline_pixels(&mut None, &mut None, &outlines, 256, 256);
        let paint: f64 = rgba.as_chunks::<4>().0.iter().map(|pixel| f64::from(pixel[3]) / 255.0).sum();
        // The cubics bulge out of the circle by 0.027 % of its radius at
        // most: a few hundredths of a percent more area.
        let area: f64 = std::f64::consts::PI * f64::from(r * r);
        let apart: f64 = (paint - area) / area * 100.0;
        assert!(apart.abs() < 0.1, "{apart:+.3} % of the circle's area");
    }
}
