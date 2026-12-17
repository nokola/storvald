//! An app's icons, drawn from one picture and one color
//! (`[package.metadata.turbodot.icon]`): Android's four pictures, the
//! Windows program's `.ico`, and a homepage's pictures.
//!
//! Needed so an app makes no icon picture by hand: each one comes from the
//! one drawing, so all of them match.
//!
//! Mechanism: the app's picture is nested in an SVG this file writes
//! (`placed`), on a plate of the app's color with rounded corners for the
//! whole icon, alone for Android's front layer. resvg draws that SVG at
//! each size. A homepage gets the plated SVG itself as its `icon.svg`.

use std::path::{Path, PathBuf};

use resvg::tiny_skia::{Color, Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};

use crate::facts::AppIcon;

/// SVG's namespace: the one an `<svg>` element is in.
const SVG_NAMESPACE: &str = "http://www.w3.org/2000/svg";

/// Side of the square the whole icon is written in (its `viewBox`).
const ICON_SIDE: f32 = 100.0;

/// A plate's corner radius, in the icon's units.
const PLATE_CORNER: f32 = 22.0;

/// Side of the picture's box in the middle of the plate, in the icon's
/// units: 10 of air on each side.
const PICTURE_SIDE: f32 = 80.0;

/// Sizes in a Windows program's `.ico`: Windows picks the one closest to
/// what it shows, per screen scale (16 in a list at 100 %, 24 at 150 %,
/// 256 for Explorer's largest view).
///
/// Needed because Windows shrinks the next larger picture for a size the
/// file lacks, and a shrunk picture blurs.
const WINDOWS_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// Sizes in a homepage's `favicon.ico`: a browser tab at 100 % and 200 %,
/// and Windows' shortcut to a page.
const FAVICON_SIZES: [u32; 3] = [16, 32, 48];

/// Pictures this size and larger go into an `.ico` as PNG; smaller ones as
/// a plain bitmap.
///
/// Needed because Windows reads a plain bitmap with no decoding, and every
/// program that reads `.ico` files takes one; PNG keeps the 256 picture
/// small (a bitmap of it is 256 KB).
const PNG_FROM_SIZE: u32 = 256;

/// Side of Android's whole icon (Android 7), in pixels: 48 dp at 4 pixels
/// a dp. The pictures go in `mipmap-xxxhdpi` (`project::files`), and
/// Android shrinks them for every other screen.
const ANDROID_LEGACY_SIZE: u32 = 192;

/// Side of an adaptive icon's layer (Android 8 and later), in pixels: 108
/// dp at 4 pixels a dp.
const ANDROID_LAYER_SIZE: u32 = 432;

/// Side of an adaptive icon's layer, in its own units: 108, as Android's
/// dp.
const LAYER_SIDE: f32 = 108.0;

/// The middle of a layer a launcher shows, in the layer's units: 72 of
/// 108. A launcher cuts its shape (a circle, a rounded square) out of it.
const LAYER_SHOWN: f32 = 72.0;

/// Size of a homepage's iPhone picture. An iPhone shrinks it for an older
/// phone.
const TOUCH_SIZE: u32 = 180;

/// Size of a homepage's link picture: the one Discord, Slack, X and
/// LinkedIn show full width.
const LINK_WIDTH: u32 = 1200;
const LINK_HEIGHT: u32 = 630;

/// How tall the icon is drawn in the middle of the link picture.
const LINK_ICON_SIZE: u32 = 360;

/// Attributes of the picture's `<svg>` that set its size and place, which
/// the nesting `<svg>` sets instead.
const PLACE_ATTRIBUTES: [&str; 8] = ["x", "y", "width", "height", "viewBox", "preserveAspectRatio", "version", "baseProfile"];

/// The app's picture, read for nesting in another SVG.
#[derive(Debug)]
struct Picture {
    /// Its `<svg>`'s attributes but its size and place, as ` name="value"`
    /// text.
    ///
    /// Needed because a `fill=` or a `style=` there reaches every shape of
    /// the picture.
    attributes: String,
    /// Namespaces it declares besides SVG's, as ` xmlns:name="uri"` text:
    /// an `xlink:href` inside needs its own.
    namespaces: String,
    /// Its own box: its `viewBox`.
    view_box: String,
    /// What its `<svg>` holds, comments left out.
    content: String,
}

