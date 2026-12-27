//! The motion a picture made of outlines carries: which of its parts
//! move, and where each is at a time.
//!
//! Needed because an SVG can hold animation (CSS `@keyframes`), and a
//! program should play it without reading CSS: TurboDot's import reads
//! the animation once, at the build, and writes it as tracks of keys,
//! which this module turns into a pose for a time.
//!
//! The rules of time are CSS's (a length, a delay that may be below zero,
//! a count of repeats, a direction, what shows before the start and after
//! the end), so a file plays here as it plays in a browser. Colors are
//! the one difference: gogo mixes them its own way.

use crate::color::mix_rgba;
use crate::page::Color_Straight_Srgb_4xU8_RGBA;

/// A time on a picture's own clock, in seconds from the start of a play.
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Seconds(pub f32);

/// A 2D transform: `[a, b, c, d, e, f]` takes `(x, y)` to
/// `(a*x + c*y + e, b*x + d*y + f)`, as an SVG `matrix(a b c d e f)` does.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine(pub [f32; 6]);

impl Affine {
    pub const IDENTITY: Affine = Affine([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]);

    pub fn translate(x: f32, y: f32) -> Affine {
        Affine([1.0, 0.0, 0.0, 1.0, x, y])
    }

    pub fn scale(x: f32, y: f32) -> Affine {
        Affine([x, 0.0, 0.0, y, 0.0, 0.0])
    }

    /// A turn by `degrees`, clockwise on a screen (y grows down), about
    /// the point (0, 0).
    ///
    /// A quarter turn has a sine and a cosine of exactly 0 and 1. Needed
    /// because the nearest `f32` to a quarter turn in radians gives a
    /// cosine of -0.00000004, and `vello_cpu` draws a shape turned by
    /// that with rows of it missing and others out of place.
    pub fn rotate(degrees: f32) -> Affine {
        /// Below what a sine or a cosine is the rounding of a 0.
        const ROUNDING_OF_ZERO: f32 = 1e-6;
        let (sin, cos) = degrees.to_radians().sin_cos();
        let (sin, cos) = if sin.abs() < ROUNDING_OF_ZERO {
            (0.0, cos.signum())
        } else if cos.abs() < ROUNDING_OF_ZERO {
            (sin.signum(), 0.0)
        } else {
            (sin, cos)
        };
        Affine([cos, sin, -sin, cos, 0.0, 0.0])
    }

    pub fn skew_x(degrees: f32) -> Affine {
        Affine([1.0, 0.0, degrees.to_radians().tan(), 1.0, 0.0, 0.0])
    }

    pub fn skew_y(degrees: f32) -> Affine {
        Affine([1.0, degrees.to_radians().tan(), 0.0, 1.0, 0.0, 0.0])
    }

    /// The transform that applies `inner` first, then `self`: what a
    /// group's transform (`self`) and its child's (`inner`) make together.
    pub fn times(self, inner: Affine) -> Affine {
        let [a, b, c, d, e, f] = self.0;
        let [ia, ib, ic, id, ie, i_f] = inner.0;
        Affine([a * ia + c * ib, b * ia + d * ib, a * ic + c * id, b * ic + d * id, a * ie + c * i_f + e, b * ie + d * i_f + f])
    }

    /// Where the transform takes a point.
    pub fn apply(self, point: [f32; 2]) -> [f32; 2] {
        let [a, b, c, d, e, f] = self.0;
        [a * point[0] + c * point[1] + e, b * point[0] + d * point[1] + f]
    }

    /// `transform` done about the point `origin` instead of (0, 0), as
    /// CSS `transform-origin` asks.
    pub fn about(origin: [f32; 2], transform: Affine) -> Affine {
        Affine::translate(origin[0], origin[1]).times(transform).times(Affine::translate(-origin[0], -origin[1]))
    }
}

/// Which part of a picture, by its place in the order the picture's
/// commands start parts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct PartId(pub u16);

impl PartId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A piece of a picture that moves as one: an element of the SVG that
/// carries animation, with everything drawn inside it.
///
/// Needed so the shapes of a moving element are kept in the element's own
/// space, and placed again at every frame; shapes outside every part are
/// placed once, at the import.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// The element's `id` in the SVG, or empty when it has none. A page
    /// names a part by it.
    pub id: String,
    /// From the space the element's own transform is written in to the
    /// space of the part around it (or the picture's pixels, for a part
    /// in no other): the transforms of the elements between the two.
    pub to_parent: Affine,
    /// The point a transform from a track turns and grows about (CSS
    /// `transform-origin`), in the space the element's transform is
    /// written in.
    pub origin: [f32; 2],
    /// The element's transform while no track gives it one.
    pub rest_transform: Affine,
    /// The element's opacity while no track gives it one, 0 to 1.
    pub rest_opacity: f32,
    /// The point a transform from a page turns and grows about
    /// (`PartGiven`), in the space `origin` is in: the SVG's
    /// `transform-origin` when it writes one, else the middle of the
    /// element's own box.
    pub turns_about: [f32; 2],
}

/// A word a page may write for a part of an Image's picture
/// (`part.<id>.<word>`): the motion words a control takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PartWord {
    Opacity,
    Rotate,
    /// Both `ScaleX` and `ScaleY`.
    Scale,
    ScaleX,
    ScaleY,
    TranslateX,
    TranslateY,
}

impl PartWord {
    /// Each word as a page writes it. `scale.x` comes before `scale`, so
    /// a search from the first finds the longest one a text ends with.
    pub const WORDS: [(&'static str, PartWord); 7] =
        [("opacity", PartWord::Opacity), ("rotate", PartWord::Rotate), ("scale.x", PartWord::ScaleX), ("scale.y", PartWord::ScaleY), ("scale", PartWord::Scale), ("translate.x", PartWord::TranslateX), ("translate.y", PartWord::TranslateY)];

    /// What the word is while a page gives it no value: 1 for an
    /// opacity and a size, 0 for a turn and a move.
    pub fn at_rest(self) -> f32 {
        match self {
            PartWord::Opacity | PartWord::Scale | PartWord::ScaleX | PartWord::ScaleY => 1.0,
            PartWord::Rotate | PartWord::TranslateX | PartWord::TranslateY => 0.0,
        }
    }

    /// The id and the word of `part.<id>.<word>`, as written on an
    /// `Image`'s line and after the Image's name in an anim.
    ///
    /// Returns `None` for a text that is not one.
    pub fn of_lane(lane: &str) -> Option<(&str, PartWord)> {
        let named: &str = lane.strip_prefix("part.")?;
        PartWord::WORDS.iter().find_map(|(written, word)| named.strip_suffix(written).and_then(|id| id.strip_suffix('.')).filter(|id| !id.is_empty()).map(|id| (id, *word)))
    }
}

/// A part's `id` as a `.gogo` file writes it after `part.`: bare when
/// it is a plain word, in quotes when it is not (`"left-eye"`).
pub fn part_id_as_written(id: &str) -> String {
    let is_plain_word: bool = id.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_') && id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if is_plain_word { id.to_string() } else { format!("\"{id}\"") }
}

/// A part's lane (`part.<id>.<word>`) as a `.gogo` file writes it: its
/// id in quotes when it is no plain word. A text that is no such lane
/// comes back as it is.
pub fn part_lane_as_written(lane: &str) -> String {
    match PartWord::of_lane(lane) {
        Some((id, word)) => format!("part.{}.{}", part_id_as_written(id), PartWord::WORDS.iter().find(|(_, of)| *of == word).map_or("", |(written, _)| written)),
        None => lane.to_string(),
    }
}

/// What a page gives one word of one part of a picture.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartGiven<'a> {
    /// The part's `Part::id`.
    pub id: &'a str,
    pub word: PartWord,
    pub value: f32,
}

/// Where one part is at a time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartPose {
    /// From the part's own space to the space of the part around it.
    pub transform: Affine,
    /// How much of the part shows, 0 to 1, applied once to all of it.
    pub opacity: f32,
}

