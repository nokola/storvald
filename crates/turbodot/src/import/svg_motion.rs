//! Reads the animation an SVG carries as CSS (`@keyframes` and the
//! `animation` properties) into the parts and tracks of
//! `gogo_ui::outlines::motion`. An SVG's own animation elements
//! (`<animate>` and the like) are read by `svg_smil` into tracks of the
//! same parts.
//!
//! Needed because `usvg`, which reads the SVG's shapes, skips animation
//! whole: without this an animated SVG imports as a still picture, with
//! no message. A browser plays the file as CSS says, so this module reads
//! CSS's rules as they are: which keyframes an element takes, how long
//! and how often, about which point it turns.
//!
//! It works on the SVG's text before `usvg` sees it (`plan`), and hands
//! `usvg` a changed text: each element that moves is put in a `<g>` with
//! an id of the import's own, so the element is found again in `usvg`'s
//! tree, and the `currentColor` of the file gets a color no shape has, so
//! the shapes that use it are told apart. A color that an animation
//! changes gets such a color too: `usvg` then says which shapes take it,
//! the element's own and those inside it with no color of their own.

use std::collections::HashMap;

use gogo_ui::Diagnostic;
use gogo_ui::outlines::motion::{Affine, Direction, Key, KeyColor, KeyEasing, Outside, Seconds, StepPlace, Timing, TransformStep};
use gogo_ui::page::Color_Straight_Srgb_4xU8_RGBA;

/// What starts the id of each `<g>` the import puts around an element
/// that moves.
const MARKER: &str = "gogo-import-part-";
/// What the id starts with that the import gives an element whose line
/// keeps its width and that has no id (`Plan::keeps_width_ids`).
const KEEPS_WIDTH_MARKER: &str = "gogo-import-keeps-width-";

/// What `plan` found in an SVG's text.
pub(crate) struct Plan {
    /// The SVG's text for `usvg`: as written, but each element that moves
    /// is inside a `<g>` with an id of the import's own, and takes no
    /// transform or opacity of its own where a track gives it one.
    pub text: String,
    pub parts: Vec<PlannedPart>,
    /// The color every `currentColor` of the text reads as in `usvg`'s
    /// tree: one that no shape of the SVG has. `None` when the SVG gives
    /// `currentColor` a color itself.
    pub current_color: Option<[u8; 3]>,
    /// The ids, in `text`, of the elements whose line keeps its width
    /// (`vector-effect="non-scaling-stroke"`). One with no id of its own
    /// has one of the import's in `text`.
    pub keeps_width_ids: Vec<String>,
    /// The colors that animations change (`fill`, `stroke`, `color`).
    pub colors: Vec<PlannedColor>,
    /// The opacities of a paint that animations change (`fill-opacity`,
    /// `stroke-opacity`).
    pub opacities: Vec<PlannedPaintOpacity>,
    /// The shapes whose numbers animations change (`d`, `r`, `width`,
    /// `stroke-width` and the like).
    pub shapes: Vec<PlannedShape>,
    /// The elements with an `id` that are drawn where they are written:
    /// each is a part of the picture a page can name, whether the file
    /// moves it or not. `text` keeps them as written.
    pub named: Vec<NamedElement>,
}

/// An element a page can name by its `id` (`part.<id>.<word>`).
pub(crate) struct NamedElement {
    pub id: String,
    /// The element's `transform-origin`, when the SVG writes one: the
    /// point a page's turn is about. `None`: the middle of its own box.
    pub origin: Option<Origin>,
}

/// The tags of the elements that are parts by their `id`.
const NAMED_TAGS: [&str; 9] = ["g", "path", "circle", "ellipse", "rect", "line", "polyline", "polygon", "use"];

/// The id of the `<g>` at the end of `Plan::text` that holds a copy of
/// each shape for each value an animation gives one of its numbers
/// (`key_copy_id`). Nothing in it is drawn.
pub(crate) const KEY_COPIES_MARKER: &str = "gogo-import-key-copies";
/// What the id starts with that the import gives a shape whose numbers
/// change and that has no id.
const SHAPE_MARKER: &str = "gogo-import-shape-";

/// The numbers that say where a shape is and how big, by the shape's
/// tag: what an animation may change a shape's outline with.
const GEOMETRY: [(&str, &[&str]); 7] =
    [("path", &["d"]), ("circle", &["cx", "cy", "r"]), ("ellipse", &["cx", "cy", "rx", "ry"]), ("rect", &["x", "y", "width", "height", "rx", "ry"]), ("line", &["x1", "y1", "x2", "y2"]), ("polygon", &["points"]), ("polyline", &["points"])];
/// Every name of `GEOMETRY`, and the two of a line that are numbers too.
pub(super) const SHAPE_NAMES: [&str; 17] = ["d", "cx", "cy", "r", "rx", "ry", "x", "y", "width", "height", "x1", "y1", "x2", "y2", "points", "stroke-width", "stroke-dasharray"];
/// The numbers of `GEOMETRY` that are a size. One at zero gets a ten
/// thousandth in `Plan::text`: `usvg` leaves a shape of no size out,
/// and a ring that grows from nothing must be there to grow.
const SIZES: [&str; 5] = ["r", "rx", "ry", "width", "height"];

/// A shape whose numbers animations change.
pub(crate) struct PlannedShape {
    /// The element's line in the SVG.
    pub line: u32,
    /// The element's id in `Plan::text`: its own, or one of the
    /// import's.
    pub id: String,
    /// The element's `pathLength`, which its dashes are measured
    /// against.
    pub path_length: Option<f32>,
    pub tracks: Vec<PlannedShapeTrack>,
}

/// One number of a shape with its keys. `None`: the shape's own value.
///
/// For a number of `GEOMETRY`, `Plan::text` holds a copy of the shape
/// with each written value (`key_copy_id`): the outline `usvg` gives the
/// copy is the shape's at that key.
pub(crate) struct PlannedShapeTrack {
    pub timing: Timing,
    /// One of `SHAPE_NAMES`.
    pub name: &'static str,
    pub keys: Vec<Key<Option<String>>>,
}

/// The id, in `Plan::text`, of the copy of shape `shape` of
/// `Plan::shapes` with the value of key `key` of its track `track`.
pub(crate) fn key_copy_id(shape: usize, track: usize, key: usize) -> String {
    format!("gogo-import-key-{shape}-{track}-{key}")
}

/// A value of a number of a shape, as an attribute of an SVG element
/// holds it: CSS's `path("…")` without its wrapper, a length without
/// `px`, a size of zero as a ten thousandth (`SIZES`).
///
/// Returns why the import does not read the value.
fn geometry_value(name: &str, written: &str) -> Result<String, String> {
    let written: &str = written.trim();
    let inner: &str = match (name, written.strip_prefix("path(").and_then(|rest| rest.strip_suffix(')'))) {
        ("d", Some(inside)) => inside.trim().trim_matches(['"', '\'']),
        _ => written,
    };
    if inner.is_empty() || inner.contains(['"', '<', '&', '(']) {
        return Err(format!("`{name}: {written}`: the import reads numbers, and a path as `path(\"…\")`"));
    }
    if matches!(name, "d" | "points") {
        return Ok(inner.to_string());
    }
    let number: &str = inner.strip_suffix("px").unwrap_or(inner).trim();
    if SIZES.contains(&name) && number.parse::<f32>() == Ok(0.0) {
        return Ok("0.0001".to_string());
    }
    Ok(number.to_string())
}

/// Where the shapes of an element, and of those inside it, take a color
/// from: the properties an animation may change the color of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Painted {
    Fill,
    Stroke,
    /// `color`: what `currentColor` is inside the element.
    Color,
}

impl Painted {
    pub const ALL: [Painted; 3] = [Painted::Fill, Painted::Stroke, Painted::Color];

    /// The property that holds the color.
    pub fn color_name(self) -> &'static str {
        match self {
            Painted::Fill => "fill",
            Painted::Stroke => "stroke",
            Painted::Color => "color",
        }
    }

    /// The property that holds the paint's opacity: `color` has none.
    pub fn opacity_name(self) -> Option<&'static str> {
        match self {
            Painted::Fill => Some("fill-opacity"),
            Painted::Stroke => Some("stroke-opacity"),
            Painted::Color => None,
        }
    }
}

/// A color of an element that animations change.
///
/// In `Plan::text` the element has `stand_in` in the color's place: a
/// color no shape of the SVG has. Each shape that `usvg` gives that
/// color takes this one, whether the element is the shape or the shape
/// is inside it and has no color of its own.
pub(crate) struct PlannedColor {
    /// The element's line in the SVG.
    pub line: u32,
    pub painted: Painted,
    pub stand_in: [u8; 3],
    /// The element's own color: what shows where no track says.
    pub rest: KeyColor,
    pub tracks: Vec<(Timing, Vec<Key<KeyColor>>)>,
}

/// An opacity of an element's paint that animations change. In
/// `Plan::text` the element has `stand_in` in its place, as a
/// `PlannedColor` has a color.
pub(crate) struct PlannedPaintOpacity {
    pub line: u32,
    pub painted: Painted,
    pub stand_in: f32,
    pub rest: f32,
    pub tracks: Vec<(Timing, Vec<Key<f32>>)>,
}

/// The opacity that stands for the `at`-th animated opacity of a paint
/// in `Plan::text`: one no shape is likely to have, written with four
/// decimals so each reads back as itself.
pub(crate) fn stand_in_opacity(at: usize) -> f32 {
    0.7391 + 0.0001 * at as f32
}

/// How many animated opacities of a paint an SVG may have: what
/// `stand_in_opacity` tells apart.
const MAX_PAINT_OPACITIES: usize = 1000;

