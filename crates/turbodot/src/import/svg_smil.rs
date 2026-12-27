//! An SVG's own animation elements, read into the tracks the import
//! makes of CSS keyframes: `<animate>`, `<animateTransform>`, `<set>`
//! and `<animateMotion>`.
//!
//! Needed because an SVG that a tool or a chat writes often moves with
//! these elements and no CSS. They say the same things another way: a
//! list of values with their times (`values`, `keyTimes`), how long one
//! run is (`dur`), when it starts (`begin`), how often it runs
//! (`repeatCount`), and whether its end stays (`fill="freeze"`).
//!
//! What is not read, each refused with a code and the element's line:
//! a start on an event (`begin="click"`), `repeatDur`, `by`,
//! `accumulate="sum"`, `calcMode="paced"` with more than two values,
//! two elements that move one element's transform (A0011); an
//! attribute other than `opacity`, `stroke-dashoffset` and `transform`
//! (A0013).

use gogo_ui::Diagnostic;
use gogo_ui::outlines::motion::{Direction, Key, KeyEasing, Outside, Seconds, StepPlace, Timing, TransformStep};

use usvg::tiny_skia_path::{self, PathSegment};

use gogo_ui::page::Color_Straight_Srgb_4xU8_RGBA;

use super::svg_motion::{Painted, PlannedKeys, PlannedTrack, SHAPE_NAMES, color, own_color_is_not_written, share, units};

/// The tags of the elements this module reads.
pub(super) const TAGS: [&str; 4] = ["animate", "animateTransform", "set", "animateMotion"];

/// What an animated element has by itself: what a `to` alone starts
/// from, and what `additive="sum"` adds to.
pub(super) struct Own<'a> {
    pub steps: &'a [TransformStep],
    pub opacity: f32,
    pub dash_offset: f32,
    /// The element's own `fill`, `stroke` and `color`, in the order of
    /// `Painted::ALL`. `None`: no written color.
    pub colors: [Option<Color_Straight_Srgb_4xU8_RGBA>; 3],
    /// Its own `fill-opacity` and `stroke-opacity`, in that order too.
    pub paint_opacities: [f32; 3],
}

/// An animation element of an SVG, with the element it changes.
pub(super) struct Element<'a, 'input> {
    pub target: roxmltree::NodeId,
    pub node: roxmltree::Node<'a, 'input>,
}

/// The animation elements of `document`, in the order of the file, each
/// with the element it changes: the one it names with `href`, or else
/// the one it is written in. One that names an id the file does not
/// have is left out: it changes nothing.
pub(super) fn elements<'a, 'input>(document: &'a roxmltree::Document<'input>) -> Vec<Element<'a, 'input>> {
    let mut found: Vec<Element<'a, 'input>> = Vec::new();
    for node in document.descendants().filter(|n| n.is_element() && TAGS.contains(&n.tag_name().name())) {
        let named: Option<&str> = node.attributes().find(|a| a.name() == "href").map(|a| a.value());
        let target: Option<roxmltree::Node> = match named {
            Some(name) => name.strip_prefix('#').and_then(|id| document.descendants().find(|n| n.attribute("id") == Some(id))),
            None => node.parent().filter(|parent| parent.is_element()),
        };
        if let Some(target) = target {
            found.push(Element { target: target.id(), node });
        }
    }
    found
}

/// The tracks that those of `elements` which change `node` give it.
///
/// Returns them in the order of the file, or why one is not read.
pub(super) fn tracks_of(node: roxmltree::Node, elements: &[Element<'_, '_>], document: &roxmltree::Document, own: &Own<'_>) -> Result<Vec<PlannedTrack>, Diagnostic> {
    let mut tracks: Vec<PlannedTrack> = Vec::new();
    for element in elements.iter().filter(|element| element.target == node.id()).map(|element| element.node) {
        let line: u32 = document.text_pos_at(element.range().start).row;
        if let Some(track) = track_of(element, document, own, line)? {
            if matches!(track.keys, PlannedKeys::Transform(_)) && tracks.iter().any(|t| matches!(t.keys, PlannedKeys::Transform(_))) {
                return Err(Diagnostic::error("A0011", line, "a second `<animateTransform>` or `<animateMotion>` on one element: the import reads one — put the other on a `<g>` around the element"));
            }
            tracks.push(track);
        }
    }
    Ok(tracks)
}

