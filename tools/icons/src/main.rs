//! Draws Storvald's icon (`assets/icon/storvald.svg`) into the files that
//! carry it:
//! - `crates/storvald/icon/storvald.ico`: the program's icon, which
//!   `turbodot::build::windows_icon` puts into `storvald.exe`.
//! - `website/icon.svg`: the homepage's tab.
//! - `website/favicon.ico`: for browsers and tools that read no SVG.
//! - `website/apple-touch-icon.png`: the homepage on an iPhone's home
//!   screen.
//! - `website/og.png`: the picture beside a link to the homepage in
//!   Discord, Slack, X or LinkedIn, which show no SVG there.
//!
//! Needed so every one of them is the same picture: each comes from the one
//! drawing. Run it after a change to the icon:
//!
//! ```text
//! cargo run --release --manifest-path tools/icons/Cargo.toml
//! ```

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use resvg::tiny_skia::{Color, Pixmap, Transform};
use resvg::usvg::{Options, Resolvers, Tree};

/// The drawing, from the top of the repository.
const ICON: &str = "assets/icon/storvald.svg";

/// Sizes in the program's `.ico`: Windows picks the one closest to what it
/// shows, per screen scale (16 in a list at 100 %, 24 at 150 %, 256 for
/// Explorer's largest view).
///
/// Needed because Windows shrinks the next larger picture for a size the
/// file lacks, and a shrunk picture blurs.
const PROGRAM_SIZES: [u32; 8] = [16, 20, 24, 32, 40, 48, 64, 256];

/// Sizes in the homepage's `favicon.ico`: a browser tab at 100 % and 200 %,
/// and Windows' shortcut to a page.
const FAVICON_SIZES: [u32; 3] = [16, 32, 48];

/// The icon's plate, which is also the homepage's background (`#0A0D18`).
/// Fills the corners of the iPhone picture and all of the link picture.
const PLATE: [u8; 3] = [0x0A, 0x0D, 0x18];

/// Size of the iPhone picture. An iPhone shrinks it for an older phone.
const TOUCH_SIZE: u32 = 180;

/// Size of the link picture: the one Discord, Slack, X and LinkedIn show
/// full width.
const LINK_WIDTH: u32 = 1200;
const LINK_HEIGHT: u32 = 630;

/// How tall the icon is drawn in the middle of the link picture.
const LINK_ICON_SIZE: u32 = 360;

/// Pictures this size and larger go into an `.ico` as PNG; smaller ones as
/// a plain bitmap.
///
/// Needed because Windows reads a plain bitmap with no decoding, and every
/// program that reads `.ico` files takes one; PNG keeps the 256 picture
/// small (a bitmap of it is 256 KB).
const PNG_FROM_SIZE: u32 = 256;

fn main() -> ExitCode {
    let root: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    match run(&root) {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("{why}");
            ExitCode::FAILURE
        }
    }
}

/// Reads the drawing and writes every file.
///
/// Returns a message naming the file when one cannot be read, drawn or
/// written.
fn run(root: &Path) -> Result<(), String> {
    let path: PathBuf = root.join(ICON);
    let svg: String = std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let tree: Tree = Tree::from_str(&svg, &Options::default(), &Resolvers::default()).map_err(|e| format!("{}: {e}", path.display()))?;

    write(root, "crates/storvald/icon/storvald.ico", &ico(&tree, &PROGRAM_SIZES)?)?;
    write(root, "website/favicon.ico", &ico(&tree, &FAVICON_SIZES)?)?;
    write(root, "website/icon.svg", without_comments(&svg).as_bytes())?;

    // A full square: an iPhone rounds the corners itself, and fills a
    // see-through corner with black.
    let plate: Color = Color::from_rgba8(PLATE[0], PLATE[1], PLATE[2], 0xFF);
    let mut touch: Pixmap = pixmap(TOUCH_SIZE, TOUCH_SIZE)?;
    touch.fill(plate);
    draw(&tree, &mut touch, 0, 0, TOUCH_SIZE);
    write(root, "website/apple-touch-icon.png", &png(&touch)?)?;

    let mut link: Pixmap = pixmap(LINK_WIDTH, LINK_HEIGHT)?;
    link.fill(plate);
    draw(&tree, &mut link, (LINK_WIDTH - LINK_ICON_SIZE) / 2, (LINK_HEIGHT - LINK_ICON_SIZE) / 2, LINK_ICON_SIZE);
    write(root, "website/og.png", &png(&link)?)?;
    Ok(())
}

/// Draws the icon `size` pixels square with its top left corner at `x`,
/// `y`.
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

/// Returns an `.ico` file with the icon drawn at each size.
///
/// The file is a list of pictures: a 6-byte header, a 16-byte line per
/// picture (its size and where its bytes start), then each picture's bytes
/// (Microsoft's "Icons" page, `ICONDIR` and `ICONDIRENTRY`).
fn ico(tree: &Tree, sizes: &[u32]) -> Result<Vec<u8>, String> {
    let mut pictures: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());
    for &size in sizes {
        let mut pixmap: Pixmap = pixmap(size, size)?;
        draw(tree, &mut pixmap, 0, 0, size);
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

/// Returns the SVG with its comments taken out, for the homepage's copy.
///
/// Needed because the comment in `assets/icon/storvald.svg` tells a reader
/// to edit that file, and would say so in the homepage's copy too.
fn without_comments(svg: &str) -> String {
    let mut out: String = String::with_capacity(svg.len());
    let mut rest: &str = svg;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        rest = match rest[start..].find("-->") {
            Some(end) => &rest[start + end + 3..],
            None => "",
        };
    }
    out.push_str(rest);
    // A comment on a line of its own leaves an empty line.
    out.lines().filter(|line| !line.trim().is_empty()).collect::<Vec<&str>>().join("\n") + "\n"
}

/// Writes `bytes` to `path` from the top of the repository, making its
/// folder when there is none.
///
/// Returns a message naming the file when it cannot be written.
fn write(root: &Path, path: &str, bytes: &[u8]) -> Result<(), String> {
    let full: PathBuf = root.join(path);
    if let Some(folder) = full.parent() {
        std::fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    std::fs::write(&full, bytes).map_err(|e| format!("{}: {e}", full.display()))?;
    println!("{path}: {} bytes", bytes.len());
    Ok(())
}
