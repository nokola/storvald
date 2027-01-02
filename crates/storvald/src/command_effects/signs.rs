//! Puts the signs of an effect into its Surface: letters in the font of code, and
//! shapes for the signs that font has not.
//!
//! Needed because another font's shapes are as wide and as high as that font
//! likes, and a PC may have none: the blocks of a wall would not meet.

use turbodot::gogo::{ClipText, Color_Straight_Srgb_4xU8_RGBA, Draw, NO_KEY, RectEpx, Side, StrId, SurfaceCommands, TextAlign};
use turbodot::prelude::Epx;

use super::WIDTH;
use crate::terminal_signs;

const FONT: &str = "res://assets/Roboto Mono Regular.ttf";

/// How wide the place of a letter of `FONT` is, for its size.
const LETTER_WIDTH: f64 = 0.6;

/// How high a block is, for its size. At the size of three rows, each of them 8
/// high, one block ends where the next one starts.
const BLOCK_HEIGHT: f64 = 8.0 / 9.0;

/// How far over the foot of a letter the middle of a shape is, for its size: in
/// the middle of a capital.
const MIDDLE: f64 = 0.36;

/// Where the signs of an effect go.
pub struct Signs<'o, 'p> {
    out: &'o mut SurfaceCommands<'p>,
    font: StrId,
    color: [u8; 3],
    /// How much larger than designed the Surface shows.
    zoom: f64,
    /// How long the command beside the effect has run.
    pub(super) command_ran_sec: f64,
}

impl<'o, 'p> Signs<'o, 'p> {
    pub fn new(out: &'o mut SurfaceCommands<'p>, color: [u8; 3], command_ran_sec: f64) -> Signs<'o, 'p> {
        let font: StrId = out.text(FONT);
        let zoom: f64 = f64::from(out.zoom());
        Signs { out, font, color, zoom, command_ran_sec }
    }

    /// Puts `sign` with its middle at `x` and its foot at `foot`. `light`: 0
    /// shows nothing, 1 all of the color. `size`: of the font.
    ///
    /// WARNING: each size of a letter is drawn once and kept by the GPU. Round a
    /// size that changes with the time. A shape has no such cost.
    pub fn put(&mut self, sign: char, x: f64, foot: f64, light: f64, size: f64) {
        let color: Color_Straight_Srgb_4xU8_RGBA = self.color_at(light);
        let is_in_box: bool = x > -size && x < WIDTH + size;
        if color.0[3] == 0 || sign == ' ' || !is_in_box {
            return;
        }
        let middle: f64 = foot - size * MIDDLE;
        if terminal_signs::is_drawn(sign) {
            let place: RectEpx = self.around(x, middle, size * LETTER_WIDTH, size * BLOCK_HEIGHT);
            terminal_signs::draw(sign, place, color, self.out);
        } else if !self.put_shape(sign, x, middle, size, color) {
            // The box of a line of letters, whose foot is this far under its
            // middle.
            const FOOT_UNDER_MIDDLE: f64 = 0.3885;
            let rect: RectEpx = self.around(x, foot - size * FOOT_UNDER_MIDDLE, size * 2.0, size * 2.0);
            let text: StrId = self.out.text(sign.encode_utf8(&mut [0; 4]));
            self.out.draw(Draw::Text { rect, text, key: NO_KEY, font_size: Epx((size * self.zoom) as f32), color, halign: TextAlign::Center, valign: TextAlign::Center, wrap: false, font: self.font, clip: ClipText::NoClip });
        }
    }

    /// A thin line across the whole box at `y`.
    pub fn line(&mut self, y: f64, light: f64) {
        let rect: RectEpx = self.around(WIDTH / 2.0, y, WIDTH, 2.0);
        let color: Color_Straight_Srgb_4xU8_RGBA = self.color_at(light);
        self.out.draw(Draw::Line { rect, color, side: Side::Top });
    }

    /// A filled box. `x` and `y`: its top left corner.
    pub fn bar(&mut self, x: f64, y: f64, width: f64, height: f64, light: f64) {
        let (rect, color) = (self.around(x + width / 2.0, y + height / 2.0, width, height), self.color_at(light));
        self.fill(rect, color);
    }