/// A time as SVG's animation elements write it: `2s`, `500ms`, `1.5`
/// (seconds), `2min`, `1h`, `01:30`, `0:01:30.5`.
fn clock(word: &str) -> Option<f32> {
    let word: &str = word.trim();
    if word.contains(':') {
        let parts: Vec<f32> = word.split(':').map(|part| part.parse::<f32>().ok()).collect::<Option<Vec<f32>>>()?;
        return match parts.as_slice() {
            [minutes, seconds] => Some(minutes * 60.0 + seconds),
            [hours, minutes, seconds] => Some(hours * 3600.0 + minutes * 60.0 + seconds),
            _ => None,
        };
    }
    for (ending, seconds_each) in [("ms", 0.001), ("min", 60.0), ("h", 3600.0), ("s", 1.0)] {
        if let Some(number) = word.strip_suffix(ending) {
            return number.trim().parse::<f32>().ok().map(|n| n * seconds_each);
        }
    }
    word.parse::<f32>().ok()
}

/// The numbers of one value: split at spaces and commas.
fn numbers(value: &str) -> Option<Vec<f32>> {
    value.split([' ', ',', '\t', '\n']).filter(|word| !word.is_empty()).map(|word| word.parse::<f32>().ok()).collect()
}

/// The track one animation element gives its target.
///
/// Returns `None` for an element that changes nothing: one with no
/// `dur`, or with no value.
fn track_of(element: roxmltree::Node, document: &roxmltree::Document, own: &Own<'_>, line: u32) -> Result<Option<PlannedTrack>, Diagnostic> {
    let tag: &str = element.tag_name().name();
    let refused = |code: &str, why: String| Diagnostic::error(code, line, why);
    let is_set: bool = tag == "set";
    for (name, value) in [("repeatDur", None), ("by", None), ("accumulate", Some("none")), ("end", None), ("min", None), ("max", None), ("restart", Some("always"))] {
        if let Some(written) = element.attribute(name)
            && Some(written) != value
        {
            return Err(refused("A0011", format!("`{name}=\"{written}\"` on `<{tag}>`: the import does not read it")));
        }
    }
    let begin: f32 = match element.attribute("begin") {
        None => 0.0,
        Some(written) => clock(written).ok_or_else(|| refused("A0011", format!("`begin=\"{written}\"` on `<{tag}>`: the import reads one time, such as `0.5s`, not an event or a list")))?,
    };
    let length: Option<f32> = match element.attribute("dur") {
        None | Some("indefinite") => None,
        Some(written) => Some(clock(written).filter(|seconds| *seconds > 0.0).ok_or_else(|| refused("A0011", format!("`dur=\"{written}\"` on `<{tag}>`: the import reads a time above zero, such as `2s`")))?),
    };
    let repeats: f32 = match element.attribute("repeatCount") {
        None => 1.0,
        Some("indefinite") => f32::INFINITY,
        Some(written) => written.trim().parse::<f32>().ok().filter(|count| *count > 0.0).ok_or_else(|| refused("A0011", format!("`repeatCount=\"{written}\"` on `<{tag}>`: the import reads a number above zero or `indefinite`")))?,
    };
    let outside: Outside = match element.attribute("fill") {
        None | Some("remove") => Outside::Rest,
        Some("freeze") => Outside::HoldEnd,
        Some(written) => return Err(refused("A0011", format!("`fill=\"{written}\"` on `<{tag}>`: the import reads `freeze` and `remove`"))),
    };
    let timing: Timing = match (length, is_set) {
        (Some(length), _) => Timing { length: Seconds(length), delay: Seconds(begin), repeats, direction: Direction::Forward, outside },
        // A `<set>` with no `dur` holds its value from its start for
        // good: one run of any length whose end stays.
        (None, true) => Timing { length: Seconds(1.0), delay: Seconds(begin), repeats: 1.0, direction: Direction::Forward, outside: Outside::HoldEnd },
        (None, false) => return Ok(None),
    };
    if tag == "animateMotion" {
        return motion_track(element, document, own, timing, line);
    }
    let written: Vec<&str> = match (element.attribute("values"), element.attribute("from"), element.attribute("to")) {
        (Some(values), ..) if !is_set => values.split(';').map(str::trim).filter(|value| !value.is_empty()).collect(),
        (_, Some(from), Some(to)) if !is_set => vec![from.trim(), to.trim()],
        (_, _, Some(to)) => vec![to.trim()],
        _ => return Ok(None),
    };
    if written.is_empty() {
        return Ok(None);
    }
    // A `to` alone starts from what the element has.
    let starts_from_own: bool = !is_set && written.len() == 1;
    let mode: &str = if is_set { "discrete" } else { element.attribute("calcMode").unwrap_or("linear") };
    if !matches!(mode, "linear" | "discrete" | "spline" | "paced") || (mode == "paced" && written.len() > 2) {
        return Err(refused("A0011", format!("`calcMode=\"{mode}\"` on `<{tag}>` with {} values: the import reads `linear`, `discrete` and `spline`", written.len())));
    }
    let count: usize = written.len() + usize::from(starts_from_own);
    let times: Vec<f32> = match element.attribute("keyTimes") {
        Some(key_times) if !is_set => {
            let times: Vec<f32> = key_times.split(';').map(|time| time.trim().parse::<f32>().ok()).collect::<Option<Vec<f32>>>().ok_or_else(|| refused("A0011", format!("`keyTimes=\"{key_times}\"` on `<{tag}>`: the import reads numbers from 0 to 1")))?;
            if times.len() != count || times.windows(2).any(|pair| pair[1] < pair[0]) || times.iter().any(|time| !(0.0..=1.0).contains(time)) {
                return Err(refused("A0011", format!("`keyTimes=\"{key_times}\"` on `<{tag}>`: one time for each of the {count} values, each from 0 to 1 and none before the one before it")));
            }
            times
        }
        _ if mode == "discrete" => (0..count).map(|at| at as f32 / count as f32).collect(),
        _ => (0..count).map(|at| if count == 1 { 0.0 } else { at as f32 / (count - 1) as f32 }).collect(),
    };
    let splines: Vec<[f32; 4]> = match (mode, element.attribute("keySplines")) {
        ("spline", Some(key_splines)) => {
            let splines: Vec<[f32; 4]> = key_splines.split(';').map(str::trim).filter(|spline| !spline.is_empty()).map(|spline| numbers(spline).and_then(|n| <[f32; 4]>::try_from(n).ok())).collect::<Option<Vec<[f32; 4]>>>().ok_or_else(|| refused("A0011", format!("`keySplines=\"{key_splines}\"` on `<{tag}>`: four numbers for each step between two values")))?;
            if splines.len() + 1 != count {
                return Err(refused("A0011", format!("`keySplines` on `<{tag}>`: {} curves for {count} values — one for each step between two", splines.len())));
            }
            splines
        }
        ("spline", None) => return Err(refused("A0011", format!("`calcMode=\"spline\"` on `<{tag}>` with no `keySplines`"))),
        _ => Vec::new(),
    };
    let easing_at = |at: usize| -> KeyEasing {
        match mode {
            "discrete" => KeyEasing::Steps(1, StepPlace::End),
            "spline" => splines.get(at).map_or(KeyEasing::Linear, |spline| KeyEasing::Bezier(*spline)),
            _ => KeyEasing::Linear,
        }
    };
    /// Keys of `values` at `times`; one value alone stands for the whole
    /// run.
    fn keys<T: Clone>(values: Vec<T>, times: &[f32], easing_at: impl Fn(usize) -> KeyEasing) -> Vec<Key<T>> {
        let mut keys: Vec<Key<T>> = values.into_iter().enumerate().map(|(at, value)| Key { at: times[at], easing: easing_at(at), value }).collect();
        if let [only] = keys.as_slice() {
            let end = Key { at: 1.0, easing: only.easing, value: only.value.clone() };
            keys.push(end);
        }
        keys
    }
    let attribute: &str = if tag == "animateTransform" { "transform" } else { element.attribute("attributeName").unwrap_or("") };
    if attribute != "transform" && element.attribute("additive") == Some("sum") {
        return Err(refused("A0011", format!("`additive=\"sum\"` on `<{tag}>` that changes `{attribute}`: the import adds only an `<animateTransform>` to what its element has")));
    }
    let planned: PlannedKeys = match attribute {
        "opacity" => {
            let mut values: Vec<f32> = written.iter().map(|value| share(value).map(|o| o.clamp(0.0, 1.0)).ok_or_else(|| refused("A0011", format!("`{value}` for `opacity` on `<{tag}>`: the import reads a number or a percentage")))).collect::<Result<Vec<f32>, Diagnostic>>()?;
            if starts_from_own {
                values.insert(0, own.opacity);
            }
            PlannedKeys::Opacity(keys(values, &times, easing_at))
        }
        "stroke-dashoffset" => {
            let mut values: Vec<f32> = written.iter().map(|value| units(value).ok_or_else(|| refused("A0011", format!("`{value}` for `stroke-dashoffset` on `<{tag}>`: the import reads a number")))).collect::<Result<Vec<f32>, Diagnostic>>()?;
            if starts_from_own {
                values.insert(0, own.dash_offset);
            }
            PlannedKeys::DashOffset(keys(values, &times, easing_at))
        }
        "transform" if tag == "animateTransform" => {
            let kind: &str = element.attribute("type").unwrap_or("translate");
            let read: Vec<Vec<f32>> = written.iter().map(|value| numbers(value).filter(|n| !n.is_empty()).ok_or_else(|| refused("A0011", format!("`{value}` on `<animateTransform>`: the import reads numbers")))).collect::<Result<Vec<Vec<f32>>, Diagnostic>>()?;
            // A turn about a point is three steps in every key, so two
            // keys mix number by number, as these elements do.
            let turns_about_a_point: bool = kind == "rotate" && read.iter().any(|n| n.len() == 3 && (n[1] != 0.0 || n[2] != 0.0));
            let is_added: bool = element.attribute("additive") == Some("sum");
            let mut values: Vec<Vec<TransformStep>> = Vec::with_capacity(read.len() + 1);
            for n in &read {
                let moved: Vec<TransformStep> = match (kind, n.as_slice()) {
                    ("translate", [x]) => vec![TransformStep::Translate(*x, 0.0)],
                    ("translate", [x, y]) => vec![TransformStep::Translate(*x, *y)],
                    ("scale", [both]) => vec![TransformStep::Scale(*both, *both)],
                    ("scale", [x, y]) => vec![TransformStep::Scale(*x, *y)],
                    ("rotate", [degrees]) if !turns_about_a_point => vec![TransformStep::Rotate(*degrees)],
                    ("rotate", [degrees]) => vec![TransformStep::Translate(0.0, 0.0), TransformStep::Rotate(*degrees), TransformStep::Translate(0.0, 0.0)],
                    ("rotate", [degrees, x, y]) if turns_about_a_point => vec![TransformStep::Translate(*x, *y), TransformStep::Rotate(*degrees), TransformStep::Translate(-*x, -*y)],
                    ("rotate", [degrees, _, _]) => vec![TransformStep::Rotate(*degrees)],
                    ("skewX", [degrees]) => vec![TransformStep::SkewX(*degrees)],
                    ("skewY", [degrees]) => vec![TransformStep::SkewY(*degrees)],
                    _ => return Err(refused("A0011", format!("`type=\"{kind}\"` with {} numbers on `<animateTransform>`: the import reads `translate` (1 or 2), `scale` (1 or 2), `rotate` (1 or 3), `skewX` and `skewY` (1)", n.len()))),
                };
                values.push(if is_added { own.steps.iter().copied().chain(moved).collect() } else { moved });
            }
            if starts_from_own {
                // What the element has, in the steps of the value it goes
                // to where the two can mix.
                values.insert(0, own.steps.to_vec());
            }
            PlannedKeys::Transform(keys(values, &times, easing_at))
        }
        shape_name if SHAPE_NAMES.contains(&shape_name) => {
            let name: &'static str = SHAPE_NAMES.iter().copied().find(|name| *name == shape_name).unwrap_or("d");
            let mut values: Vec<Option<String>> = written.iter().map(|value| Some(value.to_string())).collect();
            if starts_from_own {
                values.insert(0, None);
            }
            PlannedKeys::Shape(name, keys(values, &times, easing_at))
        }
        "fill" | "stroke" | "color" => {
            let of: usize = Painted::ALL.iter().position(|painted| painted.color_name() == attribute).unwrap_or(0);
            let mut values: Vec<Color_Straight_Srgb_4xU8_RGBA> = written.iter().map(|value| color(value).ok_or_else(|| refused("A0011", format!("`{value}` for `{attribute}` on `<{tag}>`: the import mixes a color written as `#hex`, `rgb(…)`, `hsl(…)` or a name")))).collect::<Result<Vec<_>, Diagnostic>>()?;
            let Some(own_color) = own.colors[of] else { return Err(refused("A0011", own_color_is_not_written(attribute))) };
            if starts_from_own {
                values.insert(0, own_color);
            }
            PlannedKeys::Color(Painted::ALL[of], keys(values, &times, easing_at))
        }
        "fill-opacity" | "stroke-opacity" => {
            let of: usize = Painted::ALL.iter().position(|painted| painted.opacity_name() == Some(attribute)).unwrap_or(0);
            let mut values: Vec<f32> = written.iter().map(|value| share(value).map(|o| o.clamp(0.0, 1.0)).ok_or_else(|| refused("A0011", format!("`{value}` for `{attribute}` on `<{tag}>`: the import reads a number or a percentage")))).collect::<Result<Vec<f32>, Diagnostic>>()?;
            if starts_from_own {
                values.insert(0, own.paint_opacities[of]);
            }
            PlannedKeys::PaintOpacity(Painted::ALL[of], keys(values, &times, easing_at))
        }
        other => return Err(refused("A0013", format!("`<{tag}>` changes `{other}`: the import moves `transform` (with `<animateTransform>`), `opacity` and `stroke-dashoffset`, and changes the colors, their opacities and a shape's numbers"))),
    };
    Ok(Some(PlannedTrack { timing, keys: planned }))
}

