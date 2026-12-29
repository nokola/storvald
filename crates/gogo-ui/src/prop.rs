//! Property keys that know their value's type: `prop::WIDTH`,
//! `prop::OPACITY`, `prop::HALIGN`.
//!
//! Needed because a `PropKey` says nothing of what it holds: a number
//! written where a length goes, or a mistyped word, built and showed as a
//! stopped program or as nothing on screen. With a `Key<T>` the build
//! refuses it:
//!
//! ```
//! use gogo_ui::{Epx, prop};
//! # use gogo_ui::runtime::Runtime;
//! # fn write(rt: &mut Runtime, node: gogo_ui::NodeId) {
//! rt.set_prop(node, prop::WIDTH, Epx(120.0));
//! rt.set_prop(node, prop::OPACITY, 0.5);
//! rt.set_prop(node, prop::HALIGN, prop::Halign::Left);
//! # }
//! ```
//!
//! A plain number for a length does not build:
//!
//! ```compile_fail
//! use gogo_ui::prop;
//! # use gogo_ui::runtime::Runtime;
//! # fn write(rt: &mut Runtime, node: gogo_ui::NodeId) {
//! rt.set_prop(node, prop::WIDTH, 120.0);
//! # }
//! ```
//!
//! A constant is named as a file writes its word: `halign=` is
//! `prop::HALIGN`, `scale.x` is `prop::SCALE_X`.
//!
//! One word holds two kinds: `from=` is a point of the box on a Gradient
//! (`prop::FROM`) and an angle on an Arc (`prop::ARC_FROM`).
//!
//! Not here: a key whose value has no one Rust type. A widget's own
//! parameter, a list (`stops=`, `dash=`), a text (`set_text`), a font
//! (`set_font`) and a few words (`seat=`, `aspect=`, `automatic=`) go
//! through `Runtime::set_prop_raw`.

use std::marker::PhantomData;

pub use crate::draw::{Fit, GradientKind, Sampling};
pub use crate::outlines::motion::Seconds;
pub use crate::page::Visibility;
use crate::page::{Color_Straight_Srgb_4xU8_RGBA, ImageKey, NodeId, Page, PropKey, Value};
use crate::runtime::Resolved;
use crate::units::{Epx, SizeEpx};

/// A property's key with the type of its value.
///
/// Made only by this module's constants and its two calls
/// (`stop_color`, `stop_offset`), so a key cannot be paired with a type
/// its property does not hold.
pub struct Key<T> {
    key: PropKey,
    holds: PhantomData<fn() -> T>,
}

impl<T> Clone for Key<T> {
    fn clone(&self) -> Key<T> {
        *self
    }
}

impl<T> Copy for Key<T> {}

impl<T> Key<T> {
    const fn new(key: PropKey) -> Key<T> {
        Key { key, holds: PhantomData }
    }

    /// The key as gogo stores it.
    #[inline]
    pub const fn key(self) -> PropKey {
        self.key
    }
}

/// A typed key given where a call takes a stored one:
/// `rt.clear_prop(node, prop::WIDTH)`.
///
/// Needed so the call that takes a write back names the property as the
/// write did.
impl<T> From<Key<T>> for PropKey {
    #[inline]
    fn from(key: Key<T>) -> PropKey {
        key.key
    }
}

/// A type a property holds: how it is stored, and how it is read back.
pub trait PropValue: Sized {
    /// The value as gogo stores it.
    fn into_value(self) -> Value;

    /// The stored value as this type.
    ///
    /// Returns `None` for a stored value of another kind: a word where
    /// a length is asked (`width=fill` read as `Epx`), a value the file
    /// never wrote.
    fn from_value(value: Value, page: &Page, key: PropKey) -> Option<Self>;

    /// `node`'s property as this type, as a frame shows it.
    ///
    /// Needed as a hook for a type whose shown value is more than what
    /// is stored: a color takes its `color.a` and a gradient's declared
    /// stop into account.
    #[inline]
    fn read(res: &Resolved, page: &Page, node: NodeId, key: PropKey) -> Option<Self> {
        Self::from_value(res.prop_by_id(page, node, key)?, page, key)
    }
}

