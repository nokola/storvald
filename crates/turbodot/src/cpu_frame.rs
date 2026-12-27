//! A program's draw lists drawn on the CPU: the picture a window shows
//! until the GPU's first frame is ready
//! (`DrawWith::CpuThenGpuOnWindows`).
//!
//! Needed because a graphics card's driver takes about 300 ms to start,
//! and a page is laid out and drawn here in 10: the window opens with
//! its page in it.
//!
//! Boxes go through vello_cpu. Letters are copied from the text engine's
//! own sheets, so they are the letters the GPU draws after: nothing
//! moves when the GPU's frame replaces the CPU's.
//!
//! Draws in the lists' order: letters wait, and are copied in before a
//! box that covers them is drawn.
//!
//! Pictures made of outlines (an SVG) are letters too: the text engine
//! makes their pixels into its color atlas, and they are copied as an
//! emoji is.
//!
//! Not drawn (`NotDrawn`): other pictures, gradients, arcs, stretched text,
//! carets and selections, everything turned, swung or wedge-clipped,
//! surfaces, letters too big for a sheet. They show with the GPU's first
//! frame.

use gogo_text::{Atlas, GlyphQuad, RichInLabel, RunRect, RunRectKind, TextEngine, TextPx};
use gogo_ui::draw::{ClipText, Draw, Mark, TextAlign, area_px_box, cut_path, line_px_box, stroke_px};
use gogo_ui::locale::Locale;
use gogo_ui::page::{NO_STR, Page};
use gogo_ui::{Px, PxPerEpx, RectEpx, TaskMark, WholeSizePx};
use gogo_wgpu::DrawLists;
use vello_cpu::color::{AlphaColor, Srgb};
use vello_cpu::kurbo::{BezPath, Circle, Rect, RoundedRect, RoundedRectRadii, Shape, Stroke};
use vello_cpu::{Level, Pixmap, RasterizerSettings, RenderContext, RenderSettings, Resources, TargetInit};

use crate::app::App;
use crate::picture::{Buf_Straight_Srgb_4xU8_RGBA, Picture};
use crate::Program;

/// How many draw commands of a frame the CPU has no drawing for, by
/// kind.
///
/// Needed for one start line that names them: a page that has some shows
/// them only when the GPU's first frame comes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct NotDrawn {
    pub pictures: u32,
    pub gradients: u32,
    pub arcs: u32,
    pub stretched_texts: u32,
    pub carets_and_selections: u32,
    /// Commands between a turn's, a swing's or a wedge clip's push and
    /// its pop, boxes and texts alike.
    pub turned_swung_or_wedged: u32,
    pub surfaces: u32,
    /// Letters too big for a sheet, which the engine keeps one by one.
    pub big_letters: u32,
}

impl NotDrawn {
    /// The kinds that were not drawn with their counts, as a line's
    /// words; None when everything was drawn.
    #[cfg(any(feature = "window", test))]
    pub(crate) fn line(&self) -> Option<String> {
        let kinds: [(&str, u32); 8] = [
            ("pictures", self.pictures),
            ("gradients", self.gradients),
            ("arcs", self.arcs),
            ("stretched texts", self.stretched_texts),
            ("carets and selections", self.carets_and_selections),
            ("turned, swung or wedge-clipped", self.turned_swung_or_wedged),
            ("surfaces", self.surfaces),
            ("big letters", self.big_letters),
        ];
        let named: Vec<String> = kinds.iter().filter(|(_, count)| *count > 0).map(|(kind, count)| format!("{count} {kind}")).collect();
        (!named.is_empty()).then(|| named.join(", "))
    }
}

/// What one CPU frame did.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct CpuFrameFacts {
    pub letters: usize,
    /// Times the boxes were rendered: one, and one more for each box
    /// that covers letters drawn before it.
    pub parts: usize,
    pub not_drawn: NotDrawn,
}

/// One letter to copy from the engine's sheets, and the pixels it may
/// show in (left, top, right, bottom).
struct Letter {
    quad: GlyphQuad,
    color: [u8; 4],
    clip: [i32; 4],
    /// `color` tints the texels' colors too: a picture's `tint=`. An
    /// emoji takes the text color's alpha alone.
    is_tint: bool,
}

