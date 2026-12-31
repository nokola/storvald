//! Motion: WPF-exact easing math, property tweens for `transition`
//! rules, and players for `anim` tracks — the motion channels
//! (`translate.x/.y`, `scale`, `rotate`, `opacity`) plus PROP lanes
//! (GP40: any word a `transition` rule can move — `b.background`,
//! `card.corner_radius`, `g.stop_1_color.a`). Layout is declared, motion
//! is transformed: a player never touches a rect in the arena; the draw
//! walk applies the channels, and prop lanes land as resolve overrides.

use crate::layout::RectEpx;
use crate::page::*;
use crate::units::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Linear,
    Sine,
    Quad,
    Cubic,
    Quart,
    Quint,
    Circle,
    Expo,
    Power,
    Back,
    Bounce,
    Elastic,
    /// A weight on a spring that comes to rest inside the step: it
    /// goes past its end, a little back under it, and stops. `bounce=`
    /// says how far past (`spring_out`).
    Spring,
    /// `bezier(x1, y1, x2, y2)`: the curve CSS writes
    /// `cubic-bezier(…)`. It has no `_in`, `_out` or `_in_out`: its
    /// four numbers are the whole curve.
    Bezier,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    In,
    Out,
    InOut,
}

/// The parameter words a curve takes next to `easing=` (`bounces=1,
/// bounciness=2.4`), in the order `Easing::params` stores them.
pub const PARAMS_FOR_CURVE: &[(Curve, &[&str])] = &[
    (Curve::Expo, &["exponent"]),
    (Curve::Power, &["power"]),
    (Curve::Back, &["amplitude"]),
    (Curve::Bounce, &["bounces", "bounciness"]),
    (Curve::Elastic, &["oscillations", "springiness"]),
    (Curve::Spring, &["bounce"]),
];

/// How far `spring` swings when `bounce=` is not written: 12.6 % past
/// its end, then 1.6 % back under it.
pub const SPRING_BOUNCE: f32 = 0.45;

/// How sharp `expo` is when `exponent=` is not written.
///
/// Needed at 7 because that is the curve other tools call expo: CSS
/// easing lists, Godot and Flutter use `1 - 2^(-10 t)`, which this is
/// to within 0.015. WPF's own value is 2, a curve gentler than `cubic`:
/// a page that takes its timings from WPF writes `exponent=2`.
pub const EXPO_EXPONENT: f32 = 7.0;

/// Every parameter word any curve takes.
pub const EASING_PARAM_KEYS: &[&str] = &["exponent", "power", "amplitude", "bounces", "bounciness", "oscillations", "springiness", "bounce"];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Easing {
    pub curve: Curve,
    pub mode: Mode,
    /// The curve's parameters in `PARAMS_FOR_CURVE` order; `None` = the
    /// WPF default (Power 2, Back amplitude 1, Bounce 3 bounces at
    /// bounciness 2, Elastic 3 oscillations at springiness 3),
    /// `EXPO_EXPONENT` for Expo and `SPRING_BOUNCE` for Spring.
    /// For `Curve::Bezier`: x1, y1, x2, y2, all four written.
    pub params: [Option<f32>; 4],
}

impl Easing {
    pub const LINEAR: Easing = Easing { curve: Curve::Linear, mode: Mode::Out, params: [None; 4] };
    /// `cubic_out`: fast off the mark, easing into the end.
    pub const CUBIC_OUT: Easing = Easing { curve: Curve::Cubic, mode: Mode::Out, params: [None; 4] };

    /// `cubic_out`, `back_in_out`, bare `cubic` = ease-out (spec). A
    /// parameter list may follow: `bounce_out(1,2.4)` — the form the
    /// compiler writes into the page's strings so a track carries its
    /// easing as one word.
    pub fn parse(name: &str) -> Option<Easing> {
        let (name, param_text) = match name.split_once('(') {
            Some((n, rest)) => (n, Some(rest.trim_end_matches(')'))),
            None => (name, None),
        };
        let (base, mode) = if name == "bezier" {
            (name, Mode::Out)
        } else if name.starts_with("bezier") {
            return None;
        } else if let Some(b) = name.strip_suffix("_in_out") {
            (b, Mode::InOut)
        } else if let Some(b) = name.strip_suffix("_out") {
            (b, Mode::Out)
        } else if let Some(b) = name.strip_suffix("_in") {
            (b, Mode::In)
        } else {
            (name, Mode::Out)
        };
        let curve = match base {
            "linear" => Curve::Linear,
            "sine" => Curve::Sine,
            "quad" => Curve::Quad,
            "cubic" => Curve::Cubic,
            "quart" => Curve::Quart,
            "quint" => Curve::Quint,
            "circle" => Curve::Circle,
            "expo" => Curve::Expo,
            "power" => Curve::Power,
            "back" => Curve::Back,
            "bounce" => Curve::Bounce,
            "elastic" => Curve::Elastic,
            "spring" => Curve::Spring,
            "bezier" => Curve::Bezier,
            _ => return None,
        };
        let mut params: [Option<f32>; 4] = [None; 4];
        if let Some(text) = param_text {
            for (i, part) in text.split(',').enumerate().take(4) {
                let part = part.trim();
                if !part.is_empty() {
                    params[i] = part.parse().ok();
                }
            }
        }
        // A bezier is its four numbers, with x1 and x2 inside the
        // time it bends.
        if curve == Curve::Bezier && !matches!(params, [Some(x1), Some(_), Some(x2), Some(_)] if (0.0..=1.0).contains(&x1) && (0.0..=1.0).contains(&x2)) {
            return None;
        }
        Some(Easing { curve, mode, params })
    }

    /// The one-word form `parse` reads back: `bounce_out(1,2.4)`.
    pub fn to_word(&self) -> String {
        if let (Curve::Bezier, [Some(x1), Some(y1), Some(x2), Some(y2)]) = (self.curve, self.params) {
            return format!("bezier({x1},{y1},{x2},{y2})");
        }
        let base = match self.curve {
            Curve::Bezier => "bezier",
            Curve::Linear => "linear",
            Curve::Sine => "sine",
            Curve::Quad => "quad",
            Curve::Cubic => "cubic",
            Curve::Quart => "quart",
            Curve::Quint => "quint",
            Curve::Circle => "circle",
            Curve::Expo => "expo",
            Curve::Power => "power",
            Curve::Back => "back",
            Curve::Bounce => "bounce",
            Curve::Elastic => "elastic",
            Curve::Spring => "spring",
        };
        let mode = match self.mode {
            Mode::In => "_in",
            Mode::Out => "_out",
            Mode::InOut => "_in_out",
        };
        let mut word = format!("{base}{mode}");
        if self.params.iter().any(|p| p.is_some()) {
            let a = self.params[0].map(|v| v.to_string()).unwrap_or_default();
            let b = self.params[1].map(|v| v.to_string()).unwrap_or_default();
            word.push_str(&format!("({a},{b})"));
        }
        word
    }

    /// Eased progress for `t` in 0..1 (WPF EasingFunctionBase math).
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        if let (Curve::Bezier, [Some(x1), Some(y1), Some(x2), Some(y2)]) = (self.curve, self.params) {
            return crate::outlines::motion::KeyEasing::Bezier([x1, y1, x2, y2]).apply(t);
        }
        match self.mode {
            Mode::In => ease_in(self.curve, self.params, t),
            Mode::Out => 1.0 - ease_in(self.curve, self.params, 1.0 - t),
            Mode::InOut => {
                if t < 0.5 {
                    ease_in(self.curve, self.params, t * 2.0) * 0.5
                } else {
                    (1.0 - ease_in(self.curve, self.params, (1.0 - t) * 2.0)) * 0.5 + 0.5
                }
            }
        }
    }
}

/// The ease-in shapes (WPF *Ease.EaseInCore).
fn ease_in(curve: Curve, params: [Option<f32>; 4], t: f32) -> f32 {
    let p0 = |default: f32| params[0].unwrap_or(default);
    let p1 = |default: f32| params[1].unwrap_or(default);
    match curve {
        // `Easing::apply` plays a bezier itself.
        Curve::Linear | Curve::Bezier => t,
        Curve::Sine => 1.0 - (std::f32::consts::FRAC_PI_2 * (1.0 - t)).sin(),
        Curve::Quad => t * t,
        Curve::Cubic => t * t * t,
        Curve::Quart => t * t * t * t,
        Curve::Quint => t * t * t * t * t,
        Curve::Circle => 1.0 - (1.0 - t * t).max(0.0).sqrt(),
        Curve::Power => t.powf(p0(2.0).max(0.0)),
        Curve::Expo => {
            let e = p0(EXPO_EXPONENT);
            if e.abs() < 1e-10 {
                t
            } else {
                ((e * t).exp() - 1.0) / (e.exp() - 1.0)
            }
        }
        Curve::Back => {
            let a = p0(1.0).max(0.0);
            t * t * t - t * a * (t * std::f32::consts::PI).sin()
        }
        Curve::Bounce => bounce_ease_in(p0(3.0), p1(2.0), t),
        Curve::Elastic => {
            let oscillations = p0(3.0).max(0.0);
            let springiness = p1(3.0).max(0.0);
            let expo = if springiness.abs() < 1e-10 { t } else { ((springiness * t).exp() - 1.0) / (springiness.exp() - 1.0) };
            expo * ((std::f32::consts::TAU * oscillations + std::f32::consts::FRAC_PI_2) * t).sin()
        }
        // Written as the way out and turned round: `spring` with no
        // ending is `spring_out`, the landing.
        Curve::Spring => 1.0 - spring_out(p0(SPRING_BOUNCE), 1.0 - t),
    }
}