/// What may be written to a property that holds `T`: a `T`, or what
/// plainly is one (an `Epx` for a `Sizing`).
#[diagnostic::on_unimplemented(
    message = "this property holds `{T}`, and `{Self}` is not one",
    label = "write a `{T}` here",
    note = "a length is written `Epx(120.0)`; a plain number (`0.5`) has no unit"
)]
pub trait WriteAs<T> {
    fn write_as(self) -> T;
}

impl<T: PropValue> WriteAs<T> for T {
    #[inline]
    fn write_as(self) -> T {
        self
    }
}

impl WriteAs<Sizing> for Epx {
    #[inline]
    fn write_as(self) -> Sizing {
        Sizing::Exact(self)
    }
}

impl PropValue for Epx {
    #[inline]
    fn into_value(self) -> Value {
        Value::VLen(self)
    }

    #[inline]
    fn from_value(value: Value, _page: &Page, _key: PropKey) -> Option<Epx> {
        value.as_len()
    }
}

impl PropValue for f32 {
    #[inline]
    fn into_value(self) -> Value {
        Value::VNum(self)
    }

    #[inline]
    fn from_value(value: Value, _page: &Page, _key: PropKey) -> Option<f32> {
        value.as_num()
    }
}

/// A time on a picture's own clock (`PICTURE_TIME`): stored as a plain
/// number of seconds.
impl PropValue for Seconds {
    #[inline]
    fn into_value(self) -> Value {
        Value::VNum(self.0)
    }

    #[inline]
    fn from_value(value: Value, _page: &Page, _key: PropKey) -> Option<Seconds> {
        value.as_num().map(Seconds)
    }
}

/// How heavy a box's letters are (`font_weight=`): stored as a plain
/// number, 100 to 900 for the weights that have names.
impl PropValue for crate::font_style::FontWeight {
    #[inline]
    fn into_value(self) -> Value {
        Value::VNum(f32::from(self.0))
    }

    #[inline]
    fn from_value(value: Value, _page: &Page, _key: PropKey) -> Option<crate::font_style::FontWeight> {
        value.as_num().and_then(crate::font_style::FontWeight::from_number)
    }
}

/// A count (`col_span=`, `max_length=`): stored as a plain number.
impl PropValue for u32 {
    #[inline]
    fn into_value(self) -> Value {
        Value::VNum(self as f32)
    }

    #[inline]
    fn from_value(value: Value, _page: &Page, _key: PropKey) -> Option<u32> {
        value.as_num().filter(|n| *n >= 0.0).map(|n| n as u32)
    }
}

impl PropValue for bool {
    #[inline]
    fn into_value(self) -> Value {
        Value::VBool(self)
    }

    #[inline]
    fn from_value(value: Value, _page: &Page, _key: PropKey) -> Option<bool> {
        match value {
            Value::VBool(is_on) => Some(is_on),
            _ => None,
        }
    }
}

impl PropValue for Color_Straight_Srgb_4xU8_RGBA {
    #[inline]
    fn into_value(self) -> Value {
        Value::VColor(self)
    }

    #[inline]
    fn from_value(value: Value, _page: &Page, _key: PropKey) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        match value {
            Value::VColor(color) | Value::VStop { color, .. } => Some(color),
            _ => None,
        }
    }

    #[inline]
    fn read(res: &Resolved, page: &Page, node: NodeId, key: PropKey) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        res.color_by_id(page, node, key)
    }
}

impl PropValue for ImageKey {
    #[inline]
    fn into_value(self) -> Value {
        Value::VImage(self)
    }

    #[inline]
    fn from_value(value: Value, _page: &Page, _key: PropKey) -> Option<ImageKey> {
        match value {
            Value::VImage(key) => Some(key),
            _ => None,
        }
    }
}

/// A pair of plain numbers: a pivot, a gradient's `from=` and `to=`.
impl PropValue for (f32, f32) {
    #[inline]
    fn into_value(self) -> Value {
        Value::VPair(self.0, self.1)
    }

    #[inline]
    fn from_value(value: Value, _page: &Page, _key: PropKey) -> Option<(f32, f32)> {
        match value {
            Value::VPair(x, y) => Some((x, y)),
            _ => None,
        }
    }
}