/// Draws a program's draw lists into a picture on the CPU, frame after
/// frame.
///
/// Keeps vello_cpu's context and the picture between frames of one size.
///
/// The picture is in Windows' byte order: rows from the top, four bytes
/// a pixel, blue, green, red, then 255.
pub(crate) struct CpuRenderer {
    ctx: Option<RenderContext>,
    resources: Resources,
    picture: Option<Pixmap>,
    background: [u8; 3],
    scale: f32,
    /// Clips pushed, each already cut to the ones under it.
    clips: Vec<[i32; 4]>,
    /// Letters not yet copied in, and the box around each text of them.
    waiting: Vec<Letter>,
    /// What shows of it: a letter outside its clip is in none.
    waiting_boxes: Vec<[i32; 4]>,
    quads: Vec<GlyphQuad>,
    /// One rich label's underlines and backgrounds.
    run_rects: Vec<RunRect>,
    /// A `clip_text=path` text shortened to its box (`cut_path`).
    cut_text: String,
    facts: CpuFrameFacts,
}

/// A picture of the CPU's, taken out of its renderer (`CpuRenderer::take_picture`).
///
/// Needed because the first one is copied into the window from inside a call to
/// Windows, where the renderer is out of reach. Handed over whole: a copy of it
/// would be 14 MB for a window of 2400 by 1500, 2 ms of every start.
#[cfg(feature = "window")]
pub(crate) struct CpuPicture(Pixmap);

#[cfg(feature = "window")]
impl CpuPicture {
    /// Its bytes in Windows' order, rows from the top.
    pub(crate) fn bgrx(&self) -> &[u8] {
        self.0.data_as_u8_slice()
    }

    /// Its width and its height.
    pub(crate) fn size(&self) -> (i32, i32) {
        (i32::from(self.0.width()), i32::from(self.0.height()))
    }
}

/// `color` for a picture in Windows' byte order: blue where vello_cpu
/// writes red.
fn vello_color(color: [u8; 4]) -> AlphaColor<Srgb> {
    AlphaColor::from_rgba8(color[2], color[1], color[0], color[3])
}

/// The GPU renderer's `px`: the near corner snaps, the size stays.
fn px(r: &RectEpx, scale: f32) -> [f32; 4] {
    [(r.x.0 * scale).round(), (r.y.0 * scale).round(), r.w.0 * scale, r.h.0 * scale]
}

/// A box with round corners, `inset` inside `r` on every side.
fn rounded(r: [f32; 4], radii: [f32; 4], inset: f32) -> RoundedRect {
    let rect: Rect = Rect::new((r[0] + inset) as f64, (r[1] + inset) as f64, (r[0] + r[2] - inset) as f64, (r[1] + r[3] - inset) as f64);
    let limit: f32 = (r[2].min(r[3]) / 2.0 - inset).max(0.0);
    let each = |radius: f32| -> f64 { (radius - inset).clamp(0.0, limit) as f64 };
    RoundedRect::from_rect(rect, RoundedRectRadii::new(each(radii[0]), each(radii[1]), each(radii[2]), each(radii[3])))
}

impl CpuRenderer {
    pub(crate) fn new() -> CpuRenderer {
        CpuRenderer { ctx: None, resources: Resources::new(), picture: None, background: [0; 3], scale: 1.0, clips: Vec::new(), waiting: Vec::new(), waiting_boxes: Vec::new(), quads: Vec::new(), run_rects: Vec::new(), cut_text: String::new(), facts: CpuFrameFacts::default() }
    }

    /// The last frame's picture: its bytes in Windows' order, its width
    /// and its height. None before the first `draw`.
    pub(crate) fn picture(&self) -> Option<(&[u8], u32, u32)> {
        self.picture.as_ref().map(|picture| (picture.data_as_u8_slice(), picture.width() as u32, picture.height() as u32))
    }

    /// The last frame's picture, taken out. Give it back (`keep_picture`)
    /// before the next `draw`, which makes another else.
    #[cfg(feature = "window")]
    pub(crate) fn take_picture(&mut self) -> Option<CpuPicture> {
        self.picture.take().map(CpuPicture)
    }

    #[cfg(feature = "window")]
    pub(crate) fn keep_picture(&mut self, picture: CpuPicture) {
        self.picture = Some(picture.0);
    }