/// How far along a weight on a spring is at `t` of its step, from 0 to
/// 1: it runs to its end, past it, a little back under it, and rests.
///
/// Needed for a landing that feels like a thing with weight: `back`
/// goes past its end once and comes back without the small dip under
/// it, and `elastic` swings from its first moment.
///
/// `bounce`: from 0.05 (almost no swing) to 0.95 (many swings), held
/// to that range. The spring is as stiff as it must be to rest inside
/// the step: what is left of its swing at the end is a 300th.
fn spring_out(bounce: f32, t: f32) -> f32 {
    if t >= 1.0 {
        return 1.0;
    }
    let damping: f32 = 1.0 - bounce.clamp(0.05, 0.95);
    let speed: f32 = 300.0_f32.ln() / damping;
    let swing: f32 = speed * (1.0 - damping * damping).sqrt();
    1.0 - (-damping * speed * t).exp() * ((swing * t).cos() + damping * speed / swing * (swing * t).sin())
}

/// WPF BounceEase.EaseInCore, the reference source's geometric-series
/// form: bounce widths grow by `bounciness` each bounce (the last counted
/// at half weight), and each bounce is a quadratic arc.
fn bounce_ease_in(bounces: f32, bounciness: f32, t: f32) -> f32 {
    let bounces = bounces.floor().max(0.0);
    // Bounciness at or below 1 divides by zero below; WPF clamps the same way.
    let bounciness = if bounciness < 1.0 || (bounciness - 1.0).abs() < 1e-10 { 1.001 } else { bounciness };
    let pow_bb = bounciness.powf(bounces);
    let one_minus = 1.0 - bounciness;
    let sum_of_units = (1.0 - pow_bb) / one_minus + pow_bb * 0.5;
    let unit_at_t = t * sum_of_units;
    // Which bounce holds t: solve unit_at_t = (1 - b^n) / (1 - b) for n.
    let bounce_at_t = (-unit_at_t * (1.0 - bounciness) + 1.0).ln() / bounciness.ln();
    let start = bounce_at_t.floor();
    let end = start + 1.0;
    let start_time = (1.0 - bounciness.powf(start)) / (one_minus * sum_of_units);
    let end_time = (1.0 - bounciness.powf(end)) / (one_minus * sum_of_units);
    let mid_time = (start_time + end_time) * 0.5;
    let time_relative_to_peak = t - mid_time;
    let radius = mid_time - start_time;
    let amplitude = (1.0 / bounciness).powf(bounces - start);
    (-amplitude / (radius * radius)) * (time_relative_to_peak - radius) * (time_relative_to_peak + radius)
}

/// A property tween from a `transition` rule.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tween {
    pub node: NodeId,
    pub key: PropKey,
    pub from: Value,
    pub to: Value,
    pub elapsed: f32,
    pub duration: f32,
    pub easing: Easing,
}

impl Tween {
    pub fn value(&self) -> Value {
        let t = if self.duration <= 0.0 { 1.0 } else { self.easing.apply(self.elapsed / self.duration) };
        lerp_value(self.from, self.to, t)
    }
}

pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

/// Numbers and colors interpolate; anything else snaps at the end.
pub fn lerp_value(a: Value, b: Value, t: f32) -> Value {
    match (a, b) {
        (Value::VNum(x), Value::VNum(y)) => Value::VNum(lerp(x, y, t)),
        (Value::VLen(x), Value::VLen(y)) => Value::VLen(x.lerp(y, t)),
        // Authored colors mix in premultiplied Oklab (the one law,
        // `crate::color`) — the same math the gradient shader runs.
        (Value::VColor(x), Value::VColor(y)) => Value::VColor(crate::color::mix_rgba(x, y, t)),
        (Value::VSize(aw, ah), Value::VSize(bw, bh)) => Value::VSize(match (aw, bw) {
            (Some(x), Some(y)) => Some(x.lerp(y, t)),
            _ => bw,
        }, match (ah, bh) {
            (Some(x), Some(y)) => Some(x.lerp(y, t)),
            _ => bh,
        }),
        (Value::VPair(ax, ay), Value::VPair(bx, by)) => Value::VPair(lerp(ax, bx, t), lerp(ay, by, t)),
        _ => {
            if t >= 1.0 { b } else { a }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    TranslateX,
    TranslateY,
    ScaleX,
    ScaleY,
    Rotate,
    /// The `tap_pulse` turnstile: degrees the node turns in 3D about its
    /// left edge. No word of gogo's names it: an anim turns a node with
    /// `rotate.y`.
    Swing,
    /// The node's own opacity — the SAME value `opacity=` declares and a
    /// `when … opacity=` holds; an anim writes that one channel, it does
    /// not multiply it (decided 2026-08-30, E1: one property, one writer).
    Opacity,
    /// The fill's alpha (`x.color.a`): the color keeps its hue, alpha
    /// alone moves — the node's opacity is untouched.
    ColorA,
    /// How much of the box shows along an axis (GP40 reveal): layout
    /// space grows with the fraction, so these compose as overrides the
    /// layout reads, not as draw transforms.
    RevealX,
    RevealY,
    /// Degrees the node turns in 3D about the horizontal line through
    /// its pivot (`rotate.x`): its top goes away from the viewer for a
    /// positive angle.
    RotateX,
    /// Degrees the node turns in 3D about the vertical line through its
    /// pivot (`rotate.y`): its right side goes away from the viewer for
    /// a positive angle.
    RotateY,
    /// How far the node comes toward the viewer, in epx (`translate.z`):
    /// nearer its camera it is larger and further from the camera's
    /// middle. Under zero it goes away.
    TranslateZ,
    /// How light the node and the boxes in it are drawn, 0 (black) to 1
    /// (as written): the node's `brightness`.
    Brightness,
}

/// The bit of `Resolved::anim_owned` that says a `page_transition` turns
/// the node or moves it in depth (`rotate.x`, `rotate.y`,
/// `translate.z`): the draw walk then sees it by the page's camera, the
/// same for every item (`draw::seen_in_depth`).
///
/// Needed because the items of one page must share one vanishing point:
/// with a camera each, a column of rows that turn away would look like
/// separate doors, not like one page that turns.
pub const PAGE_TURN_BIT: u16 = 1 << 15;

/// The bit of `Resolved::anim_owned` that says a `page_transition`
/// plays the node as the mirror image of its other items
/// (`every_other_item=mirrored`): the point it turns about is on the
/// other side (`draw::seen_in_depth`).
pub const PAGE_MIRROR_BIT: u16 = 1 << 14;

impl Channel {
    /// `translate.x`, `scale`, `rotate`, `opacity`, `color.a` → channels
    /// (uniform `scale` = both axes). `modulate.a` is a Godot engine word,
    /// not a gogo one — the compiler names `opacity` as the fix.
    ///
    /// Returns a list that is part of the program, not a new one: a play
    /// asks for every lane of its anim, and must allocate nothing.
    pub fn parse(word: &str) -> Option<&'static [Channel]> {
        Some(match word {
            "translate.x" => &[Channel::TranslateX],
            "translate.y" => &[Channel::TranslateY],
            "translate.z" => &[Channel::TranslateZ],
            "scale" => &[Channel::ScaleX, Channel::ScaleY],
            "scale.x" => &[Channel::ScaleX],
            "scale.y" => &[Channel::ScaleY],
            "rotate" => &[Channel::Rotate],
            "rotate.x" => &[Channel::RotateX],
            "rotate.y" => &[Channel::RotateY],
            "opacity" => &[Channel::Opacity],
            "brightness" => &[Channel::Brightness],
            "color.a" => &[Channel::ColorA],
            "reveal_x" => &[Channel::RevealX],
            "reveal_y" => &[Channel::RevealY],
            _ => return None,
        })
    }

    /// The channels a `when`/code write of `key` lands on — what a held
    /// anim value yields to (`color=` rewrites the whole fill, alpha too).
    pub fn of_key(key: PropKey) -> &'static [Channel] {
        match key {
            PropKey::Scale => &[Channel::ScaleX, Channel::ScaleY],
            PropKey::ScaleX => &[Channel::ScaleX],
            PropKey::ScaleY => &[Channel::ScaleY],
            PropKey::TranslateX => &[Channel::TranslateX],
            PropKey::TranslateY => &[Channel::TranslateY],
            PropKey::Rotate => &[Channel::Rotate],
            PropKey::Opacity => &[Channel::Opacity],
            PropKey::Brightness => &[Channel::Brightness],
            PropKey::ColorA | PropKey::Color => &[Channel::ColorA],
            PropKey::RevealX => &[Channel::RevealX],
            PropKey::RevealY => &[Channel::RevealY],
            _ => &[],
        }
    }

    /// The channel's bit in `Resolved::anim_owned`.
    pub fn bit(self) -> u16 {
        1 << (self as u16)
    }

    /// True for a channel whose number changes sign in a mirror that
    /// swaps left and right: a move to the right is one to the left, a
    /// turn clockwise is one the other way, and the side that goes away
    /// from the viewer is the other side.
    pub fn is_mirrored_left_to_right(self) -> bool {
        matches!(self, Channel::TranslateX | Channel::Rotate | Channel::RotateY)
    }
}