/// Which stroke of a picture: its place among the picture's
/// `outlines::Command::Stroke` commands, in the order they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct StrokeId(pub u16);

impl StrokeId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Which fill of a picture: its place among the picture's
/// `outlines::Command::Fill` commands, in the order they are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct FillId(pub u16);

impl FillId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// Which paint of a picture a track changes: the number its
/// `outlines::Paint::Tracked` carries. Shapes that take a color from one
/// place, as an element's `fill` that the shapes inside it share, carry
/// the same number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PaintId(pub u16);

impl PaintId {
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A color of a paint that tracks change: a written one, or the page's.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyColor {
    Written(Color_Straight_Srgb_4xU8_RGBA),
    /// The color the page gives the picture, an SVG's `currentColor`:
    /// an `Image`'s `color=`. Known only when the picture is drawn, so
    /// an icon in the page's color can go to a written color and back.
    Current,
}

impl KeyColor {
    /// The color itself, where `current` is the page's.
    pub fn with(self, current: Color_Straight_Srgb_4xU8_RGBA) -> Color_Straight_Srgb_4xU8_RGBA {
        match self {
            KeyColor::Written(color) => color,
            KeyColor::Current => current,
        }
    }
}

/// A paint's color between two keys: `share` of the way from `from` to
/// `to`. Kept as the two keys, not as one color: a key may be the
/// page's color, which a pose does not know.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColorMix {
    pub from: KeyColor,
    pub to: KeyColor,
    pub share: f32,
}

impl ColorMix {
    /// The color, mixed in Oklab, where `current` is the page's.
    pub fn with(self, current: Color_Straight_Srgb_4xU8_RGBA) -> Color_Straight_Srgb_4xU8_RGBA {
        mix_rgba(self.from.with(current), self.to.with(current), self.share)
    }
}

/// What the tracks give a paint at a time. `None`: the paint's own, as
/// its `outlines::Paint::Tracked` holds it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PaintPose {
    pub color: Option<ColorMix>,
    pub opacity: Option<f32>,
}

/// Where every part of a picture is at a time: what `Motion::pose_at`
/// fills and a drawing reads.
///
/// Needed so a frame makes no allocation: a caller keeps one `Pose` and
/// hands it in again.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pose {
    /// One entry for each part, in the order of `Motion::parts`.
    pub parts: Vec<PartPose>,
    /// Where the dashes of each stroke that a track moves start, by
    /// `StrokeId`; `None`, or no entry, for a stroke at its own
    /// `outlines::Stroke::dash_offset`.
    pub dash_offsets: Vec<Option<f32>>,
    /// The color and the opacity of each paint that a track changes, by
    /// `PaintId`; no entry for a paint no track of the time changes.
    pub paints: Vec<PaintPose>,
    /// How far each point of a fill is from where its shape has it, for
    /// each fill whose shape a track changes, by `FillId`: the x and
    /// the y of each point in turn. Empty, or no entry, for a fill that
    /// has its own shape.
    pub fill_moves: Vec<Vec<f32>>,
    /// The same for the path of a stroke, by `StrokeId`.
    pub stroke_moves: Vec<Vec<f32>>,
    /// The width of each stroke that a track changes, by `StrokeId`.
    pub stroke_widths: Vec<Option<f32>>,
    /// The dashes and gaps of each stroke that a track changes, by
    /// `StrokeId`. Empty, or no entry, for a stroke with its own.
    pub stroke_dashes: Vec<Vec<f32>>,
}

/// The list at `index` of `lists`, which grows to hold it.
fn list_at(lists: &mut Vec<Vec<f32>>, index: usize) -> &mut Vec<f32> {
    if lists.len() <= index {
        lists.resize_with(index + 1, Vec::new);
    }
    &mut lists[index]
}

impl Pose {
    /// How far the points of the fill `id` are from where its shape has
    /// them: empty when no track changes the shape.
    pub fn fill_move(&self, id: FillId) -> &[f32] {
        self.fill_moves.get(id.index()).map_or(&[], Vec::as_slice)
    }

    /// The same for the path of the stroke `id`.
    pub fn stroke_move(&self, id: StrokeId) -> &[f32] {
        self.stroke_moves.get(id.index()).map_or(&[], Vec::as_slice)
    }

    /// The width of the stroke `id`, when a track says.
    pub fn stroke_width(&self, id: StrokeId) -> Option<f32> {
        self.stroke_widths.get(id.index()).copied().flatten()
    }

    /// The dashes and gaps of the stroke `id`, when a track says.
    pub fn stroke_dashes(&self, id: StrokeId) -> Option<&[f32]> {
        self.stroke_dashes.get(id.index()).map(Vec::as_slice).filter(|dashes| !dashes.is_empty())
    }

    /// What the tracks give the paint `id`: nothing where no track says.
    pub fn paint(&self, id: PaintId) -> PaintPose {
        self.paints.get(id.index()).copied().unwrap_or_default()
    }

    /// Where the dashes of the stroke `id` start, when a track says.
    pub fn dash_offset(&self, id: StrokeId) -> Option<f32> {
        self.dash_offsets.get(id.index()).copied().flatten()
    }
}

/// One step of a CSS transform list (`translate(4px, 0) rotate(20deg)`).
/// Angles are in degrees, lengths in the picture's own pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TransformStep {
    Translate(f32, f32),
    Scale(f32, f32),
    Rotate(f32),
    SkewX(f32),
    SkewY(f32),
    Matrix(Affine),
}

impl TransformStep {
    pub fn affine(self) -> Affine {
        match self {
            TransformStep::Translate(x, y) => Affine::translate(x, y),
            TransformStep::Scale(x, y) => Affine::scale(x, y),
            TransformStep::Rotate(degrees) => Affine::rotate(degrees),
            TransformStep::SkewX(degrees) => Affine::skew_x(degrees),
            TransformStep::SkewY(degrees) => Affine::skew_y(degrees),
            TransformStep::Matrix(affine) => affine,
        }
    }

    /// The step of the same kind that changes nothing: what a step is
    /// mixed with when the other key has no transform at all.
    fn unchanged(self) -> TransformStep {
        match self {
            TransformStep::Translate(..) => TransformStep::Translate(0.0, 0.0),
            TransformStep::Scale(..) => TransformStep::Scale(1.0, 1.0),
            TransformStep::Rotate(_) => TransformStep::Rotate(0.0),
            TransformStep::SkewX(_) => TransformStep::SkewX(0.0),
            TransformStep::SkewY(_) => TransformStep::SkewY(0.0),
            TransformStep::Matrix(_) => TransformStep::Matrix(Affine::IDENTITY),
        }
    }