/// Both sides of `size=` and `min_size=`.
impl PropValue for SizeEpx {
    #[inline]
    fn into_value(self) -> Value {
        Value::VSize(Some(self.w), Some(self.h))
    }

    /// One number for both sides (`size=44`) reads as a square. A size
    /// with a side left out (`220x`) reads `None`.
    #[inline]
    fn from_value(value: Value, _page: &Page, _key: PropKey) -> Option<SizeEpx> {
        match value {
            Value::VSize(Some(w), Some(h)) => Some(SizeEpx { w, h }),
            Value::VLen(side) => Some(SizeEpx { w: side, h: side }),
            _ => None,
        }
    }
}

/// What `width=` and `height=` take: a length, or a share of the room.
///
/// Needed apart from `page::Len`, which also has "nothing written": that
/// is no value to write (`Runtime::clear_prop` takes a write back).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Sizing {
    /// `width=120`.
    Exact(Epx),
    /// `width=fill` is weight 1; `width=fill(2)` takes twice the share.
    Fill(f32),
    /// `width=hug` is weight 0: as big as the content, with no share of
    /// the room left. `width=hug(2)` is a weighted slot around it.
    Hug(f32),
}

impl Sizing {
    /// `fill`.
    pub const FILL: Sizing = Sizing::Fill(1.0);
    /// `hug`.
    pub const HUG: Sizing = Sizing::Hug(0.0);

    /// The length, when this is one.
    #[inline]
    pub fn epx(self) -> Option<Epx> {
        match self {
            Sizing::Exact(length) => Some(length),
            _ => None,
        }
    }
}

impl From<Epx> for Sizing {
    #[inline]
    fn from(length: Epx) -> Sizing {
        Sizing::Exact(length)
    }
}

impl PropValue for Sizing {
    #[inline]
    fn into_value(self) -> Value {
        match self {
            Sizing::Exact(length) => Value::VLen(length),
            Sizing::Fill(weight) => Value::VFill(weight),
            Sizing::Hug(weight) => Value::VHug(weight),
        }
    }

    /// Reads what code wrote and what a file's line wrote (`fill`,
    /// `hug(2)`: a word or a call of the page).
    fn from_value(value: Value, page: &Page, _key: PropKey) -> Option<Sizing> {
        match value {
            Value::VLen(length) => Some(Sizing::Exact(length)),
            Value::VFill(weight) => Some(Sizing::Fill(weight)),
            Value::VHug(weight) => Some(Sizing::Hug(weight)),
            Value::VIdent(id) if page.str(id).eq_ignore_ascii_case("fill") => Some(Sizing::FILL),
            Value::VIdent(id) if page.str(id).eq_ignore_ascii_case("hug") => Some(Sizing::HUG),
            Value::VCall { name, args } => {
                let weight: f32 = if args.1 > 0 { page.values.get(args.0 as usize).and_then(|a| a.as_num()).unwrap_or(1.0) } else { 1.0 };
                match page.str(name) {
                    "fill" => Some(Sizing::Fill(weight)),
                    "hug" => Some(Sizing::Hug(weight)),
                    _ => None,
                }
            }
            _ => None,
        }
    }
}

/// The place in `key`'s closed set of a word stored as a text of its
/// page (`Value::VIdent`): a theme's entry, a word written through
/// `set_prop_raw`.
///
/// Needed apart from a word enum's read so the read a frame makes for
/// every node stays one compare of a number: this is the rare form.
///
/// Returns `None` for a value that is no word, and for a word that is
/// not of the set.
#[cold]
#[inline(never)]
pub(crate) fn place_of_page_word(value: Value, page: &Page, key: PropKey) -> Option<u8> {
    let Value::VIdent(id) = value else { return None };
    let word: &str = page.str(id);
    key.closed_words()?.iter().position(|one| *one == word).map(|place| place as u8)
}