/// The transform the draw walk applies to a node's rect, plus the two
/// alpha channels an anim can write. In `Runtime::motion` this is the ANIM
/// LAYER (what players wrote); in `Resolved::motion` it is the composed
/// value (the `when` ladder, then the anim layer on the channels an anim
/// owns).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Motion {
    pub translate: PointEpx,
    pub scale: [f32; 2],
    /// Degrees, clockwise, about the node's center.
    pub rotate: f32,
    /// Degrees the node turns in 3D about the horizontal line through
    /// its pivot (an anim's `rotate.x` lane); 0 = flat on the screen.
    pub rotate_x: f32,
    /// Degrees the node turns in 3D about a vertical line: the one
    /// through its pivot for an anim's `rotate.y` lane, its left edge
    /// for the `tap_pulse` turnstile (`Channel::Swing`, which the
    /// node's `anim_owned` then names). One number for both: a node
    /// turns about one vertical line at a time.
    pub rotate_y: f32,
    /// How far the node comes toward the viewer (an anim's `translate.z`
    /// lane); zero = on the screen.
    pub translate_z: Epx,
    pub opacity: f32,
    /// The node's own `brightness` as it showed (`Runtime::shown`), and
    /// what a player wrote for it (`Runtime::motion`); 1 = as written.
    /// The draw walk reads the property, not this.
    pub brightness: f32,
    /// The fill's alpha (0..1).
    pub color_a: f32,
    /// Shown fraction per axis (GP40 reveal), 1 = whole.
    pub reveal: [f32; 2],
}

impl Motion {
    pub const IDENTITY: Motion = Motion { translate: PointEpx::ZERO, scale: [1.0, 1.0], rotate: 0.0, rotate_x: 0.0, rotate_y: 0.0, translate_z: Epx::ZERO, opacity: 1.0, brightness: 1.0, color_a: 1.0, reveal: [1.0, 1.0] };

    pub fn get(&self, c: Channel) -> f32 {
        match c {
            // A channel is a plain number to the tween that drives it.
            Channel::TranslateX => self.translate.x.0,
            Channel::TranslateY => self.translate.y.0,
            Channel::ScaleX => self.scale[0],
            Channel::ScaleY => self.scale[1],
            Channel::Rotate => self.rotate,
            Channel::Swing | Channel::RotateY => self.rotate_y,
            Channel::RotateX => self.rotate_x,
            Channel::TranslateZ => self.translate_z.0,
            Channel::Opacity => self.opacity,
            Channel::Brightness => self.brightness,
            Channel::ColorA => self.color_a,
            Channel::RevealX => self.reveal[0],
            Channel::RevealY => self.reveal[1],
        }
    }

    pub fn set(&mut self, c: Channel, v: f32) {
        match c {
            Channel::TranslateX => self.translate.x = Epx(v),
            Channel::TranslateY => self.translate.y = Epx(v),
            Channel::ScaleX => self.scale[0] = v,
            Channel::ScaleY => self.scale[1] = v,
            Channel::Rotate => self.rotate = v,
            Channel::Swing | Channel::RotateY => self.rotate_y = v,
            Channel::RotateX => self.rotate_x = v,
            Channel::TranslateZ => self.translate_z = Epx(v),
            Channel::Opacity => self.opacity = v,
            Channel::Brightness => self.brightness = v,
            Channel::ColorA => self.color_a = v,
            Channel::RevealX => self.reveal[0] = v,
            Channel::RevealY => self.reveal[1] = v,
        }
    }
}

/// Splits an anim target word into a prop lane (GP40): `background` →
/// the key, `background.a` → the key + alpha-only. Motion words are
/// `Channel::parse`'s — callers try that first. The compiler checks
/// legality (animatable word, `.a` on colors only, the target kind's
/// words); here is just the spelling.
pub fn prop_lane(word: &str) -> Option<(PropKey, bool)> {
    let (w, alpha_only) = match word.strip_suffix(".a") {
        Some(w) => (w, true),
        None => (word, false),
    };
    PropKey::from_word(w).map(|k| (k, alpha_only))
}

/// The channel word of the one track an `anim … for=` compiles to: the
/// clock of its Image's picture (`PropKey::PictureTime`).
///
/// Needed apart from the words of `prop_lane` because no file writes this
/// lane: the compiler writes it for the anim's header.
pub const PICTURE_TIME_LANE: &str = "picture_time";

/// How long a picture that never ends plays, as a track's length: longer
/// than any program runs.
const PICTURE_NEVER_ENDS_SECONDS: f32 = 1.0e9;

/// The prop lane a compiled track's channel word names: what `prop_lane`
/// reads, and the clock of a picture.
pub fn track_lane(word: &str) -> Option<(PropKey, bool)> {
    if word == PICTURE_TIME_LANE {
        return Some((PropKey::PictureTime, false));
    }
    prop_lane(word)
}

/// The prop lane of a compiled track, by the track's channel word in
/// `page`: what `track_lane` reads, and a word of a part of an Image's
/// picture (`part.<id>.<word>`), whose prop is named by the whole word.
///
/// Returns `None` for a motion word (`Channel::parse` reads those) and
/// for what is no lane.
pub fn lane_of(page: &Page, channel: StrId) -> Option<(PropKey, bool)> {
    let word: &str = page.str(channel);
    track_lane(word).or_else(|| crate::outlines::motion::PartWord::of_lane(word).map(|_| (PropKey::Other(channel), false)))
}

/// What a prop lane shows when nothing wrote it: a part's word at rest
/// (1 for an opacity and a size), else nothing of the lane's kind.
pub(crate) fn lane_at_rest(page: &Page, key: PropKey, is_alpha_only: bool) -> Value {
    if let PropKey::Other(word) = key
        && let Some((_, part_word)) = crate::outlines::motion::PartWord::of_lane(page.str(word))
    {
        return Value::VNum(part_word.at_rest());
    }
    if key.is_color() && !is_alpha_only { Value::VColor(Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT) } else { Value::VNum(0.0).for_key(key) }
}

/// The picture a player plays (`anim … for=`): which Image, which
/// picture it showed when its clock started, and when the clock goes
/// back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PictureClock {
    pub node: NodeId,
    /// The picture the clock was started for. Another one on the Image
    /// starts the clock again (`Player::start_picture`).
    pub source: ImageKey,
    /// `(from, every)` of `outlines::MotionEnd::Loops`: past
    /// `from + 2 * every`, the clock goes back by `every`.
    loops: Option<(f32, f32)>,
}

/// Writes one prop-lane layer entry (find-or-push) — the prop analog of
/// `Motion::set`.
pub fn set_pval(vals: &mut Vec<(NodeId, PropKey, Value)>, node: NodeId, key: PropKey, v: Value) {
    match vals.iter_mut().find(|(n, k, _)| *n == node && *k == key) {
        Some(e) => e.2 = v,
        None => vals.push((node, key, v)),
    }
}

/// Reads one prop-lane layer entry.
pub fn get_pval(vals: &[(NodeId, PropKey, Value)], node: NodeId, key: PropKey) -> Option<Value> {
    vals.iter().find(|(n, k, _)| *n == node && *k == key).map(|(_, _, v)| *v)
}

/// One track of a playing anim, bound to a node and channel.
#[derive(Clone, Copy, Debug)]
struct Track {
    node: NodeId,
    channel: Channel,
    /// `None` = capture the live value when the track starts (`to=` alone).
    from: Option<f32>,
    to: f32,
    start: f32,
    duration: f32,
    easing: Easing,
    /// Plays out and back: the return leg mirrors the outbound one with
    /// the same easing, so the track lasts `2 × duration`.
    autoreverse: bool,
    /// The channel's value before this track first wrote it (`stop`
    /// restores it).
    base: f32,
    /// That value was a finished anim's held end pose (a standing value
    /// the author chose): `stop(restore)` re-holds it instead of releasing
    /// the channel to the ladder.
    base_held: bool,
    /// What the channel shows BEFORE this track starts — the pinned
    /// `from=` (else the play-start value), set for the first track on a
    /// channel only. Needed because a `repeat=forever` wrap replays the
    /// chain: without re-asserting this during the lead-in, the channel
    /// keeps the chain's END value until the track starts — the loop-seam
    /// stutter (GPAR55). A later track on the channel stays `None`: its
    /// lead-in belongs to the previous track.
    lead_in_from: Option<f32>,
    /// `%` endpoints still waiting for the node's box (the node was hidden
    /// at play — a sheet slides in from below its own height before it
    /// ever laid out): the raw percents (from, to), resolved by
    /// `Player::resolve_pending_percent` at the next layout.
    pending_percent: Option<(Option<f32>, Option<f32>)>,
}

impl Track {
    fn end(&self) -> f32 {
        self.start + if self.autoreverse { 2.0 * self.duration } else { self.duration }
    }
}

