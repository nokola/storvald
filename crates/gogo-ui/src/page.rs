//! The compiled page: a flat arena of nodes plus pools (strings, props,
//! values, whens, handlers). Needed in this shape so `build.rs` can emit a
//! page as `static` slices and a start copies the tables in
//! (`Page::from_static`; the strings are read where the build put them)
//! with no parsing; hot reload builds the same `Page` from text. Every
//! type here is `Copy` + `Debug`, and `Debug` output IS the emitted Rust
//! literal (see `emit.rs`) — keep variant names unique across enums.

use crate::runtime::{WidgetAnimName, HasAnims};
use crate::units::*;

/// Declares an id over `u32` as its own type: `Copy`, ordered, hashable,
/// and an index into any `Vec<T>` / `[T]` (`page.nodes[node]`,
/// `rects[node]`, `page.strings[text]`).
///
/// Needed so a node id, a string id, a key id and an arrangement id never
/// mix: handing one where another belongs is a rustc error, not a wrong
/// slot read at runtime. The raw number stays private to this crate — the
/// pools it indexes live here; every other crate passes the id whole.
///
/// `Debug` prints the constructor call (`NodeId::new(3)`) because the
/// emitted page literal (`emit.rs`) is `Debug` output.
macro_rules! id_newtype {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
        #[repr(transparent)]
        pub struct $name(u32);

        impl $name {
            pub const fn new(raw: u32) -> $name {
                $name(raw)
            }

            /// The id as a pool index.
            pub const fn index(self) -> usize {
                self.0 as usize
            }

            pub const fn from_index(i: usize) -> $name {
                $name(i as u32)
            }

            /// Every id from `from` up to (not including) `to`, in order. The
            /// arena's one contiguous run that IS a subtree is a template's and
            /// its clones' (`Cloned::ids`), so this stays with the arena's own
            /// code; the macro stamps it on every id kind, only `NodeId` uses
            /// it.
            #[allow(dead_code)]
            pub(crate) fn range(from: $name, to: $name) -> impl DoubleEndedIterator<Item = $name> + ExactSizeIterator + Clone {
                (from.0..to.0).map($name)
            }

            /// The id `by` slots on (a clone's shift, a bind site's offset
            /// from its row root) — an arena fact, so crate-private. The
            /// macro stamps it on every id kind; only some kinds shift, so
            /// the unused copies are allowed.
            #[allow(dead_code)]
            pub(crate) const fn offset(self, by: u32) -> $name {
                $name(self.0 + by)
            }

            /// This id's twin under another root: the same place in a
            /// subtree cloned from `from` to `to` (`Page::clone_subtree`
            /// keeps the layout, so a repeat slot's node is the template's
            /// node moved by the roots' distance). `RepeatNames::at`
            /// uses it, so code names a row's parts as typed fields, never
            /// by string path.
            pub const fn rebase(self, from: $name, to: $name) -> $name {
                $name(self.0 - from.0 + to.0)
            }
        }

        impl std::fmt::Debug for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, concat!(stringify!($name), "::new({})"), self.0)
            }
        }

        impl<T> std::ops::Index<$name> for Vec<T> {
            type Output = T;
            fn index(&self, id: $name) -> &T {
                &self[id.0 as usize]
            }
        }

        impl<T> std::ops::IndexMut<$name> for Vec<T> {
            fn index_mut(&mut self, id: $name) -> &mut T {
                &mut self[id.0 as usize]
            }
        }

        impl<T> std::ops::Index<$name> for [T] {
            type Output = T;
            fn index(&self, id: $name) -> &T {
                &self[id.0 as usize]
            }
        }

        impl<T> std::ops::IndexMut<$name> for [T] {
            fn index_mut(&mut self, id: $name) -> &mut T {
                &mut self[id.0 as usize]
            }
        }
    };
}

id_newtype! {
    /// A node: its index in the page's arena (`Page::nodes`) and in every
    /// per-node runtime table (rects, motion, scroll, states).
    NodeId
}
id_newtype! {
    /// An interned string: its index in `Page::strings`. Anim names, node
    /// names, theme words and text all live there.
    StrId
}
id_newtype! {
    /// A translation key (`text="x"/key`), one id space for the WHOLE
    /// build: keys are global — `/ok` in two files is one key — so the id
    /// indexes the build's `KEYS` table and a `Locale`, not a page's
    /// strings.
    KeyId
}
id_newtype! {
    /// An arrangement: its index in `Page::arrangements`, or `BASE` (the
    /// rest pose). The page build emits `enum Arrangement` over these
    /// (`ArrangementName`), so code names a pose, never a number.
    ArrangementId
}
id_newtype! {
    /// A rich text of a page: its index in `Page::rich_texts`
    /// (`Value::VRich`).
    RichId
}
id_newtype! {
    /// An image the pages show (`Image source="…"`): its index in the
    /// build's `IMAGES` table — one id space for the WHOLE build — and in
    /// every host table over images (file bytes, header sizes, GPU
    /// slots). A draw and the renderer pass this, never the path, so
    /// showing an image hashes no string. `Images` maps a path to it.
    ImageKey
}
impl Default for StrId {
    fn default() -> StrId {
        NO_STR
    }
}

/// The rest pose — no `arrangement` word in force.
pub const BASE: ArrangementId = ArrangementId(u32::MAX);
/// No node (a root's parent).
pub const NO_NODE: NodeId = NodeId(u32::MAX);

/// A name code has for a node: the node's id, or the typed name of a
/// `Surface` (`PictureSurface`, `CommandSurface`, `GpuSurface`).
///
/// Needed so code writes a Surface's name where any node is asked for,
/// with no `.node()` after it: `runtime.set_prop_raw(NAMES.picture,
/// PropKey::Width, ...)` beside `runtime.set_prop_raw(NAMES.plate, ...)`.
///
/// A call that needs one kind of node (the text of a Label, the value of
/// a Slider) takes a `NodeId`: a Surface is never one, and the build says
/// so. The calls on a `repeat`'s rows take the repeat's own typed name
/// (`RepeatName`).
///
/// A call that takes a name only hands the id to `<its name>_by_id`,
/// which holds its code. So that code is compiled once, in its own
/// crate. A call with its code in it would be compiled again in every
/// crate that calls it, where the functions of this crate it used to
/// take in are calls: `is_on_show_playing` written that way made a frame
/// of a page slide 23 instructions longer.
pub trait NodeName: Copy {
    /// The node's id.
    fn node(self) -> NodeId;
}

impl NodeName for NodeId {
    #[inline]
    fn node(self) -> NodeId {
        self
    }
}
/// Name of a `ChildPage` box whose line names its page's file
/// (`ChildPage welcome page="welcome.gogo"`). `H`: that page's `Handler`
/// enum, which stands for the file.
///
/// Needed so code that sets another file's page into the box does not
/// compile: an engine's call takes the box and the page together
/// (`ChildPageName`).
pub struct ChildPageBox<H> {
    node: NodeId,
    /// A box holds no `H`: the type only says which file.
    page: std::marker::PhantomData<fn() -> H>,
}

impl<H> ChildPageBox<H> {
    /// The name of the box at `node`: what a build writes.
    pub const fn from_build(node: NodeId) -> ChildPageBox<H> {
        ChildPageBox { node, page: std::marker::PhantomData }
    }

    /// The box's plain node, which takes any page.
    ///
    /// Needed by code that sets a page of another file into the box on
    /// purpose: a test that puts a stand-in there.
    pub const fn node(self) -> NodeId {
        self.node
    }
}

impl<H> Clone for ChildPageBox<H> {
    fn clone(&self) -> ChildPageBox<H> {
        *self
    }
}

impl<H> Copy for ChildPageBox<H> {}

impl<H> std::fmt::Debug for ChildPageBox<H> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "ChildPageBox({:?})", self.node)
    }
}

impl<H> NodeName for ChildPageBox<H> {
    #[inline]
    fn node(self) -> NodeId {
        self.node
    }
}

/// A box that takes a page whose `Handler` enum is `H`: a `ChildPage`
/// box that names that page's file, or a plain node, which takes any
/// page.
///
/// Needed by an engine's call that sets a child page: the box and the
/// page are checked against each other when the program is built. A
/// page of another file is a type mismatch that names both files'
/// `Handler`. `ChildPageBox::node` gives a typed box's plain node.
///
/// A box takes the page of its file, and a plain node any page:
///
/// ```
/// use gogo_ui::{ChildPageBox, ChildPageName, NodeId};
/// struct WelcomeHandler;
/// struct OtherHandler;
/// fn set_page_of<H>(_page: H, _into: impl ChildPageName<H>) {}
/// let welcome: ChildPageBox<WelcomeHandler> = ChildPageBox::from_build(NodeId::new(1));
/// set_page_of(WelcomeHandler, welcome);
/// set_page_of(OtherHandler, NodeId::new(1));
/// set_page_of(OtherHandler, welcome.node());
/// ```
///
/// The page of another file does not build:
///
/// ```compile_fail,E0271
/// use gogo_ui::{ChildPageBox, ChildPageName, NodeId};
/// struct WelcomeHandler;
/// struct OtherHandler;
/// fn set_page_of<H>(_page: H, _into: impl ChildPageName<H>) {}
/// let welcome: ChildPageBox<WelcomeHandler> = ChildPageBox::from_build(NodeId::new(1));
/// set_page_of(OtherHandler, welcome);
/// ```
pub trait ChildPageName<H>: Copy {
    /// The box's node.
    fn child_page_box(self) -> NodeId;
}

impl<H> ChildPageName<H> for NodeId {
    #[inline]
    fn child_page_box(self) -> NodeId {
        self
    }
}

impl<H> ChildPageName<H> for ChildPageBox<H> {
    #[inline]
    fn child_page_box(self) -> NodeId {
        self.node
    }
}

/// Content of a `disabled` control dims to this unless the theme or a
/// `when disabled` says otherwise (`Page::disabled_opacity`).
pub const DISABLED_OPACITY: f32 = 0.3;

/// A bare ListItem row's injected state fills (D122): selection, the
/// press and the keyboard cursor show out of the box. The addon reads
/// the engine theme's ItemList `selected` color with white@0.3 as the
/// fallback (list_item.gd); with no engine theme here the fallback IS
/// the color — held at half strength, the cursor echo at a quarter.
pub const LIST_SELECTED_FILL: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 77]);
pub const LIST_HELD_FILL: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 38]);
pub const LIST_FOCUS_FILL: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 19]);
/// The Button family's injected default `when focused` ring (D129: the
/// engine's always-on ring retired, re-owned as a default response) —
/// visible focus shows it for key-driven focus only, and authoring
/// `when focused` replaces it (the D122 per-state doctrine).
pub const BUTTON_FOCUS_RING: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 85]);
pub const BUTTON_FOCUS_RING_EPX: Epx = Epx(2.0);
/// The empty string; `name == NO_STR` = unnamed.
pub const NO_STR: StrId = StrId(0);
/// Name of the flight a held shared item leaves its page by
/// (`Runtime::fly_page_shared_items_out`). No string of a page has this
/// id: do not look it up.
pub(crate) const PAGE_FLIGHT_ANIM: StrId = StrId(u32::MAX - 1);
/// Name of the player that moves the picture of an Image with
/// `is_playing=true`, one player an Image. No file writes it, and code is not
/// told of it (`Runtime::take_finished`).
pub(crate) const PLAYING_PICTURE_ANIM: StrId = StrId(u32::MAX - 2);
/// No translation key: the text is a literal, shown as written.
pub const NO_KEY: KeyId = KeyId(u32::MAX);
/// No image: an Image whose `source=""` — drawn as nothing.
pub const NO_IMAGE: ImageKey = ImageKey(u32::MAX);

/// Where a page holds the value of a font (`Page::font_places`): an index
/// into `Page::props`, `Page::style_format_words` or `Page::theme`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum FontPlace {
    Prop(usize),
    Word(usize),
    Theme(usize),
}

/// The font file a font's value names; `None` for a `$value`, which names
/// the file in its own line.
fn font_file(value: &Value) -> Option<StrId> {
    match value {
        Value::VText { text, .. } => Some(*text),
        Value::VIdent(id) => Some(*id),
        _ => None,
    }
}

/// The top bit of an `ImageKey` marks an atlas slice (`animals[12]`,
/// `toolbar.play`): the rest is its index in the build's `SLICES` table.
///
/// Needed because a slice must travel wherever a picture id does (a
/// `source=` value, a code write, a repeat item) without growing `Value`,
/// and must never reach a host table: gogo's draw turns it into its
/// picture's id plus a window, so hosts only ever see whole pictures.
const SLICE_BIT: u32 = 1 << 31;

impl ImageKey {
    /// The id of slice `index` in the build's `SLICES` table.
    pub const fn from_slice_index(index: usize) -> ImageKey {
        ImageKey(SLICE_BIT | index as u32)
    }

    /// Whether this id names an atlas slice rather than a whole picture.
    pub const fn is_slice(self) -> bool {
        self.0 & SLICE_BIT != 0 && self.0 != NO_IMAGE.0
    }

    /// The slice's index in `SLICES`; only meaningful when `is_slice`.
    pub const fn slice_index(self) -> usize {
        (self.0 & !SLICE_BIT) as usize
    }
}

/// One slice of an atlas picture: where it sits and how it stretches.
///
/// Needed because an `atlas` line cuts one picture into many shown
/// pieces; every piece is this record, found by its `ImageKey`, so
/// showing one costs a table read and never a string. Sizes are picture
/// pixels (`u16`: no texture is wider than 65535).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct ImageSlice {
    /// The whole picture the slice is cut from.
    pub picture: ImageKey,
    /// The slice's rectangle in the picture: x, y, width, height.
    pub rect: [u16; 4],
    /// The outer bands that keep their size while the rest stretches (a
    /// 9-slice): left, top, right, bottom. All 0 = the slice stretches
    /// whole.
    pub edge: [u16; 4],
    /// A slice a packer trimmed: its width and height before trimming,
    /// and where `rect` sat inside that box (x, y). All 0 = not trimmed.
    pub untrimmed: [u16; 4],
}

impl ImageSlice {
    /// Whether the slice has 9-slice bands.
    pub fn has_edge(&self) -> bool {
        self.edge != [0; 4]
    }

    /// Whether a packer trimmed the slice.
    pub fn is_trimmed(&self) -> bool {
        self.untrimmed != [0; 4]
    }

    /// The size the slice lays out at (`aspect=natural`): its untrimmed
    /// box when a packer trimmed it, so trimming never moves a layout.
    /// In the picture's own pixels.
    pub fn natural_size(&self) -> SizePx {
        if self.is_trimmed() {
            SizePx::new(self.untrimmed[0] as f32, self.untrimmed[1] as f32)
        } else {
            SizePx::new(self.rect[2] as f32, self.rect[3] as f32)
        }
    }
}

/// What an `atlas` line declared, by name — build-time only (the
/// compiler checks `source=` against it and the build emits the `atlas`
/// code module from it).
#[derive(Clone, Debug, PartialEq)]
pub struct AtlasDecl {
    pub name: String,
    pub shape: AtlasShape,
    /// The file that declared it, for the "declared twice" error.
    pub origin: String,
    /// What each line that declared it said, as a number
    /// (`compile::atlas_stamp`). A hot reload takes an atlas as built, so
    /// its line must still say one of these (G2022).
    pub said: Vec<u64>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum AtlasShape {
    /// `cell=WxH`: the slices in reading order (`name[i]`).
    Grid(Vec<ImageKey>),
    /// A `{ slice … }` block or a `from=` import: (name, slice), in the
    /// order written (`name.slice`).
    Named(Vec<(String, ImageKey)>),
    /// No `cell=` and no block: the whole picture (`source=name`).
    Whole(ImageKey),
}

/// The image paths a build (or one standalone compile) names, by
/// `ImageKey`.
///
/// Needed because an image id is one space for the whole build: every
/// page's `source=` indexes the same `IMAGES` table, and a host picture
/// the pages never named (a brush face thumbnail, `face://3`) interns
/// here and takes the next id — the renderer's slot table simply grows.
#[derive(Clone, Debug, Default)]
pub struct Images {
    /// By id: the path as the file wrote it (`res://assets/x.png`).
    pub names: Vec<String>,
    index: std::collections::HashMap<String, ImageKey>,
    /// A runtime table seeded from the build (`from_names`): every
    /// `res://` file it will ever show is already in it — the phone has
    /// no file system to fetch a late one from. A build-time table (the
    /// compiler's) is not sealed.
    sealed: bool,
    /// Atlas slices by `ImageKey::slice_index` — the build emits them as
    /// `SLICES`. Empty in a host's runtime table (pages carry the build's
    /// table themselves, `Page::slices`).
    pub slices: Vec<ImageSlice>,
    /// Build-time only: every `atlas` line seen, by name (one namespace
    /// for the whole build, like translation keys).
    pub atlases: Vec<AtlasDecl>,
    /// Build-time only: one row per line that declares a picture (an
    /// `atlas` line, an Image naming a file) — the picture, and whether
    /// that line says `release=unused`. A picture may be freed only when
    /// every row says so (`release_unused`).
    pub release_lines: Vec<(ImageKey, bool)>,
    /// The pictures and slices of the build before this one that none of this
    /// build's pages named so far (`crate::kept_numbers`).
    gone: std::collections::HashSet<ImageKey>,
}

impl Images {
    /// The pictures and slices of the build before, in the order of their ids:
    /// what this build names again keeps its id.
    pub(crate) fn keeping(names: Vec<String>, slices: Vec<ImageSlice>) -> Images {
        let mut images = Images { slices, ..Images::default() };
        for name in names {
            images.intern(&name);
        }
        images.gone = (0..images.names.len()).map(ImageKey::from_index).chain((0..images.slices.len()).map(ImageKey::from_slice_index)).collect();
        images
    }

    /// Whether `key` is of the build before, and no page of this one names it.
    pub(crate) fn is_gone(&self, key: ImageKey) -> bool {
        self.gone.contains(&key)
    }

    /// The pictures every declaring line marks `release=unused`, by key
    /// order — one line without it keeps the picture for the session, the
    /// way one eager line makes a picture eager everywhere.
    pub fn release_unused(&self) -> Vec<ImageKey> {
        let mut out: Vec<ImageKey> = self.release_lines.iter().filter(|(k, yes)| *yes && !self.release_lines.iter().any(|(o, no)| o == k && !*no)).map(|(k, _)| *k).collect();
        out.sort_unstable_by_key(|k| k.index());
        out.dedup();
        out
    }

    /// A table over `names` in id order — the host seeds one from the
    /// build's `IMAGES` so its ids match what the pages carry. The table
    /// is SEALED for `res://` names: interning a file the build did not
    /// embed is the `unembedded_image` lint (a debug panic; release
    /// interns a key that shows nothing).
    pub fn from_names<'a>(names: impl IntoIterator<Item = &'a str>) -> Images {
        let mut images = Images::default();
        for name in names {
            images.intern(name);
        }
        images.sealed = true;
        images
    }

    /// The id for `name`, new or existing. A host picture (`face://3`,
    /// `preset://default`) is any non-`res://` name and is always welcome;
    /// a `res://` file a sealed table has never heard of is the
    /// `unembedded_image` lint — name the file in a `.gogo` `source=` or
    /// wrap the path in `gogo_image!()` so the build embeds it.
    pub fn intern(&mut self, name: &str) -> ImageKey {
        if let Some(&key) = self.index.get(name) {
            if !self.gone.is_empty() {
                self.gone.remove(&key);
            }
            return key;
        }
        debug_assert!(!(self.sealed && name.starts_with("res://")), "unembedded_image: `{name}` is not in the build's image table — name it in a .gogo `source=` or wrap it in gogo_image!() so the build embeds it (a runtime res:// string shows nothing on the phone)");
        let key = ImageKey::from_index(self.names.len());
        self.names.push(name.to_string());
        self.index.insert(name.to_string(), key);
        key
    }

    /// The id `name` already has — a lookup, never a new id.
    pub fn get(&self, name: &str) -> Option<ImageKey> {
        self.index.get(name).copied()
    }

    /// Leaves the next `count` ids without a name: the next `intern` gets the
    /// one after them.
    ///
    /// Needed by a host whose build may name more pictures while the program
    /// runs: they get these (`rename`), and those the host interned keep theirs.
    pub fn leave_room(&mut self, count: usize) {
        self.names.resize(self.names.len() + count, String::new());
    }

    /// Gives `key`, an id of this table, the name `name`.
    pub fn rename(&mut self, key: ImageKey, name: &str) {
        let before: String = std::mem::replace(&mut self.names[key], name.to_string());
        if self.index.get(&before) == Some(&key) {
            self.index.remove(&before);
        }
        self.index.insert(name.to_string(), key);
    }

    /// A new slice's id.
    pub fn push_slice(&mut self, slice: ImageSlice) -> ImageKey {
        if !self.gone.is_empty() {
            let ids = (0..self.slices.len()).map(ImageKey::from_slice_index);
            let same: Option<ImageKey> = ids.zip(&self.slices).find(|(key, before)| **before == slice && self.gone.contains(key)).map(|(key, _)| key);
            if let Some(key) = same {
                self.gone.remove(&key);
                return key;
            }
        }
        let key = ImageKey::from_slice_index(self.slices.len());
        self.slices.push(slice);
        key
    }

    /// The atlas line named `name`, if one was seen.
    pub fn atlas(&self, name: &str) -> Option<&AtlasDecl> {
        self.atlases.iter().find(|a| a.name == name)
    }

    /// The path behind `key`; `""` for `NO_IMAGE` or an id this table
    /// never gave.
    pub fn name(&self, key: ImageKey) -> &str {
        self.names.get(key.index()).map(String::as_str).unwrap_or("")
    }

    pub fn len(&self) -> usize {
        self.names.len()
    }

    pub fn is_empty(&self) -> bool {
        self.names.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    View,
    Panel,
    Column,
    Row,
    Flow,
    Layers,
    Scroll,
    Grid,
    Tiles,
    Label,
    Button,
    Image,
    Rectangle,
    Circle,
    /// A circular stroke segment: `from=` (degrees, compass), `sweep=`
    /// (degrees, clockwise), `thickness=` (the stroke — not `width`).
    Arc,
    Gradient,
    Slider,
    Input,
    Check,
    Toggle,
    Radio,
    Choice,
    List,
    ListItem,
    Repeat,
    /// `gap N` / `gap fill` inside a Column/Row.
    Gap,
    /// `row { }` inside a Grid.
    GridRow,
    /// `skip` inside a Grid row.
    Skip,
    /// A widget's named `slot` region: a free, clipped box the instance
    /// fills (or that shows its default content).
    Slot,
    /// `seat <name>` — an empty socket a `when` moves a node into.
    Seat,
    /// A repeat's `empty { }` content (shown with no items — always, here).
    Empty,
    /// A widget instance whose body was not expanded (unknown type).
    Custom,
    /// `Surface`: a box the program's code draws. `draw=` says how
    /// (`SurfaceDraw`). A leaf with no size of its own.
    Surface,
    /// `AdBanner`: the box an ad banner sits on. Host says its size
    /// (`TextMeasure::ad_banner_size`) and whether program shows ads
    /// (`Runtime::set_shows_ads`); with none it takes no room. What the
    /// file writes inside shows while no ad is loaded (`AD_LOADED`).
    AdBanner,
    /// `ChildPage`: an empty box a page's code sets another page into
    /// (a child page), and takes it out of. Engine lays the child page
    /// out in the box's rectangle and draws it at the box's place in
    /// the file. `page=` names the child page's file. Holds no node of
    /// its own.
    ChildPage,
    /// `Popup`: what a control opens beside itself, a menu or a strip
    /// of choices. Written inside the node it belongs to; drawn above
    /// the whole page, sized by what it holds, placed against that
    /// node's rectangle on `side=` and kept inside the page
    /// (`crate::popup`). Shown and hidden with `visibility=`.
    Popup,
    /// `Run name …` inside a Label whose text is `rich"…"`: the format the
    /// sentence's `[words](name)` take (a font, a size, a color, bold,
    /// italic, an underline, a background). Takes no room and draws
    /// nothing of its own. Last of the kinds, so the numbers of the kinds
    /// before it stay as they were: a `match` on them compiles as before.
    Run,
    /// `Document`: a long text, its line's (`text=`) or one code writes
    /// (`Runtime::set_markdown`, `Runtime::set_text`), laid out a few blocks at a time and scrolled
    /// by itself, as a List is (`crate::document`). Its children stack
    /// above the text and scroll with it; the looks of its text's parts
    /// are its text theme's (`TextThemeDef`).
    Document,
    /// `Tabs`: a strip (or a column) of tabs, one of them picked. Of a
    /// List's family: it scrolls itself, owns the pick and the keys, and
    /// its rows lie as its `layout` block says. Its rows are `Tab`s,
    /// written out or made by one `repeat`.
    Tabs,
    /// `Tab`: a row of a `Tabs`, as a `ListItem` is a List's.
    Tab,
    /// `Tree`: a List whose rows sit at levels, and open and close. Of a
    /// List's family, and a List in all a List does (`select=`, its own
    /// scroll, statics, one `repeat`, one `empty { }`); its rows are
    /// `TreeItem`s, top to bottom, in the order they show with every row
    /// open.
    Tree,
    /// `TreeItem`: a row of a `Tree`, as a `ListItem` is a List's. Its
    /// `level=` says how deep it sits; a row that does not open is a
    /// `leaf=true`.
    TreeItem,
    /// `Splitter`: the bar between two panes of a Row or a Column, which a
    /// person drags to give one more room and the other less
    /// (`crate::splitter`). A line as long as the stack is across; holds
    /// nothing.
    Splitter,
    /// `Dock`: panes a person moves (`crate::dock`). Its `layout` block
    /// says where each is until then; a pane sits in a group, under the
    /// group's strip of tabs.
    Dock,
    /// `Pane`: one thing of a Dock that moves as a whole: its tab, and the
    /// content shown while the tab is picked.
    Pane,
    /// `Toolbar`: a row of tools, laid out as a `Row` is, each tool in the
    /// middle of its height. The keyboard takes it as one stop of Tab, and
    /// Left, Right, Home and End go from tool to tool inside it.
    Toolbar,
    /// `Divider`: a thin line between the boxes of a Row, a Column or a
    /// Toolbar (`crate::divider`), down in a Row, across in a Column. Holds
    /// nothing.
    Divider,
    /// `Menu`: what a right click on the node it is written in opens
    /// (`crate::menu`), where the mouse is. Holds `MenuItem`s, and
    /// `Divider`s between them.
    Menu,
    /// `MenuItem`: a line of a `Menu`, pressed as a Button is: its words, and
    /// at the right the keys that do the same (`keys=`).
    MenuItem,
    /// `DropDown`: a `choice` in the room of one (`crate::drop_down`): a box
    /// that shows the row picked, and opens the list of all of them. Its
    /// rows are `Radio`s.
    DropDown,
    /// `TitleBar`: the row of a page that is its window's title bar, laid out
    /// as a `Row` is. Its free room moves the window (`Page::title_bar`). A
    /// page has one at most.
    TitleBar,
    /// `WindowButton`: a Button that minimizes, maximizes or closes the
    /// window its page is in (`action=`). gogo knows no window: the program
    /// that shows the page does it, when the button says `activate`.
    WindowButton,
    /// `CodeLines`: where a Document's `template CodeBlock` puts the lines of
    /// the block of code it is for (`crate::text_template`). The Document
    /// draws and selects them there, as all of its words. As wide as its room
    /// and as tall as its lines folded in it. Holds no node of its own.
    CodeLines,
}

/// `automatic=` on a slot line, solved at compile time (no code-behind
/// drives `$value`, so the fraction is a number): the geometry a value
/// displays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Auto {
    NoAuto,
    /// Main-axis extent = fraction of the host.
    Length(f32),
    /// Seated along the main axis at the fraction (own width from content).
    Position(f32),
    /// Content exists iff the named state holds.
    Presence(bool),
    /// The region's angular wedge [from, from + frac x sweep] reveals its
    /// content -- drawing and hits agree (spec 4.6). Degrees on the
    /// compass: 0 = up, clockwise positive.
    Arc { from: f32, sweep: f32, frac: f32 },
    /// The region SEATS on the circle centered in its host, at
    /// from + frac x sweep (an angular position, never a rotation).
    Angle { from: f32, sweep: f32, frac: f32 },
}

/// Rounds `v` to a multiple of `step`; a step of 0 or less leaves it as
/// it is.
///
/// Needed so the build (the number a property starts with) and the
/// running page (each write of a control's value) round the same way.
pub(crate) fn snap_to_step(v: f32, step: f32) -> f32 {
    if step > 0.0 { (v / step).round() * step } else { v }
}

/// Writes a control's value as a label shows it into `out`: rounded to
/// the display step, trailing zeros cut — "10.2", "11", "80".
///
/// Needed so a float never prints its raw digits (a drag once showed
/// 10.234235). The step is 0.1 unless the file wrote
/// `round($value, step)`.
///
/// Writes into a string the caller keeps, so a value written on every
/// finger move of a drag allocates nothing once that string has grown.
pub(crate) fn value_text_into(v: f32, step: f32, out: &mut String) {
    use std::fmt::Write;
    let snapped: f32 = snap_to_step(v, step);
    let mut d = 0usize;
    let mut s = step;
    while d < 4 && (s - s.round()).abs() > 1e-4 {
        s *= 10.0;
        d += 1;
    }
    out.clear();
    let _ = write!(out, "{snapped:.d$}");
    if out.contains('.') {
        while out.ends_with('0') {
            out.pop();
        }
        if out.ends_with('.') {
            out.pop();
        }
    }
}

/// `value_text_into` into a new string, for the compiler (the text a
/// label starts with).
pub(crate) fn value_text(v: f32, step: f32) -> String {
    let mut out = String::new();
    value_text_into(v, step, &mut out);
    out
}

/// One `automatic=` coupling, baked so the runtime can re-derive the
/// fraction when code writes the control's value (GP33 -- the addon's
/// GogoDriver). `state != NO_STR` = a presence coupling following that
/// custom state; else the value coupling normalizes over min..max.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AutoDriver {
    pub node: NodeId,
    /// The widget instance root whose `$value` (or state) drives it.
    pub root: NodeId,
    pub min: f32,
    pub max: f32,
    /// The slot stands at the left at `max`, not at `min` (`in
    /// $max..$min`): of a switch with its "On" at the left.
    pub is_reversed: bool,
    pub state: StrId,
}

impl AutoDriver {
    /// Where the slot stands at `value` between `min` and `max`: 0 at the
    /// left, 1 at the right.
    pub(crate) fn fraction_of(&self, value: f32, min: f32, max: f32) -> f32 {
        let fraction: f32 = if max > min { ((value - min) / (max - min)).clamp(0.0, 1.0) } else { 0.0 };
        if self.is_reversed { 1.0 - fraction } else { fraction }
    }
}

/// How many slots a control's input behavior may read by rect
/// (`Cx::slot`): a slider's track, a toggle's track and thumb, a range
/// slider's track and two thumbs. A behavior spec naming more refuses at
/// compile.
pub const BEHAVIOR_SLOTS: usize = 3;

/// What `change` carries when a behavior's gesture commits: the number
/// (a slider), or the side the value settled on (a toggle — `change`
/// reports `true`/`false` at the midpoint, D181's Toggle law).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Payload {
    Number,
    Bool,
}