/// A place on the path of an `<animateMotion>`: an end of one of the
/// straight pieces the path is cut into.
#[derive(Clone, Copy, Debug)]
struct PathPlace {
    point: [f32; 2],
    /// How far along the path the place is, from the path's start.
    far: f32,
    /// Which way the path goes into the place, and out of it, in
    /// degrees. The two differ at a corner.
    angle_in: f32,
    angle_out: f32,
    /// Whether a command of the path (a line, a curve) ends here.
    is_command_end: bool,
}

/// How many straight pieces a curve of a motion path is cut into.
///
/// Needed as a limit: the element's place is a key at each piece's end,
/// and a quarter circle in 16 pieces is off by a thousandth of its
/// radius.
const PIECES_OF_A_CURVE: usize = 16;

/// The places of `path`, in the order an element travels them.
///
/// A second `M` of the path is a jump: two places as far along as each
/// other.
fn places_of(path: &tiny_skia_path::Path) -> Vec<PathPlace> {
    let mut places: Vec<PathPlace> = Vec::new();
    let angle_of = |x: f32, y: f32| -> Option<f32> { (x.hypot(y) > 1e-6).then(|| y.atan2(x).to_degrees()) };
    // One straight piece to `to`, which the path enters at `angle_in`
    // and whose start it leaves at `angle_out` (`None`: as the piece
    // itself goes).
    let piece = |places: &mut Vec<PathPlace>, to: [f32; 2], angle_out: Option<f32>, angle_in: Option<f32>, is_command_end: bool| {
        let Some(from) = places.last_mut() else { return };
        let along: Option<f32> = angle_of(to[0] - from.point[0], to[1] - from.point[1]);
        let before: f32 = if from.angle_in.is_nan() { 0.0 } else { from.angle_in };
        let angle_out: f32 = angle_out.or(along).unwrap_or(before);
        from.angle_out = angle_out;
        if from.angle_in.is_nan() {
            from.angle_in = angle_out;
        }
        let far: f32 = from.far + (to[0] - from.point[0]).hypot(to[1] - from.point[1]);
        let angle_in: f32 = angle_in.or(along).unwrap_or(angle_out);
        places.push(PathPlace { point: to, far, angle_in, angle_out: angle_in, is_command_end });
    };
    let (mut start, mut at): ([f32; 2], [f32; 2]) = ([0.0; 2], [0.0; 2]);
    for segment in path.segments() {
        match segment {
            PathSegment::MoveTo(p) => {
                (start, at) = ([p.x, p.y], [p.x, p.y]);
                let far: f32 = places.last().map_or(0.0, |place| place.far);
                places.push(PathPlace { point: at, far, angle_in: f32::NAN, angle_out: f32::NAN, is_command_end: false });
            }
            PathSegment::LineTo(p) => {
                at = [p.x, p.y];
                piece(&mut places, at, None, None, true);
            }
            PathSegment::QuadTo(c, p) => {
                let (p0, c, p1): ([f32; 2], [f32; 2], [f32; 2]) = (at, [c.x, c.y], [p.x, p.y]);
                let on = |t: f32, axis: usize| (1.0 - t) * (1.0 - t) * p0[axis] + 2.0 * (1.0 - t) * t * c[axis] + t * t * p1[axis];
                let going = |t: f32, axis: usize| 2.0 * (1.0 - t) * (c[axis] - p0[axis]) + 2.0 * t * (p1[axis] - c[axis]);
                for at_piece in 1..=PIECES_OF_A_CURVE {
                    let (before, t): (f32, f32) = ((at_piece - 1) as f32 / PIECES_OF_A_CURVE as f32, at_piece as f32 / PIECES_OF_A_CURVE as f32);
                    piece(&mut places, [on(t, 0), on(t, 1)], angle_of(going(before, 0), going(before, 1)), angle_of(going(t, 0), going(t, 1)), at_piece == PIECES_OF_A_CURVE);
                }
                at = p1;
            }
            PathSegment::CubicTo(c1, c2, p) => {
                let (p0, c1, c2, p1): ([f32; 2], [f32; 2], [f32; 2], [f32; 2]) = (at, [c1.x, c1.y], [c2.x, c2.y], [p.x, p.y]);
                let on = |t: f32, axis: usize| {
                    let u: f32 = 1.0 - t;
                    u * u * u * p0[axis] + 3.0 * u * u * t * c1[axis] + 3.0 * u * t * t * c2[axis] + t * t * t * p1[axis]
                };
                let going = |t: f32, axis: usize| {
                    let u: f32 = 1.0 - t;
                    3.0 * u * u * (c1[axis] - p0[axis]) + 6.0 * u * t * (c2[axis] - c1[axis]) + 3.0 * t * t * (p1[axis] - c2[axis])
                };
                for at_piece in 1..=PIECES_OF_A_CURVE {
                    let (before, t): (f32, f32) = ((at_piece - 1) as f32 / PIECES_OF_A_CURVE as f32, at_piece as f32 / PIECES_OF_A_CURVE as f32);
                    piece(&mut places, [on(t, 0), on(t, 1)], angle_of(going(before, 0), going(before, 1)), angle_of(going(t, 0), going(t, 1)), at_piece == PIECES_OF_A_CURVE);
                }
                at = p1;
            }
            PathSegment::Close => {
                if at != start {
                    at = start;
                    piece(&mut places, at, None, None, true);
                }
            }
        }
    }
    for place in &mut places {
        if place.angle_in.is_nan() {
            (place.angle_in, place.angle_out) = (0.0, 0.0);
        }
    }
    places
}

