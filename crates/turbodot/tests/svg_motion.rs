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
use gogo_ui::outlines::motion::{PartGiven, PartWord, Seconds};
use turbodot::import::{svg_outlines, svg_still_at};

/// The examples the import refuses, each with the code it gives.
const REFUSED: &[(&str, &str)] = &[("caption-thief.svg", "A0003")];

/// The examples: each file's name and its text.
///
/// `TURBODOT_SVG_MOTION_EXAMPLES=<folder>` reads them from another
/// folder. Needed to run `how_long_a_redraw_of_each_example_takes` on a
/// phone, which has no copy of the repository.
fn examples() -> Vec<(String, String)> {
    let folder: std::path::PathBuf = std::env::var_os("TURBODOT_SVG_MOTION_EXAMPLES").map_or_else(|| std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/svg_motion"), std::path::PathBuf::from);
    let mut examples: Vec<(String, String)> = std::fs::read_dir(&folder).expect("the examples' folder").map(|entry| entry.expect("a file").path()).filter(|path| path.extension().is_some_and(|e| e == "svg")).map(|path| (path.file_name().expect("a name").to_string_lossy().into_owned(), std::fs::read_to_string(&path).expect("reads"))).collect();
    examples.sort();
    examples
}

#[test]
fn every_example_is_read_with_its_motion() {
    let examples = examples();
    assert_eq!(examples.len(), 124, "the examples in tests/svg_motion");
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
    assert_eq!(compared, (124 - REFUSED.len()) * 5);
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

/// Where the left edge is of a square 8 wide in a picture 40 wide, with
/// `inside` written in the square's element and `on` among its
/// attributes, at `seconds`. `None` while the square does not show.
fn left_edge_of_square(on: &str, inside: &str, seconds: f32) -> Option<usize> {
    let svg: String = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 8" width="40" height="8"><rect width="8" height="8" {on}>{inside}</rect></svg>"##);
    row_drawn(&svg, 1, seconds, 4).iter().position(|alpha| *alpha > 127)
}

/// An SVG's own animation elements move a square as a browser plays
/// them: values with their times, a start that waits, runs that repeat,
/// an end that stays or does not, a jump with no way between, a curve,
/// and a move that adds to what the element has.
///
/// Red when an element is read with another rule than SVG's: a
/// `discrete` run that glides, an end that stays without
/// `fill="freeze"`, a move that takes the place of the element's own
/// when it says `additive="sum"`.
#[test]
fn an_svgs_own_animation_elements_move_a_square() {
    let moved = |inside: &str, seconds: f32| left_edge_of_square("", inside, seconds);
    let go: &str = r#"<animateTransform attributeName="transform" type="translate" from="0 0" to="32 0" dur="1s"/>"#;
    assert_eq!([0.0, 0.25, 0.5, 0.99].map(|at| moved(go, at)), [Some(0), Some(8), Some(16), Some(32)]);
    assert_eq!(moved(go, 1.5), Some(0), "one run with no `fill`: the square is back where it is written");
    let stays: &str = r#"<animateTransform attributeName="transform" type="translate" to="32" dur="1s" fill="freeze"/>"#;
    assert_eq!([0.5, 1.5].map(|at| moved(stays, at)), [Some(16), Some(32)], "a `to` alone starts from the element's own place, and `freeze` keeps the end");
    let waits: &str = r#"<animateTransform attributeName="transform" type="translate" values="0;32" begin="500ms" dur="0:01" repeatCount="2"/>"#;
    assert_eq!([0.25, 1.0, 2.0, 2.75].map(|at| moved(waits, at)), [Some(0), Some(16), Some(16), Some(0)]);
    let timed: &str = r#"<animateTransform attributeName="transform" type="translate" values="0;8;32" keyTimes="0;0.75;1" dur="1s"/>"#;
    assert_eq!([0.375, 0.75, 0.875].map(|at| moved(timed, at)), [Some(4), Some(8), Some(20)]);
    let jumps: &str = r#"<animateTransform attributeName="transform" type="translate" values="0;8;16;24" calcMode="discrete" dur="1s"/>"#;
    assert_eq!([0.2, 0.3, 0.6, 0.99].map(|at| moved(jumps, at)), [Some(0), Some(8), Some(16), Some(24)]);
    // CSS's `ease-in` as a spline: 0.315 of the way at half time.
    let bends: &str = r#"<animateTransform attributeName="transform" type="translate" values="0;32" calcMode="spline" keySplines="0.42 0 1 1" dur="1s"/>"#;
    assert_eq!(moved(bends, 0.5), Some(10));
    let added: &str = r#"<animateTransform attributeName="transform" type="translate" from="0" to="16" dur="1s" additive="sum"/>"#;
    let takes_place: &str = r#"<animateTransform attributeName="transform" type="translate" from="0" to="16" dur="1s"/>"#;
    assert_eq!(left_edge_of_square(r#"transform="translate(8 0)""#, added, 0.5), Some(16));
    assert_eq!(left_edge_of_square(r#"transform="translate(8 0)""#, takes_place, 0.5), Some(8));
    assert_eq!(left_edge_of_square(r#"transform="translate(8 0)""#, takes_place, 1.5), Some(8), "after the run the element's own transform is back");
    let fades: &str = r#"<animate attributeName="opacity" values="1;0;1" dur="1s" repeatCount="indefinite"/>"#;
    assert_eq!([0.1, 0.5, 3.9].map(|at| moved(fades, at)), [Some(0), None, Some(0)]);
    let hides: &str = r#"<set attributeName="opacity" to="0" begin="1s"/>"#;
    assert_eq!([0.5, 1.5, 60.0].map(|at| moved(hides, at)), [Some(0), None, None], "a `<set>` with no `dur` holds for good");
    // An element written elsewhere names the square by its id.
    let named: String = r##"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" viewBox="0 0 40 8" width="40" height="8"><rect id="box" width="8" height="8"/><animateTransform xlink:href="#box" attributeName="transform" type="translate" to="32" dur="1s"/></svg>"##.to_string();
    assert_eq!(row_drawn(&named, 1, 0.5, 4).iter().position(|alpha| *alpha > 127), Some(16));
}

/// A turn about a point written with `<animateTransform type="rotate">`
/// draws the same pixels as that turn written in CSS, at each time.
///
/// Needed because the two say the point differently: the element's
/// values carry it (`"90 16 16"`), CSS has `transform-origin`.
///
/// Red when the point is dropped, or the turn is mixed as two matrices,
/// which sees no turn from 0 to 360 degrees.
#[test]
fn a_turn_by_an_animation_element_is_drawn_as_that_turn_in_css() {
    let own: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="32" height="32"><rect x="14" y="2" width="4" height="12"><animateTransform attributeName="transform" type="rotate" from="0 16 16" to="360 16 16" dur="2s" repeatCount="indefinite"/></rect></svg>"##;
    let css: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 32 32" width="32" height="32"><style>@keyframes turn{to{transform:rotate(360deg)}}</style><rect x="14" y="2" width="4" height="12" style="transform-origin:16px 16px;animation:turn 2s linear infinite"/></svg>"##;
    for seconds in [0.0, 0.3, 0.5, 1.0, 1.7, 2.5] {
        for y in [4, 10, 16, 22, 28] {
            assert_eq!(row_drawn(own, 2, seconds, y), row_drawn(css, 2, seconds, y), "row {y} at {seconds} s");
        }
    }
    assert!(covered(&row_drawn(own, 2, 0.5, 32)) > 12, "at a quarter turn the bar lies along the middle row");
}

/// An `<animateMotion>` carries a square along its path: at one speed
/// unless it says otherwise, back and forth as `keyPoints` say, along a
/// path written elsewhere, round a curve, and before the element's own
/// transform.
///
/// Red when the path's corners get equal times with no `calcMode`
/// (these elements start `paced`), when `keyPoints` are ignored with
/// `calcMode="linear"`, or when the move is made inside the element's
/// own transform, which would scale the way with the element.
#[test]
fn an_animate_motion_carries_a_square_along_its_path() {
    let moved = |inside: &str, seconds: f32| left_edge_of_square("", inside, seconds);
    // 8 to the right, then 24 more: one speed puts the corner at a quarter of the time.
    let paced: &str = r#"<animateMotion path="M0 0h8h24" dur="1s"/>"#;
    assert_eq!([0.25, 0.5, 0.75].map(|at| moved(paced, at)), [Some(8), Some(16), Some(24)]);
    let by_commands: &str = r#"<animateMotion path="M0 0h8h24" dur="1s" calcMode="linear"/>"#;
    assert_eq!([0.25, 0.5, 0.75].map(|at| moved(by_commands, at)), [Some(4), Some(8), Some(20)]);
    let there_and_back: &str = r#"<animateMotion path="M0 0H32" dur="1s" calcMode="linear" keyPoints="0;1;0" keyTimes="0;0.5;1"/>"#;
    assert_eq!([0.25, 0.5, 0.75].map(|at| moved(there_and_back, at)), [Some(16), Some(32), Some(16)]);
    let points: &str = r#"<animateMotion values="0,0;8,0;32,0" dur="1s"/>"#;
    assert_eq!(moved(points, 0.5), Some(16));
    let two_points: &str = r#"<animateMotion from="8,0" to="24,0" dur="1s" fill="freeze"/>"#;
    assert_eq!([0.5, 2.0].map(|at| moved(two_points, at)), [Some(16), Some(24)]);
    let scaled: &str = r#"<animateMotion path="M0 0H32" dur="1s"/>"#;
    let row = |seconds: f32| row_drawn(&format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 8" width="40" height="8"><rect width="8" height="8" transform="scale(0.5)">{scaled}</rect></svg>"##), 1, seconds, 2);
    assert_eq!((row(0.5).iter().position(|alpha| *alpha > 127), covered(&row(0.5))), (Some(16), 4), "the way is not scaled, the square is");
    let named: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 8" width="40" height="8"><defs><path id="way" d="M0 0H32"/></defs><rect width="8" height="8"><animateMotion dur="1s"><mpath href="#way"/></animateMotion></rect></svg>"##;
    assert_eq!(row_drawn(named, 1, 0.5, 4).iter().position(|alpha| *alpha > 127), Some(16));
    // A quarter circle about (0, 16): half way is 45 degrees round, at
    // (11.3, 4.7), so row 8 is inside the square and starts at 11.
    let round: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40" width="40" height="40"><rect width="8" height="8"><animateMotion path="M0 0A16 16 0 0 1 16 16" dur="1s"/></rect></svg>"##;
    assert_eq!(row_drawn(round, 1, 0.5, 8).iter().position(|alpha| *alpha > 127), Some(11));
}

/// With `rotate="auto"` an element on a motion path points the way the
/// path goes: a bar that lies flat stands upright on a path that goes
/// down, and turns at once at a corner.
///
/// Red when the turn is left out, or when it is spread over the whole
/// line before a corner.
#[test]
fn an_animate_motion_turns_its_element_the_way_the_path_goes() {
    let bar = |inside: &str, seconds: f32, y: u32| -> usize {
        let svg: String = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40" width="40" height="40"><rect y="-1" width="8" height="2">{inside}</rect></svg>"##);
        covered(&row_drawn(&svg, 1, seconds, y))
    };
    // Right along y = 10 for 20, then down for 20.
    let flat: &str = r#"<animateMotion path="M10 10h20v20" dur="2s"/>"#;
    let turns: &str = r#"<animateMotion path="M10 10h20v20" dur="2s" rotate="auto"/>"#;
    assert_eq!([bar(flat, 0.5, 10), bar(turns, 0.5, 10), bar(turns, 0.9, 10)], [8, 8, 8], "going right the bar lies flat, up to the corner");
    assert_eq!([bar(flat, 1.5, 24), bar(turns, 1.5, 24)], [0, 2], "going down, the turned bar stands upright under its place");
    let back: &str = r#"<animateMotion path="M10 10h20v20" dur="2s" rotate="auto-reverse"/>"#;
    assert_eq!([bar(back, 1.5, 24), bar(back, 1.5, 16)], [0, 2], "turned about, the bar stands over its place");
    let fixed: &str = r#"<animateMotion path="M10 10h20v20" dur="2s" rotate="90"/>"#;
    assert_eq!(bar(fixed, 0.5, 14), 2, "a number of degrees turns the bar by that much all the way");
}

/// The color of the pixel (`x`, `y`) of `svg`, drawn at its own size at
/// `seconds` (`None`: at rest): red, green, blue and alpha, the color
/// multiplied by its alpha.
fn pixel_drawn(svg: &str, seconds: Option<f32>, x: u32, y: u32) -> [u8; 4] {
    let outlines: Outlines = svg_outlines(svg.as_bytes()).unwrap_or_else(|e| panic!("{}: {} {}", e.line, e.code, e.message));
    let (w, h) = (outlines.size[0] as u32, outlines.size[1] as u32);
    let pixels: Vec<u8> = gogo_text::OutlineDrawer::default().pixels(&outlines, w, h, gogo_ui::PictureLook { time: seconds.map(Seconds), ..gogo_ui::PictureLook::AT_REST }).to_vec();
    let at: usize = ((y * w + x) * 4) as usize;
    [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
}

/// Whether two colors are the same within one step of each number.
fn is_near(a: [u8; 4], b: [u8; 4]) -> bool {
    (0..4).all(|i| a[i].abs_diff(b[i]) <= 1)
}

/// A `fill`, a `stroke` or a `color` that an animation changes is drawn
/// in the color of the time, mixed in Oklab as every color of gogo is,
/// on each shape that takes the color: the element, and the shapes
/// inside it that have none of their own.
///
/// Red when the color is the middle of the sRGB numbers (what a browser
/// shows), when a shape with a color of its own changes too, or when
/// the picture at rest shows a color of the animation.
#[test]
fn a_color_that_an_animation_changes_is_drawn_mixed_in_oklab() {
    use gogo_ui::page::Color_Straight_Srgb_4xU8_RGBA as Rgba;
    let (red, green, blue) = ([255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]);
    let half: [u8; 4] = gogo_ui::color::mix_rgba(Rgba(red), Rgba(blue), 0.5).0;
    assert!(!is_near(half, [128, 0, 128, 255]), "Oklab's middle of red and blue is not sRGB's: {half:?}");
    let picture = |style: &str, shapes: &str| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 8" width="16" height="8"><style>{style}</style>{shapes}</svg>"##);
    // The element itself, next to a shape nothing changes.
    let own: String = picture("@keyframes c{from{fill:#f00}to{fill:#00f}}", r##"<rect width="8" height="8" fill="#f00" style="animation:c 1s linear both"/><rect x="8" width="8" height="8" fill="#0f0"/>"##);
    assert_eq!([pixel_drawn(&own, None, 4, 4), pixel_drawn(&own, Some(0.0), 4, 4), pixel_drawn(&own, Some(2.0), 4, 4)], [red, red, blue]);
    assert!(is_near(pixel_drawn(&own, Some(0.5), 4, 4), half), "{:?}", pixel_drawn(&own, Some(0.5), 4, 4));
    assert_eq!(pixel_drawn(&own, Some(0.5), 12, 4), green);
    // A group's color: the shape with none of its own takes it, from
    // the group's own color on (`to` alone).
    let around: String = picture("@keyframes c{to{fill:#00f}}", r##"<g fill="#f00" style="animation:c 1s linear both"><rect width="8" height="8"/><rect x="8" width="8" height="8" fill="#0f0"/></g>"##);
    assert!(is_near(pixel_drawn(&around, Some(0.5), 4, 4), half));
    assert_eq!([pixel_drawn(&around, Some(0.5), 12, 4), pixel_drawn(&around, None, 4, 4)], [green, red]);
    // `color`, which a `currentColor` inside reads.
    let current: String = picture("@keyframes c{to{color:#00f}}", r##"<g color="#f00" style="animation:c 1s linear both"><rect width="8" height="8" fill="currentColor"/></g>"##);
    assert!(is_near(pixel_drawn(&current, Some(0.5), 4, 4), half));
    // A line's color.
    let line: String = picture("@keyframes c{to{stroke:#00f}}", r##"<path d="M0 4H16" fill="none" stroke="#f00" stroke-width="8" style="animation:c 1s linear both"/>"##);
    assert!(is_near(pixel_drawn(&line, Some(0.5), 4, 4), half));
    // A paint's opacity: half of it at half time, over a color nothing
    // changes.
    let fades: String = picture("@keyframes o{to{fill-opacity:0}}", r##"<rect width="8" height="8" fill="#f00" style="animation:o 1s linear both"/>"##);
    assert!(is_near(pixel_drawn(&fades, Some(0.5), 4, 4), [128, 0, 0, 128]), "{:?}", pixel_drawn(&fades, Some(0.5), 4, 4));
    assert_eq!([pixel_drawn(&fades, None, 4, 4), pixel_drawn(&fades, Some(2.0), 4, 4)], [red, [0, 0, 0, 0]]);
    // SVG's own elements.
    let animate: String = picture("", r##"<rect width="8" height="8" fill="#f00"><animate attributeName="fill" values="#f00;#00f" dur="1s" fill="freeze"/></rect>"##);
    assert!(is_near(pixel_drawn(&animate, Some(0.5), 4, 4), half));
    assert_eq!(pixel_drawn(&animate, Some(2.0), 4, 4), blue);
    let set: String = picture("", r##"<rect width="8" height="8" fill="#f00"><set attributeName="fill" to="#00f" begin="0.5s"/></rect>"##);
    assert_eq!([pixel_drawn(&set, Some(0.25), 4, 4), pixel_drawn(&set, Some(0.75), 4, 4)], [red, blue]);
    // An element in the page's color: it goes to a written color and
    // back, and shows the page's color where nothing plays.
    let pulse: String = picture("@keyframes c{50%{fill:#00f}}", r##"<rect width="8" height="8" fill="currentColor" style="animation:c 2s linear"/>"##);
    let outlines: Outlines = svg_outlines(pulse.as_bytes()).expect("read");
    let in_color = |color: [u8; 4], seconds: Option<f32>| -> [u8; 4] {
        let pixels: Vec<u8> = gogo_text::OutlineDrawer::default().pixels(&outlines, 16, 8, gogo_ui::PictureLook { current_color: Some(Rgba(color)), time: seconds.map(Seconds) }).to_vec();
        [pixels[4 * (4 * 16 + 4)], pixels[4 * (4 * 16 + 4) + 1], pixels[4 * (4 * 16 + 4) + 2], pixels[4 * (4 * 16 + 4) + 3]]
    };
    assert_eq!([in_color(red, None), in_color(green, None), in_color(red, Some(1.0)), in_color(green, Some(0.0))], [red, green, blue, green]);
    assert!(is_near(in_color(red, Some(0.5)), half), "{:?}", in_color(red, Some(0.5)));
}

/// A shape's own numbers that an animation changes are drawn as the
/// shape of the time: a circle's radius and middle, a rectangle's
/// width, a path's `d`, a line's width and its dashes. Two animations
/// of one shape add up.
///
/// Red when a number is read and not played (the shape stays as
/// written), when a ring that starts at no size is left out of the
/// picture, or when the second animation of a shape takes the first
/// one's place.
#[test]
fn a_shapes_numbers_that_an_animation_changes_are_drawn_at_each_time() {
    let picture = |style: &str, shapes: &str| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40" width="40" height="40"><style>{style}</style>{shapes}</svg>"##);
    let across = |svg: &str, seconds: f32, y: u32| -> (Option<usize>, usize) {
        let row: Vec<u8> = row_drawn(svg, 1, seconds, y);
        (row.iter().position(|alpha| *alpha > 127), covered(&row))
    };
    // A ring that grows from nothing, by SVG's own element.
    let grows: String = picture("", r##"<circle cx="20" cy="20" r="0"><animate attributeName="r" from="0" to="16" dur="1s" fill="freeze"/></circle>"##);
    assert_eq!([across(&grows, 0.0, 20).1, across(&grows, 0.5, 20).1, across(&grows, 2.0, 20).1], [0, 16, 32]);
    // The radius and the middle by two CSS animations: both show.
    let both: String = picture("@keyframes far{to{cx:30px}} @keyframes big{to{r:8px}}", r##"<circle cx="10" cy="20" r="4" style="animation:far 1s linear both, big 1s linear both"/>"##);
    assert_eq!([across(&both, 0.0, 20), across(&both, 0.5, 20), across(&both, 1.0, 20)], [(Some(6), 8), (Some(14), 12), (Some(22), 16)]);
    // A rectangle's width, and its corners made round.
    let wide: String = picture("", r##"<rect y="16" width="8" height="8"><animate attributeName="width" values="8;32" dur="1s"/></rect>"##);
    assert_eq!([across(&wide, 0.5, 20), across(&wide, 1.5, 20)], [(Some(0), 20), (Some(0), 8)]);
    let round: String = picture("", r##"<rect y="16" width="16" height="8" rx="0"><animate attributeName="rx" from="0" to="4" dur="1s" fill="freeze"/></rect>"##);
    assert_eq!([across(&round, 0.0, 16).1, across(&round, 2.0, 16).1], [16, 12], "the top row loses two pixels at each round corner");
    // A path's `d`, by SVG's own element and by CSS.
    let morph: String = picture("", r##"<path d="M0 16H8V24H0Z"><animate attributeName="d" values="M0 16H8V24H0Z;M0 16H32V24H0Z" dur="1s"/></path>"##);
    let morph_css: String = picture(r##"@keyframes d{to{d:path("M0 16H32V24H0Z")}}"##, r##"<path d="M0 16H8V24H0Z" style="animation:d 1s linear both"/>"##);
    assert_eq!([across(&morph, 0.5, 20), across(&morph_css, 0.5, 20)], [(Some(0), 20), (Some(0), 20)]);
    // A line's width: row 24 is outside a line 2 wide along y = 20, and
    // inside one 10 wide.
    let thick: String = picture("@keyframes w{to{stroke-width:10px}}", r##"<path d="M0 20H40" fill="none" stroke="#000" stroke-width="2" style="animation:w 1s linear both"/>"##);
    assert_eq!([across(&thick, 0.0, 24).1, across(&thick, 1.0, 24).1], [0, 40]);
    // A line's dashes: from none of it to all of it.
    let dashes: String = picture("", r##"<path d="M0 20H40" fill="none" stroke="#000" stroke-width="8" stroke-dasharray="0 40"><animate attributeName="stroke-dasharray" values="0 40;40 0" dur="1s" fill="freeze"/></path>"##);
    assert_eq!([across(&dashes, 0.0, 20), across(&dashes, 0.5, 20), across(&dashes, 2.0, 20)], [(None, 0), (Some(0), 20), (Some(0), 40)]);
    // The line of a shape that changes follows it: a ring's line.
    let ring: String = picture("@keyframes big{to{r:12px}}", r##"<circle cx="20" cy="20" r="4" fill="none" stroke="#000" stroke-width="2" style="animation:big 1s linear both"/>"##);
    assert_eq!([across(&ring, 0.0, 20).0, across(&ring, 1.0, 20).0], [Some(15), Some(7)]);
}

/// Two shapes of a `d` made of other commands are refused with a code
/// and the element's line, as is a number on a group.
#[test]
fn a_shape_the_import_cannot_mix_is_refused() {
    let refused = |shapes: &str| svg_outlines(format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 40 40" width="40" height="40">{shapes}</svg>"##).as_bytes()).err().map(|e| (e.code, e.line));
    assert_eq!(refused("\n<path d=\"M0 0H8V8H0Z\"><animate attributeName=\"d\" to=\"M0 0C8 0 8 8 0 8Z\" dur=\"1s\"/></path>"), Some(("A0012".to_string(), 2)));
    assert_eq!(refused("\n<g><animate attributeName=\"stroke-width\" to=\"4\" dur=\"1s\"/><path d=\"M0 0H8\" stroke=\"#000\"/></g>"), Some(("A0012".to_string(), 2)));
    assert_eq!(refused("\n<circle r=\"4\"><animate attributeName=\"width\" to=\"4\" dur=\"1s\"/></circle>"), Some(("A0012".to_string(), 2)));
}

/// Animation elements that start each other move a square one after
/// the other: a chain once, a ring again and again, with a wait
/// between, and cut short by `end` and `repeatDur`.
///
/// Red when a start tied to another animation is read as the start of
/// the clock, when a ring plays once, or when an animation of a ring
/// that has ended hides the one that runs.
#[test]
fn animation_elements_that_start_each_other_run_in_turn() {
    let moved = |inside: &str, seconds: f32| left_edge_of_square("", inside, seconds);
    let go = |words: &str, from: u32, to: u32| format!(r#"<animateTransform attributeName="transform" type="translate" from="{from}" to="{to}" dur="1s" {words}/>"#);
    // One after the other, once: right, then on to the far end.
    let chain: String = go(r#"id="a" fill="freeze""#, 0, 8) + &go(r#"begin="a.end" fill="freeze""#, 8, 32);
    assert_eq!([0.5, 1.5, 2.5].map(|at| moved(&chain, at)), [Some(4), Some(20), Some(32)]);
    // A ring of two: each starts when the other ends, without end.
    let ring: String = go(r#"id="a" begin="0s; b.end""#, 0, 16) + &go(r#"id="b" begin="a.end""#, 16, 32);
    assert_eq!([0.5, 1.5, 2.5, 3.5, 20.5, 21.5].map(|at| moved(&ring, at)), [Some(8), Some(24), Some(8), Some(24), Some(8), Some(24)]);
    // Half a second after the other one starts, and after it ends.
    let waits: String = go(r#"id="a""#, 0, 8) + &go(r#"begin="a.begin+0.5s""#, 16, 32);
    assert_eq!([0.25, 1.0, 1.75].map(|at| moved(&waits, at)), [Some(2), Some(24), Some(0)]);
    let later: String = go(r#"id="a""#, 0, 8) + &go(r#"begin="a.end+0.5s""#, 16, 32);
    assert_eq!([1.25, 2.0].map(|at| moved(&later, at)), [Some(0), Some(24)]);
    // After the other has run twice.
    let counted: String = go(r#"id="a" repeatCount="3""#, 0, 8) + &go(r#"begin="a.repeat(2)""#, 16, 32);
    assert_eq!([1.5, 2.5].map(|at| moved(&counted, at)), [Some(4), Some(24)]);
    // Cut short: by a time, by another animation's start, by `repeatDur`.
    let cut: String = go(r#"repeatCount="indefinite" end="1.5s""#, 0, 16);
    assert_eq!([1.25, 1.75].map(|at| moved(&cut, at)), [Some(4), Some(0)]);
    let cut_by: String = go(r#"id="a" begin="2s""#, 32, 32) + &go(r#"repeatCount="indefinite" end="a.begin""#, 0, 16);
    assert_eq!([1.5, 2.5, 3.5].map(|at| moved(&cut_by, at)), [Some(8), Some(32), Some(0)]);
    let for_a_time: String = go(r#"repeatDur="1.5s" fill="freeze""#, 0, 16);
    assert_eq!([1.25, 9.0].map(|at| moved(&for_a_time, at)), [Some(4), Some(8)], "it stops half way through its second run, and stays there");
}

/// A file whose animations all wait for one event starts with the
/// picture's clock: the page plays it. A file where some wait and
/// others start by themselves is refused with a code and a line.
#[test]
fn a_start_on_an_event_is_the_start_of_the_pictures_clock() {
    let moved = |inside: &str, seconds: f32| left_edge_of_square("", inside, seconds);
    let on_click: &str = r#"<animateTransform id="a" attributeName="transform" type="translate" to="16" dur="1s" begin="click"/><animateTransform attributeName="transform" type="translate" from="16" to="32" dur="1s" begin="a.end"/>"#;
    assert_eq!([0.5, 1.5].map(|at| moved(on_click, at)), [Some(8), Some(24)]);
    let a_while_after: &str = r#"<animateTransform attributeName="transform" type="translate" to="16" dur="1s" begin="click+0.5s"/>"#;
    assert_eq!([0.25, 1.0].map(|at| moved(a_while_after, at)), [Some(0), Some(8)]);
    let refused = |inside: &str, style: &str| svg_outlines(format!("<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 40 8\" width=\"40\" height=\"8\"><style>{style}</style>\n<rect width=\"8\" height=\"8\">{inside}</rect>\n<circle r=\"2\" class=\"spins\"/></svg>").as_bytes()).err().map(|e| (e.code, e.line));
    let waits: &str = r#"<animate attributeName="opacity" to="0" dur="1s" begin="click"/>"#;
    assert_eq!(refused(&format!(r#"{waits}<animate attributeName="opacity" to="0" dur="1s"/>"#), ""), Some(("A0011".to_string(), 2)), "one waits, one starts by itself");
    assert_eq!(refused(&format!(r#"{waits}<animate attributeName="opacity" to="0" dur="1s" begin="mouseover"/>"#), ""), Some(("A0011".to_string(), 2)), "two events");
    assert_eq!(refused(waits, "@keyframes k{to{opacity:0}} .spins{animation:k 1s}"), Some(("A0011".to_string(), 3)), "a CSS animation starts by itself");
    assert_eq!(refused(r#"<animate attributeName="opacity" to="0" dur="1s" end="click"/>"#, ""), Some(("A0011".to_string(), 2)), "an end on an event");
}

/// The alpha of the pixel (`x`, `y`) of `svg`, drawn at its own size at
/// `seconds` with what a page gives its parts.
fn alpha_given(svg: &str, seconds: Option<f32>, given: &[PartGiven<'_>], x: u32, y: u32) -> u8 {
    let outlines: Outlines = svg_outlines(svg.as_bytes()).unwrap_or_else(|e| panic!("{}: {} {}", e.line, e.code, e.message));
    let (w, h) = (outlines.size[0] as u32, outlines.size[1] as u32);
    let pixels: Vec<u8> = gogo_text::OutlineDrawer::default().pixels_given(&outlines, w, h, gogo_ui::PictureLook { time: seconds.map(Seconds), ..gogo_ui::PictureLook::AT_REST }, given).to_vec();
    pixels[((y * w + x) * 4 + 3) as usize]
}

/// Every element of an SVG with an `id` is a part a page can fade,
/// turn, size and move: about its own middle, or about the point its
/// `transform-origin` writes. What a page gives a part's place takes
/// the place of what the file's own animation does to it, and a fade
/// alone leaves that animation as it is.
///
/// Red when an element with an `id` is not kept as a part, when a part
/// turns about the picture's corner, when a part inside another one is
/// not moved with it, or when the file's animation still moves a part
/// the page has placed.
#[test]
fn a_page_fades_turns_sizes_and_moves_the_parts_of_an_svg() {
    let svg: &str = r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 64 24" width="64" height="24">
<rect id="dot" x="4" y="8" width="8" height="8"/>
<g id="arm"><rect id="tip" x="20" y="10" width="12" height="4"/></g>
<rect id="hand" x="40" y="0" width="8" height="4" transform-origin="40 4"/>
<rect id="mover" x="52" y="16" width="4" height="4"><animateTransform attributeName="transform" type="translate" from="0 0" to="0 -16" dur="1s" fill="freeze"/></rect>
</svg>"##;
    let given = |id: &'static str, word: PartWord, value: f32| PartGiven { id, word, value };
    let alpha = |given: &[PartGiven<'_>], x: u32, y: u32| alpha_given(svg, None, given, x, y);
    // As written, when a page gives nothing.
    assert_eq!([alpha(&[], 8, 12), alpha(&[], 21, 12), alpha(&[], 44, 2)], [255, 255, 255]);
    // Faded.
    assert!(alpha(&[given("dot", PartWord::Opacity, 0.5)], 8, 12).abs_diff(128) <= 1);
    assert_eq!([alpha(&[given("dot", PartWord::Opacity, 0.0)], 8, 12), alpha(&[given("dot", PartWord::Opacity, 0.0)], 21, 12)], [0, 255], "only the part that is named");
    // Turned a quarter about its own middle (26, 12): it stands where it lay.
    let turned = [given("arm", PartWord::Rotate, 90.0)];
    assert_eq!([alpha(&turned, 21, 12), alpha(&turned, 26, 7), alpha(&turned, 26, 17)], [0, 255, 255]);
    // Half the size about its middle (8, 12), then wider only.
    let half = [given("dot", PartWord::Scale, 0.5)];
    assert_eq!([alpha(&half, 5, 12), alpha(&half, 8, 9), alpha(&half, 8, 12)], [0, 0, 255]);
    let wide = [given("dot", PartWord::Scale, 0.5), given("dot", PartWord::ScaleX, 1.0)];
    assert_eq!([alpha(&wide, 5, 12), alpha(&wide, 8, 9)], [255, 0]);
    // Moved, and a part inside it with it; the part inside moved on top.
    let moved = [given("arm", PartWord::TranslateY, 8.0)];
    assert_eq!([alpha(&moved, 26, 12), alpha(&moved, 26, 20)], [0, 255]);
    let both = [given("arm", PartWord::TranslateY, 8.0), given("tip", PartWord::TranslateX, -16.0)];
    assert_eq!([alpha(&both, 26, 20), alpha(&both, 10, 20)], [0, 255]);
    // Turned about the point its `transform-origin` writes: (40, 4).
    let about = [given("hand", PartWord::Rotate, 90.0)];
    assert_eq!([alpha(&about, 44, 2), alpha(&about, 42, 8)], [0, 255]);
    // A part the file moves: half way up at half a second.
    let at_half = |given: &[PartGiven<'_>], y: u32| alpha_given(svg, Some(0.5), given, 54, y);
    assert_eq!([at_half(&[], 18), at_half(&[], 10)], [0, 255]);
    let faded = [given("mover", PartWord::Opacity, 0.0)];
    assert_eq!([at_half(&faded, 18), at_half(&faded, 10)], [0, 0], "a fade leaves the file's move as it is");
    let placed = [given("mover", PartWord::TranslateX, 4.0)];
    assert_eq!([at_half(&placed, 10), alpha_given(svg, Some(0.5), &placed, 58, 18)], [0, 255], "a page's move takes the place of the file's");
    // A part the picture does not have is given nothing.
    assert_eq!(alpha(&[given("nobody", PartWord::Opacity, 0.0)], 8, 12), 255);
}

/// An SVG's `aria-label` is kept as the picture's words for a screen
/// reader, in outlines and in an SVG kept as pixels, and is read from
/// the bytes without their shapes.
///
/// Red when the import drops the words, or keeps words that are only
/// spaces.
#[test]
fn an_svgs_aria_label_is_the_pictures_name_for_a_screen_reader() {
    let svg = |label: &str| format!(r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 8 8" width="8" height="8"{label}><rect width="4" height="4"/></svg>"##);
    let named: Outlines = svg_outlines(svg(r#" aria-label=" A black square ""#).as_bytes()).expect("reads");
    assert_eq!(named.accessibility_name.as_deref(), Some("A black square"));
    assert_eq!(Outlines::accessibility_name_of(&named.to_bytes()), Ok(Some("A black square")));
    assert_eq!(svg_outlines(svg("").as_bytes()).expect("reads").accessibility_name, None);
    assert_eq!(svg_outlines(svg(r#" aria-label="  ""#).as_bytes()).expect("reads").accessibility_name, None);
    let kept = turbodot::import::svg_kept_as_picture(svg(r#" aria-label="A black square""#).as_bytes(), &[1.0]).expect("reads");
    assert_eq!(Outlines::accessibility_name_of(&kept.to_bytes()), Ok(Some("A black square")));
}