/// An app's icon, read and ready to draw at any size.
pub struct Icons {
    background: [u8; 3],
    /// The plated icon as an SVG: a homepage's `icon.svg`, and what every
    /// whole icon is drawn from.
    plated_svg: String,
    plated: Tree,
    /// The picture alone in an adaptive icon's layer: Android's front
    /// layer.
    alone: Tree,
}

/// Android's four pictures of an icon, as PNG files.
pub struct AndroidPictures {
    /// The whole icon, for Android 7.
    pub legacy: Vec<u8>,
    /// The adaptive icon's back layer: the app's color.
    pub background: Vec<u8>,
    /// The adaptive icon's front layer: the picture.
    pub foreground: Vec<u8>,
    /// A themed icon's layer (Android 13 and later): the picture in one
    /// color, which Android tints.
    pub monochrome: Vec<u8>,
}

impl Icons {
    /// Reads the app's picture.
    ///
    /// Returns the icon, or a message naming the picture when it cannot be
    /// read or is no SVG with a box.
    pub fn read(icon: &AppIcon) -> Result<Icons, String> {
        let path: &Path = &icon.picture;
        let text: String = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let picture: Picture = read_picture(&text).map_err(|why| format!("{}: {why}", path.display()))?;
        let plated_svg: String = placed(&picture, ICON_SIDE, PICTURE_SIDE, Some(icon.background));
        let alone_svg: String = placed(&picture, LAYER_SIDE, LAYER_SHOWN * PICTURE_SIDE / ICON_SIDE, None);
        let tree = |svg: &str| Tree::from_str(svg, &Options::default(), &Resolvers::default()).map_err(|e| format!("{}: {e}", path.display()));
        Ok(Icons { plated: tree(&plated_svg)?, alone: tree(&alone_svg)?, background: icon.background, plated_svg })
    }

    /// Returns a Windows program's `.ico`: the plated icon at each of
    /// `WINDOWS_SIZES`.
    pub fn windows_ico(&self) -> Result<Vec<u8>, String> {
        self.ico(&WINDOWS_SIZES)
    }

    /// Returns Android's four pictures, the sizes `mipmap-xxxhdpi` takes.
    pub fn android(&self) -> Result<AndroidPictures, String> {
        let legacy: Pixmap = self.plated_at(ANDROID_LEGACY_SIZE)?;
        let mut background: Pixmap = pixmap(ANDROID_LAYER_SIZE, ANDROID_LAYER_SIZE)?;
        background.fill(self.color());
        let mut foreground: Pixmap = pixmap(ANDROID_LAYER_SIZE, ANDROID_LAYER_SIZE)?;
        draw(&self.alone, &mut foreground, 0, 0, ANDROID_LAYER_SIZE);
        // One color, any color: Android keeps the alpha and tints it.
        let mut monochrome: Pixmap = foreground.clone();
        for pixel in monochrome.data_mut().as_chunks_mut::<4>().0 {
            let alpha: u8 = pixel[3];
            pixel[..3].fill(alpha);
        }
        Ok(AndroidPictures { legacy: png(&legacy)?, background: png(&background)?, foreground: png(&foreground)?, monochrome: png(&monochrome)? })
    }

    /// Returns a homepage's pictures, by file name: `icon.svg` (a browser
    /// tab), `favicon.ico` (what reads no SVG), `apple-touch-icon.png` (an
    /// iPhone's home screen) and `og.png` (the picture beside a shared
    /// link).
    pub fn web(&self) -> Result<Vec<(&'static str, Vec<u8>)>, String> {
        // A full square: an iPhone rounds the corners itself, and fills a
        // see-through corner with black.
        let mut touch: Pixmap = pixmap(TOUCH_SIZE, TOUCH_SIZE)?;
        touch.fill(self.color());
        draw(&self.plated, &mut touch, 0, 0, TOUCH_SIZE);
        let mut link: Pixmap = pixmap(LINK_WIDTH, LINK_HEIGHT)?;
        link.fill(self.color());
        draw(&self.plated, &mut link, (LINK_WIDTH - LINK_ICON_SIZE) / 2, (LINK_HEIGHT - LINK_ICON_SIZE) / 2, LINK_ICON_SIZE);
        Ok(vec![
            ("icon.svg", self.plated_svg.clone().into_bytes()),
            ("favicon.ico", self.ico(&FAVICON_SIZES)?),
            ("apple-touch-icon.png", png(&touch)?),
            ("og.png", png(&link)?),
        ])
    }

