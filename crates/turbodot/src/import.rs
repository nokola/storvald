//! The import: a program's asset files, as a person edits them, turned
//! into what the program carries. One library for the build
//! (`turbodot::build::pages`, through a build script) and for Storvald,
//! which imports a project's files while it runs, for its previews.
//!
//! Needed because a file an editor writes is not what a program should
//! read when it starts: an SVG is XML with styles, units and references
//! to resolve, and reading it takes a parser and a renderer. The import
//! does that once; a program you ship turns the cargo feature `import`
//! off and carries none of it.
//!
//! Today it imports SVG (`svg_outlines`, and `svg_kept_as_picture` for an
//! SVG the settings keep as a picture), with the settings of
//! `assets.toml` (`settings`). Its errors carry an `A` code, explained in
//! `docs/asset-errors.md`, and the line of the file they are about.

pub mod settings;
mod svg_motion;
mod svg_smil;

use std::io::Read;

use gogo_ui::Diagnostic;
use gogo_ui::outlines::motion::{Affine, FillId, Key, KeyColor, Motion, MotionTrack, PaintId, Part, PartId, PartPose, Pose, Seconds, StrokeId, Timing, TrackKeys, affine_of_steps};
use gogo_ui::outlines::{Cap, Circle, Command, Fill, Group, Join, LinearGradient, MAX_DASHES, MAX_KEYS, MAX_NESTING, MAX_PAINTS, MAX_PARTS, MAX_STEPS, MAX_TRACKS, Outlines, Paint, PastEnds, Path, Pixels, RadialGradient, Shape, Stops, Stroke, Verb};
use gogo_ui::page::Color_Straight_Srgb_4xU8_RGBA;
use usvg::tiny_skia_path::{self, PathSegment};
use usvg::{Node, Transform};

/// How much finer than the picture's own pixels a stroke's outline is
/// made: a stroke becomes a filled shape at the import, and its curves
/// stay smooth when the picture is shown up to this many times its own
/// size.
const STROKE_DETAIL: f32 = 16.0;

/// Every `A` code the import gives, with its one-line meaning. The
/// catalog (`docs/asset-errors.md`) has an entry for each: a test holds
/// the two together.
pub const CODES: &[(&str, &str)] = &[
    ("A0001", "a file the import can't read as an SVG"),
    ("A0002", "an SVG filter, which the import does not draw yet"),
    ("A0003", "text in an SVG"),
    ("A0004", "a picture inside an SVG"),
    ("A0005", "a mask in an SVG"),
    ("A0006", "a pattern in an SVG"),
    ("A0007", "a blend mode in an SVG"),
    ("A0008", "a clip shape made of shapes that overlap"),
    ("A0009", "an SVG read by a program built without the import"),
    ("A0010", "a PNG or JPEG file with no picture in it"),
    ("A0011", "a word of an SVG's own animation element the import does not read"),
    ("A0012", "a value of an SVG's CSS animation the import does not read"),
    ("A0013", "an animation that changes a property the import does not move"),
    ("A0014", "an animation that names keyframes the SVG does not have"),
    ("A0015", "an animation on an element that is not drawn where it is written"),
    ("A0016", "more parts, tracks or keys than a picture may have"),
    ("A0101", "an `assets.toml` that is not TOML"),
    ("A0102", "a name in `assets.toml` that is no setting"),
    ("A0103", "a setting's value it does not take"),
    ("A0104", "a `[[rule]]` or a `[file.\"…\"]` written wrong"),
    ("A0105", "a rule or a file's entry that matches no file"),
    ("A0106", "two files of `assets/` with one Rust name"),
];

/// An SVG file read into outlines: the shapes it draws, filled, with
/// every style, unit and transform worked out, in the picture's own
/// pixels. An element that a CSS animation moves becomes a part, its
/// shapes in its own space, with the tracks that move it.
///
/// Refuses, with the line of the element: an SVG filter, text, a picture
/// inside the SVG, a mask, a pattern, a blend mode, and a clip shape
/// made of shapes that overlap. Each would draw wrong or not at all. And
/// animation the import does not read (`svg_motion::plan`), which would
/// show still.
///
/// Returns the outlines, or the first error: a `Diagnostic` with an `A`
/// code and the SVG's line (0 when it has none), its file not named. A
/// caller names it (`Diagnostic::in_file`).
pub fn svg_outlines(svg: &[u8]) -> Result<Outlines, Diagnostic> {
    read_svg(svg).map(|read| read.outlines)
}

/// What `read_svg` makes of an SVG.
struct ReadSvg {
    outlines: Outlines,
    plan: svg_motion::Plan,
    /// For each part of `plan`, the part of `outlines` it became. `None`:
    /// the element is not drawn (`display: none`), so it is no part.
    part_ids: Vec<Option<PartId>>,
    /// The strokes whose dashes a track moves.
    dash_strokes: Vec<DashStroke>,
}

/// An SVG with its motion stopped at `time`: the SVG's own text, each
/// element that moves given the transform and the opacity it has then,
/// and no animation left in it.
///
/// Needed to check the import against another renderer: `resvg` draws no
/// animation, but it draws this text, and the pixels must be the ones
/// gogo draws for the SVG's outlines at that time.
///
/// A shape whose numbers an animation changes (`r`, `d`, `stroke-width`
/// and the like) is left as written: this text does not hold it at the
/// time.
///
/// Returns the text, or the import's error for the SVG.
pub fn svg_still_at(svg: &[u8], time: Seconds) -> Result<String, Diagnostic> {
    let ReadSvg { outlines, plan, part_ids, dash_strokes } = read_svg(svg)?;
    // Each part where its own transform is written, not in the picture.
    let mut motion: Motion = outlines.motion;
    for part in &mut motion.parts {
        part.to_parent = Affine::IDENTITY;
    }
    let mut pose: Pose = Pose::default();
    motion.pose_at(time, &mut pose);
    let mut text: String = plan.text;
    for (planned, id) in part_ids.iter().enumerate() {
        let PartPose { transform: Affine([a, b, c, d, e, f]), opacity } = id.and_then(|id| pose.parts.get(id.index()).copied()).unwrap_or(PartPose { transform: Affine::IDENTITY, opacity: 1.0 });
        // Where its dashes start, in the SVG's own units, for the element
        // to take from the `<g>` around it. An element that writes a
        // `stroke-dashoffset` of its own would keep that one: none of the
        // examples does.
        let dash: String = dash_strokes
            .iter()
            .find(|dash| dash.planned == planned)
            .and_then(|dash| Some(format!(" style=\"stroke-dashoffset:{}\"", pose.dash_offset(dash.stroke)? / dash.units)))
            .unwrap_or_default();
        text = text.replacen(&format!("<g id=\"{}\">", svg_motion::marker(planned)), &format!("<g transform=\"matrix({a} {b} {c} {d} {e} {f})\" opacity=\"{opacity}\"{dash}>"), 1);
    }
    if let Some([r, g, b]) = plan.current_color {
        text = text.replacen(&format!(" color=\"#{r:02x}{g:02x}{b:02x}\""), "", 1);
    }
    // Each color and opacity that an animation changes, in the place of
    // its stand-in: what its own tracks give it at the time, played as
    // paints of a picture with nothing else in it.
    let colors: usize = plan.colors.len();
    let color_tracks = plan.colors.iter().enumerate().flat_map(|(at, planned)| planned.tracks.iter().map(move |(timing, keys)| MotionTrack { timing: *timing, keys: TrackKeys::PaintColor(PaintId(at as u16), keys.clone()) }));
    let opacity_tracks = plan.opacities.iter().enumerate().flat_map(|(at, planned)| planned.tracks.iter().map(move |(timing, keys)| MotionTrack { timing: *timing, keys: TrackKeys::PaintOpacity(PaintId((colors + at) as u16), keys.clone()) }));
    let paints = Motion { parts: Vec::new(), tracks: color_tracks.chain(opacity_tracks).collect() };
    paints.pose_at(time, &mut pose);
    for (at, planned) in plan.colors.iter().enumerate() {
        let [r, g, b] = planned.stand_in;
        // The page's color is black here: what `resvg` draws
        // `currentColor` as when nothing gives it a color.
        let black = Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 255]);
        let [red, green, blue, alpha] = pose.paint(PaintId(at as u16)).color.map_or(planned.rest.with(black), |mix| mix.with(black)).0;
        text = text.replacen(&format!(":#{r:02x}{g:02x}{b:02x}"), &format!(":rgba({red},{green},{blue},{})", alpha as f32 / 255.0), 1);
    }
    for (at, planned) in plan.opacities.iter().enumerate() {
        let opacity: f32 = pose.paint(PaintId((colors + at) as u16)).opacity.unwrap_or(planned.rest);
        text = text.replacen(&format!("-opacity:{:.4}", planned.stand_in), &format!("-opacity:{opacity}"), 1);
    }
    Ok(text)
}