/// An element that moves, as its text says. In `Plan::text` it is inside
/// a `<g>` whose id says which part of `Plan::parts` it is
/// (`part_of_marker`).
pub(crate) struct PlannedPart {
    /// The element's own `id`, or empty.
    pub id: String,
    /// The element's line in the SVG.
    pub line: u32,
    pub origin: Origin,
    /// The element's own transform, which a transform track takes the
    /// place of. Empty when no track moves the element's transform: then
    /// `Plan::text` keeps the transform on the element.
    pub rest_steps: Vec<TransformStep>,
    /// The element's own opacity, which an opacity track takes the place
    /// of. 1 when no track moves it: then `Plan::text` keeps it.
    pub rest_opacity: f32,
    /// Whether the SVG writes a `transform-origin` for the element. With
    /// none, what a page gives the part turns about the middle of its
    /// box, as a control does.
    pub is_origin_written: bool,
    /// The element's `pathLength`: how long its author says its path
    /// is, which its dashes are measured against.
    pub path_length: Option<f32>,
    pub tracks: Vec<PlannedTrack>,
}

#[derive(Clone)]
pub(crate) struct PlannedTrack {
    pub timing: Timing,
    pub keys: PlannedKeys,
}

#[derive(Clone)]
pub(crate) enum PlannedKeys {
    Transform(Vec<Key<Vec<TransformStep>>>),
    Opacity(Vec<Key<f32>>),
    /// `stroke-dashoffset`, in the units the SVG writes: of the
    /// element's `pathLength` when it has one.
    DashOffset(Vec<Key<f32>>),
    /// `fill`, `stroke` or `color`.
    Color(Painted, Vec<Key<KeyColor>>),
    /// `fill-opacity` or `stroke-opacity`.
    PaintOpacity(Painted, Vec<Key<f32>>),
    /// One of `SHAPE_NAMES`, with each value as written. `None`: the
    /// shape's own.
    Shape(&'static str, Vec<Key<Option<String>>>),
}

/// The point an element turns and grows about: CSS `transform-origin`,
/// with the box it is measured in (`transform-box`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Origin {
    pub x: OriginLength,
    pub y: OriginLength,
    /// Measured in the element's own box (`transform-box: fill-box`), not
    /// in the picture's view box.
    pub is_of_own_box: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum OriginLength {
    /// In the SVG's own units.
    Units(f32),
    /// A share of the box's width or height: `50%` and `center` are 0.5.
    Share(f32),
}

impl Origin {
    /// The origin as a point in the space the element's transform is
    /// written in. `view_size`: the width and height of the SVG's view
    /// box. `own_box`: the element's box (x, y, width, height), when
    /// `usvg` gives it one.
    pub fn point(&self, view_size: [f32; 2], own_box: Option<[f32; 4]>) -> [f32; 2] {
        let [x, y, w, h] = match (self.is_of_own_box, own_box) {
            (true, Some(own)) => own,
            _ => [0.0, 0.0, view_size[0], view_size[1]],
        };
        let along = |length: OriginLength, start: f32, size: f32| match length {
            OriginLength::Units(units) => start + units,
            OriginLength::Share(share) => start + share * size,
        };
        [along(self.x, x, w), along(self.y, y, h)]
    }
}

fn refused(code: &str, line: u32, message: impl Into<String>) -> Diagnostic {
    Diagnostic::error(code, line, message)
}

/// One `name: value` of a CSS rule, a keyframe or a `style=`.
#[derive(Clone, Debug, PartialEq)]
struct Declaration {
    name: String,
    value: String,
}

/// A CSS rule of a `<style>` element: `.wheel, g > path { … }`.
struct Rule {
    /// Each selector of the rule's list, or `None` for one this module
    /// does not match against elements (`:hover`, `[x]`).
    selectors: Vec<Option<Vec<SelectorStep>>>,
    declarations: Vec<Declaration>,
    line: u32,
}

/// One compound of a selector (`g.wheel#a`), and how it sits to the one
/// before it.
struct SelectorStep {
    /// The compound before must be the parent (`>`), not any element
    /// around.
    is_child: bool,
    tag: Option<String>,
    id: Option<String>,
    classes: Vec<String>,
}

/// One block of a `@keyframes`: the places it stands at, 0 to 1, and its
/// declarations.
struct KeyframeBlock {
    at: Vec<f32>,
    declarations: Vec<Declaration>,
}

#[derive(Default)]
struct Sheet {
    keyframes: HashMap<String, Vec<KeyframeBlock>>,
    rules: Vec<Rule>,
}

/// The names of the CSS properties that say how an element is animated.
const ANIMATION_NAMES: &[&str] = &["animation", "animation-name", "animation-duration", "animation-timing-function", "animation-delay", "animation-iteration-count", "animation-direction", "animation-fill-mode", "animation-play-state"];

/// CSS text without its comments.
fn without_comments(css: &str) -> String {
    let mut out: String = String::with_capacity(css.len());
    let mut rest: &str = css;
    while let Some(start) = rest.find("/*") {
        out.push_str(&rest[..start]);
        out.push(' ');
        rest = match rest[start + 2..].find("*/") {
            Some(end) => &rest[start + 2 + end + 2..],
            None => "",
        };
    }
    out.push_str(rest);
    out
}

/// Where the block that starts at `open` (a `{`) ends: the place of its
/// `}`, with the blocks inside it counted.
fn block_end(css: &str, open: usize) -> usize {
    let mut depth: usize = 0;
    for (i, c) in css[open..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return open + i;
                }
            }
            _ => {}
        }
    }
    css.len()
}

/// The parts of `text` between each `separator` that is not inside
/// brackets: `a, f(b, c)` at `,` is `a` and `f(b, c)`.
fn split_outside_brackets(text: &str, separator: char) -> Vec<&str> {
    let mut parts: Vec<&str> = Vec::new();
    let (mut depth, mut start): (usize, usize) = (0, 0);
    for (i, c) in text.char_indices() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            c if c == separator && depth == 0 => {
                parts.push(&text[start..i]);
                start = i + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(&text[start..]);
    parts
}

fn declarations(block: &str) -> Vec<Declaration> {
    split_outside_brackets(block, ';')
        .into_iter()
        .filter_map(|one| {
            let (name, value) = one.split_once(':')?;
            let value: &str = value.trim();
            let value: &str = value.strip_suffix("!important").map_or(value, str::trim_end);
            Some(Declaration { name: name.trim().to_ascii_lowercase(), value: value.to_string() })
        })
        .collect()
}

/// The last declaration of `name` in `declarations`, as CSS has a later
/// one win.
fn declared<'a>(declarations: &'a [Declaration], name: &str) -> Option<&'a str> {
    declarations.iter().rev().find(|d| d.name == name).map(|d| d.value.as_str())
}

fn selector(text: &str) -> Option<Vec<SelectorStep>> {
    let mut steps: Vec<SelectorStep> = Vec::new();
    let mut is_child: bool = false;
    for word in text.replace('>', " > ").split_whitespace() {
        if word == ">" {
            is_child = true;
            continue;
        }
        let mut step = SelectorStep { is_child, tag: None, id: None, classes: Vec::new() };
        is_child = false;
        // A compound is a tag, then `.class` and `#id` in any order.
        let mut rest: &str = word;
        let name_end = |text: &str| text.find(['.', '#']).unwrap_or(text.len());
        let tag: &str = &rest[..name_end(rest)];
        if !tag.is_empty() && tag != "*" {
            step.tag = Some(tag.to_string());
        }
        rest = &rest[tag.len()..];
        while !rest.is_empty() {
            let (mark, after): (&str, &str) = rest.split_at(1);
            let name: &str = &after[..name_end(after)];
            match mark {
                "." => step.classes.push(name.to_string()),
                _ => step.id = Some(name.to_string()),
            }
            rest = &after[name.len()..];
        }
        let is_plain = |name: &str| !name.is_empty() && name.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_');
        if !step.tag.iter().chain(step.id.iter()).chain(step.classes.iter()).all(|name| is_plain(name)) {
            return None;
        }
        steps.push(step);
    }
    (!steps.is_empty() && !is_child).then_some(steps)
}

/// Reads the rules and the keyframes of one `<style>` element into
/// `sheet`. `line`: the element's line.
fn read_sheet(css: &str, line: u32, sheet: &mut Sheet) {
    let css: String = without_comments(css);
    let mut at: usize = 0;
    while at < css.len() {
        let Some(open) = css[at..].find('{').map(|i| at + i) else { break };
        // A rule with no block (`@import …;`) ends at its `;`: what
        // stands after the last one is the head of this block.
        let head: &str = css[at..open].rsplit(';').next().unwrap_or("").trim();
        let end: usize = block_end(&css, open);
        let body: &str = &css[open + 1..end.min(css.len())];
        at = (end + 1).min(css.len());
        if let Some(rule) = head.strip_prefix('@') {
            let (word, name) = rule.split_once(char::is_whitespace).unwrap_or((rule, ""));
            if word == "keyframes" {
                sheet.keyframes.insert(name.trim().trim_matches(['"', '\'']).to_string(), keyframe_blocks(body));
            }
            // Other rules (`@media`, a prefixed `@-webkit-keyframes`) hold
            // nothing the import reads.
            continue;
        }
        sheet.rules.push(Rule { selectors: head.split(',').map(selector).collect(), declarations: declarations(body), line });
    }
}

