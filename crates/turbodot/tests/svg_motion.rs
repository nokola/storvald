//! The example animations in `tests/svg_motion/` read by the import and
//! drawn by gogo, against `resvg` drawing the same SVGs stopped at a
//! time.
//!
//! Needed because the import turns an SVG's CSS animation into parts and
//! tracks, and another renderer draws them at a time: a part kept in a
//! wrong space, a turn about a wrong point or a key read wrong is a
//! picture that moves wrong, which no other test sees.
//!
//! Reads the example SVGs from the repository, so it stays out of the
//! crates.io package.

use gogo_ui::outlines::Outlines;
use gogo_ui::outlines::motion::Seconds;
use turbodot::import::{svg_outlines, svg_still_at};

/// The examples the import refuses, each with the code it gives.
const REFUSED: &[(&str, &str)] = &[("caption-thief.svg", "A0003"), ("untangling.svg", "A0013")];

fn examples() -> Vec<(String, String)> {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/svg_motion");
    let mut examples: Vec<(String, String)> = std::fs::read_dir(&folder).expect("the examples' folder").map(|entry| entry.expect("a file").path()).filter(|path| path.extension().is_some_and(|e| e == "svg")).map(|path| (path.file_name().expect("a name").to_string_lossy().into_owned(), std::fs::read_to_string(&path).expect("reads"))).collect();
    examples.sort();
    examples
}

#[test]
fn every_example_is_read_with_its_motion() {
    let examples = examples();
    assert_eq!(examples.len(), 123, "the examples in tests/svg_motion");
    let mut read: usize = 0;
    for (name, svg) in &examples {
        let refused: Option<&str> = REFUSED.iter().find(|(file, _)| file == name).map(|(_, code)| *code);
        match (svg_outlines(svg.as_bytes()), refused) {
            (Ok(outlines), None) => {
                assert!(!outlines.motion.parts.is_empty() && !outlines.motion.tracks.is_empty(), "{name}: read with no motion");
                assert_eq!(Outlines::from_bytes(&outlines.to_bytes()).as_ref(), Ok(&outlines), "{name}: its bytes read back");
                read += 1;
            }
            (Err(e), Some(code)) => assert_eq!(e.code, code, "{name}: {}", e.message),
            (Ok(_), Some(code)) => panic!("{name} was read, and the test expects {code}"),
            (Err(e), None) => panic!("{name}:{}: {} {}", e.line, e.code, e.message),
        }
    }
    assert_eq!(read, examples.len() - REFUSED.len());
}

/// Examples that may be further from resvg than the others, each with how
/// far.
///
/// Needed because one difference is a known limit of how the pictures are
/// filled, and not a fault in the motion.
///
/// `submarine.svg`: a short line lies exactly on the top edge of the
/// hull's outline. Where the two overlap, the pixel row that the edge
/// covers by 60 % is drawn fully covered by `vello_cpu`, which adds the
/// two, and half covered by resvg.
const LOOSER: [(&str, u8); 1] = [("submarine.svg", 60)];

/// The largest difference of any one channel, averaged over the 3 x 3
/// pixels around each pixel, between `ours` and `theirs` (both `w` x `h`,
/// premultiplied RGBA). See `svg_pixels.rs` for why the average.
fn largest_around(ours: &[u8], theirs: &[u8], w: u32, h: u32) -> (u8, [i64; 2]) {
    assert_eq!(ours.len(), theirs.len());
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
    let mut largest: f32 = 0.0;
    let mut largest_at: [i64; 2] = [0, 0];
    for y in 0..h {
        for x in 0..w {
            for channel in 0..4 {
                let apart: f32 = (around(ours, x, y, channel) - around(theirs, x, y, channel)).abs();
                if apart > largest {
                    (largest, largest_at) = (apart, [x, y]);
                }
            }
        }
    }
    (largest.round() as u8, largest_at)
}

