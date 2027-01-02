//! Hot reload: a page follows its `.gogo` file while the app runs.
//!
//! A host makes one [`Reloader`] and calls three things on it:
//!
//! ```ignore
//! // once, at start
//! let mut reload = Reloader::new(&ui::BUILD, Sources::dir("ui"));
//! // when a page opens
//! let mut page: Page = reload.open(&ui::settings::PAGE);
//! // before the page's frame
//! match reload.refresh(&mut page, &mut runtime) {
//!     Ok(true) => { /* the page shows its file again: drop what the host kept about its layout */ }
//!     Ok(false) => {}
//!     Err(why) => eprintln!("{why}"),
//! }
//! ```
//!
//! The promise: while reload is on, a page shows its file. A save the page
//! cannot show changes nothing on screen and says why, with the file and
//! the line.
//!
//! The switch is the cargo feature `hot-reload`, off by default. With it
//! off every call above is empty: `open` hands the page as built,
//! `refresh` does nothing, and the host's code never reaches the
//! compiler, so the linker leaves the compiler out of the program. The
//! host writes the same code for both.
//!
//! A node added, removed or moved in the file shows at once, and every
//! node keeps the number the host's code knows it by (`NAMES`,
//! `crate::reshape`). A handler name the program has no code for is let
//! through: its press does nothing until the program is built again.
//!
//! What a reload cannot change, each refused with its reason:
//! - a node gone that the host's code holds more of than its number (a
//!   list, a slider, a Surface, a child page's box), and a named one that
//!   is of another kind or another widget now;
//! - the nodes of a `repeat`'s row: the code finds a row's parts by their
//!   place in it;
//! - a Tab or a Radio added to a Tabs or a `choice` the code knows, or
//!   moved in it, and the panes of a Dock: the code reads a pick as the enum
//!   it was built with;
//! - the wiring of a signal (of a widget with code, a child page, the
//!   backdrop's page): the routing to it is written at build;
//! - a widget's `code` line added, taken out or changed: the program has
//!   the routing its build wrote for each widget's code, and no other;
//! - a `/key`, a `res://` picture or an `atlas` line the app was not built
//!   with: the program has no string, no pixels and no slice for it.
//!
//! The pieces the `Reloader` is made of are public for a host with a loop
//! of its own: [`recompile`], [`same_shape`], [`swap`] and
//! `Runtime::carried_to`. They need no feature.

use std::cell::RefCell;

use crate::compile::{BuiltNumbers, CompileOptions, Compiled, Loader, compile_keeping_numbers};
use crate::diag::{Diagnostic, Severity, has_errors};
#[cfg(feature = "hot-reload")]
use crate::input::Input;
use crate::locale::Keys;
use crate::new_numbers::NewNumbers;
use crate::page::{AtlasDecl, AtlasShape, BehaviorSpec, ImageKey, ImageSlice, Images, Kind, NodeId, Page, StaticPage};
use crate::runtime::Runtime;

/// Everything a reload needs to know about the build an app was made
/// from. `build_pages` writes one as the constant `BUILD`; a host hands
/// it whole to [`Reloader::new`].
///
/// Needed because a reloaded page must index the build's tables the way
/// the built pages do: a `VText` key, a picture id and an atlas slice id
/// are numbers into tables the running program already holds.
#[derive(Clone, Copy)]
pub struct BuildTables<'a> {
    /// The build's translation keys, `(name, English)` in id order.
    pub keys: &'a [(&'a str, &'a str)],
    /// The build's pictures in id order, as `IMAGES` holds them: the path
    /// a file names, and the file's bytes when the build embedded them.
    pub images: &'a [(&'a str, Option<&'a [u8]>)],
    /// The build's atlas slices, by `ImageKey::slice_index` (`SLICES`).
    pub slices: &'a [ImageSlice],
    /// Every `atlas` line of the build.
    pub atlases: &'a [BuiltAtlas<'a>],
    /// The host's own input behaviors (`CompileOptions::behaviors`).
    pub behaviors: &'a [BehaviorSpec],
    /// The build's `CompileOptions::require_keys`.
    pub require_keys: bool,
    /// The build's widgets with code, as (widget, its struct's path)
    /// (`CompileOptions::built_widget_code`).
    pub widgets_with_code: &'a [(&'a str, &'a str)],
    /// Every page of the build with the file it came from.
    pub pages: &'a [BuiltPage<'a>],
}

impl BuildTables<'_> {
    /// A build with nothing in it: no key, no picture, no page.
    pub const EMPTY: BuildTables<'static> = BuildTables { keys: &[], images: &[], slices: &[], atlases: &[], behaviors: &[], require_keys: false, widgets_with_code: &[], pages: &[] };
}

/// One page of a build: the file it was compiled from and what that file
/// said at build time.
#[derive(Clone, Copy)]
pub struct BuiltPage<'a> {
    /// The page's file as the `ui` folder names it (`effect_page.gogo`).
    /// Empty for a page gogo itself brings (the edit bar), which has no
    /// file to follow.
    pub file: &'a str,
    pub page: &'a StaticPage,
    /// The files its compile read through `uses`, as the files name them
    /// from the `ui` folder (`styles/theme.gogo`).
    pub uses: &'a [&'a str],
    /// The [`TextStamp`] of the file and of those files when the app was
    /// built. A reload compares it with the files as they are now, so a
    /// page whose files did not change is never compiled again.
    pub text: u64,
}

/// One `atlas` line of a build.
#[derive(Clone, Copy, Debug)]
pub struct BuiltAtlas<'a> {
    pub name: &'a str,
    /// What the line said, as a number (and what every other line of the
    /// build that declared the same atlas said). A reload takes an atlas
    /// as built, so its line must still say one of these.
    pub said: &'a [u64],
    pub shape: BuiltShape<'a>,
}

/// `page::AtlasShape` as a constant: the slices of one atlas.
#[derive(Clone, Copy, Debug)]
pub enum BuiltShape<'a> {
    /// `cell=WxH`: the cells in reading order.
    Grid(&'a [ImageKey]),
    /// Named slices, in the order written.
    Named(&'a [(&'a str, ImageKey)]),
    /// The whole picture.
    Whole(ImageKey),
}

/// A number for what a page's files say: the page's own text, then the
/// name and the text of every file it `uses`.
///
/// Needed so a reload knows, without compiling, whether a page's files
/// differ from what the page shows: the build writes the number into
/// `BUILD`, and the `Reloader` computes it again from the files. Line
/// endings do not count, so a checkout that turns `\n` into `\r\n` is not
/// a change.
pub struct TextStamp(u64);

impl TextStamp {
    /// A stamp over the page's own text.
    pub fn of(page_text: &str) -> TextStamp {
        let mut stamp = TextStamp(0xcbf2_9ce4_8422_2325);
        stamp.bytes(page_text.as_bytes());
        stamp
    }

    /// Adds one file the page `uses`: its name and its text, or `None`
    /// when the file is not there.
    pub fn used(&mut self, name: &str, text: Option<&str>) {
        self.mark(1);
        self.bytes(name.as_bytes());
        match text {
            Some(text) => {
                self.mark(2);
                self.bytes(text.as_bytes());
            }
            None => self.mark(3),
        }
    }

    pub fn finish(self) -> u64 {
        self.0
    }

    fn bytes(&mut self, bytes: &[u8]) {
        for b in bytes {
            if *b != b'\r' {
                self.0 = (self.0 ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3);
            }
        }
    }

    /// A byte no text holds, between two parts.
    fn mark(&mut self, part: u8) {
        self.0 = (self.0 ^ 0xff).wrapping_mul(0x0000_0100_0000_01b3);
        self.0 = (self.0 ^ part as u64).wrapping_mul(0x0000_0100_0000_01b3);
    }
}