/// What the compiler checks a `behavior <name>` line against (GP53).
///
/// Needed because the behavior is Rust code the compiler never sees: the
/// spec is the part of it a `.gogo` file can be checked against — the
/// slots the behavior reads (each must be a `slot` in the widget body),
/// the key groups it owns (a `keys` claim on them refuses — one owner
/// per group), and what its `change` carries. gogo's own behaviors are
/// `BUILTIN_BEHAVIORS`; a host adds its own through
/// `CompileOptions::behaviors` at build and `Input::register` at run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BehaviorSpec {
    /// The word after `behavior` in a widget body.
    pub name: &'static str,
    /// The slots the behavior reads, in the order `Cx::slot(i)` hands
    /// them (`slots[0]` is the track for both stock behaviors).
    pub slots: &'static [&'static str],
    /// The `KEYS_*` groups the behavior answers (`Behavior::key`): a key
    /// in an owned group reaches the behavior; a `keys` claim on one
    /// refuses at compile.
    pub keys: u8,
    pub payload: Payload,
}

/// The stock slider behavior: press-jump, bare x over the track,
/// arrows/Home/End/wheel step (the addon's slider_behavior.gd +
/// ui/slider_phone_behavior.gd, GP52).
pub const SLIDER_SPEC: BehaviorSpec = BehaviorSpec { name: "slider", slots: &["track"], keys: KEYS_ARROWS | KEYS_HOME_END, payload: Payload::Number };
/// The stock toggle behavior: a tap glides to the other end, a drag past
/// the wobble follows the finger and settles nearest, Enter/Space flip,
/// arrows are sides (the addon's toggle_behavior.gd).
pub const TOGGLE_SPEC: BehaviorSpec = BehaviorSpec { name: "toggle", slots: &["track", "thumb"], keys: KEYS_ARROWS | KEYS_HOME_END | KEYS_ENTER | KEYS_SPACE, payload: Payload::Bool };
/// gogo's own registrations — every `Input` carries them; a host's
/// behaviors come after, in `CompileOptions::behaviors` order.
pub const BUILTIN_BEHAVIORS: &[BehaviorSpec] = &[SLIDER_SPEC, TOGGLE_SPEC];

/// A control's `behavior <name> by $value in $min..$max, step=$step,
/// key_unit=5%` line, baked per instance (GP52/GP53): the behavior
/// named answers the instance's input — a press anywhere on it is the
/// behavior's (shipped SliderPhone's whole row was the surface), the
/// runtime hands it the value and the slot rects and takes back one
/// value write per event. The runtime owns the gesture law around the
/// behavior: `held`, focus, `edit` per changed write, `change` on a
/// changed release, restore on cancel, the declared drag edges, and
/// `selected` derived from the value when the contract declares it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Behavior {
    /// The instance root: value writes, `edit`/`change` events, `held`
    /// and focus all land here.
    pub root: NodeId,
    /// The behavior's name, interned — `Input` finds the registered
    /// behavior by it once per gesture.
    pub name: StrId,
    /// The slots the behavior reads, in its spec's order (`NO_NODE`
    /// past the spec's count).
    pub slots: [NodeId; BEHAVIOR_SLOTS],
    pub payload: Payload,
    /// The contract declares `state_builtin selected`: the runtime
    /// derives it from the value (at or past the midpoint) on every
    /// write — live mid-drag, the addon's fraction-bearing rule.
    pub selected: bool,
    pub min: f32,
    pub max: f32,
    /// `step=`: 0 = continuous; a positive step also serves as the key
    /// unit (the stock law — `key_unit=` never overrides a real step).
    pub step: f32,
    /// The key/wheel unit for a CONTINUOUS slider, in value units
    /// (`key_unit=5%` bakes as 0.05 × the range); 0 = unset — the
    /// stock 1.0.
    pub key_unit: f32,
    /// `$value` at build — what the behavior reads before any write
    /// lands (the instance root carries no live Value prop until one
    /// does).
    pub rest: f32,
}

/// One property inside a control's body that reads the control's
/// `$value` (`Label text=$value`, `Rectangle opacity=$value`): a write of
/// the control's value writes this property too.
///
/// Needed because `$value` is the one `$name` that changes while the
/// page runs; without this row the property would keep the number the
/// control started with.
///
/// Visited only when that control's value is written
/// (`Runtime::set_value`, or the next `tick` after any other write of
/// it); a page at rest pays nothing for it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ValueFollow {
    /// The node whose property follows.
    pub node: NodeId,
    /// The widget instance whose value it follows.
    pub root: NodeId,
    /// The property written: `Text` gets the number as text, any other
    /// key gets the number.
    pub key: PropKey,
    /// The value is rounded to a multiple of this first; 0 = not rounded.
    /// A text follows at 0.1 unless the file wrote `round($value, step)`.
    pub step: f32,
}

pub use crate::document_text::DocumentText;
pub use crate::text_template::{TemplateOf, TextTemplate};
pub use crate::dock::{DockBarWord, DockPane, DockPart, DockPlan};
pub use crate::splitter::SplitBar;
pub use crate::menu::MenuInfo;
pub use crate::drop_down::DropDownInfo;
pub use crate::toolbar::ToolbarMore;

/// Every node-type word and its kind, in the order the docs list them.
/// `Custom` has no word (a node of an unknown type).
pub const KIND_WORDS: &[(&str, Kind)] = &[
    ("View", Kind::View),
    ("Panel", Kind::Panel),
    ("Column", Kind::Column),
    ("Row", Kind::Row),
    ("Flow", Kind::Flow),
    ("Layers", Kind::Layers),
    ("Scroll", Kind::Scroll),
    ("Grid", Kind::Grid),
    ("Tiles", Kind::Tiles),
    ("Label", Kind::Label),
    ("Run", Kind::Run),
    ("Document", Kind::Document),
    ("CodeLines", Kind::CodeLines),
    ("Button", Kind::Button),
    ("Image", Kind::Image),
    ("Rectangle", Kind::Rectangle),
    ("Circle", Kind::Circle),
    ("Arc", Kind::Arc),
    ("Gradient", Kind::Gradient),
    ("Surface", Kind::Surface),
    ("Popup", Kind::Popup),
    ("Menu", Kind::Menu),
    ("MenuItem", Kind::MenuItem),
    ("Splitter", Kind::Splitter),
    ("Divider", Kind::Divider),
    ("Dock", Kind::Dock),
    ("Pane", Kind::Pane),
    ("Toolbar", Kind::Toolbar),
    ("TitleBar", Kind::TitleBar),
    ("WindowButton", Kind::WindowButton),
    ("AdBanner", Kind::AdBanner),
    ("ChildPage", Kind::ChildPage),
    ("Slider", Kind::Slider),
    ("Input", Kind::Input),
    ("Check", Kind::Check),
    ("Toggle", Kind::Toggle),
    ("Radio", Kind::Radio),
    ("choice", Kind::Choice),
    ("DropDown", Kind::DropDown),
    ("List", Kind::List),
    ("ListItem", Kind::ListItem),
    ("Tabs", Kind::Tabs),
    ("Tab", Kind::Tab),
    ("Tree", Kind::Tree),
    ("TreeItem", Kind::TreeItem),
    ("repeat", Kind::Repeat),
    ("gap", Kind::Gap),
    ("row", Kind::GridRow),
    ("skip", Kind::Skip),
    ("slot", Kind::Slot),
    ("seat", Kind::Seat),
    ("empty", Kind::Empty),
];

impl Kind {
    pub fn from_word(word: &str) -> Option<Kind> {
        KIND_WORDS.iter().find(|(w, _)| *w == word).map(|(_, k)| *k)
    }

    /// The word a kind is written as (`Kind::GridRow` → `row`); `Custom`
    /// gives "" — the compiler names the type word from the file instead.
    pub fn word(self) -> &'static str {
        KIND_WORDS.iter().find(|(_, k)| *k == self).map_or("", |(w, _)| *w)
    }

    /// Children stack on one axis (Column/Row/Toolbar/TitleBar) — `gap` is
    /// legal here.
    pub fn is_stack(self) -> bool {
        matches!(self, Kind::Column | Kind::Row | Kind::Toolbar | Kind::TitleBar)
    }

    /// Whether this kind lays its children side by side as a `Row` does.
    pub fn is_sideways_stack(self) -> bool {
        matches!(self, Kind::Row | Kind::Toolbar | Kind::TitleBar)
    }

    /// Whether this kind is a Button, or one that does something to its
    /// window besides (`WindowButton`).
    ///
    /// Needed as one question for all that a Button is: its plate, its
    /// text, its press, its keys. A new kind of button is named here once.
    #[inline]
    pub fn is_button(self) -> bool {
        matches!(self, Kind::Button | Kind::WindowButton)
    }

    /// Whether a box of this kind can say `valign=baseline`: it shows letters
    /// of its own, or is drawn whole and holds no boxes.
    pub(crate) fn stands_on_a_line(self) -> bool {
        matches!(
            self,
            Kind::Label | Kind::Button | Kind::WindowButton | Kind::Check | Kind::Radio | Kind::Toggle | Kind::Input | Kind::DropDown | Kind::Image | Kind::Rectangle | Kind::Circle | Kind::Arc | Kind::Gradient | Kind::Slider | Kind::Surface | Kind::Divider | Kind::AdBanner
        )
    }

    /// Children place freely (halign/valign + margins).
    pub fn is_free(self) -> bool {
        matches!(self, Kind::View | Kind::Layers | Kind::Panel | Kind::Button | Kind::WindowButton | Kind::DropDown | Kind::ListItem | Kind::Tab | Kind::TreeItem | Kind::Slot | Kind::Seat | Kind::Empty | Kind::Popup | Kind::Menu | Kind::AdBanner | Kind::Pane)
    }

    /// A box that scrolls what it holds: a Scroll, a List, a Tabs, a
    /// Tree, a Document.
    pub fn is_scroller(self) -> bool {
        matches!(self, Kind::Scroll | Kind::List | Kind::Tabs | Kind::Tree | Kind::Document)
    }

    /// A press surface: `held` / `activate` live here.
    pub fn is_press_surface(self) -> bool {
        matches!(self, Kind::Button | Kind::WindowButton | Kind::Check | Kind::Toggle | Kind::Radio | Kind::ListItem | Kind::Tab | Kind::TreeItem | Kind::Run | Kind::MenuItem | Kind::DropDown)
    }

    /// A box of a List's family: it scrolls itself along its layout,
    /// owns its rows' pick and the keys that move among them. A List, a
    /// Tabs, a Tree.
    ///
    /// Needed as one question for the code the family shares (the
    /// scroll, the layout, a row's handler found on its box).
    pub fn holds_rows(self) -> bool {
        matches!(self, Kind::List | Kind::Tabs | Kind::Tree)
    }

    /// A row of such a box: a List's `ListItem`, a Tabs' `Tab`, a Tree's
    /// `TreeItem`. The surface a tap, the pick and the keyboard's cursor
    /// attach to.
    pub fn is_row(self) -> bool {
        matches!(self, Kind::ListItem | Kind::Tab | Kind::TreeItem)
    }

    /// The kind of row a box of a List's family holds: `ListItem` in a
    /// List, `Tab` in a Tabs, `TreeItem` in a Tree. `None` for any other
    /// box.
    pub fn row_kind(self) -> Option<Kind> {
        match self {
            Kind::List => Some(Kind::ListItem),
            Kind::Tabs => Some(Kind::Tab),
            Kind::Tree => Some(Kind::TreeItem),
            _ => None,
        }
    }

    /// A List or a Tree: a box whose rows all come from ONE `repeat`,
    /// with a `select=` mode and one `empty { }` for no rows.
    ///
    /// Needed apart from `holds_rows`: a Tabs has neither (its tabs are
    /// written out too, one is always picked, and with no tab it shows
    /// nothing).
    pub fn selects_rows(self) -> bool {
        matches!(self, Kind::List | Kind::Tree)
    }
}

/// One axis of the sizing triad. `Fill`/`Hug` carry a weight (`fill(2)`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Len {
    Unset,
    Exact(Epx),
    Fill(f32),
    Hug(f32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    AlignUnset,
    Start,
    Center,
    End,
    /// `valign=baseline`, a Row's child: on one line with the letters of the
    /// others that say it (`Lay::baseline_line`). As `Start` for any other
    /// box.
    Baseline,
}

/// Where and how big, per the spec's Placement section. Margins/caps are
/// `None` when the file did not speak them (the difference between "inset
/// 0" and "unbound" matters for pins).
#[derive(Clone, Copy, Debug)]
pub struct Placement {
    pub halign: Align,
    pub valign: Align,
    pub width: Len,
    pub height: Len,
    pub min_width: Epx,
    pub min_height: Epx,
    pub max_width: Option<Epx>,
    pub max_height: Option<Epx>,
    /// `max_width=fill` / `max_height=fill`.
    pub max_width_fill: bool,
    pub max_height_fill: bool,
    /// left, top, right, bottom.
    pub margin: [Option<Epx>; 4],
    /// left, top, right, bottom — air inside the node's own box.
    pub padding: [Epx; 4],
    /// Per edge: `padding_<edge>=safe` — the platform's inset is added.
    pub padding_safe: [bool; 4],
    /// Per edge: `margin_<edge>=safe`.
    pub margin_safe: [bool; 4],
}

/// Compares two placements field by field, each value of an array on
/// its own.
///
/// Needed so the compare runs in the caller's code: the retained layout
/// compares a node's placement each time a resolve names the node
/// (`LookCopy::diff`), and a derived compare hands a margin's four values
/// to a slice compare the compiler may keep out of line. In GitHub's perf
/// run of 57d5d27 it did, and a scroll step cost 6,030 more instructions.
impl PartialEq for Placement {
    #[inline]
    fn eq(&self, other: &Placement) -> bool {
        // Every field named: a field added to `Placement` does not
        // compile until it is compared here.
        let Placement { halign, valign, width, height, min_width, min_height, max_width, max_height, max_width_fill, max_height_fill, margin, padding, padding_safe, margin_safe } = self;
        *halign == other.halign
            && *valign == other.valign
            && *width == other.width
            && *height == other.height
            && *min_width == other.min_width
            && *min_height == other.min_height
            && *max_width == other.max_width
            && *max_height == other.max_height
            && *max_width_fill == other.max_width_fill
            && *max_height_fill == other.max_height_fill
            && margin[0] == other.margin[0]
            && margin[1] == other.margin[1]
            && margin[2] == other.margin[2]
            && margin[3] == other.margin[3]
            && padding[0] == other.padding[0]
            && padding[1] == other.padding[1]
            && padding[2] == other.padding[2]
            && padding[3] == other.padding[3]
            && *padding_safe == other.padding_safe
            && *margin_safe == other.margin_safe
    }
}

impl Placement {
    pub const DEFAULT: Placement = Placement {
        halign: Align::AlignUnset,
        valign: Align::AlignUnset,
        width: Len::Unset,
        height: Len::Unset,
        min_width: Epx::ZERO,
        min_height: Epx::ZERO,
        max_width: None,
        max_height: None,
        max_width_fill: false,
        max_height_fill: false,
        margin: [None; 4],
        padding: [Epx::ZERO; 4],
        padding_safe: [false; 4],
        margin_safe: [false; 4],
    };
}

impl Default for Placement {
    fn default() -> Placement {
        Placement::DEFAULT
    }
}

/// A property key. Known keys are variants so layout/draw match on them;
/// anything else is `Other(name)`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PropKey {
    Text,
    Background,
    Color,
    FontSize,
    Spacing,
    CornerRadius,
    /// Per-corner radii — they join the plate family; the uniform
    /// `corner_radius=` writes all four, later on the line wins.
    CornerRadiusTopLeft,
    CornerRadiusTopRight,
    CornerRadiusBottomRight,
    CornerRadiusBottomLeft,
    /// Gradient `repeat=mirror`: the ramp runs 0..0.5 and mirrors back.
    GradientRepeat,
    /// `from=` / `to=`: a Gradient's 0..1 box points, or an Arc's degrees.
    From,
    To,
    /// Arc words: the swept angle (degrees, clockwise) and the stroke.
    Sweep,
    Thickness,
    /// How much of the box shows along an axis (0..1): layout space
    /// grows with the fraction — a disclosure reveal, not a clip mask.
    RevealX,
    RevealY,
    BorderThickness,
    BorderColor,
    /// `outline_thickness=3` with `outline_color=`: a line just inside
    /// the box's edge, drawn over what is in the box. Needed because a
    /// border takes room: a ring shown only under the mouse would move
    /// what is in the box each time it shows. One alone draws nothing.
    OutlineThickness,
    OutlineColor,
    /// `border_dash=[4, 1]`: dash and gap lengths in `border_thickness`
    /// units, repeated along the plate's edge (WPF StrokeDashArray; an odd
    /// list repeats to even out). Drawn as crisp axis-aligned quads —
    /// never antialiased line ends, which feather into a 1-epx gap and
    /// erase it (D257). Corners stay square while dashed.
    BorderDash,
    /// `dash=[4, 3]` on an Arc: dash and gap lengths in `thickness` units
    /// along the stroke (an Arc has no border — its stroke is
    /// `thickness=`). Same list rules as `border_dash=`.
    Dash,
    Opacity,
    /// `brightness=`: how light the box and the boxes in it are drawn,
    /// 0 (black) to 1 (as written).
    Brightness,
    Visibility,
    Disabled,
    /// `source=` on an Image: the file path, resolved by the build against
    /// its asset root (`BuildOptions::res_root`).
    Source,
    Value,
    /// `placeholder_text=` on an Input: drawn dimmed while the field is
    /// empty (Godot's LineEdit word, GPAR112).
    PlaceholderText,
    /// `max_length=` on an Input: typing stops at this many characters;
    /// absent or 0 = no cap (Godot's LineEdit word, GPAR112).
    MaxLength,
    Min,
    Max,
    Cols,
    /// `cells=` on a Tiles: `lattice` (the default — a cell is `span`
    /// units of the width) or `natural` (a cell is as wide as its own
    /// content; names-only catalogs, tag rows). `full_row` rows and exact
    /// widths pack the same either way. Live: code flips it and the mosaic
    /// re-packs (D112).
    Cells,
    /// `areas=` on a Grid: the named-region form, expanded at compile into
    /// the same `row { }` structure the row form builds.
    Areas,
    RowHeight,
    ColSpan,
    RowSpan,
    Fit,
    /// `window=[left, top, width, height]` on an Image: draw only this
    /// rectangle of the texture, in the texture's own pixels (the whole
    /// texture when unset). Needed because a canvas tile's texture carries
    /// a border copied from its neighbours so smoothing never shows a
    /// seam — the border must never reach the eye (shipped's AtlasTexture
    /// window over the buffered sector, CanvasView.cs Setup).
    Window,
    /// `sampling=smooth|pixel` on an Image: `smooth` blends between texels
    /// (the default); `pixel` shows each texel as a hard block — the
    /// canvas past 21 px per texel (shipped DisableImageFilteringLimitEpx:
    /// "precise pixel drawing when zoomed far in").
    Sampling,
    /// Where the motion of an Image's picture is, in seconds on the
    /// picture's own clock (`outlines::motion::Seconds`). Not set, the
    /// picture shows at rest.
    ///
    /// Needed so an `anim … for=` that plays a picture, and a program's
    /// code (`prop::PICTURE_TIME`), say which moment an Image draws.
    ///
    /// No file writes it: it has no word.
    PictureTime,
    TextHalign,
    TextValign,
    Wrap,
    Allow,
    Bars,
    ToggleMode,
    /// `selected=true` (Check/Toggle/Radio). Named apart from `State::Selected`: the codegen glob-imports both enums.
    SelectedProp,
    /// `fill=linear|radial` on a Gradient (apart from `Len::Fill`).
    GradientFill,
    Stops,
    Angle,
    Aspect,
    /// Font file key (`font="fonts/Light.ttf"`), inherited down the tree.
    Font,
    /// Text color (`font_color=`), the text half of `background=`.
    FontColor,
    /// `selection_color=` — an Input's or a Document's selection
    /// highlight (and its drag handles, drawn opaque). Unset: its text's
    /// color at 25%.
    SelectionColor,
    /// `color.a` — a Rectangle/Circle fill's alpha alone (whens/anims).
    ColorA,
    /// `stop_<n>_color` — a Gradient's declared stop, kept LIVE after
    /// declaration (GP40 step 4, user 2026-09-02: parametric keys, the
    /// `stop_1_color` spelling). 1-based, `stops=` declaration order.
    StopColor(u8),
    /// `stop_<n>_offset` — the live position half; a driven write
    /// clamps to stay non-decreasing (declared `@` order is G2005's).
    StopOffset(u8),
    /// `theme { disabled_opacity = … }`: how far a `disabled` node's
    /// content dims when no `when disabled` on it says otherwise.
    DisabledOpacity,
    ClipText,
    /// `overflow=more|wrap` on a Toolbar: what it does with the tools that
    /// do not fit its width. Every Toolbar writes it, on its own line.
    Overflow,
    /// `text_fit=stretch` on a Label: its text is ONE glyph whose ink
    /// box is stretched to fill the Label's box, each axis its own
    /// stretch — a speech bubble is one character of an ornament font
    /// pulled over the callout (Callout.xaml.cs's stretched TextMesh).
    /// `none` (the default) draws text as text.
    TextFit,
    /// `text_flip=horizontal|vertical|both` with `text_fit=stretch`:
    /// the stretched glyph mirrored, so a bubble's tail points at the
    /// chosen corner.
    TextFlip,
    ClipContents,
    /// Tiles cell props.
    Span,
    FullRow,
    /// Host-read keys: the compiler accepts them and no gogo pass reads
    /// them; the host program reads them off the page (`UNREAD_BY_DESIGN`
    /// says which and why).
    Loading,
    /// `release=unused` on an Image (or an `atlas` line): the host may free
    /// the picture's decoded copy once no live page names it, and decode
    /// it again when one does. Default: kept for the whole session.
    Release,
    TouchTarget,
    TapPulse,
    /// `press_tilt=true` on a press surface: while it is pressed the box
    /// leans away under the finger (`Runtime::press_tilt`).
    PressTilt,
    /// `letter_spacing=` on a Label: room added after each letter, in
    /// epx. Under zero the letters stand nearer.
    LetterSpacing,
    /// `page_transition=<name>` on a page's root: the `page_transition`
    /// block the page plays as it comes onto the screen and leaves it.
    /// Named apart from the `PageTransition` a page holds.
    PageTransitionProp,
    /// `page_item=true`: the box is one of the pieces of its page that a
    /// `page_transition` moves one by one (`each page_item`).
    PageItem,
    /// `page_shared_as=<label>`: the box flies to the box of the next
    /// page that goes by the same label (`each page_shared_item`).
    PageSharedAs,
    /// `autorepeat_after_sec=` on a Button: seconds from the finger's
    /// landing to the first `autorepeat` event.
    AutorepeatAfterSec,
    /// `autorepeat_per_sec=` on a Button: `autorepeat` events a second
    /// after the first one. One number keeps the pace even; `[from, to]`
    /// speeds it up from the first number to the second.
    AutorepeatPerSec,
    /// `autorepeat_speed_up_sec=` on a Button: seconds the pace of
    /// `autorepeat_per_sec=[from, to]` takes to go from `from` to `to`.
    AutorepeatSpeedUpSec,
    AccessibilityName,
    KeyboardTarget,
    Select,
    /// `Flow orientation=vertical` — items run DOWN and wrap into
    /// columns (WrapPanel's other axis; GPAR97).
    Orientation,
    Step,
    Automatic,
    /// `x.seat = <name>` in a `when`: the socket the node moves into (apart from `Kind::Seat`).
    SeatOf,
    /// `overlay=true`: the box sits on its parent without sizing it.
    Overlay,
    /// `interactive=true/false`: claims input / hit-invisible (no restyle).
    Interactive,
    /// The motion words: a node line's resting transform (`rotate=90`)
    /// and a `when` response over it.
    Scale,
    ScaleX,
    ScaleY,
    TranslateX,
    TranslateY,
    Rotate,
    /// `pivot=` — the 0..1 box point `scale` and `rotate` transform
    /// about (`0x0` = the top-left corner; unset = the center). A look
    /// word, not a motion channel: it places the fixed point, the
    /// channels do the moving.
    Pivot,
    /// Placement keys, so `when` blocks can carry them.
    Width,
    Height,
    MinWidth,
    MinHeight,
    MaxWidth,
    MaxHeight,
    Halign,
    Valign,
    MarginLeft,
    MarginTop,
    MarginRight,
    MarginBottom,
    Margin,
    PaddingLeft,
    PaddingTop,
    PaddingRight,
    PaddingBottom,
    Padding,
    Size,
    MinSize,
    // A Surface's own words come last, after every word that layout and
    // drawing read for each node.
    //
    // Needed because a word added in the middle gives every word after
    // it another number, which changes the code the compiler makes for
    // the reads of those words. A new word goes here, before `Other`.
    /// `draw=picture|commands|gpu` on a Surface: how the program's code fills
    /// it (`SurfaceDraw`). The file's line alone writes it: the build
    /// gives the Surface's name a type by it.
    Draw,
    /// `depth=true` on a `draw=gpu` Surface: the program's draw calls
    /// there test and write depth. The file's line alone writes it,
    /// written out as `true` or `false`: one such Surface in a build
    /// gives every frame of the program a depth buffer
    /// (`Page::has_depth_surface`).
    ///
    /// Not among the true-or-false words of `is_bool`: that function is
    /// asked for each field of each row a list fills, and no row and no
    /// `when` feeds this word. The compiler checks its value itself.
    Depth,
    /// `capture_mouse=true` on a Surface: the cursor is hidden and
    /// everything the mouse does goes to this Surface, for as long as
    /// the word is true (`Runtime::mouse_capture`). A game turns its
    /// camera that way. True or false like any other such word: the
    /// file's line, a `when` or code writes it.
    CaptureMouse,
    /// `side=top|bottom|left|right` on a Popup: the side of its parent's
    /// rectangle it opens on.
    Side,
    /// `align=start|center|end` on a Popup: where it sits along that
    /// side. Unwritten: centered.
    Align,
    /// `page="welcome.gogo"` on a ChildPage: the file of the page the
    /// box takes, in the pages' folder.
    PageFile,
    /// `mouse_buttons=any` on a box with `on:pointer=` (or
    /// `on:pointer_multi=`): a press of any button of the mouse reaches
    /// its code. Unwritten, or `primary`: the primary button alone, as
    /// every control takes it.
    ///
    /// Needed so a box that pans with the middle button gets that button,
    /// while every other such box keeps the right and the middle button
    /// out of code that knows only the primary one.
    MouseButtons,
    /// `font_weight=` on a box that shows text, or on a `Run`: how
    /// heavy its letters are (`FontWeight`), as a number.
    FontWeight,
    /// `italic=true` on a box that shows text, or on a `Run`: its words
    /// in italic.
    Italic,
    /// `underline=true` on a `Run`: a line under its words, in their
    /// color.
    Underline,
    /// `url="https://…"` on a `Run`: a press on its words opens the
    /// address in the system's browser (a host's `activate` of the
    /// `Run`).
    Url,
    /// `text_theme=Reader` on a Label or a Document, and `theme {
    /// text_theme = Reader }` for every one: the text theme its rich
    /// text's parts take their looks from (`TextThemeDef`). Flows down
    /// the tree, as `font=` does.
    TextTheme,
    /// `indent=24` in a text theme's `list` line: how far an item of a
    /// list moves in for each list it is in, in epx.
    Indent,
    /// `bullet="–"` in a text theme's `list` line: the letters before an
    /// item of a list with no number.
    Bullet,
    /// `header_background=#EEEEEE` in a text theme's `table` line: behind
    /// the cells of a table's head row.
    HeaderBackground,
    /// `touch_margin=7` on a box that takes input: how far past its
    /// rectangle, on every side, the box still takes the mouse and a
    /// finger. What the box draws and its place in the layout stay as
    /// they are (`draw::hit`).
    TouchMargin,
    /// `touch_margin_left=7`: `touch_margin=` for the left side alone.
    /// A side's own word wins over `touch_margin=`.
    TouchMarginLeft,
    /// As `TouchMarginLeft`, for the top.
    TouchMarginTop,
    /// As `TouchMarginLeft`, for the right.
    TouchMarginRight,
    /// As `TouchMarginLeft`, for the bottom.
    TouchMarginBottom,
    /// `picker.layout = Column` in a `when`, and from code: how a List
    /// lays out its rows now, in place of the kind its `layout` block
    /// writes (`layout Row { … }`). Never written on a List's own line:
    /// the block is where a List says it.
    Layout,
    /// `level=2` on a `TreeItem`: how deep the row sits, a whole number
    /// from 0. Its content moves in by that many of its Tree's `indent=`,
    /// and the row belongs to the nearest row above it of a smaller
    /// level.
    Level,
    /// `leaf=true` on a `TreeItem`: the row does not open (a file among
    /// folders). A row that is no leaf opens and closes, and the rows
    /// that belong to it take no room while it is not open. A state as
    /// well, as `selected=` is: `when leaf` answers it. Named apart from
    /// `State::Leaf`: the codegen glob-imports both enums.
    LeafProp,
    /// `type=folder` or `type=$item.type` on a row: which of its List's
    /// templates is its body (`template TreeItem for_type=folder`), and
    /// so how tall it is when the types have heights.
    RowType,
    /// `line_numbers=true` on a Document: each line of plain text has its
    /// number beside it, in a margin at the left as wide as the largest.
    LineNumbers,
    /// `editable=true` on a Document: its plain text or its code is typed in,
    /// with the keys of a code editor.
    Editable,
    /// `scroll_past_end=true` on a Document: its text goes on scrolling past
    /// its end, until its last line is at the top of the view.
    ScrollPastEnd,
    /// `open_pages_inside=true` on a ChildPage: a page opened by the page in
    /// the box, or by one in it, opens in the box, over that page.
    OpenPagesInside,
    /// `highlight_color=` on a Document: the color under the words code
    /// highlighted (`Runtime::highlight_places`). Unset: the selection's
    /// color at half its strength.
    HighlightColor,
    /// `caret_line_color=` on a Document that is typed in: the color behind
    /// each line a caret is on, from its text to the box's right edge. The
    /// line's number is in the text's own color then. Unset: no line is
    /// marked.
    CaretLineColor,
    /// `unused_keys_to=files` on an Input: the List or Tree that takes the
    /// keys the field does not use (Up, Down, Page Up, Page Down), and
    /// picks its rows by them while the field keeps the keyboard.
    UnusedKeysTo,
    /// `multiline=true` on an Input: its text has many lines, folded at its
    /// width (`crate::field`).
    Multiline,
    /// `commit_on_enter=true` on an Input of many lines: Enter commits it
    /// and Shift+Enter starts a line. Unset, Enter starts a line and
    /// Ctrl+Enter commits. An Input of one line always commits on Enter.
    CommitOnEnter,
    /// `keys=F2` on a MenuItem: the keys that do what the item does, with
    /// the menu closed too (`crate::menu::MenuKeys`).
    Keys,
    /// `scrollbar_side=top` on a box that scrolls: which of its sides a
    /// scroll bar lies at. `top` and `bottom` place the bar that goes
    /// sideways, `left` and `right` the one that goes down.
    ScrollbarSide,
    /// `zoom=1.25`: the box and all in it that much larger, laid out again
    /// (`crate::zoom`).
    Zoom,
    /// The place in `Page::menus` of the Menu a node opens, and on the Menu
    /// itself its own. The build writes it: no file can, so it has no word.
    ///
    /// A prop, so each row copied from a template opens its template's menu.
    MenuOf,
    /// `action=minimize|maximize|close` on a WindowButton: what a press of it
    /// does to the window its page is in (`crate::prop::WindowAction`). Every
    /// WindowButton writes it, on its own line.
    Action,
    /// `show_under_system_title_bar_macos_linux=true|false` on a TitleBar:
    /// whether it shows in a window whose title bar the system draws, as
    /// macOS and Linux do, as a row under that bar. Every TitleBar writes
    /// it, on its own line.
    ShowUnderSystemTitleBarMacosLinux,
    /// `can_drag_pane_to_new_window=true` on a Dock: a tab or a group that the pointer
    /// drags out of the Dock gets a pane window, which a host shows in a
    /// window of its own (`crate::dock`).
    CanDragPaneToNewWindow,
    /// `can_drag=false` on a Pane of a Dock: the pointer drags its tab
    /// nowhere, and no other tab lands before it (`crate::tab_drag`).
    CanDrag,
    /// `is_playing=true` on an Image: its picture's own motion plays, again
    /// and again, for as long as the Image shows
    /// (`crate::runtime::Runtime`, `play_pictures`).
    IsPlaying,
    Other(StrId),
}