    /// Draws `lists` into a picture of `size` over `background`: one
    /// frame.
    ///
    /// WARNING: a picture is at most 65,535 pixels a side, vello_cpu's
    /// limit; a bigger `size` is cut to it.
    ///
    /// Returns what the frame drew and what it left out.
    pub(crate) fn draw(&mut self, lists: &dyn DrawLists, text: &mut TextEngine, locale: Option<&Locale>, px_per_epx: PxPerEpx, size: WholeSizePx, background: [u8; 3]) -> CpuFrameFacts {
        let (width, height): (u16, u16) = (size.w.clamp(1, u16::MAX as u32) as u16, size.h.clamp(1, u16::MAX as u32) as u16);
        if !self.picture.as_ref().is_some_and(|picture| picture.width() == width && picture.height() == height) {
            self.picture = Some(Pixmap::new(width, height));
            // One thread: a page's boxes take under a millisecond.
            self.ctx = Some(RenderContext::new_with(width, height, RenderSettings { level: Level::new(), num_threads: 0 }));
        }
        self.ctx.as_mut().expect("made above").reset();
        self.background = background;
        self.scale = px_per_epx.0;
        self.clips.clear();
        self.waiting.clear();
        self.waiting_boxes.clear();
        self.facts = CpuFrameFacts::default();
        text.start_frame();
        lists.for_each_list(&mut |draws: &[Draw], page: &Page| self.draw_list(draws, page, text, locale, px_per_epx));
        self.render_part(text);
        self.facts
    }

    fn ctx(&mut self) -> &mut RenderContext {
        self.ctx.as_mut().expect("`draw` made it")
    }

    /// The pixels a draw may show in now: the innermost clip, else the
    /// whole picture.
    fn clip(&self) -> [i32; 4] {
        let whole: [i32; 4] = self.picture.as_ref().map_or([0; 4], |picture| [0, 0, picture.width() as i32, picture.height() as i32]);
        self.clips.last().copied().unwrap_or(whole)
    }