/// The build's key and picture tables, as a compile writes into them.
fn tables_of(baked: &BuildTables<'_>) -> (RefCell<Keys>, RefCell<Images>) {
    let keys = RefCell::new(Keys::from_table(baked.keys));
    let mut images: Images = Images::from_names(baked.images.iter().map(|(name, _)| *name));
    images.slices = baked.slices.to_vec();
    images.atlases = baked
        .atlases
        .iter()
        .map(|a| {
            let shape: AtlasShape = match a.shape {
                BuiltShape::Grid(keys) => AtlasShape::Grid(keys.to_vec()),
                BuiltShape::Named(list) => AtlasShape::Named(list.iter().map(|(name, key)| (name.to_string(), *key)).collect()),
                BuiltShape::Whole(key) => AtlasShape::Whole(key),
            };
            AtlasDecl { name: a.name.to_string(), shape, origin: String::new(), said: a.said.to_vec() }
        })
        .collect();
    (keys, RefCell::new(images))
}

/// `recompile`, also handing back the files the compile read through
/// `uses`.
///
/// `keeps_word_lines`: see `CompileOptions`.
fn compile_against(source: &str, source_name: &str, loader: Loader<'_>, baked: &BuildTables<'_>, keeps_word_lines: bool) -> Result<Compiled, Vec<Diagnostic>> {
    let (keys, images): (RefCell<Keys>, RefCell<Images>) = tables_of(baked);
    let options = CompileOptions { behaviors: baked.behaviors, keys: Some(&keys), images: Some(&images), require_keys: baked.require_keys, source_name, refuse_new_keys_and_pictures: true, built_widget_code: Some(baked.widgets_with_code), keeps_word_lines, ..CompileOptions::default() };
    // Built page of this file: its strings and arrangements keep their
    // numbers, which program's code holds (`Anim`, `Theme`,
    // `Arrangement`, `<Widget>Arrangement`, `<Widget>Anim`).
    let built: Option<BuiltNumbers<'_>> = baked.pages.iter().find(|p| !p.file.is_empty() && p.file == source_name).map(|p| BuiltNumbers { strings: p.page.strings, arrangements: p.page.arrangements, nodes: p.page.nodes, widget_arrangement_names: p.page.widget_arrangement_names, widget_arrangements: p.page.widget_arrangements, widget_anim_names: p.page.widget_anim_names, widget_anims: p.page.widget_anims });
    let compiled = compile_keeping_numbers(source, loader, options, built);
    if has_errors(&compiled.diags) {
        return Err(compiled.diags.into_iter().filter(|d| d.severity == Severity::Error).collect());
    }
    Ok(compiled)
}

/// Compiles `source` (called `source_name` in diagnostics, e.g.
/// `effect_select.gogo`; `loader` reads its `uses` targets) so every key,
/// picture and atlas slice id in the result means what the built page's
/// does. `Err` = the errors, each at its line: the compiler's own, a
/// `/key` not in the build (G8004), a picture not in the build (G2021) or
/// an `atlas` line that is not the build's (G2022).
pub fn recompile(source: &str, source_name: &str, loader: Loader<'_>, baked: &BuildTables<'_>) -> Result<Page, Vec<Diagnostic>> {
    compile_against(source, source_name, loader, baked, false).map(|compiled| compiled.page)
}

/// Why two pages are not the same list of nodes (`same_shape`,
/// `Runtime::carried_to`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ShapeChange {
    /// A node was added or removed.
    Count { old: usize, new: usize },
    /// The node at `index` has another kind or name.
    Node { index: usize, old_kind: Kind, old_name: String, new_kind: Kind, new_name: String },
    /// The Surface `name` says another `draw=`.
    ///
    /// Needed because the program's code names a Surface with a type by
    /// its `draw=` (`PictureSurface`, `CommandSurface`), fixed when the
    /// program was built: with another `draw=` the code would go on
    /// filling the Surface the old way, and it would show nothing.
    Draw { name: String, old: crate::surface::SurfaceDraw, new: crate::surface::SurfaceDraw },
    /// The Surface `name` says another `depth=`.
    ///
    /// Needed because whether the program has a depth buffer was fixed
    /// when the program was built: a Surface that starts to say
    /// `depth=true` would draw into a pass that has none.
    Depth { name: String },
    /// The Radio `radio` sits in another choice, at another place among
    /// its radios, or in a choice that has another name.
    ///
    /// Needed because the program's code reads and writes a pick as the
    /// choice's enum, written when the program was built from the places
    /// of its radios: a tap would come as another radio's variant.
    Choice { radio: String },
    /// The row of `repeat` holds other nodes than the rows on screen.
    Row { repeat: String },
    /// The box `name` of a Document's `template` stands at another place among
    /// the template's boxes than when the program was built, or is gone.
    ///
    /// Needed because the program's code finds a box of a block's own row by
    /// that place (`RepeatNames::at`): it would write to another one.
    TemplateBox { name: String },
    /// `repeat` keys its rows another way than the rows on screen were
    /// keyed (another `by` field, or `by` added or removed).
    RowKey { repeat: String },
    /// The List of `repeat` gained or lost its rows' heights
    /// (`row_height=`): it makes rows for the items in view with them, and
    /// a row for each item without.
    RowHeight { repeat: String },
    /// The file names a handler the built page did not have, or one that
    /// carries another value, or wires a signal of a widget with code
    /// another way (`what` says which).
    ///
    /// Needed because the program's code matches the `Handler` it was
    /// built with, and the routing that hands a widget's code its signals
    /// was written at build: the line would do nothing.
    Handler { what: String },
    /// The file gained or lost its `backdrop` line (`has_now`: it has
    /// one now).
    ///
    /// Needed because the host program orders its pages by that line
    /// when a page opens or leaves: the page on screen would keep the
    /// order it was opened with.
    Backdrop { has_now: bool },
    /// The file's `backdrop` line names another box than the built page
    /// did (`in=`), or gained or lost the word.
    ///
    /// Needed because the host program finds the box when a page opens
    /// or leaves: the page on screen would keep its backdrop where it
    /// was.
    BackdropBox,
    /// The file's `backdrop` line names another page's file than the
    /// built page did (`page=`), or gained or lost the word.
    ///
    /// Needed because the program's code was built to hear that page's
    /// signals: the line would hear nothing.
    BackdropPage,
    /// The node `name` is gone, and the program's code holds more of it than
    /// its number: a list's rows, a slider's value, a picture it draws.
    ///
    /// Needed because the code goes on calling for it.
    Gone { kind: Kind, name: String },
    /// `name` is an instance of another widget than before.
    ///
    /// Needed because the program's code names its parts, which were those
    /// of the widget before.
    Widget { name: String, old: String, new: String },
    /// The Tab `tab` was added to a Tabs, or sits at another place in it.
    ///
    /// Needed because the program's code reads a pick as the enum of the
    /// tabs it was built with: it has no variant for one more, and a press
    /// on a moved one would come as another tab's.
    Tab { tab: String },
    /// The Dock `name` holds other panes or groups.
    ///
    /// Needed because the layout a person made is kept by them.
    Dock { name: String },
}

