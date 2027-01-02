//! Diagnostics, each with a stable G-code. At build
//! time they fail `cargo build`; at hot reload the overlay shows them;
//! both, and every tool, in one shape (`Diagnostic::to_text`):
//! `main.gogo:23: error G2028: <message>`.

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Diagnostic {
    pub severity: Severity,
    pub code: String,
    pub line: u32,
    pub message: String,
    /// The `uses` file `line` is in, as the path the loader was asked
    /// for (`Compiled::uses`); empty = the file that was compiled.
    ///
    /// Needed because a page's compile reads its `uses` files too: a
    /// line number alone sent the reader to that line of the page, for
    /// an error in a widget's or a theme's file.
    pub file: String,
}

impl Diagnostic {
    pub fn error(code: &str, line: u32, message: impl Into<String>) -> Diagnostic {
        Diagnostic { severity: Severity::Error, code: code.to_string(), line, message: message.into(), file: String::new() }
    }

    pub fn warning(code: &str, line: u32, message: impl Into<String>) -> Diagnostic {
        Diagnostic { severity: Severity::Warning, code: code.to_string(), line, message: message.into(), file: String::new() }
    }

    /// This diagnostic, for a line of the `uses` file `file`.
    pub fn in_file(mut self, file: &str) -> Diagnostic {
        self.file = file.to_string();
        self
    }

    /// This diagnostic as one line that a person and a tool both read,
    /// its place first: `main.gogo:23: error G2028: <message>`.
    /// `page_file` names the file that was compiled, for a line of its
    /// own (`file` empty); one with no line names the file alone
    /// (`main.gogo: error …`).
    ///
    /// Needed so every place that shows a diagnostic shows it one way, in
    /// the shape compilers print and editors turn into links. There is no
    /// `Display`: a diagnostic of the page does not know the page's name.
    pub fn to_text(&self, page_file: &str) -> String {
        let file: &str = if self.file.is_empty() { page_file } else { &self.file };
        let severity: &str = match self.severity {
            Severity::Error => "error",
            Severity::Warning => "warning",
        };
        match self.line {
            0 => format!("{file}: {severity} {}: {}", self.code, self.message),
            line => format!("{file}:{line}: {severity} {}: {}", self.code, self.message),
        }
    }
}

pub fn has_errors(diags: &[Diagnostic]) -> bool {
    diags.iter().any(|d| d.severity == Severity::Error)
}