fn keyframe_blocks(body: &str) -> Vec<KeyframeBlock> {
    let mut blocks: Vec<KeyframeBlock> = Vec::new();
    let mut at: usize = 0;
    while let Some(open) = body[at..].find('{').map(|i| at + i) {
        let end: usize = block_end(body, open);
        let places: Vec<f32> = body[at..open]
            .split(',')
            .filter_map(|place| match place.trim() {
                "from" => Some(0.0),
                "to" => Some(1.0),
                percent => percent.strip_suffix('%')?.trim().parse::<f32>().ok().map(|p| p / 100.0),
            })
            .filter(|place| (0.0..=1.0).contains(place))
            .collect();
        blocks.push(KeyframeBlock { at: places, declarations: declarations(&body[open + 1..end.min(body.len())]) });
        at = (end + 1).min(body.len());
    }
    blocks
}

fn matches(node: roxmltree::Node, step: &SelectorStep) -> bool {
    step.tag.as_deref().is_none_or(|tag| node.tag_name().name() == tag)
        && step.id.as_deref().is_none_or(|id| node.attribute("id") == Some(id))
        && step.classes.iter().all(|class| node.attribute("class").is_some_and(|classes| classes.split_whitespace().any(|c| c == class)))
}

/// Whether `node` is what `steps` selects: the last step is the node, and
/// each step before it is its parent or an element around it.
fn selects(steps: &[SelectorStep], node: roxmltree::Node) -> bool {
    let Some((last, before)) = steps.split_last() else { return true };
    if !matches(node, last) {
        return false;
    }
    if before.is_empty() {
        return true;
    }
    let mut around = node.ancestors().skip(1).filter(|n| n.is_element());
    if last.is_child {
        return around.next().is_some_and(|parent| selects(before, parent));
    }
    around.any(|ancestor| selects(before, ancestor))
}

/// How strongly a selector binds, as CSS counts it: ids, then classes,
/// then tags.
fn weight(steps: &[SelectorStep]) -> u32 {
    steps.iter().map(|s| u32::from(s.id.is_some()) * 10_000 + s.classes.len() as u32 * 100 + u32::from(s.tag.is_some())).sum()
}

/// The value of the property `name` on `node`, as CSS decides between a
/// `style=`, the rules of the `<style>` elements and (for a property an
/// SVG also takes as an attribute) the attribute. Not inherited: the
/// properties this module asks for are not.
fn value_of(node: roxmltree::Node, sheet: &Sheet, name: &str) -> Option<String> {
    if let Some(style) = node.attribute("style")
        && let Some(value) = declared(&declarations(style), name)
    {
        return Some(value.to_string());
    }
    let mut best: Option<(u32, &str)> = None;
    for rule in &sheet.rules {
        let Some(value) = declared(&rule.declarations, name) else { continue };
        let strongest: Option<u32> = rule.selectors.iter().flatten().filter(|steps| selects(steps, node)).map(|steps| weight(steps)).max();
        // A later rule of the same weight wins.
        if let Some(w) = strongest
            && best.is_none_or(|(b, _)| w >= b)
        {
            best = Some((w, value));
        }
    }
    best.map(|(_, value)| value.to_string()).or_else(|| matches!(name, "transform" | "opacity" | "transform-origin" | "stroke-dashoffset" | "vector-effect" | "fill" | "stroke" | "color" | "fill-opacity" | "stroke-opacity").then(|| node.attribute(name).map(str::to_string)).flatten())
}

/// A CSS time (`1.6s`, `200ms`, `-.5s`) in seconds.
fn seconds(word: &str) -> Option<f32> {
    if let Some(ms) = word.strip_suffix("ms") {
        return ms.parse::<f32>().ok().map(|v| v / 1000.0);
    }
    word.strip_suffix('s')?.parse::<f32>().ok()
}

/// The numbers a CSS function takes: `name(` to `)`, split at commas and
/// spaces.
fn arguments<'a>(word: &'a str, name: &str) -> Option<Vec<&'a str>> {
    let inside: &str = word.strip_prefix(name)?.strip_prefix('(')?.strip_suffix(')')?;
    Some(inside.split([',', ' ']).map(str::trim).filter(|a| !a.is_empty()).collect())
}

/// A CSS timing function (`ease-in-out`, `steps(4, end)`,
/// `cubic-bezier(.2, 0, 0, 1)`), or `None` for a word that is none.
fn easing(word: &str) -> Option<KeyEasing> {
    Some(match word {
        "linear" => KeyEasing::Linear,
        "ease" => KeyEasing::EASE,
        "ease-in" => KeyEasing::EASE_IN,
        "ease-out" => KeyEasing::EASE_OUT,
        "ease-in-out" => KeyEasing::EASE_IN_OUT,
        "step-start" => KeyEasing::Steps(1, StepPlace::Start),
        "step-end" => KeyEasing::Steps(1, StepPlace::End),
        _ => {
            if let Some(numbers) = arguments(word, "cubic-bezier") {
                let numbers: Vec<f32> = numbers.iter().filter_map(|n| n.parse().ok()).collect();
                let [x1, y1, x2, y2] = numbers.as_slice() else { return None };
                return Some(KeyEasing::Bezier([x1.clamp(0.0, 1.0), *y1, x2.clamp(0.0, 1.0), *y2]));
            }
            let parts: Vec<&str> = arguments(word, "steps")?;
            let count: u32 = parts.first()?.parse().ok().filter(|count| *count > 0)?;
            let place: StepPlace = match parts.get(1).copied() {
                None | Some("end" | "jump-end") => StepPlace::End,
                Some("start" | "jump-start") => StepPlace::Start,
                Some("jump-none") => StepPlace::Neither,
                Some("jump-both") => StepPlace::Both,
                Some(_) => return None,
            };
            KeyEasing::Steps(count, place)
        }
    })
}

/// One animation of an element: one item of its `animation` list.
#[derive(Clone, Debug, PartialEq)]
struct Animation {
    name: String,
    timing: Timing,
    easing: KeyEasing,
    is_paused: bool,
}

impl Animation {
    fn new() -> Animation {
        Animation { name: String::new(), timing: Timing { length: Seconds(0.0), delay: Seconds(0.0), repeats: 1.0, direction: Direction::Forward, outside: Outside::Rest, starts_again_every: None }, easing: KeyEasing::EASE, is_paused: false }
    }
}

fn direction(word: &str) -> Option<Direction> {
    Some(match word {
        "normal" => Direction::Forward,
        "reverse" => Direction::Backward,
        "alternate" => Direction::ThereAndBack,
        "alternate-reverse" => Direction::BackAndThere,
        _ => return None,
    })
}

fn outside(word: &str) -> Option<Outside> {
    Some(match word {
        "none" => Outside::Rest,
        "forwards" => Outside::HoldEnd,
        "backwards" => Outside::HoldStart,
        "both" => Outside::HoldBoth,
        _ => return None,
    })
}

fn repeats(word: &str) -> Option<f32> {
    if word == "infinite" {
        return Some(f32::INFINITY);
    }
    word.parse::<f32>().ok().filter(|count| *count >= 0.0)
}

/// One item of an `animation` list (`spin 2s linear infinite`), read as
/// CSS reads the shorthand: the first time is the length and the second
/// the delay, each other word is the first property it can be, and a word
/// that is none of them is the name.
fn animation(item: &str) -> Animation {
    let mut out: Animation = Animation::new();
    let (mut has_length, mut has_direction, mut has_outside, mut has_easing, mut has_repeats): (bool, bool, bool, bool, bool) = (false, false, false, false, false);
    for word in split_outside_brackets(item.trim(), ' ').into_iter().map(str::trim).filter(|w| !w.is_empty()) {
        if let Some(time) = seconds(word) {
            if has_length {
                out.timing.delay = Seconds(time);
            } else {
                out.timing.length = Seconds(time);
                has_length = true;
            }
        } else if let (false, Some(e)) = (has_easing, easing(word)) {
            out.easing = e;
            has_easing = true;
        } else if let (false, Some(count)) = (has_repeats, repeats(word)) {
            out.timing.repeats = count;
            has_repeats = true;
        } else if let (false, Some(d)) = (has_direction, direction(word)) {
            out.timing.direction = d;
            has_direction = true;
        } else if let (false, Some(o)) = (has_outside, outside(word)) {
            out.timing.outside = o;
            has_outside = true;
        } else if word == "running" || word == "paused" {
            out.is_paused = word == "paused";
        } else {
            out.name = word.trim_matches(['"', '\'']).to_string();
        }
    }
    out
}

/// The animations of `node`, from its `animation` and the properties
/// that spell one part of it each (`animation-delay`).
///
/// Returns an error for a value this module does not read: a word of one
/// of those properties that CSS does not have there.
fn animations_of(node: roxmltree::Node, sheet: &Sheet, line: u32) -> Result<Vec<Animation>, Diagnostic> {
    let mut list: Vec<Animation> = match value_of(node, sheet, "animation") {
        Some(value) => split_outside_brackets(&value, ',').into_iter().map(animation).collect(),
        None => Vec::new(),
    };
    if let Some(names) = value_of(node, sheet, "animation-name") {
        let names: Vec<&str> = names.split(',').map(str::trim).collect();
        list.resize(names.len(), Animation::new());
        for (one, name) in list.iter_mut().zip(names) {
            one.name = name.trim_matches(['"', '\'']).to_string();
        }
    }
    // A list shorter than the list of animations starts again.
    let mut spelled = |property: &str, set: &mut dyn FnMut(&mut Animation, &str) -> bool| -> Result<(), Diagnostic> {
        let Some(value) = value_of(node, sheet, property) else { return Ok(()) };
        let words: Vec<&str> = split_outside_brackets(&value, ',').into_iter().map(str::trim).collect();
        for (i, one) in list.iter_mut().enumerate() {
            let word: &str = words[i % words.len()];
            if !set(one, word) {
                return Err(refused("A0012", line, format!("`{property}: {word}`: the import does not read this value")));
            }
        }
        Ok(())
    };
    spelled("animation-duration", &mut |a, w| seconds(w).map(|s| a.timing.length = Seconds(s)).is_some())?;
    spelled("animation-delay", &mut |a, w| seconds(w).map(|s| a.timing.delay = Seconds(s)).is_some())?;
    spelled("animation-timing-function", &mut |a, w| easing(w).map(|e| a.easing = e).is_some())?;
    spelled("animation-iteration-count", &mut |a, w| repeats(w).map(|r| a.timing.repeats = r).is_some())?;
    spelled("animation-direction", &mut |a, w| direction(w).map(|d| a.timing.direction = d).is_some())?;
    spelled("animation-fill-mode", &mut |a, w| outside(w).map(|o| a.timing.outside = o).is_some())?;
    spelled("animation-play-state", &mut |a, w| {
        a.is_paused = w == "paused";
        w == "paused" || w == "running"
    })?;
    list.retain(|one| !one.name.is_empty() && one.name != "none");
    Ok(list)
}