/// Every property word and its key — the one spelling table: `from_word`
/// reads it, `word` spells a key back for a did-you-mean, and the per-kind
/// table below says where each is legal.
pub const WORDS: &[(&str, PropKey)] = &[
    ("text", PropKey::Text),
    ("background", PropKey::Background),
    ("color", PropKey::Color),
    ("font_size", PropKey::FontSize),
    ("spacing", PropKey::Spacing),
    ("corner_radius", PropKey::CornerRadius),
    ("corner_radius_top_left", PropKey::CornerRadiusTopLeft),
    ("corner_radius_top_right", PropKey::CornerRadiusTopRight),
    ("corner_radius_bottom_right", PropKey::CornerRadiusBottomRight),
    ("corner_radius_bottom_left", PropKey::CornerRadiusBottomLeft),
    ("repeat", PropKey::GradientRepeat),
    ("from", PropKey::From),
    ("to", PropKey::To),
    ("sweep", PropKey::Sweep),
    ("thickness", PropKey::Thickness),
    ("reveal_x", PropKey::RevealX),
    ("reveal_y", PropKey::RevealY),
    ("border_thickness", PropKey::BorderThickness),
    ("border_color", PropKey::BorderColor),
    ("outline_thickness", PropKey::OutlineThickness),
    ("outline_color", PropKey::OutlineColor),
    ("border_dash", PropKey::BorderDash),
    ("dash", PropKey::Dash),
    ("opacity", PropKey::Opacity),
    ("brightness", PropKey::Brightness),
    ("visibility", PropKey::Visibility),
    ("disabled", PropKey::Disabled),
    ("source", PropKey::Source),
    ("value", PropKey::Value),
    ("placeholder_text", PropKey::PlaceholderText),
    ("max_length", PropKey::MaxLength),
    ("min", PropKey::Min),
    ("max", PropKey::Max),
    ("cols", PropKey::Cols),
    ("cells", PropKey::Cells),
    ("areas", PropKey::Areas),
    ("page", PropKey::PageFile),
    ("row_height", PropKey::RowHeight),
    ("col_span", PropKey::ColSpan),
    ("row_span", PropKey::RowSpan),
    ("fit", PropKey::Fit),
    ("window", PropKey::Window),
    ("sampling", PropKey::Sampling),
    ("horizontal_alignment", PropKey::TextHalign),
    ("vertical_alignment", PropKey::TextValign),
    ("wrap", PropKey::Wrap),
    ("allow", PropKey::Allow),
    ("bars", PropKey::Bars),
    ("toggle", PropKey::ToggleMode),
    ("selected", PropKey::SelectedProp),
    ("fill", PropKey::GradientFill),
    ("stops", PropKey::Stops),
    ("angle", PropKey::Angle),
    ("aspect", PropKey::Aspect),
    ("font", PropKey::Font),
    ("font_color", PropKey::FontColor),
    ("selection_color", PropKey::SelectionColor),
    ("color.a", PropKey::ColorA),
    ("disabled_opacity", PropKey::DisabledOpacity),
    ("clip_text", PropKey::ClipText),
    ("overflow", PropKey::Overflow),
    ("text_fit", PropKey::TextFit),
    ("text_flip", PropKey::TextFlip),
    ("clip_contents", PropKey::ClipContents),
    ("span", PropKey::Span),
    ("full_row", PropKey::FullRow),
    ("loading", PropKey::Loading),
    ("release", PropKey::Release),
    ("touch_target", PropKey::TouchTarget),
    ("tap_pulse", PropKey::TapPulse),
    ("press_tilt", PropKey::PressTilt),
    ("letter_spacing", PropKey::LetterSpacing),
    ("page_transition", PropKey::PageTransitionProp),
    ("page_item", PropKey::PageItem),
    ("page_shared_as", PropKey::PageSharedAs),
    ("autorepeat_after_sec", PropKey::AutorepeatAfterSec),
    ("autorepeat_per_sec", PropKey::AutorepeatPerSec),
    ("autorepeat_speed_up_sec", PropKey::AutorepeatSpeedUpSec),
    ("accessibility_name", PropKey::AccessibilityName),
    ("keyboard_target", PropKey::KeyboardTarget),
    ("select", PropKey::Select),
    ("orientation", PropKey::Orientation),
    ("step", PropKey::Step),
    ("automatic", PropKey::Automatic),
    ("seat", PropKey::SeatOf),
    ("overlay", PropKey::Overlay),
    ("interactive", PropKey::Interactive),
    ("scale", PropKey::Scale),
    ("scale.x", PropKey::ScaleX),
    ("scale.y", PropKey::ScaleY),
    ("translate.x", PropKey::TranslateX),
    ("translate.y", PropKey::TranslateY),
    ("rotate", PropKey::Rotate),
    ("pivot", PropKey::Pivot),
    ("width", PropKey::Width),
    ("height", PropKey::Height),
    ("min_width", PropKey::MinWidth),
    ("min_height", PropKey::MinHeight),
    ("max_width", PropKey::MaxWidth),
    ("max_height", PropKey::MaxHeight),
    ("halign", PropKey::Halign),
    ("valign", PropKey::Valign),
    ("margin_left", PropKey::MarginLeft),
    ("margin_top", PropKey::MarginTop),
    ("margin_right", PropKey::MarginRight),
    ("margin_bottom", PropKey::MarginBottom),
    ("margin", PropKey::Margin),
    ("padding_left", PropKey::PaddingLeft),
    ("padding_top", PropKey::PaddingTop),
    ("padding_right", PropKey::PaddingRight),
    ("padding_bottom", PropKey::PaddingBottom),
    ("padding", PropKey::Padding),
    ("size", PropKey::Size),
    ("min_size", PropKey::MinSize),
    ("draw", PropKey::Draw),
    ("depth", PropKey::Depth),
    ("capture_mouse", PropKey::CaptureMouse),
    ("mouse_buttons", PropKey::MouseButtons),
    ("font_weight", PropKey::FontWeight),
    ("italic", PropKey::Italic),
    ("underline", PropKey::Underline),
    ("side", PropKey::Side),
    ("align", PropKey::Align),
    // New words go last: a lookup at run time reads this list in order,
    // and a word put before others makes each of theirs compare once
    // more.
    ("url", PropKey::Url),
    ("text_theme", PropKey::TextTheme),
    ("indent", PropKey::Indent),
    ("bullet", PropKey::Bullet),
    ("header_background", PropKey::HeaderBackground),
    ("touch_margin", PropKey::TouchMargin),
    ("touch_margin_left", PropKey::TouchMarginLeft),
    ("touch_margin_top", PropKey::TouchMarginTop),
    ("touch_margin_right", PropKey::TouchMarginRight),
    ("touch_margin_bottom", PropKey::TouchMarginBottom),
    ("layout", PropKey::Layout),
    ("level", PropKey::Level),
    ("leaf", PropKey::LeafProp),
    ("type", PropKey::RowType),
    ("line_numbers", PropKey::LineNumbers),
    ("editable", PropKey::Editable),
    ("scroll_past_end", PropKey::ScrollPastEnd),
    ("open_pages_inside", PropKey::OpenPagesInside),
    ("highlight_color", PropKey::HighlightColor),
    ("caret_line_color", PropKey::CaretLineColor),
    ("unused_keys_to", PropKey::UnusedKeysTo),
    ("multiline", PropKey::Multiline),
    ("commit_on_enter", PropKey::CommitOnEnter),
    ("keys", PropKey::Keys),
    ("scrollbar_side", PropKey::ScrollbarSide),
    ("zoom", PropKey::Zoom),
    ("action", PropKey::Action),
    ("show_under_system_title_bar_macos_linux", PropKey::ShowUnderSystemTitleBarMacosLinux),
    ("can_drag_pane_to_new_window", PropKey::CanDragPaneToNewWindow),
    ("can_drag", PropKey::CanDrag),
    ("is_playing", PropKey::IsPlaying),
];

impl PropKey {
    pub fn from_word(word: &str) -> Option<PropKey> {
        if let Some(k) = WORDS.iter().find(|(w, _)| *w == word).map(|(_, k)| *k) {
            return Some(k);
        }
        // The numbered stop family (`stop_2_color`): the number rides
        // IN the key — no cap, the real check is against the gradient's
        // declared count.
        let rest = word.strip_prefix("stop_")?;
        let (n, prop) = rest.split_once('_')?;
        let n: u8 = n.parse().ok()?;
        if n == 0 {
            return None;
        }
        match prop {
            "color" => Some(PropKey::StopColor(n)),
            "offset" => Some(PropKey::StopOffset(n)),
            _ => None,
        }
    }

    /// Keys holding ONE color — the keys whose `.a` anim lane (GP40)
    /// moves alpha alone, and whose anim layer stores `VNum` alphas for
    /// `compose_anim` to put on the ladder's hue.
    pub fn is_color(self) -> bool {
        matches!(self, PropKey::Background | PropKey::Color | PropKey::BorderColor | PropKey::OutlineColor | PropKey::FontColor | PropKey::SelectionColor | PropKey::HighlightColor | PropKey::CaretLineColor | PropKey::StopColor(_) | PropKey::HeaderBackground)
    }

    /// Keys that are true or false: `overlay=maybe` is refused (G0078)
    /// where it would read as "not an overlay" with a clean build.
    pub fn is_bool(self) -> bool {
        matches!(self, PropKey::ShowUnderSystemTitleBarMacosLinux | PropKey::CanDragPaneToNewWindow | PropKey::CanDrag | PropKey::IsPlaying | PropKey::PageItem | PropKey::Overlay | PropKey::Interactive | PropKey::Wrap | PropKey::ClipContents | PropKey::Disabled | PropKey::SelectedProp | PropKey::FullRow | PropKey::ToggleMode | PropKey::CaptureMouse | PropKey::Italic | PropKey::Underline | PropKey::LeafProp | PropKey::LineNumbers | PropKey::Editable | PropKey::ScrollPastEnd | PropKey::OpenPagesInside | PropKey::Multiline | PropKey::CommitOnEnter)
    }

    /// The words a word key takes, when the set is closed (`halign=`,
    /// `visibility=`, `fit=` …). Alignment words are per axis and physical.
    ///
    /// Needed because a typo in such a word (`visibility=maybe`) would
    /// read as "no word": the compiler refuses it on a file's line
    /// (G0057) and `set_items` refuses it in an item's field (G9101),
    /// from this one table.
    ///
    /// Returns `None` for a key that takes no fixed set of words.
    pub fn closed_words(self) -> Option<&'static [&'static str]> {
        match self {
            PropKey::Halign | PropKey::TextHalign => Some(&["left", "center", "right"]),
            PropKey::Valign => Some(&["top", "center", "bottom", "baseline"]),
            PropKey::TextValign => Some(&["top", "center", "bottom"]),
            PropKey::Visibility => Some(&["visible", "space_only", "gone"]),
            PropKey::Fit => Some(&["contain", "cover", "distort"]),
            PropKey::TextFit => Some(&["none", "stretch"]),
            PropKey::TextFlip => Some(&["none", "horizontal", "vertical", "both"]),
            PropKey::ClipText => Some(&["none", "end", "path"]),
            PropKey::Overflow => Some(&["more", "wrap"]),
            PropKey::Allow => Some(&["horizontal", "vertical", "both"]),
            PropKey::Bars => Some(&["auto", "never", "always", "reserve"]),
            PropKey::Cells => Some(&["lattice", "natural"]),
            PropKey::Orientation => Some(&["horizontal", "vertical"]),
            PropKey::Select => Some(&["one", "many", "off"]),
            PropKey::Layout => Some(&["Row", "Column", "Flow", "Tiles"]),
            PropKey::TouchTarget | PropKey::KeyboardTarget => Some(&["off"]),
            PropKey::GradientFill => Some(&["linear", "radial", "conic"]),
            PropKey::GradientRepeat => Some(&["none", "repeat", "mirror"]),
            PropKey::Loading => Some(&["lazy", "eager"]),
            PropKey::Release => Some(&["unused"]),
            PropKey::Sampling => Some(&["smooth", "pixel"]),
            PropKey::Draw => Some(&["picture", "commands", "gpu"]),
            PropKey::MouseButtons => Some(&["primary", "any"]),
            PropKey::ScrollbarSide => Some(&["top", "bottom", "left", "right"]),
            PropKey::Action => Some(&["minimize", "maximize", "close"]),
            _ => None,
        }
    }

    /// `word` as this key stores it: its place in the key's closed set.
    ///
    /// Returns `None` for a key with no closed set, and for a word that
    /// is not of the set (letters compare as written, lower case).
    pub fn word_value(self, word: &str) -> Option<Value> {
        let place: usize = self.closed_words()?.iter().position(|w| *w == word)?;
        Some(Value::VWord(place as u8))
    }

    /// The word a key is written as (`PropKey::FontColor` → `font_color`);
    /// `Other` has no fixed spelling and gives "".
    ///
    /// Needed out of line, never folded into its caller: only messages
    /// call it, and they sit in functions that run for each row of a
    /// list (`runtime::item_fits`). Folded in, it changed those
    /// functions' code each time the table of words grew by one.
    #[cold]
    #[inline(never)]
    pub fn word(self) -> &'static str {
        WORDS.iter().find(|(_, k)| *k == self).map_or("", |(w, _)| *w)
    }

    /// Keys that take a number: `opacity=red` or `scale=big` is refused
    /// (G0058) instead of reading as "no value" — a bare word here is a
    /// typo that would otherwise do nothing on screen. `value=` stays open
    /// (a Slider's number, the name of a `choice`'s Radio).
    pub fn is_number(self) -> bool {
        matches!(
            self,
            PropKey::FontSize
                | PropKey::LetterSpacing
                | PropKey::Spacing
                | PropKey::Indent
                | PropKey::CornerRadius
                | PropKey::BorderThickness
                | PropKey::OutlineThickness
                | PropKey::Opacity
                | PropKey::Brightness
                | PropKey::Min
                | PropKey::Max
                | PropKey::Step
                | PropKey::ColSpan
                | PropKey::RowSpan
                | PropKey::Level
                | PropKey::Angle
                | PropKey::DisabledOpacity
                | PropKey::Span
                | PropKey::Scale
                | PropKey::ScaleX
                | PropKey::ScaleY
                | PropKey::TranslateX
                | PropKey::TranslateY
                | PropKey::Rotate
                | PropKey::ColorA
                | PropKey::StopOffset(_)
                | PropKey::TouchMargin
                | PropKey::TouchMarginLeft
                | PropKey::TouchMarginTop
                | PropKey::TouchMarginRight
                | PropKey::TouchMarginBottom
                | PropKey::Zoom
        )
    }

    /// Keys whose number is a length in epx: `width=120` compiles to
    /// `Value::VLen`, and code writes `Epx(120.0)`.
    ///
    /// Not here: a number that is no length (opacity, an angle, a scale,
    /// a fraction, a control's value, `border_dash=` and `dash=` in
    /// multiples of the thickness, `window=` in a picture's pixels), and
    /// `cols=`, whose bare number is a count (its list's numbers are
    /// track widths, lengths all the same).
    pub fn is_length(self) -> bool {
        matches!(
            self,
            PropKey::FontSize
                | PropKey::LetterSpacing
                | PropKey::Spacing
                | PropKey::Indent
                | PropKey::CornerRadius
                | PropKey::CornerRadiusTopLeft
                | PropKey::CornerRadiusTopRight
                | PropKey::CornerRadiusBottomRight
                | PropKey::CornerRadiusBottomLeft
                | PropKey::Thickness
                | PropKey::BorderThickness
                | PropKey::OutlineThickness
                | PropKey::RowHeight
                | PropKey::TranslateX
                | PropKey::TranslateY
                | PropKey::Width
                | PropKey::Height
                | PropKey::MinWidth
                | PropKey::MinHeight
                | PropKey::MaxWidth
                | PropKey::MaxHeight
                | PropKey::MarginLeft
                | PropKey::MarginTop
                | PropKey::MarginRight
                | PropKey::MarginBottom
                | PropKey::Margin
                | PropKey::PaddingLeft
                | PropKey::PaddingTop
                | PropKey::PaddingRight
                | PropKey::PaddingBottom
                | PropKey::Padding
                | PropKey::Size
                | PropKey::MinSize
                | PropKey::TouchMargin
                | PropKey::TouchMarginLeft
                | PropKey::TouchMarginTop
                | PropKey::TouchMarginRight
                | PropKey::TouchMarginBottom
        )
    }

    /// The five words of a touch margin: `touch_margin=` and one a
    /// side.
    pub fn is_touch_margin(self) -> bool {
        matches!(self, PropKey::TouchMargin | PropKey::TouchMarginLeft | PropKey::TouchMarginTop | PropKey::TouchMarginRight | PropKey::TouchMarginBottom)
    }

    /// Keys whose `220x110` is two lengths (`Value::VSize`). One number
    /// for both sides (`size=44`) is a length like any other.
    pub fn is_length_pair(self) -> bool {
        matches!(self, PropKey::Size | PropKey::MinSize)
    }

    pub fn is_placement(self) -> bool {
        matches!(
            self,
            PropKey::Width
                | PropKey::Height
                | PropKey::MinWidth
                | PropKey::MinHeight
                | PropKey::MaxWidth
                | PropKey::MaxHeight
                | PropKey::Halign
                | PropKey::Valign
                | PropKey::MarginLeft
                | PropKey::MarginTop
                | PropKey::MarginRight
                | PropKey::MarginBottom
                | PropKey::Margin
                | PropKey::PaddingLeft
                | PropKey::PaddingTop
                | PropKey::PaddingRight
                | PropKey::PaddingBottom
                | PropKey::Padding
                | PropKey::Size
                | PropKey::MinSize
        )
    }
}

// ----- which words each kind takes (E8, 2026-08-31) ------------------------
//
// One table, read three ways: the compiler refuses a word that is not in
// its kind's row (an error naming the nearest legal word), the docs list
// each kind's words from it (`kind_words`), and `every_prop_key_is_read`
// checks every key has a row somewhere.
//
// Needed because a word the file spells and no pass reads is a silent
// drop (`Column value=3` lays out nothing, `Label cols=2` too) — with the
// table every such word is a build error instead (docs/gogo-design.md §8,
// E8 2026-08-31).

/// Placement, presence and motion — every box carries these.
const BOX: &[PropKey] = &[
    PropKey::Width,
    PropKey::Height,
    PropKey::MinWidth,
    PropKey::MinHeight,
    PropKey::MaxWidth,
    PropKey::MaxHeight,
    PropKey::Size,
    PropKey::MinSize,
    PropKey::Halign,
    PropKey::Valign,
    PropKey::Margin,
    PropKey::MarginLeft,
    PropKey::MarginTop,
    PropKey::MarginRight,
    PropKey::MarginBottom,
    PropKey::Aspect,
    PropKey::Opacity,
    PropKey::Brightness,
    PropKey::Visibility,
    PropKey::Overlay,
    PropKey::Interactive,
    PropKey::Font,
    PropKey::Scale,
    PropKey::ScaleX,
    PropKey::ScaleY,
    PropKey::TranslateX,
    PropKey::TranslateY,
    PropKey::Rotate,
    PropKey::Pivot,
    PropKey::SeatOf,
    PropKey::Disabled,
    PropKey::TouchTarget,
    PropKey::RevealX,
    PropKey::RevealY,
    PropKey::AccessibilityName,
    PropKey::KeyboardTarget,
    PropKey::MouseButtons,
    PropKey::TouchMargin,
    PropKey::TouchMarginLeft,
    PropKey::TouchMarginTop,
    PropKey::TouchMarginRight,
    PropKey::TouchMarginBottom,
    PropKey::Zoom,
    PropKey::PageTransitionProp,
    PropKey::PageItem,
    PropKey::PageSharedAs,
];
/// The plate behind a box's content. Any box has one (E8): a Label with
/// `background=` gets a plate under its text, padding included, the same
/// as a Panel — no wrapping Panel needed.
const PLATE: &[PropKey] = &[PropKey::Background, PropKey::CornerRadius, PropKey::CornerRadiusTopLeft, PropKey::CornerRadiusTopRight, PropKey::CornerRadiusBottomRight, PropKey::CornerRadiusBottomLeft, PropKey::BorderThickness, PropKey::BorderColor, PropKey::BorderDash, PropKey::OutlineThickness, PropKey::OutlineColor, PropKey::ClipContents];
/// Air inside the box around its children or text.
const PADDING: &[PropKey] = &[PropKey::Padding, PropKey::PaddingLeft, PropKey::PaddingTop, PropKey::PaddingRight, PropKey::PaddingBottom];
/// The words of a box that shows text of its own.
const TEXT: &[PropKey] = &[PropKey::Text, PropKey::FontSize, PropKey::FontColor, PropKey::FontWeight, PropKey::Italic, PropKey::Wrap, PropKey::ClipText, PropKey::TextHalign, PropKey::TextValign];
/// A press surface's words (`disabled=` is every box's: it cascades down
/// a subtree, so a Panel can switch off everything in it).
const PRESS: &[PropKey] = &[PropKey::TapPulse, PropKey::PressTilt];
/// The shared row: a box with a plate and padding, and no word of its own.
const SHARED: &[&[PropKey]] = &[BOX, PLATE, PADDING];

/// A Grid cell's words — legal on any box whose parent is a Grid row.
pub const GRID_CELL: &[PropKey] = &[PropKey::ColSpan, PropKey::RowSpan];
/// A Tiles cell's words — legal on any box whose parent is a Tiles.
pub const TILES_CELL: &[PropKey] = &[PropKey::Span, PropKey::FullRow];

/// The rows: which groups (and own words) each kind takes.
fn kind_row(kind: Kind) -> &'static [&'static [PropKey]] {
    match kind {
        Kind::View => &[BOX, PLATE, PADDING, &[PropKey::DisabledOpacity]],
        Kind::Panel | Kind::Layers | Kind::Custom => SHARED,
        Kind::Pane => &[BOX, PLATE, PADDING, &[PropKey::CanDrag]],
        Kind::Dock => &[BOX, PLATE, PADDING, &[PropKey::CanDragPaneToNewWindow]],
        Kind::Column | Kind::Row => &[BOX, PLATE, PADDING, &[PropKey::Spacing]],
        Kind::TitleBar => &[BOX, PLATE, PADDING, &[PropKey::Spacing, PropKey::ShowUnderSystemTitleBarMacosLinux]],
        Kind::Toolbar => &[BOX, PLATE, PADDING, &[PropKey::Spacing, PropKey::Overflow]],
        Kind::Flow => &[BOX, PLATE, PADDING, &[PropKey::Spacing, PropKey::Orientation]],
        Kind::Scroll => &[BOX, PLATE, PADDING, &[PropKey::Allow, PropKey::Bars, PropKey::ScrollbarSide]],
        Kind::Grid => &[BOX, PLATE, PADDING, &[PropKey::Cols, PropKey::Areas, PropKey::RowHeight, PropKey::Spacing]],
        Kind::Tiles => &[BOX, PLATE, PADDING, &[PropKey::Cols, PropKey::Cells, PropKey::Spacing]],
        // `text_fit`/`text_flip`: a Label alone stretches a glyph over
        // its box (a Button's text stays text).
        Kind::Label => &[BOX, PLATE, PADDING, TEXT, &[PropKey::LetterSpacing, PropKey::TextFit, PropKey::TextFlip, PropKey::TextTheme]],
        // A Run has no box: it formats some of the sentence's words.
        Kind::Run => &[&[PropKey::Font, PropKey::FontSize, PropKey::FontColor, PropKey::Background, PropKey::FontWeight, PropKey::Italic, PropKey::Underline, PropKey::Url]],
        Kind::Button => &[BOX, PLATE, PADDING, TEXT, PRESS, &[PropKey::ToggleMode, PropKey::SelectedProp, PropKey::AutorepeatAfterSec, PropKey::AutorepeatPerSec, PropKey::AutorepeatSpeedUpSec]],
        // A Button's words but those of a switch and of a press that repeats:
        // one press does its `action=` once.
        Kind::WindowButton => &[BOX, PLATE, PADDING, TEXT, PRESS, &[PropKey::Action]],
        Kind::Image => &[BOX, PLATE, &[PropKey::Source, PropKey::Fit, PropKey::Loading, PropKey::Release, PropKey::Window, PropKey::Sampling, PropKey::Color, PropKey::IsPlaying]],
        // The three picture words are a `draw=picture` Surface's alone,
        // `clip_contents=` a `draw=commands` one's: the compiler refuses
        // each beside another `draw=`. A `draw=gpu` Surface takes none.
        Kind::Surface => &[BOX, &[PropKey::Draw, PropKey::Fit, PropKey::Window, PropKey::Sampling, PropKey::ClipContents, PropKey::Depth, PropKey::CaptureMouse]],
        Kind::Rectangle => &[BOX, &[PropKey::Color, PropKey::ColorA, PropKey::CornerRadius, PropKey::CornerRadiusTopLeft, PropKey::CornerRadiusTopRight, PropKey::CornerRadiusBottomRight, PropKey::CornerRadiusBottomLeft, PropKey::BorderThickness, PropKey::BorderColor, PropKey::BorderDash]],
        Kind::Circle => &[BOX, &[PropKey::Color, PropKey::ColorA, PropKey::BorderThickness, PropKey::BorderColor, PropKey::BorderDash]],
        // `corner_radius` (Q9, user 2026-09-05): a rounded or disc-shaped
        // ramp — the brush-options preview ball. The uniform key only: the
        // per-corner radii ride the draw's uv slot, which a gradient's band
        // already uses.
        Kind::Gradient => &[BOX, &[PropKey::Stops, PropKey::GradientFill, PropKey::Angle, PropKey::GradientRepeat, PropKey::From, PropKey::To, PropKey::CornerRadius]],
        Kind::Arc => &[BOX, &[PropKey::Color, PropKey::ColorA, PropKey::From, PropKey::Sweep, PropKey::Thickness, PropKey::Dash]],
        // A Slider's `background=` is its track, `color=` the filled part.
        Kind::Slider => &[BOX, &[PropKey::Background, PropKey::CornerRadius, PropKey::Color, PropKey::Value, PropKey::Min, PropKey::Max, PropKey::Step]],
        Kind::Input => &[BOX, PLATE, PADDING, TEXT, &[PropKey::PlaceholderText, PropKey::MaxLength, PropKey::SelectionColor, PropKey::UnusedKeysTo, PropKey::Multiline, PropKey::CommitOnEnter]],
        Kind::Check | Kind::Radio => &[BOX, PLATE, PADDING, TEXT, PRESS, &[PropKey::SelectedProp]],
        Kind::Toggle => &[BOX, PLATE, PADDING, TEXT, PRESS, &[PropKey::SelectedProp, PropKey::Value]],
        Kind::Choice => &[BOX, &[PropKey::Value, PropKey::Spacing]],
        Kind::List => &[BOX, PLATE, PADDING, &[PropKey::Select, PropKey::Spacing, PropKey::Bars, PropKey::ScrollbarSide, PropKey::Layout, PropKey::RowHeight]],
        // Its words' size and color, and the room between its blocks; its
        // font is a box's word.
        Kind::Document => &[BOX, PLATE, PADDING, &[PropKey::Text, PropKey::FontSize, PropKey::FontColor, PropKey::Spacing, PropKey::Bars, PropKey::ScrollbarSide, PropKey::SelectionColor, PropKey::TextTheme, PropKey::Wrap, PropKey::LineNumbers, PropKey::Editable, PropKey::ScrollPastEnd, PropKey::HighlightColor, PropKey::CaretLineColor]],
        Kind::ListItem => &[BOX, PLATE, PADDING, PRESS, &[PropKey::SelectedProp, PropKey::RowType]],
        // One tab is always picked: a Tabs takes no `select=`.
        Kind::Tabs => &[BOX, PLATE, PADDING, &[PropKey::Spacing, PropKey::Bars, PropKey::ScrollbarSide, PropKey::Layout]],
        Kind::Tab => &[BOX, PLATE, PADDING, PRESS, &[PropKey::SelectedProp]],
        // A List's words, and how far a level moves a row's content in.
        // Its rows lie top to bottom: no `layout`.
        Kind::Tree => &[BOX, PLATE, PADDING, &[PropKey::Select, PropKey::Spacing, PropKey::Bars, PropKey::ScrollbarSide, PropKey::Indent, PropKey::RowHeight]],
        Kind::TreeItem => &[BOX, PLATE, PADDING, PRESS, &[PropKey::SelectedProp, PropKey::Level, PropKey::LeafProp, PropKey::RowType]],
        Kind::Slot => &[BOX, PLATE, PADDING, &[PropKey::Automatic]],
        Kind::Seat | Kind::GridRow => &[BOX],
        // A Popup has no look of its own: what it holds has. Its size
        // words cap or fix the box its content sits in.
        Kind::Popup => &[BOX, &[PropKey::Side, PropKey::Align]],
        // `spacing=`: the room between its items.
        Kind::Menu => &[BOX, PLATE, PADDING, &[PropKey::Spacing]],
        Kind::MenuItem => &[BOX, PLATE, PADDING, TEXT, PRESS, &[PropKey::Keys, PropKey::SelectedProp]],
        // `value=` is its `choice`'s: the line is read before a property is.
        Kind::DropDown => &[BOX, PLATE, PADDING, TEXT, PRESS, &[PropKey::Value]],
        // A plate behind the ad, and padding around it. `height=` is
        // refused where the line is read: the ad says it.
        Kind::AdBanner => SHARED,
        // A line: its stack says which way it runs and how long it is (or
        // its `width=` or `height=` along it), `thickness=` how thick.
        Kind::Divider => &[BOX, &[PropKey::Color, PropKey::Thickness]],
        // A line: its stack says how long it is, `thickness=` how thick.
        Kind::Splitter => &[&[PropKey::Color, PropKey::Thickness, PropKey::Opacity, PropKey::Brightness, PropKey::Visibility, PropKey::Interactive, PropKey::Disabled, PropKey::AccessibilityName, PropKey::KeyboardTarget]],
        // The text theme has the look: the box says where the lines go.
        Kind::CodeLines => &[BOX, PADDING],
        // The child page has the look: the box says where it goes.
        Kind::ChildPage => &[BOX, &[PropKey::PageFile, PropKey::OpenPagesInside, PropKey::ClipContents]],
        // Structure words: their line takes clauses or one size word, no
        // properties (`gap 8`, `repeat … as $item`, `skip`, `empty { }`).
        Kind::Repeat | Kind::Gap | Kind::Skip | Kind::Empty => &[],
    }
}