/// What moves in an SVG, as lines of text for a person: how long it
/// plays, then each element that moves with its line in the file and
/// each of its animations (`cargo turbodot assets motion`).
///
/// Needed so the person who placed an SVG sees what the import read of
/// its animation, without a program to play it in.
///
/// Returns the import's error for an SVG it refuses.
pub fn svg_motion_story(svg: &[u8]) -> Result<String, Diagnostic> {
    use gogo_ui::outlines::MotionEnd;
    use gogo_ui::outlines::motion::Direction;
    use std::fmt::Write as _;
    let ReadSvg { outlines, plan, part_ids, dash_strokes } = read_svg(svg)?;
    let mut story: String = format!("{} x {}: ", outlines.size[0], outlines.size[1]);
    story.push_str(&match outlines.motion_end() {
        None => "nothing moves".to_string(),
        Some(MotionEnd::At(end)) => format!("plays for {} s", end.0),
        Some(MotionEnd::Loops { from, every }) => format!("plays without end, the same again each {} s from {} s on", every.0, from.0),
        Some(MotionEnd::Never) => "plays without end".to_string(),
    });
    story.push('\n');
    let timing_words = |timing: &Timing, keys: usize| -> String {
        let mut words: String = format!("{} s a run", timing.length.0);
        if timing.delay.0 != 0.0 {
            let _ = write!(words, ", starts at {} s", timing.delay.0);
        }
        let _ = match timing.repeats {
            repeats if repeats.is_infinite() => write!(words, ", without end"),
            1.0 => write!(words, ", once"),
            repeats => write!(words, ", {repeats} times"),
        };
        words.push_str(match timing.direction {
            Direction::Forward => "",
            Direction::Backward => ", backward",
            Direction::ThereAndBack => ", there and back",
            Direction::BackAndThere => ", back and there",
        });
        let _ = write!(words, ", {keys} keys");
        words
    };
    for (planned_at, planned) in plan.parts.iter().enumerate() {
        let Some(part) = part_ids.get(planned_at).copied().flatten() else { continue };
        let _ = match planned.id.as_str() {
            "" => writeln!(story, "line {}:", planned.line),
            id => writeln!(story, "line {}, id \"{id}\":", planned.line),
        };
        for track in &outlines.motion.tracks {
            let (what, keys): (&str, usize) = match &track.keys {
                TrackKeys::PartTransform(of, keys) if *of == part => ("transform", keys.len()),
                TrackKeys::PartOpacity(of, keys) if *of == part => ("opacity", keys.len()),
                TrackKeys::StrokeDashOffset(of, keys) if dash_strokes.iter().any(|dash| dash.planned == planned_at && dash.stroke == *of) => ("stroke-dashoffset", keys.len()),
                _ => continue,
            };
            let _ = writeln!(story, "  {what}: {}", timing_words(&track.timing, keys));
        }
    }
    for planned in &plan.colors {
        let _ = writeln!(story, "line {}:", planned.line);
        for (timing, keys) in &planned.tracks {
            let _ = writeln!(story, "  {}: {}", planned.painted.color_name(), timing_words(timing, keys.len()));
        }
    }
    for planned in &plan.shapes {
        let _ = writeln!(story, "line {}:", planned.line);
        for track in &planned.tracks {
            let _ = writeln!(story, "  {}: {}", track.name, timing_words(&track.timing, track.keys.len()));
        }
    }
    for planned in &plan.opacities {
        let _ = writeln!(story, "line {}:", planned.line);
        for (timing, keys) in &planned.tracks {
            let _ = writeln!(story, "  {}: {}", planned.painted.opacity_name().unwrap_or(""), timing_words(timing, keys.len()));
        }
    }
    Ok(story)
}

fn read_svg(svg: &[u8]) -> Result<ReadSvg, Diagnostic> {
    let text: &str = std::str::from_utf8(svg).map_err(|_| Diagnostic::error("A0001", 0, "the file is not UTF-8 text, so it is not an SVG"))?;
    let document: roxmltree::Document = roxmltree::Document::parse(text).map_err(|e| Diagnostic::error("A0001", e.pos().row, format!("the file is not an SVG the import can read: {e}")))?;
    refuse_what_is_not_drawn(&document, false)?;
    let plan: svg_motion::Plan = svg_motion::plan(text, &document)?;
    let tree: usvg::Tree = usvg::Tree::from_str(&plan.text, &usvg::Options::default(), &usvg::Resolvers::default()).map_err(|e| Diagnostic::error("A0001", 0, format!("the file is not an SVG the import can read: {e}")))?;
    let size = tree.size();
    // The view box's own width and height: what a `transform-origin` in
    // percent is a share of.
    let view_box: Option<Vec<f32>> = document.root_element().attribute("viewBox").map(|v| v.split([' ', ',']).filter_map(|n| n.trim().parse().ok()).collect());
    let view_size: [f32; 2] = match view_box.as_deref() {
        Some([_, _, w, h]) => [*w, *h],
        _ => [size.width(), size.height()],
    };
    let mut walk = Walk { lines: Lines { document: &document }, plan: &plan, current_color: plan.current_color.map(|[r, g, b]| usvg::Color::new_rgb(r, g, b)), view_size, commands: Vec::new(), motion: Motion::default(), part_ids: vec![None; plan.parts.len()], part_depth: 0, dash_tracks: Vec::new(), dash_planned: 0, dash_strokes: Vec::new(), strokes: 0, tracked_paints: Vec::new(), fills: 0, key_paths: std::collections::HashMap::new(), open_ids: Vec::new() };
    key_paths(tree.root(), false, &mut walk.key_paths);
    walk.group(tree.root(), Transform::identity(), Transform::identity())?;
    let Walk { commands, motion, part_ids, dash_strokes, .. } = walk;
    let (mut open, mut deepest): (usize, usize) = (0, 0);
    for command in &commands {
        match command {
            Command::Group(_) | Command::Part(_) => open += 1,
            Command::End => open -= 1,
            Command::Fill(_) | Command::Stroke(_) | Command::Pixels(_) => {}
        }
        deepest = deepest.max(open);
    }
    let most_keys: usize = motion
        .tracks
        .iter()
        .map(|t| match &t.keys {
            TrackKeys::PartTransform(_, keys) => keys.len(),
            TrackKeys::PartOpacity(_, keys) | TrackKeys::StrokeDashOffset(_, keys) | TrackKeys::PaintOpacity(_, keys) | TrackKeys::StrokeWidth(_, keys) => keys.len(),
            TrackKeys::PaintColor(_, keys) => keys.len(),
            TrackKeys::FillPoints(_, keys) | TrackKeys::StrokePoints(_, keys) | TrackKeys::StrokeDashes(_, keys) => keys.len(),
        })
        .max()
        .unwrap_or(0);
    let most_steps: usize = motion.tracks.iter().filter_map(|t| if let TrackKeys::PartTransform(_, keys) = &t.keys { keys.iter().map(|k| k.value.len()).max() } else { None }).max().unwrap_or(0);
    for (what, count, most) in [("groups and animated elements inside each other", deepest, MAX_NESTING), ("animated properties", motion.tracks.len(), MAX_TRACKS), ("keyframes in one animation", most_keys, MAX_KEYS), ("functions in one `transform`", most_steps, MAX_STEPS)] {
        if count > most {
            return Err(Diagnostic::error("A0016", 0, format!("{count} {what}: a picture holds {most} at most")));
        }
    }
    Ok(ReadSvg { outlines: Outlines { size: [size.width(), size.height()], commands, motion, accessibility_name: accessibility_name_of(&document) }, plan, part_ids, dash_strokes })
}

/// What a program carries for the picture file `file`, read from the
/// disk, with its import settings (`None`: TurboDot's defaults): an
/// SVG's outlines, or its pixels when the settings keep it as a picture.
/// `None`: the file is carried as it is (a PNG, a JPEG), once its first bytes
/// say that it is a picture. The build calls it for each picture a page names
/// (`gogo_ui::BuildOptions::import`).
///
/// Returns the bytes, or the import's error with the file's line.
pub fn import_picture(file: &std::path::Path, settings: Option<&settings::AssetSettings>) -> Option<Result<Vec<u8>, Diagnostic>> {
    let is_svg: bool = file.extension().is_some_and(|e| e.eq_ignore_ascii_case("svg"));
    if !is_svg {
        let has_picture: bool = !file.extension().is_some_and(|e| ["png", "jpg", "jpeg"].iter().any(|one| e.eq_ignore_ascii_case(one))) || starts_as_picture(file);
        return (!has_picture).then(|| Err(Diagnostic::error("A0010", 0, "no picture can be read from the file: it is empty, damaged, or another kind of file")));
    }
    let svg: Vec<u8> = match std::fs::read(file) {
        Ok(svg) => svg,
        Err(e) => return Some(Err(Diagnostic::error("A0001", 0, format!("the file can't be read: {e}")))),
    };
    Some(match settings {
        Some(s) if s.svg.value == settings::SvgAs::Picture => svg_kept_as_picture(&svg, &s.picture_scales.value).map(|picture| picture.to_bytes()),
        _ => svg_outlines_bytes(&svg),
    })
}

/// Whether the start of a PNG or JPEG file says how big its picture is. True for
/// a WebP or a BMP with the ending of another: a program can read those too.
///
/// Needed so that a damaged file fails the build with its name. In the program
/// it is an empty place on the page.
fn starts_as_picture(file: &std::path::Path) -> bool {
    // Behind a photo's own notes and its small preview (64 KB each).
    const LONGEST_START: u64 = 1 << 20;
    let mut start: Vec<u8> = Vec::new();
    let is_read: bool = std::fs::File::open(file).and_then(|file| file.take(LONGEST_START).read_to_end(&mut start)).is_ok();
    is_read && (gogo_ui::atlas::picture_size(&start).is_some() || start.starts_with(b"RIFF") || start.starts_with(b"BM"))
}

/// The Rust names of a program's `assets/` files (`assets::icons::FOLDER`
/// for `icons/folder.svg`): a module for each folder in lowercase, a
/// constant for each file in capitals, each run of other characters one
/// `_` (`Storvald - System Active GOOD.mp3` is `STORVALD_SYSTEM_ACTIVE_GOOD`).
///
/// Returns each name with its asset, or an error for two files of one
/// folder with one name (`save.png` and `save.svg`).
pub fn asset_names(assets: &settings::AssetFolder) -> Result<Vec<(String, gogo_ui::AssetName)>, Vec<Diagnostic>> {
    let mut names: Vec<(String, gogo_ui::AssetName)> = Vec::new();
    let mut files_of: std::collections::HashMap<String, &str> = std::collections::HashMap::new();
    let mut errors: Vec<Diagnostic> = Vec::new();
    for inside in assets.files() {
        let (folder, file): (&str, &str) = inside.rsplit_once('/').unwrap_or(("", inside));
        let stem: &str = file.rsplit_once('.').map_or(file, |(stem, _)| stem);
        let mut modules: Vec<String> = folder.split('/').filter(|f| !f.is_empty()).map(|f| rust_word(f, false)).collect();
        modules.push(rust_word(stem, true));
        let name: String = modules.join("::");
        if let Some(other) = files_of.insert(name.clone(), inside) {
            errors.push(Diagnostic::error("A0106", 0, format!("`{other}` and `{inside}` would both be `assets::{name}` — rename one")).in_file(&assets.root().join(inside).display().to_string()));
            continue;
        }
        let res: String = format!("res://assets/{inside}");
        let asset: gogo_ui::AssetName = match settings::kind_of(file) {
            Some(settings::AssetKind::Picture) => gogo_ui::AssetName::Picture(res),
            _ => gogo_ui::AssetName::Bytes(res),
        };
        names.push((name, asset));
    }
    if errors.is_empty() { Ok(names) } else { Err(errors) }
}