impl std::fmt::Display for ShapeChange {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ShapeChange::Count { old, new } => write!(f, "node count changed ({old} -> {new}): adding or removing a node needs a rebuild"),
            ShapeChange::Node { index, old_kind, old_name, new_kind, new_name } => {
                write!(f, "node {index} changed ({old_kind:?} `{old_name}` -> {new_kind:?} `{new_name}`): a changed node list needs a rebuild")
            }
            ShapeChange::Draw { name, old, new } => write!(f, "Surface `{name}` changed its `draw=` ({} -> {}): the program's code names it with a type by its `draw=`, so this needs a rebuild", old.word(), new.word()),
            ShapeChange::Depth { name } => write!(f, "Surface `{name}` changed its `depth=`: whether the program has a depth buffer is fixed when it is built, so this needs a rebuild"),
            ShapeChange::Choice { radio } => write!(f, "Radio `{radio}` moved to another choice or place, or its choice was renamed: the program's code reads a pick as the enum it was built with, so this needs a rebuild"),
            ShapeChange::Row { repeat } => write!(f, "the row of repeat `{repeat}` holds other nodes than the rows on screen: a changed node list needs a rebuild"),
            ShapeChange::TemplateBox { name } => write!(f, "box `{name}` of a Document's `template` has other boxes before it now, or is gone: the program's code finds it by its place, so this needs a rebuild"),
            ShapeChange::RowKey { repeat } => write!(f, "repeat `{repeat}` keys its rows another way than the rows on screen: a changed `by` needs a rebuild"),
            ShapeChange::RowHeight { repeat } => write!(f, "the rows of repeat `{repeat}` gained or lost their `row_height=`: the List makes its rows another way with it, so this needs a rebuild"),
            ShapeChange::Handler { what } => write!(f, "{what}: the program's code matches the handlers it was built with, so this needs a rebuild"),
            ShapeChange::Backdrop { has_now: true } => write!(f, "the file gained a `backdrop` line: the program orders its pages by it when a page opens, so this needs a rebuild"),
            ShapeChange::Backdrop { has_now: false } => write!(f, "the file lost its `backdrop` line: the program orders its pages by it when a page opens, so this needs a rebuild"),
            ShapeChange::BackdropBox => write!(f, "the file's `backdrop` line names another box (`in=`): the program finds the backdrop's box when a page opens, so this needs a rebuild"),
            ShapeChange::Gone { kind, name } if name.is_empty() => write!(f, "a {kind:?} is gone: the program's code holds more of it than its box, so this needs a rebuild"),
            ShapeChange::Gone { kind, name } => write!(f, "{kind:?} `{name}` is gone: the program's code still asks for it, so this needs a rebuild"),
            ShapeChange::Widget { name, old, new } => write!(f, "`{name}` is another widget now ({old} -> {new}): the program's code names the parts of the one before, so this needs a rebuild"),
            ShapeChange::Tab { tab } => write!(f, "Tab `{tab}` was added to a Tabs, or moved in it: the program's code reads a pick as the enum it was built with, so this needs a rebuild"),
            ShapeChange::Dock { name } => write!(f, "Dock `{name}` holds other panes: the layout a person made is kept by them, so this needs a rebuild"),
            ShapeChange::BackdropPage => write!(f, "the file's `backdrop` line names another page (`page=`): the program's code was built to hear that page's signals, so this needs a rebuild"),
        }
    }
}

/// The first node at which two pages differ in `from..to`, by kind or
/// name.
pub(crate) fn first_changed_node(old: &Page, new: &Page, from: usize, to: usize) -> Option<ShapeChange> {
    for index in from..to {
        let (a, b) = (&old.nodes[index], &new.nodes[index]);
        let (old_name, new_name) = (old.str(a.name), new.str(b.name));
        if a.kind != b.kind || old_name != new_name {
            return Some(ShapeChange::Node { index, old_kind: a.kind, old_name: old_name.to_string(), new_kind: b.kind, new_name: new_name.to_string() });
        }
        // A row's choice compares by its number too: a reload makes the
        // rows again in the order they were first made (`remake_rows`), and
        // each takes the number it had.
        if a.kind == Kind::Radio {
            let path_of = |page: &Page, node: &crate::page::Node| -> Option<String> { page.choices.get(usize::from(node.choice)).map(|c| page.str(c.path).to_string()) };
            if a.choice != b.choice || a.choice_place != b.choice_place || path_of(old, a) != path_of(new, b) {
                return Some(ShapeChange::Choice { radio: old_name.to_string() });
            }
        }
        if a.kind == Kind::Surface {
            let node: NodeId = NodeId::from_index(index);
            if let Err(change) = same_surface(old, node, new, node) {
                return Some(change);
            }
        }
    }
    None
}

/// Does the Surface `new_node` of `new` say the `draw=` and the `depth=`
/// that `old_node` of `old` does?
pub(crate) fn same_surface(old: &Page, old_node: NodeId, new: &Page, new_node: NodeId) -> Result<(), ShapeChange> {
    let name = || old.str(old.nodes[old_node].name).to_string();
    if let (Some(old_draw), Some(new_draw)) = (crate::surface::SurfaceDraw::of(old, old_node), crate::surface::SurfaceDraw::of(new, new_node)) && old_draw != new_draw {
        return Err(ShapeChange::Draw { name: name(), old: old_draw, new: new_draw });
    }
    if old.is_depth_surface(old_node) != new.is_depth_surface(new_node) {
        return Err(ShapeChange::Depth { name: name() });
    }
    Ok(())
}

/// Does the `page` block of both files say the same about the backdrop?
pub(crate) fn same_backdrop(old: &Page, new: &Page) -> Result<(), ShapeChange> {
    if old.has_backdrop != new.has_backdrop {
        return Err(ShapeChange::Backdrop { has_now: new.has_backdrop });
    }
    if old.backdrop_in != new.backdrop_in {
        return Err(ShapeChange::BackdropBox);
    }
    if old.str(old.backdrop_page) != new.str(new.backdrop_page) {
        return Err(ShapeChange::BackdropPage);
    }
    Ok(())
}

/// Do two pages DECLARE the same node list — count, kinds and names in
/// order? A host's `NAMES` are indices into that list; a reload may change
/// anything else.
///
/// Only the nodes a page's file declared are compared. The rows a running
/// page added (`set_items`, `set_count`) are not the file's; they are
/// made again and checked when the state is carried over
/// (`Runtime::carried_to`).
///
/// Returns `Err` naming the first node that differs.
pub fn same_shape(old: &Page, new: &Page) -> Result<(), ShapeChange> {
    same_backdrop(old, new)?;
    let (old_count, new_count) = (old.file_node_count(), new.file_node_count());
    if old_count != new_count {
        return Err(ShapeChange::Count { old: old_count, new: new_count });
    }
    match first_changed_node(old, new, 0, old_count) {
        Some(change) => Err(change),
        None => Ok(()),
    }
}

/// Do two pages name the same handlers? Every handler name of `new`
/// (with the value its variant carries) is one `old` has, and the wiring
/// of each widget with code's signals (a handler under a signal's name,
/// on the instance's root) is the same.
///
/// Returns `Err` naming the first handler that differs.
pub fn same_handlers(old: &Page, new: &Page) -> Result<(), ShapeChange> {
    let named = |page: &Page| -> Vec<(String, crate::page::HandlerValue)> {
        page.handlers
            .iter()
            .filter_map(|h| match h.action {
                crate::page::Action::Named(id) | crate::page::Action::Emit(id) => Some((page.str(id).to_string(), h.value)),
                _ => None,
            })
            .collect()
    };
    let old_named = named(old);
    for (name, value) in named(new) {
        if !old_named.iter().any(|(n, v)| *n == name && *v == value) {
            let what: String = if old_named.iter().any(|(n, _)| *n == name) { format!("handler `{name}` carries another value") } else { format!("handler `{name}` is new") };
            return Err(ShapeChange::Handler { what });
        }
    }
    same_wiring(old, new)
}

/// Is every signal of `new` wired where `old` wires it, on two pages with one
/// list of nodes?
///
/// Returns `Err` naming the first node whose wiring differs.
fn same_wiring(old: &Page, new: &Page) -> Result<(), ShapeChange> {
    for node in (0..old.file_node_count().min(new.file_node_count())).map(NodeId::from_index) {
        same_signals(old, node, new, node)?;
    }
    Ok(())
}

/// Does the node `new_node` of `new` wire its signals where `old_node` of
/// `old` does? A signal is of a widget with code, of a child page or of the
/// backdrop's page; its wire is a handler whose event is no input's, on the
/// instance's root.
///
/// Needed because the routing of signals was written at build. One wired to
/// an action (`go`, `toggle`, `play`) is read from the page when it is
/// raised, so any action may take another's place; a handler name may not.
pub(crate) fn same_signals(old: &Page, old_node: NodeId, new: &Page, new_node: NodeId) -> Result<(), ShapeChange> {
    let wires = |page: &Page, node: NodeId| -> Vec<String> {
        let (first, count): (u32, u32) = page.nodes[node].handlers;
        page.handlers[first as usize..(first + count) as usize]
            .iter()
            .filter(|h| !crate::compile::is_event_word(page.str(h.event)))
            .map(|h| {
                let target: Option<&str> = match h.action {
                    crate::page::Action::Named(id) | crate::page::Action::Emit(id) => Some(page.str(id)),
                    _ => None,
                };
                format!("{} {:?} {:?}", page.str(h.event), target, h.value)
            })
            .collect()
    };
    if wires(old, old_node) == wires(new, new_node) {
        return Ok(());
    }
    Err(ShapeChange::Handler { what: format!("the signals of `{}` are wired another way", old.str(old.nodes[old_node].name)) })
}