/// Gives an enum the words of a key's closed set, in the set's order:
/// `PropKey::closed_words` of each key it is written to.
///
/// Needed as one list per enum: a word is stored as its place in the
/// set (`Value::VWord`), so the order here IS the stored number.
/// `every_word_enum_has_its_keys_words_in_order` holds the two lists
/// together.
macro_rules! words_of {
    ($word_enum:ty: $($variant:ident = $word:literal),+) => {
        impl $word_enum {
            /// This type's words, in the order of its keys' closed sets.
            pub const WORDS: &'static [&'static str] = &[$($word),+];
            const ALL: &'static [$word_enum] = &[$(<$word_enum>::$variant),+];
        }

        impl PropValue for $word_enum {
            /// WARNING: the stored number is the variant's own, so the
            /// enum must list its variants in its words' order
            /// (`every_word_enum_has_its_keys_words_in_order`).
            #[inline]
            fn into_value(self) -> Value {
                Value::VWord(self as u8)
            }

            #[inline]
            fn from_value(value: Value, page: &Page, key: PropKey) -> Option<$word_enum> {
                let place: u8 = match value {
                    Value::VWord(place) => place,
                    other => place_of_page_word(other, page, key)?,
                };
                Self::ALL.get(place as usize).copied()
            }

            #[inline]
            fn read(res: &Resolved, page: &Page, node: NodeId, key: PropKey) -> Option<$word_enum> {
                Self::ALL.get(res.word_place_by_id(page, node, key)? as usize).copied()
            }
        }
    };
}