    /// The step `share` of the way from `self` to `to`, or `None` when
    /// the two are of different kinds (or matrices, which mix as wholes).
    fn mixed(self, to: TransformStep, share: f32) -> Option<TransformStep> {
        let mix = |a: f32, b: f32| a + (b - a) * share;
        Some(match (self, to) {
            (TransformStep::Translate(ax, ay), TransformStep::Translate(bx, by)) => TransformStep::Translate(mix(ax, bx), mix(ay, by)),
            (TransformStep::Scale(ax, ay), TransformStep::Scale(bx, by)) => TransformStep::Scale(mix(ax, bx), mix(ay, by)),
            (TransformStep::Rotate(a), TransformStep::Rotate(b)) => TransformStep::Rotate(mix(a, b)),
            (TransformStep::SkewX(a), TransformStep::SkewX(b)) => TransformStep::SkewX(mix(a, b)),
            (TransformStep::SkewY(a), TransformStep::SkewY(b)) => TransformStep::SkewY(mix(a, b)),
            _ => return None,
        })
    }
}

/// The transform a list of steps makes: the steps from left to right,
/// each inside the one before it, as CSS reads a transform list.
pub fn affine_of_steps(steps: &[TransformStep]) -> Affine {
    steps.iter().fold(Affine::IDENTITY, |so_far, step| so_far.times(step.affine()))
}

/// The transform `share` of the way from the list `from` to the list `to`,
/// as CSS mixes two transform lists.
///
/// Needed because a turn from 0 to 360 degrees must go all the way round:
/// two lists of the same steps mix number by number, so the 360 survives.
/// Mixing the two matrices instead would see no turn at all.
///
/// Lists of the same kinds of steps in the same order mix step by step.
/// An empty list mixes as the other list's steps that change nothing.
/// Any other pair mixes as two matrices taken apart into a move, a size,
/// a turn and a slant (CSS Transforms Level 1, "Interpolation of 2D
/// matrices").
pub fn mixed_transforms(from: &[TransformStep], to: &[TransformStep], share: f32) -> Affine {
    if from.is_empty() && to.is_empty() {
        return Affine::IDENTITY;
    }
    let count: usize = from.len().max(to.len());
    let is_step_by_step: bool = (from.is_empty() || to.is_empty() || from.len() == to.len())
        && (0..count).all(|i| {
            let a: TransformStep = from.get(i).copied().unwrap_or_else(|| to[i].unchanged());
            let b: TransformStep = to.get(i).copied().unwrap_or_else(|| from[i].unchanged());
            a.mixed(b, 0.0).is_some()
        });
    if !is_step_by_step {
        return mixed_matrices(affine_of_steps(from), affine_of_steps(to), share);
    }
    let mut so_far: Affine = Affine::IDENTITY;
    for i in 0..count {
        let a: TransformStep = from.get(i).copied().unwrap_or_else(|| to[i].unchanged());
        let b: TransformStep = to.get(i).copied().unwrap_or_else(|| from[i].unchanged());
        let step: TransformStep = a.mixed(b, share).unwrap_or(b);
        so_far = so_far.times(step.affine());
    }
    so_far
}

/// A matrix taken apart, the way CSS does before it mixes two.
#[derive(Clone, Copy)]
struct MatrixParts {
    translate: [f32; 2],
    scale: [f32; 2],
    angle_degrees: f32,
    /// What is left of the matrix's four numbers once the move, the size
    /// and the turn are taken out: the slant.
    rest: [f32; 4],
}

fn matrix_parts(matrix: Affine) -> MatrixParts {
    let [a, b, c, d, e, f] = matrix.0;
    let (mut row0, mut row1): ([f32; 2], [f32; 2]) = ([a, b], [c, d]);
    let mut scale: [f32; 2] = [(a * a + b * b).sqrt(), (c * c + d * d).sqrt()];
    // A flipped matrix: one axis points the other way.
    if a * d - b * c < 0.0 {
        if a < d {
            scale[0] = -scale[0];
        } else {
            scale[1] = -scale[1];
        }
    }
    if scale[0] != 0.0 {
        row0 = [row0[0] / scale[0], row0[1] / scale[0]];
    }
    if scale[1] != 0.0 {
        row1 = [row1[0] / scale[1], row1[1] / scale[1]];
    }
    let angle: f32 = row0[1].atan2(row0[0]);
    if angle != 0.0 {
        let (sin, cos): (f32, f32) = (-row0[1], row0[0]);
        let (m11, m12, m21, m22): (f32, f32, f32, f32) = (row0[0], row0[1], row1[0], row1[1]);
        row0 = [cos * m11 + sin * m21, cos * m12 + sin * m22];
        row1 = [-sin * m11 + cos * m21, -sin * m12 + cos * m22];
    }
    MatrixParts { translate: [e, f], scale, angle_degrees: angle.to_degrees(), rest: [row0[0], row0[1], row1[0], row1[1]] }
}

/// The matrix `share` of the way from `from` to `to`, each taken apart,
/// its parts mixed, and put together again.
fn mixed_matrices(from: Affine, to: Affine, share: f32) -> Affine {
    let (mut a, mut b): (MatrixParts, MatrixParts) = (matrix_parts(from), matrix_parts(to));
    if (a.scale[0] < 0.0 && b.scale[1] < 0.0) || (a.scale[1] < 0.0 && b.scale[0] < 0.0) {
        a.scale = [-a.scale[0], -a.scale[1]];
        a.angle_degrees += if a.angle_degrees < 0.0 { 180.0 } else { -180.0 };
    }
    // The short way round.
    if a.angle_degrees == 0.0 {
        a.angle_degrees = 360.0;
    }
    if b.angle_degrees == 0.0 {
        b.angle_degrees = 360.0;
    }
    if (a.angle_degrees - b.angle_degrees).abs() > 180.0 {
        if a.angle_degrees > b.angle_degrees {
            a.angle_degrees -= 360.0;
        } else {
            b.angle_degrees -= 360.0;
        }
    }
    let mix = |x: f32, y: f32| x + (y - x) * share;
    let translate: [f32; 2] = [mix(a.translate[0], b.translate[0]), mix(a.translate[1], b.translate[1])];
    let scale: [f32; 2] = [mix(a.scale[0], b.scale[0]), mix(a.scale[1], b.scale[1])];
    let rest: [f32; 4] = [mix(a.rest[0], b.rest[0]), mix(a.rest[1], b.rest[1]), mix(a.rest[2], b.rest[2]), mix(a.rest[3], b.rest[3])];
    let slant_and_move: Affine = Affine([rest[0], rest[1], rest[2], rest[3], translate[0], translate[1]]);
    slant_and_move.times(Affine::rotate(mix(a.angle_degrees, b.angle_degrees))).times(Affine::scale(scale[0], scale[1]))
}

/// How the time between a key and the next key is spent: the CSS timing
/// functions.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum KeyEasing {
    Linear,
    /// CSS `cubic-bezier(x1, y1, x2, y2)`: `ease`, `ease-in`, `ease-out`
    /// and `ease-in-out` are four of these.
    Bezier([f32; 4]),
    /// CSS `steps(count, place)`: the value stands still and jumps
    /// `count` times.
    Steps(u32, StepPlace),
}

/// Where the jumps of a `steps()` easing fall (CSS `jump-start`,
/// `jump-end`, `jump-none`, `jump-both`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepPlace {
    /// The first jump is at the start: the value never shows its start.
    Start,
    /// The last jump is at the end: the value never shows its end early.
    End,
    /// No jump at either end: both the start and the end show.
    Neither,
    /// A jump at both ends.
    Both,
}

impl KeyEasing {
    /// CSS `ease`, what an animation with no timing word uses.
    pub const EASE: KeyEasing = KeyEasing::Bezier([0.25, 0.1, 0.25, 1.0]);
    pub const EASE_IN: KeyEasing = KeyEasing::Bezier([0.42, 0.0, 1.0, 1.0]);
    pub const EASE_OUT: KeyEasing = KeyEasing::Bezier([0.0, 0.0, 0.58, 1.0]);
    pub const EASE_IN_OUT: KeyEasing = KeyEasing::Bezier([0.42, 0.0, 0.58, 1.0]);