/// One PROP lane of a playing anim (GP40): `node.key` goes `from` → `to`
/// through `lerp_value`, so colors mix under the one law (`crate::color`).
/// An alpha-only lane (`background.a`) carries `VNum` alphas end to end —
/// the layer stores the number and `compose_anim` puts it on the ladder's
/// hue. The fields mirror `Track`'s, value-typed.
#[derive(Clone, Copy, Debug)]
struct PropTrack {
    node: NodeId,
    key: PropKey,
    from: Option<Value>,
    to: Value,
    start: f32,
    duration: f32,
    easing: Easing,
    autoreverse: bool,
    base: Value,
    base_held: bool,
    lead_in_from: Option<Value>,
}

impl PropTrack {
    fn end(&self) -> f32 {
        self.start + if self.autoreverse { 2.0 * self.duration } else { self.duration }
    }
}

/// Whether one kind of motion plays, and how fast (`MotionSettings`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MotionSetting {
    /// Plays, as fast as its file writes it.
    #[default]
    On,
    /// Does not play.
    Off,
    /// Plays unless the device's OS asks for less motion (`OsMotion`).
    OsPreferred,
    /// Plays that many times as fast as its file writes it: `0.5` at
    /// half speed, so each `duration=`, `offset=` and `stagger_by=` takes
    /// twice as long. `AtSpeed(1.0)` is `On`; zero and less is `Off`.
    ///
    /// Needed to look at a motion slowly while it is tuned, and by a
    /// Settings page that offers faster or slower animations.
    AtSpeed(f32),
}

impl MotionSetting {
    /// True when this kind of motion plays on a device whose OS asks
    /// `os` of motion.
    pub fn is_played(self, os: OsMotion) -> bool {
        match self {
            MotionSetting::On => true,
            MotionSetting::Off => false,
            MotionSetting::OsPreferred => os == OsMotion::Full,
            MotionSetting::AtSpeed(speed) => speed > 0.0,
        }
    }

    /// How many times as fast as written this kind of motion plays,
    /// while it plays.
    pub fn speed(self) -> f32 {
        match self {
            // Zero and less is `Off`: what still plays then (a slot's
            // `opacity` lines) plays as written, and ends.
            MotionSetting::AtSpeed(speed) if speed > 0.0 => speed,
            MotionSetting::AtSpeed(_) | MotionSetting::On | MotionSetting::Off | MotionSetting::OsPreferred => 1.0,
        }
    }
}

/// Which motion a program plays. Both kinds start as `On`.
///
/// Needed because some people get sick from motion on a screen, and some
/// want the page transitions and nothing else: an app's own Settings
/// page writes one field without the other.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MotionSettings {
    /// A page's `page_transition`. Off: each slot plays its `opacity`
    /// lines and nothing else (`SlotLines::OpacityAtOnce`), so a block
    /// that writes none has its page there at once, and no page waits
    /// for another.
    pub page_transitions: MotionSetting,
    /// Every other anim: an `anim` block, the `transition` timing of a
    /// state, `tap_pulse`. Off: an anim is at its end at once, and what
    /// follows its end runs. One that never ends (`repeat=forever`, a
    /// picture that loops) stands where it is, or does not start.
    ///
    /// Not covered: scrolling, the caret's blink, what code moves frame
    /// by frame.
    pub other_anims: MotionSetting,
}

/// What a tool turns on top of what the `page_transition` blocks write,
/// for every block a page plays.
///
/// Needed by a lab's sliders and a preview's: a person who does not
/// read the file tries a wider stagger or a flatter turn, and sees it at
/// the next move. A program's own look belongs in its file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageTransitionTuning {
    /// Times each block's `stagger_by=` and `stagger_max_total=`: with
    /// 2.0 twice as long passes between one item's start and the next
    /// one's. 1.0: as written.
    pub stagger_scale: f32,
    /// In place of each block's `field_of_view=`, in degrees. `None`: as
    /// written.
    pub field_of_view_deg: Option<f32>,
}

impl Default for PageTransitionTuning {
    fn default() -> PageTransitionTuning {
        PageTransitionTuning { stagger_scale: 1.0, field_of_view_deg: None }
    }
}

/// What the device's OS asks of motion: the person's own setting there
/// ("Reduce motion", "Remove animations", "Animation effects").
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum OsMotion {
    /// The OS asks nothing.
    #[default]
    Full,
    /// The person asked the OS for less motion.
    Less,
}

/// Which lines of a slot of a `page_transition` a player plays
/// (`Player::for_items`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SlotLines {
    /// Every line, when the slot says.
    All,
    /// The `opacity` lines alone, for every item at once: the first
    /// starts with the slot, whatever `offset=` and `stagger_by=` say,
    /// and each next one when the one before it ends. Each keeps its
    /// own `duration=` and `easing=`.
    ///
    /// Needed while page transitions are off
    /// (`MotionSettings::page_transitions`): a page still fades where
    /// its block says so, and nothing moves.
    OpacityAtOnce,
}

/// One channel of one node on its way to a value (`Player::of_moves`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChannelMove {
    pub node: NodeId,
    pub channel: Channel,
    /// `None`: from what the channel shows when the play starts.
    pub from: Option<f32>,
    pub to: f32,
    /// The part of the play's time this move takes, as shares of it
    /// from 0 to 1: where it starts and where it ends. It goes evenly
    /// through that part, and stands before and after. `None`: the
    /// whole time, along the play's easing.
    ///
    /// Needed by a flight's fade: a box that flies is solid for the
    /// first part of the way and gone before the middle, not fading
    /// all the way.
    pub span: Option<(f32, f32)>,
}

/// What a finished player does (`on:hide=play(x)` hides on finish).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Finish {
    Nothing,
    /// A code-door deferred hide (`Runtime::show(.., false)`): the finish
    /// writes `visibility=gone` and restores every displaced channel.
    Hide(NodeId),
    /// A `when`/arrangement-driven deferred hide (GP19): the node keeps
    /// drawing while its `on:hide` anim plays (`Resolved::hiding`), the
    /// finish restores displaced channels — and writes NO visibility prop,
    /// because a code write would outrank the `when` forever (GPAR57); the
    /// `when`'s own `gone` takes over the moment the override lifts.
    HideWhen(NodeId),
    /// A `back_exit` slot of a `page_transition`
    /// (`Runtime::play_page_slot`): the finish puts back every lane the
    /// slot moved and writes no visibility. Host takes the page off
    /// screen at that moment.
    PutBack,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub anim: StrId,
    tracks: Vec<Track>,
    ptracks: Vec<PropTrack>,
    /// Anim seconds (already multiplied by `speed`).
    pub elapsed: f32,
    pub finish: Finish,
    /// Channels this player owns (a newer player takes them over — WPF SnapshotAndReplace).
    pub owns: Vec<(NodeId, Channel)>,
    /// Prop lanes this player owns — the same take-over law, per (node, key).
    pub owns_props: Vec<(NodeId, PropKey)>,
    /// The chain's length at play start. Kept apart from the tracks so a
    /// player whose channels a newer one took still finishes ON TIME (a
    /// deferred hide hides when the file said, not the moment it lost its
    /// last track).
    total: f32,
    /// `repeat=forever`: the clock wraps at the chain's end instead of finishing.
    pub repeat: bool,
    pub speed: f32,
    /// Set by `stop`: the next `tick` reports the player done without
    /// writing (a stop is not a finish — `finish` does not run).
    pub stopped: bool,
    /// The picture this player plays (`anim … for=`), if it plays one.
    pub picture: Option<PictureClock>,
    /// The Image of `picture` is not on screen: the clock stands, and
    /// the player asks for no frame (`Runtime::tick`).
    ///
    /// Needed because most pictures that move never end: one on a page
    /// part that is hidden would keep a whole program drawing.
    pub is_picture_off_screen: bool,
    /// This player never ends and the program plays no anims
    /// (`MotionSettings::other_anims`): the clock stands, and the player
    /// asks for no frame.
    pub is_stopped_for_less_motion: bool,
}

