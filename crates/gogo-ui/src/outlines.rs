//! Outlines: a picture made of filled shapes, which is what an SVG
//! becomes when a program is built. gogo carries it as its own small
//! format and draws its pixels at the exact size a box shows it, the way
//! letters are drawn.
//!
//! Needed because an SVG is a text file that takes a reader and a
//! renderer to show (`usvg`, `resvg`), and a program should start
//! without either. TurboDot's import reads the SVG once, at the build
//! (`turbodot::import`), and writes what is left to draw in this format:
//! no XML, no styles, no units, nothing to look up.
//!
//! What the format holds:
//! - shapes that are filled. A line's stroke is turned into the shape it
//!   covers at the import, so drawing never strokes;
//! - points with every transform already applied, in the picture's own
//!   pixels (its `width` and `height`, before any scaling);
//! - paints: a solid color, a linear gradient, a radial gradient, and the
//!   color the page gives the picture (an SVG's `currentColor`);
//! - groups: a see-through group (`opacity` on a `<g>`) and a clip shape
//!   (`clip-path`), which hold the commands between `Group` and `End`;
//! - lines kept as lines (`Stroke`), where the shape a line covers
//!   changes while the picture plays;
//! - parts: the elements of an SVG that carry animation. The shapes of a
//!   part are in the part's own space, and `motion` says where the part
//!   is at a time (`Command::Part`, `motion::Motion`);
//! - or, for an SVG the import settings keep as a picture, its pixels
//!   drawn at the build at a few sizes (`Command::Pixels`), alone.
//!
//! The bytes start with `GGOL` and a version number, so a program never
//! reads a format it was not built for. All numbers are little-endian.
//! After the start come records, each with its kind, its length and a
//! mark that says whether a program that does not know the kind may skip
//! it: a new kind of record needs no new version, and a program that
//! skips a picture's tracks shows the picture still.

use crate::page::Color_Straight_Srgb_4xU8_RGBA;

pub mod motion;

use motion::{Affine, Direction, FillId, Key, KeyColor, KeyEasing, Motion, MotionTrack, Outside, PaintId, Part, PartId, Seconds, StepPlace, StrokeId, Timing, TrackKeys, TransformStep};

/// The first four bytes of every outlines file.
pub const MAGIC: [u8; 4] = *b"GGOL";
/// The version this crate writes and reads. It changes only when a
/// program of an older version would draw a picture wrong; everything
/// else is a new kind of record.
pub const VERSION: u16 = 2;

/// The most parts a picture may have. With `MAX_TRACKS`, `MAX_KEYS`,
/// `MAX_STEPS` and `MAX_NESTING`, needed so bytes that come from outside
/// a build cannot ask a program for more work or memory than a real
/// picture does.
pub const MAX_PARTS: usize = 1024;
/// How many paints of a picture tracks may change: a `PaintId` is below
/// this, so a damaged file cannot ask for a pose of 65 thousand paints.
pub const MAX_PAINTS: usize = 1024;
/// The most numbers one key of a track that changes a shape or a line's
/// dashes may have: two for each point of the shape.
pub const MAX_KEY_NUMBERS: usize = 65536;
/// The most tracks a picture may have.
pub const MAX_TRACKS: usize = 4096;
/// The most keys one track may have.
pub const MAX_KEYS: usize = 4096;
/// The most steps the transform list of one key may have.
pub const MAX_STEPS: usize = 32;
/// How deep groups and parts may sit in each other.
pub const MAX_NESTING: usize = 64;

/// A picture made of filled shapes, ready to draw at any size.
#[derive(Clone, Debug, PartialEq)]
pub struct Outlines {
    /// The picture's own size in pixels: its SVG's `width` and `height`
    /// (or its view box when it has none). A box that hugs it is this
    /// big; the points below are in these pixels.
    pub size: [f32; 2],
    /// What to draw, in order: a later fill covers an earlier one.
    pub commands: Vec<Command>,
    /// The parts `commands` start and the tracks that move them. Both
    /// lists are empty for a picture that holds no animation.
    pub motion: Motion,
    /// What the picture shows, in words: its SVG's `aria-label`. An
    /// `Image` with no `accessibility_name=` of its own is told to a
    /// screen reader by these words.
    pub accessibility_name: Option<String>,
}

/// How long a play of a picture's motion lasts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MotionEnd {
    /// The last track ends at this time.
    At(Seconds),
    /// A track repeats without end, and from the time `from` on, the
    /// whole picture shows the same again each `every`.
    ///
    /// Needed so a clock that plays the picture for days can go back by
    /// `every` and stay a small number: a clock in `f32` seconds steps
    /// unevenly after some hours.
    Loops { from: Seconds, every: Seconds },
    /// A track repeats without end, and the tracks have no time in common
    /// after which the picture shows the same again (or none below
    /// `motion::LONGEST_LOOP`).
    Never,
}

/// One step of drawing an `Outlines`.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Fill a shape with a paint.
    Fill(Fill),
    /// Draw a line along a path. The strokes of a picture are counted in
    /// the order they are drawn: `StrokeId`.
    Stroke(Stroke),
    /// Start a group: the commands up to its `End` are drawn together,
    /// then shown through `opacity` and inside `clip`.
    Group(Group),
    /// Start a part: the commands up to its `End` are in the part's own
    /// space, and are drawn where `Outlines::motion` puts the part.
    Part(PartId),
    /// The end of the last group or part started.
    End,
    /// The whole picture as pixels, drawn at the build at one size or
    /// more: for an SVG with what outlines can't hold (a filter), which
    /// the import settings keep as a picture (`svg = "picture"`). The
    /// pixels nearest the size shown are scaled to it. Always the
    /// picture's one command.
    Pixels(Vec<Pixels>),
}

/// A picture's pixels at one size.
#[derive(Clone, Debug, PartialEq)]
pub struct Pixels {
    /// Width and height in pixels.
    pub size: [u32; 2],
    /// Premultiplied sRGB RGBA, four bytes a pixel, row by row.
    pub rgba: Vec<u8>,
}

/// A shape filled with one paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Fill {
    pub shape: Shape,
    pub paint: Paint,
}

/// A line drawn along a path with one paint: what a `Fill` of the shape
/// the line covers can't be, because the shape changes while the picture
/// plays.
///
/// Needed for a line whose dashes move (`TrackKeys::StrokeDashOffset`),
/// and for a line that keeps its width while its part grows
/// (`keeps_width`). The import turns every other stroke into a `Fill`.
#[derive(Clone, Debug, PartialEq)]
pub struct Stroke {
    /// The path the line follows. Its `even_odd` is not used.
    pub shape: Shape,
    pub paint: Paint,
    /// How wide the line is: in the space of its path, or, with
    /// `keeps_width`, in the picture's own pixels.
    pub width: f32,
    pub cap: Cap,
    pub join: Join,
    /// How far a pointed corner may reach, in line widths, before it is
    /// cut flat (SVG's `stroke-miterlimit`).
    pub miter_limit: f32,
    /// The lengths of the dashes and the gaps between them, in turn;
    /// empty for a line with no gaps. In the units of `width`.
    pub dashes: Vec<f32>,
    /// How far into `dashes` the line starts.
    pub dash_offset: f32,
    /// The line is as wide however the parts around it are sized or
    /// slanted (SVG's `vector-effect="non-scaling-stroke"`): only the
    /// size the whole picture is shown at makes it wider.
    pub keeps_width: bool,
}

/// How a line ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cap {
    Butt,
    Round,
    Square,
}

/// How a line turns a corner.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    Miter,
    Round,
    Bevel,
}