/// A CSS or SVG length in the SVG's own units: a plain number or `px`.
pub(super) fn units(word: &str) -> Option<f32> {
    word.strip_suffix("px").unwrap_or(word).parse::<f32>().ok()
}

/// A CSS angle in degrees. A plain number is degrees, as in an SVG
/// attribute.
fn degrees(word: &str) -> Option<f32> {
    let number = |text: &str| text.parse::<f32>().ok();
    if let Some(turns) = word.strip_suffix("turn") {
        return number(turns).map(|t| t * 360.0);
    }
    if let Some(grads) = word.strip_suffix("grad") {
        return number(grads).map(|g| g * 0.9);
    }
    if let Some(radians) = word.strip_suffix("rad") {
        return number(radians).map(f32::to_degrees);
    }
    number(word.strip_suffix("deg").unwrap_or(word))
}

/// A share: a plain number, or a percentage (`50%` is 0.5).
pub(super) fn share(word: &str) -> Option<f32> {
    match word.strip_suffix('%') {
        Some(percent) => percent.parse::<f32>().ok().map(|p| p / 100.0),
        None => word.parse::<f32>().ok(),
    }
}

/// A transform list (`translate(4px, 0) rotate(20deg)`, or an SVG
/// attribute's `rotate(20 8 8)`) as steps.
///
/// Returns why the import does not read it: a function that moves in
/// depth, or a length that is not in the SVG's own units.
fn transform_steps(value: &str) -> Result<Vec<TransformStep>, String> {
    let value: &str = value.trim();
    if value.is_empty() || value == "none" {
        return Ok(Vec::new());
    }
    let mut steps: Vec<TransformStep> = Vec::new();
    let mut rest: &str = value;
    while !rest.trim().is_empty() {
        let rest_trimmed: &str = rest.trim_start_matches([' ', ',', '\n', '\t', '\r']);
        let (Some(open), Some(close)) = (rest_trimmed.find('('), rest_trimmed.find(')')) else { return Err(format!("`{value}` is not a list of transform functions")) };
        let name: &str = rest_trimmed[..open].trim();
        let words: Vec<&str> = rest_trimmed[open + 1..close].split([',', ' ']).map(str::trim).filter(|a| !a.is_empty()).collect();
        rest = &rest_trimmed[close + 1..];
        let bad = || format!("`{name}({})`: the import reads lengths in the SVG's own units (a plain number or `px`) and angles in `deg`, `rad`, `grad` or `turn`", words.join(", "));
        let lengths: Option<Vec<f32>> = words.iter().map(|w| units(w)).collect();
        let angles: Option<Vec<f32>> = words.iter().map(|w| degrees(w)).collect();
        let shares: Option<Vec<f32>> = words.iter().map(|w| share(w)).collect();
        steps.push(match (name, words.len()) {
            ("translate", 1 | 2) => {
                let l: Vec<f32> = lengths.ok_or_else(bad)?;
                TransformStep::Translate(l[0], l.get(1).copied().unwrap_or(0.0))
            }
            ("translateX", 1) => TransformStep::Translate(lengths.ok_or_else(bad)?[0], 0.0),
            ("translateY", 1) => TransformStep::Translate(0.0, lengths.ok_or_else(bad)?[0]),
            ("scale", 1 | 2) => {
                let s: Vec<f32> = shares.ok_or_else(bad)?;
                TransformStep::Scale(s[0], s.get(1).copied().unwrap_or(s[0]))
            }
            ("scaleX", 1) => TransformStep::Scale(shares.ok_or_else(bad)?[0], 1.0),
            ("scaleY", 1) => TransformStep::Scale(1.0, shares.ok_or_else(bad)?[0]),
            ("rotate", 1) => TransformStep::Rotate(angles.ok_or_else(bad)?[0]),
            // An SVG attribute's turn about a point.
            ("rotate", 3) => {
                let (angle, center): (f32, Vec<f32>) = (degrees(words[0]).ok_or_else(bad)?, words[1..].iter().map(|w| units(w)).collect::<Option<Vec<f32>>>().ok_or_else(bad)?);
                TransformStep::Matrix(Affine::about([center[0], center[1]], Affine::rotate(angle)))
            }
            ("skewX", 1) => TransformStep::SkewX(angles.ok_or_else(bad)?[0]),
            ("skewY", 1) => TransformStep::SkewY(angles.ok_or_else(bad)?[0]),
            ("skew", 1 | 2) => {
                let a: Vec<f32> = angles.ok_or_else(bad)?;
                TransformStep::Matrix(Affine([1.0, a.get(1).copied().unwrap_or(0.0).to_radians().tan(), a[0].to_radians().tan(), 1.0, 0.0, 0.0]))
            }
            ("matrix", 6) => {
                let m: Vec<f32> = words.iter().map(|w| w.parse::<f32>().ok()).collect::<Option<Vec<f32>>>().ok_or_else(bad)?;
                TransformStep::Matrix(Affine([m[0], m[1], m[2], m[3], m[4], m[5]]))
            }
            _ => return Err(format!("`{name}(…)`: the import reads `translate`, `scale`, `rotate`, `skew` (each also as `…X` and `…Y`) and `matrix`")),
        });
    }
    Ok(steps)
}

/// A `transform-origin` value (`16px 26px`, `center`, `50% 100%`).
fn origin(value: Option<&str>, is_of_own_box: bool) -> Result<Origin, String> {
    let mut out = Origin { x: OriginLength::Units(0.0), y: OriginLength::Units(0.0), is_of_own_box };
    let Some(value) = value else { return Ok(out) };
    let length = |word: &str| -> Result<OriginLength, String> {
        match word {
            "left" | "top" => Ok(OriginLength::Share(0.0)),
            "center" => Ok(OriginLength::Share(0.5)),
            "right" | "bottom" => Ok(OriginLength::Share(1.0)),
            _ => match word.strip_suffix('%') {
                Some(percent) => percent.parse::<f32>().map(|p| OriginLength::Share(p / 100.0)).map_err(|_| format!("`transform-origin: {value}`")),
                None => units(word).map(OriginLength::Units).ok_or_else(|| format!("`transform-origin: {value}`: the import reads a plain number, `px`, a percentage, `left`, `center`, `right`, `top` and `bottom`")),
            },
        }
    };
    // A third word is the depth, which a flat picture has no use for.
    let words: Vec<&str> = value.split_whitespace().take(2).collect();
    match words.as_slice() {
        [one] if matches!(*one, "top" | "bottom") => {
            out.x = OriginLength::Share(0.5);
            out.y = length(one)?;
        }
        [one] => {
            out.x = length(one)?;
            out.y = OriginLength::Share(0.5);
        }
        [first, second] if matches!(*first, "top" | "bottom") || matches!(*second, "left" | "right") => {
            out.x = length(second)?;
            out.y = length(first)?;
        }
        [first, second] => {
            out.x = length(first)?;
            out.y = length(second)?;
        }
        _ => {}
    }
    Ok(out)
}

/// The keys one property takes from the blocks of a `@keyframes`, with a
/// key of `rest` at each end the blocks leave open: CSS mixes with the
/// element's own value there.
///
/// Returns `None` when no block names the property.
fn keys_of<T: Clone>(blocks: &[KeyframeBlock], property: &str, default_easing: KeyEasing, rest: &T, read: impl Fn(&str) -> Result<T, Diagnostic>) -> Result<Option<Vec<Key<T>>>, Diagnostic> {
    let mut keys: Vec<Key<T>> = Vec::new();
    for block in blocks {
        let Some(value) = declared(&block.declarations, property) else { continue };
        let value: T = read(value)?;
        let easing: KeyEasing = declared(&block.declarations, "animation-timing-function").and_then(easing).unwrap_or(default_easing);
        for at in &block.at {
            // A later block at the same place takes the earlier one's.
            keys.retain(|key| key.at != *at);
            keys.push(Key { at: *at, easing, value: value.clone() });
        }
    }
    if keys.is_empty() {
        return Ok(None);
    }
    keys.sort_by(|a, b| a.at.total_cmp(&b.at));
    if keys[0].at > 0.0 {
        keys.insert(0, Key { at: 0.0, easing: default_easing, value: rest.clone() });
    }
    if keys[keys.len() - 1].at < 1.0 {
        keys.push(Key { at: 1.0, easing: default_easing, value: rest.clone() });
    }
    Ok(Some(keys))
}

/// A change to the SVG's text: `length` bytes at `at` become `text`.
struct TextChange {
    at: usize,
    length: usize,
    text: String,
}