    fn color(&self) -> Color {
        Color::from_rgba8(self.background[0], self.background[1], self.background[2], 0xFF)
    }

    fn plated_at(&self, size: u32) -> Result<Pixmap, String> {
        let mut pixmap: Pixmap = pixmap(size, size)?;
        draw(&self.plated, &mut pixmap, 0, 0, size);
        Ok(pixmap)
    }

    /// Returns an `.ico` file with the plated icon at each size.
    ///
    /// The file is a list of pictures: a 6-byte header, a 16-byte line per
    /// picture (its size and where its bytes start), then each picture's
    /// bytes (Microsoft's "Icons" page, `ICONDIR` and `ICONDIRENTRY`).
    fn ico(&self, sizes: &[u32]) -> Result<Vec<u8>, String> {
        let mut pictures: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());
        for &size in sizes {
            let pixmap: Pixmap = self.plated_at(size)?;
            let bytes: Vec<u8> = if size >= PNG_FROM_SIZE { png(&pixmap)? } else { bitmap(&pixmap) };
            pictures.push((size, bytes));
        }
        let count: u16 = pictures.len() as u16;
        let mut out: Vec<u8> = Vec::new();
        out.extend_from_slice(&0u16.to_le_bytes());
        // 1: an icon (2 would be a mouse pointer).
        out.extend_from_slice(&1u16.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        let mut offset: u32 = 6 + 16 * count as u32;
        for (size, bytes) in &pictures {
            // 0 stands for 256: the field is one byte.
            let side: u8 = if *size >= 256 { 0 } else { *size as u8 };
            out.extend_from_slice(&[side, side, 0, 0]);
            // One plane, 32 bits a pixel.
            out.extend_from_slice(&1u16.to_le_bytes());
            out.extend_from_slice(&32u16.to_le_bytes());
            out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
            out.extend_from_slice(&offset.to_le_bytes());
            offset += bytes.len() as u32;
        }
        for (_, bytes) in &pictures {
            out.extend_from_slice(bytes);
        }
        Ok(out)
    }
}

/// Draws the app's icon from `icon` into the files `cargo turbodot icons`
/// writes: the Windows `.ico` beside the picture, and with `web` a
/// homepage's pictures in that folder. Android's pictures are not among
/// them: an Android build draws its own.
///
/// Returns the files written, or a message naming the file that could not
/// be read or written.
pub fn write(icon: &AppIcon) -> Result<Vec<PathBuf>, String> {
    let icons: Icons = Icons::read(icon)?;
    let mut written: Vec<PathBuf> = Vec::new();
    let ico: PathBuf = windows_ico_path(icon);
    write_file(&ico, &icons.windows_ico()?)?;
    written.push(ico);
    if let Some(folder) = &icon.web {
        for (name, bytes) in icons.web()? {
            let path: PathBuf = folder.join(name);
            write_file(&path, &bytes)?;
            written.push(path);
        }
    }
    Ok(written)
}

/// Where `write` puts the Windows `.ico`: beside the picture, with its
/// name (`icon/notes.svg` gives `icon/notes.ico`).
pub fn windows_ico_path(icon: &AppIcon) -> PathBuf {
    icon.picture.with_extension("ico")
}

fn write_file(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    std::fs::write(path, bytes).map_err(|e| format!("{}: {e}", path.display()))
}