/// A shape: its path and how its inside is decided.
#[derive(Clone, Debug, PartialEq)]
pub struct Shape {
    pub path: Path,
    /// `true`: a point is inside when a line from it crosses the path an
    /// odd number of times (SVG's `evenodd`). `false`: when the path
    /// turns around it (`nonzero`, SVG's default).
    pub even_odd: bool,
    /// Drawn without smoothing its edges (SVG's
    /// `shape-rendering="crispEdges"`), for pixel art.
    pub crisp: bool,
}

/// A path: its steps and the points they use, in the picture's pixels,
/// or in its part's own space for a path inside a part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Path {
    pub verbs: Vec<Verb>,
    pub points: Vec<[f32; 2]>,
}

/// One step of a path, and how many points it takes from `Path::points`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verb {
    /// Start a new part at one point.
    Move,
    /// A straight line to one point.
    Line,
    /// A curve through one control point to an end point.
    Quad,
    /// A curve through two control points to an end point.
    Cubic,
    /// Close the part with a straight line to where it started.
    Close,
}

impl Verb {
    /// How many points the step reads.
    pub fn points(self) -> usize {
        match self {
            Verb::Move | Verb::Line => 1,
            Verb::Quad => 2,
            Verb::Cubic => 3,
            Verb::Close => 0,
        }
    }
}

/// What fills a shape.
#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Solid(Color_Straight_Srgb_4xU8_RGBA),
    Linear(LinearGradient),
    Radial(RadialGradient),
    /// The color the page gives the picture, an SVG's `currentColor`: an
    /// `Image`'s `color=`, or black when the Image has none. `opacity`,
    /// 0 to 1, is the shape's own (`fill-opacity`).
    Current { opacity: f32 },
    /// A color that tracks of the picture's motion change
    /// (`TrackKeys::PaintColor`, `TrackKeys::PaintOpacity`). `color` and
    /// `opacity`, 0 to 1, are the paint's own: what it shows where no
    /// track says. The opacity multiplies the color's alpha.
    Tracked { paint: PaintId, color: KeyColor, opacity: f32 },
}

impl Paint {
    /// The color a `Tracked` paint shows in `pose`: what the tracks
    /// give it, or else its own, with the opacity in its alpha.
    /// `current`: the page's color, for a key that is `KeyColor::Current`.
    ///
    /// Returns `None` for a paint of another kind.
    pub fn tracked_color(&self, pose: &motion::Pose, current: Color_Straight_Srgb_4xU8_RGBA) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        let Paint::Tracked { paint, color, opacity } = self else { return None };
        let posed: motion::PaintPose = pose.paint(*paint);
        let [r, g, b, a] = posed.color.map_or(color.with(current), |mix| mix.with(current)).0;
        let opacity: f32 = posed.opacity.unwrap_or(*opacity).clamp(0.0, 1.0);
        Some(Color_Straight_Srgb_4xU8_RGBA([r, g, b, (a as f32 * opacity).round() as u8]))
    }
}

/// Colors that change along a line, from `start` (offset 0) to `end`
/// (offset 1), in the gradient's own space (`transform` takes it to the
/// picture's pixels).
#[derive(Clone, Debug, PartialEq)]
pub struct LinearGradient {
    pub start: [f32; 2],
    pub end: [f32; 2],
    pub stops: Stops,
}

/// Colors that change from a circle `focal` (offset 0) to a circle
/// `outer` (offset 1): SVG's `fx`, `fy`, `fr` and `cx`, `cy`, `r`.
#[derive(Clone, Debug, PartialEq)]
pub struct RadialGradient {
    pub focal: Circle,
    pub outer: Circle,
    pub stops: Stops,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Circle {
    pub center: [f32; 2],
    pub radius: f32,
}

/// A gradient's colors and how they go on past both ends.
#[derive(Clone, Debug, PartialEq)]
pub struct Stops {
    /// From the gradient's space to the picture's pixels: `[a, b, c, d,
    /// e, f]` takes `(x, y)` to `(a*x + c*y + e, b*x + d*y + f)`.
    pub transform: [f32; 6],
    pub past_ends: PastEnds,
    /// Offsets from 0 to 1, in order, each with its color.
    pub stops: Vec<(f32, Color_Straight_Srgb_4xU8_RGBA)>,
}

/// What a gradient shows past its two ends (SVG's `spreadMethod`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PastEnds {
    /// The end colors go on (`pad`).
    Pad,
    /// The colors start again (`repeat`).
    Repeat,
    /// The colors go back and forth (`reflect`).
    Reflect,
}

/// A group of commands drawn together.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    /// How much of the group shows, 0 to 1, applied once to all of it:
    /// two of its shapes that overlap do not show through each other.
    pub opacity: f32,
    /// Only what is inside this shape shows; `None` shows all.
    pub clip: Option<Shape>,
}

/// Why bytes are not an outlines picture this program can draw.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OutlinesError {
    /// The bytes don't start with `GGOL`: they are something else.
    NotOutlines,
    /// Written by a newer (or older) TurboDot than this program's.
    Version(u16),
    /// The bytes hold a kind of record this program does not know, and
    /// which it may not skip: a newer TurboDot wrote them.
    NewerRecord(u8),
    /// The bytes stop in the middle, or name a step that does not exist.
    Damaged(&'static str),
}

impl std::fmt::Display for OutlinesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutlinesError::NotOutlines => write!(f, "these bytes are not gogo outlines (they don't start with `GGOL`)"),
            OutlinesError::Version(v) => write!(f, "gogo outlines of version {v}; this program reads version {VERSION} — build it again"),
            OutlinesError::NewerRecord(kind) => write!(f, "gogo outlines with a record of kind {kind}, which this program does not draw — build it again with a newer TurboDot"),
            OutlinesError::Damaged(what) => write!(f, "damaged gogo outlines: {what}"),
        }
    }
}

impl std::error::Error for OutlinesError {}

// Kinds of records. Their numbers are the format: never change one.
const RECORD_FILL: u8 = 1;
const RECORD_GROUP: u8 = 2;
const RECORD_END: u8 = 3;
const RECORD_PIXELS: u8 = 4;
const RECORD_PART: u8 = 5;
const RECORD_TRACK: u8 = 6;
const RECORD_STROKE: u8 = 7;
/// The picture's `Outlines::accessibility_name`, as UTF-8. The first
/// record of a picture that has one, so `accessibility_name_of` finds
/// it without reading a shape.
const RECORD_NAME: u8 = 8;
/// The most bytes of a picture's `accessibility_name` that are kept.
pub const MAX_NAME_BYTES: usize = 1024;
const STROKE_KEEPS_WIDTH: u8 = 1;
/// The most dashes and gaps one stroke may list.
pub const MAX_DASHES: usize = 64;
/// A record's mark: a program that does not know the record's kind skips
/// it and draws the rest.
const RECORD_MAY_SKIP: u8 = 1;
const PAINT_SOLID: u8 = 0;
const PAINT_LINEAR: u8 = 1;
const PAINT_RADIAL: u8 = 2;
const PAINT_CURRENT: u8 = 3;
const PAINT_TRACKED: u8 = 4;
const KEY_COLOR_WRITTEN: u8 = 0;
const KEY_COLOR_CURRENT: u8 = 1;
const SHAPE_EVEN_ODD: u8 = 1;
const SHAPE_CRISP: u8 = 2;
const MOTION_NONE: u8 = 0;
const MOTION_ENDS: u8 = 1;
const MOTION_NEVER_ENDS: u8 = 2;
const MOTION_LOOPS: u8 = 3;
/// How many bytes say how long the motion lasts, after a picture's size:
/// a kind and two times.
const MOTION_END_BYTES: usize = 9;
const KEYS_PART_TRANSFORM: u8 = 1;
const KEYS_PART_OPACITY: u8 = 2;
const KEYS_STROKE_DASH_OFFSET: u8 = 3;
const KEYS_PAINT_COLOR: u8 = 4;
const KEYS_PAINT_OPACITY: u8 = 5;
const KEYS_FILL_POINTS: u8 = 6;
const KEYS_STROKE_POINTS: u8 = 7;
const KEYS_STROKE_WIDTH: u8 = 8;
const KEYS_STROKE_DASHES: u8 = 9;
const EASING_LINEAR: u8 = 0;
const EASING_BEZIER: u8 = 1;
const EASING_STEPS: u8 = 2;
const STEP_TRANSLATE: u8 = 0;
const STEP_SCALE: u8 = 1;
const STEP_ROTATE: u8 = 2;
const STEP_SKEW_X: u8 = 3;
const STEP_SKEW_Y: u8 = 4;
const STEP_MATRIX: u8 = 5;

