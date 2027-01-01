//! The two kinds of texture that cross this crate's API, each under its
//! own type.
//!
//! Needed because a `wgpu::Texture` does not say what its texels hold. The
//! UI reads a host's picture as sRGB-encoded with STRAIGHT alpha, and it
//! writes its own offscreen tile sRGB-encoded and PREMULTIPLIED. Mixed up,
//! every half-transparent edge comes out too dark or too bright, and
//! nothing fails. With one type per kind the mix-up does not compile.
//!
//! The names follow `gogo-ui`'s `Color_Straight_Srgb_4xU8_RGBA`:
//! `Tex_<role>_<alpha>_<color space>_<channels x type>_<channel map>`, and
//! the wrapped texture is the field named by the channel map (`.RGBA`).
//! Reading that field is the one way out of the type, so a host can find
//! (and forbid, with a source scan) every place a texture leaves its
//! domain.

#![allow(non_camel_case_types, non_snake_case)]

/// Whether a texture handed over holds other pixels than at the last call that
/// handed it over (`UiRenderer::set_external_image`).
///
/// Needed because only the code that draws into a texture knows: the renderer
/// repaints the parts of the screen that changed, and the texture's handle stays
/// the same.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Pixels {
    /// It was drawn into, or may have been: what shows it is painted anew.
    Changed,
    /// Nothing was drawn into it: what shows it is left as it is.
    ///
    /// WARNING: said of a texture that was drawn into, the screen keeps
    /// showing the old pixels.
    Same,
}

/// A texture the host owns, for the UI to show as an Image: 8 bits per
/// channel, RGBA, color sRGB-ENCODED, alpha STRAIGHT (not premultiplied).
/// The same texels a decoded PNG holds.
///
/// Borrowed, not owned: the host keeps its texture and wraps it for the
/// call (`UiRenderer::set_external_image` keeps its own handle to it).
#[derive(Clone, Copy, Debug)]
pub struct Tex_Image_Straight_Srgb_4xU8_RGBA<'a> {
    pub RGBA: &'a wgpu::Texture,
}

impl<'a> Tex_Image_Straight_Srgb_4xU8_RGBA<'a> {
    /// Wraps `RGBA`. The caller is the one who knows what its texels
    /// hold: wrapping it says they are sRGB-encoded with straight alpha.
    ///
    /// WARNING: the texture's format must hand the texels to the shader
    /// as written (`Rgba8Unorm`). An `*Srgb` format decodes them on the
    /// way and the picture shows too dark; a debug build stops on it.
    pub fn new(RGBA: &'a wgpu::Texture) -> Tex_Image_Straight_Srgb_4xU8_RGBA<'a> {
        debug_assert!(!RGBA.format().has_srgb_suffix(), "a Tex_Image_Straight_Srgb_4xU8_RGBA's format must not decode sRGB: {:?}", RGBA.format());
        Tex_Image_Straight_Srgb_4xU8_RGBA { RGBA }
    }

    /// One rectangle of this texture, `[left, top, width, height]` in its
    /// pixels, as a file's `window=` spells it.
    ///
    /// Needed for many small pictures in one texture (thumbnails a host
    /// draws in one pass, a sprite sheet): each Surface shows its own
    /// rectangle, and nothing is copied out.
    ///
    /// Gotcha: a smoothed picture drawn bigger or between pixels reads one
    /// pixel past its rectangle's edge. Leave a gap between rectangles, or
    /// repeat each one's edge pixels into it.
    ///
    /// WARNING: panics when the rectangle is empty or reaches past the
    /// texture.
    pub fn slice(self, rect: [u32; 4]) -> Tex_ImageSlice_Straight_Srgb_4xU8_RGBA<'a> {
        let [left, top, width, height] = rect;
        let size: (u32, u32) = (self.RGBA.width(), self.RGBA.height());
        assert!(width > 0 && height > 0 && left.saturating_add(width) <= size.0 && top.saturating_add(height) <= size.1, "slice: [{left}, {top}, {width}, {height}] is not a rectangle inside the texture's {} x {} pixels", size.0, size.1);
        Tex_ImageSlice_Straight_Srgb_4xU8_RGBA { RGBA: self.RGBA, window: Some(rect) }
    }
}

/// A host's picture texture, or one rectangle of it, for the UI to show
/// in one box: what `Tex_Image_Straight_Srgb_4xU8_RGBA::slice` makes, and
/// what a whole texture turns into (`From`).
///
/// The texels are the whole texture's kind: sRGB-ENCODED, alpha STRAIGHT.
#[derive(Clone, Copy, Debug)]
pub struct Tex_ImageSlice_Straight_Srgb_4xU8_RGBA<'a> {
    pub RGBA: &'a wgpu::Texture,
    window: Option<[u32; 4]>,
}

impl Tex_ImageSlice_Straight_Srgb_4xU8_RGBA<'_> {
    /// The rectangle shown, `[left, top, width, height]` in the texture's
    /// pixels. `None` for a whole texture.
    pub fn window(&self) -> Option<[u32; 4]> {
        self.window
    }
}

impl<'a> From<Tex_Image_Straight_Srgb_4xU8_RGBA<'a>> for Tex_ImageSlice_Straight_Srgb_4xU8_RGBA<'a> {
    /// The whole texture.
    fn from(texture: Tex_Image_Straight_Srgb_4xU8_RGBA<'a>) -> Tex_ImageSlice_Straight_Srgb_4xU8_RGBA<'a> {
        Tex_ImageSlice_Straight_Srgb_4xU8_RGBA { RGBA: texture.RGBA, window: None }
    }
}

/// The texture `UiRenderer::render_to_texture` makes: 8 bits per channel,
/// RGBA, color sRGB-ENCODED and PREMULTIPLIED by alpha, drawn over a
/// transparent clear.
///
/// Not a picture to show through `Tex_Image_Straight_Srgb_4xU8_RGBA`: read
/// as straight alpha, every half-transparent edge darkens twice. The
/// host's own blit has to un-premultiply first, or blend it as
/// premultiplied.
#[derive(Clone, Debug, PartialEq)]
pub struct Tex_Tile_Premul_Srgb_4xU8_RGBA {
    pub RGBA: wgpu::Texture,
}

impl Tex_Tile_Premul_Srgb_4xU8_RGBA {
    /// Wraps `RGBA`: the caller says its texels are sRGB-encoded and
    /// premultiplied. The renderer wraps what it drew; a host has no need
    /// to.
    pub fn new(RGBA: wgpu::Texture) -> Tex_Tile_Premul_Srgb_4xU8_RGBA {
        Tex_Tile_Premul_Srgb_4xU8_RGBA { RGBA }
    }

    /// The width in pixels.
    pub fn width(&self) -> u32 {
        self.RGBA.width()
    }

    /// The height in pixels.
    pub fn height(&self) -> u32 {
        self.RGBA.height()
    }
}
