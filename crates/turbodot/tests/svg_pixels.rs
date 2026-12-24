//! Pictures made of outlines (an SVG at the build) drawn by gogo against
//! the same SVGs drawn by `resvg`, the renderer usvg is made for: the
//! pixels must match, but for the smoothing of edges.
//!
//! Needed because the import turns an SVG into other things (a stroke
//! into the shape it covers, transforms into points, a clip and an
//! opacity into groups) and another renderer draws them: a mistake in
//! any of them is a picture that looks wrong, which no other test sees.
//!
//! Reads Storvald's file icons from the repository, so it stays out of
//! the crates.io package.

use gogo_ui::outlines::Outlines;
use turbodot::import::svg_outlines;

/// SVGs with what icons and game art use: gradients, clips, opacity,
/// transforms, dashes, even-odd fills, round and square line ends.
const MORE: &[(&str, &str)] = &[
    ("linear gradient", r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="1"><stop offset="0" stop-color="#ff0000"/><stop offset="1" stop-color="#0000ff" stop-opacity="0.5"/></linearGradient></defs><rect x="1" y="1" width="14" height="14" rx="3" fill="url(#g)"/></svg>"##),
    ("radial gradient", r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><defs><radialGradient id="g" cx="6" cy="5.5" r="9.5" gradientUnits="userSpaceOnUse"><stop offset="0" stop-color="#F0B8FF"/><stop offset=".45" stop-color="#C25AE0"/><stop offset="1" stop-color="#6B2391"/></radialGradient></defs><circle cx="8" cy="8" r="6.6" fill="url(#g)"/><ellipse cx="5.6" cy="5.4" rx="1.7" ry="1.15" transform="rotate(-35 5.6 5.4)" fill="#FFFFFF" fill-opacity=".9"/></svg>"##),
    ("see-through group", r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><g opacity="0.5"><rect x="2" y="2" width="8" height="8" fill="#00ff00"/><rect x="6" y="6" width="8" height="8" fill="#ff00ff"/></g></svg>"##),
    ("dashes and caps", r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path d="M2 4H14" stroke="#123456" stroke-width="2" stroke-dasharray="3 2" stroke-linecap="round"/><path d="M2 10L8 13L14 9" stroke="#654321" stroke-width="1.5" stroke-linejoin="round" fill="none"/></svg>"##),
    ("transformed group", r##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="16" viewBox="0 0 12 8"><g transform="translate(6 4) rotate(30) scale(1.5 0.75)"><rect x="-3" y="-2" width="6" height="4" fill="#f80"/></g></svg>"##),
    ("even-odd ring", r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path fill-rule="evenodd" fill="#08f" d="M8 1A7 7 0 1 1 8 15A7 7 0 1 1 8 1ZM8 4A4 4 0 1 0 8 12A4 4 0 1 0 8 4Z"/></svg>"##),
    ("gradient on a transformed shape", r##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><defs><linearGradient id="g" gradientTransform="rotate(45)"><stop offset="0" stop-color="#000"/><stop offset="1" stop-color="#fff"/></linearGradient></defs><g transform="scale(2 1)"><rect width="8" height="16" fill="url(#g)"/></g></svg>"##),
];

/// `svg` drawn both ways at `scale` times its own size: the largest
/// difference of any one channel of a pixel, and the largest difference
/// of any one channel averaged over the 3 x 3 pixels around each pixel.
///
/// The second is what the test holds: two renderers smooth an edge
/// differently (resvg draws a thin diagonal line as steps, vello_cpu as a
/// soft line), which moves a little color between neighbouring pixels,
/// while a shape drawn in a wrong place or color moves a lot.
fn compare(svg: &str, scale: f32) -> (u8, u8) {
    let tree = resvg::usvg::Tree::from_str(svg, &resvg::usvg::Options::default(), &resvg::usvg::Resolvers::default()).expect("resvg reads it");
    let size = tree.size();
    let (w, h) = ((size.width() * scale).round() as u32, (size.height() * scale).round() as u32);
    let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h).expect("a size");
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut pixmap.as_mut());
    let outlines: Outlines = svg_outlines(svg.as_bytes()).expect("the import reads it");
    let ours: Vec<u8> = gogo_text::outline_pixels(&mut None, &mut None, &outlines, w, h);
    let theirs: &[u8] = pixmap.data();
    // `TURBODOT_SVG_PIXELS_OUT=<folder>`: both pictures as PNG files, to
    // look at a difference.
    if let Some(folder) = std::env::var_os("TURBODOT_SVG_PIXELS_OUT") {
        let name: String = svg.bytes().fold(0u32, |h, b| h.wrapping_mul(31).wrapping_add(b as u32)).to_string();
        let ours_png = resvg::tiny_skia::Pixmap::from_vec(ours.clone(), resvg::tiny_skia::IntSize::from_wh(w, h).expect("a size")).expect("a picture");
        ours_png.save_png(std::path::Path::new(&folder).join(format!("{name}_x{scale}_ours.png"))).expect("writes");
        pixmap.save_png(std::path::Path::new(&folder).join(format!("{name}_x{scale}_resvg.png"))).expect("writes");
    }
    assert_eq!(ours.len(), theirs.len());
    let largest: u8 = ours.iter().zip(theirs).map(|(x, y)| x.abs_diff(*y)).max().unwrap_or(0);
    let (w, h): (i64, i64) = (w as i64, h as i64);
    let around = |picture: &[u8], x: i64, y: i64, channel: usize| -> f32 {
        let mut sum: u32 = 0;
        for dy in -1..=1 {
            for dx in -1..=1 {
                let (px, py) = ((x + dx).clamp(0, w - 1), (y + dy).clamp(0, h - 1));
                sum += picture[((py * w + px) * 4) as usize + channel] as u32;
            }
        }
        sum as f32 / 9.0
    };
    let mut largest_around: f32 = 0.0;
    for y in 0..h {
        for x in 0..w {
            for channel in 0..4 {
                largest_around = largest_around.max((around(&ours, x, y, channel) - around(theirs, x, y, channel)).abs());
            }
        }
    }
    (largest, largest_around.round() as u8)
}

#[test]
fn outlines_draw_the_pixels_resvg_draws() {
    let icons = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../storvald/assets/icons");
    let mut cases: Vec<(String, String)> = std::fs::read_dir(&icons).expect("Storvald's icons").map(|e| e.expect("an entry").path()).filter(|p| p.extension().is_some_and(|e| e == "svg")).map(|p| (p.file_name().unwrap().to_string_lossy().into_owned(), std::fs::read_to_string(&p).expect("reads"))).collect();
    assert_eq!(cases.len(), 27, "Storvald's 16 file icons, a chat's, a terminal's, a live run's, the 2 arrows, a tab's cross, the dot of a file that is not saved, and the 4 signs on the window's buttons");
    cases.extend(MORE.iter().map(|(name, svg)| (name.to_string(), svg.to_string())));
    let mut report: Vec<String> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    for (name, svg) in &cases {
        for scale in [1.0, 2.0, 3.0] {
            let (largest, largest_around) = compare(svg, scale);
            report.push(format!("{name} x{scale}: a pixel {largest} apart at most, 3 x 3 pixels {largest_around}"));
            // The worst of these icons is 40 (`window-restore.svg`: two
            // rounded corners beside each other, and resvg leaves each a
            // quarter too empty); a 1-pixel line drawn one pixel off is
            // about 85.
            if largest_around > 48 {
                failed.push(report.last().cloned().unwrap_or_default());
            }
        }
    }
    println!("{}", report.join("\n"));
    assert!(failed.is_empty(), "pixels unlike resvg's:\n{}", failed.join("\n"));
}
