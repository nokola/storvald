//! Lengths with their unit in the type: `Epx`, `Px`, `Mpx`, and places,
//! sizes, rectangles and edges made of them.
//!
//! Needed because a bare number says no unit: a place in device pixels
//! handed where epx is asked compiles, and shows as a thing drawn at the
//! wrong spot on some screens only. With these types it does not compile.
//!
//! Three units:
//! - `Epx`: gogo's layout unit, sized for the eye. A number in a `.gogo`
//!   file is epx.
//! - `Px`: a device pixel.
//! - `Mpx`: the motor unit, sized for the hand: how far a finger or a
//!   mouse moves.
//!
//! Sums read as with plain numbers: `rect.x + rect.w / 2.0`. A literal
//! says its unit: `rect.x + Epx(4.0)`. `Epx + Px` does not build; a scale
//! converts (`Epx * PxPerEpx` gives `Px`).
//!
//! WARNING: `.0` reads the bare number. Only code that hands a length to
//! something with no unit (a GPU buffer, an interpolation) reads it.

use std::fmt;
use std::iter::Sum;
use std::ops::{Add, AddAssign, Div, DivAssign, Mul, MulAssign, Neg, Sub, SubAssign};

use crate::input::Tool;

/// Writes one unit of length: the type, its arithmetic, its `f32`
/// helpers.
///
/// Needed as a macro so every unit has the same operators: a unit with
/// one missing sends its writer to `.0`.
macro_rules! length_unit {
    ($(#[$doc:meta])* $unit:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        #[repr(transparent)]
        pub struct $unit(pub f32);

        /// Written out, not derived: a derived `<` goes through
        /// `partial_cmp`, two compares where the number's own `<` is
        /// one. Lengths are compared in every layout and draw loop.
        impl PartialOrd for $unit {
            #[inline]
            fn partial_cmp(&self, other: &$unit) -> Option<std::cmp::Ordering> {
                self.0.partial_cmp(&other.0)
            }

            #[inline]
            fn lt(&self, other: &$unit) -> bool {
                self.0 < other.0
            }

            #[inline]
            fn le(&self, other: &$unit) -> bool {
                self.0 <= other.0
            }

            #[inline]
            fn gt(&self, other: &$unit) -> bool {
                self.0 > other.0
            }

            #[inline]
            fn ge(&self, other: &$unit) -> bool {
                self.0 >= other.0
            }
        }

        impl $unit {
            pub const ZERO: $unit = $unit(0.0);
            pub const INFINITY: $unit = $unit(f32::INFINITY);

            #[inline]
            pub fn abs(self) -> $unit {
                $unit(self.0.abs())
            }

            #[inline]
            pub fn min(self, other: $unit) -> $unit {
                $unit(self.0.min(other.0))
            }

            #[inline]
            pub fn max(self, other: $unit) -> $unit {
                $unit(self.0.max(other.0))
            }

            /// WARNING: panics when `low > high`, as `f32::clamp`.
            #[inline]
            pub fn clamp(self, low: $unit, high: $unit) -> $unit {
                $unit(self.0.clamp(low.0, high.0))
            }

            #[inline]
            pub fn round(self) -> $unit {
                $unit(self.0.round())
            }

            #[inline]
            pub fn floor(self) -> $unit {
                $unit(self.0.floor())
            }

            #[inline]
            pub fn ceil(self) -> $unit {
                $unit(self.0.ceil())
            }

            #[inline]
            pub fn is_finite(self) -> bool {
                self.0.is_finite()
            }

            /// `self * part / whole`, multiplied first: a length cut to
            /// the share `part` is of `whole`.
            ///
            /// Needed because a product of two lengths is no length, so
            /// `*` does not take one.
            #[inline]
            pub fn scaled_by(self, part: $unit, whole: $unit) -> $unit {
                $unit(self.0 * part.0 / whole.0)
            }

            /// Length `t` of the way from `self` to `to`: 0 gives `self`,
            /// 1 gives `to`.
            #[inline]
            pub fn lerp(self, to: $unit, t: f32) -> $unit {
                $unit(self.0 + (to.0 - self.0) * t)
            }
        }

        /// The number alone, as `f32` prints it, width and precision
        /// honoured: for a message or a log line. `{:?}` adds the unit.
        impl fmt::Display for $unit {
            #[inline]
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                fmt::Display::fmt(&self.0, f)
            }
        }

        impl Add for $unit {
            type Output = $unit;
            #[inline]
            fn add(self, other: $unit) -> $unit {
                $unit(self.0 + other.0)
            }
        }

        impl Sub for $unit {
            type Output = $unit;
            #[inline]
            fn sub(self, other: $unit) -> $unit {
                $unit(self.0 - other.0)
            }
        }

        impl Neg for $unit {
            type Output = $unit;
            #[inline]
            fn neg(self) -> $unit {
                $unit(-self.0)
            }
        }

        impl AddAssign for $unit {
            #[inline]
            fn add_assign(&mut self, other: $unit) {
                self.0 += other.0;
            }
        }

        impl SubAssign for $unit {
            #[inline]
            fn sub_assign(&mut self, other: $unit) {
                self.0 -= other.0;
            }
        }

        impl Mul<f32> for $unit {
            type Output = $unit;
            #[inline]
            fn mul(self, times: f32) -> $unit {
                $unit(self.0 * times)
            }
        }

        impl Mul<$unit> for f32 {
            type Output = $unit;
            #[inline]
            fn mul(self, length: $unit) -> $unit {
                $unit(self * length.0)
            }
        }

        impl Div<f32> for $unit {
            type Output = $unit;
            #[inline]
            fn div(self, by: f32) -> $unit {
                $unit(self.0 / by)
            }
        }

        impl MulAssign<f32> for $unit {
            #[inline]
            fn mul_assign(&mut self, times: f32) {
                self.0 *= times;
            }
        }

        impl DivAssign<f32> for $unit {
            #[inline]
            fn div_assign(&mut self, by: f32) {
                self.0 /= by;
            }
        }

        /// Two lengths of one unit divide to a plain ratio.
        impl Div for $unit {
            type Output = f32;
            #[inline]
            fn div(self, other: $unit) -> f32 {
                self.0 / other.0
            }
        }

        impl Sum for $unit {
            fn sum<I: Iterator<Item = $unit>>(lengths: I) -> $unit {
                $unit(lengths.map(|length| length.0).sum())
            }
        }

        impl<'a> Sum<&'a $unit> for $unit {
            fn sum<I: Iterator<Item = &'a $unit>>(lengths: I) -> $unit {
                $unit(lengths.map(|length| length.0).sum())
            }
        }
    };
}

