//! AST → `Page`. Styles, `uses`, widgets and the palette are resolved
//! here (the runtime never sees them); `$theme` refs and translation keys
//! stay live. Diagnostic codes are stable G-numbers (`G0041`, `G7011` …).

use std::collections::{HashMap, HashSet};

mod dock;
mod document_text;
mod drop_down;
mod menu;
mod text_template;
mod title_bar;
mod toolbar;

use crate::anim::{Channel, prop_lane, EASING_PARAM_KEYS, Easing, PARAMS_FOR_CURVE};
use crate::ast::{AstItem, AstNode, AstProp, AstValue, Document};
use crate::diag::Diagnostic;
use crate::locale::Keys;
use crate::own_page_transitions::{OWN_PAGE_TRANSITIONS, own_page_transition};
use crate::own_widgets::{OWN_WIDGETS, is_own_file};
use crate::page::*;
use crate::runtime::{DISABLED, LEAF, SELECTED};
use crate::parser::parse;
use crate::placement::PlacementSlip;
use crate::units::*;
use crate::written::{ColorNames, WrittenNames};

/// Reads a `uses "path"` file relative to the current one; `None` = not found.
pub type Loader<'a> = &'a dyn Fn(&str) -> Option<String>;

/// Reads a file of the build's resources by its path, for an atlas
/// (`CompileOptions::assets`): its bytes, or why it cannot.
pub type ReadAsset<'a> = dyn Fn(&str) -> Result<Vec<u8>, String> + 'a;

/// What the host program tells the compiler about its own world. gogo
/// itself knows no host.
#[derive(Clone, Copy, Default)]
pub struct CompileOptions<'a> {
    /// The host's own input behaviors (GP53): what a `behavior <name>`
    /// line may name beyond gogo's `slider` and `toggle`. Each spec's
    /// slots and key groups are checked against the widget body here;
    /// the behavior itself is registered on the page's `Input` at run
    /// (`Input::register`), matched by name.
    pub behaviors: &'a [BehaviorSpec],
    /// The build's translation-key table, shared by every page `build_pages`
    /// compiles — keys are global (one `/ok` across files), so the id a page
    /// bakes into `VText { key }` must index the one `KEYS` table the build
    /// emits. `None` (a standalone compile, tests, hot reload of one file)
    /// = the page gets its own table, ids local to it.
    pub keys: Option<&'a std::cell::RefCell<Keys>>,
    /// The build's image table, shared the same way: a `source=` path is
    /// one `ImageKey` across every page, indexing the one `IMAGES` table
    /// the build emits. `None` = the page gets its own table
    /// (`Compiled::images`), ids local to it.
    pub images: Option<&'a std::cell::RefCell<Images>>,
    /// The name diagnostics use for THIS file in cross-file facts (G8001
    /// names the file a key was first seen in). `compile_file_with` sets
    /// it; `""` = unknown.
    pub source_name: &'a str,
    /// Reads a `res://` file's bytes (or says why it cannot). Needed by
    /// `atlas` lines: a grid's cells and a slice's bounds come from the
    /// picture's real size, and `from=` reads the packer's JSON.
    /// `build_pages` passes one over its resource root; `None` (a
    /// standalone compile) makes an atlas that needs a file an error.
    pub assets: Option<&'a ReadAsset<'a>>,
    /// Every displayed string needs a translation key (G8002): a build
    /// that ships in several languages turns this on so no English-only
    /// text slips out. Off by default — most gogo users never translate.
    /// A string opts out with `/_`, a whole file with `allow untranslated`
    /// at its top.
    pub require_keys: bool,
    /// The `keys` and `images` tables are a RUNNING binary's (a hot
    /// reload, `reload::recompile`): a `/key` or a picture not already in
    /// them is an error at its line (G8004, G2021), never a new id — the
    /// binary has no string and no pixels for it, so the file needs a
    /// rebuild. An `atlas` line is taken as built the same way: it must
    /// say what the build's line said (G2022). Off at build time, where
    /// the tables grow as pages name things.
    pub refuse_new_keys_and_pictures: bool,
    /// The widgets with code of the build a RUNNING binary was made from,
    /// as (widget, its struct's path), for a hot reload
    /// (`reload::recompile`): a widget whose `code` line is not the
    /// build's is an error at its line (G5011).
    ///
    /// Needed because the routing to a widget's code is written at build:
    /// a `code` line added, taken out or changed would do nothing until a
    /// rebuild. `None` at build time.
    pub built_widget_code: Option<&'a [(&'a str, &'a str)]>,
    /// Keep the line each word of a box is written on, and each
    /// `when`'s file (`Compiled::word_lines`), and where each name is
    /// written (`Compiled::written_names`).
    ///
    /// Needed by a tool that shows where a box's words come from: its
    /// line, a style in another file, a `when`. Off by default: a build
    /// never reads them, and keeping them costs a list.
    pub keeps_word_lines: bool,
    /// The page is one a tool made to show the widgets of a file. A `Menu` it
    /// places stands open in its place, what it hides faded, and a line that
    /// places a widget may leave its signals out.
    ///
    /// Needed because a widget says nothing of the page it is for: a Menu shows
    /// at a right click there, with the items that page's rows give it, and its
    /// items do what that page's handlers do.
    pub shows_widgets: bool,
}

/// The gogo events; anything else on `on:` is a raw signal — gone (§7).
/// `press` fires on finger-down (the undo/redo feel); `release` exactly
/// once when that gesture ends, however it ends; `activate` on a
/// completed tap.
/// `double_click` is the second of two completed taps in a row on one
/// node, right after that tap's `activate`.
/// `pointer` hands the host the raw pointer (down/move/up/cancel with
/// positions in the node's own epx space) — a code-drawn control's input.
/// A mouse is one pointer: the shell feeds it as one fixed finger.
/// `pointer` takes one finger at a time; `pointer_multi` takes every
/// finger that lands on the node, each with a press of its own. A node
/// writes one of the two (G0086).
/// `show` and `hide` are hooks: each plays an anim and sends no event.
/// `key` is a key the root of
/// a widget with a `keys` line claimed. `arrangement_settled` is a flip
/// of an arrangement that has landed: on the root of a widget's body the
/// widget's own, on the page's root the page's (G0087).
const EVENTS: &[&str] = &["activate", "press", "release", "change", "edit", "show", "hide", "pointer", "pointer_multi", "hover", "wheel", "zoom", "key", "arrangement_settled", "autorepeat", "run_activate", "task_toggle", "close", "open", "reorder", "double_click", "select", "reselect", "drag_out", "pane_from_outside"];

/// Is `word` an event of a node (`on:<word>=`)? Not a widget's signal:
/// a signal never takes an event's name.
pub(crate) fn is_event_word(word: &str) -> bool {
    EVENTS.contains(&word)
}

/// Events of a pointer as the device reports it, for a box the program's
/// code handles itself. Each needs `interactive=true` on the same node
/// (G0073) and goes on a passive box (G0072).
pub(crate) const RAW_POINTER_EVENTS: &[&str] = &["pointer", "pointer_multi", "hover", "wheel"];

/// The extensions the build embeds (`build_pages` collects every literal
/// carrying one) — a literal naming one must write the `res://` scheme
/// (G0071), so the two lists and the check stay one rule. An `.svg` is
/// embedded as outlines (`BuildOptions::import`).
pub(crate) const IMAGE_EXTS: &[&str] = &[".png", ".jpg", ".jpeg", ".svg"];
pub(crate) const FONT_EXTS: &[&str] = &[".ttf", ".otf"];
/// The pictures an `atlas` cuts into slices: ones made of pixels. An SVG
/// has none until it is drawn, at the size it is shown.
pub(crate) const ATLAS_PICTURE_EXTS: &[&str] = &[".png", ".jpg", ".jpeg"];

/// Which of the three `atlas` forms a line is: a grid (`cell=`), named
/// slices (a block or a `from=` import), or the whole picture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum AtlasForm {
    Grid,
    Named,
    Whole,
}

#[derive(Clone, Default)]
struct StyleDef {
    props: Vec<AstProp>,
    whens: Vec<AstNode>,
    transitions: Vec<AstNode>,
    /// `style X for=Slider`: the one control type the style may dress.
    for_target: Option<String>,
    /// `style X .Y .Z`: the styles it starts from, whose props/whens come
    /// first, as they stand on its line.
    starts_from: Vec<String>,
    /// `slot.<name>.<prop>=` writes for a `for=<control>` target —
    /// checked at the declaration (customization spec §3.4), delivered to each
    /// wearer's slot node as its body builds (baked per instance,
    /// approved 2026-09-02).
    slot_props: Vec<(String, AstProp)>,
    line: u32,
}

/// A `text_theme Reader .Base, spacing=12 { h2 font_size=22 }` block as
/// written, kept until `finish` (`place_text_themes`).
///
/// Needed apart from the page's tables: a block may start from one written
/// below it or in another file, so its words are merged only once every
/// block is known.
#[derive(Clone)]
struct TextThemeAst {
    name: String,
    /// `.Base`: the text themes it starts from, as they stand on its line.
    starts_from: Vec<String>,
    /// Each part's words as written, in order; the words on the block's
    /// own line (`spacing=`) are `TextPart::Text`'s.
    words: Vec<(TextPart, AstProp)>,
    /// The style its `task` line names (`task .TaskCheck`), and the
    /// line's line: the look of its tasks' Checks.
    task_style: Option<(String, u32)>,
    line: u32,
    /// The file the block is written in (`Compiler::origin`).
    origin: u16,
}

#[derive(Clone)]
struct WidgetDef {
    params: Vec<AstProp>,
    body: AstNode,
    /// `anim` declarations beside the body: each instance gets its own
    /// copy, named `inst/anim`, its targets scoped to the instance.
    anims: Vec<AstNode>,
    /// `widget X for=Radio`: the body fills THAT host control, and the
    /// widget-scope `when` lines answer the HOST's states.
    host: Option<Kind>,
    /// Widget-line props (`widget X for=Radio, min_height=44`): baked
    /// onto the body root, under its own (`for=` excluded).
    props: Vec<AstProp>,
    whens: Vec<AstNode>,
    /// The `Menu` beside the body of a row's `template`: built into each
    /// body, as if written in it.
    menus: Vec<AstNode>,
    /// `transition` lines beside the body (GP32): on a `for=` widget they
    /// time the HOSTING control's flips (attached to it at lay time); on
    /// a widget that takes input they are its default feel — endpoint-less, the weakest
    /// rule on the instance root.
    transitions: Vec<AstNode>,
    /// `style` blocks beside the body (GP32), visible only while that
    /// body builds: they shadow page styles, innermost widget first (the
    /// shipped scoping). An instance-site `style=` never sees them.
    styles: HashMap<String, StyleDef>,
    /// The `state a, b` lines' names — the control's own state
    /// vocabulary; `when <name>` in the control binds to them (GPAR116).
    states: Vec<String>,
    /// The `state_builtin` line's names — the built-ins the control's
    /// script raises; an instance `when` may name only these and
    /// `states` (GP37, the shipped contract-state fence).
    state_builtins: Vec<String>,
    /// The `arrangement <name>` lines beside the body, in the file's
    /// order: each instance is in one of them on its own
    /// (`Runtime::go_in`), and `when <name>` in the body answers it.
    arrangements: Vec<String>,
    /// The `keys` line's claim (GP26, `KEYS_*` bits) — stamped onto
    /// every instance root at build.
    keys: u8,
    /// The `behavior <name>` line (GP52/GP53) and the behavior's spec —
    /// baked per instance at stamp time (the param scope is live there).
    behavior: Option<(AstNode, BehaviorSpec)>,
    /// The `signal` lines: what the widget tells the line that places it
    /// (`signal value_changed(f64), drag_started`). Its file raises one
    /// with `emit(<signal>)`, its code with `cx.emit`.
    signals: Vec<SignalDecl>,
    /// The `code` line's struct path (`crate::ui::code::Lamp`).
    code: Option<String>,
    /// The widget takes input: it has a `behavior`, `state`,
    /// `state_builtin` or `keys` line, so it has states a `when` may name,
    /// and keys and focus.
    takes_input: bool,
    /// The widget declares `$value`: a value that lives while the page
    /// runs, moved by its behavior, its code or the page's code.
    holds_value: bool,
    /// Set for the widget a List's `template` line makes: when its body
    /// shows. `None` for a widget a file declares.
    template: Option<TemplateShow>,
    line: u32,
    /// `WidgetInfo::is_own`.
    is_own: bool,
}

/// When the body of a row's `template` shows, by the layout its List has
/// now.
///
/// Needed because a row of a List with a template a layout holds every
/// template's body: one shows, the others are gone.
#[derive(Clone, Default)]
struct TemplateShow {
    /// `for_layout=Row`: the body shows while the List lays out as this
    /// word says, and is gone otherwise.
    shown_for: Option<String>,
    /// A template with no `for_layout=`, beside templates that have one:
    /// the layouts those cover, for which this body is gone.
    hidden_for: Vec<String>,
    /// The type of row the body is for (`TmpNode::row_body`).
    body: Option<RowBody>,
    /// The List has a template a type: it shows and hides the bodies.
    is_typed: bool,
}

/// The type of row a template's body is for, and that type's height.
#[derive(Clone, Copy)]
struct RowBody {
    /// `for_type=folder`; `NO_STR` = every other type.
    for_type: StrId,
    /// `row_height=` on the `template` line; 0 = not written.
    height: Epx,
}

/// One `template` of a List, as its rows are rewritten by.
struct RowTemplate {
    /// The name of the widget the template was made into.
    widget: String,
    for_layout: Option<String>,
    for_type: Option<String>,
    row_height: Option<(Epx, u32)>,
    /// The `$params` it declares.
    params: Vec<String>,
}

/// Which layouts the templates of a List cover, kept for the check of a
/// `when` that writes the List's `layout`.
struct TemplateCover {
    /// Every layout is covered: a template has no `for_layout=`, or no
    /// row leans on a template (each writes its body).
    all: bool,
    layouts: Vec<String>,
}

/// The name of the state a List raises while it lays out as `layout`
/// says (`layout Row`). No file can write it: a state's name is one
/// word.
fn layout_state_name(layout: &str) -> String {
    format!("layout {layout}")
}

/// The words a `layout` block takes, and a `for_layout=`.
const LAYOUT_WORDS: [&str; 4] = ["Row", "Column", "Flow", "Tiles"];

/// Does a row's line write a body: a node that is no `when`,
/// `transition` or `theme` line?
fn row_has_body(row: &AstNode) -> bool {
    row.children.iter().any(|c| matches!(c, AstItem::Node(k) if !matches!(k.type_word.as_str(), "when" | "transition" | "theme")))
}

impl WidgetDef {
    /// Whether the widget takes input or holds a value: its slots are
    /// parts a placement or a `for=` style restyles and its own anims
    /// move, its `$value` readers and `automatic=` slots follow the value,
    /// and its `transition` is its default feel.
    ///
    /// Needed because a widget whose
    /// value only code moves (a gauge, a switch the page flips) keeps them
    /// with no input line (the user's call, 2026-11-28).
    fn has_contract(&self) -> bool {
        self.takes_input || self.holds_value
    }
}

/// The arrangements of the widget whose body is being built: the names
/// its `arrangement` lines declare (none for a widget without them), in
/// the order they sit in `Page::widget_arrangement_names`, and the place
/// of the first one there. A place a build had and the file no longer
/// declares holds the empty name.
///
/// Needed so a word in a body's `when`, `transition` or `go(…)` that
/// the widget declares is read as that widget's own arrangement, before
/// the page's and as no other widget's.
struct ArrangementScope {
    first: u32,
    names: Vec<String>,
}

/// What a widget instance brings for the body's slots: bare children for
/// the default slot, `slot <name> { … }` blocks by name.
#[derive(Clone, Default)]
struct Fills {
    default: Vec<AstItem>,
    named: HashMap<String, Vec<AstItem>>,
}

struct WhenTmp {
    /// The file the `when` is written in (`AstProp::origin`);
    /// `ORIGIN_UNSET` for one gogo makes itself (a Splitter's accent).
    origin: u16,
    state: State,
    /// The `when` block's source line: between two of a node's own
    /// `when`s of equal rank (`State::priority`) the later line wins. 0
    /// marks a widget's default pose, which every page line beats.
    line: u32,
    props: Vec<Prop>,
    /// Descendant responses (`when held face.background=…`): (node name,
    /// prop, the prop word as written, its line) — the word and line feed
    /// the kind check once the target is found.
    descendants: Vec<(String, Prop, String, u32)>,
    /// A `for=` widget's scope response: watches the hosting control.
    host: bool,
    /// Carried in by a style — a node's own block overriding it per
    /// state is the normal pattern, never a duplicate (GPAR94).
    styled: bool,
    /// Written in a row's `template`. The row's own `when` of the same
    /// state wins where both write one property, and takes nothing else
    /// of the template's away.
    template: bool,
    /// A template's bare words (`when selected background=$pick`): the
    /// row's, so the block moves from the template's body to the row
    /// once the row's children are built.
    to_row: bool,
}

/// A node before it has an arena slot.
struct TmpNode {
    node: Node,
    props: Vec<Prop>,
    handlers: Vec<OnHandler>,
    whens: Vec<WhenTmp>,
    /// Each with the file its line is in (an `origin`).
    transitions: Vec<(Transition, u16)>,
    children: Vec<TmpNode>,
    /// A widget instance root's declared states (GPAR116) — recorded
    /// into `Page::custom_states` once the arena id exists.
    custom_states: Vec<StrId>,
    /// An instance root whose widget declares arrangements: where the
    /// names sit in `Page::widget_arrangement_names`, as (first place,
    /// count), and the arrangement its placement line starts it in
    /// (`BASE` when the line names none) — recorded into
    /// `Page::widget_arrangements` once the arena id exists. A count of
    /// 0 on every other node.
    arrangements: (u32, u32, ArrangementId),
    /// An instance root whose widget declares anims: where the names of
    /// the instance's own copies sit in `Page::widget_anim_names`, as
    /// (first place, count) — recorded into `Page::widget_anims` once
    /// the arena id exists. A count of 0 on every other node.
    anims: (u32, u32),
    /// The contract's `keys` claim (GP26) — recorded into
    /// `Page::key_claims` once the arena id exists.
    key_claim: u8,
    /// The styles this node wears — recorded into `style_wearers` once
    /// the arena id exists (`each .Style` fan-outs and self-anim binding
    /// need the wearer list, GP40).
    wearing: Vec<String>,
    /// Set on the root of a `template`'s body, in a List with no
    /// template a layout: the type of row it is for and how tall that
    /// type is — recorded into `row_bodies` once the arena id exists.
    row_body: Option<RowBody>,
    /// An `automatic=` coupling's driver half (GP33): the control root's
    /// PATH plus min/max (value couplings) or the state word (presence),
    /// resolved to `Page::drivers` once the arena ids exist.
    driver: Option<PendingDriver>,
    /// The properties of this node that read a control's `$value`: (the
    /// property, the control root's path, the rounding step) — resolved
    /// to `Page::value_follows` once the arena ids exist.
    follows: Vec<(PropKey, String, f32)>,
    /// The file this node's line is in (`Compiler::origin` as it stood
    /// when the node was compiled), kept per node in `node_origins`.
    origin: u16,
    /// Its words in `WordLines::words`, as (first, count), with
    /// `CompileOptions::keeps_word_lines`; (0, 0) without.
    words: (u32, u32),
    /// The lines that place it as a widget's outermost box in
    /// `WordLines::placing_lines`, as (first, count), innermost widget
    /// first; (0, 0) on every other node and without
    /// `CompileOptions::keeps_word_lines`.
    placings: (u32, u32),
    /// How many widgets' bodies its line is in (`WordLines::widget_depth`);
    /// 0 without `CompileOptions::keeps_word_lines`.
    depth: u16,
}

/// The slot names in a widget body whose `automatic=` is a radial kind
/// (`arc(...)`/`angle(...)`) — their aperture belongs to the driver, so a
/// `for=` style may not restyle it (G3002).
/// The contract slots a `widget` body declares: each named `slot` and
/// its `automatic=` word ("" when static).
///
/// Needed because a `slot.<name>.…` path names a region the writer
/// can't see from the style line — unknown names and driven words are
/// checked against this list at the declaration, instead of dying
/// silently inside the control.
fn slot_contract(body: &AstNode, widgets: &HashMap<String, WidgetDef>) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut stack = vec![body];
    while let Some(n) = stack.pop() {
        if n.type_word == "slot" && let Some(name) = &n.name {
            let auto = n.props.iter().find(|p| p.key == "automatic").map(|p| match &p.value {
                AstValue::Call { name, .. } => name.clone(),
                v => v.as_ident().unwrap_or("").to_string(),
            }).unwrap_or_default();
            out.push((name.clone(), auto));
        }
        for c in &n.children {
            if let AstItem::Node(k) = c {
                // A nested widget instance's `slot x { }` children FILL
                // that widget — they are not this control's contract.
                if !widgets.contains_key(&k.type_word) {
                    stack.push(k);
                }
            }
        }
    }
    out
}

/// The slots a widget's body declares: the names of its named slots, and
/// the lines of its bare default `slot`s.
///
/// Needed to tell an instance what it may fill: a block for a slot the
/// widget does not have, and bare children with no default slot to go to,
/// are built nowhere.
///
/// A `slot name { … }` directly under an instance of another widget FILLS
/// that widget, so it is no slot of this body. What the fill holds is
/// still walked: a bare `slot` in there is this body's own.
fn declared_slots(body: &AstNode, widgets: &HashMap<String, WidgetDef>) -> (Vec<String>, Vec<u32>) {
    fn walk(n: &AstNode, is_fill: bool, widgets: &HashMap<String, WidgetDef>, named: &mut Vec<String>, defaults: &mut Vec<u32>) {
        if n.type_word == "slot" && !is_fill {
            match &n.name {
                Some(name) => named.push(name.clone()),
                None if n.props.is_empty() && n.clauses.is_empty() => defaults.push(n.line),
                None => {}
            }
        }
        let holds_fills: bool = widgets.contains_key(&n.type_word);
        for c in &n.children {
            if let AstItem::Node(k) = c {
                walk(k, holds_fills && k.type_word == "slot" && k.name.is_some(), widgets, named, defaults);
            }
        }
    }
    let mut named: Vec<String> = Vec::new();
    let mut defaults: Vec<u32> = Vec::new();
    walk(body, false, widgets, &mut named, &mut defaults);
    (named, defaults)
}

/// The built-in kinds that declare contract slots. A built-in draws its
/// parts itself (no child nodes), so its paths land on node words via
/// `builtin_slot_prop`; a kind absent here has no slots to restyle.
fn builtin_slots(kind: Kind) -> Option<&'static [&'static str]> {
    match kind {
        Kind::Slider => Some(&["track", "fill", "thumb", "label"]),
        _ => None,
    }
}

/// Where a built-in's `slot.<name>.<prop>=` lands: the node word its
/// drawing already reads for that part. None = the part exists but that
/// word isn't restylable yet — an error, never a silent drop (E8).
fn builtin_slot_prop(kind: Kind, slot: &str, prop: &str) -> Option<&'static str> {
    match (kind, slot, prop) {
        (Kind::Slider, "track", "background") => Some("background"),
        (Kind::Slider, "track", "corner_radius") => Some("corner_radius"),
        (Kind::Slider, "fill", "background") => Some("color"),
        _ => None,
    }
}

/// The universal control states every press surface and built-in
/// raises natively; a declared `widget` raises only what its contract
/// opts into (`state_builtin`).
const CONTROL_STATE_WORDS: &[&str] = &["held", "hovered", "focused", "focus_within", "selected", "disabled", "menu_opened"];

/// The condition words a `when` line names (`when held`, `when
/// screen.compact hovered` — the name slot plus the ident args).
fn when_words(k: &AstNode) -> impl Iterator<Item = &str> {
    k.name.iter().map(String::as_str).chain(k.args.iter().filter_map(|a| a.as_ident()))
}

/// Whether a `when` block answers with any `slot.` path — those need a
/// contract resolved before the block can be rewritten.
fn when_has_slot_path(w: &AstNode) -> bool {
    w.props.iter().any(|p| p.key.starts_with("slot."))
        || w.children.iter().any(|c| matches!(c, AstItem::Assign { key, dollar: false, .. } if key.starts_with("slot.")))
}

/// What a `slot.<name>.<prop>=` path checks against: a built-in kind
/// drawing its own parts, or a declared `widget`'s slot list (from
/// `slot_contract`). The String is the target's display word.
enum SlotTarget {
    Builtin(Kind, String),
    Widget(String, Vec<(String, String)>),
}

/// A node-level transition's node before flattening assigns the real id.
const PENDING_NODE: NodeId = NodeId::new(u32::MAX - 1);
/// A `for=` widget response whose host is found once the tree exists.
const HOST_PENDING: NodeId = NodeId::new(u32::MAX - 2);

/// Per-anim compile state threaded through `anim_chain` (D136): the decl
/// table (so a `play` step can pull a later decl in early), the shared
/// compiled/cycle bookkeeping, and the current namespace of named groups
/// (`after=` anchors are anim-flat; an `each` body is its own namespace
/// per wearer).
struct AnimSt<'d, 'x> {
    decls: &'d [(String, AstNode)],
    compiled: &'x mut Vec<bool>,
    stack: &'x mut Vec<String>,
    /// Named groups seen (the duplicate fence, and unknown-vs-cycle calls).
    names: HashSet<String>,
    /// Named group -> its end time, once emitted.
    ends: HashMap<String, f32>,
    /// `after=` groups parked until their anchor has an end: (the group
    /// step, the scope chain to compile it under, the anchor, the offset).
    deferred: Vec<(&'d AstNode, Vec<&'d AstNode>, String, f32)>,
    /// Inside an `each` body: the wearer bare paths target.
    each_of: Option<NodeId>,
    /// Inside a slot of a `page_transition`: what the slot's lines gave
    /// so far. `None` in an `anim`.
    slot: Option<SlotBuild>,
    /// Inside an `each` that names its item (`as $item`): the name, and
    /// what the build knows of the item.
    item: Option<EachItem<'d>>,
}

/// The item an `each` line names, while the each's body compiles.
#[derive(Clone, Copy)]
struct EachItem<'d> {
    /// The name after `as`, without its `$`.
    name: &'d str,
    /// The wearer's place among the wearers and how many they are, in an
    /// `each` of an `anim`, whose wearers the build knows. None for the
    /// items of a page: those are found when the slot plays.
    place: Option<(usize, usize)>,
}

/// A slot of a `page_transition` while its body compiles.
#[derive(Clone, Copy)]
struct SlotBuild {
    kind: PageSlot,
    /// Inside the body of `each page_item`: an `each` there is refused.
    is_in_each: bool,
    /// Anim the body of `each page_item` compiles into.
    item_anim: StrId,
    /// True once the slot wrote its `each page_item` or its
    /// `each page_strip`.
    has_items: bool,
    /// What the slot's `each page_strip` says; `PageStrips::NONE` with
    /// none.
    strips: PageStrips,
    /// `order=` of the slot's `each` line; `None`: the block's.
    order: Option<ItemsOrder>,
    /// `stagger_by=` of the `each page_item`, else the block's header's.
    stagger_by: f32,
    /// The slot's `each page_shared_item { fly … }`.
    fly: Option<SharedFly>,
}


/// The rows of a `font_family { … }` block, when `value` is one (the
/// parser hands it over as a call of that name).
fn font_family_rows(value: &AstValue) -> Option<&[AstValue]> {
    match value {
        AstValue::Call { name, args } if name == "font_family" => Some(args),
        _ => None,
    }
}

/// What `order=` of a `page_transition` says: one of
/// `ItemOrder::WORDS`, or `reversed(<one of them>)`. `None` for
/// anything else.
fn items_order_of(value: &AstValue) -> Option<ItemsOrder> {
    match value {
        AstValue::Ident { word, .. } => ItemOrder::from_word(word).map(|by| ItemsOrder { by, is_reversed: false }),
        AstValue::Call { name, args } if name == "reversed" => match args.as_slice() {
            [AstValue::Ident { word, .. }] => ItemOrder::from_word(word).map(|by| ItemsOrder { by, is_reversed: true }),
            _ => None,
        },
        _ => None,
    }
}

/// The error text for an `order=` that `items_order_of` does not read.
fn order_words_hint() -> String {
    format!("`order=` takes one of {}, or one of them from its other end: `order=reversed(left_right)`", ItemOrder::WORDS.map(|(word, _)| word).join(", "))
}

/// Joins a `uses` path onto the including file's directory, folding
/// `.` and `..` — the include chain's one path shape (GPAR35).
fn join_uses(base: &str, path: &str) -> String {
    let mut parts: Vec<&str> = if base.is_empty() { Vec::new() } else { base.split('/').collect() };
    for seg in path.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// GP52/GP53: one `behavior <name>` line's bake, waiting for the end of
/// the build (the instance root and the slots the behavior reads have no
/// arena ids yet).
struct PendingBehavior {
    path: String,
    /// The behavior's interned name and its spec (the slots to find).
    name: StrId,
    spec: BehaviorSpec,
    /// The contract declares `state_builtin selected`.
    selected: bool,
    min: f32,
    max: f32,
    step: f32,
    key_unit: f32,
    rest: f32,
    line: u32,
}

/// One entry of a widget's `signal` line: `value_changed(f64)`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SignalDecl {
    /// As the file writes it: `value_changed`.
    pub name: String,
    /// The value's Rust type as the file writes it (`f64`,
    /// `crate::model::Pick`), or `None` for a signal with no value.
    pub ty: Option<String>,
}

/// What a build needs of one declared widget: its code, if it has some,
/// and its signals (`Compiled::widgets`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WidgetInfo {
    pub name: String,
    /// The path of the struct its `code` line names
    /// (`crate::ui::code::Lamp`), or `None` for a widget with no code.
    pub code: Option<String>,
    pub signals: Vec<SignalDecl>,
    /// The kind of box its body is, through a body that is another
    /// widget: `ListItem` for a widget made to be a List's row. `None`
    /// when the body names no kind.
    ///
    /// Needed so a tool can place a widget where it belongs (a List's
    /// row in a List) without reading the file again.
    pub root: Option<Kind>,
    /// The control it must be the body of: its `for=` (`Radio` for
    /// `widget Dot for=Radio`), or that of the widget its body is.
    /// `None` for a widget that may go anywhere.
    ///
    /// Needed so a tool can place a `for=` widget in its control: placed
    /// anywhere else it does not build.
    pub host: Option<Kind>,
    /// One of gogo's own (`own_widgets`): no file of the program declares it.
    pub is_own: bool,
}

/// The kind of box the body of widget `def` is, and the control it must
/// be the body of, following a body that is another widget of `widgets`.
///
/// Returns `None` for the kind when the body is a word of no kind or a
/// widget that, through others, is its own body.
fn root_and_host(widgets: &HashMap<String, WidgetDef>, def: &WidgetDef) -> (Option<Kind>, Option<Kind>) {
    let mut def: &WidgetDef = def;
    let mut host: Option<Kind> = None;
    for _ in 0..=widgets.len() {
        host = host.or(def.host);
        if let Some(kind) = Kind::from_word(&def.body.type_word) {
            return (Some(kind), host);
        }
        let Some(body) = widgets.get(&def.body.type_word) else { return (None, host) };
        def = body;
    }
    (None, host)
}

/// The placement of the widget instance whose body is being built, as
/// its `on:<signal>=` words wire it.
///
/// Needed so `emit(<signal>)` inside the body becomes what the line that
/// placed the widget says: the body is built once per placement, so each
/// instance's button carries its own page's handler, with no routing
/// while the page runs.
#[derive(Clone)]
struct Wiring {
    widget: String,
    signals: Vec<SignalDecl>,
    has_code: bool,
    /// The placement's `on:<signal>=` words.
    wired: Vec<Wire>,
    /// The placement's own line, and its file (an `origin`).
    line: u32,
    origin: u16,
}

/// A signal a node raises (`emit(<signal>)`) that the line which places its
/// widget leaves out: the event goes nowhere.
struct Unheard {
    widget: String,
    signal: String,
    /// That line, and its file (an `origin`).
    line: u32,
    origin: u16,
    /// It is a line of the page, not of another widget's body.
    is_on_page: bool,
}

/// One `on:<signal>=` word of a widget's placement.
#[derive(Clone)]
struct Wire {
    signal: String,
    /// The word as written: a handler name, `emit(…)`, or an action.
    word: AstProp,
    /// `go(…)`, `toggle(…)` or `play(…)`, compiled at the placement's own
    /// line.
    ///
    /// Needed because a signal raised by code deeper in reaches this word
    /// from inside other widgets (`code_signal_wire`), where `open` in
    /// `go(open)` or `fade` in `play(fade)` would name another widget's
    /// arrangement or anim.
    action: Option<Action>,
}

/// Does the widget declaration `n` take input: a `behavior`, `state`,
/// `state_builtin` or `keys` line in its body?
fn widget_takes_input(n: &AstNode) -> bool {
    n.children.iter().any(|i| matches!(i, AstItem::Node(b) if matches!(b.type_word.as_str(), "behavior" | "state" | "state_builtin" | "keys")))
}

/// Does the widget declaration `n` hold a value: a `$value` parameter?
fn widget_holds_value(n: &AstNode) -> bool {
    n.params.iter().any(|p| p.key == "value")
}

/// What an event on a node gives with it, for the value of a signal it
/// raises (`emit(value_changed)`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EventCarries {
    /// A tap, a press, a pointer sample: no value a signal takes.
    Nothing,
    /// A slider's or a slider behavior's change.
    Number,
    /// A check's, a toggle's or a toggle behavior's change.
    OnOff,
    /// A text box's text, a choice's pick.
    Other,
}

/// What `event` gives on a node of kind `kind`; `behavior`: the payload
/// of the behavior whose root the node is, if it is one.
fn event_carries(event: &str, kind: Kind, behavior: Option<Payload>) -> EventCarries {
    // A Tree's row that opened or closed: its new side. A Menu is opened by
    // the person alone.
    if event == "open" {
        return if kind == Kind::Menu { EventCarries::Nothing } else { EventCarries::OnOff };
    }
    if !matches!(event, "change" | "edit") {
        return EventCarries::Nothing;
    }
    match behavior {
        Some(Payload::Number) => EventCarries::Number,
        Some(Payload::Bool) => EventCarries::OnOff,
        None => match kind {
            Kind::Slider | Kind::Splitter => EventCarries::Number,
            Kind::Check | Kind::Toggle | Kind::Button => EventCarries::OnOff,
            // A `template CodeBlock`'s: its handler gets the block itself.
            Kind::Layers => EventCarries::Nothing,
            _ => EventCarries::Other,
        },
    }
}

/// Rust's own types, written bare on a `signal` line; any other type is
/// written by its full path (`crate::model::Pick`), as the `code` line
/// names the struct.
const RUST_OWN_TYPES: &[&str] = &["f64", "f32", "bool", "i8", "i16", "i32", "i64", "i128", "isize", "u8", "u16", "u32", "u64", "u128", "usize", "char", "String"];

/// The events a widget's placement takes for itself: a hook on the
/// instance's root, never one of the widget's signals.
const PLACEMENT_HOOKS: &[&str] = &["show", "hide"];

/// The word on a placement line that names the arrangement of its
/// widget's the instance starts in (`SmallColorPicker bar
/// arrangement=upright`, `Compiler::placement_start`). It is the
/// placement's own, so it never lands on the body root.
const PLACEMENT_START: &str = "arrangement";

/// `face.background` → (`face`, `background`); a motion key like
/// `translate.x` stays whole, and `dot.translate.x` splits once.
/// A property rule (`transition commandBar.opacity duration=0.4`), told
/// from a state-change rule (`transition base -> edit …`) by its targets:
/// no arrow, and a `node.prop` word (`screen.*` words are states).
fn is_property_transition(n: &AstNode) -> bool {
    n.arrows.is_empty() && n.args.iter().any(|a| a.as_ident().is_some_and(|w| w.contains('.') && !w.starts_with("screen.")))
}

/// Looks for the node named `name` under `at`, as the file writes it.
/// `is_in_row`: `at` sits in a `repeat`'s row.
///
/// Needed for `backdrop in=<box>`: the box is one written in the page's
/// own root. A part of a widget is written in the widget's file and is
/// not found here; a node of a `repeat`'s row is found and said to be
/// one.
///
/// Returns whether the node sits in a `repeat`'s row. `None`: the file
/// writes no such node under `at`.
fn written_box(at: &AstNode, name: &str, is_in_row: bool) -> Option<bool> {
    if at.name.as_deref() == Some(name) {
        return Some(is_in_row);
    }
    let is_in_row: bool = is_in_row || at.type_word == "repeat";
    at.children.iter().find_map(|child| match child {
        AstItem::Node(child) => written_box(child, name, is_in_row),
        AstItem::Assign { .. } => None,
    })
}

fn split_target(key: &str) -> Option<(&str, &str)> {
    if PropKey::from_word(key).is_some() {
        return None;
    }
    let (node, rest) = key.split_once('.')?;
    Some((node, rest))
}

/// An areas token that names a region (`.` marks a hole): a plain ident.
fn is_area_name(t: &str) -> bool {
    let mut chars = t.chars();
    match chars.next() {
        Some(c) if c.is_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_alphanumeric() || c == '_')
}

// ----- property words per kind (E8) --------------------------------------

/// A kind as an error names it: its word, or "node of an unknown type"
/// for one the compiler could not name (it reported that already).
fn kind_name(kind: Kind) -> &'static str {
    if kind == Kind::Custom { "node of an unknown type" } else { kind.word() }
}

fn parent_name(parent: Option<Kind>) -> &'static str {
    parent.map_or("the root", kind_name)
}

/// The side a `Splitter` sizes of `child`, a node written in `children` of
/// a `kind`: 0 the width, 1 the height. `None` for a node with no Splitter
/// right beside it, and out of a Row and a Column, the stacks a Splitter
/// stands in (`list_splitters`).
fn pane_side_of(kind: Kind, children: &[AstItem], child: &AstNode) -> Option<usize> {
    if !matches!(kind, Kind::Row | Kind::Column) || child.type_word == "Splitter" {
        return None;
    }
    let boxes = || children.iter().filter_map(|item| if let AstItem::Node(node) = item { Some(node) } else { None }).filter(|node| !matches!(node.type_word.as_str(), "when" | "transition" | "theme" | "Popup" | "Menu"));
    let is_beside: bool = boxes().zip(boxes().skip(1)).any(|(first, second)| (std::ptr::eq(first, child) && second.type_word == "Splitter") || (std::ptr::eq(second, child) && first.type_word == "Splitter"));
    is_beside.then_some(if kind.is_sideways_stack() { 0 } else { 1 })
}

/// Gathers into `out` every node whose width (0) or height (1) a `when`
/// block under `items` writes, by the node's name: `when wide {
/// box.width = 200 }` anywhere, and `when wide width=200` in a node's own
/// body (`owner` is that node's name).
fn collect_posed_sizes(items: &[AstItem], owner: Option<&str>, out: &mut std::collections::HashSet<(String, usize)>) {
    fn sides(word: &str) -> &'static [usize] {
        match word {
            "width" => &[0],
            "height" => &[1],
            "size" => &[0, 1],
            _ => &[],
        }
    }
    for item in items {
        let AstItem::Node(n) = item else { continue };
        if n.type_word != "when" {
            collect_posed_sizes(&n.children, n.name.as_deref(), out);
            continue;
        }
        let mut note = |target: Option<&str>, word: &str| {
            if let Some(target) = target {
                // A name inside a control is written `inst/name`: the last
                // part is the node's.
                let name: &str = target.rsplit(['.', '/']).next().unwrap_or(target);
                for side in sides(word) {
                    out.insert((name.to_string(), *side));
                }
            }
        };
        for p in &n.props {
            note(owner, &p.key);
        }
        for c in &n.children {
            if let AstItem::Assign { key, dollar: false, .. } = c {
                match key.rsplit_once('.') {
                    Some((target, word)) => note(Some(target), word),
                    None => note(owner, key),
                }
            }
        }
    }
}

/// Does a box of this kind deal each child its place, so that a margin
/// on a child moves nothing? The stacks (Column, Row, Choice, and a List
/// with its rows), Flow, Grid and Tiles.
///
/// Needed as the one list behind G1014, on a node's line and in a `when`:
/// a margin there would be taken and do nothing. A Scroll is not one: it
/// holds one body that pans, and a margin on that body insets it.
fn places_its_children(kind: Kind) -> bool {
    matches!(kind, Kind::Column | Kind::Row | Kind::Toolbar | Kind::TitleBar | Kind::Choice | Kind::List | Kind::Tabs | Kind::Tree | Kind::Flow | Kind::Grid | Kind::GridRow | Kind::Tiles)
}

/// The signals a page's file declares in its `page` block, read with no
/// complaint: the file's own compile says what is wrong with them.
///
/// Returns `None` for a file that is no page: no `page` block and no
/// root.
fn page_signals_of(doc: &Document) -> Option<Vec<SignalDecl>> {
    let mut signals: Vec<SignalDecl> = Vec::new();
    let mut is_page: bool = false;
    for item in &doc.items {
        let AstItem::Node(n) = item else { continue };
        match n.type_word.as_str() {
            "page" => {
                is_page = true;
                for child in &n.children {
                    let AstItem::Node(line) = child else { continue };
                    if line.type_word != "signal" {
                        continue;
                    }
                    for entry in &line.args {
                        let decl: SignalDecl = match entry {
                            AstValue::Ident { word, .. } => SignalDecl { name: word.clone(), ty: None },
                            AstValue::Call { name, args } => match args.as_slice() {
                                [AstValue::Ident { word: ty, .. }] => SignalDecl { name: name.clone(), ty: Some(ty.clone()) },
                                _ => continue,
                            },
                            _ => continue,
                        };
                        if !signals.iter().any(|s| s.name == decl.name) {
                            signals.push(decl);
                        }
                    }
                }
            }
            "View" | "Panel" => is_page = true,
            _ => {}
        }
    }
    is_page.then_some(signals)
}

/// The file a `page=` word names: a page's file of the pages' folder, in
/// quotes, with no folder in it (`"welcome.gogo"`). `None` for anything
/// else.
///
/// Needed by both lines that name a page's file: a `ChildPage` line
/// (the page it takes) and a `backdrop` line (the page whose signals it
/// hears).
fn page_file_name(value: &AstValue) -> Option<&str> {
    match value {
        AstValue::Str { text, key: None, .. } if text.ends_with(".gogo") && !text.contains('/') && !text.contains('\\') && text.len() > ".gogo".len() => Some(text),
        _ => None,
    }
}

/// A handler name to offer for `signal`: `start_pressed` gives
/// `StartPressed`.
fn pascal_handler(signal: &str) -> String {
    signal.split('_').filter(|part| !part.is_empty()).map(|part| part[..1].to_uppercase() + &part[1..]).collect()
}

/// "did you mean 'X'? (or: …)" over ranked candidates, or an
/// "options:" list when nothing is close — gogo-design §7 promises
/// every unknown word a suggestion (GPAR87, the shipped ranking).
/// A text part's words in a message, and a word of its line to show:
/// ("links", "font_color=#2060FF").
fn part_in_words(part: TextPart) -> (&'static str, &'static str) {
    match part {
        TextPart::H1 => ("`h1` headings", "font_size=28"),
        TextPart::H2 => ("`h2` headings", "font_size=22"),
        TextPart::H3 | TextPart::H4 | TextPart::H5 | TextPart::H6 => ("headings of that level", "font_size=18"),
        TextPart::Code => ("pieces of code", "font_color=#C04000"),
        TextPart::Link => ("links", "font_color=#2060FF"),
        TextPart::Quote => ("quotes", "italic=true"),
        TextPart::CodeBlock => ("blocks of code", "background=#EEEEEE"),
        TextPart::QuoteBar => ("quotes' bars", "width=4"),
        TextPart::Rule => ("rules", "height=2"),
        TextPart::List => ("lists", "bullet=\"–\""),
        TextPart::Picture => ("pictures", "max_width=480"),
        TextPart::Table => ("tables", "border_color=#CCCCCC"),
        TextPart::Task => ("tasks' boxes", "size=14"),
        TextPart::Text => ("blocks", "spacing=12"),
    }
}

/// A style, or a text theme, and all it starts from, however far: the nearest
/// first, so the first word found is the one that counts. `named_by`: what one
/// names on its line (`style C .A .B`), of which the last counts most, as on a
/// box that says `.A .B`.
///
/// One that two others start from is there twice.
///
/// Returns the way from `start` to one that comes back to itself, which is its
/// last, as an error.
fn nearest_first<T: Clone + PartialEq>(start: &T, named_by: &impl Fn(&T) -> Vec<T>) -> Result<Vec<T>, Vec<T>> {
    fn visit<T: Clone + PartialEq>(at: &T, named_by: &impl Fn(&T) -> Vec<T>, way: &mut Vec<T>, found: &mut Vec<T>) -> Result<(), Vec<T>> {
        let is_back: bool = way.contains(at);
        way.push(at.clone());
        if is_back {
            return Err(std::mem::take(way));
        }
        found.push(at.clone());
        named_by(at).iter().rev().try_for_each(|next| visit(next, named_by, way, found))?;
        way.pop();
        Ok(())
    }
    let mut found: Vec<T> = Vec::new();
    visit(start, named_by, &mut Vec::new(), &mut found)?;
    Ok(found)
}

/// `nearest_first` for the text theme `index` of `themes`, by their places. One
/// that names no text theme is left out.
fn text_themes_from(themes: &[TextThemeAst], index: usize) -> Result<Vec<usize>, Vec<usize>> {
    nearest_first(&index, &|at| themes[*at].starts_from.iter().filter_map(|name| themes.iter().position(|theme| theme.name == *name)).collect())
}

fn suggest(word: &str, candidates: &[String]) -> String {
    let mut ranked: Vec<(usize, &String)> = Vec::new();
    for c in candidates {
        if c.is_empty() || ranked.iter().any(|(_, r)| *r == c) {
            continue;
        }
        ranked.push((edit_distance(word, c), c));
    }
    if ranked.is_empty() {
        return String::new();
    }
    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(b.1)));
    let confident = ranked[0].0 <= 2 || (word.len() >= 3 && ranked[0].1.starts_with(word));
    if confident {
        let others: Vec<&str> = ranked.iter().skip(1).take(4).map(|(_, c)| c.as_str()).collect();
        if others.is_empty() {
            format!("did you mean '{}'?", ranked[0].1)
        } else {
            format!("did you mean '{}'? (or: {})", ranked[0].1, others.join(", "))
        }
    } else {
        let options: Vec<&str> = ranked.iter().take(5).map(|(_, c)| c.as_str()).collect();
        format!("options: {}", options.join(", "))
    }
}

/// The legal word closest to a misspelling (`textt` → `text`): at most two
/// edits away, or the typed word is a prefix of it. Nothing for a word
/// that is not close to anything — a wrong guess would mislead.
fn nearest_word<'w>(word: &str, candidates: &[&'w str]) -> Option<&'w str> {
    let mut best: Option<(usize, &str)> = None;
    for c in candidates {
        let d = edit_distance(word, c);
        let close = d <= 2 || (word.len() >= 3 && c.starts_with(word));
        if close && best.is_none_or(|(bd, _)| d < bd) {
            best = Some((d, c));
        }
    }
    best.map(|(_, c)| c)
}

/// Levenshtein distance on chars — small words, small lists, no need for
/// anything cleverer.
fn edit_distance(a: &str, b: &str) -> usize {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    let mut prev: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.iter().enumerate() {
        let mut cur: Vec<usize> = vec![i + 1];
        for (j, cb) in b.iter().enumerate() {
            let cost = if ca == cb { 0 } else { 1 };
            cur.push((prev[j] + cost).min(prev[j + 1] + 1).min(cur[j] + 1));
        }
        prev = cur;
    }
    prev[b.len()]
}

/// The message for a word gogo has no key for: a known other-dialect word
/// gets its gogo spelling, a near-miss the closest legal word, anything
/// else the kind's own words.
fn unknown_property(word: &str, kind: Kind) -> String {
    let dialect: Option<&str> = match word {
        "foreground" | "text_color" | "font_colour" | "colour" => Some("text color is `font_color=`, a plate is `background=`"),
        "bold" => Some("how heavy a box's letters are is `font_weight=` — `font_weight=bold`; a `font_family { … }` holds a font file for each weight"),
        "columns" => Some("a Grid's tracks are `cols=[…]`"),
        "icon" | "icon_size" => Some("a Button with a picture holds an Image (`Button { Image source=\"res://…\", 24x24 }`)"),
        "rows" => Some("Grid rows are `row { }` lines (`row height=40 { … }`)"),
        "mouse_filter" => Some("input is `interactive=true` (claims it) or `interactive=false` (hit-invisible)"),
        "duration" | "easing" | "anim" | "delay" | "duration_each" => Some("timing belongs on a `transition` line (`transition any -> held duration=0.1`); a `when` holds standing values"),
        "solid_until" => Some("a plateau is spelled in `stops=` (`stops=[c@0, c@0.94, c/0@1]`)"),
        "inset" | "anchors_margin" => Some("placement is `margin=` / `halign=` / `valign=` / `width=` / `height=`"),
        "modulate" | "tint" => Some("a whole-node fade is `opacity=`; a fill is `color=` (Rectangle, Circle) or `background=`"),
        "translate" => Some("motion has no axisless translate — `translate.x=` / `translate.y=`"),
        "orientation" => Some("direction is the kind: `Column` runs down, `Row` runs across"),
        "flat" => Some("a plain button is `background=transparent`"),
        "visible" => Some("presence is `visibility=visible|space_only|gone`"),
        "style" => Some("a node wears a style with a dot, after its name: `Button ok .Primary`"),
        "horizontal_scroll_mode" | "vertical_scroll_mode" | "scroll_horizontal" | "scroll_vertical" => Some("a Scroll's pan axes are `allow=horizontal|vertical|both`"),
        _ => None,
    };
    if let Some(hint) = dialect {
        return format!("`{word}=` is not a gogo word — {hint}");
    }
    let words = kind_words(kind);
    if let Some(near) = nearest_word(word, &words) {
        return format!("`{word}=` is not a property — did you mean `{near}=`?");
    }
    let own = kind_own_words(kind);
    let name = kind_name(kind);
    if own.is_empty() {
        format!("`{word}=` is not a property — a `{name}` line takes no properties")
    } else {
        format!("`{word}=` is not a property of a {name} — its own words: {}", own.iter().map(|w| format!("`{w}`")).collect::<Vec<_>>().join(", "))
    }
}

/// The message for a real gogo word on a kind that does not take it: says
/// whose word it is and, where one exists, the word this kind uses instead.
fn wrong_kind(key: PropKey, kind: Kind) -> String {
    let word = key.word();
    let name = kind_name(kind);
    let shows_text = legal(kind, PropKey::Text);
    let leaf = matches!(kind, Kind::Rectangle | Kind::Circle | Kind::Gradient | Kind::Image | Kind::Surface | Kind::Divider);
    // A kind with words of its own and neither a fill nor a plate: a
    // seat, a Grid's `row`, a choice.
    let draws_nothing = !legal(kind, PropKey::Background) && !legal(kind, PropKey::Color) && kind != Kind::Gradient && !kind_words(kind).is_empty();
    let is_press = matches!(kind, Kind::Button | Kind::WindowButton | Kind::Check | Kind::Radio | Kind::Toggle | Kind::DropDown | Kind::ListItem | Kind::Tab | Kind::TreeItem);
    match key {
        _ if kind == Kind::Run => format!("`{word}=` on a Run — a Run is a format on its Label's words, and takes `font=`, `font_size=`, `font_color=`, `background=`, `bold=`, `italic=`, `underline=` and `url=`; the Label takes the box's words"),
        PropKey::ClipText | PropKey::TextHalign | PropKey::TextValign if kind == Kind::Document => format!("`{word}=` on a Document — its lines start at its left edge and go down from its top, and they fold at its width with `wrap=true`; a text placed in its box is a Label's"),
        PropKey::Text if kind == Kind::DropDown => "`text=` on a DropDown — it shows the words of the row that is picked (`Radio small text=\"Small\"`), so it has none of its own".to_string(),
        PropKey::Wrap | PropKey::ClipText | PropKey::TextHalign | PropKey::TextValign if kind == Kind::DropDown => format!("`{word}=` on a DropDown — it shows the row picked on one line, from its left edge, cut where the box ends"),
        PropKey::Url => format!("`url=` is a Run's word: the address a press on the words a Label's `text=rich\"…\"` marks with `[words](name)` opens — a {name} opens an address from code, with its `on:activate=`"),
        PropKey::FontWeight | PropKey::Italic => format!("`{word}=` is a word of a box that shows text (a Label, a Button, an Input, a Check, a Radio, a Toggle) and of a Run — a {name} shows none; write it on the box whose words it turns"),
        PropKey::Underline => format!("`{word}=` is a Run's word, for the words a Label's `text=rich\"…\"` marks with `[words](name)`"),
        PropKey::ClipText if matches!(kind, Kind::Button | Kind::WindowButton | Kind::Check | Kind::Radio | Kind::Toggle) => format!("`clip_text=` cuts a Label's text — a {name} folds its own text with `wrap=true`; to cut it, give the {name} a Label (`{name} {{ Label text=\"…\", clip_text=end }}`)"),
        PropKey::Wrap | PropKey::ClipText if kind == Kind::Input => format!("`{word}=` is a Label's word — an Input shows one line of text, or many that fold at its width with `multiline=true`"),
        PropKey::TextHalign | PropKey::TextValign if kind == Kind::Input => format!("`{word}=` places a Label's text in its box — an Input's text starts at its left edge, centered top to bottom"),
        PropKey::Multiline | PropKey::CommitOnEnter => format!("`{word}=` is for a field the user types in, an Input — a {name} takes no typing"),
        PropKey::Value if kind == Kind::Input => "`value=` on an Input — the field's text is `text=`".to_string(),
        PropKey::Valign | PropKey::Aspect | PropKey::Overlay if kind == Kind::Tab => format!("`{word}=` on a Tab moves nothing — a Tabs places its tabs itself; a tab takes `halign=`, `width=`, `max_width=` and `max_height=`"),
        PropKey::Valign | PropKey::Aspect | PropKey::Overlay if kind == Kind::TreeItem => format!("`{word}=` on a TreeItem moves nothing — a Tree places its rows itself; a row takes `halign=`, `width=`, `max_width=` and `max_height=`"),
        PropKey::Select if kind == Kind::Tabs => "`select=` on a Tabs — one tab is always picked; a list that picks many rows, or none, is a `List`".to_string(),
        PropKey::Valign | PropKey::Aspect | PropKey::Overlay if kind == Kind::ListItem => format!("`{word}=` on a ListItem moves nothing — a List places its rows itself; a row takes `halign=`, `width=`, `max_width=` and `max_height=`"),
        PropKey::Source | PropKey::Loading | PropKey::Release if kind == Kind::Surface => format!("`{word}=` is for a picture file, an Image's — a Surface's picture comes from the program's code (`Runtime::set_picture`)"),
        PropKey::Background | PropKey::Color | PropKey::ColorA | PropKey::CornerRadius | PropKey::BorderThickness | PropKey::BorderColor | PropKey::OutlineThickness | PropKey::OutlineColor if kind == Kind::Surface => format!("`{word}=` on a Surface — gogo draws nothing of a Surface, the program's code does; a plate is a Rectangle or a Panel under it in a `Layers`"),
        PropKey::Draw => format!("`draw=` says how the program's code fills a Surface — gogo draws a {name} itself"),
        PropKey::Depth => format!("`depth=` gives the program's own draw calls a depth buffer, in a `Surface draw=gpu` — gogo draws a {name} itself, in paint order"),
        PropKey::Side | PropKey::Align => format!("`{word}=` says where a Popup opens against the node it is written in — a {name} is placed by its parent"),
        PropKey::CaptureMouse => format!("`capture_mouse=` hides the cursor and hands every move of the mouse to a `Surface` — a {name} takes the mouse where the cursor is, with `interactive=true`"),
        PropKey::Background | PropKey::Color | PropKey::ColorA if draws_nothing && kind == Kind::Seat => format!("`{word}=` on a seat — a seat draws nothing: it is an empty socket, and the plate belongs to the node that sits in it"),
        PropKey::Background | PropKey::Color | PropKey::ColorA if draws_nothing => format!("`{word}=` on a {name} — a {name} draws nothing of its own; a plate is a Panel's `background=`, around it or inside it"),
        PropKey::Color if shows_text => format!("`color=` on a {name} — text is `font_color=`, the plate is `background=`"),
        PropKey::Color if kind == Kind::Gradient => "`color=` on a Gradient — a Gradient paints its `stops=`".to_string(),
        PropKey::StopColor(_) | PropKey::StopOffset(_) => format!("`stop_<n>_color`/`stop_<n>_offset` keep a Gradient's declared stops live — a {name} has no stops"),
        PropKey::Color | PropKey::ColorA => format!("`{word}=` is the fill of a Rectangle or Circle — a {name}'s plate is `background=`, a fade is `opacity=`"),
        PropKey::Background if kind == Kind::Gradient => "`background=` on a Gradient — a Gradient paints its `stops=`".to_string(),
        PropKey::Background => format!("`background=` on a {name} — its fill is `color=`"),
        PropKey::CornerRadius | PropKey::BorderThickness | PropKey::BorderColor | PropKey::ClipContents if kind == Kind::Circle => format!("`{word}=` on a Circle — a Circle is not a box; it has a `color=` and a ring (`border_thickness=`, `border_color=`)"),
        PropKey::OutlineThickness | PropKey::OutlineColor => format!("`{word}=` is a line inside a box's edge, over what is in the box — a {name} takes none; wrap it in a Panel"),
        PropKey::CornerRadius | PropKey::BorderThickness | PropKey::BorderColor | PropKey::ClipContents => format!("`{word}=` shapes a box's plate — a {name} has none; wrap it in a Panel"),
        PropKey::Padding | PropKey::PaddingLeft | PropKey::PaddingTop | PropKey::PaddingRight | PropKey::PaddingBottom if leaf => format!("`{word}=` is air inside a box around its children or text — a {name} has neither; outer air is `margin=`"),
        PropKey::Allow if kind == Kind::Tree => "a Tree pans down, always: its rows lie top to bottom — it takes no `allow=`".to_string(),
        PropKey::Layout if kind == Kind::Tree => "a Tree's rows lie top to bottom, each moved in by its `level=` — it takes no `layout`; rows that lie another way are a `List`'s".to_string(),
        PropKey::Allow if kind == Kind::List => "a List picks its pan axis with `layout`, not `allow=` — `layout Row` pans sideways, anything else pans down".to_string(),
        PropKey::Allow if kind == Kind::Tabs => "a Tabs picks its pan axis with `layout`, not `allow=` — `layout Row` pans sideways, anything else pans down".to_string(),
        PropKey::Allow | PropKey::Bars => format!("`{word}=` picks a Scroll's pan axes — a {name} does not scroll"),
        PropKey::ScrollbarSide => format!("`scrollbar_side=` places the scroll bar of a Scroll, a List, a Tree, a Tabs or a Document — a {name} does not scroll"),
        PropKey::RowHeight => format!("`row_height=` is how tall the rows of a Grid, a List or a Tree are — a {name} has no such rows"),
        PropKey::RowType => format!("`type=` is a word of a List's or a Tree's row (`ListItem`, `TreeItem`): it picks the template for that type of row — a {name} is no such row"),
        PropKey::Cols => format!("`{word}=` lays out a Grid or Tiles — a {name} has no tracks"),
        PropKey::Spacing => format!("`spacing=` separates a stack's children (Column, Row, Flow, Grid, Tiles, List) — a {name} stacks nothing"),
        PropKey::Text | PropKey::FontSize | PropKey::FontColor | PropKey::Wrap | PropKey::ClipText | PropKey::TextHalign | PropKey::TextValign => {
            // The text kinds that take THIS word: `clip_text=` is a
            // Label's alone, and an Input takes neither `wrap=` nor the
            // two alignment words.
            let takers: Vec<&str> = [Kind::Label, Kind::Button, Kind::Check, Kind::Toggle, Kind::Radio, Kind::Input].into_iter().filter(|k| legal(*k, key)).map(kind_name).collect();
            format!("`{word}=` belongs to a box that shows text ({}) — a {name} shows none", takers.join(", "))
        }
        PropKey::IsPlaying => format!("`is_playing=` plays the motion in an Image's picture — a {name} shows no picture; a box of the page moves with an `anim`"),
        PropKey::Source | PropKey::Fit | PropKey::Loading | PropKey::Release => format!("`{word}=` is an Image word — a {name} shows no picture"),
        PropKey::TextFit | PropKey::TextFlip => format!("`{word}=` stretches a Label's one glyph over its box — a {name} has no glyph to stretch"),
        PropKey::Stops | PropKey::GradientFill | PropKey::Angle | PropKey::GradientRepeat => format!("`{word}=` is a Gradient word — a {name}'s one color is `background=`"),
        PropKey::From | PropKey::Sweep if kind == Kind::Slot => format!("`{word}=` is a radial kind's config — it goes inside the kind: `automatic=arc(from=-135, sweep=270) by $value in $min..$max`, in a widget"),
        PropKey::From | PropKey::To => format!("`{word}=` aims a Gradient (0..1 box points) or an Arc (degrees) — a {name} takes neither"),
        PropKey::Width | PropKey::Height | PropKey::Size | PropKey::Halign | PropKey::Valign if kind == Kind::Splitter => format!("`{word}=` on a Splitter — its Row or Column says how long it is, and `thickness=` how thick its line is; the sizes a person drags are its panes'"),
        PropKey::Thickness => format!("`thickness=` is how thick an Arc's stroke, a Splitter's line or a Divider is — a {name} draws none of them"),
        PropKey::Sweep => format!("`{word}=` is an Arc word — a {name} sweeps nothing"),
        PropKey::Dash => format!("`dash=` dashes an Arc's stroke — a {name}'s ring or border dashes with `border_dash=`"),
        PropKey::Value | PropKey::Min | PropKey::Max | PropKey::Step => format!("`{word}=` belongs to a Slider, a Toggle or a choice — a {name} holds no value"),
        PropKey::ToggleMode if is_press => format!("`toggle=` is a Button's word (a Button that stays down until the next tap) — a {name} keeps its state from tap to tap already"),
        PropKey::ToggleMode => format!("`toggle=` is a Button's word (a Button that stays down until the next tap) — a {name} takes no taps"),
        PropKey::SelectedProp | PropKey::TapPulse | PropKey::PressTilt => format!("`{word}=` belongs to a press surface (Button, Check, Toggle, Radio, ListItem) — a {name} is not pressed"),
        PropKey::AutorepeatAfterSec | PropKey::AutorepeatPerSec | PropKey::AutorepeatSpeedUpSec => format!("`{word}=` is a Button's word (a Button that repeats while held) — a {name} does not repeat"),
        PropKey::Select => format!("`select=` is a List word — a {name} selects nothing"),
        PropKey::Automatic => format!("`automatic=` is a slot word — a {name} is not a slot"),
        PropKey::DisabledOpacity => "`disabled_opacity=` is page-wide — write it in the top `theme { }` block".to_string(),
        PropKey::Indent if kind == Kind::TreeItem => "`indent=` is the Tree's word — every level moves a row's content in by it: write it once, on the `Tree` line".to_string(),
        PropKey::Indent if kind.holds_rows() || kind.is_row() => format!("`indent=` is how far a `Tree` moves a row's content in for each `level=` — a {name} has no levels"),
        PropKey::Level | PropKey::LeafProp => format!("`{word}=` is a `TreeItem`'s word, a row of a `Tree` (how deep it sits, and that it does not open) — a {name} is no such row"),
        PropKey::Indent | PropKey::Bullet => format!("`{word}=` is a text theme's word, on its `list` line (`text_theme Reader {{ list {word}=… }}`) — a {name}'s lists take it from the text theme it picks"),
        PropKey::TextTheme => format!("`text_theme=` picks the looks of a Label's or a Document's rich text — a {name} shows none; a box picks one for everything under it with a `theme text_theme=…` line in its body"),
        _ => {
            let own = kind_own_words(kind);
            if own.is_empty() {
                format!("`{word}=` on a `{name}` line — it takes no properties")
            } else {
                format!("`{word}=` is not a {name} word — its own words: {}", own.iter().map(|w| format!("`{w}`")).collect::<Vec<_>>().join(", "))
            }
        }
    }
}

pub struct Compiler<'a> {
    page: Page,
    diags: Vec<Diagnostic>,
    loader: Loader<'a>,
    options: CompileOptions<'a>,
    styles: HashMap<String, StyleDef>,
    widgets: HashMap<String, WidgetDef>,
    palette: HashMap<String, Color_Straight_Srgb_4xU8_RGBA>,
    /// The variant-flipping words, (light, dark) — `page::MODE_COLORS`.
    /// Overrides live in `palette`/`palette_dark`, which `palette_lookup`
    /// checks first, so a plain-block override replaces both halves and a
    /// `theme dark { }` one the dark half (REFERENCE.md).
    mode_palette: HashMap<String, (Color_Straight_Srgb_4xU8_RGBA, Color_Straight_Srgb_4xU8_RGBA)>,
    /// `theme dark { red = … }` overrides — read only while the active
    /// variant is `dark` (GPAR88).
    palette_dark: HashMap<String, Color_Straight_Srgb_4xU8_RGBA>,
    /// Word-to-word overrides in a `theme dark { }` block.
    palette_links_dark: HashMap<String, String>,
    /// Widget param scopes, innermost last.
    scopes: Vec<HashMap<String, AstValue>>,
    /// For each scope in `scopes`: the path of the widget instance it
    /// belongs to, or `None` for a plain widget's scope.
    ///
    /// Needed to tell a control's own `$value` (which changes while the
    /// page runs, so a property reading it must follow it) from any other
    /// `$name`. Pushed and popped together with `scopes`; a lookup that
    /// sets the inner scopes aside reads it by the same index.
    scope_roots: Vec<Option<String>>,
    /// Set by `value()` when the value just compiled read a control's
    /// `$value`: that control's path.
    ///
    /// Needed because `value()` returns the number alone, and its caller
    /// has to learn that this number moves while the page runs.
    ///
    /// `prop_checked` clears it before the call and takes it after;
    /// other callers of `value()` leave a stale one behind, which the
    /// next `prop_checked` clears.
    value_read: Option<String>,
    /// Set by `value()` when the value just compiled was `round(…)`: its
    /// step. Needed for the same reason as `value_read`, and cleared the
    /// same way: a text shows as many digits as the step has.
    round_step: Option<f32>,
    /// Set by `prop_checked` for the property it just compiled, when that
    /// property follows a control's `$value`: (control path, rounding
    /// step). `node()` moves it onto the TmpNode.
    prop_follow: Option<(String, f32)>,
    /// Widget-scoped styles, alive while that widget's body builds
    /// (innermost last). Lookups walk this before the page styles, so a
    /// scoped `Row` shadows a page `Row` and vanishes when the body is
    /// done (GP32, the shipped scoping).
    style_scopes: Vec<HashMap<String, StyleDef>>,
    /// Instance prefixes of widgets that take input: only their own
    /// scoped anims may target `slot.<name>.<motion word>` lanes.
    widget_scopes: HashSet<String>,
    /// While a widget instance's body builds: its declared states, so
    /// `when <name>`/`transition` words bind to `State::Custom` (GPAR116).
    custom_state_stack: Vec<Vec<String>>,
    /// One entry per widget body being built, the innermost last
    /// (`ArrangementScope`). Empty while a line of the page itself is
    /// compiled; a slot's fill and an instance's own line are compiled
    /// with the innermost entry set aside, where they were written.
    arrangement_scopes: Vec<ArrangementScope>,
    /// Per widget that declares arrangements and is used on this page:
    /// the place of its first name in `Page::widget_arrangement_names`,
    /// and its names in the order they sit there.
    widget_arrangement_runs: HashMap<String, (u32, Vec<String>)>,
    /// Per widget that declares anims and is used on this page: its
    /// anims' names in the order every instance lists its copies in
    /// `Page::widget_anim_names`.
    widget_anim_orders: HashMap<String, Vec<String>>,
    /// Directory stack of the include chain (GPAR35): a nested `uses`
    /// resolves against the INCLUDING file's directory, so the loader
    /// always sees one path shape — from the top file's own directory.
    use_dirs: Vec<String>,
    /// The file the line being compiled is in: 0 = the file that is
    /// compiled, k = the k-th `uses` file read (`uses_read[k - 1]`).
    /// Every diagnostic takes its file from here (`error`).
    ///
    /// Needed because a widget's body, a style and a `when` block are
    /// compiled where they are used, long after their file was read:
    /// the node, the `when` or the property being compiled says which
    /// file it is from (`AstNode::origin`), and this follows it.
    origin: u16,
    /// The nodes of the page written in a `uses` file, each with that
    /// file (`origin`), lowest node first: for the checks that run once
    /// the tree stands (`error_at`). A node not listed is a line of the
    /// file that is compiled, so a page that uses no widget keeps
    /// nothing here.
    node_origins: Vec<(NodeId, u16)>,
    /// `<instance>/<body-root name>` -> `<instance>` (GPAR95): the root
    /// keeps its body name as an address after the instance name replaces
    /// it, so `a/root.opacity` in an anim or response still binds.
    root_aliases: HashMap<String, String>,
    node_whens: Vec<Vec<WhenTmp>>,
    /// The file of each `when` of `page.whens`, by its place in that list
    /// (an `origin`); `transition_origins` and `prop_transition_origins`
    /// the same for `page.transitions` and `page.prop_transitions`.
    ///
    /// Needed so a message that points at another of those lines names
    /// its file (`place`): the page keeps their lines alone.
    when_origins: Vec<u16>,
    transition_origins: Vec<u16>,
    prop_transition_origins: Vec<u16>,
    /// The key table when `options.keys` is `None` (see `CompileOptions`).
    local_keys: Keys,
    /// The image table when `options.images` is `None`.
    local_images: Images,
    /// Top-level `when <arrangement> { node.prop = v }`, applied after the tree exists.
    /// Top-level poses, resolved at finish: (state, `node.prop = value`
    /// lines, block line, default). `default` = a hostless widget's own
    /// `when screen.*` pose (D14): it ranks as line 0 and never clashes, so
    /// a page's pose on the same instance wins.
    /// The last part of each: the file the block is in (`AstProp::origin`).
    deferred_whens: Vec<(State, Vec<AstItem>, u32, bool, u16)>,
    /// Each `unused_keys_to=` name, in its scope (`inst/files`), with its
    /// line and file: checked once every box is built.
    unused_keys_names: Vec<(String, u32, u16)>,
    /// The line each box's words are written on
    /// (`CompileOptions::keeps_word_lines`).
    word_lines: WordLines,
    /// Where the names of the files read so far are written
    /// (`CompileOptions::keeps_word_lines`).
    written_names: WrittenNames,
    /// Top-level property rules (`transition commandBar.opacity
    /// duration=0.4`), compiled at finish — they name nodes.
    deferred_prop_transitions: Vec<AstNode>,
    /// `anim` declarations, compiled after the tree exists (they name
    /// nodes): (the widget-instance scope they were declared in — `""` at
    /// the top of the file — and the declaration).
    anim_decls: Vec<(String, AstNode)>,
    /// `page_transition` blocks, compiled after the anims: their bare
    /// steps move the page's root.
    page_transition_decls: Vec<AstNode>,
    /// The file each block of `Page::page_transitions` is written in, as
    /// an origin (`enter_origin`).
    page_transition_origins: Vec<u16>,
    /// Every Image line with a picture file, as it was compiled, and whether
    /// the line or a `when` in its block says `is_playing=`; those that
    /// nothing plays go to `unplayed_pictures` (`check_played_pictures`).
    image_lines: Vec<(UnplayedPicture, bool)>,
    unplayed_pictures: Vec<UnplayedPicture>,
    /// Every `part.<id>.<word>` the file writes, on an Image's line, in
    /// a `when` and in an anim: the word, its line and its file. After
    /// the anims, `named_parts` is made of them.
    part_words_written: Vec<(String, u32, String)>,
    named_parts: Vec<NamedPart>,
    /// style name -> the nodes wearing it (file order): `each .Style`
    /// fan-outs and per-wearer `self` anim binding read it (GP40).
    style_wearers: HashMap<String, Vec<NodeId>>,
    /// Anim lanes whose written target was `self`: (anim, index into
    /// `page.anims`). A style's `transition anim=` re-binds these to each
    /// wearer (the shipped rule: `self` targets the node a style is
    /// applied to); everywhere else `self` stays the scope root.
    self_lanes: Vec<(StrId, u32)>,
    root_seen: bool,
    names: std::collections::HashSet<String>,
    /// `uses` paths already brought in (a diamond import is one import).
    used: std::collections::HashSet<String>,
    /// The same paths in the order met (`Compiled::uses`).
    uses_read: Vec<String>,
    /// The signals the file's `page` block declares
    /// (`Compiled::page_signals`).
    page_signals: Vec<SignalDecl>,
    /// Box `backdrop in=<name>` names, until `finish` finds its node:
    /// the name, the line, and where the page's root writes it
    /// (`written_box`).
    backdrop_in: Option<(String, u32, Option<bool>)>,
    /// The handlers the `backdrop` line's `on:<signal>=` words wire,
    /// until the root is compiled: the backdrop page's signals come on
    /// the root, as a child page's come on its box.
    backdrop_wires: Vec<OnHandler>,
    /// Depth of `choice { }` scopes around the node being compiled — the
    /// Check/unnamed-Radio fences fire anywhere inside one.
    choice_depth: u32,
    /// Widget instances being expanded, outermost first: body names are
    /// per instance (`inst/name`), so a widget used twice never collides.
    prefix: Vec<String>,
    unnamed_instances: u32,
    /// Widget declarations being expanded, outermost first. Needed
    /// because a widget that instances itself — directly or through
    /// another widget — would expand forever: the guard turns the cycle
    /// into a named build error instead of a compiler stack overflow
    /// (GPAR69). Slot-fill content is written one scope out (`outer`),
    /// so a widget CAN fill its own slot from an instance site.
    widget_stack: Vec<String>,
    /// Set by `automatic()` for the slot being compiled; `node()` moves it
    /// onto the TmpNode (GP33).
    pending_driver: Option<PendingDriver>,
    /// A List by its line and name, and whether its own line and style
    /// left `width=` and `height=` unwritten: read before the List takes
    /// the room of its scroll axis by default.
    ///
    /// Needed by the check of a `when` that turns a List's `layout` onto
    /// its other axis: that axis' size must be written somewhere.
    list_sizes_unwritten: Vec<(u32, StrId, bool, bool)>,
    /// The row kind whose `template` is being made into a widget
    /// (`widget`), `None` at every other time: a template's host is its
    /// row, which no widget a file declares may name.
    template_host: Option<Kind>,
    /// (host, state) of each `when` a host widget or a row's `template`
    /// answers its host by, as the whens are stored.
    ///
    /// Needed so a row's default look for a state steps aside when its
    /// template answers that state.
    host_answered: Vec<(NodeId, State)>,
    /// A List by its line and name as written, and what its templates
    /// cover: from where the templates are read to where the List's node
    /// is made.
    list_templates: HashMap<(u32, Option<String>), TemplateCover>,
    /// A List by its line and name, and what its templates cover: for
    /// the check of a `when` that writes its `layout`.
    list_covers: Vec<(u32, StrId, TemplateCover)>,
    /// The `template` lines of the Documents read so far
    /// (`list_text_templates`).
    text_templates: Vec<text_template::ReadTemplate>,
    /// A `CodeLines` was read: where each is gets checked.
    has_code_lines: bool,
    /// Each with its slot, awaiting arena lookups.
    pending_drivers: Vec<(NodeId, PendingDriver)>,
    /// GP52 `behavior slider` rows awaiting arena ids.
    pending_behaviors: Vec<PendingBehavior>,
    /// (node, property, control root path, rounding step) rows awaiting
    /// arena lookups — `Page::value_follows`.
    pending_follows: Vec<(NodeId, PropKey, String, f32)>,
    /// Every Label's `text=rich"…"` read at its line (`sentence`), in the
    /// file's order: sentence `n` is the Label whose `text=` holds rich
    /// text `n`. Its `Run`s are found when the arena's ids exist.
    pending_sentences: Vec<PendingSentence>,
    /// Every Document's `text=rich"…"` read at its line, with its key
    /// (`document_markdown`).
    markdown_texts: Vec<(StrId, KeyId)>,
    fills: Vec<Fills>,
    /// Per widget instance being expanded, the innermost last: what its
    /// placement's `on:<signal>=` words wire (`Wiring`). Set aside with
    /// the instance's scope for a line written one file out (`outer`).
    wirings: Vec<Wiring>,
    /// The signal the `on:` word compiled last raises, when nobody hears it.
    unheard: Option<Unheard>,
    /// Per widget instance being expanded: `slot.<name>.<prop>=` writes
    /// (already checked at their declaration) waiting for their slot
    /// node to build — style writes first, instance-line writes after,
    /// so the later-wins read gives the closest writer the last word.
    slot_writes: Vec<HashMap<String, Vec<AstProp>>>,
    /// A `for=` style's `when` state words, checked in `finish` (GP40
    /// step 2): an arrangement word is the view's to declare, and the
    /// view may not have built when the style is read. (style, target,
    /// word, line).
    pending_style_states: Vec<(String, String, String, u32, u16)>,
    /// A plain style's custom state landing on a control type that
    /// declares it (style, word, type, style line) — `finish` draws the
    /// D2 advisory when exactly one type is in the set.
    d2_lands: Vec<(String, String, String, u32)>,
    /// The nodes whose width (0) or height (1) a `when` block writes, by
    /// name, gathered from the whole file before its nodes compile. Needed
    /// by `size_pair_guard`: on such a node a floor or a cap beside the
    /// exact size bounds what the `when` asks for.
    posed_sizes: std::collections::HashSet<(String, usize)>,
    /// The next node to compile is a pane beside a `Splitter`: the side the
    /// bar sizes, 0 its width, 1 its height. The node takes it as it
    /// starts. Needed before its own line is read: a pane may write a
    /// floor and a cap beside its exact size, where any other node may not.
    pane_side: Option<usize>,
    /// The line being read is in the strip of a Dock's group, a `Tabs` the
    /// build wrote: the Dock puts its tabs in, and the file none.
    is_in_strip: bool,
    /// While a Gradient's own line compiles: its name and the
    /// gradient-only words it carries, so G2003's Rectangle rewrite can be
    /// spelled out (`check_stops`).
    stops_ctx: Option<(String, Vec<String>)>,
    /// The item binding while a repeat template compiles (`item`, or
    /// `as $brush`): `$<binding>.<field>` values become `Value::VItem`
    /// for `set_items` to fill per clone (GPAR108).
    repeat_binding: Option<String>,
    /// In a `repeat`'s row: how many words of `prefix` are the level's the
    /// `repeat` is on (`Compiler::menu_node`).
    row_level: Option<usize>,
    /// How many `Menu`s the line being built is in.
    menu_depth: u32,
    /// Who hears the pick, while a DropDown is built: its Radios are rows of
    /// its list (`compile/drop_down.rs`).
    drop_rows: Option<drop_down::DropRows>,
    /// Above 0 while a `when` response compiles: G2004 (invisible
    /// pigment) guards STATIC pigment only — a `when` endpoint keeps its
    /// alpha-0 value (fading a color out is the point).
    in_when: u32,
    /// The widgets the file being read declares, each with whether it
    /// takes input or holds a value, and its line (`document`).
    declared_here: Vec<(String, bool, u32)>,
    /// Theme entry kinds seen per variant — a second `theme { Slider … }`
    /// prototype for one kind is a silent first-wins without this.
    theme_entry_kinds: Vec<(String, StrId)>,
    /// The file's `text_theme` blocks, as written (`place_text_themes`).
    text_themes: Vec<TextThemeAst>,
    /// Each text theme's Check template, by the theme's name
    /// (`make_task_templates`): the one its `task` line's style gives,
    /// that of a text theme it starts from, else gogo's.
    task_template_of: Vec<(String, NodeId)>,
    /// The names of the `theme <variant> { }` blocks read, each with its
    /// line: a text theme may not take one (G6007).
    theme_variants: Vec<(String, u32)>,
    /// Every `text_theme=` that picks a text theme, with its line and its
    /// file: checked at `finish`, once every block is known (G6008).
    text_theme_picks: Vec<(StrId, u32, u16)>,
    /// A DEFAULT-variant theme entry's `.Style` names per kind word
    /// (`theme {{ Fader .Chunky }}`), worn FIRST — weakest — at every
    /// node build of that kind, plus the entry line's own prop keys
    /// (the line out-ranks its style, so the style's copies of those
    /// keys are filtered at the wear).
    entry_styles: HashMap<String, (Vec<String>, Vec<String>)>,
    /// Palette overrides whose value was a bare palette word (`red =
    /// green`): the chain the circular-override fence walks (G6005).
    palette_links: std::collections::HashMap<String, String>,
    /// Repeats found while building: (the repeat's name, the binding,
    /// the key field — `NO_STR` = the item is its own key, `capacity=`,
    /// keyed?). `finish` resolves them to `Page::repeats` once ids exist.
    pending_repeats: Vec<(StrId, StrId, StrId, u32, bool)>,
    /// The Docks whose lines are read, until their nodes have their ids
    /// (`list_docks`).
    dock_drafts: Vec<dock::DockDraft>,
    /// The bodies `template` lines made, by their roots.
    row_bodies: Vec<(NodeId, RowBody)>,
    /// Arrangement names of the built page this compile keeps the
    /// numbers of (`compile_keeping_numbers`), in the build's order: name
    /// `k` is declared into place `k` of `Page::arrangements`. Empty for
    /// any other compile.
    built_arrangements: Vec<StrId>,
    /// Per widget of the built page that declares arrangements: the
    /// widget's name and its arrangement names in the build's order
    /// (`compile_keeping_numbers`). A widget's names are written into
    /// `Page::widget_arrangement_names` in that order, so the place a
    /// program's `enum <Widget>Arrangement` holds still names the same
    /// arrangement. Empty for any other compile.
    built_widget_arrangements: Vec<(StrId, Vec<StrId>)>,
    /// Per widget of the built page that declares anims: the widget's
    /// name and its anims' names in the build's order
    /// (`compile_keeping_numbers`). Every instance lists its copies in
    /// that order, so the place a program's `enum <Widget>Anim` holds
    /// still names the same anim. Empty for any other compile.
    built_widget_anims: Vec<(StrId, Vec<String>)>,
}

/// Whether a property holds a color, or a list of them: a bare word given to
/// it is one of the palette's. `font_color=` counts (GPAR30).
pub(crate) fn is_color_key(key: PropKey) -> bool {
    matches!(key, PropKey::Background | PropKey::Color | PropKey::BorderColor | PropKey::OutlineColor | PropKey::Stops | PropKey::FontColor | PropKey::SelectionColor | PropKey::HighlightColor | PropKey::CaretLineColor | PropKey::StopColor(_) | PropKey::HeaderBackground)
}

/// A value as the file spells it, for a message.
/// The `keys` words of a `KEYS_*` mask, for messages: `arrows, home_end`.
fn key_group_words(mask: u8) -> String {
    let mut words: Vec<&str> = Vec::new();
    for (bit, word) in [(KEYS_ARROWS, "arrows"), (KEYS_HOME_END, "home_end"), (KEYS_ENTER, "enter"), (KEYS_SPACE, "space")] {
        if mask & bit != 0 {
            words.push(word);
        }
    }
    words.join(", ")
}

/// What drives an `automatic=` slot, read at its line: an `AutoDriver`
/// whose widget is a path until the arena's ids exist.
#[derive(Clone, Debug)]
struct PendingDriver {
    /// The widget instance whose `$value` or state it is ("a/b").
    root: String,
    /// `node` and `root` are filled in once they have ids.
    driver: AutoDriver,
}

/// A Label's sentence read at its line (`Compiler::sentence`), kept
/// until the arena's ids exist, when its `Run`s are found among the
/// Label's children.
struct PendingSentence {
    english: StrId,
    key: KeyId,
    /// The names its `[words](name)` give, each once, in order.
    runs: Vec<String>,
    /// Its `{$name}` values, compiled where the line is: a widget's
    /// parameter is in scope there.
    values: Vec<(StrId, Value)>,
    /// The names its `{name}` boxes give, in order, a name each time it
    /// is written.
    children: Vec<String>,
    /// Read by Markdown's reader (`Sentence::is_markdown`).
    is_markdown: bool,
    line: u32,
    /// The file the line is in (`AstNode::origin`).
    origin: u16,
}

pub(crate) fn spell(v: &AstValue) -> String {
    // A color as it is written: in `alpha(…)` when it has an alpha of
    // its own, with its stop's place after it.
    let color = |written: String, opacity: &Option<f32>, pos: &Option<f32>| {
        let mut s: String = match opacity {
            Some(o) => format!("alpha({written}, {o})"),
            None => written,
        };
        if let Some(p) = pos {
            s.push_str(&format!("@{p}"));
        }
        s
    };
    match v {
        AstValue::Bool(b) => b.to_string(),
        AstValue::Num { value, unit } => format!("{value}{unit}"),
        AstValue::Color { rgba: [r, g, b, 255], opacity, pos } => color(format!("#{r:02X}{g:02X}{b:02X}"), opacity, pos),
        AstValue::Color { rgba: [r, g, b, a], opacity, pos } => color(format!("#{r:02X}{g:02X}{b:02X}{a:02X}"), opacity, pos),
        AstValue::Str { text, .. } => format!("\"{text}\""),
        AstValue::Rich { text, .. } => format!("rich\"{text}\""),
        AstValue::Ref { name, opacity, pos } => color(format!("${name}"), opacity, pos),
        AstValue::Named { name, value } => format!("{name}={}", spell(value)),
        AstValue::Ident { word, opacity, pos } => color(word.clone(), opacity, pos),
        AstValue::Index { word, index } => format!("{word}[{index}]"),
        AstValue::Size { w, h } => format!("{}x{}", w.map(|x| x.to_string()).unwrap_or_default(), h.map(|x| x.to_string()).unwrap_or_default()),
        AstValue::Call { name, args } => format!("{name}({})", args.iter().map(spell).collect::<Vec<_>>().join(", ")),
        AstValue::List(items) => format!("[{}]", items.iter().map(spell).collect::<Vec<_>>().join(", ")),
        AstValue::Range(a, b) => format!("{}..{}", spell(a), spell(b)),
        AstValue::Math { op, left, right } => format!("{} {} {}", spell(left), op.sign(), spell(right)),
        AstValue::Negated(value) => format!("-{}", spell(value)),
    }
}

pub struct Compiled {
    pub page: Page,
    pub diags: Vec<Diagnostic>,
    /// The key table this compile filled: its own when `options.keys` was
    /// `None` (ids local to this page — `keys.names[key]` spells a `VText`
    /// key), empty when the build's shared table took them.
    pub keys: Keys,
    /// The image table this compile filled, the same way: `images.name(k)`
    /// spells a `VImage` when the compile stood alone.
    pub images: Images,
    /// The files this compile read through `uses`, in the order met, each
    /// as the loader was asked for it (`styles/theme.gogo`). A file that
    /// was not found is listed too. A hot reload watches these beside the
    /// page's own file.
    pub uses: Vec<String>,
    /// Every widget this compile declared, with its code and its signals,
    /// sorted by widget name.
    ///
    /// Needed by the build: it writes each widget's signal enum, and the
    /// routing of every instance of a widget with code.
    pub widgets: Vec<WidgetInfo>,
    /// What the page tells the page it is a child page of: the `signal`
    /// lines of its `page` block, in the order written.
    ///
    /// Needed by the build: it writes the page's `Signal` enum, and for
    /// each `ChildPage` box that names this file, the handler each
    /// signal goes to.
    pub page_signals: Vec<SignalDecl>,
    /// The Image lines that name a picture file and that no
    /// `anim … for=` names.
    ///
    /// Needed by the build: it knows which pictures move, and warns of
    /// each such line, whose Image would show its picture at rest.
    pub unplayed_pictures: Vec<UnplayedPicture>,
    /// The parts of pictures that the page names (`part.<id>.<word>`),
    /// each once a picture, on the Images whose `source=` is written as
    /// a file.
    ///
    /// Needed by the build: it knows which elements of an SVG have an
    /// `id`, and warns of a part that the picture does not have, which
    /// the page would place without anything to see.
    pub named_parts: Vec<NamedPart>,
    /// The file each block of `Page::page_transitions` is written in, in
    /// the blocks' order: as the loader was asked for it
    /// (`styles/slide.gogo`), `""` for the file compiled, or the name
    /// gogo gives one of its own (`own_page_transitions`).
    ///
    /// Needed by the build: it writes one `enum PageTransition` a file
    /// that writes blocks, in that file's module, so code names a block
    /// the same way on every page that uses the file.
    pub page_transition_files: Vec<String>,
    /// The nodes written in a `uses` file, each with that file's place
    /// in `uses` plus one, lowest node first (`file_of`).
    node_origins: Vec<(NodeId, u16)>,
    /// The line each word of a box is written on, and each `when`'s
    /// file; empty unless `CompileOptions::keeps_word_lines` asked.
    pub word_lines: WordLines,
    /// Where the names of the file and of those it `uses` are written, and
    /// the colors its words stand for; empty unless
    /// `CompileOptions::keeps_word_lines` asked. Of a file with a mistake
    /// too.
    pub written_names: WrittenNames,
}

impl Compiled {
    /// The `uses` file the line of `node` is in (`Node::line`): a node a
    /// widget of that file brings. `None`: a line of the file compiled.
    ///
    /// Needed by a tool that goes from a box of the page to the line
    /// that wrote it.
    pub fn file_of(&self, node: NodeId) -> Option<&str> {
        let at: usize = self.node_origins.binary_search_by_key(&node.index(), |(n, _)| n.index()).ok()?;
        self.uses.get(self.node_origins[at].1 as usize - 1).map(String::as_str)
    }
}

/// The line each word of a page's boxes is written on, and the file of
/// each `when` (`CompileOptions::keeps_word_lines`).
///
/// Needed by a tool that shows where a box's words come from: a word may
/// be on the box's line, in a style in another file, or on the line that
/// places a widget.
#[derive(Clone, Debug, Default)]
pub struct WordLines {
    /// Each word as read: its key, its file (0: the file compiled, k:
    /// `files[k - 1]`) and its line. A box's words are in the order the
    /// compiler reads them, so of two words of one key the later wins.
    words: Vec<(PropKey, u16, u32)>,
    /// Each box's words in `words`: (box, first, count), lowest box first.
    boxes: Vec<(NodeId, u32, u32)>,
    /// Each `when`'s file, by where its properties start in
    /// `Page::props`: a `when` the compiler copies or sorts keeps its
    /// properties, so it keeps its file.
    when_files: Vec<(u32, u16)>,
    /// Each line that places a widget, as (file, line, how many widgets'
    /// bodies it is in): `EffectTile btnColorize …`. A box's are side by
    /// side, innermost widget first.
    placing_lines: Vec<(u16, u32, u16)>,
    /// Each widget's outermost box and its lines in `placing_lines`: (box,
    /// first, count), lowest box first.
    placed: Vec<(NodeId, u32, u32)>,
    /// Each box whose line is in a widget's body, with how many widgets'
    /// bodies that is, lowest box first (`widget_depth`).
    depths: Vec<(NodeId, u16)>,
    /// The files `uses` read, as the loader was asked for them
    /// (`Compiled::uses`).
    files: Vec<String>,
}

/// A word written for a box, and where (`WordLines::of`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WordLine<'a> {
    pub key: PropKey,
    /// The file, as `uses` names it; `""` for the file compiled.
    pub file: &'a str,
    /// The line, from 1.
    pub line: u32,
}

/// A part of a picture that a page names (`Compiled::named_parts`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NamedPart {
    pub picture: ImageKey,
    /// The element's `id` in the SVG, as the page writes it.
    pub part: String,
    /// The line that names the part first, from 1.
    pub line: u32,
    /// The file the line is in, as `uses` names it; `""` for the file
    /// compiled.
    pub file: String,
}

/// What a build says of a page that names the part `part` of the
/// picture `file` (G4008), whose parts are `parts` (`None`: a picture
/// with none, such as a PNG).
///
/// Returns `None` when the picture has the part.
pub fn no_such_part(file: &str, part: &str, parts: Option<&[String]>) -> Option<String> {
    /// How many of a picture's parts the message lists.
    const MOST_PARTS_LISTED: usize = 12;
    let part_written: String = crate::outlines::motion::part_id_as_written(part);
    let Some(parts) = parts else { return Some(format!("`part.{part_written}`: `{file}` is no SVG, and only an SVG has parts — the page places nothing here")) };
    if parts.iter().any(|have| have == part) {
        return None;
    }
    let have: String = match parts.len() {
        0 => "no element of the file has an `id`: give one to the element you mean".to_string(),
        count => {
            let listed: Vec<String> = parts.iter().take(MOST_PARTS_LISTED).map(|id| format!("`{}`", crate::outlines::motion::part_id_as_written(id))).collect();
            let more: String = if count > MOST_PARTS_LISTED { format!(" and {} more", count - MOST_PARTS_LISTED) } else { String::new() };
            format!("its parts are {}{more}", listed.join(", "))
        }
    };
    Some(format!("`part.{part_written}`: `{file}` has no element with `id=\"{part}\"`, so the page places nothing here — {have}"))
}

/// An Image line whose picture nothing plays: no `is_playing=`, no
/// `anim … for=` (`Compiled::unplayed_pictures`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnplayedPicture {
    pub picture: ImageKey,
    /// The line of the Image, from 1.
    pub line: u32,
    /// The file the line is in, as `uses` names it; `""` for the file
    /// compiled.
    pub file: String,
    /// The Image's name, with the widgets around it (`card/spark`);
    /// `None` for an Image with no name, which no anim can name.
    pub node: Option<String>,
}

/// A line that places a widget (`WordLines::placing_lines`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacingLine<'a> {
    /// The file, as `uses` names it; `""` for the file compiled.
    pub file: &'a str,
    /// The line, from 1.
    pub line: u32,
    /// How many widgets' bodies the line is in, as
    /// `WordLines::widget_depth` counts them: 0 for a line of the file's
    /// View.
    pub depth: u32,
}

impl WordLines {
    /// The name of file `origin` (`AstProp::origin`); `""` for the file
    /// compiled.
    fn file(&self, origin: u16) -> &str {
        if origin == 0 { "" } else { self.files.get(origin as usize - 1).map_or("", String::as_str) }
    }

    /// The words written for `node` on its line, in its styles and on the
    /// line that places its widget, in the order read: of two words of
    /// one key, the later wins. None for a box the page made while it ran
    /// (a row of a `repeat`).
    pub fn of(&self, node: NodeId) -> impl Iterator<Item = WordLine<'_>> {
        let at: usize = self.boxes.partition_point(|(box_id, _, _)| box_id.index() < node.index());
        let (first, count): (u32, u32) = self.boxes.get(at).filter(|(box_id, _, _)| *box_id == node).map_or((0, 0), |(_, first, count)| (*first, *count));
        self.words[first as usize..(first + count) as usize].iter().map(|(key, origin, line)| WordLine { key: *key, file: self.file(*origin), line: *line })
    }

    /// The lines that place `node` as a widget's outermost box, innermost
    /// widget first. None for every other box.
    ///
    /// Needed because a box keeps the line it is written on, in the
    /// widget's body, and `EffectTile btnColorize …` writes no box of its
    /// own: a tool that goes from a box to its line, or from a line to its
    /// boxes, finds the line that placed the widget here.
    pub fn placing_lines(&self, node: NodeId) -> impl Iterator<Item = PlacingLine<'_>> {
        let at: usize = self.placed.partition_point(|(box_id, _, _)| box_id.index() < node.index());
        let (first, count): (u32, u32) = self.placed.get(at).filter(|(box_id, _, _)| *box_id == node).map_or((0, 0), |(_, first, count)| (*first, *count));
        self.placing_lines[first as usize..(first + count) as usize].iter().map(|(origin, line, depth)| PlacingLine { file: self.file(*origin), line: *line, depth: u32::from(*depth) })
    }

    /// How many widgets' bodies the line of `node` is in: 0 for a line of
    /// the file's View, 1 for a box in the body of a widget the View places,
    /// 2 for one of a widget placed in that body. What a placing line gives
    /// a widget to hold (`Card first { Label x }`) is written outside its
    /// body: `x` counts as its own line does.
    ///
    /// Needed by a tool that goes from a box to the line of the file a person
    /// has in mind: of a tile's label, the line that places the tile.
    pub fn widget_depth(&self, node: NodeId) -> u32 {
        self.depths.binary_search_by_key(&node.index(), |(box_id, _)| box_id.index()).map_or(0, |at| u32::from(self.depths[at].1))
    }

    /// Adds the line that places a widget to the lines of its outermost
    /// box, `placings` (`TmpNode::placings`). `depth`: how many widgets'
    /// bodies the line is in.
    ///
    /// Gotcha: a widget whose body's outermost box is another widget is
    /// placed right after that one, so a box's lines stay side by side.
    fn note_placing(&mut self, placings: &mut (u32, u32), origin: u16, line: u32, depth: u16) {
        let next: u32 = self.placing_lines.len() as u32;
        debug_assert!(placings.1 == 0 || placings.0 + placings.1 == next, "a box's placing lines are side by side");
        self.placing_lines.push((origin, line, depth));
        *placings = if placings.1 == 0 { (next, 1) } else { (placings.0, placings.1 + 1) };
    }

    /// The file `when` is written in; `""` for the file compiled. `None`
    /// for a `when` gogo made itself (a Button's focus ring) and for one a
    /// page made while it ran.
    pub fn when_file(&self, when: &When) -> Option<&str> {
        self.when_files.iter().find(|(start, _)| *start == when.props.0).map(|(_, origin)| self.file(*origin))
    }
}

/// `compile` with no host options.
pub fn compile(source: &str, loader: Loader<'_>) -> Compiled {
    compile_with(source, loader, CompileOptions::default())
}

pub fn compile_with<'a>(source: &str, loader: Loader<'a>, options: CompileOptions<'a>) -> Compiled {
    compile_keeping_numbers(source, loader, options, None)
}

/// Numbers a build wrote into a program's code for one page: each
/// string's place in page's strings (`enum Anim`, `enum Theme`), each
/// arrangement's place in page's arrangement list (`enum Arrangement`),
/// each widget arrangement's place among the ones its widget declares
/// (`enum <Widget>Arrangement`), and each widget anim's place among the
/// ones its widget declares (`enum <Widget>Anim`).
#[derive(Clone, Copy)]
pub(crate) struct BuiltNumbers<'a> {
    /// Built page's strings, in the build's order.
    pub strings: &'a [&'a str],
    /// Built page's arrangement names, in the build's order.
    pub arrangements: &'a [StrId],
    /// Built page's nodes: an instance's root says which widget it is.
    pub nodes: &'a [Node],
    /// Built page's `Page::widget_arrangement_names`.
    pub widget_arrangement_names: &'a [StrId],
    /// Built page's `Page::widget_arrangements`.
    pub widget_arrangements: &'a [WidgetArrangements],
    /// Built page's `Page::widget_anim_names`.
    pub widget_anim_names: &'a [StrId],
    /// Built page's `Page::widget_anims`.
    pub widget_anims: &'a [WidgetAnims],
}

/// `compile_with` for a page a running program already holds as built
/// (hot reload): every string and arrangement of `built` keeps its
/// number, a new one gets a number after them.
///
/// Needed because program's code holds those numbers and a reload does
/// not build the code again: without it, after a save that adds a name
/// ahead of others, `Runtime::play(page, Anim::Appear, ..)` plays
/// another anim or none, `theme_color` returns another value's color and
/// `Runtime::go` shows another arrangement, until next build.
///
/// An arrangement of `built` the file no longer declares keeps its place
/// under the empty name: no `when` names it, so going to it shows the
/// page at rest.
pub(crate) fn compile_keeping_numbers<'a>(source: &str, loader: Loader<'a>, options: CompileOptions<'a>, built: Option<BuiltNumbers<'_>>) -> Compiled {
    let mut diags = Vec::new();
    let mut doc = parse(source, &mut diags);
    doc.stamp_origin(0);
    let mut c = Compiler {
        page: Page::default(),
        diags,
        loader,
        options,
        styles: HashMap::new(),
        widgets: HashMap::new(),
        palette: default_palette(),
        mode_palette: MODE_COLORS.iter().map(|(w, l, d)| ((*w).to_string(), (Color_Straight_Srgb_4xU8_RGBA::opaque(*l), Color_Straight_Srgb_4xU8_RGBA::opaque(*d)))).collect(),
        palette_dark: HashMap::new(),
        palette_links_dark: HashMap::new(),
        scopes: Vec::new(),
        scope_roots: Vec::new(),
        value_read: None,
        round_step: None,
        prop_follow: None,
        style_scopes: Vec::new(),
        widget_scopes: HashSet::new(),
        custom_state_stack: Vec::new(),
        arrangement_scopes: Vec::new(),
        widget_arrangement_runs: HashMap::new(),
        widget_anim_orders: HashMap::new(),
        root_aliases: HashMap::new(),
        use_dirs: Vec::new(),
        origin: 0,
        node_origins: Vec::new(),
        node_whens: Vec::new(),
        when_origins: Vec::new(),
        transition_origins: Vec::new(),
        prop_transition_origins: Vec::new(),
        local_keys: Keys::default(),
        local_images: Images::default(),
        deferred_whens: Vec::new(),
        unused_keys_names: Vec::new(),
        word_lines: WordLines::default(),
        written_names: WrittenNames::default(),
        deferred_prop_transitions: Vec::new(),
        anim_decls: Vec::new(),
        page_transition_decls: Vec::new(),
        page_transition_origins: Vec::new(),
        image_lines: Vec::new(),
        unplayed_pictures: Vec::new(),
        part_words_written: Vec::new(),
        named_parts: Vec::new(),
        style_wearers: HashMap::new(),
        self_lanes: Vec::new(),
        root_seen: false,
        names: std::collections::HashSet::new(),
        used: std::collections::HashSet::new(),
        uses_read: Vec::new(),
        page_signals: Vec::new(),
        backdrop_in: None,
        backdrop_wires: Vec::new(),
        prefix: Vec::new(),
        unnamed_instances: 0,
        widget_stack: Vec::new(),
        pending_driver: None,
        list_sizes_unwritten: Vec::new(),
        template_host: None,
        host_answered: Vec::new(),
        list_templates: HashMap::new(),
        list_covers: Vec::new(),
        text_templates: Vec::new(),
        has_code_lines: false,
        pending_drivers: Vec::new(),
        pending_behaviors: Vec::new(),
        pending_follows: Vec::new(),
        pending_sentences: Vec::new(),
        markdown_texts: Vec::new(),
        choice_depth: 0,
        fills: Vec::new(),
        wirings: Vec::new(),
        unheard: None,
        slot_writes: Vec::new(),
        pending_style_states: Vec::new(),
        d2_lands: Vec::new(),
        posed_sizes: std::collections::HashSet::new(),
        pane_side: None,
        is_in_strip: false,
        stops_ctx: None,
        repeat_binding: None,
        row_level: None,
        menu_depth: 0,
        drop_rows: None,
        in_when: 0,
        declared_here: Vec::new(),
        theme_entry_kinds: Vec::new(),
        text_themes: Vec::new(),
        task_template_of: Vec::new(),
        theme_variants: Vec::new(),
        text_theme_picks: Vec::new(),
        entry_styles: HashMap::new(),
        palette_links: std::collections::HashMap::new(),
        pending_repeats: Vec::new(),
        dock_drafts: Vec::new(),
        row_bodies: Vec::new(),
        built_arrangements: Vec::new(),
        built_widget_arrangements: Vec::new(),
        built_widget_anims: Vec::new(),
    };
    if let Some(built) = built {
        // Built page's strings first, in the build's order: a string
        // this file names again finds its old number (`Page::intern`).
        c.page.strings = built.strings.iter().map(|s| std::borrow::Cow::Owned((*s).to_string())).collect();
        // A place per built arrangement, empty until file declares it.
        c.page.arrangements = vec![NO_STR; built.arrangements.len()];
        c.built_arrangements = built.arrangements.to_vec();
        // Every instance of one widget names the same run: the first
        // instance found says it.
        for entry in built.widget_arrangements {
            let widget: StrId = built.nodes[entry.root].widget;
            if !c.built_widget_arrangements.iter().any(|(w, _)| *w == widget) {
                c.built_widget_arrangements.push((widget, built.widget_arrangement_names[entry.first as usize..(entry.first + entry.count) as usize].to_vec()));
            }
        }
        // Every instance of one widget lists its anims in one order: the
        // first instance found says it. An instance's copy is named
        // `<instance>/<anim>`; the widget's name for it is the last part.
        for entry in built.widget_anims {
            let widget: StrId = built.nodes[entry.root].widget;
            if !c.built_widget_anims.iter().any(|(w, _)| *w == widget) {
                let names: Vec<String> = built.widget_anim_names[entry.first as usize..(entry.first + entry.count) as usize]
                    .iter()
                    .map(|copy| {
                        let full: &str = built.strings[copy.index()];
                        full.rsplit('/').next().unwrap_or(full).to_string()
                    })
                    .collect();
                c.built_widget_anims.push((widget, names));
            }
        }
    }
    c.page.intern("");
    // The well-known variant name exists on every page, so a host can set
    // `Runtime::variant` to it whether or not the file has a `theme dark`
    // block (GPAR111 — mode tokens flip on pages that never mention dark).
    c.page.intern("dark");
    // The main file's own name is already on every diagnostic it gets.
    c.untranslated_check(&doc);
    c.document(&doc, true);
    c.finish();
    // The slices this compile knows, so a standalone page draws them; a
    // built page points at the build's `SLICES` instead (`emit_rust`).
    let slices: Vec<ImageSlice> = match c.options.images {
        Some(shared) => shared.borrow().slices.clone(),
        None => c.local_images.slices.clone(),
    };
    c.page.slices = std::borrow::Cow::Owned(slices);
    c.page.mark_text_styles();
    c.page.mark_touch_margins();
    c.page.list_toolbar_mores();
    c.page.list_drop_downs();
    c.page.note_file_fonts();
    // Last, once every pass has seen them as nodes.
    c.page.detach_task_tail();
    c.page.file_nodes = c.page.nodes.len() as u32;
    let mut widgets: Vec<WidgetInfo> = c
        .widgets
        .iter()
        .map(|(name, def)| {
            let (root, host): (Option<Kind>, Option<Kind>) = root_and_host(&c.widgets, def);
            WidgetInfo { name: name.clone(), code: def.code.clone(), signals: def.signals.clone(), root, host, is_own: def.is_own }
        })
        .collect();
    widgets.sort_by(|a, b| a.name.cmp(&b.name));
    if c.options.keeps_word_lines {
        c.word_lines.files = c.uses_read.clone();
        c.written_names.files = c.uses_read.clone();
        let colors: ColorNames = c.color_names();
        c.written_names.set_colors(colors);
    }
    let page_transition_files: Vec<String> = c.page_transition_origins.iter().map(|origin| c.uses_read.get((*origin as usize).wrapping_sub(1)).cloned().unwrap_or_default()).collect();
    Compiled { page: c.page, diags: c.diags, keys: c.local_keys, images: c.local_images, uses: c.uses_read.into_iter().filter(|file| !is_own_file(file)).collect(), widgets, page_signals: c.page_signals, unplayed_pictures: c.unplayed_pictures, named_parts: c.named_parts, page_transition_files, node_origins: c.node_origins, word_lines: c.word_lines, written_names: c.written_names }
}

/// A number for what an `atlas` line says: its name, its words and the
/// `slice` lines of its block, in the order written.
///
/// Needed because a hot reload takes an atlas as the app was built with
/// it (G2022): the build keeps this number, and a reload compares the
/// line it reads with it. Spaces, comments and the line's place in the
/// file do not count; the order of the words does.
fn atlas_stamp(n: &AstNode) -> u64 {
    fn value(v: &AstValue, out: &mut String) {
        match v {
            AstValue::Str { text, .. } => out.push_str(&format!("{text:?}")),
            AstValue::Size { w, h } => out.push_str(&format!("{w:?}x{h:?}")),
            AstValue::Num { value, unit } => out.push_str(&format!("{value}{unit}")),
            AstValue::Ident { word, .. } => out.push_str(word),
            other => out.push_str(&format!("{other:?}")),
        }
    }
    fn line(n: &AstNode, out: &mut String) {
        out.push_str(&n.type_word);
        out.push(' ');
        out.push_str(n.name.as_deref().unwrap_or(""));
        for p in &n.props {
            out.push(' ');
            out.push_str(&p.key);
            out.push('=');
            value(&p.value, out);
        }
        out.push('\n');
    }
    let mut text = String::new();
    line(n, &mut text);
    for item in &n.children {
        if let AstItem::Node(s) = item {
            line(s, &mut text);
        }
    }
    crate::reload::TextStamp::of(&text).finish()
}

/// The strings a file item shows with no translation key (G8002's
/// walk): props, widget params, positional args, `when` responses and
/// theme values, children included. Lines that name files or layout rows
/// are skipped whole.
fn untranslated_in_item(item: &AstItem, found: &mut Vec<(u32, String)>) {
    match item {
        AstItem::Assign { value, .. } => untranslated_in_value(value, found),
        AstItem::Node(n) => {
            if matches!(n.type_word.as_str(), "uses" | "allow" | "atlas" | "arrangement") {
                return;
            }
            for a in &n.args {
                untranslated_in_value(a, found);
            }
            for p in n.props.iter().chain(&n.params) {
                // A bullet is a mark, as gogo's own `•` is: no word to
                // translate.
                if !matches!(p.key.as_str(), "source" | "font" | "areas" | "page" | "bullet") {
                    untranslated_in_value(&p.value, found);
                }
            }
            for c in &n.children {
                untranslated_in_item(c, found);
            }
        }
    }
}

/// A widget's states, as its contract declares them: its own (`state`)
/// and the built-in ones it takes (`state_builtin`).
type ContractStates = (Vec<String>, Vec<String>);

/// The names a Label's `text=rich"…"` writes as boxes (`{name}`), a name
/// each time it is written; none for a Label with no sentence, or one
/// that does not read (its error is the sentence's).
///
/// Needed before the Label's children are built: a box written more than
/// once gets a copy for each place after the first.
fn sentence_boxes(n: &AstNode) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    if let Some(AstValue::Rich { text, .. }) = n.props.iter().find(|p| p.key == "text").map(|p| &p.value) {
        let _ = crate::sentence::read_sentence(text, |piece, _| {
            if let crate::sentence::SentencePiece::Child(name) = piece {
                names.push(name.to_string());
            }
        });
    }
    names
}

fn untranslated_in_value(v: &AstValue, found: &mut Vec<(u32, String)>) {
    match v {
        AstValue::Str { text, key: None, line } => {
            let lower = text.to_ascii_lowercase();
            // A path, or any other address with a scheme.
            let is_asset = text.contains("://") || IMAGE_EXTS.iter().chain(FONT_EXTS).any(|e| lower.ends_with(e));
            if !is_asset && text.chars().any(char::is_alphabetic) {
                found.push((*line, text.clone()));
            }
        }
        AstValue::Rich { text, key: None, line } if text.chars().any(char::is_alphabetic) => found.push((*line, text.clone())),
        AstValue::List(items) => items.iter().for_each(|i| untranslated_in_value(i, found)),
        AstValue::Call { args, .. } => args.iter().for_each(|a| untranslated_in_value(a, found)),
        AstValue::Named { value, .. } => untranslated_in_value(value, found),
        _ => {}
    }
}

/// The bare color words: `page::PALETTE` plus `transparent`. Aliases are
/// NOT baked in — `palette_lookup` follows them at every use, so an
/// override of `red` moves `danger` too (GPAR88).
fn default_palette() -> HashMap<String, Color_Straight_Srgb_4xU8_RGBA> {
    let mut p = HashMap::new();
    for (name, _) in PALETTE {
        p.insert(name.to_string(), palette_color(name).expect("palette word"));
    }
    p.insert("transparent".to_string(), Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT);
    p
}

impl<'a> Compiler<'a> {
    fn error(&mut self, code: &str, line: u32, message: impl Into<String>) {
        let file: String = self.origin_file();
        self.diags.push(Diagnostic { file, ..Diagnostic::error(code, line, message) });
    }

    fn warning(&mut self, code: &str, line: u32, message: impl Into<String>) {
        let file: String = self.origin_file();
        self.diags.push(Diagnostic { file, ..Diagnostic::warning(code, line, message) });
    }

    /// An error about `node`, a node of the page: named with the file
    /// that node was written in.
    fn error_at(&mut self, node: usize, code: &str, line: u32, message: impl Into<String>) {
        let of_node: u16 = self.node_origin(node);
        let outer: u16 = std::mem::replace(&mut self.origin, of_node);
        self.error(code, line, message);
        self.origin = outer;
    }

    /// An error about a line of the file `origin` stands for
    /// (`AstNode::origin`), raised while another file's line is compiled.
    fn error_in(&mut self, origin: u16, code: &str, line: u32, message: impl Into<String>) {
        let outer: u16 = self.enter_origin(origin);
        self.error(code, line, message);
        self.origin = outer;
    }

    /// `error_in`, for a warning.
    fn warning_in(&mut self, origin: u16, code: &str, line: u32, message: impl Into<String>) {
        let outer: u16 = self.enter_origin(origin);
        self.warning(code, line, message);
        self.origin = outer;
    }

    /// `error_at`, for a warning.
    fn warning_at(&mut self, node: usize, code: &str, line: u32, message: impl Into<String>) {
        let of_node: u16 = self.node_origin(node);
        let outer: u16 = std::mem::replace(&mut self.origin, of_node);
        self.warning(code, line, message);
        self.origin = outer;
    }

    /// The file `origin` stands for, or the file being compiled now when
    /// `origin` says none (`ORIGIN_UNSET`, a line the compiler made up).
    fn origin_of(&self, origin: u16) -> u16 {
        if origin == crate::ast::ORIGIN_UNSET { self.origin } else { origin }
    }

    /// The line `line` of the file `origin` stands for, as a message names
    /// a second line: `widgets/card.gogo:12`, a line of the file compiled
    /// by that file's name (`CompileOptions::source_name`).
    ///
    /// Needed so a message that points at another line says which file it
    /// is in, as a diagnostic's own place does.
    ///
    /// Gotcha: a compile given no name for its file says `line 12` for a
    /// line of it.
    fn place(&self, origin: u16, line: u32) -> String {
        let file: String = match self.origin_of(origin) {
            0 => self.options.source_name.to_string(),
            k => self.uses_read.get(k as usize - 1).cloned().unwrap_or_default(),
        };
        if file.is_empty() { format!("line {line}") } else { format!("{file}:{line}") }
    }

    /// The path of the file `origin` stands for; empty for the file that
    /// is compiled.
    fn origin_file(&self) -> String {
        match self.origin {
            0 => String::new(),
            k => self.uses_read.get(k as usize - 1).cloned().unwrap_or_default(),
        }
    }

    /// Makes `origin` the file being compiled, unless it says none
    /// (`ORIGIN_UNSET`: a line the compiler made up stays with the file
    /// around it). Returns the file before, to put back.
    fn enter_origin(&mut self, origin: u16) -> u16 {
        let outer: u16 = self.origin;
        if origin != crate::ast::ORIGIN_UNSET {
            self.origin = origin;
        }
        outer
    }

    fn intern(&mut self, s: &str) -> StrId {
        self.page.intern(s)
    }

    /// The id of translation key `name` carrying `english` — from the
    /// build's shared table when there is one, else this page's own. G8001
    /// when the name already carries another English string (checked in
    /// the table, so it holds across every file of the build).
    fn key(&mut self, name: &str, english: &str, line: u32) -> KeyId {
        let origin = self.options.source_name;
        if self.options.refuse_new_keys_and_pictures {
            // A hot reload: the binary's table is complete — a key it never
            // baked has no string in any language (see `refuse_new_keys_and_pictures`).
            let known = match self.options.keys {
                Some(shared) => shared.borrow().get(name),
                None => self.local_keys.get(name),
            };
            if known.is_none() {
                self.error("G8004", line, format!("`/{name}` — a translation key not in this build; rebuild to add it"));
                return NO_KEY;
            }
        }
        let result = match self.options.keys {
            Some(shared) => shared.borrow_mut().intern(name, english, origin),
            None => self.local_keys.intern(name, english, origin),
        };
        match result {
            Ok(id) => id,
            Err((prev, first_file)) => {
                let where_ = if first_file.is_empty() { "elsewhere".to_string() } else { format!("in {first_file}") };
                self.error("G8001", line, format!("key `{name}` carries \"{prev}\" {where_}, here \"{english}\" — one key, one English string"));
                match self.options.keys {
                    Some(shared) => shared.borrow().get(name).unwrap_or(NO_KEY),
                    None => self.local_keys.get(name).unwrap_or(NO_KEY),
                }
            }
        }
    }

    /// The id of image path `name` — from the build's shared table when
    /// there is one, else this page's own (see `CompileOptions::images`).
    /// `line` is where the file names the picture: a hot reload refuses a
    /// picture the binary never embedded there (G2021, see `refuse_new_keys_and_pictures`).
    fn image_key(&mut self, name: &str, line: u32) -> ImageKey {
        if self.options.refuse_new_keys_and_pictures {
            let known = match self.options.images {
                Some(shared) => shared.borrow().get(name),
                None => self.local_images.get(name),
            };
            if known.is_none() {
                self.error("G2021", line, format!("`{name}` — a picture not in this build; rebuild to add it"));
                return NO_IMAGE;
            }
        }
        match self.options.images {
            Some(shared) => shared.borrow_mut().intern(name),
            None => self.local_images.intern(name),
        }
    }

    // ----- atlases ----------------------------------------------------------

    /// Runs `f` on the image table this compile writes (the build's
    /// shared one, else this page's own).
    fn with_images<R>(&mut self, f: impl FnOnce(&mut Images) -> R) -> R {
        match self.options.images {
            Some(shared) => f(&mut shared.borrow_mut()),
            None => f(&mut self.local_images),
        }
    }

    /// The slice `key` names, if it names one.
    fn slice_def(&mut self, key: ImageKey) -> Option<ImageSlice> {
        if !key.is_slice() {
            return None;
        }
        self.with_images(|im| im.slices.get(key.slice_index()).copied())
    }

    /// Does `v` name an atlas (`toolbar.play`, `animals[3]`, `bubble`)?
    /// Needed where a word could be two things: a theme value's word is
    /// a color unless an atlas owns it.
    fn atlas_named_by(&mut self, v: &AstValue) -> bool {
        let word = match v {
            AstValue::Index { .. } => return true,
            AstValue::Ident { word, opacity: None, pos: None } => word,
            _ => return false,
        };
        let atlas_name: &str = word.split('.').next().unwrap_or(word);
        self.with_images(|im| im.atlas(atlas_name).is_some())
    }

    /// The bytes of `res://` file `path`, read through the host's asset
    /// reader; `why` names what needs them (for the G2012 message).
    fn asset_bytes(&mut self, path: &str, line: u32, why: &str) -> Option<Vec<u8>> {
        let Some(read) = self.options.assets else {
            self.error("G2012", line, format!("{why} needs to read `{path}` — this compile has no asset reader (pages build through `build_pages`; a standalone compile passes `CompileOptions::assets`)"));
            return None;
        };
        match read(path) {
            Ok(bytes) => Some(bytes),
            Err(e) => {
                self.error("G2012", line, format!("{why} cannot read `{path}`: {e}"));
                None
            }
        }
    }

    /// The picture's size from its file header (G2012 when unreadable or
    /// wider than a slice can address).
    fn picture_size_of(&mut self, path: &str, line: u32, why: &str) -> Option<WholeSizePx> {
        let bytes = self.asset_bytes(path, line, why)?;
        match crate::atlas::picture_size(&bytes) {
            Some(size) if size.w <= u16::MAX as u32 && size.h <= u16::MAX as u32 => Some(size),
            Some(WholeSizePx { w, h }) => {
                self.error("G2012", line, format!("`{path}` is {w}x{h} — an atlas picture is at most 65535 pixels on a side"));
                None
            }
            None => {
                self.error("G2012", line, format!("{why}: `{path}` has no PNG or JPEG header gogo can read its size from"));
                None
            }
        }
    }

    /// The 9-slice bands a line's `edge=` words spell (the padding rule:
    /// `edge=` writes all four, a side word one, the later word wins),
    /// checked against a `w` x `h` slice. `Some([0; 4])` for no words;
    /// `None` after an error.
    fn edge_bands(&mut self, props: &[&AstProp], w: u32, h: u32, what: &str) -> Option<[u16; 4]> {
        let mut e: [u32; 4] = [0; 4];
        for p in props {
            let n: Option<u32> = match &p.value {
                AstValue::Num { value, unit } if unit.is_empty() && *value >= 0.0 && value.fract() == 0.0 => Some(*value as u32),
                _ => None,
            };
            let Some(n) = n else {
                self.error_in(p.origin, "G2015", p.line, format!("`{}=` is a whole number of picture pixels — `edge=12`", p.key));
                return None;
            };
            match p.key.as_str() {
                "edge" => e = [n; 4],
                "edge_left" => e[0] = n,
                "edge_top" => e[1] = n,
                "edge_right" => e[2] = n,
                _ => e[3] = n,
            }
        }
        if e == [0; 4] {
            return Some([0; 4]);
        }
        if e[0] + e[2] >= w || e[1] + e[3] >= h {
            let line = props.first().map_or(0, |p| p.line);
            self.error("G2015", line, format!("the `edge=` bands leave no middle to stretch — {what} is {w}x{h}, left + right = {}, top + bottom = {}", e[0] + e[2], e[1] + e[3]));
            return None;
        }
        Some([e[0] as u16, e[1] as u16, e[2] as u16, e[3] as u16])
    }

    /// `atlas <name> source="res://…"` with `cell=WxH` (a grid), a block
    /// of `slice` lines (named slices), or neither (the whole picture,
    /// usually with `edge=`); or `atlas <name> from="res://….json"` (a
    /// packer's export, a block may add `edge=` to its slices). Every
    /// slice becomes one `SLICES` row the build emits, and `source=` names
    /// it as `name[3]`, `name.play` or `name`.
    fn atlas(&mut self, n: &AstNode) {
        let line = n.line;
        let Some(name) = n.name.clone() else {
            self.error("G2011", line, "`atlas` needs a name — `atlas icons source=\"res://icons.png\", cell=48x48`");
            return;
        };
        if name.contains(['.', ':']) || !n.args.is_empty() || !n.styles.is_empty() {
            self.error("G2011", line, format!("`atlas {name}`: an atlas line is `atlas <name> source=\"res://…\"` — one plain name, then its words"));
            return;
        }
        let said: u64 = atlas_stamp(n);
        if self.options.refuse_new_keys_and_pictures {
            // A hot reload takes an atlas as the app was built with it:
            // the code's slice ids (`atlas::STARS[3]`) were generated from
            // the line the build read, so the line must still say that.
            match self.with_images(|im| im.atlas(&name).map(|a| a.said.contains(&said))) {
                Some(true) => {}
                Some(false) => self.error("G2022", line, format!("atlas `{name}` is not written as it was when this app was built — an atlas is cut at build time; rebuild to change it")),
                None => self.error("G2022", line, format!("atlas `{name}` — an atlas not in this build; rebuild to add it")),
            }
            return;
        }
        let mut source: Option<String> = None;
        let mut from: Option<String> = None;
        let mut cell: Option<(u32, u32)> = None;
        let mut edges: Vec<&AstProp> = Vec::new();
        let mut release: bool = false;
        for p in &n.props {
            match p.key.as_str() {
                "release" => match &p.value {
                    AstValue::Ident { word, .. } if word == "unused" => release = true,
                    _ => self.error_in(p.origin, "G2020", p.line, "`release=` takes one word — `release=unused` lets the app free this picture while no page shows it"),
                },
                "source" | "from" => match &p.value {
                    AstValue::Str { text, key: None, .. } if text.starts_with("res://") => {
                        if p.key == "source" { source = Some(text.clone()) } else { from = Some(text.clone()) }
                    }
                    _ => self.error_in(p.origin, "G2011", p.line, format!("`{}=` takes a quoted `res://` path", p.key)),
                },
                "cell" => match &p.value {
                    AstValue::Size { w: Some(w), h: Some(h) } if *w >= 1.0 && *h >= 1.0 && w.fract() == 0.0 && h.fract() == 0.0 => cell = Some((*w as u32, *h as u32)),
                    _ => self.error_in(p.origin, "G2013", p.line, "`cell=` is one grid square's size in whole picture pixels — `cell=80x80`"),
                },
                "edge" | "edge_left" | "edge_top" | "edge_right" | "edge_bottom" => edges.push(p),
                other => self.error_in(p.origin, "G2011", p.line, format!("`{other}=` is not an atlas word — an atlas line takes `source=` or `from=`, `cell=`, `edge=` (`edge_left`, `edge_top`, `edge_right`, `edge_bottom`) and `release=unused`")),
            }
        }
        let mut block: Vec<&AstNode> = Vec::new();
        for item in &n.children {
            match item {
                AstItem::Node(s) if s.type_word == "slice" => block.push(s),
                AstItem::Node(s) => self.error_in(s.origin, "G2011", s.line, format!("an atlas block holds `slice` lines, not `{}`", s.type_word)),
                AstItem::Assign { line, .. } => self.error("G2011", *line, "an atlas block holds `slice` lines"),
            }
        }
        // (slice name or "" for a grid cell / the whole picture, slice)
        let mut slices: Vec<(String, ImageSlice)> = Vec::new();
        let form: AtlasForm;
        match (source, from) {
            (Some(_), Some(_)) => {
                self.error("G2011", line, format!("`atlas {name}` has both `source=` and `from=` — `source=` is the picture, `from=` a packer's JSON that names its own picture; write one"));
                return;
            }
            (None, None) => {
                self.error("G2011", line, format!("`atlas {name}` needs its picture — `source=\"res://….png\"`, or `from=\"res://….json\"` for a packer's export"));
                return;
            }
            (Some(src), None) => {
                let lower = src.to_ascii_lowercase();
                if !ATLAS_PICTURE_EXTS.iter().any(|e| lower.ends_with(e)) {
                    self.error("G2011", line, format!("`source=\"{src}\"` — an atlas picture is a .png or .jpg"));
                    return;
                }
                let picture = self.image_key(&src, line);
                self.with_images(|im| im.release_lines.push((picture, release)));
                if let Some((cw, ch)) = cell {
                    form = AtlasForm::Grid;
                    if !block.is_empty() {
                        self.error("G2011", line, format!("`atlas {name}` is a grid (`cell=`) — its slices are numbered (`{name}[0]`), so it has no block"));
                        return;
                    }
                    let Some(WholeSizePx { w, h }) = self.picture_size_of(&src, line, "`cell=`") else { return };
                    if w % cw != 0 || h % ch != 0 {
                        self.error("G2013", line, format!("`{src}` is {w}x{h} — that does not divide into {cw}x{ch} squares"));
                        return;
                    }
                    let Some(edge) = self.edge_bands(&edges, cw, ch, "a cell") else { return };
                    for row in 0..h / ch {
                        for col in 0..w / cw {
                            let rect = [(col * cw) as u16, (row * ch) as u16, cw as u16, ch as u16];
                            slices.push((String::new(), ImageSlice { picture, rect, edge, untrimmed: [0; 4] }));
                        }
                    }
                } else if !block.is_empty() {
                    form = AtlasForm::Named;
                    if !edges.is_empty() {
                        self.error("G2015", line, "`edge=` on a named atlas goes on each `slice` line that stretches");
                        return;
                    }
                    // The picture's size bounds every slice — known when
                    // the compile can read files (always, in a build).
                    let size: Option<WholeSizePx> = match self.options.assets.is_some() {
                        true => match self.picture_size_of(&src, line, "a named atlas") {
                            Some(s) => Some(s),
                            None => return,
                        },
                        false => None,
                    };
                    for s in &block {
                        let Some(slice) = self.named_slice(s, picture, size, &src) else { return };
                        if slices.iter().any(|(k, _)| *k == slice.0) {
                            self.error_in(s.origin, "G2014", s.line, format!("`atlas {name}` has two slices named `{}`", slice.0));
                            return;
                        }
                        slices.push(slice);
                    }
                } else if edges.is_empty() {
                    // The whole picture under a name: no slice at all,
                    // `source={name}` IS the picture.
                    return self.register_atlas(&name, AtlasShape::Whole(picture), line, said);
                } else {
                    form = AtlasForm::Whole;
                    let Some(WholeSizePx { w, h }) = self.picture_size_of(&src, line, "`edge=`") else { return };
                    let Some(edge) = self.edge_bands(&edges, w, h, "the picture") else { return };
                    slices.push((String::new(), ImageSlice { picture, rect: [0, 0, w as u16, h as u16], edge, untrimmed: [0; 4] }));
                }
            }
            (None, Some(json)) => {
                form = AtlasForm::Named;
                if cell.is_some() {
                    self.error("G2011", line, "`cell=` cuts a picture into squares — an import's slices come from its JSON");
                    return;
                }
                if !edges.is_empty() {
                    self.error("G2015", line, "`edge=` on an import goes on a `slice <name> edge=…` line in its block");
                    return;
                }
                if !json.to_ascii_lowercase().ends_with(".json") {
                    self.error("G2017", line, format!("`from=\"{json}\"` — `from=` reads a packer's .json export"));
                    return;
                }
                let Some(bytes) = self.asset_bytes(&json, line, "`from=`") else { return };
                let import = match std::str::from_utf8(&bytes).map_err(|_| crate::atlas::ImportError::from("the file is not UTF-8 text")).and_then(crate::atlas::import_texture_packer) {
                    Ok(i) => i,
                    Err(e) => {
                        match e.line {
                            Some(at) => self.error("G2017", line, format!("{json}:{at}: {}", e.what)),
                            None => self.error("G2017", line, format!("`{json}`: {}", e.what)),
                        }
                        return;
                    }
                };
                let src = format!("{}{}", crate::atlas::folder_of(&json), import.image);
                let lower = src.to_ascii_lowercase();
                if !ATLAS_PICTURE_EXTS.iter().any(|e| lower.ends_with(e)) {
                    self.error("G2017", line, format!("`{json}` names `{}` — an atlas picture is a .png or .jpg", import.image));
                    return;
                }
                let picture = self.image_key(&src, line);
                self.with_images(|im| im.release_lines.push((picture, release)));
                let Some(WholeSizePx { w, h }) = self.picture_size_of(&src, line, "`from=`") else { return };
                if let Some(WholeSizePx { w: mw, h: mh }) = import.size && (mw, mh) != (w, h) {
                    self.error("G2017", line, format!("`{json}` was made for a {mw}x{mh} picture, but `{src}` is {w}x{h} — export the atlas again"));
                    return;
                }
                for f in &import.frames {
                    let slice_name = crate::atlas::slice_name(&f.file);
                    if slice_name.is_empty() {
                        self.error("G2017", line, format!("`{json}`: a frame has an empty name — name it in the packer"));
                        return;
                    }
                    if let Some(other) = import.frames.iter().find(|o| o.file != f.file && crate::atlas::slice_name(&o.file) == slice_name) {
                        self.error("G2017", line, format!("`{json}`: `{}` and `{}` both become the name `{slice_name}` — rename one in the packer", f.file, other.file));
                        return;
                    }
                    let [x, y, fw, fh] = f.rect;
                    if fw == 0 || fh == 0 || x + fw > w || y + fh > h {
                        self.error("G2017", line, format!("`{json}`: `{}` ({x}, {y}, {fw}x{fh}) is not inside the {w}x{h} picture", f.file));
                        return;
                    }
                    let untrimmed = f.untrimmed.map_or([0; 4], |[a, b, c, d]| [a as u16, b as u16, c as u16, d as u16]);
                    slices.push((slice_name, ImageSlice { picture, rect: [x as u16, y as u16, fw as u16, fh as u16], edge: [0; 4], untrimmed }));
                }
                // The block adds stretch bands to imported slices.
                for s in &block {
                    let Some(sname) = s.name.clone() else {
                        self.error_in(s.origin, "G2011", s.line, "a `slice` line needs the slice's name — `slice button edge=12`");
                        return;
                    };
                    let Some(at) = slices.iter().position(|(k, _)| *k == sname) else {
                        let names: Vec<&str> = slices.iter().take(12).map(|(k, _)| k.as_str()).collect();
                        let more = if slices.len() > 12 { ", …" } else { "" };
                        self.error_in(s.origin, "G2017", s.line, format!("`{json}` has no slice `{sname}` — it has {}{more}", names.join(", ")));
                        return;
                    };
                    let mut edge_props: Vec<&AstProp> = Vec::new();
                    for p in &s.props {
                        match p.key.as_str() {
                            "edge" | "edge_left" | "edge_top" | "edge_right" | "edge_bottom" => edge_props.push(p),
                            "x" | "y" | "size" => {
                                self.error_in(p.origin, "G2011", p.line, format!("`{}=` — an imported slice's place comes from `{json}`; its line takes only `edge=`", p.key));
                                return;
                            }
                            other => {
                                self.error_in(p.origin, "G2011", p.line, format!("`{other}=` is not a slice word here — an imported slice's line takes `edge=`"));
                                return;
                            }
                        }
                    }
                    if slices[at].1.is_trimmed() {
                        self.error_in(s.origin, "G2015", s.line, format!("`{sname}` is trimmed by the packer — a 9-slice needs its full box; turn trimming off for it"));
                        return;
                    }
                    let [_, _, sw, sh] = slices[at].1.rect;
                    let Some(edge) = self.edge_bands(&edge_props, sw as u32, sh as u32, "the slice") else { return };
                    slices[at].1.edge = edge;
                }
            }
        }
        // Same declaration seen again (one `uses` file under two pages):
        // keep the first ids. Different slices under one name: an error.
        let existing: Option<AtlasDecl> = self.with_images(|im| im.atlas(&name).cloned());
        if let Some(prev) = existing {
            let (prev_form, prev_names, prev_keys): (AtlasForm, Vec<&str>, Vec<ImageKey>) = match &prev.shape {
                AtlasShape::Grid(keys) => (AtlasForm::Grid, Vec::new(), keys.clone()),
                AtlasShape::Named(list) => (AtlasForm::Named, list.iter().map(|(k, _)| k.as_str()).collect(), list.iter().map(|(_, k)| *k).collect()),
                AtlasShape::Whole(k) => (AtlasForm::Whole, Vec::new(), vec![*k]),
            };
            let prev_slices: Vec<Option<ImageSlice>> = prev_keys.iter().map(|k| self.slice_def(*k)).collect();
            let names: Vec<&str> = if form == AtlasForm::Named { slices.iter().map(|(k, _)| k.as_str()).collect() } else { Vec::new() };
            let same = prev_form == form && prev_names == names && prev_slices.len() == slices.len() && prev_slices.iter().zip(&slices).all(|(a, (_, b))| *a == Some(*b));
            if !same {
                self.atlas_twice(&name, &prev, line);
            } else {
                self.atlas_said(&name, said);
            }
            return;
        }
        let keys: Vec<ImageKey> = self.with_images(|im| slices.iter().map(|(_, s)| im.push_slice(*s)).collect());
        let shape: AtlasShape = match form {
            AtlasForm::Grid => AtlasShape::Grid(keys),
            AtlasForm::Whole => AtlasShape::Whole(keys[0]),
            AtlasForm::Named => AtlasShape::Named(slices.into_iter().map(|(k, _)| k).zip(keys).collect()),
        };
        self.register_atlas(&name, shape, line, said);
    }

    /// Notes that one more line declared atlas `name`, saying `said`
    /// (`AtlasDecl::said`): the same atlas written a second time, in a
    /// file two pages use or with its words in another order.
    fn atlas_said(&mut self, name: &str, said: u64) {
        self.with_images(|im| {
            if let Some(a) = im.atlases.iter_mut().find(|a| a.name == name) && !a.said.contains(&said) {
                a.said.push(said);
            }
        });
    }

    /// G2019: `name` was declared before with other slices.
    fn atlas_twice(&mut self, name: &str, prev: &AtlasDecl, line: u32) {
        let first = if prev.origin.is_empty() { "earlier".to_string() } else { format!("first in {}", prev.origin) };
        self.error("G2019", line, format!("atlas `{name}` is declared twice with different slices ({first}) — atlas names are one namespace for the whole build"));
    }

    /// Records atlas `name`. A whole picture with no `edge=` comes here
    /// straight from `atlas` (it has no slice to compare), so a second
    /// declaration is checked here too.
    fn register_atlas(&mut self, name: &str, shape: AtlasShape, line: u32, said: u64) {
        let origin: String = self.options.source_name.to_string();
        let existing: Option<AtlasDecl> = self.with_images(|im| im.atlas(name).cloned());
        if let Some(prev) = existing {
            if prev.shape != shape {
                self.atlas_twice(name, &prev, line);
            } else {
                self.atlas_said(name, said);
            }
            return;
        }
        self.with_images(|im| im.atlases.push(AtlasDecl { name: name.to_string(), shape, origin, said: vec![said] }));
    }

    /// One `slice <name> x=…, y=…, size=WxH[, edge=…]` line of a named
    /// atlas, checked against the picture's size when known.
    fn named_slice(&mut self, s: &AstNode, picture: ImageKey, size: Option<WholeSizePx>, src: &str) -> Option<(String, ImageSlice)> {
        let Some(sname) = s.name.clone() else {
            self.error_in(s.origin, "G2011", s.line, "a `slice` line needs a name — `slice play x=0, y=0, size=48x48`");
            return None;
        };
        if sname.contains(['.', ':']) {
            self.error_in(s.origin, "G2011", s.line, format!("`slice {sname}` — a slice name is one word"));
            return None;
        }
        let whole = |v: &AstValue| -> Option<u32> {
            match v {
                AstValue::Num { value, unit } if unit.is_empty() && *value >= 0.0 && value.fract() == 0.0 && *value <= u16::MAX as f32 => Some(*value as u32),
                _ => None,
            }
        };
        let (mut x, mut y, mut wh): (Option<u32>, Option<u32>, Option<(u32, u32)>) = (None, None, None);
        let mut edge_props: Vec<&AstProp> = Vec::new();
        for p in &s.props {
            match p.key.as_str() {
                "x" | "y" => {
                    let Some(v) = whole(&p.value) else {
                        self.error_in(p.origin, "G2014", p.line, format!("`{}=` is a whole number of picture pixels", p.key));
                        return None;
                    };
                    if p.key == "x" { x = Some(v) } else { y = Some(v) }
                }
                "size" => match &p.value {
                    AstValue::Size { w: Some(w), h: Some(h) } if *w >= 1.0 && *h >= 1.0 && w.fract() == 0.0 && h.fract() == 0.0 && *w <= u16::MAX as f32 && *h <= u16::MAX as f32 => wh = Some((*w as u32, *h as u32)),
                    _ => {
                        self.error_in(p.origin, "G2014", p.line, "`size=` is the slice's width and height in whole picture pixels — `size=48x48`");
                        return None;
                    }
                },
                "edge" | "edge_left" | "edge_top" | "edge_right" | "edge_bottom" => edge_props.push(p),
                other => {
                    self.error_in(p.origin, "G2011", p.line, format!("`{other}=` is not a slice word — a slice line takes `x=`, `y=`, `size=` and `edge=`"));
                    return None;
                }
            }
        }
        let (Some(x), Some(y), Some((w, h))) = (x, y, wh) else {
            self.error_in(s.origin, "G2014", s.line, format!("`slice {sname}` needs `x=`, `y=` and `size=` — where it sits in the picture"));
            return None;
        };
        if let Some(WholeSizePx { w: pw, h: ph }) = size && (x + w > pw || y + h > ph) {
            self.error_in(s.origin, "G2014", s.line, format!("`slice {sname}` ({x}, {y}, {w}x{h}) reaches past the {pw}x{ph} picture `{src}`"));
            return None;
        }
        let edge = self.edge_bands(&edge_props, w, h, "the slice")?;
        Some((sname, ImageSlice { picture, rect: [x as u16, y as u16, w as u16, h as u16], edge, untrimmed: [0; 4] }))
    }

    /// The picture id `source=` means by an atlas word: `name[i]` (a grid
    /// cell), `name.slice`, or `name` (a whole-picture atlas). `NO_IMAGE`
    /// after an error (G2016).
    fn atlas_slice(&mut self, word: &str, index: Option<u32>, line: u32) -> ImageKey {
        let (atlas_name, slice_name) = match word.split_once('.') {
            Some((a, s)) => (a, Some(s)),
            None => (word, None),
        };
        let Some(decl) = self.with_images(|im| im.atlas(atlas_name).cloned()) else {
            self.error("G2016", line, format!("no atlas named `{atlas_name}` — declare it with `atlas {atlas_name} source=\"res://…\"` in this file or a `uses` file (a quoted `\"res://…\"` path shows a whole picture)"));
            return NO_IMAGE;
        };
        match (&decl.shape, index, slice_name) {
            (AtlasShape::Grid(keys), Some(i), None) => match keys.get(i as usize) {
                Some(k) => *k,
                None => {
                    self.error("G2016", line, format!("`{atlas_name}` has {} cells — `{atlas_name}[0]` to `{atlas_name}[{}]`", keys.len(), keys.len() - 1));
                    NO_IMAGE
                }
            },
            (AtlasShape::Grid(_), _, _) => {
                self.error("G2016", line, format!("`{atlas_name}` is a grid atlas — pick a cell by number: `{atlas_name}[0]`"));
                NO_IMAGE
            }
            (AtlasShape::Named(list), None, Some(s)) => match list.iter().find(|(k, _)| k == s) {
                Some((_, k)) => *k,
                None => {
                    let names: Vec<&str> = list.iter().take(12).map(|(k, _)| k.as_str()).collect();
                    let more = if list.len() > 12 { ", …" } else { "" };
                    self.error("G2016", line, format!("`{atlas_name}` has no slice `{s}` — it has {}{more}", names.join(", ")));
                    NO_IMAGE
                }
            },
            (AtlasShape::Named(list), _, _) => {
                let first = list.first().map_or("…", |(k, _)| k.as_str());
                self.error("G2016", line, format!("`{atlas_name}` has named slices — pick one: `{atlas_name}.{first}`"));
                NO_IMAGE
            }
            (AtlasShape::Whole(k), None, None) => *k,
            (AtlasShape::Whole(_), _, _) => {
                self.error("G2016", line, format!("`{atlas_name}` is one whole picture — write `source={atlas_name}`"));
                NO_IMAGE
            }
        }
    }

    // ----- directives -----------------------------------------------------

    /// `is_main`: the file whose root becomes the page (a `uses` file only
    /// contributes directives).
    fn document(&mut self, doc: &Document, is_main: bool) {
        let whole: &Document = doc;
        let without_page_block: Option<Document> = self.page_block_taken_out(doc, is_main);
        let doc: &Document = without_page_block.as_ref().unwrap_or(doc);
        self.own_widgets(doc);
        collect_posed_sizes(&doc.items, None, &mut self.posed_sizes);
        // Pass 0: arrangements, so a `transition a -> b` may sit above its
        // `arrangement` lines (files written that way exist). The file's
        // anims too, so a `play(x)` or a rule's `anim=x` may sit above
        // `anim x`: the name is looked up where it is written.
        for item in &doc.items {
            if let AstItem::Node(n) = item {
                match n.type_word.as_str() {
                    "arrangement" => self.arrangement(n),
                    "anim" => self.anim(n),
                    "page_transition" => self.page_transition_decl(n),
                    _ => {}
                }
            }
        }
        // Atlases too, so a theme value may name a slice whatever the
        // order of the lines (a `uses` file's atlases arrive at its line).
        for item in &doc.items {
            if let AstItem::Node(n) = item && n.type_word == "atlas" {
                self.atlas(n);
            }
        }
        // The widgets this file declares: (name, does it take input or
        // hold a value, its line). A `for=` style written above its widget
        // is told where the widget is.
        let declared: Vec<(String, bool, u32)> = doc.items.iter().filter_map(|i| match i {
            AstItem::Node(n) if matches!(n.type_word.as_str(), "widget" | "control") => n.name.clone().map(|name| (name, widget_takes_input(n) || widget_holds_value(n), n.line)),
            _ => None,
        }).collect();
        let declared_outside: Vec<(String, bool, u32)> = std::mem::replace(&mut self.declared_here, declared);
        // Pass 1: directives, in order (uses first so later lines can override).
        for item in &doc.items {
            match item {
                AstItem::Assign { key, dollar: true, value, line } => {
                    // Keys live on DISPLAYED text only (GPAR89, the
                    // addon's rule): a keyed theme value would translate
                    // in some uses and not others.
                    if let AstValue::Str { key: Some(tk), .. } = value
                        && tk != "_"
                    {
                        self.error("G8001", *line, format!("`${key} = \"…\"/{tk}` — a theme value never carries a translation key; the key goes on the displayed text (`text=$title/{tk}` is not a form either: write the key at the `text=` use)"));
                    }
                    // Color context (GPAR30, the shipped rule): `$dim =
                    // gray` must be the COLOR gray at its use site, and
                    // `$scrim = alpha(black, 0.5)` carries its alpha. Numbers and
                    // strings pass through unchanged. An atlas slice
                    // (`$icon = toolbar.play`) is a picture, never a color.
                    let v = match (font_family_rows(value), self.atlas_named_by(value)) {
                        (Some(rows), _) => self.font_family(key, rows, *line),
                        (None, true) => self.value(value, *line, Some(PropKey::Source)),
                        (None, false) => self.value(value, *line, Some(PropKey::Background)),
                    };
                    let name = self.intern(key);
                    if self.page.theme.iter().any(|t| t.name == name && t.variant == NO_STR) {
                        self.error("G6002", *line, format!("`${key}` is defined twice"));
                    }
                    self.page.theme.push(ThemeEntry { name, variant: NO_STR, value: v });
                }
                AstItem::Assign { key, dollar: false, line, .. } => {
                    self.error("G0022", *line, format!("`{key} = …` is only legal inside a `when` block"));
                }
                AstItem::Node(n) => match n.type_word.as_str() {
                    "uses" => self.uses(n),
                    "allow" => self.allow(n),
                    "theme" => self.theme(n),
                    "style" => self.style(n),
                    "text_theme" => self.text_theme(n),
                    "widget" | "control" => self.widget(n),
                    "arrangement" | "atlas" | "anim" | "page_transition" => {}
                    "transition" if is_property_transition(n) => self.deferred_prop_transitions.push(n.clone()),
                    "transition" => {
                        let t = self.transition(n, NO_NODE);
                        self.transition_origins.push(self.origin_of(n.origin));
                        self.page.transitions.push(t);
                    }
                    "when" => {
                        if let Some(state) = self.state_word(n, true) {
                            // The one-line form (`when s a.b=1, c.d=2`)
                            // carries its responses as PROPS — read them
                            // like block lines (GPAR70; the shipped
                            // fixtures pose through it).
                            let mut items: Vec<AstItem> = n.props.iter().map(|p| AstItem::Assign { key: p.key.clone(), dollar: false, value: p.value.clone(), line: p.line }).collect();
                            items.extend(n.children.iter().cloned());
                            if items.is_empty() {
                                // GPAR93: it can never do anything — a
                                // silent no-op reads as a working pose.
                                self.error_in(n.origin, "G0054", n.line, "this `when` holds no responses — a top-level block poses nodes (`node.prop = value`)");
                            }
                            self.deferred_whens.push((state, items, n.line, false, self.origin));
                        }
                    }
                    _ => {}
                },
            }
        }
        self.declared_here = declared_outside;
        // After the files it uses, which are read at their lines above.
        // gogo's own widgets have no file a person could go to.
        if self.options.keeps_word_lines && !is_own_file(&self.origin_file()) {
            self.written_names.read(whole, self.origin);
        }
        if !is_main {
            return;
        }
        // Pass 2: the root.
        for item in &doc.items {
            if let AstItem::Node(n) = item {
                if matches!(n.type_word.as_str(), "uses" | "allow" | "theme" | "style" | "text_theme" | "widget" | "control" | "anim" | "page_transition" | "arrangement" | "atlas" | "transition" | "when") {
                    continue;
                }
                if self.root_seen {
                    self.error_in(n.origin, "G7003", n.line, "a file has one root (`View` or `Panel`)");
                    continue;
                }
                self.root_seen = true;
                if !matches!(n.type_word.as_str(), "View" | "Panel") && !self.widgets.contains_key(&n.type_word) {
                    self.error_in(n.origin, "G7003", n.line, format!("the root must be `View` (a screen) or `Panel` (a component), not `{}`", n.type_word));
                }
                let mut tmp = self.node(n, None, None);
                // The backdrop page's signals come on the root.
                tmp.handlers.append(&mut self.backdrop_wires);
                self.flatten(tmp);
                if cfg!(feature = "markdown") {
                    self.make_task_templates();
                }
            }
        }
    }

    /// Builds the hidden Checks a text's tasks (`- [ ]`, `- [x]`) are
    /// cloned from (`Page::task_templates`): gogo's, first, then one for
    /// each style a text theme's `task` line names, its own or one of a text
    /// theme it starts from. Each is a Check as a line of the file would make it,
    /// so a page's `theme { Check .AppCheck }` restyles it too.
    ///
    /// Needed once the root is placed and before `finish`: a template is
    /// a node of the page, after every node the file writes and in no
    /// node's children, so it never shows, and `finish`'s passes treat
    /// it as any Check.
    fn make_task_templates(&mut self) {
        let root: NodeId = NodeId::new(0);
        let gogo: NodeId = self.task_template(None, root);
        // Each theme's style: its own, else the nearest one's it starts from.
        let mut of_theme: Vec<(String, NodeId)> = Vec::with_capacity(self.text_themes.len());
        let mut made: Vec<(String, NodeId)> = Vec::new();
        for index in 0..self.text_themes.len() {
            let style: Option<(String, u32, u16)> = text_themes_from(&self.text_themes, index).unwrap_or_default().into_iter().find_map(|block| {
                let theme: &TextThemeAst = &self.text_themes[block];
                theme.task_style.as_ref().map(|(name, line)| (name.clone(), *line, theme.origin))
            });
            let template: NodeId = match style {
                None => gogo,
                Some((name, line, origin)) => match made.iter().find(|(had, _)| *had == name) {
                    Some((_, template)) => *template,
                    None => {
                        let outer: u16 = self.enter_origin(origin);
                        let template: NodeId = self.task_template(Some((&name, line)), root);
                        self.origin = outer;
                        made.push((name, template));
                        template
                    }
                },
            };
            of_theme.push((self.text_themes[index].name.clone(), template));
        }
        self.task_template_of = of_theme;
    }

    /// One Check template (`make_task_templates`) wearing `style` (its
    /// name and the `task` line that names it), under `root` and in none
    /// of its children.
    ///
    /// Returns the template's node.
    fn task_template(&mut self, style: Option<(&str, u32)>, root: NodeId) -> NodeId {
        let ast: AstNode = AstNode { type_word: "Check".to_string(), styles: style.iter().map(|(name, _)| name.to_string()).collect(), line: style.map_or(0, |(_, line)| line), ..AstNode::default() };
        let tmp: TmpNode = self.node(&ast, Some(self.page.nodes[root].kind), None);
        let id: NodeId = self.push_slot(tmp.node, tmp.props, tmp.handlers, tmp.whens, tmp.transitions, tmp.custom_states, tmp.arrangements, tmp.anims, tmp.key_claim, tmp.wearing, tmp.driver, tmp.follows, tmp.words, tmp.placings, root);
        self.place_children(id, tmp.children);
        self.page.task_templates.push(id);
        id
    }

    /// Reads a file's `page { backdrop  View root { … } }` block: notes
    /// `backdrop` (`Page::has_backdrop`) and the box an `in=` on it
    /// names, and puts block's root where the block stood.
    ///
    /// Needed so every later pass meets the root as it meets a bare one:
    /// a file with a bare root means `page { root }`.
    ///
    /// Returns the file without its block, or None for a file with
    /// neither `page` nor a stray `backdrop` at its top (nothing copied).
    fn page_block_taken_out(&mut self, doc: &Document, is_main: bool) -> Option<Document> {
        let is_page_word = |item: &AstItem| matches!(item, AstItem::Node(n) if n.type_word == "page" || n.type_word == "backdrop");
        if !doc.items.iter().any(is_page_word) {
            return None;
        }
        let mut items: Vec<AstItem> = Vec::with_capacity(doc.items.len());
        let mut has_page_block: bool = false;
        for item in &doc.items {
            let AstItem::Node(n) = item else {
                items.push(item.clone());
                continue;
            };
            match n.type_word.as_str() {
                "backdrop" => self.error_in(n.origin, "G7021", n.line, "`backdrop` is the first line inside a `page` block — write `page { backdrop  View root { … } }`"),
                "page" if has_page_block => self.error_in(n.origin, "G7021", n.line, "a file has one `page` block"),
                "page" => {
                    has_page_block = true;
                    if n.name.is_some() || !n.args.is_empty() || !n.props.is_empty() || !n.styles.is_empty() || !n.flags.is_empty() || !n.params.is_empty() {
                        self.error_in(n.origin, "G7021", n.line, "`page` takes no name and no properties — write `page { … }` and put them on the root inside it");
                    }
                    let mut has_root: bool = false;
                    // `in=<box>` of the block's `backdrop` line: name and line.
                    let mut named_box: Option<(String, u32)> = None;
                    for (place, child) in n.children.iter().enumerate() {
                        match child {
                            AstItem::Node(c) if c.type_word == "backdrop" => {
                                // Its words: `in=<box>`, and `page=` with
                                // `on:<signal>=` (`backdrop_signal_words`).
                                let in_box: Option<(String, u32)> = c.props.iter().find_map(|p| match p {
                                    AstProp { key, value: AstValue::Ident { word, opacity: None, .. }, line, .. } if key == "in" => Some((word.clone(), *line)),
                                    _ => None,
                                });
                                let is_its_word = |p: &AstProp| match p.key.as_str() {
                                    "in" => matches!(p.value, AstValue::Ident { opacity: None, .. }),
                                    "page" => true,
                                    key => key.starts_with("on:"),
                                };
                                if c.name.is_some() || !c.args.is_empty() || !c.props.iter().all(is_its_word) || !c.styles.is_empty() || !c.flags.is_empty() || !c.children.is_empty() {
                                    self.error_in(c.origin, "G7021", c.line, "`backdrop` is one word on a line of its own; it may name a box of this page it shows in (`in=<box>`), and the backdrop page's signals this page hears (`page=\"<file>\", on:<signal>=<Handler>`) — the program's code says which page the backdrop is");
                                } else if place != 0 {
                                    self.error_in(c.origin, "G7021", c.line, "`backdrop` is the first line of its `page` block, once — the backdrop is drawn under the page's root, so it is written above it");
                                } else if is_main {
                                    self.page.has_backdrop = true;
                                    named_box = in_box;
                                    self.backdrop_signal_words(c);
                                }
                            }
                            // What the page tells the page it is a child
                            // page of: the build writes its signal enum.
                            AstItem::Node(c) if c.type_word == "signal" => {
                                if has_root {
                                    self.error_in(c.origin, "G7021", c.line, "a page's `signal` line is written above its root — `page { signal start_pressed  View root { … } }`");
                                } else if is_main {
                                    let mut signals: Vec<SignalDecl> = std::mem::take(&mut self.page_signals);
                                    self.signal_line(c, &mut signals, "page");
                                    self.page_signals = signals;
                                }
                            }
                            AstItem::Node(_) => {
                                has_root = true;
                                items.push(child.clone());
                            }
                            AstItem::Assign { line, .. } => self.error("G7021", *line, "a `page` block holds `backdrop`, `signal` lines and the page's root — a `$value` line goes at the top of the file"),
                        }
                    }
                    if !has_root {
                        self.error_in(n.origin, "G7021", n.line, "a `page` block holds the page's root — write `page { backdrop  View root { … } }`");
                    }
                    if let Some((name, line)) = named_box {
                        // Looked for in the root as this file writes it:
                        // a widget's parts are written in the widget's file.
                        let written: Option<bool> = n.children.iter().find_map(|child| match child {
                            AstItem::Node(c) if !matches!(c.type_word.as_str(), "backdrop" | "signal") => written_box(c, &name, false),
                            _ => None,
                        });
                        self.backdrop_in = Some((name, line, written));
                    }
                }
                _ => items.push(item.clone()),
            }
        }
        Some(Document { items })
    }

    /// Reads one `signal` line into `signals`: each entry a name, with
    /// its value's type in parentheses when it carries one. `whose`: what
    /// declares it, `widget` or `page`, for the messages.
    ///
    /// Needed once for both: a widget and a page declare what they tell
    /// the line that places them in the same words, and the build writes
    /// a signal enum from either.
    fn signal_line(&mut self, b: &AstNode, signals: &mut Vec<SignalDecl>, whose: &str) {
        for entry in &b.args {
            let decl: SignalDecl = match entry {
                AstValue::Ident { word, .. } => SignalDecl { name: word.clone(), ty: None },
                AstValue::Call { name: word, args } => match args.as_slice() {
                    [AstValue::Ident { word: ty, .. }] => SignalDecl { name: word.clone(), ty: Some(ty.clone()) },
                    _ => {
                        self.error_in(b.origin, "G5012", b.line, format!("`signal {word}(…)` names one type — `{word}(f64)`, or `{word}(crate::model::Pick)`"));
                        continue;
                    }
                },
                other => {
                    self.error_in(b.origin, "G0077", b.line, format!("`signal` lists names — `signal value_changed(f64), drag_started` (got `{}`)", spell(other)));
                    continue;
                }
            };
            // Named twice, the enum would have two variants of one name.
            if signals.iter().any(|s| s.name == decl.name) {
                self.error_in(b.origin, "G0077", b.line, format!("`signal {}` is listed twice — each signal is named once", decl.name));
                continue;
            }
            // A placement's `on:activate` would not say whether it means
            // the event or the signal.
            if EVENTS.contains(&decl.name.as_str()) || decl.name == "key" {
                self.error_in(b.origin, "G0077", b.line, format!("`signal {}`: `{}` is an event word, so `on:{}` on a placement could not say which it means — name what happened in the {whose}'s words: `undo_pressed`, `value_changed`", decl.name, decl.name, decl.name));
                continue;
            }
            // The enum is written in the build's file, where the `use`
            // lines of the app's code do not reach.
            if let Some(ty) = &decl.ty && !RUST_OWN_TYPES.contains(&ty.as_str()) && !ty.contains("::") {
                // A widget's `code` line is written the same way.
                let like: &str = if whose == "widget" { ", as the `code` line names the struct" } else { "" };
                self.error_in(b.origin, "G5012", b.line, format!("`signal {}({ty})`: a type that is not Rust's own is written by its full path{like} — `{}(crate::model::{ty})`", decl.name, decl.name));
            }
            signals.push(decl);
        }
    }

    /// What a `ChildPage` line says of the page it takes: checks the
    /// line, and reads the signals of the page its `page=` names.
    ///
    /// Needed where the line is read: the page's own file says which
    /// signals it has, and an `on:` word of the line must be one of them.
    ///
    /// Returns the named page's signals, or `None` when the line names
    /// no page, or one the line cannot take (said with G7023).
    fn child_page_line(&mut self, n: &AstNode) -> Option<Vec<SignalDecl>> {
        let child: Option<&AstNode> = n.children.iter().find_map(|c| match c {
            AstItem::Node(c) if !matches!(c.type_word.as_str(), "when" | "transition" | "theme") => Some(c),
            _ => None,
        });
        if let Some(c) = child {
            self.error_in(c.origin, "G7023", c.line, format!("a `ChildPage` holds no nodes — the page the program's code sets into it fills it; write `{}` beside the box in a `Layers` (after the box to draw it over the child page, before it to draw it under)", c.type_word));
        }
        let p: &AstProp = n.props.iter().find(|p| p.key == "page")?;
        let Some(file) = page_file_name(&p.value) else {
            self.error_in(p.origin, "G7023", p.line, format!("`page={}`: `page=` names the child page's file in the pages' folder, in quotes — `page=\"welcome.gogo\"`", spell(&p.value)));
            return None;
        };
        if !self.wirings.is_empty() {
            self.error_in(p.origin, "G7023", p.line, format!("`page=\"{file}\"` inside a widget: a widget is placed on many pages, and the build types a box by its page only in a page's own file — write `ChildPage` with no `page=` here (it takes any page), or place the box in the page's file"));
            return None;
        }
        if n.name.is_none() {
            self.error_in(n.origin, "G7023", n.line, format!("a `ChildPage` that names its page needs a name — the page's code sets the child page by it: `ChildPage welcome page=\"{file}\"`"));
            return None;
        }
        let Some(text) = (self.loader)(file) else {
            self.error_in(p.origin, "G7023", p.line, format!("`page=\"{file}\"`: no such file in the pages' folder — `page=` names a page's file beside this one"));
            return None;
        };
        let mut diags: Vec<Diagnostic> = Vec::new();
        let doc: Document = parse(&text, &mut diags);
        let Some(signals) = page_signals_of(&doc) else {
            self.error_in(p.origin, "G7023", p.line, format!("`page=\"{file}\"`: that file is no page — it has no root (`View`, `Panel`) and no `page` block, so the build writes no page for it"));
            return None;
        };
        Some(signals)
    }

    /// One `on:<signal>=<Handler>` word of a `ChildPage` line, as a
    /// handler on the box under the signal's name. `signals`: what
    /// `child_page_line` read for the line.
    ///
    /// Returns `None` for a refused word (G7024).
    fn child_page_wire(&mut self, n: &AstNode, signal: &str, p: &AstProp, signals: Option<&Vec<SignalDecl>>) -> Option<OnHandler> {
        let Some(signals) = signals else {
            // A `page=` the line cannot take is already said.
            if !n.props.iter().any(|p| p.key == "page") {
                self.error_in(p.origin, "G7024", p.line, format!("`on:{signal}` on a `ChildPage` wires a signal of the page the box takes, and this line names none — name the page's file: `page=\"welcome.gogo\"`"));
            }
            return None;
        };
        let file: &str = n.props.iter().find(|p| p.key == "page").and_then(|p| p.value.as_str()).unwrap_or_default();
        let Some(decl) = signals.iter().find(|s| s.name == signal) else {
            let list: String = match signals.is_empty() {
                true => format!("`{file}` declares no signal — its `page` block says what it tells its parent page: `page {{ signal {signal}  View root {{ … }} }}`"),
                false => format!("`{file}` declares {}", signals.iter().map(|s| format!("`{}`", s.name)).collect::<Vec<_>>().join(", ")),
            };
            self.error_in(p.origin, "G7024", p.line, format!("`on:{signal}`: the page this box takes has no signal `{signal}` — {list}"));
            return None;
        };
        let Some(handler) = p.value.as_ident() else {
            self.error_in(p.origin, "G7024", p.line, format!("`on:{signal}={}`: a child page's signal goes to a handler of this page — write its name: `on:{signal}={}`", spell(&p.value), pascal_handler(signal)));
            return None;
        };
        let value: HandlerValue = if decl.ty.is_some() { HandlerValue::OfSignal } else { HandlerValue::NoValue };
        Some(OnHandler { event: self.intern(signal), action: Action::Named(self.intern(handler)), value })
    }

    /// The `page=` and `on:<signal>=<Handler>` words of a `backdrop`
    /// line: the backdrop page's signals this page hears. Notes the file
    /// (`Page::backdrop_page`), and keeps each handler for the root
    /// (`backdrop_wires`).
    ///
    /// Needed where the line is read: the program's code picks the
    /// backdrop page, so the line names its file, and each `on:` word
    /// must be a signal that file declares.
    fn backdrop_signal_words(&mut self, c: &AstNode) {
        let wires: Vec<&AstProp> = c.props.iter().filter(|p| p.key.starts_with("on:")).collect();
        let Some(p) = c.props.iter().find(|p| p.key == "page") else {
            if let Some(w) = wires.first() {
                let signal: &str = &w.key["on:".len()..];
                self.error_in(w.origin, "G7024", w.line, format!("`on:{signal}` on a `backdrop` line wires a signal of the backdrop page, and this line names no page — the program's code picks the backdrop page, so name its file: `backdrop page=\"board_page.gogo\", on:{signal}=…`"));
            }
            return;
        };
        let Some(file) = page_file_name(&p.value) else {
            self.error_in(p.origin, "G7021", p.line, format!("`page={}`: `page=` names the backdrop page's file in the pages' folder, in quotes — `backdrop page=\"board_page.gogo\", on:tapped=BoardTapped`", spell(&p.value)));
            return;
        };
        // With no `on:` word, `page=` would say something nothing reads.
        if wires.is_empty() {
            self.error_in(p.origin, "G7021", p.line, format!("`page=\"{file}\"` on a `backdrop` line names the page whose signals its `on:` words wire, and this line wires none — wire one (`on:<signal>=<Handler>`), or drop `page=`"));
            return;
        }
        let Some(text) = (self.loader)(file) else {
            self.error_in(p.origin, "G7021", p.line, format!("`page=\"{file}\"`: no such file in the pages' folder — `page=` names the backdrop page's file beside this one"));
            return;
        };
        let mut diags: Vec<Diagnostic> = Vec::new();
        let doc: Document = parse(&text, &mut diags);
        let Some(signals) = page_signals_of(&doc) else {
            self.error_in(p.origin, "G7021", p.line, format!("`page=\"{file}\"`: that file is no page — it has no root (`View`, `Panel`) and no `page` block, so the build writes no page for it"));
            return;
        };
        for w in wires {
            let signal: &str = &w.key["on:".len()..];
            let Some(decl) = signals.iter().find(|s| s.name == signal) else {
                let list: String = match signals.is_empty() {
                    true => format!("`{file}` declares no signal — its `page` block says what it tells the page that shows it: `page {{ signal {signal}  View root {{ … }} }}`"),
                    false => format!("`{file}` declares {}", signals.iter().map(|s| format!("`{}`", s.name)).collect::<Vec<_>>().join(", ")),
                };
                self.error_in(w.origin, "G7024", w.line, format!("`on:{signal}`: the backdrop page has no signal `{signal}` — {list}"));
                continue;
            };
            let Some(handler) = w.value.as_ident() else {
                self.error_in(w.origin, "G7024", w.line, format!("`on:{signal}={}`: the backdrop page's signal goes to a handler of this page — write its name: `on:{signal}={}`", spell(&w.value), pascal_handler(signal)));
                continue;
            };
            let value: HandlerValue = if decl.ty.is_some() { HandlerValue::OfSignal } else { HandlerValue::NoValue };
            let wire: OnHandler = OnHandler { event: self.intern(signal), action: Action::Named(self.intern(handler)), value };
            self.backdrop_wires.push(wire);
        }
        self.page.backdrop_page = self.intern(file);
    }

    /// Reads each of gogo's own widgets that `doc` names (`own_widgets`), and
    /// that no file before it declares.
    ///
    /// Needed before anything of `doc` is compiled: its widgets, its styles and
    /// its theme may be about one. A widget of the same name that `doc` declares
    /// or uses comes after it and takes its place.
    fn own_widgets(&mut self, doc: &Document) {
        for own in OWN_WIDGETS {
            if !self.widgets.contains_key(own.name) && own.is_named_in(&doc.items) {
                self.used_text(own.file, own.text);
            }
        }
    }

    fn uses(&mut self, n: &AstNode) {
        // A word with no quotes is the line's name, as a parser reads it.
        if let (true, Some(bare)) = (n.args.is_empty(), n.name.as_deref()) {
            self.error_in(n.origin, "G0023", n.line, format!("`uses {bare}`: a file's path goes in quotes — `uses \"{bare}\"`"));
            return;
        }
        let Some(path) = n.args.first().and_then(|a| a.as_str()) else {
            self.error_in(n.origin, "G0023", n.line, "`uses` needs a quoted path");
            return;
        };
        if let Some(AstValue::Str { key: Some(k), .. }) = n.args.first() {
            self.error_in(n.origin, "G0023", n.line, format!("`uses` takes one quoted path — `/{k}` is a translation key, and a path is never translated"));
            return;
        }
        // One file per line. Needed because nothing reads a second path
        // on the line.
        if let Some(extra) = n.args.get(1) {
            self.error_in(n.origin, "G0023", n.line, format!("`uses` takes one quoted path — write `uses {}` on a line of its own", spell(extra)));
        }
        // A nested `uses` resolves against the INCLUDING file's
        // directory (GPAR35, the addon's rule): `sub/widgets.gogo`
        // writing `uses "inner.gogo"` loads `sub/inner.gogo`.
        let base = self.use_dirs.last().cloned().unwrap_or_default();
        let full = join_uses(&base, path);
        if !self.used.insert(full.clone()) {
            return;
        }
        let Some(text) = (self.loader)(&full) else {
            self.uses_read.push(full.clone());
            let looked = if full == path { String::new() } else { format!(" (looked for `{full}`, from the including file's directory)") };
            self.error_in(n.origin, "G0024", n.line, format!("`uses \"{path}\"`: file not found{looked}"));
            return;
        };
        self.used_text(&full, &text);
    }

    /// Takes what `text`, the file `full`, declares.
    fn used_text(&mut self, full: &str, text: &str) {
        self.uses_read.push(full.to_string());
        let origin: u16 = self.uses_read.len() as u16;
        let mut diags = Vec::new();
        let mut doc = parse(text, &mut diags);
        doc.stamp_origin(origin);
        for d in diags {
            self.diags.push(d.in_file(full));
        }
        let outer: u16 = std::mem::replace(&mut self.origin, origin);
        self.untranslated_check(&doc);
        self.use_dirs.push(full.rsplit_once('/').map(|(d, _)| d.to_string()).unwrap_or_default());
        self.document(&doc, false);
        self.use_dirs.pop();
        self.origin = outer;
    }

    /// `allow untranslated`: this file's text stays English on purpose,
    /// so the G8002 check skips it (`untranslated_check` reads the line;
    /// here it is only validated). Top of a file only.
    fn allow(&mut self, n: &AstNode) {
        let is_bare = n.args.is_empty() && n.props.is_empty() && n.params.is_empty() && n.children.is_empty() && n.styles.is_empty() && n.flags.is_empty();
        if n.name.as_deref() != Some("untranslated") || !is_bare {
            self.error_in(n.origin, "G8003", n.line, "`allow` takes one word: `allow untranslated` (this file's text stays English on purpose)");
        }
    }

    /// G8002, when the host asks for it (`CompileOptions::require_keys`):
    /// every string this file displays carries a translation key — `/key`,
    /// or `/_` for text that stays English on purpose. Needed so a build
    /// that ships in several languages cannot ship English-only text by
    /// accident. Limit: it reads THIS file's own lines, before `uses`
    /// merges anything, so `allow untranslated` covers exactly the text
    /// written in the file that says it (a widget's body follows its own
    /// file, an instance line's `caption="…"` the page's). Skipped: asset
    /// paths and any other address with a scheme, `areas=` rows, `atlas`/`arrangement`/`uses` lines, and text
    /// with no letter in it ("100%", "1/1", "16:9").
    fn untranslated_check(&mut self, doc: &Document) {
        if !self.options.require_keys {
            return;
        }
        let allowed = doc.items.iter().any(|i| matches!(i, AstItem::Node(n) if n.type_word == "allow" && n.name.as_deref() == Some("untranslated")));
        if allowed {
            return;
        }
        let mut found: Vec<(u32, String)> = Vec::new();
        for item in &doc.items {
            untranslated_in_item(item, &mut found);
        }
        for (line, text) in found {
            let shown: String = if text.chars().count() > 40 { format!("{}…", text.chars().take(40).collect::<String>()) } else { text };
            self.error("G8002", line, format!("\"{shown}\" has no translation key — write \"…\"/key, \"…\"/_ for text that stays English, or `allow untranslated` at the top of the file"));
        }
    }

    fn theme(&mut self, n: &AstNode) {
        let variant = match &n.name {
            Some(v) => self.intern(v),
            None => NO_STR,
        };
        if let Some(v) = &n.name {
            self.theme_variants.push((v.clone(), n.line));
        }
        // `theme font=…` written as a top-level LINE: the node-body
        // override form, misplaced — dropped silently before (GPAR88).
        if n.name.is_none() && !n.props.is_empty() && n.children.is_empty() {
            self.error_in(n.origin, "G3006", n.line, format!("subtree theme overrides go inside a node's body, not at top level — for a default use a block: `theme {{ {} = … }}`", n.props[0].key));
            return;
        }
        for item in &n.children {
            match item {
                AstItem::Assign { key, dollar: true, value, line } => {
                    // Keys live on displayed text only (GPAR89) — see
                    // the top-level `$` arm.
                    if let AstValue::Str { key: Some(tk), .. } = value
                        && tk != "_"
                    {
                        self.error("G8001", *line, format!("`${key} = \"…\"/{tk}` — a theme value never carries a translation key; keys live on displayed text"));
                    }
                    // Color context — see the top-level `$` arm (GPAR30).
                    let v = match font_family_rows(value) {
                        Some(rows) => self.font_family(key, rows, *line),
                        None => self.value(value, *line, Some(PropKey::Background)),
                    };
                    let name = self.intern(key);
                    if self.page.theme.iter().any(|t| t.name == name && t.variant == variant) {
                        self.error("G6002", *line, format!("`${key}` is defined twice in this theme block"));
                    }
                    self.page.theme.push(ThemeEntry { name, variant, value: v });
                }
                AstItem::Assign { key, dollar: false, value, line } => {
                    // Control defaults: `font = $x`, `font_size = 15` land on
                    // every text-bearing kind.
                    if let Some(pk) = PropKey::from_word(key) {
                        if pk == PropKey::DisabledOpacity {
                            // Page-wide: parked on the root kind's defaults,
                            // `Page::disabled_opacity` reads it back.
                            let v = self.value(value, *line, Some(pk));
                            let first = self.page.props.len() as u32;
                            self.page.props.push(Prop { key: pk, value: v });
                            self.page.kind_defaults.push(KindDefault { kind: Kind::View, props: (first, 1), variant });
                            continue;
                        }
                        // Text color has ONE word, `font_color`: on a node, in
                        // a subtree's `theme font_color=…` and here. `color`
                        // is a shape's fill; in this block it was stored and
                        // read by nothing.
                        if pk == PropKey::Color {
                            self.error("G3006", *line, "`color` in a `theme` block is not the text color — the page's text color is `font_color = …` (`color` is a shape's fill)");
                            continue;
                        }
                        // The text theme of every Label and Document: one
                        // row per kind and variant, as `font` keeps.
                        if pk == PropKey::TextTheme {
                            let Some(name) = self.text_theme_pick(value, *line) else { continue };
                            for kind in [Kind::Label, Kind::Document] {
                                let Page { props, kind_defaults, .. } = &mut self.page;
                                kind_defaults.retain(|d| !(d.kind == kind && d.variant == variant && d.props.1 == 1 && props[d.props.0 as usize].key == pk));
                                let first = self.page.props.len() as u32;
                                self.page.props.push(Prop { key: pk, value: Value::VIdent(name) });
                                self.page.kind_defaults.push(KindDefault { kind, props: (first, 1), variant });
                            }
                            continue;
                        }
                        if matches!(pk, PropKey::Font | PropKey::FontSize | PropKey::FontColor | PropKey::FontWeight) {
                            let v = self.value(value, *line, Some(pk));
                            for kind in [Kind::Label, Kind::Button, Kind::Input, Kind::Check, Kind::Toggle, Kind::Radio, Kind::View, Kind::Panel] {
                                // A later default replaces an earlier one
                                // (the page's over an included file's), so
                                // the table keeps one row per kind and word.
                                let Page { props, kind_defaults, .. } = &mut self.page;
                                kind_defaults.retain(|d| !(d.kind == kind && d.variant == variant && d.props.1 == 1 && props[d.props.0 as usize].key == pk));
                                let first = self.page.props.len() as u32;
                                self.page.props.push(Prop { key: pk, value: v });
                                self.page.kind_defaults.push(KindDefault { kind, props: (first, 1), variant });
                            }
                            continue;
                        }
                    }
                    // Palette override: `red = #E51400` (§7: bare names only here).
                    if self.palette_lookup(key, false).is_none() {
                        self.error("G6003", *line, format!("`{key}` is not a palette color (new names are `$values`)"));
                        continue;
                    }
                    let is_dark_block = self.page.str(variant) == "dark";
                    if variant != NO_STR && !is_dark_block {
                        // Only `dark` has a second color column; a color
                        // scoped to any other variant is a `$value`
                        // (which IS variant-gated) — recoloring a palette
                        // word there would silently apply everywhere.
                        self.error("G6006", *line, format!("a palette override in `theme {} {{ }}` has no color column of its own — only the well-known `dark` block does; a variant-scoped color is a `$value` (`theme {} {{ $name = … }}`)", self.page.str(variant), self.page.str(variant)));
                        continue;
                    }
                    if matches!(value, AstValue::Color { pos: Some(_), .. } | AstValue::Ident { pos: Some(_), .. }) {
                        self.error("G0040", *line, "`@` positions a gradient stop — it only goes on entries of a Gradient's `stops=` list");
                        continue;
                    }
                    // A BARE-word override is a link, followed at every
                    // use (`red = green` then `green = X` moves red;
                    // GPAR88); a chain that returns to its start can
                    // never resolve (G6005). A worded value in `alpha(…)`
                    // bakes bytes below instead — the alpha is applied
                    // once, here.
                    if let AstValue::Ident { word, opacity: None, pos: None } = value {
                        if self.palette_lookup(word, false).is_none() {
                            let mut pool: Vec<String> = self.palette.keys().cloned().collect();
                            pool.extend(self.mode_palette.keys().cloned());
                            pool.extend(PALETTE_ALIASES.iter().map(|(a, _)| (*a).to_string()));
                            let hint = suggest(word, &pool);
                            let tail = if hint.is_empty() { String::new() } else { format!(" — {hint}") };
                            self.error("G6004", *line, format!("`{key} = …` needs a color{tail}"));
                            continue;
                        }
                        if is_dark_block {
                            self.palette_links_dark.insert(key.clone(), word.clone());
                            self.palette_dark.remove(key);
                        } else {
                            self.palette_links.insert(key.clone(), word.clone());
                            self.palette.remove(key);
                        }
                        let mut cur = word.clone();
                        for _ in 0..16 {
                            if cur == *key {
                                self.error("G6005", *line, format!("circular color override chain at '{key}'"));
                                break;
                            }
                            let next = if is_dark_block { self.palette_links_dark.get(&cur) } else { self.palette_links.get(&cur) };
                            if let Some(nxt) = next {
                                cur = nxt.clone();
                                continue;
                            }
                            match PALETTE_ALIASES.iter().find(|(a, _)| *a == cur) {
                                Some((_, of)) => cur = (*of).to_string(),
                                None => break,
                            }
                        }
                        continue;
                    }
                    match self.color_value(value) {
                        Some(c) => {
                            if is_dark_block {
                                self.palette_dark.insert(key.clone(), c);
                                self.palette_links_dark.remove(key);
                            } else {
                                self.palette.insert(key.clone(), c);
                                self.palette_links.remove(key);
                            }
                        }
                        None => {
                            self.error("G6004", *line, format!("`{key} = …` needs a color written here — a hex (`{key} = #E51400`) or another palette word (`{key} = blue`), not `{}`", spell(value)));
                        }
                    }
                }
                AstItem::Node(kn) => {
                    // Kind defaults: `Button background=..., font_size=...`.
                    // A declared widget that takes input or holds a value
                    // is a legal entry too (GP40 step 3, user 2026-09-02):
                    // its slots and states make the entry checkable like a
                    // built-in's. A widget with neither has nothing to
                    // check: style its nodes by name.
                    let kind = Kind::from_word(&kn.type_word);
                    let user_widget = kind.is_none() && self.widgets.get(&kn.type_word).is_some_and(|d| d.has_contract());
                    if kind.is_none() && !user_widget {
                        self.error_in(kn.origin, "G3006", kn.line, format!("`{}` takes no theme entry — an entry defaults a built-in kind (`Slider`, `Button`) or a widget that takes input or declares `$value`", kn.type_word));
                        continue;
                    }
                    // A theme entry is the prototype for EVERY node of
                    // its kind (GPAR88, the shipped fences): no name, no
                    // wiring, no placement, one entry per kind per block.
                    if let Some(nm) = &kn.name {
                        self.error_in(kn.origin, "G3006", kn.line, format!("a theme entry has no name — it is the prototype for EVERY {}; names (and wiring) belong to instances (`{nm}`)", kn.type_word));
                        continue;
                    }
                    if let Some(wp) = kn.props.iter().find(|p| p.key.starts_with("on:")) {
                        self.error_in(wp.origin, "G3006", wp.line, format!("wiring belongs to instances — a theme entry has no name to wire; drop `{}`", wp.key));
                        continue;
                    }
                    // An entry is one line of defaults. Needed because
                    // nothing reads a block under it: a line written there
                    // shows nowhere.
                    match kn.children.first() {
                        Some(AstItem::Node(c)) if matches!(c.type_word.as_str(), "when" | "transition") => {
                            self.error_in(c.origin, "G3006", c.line, format!("a theme entry is one line of defaults — a `{}` line under it is never read; put it in a style the entry wears (`style Look for={} {{ … }}`, then `theme {{ {} .Look }}`)", c.type_word, kn.type_word, kn.type_word));
                            continue;
                        }
                        Some(AstItem::Node(c)) => {
                            self.error_in(c.origin, "G3006", c.line, format!("a theme entry holds no children — it is the defaults of EVERY {}, written on one line; `{}` here would never show", kn.type_word, c.type_word));
                            continue;
                        }
                        Some(AstItem::Assign { key, line, .. }) => {
                            self.error("G3006", *line, format!("a theme entry is one line of defaults — `{key} = …` under it is never read; write it on the entry's line (`{} {key}=…`)", kn.type_word));
                            continue;
                        }
                        None => {}
                    }
                    const ENTRY_PLACEMENT_KEYS: &[&str] = &["width", "height", "min_width", "min_height", "max_width", "max_height", "size", "min_size", "x", "y", "position", "halign", "valign", "margin", "margin_left", "margin_top", "margin_right", "margin_bottom", "overlay"];
                    if let Some(pp) = kn.props.iter().find(|p| ENTRY_PLACEMENT_KEYS.contains(&p.key.as_str())) {
                        self.error_in(pp.origin, "G3006", pp.line, format!("`{}=` is placement — it belongs where the instance sits, not on a type default", pp.key));
                        continue;
                    }
                    if kn.args.iter().any(|a| matches!(a, AstValue::Size { .. })) {
                        self.error_in(kn.origin, "G3006", kn.line, "a WxH size is placement — it belongs where the instance sits, not on a type default");
                        continue;
                    }
                    if self.theme_entry_kinds.contains(&(kn.type_word.clone(), variant)) {
                        self.error_in(kn.origin, "G3006", kn.line, format!("duplicate theme entry for {} — one prototype per type per block; fold the props into it", kn.type_word));
                        continue;
                    }
                    // A style named on the entry must dress this kind
                    // (its `for=` says which) — the mismatch would default
                    // one control with another's slot words.
                    for sname in &kn.styles {
                        let target = self.find_style(sname).and_then(|sd| sd.for_target.clone());
                        if let Some(t) = target && t != kn.type_word {
                            self.error_in(kn.origin, "G3006", kn.line, format!("style `{sname}` is for {t} — this entry defaults {}", kn.type_word));
                        }
                    }
                    self.theme_entry_kinds.push((kn.type_word.clone(), variant));
                    if user_widget {
                        // A declared widget's entry takes a style; its prop
                        // defaults are its `$param=` line — an entry
                        // prop would silently shadow the param scope.
                        if let Some(p) = kn.props.first() {
                            self.error_in(p.origin, "G3006", p.line, format!("a `{}` entry takes a style (`theme {{ {} .X }}`) — prop defaults live on the widget's `$param=` line", kn.type_word, kn.type_word));
                        }
                        if variant != NO_STR {
                            // A declared widget's style writes bake per
                            // instance at compile — they can't switch
                            // with the variant (variant-stamped writes,
                            // LATER IF NEEDED: todo-gogo.md GP47).
                            if !kn.styles.is_empty() {
                                self.error_in(kn.origin, "G3006", kn.line, format!("a variant entry can't restyle `{}` yet — its style's writes bake at compile and don't switch with the variant", kn.type_word));
                            }
                            continue;
                        }
                        if !kn.styles.is_empty() {
                            let e = self.entry_styles.entry(kn.type_word.clone()).or_default();
                            e.0.extend(kn.styles.iter().cloned());
                        }
                        continue;
                    }
                    let kind = kind.unwrap_or(Kind::Layers);
                    if variant == NO_STR {
                        // The entry's style dresses every node of the
                        // kind — worn at each node build, weakest.
                        if !kn.styles.is_empty() {
                            let e = self.entry_styles.entry(kn.type_word.clone()).or_default();
                            e.0.extend(kn.styles.iter().cloned());
                            e.1.extend(kn.props.iter().map(|p| p.key.clone()));
                        }
                    }
                    if variant != NO_STR {
                        // A variant entry's style: base-look props only,
                        // as rows of the variant's own kind defaults.
                        //
                        // Needed before the line's row because
                        // `Page::kind_default` reads the rows last first:
                        // the line's own word then beats the same word
                        // from a style, and of two styles the one named
                        // later wins, as on a node.
                        //
                        // `when`/`transition` can't switch with the
                        // variant yet (variant-stamped writes, LATER IF
                        // NEEDED: todo-gogo.md GP47).
                        for sname in &kn.styles {
                            let Some(def) = self.resolve_style(sname, kn.line) else { continue };
                            if !def.whens.is_empty() || !def.transitions.is_empty() {
                                self.error_in(kn.origin, "G3006", kn.line, format!("style `{sname}` carries `when`/`transition` — those don't switch with the variant yet; a variant entry's style holds base-look props"));
                                continue;
                            }
                            let first = self.page.props.len() as u32;
                            for p in &def.props {
                                if let Some(prop) = self.prop(p, kind) {
                                    self.page.props.push(prop);
                                }
                            }
                            let count = self.page.props.len() as u32 - first;
                            self.page.kind_defaults.push(KindDefault { kind, props: (first, count), variant });
                        }
                    }
                    let first = self.page.props.len() as u32;
                    for p in &kn.props {
                        if let Some(prop) = self.prop(p, kind) {
                            self.page.props.push(prop);
                        }
                    }
                    let count = self.page.props.len() as u32 - first;
                    self.page.kind_defaults.push(KindDefault { kind, props: (first, count), variant });
                }
            }
        }
    }

    fn style(&mut self, n: &AstNode) {
        let Some(name) = n.name.clone() else {
            self.error_in(n.origin, "G0025", n.line, "`style` needs a name");
            return;
        };
        if let Some(p) = n.props.iter().find(|p| p.key == "overflow") {
            self.error_in(p.origin, "G7029", p.line, "`overflow=` in a style — it says which boxes the build makes for a Toolbar, so it stands on the Toolbar's own line: `Toolbar tools overflow=more`");
        }
        if let Some(p) = n.props.iter().find(|p| matches!(p.key.as_str(), "action" | "show_under_system_title_bar_macos_linux")) {
            self.error_in(p.origin, "G7034", p.line, format!("`{}=` in a style — it says what one box does to the window, so it stands on that box's own line", p.key));
        }
        let def = self.style_def(&name, n);
        self.styles.insert(name, def);
    }

    /// Reads a `text_theme Reader .Base, spacing=12 { h2
    /// font_size=22 }` block: checks each line inside names a part of a
    /// text and each word is one its part takes, and keeps the block for
    /// `place_text_themes`.
    ///
    /// Needed at the block's lines: a part that does not exist, or a word
    /// its part does not read, would give no text a look, with a clean
    /// build.
    fn text_theme(&mut self, n: &AstNode) {
        let Some(name) = n.name.clone() else {
            self.error_in(n.origin, "G6011", n.line, "`text_theme` needs a name: `text_theme Reader { h2 font_size=22 }` — a Label or a Document picks it by its name (`text_theme=Reader`)");
            return;
        };
        if self.text_themes.iter().any(|theme| theme.name == name) {
            self.error_in(n.origin, "G6011", n.line, format!("text theme `{name}` is declared twice — one block a name; a look that starts from it is a block of its own: `text_theme Other .{name} {{ … }}`"));
            return;
        }
        if let Some(arg) = n.args.first() {
            self.error_in(n.origin, "G6009", n.line, format!("`{}` on a `text_theme` line — the line takes a name, `.Name` of a text theme it starts from, and `spacing=`", spell(arg)));
        }
        let mut words: Vec<(TextPart, AstProp)> = Vec::new();
        let mut task_style: Option<(String, u32)> = None;
        for p in &n.props {
            self.text_theme_word(TextPart::Text, p, &mut words);
        }
        let mut parts_seen: Vec<TextPart> = Vec::new();
        for item in &n.children {
            match item {
                AstItem::Node(line) => {
                    let Some(part) = TextPart::from_word(&line.type_word) else {
                        let pool: Vec<String> = TextPart::ALL.iter().map(|part| part.word().to_string()).collect();
                        let hint: String = suggest(&line.type_word, &pool);
                        let tail: String = if hint.is_empty() { String::new() } else { format!(" — {hint}") };
                        self.error_in(line.origin, "G6009", line.line, format!("`{}` is no part of a text — a text theme's lines are `h1` to `h6`, `code`, `link`, `quote`, `code_block`, `quote_bar`, `rule`, `list`, `picture`, `table` and `task`{tail}", line.type_word));
                        continue;
                    };
                    if parts_seen.contains(&part) {
                        self.error_in(line.origin, "G6009", line.line, format!("`{}` is written twice in this text theme — one line a part: fold its words into the first", part.word()));
                        continue;
                    }
                    parts_seen.push(part);
                    // A task's box is a Check: its line names the Check's
                    // style, as a node's line does (`task .TaskCheck`).
                    let takes_style: bool = part == TextPart::Task && line.styles.len() == 1;
                    if takes_style {
                        task_style = Some((line.styles[0].clone(), line.line));
                    }
                    if line.name.is_some() || !line.args.is_empty() || (!line.styles.is_empty() && !takes_style) || !line.children.is_empty() || !line.flags.is_empty() {
                        if part == TextPart::Task && line.styles.len() > 1 {
                            self.error_in(line.origin, "G6009", line.line, "a text theme's `task` line names one style, the look of its tasks' Checks: `task .TaskCheck size=14`");
                            continue;
                        }
                        self.error_in(line.origin, "G6009", line.line, format!("a text theme's `{0}` line is its words and nothing else: `{0} {1}=…`", part.word(), part.words()[0].word()));
                        continue;
                    }
                    for p in &line.props {
                        self.text_theme_word(part, p, &mut words);
                    }
                }
                AstItem::Assign { key, line, .. } => {
                    self.error("G6009", *line, format!("`{key} = …` in a text theme — a part's looks go on the part's line: `h2 font_size=22`; the text's own words on the `text_theme` line: `text_theme Reader spacing=12 {{ … }}`"));
                }
            }
        }
        self.text_themes.push(TextThemeAst { name, starts_from: n.styles.clone(), words, task_style, line: n.line, origin: self.origin });
    }

    /// Keeps one word of a text theme's line if `part` takes it, once.
    ///
    /// Needed so a word its part never reads (`color=` on a heading, whose
    /// letters are `font_color=`) is refused where it is written.
    fn text_theme_word(&mut self, part: TextPart, p: &AstProp, words: &mut Vec<(TextPart, AstProp)>) {
        let takes: &[PropKey] = part.words();
        if !PropKey::from_word(&p.key).is_some_and(|key| takes.contains(&key)) {
            let list: Vec<String> = takes.iter().map(|key| format!("`{}`", key.word())).collect();
            let message: String = match part {
                TextPart::Text => format!("`{}=` on a `text_theme` line — the line takes {} and the `.Name` of a text theme it starts from; a part's look goes on the part's own line inside: `h2 font_size=22`", p.key, list.join(", ")),
                _ => format!("`{}=` is no word of a text theme's `{}` — it takes {}", p.key, part.word(), list.join(", ")),
            };
            self.error_in(p.origin, "G6009", p.line, message);
            return;
        }
        if words.iter().any(|(had, word)| *had == part && word.key == p.key) {
            self.error_in(p.origin, "G6009", p.line, format!("`{}=` is written twice on this line", p.key));
            return;
        }
        words.push((part, p.clone()));
    }

    /// The text theme a `text_theme=Reader` picks, noted for the check
    /// that a block of that name is written (`place_text_themes`).
    ///
    /// Needed in one place for the three spellings: a node's line, a
    /// subtree's `theme text_theme=…` and the `theme { }` block.
    ///
    /// Returns the name, or None (reported) for a value that is no name.
    fn text_theme_pick(&mut self, value: &AstValue, line: u32) -> Option<StrId> {
        let AstValue::Ident { word, opacity: None, pos: None } = value else {
            self.error("G6008", line, format!("`text_theme=` takes a text theme's name: `text_theme=Reader`, not `{}`", spell(value)));
            return None;
        };
        let name: StrId = self.intern(word);
        let origin: u16 = self.origin;
        self.text_theme_picks.push((name, line, origin));
        Some(name)
    }

    /// One style block's definition (`for=` pulled, `when`/
    /// `transition` children collected) — shared by page-level `style`
    /// lines and a widget's scoped ones (GP32).
    fn style_def(&mut self, name: &str, n: &AstNode) -> StyleDef {
        // `for=Button` names the ONE control type the style may dress —
        // wearing it elsewhere is refused where the style is applied.
        let mut props: Vec<AstProp> = n.props.clone();
        let mut for_target: Option<String> = None;
        if let Some(i) = props.iter().position(|p| p.key == "for") {
            if i != 0 {
                self.error("G3006", props[i].line, format!("`for=` comes first — the reader knows the target before any other word; reorder: `style {name} for=…, …`"));
            }
            let fp = props.remove(i);
            match fp.value.as_ident() {
                Some(word) if Kind::from_word(word).is_some() => for_target = Some(word.to_string()),
                // A declared `widget` is a legal `for=` target — its
                // contract is checkable, unlike a plain widget's body.
                Some(word) if self.widgets.get(word).is_some_and(|d| d.has_contract()) => {
                    for_target = Some(word.to_string());
                }
                Some(word) if self.widgets.contains_key(word) => {
                    self.error_in(fp.origin, "G3006", fp.line, format!("`{word}` is a widget that takes no input and holds no value (no `behavior`, `state`, `state_builtin` or `keys` line, no `$value`) — such a widget is styled through its own body's nodes, not `for=`"));
                }
                Some(word) => match self.declared_here.iter().find(|(name, _, _)| name == word).cloned() {
                    Some((_, true, at)) => self.error_in(fp.origin, "G3006", fp.line, format!("`{word}` is declared below, at {} — a `for=` style reads its widget's slots, so it goes after the `widget {word}` declaration", self.place(fp.origin, at))),
                    Some((_, false, _)) => self.error_in(fp.origin, "G3006", fp.line, format!("`{word}` is a widget that takes no input and holds no value (no `behavior`, `state`, `state_builtin` or `keys` line, no `$value`) — such a widget is styled through its own body's nodes, not `for=`")),
                    None => self.error_in(fp.origin, "G3006", fp.line, format!("unknown kind `{word}` — `for=` names a built-in kind (`for=Button`) or a widget the file declares or `uses`")),
                },
                None => self.error_in(fp.origin, "G3006", fp.line, format!("`for=` names a kind (`for=Button`), not `{}`", spell(&fp.value))),
            }
        }
        for p in &props {
            if matches!(p.key.as_str(), "cols" | "areas" | "row_height") {
                self.error_in(p.origin, "G1002", p.line, format!("`{}=` is grid structure and can't come from a style — write it on the Grid line", p.key));
            }
            // Where a cell sits is part of the grid's shape: the grid
            // checks read it off the cell's own line, so a style cannot
            // carry it (a cell could end up outside the tracks, with no
            // room at all).
            if matches!(p.key.as_str(), "col_span" | "row_span" | "span" | "full_row") {
                self.error_in(p.origin, "G1002", p.line, format!("`{}=` says where a cell sits and can't come from a style — write it on the cell's line", p.key));
            }
        }
        self.size_pair_guard(&props, &[], None, None);
        // `slot.<name>.<prop>=` paths are checked HERE, at the
        // declaration (customization spec §3.4) — a wearer only ever receives writes
        // that already passed. A control's go to `slot_props` for its
        // slot node; a built-in's land back in `props` on the node word
        // its drawing reads.
        let has_paths = props.iter().any(|p| p.key.starts_with("slot."));
        let when_paths = n.children.iter().any(|c| matches!(c, AstItem::Node(k) if k.type_word == "when" && when_has_slot_path(k)));
        let mut slot_target: Option<SlotTarget> = None;
        if has_paths || when_paths {
            slot_target = match &for_target {
                None => {
                    self.error_in(n.origin, "G3002", n.line, format!("a slot path needs a widget's slots to check against — name the widget: `style {name} for=<Widget>, slot.…`"));
                    None
                }
                Some(t) => Some(self.slot_target_of(t)),
            };
        }
        let mut slot_props: Vec<(String, AstProp)> = Vec::new();
        if has_paths {
            let mut kept: Vec<AstProp> = Vec::new();
            for p in std::mem::take(&mut props) {
                if !p.key.starts_with("slot.") {
                    kept.push(p);
                } else if let Some(t) = &slot_target && let Some((slot, ap)) = self.slot_path(&p, t, false) {
                    if slot.is_empty() {
                        kept.push(ap);
                    } else {
                        slot_props.push((slot, ap));
                    }
                }
            }
            props = kept;
        }
        let mut def = StyleDef { props, for_target, starts_from: n.styles.clone(), slot_props, line: n.line, ..Default::default() };
        for item in &n.children {
            match item {
                AstItem::Node(c) if c.type_word == "when" => def.whens.push(c.clone()),
                AstItem::Node(c) if c.type_word == "transition" => def.transitions.push(c.clone()),
                AstItem::Node(c) => self.error_in(c.origin, "G0026", c.line, format!("a style block holds `when` and `transition` lines, not `{}`", c.type_word)),
                AstItem::Assign { key, line, .. } => self.error("G0026", *line, format!("a style block holds `when` and `transition` lines, not `{key} =`")),
            }
        }
        if when_paths {
            for w in &mut def.whens {
                self.rewrite_slot_when(w, slot_target.as_ref());
            }
        }
        // GP40 step 2 (2026-09-02): a `for=` style's `when` states check
        // at the DECLARATION — a typo'd contract state would otherwise
        // wait silently forever on every wearer. Checked in `finish`,
        // where the view's arrangement words exist.
        if let Some(t) = &def.for_target {
            for w in &def.whens {
                for word in when_words(w) {
                    self.pending_style_states.push((name.to_string(), t.clone(), word.to_string(), w.line, w.origin));
                }
            }
        }
        def
    }

    /// The contract behind a `for=` word: a built-in kind, or a declared
    /// control's slot list.
    fn slot_target_of(&self, word: &str) -> SlotTarget {
        match Kind::from_word(word) {
            Some(k) => SlotTarget::Builtin(k, word.to_string()),
            None => {
                let slots = self.widgets.get(word).map(|d| slot_contract(&d.body, &self.widgets)).unwrap_or_default();
                SlotTarget::Widget(word.to_string(), slots)
            }
        }
    }

    /// Checks one `slot.<name>.<prop>=` path against a contract and says
    /// where it lands.
    ///
    /// Needed because the region behind a path is invisible from the
    /// writing line — unknown slots, driven words, and content words
    /// must refuse at the declaration, never die inside the control.
    ///
    /// Returns (slot to deliver to, rewritten prop); an empty slot name
    /// means the prop lands on the control node itself (a built-in reads
    /// its part looks from its own words). None = refused, the error
    /// already points at the writing line.
    fn slot_path(&mut self, p: &AstProp, target: &SlotTarget, in_when: bool) -> Option<(String, AstProp)> {
        let rest = p.key.strip_prefix("slot.").unwrap_or(&p.key);
        let Some((slot_name, prop_word)) = rest.split_once('.') else {
            self.error_in(p.origin, "G3002", p.line, "a slot path is `slot.<name>.<prop>=` — one region, one word");
            return None;
        };
        let auto: &str = match target {
            SlotTarget::Builtin(k, w) => {
                let Some(names) = builtin_slots(*k) else {
                    self.error_in(p.origin, "G3002", p.line, format!("a {w} has no slots to restyle — its states still check"));
                    return None;
                };
                if !names.contains(&slot_name) {
                    self.error_in(p.origin, "G3002", p.line, format!("{w} has no slot '{slot_name}' — slots: {}", names.join(", ")));
                    return None;
                }
                ""
            }
            SlotTarget::Widget(w, slots) => match slots.iter().find(|(n, _)| n == slot_name) {
                None => {
                    let names: Vec<&str> = slots.iter().map(|(n, _)| n.as_str()).collect();
                    self.error_in(p.origin, "G3002", p.line, format!("{w} has no slot '{slot_name}' — slots: {}", names.join(", ")));
                    return None;
                }
                Some((_, auto)) => auto.as_str(),
            },
        };
        // The driven word has ONE writer — the slot's `automatic=`
        // config (the shipped G3002).
        let driven: &[&str] = match auto {
            "length" => &["width", "size"],
            "position" => &["halign"],
            "presence" => &["visibility"],
            "arc" | "angle" => &["from", "sweep"],
            _ => &[],
        };
        if driven.contains(&prop_word) {
            self.error_in(p.origin, "G3002", p.line, format!("slot '{slot_name}' moves by itself — `{prop_word}=` is the driver's to write"));
            return None;
        }
        // Restyling content IS filling (customization spec §3.4): the region keeps box
        // words; a content word means bring your own node.
        let content_node = match prop_word {
            "text" | "font_size" | "font_color" | "font" | "wrap" | "clip_text" | "text_halign" | "text_valign" => Some("Label"),
            "source" | "fit" => Some("Image"),
            _ => None,
        };
        if let Some(kw) = content_node {
            self.error_in(p.origin, "G3002", p.line, format!("`{prop_word}` styles the slot's content, not the region — fill it: `slot {slot_name} {{ {kw} {prop_word}=… }}`"));
            return None;
        }
        let motion = matches!(prop_word, "scale" | "scale.x" | "scale.y" | "translate.x" | "translate.y" | "rotate");
        if motion && !in_when {
            self.error_in(p.origin, "G3002", p.line, format!("motion is `when` response vocabulary — a base look declares no transform (`when held slot.{slot_name}.{prop_word}=…`)"));
            return None;
        }
        if in_when && !motion && !matches!(prop_word, "opacity" | "background" | "border_color") {
            self.error_in(p.origin, "G3002", p.line, format!("a `when` response on a slot moves and tints (`scale`, `translate.x/.y`, `rotate`, `opacity`, `background`, `border_color`) — `{prop_word}=` is the region's base look; write it on the style line: `slot.{slot_name}.{prop_word}=`"));
            return None;
        }
        let (out_slot, out_key) = match target {
            SlotTarget::Builtin(k, w) => match builtin_slot_prop(*k, slot_name, prop_word) {
                Some(mapped) => (String::new(), mapped.to_string()),
                None => {
                    self.error_in(p.origin, "G3002", p.line, format!("the built-in {w}'s '{slot_name}' doesn't take `{prop_word}=` yet — restylable today: track.background, track.corner_radius, fill.background"));
                    return None;
                }
            },
            SlotTarget::Widget(..) => (slot_name.to_string(), prop_word.to_string()),
        };
        let mut value = p.value.clone();
        if out_key == "size" && let AstValue::Num { value: v, .. } = &value {
            // `slot.thumb.size=8` — a bare number is a square (customization spec §3.4).
            value = AstValue::Size { w: Some(*v), h: Some(*v) };
        }
        Some((out_slot, AstProp { key: out_key, value, line: p.line, origin: p.origin }))
    }

    /// Rewrites a `when` block's `slot.<name>.<prop>` responses onto
    /// their real addresses: a control's slot becomes a descendant
    /// response (`<slot>.<prop>`, resolved to the wearer's node), a
    /// built-in's becomes the node word its drawing reads. A refused
    /// path is removed here — its error already points at the line.
    /// `target` None = no contract stood (that error was raised once);
    /// the paths are dropped without a second message.
    fn rewrite_slot_when(&mut self, w: &mut AstNode, target: Option<&SlotTarget>) {
        let rewrite = |me: &mut Self, key: String, value: AstValue, line: u32| -> Option<(String, AstValue)> {
            let t = target?;
            let (slot, ap) = me.slot_path(&AstProp { key, value, line, origin: crate::ast::ORIGIN_UNSET }, t, true)?;
            let key = if slot.is_empty() { ap.key } else { format!("{slot}.{}", ap.key) };
            Some((key, ap.value))
        };
        let mut kept: Vec<AstProp> = Vec::new();
        for p in std::mem::take(&mut w.props) {
            if !p.key.starts_with("slot.") {
                kept.push(p);
            } else if let Some((key, value)) = rewrite(self, p.key.clone(), p.value.clone(), p.line) {
                kept.push(AstProp { key, value, line: p.line, origin: p.origin });
            }
        }
        w.props = kept;
        let mut kids: Vec<AstItem> = Vec::new();
        for item in std::mem::take(&mut w.children) {
            match item {
                AstItem::Assign { key, dollar: false, value, line } if key.starts_with("slot.") => {
                    if let Some((key, value)) = rewrite(self, key, value, line) {
                        kids.push(AstItem::Assign { key, dollar: false, value, line });
                    }
                }
                other => kids.push(other),
            }
        }
        w.children = kids;
    }

    /// The style `name` resolves to here: the innermost widget scope
    /// first, then the page's (GP32, the shipped shadowing order).
    fn find_style(&self, name: &str) -> Option<&StyleDef> {
        self.style_scopes.iter().rev().find_map(|s| s.get(name)).or_else(|| self.styles.get(name))
    }

    /// A style with all it starts from folded in (`style Warn .Base`): the
    /// props and whens of those first, its own after (later wins on lookup).
    /// Judged here, where the style is worn: a name that is no style, one that
    /// comes back to itself, and a `for=` mismatch all refuse.
    fn resolve_style(&mut self, name: &str, line: u32) -> Option<StyleDef> {
        let Some(own) = self.find_style(name).cloned() else {
            self.error("G5002", line, self.unknown_style(name));
            return None;
        };
        if own.starts_from.is_empty() {
            return Some(own);
        }
        let named_by = |style: &String| self.find_style(style).map(|def| def.starts_from.clone()).unwrap_or_default();
        let order: Vec<String> = match nearest_first(&name.to_string(), &named_by) {
            Ok(order) => order,
            Err(chain) => {
                self.error("G3006", own.line, format!("style `{}` starts from itself: {}", chain[chain.len() - 1], chain.join(" → ")));
                return None;
            }
        };
        let mut merged = StyleDef { for_target: own.for_target.clone(), line: own.line, ..Default::default() };
        // The farthest one first: a nearer one's word comes after, and wins.
        for other in order.iter().rev() {
            let Some(def) = self.find_style(other).cloned() else {
                let at: u32 = order.iter().filter_map(|style| self.find_style(style)).find(|def| def.starts_from.contains(other)).map_or(own.line, |def| def.line);
                self.error("G5002", at, self.unknown_style(other));
                return None;
            };
            match (&own.for_target, &def.for_target) {
                (None, Some(t)) => {
                    self.error("G3006", own.line, format!("plain style `{name}` starts from `{other}`, which is `for={t}` — it takes words it can't check; give `{name}` the same `for=`"));
                    return None;
                }
                (Some(a), Some(b)) if a != b => {
                    self.error("G3006", own.line, format!("`{name}` is for {a} but starts from `{other}`, which is for {b} — another kind's words"));
                    return None;
                }
                _ => {}
            }
            merged.props.extend(def.props);
            merged.slot_props.extend(def.slot_props);
            merged.whens.extend(def.whens);
            merged.transitions.extend(def.transitions);
        }
        Some(merged)
    }

    /// What the build says of a `.name` that no style has, with the nearest
    /// name there is.
    fn unknown_style(&self, name: &str) -> String {
        let mut pool: Vec<String> = self.styles.keys().cloned().collect();
        for s in &self.style_scopes {
            pool.extend(s.keys().cloned());
        }
        let hint = suggest(name, &pool);
        let tail = if hint.is_empty() { String::new() } else { format!(" — {hint}") };
        format!("unknown style `.{name}`{tail}")
    }

    // ----- grid structure (E8/GPAR99) ---------------------------------

    /// One `cols=` / row-height track: an epx number, `hug`, or `fill(n)`.
    /// A `$ref` passes as `Unset` — layout resolves it.
    fn track_spec(&mut self, v: &AstValue, line: u32, key: &str) -> Option<Len> {
        match v {
            AstValue::Num { value, .. } => Some(Len::Exact(Epx(*value))),
            AstValue::Ident { word, .. } if word.eq_ignore_ascii_case("hug") => Some(Len::Hug(1.0)),
            AstValue::Ident { word, .. } if word.eq_ignore_ascii_case("fill") => Some(Len::Fill(1.0)),
            AstValue::Ident { word, .. } if word.eq_ignore_ascii_case("auto") => {
                self.error("G1002", line, format!("`auto` is WPF's word — gogo tracks say `hug` (content-sized); {key} takes epx numbers, `hug`, or `fill(n)`"));
                None
            }
            AstValue::Ident { word, .. } => {
                self.error("G1002", line, format!("`{word}` is not a track size — {key} entries are epx numbers, `hug` (content) or `fill(n)` (weighted leftover)"));
                None
            }
            AstValue::Call { name, .. } if name == "hug" => {
                self.error("G1002", line, "`hug` takes no arguments — shared size groups (`hug(name)`) are a future extension; plain `hug` for now");
                None
            }
            AstValue::Call { name, args } if name == "fill" => match args.as_slice() {
                [AstValue::Num { value, .. }] if *value > 0.0 => Some(Len::Fill(*value)),
                [AstValue::Num { .. }] => {
                    self.error("G1002", line, "a `fill(…)` weight must be > 0 — use `hug` to opt out of the leftover space");
                    None
                }
                _ => {
                    self.error("G1002", line, "`fill(…)` takes one bare number — the weight; fill tracks split the leftover space by weight (`fill(2)`)");
                    None
                }
            },
            AstValue::Call { name, .. } => {
                self.error("G1002", line, format!("`{name}(…)` is not a track size — {key} entries are epx numbers, `hug` or `fill(n)`"));
                None
            }
            AstValue::Ref { .. } => Some(Len::Unset),
            _ => {
                self.error("G1002", line, format!("{key} can't take `{}` — track sizes are epx numbers, `hug`, or `fill(n)`", spell(v)));
                None
            }
        }
    }

    /// A Grid's lattice at load: `cols=` validated, then the row form
    /// walked or the areas form expanded (the shipped resolver's
    /// `_apply_grid_children`). Needed because an unchecked
    /// lattice lays out silently wrong — a three-cell row over two
    /// tracks clips, an `areas=` typo is an empty grid.
    ///
    /// Returns the replacement node when `areas=` expanded into rows.
    fn grid_structure(&mut self, n: &AstNode) -> Option<AstNode> {
        let Some(cols_prop) = n.props.iter().find(|p| p.key == "cols").cloned() else {
            self.error_in(n.origin, "G1002", n.line, "Grid needs `cols=` — the track signature every row is checked against (`Grid cols=[hug, fill] { row { … } }`)");
            return None;
        };
        let AstValue::List(entries) = &cols_prop.value else {
            self.error_in(cols_prop.origin, "G1002", cols_prop.line, "`cols=` takes a track list — epx numbers, `hug` (content) or `fill(n)` (weighted leftover): `cols=[80, hug, fill(2)]`");
            return None;
        };
        if entries.is_empty() {
            self.error_in(cols_prop.origin, "G1002", cols_prop.line, "`cols=` declares no tracks — at least one: `cols=[fill]`");
            return None;
        }
        let mut col_specs: Vec<Len> = Vec::new();
        for e in entries.clone() {
            col_specs.push(self.track_spec(&e, cols_prop.line, "cols=")?);
        }
        let cols = col_specs.len();
        let mut row_specs: Vec<Len> = Vec::new();
        let replaced = if n.props.iter().any(|p| p.key == "areas") {
            if let Some(rh) = n.props.iter().find(|p| p.key == "row_height") {
                self.error_in(rh.origin, "G1003", rh.line, "areas rows carry their own heights — `row_height=` sizes nothing here; put the height on each row: `areas=[\"header : 56\", \"main : fill\"]`");
                return None;
            }
            self.grid_areas(n, cols, &mut row_specs)
        } else {
            self.grid_rows(n, cols, &mut row_specs);
            None
        };
        // The D89 dead-space lint: a grid told to FILL an axis where no
        // track takes the leftover parks dead space after the last
        // row/column.
        let clean = !crate::diag::has_errors(&self.diags);
        let says_fill = |key: &str| n.props.iter().any(|p| p.key == key && matches!(&p.value, AstValue::Ident { word, .. } if word.eq_ignore_ascii_case("fill")));
        if clean && says_fill("height") && !row_specs.iter().any(|l| matches!(l, Len::Fill(_))) {
            self.warning_in(n.origin, "G1010", n.line, "`height=fill` but no row takes the leftover — the space under the last row is dead; give one row `: fill` / `row height=fill { }`, or size the grid `height=hug`");
        }
        if clean && says_fill("width") && !col_specs.iter().any(|l| matches!(l, Len::Fill(_))) {
            self.warning_in(n.origin, "G1010", n.line, "`width=fill` but no column takes the leftover — the space right of the last column is dead; make one `cols=` track `fill`, or size the grid `width=hug`");
        }
        replaced
    }

    /// The row form: each `row { }` walks left to right against the
    /// `cols=` signature; `skip` covers one track, and a track covered by
    /// a `row_span` from above must be spelled `skip`.
    fn grid_rows(&mut self, n: &AstNode, cols: usize, row_specs: &mut Vec<Len>) {
        let default_h: Option<Len> = match n.props.iter().find(|p| p.key == "row_height").cloned() {
            Some(p) => self.track_spec(&p.value, p.line, "row_height="),
            None => None,
        };
        let mut shadows: std::collections::HashSet<(usize, usize)> = std::collections::HashSet::new();
        let mut pending: Vec<(u32, usize, usize)> = Vec::new();
        let mut r = 0usize;
        for item in &n.children {
            let AstItem::Node(c) = item else { continue };
            match c.type_word.as_str() {
                // `skip`/`gap` here get their own fences on the child walk.
                "when" | "transition" | "theme" | "skip" | "gap" => continue,
                "slot" => {
                    self.error_in(c.origin, "G1002", c.line, "a slot can't sit directly in a Grid — put the slot inside a container cell");
                    continue;
                }
                "row" => {}
                _ => {
                    let hint = if c.type_word == "Row" { " (`Row` — the stack — can be a CELL inside one; a Grid's direct children are lowercase `row { }` blocks)" } else { "" };
                    self.error_in(c.origin, "G1002", c.line, format!("a Grid places by structure — `{}` isn't in a row; wrap this cell in a `row {{ }}` block{hint}", c.type_word));
                    continue;
                }
            }
            if let Some(name) = &c.name {
                self.error_in(c.origin, "G1002", c.line, format!("rows aren't nodes — no names (got `{name}`); name the cells instead"));
            }
            if !c.styles.is_empty() || !c.args.is_empty() || !c.flags.is_empty() {
                self.error_in(c.origin, "G1002", c.line, "rows carry only `height=` — they aren't drawable nodes");
            }
            let mut row_h: Option<Len> = None;
            for p in c.props.clone() {
                if p.key == "height" {
                    row_h = self.track_spec(&p.value, p.line, "row height=");
                } else {
                    self.error_in(p.origin, "G1002", p.line, format!("rows carry only `height=` — they aren't drawable nodes (got `{}=`)", p.key));
                }
            }
            row_specs.push(row_h.or(default_h).unwrap_or(Len::Unset));
            let mut at = 0usize;
            for cc in &c.children {
                let AstItem::Node(cell) = cc else { continue };
                match cell.type_word.as_str() {
                    "when" | "transition" => {
                        self.error_in(cell.origin, "G1002", cell.line, "a `when` sits on a cell, not between cells");
                        continue;
                    }
                    "theme" => continue,
                    "row" => {
                        self.error_in(cell.origin, "G1002", cell.line, "rows don't nest — a row holds cells");
                        continue;
                    }
                    "skip" => {
                        if cell.name.is_some() || !cell.args.is_empty() || !cell.props.is_empty() || !cell.children.is_empty() {
                            self.error_in(cell.origin, "G1002", cell.line, "`skip` takes nothing — one bare `skip` per empty track");
                        }
                        at += 1;
                        continue;
                    }
                    _ => {}
                }
                let cspan = cell.props.iter().find(|p| p.key == "col_span").and_then(|p| p.value.as_num()).unwrap_or(1.0).max(1.0) as usize;
                let rspan = cell.props.iter().find(|p| p.key == "row_span").and_then(|p| p.value.as_num()).unwrap_or(1.0).max(1.0) as usize;
                self.cell_weight_check(cell);
                for k in at..at + cspan {
                    if shadows.contains(&(r, k)) {
                        self.error_in(cell.origin, "G1002", cell.line, format!("track {} is covered by a `row_span` from the row above — write `skip` here", k + 1));
                    }
                }
                if rspan > 1 {
                    for rr in r + 1..r + rspan {
                        for k in at..at + cspan {
                            shadows.insert((rr, k));
                        }
                    }
                    pending.push((cell.line, r, rspan));
                }
                at += cspan;
            }
            if at > cols {
                self.error_in(c.origin, "G1002", c.line, format!("row {} covers {at} tracks; cols= declares {cols}", r + 1));
            }
            r += 1;
        }
        // A row_span must land inside the grid — WPF silently clamps these.
        for (line, row, rs) in pending {
            if row + rs > r {
                self.error("G1002", line, format!("row_span={rs} reaches past the last row ({r} declared)"));
            }
        }
    }

    /// `width=fill(2)` on a grid cell: the weight is inert — a cell fills
    /// its cell; weights belong on `cols=` tracks and row heights.
    fn cell_weight_check(&mut self, cell: &AstNode) {
        for p in &cell.props {
            if (p.key == "width" || p.key == "height") && let AstValue::Call { name, args } = &p.value && name == "fill" && !matches!(args.as_slice(), [AstValue::Num { value, .. }] if *value == 1.0) {
                self.error_in(p.origin, "G1002", p.line, "a `fill(n)` weight is inert on a grid cell — a cell fills its cell; weights belong on `cols=` tracks and row heights");
            }
        }
    }

    /// The areas form (CSS grid-template-areas): the strings are the
    /// layout picture, children bind by NAME, `.` marks holes, `: height`
    /// rides each row. Expanded here into the same `row { }` structure
    /// the row form builds, so layout walks one lattice.
    ///
    /// Every error points at the `areas=` line — values carry no own
    /// line here (Godot additionally pins the row string's line+column).
    fn grid_areas(&mut self, n: &AstNode, cols: usize, row_specs: &mut Vec<Len>) -> Option<AstNode> {
        struct AreaRect {
            name: String,
            r0: usize,
            c0: usize,
            r1: usize,
            c1: usize,
            count: usize,
            /// The row that STARTED this area — where the
    /// not-a-rectangle error points (GPAR99, the shipped caret).
    line: u32,
}
        let ap = n.props.iter().find(|p| p.key == "areas").cloned().expect("areas prop");
        // (row text, the line its errors point at): the string's own
        // line; a row after an escaped `\n` falls back to the `areas=`
        // line — offset math can't cross the two-chars-per-`\n` seam
        // (GPAR99, the shipped rule).
        let mut raw_rows: Vec<(String, u32)> = Vec::new();
        fn push_text(raw: &mut Vec<(String, u32)>, text: &str, line: u32, fallback: u32) {
            for (i, piece) in text.split('\n').enumerate() {
                let stripped = piece.replace('\t', " ").trim().to_string();
                if !stripped.is_empty() {
                    raw.push((stripped, if i == 0 { line } else { fallback }));
                }
            }
        }
        match &ap.value {
            AstValue::List(items) => {
                for it in items {
                    match it {
                        AstValue::Str { text, key: None, line } => push_text(&mut raw_rows, text, *line, ap.line),
                        AstValue::Str { key: Some(k), .. } => {
                            self.error_in(ap.origin, "G1003", ap.line, format!("areas rows don't translate — no /{k} here"));
                            return None;
                        }
                        other => {
                            self.error_in(ap.origin, "G1003", ap.line, format!("`areas=` rows are strings — got `{}`; `areas=[\"header header : 60\", \"nav body : fill\"]`", spell(other)));
                            return None;
                        }
                    }
                }
            }
            AstValue::Str { text, key: None, line } => push_text(&mut raw_rows, text, *line, ap.line),
            _ => {
                self.error_in(ap.origin, "G1003", ap.line, "`areas=` takes the row strings, one per grid row: `areas=[\"header header : 60\", \"nav body : fill\"]`");
                return None;
            }
        }
        let mut rects: Vec<AreaRect> = Vec::new();
        let mut nrows = 0usize;
        for (line, rline) in &raw_rows {
            let r = nrows;
            let rline = *rline;
            // D89 (user call): every areas row states its height — a
            // silent `hug` default made dead space hard to diagnose.
            let Some(colon) = line.find(':') else {
                self.error("G1003", rline, format!("areas row {} has no height — end the row with `: <height>` (epx, `hug` or `fill`): `\"sidebar main : fill\"`", r + 1));
                return None;
            };
            if line[colon + 1..].contains(':') {
                self.error("G1003", rline, "one `:` per areas line — the names, then the row height");
                return None;
            }
            let htok = line[colon + 1..].trim();
            if htok.is_empty() {
                self.error("G1003", rline, "missing row height after `:` in areas");
                return None;
            }
            let h = self.area_height(htok, rline)?;
            let toks: Vec<&str> = line[..colon].split_whitespace().collect();
            if toks.len() != cols {
                self.error("G1003", rline, format!("areas line {} names {} tracks; cols= declares {cols} — every line spells one name (or `.` for a hole) per column", r + 1, toks.len()));
                return None;
            }
            for (c, t) in toks.iter().enumerate() {
                if *t == "." {
                    continue;
                }
                if !is_area_name(t) {
                    self.error("G1003", rline, format!("`{t}` is not an area name — area names are plain idents; `.` marks an empty region"));
                    return None;
                }
                match rects.iter_mut().find(|a| a.name == *t) {
                    Some(a) => {
                        a.r1 = a.r1.max(r);
                        a.c0 = a.c0.min(c);
                        a.c1 = a.c1.max(c);
                        a.count += 1;
                    }
                    None => rects.push(AreaRect { name: t.to_string(), r0: r, c0: c, r1: r, c1: c, count: 1, line: rline }),
                }
            }
            row_specs.push(h);
            nrows += 1;
        }
        if nrows == 0 {
            self.error_in(ap.origin, "G1003", ap.line, "`areas=` declares no rows");
            return None;
        }
        for a in &rects {
            if (a.r1 - a.r0 + 1) * (a.c1 - a.c0 + 1) != a.count {
                self.error("G1003", a.line, format!("area `{}` isn't a rectangle — an area is one contiguous rectangle of its name; a split shape needs two names", a.name));
                return None;
            }
        }
        let mut kept: Vec<AstItem> = Vec::new();
        let mut cells: Vec<(String, AstNode)> = Vec::new();
        for item in &n.children {
            let AstItem::Node(c) = item else {
                kept.push(item.clone());
                continue;
            };
            match c.type_word.as_str() {
                "when" | "transition" | "theme" => {
                    kept.push(item.clone());
                    continue;
                }
                "row" => {
                    self.error_in(c.origin, "G1003", c.line, "this Grid places by areas= — row blocks are the other form (one Grid uses one placement form)");
                    return None;
                }
                "skip" => {
                    self.error_in(c.origin, "G1003", c.line, "`skip` belongs to row blocks — areas mark holes with `.`");
                    return None;
                }
                "slot" => {
                    self.error_in(c.origin, "G1003", c.line, "a slot can't sit directly in a Grid — put the slot inside a container cell");
                    return None;
                }
                _ => {}
            }
            let Some(name) = c.name.clone() else {
                self.error_in(c.origin, "G1003", c.line, format!("children of an areas Grid bind by name — this one has none; areas here: {}", rects.iter().map(|a| a.name.as_str()).collect::<Vec<_>>().join(", ")));
                return None;
            };
            if !rects.iter().any(|a| a.name == name) {
                self.error_in(c.origin, "G1003", c.line, format!("no area named `{name}`"));
                return None;
            }
            if cells.iter().any(|(nm, _)| *nm == name) {
                self.error_in(c.origin, "G1003", c.line, format!("area `{name}` is already bound"));
                return None;
            }
            self.cell_weight_check(c);
            cells.push((name, c.clone()));
        }
        for a in &rects {
            if !cells.iter().any(|(nm, _)| *nm == a.name) {
                self.warning_in(n.origin, "G1003", n.line, format!("area `{}` has no child bound to it — a child named `{}` fills the area", a.name, a.name));
            }
        }
        let mut new_children = kept;
        for (r, spec) in row_specs.iter().enumerate().take(nrows) {
            let mut row = AstNode { type_word: "row".to_string(), line: n.line, ..Default::default() };
            match *spec {
                Len::Exact(v) => row.props.push(AstProp { key: "height".to_string(), value: AstValue::Num { value: v.0, unit: String::new() }, line: n.line, origin: n.origin }),
                Len::Fill(1.0) => row.props.push(AstProp { key: "height".to_string(), value: AstValue::Ident { word: "fill".to_string(), opacity: None, pos: None }, line: n.line, origin: n.origin }),
                Len::Fill(w) => row.props.push(AstProp { key: "height".to_string(), value: AstValue::Call { name: "fill".to_string(), args: vec![AstValue::Num { value: w, unit: String::new() }] }, line: n.line, origin: n.origin }),
                _ => {}
            }
            let mut c = 0usize;
            while c < cols {
                if let Some(a) = rects.iter().find(|a| a.r0 == r && a.c0 == c) {
                    if let Some((_, cell)) = cells.iter().find(|(nm, _)| *nm == a.name) {
                        let mut cell = cell.clone();
                        let cspan = a.c1 - a.c0 + 1;
                        let rspan = a.r1 - a.r0 + 1;
                        if cspan > 1 {
                            cell.props.push(AstProp { key: "col_span".to_string(), value: AstValue::Num { value: cspan as f32, unit: String::new() }, line: cell.line, origin: cell.origin });
                        }
                        if rspan > 1 {
                            cell.props.push(AstProp { key: "row_span".to_string(), value: AstValue::Num { value: rspan as f32, unit: String::new() }, line: cell.line, origin: cell.origin });
                        }
                        row.children.push(AstItem::Node(cell));
                    } else {
                        // An unbound area: `skip`s hold its tracks.
                        for _ in a.c0..=a.c1 {
                            row.children.push(AstItem::Node(AstNode { type_word: "skip".to_string(), line: n.line, ..Default::default() }));
                        }
                    }
                    c = a.c1 + 1;
                } else {
                    // A hole, or a track covered by a rect from an
                    // earlier row.
                    row.children.push(AstItem::Node(AstNode { type_word: "skip".to_string(), line: n.line, ..Default::default() }));
                    c += 1;
                }
            }
            new_children.push(AstItem::Node(row));
        }
        let mut out = n.clone();
        out.props.retain(|p| p.key != "areas");
        out.children = new_children;
        Some(out)
    }

    /// A height token from an areas row (`: 30`, `: hug`, `: fill(2)`).
    /// It lives inside a string, so `$refs` can't reach it — theme-driven
    /// heights use the row form.
    fn area_height(&mut self, tok: &str, line: u32) -> Option<Len> {
        if let Ok(v) = tok.parse::<f32>() {
            return Some(Len::Exact(Epx(v)));
        }
        if let Some(inner) = tok.strip_prefix("fill(").and_then(|s| s.strip_suffix(')')) {
            let Ok(w) = inner.trim().parse::<f32>() else {
                self.error("G1003", line, format!("`fill(…)` in areas takes one bare number, got `{inner}`"));
                return None;
            };
            return self.track_spec(&AstValue::Call { name: "fill".to_string(), args: vec![AstValue::Num { value: w, unit: String::new() }] }, line, "areas");
        }
        match tok.to_ascii_lowercase().as_str() {
            "hug" => Some(Len::Hug(1.0)),
            "fill" => Some(Len::Fill(1.0)),
            "auto" => {
                self.error("G1003", line, "`auto` is WPF's word — areas heights say `hug` (content-sized)");
                None
            }
            _ => {
                self.error("G1003", line, format!("`{tok}` is not a row height — areas heights are epx numbers, `hug`, or `fill(n)`; $refs need the row form"));
                None
            }
        }
    }

    /// The Tiles lattice at load: `cols=` is a whole column count and
    /// every `span=` fits it. Needed because without it a
    /// missing `cols=` is one silent column and an overlong span clamps
    /// quietly.
    fn tiles_structure(&mut self, n: &AstNode) {
        let cols: Option<usize> = match n.props.iter().find(|p| p.key == "cols") {
            None => {
                self.error_in(n.origin, "G1002", n.line, "Tiles needs `cols=` — the column count every `span=` is checked against (`Tiles cols=3 { … }`)");
                None
            }
            Some(p) => match &p.value {
                AstValue::Num { value, .. } if *value >= 1.0 && value.fract() == 0.0 => Some(*value as usize),
                AstValue::Ref { .. } => None,
                AstValue::List(_) => {
                    self.error_in(p.origin, "G1002", p.line, "Tiles `cols=` is one whole number of columns — track lists belong to Grid");
                    None
                }
                other => {
                    self.error_in(p.origin, "G1002", p.line, format!("Tiles `cols=` is a whole number of columns, at least 1 — got `{}`", spell(other)));
                    None
                }
            },
        };
        for item in &n.children {
            let AstItem::Node(c) = item else { continue };
            if matches!(c.type_word.as_str(), "when" | "transition" | "theme") {
                continue;
            }
            let span = c.props.iter().find(|p| p.key == "span").cloned();
            if let Some(fp) = c.props.iter().find(|p| p.key == "full_row").cloned() {
                if !matches!(fp.value, AstValue::Bool(_) | AstValue::Ref { .. }) {
                    self.error_in(fp.origin, "G1002", fp.line, format!("`full_row=` is true or false — got `{}`", spell(&fp.value)));
                }
                if span.is_some() && matches!(fp.value, AstValue::Bool(true)) {
                    self.error_in(fp.origin, "G1002", fp.line, "`full_row=true` takes the whole row — `span=` says nothing beside it");
                }
            }
            if let Some(sp) = span && let Some(s) = sp.value.as_num() {
                if s < 1.0 || s.fract() != 0.0 {
                    self.error_in(sp.origin, "G1002", sp.line, format!("`span=` is a whole number of columns, at least 1 — got `{}`", spell(&sp.value)));
                } else if let Some(cols) = cols && s as usize > cols {
                    self.error_in(sp.origin, "G1002", sp.line, format!("`span={}` exceeds the lattice — this Tiles has cols={cols}", s as usize));
                }
            }
        }
    }

    fn widget(&mut self, n: &AstNode) {
        // One word for a widget: what it can do is said by its own lines.
        // Compiled on as a widget, so the file's other errors still show.
        if n.type_word == "control" {
            let shown: &str = n.name.as_deref().unwrap_or("Name");
            self.error_in(n.origin, "G5006", n.line, format!("`control` is gone — write `widget {shown}`; a widget takes input by its own lines (`behavior`, `state`, `state_builtin`, `keys`)"));
        }
        let Some(name) = n.name.clone() else {
            // `any`, `base`, `true` and `false` are values wherever they
            // stand and `signals` is a flag, so the parser never reads one
            // of them as the name.
            let word: Option<&str> = n.args.first().and_then(AstValue::as_ident).or(n.flags.first().map(String::as_str));
            match word.filter(|w| crate::parser::KEYWORDS.contains(w)) {
                Some(w) => self.error_in(n.origin, "G5001", n.line, format!("`{w}` is a gogo keyword — a {} needs a name of its own (`{} Card {{ … }}`)", n.type_word, n.type_word)),
                None => self.error_in(n.origin, "G0027", n.line, format!("`{}` needs a name", n.type_word)),
            }
            return;
        };
        // A widget wearing a built-in word's name is dead: the built-in
        // is matched first, so the widget could never be instantiated.
        if Kind::from_word(&name).is_some() {
            self.error_in(n.origin, "G5001", n.line, format!("widget name `{name}` shadows a built-in — pick another name"));
            return;
        }
        // A keyword as the name is read as the keyword wherever an
        // instance would be written (`state w` is a control's state list,
        // `each w` an anim step).
        if crate::parser::KEYWORDS.contains(&name.as_str()) {
            self.error_in(n.origin, "G5001", n.line, format!("`{name}` is a gogo keyword — a {} needs a name of its own (`{} Card {{ … }}`)", n.type_word, n.type_word));
            return;
        }
        // The `widget` line declares a name and its `$params`; it is not a
        // node, so nothing on it can wear a style. A style written here
        // was dropped without a word.
        if let Some(style) = n.styles.first() {
            self.error_in(n.origin, "G3006", n.line, format!("`.{style}` on the `{} {name}` line is worn by nothing — the line declares a name, it is not a node; put `.{style}` on the first node of the body (every instance wears it) or on an instance line (that one does)", n.type_word));
        }
        // A widget body is a FRAGMENT (GPAR97): `View` is the screen
        // root, so a body wearing it could never sit anywhere.
        if let Some(AstItem::Node(b)) = n.children.iter().find(|i| matches!(i, AstItem::Node(b) if b.type_word == "View")) {
            self.error_in(b.origin, "G7012", b.line, "a widget body is a fragment — `View` is the screen root; use `Layers` (free placement) or `Panel` (a styled box)");
        }
        // A widget's body holds its lines (`behavior`, `state`,
        // `state_builtin`, `keys`, `signal`, `code`, a default
        // `transition`) beside the root; they carry nothing for the
        // picture. `state_builtin` names must be built-ins.
        let mut keys_mask = 0u8;
        let mut behavior: Option<(AstNode, BehaviorSpec)> = None;
        let mut signals: Vec<SignalDecl> = Vec::new();
        let mut code: Option<String> = None;
        for b in n.children.iter().filter_map(|i| if let AstItem::Node(b) = i { Some(b) } else { None }) {
            match b.type_word.as_str() {
                // Everything the line that places the widget hears from
                // it, each with its value's type: the build writes the
                // widget's signal enum from it.
                "signal" => self.signal_line(b, &mut signals, "widget"),
                // The struct that drives each instance, by its full path:
                // the build writes the widget's routing to it.
                "code" => {
                    let Some(path) = b.name.as_deref() else {
                        self.error_in(b.origin, "G5011", b.line, "`code` names the widget's struct by its full path — `code crate::ui::code::Lamp`");
                        continue;
                    };
                    if !path.contains("::") {
                        self.error_in(b.origin, "G5011", b.line, format!("`code {path}`: the struct is named by its full path, as the crate reaches it — `code crate::ui::code::{path}`"));
                        continue;
                    }
                    if !b.args.is_empty() || !b.props.is_empty() || !b.children.is_empty() || !b.styles.is_empty() {
                        self.error_in(b.origin, "G5011", b.line, format!("`code {path}` takes the path alone"));
                    }
                    if code.is_some() {
                        self.error_in(b.origin, "G5011", b.line, "one `code` line per widget — a widget has one struct");
                        continue;
                    }
                    code = Some(path.to_string());
                }
                // The Godot addon's word: a script file was the control's
                // behavior there. Here the behavior is Rust the file names
                // by `behavior` — refused, never dropped (todo-bugs.md #4:
                // a dropped `script` line left the effect page's switch
                // deaf to taps).
                "script" => {
                    self.error_in(b.origin, "G0082", b.line, format!("`script` is the Godot addon's word — a widget names its input behavior here: `behavior <name> by $value in $min..$max` ({}); code-behind input is `on:pointer=` + `keys`", self.behavior_names()));
                }
                // GP52/GP53: `behavior <name> by $value in $min..$max,
                // step=$step, key_unit=5%` — the contract names the INPUT
                // BEHAVIOR that answers this control: gogo's `slider` and
                // `toggle`, or a behavior the host registered
                // (`CompileOptions::behaviors`).
                "behavior" => {
                    let Some(w) = b.name.as_deref() else {
                        self.error_in(b.origin, "G0082", b.line, "`behavior` names its behavior — `behavior slider by $value in $min..$max`");
                        continue;
                    };
                    let Some(spec) = self.behavior_spec(w) else {
                        self.error_in(b.origin, "G0082", b.line, format!("`behavior {w}` — no behavior by that name; the behaviors are {} (a host registers its own: `CompileOptions::behaviors` + `Input::register`; code-behind input is `on:pointer=` + `keys`)", self.behavior_names()));
                        continue;
                    };
                    if spec.slots.len() > BEHAVIOR_SLOTS {
                        self.error_in(b.origin, "G0082", b.line, format!("the `{w}` behavior reads {} slots — a behavior reads at most {}", spec.slots.len(), BEHAVIOR_SLOTS));
                        continue;
                    }
                    if behavior.is_some() {
                        self.error_in(b.origin, "G0082", b.line, "one `behavior` line per widget — a behavior is already declared");
                        continue;
                    }
                    behavior = Some((b.clone(), spec));
                }
                // GP26: `keys arrows, home_end` — the control CLAIMS key
                // groups for its code-behind, the built-ins' static-claim
                // law (a Slider owns its arrows) made declarable. A
                // claimed key reaches the instance root as a `Key` event
                // and never traverses.
                "keys" => {
                    let words: Vec<&str> = b.args.iter().filter_map(|a| a.as_ident()).collect();
                    if words.is_empty() {
                        self.error_in(b.origin, "G0077", b.line, "`keys` names its claim — `keys arrows, home_end, enter, space` (any subset)");
                    }
                    for word in words {
                        keys_mask |= match word {
                            "arrows" => KEYS_ARROWS,
                            "home_end" => KEYS_HOME_END,
                            "enter" => KEYS_ENTER,
                            "space" => KEYS_SPACE,
                            "tab" => {
                                self.error_in(b.origin, "G0077", b.line, "`keys tab` — Tab is the way OFF a widget (the router's law), never claimable");
                                0
                            }
                            _ => {
                                self.error_in(b.origin, "G0077", b.line, format!("`keys {word}`: the claimable groups are arrows, home_end, enter, space"));
                                0
                            }
                        };
                    }
                }
                "state_builtin" => {
                    for word in b.args.iter().filter_map(|a| a.as_ident()) {
                        match self.state_from_word(word, b.line, false) {
                            Some(State::Held | State::Hovered | State::Focused | State::FocusWithin | State::Selected | State::StateDisabled) | None => {}
                            Some(_) => self.error_in(b.origin, "G0077", b.line, format!("`state_builtin {word}`: the built-ins are held, hovered, focused, focus_within, selected, disabled")),
                        }
                    }
                }
                "state" => {
                    // `state` declares the control's OWN words — a
                    // built-in name here reads as claiming the engine's
                    // state (the addon's d9 check).
                    for word in b.args.iter().filter_map(|a| a.as_ident()) {
                        // The other-dialect spellings of a built-in, with
                        // the word that builds.
                        if word == "opened" {
                            self.error_in(b.origin, "G0077", b.line, "`state opened` — `opened` is a `TreeItem`'s own state (its row is open); name the widget's state another word (`open`, `shown`)");
                            continue;
                        }
                        if word == "leaf" {
                            self.error_in(b.origin, "G0077", b.line, "`state leaf` — `leaf` is a `TreeItem`'s own state (its row does not open); name the widget's state another word");
                            continue;
                        }
                        if word == "menu_opened" {
                            self.error_in(b.origin, "G0077", b.line, "`state menu_opened` — `menu_opened` is the state of a node whose `Menu` is open; name the widget's state another word");
                            continue;
                        }
                        let builtin: Option<&str> = match word {
                            "held" | "hovered" | "focused" | "focus_within" | "selected" | "disabled" => Some(word),
                            "pressed" => Some("held"),
                            "hover" => Some("hovered"),
                            "focus" => Some("focused"),
                            "checked" => Some("selected"),
                            _ => None,
                        };
                        match builtin {
                            Some(b_word) if b_word == word => self.error_in(b.origin, "G0077", b.line, format!("`state {word}` names a built-in — declare it `state_builtin {word}`; `state` declares the widget's own words")),
                            Some(b_word) => self.error_in(b.origin, "G0077", b.line, format!("`state {word}` — the built-in is spelled `{b_word}` and is declared `state_builtin {b_word}`; `state` declares the widget's own words")),
                            None => {}
                        }
                    }
                }
                _ => {}
            }
        }
        let bodies: Vec<&AstNode> = n.children.iter().filter_map(|i| if let AstItem::Node(b) = i { Some(b) } else { None }).filter(|b| !matches!(b.type_word.as_str(), "script" | "state" | "state_builtin" | "signal" | "keys" | "behavior" | "code" | "transition" | "when" | "anim" | "style" | "arrangement")).collect();
        if bodies.len() != 1 {
            self.error_in(n.origin, "G0028", n.line, format!("widget `{name}` needs exactly one root node in its body"));
            return;
        }
        // An instance's bare children are spliced in at the default slot;
        // with two of them the same children are built twice.
        if let [first, second, ..] = declared_slots(bodies[0], &self.widgets).1.as_slice() {
            let first: String = self.place(n.origin, *first);
            self.error_in(n.origin, "G5004", *second, format!("a second default `slot` in `{name}` — an instance's bare children go to ONE place, the default slot at {first}; give this one a name (`slot footer`)"));
        }
        let whens: Vec<AstNode> = n.children.iter().filter_map(|i| if let AstItem::Node(b) = i { Some(b) } else { None }).filter(|b| b.type_word == "when").cloned().collect();
        let anims: Vec<AstNode> = n.children.iter().filter_map(|i| if let AstItem::Node(b) = i { Some(b) } else { None }).filter(|b| b.type_word == "anim").cloned().collect();
        let transitions: Vec<AstNode> = n.children.iter().filter_map(|i| if let AstItem::Node(b) = i { Some(b) } else { None }).filter(|b| b.type_word == "transition").cloned().collect();
        // Scoped styles (GP32): built once here, pushed as a lookup scope
        // for every instance's body build. `for=` stays a top-level
        // affair — a scoped style dresses its own body's nodes.
        let mut styles: HashMap<String, StyleDef> = HashMap::new();
        for s in n.children.iter().filter_map(|i| if let AstItem::Node(b) = i { Some(b) } else { None }).filter(|b| b.type_word == "style") {
            let Some(sname) = s.name.clone() else {
                self.error_in(s.origin, "G0025", s.line, "`style` needs a name");
                continue;
            };
            if s.props.iter().any(|p| p.key == "for") {
                self.error_in(s.origin, "G3006", s.line, "`for=` styles are top-level declarations — a widget's scoped styles style its own body's nodes");
                continue;
            }
            let def = self.style_def(&sname, s);
            styles.insert(sname, def);
        }
        // `widget X for=Radio`: the body fills a stateful host, so the
        // widget-scope `when` lines answer the HOST's states (D276).
        let mut props: Vec<AstProp> = n.props.clone();
        let mut host: Option<Kind> = None;
        if let Some(i) = props.iter().position(|p| p.key == "for") {
            if i != 0 {
                self.error("G5001", props[i].line, format!("`for=` comes first — the reader knows the host before the body; reorder: `widget {name} for=…, …`"));
            }
            let fp = props.remove(i);
            match fp.value.as_ident().and_then(Kind::from_word) {
                Some(k @ (Kind::Button | Kind::Radio | Kind::Check)) => host = Some(k),
                // A row's `template`: its host is the row.
                Some(k) if self.template_host == Some(k) => host = Some(k),
                _ => self.error_in(fp.origin, "G5001", fp.line, "widget for= takes the stateful host type the body fills: Button, Radio, Check"),
            }
        }
        // The widget's own arrangements: each instance is in one of
        // them on its own.
        let mut arrangements: Vec<String> = Vec::new();
        for a in n.children.iter().filter_map(|i| if let AstItem::Node(b) = i { Some(b) } else { None }).filter(|b| b.type_word == "arrangement") {
            let Some(arrangement) = self.arrangement_name(a) else { continue };
            if arrangements.contains(&arrangement) {
                self.error_in(a.origin, "G0033", a.line, format!("arrangement `{arrangement}` is declared twice"));
                continue;
            }
            arrangements.push(arrangement);
        }
        // The no-host fence is a widget's that takes no input and holds
        // no value: one that does legitimately carries a default
        // `transition` line for its own states and its value's slots.
        let takes_input: bool = widget_takes_input(n);
        let holds_value: bool = widget_holds_value(n);
        if host.is_none() && !takes_input && !holds_value {
            for w in n.children.iter().filter_map(|i| if let AstItem::Node(b) = i { Some(b) } else { None }).filter(|b| b.type_word == "when" || b.type_word == "transition") {
                // A hostless widget may pose ITS OWN body on the screen
                // class (`when screen.landscapeSmall { card.width = 420 }`,
                // D14) — the pose compiles per instance below. Any other
                // state word has nothing here to answer.
                if w.type_word == "when" && w.name.as_deref().is_some_and(|s| s.starts_with("screen.")) {
                    continue;
                }
                // It may also pose its body on its own arrangements, and
                // time their flips: a `when` that names one, a
                // `transition` whose ends are all its own (`any` and
                // `base` with them).
                if w.type_word == "when" && w.name.as_deref().is_some_and(|s| arrangements.iter().any(|a| a == s)) {
                    continue;
                }
                if w.type_word == "transition" && !arrangements.is_empty() && w.args.iter().filter_map(|a| a.as_ident()).chain(w.arrows.iter().map(String::as_str)).all(|word| word == "any" || word == "base" || arrangements.iter().any(|a| a == word)) {
                    continue;
                }
                self.error_in(w.origin, "G5001", w.line, format!("a widget-scope `{}` responds to the HOST's states — this widget declares no host; announce it: `widget {name} for=Radio, …` (hosts: Button, Radio, Check), pose the body on the screen class: `when screen.landscapeSmall {{ card.width = 420 }}`, or on an arrangement of its own: `arrangement open` beside the body, then `when open {{ card.width = 420 }}`", w.type_word));
            }
        }
        let states: Vec<String> = n.children.iter().filter_map(|i| if let AstItem::Node(b) = i { Some(b) } else { None }).filter(|b| b.type_word == "state").flat_map(|b| b.args.iter().filter_map(|a| a.as_ident()).map(str::to_string)).collect();
        let state_builtins: Vec<String> = n.children.iter().filter_map(|i| if let AstItem::Node(b) = i { Some(b) } else { None }).filter(|b| b.type_word == "state_builtin").flat_map(|b| b.args.iter().filter_map(|a| a.as_ident()).map(str::to_string)).collect();
        // A running binary has the routing its build wrote, and no other.
        if let Some(built) = self.options.built_widget_code {
            let built_path: Option<&str> = built.iter().find(|(w, _)| *w == name).map(|(_, path)| *path);
            if built_path != code.as_deref() {
                let line: u32 = n.children.iter().find_map(|i| match i {
                    AstItem::Node(b) if b.type_word == "code" => Some(b.line),
                    _ => None,
                }).unwrap_or(n.line);
                let what: String = match (built_path, code.as_deref()) {
                    (None, Some(path)) => format!("`code {path}` is new"),
                    (Some(path), None) => format!("the build's `code {path}` is gone"),
                    (Some(old), Some(path)) => format!("`code {path}` names another struct than the build's `code {old}`"),
                    (None, None) => unreachable!("the two differ"),
                };
                self.error("G5011", line, format!("widget `{name}`: {what} — the program's routing to a widget's code is written at build, so this needs a rebuild"));
            }
        }
        // One word, one meaning: `when <word>` in the body could not say
        // which of the two it answers.
        if let Some(word) = states.iter().find(|w| arrangements.contains(w)) {
            self.error_in(n.origin, "G0032", n.line, format!("`{word}` is declared as a state and as an arrangement of `{name}` — `when {word}` must mean one thing"));
        }
        // GP52/GP53: one owner per key group — the behavior answers the
        // groups its spec owns, so a `keys` claim on them would be a
        // second owner. Refused, never a precedence.
        if let Some((_, spec)) = &behavior && keys_mask & spec.keys != 0 {
            self.error_in(n.origin, "G0082", n.line, format!("the `{}` behavior already owns {} — drop them from `keys`", spec.name, key_group_words(keys_mask & spec.keys)));
            keys_mask &= !spec.keys;
        }
        self.widgets.insert(name, WidgetDef { params: n.params.clone(), body: bodies[0].clone(), anims, host, props, whens, menus: Vec::new(), transitions, styles, states, state_builtins, arrangements, signals, code, takes_input, holds_value, keys: keys_mask, behavior, template: None, line: n.line, is_own: is_own_file(&self.origin_file()) });
    }

}

/// The words a part of an Image's picture takes, for a message.
const PART_WORDS_LIST: &str = "`opacity`, `rotate`, `scale`, `scale.x`, `scale.y`, `translate.x`, `translate.y`";

impl Compiler<'_> {
    /// `easing=name` plus its parameter words on the same line
    /// (`bounces=1, bounciness=2.4`) as one interned word the runtime
    /// parses back (`bounce_out(1,2.4)`); `None` = no `easing=` here. A
    /// parameter the curve does not take, or an unknown name, is an error.
    ///
    /// `easing=bezier(x1, y1, x2, y2)` is a curve of the page's own:
    /// its four numbers are inside the word, as CSS writes
    /// `cubic-bezier(…)`, and it takes no parameter words.
    fn easing_spec(&mut self, props: &[AstProp], line: u32) -> Option<StrId> {
        let value: &AstValue = &props.iter().find(|p| p.key == "easing")?.value;
        let is_bezier: bool = matches!(value, AstValue::Call { name, .. } if name == "bezier") || value.as_ident() == Some("bezier");
        if is_bezier {
            let numbers: Vec<f32> = match value {
                AstValue::Call { args, .. } => args.iter().map(|arg| arg.as_num().unwrap_or(f32::NAN)).collect(),
                _ => Vec::new(),
            };
            let word: String = format!("bezier({})", numbers.iter().map(f32::to_string).collect::<Vec<String>>().join(","));
            let Some(easing) = Easing::parse(&word) else {
                self.error("G0065", line, "`easing=bezier(…)` takes four numbers, `bezier(x1, y1, x2, y2)`, with `x1` and `x2` from 0 to 1: the curve CSS writes `cubic-bezier(…)`");
                return None;
            };
            for p in props.iter().filter(|p| EASING_PARAM_KEYS.contains(&p.key.as_str())) {
                self.error_in(p.origin, "G0065", p.line, format!("`bezier(…)` takes no `{}=`: its four numbers are the whole curve", p.key));
            }
            return Some(self.intern(&easing.to_word()));
        }
        let word = value.as_ident().map(str::to_string);
        let Some(word) = word else {
            self.error("G0065", line, "`easing=` takes a name like `cubic_out`");
            return None;
        };
        let Some(mut easing) = Easing::parse(&word) else {
            self.error("G0065", line, format!("unknown easing `{word}`"));
            return None;
        };
        let takes: &[&str] = PARAMS_FOR_CURVE.iter().find(|(c, _)| *c == easing.curve).map(|(_, p)| *p).unwrap_or(&[]);
        for p in props.iter().filter(|p| EASING_PARAM_KEYS.contains(&p.key.as_str())) {
            match takes.iter().position(|k| *k == p.key) {
                Some(i) => match p.value.as_num() {
                    Some(v) => easing.params[i] = Some(v),
                    None => self.error_in(p.origin, "G0065", p.line, format!("`{}=` takes a number", p.key)),
                },
                None => self.error_in(p.origin, "G0065", p.line, format!("`{word}` takes no `{}=` (its parameters: {})", p.key, if takes.is_empty() { "none".to_string() } else { takes.join(", ") })),
            }
        }
        Some(self.intern(&easing.to_word()))
    }

    fn anim(&mut self, n: &AstNode) {
        let outer: u16 = self.enter_origin(n.origin);
        self.anim_inner(n);
        self.origin = outer;
    }

    fn anim_inner(&mut self, n: &AstNode) {
        let Some(name) = n.name.clone() else {
            self.error_in(n.origin, "G0029", n.line, "`anim` needs a name");
            return;
        };
        let scope = self.prefix.join("/");
        if self.anim_decls.iter().any(|(s, a)| *s == scope && a.name.as_deref() == Some(&name)) {
            self.error_in(n.origin, "G0030", n.line, format!("anim `{name}` is defined twice"));
        }
        self.anim_decls.push((scope, n.clone()));
    }

    /// The anim a `play(x)` names from here: the enclosing instance's own
    /// `x` when its widget declared one, else the page's `x`.
    fn anim_ref(&mut self, name: &str, line: u32) -> StrId {
        for depth in (1..=self.prefix.len()).rev() {
            let scope = self.prefix[..depth].join("/");
            if self.anim_decls.iter().any(|(s, a)| *s == scope && a.name.as_deref() == Some(name)) {
                return self.intern(&format!("{scope}/{name}"));
            }
        }
        // A name that is no anim of the enclosing widgets and no anim of
        // the page is a build error (the shipped bake refuses it; GPAR84)
        // — a silent no-op loses the tap. A widget's own anim is not
        // visible from outside it: the bare name is no anim out here.
        // Slash-qualified names address another scope's copy and pass.
        if !name.contains('/') && !self.anim_decls.iter().any(|(s, a)| s.is_empty() && a.name.as_deref() == Some(name)) {
            let inside = self.anim_decls.iter().any(|(_, a)| a.name.as_deref() == Some(name));
            let why = if inside { " — a widget declares one, and a widget's own anims are not visible outside it" } else { " — `play(…)` and `anim=` name a declared `anim`" };
            self.error("G4004", line, format!("unknown anim `{name}`{why}"));
        }
        self.intern(name)
    }

    /// Keeps a `page_transition` block for `compile_page_transitions`.
    fn page_transition_decl(&mut self, n: &AstNode) {
        let Some(name) = n.name.as_deref() else {
            self.error_in(n.origin, "G4009", n.line, "`page_transition` needs a name: `page_transition slide { … }`");
            return;
        };
        if self.page_transition_decls.iter().any(|other| other.name.as_deref() == Some(name)) {
            self.error_in(n.origin, "G4009", n.line, format!("page_transition `{name}` is defined twice"));
            return;
        }
        self.page_transition_decls.push(n.clone());
    }

    /// Compiles every `page_transition` block into `Page::page_transitions`,
    /// then checks the three words a node takes for them
    /// (`check_page_transition_words`).
    fn compile_page_transitions(&mut self) {
        self.own_page_transition();
        let decls: Vec<AstNode> = std::mem::take(&mut self.page_transition_decls);
        for decl in &decls {
            let outer: u16 = self.enter_origin(decl.origin);
            self.compile_page_transition(decl);
            self.page_transition_origins.resize(self.page.page_transitions.len(), self.origin);
            self.origin = outer;
        }
        self.check_page_transition_words();
    }

    /// Compiles `$<name> = font_family { … }`: each row becomes a
    /// `FontFamilyRow` of the page, and the value the name holds is the
    /// family's key, which `font=$<name>` resolves to
    /// (`Page::font_look` picks a row's file by it).
    ///
    /// A row is a weight's name, or that name with `_italic`, or
    /// `italic` for the regular italic; its value is a font file as
    /// `font="…"` takes it. Refused (G6012): another word, a value that
    /// is no file, a weight written twice, and a block with no row.
    fn font_family(&mut self, name: &str, rows: &[AstValue], line: u32) -> Value {
        use crate::font_style::FontWeight;
        // A space is in no word a file can write: no `font=` names this
        // key but through the `$name`.
        let family: StrId = self.intern(&format!("font_family {name} {}", self.page.font_family_rows.len()));
        let row_words = || -> String { format!("{}, each also with `_italic` (`light_italic`), and `italic`", FontWeight::NAMES.map(|(word, _)| word).join(", ")) };
        let mut has_row: bool = false;
        for row in rows {
            let AstValue::Named { name: word, value } = row else { continue };
            let (weight_word, is_italic): (&str, bool) = match word.as_str() {
                "italic" => ("regular", true),
                other => other.strip_suffix("_italic").map_or((other, false), |weight| (weight, true)),
            };
            let Some(weight) = FontWeight::from_word(weight_word) else {
                self.error("G6012", line, format!("`{word}` is no row of a `font_family` — a row names a weight: {}", row_words()));
                continue;
            };
            let file: StrId = match (value.as_ref(), self.value(value, line, Some(PropKey::Font))) {
                (AstValue::Str { .. }, Value::VText { text, .. }) => text,
                _ => {
                    self.error("G6012", line, format!("`{word} = {}` — a row of a `font_family` names a font file: `{word} = \"res://fonts/<file>.ttf\"`", spell(value)));
                    continue;
                }
            };
            if self.page.font_family_rows.iter().any(|row| row.family == family && row.weight == weight && row.is_italic == is_italic) {
                self.error("G6012", line, format!("`{word}` is written twice in `${name} = font_family {{ … }}` — one file for each weight"));
                continue;
            }
            self.page.font_family_rows.to_mut().push(FontFamilyRow { family, weight, is_italic, file });
            has_row = true;
        }
        if !has_row {
            self.error("G6012", line, format!("`${name} = font_family {{ }}` holds no font file — write a row for each: `regular = \"res://fonts/<file>.ttf\"`"));
        }
        Value::VIdent(family)
    }

    /// Compiles one `page_transition` block: its header's words, then
    /// its four slots.
    ///
    /// Refused: a slot written twice, a slot left out, and a line that
    /// is no slot. All four are written so a reader sees what the page
    /// does at each moment; one that moves nothing is `forward_exit { }`.
    fn compile_page_transition(&mut self, n: &AstNode) {
        const HEADER_WORDS: &str = "`order=`, `stagger_by=`, `stagger_max_total=`, `pressed_item=`, `pivot_page=`, `pivot_item=`, `pivot_depth=`, `back_side=`, `every_other_item=`, `field_of_view=`, `duration_each=` and `easing=` (+ its parameters)";
        let name: String = n.name.clone().unwrap_or_default();
        let mut order: ItemsOrder = ItemsOrder::FILE;
        let mut stagger_by: f32 = 0.0;
        let mut stagger_max_total: Option<f32> = None;
        let mut item_pivot: ItemPivot = ItemPivot::Own;
        let mut is_every_other_item_mirrored: bool = false;
        let mut field_of_view_deg: f32 = crate::draw::SWING_FOV_DEG;
        let mut pivot_depth: f32 = 0.0;
        let mut is_back_side_hidden: bool = false;
        let mut is_pressed_item_last: bool = false;
        for p in &n.props {
            match p.key.as_str() {
                "order" => match items_order_of(&p.value) {
                    Some(written) => order = written,
                    None => self.error_in(p.origin, "G4009", p.line, order_words_hint()),
                },
                "stagger_by" | "stagger_max_total" => match p.value.as_num() {
                    Some(seconds) if seconds >= 0.0 && p.key == "stagger_by" => stagger_by = seconds,
                    Some(seconds) if seconds >= 0.0 => stagger_max_total = Some(seconds),
                    _ => self.error_in(p.origin, "G4009", p.line, format!("`{}=` takes seconds, 0 or more", p.key)),
                },
                "pivot_page" | "pivot_item" if item_pivot != ItemPivot::Own => self.error_in(p.origin, "G4009", p.line, "a `page_transition` takes `pivot_page=` or `pivot_item=`, not both: its items turn about one point of the page, or each about a point of its own box"),
                "pivot_page" => match self.value(&p.value, p.line, Some(PropKey::Pivot)) {
                    Value::VPair(x, y) if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) => item_pivot = ItemPivot::OfPage(x, y),
                    _ => self.error_in(p.origin, "G4009", p.line, "`pivot_page=` is a point of the page's box, each side 0 to 1 — `pivot_page=0x0.5` is the middle of the page's left edge"),
                },
                "pivot_item" => match self.value(&p.value, p.line, Some(PropKey::Pivot)) {
                    Value::VPair(x, y) if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y) => item_pivot = ItemPivot::OfItem(x, y),
                    _ => self.error_in(p.origin, "G4009", p.line, "`pivot_item=` is a point of each item's own box, each side 0 to 1 — `pivot_item=0.5x1` is the middle of an item's bottom edge"),
                },
                "every_other_item" => match p.value.as_ident() {
                    Some("mirrored") => is_every_other_item_mirrored = true,
                    _ => self.error_in(p.origin, "G4009", p.line, "`every_other_item=` takes `mirrored`: the second item, the fourth and so on play each slot as its mirror image left to right"),
                },
                "field_of_view" => match p.value.as_num() {
                    Some(degrees) if (PageTransition::FIELD_OF_VIEW_DEG).contains(&degrees) => field_of_view_deg = degrees,
                    _ => self.error_in(p.origin, "G4009", p.line, "`field_of_view=` is how wide the camera sees a box that turns, in degrees, 1 to 170 — 57 with no word; a smaller number is a flatter turn"),
                },
                "pivot_depth" => match p.value.as_num() {
                    Some(depth) if (0.0..=10.0).contains(&depth) => pivot_depth = depth,
                    _ => self.error_in(p.origin, "G4009", p.line, "`pivot_depth=` is how far behind the page its items' point is, in widths of the page, 0 to 10 — `pivot_page=0.5x0.5, pivot_depth=0.5` turns a page as a face of a cube"),
                },
                "back_side" => match p.value.as_ident() {
                    Some("hidden") => is_back_side_hidden = true,
                    Some("shown") => is_back_side_hidden = false,
                    _ => self.error_in(p.origin, "G4009", p.line, "`back_side=` takes `hidden` or `shown`: whether an item the camera sees from behind is drawn, as a mirror image"),
                },
                "pressed_item" => match p.value.as_ident() {
                    Some("last") => is_pressed_item_last = true,
                    Some("in_order") => is_pressed_item_last = false,
                    _ => self.error_in(p.origin, "G4009", p.line, "`pressed_item=` takes `last` or `in_order`: whether the item the person pressed leaves after every other one, or at its place in the order"),
                },
                "duration_each" | "easing" => {}
                other if EASING_PARAM_KEYS.contains(&other) => {}
                other => self.error_in(p.origin, "G4009", p.line, format!("a `page_transition` line takes {HEADER_WORDS} — not `{other}`")),
            }
        }
        if n.props.iter().any(|p| p.key == "easing") {
            let props: Vec<AstProp> = n.props.clone();
            self.easing_spec(&props, n.line);
        }
        let mut slots: [Option<PageSlotPlan>; 4] = [None; 4];
        for item in &n.children {
            let AstItem::Node(slot_node) = item else {
                if let AstItem::Assign { key, line, .. } = item {
                    self.error("G4009", *line, format!("`{key} = …` in a `page_transition` — its lines are its four slots: {}", PageSlot::ALL.map(PageSlot::word).join(", ")));
                }
                continue;
            };
            let Some(slot) = PageSlot::from_word(&slot_node.type_word) else {
                self.error_in(slot_node.origin, "G4009", slot_node.line, format!("`{}` is no slot of a `page_transition` — its slots are {}", slot_node.type_word, PageSlot::ALL.map(PageSlot::word).join(", ")));
                continue;
            };
            if slots[slot.index()].is_some() {
                self.error_in(slot_node.origin, "G4009", slot_node.line, format!("`{}` is written twice in page_transition `{name}`", slot.word()));
                continue;
            }
            slots[slot.index()] = Some(self.compile_page_slot(&name, slot, n, slot_node, stagger_by));
        }
        let missing: Vec<&str> = PageSlot::ALL.into_iter().filter(|slot| slots[slot.index()].is_none()).map(PageSlot::word).collect();
        if !missing.is_empty() {
            self.error_in(n.origin, "G4009", n.line, format!("page_transition `{name}` lacks {} — write all four slots; one that moves nothing is `{} {{ }}`", missing.iter().map(|word| format!("`{word}`")).collect::<Vec<String>>().join(", "), missing[0]));
        }
        let transition = PageTransition { name: self.intern(&name), order, stagger_max_total, item_pivot, is_every_other_item_mirrored, field_of_view_deg, pivot_depth, is_back_side_hidden, is_pressed_item_last, slots: slots.map(|slot| slot.unwrap_or(PageSlotPlan::EMPTY)) };
        self.page.page_transitions.push(transition);
    }

    /// Compiles one slot of `block`, the `page_transition` named `name`.
    ///
    /// Its bare steps become an anim on the page's root. The body of its
    /// `each page_item` becomes a second anim, on the root too: the root
    /// stands in for an item there, because which boxes are items is
    /// known when the slot plays.
    fn compile_page_slot(&mut self, name: &str, slot: PageSlot, block: &AstNode, slot_node: &AstNode, stagger_by: f32) -> PageSlotPlan {
        let mut must_complete_first: bool = false;
        for p in &slot_node.props {
            match p.key.as_str() {
                "wait_for_completion" if !slot.is_exit() => self.error_in(p.origin, "G4009", p.line, format!("`wait_for_completion=` goes on an exit slot (`forward_exit`, `back_exit`): the other page's enter waits for it — `{}` is an enter", slot.word())),
                "wait_for_completion" => match p.value {
                    AstValue::Bool(is_waited_for) => must_complete_first = is_waited_for,
                    _ => self.error_in(p.origin, "G4009", p.line, "`wait_for_completion=` is true or false"),
                },
                "duration_each" | "easing" => {}
                other if EASING_PARAM_KEYS.contains(&other) => {}
                other => self.error_in(p.origin, "G4009", p.line, format!("a slot's line takes `wait_for_completion=` (an exit slot), `duration_each=` and `easing=` (+ its parameters) — not `{other}`")),
            }
        }
        if let Some(written) = &slot_node.name {
            self.error_in(slot_node.origin, "G4009", slot_node.line, format!("`{} {written}`: a slot has no name — write `{} {{ … }}`", slot.word(), slot.word()));
        }
        if self.page.nodes.is_empty() {
            return PageSlotPlan::EMPTY;
        }
        // A space is in no name a file can write: these two can be no
        // `anim` of the page.
        let page_anim: StrId = self.intern(&format!("page_transition {name} {}", slot.word()));
        let item_anim: StrId = self.intern(&format!("page_transition {name} {} each page_item", slot.word()));
        let decls: Vec<(String, AstNode)> = Vec::new();
        let (mut compiled, mut stack): (Vec<bool>, Vec<String>) = (Vec::new(), Vec::new());
        let mut st = AnimSt { decls: &decls, compiled: &mut compiled, stack: &mut stack, names: HashSet::new(), ends: HashMap::new(), deferred: Vec::new(), each_of: Some(NodeId::new(0)), slot: Some(SlotBuild { kind: slot, is_in_each: false, item_anim, has_items: false, strips: PageStrips::NONE, order: None, stagger_by, fly: None }), item: None };
        let scopes: Vec<&AstNode> = vec![block, slot_node];
        self.anim_chain(page_anim, "", &slot_node.children, &scopes, 0.0, &mut st);
        self.flush_deferred(page_anim, "", &mut st);
        let built: SlotBuild = st.slot.expect("a slot's own state");
        self.double_pin_check(page_anim, slot_node.line);
        self.double_pin_check(item_anim, slot_node.line);
        let has_page_steps: bool = self.page.anims.iter().any(|t| t.anim == page_anim);
        let has_item_steps: bool = self.page.anims.iter().any(|t| t.anim == item_anim);
        PageSlotPlan { page_anim: if has_page_steps { page_anim } else { NO_STR }, item_anim: if has_item_steps { item_anim } else { NO_STR }, strips: if has_item_steps { built.strips } else { PageStrips::NONE }, order: if has_item_steps { built.order } else { None }, stagger_by: built.stagger_by, fly: built.fly, must_complete_first }
    }

    /// Compiles an `each` line of a slot of a `page_transition`:
    /// `each page_item { … }` or `each page_shared_item { fly … }`.
    ///
    /// Refused: an `each` that names a node or a style. The block
    /// belongs to no page, so it can name neither.
    ///
    /// Returns when the line ends in the slot, and true when that end
    /// is known only as the slot plays (items start one after another).
    /// The name an `each` line gives its item (`each page_item as
    /// $item`), without the `$`. None when the line names none, or names
    /// it wrongly, which is reported here.
    fn each_item_name<'d>(&mut self, step: &'d AstNode) -> Option<&'d str> {
        let (_, named) = step.clauses.iter().find(|(clause, _)| clause == "as")?;
        match named {
            AstValue::Ref { name, opacity: None, pos: None } if !name.contains('.') => Some(name.as_str()),
            _ => {
                self.error_in(step.origin, "G4012", step.line, "`as` names the item the steps read: `each page_item as $item { … }`");
                None
            }
        }
    }

    /// The number `key=` of `step` writes, for a step that moves a box:
    /// a written number, or a calculation. A calculation that reads the
    /// item's own numbers (`150 * $item.index`) is kept for when the anim
    /// starts, as a `Calc`, where the items are known only then; any
    /// other comes to its number here.
    ///
    /// Returns None when the line has no `key=` or its value is refused,
    /// which is reported here.
    fn step_number(&mut self, step: &AstNode, key: &str, item: Option<EachItem<'_>>) -> Option<(f32, Calc)> {
        let p: &AstProp = step.props.iter().find(|p| p.key == key)?;
        if let Some(number) = p.value.as_num() {
            return Some((number, Calc::NONE));
        }
        let mut steps: Vec<CalcStep> = Vec::new();
        let deepest: usize = self.calc_steps_of(&p.value, p, item, &mut steps)?;
        if deepest > crate::page::CALC_STACK {
            self.error_in(p.origin, "G0091", p.line, format!("`{key}=`: this calculation nests too deep — write a part of it as a number"));
            return None;
        }
        let facts: Vec<ItemFact> = steps.iter().filter_map(|step| if let CalcStep::Fact(fact) = step { Some(*fact) } else { None }).collect();
        match item.and_then(|item| item.place) {
            _ if facts.is_empty() => Some((crate::page::work_out(&steps, &ItemFacts::at_build(0, 1)), Calc::NONE)),
            Some((place, count)) => match facts.iter().find(|fact| !fact.is_known_at_build()) {
                Some(unknown) => {
                    let word: &str = ItemFact::WORDS.iter().find(|(_, fact)| fact == unknown).map_or("", |(word, _)| word);
                    self.error_in(p.origin, "G4012", p.line, format!("`{word}` is known for the items of a page alone, in an `each page_item` of a `page_transition` — an `each` of an anim knows `index` and `count`"));
                    None
                }
                None => Some((crate::page::work_out(&steps, &ItemFacts::at_build(place, count)), Calc::NONE)),
            },
            None => {
                let first: usize = self.page.calc_steps.len();
                if first + steps.len() > u16::MAX as usize {
                    self.error_in(p.origin, "G0091", p.line, "too many calculations in one page");
                    return None;
                }
                let count: u16 = steps.len() as u16;
                self.page.calc_steps.extend(steps);
                Some((0.0, Calc { first: first as u16, count }))
            }
        }
    }

    /// Adds the steps of calculation `value` to `steps`, in the order a
    /// stack works them out. Returns how many numbers the stack holds at
    /// most, or None for a value no calculation takes, which is reported
    /// here on `p`'s line.
    fn calc_steps_of(&mut self, value: &AstValue, p: &AstProp, item: Option<EachItem<'_>>, steps: &mut Vec<CalcStep>) -> Option<usize> {
        match value {
            AstValue::Num { value, unit } if unit.is_empty() || unit == "epx" => {
                steps.push(CalcStep::Number(*value));
                Some(1)
            }
            AstValue::Math { op, left, right } => {
                let left_deepest: usize = self.calc_steps_of(left, p, item, steps)?;
                let right_deepest: usize = self.calc_steps_of(right, p, item, steps)?;
                steps.push(match op {
                    crate::ast::MathOp::Add => CalcStep::Add,
                    crate::ast::MathOp::Subtract => CalcStep::Subtract,
                    crate::ast::MathOp::Multiply => CalcStep::Multiply,
                    crate::ast::MathOp::Divide => CalcStep::Divide,
                });
                Some(left_deepest.max(right_deepest + 1))
            }
            AstValue::Negated(inside) => {
                let deepest: usize = self.calc_steps_of(inside, p, item, steps)?;
                steps.push(CalcStep::Negate);
                Some(deepest)
            }
            AstValue::Ref { name, opacity: None, pos: None } => {
                let fact_word: Option<&str> = item.and_then(|item| name.strip_prefix(item.name)).and_then(|rest| rest.strip_prefix('.'));
                if let Some(word) = fact_word {
                    match ItemFact::WORDS.iter().find(|(known, _)| *known == word) {
                        Some((_, fact)) => {
                            steps.push(CalcStep::Fact(*fact));
                            return Some(1);
                        }
                        None => {
                            let known: Vec<String> = ItemFact::WORDS.iter().map(|(word, _)| format!("`{word}`")).collect();
                            self.error_in(p.origin, "G4012", p.line, format!("`${name}`: an item has no `{word}` — it has {}", known.join(", ")));
                            return None;
                        }
                    }
                }
                if item.is_some_and(|item| item.name == name) {
                    self.error_in(p.origin, "G4012", p.line, format!("`${name}` is the item — a calculation reads one of its numbers: `${name}.index`"));
                    return None;
                }
                // A theme number, or a widget's: read as anywhere.
                let is_known: bool = self.scopes.iter().any(|scope| scope.contains_key(name.as_str())) || self.page.theme.iter().any(|t| self.page.str(t.name) == name);
                if !is_known && name.contains('.') {
                    let named: &str = name.split('.').next().unwrap_or(name);
                    self.error_in(p.origin, "G4012", p.line, format!("`${name}`: no line names `${named}` — an `each` line names its item: `each page_item as ${named} {{ … }}`"));
                    return None;
                }
                // A theme's number is read here, at the build, as the
                // default theme has it.
                let read: Value = match self.value(value, p.line, None) {
                    theme @ Value::VRef { .. } => crate::runtime::deref(&self.page, NO_STR, theme),
                    read => read,
                };
                match read {
                    Value::VNum(number) => {
                        steps.push(CalcStep::Number(number));
                        Some(1)
                    }
                    _ => {
                        self.error_in(p.origin, "G0091", p.line, format!("`${name}` is no number — a calculation takes numbers"));
                        None
                    }
                }
            }
            other => {
                self.error_in(p.origin, "G0091", p.line, format!("`{}` is no number — a calculation takes written numbers, `$` values that hold a number, and the numbers of the item an `each` line names", spell(other)));
                None
            }
        }
    }

    fn slot_each<'d>(&mut self, step: &'d AstNode, target: Option<&str>, scopes: &[&'d AstNode], cluster_start: f32, st: &mut AnimSt<'d, '_>) -> (f32, bool) {
        let Some(mut slot) = st.slot else { return (cluster_start, false) };
        let num = |key: &str| step.props.iter().find(|p| p.key == key).and_then(|p| p.value.as_num());
        let start: f32 = (cluster_start + num("offset").unwrap_or(0.0)).max(0.0);
        match (target, step.styles.is_empty()) {
            (Some(each @ ("page_item" | "page_strip")), true) => {
                let is_strips: bool = each == "page_strip";
                if is_strips {
                    self.anim_line_words(step, "an `each page_strip`", &["columns", "rows", "order", "stagger_by", "duration_each", "offset"], true, "`columns=` or `rows=`, `order=`, `stagger_by=`, `duration_each=`, `easing=` (+ its parameters), `offset=`");
                } else {
                    self.anim_line_words(step, "an `each page_item`", &["order", "stagger_by", "duration_each", "offset"], true, "`order=`, `stagger_by=`, `duration_each=`, `easing=` (+ its parameters), `offset=`");
                }
                if slot.has_items {
                    self.error_in(step.origin, "G4010", step.line, "a slot takes one `each page_item` or one `each page_strip` — the page moves as its boxes or as strips of its picture, not both");
                    return (start, false);
                }
                slot.has_items = true;
                if is_strips {
                    // A whole number of strips, two at the least.
                    let strips_of = |written: Option<f32>| written.filter(|count| count.fract() == 0.0 && (2.0..=f32::from(PageStrips::MOST)).contains(count)).map(|count| count as u8);
                    slot.strips = match (num("columns"), num("rows")) {
                        (columns @ Some(_), None) if strips_of(columns).is_some() => PageStrips { columns: strips_of(columns).unwrap_or(0), rows: 0 },
                        (None, rows @ Some(_)) if strips_of(rows).is_some() => PageStrips { columns: 0, rows: strips_of(rows).unwrap_or(0) },
                        _ => {
                            self.error_in(step.origin, "G4010", step.line, format!("`each page_strip` says how the page is cut: `columns=8` into strips side by side, or `rows=6` into strips one under another — one of the two, a whole number from 2 to {}", PageStrips::MOST));
                            return (start, false);
                        }
                    };
                }
                if let Some(written) = num("stagger_by") {
                    slot.stagger_by = written.max(0.0);
                }
                if let Some(p) = step.props.iter().find(|p| p.key == "order") {
                    match items_order_of(&p.value) {
                        Some(written) => slot.order = Some(written),
                        None => self.error_in(p.origin, "G4010", p.line, order_words_hint()),
                    }
                }
                let first_track: usize = self.page.anims.len();
                let mut scopes: Vec<&AstNode> = scopes.to_vec();
                scopes.push(step);
                let mut sub = AnimSt { decls: st.decls, compiled: &mut *st.compiled, stack: &mut *st.stack, names: HashSet::new(), ends: HashMap::new(), deferred: Vec::new(), each_of: Some(NodeId::new(0)), slot: Some(SlotBuild { is_in_each: true, ..slot }), item: self.each_item_name(step).map(|name| EachItem { name, place: None }) };
                let end: f32 = self.anim_chain(slot.item_anim, "", &step.children, &scopes, start, &mut sub);
                let end: f32 = end.max(self.flush_deferred(slot.item_anim, "", &mut sub));
                // An item is a box of any kind: only what every box has
                // can be moved for all of them.
                let no_motion_word: Option<String> = self.page.anims[first_track..].iter().map(|t| self.page.str(t.channel)).find(|word| Channel::parse(word).is_none()).map(str::to_string);
                if let Some(word) = no_motion_word {
                    self.error_in(step.origin, "G4010", step.line, format!("`{word}` in `each {each}` — an item is a box of any kind, so its steps move what every box has: `translate.x`, `translate.y`, `translate.z`, `scale`, `rotate`, `rotate.x`, `rotate.y`, `opacity`"));
                    self.page.anims.truncate(first_track);
                }
                st.slot = Some(slot);
                (end, slot.stagger_by > 0.0)
            }
            (Some("page_shared_item"), true) => {
                self.anim_line_words(step, "an `each page_shared_item`", &["offset"], false, "`offset=` only; its one line is `fly duration=…, easing=…`");
                if !matches!(slot.kind, PageSlot::ForwardEnter | PageSlot::BackEnter) {
                    self.error_in(step.origin, "G4010", step.line, format!("`each page_shared_item` goes in an enter slot (`forward_enter`, `back_enter`): the page that comes onto the screen says whether its shared items fly — `{}` is an exit", slot.kind.word()));
                    return (start, false);
                }
                if slot.fly.is_some() {
                    self.error_in(step.origin, "G4010", step.line, "a slot takes one `each page_shared_item`");
                    return (start, false);
                }
                let lines: Vec<&AstNode> = step.children.iter().filter_map(|item| if let AstItem::Node(line) = item { Some(line) } else { None }).collect();
                let [fly] = lines.as_slice() else {
                    self.error_in(step.origin, "G4010", step.line, "`each page_shared_item` holds one line: `fly duration=0.5, easing=expo_out`");
                    return (start, false);
                };
                if fly.type_word != "fly" {
                    self.error_in(fly.origin, "G4010", fly.line, format!("`{}` in `each page_shared_item` — its one line is `fly duration=0.5, easing=expo_out`: the box flies from the place of the box it is shared with", fly.type_word));
                    return (start, false);
                }
                self.anim_line_words(fly, "a `fly` line", &["duration"], true, "`duration=` and `easing=` (+ its parameters)");
                let mut scopes: Vec<&AstNode> = scopes.to_vec();
                scopes.push(step);
                let duration: f32 = fly.props.iter().find(|p| p.key == "duration").and_then(|p| p.value.as_num()).or_else(|| Self::anim_num(&scopes, "duration_each")).unwrap_or(0.0).max(0.0);
                if duration <= 0.0 {
                    self.error_in(fly.origin, "G4010", fly.line, "`fly` needs how long the flight takes: `fly duration=0.5`");
                }
                let easing_of: Option<&AstNode> = std::iter::once(*fly).chain(scopes.iter().rev().copied()).find(|scope| scope.props.iter().any(|p| p.key == "easing"));
                let easing: StrId = match easing_of {
                    Some(scope) => {
                        let props: Vec<AstProp> = scope.props.clone();
                        self.easing_spec(&props, scope.line).unwrap_or(NO_STR)
                    }
                    None => NO_STR,
                };
                let anim: StrId = self.intern(&format!("{} fly", self.page.str(slot.item_anim)));
                slot.fly = Some(SharedFly { anim, start, duration, easing });
                st.slot = Some(slot);
                (start + duration, false)
            }
            _ => {
                self.error_in(step.origin, "G4010", step.line, "an `each` of a slot names `page_item`, `page_strip` or `page_shared_item` — a `page_transition` belongs to no page, so it names no node and no style; a bare step moves the whole page");
                (start, false)
            }
        }
    }

    /// Reads gogo's own block (`own_page_transitions`) that the page's
    /// View names with `page_transition=`, where no file of the program
    /// writes a block of that name.
    ///
    /// Needed so a page turns with one word and no file to copy. Only
    /// the block named is read: a page pays for no other. Code gives a
    /// page another while the program runs (`Runtime::set_page_transition`).
    fn own_page_transition(&mut self) {
        if self.page.nodes.is_empty() {
            return;
        }
        let Some(Value::VIdent(name)) = self.page.prop(NodeId::from_index(0), PropKey::PageTransitionProp) else { return };
        let name: &str = self.page.str(name);
        if self.page_transition_decls.iter().any(|decl| decl.name.as_deref() == Some(name)) {
            return;
        }
        if let Some(own) = own_page_transition(name) {
            self.used_text(own.file, own.text);
        }
    }

    /// Checks `page_transition=`, `page_item=` and `page_shared_as=` on
    /// every node, once the page's blocks are compiled.
    ///
    /// Refused: `page_transition=` off the page's root, or naming no
    /// block; a `page_item` inside another, whose turn the renderer
    /// would drop for the inner one's; a `page_shared_as=` that is no
    /// one word.
    fn check_page_transition_words(&mut self) {
        for index in 0..self.page.nodes.len() {
            let node: NodeId = NodeId::from_index(index);
            let line: u32 = self.page.nodes[index].line;
            if let Some(value) = self.page.prop(node, PropKey::PageTransitionProp) {
                let known: Vec<String> = self.page.page_transitions.iter().map(|t| self.page.str(t.name).to_string()).collect();
                match value {
                    _ if index != 0 => self.error_at(index, "G4011", line, "`page_transition=` goes on the page's root: it says how the whole page comes onto the screen and leaves it"),
                    Value::VIdent(name) if self.page.page_transitions.iter().any(|t| t.name == name) => {}
                    Value::VIdent(name) => {
                        let written: String = self.page.str(name).to_string();
                        let own: String = OWN_PAGE_TRANSITIONS.iter().map(|own| own.name).collect::<Vec<&str>>().join(", ");
                        let have: String = if known.is_empty() { format!("this page sees none: write one, `uses` the file that has it, or name one of gogo's own: {own}") } else { format!("this page sees {}; gogo's own are {own}", known.join(", ")) };
                        self.error_at(index, "G4011", line, format!("`page_transition={written}` names no `page_transition` block — {have}"));
                    }
                    _ => self.error_at(index, "G4011", line, "`page_transition=` takes the name of a `page_transition` block: `page_transition=slide`"),
                }
            }
            if let Some(value) = self.page.prop(node, PropKey::PageSharedAs) && !matches!(value, Value::VIdent(_)) {
                self.error_at(index, "G4011", line, "`page_shared_as=` takes a label of one word, the same on both pages: `page_shared_as=person_photo`");
            }
            if self.page.prop(node, PropKey::PageItem) == Some(Value::VBool(true)) {
                let mut above: NodeId = self.page.declared_parent(node);
                while above != NO_NODE {
                    if self.page.prop(above, PropKey::PageItem) == Some(Value::VBool(true)) {
                        self.error_at(index, "G4011", line, "a `page_item` inside another `page_item` — a box turns once; mark the outer box or the inner ones, not both");
                        break;
                    }
                    above = self.page.declared_parent(above);
                }
            }
        }
    }

    /// Refuses `<node>.<word>` where a step names no node: in an `each`,
    /// and in a slot of a `page_transition` (`slot`, when in one).
    fn error_node_in_bare_step(&mut self, slot: Option<SlotBuild>, step: &AstNode, path: &str, rest: &str) {
        match slot {
            Some(slot) if !slot.is_in_each => self.error_in(step.origin, "G4010", step.line, format!("`{path}`: a step of a slot names no node — a `page_transition` belongs to no page; write the property bare (`{rest}`) to move the whole page, or in `each page_item {{ }}` to move its marked boxes")),
            _ => self.error_in(step.origin, "G0062", step.line, format!("`{path}`: the `each` already names the target — write the property bare (`{rest}`)")),
        }
    }

    /// A header word (`duration_each`, `easing`) from the nearest scope.
    fn anim_num(scopes: &[&AstNode], key: &str) -> Option<f32> {
        scopes.iter().rev().find_map(|s| s.props.iter().find(|p| p.key == key).and_then(|p| p.value.as_num()))
    }

    /// Compiles one anim into flat tracks; returns the end time of the
    /// chain. `scope` = the widget instance the anim belongs to (`""` for a
    /// page anim): `rope.opacity` means that instance's `rope`, `self.`
    /// the instance's root.
    /// Compiles one `anim` declaration — header words, then the step
    /// chain, then the parked `after=` groups, then the double-pin fence.
    /// `compiled`/`stack` are shared across the whole decl table so a
    /// `play` can pull a later decl in early exactly once.
    fn compile_anim_decl(&mut self, i: usize, decls: &[(String, AstNode)], compiled: &mut Vec<bool>, stack: &mut Vec<String>) {
        let outer: u16 = self.enter_origin(decls[i].1.origin);
        self.compile_anim_decl_inner(i, decls, compiled, stack);
        self.origin = outer;
    }

    fn compile_anim_decl_inner(&mut self, i: usize, decls: &[(String, AstNode)], compiled: &mut Vec<bool>, stack: &mut Vec<String>) {
        if compiled[i] {
            return;
        }
        compiled[i] = true;
        let (scope, n) = &decls[i];
        let name = n.name.clone().unwrap_or_default();
        let full = if scope.is_empty() { name.clone() } else { format!("{scope}/{name}") };
        let anim = self.intern(&full);
        let mut head = AnimHead { anim, repeat: false, speed: 1.0 };
        // `anim think for=spark`: the anim plays the motion its Image's
        // picture holds.
        let picture_of: Option<AstProp> = n.props.iter().find(|p| p.key == "for").cloned();
        for p in &n.props {
            match p.key.as_str() {
                "for" => {}
                "duration_each" | "easing" | "autoreverse" if picture_of.is_some() => self.error_in(p.origin, "G4005", p.line, format!("`{}=` on an anim with `for=` — the picture's file holds its own times and curves; the header takes `repeat=forever` and `speed=`", p.key)),
                other if picture_of.is_some() && EASING_PARAM_KEYS.contains(&other) => self.error_in(p.origin, "G4005", p.line, format!("`{other}=` on an anim with `for=` — the picture's file holds its own times and curves; the header takes `repeat=forever` and `speed=`")),
                "repeat" => match p.value.as_ident() {
                    Some("forever") => head.repeat = true,
                    _ => self.error_in(p.origin, "G0066", p.line, "`repeat=` takes `forever` — a one-shot anim just omits it"),
                },
                "speed" => match p.value.as_num() {
                    Some(v) if v > 0.0 => head.speed = v,
                    _ => self.error_in(p.origin, "G0066", p.line, "`speed=` takes a number above 0"),
                },
                "duration" => self.error_in(p.origin, "G0066", p.line, "`duration=` on an anim header reads as the chain's total — write `duration_each=`"),
                "delay" => self.error_in(p.origin, "G0066", p.line, "`delay=` was retired — a pause in the chain is its own step (`then delay=0.3`), a shift is `offset=`"),
                "duration_each" | "easing" | "autoreverse" => {}
                other if EASING_PARAM_KEYS.contains(&other) => {}
                other => self.error_in(p.origin, "G0066", p.line, format!("an anim header takes `repeat=forever`, `speed=`, `duration_each=`, `easing=` (+ its parameters), `autoreverse=`, and `for=` with the name of an Image whose picture it plays — not `{other}`")),
            }
        }
        if n.props.iter().any(|p| p.key == "easing") {
            let props = n.props.clone();
            self.easing_spec(&props, n.line);
        }
        self.page.anim_heads.push(head);
        if let Some(of) = picture_of {
            self.picture_anim(anim, scope, n, &of);
            return;
        }
        stack.push(full);
        {
            let mut st = AnimSt { decls, compiled: &mut *compiled, stack: &mut *stack, names: HashSet::new(), ends: HashMap::new(), deferred: Vec::new(), each_of: None, slot: None, item: None };
            let scopes = vec![n];
            self.anim_chain(anim, scope, &n.children, &scopes, 0.0, &mut st);
            self.flush_deferred(anim, scope, &mut st);
        }
        stack.pop();
        self.double_pin_check(anim, n.line);
    }

    /// Lists the Images whose picture nothing plays, no `is_playing=` and no
    /// `anim … for=`, for the build's warning of those whose picture moves
    /// (`UnplayedPicture`). Refuses an Image that both play.
    ///
    /// Needed for the second because each has a clock of its own: the
    /// picture would jump back when the anim ends.
    fn check_played_pictures(&mut self) {
        for (image, says_is_playing) in std::mem::take(&mut self.image_lines) {
            let node: Option<NodeId> = image.node.as_deref().and_then(|name| self.page.find(name));
            let has_word: bool = says_is_playing || node.is_some_and(|node| self.node_whens[node].iter().any(|when| when.props.iter().any(|prop| prop.key == PropKey::IsPlaying)));
            let player: Option<(NodeId, StrId)> = node.and_then(|node| self.page.anims.iter().find(|t| t.node == node && self.page.str(t.channel) == crate::anim::PICTURE_TIME_LANE).map(|t| (node, t.anim)));
            match player {
                Some((node, anim)) if has_word => {
                    let (name, anim): (&str, &str) = (image.node.as_deref().unwrap_or(""), self.page.str(anim));
                    let message: String = format!("`{name}` has `is_playing=`, and `anim {anim}` plays its picture too — keep `is_playing=` for a picture that moves while it shows, or the anim for one that plays once or with other motion");
                    self.error_at(node.index(), "G4005", image.line, message);
                }
                None if !has_word => self.unplayed_pictures.push(image),
                _ => {}
            }
        }
    }

    /// Compiles `anim <name> for=<image>`: one track, the clock of the
    /// Image's picture (`PICTURE_TIME_LANE`), which a play runs for as
    /// long as the picture's file says.
    ///
    /// Needed because the motion is in the picture's file, which a
    /// page's compile never reads: the anim names who plays, and the
    /// runtime learns the length from its host.
    ///
    /// Refused: a `for=` that names no Image, and lines in the anim's
    /// body, which would move the page's boxes on the picture's clock.
    fn picture_anim(&mut self, anim: StrId, scope: &str, n: &AstNode, of: &AstProp) {
        let Some(node_name) = of.value.as_ident().map(str::to_string) else {
            self.error_in(of.origin, "G4005", of.line, "`for=` takes the name of an Image: `anim think for=spark`");
            return;
        };
        if !n.children.is_empty() {
            self.error_in(n.origin, "G4005", n.line, format!("an anim with `for=` has no lines of its own — it plays the motion in `{node_name}`'s picture; to move a box of the page too, write a second anim"));
        }
        let found: Option<NodeId> = if scope.is_empty() {
            self.page.find(&node_name).or_else(|| self.root_aliases.get(&node_name).and_then(|t| self.page.find(t)))
        } else {
            let scoped = format!("{scope}/{node_name}");
            self.page.find(&scoped).or_else(|| self.root_aliases.get(&scoped).and_then(|t| self.page.find(t))).or_else(|| self.page.find(&node_name))
        };
        let Some(node) = found else {
            self.error_in(of.origin, "G0060", of.line, format!("`for={node_name}`: no node named `{node_name}`"));
            return;
        };
        let kind: Kind = self.page.nodes[node].kind;
        if kind != Kind::Image {
            self.error_in(of.origin, "G4005", of.line, format!("`for={node_name}`: `{node_name}` is a {} — an anim with `for=` plays the motion in an Image's picture", kind_name(kind)));
            return;
        }
        let channel: StrId = self.intern(crate::anim::PICTURE_TIME_LANE);
        self.page.anims.push(AnimTrack { anim, node, channel, from_calc: Calc::NONE, to_calc: Calc::NONE, start_calc: Calc::NONE, from: Some(Value::VNum(0.0)), to: Value::VNum(0.0), start: 0.0, duration: 0.0, easing: NO_STR, current: false, autoreverse: false, from_percent: false, to_percent: false });
    }

    /// Emits the parked `after=` groups once their anchors have ends,
    /// iterating — an anchored group can itself be an anchor. What never
    /// resolves is a cycle (groups waiting on each other) or a name no
    /// group carries.
    fn flush_deferred(&mut self, anim: StrId, scope: &str, st: &mut AnimSt<'_, '_>) -> f32 {
        let mut end = 0.0f32;
        loop {
            if st.deferred.is_empty() {
                return end;
            }
            let pending = std::mem::take(&mut st.deferred);
            let mut progressed = false;
            for (step, sc, anchor, offset) in pending {
                match st.ends.get(&anchor).copied() {
                    Some(anchor_end) => {
                        progressed = true;
                        let mut scopes = sc.clone();
                        scopes.push(step);
                        let e = self.anim_chain(anim, scope, &step.children, &scopes, (anchor_end + offset).max(0.0), st);
                        if let Some(nm) = &step.name {
                            st.ends.insert(nm.clone(), e);
                        }
                        end = end.max(e);
                    }
                    None => st.deferred.push((step, sc, anchor, offset)),
                }
            }
            if !progressed {
                let stuck = std::mem::take(&mut st.deferred);
                for (step, _, anchor, _) in stuck {
                    if st.names.contains(&anchor) {
                        self.error_in(step.origin, "G0062", step.line, format!("`after={anchor}` cycle — groups waiting on each other never start; a group can't wait on itself, however indirectly"));
                    } else {
                        self.error_in(step.origin, "G0062", step.line, format!("`after={anchor}` names no group — `after=` anchors on a NAMED `group` in this anim"));
                    }
                }
                return end;
            }
        }
    }

    /// Refuses two steps that write `from=` on one property and run at the
    /// same time, and one property animated under two spellings.
    ///
    /// Needed because such a pair gives the property two start values at
    /// once: the two steps would fight on every frame they share. Two
    /// steps one after the other are fine (a blink): each starts at its
    /// own `from=` when its turn comes.
    fn double_pin_check(&mut self, anim: StrId, line: u32) {
        // (node, channel, start, end) of every step that writes `from=`.
        let mut pinned: Vec<(NodeId, StrId, f32, f32)> = Vec::new();
        let mut errs: Vec<String> = Vec::new();
        // GP40: `background` and `background.a` in one anim would both
        // own the (node, property) lane and fight — one spelling per
        // property per anim.
        let mut lanes: Vec<(NodeId, PropKey, bool)> = Vec::new();
        for t in self.page.anims.iter().filter(|t| t.anim == anim) {
            let w = self.page.str(t.channel);
            if Channel::parse(w).is_some() {
                continue;
            }
            let Some((key, alpha)) = prop_lane(w) else { continue };
            if lanes.iter().any(|(n, k, a)| *n == t.node && *k == key && *a != alpha) {
                let nm = self.page.str(self.page.nodes[t.node].name).to_string();
                let bw = w.strip_suffix(".a").unwrap_or(w);
                errs.push(format!("{nm} animates both the whole `{bw}` and `{bw}.a` — the lane has one writer; pick one spelling"));
            } else if !lanes.contains(&(t.node, key, alpha)) {
                lanes.push((t.node, key, alpha));
            }
        }
        for t in self.page.anims.iter().filter(|t| t.anim == anim) {
            if t.from.is_none() {
                continue;
            }
            let end: f32 = t.start + t.duration * if t.autoreverse { 2.0 } else { 1.0 };
            if pinned.iter().any(|(n, c, s, e)| *n == t.node && *c == t.channel && (*s == t.start || (*s < end && t.start < *e))) {
                let nm = self.page.str(self.page.nodes[t.node].name).to_string();
                let ch = self.page.str(t.channel).to_string();
                errs.push(format!("two steps that run at the same time both write `from=` on {nm}.{ch} — the property would start at two values at once"));
            }
            pinned.push((t.node, t.channel, t.start, end));
        }
        for e in errs {
            self.error("G0064", line, e);
        }
    }

    /// The shipped rule: `self` in an anim targets the node a style is
    /// applied to. A `transition … anim=X` carried to a wearer by a style
    /// (or written on the node) gets a per-wearer copy of X with the
    /// `self` lanes re-bound to that wearer; the original X keeps `self` =
    /// the file's root for code plays (GPAR86). Needed so the G4003
    /// two-writers fence — and the play itself — see the real target.
    fn bind_self_anims(&mut self) {
        if self.self_lanes.is_empty() {
            return;
        }
        let mut made: HashMap<(StrId, NodeId), StrId> = HashMap::new();
        for ti in 0..self.page.transitions.len() {
            let t = self.page.transitions[ti];
            if t.anim == NO_STR || t.node == NO_NODE || t.node >= NodeId::from_index(self.page.nodes.len()) {
                continue;
            }
            if !self.self_lanes.iter().any(|(a, _)| *a == t.anim) {
                continue;
            }
            let node = t.node;
            let new_id = match made.get(&(t.anim, node)) {
                Some(id) => *id,
                None => {
                    // A wearer with no name is told apart by its node
                    // number: with an empty prefix every such copy was
                    // called `/<anim>`, and one press played them all.
                    let wearer = match self.page.nodes[node].name {
                        NO_STR => format!("#{}", node.index()),
                        name => self.page.str(name).to_string(),
                    };
                    let full = format!("{wearer}/{}", self.page.str(t.anim));
                    let new_id = self.intern(&full);
                    if let Some(h) = self.page.anim_heads.iter().find(|h| h.anim == t.anim).copied() {
                        self.page.anim_heads.push(AnimHead { anim: new_id, ..h });
                    }
                    let src: Vec<(u32, AnimTrack)> = self.page.anims.iter().enumerate().filter(|(_, a)| a.anim == t.anim).map(|(i, a)| (i as u32, *a)).collect();
                    for (si, tr) in src {
                        let bound = if self.self_lanes.iter().any(|(a, i)| *a == t.anim && *i == si) { node } else { tr.node };
                        self.page.anims.push(AnimTrack { anim: new_id, node: bound, ..tr });
                    }
                    made.insert((t.anim, node), new_id);
                    new_id
                }
            };
            self.page.transitions[ti].anim = new_id;
        }
    }

    /// Every node's place in the order a reader meets the nodes in the
    /// file: a node before the nodes inside it, siblings top to bottom.
    ///
    /// Needed because the page stores a node AFTER the nodes inside it, so
    /// the stored order is not the file's: `each .Style` staggered its
    /// wearers in the stored order, and a nested menu popped its buttons
    /// in an order nobody wrote.
    ///
    /// Returns one number per node, indexed by the node's index; a smaller
    /// number comes first in the file.
    fn file_order(&self) -> Vec<u32> {
        let count: usize = self.page.nodes.len();
        let mut order: Vec<u32> = vec![u32::MAX; count];
        let mut next: u32 = 0;
        let mut stack: Vec<NodeId> = (0..count).rev().map(NodeId::from_index).filter(|n| self.page.nodes[*n].parent == NO_NODE).collect();
        while let Some(id) = stack.pop() {
            order[id.index()] = next;
            next += 1;
            stack.extend(self.page.children(id).rev());
        }
        order
    }

    /// Refuses a word an anim line does not take.
    ///
    /// Needed because a word nothing reads is dropped without a sign:
    /// `repeat=forever` on a step line was accepted and the anim played
    /// once.
    ///
    /// `takes` also lists the words another check on the same line answers
    /// with its own message, so a line gets one error per word.
    fn anim_line_words(&mut self, line: &AstNode, what: &str, takes: &[&str], takes_easing: bool, takes_text: &str) {
        for p in &line.props {
            let word: &str = p.key.as_str();
            if takes.contains(&word) || (takes_easing && (word == "easing" || EASING_PARAM_KEYS.contains(&word))) {
                continue;
            }
            if word == "repeat" {
                self.error_in(p.origin, "G0066", p.line, "`repeat=` goes on the anim's header line (`anim <name> repeat=forever { … }`) — a step plays once each time the anim runs");
            } else {
                self.error_in(p.origin, "G0066", p.line, format!("`{word}=` is not a word of {what} — it takes {takes_text}"));
            }
        }
    }

    fn anim_chain<'d>(&mut self, anim: StrId, scope: &str, items: &'d [AstItem], scopes: &[&'d AstNode], chain_start: f32, st: &mut AnimSt<'d, '_>) -> f32 {
        // `and` joins the previous step; `then` starts after the whole and-cluster.
        let mut cluster_start = chain_start;
        let mut cluster_end = chain_start;
        // A staggered `each` in this cluster: its length only exists at
        // play time, so a `then` waiting on the cluster is refused.
        let mut cluster_unwaitable = false;
        let mut first = true;
        for item in items {
            let AstItem::Node(step) = item else {
                if let AstItem::Assign { key, line, .. } = item {
                    // GPAR86: a set would snap with no track to play —
                    // it was skipped without a word before.
                    self.error("G0063", *line, format!("`{key} = …` in an anim — anims are journeys, not assignments; write `{key} from=…, to=…, duration=…`"));
                }
                continue;
            };
            let (word, connective, target) = match step.type_word.as_str() {
                "and" | "then" => {
                    // `then delay=0.2` has no step word: the prop names it.
                    let w = step.name.clone().unwrap_or_else(|| if step.props.iter().any(|p| p.key == "delay") { "delay".to_string() } else { String::new() });
                    (w, step.type_word.as_str(), step.args.first().and_then(|a| a.as_ident()).map(str::to_string))
                }
                other => (other.to_string(), "", step.name.clone()),
            };
            // `after=<group>` places a step by REFERENCE — instead of a
            // connective, never beside one (one placement per step).
            let has_after = step.props.iter().any(|p| p.key == "after");
            if !first && connective.is_empty() && !has_after {
                self.error_in(step.origin, "G0061", step.line, "every step after the first says when it runs: `and` or `then`");
            }
            if first && !connective.is_empty() {
                self.error_in(step.origin, "G0061", step.line, "the first step stands alone — no `and`/`then`");
            }
            if connective == "then" {
                if cluster_unwaitable {
                    self.error_in(step.origin, "G0062", step.line, "`then` here waits on a play-time length — an `each … stagger_by=` has no end until it plays, so nothing sequences after it (`and` beside it is fine: that shares its start)");
                }
                cluster_start = cluster_end;
                cluster_unwaitable = false;
            }
            if !has_after {
                first = false;
            }
            let mut scopes: Vec<&AstNode> = scopes.to_vec();
            let end = match word.as_str() {
                "group" => {
                    for p in &step.props {
                        match p.key.as_str() {
                            "duration" => self.error_in(p.origin, "G0066", p.line, "`duration=` on a group reads as the chain's total — write `duration_each=` (each step's default)"),
                            "delay" => self.error_in(p.origin, "G0066", p.line, "`delay=` was retired — a pause is its own step (`then delay=0.3`), a shift is `offset=`"),
                            _ => {}
                        }
                    }
                    self.anim_line_words(step, "a group", &["duration_each", "offset", "after", "autoreverse", "duration", "delay"], true, "`duration_each=`, `easing=` (+ its parameters), `offset=`, `after=`, `autoreverse=`");
                    if step.children.is_empty() {
                        self.error_in(step.origin, "G0062", step.line, "a group with no steps plays nothing — give it lanes or delete it");
                    }
                    // Group names are `after=` anchors: anim-flat, unique.
                    if let Some(name) = &target && !st.names.insert(name.clone()) {
                        self.error_in(step.origin, "G0062", step.line, format!("two groups named `{name}` — group names are `after=` anchors, unique within an anim"));
                    }
                    let offset = step.props.iter().find(|p| p.key == "offset").and_then(|p| p.value.as_num()).unwrap_or(0.0);
                    if let Some(anchor) = step.props.iter().find(|p| p.key == "after").and_then(|p| p.value.as_ident()).map(str::to_string) {
                        if !connective.is_empty() {
                            self.error_in(step.origin, "G0062", step.line, "a step is positional (`and`/`then`) or referenced (`after=<group>`) — never both; one placement per step");
                        }
                        // Anchors resolve after the whole chain (forward
                        // references are legal) — park it; the positional
                        // flow doesn't see referenced steps.
                        st.deferred.push((step, scopes.clone(), anchor, offset));
                        cluster_start
                    } else {
                        scopes.push(step);
                        let e = self.anim_chain(anim, scope, &step.children, &scopes, (cluster_start + offset).max(0.0), st);
                        if let Some(name) = &target {
                            st.ends.insert(name.clone(), e);
                        }
                        e
                    }
                }
                "delay" => {
                    self.anim_line_words(step, "a pause", &["delay"], false, "`delay=` only");
                    let d = step.props.iter().find(|p| p.key == "delay").and_then(|p| p.value.as_num()).unwrap_or(0.0);
                    if d < 0.0 {
                        self.error_in(step.origin, "G0062", step.line, "a pause can't be negative — overlapping a start is `offset=` on the shifted step");
                    }
                    cluster_start + d.max(0.0)
                }
                "each" if st.slot.is_some_and(|slot| !slot.is_in_each) => {
                    let (end, has_play_time_length): (f32, bool) = self.slot_each(step, target.as_deref(), &scopes, cluster_start, st);
                    cluster_unwaitable |= has_play_time_length;
                    end
                }
                "each" => {
                    if st.each_of.is_some() {
                        self.error_in(step.origin, "G0062", step.line, "eaches don't nest — one fan-out names the wearers, its body stays bare");
                        cluster_start
                    } else {
                        let stagger = step.props.iter().find(|p| p.key == "stagger_by").and_then(|p| p.value.as_num()).unwrap_or(0.0);
                        self.anim_line_words(step, "an `each`", &["stagger_by", "duration_each", "offset", "autoreverse", "after"], true, "`stagger_by=`, `duration_each=`, `easing=` (+ its parameters), `offset=`, `autoreverse=`");
                        if has_after {
                            self.error_in(step.origin, "G0062", step.line, "`after=` goes on `group` lines — wrap the each: `group <name> after=<anchor> { each … }`");
                        }
                        // `offset=` shifts the whole fan-out, as it shifts
                        // any other step.
                        let each_start: f32 = (cluster_start + step.props.iter().find(|p| p.key == "offset").and_then(|p| p.value.as_num()).unwrap_or(0.0)).max(0.0);
                        // The wearers: one node, `self`, or everyone
                        // wearing `.Style`, in file order.
                        let wearers: Vec<NodeId> = if let Some(style) = step.styles.first() {
                            match self.style_wearers.get(style) {
                                // The table holds them in the order the
                                // compiler stored the nodes; a stagger is
                                // read off the file.
                                Some(w) if !w.is_empty() => {
                                    let order: Vec<u32> = self.file_order();
                                    let mut w: Vec<NodeId> = w.clone();
                                    w.sort_by_key(|n| order[n.index()]);
                                    w
                                }
                                _ => {
                                    self.error_in(step.origin, "G0060", step.line, format!("`each .{style}`: no node wears that style — the fan-out would drive nothing"));
                                    Vec::new()
                                }
                            }
                        } else if let Some(nm) = &target {
                            let found = if nm == "self" {
                                if scope.is_empty() { if self.page.nodes.is_empty() { None } else { Some(NodeId::new(0)) } } else { self.page.find(scope) }
                            } else if scope.is_empty() {
                                self.page.find(nm).or_else(|| self.root_aliases.get(nm.as_str()).and_then(|t| self.page.find(t)))
                            } else {
                                let scoped = format!("{scope}/{nm}");
                                self.page.find(&scoped).or_else(|| self.root_aliases.get(&scoped).and_then(|t| self.page.find(t))).or_else(|| self.page.find(nm))
                            };
                            match found {
                                Some(id) => vec![id],
                                None => {
                                    self.error_in(step.origin, "G0060", step.line, format!("`each {nm}`: no node named `{nm}`"));
                                    Vec::new()
                                }
                            }
                        } else {
                            self.error_in(step.origin, "G0062", step.line, "`each` names its wearers — `each <node>` or `each .Style`");
                            Vec::new()
                        };
                        scopes.push(step);
                        let item_name: Option<&str> = self.each_item_name(step);
                        let mut end = each_start;
                        for (k, w) in wearers.iter().enumerate() {
                            // Each wearer's copy is its own little world:
                            // bare paths target the wearer, group names
                            // don't leak in or out.
                            let mut sub = AnimSt { decls: st.decls, compiled: &mut *st.compiled, stack: &mut *st.stack, names: HashSet::new(), ends: HashMap::new(), deferred: Vec::new(), each_of: Some(*w), slot: None, item: item_name.map(|name| EachItem { name, place: Some((k, wearers.len())) }) };
                            let e = self.anim_chain(anim, scope, &step.children, &scopes, each_start + k as f32 * stagger, &mut sub);
                            let e2 = self.flush_deferred(anim, scope, &mut sub);
                            end = end.max(e).max(e2);
                        }
                        if stagger > 0.0 {
                            cluster_unwaitable = true;
                        }
                        end
                    }
                }
                "play" => {
                    if st.slot.is_some() {
                        self.error_in(step.origin, "G4010", step.line, "`play` doesn't go in a slot of a `page_transition` — write the steps in the slot itself");
                        cluster_start
                    } else if st.each_of.is_some() {
                        self.error_in(step.origin, "G0062", step.line, "`play` doesn't go inside an each — its body is bare property lines for the wearers");
                        cluster_start
                    } else if let Some(pname) = &target {
                        self.anim_line_words(step, "a `play` step", &["offset", "after"], false, "`offset=` only");
                        if has_after {
                            self.error_in(step.origin, "G0062", step.line, "`after=` goes on `group` lines — wrap the step: `group <name> after=<anchor> { play … }`");
                        }
                        // `offset=` shifts the played anim's start, as it
                        // shifts any other step.
                        let play_start: f32 = (cluster_start + step.props.iter().find(|p| p.key == "offset").and_then(|p| p.value.as_num()).unwrap_or(0.0)).max(0.0);
                        // The decl table resolves the name (the widget
                        // scope's copy first); a not-yet-compiled target
                        // compiles on demand — forward references are
                        // legal, the stack breaks cycles.
                        let idx = st.decls.iter().position(|(sc, d)| sc == scope && d.name.as_deref() == Some(pname.as_str())).or_else(|| st.decls.iter().position(|(sc, d)| sc.is_empty() && d.name.as_deref() == Some(pname.as_str())));
                        match idx {
                            None => {
                                self.error_in(step.origin, "G0062", step.line, format!("`play {pname}`: unknown anim"));
                                cluster_start
                            }
                            Some(idx) => {
                                let (dscope, dnode) = &st.decls[idx];
                                let dname = dnode.name.clone().unwrap_or_default();
                                let full = if dscope.is_empty() { dname } else { format!("{dscope}/{dname}") };
                                if st.stack.contains(&full) {
                                    self.error_in(step.origin, "G0062", step.line, format!("play cycle: {} -> {full} — an anim can't wait on itself, however indirectly", st.stack.join(" -> ")));
                                    cluster_start
                                } else {
                                    if !st.compiled[idx] {
                                        self.compile_anim_decl(idx, st.decls, st.compiled, st.stack);
                                    }
                                    let played = self.intern(&full);
                                    let head = self.page.anim_heads.iter().find(|h| h.anim == played).map(|h| (h.repeat, h.speed));
                                    let picture_lane: StrId = self.intern(crate::anim::PICTURE_TIME_LANE);
                                    if self.page.anims.iter().any(|t| t.anim == played && t.channel == picture_lane) {
                                        self.error_in(step.origin, "G4005", step.line, format!("`play {pname}`: `{pname}` plays a picture for as long as the picture's file says — it can't be a step in a chain; play it by itself (`on:tap=play({pname})`)"));
                                        cluster_start
                                    } else if head.map(|(r, _)| r).unwrap_or(false) {
                                        self.error_in(step.origin, "G0062", step.line, format!("`play {pname}`: a `repeat=forever` anim never completes — it can't be a step in a chain"));
                                        cluster_start
                                    } else {
                                        // Inline the played anim's tracks at
                                        // this step's start, its `speed=`
                                        // folded in; internal group names
                                        // stay private (only lanes copy).
                                        let speed = head.map(|(_, sp)| sp).unwrap_or(1.0).max(0.001);
                                        let src: Vec<(u32, AnimTrack)> = self.page.anims.iter().enumerate().filter(|(_, t)| t.anim == played).map(|(i, t)| (i as u32, *t)).collect();
                                        let mut total = 0.0f32;
                                        for (si, t) in &src {
                                            total = total.max(t.start + t.duration * if t.autoreverse { 2.0 } else { 1.0 });
                                            let idx_new = self.page.anims.len() as u32;
                                            self.page.anims.push(AnimTrack { anim, start: play_start + t.start / speed, duration: t.duration / speed, ..*t });
                                            if self.self_lanes.iter().any(|(a, i)| *a == played && i == si) {
                                                self.self_lanes.push((anim, idx_new));
                                            }
                                        }
                                        play_start + total / speed
                                    }
                                }
                            }
                        }
                    } else {
                        self.error_in(step.origin, "G0062", step.line, "`play` names an anim — `play <name>`");
                        cluster_start
                    }
                }
                "key" => {
                    self.error_in(step.origin, "G0062", step.line, "`key` frames are children of a property line — `box.opacity { key t=0, v=0 }`");
                    cluster_start
                }
                path => {
                    // `slot.<name>.<motion word>` (GP32): a control's own
                    // anims may drive a slot region's MOTION channel
                    // (visual offsets; layout, and anything the value
                    // drives, has ONE writer — the driver). From outside
                    // a control its internals stay invisible (the widget
                    // rule), so the lane is refused there.
                    let slot_lane: Option<(String, String)> = if let Some(rest) = path.strip_prefix("slot.") {
                        if !self.widget_scopes.contains(scope) {
                            self.error_in(step.origin, "G0063", step.line, "`slot.` anim targets work only in a widget's OWN scoped anims — from outside, a widget's insides stay hidden");
                            continue;
                        }
                        match rest.split_once('.') {
                            None => {
                                self.error_in(step.origin, "G0063", step.line, "a slot lane names its slot: `slot.<name>.<motion word>`");
                                continue;
                            }
                            Some((_sname, ch)) if Channel::parse(ch).is_none() => {
                                self.error_in(step.origin, "G0063", step.line, format!("slot lanes use the MOTION channel — `{ch}` isn't a motion word; animate translate.x|translate.y|scale|rotate|opacity"));
                                continue;
                            }
                            Some((sname, ch)) => {
                                let full = format!("{scope}/{sname}");
                                if self.page.find(&full).map(|id| self.page.nodes[id].kind) != Some(Kind::Slot) {
                                    let slots: Vec<String> = self.page.nodes.iter().filter(|nd| nd.kind == Kind::Slot && nd.name != NO_STR).map(|nd| self.page.str(nd.name).to_string()).filter(|nm| nm.starts_with(&format!("{scope}/"))).map(|nm| nm.rsplit('/').next().unwrap_or_default().to_string()).collect();
                                    self.error_in(step.origin, "G0060", step.line, format!("`{path}`: no slot named `{sname}` in this widget{}", if slots.is_empty() { String::new() } else { format!(" — its slots: {}", slots.join(", ")) }));
                                    continue;
                                }
                                Some((full, ch.to_string()))
                            }
                        }
                    } else {
                        None
                    };
                    let (node_name, channel) = if let Some(sl) = slot_lane {
                        sl
                    } else {
                        match path.split_once('.') {
                            // Inside an `each` the fan-out names the target:
                            // paths stay BARE, a prefix is refused.
                            _ if st.each_of.is_some() && Channel::parse(path).is_some() => (String::new(), path.to_string()),
                            // A part of an Image's picture:
                            // `<image>.part.<id>.<word>`. The Image is
                            // checked below, once the node is known.
                            Some((n, rest)) if rest.starts_with("part.") => {
                                if crate::outlines::motion::PartWord::of_lane(rest).is_none() {
                                    self.error_in(step.origin, "G4007", step.line, format!("`{path}`: a part's word is `<image>.part.<id>.<word>`, with `<id>` the element's `id` in the SVG and `<word>` one of {PART_WORDS_LIST}"));
                                    continue;
                                }
                                let outer: u16 = self.enter_origin(step.origin);
                                let file: String = self.origin_file();
                                self.origin = outer;
                                self.part_words_written.push((rest.to_string(), step.line, file));
                                (n.to_string(), rest.to_string())
                            }
                            Some((n, rest)) if Channel::parse(rest).is_some() => {
                                if st.each_of.is_some() {
                                    self.error_node_in_bare_step(st.slot, step, path, rest);
                                    continue;
                                }
                                (n.to_string(), rest.to_string())
                            }
                            // GP40 prop lanes: `<node>.<prop word>[.a]` — any
                            // word a `transition` rule can move (checked below,
                            // once the node and its kind are known). Bare inside
                            // `each`, like the motion words.
                            Some((n, rest)) if prop_lane(rest).is_some() => {
                                if st.each_of.is_some() {
                                    self.error_node_in_bare_step(st.slot, step, path, rest);
                                    continue;
                                }
                                (n.to_string(), rest.to_string())
                            }
                            _ if st.each_of.is_some() && prop_lane(path).is_some() => (String::new(), path.to_string()),
                            _ => {
                                if path.ends_with(".modulate.a") || path == "modulate.a" {
                                    self.error_in(step.origin, "G0075", step.line, "`modulate.a` is a Godot engine word — write `opacity`");
                                } else if path.ends_with(".swing") || path == "swing" {
                                    self.error_in(step.origin, "G0063", step.line, "`swing` is gone — write `rotate.y`, and `pivot=0x0.5` on the node for a hinge on its left edge: `rotate.y` turns the node about its pivot");
                                } else if Channel::parse(path).is_some() || prop_lane(path).is_some() {
                                    self.error_in(step.origin, "G0063", step.line, format!("`{path}` needs a node: `<node>.{path}` (bare paths only inside `each`)"));
                                } else {
                                    self.error_in(step.origin, "G0063", step.line, format!("`{path}`: want `<node>.` + a motion word (`translate.x|translate.y|translate.z|scale|scale.x|scale.y|rotate|rotate.x|rotate.y|opacity`) or an animatable property word (`background`, `corner_radius`, `stop_1_color.a`…)"));
                                }
                                continue;
                            }
                        }
                    };
                    let found = if node_name.is_empty() {
                        st.each_of
                    } else if node_name == "self" {
                        if scope.is_empty() {
                            // Page scope: `self` is the file's root
                            // (GPAR86, the addon's reading).
                            if self.page.nodes.is_empty() { None } else { Some(NodeId::new(0)) }
                        } else {
                            self.page.find(scope)
                        }
                    } else if scope.is_empty() {
                        self.page.find(&node_name).or_else(|| self.root_aliases.get(&node_name).and_then(|t| self.page.find(t)))
                    } else {
                        let scoped = format!("{scope}/{node_name}");
                        self.page.find(&scoped).or_else(|| self.root_aliases.get(&scoped).and_then(|t| self.page.find(t))).or_else(|| self.page.find(&node_name))
                    };
                    let Some(node) = found else {
                        self.error_in(step.origin, "G0060", step.line, format!("`{path}`: no node named `{node_name}`{}", if node_name == "self" { " (`self` is the widget's root, inside a widget's own anim)" } else { "" }));
                        continue;
                    };
                    // GP40 prop lanes: the word must be one anims may
                    // drive (the `transition` list + live stops), `.a`
                    // needs a color word, and the target kind must take
                    // the word at all — the same kind-words table `when`
                    // responses answer to.
                    if channel.starts_with("part.") && self.page.nodes[node].kind != Kind::Image {
                        self.error_in(step.origin, "G4007", step.line, format!("`{path}`: `{node_name}` is a {:?} — a part is an element of an SVG, and only an `Image` shows one", self.page.nodes[node].kind));
                        continue;
                    }
                    let plane: Option<(PropKey, bool)> = if Channel::parse(&channel).is_some() { None } else { prop_lane(&channel) };
                    if let Some((key, alpha_only)) = plane {
                        let base_word = channel.strip_suffix(".a").unwrap_or(&channel).to_string();
                        if !crate::runtime::animatable(key) {
                            self.error_in(step.origin, "G0063", step.line, format!("`{base_word}` isn't an animatable word — anims move what `transition` rules move (colors, opacity, corner_radius, border_thickness, font_size, sizes, margins, paddings) plus the live stop family"));
                            continue;
                        }
                        if alpha_only && !key.is_color() {
                            self.error_in(step.origin, "G0063", step.line, format!("`.a` moves a color's alpha alone — `{base_word}` isn't a color word"));
                            continue;
                        }
                        if !self.check_prop_kind(&base_word, key, self.page.nodes[node].kind, step.line, false) {
                            continue;
                        }
                        // A stop lane names a DECLARED stop, as a `when`
                        // on it must: a lane on a stop past the `stops=`
                        // list would play and show nothing.
                        if let PropKey::StopColor(n) | PropKey::StopOffset(n) = key {
                            let count: usize = self.page.prop(node, PropKey::Stops).map_or(0, |v| self.page.list(v).len());
                            if n as usize > count {
                                self.error_in(step.origin, "G2005", step.line, format!("this gradient declares {count} stops — stop {n} names nothing"));
                                continue;
                            }
                        }
                    }
                    let num = |key: &str| step.props.iter().find(|p| p.key == key).and_then(|p| p.value.as_num());
                    if step.props.iter().any(|p| p.key == "delay") {
                        self.error_in(step.origin, "G0066", step.line, "`delay=` on a property line was retired — a pause is its own step (`then delay=0.3`), a shift is `offset=`");
                    }
                    if has_after {
                        self.error_in(step.origin, "G0062", step.line, "`after=` goes on `group` lines — wrap the step: `group <name> after=<anchor> { … }`");
                    }
                    // A style transition's `anim=` re-binds `self` lanes to
                    // each wearer (`bind_self_anims`) — remember which
                    // tracks were written as `self`.
                    let self_target = node_name == "self" && scope.is_empty();
                    let lane_mark = self.page.anims.len();
                    let channel_id = self.intern(&channel);
                    let keys: Vec<&AstNode> = step.children.iter().filter_map(|i| if let AstItem::Node(k) = i { Some(k) } else { None }).filter(|k| k.type_word == "key").collect();
                    if keys.is_empty() {
                        self.anim_line_words(step, "a property line", &["to", "from", "duration", "offset", "autoreverse", "delay", "after"], true, "`to=`, `from=`, `duration=`, `offset=`, `easing=` (+ its parameters), `autoreverse=`");
                    } else {
                        self.anim_line_words(step, "a property line with `key` children", &["offset", "autoreverse", "duration", "to", "delay", "after"], false, "`offset=` and `autoreverse=`; each `key` carries its own `t=`, `v=`, `easing=`, `jump=`");
                    }
                    scopes.push(step);
                    let autoreverse = scopes.iter().rev().find_map(|s| s.props.iter().find(|p| p.key == "autoreverse").map(|p| p.value == AstValue::Bool(true))).unwrap_or(false);
                    if !keys.is_empty() {
                        if let Some((key, false)) = plane && key.is_color() {
                            self.error_in(step.origin, "G0064", step.line, "`key` children carry numbers — a color lane spells its segments as chained steps (`then <node>.background to=…`)");
                            continue;
                        }
                        if num("duration").is_some() {
                            self.error_in(step.origin, "G0064", step.line, "`duration=` beside `key` children — the keys own the timeline; the last key's `t` is the length");
                        }
                        if step.props.iter().any(|p| p.key == "to") {
                            self.error_in(step.origin, "G0064", step.line, "`to=` beside `key` children — the keys own the values");
                        }
                        // `key t=, v=, easing=, jump=true` children own the
                        // timeline: one track per segment between keys. A
                        // `jump` key HOLDS the previous value until its own
                        // `t`, then snaps; a first key past t=0 glides from
                        // the live value; a first key at t=0 is pinned from
                        // play start.
                        // `offset=` shifts the whole keyed line, as it shifts any
                        // other step.
                        let key_start: f32 = (cluster_start + num("offset").unwrap_or(0.0)).max(0.0);
                        let key_num = |k: &AstNode, key: &str| k.props.iter().find(|p| p.key == key).and_then(|p| p.value.as_num());
                        let mut parsed: Vec<(f32, f32, bool, StrId)> = Vec::new();
                        for k in &keys {
                            self.anim_line_words(k, "a `key` line", &["t", "v", "jump"], true, "`t=`, `v=`, `easing=` (+ its parameters), `jump=`");
                            let t = key_num(k, "t").unwrap_or(0.0);
                            let v = key_num(k, "v").unwrap_or(0.0);
                            let jump = k.props.iter().any(|p| p.key == "jump" && p.value == AstValue::Bool(true));
                            let easing = if k.props.iter().any(|p| p.key == "easing") { self.easing_spec(&k.props, k.line).unwrap_or(NO_STR) } else { NO_STR };
                            parsed.push((t, v, jump, easing));
                        }
                        let mut prev: Option<(f32, f32)> = None;
                        let mut end = key_start;
                        for (t, v, jump, easing) in parsed.iter().copied() {
                            let (from, start, duration) = match prev {
                                Some((pt, _)) => (None, if jump { key_start + t } else { key_start + pt }, if jump { 0.0 } else { t - pt }),
                                None if t <= 0.0 => (Some(v), key_start, 0.0),
                                None => (None, if jump { key_start + t } else { key_start }, if jump { 0.0 } else { t }),
                            };
                            self.page.anims.push(AnimTrack { anim, node, channel: channel_id, from: from.map(Value::VNum), to: Value::VNum(v), start, duration, easing, current: false, autoreverse: false, from_percent: false, to_percent: false, from_calc: Calc::NONE, to_calc: Calc::NONE, start_calc: Calc::NONE });
                            end = start + duration;
                            prev = Some((t, v));
                        }
                        if autoreverse {
                            // Out and back: the keys mirrored after the last
                            // one, each return segment with its outbound easing.
                            let lane = parsed.last().map(|k| k.0).unwrap_or(0.0);
                            if parsed.first().map(|k| k.0 > 0.0).unwrap_or(true) {
                                self.error_in(step.origin, "G0062", step.line, "`autoreverse=true` on a keyed line needs a key at t=0 to return to");
                            }
                            for i in (0..parsed.len().saturating_sub(1)).rev() {
                                let (t0, v0, _, _) = parsed[i];
                                let (t1, _, jump, easing) = parsed[i + 1];
                                let (start, duration) = if jump { (key_start + 2.0 * lane - t0, 0.0) } else { (key_start + 2.0 * lane - t1, t1 - t0) };
                                self.page.anims.push(AnimTrack { anim, node, channel: channel_id, from: None, to: Value::VNum(v0), start, duration, easing, current: false, autoreverse: false, from_percent: false, to_percent: false, from_calc: Calc::NONE, to_calc: Calc::NONE, start_calc: Calc::NONE });
                                end = end.max(start + duration);
                            }
                        }
                        if self_target {
                            for i in lane_mark..self.page.anims.len() {
                                self.self_lanes.push((anim, i as u32));
                            }
                        }
                        cluster_end = cluster_end.max(end);
                        continue;
                    }
                    // A whole-value prop lane's endpoints go through the
                    // general value reader, so palette words and mode
                    // pairs spell the same as anywhere; motion channels
                    // and `.a` lanes stay numbers.
                    let value_key: Option<PropKey> = match plane {
                        Some((key, false)) => Some(key),
                        _ => None,
                    };
                    let from_ast = step.props.iter().find(|p| p.key == "from").map(|p| (p.value.clone(), p.line));
                    // A lane that moves a whole value (a color) takes no
                    // calculation: its ends are colors, or words.
                    if value_key.is_some() && step.props.iter().any(|p| matches!(p.key.as_str(), "from" | "to") && p.value.is_calculation()) {
                        self.error_in(step.origin, "G0091", step.line, format!("`{path}`: a calculation is a number — this line moves a whole value, so its `from=` and `to=` are written out"));
                        continue;
                    }
                    let mut from_calc: Calc = Calc::NONE;
                    let (from, current): (Option<Value>, bool) = match &from_ast {
                        Some((v, _)) if v.as_ident() == Some("current") => (None, true),
                        Some((v, line)) => match value_key {
                            Some(key) => (Some(self.value(v, *line, Some(key))), false),
                            None if v.is_calculation() || matches!(v, AstValue::Ref { .. }) => match self.step_number(step, "from", st.item) {
                                Some((number, calc)) => {
                                    from_calc = calc;
                                    (Some(Value::VNum(number)), false)
                                }
                                None => continue,
                            },
                            None => (v.as_num().map(Value::VNum), false),
                        },
                        None => (None, false),
                    };
                    // `from=-100%` / `to=100%`: a fraction of the node's own
                    // box, translate lanes only — a percent of a scale, a
                    // rotation or an opacity has no axis to measure.
                    let to_ast = step.props.iter().find(|p| p.key == "to").map(|p| (p.value.clone(), p.line));
                    let is_percent = |v: &Option<(AstValue, u32)>| matches!(v, Some((AstValue::Num { unit, .. }, _)) if unit == "%");
                    let from_percent: bool = is_percent(&from_ast);
                    let to_percent: bool = is_percent(&to_ast);
                    if (from_percent || to_percent) && !(channel == "translate.x" || channel == "translate.y") {
                        self.error_in(step.origin, "G0064", step.line, format!("`{path}`: a `%` value is a fraction of the node's own box — only `translate.x` (of its width) and `translate.y` (of its height) take one"));
                        continue;
                    }
                    let mut to_calc: Calc = Calc::NONE;
                    let to: Value = match (&to_ast, value_key) {
                        (Some((v, line)), Some(key)) => self.value(v, *line, Some(key)),
                        (Some((v, _)), None) if v.is_calculation() || matches!(v, AstValue::Ref { .. }) => match self.step_number(step, "to", st.item) {
                            Some((number, calc)) => {
                                to_calc = calc;
                                Value::VNum(number)
                            }
                            None => continue,
                        },
                        (Some((v, _)), None) => match v.as_num() {
                            Some(n) => Value::VNum(n),
                            None => {
                                self.error_in(step.origin, "G0064", step.line, format!("`{path}` takes a number `to=`"));
                                continue;
                            }
                        },
                        (None, _) => {
                            self.error_in(step.origin, "G0064", step.line, format!("`{path}` needs `to=`"));
                            continue;
                        }
                    };
                    let Some(duration) = num("duration").or_else(|| Self::anim_num(&scopes, "duration_each")) else {
                        self.error_in(step.origin, "G0064", step.line, format!("`{path}` has no length — write `duration=` on the line or `duration_each=` on an enclosing group or the anim header"));
                        continue;
                    };
                    // The nearest scope that names an easing supplies it, with
                    // the parameter words written beside it there.
                    let easing = match scopes.iter().rev().find(|s| s.props.iter().any(|p| p.key == "easing")) {
                        Some(scope) => {
                            let props = scope.props.clone();
                            self.easing_spec(&props, step.line).unwrap_or(NO_STR)
                        }
                        None => NO_STR,
                    };
                    // An `offset=` worked out for each item is added when
                    // the anim starts: how long the step's cluster lasts
                    // is not known here, so no `then` waits for it.
                    let (offset, start_calc): (f32, Calc) = if step.props.iter().any(|p| p.key == "offset") {
                        match self.step_number(step, "offset", st.item) {
                            Some(worked) => worked,
                            None => continue,
                        }
                    } else {
                        (0.0, Calc::NONE)
                    };
                    cluster_unwaitable |= start_calc != Calc::NONE;
                    let start = (cluster_start + offset).max(0.0);
                    self.page.anims.push(AnimTrack { anim, node, channel: channel_id, from, to, start, duration, easing, current, autoreverse, from_percent, to_percent, from_calc, to_calc, start_calc });
                    if self_target {
                        for i in lane_mark..self.page.anims.len() {
                            self.self_lanes.push((anim, i as u32));
                        }
                    }
                    start + if autoreverse { 2.0 * duration } else { duration }
                }
            };
            cluster_end = cluster_end.max(end);
        }
        cluster_end
    }

    /// The name an `arrangement` line declares, of the page or of a
    /// widget; `None` when the line was refused (no name, a reserved
    /// word, a state word).
    fn arrangement_name(&mut self, n: &AstNode) -> Option<String> {
        let Some(name) = n.name.clone() else {
            // `base` and `any` are values wherever they stand, so the
            // parser never reads one of them as the name.
            match n.args.first().and_then(AstValue::as_ident) {
                Some("base") => self.error_in(n.origin, "G0032", n.line, "`base` is reserved — it is the page as the file writes it, with no arrangement on"),
                Some("any") => self.error_in(n.origin, "G0032", n.line, "`any` is reserved — in a `transition` it stands for every arrangement"),
                _ => self.error_in(n.origin, "G0031", n.line, "`arrangement` needs a name"),
            }
            return None;
        };
        if name == "base" || name == "any" {
            self.error_in(n.origin, "G0032", n.line, format!("`{name}` is reserved"));
            return None;
        }
        // A state word as an arrangement name would make `when held`
        // two things (GPAR93, the addon's fence).
        if matches!(name.as_str(), "held" | "hovered" | "focused" | "focus_within" | "selected" | "disabled" | "opened" | "leaf" | "menu_opened" | "maximized" | "pressed" | "hover" | "focus" | "checked" | "dragging") {
            self.error_in(n.origin, "G0032", n.line, format!("`{name}` is a state word — an arrangement cannot wear it (`when {name}` must mean one thing)"));
            return None;
        }
        // Arrangements declare NAMES, nothing else — poses go in
        // `when <name> { }` blocks (GPAR93).
        if !n.props.is_empty() || !n.children.is_empty() {
            self.error_in(n.origin, "G0032", n.line, format!("`arrangement {name}` declares a name, nothing else — poses go in a `when {name} {{ … }}` block"));
        }
        Some(name)
    }

    fn arrangement(&mut self, n: &AstNode) {
        let Some(name) = self.arrangement_name(n) else { return };
        let id = self.intern(&name);
        if self.page.arrangements.contains(&id) {
            self.error_in(n.origin, "G0033", n.line, format!("arrangement `{name}` is declared twice"));
        }
        // An arrangement the build knew goes into the build's place for
        // it, so the number program's code holds still names it.
        match self.built_arrangements.iter().position(|built| *built == id) {
            Some(place) if self.page.arrangements[place] == NO_STR => self.page.arrangements[place] = id,
            _ => self.page.arrangements.push(id),
        }
    }

    /// The place of `word` in `Page::widget_arrangement_names` when it
    /// is an arrangement of the widget whose body is being built.
    fn own_arrangement(&self, word: &str) -> Option<ArrangementId> {
        let scope: &ArrangementScope = self.arrangement_scopes.last()?;
        scope.names.iter().position(|name| name == word).map(|at| ArrangementId::from_index(scope.first as usize + at))
    }

    /// The place that stands for `go(base)` of the widget whose body is
    /// being built (the one after its last arrangement name); `None` when
    /// that widget declares no arrangement, or no body is being built.
    fn own_base(&self) -> Option<ArrangementId> {
        let scope: &ArrangementScope = self.arrangement_scopes.last()?;
        if scope.names.is_empty() { None } else { Some(ArrangementId::from_index(scope.first as usize + scope.names.len())) }
    }

    /// The arrangement the instance `n` starts in: the one its placement
    /// line names with `arrangement=`, which must be one its widget
    /// declares (G5015); `BASE` when the line names none, or `base`.
    /// `first` and `names` are the widget's run
    /// (`widget_arrangement_run`).
    ///
    /// Needed so the file that places a widget says how that instance
    /// stands when the page is made (`SmallColorPicker bar
    /// arrangement=upright`): no other line of that file names a widget's
    /// arrangement.
    fn placement_start(&mut self, n: &AstNode, first: u32, names: &[String]) -> ArrangementId {
        let Some(p) = n.props.iter().find(|p| p.key == PLACEMENT_START) else { return BASE };
        let Some(word) = p.value.as_ident() else {
            self.error_in(p.origin, "G5015", p.line, format!("`arrangement=` names one of `{}`'s own arrangements by its bare name (got `{}`)", n.type_word, spell(&p.value)));
            return BASE;
        };
        if word == "base" {
            return BASE;
        }
        if let Some(at) = names.iter().position(|name| name == word) {
            return ArrangementId::from_index(first as usize + at);
        }
        let declared: Vec<&str> = names.iter().map(String::as_str).filter(|name| !name.is_empty()).collect();
        let message: String = if declared.is_empty() {
            format!("`arrangement={word}`: `{}` declares no arrangement — the word starts an instance in one of its widget's own (`arrangement <name>` beside the widget's body)", n.type_word)
        } else {
            let hint: String = match nearest_word(word, &declared) {
                Some(near) => format!("did you mean `{near}`?"),
                None => format!("its arrangements: {}", declared.iter().map(|d| format!("`{d}`")).collect::<Vec<String>>().join(", ")),
            };
            format!("`arrangement={word}` names no arrangement of `{}` — {hint}", n.type_word)
        };
        self.error_in(p.origin, "G5015", p.line, message);
        BASE
    }

    /// Where `widget`'s arrangement names sit in
    /// `Page::widget_arrangement_names`: the first place, and the names
    /// in the order they sit there. They are written there the first
    /// time the page uses the widget. No names for a widget that
    /// declares none.
    ///
    /// The order is the one `declared` has (the file's), except in a hot
    /// reload: there a name the build knew keeps the build's place, a
    /// place whose name the file no longer declares holds the empty
    /// name, and new names come after.
    fn widget_arrangement_run(&mut self, widget: &str, declared: &[String]) -> (u32, Vec<String>) {
        if declared.is_empty() {
            return (0, Vec::new());
        }
        if let Some(run) = self.widget_arrangement_runs.get(widget) {
            return run.clone();
        }
        let widget_id: StrId = self.intern(widget);
        let mut names: Vec<String> = Vec::new();
        if let Some((_, built)) = self.built_widget_arrangements.iter().find(|(w, _)| *w == widget_id) {
            for id in built {
                let word: &str = self.page.str(*id);
                names.push(if declared.iter().any(|d| d == word) { word.to_string() } else { String::new() });
            }
        }
        for name in declared {
            if !names.contains(name) {
                names.push(name.clone());
            }
        }
        let first: u32 = self.page.widget_arrangement_names.len() as u32;
        for name in &names {
            let id: StrId = if name.is_empty() { NO_STR } else { self.intern(name) };
            self.page.widget_arrangement_names.push(id);
        }
        // The place after the run holds no name: an `Action` uses it for
        // `go(base)` of this widget.
        self.page.widget_arrangement_names.push(NO_STR);
        self.widget_arrangement_runs.insert(widget.to_string(), (first, names.clone()));
        (first, names)
    }

    /// Writes the names of one instance's own copies of the anims its
    /// widget declares into `Page::widget_anim_names`, for the instance
    /// whose body is being built.
    ///
    /// Needed so `Runtime::play_in` finds the copy an instance plays
    /// with no name put together at run time.
    ///
    /// The order is the one `declared` has (the file's), except in a hot
    /// reload: there an anim the build knew keeps the build's place, a
    /// place whose anim the file no longer declares holds no name, and
    /// new anims come after.
    ///
    /// Returns the run as (first place, count); a count of 0 for a widget
    /// that declares no anim.
    fn widget_anim_run(&mut self, widget: &str, declared: &[AstNode]) -> (u32, u32) {
        if declared.is_empty() {
            return (0, 0);
        }
        let order: Vec<String> = match self.widget_anim_orders.get(widget) {
            Some(order) => order.clone(),
            None => {
                let widget_id: StrId = self.intern(widget);
                let mut order: Vec<String> = Vec::new();
                if let Some((_, built)) = self.built_widget_anims.iter().find(|(w, _)| *w == widget_id) {
                    for name in built {
                        order.push(if declared.iter().any(|d| d.name.as_deref() == Some(name.as_str())) { name.clone() } else { String::new() });
                    }
                }
                for name in declared.iter().filter_map(|d| d.name.as_ref()) {
                    if !order.contains(name) {
                        order.push(name.clone());
                    }
                }
                self.widget_anim_orders.insert(widget.to_string(), order.clone());
                order
            }
        };
        let instance: String = self.prefix.join("/");
        let first: u32 = self.page.widget_anim_names.len() as u32;
        for name in &order {
            let copy: StrId = if name.is_empty() { NO_STR } else { self.intern(&format!("{instance}/{name}")) };
            self.page.widget_anim_names.push(copy);
        }
        (first, order.len() as u32)
    }

    /// `any` / `base` / a state / an arrangement name.
    fn endpoint(&mut self, word: &str, line: u32, node: NodeId) -> Option<Option<State>> {
        if word == "any" {
            return Some(None);
        }
        if word == "base" {
            return Some(Some(State::Arrangement(BASE)));
        }
        self.state_from_word(word, line, node == NO_NODE).map(Some)
    }

    fn transition(&mut self, n: &AstNode, node: NodeId) -> Transition {
        let outer: u16 = self.enter_origin(n.origin);
        let t: Transition = self.transition_inner(n, node);
        self.origin = outer;
        t
    }

    fn transition_inner(&mut self, n: &AstNode, node: NodeId) -> Transition {
        let mut t = Transition { node, from: None, to: None, duration: 0.0, easing: NO_STR, anim: NO_STR, line: n.line };
        if is_property_transition(n) {
            self.error_in(n.origin, "G3007", n.line, "a property transition sits at the file's top level, naming its node — `transition commandBar.opacity duration=0.4` (inside a block, `transition` times state changes)");
            return t;
        }
        // A rule is one line. Words inside braces were never read, so the
        // rule timed nothing.
        if !n.children.is_empty() {
            self.error_in(n.origin, "G0034", n.line, "a transition rule is one line — write its words on the line (`transition base -> edit duration=0.25`), not in a `{ }` block");
        }
        // One arrow, one endpoint each side. A lone endpoint used to read
        // as `s -> any` and `-> held` as `any -> held`, silently (GPAR23).
        let ends: Vec<&str> = n.args.iter().filter_map(|a| a.as_ident()).collect();
        if ends.len() > 1 || n.arrows.len() > 1 {
            self.error_in(n.origin, "G0034", n.line, "a transition rule is `transition A -> B` — one arrow, one endpoint each side (`any` is the wildcard)");
        }
        match (ends.first(), n.arrows.first()) {
            (Some(from), None) => self.error_in(n.origin, "G0034", n.line, format!("`transition {from}`: an endpoint needs the arrow — `{from} -> any` (leaving) or `any -> {from}` (entering)")),
            (None, Some(to)) => self.error_in(n.origin, "G0034", n.line, format!("`transition -> {to}`: say where from — `any -> {to}`")),
            _ => {}
        }
        if let Some(from) = n.args.first().and_then(|a| a.as_ident()) && let Some(f) = self.endpoint(from, n.line, node) {
            t.from = f;
        }
        if let Some(to) = n.arrows.first() && let Some(tt) = self.endpoint(to, n.line, node) {
            t.to = tt;
        }
        // `base` across from one of a widget's own arrangements is that
        // instance with no arrangement on, not the page's `base`.
        if matches!(t.from, Some(State::WidgetArrangement(_))) && t.to == Some(State::Arrangement(BASE)) {
            t.to = Some(State::WidgetArrangement(BASE));
        }
        if matches!(t.to, Some(State::WidgetArrangement(_))) && t.from == Some(State::Arrangement(BASE)) {
            t.from = Some(State::WidgetArrangement(BASE));
        }
        // One end an arrangement of the widget and the other a state or
        // a word of the page: no flip goes from one to the other, so the
        // rule would time nothing.
        if let (Some(from), Some(to)) = (t.from, t.to) && matches!(from, State::WidgetArrangement(_)) != matches!(to, State::WidgetArrangement(_)) {
            self.error_in(n.origin, "G0034", n.line, format!("`transition {} -> {}` times nothing — both ends are arrangements of the widget (a name, `base` or `any`), or neither is", from.word(&self.page), to.word(&self.page)));
        }
        for p in &n.props {
            match p.key.as_str() {
                "duration" => t.duration = p.value.as_num().unwrap_or(0.0),
                "easing" => t.easing = self.easing_spec(&n.props, p.line).unwrap_or(NO_STR),
                // The lookup `play(…)` uses: the enclosing widget instance's
                // own anim first, then the page's, and an unknown name is
                // refused. Needed because an instance's anim is stored as
                // `<instance>/<name>`: the bare word named nothing, so a
                // widget's own press rule played nothing.
                "anim" => t.anim = self.anim_ref(p.value.as_ident().unwrap_or(""), p.line),
                other if EASING_PARAM_KEYS.contains(&other) => {}
                other => self.error_in(p.origin, "G0034", p.line, format!("`transition` takes duration=, easing= (+ its parameters), anim= — not `{other}`")),
            }
        }
        t
    }

    fn state_from_word(&mut self, word: &str, line: u32, top_level: bool) -> Option<State> {
        Some(match word {
            "held" => State::Held,
            "hovered" => State::Hovered,
            "focused" => State::Focused,
            "focus_within" => State::FocusWithin,
            "selected" => State::Selected,
            "disabled" => State::StateDisabled,
            "opened" => State::Opened,
            "leaf" => State::Leaf,
            "menu_opened" => State::MenuOpened,
            // An arrangement of the widget whose body this line is in.
            // It comes before the page's: a name the widget declares
            // means the widget's in its own body, whatever the page
            // that uses the widget declares.
            _ if self.own_arrangement(word).is_some() => State::WidgetArrangement(self.own_arrangement(word).unwrap_or(BASE)),
            // The enclosing control's own words come before the respell
            // aliases: a declared `state dragging` IS that control's
            // state (GPAR116), not a misspelling of `held`.
            _ if self.custom_state_stack.iter().any(|l| l.iter().any(|s| s == word)) => {
                let id = self.intern(word);
                State::Custom(id)
            }
            "pressed" | "hover" | "focus" | "checked" | "dragging" => {
                let want = match word {
                    "pressed" | "dragging" => "held",
                    "hover" => "hovered",
                    "focus" => "focused",
                    _ => "selected",
                };
                self.error("G0035", line, format!("`{word}` is spelled `{want}`"));
                return None;
            }
            _ if word.starts_with("screen.") => {
                let name = &word["screen.".len()..];
                if SCREEN_ORIENTATIONS.contains(&name) {
                    let id = self.intern(name);
                    State::ScreenOrientation(id)
                } else if SCREEN_CLASSES.contains(&name) {
                    let id = self.intern(name);
                    State::ScreenClass(id)
                } else {
                    self.error("G0036", line, format!("unknown screen word `{word}` — the classes are {}; the orientations are {}", SCREEN_CLASSES.join(", "), SCREEN_ORIENTATIONS.join(", ")));
                    return None;
                }
            }
            _ => {
                let id = self.page.strings.iter().position(|s| s == word).map(StrId::from_index);
                match id.and_then(|id| self.page.arrangements.iter().position(|a| *a == id)) {
                    Some(i) => State::Arrangement(ArrangementId::from_index(i)),
                    None => {
                        // The widget with the lowest name, so the
                        // message is the same in every build.
                        let of_widget: Option<String> = self.widgets.iter().filter(|(_, def)| def.arrangements.iter().any(|a| a == word)).map(|(name, _)| name.clone()).min();
                        let hint = if let Some(widget) = of_widget {
                            format!("`{word}` is an arrangement of `{widget}`: each instance is in its own, and only `{widget}`'s body answers it (`when {word} {{ … }}` there); code sets it with `Runtime::go_in`")
                        } else if top_level {
                            let pool: Vec<String> = self.page.arrangements.iter().map(|a| self.page.str(*a).to_string()).collect();
                            let s = suggest(word, &pool);
                            if s.is_empty() { "declare it with `arrangement <name>` first".to_string() } else { s }
                        } else {
                            "built-ins are held, hovered, focused, focus_within, selected, disabled, screen.<class>".to_string()
                        };
                        self.error("G0036", line, format!("unknown state `{word}` — {hint}"));
                        return None;
                    }
                }
            }
        })
    }

    /// The condition of a `when`: one word, or a composed pair
    /// (`when large screen.lotsOfSpace`, `when screen.landscape
    /// screen.lotsOfSpace`) that holds only while BOTH do.
    fn state_word(&mut self, n: &AstNode, top_level: bool) -> Option<State> {
        let Some(word) = n.name.clone() else {
            self.error_in(n.origin, "G0037", n.line, "`when` needs a state");
            return None;
        };
        let conditions: Vec<&str> = n.args.iter().filter_map(|a| a.as_ident()).collect();
        if conditions.len() > 1 {
            self.error_in(n.origin, "G0038", n.line, format!("a `when` composes at most two conditions — `{}` is a third; conditions AND (the block holds only while ALL hold): `when <arrangement> screen.<class>` / `when screen.<orientation> screen.<class>`. If two screen words meant EITHER-OR (this class or that one), say the axis they share: `screen.landscape` / `screen.portrait`", conditions[1]));
            return None;
        }
        let first = self.state_from_word(&word, n.line, top_level)?;
        let second = conditions.first().map(|s| s.to_string());
        let Some(second) = second else { return Some(first) };
        let second_state = self.state_from_word(&second, n.line, top_level)?;
        match (first, second_state) {
            (State::Arrangement(a), State::ScreenClass(w)) | (State::Arrangement(a), State::ScreenOrientation(w)) => Some(State::ArrangementScreen(a, w)),
            (State::WidgetArrangement(a), State::ScreenClass(w)) | (State::WidgetArrangement(a), State::ScreenOrientation(w)) => Some(State::WidgetArrangementScreen(a, w)),
            (State::ScreenOrientation(o), State::ScreenClass(c)) => Some(State::ScreenPair(o, c)),
            _ => {
                self.error_in(n.origin, "G0038", n.line, format!("`when {word} {second}`: a composed condition is `<arrangement> screen.<class|orientation>` or `screen.<orientation> screen.<class>`"));
                None
            }
        }
    }

    // ----- values ---------------------------------------------------------

    fn prop_key(&mut self, key: &str) -> PropKey {
        PropKey::from_word(key).unwrap_or_else(|| PropKey::Other(self.intern(key)))
    }

    /// The colors the file's words stand for, in the theme with no variant
    /// on: each `$value` that is a color, and each word of the palette as the
    /// `theme` blocks changed it.
    fn color_names(&self) -> ColorNames {
        let values = self.page.theme.iter().filter(|entry| entry.variant == NO_STR).filter_map(|entry| match crate::runtime::deref(&self.page, NO_STR, entry.value) {
            Value::VColor(color) => Some((self.page.str(entry.name).to_string(), color)),
            _ => None,
        });
        let words = self.palette.keys().chain(self.palette_links.keys()).chain(self.mode_palette.keys()).map(String::as_str).chain(PALETTE_ALIASES.iter().map(|(alias, _)| *alias));
        let words: HashSet<&str> = words.collect();
        ColorNames { values: values.collect(), words: words.into_iter().filter_map(|word| Some((word.to_string(), self.palette_lookup(word, false)?))).collect() }
    }

    /// A palette word's bytes for one mode, following override links and
    /// aliases at USE time — so `theme { red = X }` moves `danger` too
    /// (GPAR88). Dark reads the `theme dark { }` overrides first and falls
    /// back to the light chain; `text_muted`'s light half is the alias
    /// `gray` (the addon's rule), its dark half the mode table's.
    fn palette_lookup(&self, word: &str, dark: bool) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        let mut cur = word;
        for _ in 0..16 {
            if dark {
                if let Some(next) = self.palette_links_dark.get(cur) {
                    cur = next;
                    continue;
                }
                if let Some(&c) = self.palette_dark.get(cur) {
                    return Some(c);
                }
            }
            if let Some(next) = self.palette_links.get(cur) {
                cur = next;
                continue;
            }
            if let Some(&c) = self.palette.get(cur) {
                return Some(c);
            }
            if let Some((_, of)) = PALETTE_ALIASES.iter().find(|(a, _)| *a == cur) {
                cur = of;
                continue;
            }
            if let Some(&(l, d)) = self.mode_palette.get(cur) {
                if !dark && cur == "text_muted" {
                    cur = "gray";
                    continue;
                }
                return Some(if dark { d } else { l });
            }
            return None;
        }
        None
    }

    /// Whether the palette word `word` is the page's `accent`: the word itself,
    /// or one a `theme` block links to it (`theme { danger = accent }`).
    fn is_accent(&self, word: &str) -> bool {
        let leads_there = |links: &[&std::collections::HashMap<String, String>]| {
            // As many links as `palette_lookup` follows.
            std::iter::successors(Some(word), |word| links.iter().find_map(|links| links.get(*word)).map(String::as_str)).take(16).any(|word| word == "accent")
        };
        leads_there(&[&self.palette_links]) && leads_there(&[&self.palette_links_dark, &self.palette_links])
    }

    /// `value`, a color, at the alpha `opacity`: `alpha($color, 0.3)` where the
    /// value of `$color` is known.
    fn faded(value: Value, opacity: f32) -> Value {
        match value {
            Value::VColor(color) => Value::VColor(color.with_opacity(opacity)),
            Value::VColorPair { light, dark } => Value::VColorPair { light: light.with_opacity(opacity), dark: dark.with_opacity(opacity) },
            Value::VAccent { light, dark, .. } => Value::VAccent { light: light.with_opacity(opacity), dark: dark.with_opacity(opacity), is_faded: true },
            Value::VRef { name, .. } => Value::VRef { name, opacity: Some(opacity) },
            other => other,
        }
    }

    /// A color from a hex, palette word or `$ref` (the ref stays live).
    fn color_value(&mut self, v: &AstValue) -> Option<Color_Straight_Srgb_4xU8_RGBA> {
        match v {
            AstValue::Color { rgba, opacity, .. } => {
                let c = Color_Straight_Srgb_4xU8_RGBA(*rgba);
                Some(opacity.map_or(c, |o| c.with_opacity(o)))
            }
            AstValue::Ident { word, opacity, .. } => {
                let c = self.palette_lookup(word, false)?;
                Some(opacity.map_or(c, |o| c.with_opacity(o)))
            }
            AstValue::Ref { name, .. } => {
                let (depth, p) = self.param_in_scope(name)?;
                let above: Vec<HashMap<String, AstValue>> = self.scopes.drain(depth..).collect();
                let c = self.color_value(&p);
                self.scopes.extend(above);
                c
            }
            _ => None,
        }
    }

    /// A color where it lands: a `stops=` entry (with its `@pos`), else a
    /// plain color — an `@pos` anywhere else is refused (G0040) instead of
    /// being thrown away.
    fn stop_value(&mut self, c: Color_Straight_Srgb_4xU8_RGBA, pos: Option<f32>, key: Option<PropKey>, line: u32) -> Value {
        if key == Some(PropKey::Stops) {
            return Value::VStop { color: c, pos };
        }
        if let Some(p) = pos {
            self.error("G0040", line, format!("`@{p}` positions a gradient stop — it only goes on entries of a Gradient's `stops=` list (`stops=[white@0, alpha(blue, 0.5)@0.24, accent@1]`)"));
        }
        Value::VColor(c)
    }

    /// `$edge@0.24` — a theme color as a gradient stop (GPAR86): the
    /// ref bakes to its color here like every stop (a mode pair takes
    /// its light half — G2008 already fences mode words in `stops=`).
    fn ref_stop(&mut self, v: Value, pos: Option<f32>, name: &str, line: u32) -> Value {
        let Some(p) = pos else { return v };
        match crate::runtime::deref(&self.page, NO_STR, v) {
            Value::VColor(c) => Value::VStop { color: c, pos: Some(p) },
            _ => {
                self.error("G2007", line, format!("`${name}@{p}` — `@` places a color stop, and `${name}` is not a color"));
                v
            }
        }
    }

    /// The innermost widget scope that binds `$name`: its depth in
    /// `scopes` and the value as the instance line (or the param default)
    /// wrote it. `None` = no param of that name is in scope (a theme ref).
    fn param_in_scope(&self, name: &str) -> Option<(usize, AstValue)> {
        let depth = self.scopes.iter().rposition(|s| s.contains_key(name))?;
        Some((depth, self.scopes[depth][name].clone()))
    }

    /// The control whose `$value` the written value `v` reads, straight
    /// or passed along through widget params (`Inner value=$value`,
    /// `Inner value=$n` where the enclosing widget got `n=$value`).
    ///
    /// Needed for a control placed inside another control's body: its
    /// `value=` is a param, never compiled as a property, so
    /// `prop_checked` does not see it — and without a row the inner
    /// control would start at the outer value and then stay there.
    ///
    /// Reads the scopes only: compiles nothing, reports nothing.
    ///
    /// Returns the control's path, or `None` when `v` reads no control's
    /// value.
    fn widget_value_read_by(&self, v: &AstValue) -> Option<String> {
        let mut v: AstValue = v.clone();
        let mut top: usize = self.scopes.len();
        loop {
            let AstValue::Ref { name, .. } = &v else { return None };
            let depth: usize = self.scopes[..top].iter().rposition(|s| s.contains_key(name.as_str()))?;
            if name == "value" && let Some(Some(root)) = self.scope_roots.get(depth) {
                return Some(root.clone());
            }
            v = self.scopes[depth][name.as_str()].clone();
            top = depth;
        }
    }

    /// The field of a row's item that `v` stands for, read through the
    /// `$params` it passes on its way (`value=$percent` in a template
    /// whose row writes `percent=$item.percent`).
    ///
    /// Returns `None` for any other value.
    fn item_field_read_by(&mut self, v: &AstValue) -> Option<StrId> {
        let mut v: AstValue = v.clone();
        let mut top: usize = self.scopes.len();
        loop {
            let AstValue::Ref { name, .. } = &v else { return None };
            if let Some(b) = &self.repeat_binding && (name == b || (name.starts_with(b.as_str()) && name.as_bytes().get(b.len()) == Some(&b'.'))) {
                let field: String = name.get(b.len() + 1..).unwrap_or("").to_string();
                return Some(self.intern(&field));
            }
            let depth: usize = self.scopes[..top].iter().rposition(|s| s.contains_key(name.as_str()))?;
            v = self.scopes[depth][name.as_str()].clone();
            top = depth;
        }
    }

    fn value(&mut self, v: &AstValue, line: u32, key: Option<PropKey>) -> Value {
        // A weight's name is its number wherever a weight is written: a
        // box's line, a `when`, a style, a `theme`.
        if key == Some(PropKey::FontWeight)
            && let AstValue::Ident { word, .. } = v
            && let Some(weight) = crate::font_style::FontWeight::from_word(word)
        {
            return Value::VNum(f32::from(weight.0));
        }
        match v {
            AstValue::Bool(b) => Value::VBool(*b),
            AstValue::Num { value, unit } => {
                if unit == "px" {
                    self.error("G0038", line, "`px` is gone — lengths are epx (§7)");
                }
                if unit == "%" {
                    self.error("G0038", line, "unit `%` is not supported in gogo v1 — lengths are epx, shares are `fill(n)`");
                }
                // A number for a length key is epx, by gogo's rule; with
                // no key (a theme's entry) it stays plain until a
                // property reads it (`Value::for_key`).
                if key.is_some_and(|k| k.is_length()) { Value::VLen(Epx(*value)) } else { Value::VNum(*value) }
            }
            AstValue::Color { rgba, opacity, pos } => {
                let c = Color_Straight_Srgb_4xU8_RGBA(*rgba);
                let c = opacity.map_or(c, |o| c.with_opacity(o));
                self.stop_value(c, *pos, key, line)
            }
            AstValue::Rich { .. } => {
                self.error("G2025", line, "`rich\"…\"` is the `text=` of a Label or a Document, written on its own line — a theme value, a widget's parameter or a list takes a plain string");
                Value::VText { text: self.intern(""), key: NO_KEY }
            }
            AstValue::Str { text, key: term, .. } => {
                // Asset paths carry gogo's `res://` scheme, always: the
                // prefix says in the file itself "resolved against the
                // build's resource root and embedded" — a bare spelling
                // would be a second way to write the same thing.
                let lower = text.to_ascii_lowercase();
                let is_asset = IMAGE_EXTS.iter().chain(FONT_EXTS).any(|e| lower.ends_with(e));
                if !text.starts_with("res://") && is_asset {
                    self.error("G0071", line, format!("`{text}` names an asset — write `res://{text}` (every asset path carries the scheme)"));
                }
                // Whatever `source=` names is an address, with or without
                // an extension to tell it by.
                if let (Some(k), true) = (term, is_asset || key == Some(PropKey::Source)) {
                    self.error("G0023", line, format!("`/{k}` on an asset path — a path is never translated; the key goes on text"));
                }
                // `source=` names a picture FILE. Needed because a name
                // that is no file (`preview://brush`) made an Image show
                // what the program's code draws, and nothing on the line
                // said so: that is a `Surface draw=picture`.
                if key == Some(PropKey::Source) && !text.is_empty() && !text.starts_with("res://") && !is_asset {
                    self.error("G2023", line, format!("`source=\"{text}\"` names no picture file — an Image shows a file (`res://…`) or an atlas slice; a picture the program's code hands over goes in a Surface: `Surface <name> draw=picture`"));
                    return Value::VImage(NO_IMAGE);
                }
                // An image is its own value: whatever `source=` names, and
                // a literal naming an image file anywhere (a theme `$icon`
                // a `source=$icon` reads) — so a draw carries the build-wide
                // id and never a string.
                let is_image = key == Some(PropKey::Source) || IMAGE_EXTS.iter().any(|e| lower.ends_with(e));
                if is_image {
                    return if text.is_empty() { Value::VImage(NO_IMAGE) } else { Value::VImage(self.image_key(text, line)) };
                }
                let text_id = self.intern(text);
                // `/_`: text that stays English on purpose — no key.
                let key_id = match term {
                    Some(k) if k == "_" => NO_KEY,
                    Some(k) => self.key(k, text, line),
                    None => NO_KEY,
                };
                Value::VText { text: text_id, key: key_id }
            }
            AstValue::Ref { name, opacity, pos } => {
                // `$item` / `$item.<field>` under a keyed repeat's
                // binding: a per-item value `set_items` fills at clone
                // time (GPAR108) — compiled here so the undefined-$ref
                // check never meets it.
                if let Some(b) = &self.repeat_binding && (name == b || (name.starts_with(b.as_str()) && name.as_bytes().get(b.len()) == Some(&b'.'))) {
                    let field = if name.len() > b.len() { name[b.len() + 1..].to_string() } else { String::new() };
                    let id = self.intern(&field);
                    return Value::VItem(id);
                }
                // A widget param in scope substitutes; else a theme ref.
                if let Some((depth, p)) = self.param_in_scope(name) {
                    // Evaluated with the scopes from the param's own
                    // widget inward set aside: the value was written on
                    // the instance line, in the ENCLOSING scope, so a
                    // same-named pass-through (`NameChip text=$text`
                    // inside a widget with its own `$text`) reads the
                    // outer param — looked up here it would find itself
                    // and recurse until the stack ran out (D112).
                    let above: Vec<HashMap<String, AstValue>> = self.scopes.drain(depth..).collect();
                    let inner = self.value(&p, line, key);
                    self.scopes.extend(above);
                    // A control's own `$value` is the one `$name` that
                    // changes while the page runs: whoever asked for this
                    // value is told which control it read, so the
                    // property can follow it. Set AFTER the param's own
                    // value is compiled: `Inner value=$value` inside
                    // another control reads the outer value to start
                    // with, and what Inner's body shows is Inner's.
                    if name == "value" && let Some(Some(root)) = self.scope_roots.get(depth) {
                        self.value_read = Some(root.clone());
                    }
                    if let (Value::VNum(_), Some(o)) = (inner, opacity) {
                        self.error("G0039", line, format!("`alpha(${name}, {o})` — an alpha fades a color, and `${name}` holds a number"));
                    }
                    let v = opacity.map_or(inner, |opacity| Compiler::faded(inner, opacity));
                    return self.ref_stop(v, *pos, name, line);
                }
                let id = self.intern(name);
                if let Some(o) = opacity && let Value::VNum(_) = crate::runtime::deref(&self.page, NO_STR, Value::VRef { name: id, opacity: None }) {
                    self.error("G0039", line, format!("`alpha(${name}, {o})` — an alpha fades a color, and `${name}` holds a number"));
                }
                let v = Value::VRef { name: id, opacity: *opacity };
                self.ref_stop(v, *pos, name, line)
            }
            AstValue::Index { word, index } => {
                if key != Some(PropKey::Source) {
                    self.error("G2016", line, format!("`{word}[{index}]` is an atlas cell — it goes on an Image's `source=`"));
                }
                Value::VImage(self.atlas_slice(word, Some(*index), line))
            }
            // `source=toolbar.play` / `source=bubble`: an atlas slice. A
            // bare word names nothing else on `source=` (a path is quoted).
            AstValue::Ident { word, .. } if key == Some(PropKey::Source) => Value::VImage(self.atlas_slice(word, None, line)),
            AstValue::Ident { word, opacity, pos } => {
                let color_position = key.map(is_color_key).unwrap_or(false);
                if color_position {
                    if key == Some(PropKey::Stops) && word == "transparent" {
                        // A stop is written as a color. Stops mix
                        // premultiplied, so a stop at alpha 0 adds no color
                        // of its own: every `/0` color fades the same.
                        self.error("G2006", line, "`transparent` in `stops=` — a stop is written as a color with its alpha: `alpha(white, 0)`, or the next stop's color (`alpha(red, 0)`); a stop at alpha 0 adds no color of its own, so each of them fades the same");
                    }
                    if let Some(l) = self.palette_lookup(word, false) {
                        let d = self.palette_lookup(word, true).unwrap_or(l);
                        if l != d {
                            if key == Some(PropKey::Stops) {
                                // A stop bakes ONE color; baking the light
                                // half would silently un-flip the gradient.
                                self.error("G2008", line, format!("`{word}` flips with the dark variant and a gradient stop bakes one color — write the hex for the mode you mean"));
                                return self.stop_value(l, *pos, key, line);
                            }
                            if let Some(p) = pos {
                                self.error("G0040", line, format!("`@{p}` positions a gradient stop — it only goes on entries of a Gradient's `stops=` list"));
                            }
                            let (l, d) = opacity.map_or((l, d), |o| (l.with_opacity(o), d.with_opacity(o)));
                            return if self.is_accent(word) { Value::VAccent { light: l, dark: d, is_faded: opacity.is_some() } } else { Value::VColorPair { light: l, dark: d } };
                        }
                        let c = opacity.map_or(l, |o| l.with_opacity(o));
                        // A stop with a place keeps the file's color, as it
                        // does a `$value`'s (`ref_stop`).
                        if pos.is_none() && self.is_accent(word) {
                            return Value::VAccent { light: c, dark: c, is_faded: opacity.is_some() };
                        }
                        return self.stop_value(c, *pos, key, line);
                    }
                    let mut pool: Vec<String> = self.palette.keys().cloned().collect();
                    pool.extend(self.mode_palette.keys().cloned());
                    pool.extend(PALETTE_ALIASES.iter().map(|(a, _)| (*a).to_string()));
                    let hint = suggest(word, &pool);
                    let tail = if hint.is_empty() { String::new() } else { format!(" — {hint}") };
                    self.error("G2007", line, format!("`{word}` is not a color{tail}"));
                }
                if opacity.is_some() || pos.is_some() {
                    self.error("G0039", line, format!("`alpha(…)` and an `@` suffix are for colors, not `{word}`"));
                }
                Value::VIdent(self.intern(word))
            }
            // Two lengths for `size=` and `min_size=`; a plain pair for
            // any other key and for none. A pair with a number omitted
            // (`220x`) is a size whatever the key: only a size reads one.
            AstValue::Size { w, h } => match (key.is_some_and(|k| k.is_length_pair()), w, h) {
                (false, Some(x), Some(y)) => Value::VPair(*x, *y),
                _ => Value::VSize(w.map(Epx), h.map(Epx)),
            },
            // A named call argument: the value passes through; the name
            // is the call site's to read (GPAR32 — none does yet, GP40).
            AstValue::Named { value, .. } => self.value(value, line, key),
            AstValue::Call { name, args } if (name == "live" || name == "bind") && !args.is_empty() => {
                // Retired wrappers: a `$value` follows the control's value
                // with no word around it. The inner value still compiles,
                // so the rest of the file is checked in the same build.
                self.error("G0081", line, format!("`{name}()` is gone — a `$value` follows the widget's value by itself: write `{}`", spell(&args[0])));
                self.value(&args[0], line, key)
            }
            AstValue::Call { name, args } if name == "round" && !args.is_empty() => {
                // `round(<number>, <step>)`: the number rounded to a
                // multiple of the step (1 when no step is written). On a
                // `text=` it also picks how many digits show; around a
                // control's `$value` the property follows at that step
                // (`prop_checked` reads `round_step`).
                let step: f32 = match args.get(1).map(|v| self.value(v, line, None)) {
                    None => 1.0,
                    Some(Value::VNum(s)) if s > 0.0 => s,
                    Some(_) => {
                        self.error("G0058", line, format!("the step of `round()` is a number above 0 — `round($value, 0.5)`; got `{}`", spell(&args[1])));
                        1.0
                    }
                };
                let inner = self.value(&args[0], line, key);
                match crate::runtime::deref(&self.page, NO_STR, inner) {
                    Value::VNum(x) => {
                        self.round_step = Some(step);
                        Value::VNum(crate::page::snap_to_step(x, step))
                    }
                    _ => {
                        self.error("G0058", line, format!("`round()` rounds a number — `round($value, 0.5)`; got `{}`", spell(&args[0])));
                        inner
                    }
                }
            }
            AstValue::Range(a, _) => {
                self.error("G0067", line, "`a..b` is only legal after `in` on a slot line");
                self.value(a, line, key)
            }
            // The parser refused it already (G0091): only a step of an
            // anim reads a calculation, and not through here.
            AstValue::Math { .. } | AstValue::Negated(_) => Value::VNum(v.folded().unwrap_or(0.0)),
            AstValue::Call { name, args } => {
                // The calls a value takes are a closed list. Needed
                // because any other name is stored and read by nothing:
                // the line builds and draws nothing. `fill(n)` and
                // `hug(n)` are sizes, so they are calls where a size is
                // written and nowhere else; `arc(…)` and `angle(…)` are
                // an `automatic=` word's.
                let takes_size: bool = key.is_none_or(|k| matches!(k, PropKey::Width | PropKey::Height | PropKey::Size | PropKey::MinWidth | PropKey::MinHeight | PropKey::MaxWidth | PropKey::MaxHeight | PropKey::MinSize | PropKey::Cols | PropKey::RowHeight));
                match name.as_str() {
                    "fill" | "hug" if takes_size => {}
                    "fill" | "hug" => self.error("G0085", line, format!("`{name}(…)` is a size — it is written where a size goes (`width=fill(2)`, `cols=[fill(2), 80]`, `row_height=fill(2)`)")),
                    "arc" | "angle" if key == Some(PropKey::Automatic) => {}
                    "round" => self.error("G0058", line, "`round()` rounds a number — `round($value, 0.5)`; it was given none"),
                    "live" | "bind" => self.error("G0081", line, format!("`{name}()` is gone — a `$value` follows the widget's value by itself")),
                    _ => self.error("G0085", line, format!("`{name}(…)` is not a call gogo has — a number takes `round(number, step)`, a size takes `fill(n)` or `hug(n)`, `automatic=` takes `arc(…)` or `angle(…)`, and an `on:` word takes an action (`play`, `go`, `toggle`, `emit`)")),
                }
                let compiled: Vec<Value> = args.iter().map(|a| self.value(a, line, None)).collect();
                let first = self.page.values.len() as u32;
                self.page.values.extend(compiled);
                let count = self.page.values.len() as u32 - first;
                Value::VCall { name: self.intern(name), args: (first, count) }
            }
            AstValue::List(items) => {
                // A Grid's `cols=[80, hug, fill]`: a number in the list is a
                // track's width, a length. (`cols=2` alone is a count.)
                let is_track_list: bool = key == Some(PropKey::Cols);
                let compiled: Vec<Value> = items.iter().map(|a| self.value(a, line, key)).map(|v| if is_track_list { v.for_key(PropKey::Width) } else { v }).collect();
                let first = self.page.values.len() as u32;
                self.page.values.extend(compiled);
                let count = self.page.values.len() as u32 - first;
                Value::VList(first, count)
            }
        }
    }

    /// `prop` of a `when` block's response.
    ///
    /// Needed so the checks that guard a node's own look let a response
    /// through (`in_when`): a `when` may fade a color to nothing.
    fn when_prop(&mut self, p: &AstProp, kind: Kind) -> Option<Prop> {
        self.in_when += 1;
        let prop: Option<Prop> = self.prop(p, kind);
        self.in_when -= 1;
        prop
    }

    /// `prop_unchecked` of a `when` block's response aimed at a child
    /// (`when_prop`).
    fn when_prop_unchecked(&mut self, p: &AstProp) -> Option<Prop> {
        self.in_when += 1;
        let prop: Option<Prop> = self.prop_unchecked(p);
        self.in_when -= 1;
        prop
    }

    fn prop(&mut self, p: &AstProp, kind: Kind) -> Option<Prop> {
        self.prop_checked(p, Some(kind))
    }

    /// A `when` response aimed at a child (`when held flash.opacity=0`):
    /// the child's kind is known only once the tree is built, so the word
    /// check waits for `check_prop_kind` where the response moves to it.
    fn prop_unchecked(&mut self, p: &AstProp) -> Option<Prop> {
        self.prop_checked(p, None)
    }

    /// Is `word` a property `kind` takes? Else an error naming the gogo
    /// word.
    ///
    /// Needed so every spelling passes ONE check — node lines, styles,
    /// theme kind defaults, `when` responses (own and child-aimed), code
    /// controls; a path that skips it is a silent drop. `on:` handlers
    /// are `check_event_kind`'s.
    ///
    /// `in_when`: the word is a `when` response. A `when` answers a state
    /// and sets none, so `selected=` and a Toggle's `value=` are refused
    /// there. Needed because, written in a `when`, `selected=` selects
    /// nothing and a Toggle's `value=` moves the knob while the Toggle
    /// stays off.
    fn check_prop_kind(&mut self, word: &str, key: PropKey, kind: Kind, line: u32, in_when: bool) -> bool {
        if word.starts_with("on:") {
            return true;
        }
        if in_when && key == PropKey::SelectedProp && legal(kind, key) {
            self.error("G0054", line, "`selected=` in a `when` — a `when` answers a state, it sets none; `selected` changes by a tap, a key or code (`Runtime::set_state`), and `selected=true` on the node's own line is where it starts");
            return false;
        }
        if in_when && key == PropKey::LeafProp && legal(kind, key) {
            self.error("G0054", line, "`leaf=` in a `when` — a `when` answers a state, it sets none; a row is a leaf by its own line (`leaf=$item.is_file`), or by code");
            return false;
        }
        if in_when && key == PropKey::RowHeight && kind.selects_rows() {
            self.error("G9022", line, "`row_height=` in a `when` — how tall a List's rows are is fixed, so it knows which are in view with no row made; a row that gets taller is a row of another type (`type=$item.type`)");
            return false;
        }
        if in_when && key == PropKey::RowType && legal(kind, key) {
            self.error("G9019", line, "`type=` in a `when` — a row's type is its item's: hand the item again with another type");
            return false;
        }
        if !in_when && key == PropKey::Layout && kind.holds_rows() && kind != Kind::Tree {
            self.error("G9017", line, format!("`layout=` on a {}'s line — it says how its rows lie with a block that holds them: `layout Row {{ … }}`; a `when` or code changes it later (`picker.layout = Column`)", kind.word()));
            return false;
        }
        if in_when && key == PropKey::Draw && kind == Kind::Surface {
            self.error("G7015", line, "`draw=` in a `when` — how the program's code fills a Surface is fixed when the page is built (its name in the code has a type by it); write it on the Surface's own line");
            return false;
        }
        if in_when && key == PropKey::Depth && kind == Kind::Surface {
            self.error("G7018", line, "`depth=` in a `when` — whether the program has a depth buffer is fixed when the program is built; write `depth=true` on the Surface's own line");
            return false;
        }
        if in_when && key == PropKey::Value && kind == Kind::Toggle {
            self.error("G0054", line, "`value=` in a `when` — a `when` does not flip a Toggle; its value changes by a tap, a drag, a key or code (`Runtime::set_value`), and `value=1` on the Toggle's own line is where it starts");
            return false;
        }
        match key {
            // A word of a part of an Image's picture: a prop named by
            // its whole text, which the picture's drawer reads.
            PropKey::Other(_) if word.starts_with("part.") => {
                if kind != Kind::Image {
                    self.error("G4007", line, format!("`{word}` on a {kind:?} — a part is an element of an SVG, named by its `id`, and only an `Image` shows one"));
                    return false;
                }
                if crate::outlines::motion::PartWord::of_lane(word).is_none() {
                    self.error("G4007", line, format!("`{word}`: a part's word is `part.<id>.<word>`, with `<id>` the element's `id` in the SVG and `<word>` one of {}", PART_WORDS_LIST));
                    return false;
                }
                let file: String = self.origin_file();
                self.part_words_written.push((word.to_string(), line, file));
                true
            }
            PropKey::Other(_) => {
                self.error("G2001", line, unknown_property(word, kind));
                false
            }
            // Page-wide, so it has one home: the top `theme { }` block,
            // which does not come through here.
            PropKey::DisabledOpacity => {
                self.error("G2002", line, wrong_kind(key, kind));
                false
            }
            _ if legal(kind, key) => true,
            _ => {
                self.error("G2002", line, wrong_kind(key, kind));
                false
            }
        }
    }

    /// A Label's `text=rich"…"/key`: the sentence read for its marks, its
    /// values compiled where the line is (a widget's parameter is in scope
    /// here), its key taken, and the sentence kept until the arena's ids
    /// exist (`place_sentences`).
    ///
    /// Returns what the Label's `text=` holds: the rich text the sentence
    /// is built into, its number among the file's sentences.
    fn sentence(&mut self, english: &str, term: Option<&str>, line: u32) -> Value {
        // A text with more of Markdown than a sentence keeps its lines for
        // Markdown's reader; a sentence over several lines is one line of
        // words, each line end a space, as Markdown reads it.
        let is_markdown: bool = crate::sentence::is_markdown_text(english);
        let folded: String;
        let english: &str = if is_markdown {
            english
        } else {
            folded = english.replace('\n', " ");
            &folded
        };
        let mut runs: Vec<String> = Vec::new();
        let mut values: Vec<String> = Vec::new();
        let mut children: Vec<String> = Vec::new();
        if is_markdown && !cfg!(feature = "markdown") {
            self.error("G2038", line, "this text has more of Markdown than a sentence (a heading, a list, two paragraphs, `` `code` ``) — gogo reads it with its `markdown` feature, which this program turned off; turn the feature on, or write a sentence");
        } else if is_markdown {
            match crate::sentence::markdown_names(english, true) {
                Ok(found) => {
                    runs = found.runs.iter().map(|name| name.to_string()).collect();
                    values = found.values.iter().map(|name| name.to_string()).collect();
                    children = found.children.iter().map(|name| name.to_string()).collect();
                    // The build puts each picture into the program.
                    for address in &found.pictures {
                        self.image_key(address, line);
                    }
                }
                Err(e) => self.error("G2026", line, format!("this text does not read: {}", e.message)),
            }
        } else {
            let read = crate::sentence::read_sentence(english, |piece, marks| {
                match piece {
                    crate::sentence::SentencePiece::Value(name) if !values.iter().any(|v| v == name) => values.push(name.to_string()),
                    crate::sentence::SentencePiece::Child(name) => children.push(name.to_string()),
                    _ => {}
                }
                if let Some(run) = marks.run.filter(|run| !runs.iter().any(|r| r == run)) {
                    runs.push(run.to_string());
                }
            });
            if let Err(e) = read {
                self.error("G2026", line, format!("this sentence does not read: {}", e.message));
            }
        }
        let mut compiled: Vec<(StrId, Value)> = Vec::new();
        for name in &values {
            let value: Value = self.value(&AstValue::Ref { name: name.clone(), opacity: None, pos: None }, line, Some(PropKey::Text));
            match crate::runtime::deref(&self.page, NO_STR, value) {
                // A page value not defined yet is `place_sentences`' to
                // report, with the theme complete.
                Value::VText { .. } | Value::VRef { .. } => {}
                _ => self.error("G2030", line, format!("`{{${name}}}` shows text, and `${name}` holds none — a sentence shows a page value or a widget's parameter that holds text")),
            }
            let name: StrId = self.intern(name);
            compiled.push((name, value));
        }
        let english_id: StrId = self.intern(english);
        let key: KeyId = match term {
            Some("_") | None => NO_KEY,
            Some(term) => self.key(term, english, line),
        };
        let index: usize = self.pending_sentences.len();
        self.pending_sentences.push(PendingSentence { english: english_id, key, runs, values: compiled, children, is_markdown, line, origin: self.origin });
        Value::VRich(RichId::from_index(index))
    }

    /// Keeps each plain style's text words in the page
    /// (`Page::style_formats`).
    ///
    /// Needed so code reads a style's format by its name
    /// (`Runtime::style_format`).
    fn place_style_formats(&mut self) {
        // The words a `TextFormat` holds, matched as written: cheaper than
        // reading every word of every style as a property.
        fn text_word(word: &str) -> Option<PropKey> {
            match word {
                "font" => Some(PropKey::Font),
                "font_size" => Some(PropKey::FontSize),
                "font_color" => Some(PropKey::FontColor),
                "background" => Some(PropKey::Background),
                "font_weight" => Some(PropKey::FontWeight),
                "italic" => Some(PropKey::Italic),
                "underline" => Some(PropKey::Underline),
                _ => None,
            }
        }
        // A style's text words as written, each with its line.
        type Words = Vec<(PropKey, AstValue, u32)>;
        // Each style's text words, read where the styles are kept: only a
        // style that has some is copied out.
        let mut found: Vec<(String, Words)> = Vec::new();
        for (name, def) in &self.styles {
            if def.for_target.is_some() {
                continue;
            }
            let mut words: Words = Vec::new();
            // The style first, then those it starts from: a word already
            // taken is the nearer style's, as where the style is worn.
            let take = |style: &StyleDef, words: &mut Words| {
                for prop in &style.props {
                    let Some(key) = text_word(&prop.key) else { continue };
                    if !words.iter().any(|(taken, _, _)| *taken == key) {
                        words.push((key, prop.value.clone(), prop.line));
                    }
                }
            };
            take(def, &mut words);
            if !def.starts_from.is_empty() {
                // One that comes back to itself is reported where it is worn.
                let named_by = |style: &String| self.styles.get(style).map(|def| def.starts_from.clone()).unwrap_or_default();
                for other in nearest_first(name, &named_by).unwrap_or_default().iter().skip(1) {
                    self.styles.get(other).into_iter().for_each(|style| take(style, &mut words));
                }
            }
            if !words.is_empty() {
                found.push((name.clone(), words));
            }
        }
        // A map keeps no order: by name, so a build emits the same page
        // twice.
        found.sort_by(|a, b| a.0.cmp(&b.0));
        for (name, words) in found {
            // A word that does not compile is reported where the style is
            // worn; here it is left out, and nothing is reported twice.
            let first: u32 = self.page.style_format_words.len() as u32;
            for (key, value, line) in words {
                let reported: usize = self.diags.len();
                let value: Value = self.value(&value, line, Some(key));
                if self.diags.len() == reported {
                    self.page.style_format_words.to_mut().push((key, value));
                } else {
                    self.diags.truncate(reported);
                }
            }
            let count: u32 = self.page.style_format_words.len() as u32 - first;
            if count > 0 {
                let name: StrId = self.intern(&name);
                self.page.style_formats.to_mut().push(StyleFormat { name, words: (first, count) });
            }
        }
    }

    /// Keeps each `text_theme` block in the page (`Page::text_themes`),
    /// the words of those it starts from merged in, and checks every
    /// `text_theme=` names one.
    ///
    /// Needed at `finish`: a block may start from one written below it or in
    /// another file, and a node may pick one declared after it.
    ///
    /// Refuses a text theme named like a theme variant (G6007): `theme
    /// dark { text_theme = Reader }` picks a text theme for the dark
    /// variant, and a text theme called `dark` would read as the variant
    /// on that line.
    fn place_text_themes(&mut self) {
        let themes: Vec<TextThemeAst> = std::mem::take(&mut self.text_themes);
        let picks: Vec<(StrId, u32, u16)> = std::mem::take(&mut self.text_theme_picks);
        if themes.is_empty() && picks.is_empty() {
            return;
        }
        for theme in &themes {
            if theme.name == "dark" || self.theme_variants.iter().any(|(variant, _)| *variant == theme.name) {
                let outer: u16 = self.enter_origin(theme.origin);
                let name: &str = &theme.name;
                self.error_in(theme.origin, "G6007", theme.line, format!("text theme `{name}` takes the name of a theme variant — `theme {name} {{ text_theme = … }}` picks a text theme for the variant, and a text theme called `{name}` would read as the variant there; name it for its look (`text_theme Reader`) and pick it in the variant: `theme {name} {{ text_theme = Reader }}`"));
                self.origin = outer;
            }
        }
        // Each block's own words compiled once, so a word that does not
        // compile is reported once, however many blocks start from its block.
        let mut compiled: Vec<Vec<(TextPart, Prop)>> = Vec::with_capacity(themes.len());
        for theme in &themes {
            let mut own: Vec<(TextPart, Prop)> = Vec::with_capacity(theme.words.len());
            for (part, word) in &theme.words {
                if let Some(prop) = self.text_theme_value(word) {
                    own.push((*part, prop));
                }
            }
            compiled.push(own);
        }
        let from: Vec<Result<Vec<usize>, Vec<usize>>> = (0..themes.len()).map(|index| text_themes_from(&themes, index)).collect();
        for (index, theme) in themes.iter().enumerate() {
            let outer: u16 = self.enter_origin(theme.origin);
            for other in theme.starts_from.iter().filter(|other| !themes.iter().any(|theme| theme.name == **other)) {
                let pool: Vec<String> = themes.iter().map(|other| other.name.clone()).collect();
                let hint: String = suggest(other, &pool);
                let tail: String = if hint.is_empty() { String::new() } else { format!(" — {hint}") };
                self.error("G6010", theme.line, format!("`.{other}` names no text theme{tail}"));
            }
            // A round that comes back to this block: reported once, at the
            // first of its blocks by name.
            if let Err(round) = &from[index]
                && round.last() == Some(&index)
                && round.iter().all(|other| themes[*other].name >= theme.name)
            {
                let names: Vec<&str> = round.iter().map(|other| themes[*other].name.as_str()).collect();
                self.error("G6010", theme.line, format!("text theme `{}` starts from itself: {}", theme.name, names.join(" → ")));
            }
            self.origin = outer;
        }
        // By name, so a build emits the same page twice.
        let mut order: Vec<usize> = (0..themes.len()).collect();
        order.sort_by(|a, b| themes[*a].name.cmp(&themes[*b].name));
        for index in order {
            // The block first, then those it starts from: a word already
            // taken is the nearer block's, as with styles.
            let mut words: Vec<(TextPart, Prop)> = Vec::new();
            for block in from[index].iter().flatten() {
                for (part, prop) in &compiled[*block] {
                    if !words.iter().any(|(had, word)| had == part && word.key == prop.key) {
                        words.push((*part, *prop));
                    }
                }
            }
            let mut parts: [(u32, u32); TextPart::COUNT] = [(0, 0); TextPart::COUNT];
            for part in TextPart::ALL {
                let first: u32 = self.page.style_format_words.len() as u32;
                for (_, prop) in words.iter().filter(|(had, _)| *had == part) {
                    self.page.style_format_words.to_mut().push((prop.key, prop.value));
                }
                parts[part as usize] = (first, self.page.style_format_words.len() as u32 - first);
            }
            let name: StrId = self.intern(&themes[index].name);
            let task_template: u32 = self.task_template_of.iter().find(|(of, _)| *of == themes[index].name).and_then(|(_, template)| self.page.task_templates.iter().position(|had| had == template)).map_or(u32::MAX, |place| place as u32);
            self.page.text_themes.to_mut().push(TextThemeDef { name, parts, task_template });
        }
        for (name, line, origin) in picks {
            if self.page.text_themes.iter().any(|theme| theme.name == name) {
                continue;
            }
            let word: String = self.page.str(name).to_string();
            let pool: Vec<String> = themes.iter().map(|theme| theme.name.clone()).collect();
            let hint: String = suggest(&word, &pool);
            let tail: String = if hint.is_empty() { String::new() } else { format!(" — {hint}") };
            let outer: u16 = self.enter_origin(origin);
            self.error("G6008", line, format!("`text_theme={word}` names no text theme{tail}; a text theme is a block at the top of a file: `text_theme {word} {{ h2 font_size=22 }}`"));
            self.origin = outer;
        }
    }

    /// One word of a text theme compiled as on a node's line, and checked
    /// for the value its part reads: one length, a bullet's letters.
    ///
    /// Needed because a part reads one shape of value: `padding=8x4` or
    /// `width=fill` would give a code block or a quote's bar no look.
    ///
    /// Returns the word, or None (reported) for one that does not compile.
    fn text_theme_value(&mut self, word: &AstProp) -> Option<Prop> {
        let prop: Prop = self.prop_checked(word, None)?;
        let is_ref: bool = matches!(prop.value, Value::VRef { .. });
        let outer: u16 = self.enter_origin(word.origin);
        let mut is_kept: bool = true;
        if prop.key == PropKey::Bullet && !is_ref && !matches!(prop.value, Value::VText { .. }) {
            self.error_in(word.origin, "G6009", word.line, format!("`bullet=` takes the letters before an item of a list: `bullet=\"–\"`, not `{}`", spell(&word.value)));
            is_kept = false;
        } else if let (PropKey::Bullet, AstValue::Str { key: Some(term), .. }) = (prop.key, &word.value)
            && term != "_"
        {
            // A bullet is a mark, as gogo's own `•` is: shown as written
            // in every language, so a key would translate nothing.
            self.error_in(word.origin, "G6009", word.line, format!("`bullet=\"…\"/{term}` — a bullet is a mark, shown as written in every language; it takes no translation key"));
            is_kept = false;
        } else if prop.key.is_length() && !is_ref && !matches!(prop.value, Value::VLen(_)) {
            self.error_in(word.origin, "G6009", word.line, format!("`{0}=` in a text theme takes one length: `{0}=12`, not `{1}`", word.key, spell(&word.value)));
            is_kept = false;
        }
        self.origin = outer;
        is_kept.then_some(prop)
    }

    /// Ties each sentence read at its line (`pending_sentences`) to its
    /// Label and to the `Run`s it names, now that the arena's ids exist,
    /// and checks every `Run` is named by its Label's sentence.
    ///
    /// Needed after the arena is laid: a Run's id is known only then, and
    /// a sentence may name a Run written below the line it is on.
    fn place_sentences(&mut self) {
        let pending: Vec<PendingSentence> = std::mem::take(&mut self.pending_sentences);
        let has_runs: bool = self.page.nodes.iter().any(|node| node.kind == Kind::Run);
        if pending.is_empty() && !has_runs {
            return;
        }
        // The Label of each sentence: the one whose `text=` holds its
        // rich text.
        let mut labels: Vec<NodeId> = vec![NO_NODE; pending.len()];
        for index in 0..self.page.nodes.len() {
            let id: NodeId = NodeId::from_index(index);
            if let Some(Value::VRich(rich)) = self.page.prop(id, PropKey::Text)
                && let Some(label) = labels.get_mut(rich.index())
            {
                *label = id;
            }
        }
        let outer: u16 = self.origin;
        for (index, sentence) in pending.into_iter().enumerate() {
            self.origin = sentence.origin;
            let label: NodeId = labels[index];
            let mut above: NodeId = label;
            while above != NO_NODE {
                if self.page.nodes[above].kind == Kind::Repeat {
                    self.error("G2031", sentence.line, "a `rich\"…\"` sentence in a row of a `repeat` is not built yet — each row would show the first row's sentence; code writes a row's rich text with `Runtime::set_rich`");
                    break;
                }
                above = self.page.nodes[above].parent;
            }
            let first_run: u32 = self.page.sentence_runs.len() as u32;
            for name in &sentence.runs {
                let found: Option<NodeId> = if label == NO_NODE { None } else { self.page.children(label).find(|child| self.page.nodes[*child].kind == Kind::Run && self.name_in_file(*child) == name) };
                match found {
                    Some(run) => {
                        let name: StrId = self.intern(name);
                        self.page.sentence_runs.push((name, run));
                    }
                    None => self.error("G2027", sentence.line, format!("`[…]({name})` names no `Run` of this Label — write `Run {name}` inside it, with the format its words take (`font_color=`, `underline=true`)")),
                }
            }
            self.check_line_boxes(label, &sentence.children, sentence.line);
            let first_value: u32 = self.page.sentence_values.len() as u32;
            for &(name, value) in &sentence.values {
                if let Value::VRef { name: token, .. } = value
                    && !self.page.theme.iter().any(|entry| entry.name == token)
                {
                    let word: String = self.page.str(token).to_string();
                    self.error("G6001", sentence.line, format!("`${word}` is not a theme value or widget parameter — a sentence's `{{${word}}}` shows a page value (`${word} = \"…\"` at the top of the file) or a parameter of the widget it is in"));
                }
                self.page.sentence_values.push((name, value));
            }
            self.page.sentences.push(Sentence {
                label,
                english: sentence.english,
                key: sentence.key,
                rich: RichId::from_index(index),
                runs: (first_run, self.page.sentence_runs.len() as u32 - first_run),
                values: (first_value, self.page.sentence_values.len() as u32 - first_value),
                is_markdown: sentence.is_markdown,
            });
        }
        self.origin = outer;
        // A Run its Label's sentence does not name gives no words a format.
        for index in 0..self.page.nodes.len() {
            let id: NodeId = NodeId::from_index(index);
            if self.page.nodes[id].kind != Kind::Run {
                continue;
            }
            let parent: NodeId = self.page.nodes[id].parent;
            let is_named: bool = self.page.sentences.iter().any(|sentence| sentence.label == parent && self.page.sentence_runs[sentence.runs.0 as usize..(sentence.runs.0 + sentence.runs.1) as usize].iter().any(|(_, run)| *run == id));
            // A Run outside a Label, or with no name, was refused where
            // it is written.
            if !is_named && self.page.nodes[id].name != NO_STR && parent != NO_NODE && self.page.nodes[parent].kind == Kind::Label {
                let name: String = self.name_in_file(id).to_string();
                // A `Run h2` gave every heading its look before text themes.
                let hint: String = match TextPart::from_word(&name) {
                    Some(part) if part.words().contains(&PropKey::Font) => {
                        let (words, example): (&str, &str) = part_in_words(part);
                        format!("; a text's {words} take their look from its text theme: `text_theme Reader {{ {name} {example} }}`, picked with `text_theme=Reader`")
                    }
                    _ => String::new(),
                };
                self.error_at(id.index(), "G2028", self.page.nodes[id].line, format!("`Run {name}` gives no words a format — its Label's `text=rich\"…\"` writes `[words]({name})` for the words it marks{hint}"));
            }
        }
        self.page.rich_texts = self.page.sentences.iter().map(|_| crate::rich::RichText::new()).collect();
    }

    /// `node`'s name as its file writes it (`sentence::name_in_file`).
    fn name_in_file(&self, node: NodeId) -> &str {
        crate::sentence::name_in_file(self.page.str(self.page.nodes[node].name))
    }

    /// Checks the boxes a sentence lays into its line: each `{name}` of
    /// `names` is a child of `label` that is no `Run`, named once, sized
    /// by itself, on the baseline or in the middle of the letters; and
    /// every such child of `label` is named.
    ///
    /// Needed at build: a box that is not there, or one with no place in
    /// the line, would show nothing or stretch the line, with no word of
    /// why.
    fn check_line_boxes(&mut self, label: NodeId, names: &[String], line: u32) {
        if label == NO_NODE {
            return;
        }
        let children: Vec<NodeId> = self.page.children(label).filter(|child| self.page.nodes[*child].kind != Kind::Run).collect();
        for (index, name) in names.iter().enumerate() {
            if names[..index].contains(name) {
                continue;
            }
            let Some(&child) = children.iter().find(|child| self.name_in_file(**child) == name) else {
                self.error("G2029", line, format!("`{{{name}}}` names no child of this Label — write the box inside the Label (`Image {name} source=…`); `{{$name}}` shows a value's text"));
                continue;
            };
            self.check_box_place(child, name);
            if names.iter().filter(|written| *written == name).count() > 1 && !self.does_nothing_by_itself(child) {
                self.error("G2035", line, format!("`{{{name}}}` is written more than once, and `{name}` can be pressed, focused or changed by a `when` or an `on:` line — each place would do it alone; write a child for each place (`{name}` and `{name}Again`)"));
            }
        }
        for child in children {
            let name: &str = self.name_in_file(child);
            // A copy for a second place (`save#2`) is the compiler's.
            let written: &str = name.split_once('#').map_or(name, |(base, _)| base);
            if !names.iter().any(|named| named == written) {
                let name: String = if name.is_empty() { self.page.str(self.page.nodes[child].type_name).to_string() } else { name.to_string() };
                self.error_at(child.index(), "G2036", self.page.nodes[child].line, format!("`{name}` is inside a Label whose text is a sentence, and the sentence does not name it — write `{{{name}}}` where it sits in the line, or move it beside the Label"));
            }
        }
    }

    /// Checks that `child`, a box in a Label's line, has a place there:
    /// sized by itself, on the baseline or in the middle of the letters.
    ///
    /// Needed at build: a box sized `fill` or set at a line's top would
    /// stretch its line or show nowhere, with no word of why.
    fn check_box_place(&mut self, child: NodeId, name: &str) {
        let placement: Placement = self.page.nodes[child].placement;
        let child_line: u32 = self.page.nodes[child].line;
        if matches!(placement.width, Len::Fill(_)) || matches!(placement.height, Len::Fill(_)) {
            self.error_at(child.index(), "G2033", child_line, format!("`{name}` sits in a line, and `fill` takes the room a line has — a line has none to share before its words are laid out; give it a size (`24x24`) or let it hug"));
        }
        if matches!(placement.valign, Align::Start | Align::End) {
            self.error_at(child.index(), "G2034", child_line, format!("`{name}` sits in a line: on the baseline as a letter does, or with `valign=center` in the middle of the letters — a line has no top or bottom for it until its words are laid out"));
        }
    }

    /// Checks each box of a Label whose text is no sentence
    /// (`Page::box_labels`) as a box code may lay into its line
    /// (`RichText::push_box`).
    ///
    /// Needed because a Label's child sits in its line or nowhere, so it
    /// needs a place in a line whoever writes the text. A sentence's
    /// boxes are checked with the sentence (`check_line_boxes`).
    fn check_boxes_for_code(&mut self) {
        for label in self.page.box_labels.clone() {
            if self.page.sentences.iter().any(|sentence| sentence.label == label) {
                continue;
            }
            let boxes: Vec<NodeId> = self.page.children(label).filter(|child| self.page.nodes[*child].kind != Kind::Run).collect();
            for child in boxes {
                let written: &str = self.name_in_file(child);
                let name: String = if written.is_empty() { self.page.str(self.page.nodes[child].type_name).to_string() } else { written.to_string() };
                self.check_box_place(child, &name);
            }
        }
    }

    /// Whether nothing happens to `node` and the nodes in it by
    /// themselves: none can be pressed or focused, and none has a `when`
    /// or an `on:` line.
    ///
    /// Needed for a box a sentence writes more than once: its copies are
    /// one picture at several places, and a press or a hover on one would
    /// change that one alone.
    fn does_nothing_by_itself(&self, node: NodeId) -> bool {
        std::iter::once(node).chain(self.page.descendants(node)).all(|id| {
            let n: &Node = &self.page.nodes[id];
            !n.kind.is_press_surface() && !n.focusable && n.whens.1 == 0 && n.handlers.1 == 0
        })
    }

    fn prop_checked(&mut self, p: &AstProp, kind: Option<Kind>) -> Option<Prop> {
        let outer: u16 = self.enter_origin(p.origin);
        let prop: Option<Prop> = self.prop_checked_inner(p, kind);
        self.origin = outer;
        prop
    }

    /// `unused_keys_to=files` on an Input's line: the name of the List or
    /// Tree that takes the field's unused keys, in the scope it is written
    /// in (`inst/files` in a widget's body), checked once every box is
    /// built (`check_unused_keys_names`).
    ///
    /// Needed apart from `prop_checked_inner`: the name is a box's, not a
    /// word of the property's own. Out of line because few lines write it.
    #[cold]
    #[inline(never)]
    fn unused_keys_to_prop(&mut self, p: &AstProp) -> Option<Prop> {
        let Some(name) = p.value.as_ident() else {
            self.error_in(p.origin, "G2039", p.line, "`unused_keys_to=` names a List or a Tree of the page: `unused_keys_to=files`");
            return None;
        };
        if self.in_when > 0 {
            self.error_in(p.origin, "G2039", p.line, "`unused_keys_to=` is written on the Input's own line — a `when` cannot send the keys elsewhere");
            return None;
        }
        let scoped: String = self.scoped_name(name, false);
        let value: Value = Value::VIdent(self.intern(&scoped));
        self.unused_keys_names.push((scoped, p.line, self.origin));
        Some(Prop { key: PropKey::UnusedKeysTo, value })
    }

    /// Refuses a part's word whose value is no number (G4007), and
    /// fills `named_parts` from the part words the file wrote. Both
    /// once the tree and the anims exist: only then is it known which
    /// Image, and so which picture, a word in a `when` or an anim is
    /// for.
    ///
    /// Needed because a part's word is a prop named by its whole text,
    /// which no table gives a kind of value: one with a text or a color
    /// would build, and the part would stay as its file draws it.
    ///
    /// An Image whose `source=` is not written as a file is not in
    /// `named_parts`: the build cannot know what code shows there.
    fn list_named_parts(&mut self) {
        let written: Vec<(String, u32, String)> = std::mem::take(&mut self.part_words_written);
        if written.is_empty() {
            return;
        }
        for index in 0..self.page.nodes.len() {
            let node: NodeId = NodeId::from_index(index);
            if self.page.nodes[node].kind != Kind::Image {
                continue;
            }
            let picture: Option<ImageKey> = match self.page.node_props(node).iter().rev().find(|prop| prop.key == PropKey::Source).map(|prop| prop.value) {
                Some(Value::VImage(picture)) if picture != crate::page::NO_IMAGE => Some(picture),
                _ => None,
            };
            let (first_when, whens) = self.page.nodes[node].whens;
            let when_props = self.page.whens[first_when as usize..(first_when + whens) as usize].iter().flat_map(|when| &self.page.props[when.props.0 as usize..(when.props.0 + when.props.1) as usize]);
            // Each word with whether its value is a number: an anim's is.
            let prop_words = self.page.node_props(node).iter().chain(when_props).filter_map(|prop| match prop.key {
                PropKey::Other(word) => Some((word, matches!(prop.value, Value::VNum(_)))),
                _ => None,
            });
            let anim_words = self.page.anims.iter().filter(|track| track.node == node).map(|track| (track.channel, true));
            let words: Vec<(StrId, bool)> = prop_words.chain(anim_words).collect();
            for (word, is_number) in words {
                let lane: String = self.page.str(word).to_string();
                let Some((part, part_word)) = crate::outlines::motion::PartWord::of_lane(&lane) else { continue };
                // The line that wrote the word: the Image's own when it
                // has the word, else the first that has it (a `when`, an
                // anim).
                let own_line: u32 = self.page.nodes[node].line;
                let wrote = |on_own_line: bool| written.iter().find(|(written, line, _)| *written == lane && (!on_own_line || *line == own_line));
                let (line, file): (u32, String) = wrote(true).or_else(|| wrote(false)).map_or((own_line, String::new()), |(_, line, file)| (*line, file.clone()));
                if !is_number {
                    let takes: &str = match part_word {
                        crate::outlines::motion::PartWord::Opacity => "0 (not seen) to 1",
                        crate::outlines::motion::PartWord::Rotate => "degrees",
                        crate::outlines::motion::PartWord::Scale | crate::outlines::motion::PartWord::ScaleX | crate::outlines::motion::PartWord::ScaleY => "1 is the part's own size",
                        crate::outlines::motion::PartWord::TranslateX | crate::outlines::motion::PartWord::TranslateY => "in the SVG's own units",
                    };
                    let shown: String = crate::outlines::motion::part_lane_as_written(&lane);
                    self.diags.push(Diagnostic { file, ..Diagnostic::error("G4007", line, format!("`{shown}` takes a number: {takes}")) });
                    continue;
                }
                let Some(picture) = picture else { continue };
                if !self.named_parts.iter().any(|named| named.picture == picture && named.part == part) {
                    self.named_parts.push(NamedPart { picture, part: part.to_string(), line, file });
                }
            }
        }
    }

    /// Refuses each `unused_keys_to=` that names no List or Tree of the
    /// page (G2039).
    fn check_unused_keys_names(&mut self) {
        for (name, line, origin) in std::mem::take(&mut self.unused_keys_names) {
            self.origin = origin;
            let shown: &str = name.rsplit('/').next().unwrap_or(&name);
            match self.page.find(&name).map(|node| self.page.nodes[node].kind) {
                Some(Kind::List | Kind::Tree) => {}
                Some(kind) => self.error("G2039", line, format!("`unused_keys_to={shown}` names a {} — the keys a field does not use go to a List or a Tree, which picks its rows by them", kind_name(kind))),
                None => self.error("G2039", line, format!("`unused_keys_to={shown}`: no List or Tree named `{shown}` here")),
            }
        }
    }

    /// `text_theme=Reader` on a node's line: the text theme it picks.
    ///
    /// Needed apart from `prop_checked_inner`: a text theme is read when
    /// the text is built, so a `when` changing it would leave the shown
    /// text in the old one. Out of line because few lines write it, and
    /// every line of every file passes `prop_checked_inner`.
    #[cold]
    #[inline(never)]
    fn text_theme_prop(&mut self, p: &AstProp) -> Option<Prop> {
        if self.in_when > 0 {
            self.error_in(p.origin, "G6008", p.line, "`text_theme=` in a `when` — the text's looks are read when it is built, and a state does not build it again; pick the text theme on the node's own line");
            return None;
        }
        let name: StrId = self.text_theme_pick(&p.value, p.line)?;
        Some(Prop { key: PropKey::TextTheme, value: Value::VIdent(name) })
    }

    fn prop_checked_inner(&mut self, p: &AstProp, kind: Option<Kind>) -> Option<Prop> {
        // GP40 step 4: `stop_<n>_color`/`_offset` are the LIVE half of a
        // Gradient's stops (a `when` response or a code write) — the
        // declared look has ONE spelling, `stops=`.
        if let Some(PropKey::StopColor(_) | PropKey::StopOffset(_)) = PropKey::from_word(&p.key) && self.in_when == 0 && kind == Some(Kind::Gradient) {
            self.error_in(p.origin, "G2005", p.line, format!("`{}=` writes a stop LIVE (a `when` response, or code) — the declared look is spelled in `stops=`", p.key));
            return None;
        }
        match p.key.as_str() {
            "action" | "show_under_system_title_bar_macos_linux" if self.in_when > 0 => {
                self.error_in(p.origin, "G7034", p.line, format!("`{}=` in a `when` — what a box does to the window does not change with a state or a screen; write it once, on the box's own line", p.key));
                return None;
            }
            "overflow" if self.in_when > 0 => {
                self.error_in(p.origin, "G7029", p.line, "`overflow=` in a `when` — it says which boxes the build makes for a Toolbar, so it does not change with a state or a screen; write it once, on the Toolbar's own line");
                return None;
            }
            "anchors" | "offset_left" | "offset_top" | "offset_right" | "offset_bottom" | "size_flags_horizontal" | "size_flags_vertical" => {
                self.error_in(p.origin, "G0041", p.line, format!("`{}` is gone — placement says it all (halign/valign, width/height, margins)", p.key));
                return None;
            }
            "stretch_mode" | "expand_mode" => {
                self.error_in(p.origin, "G0041", p.line, format!("`{}` is `fit=contain|cover|distort`", p.key));
                return None;
            }
            "autowrap_mode" => {
                self.error_in(p.origin, "G0041", p.line, "`autowrap_mode` is `wrap=true`");
                return None;
            }
            "texture" => {
                self.error_in(p.origin, "G0041", p.line, "`texture=` is `source=\"<image path>\"` (checked and embedded at build)");
                return None;
            }
            "modulate.a" => {
                self.error_in(p.origin, "G0075", p.line, "`modulate.a` is a Godot engine word — write `opacity`");
                return None;
            }
            _ => {}
        }
        let key = self.prop_key(&p.key);
        if let Some(kind) = kind && !self.check_prop_kind(&p.key, key, kind, p.line, self.in_when > 0) {
            return None;
        }
        if matches!(key, PropKey::TextTheme) {
            return self.text_theme_prop(p);
        }
        if matches!(key, PropKey::UnusedKeysTo) {
            return self.unused_keys_to_prop(p);
        }
        if matches!(key, PropKey::Keys) {
            return self.keys_prop(p);
        }
        if self.refuses_document_text_in_when(kind, key, p.line) {
            return None;
        }
        // `rich"…"`: a Label's sentence or a Document's text, on its own line.
        // Needed apart: a `when` or a style that swapped it would swap
        // the sentence's names and formats under it.
        if let AstValue::Rich { text, key: term, line } = &p.value {
            if key != PropKey::Text || !matches!(kind, Some(Kind::Label | Kind::Document)) || self.in_when > 0 {
                self.error_in(p.origin, "G2025", p.line, format!("`rich\"…\"` is the `text=` of a Label or a Document, written on its own line — `{}=` here takes a plain string", p.key));
                return None;
            }
            let value: Value = if kind == Some(Kind::Document) { self.document_markdown(text, term.as_deref(), *line) } else { self.sentence(text, term.as_deref(), *line) };
            return Some(Prop { key, value });
        }
        // A Button's autorepeat is read when the finger lands, once: a
        // `when` response would change nothing of a repeat under way.
        if self.in_when > 0 && matches!(key, PropKey::AutorepeatAfterSec | PropKey::AutorepeatPerSec | PropKey::AutorepeatSpeedUpSec) {
            self.error_in(p.origin, "G2024", p.line, format!("`{}=` is read when the finger lands — a `when` response cannot change it; write it on the Button's line", p.key));
            return None;
        }
        // `color.a` is the LIVE half of a fill's alpha, as `stop_<n>_color`
        // is of a Gradient's stops. Needed because nothing reads it from a
        // line: the fill draws at the alpha of `color=`.
        if key == PropKey::ColorA && self.in_when == 0 {
            self.error_in(p.origin, "G2005", p.line, "`color.a=` writes a fill's alpha LIVE (a `when` response, an anim, or code) — on a line the alpha is part of the color: `color=alpha(black, 0.5)` or `color=#00000080`");
            return None;
        }
        // The list kind ships with Grid's `cols=`/`areas=` and Gradient's
        // `stops=` and nothing else — no prop becomes list-accepting by
        // accident (the spec's Values table).
        if let AstValue::List(_) = p.value {
            let takes_list = matches!(key, PropKey::Cols | PropKey::Areas | PropKey::Stops | PropKey::BorderDash | PropKey::Dash | PropKey::Window | PropKey::AutorepeatPerSec);
            if !takes_list {
                self.error_in(p.origin, "G0040", p.line, format!("`{}=` doesn't take a list — only Grid's `cols=`/`areas=`, Gradient's `stops=`, `border_dash=`, an Arc's `dash=`, an Image's `window=` and a Button's `autorepeat_per_sec=` do", p.key));
                return None;
            }
        }
        if key == PropKey::Stops {
            self.check_stops(&p.value, p.line);
        }
        if key == PropKey::BorderDash || key == PropKey::Dash {
            self.check_border_dash(key.word(), &p.value, p.line);
        }
        if key == PropKey::Window {
            self.check_window(&p.value, p.line);
        }
        self.value_read = None;
        self.round_step = None;
        self.prop_follow = None;
        let mut value = self.value(&p.value, p.line, Some(key));
        // What `value()` noted about this value: the control whose
        // `$value` it read, and the step of a `round(…)` around it.
        let value_of: Option<String> = self.value_read.take();
        let round_step: Option<f32> = self.round_step.take();
        // `pivot=` is a 0..1 box point — the fixed spot `scale` and
        // `rotate` transform about. A bare number or an out-of-box point
        // would silently transform about nowhere.
        if key == PropKey::Pivot && !matches!(value, Value::VPair(x, y) if (0.0..=1.0).contains(&x) && (0.0..=1.0).contains(&y)) {
            self.error_in(p.origin, "G2005", p.line, format!("`pivot=` is a 0..1 box point — `pivot=0.5x0.5` (the center), `pivot=0x0` (top-left), not `{}`", spell(&p.value)));
            return None;
        }
        // A number key given a word, color or string: refused, never read
        // as "unset" (`opacity=red`, `when held scale=big`).
        // An item's field passes every type check here: its type is known
        // when the items arrive, and `set_items` checks it then (G9101).
        if key.is_number() && !matches!(value, Value::VNum(_) | Value::VLen(_) | Value::VRef { .. } | Value::VCall { .. } | Value::VItem(_)) {
            self.error_in(p.origin, "G0058", p.line, format!("`{}=` wants a number, not `{}`", p.key, spell(&p.value)));
            return None;
        }
        // A `$value` that holds a color or a text is no number either; a
        // name the theme does not have is the undefined-`$ref` check's.
        if key.is_number() && let Value::VRef { .. } = value && !matches!(crate::runtime::deref(&self.page, NO_STR, value), Value::VNum(_) | Value::VRef { .. }) {
            self.error_in(p.origin, "G0058", p.line, format!("`{}=` wants a number — `{}` holds none", p.key, spell(&p.value)));
            return None;
        }
        // Alpha 00 under non-zero color channels is a pigment that can
        // never paint, spelled as if it were a color — the classic
        // source is a WPF/XAML #AARRGGBB literal copied verbatim (gogo
        // hex is #RRGGBBAA, alpha LAST). STATIC pigment only: `when` and
        // anim endpoints keep alpha-0 values (G2004, GPAR62).
        if self.in_when == 0 && matches!(key, PropKey::Background | PropKey::BorderColor | PropKey::OutlineColor) && let AstValue::Color { rgba, opacity: None, pos: None } = &p.value && rgba[3] == 0 && (rgba[0] != 0 || rgba[1] != 0 || rgba[2] != 0) {
            let from_xaml = format!("#{:02X}{:02X}{:02X}{:02X}", rgba[1], rgba[2], rgba[3], rgba[0]);
            self.error_in(p.origin, "G2004", p.line, format!("`{}=#{:02X}{:02X}{:02X}00` is an invisible pigment — alpha 00 with color in the channels; gogo hex is #RRGGBBAA, alpha LAST (a XAML #AARRGGBB literal reads this way — if this color came from XAML it spells `{from_xaml}` here; deliberate invisibility is `#00000000` or `opacity=0`)", p.key, rgba[0], rgba[1], rgba[2]));
            return None;
        }
        // Word-valued keys are CLOSED sets — without this fence a typo
        // (`when held halign=top`, `visibility=maybe`) compiles clean and
        // silently reads as unset. Alignment words are per-axis and
        // physical (the invented `start`/`end` wait for the RTL
        // milestone, G14). References pass; the runtime maps them.
        let closed_words: Option<&[&str]> = key.closed_words();
        if let Some(words) = closed_words {
            let ok = match value {
                Value::VIdent(id) => {
                    // Words compare case-folded (the addon's `_enum_fold`:
                    // `halign=Center` means center) and the CANONICAL
                    // spelling is what gets stored, so every later reader
                    // stays an exact compare. The addon's punctuation
                    // stripping is not ported — it matched Godot editor
                    // labels ("Word (Smart)"), a surface Rust doesn't
                    // have; underscores are part of the word.
                    // Stored as the word's place in the set (`VWord`): a
                    // code write has no page to put a word in, and a
                    // file's line stores what code stores.
                    let place: Option<usize> = words.iter().position(|w| w.eq_ignore_ascii_case(self.page.str(id)));
                    if let Some(place) = place {
                        value = Value::VWord(place as u8);
                    }
                    place.is_some()
                }
                Value::VRef { .. } | Value::VItem(_) => true,
                _ => false,
            };
            if !ok && key == PropKey::Release {
                self.error_in(p.origin, "G2020", p.line, "`release=` takes one word — `release=unused` lets the app free this picture while no page shows it");
                return None;
            }
            if !ok {
                self.error_in(p.origin, "G0057", p.line, format!("`{}=`: want {}", p.key, words.join("/")));
                return None;
            }
        }
        // A weight is one of nine names or a number: stored as the
        // number, which is what a font file holds and code writes.
        if key == PropKey::FontWeight {
            let named: Option<crate::font_style::FontWeight> = match value {
                Value::VIdent(id) => crate::font_style::FontWeight::from_word(self.page.str(id)),
                Value::VNum(number) => crate::font_style::FontWeight::from_number(number),
                Value::VRef { .. } | Value::VCall { .. } | Value::VItem(_) => None,
                _ => None,
            };
            match (named, value) {
                (Some(weight), _) => value = Value::VNum(f32::from(weight.0)),
                (None, Value::VRef { .. } | Value::VCall { .. } | Value::VItem(_)) => {}
                (None, _) => {
                    self.error_in(p.origin, "G0057", p.line, format!("`font_weight=`: want {}, or a whole number from 1 to 1000 — got `{}`", crate::font_style::FontWeight::NAMES.map(|(name, _)| name).join("/"), spell(&p.value)));
                    return None;
                }
            }
        }
        // Bool keys take true/false — without the check `overlay=maybe`
        // reads as not-overlay with a clean build.
        if key.is_bool() && !matches!(value, Value::VBool(_) | Value::VRef { .. } | Value::VCall { .. } | Value::VItem(_)) {
            self.error_in(p.origin, "G0078", p.line, format!("`{}=` is true or false — got `{}`", p.key, spell(&p.value)));
            return None;
        }
        // A touch margin grows the place a box takes a pointer. Under
        // zero it reads as none: the line would build and do nothing.
        if key.is_touch_margin() && value.as_len().is_some_and(|margin| margin.0 < 0.0) {
            self.error_in(p.origin, "G0090", p.line, format!("`{}=` under zero — a touch margin grows the place a box takes the mouse and a finger, and 0 is no margin; a box that takes them in a smaller place is a smaller box", p.key));
            return None;
        }
        if matches!(key, PropKey::RevealX | PropKey::RevealY) {
            match value {
                Value::VNum(v) if (0.0..=1.0).contains(&v) => {}
                Value::VRef { .. } | Value::VCall { .. } | Value::VItem(_) => {}
                Value::VNum(_) => {
                    self.error_in(p.origin, "G0078", p.line, format!("`{}=` is the SHOWN fraction — 0..1 (0 concealed, 1 whole)", p.key));
                    return None;
                }
                _ => {
                    self.error_in(p.origin, "G0078", p.line, format!("`{}=` takes a 0..1 number — got `{}`", p.key, spell(&p.value)));
                    return None;
                }
            }
        }
        // A property that reads a control's `$value` follows it: the
        // number here is where it starts, and every write of the control's
        // value writes the property again (`Page::value_follows`).
        // Needed because `$value` is the one `$name` that changes while
        // the page runs; without the row a label would show the starting
        // number forever. A text follows at the display step (0.1 unless
        // `round($value, step)` picked one), a number as it is.
        let is_number: bool = matches!(value, Value::VNum(_) | Value::VLen(_));
        if let (Some(root), true) = (value_of, is_number) {
            if self.in_when > 0 {
                // A `when` response is one fixed value, held while the
                // state is on: it cannot follow, and the starting number
                // would stand there looking right until the value moves.
                self.error_in(p.origin, "G0083", p.line, format!("`{}` reads the widget's `$value`, which moves while the page runs — a `when` response is one fixed value; write the property on the node line (`{}={}`) and it follows", p.key, p.key, spell(&p.value)));
                return None;
            }
            let step: f32 = round_step.unwrap_or(if key == PropKey::Text { 0.1 } else { 0.0 });
            self.prop_follow = Some((root, step));
        }
        // `text=25` / `text=$value` with a number: the digits, so a value
        // label needs no code to show its number. A followed or rounded
        // number shows at its step ("10.2", never 10.234235). A theme
        // number (`$x = 5`, `text=$x`) is read here too: a Label draws
        // text, and a number left as a reference would draw nothing.
        if key == PropKey::Text && let Value::VNum(n) = crate::runtime::deref(&self.page, NO_STR, value) {
            let digits: String = match (&self.prop_follow, round_step) {
                (Some((_, step)), _) => crate::page::value_text(n, *step),
                (None, Some(step)) => crate::page::value_text(n, step),
                (None, None) if n.fract() == 0.0 => format!("{}", n as i64),
                (None, None) => format!("{n}"),
            };
            value = Value::VText { text: self.intern(&digits), key: NO_KEY };
        }
        Some(Prop { key, value })
    }

    /// The `stops=` list's authoring rules (the addon's
    /// `_apply_gradient_stops`): a non-empty list of colors; one stop is a
    /// solid (G2003 — that's a Rectangle, the rewrite is spelled out);
    /// `@` positions all-or-none and never decreasing. Checked on the
    /// file's spelling so a message can quote it.
    /// `border_dash=[4, 1]`: a non-empty list of positive lengths in
    /// `border_thickness` units (WPF StrokeDashArray — `4 1` at a 1-epx
    /// border is 4-epx dashes, 1-epx gaps). G2009 names the bad spelling.
    /// `border_dash=` (plates, Circles) and an Arc's `dash=`: the same list
    /// of positive lengths in stroke units.
    fn check_border_dash(&mut self, word: &str, v: &AstValue, line: u32) {
        let unit: &str = if word == "dash" { "thickness" } else { "border_thickness" };
        let AstValue::List(items) = v else {
            self.error("G2009", line, format!("`{word}=` takes the dash/gap lengths — `{word}=[4, 1]` (in {unit} units)"));
            return;
        };
        if items.is_empty() {
            self.error("G2009", line, format!("`{word}=` is empty — give the dash and gap lengths (`{word}=[4, 1]`)"));
            return;
        }
        for it in items {
            match it {
                AstValue::Num { value, .. } if *value > 0.0 => {}
                other => {
                    self.error("G2009", line, format!("`{word}=` entries are positive lengths in {unit} units — got `{}`", spell(other)));
                    return;
                }
            }
        }
    }

    /// `window=[left, top, width, height]`: four numbers in the texture's
    /// own pixels, the corner at or past 0 and a positive size — a
    /// zero-sized or negative window would draw nothing and say nothing.
    fn check_window(&mut self, v: &AstValue, line: u32) {
        let nums: Option<Vec<f32>> = match v {
            AstValue::List(items) if items.len() == 4 => items.iter().map(AstValue::as_num).collect(),
            _ => None,
        };
        match nums.as_deref() {
            Some([l, t, w, h]) if *l >= 0.0 && *t >= 0.0 && *w > 0.0 && *h > 0.0 => {}
            _ => self.error("G2010", line, format!("`window=` is the texture rectangle to show — `window=[left, top, width, height]` in the texture's pixels, corner at or past 0 and a positive size, not `{}`", spell(v))),
        }
    }

    fn check_stops(&mut self, v: &AstValue, line: u32) {
        let AstValue::List(items) = v else {
            self.error("G2005", line, "`stops=` takes the gradient's color list — `stops=[white, black]` spaces evenly; @positions pin entries (`white@0, blue@0.24`)");
            return;
        };
        if items.is_empty() {
            self.error("G2005", line, "`stops=` is empty — a gradient needs colors (`stops=[white, black]`)");
            return;
        }
        let mut positioned = 0;
        let mut prev: Option<f32> = None;
        let mut decreasing: Option<(f32, f32)> = None;
        for it in items {
            let pos = match it {
                AstValue::Color { pos, .. } | AstValue::Ident { pos, .. } | AstValue::Ref { pos, .. } => *pos,
                other => {
                    self.error("G2005", line, format!("`stops=` entries are colors — got `{}`", spell(other)));
                    return;
                }
            };
            if let Some(p) = pos {
                positioned += 1;
                if let Some(q) = prev && p < q && decreasing.is_none() {
                    decreasing = Some((q, p));
                }
                prev = Some(p);
            }
        }
        if items.len() == 1 {
            let c = spell(&items[0]);
            let (name, extras) = self.stops_ctx.clone().unwrap_or_default();
            let name = if name.is_empty() { String::new() } else { format!("{name} ") };
            let drop = if extras.is_empty() { String::new() } else { format!(", dropping gradient-only `{}=`", extras.join("=`, `")) };
            self.error("G2003", line, format!("a one-stop gradient renders as a solid — that's a Rectangle: `Rectangle {name}color={c}`{drop}"));
            return;
        }
        if positioned != 0 && positioned != items.len() {
            self.error("G2005", line, format!("@positions are all-or-none — {positioned} of {} stops pinned; pin every stop (`white@0, gray@0.3, black@1`) or none (even spacing)", items.len()));
        }
        if let Some((q, p)) = decreasing {
            self.error("G2005", line, format!("stop positions never decrease — `@{p}` after `@{q}`"));
        }
    }

    /// A Gradient's own line: `stops=` is required (no hidden ramp — the
    /// box would be invisible), `fill=` is linear or radial, `angle=` aims
    /// linear fills only. The list's own rules: `check_stops`.
    fn gradient_line(&mut self, n: &AstNode, props: &[AstProp]) {
        let find = |k: &str| props.iter().find(|p| p.key == k);
        if find("stops").is_none() {
            self.error_in(n.origin, "G2005", n.line, "Gradient needs `stops=` — the colors it paints; `stops=[white, black]` fades white to black; one color is a `Rectangle`");
        }
        let fill = find("fill").and_then(|p| p.value.as_ident()).unwrap_or("linear").to_ascii_lowercase();
        if !matches!(fill.as_str(), "linear" | "radial" | "conic") {
            self.error_in(n.origin, "G2005", n.line, format!("`fill={fill}`: want linear, radial or conic"));
        }
        if find("angle").is_some() && fill != "linear" {
            self.error_in(n.origin, "G2005", n.line, "`angle=` only aims LINEAR gradients — a round fill (radial) has no direction");
        }
        // `from=`/`to=` place the ramp as 0..1 box points; `angle=` aims
        // it — the two say the same thing two ways, so spell one.
        let fromto = find("from").or_else(|| find("to"));
        if find("angle").is_some() && fromto.is_some() {
            self.error_in(n.origin, "G2005", n.line, "`angle=` next to `from=`/`to=` — both aim the ramp; spell one");
        }
        for key in ["from", "to"] {
            if let Some(p) = find(key) {
                match &p.value {
                    AstValue::Size { w: Some(x), h: Some(y) } if (0.0..=1.0).contains(x) && (0.0..=1.0).contains(y) => {}
                    AstValue::Size { .. } => self.error_in(p.origin, "G2005", p.line, format!("`{key}=` parts are 0..1 fractions of the box — `{key}=0.25x0.75`")),
                    _ => self.error_in(p.origin, "G2005", p.line, format!("`{key}=` on a Gradient is a 0..1 box point — `{key}=0.25x0.75`")),
                }
            }
        }
        // With `repeat=mirror` the ramp folds at the middle: stop
        // positions live in 0..0.5, the mirror paints the way back.
        if find("repeat").and_then(|p| p.value.as_ident()) == Some("mirror") && let Some(sp) = find("stops") && let AstValue::List(items) = &sp.value {
            for it in items {
                let pos = match it {
                    AstValue::Ref { pos, .. } => *pos,
                    AstValue::Ident { pos, .. } => *pos,
                    AstValue::Color { pos, .. } => *pos,
                    _ => None,
                };
                if pos.map(|p| p > 0.5).unwrap_or(false) {
                    self.error_in(sp.origin, "G2005", sp.line, "`repeat=mirror` folds the ramp at the middle — stop positions stop at 0.5 (the mirror paints the way back)");
                    break;
                }
            }
        }
    }

    /// `repeat x [as $b] by $b.field`: `as` names the binding (a `$ref`),
    /// `by` keys the item on that binding, and the binding may not shadow
    /// a `$` value in scope (G9002/G9003/G9004, the addon's codes). `by`
    /// is optional here: the `max=N` form has no items to key (GP27).
    fn repeat_clauses(&mut self, n: &AstNode) {
        let binding = match n.clauses.iter().find(|(k, _)| k == "as") {
            Some((_, AstValue::Ref { name, opacity: None, pos: None })) if !name.contains('.') => name.clone(),
            Some((_, v)) => {
                self.error_in(n.origin, "G9002", n.line, format!("`as` declares the item binding — `as $name`, sigil and all (got `{}`)", spell(v)));
                return;
            }
            None => "item".to_string(),
        };
        if let Some((_, v)) = n.clauses.iter().find(|(k, _)| k == "by") {
            match v {
                AstValue::Ref { name, .. } if *name == binding || name.starts_with(&format!("{binding}.")) => {}
                other => self.error_in(n.origin, "G9003", n.line, format!("`by` is a field path on the item binding — `by ${binding}.<field>` (got `{}`)", spell(other))),
            }
        }
        let id = self.page.intern_lookup(&binding);
        let shadows = (id != NO_STR && self.page.theme.iter().any(|t| t.name == id)) || self.scopes.iter().any(|s| s.contains_key(&binding));
        if shadows {
            self.error_in(n.origin, "G9004", n.line, format!("the item binding `${binding}` would shadow a `$` value in scope — rename it with `as $<other>`"));
        }
    }

    // ----- nodes ----------------------------------------------------------

    /// Compiles `n` (a child of `parent_kind`, or the root) into a temporary
    /// tree; `flatten` lays it into the arena.
    /// One node of the file into a node of the page, with everything
    /// under it (`node_inner`), compiled as a line of the file it is in.
    ///
    /// A widget's top box (`instance` given) is a line of the widget's
    /// file too, as each box is of the file it is written in: an error on
    /// it and a pick of it lead to its own line. What the line that places
    /// the widget writes onto it (its properties, `when` lines, styles)
    /// names that line's own file (`error_in`, `prop_checked`, `when`).
    fn node(&mut self, n: &AstNode, parent_kind: Option<Kind>, instance: Option<&AstNode>) -> TmpNode {
        let outer: u16 = self.enter_origin(n.origin);
        // An ad's box has one state of its own, `ad_loaded`: a `when
        // ad_loaded` line in its block, or in a block inside it, names
        // it, and host raises it (`Runtime::set_ad_loaded`).
        let is_ad_banner: bool = Kind::from_word(&n.type_word) == Some(Kind::AdBanner) && !self.widgets.contains_key(&n.type_word);
        if is_ad_banner {
            self.custom_state_stack.push(vec![crate::runtime::AD_LOADED.to_string()]);
        }
        // A WindowButton has one too, `maximized`: the program that shows
        // the page raises it while the window is as large as its screen
        // (`Runtime::set_window_maximized`).
        let is_window_button: bool = Kind::from_word(&n.type_word) == Some(Kind::WindowButton) && !self.widgets.contains_key(&n.type_word);
        if is_window_button {
            self.custom_state_stack.push(vec![crate::runtime::MAXIMIZED.to_string()]);
        }
        let mut t: TmpNode = self.node_inner(n, parent_kind, instance);
        if is_ad_banner {
            self.custom_state_stack.pop();
            let ad_loaded: StrId = self.intern(crate::runtime::AD_LOADED);
            t.custom_states.push(ad_loaded);
        }
        if is_window_button {
            self.custom_state_stack.pop();
            let maximized: StrId = self.intern(crate::runtime::MAXIMIZED);
            t.custom_states.push(maximized);
        }
        self.origin = outer;
        t
    }

    fn node_inner(&mut self, n: &AstNode, parent_kind: Option<Kind>, instance: Option<&AstNode>) -> TmpNode {
        // Widget instance: expand the body with the instance's args in scope.
        if let Some(def) = self.widgets.get(&n.type_word).cloned() {
            // Refused before any expansion: `A -> B -> A` would recurse
            // forever (the addon errors the cycle at bake too; Rust used
            // to abort the whole build with a stack overflow and no
            // message).
            if self.widget_stack.iter().any(|w| w == &n.type_word) {
                let path = self.widget_stack.join(" -> ");
                self.error_in(n.origin, "G5003", n.line, format!("widget cycle: {path} -> {} — a widget cannot contain itself", n.type_word));
                return TmpNode { node: Node::fresh(Kind::Layers, n.line), props: Vec::new(), handlers: Vec::new(), whens: Vec::new(), transitions: Vec::new(), children: Vec::new(), custom_states: Vec::new(), arrangements: (0, 0, BASE), anims: (0, 0), key_claim: 0, wearing: Vec::new(), row_body: None, driver: None, follows: Vec::new(), origin: self.origin, words: (0, 0), placings: (0, 0), depth: self.widget_depth() };
            }
            // A `for=` widget fills its host's body and nothing else —
            // anywhere else its `when` lines would answer the wrong node.
            if let Some(host) = def.host && parent_kind != Some(host) {
                self.error_in(n.origin, "G5001", n.line, format!("`{}` is `for={:?}` — it fills a {:?}'s body; instantiate it as the direct body: `{:?} name {{ {} … }}`", n.type_word, host, host, host, n.type_word));
            }
            let wired: Vec<Wire> = self.placement_wiring(n, &def);
            let mut scope = HashMap::new();
            for p in &def.params {
                scope.insert(p.key.clone(), p.value.clone());
            }
            for p in &n.props {
                if scope.contains_key(&p.key) {
                    scope.insert(p.key.clone(), p.value.clone());
                }
            }
            // A control placed in another control's body with
            // `value=$value`: its own value follows the outer one. Asked
            // before this instance's scope goes on, where the instance
            // line was written.
            let value_from: Option<String> = if def.has_contract() { n.props.iter().find(|p| p.key == "value").and_then(|p| self.widget_value_read_by(&p.value)) } else { None };
            // The item of a row gives the control its value or its range:
            // the control's root takes the field, as a row's other nodes
            // take theirs, and code's writes go there too.
            let mut of_item: Vec<Prop> = Vec::new();
            if def.has_contract() {
                for (word, key) in [("value", PropKey::Value), ("min", PropKey::Min), ("max", PropKey::Max)] {
                    let Some(written) = n.props.iter().find(|p| p.key == word) else { continue };
                    let Some(field) = self.item_field_read_by(&written.value) else { continue };
                    of_item.push(Prop { key, value: Value::VItem(field) });
                    // What reads `$value` in the body follows the root, so
                    // it starts from the widget's own number and is bound
                    // to no field itself.
                    if key == PropKey::Value && let Some(own) = def.params.iter().find(|p| p.key == word) {
                        scope.insert(word.to_string(), own.value.clone());
                    }
                }
            }
            self.scopes.push(scope);
            // Filled in below for a control, once its path is known.
            self.scope_roots.push(None);
            let mut fills = Fills::default();
            let mut inst_states: Vec<AstNode> = Vec::new();
            let (slot_names, default_slots) = declared_slots(&def.body, &self.widgets);
            for c in &n.children {
                match c {
                    AstItem::Node(k) if k.type_word == "slot" && k.name.is_some() => {
                        let fill: String = k.name.clone().unwrap_or_default();
                        // A fill is a name and a block. The slot's size
                        // and look are the widget's to say, on the slot's
                        // own line; nothing reads a word written here.
                        if let Some(p) = k.props.first() {
                            self.error_in(k.origin, "G5004", k.line, format!("`slot {fill}` here fills a slot of `{}`: the line takes a name and nothing else — `{}=` goes on the slot's own line in `{}`, or on a box inside the fill", n.type_word, p.key, n.type_word));
                        } else if !k.args.is_empty() || !k.styles.is_empty() || !k.clauses.is_empty() || !k.flags.is_empty() {
                            self.error_in(k.origin, "G5004", k.line, format!("`slot {fill}` here fills a slot of `{}`: the line takes a name and nothing else — the slot's size and look are written on its own line in `{}`", n.type_word, n.type_word));
                        }
                        if !slot_names.contains(&fill) {
                            let hint: String = match nearest_word(&fill, &slot_names.iter().map(String::as_str).collect::<Vec<&str>>()) {
                                Some(near) => format!("did you mean `{near}`?"),
                                None if slot_names.is_empty() => format!("`{}` declares no named slot", n.type_word),
                                None => format!("its slots: {}", slot_names.iter().map(|s| format!("`{s}`")).collect::<Vec<_>>().join(", ")),
                            };
                            self.error_in(k.origin, "G5004", k.line, format!("`slot {fill}` fills no slot of `{}` — {hint}", n.type_word));
                        } else if fills.named.contains_key(&fill) {
                            self.error_in(k.origin, "G5004", k.line, format!("`slot {fill}` is filled twice — one block per slot"));
                        }
                        fills.named.insert(fill, k.children.clone());
                    }
                    AstItem::Node(k) if matches!(k.type_word.as_str(), "when" | "transition") => inst_states.push(k.clone()),
                    other => fills.default.push(other.clone()),
                }
            }
            // Bare children go to the widget's default slot. With none,
            // they are built nowhere.
            if default_slots.is_empty() && let Some(first) = fills.default.iter().find_map(|i| if let AstItem::Node(k) = i { Some(k) } else { None }) {
                let way: String = if slot_names.is_empty() {
                    format!("`{}` takes no content: its body declares no `slot`", n.type_word)
                } else {
                    format!("`{}` has no default slot (a bare `slot` line in its body) — fill one of its named slots: {}", n.type_word, slot_names.iter().map(|s| format!("`slot {s} {{ … }}`")).collect::<Vec<_>>().join(", "))
                };
                self.error_in(first.origin, "G5004", first.line, format!("`{}` here would never show — {way}", first.type_word));
            }
            // An instance-line `when` may answer with `slot.` paths —
            // rewritten onto their real addresses with the same check a
            // `for=` style gets at its declaration.
            if def.has_contract() && inst_states.iter().any(|k| k.type_word == "when" && when_has_slot_path(k)) {
                let target = SlotTarget::Widget(n.type_word.clone(), slot_contract(&def.body, &self.widgets));
                for k in &mut inst_states {
                    if k.type_word == "when" {
                        self.rewrite_slot_when(k, Some(&target));
                    }
                }
            }
            self.fills.push(fills);
            let prefix = match &n.name {
                Some(name) => name.clone(),
                None => {
                    self.unnamed_instances += 1;
                    format!("#{}", self.unnamed_instances)
                }
            };
            self.prefix.push(prefix);
            self.style_scopes.push(def.styles.clone());
            self.widget_stack.push(n.type_word.clone());
            self.slot_writes.push(HashMap::new());
            if def.has_contract() {
                let root: String = self.prefix.join("/");
                if let Some(slot) = self.scope_roots.last_mut() {
                    *slot = Some(root.clone());
                }
                self.widget_scopes.insert(root);
            }
            self.custom_state_stack.push(if def.has_contract() { def.states.clone() } else { Vec::new() });
            // The widget's own arrangements: a word in a `when`,
            // `transition` or `go(…)` of its body names one of these.
            let (first, names): (u32, Vec<String>) = self.widget_arrangement_run(&n.type_word, &def.arrangements);
            let start: ArrangementId = self.placement_start(n, first, &names);
            let arranged: (u32, u32, ArrangementId) = (first, names.len() as u32, start);
            self.arrangement_scopes.push(ArrangementScope { first, names });
            // The body root's own name stays addressable (`a/root` IS the
            // instance `a` — the addon's lookup.root-self): an alias, so
            // the widget's anims and responses can target the root by the
            // name its body wrote.
            if let Some(rn) = &def.body.name {
                let full = self.prefix.join("/");
                self.root_aliases.insert(format!("{full}/{rn}"), full.clone());
            }
            // The widget's own anims, one copy per instance.
            for a in &def.anims {
                self.anim(a);
            }
            let animated: (u32, u32) = self.widget_anim_run(&n.type_word, &def.anims);
            // What the placement wires, for `emit(<signal>)` in the body.
            // A row's template is part of its page: a handler it names is
            // the page's, so it opens no level of its own.
            if def.template.is_none() {
                self.wirings.push(Wiring { widget: n.type_word.clone(), signals: def.signals.clone(), has_code: def.code.is_some(), wired: wired.clone(), line: n.line, origin: n.origin });
            }
            // Widget-line props bake onto the body root, under its own
            // (`widget X for=Radio, min_height=44` — dropping them would
            // lose the 44 silently).
            let body_baked: AstNode;
            let body: &AstNode = if def.props.is_empty() {
                &def.body
            } else {
                let mut b = def.body.clone();
                let mut props = def.props.clone();
                props.extend(b.props);
                b.props = props;
                body_baked = b;
                &body_baked
            };
            let mut t = self.node(body, parent_kind, Some(n));
            for menu in &def.menus {
                t.children.push(self.node(menu, Some(t.node.kind), None));
            }
            if self.options.keeps_word_lines && n.origin != crate::ast::ORIGIN_UNSET {
                // Its own body is the innermost: the line that places it is
                // one out. A row's template has none of its own.
                let depth: u16 = self.widget_depth() - u16::from(def.template.is_none());
                self.word_lines.note_placing(&mut t.placings, n.origin, n.line, depth);
            }
            if matches!(t.node.kind, Kind::Tabs | Kind::Dock) && t.node.name != NO_STR && let Some(own) = &def.body.name {
                let own: StrId = self.intern(own);
                self.page.tabs_roots.push((t.node.name, own));
            }
            if let Some(show) = &def.template {
                self.show_template_by_layout(&mut t, show, n.line);
                t.row_body = show.body;
            }
            if let Some(root) = value_from {
                t.follows.push((PropKey::Value, root, 0.0));
            }
            t.props.retain(|p| !of_item.iter().any(|of| of.key == p.key));
            t.props.extend(of_item);
            // The body's own responses are the definition's DEFAULTS
            // relative to this instance: an instance-site `when`
            // overriding one per state is the normal pattern, not a
            // duplicate (GPAR94's one-writer check skips them).
            for w in &mut t.whens {
                w.styled = true;
            }
            if def.template.is_none() {
                self.wirings.pop();
            }
            self.style_scopes.pop();
            self.widget_stack.pop();
            self.slot_writes.pop();
            // `when`/`transition` blocks written under the INSTANCE line
            // land on the instance root (the shipped _collect_states on
            // the root; GPAR68) — they were dropped without a word. They
            // are lines of the file that places the instance, so the
            // widget's own arrangements are set aside while they compile.
            let body_scope: Option<ArrangementScope> = self.arrangement_scopes.pop();
            for k in &inst_states {
                if k.type_word == "when" {
                    // GP37: a control's contract lists its states — a
                    // `when held` on an instance whose script never
                    // raises `held` would wait forever; refused naming
                    // what IS available (the shipped
                    // err-undeclared-contract-state).
                    if def.has_contract() {
                        let mut bad = false;
                        for word in k.name.iter().map(String::as_str).chain(k.args.iter().filter_map(|a| a.as_ident())) {
                            let control_word = CONTROL_STATE_WORDS.contains(&word);
                            let declared = def.states.iter().any(|w| w == word) || def.state_builtins.iter().any(|w| w == word);
                            let view_word = word.starts_with("screen.") || self.page.arrangements.iter().any(|a| self.page.str(*a) == word);
                            if (control_word || !view_word) && !declared {
                                let mut avail: Vec<String> = def.state_builtins.iter().chain(def.states.iter()).map(|w| format!("`{w}`")).collect();
                                if avail.is_empty() {
                                    avail.push("none".to_string());
                                }
                                self.error_in(k.origin, "G0036", k.line, format!("'{word}' isn't available on `{}` — its contract raises {}", n.type_word, avail.join(", ")));
                                bad = true;
                            }
                        }
                        if bad {
                            continue;
                        }
                    }
                    let before = self.diags.len();
                    if let Some(tw) = self.when(k, t.node.kind) {
                        t.whens.push(tw);
                    } else if k.name.as_deref().is_some_and(|word| def.arrangements.iter().any(|a| a == word)) {
                        // The widget's own arrangement, named on the
                        // instance's line: the error stands (it says
                        // whose the word is). A parked block would sit
                        // there and never answer.
                    } else {
                        // A control's OWN `state` word (`when dragging`)
                        // has nothing to bind until contract states land
                        // (GP37) — parked as a warning, never a silent
                        // drop, so copied files keep building.
                        self.diags.truncate(before);
                        self.warning_in(k.origin, "G0036", k.line, "an instance `when` names no declared state of this widget (`state a, b` in its body would declare it) — the block is parked");
                    }
                } else {
                    let tr = self.transition(k, PENDING_NODE);
                    t.transitions.push((tr, self.origin_of(k.origin)));
                }
            }
            self.arrangement_scopes.extend(body_scope);
            {
                // A hostless widget's `when screen.*` blocks pose its own
                // body (D14), and so does any widget's `when` on one of
                // its own arrangements: one copy per instance, the body's
                // names under the instance's prefix, resolved with the
                // page's top-level whens so the same one-writer and seat
                // checks apply. Every other widget-scope `when` answers
                // the hosting control (`for=`) or the control's states.
                let inst_full: String = self.prefix.join("/");
                // A seat a body's line moves a node into is the body's
                // own, so its name takes the instance's prefix as the
                // node's does (`home` is every node's word, no seat's
                // name).
                //
                // Needed because a seat's name is one per instance: with
                // the bare name a body that moves its items into its own
                // seats did not build (G1016, no such seat).
                let scoped_value = |key: &str, value: &AstValue| -> AstValue {
                    match value {
                        AstValue::Ident { word, opacity, pos } if key.ends_with(".seat") && word != "home" => AstValue::Ident { word: format!("{inst_full}/{word}"), opacity: *opacity, pos: *pos },
                        other => other.clone(),
                    }
                };
                for w in &def.whens {
                    let poses_own_body: bool = (def.host.is_none() && !def.has_contract()) || w.name.as_deref().is_some_and(|word| def.arrangements.iter().any(|a| a == word));
                    if !poses_own_body {
                        // A `for=` widget's scope responses answer the
                        // hosting control.
                        // In a row's template a bare word is the row's,
                        // so it is read as a word of the row's kind.
                        let kind: Kind = def.host.filter(|_| def.template.is_some()).unwrap_or(t.node.kind);
                        if let Some(mut tw) = self.when(w, kind) {
                            tw.host = def.host.is_some();
                            tw.template = def.template.is_some();
                            if let Some(show) = &def.template {
                                self.lift_row_words(&mut t, &mut tw, show);
                            }
                            t.whens.push(tw);
                        }
                        continue;
                    }
                    let Some(state) = self.state_word(w, true) else { continue };
                    let mut items: Vec<AstItem> = w.props.iter().map(|p| AstItem::Assign { key: format!("{inst_full}/{}", p.key), dollar: false, value: scoped_value(&p.key, &p.value), line: p.line }).collect();
                    for item in &w.children {
                        match item {
                            AstItem::Assign { key, dollar, value, line } => items.push(AstItem::Assign { key: format!("{inst_full}/{key}"), dollar: *dollar, value: scoped_value(key, value), line: *line }),
                            other => items.push(other.clone()),
                        }
                    }
                    self.deferred_whens.push((state, items, w.line, true, w.origin));
                }
            }
            // A `for=` widget's `transition` rules time the HOSTING
            // control's flips (resolved at lay time, like its `when`
            // lines); on a widget that takes input they are its default
            // feel — endpoint-less,
            // the weakest rule on the instance root (the shipped
            // contract). A hostless widget's were refused at declaration.
            for tr in &def.transitions {
                // A rule that names one of the widget's own arrangements,
                // and every rule of a widget with arrangements and no
                // host, times the flips of this instance's arrangement:
                // it sits on the instance's root, and `base` in it is the
                // instance with no arrangement on.
                let names_own: bool = tr.args.iter().filter_map(|a| a.as_ident()).chain(tr.arrows.iter().map(String::as_str)).any(|word| def.arrangements.iter().any(|a| a == word));
                if names_own || (def.host.is_none() && !def.has_contract() && !def.arrangements.is_empty()) {
                    let mut t2 = self.transition(tr, PENDING_NODE);
                    for end in [&mut t2.from, &mut t2.to] {
                        if *end == Some(State::Arrangement(BASE)) {
                            *end = Some(State::WidgetArrangement(BASE));
                        }
                    }
                    t.transitions.push((t2, self.origin_of(tr.origin)));
                    continue;
                }
                if def.has_contract() {
                    if !tr.args.is_empty() || !tr.arrows.is_empty() {
                        self.error_in(tr.origin, "G0034", tr.line, "the transition of a widget that takes input is its default feel — no endpoints (`transition duration=0.15, easing=cubic_out`); state pairs go on styles or instances");
                        continue;
                    }
                    let t2 = self.transition(tr, PENDING_NODE);
                    t.transitions.push((t2, self.origin_of(tr.origin)));
                } else if def.host.is_some() {
                    let t2 = self.transition(tr, HOST_PENDING);
                    t.transitions.push((t2, self.origin_of(tr.origin)));
                }
            }
            self.custom_state_stack.pop();
            self.arrangement_scopes.pop();
            t.arrangements = arranged;
            t.anims = animated;
            if def.has_contract() && !def.states.is_empty() {
                t.custom_states = def.states.iter().map(|w| self.intern(w)).collect();
            }
            if def.takes_input {
                t.key_claim = def.keys;
                if let Some((b, spec)) = def.behavior.clone() {
                    let selected = def.state_builtins.iter().any(|w| w == "selected");
                    self.behavior_line(&b, spec, selected);
                }
            }
            // A widget with code: its signals leave through its generated
            // routing, so the placement's wiring stays on the instance's
            // root, under each signal's name (no event has one, so input
            // never fires it): the build reads it from there.
            if def.code.is_some() {
                for wire in &wired {
                    if let Some(h) = self.code_signal_wire(wire, &def) {
                        t.handlers.push(h);
                    }
                }
            }
            // The contract's `state_builtin focused` line is the opt-in
            // that makes the instance root keyboard-reachable (GP26);
            // push_slot folds in the `keyboard_target=off` opt-out.
            if def.takes_input && def.state_builtins.iter().any(|w| w == "focused") {
                t.node.focusable = true;
            }
            // The root remembers its widget: the page build emits one
            // `<Widget>Names` struct per widget from these roots.
            // A row's template has no name a file or code could say: the
            // build writes no names for it.
            if def.template.is_none() {
                t.node.widget = self.intern(&n.type_word);
            }
            self.prefix.pop();
            self.fills.pop();
            self.scopes.pop();
            self.scope_roots.pop();
            let _ = def.line;
            return t;
        }

        // A Toolbar's lines: what it does with the tools that do not fit,
        // and the "…" button and its list for `overflow=more`.
        if n.type_word == "Toolbar" && !toolbar::is_read(n) {
            let lines: AstNode = self.toolbar_lines(n);
            let mut built: TmpNode = self.node_inner(&lines, parent_kind, instance);
            self.give_list_the_toolbars_looks(&mut built);
            return built;
        }

        // A Menu's lines, its items in a Column.
        if n.type_word == "Menu" && !menu::is_read(n) {
            let lines: AstNode = self.menu_lines(n);
            return self.menu_node(&lines, parent_kind, instance);
        }

        // A DropDown's lines, its rows in a list over the page.
        if n.type_word == "DropDown" && !drop_down::is_read(n) {
            return self.drop_down_node(n, parent_kind, instance);
        }

        // A Dock's lines: its panes, and the pools its boxes come from.
        if n.type_word == "Dock" && !dock::is_read(n) {
            let lines: AstNode = self.dock_lines(n);
            let (rewritten, _, _): (AstNode, Vec<String>, TemplateCover) = self.with_row_templates(&lines, "Tab", Kind::Tab);
            return self.node_inner(&rewritten, parent_kind, instance);
        }

        // A Document's `template` lines: what lies over the blocks of code of
        // its text, and in place of its bullets.
        if n.type_word == "Document" && Self::has_text_templates(n) {
            let lines: AstNode = self.document_lines(n);
            return self.node_inner(&lines, parent_kind, instance);
        }

        // A List's `template` lines: each is made into a widget of its
        // own, and each row with no body places them. The List's node is
        // then built from the rewritten lines.
        if matches!(n.type_word.as_str(), "List" | "Tabs" | "Tree") && n.children.iter().any(|c| matches!(c, AstItem::Node(k) if k.type_word == "template")) {
            let (row_word, row_kind): (&str, Kind) = match n.type_word.as_str() {
                "Tabs" => ("Tab", Kind::Tab),
                "Tree" => ("TreeItem", Kind::TreeItem),
                _ => ("ListItem", Kind::ListItem),
            };
            // A Tree's rows lie one way: a body for a layout has none to
            // be for.
            if n.type_word == "Tree" {
                for t in n.children.iter().filter_map(|c| if let AstItem::Node(k) = c { Some(k) } else { None }).filter(|k| k.type_word == "template") {
                    if let Some(p) = t.props.iter().find(|p| p.key == "for_layout") {
                        self.error_in(p.origin, "G9021", p.line, "`for_layout=` on a Tree's template — a Tree's rows lie top to bottom, always: write one `template TreeItem`, and let its parts follow the row's own words (`when opened`, a `$param`)");
                    }
                }
            }
            let (rewritten, states, cover): (AstNode, Vec<String>, TemplateCover) = self.with_row_templates(n, row_word, row_kind);
            self.list_templates.insert((n.line, n.name.clone()), cover);
            let mut t: TmpNode = self.node_inner(&rewritten, parent_kind, instance);
            for layout in states {
                let state: StrId = self.intern(&layout_state_name(&layout));
                t.custom_states.push(state);
            }
            return t;
        }
        if n.type_word == "template" {
            self.error_in(n.origin, "G9019", n.line, "a `template` is written in the body of a `List` or of a `Tabs`, beside its rows (`template CodeBlock` and `template Bullet` in a `Document`): it is the body each row with none takes — `List picker { template ListItem $title=\"\" { Label text=$title }  empty { }  repeat rows by $item.id { ListItem title=$item.title } }`");
            return TmpNode { node: Node::fresh(Kind::Layers, n.line), props: Vec::new(), handlers: Vec::new(), whens: Vec::new(), transitions: Vec::new(), children: Vec::new(), custom_states: Vec::new(), arrangements: (0, 0, BASE), anims: (0, 0), key_claim: 0, wearing: Vec::new(), row_body: None, driver: None, follows: Vec::new(), origin: self.origin, words: (0, 0), placings: (0, 0), depth: self.widget_depth() };
        }
        // `layout Flow { … }` inside a List: the items' container, spelled
        // by the word after `layout`. Its rules (G9017, the addon's):
        // inside a List only, a closed kind set, and it holds the rows —
        // statics stay on the List body.
        if n.type_word == "layout" {
            if parent_kind == Some(Kind::Tree) {
                self.error_in(n.origin, "G9021", n.line, "a Tree takes no `layout` block — its rows lie top to bottom, each moved in by its `level=`; write the `repeat` in the Tree's own body");
            }
            if !parent_kind.is_some_and(Kind::holds_rows) {
                self.error_in(n.origin, "G9017", n.line, "a `layout` block picks a List's rows' container — it lives inside a `List` body (or a `Tabs`')");
            }
            match n.name.as_deref() {
                Some("Row" | "Flow" | "Tiles" | "Column") => {}
                Some(w) => self.error_in(n.origin, "G9017", n.line, format!("`layout {w}` — the set is closed: Row, Flow, Tiles or Column")),
                None => self.error_in(n.origin, "G9017", n.line, "`layout` names its container kind: `layout Row {{ … }}`"),
            }
            let inner: Vec<&AstNode> = n.children.iter().filter_map(|i| if let AstItem::Node(k) = i { Some(k) } else { None }).collect();
            if self.is_in_strip {
                // The Dock puts its tabs in.
            } else if parent_kind == Some(Kind::Tabs) {
                // A Tabs' block holds its tabs: `Tab` lines written out,
                // and at most one `repeat` of them.
                if let Some(k) = inner.iter().find(|k| !matches!(k.type_word.as_str(), "Tab" | "repeat" | "when" | "transition" | "theme")) {
                    self.error_in(k.origin, "G9020", k.line, format!("`{}` in a Tabs' `layout` block — the block holds the tabs: `Tab` lines, and one `repeat` of them; a box beside the tabs is written beside the `Tabs`", k.type_word));
                }
                if inner.iter().filter(|k| k.type_word == "repeat").count() > 1 {
                    self.error_in(n.origin, "G9020", n.line, "a Tabs holds at most one `repeat` — the tabs made from data are one list; write the others out as `Tab` lines");
                }
                if !inner.iter().any(|k| matches!(k.type_word.as_str(), "Tab" | "repeat")) {
                    self.error_in(n.origin, "G9020", n.line, "an empty `layout` block holds no tab — write `Tab` lines in it, or a `repeat` of them");
                }
            } else {
                if inner.iter().any(|k| !matches!(k.type_word.as_str(), "repeat" | "when" | "transition" | "theme")) {
                    self.error_in(n.origin, "G9017", n.line, "a `layout` block holds the rows (`repeat`) — statics stay on the List body, above or below it");
                }
                if !inner.iter().any(|k| k.type_word == "repeat") {
                    self.error_in(n.origin, "G9017", n.line, "an empty `layout` block seats nothing — the rows' `repeat` goes inside it");
                }
            }
        }
        let type_word: String = if n.type_word == "layout" { n.name.clone().unwrap_or_default() } else { n.type_word.clone() };
        let n_layout: AstNode;
        let n: &AstNode = if n.type_word == "layout" {
            n_layout = AstNode { type_word: type_word.clone(), name: None, ..n.clone() };
            &n_layout
        } else {
            n
        };
        let kind = match Kind::from_word(&n.type_word) {
            Some(k) => k,
            None if n.type_word == "allow" => {
                self.error_in(n.origin, "G8003", n.line, "`allow untranslated` covers a whole file — it goes at the top of the file, not inside a node");
                Kind::Custom
            }
            None if n.type_word == "backdrop" || n.type_word == "page" => {
                self.error_in(n.origin, "G7021", n.line, format!("`{}` is not a node — write `page {{ backdrop  View root {{ … }} }}` at the top of the file: `backdrop` first, then the root", n.type_word));
                Kind::Custom
            }
            None if n.type_word == "atlas" || n.type_word == "slice" => {
                self.error_in(n.origin, "G2011", n.line, format!("`{}` is not a node — an `atlas` line sits at the top of a file, its `slice` lines inside its block", n.type_word));
                Kind::Custom
            }
            None if n.type_word == dock::PANE_TABS && !self.widgets.contains_key(&n.type_word) => {
                self.error_in(n.origin, "G7028", n.line, "`PaneTabs` outside a Dock's `template TitleBar` — it says where the tabs of a pane's window sit in that window's title bar: `template TitleBar height=34, show_under_system_title_bar_macos_linux=false { PaneTabs  WindowButton close action=close, text=\"x\" }`");
                Kind::Custom
            }
            None => {
                let mut pool: Vec<String> = KIND_WORDS.iter().map(|(w, _)| *w).chain(OWN_WIDGETS.iter().map(|own| own.name)).map(str::to_string).collect();
                pool.extend(self.widgets.keys().cloned());
                let hint = suggest(&n.type_word, &pool);
                let tail = if hint.is_empty() { String::new() } else { format!(" — {hint}") };
                self.error_in(n.origin, "G7011", n.line, format!("unknown node type `{}`{tail}", n.type_word));
                Kind::Custom
            }
        };
        if kind == Kind::View && parent_kind.is_some() {
            self.error_in(n.origin, "G7012", n.line, "`View` is the screen root only — inside the tree use `Layers` (free placement) or `Panel` (a styled box)");
        }
        // The Grid lattice is checked at load (E8/GPAR99): the row form
        // walked against `cols=`, the areas form expanded into that same
        // row structure — one lattice downstream.
        let n_grid: AstNode;
        let n: &AstNode = if kind == Kind::Grid {
            match self.grid_structure(n) {
                Some(expanded) => {
                    n_grid = expanded;
                    &n_grid
                }
                None => n,
            }
        } else {
            n
        };
        if kind == Kind::Tiles {
            self.tiles_structure(n);
        }
        // A Run is found by its name, from the sentence of the Label it
        // sits in.
        if kind == Kind::Run {
            if n.name.is_none() {
                self.error_in(n.origin, "G2028", n.line, "a `Run` needs a name: `Run docs .Link` — its Label's sentence gives words its format with `[words](docs)`");
            }
            // A Document's text marks no words for a `Run`: the looks of
            // its parts are its text theme's.
            if parent_kind == Some(Kind::Document) {
                self.error_in(n.origin, "G2028", n.line, "a Document takes no `Run` — the looks of its headings, code, links and quotes are its text theme's: `text_theme Reader { h2 font_size=22 }`, picked with `text_theme=Reader` (every text's: `theme { text_theme = Reader }`)");
            } else if parent_kind != Some(Kind::Label) {
                self.error_in(n.origin, "G2028", n.line, format!("a `Run` sits inside the Label whose `text=rich\"…\"` names it, or in a Document — here it sits in a {}", parent_name(parent_kind)));
            }
        }
        if kind == Kind::Seat {
            // A seat is an EMPTY, NAMED socket in a container (the
            // shipped fences, GPAR73): it holds only what a `when` moves
            // into it, and it sizes from its occupant.
            if n.name.is_none() {
                self.error_in(n.origin, "G1015", n.line, "seat needs a name: `seat sideSeat` — `when <state> { x.seat = sideSeat }` targets it by name");
            } else if n.name.as_deref() == Some("home") {
                self.error_in(n.origin, "G1015", n.line, "'home' is reserved — in a seat move it names the occupant's declared home; pick another seat name");
            }
            if n.children.iter().any(|c| matches!(c, AstItem::Node(k) if !matches!(k.type_word.as_str(), "when" | "transition" | "theme"))) {
                self.error_in(n.origin, "G1015", n.line, "a seat is an empty socket — it holds only what a `when` moves into it; declare the occupant in its resting home");
            }
            // FLIPs from the shipped fences (GP18's fixed sockets are
            // standing Rust design): placement words on a seat size the
            // SOCKET itself (`seat socket width=200` under a Layers), so
            // props and free parents stay legal — the kind table still
            // refuses non-box words on a seat.
        }
        if kind == Kind::GridRow && parent_kind != Some(Kind::Grid) {
            self.error_in(n.origin, "G1002", n.line, "a `row { }` is grid structure — it lives inside a Grid");
        }
        if kind == Kind::Skip && parent_kind != Some(Kind::GridRow) {
            self.error_in(n.origin, "G1002", n.line, "`skip` is grid structure — one per empty track inside a `row { }` block");
        }
        if kind == Kind::Check && self.choice_depth > 0 {
            self.error_in(n.origin, "G0068", n.line, "independent toggles don't join exclusive groups — inside `choice`, use Radio (`Check` is standalone on/off)");
        }
        if kind == Kind::Radio && self.choice_depth > 0 && n.name.is_none() && self.drop_rows != Some(drop_down::DropRows::HeardEach) {
            self.error_in(n.origin, "G0069", n.line, "Radio needs a name — the choice reports the chosen NAME (`Radio medium text=\"Medium\"`)");
        }
        // `overlay=true` cuts the box's upward size contribution;
        // `space_only` exists to HOLD a slot — the two contradict.
        if n.props.iter().any(|p| p.key == "overlay" && matches!(p.value, AstValue::Bool(true))) && n.props.iter().any(|p| p.key == "visibility" && p.value.as_ident().is_some_and(|w| w.eq_ignore_ascii_case("space_only"))) {
            self.error_in(n.origin, "G0078", n.line, "`overlay=true` with `visibility=space_only` — a seat-holder is not an overlay; a hidden overlay is `gone`");
        }
        // A bodied Radio/Check IS its body — the body replaces every
        // native visual, the label included.
        if matches!(kind, Kind::Radio | Kind::Check) && n.props.iter().any(|p| p.key == "text") && n.children.iter().any(|c| matches!(c, AstItem::Node(k) if !matches!(k.type_word.as_str(), "when" | "transition" | "theme" | "Popup" | "Menu"))) {
            self.error_in(n.origin, "G0068", n.line, format!("`text=` is the native {}'s label — a bodied {} IS its body; put a `Label` inside instead", n.type_word, n.type_word));
        }
        let signals = n.flags.iter().any(|f| f == "signals");
        let mut node = Node::fresh(kind, n.line);
        node.type_name = self.intern(&n.type_word);
        // The instance's name wins over the widget body's; body names are
        // scoped per instance (`inst/name`).
        let name = match instance.and_then(|i| i.name.clone()) {
            Some(name) => Some(self.scoped_name(&name, true)),
            None => n.name.clone().map(|nm| self.scoped_name(&nm, false)),
        };
        if let Some(name) = &name {
            if self.names.contains(name) {
                self.error_in(n.origin, "G0044", n.line, format!("node name `{name}` is used twice"));
            }
            self.names.insert(name.clone());
            node.name = self.intern(name);
        }
        let mut tmp = TmpNode { node, props: Vec::new(), handlers: Vec::new(), whens: Vec::new(), transitions: Vec::new(), children: Vec::new(), custom_states: Vec::new(), arrangements: (0, 0, BASE), anims: (0, 0), key_claim: 0, wearing: n.styles.iter().cloned().chain(instance.iter().flat_map(|i| i.styles.iter().cloned())).collect(), row_body: None, driver: None, follows: Vec::new(), origin: self.origin, words: (0, 0), placings: (0, 0), depth: self.widget_depth() };

        if kind == Kind::Gap {
            self.gap(&mut tmp.node, n, parent_kind);
            if !n.props.is_empty() {
                self.error_in(n.origin, "G0045", n.line, "`gap` takes one size word and nothing else");
            }
            // A gap IS the space (GPAR97): a child in it would never be
            // laid out.
            if !n.children.is_empty() {
                self.error_in(n.origin, "G0045", n.line, "a `gap` IS the space — it holds nothing; put the content beside it");
            }
        }
        if kind == Kind::Empty {
            // The zero-items view holds ONE child (decided 2026-08-31, E4):
            // Godot stacked several, Rust overlaid them, and neither
            // arrangement was written anywhere.
            let kids = n.children.iter().filter(|c| matches!(c, AstItem::Node(k) if !matches!(k.type_word.as_str(), "when" | "transition" | "theme"))).count();
            if kids > 1 {
                self.error_in(n.origin, "G9007", n.line, format!("`empty {{ }}` holds one child, this one has {kids} — wrap them in a Column or Layers (the arrangement is written, not guessed)"));
            }
            if n.name.is_some() || !n.args.is_empty() || !n.props.is_empty() {
                self.error_in(n.origin, "G9007", n.line, "`empty { … }` takes nothing on its line — its look lives on the child");
            }
            // The zero-items view of a repeat or of a List: anywhere else
            // nothing ever hides it.
            if !matches!(parent_kind, Some(Kind::Repeat) | Some(Kind::List) | Some(Kind::Tree)) {
                self.error_in(n.origin, "G9007", n.line, "`empty { }` is the zero-items view of a `repeat` (written first in it) or of a List — here nothing would ever hide it; a plain box shows the same");
            }
        }
        if kind == Kind::Repeat {
            self.repeat_clauses(n);
            // A repeat nobody can fill builds dead: its name is how code
            // hands it its rows, and inside another repeat's row every
            // outer row would hold one with that name.
            if n.name.is_none() {
                self.error_in(n.origin, "G9002", n.line, "a `repeat` needs a name — `repeat <name> by $item.<field>`; the name is how code hands it its rows");
            }
            if self.row_level.is_some() {
                self.error_in(n.origin, "G9018", n.line, "a `repeat` inside another repeat's row — code fills a repeat by its one name, and every outer row would hold one; put the data into one repeat");
            }
            // One `empty { }`, written first: a second one shows beside
            // the first, and one after the row reads as part of the row.
            let kids: Vec<&AstNode> = n
                .children
                .iter()
                .filter_map(|c| match c {
                    AstItem::Node(k) if !matches!(k.type_word.as_str(), "when" | "transition" | "theme") => Some(k),
                    _ => None,
                })
                .collect();
            let empties: Vec<usize> = kids.iter().enumerate().filter(|(_, k)| k.type_word == "empty").map(|(i, _)| i).collect();
            if let Some(second) = empties.get(1) {
                self.error("G9007", kids[*second].line, "one `empty { }` per repeat — the zero-items view is a single seat");
            }
            if let Some(first) = empties.first().filter(|i| **i > 0) {
                self.error("G9007", kids[*first].line, "a repeat's `empty { }` is written first, before the row");
            }
        }

        // Props: style base → node props → instance props (later wins on lookup).
        let mut all_props: Vec<AstProp> = Vec::new();
        let mut style_whens: Vec<AstNode> = Vec::new();
        let mut style_transitions: Vec<AstNode> = Vec::new();
        let mut subtree_defaults: Vec<Prop> = Vec::new();
        // The body's own `style=` sees the widget's scoped styles; the
        // instance line's does NOT — the scope belongs to the body (GP32,
        // the shipped rule).
        // The kind's theme-entry style is worn FIRST — the weakest
        // writer (GP40 step 3): every later style and prop out-ranks it
        // by the later-wins read. The entry line's own prop keys are
        // filtered out of it (the line out-ranks its style).
        // A row of a DropDown wears what the theme says of a MenuItem, as its
        // list wears what it says of a Menu (`Node::themed_kind`).
        let wear_word = if kind == Kind::Radio && self.drop_rows.is_some() { Kind::MenuItem.word() } else { instance.map_or(n.type_word.as_str(), |i| i.type_word.as_str()) };
        let entry_line_keys: Vec<String> = self.entry_styles.get(wear_word).map(|e| e.1.clone()).unwrap_or_default();
        let styles: Vec<(String, bool, bool)> = self.entry_styles.get(wear_word).map(|e| e.0.clone()).unwrap_or_default().into_iter().map(|s| (s, instance.is_some(), true)).chain(n.styles.iter().map(|s| (s.clone(), false, false))).chain(instance.iter().flat_map(|i| i.styles.iter().map(|s| (s.clone(), true, false)))).collect();
        for (s, from_instance, from_entry) in &styles {
            let resolved = if *from_instance {
                let top = self.style_scopes.pop();
                let r = self.resolve_style(s, n.line);
                if let Some(top) = top {
                    self.style_scopes.push(top);
                }
                r
            } else {
                self.resolve_style(s, n.line)
            };
            if let Some(def) = resolved {
                if let Some(target) = &def.for_target {
                    // An instance-worn style is worn by the INSTANCE
                    // (`Fader f .Thin`) — the body root underneath
                    // keeps its own kind word.
                    let worn_on = if *from_entry { wear_word } else if *from_instance { instance.map_or(n.type_word.as_str(), |i| i.type_word.as_str()) } else { n.type_word.as_str() };
                    if target != worn_on {
                        self.error_in(n.origin, "G3006", n.line, format!("style `{s}` is for {target} — applied here to {worn_on}"));
                    }
                }
                if !def.slot_props.is_empty() && let Some(w) = self.slot_writes.last_mut() {
                    for (slot, p) in &def.slot_props {
                        w.entry(slot.clone()).or_default().push(p.clone());
                    }
                }
                // GP40 step 2: a PLAIN style's contract states check
                // where the style is APPLIED — only here is the
                // wearer's contract known (`for=` styles checked at
                // their declaration; a plain box has no contract, so
                // its wear stays unchecked). A declared custom state
                // also feeds the D2 advisory.
                if def.for_target.is_none() && !def.whens.is_empty() {
                    let wearer: Option<(String, Option<ContractStates>)> = if *from_instance {
                        self.widget_stack.last().and_then(|w| self.widgets.get(w)).filter(|d| d.has_contract()).map(|d| (self.widget_stack.last().cloned().unwrap_or_default(), Some((d.states.clone(), d.state_builtins.clone()))))
                    } else if kind.is_press_surface() || matches!(kind, Kind::Slider | Kind::Input) {
                        Some((n.type_word.clone(), None))
                    } else {
                        None
                    };
                    if let Some((type_word, contract)) = wearer {
                        for w in &def.whens {
                            let words: Vec<String> = when_words(w).map(str::to_string).collect();
                            for word in words {
                                let view_word = word.starts_with("screen.") || self.page.arrangements.iter().any(|a| self.page.str(*a) == word);
                                let control_word = CONTROL_STATE_WORDS.contains(&word.as_str());
                                match &contract {
                                    Some((states, builtins)) => {
                                        let declared = states.iter().any(|x| x == &word) || builtins.iter().any(|x| x == &word);
                                        if (control_word || !view_word) && !declared {
                                            let mut avail: Vec<String> = builtins.iter().chain(states.iter()).map(|x| format!("`{x}`")).collect();
                                            if avail.is_empty() {
                                                avail.push("none".to_string());
                                            }
                                            self.error_in(w.origin, "G0036", w.line, format!("'{word}' isn't available on `{type_word}` — its contract raises {} (worn via style `{s}`)", avail.join(", ")));
                                        } else if declared && !control_word {
                                            self.d2_lands.push((s.clone(), word.clone(), type_word.clone(), def.line));
                                        }
                                    }
                                    None => {
                                        if !control_word && !view_word && !(matches!(word.as_str(), "opened" | "leaf") && type_word == "TreeItem") {
                                            self.error_in(w.origin, "G0036", w.line, format!("'{word}' isn't available on `{type_word}` — a built-in raises `held`, `hovered`, `focused`, `focus_within`, `selected`, `disabled` (worn via style `{s}`)"));
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
                if *from_entry && !entry_line_keys.is_empty() {
                    all_props.extend(def.props.iter().filter(|p| !entry_line_keys.contains(&p.key)).cloned());
                } else {
                    all_props.extend(def.props.iter().cloned());
                }
                style_whens.extend(def.whens);
                style_transitions.extend(def.transitions);
            }
        }
        all_props.extend(n.props.iter().cloned());
        // Each written line by itself: the node's own, and the line of
        // the instance that uses it.
        let posed_name: Option<String> = instance.and_then(|i| i.name.clone()).or_else(|| n.name.clone());
        let pane_side: Option<usize> = self.pane_side.take();
        self.size_pair_guard(&n.props, &n.args, posed_name.as_deref(), pane_side);
        if let Some(i) = instance {
            self.size_pair_guard(&i.props, &i.args, posed_name.as_deref(), pane_side);
        }
        for c in &n.children {
            if let AstItem::Node(t) = c && t.type_word == "theme" {
                // `theme font=…` inside a block: a default for this subtree
                // (font inherits down the draw walk). A variant block
                // here (`theme dark { }`) would be a silent no-op.
                if t.name.is_some() || !t.children.is_empty() || !t.args.is_empty() {
                    self.error_in(t.origin, "G3006", t.line, "a theme override inside a node is props on one line: `theme font=$x` — theme variants (`theme dark { $name = value }`) go at the top of the file");
                    continue;
                }
                // A subtree's text defaults: the words flow down to
                // the text inside (`Resolved::inherited`), so they are
                // legal on any box here — checked against Label's row,
                // the kind that shows text.
                for p in &t.props {
                    let key = PropKey::from_word(&p.key);
                    if !matches!(key, Some(PropKey::Font | PropKey::FontSize | PropKey::FontColor | PropKey::FontWeight | PropKey::TextTheme)) {
                        self.error_in(p.origin, "G3006", p.line, format!("`theme {}=` inside a block sets a text default for everything under it — the words are `font`, `font_size`, `font_color`, `font_weight`, `text_theme`", p.key));
                        continue;
                    }
                    if let Some(prop) = self.prop(p, Kind::Label) {
                        subtree_defaults.push(prop);
                    }
                }
            }
        }
        // Which `on:` words of `all_props` came from an instance's line,
        // by their place among the `on:` words: the first `own_on` are
        // the node's own lines', the rest the hooks (`on:show=play(…)`)
        // of the instance this node is the root of. The instance's other
        // `on:` words wire the widget's signals (`placement_wiring`) and
        // never land here.
        //
        // Needed because a hook is a line of the file that places the
        // instance: `play(x)` in it names that file's anim, not one of the
        // widget's own. Counted, so no word is copied: nothing between
        // here and the loop that reads them adds, drops or reorders an
        // `on:` word.
        let own_on: usize = all_props.iter().filter(|p| p.key.starts_with("on:")).count();
        if let Some(i) = instance {
            let params: Vec<String> = self.scopes.last().map(|s| s.keys().cloned().collect()).unwrap_or_default();
            all_props.extend(i.props.iter().filter(|p| !params.contains(&p.key) && p.key != PLACEMENT_START && p.key.strip_prefix("on:").is_none_or(|word| PLACEMENT_HOOKS.contains(&word))).cloned());
        }
        // A body root that is a behavior's: its change carries the
        // behavior's value, and it takes `press` and `release`.
        let behavior_payload: Option<Payload> = if instance.is_some() { self.widget_stack.last().and_then(|w| self.widgets.get(w)).and_then(|d| d.behavior.as_ref().map(|(_, spec)| spec.payload)) } else { None };
        // `slot.<name>.<prop>=` written on a line (a widget instance,
        // or a built-in with parts): checked against the contract
        // standing here, then delivered to the slot node / the node word
        // its drawing reads — the same check a `for=` style gets at its
        // declaration.
        if all_props.iter().any(|p| p.key.starts_with("slot.")) {
            let shown = instance.map_or(n.type_word.as_str(), |i| i.type_word.as_str()).to_string();
            let target: Option<SlotTarget> = if builtin_slots(kind).is_some() {
                Some(SlotTarget::Builtin(kind, n.type_word.clone()))
            } else if instance.is_some() {
                match self.widget_stack.last().and_then(|w| self.widgets.get(w)) {
                    Some(d) if d.has_contract() => Some(SlotTarget::Widget(shown.clone(), slot_contract(&d.body, &self.widgets))),
                    _ => None,
                }
            } else {
                None
            };
            let mut kept: Vec<AstProp> = Vec::new();
            for p in std::mem::take(&mut all_props) {
                if !p.key.starts_with("slot.") {
                    kept.push(p);
                    continue;
                }
                match &target {
                    None => self.error_in(p.origin, "G3002", p.line, format!("`{}`: a {shown} has no slots to restyle — slot paths restyle a widget's slots (a `for=` style, or the line that places the widget)", p.key)),
                    Some(t) => {
                        if let Some((slot, ap)) = self.slot_path(&p, t, false) {
                            if slot.is_empty() {
                                kept.push(ap);
                            } else if let Some(w) = self.slot_writes.last_mut() {
                                w.entry(slot).or_default().push(ap);
                            }
                        }
                    }
                }
            }
            all_props = kept;
        }
        if signals {
            self.error_in(n.origin, "G5010", n.line, "the `signals` word is gone — a node in a widget raises the widget's signal by its own line (`on:activate=emit(<signal>)`, the signal on the widget's `signal` line), and the line that places the widget wires it (`on:<signal>=<Handler>`)".to_string());
        }
        // Positional size arg: `Button 44x44`.
        for a in n.args.iter().chain(instance.iter().flat_map(|i| i.args.iter())) {
            if let AstValue::Size { .. } = a {
                all_props.push(AstProp { key: "size".to_string(), value: a.clone(), line: n.line, origin: n.origin });
            } else if kind != Kind::Gap && kind != Kind::Repeat {
                let msg = match a {
                    AstValue::Ident { word, .. } if word == "true" || word == "false" => format!("`{word}` is a value, not a name — a property is `key=value` (`selected={word}`)"),
                    // Needed so a state word never doubles as a node's
                    // address: `transition base -> held` next to a child
                    // called `base` would read as two things (reserved
                    // everywhere, as `match` is in Rust — E5, 2026-08-31).
                    AstValue::Ident { word, .. } if word == "base" || word == "any" => format!("`{word}` is reserved (a state endpoint) and cannot name a node — pick another name"),
                    other => format!("unexpected `{}` on `{}` — a property is `key=value`", spell(other), n.type_word),
                };
                self.error_in(n.origin, "G0046", n.line, msg);
            }
        }
        if kind == Kind::Slot {
            // The writes routed to this slot land now — after the slot
            // line's own words, so the wearer's write wins the
            // later-wins read (body default < style < instance line,
            // approved 2026-09-02).
            if let Some(name) = &n.name && let Some(w) = self.slot_writes.last_mut() && let Some(list) = w.remove(name) {
                all_props.extend(list);
            }
            tmp.node.auto = self.automatic(n, parent_kind);
            // A position slot rides its content's size: `width=fill`
            // content in an unsized slot has nothing to fill and would
            // vanish silently (the addon's user-caught thumb). The slot
            // line sizing itself keeps the form legal.
            if matches!(tmp.node.auto, Auto::Position(_)) && !all_props.iter().any(|p| p.key == "width") {
                let fill_child = n.children.iter().any(|c| matches!(c, AstItem::Node(k) if k.props.iter().any(|p| p.key == "width" && matches!(&p.value, AstValue::Ident { word, .. } if word.eq_ignore_ascii_case("fill")))));
                if fill_child {
                    self.error_in(n.origin, "G5106", n.line, "an `automatic=position` slot takes its width from its content — `width=fill` there has nothing to fill; size the slot line (`slot thumb width=20`) or the content");
                }
            }
        }
        if kind == Kind::Gradient {
            self.gradient_line(n, &all_props);
            let extras: Vec<String> = all_props.iter().filter(|p| matches!(p.key.as_str(), "fill" | "angle" | "repeat" | "from" | "to")).map(|p| p.key.clone()).collect();
            self.stops_ctx = Some((n.name.clone().unwrap_or_default(), extras));
        }

        // The page a `ChildPage` box takes, with that page's signals.
        let child_page_signals: Option<Vec<SignalDecl>> = if kind == Kind::ChildPage { self.child_page_line(n) } else { None };
        let mut placement_props: Vec<Prop> = Vec::new();
        let mut on_seen: usize = 0;
        let words_from: u32 = self.word_lines.words.len() as u32;
        for p in &all_props {
            if p.key == "seat" {
                // Re-parenting is view geometry, not a node's own look
                // (GPAR73, the shipped rule).
                self.error_in(p.origin, "G1016", p.line, "a seat move is a view-level `when` response — `when <state> { node.seat = seatName }`; the declared home is where the node rests");
                continue;
            }
            if kind == Kind::Repeat && p.key == "capacity" {
                continue;
            }
            if kind == Kind::Repeat && p.key == "max" {
                // A max that grows would lie and a max that refused would
                // truncate rows on screen — the reservation word says
                // what it is (user design 2026-08-31).
                self.error_in(p.origin, "G0035", p.line, "`max=` is spelled `capacity=` — a reservation the rows grow past, never a ceiling");
                continue;
            }
            // A signal of the child page, wired to a handler of this page:
            // no event of the box itself.
            if kind == Kind::ChildPage && let Some(signal) = p.key.strip_prefix("on:").filter(|word| !EVENTS.contains(word)) {
                on_seen += 1;
                if let Some(handler) = self.child_page_wire(n, signal, p, child_page_signals.as_ref()) {
                    tmp.handlers.push(handler);
                }
                continue;
            }
            if let Some(action) = p.key.strip_prefix("on:") {
                let is_own: bool = on_seen < own_on;
                on_seen += 1;
                if action == "arrangement_settled" && !self.check_arrangement_settled_place(instance.is_some(), parent_kind.is_none(), p.line) {
                    continue;
                }
                self.unheard = None;
                let handler: Option<OnHandler> = if is_own {
                    let carries: EventCarries = event_carries(action, kind, behavior_payload);
                    self.on_word(action, p, kind, carries)
                } else {
                    // The instance's hook, one file out.
                    let kept: usize = self.arrangement_scopes.len().saturating_sub(1);
                    let set_aside: Vec<ArrangementScope> = self.arrangement_scopes.split_off(kept);
                    let h: Option<OnHandler> = self.handler(action, p);
                    self.arrangement_scopes.extend(set_aside);
                    h
                };
                // Checked even when the word is wired nowhere: the line is
                // still written on this node.
                self.check_event_kind(action, kind, behavior_payload.is_some(), p.line);
                if let Some(mut h) = handler {
                    // A handler the line names itself carries the
                    // arrangement landed in, as its level's enum. A
                    // signal raised here carries nothing.
                    if action == "arrangement_settled" && matches!(p.value, AstValue::Ident { .. }) && matches!(h.action, Action::Named(_)) {
                        h.value = HandlerValue::ValueArrangement;
                    }
                    // A handler the line names itself carries the link
                    // pressed (`Handler::Retry(LinkId)`).
                    if action == "run_activate" && matches!(p.value, AstValue::Ident { .. }) && matches!(h.action, Action::Named(_)) {
                        h.value = HandlerValue::ValueLink;
                    }
                    // ... and the task a tap flipped
                    // (`Handler::TaskTicked(TaskToggle)`).
                    if action == "task_toggle" && matches!(p.value, AstValue::Ident { .. }) && matches!(h.action, Action::Named(_)) {
                        h.value = HandlerValue::ValueTask;
                    }
                    // ... and the place a tab was dragged to
                    // (`Handler::TabMoved(Tab, usize)`).
                    if action == "reorder" && matches!(p.value, AstValue::Ident { .. }) && matches!(h.action, Action::Named(_)) {
                        h.value = HandlerValue::ValuePlace;
                    }
                    // ... and where the pointer is that dragged a tab out
                    // of its strip (`Handler::TabDraggedOut(Tab, PointEpx)`),
                    // or a row (`Handler::RowDraggedOut(ItemKey, PointEpx)`).
                    if action == "drag_out" && matches!(p.value, AstValue::Ident { .. }) && matches!(h.action, Action::Named(_)) {
                        h.value = HandlerValue::ValuePoint;
                    }
                    // A handler the node's own `on:change=` or `on:edit=`
                    // names carries the value the event gives: a Toggle's
                    // or a Check's new side (`Handler::DarkChanged(bool)`),
                    // a Slider's number (`Handler::SizeChanged(f32)`, the
                    // type gogo keeps a number in).
                    if is_own && matches!(p.value, AstValue::Ident { .. }) && matches!(h.action, Action::Named(_)) {
                        match event_carries(action, kind, behavior_payload) {
                            EventCarries::OnOff => h.value = HandlerValue::ValueBool,
                            EventCarries::Number => h.value = HandlerValue::ValueF32,
                            EventCarries::Nothing | EventCarries::Other => {}
                        }
                    }
                    tmp.handlers.push(h);
                }
                continue;
            }
            let Some(prop) = self.prop(p, kind) else { continue };
            if self.options.keeps_word_lines && p.origin != crate::ast::ORIGIN_UNSET {
                self.word_lines.words.push((prop.key, p.origin, p.line));
            }
            if let Some((root, step)) = self.prop_follow.take() {
                // The control's value writes this property; a `when` on
                // the same node holding the same key is a second writer —
                // they would fight on every flip (G4003).
                let fights = n.children.iter().any(|c| match c {
                    AstItem::Node(k) if k.type_word == "when" => k.props.iter().any(|wp| wp.key == p.key) || k.children.iter().any(|ci| matches!(ci, AstItem::Assign { key, dollar: false, .. } if *key == p.key)),
                    _ => false,
                });
                if fights {
                    self.error_in(p.origin, "G4003", p.line, format!("'{}' follows the widget's `$value` AND is held by a `when` on this node — two writers would fight on every flip", p.key));
                }
                tmp.follows.push((prop.key, root, step));
            }
            // Cell words belong to the PARENT's lattice. Needed because a
            // cell word off its lattice lays out nothing — refused, naming
            // the parent it sits in.
            if GRID_CELL.contains(&prop.key) && !matches!(parent_kind, Some(Kind::Grid | Kind::GridRow)) {
                self.error_in(p.origin, "G2002", p.line, format!("`{}=` is a Grid cell word — this box sits in a {}", p.key, parent_name(parent_kind)));
                continue;
            }
            if TILES_CELL.contains(&prop.key) && parent_kind != Some(Kind::Tiles) {
                self.error_in(p.origin, "G2002", p.line, format!("`{}=` is a Tiles cell word — this box sits in a {}", p.key, parent_name(parent_kind)));
                continue;
            }
            if prop.key.is_placement() {
                // An item's field in a placement word (`width=$item.w`):
                // the row's number arrives with its item, through the prop
                // kept here for the row's bind site. A `$value`
                // (`height=$tall`) that a theme variant gives another value
                // is kept too: a page read in that variant reads it again
                // (`Runtime::set_theme_variant`). The `theme` blocks were
                // read before the boxes (pass 1).
                let is_of_variant = |name: StrId| self.page.theme.iter().any(|entry| entry.variant != NO_STR && entry.name == name);
                if matches!(prop.value, Value::VItem(_)) || matches!(prop.value, Value::VRef { name, .. } if is_of_variant(name)) {
                    tmp.props.push(prop);
                }
                placement_props.push(prop);
            } else {
                tmp.props.push(prop);
            }
        }
        self.stops_ctx = None;
        tmp.words = (words_from, self.word_lines.words.len() as u32 - words_from);
        tmp.props.extend(subtree_defaults);
        // A Run takes no room, draws nothing and takes no touch: it is a
        // format for its Label's words.
        if kind == Kind::Run {
            let gone: Value = self.value(&AstValue::Ident { word: Visibility::Gone.word().to_string(), opacity: None, pos: None }, n.line, Some(PropKey::Visibility));
            tmp.props.push(Prop { key: PropKey::Visibility, value: gone });
        }
        // A control in a widget's body with no `on:` line sends nothing: a
        // page hears a widget only through its signals.
        if own_on == 0 && !self.wirings.is_empty() && matches!(kind, Kind::Button | Kind::Check | Kind::Toggle | Kind::Slider | Kind::Input) {
            let widget: String = self.wirings.last().map(|w| w.widget.clone()).unwrap_or_default();
            let shown: String = n.name.clone().map_or(format!("a {kind:?}"), |name| format!("`{} {name}`", n.type_word));
            let event: &str = if matches!(kind, Kind::Slider | Kind::Input) { "change" } else { "activate" };
            self.warning_in(n.origin, "G5009", n.line, format!("{shown} in widget `{widget}` sends nothing: it has no `on:` line — raise a signal of the widget (`on:{event}=emit(<signal>)`), or in a widget with code name its handler (`on:{event}=<Name>`)"));
        }
        tmp.node.placement = self.placement(&placement_props, n.line);
        let mut padding_written: [bool; 4] = [false; 4];
        for p in &placement_props {
            match p.key {
                PropKey::Padding => padding_written = [true; 4],
                PropKey::PaddingLeft => padding_written[0] = true,
                PropKey::PaddingTop => padding_written[1] = true,
                PropKey::PaddingRight => padding_written[2] = true,
                PropKey::PaddingBottom => padding_written[3] = true,
                _ => {}
            }
        }
        tmp.driver = self.pending_driver.take();
        self.container_child_guard(n, &tmp.node.placement, parent_kind, kind);
        if kind.is_scroller() {
            self.scrollbar_side_guard(n, kind);
        }
        if kind == Kind::Scroll {
            self.scroll_guard(n, &tmp.node.placement);
        }
        if kind == Kind::Tabs && !dock::is_made_name(n.name.as_deref()) {
            self.check_tabs_body(n);
        }
        if kind.holds_rows() {
            // The List self-scrolls on its layout's axis (D121/D128): a
            // `layout Row` strip pans sideways, everything else scrolls
            // down. Viewport doctrine (D121): an unplaced List EXPANDS on
            // that axis to the room its parent offers; a hug there (D123)
            // is the author's opt-out — the box is the content — and the
            // scroll axis' `max_*` cap (D124) bounds only that hug (on any
            // other size the cap would fight the viewport: refused whole).
            let horizontal = n.children.iter().any(|c| matches!(c, AstItem::Node(k) if k.type_word == "layout" && k.name.as_deref() == Some("Row")));
            self.list_sizes_unwritten.push((n.line, tmp.node.name, tmp.node.placement.width == Len::Unset, tmp.node.placement.height == Len::Unset));
            if let Some(cover) = self.list_templates.remove(&(n.line, n.name.clone())) {
                self.list_covers.push((n.line, tmp.node.name, cover));
            }
            let p = &mut tmp.node.placement;
            if horizontal {
                if p.width == Len::Unset {
                    p.width = Len::Fill(1.0);
                }
                if (p.max_width.is_some() || p.max_width_fill) && !matches!(p.width, Len::Hug(_)) {
                    self.error_in(n.origin, "G1018", n.line, "a row-layout List's `max_width=` caps `width=hug` — write `width=hug` (the strip grows with its rows to the cap, then scrolls)");
                }
                if p.max_height.is_some() || p.max_height_fill {
                    self.error_in(n.origin, "G9017", n.line, "a Row strip runs SIDEWAYS — it caps with `max_width=`, not `max_height=`");
                }
            } else {
                if p.height == Len::Unset {
                    p.height = Len::Fill(1.0);
                }
                if (p.max_height.is_some() || p.max_height_fill) && !matches!(p.height, Len::Hug(_)) {
                    self.error_in(n.origin, "G1018", n.line, "a List's `max_height=` caps `height=hug` — write `height=hug` (the box grows with its rows to the cap, then scrolls)");
                }
            }
        }
        if kind == Kind::Button {
            self.check_autorepeat(&tmp, n.line);
        }
        // The lines of a block of code take the room that the boxes beside them
        // leave.
        if kind == Kind::CodeLines {
            self.has_code_lines = true;
            if tmp.node.placement.width == Len::Unset {
                tmp.node.placement.width = Len::Fill(1.0);
            }
        }
        // Two words of an Input that its count of lines makes pointless.
        if kind == Kind::Input {
            let has = |key: PropKey| tmp.props.iter().any(|pr| pr.key == key);
            let is_multiline: bool = tmp.props.iter().rev().find(|pr| pr.key == PropKey::Multiline).is_some_and(|pr| pr.value != Value::VBool(false));
            if has(PropKey::CommitOnEnter) && !is_multiline {
                self.error_in(n.origin, "G2040", n.line, "`commit_on_enter=` says what Enter does in an Input of many lines — this one has one line, and Enter always commits it; write `multiline=true` beside it, or drop the word");
            }
            if has(PropKey::UnusedKeysTo) && is_multiline {
                self.error_in(n.origin, "G2040", n.line, "`unused_keys_to=` on an Input with `multiline=true` — Up, Down, Page Up and Page Down go from line to line there, so no key is left for the list; drop one of the two");
            }
        }
        // An Image showing an atlas slice: the slice already IS a part of
        // its picture, and a 9-slice always fills its rectangle.
        let mut image_line_at: Option<usize> = None;
        if kind == Kind::Image {
            let source: Option<Value> = tmp.props.iter().rev().find(|pr| pr.key == PropKey::Source).map(|pr| pr.value);
            let release: bool = tmp.props.iter().any(|pr| pr.key == PropKey::Release);
            let slice: Option<ImageSlice> = match source {
                Some(Value::VImage(k)) => self.slice_def(k),
                _ => None,
            };
            // The line declares its picture for `release=` (the atlas line
            // declares an atlas picture).
            match source {
                Some(Value::VImage(k)) if slice.is_none() && k != crate::page::NO_IMAGE => {
                    self.with_images(|im| im.release_lines.push((k, release)));
                    // Kept for the build's warning of a picture that
                    // moves and that no anim plays (`UnplayedPicture`).
                    let outer: u16 = std::mem::replace(&mut self.origin, n.origin);
                    let file: String = self.origin_file();
                    self.origin = outer;
                    let scope: String = self.prefix.join("/");
                    let name: Option<String> = n.name.as_ref().map(|name| if scope.is_empty() { name.clone() } else { format!("{scope}/{name}") });
                    let says_is_playing: bool = tmp.props.iter().any(|pr| pr.key == PropKey::IsPlaying);
                    image_line_at = Some(self.image_lines.len());
                    self.image_lines.push((UnplayedPicture { picture: k, line: n.line, file, node: name }, says_is_playing));
                }
                _ if release && slice.is_some() => {
                    self.error_in(n.origin, "G2020", n.line, "this Image shows an atlas slice — the `atlas` line declares the picture, so `release=unused` goes there");
                }
                _ => {}
            }
            if let Some(s) = slice {
                if tmp.props.iter().any(|pr| pr.key == PropKey::Window) {
                    self.error_in(n.origin, "G2018", n.line, "`window=` shows a part of a whole picture — this Image shows an atlas slice, which already is one; declare a smaller slice instead");
                }
                if s.has_edge() && tmp.props.iter().any(|pr| pr.key == PropKey::Fit) {
                    self.error_in(n.origin, "G2018", n.line, "`fit=` does nothing on a 9-slice (a slice with `edge=`) — it always fills the Image's rectangle; drop `fit=`");
                }
            }
        }
        // A Surface says how the program's code fills it, and takes the
        // words of that way of drawing alone.
        if kind == Kind::Surface {
            let word: Option<&str> = tmp.props.iter().rev().find(|pr| pr.key == PropKey::Draw).and_then(|pr| pr.value.word(&self.page, PropKey::Draw));
            let draw: Option<crate::surface::SurfaceDraw> = match word {
                Some("picture") => Some(crate::surface::SurfaceDraw::Picture),
                Some("commands") => Some(crate::surface::SurfaceDraw::Commands),
                Some("gpu") => Some(crate::surface::SurfaceDraw::Gpu),
                _ => None,
            };
            // A `draw=` with a word that is none of the set was refused
            // where it was read (G0057): one error for one slip.
            if draw.is_none() && !n.props.iter().any(|p| p.key == "draw") {
                self.error_in(n.origin, "G7015", n.line, "a Surface says how the program's code fills it — write `draw=picture` (code hands over one picture), `draw=commands` (code writes gogo draw commands) or `draw=gpu` (code makes its own GPU draw calls); there is no default");
            }
            // `depth=` is written out: the build reads it off the line to
            // know whether the program has a depth buffer.
            if let Some(depth) = tmp.props.iter().rev().find(|pr| pr.key == PropKey::Depth) && !matches!(depth.value, Value::VBool(_)) {
                self.error_in(n.origin, "G7018", n.line, "`depth=` is written out as `true` or `false` — whether the program has a depth buffer is fixed when the program is built, so no name and no row's field can say it");
            }
            for (key, of) in [(PropKey::Fit, crate::surface::SurfaceDraw::Picture), (PropKey::Window, crate::surface::SurfaceDraw::Picture), (PropKey::Sampling, crate::surface::SurfaceDraw::Picture), (PropKey::ClipContents, crate::surface::SurfaceDraw::Commands), (PropKey::Depth, crate::surface::SurfaceDraw::Gpu)] {
                if let (Some(draw), true) = (draw, tmp.props.iter().any(|pr| pr.key == key)) && draw != of {
                    self.error_in(n.origin, "G7016", n.line, format!("`{}=` belongs to a `draw={}` Surface — this one says `draw={}`", key.word(), of.word(), draw.word()));
                }
            }
        }
        // An ad's box is as tall as its banner: the ad service says how
        // tall for the box's width, so no line and no style writes it.
        if kind == Kind::AdBanner {
            // Every placement word of the line and of its styles, a size
            // pair included (`320x50` is `size=`).
            let word: Option<&'static str> = placement_props.iter().find(|pr| matches!(pr.key, PropKey::Height | PropKey::MinHeight | PropKey::MaxHeight | PropKey::Size | PropKey::MinSize)).map(|pr| pr.key.word());
            if let Some(word) = word {
                let written: String = if word == "size" && !n.props.iter().any(|p| p.key == "size") { "a size pair".to_string() } else { format!("`{word}=`") };
                self.error_in(n.origin, "G7022", n.line, format!("an AdBanner is as tall as its ad — the ad service says how tall a banner is for the box's width, so {written} has nothing to say here; write the width alone (`width=fill`, a number, or no width for the standard banner)"));
            }
        }
        // A Popup says the side it opens on. It sits on the page's root
        // and sizes nothing there; where the root puts it does not show,
        // each frame moves it to its place (`popup::seat_popups`).
        if kind == Kind::Popup {
            let word_of = |key: PropKey| -> Option<Option<&str>> {
                tmp.props.iter().rev().find(|pr| pr.key == key).map(|pr| pr.value.word(&self.page, key))
            };
            let side: Option<Option<&str>> = word_of(PropKey::Side);
            let align: Option<Option<&str>> = word_of(PropKey::Align);
            let is_side_known: bool = side.is_some_and(|word| word.and_then(crate::popup::PopupSide::from_word).is_some());
            let is_align_known: bool = align.is_none_or(|word| word.and_then(crate::popup::PopupAlign::from_word).is_some());
            if side.is_none() {
                self.error_in(n.origin, "G7020", n.line, "a Popup says the side of its parent it opens on — write `side=top`, `side=bottom`, `side=left` or `side=right`; there is no default");
            } else if !is_side_known {
                self.error_in(n.origin, "G7020", n.line, "`side=` takes `top`, `bottom`, `left` or `right` — the side of its parent's rectangle the Popup opens on");
            }
            if !is_align_known {
                self.error_in(n.origin, "G7020", n.line, "`align=` takes `start`, `center` or `end` — where the Popup sits along the side it opens on; unwritten it is centered");
            }
            if tmp.node.placement.halign == Align::AlignUnset {
                tmp.node.placement.halign = Align::Start;
            }
            if tmp.node.placement.valign == Align::AlignUnset {
                tmp.node.placement.valign = Align::Start;
            }
            if !tmp.props.iter().any(|pr| pr.key == PropKey::Overlay) {
                tmp.props.insert(0, Prop { key: PropKey::Overlay, value: Value::VBool(true) });
            }
        }
        // `aspect=` is a relation: ONE spelled axis drives, the other is
        // derived; both `fill` = the largest ratio box that fits (GPAR80,
        // the addon's _aspect_fit rules). Fenced here — the checks need
        // the compiled placement AND the prop value, and `aspect` is not a
        // placement key (layout reads it from the props).
        if let Some(av) = tmp.props.iter().rev().find(|pr| pr.key == PropKey::Aspect).map(|pr| pr.value) {
            let pl = tmp.node.placement;
            let natural = matches!(av, Value::VIdent(w) if self.page.str(w) == "natural");
            // A picture has a shape: an Image's file, or the one code
            // hands a `Surface draw=picture`.
            let is_picture_surface: bool = kind == Kind::Surface && tmp.props.iter().rev().find(|pr| pr.key == PropKey::Draw).is_some_and(|pr| pr.value.word(&self.page, PropKey::Draw) == Some("picture"));
            match av {
                Value::VNum(x) if x <= 0.0 => {
                    self.error_in(n.origin, "G1017", n.line, "`aspect=` wants a positive ratio (width/height)");
                }
                Value::VNum(_) | Value::VRef { .. } => {}
                Value::VIdent(_) if natural && (kind == Kind::Image || is_picture_surface) => {}
                Value::VIdent(_) if natural => {
                    self.error_in(n.origin, "G1017", n.line, "`aspect=natural` follows the shape of a picture — only an Image or a `Surface draw=picture` shows one");
                }
                _ => {
                    self.error_in(n.origin, "G1017", n.line, "`aspect=` wants a positive ratio (width/height) or, on an Image or a `Surface draw=picture`, `natural`");
                }
            }
            if !natural && !matches!(av, Value::VRef { .. }) {
                if matches!(pl.width, Len::Hug(_)) || matches!(pl.height, Len::Hug(_)) {
                    self.error_in(n.origin, "G1017", n.line, "`aspect=` with a hug axis: hug is content-sized, nothing is left to derive");
                } else if matches!(pl.width, Len::Exact(_)) && matches!(pl.height, Len::Exact(_)) {
                    self.error_in(n.origin, "G1017", n.line, "`aspect=` with both sizes spelled: the ratio IS the second size — drop one");
                }
                if pl.max_width.is_some() || pl.max_height.is_some() || pl.max_width_fill || pl.max_height_fill {
                    self.error_in(n.origin, "G1017", n.line, "a `max_*` cap cannot combine with `aspect=` — the clamp would break the ratio");
                }
                // The side the ratio works out takes no floor: the layout
                // sets it from the other side and never reads the floor.
                // Which side that is follows `layout::aspect_drive`.
                let spelled = |len: Len| matches!(len, Len::Exact(_) | Len::Fill(_));
                let both_follow: bool = (matches!(pl.width, Len::Fill(_)) && matches!(pl.height, Len::Fill(_))) || (pl.width == Len::Unset && pl.height == Len::Unset);
                let height_drives: bool = matches!(pl.height, Len::Exact(_)) || (matches!(pl.height, Len::Fill(_)) && !spelled(pl.width));
                for (word, floor, follows) in [("width", pl.min_width, both_follow || height_drives), ("height", pl.min_height, both_follow || !height_drives)] {
                    if floor > Epx(0.0) && follows {
                        self.error_in(n.origin, "G1017", n.line, format!("`min_{word}=` beside `aspect=`: the {word} follows the ratio here and its floor is never read — put the floor on the side that drives the ratio, or drop it"));
                    }
                }
                if parent_kind.map(|k| k.is_stack() || matches!(k, Kind::Flow | Kind::Grid | Kind::GridRow | Kind::Tiles)).unwrap_or(false) {
                    self.error_in(n.origin, "G1017", n.line, "`aspect=` needs a free parent (Layers, View, Panel) — a container seats its children and owns both axes");
                }
            }
        }
        // Start states the file declares; the Runtime seeds from them.
        for prop in &tmp.props {
            match (prop.key, prop.value) {
                (PropKey::SelectedProp, Value::VBool(true)) => tmp.node.initial_states |= SELECTED,
                // `Toggle value=1` starts ON (shipped D113): the declared
                // fraction is birth truth — no phantom change event.
                (PropKey::Value, Value::VNum(v)) if tmp.node.kind == Kind::Toggle && v >= 0.5 => tmp.node.initial_states |= SELECTED,
                (PropKey::Disabled, Value::VBool(true)) => tmp.node.initial_states |= DISABLED,
                (PropKey::LeafProp, Value::VBool(true)) => tmp.node.initial_states |= LEAF,
                _ => {}
            }
        }
        // A wrap label whose width never binds (G1004, the spec's lint):
        // hug measures unwrapped, so the text stays one line.
        if kind == Kind::Label && tmp.props.iter().any(|p| p.key == PropKey::Wrap && p.value == Value::VBool(true)) {
            let pl = &tmp.node.placement;
            if matches!(pl.width, Len::Hug(_)) && pl.max_width.is_none() && !pl.max_width_fill {
                self.warning_in(n.origin, "G1004", n.line, "`wrap=true` with `width=hug` and no `max_width` never wraps — the text measures unwrapped (D254); give it `width=fill` or a `max_width`");
            }
        }

        // Whens and transitions: style's first, then the node's.
        let own_whens = n.children.iter().filter_map(|c| match c {
            AstItem::Node(w) if w.type_word == "when" => Some(w),
            _ => None,
        });
        if kind == Kind::Splitter {
            tmp.whens.extend(self.splitter_whens(n.line));
        }
        for w in &style_whens {
            if let Some(mut tw) = self.when(w, kind) {
                tw.styled = true;
                tmp.whens.push(tw);
            }
        }
        for w in own_whens {
            if let Some(tw) = self.when(w, kind) {
                tmp.whens.push(tw);
            }
        }
        if let Some(at) = image_line_at {
            self.image_lines[at].1 |= tmp.whens.iter().any(|when| when.props.iter().any(|pr| pr.key == PropKey::IsPlaying));
        }
        let own_transitions = n.children.iter().filter_map(|c| match c {
            AstItem::Node(t) if t.type_word == "transition" => Some(t),
            _ => None,
        });
        for t in style_transitions.iter().chain(own_transitions) {
            let tr = self.transition(t, PENDING_NODE);
            tmp.transitions.push((tr, self.origin_of(t.origin)));
        }

        // A pane cuts what does not fit: it goes smaller than its content
        // (`Lay::pane_slot`), which would lie over the pane beside it.
        if (pane_side.is_some() || kind == Kind::Pane) && legal(kind, PropKey::ClipContents) && !tmp.props.iter().any(|p| p.key == PropKey::ClipContents) {
            tmp.props.insert(0, Prop { key: PropKey::ClipContents, value: Value::VBool(true) });
        }
        // A pane takes all its group gives it.
        if kind == Kind::Pane {
            (tmp.node.placement.width, tmp.node.placement.height) = (Len::Fill(1.0), Len::Fill(1.0));
        }

        // A shape draws itself and holds nothing. Needed because a child
        // written in its block is placed over the shape, and a shape with
        // no size of its own does not grow to hold it.
        if matches!(kind, Kind::Rectangle | Kind::Circle | Kind::Arc | Kind::Gradient | Kind::Image | Kind::Surface | Kind::Divider | Kind::CodeLines) {
            let child: Option<&AstNode> = n.children.iter().find_map(|c| match c {
                AstItem::Node(c) if !matches!(c.type_word.as_str(), "when" | "transition" | "theme") => Some(c),
                _ => None,
            });
            if let Some(c) = child {
                self.error_in(c.origin, "G7014", c.line, format!("`{}` holds no children — it draws itself and nothing inside it; put `{}` beside it in a `Layers` (the two stack), or use a `Panel`, which draws a plate and holds content", kind_name(kind), c.type_word));
            }
        }
        if kind == Kind::Run {
            let child: Option<&AstNode> = n.children.iter().find_map(|c| match c {
                AstItem::Node(c) if !matches!(c.type_word.as_str(), "when" | "transition" | "theme") => Some(c),
                _ => None,
            });
            if let Some(c) = child {
                self.error_in(c.origin, "G2028", c.line, format!("a `Run` holds nothing — it formats its Label's words, it is not a box; put `{}` beside the Label", c.type_word));
            }
        }
        let box_places: Vec<String> = if kind == Kind::Label && !n.children.is_empty() { sentence_boxes(n) } else { Vec::new() };
        for c in &n.children {
            match c {
                AstItem::Node(c) if c.type_word == "when" || c.type_word == "transition" || c.type_word == "theme" => {}
                AstItem::Node(c) if c.type_word == "slot" => self.slot_child(c, kind, &mut tmp.children),
                // `choice { Radio … }` has no node of its own: its children
                // parent flat here, and every Radio inside (however deep
                // through Rows/Columns) joins ONE group — the group is what
                // reports the pick, to `on:change=` or, on a page, a
                // handler named after the choice. Inside a widget its
                // `on:change=` is read as a node's word there is (an
                // `emit`, or a handler of the widget's code), and with none
                // the pick goes nowhere.
                AstItem::Node(c) if c.type_word == "choice" => {
                    let start: Option<String> = c.props.iter().find(|p| p.key == "value").and_then(|p| p.value.as_ident().map(str::to_string));
                    let mut action: Option<Action> = None;
                    let mut has_line: bool = false;
                    // `emit(<signal>)` in a widget's body raises the
                    // widget's signal, which carries what its line says; a
                    // widget with no code turns it into its placement's
                    // handler here, so the action alone cannot tell.
                    let mut raises_signal: bool = false;
                    for p in &c.props {
                        match p.key.as_str() {
                            "value" => {}
                            "on:change" => {
                                has_line = true;
                                raises_signal = !self.wirings.is_empty() && matches!(&p.value, AstValue::Call { name, .. } if name == "emit");
                                action = self.on_word("change", p, Kind::Radio, EventCarries::Other).map(|h| h.action);
                            }
                            "on:changed" => self.error_in(p.origin, "G0070", p.line, "`on:changed` is spelled `on:change` — changed means CHANGED: one report per genuine transition"),
                            other => self.error_in(p.origin, "G0070", p.line, format!("`{other}` does not belong on a choice line — `choice <name> value=<radioName> on:change=… {{ … }}`; looks and sizes go on the Radios")),
                        }
                    }
                    let name = match &c.name {
                        Some(n) => self.intern(n),
                        None => NO_STR,
                    };
                    let path: StrId = match &c.name {
                        Some(n) => {
                            let full: String = self.scoped_name(n, false);
                            self.intern(&full)
                        }
                        None => NO_STR,
                    };
                    let scope: StrId = if self.prefix.is_empty() {
                        NO_STR
                    } else {
                        let level: String = self.prefix.join("/");
                        self.intern(&level)
                    };
                    if let Some(level) = self.wirings.last() {
                        // Each row of a DropDown may say what it does.
                        if !has_line && self.drop_rows != Some(drop_down::DropRows::HeardEach) {
                            let widget: String = level.widget.clone();
                            let shown: String = c.name.clone().map_or("a choice".to_string(), |n| format!("`choice {n}`"));
                            self.warning_in(c.origin, "G5009", c.line, format!("{shown} in widget `{widget}` sends nothing: it has no `on:change=` line — raise a signal of the widget (`on:change=emit(<signal>)`), or in a widget with code name its handler (`on:change=<Name>`)"));
                        }
                    } else if action.is_none() && name != NO_STR && !has_line {
                        action = Some(Action::Named(name));
                    }
                    // A handler a choice reports to carries the pick, typed
                    // by an enum the choice's name names.
                    let reports_pick: bool = matches!(action, Some(Action::Named(_) | Action::Emit(_))) && !raises_signal;
                    if c.name.is_none() && reports_pick {
                        self.error_in(c.origin, "G0069", c.line, "a choice that reports to a handler needs a name: the name names the enum its pick comes as (`choice size on:change=SizePicked { … }` gives `Size`)");
                    }
                    // `NO_CHOICE` is the last number a choice could take.
                    let index: u16 = match u16::try_from(self.page.choices.len()) {
                        Ok(at) if at != NO_CHOICE => at,
                        _ => {
                            self.error_in(c.origin, "G0069", c.line, format!("a page holds at most {NO_CHOICE} choices — this one is past them"));
                            NO_CHOICE - 1
                        }
                    };
                    self.page.choices.push(ChoiceGroup { name, path, scope, action, reports_pick });
                    let mut found = start.is_none();
                    // `value=` names a Radio as the file writes it; in a
                    // widget's body the Radio's node name is its full name
                    // (`paintModeRow/color`), so the word is scoped the
                    // same way.
                    let start_id = match &start {
                        Some(name) => {
                            let full: String = self.scoped_name(name, false);
                            self.intern(&full)
                        }
                        None => NO_STR,
                    };
                    let mut radios = 0u32;
                    self.choice_depth += 1;
                    for item in &c.children {
                        if let AstItem::Node(k) = item {
                            if k.type_word == "choice" {
                                self.error_in(k.origin, "G0070", k.line, "choice scopes don't nest — one exclusive set at a time");
                                continue;
                            }
                            if k.props.iter().any(|p| p.key == "selected") {
                                self.error_in(k.origin, "G0068", k.line, "`selected=` on a Radio inside `choice` — the group's `value=<name>` picks the start");
                            }
                            let mut child = self.node(k, Some(kind), None);
                            Self::join_choice(&mut child, index, start_id, &mut radios, &mut found);
                            tmp.children.push(child);
                        }
                    }
                    self.choice_depth -= 1;
                    if radios == 0 {
                        self.error_in(c.origin, "G0069", c.line, "choice holds no Radio — nothing to be exclusive about (nested `Row`/`Column` layout is fine)");
                    }
                    if radios > u32::from(u16::MAX) + 1 {
                        self.error_in(c.origin, "G0069", c.line, format!("choice holds {radios} Radios — a choice holds at most {}, the places its pick can carry", u32::from(u16::MAX) + 1));
                    }
                    if !found {
                        self.error_in(c.origin, "G0069", c.line, format!("`choice value={}`: no Radio of that name in the group", start.unwrap_or_default()));
                    }
                }
                // `repeat x [capacity=N] { … }` (counted — `set_count` +
                // `set_text`) and `repeat x by $item.key` (keyed —
                // `set_items`, GPAR108) both build ONE hidden template;
                // the Runtime clones it into row slots on demand.
                // `capacity=` is the reservation the first growth jumps
                // to, never a ceiling — nothing truncates (user design
                // 2026-08-31). Only `empty { }` shows until data arrives.
                AstItem::Node(c) if kind == Kind::Repeat && c.type_word != "empty" => {
                    let repeat_name = n.name.clone().unwrap_or_else(|| "repeat".to_string());
                    let binding = n.clauses.iter().find(|(k, _)| k == "as").and_then(|(_, v)| if let AstValue::Ref { name, .. } = v { Some(name.clone()) } else { None }).unwrap_or_else(|| "item".to_string());
                    // A widget item with no instance name is `item`, so its
                    // parts are addressable (`x/0/item/knob` once cloned).
                    let named: AstNode;
                    let template: &AstNode = if c.name.is_none() && self.widgets.contains_key(&c.type_word) {
                        named = AstNode { name: Some("item".to_string()), ..c.clone() };
                        &named
                    } else {
                        c
                    };
                    if self.pending_repeats.iter().any(|(n2, ..)| *n2 != NO_STR && *n2 == tmp.node.name) {
                        self.error_in(c.origin, "G9007", c.line, "a repeat's template is one root — wrap the rows in a Column or Layers");
                        continue;
                    }
                    let capacity = n.props.iter().find(|p| p.key == "capacity").and_then(|p| p.value.as_num()).unwrap_or(0.0).max(0.0) as u32;
                    let by = n.clauses.iter().find(|(k, _)| k == "by").and_then(|(_, v)| if let AstValue::Ref { name, .. } = v { Some(name.clone()) } else { None });
                    let keyed = by.is_some();
                    let by_id = by.and_then(|b| b.strip_prefix(binding.as_str()).and_then(|r| r.strip_prefix('.')).map(str::to_string)).map_or(NO_STR, |f| self.intern(&f));
                    let level: Option<usize> = self.row_level.replace(self.prefix.len());
                    self.prefix.push(format!("{repeat_name}/item"));
                    let outer: Option<String> = self.repeat_binding.replace(binding.clone());
                    let child = self.node(template, Some(kind), None);
                    self.repeat_binding = outer;
                    self.prefix.pop();
                    self.row_level = level;
                    let binding_id = self.intern(&binding);
                    self.pending_repeats.push((tmp.node.name, binding_id, by_id, capacity, keyed));
                    tmp.children.push(child);
                }
                AstItem::Node(c) => {
                    self.pane_side = pane_side_of(kind, &n.children, c);
                    let was_in_strip: bool = std::mem::replace(&mut self.is_in_strip, kind == Kind::Tabs && dock::is_made_name(n.name.as_deref()));
                    let mut child = self.node(c, Some(kind), None);
                    self.is_in_strip = was_in_strip;
                    self.pane_side = None;
                    // What a template's `when` writes on the row itself.
                    if kind.is_row() && child.whens.iter().any(|w| w.to_row) {
                        let (to_row, own): (Vec<WhenTmp>, Vec<WhenTmp>) = std::mem::take(&mut child.whens).into_iter().partition(|w| w.to_row);
                        child.whens = own;
                        tmp.whens.extend(to_row);
                    }
                    tmp.children.push(child);
                    // A box the Label's sentence writes more than once: a
                    // copy for each place after the first (`save#2`, …),
                    // laid out, drawn and placed as any child.
                    if !box_places.is_empty() && let Some(name) = &c.name {
                        let places: usize = box_places.iter().filter(|written| *written == name).count();
                        for place in 2..=places {
                            let copy: AstNode = AstNode { name: Some(format!("{name}#{place}")), ..c.clone() };
                            let child = self.node(&copy, Some(kind), None);
                            tmp.children.push(child);
                        }
                    }
                }
                AstItem::Assign { key, line, .. } => {
                    self.error("G0022", *line, format!("`{key} = …` is only legal inside a `when` block"));
                }
            }
        }
        if parent_kind == Some(Kind::Tabs) && matches!(kind, Kind::Row | Kind::Column | Kind::Flow | Kind::Tiles) {
            self.place_tabs(&mut tmp.children, n.line);
        }
        // A written box of 1 epx or less is an anchor, not a container: it
        // clips its content like any written size, so a child hanging off
        // it vanishes unless the file says the child is a satellite.
        let anchor = matches!(tmp.node.placement.width, Len::Exact(w) if w <= Epx(1.0)) && matches!(tmp.node.placement.height, Len::Exact(h) if h <= Epx(1.0));
        if anchor && tmp.children.iter().any(|c| !c.props.iter().any(|p| p.key == PropKey::Overlay && p.value == Value::VBool(true))) {
            let name = if tmp.node.name == NO_STR { n.type_word.clone() } else { self.page.str(tmp.node.name).to_string() };
            self.warning_in(n.origin, "G0074", n.line, format!("`{name}` is a 1x1 box: it clips its children — mark the parts that hang off it `overlay=true` (satellites, not content)"));
        }
        // A text-only Button gets air around its label, a kind default
        // like its font size: 12 left and right, 6 above and below, on
        // each side the file did not write. A Button holding its own
        // content spells its own padding.
        //
        // Decided here, where it is known which sides the file wrote:
        // `padding=0` means 0 on all four, and `padding_left=9` moves the
        // text 9 from the left and keeps the air on the other three, as
        // the same word written from code does.
        if (kind.is_button() && tmp.children.is_empty()) || kind == Kind::DropDown {
            for side in 0..4 {
                if !padding_written[side] {
                    tmp.node.placement.padding[side] = crate::layout::BUTTON_PADDING[side];
                }
            }
        }
        if matches!(kind, Kind::Menu | Kind::MenuItem) {
            self.menu_looks(&mut tmp, padding_written, &all_props);
        }
        if kind == Kind::Radio && self.drop_rows.is_some() {
            self.drop_row_looks(&mut tmp, padding_written);
        }
        tmp
    }

    /// The looks a `Splitter` has with no word written: its line in the
    /// page's `accent` while the mouse is over it, while a pointer holds it
    /// and while it has the keyboard.
    ///
    /// They go before a style's `when`s and the line's own, so either says
    /// otherwise by writing the same state.
    fn splitter_whens(&mut self, line: u32) -> Vec<WhenTmp> {
        let accent: Value = self.value(&AstValue::Ident { word: "accent".to_string(), opacity: None, pos: None }, line, Some(PropKey::Color));
        [State::Focused, State::Hovered, State::Held].into_iter().map(|state| WhenTmp { origin: crate::ast::ORIGIN_UNSET, state, line, props: vec![Prop { key: PropKey::Color, value: accent }], descendants: Vec::new(), host: false, styled: true, template: false, to_row: false }).collect()
    }

    /// Lists each `Splitter` with its two panes (`Page::splitters`), and
    /// refuses one that cannot work (G7026): out of a Row or a Column,
    /// without a pane on one side, between two panes that leave it nothing
    /// to move. Warns of a pane whose size cannot be saved (G7027).
    fn list_splitters(&mut self) {
        for i in 0..self.page.nodes.len() {
            let node = &self.page.nodes[i];
            if node.kind != Kind::Splitter {
                continue;
            }
            let (line, parent): (u32, NodeId) = (node.line, node.parent);
            let bar: NodeId = NodeId::from_index(i);
            // A Dock's: its panes are the groups it stands between.
            if self.page.docks.iter().any(|plan| plan.bars == parent) {
                continue;
            }
            if node.children.1 > 0 {
                self.error_at(i, "G7026", line, "a Splitter holds nothing — it is the line between two panes; write what goes in a pane inside that pane");
            }
            let stack: Option<Kind> = (parent != NO_NODE).then(|| self.page.nodes[parent].kind);
            // Not in a Toolbar: its tools are no panes. It puts each in its
            // middle and sends those that do not fit to its "…" list.
            if !matches!(stack, Some(Kind::Row | Kind::Column)) {
                self.error_at(i, "G7026", line, format!("a Splitter sits between two panes of a Row or a Column — here it is in {}; write `Row {{ Panel files width=260 {{ … }}  Splitter  Panel preview width=fill {{ … }} }}`", stack.map_or("no box".to_string(), |kind| format!("a {}", kind_name(kind)))));
                continue;
            }
            // A Popup and a Menu take no room in the stack.
            let siblings: Vec<NodeId> = self.page.children(parent).filter(|child| !matches!(self.page.nodes[*child].kind, Kind::Popup | Kind::Menu)).collect();
            let at: usize = siblings.iter().position(|child| *child == bar).unwrap_or(0);
            let pane = |at: Option<usize>| -> Option<NodeId> { at.and_then(|at| siblings.get(at)).copied().filter(|node| !matches!(self.page.nodes[*node].kind, Kind::Splitter | Kind::Gap | Kind::Repeat)) };
            let (Some(before), Some(after)) = (pane(at.checked_sub(1)), pane(Some(at + 1))) else {
                self.error_at(i, "G7026", line, "a Splitter needs a pane on each side — a box written right before it and one right after it, and no `gap`, `repeat` or other Splitter there");
                continue;
            };
            let is_sideways: bool = stack.is_some_and(Kind::is_sideways_stack);
            let word: &str = if is_sideways { "width" } else { "height" };
            let length = |pane: NodeId| -> Len { if is_sideways { self.page.nodes[pane].placement.width } else { self.page.nodes[pane].placement.height } };
            match (length(before), length(after)) {
                (Len::Exact(_) | Len::Fill(_), Len::Fill(_)) | (Len::Fill(_), Len::Exact(_)) => {}
                (Len::Exact(_), Len::Exact(_)) => {
                    self.error_at(i, "G7026", line, format!("both panes of this Splitter have a number for their {word} — one of the two must be `{word}=fill`: the bar moves the pane with the number, and the other takes what is left"));
                    continue;
                }
                _ => {
                    self.error_at(i, "G7026", line, format!("a pane beside a Splitter says its {word} — a number (`{word}=260`: the bar moves it) or `{word}=fill`; a pane as large as its content has no size to move"));
                    continue;
                }
            }
            let shares: [bool; 2] = [before, after].map(|pane| matches!(length(pane), Len::Fill(_)));
            for (side, is_share) in [before, after].into_iter().zip(shares) {
                let is_saved: bool = !is_share || shares == [true; 2];
                if is_saved && self.page.nodes[side].name == NO_STR {
                    let (kind, line): (Kind, u32) = (self.page.nodes[side].kind, self.page.nodes[side].line);
                    self.warning_at(side.index(), "G7027", line, format!("this {} is sized by a Splitter and has no name — `save_layout` saves a pane by its name, so this size is gone at the next start; name it (`{} files {word}=…`)", kind_name(kind), kind_name(kind)));
                }
            }
            self.page.splitters.push(SplitBar { bar, before, after, stack: parent });
        }
    }

    /// Refuses `valign=baseline` that cannot work (G1022), on a node's line
    /// and in a `when`: out of a Row or a Toolbar, whose children alone stand
    /// on one line, and on a box that holds boxes, which has no letters of its
    /// own.
    ///
    /// Needed because the word would be taken and do nothing: the box would
    /// sit at the top, or stand with its bottom on the line and its letters
    /// over it.
    fn check_baselines(&mut self) {
        for i in 0..self.page.nodes.len() {
            let node = &self.page.nodes[i];
            let (kind, id): (Kind, NodeId) = (node.kind, NodeId::from_index(i));
            let said_at: Option<u32> = if node.placement.valign == Align::Baseline {
                Some(node.line)
            } else {
                let (first, count) = node.whens;
                let says_it = |when: &&When| self.page.props[when.props.0 as usize..(when.props.0 + when.props.1) as usize].iter().any(|prop| prop.key == PropKey::Valign && prop.value.word(&self.page, PropKey::Valign) == Some("baseline"));
                self.page.whens[first as usize..(first + count) as usize].iter().find(says_it).map(|when| when.line)
            };
            let Some(line) = said_at else { continue };
            let parent: Option<Kind> = self.placing_parent_kind(i);
            // A box in a Label's words stands on their line anyway.
            if !matches!(parent, Some(Kind::Row | Kind::Toolbar | Kind::TitleBar | Kind::Label)) {
                self.error_at(i, "G1022", line, format!("`valign=baseline` stands a box's letters on one line with those of its neighbours in a Row or a Toolbar — here it is in {}; put the boxes in a Row, or write `valign=top`, `center` or `bottom`", parent.map_or("no box".to_string(), |kind| format!("a {}", kind_name(kind)))));
                continue;
            }
            let is_bare_surface: bool = kind.is_button() && self.page.prop(id, PropKey::Text).is_none() && self.page.has_body(id);
            if !kind.stands_on_a_line() || is_bare_surface {
                self.error_at(i, "G1022", line, format!("`valign=baseline` on a {} that holds boxes — it has no letters of its own to stand on a line; write it on the texts of one Row or Toolbar, or `valign=center` here", kind_name(kind)));
            }
        }
    }

    /// Warns about a box whose written width or height is more than the room
    /// its parent's written size leaves (G1024): a picture of 16 in a button of
    /// 32 with a padding of 8 and a border of 1 on each side, which leave 14.
    ///
    /// Needed because such a picture sits a little off the middle or is cut
    /// at an edge, and nothing says why.
    ///
    /// Only what both lines write is compared: a size a `when` writes on
    /// either makes no warning, nor does a box that is to hang out
    /// (`overlay=true`, a negative margin), a parent that cuts
    /// (`clip_contents=true`) or scrolls, and one closed to a size of 1 or
    /// less.
    fn warn_boxes_larger_than_their_room(&mut self) {
        let num = |size: Epx| size.0;
        for i in 0..self.page.nodes.len() {
            let child: NodeId = NodeId::from_index(i);
            let Some(parent) = self.placing_parent(i) else { continue };
            let (kind, parent_kind): (Kind, Kind) = (self.page.nodes[child].kind, self.page.nodes[parent].kind);
            let holds_boxes: bool = matches!(parent_kind, Kind::Button | Kind::Layers | Kind::Panel | Kind::Row | Kind::Column | Kind::ListItem | Kind::TreeItem | Kind::Tab);
            if !holds_boxes || matches!(kind, Kind::Popup | Kind::Menu | Kind::Gap | Kind::Splitter) {
                continue;
            }
            let is_on = |node: NodeId, key: PropKey| self.page.prop(node, key) == Some(Value::VBool(true));
            if is_on(child, PropKey::Overlay) || is_on(parent, PropKey::ClipContents) {
                continue;
            }
            let border: Epx = self.page.prop(parent, PropKey::BorderThickness).and_then(|value| value.as_len()).unwrap_or(Epx::ZERO);
            let (own, around): (Placement, Placement) = (self.page.nodes[child].placement, self.page.nodes[parent].placement);
            for (key, size, room, before, after, word) in [(PropKey::Width, own.width, around.width, 0, 2, "wide"), (PropKey::Height, own.height, around.height, 1, 3, "high")] {
                let (Len::Exact(size), Len::Exact(whole)) = (size, room) else { continue };
                let hangs_out: bool = [before, after].iter().any(|edge| own.margin[*edge].is_some_and(|margin| margin < Epx::ZERO));
                let padding: Epx = around.padding[before] + around.padding[after];
                let room: Epx = whole - padding - border * 2.0;
                if whole <= Epx(1.0) || hangs_out || size.0 <= room.0 + 0.01 || self.is_written_in_a_when(child, key) || self.is_written_in_a_when(parent, key) {
                    continue;
                }
                let mut less: Vec<String> = Vec::new();
                if padding > Epx::ZERO {
                    less.push(format!("a padding of {} and {}", num(around.padding[before]), num(around.padding[after])));
                }
                if border > Epx::ZERO {
                    less.push(format!("a border of {} on each side", num(border)));
                }
                let why: String = if less.is_empty() { String::new() } else { format!(": {}, less {}", num(whole), less.join(" and ")) };
                let line: u32 = self.page.nodes[child].line;
                self.warning_at(i, "G1024", line, format!("the {} is {} {word}, and its {} has room for {}{why} — make one of them fit, or write `overlay=true` on a box that is to hang out", kind_name(kind), num(size), kind_name(parent_kind), num(room.max(Epx::ZERO))));
            }
        }
    }

    /// Whether a `when` on `node` writes `key`.
    fn is_written_in_a_when(&self, node: NodeId, key: PropKey) -> bool {
        let (first, count) = self.page.nodes[node].whens;
        self.page.whens[first as usize..(first + count) as usize].iter().any(|when| self.page.props[when.props.0 as usize..(when.props.0 + when.props.1) as usize].iter().any(|prop| prop.key == key))
    }

    /// Refuses a `Divider` that cannot work (G7030): out of a Row, a Column
    /// or a Toolbar, where it has no way to run, or with its thickness
    /// written as a size (`width=` in a Row, `height=` in a Column).
    ///
    /// Needed because its stack alone says which way it runs, and its
    /// thickness is a stroke's (`thickness=`): a size across would be drawn
    /// as a line of the wrong weight, or none.
    fn list_dividers(&mut self) {
        for i in 0..self.page.nodes.len() {
            let node = &self.page.nodes[i];
            if node.kind != Kind::Divider {
                continue;
            }
            let line: u32 = node.line;
            let placement: Placement = node.placement;
            // The rows a `repeat` makes are its stack's children.
            let mut parent: NodeId = node.parent;
            while parent != NO_NODE && self.page.nodes[parent].kind == Kind::Repeat {
                parent = self.page.nodes[parent].parent;
            }
            let stack: Option<Kind> = (parent != NO_NODE).then(|| self.page.nodes[parent].kind);
            let Some(stack) = stack.filter(|kind| kind.is_stack()) else {
                self.error_at(i, "G7030", line, format!("a Divider lies between the boxes of a Row, a Column or a Toolbar, which say which way it runs — here it is in {}; write `Column {{ Label one text=\"One\"  Divider  Label two text=\"Two\" }}`, or a `Rectangle` for a line placed by its margins", stack.map_or("no box".to_string(), |kind| format!("a {}", kind_name(kind)))));
                continue;
            };
            let (across, along, is_written): (&str, &str, bool) = if stack.is_sideways_stack() {
                ("width", "height", placement.width != Len::Unset || placement.min_width > Epx::ZERO || placement.max_width.is_some() || placement.max_width_fill)
            } else {
                ("height", "width", placement.height != Len::Unset || placement.min_height > Epx::ZERO || placement.max_height.is_some() || placement.max_height_fill)
            };
            if is_written {
                self.error_at(i, "G7030", line, format!("a size across a Divider in a {} (`{across}=`) — how thick it is, is `thickness=` (`Divider thickness=2`); how long, `{along}=`", kind_name(stack)));
            }
        }
    }

    /// `inst/name` inside a widget body (the instance's own name sits one
    /// scope out).
    fn scoped_name(&self, name: &str, is_instance: bool) -> String {
        let depth = if is_instance { self.prefix.len().saturating_sub(1) } else { self.prefix.len() };
        if depth == 0 {
            return name.to_string();
        }
        format!("{}/{name}", self.prefix[..depth].join("/"))
    }

    /// The behavior a `behavior <name>` line names: gogo's own, then the
    /// host's (`CompileOptions::behaviors`).
    fn behavior_spec(&self, name: &str) -> Option<BehaviorSpec> {
        BUILTIN_BEHAVIORS.iter().chain(self.options.behaviors).find(|s| s.name == name).copied()
    }

    /// Every behavior name this build knows, for the refusal messages.
    fn behavior_names(&self) -> String {
        BUILTIN_BEHAVIORS.iter().chain(self.options.behaviors).map(|s| format!("`{}`", s.name)).collect::<Vec<_>>().join(", ")
    }

    /// GP52/GP53: bakes a contract's `behavior <name> by $value in
    /// $min..$max, step=$step, key_unit=5%` for the instance being
    /// stamped (the param scope is live, like a slot's `automatic=`).
    /// The root and the slots the behavior reads resolve to arena ids at
    /// the end of the build, when the subtree exists
    /// (`pending_behaviors`).
    fn behavior_line(&mut self, b: &AstNode, spec: BehaviorSpec, selected: bool) {
        let name = spec.name;
        let by = b.clauses.iter().find(|(k, _)| k == "by").map(|(_, v)| v.clone());
        let range = b.clauses.iter().find(|(k, _)| k == "in").map(|(_, v)| v.clone());
        let Some(by) = by else {
            self.error_in(b.origin, "G0082", b.line, format!("`behavior {name}` spells its wiring — `by $value in $min..$max`"));
            return;
        };
        if !matches!(&by, AstValue::Ref { name, .. } if name == "value") {
            self.error_in(b.origin, "G0082", b.line, format!("`behavior {name}` drives `$value` — `by $value` (got `{}`)", spell(&by)));
            return;
        }
        let Some(AstValue::Range(lo, hi)) = range else {
            self.error_in(b.origin, "G0082", b.line, format!("`behavior {name}` needs its range — `in $min..$max`"));
            return;
        };
        if !matches!((&*lo, &*hi), (AstValue::Ref { name: l, .. }, AstValue::Ref { name: h, .. }) if l == "min" && h == "max") {
            self.error_in(b.origin, "G0082", b.line, format!("the range is spelled `in $min..$max` (got `in {}..{}`)", spell(&lo), spell(&hi)));
            return;
        }
        let num = |c: &mut Self, v: &AstValue| -> f32 {
            match c.value(v, b.line, None) {
                Value::VNum(x) => x,
                _ => 0.0,
            }
        };
        let rest = num(self, &by);
        let min = num(self, &lo);
        let max = num(self, &hi);
        let mut step = 0.0f32;
        let mut key_unit = 0.0f32;
        for p in &b.props {
            match p.key.as_str() {
                "step" => {
                    step = num(self, &p.value);
                    if step < 0.0 {
                        self.error_in(p.origin, "G0082", p.line, "`step=` is a positive amount (0 = continuous)");
                        step = 0.0;
                    }
                }
                // `key_unit=5%` = per key/wheel tick, of the RANGE; a
                // bare number is value units. Continuous sliders only —
                // a stepped instance steps by `step=` (the stock law).
                "key_unit" => {
                    key_unit = match &p.value {
                        AstValue::Num { value, unit } if unit == "%" => *value / 100.0 * (max - min),
                        other => num(self, other),
                    };
                    if key_unit <= 0.0 {
                        self.error_in(p.origin, "G0082", p.line, "`key_unit=` is a positive amount per key/wheel tick — value units, or `%` of the range (`key_unit=5%`)");
                        key_unit = 0.0;
                    }
                }
                other => self.error_in(p.origin, "G0082", p.line, format!("`{other}=` isn't a `behavior {name}` word — the words are `step=`, `key_unit=`")),
            }
        }
        let path = self.prefix.join("/");
        let id: StrId = self.intern(name);
        self.pending_behaviors.push(PendingBehavior { path, name: id, spec, selected, min, max, step, key_unit, rest, line: b.line });
    }

    /// `automatic=<kind> by $value in $min..$max` on a slot line (D134,
    /// spec 4.5/4.6): everything is spelled -- the kind (config in parens
    /// for the radial kinds `arc`/`angle`), the driver after `by`, the
    /// range after `in`. The fraction baked here is the REST start; a code
    /// write of the control's value re-derives it live and glides it by
    /// the control's default feel (`Page::drivers`, GP33).
    fn automatic(&mut self, n: &AstNode, parent_kind: Option<Kind>) -> Auto {
        let by = n.clauses.iter().find(|(k, _)| k == "by").map(|(_, v)| v.clone());
        let range = n.clauses.iter().find(|(k, _)| k == "in").map(|(_, v)| v.clone());
        let Some(kind_prop) = n.props.iter().find(|p| p.key == "automatic") else {
            if by.is_some() || range.is_some() {
                self.error_in(n.origin, "G5107", n.line, "`by`/`in` couple a slot to an `automatic=` driver — this slot declares none");
            }
            return Auto::NoAuto;
        };
        // Only a widget with a value or states can drive the geometry (the
        // shipped needs-a-control fence): elsewhere the coupling would
        // read as working and drive nothing.
        if let Some(w) = self.widget_stack.last() && self.widgets.get(w).is_some_and(|d| !d.has_contract()) {
            self.error_in(kind_prop.origin, "G5107", kind_prop.line, "`automatic=` is automatic geometry — it needs the widget's value or its states to drive it: declare `$value` on the widget (`widget Gauge $value=0, $min=0, $max=1`), or a `state` line for `automatic=presence`");
            return Auto::NoAuto;
        }
        // The kind word, with the radial kinds' parenthesized config.
        let (kind, cfg): (String, Vec<(String, AstValue)>) = match &kind_prop.value {
            AstValue::Ident { word, .. } => (word.clone(), Vec::new()),
            AstValue::Call { name, args } => {
                let mut cfg = Vec::new();
                let mut positional = false;
                for a in args {
                    match a {
                        AstValue::Named { name: an, value } => cfg.push((an.clone(), (**value).clone())),
                        _ => positional = true,
                    }
                }
                if positional {
                    if name == "presence" {
                        self.error_in(kind_prop.origin, "G5107", kind_prop.line, "presence takes no config — `by` picks the driver (`automatic=presence by selected`)");
                    } else {
                        self.error_in(kind_prop.origin, "G5107", kind_prop.line, "config arguments are named — they say what they set (`automatic=arc(from=-135, sweep=270) by $value in $min..$max`)");
                    }
                    return Auto::NoAuto;
                }
                (name.clone(), cfg)
            }
            other => {
                self.error_in(kind_prop.origin, "G5107", kind_prop.line, format!("`automatic=` names a kind — got `{}`", spell(other)));
                return Auto::NoAuto;
            }
        };
        if !matches!(kind.as_str(), "length" | "position" | "presence" | "arc" | "angle") {
            self.error_in(n.origin, "G5107", n.line, format!("unknown automatic kind '{kind}' — the set is closed: length, position, presence, arc, angle"));
            return Auto::NoAuto;
        }
        let is_radial = kind == "arc" || kind == "angle";
        if !is_radial && !cfg.is_empty() {
            self.error_in(n.origin, "G5107", n.line, format!("only the radial kinds take config — `{kind}` has none (`automatic=length by $value in $min..$max`)"));
            return Auto::NoAuto;
        }
        // The aperture (spec 4.6): REQUIRED on a radial — nothing defaults
        // invisibly (D134); declared once, inside the kind\'s parens.
        let mut aperture = [0.0f32; 2];
        if is_radial {
            for (key, _) in &cfg {
                if key != "from" && key != "sweep" {
                    self.error_in(n.origin, "G5107", n.line, format!("`{kind}` config is `from=`/`sweep=` — not '{key}' (`automatic={kind}(from=-135, sweep=270) by $value in $min..$max`)"));
                    return Auto::NoAuto;
                }
            }
            for (i, key) in ["from", "sweep"].iter().enumerate() {
                match cfg.iter().find(|(k, _)| k == key) {
                    None => {
                        self.error_in(n.origin, "G5107", n.line, format!("`{kind}` spells its aperture — `{key}=` is missing (`automatic={kind}(from=-135, sweep=270) by $value in $min..$max`)"));
                        return Auto::NoAuto;
                    }
                    Some((_, AstValue::Num { value, unit })) if unit.is_empty() => aperture[i] = *value,
                    Some(_) => {
                        self.error_in(n.origin, "G5107", n.line, format!("`{key}=` takes degrees (a bare number; Godot's screen convention: 0° = right, clockwise positive)"));
                        return Auto::NoAuto;
                    }
                }
            }
        }
        let num = |c: &mut Self, v: &AstValue| -> f32 {
            match c.value(v, n.line, None) {
                Value::VNum(x) => x,
                _ => 0.0,
            }
        };
        // The coupling is fully spelled and type-checked (D134): v1 drives
        // from `$value` over `$min..$max`, a presence driver is a state word.
        match kind.as_str() {
            "length" | "position" | "arc" | "angle" => {
                if kind == "length" || kind == "position" {
                    // Driven geometry must stay relayout-local: a measuring
                    // host would re-lay out the whole page every frame
                    // (G5105, the shipped fence).
                    if matches!(parent_kind, Some(Kind::Column | Kind::Row | Kind::Toolbar | Kind::TitleBar | Kind::Flow | Kind::Grid | Kind::Tiles | Kind::Scroll)) {
                        self.error_in(n.origin, "G5105", n.line, format!("'{}' geometry is automatic — it can't live in a {:?}, which measures children on that axis; seat the slot in a free host (a named slot region or a Layers)", n.name.clone().unwrap_or_default(), parent_kind.unwrap_or(Kind::Column)));
                    }
                    // The driven aspect has ONE writer — the driver (§4.5,
                    // the shipped G3002): the slot line must not place it.
                    let fenced: &[&str] = if kind == "length" { &["width", "height"] } else { &["margin_left", "margin_top", "margin_right", "margin_bottom", "x", "y"] };
                    for fp in &n.props {
                        if fenced.contains(&fp.key.as_str()) {
                            self.error_in(fp.origin, "G3002", fp.line, format!("slot '{}' moves by itself — `{}=` is the driver's to write", n.name.clone().unwrap_or_default(), fp.key));
                        }
                    }
                }
                let Some(by) = by else {
                    self.error_in(n.origin, "G5107", n.line, format!("`automatic={kind}` wants `by $value in $min..$max`"));
                    return Auto::NoAuto;
                };
                if !matches!(&by, AstValue::Ref { name, .. } if name == "value") {
                    self.error_in(n.origin, "G5107", n.line, format!("`automatic={kind}` v1 drives from `$value` — `by $value` (got `{}`)", spell(&by)));
                    return Auto::NoAuto;
                }
                let Some(AstValue::Range(lo, hi)) = range else {
                    self.error_in(n.origin, "G5107", n.line, format!("`automatic={kind}` needs its range — `in $min..$max`"));
                    return Auto::NoAuto;
                };
                let is_reversed: bool = match (&*lo, &*hi) {
                    (AstValue::Ref { name: l, .. }, AstValue::Ref { name: h, .. }) if l == "min" && h == "max" => false,
                    // From the right to the left. A length grows from the
                    // left alone, and a dial has its `sweep=` for it.
                    (AstValue::Ref { name: l, .. }, AstValue::Ref { name: h, .. }) if l == "max" && h == "min" && kind == "position" => true,
                    (AstValue::Ref { .. }, AstValue::Ref { .. }) => {
                        let or: &str = if kind == "position" { ", or `in $max..$min` from the right to the left" } else { "" };
                        self.error_in(n.origin, "G5107", n.line, format!("`automatic={kind}` normalizes over `$min..$max` — `in $min..$max`{or} (got `in {}..{}`)", spell(&lo), spell(&hi)));
                        return Auto::NoAuto;
                    }
                    _ => {
                        self.error_in(n.origin, "G5107", n.line, format!("`in` spells the driver's range as two `$params` — `in $min..$max` (got `in {}..{}`)", spell(&lo), spell(&hi)));
                        return Auto::NoAuto;
                    }
                };
                let v = num(self, &by);
                let ends: [f32; 2] = [num(self, &lo), num(self, &hi)];
                let [min, max]: [f32; 2] = if is_reversed { [ends[1], ends[0]] } else { ends };
                let driver = AutoDriver { node: NO_NODE, root: NO_NODE, min, max, is_reversed, state: NO_STR };
                let f = driver.fraction_of(v, min, max);
                if let Some(root) = self.widget_root_path() {
                    self.pending_driver = Some(PendingDriver { root, driver });
                }
                match kind.as_str() {
                    "length" => Auto::Length(f),
                    "position" => Auto::Position(f),
                    "arc" => Auto::Arc { from: aperture[0], sweep: aperture[1], frac: f },
                    _ => Auto::Angle { from: aperture[0], sweep: aperture[1], frac: f },
                }
            }
            "presence" => {
                if range.is_some() {
                    self.error_in(n.origin, "G5107", n.line, "`automatic=presence`: a bool has no range — drop the `in` clause");
                }
                match &by {
                    Some(AstValue::Ident { word, .. }) => {
                        if let Some(root) = self.widget_root_path() {
                            let state: StrId = self.intern(word);
                            self.pending_driver = Some(PendingDriver { root, driver: AutoDriver { node: NO_NODE, root: NO_NODE, min: 0.0, max: 0.0, is_reversed: false, state } });
                        }
                    }
                    Some(other) => self.error_in(n.origin, "G5107", n.line, format!("a presence driver is a state word — `by` names one (no `$`): `by selected` (got `{}`)", spell(other))),
                    None => self.error_in(n.origin, "G5107", n.line, "`automatic=presence` wants `by <state>` (`by selected`)"),
                }
                Auto::Presence(false)
            }
            _ => unreachable!(),
        }
    }

    /// The path of the innermost enclosing instance of a widget that
    /// takes input ("a/b") — the
    /// node whose `$value` and states drive this scope's couplings.
    fn widget_root_path(&self) -> Option<String> {
        for k in (1..=self.prefix.len()).rev() {
            let p = self.prefix[..k].join("/");
            if self.widget_scopes.contains(&p) {
                return Some(p);
            }
        }
        None
    }

    /// A `scrollbar_side=` that names the side of a bar the box never has:
    /// `top` on a Tree, which scrolls down only.
    ///
    /// Needed because the word would do nothing, with nothing on screen to
    /// say why.
    ///
    /// Gotcha: a List and a Tabs lay their rows out one way or the other by
    /// their `layout`, which a `when` may change: any side is taken there. In a
    /// Document too, whose `wrap=` and whose text say whether it goes sideways.
    fn scrollbar_side_guard(&mut self, n: &AstNode, kind: Kind) {
        let Some(written) = n.props.iter().find(|q| q.key == "scrollbar_side") else { return };
        let Some(side) = written.value.as_ident() else { return };
        let goes_sideways: bool = matches!(side.to_ascii_lowercase().as_str(), "top" | "bottom");
        let (pans_sideways, pans_down): (bool, bool) = match kind {
            Kind::Tree => (false, true),
            Kind::Scroll => match n.props.iter().find(|q| q.key == "allow").and_then(|q| q.value.as_ident()) {
                Some("horizontal") => (true, false),
                Some("both") => (true, true),
                _ => (false, true),
            },
            _ => return,
        };
        let name: &str = kind_name(kind);
        if goes_sideways && !pans_sideways {
            let how: &str = if kind == Kind::Scroll { ", or `allow=horizontal` for one that scrolls sideways" } else { "" };
            self.error_in(written.origin, "G1023", written.line, format!("`scrollbar_side={side}` is for a bar that goes sideways, and this {name} scrolls down only — its bar takes `left` or `right`{how}"));
        } else if !goes_sideways && !pans_down {
            self.error_in(written.origin, "G1023", written.line, format!("`scrollbar_side={side}` is for a bar that goes down, and this {name} scrolls sideways only — its bar takes `top` or `bottom`"));
        }
    }

    /// A Scroll whose size words and `allow=` cannot work together.
    ///
    /// Needed because each of these builds a Scroll that is not there or
    /// that cannot scroll, with nothing on screen to say why:
    /// - a side that pans and hugs with no cap is 0 long: a panning side
    ///   asks its parent for no room, and a hug box takes what it asks;
    /// - a side cut by a cap that `allow=` leaves out: what lies past the
    ///   cap cannot be reached;
    /// - a hug side capped with `fill`: it grows with its content, past
    ///   its parent, and never scrolls;
    /// - no side that pans (a warning): the Scroll is a plain box. With no
    ///   `allow=` a Scroll pans down only, so a Scroll that once panned
    ///   sideways by itself and hugs its height is one.
    ///
    /// The axes are read as `layout::scroll_axes_of` reads them.
    fn scroll_guard(&mut self, n: &AstNode, p: &Placement) {
        let allow: Option<&str> = n.props.iter().find(|q| q.key == "allow").and_then(|q| q.value.as_ident());
        let mut is_panning: bool = false;
        for (word, pan_word, len, align, cap, cap_fill, allowed) in [
            ("width", "sideways", p.width, p.halign, p.max_width, p.max_width_fill, allow.map(|a| matches!(a, "horizontal" | "both"))),
            ("height", "up and down", p.height, p.valign, p.max_height, p.max_height_fill, allow.map(|a| matches!(a, "vertical" | "both"))),
        ] {
            // With no `allow=` a Scroll pans down only: its width is a
            // box's width like any other, and nothing here can be wrong.
            let is_width_unwritten: bool = word == "width" && allowed.is_none();
            // An aligned side with no size word hugs, like any box.
            let hugs: bool = matches!(len, Len::Hug(_)) || (len == Len::Unset && align != Align::AlignUnset);
            let pans: bool = !is_width_unwritten && allowed.unwrap_or(!matches!(len, Len::Hug(_)) || cap.is_some());
            is_panning |= pans;
            if !hugs || is_width_unwritten {
                continue;
            }
            if cap_fill && !(pans && allowed == Some(true)) {
                self.error_in(n.origin, "G1020", n.line, format!("`{word}=hug, max_{word}=fill` on a Scroll never scrolls: the Scroll grows with its content, past its parent — write `{word}=fill` (the parent's room, and it scrolls past it) or cap at a number (`max_{word}=300`)"));
            } else if pans && cap.is_none() {
                self.error_in(n.origin, "G1020", n.line, format!("a Scroll that pans {pan_word} needs a {word} of its own — hugging, it is 0 long there (a side that pans asks for no room); write `{word}=fill`, a number, or `{word}=hug, max_{word}=300` (as long as its content up to 300, then it scrolls)"));
            } else if !pans && cap.is_some() {
                let dropped: &str = if word == "height" { ", or drop `allow=` (a capped hug height scrolls by itself)" } else { "" };
                self.error_in(n.origin, "G1020", n.line, format!("`max_{word}=` cuts this Scroll's content and `allow=` leaves that side out, so what lies past the cap can't be reached — name the side in `allow=`{dropped}"));
            }
        }
        if !is_panning {
            self.warning_in(n.origin, "G1021", n.line, "a Scroll that pans no way never scrolls — with no `allow=` it pans down only, and a height that hugs its content leaves nothing to scroll; give it a height (`height=fill`, a number, or `height=hug, max_height=300`), or `allow=horizontal` to pan sideways");
        }
    }

    /// The shipped container-child fences (GP34, resolver
    /// _validate_layout_parents + the D139/D144 cap rules): under a parent
    /// that seats its children, an overlay can't refuse its seat, and a
    /// size cap works only where the box reports its own minimum (a
    /// Layers) or scrolls past it. (A margin there is G1014, checked once
    /// the tree is built: `places_its_children`.)
    fn container_child_guard(&mut self, n: &AstNode, p: &Placement, parent_kind: Option<Kind>, kind: Kind) {
        let container = matches!(parent_kind, Some(k) if matches!(k, Kind::Column | Kind::Row | Kind::Toolbar | Kind::TitleBar | Kind::Flow | Kind::Grid | Kind::GridRow | Kind::Tiles | Kind::List | Kind::Tabs | Kind::Tree | Kind::Scroll | Kind::Document));
        if !container || kind == Kind::Gap {
            return;
        }
        let pname = parent_name(parent_kind);
        // D139: an overlay can't refuse a seat it was dealt — `Column {{
        // Layers {{ content; badge overlay=true }} }}` already spells the
        // flowing case.
        if n.props.iter().any(|q| q.key == "overlay" && matches!(q.value, AstValue::Bool(true))) {
            self.error_in(n.origin, "G1002", n.line, format!("a {pname} seats its children — an overlay can't refuse a seat it was dealt; overlay= needs a free parent: wrap the flowed content in `Layers {{ … }}` and declare the overlay beside it inside"));
        }
        // The cap law (decided with the user 2026-09-01, REPLACING the
        // shipped D144 Layers special case): a box never reports more
        // than its cap — ANY box, under any parent — and `max_*=fill`
        // caps at the parent's inner space. The measure already clamps
        // (`size_at`), so no wrapper ceremony is needed. What's left
        // refused is the one shape with nothing separate to bind
        // against: on a stack's OWN stacking axis, the slot IS the
        // frame, so a cap that reads the parent's space (`max_*=fill`,
        // or any cap on a `fill` slot) is circular — cap the stack
        // itself. A Scroll scrolls past its cap and a List hugs then
        // scrolls (their own doctrines).
        if parent_kind == Some(Kind::Scroll) || matches!(kind, Kind::Scroll | Kind::List | Kind::Tabs | Kind::Tree) {
            return;
        }
        let main: Option<usize> = match parent_kind {
            Some(Kind::Column) | Some(Kind::List) | Some(Kind::Tabs) | Some(Kind::Tree) | Some(Kind::Document) => Some(1),
            Some(Kind::Row | Kind::Toolbar | Kind::TitleBar) => Some(0),
            _ => None,
        };
        for (axis, axis_word, len, cap, cap_fill) in [(0, "width", p.width, p.max_width, p.max_width_fill), (1, "height", p.height, p.max_height, p.max_height_fill)] {
            if cap.is_none() && !cap_fill {
                continue;
            }
            if Some(axis) == main && (matches!(len, Len::Fill(_)) || cap_fill) {
                self.error_in(n.origin, "G1002", n.line, format!("`max_{axis_word}=` on a {pname}'s stacking axis can't read the parent's space — the slot IS the frame there; a number caps a hugging box (`{axis_word}=hug, max_{axis_word}=60`), or cap the {pname} itself"));
            } else if parent_kind == Some(Kind::Flow) && cap_fill {
                // A Flow line is packed from measures, not a frame the
                // child can read back (v1) — a number still caps.
                self.error_in(n.origin, "G1002", n.line, format!("`max_{axis_word}=fill` has no frame to read inside a Flow (v1) — cap at a number, or move the box under a free parent"));
            }
        }
    }

    /// The `on:` words of `n`, a placement of the widget `def`, that wire
    /// its signals: (signal, word). A hook (`on:show=play(…)`) is the
    /// instance root's own and stays out.
    ///
    /// Needed because a placement hears its widget through the widget's
    /// signals alone: any other word would sit on the line and never run,
    /// so it is refused (G5005), naming the signals there are.
    fn placement_wiring(&mut self, n: &AstNode, def: &WidgetDef) -> Vec<Wire> {
        let mut wired: Vec<Wire> = Vec::new();
        let name: &str = n.name.as_deref().unwrap_or("(no name)");
        for p in n.props.iter().filter(|p| p.key.starts_with("on:")) {
            let word: &str = &p.key["on:".len()..];
            if PLACEMENT_HOOKS.contains(&word) {
                continue;
            }
            // Named with the file the word is written in: a widget's body
            // root that places another widget is a line of that file.
            let outer: u16 = self.enter_origin(p.origin);
            if def.signals.iter().any(|s| s.name == word) {
                let is_handler_or_emit: bool = matches!(&p.value, AstValue::Ident { .. }) || matches!(&p.value, AstValue::Call { name, .. } if name == "emit");
                if self.wire_fits_level(word, p, def) {
                    // A refused action is said once, here, and wires
                    // nothing.
                    let action: Option<Action> = if is_handler_or_emit { None } else { self.action_of(word, p) };
                    if is_handler_or_emit || action.is_some() {
                        wired.push(Wire { signal: word.to_string(), word: p.clone(), action });
                    }
                }
            } else {
                let list: String = if def.signals.is_empty() { format!("`{}` raises none", n.type_word) } else { format!("its signals: {}", def.signals.iter().map(|s| format!("`{}`", s.name)).collect::<Vec<_>>().join(", ")) };
                let hint: String = if word == "arrangement_settled" {
                    "a widget's arrangement is its own, and a page hears a widget through its signals: the root line of the widget's body hears the flip land (`on:arrangement_settled=emit(<signal>)` there, or a handler of the widget's code that raises one), and this line wires that signal".to_string()
                } else if EVENTS.contains(&word) || word == "key" {
                    format!("`{word}` is an event of a node inside it; the widget's file raises a signal from it (`on:{word}=emit(<signal>)` there), and this line wires that signal")
                } else {
                    match nearest_word(word, &def.signals.iter().map(|s| s.name.as_str()).collect::<Vec<&str>>()) {
                        Some(near) => format!("did you mean `on:{near}`?"),
                        None => "a placement wires the signals its widget's `signal` line declares".to_string(),
                    }
                };
                self.error_in(p.origin, "G5005", p.line, format!("`on:{word}` on `{name}`: widget `{}` has no signal `{word}` — {list}; {hint}", n.type_word));
            }
            self.origin = outer;
        }
        wired
    }

    /// Whether `p`, a placement's `on:<signal>=` word for `signal` of the
    /// widget `def`, fits the level the line is written on: inside a
    /// widget with no code it raises a signal of that widget, never names
    /// a handler (G5008); `emit(<outer>)` inside a widget names one of
    /// that widget's signals, carrying the same type or none (G5007).
    ///
    /// Needed so a wrong word is refused once, at its own line and in its
    /// own words: a word that passes is followed from every node that
    /// raises the signal (`emit_in_widget`, `code_signal_wire`).
    fn wire_fits_level(&mut self, signal: &str, p: &AstProp, def: &WidgetDef) -> bool {
        let Some(level) = self.wirings.last().cloned() else { return !self.refuses_emit_on_a_page(signal, p) };
        match &p.value {
            AstValue::Ident { word, .. } if !level.has_code => {
                self.error_in(p.origin, "G5008", p.line, format!("`on:{signal}={word}` in widget `{}`, which has no `code` line: a widget's file names no handler of the page — raise one of its signals (`on:{signal}=emit(<signal>)`); the line that places `{}` names the page's handler", level.widget, level.widget));
                false
            }
            AstValue::Call { name, args } if name == "emit" => {
                let Some(outer) = args.first().and_then(AstValue::as_ident) else {
                    self.error_in(p.origin, "G0052", p.line, "`emit()` names what it raises — `emit(saved)`");
                    return false;
                };
                let Some(decl) = level.signals.iter().find(|s| s.name == outer) else {
                    let list: String = if level.signals.is_empty() { "it declares none".to_string() } else { format!("its signals: {}", level.signals.iter().map(|s| format!("`{}`", s.name)).collect::<Vec<_>>().join(", ")) };
                    self.error_in(p.origin, "G5007", p.line, format!("`emit({outer})`: widget `{}` has no signal `{outer}` — {list}; a widget raises the signals its `signal` line declares", level.widget));
                    return false;
                };
                let inner_ty: Option<&str> = def.signals.iter().find(|s| s.name == signal).and_then(|s| s.ty.as_deref());
                if let Some(outer_ty) = decl.ty.as_deref() && inner_ty != Some(outer_ty) {
                    let inner_shown: String = inner_ty.map_or("no value".to_string(), |t| format!("`{t}`"));
                    self.error_in(p.origin, "G5007", p.line, format!("`on:{signal}=emit({outer})`: `{outer}` carries `{outer_ty}`, and `{signal}` carries {inner_shown} — a signal passed on keeps its value's type"));
                    return false;
                }
                true
            }
            _ => true,
        }
    }

    /// Where `signal`, raised by the code of the instance of `widget` just
    /// built, goes: `wire` is its placement's word, the levels around it are
    /// `self.wirings`. The handler names the signal's name as its event,
    /// for the build to read off the instance's root.
    ///
    /// Needed because the code raises the signal while the page runs: the
    /// build writes the routing that hands it on, and a word of a widget
    /// with no code around it is followed out here, to the level that
    /// names a handler or has code of its own. Each word on the way was
    /// checked on its own line (`wire_fits_level`).
    ///
    /// A word out there that is an action (`go`, `toggle`, `play`) was
    /// compiled at its own line; the routing carries it out when the code
    /// raises the signal (`Runtime::carry_out_signal_action`).
    ///
    /// Returns `None` for a widget around it that does not wire the
    /// signal it passes on to: that signal goes nowhere.
    fn code_signal_wire(&mut self, wire: &Wire, def: &WidgetDef) -> Option<OnHandler> {
        let signal: &str = &wire.signal;
        let event: StrId = self.intern(signal);
        let has_value: bool = def.signals.iter().any(|s| s.name == signal && s.ty.is_some());
        // The value is the code's own while the signal is wired straight
        // to a handler; a level with no code passes on its own signal's.
        let mut value: HandlerValue = if has_value { HandlerValue::OfSignal } else { HandlerValue::NoValue };
        let mut wire: Wire = wire.clone();
        let mut depth: usize = self.wirings.len();
        loop {
            let level: Option<Wiring> = depth.checked_sub(1).map(|d| self.wirings[d].clone());
            if let Some(action) = wire.action {
                return Some(OnHandler { event, action, value: HandlerValue::NoValue });
            }
            match &wire.word.value {
                AstValue::Ident { word, .. } => return Some(OnHandler { event, action: Action::Named(self.intern(word)), value }),
                AstValue::Call { name, args } if name == "emit" => {
                    let outer_signal: String = args.first().and_then(AstValue::as_ident)?.to_string();
                    // On a page, `emit(X)` names the page's handler, as `X` does.
                    let Some(level) = level else {
                        return Some(OnHandler { event, action: Action::Emit(self.intern(&outer_signal)), value });
                    };
                    let decl: SignalDecl = level.signals.iter().find(|s| s.name == outer_signal)?.clone();
                    if decl.ty.is_none() {
                        value = HandlerValue::NoValue;
                    }
                    if level.has_code {
                        return Some(OnHandler { event, action: Action::Emit(self.intern(&outer_signal)), value });
                    }
                    let next: Wire = level.wired.iter().find(|w| w.signal == outer_signal)?.clone();
                    // Past a widget with no code, the value is that
                    // widget's signal's: one an event could carry too, or
                    // the code's own value, of a type no event carries.
                    if let Some(t) = &decl.ty {
                        value = HandlerValue::of_type(t).unwrap_or(HandlerValue::OfSignal);
                    }
                    wire = next;
                    depth -= 1;
                }
                // Refused at its own line (`placement_wiring`): never
                // wired.
                _ => return None,
            }
        }
    }

    /// Compiles with the innermost widget scope set aside: an instance's
    /// fill content is written one scope out.
    fn outer<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let scope = self.scopes.pop();
        let scope_root = self.scope_roots.pop();
        let prefix = self.prefix.pop();
        let fills = self.fills.pop();
        let styles = self.style_scopes.pop();
        let widget = self.widget_stack.pop();
        let arrangements = self.arrangement_scopes.pop();
        let wiring = self.wirings.pop();
        let r = f(self);
        self.wirings.extend(wiring);
        self.arrangement_scopes.extend(arrangements);
        if let Some(s) = scope {
            self.scopes.push(s);
        }
        if let Some(root) = scope_root {
            self.scope_roots.push(root);
        }
        if let Some(p) = prefix {
            self.prefix.push(p);
        }
        if let Some(f) = fills {
            self.fills.push(f);
        }
        if let Some(s) = styles {
            self.style_scopes.push(s);
        }
        if let Some(w) = widget {
            self.widget_stack.push(w);
        }
        r
    }

    /// A `slot` line inside a widget body: the default slot splices the
    /// instance's bare children in place (else its own default content); a
    /// named region is a real clipped box showing the fill or its default.
    fn slot_child(&mut self, c: &AstNode, parent_kind: Kind, out: &mut Vec<TmpNode>) {
        let fills = self.fills.last().cloned();
        let is_default = c.name.is_none() && c.props.is_empty() && c.clauses.is_empty();
        if is_default {
            match fills.filter(|f| !f.default.is_empty()) {
                Some(f) => {
                    for item in &f.default {
                        if let AstItem::Node(k) = item {
                            // A `slot` line among the bare children is a
                            // slot of the widget this instance is written
                            // in: its content goes here.
                            if k.type_word == "slot" {
                                self.outer(|me| me.slot_child(k, parent_kind, out));
                                continue;
                            }
                            let mut child = self.outer(|me| me.node(k, Some(parent_kind), None));
                            // Content of the bare default `slot` is
                            // EXEMPT from the free-fill default (the
                            // spec's D71 exemption, GPAR97): a sizeless
                            // box there keeps its content size.
                            if child.node.placement.width == Len::Unset {
                                child.node.placement.width = Len::Hug(0.0);
                            }
                            if child.node.placement.height == Len::Unset {
                                child.node.placement.height = Len::Hug(0.0);
                            }
                            out.push(child);
                        }
                    }
                }
                None => {
                    for item in &c.children {
                        if let AstItem::Node(k) = item {
                            let child = self.node(k, Some(parent_kind), None);
                            out.push(child);
                        }
                    }
                }
            }
            return;
        }
        let fill = fills.and_then(|f| c.name.as_ref().and_then(|n| f.named.get(n).cloned()));
        match fill {
            Some(items) => {
                let mut region = c.clone();
                // The fill replaces the slot's DEFAULT content only: a
                // nested `slot` is the widget's own machinery (the thumb
                // inside a track) and survives, seated after the fill
                // (the addon's slotn.fill-below-nested shape).
                let kept: Vec<AstItem> = region.children.drain(..).filter(|i| matches!(i, AstItem::Node(k) if k.type_word == "slot")).collect();
                let mut tmp = self.node(&region, Some(parent_kind), None);
                for item in &items {
                    if let AstItem::Node(k) = item {
                        if k.type_word == "slot" {
                            self.outer(|me| me.slot_child(k, Kind::Slot, &mut tmp.children));
                            continue;
                        }
                        let child = self.outer(|me| me.node(k, Some(Kind::Slot), None));
                        tmp.children.push(child);
                    }
                }
                for item in &kept {
                    if let AstItem::Node(k) = item {
                        self.slot_child(k, Kind::Slot, &mut tmp.children);
                    }
                }
                out.push(tmp);
            }
            None => {
                let tmp = self.node(c, Some(parent_kind), None);
                out.push(tmp);
            }
        }
    }

    /// Lays a temporary tree into the arena: a node, then ALL its direct
    /// children (contiguous), then each child's own children — so
    /// `children` is a range and `subtree_end` bounds the descendants.
    /// Keeps the file `node` was written in (`node_origins`), and how many
    /// widgets' bodies its line is in. Nodes come here in the order they are
    /// made, lowest first.
    fn note_origin(&mut self, node: NodeId, origin: u16, depth: u16) {
        if origin != 0 {
            self.node_origins.push((node, origin));
        }
        if depth != 0 {
            self.word_lines.depths.push((node, depth));
        }
    }

    /// How many widgets' bodies the line being compiled is in
    /// (`WordLines::widget_depth`); 0 without
    /// `CompileOptions::keeps_word_lines`, where nobody asks.
    ///
    /// Gotcha: a row's template is expanded as a widget is, and its lines are
    /// those of the page that writes it.
    fn widget_depth(&self) -> u16 {
        if !self.options.keeps_word_lines {
            return 0;
        }
        self.widget_stack.iter().filter(|widget| self.widgets.get(*widget).is_some_and(|def| def.template.is_none())).count() as u16
    }

    /// The file `node`, a node of the page by its number, was written
    /// in (`origin`).
    fn node_origin(&self, node: usize) -> u16 {
        match self.node_origins.binary_search_by_key(&node, |(n, _)| n.index()) {
            Ok(at) => self.node_origins[at].1,
            Err(_) => 0,
        }
    }

    fn flatten(&mut self, mut root: TmpNode) {
        if root.node.kind == Kind::Menu {
            self.error("G7031", root.node.line, "a Menu is written inside the node a right click on opens it — as the file's root it has no such node");
        }
        let of_rows: Vec<TmpNode> = self.number_menus(&mut root, false);
        root.children.extend(of_rows);
        if root.node.kind == Kind::Popup {
            self.error("G7019", root.node.line, "a Popup is written inside the node it opens beside (a Button, a Check) — as the file's root it has no such node");
        }
        let (origin, depth): (u16, u16) = (root.origin, root.depth);
        let id = self.push_slot(root.node, root.props, root.handlers, root.whens, root.transitions, root.custom_states, root.arrangements, root.anims, root.key_claim, root.wearing, root.driver, root.follows, root.words, root.placings, NO_NODE);
        self.note_origin(id, origin, depth);
        self.place_children(id, root.children);
    }

    #[allow(clippy::too_many_arguments)]
    fn push_slot(&mut self, mut node: Node, props: Vec<Prop>, handlers: Vec<OnHandler>, whens: Vec<WhenTmp>, transitions: Vec<(Transition, u16)>, custom_states: Vec<StrId>, arrangements: (u32, u32, ArrangementId), anims: (u32, u32), key_claim: u8, wearing: Vec<String>, driver: Option<PendingDriver>, follows: Vec<(PropKey, String, f32)>, words: (u32, u32), placings: (u32, u32), parent: NodeId) -> NodeId {
        // Keyboard reach bakes here (GP26): the kinds that answer a tap
        // answer the keyboard — plus a control root whose contract said
        // so (above); `keyboard_target=off` is the deliberate opt-out
        // (the addon's focus_mode=none + lint pair). A Document takes
        // it for Ctrl+A and a copy of its selection. A Surface takes it
        // when its code hears the keys (`on:key=`).
        let hears_keys: bool = node.kind == Kind::Surface && handlers.iter().any(|handler| self.page.str(handler.event) == "key");
        // A row of a DropDown's list is reached through its DropDown.
        let is_reached: bool = matches!(node.kind, Kind::Button | Kind::WindowButton | Kind::Check | Kind::Toggle | Kind::Radio | Kind::DropDown | Kind::ListItem | Kind::Tab | Kind::TreeItem | Kind::Slider | Kind::Splitter | Kind::Input | Kind::Document) && !node.is_drop_row;
        node.focusable = (node.focusable || hears_keys || is_reached)
            && !props.iter().any(|p| p.key == PropKey::KeyboardTarget && p.value.word(&self.page, PropKey::KeyboardTarget) == Some("off"));
        let id = NodeId::from_index(self.page.nodes.len());
        if let Some(driver) = driver {
            self.pending_drivers.push((id, driver));
        }
        for (key, root, step) in follows {
            self.pending_follows.push((id, key, root, step));
        }
        for cs in custom_states {
            self.page.custom_states.push((id, cs));
        }
        // Ids are handed out in rising order, so the list is written
        // lowest root first, as `Page::widget_arrangements_of` reads it.
        if arrangements.1 != 0 {
            self.page.widget_arrangements.push(WidgetArrangements { root: id, first: arrangements.0, count: arrangements.1, start: arrangements.2 });
        }
        // Lowest root first too, as `Page::widget_anims_of` reads it.
        if anims.1 != 0 {
            self.page.widget_anims.push(WidgetAnims { root: id, first: anims.0, count: anims.1 });
        }
        if key_claim != 0 {
            self.page.key_claims.push((id, key_claim));
        }
        // A Menu that stands open (`stand_open`) is a box in its place.
        let is_over_page: bool = node.kind == Kind::Popup || (node.kind == Kind::Menu && props.iter().any(|prop| prop.key == PropKey::Overlay));
        if is_over_page {
            self.page.popups.push(id);
        }
        for s in wearing {
            self.style_wearers.entry(s).or_default().push(id);
        }
        if words.1 > 0 {
            self.word_lines.boxes.push((id, words.0, words.1));
        }
        if placings.1 > 0 {
            self.word_lines.placed.push((id, placings.0, placings.1));
        }
        node.parent = parent;
        let pf = self.page.props.len() as u32;
        self.page.props.extend(props);
        node.props = (pf, self.page.props.len() as u32 - pf);
        let hf = self.page.handlers.len() as u32;
        self.page.handlers.extend(handlers);
        node.handlers = (hf, self.page.handlers.len() as u32 - hf);
        self.page.nodes.push(node);
        self.node_whens.push(whens);
        for (mut t, origin) in transitions {
            // A `for=` widget's rule watches the hosting control (the
            // nearest press surface above), exactly like its `when` lines.
            t.node = if t.node == HOST_PENDING {
                let mut a = parent;
                while a != NO_NODE && !self.page.nodes[a].kind.is_press_surface() {
                    a = self.page.nodes[a].parent;
                }
                if a == NO_NODE { id } else { a }
            } else {
                id
            };
            self.transition_origins.push(origin);
            self.page.transitions.push(t);
        }
        id
    }

    fn place_children(&mut self, id: NodeId, mut children: Vec<TmpNode>) {
        // A repeat's template goes LAST among its children and its body is
        // laid out FIRST, so `template..subtree_end` is exactly the
        // template's subtree — the one range `Page::clone_subtree` copies
        // whole (a row keeps every node's offset from its root). The order
        // among a repeat's children is invisible: only `empty { }` shows,
        // and only until rows arrive.
        let kind: Kind = self.page.nodes[id].kind;
        let is_repeat: bool = kind == Kind::Repeat;
        if is_repeat {
            children.sort_by_key(|c| c.node.kind != Kind::Empty);
        }
        let first = self.page.nodes.len() as u32;
        let count = children.len() as u32;
        let mut slots: Vec<(NodeId, Vec<TmpNode>)> = Vec::new();
        for child in children {
            let (origin, depth): (u16, u16) = (child.origin, child.depth);
            let row_body: Option<RowBody> = child.row_body;
            let cid = self.push_slot(child.node, child.props, child.handlers, child.whens, child.transitions, child.custom_states, child.arrangements, child.anims, child.key_claim, child.wearing, child.driver, child.follows, child.words, child.placings, id);
            self.note_origin(cid, origin, depth);
            if let Some(body) = row_body {
                self.row_bodies.push((cid, body));
            }
            slots.push((cid, child.children));
        }
        self.page.nodes[id].children = (first, count);
        if kind == Kind::Label && (first..first + count).any(|child| self.page.nodes[child as usize].kind != Kind::Run) {
            self.page.box_labels.push(id);
        }
        if is_repeat && slots.len() > 1 {
            slots.rotate_right(1); // the template (last) lays out first
        }
        for (cid, rest) in slots {
            self.place_children(cid, rest);
        }
        self.page.finish_subtree(id);
    }

    fn gap(&mut self, node: &mut Node, n: &AstNode, parent_kind: Option<Kind>) {
        if !parent_kind.map(Kind::is_stack).unwrap_or(false) {
            self.error_in(n.origin, "G0047", n.line, "`gap` lives in a Column/Row (Flow and Grid → spacing=, Layers → margins)");
        }
        match n.args.first() {
            Some(AstValue::Num { value, .. }) => node.gap = *value,
            Some(AstValue::Ident { word, .. }) if word.eq_ignore_ascii_case("fill") => {
                node.gap_fill = true;
                node.gap = 1.0;
            }
            Some(AstValue::Call { name, args }) if name == "fill" => {
                node.gap_fill = true;
                node.gap = args.first().and_then(AstValue::as_num).unwrap_or(1.0);
            }
            _ => self.error_in(n.origin, "G0048", n.line, "`gap` needs a size: `gap 12` or `gap fill`"),
        }
        if n.name.is_some() {
            self.error_in(n.origin, "G0045", n.line, "`gap` is never named — space you must address is a real node");
        }
    }

    /// Wiring a gesture event where it can never fire is an error, so the
    /// on-one-node conflict between `on:pointer` and the interpreted
    /// vocabulary cannot be written at all: a press surface refuses
    /// `pointer`, a passive box refuses `press`/`release`/`activate` —
    /// otherwise the pointer wire would win the finger and the others
    /// would sit dead without a word.
    /// Checks a Button's autorepeat words against each other and its
    /// `on:autorepeat=` line (G2024): the wait and the pace written
    /// together; a pace of one number above 0, or two that speed up
    /// (`[from, to]`, `to` the higher); `autorepeat_speed_up_sec=` with two
    /// numbers, and only then; a line that hears the repeats.
    ///
    /// Needed because a half-written autorepeat would build clean and
    /// never repeat, or repeat with nobody hearing it.
    ///
    /// A theme value (`autorepeat_after_sec=$wait`) is checked as the
    /// value it names; a widget's own `$param` is known only where the
    /// widget is used, so it passes here.
    fn check_autorepeat(&mut self, tmp: &TmpNode, line: u32) {
        let page: &Page = &self.page;
        let find = |key: PropKey| tmp.props.iter().rev().find(|p| p.key == key).map(|p| crate::runtime::deref(page, NO_STR, p.value));
        let (after, per, speed_up) = (find(PropKey::AutorepeatAfterSec), find(PropKey::AutorepeatPerSec), find(PropKey::AutorepeatSpeedUpSec));
        // Looked up, never added: a page whose file has no such line keeps
        // its string table as it was.
        let event: StrId = self.page.intern_lookup("autorepeat");
        let is_heard: bool = event != NO_STR && tmp.handlers.iter().any(|h| h.event == event);
        if after.is_none() && per.is_none() && speed_up.is_none() {
            if is_heard {
                self.error("G2024", line, "`on:autorepeat=` needs `autorepeat_after_sec=` and `autorepeat_per_sec=` — the wait before the first repeat and how many come a second (`autorepeat_after_sec=0.5, autorepeat_per_sec=10`)");
            }
            return;
        }
        if !is_heard {
            self.error("G2024", line, "this Button repeats while held, and no line hears it — add `on:autorepeat=<Handler>` (often the same handler as `on:press=`)");
        }
        match after {
            Some(Value::VNum(sec)) if sec > 0.0 => {}
            Some(Value::VRef { .. }) => {}
            Some(_) => self.error("G2024", line, "`autorepeat_after_sec=` is the wait in seconds from the finger's landing to the first repeat — a number above 0 (`autorepeat_after_sec=0.5`)"),
            None => self.error("G2024", line, "a Button that repeats needs `autorepeat_after_sec=` — the wait in seconds before the first repeat"),
        }
        if matches!(per, Some(Value::VRef { .. })) {
            return;
        }
        let is_speeding_up: Option<bool> = match per {
            Some(Value::VNum(n)) if n > 0.0 => Some(false),
            Some(list @ Value::VList(..)) => match self.page.list(list) {
                [Value::VNum(from), Value::VNum(to)] if *from > 0.0 && to > from => Some(true),
                _ => None,
            },
            _ => None,
        };
        match (per, is_speeding_up) {
            (None, _) => self.error("G2024", line, "a Button that repeats needs `autorepeat_per_sec=` — how many repeats a second (`autorepeat_per_sec=10`), or `[from, to]` for a pace that speeds up"),
            (Some(_), None) => self.error("G2024", line, "`autorepeat_per_sec=` is repeats a second: one number above 0 keeps the pace even (`autorepeat_per_sec=10`), `[from, to]` speeds it up, the second number higher (`autorepeat_per_sec=[5, 30]`)"),
            (Some(_), Some(true)) => match speed_up {
                Some(Value::VNum(sec)) if sec > 0.0 => {}
                Some(Value::VRef { .. }) => {}
                Some(_) => self.error("G2024", line, "`autorepeat_speed_up_sec=` is how many seconds the pace takes to go from the first `autorepeat_per_sec=` number to the second — a number above 0"),
                None => self.error("G2024", line, "`autorepeat_per_sec=[from, to]` speeds up — say in how many seconds with `autorepeat_speed_up_sec=` (`autorepeat_speed_up_sec=0.9`)"),
            },
            (Some(_), Some(false)) => {
                if speed_up.is_some() {
                    self.error("G2024", line, "one `autorepeat_per_sec=` number keeps the pace even, so nothing speeds up — drop `autorepeat_speed_up_sec=`, or write `autorepeat_per_sec=[from, to]`");
                }
            }
        }
    }

    fn check_event_kind(&mut self, event: &str, kind: Kind, is_behavior_root: bool, line: u32) {
        match event {
            // A Slider brackets its drag with press/release (no activate),
            // and so does the root of a widget with a behavior.
            "press" | "release" if !kind.is_press_surface() && kind != Kind::Slider && !is_behavior_root => {
                self.error("G0072", line, format!("`on:{event}` fires only on a press surface (Button, Check, Toggle, Radio, ListItem), a Slider, or the root of a widget with a `behavior` line — a {kind:?} never emits it"));
            }
            "change" if kind == Kind::Radio => {
                self.error("G0072", line, "`change` lives on the `choice` group — the value is \"which one\"; wire `on:change=` on the choice line (a Radio exposes `when selected`)");
            }
            "close" if !matches!(kind, Kind::Tabs | Kind::Tab | Kind::Dock) => {
                self.error("G0072", line, format!("`on:close` is a tab's: a `Tabs` or a `Dock` raises it when the user asks to close a tab (Ctrl+W, the mouse's middle button) — a {kind:?} never emits it"));
            }
            "reselect" if !matches!(kind, Kind::Tabs | Kind::Tab | Kind::Dock) => {
                self.error("G0072", line, format!("`on:reselect` is a tab's: a `Tabs` or a `Dock` raises it when the tab that is picked already is pressed again — a {kind:?} never emits it"));
            }
            "reorder" if kind == Kind::Dock => {
                self.error("G0072", line, "`on:reorder` is a `Tabs`': a Dock moves its panes by itself, and `save_layout` keeps where they are — take the line out");
            }
            "reorder" if kind != Kind::Tabs => {
                self.error("G0072", line, format!("`on:reorder` is a `Tabs`': it lets the user drag the tabs its `repeat` makes, and says where one was dropped — a {kind:?} never emits it"));
            }
            "drag_out" if !matches!(kind, Kind::Tabs | Kind::List | Kind::ListItem | Kind::Tree | Kind::TreeItem) => {
                self.error("G0072", line, format!("`on:drag_out` is a `Tabs`', a `List`'s or a `Tree`'s: it says that the user dragged a tab its `repeat` makes out of the strip, or a row out of its place, and where the pointer is — a {kind:?} never emits it"));
            }
            "pane_from_outside" if kind != Kind::Dock => {
                self.error("G0072", line, format!("`on:pane_from_outside` is a `Dock`'s: it says that the user let go of a pane of another page over the Dock, for the page's code to take — a {kind:?} never emits it"));
            }
            "open" if !matches!(kind, Kind::Tree | Kind::TreeItem | Kind::Menu) => {
                self.error("G0072", line, format!("`on:open` is a Tree's: a row that is no `leaf` raises it when it opens or closes, with its new side (and a `Menu`'s: it is about to show) — a {kind:?} never emits it"));
            }
            "activate" | "double_click" if kind == Kind::DropDown => {
                self.error("G0072", line, format!("`on:{event}` on a DropDown — a press opens its list; what it reports is the pick, with `on:change=`, or a row's own `on:activate=`"));
            }
            "activate" | "double_click" if !kind.is_press_surface() && !kind.holds_rows() && kind != Kind::Dock => {
                self.error("G0072", line, format!("`on:{event}` fires only on a press surface (Button, Check, Toggle, Radio, ListItem) or the List that owns them — a {kind:?} never emits it"));
            }
            "pointer" | "pointer_multi" if kind.is_press_surface() || matches!(kind, Kind::Scroll | Kind::Document | Kind::Slider | Kind::Splitter | Kind::Input) => {
                self.error("G0072", line, format!("`on:{event}` takes the raw finger, so a {kind:?}'s own gestures would never fire — put the pointer surface on a passive box (Layers, Panel)"));
            }
            "run_activate" if !matches!(kind, Kind::Label | Kind::Document) => {
                self.error("G0072", line, format!("`on:run_activate` fires only on a Label or a Document: a press on the words of a link of its text (`RichText::push_link`, a Markdown link) — a {kind:?} never emits it"));
            }
            "task_toggle" if !matches!(kind, Kind::Label | Kind::Document) => {
                self.error("G0072", line, format!("`on:task_toggle` fires only on a Label or a Document: a tap on a task's Check in its Markdown (`- [ ]`) — a {kind:?} never emits it"));
            }
            "select" if kind != Kind::Document => {
                self.error("G0072", line, format!("`on:select` fires only on a Document: its selection changed — a {kind:?} never emits it"));
            }
            "autorepeat" if kind != Kind::Button => {
                self.error("G0072", line, format!("`on:autorepeat` fires only on a Button that repeats while held (`autorepeat_after_sec=`, `autorepeat_per_sec=`) — a {kind:?} never emits it"));
            }
            "hover" | "wheel" if kind.is_press_surface() || kind.is_scroller() || matches!(kind, Kind::Slider | Kind::Splitter | Kind::Input) => {
                self.error("G0072", line, format!("`on:{event}` is for a box the program's code handles itself, and a {kind:?} has its own answer to the mouse — put it on a passive box (Layers, Panel)"));
            }
            _ => {}
        }
    }

    /// Whether an `on:arrangement_settled=` line sits where a flip is
    /// heard; an error when it does not (G0087).
    ///
    /// Needed because an arrangement belongs to a widget or to the page,
    /// and to no node inside: the root of a widget's body hears that
    /// widget's own flips, the page's root hears the page's. On any
    /// other line the event would never come. (The line that places a
    /// widget takes the widget's signals only: G5005.)
    fn check_arrangement_settled_place(&mut self, is_widget_root: bool, is_file_root: bool, line: u32) -> bool {
        if is_widget_root {
            let declares_one: bool = self.arrangement_scopes.last().is_some_and(|scope| scope.names.iter().any(|name| !name.is_empty()));
            if !declares_one {
                let widget: String = self.widget_stack.last().cloned().unwrap_or_default();
                self.error("G0087", line, format!("`on:arrangement_settled=` in widget `{widget}`, which declares no arrangement — the event says a flip of the widget's own arrangement has landed: declare one beside the body (`arrangement <name>`), or drop the line"));
            }
            return declares_one;
        }
        if is_file_root && self.widget_stack.is_empty() {
            let declares_one: bool = self.page.arrangements.iter().any(|a| *a != NO_STR);
            if !declares_one {
                self.error("G0087", line, "`on:arrangement_settled=` in a file that declares no arrangement — the event says a flip of the page's arrangement has landed: declare one (`arrangement <name>`), or drop the line");
            }
            return declares_one;
        }
        self.error("G0087", line, "`on:arrangement_settled=` goes on a root line — the root of a widget's body hears that widget's arrangement land, the page's root hears the page's; a node inside hears neither");
        false
    }

    fn handler(&mut self, event: &str, p: &AstProp) -> Option<OnHandler> {
        let outer: u16 = self.enter_origin(p.origin);
        let handler: Option<OnHandler> = self.handler_inner(event, p);
        self.origin = outer;
        handler
    }

    fn handler_inner(&mut self, event: &str, p: &AstProp) -> Option<OnHandler> {
        if event == "uncover" {
            self.error_in(p.origin, "G0049", p.line, "`on:uncover` is gone — a page says how it comes back onto the screen in the `back_enter` slot of its `page_transition` block");
            return None;
        }
        if !EVENTS.contains(&event) {
            let hint = match event {
                "pressed" | "activated" => "activate",
                "button_down" => "press",
                "button_up" | "released" => "release",
                "toggled" | "changed" | "value_changed" | "text_submitted" => "change",
                "changing" | "text_changed" | "input" => "edit",
                "touch" | "gui_input" => "pointer",
                "dblclick" | "double_tap" | "double_press" | "double_activate" => "double_click",
                "reselected" | "tab_reselected" => "reselect",
                "pinch" | "magnify" | "zoomed" => "zoom",
                _ => "",
            };
            if hint.is_empty() {
                self.error_in(p.origin, "G0049", p.line, format!("`on:{event}` is no event (§7) — the events are {}; a widget's signals are wired on the line that places it", EVENTS.join(", ")));
            } else {
                self.error_in(p.origin, "G0049", p.line, format!("`on:{event}` is spelled `on:{hint}`"));
            }
            return None;
        }
        let action: Action = self.action_of(event, p)?;
        // `on:show` and `on:hide` play an anim and nothing else. A node
        // shows or hides inside the runtime (a `when`, `Runtime::show`):
        // no event leaves for a host and nothing flips an arrangement,
        // so any other action would sit there and never run.
        if matches!(event, "show" | "hide") && !matches!(action, Action::Play(_)) {
            self.error_in(p.origin, "G0084", p.line, format!("`on:{event}` takes `play(<anim>)` only — a node that shows or hides sends no event, so `{}` would never run", spell(&p.value)));
            return None;
        }
        let event_id = self.intern(event);
        Some(OnHandler { event: event_id, action, value: HandlerValue::NoValue })
    }

    /// The action `p`, an `on:<word>=` line, names: a handler name, `go`,
    /// `toggle`, `play` or `emit`, compiled at the level the compiler is
    /// on (a name a widget declares is that widget's own in its body).
    ///
    /// Returns `None` after an error.
    fn action_of(&mut self, word: &str, p: &AstProp) -> Option<Action> {
        let action = match &p.value {
            AstValue::Ident { word, .. } => Action::Named(self.intern(word)),
            AstValue::Call { name, args } => {
                let arg = args.first().and_then(AstValue::as_ident).unwrap_or("");
                // One argument per action (GPAR93): the extras would be
                // dropped silently — `emit` carries the name alone, a
                // flip goes to one arrangement.
                if matches!(name.as_str(), "go" | "toggle" | "play" | "emit") && args.len() > 1 {
                    self.error_in(p.origin, "G0050", p.line, format!("`{name}(…)` takes one argument, got {} — the extras would carry nothing", args.len()));
                    return None;
                }
                match name.as_str() {
                    "go" | "toggle" => {
                        if arg == "base" && name == "toggle" {
                            self.error_in(p.origin, "G0050", p.line, "`toggle(base)` — base is home, use `go(base)`");
                        }
                        // In the body of a widget that declares the
                        // name, it is that widget's own arrangement: the
                        // action sets the arrangement of the instance
                        // its node is in. Any other name is the page's.
                        let own: Option<ArrangementId> = if arg == "base" { self.own_base() } else { self.own_arrangement(arg) };
                        if let Some(place) = own {
                            if name == "go" { Action::GoInWidget(place) } else { Action::ToggleInWidget(place) }
                        } else {
                            let target = if arg == "base" {
                                BASE
                            } else {
                                let id = self.intern(arg);
                                match self.page.arrangements.iter().position(|a| *a == id) {
                                    Some(i) => ArrangementId::from_index(i),
                                    None => {
                                        self.error_in(p.origin, "G0051", p.line, format!("`{name}({arg})`: unknown arrangement"));
                                        return None;
                                    }
                                }
                            };
                            if name == "go" { Action::Go(target) } else { Action::ToggleArrangement(target) }
                        }
                    }
                    "play" => Action::Play(self.anim_ref(arg, p.line)),
                    "emit" if arg.is_empty() => {
                        self.error_in(p.origin, "G0052", p.line, "`emit()` names what it raises — `emit(saved)`");
                        return None;
                    }
                    "emit" => Action::Emit(self.intern(arg)),
                    other => {
                        self.error_in(p.origin, "G0052", p.line, format!("`{other}(…)` is not an action (play, go, toggle, emit, or a handler name)"));
                        return None;
                    }
                }
            }
            other => {
                self.error_in(p.origin, "G0052", p.line, format!("`on:{word}` needs a handler name or an action, not `{}`", spell(other)));
                return None;
            }
        };
        Some(action)
    }

    /// Whether `p`, an `on:<word>=` line written on a page (no widget
    /// around it), is `emit(<name>)`, which is refused there (G5014).
    ///
    /// Needed so one thing has one spelling: `emit` raises a signal of the
    /// widget a node is in, and on a page `on:activate=emit(Save)` would
    /// build what `on:activate=Save` builds. A malformed `emit` is left to
    /// `handler`, which says what is wrong with it.
    fn refuses_emit_on_a_page(&mut self, word: &str, p: &AstProp) -> bool {
        // A hook takes `play(…)` only, and G0084 says so.
        if PLACEMENT_HOOKS.contains(&word) {
            return false;
        }
        let AstValue::Call { name, args } = &p.value else { return false };
        let Some(target) = args.first().and_then(AstValue::as_ident).filter(|_| name == "emit" && args.len() == 1) else { return false };
        let outer: u16 = self.enter_origin(p.origin);
        self.error_in(p.origin, "G5014", p.line, format!("`on:{word}=emit({target})` on a page: `emit` raises a signal of the widget a node is in, and a page has none — write the handler's name: `on:{word}={target}`"));
        self.origin = outer;
        true
    }

    /// One `on:<event>=` word written in a file, on a node of kind `kind`
    /// (`carries`: what the node's event gives, `EventCarries`), as the
    /// node's handler, at the level the word is written on.
    ///
    /// Needed because the word means a different thing on each level: on
    /// a page a name is the page's handler; inside a widget with code it
    /// is that code's handler; inside a widget with no code only the
    /// widget's own signals and actions (`emit`, `go`, `play`) may stand.
    ///
    /// Returns `None` for a refused word, and for `emit` of a signal the
    /// placement does not wire: that event goes nowhere.
    fn on_word(&mut self, event: &str, p: &AstProp, kind: Kind, carries: EventCarries) -> Option<OnHandler> {
        let Some(level) = self.wirings.last() else {
            if self.refuses_emit_on_a_page(event, p) {
                return None;
            }
            return self.handler(event, p);
        };
        match &p.value {
            AstValue::Call { name, args } if name == "emit" => {
                let Some(signal) = args.first().and_then(AstValue::as_ident).map(str::to_string) else { return self.handler(event, p) };
                if args.len() > 1 {
                    return self.handler(event, p);
                }
                self.emit_in_widget(event, &signal, p, kind, carries)
            }
            AstValue::Ident { word, .. } if !level.has_code => {
                let widget: String = level.widget.clone();
                let hint: String = match level.signals.first() {
                    Some(s) => format!("raise one of its signals: `on:{event}=emit({})`", s.name),
                    None => format!("declare a signal (`signal {}`) and raise it: `on:{event}=emit({})`", crate::emit::snake_case(word), crate::emit::snake_case(word)),
                };
                let outer: u16 = self.enter_origin(p.origin);
                self.error_in(p.origin, "G5008", p.line, format!("`on:{event}={word}` in widget `{widget}`, which has no `code` line: a widget's file names no handler of the page — {hint}; the line that places the widget names the page's handler (`on:<signal>={word}`)"));
                self.origin = outer;
                None
            }
            _ => self.handler(event, p),
        }
    }

    /// `emit(<signal>)` on a node inside the body of the innermost widget
    /// being built: the widget's signal, raised by `event`.
    ///
    /// Needed so a widget with no code costs nothing while the page runs:
    /// the line that placed this instance (`on:<signal>=<Name>`) becomes
    /// the node's own handler here. A widget with code keeps the signal
    /// (`Action::Emit`): its generated routing raises it, past its code.
    ///
    /// Returns `None` for a signal the widget lacks (an error) and for one
    /// its placement does not wire: that event goes nowhere.
    fn emit_in_widget(&mut self, event: &str, signal: &str, p: &AstProp, kind: Kind, carries: EventCarries) -> Option<OnHandler> {
        let level: Wiring = self.wirings.last().cloned().expect("inside a widget");
        let outer_origin: u16 = self.enter_origin(p.origin);
        let Some(decl) = level.signals.iter().find(|s| s.name == signal).cloned() else {
            let list: String = if level.signals.is_empty() { "it declares none".to_string() } else { format!("its signals: {}", level.signals.iter().map(|s| format!("`{}`", s.name)).collect::<Vec<_>>().join(", ")) };
            self.error_in(p.origin, "G5007", p.line, format!("`emit({signal})`: widget `{}` has no signal `{signal}` — {list}; a widget raises the signals its `signal` line declares", level.widget));
            self.origin = outer_origin;
            return None;
        };
        // The value the variant carries comes from the event: it must
        // carry one of the signal's type.
        let value: HandlerValue = match &decl.ty {
            None => HandlerValue::NoValue,
            Some(ty) => match (HandlerValue::of_type(ty), carries) {
                (Some(v @ (HandlerValue::ValueF64 | HandlerValue::ValueF32)), EventCarries::Number) => v,
                (Some(HandlerValue::ValueBool), EventCarries::OnOff) => HandlerValue::ValueBool,
                _ => {
                    let what: &str = match carries {
                        EventCarries::Nothing => "no value",
                        EventCarries::Number => "a number (`f64`, `f32`)",
                        EventCarries::OnOff => "an on/off (`bool`)",
                        EventCarries::Other => "a value no signal type takes (text, a pick)",
                    };
                    self.error_in(p.origin, "G5007", p.line, format!("`on:{event}=emit({signal})`: `{signal}` carries `{ty}`, and `{event}` on a {kind:?} carries {what} — raise a signal with no value here, or with the type the event carries; a value of another type comes from the widget's code (`cx.emit`)"));
                    self.origin = outer_origin;
                    return None;
                }
            },
        };
        self.origin = outer_origin;
        let signal_id: StrId = self.intern(signal);
        if level.has_code {
            return Some(OnHandler { event: self.intern(event), action: Action::Emit(signal_id), value });
        }
        let Some(wire) = level.wired.iter().find(|w| w.signal == signal).cloned() else {
            self.unheard = Some(Unheard { widget: level.widget, signal: signal.to_string(), line: level.line, origin: level.origin, is_on_page: self.wirings.len() == 1 });
            return None;
        };
        if let Some(action) = wire.action {
            return Some(OnHandler { event: self.intern(event), action, value: HandlerValue::NoValue });
        }
        // The placement's word names the handler of its own level: the
        // value is this signal's when it names a handler there, the next
        // signal's when it raises one in turn.
        let names_a_handler: bool = matches!(wire.word.value, AstValue::Ident { .. });
        let mut h: OnHandler = self.outer(|c| c.on_word(event, &wire.word, kind, carries))?;
        if names_a_handler {
            h.value = value;
        }
        Some(h)
    }

    /// The shipped seat-move fences (GPAR73): the value names a declared
    /// seat (or `home`), the occupant is a plain node whose resting home
    /// is a container, and a move never enters its own subtree. `Some` =
    /// the seat's name id (`home` included); `None` = refused, error out.
    fn seat_move_ok(&mut self, occupant: NodeId, prop: &Prop, line: u32) -> Option<StrId> {
        let oname = self.page.str(self.page.nodes[occupant].name).to_string();
        let Value::VIdent(vid) = prop.value else {
            self.error("G1016", line, format!("`{oname}.seat` names a declared seat — `{oname}.seat = sideSeat`"));
            return None;
        };
        if self.page.nodes[occupant].kind == Kind::Seat {
            self.error("G1016", line, "a seat can't be reseated — move the occupant node");
            return None;
        }
        // FLIP from the shipped home-must-be-container fence: the Rust
        // dialect PARKS occupants under free parents (D263; caption_page
        // parks panelMain under the View) and the runtime seats them.
        let vname = self.page.str(vid).to_string();
        if vname == "home" {
            return Some(vid);
        }
        let target = self.page.find(&vname).filter(|s| self.page.nodes[*s].kind == Kind::Seat);
        let Some(sid) = target else {
            let seats: Vec<String> = self.page.nodes.iter().filter(|nn| nn.kind == Kind::Seat && nn.name != NO_STR).map(|nn| self.page.str(nn.name).to_string()).collect();
            let hint = if seats.is_empty() { "declare one inside a container: `seat sideSeat`".to_string() } else { format!("the declared seats: {}", seats.join(", ")) };
            self.error("G1016", line, format!("'{vname}' is not a declared seat — {hint}"));
            return None;
        };
        // Cycle: walk the seat's parents — `subtree_end` over-reaches
        // into later siblings (the flatten order), a range test would
        // refuse legal sibling seats.
        let mut p = sid;
        while p != NO_NODE {
            if p == occupant {
                self.error("G1016", line, format!("seat '{vname}' sits inside '{oname}' — a node can't move into its own subtree"));
                return None;
            }
            p = self.page.nodes[p].parent;
        }
        Some(vid)
    }

    /// Every Radio in a choice's subtree joins its group (however deep
    /// through Rows/Columns); the one named by `value=` starts selected.
    fn join_choice(t: &mut TmpNode, index: u16, start: StrId, radios: &mut u32, found: &mut bool) {
        if t.node.kind == Kind::Radio {
            t.node.choice = index;
            // Past the last place a pick carries the build refuses the
            // choice (G0069); the number kept is never read.
            t.node.choice_place = u16::try_from(*radios).unwrap_or(u16::MAX);
            *radios += 1;
            if start != NO_STR && t.node.name == start {
                t.node.initial_states |= SELECTED;
                *found = true;
            }
        }
        for c in &mut t.children {
            Self::join_choice(c, index, start, radios, found);
        }
    }

    /// Checks what a `Tabs` line holds: its `template` lines (taken out
    /// before this runs), one `layout` block, and nothing else.
    ///
    /// Needed because a Tabs with no block would lie some way nobody
    /// wrote: the block is where a reader sees a strip or side tabs.
    fn check_tabs_body(&mut self, n: &AstNode) {
        let inner: Vec<&AstNode> = n.children.iter().filter_map(|i| if let AstItem::Node(k) = i { Some(k) } else { None }).collect();
        let blocks: usize = inner.iter().filter(|k| k.type_word == "layout").count();
        let shown: &str = n.name.as_deref().unwrap_or("tabs");
        if blocks == 0 {
            self.error_in(n.origin, "G9020", n.line, format!("a `Tabs` says how its tabs lie, in a `layout` block that holds them — a strip: `Tabs {shown} {{ layout Row {{ Tab home …  Tab files … }} }}`; tabs down a side: `layout Column {{ … }}`"));
        } else if blocks > 1 {
            self.error_in(n.origin, "G9020", n.line, "a `Tabs` has one `layout` block — it holds every tab; a `when` turns it another way (`tabs.layout = Column`)");
        }
        if let Some(k) = inner.iter().find(|k| !matches!(k.type_word.as_str(), "layout" | "template" | "when" | "transition" | "theme")) {
            let hint: &str = match k.type_word.as_str() {
                "Tab" | "repeat" => "its tabs go inside its `layout` block",
                "empty" => "a Tabs has no `empty { }`: with no tab it shows nothing",
                _ => "a box beside the tabs is written beside the `Tabs`, and a tab's content in a `ChildPage` the page sets",
            };
            self.error_in(k.origin, "G9020", k.line, format!("`{}` in a Tabs' body — a `Tabs` holds its `template` lines and its `layout` block; {hint}", k.type_word));
        }
        if n.name.is_none() {
            self.error_in(n.origin, "G9020", n.line, "a `Tabs` needs a name: its tabs' enum is named from it (`Tabs tabs` gives `Tab`, `Tabs side` gives `SideTab`)");
        }
        let has_repeat: bool = inner.iter().filter(|k| k.type_word == "layout").flat_map(|k| &k.children).any(|i| matches!(i, AstItem::Node(k) if k.type_word == "repeat"));
        if let Some(p) = n.props.iter().find(|p| p.key == "on:reorder")
            && !has_repeat
        {
            self.error_in(p.origin, "G9020", p.line, "`on:reorder=` on a `Tabs` with no `repeat` — the user drags the tabs a `repeat` makes, whose order is your data; a `Tab` line keeps the place the file gives it");
        }
        if let Some(p) = n.props.iter().find(|p| p.key == "on:drag_out")
            && !has_repeat
        {
            self.error_in(p.origin, "G9020", p.line, "`on:drag_out=` on a `Tabs` with no `repeat` — the user drags out the tabs a `repeat` makes, which your code takes out of its list; a `Tab` line stays where the file writes it");
        }
    }

    /// Gives each `Tab` under a Tabs' `layout` block its place: a `Tab`
    /// line written out takes the next place, and every row of the
    /// `repeat` shares the place of the repeat's one `Tab` line. Picks
    /// the tab the page starts on: the written `Tab` that says
    /// `selected=true`, else the first written one.
    ///
    /// Needed because the place IS the variant of the tabs' enum a pick
    /// reports (`Node::choice_place`, copied to each row the repeat
    /// makes), and because one tab is always picked.
    fn place_tabs(&mut self, children: &mut [TmpNode], line: u32) {
        let mut place: u32 = 0;
        let mut picked: Option<usize> = None;
        let mut first_written: Option<usize> = None;
        let mut errors: Vec<(u32, String)> = Vec::new();
        for (at, child) in children.iter_mut().enumerate() {
            match child.node.kind {
                Kind::Tab => {
                    if child.node.name == NO_STR {
                        errors.push((child.node.line, "a `Tab` needs a name: it is the tab's variant in the page's handlers (`Tab home` gives `Tab::Home`)".to_string()));
                    }
                    child.node.choice_place = u16::try_from(place).unwrap_or(u16::MAX);
                    place += 1;
                    first_written.get_or_insert(at);
                    if child.node.initial_states & SELECTED != 0 {
                        if picked.is_some() {
                            errors.push((child.node.line, "a second `Tab` with `selected=true` — one tab is picked at the start".to_string()));
                        }
                        picked = Some(at);
                    }
                }
                Kind::Repeat => {
                    for row in child.children.iter_mut().filter(|row| row.node.kind == Kind::Tab) {
                        if row.node.name == NO_STR {
                            errors.push((row.node.line, "the `Tab` of a `repeat` needs a name: it is those tabs' variant in the page's handlers (`Tab open` gives `Tab::Open(key)`)".to_string()));
                        }
                        if row.node.initial_states & SELECTED != 0 {
                            errors.push((row.node.line, "`selected=true` on the `Tab` of a `repeat` would pick every row — code picks one by its key (`rt.pick_tab`)".to_string()));
                            row.node.initial_states &= !SELECTED;
                        }
                        row.node.choice_place = u16::try_from(place).unwrap_or(u16::MAX);
                    }
                    place += 1;
                }
                _ => {}
            }
        }
        if picked.is_none() && let Some(at) = first_written {
            children[at].node.initial_states |= SELECTED;
        }
        if place > u32::from(u16::MAX) {
            errors.push((line, format!("a Tabs holds {place} `Tab` lines — at most {}, the places a pick can carry", u16::MAX)));
        }
        for (line, message) in errors {
            self.error("G9020", line, message);
        }
    }

    /// Checks each `when` that writes `list`'s `layout` word
    /// (`picker.layout = Column`).
    ///
    /// Needed because two mistakes would build and show nothing: a
    /// List with no `layout` block has no box to lay out another way,
    /// and a List turned onto its other axis with no size written there
    /// gets no room for a single row (a List takes the room of its
    /// scroll axis by default for the layout its block writes, and for
    /// that one alone).
    fn check_layout_writes(&mut self, list: NodeId) {
        let node: &Node = &self.page.nodes[list];
        let (first, count): (u32, u32) = node.whens;
        let (line, name): (u32, StrId) = (node.line, node.name);
        let rows: Option<NodeId> = crate::layout::rows_box(&self.page, list);
        let is_strip: bool = rows.is_some_and(|rows| self.page.nodes[rows].kind == Kind::Row);
        let (is_width_unwritten, is_height_unwritten): (bool, bool) = self.list_sizes_unwritten.iter().find(|(l, n, _, _)| *l == line && *n == name).map_or((false, false), |(_, _, w, h)| (*w, *h));
        let mut errors: Vec<(u32, String)> = Vec::new();
        let mut uncovered: Vec<(u32, String)> = Vec::new();
        let is_windowed: bool = self.page.repeats.iter().any(|r| r.is_windowed && crate::runtime::row_holder_above(&self.page, r.node) == Some(list));
        let mut turned: Option<u32> = None;
        let cover: Option<&TemplateCover> = self.list_covers.iter().find(|(l, n, _)| *l == line && *n == name).map(|(_, _, cover)| cover);
        let whens: &[When] = &self.page.whens[first as usize..(first + count) as usize];
        for w in whens {
            let props: &[Prop] = &self.page.props[w.props.0 as usize..(w.props.0 + w.props.1) as usize];
            let Some(to) = props.iter().find(|p| p.key == PropKey::Layout).and_then(|p| p.value.word(&self.page, PropKey::Layout)) else { continue };
            if is_windowed && to != "Column" {
                turned = Some(w.line);
                continue;
            }
            if rows.is_none() {
                errors.push((w.line, format!("`layout = {to}` on a List with no `layout` block — write the block, it says how the rows lie at the start and holds them: `layout Column {{ repeat … }}`")));
                continue;
            }
            if let Some(cover) = cover && !cover.all && !cover.layouts.iter().any(|l| l == to) {
                uncovered.push((w.line, format!("`layout = {to}`: a row of this List takes its body from a `template`, and no template is for `{to}` — write `template ListItem for_layout={to} … {{ … }}`, or one with no `for_layout=` for every layout the others leave")));
            }
            let to_strip: bool = to == "Row";
            if to_strip == is_strip {
                continue;
            }
            // The size along the axis the List scrolls on after the
            // write: on the List's line or in its style, or in a `when`
            // of the same state.
            let (key, word, is_unwritten): (PropKey, &str, bool) = if to_strip { (PropKey::Width, "width", is_width_unwritten) } else { (PropKey::Height, "height", is_height_unwritten) };
            let is_written_beside: bool = whens.iter().filter(|other| other.state == w.state && other.of == w.of).any(|other| self.page.props[other.props.0 as usize..(other.props.0 + other.props.1) as usize].iter().any(|p| p.key == key));
            if is_unwritten && !is_written_beside {
                let (was, now): (&str, &str) = if to_strip { ("down", "sideways") } else { ("sideways", "down") };
                errors.push((w.line, format!("`layout = {to}` turns the List from scrolling {was} to scrolling {now}, and no `{word}` is written for it — write `{word} = fill` (or a size) beside it; a List takes the room of its scroll axis by itself only for the layout its `layout` block writes")));
            }
        }
        if let Some(line) = turned {
            self.error_at(list.index(), "G9022", line, "a `when` lays out a List with `row_height=` another way — its rows lie one above the other, always; take the `row_height=` off, or the `when`");
        }
        for (line, message) in errors {
            self.error_at(list.index(), "G9017", line, message);
        }
        for (line, message) in uncovered {
            self.error_at(list.index(), "G9019", line, message);
        }
    }

    /// Makes each `template` line of the List `n` into a widget whose host
    /// is the row, and gives each row with no body an instance of every
    /// one, with the row's words the template declares.
    ///
    /// Needed so a row is one short line (`ListItem title=$item.title`)
    /// and its look is written once, beside the List's other lines. A
    /// template is built by what builds a widget (`$params`, one root, a
    /// `when` beside the root that answers the row's states).
    ///
    /// Returns the List's lines to build in place of `n`, the layouts
    /// the List raises a state for (one a `for_layout=`), and what the
    /// templates cover.
    fn with_row_templates(&mut self, n: &AstNode, row_word: &str, row_kind: Kind) -> (AstNode, Vec<String>, TemplateCover) {
        let mut made: Vec<RowTemplate> = Vec::new();
        let mut place: usize = 0;
        for t in n.children.iter().filter_map(|c| if let AstItem::Node(k) = c { Some(k) } else { None }).filter(|k| k.type_word == "template") {
            place += 1;
            let outer: u16 = self.enter_origin(t.origin);
            let template: Option<RowTemplate> = self.row_template(t, row_word, row_kind, place, &made);
            self.origin = outer;
            let Some(template) = template else { continue };
            made.push(template);
        }
        // When each body shows.
        let layouts: Vec<String> = made.iter().filter_map(|m| m.for_layout.clone()).collect();
        let is_typed: bool = made.iter().any(|m| m.for_type.is_some());
        if is_typed && !layouts.is_empty() {
            self.error_in(n.origin, "G9019", n.line, "templates for a layout (`for_layout=`) and templates for a type of row (`for_type=`) in one List — a row would need a body for each layout of each type; keep one of the two, and let a body's parts follow the other with `when`");
        }
        for m in &made {
            let body: Option<RowBody> = layouts.is_empty().then(|| RowBody { for_type: m.for_type.as_deref().map_or(NO_STR, |word| self.intern(word)), height: m.row_height.map_or(Epx::ZERO, |(height, _)| height) });
            let show = TemplateShow { shown_for: m.for_layout.clone(), hidden_for: if m.for_layout.is_none() { layouts.clone() } else { Vec::new() }, body, is_typed };
            if let Some(def) = self.widgets.get_mut(&m.widget) {
                def.template = Some(show);
            }
        }
        let mut out: AstNode = n.clone();
        out.children.retain(|c| !matches!(c, AstItem::Node(k) if k.type_word == "template"));
        let mut has_row_without_body: bool = false;
        let mut wrong: Vec<(u32, String)> = Vec::new();
        Self::give_rows_templates(&mut out.children, row_word, &made, &mut has_row_without_body, &mut wrong);
        for (line, message) in wrong {
            self.error("G9019", line, message);
        }
        let has_fallback: bool = made.iter().any(|m| m.for_layout.is_none());
        // The layout the List starts in must have a template, when a row
        // leans on one.
        let base: &str = n.children.iter().find_map(|c| match c {
            AstItem::Node(k) if k.type_word == "layout" => k.name.as_deref(),
            _ => None,
        }).unwrap_or("Column");
        if has_row_without_body && !made.is_empty() && !has_fallback && !layouts.iter().any(|l| l == base) {
            self.error_in(n.origin, "G9019", n.line, format!("this List's rows lie as `{base}`, and none of its templates is for it ({}) — write `template {row_word} for_layout={base} … {{ … }}`, or one with no `for_layout=`", layouts.iter().map(|l| format!("`for_layout={l}`")).collect::<Vec<_>>().join(", ")));
        }
        (out, layouts.clone(), TemplateCover { all: has_fallback || !has_row_without_body, layouts })
    }

    /// Reads one `template` line and makes its widget.
    ///
    /// Returns `None` for a line that was refused (its error is out).
    fn row_template(&mut self, t: &AstNode, row_word: &str, row_kind: Kind, place: usize, made: &[RowTemplate]) -> Option<RowTemplate> {
        if t.name.as_deref() != Some(row_word) {
            let shown: &str = t.name.as_deref().unwrap_or("");
            self.error_in(t.origin, "G9019", t.line, format!("`template {shown}` — a template names the kind of row it is the body of, and this List's rows are `{row_word}`s: `template {row_word} $title=\"\" {{ … }}`"));
            return None;
        }
        let mut for_layout: Option<String> = None;
        let mut for_type: Option<String> = None;
        let mut row_height: Option<(Epx, u32)> = None;
        for p in &t.props {
            match p.key.as_str() {
                "for_layout" => match p.value.as_ident().filter(|w| LAYOUT_WORDS.contains(w)) {
                    Some(word) => for_layout = Some(word.to_string()),
                    None => {
                        self.error_in(p.origin, "G9019", p.line, "`for_layout=` takes a word a `layout` block takes: Row, Column, Flow or Tiles");
                        return None;
                    }
                },
                "for_type" => match p.value.as_ident() {
                    Some(word) if row_kind != Kind::Tab => for_type = Some(word.to_string()),
                    Some(_) => {
                        self.error_in(p.origin, "G9019", p.line, "`for_type=` on a Tabs' template — a List's and a Tree's rows have types; a tab with another body writes it on its own `Tab` line");
                        return None;
                    }
                    None => {
                        self.error_in(p.origin, "G9019", p.line, format!("`for_type=` takes one word, the type of the rows this body is for: `template {row_word} for_type=folder`; a row says its type with `type=$item.type`"));
                        return None;
                    }
                },
                "row_height" if row_kind != Kind::Tab => {
                    let height: Option<Epx> = self.row_height_value(&p.value, p.line);
                    row_height = Some((height?, p.line));
                }
                _ => {
                    self.error_in(p.origin, "G9019", p.line, format!("`{}=` on a `template` line — the line names the row's kind, what rows it is for (`for_type=`, or `for_layout=`), how tall they are (`row_height=`) and its `$params`; a look goes on the node inside", p.key));
                    return None;
                }
            }
        }
        // The reader knows which rows a line is about before its
        // `$params`, which the parser keeps apart from the words.
        let rank = |key: &str| -> u8 { if key == "row_height" { 1 } else { 0 } };
        if t.props.windows(2).any(|pair| rank(&pair[0].key) > rank(&pair[1].key)) {
            self.error_in(t.origin, "G9019", t.line, "`for_type=` and `for_layout=` come first on a `template` line, then `row_height=`, then the `$params`");
        }
        if let Some(style) = t.styles.first() {
            self.error_in(t.origin, "G9019", t.line, format!("`.{style}` on a `template` line is worn by nothing — put it on the node inside"));
            return None;
        }
        if made.iter().any(|m| m.for_layout == for_layout && m.for_type == for_type) {
            match &for_layout {
                _ if let Some(word) = &for_type => self.error_in(t.origin, "G9019", t.line, format!("a second `template {row_word} for_type={word}` — one template a type")),
                Some(layout) => self.error_in(t.origin, "G9019", t.line, format!("a second `template {row_word} for_layout={layout}` — one template a layout")),
                None => self.error_in(t.origin, "G9019", t.line, format!("a second `template {row_word}` with no `for_layout=` — one template serves the rows the others leave; say which rows this one is for (`for_type=folder`), or which layout (`for_layout=Row`)")),
            }
            return None;
        }
        let (menus, children): (Vec<AstItem>, Vec<AstItem>) = t.children.iter().cloned().partition(|c| matches!(c, AstItem::Node(k) if self.is_menu_line(k)));
        let roots: usize = children.iter().filter(|c| matches!(c, AstItem::Node(k) if !matches!(k.type_word.as_str(), "when" | "transition" | "anim" | "style"))).count();
        if roots != 1 {
            self.error_in(t.origin, "G9019", t.line, format!("a `template` holds one node, the row's body, and this one holds {roots} — wrap the parts in a `Row` or a `Column`; `when` lines and the row's `Menu` go beside it"));
            return None;
        }
        // Such a line would do nothing: the row's looks are in its `when`
        // lines, and the body's own on the node inside.
        for (key, line) in t.children.iter().filter_map(|c| if let AstItem::Assign { key, dollar: false, line, .. } = c { Some((key, *line)) } else { None }) {
            self.error_in(t.origin, "G0022", line, format!("`{key} = …` is only legal inside a `when` block; a look of the row goes on the node inside its `template`"));
        }
        // A `$param` and a word of the row itself would be one word with
        // two meanings on the row's line.
        for p in &t.params {
            if PropKey::from_word(&p.key).is_some_and(|key| !matches!(key, PropKey::Other(_)) && legal(row_kind, key)) {
                self.error_in(p.origin, "G9019", p.line, format!("`${}` is named as a word a `{row_word}` takes itself — on a row's line `{}=` would mean two things; give the parameter a name of its own", p.key, p.key));
                return None;
            }
        }
        let widget: String = format!("template {row_word} {}:{}:{place}", self.origin, t.line);
        let host = AstProp { key: "for".to_string(), value: AstValue::Ident { word: row_word.to_string(), opacity: None, pos: None }, line: t.line, origin: t.origin };
        let declared = AstNode { type_word: "widget".to_string(), name: Some(widget.clone()), props: vec![host], params: t.params.clone(), children, line: t.line, origin: t.origin, ..AstNode::default() };
        self.template_host = Some(row_kind);
        self.widget(&declared);
        self.template_host = None;
        self.widgets.get_mut(&widget)?.menus = menus.into_iter().filter_map(|item| if let AstItem::Node(menu) = item { Some(menu) } else { None }).collect();
        Some(RowTemplate { widget, for_layout, for_type, row_height, params: t.params.iter().map(|p| p.key.clone()).collect() })
    }

    /// The height a `row_height=` of a List, a Tree or one of their
    /// templates says: a length above 0, as a number or a theme value.
    ///
    /// Needed as one number at build: which rows are in view is worked
    /// out from the heights with no row made.
    ///
    /// Returns `None` after the error when it says anything else.
    fn row_height_value(&mut self, value: &AstValue, line: u32) -> Option<Epx> {
        let compiled: Value = self.value(value, line, Some(PropKey::RowHeight)).for_key(PropKey::RowHeight);
        self.row_height_of(compiled, line)
    }

    /// `row_height_value` for a value the page holds already.
    fn row_height_of(&mut self, value: Value, line: u32) -> Option<Epx> {
        match crate::runtime::deref(&self.page, NO_STR, value) {
            Value::VLen(height) if height > Epx::ZERO => Some(height),
            Value::VNum(height) if height > 0.0 => Some(Epx(height)),
            _ => {
                self.error("G9022", line, "`row_height=` of a List's or a Tree's rows is one height above 0, in epx (`row_height=24`) — rows as tall as what they hold are what a List has with no `row_height=`");
                None
            }
        }
    }

    /// How tall the rows of `repeat` are by what the file writes:
    /// `row_height=` of its List or Tree (0 when not written), and whether
    /// every type of row has a height, so that the List makes rows only
    /// for the items in view. `bodies`: the rows' templates.
    ///
    /// Refuses heights that name no height for some type, and those on a
    /// List whose rows are not one above the other or have no keys.
    fn row_heights(&mut self, repeat: NodeId, template: NodeId, keyed: bool, bodies: &[(NodeId, RowBody)]) -> (Epx, bool) {
        let Some(holder) = crate::runtime::row_holder_above(&self.page, repeat).filter(|holder| self.page.nodes[*holder].kind.selects_rows()) else { return (Epx::ZERO, false) };
        let line: u32 = self.page.nodes[holder].line;
        let word: &str = self.page.nodes[holder].kind.word();
        let of_holder: Epx = match self.page.prop(holder, PropKey::RowHeight) {
            Some(value) => match self.row_height_of(value, line) {
                Some(height) => height,
                None => return (Epx::ZERO, false),
            },
            None => Epx::ZERO,
        };
        let has_height = |body: &RowBody| -> bool { body.height > Epx::ZERO || of_holder > Epx::ZERO };
        let is_every: bool = if bodies.is_empty() { of_holder > Epx::ZERO } else { bodies.iter().all(|(_, body)| has_height(body)) };
        let is_any: bool = of_holder > Epx::ZERO || bodies.iter().any(|(_, body)| body.height > Epx::ZERO);
        if !is_any {
            return (Epx::ZERO, false);
        }
        if !is_every {
            let without: Vec<String> = bodies.iter().filter(|(_, body)| !has_height(body)).map(|(_, body)| if body.for_type == NO_STR { "the template with no `for_type=`".to_string() } else { format!("`for_type={}`", self.page.str(body.for_type)) }).collect();
            self.error_at(holder.index(), "G9022", line, format!("some of this {word}'s templates write `row_height=` and some do not ({}) — a {word} knows the height of every row or of none: write it on those templates too, or once on the `{word}` line for every type with none of its own", without.join(", ")));
            return (of_holder, false);
        }
        if let Some(rows) = crate::layout::rows_box(&self.page, holder).filter(|rows| self.page.nodes[*rows].kind != Kind::Column) {
            let layout: &str = self.page.nodes[rows].kind.word();
            self.error_at(holder.index(), "G9022", line, format!("`row_height=` on a List with `layout {layout}` — it is for rows that lie one above the other: a List with no `layout` block, or with `layout Column`"));
            return (of_holder, false);
        }
        if !keyed {
            self.error_at(repeat.index(), "G9022", self.page.nodes[repeat].line, format!("the `repeat` of a {word} with `row_height=` needs `by` — the {word} makes rows only for the items in view, and a row is known by its item's key: `repeat rows by $item.id`"));
            return (of_holder, false);
        }
        self.check_row_height_is_the_types(template);
        self.warn_values_of_rows(word, template);
        // A Tree's rows written out in the file have the height of their
        // type as well.
        for row in self.page.children(holder).filter(|c| self.page.nodes[*c].kind == Kind::TreeItem).collect::<Vec<NodeId>>() {
            self.check_row_height_is_the_types(row);
            let body: Option<RowBody> = self.page.children(row).find_map(|c| self.row_bodies.iter().find(|(root, _)| *root == c).map(|(_, body)| *body));
            let height: Epx = body.map(|body| body.height).filter(|height| *height > Epx::ZERO).unwrap_or(of_holder);
            if height > Epx::ZERO {
                self.page.nodes[row].placement.height = Len::Exact(height);
            }
        }
        (of_holder, true)
    }

    /// Warns of a control in `template`, a row of a List with
    /// `row_height=`, whose value comes from no field of the item.
    ///
    /// Needed because a row out of view is given another item: what a
    /// person ticked, dragged or typed there is kept nowhere, and is gone
    /// as the row comes back.
    fn warn_values_of_rows(&mut self, holder: &str, template: NodeId) {
        let nodes: Vec<NodeId> = self.page.descendants(template).collect();
        for node in nodes {
            let kind: Kind = self.page.nodes[node].kind;
            let (keys, word): (&[PropKey], &str) = match kind {
                Kind::Check | Kind::Radio => (&[PropKey::SelectedProp], "selected"),
                Kind::Toggle => (&[PropKey::SelectedProp, PropKey::Value], "selected"),
                Kind::Slider => (&[PropKey::Value], "value"),
                Kind::Input => (&[PropKey::Text], "text"),
                _ => continue,
            };
            if keys.iter().any(|key| matches!(self.page.prop(node, *key), Some(Value::VItem(_)))) {
                continue;
            }
            let line: u32 = self.page.nodes[node].line;
            self.warning_at(node.index(), "G9022", line, format!("this {} is in a row of a {holder} with `row_height=`, and no field of the item gives it its value — a row scrolled out of view is used for another item, so what a person sets here is lost. Keep it in the item: `{word}=$item.…`, written anew when `on:change=` is heard", kind.word()));
        }
    }

    /// Refuses a height on the line of `row`, a row of a List that says
    /// how tall its rows are (`row_height=`).
    fn check_row_height_is_the_types(&mut self, row: NodeId) {
        let p: &Placement = &self.page.nodes[row].placement;
        if p.height != Len::Unset || p.min_height > Epx::ZERO || p.max_height.is_some() || p.max_height_fill {
            let line: u32 = self.page.nodes[row].line;
            self.error_at(row.index(), "G9022", line, "a height on a row of a List with `row_height=` — every row of one type is as tall as its type says: give this row a type of its own (`template … for_type=tall, row_height=44`)");
        }
    }

    /// Refuses a `type=` that picks nothing: a row with a body of its
    /// own, or a List with no `for_type=` template.
    fn check_row_types(&mut self) {
        for i in 0..self.page.nodes.len() {
            let row: NodeId = NodeId::from_index(i);
            if !self.page.nodes[row].kind.is_row() || self.page.prop(row, PropKey::RowType).is_none() {
                continue;
            }
            let is_typed: bool = self.page.children(row).any(|c| self.row_bodies.iter().any(|(root, body)| *root == c && body.for_type != NO_STR));
            if !is_typed {
                self.error_at(i, "G9019", self.page.nodes[row].line, "`type=` on a row picks the template for that type, and no template here is for one — write `template … for_type=folder { … }` in the List's body, or take the `type=` off");
            }
        }
    }

    /// Gives each row under `items` that writes no body its templates:
    /// the one its `type=` names when the file writes the type as a word,
    /// else every one; and moves the row's words a template declares onto
    /// the instances. Rows are looked for in a `layout` block and in a
    /// `repeat`, where a List's rows are. What is wrong with a row's
    /// type goes into `wrong` (its line, the message).
    fn give_rows_templates(items: &mut [AstItem], row_word: &str, made: &[RowTemplate], has_row_without_body: &mut bool, wrong: &mut Vec<(u32, String)>) {
        let is_typed: bool = made.iter().any(|m| m.for_type.is_some());
        let names = || made.iter().filter_map(|m| m.for_type.as_deref()).map(|word| format!("`{word}`")).collect::<Vec<_>>().join(", ");
        for item in items {
            let AstItem::Node(k) = item else { continue };
            // A `Pane`: its tab is the first node in it.
            if matches!(k.type_word.as_str(), "layout" | "repeat" | "Pane") {
                Self::give_rows_templates(&mut k.children, row_word, made, has_row_without_body, wrong);
                continue;
            }
            if k.type_word != row_word || row_has_body(k) {
                continue;
            }
            *has_row_without_body = true;
            let (given, mut own): (Vec<AstProp>, Vec<AstProp>) = std::mem::take(&mut k.props).into_iter().partition(|p| made.iter().any(|m| m.params.contains(&p.key)));
            // Which templates this row can show.
            let mut takes: Vec<&RowTemplate> = made.iter().collect();
            if is_typed {
                let fallback: Option<&RowTemplate> = made.iter().find(|m| m.for_type.is_none());
                match own.iter().position(|p| p.key == "type") {
                    None => {
                        takes = fallback.into_iter().collect();
                        if fallback.is_none() {
                            wrong.push((k.line, format!("a `{row_word}` with no `type=`, and every template is for one type ({}) — write `type=$item.type` on the row, or a `template {row_word}` with no `for_type=`", names())));
                        }
                    }
                    Some(at) => match &own[at].value {
                        AstValue::Ident { word, .. } => {
                            let found: Option<&RowTemplate> = made.iter().find(|m| m.for_type.as_ref() == Some(word)).or(fallback);
                            if found.is_none() {
                                wrong.push((own[at].line, format!("`type={word}`: no template is for that type ({}) — write `template {row_word} for_type={word}`, or one with no `for_type=` for every other type", names())));
                            }
                            takes = found.into_iter().collect();
                            own.remove(at);
                        }
                        AstValue::Ref { .. } => {}
                        _ => wrong.push((own[at].line, format!("`type=` takes a word (`type=folder`) or a field of the row's item (`type=$item.type`), the type one of the templates is for ({})", names()))),
                    },
                }
            }
            k.props = own;
            for m in takes {
                let props: Vec<AstProp> = given.iter().filter(|p| m.params.contains(&p.key)).cloned().collect();
                k.children.push(AstItem::Node(AstNode { type_word: m.widget.clone(), props, line: k.line, origin: k.origin, ..AstNode::default() }));
            }
        }
    }

    /// Takes the bare words of `when`, a block of a row's `template`,
    /// out of it and leaves them on `body` as a block for the row
    /// (`WhenTmp::to_row`). The words that name a node inside
    /// (`title.bold=true`) stay.
    ///
    /// Needed because the row is the box a reader means by `when
    /// selected background=$pick`: the template's body can be smaller (a
    /// `TreeItem`'s starts after its indent).
    ///
    /// Refuses bare words in a template for one layout: the row is the
    /// same box in every layout, so the look would show in each.
    fn lift_row_words(&mut self, body: &mut TmpNode, when: &mut WhenTmp, show: &TemplateShow) {
        if when.props.is_empty() {
            return;
        }
        let line: u32 = when.line;
        if show.shown_for.is_some() || !show.hidden_for.is_empty() {
            self.error("G9019", line, "a word with no name before it in a template's `when` is the ROW's, and the row is one box for every layout of this List — write the `when` on the row's own line for every layout, or name the node it changes for this layout alone (`when selected card.background = …`)");
            return;
        }
        let covers: bool = when.props.iter().any(|p| p.key == PropKey::Background) && body.props.iter().any(|p| p.key == PropKey::Background);
        if covers {
            self.warning("G9019", line, "`background=` here is the row's, and the template's node has a `background=` of its own that is drawn over it — name the node (`when selected card.background = …`), or take its own background off");
        }
        body.whens.push(WhenTmp { origin: when.origin, state: when.state, line, props: std::mem::take(&mut when.props), descendants: Vec::new(), host: false, styled: true, template: true, to_row: true });
    }

    /// Makes the root `t` of a template's body show by its List's layout:
    /// gone unless the List's state for its layout is on
    /// (`TemplateShow::shown_for`), or gone while one of the other
    /// templates' is (`hidden_for`). The List raises the state
    /// (`Runtime::follow_layouts`).
    fn show_template_by_layout(&mut self, t: &mut TmpNode, show: &TemplateShow, line: u32) {
        if show.shown_for.is_none() && show.hidden_for.is_empty() && !show.is_typed {
            return;
        }
        let writes_visibility = |props: &[Prop]| props.iter().any(|p| p.key == PropKey::Visibility);
        if writes_visibility(&t.props) || t.whens.iter().any(|w| writes_visibility(&w.props)) {
            self.error("G9019", line, "the node of a `template` takes no `visibility=` in a List with a template a layout or a type of row: the List shows the one a row asks for and hides the others — put `visibility=` on a node inside");
            return;
        }
        let word = |visibility: Visibility| Prop { key: PropKey::Visibility, value: Value::VWord(visibility as u8) };
        if let Some(layout) = &show.shown_for {
            t.props.push(word(Visibility::Gone));
            let state: StrId = self.intern(&layout_state_name(layout));
            t.whens.push(WhenTmp { origin: crate::ast::ORIGIN_UNSET, state: State::Custom(state), line, props: vec![word(Visibility::Visible)], descendants: Vec::new(), host: false, styled: true, template: false, to_row: false });
        }
        for layout in &show.hidden_for {
            let state: StrId = self.intern(&layout_state_name(layout));
            t.whens.push(WhenTmp { origin: crate::ast::ORIGIN_UNSET, state: State::Custom(state), line, props: vec![word(Visibility::Gone)], descendants: Vec::new(), host: false, styled: true, template: false, to_row: false });
        }
    }

    fn when(&mut self, w: &AstNode, kind: Kind) -> Option<WhenTmp> {
        let outer: u16 = self.enter_origin(w.origin);
        let tw: Option<WhenTmp> = self.when_inner(w, kind);
        self.origin = outer;
        tw
    }

    fn when_inner(&mut self, w: &AstNode, kind: Kind) -> Option<WhenTmp> {
        let state = self.state_word(w, false)?;
        let mut props = Vec::new();
        let mut descendants = Vec::new();
        let mut lines: Vec<AstProp> = w.props.clone();
        for item in &w.children {
            match item {
                AstItem::Assign { key, dollar: false, value, line } => lines.push(AstProp { key: key.clone(), value: value.clone(), line: *line, origin: w.origin }),
                AstItem::Assign { key, line, .. } => self.error("G0054", *line, format!("`${key}` — a when block sets properties, not theme values")),
                AstItem::Node(c) => self.error_in(c.origin, "G0054", c.line, format!("a when block sets properties, not `{}` nodes", c.type_word)),
            }
        }
        for p in &lines {
            if p.key == "seat" || p.key.ends_with(".seat") {
                // Same rule as the node line: re-parenting is view
                // geometry (GPAR73).
                self.error_in(p.origin, "G1016", p.line, "a seat move is a view-level `when` response — top level: `when <state> { node.seat = seatName }`");
                continue;
            }
            if p.key == "margin" || p.key.ends_with(".margin") {
                // GPAR94 (the addon's pose rule): a pose moves one edge
                // at a time; `margin=` re-declares all four.
                self.error_in(p.origin, "G1014", p.line, "a pose moves one edge at a time — write `margin_left=`/`margin_top=`/… (`margin=` re-declares all four edges)");
                continue;
            }
            if p.key.starts_with("slot.") {
                // A built-in's path lands on the node word its drawing
                // reads; anything else has no contract here (a control
                // instance's paths were rewritten before this runs).
                if builtin_slots(kind).is_some() {
                    if let Some((_, ap)) = self.slot_path(p, &SlotTarget::Builtin(kind, format!("{kind:?}")), true) && let Some(prop) = self.when_prop(&ap, kind) {
                        props.push(prop);
                    }
                } else {
                    self.error_in(p.origin, "G3002", p.line, format!("`{}`: slot paths restyle a widget's slots — nothing here declares slots", p.key));
                }
                continue;
            }
            if let Some((node_name, prop_name)) = split_target(&p.key) {
                let ap = AstProp { key: prop_name.to_string(), value: p.value.clone(), line: p.line, origin: p.origin };
                if let Some(prop) = self.when_prop_unchecked(&ap) {
                    descendants.push((node_name.to_string(), prop, prop_name.to_string(), p.line));
                }
            } else if let Some(prop) = self.when_prop(p, kind) {
                props.push(prop);
            }
        }
        // Placement answers the VIEW's conditions — `when <arrangement>`,
        // `when screen.*` (GP1's poses). An input or control state
        // styles LOOKS: a held box re-anchoring mid-press would fight
        // the finger (GPAR97, the addon's control-scope refusal).
        if matches!(state, State::Held | State::Hovered | State::Focused | State::FocusWithin | State::Selected | State::Opened | State::Leaf | State::Folded | State::MenuOpened | State::StateDisabled | State::Custom(_)) {
            for pr in &props {
                if pr.key.is_placement() {
                    self.error_in(w.origin, "G1014", w.line, format!("`{:?}` under `when {}` — placement answers the view's conditions (`when <arrangement>`, `when screen.*`); a state styles looks (background, opacity, translate…)", pr.key, state.word(&self.page)));
                    break;
                }
            }
        }
        Some(WhenTmp { origin: w.origin, state, line: w.line, props, descendants, host: false, styled: false, template: false, to_row: false })
    }

    // ----- placement ------------------------------------------------------

    /// Reports what stopped `Placement::write` from reading a placement
    /// word on a node's line, as that word's build error.
    fn placement_slip(&mut self, slip: PlacementSlip, key: PropKey, line: u32) {
        let key: &str = key.word();
        match slip {
            PlacementSlip::HostAxis => self.error("G0055", line, format!("`{key}=host` is gone — a pure layout needs no host axis (§7)")),
            PlacementSlip::SizeWord(id) => {
                let other: String = self.page.str(id).to_ascii_lowercase();
                self.error("G0056", line, format!("`{key}={other}`: want a number, `fill`, `hug`, `fill(n)`"));
            }
            PlacementSlip::SizeCall => self.error("G0056", line, format!("`{key}=…`: want `fill(n)` or `hug(n)`")),
            PlacementSlip::SizeRef => self.error("G0056", line, format!("`{key}=`: the `$value` it names is not a number")),
            PlacementSlip::SizeOther => self.error("G0056", line, format!("`{key}=`: want a number, `$value`, `fill` or `hug`")),
            PlacementSlip::NumberRef => self.error("G0058", line, format!("`{key}=` wants a number (epx) — the `$value` it names is not a number")),
            PlacementSlip::NumberOther => self.error("G0058", line, format!("`{key}=` wants a number (epx)")),
            PlacementSlip::Alignment => {
                let expected: &str = if key == "halign" { "left/center/right" } else { "top/center/bottom" };
                self.error("G0057", line, format!("`{key}=`: want {expected}"));
            }
        }
    }

    fn placement(&mut self, props: &[Prop], line: u32) -> Placement {
        let mut p = Placement::DEFAULT;
        for prop in props {
            if let Some(slip) = p.write(&self.page, *prop, NO_STR) {
                self.placement_slip(slip, prop.key, line);
            }
        }
        // `margin=N` shorthand under alignment: the touched edges only.
        if props.iter().any(|x| x.key == PropKey::Margin) {
            match p.halign {
                Align::Start => p.margin[2] = None,
                Align::End => p.margin[0] = None,
                Align::Center => {
                    p.margin[0] = None;
                    p.margin[2] = None;
                }
                // A word of `valign=` alone.
                Align::AlignUnset | Align::Baseline => {}
            }
            match p.valign {
                Align::Start | Align::Baseline => p.margin[3] = None,
                Align::End => p.margin[1] = None,
                Align::Center => {
                    p.margin[1] = None;
                    p.margin[3] = None;
                }
                Align::AlignUnset => {}
            }
        }
        // Contradictions the spec refuses at load. Each is written once
        // for a side and asked of both, so a check of the width always
        // has its twin for the height.
        for (word, align_word, side_word, len, align, floor, cap, near, far) in [
            ("width", "halign", "horizontal", p.width, p.halign, p.min_width, p.max_width, p.margin[0], p.margin[2]),
            ("height", "valign", "vertical", p.height, p.valign, p.min_height, p.max_height, p.margin[1], p.margin[3]),
        ] {
            if matches!(align, Align::Center | Align::Baseline) && matches!(len, Len::Fill(_)) && cap.is_none() {
                let side: &str = if align == Align::Center { "center" } else { "baseline" };
                self.error("G1011", line, format!("`{align_word}={side}` with `{word}=fill`: fill leaves nothing to position (use `hug`, or a `max_{word}` cap)"));
            }
            if let Some(max) = cap && floor > max {
                self.error("G1013", line, format!("`min_{word}` above `max_{word}`"));
            }
            if near.is_some() && far.is_some() && matches!(len, Len::Exact(_)) {
                self.error("G1006", line, format!("both {side_word} margins and an exact `{word}` over-constrain the axis"));
            }
        }
        p
    }

    /// A floor or a cap written beside an exact size for the same side,
    /// on ONE line: `width=100, min_width=200`, `44x44, max_width=40`.
    /// `props` and `args` are that line's words; `name` is the node's;
    /// `pane_side` the side a `Splitter` beside it sizes.
    ///
    /// Needed because the pair says one thing twice or two things that
    /// cannot both hold: an exact size is the size. The floor beside it
    /// says nothing or contradicts it, and the cap is never read.
    ///
    /// Three forms are left alone, because there the second word has a job:
    /// - the words come from different lines: a control whose template
    ///   says `min_size=48x48`, used as `Knob k 96x96`;
    /// - a `when` writes that side's size on the node: the floor and the
    ///   cap bound what the `when` asks for (`posed_sizes`);
    /// - the node is a pane beside a `Splitter`: they say how far a person
    ///   drags the bar.
    fn size_pair_guard(&mut self, props: &[AstProp], args: &[AstValue], name: Option<&str>, pane_side: Option<usize>) {
        // Per side: the exact size, the floor and the cap with their lines.
        let mut exact: [Option<f32>; 2] = [None; 2];
        let mut floor: [Option<(f32, u32)>; 2] = [None; 2];
        let mut cap: [Option<(Option<f32>, u32)>; 2] = [None; 2];
        let both = |v: &AstValue| -> [Option<f32>; 2] {
            match v {
                AstValue::Size { w, h } => [*w, *h],
                AstValue::Num { value, .. } => [Some(*value); 2],
                _ => [None; 2],
            }
        };
        for a in args {
            let sides = both(a);
            for side in 0..2 {
                exact[side] = sides[side].or(exact[side]);
            }
        }
        for p in props {
            let (side, word): (usize, &str) = match p.key.as_str() {
                "width" | "min_width" | "max_width" => (0, p.key.as_str()),
                "height" | "min_height" | "max_height" => (1, p.key.as_str()),
                "size" | "min_size" => {
                    let sides = both(&p.value);
                    for side in 0..2 {
                        if let Some(n) = sides[side] {
                            if p.key == "size" {
                                exact[side] = Some(n);
                            } else {
                                floor[side] = Some((n, p.line));
                            }
                        }
                    }
                    continue;
                }
                _ => continue,
            };
            if word.starts_with("min_") {
                floor[side] = p.value.as_num().map(|n| (n, p.line)).or(floor[side]);
            } else if word.starts_with("max_") {
                cap[side] = match &p.value {
                    AstValue::Num { value, .. } => Some((Some(*value), p.line)),
                    AstValue::Ident { word, .. } if word.eq_ignore_ascii_case("fill") => Some((None, p.line)),
                    _ => cap[side],
                };
            } else {
                exact[side] = p.value.as_num().or(exact[side]);
            }
        }
        for (side, word) in [(0usize, "width"), (1usize, "height")] {
            let Some(size) = exact[side] else { continue };
            if pane_side == Some(side) || name.is_some_and(|n| self.posed_sizes.contains(&(n.to_string(), side))) {
                continue;
            }
            if let Some((min, line)) = floor[side].filter(|(min, _)| *min > 0.0) {
                self.error("G1019", line, format!("`min_{word}={min}` beside `{word}={size}`: an exact {word} is the {word} — the floor says nothing or contradicts it; drop one of the two"));
            }
            match cap[side] {
                Some((Some(max), line)) => self.error("G1019", line, format!("`max_{word}={max}` beside `{word}={size}`: an exact {word} is the {word}, and the cap is never read — a box that takes the room it is given up to {max} is `{word}=fill, max_{word}={max}`")),
                Some((None, line)) => self.error("G1019", line, format!("`max_{word}=fill` beside `{word}={size}`: an exact {word} is the {word}, and the cap is never read — a box of {size} that gives way to a smaller parent is `{word}=fill, max_{word}={size}`")),
                None => {}
            }
        }
    }

    /// The box that places node `i`: its parent, looked past a `repeat`
    /// (its rows take the places of the box that holds the repeat). `None`
    /// for the root.
    fn placing_parent(&self, i: usize) -> Option<NodeId> {
        let mut parent: NodeId = self.page.nodes[i].parent;
        while parent != NO_NODE {
            if self.page.nodes[parent].kind != Kind::Repeat {
                return Some(parent);
            }
            parent = self.page.nodes[parent].parent;
        }
        None
    }

    /// The kind of the box that places node `i` (`placing_parent`).
    fn placing_parent_kind(&self, i: usize) -> Option<Kind> {
        self.placing_parent(i).map(|parent| self.page.nodes[parent].kind)
    }

    // ----- finish ---------------------------------------------------------

    fn finish(&mut self) {
        // The page's `accent` for the marks gogo draws itself (a Check's
        // box, a Radio's dot, a Toggle's pill), kept as those kinds'
        // default `color` and read back by the draw step.
        //
        // Needed because the draw step knows no word of the file: it asked
        // the built-in palette, and the marks kept the default blue under
        // `theme { accent = purple }`. Stored only when the page's theme
        // changes the word, so a page that does not pays nothing.
        let accent: Value = self.value(&AstValue::Ident { word: "accent".to_string(), opacity: None, pos: None }, 0, Some(PropKey::Color));
        if Some(accent) != crate::page::palette_color("accent").map(|color| Value::VAccent { light: color, dark: color, is_faded: false }) {
            // The mark of a tab that is dragged (`Runtime::drop_mark`) is
            // the `Tabs`' or the `Dock`'s, and the line around what a Menu is
            // open for is the `Menu`'s.
            let has = |kind: Kind| -> bool { self.page.nodes.iter().any(|node| node.kind == kind) };
            let marked: Vec<Kind> = [Kind::Check, Kind::Radio, Kind::Toggle].into_iter().chain([Kind::Tabs, Kind::Dock, Kind::Menu].into_iter().filter(|kind| has(*kind))).collect();
            for kind in marked {
                let first = self.page.props.len() as u32;
                self.page.props.push(Prop { key: PropKey::Color, value: accent });
                self.page.kind_defaults.push(KindDefault { kind, props: (first, 1), variant: NO_STR });
            }
        }
        // GP40 step 2: `for=` style states against their contract (the
        // wear-time twin for plain styles lives in the styles loop) —
        // run first so a bad style errors even when nothing wears it.
        for (sname, target, word, line, origin) in std::mem::take(&mut self.pending_style_states) {
            // The `when` is a line of the style's file.
            let outer: u16 = self.enter_origin(origin);
            let view_word = word.starts_with("screen.") || self.page.arrangements.iter().any(|a| self.page.str(*a) == word);
            let control_word = CONTROL_STATE_WORDS.contains(&word.as_str());
            match self.widgets.get(&target) {
                Some(def) => {
                    let declared = def.states.iter().any(|w| w == &word) || def.state_builtins.iter().any(|w| w == &word);
                    if (control_word || !view_word) && !declared {
                        let mut avail: Vec<String> = def.state_builtins.iter().chain(def.states.iter()).map(|w| format!("`{w}`")).collect();
                        if avail.is_empty() {
                            avail.push("none".to_string());
                        }
                        self.error("G0036", line, format!("'{word}' isn't available on `{target}` — its contract raises {} (style `{sname}`)", avail.join(", ")));
                    }
                }
                // A built-in raises the universal states natively.
                None => {
                    if !control_word && !view_word && !(matches!(word.as_str(), "opened" | "leaf") && target == "TreeItem") {
                        self.error("G0036", line, format!("'{word}' isn't available on `{target}` — a built-in raises `held`, `hovered`, `focused`, `focus_within`, `selected`, `disabled` (style `{sname}`)"));
                    }
                }
            }
            self.origin = outer;
        }
        // The D2 advisory (customization spec): a plain style whose
        // custom state lands on exactly ONE control type would read
        // better `for=` that type — two distinct types is deliberately
        // generic and the advisory stands down.
        let mut lands: Vec<(String, String, Vec<String>, u32)> = Vec::new();
        for (s, word, t, line) in std::mem::take(&mut self.d2_lands) {
            match lands.iter_mut().find(|(ls, lw, ..)| *ls == s && *lw == word) {
                Some((_, _, types, _)) => {
                    if !types.contains(&t) {
                        types.push(t);
                    }
                }
                None => lands.push((s, word, vec![t], line)),
            }
        }
        for (s, word, types, line) in lands {
            if let [t] = types.as_slice() {
                self.warning("G0036", line, format!("style `{s}`'s `when {word}` lands only on {t} — `for={t}` checks it at the declaration (customization spec D2)"));
            }
        }

        // Repeats: name -> node id; the non-`empty` child is the hidden
        // template the Runtime clones into row slots (GPAR108/capacity).
        // The template's `$item.<field>` sites are recorded here, once —
        // a reused slot re-binds through them with no marker left on it.
        for (name, binding, by, capacity, keyed) in std::mem::take(&mut self.pending_repeats) {
            if name == NO_STR {
                continue;
            }
            let Some(node) = self.page.nodes.iter().position(|n| n.name == name && n.kind == Kind::Repeat) else { continue };
            let node = NodeId::from_index(node);
            let template = self.page.children(node).find(|c| self.page.nodes[*c].kind != Kind::Empty);
            if let Some(template) = template {
                let first = self.page.bind_sites.len() as u32;
                let bodies: Vec<(NodeId, RowBody)> = self.page.children(template).filter_map(|c| self.row_bodies.iter().find(|(root, _)| *root == c).copied()).collect();
                let mut type_by: StrId = NO_STR;
                let sites: Vec<NodeId> = std::iter::once(template).chain(self.page.descendants(template)).collect();
                for ni in sites {
                    let (p0, pc) = self.page.nodes[ni].props;
                    // Which of the row's bodies the node is in.
                    let mut body: NodeId = ni;
                    while body != template && self.page.nodes[body].parent != template {
                        body = self.page.nodes[body].parent;
                    }
                    let of_type: u32 = bodies.iter().position(|(root, _)| *root == body).map_or(BindSite::ROW, |at| at as u32);
                    for k in 0..pc {
                        let prop: Prop = self.page.props[(p0 + k) as usize];
                        if let Value::VItem(f) = prop.value {
                            // The row's type is read by the runtime, which
                            // shows the body for it: no property shows it.
                            if prop.key == PropKey::RowType {
                                type_by = f;
                                continue;
                            }
                            self.page.bind_sites.push(BindSite { node_off: ni.index() as u32 - template.index() as u32, prop_off: k, field: f, of_type });
                        }
                    }
                }
                let count = self.page.bind_sites.len() as u32 - first;
                let types: (u32, u32) = (self.page.row_types.len() as u32, bodies.len() as u32);
                self.page.row_types.extend(bodies.iter().map(|(root, body)| crate::page::RowTypeInfo { name: body.for_type, body: root.index() as u32 - template.index() as u32, height: body.height }));
                let (row_height, is_windowed): (Epx, bool) = self.row_heights(node, template, keyed, &bodies);
                self.page.repeats.push(RepeatInfo { node, binding, by, template, capacity, keyed, sites: (first, count), types, type_by, row_height, is_windowed });
            }
        }
        self.check_row_types();
        self.list_menus();
        // `backdrop in=<box>`: the box's node, now that every node has
        // its place and the repeats their rows.
        if let Some((name, line, written)) = self.backdrop_in.take() {
            // A widget's part is named after its instance (`frame/inner`),
            // so the one node of that name is the page's own.
            let node: Option<NodeId> = self.page.node_ids().find(|node| self.page.nodes[*node].name != NO_STR && self.page.str(self.page.nodes[*node].name) == name);
            match (written, node) {
                (Some(false), Some(node)) => self.page.backdrop_in = Some(node),
                (Some(true), _) => self.error("G7025", line, format!("`backdrop in={name}`: `{name}` is in a `repeat`'s row, and every row is that box — name a box written outside the repeat")),
                _ => self.error("G7025", line, format!("`backdrop in={name}`: no box named `{name}` in this page's file — `in=` names a box written in the page's own root (a part of a widget is written in the widget's file)")),
            }
        }
        // The D103 input model: everything passive is transparent, always —
        // only `interactive=true` declares a surface, a wired handler alone
        // never does. So `on:pointer` on a node that never declared itself
        // interactive is a wire nothing can ever reach; error now, not a
        // control that silently ignores every finger. (Checked here so
        // style-carried props are already merged into the node's range.)
        // `on:hover` and `on:wheel` are the same kind of wire.
        for word in RAW_POINTER_EVENTS {
            // Looked up, not added: a page with no such wire keeps the
            // word out of its strings.
            let raw_event = self.page.intern_lookup(word);
            if raw_event == NO_STR {
                continue;
            }
            for i in 0..self.page.nodes.len() {
                let node = &self.page.nodes[i];
                let (hf, hn) = node.handlers;
                if !self.page.handlers[hf as usize..(hf + hn) as usize].iter().any(|h| h.event == raw_event) {
                    continue;
                }
                if self.page.prop(NodeId::from_index(i), PropKey::Interactive) != Some(Value::VBool(true)) {
                    let line = node.line;
                    self.error_at(i, "G0073", line, format!("`on:{word}` needs `interactive=true` on the same node — passive boxes are transparent to input, always; the wire alone claims nothing"));
                }
            }
        }
        // One pointer wire per node: `on:pointer=` says one finger at a
        // time, `on:pointer_multi=` says every finger. With both, a
        // second finger would be dropped by one line and taken by the
        // other.
        let one_finger: StrId = self.page.intern_lookup("pointer");
        let every_finger: StrId = self.page.intern_lookup("pointer_multi");
        if one_finger != NO_STR && every_finger != NO_STR {
            for i in 0..self.page.nodes.len() {
                let node = &self.page.nodes[i];
                let (first, count) = node.handlers;
                let wires = &self.page.handlers[first as usize..(first + count) as usize];
                if wires.iter().any(|h| h.event == one_finger) && wires.iter().any(|h| h.event == every_finger) {
                    let line: u32 = node.line;
                    self.error_at(i, "G0086", line, "`on:pointer=` and `on:pointer_multi=` on one node — write one of them: `on:pointer=` takes one finger at a time, `on:pointer_multi=` every finger that lands on the node".to_string());
                }
            }
        }
        // `mouse_buttons=` lets a mouse's other buttons into a box's
        // `on:pointer=` code. On a node with no such wire nothing hears
        // them, and the word would read as if it worked.
        for i in 0..self.page.nodes.len() {
            if self.page.prop(NodeId::from_index(i), PropKey::MouseButtons).is_none() {
                continue;
            }
            let node = &self.page.nodes[i];
            let (first, count) = node.handlers;
            let wires = &self.page.handlers[first as usize..(first + count) as usize];
            let has_pointer_wire: bool = wires.iter().any(|h| (one_finger != NO_STR && h.event == one_finger) || (every_finger != NO_STR && h.event == every_finger));
            if !has_pointer_wire {
                let line: u32 = node.line;
                self.error_at(i, "G0088", line, "`mouse_buttons=` with no `on:pointer=` on the node — the word lets a mouse's other buttons into a box's `on:pointer=` (or `on:pointer_multi=`) code; a control takes the primary button alone".to_string());
            }
        }
        // A touch margin grows the place a box takes a pointer. On a
        // box that takes none the word would do nothing, and read as if
        // it worked. A line that writes `interactive=` itself is let
        // through: a `when` may turn it on.
        for i in 0..self.page.nodes.len() {
            let id: NodeId = NodeId::from_index(i);
            let Some(written) = [PropKey::TouchMargin, PropKey::TouchMarginLeft, PropKey::TouchMarginTop, PropKey::TouchMarginRight, PropKey::TouchMarginBottom].into_iter().find(|key| self.page.prop(id, *key).is_some()) else { continue };
            let node = &self.page.nodes[i];
            let takes_input: bool = node.kind.is_press_surface() || node.kind.is_scroller() || matches!(node.kind, Kind::Slider | Kind::Input) || self.page.behaviors.iter().any(|behavior| behavior.root == id);
            if !takes_input && self.page.prop(id, PropKey::Interactive).is_none() {
                let line: u32 = node.line;
                self.error_at(i, "G0090", line, format!("`{}=` on a box that takes no input — a touch margin grows the place a box takes the mouse and a finger; write it on the control, or give this box `interactive=true`", written.word()));
            }
        }
        self.list_docks();
        self.list_text_templates();
        self.list_splitters();
        self.list_dividers();
        self.list_title_bar();
        // A Radio outside any `choice` has nothing to be exclusive with:
        // refused, as the addon does (Rust used to invent sibling
        // exclusivity and report through the parent, GPAR22).
        for i in 0..self.page.nodes.len() {
            let n = &self.page.nodes[i];
            if n.kind == Kind::Radio && n.choice == NO_CHOICE {
                let line = n.line;
                self.error_at(i, "G0069", line, "exclusivity needs a choice scope — Radio lives inside `choice { }` (`choice size value=medium { Radio small text=\"Small\"; … }`); an independent toggle is `Check`");
            }
        }
        // Anims: flat tracks with start times. A `play` step inlines
        // another anim's tracks, so a decl compiles ON DEMAND when a play
        // names it before its turn (forward references; the shared stack
        // breaks cycles).
        let decls = std::mem::take(&mut self.anim_decls);
        let mut anim_compiled: Vec<bool> = vec![false; decls.len()];
        let mut anim_stack: Vec<String> = Vec::new();
        for i in 0..decls.len() {
            self.compile_anim_decl(i, &decls, &mut anim_compiled, &mut anim_stack);
        }
        self.bind_self_anims();
        self.compile_page_transitions();
        self.check_unused_keys_names();
        // Top-level `when <arrangement> { node.prop = value }`.
        let deferred = std::mem::take(&mut self.deferred_whens);
        let mut seat_claims: Vec<(NodeId, StrId, State, u32)> = Vec::new();
        let mut screen_writes: Vec<(NodeId, PropKey, State, u32)> = Vec::new();
        for (state, items, block_line, default_pose, origin) in deferred {
            self.origin = origin;
            // A widget's default pose ranks under every page line: line 0
            // marks it for the order the whens are stored in, below.
            let line: u32 = if default_pose { 0 } else { block_line };
            for item in &items {
                let AstItem::Assign { key, dollar: false, value, line: l } = item else {
                    self.error("G0054", line, "a top-level `when` block holds `node.prop = value` lines");
                    continue;
                };
                if key.contains(".{") {
                    self.error("G0059", *l, format!("`{key}` — a `when` line sets one property (`node.prop = value`); the `node.{{a, b}}` group names properties for a `transition`"));
                    continue;
                }
                let Some((node_name, prop_name)) = split_target(key) else {
                    self.error("G0059", *l, format!("`{key}` — write `node.prop = value`"));
                    continue;
                };
                if prop_name == "margin" {
                    // GPAR94 (the addon's pose rule): per-edge only.
                    self.error("G1014", *l, "a pose moves one edge at a time — write `margin_left=`/`margin_top=`/… (`margin=` re-declares all four edges)");
                    continue;
                }
                let Some(id) = self.page.find(node_name).or_else(|| self.root_aliases.get(node_name).and_then(|t| self.page.find(t))) else {
                    self.error("G0060", *l, format!("`{key}`: no node named `{node_name}`"));
                    continue;
                };
                let kind = self.page.nodes[id].kind;
                let ap = AstProp { key: prop_name.to_string(), value: value.clone(), line: *l, origin: crate::ast::ORIGIN_UNSET };
                if let Some(prop) = self.when_prop(&ap, kind) {
                    screen_writes.push((id, prop.key, state, *l));
                    if prop.key == PropKey::SeatOf {
                        match self.seat_move_ok(id, &prop, *l) {
                            Some(vid) => seat_claims.push((id, vid, state, *l)),
                            None => continue,
                        }
                    }
                    // One entry per BLOCK (state + line), not per state: two
                    // `when open` blocks straddling a competing block must
                    // each keep their own line for the later-line tie-break.
                    match self.node_whens[id].iter_mut().find(|w| w.state == state && w.line == line) {
                        Some(w) => w.props.push(prop),
                        None => self.node_whens[id].push(WhenTmp { origin: self.origin, state, line, props: vec![prop], descendants: Vec::new(), host: false, styled: default_pose, template: false, to_row: false }),
                    }
                }
            }
        }
        self.origin = 0;
        self.check_played_pictures();
        // A `width=fill` wrap label under a content-sized chain wraps
        // at a sliver — the row's leftover for it is the label's own raw
        // minimum, about one word (G1004's leftover flavor, GPAR77):
        // bind the chain or cap it. USER SEES (before): a one-word-wide
        // caption column, silently.
        for i in 0..self.page.nodes.len() {
            let nd = self.page.nodes[i];
            if nd.kind != Kind::Label || !matches!(nd.placement.width, Len::Fill(_)) {
                continue;
            }
            if self.page.prop(NodeId::from_index(i), PropKey::Wrap) != Some(Value::VBool(true)) {
                continue;
            }
            let mut a = nd.parent;
            let mut sliver = false;
            while a != NO_NODE {
                let ap = self.page.nodes[a].placement;
                // A floor is a real width: the label wraps at it.
                if ap.min_width > Epx(0.0) {
                    break;
                }
                match ap.width {
                    Len::Exact(_) | Len::Fill(_) => break,
                    Len::Hug(_) => {
                        sliver = true;
                        break;
                    }
                    Len::Unset => {
                        if ap.max_width.is_some() || ap.max_width_fill {
                            break;
                        }
                        if ap.halign != Align::AlignUnset {
                            sliver = true;
                            break;
                        }
                        a = self.page.nodes[a].parent;
                    }
                }
            }
            if sliver {
                let name = if nd.name == NO_STR { "the label".to_string() } else { format!("`{}`", self.page.str(nd.name)) };
                self.warning_at(i, "G1004", nd.line, format!("`wrap=true` on {name} wraps at a sliver — it fills the leftover of its row, but the chain above sizes to content, so that leftover is the label's own raw minimum (about one word); bind the chain (`width=fill` down to the label) or cap it (`max_width=fill`)"));
            }
        }
        // One screen vocabulary per posed target (G3005, the shipped
        // fence): a class and an orientation hold at the SAME time on
        // every screen, so of two single-vocabulary writers the earlier
        // line NEVER wins — dead code, not a ranking; the composed pair
        // (`when screen.<orientation> screen.<class>`) says the
        // intersection.
        fn vocab(s: State) -> Option<bool> {
            match s {
                State::ScreenOrientation(_) => Some(true),
                State::ScreenClass(_) => Some(false),
                _ => None,
            }
        }
        let mut vocab_done: Vec<NodeId> = Vec::new();
        for i in 0..screen_writes.len() {
            for j in 0..i {
                let (na, ka, sa, la) = screen_writes[i];
                let (nb, kb, sb, _) = screen_writes[j];
                if na != nb || vocab_done.contains(&na) {
                    continue;
                }
                let (Some(va), Some(vb)) = (vocab(sa), vocab(sb)) else { continue };
                if va == vb {
                    continue;
                }
                let clash = ka == kb || (ka.is_placement() && kb.is_placement()) || (ka == PropKey::SeatOf && kb == PropKey::SeatOf);
                if clash {
                    vocab_done.push(na);
                    let nname = self.page.str(self.page.nodes[na].name).to_string();
                    self.error("G3005", la, format!("'{nname}' is posed from BOTH screen vocabularies — an orientation and a class can hold at the same time, so the earlier line would never win; pick one vocabulary, or say the intersection: `when screen.<orientation> screen.<class> {{ … }}`"));
                }
            }
        }
        // One occupant per seat and one writer per occupant, per
        // CONDITION (GPAR73). FLIP from the shipped cross-vocabulary
        // fence: an arrangement claim and a screen claim on one seat are
        // legal here — the flattened placement rule (E2: equal rank →
        // later line wins) settles them, and brush_options' previewAbove
        // seat depends on exactly that ranking.
        let home_id = self.page.intern_lookup("home");
        for i in 0..seat_claims.len() {
            for j in 0..i {
                let (oa, sa, ka, la) = seat_claims[i];
                let (ob, sb, kb, _) = seat_claims[j];
                if ka != kb {
                    continue;
                }
                if oa == ob {
                    let oname = self.page.str(self.page.nodes[oa].name).to_string();
                    self.error("G1016", la, format!("two `when` blocks both set '{oname}.seat' under conditions that can hold together"));
                } else if sa == sb && sa != home_id {
                    let sname = self.page.str(sa).to_string();
                    let bname = self.page.str(self.page.nodes[ob].name).to_string();
                    self.error("G1016", la, format!("seat '{sname}' already receives '{bname}' — one occupant per seat"));
                }
            }
        }
        // Descendant responses move to the named node, watching their owner.
        let mut whens = std::mem::take(&mut self.node_whens);
        let mut moved: Vec<(usize, usize, WhenTmp)> = Vec::new();
        for (owner, list) in whens.iter_mut().enumerate() {
            for w in list.iter_mut() {
                for (name, prop, word, line) in std::mem::take(&mut w.descendants) {
                    // Widget-body names carry their instance prefix (`inst/name`).
                    let named = |i: &usize| {
                        let full = if self.page.nodes[*i].name != NO_STR { self.page.str(self.page.nodes[*i].name) } else { "" };
                        full == name || full.rsplit('/').next() == Some(name.as_str()) || self.root_aliases.get(&format!("{full}/{name}")).map(String::as_str) == Some(full)
                    };
                    // Own subtree first; then anywhere — the shipped
                    // scope resolves targets through the named map, so a
                    // SIBLING shield is a legal target (GPAR83). The
                    // subtree is asked per node (`is_under`): the arena is
                    // children-first, so `owner+1..subtree_end` also holds
                    // LATER SIBLINGS and their bodies — a scan over that
                    // range gave every later widget instance the FIRST
                    // instance's `box`/`glyph` (the settings page's second
                    // checkbox lit the first one's mark, todo-bugs.md #7).
                    let owner_id: NodeId = NodeId::from_index(owner);
                    let target = (owner + 1..self.page.nodes.len()).find(|i| self.page.is_under(NodeId::from_index(*i), owner_id) && named(i))
                        // The node itself, named in a `when` that answers
                        // the control around it (`when selected
                        // card.opacity=0.5` beside `Row card` in a row's
                        // template). Asked before the rest of the page: each
                        // tab a file writes out has a box of that name, and
                        // a picked tab would light the box of another one.
                        .or_else(|| (w.host && named(&owner)).then_some(owner))
                        .or_else(|| (0..self.page.nodes.len()).find(|i| *i != owner && named(i)));
                    match target {
                        // The word check a node line gets, now that the
                        // target's kind is known. Needed so a misspelled
                        // response is a build error, not a silently dead
                        // line (docs/todo-gogo-parity.md GPAR82).
                        Some(t) if !self.check_prop_kind(&word, prop.key, self.page.nodes[t].kind, line, true) => {}
                        Some(t) => moved.push((t, owner, WhenTmp { origin: w.origin, state: w.state, line: w.line, props: vec![prop], descendants: Vec::new(), host: w.host, styled: w.styled, template: w.template, to_row: false })),
                        None => {
                            let line = self.page.nodes[owner].line;
                            self.error("G0060", line, format!("`when … {name}.…`: no node named `{name}`"));
                        }
                    }
                }
            }
        }
        let mut of: Vec<Vec<NodeId>> = whens.iter().map(|l| l.iter().map(|w| if w.host { HOST_PENDING } else { NO_NODE }).collect()).collect();
        for (target, owner, w) in moved {
            // The DECLARING node owns the response wherever the target
            // lives (GPAR83, the shipped scope rule): climb from IT to
            // the press surface whose state the `when` watches — a
            // sibling target no longer parks the response on the View.
            // A widget instance root stops the climb too: it holds its
            // own contract states (`when dragging slot.thumb.…` on a
            // Fader answers the FADER, not some surface above it).
            let is_watchable = |me: &Self, id: NodeId| {
                me.page.nodes[id].kind.is_press_surface()
                    // The bar of tabs of a Dock's group: `when selected` in
                    // `template TabBar`.
                    || (me.page.nodes[id].kind == Kind::Tabs && dock::is_made_name(Some(me.page.str(me.page.nodes[id].name))))
                    || (me.page.nodes[id].name != NO_STR && me.widget_scopes.contains(me.page.str(me.page.nodes[id].name)))
            };
            // An ad's box stops the climb for a state of its own
            // (`ad_loaded`): host raises it on the box.
            let is_declared_state: bool = matches!(w.state, State::Custom(_));
            let mut of_node = NodeId::from_index(owner);
            while of_node != NO_NODE && !is_watchable(self, of_node) && !(is_declared_state && self.page.nodes[of_node].kind == Kind::AdBanner) && self.page.nodes[of_node].parent != NO_NODE {
                of_node = self.page.nodes[of_node].parent;
            }
            let host = w.host;
            whens[target].push(w);
            of[target].push(if host { HOST_PENDING } else { of_node });
        }
        // A Toolbar's looks are its "…" list's too, in each of its `when`s.
        for (column, when, watches) in self.toolbar_whens_for_lists(&whens, &of) {
            whens[column.index()].push(when);
            of[column.index()].push(watches);
        }
        // GP40 step 4: a live stop write names a DECLARED stop — the
        // count is the `stops=` list's; `stop_3_color` on a two-stop
        // gradient would die silently in the draw fold.
        for (id, list) in whens.iter().enumerate() {
            if self.page.nodes[id].kind != Kind::Gradient {
                continue;
            }
            let count = self.page.prop(NodeId::from_index(id), PropKey::Stops).map_or(0, |v| self.page.list(v).len());
            for w in list {
                for pr in &w.props {
                    let n = match pr.key {
                        PropKey::StopColor(n) | PropKey::StopOffset(n) => n as usize,
                        _ => continue,
                    };
                    if n > count {
                        self.error_at(id, "G2005", w.line, format!("this gradient declares {count} stops — stop {n} names nothing"));
                    }
                }
            }
        }
        // `for=` widget responses watch the hosting control (the nearest
        // press surface above).
        for i in 0..of.len() {
            for j in 0..of[i].len() {
                if of[i][j] == HOST_PENDING {
                    let mut a = self.page.nodes[i].parent;
                    while a != NO_NODE && !self.page.nodes[a].kind.is_press_surface() {
                        a = self.page.nodes[a].parent;
                    }
                    of[i][j] = a;
                }
            }
        }
        // A `when` on one of a widget's own arrangements watches the
        // root of the instance it is written in: the nearest node above
        // it (or the node itself) whose widget declares that arrangement.
        for i in 0..of.len() {
            for j in 0..of[i].len() {
                let (State::WidgetArrangement(place) | State::WidgetArrangementScreen(place, _)) = whens[i][j].state else { continue };
                let mut at: NodeId = NodeId::from_index(i);
                while at != NO_NODE && !self.page.widget_arrangements_of(at).is_some_and(|c| place.index() >= c.first as usize && place.index() < (c.first + c.count) as usize) {
                    at = self.page.nodes[at].parent;
                }
                debug_assert!(at != NO_NODE, "a `when` on a widget's arrangement sits in no instance of that widget");
                of[i][j] = at;
            }
        }
        // An overlay `fill` axis under a hug parent that no non-overlay
        // child sizes: nothing determines the extent (the spec's overlay
        // law) — refused rather than laid out 0-wide.
        for i in 0..self.page.nodes.len() {
            let node = &self.page.nodes[i];
            if !matches!(self.page.prop(NodeId::from_index(i), PropKey::Overlay), Some(Value::VBool(true))) {
                continue;
            }
            let parent = node.parent;
            if parent == NO_NODE {
                continue;
            }
            let pp = &self.page.nodes[parent].placement;
            let siblings_size: [bool; 2] = {
                let mut any = [false, false];
                for s in self.page.children(parent) {
                    if s.index() == i || matches!(self.page.prop(s, PropKey::Overlay), Some(Value::VBool(true))) {
                        continue;
                    }
                    any = [true, true];
                }
                any
            };
            let np = &self.page.nodes[i].placement;
            let hug_w = matches!(pp.width, Len::Hug(_) | Len::Unset) && pp.min_width <= Epx(0.0);
            let hug_h = matches!(pp.height, Len::Hug(_) | Len::Unset) && pp.min_height <= Epx(0.0);
            if matches!(np.width, Len::Fill(_)) && hug_w && !siblings_size[0] || matches!(np.height, Len::Fill(_)) && hug_h && !siblings_size[1] {
                self.error_at(i, "G0078", self.page.nodes[i].line, "an overlay `fill` axis under a hug parent with no non-overlay child — nothing determines the size; give the parent a size or the overlay an exact one");
            }
        }
        // Two blocks on ONE condition writing one prop, authored in the
        // same place: the loser would silently vanish (last-wins), so
        // the pair is refused (GPAR94). A style's block under a node's
        // own is the normal per-state override and stays legal.
        for (i, list) in whens.iter().enumerate() {
            for a in 0..list.len() {
                for b in a + 1..list.len() {
                    let (wa, wb) = (&list[a], &list[b]);
                    if wa.state != wb.state || wa.styled || wb.styled || wa.host || wb.host || of[i][a] != of[i][b] || wa.line == wb.line {
                        continue;
                    }
                    if let Some(p) = wa.props.iter().find(|p| wb.props.iter().any(|q| q.key == p.key)) {
                        let places: (String, String) = (self.place(wa.origin, wa.line), self.place(wb.origin, wb.line));
                        self.error_in(wb.origin, "G0054", wb.line, format!("two `when {}` blocks both set `{:?}` (at {} and {}) — one writer per condition and property", wa.state.word(&self.page), p.key, places.0, places.1));
                    }
                }
            }
        }
        // Whens pool, contiguous per node, each node's in the order they
        // win: the runtime applies them as stored, the last one written
        // standing (`runtime::ladder_node`).
        //
        // Needed so the winner is decided once, here, by where a `when`
        // comes from, and not on every frame by line numbers: a style in
        // an included file has line numbers of its own, and its
        // `when held` beat the node's own whenever its number was larger.
        //
        // The order: by the state's rank (`State::priority`); within one
        // rank a widget's default pose first, then what styles carry in
        // the order the node wears them, then what a `for=` widget answers
        // for the control it is in, then the node's own lines, the later
        // line last. So a widget and the control it is in both show their
        // `when selected`; where both write one property, the control's
        // own line stands.
        for (i, list) in whens.into_iter().enumerate() {
            let first = self.page.whens.len() as u32;
            let mut order: Vec<usize> = (0..list.len()).collect();
            order.sort_by_key(|j| {
                let w: &WhenTmp = &list[*j];
                let origin: u8 = if w.template || (w.styled && w.line == 0) {
                    0
                } else if w.styled {
                    1
                } else if w.host {
                    2
                } else {
                    3
                };
                (w.state.priority(), origin, if origin >= 2 { w.line } else { 0 })
            });
            let mut list: Vec<Option<WhenTmp>> = list.into_iter().map(Some).collect();
            for j in order {
                let Some(w) = list[j].take() else { continue };
                if w.host {
                    self.host_answered.push((of[i][j], w.state));
                }
                let pf = self.page.props.len() as u32;
                self.page.props.extend(w.props);
                let pc = self.page.props.len() as u32 - pf;
                self.when_origins.push(self.origin_of(w.origin));
                self.page.whens.push(When { state: w.state, props: (pf, pc), of: of[i][j], line: w.line });
                // A copy of a `when` keeps its properties: its file is
                // found by where they start (`WordLines::when_file`).
                if self.options.keeps_word_lines && pc > 0 && w.origin != crate::ast::ORIGIN_UNSET {
                    self.word_lines.when_files.push((pf, w.origin));
                }
            }
            self.page.nodes[i].whens = (first, self.page.whens.len() as u32 - first);
        }
        // A margin on a child of a box that places its children (a
        // stack, Flow, Grid, Tiles, a List's rows): the box deals each
        // child its place, so the margin would be taken and move nothing.
        // Checked here, with the tree built, because a row's place is
        // dealt by the box that holds its `repeat`.
        for i in 0..self.page.nodes.len() {
            let node = &self.page.nodes[i];
            if node.kind == Kind::Gap || !node.placement.margin.iter().any(Option::is_some) {
                continue;
            }
            let parent: Option<Kind> = self.placing_parent_kind(i);
            if parent.is_some_and(places_its_children) {
                let (line, pname): (u32, &str) = (node.line, parent_name(parent));
                self.error_at(i, "G1014", line, format!("a {pname} places its children itself, so a margin on one moves nothing — space them with `spacing=` on the {pname} or a `gap` line, or give the {pname} `padding=`"));
            }
        }
        // A posed margin on a stack child (GPAR94, the addon's pose rule
        // = the node-line G1014): the parent seats its children — the
        // pose could never bind. The addon's OTHER pose refusals (a
        // margin against the declared alignment) are NOT ported: in Rust
        // a margin on an aligned or centered axis is load-bearing — it
        // feeds a hug parent's claim (D241/D242) and shifts a centered
        // box (GPAR38) — so those forms mean something here.
        for i in 0..self.page.nodes.len() {
            let (w0, wc) = self.page.nodes[i].whens;
            if wc == 0 {
                continue;
            }
            let in_stack = self.placing_parent_kind(i).is_some_and(places_its_children);
            if !in_stack {
                continue;
            }
            for wi in w0..w0 + wc {
                let w = self.page.whens[wi as usize];
                for pi in w.props.0..w.props.0 + w.props.1 {
                    if matches!(self.page.props[pi as usize].key, PropKey::MarginLeft | PropKey::MarginTop | PropKey::MarginRight | PropKey::MarginBottom) {
                        self.error_at(i, "G1014", w.line, "a posed margin on a stack child — the parent seats its children; space them with `spacing=`/`gap`");
                    }
                }
            }
        }
        self.check_baselines();
        self.warn_boxes_larger_than_their_room();
        // Unresolved `$refs` (not a theme value anywhere).
        let refs: Vec<(StrId, u32)> = self
            .page
            .nodes
            .iter()
            .flat_map(|n| {
                let line = n.line;
                self.page.props[n.props.0 as usize..(n.props.0 + n.props.1) as usize].iter().filter_map(move |p| if let Value::VRef { name, .. } = p.value { Some((name, line)) } else { None })
            })
            .collect();
        for (name, line) in refs {
            if !self.page.theme.iter().any(|t| t.name == name) {
                let word = self.page.str(name).to_string();
                let mut pool: Vec<String> = self.page.theme.iter().map(|t| self.page.str(t.name).to_string()).collect();
                for s in &self.scopes {
                    pool.extend(s.keys().cloned());
                }
                let hint = {
                    let h = suggest(word.as_str(), &pool);
                    if !h.is_empty() {
                        h
                    } else if pool.is_empty() {
                        "in scope: (nothing)".to_string()
                    } else {
                        format!("in scope: {}", pool.join(", "))
                    }
                };
                self.error("G6001", line, format!("`${word}` is not a theme value or widget parameter — {hint}"));
            }
        }
        // List structure (GP28's fence families, round 6 — the addon's
        // G9010/G9011/G9013/G9016 + the two advisory lints). The List is
        // the one control that owns selection: its body is statics plus
        // exactly ONE `repeat` whose row root is a `ListItem`, and its
        // zero-items view is ONE List-level `empty { }`.
        for i in 0..self.page.nodes.len() {
            let node = &self.page.nodes[i];
            let line = node.line;
            // `when opened` and `when leaf` answer a Tree's row, and no
            // other node is ever one.
            let (w0, wc) = node.whens;
            let watches_no_row: Option<(State, Kind)> = self.page.whens[w0 as usize..(w0 + wc) as usize].iter().filter(|w| matches!(w.state, State::Opened | State::Leaf)).map(|w| (w.state, self.page.nodes[if w.of == NO_NODE { NodeId::from_index(i) } else { w.of }].kind)).find(|(_, k)| *k != Kind::TreeItem);
            if let Some((state, watched)) = watches_no_row {
                let (word, is): (&str, &str) = if state == State::Leaf { ("leaf", "the row does not open") } else { ("opened", "the row is open") };
                self.error_at(i, "G9021", line, format!("`when {word}` answers a `TreeItem`: {is} — a {} never is; write it on the row's line, or in the row's `template` beside the node it changes (`when {word} arrow.opacity = 0.5`)", kind_name(watched)));
                continue;
            }
            let node = &self.page.nodes[i];
            if matches!(node.kind, Kind::ListItem | Kind::TreeItem) {
                let is_tree_row: bool = node.kind == Kind::TreeItem;
                let holder_kind: Kind = if is_tree_row { Kind::Tree } else { Kind::List };
                // A level a file writes out is a whole number from 0.
                let is_level_off: bool = is_tree_row && matches!(self.page.prop(NodeId::from_index(i), PropKey::Level), Some(Value::VNum(v)) if v < 0.0 || v.fract() != 0.0 || v > f32::from(u16::MAX));
                let parent = node.parent;
                // A Tree's row is also a line written out in its body.
                let is_written: bool = is_tree_row && parent != NO_NODE && self.page.nodes[parent].kind == Kind::Tree;
                if is_written && node.name == NO_STR {
                    self.error_at(i, "G9021", line, "a `TreeItem` line written out needs a name — its name is its key (the rows that are open are kept by it, and a handler carries it): `TreeItem fonts level=1, leaf=true`");
                }
                let ok = is_written || parent != NO_NODE && self.page.nodes[parent].kind == Kind::Repeat && {
                    let mut a = self.page.nodes[parent].parent;
                    let mut in_list = false;
                    while a != NO_NODE {
                        if self.page.nodes[a].kind == holder_kind {
                            in_list = true;
                            break;
                        }
                        if !matches!(self.page.nodes[a].kind, Kind::Row | Kind::Flow | Kind::Tiles | Kind::Column) {
                            break;
                        }
                        a = self.page.nodes[a].parent;
                    }
                    in_list
                };
                if is_level_off {
                    self.error_at(i, "G9021", line, "`level=` is a whole number from 0: how deep the row sits (0 is a row of the Tree itself, 1 a row inside one of those)");
                }
                if !ok && is_tree_row {
                    self.error_at(i, "G9013", line, "`TreeItem` is a Tree's row — it is written in the `Tree`'s own body, or at the root of the `repeat` there; anywhere else, a `Panel` is the box you want");
                } else if !ok {
                    self.error_at(i, "G9013", line, "`ListItem` is a List row's root — it belongs at the root of the `repeat` inside a `List`; anywhere else, a `Panel` is the box you want");
                }
                continue;
            }
            if node.kind == Kind::Tab && node.parent != NO_NODE && self.page.nodes[node.parent].kind == Kind::Pane {
                // A pane's, made by the build (`dock_lines`).
                continue;
            }
            if node.kind == Kind::Tab {
                // A Tab sits in its Tabs' `layout` block, or is the row
                // of the `repeat` there.
                let above = |from: NodeId| -> NodeId { if from == NO_NODE { NO_NODE } else { self.page.nodes[from].parent } };
                let holder: NodeId = if node.parent != NO_NODE && self.page.nodes[node.parent].kind == Kind::Repeat { above(node.parent) } else { node.parent };
                let ok: bool = holder != NO_NODE && matches!(self.page.nodes[holder].kind, Kind::Row | Kind::Column | Kind::Flow | Kind::Tiles) && above(holder) != NO_NODE && self.page.nodes[above(holder)].kind == Kind::Tabs;
                if !ok {
                    self.error_at(i, "G9020", line, "`Tab` is a tab of a `Tabs` — it is written in the Tabs' `layout` block, or as the row of the `repeat` there: `Tabs tabs { layout Row { Tab home … } }`; anywhere else, a `Button` or a `Panel` is the box you want");
                }
                continue;
            }
            if node.kind == Kind::Tabs && crate::dock::is_strip(&self.page, NodeId::from_index(i)) {
                continue;
            }
            if node.kind == Kind::Tabs {
                let tabs = NodeId::from_index(i);
                self.check_layout_writes(tabs);
                if let Some(rows) = crate::layout::rows_box(&self.page, tabs) {
                    for r in self.page.children(rows).filter(|c| self.page.nodes[*c].kind == Kind::Repeat).collect::<Vec<NodeId>>() {
                        let roots: Vec<NodeId> = self.page.children(r).filter(|c| self.page.nodes[*c].kind != Kind::Empty).collect();
                        if roots.len() != 1 || self.page.nodes[roots[0]].kind != Kind::Tab {
                            self.error_at(r.index(), "G9020", self.page.nodes[r].line, "the `repeat` of a Tabs makes tabs — its row is one `Tab` line: `repeat projects by $item.id { Tab open title=$item.name }`");
                        }
                        if self.page.children(r).any(|c| self.page.nodes[c].kind == Kind::Empty) {
                            self.error_at(r.index(), "G9020", self.page.nodes[r].line, "a Tabs has no `empty { }` — with no tab it shows nothing; say so beside it if the page needs to");
                        }
                        if !self.page.repeats.iter().any(|info| info.node == r && info.keyed) {
                            self.error_at(r.index(), "G9020", self.page.nodes[r].line, "the `repeat` of a Tabs needs `by` — a tab is known by its row's key (`Tab::Open(key)` in the page's handlers): `repeat projects by $item.id { Tab open title=$item.name }`");
                        }
                    }
                }
                self.refuse_tabs_place(tabs, "G9020");
                continue;
            }
            if !node.kind.selects_rows() {
                continue;
            }
            // A Tree is a List here: one `repeat`, one `empty { }`, one
            // root a row. Each message names the box it is about.
            let is_tree: bool = node.kind == Kind::Tree;
            let (word, row_word, row_kind): (&str, &str, Kind) = if is_tree { ("Tree", "TreeItem", Kind::TreeItem) } else { ("List", "ListItem", Kind::ListItem) };
            let list = NodeId::from_index(i);
            let mut empties = 0u32;
            let mut repeats: Vec<NodeId> = Vec::new();
            for c in self.page.children(list).collect::<Vec<NodeId>>() {
                match self.page.nodes[c].kind {
                    Kind::Empty => empties += 1,
                    Kind::Repeat => repeats.push(c),
                    Kind::Slot => self.error_at(c.index(), "G9013", self.page.nodes[c].line, format!("a {word} has no slots — its rows come from the `repeat`, its statics sit in the body")),
                    // the `layout` panel: rows one level down
                    Kind::Row | Kind::Flow | Kind::Tiles | Kind::Column if !is_tree => {
                        for g in self.page.children(c) {
                            if self.page.nodes[g].kind == Kind::Repeat {
                                repeats.push(g);
                            }
                        }
                    }
                    _ => {}
                }
            }
            // A Tree's rows may all be written out: it has no `repeat`
            // then, and no view for no items.
            let is_written_out: bool = is_tree && repeats.is_empty() && self.page.children(list).any(|c| self.page.nodes[c].kind == Kind::TreeItem);
            match empties {
                0 if is_written_out => {}
                0 => self.error_at(i, "G9016", line, format!("a {word} declares its zero-items view: one `empty {{ }}` in the {word} body (bare is fine — `empty {{ }}`)")),
                _ if is_written_out => self.error_at(i, "G9016", line, "a Tree with no `repeat` has no zero-items view — its rows are the `TreeItem` lines written out; take the `empty { }` out"),
                1 => {}
                _ => self.error_at(i, "G9016", line, format!("one `empty {{ }}` per {word} — the zero-items view is a single seat")),
            }
            match repeats.len() {
                0 if is_written_out => {}
                0 if is_tree => self.error_at(i, "G9010", line, "a Tree holds its rows: one `repeat`, or `TreeItem` lines written out in its body — neither here; statics alone are a `Column`'s job"),
                0 => self.error_at(i, "G9010", line, format!("a {word} holds exactly one `repeat` — none here; statics alone are a `Column`'s job")),
                1 => {}
                _ => self.error_at(i, "G9010", line, format!("a {word} holds exactly one `repeat` — its selection and rows are one roster")),
            }
            if is_tree {
                // A row is known by its key: the rows that are open are
                // kept by it, and a handler carries it.
                for r in &repeats {
                    if !self.page.repeats.iter().any(|info| info.node == *r && info.keyed) {
                        self.error_at(r.index(), "G9021", self.page.nodes[*r].line, "the `repeat` of a Tree needs `by` — a row is known by its key (the rows that are open are kept by it, and a handler carries it): `repeat rows by $item.path { TreeItem level=$item.level, leaf=$item.is_file }`");
                    }
                }
                // A Tree in a repeat's row: which rows are open would be
                // one set per row. (In a widget's body each instance is a
                // Tree of its own, with its own open rows.)
                let mut a: NodeId = self.page.nodes[list].parent;
                while a != NO_NODE {
                    if self.page.repeats.iter().any(|r| r.template == a) {
                        self.error_at(i, "G9021", line, "a `Tree` in a repeat's row is not built yet — write it outside the `repeat`");
                        break;
                    }
                    a = self.page.nodes[a].parent;
                }
            } else {
                self.check_layout_writes(list);
            }
            for r in &repeats {
                let mut roots = 0u32;
                let mut root: Option<NodeId> = None;
                for c in self.page.children(*r).collect::<Vec<NodeId>>() {
                    match self.page.nodes[c].kind {
                        Kind::Empty => self.error_at(c.index(), "G9016", self.page.nodes[c].line, format!("in a {word} the zero-items view lives at the {} level — move `empty {{ }}` beside the repeat, not inside it", word.to_uppercase())),
                        _ => {
                            roots += 1;
                            root = Some(c);
                        }
                    }
                }
                if roots > 1 {
                    self.error_at(r.index(), "G9011", self.page.nodes[*r].line, format!("a {word} row has ONE root — wrap the parts in a single `{row_word} {{ … }}`"));
                } else if let Some(root) = root {
                    if self.page.nodes[root].kind != row_kind {
                        self.error_at(root.index(), "G9011", self.page.nodes[root].line, format!("a {word} row's root is a `{row_word}` — the one tap-and-select surface per row; wrap this in one (`{row_word} {{ … }}`)"));
                    } else {
                        // G9014 (advisory): the List flips SELECTED on the
                        // ROW root — a `when selected` below it never fires.
                        let scan: Vec<NodeId> = std::iter::once(root).chain(self.page.descendants(root)).collect();
                        for d in scan {
                            let (w0, wc) = self.page.nodes[d].whens;
                            for w in &self.page.whens[w0 as usize..(w0 + wc) as usize] {
                                // A row's open side is `opened`. An
                                // arrangement of a near name, answered in
                                // a Tree's row, is likely that word
                                // written wrong: it builds, and follows
                                // the page's arrangement, not the row.
                                if is_tree && let State::Arrangement(a) = w.state && let Some(near) = self.page.arrangements.get(a.index()).map(|s| self.page.str(*s).to_string()).filter(|s| matches!(s.as_str(), "open" | "expanded")) {
                                    self.warning_at(d.index(), "G9021", self.page.nodes[d.index()].line, format!("`when {near}` in a Tree's row answers the page's arrangement `{near}`, not the row — a row that is open is `when opened`"));
                                    break;
                                }
                                if w.state != State::Selected {
                                    continue;
                                }
                                // A control's OWN selected (a Toggle in
                                // the row) and a block watching the row
                                // root both fire — only a passive box's
                                // dead condition warns.
                                let watched = if w.of == NO_NODE { d as NodeId } else { w.of };
                                if watched == root || self.page.nodes[watched].kind.is_press_surface() {
                                    continue;
                                }
                                self.warning_at(d.index(), "G9014", self.page.nodes[d.index()].line, format!("`when selected` below the row's root never fires — the {word} checks the {row_word}; style the root (or watch it: the row's own state)"));
                                break;
                            }
                        }
                    }
                }
            }
            // G9015 (advisory): a viewport List whose ancestors provably
            // hand it its minimum — near zero — before any sized box.
            let pl = &self.page.nodes[list].placement;
            // A List whose own line sizes it (a height, `hug`, a floor) is
            // not starved: a height is the fix the warning names.
            let sized: bool = matches!(pl.height, Len::Hug(_) | Len::Exact(_)) || pl.min_height > Epx(0.0);
            if !sized {
                let mut a = self.page.nodes[list].parent;
                while a != NO_NODE {
                    let an = &self.page.nodes[a];
                    if matches!(an.placement.height, Len::Exact(_)) || an.placement.min_height > Epx(0.0) {
                        break;
                    }
                    if an.kind == Kind::Scroll {
                        self.warning_at(i, "G9015", line, format!("a viewport {word} inside a Scroll gets its minimum — near zero — and starves; give the {word} a `height=` (or `height=hug` if the page should scroll as one)"));
                        break;
                    }
                    if an.kind.is_stack() && (an.placement.valign != Align::AlignUnset || matches!(an.placement.height, Len::Hug(_))) {
                        self.warning_at(i, "G9015", line, format!("an anchored or hug ancestor asks this {word} for its minimum — near zero — and starves it; write `height=` on the {word} (or `height=hug` for a content-sized menu)"));
                        break;
                    }
                    if an.parent == NO_NODE {
                        break;
                    }
                    a = an.parent;
                }
            }
        }
        // G9015 (advisory) for a Document, as for a viewport List: its
        // least size is its statics', so a Scroll or an anchored or hug
        // stack above it leaves its text no room. One that hugs its words
        // has their size, to its cap (G1018: the cap rides the hug, and a
        // hug with no cap would lay a long text out whole).
        for i in 0..self.page.nodes.len() {
            if self.page.nodes[i].kind != Kind::Document {
                continue;
            }
            let (line, own) = (self.page.nodes[i].line, self.page.nodes[i].placement);
            if matches!(own.height, Len::Hug(_)) {
                if own.max_height.is_none() {
                    self.error_at(i, "G1018", line, "a Document's `height=hug` needs `max_height=` — it grows with its words to the cap, then scrolls; with no cap a long text would be laid out whole, as on a Label");
                }
                continue;
            }
            if own.max_height.is_some() || own.max_height_fill {
                self.error_at(i, "G1018", line, "a Document's `max_height=` caps `height=hug` — write `height=hug` (the box grows with its words to the cap, then scrolls)");
            }
            if matches!(own.height, Len::Exact(_)) || own.min_height > Epx(0.0) {
                continue;
            }
            let mut a = self.page.nodes[i].parent;
            while a != NO_NODE {
                let an = &self.page.nodes[a];
                if matches!(an.placement.height, Len::Exact(_)) || an.placement.min_height > Epx(0.0) {
                    break;
                }
                if an.kind == Kind::Scroll {
                    self.warning_at(i, "G9015", line, "a Document inside a Scroll gets its least size — its statics' — and its text has no room; give the Document a `height=`, it scrolls by itself");
                    break;
                }
                if an.kind.is_stack() && (an.placement.valign != Align::AlignUnset || matches!(an.placement.height, Len::Hug(_))) {
                    self.warning_at(i, "G9015", line, "an anchored or hug ancestor asks this Document for its least size — its statics' — and its text has no room; write `height=` on the Document");
                    break;
                }
                if an.parent == NO_NODE {
                    break;
                }
                a = an.parent;
            }
        }
        // Default looks (D122): a BARE row shows selection, the press and
        // the keyboard cursor out of the box — the addon's resolver
        // injects `selected`, `focused` and `held` responses where the
        // author styled none (per-state: an author's `when selected`
        // replaces only the selected default). `select=off` rows carry
        // the focus and held defaults but never the selected one.
        for i in 0..self.page.nodes.len() {
            if !self.page.nodes[i].kind.is_row() {
                continue;
            }
            let mut off = false;
            let mut a = self.page.nodes[i].parent;
            while a != NO_NODE {
                if self.page.nodes[a].kind.holds_rows() {
                    off = self.page.prop(a, PropKey::Select).and_then(|v| v.word(&self.page, PropKey::Select)) == Some("off");
                    break;
                }
                a = self.page.nodes[a].parent;
            }
            let (w0, wc) = self.page.nodes[i].whens;
            // A state the row's `template` answers (`when selected
            // title.bold = true` beside its node) is the row's look for
            // it, as a `when` on the row's own line is.
            let row: NodeId = NodeId::from_index(i);
            let styled = |st: State| self.page.whens[w0 as usize..(w0 + wc) as usize].iter().any(|w| w.state == st) || self.host_answered.contains(&(row, st));
            let mut add: Vec<(State, Color_Straight_Srgb_4xU8_RGBA)> = Vec::new();
            // Priority comes from `State::priority` (focused < selected <
            // held), so the injection order carries no weight.
            if !styled(State::Focused) {
                add.push((State::Focused, LIST_FOCUS_FILL));
            }
            if !off && !styled(State::Selected) {
                add.push((State::Selected, LIST_SELECTED_FILL));
            }
            // A Tab has none: the mouse picks it as its button goes down, so it
            // looks picked at once, and a fill over that would dim it until the
            // button is let go.
            if self.page.nodes[i].kind != Kind::Tab && !styled(State::Held) {
                add.push((State::Held, LIST_HELD_FILL));
            }
            // A Tree's row under a row that is not open takes no room:
            // its Tree raises `Folded` on it, and this is the rule that
            // answers.
            let folds: bool = self.page.nodes[i].kind == Kind::TreeItem;
            if add.is_empty() && !folds {
                continue;
            }
            // Whens are one contiguous range per node: move the node's to
            // the table's end and append the injected ones.
            let n0 = self.page.whens.len() as u32;
            for wi in w0..w0 + wc {
                let w = self.page.whens[wi as usize];
                self.when_origins.push(self.when_origins[wi as usize]);
                self.page.whens.push(w);
            }
            let line = self.page.nodes[i].line;
            for (state, color) in add {
                let p0 = self.page.props.len() as u32;
                self.page.props.push(Prop { key: PropKey::Background, value: Value::VColor(color) });
                self.when_origins.push(self.node_origin(i));
                self.page.whens.push(When { state, props: (p0, 1), of: NO_NODE, line });
            }
            if folds {
                let p0 = self.page.props.len() as u32;
                self.page.props.push(Prop { key: PropKey::Visibility, value: crate::prop::PropValue::into_value(crate::prop::Visibility::Gone) });
                self.when_origins.push(self.node_origin(i));
                self.page.whens.push(When { state: State::Folded, props: (p0, 1), of: NO_NODE, line });
            }
            let count = self.page.whens.len() as u32 - n0;
            self.page.nodes[i].whens = (n0, count);
        }
        // D129: the Button family ships a default `when focused` ring —
        // the engine's always-on ring, re-owned so it shows only for
        // key-driven focus (GP26 step 2). Authoring `when focused` (node
        // or style) replaces it, the D122 per-state doctrine; `Input` is
        // untouched — its caret is the focus look.
        for i in 0..self.page.nodes.len() {
            if !matches!(self.page.nodes[i].kind, Kind::Button | Kind::WindowButton | Kind::Check | Kind::Toggle | Kind::Radio | Kind::DropDown) {
                continue;
            }
            let (w0, wc) = self.page.nodes[i].whens;
            if self.page.whens[w0 as usize..(w0 + wc) as usize].iter().any(|w| w.state == State::Focused) {
                continue;
            }
            let n0 = self.page.whens.len() as u32;
            for wi in w0..w0 + wc {
                let w = self.page.whens[wi as usize];
                self.when_origins.push(self.when_origins[wi as usize]);
                self.page.whens.push(w);
            }
            let p0 = self.page.props.len() as u32;
            self.page.props.push(Prop { key: PropKey::BorderColor, value: Value::VColor(BUTTON_FOCUS_RING) });
            self.page.props.push(Prop { key: PropKey::BorderThickness, value: Value::VLen(BUTTON_FOCUS_RING_EPX) });
            self.when_origins.push(self.node_origin(i));
            self.page.whens.push(When { state: State::Focused, props: (p0, 2), of: NO_NODE, line: self.page.nodes[i].line });
            self.page.nodes[i].whens = (n0, wc + 1);
        }
        // The built-in responses added just above went to the end of their
        // node's list: back into rank order. The sort is stable, so within
        // one rank the order decided at the pool stands.
        for i in 0..self.page.nodes.len() {
            let (w0, wc) = self.page.nodes[i].whens;
            self.page.whens[w0 as usize..(w0 + wc) as usize].sort_by_key(|w| w.state.priority());
        }
        // GP33: the automatic couplings' driver rows — the control roots
        // exist now, so the recorded paths resolve to arena ids.
        for (node, PendingDriver { root, driver }) in std::mem::take(&mut self.pending_drivers) {
            if let Some(root) = self.page.find(&root) {
                self.page.drivers.push(AutoDriver { node, root, ..driver });
            }
        }
        self.place_document_texts();
        self.place_sentences();
        self.check_boxes_for_code();
        self.place_style_formats();
        self.place_text_themes();
        for (node, key, root, step) in std::mem::take(&mut self.pending_follows) {
            if let Some(rid) = self.page.find(&root) {
                // A widget's root reading its own value has nothing to
                // follow (`widget K $value=0 { Slider value=$value }`:
                // the Slider IS the instance).
                if rid != node {
                    self.page.value_follows.push(ValueFollow { node, root: rid, key, step });
                }
            }
        }
        // GP52/GP53: the contracts' `behavior` rows — the instance roots
        // exist now; the behavior also needs the slots its spec reads
        // (`slot track` for the finger to map over, a toggle's `slot
        // thumb`). Found by the declared walk (`Page::descendants`), never
        // an index range: the arena is children-first, so a range past the
        // root holds later siblings too and a body missing its slot would
        // borrow a neighbor's.
        for pb in std::mem::take(&mut self.pending_behaviors) {
            let Some(rid) = self.page.find(&pb.path) else { continue };
            let mut slots = [NO_NODE; BEHAVIOR_SLOTS];
            let mut missing = false;
            for (i, want) in pb.spec.slots.iter().enumerate() {
                let found = self.page.descendants(rid).find(|n| self.page.nodes[*n].kind == Kind::Slot && self.page.str(self.page.nodes[*n].name).rsplit('/').next() == Some(*want));
                match found {
                    Some(n) => slots[i] = n,
                    None => {
                        self.error("G0082", pb.line, format!("`behavior {}` reads `slot {want}` — the widget's body declares none", pb.spec.name));
                        missing = true;
                    }
                }
            }
            if missing {
                continue;
            }
            // A switch that starts on is `selected` from its first frame.
            if pb.selected && pb.spec.payload == Payload::Bool && pb.rest >= (pb.min + pb.max) / 2.0 {
                self.page.nodes[rid].initial_states |= SELECTED;
            }
            self.page.behaviors.push(Behavior { root: rid, name: pb.name, slots, payload: pb.spec.payload, selected: pb.selected, min: pb.min, max: pb.max, step: pb.step, key_unit: pb.key_unit, rest: pb.rest });
        }
        self.prop_transitions();
        self.transition_scope_guard();
        self.one_writer_guard();
        self.reveal_channel_guard();
        // Last: a `when` in another node's block is on its Image by now.
        self.list_named_parts();
    }

    /// A `when` response or an anim lane may drive `reveal_x`/`reveal_y`
    /// only where the node DECLARES the channel (a static `reveal_*=` on
    /// its line) — the shipped rule: an undeclared reveal driven from a
    /// pose would conjure a disclosure the resting layout never shows.
    fn reveal_channel_guard(&mut self) {
        let declared = |page: &Page, node: NodeId, key: PropKey| {
            let n = &page.nodes[node];
            page.props[n.props.0 as usize..(n.props.0 + n.props.1) as usize].iter().any(|p| p.key == key)
        };
        let mut errs: Vec<(u32, String)> = Vec::new();
        for (i, n) in self.page.nodes.iter().enumerate() {
            for w in &self.page.whens[n.whens.0 as usize..(n.whens.0 + n.whens.1) as usize] {
                for p in &self.page.props[w.props.0 as usize..(w.props.0 + w.props.1) as usize] {
                    if matches!(p.key, PropKey::RevealX | PropKey::RevealY) && !declared(&self.page, NodeId::from_index(i), p.key) {
                        errs.push((n.line, format!("a `when` drives `{}` only where the node declares it — give the node a resting `{}=` first", p.key.word(), p.key.word())));
                    }
                }
            }
        }
        for t in &self.page.anims {
            let ch = self.page.str(t.channel);
            let key = match ch {
                "reveal_x" => PropKey::RevealX,
                "reveal_y" => PropKey::RevealY,
                _ => continue,
            };
            if !declared(&self.page, t.node, key) {
                errs.push((0, format!("an anim drives `{ch}` only where the node declares it — give the node a resting `{ch}=` first")));
            }
        }
        for (line, msg) in errs {
            self.error("G1017", line, msg);
        }
    }

    /// D63's one-writer guard (Godot G4003): a `when` in a scope holds a
    /// motion word or a look property (`background`) on a target while a
    /// `transition … anim=` in the SAME scope drives the same word on it —
    /// two writers would fight on
    /// every flip and the loser flickers, so the file is refused. Only the
    /// static pair is visible here; an anim a code `play()` starts over a
    /// standing `when` is ordered by the runtime instead (the anim is the
    /// top writer while it plays).
    fn one_writer_guard(&mut self) {
        let mut found: Vec<(u32, String)> = Vec::new();
        for t in &self.page.transitions {
            if t.anim == NO_STR {
                continue;
            }
            for lane in self.page.anims.iter().filter(|a| a.anim == t.anim) {
                // A motion word names its channels; any other lane names
                // one look property (`background`, `background.a`).
                let lane_word: &str = self.page.str(lane.channel);
                let channels: Option<&'static [Channel]> = Channel::parse(lane_word);
                let look_key: Option<PropKey> = if channels.is_none() { prop_lane(lane_word).map(|(key, _)| key) } else { None };
                if channels.is_none() && look_key.is_none() {
                    continue;
                }
                let target = &self.page.nodes[lane.node];
                for w in &self.page.whens[target.whens.0 as usize..(target.whens.0 + target.whens.1) as usize] {
                    let owner = if w.of == NO_NODE { lane.node } else { w.of };
                    // A control's arrangement flips on its root, as a
                    // state does: a rule of the page is no part of it.
                    let node_state = matches!(w.state, State::Held | State::Hovered | State::Focused | State::FocusWithin | State::Selected | State::Opened | State::Leaf | State::Folded | State::MenuOpened | State::StateDisabled | State::Custom(_)) || w.state.is_widget_arrangement();
                    let same_scope = if t.node == NO_NODE { !node_state } else { node_state && owner == t.node };
                    if !same_scope {
                        continue;
                    }
                    let holds = self.page.props[w.props.0 as usize..(w.props.0 + w.props.1) as usize].iter().any(|p| match &channels {
                        Some(channels) => Channel::of_key(p.key).iter().any(|c| channels.contains(c)),
                        None => Some(p.key) == look_key,
                    });
                    if holds {
                        // The channel's head word, the way the file spells
                        // the property ('scale', not 'scale.x').
                        let word = self.page.str(lane.channel).split('.').next().unwrap_or_default().to_string();
                        let tname = if target.name == NO_STR { format!("{:?}", target.kind) } else { self.page.str(target.name).to_string() };
                        // A per-wearer self-bound copy shows its author name.
                        let aname = self.page.str(t.anim).rsplit('/').next().unwrap_or_default().to_string();
                        let state = w.state.word(&self.page);
                        found.push((t.line, format!("'{word}' on {tname} is held by its `when {state}` AND driven by anim '{aname}' — two writers would fight on every flip; the loser flickers")));
                    }
                }
            }
        }
        for (line, msg) in found {
            self.error("G4003", line, msg);
        }
    }

    /// GP31's scope rules and the duplicate fence (the shipped
    /// _bake_view_transitions / _validate_control_transition): a view
    /// rule's endpoints are arrangements only — a control state's
    /// transitions live inside the style/node block; a node rule takes an
    /// arrangement change only as an exact pair; control states stack, so
    /// a node rule times one side at a time; and two rules covering one
    /// pair in one scope would pick silently — refused.
    /// The top-level property rules (`transition commandBar.{margin,
    /// opacity} duration=0.4, easing=expo_in_out`): one `PropTransition`
    /// per named property. Needed at finish because the rules name nodes.
    ///
    /// Refused: a target that isn't `node.prop`, a property that can't
    /// slide (`visibility` snaps — fade `opacity` instead), a missing
    /// `duration=`, and a second timing for one property: another
    /// property rule, or a timed state-change rule over a `when` that
    /// sets it (which one times the change would be a silent pick).
    fn prop_transitions(&mut self) {
        let rules = std::mem::take(&mut self.deferred_prop_transitions);
        for n in &rules {
            self.origin = n.origin;
            let mut duration: Option<f32> = None;
            let mut easing: StrId = NO_STR;
            for p in &n.props {
                match p.key.as_str() {
                    "duration" => duration = p.value.as_num(),
                    "easing" => easing = self.easing_spec(&n.props, p.line).unwrap_or(NO_STR),
                    other if EASING_PARAM_KEYS.contains(&other) => {}
                    "anim" => self.error_in(p.origin, "G3007", p.line, "a property transition times the change itself — `anim=` plays with a state change (`transition base -> edit anim=…`)"),
                    other => self.error_in(p.origin, "G3007", p.line, format!("a property transition takes duration= and easing= (+ its parameters) — not `{other}`")),
                }
            }
            let duration: f32 = match duration {
                Some(d) if d > 0.0 => d,
                _ => {
                    self.error_in(n.origin, "G3007", n.line, "a property transition needs `duration=` above 0 (seconds) — without one the change snaps anyway");
                    continue;
                }
            };
            for arg in &n.args {
                let Some(word) = arg.as_ident() else {
                    self.error_in(n.origin, "G3007", n.line, "a property transition names `node.prop` targets — `transition commandBar.opacity duration=0.4`");
                    continue;
                };
                let (node_name, props): (&str, Vec<&str>) = match word.split_once(".{") {
                    Some((node, group)) => (node, group.trim_end_matches('}').split(',').filter(|w| !w.is_empty()).collect()),
                    None => match word.split_once('.') {
                        Some((node, prop)) => (node, vec![prop]),
                        None => {
                            self.error_in(n.origin, "G3007", n.line, format!("`{word}` — a property transition names `node.prop` (`{word}.opacity`), and a state change is `transition A -> B`"));
                            continue;
                        }
                    },
                };
                let Some(id) = self.page.find(node_name).or_else(|| self.root_aliases.get(node_name).and_then(|t| self.page.find(t))) else {
                    self.error_in(n.origin, "G0060", n.line, format!("`{word}`: no node named `{node_name}`"));
                    continue;
                };
                let kind = self.page.nodes[id].kind;
                for prop in props {
                    let keys: Vec<PropKey> = match prop {
                        "margin" => vec![PropKey::MarginLeft, PropKey::MarginTop, PropKey::MarginRight, PropKey::MarginBottom],
                        "padding" => vec![PropKey::PaddingLeft, PropKey::PaddingTop, PropKey::PaddingRight, PropKey::PaddingBottom],
                        _ => match PropKey::from_word(prop) {
                            Some(PropKey::Visibility) => {
                                self.error_in(n.origin, "G3007", n.line, format!("`{node_name}.visibility` snaps — showing and hiding never slide; fade with `{node_name}.opacity`, or give the node `on:show`/`on:hide` anims"));
                                continue;
                            }
                            Some(PropKey::Other(_)) | None => {
                                self.error_in(n.origin, "G2001", n.line, unknown_property(prop, kind));
                                continue;
                            }
                            Some(key) if crate::runtime::animatable(key) => {
                                if !self.check_prop_kind(prop, key, kind, n.line, false) {
                                    continue;
                                }
                                vec![key]
                            }
                            _ => {
                                self.error_in(n.origin, "G3007", n.line, format!("`{node_name}.{prop}` doesn't slide — a transition moves colors, opacity, sizes, margins, paddings, corner_radius, border_thickness, font_size and the motion words"));
                                continue;
                            }
                        },
                    };
                    for key in keys {
                        if let Some(at) = self.page.prop_transitions.iter().position(|t| t.node == id && t.key == key) {
                            let first: String = self.place(self.prop_transition_origins[at], self.page.prop_transitions[at].line);
                            self.error_in(n.origin, "G3008", n.line, format!("`{node_name}.{}` is already timed by the transition at {first} — one rule per property", key.word()));
                            continue;
                        }
                        self.prop_transition_origins.push(self.origin_of(n.origin));
                        self.page.prop_transitions.push(PropTransition { node: id, key, duration, easing, line: n.line });
                    }
                }
            }
        }
        self.origin = 0;
        // A state-change rule times every property its flip's `when`
        // responses move; a property rule on one of them is a second
        // timing for the same change.
        let mut errs: Vec<(u16, u32, String)> = Vec::new();
        debug_assert_eq!((self.when_origins.len(), self.transition_origins.len(), self.prop_transition_origins.len()), (self.page.whens.len(), self.page.transitions.len(), self.page.prop_transitions.len()), "one file for each `when` and each transition of the page");
        for (at_rule, pt) in self.page.prop_transitions.iter().enumerate() {
            let node = &self.page.nodes[pt.node];
            let (w0, wc) = node.whens;
            for at_when in w0 as usize..(w0 + wc) as usize {
                let w = &self.page.whens[at_when];
                if !self.page.props[w.props.0 as usize..(w.props.0 + w.props.1) as usize].iter().any(|p| p.key == pt.key) {
                    continue;
                }
                let view_state = matches!(w.state, State::Arrangement(_) | State::ScreenOrientation(_) | State::ScreenClass(_));
                let owner = if w.of == NO_NODE { pt.node } else { w.of };
                let timer = self.page.transitions.iter().position(|t| {
                    t.duration > 0.0
                        && if view_state {
                            t.node == NO_NODE || (t.node == pt.node && t.from.is_some() && t.to.is_some())
                        } else {
                            t.node == owner || t.node == pt.node
                        }
                });
                if let Some(at_timer) = timer {
                    let t = &self.page.transitions[at_timer];
                    let name = self.page.str(node.name).to_string();
                    let ends = |e: Option<State>| e.map(|x| x.word(&self.page)).unwrap_or_else(|| "any".to_string());
                    let rule = if t.from.is_none() && t.to.is_none() { "transition".to_string() } else { format!("transition {} -> {}", ends(t.from), ends(t.to)) };
                    let (timer_at, when_at): (String, String) = (self.place(self.transition_origins[at_timer], t.line), self.place(self.when_origins[at_when], w.line));
                    errs.push((self.prop_transition_origins[at_rule], pt.line, format!("`{name}.{}` gets two timings: this transition, and `{rule}` (at {}) over `when {}` (at {}), which sets it — keep one: drop the property here, or move its value out of the `when`", pt.key.word(), timer_at, w.state.word(&self.page), when_at)));
                    break;
                }
            }
        }
        for (origin, line, msg) in errs {
            self.error_in(origin, "G3008", line, msg);
        }
    }

    fn transition_scope_guard(&mut self) {
        let is_state = |st: &State| matches!(st, State::Held | State::Hovered | State::Focused | State::FocusWithin | State::Selected | State::Opened | State::Leaf | State::Folded | State::MenuOpened | State::StateDisabled | State::Custom(_));
        // `base` (Arrangement(u32::MAX)) is exempt from the one-sided
        // fence: it doubles as the rest end of a built-in state flip
        // (GPAR9 — `transition base -> held` on a node is a decided Rust
        // form), so only a DECLARED arrangement flags one-sided.
        let is_arr = |st: &State| matches!(st, State::Arrangement(_));
        let is_named_arr = |st: &State| matches!(st, State::Arrangement(i) if *i != BASE);
        let mut errs: Vec<(u32, String)> = Vec::new();
        let mut seen: Vec<(NodeId, Option<State>, Option<State>)> = Vec::new();
        let is_screen = |st: &State| matches!(st, State::ScreenOrientation(_) | State::ScreenClass(_) | State::ArrangementScreen(..) | State::ScreenPair(..) | State::WidgetArrangementScreen(..));
        for t in &self.page.transitions {
            let live_node = t.node != NO_NODE && t.node.index() < self.page.nodes.len();
            // A screen flip lands at once: nothing looks a rule up for it,
            // so a rule that ends on a screen word would time nothing.
            if t.node == NO_NODE || live_node {
                for e in [t.from, t.to].into_iter().flatten() {
                    if is_screen(&e) {
                        errs.push((t.line, format!("`{}` cannot end a transition rule — a screen change lands at once; rules time arrangement and state changes", e.word(&self.page))));
                    }
                }
            }
            if t.node == NO_NODE {
                for e in [t.from, t.to].into_iter().flatten() {
                    if is_state(&e) {
                        errs.push((t.line, format!("'{}' is a state of a node — its transitions live inside the style/node block", e.word(&self.page))));
                    }
                }
            } else if live_node {
                match (t.from, t.to) {
                    // The endpoint-less rule is the scope's default feel.
                    (None, None) => {}
                    // A node's rule between two arrangements times that
                    // node's own move. The anim of an arrangement change
                    // is played from the view's rules only.
                    (Some(a), Some(b)) if is_arr(&a) && is_arr(&b) => {
                        if t.anim != NO_STR {
                            errs.push((t.line, format!("`anim=` on a node's arrangement rule never plays — write the rule at the top level (`transition {} -> {} anim=…`)", a.word(&self.page), b.word(&self.page))));
                        }
                    }
                    (Some(a), Some(b)) if is_state(&a) && is_state(&b) => {
                        errs.push((t.line, format!("states stack — time them one side at a time (`any -> {}` enters, `{}` -> any` leaves)", b.word(&self.page), a.word(&self.page))));
                    }
                    (a, b) => {
                        let one_arr = a.map(|x| is_named_arr(&x)).unwrap_or(false) != b.map(|x| is_named_arr(&x)).unwrap_or(false);
                        if one_arr {
                            errs.push((t.line, "a node times an arrangement change only as an exact pair — one-sided arrangement rules live at the top level".to_string()));
                        }
                    }
                }
            }
            if t.node == NO_NODE || live_node {
                let key = (t.node, t.from, t.to);
                if seen.contains(&key) {
                    let w = |e: Option<State>| e.map(|x| x.word(&self.page)).unwrap_or_else(|| "any".to_string());
                    errs.push((t.line, format!("two transitions cover {} -> {}", w(t.from), w(t.to))));
                } else {
                    seen.push(key);
                }
            }
        }
        for (line, msg) in errs {
            self.error("G0034", line, msg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn build(src: &str) -> Compiled {
        compile(src, &|_| None)
    }

    fn ok(src: &str) -> Page {
        let c = build(src);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        c.page
    }

    fn codes(src: &str) -> Vec<String> {
        build(src).diags.iter().map(|d| d.code.clone()).collect()
    }

    #[test]
    fn arena_is_preorder_with_contiguous_children() {
        let p = ok("View root {\n Column col spacing=8 {\n  Label a text=\"A\"\n  Row r { Label b text=\"B\"; Label c text=\"C\" }\n  Label d text=\"D\"\n }\n Rectangle bg color=red\n}\n");
        let names: Vec<&str> = p.nodes.iter().map(|n| p.str(n.name)).collect();
        assert_eq!(names, vec!["root", "col", "bg", "a", "r", "d", "b", "c"]);
        // gogo's hidden Check a Markdown task is cloned from waits beside
        // the page's nodes: built as node 8 under the root, in none of
        // its children.
        assert!(p.task_templates.is_empty());
        assert_eq!((p.task_tail.first, p.task_tail.templates.to_vec()), (8, vec![NodeId::new(8)]));
        assert_eq!((p.task_tail.nodes[0].kind, p.task_tail.nodes[0].parent), (Kind::Check, NodeId::new(0)));
        assert_eq!(p.nodes[0].subtree_end, SubtreeEnd::new(8), "the root's nodes end where the page's do");
        let col = p.find("col").unwrap();
        assert_eq!(p.nodes[col].children, (3, 3));
        let r = p.find("r").unwrap();
        assert_eq!(p.nodes[r].children, (6, 2));
        assert_eq!(p.nodes[r].parent, col);
        // The declared walk is pre-order over the nesting, not the arena:
        // `r`'s body comes before `d`, and `bg` (right after `col` in the
        // arena) is not under `col`.
        let names = |ids: Vec<NodeId>| -> Vec<&str> { ids.iter().map(|n| p.str(p.nodes[*n].name)).collect() };
        assert_eq!(names(p.descendants(col).collect()), vec!["a", "r", "b", "c", "d"]);
        assert_eq!(names(p.descendants(NodeId::new(0)).collect()), vec!["col", "a", "r", "b", "c", "d", "bg"]);
        assert_eq!(names(p.descendants(r).collect()), vec!["b", "c"]);
    }

    #[test]
    fn styles_theme_and_whens_merge_in_spec_order() {
        let p = ok("$accent = #E51400FF\ntheme dark { $accent = #FF6B4AFF }\ntheme { Button font_size=15 }\nstyle Item background=charcoal, min_height=36 { when selected background=$accent }\nView v {\n Button b .Item text=\"x\", background=#112233FF { when held background=alpha(white, 0.5) }\n}\n");
        let b = p.find("b").unwrap();
        // Node prop wins over style base on lookup (later in the range).
        assert_eq!(p.prop(b, PropKey::Background), Some(Value::VColor(Color_Straight_Srgb_4xU8_RGBA([0x11, 0x22, 0x33, 0xFF]))));
        assert_eq!(p.nodes[b].placement.min_height, Epx(36.0));
        let (first, count) = p.nodes[b].whens;
        let whens: Vec<State> = p.whens[first as usize..(first + count) as usize].iter().map(|w| w.state).collect();
        // Stored in the order they win, lowest rank first. The Focused is
        // the injected default focus ring (D129, GP26 step 2) — every
        // Button without an authored `when focused` carries it.
        assert_eq!(whens, vec![State::Focused, State::Selected, State::Held]);
        assert!(p.whens.iter().all(|w| w.of == NO_NODE));
        let held_props = &p.props[p.whens[1].props.0 as usize..];
        assert_eq!(held_props[0].value, Value::VColor(Color_Straight_Srgb_4xU8_RGBA([255, 255, 255, 128])));
        let accent = p.intern_lookup("accent");
        assert_eq!(p.theme_value(accent, p.intern_lookup("dark")), Some(Value::VColor(Color_Straight_Srgb_4xU8_RGBA([0xFF, 0x6B, 0x4A, 0xFF]))));
        assert_eq!(p.kind_default(Kind::Button, PropKey::FontSize, NO_STR), Some(Value::VLen(Epx(15.0))));
    }

    #[test]
    fn widgets_expand_with_params_and_instance_name() {
        let p = ok("widget LabeledSlider $label=\"\", $min=0, $max=100 {\n Column spacing=4 {\n  Label text=$label\n  Slider min=$min, max=$max\n }\n}\nView v {\n LabeledSlider size label=\"Size\", min=1, valign=top\n}\n");
        let names: Vec<&str> = p.nodes.iter().map(|n| p.str(n.name)).collect();
        assert_eq!(names, vec!["v", "size", "", ""]);
        assert_eq!(p.nodes[1].kind, Kind::Column);
        assert_eq!(p.nodes[1].placement.valign, Align::Start);
        let label = p.prop(NodeId::new(2), PropKey::Text).unwrap();
        assert!(matches!(label, Value::VText { text, .. } if p.str(text) == "Size"));
        assert_eq!(p.prop(NodeId::new(3), PropKey::Min), Some(Value::VNum(1.0)));
        assert_eq!(p.prop(NodeId::new(3), PropKey::Max), Some(Value::VNum(100.0)));
    }

    #[test]
    fn arrangements_handlers_and_transitions() {
        let p = ok("arrangement wide\ntransition base -> wide duration=0.2, easing=cubic_out\nwhen wide { bar.width = 300 }\nView v {\n Button bar width=200, on:activate=go(wide) { transition any -> held duration=0.1 }\n Button b text=\"Save\", on:activate=save\n}\n");
        let bar = p.find("bar").unwrap();
        let w = p.whens[p.nodes[bar].whens.0 as usize];
        assert_eq!(w.state, State::Arrangement(ArrangementId::new(0)));
        assert_eq!(p.props[w.props.0 as usize], Prop { key: PropKey::Width, value: Value::VLen(Epx(300.0)) });
        assert_eq!(p.handlers[0].action, Action::Go(ArrangementId::new(0)));
        let b = p.find("b").unwrap();
        let h = p.handlers[p.nodes[b].handlers.0 as usize];
        assert_eq!(p.str(h.event), "activate");
        assert!(matches!(h.action, Action::Named(id) if p.str(id) == "save"));
        assert_eq!(p.transitions.len(), 2);
        assert_eq!(p.transitions[0].node, NO_NODE);
        assert_eq!(p.transitions[0].to, Some(State::Arrangement(ArrangementId::new(0))));
        assert_eq!(p.transitions[1].node, bar);
    }

    /// G0071: every asset path writes the `res://` scheme — a bare
    /// `source=`, `font=` or theme-var path is refused naming the fix; a
    /// label's TEXT ending in ".png" is refused the same way (any such
    /// string reaches the embed tables). `source=""` (code-filled) passes.
    #[test]
    fn asset_paths_carry_the_res_scheme() {
        assert!(codes("View v { Image i source=\"assets/x.png\" }").contains(&"G0071".to_string()));
        assert!(codes("View v { Label l text=\"see x.png\" }").contains(&"G0071".to_string()));
        assert!(codes("theme { $f = \"fonts/a.ttf\" }\nView v { Label l text=\"hi\", font=$f }").contains(&"G0071".to_string()));
        assert!(!codes("View v { Image i source=\"res://assets/x.png\" }").contains(&"G0071".to_string()));
        assert!(!codes("View v { Image i source=\"\" }").contains(&"G0071".to_string()));
    }

    /// G0074: a written 1x1 anchor with a child that is not `overlay=true`
    /// warns — the clip rule would swallow the child (the gradient marks,
    /// user-caught 2026-08-30); satellites marked overlay pass.
    #[test]
    fn one_by_one_anchor_warns_about_non_overlay_children() {
        assert!(codes("View v { Layers a width=1, height=1 { Rectangle r 10x10, margin_top=20 } }").contains(&"G0074".to_string()));
        assert!(!codes("View v { Layers a width=1, height=1 { Rectangle r 10x10, margin_top=20, overlay=true } }").contains(&"G0074".to_string()));
        assert!(!codes("View v { Layers a width=100, height=100 { Rectangle r 10x10 } }").contains(&"G0074".to_string()));
    }

    #[test]
    fn removed_words() {
        assert!(codes("View v { Border b }").contains(&"G7011".to_string()));
        assert!(codes("View v { Panel p width=host }").contains(&"G0055".to_string()));
        assert!(codes("View v { Button b on:pressed=x }").contains(&"G0049".to_string()));
        // Kind-checked gesture events: the pointer/interpreted conflict is
        // unrepresentable, and a dead wire is an error, not silence.
        assert!(codes("View v { Button b on:pointer=x }").contains(&"G0072".to_string()));
        assert!(codes("View v { Layers l interactive=true, on:press=x }").contains(&"G0072".to_string()));
        assert!(codes("View v { Layers l on:pointer=x }").contains(&"G0073".to_string()), "pointer without interactive=true is a dead wire");
        assert!(codes("View v { Layers l on:hover=x }").contains(&"G0073".to_string()), "so is hover");
        assert!(codes("View v { Layers l on:wheel=x }").contains(&"G0073".to_string()), "and wheel");
        assert!(codes("View v { Layers l interactive=true, on:hover=x, on:wheel=y }").is_empty(), "a passive box that declares itself takes both");
        assert!(codes("View v { Button b on:hover=x }").contains(&"G0072".to_string()), "a control has its own answer to the mouse");
        assert!(codes("View v { Scroll s on:wheel=x { } }").contains(&"G0072".to_string()), "a Scroll moves by the wheel itself");
        assert!(!crate::diag::has_errors(&compile("View v { Layers l interactive=true, on:pointer=x }", &|_| None).diags));
        assert!(codes("Column c { Label a }").contains(&"G7003".to_string()));
        assert!(codes("View v { Label a text=\"x\"/k; Label b text=\"y\"/k }").contains(&"G8001".to_string()));
        assert!(codes("View v { Label a font_color=$nothing }").contains(&"G6001".to_string()));
        assert!(codes("View v { Column c { Label a margin_top=3 } }").contains(&"G1014".to_string()));
        assert!(!codes("View v { Label a when held color=red }").is_empty());
    }

    #[test]
    fn placement_words() {
        let p = ok("View v {\n Panel a halign=center, valign=bottom, margin=16, width=fill, max_width=380, height=hug\n Panel b 44x44, margin_left=-10\n Column c { gap 12; gap fill; gap fill(2) }\n}\n");
        let a = p.nodes[p.find("a").unwrap().index()].placement;
        assert_eq!(a.halign, Align::Center);
        assert_eq!(a.margin, [None, None, None, Some(Epx(16.0))]);
        assert_eq!(a.max_width, Some(Epx(380.0)));
        assert_eq!(a.height, Len::Hug(0.0));
        let b = p.nodes[p.find("b").unwrap().index()].placement;
        assert_eq!(b.width, Len::Exact(Epx(44.0)));
        assert_eq!(b.margin[0], Some(Epx(-10.0)));
        let c = p.find("c").unwrap();
        let gaps: Vec<(f32, bool)> = p.children(c).map(|i| (p.nodes[i].gap, p.nodes[i].gap_fill)).collect();
        assert_eq!(gaps, vec![(12.0, false), (1.0, true), (2.0, true)]);
    }
}

impl Page {
    /// A string id if the string is interned (tests, name lookups).
    pub fn intern_lookup(&self, s: &str) -> StrId {
        self.strings.iter().position(|x| x == s).map(StrId::from_index).unwrap_or(NO_STR)
    }
}

#[cfg(test)]
mod anim_tests {
    use super::*;

    #[test]
    fn descendant_when_and_anim_tracks() {
        let c = compile("style OkLook { when held face.background=red }\nanim appear duration_each=0.5, easing=cubic_out {\n a.translate.x from=-60, to=0\n and b.opacity from=0, to=1\n then group drop duration_each=0.25 { b.scale to=1.05, easing=back_out }\n then delay=0.2\n then a.opacity to=1, duration=0.1\n}\nView v {\n Button ok .OkLook { Panel face { Label a text=\"x\" } }\n Label b text=\"y\"\n}\n", &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let p = c.page;
        let face = p.find("face").unwrap();
        let ok = p.find("ok").unwrap();
        let w = p.whens[p.nodes[face].whens.0 as usize];
        assert_eq!((w.state, w.of), (State::Held, ok));
        // A track's node, channel, from, to, start and duration.
        type Track<'a> = (&'a str, &'a str, Option<f32>, f32, f32, f32);
        let tracks: Vec<Track<'_>> = p.anims.iter().map(|t| (p.str(p.nodes[t.node].name), p.str(t.channel), t.from.and_then(Value::as_num), t.to.as_num().unwrap_or(f32::NAN), t.start, t.duration)).collect();
        assert_eq!(tracks[0], ("a", "translate.x", Some(-60.0), 0.0, 0.0, 0.5));
        assert_eq!(tracks[1], ("b", "opacity", Some(0.0), 1.0, 0.0, 0.5));
        assert_eq!(tracks[2], ("b", "scale", None, 1.05, 0.5, 0.25));
        assert_eq!(tracks[3], ("a", "opacity", None, 1.0, 0.95, 0.1));
        assert_eq!(p.str(p.anims[2].easing), "back_out");
        assert_eq!(p.str(p.anims[0].easing), "cubic_out");
    }

    /// `easing=bezier(…)` is one word with its four numbers in it, on
    /// an anim's header and on a line; what is no curve is refused.
    #[test]
    fn a_bezier_is_an_easing_with_its_numbers_inside() {
        let c = compile("anim slide duration_each=0.5, easing=bezier(0.42, 0, 1, 1) {\n a.translate.x from=-60, to=0\n then a.opacity from=0, to=1, duration=0.2, easing=bezier(0.3, 1.6, 0.6, 1)\n}\nView page {\n Panel a 10x10\n}\n", &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        assert_eq!([c.page.str(c.page.anims[0].easing), c.page.str(c.page.anims[1].easing)], ["bezier(0.42,0,1,1)", "bezier(0.3,1.6,0.6,1)"]);
        for refused in ["easing=bezier", "easing=bezier(0.42, 0, 1)", "easing=bezier(1.5, 0, 1, 1)", "easing=bezier(0.42, 0, 1, 1), amplitude=2"] {
            let c = compile(&format!("anim slide {{\n a.translate.x from=-60, to=0, duration=0.2, {refused}\n}}\nView page {{\n Panel a 10x10\n}}\n"), &|_| None);
            assert!(c.diags.iter().any(|d| d.code == "G0065"), "`{refused}`: {:#?}", c.diags);
        }
    }

    /// Every widget instance's descendant `when` lands on ITS OWN body
    /// node (todo-bugs.md #7, 2026-09-06): two instances of one widget,
    /// the second's `when selected glyph.opacity` must host on the
    /// second's glyph, watching the second — never the first's.
    #[test]
    fn each_widget_instance_hosts_its_own_descendant_whens() {
        let c = compile("widget Tick {\n Check width=100, height=20 {\n  Panel box width=20, height=20 { Rectangle glyph width=12, height=12, opacity=0 }\n  when held box.opacity=0.5\n  when selected glyph.opacity=1\n }\n}\nView v {\n Tick a\n Tick b\n}\n", &|_| None);
        assert!(!crate::diag::has_errors(&c.diags), "{:#?}", c.diags);
        let p = c.page;
        for inst in ["a", "b"] {
            let root = p.find(inst).unwrap();
            let glyph = p.find(&format!("{inst}/glyph")).unwrap();
            let boxn = p.find(&format!("{inst}/box")).unwrap();
            let (g0, g_count) = p.nodes[glyph].whens;
            let (b0, b_count) = p.nodes[boxn].whens;
            assert_eq!(g_count, 1, "{inst}/glyph hosts exactly its own `when selected`");
            assert_eq!(b_count, 1, "{inst}/box hosts exactly its own `when held`");
            assert_eq!((p.whens[g0 as usize].state, p.whens[g0 as usize].of), (State::Selected, root), "{inst}: the glyph's rule watches ITS instance");
            assert_eq!((p.whens[b0 as usize].state, p.whens[b0 as usize].of), (State::Held, root));
        }
    }
}