/// Where a picture's own size starts in its bytes: after `GGOL`, the
/// version and two spare bytes.
const SIZE_AT: usize = 8;

impl Outlines {
    /// A picture that holds no animation.
    pub fn still(size: [f32; 2], commands: Vec<Command>) -> Outlines {
        Outlines { size, commands, motion: Motion::default(), accessibility_name: None }
    }

    /// How long a play of the picture's motion lasts, or `None` for a
    /// picture with no track.
    pub fn motion_end(&self) -> Option<MotionEnd> {
        if self.motion.tracks.is_empty() {
            return None;
        }
        Some(match (self.motion.end(), self.motion.loops()) {
            (Some(end), _) => MotionEnd::At(end),
            (None, Some((from, every))) => MotionEnd::Loops { from, every },
            (None, None) => MotionEnd::Never,
        })
    }

    /// The picture as bytes: what a program carries.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::with_capacity(64);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        put_f32s(&mut out, &self.size);
        let (kind, times): (u8, [f32; 2]) = match self.motion_end() {
            None => (MOTION_NONE, [0.0, 0.0]),
            Some(MotionEnd::At(end)) => (MOTION_ENDS, [end.0, 0.0]),
            Some(MotionEnd::Loops { from, every }) => (MOTION_LOOPS, [from.0, every.0]),
            Some(MotionEnd::Never) => (MOTION_NEVER_ENDS, [0.0, 0.0]),
        };
        out.push(kind);
        put_f32s(&mut out, &times);
        if let Some(name) = &self.accessibility_name {
            // Cut where a letter ends.
            let kept: usize = (0..=name.len().min(MAX_NAME_BYTES)).rev().find(|at| name.is_char_boundary(*at)).unwrap_or(0);
            put_record(&mut out, RECORD_NAME, RECORD_MAY_SKIP, |out| out.extend_from_slice(&name.as_bytes()[..kept]));
        }
        for c in &self.commands {
            match c {
                Command::Fill(fill) => put_record(&mut out, RECORD_FILL, 0, |out| {
                    put_shape(out, &fill.shape);
                    put_paint(out, &fill.paint);
                }),
                Command::Stroke(stroke) => put_record(&mut out, RECORD_STROKE, 0, |out| {
                    put_shape(out, &stroke.shape);
                    put_paint(out, &stroke.paint);
                    put_f32s(out, &[stroke.width, stroke.miter_limit, stroke.dash_offset]);
                    out.push(match stroke.cap {
                        Cap::Butt => 0,
                        Cap::Round => 1,
                        Cap::Square => 2,
                    });
                    out.push(match stroke.join {
                        Join::Miter => 0,
                        Join::Round => 1,
                        Join::Bevel => 2,
                    });
                    out.push(if stroke.keeps_width { STROKE_KEEPS_WIDTH } else { 0 });
                    out.extend_from_slice(&(stroke.dashes.len() as u16).to_le_bytes());
                    put_f32s(out, &stroke.dashes);
                }),
                Command::Group(g) => put_record(&mut out, RECORD_GROUP, 0, |out| {
                    put_f32s(out, &[g.opacity]);
                    match &g.clip {
                        Some(shape) => {
                            out.push(1);
                            put_shape(out, shape);
                        }
                        None => out.push(0),
                    }
                }),
                Command::Part(id) => put_record(&mut out, RECORD_PART, 0, |out| {
                    // A part's facts go where its commands start, so the
                    // bytes need no list to keep in step with them.
                    if let Some(part) = self.motion.parts.get(id.index()) {
                        put_part(out, part);
                    }
                }),
                Command::End => put_record(&mut out, RECORD_END, 0, |_| {}),
                Command::Pixels(sizes) => put_record(&mut out, RECORD_PIXELS, 0, |out| {
                    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
                    for pixels in sizes {
                        out.extend_from_slice(&pixels.size[0].to_le_bytes());
                        out.extend_from_slice(&pixels.size[1].to_le_bytes());
                        out.extend_from_slice(&pixels.rgba);
                    }
                }),
            }
        }
        for track in &self.motion.tracks {
            put_record(&mut out, RECORD_TRACK, RECORD_MAY_SKIP, |out| put_track(out, track));
        }
        out
    }

    /// Reads bytes `to_bytes` wrote.
    ///
    /// Returns the picture, or why the bytes are not one this program can
    /// draw.
    pub fn from_bytes(bytes: &[u8]) -> Result<Outlines, OutlinesError> {
        let mut r: Reader = Reader::after_version(bytes)?;
        let size = [r.f32()?, r.f32()?];
        r.take(MOTION_END_BYTES)?;
        let mut commands: Vec<Command> = Vec::new();
        let mut motion: Motion = Motion::default();
        let mut accessibility_name: Option<String> = None;
        let mut open: usize = 0;
        while r.at < bytes.len() {
            let (kind, marks): (u8, u8) = (r.u8()?, r.u8()?);
            let length: usize = r.u32()? as usize;
            let mut record: Reader = Reader { bytes: r.take(length)?, at: 0 };
            match kind {
                RECORD_FILL => {
                    let shape = record.shape()?;
                    let paint = record.paint()?;
                    commands.push(Command::Fill(Fill { shape, paint }));
                }
                RECORD_STROKE => {
                    let shape = record.shape()?;
                    let paint = record.paint()?;
                    let (width, miter_limit, dash_offset): (f32, f32, f32) = (record.f32()?, record.f32()?, record.f32()?);
                    let cap = match record.u8()? {
                        0 => Cap::Butt,
                        1 => Cap::Round,
                        2 => Cap::Square,
                        _ => return Err(OutlinesError::Damaged("an unknown end of a line")),
                    };
                    let join = match record.u8()? {
                        0 => Join::Miter,
                        1 => Join::Round,
                        2 => Join::Bevel,
                        _ => return Err(OutlinesError::Damaged("an unknown corner of a line")),
                    };
                    let keeps_width: bool = record.u8()? & STROKE_KEEPS_WIDTH != 0;
                    let count: usize = record.u16()? as usize;
                    if count > MAX_DASHES {
                        return Err(OutlinesError::Damaged("more dashes than a line may have"));
                    }
                    let mut dashes: Vec<f32> = Vec::with_capacity(count);
                    for _ in 0..count {
                        dashes.push(record.f32()?);
                    }
                    commands.push(Command::Stroke(Stroke { shape, paint, width, cap, join, miter_limit, dashes, dash_offset, keeps_width }));
                }
                RECORD_GROUP => {
                    let opacity = record.f32()?;
                    let clip = match record.u8()? {
                        0 => None,
                        1 => Some(record.shape()?),
                        _ => return Err(OutlinesError::Damaged("a group's clip is neither none nor a shape")),
                    };
                    open += 1;
                    commands.push(Command::Group(Group { opacity, clip }));
                }
                RECORD_PART => {
                    if motion.parts.len() >= MAX_PARTS {
                        return Err(OutlinesError::Damaged("more parts than a picture may have"));
                    }
                    open += 1;
                    commands.push(Command::Part(PartId(motion.parts.len() as u16)));
                    motion.parts.push(record.part()?);
                }
                RECORD_END => {
                    if open == 0 {
                        return Err(OutlinesError::Damaged("an end with no group to end"));
                    }
                    open -= 1;
                    commands.push(Command::End);
                }
                RECORD_PIXELS => {
                    let count: usize = record.u16()? as usize;
                    let mut sizes: Vec<Pixels> = Vec::with_capacity(count.min(16));
                    for _ in 0..count {
                        let size: [u32; 2] = [record.u32()?, record.u32()?];
                        let bytes: usize = (size[0] as usize).checked_mul(size[1] as usize).and_then(|n| n.checked_mul(4)).ok_or(OutlinesError::Damaged("pixels too many to count"))?;
                        sizes.push(Pixels { size, rgba: record.take(bytes)?.to_vec() });
                    }
                    if sizes.is_empty() {
                        return Err(OutlinesError::Damaged("pixels at no size"));
                    }
                    commands.push(Command::Pixels(sizes));
                }
                RECORD_TRACK => {
                    if motion.tracks.len() >= MAX_TRACKS {
                        return Err(OutlinesError::Damaged("more tracks than a picture may have"));
                    }
                    // A track that moves something this program does not
                    // know is left out: the rest of the picture still plays.
                    if let Some(track) = record.track()? {
                        motion.tracks.push(track);
                    }
                }
                RECORD_NAME => accessibility_name = Some(std::str::from_utf8(record.bytes).map_err(|_| OutlinesError::Damaged("a name that is no text"))?.to_string()),
                _ if marks & RECORD_MAY_SKIP != 0 => {}
                _ => return Err(OutlinesError::NewerRecord(kind)),
            }
            if open > MAX_NESTING {
                return Err(OutlinesError::Damaged("groups deeper in each other than a picture may have"));
            }
        }
        if open != 0 {
            return Err(OutlinesError::Damaged("a group with no end"));
        }
        if commands.len() > 1 && commands.iter().any(|c| matches!(c, Command::Pixels(_))) {
            return Err(OutlinesError::Damaged("pixels with other commands"));
        }
        let parts: usize = motion.parts.len();
        let strokes: usize = commands.iter().filter(|c| matches!(c, Command::Stroke(_))).count();
        let fills: usize = commands.iter().filter(|c| matches!(c, Command::Fill(_))).count();
        let is_of_the_picture = |track: &MotionTrack| match &track.keys {
            TrackKeys::PartTransform(part, _) | TrackKeys::PartOpacity(part, _) => part.index() < parts,
            TrackKeys::StrokeDashOffset(stroke, _) | TrackKeys::StrokeWidth(stroke, _) => stroke.index() < strokes,
            TrackKeys::StrokePoints(stroke, keys) | TrackKeys::StrokeDashes(stroke, keys) => stroke.index() < strokes && keys.windows(2).all(|pair| pair[0].value.len() == pair[1].value.len()),
            TrackKeys::FillPoints(fill, keys) => fill.index() < fills && keys.windows(2).all(|pair| pair[0].value.len() == pair[1].value.len()),
            TrackKeys::PaintColor(paint, _) | TrackKeys::PaintOpacity(paint, _) => paint.index() < MAX_PAINTS,
        };
        if !motion.tracks.iter().all(is_of_the_picture) {
            return Err(OutlinesError::Damaged("a track of a part, a shape or a paint the picture does not have"));
        }
        Ok(Outlines { size, commands, motion, accessibility_name })
    }

    /// Reads only the picture's `accessibility_name`, without reading
    /// its shapes.
    ///
    /// Needed so a page's runtime can name each picture to a screen
    /// reader from the bytes' first few: the name is the first record.
    ///
    /// Returns `None` for a picture with no name.
    pub fn accessibility_name_of(bytes: &[u8]) -> Result<Option<&str>, OutlinesError> {
        let mut r: Reader = Reader::after_version(bytes)?;
        r.take(8 + MOTION_END_BYTES)?;
        if r.at >= bytes.len() {
            return Ok(None);
        }
        let (kind, _marks): (u8, u8) = (r.u8()?, r.u8()?);
        let length: usize = r.u32()? as usize;
        if kind != RECORD_NAME {
            return Ok(None);
        }
        std::str::from_utf8(r.take(length)?).map(Some).map_err(|_| OutlinesError::Damaged("a name that is no text"))
    }

    /// Reads only the picture's own size: what layout needs, without
    /// reading its shapes.
    pub fn size_of(bytes: &[u8]) -> Result<[f32; 2], OutlinesError> {
        let mut r: Reader = Reader::after_version(bytes)?;
        Ok([r.f32()?, r.f32()?])
    }

    /// Reads only how long a play of the picture's motion lasts, without
    /// reading its shapes.
    ///
    /// Needed so a page's runtime knows when a picture's motion ends, and
    /// that a still picture has none, from the bytes' first few alone.
    ///
    /// Returns `None` for a picture with no track.
    pub fn motion_end_of(bytes: &[u8]) -> Result<Option<MotionEnd>, OutlinesError> {
        let mut r: Reader = Reader::after_version(bytes)?;
        r.take(8)?;
        let kind: u8 = r.u8()?;
        let times: [f32; 2] = [r.f32()?, r.f32()?];
        match kind {
            MOTION_NONE => Ok(None),
            MOTION_ENDS => Ok(Some(MotionEnd::At(Seconds(times[0])))),
            MOTION_LOOPS => Ok(Some(MotionEnd::Loops { from: Seconds(times[0]), every: Seconds(times[1]) })),
            MOTION_NEVER_ENDS => Ok(Some(MotionEnd::Never)),
            _ => Err(OutlinesError::Damaged("an unknown kind of motion end")),
        }
    }

    /// Whether `bytes` start like an outlines picture (any version).
    pub fn is_outlines(bytes: &[u8]) -> bool {
        bytes.len() >= 4 && bytes[..4] == MAGIC
    }
}

