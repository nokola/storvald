//! A picture in pixels, and its PNG file.

#[cfg(feature = "gpu")]
use std::fs::File;
#[cfg(feature = "gpu")]
use std::io::{BufWriter, Write};
#[cfg(feature = "gpu")]
use std::path::Path;

/// 8-bit sRGB pixels: straight alpha, 4 bytes per pixel, RGBA, row by row
/// from the top. The same bytes a decoded PNG holds.
///
/// Needed because a plain `Vec<u8>` does not say whether its colors are
/// multiplied by alpha. The renderer's tile is, a PNG is not, and a mix-up
/// darkens every half-transparent edge with nothing failing.
#[allow(non_camel_case_types, non_snake_case)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Buf_Straight_Srgb_4xU8_RGBA {
    pub Bytes: Box<[u8]>,
}

/// A picture in pixels: a page as it was drawn (`Gpu::draw_program`), or one
/// a person pasted (`Page::picture_pasted`).
///
/// Needed so a test or an AI agent sees what a page looks like without a
/// window on the user's desktop: `at` reads one pixel, `save_png` writes a
/// file to look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Buf_Straight_Srgb_4xU8_RGBA,
}

impl Picture {
    /// The pixel at (`x`, `y`) from the top left, as [red, green, blue,
    /// alpha].
    ///
    /// WARNING: panics for a point outside the picture.
    pub fn at(&self, x: u32, y: u32) -> [u8; 4] {
        assert!(x < self.width && y < self.height, "({x}, {y}) is outside a picture of {} x {}", self.width, self.height);
        let i: usize = ((y * self.width + x) * 4) as usize;
        let b: &[u8] = &self.pixels.Bytes;
        [b[i], b[i + 1], b[i + 2], b[i + 3]]
    }

    /// It, made smaller to `longest` pixels on its longer side, its shape
    /// kept. One that fits stays as it is.
    ///
    /// WARNING: a screenshot of a large screen takes tens of milliseconds:
    /// call it on a thread.
    #[cfg(feature = "gpu")]
    pub fn shrunk_to(self, longest: u32) -> Picture {
        let long: u32 = self.width.max(self.height);
        if long <= longest {
            return self;
        }
        let side = |side: u32| ((side as f32 * longest as f32 / long as f32).round() as u32).max(1);
        let (width, height): (u32, u32) = (side(self.width), side(self.height));
        let whole = image::RgbaImage::from_raw(self.width, self.height, self.pixels.Bytes.into_vec()).expect("a picture has four bytes a pixel");
        let small: Vec<u8> = image::imageops::resize(&whole, width, height, image::imageops::FilterType::Triangle).into_raw();
        Picture { width, height, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: small.into_boxed_slice() } }
    }

    /// The bytes of the picture as a PNG file.
    ///
    /// WARNING: as `shrunk_to`.
    #[cfg(feature = "gpu")]
    pub fn png(&self) -> Vec<u8> {
        let mut bytes: Vec<u8> = Vec::new();
        self.write_png(&mut bytes).expect("a list of bytes takes them all");
        bytes
    }

    /// The picture over a background of `color` (red, green, blue): nothing
    /// shows through it any more.
    pub fn over(mut self, color: [u8; 3]) -> Picture {
        for pixel in self.pixels.Bytes.as_chunks_mut::<4>().0 {
            let alpha: u32 = u32::from(pixel[3]);
            for (part, behind) in pixel.iter_mut().zip(color) {
                *part = ((u32::from(*part) * alpha + u32::from(behind) * (255 - alpha) + 127) / 255) as u8;
            }
            pixel[3] = 255;
        }
        self
    }

    /// Writes the picture as a PNG file, making the folders above it.
    ///
    /// Returns why the file could not be written.
    #[cfg(feature = "gpu")]
    pub fn save_png(&self, path: &Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let file: File = File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
        self.write_png(BufWriter::new(file)).map_err(|e| format!("{}: {e}", path.display()))
    }

    #[cfg(feature = "gpu")]
    fn write_png(&self, to: impl Write) -> Result<(), png::EncodingError> {
        let mut encoder = png::Encoder::new(to, self.width, self.height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header()?;
        writer.write_image_data(&self.pixels.Bytes)?;
        writer.finish()
    }
}

#[cfg(all(test, feature = "gpu"))]
mod tests {
    use super::*;

    fn picture(width: u32, height: u32, pixel: [u8; 4]) -> Picture {
        Picture { width, height, pixels: Buf_Straight_Srgb_4xU8_RGBA { Bytes: pixel.repeat((width * height) as usize).into_boxed_slice() } }
    }

    /// A picture made smaller keeps its shape and its color; one that fits
    /// keeps its pixels.
    #[test]
    fn a_picture_is_made_smaller_to_its_longer_side() {
        let red: [u8; 4] = [200, 20, 20, 255];
        let small: Picture = picture(400, 100, red).shrunk_to(100);
        assert_eq!((small.width, small.height, small.at(50, 12)), (100, 25, red));
        let tall: Picture = picture(1, 500, red).shrunk_to(100);
        assert_eq!((tall.width, tall.height), (1, 100), "never no pixel wide");
        assert_eq!(picture(100, 40, red).shrunk_to(100), picture(100, 40, red));
    }

    #[test]
    fn its_png_holds_the_same_pixels() {
        let whole: Picture = picture(3, 2, [200, 20, 20, 128]);
        let read: image::RgbaImage = image::load_from_memory(&whole.png()).expect("a PNG").to_rgba8();
        assert_eq!((read.dimensions(), read.as_raw().as_slice()), ((3, 2), &*whole.pixels.Bytes));
    }
}
