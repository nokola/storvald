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

use gogo_ui::outlines;
use gogo_ui::outlines::motion::{FillId, KeyColor, PartGiven, PartPose, Pose, Seconds, StrokeId, TrackKeys};
use gogo_ui::outlines::{Command, MAX_NESTING, Outlines, Paint, PastEnds, Pixels, Shape, Stops, Verb};
use gogo_ui::{Color_Straight_Srgb_4xU8_RGBA, ImageKey, PictureLook};
use vello_cpu::color::{AlphaColor, DynamicColor, Srgb};
use vello_cpu::kurbo::{Affine, BezPath, Cap, Join, Stroke, StrokeCtx, StrokeOpts, stroke_with};
use vello_cpu::peniko::{ColorStop, Extend, Fill, Gradient, InterpolationAlphaSpace};
use vello_cpu::{Level, Pixmap, RenderContext, RenderSettings, Resources};

use crate::{ATLAS_GLYPH_MAX_PX, BigGlyphId, FormatId, GlyphQuad, Px, Slot, TextEngine, page_bit, straight_from_premultiplied};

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

/// How many frames a picture that plays keeps its pixels and its texture
/// after a frame last drew it.
///
/// Needed because a renderer that draws a page into a picture starts a
/// frame of its own between two frames of the screen: dropped at once, a
/// playing picture would be made anew, with a new texture, every frame.
const LIVE_PICTURE_KEPT_FRAMES: u64 = 8;

/// The red, green and blue of what a look's `currentColor` shapes show,
/// as one number: what tells two colors apart in a key. Black where the
/// look names no color, as an SVG shows where nothing gives it one.
fn current_color_key(look: PictureLook) -> u32 {
    let [r, g, b, _] = current_color(look).0;
    u32::from_le_bytes([r, g, b, 0])
}

/// What a look's `currentColor` shapes show. Its alpha is not used: a
/// renderer fades the whole picture instead.
fn current_color(look: PictureLook) -> Color_Straight_Srgb_4xU8_RGBA {
    look.current_color.unwrap_or(Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 255]))
}

/// One outlines picture a text engine was given.
struct OutlinePicture {
    bytes: OutlinesBytes,
    /// The picture read from `bytes` the first time it was drawn: `None`
    /// until then, `Some(None)` when the bytes are damaged (said once in
    /// the log).
    read: Option<Option<Arc<Outlines>>>,
    /// A shape of the picture is drawn in `currentColor`, so its pixels
    /// differ from one `PictureLook::current_color` to another. False until read.
    has_current_color: bool,
}

/// Which pixels of a picture: the picture's key index, the width and
/// height drawn, and `current_color_key` (0 for a picture with no
/// shape in `currentColor`, whose pixels are the same in every color).
type PixelsKey = (u32, u32, u32, u32);

