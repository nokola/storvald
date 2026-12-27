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
const REFUSED: &[(&str, &str)] = &[("caption-thief.svg", "A0003")];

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
    // The files with a stroke kept as a stroke: one that keeps its width
    // in a part, or whose dashes move.
    let mut kept_strokes: usize = 0;
    for (name, svg) in &examples {
        let refused: Option<&str> = REFUSED.iter().find(|(file, _)| file == name).map(|(_, code)| *code);
        match (svg_outlines(svg.as_bytes()), refused) {
            (Ok(outlines), None) => {
                assert!(!outlines.motion.parts.is_empty() && !outlines.motion.tracks.is_empty(), "{name}: read with no motion");
                kept_strokes += usize::from(outlines.commands.iter().any(|c| matches!(c, gogo_ui::outlines::Command::Stroke(_))));
                assert_eq!(Outlines::from_bytes(&outlines.to_bytes()).as_ref(), Ok(&outlines), "{name}: its bytes read back");
                read += 1;
            }
            (Err(e), Some(code)) => assert_eq!(e.code, code, "{name}: {}", e.message),
            (Ok(_), Some(code)) => panic!("{name} was read, and the test expects {code}"),
            (Err(e), None) => panic!("{name}:{}: {} {}", e.line, e.code, e.message),
        }
    }
    assert_eq!(read, examples.len() - REFUSED.len());
    assert_eq!(kept_strokes, 17, "the files with `vector-effect=\"non-scaling-stroke\"` in a part that moves, and `untangling.svg`'s line that draws itself");
}

/// The alpha of each pixel of row `y` of `svg`, drawn `scale` times its
/// own size at `seconds`.
fn row_drawn(svg: &str, scale: u32, seconds: f32, y: u32) -> Vec<u8> {
    let outlines: Outlines = svg_outlines(svg.as_bytes()).unwrap_or_else(|e| panic!("{}: {} {}", e.line, e.code, e.message));
    let (w, h) = (outlines.size[0] as u32 * scale, outlines.size[1] as u32 * scale);
    let pixels: Vec<u8> = gogo_text::OutlineDrawer::default().pixels(&outlines, w, h, gogo_ui::PictureLook { time: Some(Seconds(seconds)), ..gogo_ui::PictureLook::AT_REST }).to_vec();
    (0..w).map(|x| pixels[((y * w + x) * 4 + 3) as usize]).collect()
}

/// How many pixels of a row are more than half covered.
fn covered(row: &[u8]) -> usize {
    row.iter().filter(|alpha| **alpha > 127).count()
}