/// Reads an SVG's `<svg>` element for nesting.
///
/// Returns the picture, or a message when it is no SVG, or has no box.
fn read_picture(text: &str) -> Result<Picture, String> {
    let document = roxmltree::Document::parse(text).map_err(|e| format!("is not an SVG: {e}"))?;
    let root = document.root_element();
    if root.tag_name().name() != "svg" || root.tag_name().namespace() != Some(SVG_NAMESPACE) {
        return Err("is not an SVG: its first element is not an <svg> in SVG's namespace".to_string());
    }
    let view_box: String = match (root.attribute("viewBox"), root.attribute("width"), root.attribute("height")) {
        (Some(view_box), _, _) => view_box.to_string(),
        (None, Some(width), Some(height)) => format!("0 0 {} {}", width.trim_end_matches("px"), height.trim_end_matches("px")),
        _ => return Err("has no box: its <svg> needs a viewBox, or a width and a height".to_string()),
    };
    let mut attributes: String = String::new();
    // An attribute in a namespace (`xml:space`) is left out: its prefix is
    // not kept.
    for attribute in root.attributes().filter(|a| a.namespace().is_none() && !PLACE_ATTRIBUTES.contains(&a.name())) {
        attributes += &format!(" {}=\"{}\"", attribute.name(), escape(attribute.value()));
    }
    let mut namespaces: String = String::new();
    for namespace in root.namespaces() {
        if let Some(name) = namespace.name()
            && name != "xml"
        {
            namespaces += &format!(" xmlns:{name}=\"{}\"", escape(namespace.uri()));
        }
    }
    let content: String = root.children().filter(|child| !child.is_comment()).map(|child| &text[child.range()]).collect();
    // Space around the shapes draws nothing; a comment taken out leaves
    // some.
    Ok(Picture { attributes, namespaces, view_box, content: content.trim().to_string() })
}

/// Returns an SVG `side` units square with the picture in a box
/// `picture_side` square in its middle, on a plate of `plate`'s color with
/// rounded corners when one is given.
///
/// Needed as SVG text, not as drawing calls, so a homepage's `icon.svg`
/// and every drawn picture are the same icon.
fn placed(picture: &Picture, side: f32, picture_side: f32, plate: Option<[u8; 3]>) -> String {
    let at: f32 = (side - picture_side) / 2.0;
    let plate: String = match plate {
        Some([r, g, b]) => format!("<rect width=\"{side}\" height=\"{side}\" rx=\"{}\" fill=\"#{r:02X}{g:02X}{b:02X}\"/>\n", side * PLATE_CORNER / ICON_SIDE),
        None => String::new(),
    };
    format!(
        "<svg xmlns=\"{SVG_NAMESPACE}\"{} viewBox=\"0 0 {side} {side}\">\n{plate}<svg x=\"{at}\" y=\"{at}\" width=\"{picture_side}\" height=\"{picture_side}\" viewBox=\"{}\"{}>\n{}\n</svg>\n</svg>\n",
        picture.namespaces,
        escape(&picture.view_box),
        picture.attributes,
        picture.content
    )
}

/// Returns `text` fit for an attribute's value in double quotes.
fn escape(text: &str) -> String {
    text.replace('&', "&amp;").replace('"', "&quot;").replace('<', "&lt;")
}

/// Draws `tree` `size` pixels square with its top left corner at `x`, `y`.
fn draw(tree: &Tree, pixmap: &mut Pixmap, x: u32, y: u32, size: u32) {
    let scale: f32 = size as f32 / tree.size().width();
    resvg::render(tree, Transform::from_row(scale, 0.0, 0.0, scale, x as f32, y as f32), &mut pixmap.as_mut());
}

/// Returns an empty picture, or a message when the size is zero.
fn pixmap(width: u32, height: u32) -> Result<Pixmap, String> {
    Pixmap::new(width, height).ok_or_else(|| format!("a picture cannot be {width} x {height}"))
}

/// Returns the picture as a PNG file, or tiny-skia's message.
fn png(pixmap: &Pixmap) -> Result<Vec<u8>, String> {
    pixmap.encode_png().map_err(|e| e.to_string())
}