/// Every G-code this crate emits → a one-line meaning. Needed because a
/// code is a published search key ("never renumbered, never reused"):
/// without one table, sites drift onto one number and a published code
/// silently changes meaning — the GPAR61 mess this closed (13 published
/// codes carried other meanings here). Bands follow the addon registry
/// (gogo_diagnostics.gd): G0xxx lex/parse · G1xxx placement · G2xxx
/// props/values · G3xxx styles/when/transition · G4xxx anims · G5xxx
/// widgets/uses · G6xxx theme/$refs · G7xxx view root · G8xxx
/// translations · G9xxx repeat. `godot_controls.rs`
/// `diag_source_and_registry_match_both_ways` holds source and table
/// together, both ways.
pub const REGISTRY: &[(&str, &str)] = &[
    ("G0001", "unexpected character"),
    ("G0002", "unclosed block — a `{` without its `}`"),
    ("G0003", "unterminated string"),
    ("G0004", "unknown escape"),
    ("G0005", "one hex color form — `#RRGGBB` or `#RRGGBBAA`"),
    ("G0006", "`$` must be followed by a name"),
    ("G0007", "a color's alpha is `alpha(<color>, <0..1>)`"),
    ("G0008", "`@pos` is 0..1"),
    ("G0009", "bad number"),
    ("G0011", "unexpected `}`"),
    ("G0012", "`$name` needs `= value` here"),
    ("G0013", "expected a node type or `$value`"),
    ("G0014", "expected end of line"),
    ("G0015", "a comma before `{`"),
    ("G0016", "`->` needs a state name"),
    ("G0017", "missing `,` between names"),
    ("G0018", "duplicate parameter / property"),
    ("G0019", "missing `)`"),
    ("G0020", "missing `]`"),
    ("G0021", "expected a value"),
    ("G0022", "`key = …` is only legal inside a `when` block"),
    ("G0023", "`uses` path / translation-key-on-a-path rules"),
    ("G0024", "`uses` file not found"),
    ("G0025", "`style` needs a name"),
    ("G0026", "a style block holds `when` and `transition` lines"),
    ("G0027", "`widget` needs a name"),
    ("G0028", "a widget body has one root"),
    ("G0029", "`anim` needs a name"),
    ("G0030", "anim defined twice"),
    ("G0031", "`arrangement` needs a name"),
    ("G0032", "reserved arrangement name"),
    ("G0033", "arrangement declared twice"),
    ("G0034", "a transition rule is `A -> B`; a control's default feel takes no endpoints"),
    ("G0035", "misspelled word, with the spelling"),
    ("G0036", "unknown screen word / state"),
    ("G0037", "`when` needs a state"),
    ("G0038", "retired spellings — composed `when` limit, `px`, `%`"),
    ("G0039", "`/` and `@` suffixes are for colors and strings"),
    ("G0040", "`@pos` / a list where none belongs"),
    ("G0041", "retired placement words"),
    ("G0044", "node name used twice"),
    ("G0045", "`gap` takes one size word"),
    ("G0046", "a reserved word cannot name a node"),
    ("G0047", "`gap` lives in a Column/Row"),
    ("G0048", "`gap` needs a size"),
    ("G0049", "an engine's event name — the events are gogo's"),
    ("G0050", "`toggle(base)` — use `go(base)`"),
    ("G0051", "unknown arrangement in an action"),
    ("G0052", "not an action"),
    ("G0054", "a `when` block sets properties — not a theme value, and not a state (`selected=`, a Toggle's `value=`)"),
    ("G0055", "`=host` is gone"),
    ("G0056", "a size is a number, `fill`, `hug`, `fill(n)`"),
    ("G0057", "cross-axis alignment word"),
    ("G0058", "a number key given a non-number"),
    ("G0059", "a top-level `when` writes `node.prop = value`"),
    ("G0060", "no slot/node of that name"),
    ("G0061", "an anim step says when it runs — `and` / `then`"),
    ("G0062", "anim step edges — `after=`/`play`/`each`/`group` misuse"),
    ("G0063", "`slot.` anim lanes — a widget's OWN scoped anims, motion words only"),
    ("G0064", "an anim lane needs `to=`"),
    ("G0065", "`easing=` takes a name"),
    ("G0066", "the words of an anim line — a header's `repeat=forever` and `speed=`, and a word the line does not take"),
    ("G0067", "`a..b` only after `in` on a slot line"),
    ("G0068", "`choice` rules — Check stays standalone, bodied text"),
    ("G0069", "Radio naming / `choice value=` rules"),
    ("G0070", "retired event spellings / nested `choice`"),
    ("G0071", "an asset path carries `res://`"),
    ("G0072", "`on:<event>` fires only on a press surface"),
    ("G0073", "`on:pointer`, `on:pointer_multi`, `on:hover` and `on:wheel` need `interactive=true`"),
    ("G0074", "a 1x1 box clips its children (warning)"),
    ("G0075", "`modulate.a` is an engine word — write `opacity`"),
    ("G0076", "a name-list head needs at least one name"),
    ("G0077", "the rules of a widget's `signal`, `state`, `state_builtin` and `keys` lines"),
    ("G0078", "a true/false word given something else; `reveal_x`/`reveal_y` outside 0..1; `overlay` with `space_only`, or with a `fill` side nothing sizes"),
    ("G0079", "unknown unit on a number"),
    ("G0081", "`live()` and `bind()` are gone — a `$value` follows the widget's value by itself"),
    ("G0082", "the `behavior` line's rules — machine name, wiring, one owner per key group"),
    ("G0083", "a `when` response reads the widget's `$value` — it cannot follow it"),
    ("G0084", "`on:show` and `on:hide` take `play(…)` only"),
    ("G0085", "a call gogo does not have, or a size call (`fill(n)`, `hug(n)`) where no size is written"),
    ("G0086", "`on:pointer=` and `on:pointer_multi=` on one node"),
    ("G0087", "`on:arrangement_settled=` off a root line, or where no arrangement is declared"),
    ("G0088", "`mouse_buttons=` on a node with no `on:pointer=` or `on:pointer_multi=`"),
    ("G0089", "more quotes in a row inside a string than opened it"),
    ("G0090", "a touch margin under zero, or on a box that takes no input"),
    ("G0091", "a calculation where nothing reads one, or of a value that is no number"),
    ("G1002", "grid track bookkeeping — arity, spans and the skip they owe"),
    ("G1003", "areas-form rules — rectangles, one name per child, tracks per line"),
    ("G1004", "`wrap=true` with no width to wrap at (lint)"),
    ("G1006", "both margins and an exact size over-constrain the axis"),
    ("G1010", "`height=fill` but no row takes the leftover (lint)"),
    ("G1011", "an aligned axis with `fill` leaves nothing to position"),
    ("G1013", "a floor above its cap (`min_width` above `max_width`)"),
    ("G1014", "a margin on a child of a box that places its children (Column, Row, Choice, List, Flow, Grid, Tiles)"),
    ("G1015", "a seat declaration's shape — a named, empty socket in a container"),
    ("G1017", "`aspect=` contract — one driven axis, a free parent, a positive ratio"),
    ("G1018", "a List's or a Document's `max_height=` rides `height=hug` — the cap bounds the hug, then it scrolls; a Document's hug needs its cap"),
    ("G1016", "a seat move's rules — a declared seat, a container home, one writer, no cycles"),
    ("G1019", "a floor or a cap beside an exact size for the same side"),
    ("G1020", "a Scroll that is 0 long on a side it pans, or that can never reach what it cuts"),
    ("G1021", "a Scroll that pans no way never scrolls (warning)"),
    ("G1022", "`valign=baseline` out of a Row or a Toolbar, or on a box that holds boxes"),
    ("G1023", "`scrollbar_side=` names the side of a scroll bar the box never has"),
    ("G1024", "a box is larger than the room its parent has (warning)"),
    ("G2001", "unknown property"),
    ("G2002", "a gogo word on a kind that does not take it"),
    ("G2003", "a one-stop gradient renders as a solid"),
    ("G2004", "invisible pigment — alpha 00 under color channels (the XAML #AARRGGBB copy trap)"),
    ("G2005", "`stops=` takes the gradient's color list; `pivot=` is a 0..1 box point; a live-only word (`stop_<n>_color`, `color.a`) written on a line"),
    ("G2006", "`transparent` in `stops=` — a stop is written as a color with its alpha (`alpha(white, 0)`)"),
    ("G2007", "the word is not a color"),
    ("G2008", "a variant-flipping color inside `stops=`"),
    ("G2009", "`border_dash=` / `dash=` takes dash/gap lengths"),
    ("G2010", "`window=` takes the texture rectangle"),
    ("G2011", "an `atlas` line's shape — a name, `source=` or `from=`, and its own words"),
    ("G2012", "an atlas picture or file the build cannot read"),
    ("G2013", "`cell=` does not divide the picture"),
    ("G2014", "a `slice` line's place — `x=`, `y=`, `size=` inside the picture, one name each"),
    ("G2015", "`edge=` bands — whole pixels that leave a middle to stretch"),
    ("G2016", "`source=` names no such atlas, slice or cell"),
    ("G2017", "a packer's JSON import that gogo cannot use"),
    ("G2018", "`window=` / `fit=` on an Image showing an atlas slice"),
    ("G2019", "one atlas name declared twice with different slices"),
    ("G2020", "`release=` with a value other than `unused`, or on a picture it cannot free"),
    ("G2021", "a picture not in this build (hot reload, `CompileOptions::refuse_new_keys_and_pictures`)"),
    ("G2022", "an `atlas` line that is not the build's (hot reload)"),
    ("G2023", "an Image's `source=` names no picture file — a picture from code goes in a `Surface draw=picture`"),
    ("G2024", "a Button's autorepeat written in part, or out of range — `autorepeat_after_sec=` and `autorepeat_per_sec=` (one number, or `[from, to]` with `autorepeat_speed_up_sec=`), heard by `on:autorepeat=`, on the Button's line"),
    ("G2025", "`rich\"…\"` anywhere but the own `text=` of a Label or a Document"),
    ("G2026", "a sentence that does not read: a mark with no end, a mark letter that marks nothing"),
    ("G2027", "`[…](name)` names no `Run` of the Label"),
    ("G2028", "a `Run` with no name, outside a Label, in a Document, holding a child, or naming no words"),
    ("G2029", "a sentence's `{name}` names no child of its Label"),
    ("G2030", "`{$name}` in a sentence names a value that holds no text"),
    ("G2031", "a sentence in a row of a `repeat`, not built yet"),
    ("G2033", "a box in a Label's line with `fill`"),
    ("G2034", "a box in a Label's line with `valign=top` or `bottom`"),
    ("G2035", "a box a sentence writes more than once that can be pressed, focused or changed by itself"),
    ("G2036", "a child of a sentence's Label that the sentence does not name"),
    ("G2038", "a text with more of Markdown than a sentence, in a program with no `markdown` feature"),
    ("G2039", "`unused_keys_to=` names no List or Tree of the page"),
    ("G2040", "`commit_on_enter=` on an Input of one line, or `unused_keys_to=` on one of many lines"),
    ("G2041", "a Document's `text=` that names something of the page, or in a `when` or a row of a `repeat`"),
    ("G3002", "an automatic (value-driven) slot property assigned — the control drives it"),
    ("G3005", "one target posed from both screen vocabularies — a class and an orientation can hold at once; compose or pick one"),
    ("G3006", "style targeting / theme-entry shape — `for=` misuse, a style that starts from itself or from one of another kind, `theme` in a node, a named/wired/placed/duplicate entry"),
    ("G3007", "a property transition's shape — top level, `node.prop` targets, a property that slides, `duration=` above 0"),
    ("G3008", "one timing per property — a second property rule, or a timed state-change rule over a `when` that sets it"),
    ("G4003", "two writers on one property"),
    ("G4004", "unknown anim"),
    ("G4005", "an anim with `for=`, which plays an Image's picture: what it names, and what its line takes"),
    ("G4006", "an Image whose picture moves, and no anim that plays it"),
    ("G4007", "a part of an Image's picture (`part.<id>.<word>`): what takes one, and its words"),
    ("G4008", "a part that the Image's picture does not have"),
    ("G4009", "a `page_transition` block: its name, its words and its four slots"),
    ("G4010", "what a slot of a `page_transition` holds"),
    ("G4011", "`page_transition=`, `page_item=` and `page_shared_as=` on a node"),
    ("G4012", "the item an `each` line names, and its numbers"),
    ("G5001", "widget naming / `for=` host contract"),
    ("G5002", "unknown style"),
    ("G5003", "widget cycle"),
    ("G5004", "a slot fill that would never show — a slot the widget lacks, a word on the fill line, a slot filled twice, bare children with no default slot, a second default slot"),
    ("G5005", "an `on:` word on a widget's placement that is not one of its signals, or that wires a signal of a widget with code to something other than a handler"),
    ("G5006", "`control` is gone — a widget takes input by its own lines"),
    ("G5007", "`emit(<signal>)` in a widget: a signal it does not declare, or a value the event does not carry"),
    ("G5008", "a handler name in a widget with no `code` line"),
    ("G5009", "a button, check, slider, text box or choice in a widget that sends nothing (warning)"),
    ("G5010", "the `signals` word is gone"),
    ("G5011", "the `code` line's rules — one per widget, the struct's full path"),
    ("G5012", "a `signal` line's types — one type each, a type not Rust's own by its full path"),
    ("G5014", "`emit` on a page — a page has no widget to raise a signal of; write the handler's name"),
    ("G5015", "`arrangement=` on a placement line names one of its widget's own arrangements"),
    ("G5105", "an automatic slot in a host that measures children — driven layout must stay relayout-local"),
    ("G5106", "an `automatic=position` slot takes its width from its content"),
    ("G5107", "`automatic=` driver coupling"),
    ("G6001", "undefined `$ref`"),
    ("G6002", "`$value` defined twice"),
    ("G6003", "not a palette color"),
    ("G6004", "a palette override needs a color"),
    ("G6005", "a circular palette override chain"),
    ("G6006", "a palette override under a variant other than `dark`"),
    ("G6007", "a text theme named like a theme variant"),
    ("G6008", "a `text_theme=` that picks nothing — no text theme of that name, no name, or written in a `when`"),
    ("G6009", "a text theme's line out of shape — a part that does not exist, a word its part does not take, a part or a word twice"),
    ("G6010", "a text theme starts from a name that is no text theme, or from itself"),
    ("G6011", "a text theme with no name, or declared twice"),
    ("G6012", "a `font_family` block out of shape"),
    ("G7003", "a file has one root — `View` or `Panel`"),
    ("G7011", "unknown node type"),
    ("G7012", "`View` is the screen root only"),
    ("G7014", "a child inside a shape (Rectangle, Circle, Arc, Gradient, Image) or a Surface"),
    ("G7015", "a Surface without `draw=`, or `draw=` written in a `when`"),
    ("G7016", "a word of another `draw=` on a Surface — `fit=`, `window=`, `sampling=` are a `draw=picture` Surface's, `clip_contents=` a `draw=commands` one's, `depth=` a `draw=gpu` one's"),
    ("G7018", "`depth=` written in a `when`, or not written out as `true` or `false` — whether the program has a depth buffer is fixed when it is built"),
    ("G7019", "a Popup that is the file's root — a Popup is written inside the node it opens beside"),
    ("G7020", "a Popup with no `side=`, or a `side=` or `align=` that names none — `side=top|bottom|left|right`, `align=start|center|end`"),
    ("G7021", "a `page` block or a `backdrop` line out of shape — `page { backdrop  View root { … } }`: `backdrop` first, then the one root; the line takes `in=<box>`, and `page=` only with `on:` words"),
    ("G7022", "an AdBanner with a height written — the ad service says how tall its banner is for the box's width"),
    ("G7023", "a `ChildPage` line out of shape — the box holds no nodes, and its `page=` names a page's file of the pages' folder, on a named box of a page's own file"),
    ("G7024", "an `on:` word on a `ChildPage` or a `backdrop` line that wires no signal — the page the line names declares the signal, the line names that page with `page=`, and the signal goes to a handler"),
    ("G7025", "`backdrop in=` that names no box of the page's own file — `page { backdrop in=picture  View root { … View picture … } }`"),
    ("G7026", "`Splitter` rules — between two panes of a Row or a Column, at least one of them `fill`"),
    ("G7027", "a pane a Splitter sizes has no name, so its size cannot be saved (warning)"),
    ("G7028", "a Dock or a Pane that cannot work"),
    ("G7029", "a Toolbar that does not say where its extra tools go"),
    ("G7030", "a `Divider` out of a Row, a Column or a Toolbar, or a size written across it"),
    ("G7031", "a `Menu` that cannot work: what it holds, an item with no words or no `on:activate=`, a second one in one node, a `MenuItem` out of a Menu"),
    ("G7032", "`keys=` on a `MenuItem` that names no key, or one that is taken"),
    ("G7033", "a `DropDown` that cannot work: what it holds, a row with no words, or a pick that nothing hears"),
    ("G7034", "a `TitleBar` or a `WindowButton` that cannot work: a second title bar, one in a `repeat`, a word it must say left out, a button out of its bar"),
    ("G8001", "a translation key carries different English"),
    ("G8002", "displayed text with no translation key (`CompileOptions::require_keys`)"),
    ("G8003", "`allow` takes one word: `allow untranslated`"),
    ("G8004", "a translation key not in this build (hot reload, `CompileOptions::refuse_new_keys_and_pictures`)"),
    ("G9002", "repeat/slot clause shape (`as $binding`)"),
    ("G9003", "`by` keys the item binding"),
    ("G9004", "the item binding shadows a `$` value"),
    ("G9007", "`empty { }` block rules"),
    ("G9008", "a `.` in the name of a `$value` or a widget parameter being defined"),
    ("G9010", "a List holds exactly one `repeat`"),
    ("G9011", "a List row's root is a `ListItem`"),
    ("G9013", "`ListItem` belongs at a List repeat's root; a List has no slots"),
    ("G9014", "a `when selected` below the row's root never fires (warning)"),
    ("G9015", "a viewport List or a Document its ancestors provably starve (warning)"),
    ("G9016", "a List declares one `empty { }` zero-items view, at the List level"),
    ("G9017", "`layout` block rules — inside a List, a closed kind set, rows only"),
    ("G9018", "a `repeat` inside another repeat's row"),
    ("G9019", "`template` rules — in a List's or a Tabs' body, one a layout, the rows' kind"),
    ("G9020", "`Tabs` rules — a `layout` block, named `Tab`s in it, at most one `repeat`"),
    ("G9021", "`Tree` rules — no `layout`, a `repeat` with `by`, `level=` a whole number, `opened` a row's"),
    ("G9022", "`row_height=` rules — every type of row or none, rows top to bottom, a `repeat` with `by`"),
    ("G9023", "`template CodeBlock` and `template Bullet` rules — in a Document, one for each `for_type=`, boxes in it"),
    // Runtime refusals: carried in `Err` strings from `Runtime::set_items`
    // / `set_selected`, not compile diagnostics — registered so the code a
    // host prints is findable in docs/gogo-errors.md like any other.
    ("G9101", "`set_items` refused whole — not a keyed repeat, or an item broke the template"),
    ("G9102", "item key shape — strings or whole numbers, one type per assignment"),
    ("G9103", "duplicate item key"),
    ("G9104", "`selected` write refused — the last good selection stands"),
];

