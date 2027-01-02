//! The draw list: `draw(page, resolved, rects) -> Vec<Draw>` in paint
//! order (a forward walk of the arena: parents before children, siblings
//! in file order, so later = on top). Opacity multiplies down the walk.
//! `gogo` never sees a device pixel; rects are epx.
//!
//! From epx to pixels, a renderer places each thing drawn by one of three
//! rules, all here, so both renderers (gogo-wgpu's, TurboDot's CPU first
//! frame) draw a page alike:
//! - an area (a plate, a picture, a box) snaps each edge to its nearest
//!   pixel (`area_px_box`), so boxes that share an edge leave no gap;
//! - a stroke (a line, a border) has its thickness rounded once to whole
//!   pixels (`stroke_px`), and a line sits on one snapped edge
//!   (`line_px_box`), so it has one weight wherever it sits;
//! - a curve (a circle, an arc, a rounded corner, a letter) keeps its
//!   fractions and is smoothed.
//!
//! A new thing drawn takes one of the three: a thin one is a `Draw::Line`,
//! never a thin `Draw::Quad`.
//!
//! WARNING: a renderer never rounds by itself: a rule written twice
//! drifts, and the window's first frame (the CPU's) and the frames after
//! it (the GPU's) then differ by a pixel.

use crate::anim::Motion;
use crate::frame::Frame;
use crate::drop_down::{ARROW_EPX, ARROW_GAP, ARROW_LINE, ROW_MARK_EPX, ROW_MARK_LINE};
use crate::outlines::motion::{PartGiven, PartWord, Seconds};
use crate::layout::{CHECK_BOX_EPX, LookCopy, MARK_TEXT_GAP, RectEpx, TOGGLE_PILL};
use crate::page::*;
use crate::prop::{Bars, GradientRepeat, Halign, PropValue, TextFit, TextFlip, TextValign};
pub use crate::prop::ClipText;
use crate::rich::Tap;
use crate::runtime::{DISABLED, MENU_OPENED, ResolveChanges, Resolved, SELECTED};
use crate::scroll_bar::{BarLook, bars_of};
use crate::tree::PlacedTree;
use crate::units::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Start,
    Center,
    End,
}

/// `fit=` on an Image: how the bitmap maps into the node's own rect.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fit {
    Contain,
    Cover,
    Distort,
}

impl Fit {
    /// Where a picture of `size` (its own pixels) goes in `rect` (x, y,
    /// width, height, in the rect's units): the whole picture's rect, and
    /// the part of it that shows as fractions of it (left, top, right,
    /// bottom). `Cover` shows a part; the others show all.
    ///
    /// Needed in one place for every renderer of pictures: the GPU's
    /// textures and the outlines pictures it and the CPU's first frame
    /// draw from the color atlas.
    pub fn place(self, rect: [f32; 4], size: [f32; 2]) -> ([f32; 4], [f32; 4]) {
        let [x, y, w, h] = rect;
        let (pw, ph): (f32, f32) = (size[0].max(f32::MIN_POSITIVE), size[1].max(f32::MIN_POSITIVE));
        match self {
            Fit::Contain => {
                let scale: f32 = (w / pw).min(h / ph);
                let (sw, sh) = (pw * scale, ph * scale);
                ([x + (w - sw) / 2.0, y + (h - sh) / 2.0, sw, sh], [0.0, 0.0, 1.0, 1.0])
            }
            Fit::Cover => {
                let scale: f32 = (w / pw).max(h / ph);
                let (sw, sh) = (pw * scale, ph * scale);
                let (shown_w, shown_h) = (w / sw, h / sh);
                ([x + (w - sw) / 2.0, y + (h - sh) / 2.0, sw, sh], [(1.0 - shown_w) / 2.0, (1.0 - shown_h) / 2.0, (1.0 + shown_w) / 2.0, (1.0 + shown_h) / 2.0])
            }
            Fit::Distort => (rect, [0.0, 0.0, 1.0, 1.0]),
        }
    }

    /// Where a picture of `size` (its own pixels) goes in a box at `rect`, in
    /// pixels at `px_per_epx`: as `place` says, on whole pixels.
    ///
    /// Needed so a picture that fills its box in epx fills it in pixels too:
    /// fitted into the box's snapped rectangle, whose shape is a little another,
    /// it ends up to a pixel short of an edge, and what lies under shows there
    /// as a thin line.
    ///
    /// Gotcha: a picture's width and height each round by where it sits, as an
    /// area's do (`area_px_box`): its shape can be off by a pixel.
    pub fn place_px(self, rect: &RectEpx, size: [f32; 2], px_per_epx: f32) -> ([f32; 4], [f32; 4]) {
        if self != Fit::Contain {
            return self.place(area_px_box(rect, px_per_epx), size);
        }
        let ([x, y, w, h], shown) = self.place([rect.x.0, rect.y.0, rect.w.0, rect.h.0], size);
        (area_px_box(&RectEpx::new(x, y, w, h), px_per_epx), shown)
    }
}

/// `sampling=` on an Image: `Smooth` blends between texels, `Pixel`
/// shows each texel as a hard block (the canvas zoomed far in).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sampling {
    Smooth,
    Pixel,
}

/// A side of a box: the one a thin line lies on (`Draw::Line`), or the one a
/// pane is moved to (`Runtime::move_pane_beside`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GradientKind {
    Linear,
    Radial,
    /// A sweep around the box center (`fill=conic`).
    Conic,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Draw {
    /// A plate: a box's fill, its corner radius and its solid border. A
    /// renderer places its rect as an area (`area_px_box`) and its border
    /// as a stroke (`stroke_px`).
    ///
    /// WARNING: not for a thin line: a 1-epx Quad is 1 pixel or 2 by where
    /// it sits. Push a `Draw::Line`.
    Quad { rect: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, corner: Epx, border: Epx, border_color: Color_Straight_Srgb_4xU8_RGBA },
    /// A plate whose corners differ (`corner_radius_top_left=` …): radii
    /// clockwise from top-left. The uniform case stays `Quad`. Placed and
    /// bordered as a `Quad` is.
    QuadCorners { rect: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, corners: [Epx; 4], border: Epx, border_color: Color_Straight_Srgb_4xU8_RGBA },
    /// A thin straight line: a border's dash (`border_dash=`), a Markdown
    /// table's line, a rule, a quote's bar, the line where a dragged tab
    /// lands, a Splitter's, a Divider. `rect` is the line; its thickness
    /// is measured in from its edge on `side`, which for a line of a box
    /// lies on the box's edge. A renderer draws it where `line_px_box`
    /// says. A new thin thing is one of these, not a thin `Quad`.
    ///
    /// Needed so a line is the same number of pixels thick wherever it
    /// sits: a line drawn as a plain `Quad` has both its edges snapped on
    /// their own, and at 1.5 pixels an epx a 1-epx line came out 2 pixels
    /// on one side of a box and 1 on the other.
    Line { rect: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, side: Side },
    /// A circular stroke: `from` degrees on the compass (0 = up,
    /// clockwise), `sweep` degrees, `thickness` the stroke width in epx.
    /// `dash` = (offset, dash, period) in degrees around the ring: the
    /// stroke shows where the angle from `from`, minus `offset`, falls in
    /// the first `dash` of every `period` — the renderer's mask, ONE quad
    /// however many dashes (period 0 = solid). A pattern with several
    /// dash/gap pairs is one Arc per pair, all over the same period.
    Arc { rect: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, from: f32, sweep: f32, thickness: Epx, dash: (f32, f32, f32) },
    /// A disc that fills `rect`, edged `border` wide inside it. The fill
    /// ends where the edge starts: an edge of a clear color leaves a
    /// smaller disc with the same middle.
    Circle { rect: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, border: Epx, border_color: Color_Straight_Srgb_4xU8_RGBA },
    /// A mark across `rect` in `color`, its strokes `thickness` wide: two
    /// strokes through the points of `mark`. A checked `Check` draws a check
    /// mark in its box, a `DropDown` an arrow at its right.
    Mark { rect: RectEpx, mark: Mark, color: Color_Straight_Srgb_4xU8_RGBA, thickness: Epx },
    /// `image` is the build-wide image id (`source=`); the renderer
    /// indexes its texture slots by it. `window` is the texture rectangle
    /// shown (`window=`, texture pixels; `None` = all of it) — the fit
    /// maps that rectangle, not the whole texture, into `rect`.
    ///
    /// A `Draw::PictureLook` right before it says more for a picture made
    /// of outlines.
    Image { rect: RectEpx, image: ImageKey, tint: Color_Straight_Srgb_4xU8_RGBA, fit: Fit, window: Option<[f32; 4]>, sampling: Sampling },
    /// What the `Draw::Image` right after this one shows of a picture
    /// made of outlines (an SVG): the color of its `currentColor` shapes
    /// and where its motion is. It draws nothing by itself. An Image with
    /// none before it shows its picture at rest
    /// (`PictureLook::AT_REST`).
    ///
    /// Needed as a command of its own because few Images have a color or
    /// play, and a `Draw` stays 48 bytes without the two in every Image.
    ///
    /// With a color here, the Image's `tint` holds that color too: a
    /// renderer takes only the alpha of `tint` for a picture made of
    /// outlines, and all of `tint` for a picture of pixels (a PNG),
    /// which has no `currentColor`.
    ///
    /// WARNING: it is for the very next command alone. A renderer that
    /// skips that Image forgets the look with it.
    PictureLook { look: PictureLook },
    /// More about the `Text` right after it: `letter_spacing` of room
    /// after each of its letters (a Label's `letter_spacing=`). Sent
    /// only for a text that has some.
    ///
    /// Needed as a command of its own: few texts have it, and a field
    /// more on `Text` would be carried by every text of a page.
    TextLook { letter_spacing: Epx },
    /// What the page gives one word of one part of the picture of the
    /// Image that comes after: `lane` is `part.<id>.<word>` as the page
    /// writes it (`outlines::motion::PartWord::of_lane`), `value` its
    /// number now. Any number of them come right before the Image's
    /// `PictureLook`, or before the Image when it has none.
    ///
    /// Needed as commands of their own for the reason `PictureLook` is
    /// one: few Images place a part of their picture.
    PicturePart { lane: StrId, value: f32 },
    /// A gradient over `rect`, drawn ONCE: the `stops` entries right after
    /// this one in the list are its [`Draw::GradientStop`]s, positions
    /// non-decreasing along the run (0..1). The renderer keeps the stops
    /// in a table and finds each pixel's pair by a lookup, so a gradient
    /// is one quad however many stops it has (D21) — never a quad per
    /// pair, which visited every pixel once per pair. Before the first
    /// stop and after the last the edge color holds; two stops at one
    /// position are a hard edge. `angle` is the CSS compass: 0 = to top,
    /// 90 = to right, clockwise. `corner` is the node's `corner_radius`
    /// (epx): the renderer masks the ramp to the rounded rect, half the
    /// box = a disc. `period` is (start, length) along the run in 0..1 of
    /// the box: length 0 = the run is the box; length > 0 = the ramp
    /// TILES — `repeat=repeat|mirror` with `from=`/`to=` makes that span
    /// one period and the stops are 0..1 of the period, repeated across
    /// the whole box (a linear fill only). `repeat=mirror` folds the stops
    /// into 0..0.5 and appends their mirror.
    Gradient { rect: RectEpx, kind: GradientKind, angle: f32, corner: Epx, period: (f32, f32), stops: u32 },
    /// One stop of the [`Draw::Gradient`] just before it — a data record,
    /// never drawn on its own: the position along the run and the color
    /// as authored, the node's opacity applied (the renderer converts it
    /// to the mixing space once, when the stop table row fills).
    GradientStop { pos: f32, color: Color_Straight_Srgb_4xU8_RGBA },
    /// `text`/`key`: the literal as the file wrote it and its translation
    /// key (`NO_KEY` = none). The renderer shows `locale::display(page,
    /// locale, text, key)` — the same string layout measured. `clip`: a
    /// Label's `clip_text=`; a renderer shortens a `path` that is too
    /// long for `rect` with [`cut_path`] (the box's own clip cuts the rest).
    Text { rect: RectEpx, text: StrId, key: KeyId, font_size: Epx, color: Color_Straight_Srgb_4xU8_RGBA, halign: TextAlign, valign: TextAlign, wrap: bool, font: StrId, clip: ClipText },
    /// A Label that shows a rich text (`Value::VRich`): `rich` is the
    /// page's (`Page::rich`). `font_size`, `color` and `font` are the
    /// label's own, for a run whose format has none; `color`'s alpha fades
    /// every format's color too. `scale` multiplies every size a format has
    /// of its own, as a scaled node's `font_size` is multiplied.
    ///
    /// Needed apart from `Text` so a plain label pays nothing for formats:
    /// its command, its shape and its counts stay as they are.
    RichText { rect: RectEpx, rich: RichId, font_size: Epx, scale: f32, color: Color_Straight_Srgb_4xU8_RGBA, halign: TextAlign, valign: TextAlign, wrap: bool, font: StrId },
    /// A Label with `text_fit=stretch`: the text's ONE glyph, its ink box
    /// stretched to fill `rect` (each axis its own stretch), mirrored by
    /// `flip` (horizontal, vertical). The renderer rasterizes the glyph
    /// at a size near the rect's larger side and maps the ink box onto
    /// the rect; text of more than one glyph draws only the first.
    TextStretch { rect: RectEpx, text: StrId, key: KeyId, color: Color_Straight_Srgb_4xU8_RGBA, font: StrId, flip: (bool, bool) },
    /// The focused Input's caret. The renderer shapes the first `index`
    /// chars of the text to place it — glyph positions live where glyphs
    /// live, never in this layout-space list (GPAR112).
    Caret { rect: RectEpx, text: StrId, key: KeyId, font_size: Epx, font: StrId, index: u32, color: Color_Straight_Srgb_4xU8_RGBA },
    /// The focused Input's selected span: the renderer measures the two
    /// prefixes (`lo`, `hi` in chars) and fills between them — pushed
    /// BEFORE the text so the glyphs draw over the highlight. With `is_line`
    /// a thin line under those letters in its place: an input method has not
    /// decided on them yet (`Input::compose`).
    Selection { rect: RectEpx, text: StrId, key: KeyId, font_size: Epx, font: StrId, lo: u32, hi: u32, is_line: bool, color: Color_Straight_Srgb_4xU8_RGBA },
    /// The two drag circles below a touch-born selection (`lo`/`hi`
    /// char indices — the renderer measures the prefixes, glyph
    /// positions live there). The input machine grab-checks the same
    /// `input::sel_handle_rect`, so the picture and the finger agree.
    SelHandles { rect: RectEpx, text: StrId, key: KeyId, font_size: Epx, font: StrId, lo: u32, hi: u32, color: Color_Straight_Srgb_4xU8_RGBA },
    ClipPush(RectEpx),
    ClipPop,
    /// GP33 `automatic=arc`: everything until the pop shows only inside
    /// the angular wedge [from, from + span] about (cx, cy) — the fan
    /// mask behind a Knob's progress ring. Degrees on the compass (0 =
    /// up, clockwise positive), as an `Arc`'s; span <= 0 hides all.
    WedgePush { cx: Epx, cy: Epx, from: f32, span: f32 },
    WedgePop,
    /// Everything until the matching `RotatePop` turns `angle` degrees
    /// clockwise about (`cx`, `cy`) epx — a node's `rotate` and its subtree.
    RotatePush { angle: f32, cx: Epx, cy: Epx },
    RotatePop,
    /// Everything until the matching `TurnPop` turns in 3D about the
    /// point (`hinge_x`, `hinge_y`): `rotate_y` degrees about the
    /// vertical line through it (the right side goes away from the
    /// viewer for a positive angle), then `rotate_x` degrees about the
    /// horizontal line (the top goes away). A camera `focal` epx in
    /// front of (`eye_x`, `eye_y`) sees it in perspective, so the side
    /// that goes away shrinks toward that point. Silverlight's
    /// PlaneProjection, the WP7 turnstile (`swing_focal`).
    ///
    /// `is_clip_turned`: what cuts the node at rest (the edge of the
    /// list it is in, its own clip) turns with it, and so does each clip
    /// inside. False: clips stay straight on the screen (`tap_pulse`).
    TurnPush { rotate_x: f32, rotate_y: f32, hinge_x: Epx, hinge_y: Epx, eye_x: Epx, eye_y: Epx, focal: Epx, is_clip_turned: bool },
    TurnPop,
    /// The place of a `Surface draw=commands` in the list: the draw
    /// commands code wrote for `surface` (`Page::surface_commands`) show
    /// here, each moved by `rect`'s corner and faded by `alpha`.
    ///
    /// Needed as a mark, not as the commands themselves: code that writes
    /// its commands again changes nothing in this list, and a page that
    /// changes does not ask code for the commands again.
    Surface { rect: RectEpx, surface: NodeId, alpha: f32 },
    /// The place of a `Surface draw=gpu` in the list: the program's own
    /// GPU draw calls run here, between what was drawn before and what
    /// comes after, with the viewport on `rect` and the scissor on the
    /// part of it that shows.
    ///
    /// `alpha`: how see-through the Surface is. `brightness`: how dark,
    /// 1 as the code draws it. A renderer applies both, and a turn in
    /// force too: where a viewport cannot show the drawing, the code
    /// draws into a texture first and the renderer shows that.
    GpuSurface { rect: RectEpx, surface: NodeId, alpha: f32, brightness: f32 },
}

impl Draw {
    /// Makes every color of the command `brightness` times as light: 0
    /// = black, 1 = as it is. Alpha stays.
    ///
    /// Needed for a box's `brightness=`: the walk darkens the commands
    /// of the box and of the boxes in it once they are all in the list.
    ///
    /// A `Surface` and a `GpuSurface` hold no color and stay as they
    /// are, and so do the shapes of a picture made of outlines that do
    /// not take the Image's `color=`.
    pub fn darken(&mut self, brightness: f32) {
        let dark = |c: &mut Color_Straight_Srgb_4xU8_RGBA| {
            for part in &mut c.0[..3] {
                *part = (f32::from(*part) * brightness).round().clamp(0.0, 255.0) as u8;
            }
        };
        match self {
            Draw::Quad { color, border_color, .. } | Draw::QuadCorners { color, border_color, .. } | Draw::Circle { color, border_color, .. } => {
                dark(color);
                dark(border_color);
            }
            Draw::Line { color, .. } | Draw::Arc { color, .. } | Draw::Mark { color, .. } | Draw::GradientStop { color, .. } | Draw::Text { color, .. } | Draw::RichText { color, .. } | Draw::TextStretch { color, .. } | Draw::Caret { color, .. } | Draw::Selection { color, .. } | Draw::SelHandles { color, .. } => dark(color),
            Draw::Image { tint, .. } => dark(tint),
            Draw::PictureLook { look } => {
                if let Some(color) = &mut look.current_color {
                    dark(color);
                }
            }
            Draw::GpuSurface { brightness: own, .. } => *own *= brightness,
            _ => {}
        }
    }

    /// The same command moved by (`dx`, `dy`) epx with every color's alpha
    /// scaled by `alpha` — a page sliding in or fading out (the navigation's
    /// page poses). Needed because a page lays out ONCE at rest and the
    /// slide is a pose over that layout, not a relayout per frame.
    pub fn posed(&self, dx: Epx, dy: Epx, alpha: f32) -> Draw {
        let mv = |r: &RectEpx| RectEpx { x: r.x + dx, y: r.y + dy, w: r.w, h: r.h };
        let fade = |c: &Color_Straight_Srgb_4xU8_RGBA| Color_Straight_Srgb_4xU8_RGBA([c.0[0], c.0[1], c.0[2], (c.0[3] as f32 * alpha).round().clamp(0.0, 255.0) as u8]);
        match self {
            Draw::Quad { rect, color, corner, border, border_color } => Draw::Quad { rect: mv(rect), color: fade(color), corner: *corner, border: *border, border_color: fade(border_color) },
            Draw::QuadCorners { rect, color, corners, border, border_color } => Draw::QuadCorners { rect: mv(rect), color: fade(color), corners: *corners, border: *border, border_color: fade(border_color) },
            Draw::Line { rect, color, side } => Draw::Line { rect: mv(rect), color: fade(color), side: *side },
            Draw::Arc { rect, color, from, sweep, thickness, dash } => Draw::Arc { rect: mv(rect), color: fade(color), from: *from, sweep: *sweep, thickness: *thickness, dash: *dash },
            Draw::Circle { rect, color, border, border_color } => Draw::Circle { rect: mv(rect), color: fade(color), border: *border, border_color: fade(border_color) },
            Draw::Mark { rect, mark, color, thickness } => Draw::Mark { rect: mv(rect), mark: *mark, color: fade(color), thickness: *thickness },
            Draw::Image { rect, image, tint, fit, window, sampling } => Draw::Image { rect: mv(rect), image: *image, tint: fade(tint), fit: *fit, window: *window, sampling: *sampling },
            Draw::PictureLook { look } => Draw::PictureLook { look: *look },
            Draw::TextLook { letter_spacing } => Draw::TextLook { letter_spacing: *letter_spacing },
            Draw::PicturePart { lane, value } => Draw::PicturePart { lane: *lane, value: *value },
            Draw::Gradient { rect, kind, angle, corner, period, stops } => Draw::Gradient { rect: mv(rect), kind: *kind, angle: *angle, corner: *corner, period: *period, stops: *stops },
            Draw::GradientStop { pos, color } => Draw::GradientStop { pos: *pos, color: fade(color) },
            Draw::Text { rect, text, key, font_size, color, halign, valign, wrap, font, clip } => Draw::Text { rect: mv(rect), text: *text, key: *key, font_size: *font_size, color: fade(color), halign: *halign, valign: *valign, wrap: *wrap, font: *font, clip: *clip },
            Draw::RichText { rect, rich, font_size, scale, color, halign, valign, wrap, font } => Draw::RichText { rect: mv(rect), rich: *rich, font_size: *font_size, scale: *scale, color: fade(color), halign: *halign, valign: *valign, wrap: *wrap, font: *font },
            Draw::TextStretch { rect, text, key, color, font, flip } => Draw::TextStretch { rect: mv(rect), text: *text, key: *key, color: fade(color), font: *font, flip: *flip },
            Draw::Caret { rect, text, key, font_size, font, index, color } => Draw::Caret { rect: mv(rect), text: *text, key: *key, font_size: *font_size, font: *font, index: *index, color: fade(color) },
            Draw::Selection { rect, text, key, font_size, font, lo, hi, is_line, color } => Draw::Selection { rect: mv(rect), text: *text, key: *key, font_size: *font_size, font: *font, lo: *lo, hi: *hi, is_line: *is_line, color: fade(color) },
            Draw::SelHandles { rect, text, key, font_size, font, lo, hi, color } => Draw::SelHandles { rect: mv(rect), text: *text, key: *key, font_size: *font_size, font: *font, lo: *lo, hi: *hi, color: fade(color) },
            Draw::ClipPush(rect) => Draw::ClipPush(mv(rect)),
            Draw::ClipPop => Draw::ClipPop,
            Draw::WedgePush { cx, cy, from, span } => Draw::WedgePush { cx: *cx + dx, cy: *cy + dy, from: *from, span: *span },
            Draw::WedgePop => Draw::WedgePop,
            Draw::RotatePush { angle, cx, cy } => Draw::RotatePush { angle: *angle, cx: *cx + dx, cy: *cy + dy },
            Draw::RotatePop => Draw::RotatePop,
            Draw::TurnPush { rotate_x, rotate_y, hinge_x, hinge_y, eye_x, eye_y, focal, is_clip_turned } => Draw::TurnPush { rotate_x: *rotate_x, rotate_y: *rotate_y, hinge_x: *hinge_x + dx, hinge_y: *hinge_y + dy, eye_x: *eye_x + dx, eye_y: *eye_y + dy, focal: *focal, is_clip_turned: *is_clip_turned },
            Draw::TurnPop => Draw::TurnPop,
            Draw::Surface { rect, surface, alpha: own } => Draw::Surface { rect: mv(rect), surface: *surface, alpha: own * alpha },
            Draw::GpuSurface { rect, surface, alpha: own, brightness } => Draw::GpuSurface { rect: mv(rect), surface: *surface, alpha: own * alpha, brightness: *brightness },
        }
    }