/// Returns the picture as an `.ico` file's plain bitmap: a 40-byte header,
/// the pixels as blue, green, red, alpha from the BOTTOM row up, then a
/// mask of one bit a pixel, set where the pixel is fully see-through.
///
/// Needed in that shape because it is what Windows reads; the header gives
/// twice the height, which counts the mask (Microsoft's "Icons" page).
fn bitmap(pixmap: &Pixmap) -> Vec<u8> {
    let width: u32 = pixmap.width();
    let height: u32 = pixmap.height();
    // Each mask row is padded to 4 bytes.
    let mask_row: u32 = width.div_ceil(32) * 4;
    let size: u32 = width * height * 4 + mask_row * height;
    let mut out: Vec<u8> = Vec::with_capacity(40 + size as usize);
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(width as i32).to_le_bytes());
    out.extend_from_slice(&((height * 2) as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    // Not compressed, then the pixels' size; the four fields after it are
    // unused in an icon.
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&size.to_le_bytes());
    out.extend_from_slice(&[0; 16]);
    let pixels = pixmap.pixels();
    for y in (0..height).rev() {
        for x in 0..width {
            // tiny-skia keeps colors times alpha; a bitmap wants them plain.
            let color = pixels[(y * width + x) as usize].demultiply();
            out.extend_from_slice(&[color.blue(), color.green(), color.red(), color.alpha()]);
        }
    }
    for y in (0..height).rev() {
        let mut row: Vec<u8> = vec![0; mask_row as usize];
        for x in 0..width {
            if pixels[(y * width + x) as usize].alpha() == 0 {
                row[(x / 8) as usize] |= 0x80 >> (x % 8);
            }
        }
        out.extend_from_slice(&row);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A red square filling its box, with a comment, an `xlink`
    /// namespace and a `fill=` on its `<svg>` that its square takes.
    const RED_SQUARE: &str = "<?xml version=\"1.0\"?>\n<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" width=\"10\" height=\"10\" viewBox=\"0 0 10 10\" fill=\"#FF0000\">\n<!-- a note -->\n<rect width=\"10\" height=\"10\"/>\n</svg>\n";

    const PLATE: [u8; 3] = [0x0A, 0x0D, 0x18];

    /// The red square as an app's icon, its picture in a folder of its own.
    ///
    /// Needed under `icons/`: a crate's tests run at once, and a test of
    /// `project.rs` makes and deletes a folder `write` of its own: with
    /// one name, this test's picture was gone before it read it.
    fn red_icon(folder: &str) -> AppIcon {
        let dir: PathBuf = std::env::temp_dir().join("cargo-turbodot-tests").join("icons").join(folder);
        std::fs::create_dir_all(&dir).unwrap();
        let picture: PathBuf = dir.join("red.svg");
        std::fs::write(&picture, RED_SQUARE).unwrap();
        AppIcon { picture, background: PLATE, web: Some(dir.join("web")) }
    }

    /// The pixel at `x`, `y` of a PNG file: red, green, blue, alpha, times
    /// alpha.
    fn pixel_of(png: &[u8], x: u32, y: u32) -> [u8; 4] {
        let pixmap: Pixmap = Pixmap::decode_png(png).unwrap();
        let p = pixmap.pixel(x, y).unwrap();
        [p.red(), p.green(), p.blue(), p.alpha()]
    }

    /// Each picture's side in an `.ico`, 0 read as 256.
    fn ico_sizes(ico: &[u8]) -> Vec<u32> {
        let count: usize = u16::from_le_bytes([ico[4], ico[5]]) as usize;
        (0..count).map(|i| if ico[6 + 16 * i] == 0 { 256 } else { ico[6 + 16 * i] as u32 }).collect()
    }

    #[test]
    fn a_picture_nests_with_its_own_box_and_its_fill() {
        let picture: Picture = read_picture(RED_SQUARE).unwrap();
        assert_eq!(picture.view_box, "0 0 10 10");
        assert_eq!(picture.attributes, " fill=\"#FF0000\"", "size and place come from the nesting <svg>");
        assert_eq!(picture.namespaces, " xmlns:xlink=\"http://www.w3.org/1999/xlink\"");
        assert!(picture.content.contains("<rect width=\"10\" height=\"10\"/>") && !picture.content.contains("a note"), "{}", picture.content);
        let svg: String = placed(&picture, 100.0, 80.0, Some(PLATE));
        assert!(svg.contains("<rect width=\"100\" height=\"100\" rx=\"22\" fill=\"#0A0D18\"/>"), "{svg}");
        assert!(svg.contains("<svg x=\"10\" y=\"10\" width=\"80\" height=\"80\" viewBox=\"0 0 10 10\" fill=\"#FF0000\">"), "{svg}");
    }

    #[test]
    fn a_picture_with_no_box_or_no_svg_is_named_so() {
        assert!(read_picture("<svg xmlns=\"http://www.w3.org/2000/svg\"><rect/></svg>").unwrap_err().contains("no box"));
        assert!(read_picture("<html/>").unwrap_err().contains("is not an SVG"));
        assert!(read_picture("not xml").unwrap_err().contains("is not an SVG"));
        let sized: Picture = read_picture("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"24px\" height=\"16px\"/>").unwrap();
        assert_eq!(sized.view_box, "0 0 24 16", "a width and a height make the box");
    }

    #[test]
    fn the_windows_icon_is_the_picture_on_its_plate_at_every_size() {
        let icons: Icons = Icons::read(&red_icon("windows")).unwrap();
        let ico: Vec<u8> = icons.windows_ico().unwrap();
        assert_eq!(ico_sizes(&ico), WINDOWS_SIZES);
        // The 256 picture is a PNG: middle red, air beside the picture the
        // plate's color, the corner outside the rounded plate see-through.
        let start: usize = u32::from_le_bytes(ico[6 + 16 * 7 + 12..6 + 16 * 7 + 16].try_into().unwrap()) as usize;
        let png256: &[u8] = &ico[start..];
        assert_eq!(&png256[1..4], b"PNG");
        assert_eq!(pixel_of(png256, 128, 128), [255, 0, 0, 255]);
        assert_eq!(pixel_of(png256, 12, 128), [0x0A, 0x0D, 0x18, 255]);
        assert_eq!(pixel_of(png256, 0, 0)[3], 0);
        // The 16 picture is a plain bitmap: a 40-byte header first.
        let start16: usize = u32::from_le_bytes(ico[6 + 12..6 + 16].try_into().unwrap()) as usize;
        assert_eq!(u32::from_le_bytes(ico[start16..start16 + 4].try_into().unwrap()), 40);
    }

    #[test]
    fn android_gets_the_whole_icon_and_its_three_layers() {
        let pictures: AndroidPictures = Icons::read(&red_icon("android")).unwrap().android().unwrap();
        assert_eq!(Pixmap::decode_png(&pictures.legacy).unwrap().width(), ANDROID_LEGACY_SIZE);
        for layer in [&pictures.background, &pictures.foreground, &pictures.monochrome] {
            assert_eq!(Pixmap::decode_png(layer).unwrap().width(), ANDROID_LAYER_SIZE);
        }
        assert_eq!(pixel_of(&pictures.background, 0, 0), [0x0A, 0x0D, 0x18, 255], "the back layer is the color, edge to edge");
        assert_eq!(pixel_of(&pictures.foreground, 216, 216), [255, 0, 0, 255]);
        // The picture's box is 0.8 of the 72 dp a launcher shows: 230.4 of
        // 432 pixels, from 100.8 to 331.2.
        assert_eq!(pixel_of(&pictures.foreground, 99, 216)[3], 0, "outside the box: nothing");
        assert_eq!(pixel_of(&pictures.foreground, 102, 216)[3], 255);
        assert_eq!(pixel_of(&pictures.monochrome, 216, 216), [255, 255, 255, 255], "one color: white where the picture is");
        assert_eq!(pixel_of(&pictures.monochrome, 50, 50)[3], 0);
    }

    #[test]
    fn write_puts_the_ico_beside_the_picture_and_the_homepage_in_its_folder() {
        let icon: AppIcon = red_icon("write");
        let written: Vec<PathBuf> = write(&icon).unwrap();
        let names: Vec<String> = written.iter().map(|p| p.file_name().unwrap().to_string_lossy().into_owned()).collect();
        assert_eq!(names, ["red.ico", "icon.svg", "favicon.ico", "apple-touch-icon.png", "og.png"]);
        assert_eq!(written[0], icon.picture.with_extension("ico"));
        let web: &PathBuf = icon.web.as_ref().unwrap();
        assert_eq!(ico_sizes(&std::fs::read(web.join("favicon.ico")).unwrap()), FAVICON_SIZES);
        let link: Pixmap = Pixmap::decode_png(&std::fs::read(web.join("og.png")).unwrap()).unwrap();
        assert_eq!((link.width(), link.height()), (LINK_WIDTH, LINK_HEIGHT));
        let touch: Vec<u8> = std::fs::read(web.join("apple-touch-icon.png")).unwrap();
        assert_eq!(pixel_of(&touch, 0, 0), [0x0A, 0x0D, 0x18, 255], "an iPhone's picture has no see-through corner");
        let svg: String = std::fs::read_to_string(web.join("icon.svg")).unwrap();
        assert!(Tree::from_str(&svg, &Options::default(), &Resolvers::default()).is_ok(), "{svg}");
    }
}