/// Adds the tracks of `t`, a compiled motion step, on `node`, one for
/// each of `channels`, each `starts_after` seconds later than `t` says.
///
/// `node` is `t.node` for an anim. For the body of an `each page_item`
/// it is the item the page's root stands in for.
///
/// `is_mirrored`: the step plays as its mirror image left to right
/// (`Channel::is_mirrored_left_to_right`).
///
/// `layer`, `live`, `held`, `boxes`: as `Player::new`.
#[inline]
#[allow(clippy::too_many_arguments)]
fn add_motion_tracks(tracks: &mut Vec<Track>, owns: &mut Vec<(NodeId, Channel)>, t: &AnimTrack, node: NodeId, starts_after: f32, is_mirrored: bool, channels: &[Channel], easing: Easing, layer: &mut [Motion], live: &[Motion], held: &[(NodeId, Channel, f32)], boxes: &[RectEpx]) {
    for &channel in channels {
        let axis: f32 = match channel {
            Channel::TranslateX => boxes.get(node.index()).map(|r| r.w.0).unwrap_or(0.0),
            Channel::TranslateY => boxes.get(node.index()).map(|r| r.h.0).unwrap_or(0.0),
            _ => 100.0,
        };
        let side: f32 = if is_mirrored && channel.is_mirrored_left_to_right() { -1.0 } else { 1.0 };
        let raw_from: Option<f32> = t.from.and_then(Value::as_num).map(|v| v * side);
        let raw_to: f32 = t.to.as_num().unwrap_or(0.0) * side;
        let track_from = raw_from.map(|v| if t.from_percent { v / 100.0 * axis } else { v });
        let track_to = if t.to_percent { raw_to / 100.0 * axis } else { raw_to };
        // No box yet (a hidden node): the percents wait for the
        // next layout instead of reading as 0.
        let pending_percent: Option<(Option<f32>, Option<f32>)> = if (t.from_percent || t.to_percent) && axis <= 0.0 {
            Some((if t.from_percent { raw_from } else { None }, if t.to_percent { Some(raw_to) } else { None }))
        } else {
            None
        };
        let shown = live.get(node.index()).map(|m| m.get(channel)).unwrap_or(Motion::IDENTITY.get(channel));
        let base_held = held.iter().any(|h| h.0 == node && h.1 == channel);
        let first_on_channel = !tracks.iter().any(|x| x.node == node && x.channel == channel);
        let from = if t.current {
            Some(shown)
        } else if first_on_channel {
            // The channel is this player's from now on: the layer
            // starts at the pinned `from=`, else at what shows, so
            // taking ownership never jumps the picture.
            layer[node].set(channel, track_from.unwrap_or(shown));
            track_from
        } else {
            // A later step on the channel: a written `from=` starts
            // the step there; with none it goes on from where the
            // channel is when the step starts (`apply_at`).
            track_from
        };
        let lead_in_from = if first_on_channel { Some(if t.current { shown } else { track_from.unwrap_or(shown) }) } else { None };
        tracks.push(Track { node, channel, from, to: track_to, start: t.start + starts_after, duration: t.duration, easing, autoreverse: t.autoreverse, base: shown, base_held, lead_in_from, pending_percent });
        if !owns.contains(&(node, channel)) {
            owns.push((node, channel));
        }
    }
}

/// What the items of one play are measured against, for the steps that
/// read an item's own numbers (`ItemFacts::of`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemScene {
    /// Where the person pressed, in the page's space. None: nothing was
    /// pressed, and the page's middle stands in.
    pub pressed_at: Option<PointEpx>,
    /// Another number each play, for `$item.random`.
    pub seed: u32,
}

/// How the items of one play are spread in time, on top of the seconds
/// each starts after the first.
///
/// Needed because an item's start has two writers in a file: the
/// block's `stagger_by=`, which is the seconds in the items' list, and a
/// step's `offset=` that is a calculation (`offset=0.0006 *
/// $item.distance_from_tap`). A tool's stagger and the block's
/// `stagger_max_total=` hold for both.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemSpread {
    /// Times how much later than the earliest item a step's calculated
    /// `offset=` starts an item. 1.0: as written. 0.0: every item at
    /// the earliest one's time.
    pub scale: f32,
    /// The most a calculated `offset=` starts an item later than the
    /// earliest one, in seconds, after `scale`. `None`: as much as it
    /// comes to.
    pub max_total_sec: Option<f32>,
    /// The item that starts after every other one, and how many seconds
    /// after the last of them (`pressed_item=last`).
    pub last: Option<(NodeId, f32)>,
}

impl ItemSpread {
    /// Every start as the file writes it.
    pub const AS_WRITTEN: ItemSpread = ItemSpread { scale: 1.0, max_total_sec: None, last: None };
}

/// What `calc` comes to for the item with `facts`. `None`: no
/// calculation is written there.
fn calc_number(page: &Page, calc: Calc, facts: &ItemFacts) -> Option<f32> {
    let (first, count): (usize, usize) = (calc.first as usize, calc.count as usize);
    if count == 0 { None } else { page.calc_steps.get(first..first + count).map(|steps| crate::page::work_out(steps, facts)) }
}

/// `t` with the numbers its calculations come to for the item with
/// `facts`: its `from`, its `to`, and its `start` later by its
/// `offset=`.
///
/// `offset_spread`: the least the step's `offset=` comes to among the
/// items of the play, and what an item's seconds above that are
/// multiplied by (`offset_spreads`). `None`: the offset as it comes.
///
/// The start may be under 0: `Player::for_items` counts every step of
/// the play from the earliest one.
fn worked_out(page: &Page, t: &AnimTrack, facts: &ItemFacts, offset_spread: Option<(f32, f32)>) -> AnimTrack {
    let offset: f32 = match (calc_number(page, t.start_calc, facts), offset_spread) {
        (Some(offset), Some((least, times))) => least + (offset - least) * times,
        (Some(offset), None) => offset,
        (None, _) => 0.0,
    };
    AnimTrack { from: calc_number(page, t.from_calc, facts).map(Value::VNum).or(t.from), to: calc_number(page, t.to_calc, facts).map_or(t.to, Value::VNum), start: t.start + offset, ..*t }
}

/// For each step of `anim` whose `offset=` is a calculation, in the
/// file's order: the least it comes to among `items`, and what an
/// item's seconds above that are multiplied by so that `spread` holds.
///
/// Needed before any item's tracks are made: how much later than the
/// earliest item one starts is known only once every item's offset is.
fn offset_spreads(page: &Page, anim: StrId, facts_of: &dyn Fn(usize, NodeId) -> ItemFacts, items: &[(NodeId, f32)], spread: ItemSpread) -> Vec<(f32, f32)> {
    page.anims
        .iter()
        .filter(|t| t.anim == anim && t.start_calc.count != 0)
        .map(|t| {
            let (mut least, mut most): (f32, f32) = (f32::INFINITY, f32::NEG_INFINITY);
            for (place, (node, _)) in items.iter().enumerate() {
                let offset: f32 = calc_number(page, t.start_calc, &facts_of(place, *node)).unwrap_or(0.0);
                (least, most) = (least.min(offset), most.max(offset));
            }
            let widest: f32 = (most - least) * spread.scale;
            let times: f32 = match spread.max_total_sec {
                Some(max_total_sec) if widest > max_total_sec => max_total_sec / (most - least),
                _ => spread.scale,
            };
            (if least.is_finite() { least } else { 0.0 }, times)
        })
        .collect()
}

/// The four lists a `Player` keeps: its tracks, its prop tracks, and
/// what each kind owns.
type PlayerLists = (Vec<Track>, Vec<PropTrack>, Vec<(NodeId, Channel)>, Vec<(NodeId, PropKey)>);

impl Player {
    /// Instantiates the anim's tracks for the page. A track's authored
    /// `from=` is written at play start and held until the track begins
    /// (a staggered entrance never flashes its base) — for the FIRST
    /// track on a channel only; a later track on the same channel starts
    /// at its own `from=`, and with none it goes on from the value the
    /// channel has when the track begins. `from=current` captures the
    /// live value now, at play start.
    ///
    /// `layer` is the anim layer this player writes; `live` is the value
    /// each channel SHOWS right now (the ladder, or an anim that owns it)
    /// and `held` the finished anims' end poses still standing — the base a
    /// later `stop(restore)` returns to.
    /// `pvals`/`plive`/`pheld` are the prop-lane analogs of
    /// `layer`/`live`/`held` (GP40); `variant` derefs a `to=` written as a
    /// mode-flipping palette word at PLAY start (a variant flip mid-play
    /// keeps the play's colors — the next play reads the new mode).
    /// `boxes` are the nodes' last laid-out rects (the runtime's `glide`
    /// memory): a `%` endpoint on a translate lane is that fraction of
    /// the node's width (x) or height (y); with no layout yet the box is
    /// empty and the endpoint is 0.
    ///
    /// `lists_of` is a player that ended. Its four lists are emptied and
    /// filled for this play, so a play that has such a player makes no
    /// list anew. Needed because a page slides in and out all day: with
    /// new lists at every start, each start allocated.
    #[allow(clippy::too_many_arguments)]
    pub fn new(page: &Page, anim: StrId, layer: &mut [Motion], live: &[Motion], held: &[(NodeId, Channel, f32)], pvals: &mut Vec<(NodeId, PropKey, Value)>, plive: &[(NodeId, PropKey, Value)], pheld: &[(NodeId, PropKey, Value)], variant: StrId, finish: Finish, boxes: &[RectEpx], lists_of: Option<Player>) -> Player {
        let (mut tracks, mut ptracks, mut owns, mut owns_props): PlayerLists = match lists_of {
            Some(mut ended) => {
                ended.tracks.clear();
                ended.ptracks.clear();
                ended.owns.clear();
                ended.owns_props.clear();
                (ended.tracks, ended.ptracks, ended.owns, ended.owns_props)
            }
            None => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
        };
        let head = page.anim_heads.iter().find(|h| h.anim == anim);
        for t in page.anims.iter().filter(|t| t.anim == anim) {
            let easing = if t.easing == NO_STR { Easing::LINEAR } else { Easing::parse(page.str(t.easing)).unwrap_or(Easing::LINEAR) };
            let word = page.str(t.channel);
            let Some(channels) = Channel::parse(word) else {
                let Some((key, _)) = lane_of(page, t.channel) else { continue };
                let dv = |v: Value| crate::runtime::deref(page, variant, v).for_key(key);
                let shown = get_pval(plive, t.node, key).unwrap_or(lane_at_rest(page, key, word.ends_with(".a")));
                let base_held = pheld.iter().any(|h| h.0 == t.node && h.1 == key);
                let first = !ptracks.iter().any(|x| x.node == t.node && x.key == key);
                let t_from = t.from.map(dv);
                let t_to = dv(t.to);
                let from = if t.current {
                    Some(shown)
                } else if first {
                    // The lane is this player's from now on: the layer
                    // starts at the pinned `from=`, else at what shows,
                    // so taking ownership never jumps the picture.
                    set_pval(pvals, t.node, key, t_from.unwrap_or(shown));
                    t_from
                } else {
                    // A later step on the lane: a written `from=` starts
                    // the step there; with none it goes on from where the
                    // lane is when the step starts (`apply_at`).
                    t_from
                };
                let lead_in_from = if first { Some(if t.current { shown } else { t_from.unwrap_or(shown) }) } else { None };
                ptracks.push(PropTrack { node: t.node, key, from, to: t_to, start: t.start, duration: t.duration, easing, autoreverse: t.autoreverse, base: shown, base_held, lead_in_from });
                if !owns_props.contains(&(t.node, key)) {
                    owns_props.push((t.node, key));
                }
                continue;
            };
            add_motion_tracks(&mut tracks, &mut owns, t, t.node, 0.0, false, channels, easing, layer, live, held, boxes);
        }
        let total = tracks.iter().map(Track::end).chain(ptracks.iter().map(PropTrack::end)).fold(0.0, f32::max);
        let picture: Option<PictureClock> = ptracks.iter().find(|t| t.key == PropKey::PictureTime).map(|t| PictureClock { node: t.node, source: NO_IMAGE, loops: None });
        Player { anim, tracks, ptracks, elapsed: 0.0, finish, owns, owns_props, total, repeat: head.map(|h| h.repeat).unwrap_or(false), speed: head.map(|h| h.speed).unwrap_or(1.0).max(0.001), stopped: false, picture, is_picture_off_screen: false, is_stopped_for_less_motion: false }
    }