    /// The command drawn `scale` times as large about `origin`: its places
    /// and sizes, its letters, its corners and its strokes.
    ///
    /// Needed by a host that shows a page laid out at a size of its own
    /// smaller in a box of another page, as a tool shows a phone's page
    /// whole in a pane.
    ///
    /// Gotcha: what code writes into a `Surface draw=commands` keeps its
    /// size; only its place moves.
    pub fn scaled_about(&self, origin: PointEpx, scale: f32) -> Draw {
        let x = |x: Epx| origin.x + (x - origin.x) * scale;
        let y = |y: Epx| origin.y + (y - origin.y) * scale;
        let r = |r: &RectEpx| RectEpx { x: x(r.x), y: y(r.y), w: r.w * scale, h: r.h * scale };
        match self {
            Draw::Quad { rect, color, corner, border, border_color } => Draw::Quad { rect: r(rect), color: *color, corner: *corner * scale, border: *border * scale, border_color: *border_color },
            Draw::QuadCorners { rect, color, corners, border, border_color } => Draw::QuadCorners { rect: r(rect), color: *color, corners: corners.map(|corner| corner * scale), border: *border * scale, border_color: *border_color },
            Draw::Line { rect, color, side } => Draw::Line { rect: r(rect), color: *color, side: *side },
            Draw::Arc { rect, color, from, sweep, thickness, dash } => Draw::Arc { rect: r(rect), color: *color, from: *from, sweep: *sweep, thickness: *thickness * scale, dash: *dash },
            Draw::Circle { rect, color, border, border_color } => Draw::Circle { rect: r(rect), color: *color, border: *border * scale, border_color: *border_color },
            Draw::Mark { rect, mark, color, thickness } => Draw::Mark { rect: r(rect), mark: *mark, color: *color, thickness: *thickness * scale },
            Draw::Image { rect, image, tint, fit, window, sampling } => Draw::Image { rect: r(rect), image: *image, tint: *tint, fit: *fit, window: *window, sampling: *sampling },
            Draw::PictureLook { look } => Draw::PictureLook { look: *look },
            Draw::TextLook { letter_spacing } => Draw::TextLook { letter_spacing: *letter_spacing * scale },
            Draw::PicturePart { lane, value } => Draw::PicturePart { lane: *lane, value: *value },
            Draw::Gradient { rect, kind, angle, corner, period, stops } => Draw::Gradient { rect: r(rect), kind: *kind, angle: *angle, corner: *corner * scale, period: *period, stops: *stops },
            Draw::GradientStop { pos, color } => Draw::GradientStop { pos: *pos, color: *color },
            Draw::Text { rect, text, key, font_size, color, halign, valign, wrap, font, clip } => Draw::Text { rect: r(rect), text: *text, key: *key, font_size: *font_size * scale, color: *color, halign: *halign, valign: *valign, wrap: *wrap, font: *font, clip: *clip },
            Draw::RichText { rect, rich, font_size, scale: own, color, halign, valign, wrap, font } => Draw::RichText { rect: r(rect), rich: *rich, font_size: *font_size * scale, scale: own * scale, color: *color, halign: *halign, valign: *valign, wrap: *wrap, font: *font },
            Draw::TextStretch { rect, text, key, color, font, flip } => Draw::TextStretch { rect: r(rect), text: *text, key: *key, color: *color, font: *font, flip: *flip },
            Draw::Caret { rect, text, key, font_size, font, index, color } => Draw::Caret { rect: r(rect), text: *text, key: *key, font_size: *font_size * scale, font: *font, index: *index, color: *color },
            Draw::Selection { rect, text, key, font_size, font, lo, hi, is_line, color } => Draw::Selection { rect: r(rect), text: *text, key: *key, font_size: *font_size * scale, font: *font, lo: *lo, hi: *hi, is_line: *is_line, color: *color },
            Draw::SelHandles { rect, text, key, font_size, font, lo, hi, color } => Draw::SelHandles { rect: r(rect), text: *text, key: *key, font_size: *font_size * scale, font: *font, lo: *lo, hi: *hi, color: *color },
            Draw::ClipPush(rect) => Draw::ClipPush(r(rect)),
            Draw::ClipPop => Draw::ClipPop,
            Draw::WedgePush { cx, cy, from, span } => Draw::WedgePush { cx: x(*cx), cy: y(*cy), from: *from, span: *span },
            Draw::WedgePop => Draw::WedgePop,
            Draw::RotatePush { angle, cx, cy } => Draw::RotatePush { angle: *angle, cx: x(*cx), cy: y(*cy) },
            Draw::RotatePop => Draw::RotatePop,
            Draw::TurnPush { rotate_x, rotate_y, hinge_x, hinge_y, eye_x, eye_y, focal, is_clip_turned } => Draw::TurnPush { rotate_x: *rotate_x, rotate_y: *rotate_y, hinge_x: x(*hinge_x), hinge_y: y(*hinge_y), eye_x: x(*eye_x), eye_y: y(*eye_y), focal: *focal * scale, is_clip_turned: *is_clip_turned },
            Draw::TurnPop => Draw::TurnPop,
            Draw::Surface { rect, surface, alpha } => Draw::Surface { rect: r(rect), surface: *surface, alpha: *alpha },
            Draw::GpuSurface { rect, surface, alpha, brightness } => Draw::GpuSurface { rect: r(rect), surface: *surface, alpha: *alpha, brightness: *brightness },
        }
    }

    /// Whether this command changes no pixel: a plate, circle, arc, image
    /// or text whose every color is fully transparent.
    ///
    /// Needed because such a command still costs its whole rect on the
    /// GPU - it is blended like any other - and pages write one often: a
    /// Button paints a default plate, so `background=#00000000` is how a
    /// file removes it. The effect list's tiles alone were two such layers
    /// each, and the list scrolled at 45 frames a second instead of 60 on
    /// an Adreno 330 (docs/todo-perf-smudge.md/PS25).
    ///
    /// A plate with a transparent fill and a border that shows DOES draw.
    pub fn draws_nothing(&self) -> bool {
        let clear = |c: &Color_Straight_Srgb_4xU8_RGBA| c.0[3] == 0;
        match self {
            Draw::Quad { color, border, border_color, .. } | Draw::QuadCorners { color, border, border_color, .. } | Draw::Circle { color, border, border_color, .. } => clear(color) && (*border <= Epx(0.0) || clear(border_color)),
            Draw::Line { color, .. } | Draw::Arc { color, .. } | Draw::Mark { color, .. } | Draw::Text { color, .. } | Draw::RichText { color, .. } | Draw::TextStretch { color, .. } => clear(color),
            Draw::Image { tint, .. } => clear(tint),
            _ => false,
        }
    }
}

/// The WP7 camera: Silverlight's PlaneProjection sees an element under a
/// 57° field of view, the camera as far in front as makes the element
/// fill it at zero depth — so the perspective of a swing looks the same
/// on a tile and on a page.
pub const SWING_FOV_DEG: f32 = 57.0;

/// The camera distance (epx) for a box `height` epx tall (`TurnPush`'s
/// `focal`).
pub fn swing_focal(height: Epx) -> Epx {
    focal_for(height, SWING_FOV_DEG)
}

/// The camera distance (epx) for a box `width` wide that a press leans
/// (`press_tilt=true`): two and a half of its widths, and no nearer
/// than 500.
///
/// Needed apart from `own_turn_focal`: a lean is a few degrees, and by
/// a camera as near as a turn's the side under the finger would shrink
/// more than it leans.
pub fn press_tilt_focal(width: Epx) -> Epx {
    (width * 2.5).max(Epx(500.0))
}

/// The camera distance (epx) at which a box `height` epx tall fills a
/// view `field_of_view_deg` degrees wide: a `page_transition`'s
/// `field_of_view=`.
pub fn focal_for(height: Epx, field_of_view_deg: f32) -> Epx {
    height.max(Epx(1.0)) / 2.0 / (field_of_view_deg / 2.0).to_radians().tan()
}

/// The camera distance for a node that an anim turns by itself
/// (`rotate.x`, `rotate.y`, outside a `page_transition`): its longer
/// side fills the view at rest.
///
/// Needed because such a node turns about either line: by its height
/// alone, a wide and low box turned with `rotate.x` would sit under a
/// camera so near that a few degrees fold it away.
fn own_turn_focal(rect: RectEpx) -> Epx {
    swing_focal(rect.h.max(rect.w))
}

/// The one camera of a page whose `page_transition` plays, and where
/// its block puts the hinge of what it turns.
///
/// Needed in one piece because two things are seen by it: the boxes of
/// the page (the draw walk) and the strips of the page's picture
/// (`Runtime::page_strip_draws`).
#[derive(Clone, Copy, Debug)]
pub(crate) struct PageCamera {
    /// The page's box. The camera is in front of its center.
    pub page: RectEpx,
    /// The block's `pivot_page=` or `pivot_item=`.
    pub item_pivot: ItemPivot,
    /// How wide the camera sees, in degrees. 0: `SWING_FOV_DEG`.
    pub field_of_view_deg: f32,
    /// The block's `pivot_depth=`, in widths of the page.
    pub pivot_depth: f32,
    /// The block's `back_side=hidden`.
    pub hides_back_side: bool,
    /// The block's point is on the other side for this box
    /// (`every_other_item=mirrored`).
    pub is_mirrored: bool,
}

/// How node `id` is seen when an anim turns it in 3D or moves it in
/// depth (`seen_by`). `motion`: the node's motion as anims have it.
/// `base`: its box before that motion. `pivot`: its `pivot=`, as shares
/// of that box.
///
/// - A lane of a `page_transition` (`PAGE_TURN_BIT`): seen by the
///   page's camera (`PageCamera`).
/// - Any other `rotate.x`, `rotate.y` or `translate.z`: the camera is in
///   front of the node's center, the hinge is the node's pivot.
/// - The `tap_pulse` turnstile: a door on the node's left edge.
/// - A box a press leans (`press_tilt`): about its middle, by a camera
///   further away (`press_tilt_focal`).
fn seen_in_depth(res: &Resolved, rects: &[RectEpx], id: NodeId, motion: crate::anim::Motion, base: RectEpx, pivot: (f32, f32)) -> Option<(crate::anim::Motion, Option<Draw>)> {
    if motion.rotate_x == 0.0 && motion.rotate_y == 0.0 && motion.translate_z == Epx::ZERO {
        return Some((motion, None));
    }
    let owned: u16 = res.anim_owned.get(id.index()).copied().unwrap_or(0);
    if owned & crate::anim::Channel::Swing.bit() != 0 {
        let rect: RectEpx = moved(base, &motion, pivot);
        let center: PointEpx = rect.center();
        return Some((motion, Some(Draw::TurnPush { rotate_x: 0.0, rotate_y: motion.rotate_y, hinge_x: rect.x, hinge_y: center.y, eye_x: center.x, eye_y: center.y, focal: swing_focal(rect.h), is_clip_turned: false })));
    }
    if owned & crate::anim::PAGE_TURN_BIT == 0 && res.press_tilted.contains(&id) {
        let rect: RectEpx = moved(base, &motion, pivot);
        let center: PointEpx = rect.center();
        return Some((motion, Some(Draw::TurnPush { rotate_x: motion.rotate_x, rotate_y: motion.rotate_y, hinge_x: center.x, hinge_y: center.y, eye_x: center.x, eye_y: center.y, focal: press_tilt_focal(rect.w), is_clip_turned: false })));
    }
    let camera: Option<PageCamera> = rects.first().filter(|_| owned & crate::anim::PAGE_TURN_BIT != 0).map(|page| PageCamera {
        page: *page,
        item_pivot: res.page_item_pivot,
        field_of_view_deg: res.page_field_of_view_deg,
        pivot_depth: res.page_pivot_depth,
        hides_back_side: res.page_hides_back_side,
        is_mirrored: owned & crate::anim::PAGE_MIRROR_BIT != 0,
    });
    seen_by(camera.as_ref(), motion, base, pivot)
}

/// How a box is seen when its motion turns it in 3D or moves it in
/// depth: the motion with the depth worked into its size and place, and
/// the `Draw::TurnPush` its draw list takes when it turns.
/// `motion`: the box's motion. `base`: the box before that motion.
/// `pivot`: its `pivot=`, as shares of that box.
///
/// - `camera` given: the camera is in front of the page's center, one
///   for every box. The hinge is the block's `pivot_page=` point of the
///   page, its `pivot_item=` point of the box, or the box's own pivot,
///   `pivot_depth=` behind the page. For a box the block mirrors the
///   block's point is on the other side: as far from the right edge as
///   it is from the left for the others.
/// - No `camera`: the camera is in front of the box's center, the hinge
///   is the box's pivot.
///
/// Needed in one place because depth takes no part of the renderer: a
/// box `toward` nearer a camera `focal` away is the same picture as the
/// box `focal / (focal - toward)` times as large about the camera's
/// point on the screen. A hinge behind the box is a hinge on it, with
/// the box moved to the side and away by what the turn about the far
/// hinge adds.
///
/// Returns the motion unchanged and no turn for a box flat on the
/// screen. Returns `None` for a box that is not drawn: `camera` hides
/// the back side, and sees the box from behind.
pub(crate) fn seen_by(camera: Option<&PageCamera>, motion: crate::anim::Motion, base: RectEpx, pivot: (f32, f32)) -> Option<(crate::anim::Motion, Option<Draw>)> {
    let turns: bool = motion.rotate_x != 0.0 || motion.rotate_y != 0.0;
    if !turns && motion.translate_z == Epx::ZERO {
        return Some((motion, None));
    }
    let rect: RectEpx = moved(base, &motion, pivot);
    let own_hinge: PointEpx = PointEpx { x: rect.x + rect.w * pivot.0, y: rect.y + rect.h * pivot.1 };
    let (hinge, eye, focal, hinge_depth): (PointEpx, PointEpx, Epx, Epx) = match camera {
        Some(camera) => {
            let across = |x: f32| -> f32 { if camera.is_mirrored { 1.0 - x } else { x } };
            let hinge: PointEpx = match camera.item_pivot {
                ItemPivot::Own => own_hinge,
                ItemPivot::OfPage(x, y) => PointEpx { x: camera.page.x + camera.page.w * across(x), y: camera.page.y + camera.page.h * y },
                ItemPivot::OfItem(x, y) => PointEpx { x: rect.x + rect.w * across(x), y: rect.y + rect.h * y },
            };
            // A look made before any slot played has no number yet.
            let field_of_view_deg: f32 = if camera.field_of_view_deg > 0.0 { camera.field_of_view_deg } else { SWING_FOV_DEG };
            // On the page's longer side: by its height alone, the far
            // side of a wide page that swings on its left edge would
            // come past the camera.
            (hinge, camera.page.center(), focal_for(camera.page.h.max(camera.page.w), field_of_view_deg), camera.page.w * camera.pivot_depth)
        }
        None => (own_hinge, rect.center(), own_turn_focal(rect), Epx::ZERO),
    };
    let is_clip_turned: bool = camera.is_some();
    // What the turn about a hinge `hinge_depth` behind the box adds to
    // the turn about the hinge on it: the box goes to the side, and
    // away. The signs are the vertex stage's (gogo-wgpu `vs_main`).
    let ((sin_y, cos_y), (sin_x, cos_x)): ((f32, f32), (f32, f32)) = (motion.rotate_y.to_radians().sin_cos(), motion.rotate_x.to_radians().sin_cos());
    let (aside, down): (Epx, Epx) = (hinge_depth * sin_y, hinge_depth * (-cos_y * sin_x));
    let toward: Epx = motion.translate_z - hinge_depth * (1.0 - cos_y * cos_x);
    if camera.is_some_and(|camera| camera.hides_back_side) {
        // The turned box faces (sin_y, -cos_y sin_x, -cos_y cos_x):
        // across, down, away. The camera sees its front while the line
        // from the box's hinge to the camera goes the way the box faces.
        let facing: Epx = (eye.x - hinge.x - aside) * sin_y - (eye.y - hinge.y - down) * (cos_y * sin_x) + (focal - toward) * (cos_y * cos_x);
        if facing <= Epx::ZERO {
            return None;
        }
    }
    if toward == Epx::ZERO && aside == Epx::ZERO && down == Epx::ZERO {
        let push = Draw::TurnPush { rotate_x: motion.rotate_x, rotate_y: motion.rotate_y, hinge_x: hinge.x, hinge_y: hinge.y, eye_x: eye.x, eye_y: eye.y, focal, is_clip_turned };
        return Some((motion, turns.then_some(push)));
    }
    // A box that reached the camera is not drawn larger than twenty
    // times its size.
    let larger: f32 = focal / (focal - toward).max(focal * 0.05);
    // Seen from the camera's point on the screen, every point of the box
    // is `larger` times as far out, after its move to the side.
    let seen = |at: PointEpx| -> PointEpx { PointEpx { x: eye.x + (at.x + aside - eye.x) * larger, y: eye.y + (at.y + down - eye.y) * larger } };
    // The point `moved` holds still, and where it is seen.
    let held: PointEpx = PointEpx { x: base.x + base.w * pivot.0, y: base.y + base.h * pivot.1 };
    let held_seen: PointEpx = seen(PointEpx { x: held.x + motion.translate.x, y: held.y + motion.translate.y });
    let folded = crate::anim::Motion { scale: [motion.scale[0] * larger, motion.scale[1] * larger], translate: PointEpx { x: held_seen.x - held.x, y: held_seen.y - held.y }, translate_z: Epx::ZERO, ..motion };
    let hinge: PointEpx = seen(hinge);
    let push = Draw::TurnPush { rotate_x: motion.rotate_x, rotate_y: motion.rotate_y, hinge_x: hinge.x, hinge_y: hinge.y, eye_x: eye.x, eye_y: eye.y, focal, is_clip_turned };
    Some((folded, turns.then_some(push)))
}

/// The door a node's turn about a vertical line makes of it, for where
/// a press lands on it: the angle in degrees, the hinge's x, the
/// camera's x and its distance. `door`: the node's box.
///
/// Returns `None` for a flat node, and for one a `page_transition`
/// turns: a press while a page comes or goes lands where the page is
/// laid out. `rotate.x` is not read: a press lands as if the node did
/// not turn about the horizontal line.
fn door_of(page: &Page, res: &Resolved, mover: NodeId, m: &crate::anim::Motion, door: RectEpx) -> Option<(f32, Epx, Epx, Epx)> {
    if m.rotate_y == 0.0 {
        return None;
    }
    let owned: u16 = res.anim_owned.get(mover.index()).copied().unwrap_or(0);
    if owned & crate::anim::Channel::Swing.bit() != 0 {
        return Some((m.rotate_y, door.x, door.x + door.w / 2.0, swing_focal(door.h)));
    }
    if owned & crate::anim::PAGE_TURN_BIT != 0 {
        return None;
    }
    Some((m.rotate_y, door.x + door.w * pivot_frac(page, res, mover).0, door.x + door.w / 2.0, own_turn_focal(door)))
}

pub const DEFAULT_TEXT_COLOR: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0xFF, 0xFF, 0xFF, 0xFF]);

// The default look of the native kinds (spec "Default look"): the same
// numbers on every engine, so a bare `Button text="OK"` is one picture
// everywhere. A file restyles any of it with the ordinary words.
/// A text-only Button's plate: gray 0.1 at 0.6 (Godot's default theme).
pub const DEFAULT_BUTTON_BACKGROUND: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x1A, 0x1A, 0x1A, 0x99]);
/// A Menu's plate and its edge: dark under the white words of its items.
pub const MENU_BACKGROUND: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x26, 0x27, 0x2B, 0xFF]);
pub const MENU_EDGE: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x4A, 0x4C, 0x52, 0xFF]);
/// How solid a MenuItem's keys are beside its words.
const MENU_KEYS_OPACITY: f32 = 0.6;
/// The Check box / Radio ring outline.
pub const MARK_BORDER_EPX: Epx = Epx(1.5);
/// The Radio's inner dot when selected.
pub const RADIO_DOT_EPX: Epx = Epx(10.0);

/// What a `Draw::Mark` draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    /// The check mark of a checked `Check`, and of a `DropDown`'s row that is
    /// picked.
    Check,
    /// The arrow down of a `DropDown`.
    Arrow,
}

impl Mark {
    /// The three points its two strokes go through, as shares of its
    /// rectangle's width and height.
    ///
    /// Needed by every renderer, so a mark looks the same on the first frame
    /// (drawn on the CPU) and every frame after.
    pub const fn points(self) -> [[f32; 2]; 3] {
        match self {
            Mark::Check => CHECK_MARK_POINTS,
            Mark::Arrow => crate::drop_down::ARROW_POINTS,
        }
    }
}

/// A check mark's three points (`Mark::Check`): a short stroke down to the
/// middle one, then a long one up.
pub const CHECK_MARK_POINTS: [[f32; 2]; 3] = [[0.22, 0.52], [0.42, 0.72], [0.78, 0.30]];

/// A check mark's strokes, as a share of its box's side: a 20 box's
/// mark is 2.6 wide.
pub const CHECK_MARK_LINE_SHARE: f32 = 0.13;
/// The Toggle's knob, inset 2 in the pill.
pub const TOGGLE_KNOB_EPX: Epx = Epx(18.0);
/// The Toggle pill when off (`gray`); on = `accent`.
pub const TOGGLE_OFF: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x70, 0x80, 0x90, 0xFF]);
/// The Slider's track: 4 epx, gray, with the filled part white at 0.6,
/// and a white 16-epx knob.
pub const SLIDER_TRACK_EPX: Epx = Epx(4.0);
pub const SLIDER_KNOB_EPX: Epx = Epx(16.0);
pub const SLIDER_TRACK: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x5A, 0x5A, 0x5A, 0xFF]);
pub const SLIDER_FILL: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0xFF, 0xFF, 0xFF, 0x99]);
pub use crate::page::DISABLED_OPACITY;
/// A scroll bar's grabber. It is drawn see-through (`BarLook::alpha_of`): a
/// gray that shows on a dark page and on a light one.
pub const SCROLL_GRABBER: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x79, 0x79, 0x79, 0xFF]);

/// A Splitter's line with no `color=`: see-through, so it shows on a dark
/// page and on a light one.
pub const SPLITTER_LINE: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0x79, 0x79, 0x79, 0x66]);

/// A Divider's line with no `color=`: a Splitter's.
pub const DIVIDER_LINE: Color_Straight_Srgb_4xU8_RGBA = SPLITTER_LINE;

/// The page's draw list for one frame (`f`: the look and its rects, see
/// `Frame`). Every command's rect is a shown rect: moved by the anim
/// motion, clipped by its ancestors.
pub fn draw(page: &Page, f: Frame<'_>) -> Vec<Draw> {
    let mut out = Vec::new();
    if page.nodes.is_empty() {
        return out;
    }
    walk(page, f.look(), f.rects(), NodeId::new(0), 1.0, &[], &mut out, None, Xform::IDENTITY);
    out
}

/// The draw list of ONE node and its descendants, in the paint order
/// `draw` gives them — a text callout on its way into a bake tile
/// (todo-rust 2.8.3).
///
/// Needed so a bake draws a subtree through the one walk the screen uses:
/// what the user sees is what bakes, and the two cannot drift.
///
/// The root starts at full opacity — an ancestor's `opacity=` is not in
/// the list, only the subtree's own. Rects stay page epx; the renderer
/// shifts and scales them (`UiRenderer::render_to_texture`). Empty for a
/// node the layout has no rect for.
pub fn draw_subtree(page: &Page, f: Frame<'_>, root: NodeId) -> Vec<Draw> {
    let mut out = Vec::new();
    draw_subtree_into(page, f, root, &mut out);
    out
}

/// `draw_subtree` into a kept buffer (cleared first) — the frame road's
/// `above_children` split, allocation-free once warm.
pub fn draw_subtree_into(page: &Page, f: Frame<'_>, root: NodeId, out: &mut Vec<Draw>) {
    out.clear();
    draw_subtree_onto(page, f, root, out);
}

/// `draw_subtree_into` that keeps what `out` holds and adds to it.
///
/// Needed when several nodes of a page are drawn above the rest of it:
/// the shared items of two pages that fly, beside a page's own
/// `above_children`.
pub fn draw_subtree_onto(page: &Page, f: Frame<'_>, root: NodeId, out: &mut Vec<Draw>) {
    if f.rects().len() > root.index() {
        walk(page, f.look(), f.rects(), root, 1.0, &[], out, None, Xform::IDENTITY);
    }
}

/// The page's draw list without ONE subtree — the half of a page that
/// paints UNDER its child pages when `draw_subtree` of the same node paints
/// over them.
///
/// Needed because a child page (a component the host lays out over its
/// parent page) paints after the whole parent, while shipped's XAML put
/// some parent chrome above the children — the clone page's back chevron
/// over its intro screen (CopyPastePage.xaml:163-167). That chrome leaves
/// this list and joins the draws after the children.
pub fn draw_except(page: &Page, f: Frame<'_>, skip: NodeId) -> Vec<Draw> {
    let mut out = Vec::new();
    draw_except_into(page, f, skip, &mut out);
    out
}

/// `draw_except` into a kept buffer (cleared first) — the frame road's
/// `above_children` split, allocation-free once warm.
pub fn draw_except_into(page: &Page, f: Frame<'_>, skip: NodeId, out: &mut Vec<Draw>) {
    draw_without_into(page, f, &[skip], out);
}

/// `draw_except_into` without several subtrees: `skip` names the root
/// of each.
pub fn draw_without_into(page: &Page, f: Frame<'_>, skip: &[NodeId], out: &mut Vec<Draw>) {
    out.clear();
    if page.nodes.is_empty() {
        return;
    }
    walk(page, f.look(), f.rects(), NodeId::new(0), 1.0, skip, out, None, Xform::IDENTITY);
}

/// No dash mask: the stroke shows along its whole sweep.
pub const SOLID: (f32, f32, f32) = (0.0, 0.0, 0.0);

/// A dashed stroke around a ring — a Circle's `border_dash=` or an Arc's
/// `dash=`: lengths in stroke units measured along the stroke's CENTERLINE
/// (the box's half-side minus half the stroke), the pattern starting at
/// `from` and running clockwise; an odd list repeats to even out; the last
/// dash is cut where the sweep ends (shipped MoldCursor's DrawArc loop,
/// `end = min(a + dash, TAU)`). ONE `Draw::Arc` per dash/gap PAIR — the
/// renderer masks the dashes per pixel, so a `[4, 3]` ring is one quad
/// whatever its circumference (48 full-disc quads was measured at ~50x the
/// fill of a masked one).
fn dashed_arcs(out: &mut Vec<Draw>, rect: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, from: f32, sweep: f32, thickness: Epx, pattern: &[f32]) {
    let mut lengths: Vec<Epx> = pattern.iter().map(|n| *n * thickness).collect();
    if lengths.len() % 2 == 1 {
        lengths.extend_from_slice(&pattern.iter().map(|n| *n * thickness).collect::<Vec<Epx>>());
    }
    let radius: Epx = rect.w.min(rect.h) / 2.0 - thickness / 2.0;
    if lengths.iter().any(|l| *l <= Epx::ZERO) || radius <= Epx::ZERO {
        return;
    }
    // A length along the ring becomes an angle: plain numbers from here.
    let degrees_per_epx: f32 = 360.0 / (std::f32::consts::TAU * radius.0);
    let period: f32 = lengths.iter().map(|l| l.0).sum::<f32>() * degrees_per_epx;
    let mut offset: f32 = 0.0;
    for pair in lengths.chunks(2) {
        let dash: f32 = pair[0].0 * degrees_per_epx;
        push_shown(out, Draw::Arc { rect, color, from, sweep, thickness, dash: (offset, dash, period) });
        offset += (pair[0] + pair[1]).0 * degrees_per_epx;
    }
}