    /// One page's list.
    fn draw_list(&mut self, draws: &[Draw], page: &Page, text: &mut TextEngine, locale: Option<&Locale>, px_per_epx: PxPerEpx) {
        let scale: f32 = self.scale;
        let clips_before: usize = self.clips.len();
        // How deep the list is inside turns, swings and wedge clips:
        // nothing in them is drawn, a box drawn unturned would sit in a
        // wrong place.
        let mut turned_depth: u32 = 0;
        let mut i: usize = 0;
        while i < draws.len() {
            let d: &Draw = &draws[i];
            i += 1;
            match d {
                Draw::RotatePush { .. } | Draw::TurnPush { .. } | Draw::WedgePush { .. } => {
                    turned_depth += 1;
                    continue;
                }
                Draw::RotatePop | Draw::TurnPop | Draw::WedgePop => {
                    turned_depth = turned_depth.saturating_sub(1);
                    continue;
                }
                Draw::Gradient { stops, .. } => {
                    // Its stops follow it in the list.
                    i += *stops as usize;
                    self.facts.not_drawn.gradients += 1;
                    continue;
                }
                _ => {}
            }
            if d.draws_nothing() {
                continue;
            }
            if turned_depth > 0 && !matches!(d, Draw::ClipPush(_) | Draw::ClipPop) {
                self.facts.not_drawn.turned_swung_or_wedged += 1;
                continue;
            }
            match d {
                // Placed by gogo's rules from epx to pixels, as the GPU
                // places them (`gogo_ui::draw`): a box as an area, its
                // border as a stroke, a line by `line_px_box`. WARNING: a
                // new draw uses them too, never rounding of its own.
                Draw::Quad { rect, color, corner, border, border_color } => {
                    let radius: f32 = corner.0 * scale;
                    self.fill_box(area_px_box(rect, scale), [radius; 4], color.0, stroke_px(*border, scale), border_color.0, text);
                }
                Draw::QuadCorners { rect, color, corners, border, border_color } => {
                    self.fill_box(area_px_box(rect, scale), corners.map(|corner| corner.0 * scale), color.0, stroke_px(*border, scale), border_color.0, text);
                }
                Draw::Line { rect, color, side } => {
                    self.fill_box(line_px_box(rect, *side, scale), [0.0; 4], color.0, 0.0, [0; 4], text);
                }
                Draw::Circle { rect, color, border, border_color } => {
                    let r: [f32; 4] = px(rect, scale);
                    self.before_box(r, text);
                    let radius: f32 = r[2].min(r[3]) / 2.0;
                    let center: (f64, f64) = ((r[0] + r[2] / 2.0) as f64, (r[1] + r[3] / 2.0) as f64);
                    let border: f32 = border.0 * scale;
                    if color.0[3] > 0 {
                        // Under an edge that shows, the fill goes to the
                        // circle's rim: no seam between the two. An edge
                        // of a clear color leaves the fill inside it, as
                        // the GPU's renderer draws it (a picked Radio's
                        // dot).
                        let fill_radius: f32 = if border_color.0[3] == 0 { (radius - border.max(0.0)).max(0.0) } else { radius };
                        self.ctx().set_paint(vello_color(color.0));
                        self.ctx().fill_path(&Circle::new(center, fill_radius as f64).to_path(0.1));
                    }
                    if border > 0.0 && border_color.0[3] > 0 {
                        self.ctx().set_paint(vello_color(border_color.0));
                        self.ctx().set_stroke(Stroke::new(border as f64));
                        self.ctx().stroke_path(&Circle::new(center, (radius - border / 2.0).max(0.0) as f64).to_path(0.1));
                    }
                }
                Draw::ClipPush(rect) => {
                    let r: [f32; 4] = area_px_box(rect, scale);
                    let outer: [i32; 4] = self.clip();
                    let inner: [i32; 4] = [(r[0].floor() as i32).max(outer[0]), (r[1].floor() as i32).max(outer[1]), ((r[0] + r[2]).ceil() as i32).min(outer[2]), ((r[1] + r[3]).ceil() as i32).min(outer[3])];
                    self.push_clip(inner);
                    self.clips.push(inner);
                }
                Draw::ClipPop => {
                    if self.clips.len() > clips_before {
                        self.ctx().pop_clip();
                        self.clips.pop();
                    }
                }
                Draw::Text { rect, text: text_id, key, font_size, color, halign, valign, wrap, font, clip } => {
                    // The GPU renderer's own placing of a text
                    // (`gogo_wgpu`'s `prepare`), so the letters land on
                    // the same pixels.
                    let shown: &str = gogo_ui::locale::display(page, locale, *text_id, *key);
                    let font_key: Option<&str> = if *font == NO_STR { None } else { Some(page.str(*font)) };
                    let r: [f32; 4] = px(rect, scale);
                    let size: TextPx = TextPx::from_epx(*font_size, px_per_epx).spaced(gogo_ui::draw::text_letter_spacing(draws, i - 1) * px_per_epx);
                    let mut cut: String = std::mem::take(&mut self.cut_text);
                    let s: &str = if *clip == ClipText::Path { cut_path(shown, r[2], |t| text.measure(t, size, None, font_key).w.0, &mut cut) } else { shown };
                    let max_w: Option<Px> = if *wrap { Some(Px(r[2])) } else { None };
                    let align: u8 = match (*wrap, *halign) {
                        (false, TextAlign::Start) => 0,
                        (_, halign) => halign as u8,
                    };
                    let text_height: f32 = text.measure(s, size, max_w, font_key).h.0;
                    let y: f32 = match valign {
                        TextAlign::Start => r[1],
                        TextAlign::Center => r[1] + (r[3] - text_height) / 2.0,
                        TextAlign::End => r[1] + r[3] - text_height,
                    };
                    let clip: [i32; 4] = self.clip();
                    let mut quads: Vec<GlyphQuad> = std::mem::take(&mut self.quads);
                    quads.clear();
                    text.shape_visible_into(s, size, max_w, font_key, Px(r[0]), Px(y), Px(r[2]), align, Px(clip[1] as f32), Px(clip[3] as f32), &mut quads);
                    // This text's letters get a box of their own.
                    self.waiting_boxes.push([i32::MAX, i32::MAX, i32::MIN, i32::MIN]);
                    for quad in &quads {
                        if quad.big_glyph.is_some() {
                            self.facts.not_drawn.big_letters += 1;
                            continue;
                        }
                        self.add_letter(*quad, color.0, clip, false);
                    }
                    self.quads = quads;
                    self.cut_text = cut;
                }
                Draw::RichText { rect, rich, font_size, scale: format_scale, color, halign, valign, wrap, font } => {
                    // As a plain text above, each run in its format.
                    let rich = page.rich(*rich);
                    let font_key: Option<&str> = if *font == NO_STR { None } else { Some(page.str(*font)) };
                    let r: [f32; 4] = px(rect, scale);
                    let in_label: RichInLabel<'_> = RichInLabel { rich, size: TextPx::from_epx(*font_size, px_per_epx), font: font_key, px_per_epx, scale: *format_scale };
                    let max_w: Option<Px> = if *wrap { Some(Px(r[2])) } else { None };
                    let align: u8 = match (*wrap, *halign) {
                        (false, TextAlign::Start) => 0,
                        (_, halign) => halign as u8,
                    };
                    let text_height: f32 = text.measure_rich(in_label, max_w).h.0;
                    let y: f32 = match valign {
                        TextAlign::Start => r[1],
                        TextAlign::Center => r[1] + (r[3] - text_height) / 2.0,
                        TextAlign::End => r[1] + r[3] - text_height,
                    };
                    let clip: [i32; 4] = self.clip();
                    let mut quads: Vec<GlyphQuad> = std::mem::take(&mut self.quads);
                    let mut run_rects: Vec<RunRect> = std::mem::take(&mut self.run_rects);
                    quads.clear();
                    run_rects.clear();
                    text.shape_rich_into(in_label, max_w, Px(r[0]), Px(y), Px(r[2]), align, &mut quads, &mut run_rects);
                    // Under the letters: every background, then every
                    // underline, then each line through words
                    // (`~~words~~`). The letters are copied in after the
                    // boxes, so a line through them is under them too: in
                    // their own color it looks the same.
                    for kind in [RunRectKind::Background, RunRectKind::Underline, RunRectKind::Strikethrough] {
                        for run_rect in run_rects.iter().filter(|run_rect| run_rect.kind == kind) {
                            let format = rich.format(run_rect.format);
                            let fill = if kind == RunRectKind::Background { format.background_in(*color) } else { Some(format.color_in(*color)) };
                            if let Some(fill) = fill {
                                self.fill_box([run_rect.x.0, run_rect.y.0, run_rect.w.0, run_rect.h.0], [0.0; 4], fill.0, 0.0, [0; 4], text);
                            }
                        }
                    }
                    // A task's box in a line (Markdown's `- [ ]`), as the
                    // GPU's renderer draws it.
                    if rich.boxes().iter().any(|line_box| line_box.task.is_some()) {
                        for run_rect in run_rects.iter() {
                            let RunRectKind::LineBox(index) = run_rect.kind else { continue };
                            let Some(line_box) = rich.boxes().get(index as usize) else { continue };
                            let Some(mark) = line_box.task.filter(|_| !line_box.is_node()) else { continue };
                            let ink: [u8; 4] = rich.format(rich.format_at(line_box.at as usize)).color_in(*color).0;
                            let box_rect: [f32; 4] = [run_rect.x.0, run_rect.y.0, run_rect.w.0, run_rect.h.0];
                            let line: f32 = (run_rect.w.0 * TaskMark::LINE_SHARE).max(1.0);
                            self.fill_box(box_rect, [line_box.corner.0 * scale * *format_scale; 4], [0; 4], line, ink, text);
                            if mark == TaskMark::Done {
                                self.draw_mark(box_rect, Mark::Check, ink, (box_rect[2] * gogo_ui::draw::CHECK_MARK_LINE_SHARE).max(1.0));
                            }
                        }
                    }
                    self.waiting_boxes.push([i32::MAX, i32::MAX, i32::MIN, i32::MIN]);
                    for quad in &quads {
                        if quad.big_glyph.is_some() {
                            self.facts.not_drawn.big_letters += 1;
                            continue;
                        }
                        self.add_letter(*quad, rich.format(quad.format).color_in(*color).0, clip, false);
                    }
                    self.quads = quads;
                    self.run_rects = run_rects;
                }
                Draw::Image { rect, image, tint, fit, .. } if text.has_outlines(*image) => {
                    // As the GPU renderer draws it: the whole picture's
                    // pixels at the size shown, the part its fit shows.
                    let r: [f32; 4] = area_px_box(rect, scale);
                    let Some(size) = text.outlines_size(*image) else { continue };
                    let (whole, shown) = fit.place(r, size);
                    // At rest: a picture at a time has pixels of its
                    // own, as a big letter has, and this frame draws
                    // none of those. A picture that plays shows its
                    // motion from the first frame the GPU draws.
                    let look: gogo_ui::PictureLook = match i.checked_sub(2).map(|before| &draws[before]) {
                        Some(Draw::PictureLook { look }) => *look,
                        _ => gogo_ui::PictureLook::AT_REST,
                    };
                    let at_rest = gogo_ui::PictureLook { time: None, ..look };
                    // Its parts as written too: what the page gives
                    // them makes pixels of its own as well.
                    let Some(glyph) = text.outline_quad(*image, whole, at_rest, &[]) else { continue };
                    if glyph.big_glyph.is_some() {
                        self.facts.not_drawn.big_letters += 1;
                        continue;
                    }
                    let ([x, y, w, h], uv) = glyph.shown_part(shown);
                    let quad: GlyphQuad = GlyphQuad { x: Px(x.round()), y: Px(y.round()), w: Px(w.round()), h: Px(h.round()), uv, ..glyph };
                    let clip: [i32; 4] = self.clip();
                    self.waiting_boxes.push([i32::MAX, i32::MAX, i32::MIN, i32::MIN]);
                    // A picture with a color of its own drew that color
                    // into its pixels: only the fade is left to apply.
                    let fade: [u8; 4] = if look.current_color.is_some() { [255, 255, 255, tint.0[3]] } else { tint.0 };
                    self.add_letter(quad, fade, clip, true);
                }
                Draw::Image { .. } => self.facts.not_drawn.pictures += 1,
                Draw::Mark { rect, mark, color, thickness } => {
                    let r: [f32; 4] = px(rect, scale);
                    self.before_box(r, text);
                    self.draw_mark(r, *mark, color.0, thickness.0 * scale);
                }
                Draw::Arc { .. } => self.facts.not_drawn.arcs += 1,
                Draw::TextStretch { .. } => self.facts.not_drawn.stretched_texts += 1,
                Draw::Caret { .. } | Draw::Selection { .. } | Draw::SelHandles { .. } => self.facts.not_drawn.carets_and_selections += 1,
                Draw::Surface { .. } | Draw::GpuSurface { .. } => self.facts.not_drawn.surfaces += 1,
                // Handled before this match.
                Draw::Gradient { .. } | Draw::GradientStop { .. } | Draw::PictureLook { .. } | Draw::TextLook { .. } | Draw::PicturePart { .. } | Draw::RotatePush { .. } | Draw::RotatePop | Draw::TurnPush { .. } | Draw::TurnPop | Draw::WedgePush { .. } | Draw::WedgePop => {}
            }
        }
        // A list that ends inside a clip must not clip the next page.
        while self.clips.len() > clips_before {
            self.ctx().pop_clip();
            self.clips.pop();
        }
    }