/// Where the name of the tag that starts at `start` (its `<`) ends in
/// `text`: the place to put a new attribute.
fn tag_name_end(text: &str, start: usize) -> usize {
    start + 1 + text[start + 1..].find(|c: char| c.is_whitespace() || c == '/' || c == '>').unwrap_or(0)
}

/// A color as CSS writes one (`#f80`, `rgb(…)`, `hsl(…)`, a name).
/// `none` and `transparent` are a color that shows nothing.
///
/// Returns `None` for `currentColor`, a `url(…)` and what is no color.
pub(super) fn color(word: &str) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
    let word: &str = word.trim();
    if word.eq_ignore_ascii_case("none") || word.eq_ignore_ascii_case("transparent") {
        return Some(Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 0]));
    }
    let read: svgtypes::Color = word.parse().ok()?;
    Some(Color_Straight_Srgb_4xU8_RGBA([read.red, read.green, read.blue, read.alpha]))
}

/// The value of a property that an element takes from the elements
/// around it when it has none: its own, or the nearest one around it.
fn inherited(node: roxmltree::Node, sheet: &Sheet, name: &str) -> Option<String> {
    node.ancestors().filter(|around| around.is_element()).find_map(|around| value_of(around, sheet, name))
}

/// A color of a key: a written one, or `currentColor`, which is
/// `current`: the `color` of the element the key is on.
///
/// Returns `None` for a `url(…)` and what is no color.
pub(super) fn key_color(word: &str, current: Option<KeyColor>) -> Option<KeyColor> {
    if word.trim().eq_ignore_ascii_case("currentcolor") { current } else { color(word).map(KeyColor::Written) }
}

/// The color an element has by itself for `painted`: a written one, or
/// the page's (`currentColor` with no `color` written in the SVG).
///
/// Returns `None` for a gradient, and for what is no color.
fn own_color(node: roxmltree::Node, sheet: &Sheet, painted: Painted) -> Option<KeyColor> {
    let written: Option<String> = inherited(node, sheet, painted.color_name());
    match (written.as_deref().map(str::trim), painted) {
        (Some(word), Painted::Fill | Painted::Stroke) if word.eq_ignore_ascii_case("currentcolor") => own_color(node, sheet, Painted::Color),
        (Some(word), Painted::Color) if word.eq_ignore_ascii_case("currentcolor") => Some(KeyColor::Current),
        (Some(word), _) => color(word).map(KeyColor::Written),
        (None, Painted::Fill) => color("black").map(KeyColor::Written),
        (None, Painted::Stroke) => color("none").map(KeyColor::Written),
        (None, Painted::Color) => Some(KeyColor::Current),
    }
}

/// The colors no shape of `text` is likely to have: those whose hex
/// name is not written in the text. Not the ones `unused_color` gives.
fn unused_colors(text: &str) -> impl Iterator<Item = [u8; 3]> {
    let lower: String = text.to_ascii_lowercase();
    (200u8..=253).rev().flat_map(|g| (0u8..=255).map(move |n| [1, g, n])).filter(move |[r, g, b]| !lower.contains(&format!("{r:02x}{g:02x}{b:02x}")))
}

/// A color no shape of `text` is likely to have: one whose hex name is
/// not written in the text.
fn unused_color(text: &str) -> [u8; 3] {
    let lower: String = text.to_ascii_lowercase();
    (0u8..=255).map(|n| [1, 254, n]).find(|[r, g, b]| !lower.contains(&format!("{r:02x}{g:02x}{b:02x}"))).unwrap_or([1, 254, 0])
}