length_unit! {
    /// A length in epx: gogo's layout unit, sized for the eye.
    ///
    /// A number in a `.gogo` file is epx (`width=120`). How many device
    /// pixels one epx takes is the host's `PxPerEpx`.
    ///
    /// A length of another unit does not add to it:
    ///
    /// ```compile_fail
    /// use gogo_ui::{Epx, Px};
    /// let wrong = Epx(1.0) + Px(1.0);
    /// ```
    ///
    /// Nor does a plain number:
    ///
    /// ```compile_fail
    /// use gogo_ui::Epx;
    /// let wrong = Epx(1.0) + 4.0;
    /// ```
    Epx
}

length_unit! {
    /// A length in device pixels: one is one dot of the screen, or one
    /// texel of a texture drawn 1:1.
    Px
}

length_unit! {
    /// A length in the motor unit, sized for the hand: how far a finger
    /// or a mouse moves.
    ///
    /// Needed apart from `Epx` because an epx follows what the eye reads
    /// (a view made smaller to fit shrinks its epx), and a hand's
    /// precision does not shrink with it. Apart from `Px` because pixels
    /// differ in size from screen to screen.
    ///
    /// How many motor units a device pixel is: `MpxPerPx::of`, which
    /// differs for a finger and a mouse.
    Mpx
}