/// The codes above that also stand in the addon's PUBLISHED registry —
/// shared on purpose, same meaning. Needed because the consistency pin
/// refuses any OTHER overlap: a new Rust code can never land on a
/// published number by accident.
pub const SHARED_WITH_ADDON: &[&str] = &[
    "G0002", "G1002", "G1003", "G1004", "G2001", "G2002", "G2003", "G2004", "G3002", "G3005", "G4003", "G5002", "G5105", "G5106", "G6001", "G7003", "G8001", "G9002", "G9003", "G9004", "G9007", "G9008", "G9010", "G9011", "G9013", "G9014", "G9015", "G9016", "G9017", "G9101", "G9102", "G9103", "G9104",
];

/// Numbers this crate once used and vacated (or skipped) in the GPAR61
/// renumber — kept so they never come back: an old log or doc citing one
/// must never match a new, different error. G0080 ("`round()` goes
/// inside `live()`") went with `live()` itself: `round()` is written
/// by itself now. G0043 ("unknown flag") had a site nothing reached: the
/// parser knows one flag, `signals`, and reads any other bare word as a
/// name or reports it as G0046. G7013 ("a code-drawn control — an empty
/// box") went with code controls: a box the program's code draws is a
/// `Surface`. G5013 ("a `$value` that nothing moves") lived only while
/// the widget redesign was being built (2026-11-28) and is cited in its
/// notes with that meaning. G2037 ("a `Run` that formats a part of
/// Markdown, with a press or a state") went with part `Run`s: a text
/// theme gives the parts their looks. G7017 ("`rotate=` on a `draw=gpu`
/// Surface or on a node above it") went when such a Surface began to
/// turn: the code draws into a texture and gogo turns that.
pub const RETIRED: &[&str] = &["G0010", "G0042", "G0043", "G0053", "G0080", "G1007", "G1008", "G1012", "G2032", "G2037", "G5013", "G5104", "G7013", "G7017"];