    /// Draws the shape `sign` around `x` and `middle`, as large as in a font for
    /// code.
    ///
    /// Returns false for a sign that is no shape.
    fn put_shape(&mut self, sign: char, x: f64, middle: f64, size: f64, color: Color_Straight_Srgb_4xU8_RGBA) -> bool {
        let none: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT;
        let thin: Epx = Epx(self.zoom as f32);
        let round = self.around(x, middle, size * 0.62, size * 0.62);
        match sign {
            '\u{25CF}' => self.out.draw(Draw::Circle { rect: round, color, border: Epx::ZERO, border_color: none }),
            '\u{25CB}' => self.out.draw(Draw::Circle { rect: round, color: none, border: thin, border_color: color }),
            '\u{25C9}' => {
                self.out.draw(Draw::Circle { rect: round, color: none, border: thin, border_color: color });
                let inside: RectEpx = self.around(x, middle, size * 0.3, size * 0.3);
                self.out.draw(Draw::Circle { rect: inside, color, border: Epx::ZERO, border_color: none });
            }
            // The lower half of a ring.
            '\u{25E1}' => {
                let rect: RectEpx = self.around(x, middle - size * 0.25, size * 0.75, size * 0.75);
                self.out.draw(Draw::Arc { rect, color, from: 90.0, sweep: 180.0, thickness: thin, dash: (0.0, 0.0, 0.0) });
            }
            '\u{25A0}' => self.fill(self.around(x, middle, size * 0.62, size * 0.62), color),
            '\u{25AA}' => self.fill(self.around(x, middle, size * 0.38, size * 0.38), color),
            '\u{25AB}' => self.outline(self.around(x, middle, size * 0.45, size * 0.45), thin, color),
            '\u{25AE}' => self.fill(self.around(x, middle, size * 0.45, size * 0.72), color),
            '\u{25AF}' => self.outline(self.around(x, middle, size * 0.45, size * 0.72), thin, color),
            '\u{25C6}' => self.turned_square(x, middle, size * 0.44, color),
            '\u{25B2}' | '\u{25BC}' => {
                // One half of a square that stands on its corner.
                let (side, half): (f64, f64) = (size * 0.44, size * 0.44 * std::f64::consts::FRAC_1_SQRT_2);
                let (center, clip): (f64, f64) = if sign == '\u{25B2}' { (middle + half / 2.0, middle) } else { (middle - half / 2.0, middle) };
                self.out.draw(Draw::ClipPush(self.around(x, clip, half * 2.0, half)));
                self.turned_square(x, center, side, color);
                self.out.draw(Draw::ClipPop);
            }
            _ => return false,
        }
        true
    }

    /// A square that stands on its corner, `side` long at each side.
    fn turned_square(&mut self, x: f64, middle: f64, side: f64, color: Color_Straight_Srgb_4xU8_RGBA) {
        let rect: RectEpx = self.around(x, middle, side, side);
        self.out.draw(Draw::RotatePush { angle: 45.0, cx: rect.x + rect.w / 2.0, cy: rect.y + rect.h / 2.0 });
        self.fill(rect, color);
        self.out.draw(Draw::RotatePop);
    }

    fn fill(&mut self, rect: RectEpx, color: Color_Straight_Srgb_4xU8_RGBA) {
        self.out.draw(Draw::Quad { rect, color, corner: Epx::ZERO, border: Epx::ZERO, border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT });
    }

    fn outline(&mut self, rect: RectEpx, border: Epx, border_color: Color_Straight_Srgb_4xU8_RGBA) {
        self.out.draw(Draw::Quad { rect, color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT, corner: Epx::ZERO, border, border_color });
    }

    /// The box `width` x `height` around a place of the effect, at the Surface's
    /// zoom.
    fn around(&self, x: f64, middle: f64, width: f64, height: f64) -> RectEpx {
        let shown = |length: f64| (length * self.zoom) as f32;
        RectEpx::new(shown(x - width / 2.0), shown(middle - height / 2.0), shown(width), shown(height))
    }

    /// The color with an alpha that shows `light`, and more than that of a dim
    /// sign.
    ///
    /// Needed because the effects were made for letters that are nearly white:
    /// in a darker color their dimmest dots are lost on a dark page.
    fn color_at(&self, light: f64) -> Color_Straight_Srgb_4xU8_RGBA {
        let [red, green, blue]: [u8; 3] = self.color;
        Color_Straight_Srgb_4xU8_RGBA([red, green, blue, (light.clamp(0.0, 1.0).powf(0.75) * 255.0) as u8])
    }
}