/// Why a saved file is not on screen.
#[derive(Clone, Debug, PartialEq)]
pub enum Why {
    /// The file does not compile, or names a key, a picture or an atlas
    /// the app was not built with: each error at its line.
    Errors(Vec<Diagnostic>),
    /// The node list changed.
    Shape(ShapeChange),
    /// The rows on screen cannot be filled through the file's new row:
    /// the message `set_items` gives for the same items.
    Items(String),
}

/// A save a page could not show: the file, and why.
#[derive(Clone, Debug, PartialEq)]
pub struct Refused {
    /// The page's file, as the `ui` folder names it.
    pub file: String,
    pub why: Why,
    /// The page's file, or one it `uses`, says something nobody saved yet
    /// (`Reloader::set_text`): who types it is not done.
    pub is_typed: bool,
}

/// The errors a save gets from the program that runs, not from its own text:
/// a key, a picture, an `atlas` line or a widget's `code` line that the
/// program was not built with (`Why::Errors`).
const ERRORS_OF_THE_BUILD: [&str; 5] = ["G8001", "G8004", "G2021", "G2022", "G5011"];

impl Refused {
    /// Whether the save shows once the program is built again. `false`: the
    /// file has a mistake, and a build of it fails too.
    ///
    /// Needed by a program that tells the person what to do about the save:
    /// build, or fix the file.
    ///
    /// Gotcha: another English text under a key the program knows (G8001)
    /// counts as one to build, though a build refuses it when a second file
    /// still has the text of before.
    pub fn needs_build(&self) -> bool {
        match &self.why {
            Why::Errors(errors) => errors.iter().all(|error| ERRORS_OF_THE_BUILD.contains(&error.code.as_str())),
            Why::Shape(_) | Why::Items(_) => true,
        }
    }
}

impl std::fmt::Display for Refused {
    /// One line per problem, the file first: `effect_page.gogo:41: error
    /// G0057: <message>` for an error at a line (`Diagnostic::to_text`),
    /// `effect_page.gogo: <reason>` for the rest.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.why {
            Why::Errors(errors) => {
                for (i, d) in errors.iter().enumerate() {
                    if i > 0 {
                        writeln!(f)?;
                    }
                    // A line of a `uses` file is named with that file.
                    write!(f, "{}", d.to_text(&self.file))?;
                }
                Ok(())
            }
            Why::Shape(change) => write!(f, "{}: {change}", self.file),
            Why::Items(why) => write!(f, "{}: {why}", self.file),
        }
    }
}

/// Puts a freshly compiled `fresh` in the place of `page`, with the
/// runtime's state carried over: the screen stays where it was and only
/// what the file says changes.
///
/// On `Err` nothing changed: `page` and `runtime` are as they were.
pub fn swap(page: &mut Page, runtime: &mut Runtime, mut fresh: Page) -> Result<(), Why> {
    same_shape(page, &fresh).map_err(Why::Shape)?;
    same_handlers(page, &fresh).map_err(Why::Shape)?;
    let carried: Runtime = runtime.carried_to(page, &mut fresh)?;
    put_in_place(page, runtime, fresh, carried, &NewNumbers::same());
    Ok(())
}

/// Puts `fresh` and its runtime `carried` in the place of `page` and `runtime`,
/// with the long texts code wrote (`Runtime::take_texts`).
fn put_in_place(page: &mut Page, runtime: &mut Runtime, mut fresh: Page, mut carried: Runtime, numbers: &NewNumbers) {
    carried.take_texts(&mut fresh, runtime, page, numbers);
    (*page, *runtime) = (fresh, carried);
}

/// Shows `fresh`, a new compile of the file `page` shows, with its own numbers
/// for the nodes, and the runtime's and the input's state brought to them, node
/// by node: the scroll of a list, a typed text with its caret, the rows, the
/// tab that is picked, a text code wrote. The same node has the same name, or,
/// with none, the same place and kind.
///
/// Needed when the program's code is made anew with the file while it runs: its
/// `NAMES` are the numbers of `fresh`. Nothing is refused, as the code is new:
/// a node of another kind than before starts as the file says, and rows that do
/// not fit their new template are gone until the code gives them again.
///
/// Returns the new numbers, for what else the host keeps by node.
///
/// Gotcha: a press that is held ends here, and an open Menu closes.
#[cfg(feature = "hot-reload")]
pub fn renumber(page: &mut Page, runtime: &mut Runtime, input: &mut Input, mut fresh: Page) -> NewNumbers {
    // Of the boxes of the page before: nothing hears of it any more.
    let _ = (input.cancel_press(page, runtime), input.unhover(page, runtime));
    fresh.leave_room_of(page);
    let mut numbers: NewNumbers = crate::reshape::new_numbers(page, &fresh);
    let mut carried: Runtime = runtime.carried_by(page, &mut fresh, &mut numbers).expect("with other numbers nothing is refused");
    input.renumber(&numbers, &fresh, &mut carried);
    put_in_place(page, runtime, fresh, carried, &numbers);
    numbers
}

/// Shows `fresh`, a new compile of the file `page` shows, in its place: what
/// [`Reloader::refresh`] does for a page the app was built with. A node the file gained shows, one it lost is gone, and every other
/// keeps its number, for the program's code.
///
/// A handler name the program has no code for is let through: the node that
/// names it shows, and its press does nothing until the program is built
/// again.
///
/// Returns `Err` when the program's code would not hold for the new page:
/// nothing changed then.
#[cfg(feature = "hot-reload")]
fn bring_in_step(page: &mut Page, runtime: &mut Runtime, fresh: Page) -> Result<(), Why> {
    let mut shown: Page = numbered_as(page, fresh).map_err(Why::Shape)?;
    let carried: Runtime = runtime.carried_to(page, &mut shown)?;
    put_in_place(page, runtime, shown, carried, &NewNumbers::same());
    Ok(())
}

/// `fresh`, a new compile of the file `page` shows, with the numbers of
/// `page`'s nodes (`bring_in_step`), its rows not made yet.
#[cfg(feature = "hot-reload")]
fn numbered_as(page: &Page, fresh: Page) -> Result<Page, ShapeChange> {
    // A page that shows a text's tasks has nodes among its rows that no file
    // and no repeat has: their numbers stay free.
    let has_checks: bool = page.task_tail.nodes.is_empty() && !fresh.task_tail.nodes.is_empty();
    if !page.is_reshaped() && !has_checks && same_shape(page, &fresh).is_ok() {
        same_wiring(page, &fresh)?;
        return Ok(fresh);
    }
    crate::reshape::numbered_as(page, fresh)
}

/// Which file a page follows and which text of it the page shows.
/// Written by the [`Reloader`], and by `Page::from_static`, which notes
/// the built page a copy was made from; a page compiled at run time
/// follows no file until it is handed over (`Reloader::follow`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Follows {
    /// Where the built page this copy was made from sits in the program
    /// (`Page::from_static`); 0 = not made from one. The reloader finds
    /// the page's file by it at the page's first `refresh`.
    #[cfg_attr(not(feature = "hot-reload"), allow(dead_code))]
    built_at: usize,
    /// The file's place in the reloader's list, plus one; 0 = no file.
    #[cfg_attr(not(feature = "hot-reload"), allow(dead_code))]
    file: u32,
    /// The [`TextStamp`] of the text the page shows.
    #[cfg_attr(not(feature = "hot-reload"), allow(dead_code))]
    text: u64,
    /// The reloader's change count when the page was last compared with
    /// its file.
    #[cfg_attr(not(feature = "hot-reload"), allow(dead_code))]
    seen: u32,
    /// The last save of the file could not be shown.
    #[cfg_attr(not(feature = "hot-reload"), allow(dead_code))]
    is_refused: bool,
}