/// Is `key` a word of one of `kind`'s groups that `kind` takes no notice
/// of?
///
/// Needed because a word in a kind's row that nothing reads for that kind
/// builds clean and changes nothing. Left out here, it is a build error
/// on that kind and stays a word of the group's other kinds.
fn left_out(kind: Kind, key: PropKey) -> bool {
    match kind {
        // A press control folds its own text (`wrap=`); it never cuts it.
        Kind::Button | Kind::WindowButton | Kind::Check | Kind::Radio | Kind::Toggle => key == PropKey::ClipText,
        // Its words start at the left, its keys end at the right.
        Kind::MenuItem => matches!(key, PropKey::ClipText | PropKey::Wrap | PropKey::TextHalign | PropKey::TextValign),
        // Its words are those of the row picked, from its left edge, on one
        // line.
        Kind::DropDown => matches!(key, PropKey::Text | PropKey::ClipText | PropKey::Wrap | PropKey::TextHalign | PropKey::TextValign),
        // Where it is and whether it shows is gogo's.
        Kind::Menu => matches!(key, PropKey::Halign | PropKey::Valign | PropKey::Overlay | PropKey::Visibility | PropKey::SeatOf | PropKey::Margin | PropKey::MarginLeft | PropKey::MarginTop | PropKey::MarginRight | PropKey::MarginBottom),
        // An Input's text starts at its left edge: one line, or many that
        // fold at its width (`multiline=true`).
        Kind::Input => matches!(key, PropKey::Wrap | PropKey::ClipText | PropKey::TextHalign | PropKey::TextValign),
        // A List places its rows itself, and so do a Tabs and a Tree.
        Kind::ListItem | Kind::Tab | Kind::TreeItem => matches!(key, PropKey::Valign | PropKey::Aspect | PropKey::Overlay),
        // Its Dock says where a pane is, how large, and whether it shows. The
        // size words on a `Pane` line are its place's (`DockPane`).
        Kind::Pane => matches!(key, PropKey::Width | PropKey::Height | PropKey::Size | PropKey::MinWidth | PropKey::MinHeight | PropKey::MinSize | PropKey::MaxWidth | PropKey::MaxHeight | PropKey::Halign | PropKey::Valign | PropKey::Aspect | PropKey::Overlay | PropKey::Visibility | PropKey::SeatOf | PropKey::Margin | PropKey::MarginLeft | PropKey::MarginTop | PropKey::MarginRight | PropKey::MarginBottom),
        _ => false,
    }
}

/// Is `key` a word `kind` takes? Cell words (`span=`, `col_span=`) count as
/// legal on every box here — the compiler checks the PARENT for those.
pub fn legal(kind: Kind, key: PropKey) -> bool {
    if left_out(kind, key) {
        return false;
    }
    // Parametric keys can't sit in the const rows: a numbered stop word
    // is a Gradient's, whatever the number.
    if matches!(key, PropKey::StopColor(_) | PropKey::StopOffset(_)) {
        return kind == Kind::Gradient;
    }
    let row = kind_row(kind);
    if row.iter().any(|g| g.contains(&key)) {
        return true;
    }
    !row.is_empty() && (GRID_CELL.contains(&key) || TILES_CELL.contains(&key))
}

/// Is `key` a word that no node's line takes, though a kind's row holds
/// it?
///
/// Needed because `disabled_opacity` is kept on the View's defaults (the
/// top `theme { }` block writes it there, `Page::disabled_opacity` reads
/// it back) and is refused on every line: listed among a View's words,
/// the docs' table and a did-you-mean would offer a word that is then
/// refused.
fn theme_only(key: PropKey) -> bool {
    key == PropKey::DisabledOpacity
}

/// The words `kind` takes, in table order — the docs list and the
/// did-you-mean pool.
pub fn kind_words(kind: Kind) -> Vec<&'static str> {
    kind_row(kind).iter().flat_map(|g| g.iter()).filter(|k| !left_out(kind, **k) && !theme_only(**k)).map(|k| k.word()).collect()
}

/// The words `kind` takes that not every box takes: the short list an
/// error shows ("a Scroll's own words: allow, bars").
pub fn kind_own_words(kind: Kind) -> Vec<&'static str> {
    kind_row(kind).iter().flat_map(|g| g.iter()).filter(|k| !BOX.contains(k) && !left_out(kind, **k) && !theme_only(**k)).map(|k| k.word()).collect()
}

/// The one authored-color type — every color a `.gogo` file names, a
/// `when` writes or a draw command carries: the file's `#RRGGBBAA`.
/// STRAIGHT alpha, sRGB-encoded bytes, RGBA order — nothing in gogo
/// holds a premultiplied byte color (premultiplying happens in the
/// shader at output, and in `color::OklabPm`, its own type). The name
/// duplicates imaging's color_types spelling on purpose — same concept,
/// but gogo stays dependency-free (asset-store bound).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[allow(non_camel_case_types)]
pub struct Color_Straight_Srgb_4xU8_RGBA(pub [u8; 4]);

impl Color_Straight_Srgb_4xU8_RGBA {
    pub const TRANSPARENT: Color_Straight_Srgb_4xU8_RGBA = Color_Straight_Srgb_4xU8_RGBA([0, 0, 0, 0]);
    /// The opaque color of `0xRRGGBB` — how the palette tables spell bytes.
    pub const fn opaque(hex: u32) -> Color_Straight_Srgb_4xU8_RGBA {
        Color_Straight_Srgb_4xU8_RGBA([(hex >> 16) as u8, (hex >> 8) as u8, hex as u8, 0xFF])
    }
    pub fn with_opacity(self, opacity: f32) -> Color_Straight_Srgb_4xU8_RGBA {
        let mut c = self;
        c.0[3] = (opacity.clamp(0.0, 1.0) * 255.0).round() as u8;
        c
    }
    pub fn to_f32(self) -> [f32; 4] {
        [self.0[0] as f32 / 255.0, self.0[1] as f32 / 255.0, self.0[2] as f32 / 255.0, self.0[3] as f32 / 255.0]
    }
}

/// A property value after compile. Lists/calls point into `Page::values`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    VBool(bool),
    /// A plain number: an opacity, an angle, a scale, a control's value.
    /// Never a length (`VLen`).
    VNum(f32),
    /// A length, for a key that takes one (`PropKey::is_length`):
    /// `width=120` in a file, `Epx(120.0)` from code.
    ///
    /// Needed apart from `VNum` so a plain number, or a length of another
    /// unit, cannot be written where epx is read.
    VLen(Epx),
    VColor(Color_Straight_Srgb_4xU8_RGBA),
    /// Both halves of a variant-flipping color word (`surface`, `text`,
    /// … — `page::MODE_COLORS`): compile keeps the pair, `runtime::deref`
    /// picks the half the active variant reads.
    VColorPair { light: Color_Straight_Srgb_4xU8_RGBA, dark: Color_Straight_Srgb_4xU8_RGBA },
    /// The page's `accent`, as its file says it with the `dark` variant off
    /// and on. `is_faded`: written with an alpha of its own (`alpha(accent,
    /// 0.3)`), which is the alpha of both.
    ///
    /// Needed apart from `VColorPair` because code can pick another accent
    /// while the page runs (`Runtime::set_accent`): `runtime::deref` then
    /// gives that one, and a use that is faded keeps its alpha.
    VAccent { light: Color_Straight_Srgb_4xU8_RGBA, dark: Color_Straight_Srgb_4xU8_RGBA, is_faded: bool },
    /// A displayed string: `text` is the literal as the file wrote it (the
    /// English), `key` its translation key or `NO_KEY`. With a key, what
    /// shows is `Locale::text(key)` when the runtime has a locale, else the
    /// literal (`locale::display`). A code-set key (`Runtime::set_key`)
    /// carries `text: NO_STR` — its English lives in the build's `KEYS`.
    VText { text: StrId, key: KeyId },
    /// A displayed rich text (`Page::rich_texts`): letters in runs of
    /// formats. Written by code (`Runtime::set_rich`); a file writes none
    /// yet.
    ///
    /// Needed as a value of its own, not as a text, so a reader that
    /// shows letters in one format never meets one by mistake: a Label's
    /// layout and draw read both.
    VRich(RichId),
    /// An image (`source=`): the build-wide id of its path (`Images`).
    /// Its own kind, not text, so a path is never translated and a draw
    /// hands the renderer an index, not a string to hash. `NO_IMAGE` for
    /// `source=""`.
    VImage(ImageKey),
    /// `$name` — a theme value or widget param, resolved at theme time.
    /// `opacity` overrides the alpha when `Some` (`alpha($accent, 0.3)`).
    VRef { name: StrId, opacity: Option<f32> },
    /// A bare word: enum member, handler name, `fill`/`hug`, `natural`…
    VIdent(StrId),
    /// `220x110` for `size=` and `min_size=`: two lengths; a component
    /// is `None` when omitted (`220x`).
    VSize(Option<Epx>, Option<Epx>),
    /// `0.5x0.5` for a key whose pair is not lengths (`pivot=`, a
    /// gradient's `from=`/`to=`), and for a pair no key names yet (a
    /// theme's entry). Both numbers are there: a pair with one omitted
    /// (`220x`) is a `VSize`, the only kind that reads one.
    ///
    /// Needed with no `Option` inside: a second variant as big as
    /// `VSize` would grow every `Value` from 16 bytes to 20.
    VPair(f32, f32),
    /// `fill(2)` / `hug(2)` / `go(name)` / `play(name)` / `emit(name)`.
    VCall { name: StrId, args: (u32, u32) },
    /// `[a, b, c]` — a range in `Page::values`.
    VList(u32, u32),
    /// A gradient stop: color at a position (`None` = evenly spaced).
    VStop { color: Color_Straight_Srgb_4xU8_RGBA, pos: Option<f32> },
    /// `$item.<field>` inside a keyed repeat's template — the id is the
    /// field path after the binding (the empty string = the item itself).
    /// `Runtime::set_items` replaces it with the item's value on each
    /// clone, so no later pass ever meets one on a live node (GPAR108).
    VItem(StrId),
    /// What a `choice`'s change carries: the picked Radio's place among
    /// the choice's radios, from 0 in the order the file writes them
    /// (`Node::choice_place`). Never a property's value.
    ///
    /// Needed so a pick reaches code as the choice's typed enum
    /// (`PaintModeRowMode::Rainbow`, made by `PickName::from_place`)
    /// through the path a slider's number takes: no name is compared, and
    /// an engine makes the handler with no call of its own.
    VPick(u16),
    /// A word of its key's closed set (`halign=left`, `visibility=gone`):
    /// the word's place in `PropKey::closed_words`.
    ///
    /// Needed apart from `VIdent` because that one names a text of its
    /// page: a write from code has no page to put the word in. A file's
    /// line and a code write both store this, so a reader compares one
    /// form. Read it with `Value::word`.
    ///
    /// WARNING: the number means nothing without its key.
    VWord(u8),
    /// `fill` or `fill(n)` written from code for `width=`, `height=`
    /// or `size=`: a share of the room left, by weight.
    ///
    /// Needed apart from `VCall` because that one keeps its number in
    /// its page's values. A file's line still stores the word or the
    /// call; `Placement::write` is the one reader of both.
    VFill(f32),
    /// `hug` (weight 0) or `hug(n)` written from code, as `VFill`.
    VHug(f32),
}

impl Value {
    /// The number inside a `VNum`, if that's what this value is.
    pub fn as_num(self) -> Option<f32> {
        match self {
            Value::VNum(n) => Some(n),
            _ => None,
        }
    }

    /// The word this value holds for `key`: a word of the key's closed
    /// set (`VWord`), or a bare word of the page (`VIdent`: a theme's
    /// entry, a key with no closed set).
    ///
    /// Needed as the one read of a word, so a reader never matches one
    /// of the two forms and misses the other.
    #[inline]
    pub fn word(self, page: &Page, key: PropKey) -> Option<&str> {
        match self {
            Value::VWord(place) => key.closed_words().and_then(|words| words.get(place as usize).copied()),
            Value::VIdent(id) => Some(page.str(id)),
            _ => None,
        }
    }

    /// The length inside a `VLen`, if that's what this value is.
    pub fn as_len(self) -> Option<Epx> {
        match self {
            Value::VLen(length) => Some(length),
            _ => None,
        }
    }

    /// This value as `key` holds it: a plain number or pair becomes a
    /// length for a key that takes lengths; anything else stays.
    ///
    /// Needed for a value that was made with no key: a theme's entry
    /// (`theme { gap = 8 }`) names no property, so it is a plain number
    /// until a property reads it. A number written in a file for a
    /// length is epx: this is the ONE place that rule turns a plain
    /// number into a length.
    pub fn for_key(self, key: PropKey) -> Value {
        match self {
            Value::VNum(n) if key.is_length() => Value::VLen(Epx(n)),
            Value::VPair(w, h) if key.is_length_pair() => Value::VSize(Some(Epx(w)), Some(Epx(h))),
            _ => self,
        }
    }
}

impl From<Epx> for Value {
    fn from(length: Epx) -> Value {
        Value::VLen(length)
    }
}

impl From<f32> for Value {
    fn from(number: f32) -> Value {
        Value::VNum(number)
    }
}

impl From<bool> for Value {
    fn from(is_on: bool) -> Value {
        Value::VBool(is_on)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Prop {
    pub key: PropKey,
    pub value: Value,
}

/// A condition a `when` responds to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State {
    Held,
    Hovered,
    Focused,
    FocusWithin,
    Selected,
    StateDisabled,
    /// `when opened` on a `TreeItem`: the row is open (its Tree shows
    /// the rows that belong to it).
    Opened,
    /// `when leaf` on a `TreeItem`: the row does not open (`leaf=true`).
    Leaf,
    /// A `TreeItem` under a row that is not open: its Tree gives it no
    /// room. No file writes it: the build gives every `TreeItem` one
    /// `when` of it that writes `visibility=gone`, so a row is shown and
    /// taken away by the road every state's look goes.
    Folded,
    /// `when menu_opened`: the `Menu` written in the node is open for it.
    MenuOpened,
    Arrangement(ArrangementId),
    /// `screen.<orientation>` — `portrait` or `landscape` (the word).
    ScreenOrientation(StrId),
    /// `screen.<class>` — one of `SCREEN_CLASSES` (the word).
    ScreenClass(StrId),
    /// `when <arrangement> screen.<class|orientation>`: both must hold.
    ArrangementScreen(ArrangementId, StrId),
    /// `when screen.<orientation> screen.<class>`: both must hold.
    ScreenPair(StrId, StrId),
    /// A control's declared state (`state a, b` in its body), raised and
    /// cleared by the host through `Runtime::set_custom` — the control
    /// script's own vocabulary (GPAR116, the addon's declared_states).
    Custom(StrId),
    /// `when <name>` in the body of a `widget` that declares
    /// `arrangement <name>`: holds while that one instance is in the
    /// arrangement. The id is a place in
    /// `Page::widget_arrangement_names` (`BASE` = the instance with no
    /// arrangement on), and the `When`'s `of` is the instance's root, the
    /// node whose arrangement is read.
    WidgetArrangement(ArrangementId),
    /// `when <name> screen.<class|orientation>` in such a body: both must
    /// hold.
    WidgetArrangementScreen(ArrangementId, StrId),
}

/// The five screen classes a `when screen.<class>` may pose for — a CLOSED
/// set, so a file reads the same in every project; the host names the
/// live one (`Runtime::set_screen`), usually from gogo's own ruler
/// (`ScreenClass::from_view`, below); a host with its own policy can
/// classify itself and hand the result in instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenClass {
    PortraitSmall,
    PortraitMedium,
    PortraitLarge,
    LandscapeSmall,
    LotsOfSpace,
}

/// At or under this width (within `EPSILON`) an upright screen is
/// `portraitSmall`.
const SMALL_MAX_WIDTH_EPX: Epx = Epx(350.0);
/// Past this a dimension has room for a second pane of content: an
/// upright screen wider than this is `portraitLarge`, a sideways screen
/// TALLER than this has `lotsOfSpace`.
const MEDIUM_MAX_EPX: Epx = Epx(568.0);
const TABLET_MIN_WIDTH_EPX: Epx = Epx(620.0);
/// Soaks up float noise in view sizes (a 349.99-epx width is small).
const EPSILON: Epx = Epx(0.1);

impl ScreenClass {
    /// The word as written in a `when screen.<class>`.
    pub const fn word(self) -> &'static str {
        match self {
            ScreenClass::PortraitSmall => "portraitSmall",
            ScreenClass::PortraitMedium => "portraitMedium",
            ScreenClass::PortraitLarge => "portraitLarge",
            ScreenClass::LandscapeSmall => "landscapeSmall",
            ScreenClass::LotsOfSpace => "lotsOfSpace",
        }
    }

    /// The class a view size falls in — gogo's ruler, made for
    /// general-purpose apps. A sideways screen is graded by its HEIGHT
    /// (is there room under the content?), an upright one by its WIDTH.
    /// A host with its own policy can still classify itself and hand the
    /// result to `Runtime::set_screen`.
    pub fn from_view(view: SizeEpx) -> ScreenClass {
        if view.w > view.h {
            if view.h > MEDIUM_MAX_EPX - EPSILON {
                return ScreenClass::LotsOfSpace;
            }
            return ScreenClass::LandscapeSmall;
        }
        if view.w < SMALL_MAX_WIDTH_EPX + EPSILON {
            return ScreenClass::PortraitSmall;
        }
        if view.w < MEDIUM_MAX_EPX - EPSILON {
            return ScreenClass::PortraitMedium;
        }
        if view.w < TABLET_MIN_WIDTH_EPX - EPSILON {
            return ScreenClass::PortraitLarge;
        }
        ScreenClass::LotsOfSpace
    }
}

/// What `visibility=` says of a node: the word a file writes, as code
/// writes it (`Runtime::set_visibility`).
///
/// Needed so code names one of the three words with no string: a
/// misspelt word would compile and show the node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Visibility {
    /// Drawn, takes its room and its touch.
    Visible,
    /// Keeps its room in the layout; nothing of it is drawn and it
    /// takes no touch.
    SpaceOnly,
    /// No room, nothing drawn, no touch.
    Gone,
}

impl Visibility {
    /// The word a file writes: `space_only`.
    pub fn word(self) -> &'static str {
        match self {
            Visibility::Visible => "visible",
            Visibility::SpaceOnly => "space_only",
            Visibility::Gone => "gone",
        }
    }
}

/// The second, closed axis: which way the screen runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Portrait,
    Landscape,
}

impl Orientation {
    /// The word as written in a `when screen.<orientation>`.
    pub(crate) const fn word(self) -> &'static str {
        match self {
            Orientation::Portrait => "portrait",
            Orientation::Landscape => "landscape",
        }
    }

    /// Landscape = wider than tall; a square screen is portrait.
    pub fn from_view(view: SizeEpx) -> Orientation {
        if view.w > view.h { Orientation::Landscape } else { Orientation::Portrait }
    }
}

/// Every class word, for the compiler's `when screen.*` check (G0036) —
/// derived from `ScreenClass` so the enum stays the one source.
pub const SCREEN_CLASSES: &[&str] = &[
    ScreenClass::PortraitSmall.word(),
    ScreenClass::PortraitMedium.word(),
    ScreenClass::PortraitLarge.word(),
    ScreenClass::LandscapeSmall.word(),
    ScreenClass::LotsOfSpace.word(),
];
/// Every orientation word, same purpose, derived from `Orientation`.
pub const SCREEN_ORIENTATIONS: &[&str] = &[Orientation::Portrait.word(), Orientation::Landscape.word()];

impl State {
    /// The state as a file spells it: `hovered`, `screen.phone`, an
    /// arrangement's name.
    ///
    /// Needed by a build error that names a `when`, and by a tool that
    /// says which `when` a word of a box comes from.
    pub fn word(self, page: &Page) -> String {
        // A widget's arrangement as the file spells it; `base` for an
        // instance with none on.
        let widget_arrangement = |place: ArrangementId| -> &str {
            match page.widget_arrangement_names.get(place.index()) {
                Some(name) if *name != NO_STR => page.str(*name),
                _ => "base",
            }
        };
        let arrangement = |place: ArrangementId| -> &str { page.arrangements.get(place.index()).map_or("base", |name| page.str(*name)) };
        match self {
            State::Held => "held".to_string(),
            State::Hovered => "hovered".to_string(),
            State::Focused => "focused".to_string(),
            State::FocusWithin => "focus_within".to_string(),
            State::Selected => "selected".to_string(),
            State::StateDisabled => "disabled".to_string(),
            State::Opened => "opened".to_string(),
            State::Leaf => "leaf".to_string(),
            State::Folded => "folded".to_string(),
            State::MenuOpened => "menu_opened".to_string(),
            State::Arrangement(place) => arrangement(place).to_string(),
            State::ScreenOrientation(word) | State::ScreenClass(word) => format!("screen.{}", page.str(word)),
            State::ArrangementScreen(place, word) => format!("{} screen.{}", arrangement(place), page.str(word)),
            State::ScreenPair(first, second) => format!("screen.{} screen.{}", page.str(first), page.str(second)),
            State::Custom(name) => page.str(name).to_string(),
            State::WidgetArrangement(place) => widget_arrangement(place).to_string(),
            State::WidgetArrangementScreen(place, word) => format!("{} screen.{}", widget_arrangement(place), page.str(word)),
        }
    }

    /// True for an arrangement of one widget instance, alone or with a
    /// screen word (`WidgetArrangement`, `WidgetArrangementScreen`).
    pub fn is_widget_arrangement(self) -> bool {
        matches!(self, State::WidgetArrangement(_) | State::WidgetArrangementScreen(..))
    }

    /// Rank when several `when` blocks pose the same key. Placement poses
    /// rank by how many conditions must hold: a composed pair (two) beats
    /// any single (arrangement, screen class or orientation — all one).
    /// Equal rank → a node's own `when` beats one its style carries,
    /// between two styles the one worn later wins, and between a node's
    /// own two the later line in the file (CSS-style). The compiler stores
    /// each node's `when`s in that order. Above the poses the
    /// built-in input states stack: focus_within < focused < hovered <
    /// leaf < opened < selected < menu_opened < held < disabled. `Folded` is over them all:
    /// a row its Tree folded away shows whatever else it is.
    pub fn priority(self) -> u8 {
        match self {
            State::ScreenOrientation(_) | State::ScreenClass(_) | State::Arrangement(_) | State::WidgetArrangement(_) => 0,
            State::ArrangementScreen(..) | State::ScreenPair(..) | State::WidgetArrangementScreen(..) => 1,
            State::FocusWithin => 2,
            State::Focused => 3,
            State::Hovered => 4,
            State::Leaf => 5,
            State::Opened => 6,
            State::Selected => 7,
            State::MenuOpened => 8,
            State::Held => 9,
            // A control's own state implies held-plus-meaning, so it
            // beats `held` — but `disabled` beats everything, always: a
            // behavior can't out-rank the input blocker (the addon's
            // §5.3 law; declared states carry prio 100+, disabled 1000).
            State::Custom(_) => 10,
            State::StateDisabled => 11,
            State::Folded => 12,
        }
    }
}

/// `when <state> prop=...` on one node: the props range in `Page::props`.
/// `of` = the node whose state is watched (`NO_NODE` = this node); a
/// style's `when held face.background=…` lands on `face` watching the
/// Button. `line` = the `when` block's source line: between two nodes that
/// ask for one seat with `when`s of equal `State::priority`, the later
/// line holds it (`runtime::seat_claim_rank`). A node's own `when`s are
/// not ordered by it while the page runs: the compiler stores them in the
/// order they win.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct When {
    pub state: State,
    pub props: (u32, u32),
    pub of: NodeId,
    pub line: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// A handler name the app matches on.
    Named(StrId),
    Go(ArrangementId),
    ToggleArrangement(ArrangementId),
    /// `go(<name>)` written in the body of a `widget` that
    /// declares `arrangement <name>`: sets the arrangement of the
    /// instance the handler's node is in. The id is a place in
    /// `Page::widget_arrangement_names`; the place after a widget's last
    /// name stands for `go(base)`.
    GoInWidget(ArrangementId),
    /// `toggle(<name>)` in such a body.
    ToggleInWidget(ArrangementId),
    Play(StrId),
    Emit(StrId),
}

impl Action {
    /// The name the action carries as text (`Named`, `Emit`, `Play`), or
    /// `None`: for comparing two pages' actions by what the file says.
    pub fn name_in(self, page: &Page) -> Option<&str> {
        match self {
            Action::Named(id) | Action::Emit(id) | Action::Play(id) => Some(page.str(id)),
            _ => None,
        }
    }
}

/// `on:<event>=<action>`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OnHandler {
    pub event: StrId,
    pub action: Action,
    /// What the handler's variant carries, taken from the event: set when
    /// the line wires a widget's signal that has a value
    /// (`signal value_changed(f64)`), `NoValue` otherwise.
    pub value: HandlerValue,
}

/// The value a handler's variant carries (`Handler::OpacityChanged(f64)`),
/// from the event that raised it: a number from a slider's change, an
/// on/off from a check's.
///
/// Needed by the build, which writes the variant with its type and turns
/// the event's value into it. Nothing reads it while a page runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandlerValue {
    NoValue,
    ValueF64,
    ValueF32,
    ValueBool,
    /// The arrangement an `on:arrangement_settled=` event landed in, as
    /// the enum of the level the handler is on: a widget's
    /// `<Widget>Arrangement`, a page's `Arrangement`.
    ValueArrangement,
    /// The value of the signal a widget's code raises, of the type its
    /// `signal` line gives: kept on an instance's root, where its
    /// placement wires a signal of a widget with code.
    OfSignal,
    /// The link code wrote that an `on:run_activate=` press took
    /// (`LinkId`).
    ValueLink,
    /// The task an `on:task_toggle=` tap flipped (`TaskToggle`).
    ValueTask,
    /// The new place of a tab that was dragged (`on:reorder=`).
    ValuePlace,
    /// Where the pointer is that dragged a tab out of its strip, or a row
    /// out of its place (`on:drag_out=`).
    ValuePoint,
}

impl HandlerValue {
    /// The Rust type of the variant's value (`f64`), or `None`.
    pub fn rust_type(self) -> Option<&'static str> {
        match self {
            // An arrangement's type is its level's: the build names it.
            HandlerValue::NoValue | HandlerValue::OfSignal | HandlerValue::ValueArrangement => None,
            HandlerValue::ValueF64 => Some("f64"),
            HandlerValue::ValueF32 => Some("f32"),
            HandlerValue::ValueBool => Some("bool"),
            HandlerValue::ValueLink => Some("gogo_ui::LinkId"),
            HandlerValue::ValueTask => Some("gogo_ui::TaskToggle"),
            HandlerValue::ValuePlace => Some("usize"),
            HandlerValue::ValuePoint => Some("gogo_ui::PointEpx"),
        }
    }

    /// The value for a signal's written type (`f64`), `None` for a type
    /// an event never carries.
    pub fn of_type(ty: &str) -> Option<HandlerValue> {
        match ty {
            "f64" => Some(HandlerValue::ValueF64),
            "f32" => Some(HandlerValue::ValueF32),
            "bool" => Some(HandlerValue::ValueBool),
            _ => None,
        }
    }
}

/// One transition endpoint; `None` = `any`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transition {
    /// `NO_NODE` = a view-level (arrangement) rule.
    pub node: NodeId,
    pub from: Option<State>,
    pub to: Option<State>,
    pub duration: f32,
    pub easing: StrId,
    pub anim: StrId,
    /// The file line, for the one-writer guard's message.
    pub line: u32,
}

/// `transition commandBar.opacity duration=0.4, easing=expo_in_out` — a
/// property rule: any change of `node`'s standing `key` value (a code
/// write, a `when` response, a pose) slides there from the shown value.
/// One entry per property (`commandBar.{margin, opacity}` = five).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropTransition {
    pub node: NodeId,
    pub key: PropKey,
    pub duration: f32,
    /// `NO_STR` = linear.
    pub easing: StrId,
    /// The file line, for the one-timing-per-property message.
    pub line: u32,
}

/// One instance of a `widget` that declares arrangements
/// (`arrangement <name>` lines in its body): the instance's root and
/// where the widget's names sit in `Page::widget_arrangement_names`.
///
/// Needed so each instance is in one arrangement on its own: two
/// switches on one page flip one at a time. A page's own `arrangement`
/// is one for the whole page.
///
/// Every instance of one widget on a page names the same run. The place
/// after the run (`first + count`) holds no name: in an `Action` it
/// stands for `go(base)` of that widget.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetArrangements {
    /// The instance's root node.
    pub root: NodeId,
    /// Where the widget's first arrangement name is.
    pub first: u32,
    /// How many arrangements the widget declares.
    pub count: u32,
    /// The arrangement the instance is in when the page is made: the one
    /// its placement line names (`SmallColorPicker bar
    /// arrangement=upright`), as a place in
    /// `Page::widget_arrangement_names`, or `BASE`. A row a repeat makes
    /// starts where its template's line does.
    pub start: ArrangementId,
}

/// One instance of a `widget` that declares anims (`anim`
/// blocks beside its body): the instance's root and where its own copies
/// of those anims sit in `Page::widget_anim_names`.
///
/// Needed so code plays the anim of one instance by a typed name
/// (`Runtime::play_in`): each instance has its own copy of the widget's
/// anim, under its own name (`restoreSwitch/toastFade`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WidgetAnims {
    /// The instance's root node.
    pub root: NodeId,
    /// Where the instance's first anim is.
    pub first: u32,
    /// How many anims the widget declares.
    pub count: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThemeEntry {
    pub name: StrId,
    /// `NO_STR` = the defaults block.
    pub variant: StrId,
    pub value: Value,
}

/// `theme { Button background=... }` — a kind's default props. `variant`
/// gates the entry: NO_STR entries always apply, a named one only while
/// that variant is active (`theme fancy { font = b }` — GPAR88).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct KindDefault {
    pub kind: Kind,
    pub props: (u32, u32),
    pub variant: StrId,
}

/// One track of an `anim`, sequencing already solved at compile time:
/// `node.channel` goes `from` → `to` starting at `start` seconds (the
/// `and`/`then` chain folded in) over `duration` with `easing`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimTrack {
    pub anim: StrId,
    pub node: NodeId,
    /// `translate.x`, `scale`, `rotate`, `opacity`…
    pub channel: StrId,
    /// `None` = `to=` alone: start from the live value when the track
    /// starts. A motion channel's endpoints are `VNum`; a prop lane's
    /// (GP40 color/non-motion lanes) are whatever its key takes
    /// (`VColor`, `VNum`…).
    pub from: Option<Value>,
    pub to: Value,
    pub start: f32,
    pub duration: f32,
    pub easing: StrId,
    /// `from=current`: the live value is captured at PLAY start (and held
    /// through the track's delay), not when the track begins.
    pub current: bool,
    /// `autoreverse=true`: out and back, the return leg with the same easing.
    pub autoreverse: bool,
    /// `from=-100%` / `to=100%` on a `translate.x` / `translate.y` lane:
    /// the number is a fraction of the node's OWN laid-out box on that
    /// axis (its width for x, its height for y), resolved when the anim
    /// starts from the last `glide` — or, for a node with no box yet (hidden
    /// at play), at the next `glide`. Needed because a sheet that slides in
    /// by its own height, or two panes that push each other by the screen
    /// width, move by numbers no file can write (user, 2026-09-06).
    pub from_percent: bool,
    pub to_percent: bool,
    /// `from=`, `to=` and `offset=` written as a calculation that reads
    /// the item the step moves (`to=150 * $item.direction_from_tap.x`):
    /// worked out for each item when the anim starts, in place of `from`
    /// and `to`, and added to `start`. `Calc::NONE` where the line writes
    /// a number.
    pub from_calc: Calc,
    pub to_calc: Calc,
    pub start_calc: Calc,
}

impl AnimTrack {
    /// True when a number of the track is worked out for each item.
    #[inline]
    pub fn has_calc(&self) -> bool {
        self.from_calc.count + self.to_calc.count + self.start_calc.count > 0
    }
}

/// What a step's calculation reads of the item it moves: the word after
/// the name an `each` line gives the item (`$item.index`).
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ItemFact {
    /// The item's place in the block's `order=`, 0 for the first.
    Index,
    /// How many items move.
    Count,
    /// How far right and how far down the item's middle is from where
    /// the person pressed, as shares of the line between the two: the
    /// two make a length of 1. From the page's middle when nothing was
    /// pressed. Both 0 for an item right at that point.
    DirectionFromTapX,
    DirectionFromTapY,
    /// How long that line is, in epx.
    DistanceFromTap,
    /// Where the item's middle is on the page, 0 at the page's left or
    /// top edge and 1 at its right or bottom edge.
    X,
    Y,
    /// A number from 0 to 1, another one for each item and each play.
    Random,
}