/// Reads the animation of an SVG, `text` parsed as `document`.
///
/// Returns the plan: the text for `usvg` and the parts that move. Or the
/// first thing the import does not read, with an `A` code and its line:
/// an animated property it does not move, a value it has no rule for,
/// keyframes the file does not have, an animated element that is not
/// drawn where it is written.
pub(crate) fn plan(text: &str, document: &roxmltree::Document) -> Result<Plan, Diagnostic> {
    let line_of = |node: roxmltree::Node| document.text_pos_at(node.range().start).row;
    let mut sheet: Sheet = Sheet::default();
    for style in document.descendants().filter(|n| n.is_element() && n.tag_name().name() == "style") {
        let css: String = style.children().filter_map(|child| child.text()).collect();
        read_sheet(&css, line_of(style), &mut sheet);
    }
    for rule in &sheet.rules {
        if rule.selectors.iter().any(Option::is_none) && rule.declarations.iter().any(|d| ANIMATION_NAMES.contains(&d.name.as_str())) {
            return Err(refused("A0012", rule.line, "an `animation` in a rule whose selector the import does not read: it reads tags, `.class`, `#id`, and those inside each other (`g .dot`, `g > path`)"));
        }
    }
    let (elements, event_start): (Vec<super::svg_smil::Element>, Option<super::svg_smil::EventStart>) = super::svg_smil::elements(document)?;
    let mut changes: Vec<TextChange> = Vec::new();
    let mut parts: Vec<PlannedPart> = Vec::new();
    let mut colors: Vec<PlannedColor> = Vec::new();
    let mut opacities: Vec<PlannedPaintOpacity> = Vec::new();
    let mut shapes: Vec<PlannedShape> = Vec::new();
    // The copies of the shapes whose numbers change, as SVG text.
    let mut key_copies: String = String::new();
    // The ids the import gives elements that have none.
    let mut given_ids: HashMap<roxmltree::NodeId, String> = HashMap::new();
    let mut stand_in_colors = unused_colors(text);
    let mut named: Vec<NamedElement> = Vec::new();
    for node in document.descendants().filter(|n| n.is_element()) {
        let line: u32 = line_of(node);
        let tag: &str = node.tag_name().name();
        if let Some(id) = node.attribute("id")
            && NAMED_TAGS.contains(&tag)
            && !node.ancestors().skip(1).any(|around| matches!(around.tag_name().name(), "defs" | "clipPath" | "mask" | "pattern" | "marker" | "symbol"))
        {
            let is_of_own_box: bool = value_of(node, &sheet, "transform-box").as_deref() == Some("fill-box");
            let written: Option<String> = value_of(node, &sheet, "transform-origin");
            named.push(NamedElement { id: id.to_string(), origin: written.and_then(|written| origin(Some(&written), is_of_own_box).ok()) });
        }
        let animations: Vec<Animation> = animations_of(node, &sheet, line)?;
        if let (false, Some(event)) = (animations.is_empty(), &event_start) {
            return Err(refused("A0011", line, format!("a CSS `animation`, which starts by itself, in a file where an animation element waits for `{}` (line {}): the import gives a file one start, which the page plays (`on:tap=play(…)`)", event.name, event.line)));
        }
        // What changes the element: CSS's `animation`, or the first of
        // the SVG's own animation elements for it.
        let own_element: Option<&str> = elements.iter().find(|element| element.target == node.id()).map(|element| element.node.tag_name().name());
        let what: String = match (animations.is_empty(), own_element) {
            (true, None) => continue,
            (true, Some(own_element)) => format!("`<{own_element}>`"),
            (false, _) => "`animation`".to_string(),
        };
        if node == document.root_element() {
            return Err(refused("A0015", line, format!("{what} on the `<svg>` itself: the import moves what is inside the SVG — put what moves in a `<g>`, and animate that")));
        }
        if let Some(around) = node.ancestors().skip(1).find(|a| matches!(a.tag_name().name(), "defs" | "clipPath" | "mask" | "pattern" | "marker" | "symbol")) {
            return Err(refused("A0015", line, format!("{what} on `<{tag}>` inside `<{}>`: the import moves only an element that is drawn where it is written", around.tag_name().name())));
        }
        let is_of_own_box: bool = match value_of(node, &sheet, "transform-box").as_deref() {
            None | Some("view-box") => false,
            Some("fill-box") => true,
            Some(other) => return Err(refused("A0012", line, format!("`transform-box: {other}`: the import reads `view-box` and `fill-box`"))),
        };
        let own_origin: Origin = origin(value_of(node, &sheet, "transform-origin").as_deref(), is_of_own_box).map_err(|why| refused("A0012", line, why))?;
        let own_transform: Option<String> = value_of(node, &sheet, "transform");
        let own_steps: Vec<TransformStep> = transform_steps(own_transform.as_deref().unwrap_or("")).map_err(|why| refused("A0012", line, why))?;
        let own_opacity: f32 = value_of(node, &sheet, "opacity").and_then(|v| share(&v)).unwrap_or(1.0).clamp(0.0, 1.0);
        let own_dash_offset: f32 = value_of(node, &sheet, "stroke-dashoffset").and_then(|v| units(&v)).unwrap_or(0.0);
        let own_colors: [Option<KeyColor>; 3] = Painted::ALL.map(|painted| own_color(node, &sheet, painted));
        let own_paint_opacities: [f32; 3] = Painted::ALL.map(|painted| painted.opacity_name().and_then(|name| inherited(node, &sheet, name)).and_then(|v| share(&v)).unwrap_or(1.0).clamp(0.0, 1.0));
        let mut tracks: Vec<PlannedTrack> = Vec::new();
        for animation in &animations {
            if animation.is_paused {
                return Err(refused("A0012", line, "`paused`: the import does not read an animation that stands still — remove it for a still picture"));
            }
            let Some(blocks) = sheet.keyframes.get(&animation.name) else {
                return Err(refused("A0014", line, format!("`animation: {}`: the SVG has no `@keyframes {}`", animation.name, animation.name)));
            };
            for block in blocks {
                if let Some(other) = block.declarations.iter().find(|d| !matches!(d.name.as_str(), "transform" | "opacity" | "stroke-dashoffset" | "fill" | "stroke" | "color" | "fill-opacity" | "stroke-opacity" | "animation-timing-function") && !SHAPE_NAMES.contains(&d.name.as_str())) {
                    return Err(refused("A0013", line, format!("`@keyframes {}` changes `{}`: the import moves `transform`, `opacity` and `stroke-dashoffset`, and changes the colors, their opacities and a shape's numbers", animation.name, other.name)));
                }
            }
            let transform_keys = keys_of(blocks, "transform", animation.easing, &own_steps, |value| transform_steps(value).map_err(|why| refused("A0012", line, why)))?;
            if let Some(keys) = transform_keys {
                tracks.push(PlannedTrack { timing: animation.timing, keys: PlannedKeys::Transform(keys) });
            }
            let opacity_keys = keys_of(blocks, "opacity", animation.easing, &own_opacity, |value| share(value).map(|o| o.clamp(0.0, 1.0)).ok_or_else(|| refused("A0012", line, format!("`opacity: {value}`: the import reads a number or a percentage"))))?;
            if let Some(keys) = opacity_keys {
                tracks.push(PlannedTrack { timing: animation.timing, keys: PlannedKeys::Opacity(keys) });
            }
            let dash_keys = keys_of(blocks, "stroke-dashoffset", animation.easing, &own_dash_offset, |value| units(value).ok_or_else(|| refused("A0012", line, format!("`stroke-dashoffset: {value}`: the import reads a number, with `px` or no unit"))))?;
            if let Some(keys) = dash_keys {
                tracks.push(PlannedTrack { timing: animation.timing, keys: PlannedKeys::DashOffset(keys) });
            }
            for name in SHAPE_NAMES {
                if let Some(keys) = keys_of(blocks, name, animation.easing, &None, |value| Ok(Some(value.to_string())))? {
                    tracks.push(PlannedTrack { timing: animation.timing, keys: PlannedKeys::Shape(name, keys) });
                }
            }
            for (at, painted) in Painted::ALL.into_iter().enumerate() {
                let name: &str = painted.color_name();
                let rest: KeyColor = own_colors[at].unwrap_or(KeyColor::Current);
                let color_keys = keys_of(blocks, name, animation.easing, &rest, |value| key_color(value, own_colors[2]).ok_or_else(|| refused("A0012", line, format!("`{name}: {value}`: the import mixes a color written as `#hex`, `rgb(…)`, `hsl(…)` or a name, and `currentColor`"))))?;
                if let Some(keys) = color_keys {
                    if own_colors[at].is_none() {
                        return Err(refused("A0012", line, own_color_is_not_written(name)));
                    }
                    tracks.push(PlannedTrack { timing: animation.timing, keys: PlannedKeys::Color(painted, keys) });
                }
                let Some(name) = painted.opacity_name() else { continue };
                let opacity_keys = keys_of(blocks, name, animation.easing, &own_paint_opacities[at], |value| share(value).map(|o| o.clamp(0.0, 1.0)).ok_or_else(|| refused("A0012", line, format!("`{name}: {value}`: the import reads a number or a percentage"))))?;
                if let Some(keys) = opacity_keys {
                    tracks.push(PlannedTrack { timing: animation.timing, keys: PlannedKeys::PaintOpacity(painted, keys) });
                }
            }
        }
        if own_element.is_some() {
            let has_css_transform: bool = tracks.iter().any(|t| matches!(t.keys, PlannedKeys::Transform(_)));
            let own = super::svg_smil::Own { steps: &own_steps, opacity: own_opacity, dash_offset: own_dash_offset, colors: own_colors, paint_opacities: own_paint_opacities };
            for track in super::svg_smil::tracks_of(node, &elements, document, &own)? {
                if has_css_transform && matches!(track.keys, PlannedKeys::Transform(_)) {
                    return Err(refused("A0011", line, format!("`<animateTransform>` or `<animateMotion>` on `<{tag}>` whose `animation` moves its transform too: the import reads one of the two — put one on a `<g>` around the element")));
                }
                tracks.push(track);
            }
        }
        if tracks.is_empty() {
            continue;
        }
        // What changes a color or a paint's opacity is no part's: the
        // element gets a stand-in for each, which its shapes are found
        // by in `usvg`'s tree.
        let (paint_tracks, tracks): (Vec<PlannedTrack>, Vec<PlannedTrack>) = tracks.into_iter().partition(|t| matches!(t.keys, PlannedKeys::Color(..) | PlannedKeys::PaintOpacity(..)));
        // What changes a shape's numbers is no part's either: the shape
        // is found by its id, and a copy of it for each value says what
        // its outline is then.
        let (shape_tracks, tracks): (Vec<PlannedTrack>, Vec<PlannedTrack>) = tracks.into_iter().partition(|t| matches!(t.keys, PlannedKeys::Shape(..)));
        if !shape_tracks.is_empty() {
            let Some((_, own_names)) = GEOMETRY.iter().find(|(of, _)| *of == tag) else {
                return Err(refused("A0012", line, format!("an animation of a shape's numbers on `<{tag}>`: the import changes them on the shape itself (`<path>`, `<circle>`, `<rect>` and the like)")));
            };
            let id: String = match node.attribute("id") {
                Some(id) => id.to_string(),
                None => {
                    let id: String = format!("{SHAPE_MARKER}{}", shapes.len());
                    changes.push(TextChange { at: tag_name_end(text, node.range().start), length: 0, text: format!(" id=\"{id}\"") });
                    given_ids.insert(node.id(), id.clone());
                    id
                }
            };
            let own_value = |name: &str| -> Result<Option<String>, Diagnostic> { node.attribute(name).map(|written| geometry_value(name, written).map_err(|why| refused("A0012", line, why))).transpose() };
            let mut planned = PlannedShape { line, id, path_length: node.attribute("pathLength").and_then(|v| v.trim().parse::<f32>().ok()).filter(|length| *length > 0.0), tracks: Vec::new() };
            for track in shape_tracks {
                let PlannedKeys::Shape(name, keys) = track.keys else { continue };
                let is_of_outline: bool = !matches!(name, "stroke-width" | "stroke-dasharray");
                if is_of_outline && !own_names.contains(&name) {
                    return Err(refused("A0012", line, format!("an animation of `{name}` on `<{tag}>`, which has no `{name}`")));
                }
                for (key_at, key) in keys.iter().enumerate() {
                    let (true, Some(written)) = (is_of_outline, &key.value) else { continue };
                    let value: String = geometry_value(name, written).map_err(|why| refused("A0012", line, why))?;
                    key_copies.push_str(&format!("<{tag} id=\"{}\" fill=\"#000\" stroke=\"#000\"", key_copy_id(shapes.len(), planned.tracks.len(), key_at)));
                    for other in own_names.iter().filter(|other| **other != name) {
                        if let Some(own) = own_value(other)? {
                            key_copies.push_str(&format!(" {other}=\"{own}\""));
                        }
                    }
                    key_copies.push_str(&format!(" {name}=\"{value}\"/>"));
                }
                // The shape's own size of zero, which `usvg` would leave
                // the shape out for.
                if SIZES.contains(&name) && own_value(name)?.is_none_or(|own| own == "0.0001") {
                    match node.attributes().find(|a| a.name() == name) {
                        Some(own) => changes.push(TextChange { at: own.range_value().start, length: own.range_value().len(), text: "0.0001".to_string() }),
                        None => changes.push(TextChange { at: tag_name_end(text, node.range().start), length: 0, text: format!(" {name}=\"0.0001\"") }),
                    }
                }
                planned.tracks.push(PlannedShapeTrack { timing: track.timing, name, keys });
            }
            shapes.push(planned);
        }
        let mut stand_ins: Vec<(&str, String)> = Vec::new();
        let (mut color_at, mut opacity_at): ([Option<usize>; 3], [Option<usize>; 3]) = ([None; 3], [None; 3]);
        for track in paint_tracks {
            match track.keys {
                PlannedKeys::Color(painted, keys) => {
                    let of: usize = Painted::ALL.iter().position(|p| *p == painted).unwrap_or(0);
                    if color_at[of].is_none() {
                        let Some(stand_in) = stand_in_colors.next() else { return Err(refused("A0016", line, "more animated colors than the import tells apart")) };
                        let [r, g, b] = stand_in;
                        stand_ins.push((painted.color_name(), format!("#{r:02x}{g:02x}{b:02x}")));
                        color_at[of] = Some(colors.len());
                        colors.push(PlannedColor { line, painted, stand_in, rest: own_colors[of].unwrap_or(KeyColor::Current), tracks: Vec::new() });
                    }
                    colors[color_at[of].unwrap_or(0)].tracks.push((track.timing, keys));
                }
                PlannedKeys::PaintOpacity(painted, keys) => {
                    let of: usize = Painted::ALL.iter().position(|p| *p == painted).unwrap_or(0);
                    if opacity_at[of].is_none() {
                        if opacities.len() >= MAX_PAINT_OPACITIES {
                            return Err(refused("A0016", line, format!("more than {MAX_PAINT_OPACITIES} animated `fill-opacity` and `stroke-opacity`")));
                        }
                        let stand_in: f32 = stand_in_opacity(opacities.len());
                        stand_ins.push((painted.opacity_name().unwrap_or(""), format!("{stand_in:.4}")));
                        opacity_at[of] = Some(opacities.len());
                        opacities.push(PlannedPaintOpacity { line, painted, stand_in, rest: own_paint_opacities[of], tracks: Vec::new() });
                    }
                    opacities[opacity_at[of].unwrap_or(0)].tracks.push((track.timing, keys));
                }
                _ => {}
            }
        }
        let is_part: bool = !tracks.is_empty();
        if !is_part && stand_ins.is_empty() {
            continue;
        }
        let moves_transform: bool = tracks.iter().any(|t| matches!(t.keys, PlannedKeys::Transform(_)));
        let moves_opacity: bool = tracks.iter().any(|t| matches!(t.keys, PlannedKeys::Opacity(_)));
        let range: std::ops::Range<usize> = node.range();
        if is_part {
            let marker: String = marker(parts.len());
            changes.push(TextChange { at: range.start, length: 0, text: format!("<g id=\"{marker}\">") });
            changes.push(TextChange { at: range.end, length: 0, text: "</g>".to_string() });
        }
        // The element keeps what no track moves. What a track moves is
        // switched off on it, over its attribute and its `<style>` rules:
        // a `style=` wins over both.
        let style: Option<roxmltree::Attribute> = node.attributes().find(|a| a.name() == "style");
        let mut kept: Vec<String> = Vec::new();
        if let Some(style) = style {
            for one in split_outside_brackets(&text[style.range_value()], ';') {
                let name: String = one.split(':').next().unwrap_or("").trim().to_ascii_lowercase();
                let is_dropped: bool = name.is_empty() || name.starts_with("animation") || (moves_transform && matches!(name.as_str(), "transform" | "transform-origin" | "transform-box")) || (moves_opacity && name == "opacity") || stand_ins.iter().any(|(stood_for, _)| *stood_for == name);
                if !is_dropped {
                    kept.push(one.trim().to_string());
                }
            }
        }
        if moves_transform {
            kept.push("transform:none".to_string());
        }
        if moves_opacity {
            kept.push("opacity:1".to_string());
        }
        kept.extend(stand_ins.iter().map(|(name, stand_in)| format!("{name}:{stand_in}")));
        match style {
            Some(style) => changes.push(TextChange { at: style.range_value().start, length: style.range_value().len(), text: kept.join(";") }),
            None => changes.push(TextChange { at: tag_name_end(text, range.start), length: 0, text: format!(" style=\"{}\"", kept.join(";")) }),
        }
        if !is_part {
            continue;
        }
        parts.push(PlannedPart {
            id: node.attribute("id").unwrap_or("").to_string(),
            line,
            origin: own_origin,
            rest_steps: if moves_transform { own_steps } else { Vec::new() },
            rest_opacity: if moves_opacity { own_opacity } else { 1.0 },
            is_origin_written: value_of(node, &sheet, "transform-origin").is_some(),
            path_length: node.attribute("pathLength").and_then(|v| v.trim().parse::<f32>().ok()).filter(|length| *length > 0.0),
            tracks,
        });
    }
    // An element whose line keeps its width is found again in `usvg`'s
    // tree by its id, which keeps none of `vector-effect`.
    let mut keeps_width_ids: Vec<String> = Vec::new();
    for node in document.descendants().filter(|n| n.is_element()) {
        if value_of(node, &sheet, "vector-effect").as_deref() != Some("non-scaling-stroke") {
            continue;
        }
        match node.attribute("id").map(str::to_string).or_else(|| given_ids.get(&node.id()).cloned()) {
            Some(id) => keeps_width_ids.push(id),
            None => {
                let id: String = format!("{KEEPS_WIDTH_MARKER}{}", keeps_width_ids.len());
                changes.push(TextChange { at: tag_name_end(text, node.range().start), length: 0, text: format!(" id=\"{id}\"") });
                keeps_width_ids.push(id);
            }
        }
    }
    // `currentColor` is the page's to give unless the SVG gives it a
    // color: on its root, where every shape gets it.
    let root: roxmltree::Node = document.root_element();
    let current_color: Option<[u8; 3]> = (root.attribute("color").is_none() && value_of(root, &sheet, "color").is_none()).then(|| unused_color(text));
    if let Some([r, g, b]) = current_color {
        changes.push(TextChange { at: tag_name_end(text, root.range().start), length: 0, text: format!(" color=\"#{r:02x}{g:02x}{b:02x}\"") });
    }
    if !key_copies.is_empty()
        && let Some(end) = text[..root.range().end].rfind("</")
    {
        changes.push(TextChange { at: end, length: 0, text: format!("<g id=\"{KEY_COPIES_MARKER}\">{key_copies}</g>") });
    }
    // In the text's order; of two changes at one place the first made
    // goes first (a `<g>` before the element it holds).
    changes.sort_by_key(|change| change.at);
    let mut out: String = String::with_capacity(text.len() + changes.iter().map(|c| c.text.len()).sum::<usize>());
    let mut at: usize = 0;
    for change in &changes {
        out.push_str(&text[at..change.at]);
        out.push_str(&change.text);
        at = change.at + change.length;
    }
    out.push_str(&text[at..]);
    Ok(Plan { text: out, parts, current_color, keeps_width_ids, colors, opacities, shapes, named })
}