impl Follows {
    /// For a copy of the built page `built`.
    pub(crate) fn of_built(built: &StaticPage) -> Follows {
        Follows { built_at: built as *const StaticPage as usize, ..Follows::default() }
    }

    /// Has the page's next `refresh` compare it with its file, though no
    /// change was counted since its last.
    ///
    /// Needed by a host that hands its open pages to a new reloader, of
    /// another folder: that one counts its changes from the start again,
    /// so a page may hold the very count it is at, and would miss the
    /// other folder's text.
    pub fn compare_again(&mut self) {
        // 0: never compared. A reloader's count starts at 1.
        self.seen = 0;
    }
}

/// Where a reload reads `.gogo` text from.
#[derive(Clone)]
pub struct Sources {
    #[cfg(feature = "hot-reload")]
    kind: live::Kind,
    /// What a file says before anybody saved it, by its name
    /// (`Reloader::set_text`).
    #[cfg(feature = "hot-reload")]
    typed: std::sync::Arc<std::collections::BTreeMap<String, String>>,
}

impl Sources {
    /// A folder of `.gogo` files: on a PC the project's own `ui` folder
    /// (saving in the editor is all it takes), on a phone a folder a
    /// script copies the files into. The reloader watches the folder's
    /// file times on a thread of its own.
    #[inline(always)]
    pub fn dir(path: impl Into<std::path::PathBuf>) -> Sources {
        #[cfg(feature = "hot-reload")]
        {
            Sources { kind: live::Kind::Dir(path.into()), typed: Default::default() }
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            let _ = path;
            Sources {}
        }
    }

    /// A function that reads one file by the name a page writes it
    /// (`settings.gogo`, `styles/theme.gogo`); `None` = no such file. For
    /// text that comes over a socket or from an editor. Nothing is
    /// watched: the host calls [`Reloader::mark_changed`] when text
    /// arrived.
    #[inline(always)]
    pub fn read_with(read: impl Fn(&str) -> Option<String> + Send + Sync + 'static) -> Sources {
        #[cfg(feature = "hot-reload")]
        {
            Sources { kind: live::Kind::Read(std::sync::Arc::new(read)), typed: Default::default() }
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            let _ = read;
            Sources {}
        }
    }
}

impl std::fmt::Debug for Sources {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        #[cfg(feature = "hot-reload")]
        {
            match &self.kind {
                live::Kind::Dir(dir) => write!(f, "Sources::dir({})", dir.display()),
                live::Kind::Read(_) => write!(f, "Sources::read_with(..)"),
            }
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            write!(f, "Sources (hot reload is not compiled in)")
        }
    }
}

/// Keeps pages in step with their files. See the module's own words for
/// the three calls; every call is empty without the `hot-reload` feature.
pub struct Reloader {
    #[cfg(feature = "hot-reload")]
    live: Option<Box<live::Live>>,
}

impl std::fmt::Debug for Reloader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Reloader({})", if self.is_on() { "on" } else { "off" })
    }
}

impl Reloader {
    /// A reloader that follows no file: `open` hands the page as built
    /// and `refresh` does nothing. For a run that must not see a page
    /// change under it (a test, a store build that keeps the feature on).
    #[inline(always)]
    pub fn off() -> Reloader {
        Reloader {
            #[cfg(feature = "hot-reload")]
            live: None,
        }
    }

    /// A reloader for an app built with `build_pages`: `build` is the
    /// generated `BUILD`, `sources` where the page files are read from
    /// while the app runs.
    #[inline(always)]
    pub fn new(build: &'static BuildTables<'static>, sources: Sources) -> Reloader {
        #[cfg(feature = "hot-reload")]
        {
            Reloader { live: Some(Box::new(live::Live::new(Some(build), sources, live::HostWords::default()))) }
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            let _ = (build, sources);
            Reloader {}
        }
    }

    /// A reloader for an app that compiles its pages when it starts and
    /// finds its nodes by name (`Page::find`): no build, so no number is
    /// fixed. Such a page is handed over with [`Reloader::follow`], and a
    /// reload may change anything in it.
    #[inline(always)]
    pub fn files(sources: Sources) -> Reloader {
        #[cfg(feature = "hot-reload")]
        {
            Reloader { live: Some(Box::new(live::Live::new(None, sources, live::HostWords::default()))) }
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            let _ = sources;
            Reloader {}
        }
    }

    /// As [`Reloader::files`], for an app that compiles its pages with
    /// options of its own: every reload compiles a followed file with
    /// the behaviors and the `require_keys` of `options`, the options
    /// the app gives `compile_with` at start.
    ///
    /// Needed because a file that names a host's behavior compiles
    /// only when the compiler is told of it: a reloader that was not
    /// told refuses the first save of such a page.
    ///
    /// The key table, the picture table and the asset reader of
    /// `options` are not kept: they are lent for one compile. So a
    /// page with an `atlas` line still needs a build to reload.
    #[inline(always)]
    pub fn files_with(sources: Sources, options: CompileOptions<'_>) -> Reloader {
        #[cfg(feature = "hot-reload")]
        {
            Reloader { live: Some(Box::new(live::Live::new(None, sources, live::HostWords::of(&options)))) }
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            let _ = (sources, options);
            Reloader {}
        }
    }

    /// Takes in `build`, the program's pages built again while it runs. A page
    /// opened from here on is the new one, and an open one is compared with
    /// what its file says once its host asks (`Follows::compare_again`).
    ///
    /// Needed by a tool that puts new code and new pages into a program that
    /// runs: what a file said at the build is another text now, and a picture
    /// or a key a save was refused for may be there.
    #[inline(always)]
    pub fn take_build(&mut self, build: &'static BuildTables<'static>) {
        #[cfg(feature = "hot-reload")]
        {
            if let Some(live) = &mut self.live {
                live.take_build(build);
            }
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            let _ = build;
        }
    }

    /// Whether pages follow their files: the feature is compiled in and
    /// this reloader was not made by `off`.
    #[inline(always)]
    pub fn is_on(&self) -> bool {
        #[cfg(feature = "hot-reload")]
        {
            self.live.is_some()
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            false
        }
    }

    /// `wake` is called, on the reloader's thread, when a file in the
    /// watched folder changed.
    ///
    /// Needed because a host that sleeps while nothing moves draws no
    /// frame, so nothing would call `refresh`: `wake` asks the host's
    /// event loop for one.
    #[inline(always)]
    pub fn on_change(&mut self, wake: impl Fn() + Send + 'static) {
        #[cfg(feature = "hot-reload")]
        {
            if let Some(live) = &self.live {
                live.set_wake(Box::new(wake));
            }
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            let _ = wake;
        }
    }

    /// Tells the reloader that page text may have changed. A host with
    /// sources of its own (`Sources::read_with`) calls it when text
    /// arrived; a watched folder marks its own changes.
    #[inline(always)]
    pub fn mark_changed(&self) {
        #[cfg(feature = "hot-reload")]
        {
            if let Some(live) = &self.live {
                live.mark_changed();
            }
        }
    }

    /// From here on the file `name` (`settings.gogo`, `styles/theme.gogo`) says
    /// `text`, whatever the sources have: an editor has it, and nobody saved it
    /// yet. `None`: what the sources have again.
    ///
    /// Needed so a page changes at each letter that is typed in its file.
    ///
    /// Gotcha: a text that is typed is often no page for a moment. The page
    /// stays as it was then, and `Refused::is_typed` says so.
    #[inline(always)]
    pub fn set_text(&mut self, name: &str, text: Option<String>) {
        #[cfg(feature = "hot-reload")]
        {
            if let Some(live) = &mut self.live {
                live.set_text(name, text);
            }
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            let _ = (name, text);
        }
    }