/// The Rust code of how a program's pictures load, as a build writes it
/// beside its pages: `PICTURE_LOADS` (`turbodot::PictureLoads`), with
/// each picture of `assets/` that is `loading = "lazy"` or in a
/// `load_group`, and a module `load_groups` with each group's Rust name,
/// its name in capitals (`load_groups::FOREST` for `load_group =
/// "forest"`).
///
/// Needed so code names a group in Rust: a group renamed in
/// `assets.toml` is a build error where code asks for it.
///
/// Gotcha: `loading` and `load_group` are for pictures. A sound's are
/// read, shown by `why`, and not used: a sound is read from the
/// program's file when it plays.
pub fn picture_loads_code(assets: &settings::AssetFolder) -> String {
    let mut loads: Vec<(&str, gogo_ui::prop::Loading, Option<String>)> = Vec::new();
    for inside in assets.files() {
        let file: &str = inside.rsplit_once('/').map_or(inside.as_str(), |(_, file)| file);
        if settings::kind_of(file) != Some(settings::AssetKind::Picture) {
            continue;
        }
        let settings: settings::AssetSettings = assets.settings_of(inside);
        if settings.loading.value == gogo_ui::prop::Loading::Lazy || settings.load_group.value.is_some() {
            loads.push((inside, settings.loading.value, settings.load_group.value));
        }
    }
    let mut groups: Vec<&str> = loads.iter().filter_map(|(_, _, group)| group.as_deref()).collect();
    groups.sort_unstable();
    groups.dedup();
    let mut code: String = String::from("/// How the pictures of `assets/` load, as their `assets.toml` says: each one that is `loading = \"lazy\"` or in a `load_group`, and the load groups.\npub static PICTURE_LOADS: turbodot::PictureLoads = turbodot::PictureLoads { pictures: &[");
    for (inside, loading, group) in &loads {
        let loading: &str = match loading {
            gogo_ui::prop::Loading::Lazy => "Lazy",
            gogo_ui::prop::Loading::Eager => "Eager",
        };
        let group: String = match group {
            Some(name) => format!("Some(turbodot::LoadGroup::from_index({}))", groups.iter().position(|group| group == name).unwrap_or(0)),
            None => "None".to_string(),
        };
        code.push_str(&format!("({:?}, turbodot::PictureLoad {{ loading: turbodot::gogo::prop::Loading::{loading}, load_group: {group} }}), ", format!("res://assets/{inside}")));
    }
    code.push_str("], groups: &[");
    for group in &groups {
        code.push_str(&format!("{group:?}, "));
    }
    code.push_str("] };\n\n");
    if !groups.is_empty() {
        code.push_str("/// The program's load groups by name (`assets.toml`'s `load_group = \"forest\"` is `FOREST`): what `host.assets.load_group` takes.\n#[allow(dead_code)]\npub mod load_groups {\n");
        for (index, group) in groups.iter().enumerate() {
            code.push_str(&format!("    /// `load_group = {group:?}`\n    pub const {}: turbodot::LoadGroup = turbodot::LoadGroup::from_index({index});\n", group.to_ascii_uppercase()));
        }
        code.push_str("}\n\n");
    }
    code
}

/// `word` as a Rust name: capitals for a constant, else lowercase; each
/// run of characters that are not letters or digits one `_`; a digit
/// first gets a `_` before it, and a word Rust keeps for itself an `r#`.
fn rust_word(word: &str, is_constant: bool) -> String {
    let mut out: String = String::with_capacity(word.len());
    for c in word.chars() {
        if c.is_ascii_alphanumeric() {
            out.push(if is_constant { c.to_ascii_uppercase() } else { c.to_ascii_lowercase() });
        } else if !out.ends_with('_') {
            out.push('_');
        }
    }
    let out: String = out.trim_matches('_').to_string();
    if out.is_empty() || out.starts_with(|c: char| c.is_ascii_digit()) {
        return format!("_{out}");
    }
    const KEYWORDS: &[&str] = &["as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn", "for", "gen", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "try", "typeof", "unsized", "virtual", "yield"];
    if KEYWORDS.contains(&out.as_str()) { format!("r#{out}") } else { out }
}

/// `svg_outlines`, as the bytes a program carries.
pub fn svg_outlines_bytes(svg: &[u8]) -> Result<Vec<u8>, Diagnostic> {
    svg_outlines(svg).map(|outlines| outlines.to_bytes())
}

/// An SVG kept as a picture (`svg = "picture"`): drawn into pixels by
/// `resvg` at each of `scales` times its own size, filters and all. Its
/// own size stays the SVG's, so a box that hugs it is as big as with
/// outlines; the text engine scales the nearest pixels to the size shown.
///
/// Refuses text and a picture inside the SVG, as outlines do: neither is
/// drawn without fonts and decoders the import does not carry.
///
/// Returns the picture, or why the SVG did not draw: a `Diagnostic` with
/// an `A` code.
pub fn svg_kept_as_picture(svg: &[u8], scales: &[f32]) -> Result<Outlines, Diagnostic> {
    let text: &str = std::str::from_utf8(svg).map_err(|_| Diagnostic::error("A0001", 0, "the file is not UTF-8 text, so it is not an SVG"))?;
    let document: roxmltree::Document = roxmltree::Document::parse(text).map_err(|e| Diagnostic::error("A0001", e.pos().row, format!("the file is not an SVG the import can read: {e}")))?;
    refuse_what_is_not_drawn(&document, true)?;
    let tree: usvg::Tree = usvg::Tree::from_str(text, &usvg::Options::default(), &usvg::Resolvers::default()).map_err(|e| Diagnostic::error("A0001", 0, format!("the file is not an SVG the import can read: {e}")))?;
    let size = tree.size();
    let mut sizes: Vec<Pixels> = Vec::with_capacity(scales.len());
    for scale in scales {
        let (w, h): (u32, u32) = ((size.width() * scale).round().max(1.0) as u32, (size.height() * scale).round().max(1.0) as u32);
        let mut pixmap = resvg::tiny_skia::Pixmap::new(w, h).ok_or_else(|| Diagnostic::error("A0001", 0, format!("the picture would be {w}x{h} pixels, too big to draw")))?;
        resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(w as f32 / size.width(), h as f32 / size.height()), &mut pixmap.as_mut());
        sizes.push(Pixels { size: [w, h], rgba: pixmap.take() });
    }
    sizes.sort_by_key(|p| p.size[0]);
    Ok(Outlines { accessibility_name: accessibility_name_of(&document), ..Outlines::still([size.width(), size.height()], vec![Command::Pixels(sizes)]) })
}

/// What an SVG says it shows, in words: the `aria-label` of its `<svg>`.
/// An `Image` that shows it is told to a screen reader by these words
/// (`Outlines::accessibility_name`).
///
/// Returns `None` for an SVG with no such words.
fn accessibility_name_of(document: &roxmltree::Document) -> Option<String> {
    document.root_element().attribute("aria-label").map(str::trim).filter(|name| !name.is_empty()).map(str::to_string)
}

/// Finds an element's line in the SVG's text, by its `id`.
struct Lines<'a, 'input> {
    document: &'a roxmltree::Document<'input>,
}

impl Lines<'_, '_> {
    /// The line of the element whose `id` is `id`: 0 when no element
    /// has it (usvg made the element, or it has no id).
    fn of_id(&self, id: &str) -> u32 {
        if id.is_empty() {
            return 0;
        }
        self.document.descendants().find(|n| n.attribute("id") == Some(id)).map_or(0, |n| line_of(self.document, n))
    }
}

fn line_of(document: &roxmltree::Document, node: roxmltree::Node) -> u32 {
    document.text_pos_at(node.range().start).row
}

/// The value of a presentation property on `node`: its attribute, or
/// its `style=`'s declaration of the same name.
fn property<'a>(node: roxmltree::Node<'a, '_>, name: &str) -> Option<&'a str> {
    if let Some(value) = node.attribute(name) {
        return Some(value);
    }
    let style: &str = node.attribute("style")?;
    style.split(';').find_map(|declaration| {
        let (key, value) = declaration.split_once(':')?;
        (key.trim() == name).then(|| value.trim())
    })
}

/// Refuses, with its line, the first element the outlines can't hold:
/// usvg would read it, and drawing would leave it out or draw it wrong.
/// `is_picture`: the SVG is kept as a picture, drawn by resvg, which
/// draws all but text and pictures inside it.
fn refuse_what_is_not_drawn(document: &roxmltree::Document, is_picture: bool) -> Result<(), Diagnostic> {
    for node in document.descendants().filter(|n| n.is_element()) {
        let line: u32 = line_of(document, node);
        let tag: &str = node.tag_name().name();
        match tag {
            "text" => return Err(Diagnostic::error("A0003", line, "`<text>`: an SVG's text is not drawn — turn the text into outlines in your editor (in Inkscape, Path > Object to Path; in Figma, Outline stroke and Flatten)")),
            "image" => return Err(Diagnostic::error("A0004", line, "`<image>`: a picture inside an SVG is not drawn — show it with an `Image` of its own")),
            "foreignObject" => return Err(Diagnostic::error("A0004", line, "`<foreignObject>`: what an SVG holds that is not SVG is not drawn")),
            _ => {}
        }
        if is_picture {
            continue;
        }
        if property(node, "filter").is_some_and(|v| v != "none") {
            return Err(Diagnostic::error("A0002", line, format!("`filter` on `<{tag}>`: SVG filters (a blur, a shadow) are not drawn yet — remove it, or keep this SVG as a picture (`svg = \"picture\"` in `assets.toml`)")));
        }
        if property(node, "mask").is_some_and(|v| v != "none") {
            return Err(Diagnostic::error("A0005", line, format!("`mask` on `<{tag}>`: a mask is not drawn — use a `clip-path`, or keep this SVG as a picture (`svg = \"picture\"` in `assets.toml`)")));
        }
        if property(node, "mix-blend-mode").is_some_and(|v| v != "normal") {
            return Err(Diagnostic::error("A0007", line, format!("`mix-blend-mode` on `<{tag}>`: a blend mode is not drawn — keep this SVG as a picture (`svg = \"picture\"` in `assets.toml`)")));
        }
    }
    Ok(())
}