/// Writes a scale between two units: `$from * scale` gives `$to`,
/// `$to / scale` gives `$from`, `$to / $from` gives the scale.
macro_rules! unit_scale {
    ($(#[$doc:meta])* $scale:ident: $from:ident => $to:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
        #[repr(transparent)]
        pub struct $scale(pub f32);

        impl Mul<$scale> for $from {
            type Output = $to;
            #[inline]
            fn mul(self, scale: $scale) -> $to {
                $to(self.0 * scale.0)
            }
        }

        impl Div<$scale> for $to {
            type Output = $from;
            #[inline]
            fn div(self, scale: $scale) -> $from {
                $from(self.0 / scale.0)
            }
        }

        impl Div<$from> for $to {
            type Output = $scale;
            #[inline]
            fn div(self, length: $from) -> $scale {
                $scale(self.0 / length.0)
            }
        }
    };
}

unit_scale! {
    /// Device pixels one epx takes on a screen: `Epx * PxPerEpx` gives
    /// `Px`, `Px / PxPerEpx` gives `Epx`.
    PxPerEpx: Epx => Px
}

impl PxPerEpx {
    /// One device pixel per epx: a test's screen, a host that has not
    /// said yet.
    pub const ONE: PxPerEpx = PxPerEpx(1.0);
}

impl Default for PxPerEpx {
    fn default() -> PxPerEpx {
        PxPerEpx::ONE
    }
}

unit_scale! {
    /// Epx one density unit takes in a view: `Dp * EpxPerDp` gives
    /// `Epx`. Above 1 when a host draws its view smaller to fit more
    /// epx in; else 1.
    EpxPerDp: Dp => Epx
}

impl EpxPerDp {
    /// One epx per density unit: a view drawn at the screen's own
    /// density, a host that has not said yet.
    pub const ONE: EpxPerDp = EpxPerDp(1.0);
}

impl Default for EpxPerDp {
    fn default() -> EpxPerDp {
        EpxPerDp::ONE
    }
}

length_unit! {
    /// A length in the OS's density unit: Android's dp, a desktop's
    /// logical pixel.
    ///
    /// Needed apart from `Epx` because a host may draw its view smaller
    /// to fit a smallest size: its epx then shrink, and what the OS
    /// says (a notch's height, an ad's size) stays in this unit.
    Dp
}

unit_scale! {
    /// Device pixels one density unit takes on a screen: `Dp * PxPerDp`
    /// gives `Px`, `Px / PxPerDp` gives `Dp`.
    PxPerDp: Dp => Px
}

unit_scale! {
    /// Motor units one device pixel is, for one kind of pointer:
    /// `Px * MpxPerPx` gives `Mpx`, `Mpx / MpxPerPx` gives `Px`.
    MpxPerPx: Px => Mpx
}

/// Motor units a finger covers per density unit, where a mouse covers
/// one.
///
/// Needed because a finger is the coarser pointer: the same travel on
/// the glass is this many times more of a hand's motion. Measured for
/// touch screens by a paint app's stroke speed. A pen takes the
/// finger's until it is measured.
pub const FINGER_MPX_PER_DP: f32 = 5.1;

impl MpxPerPx {
    /// Motor units one device pixel is under a pointer of kind `tool`,
    /// on a screen of `density`.
    ///
    /// Needed as the one place the motor unit's size is written: a
    /// host and an app that each wrote it differ in the last bits.
    ///
    /// One motor unit is one density unit under a mouse, and
    /// `FINGER_MPX_PER_DP` times shorter under a finger, a pen or its
    /// eraser.
    #[inline]
    pub fn of(density: PxPerDp, tool: Tool) -> MpxPerPx {
        let mouse: f32 = 1.0 / density.0;
        match tool {
            Tool::Mouse => MpxPerPx(mouse),
            Tool::Finger | Tool::Pen | Tool::Eraser => MpxPerPx(mouse * FINGER_MPX_PER_DP),
        }
    }
}

/// Writes a unit's place, size, rectangle and edges.
///
/// Needed as a macro so `RectEpx` and `RectPx` cannot drift apart: one
/// text, two types. Not one generic `Rect<Unit>`: a signature then has
/// one spelling, and an error names the type as written.
macro_rules! shapes_of {
    ($unit:ident, $unit_text:literal: $point:ident, $size:ident, $rect:ident, $edges:ident) => {
        #[doc = concat!("A place in ", $unit_text, ": `x` to the right, `y` down.")]
        ///
        /// Also a step between two places (`b - a`).
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct $point {
            pub x: $unit,
            pub y: $unit,
        }

        impl $point {
            pub const ZERO: $point = $point { x: $unit(0.0), y: $unit(0.0) };

            #[doc = concat!("A place from plain numbers, read as ", $unit_text, ".")]
            ///
            /// Needed for literals: `new(360.0, 240.0)`. Lengths that have
            /// their type already go in the struct's own fields.
            #[inline]
            pub const fn new(x: f32, y: f32) -> $point {
                $point { x: $unit(x), y: $unit(y) }
            }

            /// The place as `[x, y]`: for code that runs once per axis.
            #[inline]
            pub const fn to_array(self) -> [$unit; 2] {
                [self.x, self.y]
            }

            /// The place from `[x, y]`.
            #[inline]
            pub const fn from_array(axes: [$unit; 2]) -> $point {
                $point { x: axes[0], y: axes[1] }
            }

            /// Straight-line length from here to `other`.
            #[inline]
            pub fn distance_to(self, other: $point) -> $unit {
                (other - self).length()
            }

            /// Length of this step.
            #[inline]
            pub fn length(self) -> $unit {
                // Squares and one root, not `hypot`: no length on a
                // screen is near overflow, and `hypot` is a library call.
                $unit((self.x.0 * self.x.0 + self.y.0 * self.y.0).sqrt())
            }
        }

        impl Add for $point {
            type Output = $point;
            #[inline]
            fn add(self, step: $point) -> $point {
                $point { x: self.x + step.x, y: self.y + step.y }
            }
        }

        impl Sub for $point {
            type Output = $point;
            #[inline]
            fn sub(self, other: $point) -> $point {
                $point { x: self.x - other.x, y: self.y - other.y }
            }
        }

        impl Neg for $point {
            type Output = $point;
            #[inline]
            fn neg(self) -> $point {
                $point { x: -self.x, y: -self.y }
            }
        }

        impl AddAssign for $point {
            #[inline]
            fn add_assign(&mut self, step: $point) {
                self.x += step.x;
                self.y += step.y;
            }
        }

        impl SubAssign for $point {
            #[inline]
            fn sub_assign(&mut self, step: $point) {
                self.x -= step.x;
                self.y -= step.y;
            }
        }

        impl Mul<f32> for $point {
            type Output = $point;
            #[inline]
            fn mul(self, times: f32) -> $point {
                $point { x: self.x * times, y: self.y * times }
            }
        }

        impl Div<f32> for $point {
            type Output = $point;
            #[inline]
            fn div(self, by: f32) -> $point {
                $point { x: self.x / by, y: self.y / by }
            }
        }

        #[doc = concat!("A width and a height in ", $unit_text, ".")]
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct $size {
            pub w: $unit,
            pub h: $unit,
        }

        impl $size {
            pub const ZERO: $size = $size { w: $unit(0.0), h: $unit(0.0) };

            #[doc = concat!("A size from plain numbers, read as ", $unit_text, ".")]
            #[inline]
            pub const fn new(w: f32, h: f32) -> $size {
                $size { w: $unit(w), h: $unit(h) }
            }
        }

        impl Mul<f32> for $size {
            type Output = $size;
            #[inline]
            fn mul(self, times: f32) -> $size {
                $size { w: self.w * times, h: self.h * times }
            }
        }

        impl Div<f32> for $size {
            type Output = $size;
            #[inline]
            fn div(self, by: f32) -> $size {
                $size { w: self.w / by, h: self.h / by }
            }
        }

        #[doc = concat!("A rectangle in ", $unit_text, ": its top left corner and its size.")]
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct $rect {
            pub x: $unit,
            pub y: $unit,
            pub w: $unit,
            pub h: $unit,
        }

        impl $rect {
            pub const ZERO: $rect = $rect { x: $unit(0.0), y: $unit(0.0), w: $unit(0.0), h: $unit(0.0) };

            #[doc = concat!("A rectangle from plain numbers, read as ", $unit_text, ".")]
            ///
            /// Needed for literals: `new(0.0, 0.0, 400.0, 300.0)`. Lengths
            /// that have their type already go in the struct's own fields.
            #[inline]
            pub const fn new(x: f32, y: f32, w: f32, h: f32) -> $rect {
                $rect { x: $unit(x), y: $unit(y), w: $unit(w), h: $unit(h) }
            }

            /// Rectangle with its corner at `origin`.
            #[inline]
            pub const fn at(origin: $point, size: $size) -> $rect {
                $rect { x: origin.x, y: origin.y, w: size.w, h: size.h }
            }

            #[inline]
            pub fn right(&self) -> $unit {
                self.x + self.w
            }

            #[inline]
            pub fn bottom(&self) -> $unit {
                self.y + self.h
            }

            /// Top left corner.
            #[inline]
            pub fn origin(&self) -> $point {
                $point { x: self.x, y: self.y }
            }

            #[inline]
            pub fn size(&self) -> $size {
                $size { w: self.w, h: self.h }
            }

            #[inline]
            pub fn center(&self) -> $point {
                $point { x: self.x + self.w / 2.0, y: self.y + self.h / 2.0 }
            }

            /// Whether `place` is inside: left and top edges count, right
            /// and bottom do not, so two rectangles side by side never
            /// both hold one place.
            #[inline]
            pub fn contains(&self, place: $point) -> bool {
                place.x >= self.x && place.y >= self.y && place.x < self.right() && place.y < self.bottom()
            }

            /// Rectangle smaller by an inset on each side; never narrower
            /// or lower than zero.
            #[inline]
            pub fn inset(&self, edges: $edges) -> $rect {
                $rect {
                    x: self.x + edges.left,
                    y: self.y + edges.top,
                    w: (self.w - edges.left - edges.right).max($unit::ZERO),
                    h: (self.h - edges.top - edges.bottom).max($unit::ZERO),
                }
            }

            /// The smallest rectangle both are in.
            #[inline]
            pub fn around(self, other: $rect) -> $rect {
                let (x, y): ($unit, $unit) = (self.x.min(other.x), self.y.min(other.y));
                $rect { x, y, w: self.right().max(other.right()) - x, h: self.bottom().max(other.bottom()) - y }
            }

            /// Part both rectangles cover; zero wide or zero high when
            /// they do not meet.
            #[inline]
            pub fn intersect(&self, other: &$rect) -> $rect {
                let x: $unit = self.x.max(other.x);
                let y: $unit = self.y.max(other.y);
                let right: $unit = self.right().min(other.right());
                let bottom: $unit = self.bottom().min(other.bottom());
                $rect { x, y, w: (right - x).max($unit::ZERO), h: (bottom - y).max($unit::ZERO) }
            }

            /// Same rectangle moved by `step`.
            #[inline]
            pub fn moved(&self, step: $point) -> $rect {
                $rect { x: self.x + step.x, y: self.y + step.y, w: self.w, h: self.h }
            }
        }

        #[doc = concat!("Insets on four sides, in ", $unit_text, ".")]
        #[derive(Clone, Copy, Debug, Default, PartialEq)]
        pub struct $edges {
            pub left: $unit,
            pub top: $unit,
            pub right: $unit,
            pub bottom: $unit,
        }

        impl $edges {
            pub const ZERO: $edges = $edges { left: $unit(0.0), top: $unit(0.0), right: $unit(0.0), bottom: $unit(0.0) };

            #[doc = concat!("Edges from plain numbers, read as ", $unit_text, ": left, top, right, bottom.")]
            #[inline]
            pub const fn new(left: f32, top: f32, right: f32, bottom: f32) -> $edges {
                $edges { left: $unit(left), top: $unit(top), right: $unit(right), bottom: $unit(bottom) }
            }

            /// Same inset on every side.
            #[inline]
            pub const fn all(inset: $unit) -> $edges {
                $edges { left: inset, top: inset, right: inset, bottom: inset }
            }

            /// Left plus right.
            #[inline]
            pub fn across(&self) -> $unit {
                self.left + self.right
            }

            /// Top plus bottom.
            #[inline]
            pub fn down(&self) -> $unit {
                self.top + self.bottom
            }

            /// The edges in gogo's order: left, top, right, bottom.
            #[inline]
            pub const fn to_array(self) -> [$unit; 4] {
                [self.left, self.top, self.right, self.bottom]
            }

            /// The edges from gogo's order: left, top, right, bottom.
            #[inline]
            pub const fn from_array(edges: [$unit; 4]) -> $edges {
                $edges { left: edges[0], top: edges[1], right: edges[2], bottom: edges[3] }
            }
        }
    };
}

shapes_of!(Epx, "epx": PointEpx, SizeEpx, RectEpx, EdgesEpx);
shapes_of!(Px, "device pixels": PointPx, SizePx, RectPx, EdgesPx);
shapes_of!(Dp, "the OS's density unit": PointDp, SizeDp, RectDp, EdgesDp);

/// Writes the two ways across a scale for one pair of shapes.
macro_rules! shape_scales {
    ($scale:ident: $from:ident => $to:ident { $($field:ident),+ }) => {
        impl Mul<$scale> for $from {
            type Output = $to;
            #[inline]
            fn mul(self, scale: $scale) -> $to {
                $to { $($field: self.$field * scale),+ }
            }
        }

        impl Div<$scale> for $to {
            type Output = $from;
            #[inline]
            fn div(self, scale: $scale) -> $from {
                $from { $($field: self.$field / scale),+ }
            }
        }
    };
}

shape_scales!(PxPerEpx: PointEpx => PointPx { x, y });
shape_scales!(PxPerEpx: SizeEpx => SizePx { w, h });
shape_scales!(PxPerEpx: RectEpx => RectPx { x, y, w, h });
shape_scales!(PxPerEpx: EdgesEpx => EdgesPx { left, top, right, bottom });
shape_scales!(PxPerDp: SizeDp => SizePx { w, h });

/// A size in whole pixels: a window's or a screen's device pixels, a
/// texture's or a picture's own.
///
/// Needed apart from `SizePx` because a screen has no half pixel and a
/// GPU counts a texture's sides in whole numbers. Needed as a type because
/// a pair of plain numbers says neither which one is the width nor that
/// they are pixels.
///
/// WARNING: the sides are unsigned. `size.w - 10` stops a debug build when
/// the width is under 10: subtract in `SizePx` (`to_size_px`), or with
/// `saturating_sub`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct WholeSizePx {
    pub w: u32,
    pub h: u32,
}