    /// Whether a change was marked that `take_changed` has not handed out
    /// yet. A look, not a take: a host that parks its thread asks this
    /// between sleeps.
    #[inline(always)]
    pub fn has_pending_change(&self) -> bool {
        #[cfg(feature = "hot-reload")]
        {
            self.live.as_ref().is_some_and(|live| live.has_pending_change())
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            false
        }
    }

    /// Whether a change was marked since the last call: true once per
    /// change. For a host that refreshes its pages in one place when
    /// something changed; a host that calls `refresh` every frame does
    /// not need it.
    #[inline(always)]
    pub fn take_changed(&mut self) -> bool {
        #[cfg(feature = "hot-reload")]
        {
            self.live.as_mut().is_some_and(|live| live.take_changed())
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            false
        }
    }

    /// The page `built` as its file says NOW, when that file is in the
    /// sources and the program's code holds for it (`refresh`); else the
    /// page as built. A page opened this way follows its file
    /// (`refresh`).
    ///
    /// Needed so a page opened after an edit shows the edit, not the page
    /// of the last build. When the file cannot be shown the page as built
    /// is returned, and the page's next `refresh` returns why.
    ///
    /// A host that makes its pages with `Page::from_static` may leave
    /// them so: `refresh` takes such a page over the first time it sees
    /// it, and brings it in step with its file then.
    #[inline(always)]
    pub fn open(&mut self, built: &'static StaticPage) -> Page {
        #[cfg(feature = "hot-reload")]
        {
            if let Some(live) = &mut self.live {
                return live.open(built);
            }
        }
        Page::from_static(built)
    }

    /// Hands over a page the host compiled itself from `file` (as the
    /// sources name it): from now on `refresh` keeps it in step with that
    /// file. For a reloader made by [`Reloader::files`].
    #[inline(always)]
    pub fn follow(&mut self, page: &mut Page, file: &str) {
        #[cfg(feature = "hot-reload")]
        {
            if let Some(live) = &mut self.live {
                live.follow(page, file);
            }
        }
        #[cfg(not(feature = "hot-reload"))]
        {
            let _ = (page, file);
        }
    }

    /// Brings `page` in step with its file, when the file (or a file it
    /// `uses`) says something else than the page shows: compiles it,
    /// checks it against the build, carries the runtime's state over and
    /// swaps the page in. When nothing changed since the last call it
    /// costs one number compare, so a host may call it every frame.
    ///
    /// In a page of a built app a node the file gained shows and one it
    /// lost is gone, and every node keeps its number (the code's `NAMES`
    /// are numbers); see the module's words for what is refused. A page
    /// handed over with `follow` may change in any way, and starts fresh
    /// when its node list changed — the host then writes again what its
    /// code writes.
    ///
    /// Returns `Ok(true)` when the page shows its file again after this
    /// call (a new page is in, or the file went back to what the page
    /// shows after a refused save): the host drops what it kept about the
    /// page's layout and hides an error it showed. `Ok(false)` = nothing
    /// to do. `Err` = the save cannot be shown; nothing changed, and the
    /// same save is not reported again until another file changes.
    #[inline(always)]
    pub fn refresh(&mut self, page: &mut Page, runtime: &mut Runtime) -> Result<bool, Refused> {
        #[cfg(feature = "hot-reload")]
        {
            if let Some(live) = &mut self.live {
                return live.refresh(page, runtime);
            }
        }
        let _ = (page, runtime);
        Ok(false)
    }

    /// Where the boxes of `page` were written: compiles its file once more.
    /// `None`: it follows no file, or the file says something else than the
    /// page shows, as after a save with a mistake.
    ///
    /// Needed by a tool that goes from a box of a program that runs to the line
    /// that wrote it: a built page has each box's line and not its file.
    #[cfg(feature = "hot-reload")]
    pub fn written(&self, page: &Page) -> Option<WrittenPage> {
        self.live.as_ref()?.written(page)
    }

    /// Whether the page's files say what it shows. Not while one of them has a
    /// mistake: the page keeps their last good text, whose lines are others.
    #[cfg(feature = "hot-reload")]
    pub fn shows_its_files(&self, page: &Page) -> bool {
        self.live.as_ref().is_some_and(|live| live.shows_its_files(page))
    }

    /// Whether `written` is what this page shows now.
    #[cfg(feature = "hot-reload")]
    pub fn is_written_so(&self, page: &Page, written: &WrittenPage) -> bool {
        written.follows == (page.follows.file, page.follows.text)
    }
}

/// Where the boxes of a page were written (`Reloader::written`).
#[cfg(feature = "hot-reload")]
pub struct WrittenPage {
    /// The page's file, as the `ui` folder names it.
    pub file: String,
    /// The file as compiled again, with where each box was written. It numbers
    /// the boxes in its own order (`node`).
    pub compiled: Compiled,
    numbers: NewNumbers,
    /// `Follows::file` and `Follows::text` of the page.
    follows: (u32, u64),
}

#[cfg(feature = "hot-reload")]
impl WrittenPage {
    /// Which box of `compiled` the box `node` of `page` is: of a row that of the
    /// template it was copied from. `None`: the page made it itself.
    pub fn node(&self, page: &Page, node: NodeId) -> Option<NodeId> {
        self.numbers.of(page.in_template(node))
    }
}

#[cfg(feature = "hot-reload")]
mod live {
    use std::collections::BTreeMap;
    use std::path::{Path, PathBuf};
    use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
    use std::sync::{Arc, Mutex};
    use std::time::{Duration, SystemTime};

    use super::{BuildTables, BuiltPage, Follows, Refused, Sources, TextStamp, Why, WrittenPage, bring_in_step, compile_against, numbered_as, same_shape};
    use crate::compile::{Compiled, CompileOptions, compile_with};
    use crate::diag::{Severity, has_errors};
    use crate::new_numbers::NewNumbers;
    use crate::page::{BehaviorSpec, Page, StaticPage};
    use crate::runtime::Runtime;

    /// How often a watched folder's file times are read.
    const POLL: Duration = Duration::from_millis(250);

    /// How long after its save a file's text is compared too.
    const FRESH: Duration = Duration::from_secs(2);

    /// The watching thread's name. It is also how a store build is
    /// checked: this text is in a program only when hot reload was
    /// compiled in.
    const WATCH_THREAD: &str = "gogo-reload-watch";

    /// Reads a file by its name; `None` when there is none.
    type ReadFile = dyn Fn(&str) -> Option<String> + Send + Sync;

    #[derive(Clone)]
    pub(super) enum Kind {
        Dir(PathBuf),
        Read(Arc<ReadFile>),
    }

    impl Sources {
        fn read(&self, rel: &str) -> Option<String> {
            if let Some(text) = self.typed.get(rel) {
                return Some(text.clone());
            }
            match &self.kind {
                Kind::Dir(dir) => std::fs::read_to_string(dir.join(rel)).ok(),
                Kind::Read(read) => read(rel),
            }
        }
    }

    /// What the watching thread and the reloader share.
    struct Changes {
        /// Goes up by one for every change noticed or marked.
        count: AtomicU32,
        /// Set when the reloader is dropped: the thread ends.
        stop: AtomicBool,
        wake: Mutex<Option<Box<dyn Fn() + Send>>>,
    }

    /// What a look at one file kept: its save time and length, and a
    /// number for its text while the save is fresh.
    ///
    /// Needed because a save time moves in steps of the system clock (up
    /// to 16 ms on Windows): two saves of the same length inside one step
    /// leave the time and the length as they were. A file saved in the
    /// last `FRESH` is read, so the second save is seen by its text; an
    /// older file is only asked for its time, which costs no read.
    #[derive(Clone, Copy)]
    struct Seen {
        saved: SystemTime,
        len: u64,
        text: Option<u64>,
    }

    /// Every `.gogo` file under a folder, as the last look found it.
    struct DirWatch {
        dir: PathBuf,
        seen: BTreeMap<PathBuf, Seen>,
    }