    fn push_clip(&mut self, clip: [i32; 4]) {
        self.ctx().push_clip_rect(&Rect::new(clip[0] as f64, clip[1] as f64, clip[2].max(clip[0]) as f64, clip[3].max(clip[1]) as f64));
    }

    /// Renders the boxes recorded so far over the picture, then copies the
    /// waiting letters in. The first part of a frame starts from the
    /// background color.
    fn render_part(&mut self, text: &TextEngine) {
        let [red, green, blue]: [u8; 3] = self.background;
        let target_init: TargetInit = if self.facts.parts == 0 { TargetInit::Clear(vello_color([red, green, blue, 255])) } else { TargetInit::SrcOver };
        let (Some(ctx), Some(picture)) = (self.ctx.as_mut(), self.picture.as_mut()) else { return };
        ctx.flush();
        ctx.render_with(&mut *picture, &mut self.resources, RasterizerSettings { target_init, ..RasterizerSettings::default() });
        self.facts.parts += 1;
        let width: i32 = picture.width() as i32;
        let bytes: &mut [u8] = picture.data_as_u8_slice_mut();
        for letter in &self.waiting {
            let atlas: &Atlas = if letter.quad.color { text.color_atlas() } else { text.atlas() };
            copy_letter(bytes, width, atlas, letter);
        }
        self.facts.letters += self.waiting.len();
        self.waiting.clear();
        self.waiting_boxes.clear();
    }