impl WholeSizePx {
    #[inline]
    pub const fn new(w: u32, h: u32) -> WholeSizePx {
        WholeSizePx { w, h }
    }

    /// The same size as lengths, for layout math.
    #[inline]
    pub fn to_size_px(self) -> SizePx {
        SizePx { w: Px(self.w as f32), h: Px(self.h as f32) }
    }

    /// Each side one pixel or more.
    ///
    /// Needed because a GPU refuses a texture with a side of zero, and a
    /// window shrunk to nothing reports one.
    #[inline]
    pub fn at_least_one(self) -> WholeSizePx {
        WholeSizePx { w: self.w.max(1), h: self.h.max(1) }
    }
}

impl SizePx {
    /// Each side rounded to its nearest whole pixel; a side under zero
    /// reads zero.
    #[inline]
    pub fn to_whole(self) -> WholeSizePx {
        WholeSizePx { w: self.w.round().0 as u32, h: self.h.round().0 as u32 }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sums_of_one_unit_read_as_plain_numbers() {
        let rect: RectEpx = RectEpx::new(10.0, 20.0, 100.0, 40.0);
        let middle: Epx = rect.x + rect.w / 2.0;
        assert_eq!(middle, Epx(60.0));
        assert_eq!(rect.right() - rect.x, rect.w);
        assert_eq!(rect.w / rect.h, 2.5, "two lengths of one unit give a plain ratio");
        assert_eq!((Epx(3.0) - Epx(8.0)).abs(), Epx(5.0));
        assert_eq!(2.0 * Epx(4.0), Epx(8.0));
        let mut along: Epx = Epx(1.0);
        along += Epx(2.0);
        along *= 3.0;
        assert_eq!(along, Epx(9.0));
        assert_eq!([Epx(1.0), Epx(2.0), Epx(3.5)].into_iter().sum::<Epx>(), Epx(6.5));
        assert!(Epx(1.0) < Epx(2.0));
    }

    #[test]
    fn a_length_is_cut_to_a_share_summed_by_reference_and_printed_as_its_number() {
        // 200 * 200 / 800: multiplied first, as plain numbers would be.
        assert_eq!(Epx(200.0).scaled_by(Epx(200.0), Epx(800.0)), Epx(50.0));
        let widths: [Epx; 3] = [Epx(1.0), Epx(2.0), Epx(3.5)];
        assert_eq!(widths.iter().sum::<Epx>(), Epx(6.5));
        assert_eq!(format!("{} and {:.2}, {:?}", Epx(12.5), Px(3.0), Epx(12.5)), "12.5 and 3.00, Epx(12.5)");
    }

    #[test]
    fn a_place_reads_as_its_two_axes_and_a_step_has_a_length() {
        let place: PointEpx = PointEpx::new(3.0, 4.0);
        assert_eq!(place.to_array(), [Epx(3.0), Epx(4.0)]);
        assert_eq!(PointEpx::from_array([Epx(3.0), Epx(4.0)]), place);
        assert_eq!(place.length(), Epx(5.0));
        // Squares and one root: the same bits as the sum written out.
        let step: PointEpx = PointEpx::new(0.1, 0.7);
        assert_eq!(step.length(), Epx((0.1f32 * 0.1 + 0.7 * 0.7).sqrt()));
    }

    #[test]
    fn a_scale_takes_a_length_to_the_other_unit_and_back() {
        let scale: PxPerEpx = PxPerEpx(3.0);
        let on_glass: Px = Epx(12.0) * scale;
        assert_eq!(on_glass, Px(36.0));
        assert_eq!(on_glass / scale, Epx(12.0));
        assert_eq!(Px(36.0) / Epx(12.0), scale);
        assert_eq!(RectEpx::new(1.0, 2.0, 10.0, 20.0) * scale, RectPx::new(3.0, 6.0, 30.0, 60.0));
        assert_eq!(PointPx::new(30.0, 60.0) / scale, PointEpx::new(10.0, 20.0));
        // A finger's motor unit: 5.1 to a density unit, 3 pixels each.
        assert_eq!(MpxPerPx::of(PxPerDp(3.0), Tool::Mouse), MpxPerPx(1.0 / 3.0));
        assert_eq!(MpxPerPx::of(PxPerDp(3.0), Tool::Finger), MpxPerPx(1.0 / 3.0 * FINGER_MPX_PER_DP));
        let finger: MpxPerPx = MpxPerPx(1.7);
        assert_eq!(Px(10.0) * finger, Mpx(17.0));
        assert_eq!(Mpx(17.0) / finger, Px(10.0));
    }

    #[test]
    fn a_size_rounds_to_whole_pixels_and_back() {
        let window: WholeSizePx = (SizeEpx::new(400.4, 300.5) * PxPerEpx(2.0)).to_whole();
        assert_eq!(window, WholeSizePx::new(801, 601));
        assert_eq!(window.to_size_px(), SizePx::new(801.0, 601.0));
        assert_eq!(SizePx::new(-3.0, 0.2).to_whole(), WholeSizePx::new(0, 0), "a side under zero reads zero");
        assert_eq!(WholeSizePx::new(0, 7).at_least_one(), WholeSizePx::new(1, 7));
    }

    #[test]
    fn a_rectangle_holds_its_left_and_top_edge_and_not_its_right_and_bottom() {
        let rect: RectEpx = RectEpx::new(10.0, 10.0, 20.0, 20.0);
        assert!(rect.contains(PointEpx::new(10.0, 10.0)));
        assert!(rect.contains(PointEpx::new(29.9, 29.9)));
        assert!(!rect.contains(PointEpx::new(30.0, 15.0)));
        assert!(!rect.contains(PointEpx::new(15.0, 30.0)));
        assert_eq!(rect.center(), PointEpx::new(20.0, 20.0));
        assert_eq!(rect.inset(EdgesEpx::new(2.0, 4.0, 6.0, 8.0)), RectEpx::new(12.0, 14.0, 12.0, 8.0));
        assert_eq!(rect.inset(EdgesEpx::all(Epx(50.0))).w, Epx::ZERO, "an inset never makes a rectangle narrower than zero");
        assert_eq!(rect.intersect(&RectEpx::new(20.0, 0.0, 100.0, 15.0)), RectEpx::new(20.0, 10.0, 10.0, 5.0));
        assert_eq!(rect.intersect(&RectEpx::new(100.0, 100.0, 5.0, 5.0)).w, Epx::ZERO);
        assert_eq!(PointEpx::new(0.0, 0.0).distance_to(PointEpx::new(3.0, 4.0)), Epx(5.0));
    }
}