/// The path a `d` text spells, read by `usvg` as it reads every path of
/// the SVG (arcs become curves, `h` and `v` become lines).
///
/// Returns `None` for a text that is no path, or a path of one point.
fn path_of(d: &str) -> Option<tiny_skia_path::Path> {
    fn first_path(group: &usvg::Group) -> Option<tiny_skia_path::Path> {
        group.children().iter().find_map(|node| match node {
            usvg::Node::Path(path) => Some(path.data().clone()),
            usvg::Node::Group(inner) => first_path(inner),
            _ => None,
        })
    }
    if d.contains(['"', '<', '&']) {
        return None;
    }
    let svg: String = format!(r##"<svg xmlns="http://www.w3.org/2000/svg" width="1" height="1"><path fill="none" stroke="#000" d="{d}"/></svg>"##);
    let tree: usvg::Tree = usvg::Tree::from_str(&svg, &usvg::Options::default(), &usvg::Resolvers::default()).ok()?;
    first_path(tree.root())
}

/// Where an element is, and which way the path goes there, `far` along
/// `places`.
fn place_at(places: &[PathPlace], far: f32) -> ([f32; 2], f32) {
    let after: usize = places.partition_point(|place| place.far <= far).clamp(1, places.len() - 1);
    let (from, to): (PathPlace, PathPlace) = (places[after - 1], places[after]);
    let span: f32 = to.far - from.far;
    let share: f32 = if span > 0.0 { ((far - from.far) / span).clamp(0.0, 1.0) } else { 1.0 };
    let turn: f32 = (to.angle_in - from.angle_out + 180.0).rem_euclid(360.0) - 180.0;
    ([from.point[0] + (to.point[0] - from.point[0]) * share, from.point[1] + (to.point[1] - from.point[1]) * share], from.angle_out + turn * share)
}

/// The track an `<animateMotion>` gives its target: the element's
/// transform, with a move to a place on the path before what the
/// element has by itself.
///
/// The path is `<mpath>`'s, or `path=`, or the points of `values=`, or
/// `from=` and `to=`. The element travels it at one speed
/// (`calcMode="paced"`, which these elements start with), or as
/// `keyPoints` with `keyTimes` say, or a command of the path in each
/// equal share of the time (`calcMode="linear"`).
///
/// Returns `None` for an element with no path, or a path of one point.
fn motion_track(element: roxmltree::Node, document: &roxmltree::Document, own: &Own<'_>, timing: Timing, line: u32) -> Result<Option<PlannedTrack>, Diagnostic> {
    let refused = |why: String| Diagnostic::error("A0011", line, why);
    let named_path: Option<&str> = element
        .children()
        .find(|child| child.is_element() && child.tag_name().name() == "mpath")
        .and_then(|mpath| mpath.attributes().find(|a| a.name() == "href").and_then(|a| a.value().strip_prefix('#')))
        .and_then(|id| document.descendants().find(|n| n.attribute("id") == Some(id)))
        .and_then(|path| path.attribute("d"));
    let points_of = |value: &str| -> Result<[f32; 2], Diagnostic> { numbers(value).and_then(|n| <[f32; 2]>::try_from(n).ok()).ok_or_else(|| refused(format!("`{value}` on `<animateMotion>`: the import reads a point as two numbers, such as `8,0`"))) };
    let d: String = match (named_path.or(element.attribute("path")), element.attribute("values"), element.attribute("from"), element.attribute("to")) {
        (Some(d), ..) => d.to_string(),
        (None, Some(values), ..) => {
            let points: Vec<[f32; 2]> = values.split(';').map(str::trim).filter(|value| !value.is_empty()).map(points_of).collect::<Result<Vec<[f32; 2]>, Diagnostic>>()?;
            points.iter().enumerate().map(|(at, [x, y])| format!("{}{x} {y}", if at == 0 { 'M' } else { 'L' })).collect()
        }
        (None, None, from, Some(to)) => {
            let ([x0, y0], [x1, y1]): ([f32; 2], [f32; 2]) = (from.map_or(Ok([0.0; 2]), points_of)?, points_of(to)?);
            format!("M{x0} {y0}L{x1} {y1}")
        }
        _ => return Ok(None),
    };
    let Some(path) = path_of(&d) else { return Ok(None) };
    let places: Vec<PathPlace> = places_of(&path);
    let Some(length) = places.last().map(|place| place.far).filter(|_| places.len() > 1) else { return Ok(None) };
    // Where along the path the element is at which share of the time.
    let mode: &str = element.attribute("calcMode").unwrap_or("paced");
    let shares = |name: &str| -> Result<Option<Vec<f32>>, Diagnostic> {
        let Some(written) = element.attribute(name) else { return Ok(None) };
        let read: Option<Vec<f32>> = written.split(';').map(str::trim).filter(|share| !share.is_empty()).map(|share| share.parse::<f32>().ok().filter(|share| (0.0..=1.0).contains(share))).collect();
        read.map(Some).ok_or_else(|| refused(format!("`{name}=\"{written}\"` on `<animateMotion>`: the import reads numbers from 0 to 1")))
    };
    let marks: Vec<(f32, f32)> = match mode {
        "paced" => vec![(0.0, 0.0), (1.0, length)],
        "linear" => {
            let times: Option<Vec<f32>> = shares("keyTimes")?;
            let fars: Vec<f32> = match shares("keyPoints")? {
                Some(points) => points.iter().map(|share| share * length).collect(),
                None => std::iter::once(0.0).chain(places.iter().filter(|place| place.is_command_end).map(|place| place.far)).collect(),
            };
            let times: Vec<f32> = times.unwrap_or_else(|| (0..fars.len()).map(|at| at as f32 / (fars.len() - 1).max(1) as f32).collect());
            if times.len() != fars.len() || times.windows(2).any(|pair| pair[1] < pair[0]) {
                return Err(refused(format!("`keyTimes` on `<animateMotion>`: {} times for {} places on the path — one for each, none before the one before it", times.len(), fars.len())));
            }
            times.into_iter().zip(fars).collect()
        }
        other => return Err(refused(format!("`calcMode=\"{other}\"` on `<animateMotion>`: the import reads `paced` and `linear`"))),
    };
    let turn: Option<f32> = match element.attribute("rotate") {
        None => None,
        Some("auto") => Some(0.0),
        Some("auto-reverse") => Some(180.0),
        Some(written) => {
            let degrees: f32 = written.trim().parse::<f32>().map_err(|_| refused(format!("`rotate=\"{written}\"` on `<animateMotion>`: the import reads `auto`, `auto-reverse` and a number of degrees")))?;
            return motion_keys(&places, &marks, None, degrees, own, timing, line);
        }
    };
    motion_keys(&places, &marks, turn, 0.0, own, timing, line)
}

/// The keys of an `<animateMotion>`: one at each place of the path the
/// element passes, at the time `marks` (a share of the time, how far
/// along) puts it there.
///
/// `along`: the element turns with the path, by that many degrees more
/// (`rotate="auto"` is 0). `fixed_degrees`: the turn of an element that
/// does not.
fn motion_keys(places: &[PathPlace], marks: &[(f32, f32)], along: Option<f32>, fixed_degrees: f32, own: &Own<'_>, timing: Timing, line: u32) -> Result<Option<PlannedTrack>, Diagnostic> {
    let mut keys: Vec<Key<Vec<TransformStep>>> = Vec::new();
    // The turn of the key before, which the next one stays within half
    // a turn of: a key at 350 degrees and one at 10 are 20 apart.
    let mut turned: Option<f32> = None;
    let mut key = |at: f32, point: [f32; 2], path_angle: f32| {
        let mut value: Vec<TransformStep> = Vec::with_capacity(2 + own.steps.len());
        value.push(TransformStep::Translate(point[0], point[1]));
        match along {
            Some(more) => {
                let wanted: f32 = path_angle + more;
                let degrees: f32 = turned.map_or(wanted, |before| before + (wanted - before + 180.0).rem_euclid(360.0) - 180.0);
                turned = Some(degrees);
                value.push(TransformStep::Rotate(degrees));
            }
            None if fixed_degrees != 0.0 => value.push(TransformStep::Rotate(fixed_degrees)),
            None => {}
        }
        value.extend_from_slice(own.steps);
        if keys.last().is_none_or(|last: &Key<Vec<TransformStep>>| last.at != at || last.value != value) {
            keys.push(Key { at, easing: KeyEasing::Linear, value });
        }
    };
    for pair in marks.windows(2) {
        let ((time_from, far_from), (time_to, far_to)): ((f32, f32), (f32, f32)) = (pair[0], pair[1]);
        let (point, angle) = place_at(places, far_from);
        key(time_from, point, angle);
        if time_to <= time_from || far_to == far_from {
            continue;
        }
        let time_of = |far: f32| time_from + (time_to - time_from) * (far - far_from) / (far_to - far_from);
        let is_between = |place: &&PathPlace| place.far > far_from.min(far_to) && place.far < far_from.max(far_to);
        if far_to > far_from {
            for place in places.iter().filter(is_between) {
                key(time_of(place.far), place.point, place.angle_in);
                key(time_of(place.far), place.point, place.angle_out);
            }
        } else {
            for place in places.iter().rev().filter(is_between) {
                key(time_of(place.far), place.point, place.angle_out);
                key(time_of(place.far), place.point, place.angle_in);
            }
        }
    }
    if let Some((time, far)) = marks.last() {
        let (point, angle) = place_at(places, *far);
        key(*time, point, angle);
    }
    if keys.len() > gogo_ui::outlines::MAX_KEYS {
        return Err(Diagnostic::error("A0011", line, format!("the path of `<animateMotion>` has {} places: the import reads up to {} — a path of fewer curves", keys.len(), gogo_ui::outlines::MAX_KEYS)));
    }
    if let [only] = keys.as_slice() {
        let end = Key { at: 1.0, easing: KeyEasing::Linear, value: only.value.clone() };
        keys.push(end);
    }
    Ok(Some(PlannedTrack { timing, keys: PlannedKeys::Transform(keys) }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_time_reads_as_these_elements_write_it() {
        assert_eq!([clock("2s"), clock("500ms"), clock("1.5"), clock("2min"), clock("01:30"), clock("0:01:30.5"), clock("-0.5s")], [Some(2.0), Some(0.5), Some(1.5), Some(120.0), Some(90.0), Some(90.5), Some(-0.5)]);
        assert_eq!([clock("click"), clock("a.end+1s"), clock("")], [None, None, None]);
    }

    #[test]
    fn a_motion_path_is_cut_into_places_with_the_way_it_goes() {
        let corner: Vec<PathPlace> = places_of(&path_of("M0 0H8V6").expect("a path"));
        assert_eq!(corner.iter().map(|place| (place.point, place.far, place.angle_in, place.angle_out)).collect::<Vec<_>>(), [([0.0, 0.0], 0.0, 0.0, 0.0), ([8.0, 0.0], 8.0, 0.0, 90.0), ([8.0, 6.0], 14.0, 90.0, 90.0)]);
        assert_eq!(place_at(&corner, 11.0), ([8.0, 3.0], 90.0));
        // A quarter circle: as long as a quarter of 2 pi r, within a
        // thousandth, and it leaves going right and arrives going down.
        let arc: Vec<PathPlace> = places_of(&path_of("M0 0A16 16 0 0 1 16 16").expect("a path"));
        let (first, last): (PathPlace, PathPlace) = (arc[0], arc[arc.len() - 1]);
        assert!((last.far - std::f32::consts::FRAC_PI_2 * 16.0).abs() < 0.03, "{}", last.far);
        assert!(first.angle_out.abs() < 0.01 && (last.angle_in - 90.0).abs() < 0.01, "{} {}", first.angle_out, last.angle_in);
        assert!(path_of("no path").is_none() && path_of("M4 4").is_none());
    }
}