fn put_f32s(out: &mut Vec<u8>, values: &[f32]) {
    for v in values {
        out.extend_from_slice(&v.to_le_bytes());
    }
}

/// Writes one record: its kind, its marks, its length, then what `fill`
/// writes.
fn put_record(out: &mut Vec<u8>, kind: u8, marks: u8, fill: impl FnOnce(&mut Vec<u8>)) {
    out.extend_from_slice(&[kind, marks, 0, 0, 0, 0]);
    let start: usize = out.len();
    fill(out);
    let length: u32 = (out.len() - start) as u32;
    out[start - 4..start].copy_from_slice(&length.to_le_bytes());
}

fn put_shape(out: &mut Vec<u8>, shape: &Shape) {
    let mut flags: u8 = 0;
    if shape.even_odd {
        flags |= SHAPE_EVEN_ODD;
    }
    if shape.crisp {
        flags |= SHAPE_CRISP;
    }
    out.push(flags);
    out.extend_from_slice(&(shape.path.verbs.len() as u32).to_le_bytes());
    out.extend_from_slice(&(shape.path.points.len() as u32).to_le_bytes());
    out.extend(shape.path.verbs.iter().map(|v| match v {
        Verb::Move => 0u8,
        Verb::Line => 1,
        Verb::Quad => 2,
        Verb::Cubic => 3,
        Verb::Close => 4,
    }));
    for p in &shape.path.points {
        put_f32s(out, p);
    }
}

/// Writes a color of a paint that tracks change: one byte that says
/// whether it is written, then a written color's four.
fn put_key_color(out: &mut Vec<u8>, color: KeyColor) {
    match color {
        KeyColor::Written(written) => {
            out.push(KEY_COLOR_WRITTEN);
            out.extend_from_slice(&written.0);
        }
        KeyColor::Current => out.push(KEY_COLOR_CURRENT),
    }
}