    impl DirWatch {
        /// A watch that already knows the folder as it is now, so what is
        /// there at the start is not a change.
        fn primed(dir: PathBuf) -> DirWatch {
            let mut seen = BTreeMap::new();
            look(&dir, &mut seen);
            DirWatch { dir, seen }
        }

        /// Whether a `.gogo` file appeared, vanished or was saved since
        /// the last look. A folder that is not there reads as empty.
        fn has_changed(&mut self) -> bool {
            let mut now = BTreeMap::new();
            look(&self.dir, &mut now);
            let changed: bool = now.len() != self.seen.len()
                || now.iter().any(|(path, new)| match self.seen.get(path) {
                    None => true,
                    Some(old) => old.saved != new.saved || old.len != new.len || matches!((old.text, new.text), (Some(a), Some(b)) if a != b),
                });
            self.seen = now;
            changed
        }
    }

    fn look(dir: &Path, out: &mut BTreeMap<PathBuf, Seen>) {
        let Ok(entries) = std::fs::read_dir(dir) else { return };
        for entry in entries.flatten() {
            let path: PathBuf = entry.path();
            if path.is_dir() {
                look(&path, out);
            } else if path.extension().is_some_and(|e| e == "gogo") {
                let Ok(meta) = entry.metadata() else { continue };
                let Ok(saved) = meta.modified() else { continue };
                // A save time ahead of the clock counts by its distance
                // too: a folder copied from another machine may be hours
                // ahead, and is then not read on every look.
                let is_fresh: bool = match saved.elapsed() {
                    Ok(age) => age < FRESH,
                    Err(ahead) => ahead.duration() < FRESH,
                };
                let text: Option<u64> = if is_fresh { std::fs::read(&path).ok().map(|bytes| bytes.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x0000_0100_0000_01b3))) } else { None };
                out.insert(path, Seen { saved, len: meta.len(), text });
            }
        }
    }

    /// One page file the reloader keeps pages in step with.
    struct File {
        /// As the sources name it (`effect_page.gogo`).
        name: String,
        /// The files its last compile read through `uses`.
        uses: Vec<String>,
        /// The page as built with the stamp of its text at build time;
        /// `None` for a page the host compiled itself (`follow`).
        built: Option<(&'static StaticPage, u64)>,
        /// The last compile of the file, by the stamp of the text it
        /// read. Every page that follows the file takes its copy from
        /// here, so one save is compiled once.
        latest: Option<(u64, Result<Page, Why>)>,
    }

    impl File {
        fn of_built(page: &BuiltPage<'static>) -> File {
            File { name: page.file.to_string(), uses: page.uses.iter().map(|used| used.to_string()).collect(), built: Some((page.page, page.text)), latest: None }
        }
    }

    /// What an app that compiles its own pages told the compiler, in
    /// lists the reloader owns.
    ///
    /// Needed because `CompileOptions` borrows its lists for one compile,
    /// and the reloader compiles again at every save.
    #[derive(Default)]
    pub(super) struct HostWords {
        behaviors: Vec<BehaviorSpec>,
        require_keys: bool,
    }

    impl HostWords {
        pub(super) fn of(options: &CompileOptions<'_>) -> HostWords {
            HostWords { behaviors: options.behaviors.to_vec(), require_keys: options.require_keys }
        }
    }

    pub(super) struct Live {
        build: Option<&'static BuildTables<'static>>,
        /// The options of an app with no build (`Reloader::files_with`).
        host: HostWords,
        sources: Sources,
        changes: Arc<Changes>,
        /// The change count `take_changed` last handed out.
        taken: u32,
        files: Vec<File>,
    }

    impl Drop for Live {
        fn drop(&mut self) {
            self.changes.stop.store(true, Ordering::Release);
        }
    }

    impl Live {
        pub(super) fn new(build: Option<&'static BuildTables<'static>>, sources: Sources, host: HostWords) -> Live {
            let changes = Arc::new(Changes { count: AtomicU32::new(1), stop: AtomicBool::new(false), wake: Mutex::new(None) });
            if let Kind::Dir(dir) = &sources.kind {
                let mut watch: DirWatch = DirWatch::primed(dir.clone());
                let shared: Arc<Changes> = changes.clone();
                // A thread that cannot start leaves a reloader that
                // follows marked changes only (`mark_changed`).
                let _ = std::thread::Builder::new().name(WATCH_THREAD.into()).spawn(move || {
                    loop {
                        std::thread::sleep(POLL);
                        if shared.stop.load(Ordering::Acquire) {
                            break;
                        }
                        if watch.has_changed() {
                            shared.count.fetch_add(1, Ordering::AcqRel);
                            if let Some(wake) = shared.wake.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
                                wake();
                            }
                        }
                    }
                });
            }
            let files: Vec<File> = build.map_or(Vec::new(), |b| b.pages.iter().map(File::of_built).collect());
            Live { build, host, sources, changes, taken: 1, files }
        }

        /// Each file keeps its place in the list: open pages name it
        /// (`Follows::file`).
        pub(super) fn take_build(&mut self, build: &'static BuildTables<'static>) {
            self.build = Some(build);
            for page in build.pages {
                let file: File = File::of_built(page);
                match self.files.iter_mut().find(|file| file.built.is_some_and(|(built, _)| std::ptr::eq(built, page.page))) {
                    Some(had) => *had = file,
                    None => self.files.push(file),
                }
            }
        }

        pub(super) fn set_wake(&self, wake: Box<dyn Fn() + Send>) {
            *self.changes.wake.lock().unwrap_or_else(|e| e.into_inner()) = Some(wake);
        }

        pub(super) fn set_text(&mut self, name: &str, text: Option<String>) {
            if self.sources.typed.get(name) == text.as_ref() {
                return;
            }
            let typed: &mut BTreeMap<String, String> = Arc::make_mut(&mut self.sources.typed);
            match text {
                Some(text) => typed.insert(name.to_string(), text),
                None => typed.remove(name),
            };
            self.mark_changed();
        }

        /// Whether nobody saved yet what file `at`, or a file it `uses`, says.
        fn is_typed(&self, at: usize) -> bool {
            let file: &File = &self.files[at];
            file.uses.iter().chain([&file.name]).any(|name| self.sources.typed.contains_key(name))
        }

        pub(super) fn mark_changed(&self) {
            self.changes.count.fetch_add(1, Ordering::AcqRel);
        }

        fn count(&self) -> u32 {
            self.changes.count.load(Ordering::Acquire)
        }

        pub(super) fn has_pending_change(&self) -> bool {
            self.count() != self.taken
        }

        pub(super) fn take_changed(&mut self) -> bool {
            let count: u32 = self.count();
            let changed: bool = count != self.taken;
            self.taken = count;
            changed
        }

        /// The stamp of what file `at` and the files it `uses` say now;
        /// `None` when the page's own file is not in the sources.
        fn stamp_now(&self, at: usize) -> Option<u64> {
            let file: &File = &self.files[at];
            if file.name.is_empty() {
                return None;
            }
            let text: String = self.sources.read(&file.name)?;
            let mut stamp = TextStamp::of(&text);
            for used in &file.uses {
                stamp.used(used, self.sources.read(used).as_deref());
            }
            Some(stamp.finish())
        }

        /// Compiles file `at` unless its last compile read the same text
        /// (`now`). Returns the stamp the compile stands for: `now`, or
        /// another number when the file's `uses` lines changed.
        fn compile(&mut self, at: usize, now: u64) -> u64 {
            if let Some((stamp, _)) = &self.files[at].latest && *stamp == now {
                return now;
            }
            let name: String = self.files[at].name.clone();
            let Some(text) = self.sources.read(&name) else { return now };
            let sources: Sources = self.sources.clone();
            let loader = move |rel: &str| sources.read(rel);
            let (result, uses): (Result<Page, Why>, Option<Vec<String>>) = match (self.build, self.files[at].built.is_some()) {
                (Some(build), true) => match compile_against(&text, &name, &loader, build, false) {
                    Ok(compiled) => (Ok(compiled.page), Some(compiled.uses)),
                    Err(errors) => (Err(Why::Errors(errors)), None),
                },
                // A page the host compiled itself: no build to index, so
                // the file may name any key and any picture, and it is
                // compiled with the words the host told of.
                _ => {
                    let options = CompileOptions { source_name: &name, behaviors: &self.host.behaviors, require_keys: self.host.require_keys, ..CompileOptions::default() };
                    let compiled = compile_with(&text, &loader, options);
                    if has_errors(&compiled.diags) {
                        (Err(Why::Errors(compiled.diags.into_iter().filter(|d| d.severity == Severity::Error).collect())), Some(compiled.uses))
                    } else {
                        (Ok(compiled.page), Some(compiled.uses))
                    }
                }
            };
            if let Some(uses) = uses {
                self.files[at].uses = uses;
            }
            // The stamp over the `uses` list this compile found, which is
            // what the next look compares.
            let stamp: u64 = self.stamp_now(at).unwrap_or(now);
            self.files[at].latest = Some((stamp, result));
            stamp
        }

        pub(super) fn open(&mut self, built: &'static StaticPage) -> Page {
            let mut page: Page = Page::from_static(built);
            let Some(at) = self.files.iter().position(|f| f.built.is_some_and(|(p, _)| std::ptr::eq(p, built))) else { return page };
            let as_built: u64 = self.files[at].built.map_or(0, |(_, text)| text);
            let count: u32 = self.count();
            let file: u32 = at as u32 + 1;
            page.follows = Follows { file, text: as_built, seen: count, ..page.follows };
            let Some(now) = self.stamp_now(at) else { return page };
            if now == as_built {
                return page;
            }
            let stamp: u64 = self.compile(at, now);
            if let Some((_, Ok(fresh))) = &self.files[at].latest
                && let Ok(mut shown) = numbered_as(&page, fresh.clone())
            {
                shown.follows = Follows { file, text: stamp, seen: count, ..page.follows };
                return shown;
            }
            // The file cannot be shown: the page as built, and its next
            // `refresh` says why.
            page.follows.seen = count.wrapping_sub(1);
            page
        }

        pub(super) fn follow(&mut self, page: &mut Page, name: &str) {
            let at: usize = match self.files.iter().position(|f| f.name == name) {
                Some(at) => at,
                None => {
                    self.files.push(File { name: name.to_string(), uses: Vec::new(), built: None, latest: None });
                    self.files.len() - 1
                }
            };
            // One compile of our own tells which files the page `uses`,
            // so a save of one of them is seen.
            let stamp: u64 = match self.stamp_now(at) {
                Some(now) => self.compile(at, now),
                None => 0,
            };
            page.follows = Follows { file: at as u32 + 1, text: stamp, seen: self.count(), ..Follows::default() };
        }

        pub(super) fn shows_its_files(&self, page: &Page) -> bool {
            (page.follows.file as usize).checked_sub(1).is_some_and(|at| self.stamp_now(at) == Some(page.follows.text))
        }

        pub(super) fn written(&self, page: &Page) -> Option<WrittenPage> {
            if !self.shows_its_files(page) {
                return None;
            }
            let at: usize = (page.follows.file as usize).checked_sub(1)?;
            let file: &File = &self.files[at];
            let text: String = self.sources.read(&file.name)?;
            let loader = |rel: &str| self.sources.read(rel);
            let compiled: Compiled = match self.build {
                Some(build) if file.built.is_some() => compile_against(&text, &file.name, &loader, build, true).ok()?,
                _ => {
                    let options = CompileOptions { source_name: &file.name, behaviors: &self.host.behaviors, require_keys: self.host.require_keys, keeps_word_lines: true, ..CompileOptions::default() };
                    Some(compile_with(&text, &loader, options)).filter(|compiled| !has_errors(&compiled.diags))?
                }
            };
            let numbers: NewNumbers = crate::reshape::new_numbers(page, &compiled.page);
            Some(WrittenPage { file: file.name.clone(), compiled, numbers, follows: (page.follows.file, page.follows.text) })
        }

        pub(super) fn refresh(&mut self, page: &mut Page, runtime: &mut Runtime) -> Result<bool, Refused> {
            let mut follows: Follows = page.follows;
            if follows.file == 0 {
                // A copy of a built page nobody opened through `open`:
                // found by the built page it was made from, and compared
                // with its file right now.
                let found: Option<usize> = if follows.built_at == 0 { None } else { self.files.iter().position(|f| f.built.is_some_and(|(p, _)| p as *const StaticPage as usize == follows.built_at)) };
                let Some(at) = found else {
                    page.follows.built_at = 0;
                    return Ok(false);
                };
                follows.file = at as u32 + 1;
                follows.text = self.files[at].built.map_or(0, |(_, text)| text);
                follows.seen = 0;
                page.follows = follows;
            }
            let count: u32 = self.count();
            if follows.seen == count {
                return Ok(false);
            }
            page.follows.seen = count;
            let at: usize = follows.file as usize - 1;
            // A file that is gone: the page keeps what it shows.
            let Some(now) = self.stamp_now(at) else { return Ok(false) };
            if now == follows.text {
                page.follows.is_refused = false;
                return Ok(follows.is_refused);
            }
            let stamp: u64 = self.compile(at, now);
            let name: String = self.files[at].name.clone();
            let is_built: bool = self.files[at].built.is_some();
            let fresh: Page = match &self.files[at].latest {
                Some((_, Ok(fresh))) => fresh.clone(),
                Some((_, Err(why))) => {
                    page.follows.is_refused = true;
                    return Err(Refused { file: name, why: why.clone(), is_typed: self.is_typed(at) });
                }
                None => return Ok(false),
            };
            let shown: Result<(), Why> = if is_built || same_shape(page, &fresh).is_ok() {
                bring_in_step(page, runtime, fresh)
            } else {
                // A page the host compiled itself, with another node
                // list: no number is fixed, so it starts fresh.
                *runtime = Runtime::new(&fresh);
                *page = fresh;
                Ok(())
            };
            match shown {
                Ok(()) => {
                    page.follows = Follows { file: follows.file, text: stamp, seen: count, is_refused: false, built_at: follows.built_at };
                    Ok(true)
                }
                Err(why) => {
                    page.follows.is_refused = true;
                    Err(Refused { file: name, why, is_typed: self.is_typed(at) })
                }
            }
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        /// A folder's files as they are at the start are not a change; a
        /// saved, a new and a removed `.gogo` file each are, once; a file
        /// of another kind is not.
        #[test]
        fn a_watched_folder_reports_each_change_once() {
            let dir: PathBuf = std::env::temp_dir().join(format!("gogo_reload_watch_{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(dir.join("styles")).unwrap();
            std::fs::write(dir.join("a.gogo"), "View a { }").unwrap();
            let mut watch = DirWatch::primed(dir.clone());
            assert!(!watch.has_changed(), "what is there at the start is not a change");
            std::fs::write(dir.join("a.gogo"), "View a { Label b text=\"x\" }").unwrap();
            assert!(watch.has_changed(), "a saved file");
            assert!(!watch.has_changed(), "reported once");
            // The same length, a moment later: the save time may not have
            // moved, so the text of a fresh file is compared too.
            std::fs::write(dir.join("a.gogo"), "View a { Label b text=\"y\" }").unwrap();
            assert!(watch.has_changed(), "a second save of the same length");
            assert!(!watch.has_changed(), "reported once");
            std::fs::write(dir.join("styles").join("theme.gogo"), "$accent = red\n").unwrap();
            assert!(watch.has_changed(), "a new file in a folder below");
            std::fs::write(dir.join("notes.txt"), "not a page").unwrap();
            assert!(!watch.has_changed(), "a file of another kind");
            std::fs::remove_file(dir.join("a.gogo")).unwrap();
            assert!(watch.has_changed(), "a removed file");
            let _ = std::fs::remove_dir_all(&dir);
        }
    }
}