    /// A player of `anim`, the body of an `each page_item` of a
    /// `page_transition`, for `items`: each box with the seconds it
    /// starts after the first.
    ///
    /// Needed apart from `new` because the anim's tracks are on the
    /// page's root, which stands in for an item: which boxes are items
    /// is known when the slot plays. The body moves motion channels
    /// alone, so this player has no prop lane.
    ///
    /// `lines`: which of the body's lines play. `SlotLines::OpacityAtOnce`
    /// reads no item's seconds.
    ///
    /// `is_every_other_item_mirrored`: the second item of `items`, the
    /// fourth and so on play the body as its mirror image left to right
    /// (`every_other_item=mirrored`).
    ///
    /// `layer`, `live`, `held`, `finish`, `boxes`, `lists_of`: as `new`.
    #[allow(clippy::too_many_arguments)]
    pub fn for_items(page: &Page, anim: StrId, items: &[(NodeId, f32)], scene: ItemScene, spread: ItemSpread, lines: SlotLines, is_every_other_item_mirrored: bool, layer: &mut [Motion], live: &[Motion], held: &[(NodeId, Channel, f32)], finish: Finish, boxes: &[RectEpx], lists_of: Option<Player>) -> Player {
        let (mut tracks, mut ptracks, mut owns, mut owns_props): PlayerLists = match lists_of {
            Some(ended) => (ended.tracks, ended.ptracks, ended.owns, ended.owns_props),
            None => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
        };
        tracks.clear();
        ptracks.clear();
        owns.clear();
        owns_props.clear();
        let page_box: RectEpx = boxes.first().copied().unwrap_or(RectEpx::ZERO);
        let facts_of = |place: usize, node: NodeId| -> ItemFacts { ItemFacts::of(place, items.len(), boxes.get(node.index()).copied().unwrap_or(page_box), page_box, scene.pressed_at, scene.seed) };
        // Made only on a page that has a step with a calculation, and
        // empty unless one of this anim's `offset=` is one: a page that
        // slides all day makes no list here.
        let spreads: Vec<(f32, f32)> = if page.calc_steps.is_empty() || lines != SlotLines::All { Vec::new() } else { offset_spreads(page, anim, &facts_of, items, spread) };
        // The earliest start a step has among the items, as the file
        // writes it. The play counts from there, so only how much
        // later one item is than another shows: a wave worked out
        // from where each item is on the page starts with its first
        // item, though no item is in the page's corner. A step with
        // no calculation takes part with the start it has.
        let earliest: f32 = if spreads.is_empty() {
            0.0
        } else {
            let mut next_spread: usize = 0;
            let mut earliest: f32 = f32::INFINITY;
            for t in page.anims.iter().filter(|t| t.anim == anim) {
                let least: f32 = if t.start_calc.count == 0 { 0.0 } else { spreads.get(next_spread).map_or(0.0, |(least, _)| *least) };
                next_spread += usize::from(t.start_calc.count != 0);
                earliest = earliest.min(t.start + least);
            }
            if earliest.is_finite() { earliest } else { 0.0 }
        };
        // How much later than its place in the order the last item
        // starts (`ItemSpread::last`). An item's start is its seconds
        // in `items`, and what the first calculated `offset=` adds.
        let first_offset: Option<(&AnimTrack, (f32, f32))> = page.anims.iter().find(|t| t.anim == anim && t.start_calc.count != 0).zip(spreads.first().copied());
        let start_of = |place: usize, node: NodeId, starts_after: f32| -> f32 {
            starts_after + first_offset.map_or(0.0, |(t, (least, times))| (calc_number(page, t.start_calc, &facts_of(place, node)).unwrap_or(least) - least) * times)
        };
        let last_waits: Option<(NodeId, f32)> = spread.last.filter(|_| lines == SlotLines::All).and_then(|(last, after_sec)| {
            let own: f32 = items.iter().enumerate().find(|(_, (node, _))| *node == last).map(|(place, (node, starts_after))| start_of(place, *node, *starts_after))?;
            let others: f32 = items.iter().enumerate().filter(|(_, (node, _))| *node != last).map(|(place, (node, starts_after))| start_of(place, *node, *starts_after)).fold(f32::NEG_INFINITY, f32::max);
            others.is_finite().then_some((last, others + after_sec - own))
        });
        for (place, &(node, starts_after)) in items.iter().enumerate() {
            let starts_after: f32 = starts_after - earliest + last_waits.filter(|(last, _)| *last == node).map_or(0.0, |(_, waits)| waits);
            let is_mirrored: bool = is_every_other_item_mirrored && place % 2 == 1;
            // Where the item's next `opacity` line starts
            // (`SlotLines::OpacityAtOnce`).
            let mut opacity_end: f32 = 0.0;
            // The item's own numbers, for the steps that read them.
            // Worked out only on a page that has such a step.
            let facts: Option<ItemFacts> = if page.calc_steps.is_empty() { None } else { Some(facts_of(place, node)) };
            // Which of `spreads` the next step with a calculated
            // `offset=` takes.
            let mut next_spread: usize = 0;
            for t in page.anims.iter().filter(|t| t.anim == anim) {
                let offset_spread: Option<(f32, f32)> = if t.start_calc.count != 0 { spreads.get(next_spread).copied() } else { None };
                next_spread += usize::from(t.start_calc.count != 0);
                let worked: AnimTrack;
                let t: &AnimTrack = match &facts {
                    Some(facts) if t.has_calc() => {
                        worked = worked_out(page, t, facts, offset_spread);
                        &worked
                    }
                    _ => t,
                };
                let Some(channels) = Channel::parse(page.str(t.channel)) else { continue };
                let easing: Easing = if t.easing == NO_STR { Easing::LINEAR } else { Easing::parse(page.str(t.easing)).unwrap_or(Easing::LINEAR) };
                match lines {
                    SlotLines::All => add_motion_tracks(&mut tracks, &mut owns, t, node, starts_after, is_mirrored, channels, easing, layer, live, held, boxes),
                    SlotLines::OpacityAtOnce if channels == [Channel::Opacity] => {
                        let line: AnimTrack = AnimTrack { start: opacity_end, ..*t };
                        add_motion_tracks(&mut tracks, &mut owns, &line, node, 0.0, false, channels, easing, layer, live, held, boxes);
                        opacity_end += if t.autoreverse { 2.0 * t.duration } else { t.duration };
                    }
                    SlotLines::OpacityAtOnce => {}
                }
            }
        }
        let total: f32 = tracks.iter().map(Track::end).fold(0.0, f32::max);
        Player { anim, tracks, ptracks, elapsed: 0.0, finish, owns, owns_props, total, repeat: false, speed: 1.0, stopped: false, picture: None, is_picture_off_screen: false, is_stopped_for_less_motion: false }
    }