fn put_paint(out: &mut Vec<u8>, paint: &Paint) {
    match paint {
        Paint::Solid(c) => {
            out.push(PAINT_SOLID);
            out.extend_from_slice(&c.0);
        }
        Paint::Linear(g) => {
            out.push(PAINT_LINEAR);
            put_f32s(out, &g.start);
            put_f32s(out, &g.end);
            put_stops(out, &g.stops);
        }
        Paint::Radial(g) => {
            out.push(PAINT_RADIAL);
            put_f32s(out, &[g.focal.center[0], g.focal.center[1], g.focal.radius, g.outer.center[0], g.outer.center[1], g.outer.radius]);
            put_stops(out, &g.stops);
        }
        Paint::Current { opacity } => {
            out.push(PAINT_CURRENT);
            put_f32s(out, &[*opacity]);
        }
        Paint::Tracked { paint, color, opacity } => {
            out.push(PAINT_TRACKED);
            out.extend_from_slice(&paint.0.to_le_bytes());
            put_key_color(out, *color);
            put_f32s(out, &[*opacity]);
        }
    }
}

fn put_stops(out: &mut Vec<u8>, stops: &Stops) {
    put_f32s(out, &stops.transform);
    out.push(match stops.past_ends {
        PastEnds::Pad => 0,
        PastEnds::Repeat => 1,
        PastEnds::Reflect => 2,
    });
    out.extend_from_slice(&(stops.stops.len() as u16).to_le_bytes());
    for (offset, color) in &stops.stops {
        put_f32s(out, &[*offset]);
        out.extend_from_slice(&color.0);
    }
}

fn put_part(out: &mut Vec<u8>, part: &Part) {
    out.extend_from_slice(&(part.id.len() as u16).to_le_bytes());
    out.extend_from_slice(part.id.as_bytes());
    put_f32s(out, &part.to_parent.0);
    put_f32s(out, &part.origin);
    put_f32s(out, &part.rest_transform.0);
    put_f32s(out, &[part.rest_opacity]);
    put_f32s(out, &part.turns_about);
}

fn put_track(out: &mut Vec<u8>, track: &MotionTrack) {
    let timing: &Timing = &track.timing;
    // No time for a track that starts once.
    put_f32s(out, &[timing.length.0, timing.delay.0, timing.repeats, timing.starts_again_every.map_or(0.0, |every| every.0)]);
    out.push(match timing.direction {
        Direction::Forward => 0,
        Direction::Backward => 1,
        Direction::ThereAndBack => 2,
        Direction::BackAndThere => 3,
    });
    out.push(match timing.outside {
        Outside::Rest => 0,
        Outside::HoldEnd => 1,
        Outside::HoldStart => 2,
        Outside::HoldBoth => 3,
    });
    match &track.keys {
        TrackKeys::PartTransform(part, keys) => {
            out.push(KEYS_PART_TRANSFORM);
            out.extend_from_slice(&part.0.to_le_bytes());
            out.extend_from_slice(&(keys.len() as u32).to_le_bytes());
            for key in keys {
                put_key_start(out, key.at, key.easing);
                out.extend_from_slice(&(key.value.len() as u16).to_le_bytes());
                for step in &key.value {
                    match step {
                        TransformStep::Translate(x, y) => {
                            out.push(STEP_TRANSLATE);
                            put_f32s(out, &[*x, *y]);
                        }
                        TransformStep::Scale(x, y) => {
                            out.push(STEP_SCALE);
                            put_f32s(out, &[*x, *y]);
                        }
                        TransformStep::Rotate(degrees) => {
                            out.push(STEP_ROTATE);
                            put_f32s(out, &[*degrees]);
                        }
                        TransformStep::SkewX(degrees) => {
                            out.push(STEP_SKEW_X);
                            put_f32s(out, &[*degrees]);
                        }
                        TransformStep::SkewY(degrees) => {
                            out.push(STEP_SKEW_Y);
                            put_f32s(out, &[*degrees]);
                        }
                        TransformStep::Matrix(affine) => {
                            out.push(STEP_MATRIX);
                            put_f32s(out, &affine.0);
                        }
                    }
                }
            }
        }
        TrackKeys::PaintColor(PaintId(id), keys) => {
            out.push(KEYS_PAINT_COLOR);
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&(keys.len() as u32).to_le_bytes());
            for key in keys {
                put_key_start(out, key.at, key.easing);
                put_key_color(out, key.value);
            }
        }
        TrackKeys::FillPoints(FillId(id), keys) | TrackKeys::StrokePoints(StrokeId(id), keys) | TrackKeys::StrokeDashes(StrokeId(id), keys) => {
            out.push(match track.keys {
                TrackKeys::FillPoints(..) => KEYS_FILL_POINTS,
                TrackKeys::StrokePoints(..) => KEYS_STROKE_POINTS,
                _ => KEYS_STROKE_DASHES,
            });
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&(keys.len() as u32).to_le_bytes());
            for key in keys {
                put_key_start(out, key.at, key.easing);
                out.extend_from_slice(&(key.value.len() as u32).to_le_bytes());
                put_f32s(out, &key.value);
            }
        }
        TrackKeys::PartOpacity(PartId(id), keys) | TrackKeys::StrokeDashOffset(StrokeId(id), keys) | TrackKeys::PaintOpacity(PaintId(id), keys) | TrackKeys::StrokeWidth(StrokeId(id), keys) => {
            out.push(match track.keys {
                TrackKeys::PartOpacity(..) => KEYS_PART_OPACITY,
                TrackKeys::StrokeDashOffset(..) => KEYS_STROKE_DASH_OFFSET,
                TrackKeys::StrokeWidth(..) => KEYS_STROKE_WIDTH,
                _ => KEYS_PAINT_OPACITY,
            });
            out.extend_from_slice(&id.to_le_bytes());
            out.extend_from_slice(&(keys.len() as u32).to_le_bytes());
            for key in keys {
                put_key_start(out, key.at, key.easing);
                put_f32s(out, &[key.value]);
            }
        }
    }
}