/// Why an animation of the color `name` is refused on an element whose
/// own color is a gradient.
pub(super) fn own_color_is_not_written(name: &str) -> String {
    format!("an animation of `{name}` on an element whose own `{name}` is a gradient: the import mixes colors, and shows the element's own where nothing plays — write a color on the element")
}

/// The id of the `<g>` around part `at` of `Plan::parts` in `Plan::text`.
pub(crate) fn marker(at: usize) -> String {
    format!("{MARKER}{at}")
}

/// Which part of `plan` the `<g>` with this id in `usvg`'s tree is.
pub(crate) fn part_of_marker(id: &str) -> Option<usize> {
    id.strip_prefix(MARKER)?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_animation_shorthand_reads_as_css_reads_it() {
        let spin: Animation = animation("spin 2s linear infinite");
        assert_eq!((spin.name.as_str(), spin.timing.length, spin.timing.repeats, spin.easing), ("spin", Seconds(2.0), f32::INFINITY, KeyEasing::Linear));
        // The first time is the length, the second the delay.
        let late: Animation = animation("duck-thinks-dt 1.5s .2s infinite");
        assert_eq!((late.timing.length, late.timing.delay, late.easing), (Seconds(1.5), Seconds(0.2), KeyEasing::EASE), "no timing word is `ease`");
        let once: Animation = animation("failed-flop 6s ease-in .9 forwards");
        assert_eq!((once.timing.repeats, once.timing.outside, once.easing), (0.9, Outside::HoldEnd, KeyEasing::EASE_IN));
        let back: Animation = animation("sway 800ms -1.333s ease-in-out infinite alternate-reverse");
        assert_eq!((back.timing.length, back.timing.delay, back.timing.direction), (Seconds(0.8), Seconds(-1.333), Direction::BackAndThere));
        assert_eq!(animation("tick 1s steps(4, jump-start) 3 both").easing, KeyEasing::Steps(4, StepPlace::Start));
        assert_eq!(animation("ease-me 1s cubic-bezier(.2, 0, 0, 1)").easing, KeyEasing::Bezier([0.2, 0.0, 0.0, 1.0]));
    }

    #[test]
    fn a_transform_list_reads_into_steps() {
        assert_eq!(transform_steps("translate(37px,26px) rotate(0deg) scale(1,1)"), Ok(vec![TransformStep::Translate(37.0, 26.0), TransformStep::Rotate(0.0), TransformStep::Scale(1.0, 1.0)]));
        assert_eq!(transform_steps("translateY(-3px) scaleX(.94) skewY(9deg)"), Ok(vec![TransformStep::Translate(0.0, -3.0), TransformStep::Scale(0.94, 1.0), TransformStep::SkewY(9.0)]));
        assert_eq!(transform_steps("rotate(.25turn) scale(1.05)"), Ok(vec![TransformStep::Rotate(90.0), TransformStep::Scale(1.05, 1.05)]));
        assert_eq!(transform_steps("none"), Ok(vec![]));
        // An SVG attribute: no units, spaces between the numbers.
        assert_eq!(transform_steps("translate(70 0) scale(-1 1)"), Ok(vec![TransformStep::Translate(70.0, 0.0), TransformStep::Scale(-1.0, 1.0)]));
        assert!(transform_steps("translate(1em, 0)").is_err(), "a length the import has no size for");
        assert!(transform_steps("rotateX(20deg)").is_err(), "a turn in depth");
    }

    fn planned(svg: &str) -> Result<Plan, Diagnostic> {
        let document = roxmltree::Document::parse(svg).expect("an SVG");
        plan(svg, &document)
    }

    const DUCK: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 72 28" stroke="currentColor"><style>.d{fill:currentColor}@keyframes br{to{transform:scale(1.05,.93)}}@keyframes dt{0%,100%{opacity:.15}40%{opacity:1}}</style><g style="animation:br 1.6s ease-in-out infinite alternate;transform-origin:16px 26px"><path d="M0 0H9"/></g><circle id="dot" class="d" r="1.2" style="animation:dt 1.5s .2s infinite"/></svg>"#;

    #[test]
    fn each_element_that_moves_becomes_a_part_with_its_tracks() {
        let plan: Plan = planned(DUCK).expect("read");
        assert_eq!(plan.parts.len(), 2);
        let body: &PlannedPart = &plan.parts[0];
        assert_eq!(body.origin, Origin { x: OriginLength::Units(16.0), y: OriginLength::Units(26.0), is_of_own_box: false });
        let [PlannedTrack { timing, keys: PlannedKeys::Transform(keys) }] = body.tracks.as_slice() else { panic!("one transform track") };
        assert_eq!((timing.length, timing.repeats, timing.direction), (Seconds(1.6), f32::INFINITY, Direction::ThereAndBack));
        // `to` alone: the start is the element's own transform, none.
        assert_eq!(keys.iter().map(|k| (k.at, k.value.clone(), k.easing)).collect::<Vec<_>>(), vec![(0.0, vec![], KeyEasing::EASE_IN_OUT), (1.0, vec![TransformStep::Scale(1.05, 0.93)], KeyEasing::EASE_IN_OUT)]);
        let dot: &PlannedPart = &plan.parts[1];
        assert_eq!(dot.id, "dot");
        let [PlannedTrack { timing, keys: PlannedKeys::Opacity(keys) }] = dot.tracks.as_slice() else { panic!("one opacity track") };
        assert_eq!(timing.delay, Seconds(0.2));
        assert_eq!(keys.iter().map(|k| (k.at, k.value)).collect::<Vec<_>>(), vec![(0.0, 0.15), (0.4, 1.0), (1.0, 0.15)]);
    }

    #[test]
    fn the_text_for_usvg_marks_each_part_and_the_current_color() {
        let plan: Plan = planned(DUCK).expect("read");
        let [r, g, b] = plan.current_color.expect("the SVG gives `currentColor` no color");
        assert!(plan.text.starts_with(&format!("<svg color=\"#{r:02x}{g:02x}{b:02x}\" xmlns")), "{}", plan.text);
        assert!(plan.text.contains(r#"<g id="gogo-import-part-0"><g style="transform:none"><path d="M0 0H9"/></g></g>"#), "{}", plan.text);
        assert!(plan.text.contains(r#"<g id="gogo-import-part-1"><circle id="dot" class="d" r="1.2" style="opacity:1"/></g>"#), "{}", plan.text);
        roxmltree::Document::parse(&plan.text).expect("still an SVG");
        assert_eq!(part_of_marker("gogo-import-part-1"), Some(1));
        let own: Plan = planned(r#"<svg xmlns="http://www.w3.org/2000/svg" color="red"><path d="M0 0H9"/></svg>"#).expect("read");
        assert_eq!(own.current_color, None, "an SVG that gives `currentColor` a color keeps it");
    }

    #[test]
    fn a_color_an_animation_changes_gets_a_stand_in_and_is_no_part() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><style>@keyframes warm { to { fill: #00f; stroke-opacity: 0.5 } }</style><g fill="red"><rect width="4" height="4" style="animation: warm 2s; stroke: #01fd00"/></g></svg>"##;
        let plan: Plan = planned(svg).expect("read");
        assert!(plan.parts.is_empty(), "nothing moves, so no `<g>` goes around the rect");
        let [color] = plan.colors.as_slice() else { panic!("one color") };
        assert_eq!((color.painted, color.rest), (Painted::Fill, KeyColor::Written(Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 255]))), "the rect's own fill is the group's");
        assert_eq!(color.stand_in, [1, 253, 1], "`#01fd00` is written in the file, so the next one stands in");
        let [opacity] = plan.opacities.as_slice() else { panic!("one opacity") };
        assert_eq!((opacity.painted, opacity.rest, opacity.stand_in), (Painted::Stroke, 1.0, stand_in_opacity(0)));
        assert!(plan.text.contains(r##"style="stroke: #01fd00;fill:#01fd01;stroke-opacity:0.7391""##), "{}", plan.text);
        assert_eq!(color.tracks[0].1.iter().map(|key| key.value).collect::<Vec<_>>(), [KeyColor::Written(Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 255])), KeyColor::Written(Color_Straight_Srgb_4xU8_RGBA([0, 0, 255, 255]))], "the open start is the rect's own color");
        let page: Plan = planned(r##"<svg xmlns="http://www.w3.org/2000/svg"><style>@keyframes warm { 50% { fill: #00f } }</style><rect width="4" height="4" fill="currentColor" style="animation: warm 2s"/></svg>"##).expect("read");
        assert_eq!(page.colors[0].rest, KeyColor::Current, "an element in the page's color keeps it where nothing plays");
        assert_eq!(page.colors[0].tracks[0].1.iter().map(|key| key.value).collect::<Vec<_>>(), [KeyColor::Current, KeyColor::Written(Color_Straight_Srgb_4xU8_RGBA([0, 0, 255, 255])), KeyColor::Current]);
    }

    #[test]
    fn a_shape_whose_numbers_change_gets_a_copy_for_each_value() {
        let svg = r##"<svg xmlns="http://www.w3.org/2000/svg"><style>@keyframes big { 50% { r: 6px } to { r: 0 } }</style><circle cx="8" cy="8" r="0" style="animation: big 2s"/></svg>"##;
        let plan: Plan = planned(svg).expect("read");
        assert!(plan.parts.is_empty(), "nothing moves as a whole, so no `<g>` goes around the circle");
        let [shape] = plan.shapes.as_slice() else { panic!("one shape") };
        let [track] = shape.tracks.as_slice() else { panic!("one track") };
        assert_eq!((shape.id.as_str(), track.name), ("gogo-import-shape-0", "r"));
        assert_eq!(track.keys.iter().map(|key| (key.at, key.value.as_deref())).collect::<Vec<_>>(), [(0.0, None), (0.5, Some("6px")), (1.0, Some("0"))], "the open start is the circle's own radius");
        assert!(plan.text.contains(r##"<circle id="gogo-import-shape-0" cx="8" cy="8" r="0.0001""##), "a size of zero is a ten thousandth, so the circle is there to grow: {}", plan.text);
        assert!(plan.text.ends_with(r##"<g id="gogo-import-key-copies"><circle id="gogo-import-key-0-0-1" fill="#000" stroke="#000" cx="8" cy="8" r="6"/><circle id="gogo-import-key-0-0-2" fill="#000" stroke="#000" cx="8" cy="8" r="0.0001"/></g></svg>"##), "{}", plan.text);
    }

    #[test]
    fn a_rule_of_a_style_element_animates_what_it_selects() {
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg"><style>
            /* a comment { with a brace */
            @keyframes spin { from { transform: rotate(0deg) } to { transform: rotate(360deg) } }
            g .wheel { animation: spin 2s linear infinite; transform-box: fill-box; transform-origin: center }
            .wheel { animation-duration: 4s }
        </style><g><rect class="wheel" width="4" height="4"/></g><rect class="wheel" width="4" height="4"/></svg>"#;
        let plan: Plan = planned(svg).expect("read");
        assert_eq!(plan.parts.len(), 1, "the second rect is in no `<g>`, and a length alone names no keyframes");
        assert_eq!(plan.parts[0].origin, Origin { x: OriginLength::Share(0.5), y: OriginLength::Share(0.5), is_of_own_box: true });
        assert_eq!(plan.parts[0].tracks[0].timing.length, Seconds(4.0), "the property that spells the length wins over the shorthand's");
        assert_eq!(plan.parts[0].origin.point([100.0, 100.0], Some([10.0, 20.0, 4.0, 4.0])), [12.0, 22.0]);
    }

    #[test]
    fn what_the_import_does_not_read_is_refused_with_its_line() {
        let code = |svg: &str| planned(svg).err().map(|d| (d.code, d.line));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\">\n<rect><animateMotion dur=\"1s\" path=\"M0 0H9\" calcMode=\"spline\"/></rect></svg>"), Some(("A0011".to_string(), 2)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><rect>\n<animate attributeName=\"visibility\" to=\"hidden\" dur=\"1s\"/></rect></svg>"), Some(("A0013".to_string(), 2)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><rect>\n<animate attributeName=\"opacity\" to=\"0\" dur=\"1s\" begin=\"click; 2s\"/></rect></svg>"), Some(("A0011".to_string(), 2)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><rect><animateTransform type=\"scale\" to=\"2\" dur=\"1s\"/>\n<animateTransform type=\"rotate\" to=\"90\" dur=\"1s\" additive=\"sum\"/></rect></svg>"), Some(("A0011".to_string(), 2)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><style>@keyframes m{to{transform:scale(2)}}</style><rect style=\"animation:m 1s\"><animateTransform type=\"rotate\" to=\"90\" dur=\"1s\"/></rect></svg>"), Some(("A0011".to_string(), 1)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\">\n<animate attributeName=\"opacity\" to=\"0\" dur=\"1s\"/></svg>"), Some(("A0015".to_string(), 1)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><style>@keyframes c{to{filter:blur(2px)}}</style>\n<circle style=\"animation:c 1s\"/></svg>"), Some(("A0013".to_string(), 2)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><style>@keyframes c{to{fill:url(#g)}}</style>\n<rect style=\"animation:c 1s\"/></svg>"), Some(("A0012".to_string(), 2)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><style>@keyframes c{to{fill:red}}</style>\n<rect fill=\"url(#g)\" style=\"animation:c 1s\"/></svg>"), Some(("A0012".to_string(), 2)), "a gradient is no color to mix from");
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><rect fill=\"url(#g)\">\n<animate attributeName=\"fill\" to=\"red\" dur=\"1s\"/></rect></svg>"), Some(("A0011".to_string(), 2)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><rect style=\"animation:gone 1s\"/></svg>"), Some(("A0014".to_string(), 1)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><style>@keyframes m{to{transform:translate(1em,0)}}</style><rect style=\"animation:m 1s\"/></svg>"), Some(("A0012".to_string(), 1)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><style>@keyframes m{to{opacity:0}}</style><clipPath><rect style=\"animation:m 1s\"/></clipPath></svg>"), Some(("A0015".to_string(), 1)));
        assert_eq!(code("<svg xmlns=\"http://www.w3.org/2000/svg\"><style>@keyframes m{to{opacity:0}} rect:hover{animation:m 1s}</style><rect/></svg>"), Some(("A0012".to_string(), 1)));
    }
}