impl ItemFact {
    /// Each fact's word, as a file writes it after `$item.`.
    pub const WORDS: [(&'static str, ItemFact); 8] = [
        ("index", ItemFact::Index),
        ("count", ItemFact::Count),
        ("direction_from_tap.x", ItemFact::DirectionFromTapX),
        ("direction_from_tap.y", ItemFact::DirectionFromTapY),
        ("distance_from_tap", ItemFact::DistanceFromTap),
        ("x", ItemFact::X),
        ("y", ItemFact::Y),
        ("random", ItemFact::Random),
    ];

    /// True for a fact the build knows: the others need the page laid
    /// out and the press.
    pub fn is_known_at_build(self) -> bool {
        matches!(self, ItemFact::Index | ItemFact::Count)
    }
}

/// Written by hand so the built page names the variant in full.
impl std::fmt::Debug for ItemFact {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let variant: &str = match self {
            ItemFact::Index => "Index",
            ItemFact::Count => "Count",
            ItemFact::DirectionFromTapX => "DirectionFromTapX",
            ItemFact::DirectionFromTapY => "DirectionFromTapY",
            ItemFact::DistanceFromTap => "DistanceFromTap",
            ItemFact::X => "X",
            ItemFact::Y => "Y",
            ItemFact::Random => "Random",
        };
        write!(f, "ItemFact::{variant}")
    }
}

/// An item's own numbers, for the calculations of the steps that move it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemFacts {
    pub index: f32,
    pub count: f32,
    pub direction_from_tap: [f32; 2],
    pub distance_from_tap: Epx,
    pub x: f32,
    pub y: f32,
    pub random: f32,
}

impl ItemFacts {
    /// The facts of the item at `place` of `count`, whose box is `item`
    /// on a page whose box is `page`. `pressed_at`: where the person
    /// pressed, in the page's space; the page's middle when None.
    /// `seed`: another number each play, for `random`.
    pub fn of(place: usize, count: usize, item: RectEpx, page: RectEpx, pressed_at: Option<PointEpx>, seed: u32) -> ItemFacts {
        let middle: PointEpx = item.center();
        let from: PointEpx = pressed_at.unwrap_or(page.center());
        let (across, down): (f32, f32) = ((middle.x - from.x).0, (middle.y - from.y).0);
        let distance: f32 = across.hypot(down);
        let direction_from_tap: [f32; 2] = if distance < 1.0 { [0.0, 0.0] } else { [across / distance, down / distance] };
        let share = |at: Epx, start: Epx, length: Epx| -> f32 { if length > Epx::ZERO { (at - start) / length } else { 0.0 } };
        // Xorshift on the play's seed and the item's place: any number
        // will do, as long as it differs from item to item.
        let mut state: u32 = (seed.wrapping_mul(0x9E37_79B9) ^ (place as u32).wrapping_mul(0x85EB_CA6B)) | 1;
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        ItemFacts { index: place as f32, count: count as f32, direction_from_tap, distance_from_tap: Epx(distance), x: share(middle.x, page.x, page.w), y: share(middle.y, page.y, page.h), random: (state >> 8) as f32 / (1u32 << 24) as f32 }
    }

    /// The facts the build knows of the wearer at `place` of `count` in
    /// an `each` of an `anim`.
    pub fn at_build(place: usize, count: usize) -> ItemFacts {
        ItemFacts { index: place as f32, count: count as f32, direction_from_tap: [0.0, 0.0], distance_from_tap: Epx::ZERO, x: 0.0, y: 0.0, random: 0.0 }
    }

    fn get(&self, fact: ItemFact) -> f32 {
        match fact {
            ItemFact::Index => self.index,
            ItemFact::Count => self.count,
            ItemFact::DirectionFromTapX => self.direction_from_tap[0],
            ItemFact::DirectionFromTapY => self.direction_from_tap[1],
            ItemFact::DistanceFromTap => self.distance_from_tap.0,
            ItemFact::X => self.x,
            ItemFact::Y => self.y,
            ItemFact::Random => self.random,
        }
    }
}

/// One step of a calculation, in the order a stack works it out:
/// `150 * $item.index + 4` is 150, the index, multiply, 4, add.
#[derive(Clone, Copy, PartialEq)]
pub enum CalcStep {
    Number(f32),
    Fact(ItemFact),
    Add,
    Subtract,
    Multiply,
    Divide,
    Negate,
}

/// Written by hand so the built page names the variant in full.
impl std::fmt::Debug for CalcStep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CalcStep::Number(number) => write!(f, "CalcStep::Number({number:?})"),
            CalcStep::Fact(fact) => write!(f, "CalcStep::Fact({fact:?})"),
            CalcStep::Add => write!(f, "CalcStep::Add"),
            CalcStep::Subtract => write!(f, "CalcStep::Subtract"),
            CalcStep::Multiply => write!(f, "CalcStep::Multiply"),
            CalcStep::Divide => write!(f, "CalcStep::Divide"),
            CalcStep::Negate => write!(f, "CalcStep::Negate"),
        }
    }
}

/// How many numbers a calculation may hold at once while it is worked
/// out: `1 + (2 + (3 + …))` holds one more for each parenthesis.
pub const CALC_STACK: usize = 16;

/// What `steps` come to for an item with `facts`. Zero for a division
/// by zero, and for steps no calculation makes.
pub fn work_out(steps: &[CalcStep], facts: &ItemFacts) -> f32 {
    let mut stack: [f32; CALC_STACK] = [0.0; CALC_STACK];
    let mut held: usize = 0;
    for step in steps {
        match step {
            CalcStep::Number(_) | CalcStep::Fact(_) => {
                if held == CALC_STACK {
                    return 0.0;
                }
                stack[held] = match step {
                    CalcStep::Number(number) => *number,
                    CalcStep::Fact(fact) => facts.get(*fact),
                    _ => 0.0,
                };
                held += 1;
            }
            CalcStep::Negate if held >= 1 => stack[held - 1] = -stack[held - 1],
            CalcStep::Add | CalcStep::Subtract | CalcStep::Multiply | CalcStep::Divide if held >= 2 => {
                let (left, right): (f32, f32) = (stack[held - 2], stack[held - 1]);
                held -= 1;
                stack[held - 1] = match step {
                    CalcStep::Add => left + right,
                    CalcStep::Subtract => left - right,
                    CalcStep::Multiply => left * right,
                    _ => left / right,
                };
            }
            _ => return 0.0,
        }
    }
    if held == 1 && stack[0].is_finite() { stack[0] } else { 0.0 }
}

/// Where a calculation's steps are in `Page::calc_steps`. `NONE`: the
/// line writes a number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Calc {
    pub first: u16,
    pub count: u16,
}

impl Calc {
    pub const NONE: Calc = Calc { first: 0, count: 0 };
}

/// An `anim` header: how the whole chain plays.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnimHead {
    pub anim: StrId,
    /// `repeat=forever`.
    pub repeat: bool,
    /// `speed=` (1 = as written).
    pub speed: f32,
}

/// One of the four moments a `page_transition` has a slot for.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PageSlot {
    /// Page comes onto screen because the person opened it.
    ForwardEnter,
    /// Page leaves screen because another page opened over it.
    ForwardExit,
    /// Page comes back onto screen because the page over it closed.
    BackEnter,
    /// Page leaves screen because the person pressed Back on it.
    BackExit,
}

impl PageSlot {
    /// All four, in the order `PageTransition::slots` holds them.
    pub const ALL: [PageSlot; 4] = [PageSlot::ForwardEnter, PageSlot::ForwardExit, PageSlot::BackEnter, PageSlot::BackExit];

    /// Slot's keyword in a `page_transition` block.
    pub const fn word(self) -> &'static str {
        match self {
            PageSlot::ForwardEnter => "forward_enter",
            PageSlot::ForwardExit => "forward_exit",
            PageSlot::BackEnter => "back_enter",
            PageSlot::BackExit => "back_exit",
        }
    }

    /// Slot a keyword of a `page_transition` block names.
    pub fn from_word(word: &str) -> Option<PageSlot> {
        PageSlot::ALL.into_iter().find(|slot| slot.word() == word)
    }

    /// True for the two slots a page leaves screen with.
    pub const fn is_exit(self) -> bool {
        matches!(self, PageSlot::ForwardExit | PageSlot::BackExit)
    }

    /// Slot's place in `PageTransition::slots`.
    pub const fn index(self) -> usize {
        self as usize
    }
}

/// Written with its type, as a built page's code needs it.
impl std::fmt::Debug for PageSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let variant: &str = match self {
            PageSlot::ForwardEnter => "ForwardEnter",
            PageSlot::ForwardExit => "ForwardExit",
            PageSlot::BackEnter => "BackEnter",
            PageSlot::BackExit => "BackExit",
        };
        write!(f, "PageSlot::{variant}")
    }
}

/// `order=` of a `page_transition`: which `page_item` starts first.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ItemOrder {
    /// As the file lists them.
    File,
    TopDown,
    BottomUp,
    LeftRight,
    RightLeft,
    /// From top left to bottom right.
    Diagonal,
    /// Nearest to the place the person pressed first. `TopDown` for a
    /// page opened with no press.
    FromTap,
    Random,
}

impl ItemOrder {
    /// Each order with its word after `order=`.
    pub const WORDS: [(&'static str, ItemOrder); 8] = [("file", ItemOrder::File), ("top_down", ItemOrder::TopDown), ("bottom_up", ItemOrder::BottomUp), ("left_right", ItemOrder::LeftRight), ("right_left", ItemOrder::RightLeft), ("diagonal", ItemOrder::Diagonal), ("from_tap", ItemOrder::FromTap), ("random", ItemOrder::Random)];

    /// Order a word after `order=` names.
    pub fn from_word(word: &str) -> Option<ItemOrder> {
        ItemOrder::WORDS.iter().find(|(known, _)| *known == word).map(|(_, order)| *order)
    }
}

/// Written with its type, as a built page's code needs it.
impl std::fmt::Debug for ItemOrder {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let variant: &str = match self {
            ItemOrder::File => "File",
            ItemOrder::TopDown => "TopDown",
            ItemOrder::BottomUp => "BottomUp",
            ItemOrder::LeftRight => "LeftRight",
            ItemOrder::RightLeft => "RightLeft",
            ItemOrder::Diagonal => "Diagonal",
            ItemOrder::FromTap => "FromTap",
            ItemOrder::Random => "Random",
        };
        write!(f, "ItemOrder::{variant}")
    }
}

impl Page {
    /// Each `page_shared_as=` label a box of this page carries, once,
    /// into `labels`.
    ///
    /// Needed by host that pairs two pages: the labels both carry are
    /// the items that may fly from one to the other.
    pub fn page_shared_labels(&self, labels: &mut Vec<StrId>) {
        labels.clear();
        for node in self.node_ids() {
            if let Some(Value::VIdent(label)) = self.prop(node, PropKey::PageSharedAs)
                && !labels.contains(&label)
            {
                labels.push(label);
            }
        }
    }
}

/// `each page_shared_item { fly … }` of a slot: when the flight starts
/// in the slot, how long it takes, and its curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SharedFly {
    /// Name the flight plays under (`Runtime::is_playing_id`): no anim
    /// of the page has it.
    pub anim: StrId,
    pub start: f32,
    pub duration: f32,
    /// `NO_STR` = linear.
    pub easing: StrId,
}

/// How a slot's `each page_strip` cuts the page: `columns=8` into
/// `order=` as a block's line or an `each` line writes it: an order,
/// taken from its other end when the line says `reversed(<order>)`.
///
/// Needed for a page that leaves the way it came: on Back the last item
/// of the way forward starts first. `reversed` turns any order round, so
/// no order needs a second word for its other end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemsOrder {
    pub by: ItemOrder,
    /// `reversed(…)`: the last item in `by` starts first. For
    /// `ItemOrder::FromTap` that is the farthest from the press.
    pub is_reversed: bool,
}

impl ItemsOrder {
    /// As the file lists the items: what a block with no `order=` has.
    pub const FILE: ItemsOrder = ItemsOrder { by: ItemOrder::File, is_reversed: false };
}

/// strips side by side, `rows=6` into strips one under another. One of
/// the two is written, and the other is 0. Both 0: the slot has no
/// `each page_strip`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PageStrips {
    pub columns: u8,
    pub rows: u8,
}

impl PageStrips {
    /// A slot with no `each page_strip`.
    pub const NONE: PageStrips = PageStrips { columns: 0, rows: 0 };
    /// The most strips a slot cuts a page into.
    pub const MOST: u8 = 32;

    pub fn is_none(self) -> bool {
        self.columns == 0 && self.rows == 0
    }

    /// How many strips there are.
    pub fn count(self) -> usize {
        usize::from(self.columns.max(self.rows))
    }

    /// The box of strip `at` of a page whose box is `page`: the first
    /// is the leftmost column, or the top row.
    pub fn rect(self, page: RectEpx, at: usize) -> RectEpx {
        let (at, count): (f32, f32) = (at as f32, self.count().max(1) as f32);
        if self.columns > 0 {
            RectEpx { x: page.x + page.w * (at / count), y: page.y, w: page.w / count, h: page.h }
        } else {
            RectEpx { x: page.x, y: page.y + page.h * (at / count), w: page.w, h: page.h / count }
        }
    }
}

/// One slot of a `page_transition`, as compiled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageSlotPlan {
    /// Anim of slot's bare steps, which move the whole page: tracks on
    /// the page's root in `Page::anims`. `NO_STR`: slot has none.
    pub page_anim: StrId,
    /// Anim of slot's `each page_item` body, or of its `each page_strip`
    /// body when `strips` says so. `NO_STR`: slot has none.
    ///
    /// Its tracks are in `Page::anims` on the page's root, which stands
    /// in for an item: which boxes are items, and in what order, is
    /// known when the slot plays (`Runtime::play_page_slot`).
    pub item_anim: StrId,
    /// `each page_strip columns=` or `rows=`: `item_anim` moves strips of
    /// a picture of the page, not its boxes. `PageStrips::NONE`: it
    /// moves the boxes marked `page_item=true`.
    pub strips: PageStrips,
    /// `order=` on the slot's `each page_item` or `each page_strip`
    /// line. `None`: the block's own (`PageTransition::order`).
    pub order: Option<ItemsOrder>,
    /// Seconds between one item's start and the next one's.
    pub stagger_by: f32,
    /// `each page_shared_item { fly … }`, when slot has one.
    pub fly: Option<SharedFly>,
    /// `wait_for_completion=true` on an exit slot: the other page's
    /// enter starts when this slot ends.
    pub must_complete_first: bool,
}

impl PageSlotPlan {
    /// Slot that moves nothing: `forward_exit { }`.
    pub const EMPTY: PageSlotPlan = PageSlotPlan { page_anim: NO_STR, item_anim: NO_STR, strips: PageStrips::NONE, order: None, stagger_by: 0.0, fly: None, must_complete_first: false };

    /// True for a slot that moves nothing.
    pub fn is_empty(&self) -> bool {
        self.page_anim == NO_STR && self.item_anim == NO_STR && self.fly.is_none()
    }
}

/// The point the items of a `page_transition` turn about in 3D
/// (`rotate.x`, `rotate.y`).
#[derive(Clone, Copy, Default, PartialEq)]
pub enum ItemPivot {
    /// Each item's own `pivot=`.
    #[default]
    Own,
    /// `pivot_page=`: one point of the page's box for every item, each
    /// side 0 to 1. The page then turns as one piece.
    OfPage(f32, f32),
    /// `pivot_item=`: that point of each item's own box, each side 0 to
    /// 1, whatever the box's `pivot=` says. Each item then turns as a
    /// piece of its own.
    OfItem(f32, f32),
}

/// Written with its type, as a built page's code needs it.
impl std::fmt::Debug for ItemPivot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ItemPivot::Own => write!(f, "ItemPivot::Own"),
            ItemPivot::OfPage(x, y) => write!(f, "ItemPivot::OfPage({x:?}, {y:?})"),
            ItemPivot::OfItem(x, y) => write!(f, "ItemPivot::OfItem({x:?}, {y:?})"),
        }
    }
}

/// A `page_transition` block: how a page comes onto screen and leaves
/// it, forward and back.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageTransition {
    pub name: StrId,
    /// `order=` on the block's line: the order of the items of each
    /// slot whose `each` line writes none (`PageSlotPlan::order`).
    pub order: ItemsOrder,
    /// `stagger_max_total=`: the latest the last item may start, in
    /// seconds after the first.
    pub stagger_max_total: Option<f32>,
    /// `pivot_page=` or `pivot_item=`: the point its items turn about.
    pub item_pivot: ItemPivot,
    /// `every_other_item=mirrored`: of the items in the order `order`
    /// says, the second, the fourth and so on play each slot as its
    /// mirror image left to right. A step that moves an item to the
    /// right moves these to the left, a turn goes the other way, and the
    /// point of `item_pivot` is as far from the right edge as it is from
    /// the left for the others.
    pub is_every_other_item_mirrored: bool,
    /// `field_of_view=`: how wide the camera sees a box that a slot turns
    /// in 3D, in degrees. 57 with no word, Windows Phone's. A smaller
    /// number is a camera farther away and a flatter turn.
    pub field_of_view_deg: f32,
    /// `pivot_depth=`: how far behind the page the point of `item_pivot`
    /// is, in widths of the page. 0 with no word: on the page. At 0.5
    /// with `pivot_page=0.5x0.5` a page turns as a face of a cube.
    pub pivot_depth: f32,
    /// `back_side=hidden`: an item the camera sees from behind is not
    /// drawn. False with no word: it is drawn as a mirror image.
    pub is_back_side_hidden: bool,
    /// `pressed_item=last`: in the two exit slots, the item the person
    /// pressed starts after every other one.
    pub is_pressed_item_last: bool,
    /// By `PageSlot::index`.
    pub slots: [PageSlotPlan; 4],
}

impl PageTransition {
    /// What `field_of_view=` takes, in degrees.
    pub const FIELD_OF_VIEW_DEG: std::ops::RangeInclusive<f32> = 1.0..=170.0;

    pub fn slot(&self, slot: PageSlot) -> &PageSlotPlan {
        &self.slots[slot.index()]
    }
}

/// One past the last id `Page::clone_subtree` copies for a node — the
/// arena's placement mark, a number only this module can read. The
/// arena is children-first (a parent's children together, then their
/// own bodies), so for most nodes `id+1..` up to this mark also holds
/// later siblings and their bodies: a range test stood in for a subtree
/// walk four times (todo-bugs.md B37). A newtype with a private value
/// keeps every reader outside this file on the walks (`Page::descendants`,
/// `is_under`, `Resolved::tree`); the emitted page literal builds it
/// through `new`, the one public door, which yields nothing back.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct SubtreeEnd(u32);

impl SubtreeEnd {
    /// For the emitted page literal (the build writes what the compiler
    /// placed); code has no reason to call it.
    #[doc(hidden)]
    pub const fn new(raw: u32) -> SubtreeEnd {
        SubtreeEnd(raw)
    }

    /// The place in `Page::nodes` one past the last node of the subtree.
    pub(crate) fn index(self) -> usize {
        self.0 as usize
    }
}

/// Prints as the constructor call: the emitted page literal (`emit.rs`)
/// is `Debug` output.
impl std::fmt::Debug for SubtreeEnd {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "SubtreeEnd::new({})", self.0)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Node {
    pub kind: Kind,
    /// The type word for `Custom`.
    pub type_name: StrId,
    pub name: StrId,
    /// The widget this node is an instance ROOT of (`SliderPhone` for
    /// `SliderPhone sliderSize { … }`), `NO_STR` for every other node.
    /// Needed so the page build can emit one `<Widget>Names` struct per
    /// widget and a typed entry per instance (`NAMES.slider_size.track`)
    /// — a widget code-behind takes the struct instead of finding body
    /// nodes by string path.
    pub widget: StrId,
    pub parent: NodeId,
    /// Direct children: first index and count (contiguous). On a page a hot
    /// reload gave other nodes, a place in its list of children
    /// (`crate::reshape`): read through `Page::children`.
    pub children: (u32, u32),
    /// One past the last id `Page::clone_subtree` copies for this node
    /// (`SubtreeEnd`: readable in this module only). Its two users are the
    /// compiler's placement (`finish_subtree`) and the clone, whose
    /// template the compiler places so that the range IS its subtree.
    /// Everything else walks `descendants` / `is_under`, or the resolve's
    /// placed tree (`Resolved::tree`).
    pub subtree_end: SubtreeEnd,
    pub placement: Placement,
    pub props: (u32, u32),
    pub whens: (u32, u32),
    pub handlers: (u32, u32),
    /// `gap` value: fixed epx, or weight when `gap_fill`.
    pub gap: f32,
    pub gap_fill: bool,
    /// A slot region's `automatic=` coupling.
    pub auto: Auto,
    /// State bits the file switches on at build (`selected=true`,
    /// `disabled=true`, a `choice`'s `value=`): `runtime::SELECTED` /
    /// `runtime::DISABLED`. The Runtime starts every node from these.
    pub initial_states: u16,
    /// A Radio's `choice` group (index into `Page::choices`); `NO_CHOICE` = none.
    /// Two bytes, beside `choice_place`: a node is as big as before a
    /// Radio had a place.
    pub choice: u16,
    /// A Radio's place among its choice's radios, from 0 in the order the
    /// file writes them; 0 on every other node. A repeat's row copies it
    /// with the node.
    ///
    /// Needed so a pick reports `Value::VPick(place)`, the variant of the
    /// choice's enum, in a repeat's row as on the template.
    pub choice_place: u16,
    /// A `Radio` of a `DropDown`: a line of its list (`crate::drop_down`),
    /// drawn and pressed as a `MenuItem` is.
    pub is_drop_row: bool,
    /// Keyboard-reachable (GP26), baked at compile: a press surface,
    /// Slider or Input, or a control root whose contract declares
    /// `state_builtin focused`; `keyboard_target=off` opts out.
    /// Disabled/hidden are runtime facts, checked at traversal.
    pub focusable: bool,
    /// What the file writes of `bold=` and `italic=` on this box that
    /// shows text, baked at compile: `Node::TEXT_STYLED`,
    /// `Node::BOLD_ROOM`, `Node::ITALIC_ROOM`. 0 on a box that writes
    /// neither. A `Run` keeps the two room marks alone. A repeat's row
    /// copies it with the node.
    ///
    /// Needed so a box that writes neither pays nothing for them: its
    /// font is read with no look at the two words.
    pub text_styles: u8,
    /// Whether the file writes a touch margin for this box
    /// (`touch_margin=` or a side's word): on its line, in its style,
    /// in one of its `when`s. Baked at compile (`mark_touch_margins`).
    ///
    /// Needed so the walk that finds the box under a pointer reads the
    /// five words of the few boxes that write one, not of every box.
    pub has_touch_margin: bool,
    pub line: u32,
}

impl Node {
    /// The file writes `bold=` or `italic=` on the box, or may: its font
    /// key is read with the two words (`Resolved::font`).
    pub const TEXT_STYLED: u8 = 1;
    /// A `when` of the box writes `bold=`: the box keeps the room of
    /// its text in bold and not in bold, whichever shows.
    pub const BOLD_ROOM: u8 = 2;
    /// As `BOLD_ROOM`, for `italic=`.
    pub const ITALIC_ROOM: u8 = 4;

    /// The kind whose line in a `theme { }` holds for this box: its own, and
    /// `MenuItem` for a row of a `DropDown`.
    ///
    /// Needed so `theme { Menu … MenuItem … }` says how every list over a
    /// page looks, and a page's `Radio` line says nothing about those rows,
    /// which show no round mark.
    pub fn themed_kind(&self) -> Kind {
        if self.is_drop_row { Kind::MenuItem } else { self.kind }
    }

    /// Whether this is a line of a list over the page that a press or Enter
    /// picks: a `MenuItem`, or a row of a `DropDown`.
    pub fn is_menu_line(&self) -> bool {
        self.is_drop_row || self.kind == Kind::MenuItem
    }
}

/// A font key of a page with its three styled keys (`styled_key`):
/// bold, italic, both. All four are texts of the page.
///
/// Needed because a draw names a font by a text of the page, and a box
/// turns bold while the page cannot be written (`Resolved::font`): the
/// styled keys are there before any frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FontStyles {
    pub font: StrId,
    /// Bold, italic, bold and italic.
    pub styled: [StrId; 3],
    /// The keys of the font in a look, with another look's line ends
    /// (`font_style::lines_key`), in the order of `LINES_LOOKS`. On a
    /// page where no `when` writes `bold=` or `italic=` each is the
    /// styled key alone: no box there takes another look's lines.
    pub lines: [StrId; 5],
}

/// Two looks of a `font_family`, and the key a wrapped text is drawn in that
/// shows in the one and ends its lines as the other does
/// (`font_style::lines_key_in`). All are texts of the page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FamilyLines {
    /// The font key the text shows in: a file of the family, with the style
    /// the text engine draws (`Page::styled_font`).
    pub shown: StrId,
    /// The font key whose line ends it takes.
    pub lines: StrId,
    pub key: StrId,
}

/// One row of a `font_family { … }` block: a font file, and the weight
/// and slant of its letters.
///
/// Needed so a page names a family once (`$body = font_family { … }`)
/// and each box says only how heavy its letters are (`font_weight=`):
/// `Page::font_look` picks the file.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct FontFamilyRow {
    /// The key the family's `$name` holds: what a `font=` that names
    /// the family resolves to. No text engine holds a face under it.
    pub family: StrId,
    pub weight: crate::font_style::FontWeight,
    pub is_italic: bool,
    /// The row's font file, a font key as any `font="…"`.
    pub file: StrId,
}

/// Written as a built page's code needs it. The weight's type is named
/// from the crate's top: beside the names of this module a built page
/// has every `PropKey` by its bare name, `FontWeight` among them.
impl std::fmt::Debug for FontFamilyRow {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "FontFamilyRow {{ family: {:?}, weight: gogo_ui::FontWeight({}), is_italic: {}, file: {:?} }}", self.family, self.weight.0, self.is_italic, self.file)
    }
}

/// A look a text is drawn in, and the look whose line ends it takes: each
/// (bold, italic). The five pairs `Page::lines_look` can answer, in the
/// order `FontStyles::lines` keeps their keys.
pub const LINES_LOOKS: [((bool, bool), (bool, bool)); 5] = [((false, false), (true, false)), ((false, true), (true, true)), ((false, true), (false, false)), ((true, true), (true, false)), ((false, true), (true, false))];

pub const NO_CHOICE: u16 = u16::MAX;

/// A keyed `repeat` (the `by`-form, no `max=`): where its rows come
/// from and how an item's key is read. Needed because the rows exist
/// only at runtime — `Runtime::set_items` clones `template` per item
/// and reconciles by key (the shipped gogo_repeat.gd path).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RepeatInfo {
    pub node: NodeId,
    /// The item binding's name (`item`, or `as $brush`).
    pub binding: StrId,
    /// `by $item.<field>` — the key field; `NO_STR` = the item IS its
    /// key (`by $item`).
    pub by: StrId,
    /// The hidden template subtree's root (one root; a clone per slot).
    pub template: NodeId,
    /// `capacity=` — the row reservation the first growth jumps to.
    /// Never a ceiling: rows grow past it (a max that refused would
    /// truncate a user's data on screen; user design 2026-08-31).
    pub capacity: u32,
    /// `by` present: rows come from `set_items` (reconciled by key);
    /// else counted — `set_count` + `set_text` drive the slots.
    pub keyed: bool,
    /// The template's `$item.<field>` sites in `Page::bind_sites`
    /// (first, count) — recorded once so a reused slot can be re-bound
    /// in place with no `VItem` marker left on it.
    pub sites: (u32, u32),
    /// The bodies a row holds, one a type of row (`Page::row_types`:
    /// first, count). None for a row that writes its own body and for a
    /// List with no `for_type=` and no height of a template's.
    pub types: (u32, u32),
    /// The item's field that says which type a row is
    /// (`type=$item.type`); `NO_STR` when the row's line reads none.
    pub type_by: StrId,
    /// How tall each row is with no height of its type's
    /// (`row_height=` on the List or the Tree); 0 = nothing written.
    pub row_height: Epx,
    /// Every row's height is written, so the List makes rows only for
    /// the items in view (`Runtime`'s `RowWindow`).
    pub is_windowed: bool,
}

/// One body of a repeat's row: a `template` of its List, for one type of
/// row or for the types the others leave.
///
/// Needed so a row shows the body its item's type asks for, and so its
/// height is known with no row made.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowTypeInfo {
    /// The word `for_type=` says; `NO_STR` = every other type.
    pub name: StrId,
    /// The body's root, as an offset from the row's root.
    pub body: u32,
    /// How tall a row of this type is; 0 = nothing written.
    pub height: Epx,
}

/// One `$item.<field>` site inside a repeat template, template-relative
/// (so it addresses any slot by delta): which node (offset from the
/// template root), which prop (offset in that node's range — clones
/// share the range), and the field it binds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BindSite {
    pub node_off: u32,
    pub prop_off: u32,
    pub field: StrId,
    /// The body the site is in, its place among the repeat's `types`;
    /// `BindSite::ROW` = the row's own line, or a row with one body.
    /// Needed so an item is written only into the body its type shows.
    pub of_type: u32,
}

impl BindSite {
    /// `of_type` of a site every item writes.
    pub const ROW: u32 = u32::MAX;
}

/// A `choice { Radio … }` group: the one-of-N set every Radio inside
/// belongs to, and what its pick reports (`on:change=`, or the choice's
/// own name as the handler).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChoiceGroup {
    /// The name as the file writes it (`mode`); `NO_STR` for a choice
    /// with none. A page-level choice with no `on:change=` reports to the
    /// handler of this name.
    pub name: StrId,
    /// The full name, as a node's is (`paintModeRow/mode`,
    /// `rows/item/mode`); `NO_STR` for a choice with no name.
    ///
    /// Needed so the build finds a choice under the widget or the row
    /// that holds it, as it finds a node: its entry in `<Widget>Names`
    /// and its enum `<Widget><Choice>`.
    pub path: StrId,
    /// The name of the level the choice sits in, as its nodes' names
    /// start (`rows/item` in a repeat's row, `paintModeRow` in a widget's
    /// body); `NO_STR` at a page's own level. Every choice has one, named
    /// or not.
    ///
    /// Needed so each row a repeat makes gets its own copy of a choice
    /// the row holds (`Runtime`'s row cloning): a pick in one row then
    /// turns off no other row's radio. A choice around the repeat keeps
    /// every row's radios in it. A row's copy keeps the template's names.
    pub scope: StrId,
    pub action: Option<Action>,
    /// The change reaches a handler that carries the pick as the choice's
    /// enum: the page's, or one of a widget's code. False for a change
    /// that raises a widget's signal (`emit(…)`), which carries what the
    /// signal line says, and for none.
    pub reports_pick: bool,
}

impl Node {
    /// A fresh node of `kind` from source `line`, every other field at
    /// rest — the compiler's starting point.
    pub const fn fresh(kind: Kind, line: u32) -> Node {
        Node { kind, line, ..Node::EMPTY }
    }

    pub const EMPTY: Node = Node {
        kind: Kind::Layers,
        type_name: NO_STR,
        name: NO_STR,
        widget: NO_STR,
        parent: NO_NODE,
        children: (0, 0),
        subtree_end: SubtreeEnd(0),
        placement: Placement::DEFAULT,
        props: (0, 0),
        whens: (0, 0),
        handlers: (0, 0),
        gap: 0.0,
        gap_fill: false,
        auto: Auto::NoAuto,
        initial_states: 0,
        choice: NO_CHOICE,
        choice_place: 0,
        is_drop_row: false,
        focusable: false,
        text_styles: 0,
        has_touch_margin: false,
        line: 0,
    };
}