/// Writes where a key is and how the time to the next key is spent: what
/// every key starts with, before its value.
fn put_key_start(out: &mut Vec<u8>, at: f32, easing: KeyEasing) {
    put_f32s(out, &[at]);
    match easing {
        KeyEasing::Linear => out.push(EASING_LINEAR),
        KeyEasing::Bezier(points) => {
            out.push(EASING_BEZIER);
            put_f32s(out, &points);
        }
        KeyEasing::Steps(count, place) => {
            out.push(EASING_STEPS);
            out.extend_from_slice(&count.to_le_bytes());
            out.push(match place {
                StepPlace::Start => 0,
                StepPlace::End => 1,
                StepPlace::Neither => 2,
                StepPlace::Both => 3,
            });
        }
    }
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    /// A reader at a picture's own size, once the bytes are known to be
    /// outlines of this crate's version.
    fn after_version(bytes: &'a [u8]) -> Result<Reader<'a>, OutlinesError> {
        if bytes.len() < 4 || bytes[..4] != MAGIC {
            return Err(OutlinesError::NotOutlines);
        }
        let mut r = Reader { bytes, at: 4 };
        let version = r.u16()?;
        if version != VERSION {
            return Err(OutlinesError::Version(version));
        }
        r.at = SIZE_AT;
        Ok(r)
    }

    fn take(&mut self, n: usize) -> Result<&'a [u8], OutlinesError> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.bytes.len()).ok_or(OutlinesError::Damaged("the bytes stop in the middle"))?;
        let out = &self.bytes[self.at..end];
        self.at = end;
        Ok(out)
    }

    fn u8(&mut self) -> Result<u8, OutlinesError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, OutlinesError> {
        let b = self.take(2)?;
        Ok(u16::from_le_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, OutlinesError> {
        let b = self.take(4)?;
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn f32(&mut self) -> Result<f32, OutlinesError> {
        let b = self.take(4)?;
        Ok(f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
    }

    fn affine(&mut self) -> Result<Affine, OutlinesError> {
        let mut numbers = [0f32; 6];
        for n in &mut numbers {
            *n = self.f32()?;
        }
        Ok(Affine(numbers))
    }

    fn color(&mut self) -> Result<Color_Straight_Srgb_4xU8_RGBA, OutlinesError> {
        let b = self.take(4)?;
        Ok(Color_Straight_Srgb_4xU8_RGBA([b[0], b[1], b[2], b[3]]))
    }

    fn shape(&mut self) -> Result<Shape, OutlinesError> {
        let flags = self.u8()?;
        let verb_count = self.u32()? as usize;
        let point_count = self.u32()? as usize;
        // Each count is bounded by the bytes left, so damaged counts
        // can't ask for more memory than the file has.
        if verb_count > self.bytes.len() - self.at || point_count > (self.bytes.len() - self.at) / 8 {
            return Err(OutlinesError::Damaged("a path longer than the bytes"));
        }
        let mut verbs: Vec<Verb> = Vec::with_capacity(verb_count);
        let mut needed: usize = 0;
        for &b in self.take(verb_count)? {
            let verb = match b {
                0 => Verb::Move,
                1 => Verb::Line,
                2 => Verb::Quad,
                3 => Verb::Cubic,
                4 => Verb::Close,
                _ => return Err(OutlinesError::Damaged("an unknown path step")),
            };
            needed += verb.points();
            verbs.push(verb);
        }
        if needed != point_count {
            return Err(OutlinesError::Damaged("a path's steps and points don't match"));
        }
        let mut points: Vec<[f32; 2]> = Vec::with_capacity(point_count);
        for _ in 0..point_count {
            points.push([self.f32()?, self.f32()?]);
        }
        Ok(Shape { path: Path { verbs, points }, even_odd: flags & SHAPE_EVEN_ODD != 0, crisp: flags & SHAPE_CRISP != 0 })
    }

    fn key_color(&mut self) -> Result<KeyColor, OutlinesError> {
        match self.u8()? {
            KEY_COLOR_WRITTEN => Ok(KeyColor::Written(self.color()?)),
            KEY_COLOR_CURRENT => Ok(KeyColor::Current),
            _ => Err(OutlinesError::Damaged("an unknown kind of color in a paint that tracks change")),
        }
    }

    fn paint(&mut self) -> Result<Paint, OutlinesError> {
        match self.u8()? {
            PAINT_SOLID => Ok(Paint::Solid(self.color()?)),
            PAINT_LINEAR => {
                let start = [self.f32()?, self.f32()?];
                let end = [self.f32()?, self.f32()?];
                Ok(Paint::Linear(LinearGradient { start, end, stops: self.stops()? }))
            }
            PAINT_RADIAL => {
                let focal = Circle { center: [self.f32()?, self.f32()?], radius: self.f32()? };
                let outer = Circle { center: [self.f32()?, self.f32()?], radius: self.f32()? };
                Ok(Paint::Radial(RadialGradient { focal, outer, stops: self.stops()? }))
            }
            PAINT_CURRENT => Ok(Paint::Current { opacity: self.f32()? }),
            PAINT_TRACKED => {
                let paint = PaintId(self.u16()?);
                if paint.index() >= MAX_PAINTS {
                    return Err(OutlinesError::Damaged("more paints that tracks change than a picture may have"));
                }
                Ok(Paint::Tracked { paint, color: self.key_color()?, opacity: self.f32()? })
            }
            _ => Err(OutlinesError::Damaged("an unknown paint")),
        }
    }

    fn stops(&mut self) -> Result<Stops, OutlinesError> {
        let mut transform = [0f32; 6];
        for t in &mut transform {
            *t = self.f32()?;
        }
        let past_ends = match self.u8()? {
            0 => PastEnds::Pad,
            1 => PastEnds::Repeat,
            2 => PastEnds::Reflect,
            _ => return Err(OutlinesError::Damaged("an unknown way past a gradient's ends")),
        };
        let count = self.u16()? as usize;
        let mut stops = Vec::with_capacity(count.min(256));
        for _ in 0..count {
            stops.push((self.f32()?, self.color()?));
        }
        Ok(Stops { transform, past_ends, stops })
    }

    fn part(&mut self) -> Result<Part, OutlinesError> {
        let id_length: usize = self.u16()? as usize;
        let id: String = std::str::from_utf8(self.take(id_length)?).map_err(|_| OutlinesError::Damaged("a part's name is not text"))?.to_string();
        Ok(Part { id, to_parent: self.affine()?, origin: [self.f32()?, self.f32()?], rest_transform: self.affine()?, rest_opacity: self.f32()?, turns_about: [self.f32()?, self.f32()?] })
    }

    /// Reads one track.
    ///
    /// Returns `None` for a track that moves something this program does
    /// not know.
    fn track(&mut self) -> Result<Option<MotionTrack>, OutlinesError> {
        let (length, delay, repeats, again): (f32, f32, f32, f32) = (self.f32()?, self.f32()?, self.f32()?, self.f32()?);
        let direction = match self.u8()? {
            0 => Direction::Forward,
            1 => Direction::Backward,
            2 => Direction::ThereAndBack,
            3 => Direction::BackAndThere,
            _ => return Err(OutlinesError::Damaged("an unknown direction of a track")),
        };
        let outside = match self.u8()? {
            0 => Outside::Rest,
            1 => Outside::HoldEnd,
            2 => Outside::HoldStart,
            3 => Outside::HoldBoth,
            _ => return Err(OutlinesError::Damaged("an unknown way a track holds its ends")),
        };
        let timing = Timing { length: Seconds(length), delay: Seconds(delay), repeats, direction, outside, starts_again_every: (again > 0.0).then_some(Seconds(again)) };
        let moved: u8 = self.u8()?;
        if !(KEYS_PART_TRANSFORM..=KEYS_STROKE_DASHES).contains(&moved) {
            return Ok(None);
        }
        let id: u16 = self.u16()?;
        let part = PartId(id);
        let count: usize = self.u32()? as usize;
        if count > MAX_KEYS {
            return Err(OutlinesError::Damaged("more keys than a track may have"));
        }
        let keys: TrackKeys = if matches!(moved, KEYS_FILL_POINTS | KEYS_STROKE_POINTS | KEYS_STROKE_DASHES) {
            let mut keys: Vec<Key<Vec<f32>>> = Vec::with_capacity(count);
            for _ in 0..count {
                let (at, easing) = self.key_start()?;
                let numbers: usize = self.u32()? as usize;
                if numbers > MAX_KEY_NUMBERS {
                    return Err(OutlinesError::Damaged("more numbers than a key may have"));
                }
                let mut value: Vec<f32> = Vec::with_capacity(numbers);
                for _ in 0..numbers {
                    value.push(self.f32()?);
                }
                keys.push(Key { at, easing, value });
            }
            match moved {
                KEYS_FILL_POINTS => TrackKeys::FillPoints(FillId(id), keys),
                KEYS_STROKE_POINTS => TrackKeys::StrokePoints(StrokeId(id), keys),
                _ => TrackKeys::StrokeDashes(StrokeId(id), keys),
            }
        } else if moved == KEYS_PAINT_COLOR {
            let mut keys: Vec<Key<KeyColor>> = Vec::with_capacity(count);
            for _ in 0..count {
                let (at, easing) = self.key_start()?;
                keys.push(Key { at, easing, value: self.key_color()? });
            }
            TrackKeys::PaintColor(PaintId(id), keys)
        } else if moved != KEYS_PART_TRANSFORM {
            let mut keys: Vec<Key<f32>> = Vec::with_capacity(count);
            for _ in 0..count {
                let (at, easing) = self.key_start()?;
                keys.push(Key { at, easing, value: self.f32()? });
            }
            match moved {
                KEYS_PART_OPACITY => TrackKeys::PartOpacity(part, keys),
                KEYS_STROKE_DASH_OFFSET => TrackKeys::StrokeDashOffset(StrokeId(id), keys),
                KEYS_STROKE_WIDTH => TrackKeys::StrokeWidth(StrokeId(id), keys),
                _ => TrackKeys::PaintOpacity(PaintId(id), keys),
            }
        } else {
            let mut keys: Vec<Key<Vec<TransformStep>>> = Vec::with_capacity(count);
            for _ in 0..count {
                let (at, easing) = self.key_start()?;
                let steps: usize = self.u16()? as usize;
                if steps > MAX_STEPS {
                    return Err(OutlinesError::Damaged("more steps than a key's transform may have"));
                }
                let mut value: Vec<TransformStep> = Vec::with_capacity(steps);
                for _ in 0..steps {
                    value.push(match self.u8()? {
                        STEP_TRANSLATE => TransformStep::Translate(self.f32()?, self.f32()?),
                        STEP_SCALE => TransformStep::Scale(self.f32()?, self.f32()?),
                        STEP_ROTATE => TransformStep::Rotate(self.f32()?),
                        STEP_SKEW_X => TransformStep::SkewX(self.f32()?),
                        STEP_SKEW_Y => TransformStep::SkewY(self.f32()?),
                        STEP_MATRIX => TransformStep::Matrix(self.affine()?),
                        _ => return Err(OutlinesError::Damaged("an unknown step of a transform")),
                    });
                }
                keys.push(Key { at, easing, value });
            }
            TrackKeys::PartTransform(part, keys)
        };
        Ok(Some(MotionTrack { timing, keys }))
    }

    fn key_start(&mut self) -> Result<(f32, KeyEasing), OutlinesError> {
        let at: f32 = self.f32()?;
        let easing = match self.u8()? {
            EASING_LINEAR => KeyEasing::Linear,
            EASING_BEZIER => KeyEasing::Bezier([self.f32()?, self.f32()?, self.f32()?, self.f32()?]),
            EASING_STEPS => {
                let count: u32 = self.u32()?;
                KeyEasing::Steps(
                    count,
                    match self.u8()? {
                        0 => StepPlace::Start,
                        1 => StepPlace::End,
                        2 => StepPlace::Neither,
                        3 => StepPlace::Both,
                        _ => return Err(OutlinesError::Damaged("an unknown place of a step")),
                    },
                )
            }
            _ => return Err(OutlinesError::Damaged("an unknown easing of a key")),
        };
        Ok((at, easing))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Path {
        Path { verbs: vec![Verb::Move, Verb::Line, Verb::Line, Verb::Line, Verb::Close], points: vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]] }
    }

    fn square_fill(paint: Paint) -> Command {
        Command::Fill(Fill { shape: Shape { path: square(), even_odd: false, crisp: false }, paint })
    }

    #[test]
    fn a_picture_reads_back_as_it_was_written() {
        let picture = Outlines::still(
            [16.0, 12.0],
            vec![
                Command::Group(Group { opacity: 0.5, clip: Some(Shape { path: square(), even_odd: true, crisp: false }) }),
                Command::Fill(Fill { shape: Shape { path: square(), even_odd: false, crisp: true }, paint: Paint::Solid(Color_Straight_Srgb_4xU8_RGBA([1, 2, 3, 4])) }),
                Command::Fill(Fill {
                    shape: Shape { path: square(), even_odd: false, crisp: false },
                    paint: Paint::Radial(RadialGradient {
                        focal: Circle { center: [1.0, 2.0], radius: 0.5 },
                        outer: Circle { center: [3.0, 4.0], radius: 5.0 },
                        stops: Stops { transform: [1.0, 0.0, 0.0, 2.0, 3.0, 4.0], past_ends: PastEnds::Reflect, stops: vec![(0.0, Color_Straight_Srgb_4xU8_RGBA([9, 9, 9, 255])), (1.0, Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 0]))] },
                    }),
                }),
                square_fill(Paint::Current { opacity: 0.75 }),
                Command::End,
            ],
        );
        let bytes = picture.to_bytes();
        assert_eq!(Outlines::from_bytes(&bytes), Ok(picture));
        assert_eq!(Outlines::size_of(&bytes), Ok([16.0, 12.0]));
        assert_eq!(Outlines::motion_end_of(&bytes), Ok(None), "a picture with no track has no motion");
    }

    fn moving() -> Outlines {
        let timing = |repeats: f32| Timing { length: Seconds(2.0), delay: Seconds(-0.5), repeats, direction: Direction::ThereAndBack, outside: Outside::HoldEnd, starts_again_every: None };
        Outlines {
            size: [8.0, 8.0],
            commands: vec![
                Command::Part(PartId(0)),
                square_fill(Paint::Current { opacity: 1.0 }),
                square_fill(Paint::Tracked { paint: PaintId(2), color: KeyColor::Written(Color_Straight_Srgb_4xU8_RGBA([9, 8, 7, 200])), opacity: 0.5 }),
                square_fill(Paint::Tracked { paint: PaintId(3), color: KeyColor::Current, opacity: 1.0 }),
                Command::Part(PartId(1)),
                square_fill(Paint::Solid(Color_Straight_Srgb_4xU8_RGBA([1, 2, 3, 255]))),
                Command::Stroke(Stroke {
                    shape: Shape { path: Path { verbs: vec![Verb::Move, Verb::Line], points: vec![[1.0, 1.0], [7.0, 1.0]] }, even_odd: false, crisp: true },
                    paint: Paint::Current { opacity: 0.5 },
                    width: 1.5,
                    cap: Cap::Round,
                    join: Join::Bevel,
                    miter_limit: 4.0,
                    dashes: vec![2.0, 1.0],
                    dash_offset: 0.5,
                    keeps_width: true,
                }),
                Command::End,
                Command::End,
            ],
            motion: Motion {
                parts: vec![
                    Part { id: "wheel".to_string(), to_parent: Affine::translate(1.0, 2.0), origin: [4.0, 4.0], rest_transform: Affine::IDENTITY, rest_opacity: 1.0, turns_about: [6.0, 7.0] },
                    Part { id: String::new(), to_parent: Affine::IDENTITY, origin: [0.0, 0.0], rest_transform: Affine::scale(2.0, 2.0), rest_opacity: 0.5, turns_about: [0.0, 0.0] },
                ],
                tracks: vec![
                    MotionTrack {
                        timing: timing(3.0),
                        keys: TrackKeys::PartTransform(
                            PartId(0),
                            vec![
                                Key { at: 0.0, easing: KeyEasing::EASE, value: vec![TransformStep::Translate(1.0, 2.0), TransformStep::Rotate(0.0), TransformStep::Scale(1.0, 1.0)] },
                                Key { at: 0.5, easing: KeyEasing::Steps(4, StepPlace::Start), value: vec![TransformStep::SkewX(3.0), TransformStep::SkewY(4.0)] },
                                Key { at: 1.0, easing: KeyEasing::Linear, value: vec![TransformStep::Matrix(Affine([1.0, 2.0, 3.0, 4.0, 5.0, 6.0]))] },
                            ],
                        ),
                    },
                    MotionTrack { timing: timing(1.0), keys: TrackKeys::PartOpacity(PartId(1), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: 0.0 }, Key { at: 1.0, easing: KeyEasing::Linear, value: 1.0 }]) },
                    MotionTrack { timing: timing(1.0), keys: TrackKeys::StrokeDashOffset(StrokeId(0), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: 3.0 }, Key { at: 1.0, easing: KeyEasing::EASE_IN, value: 0.0 }]) },
                    MotionTrack { timing: timing(1.0), keys: TrackKeys::PaintColor(PaintId(2), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: KeyColor::Written(Color_Straight_Srgb_4xU8_RGBA([255, 0, 0, 255])) }, Key { at: 1.0, easing: KeyEasing::EASE_IN, value: KeyColor::Current }]) },
                    MotionTrack { timing: timing(1.0), keys: TrackKeys::PaintOpacity(PaintId(2), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: 1.0 }, Key { at: 1.0, easing: KeyEasing::Linear, value: 0.25 }]) },
                    MotionTrack { timing: timing(1.0), keys: TrackKeys::FillPoints(FillId(1), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: vec![0.0; 8] }, Key { at: 1.0, easing: KeyEasing::Linear, value: vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0] }]) },
                    MotionTrack { timing: timing(1.0), keys: TrackKeys::StrokePoints(StrokeId(0), vec![Key { at: 0.0, easing: KeyEasing::EASE, value: vec![0.5; 8] }, Key { at: 1.0, easing: KeyEasing::Linear, value: vec![0.0; 8] }]) },
                    MotionTrack { timing: timing(1.0), keys: TrackKeys::StrokeWidth(StrokeId(0), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: 1.0 }, Key { at: 1.0, easing: KeyEasing::Linear, value: 3.0 }]) },
                    MotionTrack { timing: timing(1.0), keys: TrackKeys::StrokeDashes(StrokeId(0), vec![Key { at: 0.0, easing: KeyEasing::Linear, value: vec![1.0, 9.0] }, Key { at: 1.0, easing: KeyEasing::Linear, value: vec![9.0, 1.0] }]) },
                ],
            },
            accessibility_name: Some("A wheel that turns".to_string()),
        }
    }

    /// Red when a picture's words for a screen reader are lost in its
    /// bytes, are read only with its shapes, or are cut inside a letter.
    #[test]
    fn a_pictures_name_for_a_screen_reader_reads_back_without_its_shapes() {
        let bytes = moving().to_bytes();
        assert_eq!(Outlines::accessibility_name_of(&bytes), Ok(Some("A wheel that turns")));
        // The name is the first record: nothing after it is needed.
        let name_ends: usize = 4 + 4 + 8 + MOTION_END_BYTES + 6 + "A wheel that turns".len();
        assert_eq!(Outlines::accessibility_name_of(&bytes[..name_ends]), Ok(Some("A wheel that turns")));
        let unnamed = Outlines { accessibility_name: None, ..moving() };
        assert_eq!(Outlines::accessibility_name_of(&unnamed.to_bytes()), Ok(None));
        assert_eq!(Outlines::accessibility_name_of(&Outlines::still([1.0, 1.0], Vec::new()).to_bytes()), Ok(None), "a picture with nothing after its head");
        let long = Outlines { accessibility_name: Some("é".repeat(MAX_NAME_BYTES)), ..moving() };
        assert_eq!(Outlines::accessibility_name_of(&long.to_bytes()).map(|name| name.map(str::len)), Ok(Some(MAX_NAME_BYTES)), "cut at the most bytes, where a letter ends");
    }

    #[test]
    fn a_picture_that_moves_reads_back_with_its_parts_and_tracks() {
        let picture = moving();
        let bytes = picture.to_bytes();
        assert_eq!(Outlines::from_bytes(&bytes), Ok(picture));
        assert_eq!(Outlines::motion_end_of(&bytes), Ok(Some(MotionEnd::At(Seconds(5.5)))), "the longer track: three runs of 2 s that start half a second in");
        let mut ring = moving();
        ring.motion.tracks[1].timing.starts_again_every = Some(Seconds(7.5));
        let bytes = ring.to_bytes();
        assert_eq!(Outlines::from_bytes(&bytes), Ok(ring), "a track that starts again reads back with the time between two starts");
        assert_eq!(Outlines::motion_end_of(&bytes), Ok(Some(MotionEnd::Loops { from: Seconds(5.5), every: Seconds(7.5) })));
        let mut forever = moving();
        forever.motion.tracks[1].timing.repeats = f32::INFINITY;
        let bytes = forever.to_bytes();
        assert_eq!(Outlines::motion_end_of(&bytes), Ok(Some(MotionEnd::Loops { from: Seconds(5.5), every: Seconds(4.0) })), "the track of three runs ends at 5.5 s; the other goes there and back in 4 s");
        assert_eq!(Outlines::from_bytes(&bytes), Ok(forever));
    }

    /// The bytes of one record, as `to_bytes` writes one.
    fn record(kind: u8, marks: u8, payload: &[u8]) -> Vec<u8> {
        let mut out: Vec<u8> = vec![kind, marks];
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn a_record_of_an_unknown_kind_is_skipped_only_when_it_may_be() {
        let picture = moving();
        let mut bytes = picture.to_bytes();
        bytes.extend(record(200, RECORD_MAY_SKIP, &[1, 2, 3]));
        assert_eq!(Outlines::from_bytes(&bytes), Ok(picture.clone()), "a program that does not know a record it may skip draws the rest");
        let mut bytes = picture.to_bytes();
        bytes.extend(record(200, 0, &[1, 2, 3]));
        assert_eq!(Outlines::from_bytes(&bytes), Err(OutlinesError::NewerRecord(200)));
        // A track that moves something unknown: its timing, then a kind of
        // keys this crate does not write.
        let mut unknown_track: Vec<u8> = Vec::new();
        put_f32s(&mut unknown_track, &[1.0, 0.0, 1.0, 0.0]);
        unknown_track.extend_from_slice(&[0, 0, 99, 7, 7, 7]);
        let mut bytes = picture.to_bytes();
        bytes.extend(record(RECORD_TRACK, RECORD_MAY_SKIP, &unknown_track));
        assert_eq!(Outlines::from_bytes(&bytes), Ok(picture), "the tracks this program knows still play");
    }

    #[test]
    fn other_bytes_are_refused_with_why() {
        assert_eq!(Outlines::from_bytes(b"\x89PNG...."), Err(OutlinesError::NotOutlines));
        let mut bytes = Outlines::still([1.0, 1.0], vec![]).to_bytes();
        bytes[4] = 9;
        assert_eq!(Outlines::from_bytes(&bytes), Err(OutlinesError::Version(9)));
        let mut cut = Outlines::still([1.0, 1.0], vec![square_fill(Paint::Solid(Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT))]).to_bytes();
        cut.truncate(cut.len() - 2);
        assert!(matches!(Outlines::from_bytes(&cut), Err(OutlinesError::Damaged(_))));
        let unended = Outlines::still([1.0, 1.0], vec![Command::Group(Group { opacity: 1.0, clip: None })]).to_bytes();
        assert!(matches!(Outlines::from_bytes(&unended), Err(OutlinesError::Damaged(_))));
        let mut of_no_part = moving();
        of_no_part.motion.tracks[1].keys = TrackKeys::PartOpacity(PartId(7), vec![]);
        assert_eq!(Outlines::from_bytes(&of_no_part.to_bytes()), Err(OutlinesError::Damaged("a track of a part, a shape or a paint the picture does not have")));
    }

    #[test]
    fn pixels_read_back_at_each_size() {
        let picture = Outlines::still([2.0, 1.0], vec![Command::Pixels(vec![Pixels { size: [2, 1], rgba: vec![1, 2, 3, 4, 5, 6, 7, 8] }, Pixels { size: [4, 2], rgba: vec![9; 32] }])]);
        assert_eq!(Outlines::from_bytes(&picture.to_bytes()), Ok(picture));
    }
}