/// usvg's transform as outlines carry one.
fn affine(t: Transform) -> Affine {
    Affine([t.sx, t.ky, t.kx, t.sy, t.tx, t.ty])
}

/// A track that moves where the dashes of a line start: when, and the
/// keys in the units the SVG writes.
type DashTrack = (Timing, Vec<Key<f32>>);

/// Turns usvg's tree of an SVG into commands, and the elements that move
/// into parts with their tracks.
struct Walk<'a, 'input> {
    lines: Lines<'a, 'input>,
    plan: &'a svg_motion::Plan,
    /// The color `currentColor` reads as in the tree
    /// (`svg_motion::Plan::current_color`).
    current_color: Option<usvg::Color>,
    /// The width and height of the SVG's view box.
    view_size: [f32; 2],
    commands: Vec<Command>,
    motion: Motion,
    /// `ReadSvg::part_ids`.
    part_ids: Vec<Option<PartId>>,
    /// How many parts are open around what is walked.
    part_depth: usize,
    /// The `stroke-dashoffset` tracks of the nearest part around what is
    /// walked that has any, in the SVG's units, with that part's place
    /// in `Plan::parts`. Every stroke inside takes them: the property is
    /// inherited.
    dash_tracks: Vec<DashTrack>,
    dash_planned: usize,
    /// `ReadSvg::dash_strokes`.
    dash_strokes: Vec<DashStroke>,
    /// How many strokes are kept as strokes so far.
    strokes: u16,
    /// The paints that tracks change, in the order of their `PaintId`:
    /// which of `Plan::colors` and of `Plan::opacities` each takes, and
    /// its own color and opacity. Shapes with the same four share one.
    tracked_paints: Vec<(Option<usize>, Option<usize>, KeyColor, u32)>,
    /// How many fills the picture has so far: the `FillId` of the next.
    fills: usize,
    /// The outline of each copy of a shape whose numbers change, by the
    /// copy's id (`svg_motion::key_copy_id`).
    key_paths: std::collections::HashMap<String, tiny_skia_path::Path>,
    /// The `id` of each part open around what is walked, empty for one
    /// with none.
    open_ids: Vec<&'a str>,
}

/// How many parts may be open inside each other for an element to be a
/// part by its `id` alone. Needed so a file with ids nested deep, which
/// was read before every id was a part, still is: `MAX_NESTING` counts
/// parts and groups together.
const MAX_NAMED_PARTS_INSIDE_EACH_OTHER: usize = 16;