/// The color words every `.gogo` can use bare (`color=red`), the one
/// table for every renderer: CSS-named, readable on white and black. A
/// theme block overrides a word for the file (`theme { red = #E51400 }`).
pub const PALETTE: &[(&str, u32)] = &[
    ("black", 0x000000),
    ("white", 0xFFFFFF),
    ("red", 0xFF6347),     // tomato
    ("orange", 0xF4A460),  // sandy brown
    ("yellow", 0xDAA520),  // goldenrod
    ("green", 0x3CB371),   // medium sea green
    ("teal", 0x5F9EA0),    // cadet blue
    ("blue", 0x6495ED),    // cornflower
    ("indigo", 0x6A5ACD),  // slate blue
    ("purple", 0x9370DB),  // medium purple
    ("pink", 0xDB7093),    // pale violet red
    ("brown", 0xBC8F8F),   // rosy brown
    ("smoke", 0xF5F4F0),   // warm off-white
    ("silver", 0xDCDCDC),  // gainsboro
    ("gray", 0x708090),    // slate gray
    ("charcoal", 0x2F4F4F), // dark slate
];

/// Words that name a palette word: `accent` follows `blue` (remap one and
/// the other follows).
pub const PALETTE_ALIASES: &[(&str, &str)] = &[
    ("accent", "blue"),
    ("on_accent", "white"),
    ("danger", "red"),
    ("warning", "yellow"),
    ("success", "green"),
    ("info", "teal"),
];

/// Colors that follow the theme variant named `dark` (the well-known
/// name — any other variant reads the light half, the addon's rule).
/// Literal colors and the plain palette words never flip. `text_muted`'s
/// light half is `gray`'s bytes (GPAR111, user 2026-08-31).
pub const MODE_COLORS: &[(&str, u32, u32)] = &[
    ("surface", 0xFBFAF7, 0x1E1F22),
    ("panel", 0xFFFFFF, 0x27282C),
    ("border", 0xE4E2DC, 0x3A3B40),
    ("text", 0x2E3338, 0xE8E6E1),
    ("text_muted", 0x708090, 0x9AA3AD),
];

/// A palette word's color, aliases followed (`None` = not a palette word).
pub fn palette_color(word: &str) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
    let word = PALETTE_ALIASES.iter().find(|(a, _)| *a == word).map_or(word, |(_, of)| *of);
    PALETTE.iter().find(|(w, _)| *w == word).map(|(_, hex)| Color_Straight_Srgb_4xU8_RGBA([(hex >> 16) as u8, (hex >> 8) as u8, *hex as u8, 0xFF]))
}

/// Property words the compiler accepts and no pass reads, each with the
/// reason. Needed because a key that parses and reaches nobody is a
/// silent drop (`selected=`, `disabled=` and a `choice`'s `value=` were
/// dropped for a round, 2026-08-30): the `every_prop_key_is_read` test
/// fails on any key that is neither read by layout/draw/runtime/input/anim
/// nor listed here.
pub const UNREAD_BY_DESIGN: &[(PropKey, &str)] = &[
    (PropKey::Loading, "host-read: `loading=lazy` asks the host to decode that image off the frame, starting at its first draw; it draws empty until the pixels land"),
    (PropKey::Release, "read at compile into the build's `RELEASE_UNUSED` list (`Images::release_lines`); the host frees those pictures when no live page names them"),
    (PropKey::TouchTarget, "accepted: `touch_target=off` silences the 44-epx finger-target lint; the lint is not built here yet (GP41), and hit testing always uses the node's own rect"),
    (PropKey::Automatic, "read at compile into `Node.auto`, not as a prop"),
    (PropKey::SeatOf, "read at resolve through `Resolved.seat`, not as a prop"),
    (PropKey::Areas, "read at compile: `Compiler::grid_areas` expands it into `row { }` structure before the node builds"),
    (PropKey::PageFile, "read at build: `emit` types the box's name by the file (`ChildPageBox`) and wires that page's signals; the engine sets the child page"),
    (PropKey::OpenPagesInside, "engine-read: only the engine opens pages; TurboDot reads it at each `Nav::go` (`program/open_inside.rs`)"),
    (PropKey::Action, "host-read: gogo knows no window; the program that shows the page does it when the WindowButton says `activate` (`Page::window_action`)"),
    (PropKey::ShowUnderSystemTitleBarMacosLinux, "host-read: only the program that shows the page knows who draws its window's title bar (`Page::is_title_bar_shown_under_system`)"),
];

/// The build-time shape: the same pools as `&'static` slices.
pub struct StaticPage {
    pub nodes: &'static [Node],
    pub strings: &'static [&'static str],
    pub props: &'static [Prop],
    pub values: &'static [Value],
    pub whens: &'static [When],
    pub handlers: &'static [OnHandler],
    pub theme: &'static [ThemeEntry],
    pub kind_defaults: &'static [KindDefault],
    pub arrangements: &'static [StrId],
    /// See `Page::widget_arrangement_names`.
    pub widget_arrangement_names: &'static [StrId],
    /// See `Page::widget_arrangements`.
    pub widget_arrangements: &'static [WidgetArrangements],
    /// See `Page::widget_anim_names`.
    pub widget_anim_names: &'static [StrId],
    /// See `Page::widget_anims`.
    pub widget_anims: &'static [WidgetAnims],
    pub transitions: &'static [Transition],
    pub prop_transitions: &'static [PropTransition],
    pub anims: &'static [AnimTrack],
    /// See `Page::calc_steps`.
    pub calc_steps: &'static [CalcStep],
    pub anim_heads: &'static [AnimHead],
    /// See `Page::page_transitions`.
    pub page_transitions: &'static [PageTransition],
    pub choices: &'static [ChoiceGroup],
    pub repeats: &'static [RepeatInfo],
    pub row_types: &'static [RowTypeInfo],
    pub bind_sites: &'static [BindSite],
    /// Control instance roots and the states their `state` lines declare
    /// — the `Runtime::set_custom` gate (GPAR116).
    pub custom_states: &'static [(NodeId, StrId)],
    /// Control instance roots and the key groups their contract's
    /// `keys` line claims (GP26) — `KEYS_*` bits. A focused instance
    /// takes a claimed key as a `Key` event for its code-behind;
    /// traversal never sees it.
    pub key_claims: &'static [(NodeId, u8)],
    /// Every `Popup` of the file, in the file's order.
    pub popups: &'static [NodeId],
    /// See `Page::menus`.
    pub menus: &'static [MenuInfo],
    /// See `Page::toolbar_mores`.
    pub toolbar_mores: &'static [ToolbarMore],
    /// See `Page::drop_downs`.
    pub drop_downs: &'static [DropDownInfo],
    /// See `Page::box_labels`.
    pub box_labels: &'static [NodeId],
    /// See `Page::splitters`.
    pub splitters: &'static [SplitBar],
    /// See `Page::text_templates`.
    pub text_templates: &'static [TextTemplate],
    /// See `Page::document_texts`.
    pub document_texts: &'static [DocumentText],
    /// See `Page::docks`.
    pub docks: &'static [DockPlan],
    pub dock_parts: &'static [DockPart],
    pub dock_panes: &'static [DockPane],
    /// See `Page::dock_bar_words`.
    pub dock_bar_words: &'static [DockBarWord],
    /// See `Page::has_backdrop`.
    pub has_backdrop: bool,
    /// See `Page::backdrop_in`.
    pub backdrop_in: Option<NodeId>,
    /// See `Page::backdrop_page`.
    pub backdrop_page: StrId,
    pub drivers: &'static [AutoDriver],
    /// See `Behavior` (GP52/GP53).
    pub behaviors: &'static [Behavior],
    pub value_follows: &'static [ValueFollow],
    /// See `Page::sentences`.
    pub sentences: &'static [Sentence],
    /// See `Page::sentence_runs`.
    pub sentence_runs: &'static [(StrId, NodeId)],
    /// See `Page::sentence_values`.
    pub sentence_values: &'static [(StrId, Value)],
    /// See `Page::style_formats`.
    pub style_formats: &'static [StyleFormat],
    /// See `Page::style_format_words`.
    pub style_format_words: &'static [(PropKey, Value)],
    /// See `Page::text_themes`.
    pub text_themes: &'static [TextThemeDef],
    /// See `Page::task_templates`.
    pub task_templates: &'static [NodeId],
    /// See `Page::task_tail`.
    pub task_tail: StaticTaskTail,
    /// See `Page::font_styles`.
    pub font_styles: &'static [FontStyles],
    /// See `Page::font_family_rows`.
    pub font_family_rows: &'static [FontFamilyRow],
    /// See `Page::has_touch_margin`.
    pub has_touch_margin: bool,
    /// See `Page::title_bar`.
    pub title_bar: Option<NodeId>,
    /// `None`: the nodes are numbered in the file's order.
    pub reshaped: Option<&'static StaticReshaped>,
    /// The build's atlas slices (`SLICES`, one table every page points
    /// at), so a slice id set by code draws on any page.
    pub slices: &'static [ImageSlice],
}

#[derive(Clone, Debug, Default)]
pub struct Page {
    pub nodes: Vec<Node>,
    /// Every string of the page, by `StrId`. A string of a built page is
    /// borrowed from the build's own text; a string the page gains while
    /// it runs (`intern`, `Runtime::set_text`) and every string of a page
    /// compiled at run time is owned.
    ///
    /// Needed so a page start allocates nothing for its strings: a page
    /// holds hundreds, and a copy of each would be an allocation of its
    /// own.
    pub strings: Vec<std::borrow::Cow<'static, str>>,
    pub props: Vec<Prop>,
    pub values: Vec<Value>,
    pub whens: Vec<When>,
    pub handlers: Vec<OnHandler>,
    pub theme: Vec<ThemeEntry>,
    pub kind_defaults: Vec<KindDefault>,
    pub arrangements: Vec<StrId>,
    /// The arrangement names the page's widgets and controls declare:
    /// one run per widget, in the order its body declares them, then one
    /// place with no name (`NO_STR`). A `State::WidgetArrangement` holds
    /// a place in here.
    pub widget_arrangement_names: Vec<StrId>,
    /// Every instance whose widget declares arrangements, lowest root
    /// first; the rows cloned since come after, in the same order.
    ///
    /// Empty on a page with no such widget, which then pays nothing for
    /// the feature: no table at start, no compare in a frame.
    pub widget_arrangements: Vec<WidgetArrangements>,
    /// The anims of the page's widget instances: one run per
    /// instance, in the order the widget's body declares them. A place
    /// holds the name of that instance's copy (`restoreSwitch/toastFade`),
    /// which `Runtime::play_id` takes.
    ///
    /// `NO_STR` in a place: after a hot reload, an anim the build knew
    /// and the file no longer declares.
    pub widget_anim_names: Vec<StrId>,
    /// Every instance whose widget declares anims, lowest root first;
    /// the rows a `repeat` cloned since come after, in the same order.
    ///
    /// Empty on a page with no such widget.
    pub widget_anims: Vec<WidgetAnims>,
    pub transitions: Vec<Transition>,
    pub prop_transitions: Vec<PropTransition>,
    pub anims: Vec<AnimTrack>,
    /// The steps of every calculation an anim's tracks are worked out by
    /// for each item (`AnimTrack::to_calc`), one after another. Empty on
    /// a page none of whose steps reads an item's own numbers.
    pub calc_steps: Vec<CalcStep>,
    pub anim_heads: Vec<AnimHead>,
    /// Every `page_transition` block the page's file and the files it
    /// `uses` hold. The root's `page_transition=` names the one the page
    /// plays (`Runtime::page_transition`).
    pub page_transitions: Vec<PageTransition>,
    pub choices: Vec<ChoiceGroup>,
    pub repeats: Vec<RepeatInfo>,
    /// The bodies of the rows of `repeats` (`RepeatInfo::types`).
    pub row_types: Vec<RowTypeInfo>,
    pub bind_sites: Vec<BindSite>,
    /// See `StaticPage::custom_states`.
    pub custom_states: Vec<(NodeId, StrId)>,
    /// See `StaticPage::key_claims`.
    pub key_claims: Vec<(NodeId, u8)>,
    /// Every `Popup` of the page, in the file's order, then those of
    /// rows cloned since. A Toolbar's list comes before what its tools open.
    ///
    /// Needed as a list so a page with no Popup pays one length check
    /// where a frame seats them (`crate::popup`), and no walk of its
    /// nodes.
    pub popups: Vec<NodeId>,
    /// Every `Menu` of the file (`crate::menu`). A Menu in a `repeat`'s row
    /// is one Menu for all its rows.
    pub menus: Vec<MenuInfo>,
    /// Every `Toolbar overflow=more`, in the file's order, with the boxes
    /// the build made for it (`crate::toolbar`).
    ///
    /// Needed as a list so a page with no such Toolbar pays one length
    /// check where a frame reads the cuts, and no walk of its nodes.
    pub toolbar_mores: Vec<ToolbarMore>,
    /// Each `DropDown` of the file with the boxes the build made for its
    /// list (`crate::drop_down`), and those of the rows a `repeat` made.
    pub drop_downs: Vec<DropDownInfo>,
    /// Every Label that holds a child that is no `Run`, in the order the
    /// compiler placed them, then those of rows cloned since.
    ///
    /// Needed as a list so a page with no such Label pays one length
    /// check a resolve, where a child no box of its Label's text places
    /// is made `gone` (`RichText::push_box`), and no walk of its nodes.
    pub box_labels: Vec<NodeId>,
    /// Every `Splitter` with the two panes it sits between, in the file's
    /// order, then those of rows cloned since.
    ///
    /// Needed as a list so a page with no Splitter pays one length check
    /// where a stack is split and where a pointer lands, and so a pane
    /// finds its bar with no walk of the page.
    pub splitters: Vec<SplitBar>,
    /// Every `template` of the page's Documents, in the file's order: what
    /// shows over each of a text's blocks of code, and in place of its bullets
    /// (`crate::text_template`).
    pub text_templates: Vec<TextTemplate>,
    /// The text of each Document whose line has one (`text=`), by the
    /// Documents' numbers.
    pub document_texts: Vec<DocumentText>,
    /// Every `Dock`, in the file's order: the layout its file writes, and
    /// the pools of boxes it makes the person's from (`crate::dock`).
    pub docks: Vec<DockPlan>,
    /// The boxes of each Dock's `layout` block (`DockPlan::parts`), a box
    /// before what it holds.
    pub dock_parts: Vec<DockPart>,
    /// The `Pane` lines of each Dock, in the order the file writes them
    /// (`DockPart::panes`).
    pub dock_panes: Vec<DockPane>,
    /// What each `Pane` line gives each `$param` of its Dock's
    /// `template TitleBar`, a line's words together. Empty for a page
    /// whose Docks write no such template.
    pub dock_bar_words: Vec<DockBarWord>,
    /// For each `Tabs` and `Dock` that is the whole body of a widget: its
    /// node's name, which is the widget's copy's (`frame`), and the one its
    /// own line gives (`work`).
    ///
    /// Needed by the build alone, to name the enum of its tabs and its field
    /// in the widget's names. Empty on a page the build wrote.
    pub tabs_roots: Vec<(StrId, StrId)>,
    /// True when file says `backdrop` in its `page` block: page is drawn
    /// on the program's backdrop page (a painting, a game's world).
    ///
    /// Needed by the host program: it draws the backdrop under this
    /// page and no page between. gogo itself draws nothing for it.
    pub has_backdrop: bool,
    /// Box the file's `backdrop in=<box>` line names: the backdrop page
    /// shows in that box's rectangle, not in the whole window. `None`:
    /// bare `backdrop`, or no such line.
    ///
    /// Needed by the host program: it lays the backdrop page out in the
    /// box's rectangle, as this page's layout has it each frame. gogo
    /// itself only checks the name.
    pub backdrop_in: Option<NodeId>,
    /// File the `backdrop` line's `page=` names (`"board_page.gogo"`):
    /// the page whose signals that line's `on:<signal>=` words wire, on
    /// the root. `NO_STR`: the line wires none.
    ///
    /// Needed by the build: the page's `Handler` gets the signals of
    /// that file's `Signal` enum (`HandlerName::from_backdrop_signal`).
    pub backdrop_page: StrId,
    pub drivers: Vec<AutoDriver>,
    /// See `Behavior` (GP52/GP53).
    pub behaviors: Vec<Behavior>,
    pub value_follows: Vec<ValueFollow>,
    /// See `StaticPage::slices`. Borrowed from the build (no copy per
    /// page); owned only by a standalone compile.
    pub slices: std::borrow::Cow<'static, [ImageSlice]>,
    /// How many of `nodes` the FILE declared: the first so many. The rest
    /// are list rows the runtime added (`clone_subtree`). 0 on a page put
    /// together by hand, where every node counts as the file's
    /// (`file_node_count`).
    pub file_nodes: u32,
    /// Which file the page follows in a hot reload (`reload::Reloader`).
    pub follows: crate::reload::Follows,
    /// What a page keeps whose file gained, lost or moved nodes while the
    /// page runs (`crate::reshape`); `None` on every other page, whose nodes
    /// are numbered in the file's order.
    #[cfg(feature = "hot-reload")]
    pub(crate) reshaped: Option<Box<crate::reshape::Reshaped>>,
    /// The accent code picked (`Runtime::set_accent`), in place of the file's.
    /// `None` on a page as built.
    pub(crate) accent: Option<Color_Straight_Srgb_4xU8_RGBA>,
    /// The draw commands code wrote for the page's `Surface
    /// draw=commands` nodes, one list per Surface that has some
    /// (`Page::surface_commands`). Empty on a page as built.
    pub(crate) surface_lists: Vec<crate::surface::SurfaceList>,
    /// What each Document code wrote a text on shows (`crate::document`),
    /// one view per such Document. Empty on a page as built.
    pub(crate) documents: Vec<crate::document::DocumentView>,
    /// Where the letters of each Input of many lines are, as the last frame
    /// laid it out (`crate::field`). Empty on a page as built.
    pub(crate) fields: Vec<crate::field::FieldView>,
    /// The page's rich texts, by `RichId`: first one for each of the
    /// page's sentences (`Sentence::rich`, empty until the running program
    /// builds it), then a node's own that code wrote (`Runtime::set_rich`).
    pub rich_texts: Vec<crate::rich::RichText>,
    /// Every Label's `text=rich"…"`, in the order the file writes them:
    /// sentence `n` is built into rich text `n`.
    pub sentences: Vec<Sentence>,
    /// The `Run` each sentence's `[words](name)` names, by name
    /// (`Sentence::runs`).
    pub sentence_runs: Vec<(StrId, NodeId)>,
    /// The value each sentence's `{$name}` shows, by name: a widget's
    /// parameter as the instance gave it, or a page value
    /// (`Value::VRef`) code may write (`Sentence::values`).
    pub sentence_values: Vec<(StrId, Value)>,
    /// Each style that gives text a format, by name, for
    /// `Runtime::style_format`. Borrowed from the build's page: opening a
    /// page copies nothing.
    pub style_formats: std::borrow::Cow<'static, [StyleFormat]>,
    /// The text words of `style_formats` (`StyleFormat::words`), and the
    /// words of each part of `text_themes` (`TextThemeDef::parts`).
    pub style_format_words: std::borrow::Cow<'static, [(PropKey, Value)]>,
    /// The file's text themes (`text_theme Reader { … }`), by name, each
    /// with the words of those it starts from merged in. Borrowed from the
    /// build's page.
    pub text_themes: std::borrow::Cow<'static, [TextThemeDef]>,
    /// The hidden Checks a text's tasks are cloned from: gogo's first,
    /// then one for each style a text theme's `task` line names
    /// (`TextThemeDef::task_template`). Nodes of the page in no node's
    /// children: they never show. Empty until a text first holds a task
    /// (`attach_task_tail`), and in a build with no Markdown.
    pub task_templates: Vec<NodeId>,
    /// The hidden Checks as the build made them, out of `nodes` until a
    /// text first holds a task.
    pub task_tail: TaskTail,
    /// Each font key the page names, with its styled keys
    /// (`FontStyles`): the keys its file writes, the empty key (the text
    /// engine's first font), and each key code writes (`note_font`).
    /// Borrowed from the build's page until code writes a new key.
    pub font_styles: std::borrow::Cow<'static, [FontStyles]>,
    /// The rows of each `font_family { … }` the file writes. Empty on a
    /// page with none: `font_look` then answers at once.
    pub font_family_rows: std::borrow::Cow<'static, [FontFamilyRow]>,
    /// The keys of a wrapped text in a family that ends its lines as a bolder
    /// look does; `None` until the page's first frame (`note_family_lines`).
    pub family_lines: Option<Vec<FamilyLines>>,
    /// Whether the file writes a touch margin anywhere
    /// (`Node::has_touch_margin` on some box). Baked at compile.
    ///
    /// Needed so a page with none finds the box under a pointer by the
    /// walk it always had: one test of this, and no word read.
    pub has_touch_margin: bool,
    /// The page's `TitleBar`: the row that is its window's title bar.
    /// `None` on a page that writes none. Baked at compile
    /// (`list_title_bar`).
    ///
    /// Needed by the program that shows the page: it asks at the page's
    /// make whether the window keeps the title bar its system draws, and a
    /// search of every node there would cost each page.
    pub title_bar: Option<NodeId>,
}

/// The hidden Checks a text's tasks (`- [ ]`) are cloned from, as the
/// build made them, kept out of `Page::nodes`.
///
/// Needed so a page that never shows a task pays nothing for them: a
/// node in `Page::nodes` is walked every frame, shown or not. The run
/// puts them into the page when a text first holds a task
/// (`Page::attach_task_tail`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TaskTail {
    /// The id the first of `nodes` had in the build: the count of the
    /// page's other nodes.
    pub first: u32,
    /// The Checks, with the ids of the build in them.
    pub nodes: std::borrow::Cow<'static, [Node]>,
    /// The templates among `nodes`, by their ids in the build, in the
    /// order of `Page::task_templates`.
    pub templates: std::borrow::Cow<'static, [NodeId]>,
    /// The `transition` lines of their styles (`Page::transitions`).
    pub transitions: std::borrow::Cow<'static, [Transition]>,
    /// See `Page::prop_transitions`.
    pub prop_transitions: std::borrow::Cow<'static, [PropTransition]>,
}

/// `TaskTail` in a built page.
#[derive(Clone, Copy, Debug)]
pub struct StaticTaskTail {
    pub first: u32,
    pub nodes: &'static [Node],
    pub templates: &'static [NodeId],
    pub transitions: &'static [Transition],
    pub prop_transitions: &'static [PropTransition],
}

impl StaticTaskTail {
    /// No hidden Check: a build with no Markdown.
    pub const NONE: StaticTaskTail = StaticTaskTail { first: 0, nodes: &[], templates: &[], transitions: &[], prop_transitions: &[] };
}

/// What a built page keeps whose nodes are not numbered in the file's order
/// (`crate::kept_numbers`): a build for a program that runs gives each node the
/// number it had.
#[derive(Clone, Copy, Debug)]
pub struct StaticReshaped {
    /// The children of every node, one run a node: `Node::children` is a place
    /// in here.
    pub children: &'static [NodeId],
    /// Every number in the file's order, then the free ones.
    pub order: &'static [NodeId],
    /// The nodes with a name that the file had once: number, kind and name.
    pub gone: &'static [(NodeId, Kind, &'static str)],
}

/// A part of a rich text that a text theme gives a look: the words of a
/// heading, of code, of a link, of a quote; a block of code's plate, a
/// quote's bar, a rule, a list, a picture; and the text itself, the words
/// on the text theme's own line (`spacing=`).
///
/// Needed as one list: the build checks a text theme's lines against it,
/// and the running program reads each part's words by its place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextPart {
    H1,
    H2,
    H3,
    H4,
    H5,
    H6,
    Code,
    Link,
    Quote,
    CodeBlock,
    QuoteBar,
    Rule,
    List,
    Picture,
    Table,
    Task,
    Text,
}

impl TextPart {
    /// Every part, in the order of `TextThemeDef::parts`.
    pub const ALL: [TextPart; 17] = [TextPart::H1, TextPart::H2, TextPart::H3, TextPart::H4, TextPart::H5, TextPart::H6, TextPart::Code, TextPart::Link, TextPart::Quote, TextPart::CodeBlock, TextPart::QuoteBar, TextPart::Rule, TextPart::List, TextPart::Picture, TextPart::Table, TextPart::Task, TextPart::Text];

    /// How many parts there are.
    pub const COUNT: usize = TextPart::ALL.len();

    /// The six headings, by level.
    pub const HEADINGS: [TextPart; 6] = [TextPart::H1, TextPart::H2, TextPart::H3, TextPart::H4, TextPart::H5, TextPart::H6];

    /// The word a text theme's line starts with (`h2`, `code_block`); the
    /// text itself has no line of its own.
    pub fn word(self) -> &'static str {
        match self {
            TextPart::H1 => "h1",
            TextPart::H2 => "h2",
            TextPart::H3 => "h3",
            TextPart::H4 => "h4",
            TextPart::H5 => "h5",
            TextPart::H6 => "h6",
            TextPart::Code => "code",
            TextPart::Link => "link",
            TextPart::Quote => "quote",
            TextPart::CodeBlock => "code_block",
            TextPart::QuoteBar => "quote_bar",
            TextPart::Rule => "rule",
            TextPart::List => "list",
            TextPart::Picture => "picture",
            TextPart::Table => "table",
            TextPart::Task => "task",
            TextPart::Text => "",
        }
    }

    /// The part a text theme's line names; `None` for a word that names
    /// none.
    pub fn from_word(word: &str) -> Option<TextPart> {
        TextPart::ALL.into_iter().find(|part| *part != TextPart::Text && part.word() == word)
    }

    /// The words the part takes. A heading's, code's, a link's and a
    /// quote's are a `Run`'s text words.
    pub fn words(self) -> &'static [PropKey] {
        match self {
            TextPart::H1 | TextPart::H2 | TextPart::H3 | TextPart::H4 | TextPart::H5 | TextPart::H6 | TextPart::Code | TextPart::Link | TextPart::Quote => &[PropKey::Font, PropKey::FontSize, PropKey::FontColor, PropKey::Background, PropKey::FontWeight, PropKey::Italic, PropKey::Underline],
            TextPart::CodeBlock => &[PropKey::Background, PropKey::CornerRadius, PropKey::Padding, PropKey::FontSize],
            TextPart::QuoteBar => &[PropKey::Color, PropKey::Width],
            TextPart::Rule => &[PropKey::Color, PropKey::Height],
            TextPart::List => &[PropKey::Indent, PropKey::Bullet],
            TextPart::Picture => &[PropKey::MaxWidth, PropKey::MaxHeight, PropKey::CornerRadius, PropKey::Halign],
            TextPart::Table => &[PropKey::BorderColor, PropKey::HeaderBackground, PropKey::Padding],
            TextPart::Task => &[PropKey::Size],
            TextPart::Text => &[PropKey::Spacing],
        }
    }
}

/// A text theme of the page's file (`text_theme Reader { h2 font_size=22
/// }`): the looks it gives each part of a rich text, the words of those it
/// starts from (`text_theme Night .Reader`) merged in by the build.
///
/// Needed so the looks of Markdown's parts, and of the same parts in a
/// file's `rich"…"` text, are written once for an app: `theme {
/// text_theme = Reader }` gives them to every Label and Document.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TextThemeDef {
    pub name: StrId,
    /// Each part's words, in the order of `TextPart::ALL`:
    /// `Page::style_format_words[first..first + count]`.
    pub parts: [(u32, u32); TextPart::COUNT],
    /// The Check its tasks' Checks are cloned from, as its place in
    /// `Page::task_templates`: the one its `task` line's style gives,
    /// else gogo's (0). `u32::MAX` in a build with no Markdown.
    pub task_template: u32,
}

impl TextThemeDef {
    /// The words of `part`, as the build wrote them, `$tokens` and all.
    pub fn words<'a>(&self, page: &'a Page, part: TextPart) -> &'a [(PropKey, Value)] {
        let (first, count): (u32, u32) = self.parts[part as usize];
        &page.style_format_words[first as usize..(first + count) as usize]
    }
}

/// A style's text words (`font`, `font_size`, `font_color`,
/// `background`, `bold`, `italic`, `underline`), kept for code that
/// writes a rich text (`Runtime::style_format`).
///
/// Needed so code gives its words the formats a `.gogo` theme names: a
/// theme that recolors links recolors the links code writes.
///
/// Only a style with no `for=` and at least one text word is kept; its
/// `when` blocks are not.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct StyleFormat {
    pub name: StrId,
    /// Its words, `Page::style_format_words[words.0..words.0 + words.1]`.
    pub words: (u32, u32),
}

/// A Label's `text=rich"…"`: the sentence as written and what its names
/// stand for. The running program builds it, in the shown language, into
/// the page's rich text `rich` (`Runtime::frame_retained`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sentence {
    pub label: NodeId,
    /// The sentence as written, its marks and escapes in it: the English
    /// one, and what a translation of it is checked against
    /// (`crate::sentence::check_translation`).
    pub english: StrId,
    /// Its translation key; `NO_KEY` when it stays English.
    pub key: KeyId,
    pub rich: RichId,
    /// Its `Run`s, `Page::sentence_runs[runs.0..runs.0 + runs.1]`.
    pub runs: (u32, u32),
    /// Its values, `Page::sentence_values[values.0..values.0 + values.1]`.
    pub values: (u32, u32),
    /// Read by Markdown's reader (`sentence::is_markdown_text`): it has a
    /// heading, a list, two paragraphs or another of Markdown's marks a
    /// sentence's reader does not read. Its translations are read the same
    /// way.
    pub is_markdown: bool,
}

/// The claimable key GROUPS of a widget's `keys` line (GP26) —
/// semantic groups, never raw key names, so a future remap or gamepad
/// layer leaves the claims standing. Tab has no bit: it is the way OFF
/// a control (the shipped router's law), never claimable.
pub const KEYS_ARROWS: u8 = 1;
pub const KEYS_HOME_END: u8 = 2;
pub const KEYS_ENTER: u8 = 4;
pub const KEYS_SPACE: u8 = 8;

/// The walk `Page::descendants` runs: down to the first declared child,
/// else across to the next declared sibling (`Page::child_after`), else up
/// by the declared parent until a sibling is found or the root is reached.
pub struct Descendants<'a> {
    page: &'a Page,
    root: NodeId,
    cur: NodeId,
}

impl Iterator for Descendants<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<NodeId> {
        let c = self.cur;
        if c == NO_NODE {
            return None;
        }
        let mut succ: NodeId = self.page.first_child(c);
        let mut n = c;
        while succ == NO_NODE && n != self.root {
            let p = self.page.nodes[n].parent;
            if p == NO_NODE {
                break;
            }
            succ = self.page.child_after(p, n);
            if succ == NO_NODE {
                n = p;
            }
        }
        self.cur = succ;
        Some(c)
    }
}

/// The nodes `Page::clone_subtree` made: one contiguous run of ids,
/// the root first, then the copied body in the template's order. The
/// arena's only range that IS a subtree — the runtime seats a fresh row
/// through it (renames, drivers, per-row anims) instead of an ancestor's
/// index range, which is not one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Cloned {
    pub root: NodeId,
    end: NodeId,
}

impl Cloned {
    /// Every cloned id, the root first.
    pub fn ids(&self) -> impl DoubleEndedIterator<Item = NodeId> + ExactSizeIterator + Clone {
        NodeId::range(self.root, self.end)
    }

    pub fn contains(&self, id: NodeId) -> bool {
        id >= self.root && id < self.end
    }
}

impl Page {
    /// The `keys` claim on an instance root — 0 when nothing claims.
    #[inline]
    pub fn key_claim(&self, node: impl NodeName) -> u8 {
        self.key_claim_by_id(node.node())
    }