#[test]
fn a_time_of_each_example_is_drawn_as_resvg_draws_it_stopped_there() {
    const SCALE: f32 = 3.0;
    let mut drawer = gogo_text::OutlineDrawer::default();
    let mut failed: Vec<String> = Vec::new();
    let mut compared: usize = 0;
    for (name, svg) in examples().iter().filter(|(name, _)| !REFUSED.iter().any(|(file, _)| file == name)) {
        let outlines: Outlines = svg_outlines(svg.as_bytes()).expect("read above");
        for time in [0.0, 0.4, 1.3, 2.9, 7.7] {
            let still: String = svg_still_at(svg.as_bytes(), Seconds(time)).expect("read above");
            let tree = resvg::usvg::Tree::from_str(&still, &resvg::usvg::Options::default(), &resvg::usvg::Resolvers::default()).expect("resvg reads it");
            let size = tree.size();
            let (w, h) = ((size.width() * SCALE).round() as u32, (size.height() * SCALE).round() as u32);
            let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h).expect("a size");
            resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut pixmap.as_mut());
            let ours: Vec<u8> = drawer.pixels(&outlines, w, h, gogo_ui::PictureLook { time: Some(Seconds(time)), ..gogo_ui::PictureLook::AT_REST }).to_vec();
            let (apart, apart_at): (u8, [i64; 2]) = largest_around(&ours, pixmap.data(), w, h);
            // `TURBODOT_SVG_PIXELS_OUT=<folder>`: both pictures as PNG
            // files, to look at a difference.
            if let Some(folder) = std::env::var_os("TURBODOT_SVG_PIXELS_OUT") {
                let ours_png = resvg::tiny_skia::Pixmap::from_vec(ours.clone(), resvg::tiny_skia::IntSize::from_wh(w, h).expect("a size")).expect("a picture");
                ours_png.save_png(std::path::Path::new(&folder).join(format!("{name}_{time}_ours.png"))).expect("writes");
                pixmap.save_png(std::path::Path::new(&folder).join(format!("{name}_{time}_resvg.png"))).expect("writes");
            }
            compared += 1;
            // As `svg_pixels.rs`: a 1-pixel line drawn one pixel off is
            // about 85.
            let allowed: u8 = LOOSER.iter().find(|(file, _)| file == name).map_or(48, |(_, allowed)| *allowed);
            if apart > allowed {
                failed.push(format!("{name} at {time} s: 3 x 3 pixels {apart} apart around pixel {apart_at:?}"));
            }
        }
    }
    assert_eq!(compared, 121 * 5);
    assert!(failed.is_empty(), "pixels unlike resvg's:\n{}", failed.join("\n"));
}

/// Prints how long one redraw of each example takes, at three times its
/// own size (what a phone of 3 pixels a unit shows): the middle one, the
/// slowest tenth and the slowest, in milliseconds.
///
/// Needed to pick how a playing picture is drawn (docs/todo-svg-anim.md,
/// SA2): a picture that plays is drawn again each frame.
///
/// Ignored: it measures, and passes whatever the numbers. Run it built
/// for speed:
///
///     cargo test --release -p turbodot --features import,ui --test svg_motion -- --ignored --nocapture
#[test]
#[ignore = "a measurement: run it with --release, --ignored and --nocapture"]
fn how_long_a_redraw_of_each_example_takes() {
    const SCALE: f32 = 3.0;
    const REDRAWS: u32 = 60;
    let mut drawer = gogo_text::OutlineDrawer::default();
    let mut times: Vec<(f32, &str, u32, u32)> = Vec::new();
    let examples = examples();
    for (name, svg) in examples.iter().filter(|(name, _)| !REFUSED.iter().any(|(file, _)| file == name)) {
        let outlines: Outlines = svg_outlines(svg.as_bytes()).expect("read above");
        let (w, h) = ((outlines.size[0] * SCALE).round() as u32, (outlines.size[1] * SCALE).round() as u32);
        let look = |frame: u32| gogo_ui::PictureLook { time: Some(Seconds(frame as f32 / 60.0)), ..gogo_ui::PictureLook::AT_REST };
        // Once before the clock: the drawer makes what it keeps.
        let _ = drawer.pixels(&outlines, w, h, look(0));
        let start = std::time::Instant::now();
        for frame in 1..=REDRAWS {
            let _ = drawer.pixels(&outlines, w, h, look(frame));
        }
        times.push((start.elapsed().as_secs_f32() * 1000.0 / REDRAWS as f32, name, w, h));
    }
    times.sort_by(|a, b| a.0.total_cmp(&b.0));
    let at = |share: f32| times[((times.len() - 1) as f32 * share) as usize];
    for (what, (ms, name, w, h)) in [("middle", at(0.5)), ("slowest tenth", at(0.9)), ("slowest", at(1.0))] {
        println!("{what}: {ms:.3} ms a redraw ({name}, {w} x {h} pixels)");
    }
}