/// What `usvg` made of an element with an `id`.
enum NamedNode<'tree> {
    Group(&'tree usvg::Group),
    Path(&'tree usvg::Path),
}

/// Collects the outline `usvg` gives each copy of a shape inside the
/// group `svg_motion::KEY_COPIES_MARKER`, by the copy's id.
fn key_paths(group: &usvg::Group, is_inside: bool, found: &mut std::collections::HashMap<String, tiny_skia_path::Path>) {
    for node in group.children() {
        match node {
            Node::Group(inner) => key_paths(inner, is_inside || inner.id() == svg_motion::KEY_COPIES_MARKER, found),
            Node::Path(path) if is_inside => {
                found.insert(path.id().to_string(), path.data().clone());
            }
            _ => {}
        }
    }
}

/// A `stroke-dasharray` as written (`4 2`, `1, 150`), in the SVG's
/// units: an odd count of numbers twice over, as SVG reads one.
///
/// Returns `None` for `none` and for what is no list of numbers.
fn dashes_of(written: &str) -> Option<Vec<f32>> {
    let numbers: Vec<f32> = written.split([' ', ',', '\t', '\n']).filter(|word| !word.is_empty()).map(|word| word.strip_suffix("px").unwrap_or(word).parse::<f32>().ok().filter(|dash| *dash >= 0.0)).collect::<Option<Vec<f32>>>()?;
    match numbers.len() {
        0 => None,
        count if count % 2 == 1 => Some(numbers.iter().chain(&numbers).copied().collect()),
        _ => Some(numbers),
    }
}

impl Walk<'_, '_> {
    /// The paint of a shape whose color or opacity an animation
    /// changes: one that `usvg` gave a stand-in of `Plan::colors` or of
    /// `Plan::opacities`. The first shape of a paint brings the paint's
    /// tracks into the picture's motion.
    ///
    /// Returns `None` for a shape no animation paints.
    fn tracked_paint(&mut self, paint: &usvg::Paint, opacity: f32, line: u32) -> Result<Option<Paint>, Diagnostic> {
        let plan: &svg_motion::Plan = self.plan;
        let stands_for = |c: &usvg::Color| plan.colors.iter().position(|planned| planned.stand_in == [c.red, c.green, c.blue]);
        let color_at: Option<usize> = match paint {
            usvg::Paint::Color(c) => stands_for(c),
            usvg::Paint::LinearGradient(gradient) if gradient.stops().iter().any(|stop| stands_for(&stop.color()).is_some()) => return Err(Diagnostic::error("A0012", line, "a gradient with a stop in a color that an animation changes: the import changes the color of a shape, not of a gradient's stop")),
            usvg::Paint::RadialGradient(gradient) if gradient.stops().iter().any(|stop| stands_for(&stop.color()).is_some()) => return Err(Diagnostic::error("A0012", line, "a gradient with a stop in a color that an animation changes: the import changes the color of a shape, not of a gradient's stop")),
            _ => None,
        };
        let opacity_at: Option<usize> = plan.opacities.iter().position(|planned| (planned.stand_in - opacity).abs() < 2e-5);
        if color_at.is_none() && opacity_at.is_none() {
            return Ok(None);
        }
        let color: KeyColor = match (color_at, paint) {
            (Some(at), _) => plan.colors[at].rest,
            (None, usvg::Paint::Color(c)) if Some(*c) == self.current_color => KeyColor::Current,
            (None, usvg::Paint::Color(c)) => KeyColor::Written(Color_Straight_Srgb_4xU8_RGBA([c.red, c.green, c.blue, 255])),
            _ => return Err(Diagnostic::error("A0012", line, "an animated `fill-opacity` or `stroke-opacity` on a shape painted with a gradient: the import changes the opacity of a color")),
        };
        let opacity: f32 = opacity_at.map_or(opacity, |at| plan.opacities[at].rest).clamp(0.0, 1.0);
        let wanted = (color_at, opacity_at, color, opacity.to_bits());
        let id: usize = match self.tracked_paints.iter().position(|tracked| *tracked == wanted) {
            Some(id) => id,
            None => {
                if self.tracked_paints.len() >= MAX_PAINTS {
                    return Err(Diagnostic::error("A0016", line, format!("more than {MAX_PAINTS} colors that animations change: a picture holds {MAX_PAINTS} at most")));
                }
                let id = PaintId(self.tracked_paints.len() as u16);
                self.tracked_paints.push(wanted);
                if let Some(at) = color_at {
                    self.motion.tracks.extend(plan.colors[at].tracks.iter().map(|(timing, keys)| MotionTrack { timing: *timing, keys: TrackKeys::PaintColor(id, keys.clone()) }));
                }
                if let Some(at) = opacity_at {
                    self.motion.tracks.extend(plan.opacities[at].tracks.iter().map(|(timing, keys)| MotionTrack { timing: *timing, keys: TrackKeys::PaintOpacity(id, keys.clone()) }));
                }
                id.index()
            }
        };
        Ok(Some(Paint::Tracked { paint: PaintId(id as u16), color, opacity }))
    }
}

/// A stroke whose dashes a track moves: which part of `Plan::parts` its
/// track is written on, which stroke of the picture it is, and how many
/// of the picture's units one unit of the SVG's `stroke-dashoffset` is.
struct DashStroke {
    planned: usize,
    stroke: StrokeId,
    units: f32,
}

/// How long a path is, in its own space, with each curve measured as 128
/// straight pieces: near enough that a dash ends within a hundredth of a
/// pixel of where `usvg` ends it.
fn length_of(data: &tiny_skia_path::Path) -> f32 {
    const PIECES: usize = 128;
    let far = |a: tiny_skia_path::Point, b: tiny_skia_path::Point| (b.x - a.x).hypot(b.y - a.y);
    let (mut start, mut at) = (tiny_skia_path::Point::zero(), tiny_skia_path::Point::zero());
    let mut length: f32 = 0.0;
    for segment in data.segments() {
        match segment {
            PathSegment::MoveTo(p) => (start, at) = (p, p),
            PathSegment::LineTo(p) => {
                length += far(at, p);
                at = p;
            }
            PathSegment::QuadTo(c, p) => {
                let mut before = at;
                for piece in 1..=PIECES {
                    let t: f32 = piece as f32 / PIECES as f32;
                    let u: f32 = 1.0 - t;
                    let on = tiny_skia_path::Point::from_xy(u * u * at.x + 2.0 * u * t * c.x + t * t * p.x, u * u * at.y + 2.0 * u * t * c.y + t * t * p.y);
                    length += far(before, on);
                    before = on;
                }
                at = p;
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let mut before = at;
                for piece in 1..=PIECES {
                    let t: f32 = piece as f32 / PIECES as f32;
                    let u: f32 = 1.0 - t;
                    let on = tiny_skia_path::Point::from_xy(
                        u * u * u * at.x + 3.0 * u * u * t * c1.x + 3.0 * u * t * t * c2.x + t * t * t * p.x,
                        u * u * u * at.y + 3.0 * u * u * t * c1.y + 3.0 * u * t * t * c2.y + t * t * t * p.y,
                    );
                    length += far(before, on);
                    before = on;
                }
                at = p;
            }
            PathSegment::Close => {
                length += far(at, start);
                at = start;
            }
        }
    }
    length
}

impl<'a> Walk<'a, '_> {
    /// The commands that draw `group` and what it holds. `transform`:
    /// from the group's parent to the space its shapes are kept in, the
    /// picture's pixels or the part around it. `to_picture`: from the
    /// group's parent to the picture's pixels with every part at rest,
    /// for how fine a stroke's outline is made.
    fn group(&mut self, group: &usvg::Group, transform: Transform, to_picture: Transform) -> Result<(), Diagnostic> {
        // The copies of shapes whose numbers change: read, not drawn.
        if group.id() == svg_motion::KEY_COPIES_MARKER {
            return Ok(());
        }
        if let Some((at, planned)) = svg_motion::part_of_marker(group.id()).and_then(|at| Some((at, self.plan.parts.get(at)?))) {
            self.part_ids[at] = Some(PartId(self.motion.parts.len() as u16));
            return self.part(group, planned, transform, to_picture);
        }
        if let Some(named) = self.named(group.id()) {
            return self.named_part(NamedNode::Group(group), named, transform, to_picture);
        }
        let transform: Transform = transform.pre_concat(group.transform());
        let to_picture: Transform = to_picture.pre_concat(group.transform());
        if !group.filters().is_empty() {
            return Err(Diagnostic::error("A0002", self.lines.of_id(group.id()), "an SVG filter is not drawn yet"));
        }
        if group.mask().is_some() {
            return Err(Diagnostic::error("A0005", self.lines.of_id(group.id()), "a mask is not drawn"));
        }
        if group.blend_mode() != usvg::BlendMode::Normal {
            return Err(Diagnostic::error("A0007", self.lines.of_id(group.id()), "a blend mode is not drawn"));
        }
        // A group is drawn on its own, then shown through its opacity and
        // clip, only when it has either: otherwise its shapes are drawn
        // straight onto the picture, which is the same and costs nothing.
        let opacity: f32 = group.opacity().get();
        let mut ends: usize = 0;
        if let Some(clip) = group.clip_path() {
            // A clip shape can be clipped itself: each is a group of its own,
            // and the picture shows inside both.
            let mut next: Option<&usvg::ClipPath> = Some(clip);
            while let Some(clip) = next {
                let shape: Shape = clip_shape(clip, transform, &self.lines)?;
                self.commands.push(Command::Group(Group { opacity: 1.0, clip: Some(shape) }));
                ends += 1;
                next = clip.clip_path();
            }
        }
        if opacity < 1.0 {
            self.commands.push(Command::Group(Group { opacity, clip: None }));
            ends += 1;
        }
        self.children(group, transform, to_picture)?;
        self.commands.extend(std::iter::repeat_n(Command::End, ends));
        Ok(())
    }

    /// The element of the plan's that `id` names, when what `usvg` made
    /// of it is to be a part by that id: not the element the part
    /// around is already made for, and not past the limits.
    fn named(&self, id: &str) -> Option<&'a svg_motion::NamedElement> {
        if id.is_empty() || self.open_ids.last() == Some(&id) || self.motion.parts.len() >= MAX_PARTS || self.part_depth >= MAX_NAMED_PARTS_INSIDE_EACH_OTHER {
            return None;
        }
        self.plan.named.iter().find(|named| named.id == id)
    }

    /// The commands of an element that no animation of the file moves,
    /// kept apart as a part by its `id` so a page can place it
    /// (`part.<id>.<word>`). At rest it is drawn where it is written.
    fn named_part(&mut self, node: NamedNode<'_>, named: &'a svg_motion::NamedElement, transform: Transform, to_picture: Transform) -> Result<(), Diagnostic> {
        // The element's box in the part's space: a group's own box is
        // inside its own transform.
        let own_box: Option<[f32; 4]> = match &node {
            NamedNode::Group(group) => group.bounding_box().and_then(|own| own.transform(group.transform())),
            NamedNode::Path(path) => path.bounding_box(),
        }
        .map(|own| [own.x(), own.y(), own.width(), own.height()]);
        let turns_about: [f32; 2] = match (named.origin, own_box) {
            (Some(origin), _) => origin.point(self.view_size, own_box),
            (None, Some([x, y, w, h])) => [x + w / 2.0, y + h / 2.0],
            (None, None) => [0.0, 0.0],
        };
        let id = PartId(self.motion.parts.len() as u16);
        self.motion.parts.push(Part { id: named.id.clone(), to_parent: affine(transform), origin: turns_about, rest_transform: Affine::IDENTITY, rest_opacity: 1.0, turns_about });
        self.commands.push(Command::Part(id));
        self.part_depth += 1;
        self.open_ids.push(named.id.as_str());
        // With its id open, the element is walked as any other.
        let walked = match node {
            NamedNode::Group(group) => self.group(group, Transform::identity(), to_picture),
            NamedNode::Path(path) => self.path(path, Transform::identity(), to_picture),
        };
        self.open_ids.pop();
        self.part_depth -= 1;
        walked?;
        self.commands.push(Command::End);
        Ok(())
    }

    fn children(&mut self, group: &usvg::Group, transform: Transform, to_picture: Transform) -> Result<(), Diagnostic> {
        for node in group.children() {
            match node {
                Node::Group(g) => self.group(g, transform, to_picture)?,
                Node::Path(path) => self.path(path, transform, to_picture)?,
                Node::Image(image) => return Err(Diagnostic::error("A0004", self.lines.of_id(image.id()), "a picture inside an SVG is not drawn")),
                Node::Text(text) => return Err(Diagnostic::error("A0003", self.lines.of_id(text.id()), "an SVG's text is not drawn — turn it into outlines in your editor")),
            }
        }
        Ok(())
    }

    /// The commands of an element that moves: `group` is the `<g>` the
    /// plan put around it. Its shapes are kept in the space the element's
    /// own transform is written in, and `transform` becomes the part's
    /// way to the space around it.
    fn part(&mut self, group: &usvg::Group, planned: &'a svg_motion::PlannedPart, transform: Transform, to_picture: Transform) -> Result<(), Diagnostic> {
        if self.motion.parts.len() >= MAX_PARTS {
            return Err(Diagnostic::error("A0016", planned.line, format!("more than {MAX_PARTS} animated elements: a picture holds {MAX_PARTS} at most")));
        }
        // `None`: an element that draws nothing has no box.
        let own_box: Option<[f32; 4]> = group.bounding_box().map(|b| [b.x(), b.y(), b.width(), b.height()]);
        let origin: [f32; 2] = planned.origin.point(self.view_size, own_box);
        let id = PartId(self.motion.parts.len() as u16);
        let rest_transform: Affine = Affine::about(origin, affine_of_steps(&planned.rest_steps));
        // What a page gives the part turns about the SVG's own point, or
        // else about the middle of the element's box, where the element
        // is at rest.
        let turns_about: [f32; 2] = match (planned.is_origin_written, own_box) {
            (false, Some([x, y, w, h])) => rest_transform.apply([x + w / 2.0, y + h / 2.0]),
            _ => origin,
        };
        self.motion.parts.push(Part { id: planned.id.clone(), to_parent: affine(transform), origin, rest_transform, rest_opacity: planned.rest_opacity, turns_about });
        for track in &planned.tracks {
            let keys: TrackKeys = match &track.keys {
                svg_motion::PlannedKeys::Transform(keys) => TrackKeys::PartTransform(id, keys.clone()),
                svg_motion::PlannedKeys::Opacity(keys) => TrackKeys::PartOpacity(id, keys.clone()),
                // A track of each stroke inside, made where the stroke is.
                svg_motion::PlannedKeys::DashOffset(_) => continue,
                // No part's: `svg_motion::plan` keeps these in
                // `Plan::colors` and `Plan::opacities`.
                svg_motion::PlannedKeys::Color(..) | svg_motion::PlannedKeys::PaintOpacity(..) => continue,
                // No part's: in `Plan::shapes`.
                svg_motion::PlannedKeys::Shape(..) => continue,
            };
            self.motion.tracks.push(MotionTrack { timing: track.timing, keys });
        }
        let own_dash_tracks: Vec<DashTrack> = planned.tracks.iter().filter_map(|track| if let svg_motion::PlannedKeys::DashOffset(keys) = &track.keys { Some((track.timing, keys.clone())) } else { None }).collect();
        // A part with none of its own is inside the dashes of the one
        // around it.
        let outer: Option<(Vec<DashTrack>, usize)> = match own_dash_tracks.is_empty() {
            true => None,
            false => Some((std::mem::replace(&mut self.dash_tracks, own_dash_tracks), std::mem::replace(&mut self.dash_planned, self.plan.parts.iter().position(|p| std::ptr::eq(p, planned)).unwrap_or(0)))),
        };
        self.commands.push(Command::Part(id));
        self.part_depth += 1;
        self.open_ids.push(planned.id.as_str());
        let walked = self.children(group, Transform::identity(), to_picture);
        self.open_ids.pop();
        self.part_depth -= 1;
        if let Some((tracks, planned)) = outer {
            self.dash_tracks = tracks;
            self.dash_planned = planned;
        }
        walked?;
        self.commands.push(Command::End);
        Ok(())
    }

    /// The commands that draw one path: its fill and its stroke, in the
    /// order its `paint-order` says, the stroke as the shape it covers.
    fn path(&mut self, path: &usvg::Path, transform: Transform, to_picture: Transform) -> Result<(), Diagnostic> {
        if let Some(named) = self.named(path.id()) {
            return self.named_part(NamedNode::Path(path), named, transform, to_picture);
        }
        if !path.is_visible() {
            return Ok(());
        }
        let crisp: bool = !path.rendering_mode().use_shape_antialiasing();
        // A stroke stays a stroke where the shape it covers changes while
        // the picture plays: its dashes move, or it keeps its width in a
        // part that grows.
        let keeps_width: bool = self.part_depth > 0 && self.plan.keeps_width_ids.iter().any(|id| id == path.id());
        // A shape whose numbers change keeps its line a line too: the
        // line follows the outline of each frame.
        let plan: &svg_motion::Plan = self.plan;
        let shape: Option<(usize, &svg_motion::PlannedShape)> = plan.shapes.iter().enumerate().find(|(_, shape)| shape.id == path.id());
        let is_kept_a_stroke: bool = path.stroke().is_some() && (keeps_width || !self.dash_tracks.is_empty() || shape.is_some());
        // How much longer a length of the path's own space is in the
        // space its part keeps it in. A line that keeps its width is
        // measured in the picture's own pixels as written.
        let grows: f32 = if keeps_width { 1.0 } else { (transform.sx * transform.sy - transform.kx * transform.ky).abs().sqrt() };
        let first_command: usize = self.commands.len();
        let line_of_path: u32 = self.lines.of_id(path.id());
        let tracked_fill: Option<Paint> = match path.fill() {
            Some(fill) => self.tracked_paint(fill.paint(), fill.opacity().get(), line_of_path)?,
            None => None,
        };
        let tracked_stroke: Option<Paint> = match path.stroke() {
            Some(stroke) => self.tracked_paint(stroke.paint(), stroke.opacity().get(), line_of_path)?,
            None => None,
        };
        let (lines, current_color) = (&self.lines, self.current_color);
        let line = || lines.of_id(path.id());
        let fill = |out: &mut Vec<Command>| -> Result<(), Diagnostic> {
            let Some(fill) = path.fill() else { return Ok(()) };
            let bounds = path.data().bounds();
            // As resvg: a fill with no area draws nothing.
            if bounds.width() == 0.0 || bounds.height() == 0.0 {
                return Ok(());
            }
            let paint: Paint = match &tracked_fill {
                Some(tracked) => tracked.clone(),
                None => paint(fill.paint(), fill.opacity().get(), transform, current_color, line)?,
            };
            let shape = Shape { path: outline_path(path.data(), transform), even_odd: fill.rule() == usvg::FillRule::EvenOdd, crisp };
            out.push(Command::Fill(Fill { shape, paint }));
            Ok(())
        };
        let stroke = |out: &mut Vec<Command>| -> Result<(), Diagnostic> {
            let Some(stroke) = path.stroke() else { return Ok(()) };
            let paint: Paint = match &tracked_stroke {
                Some(tracked) => tracked.clone(),
                None => paint(stroke.paint(), stroke.opacity().get(), transform, current_color, line)?,
            };
            if is_kept_a_stroke {
                let dashes: Vec<f32> = stroke.dasharray().map(|dashes| dashes.iter().map(|dash| dash * grows).collect()).unwrap_or_default();
                if dashes.len() > MAX_DASHES {
                    return Err(Diagnostic::error("A0016", line(), format!("{} dashes and gaps in one `stroke-dasharray`: a line holds {MAX_DASHES} at most", dashes.len())));
                }
                out.push(Command::Stroke(Stroke {
                    shape: Shape { path: outline_path(path.data(), transform), even_odd: false, crisp },
                    paint,
                    width: stroke.width().get() * grows,
                    cap: match stroke.linecap() {
                        usvg::LineCap::Butt => Cap::Butt,
                        usvg::LineCap::Round => Cap::Round,
                        usvg::LineCap::Square => Cap::Square,
                    },
                    join: match stroke.linejoin() {
                        usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => Join::Miter,
                        usvg::LineJoin::Round => Join::Round,
                        usvg::LineJoin::Bevel => Join::Bevel,
                    },
                    miter_limit: stroke.miterlimit().get(),
                    dashes,
                    dash_offset: stroke.dashoffset() * grows,
                    keeps_width,
                }));
                return Ok(());
            }
            let mut how: tiny_skia_path::Stroke = stroke.to_tiny_skia();
            let detail: f32 = tiny_skia_path::PathStroker::compute_resolution_scale(&to_picture) * STROKE_DETAIL;
            let dashed: Option<tiny_skia_path::Path> = match how.dash.take() {
                Some(dash) => path.data().dash(&dash, detail),
                None => None,
            };
            let data: &tiny_skia_path::Path = dashed.as_ref().unwrap_or(path.data());
            let Some(covered) = data.stroke(&how, detail) else { return Ok(()) };
            out.push(Command::Fill(Fill { shape: Shape { path: outline_path(&covered, transform), even_odd: false, crisp }, paint }));
            Ok(())
        };
        if path.paint_order() == usvg::PaintOrder::FillAndStroke {
            fill(&mut self.commands)?;
            stroke(&mut self.commands)?;
        } else {
            stroke(&mut self.commands)?;
            fill(&mut self.commands)?;
        }
        let mut stroke_id: Option<StrokeId> = None;
        if self.commands[first_command..].iter().any(|c| matches!(c, Command::Stroke(_))) {
            let id = StrokeId(self.strokes);
            stroke_id = Some(id);
            self.strokes += 1;
            if !self.dash_tracks.is_empty() {
                // The SVG's units: the picture's, or with a `pathLength`
                // that share of how long the path is.
                let path_length: Option<f32> = self.plan.parts.get(self.dash_planned).and_then(|planned| planned.path_length);
                let units: f32 = grows * path_length.map_or(1.0, |written| length_of(path.data()) / written);
                for (timing, keys) in &self.dash_tracks {
                    let keys: Vec<Key<f32>> = keys.iter().map(|key| Key { at: key.at, easing: key.easing, value: key.value * units }).collect();
                    self.motion.tracks.push(MotionTrack { timing: *timing, keys: TrackKeys::StrokeDashOffset(id, keys) });
                }
                self.dash_strokes.push(DashStroke { planned: self.dash_planned, stroke: id, units });
            }
        }
        let fills_made: usize = self.commands[first_command..].iter().filter(|c| matches!(c, Command::Fill(_))).count();
        if let Some((shape_at, shape)) = shape {
            let refused = |why: String| Diagnostic::error("A0012", shape.line, why);
            if self.fills + fills_made > u16::MAX as usize {
                return Err(Diagnostic::error("A0016", shape.line, "a shape whose numbers change after 65 thousand filled shapes"));
            }
            // With its line kept a line, the one fill made is the
            // shape's own.
            let fill_id: Option<FillId> = (fills_made > 0).then_some(FillId(self.fills as u16));
            let own: Path = outline_path(path.data(), transform);
            for (track_at, track) in shape.tracks.iter().enumerate() {
                match (track.name, stroke_id.zip(path.stroke())) {
                    ("stroke-width", Some((id, stroke))) => {
                        let mut keys: Vec<Key<f32>> = Vec::with_capacity(track.keys.len());
                        for key in &track.keys {
                            let width: f32 = match &key.value {
                                None => stroke.width().get(),
                                Some(written) => written.trim().strip_suffix("px").unwrap_or(written.trim()).trim().parse::<f32>().ok().filter(|width| *width >= 0.0).ok_or_else(|| refused(format!("`stroke-width: {written}`: the import reads a number, with `px` or no unit")))?,
                            };
                            keys.push(Key { at: key.at, easing: key.easing, value: width * grows });
                        }
                        self.motion.tracks.push(MotionTrack { timing: track.timing, keys: TrackKeys::StrokeWidth(id, keys) });
                    }
                    ("stroke-dasharray", Some((id, stroke))) => {
                        // The SVG's units, as for `stroke-dashoffset`.
                        let units: f32 = grows * shape.path_length.map_or(1.0, |written| length_of(path.data()) / written);
                        let mut lists: Vec<Vec<f32>> = Vec::with_capacity(track.keys.len());
                        for key in &track.keys {
                            lists.push(match &key.value {
                                None => stroke.dasharray().map(|own| own.iter().map(|dash| dash * grows).collect()).ok_or_else(|| refused("an animation of `stroke-dasharray` on a line with no dashes of its own: the import mixes two lists of numbers — write the line's own `stroke-dasharray`, or both ends in the animation".to_string()))?,
                                Some(written) => dashes_of(written).map(|dashes| dashes.iter().map(|dash| dash * units).collect()).ok_or_else(|| refused(format!("`stroke-dasharray: {written}`: the import reads a list of numbers")))?,
                            });
                        }
                        // As CSS mixes two lists of other lengths: each
                        // said over until both are as long.
                        let longest: usize = lists.iter().map(Vec::len).max().unwrap_or(0);
                        let mut count: usize = longest;
                        while lists.iter().any(|list| !count.is_multiple_of(list.len())) {
                            count += longest;
                            if count > MAX_DASHES {
                                return Err(Diagnostic::error("A0016", shape.line, format!("the lists of an animated `stroke-dasharray` are as long only after more than {MAX_DASHES} numbers: a line holds {MAX_DASHES} at most")));
                            }
                        }
                        let keys: Vec<Key<Vec<f32>>> = track.keys.iter().zip(&lists).map(|(key, list)| Key { at: key.at, easing: key.easing, value: list.iter().cycle().take(count).copied().collect() }).collect();
                        self.motion.tracks.push(MotionTrack { timing: track.timing, keys: TrackKeys::StrokeDashes(id, keys) });
                    }
                    ("stroke-width" | "stroke-dasharray", None) => {}
                    (name, _) => {
                        let mut keys: Vec<Key<Vec<f32>>> = Vec::with_capacity(track.keys.len());
                        for (key_at, key) in track.keys.iter().enumerate() {
                            let moves: Vec<f32> = match &key.value {
                                None => vec![0.0; own.points.len() * 2],
                                Some(written) => {
                                    let Some(copy) = self.key_paths.get(&svg_motion::key_copy_id(shape_at, track_at, key_at)) else {
                                        return Err(refused(format!("`{name}: {written}`: no shape the import can read")));
                                    };
                                    let at_key: Path = outline_path(copy, transform);
                                    if at_key.verbs != own.verbs {
                                        return Err(refused(format!("`{name}: {written}`: a shape of other commands than the shape as written — the import mixes two outlines made of the same commands in the same order")));
                                    }
                                    at_key.points.iter().zip(&own.points).flat_map(|(at_key, own)| [at_key[0] - own[0], at_key[1] - own[1]]).collect()
                                }
                            };
                            keys.push(Key { at: key.at, easing: key.easing, value: moves });
                        }
                        if let Some(id) = fill_id {
                            self.motion.tracks.push(MotionTrack { timing: track.timing, keys: TrackKeys::FillPoints(id, keys.clone()) });
                        }
                        if let Some(id) = stroke_id {
                            self.motion.tracks.push(MotionTrack { timing: track.timing, keys: TrackKeys::StrokePoints(id, keys) });
                        }
                    }
                }
            }
        }
        self.fills += fills_made;
        Ok(())
    }
}