    /// What `key_claim` does, by the id of the node.
    fn key_claim_by_id(&self, node: NodeId) -> u8 {
        self.key_claims.iter().find(|(n, _)| *n == node).map(|(_, m)| *m).unwrap_or(0)
    }

    pub fn from_static(s: &StaticPage) -> Page {
        Page {
            nodes: s.nodes.to_vec(),
            strings: s.strings.iter().map(|x| std::borrow::Cow::Borrowed(*x)).collect(),
            props: s.props.to_vec(),
            values: s.values.to_vec(),
            whens: s.whens.to_vec(),
            handlers: s.handlers.to_vec(),
            theme: s.theme.to_vec(),
            kind_defaults: s.kind_defaults.to_vec(),
            arrangements: s.arrangements.to_vec(),
            widget_arrangement_names: s.widget_arrangement_names.to_vec(),
            widget_arrangements: s.widget_arrangements.to_vec(),
            widget_anim_names: s.widget_anim_names.to_vec(),
            widget_anims: s.widget_anims.to_vec(),
            transitions: s.transitions.to_vec(),
            prop_transitions: s.prop_transitions.to_vec(),
            anims: s.anims.to_vec(),
            calc_steps: s.calc_steps.to_vec(),
            anim_heads: s.anim_heads.to_vec(),
            page_transitions: s.page_transitions.to_vec(),
            choices: s.choices.to_vec(),
            repeats: s.repeats.to_vec(),
            row_types: s.row_types.to_vec(),
            bind_sites: s.bind_sites.to_vec(),
            custom_states: s.custom_states.to_vec(),
            key_claims: s.key_claims.to_vec(),
            popups: s.popups.to_vec(),
            menus: s.menus.to_vec(),
            toolbar_mores: s.toolbar_mores.to_vec(),
            drop_downs: s.drop_downs.to_vec(),
            box_labels: s.box_labels.to_vec(),
            splitters: s.splitters.to_vec(),
            text_templates: s.text_templates.to_vec(),
            document_texts: s.document_texts.to_vec(),
            docks: s.docks.to_vec(),
            dock_parts: s.dock_parts.to_vec(),
            dock_panes: s.dock_panes.to_vec(),
            dock_bar_words: s.dock_bar_words.to_vec(),
            tabs_roots: Vec::new(),
            has_backdrop: s.has_backdrop,
            backdrop_in: s.backdrop_in,
            backdrop_page: s.backdrop_page,
            drivers: s.drivers.to_vec(),
            behaviors: s.behaviors.to_vec(),
            value_follows: s.value_follows.to_vec(),
            slices: std::borrow::Cow::Borrowed(s.slices),
            file_nodes: s.nodes.len() as u32,
            follows: crate::reload::Follows::of_built(s),
            #[cfg(feature = "hot-reload")]
            reshaped: s.reshaped.map(|built| Box::new(crate::reshape::Reshaped::from_static(built))),
            accent: None,
            surface_lists: Vec::new(),
            documents: Vec::new(),
            fields: Vec::new(),
            // One empty rich text a sentence: nothing is allocated for a
            // page with none.
            rich_texts: s.sentences.iter().map(|_| crate::rich::RichText::new()).collect(),
            sentences: s.sentences.to_vec(),
            sentence_runs: s.sentence_runs.to_vec(),
            sentence_values: s.sentence_values.to_vec(),
            style_formats: std::borrow::Cow::Borrowed(s.style_formats),
            style_format_words: std::borrow::Cow::Borrowed(s.style_format_words),
            text_themes: std::borrow::Cow::Borrowed(s.text_themes),
            task_templates: s.task_templates.to_vec(),
            task_tail: TaskTail {
                first: s.task_tail.first,
                nodes: std::borrow::Cow::Borrowed(s.task_tail.nodes),
                templates: std::borrow::Cow::Borrowed(s.task_tail.templates),
                transitions: std::borrow::Cow::Borrowed(s.task_tail.transitions),
                prop_transitions: std::borrow::Cow::Borrowed(s.task_tail.prop_transitions),
            },
            font_styles: std::borrow::Cow::Borrowed(s.font_styles),
            font_family_rows: std::borrow::Cow::Borrowed(s.font_family_rows),
            family_lines: None,
            has_touch_margin: s.has_touch_margin,
            title_bar: s.title_bar,
        }
    }

    /// The font file a text is drawn in, and what is left for the text
    /// engine to do to its letters: (the file, drawn bold, drawn
    /// italic). `font` is what the box's `font=` holds, a file or a
    /// family; `weight` its `font_weight=`, regular when `None`.
    ///
    /// A family: of its italic rows when `is_italic` and it has one,
    /// else of its upright rows, the row whose weight is the nearest
    /// (`FontWeight::nearest_of`). Bold is left to the engine when the
    /// text is asked 600 or more and the row is lighter than 600; italic
    /// when the row is upright.
    ///
    /// One file: bold is the engine's from 600 up (the file's own bold
    /// where it is a variable font, else drawn thicker), and italic
    /// too.
    pub fn font_look(&self, font: Option<StrId>, weight: Option<crate::font_style::FontWeight>, is_italic: bool) -> (Option<StrId>, bool, bool) {
        use crate::font_style::FontWeight;
        let asked: FontWeight = weight.unwrap_or(FontWeight::REGULAR);
        let rows = || self.font_family_rows.iter().filter(|row| Some(row.family) == font);
        if self.font_family_rows.is_empty() || rows().next().is_none() {
            return (font, asked.is_heavy(), is_italic);
        }
        // The rows that slant as asked, when the family has one.
        let is_of_slant = |row: &&FontFamilyRow| row.is_italic == is_italic;
        let has_slant: bool = rows().any(|row| is_of_slant(&row));
        let of_slant = || rows().filter(move |row| !has_slant || is_of_slant(row));
        let Some(nearest) = asked.nearest_of(of_slant().map(|row| row.weight)) else { return (font, asked.is_heavy(), is_italic) };
        let Some(row) = of_slant().find(|row| row.weight == nearest) else { return (font, asked.is_heavy(), is_italic) };
        (Some(row.file), asked.is_heavy() && !row.weight.is_heavy(), is_italic && !row.is_italic)
    }

    /// The font file the page's theme gives its text (`theme { font = … }`),
    /// of a family its regular file, as the page shows with no variant.
    ///
    /// Returns `None` for a page whose theme names no font.
    pub(crate) fn theme_font_file(&self) -> Option<&str> {
        let font: Value = crate::runtime::shown_for_key(self, NO_STR, self.kind_default(Kind::Label, PropKey::Font, NO_STR)?, PropKey::Font);
        let (Value::VText { text: font, .. } | Value::VIdent(font)) = font else { return None };
        self.font_look(Some(font), None, false).0.map(|file| self.str(file))
    }

    /// True when `font` is the key of a `font_family { … }` of the page.
    pub fn is_font_family(&self, font: StrId) -> bool {
        self.font_family_rows.iter().any(|row| row.family == font)
    }

    /// The key of `font` in bold, italic or both (`styled_key`), as a
    /// text of the page. `font` may carry a style already: a bold added
    /// to an italic key is the key of both.
    ///
    /// Returns `font` for neither, and `None` for a key the page does
    /// not know as a font (`note_font`).
    pub fn styled_font(&self, font: StrId, is_bold: bool, is_italic: bool) -> Option<StrId> {
        let place: usize = match (is_bold, is_italic) {
            (false, false) => return Some(font),
            (true, false) => 0,
            (false, true) => 1,
            (true, true) => 2,
        };
        self.font_styles.iter().find(|styles| styles.font == font).map(|styles| styles.styled[place])
    }

    /// The look whose line ends a wrapped text takes, of the looks a
    /// box's `when`s can turn it to (`rooms`: `Node::BOLD_ROOM`,
    /// `Node::ITALIC_ROOM`): bold when a `when` can turn it bold, and
    /// not italic when a `when` can turn it italic. `shown`: the (bold,
    /// italic) the text shows in now.
    ///
    /// Needed as one rule for the layout and every draw: a text's lines
    /// end at the same letters in every look only when every look takes
    /// them from the same one. Bold, because a font file's own bold is
    /// the wider; not italic, because an italic is the narrower in most
    /// font files.
    ///
    /// Returns `None` when that look is `shown`: the text ends its own
    /// lines.
    pub fn lines_look(shown: (bool, bool), rooms: u8) -> Option<(bool, bool)> {
        let lines: (bool, bool) = (shown.0 || rooms & Node::BOLD_ROOM != 0, shown.1 && rooms & Node::ITALIC_ROOM == 0);
        (lines != shown).then_some(lines)
    }

    /// The key of the plain key `font` shown in the look `shown`, its
    /// lines ended as the look `lines` ends them
    /// (`font_style::lines_key`), as a text of the page.
    ///
    /// Returns `None` for a key the page does not know as a font, and
    /// for a pair `lines_look` never answers.
    #[cold]
    #[inline(never)]
    pub fn lines_font(&self, font: StrId, shown: (bool, bool), lines: (bool, bool)) -> Option<StrId> {
        let place: usize = LINES_LOOKS.iter().position(|pair| *pair == (shown, lines))?;
        self.font_styles.iter().find(|styles| styles.font == font).map(|styles| styles.lines[place])
    }

    /// The key of a text shown in the font key `shown` with its lines ended as
    /// in `lines`, two looks of a `font_family` (`FamilyLines`).
    ///
    /// Returns `None` when they are one look: the text ends its own lines. And
    /// for two looks the page has no key for.
    pub(crate) fn family_lines_font(&self, shown: StrId, lines: StrId) -> Option<StrId> {
        self.family_lines.as_deref()?.iter().find(|pair| (pair.shown, pair.lines) == (shown, lines)).map(|pair| pair.key)
    }

    /// Makes the keys `family_lines_font` answers with, once: for each family,
    /// each of its looks with the line ends of each bolder one, upright or as
    /// slanted as it is (`lines_look`).
    ///
    /// Needed before a frame draws, as the styled keys are: a draw names a font
    /// by a text of the page, and cannot write the page. Not in the build: a
    /// program that shows a page of another (`map_fonts`) names the files anew.
    ///
    /// A page where no `when` turns a text bold or italic gets none. Allocates
    /// the first time alone.
    pub(crate) fn note_family_lines(&mut self) {
        use crate::font_style::FontWeight;
        if self.family_lines.is_some() {
            return;
        }
        self.family_lines = Some(Vec::new());
        if !self.nodes.iter().any(|node| node.text_styles & (Node::BOLD_ROOM | Node::ITALIC_ROOM) != 0) {
            return;
        }
        let rows: Vec<FontFamilyRow> = self.font_family_rows.to_vec();
        for (at, FontFamilyRow { family, .. }) in rows.iter().enumerate() {
            if rows[..at].iter().any(|row| row.family == *family) {
                continue;
            }
            // Each row's own weight, and the lightest one drawn thicker where a
            // family has no row as heavy: between them every look the family has.
            let mut weights: Vec<FontWeight> = rows.iter().filter(|row| row.family == *family).map(|row| row.weight).chain([FontWeight::REGULAR, FontWeight::SEMIBOLD]).collect();
            weights.sort();
            weights.dedup();
            for (is_italic, are_lines_italic) in [(false, false), (true, true), (true, false)] {
                for (at, shown) in weights.iter().enumerate() {
                    for lines in &weights[at..] {
                        self.note_lines_of(self.font_look(Some(*family), Some(*shown), is_italic), self.font_look(Some(*family), Some(*lines), are_lines_italic));
                    }
                }
            }
        }
    }

    /// Makes the key of a text in the look `shown` with the line ends of the
    /// look `lines` (`note_family_lines`), unless the two are one look or the
    /// page has it. Each look: (the file, bold, italic), as `font_look` says.
    fn note_lines_of(&mut self, shown: (Option<StrId>, bool, bool), lines: (Option<StrId>, bool, bool)) {
        let ((Some(file), is_bold, is_italic), (Some(lines_file), are_lines_bold, are_lines_italic)) = (shown, lines) else { return };
        self.note_font(file);
        self.note_font(lines_file);
        let (Some(shown), Some(lines)) = (self.styled_font(file, is_bold, is_italic), self.styled_font(lines_file, are_lines_bold, are_lines_italic)) else { return };
        if shown == lines || self.family_lines_font(shown, lines).is_some() {
            return;
        }
        let key: StrId = self.intern(&crate::font_style::lines_key_in(self.str(file), (is_bold, is_italic), self.str(lines_file), (are_lines_bold, are_lines_italic)));
        self.family_lines.get_or_insert_default().push(FamilyLines { shown, lines, key });
    }

    /// Makes `font` a font key the page knows: its three styled keys
    /// join the page's texts (`font_styles`). A key it knows already
    /// costs a search of the few it has.
    ///
    /// Needed wherever a font key enters a page: the file's, at the
    /// build, and code's (`Runtime::set_font`).
    ///
    /// WARNING: allocates the first time the page meets the key.
    pub fn note_font(&mut self, font: StrId) {
        if self.font_styles.iter().any(|styles| styles.font == font) {
            return;
        }
        let (base, was_bold, was_italic): (String, bool, bool) = {
            let (base, was_bold, was_italic) = crate::font_style::split_style(self.str(font));
            (base.to_string(), was_bold, was_italic)
        };
        // A page where no `when` turns a box bold or italic takes no
        // look's lines: its texts hold no key for them.
        let has_rooms: bool = self.nodes.iter().any(|node| node.text_styles & (Node::BOLD_ROOM | Node::ITALIC_ROOM) != 0);
        let mut styled = |is_bold: bool, is_italic: bool| self.intern(&crate::font_style::styled_key(&base, was_bold || is_bold, was_italic || is_italic));
        let styled: [StrId; 3] = [styled(true, false), styled(false, true), styled(true, true)];
        // Without a room each look ends its own lines: its key is the
        // styled key the page holds already, so nothing is allocated.
        let mut lines: [StrId; 5] = LINES_LOOKS.map(|(shown, _)| match shown {
            (false, false) => font,
            (true, false) => styled[0],
            (false, true) => styled[1],
            (true, true) => styled[2],
        });
        if has_rooms {
            for (place, (shown, of)) in LINES_LOOKS.into_iter().enumerate() {
                lines[place] = self.intern(&crate::font_style::lines_key(&base, (was_bold || shown.0, was_italic || shown.1), (was_bold || of.0, was_italic || of.1)));
            }
        }
        self.font_styles.to_mut().push(FontStyles { font, styled, lines });
    }

    /// `note_font` for every font key the file writes: each `font=`
    /// word, the theme values such a word names, and the empty key.
    /// Called once, by the build.
    pub(crate) fn note_file_fonts(&mut self) {
        self.intern("");
        let mut fonts: Vec<StrId> = vec![NO_STR];
        let mut values: Vec<Value> = self.props.iter().filter(|prop| prop.key == PropKey::Font).map(|prop| prop.value).collect();
        // A `$name` is every theme entry of that name, in any variant;
        // an entry may name another.
        let mut depth: u32 = 0;
        while !values.is_empty() && depth < 8 {
            let mut named: Vec<Value> = Vec::new();
            for value in values {
                match value {
                    Value::VText { text, .. } | Value::VIdent(text) => fonts.push(text),
                    Value::VRef { name, .. } => named.extend(self.theme.iter().filter(|entry| entry.name == name).map(|entry| entry.value)),
                    _ => {}
                }
            }
            values = named;
            depth += 1;
        }
        // A family is no file: each of its rows is.
        fonts.retain(|font| !self.is_font_family(*font));
        fonts.extend(self.font_family_rows.iter().map(|row| row.file));
        for font in fonts {
            self.note_font(font);
        }
    }

    /// Fills each node's `text_styles` from what the file writes of
    /// `bold=` and `italic=`. Called once, by the build, when every
    /// node, `when` and word is in the page.
    ///
    /// A word on the box itself, in one of its `when`s, or in its
    /// kind's theme defaults marks that box. A word that reaches a box
    /// another way (an arrangement's) marks every box that shows text:
    /// more boxes read the two words than need to, and none misses one.
    pub(crate) fn mark_text_styles(&mut self) {
        let is_style = |key: PropKey| matches!(key, PropKey::FontWeight | PropKey::Italic);
        if !self.props.iter().any(|prop| is_style(prop.key)) {
            return;
        }
        let mut is_counted: Vec<bool> = vec![false; self.props.len()];
        let mut marks: Vec<u8> = vec![0; self.nodes.len()];
        for (index, node) in self.nodes.iter().enumerate() {
            let is_text_box: bool = node.kind != Kind::Run;
            let mut note = |props: (u32, u32), is_when: bool, is_counted: &mut Vec<bool>| {
                for place in props.0 as usize..(props.0 + props.1) as usize {
                    let key: PropKey = self.props[place].key;
                    if !is_style(key) {
                        continue;
                    }
                    is_counted[place] = true;
                    if is_text_box {
                        marks[index] |= Node::TEXT_STYLED;
                    }
                    // A `Run` too: its words keep the look's room in
                    // their sentence (`TextFormat::can_turn_bold`).
                    if is_when {
                        marks[index] |= if key == PropKey::FontWeight { Node::BOLD_ROOM } else { Node::ITALIC_ROOM };
                    }
                }
            };
            note(node.props, false, &mut is_counted);
            for when in &self.whens[node.whens.0 as usize..(node.whens.0 + node.whens.1) as usize] {
                note(when.props, true, &mut is_counted);
            }
            for default in self.kind_defaults.iter().filter(|default| default.kind == node.themed_kind()) {
                note(default.props, false, &mut is_counted);
            }
        }
        let is_any_uncounted: bool = self.props.iter().zip(&is_counted).any(|(prop, is_counted)| is_style(prop.key) && !is_counted);
        for (node, mark) in self.nodes.iter_mut().zip(marks) {
            let is_text_box: bool = node.kind != Kind::Run && legal(node.kind, PropKey::FontWeight);
            node.text_styles = if is_any_uncounted && is_text_box { mark | Node::TEXT_STYLED } else { mark };
        }
    }

    /// Fills each node's `has_touch_margin`, and the page's, from what
    /// the file writes of `touch_margin=` and its four sides. Called
    /// once, by the build, when every node, `when` and word is in the
    /// page.
    ///
    /// A word on the box itself, in one of its `when`s, or in its
    /// kind's theme defaults marks that box. A word that reaches a box
    /// another way (an arrangement's, another box's `when`) marks every
    /// box: more boxes are read than need to be, and none is missed.
    pub(crate) fn mark_touch_margins(&mut self) {
        self.mark_toolbar_tools();
        if !self.props.iter().any(|prop| prop.key.is_touch_margin()) {
            return;
        }
        self.has_touch_margin = true;
        let mut is_counted: Vec<bool> = vec![false; self.props.len()];
        let mut marks: Vec<bool> = vec![false; self.nodes.len()];
        for (index, node) in self.nodes.iter().enumerate() {
            let mut note = |props: (u32, u32), is_counted: &mut Vec<bool>| {
                for place in props.0 as usize..(props.0 + props.1) as usize {
                    if self.props[place].key.is_touch_margin() {
                        is_counted[place] = true;
                        marks[index] = true;
                    }
                }
            };
            note(node.props, &mut is_counted);
            for when in &self.whens[node.whens.0 as usize..(node.whens.0 + node.whens.1) as usize] {
                note(when.props, &mut is_counted);
            }
            for default in self.kind_defaults.iter().filter(|default| default.kind == node.themed_kind()) {
                note(default.props, &mut is_counted);
            }
        }
        let is_any_uncounted: bool = self.props.iter().zip(&is_counted).any(|(prop, is_counted)| prop.key.is_touch_margin() && !is_counted);
        for (node, mark) in self.nodes.iter_mut().zip(marks) {
            node.has_touch_margin |= mark || is_any_uncounted;
        }
    }

    /// Marks every box in a Toolbar as a box with a touch margin: a tool
    /// takes a press over the Toolbar's whole height
    /// (`draw::toolbar_band`).
    ///
    /// Needed so the walk that finds the box under a pointer asks a tool
    /// for that band, and a page with no Toolbar walks as before.
    fn mark_toolbar_tools(&mut self) {
        let toolbars: Vec<NodeId> = self.node_ids().filter(|node| self.nodes[*node].kind == Kind::Toolbar).collect();
        if toolbars.is_empty() {
            return;
        }
        self.has_touch_margin = true;
        for node in self.node_ids().collect::<Vec<NodeId>>() {
            if toolbars.iter().any(|toolbar| node != *toolbar && self.is_under(node, *toolbar)) {
                self.nodes[node].has_touch_margin = true;
            }
        }
    }

    /// Moves the hidden Checks the build made (`task_templates`) out of
    /// `nodes`, into `task_tail`.
    ///
    /// Needed at the end of a build: the Checks are built as nodes, so
    /// the theme and their styles reach them as any Check, and a page
    /// that never shows a task must not walk them every frame.
    ///
    /// Leaves them in `nodes` when they are not the page's last nodes, or
    /// a table this does not move names one (a Check with a body of its
    /// own): they work from there, as a repeat's template does.
    pub(crate) fn detach_task_tail(&mut self) {
        let Some(&first) = self.task_templates.first() else { return };
        let is_named_elsewhere: bool = self.custom_states.iter().any(|(node, _)| *node >= first)
            || self.key_claims.iter().any(|(node, _)| *node >= first)
            || self.widget_arrangements.iter().any(|entry| entry.root >= first)
            || self.widget_anims.iter().any(|entry| entry.root >= first)
            || self.popups.iter().any(|node| *node >= first)
            || self.menus.iter().any(|menu| menu.menu >= first || menu.host >= first)
            || self.toolbar_mores.iter().any(|more| more.toolbar >= first)
            || self.drop_downs.iter().any(|drop_down| drop_down.node >= first)
            || self.box_labels.iter().any(|node| *node >= first)
            || self.splitters.iter().any(|split| split.bar >= first)
            || self.text_templates.iter().any(|template| template.document >= first)
            || self.docks.iter().any(|plan| plan.dock >= first)
            || self.behaviors.iter().any(|behavior| behavior.root >= first)
            || self.drivers.iter().any(|driver| driver.node >= first)
            || self.value_follows.iter().any(|follow| follow.node >= first);
        let is_last: bool = self.task_templates.iter().all(|template| *template >= first) && self.nodes[first.index()..].iter().all(|node| node.parent == NodeId::new(0) || node.parent >= first);
        if is_named_elsewhere || !is_last {
            return;
        }
        let is_of_tail = |node: NodeId| node != NO_NODE && node >= first;
        let mut tail: TaskTail = TaskTail { first: first.0, nodes: std::borrow::Cow::Owned(self.nodes.split_off(first.index())), templates: std::borrow::Cow::Owned(std::mem::take(&mut self.task_templates)), ..TaskTail::default() };
        tail.transitions = std::borrow::Cow::Owned(self.transitions.iter().filter(|rule| is_of_tail(rule.node)).copied().collect());
        self.transitions.retain(|rule| !is_of_tail(rule.node));
        tail.prop_transitions = std::borrow::Cow::Owned(self.prop_transitions.iter().filter(|rule| is_of_tail(rule.node)).copied().collect());
        self.prop_transitions.retain(|rule| !is_of_tail(rule.node));
        // The root's subtree ends where the page's nodes end now.
        for node in &mut self.nodes {
            if node.subtree_end.0 > first.0 {
                node.subtree_end = SubtreeEnd(first.0);
            }
        }
        self.task_tail = tail;
    }

    /// Puts the hidden Checks of `task_tail` into `nodes`, after every
    /// node the page has now (a repeat's rows may have come since the
    /// build), and lists them in `task_templates`.
    ///
    /// Needed when a text first holds a task: its Checks are cloned from
    /// these.
    ///
    /// Returns whether it added nodes: the caller then grows its own
    /// tables (`Runtime::grow`).
    #[cold]
    #[inline(never)]
    pub fn attach_task_tail(&mut self) -> bool {
        if self.task_tail.nodes.is_empty() {
            return false;
        }
        let tail: TaskTail = std::mem::take(&mut self.task_tail);
        let first: NodeId = NodeId(tail.first);
        let delta: u32 = self.nodes.len() as u32 - tail.first;
        let shift = |node: NodeId| if node != NO_NODE && node >= first { NodeId(node.0 + delta) } else { node };
        for built in tail.nodes.iter() {
            let mut node: Node = *built;
            node.parent = shift(node.parent);
            node.children = self.children_of_tail(node.children, delta);
            node.subtree_end = SubtreeEnd(node.subtree_end.0 + delta);
            // A `when` that names a node of the tail names it where it is
            // now.
            if delta != 0 {
                let (from, count) = node.whens;
                let now: u32 = self.whens.len() as u32;
                for at in from..from + count {
                    let mut when: When = self.whens[at as usize];
                    when.of = shift(when.of);
                    self.whens.push(when);
                }
                node.whens = (now, count);
            }
            self.nodes.push(node);
        }
        self.transitions.extend(tail.transitions.iter().map(|rule| Transition { node: shift(rule.node), ..*rule }));
        self.prop_transitions.extend(tail.prop_transitions.iter().map(|rule| PropTransition { node: shift(rule.node), ..*rule }));
        self.task_templates = tail.templates.iter().map(|template| shift(*template)).collect();
        true
    }

    /// How many of `nodes` the page's file declared; the rows a running
    /// page added come after them.
    ///
    /// Needed by a hot reload: the file's nodes are what a fresh compile
    /// is compared with (`reload::same_shape`), and where the rows start.
    pub fn file_node_count(&self) -> usize {
        if self.file_nodes == 0 { self.nodes.len() } else { self.file_nodes as usize }
    }

    /// The atlas slice `key` names, if it names one this page knows.
    pub fn atlas_slice(&self, key: ImageKey) -> Option<&ImageSlice> {
        if key.is_slice() { self.slices.get(key.slice_index()) } else { None }
    }

    /// The whole picture behind `key`: a slice's picture, else `key`
    /// itself. What a host decodes and uploads for an Image showing it.
    pub fn picture_of(&self, key: ImageKey) -> ImageKey {
        self.atlas_slice(key).map_or(key, |s| s.picture)
    }

    /// Gives a page compiled alone (`compile`) the program's numbers for
    /// its pictures: `to[k]` is the program's key of the picture the page
    /// numbered `k` (`Compiled::images`). A slice keeps its number, as the
    /// page holds its slices itself (`Page::slices`); each slice's picture
    /// gets the program's.
    ///
    /// Needed by a program that shows a page it was not built with, as a
    /// preview of a `.gogo` file someone writes: a page compiled alone
    /// numbers its pictures from 0, as the program's own pages do, and the
    /// program would draw its own pictures in their place.
    ///
    /// WARNING: panics for a picture of the page that `to` has no key for.
    pub fn map_pictures(&mut self, to: &[ImageKey]) {
        let map = |key: &mut ImageKey| {
            if !key.is_slice() && *key != NO_IMAGE {
                *key = to[key.index()];
            }
        };
        let map_value = |value: &mut Value| {
            if let Value::VImage(key) = value {
                map(key);
            }
        };
        self.props.iter_mut().for_each(|prop| map_value(&mut prop.value));
        self.values.iter_mut().for_each(map_value);
        self.theme.iter_mut().for_each(|entry| map_value(&mut entry.value));
        for track in &mut self.anims {
            track.from.iter_mut().for_each(map_value);
            map_value(&mut track.to);
        }
        self.sentence_values.iter_mut().for_each(|(_, value)| map_value(value));
        self.style_format_words.to_mut().iter_mut().for_each(|(_, value)| map_value(value));
        self.slices.to_mut().iter_mut().for_each(|slice| map(&mut slice.picture));
        self.rich_texts.iter_mut().for_each(|text| text.map_pictures(map));
    }

    /// The font files the page names, each once, as written
    /// (`res://assets/a.ttf`): by `font=` on a node, in a style, a `theme`
    /// or a `text_theme`, and in a `$value` a `font=` names.
    pub fn font_files(&self) -> Vec<&str> {
        let mut files: Vec<&str> = Vec::new();
        for place in self.font_places() {
            if let Some(file) = font_file(self.font_value(place)).filter(|id| !self.is_font_family(*id)).map(|id| self.str(id))
                && !files.contains(&file)
            {
                files.push(file);
            }
        }
        // Each file a `font_family { … }` names.
        for file in self.font_family_rows.iter().map(|row| self.str(row.file)) {
            if !files.contains(&file) {
                files.push(file);
            }
        }
        files
    }

    /// Names another font in the place of each font file the page names
    /// (`font_files`): `to(file)` gives the program's key of the face to
    /// draw with, `None` keeps the file's.
    ///
    /// Needed by a program that shows a page it was not built with: it
    /// gives each font file the page names a face under a key of its own,
    /// as its own faces are under the files' names (`res://assets/a.ttf`).
    pub fn map_fonts(&mut self, mut to: impl FnMut(&str) -> Option<String>) {
        let mut renamed: Vec<(StrId, StrId)> = Vec::new();
        for place in self.font_places() {
            let Some(file) = font_file(self.font_value(place)) else { continue };
            let named: StrId = match renamed.iter().find(|(from, _)| *from == file) {
                Some((_, named)) => *named,
                None => {
                    let named: StrId = match to(self.str(file)) {
                        Some(key) => self.intern(&key),
                        None => file,
                    };
                    renamed.push((file, named));
                    named
                }
            };
            match self.font_value_mut(place) {
                Value::VText { text, .. } => *text = named,
                Value::VIdent(id) => *id = named,
                _ => {}
            }
        }
        // The files a `font_family { … }` names. A family's own key was
        // handed to `to` above as any font's: it is no file, and a host
        // names none for it.
        for at in 0..self.font_family_rows.len() {
            let file: StrId = self.font_family_rows[at].file;
            let named: StrId = match renamed.iter().find(|(from, _)| *from == file) {
                Some((_, named)) => *named,
                None => {
                    let named: StrId = match to(self.str(file)) {
                        Some(key) => self.intern(&key),
                        None => file,
                    };
                    renamed.push((file, named));
                    named
                }
            };
            self.font_family_rows.to_mut()[at].file = named;
        }
        // Their bold and italic keys too: with none, a bold text in such a font
        // shows in its regular letters.
        for (_, named) in renamed {
            self.note_font(named);
        }
    }

    /// Where the page holds a font's value: a `font=` on a node, in a `when`
    /// or a `theme` (all in `props`), in a style or a `text_theme`
    /// (`style_format_words`), and a `$value` such a `font=` names.
    fn font_places(&self) -> Vec<FontPlace> {
        let mut places: Vec<FontPlace> = Vec::new();
        let mut named: Vec<StrId> = Vec::new();
        for (at, prop) in self.props.iter().enumerate().filter(|(_, prop)| prop.key == PropKey::Font) {
            places.push(FontPlace::Prop(at));
            if let Value::VRef { name, .. } = prop.value {
                named.push(name);
            }
        }
        for (at, (_, value)) in self.style_format_words.iter().enumerate().filter(|(_, (key, _))| *key == PropKey::Font) {
            places.push(FontPlace::Word(at));
            if let Value::VRef { name, .. } = value {
                named.push(*name);
            }
        }
        // A `$value` may name another: `$title = $body`.
        while let Some(name) = named.pop() {
            for (at, entry) in self.theme.iter().enumerate().filter(|(_, entry)| entry.name == name) {
                if places.contains(&FontPlace::Theme(at)) {
                    continue;
                }
                places.push(FontPlace::Theme(at));
                if let Value::VRef { name, .. } = entry.value {
                    named.push(name);
                }
            }
        }
        places
    }

    fn font_value(&self, place: FontPlace) -> &Value {
        match place {
            FontPlace::Prop(at) => &self.props[at].value,
            FontPlace::Word(at) => &self.style_format_words[at].1,
            FontPlace::Theme(at) => &self.theme[at].value,
        }
    }