    /// How far the value is between two keys once `share` (0 to 1) of
    /// their time has passed.
    pub fn apply(self, share: f32) -> f32 {
        let share: f32 = share.clamp(0.0, 1.0);
        match self {
            KeyEasing::Linear => share,
            KeyEasing::Bezier([x1, y1, x2, y2]) => bezier_y_at_x(x1 as f64, y1 as f64, x2 as f64, y2 as f64, share as f64) as f32,
            KeyEasing::Steps(count, place) => {
                let count: f32 = count.max(1) as f32;
                let done: f32 = (share * count).floor().min(count);
                match place {
                    StepPlace::End => done / count,
                    StepPlace::Start => (done + 1.0).min(count) / count,
                    StepPlace::Neither if count <= 1.0 => 0.0,
                    StepPlace::Neither => done.min(count - 1.0) / (count - 1.0),
                    StepPlace::Both => (done + 1.0).min(count + 1.0) / (count + 1.0),
                }
            }
        }
    }
}

/// The height of a CSS cubic-bezier curve where it is `x` across: the
/// curve runs from (0, 0) to (1, 1) through the control points (x1, y1)
/// and (x2, y2).
fn bezier_y_at_x(x1: f64, y1: f64, x2: f64, y2: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let at = |p1: f64, p2: f64, t: f64| {
        let u: f64 = 1.0 - t;
        3.0 * u * u * t * p1 + 3.0 * u * t * t * p2 + t * t * t
    };
    let slope = |p1: f64, p2: f64, t: f64| {
        let u: f64 = 1.0 - t;
        3.0 * u * u * p1 + 6.0 * u * t * (p2 - p1) + 3.0 * t * t * (1.0 - p2)
    };
    // Newton's steps find the curve's own parameter for this x fast; the
    // halving below finishes where a step would leave 0..1 or the curve
    // is flat.
    let mut t: f64 = x;
    for _ in 0..8 {
        let error: f64 = at(x1, x2, t) - x;
        if error.abs() < 1e-7 {
            return at(y1, y2, t);
        }
        let d: f64 = slope(x1, x2, t);
        if d.abs() < 1e-7 {
            break;
        }
        t -= error / d;
    }
    let (mut low, mut high): (f64, f64) = (0.0, 1.0);
    t = x;
    for _ in 0..40 {
        let error: f64 = at(x1, x2, t) - x;
        if error.abs() < 1e-7 {
            break;
        }
        if error > 0.0 {
            high = t;
        } else {
            low = t;
        }
        t = (low + high) * 0.5;
    }
    at(y1, y2, t)
}

/// Which way a track runs through its keys on each repeat (CSS
/// `animation-direction`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Forward,
    Backward,
    /// Forward first, then back, and so on (`alternate`).
    ThereAndBack,
    /// Backward first, then forward, and so on (`alternate-reverse`).
    BackAndThere,
}

/// What a track shows outside its own time (CSS `animation-fill-mode`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outside {
    /// Nothing: the part is as the picture draws it at rest.
    Rest,
    /// Its end stays after it ends (`forwards`).
    HoldEnd,
    /// Its start shows before it starts (`backwards`).
    HoldStart,
    /// Both (`both`).
    HoldBoth,
}

/// When a track runs: the CSS animation properties of one animation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Timing {
    /// The length of one run through the keys.
    pub length: Seconds,
    /// When the first run starts. Below zero, the track starts partway
    /// in, as if it had been playing that long.
    pub delay: Seconds,
    /// How many runs: 1, 0.9, 3, or `f32::INFINITY` for a track that
    /// never ends.
    pub repeats: f32,
    pub direction: Direction,
    pub outside: Outside,
    /// How long after each start the track starts again, runs and all.
    /// `None`: it starts once. Needed for an animation that another
    /// one starts each time round (SVG's `begin="0s; c.end"`): between
    /// its end and its next start it gives nothing, or holds its end.
    pub starts_again_every: Option<Seconds>,
}

impl Timing {
    /// How far through its keys the track is at `time`, 0 to 1, with the
    /// direction applied.
    ///
    /// Returns `None` while the track gives nothing: before its start or
    /// after its end, unless `outside` holds a value there.
    pub fn share_at(&self, time: Seconds) -> Option<f32> {
        let since_first_start: f32 = time.0 - self.delay.0;
        let local: f32 = match self.starts_again_every {
            Some(every) if since_first_start >= 0.0 && every.0 > 0.0 => since_first_start % every.0,
            _ => since_first_start,
        };
        let length: f32 = self.length.0.max(0.0);
        let repeats: f32 = self.repeats.max(0.0);
        let whole: f32 = if repeats.is_infinite() { f32::INFINITY } else { length * repeats };
        // How many runs are done, as a number with a fraction.
        let (runs, is_after): (f32, bool) = if local < 0.0 {
            if !matches!(self.outside, Outside::HoldStart | Outside::HoldBoth) {
                return None;
            }
            (0.0, false)
        } else if local >= whole || length == 0.0 {
            if !matches!(self.outside, Outside::HoldEnd | Outside::HoldBoth) {
                return None;
            }
            (if repeats.is_infinite() { 0.0 } else { repeats }, true)
        } else {
            (local / length, false)
        };
        // A track that ended on a whole number of runs shows the end of
        // its last run, not the start of a run it never began.
        let (run, within): (f32, f32) = if is_after && runs > 0.0 && runs.fract() == 0.0 { (runs - 1.0, 1.0) } else { (runs.floor(), runs.fract()) };
        let is_odd_run: bool = (run as i64) % 2 == 1;
        let is_backward: bool = match self.direction {
            Direction::Forward => false,
            Direction::Backward => true,
            Direction::ThereAndBack => is_odd_run,
            Direction::BackAndThere => !is_odd_run,
        };
        Some(if is_backward { 1.0 - within } else { within })
    }

    /// When the track ends, or `None` for one that never does.
    pub fn end(&self) -> Option<Seconds> {
        if self.repeats.is_infinite() || self.starts_again_every.is_some() {
            return None;
        }
        Some(Seconds(self.delay.0 + self.length.0.max(0.0) * self.repeats.max(0.0)))
    }
}

/// The longest time after which a picture that never ends may show the
/// same again (`Motion::loops`); with a longer one, it is played as a
/// picture that never repeats.
///
/// Needed because a clock goes back only after two such times, and stays
/// exact to well under a millisecond only while it is small.
pub const LONGEST_LOOP: Seconds = Seconds(600.0);

fn greatest_common_divisor(a: u64, b: u64) -> u64 {
    if b == 0 { a } else { greatest_common_divisor(b, a % b) }
}

/// A value at a place in a track's run.
#[derive(Clone, Debug, PartialEq)]
pub struct Key<T> {
    /// Where in one run the key is, 0 (the start) to 1 (the end).
    pub at: f32,
    /// How the time from this key to the next is spent.
    pub easing: KeyEasing,
    pub value: T,
}