/// Makes an enum of words and gives it `words_of!`.
macro_rules! word_enum {
    ($(#[$doc:meta])* $word_enum:ident: $($(#[$variant_doc:meta])* $variant:ident = $word:literal),+) => {
        $(#[$doc])*
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum $word_enum {
            $($(#[$variant_doc])* $variant),+
        }

        words_of!($word_enum: $($variant = $word),+);
    };
}

word_enum! {
    /// Where a box sits across its slot (`halign=`), and where a text
    /// sits across its box (`horizontal_alignment=`).
    Halign: Left = "left", Center = "center", Right = "right"
}

word_enum! {
    /// Where a box sits down its slot (`valign=`).
    Valign:
        Top = "top",
        Center = "center",
        Bottom = "bottom",
        /// In a Row: its letters stand on one line with those of the Row's
        /// other boxes that say so. In any other parent, where a file that
        /// says it does not build, as `Top`.
        Baseline = "baseline"
}

word_enum! {
    /// Where a text sits down its box (`vertical_alignment=`).
    TextValign: Top = "top", Center = "center", Bottom = "bottom"
}

word_enum! {
    /// How a text takes a box of another shape (`text_fit=`).
    TextFit:
        /// `none`: the text keeps its own shape.
        NoFit = "none",
        Stretch = "stretch"
}

word_enum! {
    /// How a Label cuts a text too long for its box (`clip_text=`).
    ClipText:
        /// `none`: the text is not cut; a long one runs past its box.
        NoClip = "none",
        /// `end`: the text is cut at the box's edge.
        End = "end",
        /// `path`: a file's path loses folders from its middle
        /// (`FanRust/…/ui/effect_select.gogo`), keeping its file name.
        Path = "path"
}

word_enum! {
    /// What a Toolbar does with the tools that do not fit its width
    /// (`overflow=`).
    Overflow:
        /// `more`: they leave the row from its end, and a "…" button at
        /// its end opens a list of them.
        More = "more",
        /// `wrap`: they go on to a new line under the first.
        Wrap = "wrap"
}

word_enum! {
    /// What a press of a WindowButton does to the window its page is in
    /// (`action=`).
    WindowAction:
        /// `minimize`: the window goes to the taskbar.
        Minimize = "minimize",
        /// `maximize`: the window takes its whole screen, or goes back to
        /// the size it had when it has it already.
        Maximize = "maximize",
        /// `close`: the window closes, when its pages let it
        /// (as a press on a system's own close button does).
        Close = "close"
}

word_enum! {
    /// What a TitleBar does in a window whose title bar the system draws, as
    /// macOS and Linux do (`under_system_title_bar=`).
    UnderSystemTitleBar:
        /// `stays`: it is a row under the system's title bar, with its
        /// WindowButtons gone: for a bar that holds tabs or tools.
        Stays = "stays",
        /// `gone`: it takes no room: the system's bar shows the window's
        /// title and its buttons already.
        Gone = "gone"
}

word_enum! {
    /// Which way a stretched text is mirrored (`text_flip=`).
    TextFlip:
        /// `none`.
        NoFlip = "none",
        Horizontal = "horizontal",
        Vertical = "vertical",
        Both = "both"
}

word_enum! {
    /// The ways a Scroll moves (`allow=`).
    Allow: Horizontal = "horizontal", Vertical = "vertical", Both = "both"
}

word_enum! {
    /// When a Scroll shows its bars (`bars=`).
    Bars: Auto = "auto", Never = "never", Always = "always", Reserve = "reserve"
}

word_enum! {
    /// Which side of its box a scroll bar lies at (`scrollbar_side=`).
    ScrollbarSide: Top = "top", Bottom = "bottom", Left = "left", Right = "right"
}

word_enum! {
    /// How a Tiles box sizes its cells (`cells=`).
    Cells: Lattice = "lattice", Natural = "natural"
}

word_enum! {
    /// The way a box runs (`orientation=`).
    ///
    /// Apart from `page::Orientation`, which is how the screen is held.
    Axis: Horizontal = "horizontal", Vertical = "vertical"
}

word_enum! {
    /// How many rows a List selects (`select=`).
    Select: One = "one", Many = "many", Off = "off"
}

word_enum! {
    /// How a List lays out its rows (`picker.layout = Column` in a
    /// `when`): the words a `layout` block takes.
    Layout: Row = "Row", Column = "Column", Flow = "Flow", Tiles = "Tiles"
}

impl Layout {
    /// The kind of box that lays out as this word says.
    #[inline]
    pub(crate) const fn kind(self) -> crate::page::Kind {
        match self {
            Layout::Row => crate::page::Kind::Row,
            Layout::Column => crate::page::Kind::Column,
            Layout::Flow => crate::page::Kind::Flow,
            Layout::Tiles => crate::page::Kind::Tiles,
        }
    }
}

word_enum! {
    /// What a gradient does past its last stop (`repeat=`).
    GradientRepeat:
        /// `none`.
        NoRepeat = "none",
        Repeat = "repeat",
        Mirror = "mirror"
}

word_enum! {
    /// When a picture is loaded (`loading=`).
    Loading: Lazy = "lazy", Eager = "eager"
}

word_enum! {
    /// Which mouse buttons a Surface takes (`mouse_buttons=`).
    MouseButtons: Primary = "primary", Any = "any"
}

words_of!(Visibility: Visible = "visible", SpaceOnly = "space_only", Gone = "gone");
words_of!(Fit: Contain = "contain", Cover = "cover", Distort = "distort");
words_of!(GradientKind: Linear = "linear", Radial = "radial", Conic = "conic");
words_of!(Sampling: Smooth = "smooth", Pixel = "pixel");

/// Writes the constants, and the list a test walks to hold each name
/// to its file's word.
macro_rules! keys {
    ($($name:ident: $holds:ty = $variant:ident;)+) => {
        $(
            #[doc = concat!("`", stringify!($variant), "`: holds `", stringify!($holds), "`.")]
            pub const $name: Key<$holds> = Key::new(PropKey::$variant);
        )+

        /// Every typed key: its constant's name and its key.
        pub const TYPED: &[(&str, PropKey)] = &[$((stringify!($name), PropKey::$variant)),+];
    };
}

keys! {
    // Lengths.
    FONT_SIZE: Epx = FontSize;
    FONT_WEIGHT: crate::font_style::FontWeight = FontWeight;
    LETTER_SPACING: Epx = LetterSpacing;
    SPACING: Epx = Spacing;
    INDENT: Epx = Indent;
    CORNER_RADIUS: Epx = CornerRadius;
    CORNER_RADIUS_TOP_LEFT: Epx = CornerRadiusTopLeft;
    CORNER_RADIUS_TOP_RIGHT: Epx = CornerRadiusTopRight;
    CORNER_RADIUS_BOTTOM_RIGHT: Epx = CornerRadiusBottomRight;
    CORNER_RADIUS_BOTTOM_LEFT: Epx = CornerRadiusBottomLeft;
    THICKNESS: Epx = Thickness;
    BORDER_THICKNESS: Epx = BorderThickness;
    OUTLINE_THICKNESS: Epx = OutlineThickness;
    ROW_HEIGHT: Epx = RowHeight;
    TRANSLATE_X: Epx = TranslateX;
    TRANSLATE_Y: Epx = TranslateY;
    MIN_WIDTH: Epx = MinWidth;
    MIN_HEIGHT: Epx = MinHeight;
    MAX_WIDTH: Epx = MaxWidth;
    MAX_HEIGHT: Epx = MaxHeight;
    MARGIN_LEFT: Epx = MarginLeft;
    MARGIN_TOP: Epx = MarginTop;
    MARGIN_RIGHT: Epx = MarginRight;
    MARGIN_BOTTOM: Epx = MarginBottom;
    MARGIN: Epx = Margin;
    PADDING_LEFT: Epx = PaddingLeft;
    PADDING_TOP: Epx = PaddingTop;
    PADDING_RIGHT: Epx = PaddingRight;
    PADDING_BOTTOM: Epx = PaddingBottom;
    PADDING: Epx = Padding;
    TOUCH_MARGIN: Epx = TouchMargin;
    TOUCH_MARGIN_LEFT: Epx = TouchMarginLeft;
    TOUCH_MARGIN_TOP: Epx = TouchMarginTop;
    TOUCH_MARGIN_RIGHT: Epx = TouchMarginRight;
    TOUCH_MARGIN_BOTTOM: Epx = TouchMarginBottom;
    // Sizes.
    WIDTH: Sizing = Width;
    HEIGHT: Sizing = Height;
    SIZE: SizeEpx = Size;
    MIN_SIZE: SizeEpx = MinSize;
    // Plain numbers.
    OPACITY: f32 = Opacity;
    BRIGHTNESS: f32 = Brightness;
    DISABLED_OPACITY: f32 = DisabledOpacity;
    COLOR_A: f32 = ColorA;
    SCALE: f32 = Scale;
    SCALE_X: f32 = ScaleX;
    SCALE_Y: f32 = ScaleY;
    ROTATE: f32 = Rotate;
    ZOOM: f32 = Zoom;
    ANGLE: f32 = Angle;
    SWEEP: f32 = Sweep;
    REVEAL_X: f32 = RevealX;
    REVEAL_Y: f32 = RevealY;
    VALUE: f32 = Value;
    MIN: f32 = Min;
    MAX: f32 = Max;
    STEP: f32 = Step;
    AUTOREPEAT_AFTER_SEC: f32 = AutorepeatAfterSec;
    AUTOREPEAT_SPEED_UP_SEC: f32 = AutorepeatSpeedUpSec;
    // Counts.
    COLS: u32 = Cols;
    COL_SPAN: u32 = ColSpan;
    ROW_SPAN: u32 = RowSpan;
    SPAN: u32 = Span;
    LEVEL: u32 = Level;
    MAX_LENGTH: u32 = MaxLength;
    // True or false.
    DISABLED: bool = Disabled;
    SELECTED: bool = SelectedProp;
    LEAF: bool = LeafProp;
    TOGGLE: bool = ToggleMode;
    OVERLAY: bool = Overlay;
    INTERACTIVE: bool = Interactive;
    WRAP: bool = Wrap;
    ITALIC: bool = Italic;
    UNDERLINE: bool = Underline;
    CLIP_CONTENTS: bool = ClipContents;
    FULL_ROW: bool = FullRow;
    TAP_PULSE: bool = TapPulse;
    PRESS_TILT: bool = PressTilt;
    PAGE_ITEM: bool = PageItem;
    CAPTURE_MOUSE: bool = CaptureMouse;
    DEPTH: bool = Depth;
    LINE_NUMBERS: bool = LineNumbers;
    EDITABLE: bool = Editable;
    SCROLL_PAST_END: bool = ScrollPastEnd;
    OPEN_PAGES_INSIDE: bool = OpenPagesInside;
    MULTILINE: bool = Multiline;
    COMMIT_ON_ENTER: bool = CommitOnEnter;
    // Colors.
    BACKGROUND: Color_Straight_Srgb_4xU8_RGBA = Background;
    COLOR: Color_Straight_Srgb_4xU8_RGBA = Color;
    BORDER_COLOR: Color_Straight_Srgb_4xU8_RGBA = BorderColor;
    OUTLINE_COLOR: Color_Straight_Srgb_4xU8_RGBA = OutlineColor;
    FONT_COLOR: Color_Straight_Srgb_4xU8_RGBA = FontColor;
    SELECTION_COLOR: Color_Straight_Srgb_4xU8_RGBA = SelectionColor;
    HIGHLIGHT_COLOR: Color_Straight_Srgb_4xU8_RGBA = HighlightColor;
    CARET_LINE_COLOR: Color_Straight_Srgb_4xU8_RGBA = CaretLineColor;
    // A picture.
    SOURCE: ImageKey = Source;
    // Pairs of plain numbers.
    PIVOT: (f32, f32) = Pivot;
    FROM: (f32, f32) = From;
    TO: (f32, f32) = To;
    // Words.
    HALIGN: Halign = Halign;
    VALIGN: Valign = Valign;
    HORIZONTAL_ALIGNMENT: Halign = TextHalign;
    VERTICAL_ALIGNMENT: TextValign = TextValign;
    VISIBILITY: Visibility = Visibility;
    FIT: Fit = Fit;
    TEXT_FIT: TextFit = TextFit;
    TEXT_FLIP: TextFlip = TextFlip;
    CLIP_TEXT: ClipText = ClipText;
    OVERFLOW: Overflow = Overflow;
    ACTION: WindowAction = Action;
    UNDER_SYSTEM_TITLE_BAR: UnderSystemTitleBar = UnderSystemTitleBar;
    ALLOW: Allow = Allow;
    BARS: Bars = Bars;
    SCROLLBAR_SIDE: ScrollbarSide = ScrollbarSide;
    CELLS: Cells = Cells;
    ORIENTATION: Axis = Orientation;
    SELECT: Select = Select;
    LAYOUT: Layout = Layout;
    FILL: GradientKind = GradientFill;
    REPEAT: GradientRepeat = GradientRepeat;
    LOADING: Loading = Loading;
    SAMPLING: Sampling = Sampling;
    MOUSE_BUTTONS: MouseButtons = MouseButtons;
}

/// An Arc's `from=`: the angle it starts at, in degrees.
///
/// Needed apart from `FROM` because the file's word `from=` holds a
/// point of the box on a Gradient and an angle on an Arc.
pub const ARC_FROM: Key<f32> = Key::new(PropKey::From);

/// Where the motion of an Image's picture is, on the picture's own clock.
/// Cleared (`Runtime::clear_prop`), the picture shows at rest.
///
/// Needed so code shows a moment of a picture: a slider that goes through
/// a picture's motion, a picture stopped at its last moment.
///
/// An `anim … for=` that plays the Image writes over it while it plays.
pub const PICTURE_TIME: Key<Seconds> = Key::new(PropKey::PictureTime);

/// The color of a gradient's stop `n`, counted from 1 (`stop3.color`).
#[inline]
pub const fn stop_color(n: u8) -> Key<Color_Straight_Srgb_4xU8_RGBA> {
    Key::new(PropKey::StopColor(n))
}

/// The place of a gradient's stop `n`, counted from 1, from 0 to 1.
#[inline]
pub const fn stop_offset(n: u8) -> Key<f32> {
    Key::new(PropKey::StopOffset(n))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A constant's name is its file's word in capitals (`scale.x` is
    /// `SCALE_X`), so a writer finds the constant from the file.
    #[test]
    fn every_constant_is_named_as_its_files_word() {
        for (name, key) in TYPED {
            let word: String = key.word().to_ascii_uppercase().replace('.', "_");
            assert_eq!(*name, word, "{key:?} is written `{}=` in a file", key.word());
        }
    }

    /// A word is stored as its place in its key's closed set, so an
    /// enum's own order must be that set's for each key it is written to.
    #[test]
    fn every_word_enum_has_its_keys_words_in_order() {
        let cases: [(PropKey, &[&str]); 24] = [
            (PropKey::Action, WindowAction::WORDS),
            (PropKey::UnderSystemTitleBar, UnderSystemTitleBar::WORDS),
            (PropKey::Halign, Halign::WORDS),
            (PropKey::TextHalign, Halign::WORDS),
            (PropKey::Valign, Valign::WORDS),
            (PropKey::TextValign, TextValign::WORDS),
            (PropKey::Visibility, Visibility::WORDS),
            (PropKey::Fit, Fit::WORDS),
            (PropKey::TextFit, TextFit::WORDS),
            (PropKey::TextFlip, TextFlip::WORDS),
            (PropKey::ClipText, ClipText::WORDS),
            (PropKey::Overflow, Overflow::WORDS),
            (PropKey::Allow, Allow::WORDS),
            (PropKey::Bars, Bars::WORDS),
            (PropKey::Cells, Cells::WORDS),
            (PropKey::Orientation, Axis::WORDS),
            (PropKey::Select, Select::WORDS),
            (PropKey::Layout, Layout::WORDS),
            (PropKey::GradientFill, GradientKind::WORDS),
            (PropKey::GradientRepeat, GradientRepeat::WORDS),
            (PropKey::Loading, Loading::WORDS),
            (PropKey::Sampling, Sampling::WORDS),
            (PropKey::MouseButtons, MouseButtons::WORDS),
            (PropKey::ScrollbarSide, ScrollbarSide::WORDS),
        ];
        for (key, words) in cases {
            assert_eq!(key.closed_words(), Some(words), "{key:?}");
        }
        // A word is stored as its variant's own number.
        assert_eq!((Halign::Right as u8, Valign::Baseline as u8, Visibility::Gone as u8, Fit::Distort as u8), (2, 3, 2, 2));
        assert_eq!((TextFit::Stretch as u8, TextFlip::Both as u8, Allow::Both as u8, Bars::Reserve as u8, Cells::Natural as u8), (1, 3, 2, 3, 1));
        assert_eq!((Axis::Vertical as u8, Select::Off as u8, GradientKind::Conic as u8, GradientRepeat::Mirror as u8), (1, 2, 2, 2));
        assert_eq!((Loading::Eager as u8, Sampling::Pixel as u8, MouseButtons::Any as u8, ClipText::Path as u8, ScrollbarSide::Right as u8), (1, 1, 1, 2, 3));
    }

    /// Every key with a closed set of more than one word has a typed
    /// constant, apart from the three listed: a new word key cannot be
    /// added and left to the untyped call unseen.
    #[test]
    fn every_word_key_is_typed_or_listed() {
        let untyped: [PropKey; 4] = [PropKey::TouchTarget, PropKey::KeyboardTarget, PropKey::Release, PropKey::Draw];
        for (_, key) in crate::page::WORDS {
            if key.closed_words().is_some() && !untyped.contains(key) {
                assert!(TYPED.iter().any(|(_, typed)| typed == key), "{key:?} takes a closed set of words and has no typed constant");
            }
        }
    }

    #[test]
    fn a_value_goes_to_its_stored_form_and_back() {
        let page: Page = crate::compile("View v {\n Label a text=\"x\", width=fill(2), visibility=gone\n}", &|_| None).page;
        let a = page.find("a").expect("the label");
        assert_eq!(Halign::Right.into_value(), Value::VWord(2));
        assert_eq!(page.prop(a, PropKey::Visibility), Some(Visibility::Gone.into_value()), "a file's line stores what code stores");
        assert_eq!(Halign::from_value(Value::VWord(2), &page, PropKey::Halign), Some(Halign::Right));
        assert_eq!(Halign::from_value(Value::VWord(3), &page, PropKey::Halign), None, "past the set");
        let mut with_word: Page = page.clone();
        let center = with_word.intern("center");
        assert_eq!(Halign::from_value(Value::VIdent(center), &with_word, PropKey::Halign), Some(Halign::Center), "a word of the page reads too");
        assert_eq!(Sizing::Fill(2.0).into_value(), Value::VFill(2.0));
        assert_eq!(Sizing::from(Epx(120.0)).into_value(), Value::VLen(Epx(120.0)));
        assert_eq!(Sizing::from_value(Value::VHug(0.0), &page, PropKey::Width), Some(Sizing::HUG));
        assert_eq!(SizeEpx::from_value(Value::VLen(Epx(44.0)), &page, PropKey::Size), Some(SizeEpx::new(44.0, 44.0)));
        assert_eq!(u32::from_value(Value::VNum(3.0), &page, PropKey::ColSpan), Some(3));
        assert_eq!(Epx::from_value(Value::VNum(3.0), &page, PropKey::Width), None, "a plain number is no length");
    }
}