    /// Before a box at `r` is recorded: when it covers letters that
    /// wait, they are copied in first, with every box recorded before
    /// it.
    ///
    /// Needed because the letters are copied in after vello_cpu has
    /// rendered: a box drawn after a text (a dialog over a page) would
    /// come out under that text's letters.
    fn before_box(&mut self, r: [f32; 4], text: &TextEngine) {
        if !self.is_over_letters(r) {
            return;
        }
        self.render_part(text);
        self.ctx().reset();
        // The clips of the list go on for the boxes that follow.
        for index in 0..self.clips.len() {
            let clip: [i32; 4] = self.clips[index];
            self.push_clip(clip);
        }
    }

    /// Whether what shows of a box at `r` covers letters that wait.
    fn is_over_letters(&self, r: [f32; 4]) -> bool {
        let clip: [i32; 4] = self.clip();
        let (left, top, right, bottom): (i32, i32, i32, i32) = ((r[0].floor() as i32).max(clip[0]), (r[1].floor() as i32).max(clip[1]), ((r[0] + r[2]).ceil() as i32).min(clip[2]), ((r[1] + r[3]).ceil() as i32).min(clip[3]));
        self.waiting_boxes.iter().any(|w| left < w[2] && right > w[0] && top < w[3] && bottom > w[1])
    }