/// What a track moves, with its keys in the order of their `at`.
#[derive(Clone, Debug, PartialEq)]
pub enum TrackKeys {
    /// A part's transform, in place of its `Part::rest_transform`, done
    /// about its `Part::origin`.
    PartTransform(PartId, Vec<Key<Vec<TransformStep>>>),
    /// A part's opacity, in place of its `Part::rest_opacity`.
    PartOpacity(PartId, Vec<Key<f32>>),
    /// Where the dashes of a stroke start, in place of its
    /// `outlines::Stroke::dash_offset`: a line that draws itself.
    StrokeDashOffset(StrokeId, Vec<Key<f32>>),
    /// A paint's color, in place of its own. Two keys mix in Oklab, as
    /// every color of gogo does (`color::mix_rgba`), where a browser
    /// mixes the sRGB numbers.
    PaintColor(PaintId, Vec<Key<KeyColor>>),
    /// A paint's opacity (`fill-opacity`, `stroke-opacity`), in place of
    /// its own.
    PaintOpacity(PaintId, Vec<Key<f32>>),
    /// The shape of a fill: how far each of its points is from where
    /// the fill's own path has it, the x and the y of each point in
    /// turn. What several tracks say of one fill adds up, so one may
    /// move a circle's middle while another changes its radius.
    FillPoints(FillId, Vec<Key<Vec<f32>>>),
    /// The same for the path of a stroke.
    StrokePoints(StrokeId, Vec<Key<Vec<f32>>>),
    /// A stroke's width, in place of its own.
    StrokeWidth(StrokeId, Vec<Key<f32>>),
    /// A stroke's dashes and gaps, in place of its own. Each key has as
    /// many numbers.
    StrokeDashes(StrokeId, Vec<Key<Vec<f32>>>),
}

/// One value of a picture that changes over time: a part's transform or
/// its opacity.
#[derive(Clone, Debug, PartialEq)]
pub struct MotionTrack {
    pub timing: Timing,
    pub keys: TrackKeys,
}

/// Everything about a picture that moves: its parts and their tracks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Motion {
    /// The parts, in the order the picture's commands start them.
    pub parts: Vec<Part>,
    /// The tracks. Where two give the same value at a time, the later one
    /// in this list wins, as the later animation of a CSS list does.
    pub tracks: Vec<MotionTrack>,
}

/// The two keys around `share` and how far the value is between them,
/// with the first key's easing applied.
///
/// Returns `None` for a track with no key.
fn keys_around<T>(keys: &[Key<T>], share: f32) -> Option<(&Key<T>, &Key<T>, f32)> {
    let last: &Key<T> = keys.last()?;
    let first: &Key<T> = &keys[0];
    if share <= first.at {
        return Some((first, first, 0.0));
    }
    if share >= last.at {
        return Some((last, last, 0.0));
    }
    // The last key at or before `share`: of two keys at one place the
    // later one stands from there on.
    let from_index: usize = keys.iter().rposition(|key| key.at <= share).unwrap_or(0);
    let (from, to): (&Key<T>, &Key<T>) = (&keys[from_index], &keys[(from_index + 1).min(keys.len() - 1)]);
    let span: f32 = to.at - from.at;
    let between: f32 = if span > 0.0 { (share - from.at) / span } else { 0.0 };
    Some((from, to, from.easing.apply(between)))
}

impl Motion {
    /// Fills `pose` with every part as the picture draws it at rest: with
    /// no track in force.
    pub fn rest_pose(&self, pose: &mut Pose) {
        pose.parts.clear();
        pose.parts.extend(self.parts.iter().map(|part| PartPose { transform: part.to_parent.times(part.rest_transform), opacity: part.rest_opacity }));
        pose.dash_offsets.clear();
        pose.paints.clear();
        pose.stroke_widths.clear();
        // Emptied, not dropped: each list keeps its room for the next
        // frame.
        for list in pose.fill_moves.iter_mut().chain(&mut pose.stroke_moves).chain(&mut pose.stroke_dashes) {
            list.clear();
        }
    }

    /// Fills `pose` with where every part is at `time`.
    ///
    /// Needed once a frame for each picture that plays. It allocates only
    /// when `pose` has held fewer parts before.
    pub fn pose_at(&self, time: Seconds, pose: &mut Pose) {
        self.rest_pose(pose);
        for track in &self.tracks {
            let Some(share) = track.timing.share_at(time) else { continue };
            match &track.keys {
                TrackKeys::PartTransform(part_id, keys) => {
                    let (Some(part), Some((from, to, between))) = (self.parts.get(part_id.index()), keys_around(keys, share)) else { continue };
                    let transform: Affine = mixed_transforms(&from.value, &to.value, between);
                    pose.parts[part_id.index()].transform = part.to_parent.times(Affine::about(part.origin, transform));
                }
                TrackKeys::PartOpacity(part_id, keys) => {
                    let (Some(part_pose), Some((from, to, between))) = (pose.parts.get_mut(part_id.index()), keys_around(keys, share)) else { continue };
                    part_pose.opacity = (from.value + (to.value - from.value) * between).clamp(0.0, 1.0);
                }
                TrackKeys::StrokeDashOffset(stroke_id, keys) => {
                    let Some((from, to, between)) = keys_around(keys, share) else { continue };
                    if pose.dash_offsets.len() <= stroke_id.index() {
                        pose.dash_offsets.resize(stroke_id.index() + 1, None);
                    }
                    pose.dash_offsets[stroke_id.index()] = Some(from.value + (to.value - from.value) * between);
                }
                TrackKeys::PaintColor(paint_id, keys) => {
                    let Some((from, to, between)) = keys_around(keys, share) else { continue };
                    if pose.paints.len() <= paint_id.index() {
                        pose.paints.resize(paint_id.index() + 1, PaintPose::default());
                    }
                    pose.paints[paint_id.index()].color = Some(ColorMix { from: from.value, to: to.value, share: between });
                }
                TrackKeys::FillPoints(FillId(id), keys) | TrackKeys::StrokePoints(StrokeId(id), keys) => {
                    let Some((from, to, between)) = keys_around(keys, share) else { continue };
                    let moves: &mut Vec<f32> = list_at(if matches!(track.keys, TrackKeys::FillPoints(..)) { &mut pose.fill_moves } else { &mut pose.stroke_moves }, *id as usize);
                    if moves.len() < from.value.len() {
                        moves.resize(from.value.len(), 0.0);
                    }
                    for (moved, (from, to)) in moves.iter_mut().zip(from.value.iter().zip(&to.value)) {
                        *moved += from + (to - from) * between;
                    }
                }
                TrackKeys::StrokeWidth(stroke_id, keys) => {
                    let Some((from, to, between)) = keys_around(keys, share) else { continue };
                    if pose.stroke_widths.len() <= stroke_id.index() {
                        pose.stroke_widths.resize(stroke_id.index() + 1, None);
                    }
                    pose.stroke_widths[stroke_id.index()] = Some((from.value + (to.value - from.value) * between).max(0.0));
                }
                TrackKeys::StrokeDashes(stroke_id, keys) => {
                    let Some((from, to, between)) = keys_around(keys, share) else { continue };
                    let dashes: &mut Vec<f32> = list_at(&mut pose.stroke_dashes, stroke_id.index());
                    dashes.clear();
                    dashes.extend(from.value.iter().zip(&to.value).map(|(from, to)| (from + (to - from) * between).max(0.0)));
                }
                TrackKeys::PaintOpacity(paint_id, keys) => {
                    let Some((from, to, between)) = keys_around(keys, share) else { continue };
                    if pose.paints.len() <= paint_id.index() {
                        pose.paints.resize(paint_id.index() + 1, PaintPose::default());
                    }
                    pose.paints[paint_id.index()].opacity = Some((from.value + (to.value - from.value) * between).clamp(0.0, 1.0));
                }
            }
        }
    }