/// A picture that plays: its pixels at one size and color, made anew for
/// each time shown, in a texture of its own (a big glyph).
///
/// Needed because a slot of the color atlas cannot be drawn again in
/// place: a picture that moves would take a new slot every frame, and the
/// atlas would empty a page, and send it whole, every few frames.
/// One number for a time and what a page gives a picture's parts: two
/// frames with the same number show the same pixels.
fn shown_stamp(time: Option<Seconds>, given: &[PartGiven<'_>]) -> u64 {
    // FNV-1a, over the bits of each number and the letters of each id.
    let mut stamp: u64 = 0xcbf2_9ce4_8422_2325;
    let mut take = |byte: u8| stamp = (stamp ^ byte as u64).wrapping_mul(0x0000_0100_0000_01b3);
    time.map_or(u32::MAX, |time| time.0.to_bits()).to_le_bytes().into_iter().for_each(&mut take);
    for one in given {
        one.id.bytes().for_each(&mut take);
        take(one.word as u8);
        one.value.to_bits().to_le_bytes().into_iter().for_each(&mut take);
    }
    stamp
}

struct LivePicture {
    key: PixelsKey,
    /// What its pixels show: the time and what the page gives its
    /// parts, as one number (`shown_stamp`). Two Images that show one
    /// picture alike share the pixels.
    shown: u64,
    glyph: BigGlyphId,
    used_in_frame: u64,
    /// Its own, so a frame with pictures of two sizes makes no new
    /// `RenderContext`.
    drawer: OutlineDrawer,
}

/// What a text engine keeps of the outlines pictures it was given.
#[derive(Default)]
pub(crate) struct OutlinePictures {
    /// By key index.
    pictures: Vec<Option<OutlinePicture>>,
    /// Where the pixels of a picture at rest are.
    slots: HashMap<PixelsKey, Slot>,
    /// The pictures that play.
    live: Vec<LivePicture>,
    /// By key index: the sizes drawn in the last frame that drew the
    /// picture, and in the frame before it.
    sizes_drawn: HashMap<u32, SizesDrawn>,
    /// Draws the pictures at rest: kept for its memory while the size it
    /// last drew comes again (icons of one size, one after another).
    drawer: OutlineDrawer,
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
        pictures[at] = Some(OutlinePicture { bytes, read: None, has_current_color: false });
        let index: u32 = at as u32;
        self.outlines.slots.retain(|(k, ..), _| *k != index);
        // Their big glyphs go at the next `start_frame`, as any big
        // glyph a frame no longer shapes.
        self.outlines.live.retain(|live| live.key.0 != index);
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
    /// (device pixels: x, y, width, height) as `look` says, its pixels
    /// made for that size unless the engine has them: in the color atlas,
    /// or as a big glyph when a side is over `ATLAS_GLYPH_MAX_PX`.
    ///
    /// A picture with motion that `look` gives a time is a big glyph at
    /// every size, and its pixels are made again whenever the time differs
    /// from the one they show. Past the first frame that takes no
    /// allocation.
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
    pub fn outline_quad(&mut self, key: ImageKey, rect: [f32; 4], look: PictureLook, given: &[PartGiven<'_>]) -> Option<GlyphQuad> {
        let (x, y): (f32, f32) = (rect[0].round(), rect[1].round());
        let w: u32 = (rect[2].round().max(0.0) as u32).min(OUTLINES_MAX_PX);
        let h: u32 = (rect[3].round().max(0.0) as u32).min(OUTLINES_MAX_PX);
        if w == 0 || h == 0 {
            return None;
        }
        let (outlines, has_current_color): (Arc<Outlines>, bool) = self.read_outlines(key)?;
        let index: u32 = key.index() as u32;
        let pixels_key: PixelsKey = (index, w, h, if has_current_color { current_color_key(look) } else { 0 });
        // Drawn anew when it changes: a picture at a time of its motion,
        // and one whose parts the page places.
        let plays: bool = look.time.is_some() && !outlines.motion.tracks.is_empty();
        let is_given: bool = !given.is_empty() && !outlines.motion.parts.is_empty();
        let slot: Slot = if plays || is_given { self.live_outline_slot(&outlines, pixels_key, look, given) } else { self.outline_slot_at_rest(&outlines, pixels_key, look) };
        Some(GlyphQuad { x: Px(x), y: Px(y), w: Px(w as f32), h: Px(h as f32), uv: [slot.u0, slot.v0, slot.u1, slot.v1], color: true, page: slot.page, big_glyph: slot.big_glyph, format: FormatId::FIRST })
    }

    /// Where the pixels of a picture at rest are, made now unless the
    /// engine has them.
    fn outline_slot_at_rest(&mut self, outlines: &Outlines, pixels_key: PixelsKey, look: PictureLook) -> Slot {
        let (index, w, h, _) = pixels_key;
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
        let slot: Slot = match self.outlines.slots.get(&pixels_key).copied() {
            Some(slot) => slot,
            None => match is_moving.then(|| self.nearest_outline_slot(pixels_key)).flatten() {
                Some(nearest) => {
                    self.outlines.is_stretched_in_frame = true;
                    self.outlines.work.pictures_stretched += 1;
                    nearest
                }
                None => {
                    let slot: Slot = self.draw_outlines(outlines, w, h, PictureLook { time: None, ..look });
                    self.outlines.slots.insert(pixels_key, slot);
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
        slot
    }

    /// Where the pixels of a picture that plays, or whose parts the page
    /// places, are for this frame: a big glyph of its own, drawn again
    /// in place when the frame's time and part values are not the ones
    /// its pixels show.
    ///
    /// Needed so a picture that moves costs one draw and one texture
    /// write a frame, and no allocation, see `LivePicture`.
    fn live_outline_slot(&mut self, outlines: &Outlines, pixels_key: PixelsKey, look: PictureLook, given: &[PartGiven<'_>]) -> Slot {
        let (_, w, h, _) = pixels_key;
        let frame: u64 = self.frame;
        let shown: u64 = shown_stamp(look.time, given);
        let live: &mut Vec<LivePicture> = &mut self.outlines.live;
        // Its pixels at this time, made for another Image of this frame
        // or left from the frame before: nothing to draw.
        let same: Option<usize> = live.iter().position(|l| l.key == pixels_key && l.shown == shown);
        // Else pixels of an earlier time that no Image of this frame
        // shows: drawn over.
        let found: Option<usize> = same.or_else(|| live.iter().position(|l| l.key == pixels_key && l.used_in_frame != frame));
        let start = std::time::Instant::now();
        let at: usize = match found {
            Some(at) => {
                let entry: &mut LivePicture = &mut live[at];
                if same.is_none()
                    && let Some(kept) = self.big_glyphs.get_mut(&entry.glyph)
                {
                    let pixels: &[u8] = entry.drawer.pixels_given(outlines, w, h, look, given);
                    let (ink_row_bytes, row_bytes): (usize, usize) = (w as usize * 4, kept.width as usize * 4);
                    for row in 0..h as usize {
                        let first: usize = (row + 1) * row_bytes + 4;
                        let out: &mut [u8] = &mut kept.texels[first..first + ink_row_bytes];
                        out.copy_from_slice(&pixels[row * ink_row_bytes..(row + 1) * ink_row_bytes]);
                        straight_from_premultiplied(out);
                    }
                    kept.version = kept.version.wrapping_add(1);
                    entry.shown = shown;
                }
                at
            }
            None => {
                let mut drawer: OutlineDrawer = OutlineDrawer::default();
                let mut rgba: Vec<u8> = drawer.pixels_given(outlines, w, h, look, given).to_vec();
                straight_from_premultiplied(&mut rgba);
                let Some(glyph) = self.keep_big_glyph(&rgba, w, h, 0, 0, true).big_glyph else { return Slot::without_ink(true) };
                self.outlines.live.push(LivePicture { key: pixels_key, shown, glyph, used_in_frame: frame, drawer });
                self.outlines.live.len() - 1
            }
        };
        if same.is_none() {
            self.outlines.work.pictures_drawn += 1;
            self.outlines.work.seconds_drawing += start.elapsed().as_secs_f32();
        }
        let entry: &mut LivePicture = &mut self.outlines.live[at];
        entry.used_in_frame = frame;
        if let Some(kept) = self.big_glyphs.get_mut(&entry.glyph) {
            self.big_glyph_clock += 1;
            kept.shaped_at = self.big_glyph_clock;
        }
        // The ink has one empty texel on every side (`BigGlyph`).
        let (width, height): (f32, f32) = ((w + 2) as f32, (h + 2) as f32);
        Slot { u0: 1.0 / width, v0: 1.0 / height, u1: (w + 1) as f32 / width, v1: (h + 1) as f32 / height, left: 0, top: 0, width: w, height: h, color: true, page: 0, big_glyph: Some(entry.glyph) }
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
        // A picture that stopped playing gives its pixels back, and with
        // them the texture a renderer made for it.
        let frame: u64 = self.frame;
        let (big_glyphs, big_glyph_bytes) = (&mut self.big_glyphs, &mut self.big_glyph_bytes);
        self.outlines.live.retain(|live| {
            let is_kept: bool = frame.saturating_sub(live.used_in_frame) <= LIVE_PICTURE_KEPT_FRAMES && big_glyphs.contains_key(&live.glyph);
            if !is_kept && let Some(kept) = big_glyphs.remove(&live.glyph) {
                *big_glyph_bytes -= kept.texels.len();
            }
            is_kept
        });
        let big_glyphs = &self.big_glyphs;
        self.outlines.slots.retain(|_, slot| slot.big_glyph.is_none_or(|id| big_glyphs.contains_key(&id)));
    }

    /// Drops the slots on color-atlas page `page`, which was emptied for
    /// other pixels.
    pub(crate) fn drop_outline_slots_on(&mut self, page: usize) {
        self.outlines.slots.retain(|_, slot| !slot.is_on_page(page));
    }

    /// The picture `key` names, read from its bytes the first time, and
    /// whether one of its shapes is drawn in `currentColor`.
    fn read_outlines(&mut self, key: ImageKey) -> Option<(Arc<Outlines>, bool)> {
        let OutlinePicture { bytes, read, has_current_color } = self.outlines.pictures.get_mut(key.index())?.as_mut()?;
        if read.is_none() {
            *read = Some(match Outlines::from_bytes(bytes) {
                Ok(outlines) => {
                    // A paint in the page's color, or one that a track
                    // takes to it.
                    let is_current = |paint: &Paint| matches!(paint, Paint::Current { .. } | Paint::Tracked { color: KeyColor::Current, .. });
                    *has_current_color = outlines.commands.iter().any(|c| match c {
                        Command::Fill(fill) => is_current(&fill.paint),
                        Command::Stroke(stroke) => is_current(&stroke.paint),
                        _ => false,
                    }) || outlines.motion.tracks.iter().any(|track| matches!(&track.keys, TrackKeys::PaintColor(_, keys) if keys.iter().any(|key| key.value == KeyColor::Current)));
                    Some(Arc::new(outlines))
                }
                Err(e) => {
                    eprintln!("gogo-text: picture {}: {e}", key.index());
                    None
                }
            });
        }
        read.as_ref().and_then(|r| r.clone()).map(|outlines| (outlines, *has_current_color))
    }

    /// The slot of a picture in a color whose size is nearest the one
    /// `pixels_key` names, a bigger one before a smaller one as near.
    fn nearest_outline_slot(&self, pixels_key: PixelsKey) -> Option<Slot> {
        let (index, w, h, color) = pixels_key;
        let distance = |sw: u32, sh: u32| -> (u32, bool) { (sw.abs_diff(w) + sh.abs_diff(h), sw < w) };
        self.outlines.slots.iter().filter(|((k, _, _, c), _)| *k == index && *c == color).min_by_key(|((_, sw, sh, _), _)| distance(*sw, *sh)).map(|(_, slot)| *slot)
    }

    /// Makes the pixels of `outlines` at `w` x `h` and puts them into the
    /// color atlas, or keeps them as a big glyph when a side is over
    /// `ATLAS_GLYPH_MAX_PX`.
    fn draw_outlines(&mut self, outlines: &Outlines, w: u32, h: u32, look: PictureLook) -> Slot {
        let start = std::time::Instant::now();
        let mut rgba: Vec<u8> = self.outlines.drawer.pixels(outlines, w, h, look).to_vec();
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

/// Draws outlines pictures into pixels, and keeps what a draw needs for
/// the next one: `vello_cpu`'s context, the pixels, the paths and the
/// pose.
///
/// Needed in one place for every renderer, so a picture is the same
/// pixels on the CPU's first frame and the GPU's. And so a picture that
/// plays is drawn every frame with no allocation: a second draw at the
/// size of the first takes none.
#[derive(Default)]
pub struct OutlineDrawer {
    ctx: Option<RenderContext>,
    resources: Option<Resources>,
    pixmap: Option<Pixmap>,
    /// The pixels of a picture kept as pixels (`Command::Pixels`).
    scaled: Vec<u8>,
    /// A shape's path as written, then cut into lines.
    path: BezPath,
    lines: BezPath,
    pose: Pose,
    /// What makes the shape a line covers (`Command::Stroke`), and keeps
    /// that shape's storage for the next line.
    covered: StrokeCtx,
}

impl OutlineDrawer {
    /// The pixels of `outlines` drawn at `w` x `h` as `look` says:
    /// premultiplied sRGB RGBA, row by row. They stand until the next
    /// call.
    pub fn pixels(&mut self, outlines: &Outlines, w: u32, h: u32, look: PictureLook) -> &[u8] {
        self.pixels_given(outlines, w, h, look, &[])
    }

    /// What `pixels` does, with what a page gives the picture's parts
    /// (`part.<id>.<word>`) put over the picture's own pose.
    pub fn pixels_given(&mut self, outlines: &Outlines, w: u32, h: u32, look: PictureLook, given: &[PartGiven<'_>]) -> &[u8] {
        if let [Command::Pixels(sizes)] = outlines.commands.as_slice() {
            self.scaled = scaled_pixels(sizes, w, h);
            return &self.scaled;
        }
        let (w16, h16): (u16, u16) = (w.clamp(1, u16::MAX as u32) as u16, h.clamp(1, u16::MAX as u32) as u16);
        if !self.ctx.as_ref().is_some_and(|c| c.width() == w16 && c.height() == h16) {
            // One thread: an icon takes microseconds, and a thread costs more.
            self.ctx = Some(RenderContext::new_with(w16, h16, RenderSettings { level: Level::new(), num_threads: 0 }));
        }
        if !self.pixmap.as_ref().is_some_and(|p| p.width() == w16 && p.height() == h16) {
            self.pixmap = Some(Pixmap::new(w16, h16));
        }
        match look.time {
            Some(time) => outlines.motion.pose_at(time, &mut self.pose),
            None => outlines.motion.rest_pose(&mut self.pose),
        }
        outlines.motion.give_parts(given, &mut self.pose);
        let OutlineDrawer { ctx, resources, pixmap, path, lines, pose, covered, .. } = self;
        let (ctx, pixmap): (&mut RenderContext, &mut Pixmap) = (ctx.as_mut().expect("made above"), pixmap.as_mut().expect("made above"));
        ctx.reset();
        let [own_w, own_h] = outlines.size;
        let scale: Affine = Affine::scale_non_uniform(w as f64 / own_w.max(f32::MIN_POSITIVE) as f64, h as f64 / own_h.max(f32::MIN_POSITIVE) as f64);
        // The points go in already placed and their curves already cut
        // into lines (`cut_into_lines`): vello_cpu draws in pixels with
        // no transform.
        ctx.reset_transform();
        // What each open group or part is drawn through: from its own
        // space to the pixels drawn, and whether its `End` closes a layer.
        let mut open: [(Affine, bool); MAX_NESTING + 1] = [(scale, false); MAX_NESTING + 1];
        let mut depth: usize = 0;
        // Above zero inside a part that does not show: how many groups and
        // parts are open in it, itself counted.
        let mut unseen: usize = 0;
        let (mut fills_seen, mut strokes_seen): (u16, u16) = (0, 0);
        // How much wider the size shown makes a line that keeps its
        // width.
        let picture_scale: f64 = scale.determinant().abs().sqrt();
        for command in &outlines.commands {
            if unseen > 0 {
                match command {
                    Command::Group(_) | Command::Part(_) => unseen += 1,
                    Command::End => unseen -= 1,
                    // Counted though not drawn: a stroke's number is
                    // its place among all of the picture's strokes, and
                    // a fill's among all of its fills.
                    Command::Stroke(_) => strokes_seen += 1,
                    Command::Fill(_) => fills_seen += 1,
                    Command::Pixels(_) => {}
                }
                continue;
            }
            let to_pixels: Affine = open[depth].0;
            match command {
                Command::Fill(fill) => {
                    set_shape_rule(ctx, &fill.shape);
                    set_paint(ctx, &fill.paint, look, pose, to_pixels);
                    cut_into_lines(&fill.shape, pose.fill_move(FillId(fills_seen)), to_pixels, path, lines);
                    fills_seen += 1;
                    ctx.fill_path(lines);
                    ctx.set_aliasing_threshold(None);
                }
                Command::Stroke(stroke) => {
                    let id: StrokeId = StrokeId(strokes_seen);
                    strokes_seen += 1;
                    ctx.set_fill_rule(Fill::NonZero);
                    ctx.set_aliasing_threshold(stroke.shape.crisp.then_some(127));
                    set_paint(ctx, &stroke.paint, look, pose, to_pixels);
                    path_of(&stroke.shape, pose.stroke_move(id), path);
                    // A line that keeps its width is made in the pixels
                    // drawn, as wide as the picture's own size asks; any
                    // other in its own space, and placed after.
                    let own_scale: f64 = if stroke.keeps_width { picture_scale } else { 1.0 };
                    let dash_offset: f32 = pose.dash_offset(id).unwrap_or(stroke.dash_offset);
                    let dashes: &[f32] = pose.stroke_dashes(id).unwrap_or(&stroke.dashes);
                    let mut style = Stroke::new(pose.stroke_width(id).unwrap_or(stroke.width) as f64 * own_scale)
                        .with_caps(match stroke.cap {
                            outlines::Cap::Butt => Cap::Butt,
                            outlines::Cap::Round => Cap::Round,
                            outlines::Cap::Square => Cap::Square,
                        })
                        .with_join(match stroke.join {
                            outlines::Join::Miter => Join::Miter,
                            outlines::Join::Round => Join::Round,
                            outlines::Join::Bevel => Join::Bevel,
                        })
                        .with_miter_limit(stroke.miter_limit as f64);
                    if dashes.iter().sum::<f32>() > 0.0 {
                        style = style.with_dashes(dash_offset as f64 * own_scale, dashes.iter().map(|dash| *dash as f64 * own_scale));
                    }
                    // How much `to_pixels` grows a length: a curve cut
                    // for the line's own space must be as fine in pixels.
                    let grows: f64 = to_pixels.determinant().abs().sqrt().max(f64::MIN_POSITIVE);
                    if stroke.keeps_width {
                        path.apply_affine(to_pixels);
                        stroke_with(path.iter(), &style, &StrokeOpts::default(), CURVE_TOLERANCE_PX, covered);
                        path.truncate(0);
                        path.extend(covered.output().iter());
                    } else {
                        stroke_with(path.iter(), &style, &StrokeOpts::default(), CURVE_TOLERANCE_PX / grows, covered);
                        path.truncate(0);
                        path.extend(covered.output().iter().map(|element| to_pixels * element));
                    }
                    lines.truncate(0);
                    vello_cpu::kurbo::flatten(&*path, CURVE_TOLERANCE_PX, |element| lines.push(element));
                    ctx.fill_path(lines);
                    ctx.set_aliasing_threshold(None);
                }
                Command::Group(group) => {
                    let has_clip: bool = match &group.clip {
                        Some(shape) => {
                            set_shape_rule(ctx, shape);
                            cut_into_lines(shape, &[], to_pixels, path, lines);
                            true
                        }
                        None => false,
                    };
                    ctx.push_layer(has_clip.then_some(&*lines), None, (group.opacity < 1.0).then_some(group.opacity), None, None);
                    ctx.set_aliasing_threshold(None);
                    depth = (depth + 1).min(MAX_NESTING);
                    open[depth] = (to_pixels, true);
                }
                Command::Part(id) => {
                    let part: PartPose = pose.parts.get(id.index()).copied().unwrap_or(PartPose { transform: gogo_ui::outlines::motion::Affine::IDENTITY, opacity: 1.0 });
                    if part.opacity <= 0.0 {
                        unseen = 1;
                        continue;
                    }
                    let [a, b, c, d, e, f] = part.transform.0;
                    let is_see_through: bool = part.opacity < 1.0;
                    if is_see_through {
                        ctx.push_layer(None, None, Some(part.opacity), None, None);
                    }
                    depth = (depth + 1).min(MAX_NESTING);
                    open[depth] = (to_pixels * Affine::new([a as f64, b as f64, c as f64, d as f64, e as f64, f as f64]), is_see_through);
                }
                Command::End => {
                    if open[depth].1 {
                        ctx.pop_layer();
                    }
                    depth = depth.saturating_sub(1);
                }
                // Alone in a picture, drawn above; never with other commands.
                Command::Pixels(_) => {}
            }
        }
        ctx.flush();
        // A draw before this one left its pixels here.
        pixmap.data_as_u8_slice_mut().fill(0);
        ctx.render(&mut *pixmap, resources.get_or_insert_with(Resources::new));
        pixmap.data_as_u8_slice()
    }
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

/// Makes `paint` what `ctx` fills with. `pose`: what the picture's
/// tracks give a paint they change. `to_pixels`: from the space the
/// painted shape is in to the pixels drawn, for a gradient.
fn set_paint(ctx: &mut RenderContext, paint: &Paint, look: PictureLook, pose: &Pose, to_pixels: Affine) {
    match paint {
        Paint::Tracked { .. } => {
            ctx.reset_paint_transform();
            let [r, g, b, a] = paint.tracked_color(pose, current_color(look)).map_or([0; 4], |c| c.0);
            ctx.set_paint(AlphaColor::<Srgb>::from_rgba8(r, g, b, a));
        }
        Paint::Solid(c) => {
            ctx.reset_paint_transform();
            ctx.set_paint(AlphaColor::<Srgb>::from_rgba8(c.0[0], c.0[1], c.0[2], c.0[3]));
        }
        Paint::Current { opacity } => {
            ctx.reset_paint_transform();
            let [r, g, b, _] = current_color(look).0;
            ctx.set_paint(AlphaColor::<Srgb>::from_rgba8(r, g, b, (opacity.clamp(0.0, 1.0) * 255.0).round() as u8));
        }
        Paint::Linear(g) => {
            let gradient = Gradient::new_linear((g.start[0] as f64, g.start[1] as f64), (g.end[0] as f64, g.end[1] as f64));
            set_gradient(ctx, gradient, &g.stops, to_pixels);
        }
        Paint::Radial(g) => {
            let gradient = Gradient::new_two_point_radial((g.focal.center[0] as f64, g.focal.center[1] as f64), g.focal.radius, (g.outer.center[0] as f64, g.outer.center[1] as f64), g.outer.radius);
            set_gradient(ctx, gradient, &g.stops, to_pixels);
        }
    }
}

fn set_shape_rule(ctx: &mut RenderContext, shape: &Shape) {
    ctx.set_fill_rule(if shape.even_odd { Fill::EvenOdd } else { Fill::NonZero });
    // Half covered or more is a whole pixel: SVG's `crispEdges`.
    ctx.set_aliasing_threshold(shape.crisp.then_some(127));
}

/// `to_pixels`: from the space the gradient's shape is in (the picture's
/// own pixels, or its part's space) to the pixels drawn.
fn set_gradient(ctx: &mut RenderContext, mut gradient: Gradient, stops: &Stops, to_pixels: Affine) {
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
    ctx.set_paint_transform(to_pixels * Affine::new([a as f64, b as f64, c as f64, d as f64, e as f64, f as f64]));
    ctx.set_paint(gradient);
}

/// How far, in pixels drawn, a curve may stray from the lines it is
/// cut into.
///
/// Needed because vello_cpu cuts curves 0.25 pixels off by itself, inside
/// them: a 16-pixel circle's edge came out a third lighter than resvg
/// draws it. Cut this fine before it, an edge is where the curve is.
const CURVE_TOLERANCE_PX: f64 = 0.02;

/// Puts `shape`'s path into `lines`, in the pixels drawn (`to_pixels`
/// from the shape's own space), its curves cut into lines
/// `CURVE_TOLERANCE_PX` close. `path` is the caller's too: both are kept
/// between calls for their memory.
fn cut_into_lines(shape: &Shape, moves: &[f32], to_pixels: Affine, path: &mut BezPath, lines: &mut BezPath) {
    path_of(shape, moves, path);
    path.apply_affine(to_pixels);
    lines.truncate(0);
    vello_cpu::kurbo::flatten(&*path, CURVE_TOLERANCE_PX, |element| lines.push(element));
}

/// Fills `path` with the path of `shape`, in the shape's own space.
/// `moves`: how far each point is from where the shape has it, the x
/// and the y of each in turn (`Pose::fill_move`); empty for the shape
/// as it is.
fn path_of(shape: &Shape, moves: &[f32], path: &mut BezPath) {
    path.truncate(0);
    let moved = |at: usize| moves.get(at).copied().unwrap_or(0.0);
    let mut points = shape.path.points.iter().enumerate().map(|(at, p)| ((p[0] + moved(at * 2)) as f64, (p[1] + moved(at * 2 + 1)) as f64));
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
        let outlines: Outlines = Outlines::still([256.0, 256.0], vec![Command::Fill(fill)]);
        let rgba: Vec<u8> = OutlineDrawer::default().pixels(&outlines, 256, 256, PictureLook::AT_REST).to_vec();
        let paint: f64 = rgba.as_chunks::<4>().0.iter().map(|pixel| f64::from(pixel[3]) / 255.0).sum();
        // The cubics bulge out of the circle by 0.027 % of its radius at
        // most: a few hundredths of a percent more area.
        let area: f64 = std::f64::consts::PI * f64::from(r * r);
        let apart: f64 = (paint - area) / area * 100.0;
        assert!(apart.abs() < 0.1, "{apart:+.3} % of the circle's area");
    }
}