    fn fill_box(&mut self, r: [f32; 4], radii: [f32; 4], color: [u8; 4], border: f32, border_color: [u8; 4], text: &TextEngine) {
        if r[2] <= 0.0 || r[3] <= 0.0 {
            return;
        }
        self.before_box(r, text);
        let is_square: bool = radii.iter().all(|radius| *radius <= 0.0);
        if color[3] > 0 {
            self.ctx().set_paint(vello_color(color));
            if is_square {
                self.ctx().fill_rect(&Rect::new(r[0] as f64, r[1] as f64, (r[0] + r[2]) as f64, (r[1] + r[3]) as f64));
            } else {
                self.ctx().fill_path(&rounded(r, radii, 0.0).to_path(0.1));
            }
        }
        if border > 0.0 && border_color[3] > 0 {
            self.ctx().set_paint(vello_color(border_color));
            self.ctx().set_stroke(Stroke::new(border as f64));
            self.ctx().stroke_path(&rounded(r, radii, border / 2.0).to_path(0.1));
        }
    }

    /// `mark` across `r` in `color`, its strokes `thickness` wide
    /// (`Draw::Mark`, a task done in Markdown), as the GPU's renderer draws
    /// it: two strokes through its points.
    #[cold]
    #[inline(never)]
    fn draw_mark(&mut self, r: [f32; 4], mark: Mark, color: [u8; 4], thickness: f32) {
        let mut path: BezPath = BezPath::new();
        for (index, [x, y]) in mark.points().into_iter().enumerate() {
            let point = ((r[0] + x * r[2]) as f64, (r[1] + y * r[3]) as f64);
            if index == 0 { path.move_to(point) } else { path.line_to(point) }
        }
        self.ctx().set_paint(vello_color(color));
        self.ctx().set_stroke(Stroke::new(thickness as f64));
        self.ctx().stroke_path(&path);
    }

    /// A letter of the text whose box was pushed last. One that `clip` hides
    /// is dropped.
    ///
    /// Needed so a name cut off at the side pane's edge is not under the box
    /// beside it: each box over waiting letters renders the boxes once more
    /// (`before_box`), 1 to 2 ms of a window's first picture.
    fn add_letter(&mut self, quad: GlyphQuad, color: [u8; 4], clip: [i32; 4], is_tint: bool) {
        let (x, y): (i32, i32) = (quad.x.0 as i32, quad.y.0 as i32);
        let (left, top): (i32, i32) = (x.max(clip[0]), y.max(clip[1]));
        let (right, bottom): (i32, i32) = ((x + quad.w.0 as i32).min(clip[2]), (y + quad.h.0 as i32).min(clip[3]));
        if left >= right || top >= bottom {
            return;
        }
        if let Some(b) = self.waiting_boxes.last_mut() {
            *b = [b[0].min(left), b[1].min(top), b[2].max(right), b[3].max(bottom)];
        }
        self.waiting.push(Letter { quad, color, clip, is_tint });
    }
}

/// Copies one letter's texels from its sheet page into the picture,
/// tinted, over what is there.
fn copy_letter(picture: &mut [u8], width: i32, atlas: &Atlas, letter: &Letter) {
    let quad: &GlyphQuad = &letter.quad;
    let side: i32 = atlas.side() as i32;
    let sheet_side: f32 = atlas.sheet_side() as f32;
    // The quad's uv is into the page's sheet: back to the page's own
    // texels.
    let (_, page_x, page_y): (usize, u32, u32) = atlas.page_place(quad.page as usize);
    let texel_x: i32 = (quad.uv[0] * sheet_side).round() as i32 - page_x as i32;
    let texel_y: i32 = (quad.uv[1] * sheet_side).round() as i32 - page_y as i32;
    let texels: &[u8] = atlas.page(quad.page as usize);
    let bytes: usize = atlas.texel_bytes() as usize;
    let (left, top): (i32, i32) = (quad.x.0 as i32, quad.y.0 as i32);
    let (w, h): (i32, i32) = (quad.w.0 as i32, quad.h.0 as i32);
    let x0: i32 = left.max(letter.clip[0]);
    let x1: i32 = (left + w).min(letter.clip[2]);
    let y0: i32 = top.max(letter.clip[1]);
    let y1: i32 = (top + h).min(letter.clip[3]);
    // The picture is in Windows' byte order: blue first.
    let [blue, green, red, alpha]: [u32; 4] = [letter.color[2], letter.color[1], letter.color[0], letter.color[3]].map(u32::from);
    for y in y0..y1 {
        let texel_row: usize = ((texel_y + (y - top)) * side) as usize;
        let row: usize = (y * width) as usize;
        for x in x0..x1 {
            let texel: usize = (texel_row + (texel_x + (x - left)) as usize) * bytes;
            let at: usize = (row + x as usize) * 4;
            let (cover, source): (u32, [u32; 3]) = if bytes == 1 {
                (texels[texel] as u32 * alpha / 255, [blue, green, red])
            } else if letter.is_tint {
                // A picture: its own colors times its tint.
                (texels[texel + 3] as u32 * alpha / 255, [texels[texel + 2] as u32 * blue / 255, texels[texel + 1] as u32 * green / 255, texels[texel] as u32 * red / 255])
            } else {
                // An emoji: its own colors, the text's alpha only.
                (texels[texel + 3] as u32 * alpha / 255, [texels[texel + 2] as u32, texels[texel + 1] as u32, texels[texel] as u32])
            };
            if cover == 0 {
                continue;
            }
            let keep: u32 = 255 - cover;
            for channel in 0..3 {
                picture[at + channel] = ((source[channel] * cover + picture[at + channel] as u32 * keep + 127) / 255) as u8;
            }
            picture[at + 3] = (cover + picture[at + 3] as u32 * keep / 255).min(255) as u8;
        }
    }
}