/// A clip shape: what `clip` holds, as one shape in the picture's
/// pixels. `transform`: the clipped group's, to the picture's pixels.
fn clip_shape(clip: &usvg::ClipPath, transform: Transform, lines: &Lines) -> Result<Shape, Diagnostic> {
    let transform: Transform = transform.pre_concat(clip.transform());
    let mut parts: Vec<(Path, bool, tiny_skia_path::Rect)> = Vec::new();
    clip_parts(clip.root(), transform, clip, lines, &mut parts)?;
    // The parts of a clip add up. Drawn as one path, two that overlap
    // could take each other out where they cross; apart they can't.
    for (i, a) in parts.iter().enumerate() {
        for b in &parts[i + 1..] {
            if a.2.intersect(&b.2).is_some() {
                return Err(Diagnostic::error("A0008", lines.of_id(clip.id()), "a `clipPath` of shapes that overlap — join them into one path in your editor"));
            }
        }
    }
    let even_odd: bool = parts.first().is_some_and(|p| p.1);
    if parts.iter().any(|p| p.1 != even_odd) && parts.len() > 1 {
        return Err(Diagnostic::error("A0008", lines.of_id(clip.id()), "a `clipPath` whose shapes have different `clip-rule`s — give them one"));
    }
    let mut path: Path = Path::default();
    for (part, _, _) in parts {
        path.verbs.extend(part.verbs);
        path.points.extend(part.points);
    }
    Ok(Shape { path, even_odd, crisp: false })
}

