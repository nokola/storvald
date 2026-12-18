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
//! - paints: a solid color, a linear gradient, a radial gradient;
//! - groups: a see-through group (`opacity` on a `<g>`) and a clip shape
//!   (`clip-path`), which hold the commands between `Group` and `End`;
//! - or, for an SVG the import settings keep as a picture, its pixels
//!   drawn at the build at a few sizes (`Command::Pixels`), alone.
//!
//! The bytes start with `GGOL` and a version number, so a program never
//! reads a format it was not built for. All numbers are little-endian.

use crate::page::Color_Straight_Srgb_4xU8_RGBA;

/// The first four bytes of every outlines file.
pub const MAGIC: [u8; 4] = *b"GGOL";
/// The version this crate writes and reads. A new version is a new
/// number; an old program refuses the new one with `OutlinesError`.
pub const VERSION: u16 = 1;

/// A picture made of filled shapes, ready to draw at any size.
#[derive(Clone, Debug, PartialEq)]
pub struct Outlines {
    /// The picture's own size in pixels: its SVG's `width` and `height`
    /// (or its view box when it has none). A box that hugs it is this
    /// big; the points below are in these pixels.
    pub size: [f32; 2],
    /// What to draw, in order: a later fill covers an earlier one.
    pub commands: Vec<Command>,
}

/// One step of drawing an `Outlines`.
#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    /// Fill a shape with a paint.
    Fill(Fill),
    /// Start a group: the commands up to its `End` are drawn together,
    /// then shown through `opacity` and inside `clip`.
    Group(Group),
    /// The end of the last group started.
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

/// A path: its steps and the points they use, in the picture's pixels.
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
    /// The bytes stop in the middle, or name a step that does not exist.
    Damaged(&'static str),
}

impl std::fmt::Display for OutlinesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            OutlinesError::NotOutlines => write!(f, "these bytes are not gogo outlines (they don't start with `GGOL`)"),
            OutlinesError::Version(v) => write!(f, "gogo outlines of version {v}; this program reads version {VERSION} — build it again"),
            OutlinesError::Damaged(what) => write!(f, "damaged gogo outlines: {what}"),
        }
    }
}

impl std::error::Error for OutlinesError {}

// Tags of the bytes. Their numbers are the format: never change one.
const COMMAND_FILL: u8 = 1;
const COMMAND_GROUP: u8 = 2;
const COMMAND_END: u8 = 3;
const COMMAND_PIXELS: u8 = 4;
const PAINT_SOLID: u8 = 0;
const PAINT_LINEAR: u8 = 1;
const PAINT_RADIAL: u8 = 2;
const SHAPE_EVEN_ODD: u8 = 1;
const SHAPE_CRISP: u8 = 2;