/// A line with `vector-effect="non-scaling-stroke"` is as wide however
/// the part it is in grows, and twice as wide in a picture shown at
/// twice its size. Without the word, the line grows with its part.
///
/// Needed apart from the examples' check: `resvg`, which that check
/// compares with, does not read `vector-effect`.
///
/// Red when the line is kept as the shape it covers at rest, which the
/// part's growth then widens.
#[test]
fn a_line_that_keeps_its_width_is_as_wide_however_its_part_grows() {
    let svg = |effect: &str| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40" width="40" height="40"><style>@keyframes grow{{to{{transform:scale(4,1)}}}}</style><g style="animation:grow 1s linear forwards;transform-origin:20px 20px"><path d="M20 5V35" stroke="#000" stroke-width="2"{effect}/></g></svg>"##);
    let keeps: String = svg(r#" vector-effect="non-scaling-stroke""#);
    let grows: String = svg("");
    assert_eq!((covered(&row_drawn(&keeps, 1, 0.0, 20)), covered(&row_drawn(&grows, 1, 0.0, 20))), (2, 2), "at the start both are 2 wide");
    assert_eq!(covered(&row_drawn(&grows, 1, 1.0, 20)), 8, "four times as wide with its part");
    assert_eq!(covered(&row_drawn(&keeps, 1, 1.0, 20)), 2, "as wide as before");
    assert_eq!(covered(&row_drawn(&keeps, 2, 1.0, 40)), 4, "a picture shown twice as large has it twice as wide");
}

/// A line whose `stroke-dashoffset` a keyframe changes draws itself: at
/// half time, half of it shows. So too with a `pathLength`, which the
/// dashes are then a share of.
///
/// Red when the import keeps the line as the shape its dashes cover at
/// rest, or reads a `pathLength`'s share as a length.
#[test]
fn a_line_whose_dashes_move_draws_itself() {
    let plain: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40" width="40" height="40"><style>@keyframes draw{from{stroke-dashoffset:30}to{stroke-dashoffset:0}}</style><path d="M5 20H35" stroke="#000" stroke-width="4" stroke-dasharray="30 30" style="animation:draw 1s linear both"/></svg>"##;
    let with_path_length: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40" width="40" height="40"><style>@keyframes draw{from{stroke-dashoffset:100}to{stroke-dashoffset:0}}</style><path pathLength="100" d="M5 20H35" stroke="#000" stroke-width="4" stroke-dasharray="100 100" style="animation:draw 1s linear both"/></svg>"##;
    for svg in [plain, with_path_length] {
        assert_eq!(covered(&row_drawn(svg, 1, 0.0, 20)), 0, "nothing of the line at the start");
        let half: Vec<u8> = row_drawn(svg, 1, 0.5, 20);
        assert_eq!((covered(&half), half[10], half[30]), (15, 255, 0), "its first half at half time");
        assert_eq!(covered(&row_drawn(svg, 1, 1.0, 20)), 30, "all of it at the end");
    }
}

/// Examples that may be further from resvg than the others, each with how
/// far.
///
/// Needed because each difference is a known limit of how the pictures
/// are drawn, and not a fault in the motion.
///
/// `submarine.svg`: a short line lies exactly on the top edge of the
/// hull's outline. Where the two overlap, the pixel row that the edge
/// covers by 60 % is drawn fully covered by `vello_cpu`, which adds the
/// two, and half covered by resvg.
///
/// `untangling.svg`: at one of the five times, the line that draws itself
/// ends under a pixel from where resvg ends it.
const LOOSER: [(&str, u8); 2] = [("submarine.svg", 60), ("untangling.svg", 80)];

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
        // Without the word for a line that keeps its width: resvg does
        // not read it, so with it the two draw such a line unlike each
        // other. `a_line_that_keeps_its_width_is_as_wide_however_its_part_grows`
        // checks the word.
        let svg: String = svg.replace(" vector-effect=\"non-scaling-stroke\"", "");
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
    assert_eq!(compared, (123 - REFUSED.len()) * 5);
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

/// Where the left edge of a square is that an animation moves 32 pixels
/// to the right in a second, with `easing` as its curve, at `seconds`.
fn left_edge_with(easing: &str, seconds: f32) -> usize {
    let svg: String = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 8" width="40" height="8"><style>@keyframes go{{to{{transform:translateX(32px)}}}}</style><rect width="8" height="8" style="animation:go 1s {easing} both"/></svg>"##);
    row_drawn(&svg, 1, seconds, 4).iter().position(|alpha| *alpha > 127).expect("the square shows")
}

/// The curves CSS names are read and played: `steps()` moves in jumps,
/// and `cubic-bezier()` and the named curves bend time as CSS says.
///
/// Red when a curve is read as another one, or as a straight line.
#[test]
fn a_css_curve_bends_the_time_between_two_keys() {
    assert_eq!(left_edge_with("linear", 0.5), 16);
    // Four jumps, each at the end of its quarter.
    assert_eq!([0.2, 0.3, 0.6, 0.99].map(|at| left_edge_with("steps(4)", at)), [0, 8, 16, 24]);
    assert_eq!(left_edge_with("steps(4, jump-start)", 0.2), 8);
    assert_eq!(left_edge_with("step-end", 0.99), 0);
    // CSS's `ease-in` is `cubic-bezier(0.42, 0, 1, 1)`: 0.315 of the way
    // at half time.
    assert_eq!(left_edge_with("ease-in", 0.5), 10);
    assert_eq!(left_edge_with("cubic-bezier(0.42, 0, 1, 1)", 0.5), 10);
    // `ease-out` is its mirror: 0.685.
    assert_eq!(left_edge_with("cubic-bezier(0, 0, 0.58, 1)", 0.5), 22);
}