fn clip_parts(group: &usvg::Group, transform: Transform, clip: &usvg::ClipPath, lines: &Lines, parts: &mut Vec<(Path, bool, tiny_skia_path::Rect)>) -> Result<(), Diagnostic> {
    for node in group.children() {
        match node {
            Node::Path(path) => {
                let Some(fill) = path.fill() else { continue };
                if !path.is_visible() {
                    continue;
                }
                let outline: Path = outline_path(path.data(), transform);
                let Some(bounds) = path.data().clone().transform(transform).map(|p| p.bounds()) else { continue };
                parts.push((outline, fill.rule() == usvg::FillRule::EvenOdd, bounds));
            }
            Node::Group(g) => {
                if g.clip_path().is_some() {
                    return Err(Diagnostic::error("A0008", lines.of_id(clip.id()), "a `clipPath` with a clipped shape inside — join its shapes into one path in your editor"));
                }
                clip_parts(g, transform.pre_concat(g.transform()), clip, lines, parts)?;
            }
            Node::Text(_) => return Err(Diagnostic::error("A0003", lines.of_id(clip.id()), "text in a `clipPath` is not drawn")),
            Node::Image(_) => return Err(Diagnostic::error("A0004", lines.of_id(clip.id()), "a picture in a `clipPath` is not drawn")),
        }
    }
    Ok(())
}

/// A tiny-skia path in the picture's pixels.
fn outline_path(data: &tiny_skia_path::Path, transform: Transform) -> Path {
    let mut out: Path = Path { verbs: Vec::with_capacity(data.len()), points: Vec::with_capacity(data.points().len()) };
    let mut point = |p: tiny_skia_path::Point| {
        let mut p = p;
        transform.map_point(&mut p);
        out.points.push([p.x, p.y]);
    };
    let mut verbs: Vec<Verb> = Vec::with_capacity(data.len());
    for segment in data.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                verbs.push(Verb::Move);
                point(p);
            }
            PathSegment::LineTo(p) => {
                verbs.push(Verb::Line);
                point(p);
            }
            PathSegment::QuadTo(c, p) => {
                verbs.push(Verb::Quad);
                point(c);
                point(p);
            }
            PathSegment::CubicTo(c1, c2, p) => {
                verbs.push(Verb::Cubic);
                point(c1);
                point(c2);
                point(p);
            }
            PathSegment::Close => verbs.push(Verb::Close),
        }
    }
    out.verbs = verbs;
    out
}

fn color(c: usvg::Color, alpha: f32) -> Color_Straight_Srgb_4xU8_RGBA {
    Color_Straight_Srgb_4xU8_RGBA([c.red, c.green, c.blue, (alpha.clamp(0.0, 1.0) * 255.0).round() as u8])
}

/// A usvg paint as outlines' paint, `opacity` (the fill's or the
/// stroke's) in its colors. `transform`: the path's, to the space its
/// shape is kept in. `current_color`: the color that stands for
/// `currentColor` in the tree.
fn paint(paint: &usvg::Paint, opacity: f32, transform: Transform, current_color: Option<usvg::Color>, line: impl Fn() -> u32) -> Result<Paint, Diagnostic> {
    match paint {
        usvg::Paint::Color(c) if Some(*c) == current_color => Ok(Paint::Current { opacity: opacity.clamp(0.0, 1.0) }),
        usvg::Paint::Color(c) => Ok(Paint::Solid(color(*c, opacity))),
        usvg::Paint::LinearGradient(g) => Ok(Paint::Linear(LinearGradient { start: [g.x1(), g.y1()], end: [g.x2(), g.y2()], stops: stops(g, opacity, transform, current_color) })),
        usvg::Paint::RadialGradient(g) => Ok(Paint::Radial(RadialGradient { focal: Circle { center: [g.fx(), g.fy()], radius: g.fr().get() }, outer: Circle { center: [g.cx(), g.cy()], radius: g.r().get() }, stops: stops(g, opacity, transform, current_color) })),
        usvg::Paint::Pattern(_) => Err(Diagnostic::error("A0006", line(), "a pattern paint is not drawn — keep this SVG as a picture (`svg = \"picture\"` in `assets.toml`)")),
    }
}