    /// Puts what a page gives the parts in `pose`, after `pose_at` or
    /// `rest_pose` filled it.
    ///
    /// An opacity takes the place of the part's own. A turn, a size or a
    /// move takes the place of what the file's tracks do to the part's
    /// transform: the part is where it is at rest, then turned, sized
    /// and moved about `Part::turns_about`. A part the picture does not
    /// have is given nothing.
    ///
    /// It makes no allocation.
    pub fn give_parts(&self, given: &[PartGiven<'_>], pose: &mut Pose) {
        for (at, one) in given.iter().enumerate() {
            // Each part once, at the first of the values it is given.
            if given[..at].iter().any(|before| before.id == one.id) {
                continue;
            }
            let Some(index) = self.parts.iter().position(|part| part.id == one.id) else { continue };
            let (part, Some(part_pose)): (&Part, Option<&mut PartPose>) = (&self.parts[index], pose.parts.get_mut(index)) else { continue };
            let (mut turn, mut size, mut moved, mut is_placed): (f32, [f32; 2], [f32; 2], bool) = (0.0, [1.0; 2], [0.0; 2], false);
            for value in given[at..].iter().filter(|value| value.id == one.id) {
                match value.word {
                    PartWord::Opacity => part_pose.opacity = value.value.clamp(0.0, 1.0),
                    PartWord::Rotate => turn = value.value,
                    PartWord::Scale => size = [value.value; 2],
                    PartWord::ScaleX => size[0] = value.value,
                    PartWord::ScaleY => size[1] = value.value,
                    PartWord::TranslateX => moved[0] = value.value,
                    PartWord::TranslateY => moved[1] = value.value,
                }
                is_placed |= value.word != PartWord::Opacity;
            }
            if is_placed {
                let placed: Affine = Affine::translate(moved[0], moved[1]).times(Affine::about(part.turns_about, Affine::rotate(turn).times(Affine::scale(size[0], size[1]))));
                part_pose.transform = part.to_parent.times(placed).times(part.rest_transform);
            }
        }
    }

    /// After which time, and each how long, the picture shows the same
    /// again: `(from, every)`.
    ///
    /// Needed so a clock that plays a picture without end can go back by
    /// `every` (`outlines::MotionEnd::Loops`).
    ///
    /// The tracks' lengths are compared in whole milliseconds: a length
    /// that is no whole number of them gives `None`.
    ///
    /// Returns `None` when no track repeats without end, or when the
    /// time in common is longer than `LONGEST_LOOP`.
    pub fn loops(&self) -> Option<(Seconds, Seconds)> {
        let mut from: f32 = 0.0;
        let mut every_ms: u64 = 0;
        for track in &self.tracks {
            let timing: &Timing = &track.timing;
            match timing.end() {
                Some(end) => from = from.max(end.0),
                None => {
                    from = from.max(timing.delay.0);
                    let is_there_and_back: bool = matches!(timing.direction, Direction::ThereAndBack | Direction::BackAndThere);
                    let run_ms: f32 = match timing.starts_again_every {
                        Some(every) => every.0 * 1000.0,
                        None => timing.length.0 * 1000.0 * if is_there_and_back { 2.0 } else { 1.0 },
                    };
                    if run_ms < 1.0 || (run_ms - run_ms.round()).abs() > 1e-2 {
                        return None;
                    }
                    let run_ms: u64 = run_ms.round() as u64;
                    every_ms = if every_ms == 0 { run_ms } else { every_ms / greatest_common_divisor(every_ms, run_ms) * run_ms };
                    if every_ms as f32 > LONGEST_LOOP.0 * 1000.0 {
                        return None;
                    }
                }
            }
        }
        (every_ms > 0).then_some((Seconds(from), Seconds(every_ms as f32 / 1000.0)))
    }

    /// When the last track ends, or `None` when one never does: how long
    /// a play of the picture's motion lasts.
    pub fn end(&self) -> Option<Seconds> {
        let mut end: f32 = 0.0;
        for track in &self.tracks {
            end = end.max(track.timing.end()?.0);
        }
        Some(Seconds(end))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-3
    }

    fn close_affine(a: Affine, b: Affine) -> bool {
        a.0.iter().zip(b.0.iter()).all(|(x, y)| close(*x, *y))
    }

    fn timing(length: f32, delay: f32, repeats: f32, direction: Direction, outside: Outside) -> Timing {
        Timing { length: Seconds(length), delay: Seconds(delay), repeats, direction, outside, starts_again_every: None }
    }

    #[test]
    fn a_track_that_starts_again_gives_nothing_between_its_end_and_its_next_start() {
        let ring = Timing { starts_again_every: Some(Seconds(3.0)), ..timing(1.0, 0.5, 1.0, Direction::Forward, Outside::Rest) };
        assert_eq!([0.25, 0.75, 1.75, 3.75, 6.5].map(|at| ring.share_at(Seconds(at))), [None, Some(0.25), None, Some(0.25), Some(0.0)]);
        let holds = Timing { outside: Outside::HoldEnd, ..ring };
        assert_eq!([1.75, 3.4, 3.75].map(|at| holds.share_at(Seconds(at))), [Some(1.0), Some(1.0), Some(0.25)], "its end holds up to the next start");
        assert_eq!(ring.end(), None);
        let motion = Motion { parts: vec![part("a")], tracks: vec![MotionTrack { timing: ring, keys: TrackKeys::PartOpacity(PartId(0), Vec::new()) }] };
        assert_eq!(motion.loops(), Some((Seconds(0.5), Seconds(3.0))), "the picture shows the same again each time round");
    }

    #[test]
    fn a_group_and_its_child_make_one_transform() {
        let both: Affine = Affine::translate(10.0, 0.0).times(Affine::scale(2.0, 2.0));
        assert_eq!(both.apply([1.0, 1.0]), [12.0, 2.0], "the child's size first, then the group's move");
        let turned: [f32; 2] = Affine::about([5.0, 5.0], Affine::rotate(90.0)).apply([6.0, 5.0]);
        assert!(close(turned[0], 5.0) && close(turned[1], 6.0), "a quarter turn about (5, 5), clockwise on a screen: {turned:?}");
    }

    #[test]
    fn a_track_that_never_ends_runs_again_and_again() {
        let forever: Timing = timing(2.0, 0.0, f32::INFINITY, Direction::Forward, Outside::Rest);
        assert_eq!(forever.share_at(Seconds(0.5)), Some(0.25));
        assert_eq!(forever.share_at(Seconds(4.5)), Some(0.25));
        assert_eq!(forever.end(), None);
    }

    #[test]
    fn there_and_back_turns_round_on_each_odd_run() {
        let there_and_back: Timing = timing(1.0, 0.0, f32::INFINITY, Direction::ThereAndBack, Outside::Rest);
        assert!(close(there_and_back.share_at(Seconds(0.25)).unwrap(), 0.25));
        assert!(close(there_and_back.share_at(Seconds(1.25)).unwrap(), 0.75));
        let back_and_there: Timing = timing(1.0, 0.0, f32::INFINITY, Direction::BackAndThere, Outside::Rest);
        assert!(close(back_and_there.share_at(Seconds(0.25)).unwrap(), 0.75));
        assert!(close(back_and_there.share_at(Seconds(1.25)).unwrap(), 0.25));
    }

    #[test]
    fn a_delay_below_zero_starts_partway_in() {
        let late: Timing = timing(4.0, -1.0, f32::INFINITY, Direction::Forward, Outside::Rest);
        assert_eq!(late.share_at(Seconds(0.0)), Some(0.25));
        let waits: Timing = timing(4.0, 1.0, f32::INFINITY, Direction::Forward, Outside::Rest);
        assert_eq!(waits.share_at(Seconds(0.5)), None, "before its start a track gives nothing");
        assert_eq!(timing(4.0, 1.0, 1.0, Direction::Forward, Outside::HoldStart).share_at(Seconds(0.5)), Some(0.0));
    }

    #[test]
    fn a_track_holds_its_end_only_when_asked() {
        let once: Timing = timing(2.0, 0.0, 1.0, Direction::Forward, Outside::Rest);
        assert_eq!(once.share_at(Seconds(3.0)), None);
        assert_eq!(once.end(), Some(Seconds(2.0)));
        let holds: Timing = timing(2.0, 0.0, 1.0, Direction::Forward, Outside::HoldEnd);
        assert_eq!(holds.share_at(Seconds(3.0)), Some(1.0), "the end of its one run");
        // CSS `animation: x 6s .9 forwards`: stops nine tenths of the way.
        let nine_tenths: Timing = timing(6.0, 0.0, 0.9, Direction::Forward, Outside::HoldEnd);
        assert!(close(nine_tenths.share_at(Seconds(100.0)).unwrap(), 0.9));
        assert!(close(nine_tenths.end().unwrap().0, 5.4));
        let back: Timing = timing(1.0, 0.0, 2.0, Direction::ThereAndBack, Outside::HoldEnd);
        assert_eq!(back.share_at(Seconds(9.0)), Some(0.0), "two runs there and back end where they began");
    }

    #[test]
    fn the_css_easing_words_are_curves() {
        assert!(close(KeyEasing::Linear.apply(0.3), 0.3));
        // Values a browser gives for `ease` and `ease-in-out` at the middle.
        assert!(close(KeyEasing::EASE.apply(0.5), 0.8024), "{}", KeyEasing::EASE.apply(0.5));
        assert!(close(KeyEasing::EASE_IN_OUT.apply(0.5), 0.5));
        assert!(close(KeyEasing::EASE_IN.apply(0.5), 0.3154), "{}", KeyEasing::EASE_IN.apply(0.5));
        assert_eq!(KeyEasing::EASE_OUT.apply(0.0), 0.0);
        assert_eq!(KeyEasing::EASE_OUT.apply(1.0), 1.0);
    }

    #[test]
    fn steps_stand_still_and_jump() {
        let end: KeyEasing = KeyEasing::Steps(4, StepPlace::End);
        assert_eq!(end.apply(0.2), 0.0);
        assert_eq!(end.apply(0.3), 0.25);
        assert_eq!(end.apply(1.0), 1.0);
        let start: KeyEasing = KeyEasing::Steps(4, StepPlace::Start);
        assert_eq!(start.apply(0.0), 0.25);
        assert_eq!(start.apply(0.9), 1.0);
        assert_eq!(KeyEasing::Steps(3, StepPlace::Neither).apply(0.5), 0.5);
        assert_eq!(KeyEasing::Steps(1, StepPlace::Both).apply(0.5), 0.5);
    }

    #[test]
    fn a_full_turn_goes_all_the_way_round() {
        let (from, to): ([TransformStep; 1], [TransformStep; 1]) = ([TransformStep::Rotate(0.0)], [TransformStep::Rotate(360.0)]);
        assert!(close_affine(mixed_transforms(&from, &to, 0.25), Affine::rotate(90.0)));
        // A key with no transform mixes as steps that change nothing.
        assert!(close_affine(mixed_transforms(&[], &[TransformStep::Scale(1.5, 0.5)], 0.5), Affine::scale(1.25, 0.75)));
        let moved: [TransformStep; 2] = [TransformStep::Translate(10.0, 0.0), TransformStep::Rotate(40.0)];
        let home: [TransformStep; 2] = [TransformStep::Translate(0.0, 0.0), TransformStep::Rotate(0.0)];
        assert!(close_affine(mixed_transforms(&home, &moved, 0.5), Affine::translate(5.0, 0.0).times(Affine::rotate(20.0))));
    }

    #[test]
    fn lists_of_other_steps_mix_as_matrices() {
        let from: [TransformStep; 1] = [TransformStep::Translate(10.0, 0.0)];
        let to: [TransformStep; 1] = [TransformStep::Scale(3.0, 3.0)];
        assert!(close_affine(mixed_transforms(&from, &to, 0.0), Affine::translate(10.0, 0.0)));
        assert!(close_affine(mixed_transforms(&from, &to, 1.0), Affine::scale(3.0, 3.0)));
        assert!(close_affine(mixed_transforms(&from, &to, 0.5), Affine([2.0, 0.0, 0.0, 2.0, 5.0, 0.0])));
        let quarter: Affine = mixed_transforms(&[TransformStep::Matrix(Affine::IDENTITY)], &[TransformStep::Matrix(Affine::rotate(90.0))], 0.5);
        assert!(close_affine(quarter, Affine::rotate(45.0)), "{quarter:?}");
        // Taking a matrix apart and putting it together gives it back,
        // with a turn, a slant, two sizes and a flip in it.
        let odd: Affine = Affine::translate(3.0, -7.0).times(Affine::rotate(33.0)).times(Affine::skew_x(20.0)).times(Affine::scale(-2.0, 0.5));
        let plain: [TransformStep; 1] = [TransformStep::Matrix(Affine::scale(1.0, 2.0))];
        assert!(close_affine(mixed_transforms(&[TransformStep::Matrix(odd)], &plain, 0.0), odd), "{:?}", mixed_transforms(&[TransformStep::Matrix(odd)], &plain, 0.0));
        assert!(close_affine(mixed_transforms(&plain, &[TransformStep::Matrix(odd)], 1.0), odd));
    }

    fn part(id: &str) -> Part {
        Part { id: id.to_string(), to_parent: Affine::IDENTITY, origin: [0.0, 0.0], rest_transform: Affine::IDENTITY, rest_opacity: 1.0, turns_about: [0.0, 0.0] }
    }

    #[test]
    fn a_page_gives_a_part_its_opacity_and_its_place() {
        assert_eq!([PartWord::of_lane("part.rays.rotate"), PartWord::of_lane("part.core.scale.x"), PartWord::of_lane("part.a.b.scale"), PartWord::of_lane("part.opacity"), PartWord::of_lane("part.rays.fill"), PartWord::of_lane("rays.rotate")], [Some(("rays", PartWord::Rotate)), Some(("core", PartWord::ScaleX)), Some(("a.b", PartWord::Scale)), None, None, None]);
        // A wheel 20 wide whose middle is at (10, 10), put 100 to the
        // right in the picture, with a track that moves it.
        let motion = Motion {
            parts: vec![Part { turns_about: [10.0, 10.0], to_parent: Affine::translate(100.0, 0.0), ..part("wheel") }, part("dot")],
            tracks: vec![MotionTrack { timing: timing(1.0, 0.0, 1.0, Direction::Forward, Outside::HoldBoth), keys: TrackKeys::PartTransform(PartId(0), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: vec![TransformStep::Translate(0.0, 50.0)] }]) }],
        };
        let mut pose = Pose::default();
        motion.pose_at(Seconds(0.5), &mut pose);
        let given = |word: PartWord, value: f32| PartGiven { id: "wheel", word, value };
        motion.give_parts(&[given(PartWord::Opacity, 0.25), PartGiven { id: "dot", word: PartWord::Opacity, value: 0.5 }, PartGiven { id: "gone", word: PartWord::Rotate, value: 90.0 }], &mut pose);
        assert_eq!((pose.parts[0].opacity, pose.parts[1].opacity), (0.25, 0.5));
        assert!(close_affine(pose.parts[0].transform, Affine::translate(100.0, 50.0)), "an opacity alone leaves the file's own move: {:?}", pose.parts[0].transform);
        // A quarter turn about its middle, twice as wide, 5 to the right:
        // the file's move is not in it.
        motion.give_parts(&[given(PartWord::Rotate, 90.0), given(PartWord::ScaleX, 2.0), given(PartWord::TranslateX, 5.0)], &mut pose);
        let corner: [f32; 2] = pose.parts[0].transform.apply([20.0, 10.0]);
        assert!(close(corner[0], 115.0) && close(corner[1], 30.0), "the point 10 right of the middle is 20 below it after the turn: {corner:?}");
    }

    #[test]
    fn a_pose_holds_each_part_at_a_time() {
        let key = |at: f32, value: f32| Key { at, easing: KeyEasing::Linear, value };
        let turn = |at: f32, degrees: f32| Key { at, easing: KeyEasing::Linear, value: vec![TransformStep::Rotate(degrees)] };
        let motion = Motion {
            parts: vec![Part { origin: [10.0, 10.0], to_parent: Affine::translate(100.0, 0.0), ..part("wheel") }, Part { rest_opacity: 0.4, ..part("dot") }],
            tracks: vec![
                MotionTrack { timing: timing(4.0, 0.0, f32::INFINITY, Direction::Forward, Outside::Rest), keys: TrackKeys::PartTransform(PartId(0), vec![turn(0.0, 0.0), turn(1.0, 360.0)]) },
                MotionTrack { timing: timing(1.0, 2.0, 1.0, Direction::Forward, Outside::Rest), keys: TrackKeys::PartOpacity(PartId(1), vec![key(0.0, 0.0), key(0.5, 1.0), key(1.0, 0.0)]) },
            ],
        };
        assert_eq!(motion.end(), None, "the wheel never stops");
        let mut pose = Pose::default();
        motion.pose_at(Seconds(1.0), &mut pose);
        let at: [f32; 2] = pose.parts[0].transform.apply([11.0, 10.0]);
        assert!(close(at[0], 110.0) && close(at[1], 11.0), "a quarter turn about the wheel's own point, then its place in the picture: {at:?}");
        assert_eq!(pose.parts[1].opacity, 0.4, "before its track starts the dot is as at rest");
        motion.pose_at(Seconds(2.25), &mut pose);
        assert!(close(pose.parts[1].opacity, 0.5));
        motion.pose_at(Seconds(3.5), &mut pose);
        assert_eq!(pose.parts[1].opacity, 0.4, "and after it ends");
        motion.rest_pose(&mut pose);
        assert_eq!(pose.parts[0].transform, Affine::translate(100.0, 0.0));
    }

    #[test]
    fn a_paints_color_mixes_in_oklab_and_its_opacity_by_number() {
        let (red, blue) = (Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 255]), Color_Straight_Srgb_4xU8_RGBA([0, 0, 255, 255]));
        let motion = Motion {
            parts: Vec::new(),
            tracks: vec![
                MotionTrack { timing: timing(2.0, 0.0, 1.0, Direction::Forward, Outside::Rest), keys: TrackKeys::PaintColor(PaintId(1), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: KeyColor::Written(red) }, Key { at: 1.0, easing: KeyEasing::Linear, value: KeyColor::Current }]) },
                MotionTrack { timing: timing(2.0, 0.0, 1.0, Direction::Forward, Outside::Rest), keys: TrackKeys::PaintOpacity(PaintId(1), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: 1.0 }, Key { at: 1.0, easing: KeyEasing::Linear, value: 0.0 }]) },
            ],
        };
        let mut pose = Pose::default();
        motion.pose_at(Seconds(1.0), &mut pose);
        assert_eq!(pose.paint(PaintId(1)), PaintPose { color: Some(ColorMix { from: KeyColor::Written(red), to: KeyColor::Current, share: 0.5 }), opacity: Some(0.5) });
        assert_eq!(pose.paint(PaintId(1)).color.map(|mix| mix.with(blue)), Some(mix_rgba(red, blue, 0.5)), "the page's color is given where the picture is drawn");
        assert_ne!(mix_rgba(red, blue, 0.5), Color_Straight_Srgb_4xU8_RGBA([128, 0, 128, 255]), "not the middle of the sRGB numbers");
        assert_eq!(pose.paint(PaintId(0)), PaintPose::default(), "a paint no track names keeps its own");
        motion.pose_at(Seconds(3.0), &mut pose);
        assert_eq!(pose.paint(PaintId(1)), PaintPose::default(), "after the tracks' end the paint is its own again");
    }

    #[test]
    fn what_two_tracks_say_of_one_shape_adds_up() {
        let whole = timing(1.0, 0.0, 1.0, Direction::Forward, Outside::Rest);
        let key = |at: f32, value: Vec<f32>| Key { at, easing: KeyEasing::Linear, value };
        let motion = Motion {
            parts: Vec::new(),
            tracks: vec![
                MotionTrack { timing: whole, keys: TrackKeys::FillPoints(FillId(1), vec![key(0.0, vec![0.0, 0.0, 0.0, 0.0]), key(1.0, vec![10.0, 0.0, 10.0, 0.0])]) },
                MotionTrack { timing: whole, keys: TrackKeys::FillPoints(FillId(1), vec![key(0.0, vec![0.0, 0.0, 0.0, 0.0]), key(1.0, vec![0.0, -4.0, 0.0, 4.0])]) },
                MotionTrack { timing: whole, keys: TrackKeys::StrokeWidth(StrokeId(0), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: 2.0 }, Key { at: 1.0, easing: KeyEasing::Linear, value: 6.0 }]) },
                MotionTrack { timing: whole, keys: TrackKeys::StrokeDashes(StrokeId(0), vec![key(0.0, vec![1.0, 9.0]), key(1.0, vec![9.0, 1.0])]) },
            ],
        };
        let mut pose = Pose::default();
        motion.pose_at(Seconds(0.5), &mut pose);
        assert_eq!(pose.fill_move(FillId(1)), [5.0, -2.0, 5.0, 2.0]);
        assert_eq!((pose.fill_move(FillId(0)), pose.stroke_move(StrokeId(0))), (&[][..], &[][..]), "a shape no track names has its own points");
        assert_eq!((pose.stroke_width(StrokeId(0)), pose.stroke_dashes(StrokeId(0))), (Some(4.0), Some(&[5.0, 5.0][..])));
        motion.pose_at(Seconds(2.0), &mut pose);
        assert_eq!((pose.fill_move(FillId(1)), pose.stroke_width(StrokeId(0)), pose.stroke_dashes(StrokeId(0))), (&[][..], None, None), "after the tracks' end each is its own again");
    }

    #[test]
    fn of_two_keys_at_one_place_the_later_stands() {
        let keys: Vec<Key<f32>> = vec![Key { at: 0.0, easing: KeyEasing::Linear, value: 1.0 }, Key { at: 0.5, easing: KeyEasing::Linear, value: 1.0 }, Key { at: 0.5, easing: KeyEasing::Linear, value: 0.0 }, Key { at: 1.0, easing: KeyEasing::Linear, value: 0.0 }];
        let (from, to, between) = keys_around(&keys, 0.25).unwrap();
        assert_eq!((from.value, to.value, between), (1.0, 1.0, 0.5));
        let (from, _, _) = keys_around(&keys, 0.5).unwrap();
        assert_eq!(from.value, 0.0);
    }
}