/// The dashed border (`border_dash=`): one pass around the plate's
/// perimeter — top edge left→right, right edge down, bottom edge right→
/// left, left edge up — the pattern running continuously across the
/// corners like WPF's StrokeDashArray. The stroke sits INSIDE the box like
/// the solid border; each dash is a crisp axis-aligned `Draw::Line`
/// (FanRust docs/DECISIONS.md D257).
fn dash_quads(out: &mut Vec<Draw>, rect: RectEpx, border: Epx, color: Color_Straight_Srgb_4xU8_RGBA, pattern: &[f32]) {
    let mut lengths: Vec<Epx> = pattern.iter().map(|n| *n * border).collect();
    if lengths.len() % 2 == 1 {
        lengths.extend_from_slice(&pattern.iter().map(|n| *n * border).collect::<Vec<Epx>>());
    }
    if lengths.iter().any(|l| *l <= Epx::ZERO) || rect.w <= Epx::ZERO || rect.h <= Epx::ZERO {
        return;
    }
    // (start point, direction, length) per edge, clockwise from top-left.
    let edges: [(PointEpx, (f32, f32), Epx, Side); 4] = [
        (PointEpx { x: rect.x, y: rect.y }, (1.0, 0.0), rect.w, Side::Top),
        (PointEpx { x: rect.x + rect.w, y: rect.y }, (0.0, 1.0), rect.h, Side::Right),
        (PointEpx { x: rect.x + rect.w, y: rect.y + rect.h }, (-1.0, 0.0), rect.w, Side::Bottom),
        (PointEpx { x: rect.x, y: rect.y + rect.h }, (0.0, -1.0), rect.h, Side::Left),
    ];
    let mut i: usize = 0; // which pattern entry
    let mut left: Epx = lengths[0]; // what remains of it
    let mut on: bool = true;
    for (start, dir, len, side) in edges {
        let mut t: Epx = Epx::ZERO;
        while t < len {
            let run: Epx = left.min(len - t);
            if on && run > Epx::ZERO {
                // The dash along the edge, `border` thick toward the inside.
                let (x0, y0): (Epx, Epx) = (start.x + dir.0 * t, start.y + dir.1 * t);
                let (x1, y1): (Epx, Epx) = (start.x + dir.0 * (t + run), start.y + dir.1 * (t + run));
                let quad: RectEpx = if dir.1 == 0.0 {
                    let top: Epx = if dir.0 > 0.0 { y0 } else { y0 - border };
                    RectEpx { x: x0.min(x1), y: top, w: (x1 - x0).abs(), h: border }
                } else {
                    let leftx: Epx = if dir.1 > 0.0 { x0 - border } else { x0 };
                    RectEpx { x: leftx, y: y0.min(y1), w: border, h: (y1 - y0).abs() }
                };
                push_shown(out, Draw::Line { rect: quad, color, side });
            }
            t += run;
            left -= run;
            if left <= Epx(0.0001) {
                i = (i + 1) % lengths.len();
                left = lengths[i];
                on = !on;
            }
        }
    }
}

/// One edge of an area: from `near`, `size` long, `[start, length]` in
/// pixels, each end snapped to its nearest pixel. A size above 0 keeps a
/// pixel at least: it must not vanish.
fn snapped(near: Epx, size: Epx, px_per_epx: f32) -> (f32, f32) {
    let start: f32 = (near.0 * px_per_epx).round();
    (start, if size > Epx::ZERO { (((near + size).0 * px_per_epx).round() - start).max(1.0) } else { 0.0 })
}

/// Where an area (a plate, a picture, a box of a page) lands at
/// `px_per_epx`, in pixels, `[x, y, w, h]`: each of its edges snaps to its
/// nearest pixel, from its own place in epx. Both renderers place every
/// `Draw::Quad` with it.
///
/// Needed so two boxes that share an edge in epx share it in pixels: a far
/// edge left inside a pixel is drawn as part cover, the next box starts at
/// the next whole pixel, and what lies under shows between them as a
/// hairline.
///
/// Gotcha: an area's size in pixels depends on where it sits, a pixel
/// more or less: unseen on a plate, a different weight on a line.
///
/// WARNING: never for a line, nor for a border's thickness: a 1-epx line
/// placed with it is 1 pixel or 2 by where it sits. A line is a
/// `Draw::Line` (`line_px_box`); a thickness goes through `stroke_px`. Nor for
/// a circle (`curve_px_box`).
pub fn area_px_box(rect: &RectEpx, px_per_epx: f32) -> [f32; 4] {
    let (x, w): (f32, f32) = snapped(rect.x, rect.w, px_per_epx);
    let (y, h): (f32, f32) = snapped(rect.y, rect.h, px_per_epx);
    [x, y, w, h]
}

/// Where a round shape (`Draw::Circle`, `Draw::Arc`) lands at `px_per_epx`,
/// in pixels, `[x, y, w, h]`: just where layout put it, its place and its size
/// with their fractions. Both renderers place each one with it.
///
/// Needed so a disc in the middle of a ring is there on the screen too: at 1.5
/// a disc of 20 epx in a ring of 30 starts 7.5 pixels in, and rounded to 8 it
/// had 8 pixels on one side and 7 on the other. Its edge is smoothed anyway, so
/// it gains nothing from a whole pixel.
///
/// Gotcha: one that starts between two pixels has softer sides, a thin ring
/// most.
///
/// WARNING: its smoothed edge reaches up to half a pixel past the box. A
/// renderer that draws the box alone cuts it off.
pub fn curve_px_box(rect: &RectEpx, px_per_epx: f32) -> [f32; 4] {
    [rect.x.0 * px_per_epx, rect.y.0 * px_per_epx, rect.w.0 * px_per_epx, rect.h.0 * px_per_epx]
}

/// How thick a stroke of `thickness` is at `px_per_epx`, in whole
/// pixels: a pixel at least, 0 for none. Both renderers take a box's
/// border from it, and `line_px_box` a line's thickness.
///
/// Needed so a stroke has one weight wherever it sits, a border's four
/// sides and a line alike: a fraction of a pixel is drawn as a sharp pixel
/// and a half-strength one, a soft edge; and a thickness worked out from
/// two snapped edges is 1 pixel or 2 by where it sits.
///
/// Gotcha: a curve's stroke (a Circle's ring, an Arc) keeps its fraction:
/// its edge is smoothed anyway.
///
/// WARNING: a straight stroke's thickness that a renderer hands to a
/// shader or a painter goes through here, never `thickness * px_per_epx`
/// alone.
pub fn stroke_px(thickness: Epx, px_per_epx: f32) -> f32 {
    if thickness > Epx::ZERO { (thickness.0 * px_per_epx).round().max(1.0) } else { 0.0 }
}

/// Where a thin line (`Draw::Line`) lands at `px_per_epx`, in pixels,
/// `[x, y, w, h]`: along its side, both ends snap to whole pixels as an
/// area's edges do; across, its thickness is a stroke's (`stroke_px`),
/// measured in from the line's snapped edge on `side`. Both renderers draw
/// every `Draw::Line` with it.
///
/// Needed so every line is the same number of pixels thick wherever it
/// sits: a 1.5-pixel line whose two edges snap on their own is 1 pixel or
/// 2 by where it starts. Measured from one edge, a box's line ends on the
/// box's edge: a table's right line on the table's right edge.
///
/// WARNING: a new thin thing (a separator, a bar, a mark) gets here by
/// being pushed as a `Draw::Line`. Pushed as a `Draw::Quad` it is placed as
/// an area, and its weight changes with where it sits.
pub fn line_px_box(rect: &RectEpx, side: Side, px_per_epx: f32) -> [f32; 4] {
    let across = |near: Epx, size: Epx, is_far_side: bool| -> (f32, f32) {
        let thickness: f32 = stroke_px(size, px_per_epx);
        if is_far_side { (((near + size).0 * px_per_epx).round() - thickness, thickness) } else { ((near.0 * px_per_epx).round(), thickness) }
    };
    match side {
        Side::Top | Side::Bottom => {
            let (x, w): (f32, f32) = snapped(rect.x, rect.w, px_per_epx);
            let (y, h): (f32, f32) = across(rect.y, rect.h, side == Side::Bottom);
            [x, y, w, h]
        }
        Side::Left | Side::Right => {
            let (x, w): (f32, f32) = across(rect.x, rect.w, side == Side::Right);
            let (y, h): (f32, f32) = snapped(rect.y, rect.h, px_per_epx);
            [x, y, w, h]
        }
    }
}

/// Adds `d` to a draw list unless it changes no pixel
/// (`Draw::draws_nothing`). Every plate, circle, arc, image and text of
/// `walk` goes through here.
///
/// Needed so the rule is spelled once: a new kind of box that pushed its
/// own quad straight onto the list would bring the wasted layers back.
pub(crate) fn push_shown(out: &mut Vec<Draw>, d: Draw) {
    if !d.draws_nothing() {
        out.push(d);
    }
}

/// An atlas slice as draws the renderer already knows — its whole
/// picture through a window — so no host ever meets a slice id.
///
/// A 9-slice (`edge=`) is up to nine windows: the corners keep their own
/// size (one picture pixel = one epx), the edges stretch one way, the
/// middle both; when `rect` is smaller than two corners, all bands shrink
/// together. A trimmed slice lays out as its untrimmed box (fitted like a
/// whole picture) and draws only its own pixels inside it; `cover`'s
/// overhang is cut off at `rect`.
fn push_slice(out: &mut Vec<Draw>, rect: RectEpx, s: &ImageSlice, tint: Color_Straight_Srgb_4xU8_RGBA, fit: Fit, sampling: Sampling) {
    let [sx, sy, sw, sh] = s.rect.map(f32::from);
    if s.has_edge() {
        let [l, t, r, b] = s.edge.map(f32::from);
        // Epx one picture pixel of a band takes: 1, less when `rect` is
        // too small for two corners.
        let mut k: f32 = 1.0;
        if l + r > 0.0 {
            k = k.min(rect.w.0 / (l + r));
        }
        if t + b > 0.0 {
            k = k.min(rect.h.0 / (t + b));
        }
        let k: f32 = k.max(0.0);
        let xs: [Epx; 4] = [rect.x, rect.x + Epx(l * k), rect.x + rect.w - Epx(r * k), rect.x + rect.w];
        let ys: [Epx; 4] = [rect.y, rect.y + Epx(t * k), rect.y + rect.h - Epx(b * k), rect.y + rect.h];
        let us: [f32; 4] = [sx, sx + l, sx + sw - r, sx + sw];
        let vs: [f32; 4] = [sy, sy + t, sy + sh - b, sy + sh];
        for row in 0..3 {
            for col in 0..3 {
                let (w, h): (Epx, Epx) = (xs[col + 1] - xs[col], ys[row + 1] - ys[row]);
                let (ww, wh) = (us[col + 1] - us[col], vs[row + 1] - vs[row]);
                if w <= Epx::ZERO || h <= Epx::ZERO || ww <= 0.0 || wh <= 0.0 {
                    continue;
                }
                push_shown(out, Draw::Image { rect: RectEpx { x: xs[col], y: ys[row], w, h }, image: s.picture, tint, fit: Fit::Distort, window: Some([us[col], vs[row], ww, wh]), sampling });
            }
        }
        return;
    }
    if !s.is_trimmed() {
        push_shown(out, Draw::Image { rect, image: s.picture, tint, fit, window: Some([sx, sy, sw, sh]), sampling });
        return;
    }
    if rect.w <= Epx(0.0) || rect.h <= Epx(0.0) {
        return;
    }
    // The untrimmed box placed in `rect` the way the renderer fits a
    // whole picture: its corner (bx, by) and its scale per axis.
    let [uw, uh, ox, oy] = s.untrimmed.map(f32::from);
    // `kx`, `ky`: epx one picture pixel takes along each axis.
    let (bx, by, kx, ky): (Epx, Epx, f32, f32) = match fit {
        Fit::Distort => (rect.x, rect.y, rect.w.0 / uw, rect.h.0 / uh),
        Fit::Contain | Fit::Cover => {
            let k: f32 = if fit == Fit::Contain { (rect.w.0 / uw).min(rect.h.0 / uh) } else { (rect.w.0 / uw).max(rect.h.0 / uh) };
            (rect.x + (rect.w - Epx(uw * k)) / 2.0, rect.y + (rect.h - Epx(uh * k)) / 2.0, k, k)
        }
    };
    let (qx, qy): (Epx, Epx) = (bx + Epx(ox * kx), by + Epx(oy * ky));
    let (x0, y0): (Epx, Epx) = (qx.max(rect.x), qy.max(rect.y));
    let (x1, y1): (Epx, Epx) = ((qx + Epx(sw * kx)).min(rect.x + rect.w), (qy + Epx(sh * ky)).min(rect.y + rect.h));
    if x1 <= x0 || y1 <= y0 {
        return;
    }
    let window: [f32; 4] = [sx + (x0 - qx).0 / kx, sy + (y0 - qy).0 / ky, (x1 - x0).0 / kx, (y1 - y0).0 / ky];
    push_shown(out, Draw::Image { rect: RectEpx { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }, image: s.picture, tint, fit: Fit::Distort, window: Some(window), sampling });
}

/// What an `Image` shows of a picture that is made of outlines (an SVG),
/// beyond the file: the color of its `currentColor` shapes, and where its
/// motion is.
///
/// Needed in a draw because a renderer draws such a picture's pixels
/// itself, at the size the box shows it: the color and the time are part
/// of which pixels it draws.
///
/// A picture of pixels (a PNG) has neither: its `Image`'s `color=` is in
/// the draw's `tint`.
/// The most words of its picture's parts one Image is given in a
/// frame: what `picture_parts` reads. Words past these are not drawn.
pub const MAX_PICTURE_PART_WORDS: usize = 64;

/// The room after each letter of the `Draw::Text` at `draws[text_at]`:
/// that of the `Draw::TextLook` right before it, zero with none.
///
/// Needed by each renderer, to lay the text out as layout measured it.
pub fn text_letter_spacing(draws: &[Draw], text_at: usize) -> Epx {
    match text_at.checked_sub(1).map(|before| &draws[before]) {
        Some(Draw::TextLook { letter_spacing }) => *letter_spacing,
        _ => Epx::ZERO,
    }
}

/// What the page gives the parts of the picture of the Image at
/// `draws[image_at]`: the `Draw::PicturePart` commands before it, read
/// into `given`.
///
/// Needed by each renderer, which hands them to the picture's drawer
/// with the Image's `PictureLook`. `given` is the caller's, so a frame
/// makes no allocation for them.
///
/// Returns the words read, empty for an Image with none.
pub fn picture_parts<'given, 'page>(page: &'page Page, draws: &[Draw], image_at: usize, given: &'given mut [PartGiven<'page>; MAX_PICTURE_PART_WORDS]) -> &'given [PartGiven<'page>] {
    let mut before: usize = image_at;
    if before > 0 && matches!(draws[before - 1], Draw::PictureLook { .. }) {
        before -= 1;
    }
    let mut count: usize = 0;
    while before > 0 && count < MAX_PICTURE_PART_WORDS {
        let Draw::PicturePart { lane, value } = draws[before - 1] else { break };
        if let Some((id, word)) = PartWord::of_lane(page.str(lane)) {
            given[count] = PartGiven { id, word, value };
            count += 1;
        }
        before -= 1;
    }
    &given[..count]
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PictureLook {
    /// The `Image`'s `color=`, opaque: what the picture's shapes drawn
    /// in `currentColor` show. `None` is black, as an SVG shows where
    /// nothing gives it a color.
    pub current_color: Option<Color_Straight_Srgb_4xU8_RGBA>,
    /// Where the picture's motion is (`PropKey::PictureTime`), or `None`
    /// for the picture at rest, as it shows while nothing plays it.
    pub time: Option<Seconds>,
}

impl PictureLook {
    /// A picture at rest, its `currentColor` shapes black.
    pub const AT_REST: PictureLook = PictureLook { current_color: None, time: None };
}

pub(crate) fn mul_alpha(c: Color_Straight_Srgb_4xU8_RGBA, opacity: f32) -> Color_Straight_Srgb_4xU8_RGBA {
    let mut c = c;
    c.0[3] = (c.0[3] as f32 * opacity).round().clamp(0.0, 255.0) as u8;
    c
}

/// The check mark before the words of a picked row: a `DropDown`'s, or an item
/// of a `Menu` that can be picked. `words` is the row's room for both, `side`
/// the mark's.
fn row_mark(words: RectEpx, side: Epx, thickness: Epx, color: Color_Straight_Srgb_4xU8_RGBA) -> Draw {
    Draw::Mark { rect: RectEpx { x: words.x, y: words.y + (words.h - side) / 2.0, w: side, h: side }, mark: Mark::Check, color, thickness }
}

/// A node's color for `key`, with the opacity its draw walk carries.
///
/// Needed as a function marked to fold into the walk: the walk asks it
/// up to five times a node, and as a call of its own each ask cost
/// about ten instructions more.
#[inline(always)]
fn tinted(page: &Page, res: &Resolved, id: NodeId, key: PropKey, opacity: f32) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
    res.color(page, id, key).map(|c| mul_alpha(c, opacity))
}

/// The color behind an Input's words: `background=`, else Godot's default
/// LineEdit plate, (0.1, 0.1, 0.1) at 0.6.
fn input_plate(page: &Page, res: &Resolved, id: NodeId, opacity: f32) -> Color_Straight_Srgb_4xU8_RGBA {
    tinted(page, res, id, PropKey::Background, opacity).unwrap_or(mul_alpha(Color_Straight_Srgb_4xU8_RGBA([0x1A, 0x1A, 0x1A, 0x99]), opacity))
}

/// The color under the selected words of an Input or a Document:
/// `selection_color=`, else that of its words at a quarter, which shows on a
/// light page and on a dark one.
///
/// `ink`: the words' color, `opacity` in it.
fn selection_color(page: &Page, res: &Resolved, id: NodeId, ink: Color_Straight_Srgb_4xU8_RGBA, opacity: f32) -> Color_Straight_Srgb_4xU8_RGBA {
    let [red, green, blue, alpha]: [u8; 4] = ink.0;
    tinted(page, res, id, PropKey::SelectionColor, opacity).unwrap_or(Color_Straight_Srgb_4xU8_RGBA([red, green, blue, ((u32::from(alpha) * 64 + 127) / 255) as u8]))
}

/// How a Label lines its text up in its box, across and down, as the
/// walk draws it: start, center or end, `Start` where it writes nothing.
///
/// Needed by a hit on a link (`Runtime::place_taps`), which finds the
/// words where the walk drew them.
pub(crate) fn label_text_align(page: &Page, res: &Resolved, id: NodeId) -> (TextAlign, TextAlign) {
    (text_align(page, res, id, PropKey::TextHalign, TextAlign::Start), text_align(page, res, id, PropKey::TextValign, TextAlign::Start))
}

pub(crate) fn text_align(page: &Page, res: &Resolved, id: NodeId, key: PropKey, default: TextAlign) -> TextAlign {
    // Per-axis words (the compile G0057 fence refuses the rest at load).
    if key == PropKey::TextHalign {
        match Halign::read(res, page, id, key) {
            Some(Halign::Left) => TextAlign::Start,
            Some(Halign::Center) => TextAlign::Center,
            Some(Halign::Right) => TextAlign::End,
            None => default,
        }
    } else {
        match TextValign::read(res, page, id, key) {
            Some(TextValign::Top) => TextAlign::Start,
            Some(TextValign::Center) => TextAlign::Center,
            Some(TextValign::Bottom) => TextAlign::End,
            None => default,
        }
    }
}

/// Does a `when disabled` on this node (its own or a style's) write
/// `opacity`? Then the file decides the disabled look, not the built-in.
fn authored_disabled_opacity(page: &Page, id: NodeId) -> bool {
    let n = &page.nodes[id];
    page.whens[n.whens.0 as usize..(n.whens.0 + n.whens.1) as usize]
        .iter()
        .any(|w| w.state == State::StateDisabled && page.props[w.props.0 as usize..(w.props.0 + w.props.1) as usize].iter().any(|p| p.key == PropKey::Opacity))
}

/// Does this box cut its subtree at its own rectangle? Scroll viewports
/// clip; so does `clip_contents=true`, and a Label with `clip_text=end`
/// or `path` cuts its own text. A slot region clips when something inside it
/// reaches past its edge (`slot_content_leaves`). A WRITTEN size is hard too: a box
/// with an exact `width=`/`height=` or a `max_*` cap cuts whatever pokes
/// past it on that axis — the human wrote the number, so the box is
/// neither enlarged nor spilled. Two children are left alone: one hanging
/// out through a NEGATIVE margin (a badge, the app-bar labels — "stick
/// out on purpose") and an `overlay=true` one (outside the box's
/// accounting by declaration). A Label with a written size always cuts —
/// only the renderer can measure its text. A `text_fit=stretch` Label is
/// the one that does not: its glyph's ink is pulled over the Label's
/// rectangle, so nothing pokes past, and a clip is a screen-straight
/// rectangle that does not turn with a turned box: it cut a turned speech
/// bubble where its unturned rectangle ends. A box that shows only a part
/// of itself (`reveal_x`/`reveal_y` under 1) cuts what it holds at that
/// part (`shows_a_part`). The box of the tabs in a Dock's bar with a box after
/// them cuts them while they do not fit (`dock::strip_scrolling_in`).
///
/// One answer for two consumers, so the picture and the finger never
/// disagree (GPAR37): draw pushes the clip and `hit` rejects a point a
/// clipping ancestor cut — a button's clipped half takes no taps.
pub(crate) fn clips(page: &Page, res: &Resolved, rects: &[RectEpx], id: NodeId) -> bool {
    clips_knowing(page, res, rects, id, || is_stretched_label(page, res, id), || label_clip_text(page, res, id))
}

/// How a Label cuts a text too long for its box (`clip_text=`).
fn label_clip_text(page: &Page, res: &Resolved, id: NodeId) -> ClipText {
    ClipText::read(res, page, id, PropKey::ClipText).unwrap_or(ClipText::NoClip)
}

/// Whether a Label is `text_fit=stretch`: its one glyph pulled over its
/// rectangle.
fn is_stretched_label(page: &Page, res: &Resolved, id: NodeId) -> bool {
    TextFit::read(res, page, id, PropKey::TextFit) == Some(TextFit::Stretch)
}

/// `clips`, for a caller that knows the Label's `text_fit=` and
/// `clip_text=` already: `is_stretched` is asked only for a Label with a
/// written size, `clip_text` only for a Label.
///
/// Needed because a property's read is about 270 instructions, and the
/// draw walk reads a Label's `text_fit=` and `clip_text=` for the
/// Label's own draw: asked a second time here, a page of forty sized
/// Labels drew its first frame 0.3 % slower, and the list page's draw
/// 2.2 %.
fn clips_knowing(page: &Page, res: &Resolved, rects: &[RectEpx], id: NodeId, is_stretched: impl FnOnce() -> bool, clip_text: impl FnOnce() -> ClipText) -> bool {
    let node = &page.nodes[id];
    let pl = res.placement_of(id);
    let written_x = pl.max_width.is_some() || pl.max_width_fill || matches!(pl.width, Len::Exact(_));
    let written_y = pl.max_height.is_some() || pl.max_height_fill || matches!(pl.height, Len::Exact(_));
    let written_overflow = (written_x || written_y)
        && ((node.kind == Kind::Label && !is_stretched()) || node.kind != Kind::Label && {
            let own = rects[id];
            let neg = |m: Option<Epx>| m.is_some_and(|v| v < Epx::ZERO);
            // Placed children: what is laid out inside this box decides
            // whether it clips, seat moves included (B25).
            res.children(page, id).any(|c| {
                let r = rects[c];
                let pc = res.placement_of(c);
                if res.gone(page, c) || res.bool(page, c, PropKey::Overlay).unwrap_or(false) {
                    return false;
                }
                let px = written_x && ((r.x < own.x - Epx(0.01) && !neg(pc.margin[0])) || (r.x + r.w > own.x + own.w + Epx(0.01) && !neg(pc.margin[2])));
                let py = written_y && ((r.y < own.y - Epx(0.01) && !neg(pc.margin[1])) || (r.y + r.h > own.y + own.h + Epx(0.01) && !neg(pc.margin[3])));
                px || py
            })
        });
    node.kind.is_scroller() || crate::dock::strip_scrolling_in(page, id).is_some_and(|_| res.children(page, id).any(|tab| rects[tab].x < rects[id].x - Epx(0.01) || rects[tab].right() > rects[id].right() + Epx(0.01))) || (node.kind == Kind::Slot && slot_content_leaves(page, res, rects, rects[id], id)) || res.bool(page, id, PropKey::ClipContents).unwrap_or(false) || (node.kind == Kind::Label && clip_text() != ClipText::NoClip) || written_overflow || shows_a_part(page, res, id)
}

/// Does anything inside the slot region `region` (rect `own`) reach past
/// its edge: a box laid out past it, a box that moves, scales, turns or
/// swings (it may draw past where it is laid out), text (its letters may
/// hang out of their box), a text box (its selection handles hang below
/// it) or a Surface (code draws it)?
///
/// Needed so a region whose content stays inside draws with no clip: each
/// clip is a scissor change and a draw call more, and a slider's two
/// regions (`track`, `progress`) cost five sliders on one page ten of
/// them, 0.8 ms a frame on an old phone's GL driver.
///
/// A gone box and what it holds count for nothing: they draw nothing.
fn slot_content_leaves(page: &Page, res: &Resolved, rects: &[RectEpx], own: RectEpx, region: NodeId) -> bool {
    res.children(page, region).any(|c| {
        if res.gone(page, c) {
            return false;
        }
        let r: RectEpx = rects[c];
        let m = &res.motion[c.index()];
        let moves: bool = m.translate != PointEpx::ZERO || m.scale != [1.0, 1.0] || m.rotate != 0.0 || m.rotate_x != 0.0 || m.rotate_y != 0.0 || m.translate_z != Epx::ZERO;
        let past: bool = r.x < own.x - Epx(0.01) || r.y < own.y - Epx(0.01) || r.x + r.w > own.x + own.w + Epx(0.01) || r.y + r.h > own.y + own.h + Epx(0.01);
        moves || past || res.prop_as_written(page, c, PropKey::Text).is_some() || matches!(page.nodes[c].kind, Kind::Input | Kind::Surface) || slot_content_leaves(page, res, rects, own, c)
    })
}

/// Does this box show only a part of itself (`reveal_x` or `reveal_y`
/// under 1) and hold something to cut: children, or text of its own?
///
/// Needed because what a revealed box holds keeps its full size: without
/// a cut, a panel sliding shut still shows its buttons and takes taps on
/// them.
///
/// A bare bar (a slider's fill) holds nothing, and a box at rest shows
/// all of itself: neither is cut.
fn shows_a_part(page: &Page, res: &Resolved, id: NodeId) -> bool {
    let part = |key: PropKey| res.num(page, id, key).is_some_and(|f| f < 1.0);
    (part(PropKey::RevealX) || part(PropKey::RevealY)) && (res.children(page, id).next().is_some() || res.prop_as_written(page, id, PropKey::Text).is_some())
}

/// The retained draw's bookkeeping for one walk (B36-DES stage 3,
/// `DrawCache`): what last frame's list holds per node, so a node whose
/// subtree is clean has its run COPIED from that list instead of walked,
/// and the tables the walk fills in for the next frame.
struct Patch<'p> {
    /// Last frame's list — the source of the copied runs.
    prev: &'p [Draw],
    /// Per node: its run (start, end) — the node's own commands and its
    /// whole subtree's, pops included. In `prev` until the walk visits
    /// the node, in the new list after.
    ///
    /// One table, written in place: a node the walk does not reach (a
    /// part of the page that is `gone`) is neither read nor written.
    span: Vec<(u32, u32)>,
    /// Per node: the walk's inputs from outside the subtree at its last
    /// visit — the ancestors' opacity product and whether an ancestor's
    /// translate/scale moved the rects (a non-identity `Xform` in
    /// `walk`) — and the frame stamp of that visit. A run is copied only
    /// when all three match: same opacity, no moved rects either time,
    /// visited last frame (a subtree under a box that was `gone` was not
    /// walked and holds a stale run). Written in place, like `span`.
    ctx: Vec<(f32, bool, u32)>,
    /// Per node: does its subtree (itself included) hold a node whose
    /// look or rect changed? Only a clean subtree is copied.
    dirty_sub: &'p [bool],
    /// The placed tree, for stamping a copied subtree's nodes.
    tree: &'p PlacedTree,
    /// This frame's stamp.
    frame: u32,
    /// Per node: the `clips` answer (kept for copied nodes) — the cache
    /// asks it for a changed node's parent next frame.
    clip: Vec<bool>,
    stack: Vec<NodeId>,
    /// Commands copied rather than emitted (the locality counter's
    /// other half).
    copied: usize,
}

impl Patch<'_> {
    /// Books a copied run: every node of `id`'s subtree that the last
    /// walk visited keeps last frame's span moved by `delta`, its
    /// context, and takes this frame's stamp. A node the last walk did
    /// not reach (under a `gone` or `space_only` box, a repeat slot not
    /// live) keeps its stale stamp and is not descended into — its run
    /// is not in the list, and when its box shows again it must be
    /// walked, never copied.
    fn shift_subtree(&mut self, id: NodeId, delta: i64) {
        let last: u32 = self.frame.wrapping_sub(1);
        self.stack.clear();
        self.stack.push(id);
        while let Some(d) = self.stack.pop() {
            let i = d.index();
            if self.ctx[i].2 != last {
                continue;
            }
            let (s, e) = self.span[i];
            self.span[i] = ((s as i64 + delta) as u32, (e as i64 + delta) as u32);
            self.ctx[i].2 = self.frame;
            // As the walk goes: the boxes that a text places are children in
            // the paint order alone.
            self.stack.extend(self.tree.paint_children(d));
        }
    }
}