fn stops(gradient: &usvg::BaseGradient, opacity: f32, transform: Transform, current_color: Option<usvg::Color>) -> Stops {
    let t: Transform = transform.pre_concat(gradient.transform());
    let past_ends: PastEnds = match gradient.spread_method() {
        usvg::SpreadMethod::Pad => PastEnds::Pad,
        usvg::SpreadMethod::Reflect => PastEnds::Reflect,
        usvg::SpreadMethod::Repeat => PastEnds::Repeat,
    };
    // A stop in `currentColor` is black: a gradient's colors are fixed in
    // the outlines, and black is what `currentColor` is with no color
    // given.
    let stop_color = |c: usvg::Color| if Some(c) == current_color { usvg::Color::black() } else { c };
    let stops = gradient.stops().iter().map(|s| (s.offset().get(), color(stop_color(s.color()), s.opacity().get() * opacity))).collect();
    Stops { transform: [t.sx, t.ky, t.kx, t.sy, t.tx, t.ty], past_ends, stops }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_square_becomes_one_fill_in_its_own_pixels() {
        let outlines = svg_outlines(br##"<svg xmlns="http://www.w3.org/2000/svg" width="32" height="16" viewBox="0 0 16 8"><rect x="1" y="1" width="2" height="2" fill="#ff0000"/></svg>"##).expect("reads");
        assert_eq!(outlines.size, [32.0, 16.0]);
        let [Command::Fill(fill)] = outlines.commands.as_slice() else { panic!("one fill: {:?}", outlines.commands) };
        assert_eq!(fill.paint, Paint::Solid(Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 255])));
        // The view box is half the size: every point doubled.
        assert!(fill.shape.path.points.contains(&[2.0, 2.0]) && fill.shape.path.points.contains(&[6.0, 6.0]), "{:?}", fill.shape.path.points);
    }

    #[test]
    fn a_stroke_becomes_a_filled_shape() {
        let outlines = svg_outlines(br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><path d="M2 8H14" stroke="#000" stroke-width="2" fill="none"/></svg>"##).expect("reads");
        let [Command::Fill(fill)] = outlines.commands.as_slice() else { panic!("one fill: {:?}", outlines.commands) };
        assert!(!fill.shape.even_odd);
        let ys: Vec<f32> = fill.shape.path.points.iter().map(|p| p[1]).collect();
        assert!(ys.iter().any(|y| (*y - 7.0).abs() < 0.01) && ys.iter().any(|y| (*y - 9.0).abs() < 0.01), "covers 7 to 9: {ys:?}");
    }

    #[test]
    fn what_is_not_drawn_is_refused_with_its_line() {
        let cases: [(&[u8], &str, u32); 5] = [
            (b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\">\n<text>Hi</text></svg>", "A0003", 2),
            (b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\">\n<defs><filter id=\"f\"><feGaussianBlur stdDeviation=\"1\"/></filter></defs>\n<rect width=\"4\" height=\"4\" filter=\"url(#f)\"/></svg>", "A0002", 3),
            (b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\">\n\n<g style=\"mix-blend-mode:multiply\"><rect width=\"4\" height=\"4\"/></g></svg>", "A0007", 3),
            (b"<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"8\" height=\"8\"><image width=\"4\" height=\"4\" href=\"a.png\"/></svg>", "A0004", 1),
            (b"not an svg", "A0001", 1),
        ];
        for (svg, code, line) in cases {
            let e = svg_outlines(svg).expect_err("refused");
            assert_eq!((e.code.as_str(), e.line), (code, line), "{}", e.message);
        }
    }

    #[test]
    fn a_picture_file_with_no_picture_is_refused() {
        let folder: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_no_picture_{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("made");
        let picture: Vec<u8> = std::fs::read(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/live_page/moon.png")).expect("there");
        let cases: [(&str, &[u8], Option<&str>); 6] = [("whole.png", &picture, None), ("Empty.PNG", b"", Some("A0010")), ("cut.png", &picture[..20], Some("A0010")), ("words.jpg", b"not a picture", Some("A0010")), ("other.png", b"RIFF\0\0\0\0WEBP", None), ("sound.wav", b"", None)];
        for (name, bytes, code) in cases {
            std::fs::write(folder.join(name), bytes).expect("written");
            let refused: Option<Diagnostic> = import_picture(&folder.join(name), None).map(|imported| imported.expect_err("a PNG is carried as it is"));
            assert_eq!(refused.map(|e| e.code).as_deref(), code, "{name}");
        }
        std::fs::remove_dir_all(&folder).expect("nobody reads it");
    }

    #[test]
    fn each_file_gets_a_rust_name() {
        assert_eq!(rust_word("Storvald - System Active GOOD", true), "STORVALD_SYSTEM_ACTIVE_GOOD");
        assert_eq!(rust_word("folder-open", true), "FOLDER_OPEN");
        assert_eq!(rust_word("Level 2", false), "level_2");
        assert_eq!(rust_word("2d", false), "_2d");
        assert_eq!(rust_word("type", false), "r#type");
    }

    /// Two files of one folder whose names differ by their ending alone
    /// would have one Rust name: an error that names both.
    #[test]
    fn two_files_with_one_rust_name_are_an_error() {
        let root: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_asset_names_{}", std::process::id())).join("assets");
        let _ = std::fs::remove_dir_all(&root);
        for name in ["assets.toml", "icons/save.png", "icons/save.svg", "icons/open.svg"] {
            let path: std::path::PathBuf = root.join(name);
            std::fs::create_dir_all(path.parent().expect("in a folder")).expect("made");
            std::fs::write(path, "").expect("written");
        }
        let assets: settings::AssetFolder = settings::AssetFolder::read(&root).expect("reads");
        let errors: Vec<Diagnostic> = asset_names(&assets).expect_err("one name for two files");
        let _ = std::fs::remove_dir_all(root.parent().expect("a folder of this test"));
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].code, "A0106");
        assert!(errors[0].message.contains("`icons/save.png` and `icons/save.svg` would both be `assets::icons::SAVE`"), "{}", errors[0].message);
    }

    /// A picture of `assets/` that is `loading = "lazy"` or in a
    /// `load_group` is in the build's `PICTURE_LOADS`, with both, and each
    /// group gets a Rust name; a sound's settings are left out.
    #[test]
    fn the_build_names_each_load_group_and_each_picture_that_loads_late() {
        let root: std::path::PathBuf = std::env::temp_dir().join(format!("turbodot_picture_loads_{}", std::process::id())).join("assets");
        let _ = std::fs::remove_dir_all(&root);
        for (name, text) in [
            ("assets.toml", "[[rule]]\nfiles = \"sky.png\"\nloading = \"lazy\"\n"),
            ("sky.png", ""),
            ("icon.svg", ""),
            ("levels/cave/assets.toml", "load_group = \"cave\"\nloading = \"lazy\"\n"),
            ("levels/cave/rock.png", ""),
            ("levels/forest/assets.toml", "load_group = \"forest\"\n"),
            ("levels/forest/tree.png", ""),
            ("levels/forest/wind.ogg", ""),
        ] {
            let path: std::path::PathBuf = root.join(name);
            std::fs::create_dir_all(path.parent().expect("in a folder")).expect("made");
            std::fs::write(path, text).expect("written");
        }
        let assets: settings::AssetFolder = settings::AssetFolder::read(&root).expect("reads");
        let code: String = picture_loads_code(&assets);
        let _ = std::fs::remove_dir_all(root.parent().expect("a folder of this test"));
        assert!(code.contains(r#"pictures: &[("res://assets/levels/cave/rock.png", turbodot::PictureLoad { loading: turbodot::gogo::prop::Loading::Lazy, load_group: Some(turbodot::LoadGroup::from_index(0)) }), ("res://assets/levels/forest/tree.png", turbodot::PictureLoad { loading: turbodot::gogo::prop::Loading::Eager, load_group: Some(turbodot::LoadGroup::from_index(1)) }), ("res://assets/sky.png", turbodot::PictureLoad { loading: turbodot::gogo::prop::Loading::Lazy, load_group: None }), ], groups: &["cave", "forest", ] }"#), "{code}");
        assert!(code.contains("pub const CAVE: turbodot::LoadGroup = turbodot::LoadGroup::from_index(0);") && code.contains("pub const FOREST: turbodot::LoadGroup = turbodot::LoadGroup::from_index(1);"), "{code}");
        assert!(!code.contains("wind") && !code.contains("icon.svg"), "a sound's settings are not used, and an eager picture in no group needs no line: {code}");
    }

    /// What `cargo turbodot assets motion` prints: how long the SVG
    /// plays, and each element that moves with its animations.
    #[test]
    fn the_story_of_an_svgs_motion_names_each_element_and_animation() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10" width="40" height="20"><style>@keyframes turn{to{transform:rotate(90deg)}}@keyframes fade{50%{opacity:0}}@keyframes draw{to{stroke-dashoffset:0}}</style>
<rect id="arm" width="4" height="4" style="animation:turn 2s linear infinite alternate, fade 1s -0.5s 3"/>
<path d="M0 8H20" stroke="red" stroke-dasharray="20" stroke-dashoffset="20" style="animation:draw 1.5s forwards"/></svg>"##;
        assert_eq!(
            svg_motion_story(svg).expect("reads"),
            "40 x 20: plays without end, the same again each 4 s from 2.5 s on\nline 2, id \"arm\":\n  transform: 2 s a run, without end, there and back, 2 keys\n  opacity: 1 s a run, starts at -0.5 s, 3 times, 3 keys\nline 3:\n  stroke-dashoffset: 1.5 s a run, once, 2 keys\n"
        );
        assert_eq!(svg_motion_story(br##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4"/></svg>"##).expect("reads"), "4 x 4: nothing moves\n");
    }

    /// An element a CSS animation moves is a part: its shapes stay in the
    /// space its own transform is written in, and the transforms around
    /// it are the part's way out.
    #[test]
    fn an_element_that_moves_is_a_part_in_its_own_space() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 20 10" width="40" height="20"><style>@keyframes turn{to{transform:rotate(90deg)}}@keyframes fade{50%{opacity:0}}</style>
<g transform="translate(5 0)"><rect id="arm" x="1" y="2" width="4" height="4" fill="red" style="animation:turn 2s linear infinite;transform-origin:3px 4px"/></g>
<circle cx="15" cy="5" r="2" opacity="0.5" style="animation:fade 1s 3"/></svg>"##;
        let outlines = svg_outlines(svg).expect("reads");
        let kinds: Vec<&str> = outlines.commands.iter().map(|c| match c {
            Command::Part(_) => "part",
            Command::Fill(_) => "fill",
            Command::End => "end",
            Command::Group(_) | Command::Stroke(_) | Command::Pixels(_) => "other",
        }).collect();
        assert_eq!(kinds, ["part", "fill", "end", "part", "fill", "end"]);
        let [arm, dot] = outlines.motion.parts.as_slice() else { panic!("two parts: {:?}", outlines.motion.parts) };
        assert_eq!(arm.id, "arm");
        // The view box is drawn at twice its size, and the `<g>` moves 5.
        assert_eq!(arm.to_parent, Affine([2.0, 0.0, 0.0, 2.0, 10.0, 0.0]));
        assert_eq!(arm.origin, [3.0, 4.0]);
        let Command::Fill(fill) = &outlines.commands[1] else { panic!("the rect") };
        assert_eq!(fill.shape.path.points[0], [1.0, 2.0], "the rect's corner as the SVG writes it");
        assert_eq!(dot.rest_opacity, 0.5, "the opacity the element has while its track gives none");
        let Command::Fill(fill) = &outlines.commands[4] else { panic!("the circle") };
        assert_eq!(fill.paint, Paint::Solid(Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 255])), "the circle's own opacity is the part's, not its fill's");
        assert_eq!(outlines.motion.tracks.len(), 2);
        assert_eq!(outlines.motion_end(), Some(gogo_ui::outlines::MotionEnd::Loops { from: Seconds(3.0), every: Seconds(2.0) }), "the arm turns without end, a turn each 2 s; the dot's three fades end at 3 s");
        // A quarter of the way: the arm has turned 22.5 degrees about (3, 4).
        let mut pose = gogo_ui::outlines::motion::Pose::default();
        outlines.motion.pose_at(gogo_ui::outlines::motion::Seconds(0.5), &mut pose);
        let turned = Affine::translate(10.0, 0.0).times(Affine::scale(2.0, 2.0)).times(Affine::about([3.0, 4.0], Affine::rotate(22.5)));
        assert!(pose.parts[0].transform.0.iter().zip(turned.0.iter()).all(|(a, b)| (a - b).abs() < 1e-4), "{:?} is not {turned:?}", pose.parts[0].transform);
        assert_eq!(pose.parts[1].opacity, 0.0, "half a second in, the dot is at its 50% key");
        outlines.motion.pose_at(gogo_ui::outlines::motion::Seconds(3.5), &mut pose);
        assert_eq!(pose.parts[1].opacity, 0.5, "after its three runs the dot is as the SVG draws it at rest");
        assert_eq!(Outlines::from_bytes(&outlines.to_bytes()), Ok(outlines));
    }

    /// A shape drawn in `currentColor` takes the page's color; one the SVG
    /// gives a color keeps it, and so does every shape of an SVG that sets
    /// `color` itself.
    #[test]
    fn current_color_is_the_pages_unless_the_svg_sets_it() {
        let paints = |svg: &[u8]| -> Vec<Paint> { svg_outlines(svg).expect("reads").commands.into_iter().filter_map(|c| if let Command::Fill(fill) = c { Some(fill.paint) } else { None }).collect() };
        let red = Paint::Solid(Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 255]));
        assert_eq!(paints(br##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="4" height="4" fill="currentColor" fill-opacity="0.5"/><rect width="4" height="4" fill="red"/></svg>"##), [Paint::Current { opacity: 0.5 }, red.clone()]);
        assert_eq!(paints(br##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8" color="red"><rect width="4" height="4" fill="currentColor"/></svg>"##), [red]);
        assert_eq!(paints(br##"<svg xmlns="http://www.w3.org/2000/svg" width="8" height="8"><rect width="4" height="4"/></svg>"##), [Paint::Solid(Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 255]))], "a fill nobody wrote is black, not `currentColor`");
    }

    #[test]
    fn a_clipped_see_through_group_is_two_groups() {
        let outlines = svg_outlines(br##"<svg xmlns="http://www.w3.org/2000/svg" width="16" height="16"><defs><clipPath id="c"><circle cx="8" cy="8" r="6"/></clipPath></defs><g clip-path="url(#c)" opacity="0.5"><rect width="16" height="16" fill="blue"/></g></svg>"##).expect("reads");
        let kinds: Vec<&str> = outlines.commands.iter().map(|c| match c {
            Command::Group(g) if g.clip.is_some() => "clip",
            Command::Group(_) => "opacity",
            Command::Part(_) => "part",
            Command::Fill(_) => "fill",
            Command::Stroke(_) => "stroke",
            Command::End => "end",
            Command::Pixels(_) => "pixels",
        }).collect();
        assert_eq!(kinds, ["clip", "opacity", "fill", "end", "end"]);
    }
}