    /// A player named `anim` that plays `moves`, all of them from
    /// `starts_after` seconds on, for `seconds`, along `easing`.
    ///
    /// Needed for motion no file writes, which is known when it starts:
    /// the flight of a shared item from one page's box to another's.
    ///
    /// `layer`, `live`, `held`, `finish`, `lists_of`: as `new`.
    #[allow(clippy::too_many_arguments)]
    pub fn of_moves(anim: StrId, moves: &[ChannelMove], starts_after: f32, seconds: f32, easing: Easing, layer: &mut [Motion], live: &[Motion], held: &[(NodeId, Channel, f32)], finish: Finish, lists_of: Option<Player>) -> Player {
        let (mut tracks, mut ptracks, mut owns, mut owns_props): PlayerLists = match lists_of {
            Some(ended) => (ended.tracks, ended.ptracks, ended.owns, ended.owns_props),
            None => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
        };
        tracks.clear();
        ptracks.clear();
        owns.clear();
        owns_props.clear();
        for &ChannelMove { node, channel, from, to, span } in moves {
            let shown: f32 = live.get(node.index()).map_or(Motion::IDENTITY.get(channel), |motion| motion.get(channel));
            let start: f32 = from.unwrap_or(shown);
            layer[node].set(channel, start);
            let is_base_held: bool = held.iter().any(|h| h.0 == node && h.1 == channel);
            let (begins, lasts, easing): (f32, f32, Easing) = match span {
                Some((from_share, to_share)) => (starts_after + from_share * seconds, ((to_share - from_share) * seconds).max(0.001), Easing::LINEAR),
                None => (starts_after, seconds, easing),
            };
            tracks.push(Track { node, channel, from: Some(start), to, start: begins, duration: lasts, easing, autoreverse: false, base: shown, base_held: is_base_held, lead_in_from: Some(start), pending_percent: None });
            if !owns.contains(&(node, channel)) {
                owns.push((node, channel));
            }
        }
        Player { anim, tracks, ptracks, elapsed: 0.0, finish, owns, owns_props, total: starts_after + seconds, repeat: false, speed: 1.0, stopped: false, picture: None, is_picture_off_screen: false, is_stopped_for_less_motion: false }
    }

    /// A player that moves the picture of `node`, an Image, again and again
    /// (`is_playing=true`).
    ///
    /// Its picture has no length yet: call `start_picture` next.
    ///
    /// `anim`, `lists_of`: as `of_moves`.
    pub fn of_playing_picture(anim: StrId, node: NodeId, lists_of: Option<Player>) -> Player {
        let (mut tracks, mut ptracks, mut owns, mut owns_props): PlayerLists = match lists_of {
            Some(ended) => (ended.tracks, ended.ptracks, ended.owns, ended.owns_props),
            None => (Vec::new(), Vec::new(), Vec::new(), Vec::new()),
        };
        tracks.clear();
        ptracks.clear();
        owns.clear();
        owns_props.clear();
        let zero: Value = Value::VNum(0.0);
        ptracks.push(PropTrack { node, key: PropKey::PictureTime, from: Some(zero), to: zero, start: 0.0, duration: 0.0, easing: Easing::LINEAR, autoreverse: false, base: zero, base_held: false, lead_in_from: Some(zero) });
        owns_props.push((node, PropKey::PictureTime));
        let picture: Option<PictureClock> = Some(PictureClock { node, source: NO_IMAGE, loops: None });
        Player { anim, tracks, ptracks, elapsed: 0.0, finish: Finish::Nothing, owns, owns_props, total: 0.0, repeat: true, speed: 1.0, stopped: false, picture, is_picture_off_screen: false, is_stopped_for_less_motion: false }
    }

    /// Seconds until this player's first track starts to move; below
    /// zero, how long it has moved.
    pub fn starts_in(&self) -> f32 {
        self.tracks.first().map_or(0.0, |track| track.start) - self.elapsed
    }

    /// True for a player with no end of its own: `repeat=forever`, or a
    /// picture that loops or never stops.
    pub fn is_endless(&self) -> bool {
        self.repeat || self.total >= PICTURE_NEVER_ENDS_SECONDS
    }

    /// True while this player's clock stands and it asks for no frame:
    /// its picture is off screen, or it never ends and the program plays
    /// no anims.
    #[inline]
    pub fn is_clock_standing(&self) -> bool {
        self.is_picture_off_screen || self.is_stopped_for_less_motion
    }

    /// Puts every channel and lane where the last step has it, in this
    /// call. The next `tick` ends the player: what follows its end runs
    /// then.
    ///
    /// Needed while the program plays no anims: a play shows its end in
    /// the frame it was asked in, and no frame shows where it starts.
    pub fn go_to_end(&mut self, motion: &mut [Motion], pvals: &mut Vec<(NodeId, PropKey, Value)>) {
        self.elapsed = self.total;
        self.apply_at(self.total, motion, pvals);
    }

    /// Starts the clock of the picture this player plays at its
    /// beginning, for the picture `source` whose motion lasts `end`
    /// (`None`: a picture with no motion, which a play ends at once).
    ///
    /// Needed because how long a picture's motion lasts is in the
    /// picture's file, which a page's compile never reads: a play learns
    /// it here, and again when the Image shows another picture.
    ///
    /// Does nothing for a player of an anim that plays no picture.
    pub fn start_picture(&mut self, source: ImageKey, end: Option<crate::outlines::MotionEnd>, pvals: &mut Vec<(NodeId, PropKey, Value)>) {
        use crate::outlines::MotionEnd;
        let Some(picture) = &mut self.picture else { return };
        let (length, loops): (f32, Option<(f32, f32)>) = match end {
            None => (0.0, None),
            Some(MotionEnd::At(end)) => (end.0.max(0.0), None),
            Some(MotionEnd::Loops { from, every }) => (PICTURE_NEVER_ENDS_SECONDS, Some((from.0, every.0))),
            Some(MotionEnd::Never) => (PICTURE_NEVER_ENDS_SECONDS, None),
        };
        picture.source = source;
        picture.loops = loops;
        let node: NodeId = picture.node;
        for track in self.ptracks.iter_mut().filter(|t| t.key == PropKey::PictureTime) {
            track.to = Value::VNum(length);
            track.duration = length;
        }
        self.elapsed = 0.0;
        self.total = self.tracks.iter().map(Track::end).chain(self.ptracks.iter().map(PropTrack::end)).fold(0.0, f32::max);
        if self.owns_props.contains(&(node, PropKey::PictureTime)) {
            set_pval(pvals, node, PropKey::PictureTime, Value::VNum(0.0));
        }
    }

    pub fn length(&self) -> f32 {
        self.total
    }

    /// Resolves the `%` endpoints that had no box at play time against
    /// the nodes' fresh rects (the runtime's `glide`): the track's from
    /// and to become the fractions of the box, the layer jumps to the
    /// from pose so the node's first laid-out frame already shows it
    /// displaced (a sheet's first frame is below the screen, not at its
    /// seat). Returns whether anything resolved.
    pub fn resolve_pending_percent(&mut self, boxes: &[RectEpx], layer: &mut [Motion]) -> bool {
        let mut resolved: bool = false;
        for track in &mut self.tracks {
            let Some((pct_from, pct_to)) = track.pending_percent else { continue };
            let axis: f32 = match track.channel {
                Channel::TranslateX => boxes.get(track.node.index()).map(|r| r.w.0).unwrap_or(0.0),
                Channel::TranslateY => boxes.get(track.node.index()).map(|r| r.h.0).unwrap_or(0.0),
                _ => 100.0,
            };
            if axis <= 0.0 {
                continue;
            }
            if let Some(p) = pct_from {
                let from: f32 = p / 100.0 * axis;
                track.from = Some(from);
                if track.lead_in_from.is_some() {
                    track.lead_in_from = Some(from);
                }
                layer[track.node].set(track.channel, from);
            }
            if let Some(p) = pct_to {
                track.to = p / 100.0 * axis;
            }
            track.pending_percent = None;
            resolved = true;
        }
        resolved
    }

    /// A newer player takes `(node, channel)`: this player's tracks on it
    /// go (its clock and finish stay), and the value the channel had
    /// before ANY player wrote it comes back for the taker to inherit, so
    /// a later `stop(restore)` lands there and not mid-flight.
    pub fn hand_over(&mut self, node: NodeId, channel: Channel) -> Option<(f32, bool)> {
        let base = self.tracks.iter().find(|t| t.node == node && t.channel == channel).map(|t| (t.base, t.base_held));
        self.tracks.retain(|t| !(t.node == node && t.channel == channel));
        self.owns.retain(|o| *o != (node, channel));
        base
    }

    pub fn inherit_base(&mut self, node: NodeId, channel: Channel, base: (f32, bool)) {
        for t in self.tracks.iter_mut().filter(|t| t.node == node && t.channel == channel) {
            t.base = base.0;
            t.base_held = base.1;
        }
    }

    /// `hand_over`, for a prop lane (GP40): the taker inherits the true base.
    pub fn hand_over_prop(&mut self, node: NodeId, key: PropKey) -> Option<(Value, bool)> {
        let base = self.ptracks.iter().find(|t| t.node == node && t.key == key).map(|t| (t.base, t.base_held));
        self.ptracks.retain(|t| !(t.node == node && t.key == key));
        self.owns_props.retain(|o| *o != (node, key));
        // A picture's clock has no end of its own to keep: a player
        // that gave its clock away would otherwise stay for as long as a
        // picture that never ends.
        if key == PropKey::PictureTime && self.picture.is_some_and(|picture| picture.node == node) {
            self.picture = None;
            self.is_picture_off_screen = false;
            self.total = self.tracks.iter().map(Track::end).chain(self.ptracks.iter().map(PropTrack::end)).fold(0.0, f32::max);
        }
        base
    }

    pub fn inherit_base_prop(&mut self, node: NodeId, key: PropKey, base: (Value, bool)) {
        for t in self.ptracks.iter_mut().filter(|t| t.node == node && t.key == key) {
            t.base = base.0;
            t.base_held = base.1;
        }
    }