/// One node and its subtree onto `out`. `patch`: the retained road's
/// books (`None` = the plain walk); `xf`: what the ancestors' translate
/// and scale did to every rect under them (`Xform`) — a run under a
/// non-identity one is never copied: it was made from other rects.
#[allow(clippy::too_many_arguments)]
fn walk(page: &Page, res: &Resolved, rects: &[RectEpx], id: NodeId, opacity: f32, skip: &[NodeId], out: &mut Vec<Draw>, mut patch: Option<&mut Patch<'_>>, xf: Xform) {
    let start: usize = out.len();
    let under_motion: bool = !xf.is_identity();
    if let Some(p) = patch.as_deref_mut() {
        let (o, m, stamp) = p.ctx[id.index()];
        if !under_motion && !m && stamp == p.frame.wrapping_sub(1) && o == opacity && !p.dirty_sub[id.index()] {
            let (s, e) = p.span[id.index()];
            out.extend_from_slice(&p.prev[s as usize..e as usize]);
            p.copied += (e - s) as usize;
            p.shift_subtree(id, start as i64 - s as i64);
            return;
        }
        p.span[id.index()] = (start as u32, start as u32);
        p.ctx[id.index()] = (opacity, under_motion, p.frame);
        p.clip[id.index()] = false;
    }
    if skip.contains(&id) || res.gone(page, id) || res.hidden(page, id) {
        return;
    }
    let node = &page.nodes[id];
    // A length gogo has of its own in this node.
    let own = |length: Epx| res.zoomed(id, length);
    let pivot = pivot_frac(page, res, id);
    let base: RectEpx = xf.apply(rects[id]);
    // A 3D turn (an anim's `rotate.x` or `rotate.y`, or the `tap_pulse`
    // turnstile) and a move in depth (`translate.z`): the depth becomes
    // a size and a place here, so all that follows moves a flat box.
    let Some((motion, turn)): Option<(crate::anim::Motion, Option<Draw>)> = seen_in_depth(res, rects, id, res.motion_of(id), base, pivot) else { return };
    let rect = moved(base, &motion, pivot);
    // `scale` means the whole picture at that size (Godot's canvas
    // transform, GPAR43): the rects shrink in the child shift below, and
    // the sizes that come from props, not rects — glyph size, corner
    // radius, border width — are multiplied over this walk's draws at the
    // end. Without the second half, `when held scale=0.9` on a captioned
    // button keeps full-size text poking out of a 90 % plate.
    let scaled_from = if motion.scale != [1.0, 1.0] { Some(out.len()) } else { None };
    let state: u16 = res.states.get(id.index()).copied().unwrap_or(0);
    // One value per node: the ladder's `opacity` (declared, `when`, code)
    // with the built-in disabled dim as its bottom rung — an authored
    // `when disabled opacity=` replaces the dim, a plain `opacity=` does
    // not — and an anim that owns the channel on top of everything. The
    // ancestors' product multiplies down the tree; nothing else does.
    let opacity = opacity * own_opacity(page, res, id);
    // `brightness=`: the node's own, 1 for most. The commands of the
    // node and of the boxes in it are darkened at the end of this walk.
    let brightness: f32 = res.brightness(page, id);
    let corner: Epx = res.length(page, id, PropKey::CornerRadius).unwrap_or(Epx::ZERO);
    // Per-corner radii: the file-order walk decides — the uniform
    // `corner_radius=` writes all four, a per-corner key after it wins
    // that corner, a uniform after a per-corner key stomps it back.
    let corners = corner_set(page, res, id, corner);
    let uniform = corners[0] == corners[1] && corners[1] == corners[2] && corners[2] == corners[3];
    // `border_dash=`: the dash/gap lengths in border_thickness units (WPF
    // StrokeDashArray; an odd list repeats to even out). A dashed plate
    // draws its fill with no border, then the dashes as crisp quads
    // walking the perimeter (D257: never antialiased line ends).
    let dash: Vec<f32> = res.prop(page, id, PropKey::BorderDash).map(|v| page.list(v).iter().filter_map(|x| if let Value::VNum(n) = x { Some(*n) } else { None }).collect()).unwrap_or_default();
    let plate_quad = |out: &mut Vec<Draw>, rect: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA, border: Epx, border_color: Color_Straight_Srgb_4xU8_RGBA| {
        if !dash.is_empty() && border > Epx::ZERO {
            if uniform {
                push_shown(out, Draw::Quad { rect, color, corner: corners[0], border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
            } else {
                push_shown(out, Draw::QuadCorners { rect, color, corners, border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
            }
            dash_quads(out, rect, border, border_color, &dash);
        } else if uniform {
            push_shown(out, Draw::Quad { rect, color, corner: corners[0], border, border_color });
        } else {
            push_shown(out, Draw::QuadCorners { rect, color, corners, border, border_color });
        }
    };
    let border: Epx = res.length(page, id, PropKey::BorderThickness).unwrap_or(Epx::ZERO);
    let border_color = tinted(page, res, id, PropKey::BorderColor, opacity).unwrap_or(Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT);
    // Text color is `font_color=` alone — `color=` on a text box is refused
    // at build (G2002), so no fallback reads it.
    let text_color = || res.font_color(page, id).map(|c| mul_alpha(c, opacity)).unwrap_or(mul_alpha(DEFAULT_TEXT_COLOR, opacity));
    // Text sits inside the node's padding and border (WPF Padding).
    let pad = res.placement_of(id).padding;
    let text_rect: RectEpx = rect.inset(EdgesEpx::from_array(pad.map(|side| side + border)));
    // A templated Check/Radio/Toggle (a body of its own) is a blank toggle
    // surface: no chrome unless the file paints it.
    let templated = node.kind.is_press_surface() && !node.kind.is_button() && page.has_body(id);
    // A Label's `text_fit=` and `clip_text=`, read once for the clip rule
    // and for the Label's own draw below.
    let is_stretched: bool = node.kind == Kind::Label && is_stretched_label(page, res, id);
    let clip_text: ClipText = if node.kind == Kind::Label { label_clip_text(page, res, id) } else { ClipText::NoClip };
    let clip = clips_knowing(page, res, rects, id, || is_stretched, || clip_text);
    if let Some(p) = patch.as_deref_mut() {
        p.clip[id.index()] = clip;
    }
    // GP33 `automatic=arc`: the wedge [from, from + fraction x sweep] is
    // the mask this slot's content shows through — content-independent
    // (a Gradient ring under it reveals by value the same way), and hits
    // agree (`wedge_contains`). A full span needs no mask.
    let wedge = if let crate::page::Auto::Arc { from, sweep, .. } = node.auto {
        let span = sweep * res.auto_frac(page, id);
        if span < 360.0 {
            out.push(Draw::WedgePush { cx: rect.x + rect.w / 2.0, cy: rect.y + rect.h / 2.0, from, span });
            true
        } else {
            false
        }
    } else {
        false
    };
    let rotated = motion.rotate != 0.0;
    if rotated {
        out.push(Draw::RotatePush { angle: motion.rotate, cx: rect.x + rect.w * pivot.0, cy: rect.y + rect.h * pivot.1 });
    }
    // After the node's own turn: a box that turns is cut along its
    // turned sides, as the renderer cuts a clip inside a turn and as
    // `hit` reads it.
    if clip {
        out.push(Draw::ClipPush(rect));
    }
    let swung: bool = turn.is_some();
    if let Some(push) = turn {
        out.push(push);
    }

    // Any box has a plate (docs/gogo-design.md §8, E8 2026-08-31):
    // `background=` / a border on a Label, Image, Layers, stack or code
    // control draws behind its content exactly as on a Panel, padding
    // included. Nothing is drawn unless the file speaks a plate word, so
    // a plain box costs no quad. The kinds listed paint their own plate
    // (a Button's default chrome, a Slider's track, an Input's dark box)
    // or ARE their fill (Rectangle, Circle, Gradient).
    let paints_own_plate = matches!(node.kind, Kind::View | Kind::Panel | Kind::ListItem | Kind::Tab | Kind::TreeItem | Kind::Slot | Kind::Button | Kind::WindowButton | Kind::Check | Kind::Toggle | Kind::Radio | Kind::DropDown | Kind::Menu | Kind::MenuItem | Kind::Rectangle | Kind::Circle | Kind::Gradient | Kind::Slider | Kind::Input);
    if !paints_own_plate {
        if let Some(bg) = tinted(page, res, id, PropKey::Background, opacity) {
            plate_quad(out, rect, bg, border, border_color);
        } else if border > Epx(0.0) {
            plate_quad(out, rect, Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, border, border_color);
        }
    }

    // The node's words on one line, from the left of `rect`.
    let line_of_words = |out: &mut Vec<Draw>, rect: RectEpx, clip: ClipText| {
        if let Some(Value::VText { text, key }) = res.prop_as_written(page, id, PropKey::Text) {
            push_shown(out, Draw::Text { rect, text, key, font_size: res.text_size(page, id), color: text_color(), halign: TextAlign::Start, valign: TextAlign::Center, wrap: false, font: res.font(page, id).unwrap_or(NO_STR), clip });
        }
    };
    match node.kind {
        Kind::View | Kind::Panel | Kind::ListItem | Kind::Tab | Kind::TreeItem | Kind::Slot => {
            // The plate: View/Panel start on the blank slate — transparent
            // unless the file speaks `background=`.
            if let Some(bg) = tinted(page, res, id, PropKey::Background, opacity) {
                plate_quad(out, rect, bg, border, border_color);
            } else if border > Epx(0.0) {
                plate_quad(out, rect, Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, border, border_color);
            }
        }
        // The row picked, and an arrow: its list opens.
        Kind::DropDown => {
            let plate: Color_Straight_Srgb_4xU8_RGBA = tinted(page, res, id, PropKey::Background, opacity).unwrap_or(mul_alpha(DEFAULT_BUTTON_BACKGROUND, opacity));
            plate_quad(out, rect, plate, border, border_color);
            let side: Epx = own(ARROW_EPX);
            let arrow = RectEpx { x: text_rect.right() - side, y: text_rect.y + (text_rect.h - side) / 2.0, w: side, h: side };
            push_shown(out, Draw::Mark { rect: arrow, mark: Mark::Arrow, color: text_color(), thickness: own(ARROW_LINE) });
            line_of_words(out, text_rect.inset(EdgesEpx { right: own(ARROW_EPX + ARROW_GAP), ..EdgesEpx::ZERO }), ClipText::End);
        }
        // A row of a DropDown's list: a check mark at the picked one.
        Kind::Radio if node.is_drop_row => {
            if let Some(plate) = tinted(page, res, id, PropKey::Background, opacity) {
                plate_quad(out, rect, plate, border, border_color);
            } else if border > Epx(0.0) {
                plate_quad(out, rect, Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, border, border_color);
            }
            if state & SELECTED != 0 {
                push_shown(out, row_mark(text_rect, own(ROW_MARK_EPX), own(ROW_MARK_LINE), text_color()));
            }
            line_of_words(out, text_rect.inset(EdgesEpx { left: own(ROW_MARK_EPX + MARK_TEXT_GAP), ..EdgesEpx::ZERO }), ClipText::NoClip);
        }
        Kind::Button | Kind::WindowButton | Kind::Check | Kind::Toggle | Kind::Radio => {
            // Only a Button has a plate by default; a native mark draws its
            // box/ring/pill and nothing behind it.
            let native_mark = !node.kind.is_button() && !templated;
            let bg = tinted(page, res, id, PropKey::Background, opacity).or_else(|| if templated || native_mark { None } else { Some(mul_alpha(DEFAULT_BUTTON_BACKGROUND, opacity)) });
            if let Some(bg) = bg {
                plate_quad(out, rect, bg, border, border_color);
            } else if border > Epx(0.0) {
                plate_quad(out, rect, Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, border, border_color);
            }
            let mut text_rect = text_rect;
            let mut halign_default = TextAlign::Center;
            if native_mark {
                let selected = state & SELECTED != 0;
                let white = mul_alpha(DEFAULT_TEXT_COLOR, opacity);
                // The mark's fill is the PAGE's accent: the compiler keeps
                // it as this kind's default `color` when the page's theme
                // changes `accent` (`Compiler::finish`), and the look
                // answers it here. With the built-in palette asked
                // directly, a Check kept the default blue under `theme {
                // accent = purple }` while every other use of the word
                // followed.
                let accent = mul_alpha(res.color(page, id, PropKey::Color).or_else(|| page.default_accent()).unwrap_or(DEFAULT_TEXT_COLOR), opacity);
                // A Check smaller than its box draws a smaller box: a
                // task's Check in a line of text is the line's size.
                let check_side: Epx = own(CHECK_BOX_EPX).min(text_rect.w).min(text_rect.h).max(Epx::ZERO);
                let (mw, mh): (Epx, Epx) = match node.kind {
                    Kind::Toggle => (own(TOGGLE_PILL.w), own(TOGGLE_PILL.h)),
                    Kind::Check => (check_side, check_side),
                    _ => (own(CHECK_BOX_EPX), own(CHECK_BOX_EPX)),
                };
                let mark = RectEpx { x: text_rect.x, y: text_rect.y + (text_rect.h - mh) / 2.0, w: mw, h: mh };
                match node.kind {
                    Kind::Check => {
                        // The box's edge in the Check's text color, so it
                        // shows on a light plate as on a dark one; checked,
                        // all accent with a white check mark in it.
                        let edge: Color_Straight_Srgb_4xU8_RGBA = if selected { accent } else { text_color() };
                        push_shown(out, Draw::Quad { rect: mark, color: if selected { accent } else { Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT }, corner: own(Epx(2.0)), border: own(MARK_BORDER_EPX), border_color: edge });
                        if selected {
                            push_shown(out, Draw::Mark { rect: mark, mark: Mark::Check, color: white, thickness: Epx(mark.w.0 * CHECK_MARK_LINE_SHARE) });
                        }
                    }
                    Kind::Radio => {
                        // The ring in the Radio's text color, as a Check's
                        // box: it shows on a light plate as on a dark one;
                        // picked, the ring is accent, as its dot.
                        let edge: Color_Straight_Srgb_4xU8_RGBA = if selected { accent } else { text_color() };
                        push_shown(out, Draw::Circle { rect: mark, color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, border: own(MARK_BORDER_EPX), border_color: edge });
                        if selected {
                            let inset: Epx = own(CHECK_BOX_EPX - RADIO_DOT_EPX) / 2.0;
                            push_shown(out, Draw::Circle { rect: mark.inset(EdgesEpx::all(inset)), color: accent, border: Epx::ZERO, border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
                        }
                    }
                    _ => {
                        let pill = if selected { accent } else { mul_alpha(TOGGLE_OFF, opacity) };
                        push_shown(out, Draw::Quad { rect: mark, color: pill, corner: mh / 2.0, border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
                        let knob: Epx = own(TOGGLE_KNOB_EPX);
                        let inset = (mh - knob) / 2.0;
                        // A knob on its way to the other end shows where its
                        // glide is (`Resolved::knob`). Otherwise it sits at
                        // the Toggle's value (`value=` 0..1, written by a
                        // drag); with no value, at the selected end.
                        let fraction = res.knob.iter().find(|(n, _)| *n == id).map(|(_, f)| *f).unwrap_or_else(|| res.num(page, id, PropKey::Value).map(|v| v.clamp(0.0, 1.0)).unwrap_or(if selected { 1.0 } else { 0.0 }));
                        let x = mark.x + inset + (mark.right() - inset - knob - (mark.x + inset)) * fraction;
                        push_shown(out, Draw::Circle { rect: RectEpx { x, y: mark.y + inset, w: knob, h: knob }, color: white, border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
                    }
                }
                text_rect = text_rect.inset(EdgesEpx { left: mw + own(MARK_TEXT_GAP), ..EdgesEpx::ZERO });
                halign_default = TextAlign::Start;
            }
            if let Some(Value::VText { text, key }) = res.prop_as_written(page, id, PropKey::Text) {
                push_shown(out, Draw::Text {
                    rect: text_rect,
                    text,
                    key,
                    font_size: res.text_size(page, id),
                    color: text_color(),
                    halign: text_align(page, res, id, PropKey::TextHalign, halign_default),
                    valign: text_align(page, res, id, PropKey::TextValign, TextAlign::Center),
                    wrap: res.bool(page, id, PropKey::Wrap).unwrap_or(false),
                    font: res.font(page, id).unwrap_or(NO_STR),
                    clip: ClipText::NoClip,
                });
            }
        }
        // Over the page, so it has a plate and an edge of its own.
        Kind::Menu => {
            let plate: Color_Straight_Srgb_4xU8_RGBA = tinted(page, res, id, PropKey::Background, opacity).unwrap_or(mul_alpha(MENU_BACKGROUND, opacity));
            let has_edge: bool = res.prop(page, id, PropKey::BorderThickness).is_some();
            let edge_color: Color_Straight_Srgb_4xU8_RGBA = tinted(page, res, id, PropKey::BorderColor, opacity).unwrap_or(mul_alpha(MENU_EDGE, opacity));
            plate_quad(out, rect, plate, if has_edge { border } else { own(Epx(1.0)) }, edge_color);
        }
        Kind::MenuItem => {
            if let Some(plate) = tinted(page, res, id, PropKey::Background, opacity) {
                plate_quad(out, rect, plate, border, border_color);
            } else if border > Epx(0.0) {
                plate_quad(out, rect, Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, border, border_color);
            }
            let has_mark: bool = crate::menu::has_mark(page, id);
            if has_mark && state & SELECTED != 0 {
                push_shown(out, row_mark(text_rect, own(ROW_MARK_EPX), own(ROW_MARK_LINE), text_color()));
            }
            let words_rect: RectEpx = text_rect.inset(EdgesEpx { left: if has_mark { own(ROW_MARK_EPX + MARK_TEXT_GAP) } else { Epx::ZERO }, ..EdgesEpx::ZERO });
            let mut words = |text: StrId, key: KeyId, halign: TextAlign, color: Color_Straight_Srgb_4xU8_RGBA| {
                push_shown(out, Draw::Text {
                    rect: words_rect,
                    text,
                    key,
                    font_size: res.text_size(page, id),
                    color,
                    halign,
                    valign: TextAlign::Center,
                    wrap: false,
                    font: res.font(page, id).unwrap_or(NO_STR),
                    clip: ClipText::NoClip,
                });
            };
            if let Some(Value::VText { text, key }) = res.prop_as_written(page, id, PropKey::Text) {
                words(text, key, TextAlign::Start, text_color());
            }
            if let Some(keys) = crate::menu::keys_text(page, res, id) {
                words(keys, NO_KEY, TextAlign::End, mul_alpha(text_color(), MENU_KEYS_OPACITY));
            }
        }
        Kind::Rectangle => {
            // A Rectangle with no color is white (Godot's ColorRect default;
            // the swatch squares in new_painting rely on it). A Circle with
            // none draws nothing (gogo_circle.gd).
            let c = tinted(page, res, id, PropKey::Color, opacity).unwrap_or(mul_alpha(DEFAULT_TEXT_COLOR, opacity));
            plate_quad(out, rect, c, border, border_color);
        }
        // Lit by the `when`s the build gives it (`splitter_whens`).
        // A line, one thickness in pixels wherever it sits.
        Kind::Divider => {
            let line = tinted(page, res, id, PropKey::Color, opacity).unwrap_or(mul_alpha(DIVIDER_LINE, opacity));
            push_shown(out, Draw::Line { rect, color: line, side: crate::divider::line_side(page, res, id) });
        }
        // A line, one thickness in pixels wherever the bar is dragged to.
        Kind::Splitter => {
            let line = tinted(page, res, id, PropKey::Color, opacity).unwrap_or(mul_alpha(SPLITTER_LINE, opacity));
            let side: Side = if crate::splitter::is_sideways(page, res, id) { Side::Left } else { Side::Top };
            push_shown(out, Draw::Line { rect, color: line, side });
        }
        Kind::Circle => {
            let c = tinted(page, res, id, PropKey::Color, opacity).unwrap_or(Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT);
            // A Circle in a non-square box is a CENTERED DISC — bounding
            // square min(width, height), centered both axes (shipped
            // semantics, gogo_circle.gd `_draw`). Needed because the
            // renderer paints a Circle as a max-rounded rect over its
            // whole quad — handed the full rect it would paint a pill.
            let d = rect.w.min(rect.h);
            let disc = RectEpx { x: rect.x + (rect.w - d) / 2.0, y: rect.y + (rect.h - d) / 2.0, w: d, h: d };
            if !dash.is_empty() && border > Epx(0.0) {
                // A dashed ring: the disc's fill with no ring, then the
                // dashes as arcs (a circle's stroke is antialiased anyway —
                // D257 is about straight dashes feathering into their gaps).
                push_shown(out, Draw::Circle { rect: disc, color: c, border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
                dashed_arcs(out, disc, border_color, 0.0, 360.0, border, &dash);
            } else {
                push_shown(out, Draw::Circle { rect: disc, color: c, border, border_color });
            }
        }
        Kind::Arc => {
            let c = tinted(page, res, id, PropKey::Color, opacity).unwrap_or(Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT);
            let from = res.num(page, id, PropKey::From).unwrap_or(0.0);
            let sweep = res.num(page, id, PropKey::Sweep).unwrap_or(360.0);
            let thickness: Epx = res.length(page, id, PropKey::Thickness).unwrap_or(own(Epx(1.0)));
            let arc_dash: Vec<f32> = res.prop(page, id, PropKey::Dash).map(|v| page.list(v).iter().filter_map(|x| if let Value::VNum(n) = x { Some(*n) } else { None }).collect()).unwrap_or_default();
            if arc_dash.is_empty() {
                push_shown(out, Draw::Arc { rect, color: c, from, sweep, thickness, dash: SOLID });
            } else {
                dashed_arcs(out, rect, c, from, sweep, thickness, &arc_dash);
            }
        }
        Kind::Gradient => {
            let stops = res.prop(page, id, PropKey::Stops).map(|v| page.list(v).to_vec()).unwrap_or_default();
            let kind: GradientKind = GradientKind::read(res, page, id, PropKey::GradientFill).unwrap_or(GradientKind::Linear);
            let repeat: Option<GradientRepeat> = GradientRepeat::read(res, page, id, PropKey::GradientRepeat);
            let mirror = repeat == Some(GradientRepeat::Mirror);
            // `repeat=repeat|mirror` with a `from=`/`to=` span: the span
            // is one PERIOD and the ramp tiles across the box.
            let tiles = matches!(repeat, Some(GradientRepeat::Mirror | GradientRepeat::Repeat));
            // No `angle=`: left → right (Godot's fill_from (0,0) → fill_to
            // (1,0)), which is 90 on the compass.
            let mut angle = res.num(page, id, PropKey::Angle).unwrap_or(90.0);
            // `from=`/`to=` place the ramp inside the box (0..1 points).
            // For a LINEAR fill both fold exactly into the angle (the
            // from→to direction) and a band remap along the crossing;
            // for radial/conic the compile accepts them but the renderer
            // still centers — a recorded render follow-up (GP40).
            let point = |key: PropKey| match res.prop(page, id, key) {
                Some(Value::VPair(x, y)) => Some((x, y)),
                _ => None,
            };
            let span = match (point(PropKey::From), point(PropKey::To)) {
                (Some(f), Some(t)) if kind == GradientKind::Linear && (f != t) => {
                    // A direction and its projections: plain numbers,
                    // in epx, from here to the stops' fractions.
                    let (rect_w, rect_h): (f32, f32) = (rect.w.0, rect.h.0);
                    let d = ((t.0 - f.0) * rect_w, (t.1 - f.1) * rect_h);
                    let len = (d.0 * d.0 + d.1 * d.1).sqrt();
                    let dn = (d.0 / len, d.1 / len);
                    angle = dn.0.atan2(-dn.1).to_degrees();
                    let dot = |x: f32, y: f32| x * dn.0 + y * dn.1;
                    let projs = [dot(0.0, 0.0), dot(rect_w, 0.0), dot(0.0, rect_h), dot(rect_w, rect_h)];
                    let lo = projs.iter().cloned().fold(f32::INFINITY, f32::min);
                    let hi = projs.iter().cloned().fold(f32::NEG_INFINITY, f32::max);
                    let norm = |p: (f32, f32)| (dot(p.0 * rect_w, p.1 * rect_h) - lo) / (hi - lo).max(1e-6);
                    Some((norm(f), norm(t)))
                }
                _ => None,
            };
            // (color, position): `@pos` as written, else spread evenly —
            // the compiler holds `@` to all-or-none (G2005), so a list is
            // wholly pinned or wholly even, never a mix.
            let mut colored: Vec<(Color_Straight_Srgb_4xU8_RGBA, Option<f32>)> = stops.iter().filter_map(|v| res.stop(page, *v)).map(|(color, pos)| (mul_alpha(color, opacity), pos)).collect();
            let n = colored.len();
            for (i, (_, pos)) in colored.iter_mut().enumerate() {
                if pos.is_none() {
                    *pos = Some(if n <= 1 { 0.0 } else { i as f32 / (n - 1) as f32 });
                }
            }
            // The declared stops stay LIVE as numbered properties (GP40
            // step 4): a `when`/code write of `stop_<n>_color`/`_offset`
            // re-colors or moves that ONE stop (1-based, declaration
            // order). A driven offset clamps to stay non-decreasing —
            // the declared `@` order stays law (G2005); a mid-motion
            // write clamps instead of erroring.
            let mut live_off = false;
            for (i, s) in colored.iter_mut().enumerate() {
                if let Some(Value::VColor(c)) = res.prop(page, id, PropKey::StopColor(i as u8 + 1)) {
                    s.0 = mul_alpha(c, opacity);
                }
                if let Some(Value::VNum(p)) = res.prop(page, id, PropKey::StopOffset(i as u8 + 1)) {
                    s.1 = Some(p.clamp(0.0, 1.0));
                    live_off = true;
                }
            }
            if live_off {
                let mut last = 0.0;
                for s in colored.iter_mut() {
                    if let Some(p) = s.1 {
                        let c = p.max(last);
                        s.1 = Some(c);
                        last = c;
                    }
                }
            }
            // With `repeat=mirror` the ramp runs 0..0.5 and mirrors back
            // (unpinned stops spread over the half); the fold and its
            // mirror are emitted as two band runs.
            if mirror {
                for (i, (_, pos)) in colored.iter_mut().enumerate() {
                    *pos = Some(pos.unwrap_or(if n <= 1 { 0.0 } else { i as f32 / (n - 1) as f32 * 0.5 }).min(0.5));
                }
            }
            let period: (f32, f32) = match span {
                Some((a, b)) if tiles && kind == GradientKind::Linear && b > a => (a, b - a),
                _ => (0.0, 0.0),
            };
            let remap = |t: f32| match span {
                Some(_) if period.1 > 0.0 => t, // period-local: the renderer tiles it
                Some((a, b)) => (a + t * (b - a)).clamp(0.0, 1.0),
                None => t,
            };
            let at = |i: usize| remap(colored[i].1.unwrap_or(0.0).clamp(0.0, 1.0));
            // ONE entry, then its stops (D21). The renderer holds the edge
            // colors past the first and last stop by itself; a lone stop
            // becomes the same color at both ends so there is a pair.
            if n > 0 {
                let head: usize = out.len();
                out.push(Draw::Gradient { rect, kind, angle, corner, period, stops: 0 });
                if n == 1 {
                    out.push(Draw::GradientStop { pos: 0.0, color: colored[0].0 });
                    out.push(Draw::GradientStop { pos: 1.0, color: colored[0].0 });
                } else {
                    for (i, stop) in colored[..n].iter().enumerate() {
                        out.push(Draw::GradientStop { pos: at(i), color: stop.0 });
                    }
                    if mirror {
                        // The fold's mirror: the same stops back from 1.
                        for i in (0..n).rev() {
                            out.push(Draw::GradientStop { pos: 1.0 - at(i), color: colored[i].0 });
                        }
                    }
                }
                let count: u32 = (out.len() - head - 1) as u32;
                if let Draw::Gradient { stops, .. } = &mut out[head] {
                    *stops = count;
                }
            }
        }
        // The mark alone: the commands code wrote stay with the page
        // (`Draw::Surface`). A Surface of no area shows nothing.
        Kind::Surface if res.ident(page, id, PropKey::Draw) == Some("commands") => {
            if rect.w > Epx(0.0) && rect.h > Epx(0.0) && opacity > 0.0 {
                out.push(Draw::Surface { rect, surface: id, alpha: opacity });
            }
        }
        // The mark alone: the program's own GPU calls run at this place
        // when the frame is drawn (`Draw::GpuSurface`).
        Kind::Surface if res.ident(page, id, PropKey::Draw) == Some("gpu") => {
            if rect.w > Epx(0.0) && rect.h > Epx(0.0) && opacity > 0.0 {
                out.push(Draw::GpuSurface { rect, surface: id, alpha: opacity, brightness: 1.0 });
            }
        }
        // A `draw=picture` Surface shows the picture code handed it
        // (`Runtime::set_picture`) as an Image shows its file.
        Kind::Image | Kind::Surface => {
            let src: ImageKey = match res.prop_as_written(page, id, PropKey::Source) {
                Some(Value::VImage(key)) => key,
                _ => NO_IMAGE,
            };
            if src != NO_IMAGE {
                let tint = tinted(page, res, id, PropKey::Color, opacity).unwrap_or(mul_alpha(Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 255]), opacity));
                let fit: Fit = Fit::read(res, page, id, PropKey::Fit).unwrap_or(Fit::Contain);
                let sampling: Sampling = Sampling::read(res, page, id, PropKey::Sampling).unwrap_or(Sampling::Smooth);
                match page.atlas_slice(src) {
                    // An atlas slice: its picture through windows (a
                    // slice is already a part of its picture, so the
                    // node's own `window=` does not apply).
                    Some(slice) => push_slice(out, rect, slice, tint, fit, sampling),
                    None => {
                        let window: Option<[f32; 4]> = res.window(page, id);
                        let look = PictureLook {
                            current_color: res.color(page, id, PropKey::Color).map(|c| Color_Straight_Srgb_4xU8_RGBA([c.0[0], c.0[1], c.0[2], 255])),
                            time: res.prop_as_written(page, id, PropKey::PictureTime).and_then(|v| v.as_num()).map(Seconds),
                        };
                        let image = Draw::Image { rect, image: src, tint, fit, window, sampling };
                        if !image.draws_nothing() {
                            res.for_each_part_word(page, id, |lane, value| out.push(Draw::PicturePart { lane, value }));
                        }
                        if look != PictureLook::AT_REST && !image.draws_nothing() {
                            out.push(Draw::PictureLook { look });
                        }
                        push_shown(out, image);
                    }
                }
            }
        }
        Kind::Label => {
            // `text=` read once: a plain text and a rich one are one
            // word's two values.
            let shown: Option<Value> = res.prop_as_written(page, id, PropKey::Text);
            // A cut text ends where its padding starts, not at the box's
            // edge: a long one would fill the room its file asked for. Its
            // sides alone: a letter may hang over the line's top and bottom.
            let is_cut_at_padding: bool = clip_text != ClipText::NoClip && text_rect.w < rect.w;
            if is_cut_at_padding {
                out.push(Draw::ClipPush(RectEpx { x: text_rect.x, w: text_rect.w, ..rect }));
            }
            if let Some(Value::VText { text, key }) = shown {
                if is_stretched {
                    let flip = match TextFlip::read(res, page, id, PropKey::TextFlip) {
                        Some(TextFlip::Horizontal) => (true, false),
                        Some(TextFlip::Vertical) => (false, true),
                        Some(TextFlip::Both) => (true, true),
                        Some(TextFlip::NoFlip) | None => (false, false),
                    };
                    push_shown(out, Draw::TextStretch { rect: text_rect, text, key, color: text_color(), font: res.font(page, id).unwrap_or(NO_STR), flip });
                } else {
                    // Before the text, and only with a text that is
                    // drawn: a renderer reads it from there.
                    if let Some(letter_spacing) = res.letter_spacing(page, id).filter(|_| text_color().0[3] != 0) {
                        out.push(Draw::TextLook { letter_spacing });
                    }
                    push_shown(out, Draw::Text {
                        rect: text_rect,
                        text,
                        key,
                        font_size: res.text_size(page, id),
                        color: text_color(),
                        halign: text_align(page, res, id, PropKey::TextHalign, TextAlign::Start),
                        valign: text_align(page, res, id, PropKey::TextValign, TextAlign::Start),
                        wrap: res.bool(page, id, PropKey::Wrap).unwrap_or(false),
                        font: res.font(page, id).unwrap_or(NO_STR),
                        clip: clip_text,
                    });
                }
            }
            // A rich text is drawn as one whatever `text_fit=` says: a
            // stretched label shows one glyph, and a rich text has formats
            // for more than one.
            if let Some(Value::VRich(rich)) = shown {
                push_shown(out, Draw::RichText {
                    rect: text_rect,
                    rich,
                    font_size: res.text_size(page, id),
                    scale: res.zoom_of(id),
                    color: text_color(),
                    halign: text_align(page, res, id, PropKey::TextHalign, TextAlign::Start),
                    valign: text_align(page, res, id, PropKey::TextValign, TextAlign::Start),
                    wrap: res.bool(page, id, PropKey::Wrap).unwrap_or(false),
                    font: res.font(page, id).unwrap_or(NO_STR),
                });
            }
            push_link_ring(res, id, rect, text_color, out);
            if is_cut_at_padding {
                out.push(Draw::ClipPop);
            }
        }
        // The blocks of its text in view, as its lay-out listed them
        // (`Runtime::lay_out_documents`), at the offset that lay-out
        // settled on.
        Kind::Document => {
            if let Some(view) = page.documents.iter().find(|view| view.node == id) {
                let origin: PointEpx = rect.origin() + view.text_place();
                let color: Color_Straight_Srgb_4xU8_RGBA = text_color();
                let selection: Color_Straight_Srgb_4xU8_RGBA = selection_color(page, res, id, color, opacity);
                // `highlight_color=`; unwritten, the selection's at half its
                // strength: a place both selected and highlighted stands out.
                let mut half: Color_Straight_Srgb_4xU8_RGBA = selection;
                half.0[3] /= 2;
                let highlight: Color_Straight_Srgb_4xU8_RGBA = tinted(page, res, id, PropKey::HighlightColor, opacity).unwrap_or(half);
                let caret_line: Option<Color_Straight_Srgb_4xU8_RGBA> = tinted(page, res, id, PropKey::CaretLineColor, opacity).filter(|_| res.bool(page, id, PropKey::Editable).unwrap_or(false));
                let look: crate::document::DocumentLook = crate::document::DocumentLook { font_size: res.text_size(page, id), zoom: res.zoom_of(id), font: res.font(page, id).unwrap_or(NO_STR), color, opacity, selection, highlight, caret_line, inside: RectEpx { x: rect.x + border, y: rect.y + border, w: (rect.w - border * 2.0).max(Epx::ZERO), h: (rect.h - border * 2.0).max(Epx::ZERO) } };
                crate::document::push_draws(view, origin, &look, out);
                push_link_ring(res, id, rect, text_color, out);
            }
        }
        Kind::Slider => {
            // Track + thumb from `value`/`min`/`max` (the drag is not wired yet).
            let min = res.num(page, id, PropKey::Min).unwrap_or(0.0);
            let max = res.num(page, id, PropKey::Max).unwrap_or(100.0);
            let value = res.slider_value(page, id);
            let t = if max > min { ((value - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
            let thick: Epx = own(SLIDER_TRACK_EPX);
            let track = RectEpx { x: rect.x, y: rect.y + (rect.h - thick) / 2.0, w: rect.w, h: thick };
            let track_color = tinted(page, res, id, PropKey::Background, opacity).unwrap_or(mul_alpha(SLIDER_TRACK, opacity));
            let fill = tinted(page, res, id, PropKey::Color, opacity).unwrap_or(mul_alpha(SLIDER_FILL, opacity));
            // `slot.track.corner_radius=` (a for= style) lands on the
            // node's corner word; unset keeps the stadium end.
            let track_corner = if corner > Epx(0.0) { corner } else { thick / 2.0 };
            push_shown(out, Draw::Quad { rect: track, color: track_color, corner: track_corner, border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
            push_shown(out, Draw::Quad { rect: RectEpx { x: track.x, y: track.y, w: track.w * t, h: track.h }, color: fill, corner: track_corner, border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
            let knob: Epx = own(SLIDER_KNOB_EPX);
            push_shown(out, Draw::Circle { rect: RectEpx { x: rect.x + (rect.w - knob) * t, y: rect.y + (rect.h - knob) / 2.0, w: knob, h: knob }, color: mul_alpha(DEFAULT_TEXT_COLOR, opacity), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
        }
        // Many lines: where its letters are was read by the last lay-out
        // (`crate::field`).
        Kind::Input if crate::field::is_multiline(page, res, id) => {
            plate_quad(out, rect, input_plate(page, res, id, opacity), border, border_color);
            if let Some(view) = crate::field::view_of(page, id) {
                crate::field::push_draws(page, res, view, rect, text_color(), selection_color(page, res, id, text_color(), opacity), out);
            }
        }
        Kind::Input => {
            plate_quad(out, rect, input_plate(page, res, id, opacity), border, border_color);
            let words_rect: RectEpx = text_rect.inset(EdgesEpx { left: own(crate::field::FIELD_SIDE), right: own(crate::field::FIELD_SIDE), ..EdgesEpx::ZERO });
            // The selection highlight, under the glyphs.
            if let Some((sn, lo, hi)) = res.selection && sn == id {
                let (stext, skey) = match res.prop_as_written(page, id, PropKey::Text) {
                    Some(Value::VText { text, key }) => (text, key),
                    _ => (NO_STR, NO_KEY),
                };
                let sel_color = selection_color(page, res, id, text_color(), opacity);
                out.push(Draw::Selection { rect: words_rect, text: stext, key: skey, font_size: res.text_size(page, id), font: res.font(page, id).unwrap_or(NO_STR), lo, hi, is_line: false, color: sel_color });
                // Touch-born selections get drag circles, in the
                // highlight's color made opaque (a faint wash works
                // under glyphs, not as a grabbable dot).
                if res.sel_handles {
                    let mut hc = sel_color;
                    hc.0[3] = 0xFF;
                    out.push(Draw::SelHandles { rect: words_rect, text: stext, key: skey, font_size: res.text_size(page, id), font: res.font(page, id).unwrap_or(NO_STR), lo, hi, color: hc });
                }
            }
            let mut field_is_empty = true;
            if let Some(Value::VText { text, key }) = res.prop_as_written(page, id, PropKey::Text) {
                field_is_empty = page.str(text).is_empty() && key == NO_KEY;
                push_shown(out, Draw::Text { rect: words_rect, text, key, font_size: res.text_size(page, id), color: text_color(), halign: TextAlign::Start, valign: TextAlign::Center, wrap: false, font: res.font(page, id).unwrap_or(NO_STR), clip: ClipText::NoClip });
            }
            // `placeholder_text=` shows while the field is empty, at half
            // the ink's alpha (Godot's LineEdit look; GPAR112).
            if field_is_empty && let Some(Value::VText { text, key }) = res.prop_as_written(page, id, PropKey::PlaceholderText) {
                let mut dim = text_color();
                dim.0[3] = (dim.0[3] as f32 * 0.5) as u8;
                push_shown(out, Draw::Text { rect: words_rect, text, key, font_size: res.text_size(page, id), color: dim, halign: TextAlign::Start, valign: TextAlign::Center, wrap: false, font: res.font(page, id).unwrap_or(NO_STR), clip: ClipText::NoClip });
            }
            // The caret, focused fields only (GPAR112); an empty field
            // carries the interned empty string (id 0).
            if let Some((cn, index)) = res.caret && cn == id {
                let (ctext, ckey) = match res.prop_as_written(page, id, PropKey::Text) {
                    Some(Value::VText { text, key }) => (text, key),
                    _ => (NO_STR, NO_KEY),
                };
                if let Some((_, lo, hi)) = res.composed.filter(|(field, _, _)| *field == id) {
                    out.push(Draw::Selection { rect: words_rect, text: ctext, key: ckey, font_size: res.text_size(page, id), font: res.font(page, id).unwrap_or(NO_STR), lo, hi, is_line: true, color: text_color() });
                }
                out.push(Draw::Caret { rect: words_rect, text: ctext, key: ckey, font_size: res.text_size(page, id), font: res.font(page, id).unwrap_or(NO_STR), index, color: text_color() });
            }
        }
        _ => {}
    }
    // What the open Menu is about has a line around it, where the file says
    // no look of its own for it (`when menu_opened`).
    if state & MENU_OPENED != 0 && node.kind != Kind::Document && !page.whens[node.whens.0 as usize..(node.whens.0 + node.whens.1) as usize].iter().any(|when| when.state == State::MenuOpened) {
        let accent: Color_Straight_Srgb_4xU8_RGBA = match page.kind_default(Kind::Menu, PropKey::Color, NO_STR).map(|accent| crate::runtime::deref(page, res.variant, accent)) {
            Some(Value::VColor(accent)) => accent,
            _ => page.default_accent().unwrap_or(DEFAULT_TEXT_COLOR),
        };
        plate_quad(out, rect, Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, own(Epx(1.0)), mul_alpha(accent, opacity));
    }

    // Children move with their parent: they inherit this walk's transform
    // with the node's translate and scale folded in (scale about the
    // `pivot=` point, default the center — the same fixed point `moved`
    // held for the node itself). Carried down the placed tree, never
    // stamped over an index range: a repeat's cloned rows sit past every
    // ancestor's range (todo-bugs.md B37).
    let child_xf: Xform = if motion.translate != PointEpx::ZERO || motion.scale != [1.0, 1.0] { xf.then_motion(base, &motion, pivot) } else { xf };
    // A run under a darkened box is made again each frame: the copy of
    // last frame's run is dark already, and would be darkened twice.
    let child_xf: Xform = if brightness < 1.0 { Xform { is_under_brightness: true, ..child_xf } } else { child_xf };
    for c in res.paint_children(page, id) {
        walk(page, res, rects, c, opacity, skip, out, patch.as_deref_mut(), child_xf);
    }
    if node.kind.is_scroller() && rect.w > Epx::ZERO && rect.h > Epx::ZERO {
        // Over the content, in the box's clip.
        let mode: Option<Bars> = Bars::read(res, page, id, PropKey::Bars);
        let look: Option<BarLook> = match mode {
            Some(Bars::Never) => None,
            Some(Bars::Always) => Some(BarLook { opacity: 1.0, ..res.bar_look(id).unwrap_or(BarLook::STILL) }),
            _ => res.bar_look(id).filter(|look| look.opacity > 0.0),
        };
        if let Some(look) = look {
            for bar in bars_of(page, res, rects, id, look.is_thin, mode == Some(Bars::Always)).iter().flatten() {
                push_shown(out, Draw::Quad { rect: child_xf.apply(bar.grabber), color: mul_alpha(SCROLL_GRABBER, opacity * look.alpha_of(bar)), corner: Epx(0.0), border: Epx(0.0), border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
            }
        }
    }
    // `outline_thickness=` with `outline_color=`: a line just inside the
    // box's edge, in the plate's corners, over all that is in the box.
    // Needed because a border takes room, so a ring that shows only
    // under the mouse would move what is in the box each time. Never
    // dashed: `border_dash=` is the border's.
    let outline: Epx = res.outline_thickness(page, id);
    if outline > Epx::ZERO && let Some(outline_color) = tinted(page, res, id, PropKey::OutlineColor, opacity) {
        if uniform {
            push_shown(out, Draw::Quad { rect, color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, corner: corners[0], border: outline, border_color: outline_color });
        } else {
            push_shown(out, Draw::QuadCorners { rect, color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, corners, border: outline, border_color: outline_color });
        }
    }
    if swung {
        out.push(Draw::TurnPop);
    }
    if clip {
        out.push(Draw::ClipPop);
    }
    if rotated {
        out.push(Draw::RotatePop);
    }
    if wedge {
        out.push(Draw::WedgePop);
    }
    if let Some(from) = scaled_from {
        // One factor for the scalar sizes because under a one-axis
        // `scale.x` a glyph or stroke has no single size matching both
        // axes: the axis average keeps strokes uniform while the box
        // distorts (Godot's transform would distort them too; no page
        // scales one axis). A scaled ancestor multiplies this range
        // again on its own way out, so nested scales compose.
        let k = (motion.scale[0] + motion.scale[1]) / 2.0;
        for d in &mut out[from..] {
            match d {
                Draw::Quad { corner, border, .. } => {
                    *corner *= k;
                    *border *= k;
                }
                Draw::Circle { border, .. } => *border *= k,
                Draw::Text { font_size, .. } => *font_size *= k,
                Draw::TextLook { letter_spacing } => *letter_spacing *= k,
                Draw::RichText { font_size, scale, .. } => {
                    *font_size *= k;
                    *scale *= k;
                }
                Draw::Caret { font_size, .. } => *font_size *= k,
                Draw::Selection { font_size, .. } => *font_size *= k,
                Draw::SelHandles { font_size, .. } => *font_size *= k,
                _ => {}
            }
        }
    }
    if brightness < 1.0 {
        // A darkened box in this one was darkened on its own way out,
        // so the two multiply.
        for d in &mut out[start..] {
            d.darken(brightness);
        }
    }
    if let Some(p) = patch {
        p.span[id.index()].1 = out.len() as u32;
    }
}

/// The axis-aligned transform a walk carries down from every moving
/// ancestor: what their `translate` and `scale` (about a pivot) did to
/// the rects under them, folded into one scale-then-translate, so a
/// descendant's rest rect maps to its drawn rect in one step. Needed
/// because the rows a repeat clones after the build live past every
/// ancestor's index range: shifting `id+1..subtree_end` left the font
/// strip's names standing while the settings sheet slid under them
/// (todo-bugs.md B37). The transform rides the placed tree instead, so
/// whatever the walk reaches under a mover moves with it — and no rect
/// array is copied per moving node.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Xform {
    scale: [f32; 2],
    translate: PointEpx,
    /// A box above has `brightness=` under 1: it darkens the commands
    /// under it after they are made.
    is_under_brightness: bool,
}

impl Xform {
    const IDENTITY: Xform = Xform { scale: [1.0, 1.0], translate: PointEpx::ZERO, is_under_brightness: false };

    fn is_identity(self) -> bool {
        self == Xform::IDENTITY
    }

    /// `r` as the ancestors' motion shows it.
    fn apply(self, r: RectEpx) -> RectEpx {
        RectEpx { x: r.x * self.scale[0] + self.translate.x, y: r.y * self.scale[1] + self.translate.y, w: r.w * self.scale[0], h: r.h * self.scale[1] }
    }

    /// This transform followed by `m`'s translate and scale about the
    /// pivot point of `base` (the node's rect as this transform shows
    /// it) — what the node's children inherit. Scale about a point c:
    /// x' = c + (x - c) * s + t = x * s + (c * (1 - s) + t), so the fold
    /// stays one scale and one translate per axis.
    fn then_motion(self, base: RectEpx, m: &crate::anim::Motion, pivot: (f32, f32)) -> Xform {
        let (cx, cy): (Epx, Epx) = (base.x + base.w * pivot.0, base.y + base.h * pivot.1);
        Xform {
            scale: [self.scale[0] * m.scale[0], self.scale[1] * m.scale[1]],
            translate: PointEpx { x: self.translate.x * m.scale[0] + cx * (1.0 - m.scale[0]) + m.translate.x, y: self.translate.y * m.scale[1] + cy * (1.0 - m.scale[1]) + m.translate.y },
            is_under_brightness: self.is_under_brightness,
        }
    }
}

/// The node's own rect under its motion channels — scale holds the
/// `pivot=` point still (default the center).
pub(crate) fn moved(r: RectEpx, m: &crate::anim::Motion, pivot: (f32, f32)) -> RectEpx {
    let w: Epx = r.w * m.scale[0];
    let h: Epx = r.h * m.scale[1];
    RectEpx { x: r.x + (r.w - w) * pivot.0 + m.translate.x, y: r.y + (r.h - h) * pivot.1 + m.translate.y, w, h }
}

/// The 0..1 `pivot=` fraction — where the fixed point of `scale` and
/// `rotate` sits in the node's box. Unset = the center. The compiler
/// fenced the value to a full 0..1 pair (G2005), so anything else here
/// is simply "unset".
pub(crate) fn pivot_frac(page: &Page, res: &Resolved, id: NodeId) -> (f32, f32) {
    match res.prop(page, id, PropKey::Pivot) {
        Some(Value::VPair(x, y)) => (x, y),
        _ => (0.5, 0.5),
    }
}

/// The animation box of node `id`, whose own box is `rect`: the box of
/// what the node draws. For a Label the lines of its text, for an
/// Image its picture, for a Button with `text=` and no body of its own
/// that text (its plate goes along). `rect` for a node of any other
/// kind, and for a text or picture that fills its box
/// (`text_fit=stretch`, `fit=cover`, `fit=distort`, a picture whose size
/// `text` does not know, an atlas slice with edges that stretch).
///
/// Needed for a shared item that flies from one page to the next
/// (`page_shared_as=`): matched by the node's box, a title that fills
/// its row would start with its letters far beside the name it flies
/// from, though the two texts are one. A Button counts by its text for
/// the same reason: a row of a list is often a Button as wide as the
/// page, and the page it opens has its words as a title.
pub(crate) fn animation_box(page: &Page, res: &Resolved, id: NodeId, rect: RectEpx, text: &dyn crate::layout::TextMeasure) -> RectEpx {
    // Where the walk draws a text: inside padding and border, lined up
    // as the node says, else as its kind does (`across`, `down`).
    let text_box = |across: TextAlign, down: TextAlign| -> RectEpx {
        let border: Epx = res.length(page, id, PropKey::BorderThickness).unwrap_or(Epx::ZERO);
        let text_rect: RectEpx = rect.inset(EdgesEpx::from_array(res.placement_of(id).padding.map(|side| side + border)));
        let font_size: Epx = res.text_size(page, id);
        let font: Option<&str> = res.font(page, id).map(|font| page.str(font));
        let wrap_at: Option<Epx> = res.bool(page, id, PropKey::Wrap).unwrap_or(false).then_some(text_rect.w);
        let size: SizeEpx = match res.prop_as_written(page, id, PropKey::Text) {
            Some(Value::VText { text: words, key }) => text.measure(crate::locale::display(page, res.locale.as_deref(), words, key), font_size, wrap_at, font),
            Some(Value::VRich(rich)) => text.measure_rich(page.rich(rich).zoomed(res.zoom_of(id)), font_size, wrap_at, font),
            _ => return rect,
        };
        // A text longer than its box is cut there, or runs over it:
        // the box stands in for what shows of it.
        let (w, h): (Epx, Epx) = (size.w.min(text_rect.w), size.h.min(text_rect.h));
        if w <= Epx::ZERO || h <= Epx::ZERO {
            return rect;
        }
        let (halign, valign): (TextAlign, TextAlign) = (text_align(page, res, id, PropKey::TextHalign, across), text_align(page, res, id, PropKey::TextValign, down));
        let along = |align: TextAlign, room: Epx| -> Epx {
            match align {
                TextAlign::Start => Epx::ZERO,
                TextAlign::Center => room / 2.0,
                TextAlign::End => room,
            }
        };
        RectEpx { x: text_rect.x + along(halign, text_rect.w - w), y: text_rect.y + along(valign, text_rect.h - h), w, h }
    };
    match page.nodes[id].kind {
        Kind::Label if is_stretched_label(page, res, id) => rect,
        Kind::Label => text_box(TextAlign::Start, TextAlign::Start),
        // A Button with a body draws that body, not a text.
        Kind::Button | Kind::WindowButton if !page.has_body(id) => text_box(TextAlign::Center, TextAlign::Center),
        Kind::Image | Kind::Surface => {
            let Some(Value::VImage(source)) = res.prop_as_written(page, id, PropKey::Source) else { return rect };
            if source == NO_IMAGE || Fit::read(res, page, id, PropKey::Fit).unwrap_or(Fit::Contain) != Fit::Contain {
                return rect;
            }
            let size: Option<SizePx> = match page.atlas_slice(source) {
                Some(slice) if slice.has_edge() => None,
                Some(slice) => Some(slice.natural_size()),
                None => match res.window(page, id) {
                    Some([_, _, w, h]) => Some(SizePx::new(w, h)),
                    None => text.image_size(source),
                },
            };
            let Some(size) = size.filter(|size| size.w.0 > 0.0 && size.h.0 > 0.0) else { return rect };
            let ([x, y, w, h], _) = Fit::Contain.place([rect.x.0, rect.y.0, rect.w.0, rect.h.0], [size.w.0, size.h.0]);
            RectEpx::new(x, y, w, h)
        }
        _ => rect,
    }
}

/// Node's own opacity, 0 to 1: what the draw walk multiplies down the
/// tree. One rule for the walk and for `drawn_shift`.
fn own_opacity(page: &Page, res: &Resolved, id: NodeId) -> f32 {
    let state: u16 = res.states.get(id.index()).copied().unwrap_or(0);
    let own: f32 = if res.anim_owns(id, crate::anim::Channel::Opacity) {
        res.num(page, id, PropKey::Opacity).unwrap_or(1.0)
    } else if state & DISABLED != 0 && !authored_disabled_opacity(page, id) {
        page.disabled_opacity()
    } else {
        res.num(page, id, PropKey::Opacity).unwrap_or(1.0)
    };
    own.clamp(0.0, 1.0)
}

/// Where a node draws against its laid-out rectangle, and how solid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnShift {
    /// Epx to the right of the laid-out rectangle.
    pub offset_x: Epx,
    /// Epx below the laid-out rectangle.
    pub offset_y: Epx,
    /// 0 clear, 1 solid.
    pub opacity: f32,
}

impl DrawnShift {
    /// Node draws in its laid-out rectangle, solid.
    pub const NONE: DrawnShift = DrawnShift { offset_x: Epx(0.0), offset_y: Epx(0.0), opacity: 1.0 };
}

/// Where `node` draws on frame `f` against its laid-out rectangle: its
/// own `translate` and that of every node it sits under, summed, and
/// their opacity multiplied.
///
/// Needed by host that draws something of its own in a node's
/// rectangle (a GPU picture, another page): that must move and fade
/// with the node while an anim plays on the node or above it.
///
/// `scale`, `rotate` and `swing` are not counted: what host draws
/// keeps its size and stays upright.
pub fn drawn_shift(page: &Page, f: Frame<'_>, node: NodeId) -> DrawnShift {
    let res: &Resolved = f.look();
    let mut shift: DrawnShift = DrawnShift::NONE;
    let mut at: NodeId = node;
    while at != NO_NODE && at.index() < page.nodes.len() {
        let motion: crate::anim::Motion = res.motion_of(at);
        shift.offset_x += motion.translate.x;
        shift.offset_y += motion.translate.y;
        shift.opacity *= own_opacity(page, res, at);
        at = res.placed_parent(page, at);
    }
    shift
}

/// The turn the box `node` is drawn under on frame `f`: the command the
/// draw walk writes for the nearest box that an anim turns, from `node`
/// up. A `Draw::TurnPush` for a turn in 3D (`rotate.x`, `rotate.y`, a
/// `page_transition`), a `Draw::RotatePush` for `rotate`. `None`: every
/// box from `node` up is upright.
///
/// Needed by a host that draws something of its own in a node's
/// rectangle (another page): it puts the command before its own and the
/// matching pop after them, and what it draws turns with the box.
///
/// Limits: one turn, the nearest, as the renderer keeps one. What a box
/// above the one that turns does to its size (`scale`, `translate.z`)
/// is not counted, as `drawn_shift` counts none of it.
pub fn drawn_turn(page: &Page, f: Frame<'_>, node: NodeId) -> Option<Draw> {
    let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
    let mut at: NodeId = node;
    while at != NO_NODE && at.index() < rects.len() {
        let motion: crate::anim::Motion = res.motion_of(at);
        if motion.rotate != 0.0 || motion.rotate_x != 0.0 || motion.rotate_y != 0.0 {
            // The box where the boxes above it have moved it.
            let above: DrawnShift = drawn_shift(page, f, res.placed_parent(page, at));
            let base: RectEpx = RectEpx { x: rects[at].x + above.offset_x, y: rects[at].y + above.offset_y, ..rects[at] };
            let pivot: (f32, f32) = pivot_frac(page, res, at);
            // A box seen from behind that hides its back side is not
            // drawn, and neither is what a host draws in it: the host
            // reads that from the box (`drawn_box`), not from here.
            let (motion, turn): (crate::anim::Motion, Option<Draw>) = seen_in_depth(res, rects, at, motion, base, pivot)?;
            if turn.is_some() {
                return turn;
            }
            if motion.rotate != 0.0 {
                let rect: RectEpx = moved(base, &motion, pivot);
                return Some(Draw::RotatePush { angle: motion.rotate, cx: rect.x + rect.w * pivot.0, cy: rect.y + rect.h * pivot.1 });
            }
        }
        at = res.placed_parent(page, at);
    }
    None
}

/// The top-most node under (x, y) that takes input — walking the paint
/// order backwards (last painted first), honoring `visibility` and Scroll
/// clips. The D103 input model: input-taking KINDS answer by default,
/// everything passive is transparent, always — `interactive=true` declares
/// a surface, `false` hides one, and a wired handler alone never claims
/// input (a full-screen Panel with just `on:show=` must not eat taps).
/// `any`: return the top-most visible node of any kind instead.
/// The rects as DRAWN: every node's motion (translate/scale/swing, the
/// same channels the draw walk applies) moved onto its own rect and its
/// subtree's. A swing lands as the door's projected span: each rect's
/// left and right edges through the WP7 camera (`SwingPush`), the height
/// kept — the near edge's, so a finger on the door's shrunken far end
/// still lands on it. `None` = nothing moves — the caller keeps the
/// borrowed slice and pays nothing.
pub(crate) fn moved_rects(page: &Page, res: &Resolved, rects: &[RectEpx]) -> Option<Vec<RectEpx>> {
    if res.motion.iter().all(|m| m.translate == PointEpx::ZERO && m.scale == [1.0, 1.0] && m.rotate_y == 0.0) {
        return None;
    }
    let n: usize = page.nodes.len().min(rects.len());
    let mut out = rects.to_vec();
    // Membership is by the PLACED tree (`Resolved::tree`): a later
    // sibling's subtree shares a mover's index range (Node::subtree_end),
    // a node seated under the mover sits outside the range altogether
    // (B25), and a repeat's cloned rows sit past it (B37). Each mover
    // visits its own subtree along the tables — no child lists built
    // per call, no "is j under i" per pair (the 140 ms frame after a
    // press on the effect page, B36 trace, S24).
    for at in 0..page.nodes.len() {
        let mover: NodeId = page.node_in_order(at);
        let i: usize = mover.index();
        if i >= n {
            continue;
        }
        let m: crate::anim::Motion = res.motion_of(mover);
        if let Some((angle, hinge, cx, focal)) = door_of(page, res, mover, &m, out[i]) {
            let (sin, cos) = angle.to_radians().sin_cos();
            let project = |x: Epx| -> Epx {
                let dx: Epx = x - hinge;
                let ratio: f32 = ((focal + dx * sin) / focal).max(0.05);
                cx + (hinge + dx * cos - cx) / ratio
            };
            for j in res.tree.paint_subtree(mover) {
                if j.index() >= n {
                    continue;
                }
                let r = out[j.index()];
                let (l, rr) = (project(r.x), project(r.right()));
                out[j.index()] = RectEpx { x: l.min(rr), y: r.y, w: (rr - l).abs(), h: r.h };
            }
        }
        if m.translate == PointEpx::ZERO && m.scale == [1.0, 1.0] {
            continue;
        }
        // A node comes after the ones it is written in (rows after their
        // repeat), so nested motions compose in walk order like the draw
        // pass.
        let p = pivot_frac(page, res, mover);
        let (cx, cy) = (out[i].x + out[i].w * p.0, out[i].y + out[i].h * p.1);
        for j in res.tree.paint_subtree(mover) {
            if j.index() >= n {
                continue;
            }
            let r = out[j.index()];
            out[j.index()] = RectEpx { x: cx + (r.x - cx) * m.scale[0] + m.translate.x, y: cy + (r.y - cy) * m.scale[1] + m.translate.y, w: r.w * m.scale[0], h: r.h * m.scale[1] };
        }
    }
    Some(out)
}

/// The shared wedge formula (drawing and hits agree by construction): is
/// the point's angle within [from_deg, from_deg + span_deg]? Degrees on
/// the compass (0 = up, clockwise positive): the dial an `Arc`'s `from=`
/// and a Gradient's `angle=` are read on, so a ring and the wedge that
/// reveals it take the same two numbers.
///
/// `from_center`: the point, measured from the wedge's center.
pub(crate) fn wedge_contains(from_center: PointEpx, from_deg: f32, span_deg: f32) -> bool {
    // An angle has no unit: plain numbers from here.
    let (dx, dy): (f32, f32) = (from_center.x.0, from_center.y.0);
    if span_deg <= 0.0 {
        return false;
    }
    if span_deg >= 360.0 || dx * dx + dy * dy < 1e-6 {
        return true;
    }
    (dx.atan2(-dy).to_degrees() - from_deg).rem_euclid(360.0) <= span_deg
}

/// How high a finger's place on a `Run` grows, centered on its line,
/// where no nearer `Run` is: the height a finger needs (the shipped 44
/// epx a Toggle keeps, `TOGGLE_TOUCH_EPX`).
pub const TAP_REACH_EPX: Epx = Epx(44.0);

/// The node under `at` on the DRAWN frame `f`; `any` = count the
/// boxes that take no input too, but for a gap and a `TitleBar`'s own box. A
/// `Run` counts where its letters are: a mouse's reach (`hit_reaching` with no
/// reach).
pub fn hit(page: &Page, f: Frame<'_>, at: PointEpx, any: bool) -> Option<NodeId> {
    hit_reaching(page, f, at, any, Epx::ZERO)
}

/// `hit`, a `Run`'s place grown toward `reach` high on its line: a
/// finger's (`TAP_REACH_EPX`).
pub fn hit_reaching(page: &Page, f: Frame<'_>, at: PointEpx, any: bool, reach: Epx) -> Option<NodeId> {
    let hit: Option<NodeId> = hit_under_splitters(page, f, at, any, reach);
    if any || !crate::splitter::has_bars(page, f.look()) {
        return hit;
    }
    // A Splitter is taken beside its line too, over the edges of its panes.
    let moved = moved_rects(page, f.look(), f.rects());
    crate::splitter::bar_under(page, f.look(), moved.as_deref().unwrap_or(f.rects()), at, hit, reach > Epx::ZERO).or(hit)
}

/// `hit_reaching` with no Splitter counted: the node beside its line or
/// under it.
///
/// Needed by the wheel: it turns the list the mouse is over, up to the
/// list's very edge, where a press takes the bar.
pub fn hit_under_splitters(page: &Page, f: Frame<'_>, at: PointEpx, any: bool, reach: Epx) -> Option<NodeId> {
    with_drawn_places(page, f, at, |res, rects, pts| hit_laid_at(page, res, rects, at, any, reach, pts))
}

/// Every box drawn at `at` on the drawn frame `f`, the one on top first,
/// written into `out` (cleared first): the boxes that take no input too,
/// and none that is hidden or cut off there.
///
/// Needed by a tool that picks a box with the mouse: a click again at the
/// same place can pick the box under the one picked, so a box covered by
/// another, or a parent its child fills, can be picked too.
pub fn boxes_at(page: &Page, f: Frame<'_>, at: PointEpx, out: &mut Vec<NodeId>) {
    out.clear();
    if page.nodes.is_empty() {
        return;
    }
    with_drawn_places(page, f, at, |res, rects, pts| {
        for &id in res.tree.paint_order().iter().rev() {
            let turned_back: PointEpx = pts.and_then(|p| p.get(id.index()).copied()).unwrap_or(at);
            if rects[id.index()].contains(turned_back) && is_drawn_at(page, res, rects, id, at, pts) {
                out.push(id);
            }
        }
    });
}

/// Whether the box `id` shows something of its own on the drawn frame `f`:
/// its words, its picture, a control, a plate or a border. A box that only
/// places others (a `Layers`, a `Column`, a Panel with no `background=`)
/// shows nothing, and neither does one that is see-through all the way.
///
/// Needed by a tool that points at what a person sees: a `Layers` that
/// covers a whole page to hold one button in its corner is the top box
/// everywhere on it (`boxes_at`).
pub fn shows_itself(page: &Page, f: Frame<'_>, id: NodeId) -> bool {
    let res: &Resolved = f.look();
    let mut around: NodeId = id;
    while around != NO_NODE {
        if own_opacity(page, res, around) <= 0.0 {
            return false;
        }
        around = res.placed_parent(page, around);
    }
    let has_color = |key: PropKey| res.color(page, id, key).is_some_and(|color| color.0[3] != 0);
    let has_border: bool = res.length(page, id, PropKey::BorderThickness).is_some_and(|border| border > Epx::ZERO) && has_color(PropKey::BorderColor);
    let has_outline: bool = res.outline_thickness(page, id) > Epx::ZERO && has_color(PropKey::OutlineColor);
    if has_border || has_outline || has_color(PropKey::Background) {
        return true;
    }
    let kind: Kind = page.nodes[id].kind;
    match kind {
        Kind::Rectangle | Kind::Circle => has_color(PropKey::Color),
        _ => !places_only(kind),
    }
}

/// Every box that a press or the wheel lands on (`hit`), on the drawn frame
/// `f`, lowest first, written into `out` (cleared first): the Buttons, the
/// lists, a Panel with `interactive=true`, a Label with a link in it. A box
/// that is hidden or of no size is left out; one that scrolled out of its
/// list is not.
///
/// Needed by a tool that shows what takes the mouse: a box that should and
/// does not is seen at once.
///
/// Gotcha: a box under another that takes the press first is listed too.
pub fn input_boxes(page: &Page, f: Frame<'_>, out: &mut Vec<NodeId>) {
    out.clear();
    if page.nodes.is_empty() {
        return;
    }
    let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
    let has_link = |id: NodeId| page.nodes[id].kind == Kind::Label && res.tap_places.iter().any(|place| place.label == id);
    let is_shown = |id: NodeId| {
        let mut around: NodeId = id;
        while around != NO_NODE && !res.gone(page, around) && !res.hidden(page, around) {
            around = res.placed_parent(page, around);
        }
        around == NO_NODE && rects[id].w > Epx::ZERO && rects[id].h > Epx::ZERO
    };
    out.extend(res.tree.paint_order().iter().copied().filter(|&id| (takes_input(page, res, id) || has_link(id)) && is_shown(id)));
}

/// Where a box is drawn (`drawn_box`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnBox {
    /// Its whole rectangle, also what of it is cut off.
    pub rect: RectEpx,
    /// What the boxes it is in leave it: a list cuts off its rows that
    /// scrolled out. `None`: they cut nothing off.
    pub clip: Option<RectEpx>,
}

/// Where the box `id` is on the drawn frame `f`, as an anim moves it; `None`
/// for one that is gone, of no size, or cut off whole. A hidden box keeps its
/// place, so it has one.
///
/// Needed by a tool that draws over a box: an outline of a list's row stays
/// in the list.
///
/// Gotcha: the rectangle of a turned box (`rotate=`) is not turned.
pub fn drawn_box(page: &Page, f: Frame<'_>, id: NodeId) -> Option<DrawnBox> {
    let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
    if id.index() >= rects.len() {
        return None;
    }
    let rect: RectEpx = drawn_rect(page, res, rects, id);
    let mut clip: Option<RectEpx> = None;
    let mut around: NodeId = res.placed_parent(page, id);
    while around != NO_NODE {
        if clips(page, res, rects, around) {
            let own: RectEpx = drawn_rect(page, res, rects, around);
            clip = Some(clip.map_or(own, |clip| clip.intersect(&own)));
        }
        around = res.placed_parent(page, around);
    }
    // A box that is gone, or in one that is, has no size.
    let seen: RectEpx = clip.map_or(rect, |clip| clip.intersect(&rect));
    (seen.w > Epx::ZERO && seen.h > Epx::ZERO).then_some(DrawnBox { rect, clip })
}

/// Whether a box of `kind` draws nothing but a plate that its line asks for:
/// it places what it holds.
fn places_only(kind: Kind) -> bool {
    matches!(
        kind,
        Kind::View
            | Kind::Panel
            | Kind::Column
            | Kind::Row
            | Kind::Flow
            | Kind::Layers
            | Kind::Scroll
            | Kind::Grid
            | Kind::GridRow
            | Kind::Tiles
            | Kind::List
            | Kind::ListItem
            | Kind::Repeat
            | Kind::Gap
            | Kind::Skip
            | Kind::Slot
            | Kind::Seat
            | Kind::Empty
            | Kind::Custom
            | Kind::Choice
            | Kind::Popup
            | Kind::Run
            | Kind::Tabs
            | Kind::Tab
            | Kind::Tree
            | Kind::TreeItem
            | Kind::Dock
            | Kind::Pane
            | Kind::Toolbar
            | Kind::TitleBar
    )
}

/// Runs `walk` over the places `f` is drawn at: each box's rectangle as
/// an anim moves it, and, while some box is turned, the point each node's
/// test reads.
///
/// Needed so the walks that ask what is at a place (`hit_laid_at`,
/// `boxes_at`) read the same picture the eye sees.
fn with_drawn_places<R>(page: &Page, f: Frame<'_>, at: PointEpx, walk: impl FnOnce(&Resolved, &[RectEpx], Option<&[PointEpx]>) -> R) -> R {
    let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
    // The finger lands on the DRAWN picture: while an anim moves a box,
    // the un-moved layout rects would take taps where controls WILL be,
    // not where they are (GPAR50) — so hit reads the moved rects.
    let moved = moved_rects(page, res, rects);
    let rects = moved.as_deref().unwrap_or(rects);
    // A standing `rotate` can't ride the rect transform (a turned box is
    // no axis-aligned RectEpx), so the FINGER un-rotates instead: each
    // node's containment test reads the screen point turned back about
    // the nearest rotating ancestor-or-self — the renderer applies only
    // the INNERMOST rotate bracket per quad (ui.rs keeps a stack, uses
    // the top), so nearest-wins here IS the picture. A clip is turned
    // with the box it is in (the renderer's turned clip), so its check
    // reads the clipping box's turned-back point too. A wedge check
    // keeps the raw screen point: a wedge mask cuts in screen space,
    // rotation or not. Zero cost while nothing rotates.
    if !res.motion.iter().any(|m| m.rotate != 0.0) {
        return walk(res, rects, None);
    }
    TURNED_POINTS.with(|kept| {
        let mut pts = kept.borrow_mut();
        // Point each node's containment test reads: node's own turned
        // point when it rotates, else point of its PLACED parent. One
        // pass in paint order, which has parents before children. Index
        // order has not: a seated node's host can sit at a higher index
        // than the node (B25).
        pts.clear();
        pts.resize(page.nodes.len(), at);
        for &id in res.tree.paint_order() {
            let i: usize = id.index();
            let m = &res.motion[i];
            if m.rotate != 0.0 && i < rects.len() {
                let r = rects[i];
                let pv = pivot_frac(page, res, id);
                let (cx, cy): (Epx, Epx) = (r.x + r.w * pv.0, r.y + r.h * pv.1);
                let (s, c) = (-m.rotate).to_radians().sin_cos();
                let (dx, dy): (Epx, Epx) = (at.x - cx, at.y - cy);
                pts[i] = PointEpx { x: cx + dx * c - dy * s, y: cy + dx * s + dy * c };
            } else {
                let parent: NodeId = res.tree.parent(id);
                if parent != NO_NODE {
                    pts[i] = pts[parent.index()];
                }
            }
        }
        walk(res, rects, Some(&pts))
    })
}

/// One node's motion as `moved_rects` applies it to each rectangle of
/// its subtree: the swing's projection first, then scale and translate
/// about the pivot.
#[derive(Clone, Copy)]
struct SubtreeMotion {
    /// The hinge's x, the door's middle x, the focal length, and the
    /// swing's sine and cosine.
    swing: Option<(Epx, Epx, Epx, f32, f32)>,
    /// The pivot's x and y, the scale and the translate.
    scale_translate: Option<(Epx, Epx, [f32; 2], PointEpx)>,
}

impl SubtreeMotion {
    const NONE: SubtreeMotion = SubtreeMotion { swing: None, scale_translate: None };

    fn apply(&self, r: RectEpx) -> RectEpx {
        let mut r: RectEpx = r;
        if let Some((hinge, cx, focal, sin, cos)) = self.swing {
            let project = |x: Epx| -> Epx {
                let dx: Epx = x - hinge;
                let ratio: f32 = ((focal + dx * sin) / focal).max(0.05);
                cx + (hinge + dx * cos - cx) / ratio
            };
            let (l, rr): (Epx, Epx) = (project(r.x), project(r.right()));
            r = RectEpx { x: l.min(rr), y: r.y, w: (rr - l).abs(), h: r.h };
        }
        if let Some((px, py, scale, translate)) = self.scale_translate {
            r = RectEpx { x: px + (r.x - px) * scale[0] + translate.x, y: py + (r.y - py) * scale[1] + translate.y, w: r.w * scale[0], h: r.h * scale[1] };
        }
        r
    }
}

/// Most nodes from a node up to the root that `drawn_rect` keeps without
/// allocating: a deeper node takes `moved_rects`, which allocates.
const DRAWN_CHAIN_MAX: usize = 64;

/// `node`'s rectangle as drawn: what `moved_rects` gives for this one
/// node, from the motions of the node and of the nodes it is placed in.
///
/// Needed so a press can check one node against its drawn place on every
/// move of the finger: `moved_rects` builds every node's rectangle, an
/// allocation per call.
///
/// Mirrors `moved_rects` step for step: the movers in the file's order,
/// each one's pivot read from its rectangle as the movers before it that
/// it is placed in left it. Allocates nothing up to `DRAWN_CHAIN_MAX`
/// nodes deep.
fn drawn_rect(page: &Page, res: &Resolved, rects: &[RectEpx], node: NodeId) -> RectEpx {
    // Each node from `node` up to the root, with its height in that walk:
    // a higher one holds every lower one.
    let mut chain: [(NodeId, usize); DRAWN_CHAIN_MAX] = [(NO_NODE, 0); DRAWN_CHAIN_MAX];
    let mut len: usize = 0;
    let mut at: NodeId = node;
    while at != NO_NODE && at.index() < rects.len() {
        if len == DRAWN_CHAIN_MAX {
            return moved_rects(page, res, rects).map_or(rects[node.index()], |all| all[node.index()]);
        }
        chain[len] = (at, len);
        len += 1;
        at = res.tree.parent(at);
    }
    // `moved_rects` walks the movers in the file's order: a node seated
    // under another can come before it there (B25), so an earlier mover may
    // sit inside a later one and must not move its pivot.
    chain[..len].sort_unstable_by_key(|(n, _)| page.place_in_order(*n));
    let mut motions: [SubtreeMotion; DRAWN_CHAIN_MAX] = [SubtreeMotion::NONE; DRAWN_CHAIN_MAX];
    for k in 0..len {
        let (mover, height) = chain[k];
        let m: crate::anim::Motion = res.motion_of(mover);
        let mut own: SubtreeMotion = SubtreeMotion::NONE;
        let mut r: RectEpx = (0..k).filter(|j| chain[*j].1 > height).fold(rects[mover.index()], |r, j| motions[j].apply(r));
        if let Some((angle, hinge, cx, focal)) = door_of(page, res, mover, &m, r) {
            let (sin, cos) = angle.to_radians().sin_cos();
            own.swing = Some((hinge, cx, focal, sin, cos));
            r = own.apply(r);
        }
        if m.translate != PointEpx::ZERO || m.scale != [1.0, 1.0] {
            let p = pivot_frac(page, res, mover);
            own.scale_translate = Some((r.x + r.w * p.0, r.y + r.h * p.1, m.scale, m.translate));
        }
        motions[k] = own;
    }
    motions[..len].iter().fold(rects[node.index()], |r, motion| motion.apply(r))
}

/// Whether the page place `at` is inside `node` as frame `f` draws
/// it: its rectangle moved by its own motion and that of the nodes it is
/// placed in (`translate`, `scale`, `swing`), the place turned back about
/// the nearest of them that turns (`rotate`). The test `hit` makes for
/// one node, with no other node in the way.
///
/// Needed by a press that ends or slides off: a button inside a moved or
/// turned box takes the press where it is drawn (GPAR50), so its lift
/// there must fire it, and a slide off it as drawn must let go.
///
/// Allocates nothing up to `DRAWN_CHAIN_MAX` nodes deep.
pub(crate) fn drawn_contains(page: &Page, f: Frame<'_>, node: NodeId, at: PointEpx) -> bool {
    let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
    if node.index() >= rects.len() {
        return false;
    }
    // A `Run` is drawn where its letters are, a finger's reach around
    // them, by the rule a press follows: a lift near a link's words
    // still takes it, a lift on other words does not. Its Label is the
    // one it is written in: a `Run` takes no seat.
    if page.nodes[node].kind == Kind::Run {
        let label: NodeId = page.declared_parent(node);
        return tap_at(res, label, drawn_rect(page, res, rects, label), at, TAP_REACH_EPX) == Some(Tap::Run(node));
    }
    let mut turner: NodeId = node;
    while turner != NO_NODE && res.motion.get(turner.index()).is_none_or(|m| m.rotate == 0.0) {
        turner = res.tree.parent(turner);
    }
    let turned_back: PointEpx = if turner == NO_NODE {
        at
    } else {
        let r: RectEpx = drawn_rect(page, res, rects, turner);
        let pv = pivot_frac(page, res, turner);
        let (cx, cy): (Epx, Epx) = (r.x + r.w * pv.0, r.y + r.h * pv.1);
        let (s, c) = (-res.motion[turner.index()].rotate).to_radians().sin_cos();
        let (dx, dy): (Epx, Epx) = (at.x - cx, at.y - cy);
        PointEpx { x: cx + dx * c - dy * s, y: cy + dx * s + dy * c }
    };
    let drawn: RectEpx = drawn_rect(page, res, rects, node);
    // A press that began in the box's touch margin ends there too.
    drawn.contains(turned_back) || (has_touch_margins(page, res) && touch_margin_distance(page, res, rects, node, drawn, turned_back).is_some())
}

/// Whether some box of the page may have a touch margin
/// (`touch_margin=` or a side's word, or the band a Toolbar's tool takes
/// a press in): the file writes one, or code did.
///
/// Needed so a page with none finds the box under a pointer by the walk
/// it always had, with no word read.
#[inline]
fn has_touch_margins(page: &Page, res: &Resolved) -> bool {
    page.has_touch_margin || res.is_touch_margin_written_by_code
}

/// How far `at` is from `drawn`, the rectangle `node` is drawn in, when
/// `at` is outside it and inside `node`'s touch margin (`touch_margin=`
/// and its four sides, as the frame's looks hold them; a side under zero
/// reads as zero). The distance is squared, in epx.
///
/// Needed by the walk that finds the box under a pointer: of two boxes
/// whose margins hold the pointer, the nearer one takes it.
///
/// A tool of a Toolbar takes a press up and down its Toolbar's whole
/// height, padding in (`toolbar_band`), as if its margin reached there.
///
/// Returns `None` when `node` has no touch margin, and when `at` is not
/// in it.
#[inline(never)]
fn touch_margin_distance(page: &Page, res: &Resolved, rects: &[RectEpx], node: NodeId, drawn: RectEpx, at: PointEpx) -> Option<f32> {
    if !page.nodes[node].has_touch_margin && !res.is_touch_margin_written_by_code {
        return None;
    }
    let all: Epx = res.length(page, node, PropKey::TouchMargin).unwrap_or(Epx::ZERO);
    let side = |key: PropKey| -> f32 { res.length(page, node, key).unwrap_or(all).0.max(0.0) };
    let (left, top, right, bottom): (f32, f32, f32, f32) = (side(PropKey::TouchMarginLeft), side(PropKey::TouchMarginTop), side(PropKey::TouchMarginRight), side(PropKey::TouchMarginBottom));
    // The rectangle grown by the margin holds its left and top edges
    // alone, as every rectangle does: two boxes whose margins meet
    // never both hold one place.
    let mut grown: RectEpx = RectEpx { x: drawn.x - Epx(left), y: drawn.y - Epx(top), w: drawn.w + Epx(left + right), h: drawn.h + Epx(top + bottom) };
    if let Some((band_top, band_bottom)) = toolbar_band(page, res, rects, node, drawn) {
        let (top_edge, bottom_edge): (Epx, Epx) = (grown.y.min(band_top), grown.bottom().max(band_bottom));
        grown = RectEpx { y: top_edge, h: bottom_edge - top_edge, ..grown };
    }
    if !grown.contains(at) || drawn.contains(at) {
        return None;
    }
    let out_x: f32 = (drawn.x - at.x).0.max((at.x - drawn.right()).0).max(0.0);
    let out_y: f32 = (drawn.y - at.y).0.max((at.y - drawn.bottom()).0).max(0.0);
    Some(out_x * out_x + out_y * out_y)
}

thread_local! {
    /// Per-node list `hit` fills on a page with a rotating node: screen
    /// point each node's containment test reads.
    ///
    /// Needed because `hit` runs at every move of mouse or finger: a new
    /// list per call is an allocation per move, for as long as page has a
    /// turned node.
    ///
    /// Carries no fact from one call to next: `hit` writes every entry
    /// before it reads one. Kept per thread, since `hit` takes a frame it
    /// cannot write to. Holds 8 bytes per node of largest page hit on
    /// that thread.
    static TURNED_POINTS: std::cell::RefCell<Vec<PointEpx>> = const { std::cell::RefCell::new(Vec::new()) };
}

/// `pts` = the per-node un-rotated screen point (see `hit`); `None` when
/// nothing rotates — the node containment and a clipping ancestor's
/// check read it, wedges stay on the raw screen point.
fn hit_laid_at(page: &Page, res: &Resolved, rects: &[RectEpx], at: PointEpx, any: bool, reach: Epx, pts: Option<&[PointEpx]>) -> Option<NodeId> {
    // A page with no `Run` that can be pressed walks its nodes without
    // asking each one for a link: a mouse move hits every frame it moves.
    // A page with a touch margin walks with them. A walk that counts
    // the boxes that take no input (`any`) asks what is drawn at a
    // place: a margin draws nothing.
    if !any && has_touch_margins(page, res) {
        return hit_walk::<true, true>(page, res, rects, at, any, reach, pts);
    }
    if res.tap_places.is_empty() {
        hit_walk::<false, false>(page, res, rects, at, any, reach, pts)
    } else {
        hit_walk::<true, false>(page, res, rects, at, any, reach, pts)
    }
}

/// `hit_laid_at`'s walk; `HAS_TAPS`: the page keeps places of `Run`s
/// that can be pressed (`Resolved::tap_places`). `HAS_MARGINS`: some
/// box may have a touch margin (`has_touch_margins`).
///
/// With touch margins, a box also takes a place outside its rectangle
/// and inside its margin, by three rules. A box whose rectangle holds
/// the place and that is drawn over the margin's box takes it, as it
/// would with no margin. Of two margins that hold the place, the one
/// whose rectangle is nearer takes it, and the box drawn later when
/// both are as near. A box whose rectangle holds the place and that is
/// drawn UNDER the margin's box takes it when the two rectangles do
/// not overlap (a button beside it in a row), and gives it to the
/// margin when they do (the list a row sits in, the surface a button
/// floats on).
///
/// Kept out of its caller so each walk is compiled on its own: the one
/// with no link and no margin is the walk a page with neither always
/// had.
#[allow(clippy::too_many_arguments)]
#[inline(never)]
fn hit_walk<const HAS_TAPS: bool, const HAS_MARGINS: bool>(page: &Page, res: &Resolved, rects: &[RectEpx], at: PointEpx, any: bool, reach: Epx, pts: Option<&[PointEpx]>) -> Option<NodeId> {
    if page.nodes.is_empty() {
        return None;
    }
    // The paint order backwards, so the touch lands on what the eye
    // sees on top. The placed tree keeps that order: nothing is walked
    // or listed here.
    // The nearest box seen so far that holds the place in its touch
    // margin alone, with its distance (`touch_margin_distance`).
    let mut in_margin_of: Option<(f32, NodeId)> = None;
    for &id in res.tree.paint_order().iter().rev() {
        let i = id.index();
        let turned_back: PointEpx = pts.and_then(|p| p.get(i).copied()).unwrap_or(at);
        let mut margin_distance: Option<f32> = None;
        // A Label's `Run` that can be pressed answers for the Label, read
        // before the Label's own rectangle: a finger's grown place may
        // stand out of it. A link code wrote is no node: the Label takes
        // the press (`link_at` says which link).
        let run: Option<NodeId> = if HAS_TAPS && page.nodes[i].kind == Kind::Label {
            match tap_at(res, id, rects[i], turned_back, reach) {
                Some(Tap::Run(run)) => Some(run),
                Some(Tap::Link(_) | Tap::Task(_)) => Some(id),
                None => None,
            }
        } else {
            None
        };
        if run.is_none() {
            if !rects[i].contains(turned_back) {
                if !HAS_MARGINS {
                    continue;
                }
                margin_distance = touch_margin_distance(page, res, rects, id, rects[i], turned_back);
                if margin_distance.is_none() {
                    continue;
                }
            }
            // Read past the rectangle: the walk passes most nodes by.
            if !any && !takes_input(page, res, id) {
                continue;
            }
            // A gap is empty space, and the free room of a TitleBar is its
            // window's: the person points at what lies under them, as a tab of
            // a Dock whose strip is in the title bar.
            if any && matches!(page.nodes[i].kind, Kind::Gap | Kind::TitleBar) {
                continue;
            }
        }
        if is_drawn_at(page, res, rects, id, at, pts) {
            if HAS_MARGINS {
                if let Some(distance) = margin_distance {
                    if in_margin_of.is_none_or(|(nearest, _)| distance < nearest) {
                        in_margin_of = Some((distance, id));
                    }
                    continue;
                }
                if let Some((_, with_margin)) = in_margin_of
                    && overlap(rects[with_margin], rects[i])
                {
                    return Some(with_margin);
                }
            }
            return Some(run.unwrap_or(id));
        }
    }
    if HAS_MARGINS { in_margin_of.map(|(_, with_margin)| with_margin) } else { None }
}

/// Whether a press or the wheel lands on the box `id` where it is drawn:
/// `interactive=true` claims input (the catcher plate), `false` makes a
/// control hit-invisible; else input-taking kinds, plus a `behavior slider`
/// instance root (GP52): its WHOLE row is the gesture surface, paint or no
/// paint under the finger.
///
/// Needed so a tool that shows what takes the mouse (`input_boxes`) goes by
/// the rule a press goes by. A Label's link is not asked here: it takes the
/// press at its letters alone (`tap_at`).
#[inline(always)]
fn takes_input(page: &Page, res: &Resolved, id: NodeId) -> bool {
    res.bool(page, id, PropKey::Interactive).unwrap_or_else(|| {
        let kind: Kind = page.nodes[id].kind;
        kind.is_press_surface() || kind.is_scroller() || matches!(kind, Kind::Slider | Kind::Input | Kind::Menu) || page.behaviors.iter().any(|b| b.root == id)
    })
}

/// Whether `id`, whose rectangle holds `at`, is drawn there: neither it
/// nor a box it is in is hidden or gone, an arc's wedge does not cut it
/// off there, and no box it is in that clips cuts it off there.
///
/// Needed so a touch and a tool's list of the boxes at a place
/// (`boxes_at`) skip the same boxes the eye does not see.
#[inline]
fn is_drawn_at(page: &Page, res: &Resolved, rects: &[RectEpx], id: NodeId, at: PointEpx, pts: Option<&[PointEpx]>) -> bool {
    let mut a = id;
    loop {
        if res.gone(page, a) || res.hidden(page, a) {
            return false;
        }
        // GP33: an arc wedge cuts input the way it cuts pixels — the
        // hit area is what's visible (§4.5).
        if let crate::page::Auto::Arc { from, sweep, .. } = page.nodes[a].auto {
            let ra = rects[a];
            if !wedge_contains(PointEpx { x: at.x - (ra.x + ra.w / 2.0), y: at.y - (ra.y + ra.h / 2.0) }, from, sweep * res.auto_frac(page, a)) {
                return false;
            }
        }
        // PLACED parents: the finger follows the drawn tree, so a
        // seated button takes taps when its declared parent is gone
        // and none when its seat host is (B25).
        let parent = res.placed_parent(page, a);
        if parent == NO_NODE {
            return true;
        }
        // A clipping ancestor cuts input at its own rectangle the
        // same way it cuts pixels (GPAR37) — Scroll viewports,
        // `clip_contents=true` and written-size overflow alike. Its
        // own turned-back point: inside a turned box the clip is
        // turned with it.
        let at_for_clip: PointEpx = pts.and_then(|p| p.get(parent.index()).copied()).unwrap_or(at);
        if clips(page, res, rects, parent) && !rects[parent].contains(at_for_clip) {
            return false;
        }
        a = parent;
    }
}

/// The top and the bottom of the band a tool of a Toolbar takes a press
/// in: the Toolbar's own top and bottom, padding in. In a Toolbar that
/// wraps its tools, the top and the bottom of the tool's line, the first
/// line's from the Toolbar's top and the last line's to its bottom.
///
/// Needed so a press just above or under a tool, in the Toolbar's
/// padding or beside a shorter tool, is the tool's: a toolbar is pressed
/// fast and seldom looked at.
///
/// Returns `None` for a node that is no tool of a Toolbar: one whose
/// Toolbar is not the nearest box it sits in that lays out other boxes.
fn toolbar_band(page: &Page, res: &Resolved, rects: &[RectEpx], node: NodeId, drawn: RectEpx) -> Option<(Epx, Epx)> {
    // The Toolbar: the node's own box, or the box its group sits in (a
    // `choice`'s Radios, a Row of tools).
    let mut toolbar: NodeId = res.placed_parent(page, node);
    for _ in 0..2 {
        if toolbar == NO_NODE || page.nodes[toolbar].kind == Kind::Toolbar {
            break;
        }
        toolbar = res.placed_parent(page, toolbar);
    }
    if toolbar == NO_NODE || page.nodes[toolbar].kind != Kind::Toolbar {
        return None;
    }
    let bar: RectEpx = *rects.get(toolbar.index())?;
    if crate::layout::laying_kind(page, res, toolbar) != Kind::Flow {
        return Some((bar.y, bar.bottom()));
    }
    // A Toolbar that wraps: the line is the tools whose rectangles lie
    // across the same rows as this one's.
    let tools = || res.children(page, toolbar).filter_map(|tool| rects.get(tool.index()).copied()).filter(|rect| rect.h > Epx::ZERO);
    let in_line = |rect: &RectEpx| rect.y < drawn.bottom() && drawn.y < rect.bottom();
    let line_top: Epx = tools().filter(in_line).map(|rect| rect.y).fold(drawn.y, Epx::min);
    let line_bottom: Epx = tools().filter(in_line).map(|rect| rect.bottom()).fold(drawn.bottom(), Epx::max);
    let is_first: bool = !tools().any(|rect| rect.bottom() <= line_top);
    let is_last: bool = !tools().any(|rect| rect.y >= line_bottom);
    Some((if is_first { bar.y } else { line_top }, if is_last { bar.bottom() } else { line_bottom }))
}

/// Whether two rectangles share some room: an edge they share alone is
/// none.
fn overlap(a: RectEpx, b: RectEpx) -> bool {
    a.x < b.right() && b.x < a.right() && a.y < b.bottom() && b.y < a.bottom()
}

/// What a press on `label` (drawn at `label_rect`) at `at` presses: the
/// link whose letters hold it, else the one whose letters are nearest, its
/// place grown toward `reach` high on its line where no other words are.
/// `None` on words that are no link, and off every run.
///
/// Needed so a finger on a link one line tall still finds it, the nearer
/// of two links on lines next to each other wins, and a finger on other
/// words takes no link.
fn tap_at(res: &Resolved, label: NodeId, label_rect: RectEpx, at: PointEpx, reach: Epx) -> Option<Tap> {
    let local: PointEpx = PointEpx { x: at.x - label_rect.x, y: at.y - label_rect.y };
    let mut best: Option<(Epx, Option<Tap>)> = None;
    for place in res.tap_places.iter().filter(|place| place.label == label) {
        let Some(distance) = tap_distance(place.rect, local, if place.tap.is_none() { Epx::ZERO } else { reach }) else { continue };
        // On letters: those words, a link or not.
        if distance == Epx::ZERO {
            return place.tap;
        }
        if best.is_none_or(|(nearest, _)| distance < nearest) {
            best = Some((distance, place.tap));
        }
    }
    best.and_then(|(_, tap)| tap)
}

/// How far a link's ring stands from its letters at their sides, and from
/// their line above and below: clear of the line under a link.
const LINK_RING_GAP: Epx = Epx(3.0);
const LINK_RING_GAP_ABOVE: Epx = Epx(2.0);

/// Draws a ring around the link of `text` that the keyboard is on
/// (`Runtime::focused_link`), one on each line it is folded onto. `rect`: the
/// text's box. `color`: its words'.
///
/// The color is asked for here: every text of a page comes by, and the one with
/// a ring is the only one that needs it.
fn push_link_ring(res: &Resolved, text: NodeId, rect: RectEpx, color: impl FnOnce() -> Color_Straight_Srgb_4xU8_RGBA, out: &mut Vec<Draw>) {
    let Some((_, link)) = res.focused_link.filter(|(of, _)| *of == text) else { return };
    let color: Color_Straight_Srgb_4xU8_RGBA = color();
    let mut push = |line: RectEpx| {
        let ring: RectEpx = RectEpx { x: rect.x + line.x - LINK_RING_GAP, y: rect.y + line.y - LINK_RING_GAP_ABOVE, w: line.w + LINK_RING_GAP * 2.0, h: line.h + LINK_RING_GAP_ABOVE * 2.0 };
        push_shown(out, Draw::Quad { rect: ring, color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, corner: LINK_RING_GAP, border: crate::page::BUTTON_FOCUS_RING_EPX, border_color: color });
    };
    // Bold words in a link have a place of their own.
    let mut line: Option<RectEpx> = None;
    for place in res.tap_places.iter().filter(|place| place.label == text && place.tap == Some(link)) {
        line = Some(match line {
            Some(before) if before.y < place.rect.bottom() && place.rect.y < before.bottom() => before.around(place.rect),
            Some(before) => {
                push(before);
                place.rect
            }
            None => place.rect,
        });
    }
    if let Some(line) = line {
        push(line);
    }
}

/// What a press at `at` on the words of `label`'s text presses, as drawn
/// on the frame `f`, a finger's reach (`reach`) around the words: a link
/// code wrote (`RichText::push_link`) or a task's words (`Tap::Task`);
/// `None` off both.
///
/// Needed by a press on a Label or a Document: its hit names the text's
/// node, and the press keeps what it took, to fire only when it lifts on
/// the same words. A `Run` is a node, and takes its press itself.
pub(crate) fn words_tap_at(page: &Page, f: Frame<'_>, label: NodeId, at: PointEpx, reach: Epx) -> Option<Tap> {
    let (res, rects): (&Resolved, &[RectEpx]) = (f.look(), f.rects());
    if res.tap_places.is_empty() || label.index() >= rects.len() {
        return None;
    }
    tap_at(res, label, drawn_rect(page, res, rects, label), at, reach).filter(|tap| !matches!(tap, Tap::Run(_)))
}

/// How far above or below the letters `rect` the point `local` is, when
/// the place grown toward `reach` high holds it; `None` when it does not.
fn tap_distance(rect: RectEpx, local: PointEpx, reach: Epx) -> Option<Epx> {
    if local.x < rect.x || local.x >= rect.x + rect.w {
        return None;
    }
    let distance: Epx = if local.y < rect.y {
        rect.y - local.y
    } else if local.y >= rect.y + rect.h {
        local.y - (rect.y + rect.h)
    } else {
        Epx::ZERO
    };
    let grow: Epx = ((reach - rect.h) / 2.0).max(Epx::ZERO);
    (distance == Epx::ZERO || distance <= grow).then_some(distance)
}

// ----- the retained road (B36-DES stage 3) --------------------------------

/// What the last `DrawCache::run` did — the equivalence pin reads it to
/// prove a change stayed local.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DrawStats {
    /// The whole list was walked again.
    pub full: bool,
    /// Commands a walk emitted; the rest of the list was copied from
    /// last frame's.
    pub emitted: u32,
    /// Nodes whose look or rect changed since the last run (before the
    /// parents that read them join) — the reason for a big `emitted`.
    pub dirty: u32,
    /// Nodes whose words were compared with the copy kept: every node on
    /// a full run, the ones the resolve named on a partial one
    /// (`ResolveChanges::moved`).
    pub compared: u32,
}

/// The retained draw list (B36-DES stage 3): the list is built again
/// every run, but a node whose subtree is clean has its run copied from
/// last frame's list (`Patch`) and only the changed subtrees are walked.
///
/// A node is dirty when its look changed (`LookCopy::diff`, every key),
/// its shown rect, motion, state bits, anim ownership, scroll offset,
/// hiding/presence/driver entry, the caret or selection on it, or a
/// string rewritten in place. The look, the motion, the anim ownership,
/// the state bits and the scroll offset are compared at the nodes the
/// resolve names (`ResolveChanges`) and at no other; the rects are
/// compared at every node, sixteen at a time (`follow_table`): a host
/// may hand in any rects. A dirty node's ancestors are walked again
/// too (their run holds it) but their own commands are copied nowhere —
/// they are cheap, the subtrees beside the dirty one are the copies. A
/// changed node also dirties its parent when the parent's `clips` answer
/// moved (it reads the children's rects and words) or when a Scroll or
/// List's bar reads a child's changed rect. The paint order itself is
/// not patched: a seat move, a row change or a raise, like a node-count
/// change, a theme switch or a list the host altered, walks everything.
pub struct DrawCache {
    on: bool,
    valid: bool,
    seen_serial: u64,
    /// The visit stamp (`Patch::frame`), advanced per walk.
    frame: u32,
    /// The length of the list handed out last — a host that changed the
    /// list since gets a full walk, never a copy from a list this cache
    /// did not build.
    expected_len: usize,
    span: Vec<(u32, u32)>,
    ctx: Vec<(f32, bool, u32)>,
    clip: Vec<bool>,
    // What the next run compares against.
    rects: Vec<RectEpx>,
    motion: Vec<Motion>,
    states: Vec<u16>,
    anim_owned: Vec<u16>,
    anim_owned_props: Vec<(NodeId, PropKey)>,
    hiding: Vec<NodeId>,
    presence: Vec<(NodeId, bool)>,
    auto: Vec<(NodeId, f32)>,
    knob: Vec<(NodeId, f32)>,
    bars: Vec<(NodeId, BarLook)>,
    scroll: Vec<PointEpx>,
    caret: Option<(NodeId, u32)>,
    focused_link: Option<(NodeId, Tap)>,
    selection: Option<(NodeId, u32, u32)>,
    sel_handles: bool,
    variant: StrId,
    look: LookCopy,
    // Scratch, kept so a steady frame allocates nothing.
    next: Vec<Draw>,
    changed: Vec<NodeId>,
    /// Nodes whose font words changed: their whole subtree reads them
    /// (`Resolved::inherited`), so it is walked, never copied.
    inherited: Vec<NodeId>,
    dirty: Vec<bool>,
    /// The nodes marked in `dirty` this run.
    marked: Vec<NodeId>,
    /// Per node: its `clips` answer was already asked this run.
    clip_asked: Vec<bool>,
    /// The nodes whose shown rect changed this run, lowest first.
    rect_changed: Vec<NodeId>,
    dirty_sub: Vec<bool>,
    stack: Vec<NodeId>,
    stats: DrawStats,
}

impl Default for DrawCache {
    fn default() -> DrawCache {
        DrawCache {
            on: true,
            valid: false,
            seen_serial: 0,
            frame: 0,
            expected_len: 0,
            span: Vec::new(),
            ctx: Vec::new(),
            clip: Vec::new(),
            rects: Vec::new(),
            motion: Vec::new(),
            states: Vec::new(),
            anim_owned: Vec::new(),
            anim_owned_props: Vec::new(),
            hiding: Vec::new(),
            presence: Vec::new(),
            auto: Vec::new(),
            knob: Vec::new(),
            bars: Vec::new(),
            scroll: Vec::new(),
            caret: None,
            focused_link: None,
            selection: None,
            sel_handles: false,
            variant: NO_STR,
            look: LookCopy::default(),
            next: Vec::new(),
            changed: Vec::new(),
            inherited: Vec::new(),
            dirty: Vec::new(),
            marked: Vec::new(),
            clip_asked: Vec::new(),
            rect_changed: Vec::new(),
            dirty_sub: Vec::new(),
            stack: Vec::new(),
            stats: DrawStats::default(),
        }
    }
}

impl DrawCache {
    /// The switch: off = every run walks the whole list (for the
    /// equivalence pin and for bisecting a list that differs between the
    /// roads).
    pub fn set_on(&mut self, on: bool) {
        self.on = on;
        self.valid = false;
    }

    pub fn stats(&self) -> DrawStats {
        self.stats
    }

    /// Where `node`'s run sits in the list this cache built last: its
    /// own commands and those of everything inside it, pops included.
    ///
    /// Needed by a host that draws something of its own at a node's
    /// place in the paint order (`Runtime::draw_run`).
    ///
    /// Returns `None` when the last walk did not reach `node` (a box
    /// above it is gone or hidden), and when this cache built no list
    /// yet or the last list was built without it.
    pub(crate) fn run_of(&self, node: NodeId) -> Option<std::ops::Range<usize>> {
        let i: usize = node.index();
        if !self.valid || i >= self.span.len() || self.ctx[i].2 != self.frame {
            return None;
        }
        let (start, end): (u32, u32) = self.span[i];
        Some(start as usize..end as usize)
    }

    /// Says the list last handed out was built without this cache: the
    /// next run walks everything, and `run_of` answers `None` until then.
    pub(crate) fn forget(&mut self) {
        self.valid = false;
    }

    /// Brings `out` — the list this cache handed out last time (or any
    /// list; one it did not build is walked whole) — up to date with
    /// `res` and the shown `rects`: the same list `draw` gives.
    /// `changes` is the runtime's report for `res`.
    pub fn run(&mut self, page: &Page, res: &Resolved, changes: &ResolveChanges, rects: &[RectEpx], out: &mut Vec<Draw>) {
        let n = page.nodes.len();
        // The resolve after the one this cache compared at: what it
        // says moved, moved since the tables kept here.
        let is_next_resolve: bool = changes.serial == self.seen_serial.wrapping_add(1);
        let seen_resolve: bool = changes.serial == self.seen_serial || is_next_resolve;
        let full: bool = !self.on
            || !self.valid
            || changes.full
            || !seen_resolve
            || self.span.len() != n
            || self.rects.len() != n
            || rects.len() != n
            || out.len() != self.expected_len
            || !self.look.fits(n)
            || res.motion.len() != n
            || self.motion.len() != n
            || res.states.len() != n
            || self.states.len() != n
            || res.anim_owned.len() != n
            || self.anim_owned.len() != n
            || res.seat.len() != n
            || res.scroll.len() != n
            || self.scroll.len() != n
            // A seat, a repeat's rows or a raise changed the paint order.
            || (is_next_resolve && changes.has_rebuilt_tree)
            || res.variant != self.variant;
        if full {
            self.emit(page, res, rects, out, true);
            self.remember(res, changes, rects);
            self.valid = true;
        } else {
            self.patch(page, res, changes, rects, out);
        }
    }

    fn patch(&mut self, page: &Page, res: &Resolved, changes: &ResolveChanges, rects: &[RectEpx], out: &mut Vec<Draw>) {
        let n = page.nodes.len();
        // 1. The nodes whose picture may have changed.
        let mut changed: Vec<NodeId> = std::mem::take(&mut self.changed);
        changed.clear();
        let mut inherited: Vec<NodeId> = std::mem::take(&mut self.inherited);
        inherited.clear();
        let compared: u32 = self.look.diff(res, &changes.moved, false, &mut changed, Some(&mut inherited), None);
        // The kept tables below follow the look as they are compared:
        // nothing after this reads what they held.
        self.rect_changed.clear();
        crate::layout::follow_table(&mut self.rects, rects, &mut self.rect_changed);
        changed.extend_from_slice(&self.rect_changed);
        for id in changes.moved.iter().chain(&changes.restamped) {
            let i = id.index();
            if i < n && (res.motion[i] != self.motion[i] || res.anim_owned[i] != self.anim_owned[i]) {
                self.motion[i] = res.motion[i];
                self.anim_owned[i] = res.anim_owned[i];
                changed.push(*id);
            }
        }
        for id in &changes.flipped {
            let i = id.index();
            if i < n && res.states[i] != self.states[i] {
                self.states[i] = res.states[i];
                changed.push(*id);
            }
        }
        for id in &changes.scrolled {
            let i = id.index();
            if i < n && res.scroll[i] != self.scroll[i] {
                self.scroll[i] = res.scroll[i];
                changed.push(*id);
            }
        }
        debug_assert!(self.motion == res.motion && self.anim_owned == res.anim_owned && self.states == res.states && self.scroll == res.scroll, "a motion, an anim's hold, a state bit or a scroll offset changed on a node the resolve did not name");
        if res.anim_owned_props != self.anim_owned_props {
            changed.extend(self.anim_owned_props.iter().chain(&res.anim_owned_props).map(|(node, _)| *node));
        }
        crate::layout::sym_diff_nodes(&self.hiding, &res.hiding, &mut changed);
        crate::layout::diff_pairs(&self.presence, &res.presence, &mut changed);
        crate::layout::diff_pairs(&self.auto, &res.auto, &mut changed);
        crate::layout::diff_pairs(&self.knob, &res.knob, &mut changed);
        crate::layout::diff_pairs(&self.bars, &res.bars, &mut changed);
        if self.caret != res.caret {
            changed.extend(self.caret.iter().chain(&res.caret).map(|(node, _)| *node));
        }
        if self.focused_link != res.focused_link {
            changed.extend(self.focused_link.iter().chain(&res.focused_link).map(|(node, _)| *node));
        }
        if self.selection != res.selection || self.sel_handles != res.sel_handles {
            changed.extend(self.selection.iter().chain(&res.selection).map(|(node, _, _)| *node));
        }
        if changes.serial == self.seen_serial + 1 {
            changed.extend_from_slice(&changes.rewritten);
        }
        changed.retain(|c| c.index() < n);
        changed.sort();
        changed.dedup();
        let dirty_count: u32 = changed.len() as u32;
        if changed.is_empty() {
            self.stats = DrawStats { full: false, emitted: 0, dirty: 0, compared };
            self.remember_part(res, changes);
            self.changed = changed;
            self.inherited = inherited;
            return;
        }
        if changed.len() * 2 > n {
            // Most of the page moved (a pan of a strip that IS the page:
            // every rect under the Scroll is new) — nothing worth copying,
            // and the parent and subtree passes below would only cost.
            // The plain walk, booked like a full one. On the S24's main
            // page the patched road ran slower than `draw` before this.
            self.changed = changed;
            self.inherited = inherited;
            self.emit(page, res, rects, out, true);
            self.stats.dirty = dirty_count;
            self.remember(res, changes, rects);
            return;
        }
        // 2. Dirty marks — a node with changed font words dirties its
        // whole placed subtree — then the parents that read a changed
        // child.
        self.dirty.clear();
        self.dirty.resize(n, false);
        self.marked.clear();
        for c in &changed {
            self.dirty[c.index()] = true;
            self.marked.push(*c);
        }
        for &root in &inherited {
            if root.index() >= n {
                continue;
            }
            self.stack.clear();
            self.stack.push(root);
            while let Some(d) = self.stack.pop() {
                self.dirty[d.index()] = true;
                self.marked.push(d);
                self.stack.extend(res.tree.paint_children(d));
            }
        }
        self.inherited = inherited;
        // A parent's `clips` is asked ONCE per run: it walks every child
        // with prop lookups, and asking it per changed child made a row
        // of tiles cost tiles × children each frame.
        self.clip_asked.clear();
        self.clip_asked.resize(n, false);
        for &c in &changed {
            let p: NodeId = res.placed_parent(page, c);
            if p == NO_NODE || p.index() >= n {
                continue;
            }
            // A Scroll's or List's bar is as long as its children's
            // rects say (a List's rows sit under a `repeat`).
            let bar_owner: NodeId = if page.nodes[p].kind == Kind::Repeat { res.placed_parent(page, p) } else { crate::dock::strip_scrolling_in(page, p).unwrap_or(p) };
            if bar_owner != NO_NODE && bar_owner.index() < n && page.nodes[bar_owner].kind.is_scroller() && self.rect_changed.binary_search(&c).is_ok() {
                self.dirty[bar_owner.index()] = true;
                self.marked.push(bar_owner);
            }
            if !self.dirty[p.index()] && !self.clip_asked[p.index()] {
                self.clip_asked[p.index()] = true;
                if clips(page, res, rects, p) != self.clip[p.index()] {
                    self.dirty[p.index()] = true;
                    self.marked.push(p);
                }
            }
        }
        // 3. A dirty node's ancestors are walked again (their runs hold
        // it); everything beside the dirty subtrees is copied.
        self.dirty_sub.clear();
        self.dirty_sub.resize(n, false);
        for k in 0..self.marked.len() {
            let mut a: NodeId = self.marked[k];
            while a != NO_NODE && a.index() < n && !self.dirty_sub[a.index()] {
                self.dirty_sub[a.index()] = true;
                a = res.placed_parent(page, a);
            }
        }
        self.changed = changed;
        self.emit(page, res, rects, out, false);
        self.stats.dirty = dirty_count;
        self.stats.compared = compared;
        self.remember_part(res, changes);
    }

    /// One walk over the page into a fresh list, copying every clean
    /// subtree's run from `out` (last frame's list); `everything` = walk
    /// every node (the full road). `out` then holds the new list.
    fn emit(&mut self, page: &Page, res: &Resolved, rects: &[RectEpx], out: &mut Vec<Draw>, everything: bool) {
        let n = page.nodes.len();
        self.frame = self.frame.wrapping_add(1);
        if everything {
            self.dirty_sub.clear();
            self.dirty_sub.resize(n, true);
        }
        self.span.resize(n, (0, 0));
        self.ctx.resize(n, (1.0, false, 0));
        self.clip.resize(n, false);
        let mut next: Vec<Draw> = std::mem::take(&mut self.next);
        next.clear();
        let mut patch = Patch {
            prev: &out[..],
            span: std::mem::take(&mut self.span),
            ctx: std::mem::take(&mut self.ctx),
            dirty_sub: &self.dirty_sub,
            tree: &res.tree,
            frame: self.frame,
            clip: std::mem::take(&mut self.clip),
            stack: std::mem::take(&mut self.stack),
            copied: 0,
        };
        if n > 0 {
            walk(page, res, rects, NodeId::new(0), 1.0, &[], &mut next, Some(&mut patch), Xform::IDENTITY);
        }
        let Patch { span, ctx, clip, stack, copied, .. } = patch;
        self.stats = DrawStats { full: everything, emitted: (next.len() - copied) as u32, dirty: n as u32, compared: n as u32 };
        self.span = span;
        self.ctx = ctx;
        self.clip = clip;
        self.stack = stack;
        std::mem::swap(out, &mut next);
        self.next = next;
        self.expected_len = out.len();
    }

    /// What the next run compares against.
    fn remember(&mut self, res: &Resolved, changes: &ResolveChanges, rects: &[RectEpx]) {
        self.seen_serial = changes.serial;
        self.rects.clear();
        self.rects.extend_from_slice(rects);
        self.motion.clone_from(&res.motion);
        self.states.clone_from(&res.states);
        self.anim_owned.clone_from(&res.anim_owned);
        self.anim_owned_props.clone_from(&res.anim_owned_props);
        self.hiding.clone_from(&res.hiding);
        self.presence.clone_from(&res.presence);
        self.auto.clone_from(&res.auto);
        self.knob.clone_from(&res.knob);
        self.bars.clone_from(&res.bars);
        self.scroll.clone_from(&res.scroll);
        self.caret = res.caret;
        self.focused_link = res.focused_link;
        self.selection = res.selection;
        self.sel_handles = res.sel_handles;
        self.variant = res.variant;
        self.look.take(res);
    }

    /// What the next run compares against, after a run that walked only
    /// a part: the short lists, and the copy of the look where the
    /// resolve says it may have changed.
    ///
    /// Needed so a frame that changes one box does not copy a page's
    /// tables: `remember` writes about 180 bytes a node.
    ///
    /// The rects, the motion, the anim ownership, the state bits and the
    /// scroll offsets were brought up to date where `patch` compared
    /// them; the theme is the one kept (`run` takes the full road when
    /// it differs).
    fn remember_part(&mut self, res: &Resolved, changes: &ResolveChanges) {
        self.seen_serial = changes.serial;
        self.anim_owned_props.clone_from(&res.anim_owned_props);
        self.hiding.clone_from(&res.hiding);
        self.presence.clone_from(&res.presence);
        self.auto.clone_from(&res.auto);
        self.knob.clone_from(&res.knob);
        self.bars.clone_from(&res.bars);
        self.caret = res.caret;
        self.focused_link = res.focused_link;
        self.selection = res.selection;
        self.sel_handles = res.sel_handles;
        self.look.follow(res, changes);
    }
}

/// The four corner radii after the file-order walk (static props, then
/// `when` overrides): the uniform key writes all four, a per-corner key
/// writes its one, later wins. Values follow `$refs` through the theme.
///
/// `uniform`: the node's `corner_radius=`, from wherever it has it. One from a
/// theme's line for its kind (`theme { Button corner_radius=6 }`) comes before
/// every word of the node's own.
fn corner_set(page: &Page, res: &Resolved, id: NodeId, uniform: Epx) -> [Epx; 4] {
    let node = &page.nodes[id];
    let of_kind: Epx = if uniform > Epx::ZERO { page.kind_default(node.themed_kind(), PropKey::CornerRadius, res.variant).and_then(|value| crate::runtime::shown_for_key(page, res.variant, value, PropKey::CornerRadius).as_len()).unwrap_or(Epx::ZERO) } else { Epx::ZERO };
    let mut c: [Epx; 4] = [of_kind; 4];
    let apply = |c: &mut [Epx; 4], key: PropKey, value: Value| {
        // The key first: most of a node's properties are no corner, and
        // those are not looked up in the theme.
        let corners: &mut [Epx] = match key {
            PropKey::CornerRadius => &mut c[..],
            PropKey::CornerRadiusTopLeft => &mut c[0..1],
            PropKey::CornerRadiusTopRight => &mut c[1..2],
            PropKey::CornerRadiusBottomRight => &mut c[2..3],
            PropKey::CornerRadiusBottomLeft => &mut c[3..4],
            _ => return,
        };
        let Some(v): Option<Epx> = crate::runtime::shown_for_key(page, res.variant, value, key).as_len() else { return };
        corners.fill(v);
    };
    for p in &page.props[node.props.0 as usize..(node.props.0 + node.props.1) as usize] {
        apply(&mut c, p.key, p.value);
    }
    for (nid, p) in &res.overrides {
        if *nid == id {
            apply(&mut c, p.key, p.value);
        }
    }
    c.map(|corner| res.zoomed(id, corner))
}

/// The text a `clip_text=path` Label shows when `path` is wider than
/// `room`: folders dropped from its middle, its first folder and its file
/// name kept (`FanRust/…/ui/effect_select.gogo`), then its first folder
/// dropped too (`…/effect_select.gogo`), then the file name alone.
///
/// Needed so a cut path still names its file: cut at its end, a long
/// path loses its file name first. Both renderers ask it, at the width
/// they measure letters at.
///
/// Gotcha: a file name wider than `room` on its own is shown whole and
/// cut at the box's edge, as `clip_text=end` cuts.
///
/// `width_of` measures a text as the Label draws it. `out` is the
/// caller's buffer for a shortened text, kept between frames so a frame
/// allocates nothing once it has grown.
///
/// Returns `path` itself when it fits or names no folder, else a part of
/// it or `out`.
pub fn cut_path<'t>(path: &'t str, room: f32, mut width_of: impl FnMut(&str) -> f32, out: &'t mut String) -> &'t str {
    let is_break = |ch: char| ch == '/' || ch == '\\';
    if width_of(path) <= room {
        return path;
    }
    let (Some(first_end), Some(last_break)) = (path.find(is_break), path.rfind(is_break)) else { return path };
    let file: &'t str = &path[last_break + 1..];
    if file.is_empty() {
        return path;
    }
    // The fewest folders dropped first: the text from each later break
    // on, its break kept, follows the first folder and a `…`.
    let mut has_fit: bool = false;
    for (at, _) in path[first_end + 1..].match_indices(is_break) {
        out.clear();
        out.push_str(&path[..=first_end]);
        out.push('…');
        out.push_str(&path[first_end + 1 + at..]);
        if width_of(out) <= room {
            has_fit = true;
            break;
        }
    }
    if !has_fit {
        out.clear();
        out.push('…');
        out.push_str(&path[last_break..]);
        if width_of(out) > room {
            return file;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::KeptFrame;
    use crate::compile::compile;
    use crate::layout::FixedAdvance;
    use crate::runtime::{HELD, Runtime, resolve};

    /// A stroke is a whole number of pixels thick, a pixel at least, and
    /// none when it has no thickness; an area's edges snap each from its
    /// own place, so two boxes that share an edge in epx share it in
    /// pixels.
    ///
    /// Red when a stroke keeps a fraction (1.5 pixels at 1.5 pixels an
    /// epx), a thin one vanishes, or an area's far edge is worked out from
    /// its near one.
    #[test]
    fn a_stroke_is_whole_pixels_and_areas_share_their_edges() {
        assert_eq!([stroke_px(Epx(1.0), 1.5), stroke_px(Epx(1.0), 1.25), stroke_px(Epx(1.0), 2.625), stroke_px(Epx(0.2), 1.5), stroke_px(Epx::ZERO, 1.5)], [2.0, 1.0, 3.0, 1.0, 0.0]);
        let (left, right): ([f32; 4], [f32; 4]) = (area_px_box(&RectEpx::new(11.0, 0.0, 21.0, 4.0), 1.5), area_px_box(&RectEpx::new(32.0, 0.0, 9.0, 4.0), 1.5));
        assert_eq!(left[0] + left[2], right[0], "the left box ends where the right one starts: {left:?} {right:?}");
    }

    /// A path too long for its box drops folders from its middle, as few
    /// as its room needs, then its first folder, then the `…`; its file
    /// name stays whole. Both breaks count, `/` and `\`.
    ///
    /// Red when a cut path loses its file name, drops more folders than
    /// its room needs, or a path that fits is shortened.
    /// A picture as large as its box ends on the box's own pixels, wherever the
    /// box is and at every scaling: it leaves no gap to the box beside it. One of
    /// another shape stays inside its box, in its middle, on whole pixels.
    ///
    /// Red when a picture is fitted into its box's rounded rectangle: at 1.6 a
    /// box of 27 by 28 is 44 by 45 pixels, and the picture 43 wide.
    #[test]
    fn a_picture_that_fills_its_box_reaches_the_boxs_pixels() {
        for px_per_epx in [1.0f32, 1.1, 1.25, 1.375, 1.5, 1.6, 1.7, 1.75, 1.8, 2.0, 2.625] {
            for at in 0..200 {
                let (x, y): (f32, f32) = (at as f32 * 1.37, at as f32 * 0.61);
                let rect = RectEpx::new(x, y, 27.0, 28.0);
                let pixels: [f32; 4] = area_px_box(&rect, px_per_epx);
                for fit in [Fit::Contain, Fit::Distort] {
                    assert_eq!(fit.place_px(&rect, [27.0, 28.0], px_per_epx).0, pixels, "{fit:?} at {x}, {y}, {px_per_epx}");
                }
                assert_eq!(Fit::Contain.place_px(&rect, [54.0, 56.0], px_per_epx).0, pixels, "a picture twice as large");
                let [px, py, pw, ph] = Fit::Contain.place_px(&rect, [10.0, 28.0], px_per_epx).0;
                assert!(px.fract() == 0.0 && pw.fract() == 0.0 && (py, ph) == (pixels[1], pixels[3]));
                let (before, after): (f32, f32) = (px - pixels[0], pixels[0] + pixels[2] - px - pw);
                assert!(before > 0.0 && after > 0.0 && (before - after).abs() <= 2.0, "in the middle: {before} {after}");
            }
        }
    }

    #[test]
    fn a_cut_path_keeps_its_file_name() {
        let width = |text: &str| text.chars().count() as f32;
        let path: &str = "FanRust/crates/app/ui/effect_select.gogo";
        let mut out: String = String::new();
        let mut cut = |room: f32| cut_path(path, room, width, &mut out).to_string();
        assert_eq!(cut(40.0), path, "it fits");
        assert_eq!(cut(39.0), "FanRust/…/app/ui/effect_select.gogo");
        assert_eq!(cut(34.0), "FanRust/…/ui/effect_select.gogo");
        assert_eq!(cut(30.0), "FanRust/…/effect_select.gogo");
        assert_eq!(cut(27.0), "…/effect_select.gogo");
        assert_eq!(cut(19.0), "effect_select.gogo");
        assert_eq!(cut(5.0), "effect_select.gogo", "the box's edge cuts the rest");
        let mut out: String = String::new();
        assert_eq!(cut_path("D:\\repos\\GitHub\\a.txt", 12.0, width, &mut out), "D:\\…\\a.txt");
        assert_eq!(cut_path("readme.md", 3.0, width, &mut out), "readme.md", "no folder to drop");
        assert_eq!(cut_path("docs/old/", 3.0, width, &mut out), "docs/old/", "no file name to keep");
    }

    /// A quad drawn half as large about a corner: its place, its size, its
    /// corner and its border all halve, its color stays.
    #[test]
    fn a_command_scaled_about_a_point() {
        let quad: Draw = Draw::Quad { rect: RectEpx::new(30.0, 50.0, 40.0, 20.0), color: Color_Straight_Srgb_4xU8_RGBA([1, 2, 3, 4]), corner: Epx(8.0), border: Epx(2.0), border_color: Color_Straight_Srgb_4xU8_RGBA([5, 6, 7, 8]) };
        let Draw::Quad { rect, color, corner, border, .. } = quad.scaled_about(PointEpx::new(10.0, 10.0), 0.5) else { panic!("a quad stays a quad") };
        assert_eq!((rect, color.0, corner, border), (RectEpx::new(20.0, 30.0, 20.0, 10.0), [1, 2, 3, 4], Epx(4.0), Epx(1.0)));
    }

    #[test]
    fn paint_order_states_and_hit() {
        let src = "View v {\n Rectangle bg color=charcoal, width=fill, height=fill\n Panel bar background=#222222FF, valign=top, height=56, padding=8 {\n  Row r spacing=8 {\n   Button clear text=\"Clear\", width=96, on:activate=clear { when held background=alpha(white, 0.5) }\n   Label title text=\"FanRust\"\n  }\n }\n}\n";
        let c = compile(src, &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let mut rt = Runtime::new(&c.page);
        let f = KeptFrame::fresh(&c.page, resolve(&c.page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
        let list = draw(&c.page, f.frame());
        // bg, bar plate, button plate, button text, label text.
        assert_eq!(list.len(), 5, "{list:#?}");
        assert!(matches!(list[2], Draw::Quad { color, .. } if color == DEFAULT_BUTTON_BACKGROUND));
        let clear = c.page.find("clear").unwrap();
        assert_eq!(hit(&c.page, f.frame(), PointEpx::new(20.0, 20.0), false), Some(clear));
        assert_eq!(hit(&c.page, f.frame(), PointEpx::new(200.0, 400.0), false), None);
        rt.set_state(clear, HELD, true);
        let f = KeptFrame::fresh(&c.page, resolve(&c.page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
        let list = draw(&c.page, f.frame());
        assert!(matches!(list[2], Draw::Quad { color, .. } if color == Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 128])), "{:?}", list[2]);
    }

    /// PR3 + PR8: the file's start states draw — a selected Radio shows
    /// the accent dot, a selected Toggle the accent pill, a disabled
    /// Button dims — and native marks draw no plate.
    #[test]
    fn start_states_and_native_marks() {
        let src = "View v {\n Column c {\n  choice size value=medium { Radio small text=\"Small\"; Radio medium text=\"Medium\" }\n  Toggle mute text=\"Mute\", selected=true\n  Check save text=\"Save\"\n  Button undo text=\"Undo\", disabled=true\n }\n}\n";
        let c = compile(src, &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let medium = c.page.find("medium").unwrap();
        let small = c.page.find("small").unwrap();
        assert!(rt.has(medium, crate::runtime::SELECTED));
        assert!(!rt.has(small, crate::runtime::SELECTED));
        assert!(rt.has(c.page.find("mute").unwrap(), crate::runtime::SELECTED));
        assert!(rt.has(c.page.find("undo").unwrap(), crate::runtime::DISABLED));
        let f = KeptFrame::fresh(&c.page, resolve(&c.page, &rt), RectEpx::new(0.0, 0.0, 400.0, 800.0), &FixedAdvance);
        let list = draw(&c.page, f.frame());
        let accent = palette_color("accent").unwrap();
        // small: ring + text; medium: ring + dot + text; mute: pill + knob + text; save: box + text; undo: plate + text.
        let circles = list.iter().filter(|d| matches!(d, Draw::Circle { .. })).count();
        assert_eq!(circles, 4, "{list:#?}");
        assert!(list.iter().any(|d| matches!(d, Draw::Circle { color, .. } if *color == accent)), "the medium dot");
        assert!(list.iter().any(|d| matches!(d, Draw::Quad { color, corner, .. } if *color == accent && *corner == TOGGLE_PILL.h / 2.0)), "the on pill");
        assert!(!list.iter().any(|d| matches!(d, Draw::Quad { color, .. } if *color == DEFAULT_BUTTON_BACKGROUND)), "no plate under a mark; the undo plate is dimmed");
        assert!(list.iter().any(|d| matches!(d, Draw::Text { color, .. } if color.0[3] == (255.0 * DISABLED_OPACITY) as u8 + 1 || color.0[3] == (255.0 * DISABLED_OPACITY).round() as u8)), "undo text dimmed: {list:#?}");
    }

    /// A Gradient's `corner_radius` rides its draw (Q9): the renderer
    /// masks the ramp to the rounded rect — half the box makes the disc the
    /// brush-options preview ball needs. Without the key the corner is 0,
    /// the square.
    #[test]
    fn a_gradient_carries_its_corner_radius() {
        let src = "View v { Gradient g width=100, height=100, fill=radial, corner_radius=50, stops=[#FFFFFFFF, #FFFFFF00]; Gradient h width=100, height=100, stops=[#FF0000FF, #0000FFFF] }";
        let c = crate::compile(src, &|_| None);
        assert!(!crate::has_errors(&c.diags), "{:#?}", c.diags);
        let page = c.page;
        let rt = crate::runtime::Runtime::new(&page);
        let f = KeptFrame::fresh(&page, crate::runtime::resolve(&page, &rt), RectEpx::new(0.0, 0.0, 200.0, 200.0), &crate::layout::FixedAdvance);
        let list = draw(&page, f.frame());
        let corners: Vec<Epx> = list.iter().filter_map(|d| if let Draw::Gradient { corner, .. } = d { Some(*corner) } else { None }).collect();
        assert_eq!(corners, vec![Epx(50.0), Epx(0.0)], "{list:?}");
    }

    /// A Circle in a non-square box draws a CENTERED DISC — the bounding
    /// square is min(width, height), centered both axes (shipped
    /// semantics, gogo_circle.gd `_draw`: radius = min(size)/2 around
    /// size/2) — never a pill stretched to the box.
    #[test]
    fn circle_in_a_non_square_box_is_a_centered_disc() {
        let src = "View v { Circle c width=100, height=40, color=#FF0000FF, halign=left, valign=top }";
        let c = compile(src, &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let rt = Runtime::new(&c.page);
        let f = KeptFrame::fresh(&c.page, resolve(&c.page, &rt), RectEpx::new(0.0, 0.0, 200.0, 200.0), &FixedAdvance);
        let rects = f.rects();
        let own = rects[c.page.find("c").unwrap().index()];
        assert_eq!((own.w, own.h), (Epx(100.0), Epx(40.0)), "{own:?}");
        let list = draw(&c.page, f.frame());
        let disc = list.iter().find_map(|d| if let Draw::Circle { rect, .. } = d { Some(*rect) } else { None }).unwrap();
        assert_eq!((disc.w, disc.h), (own.h, own.h), "{list:#?}");
        assert_eq!(disc.x, own.x + (own.w - own.h) / 2.0);
        assert_eq!(disc.y, own.y);
    }
}