/// Test instrument: `program`'s pages as the CPU draws them for a window
/// that waits for its GPU, over black. `Gpu::draw_program` is the same
/// pages drawn by the GPU.
///
/// Returns that `program` has had no frame yet.
#[doc(hidden)]
pub fn debug_cpu_picture<A: App>(program: &mut Program<A>) -> Result<Picture, String> {
    if program.size() == crate::screen::SizeEpx::ZERO {
        return Err("the program has had no frame yet: call `Program::frame` first".to_string());
    }
    let px_per_epx: PxPerEpx = program.px_per_epx();
    let size: WholeSizePx = (program.size() * px_per_epx).to_whole().at_least_one();
    Ok(debug_cpu_picture_of_lists(&*program, &mut program.assets.text.borrow_mut(), program.assets.locale.as_deref(), px_per_epx, size))
}

/// Test instrument: `debug_cpu_picture` for draw lists that belong to no
/// program (a page stack's).
#[doc(hidden)]
pub fn debug_cpu_picture_of_lists(lists: &dyn DrawLists, text: &mut TextEngine, locale: Option<&Locale>, px_per_epx: PxPerEpx, size: WholeSizePx) -> Picture {
    let mut renderer: CpuRenderer = CpuRenderer::new();
    renderer.draw(lists, text, locale, px_per_epx, size, [0; 3]);
    let (bgrx, width, height): (&[u8], u32, u32) = renderer.picture().expect("drawn above");
    let mut bytes: Vec<u8> = bgrx.to_vec();
    for pixel in bytes.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    Picture { width, height, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: bytes.into_boxed_slice() } }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A name cut off at its pane's edge takes no room past it: the box beside
    /// it renders nothing again, one over what shows of it does.
    ///
    /// Red when the hidden letters count: a window with five files rendered its
    /// boxes six times for its first picture.
    #[test]
    fn letters_out_of_their_clip_are_under_no_box() {
        let letter = |x: f32| GlyphQuad { x: Px(x), y: Px(10.0), w: Px(8.0), h: Px(12.0), uv: [0.0; 4], color: false, page: 0, big_glyph: None, format: gogo_ui::rich::FormatId::FIRST };
        let mut renderer: CpuRenderer = CpuRenderer { picture: Some(Pixmap::new(200, 100)), ..CpuRenderer::new() };
        renderer.waiting_boxes.push([i32::MAX, i32::MAX, i32::MIN, i32::MIN]);
        for x in [10.0, 46.0, 60.0, 120.0] {
            renderer.add_letter(letter(x), [255; 4], [0, 0, 50, 100], false);
        }
        assert_eq!((renderer.waiting.len(), renderer.waiting_boxes.as_slice()), (2, [[10, 10, 50, 22]].as_slice()));
        assert!(!renderer.is_over_letters([50.0, 0.0, 2.0, 100.0]));
        assert!(renderer.is_over_letters([49.5, 0.0, 2.0, 100.0]));
        // What the box's own clip leaves of it counts.
        renderer.clips.push([52, 0, 200, 100]);
        assert!(!renderer.is_over_letters([0.0, 0.0, 200.0, 100.0]));
    }

    /// The start line names each kind the CPU left out with its count,
    /// and says nothing when it drew everything.
    #[test]
    fn what_was_not_drawn_is_named_by_kind() {
        assert_eq!(NotDrawn::default().line(), None);
        let some: NotDrawn = NotDrawn { pictures: 3, arcs: 1, ..NotDrawn::default() };
        assert_eq!(some.line().as_deref(), Some("3 pictures, 1 arcs"));
    }
}