    fn font_value_mut(&mut self, place: FontPlace) -> &mut Value {
        match place {
            FontPlace::Prop(at) => &mut self.props[at].value,
            FontPlace::Word(at) => &mut self.style_format_words.to_mut()[at].1,
            FontPlace::Theme(at) => &mut self.theme[at].value,
        }
    }

    /// Adds a copy of `src`'s subtree at the arena's end — a repeat
    /// slot cloned from the template. Whens are copied per slot (a
    /// child-aimed response must watch the SLOT's nodes, not the
    /// template's); props and handlers are shared — a slot's bound
    /// values live in the Runtime's write layer, never in the arena.
    /// Node ids only ever grow: a freed slot is reused, never removed,
    /// so no id ever re-means. A hot reload that gave the page other nodes
    /// makes its rows again at the ids they had (`Page::land_next_row_at`).
    ///
    /// The copy is the range `src..subtree_end` moved whole, so every
    /// node keeps its offset from the root (`RepeatNames::at` and the bind
    /// sites rely on that). That range is exactly the
    /// template's subtree because the compiler places a repeat's template
    /// last among its children and lays its body out before the empties'
    /// (`place_children`) — checked here in debug builds.
    pub fn clone_subtree(&mut self, src: NodeId) -> Cloned {
        let end: NodeId = NodeId(self.nodes[src].subtree_end.0);
        debug_assert!((src.0 + 1..end.0).all(|i| self.is_under(NodeId(i), src)), "a repeat template's range holds a node outside its subtree — `place_children` must place the template last and lay it out first");
        let base: NodeId = self.next_row_root();
        let delta: u32 = base.0 - src.0;
        let shift = |n: NodeId| NodeId(n.0 + delta);
        for i in src.0..end.0 {
            let i = NodeId(i);
            let mut n = self.nodes[i];
            if i != src {
                n.parent = shift(n.parent);
            }
            n.children = self.children_of_copy(n.children, delta);
            n.subtree_end = SubtreeEnd(n.subtree_end.0 + delta);
            let (w0, wc) = n.whens;
            let nw0 = self.whens.len() as u32;
            for wi in w0..w0 + wc {
                let mut w = self.whens[wi as usize];
                if w.of != NO_NODE && w.of >= src && w.of < end {
                    w.of = shift(w.of);
                }
                self.whens.push(w);
            }
            n.whens = (nw0, wc);
            self.put_node(shift(i), n);
        }
        // A cloned control root declares the same states as its template
        // (a control inside a repeat row keeps its `set_custom` gate).
        let declared: Vec<(NodeId, StrId)> = self.custom_states.iter().filter(|(n, _)| *n >= src && *n < end).map(|(n, s)| (shift(*n), *s)).collect();
        self.custom_states.extend(declared);
        let claims: Vec<(NodeId, u8)> = self.key_claims.iter().filter(|(n, _)| *n >= src && *n < end).map(|(n, m)| (shift(*n), *m)).collect();
        self.key_claims.extend(claims);
        // A cloned control keeps its arrangements, and is in none of them
        // until code or a tap sets one (`Runtime::grow`).
        //
        // The length check is needed so a page with no such control pays
        // one compare per cloned row.
        if !self.widget_arrangements.is_empty() {
            let arranged: Vec<WidgetArrangements> = self.widget_arrangements.iter().filter(|c| c.root >= src && c.root < end).map(|c| WidgetArrangements { root: shift(c.root), ..*c }).collect();
            self.widget_arrangements.extend(arranged);
        }
        // A cloned row's Popups are listed like the template's.
        //
        // The length check is needed so a page with no Popup pays one
        // compare per cloned row, not a walk and an empty list: a list
        // page clones a row per item when it opens.
        if !self.popups.is_empty() {
            let popups: Vec<NodeId> = self.popups.iter().filter(|n| **n >= src && **n < end).map(|n| shift(*n)).collect();
            self.popups.extend(popups);
        }
        // A cloned row's Toolbars cut their rows as the template's do,
        // with the same one compare for a page with none.
        if !self.toolbar_mores.is_empty() {
            let mores: Vec<ToolbarMore> = self.toolbar_mores.iter().filter(|more| more.toolbar >= src && more.toolbar < end).map(|more| ToolbarMore { toolbar: shift(more.toolbar), more: shift(more.more), list: shift(more.list), column: shift(more.column), away: shift(more.away) }).collect();
            self.toolbar_mores.extend(mores);
        }
        // Its DropDowns have a list of their own each, likewise.
        if !self.drop_downs.is_empty() {
            let drop_downs: Vec<DropDownInfo> = self.drop_downs.iter().filter(|info| info.node >= src && info.node < end).map(|info| DropDownInfo { node: shift(info.node), list: shift(info.list), scroll: shift(info.scroll) }).collect();
            self.drop_downs.extend(drop_downs);
        }
        // A cloned row's Labels that hold a box are listed like the
        // template's, with the same one compare for a page with none.
        if !self.box_labels.is_empty() {
            let labels: Vec<NodeId> = self.box_labels.iter().filter(|n| **n >= src && **n < end).map(|n| shift(*n)).collect();
            self.box_labels.extend(labels);
        }
        // Its Splitters too.
        if !self.splitters.is_empty() {
            let splitters: Vec<SplitBar> = self.splitters.iter().filter(|s| s.bar >= src && s.bar < end).map(|s| SplitBar { bar: shift(s.bar), before: shift(s.before), after: shift(s.after), stack: if s.stack >= src && s.stack < end { shift(s.stack) } else { s.stack } }).collect();
            self.splitters.extend(splitters);
        }
        let behaviors: Vec<Behavior> = self.behaviors.iter().filter(|b| b.root >= src && b.root < end).map(|b| Behavior { root: shift(b.root), slots: b.slots.map(|n| if n == NO_NODE { NO_NODE } else { shift(n) }), ..*b }).collect();
        self.behaviors.extend(behaviors);
        // A cloned control's driven slots, `$value` readers and its
        // own `transition` feel come along too. Needed because a pooled
        // row IS a clone (the effect page's slider rows, `repeat …
        // capacity=`): without its driver a row's fill stayed at the
        // template's baked fraction while its value moved — the user saw
        // the read-out change and the bar stand still (todo-bugs.md #6).
        let drivers: Vec<AutoDriver> = self.drivers.iter().filter(|d| d.node >= src && d.node < end).map(|d| AutoDriver { node: shift(d.node), root: shift(d.root), ..*d }).collect();
        self.drivers.extend(drivers);
        let follows: Vec<ValueFollow> = self.value_follows.iter().filter(|l| l.node >= src && l.node < end).map(|l| ValueFollow { node: shift(l.node), root: shift(l.root), ..*l }).collect();
        self.value_follows.extend(follows);
        let feels: Vec<Transition> = self.transitions.iter().filter(|t| t.node != NO_NODE && t.node >= src && t.node < end).map(|t| Transition { node: shift(t.node), ..*t }).collect();
        self.transitions.extend(feels);
        let slides: Vec<PropTransition> = self.prop_transitions.iter().filter(|t| t.node >= src && t.node < end).map(|t| PropTransition { node: shift(t.node), ..*t }).collect();
        self.prop_transitions.extend(slides);
        Cloned { root: base, end: NodeId(base.0 + (end.0 - src.0)) }
    }

    /// Whether a hot reload gave the page other nodes than it was built
    /// with (`crate::reshape`): they are not numbered in the file's order
    /// then, and some numbers are free. Never without the cargo feature
    /// `hot-reload`.
    #[inline]
    pub(crate) fn is_reshaped(&self) -> bool {
        #[cfg(feature = "hot-reload")]
        {
            self.reshaped.is_some()
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            false
        }
    }

    /// Has the next row made (`clone_subtree`) land at `root`, the free
    /// place of the row a hot reload makes again. Nothing on a page with the
    /// nodes it was built with, whose rows land one after the other.
    pub(crate) fn land_next_row_at(&mut self, root: NodeId) {
        #[cfg(feature = "hot-reload")]
        if let Some(reshaped) = &mut self.reshaped {
            reshaped.next_row = Some(root);
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            let _ = root;
        }
    }

    /// Whether a row of `count` nodes can be made at `root`, a place its page
    /// had it at before a hot reload (`leave_room_of`). Never on a page with
    /// the nodes it was built with.
    pub(crate) fn has_place_for_row(&self, root: NodeId, count: usize) -> bool {
        #[cfg(feature = "hot-reload")]
        if let Some(reshaped) = &self.reshaped {
            let (_, rows_from): (u32, u32) = reshaped.room;
            return rows_from != 0 && root.0 >= rows_from && root.index() + count <= self.nodes.len();
        }
        let _ = (root, count);
        false
    }

    /// Puts the tables that are searched by an instance's root in the order
    /// of the roots.
    ///
    /// Needed once a hot reload has made the rows again on the numbers they
    /// had: they were listed after nodes with larger numbers.
    pub(crate) fn sort_instances(&mut self) {
        self.widget_arrangements.sort_by_key(|entry| entry.root);
        self.widget_anims.sort_by_key(|entry| entry.root);
    }

    /// The arrangements entry of the widget instance rooted at `root`;
    /// `None` when `root` is no instance of a widget that declares some.
    pub fn widget_arrangements_of(&self, root: impl NodeName) -> Option<WidgetArrangements> {
        let root: NodeId = root.node();
        self.widget_arrangements.binary_search_by_key(&root, |c| c.root).ok().map(|at| self.widget_arrangements[at])
    }

    /// The arrangement `name` of the widget instance rooted at `root`,
    /// as `Runtime::go_in_id` takes it: its place among the arrangements
    /// the widget declares.
    ///
    /// Needed on a page compiled at run time (a test, a hot reload),
    /// where no build made the widget's `enum`. `None` when the widget
    /// declares no such arrangement.
    pub fn widget_arrangement(&self, root: impl NodeName, name: &str) -> Option<ArrangementId> {
        let entry: WidgetArrangements = self.widget_arrangements_of(root)?;
        let names: &[StrId] = &self.widget_arrangement_names[entry.first as usize..(entry.first + entry.count) as usize];
        names.iter().position(|n| self.str(*n) == name).map(ArrangementId::from_index)
    }

    /// The anims entry of the widget instance rooted at `root`; `None`
    /// when `root` is no instance of a widget that declares some.
    pub fn widget_anims_of(&self, root: impl NodeName) -> Option<WidgetAnims> {
        let root: NodeId = root.node();
        self.widget_anims.binary_search_by_key(&root, |c| c.root).ok().map(|at| self.widget_anims[at])
    }

    /// The name of one instance's own copy of an anim its widget declares,
    /// as `Runtime::play_id` takes it and `Runtime::take_finished` returns
    /// it.
    ///
    /// Needed so code that waits for an anim of one instance to end can
    /// tell it from the same anim of another instance.
    ///
    /// Returns `None` when the instance has no such anim: after a hot
    /// reload, one the file no longer declares.
    pub fn anim_in<C: HasAnims>(&self, control: &C, anim: C::Anim) -> Option<StrId> {
        let entry: WidgetAnims = self.widget_anims_of(control.root())?;
        let place: u32 = anim.place();
        if place >= entry.count {
            return None;
        }
        let name: StrId = self.widget_anim_names[(entry.first + place) as usize];
        if name == NO_STR { None } else { Some(name) }
    }

    pub fn str(&self, id: StrId) -> &str {
        &self.strings[id]
    }

    /// The rich text `id` names (`Value::VRich`).
    pub fn rich(&self, id: RichId) -> crate::rich::RichStr<'_> {
        self.rich_texts[id].as_rich_str()
    }

    pub fn intern(&mut self, s: &str) -> StrId {
        if self.strings.is_empty() {
            self.strings.push(std::borrow::Cow::Borrowed(""));
        }
        if let Some(i) = self.strings.iter().position(|x| x == s) {
            return StrId::from_index(i);
        }
        self.strings.push(std::borrow::Cow::Owned(s.to_string()));
        StrId::from_index(self.strings.len() - 1)
    }

    /// Copies every `page_transition` block of `from` into this page,
    /// with the anims its slots play. Returns the first block's name as
    /// this page knows it; `None` when `from` has no block.
    ///
    /// Needed so code gives a page one of gogo's own blocks that the
    /// page was not built with (`Runtime::set_page_transition`): the
    /// block is compiled once for the program, by itself, and each page
    /// that asks takes a copy of it. No page's file writes a line for
    /// it, and a page that never asks holds none.
    ///
    /// `from` is a page of blocks alone: every anim it has is a block's.
    /// A block names no box of a page: its steps are on the root, which
    /// is box 0 of every page.
    ///
    /// WARNING: call it once for a block. It does not look whether this
    /// page has a block of that name already.
    pub fn take_page_transitions(&mut self, from: &Page) -> Option<StrId> {
        let first_calc_step: usize = self.calc_steps.len();
        let calc_here = |calc: Calc| -> Calc {
            if calc.count == 0 {
                return Calc::NONE;
            }
            // More steps than a `Calc` can point at: the number is read as written.
            u16::try_from(first_calc_step + usize::from(calc.first)).map_or(Calc::NONE, |first| Calc { first, count: calc.count })
        };
        self.calc_steps.extend_from_slice(&from.calc_steps);
        for track in &from.anims {
            debug_assert!(track.node.index() == 0, "a step of a `page_transition` is on the page's root");
            let taken: AnimTrack = AnimTrack {
                anim: self.str_taken(from, track.anim),
                channel: self.str_taken(from, track.channel),
                easing: self.str_taken(from, track.easing),
                from: track.from.map(|value| self.value_taken(from, value)),
                to: self.value_taken(from, track.to),
                from_calc: calc_here(track.from_calc),
                to_calc: calc_here(track.to_calc),
                start_calc: calc_here(track.start_calc),
                ..*track
            };
            self.anims.push(taken);
        }
        for head in &from.anim_heads {
            let taken: AnimHead = AnimHead { anim: self.str_taken(from, head.anim), ..*head };
            self.anim_heads.push(taken);
        }
        let mut first: Option<StrId> = None;
        for block in &from.page_transitions {
            let mut taken: PageTransition = PageTransition { name: self.str_taken(from, block.name), ..*block };
            for plan in &mut taken.slots {
                plan.page_anim = self.str_taken(from, plan.page_anim);
                plan.item_anim = self.str_taken(from, plan.item_anim);
                if let Some(fly) = &mut plan.fly {
                    fly.anim = self.str_taken(from, fly.anim);
                    fly.easing = self.str_taken(from, fly.easing);
                }
            }
            first.get_or_insert(taken.name);
            self.page_transitions.push(taken);
        }
        first
    }

    /// The text `id` of `from`, as this page names it.
    fn str_taken(&mut self, from: &Page, id: StrId) -> StrId {
        if id == NO_STR { NO_STR } else { self.intern(from.str(id)) }
    }

    /// `value` of `from`, with the texts it names as this page names
    /// them. A step of a `page_transition` writes a number or a word.
    fn value_taken(&mut self, from: &Page, value: Value) -> Value {
        match value {
            Value::VIdent(word) => Value::VIdent(self.str_taken(from, word)),
            Value::VRef { name, opacity } => Value::VRef { name: self.str_taken(from, name), opacity },
            Value::VText { text, key } => Value::VText { text: self.str_taken(from, text), key },
            Value::VCall { .. } | Value::VList(..) | Value::VItem(_) | Value::VRich(_) => {
                debug_assert!(false, "a step of a `page_transition` writes no {value:?}");
                value
            }
            other => other,
        }
    }

    pub fn find(&self, name: &str) -> Option<NodeId> {
        self.nodes.iter().position(|n| n.name != NO_STR && self.str(n.name) == name).map(NodeId::from_index)
    }

    /// The direct children of `id`, in the file's order.
    #[inline]
    pub fn children(&self, id: NodeId) -> impl DoubleEndedIterator<Item = NodeId> + ExactSizeIterator + Clone {
        let (first, count) = self.nodes[id].children;
        (first..first + count).map(|at| self.child_at(at))
    }

    /// The child a place in `Node::children` names: the node of that number,
    /// for the children of a node lie side by side. On a page a hot reload
    /// gave other nodes, the one its list of children has there.
    #[inline]
    fn child_at(&self, at: u32) -> NodeId {
        #[cfg(feature = "hot-reload")]
        if let Some(reshaped) = &self.reshaped {
            return reshaped.children[at as usize];
        }
        NodeId(at)
    }

    /// The first child of `id`; `NO_NODE` for one with none.
    #[inline]
    fn first_child(&self, id: NodeId) -> NodeId {
        let (first, count) = self.nodes[id].children;
        if count > 0 { self.child_at(first) } else { NO_NODE }
    }

    /// The child of `parent` written after `child`; `NO_NODE` when `child`
    /// is its last one, or a row (`children` does not list rows).
    #[inline]
    fn child_after(&self, parent: NodeId, child: NodeId) -> NodeId {
        let (first, count) = self.nodes[parent].children;
        #[cfg(feature = "hot-reload")]
        if let Some(reshaped) = &self.reshaped {
            let run: &[NodeId] = &reshaped.children[first as usize..(first + count) as usize];
            return run.iter().position(|node| *node == child).and_then(|at| run.get(at + 1)).copied().unwrap_or(NO_NODE);
        }
        if child.0 + 1 >= first && child.0 + 1 < first + count { NodeId(child.0 + 1) } else { NO_NODE }
    }

    /// The root `clone_subtree` gives its next copy: past the last node.
    #[inline]
    fn next_row_root(&mut self) -> NodeId {
        #[cfg(feature = "hot-reload")]
        if let Some(root) = self.reshaped.as_mut().and_then(|reshaped| reshaped.next_row.take()) {
            return root;
        }
        NodeId::from_index(self.nodes.len())
    }

    /// The `Node::children` of a copy that lies `delta` ids after its
    /// template.
    #[inline]
    fn children_of_copy(&mut self, (first, count): (u32, u32), delta: u32) -> (u32, u32) {
        #[cfg(feature = "hot-reload")]
        if let Some(reshaped) = &mut self.reshaped {
            return reshaped.copy_children((first, count), delta);
        }
        (first + delta, count)
    }

    /// The `Node::children` of a hidden Check that lies `delta` ids after its
    /// place in the file (`attach_task_tail`).
    #[inline]
    fn children_of_tail(&mut self, (first, count): (u32, u32), delta: u32) -> (u32, u32) {
        #[cfg(feature = "hot-reload")]
        if let Some(reshaped) = &mut self.reshaped {
            let at: u32 = reshaped.children.len() as u32;
            reshaped.children.extend((first..first + count).map(|child| NodeId(child + delta)));
            return (at, count);
        }
        (first + delta, count)
    }

    /// Puts a node of a copy at `id`: the arena's end, or the free place of
    /// the row a hot reload makes again.
    #[inline]
    fn put_node(&mut self, id: NodeId, node: Node) {
        #[cfg(feature = "hot-reload")]
        if id.index() < self.nodes.len() {
            self.nodes[id] = node;
            return;
        }
        debug_assert_eq!(id.index(), self.nodes.len(), "a copy lands at the arena's end");
        self.nodes.push(node);
    }

    /// True when the file gives `node` a body: a child that is no Popup and no
    /// Menu.
    ///
    /// Needed where a Check, a Toggle or a Radio picks its look: with a
    /// body it draws the body, without one its native mark. A Popup
    /// written in it is what it opens, no part of its look.
    #[inline]
    pub fn has_body(&self, node: NodeId) -> bool {
        let (first, count) = self.nodes[node].children;
        count > 0 && (self.popups.is_empty() || (first..first + count).any(|at| !matches!(self.nodes[self.child_at(at)].kind, Kind::Popup | Kind::Menu)))
    }

    /// Every node id in arena order.
    pub fn node_ids(&self) -> impl DoubleEndedIterator<Item = NodeId> + ExactSizeIterator + Clone {
        (0..self.nodes.len()).map(NodeId::from_index)
    }

    /// The node at place `at` of the file's order: the nodes as the file
    /// declares them, then the rows made since. It is the order of the
    /// numbers, but on a page a hot reload gave other nodes: a new one is
    /// numbered after all others, wherever the file has it.
    ///
    /// Needed where the order shows: a Tree's written rows, the nodes in one
    /// seat, the moves of nodes inside each other.
    #[inline]
    pub(crate) fn node_in_order(&self, at: usize) -> NodeId {
        #[cfg(feature = "hot-reload")]
        if let Some(reshaped) = &self.reshaped && let Some(node) = reshaped.order.get(at) {
            return *node;
        }
        NodeId::from_index(at)
    }

    /// The place of `node` in the file's order (`node_in_order`).
    #[inline]
    pub(crate) fn place_in_order(&self, node: NodeId) -> usize {
        #[cfg(feature = "hot-reload")]
        if let Some(reshaped) = &self.reshaped && let Some(at) = reshaped.places.get(node.index()) {
            return *at as usize;
        }
        node.index()
    }

    /// Every node under `id` in the DECLARED tree (the file's nesting),
    /// parents before children, `id` itself left out. A walk over the
    /// `children` and the `declared_parent` links — no stack, no
    /// allocation — and never an index range: the arena is children-first,
    /// so `id+1..subtree_end` holds later siblings too (todo-bugs.md B37).
    /// A repeat's cloned rows are not declared under it (`children` does
    /// not list them); the placed walk is `Resolved::tree`.
    pub fn descendants(&self, id: NodeId) -> Descendants<'_> {
        Descendants { page: self, root: id, cur: self.first_child(id) }
    }

    /// The compiler's close of a placed subtree: `id`'s body is complete
    /// and the arena's end is one past its last descendant (the clone's
    /// range, `Node::subtree_end`).
    pub(crate) fn finish_subtree(&mut self, id: NodeId) {
        self.nodes[id].subtree_end = SubtreeEnd(self.nodes.len() as u32);
    }

    /// The parent that WROTE `n` — the file's nesting, seat moves ignored
    /// (`NO_NODE` for a root).
    ///
    /// Why a named accessor: a running page has two trees. The declared
    /// tree is this field; the placed tree is the same nodes after `when
    /// … x.seat = name` moves (`Resolved::placed_parent`). Layout, paint
    /// and input follow the placed tree, so a walk that reads the field
    /// bare picks the declared tree by accident — a seated button's taps,
    /// focus and clips then follow a parent it no longer sits in
    /// (todo-bugs B25). Every walk names its tree; this one is for the
    /// walks that ask "who authored this node" (a `when <name>` finds its
    /// control root, a row finds its List).
    #[inline]
    pub fn declared_parent(&self, n: impl NodeName) -> NodeId {
        self.declared_parent_by_id(n.node())
    }

    /// What `declared_parent` does, by the id of the node.
    fn declared_parent_by_id(&self, n: NodeId) -> NodeId {
        self.nodes[n].parent
    }

    /// `node`, then each node it is written in, out to the page's root.
    pub(crate) fn node_and_around(&self, node: NodeId) -> impl Iterator<Item = NodeId> + '_ {
        let is_some = |node: NodeId| (node != NO_NODE).then_some(node);
        std::iter::successors(is_some(node), move |at| is_some(self.declared_parent_by_id(*at)))
    }

    /// The `behavior toggle` line of the widget whose outermost box is
    /// `root`; `None` for any other box.
    pub(crate) fn switch(&self, root: NodeId) -> Option<&Behavior> {
        self.behaviors.iter().find(|behavior| behavior.root == root && behavior.payload == Payload::Bool)
    }

    /// Whether the thumb of the widget whose outermost box is `root` stands
    /// at the left at the widget's largest value
    /// (`AutoDriver::is_reversed`).
    pub(crate) fn is_reversed(&self, root: NodeId) -> bool {
        self.drivers.iter().any(|driver| driver.root == root && driver.is_reversed)
    }

    /// The box of a repeat's template that `node`, a box of a row, was copied
    /// from; every other box itself. A row is a copy of the whole template, in
    /// the same order.
    #[cfg(feature = "hot-reload")]
    pub(crate) fn in_template(&self, node: NodeId) -> NodeId {
        match self.row_around(node) {
            Some((row, template)) => NodeId::from_index(template.index() + node.index() - row.index()),
            None => node,
        }
    }

    /// The row of a repeat that `node` is in, with the template it is a copy of
    /// (a repeat in a row is refused, G9018). For a box of a template both are
    /// that template.
    ///
    /// Returns `None` for a box in no repeat.
    pub(crate) fn row_around(&self, node: NodeId) -> Option<(NodeId, NodeId)> {
        self.node_and_around(node).take_while(|at| at.index() != 0).find_map(|row| self.repeats.iter().find(|repeat| repeat.node == self.nodes[row].parent).map(|repeat| (row, repeat.template)))
    }

    /// Whether `node` is part of a repeat's template, which never shows: its rows
    /// are copies of it.
    pub fn is_in_template(&self, node: NodeId) -> bool {
        self.node_and_around(node).any(|at| self.repeats.iter().any(|repeat| repeat.template == at))
    }

    /// Whether `node` is `root` or sits anywhere under it in the DECLARED
    /// tree (see `declared_parent`; the placed one is
    /// `Resolved::placed_is_under`) — a parent walk, because the arena's
    /// index ranges are not subtrees (see `Node::subtree_end`). `NO_NODE`
    /// is under nothing.
    #[inline]
    pub fn is_under(&self, node: impl NodeName, root: impl NodeName) -> bool {
        self.is_under_by_id(node.node(), root.node())
    }

    /// What `is_under` does, by the id of the node.
    fn is_under_by_id(&self, node: NodeId, root: NodeId) -> bool {
        let mut n: NodeId = node;
        loop {
            if n == root {
                return true;
            }
            if n == NO_NODE || n.index() >= self.nodes.len() {
                return false;
            }
            n = self.nodes[n].parent;
        }
    }

    #[inline]
    pub fn node_props(&self, id: impl NodeName) -> &[Prop] {
        self.node_props_by_id(id.node())
    }

    /// What `node_props` does, by the id of the node.
    fn node_props_by_id(&self, id: NodeId) -> &[Prop] {
        let (first, count) = self.nodes[id].props;
        &self.props[first as usize..(first + count) as usize]
    }

    /// Whether the line of `node`, a Label, says where its words lie in its
    /// box: `horizontal_alignment=` when `is_sideways`, else
    /// `vertical_alignment=`. Such a Label is as large as its room: in a box
    /// of its words' own size the word would do nothing.
    ///
    /// Gotcha: a `when`'s and code's are not looked at.
    pub(crate) fn says_where_its_words_lie(&self, node: NodeId, is_sideways: bool) -> bool {
        self.prop_by_id(node, if is_sideways { PropKey::TextHalign } else { PropKey::TextValign }).is_some()
    }

    /// The base value of a prop on a node (no states applied).
    #[inline]
    pub fn prop(&self, id: impl NodeName, key: PropKey) -> Option<Value> {
        self.prop_by_id(id.node(), key)
    }

    /// What `prop` does, by the id of the node.
    fn prop_by_id(&self, id: NodeId, key: PropKey) -> Option<Value> {
        self.node_props(id).iter().rev().find(|p| p.key == key).map(|p| p.value)
    }

    /// The `accent` of a page whose file does not change it: the one code
    /// picked (`Runtime::set_accent`), else gogo's.
    ///
    /// Needed by the marks gogo draws itself (a Check's box, a dragged tab's
    /// mark). A page that changes it has its own as those kinds' `color`.
    pub(crate) fn default_accent(&self) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        self.accent.or_else(|| palette_color("accent"))
    }

    /// A theme value for the active variant, else the default.
    pub fn theme_value(&self, name: StrId, variant: StrId) -> Option<Value> {
        self.theme
            .iter()
            .filter(|t| t.name == name && t.variant == variant)
            .chain(self.theme.iter().filter(|t| t.name == name && t.variant == NO_STR))
            .map(|t| t.value)
            .next()
    }

    /// A `disabled` node dims like a built-in `when disabled opacity=N` at
    /// the bottom of the ladder: an authored `when disabled opacity=` on
    /// the node replaces it (`opacity=1` opts out). N is the theme's
    /// `disabled_opacity` (kept on the root kind's defaults), else 0.3.
    pub fn disabled_opacity(&self) -> f32 {
        match self.kind_default(Kind::View, PropKey::DisabledOpacity, NO_STR) {
            Some(Value::VNum(n)) => n,
            _ => DISABLED_OPACITY,
        }
    }

    /// A kind's default for `key`: an entry gated on the ACTIVE variant
    /// wins over an always-on one (GPAR88), and between two entries the
    /// LATER one wins — the page's theme over an included file's, the rule
    /// styles and widgets follow.
    pub fn kind_default(&self, kind: Kind, key: PropKey, variant: StrId) -> Option<Value> {
        let find = |want: StrId| {
            self.kind_defaults.iter().rev().filter(|d| d.kind == kind && d.variant == want).find_map(|d| {
                self.props[d.props.0 as usize..(d.props.0 + d.props.1) as usize].iter().rev().find(|p| p.key == key).map(|p| p.value)
            })
        };
        if variant != NO_STR && let Some(v) = find(variant) {
            return Some(v);
        }
        find(NO_STR)
    }

    pub fn list(&self, v: Value) -> &[Value] {
        match v {
            Value::VList(first, count) => &self.values[first as usize..(first + count) as usize],
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every property word is read somewhere (or says why not in
    /// `UNREAD_BY_DESIGN`) AND has a row in the per-kind table — a word
    /// with no row can never be written, a word with no reader is a silent
    /// drop.
    #[test]
    fn every_prop_key_is_read() {
        let readers = [include_str!("layout.rs"), include_str!("draw.rs"), include_str!("runtime.rs"), include_str!("input.rs"), include_str!("anim.rs"), include_str!("compile.rs"), include_str!("placement.rs"), include_str!("access.rs")];
        let mut unread: Vec<&str> = Vec::new();
        let mut homeless: Vec<&str> = Vec::new();
        for (word, key) in WORDS {
            let needle = format!("PropKey::{key:?}");
            // `compile.rs` reads a key when it matches on it outside `prop_key`
            // (the placement keys, Text, Wrap …); page.rs lines do not count.
            let read = readers.iter().any(|src| src.contains(&needle));
            let excused = UNREAD_BY_DESIGN.iter().any(|(k, _)| k == key);
            if !read && !excused {
                unread.push(word);
            }
            // A text theme's line is a home too: `list indent=24`.
            let is_text_theme_word: bool = TextPart::ALL.iter().any(|part| part.words().contains(key));
            if !KIND_WORDS.iter().any(|(_, k)| legal(*k, *key)) && !legal(Kind::Custom, *key) && !is_text_theme_word {
                homeless.push(word);
            }
        }
        assert!(unread.is_empty(), "prop keys nobody reads — read them or list them in UNREAD_BY_DESIGN: {unread:?}");
        assert!(homeless.is_empty(), "prop keys no kind and no text theme's line takes — give them a row in `kind_row`, or a part in `TextPart::words`: {homeless:?}");
    }
}

#[cfg(test)]
mod id_tests {
    use super::*;

    /// An id indexes a `Vec` and a slice by value; the raw number never
    /// shows outside this crate, so this is where the plumbing is pinned.
    #[test]
    fn ids_index_pools() {
        let v: Vec<u8> = vec![10, 20, 30];
        assert_eq!(v[NodeId::new(1)], 20);
        assert_eq!(v.as_slice()[StrId::from_index(2)], 30);
        let mut w: Vec<u8> = v.clone();
        w[KeyId::new(0)] = 7;
        assert_eq!(w[0], 7);
        assert_eq!(format!("{:?}", NodeId::new(3)), "NodeId::new(3)");
        let range: Vec<NodeId> = NodeId::range(NodeId::new(2), NodeId::new(5)).collect();
        assert_eq!(range, vec![NodeId::new(2), NodeId::new(3), NodeId::new(4)]);
        assert!(NodeId::new(2) < NO_NODE);
    }
}