    /// The value channel `(node, channel)` had before this play, and
    /// whether that value was a held end pose. `None`: this player has
    /// no track on it. `owned_bases` gives the same for every owned
    /// channel as a new list; this one allocates nothing.
    pub fn base_of(&self, node: NodeId, channel: Channel) -> Option<(f32, bool)> {
        self.tracks.iter().find(|t| t.node == node && t.channel == channel).map(|t| (t.base, t.base_held))
    }

    /// `base_of`, for a prop lane.
    pub fn base_of_prop(&self, node: NodeId, key: PropKey) -> Option<(Value, bool)> {
        self.ptracks.iter().find(|t| t.node == node && t.key == key).map(|t| (t.base, t.base_held))
    }

    /// `owned_bases`, for the prop lanes.
    pub fn owned_bases_props(&self) -> Vec<(NodeId, PropKey, Value, bool)> {
        self.owns_props.iter().filter_map(|(n, k)| self.ptracks.iter().find(|t| t.node == *n && t.key == *k).map(|t| (*n, *k, t.base, t.base_held))).collect()
    }

    /// Per owned channel: the value it had before this play and whether
    /// that value was a held end pose (see `Track::base_held`).
    pub fn owned_bases(&self) -> Vec<(NodeId, Channel, f32, bool)> {
        self.owns.iter().filter_map(|(n, c)| self.tracks.iter().find(|t| t.node == *n && t.channel == *c).map(|t| (*n, *c, t.base, t.base_held))).collect()
    }

    /// Writes every channel for anim time `t` (idempotent, so a repeat
    /// wrap replays the chain from its start).
    fn apply_at(&mut self, t: f32, motion: &mut [Motion], pvals: &mut Vec<(NodeId, PropKey, Value)>) {
        for track in &mut self.ptracks {
            if t < track.start {
                if let Some(f) = track.lead_in_from {
                    set_pval(pvals, track.node, track.key, f);
                }
                continue;
            }
            if track.from.is_none() {
                track.from = get_pval(pvals, track.node, track.key).or(Some(track.to));
            }
            let from = track.from.unwrap_or(track.to);
            let local = t - track.start;
            let value = if track.duration <= 0.0 {
                track.to
            } else if track.key == PropKey::PictureTime {
                // A clock: the seconds themselves, not a share of the
                // way to a number of years.
                Value::VNum(local.min(track.duration))
            } else if track.autoreverse && local > track.duration {
                let back = ((local - track.duration) / track.duration).min(1.0);
                lerp_value(track.to, from, track.easing.apply(back))
            } else {
                lerp_value(from, track.to, track.easing.apply((local / track.duration).min(1.0)))
            };
            set_pval(pvals, track.node, track.key, value);
        }
        for track in &mut self.tracks {
            if t < track.start {
                if let Some(f) = track.lead_in_from {
                    motion[track.node].set(track.channel, f);
                }
                continue;
            }
            if track.from.is_none() {
                track.from = Some(motion[track.node].get(track.channel));
            }
            let from = track.from.unwrap_or(track.to);
            let local = t - track.start;
            let value = if track.duration <= 0.0 {
                track.to
            } else if track.autoreverse && local > track.duration {
                let back = ((local - track.duration) / track.duration).min(1.0);
                lerp(track.to, from, track.easing.apply(back))
            } else {
                lerp(from, track.to, track.easing.apply((local / track.duration).min(1.0)))
            };
            motion[track.node].set(track.channel, value);
        }
    }

    /// Advances and writes the channels; true while still playing.
    pub fn tick(&mut self, dt: f32, motion: &mut [Motion], pvals: &mut Vec<(NodeId, PropKey, Value)>) -> bool {
        if self.stopped {
            return false;
        }
        self.elapsed += dt * self.speed;
        if let Some(PictureClock { loops: Some((from, every)), .. }) = self.picture
            && self.elapsed >= from + 2.0 * every
        {
            self.elapsed -= every;
        }
        let total = self.length();
        if self.repeat && total > 0.0 {
            let t = self.elapsed % total;
            self.apply_at(t, motion, pvals);
            return true;
        }
        let t = self.elapsed.min(total);
        self.apply_at(t, motion, pvals);
        self.elapsed < total
    }

    /// WPF Storyboard.Stop: every channel back to the value it had before
    /// the play (`restore`), or left where it is. Owned channels only —
    /// a channel a newer player took over is that player's to restore.
    /// The layer value only matters while something owns the channel; the
    /// runtime decides what stays owned (`Runtime::stop`).
    pub fn stop(&mut self, restore: bool, layer: &mut [Motion], pvals: &mut Vec<(NodeId, PropKey, Value)>) {
        self.stopped = true;
        if restore {
            for track in &self.tracks {
                if self.owns.contains(&(track.node, track.channel)) {
                    layer[track.node].set(track.channel, track.base);
                }
            }
            for track in &self.ptracks {
                if self.owns_props.contains(&(track.node, track.key)) {
                    set_pval(pvals, track.node, track.key, track.base);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn easing_endpoints_and_shapes() {
        for name in ["linear", "sine_in", "quad_out", "cubic_in_out", "quart", "quint_in", "circle_out", "expo_in", "power", "back_out", "elastic_out", "bounce_out", "bounce_in"] {
            let e = Easing::parse(name).unwrap();
            assert!((e.apply(0.0)).abs() < 1e-3, "{name} at 0 = {}", e.apply(0.0));
            assert!((e.apply(1.0) - 1.0).abs() < 1e-3, "{name} at 1 = {}", e.apply(1.0));
        }
        // Bare name = ease-out; ease-out of cubic is above the line.
        let c = Easing::parse("cubic").unwrap();
        assert_eq!(c.mode, Mode::Out);
        assert!(c.apply(0.5) > 0.5);
        assert!(Easing::parse("cubic_in").unwrap().apply(0.5) < 0.5);
        // back_out overshoots past 1 on its way.
        let b = Easing::parse("back_out").unwrap();
        assert!((0..20).any(|i| b.apply(i as f32 / 20.0) > 1.0));
        assert!(Easing::parse("nope").is_none());
    }

    /// WPF BounceEase(Bounces=3, Bounciness=2) ease-in, the numbers the
    /// Godot gogo port produces (gogo_easing.gd): the curve must never be
    /// NaN (a NaN offset made the crop panel vanish).
    #[test]
    fn bounce_matches_the_reference_numbers() {
        let e = Easing::parse("bounce_in").unwrap();
        for (t, want) in [(0.1, 0.0475), (0.25, 0.1094), (0.5, 0.4688)] {
            let got = e.apply(t);
            assert!(got.is_finite() && (got - want).abs() < 2e-3, "bounce_in({t}) = {got}, want {want}");
        }
        // Parameters change the curve (crop_page: bounces=1, bounciness=2.4).
        let p = Easing::parse("bounce_out(1,2.4)").unwrap();
        assert_eq!(p.params, [Some(1.0), Some(2.4), None, None]);
        assert_eq!(p.to_word(), "bounce_out(1,2.4)");
        assert!((p.apply(0.5) - e.apply(0.5)).abs() > 1e-3);
        assert!((0..=20).all(|i| p.apply(i as f32 / 20.0).is_finite()));
        assert!((Easing::parse("power_in(3)").unwrap().apply(0.5) - 0.125).abs() < 1e-5);
    }

    /// `bezier(…)` is the curve CSS writes `cubic-bezier(…)`: CSS's
    /// `ease-in` is 0.315 of the way at half time.
    #[test]
    fn a_bezier_bends_time_as_css_does() {
        let ease_in = Easing::parse("bezier(0.42,0,1,1)").unwrap();
        assert!((ease_in.apply(0.5) - 0.315).abs() < 2e-3, "{}", ease_in.apply(0.5));
        assert_eq!((ease_in.apply(0.0), ease_in.apply(1.0)), (0.0, 1.0));
        assert_eq!(ease_in.to_word(), "bezier(0.42,0,1,1)");
        // Above 1 on the way: a curve that goes past its end and comes back.
        assert!(Easing::parse("bezier(0.3,1.6,0.6,1)").unwrap().apply(0.5) > 1.0);
        assert_eq!([Easing::parse("bezier"), Easing::parse("bezier(0.4,0,1)"), Easing::parse("bezier(1.2,0,1,1)"), Easing::parse("bezier_in(0.4,0,1,1)")], [None, None, None, None]);
    }

    #[test]
    fn tween_lerps_numbers_and_colors() {
        let mut t = Tween { node: NodeId::new(0), key: PropKey::Opacity, from: Value::VNum(0.0), to: Value::VNum(1.0), elapsed: 0.0, duration: 1.0, easing: Easing::LINEAR };
        t.elapsed = 0.25;
        assert_eq!(t.value(), Value::VNum(0.25));
        // Colors mix under the one law (premultiplied Oklab, crate::color)
        // — the midpoint is the perceptual middle, not the byte middle.
        let c = lerp_value(Value::VColor(Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 255])), Value::VColor(Color_Straight_Srgb_4xU8_RGBA([200, 100, 0, 255])), 0.5);
        assert_eq!(c, Value::VColor(Color_Straight_Srgb_4xU8_RGBA([76, 34, 0, 255])));
    }
}