impl Outlines {
    /// The picture as bytes: what a program carries.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::with_capacity(64);
        out.extend_from_slice(&MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes());
        put_f32s(&mut out, &self.size);
        for c in &self.commands {
            match c {
                Command::Fill(fill) => {
                    out.push(COMMAND_FILL);
                    put_shape(&mut out, &fill.shape);
                    put_paint(&mut out, &fill.paint);
                }
                Command::Group(g) => {
                    out.push(COMMAND_GROUP);
                    put_f32s(&mut out, &[g.opacity]);
                    match &g.clip {
                        Some(shape) => {
                            out.push(1);
                            put_shape(&mut out, shape);
                        }
                        None => out.push(0),
                    }
                }
                Command::End => out.push(COMMAND_END),
                Command::Pixels(sizes) => {
                    out.push(COMMAND_PIXELS);
                    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
                    for pixels in sizes {
                        out.extend_from_slice(&pixels.size[0].to_le_bytes());
                        out.extend_from_slice(&pixels.size[1].to_le_bytes());
                        out.extend_from_slice(&pixels.rgba);
                    }
                }
            }
        }
        out
    }

    /// Reads bytes `to_bytes` wrote.
    ///
    /// Returns the picture, or why the bytes are not one this program can
    /// draw.
    pub fn from_bytes(bytes: &[u8]) -> Result<Outlines, OutlinesError> {
        if bytes.len() < 4 || bytes[..4] != MAGIC {
            return Err(OutlinesError::NotOutlines);
        }
        let mut r = Reader { bytes, at: 4 };
        let version = r.u16()?;
        if version != VERSION {
            return Err(OutlinesError::Version(version));
        }
        let _reserved = r.u16()?;
        let size = [r.f32()?, r.f32()?];
        let mut commands: Vec<Command> = Vec::new();
        let mut open_groups: usize = 0;
        while r.at < bytes.len() {
            match r.u8()? {
                COMMAND_FILL => {
                    let shape = r.shape()?;
                    let paint = r.paint()?;
                    commands.push(Command::Fill(Fill { shape, paint }));
                }
                COMMAND_GROUP => {
                    let opacity = r.f32()?;
                    let clip = match r.u8()? {
                        0 => None,
                        1 => Some(r.shape()?),
                        _ => return Err(OutlinesError::Damaged("a group's clip is neither none nor a shape")),
                    };
                    open_groups += 1;
                    commands.push(Command::Group(Group { opacity, clip }));
                }
                COMMAND_END => {
                    if open_groups == 0 {
                        return Err(OutlinesError::Damaged("an end with no group to end"));
                    }
                    open_groups -= 1;
                    commands.push(Command::End);
                }
                COMMAND_PIXELS => {
                    let count: usize = r.u16()? as usize;
                    let mut sizes: Vec<Pixels> = Vec::with_capacity(count.min(16));
                    for _ in 0..count {
                        let size: [u32; 2] = [r.u32()?, r.u32()?];
                        let bytes: usize = (size[0] as usize).checked_mul(size[1] as usize).and_then(|n| n.checked_mul(4)).ok_or(OutlinesError::Damaged("pixels too many to count"))?;
                        sizes.push(Pixels { size, rgba: r.take(bytes)?.to_vec() });
                    }
                    if sizes.is_empty() {
                        return Err(OutlinesError::Damaged("pixels at no size"));
                    }
                    commands.push(Command::Pixels(sizes));
                }
                _ => return Err(OutlinesError::Damaged("an unknown command")),
            }
        }
        if open_groups != 0 {
            return Err(OutlinesError::Damaged("a group with no end"));
        }
        if commands.len() > 1 && commands.iter().any(|c| matches!(c, Command::Pixels(_))) {
            return Err(OutlinesError::Damaged("pixels with other commands"));
        }
        Ok(Outlines { size, commands })
    }

    /// Reads only the picture's own size: what layout needs, without
    /// reading its shapes.
    pub fn size_of(bytes: &[u8]) -> Result<[f32; 2], OutlinesError> {
        if bytes.len() < 4 || bytes[..4] != MAGIC {
            return Err(OutlinesError::NotOutlines);
        }
        let mut r = Reader { bytes, at: 4 };
        let version = r.u16()?;
        if version != VERSION {
            return Err(OutlinesError::Version(version));
        }
        let _reserved = r.u16()?;
        Ok([r.f32()?, r.f32()?])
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

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], OutlinesError> {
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
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Path {
        Path { verbs: vec![Verb::Move, Verb::Line, Verb::Line, Verb::Line, Verb::Close], points: vec![[0.0, 0.0], [4.0, 0.0], [4.0, 4.0], [0.0, 4.0]] }
    }

    #[test]
    fn a_picture_reads_back_as_it_was_written() {
        let picture = Outlines {
            size: [16.0, 12.0],
            commands: vec![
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
                Command::End,
            ],
        };
        let bytes = picture.to_bytes();
        assert_eq!(Outlines::from_bytes(&bytes), Ok(picture));
        assert_eq!(Outlines::size_of(&bytes), Ok([16.0, 12.0]));
    }

    #[test]
    fn other_bytes_are_refused_with_why() {
        assert_eq!(Outlines::from_bytes(b"\x89PNG...."), Err(OutlinesError::NotOutlines));
        let mut bytes = Outlines { size: [1.0, 1.0], commands: vec![] }.to_bytes();
        bytes[4] = 9;
        assert_eq!(Outlines::from_bytes(&bytes), Err(OutlinesError::Version(9)));
        let mut cut = Outlines { size: [1.0, 1.0], commands: vec![Command::Fill(Fill { shape: Shape { path: square(), even_odd: false, crisp: false }, paint: Paint::Solid(Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT) })] }.to_bytes();
        cut.truncate(cut.len() - 2);
        assert!(matches!(Outlines::from_bytes(&cut), Err(OutlinesError::Damaged(_))));
        let unended = Outlines { size: [1.0, 1.0], commands: vec![Command::Group(Group { opacity: 1.0, clip: None })] }.to_bytes();
        assert!(matches!(Outlines::from_bytes(&unended), Err(OutlinesError::Damaged(_))));
    }

    #[test]
    fn pixels_read_back_at_each_size() {
        let picture = Outlines { size: [2.0, 1.0], commands: vec![Command::Pixels(vec![Pixels { size: [2, 1], rgba: vec![1, 2, 3, 4, 5, 6, 7, 8] }, Pixels { size: [4, 2], rgba: vec![9; 32] }])] };
        assert_eq!(Outlines::from_bytes(&picture.to_bytes()), Ok(picture));
    }
}
