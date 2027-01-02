//! Emits a compiled page as Rust source for `build.rs`: the pools as
//! `static` slices (`Debug` output of the `Copy` page types is valid Rust
//! with the variant globs imported), a `Handler` enum from the file's
//! `on:` names and auto-wired Buttons, `enum Arrangement` and `enum Anim`
//! (typed handles for `Runtime::go` / `play`), and a `Names` struct of
//! node ids — a widget instance is a nested `<Widget>Names` entry
//! (`NAMES.slider_size.track`), a repeat a `RepeatNames` with its row's
//! names (`NAMES.rows.at(root).note`). Build-wide: `emit_keys` (the translation
//! keys as `KEYS` + `enum Key`) and `emit_widget_names` (one
//! `<Widget>Names` struct per widget the build's pages instance, and one
//! `enum <Widget>Arrangement` per widget that declares arrangements).

use crate::compile::{SignalDecl, WidgetInfo};
use crate::kept_numbers::KeptPage;
use crate::locale::Keys;
use crate::page::*;
use crate::reshape::Reshaped;
use crate::surface::SurfaceDraw;

/// Rust's keywords: a node named `box` or `type` becomes the field
/// `r#box` / `r#type` — the name the file wrote, kept legal.
const KEYWORDS: &[&str] = &["as", "break", "const", "continue", "else", "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct", "trait", "true", "type", "unsafe", "use", "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen"];

/// `snake_case`, escaped when the result is a Rust keyword (`r#box`).
/// `crate`, `self`, `Self` and `super` cannot be escaped and stay as they
/// are — the emitted struct then fails to compile with rustc's own message,
/// naming the field.
pub fn field_name(name: &str) -> String {
    let s = snake_case(name);
    if KEYWORDS.contains(&s.as_str()) { format!("r#{s}") } else { s }
}

/// `save_button` from `saveButton` / `SaveButton` / `save_button`.
pub fn snake_case(name: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for c in name.chars() {
        if c.is_ascii_uppercase() {
            if prev_lower {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
            prev_lower = false;
        } else {
            out.push(c);
            prev_lower = c.is_ascii_lowercase() || c.is_ascii_digit();
        }
    }
    out
}

/// `SaveButton` from `saveButton` / `save_button`.
pub fn pascal_case(name: &str) -> String {
    let mut out = String::new();
    let mut upper = true;
    for c in name.chars() {
        if c == '_' {
            upper = true;
            continue;
        }
        if upper {
            out.push(c.to_ascii_uppercase());
            upper = false;
        } else {
            out.push(c);
        }
    }
    out
}

/// Handler names of a page: every `Action::Named` and `Action::Emit` on
/// a node outside the instances of widgets with code, plus the names of
/// the controls with no `on:` line for what they report (the auto-wiring
/// convention: the node's own name is its handler). A named Button with
/// neither an `on:activate` nor an `on:change` reports its press; a
/// Radio's name is its pick, which its `choice` reports. A named Check or
/// Toggle with neither an `on:change` nor an `on:activate` reports its
/// change, with its new side (`Handler::Mute(bool)`). A named Slider or
/// Input without an `on:change` reports its `change` and its `edit`. A
/// widget's root and the nodes inside a widget are never auto-wired: a
/// page hears a widget through its signals, by the lines that place it.
pub fn handler_names(page: &Page) -> Vec<String> {
    page_handlers(page, &WidgetCode::default(), &[]).map(|list| list.into_iter().map(|h| h.name).collect()).unwrap_or_default()
}

/// One variant of a level's handler enum: a page's `Handler`, or a
/// widget's `<Widget>Handler`.
#[derive(Clone, Debug, PartialEq)]
struct HandlerVariant {
    /// The name as the file writes it (`opacityChanged`).
    name: String,
    /// The Rust type of the value it carries, or `None`.
    ty: Option<String>,
    /// The variant can be made from an event: its value, if any, is one
    /// an event carries (`HandlerValue`). A variant only a widget's code
    /// raises (its signal of a type of its own) is made by the routing.
    from_event: bool,
    /// The variant comes from a widget with code in a repeat's row: it
    /// carries the row's place first (`Handler::Picked(row, value)`).
    in_row: bool,
    /// The variant is a choice's: `ty` is the choice's pick enum, made
    /// from the `Value::VPick` its change carries.
    is_pick: bool,
    /// The variant is an `on:arrangement_settled=` handler's: `ty` is
    /// the level's arrangement enum, made from the id the event carries
    /// by this trait's `from_id` (`gogo_ui::ArrangementName` for a
    /// page's, `gogo_ui::WidgetArrangementName` for a widget's).
    arrangement_trait: Option<&'static str>,
    /// The variant is a `Tabs`' (`on:change=`, `on:close=`) or comes from
    /// a line inside a `Tab`: it carries the tab first, as this enum
    /// (`Handler::TabClosed(Tab)`), in place of a row's number.
    tab: Option<String>,
    /// The variant is a `List`'s or a `Tree`'s (`on:change=`,
    /// `on:open=`, `on:activate=`) or comes from a line inside one of
    /// its rows: it carries the row's key first
    /// (`Handler::FilePressed(ItemKey)`), in place of a row's number.
    takes_key: bool,
    /// The variant comes from a line inside a Document's `template`: it carries
    /// the block of code or the item it is about first
    /// (`Handler::CopyCode(CodeBlock)`, `Handler::TryAgain(BulletItem)`), and
    /// no tab or row.
    of_text: Option<TemplateOf>,
}

impl HandlerVariant {
    fn variant(&self) -> String {
        pascal_case(&self.name)
    }

    /// Whether the variant carries nothing of where its node is: no tab, no
    /// row, no part of a text.
    fn is_of_no_place(&self) -> bool {
        !self.in_row && self.tab.is_none() && !self.takes_key && self.of_text.is_none()
    }

    /// The variant as declared in its enum.
    fn declaration(&self) -> String {
        if let Some(tab) = &self.tab {
            return match &self.ty {
                None => format!("{}({tab})", self.variant()),
                Some(ty) => format!("{}({tab}, {ty})", self.variant()),
            };
        }
        if self.takes_key {
            return match &self.ty {
                None => format!("{}(gogo_ui::ItemKey)", self.variant()),
                Some(ty) => format!("{}(gogo_ui::ItemKey, {ty})", self.variant()),
            };
        }
        if let Some(of) = self.of_text {
            let about: &str = match of {
                TemplateOf::CodeBlock => "gogo_ui::CodeBlock",
                TemplateOf::Bullet => "gogo_ui::BulletItem",
            };
            return match &self.ty {
                None => format!("{}({about})", self.variant()),
                Some(ty) => format!("{}({about}, {ty})", self.variant()),
            };
        }
        match (self.in_row, &self.ty) {
            (false, None) => self.variant(),
            (false, Some(ty)) => format!("{}({ty})", self.variant()),
            (true, None) => format!("{}(usize)", self.variant()),
            (true, Some(ty)) => format!("{}(usize, {ty})", self.variant()),
        }
    }
}

/// Adds `h` to `list`, or checks it against the variant of its name there.
fn add_variant(list: &mut Vec<HandlerVariant>, h: HandlerVariant, level: &str) -> Result<(), String> {
    match list.iter_mut().find(|have| have.name == h.name) {
        None => {
            list.push(h);
            Ok(())
        }
        Some(have) if have.ty == h.ty && have.in_row == h.in_row && have.arrangement_trait == h.arrangement_trait && have.tab == h.tab && have.takes_key == h.takes_key && have.of_text == h.of_text => {
            have.from_event |= h.from_event;
            Ok(())
        }
        Some(have) => {
            let shown = |v: &HandlerVariant| -> String {
                let ty: String = v.ty.clone().map_or("no value".to_string(), |t| format!("`{t}`"));
                match &v.tab {
                    Some(tab) => format!("{ty} with a tab (`{tab}`)"),
                    None if v.of_text == Some(TemplateOf::CodeBlock) => format!("{ty} with a block of code"),
                    None if v.of_text == Some(TemplateOf::Bullet) => format!("{ty} with an item of a text"),
                    None if v.takes_key => format!("{ty} with a row's key"),
                    None if v.in_row => format!("{ty} with a row"),
                    None => ty,
                }
            };
            Err(format!("{level}: handler `{}` carries {} in one place and {} in another — one name, one variant: give one of them another name
", h.name, shown(have), shown(&h)))
        }
    }
}

/// The variant a handler on a node makes, when its action names one;
/// `in_row`: the node sits in a repeat's row, so the variant carries the
/// row first. `arrangements`: the arrangement enum of the level the
/// handler is on and the trait that makes it from an id, for an
/// `on:arrangement_settled=` handler.
fn node_variant(page: &Page, h: &OnHandler, in_row: bool, arrangements: (&str, &'static str)) -> Option<HandlerVariant> {
    let is_arrangement: bool = h.value == HandlerValue::ValueArrangement;
    let ty: Option<String> = if is_arrangement { Some(arrangements.0.to_string()) } else { h.value.rust_type().map(str::to_string) };
    match h.action {
        Action::Named(id) | Action::Emit(id) => Some(HandlerVariant { name: page.str(id).to_string(), ty, from_event: true, in_row, is_pick: false, arrangement_trait: is_arrangement.then_some(arrangements.1), tab: None, takes_key: false, of_text: None }),
        _ => None,
    }
}

/// `node_variant`'s `arrangements` for a page: its own `Arrangement`.
const PAGE_ARRANGEMENTS: (&str, &str) = ("Arrangement", "gogo_ui::ArrangementName");

/// Whether `node` sits in a row of a `repeat` below `stop` (a widget's
/// root, or `NO_NODE` for the page): it is a repeat's template, or a node
/// under one.
fn in_repeat_row(page: &Page, node: NodeId, stop: NodeId) -> bool {
    is_in_row_of(page, node, stop, |_| true)
}

/// Whether a handler on `node` carries the row it is in, of a `repeat` below
/// `stop`.
///
/// Needed so every handler written in a row carries the row first
/// (`Handler::CellPicked(row)`): the page reads which row was tapped from
/// the handler, not from the event's node.
///
/// False in the bar of tabs and the title bar that a Dock's file writes
/// (`template TabBar`, `template TitleBar`): the build makes them rows of its
/// own, and their number says nothing to the page. False in a Document's
/// `template` too: its handlers carry the block of code or the item.
fn carries_row(page: &Page, node: NodeId, stop: NodeId) -> bool {
    is_in_row_of(page, node, stop, |repeat| !is_made_by_build(page, repeat))
}

/// Whether the build made `repeat`, for the boxes of a Dock or for a
/// Document's `template`: no page fills it, and no file names it.
fn is_made_by_build(page: &Page, repeat: NodeId) -> bool {
    page.docks.iter().any(|dock| dock.pools().contains(&repeat)) || is_text_template(page, repeat)
}

/// Whether `node` sits in a row of a `repeat` below `stop` that `counts` says
/// yes to.
fn is_in_row_of(page: &Page, node: NodeId, stop: NodeId, counts: impl Fn(NodeId) -> bool) -> bool {
    let mut at: NodeId = node;
    while at != NO_NODE && at != stop {
        if page.repeats.iter().any(|r| r.template == at && counts(r.node)) {
            return true;
        }
        at = page.written_in(at);
    }
    false
}

/// Whether the file writes `node` somewhere in `root`: the Menu of a row too,
/// whose node is at the page's root (`Page::written_in`).
fn is_written_under(page: &Page, node: NodeId, root: NodeId) -> bool {
    std::iter::successors(Some(page.written_in(node)), |at| (*at != NO_NODE).then(|| page.written_in(*at))).take_while(|at| *at != NO_NODE).any(|at| at == root)
}

/// The `Tabs` whose tab a handler on `node` under `event` carries: the
/// `Tabs` itself for its own `on:change=`, `on:close=`,
/// `on:reorder=`, `on:drag_out=`, `on:reselect=`, `on:activate=` and `on:double_click=`
/// (each is reported on a tab), and the `Tabs` of the innermost `Tab` that `node` is or sits
/// in.
///
/// Needed so every handler of a tab says WHICH tab
/// (`Handler::TabClosed(Tab)`): a tab's close button and its `Tabs`'
/// `on:close=` name one handler, and the page asks no node which tab it
/// is in.
///
/// Returns `None` for a node in no tab.
fn tabs_of_handler(page: &Page, node: NodeId, event: &str) -> Option<NodeId> {
    if matches!(page.nodes[node].kind, Kind::Tabs | Kind::Dock) {
        return matches!(event, "change" | "close" | "activate" | "double_click" | "reorder" | "drag_out" | "reselect").then_some(node);
    }
    let mut at: NodeId = node;
    while at != NO_NODE {
        if page.nodes[at].kind == Kind::Tab {
            return tabs_above(page, at);
        }
        at = page.written_in(at);
    }
    None
}

/// The `Tabs` that wrote `tab`, by the file's nesting.
fn tabs_above(page: &Page, tab: NodeId) -> Option<NodeId> {
    let mut at: NodeId = page.declared_parent(tab);
    while at != NO_NODE {
        if matches!(page.nodes[at].kind, Kind::Tabs | Kind::Dock) {
            return Some(at);
        }
        at = page.declared_parent(at);
    }
    None
}

/// The enum of the tabs of the `Tabs` named `name`: the name with `Tab`
/// at its end (`Tabs side` gives `SideTab`). A name that ends in `tabs`
/// loses its `s` (`Tabs tabs` gives `Tab`, `Tabs fileTabs` gives
/// `FileTab`), and one that ends in `tab` is the enum's as it is.
pub fn tabs_enum_name(name: &str) -> String {
    one_of(name, "Tab")
}

/// The enum of the panes of the `Dock` named `name`, by the same rule with
/// `Pane` (`Dock panes` gives `Pane`, `Dock work` gives `WorkPane`).
pub fn dock_enum_name(name: &str) -> String {
    one_of(name, "Pane")
}

/// The name of one of what `name` holds, where `word` says what it is.
fn one_of(name: &str, word: &str) -> String {
    let pascal: String = pascal_case(name);
    let (lower, word_lower): (String, String) = (pascal.to_ascii_lowercase(), word.to_ascii_lowercase());
    if lower.ends_with(&format!("{word_lower}s")) {
        pascal[..pascal.len() - 1].to_string()
    } else if lower.ends_with(&word_lower) {
        pascal
    } else {
        format!("{pascal}{word}")
    }
}

/// The widget whose body holds `tabs`, a `Tabs` or a `Dock` (empty on a
/// page itself), and the name its own line gives it.
fn tabs_home(page: &Page, tabs: NodeId) -> (&str, &str) {
    let node: &Node = &page.nodes[tabs];
    let name: &str = page.str(node.name);
    // It is the widget's whole body: its node has the copy's name.
    if node.widget != NO_STR {
        let own: &str = page.tabs_roots.iter().find(|(of, _)| *of == node.name).map_or(name, |(_, own)| page.str(*own));
        return (page.str(node.widget), own);
    }
    let Some((copy, own)) = name.rsplit_once('/') else { return ("", name) };
    (page.find(copy).map_or("", |copy| page.str(page.nodes[copy].widget)), own)
}

/// The enum of `tabs`, a `Tabs` or a `Dock`, as a page's module writes it:
/// `WorkPane` beside the page's names, `super::FrameWorkPane` for one in the
/// body of the widget `Frame`: one enum for the build, as a `choice`'s there
/// is (`pick_type`).
fn enum_of(page: &Page, tabs: NodeId) -> String {
    let (widget, name): (&str, &str) = tabs_home(page, tabs);
    let own: String = if page.nodes[tabs].kind == Kind::Dock { dock_enum_name(name) } else { tabs_enum_name(name) };
    if widget.is_empty() { own } else { format!("super::{}{own}", pascal_case(widget)) }
}

/// `variant` with the tab of `tabs` first, in place of a row's number,
/// when it is a tab's (`tabs_of_handler`). An `on:arrangement_settled=`
/// handler stays as it is: a flip is the page's, no tab's.
fn with_tab(page: &Page, mut variant: HandlerVariant, tabs: Option<NodeId>) -> HandlerVariant {
    if let (Some(tabs), None) = (tabs, variant.arrangement_trait) {
        variant.tab = Some(enum_of(page, tabs));
        variant.in_row = false;
    }
    variant
}

/// Whether a handler on `node` under `event` carries the key of a List's
/// or a Tree's row: the `List` or the `Tree` itself for `on:change=`,
/// `on:open=`, `on:activate=`, `on:double_click=` and `on:drag_out=` (each
/// is reported on a row), and any node that is a `ListItem` or a `TreeItem`,
/// or sits in one, or in a `Pane` a `repeat` of a Dock makes; and a
/// `MenuItem` a `repeat` in a Menu makes.
///
/// Needed so every handler of a row says WHICH item, by the key the item
/// gave it (`Handler::FilePressed(ItemKey)`): a row is given another item
/// when the items change or the List scrolls, and its number then says
/// nothing about the item.
///
/// A List whose `repeat` has no `by` has no keys: its rows' handlers
/// carry the row's number, as any `repeat`'s do.
fn takes_row_key(page: &Page, node: NodeId, event: &str) -> bool {
    match page.nodes[node].kind {
        Kind::Tree => return matches!(event, "change" | "open" | "activate" | "double_click" | "drag_out"),
        Kind::List => return matches!(event, "change" | "activate" | "double_click" | "drag_out") && page.repeats.iter().any(|r| rows_have_keys(page, r.node) && crate::runtime::row_holder_above(page, r.node) == Some(node)),
        _ => {}
    }
    let mut at: NodeId = node;
    while at != NO_NODE {
        match page.nodes[at].kind {
            Kind::TreeItem => return true,
            Kind::ListItem => return rows_have_keys(page, page.declared_parent(at)),
            // An item a `repeat` in a Menu makes: known by its own item's key,
            // and in a row's Menu not by the row's.
            Kind::MenuItem if page.nodes[page.declared_parent(at)].kind == Kind::Repeat => return page.repeats.iter().any(|repeat| repeat.node == page.declared_parent(at) && repeat.keyed),
            // A tab's handler carries the tab (`tabs_of_handler`).
            Kind::Tab => return false,
            // A pane of a Dock's `repeat` is known by its item's key.
            Kind::Pane => return page.nodes[page.declared_parent(at)].kind == Kind::Repeat,
            // A node of the List's own body, beside its rows.
            Kind::Tree | Kind::List => return false,
            _ => at = page.written_in(at),
        }
    }
    false
}

/// Whether the rows of `repeat` are a List's or a Tree's, known by their
/// items' keys.
fn rows_have_keys(page: &Page, repeat: NodeId) -> bool {
    page.repeats.iter().any(|r| r.node == repeat && r.keyed) && crate::runtime::row_holder_above(page, repeat).is_some_and(|holder| page.nodes[holder].kind.selects_rows())
}

/// `variant` with the row's key first, in place of a row's number, when
/// `takes` (`takes_row_key`). An `on:arrangement_settled=` handler stays
/// as it is: a flip is the page's, no row's.
fn with_key(mut variant: HandlerVariant, takes: bool) -> HandlerVariant {
    if takes && variant.arrangement_trait.is_none() {
        variant.takes_key = true;
        variant.in_row = false;
    }
    variant
}

/// `variant` with the block of code or the item first, in place of a tab and a
/// row, when `node` is written in a Document's `template` (`text_template_of`).
/// An `on:arrangement_settled=` handler stays as it is: a flip is the page's.
fn with_text_place(page: &Page, mut variant: HandlerVariant, node: NodeId) -> HandlerVariant {
    if let Some(of) = text_template_of(page, node)
        && variant.arrangement_trait.is_none()
    {
        variant.of_text = Some(of);
        (variant.tab, variant.takes_key, variant.in_row) = (None, false, false);
    }
    variant
}

/// What the Document's `template` is for that `node` is written in; `None` for a
/// node in none.
fn text_template_of(page: &Page, node: NodeId) -> Option<TemplateOf> {
    std::iter::successors(Some(node), |at| Some(page.written_in(*at)).filter(|above| *above != NO_NODE)).find_map(|at| page.text_templates.iter().find(|template| template.repeat == at)).map(|template| template.of)
}

/// What the build calls the enum of a page's bullets (`bullet_enum`).
const BULLET_ENUM: &str = "Bullet";

/// The names that the `template Bullet` lines of the page's Documents are for,
/// each once, in the file's order. `under`: of the Documents in this node alone,
/// a widget's root.
fn bullet_names(page: &Page, under: Option<NodeId>) -> Vec<&str> {
    let mut names: Vec<&str> = Vec::new();
    for template in page.text_templates.iter().filter(|template| template.of == TemplateOf::Bullet && template.for_type != NO_STR) {
        let name: &str = page.str(template.for_type);
        if under.is_none_or(|root| page.is_under(template.document, root)) && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The enum `name` with a variant for each of `bullets`, the bullets of the
/// texts of `whose`. Written into a text, a variant is what an item starts with:
/// `[worked]`.
///
/// Needed so a name the file has no boxes for does not build.
fn bullet_enum(name: &str, whose: &str, bullets: &[&str], indent: &str) -> String {
    let mut s: String = format!("{indent}/// The bullets that {whose}'s file has boxes for (`template Bullet for_type=…`). Written into a text, it starts an item: `format!(\"- {{}} Build it\", {name}::{})`.\n{indent}#[allow(dead_code)]\n{indent}#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n{indent}pub enum {name} {{\n", pascal_case(bullets[0]));
    for bullet in bullets {
        s.push_str(&format!("{indent}    {},\n", pascal_case(bullet)));
    }
    s.push_str(&format!("{indent}}}\n\n{indent}impl std::fmt::Display for {name} {{\n{indent}    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {{\n{indent}        f.write_str(match self {{\n"));
    for bullet in bullets {
        s.push_str(&format!("{indent}            {name}::{} => \"[{bullet}]\",\n", pascal_case(bullet)));
    }
    s.push_str(&format!("{indent}        }})\n{indent}    }}\n{indent}}}\n"));
    s
}

/// Whether `repeat` is one the build made of a Document's `template`.
fn is_text_template(page: &Page, repeat: NodeId) -> bool {
    page.text_templates.iter().any(|template| template.repeat == repeat)
}

/// The variant a widget with code's signal makes on the level that
/// places it: `wire` is a handler on the instance's root under the
/// signal's name (`compile::code_signal_wire`).
fn wired_variant(page: &Page, wire: &OnHandler, signal: &SignalDecl, in_row: bool) -> Option<HandlerVariant> {
    let name: String = match wire.action {
        Action::Named(id) | Action::Emit(id) => page.str(id).to_string(),
        _ => return None,
    };
    let (ty, from_event): (Option<String>, bool) = match wire.value {
        HandlerValue::OfSignal => (signal.ty.clone(), false),
        other => (other.rust_type().map(str::to_string), true),
    };
    Some(HandlerVariant { name, ty, from_event: from_event && !in_row, in_row, is_pick: false, arrangement_trait: None, tab: None, takes_key: false, of_text: None })
}

/// Every handler on `node`: its own lines, and on a widget's root the
/// wiring of the widget's signals (`compile::code_signal_wire`).
fn handlers_on(page: &Page, node: NodeId) -> &[OnHandler] {
    let n: &Node = &page.nodes[node.index()];
    &page.handlers[n.handlers.0 as usize..(n.handlers.0 + n.handlers.1) as usize]
}

/// Whether `h`, a handler on a widget's root, is the wiring of one of
/// that widget's signals (`compile::code_signal_wire`), not one of the
/// root's own lines.
fn is_wiring(page: &Page, node: NodeId, h: &OnHandler, code: &WidgetCode<'_>) -> bool {
    let n: &Node = &page.nodes[node.index()];
    n.widget != NO_STR && code.signals_of(page.str(n.widget)).iter().any(|s| s.name == page.str(h.event))
}

/// The wiring of `slot`'s signals on its instance's root, by signal:
/// (signal, its handler), for the signals its placement wires.
fn wiring_of<'p>(page: &'p Page, root: NodeId, code: &WidgetCode<'_>) -> Vec<(SignalDecl, &'p OnHandler)> {
    let n: &Node = &page.nodes[root.index()];
    let widget: &str = page.str(n.widget);
    let mut out: Vec<(SignalDecl, &OnHandler)> = Vec::new();
    for h in handlers_on(page, root) {
        if let Some(decl) = code.signals_of(widget).iter().find(|s| s.name == page.str(h.event)) {
            out.push((decl.clone(), h));
        }
    }
    out
}

/// The page's handler enum: `page_handlers` lists its variants.
///
/// Returns `Err` when one name carries two kinds of value.
fn page_handlers(page: &Page, code: &WidgetCode<'_>, pages: &[(String, Vec<SignalDecl>)]) -> Result<Vec<HandlerVariant>, String> {
    let inside: Vec<bool> = inside_code(page, code);
    let mut list: Vec<HandlerVariant> = Vec::new();
    // The signals of the page's child pages, as their `ChildPage` lines
    // wire them: each carries what the child page's `signal` line says.
    let child_wires: Vec<ChildPageWire> = child_page_wires(page, pages);
    for wire in &child_wires {
        for (decl, handler) in &wire.signals {
            add_variant(&mut list, HandlerVariant { name: handler.clone(), ty: decl.ty.clone(), from_event: false, in_row: false, is_pick: false, arrangement_trait: None, tab: None, takes_key: false, of_text: None }, "the page")?;
        }
    }
    // The signals of the backdrop page, as the `backdrop` line wires them.
    let backdrop: Option<(String, Vec<(SignalDecl, String)>)> = backdrop_wires(page, pages);
    for (decl, handler) in backdrop.iter().flat_map(|(_, wires)| wires) {
        add_variant(&mut list, HandlerVariant { name: handler.clone(), ty: decl.ty.clone(), from_event: false, in_row: false, is_pick: false, arrangement_trait: None, tab: None, takes_key: false, of_text: None }, "the page")?;
    }
    for (index, node) in page.nodes.iter().enumerate() {
        if inside[index] {
            continue;
        }
        for h in &page.handlers[node.handlers.0 as usize..(node.handlers.0 + node.handlers.1) as usize] {
            if is_wiring(page, NodeId::from_index(index), h, code) {
                continue;
            }
            // A child page's signal: listed above, with its value's type.
            if child_wires.iter().any(|wire| wire.node == NodeId::from_index(index) && wire.signals.iter().any(|(decl, _)| decl.name == page.str(h.event))) {
                continue;
            }
            // The backdrop page's signal, on the root: listed above too.
            if index == 0 && backdrop.as_ref().is_some_and(|(_, wires)| wires.iter().any(|(decl, _)| decl.name == page.str(h.event))) {
                continue;
            }
            if let Some(v) = node_variant(page, h, carries_row(page, NodeId::from_index(index), NO_NODE), PAGE_ARRANGEMENTS) {
                let tabs: Option<NodeId> = tabs_of_handler(page, NodeId::from_index(index), page.str(h.event));
                let takes_key: bool = takes_row_key(page, NodeId::from_index(index), page.str(h.event));
                add_variant(&mut list, with_text_place(page, with_key(with_tab(page, v, tabs), takes_key), NodeId::from_index(index)), "the page")?;
            }
        }
    }
    // A named `choice` reports its pick to a handler of its own name, with
    // the pick as the choice's enum; one inside a widget with code reports
    // to that widget's code.
    for (index, c) in page.choices.iter().enumerate() {
        if choice_radio(page, index).is_some_and(|radio| inside[radio.index()]) {
            continue;
        }
        let in_row: bool = choice_radio(page, index).is_some_and(|radio| carries_row(page, radio, NO_NODE));
        // A change that raises a widget's signal carries what the signal
        // line says (`ChoiceGroup::reports_pick`).
        let pick: Option<String> = if c.reports_pick { pick_type(page, index) } else { None };
        if let Some(Action::Named(id) | Action::Emit(id)) = c.action {
            let tabs: Option<NodeId> = choice_radio(page, index).and_then(|radio| tabs_of_handler(page, radio, "change"));
            let variant = HandlerVariant { name: page.str(id).to_string(), is_pick: pick.is_some(), ty: pick, from_event: true, in_row, arrangement_trait: None, tab: None, takes_key: false, of_text: None };
            let takes_key: bool = choice_radio(page, index).is_some_and(|radio| takes_row_key(page, radio, "change"));
            let variant: HandlerVariant = with_key(with_tab(page, variant, tabs), takes_key);
            add_variant(&mut list, choice_radio(page, index).map_or(variant.clone(), |radio| with_text_place(page, variant, radio)), "the page")?;
        }
    }
    let activate = page.intern_lookup("activate");
    let change = page.intern_lookup("change");
    for (index, node) in page.nodes.iter().enumerate() {
        if inside[index] || node.widget != NO_STR {
            continue;
        }
        let value_control = matches!(node.kind, Kind::Slider | Kind::Input);
        // A Check's and a Toggle's name is the handler of its change and
        // carries its new side. Needed because a tap raises the change
        // and then the press: a name that heard both was called twice a
        // tap, and code that flipped a bool in it flipped it back.
        let is_two_sided: bool = matches!(node.kind, Kind::Check | Kind::Toggle);
        // A `Run`'s name is the name its sentence's `[words](name)` gives
        // its words, not a call: it is pressed only with `on:activate=`
        // or `url=` written on it.
        // A `Tab`'s name says which tab it is (`Tab::Home`): its press is
        // heard by an `on:activate=`, its pick by its `Tabs`' `on:change=`.
        // A `TreeItem`'s name is its row's key, when its file writes the
        // row out: its press is heard by an `on:activate=`, the row's own
        // or its Tree's.
        // A `MenuItem` writes its `on:activate=`, always. A `DropDown`'s name
        // is its `choice`'s, which reports the pick.
        // A `WindowButton` does its `action=` with no handler: code hears its
        // press only with `on:activate=` written.
        // A box the build made (a Toolbar's "…" button, `tools#more`) is
        // no page's to hear: its name has a `#`, which no file writes.
        let is_named_press: bool = node.kind.is_press_surface() && !matches!(node.kind, Kind::Run | Kind::Tab | Kind::TreeItem | Kind::MenuItem | Kind::DropDown | Kind::WindowButton);
        if (is_named_press || value_control) && node.name != NO_STR && !page.str(node.name).contains('/') && !page.str(node.name).contains('#') {
            let lines = &page.handlers[node.handlers.0 as usize..(node.handlers.0 + node.handlers.1) as usize];
            // A Radio is named for its pick (`Size::Phone`), which its
            // choice reports; a toggle Button that writes `on:change=`
            // reports its new side there. Their presses are heard only
            // with `on:activate=` written: a name that heard them too made
            // a handler that did nothing.
            let is_heard_elsewhere: bool = node.kind == Kind::Radio || (node.kind == Kind::Button && lines.iter().any(|h| h.event == change));
            let has_line: bool = if is_heard_elsewhere {
                true
            } else if is_two_sided {
                lines.iter().any(|h| h.event == change || h.event == activate)
            } else {
                let wired = if value_control { change } else { activate };
                lines.iter().any(|h| h.event == wired)
            };
            if !has_line {
                let ty: Option<String> = is_two_sided.then(|| "bool".to_string());
                add_variant(&mut list, HandlerVariant { name: page.str(node.name).to_string(), ty, from_event: true, in_row: false, is_pick: false, arrangement_trait: None, tab: None, takes_key: false, of_text: None }, "the page")?;
            }
        }
    }
    // The signals of the page's instances with code, as their placements
    // wire them; in a repeat's row, with the row's place.
    let entries: Vec<(String, NameEntry)> = name_entries(page, "")?;
    let mut slots: Vec<CodeSlot> = Vec::new();
    code_slots(&entries, "", "", code, &mut slots);
    for slot in &slots {
        for (decl, wire) in wiring_of(page, slot.root, code) {
            if let Some(v) = wired_variant(page, wire, &decl, false) {
                add_variant(&mut list, v, "the page")?;
            }
        }
    }
    for rows in code_rows(page, code)? {
        for slot in &rows.slots {
            for (decl, wire) in wiring_of(page, slot.root, code) {
                if let Some(v) = wired_variant(page, wire, &decl, true) {
                    add_variant(&mut list, with_key(v, rows.takes_key), "the page")?;
                }
            }
        }
    }
    Ok(list)
}

/// The Rust pattern of an event that carries a value of `ty`, binding it
/// as `v`, and the expression that makes the variant's value from it.
fn value_from_event(ty: &str) -> Option<(&'static str, &'static str)> {
    match ty {
        "f64" => Some(("gogo_ui::EventKind::Change(gogo_ui::page::Value::VNum(v)) | gogo_ui::EventKind::Edit(gogo_ui::page::Value::VNum(v))", "*v as f64")),
        "f32" => Some(("gogo_ui::EventKind::Change(gogo_ui::page::Value::VNum(v)) | gogo_ui::EventKind::Edit(gogo_ui::page::Value::VNum(v))", "*v")),
        "bool" => Some(("gogo_ui::EventKind::Change(gogo_ui::page::Value::VBool(v)) | gogo_ui::EventKind::Edit(gogo_ui::page::Value::VBool(v))", "*v")),
        "gogo_ui::LinkId" => Some(("gogo_ui::EventKind::RunActivate(v)", "*v")),
        "gogo_ui::TaskToggle" => Some(("gogo_ui::EventKind::TaskToggle(v)", "*v")),
        "usize" => Some(("gogo_ui::EventKind::Reorder(v)", "*v")),
        "gogo_ui::PointEpx" => Some(("gogo_ui::EventKind::DragOut(v)", "*v")),
        _ => None,
    }
}

/// The Rust pattern of a choice's change, binding the picked Radio's
/// place as `place`.
const PICK_PATTERN: &str = "gogo_ui::EventKind::Change(gogo_ui::page::Value::VPick(place))";

/// Whether variant `h` is made from the value an event carries: a
/// number, a bool, a choice's pick, or the arrangement a flip landed in
/// (`TAKES_VALUE`).
fn takes_value(h: &HandlerVariant) -> bool {
    h.from_event && h.is_of_no_place() && (h.is_pick || h.arrangement_trait.is_some() || h.ty.as_deref().is_some_and(|t| value_from_event(t).is_some()))
}

/// The Rust pattern of a flip that has landed, binding the arrangement's
/// id as `id`.
const ARRANGEMENT_PATTERN: &str = "gogo_ui::EventKind::ArrangementSettled(id)";

/// The arms of `from_event` for the variants of `list` that carry a
/// value an event gives: `"name" => match kind { … }`.
fn from_event_arms(list: &[HandlerVariant], enum_name: &str, indent: &str) -> String {
    let mut s = String::new();
    for h in list.iter().filter(|h| h.from_event && h.is_of_no_place()) {
        let Some(ty) = &h.ty else { continue };
        if h.is_pick {
            s.push_str(&format!("{indent}{:?} => match kind {{\n{indent}    {PICK_PATTERN} => <{ty} as gogo_ui::PickName>::from_place(*place).map({enum_name}::{}),\n{indent}    _ => None,\n{indent}}},\n", h.name, h.variant()));
            continue;
        }
        if let Some(from_id) = h.arrangement_trait {
            s.push_str(&format!("{indent}{:?} => match kind {{\n{indent}    {ARRANGEMENT_PATTERN} => Some({enum_name}::{}(<{ty} as {from_id}>::from_id(*id))),\n{indent}    _ => None,\n{indent}}},\n", h.name, h.variant()));
            continue;
        }
        let Some((pattern, made)) = value_from_event(ty) else { continue };
        s.push_str(&format!("{indent}{:?} => match kind {{
{indent}    {pattern} => Some({enum_name}::{}({made})),
{indent}    _ => None,
{indent}}},
", h.name, h.variant()));
    }
    s
}

/// The arms of `from_row_event` for the variants of `list` an event on a
/// node in a repeat's row makes: `"name" => Some(E::V(row))`, or with the
/// value the event carries.
fn from_row_event_arms(list: &[HandlerVariant], enum_name: &str, indent: &str) -> String {
    let mut s = String::new();
    for h in list.iter().filter(|h| h.from_event && h.in_row) {
        match &h.ty {
            None => s.push_str(&format!("{indent}{:?} => Some({enum_name}::{}(row)),\n", h.name, h.variant())),
            Some(ty) if h.is_pick => {
                s.push_str(&format!("{indent}{:?} => match kind {{\n{indent}    {PICK_PATTERN} => <{ty} as gogo_ui::PickName>::from_place(*place).map(|pick| {enum_name}::{}(row, pick)),\n{indent}    _ => None,\n{indent}}},\n", h.name, h.variant()));
            }
            Some(ty) => {
                let Some((pattern, made)) = value_from_event(ty) else { continue };
                s.push_str(&format!("{indent}{:?} => match kind {{\n{indent}    {pattern} => Some({enum_name}::{}(row, {made})),\n{indent}    _ => None,\n{indent}}},\n", h.name, h.variant()));
            }
        }
    }
    s
}

/// The arms of `from_tab_event` for the variants of `list` that carry a
/// tab: `"name" => <Tab as TabName>::from_tab(tab_place, tab_key).map(E::V)`,
/// or with the value the event carries after the tab.
fn from_tab_event_arms(list: &[HandlerVariant], enum_name: &str, indent: &str) -> String {
    let mut s = String::new();
    for h in list.iter().filter(|h| h.from_event) {
        let Some(tab) = &h.tab else { continue };
        let made: String = format!("<{tab} as gogo_ui::TabName>::from_tab(tab_place, tab_key)");
        match &h.ty {
            None => s.push_str(&format!("{indent}{:?} => {made}.map({enum_name}::{}),\n", h.name, h.variant())),
            Some(ty) if h.is_pick => {
                s.push_str(&format!("{indent}{:?} => match kind {{\n{indent}    {PICK_PATTERN} => {made}.zip(<{ty} as gogo_ui::PickName>::from_place(*place)).map(|(tab, pick)| {enum_name}::{}(tab, pick)),\n{indent}    _ => None,\n{indent}}},\n", h.name, h.variant()));
            }
            Some(ty) => {
                let Some((pattern, value)) = value_from_event(ty) else { continue };
                s.push_str(&format!("{indent}{:?} => match kind {{\n{indent}    {pattern} => {made}.map(|tab| {enum_name}::{}(tab, {value})),\n{indent}    _ => None,\n{indent}}},\n", h.name, h.variant()));
            }
        }
    }
    s
}

/// The arms of `from_key_event` for the variants of `list` that carry a
/// row's key: `"name" => Some(E::V(key))`, or with the value the
/// event carries after the key.
fn from_key_event_arms(list: &[HandlerVariant], enum_name: &str, indent: &str) -> String {
    let mut s = String::new();
    for h in list.iter().filter(|h| h.from_event && h.takes_key) {
        match &h.ty {
            None => s.push_str(&format!("{indent}{:?} => Some({enum_name}::{}(key)),\n", h.name, h.variant())),
            Some(ty) if h.is_pick => {
                s.push_str(&format!("{indent}{:?} => match kind {{\n{indent}    {PICK_PATTERN} => <{ty} as gogo_ui::PickName>::from_place(*place).map(|pick| {enum_name}::{}(key, pick)),\n{indent}    _ => None,\n{indent}}},\n", h.name, h.variant()));
            }
            Some(ty) => {
                let Some((pattern, made)) = value_from_event(ty) else { continue };
                // A row's `on:open=` carries its new side, as a Check's
                // change in the row carries its own.
                let opened: &str = if ty == "bool" { " | gogo_ui::EventKind::Open(v)" } else { "" };
                s.push_str(&format!("{indent}{:?} => match kind {{\n{indent}    {pattern}{opened} => Some({enum_name}::{}(key, {made})),\n{indent}    _ => None,\n{indent}}},\n", h.name, h.variant()));
            }
        }
    }
    s
}

/// The arms of `from_text_event` for the variants of `list` written in a
/// Document's `template`: `("name", TextPlace::CodeBlock(code)) =>
/// Some(E::V(code))`, or with the value the event carries after the block.
fn from_text_event_arms(list: &[HandlerVariant], enum_name: &str, indent: &str) -> String {
    let mut s = String::new();
    for h in list.iter().filter(|h| h.from_event) {
        let place: &str = match h.of_text {
            Some(TemplateOf::CodeBlock) => "gogo_ui::TextPlace::CodeBlock(about)",
            Some(TemplateOf::Bullet) => "gogo_ui::TextPlace::Bullet(about)",
            None => continue,
        };
        match &h.ty {
            None => s.push_str(&format!("{indent}({:?}, {place}) => Some({enum_name}::{}(about)),\n", h.name, h.variant())),
            Some(ty) if h.is_pick => {
                s.push_str(&format!("{indent}({:?}, {place}) => match kind {{\n{indent}    {PICK_PATTERN} => <{ty} as gogo_ui::PickName>::from_place(*place).map(|pick| {enum_name}::{}(about, pick)),\n{indent}    _ => None,\n{indent}}},\n", h.name, h.variant()));
            }
            Some(ty) => {
                let Some((pattern, made)) = value_from_event(ty) else { continue };
                s.push_str(&format!("{indent}({:?}, {place}) => match kind {{\n{indent}    {pattern} => Some({enum_name}::{}(about, {made})),\n{indent}    _ => None,\n{indent}}},\n", h.name, h.variant()));
            }
        }
    }
    s
}

/// The handler names of `list` written in a Document's `template`, as a Rust
/// slice (`TAKES_TEXT_PLACE`).
fn text_place_names(list: &[HandlerVariant]) -> Vec<String> {
    list.iter().filter(|h| h.from_event && h.of_text.is_some()).map(|h| format!("{:?}", h.name)).collect()
}

/// The handler names of `list` that carry a row's key, as a Rust
/// slice (`TAKES_KEY`).
fn key_names(list: &[HandlerVariant]) -> Vec<String> {
    list.iter().filter(|h| h.from_event && h.takes_key).map(|h| format!("{:?}", h.name)).collect()
}

/// The handler names of `list` that carry a tab, as a Rust slice
/// (`TAKES_TAB`).
fn tab_names(list: &[HandlerVariant]) -> Vec<String> {
    list.iter().filter(|h| h.from_event && h.tab.is_some()).map(|h| format!("{:?}", h.name)).collect()
}

/// The handler names of `list` written in a repeat's row, as a Rust
/// slice (`TAKES_ROW`).
fn row_names(list: &[HandlerVariant]) -> Vec<String> {
    list.iter().filter(|h| h.from_event && h.in_row).map(|h| format!("{:?}", h.name)).collect()
}

/// `slice` for a table whose rows hold a `State`: a state a node
/// declares is written with its type's name.
///
/// Needed because the built module names `State::Custom` and
/// `Kind::Custom` both by the bare word, and the bare word then names
/// neither.
fn slice_with_states<T: std::fmt::Debug>(items: &[T]) -> String {
    slice(items).replace("Custom(StrId::new(", "State::Custom(StrId::new(")
}

/// `slice` for nodes: each says only what is not as in `Node::EMPTY`.
///
/// Needed because a page has hundreds of nodes, and most fields of each have
/// their usual value: without those the built page is a third shorter.
fn node_slice(nodes: &[Node]) -> String {
    let (usual, usual_placement) = (format!("{:?}", Node::EMPTY), format!("{:?}", Placement::DEFAULT));
    let one = |node: &Node| -> String {
        let mut fields: Vec<String> = other_fields(&format!("{:?}", Node { placement: Placement::DEFAULT, ..*node }), &usual);
        let placement: Vec<String> = other_fields(&format!("{:?}", node.placement), &usual_placement);
        if !placement.is_empty() {
            fields.push(format!("placement: Placement {{ {}, ..Placement::DEFAULT }}", placement.join(", ")));
        }
        fields.push("..Node::EMPTY".to_string());
        format!("Node {{ {} }}", fields.join(", "))
    };
    format!("&[{}]", nodes.iter().map(one).collect::<Vec<_>>().join(", "))
}

/// The fields of a struct that are not as in `usual`, each with its name. Both
/// as `Debug` writes them: `Name { a: 1, b: Some(2) }`.
fn other_fields(value: &str, usual: &str) -> Vec<String> {
    fields_of(value).into_iter().zip(fields_of(usual)).filter(|(own, usual)| own != usual).map(|(own, _)| own.to_string()).collect()
}

fn fields_of(value: &str) -> Vec<&str> {
    let inside: &str = value.split_once('{').and_then(|(_, rest)| rest.rsplit_once('}')).map_or("", |(inside, _)| inside);
    let mut depth: i32 = 0;
    let is_between = |one: char| {
        depth += i32::from(matches!(one, '(' | '[' | '{')) - i32::from(matches!(one, ')' | ']' | '}'));
        one == ',' && depth == 0
    };
    inside.split(is_between).map(str::trim).filter(|field| !field.is_empty()).collect()
}

fn slice<T: std::fmt::Debug>(items: &[T]) -> String {
    let mut s = String::from("&[");
    for (i, it) in items.iter().enumerate() {
        if i > 0 {
            s.push_str(", ");
        }
        s.push_str(&format!("{it:?}"));
    }
    s.push(']');
    s
}

/// The page's theme values as code: `enum Theme` (one variant per `$name`
/// the page sees — its own and its `uses` files'; the discriminant is the
/// name's string id) — `Runtime::theme_color(page, Theme::Accent)` cannot
/// name a value the page lacks.
fn emit_theme(page: &Page, out: &mut String) {
    let mut names: Vec<StrId> = Vec::new();
    for t in &page.theme {
        if !names.contains(&t.name) {
            names.push(t.name);
        }
    }
    if names.is_empty() {
        return;
    }
    out.push_str("    /// The page's theme values (`$name = value`), for `Runtime::theme_color`.\n");
    out.push_str("    #[allow(clippy::enum_variant_names, non_camel_case_types, dead_code)]\n    #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n    #[repr(u32)]\n    pub enum Theme {\n");
    for n in &names {
        out.push_str(&format!("        {} = {},\n", key_variant(page.str(*n)), n.index()));
    }
    out.push_str("    }\n\n");
    out.push_str("    impl gogo_ui::ThemeName for Theme {\n        fn id(self) -> gogo_ui::StrId {\n            gogo_ui::StrId::from_index(self as usize)\n        }\n    }\n\n");
}

/// The page's styles that give text a format as code: `enum TextStyle`
/// (one variant per style, `#[repr(u32)]` = the name's string id), for
/// `Runtime::style_format`.
///
/// Needed so code names a style the page has: a renamed style is a
/// rustc error, not a format that silently falls back to the label's.
fn emit_text_styles(page: &Page, out: &mut String) {
    if page.style_formats.is_empty() {
        return;
    }
    out.push_str("    /// The page's styles that give text a format, for `Runtime::style_format`.\n");
    out.push_str("    #[allow(clippy::enum_variant_names, non_camel_case_types, dead_code)]\n    #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n    #[repr(u32)]\n    pub enum TextStyle {\n");
    for style in page.style_formats.iter() {
        out.push_str(&format!("        {} = {},\n", key_variant(page.str(style.name)), style.name.index()));
    }
    out.push_str("    }\n\n");
    out.push_str("    impl gogo_ui::TextStyleName for TextStyle {\n        fn id(self) -> gogo_ui::StrId {\n            gogo_ui::StrId::from_index(self as usize)\n        }\n    }\n\n");
}

/// The page's arrangements as code: `enum Arrangement` (one variant per
/// declared name, `#[repr(u32)]` = the index `when <name>` poses match),
/// plus `Base` (the rest pose) — `Runtime::go(Arrangement::Wide)` cannot
/// name a pose the page lacks (GPAR27).
fn emit_arrangements(page: &Page, out: &mut String) {
    if page.arrangements.is_empty() {
        return;
    }
    out.push_str("    /// The page's declared arrangements; `Base` is the rest pose.\n");
    out.push_str("    #[allow(clippy::enum_variant_names, non_camel_case_types, dead_code)]\n    #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n    #[repr(u32)]\n    pub enum Arrangement {\n");
    for (i, a) in page.arrangements.iter().enumerate() {
        out.push_str(&format!("        {} = {i},\n", key_variant(page.str(*a))));
    }
    out.push_str(&format!("        Base = {},\n", u32::MAX));
    out.push_str("    }\n\n");
    out.push_str("    impl gogo_ui::ArrangementName for Arrangement {\n        fn id(self) -> gogo_ui::ArrangementId {\n            gogo_ui::ArrangementId::new(self as u32)\n        }\n\n        fn from_id(id: gogo_ui::ArrangementId) -> Arrangement {\n            match id.index() {\n");
    for (i, a) in page.arrangements.iter().enumerate() {
        out.push_str(&format!("                {i} => Arrangement::{},\n", key_variant(page.str(*a))));
    }
    out.push_str("                _ => Arrangement::Base,\n            }\n        }\n    }\n\n");
}

/// The page's own anims as code: `enum Anim` (one variant per `anim` the
/// file declares at page level, `#[repr(u32)]` = the name's string id)
/// plus the `AnimName` impl — `Runtime::play(page, Anim::Appear, …)`
/// cannot misspell, and nothing interns the name per frame. A widget's
/// anims (`inst/anim`) have their own enum, `<Widget>Anim`
/// (`widget_anims`), and are not listed. `Err` when two names spell one variant (`fadeIn` / `fade_in`).
fn emit_anims(page: &Page, out: &mut String) -> Result<(), String> {
    let mut names: Vec<(String, StrId)> = Vec::new();
    for h in &page.anim_heads {
        let name = page.str(h.anim);
        if name.contains('/') || names.iter().any(|(n, _)| n == name) {
            continue;
        }
        names.push((name.to_string(), h.anim));
    }
    if names.is_empty() {
        return Ok(());
    }
    let mut variants: Vec<String> = Vec::with_capacity(names.len());
    for (name, _) in &names {
        let v = key_variant(name);
        if let Some(j) = variants.iter().position(|x| *x == v) {
            return Err(format!("anims `{}` and `{name}` both become `Anim::{v}` — rename one\n", names[j].0));
        }
        variants.push(v);
    }
    out.push_str("    /// The page's declared anims — `Runtime::play` / `stop` / `is_playing` take one.\n");
    out.push_str("    #[allow(clippy::enum_variant_names, non_camel_case_types, dead_code)]\n    #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n    #[repr(u32)]\n    pub enum Anim {\n");
    for ((_, id), v) in names.iter().zip(&variants) {
        out.push_str(&format!("        {v} = {},\n", id.index()));
    }
    out.push_str("    }\n\n");
    out.push_str("    impl gogo_ui::AnimName for Anim {\n        fn id(self) -> gogo_ui::StrId {\n            gogo_ui::StrId::new(self as u32)\n        }\n    }\n\n");
    Ok(())
}

/// The `page_transition` blocks a file writes as code, for the module
/// of that file: `enum PageTransition`, one variant per block, plus the
/// `PageTransitionName` impl that says each one's name. So
/// `Runtime::set_page_transition(&mut page, PageTransition::Feather)` cannot
/// misspell, and one value names the block on every page whose file
/// uses that file. `names`: the blocks, as the file writes them.
/// Nothing for a file with no block. `Err` when two names spell one
/// variant.
pub(crate) fn page_transition_enum(names: &[&str]) -> Result<String, String> {
    let mut out = String::new();
    if names.is_empty() {
        return Ok(out);
    }
    let mut variants: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        let variant: String = key_variant(name);
        if let Some(other) = variants.iter().position(|known| *known == variant) {
            return Err(format!("page_transitions `{}` and `{name}` both become `PageTransition::{variant}` — rename one\n", names[other]));
        }
        variants.push(variant);
    }
    out.push_str("    /// The `page_transition` blocks this file writes — `Runtime::set_page_transition` takes one.\n");
    out.push_str("    #[allow(clippy::enum_variant_names, non_camel_case_types, dead_code)]\n    #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n    pub enum PageTransition {\n");
    for variant in &variants {
        out.push_str(&format!("        {variant},\n"));
    }
    out.push_str("    }\n\n");
    out.push_str("    impl gogo_ui::PageTransitionName for PageTransition {\n        fn name(self) -> &'static str {\n            match self {\n");
    for (name, variant) in names.iter().zip(&variants) {
        out.push_str(&format!("                PageTransition::{variant} => {name:?},\n"));
    }
    out.push_str("            }\n        }\n    }\n\n");
    Ok(out)
}

/// `page_transition_enum` of the blocks page's own file writes.
/// `files`: the file each block of `Page::page_transitions` is written
/// in (`Compiled::page_transition_files`); a block past its end counts
/// as the page's own, so a page emitted by itself names every block it
/// sees.
fn emit_page_transitions(page: &Page, files: &[String], out: &mut String) -> Result<(), String> {
    let own: Vec<&str> = page.page_transitions.iter().enumerate().filter(|(at, _)| files.get(*at).is_none_or(String::is_empty)).map(|(_, transition)| page.str(transition.name)).collect();
    out.push_str(&page_transition_enum(&own)?);
    Ok(())
}

/// One entry of a `Names` struct: a plain named node, a `Surface` (typed
/// by its `draw=`), or a widget instance (its own struct,
/// `<Widget>Names`).
#[derive(Clone, Debug, PartialEq)]
pub enum NameEntry {
    Node(NodeId),
    /// Needed so code that fills a Surface another way than its file
    /// says does not compile: `Runtime::set_picture` takes a
    /// `PictureSurface`, and the name of a `draw=commands` one is none.
    Surface(NodeId, SurfaceDraw),
    Instance { root: NodeId, widget: String, body: Vec<(String, NameEntry)> },
    /// A `repeat`, typed `gogo_ui::RepeatNames<Row>`.
    ///
    /// Needed so code names a row's parts by field
    /// (`NAMES.rows.at(root).note`), on a page and in a widget's own
    /// code alike: the repeat carries its hidden template's names.
    Repeat { node: NodeId, row: Box<RowShape> },
    /// A `ChildPage` box of a page's own file whose line names its
    /// page's file, with that file's module: typed
    /// `gogo_ui::ChildPageBox<super::<module>::Handler>`.
    ///
    /// Needed so code that sets a page of another file into the box
    /// does not compile.
    ChildPage(NodeId, String),
    /// A named `choice`, typed `gogo_ui::Choice<Pick, N>`: its radios in
    /// the order the file writes them. A `DropDown` is typed
    /// `gogo_ui::DropDown<Pick, N>`, which is its box too.
    ///
    /// Needed so code writes a pick by the choice's enum
    /// (`rt.pick(self.names.mode, PaintModeRowMode::Rainbow)`), and the
    /// build writes that enum once per widget.
    Choice(Box<ChoiceShape>),
    /// A `Tabs`, typed `gogo_ui::TabsName<Tab>` by the enum of its tabs.
    ///
    /// Needed so code picks a tab by that `Tabs`' own enum
    /// (`rt.pick_tab(&page, NAMES.tabs, &Tab::Home)`): a tab of another
    /// `Tabs` does not compile.
    Tabs(Box<TabsShape>),
}

/// What a `Tabs` gives its page's names: its node, and the enum of its
/// tabs.
#[derive(Clone, Debug, PartialEq)]
pub struct TabsShape {
    pub node: NodeId,
    /// The widget whose body holds it; empty on a page.
    pub owner: String,
    /// It is that widget's whole body: its node is the copy's root.
    pub is_root: bool,
    /// The `Tabs`' name as the file writes it (`tabs`).
    pub name: String,
    /// The enum of its tabs as a page's module writes it (`Tab`,
    /// `super::FrameTab`): `enum_of`.
    pub tab: String,
    /// It is a `Dock`, and its lines are `Pane`s.
    pub is_dock: bool,
    /// One per `Tab` line, in the order the file writes them: the
    /// variant (`Home`), the line's name (`home`), and whether the line
    /// is its `repeat`'s (its variant holds the row's key).
    pub lines: Vec<(String, String, bool)>,
}

/// What a named `choice` gives its level's names, a `DropDown`'s too.
#[derive(Clone, Debug, PartialEq)]
pub struct ChoiceShape {
    /// The pick enum as a page's module writes it
    /// (`super::PaintModeRowMode`, `Size`): `pick_type`.
    pub pick: String,
    /// The widget whose body holds the choice; empty on a page.
    pub owner: String,
    /// The choice's name as the file writes it (`mode`).
    pub name: String,
    /// The radios, by place.
    pub radios: Vec<NodeId>,
    /// Each Radio's name under the level (`color`), by place: what
    /// `bind` finds it by.
    pub locals: Vec<String>,
    /// Each Radio's variant (`Color`), by place.
    pub variants: Vec<String>,
    /// The box of the `DropDown` whose rows its radios are.
    pub drop_down: Option<NodeId>,
    /// That box is the root of a widget's body: it has the name of the line
    /// that places the widget, not the choice's.
    pub is_root: bool,
}

/// The names of one row of a `repeat`, read from its hidden template.
#[derive(Clone, Debug, PartialEq)]
pub enum RowShape {
    /// A row that is a widget: that widget's names (an `Instance`).
    Widget(NameEntry),
    /// Any other row: the build's `<Repeat>Slot` struct, its root and its
    /// named parts. `ty` is the struct as a page's module writes it:
    /// `RowsSlot` beside the page's names, `super::FontListPreviewsSlot`
    /// for a repeat in a widget's body (one struct for the build, beside
    /// `<Widget>Names`).
    Slot { ty: String, root: NameEntry, parts: Vec<(String, NameEntry)> },
}

/// The entry of a plain node: a `Surface` by its `draw=`, any other
/// node by its id.
fn node_entry(page: &Page, id: NodeId) -> NameEntry {
    match SurfaceDraw::of(page, id) {
        Some(draw) => NameEntry::Surface(id, draw),
        None => NameEntry::Node(id),
    }
}

/// The names of the `Tabs` at `tabs`: its `Tab` lines by place.
///
/// Returns `Err` when two lines spell one variant (`fileOpen` /
/// `file_open`).
fn tabs_shape(page: &Page, tabs: NodeId) -> Result<TabsShape, String> {
    let (owner, name): (&str, &str) = tabs_home(page, tabs);
    let mut by_place: Vec<(u16, NodeId)> = page.nodes.iter().enumerate().filter(|(i, n)| n.kind == Kind::Tab && tabs_above(page, NodeId::from_index(*i)) == Some(tabs)).map(|(i, n)| (n.choice_place, NodeId::from_index(i))).collect();
    by_place.sort_by_key(|(place, _)| *place);
    let mut shape = TabsShape { node: tabs, owner: owner.to_string(), is_root: page.nodes[tabs].widget != NO_STR, name: name.to_string(), tab: enum_of(page, tabs), is_dock: page.nodes[tabs].kind == Kind::Dock, lines: Vec::new() };
    for (_, tab) in by_place {
        // A pane's tab has the pane's name.
        let parent: NodeId = page.declared_parent(tab);
        let tab: NodeId = if shape.is_dock && parent != NO_NODE { parent } else { tab };
        let local: String = local_name(page, tab);
        let variant: String = key_variant(&local);
        if let Some((_, other, _)) = shape.lines.iter().find(|(v, ..)| *v == variant) {
            return Err(format!("`{} {name}`: {} `{other}` and `{local}` both become `{}::{variant}` — rename one\n", if shape.is_dock { "Dock" } else { "Tabs" }, if shape.is_dock { "panes" } else { "tabs" }, shape.tab));
        }
        let is_repeated: bool = page.repeats.iter().any(|r| r.template == tab);
        shape.lines.push((variant, local, is_repeated));
    }
    Ok(shape)
}

/// The enum of a `Tabs`' tabs and its `TabName` impl. `indent` is the
/// module nesting.
///
/// Needed so a tab is read (the handler of `on:change=`, of `on:close=`,
/// of a line inside a tab) and written (`Runtime::pick_tab`) as a
/// variant the Rust compiler checks: a tab the code does not name, or a
/// name the file lost, stops the build.
fn tabs_enum(shape: &TabsShape, indent: &str) -> String {
    let tab: String = plain_type(&shape.tab);
    let e: &str = &tab;
    let whose: String = if shape.owner.is_empty() { "the page's".to_string() } else { format!("widget `{}`'s", shape.owner) };
    // A `Tabs` with no `repeat` has no key to hold: its enum is `Copy`.
    let derive: &str = if shape.lines.iter().any(|(.., is_repeated)| *is_repeated) { "Clone, Debug, PartialEq, Eq, Hash" } else { "Clone, Copy, Debug, PartialEq, Eq, Hash" };
    let says: String = if shape.is_dock { format!("The panes of {whose} `Dock {}`: one per `Pane` line, in the order the file writes them; a `repeat`'s holds its item's key.", shape.name) } else { format!("The tabs of {whose} `Tabs {}`: one per `Tab` line, in the order the file writes them; the `repeat`'s holds its row's key.", shape.name) };
    let mut s = format!("{indent}/// {says}\n{indent}#[allow(clippy::enum_variant_names, non_camel_case_types, dead_code)]\n{indent}#[derive({derive})]\n{indent}pub enum {e} {{\n");
    for (variant, _, is_repeated) in &shape.lines {
        s.push_str(&if *is_repeated { format!("{indent}    {variant}(gogo_ui::ItemKey),\n") } else { format!("{indent}    {variant},\n") });
    }
    s.push_str(&format!("{indent}}}\n\n{indent}impl gogo_ui::TabName for {e} {{\n{indent}    fn place(&self) -> u16 {{\n{indent}        match self {{\n"));
    for (place, (variant, _, is_repeated)) in shape.lines.iter().enumerate() {
        s.push_str(&format!("{indent}            {e}::{variant}{} => {place},\n", if *is_repeated { "(_)" } else { "" }));
    }
    s.push_str(&format!("{indent}        }}\n{indent}    }}\n\n{indent}    fn key(&self) -> Option<&gogo_ui::ItemKey> {{\n{indent}        match self {{\n"));
    for (variant, _, is_repeated) in &shape.lines {
        if *is_repeated {
            s.push_str(&format!("{indent}            {e}::{variant}(key) => Some(key),\n"));
        }
    }
    if shape.lines.iter().any(|(.., is_repeated)| !*is_repeated) {
        s.push_str(&format!("{indent}            _ => None,\n"));
    }
    s.push_str(&format!("{indent}        }}\n{indent}    }}\n\n{indent}    #[allow(unused_variables)]\n{indent}    fn from_tab(place: u16, key: Option<gogo_ui::ItemKey>) -> Option<{e}> {{\n{indent}        match place {{\n"));
    for (place, (variant, _, is_repeated)) in shape.lines.iter().enumerate() {
        s.push_str(&if *is_repeated { format!("{indent}            {place} => key.map({e}::{variant}),\n") } else { format!("{indent}            {place} => Some({e}::{variant}),\n") });
    }
    s.push_str(&format!("{indent}            _ => None,\n{indent}        }}\n{indent}    }}\n{indent}}}\n\n"));
    s
}

/// The module of the page a `ChildPage` box takes: its `page=` file's
/// name with no ending, as `build_pages` names a page's module. `None`
/// for any other node, and for a box that names no file.
fn child_page_module(page: &Page, id: NodeId) -> Option<String> {
    if page.nodes[id.index()].kind != Kind::ChildPage {
        return None;
    }
    match page.prop(id, PropKey::PageFile)? {
        Value::VText { text, .. } => Some(page.str(text).strip_suffix(".gogo")?.replace('-', "_")),
        _ => None,
    }
}

/// The signals of the page in module `module`, as `pages` lists them.
fn page_signals_in<'a>(pages: &'a [(String, Vec<SignalDecl>)], module: &str) -> &'a [SignalDecl] {
    pages.iter().find(|(m, _)| m == module).map(|(_, signals)| signals.as_slice()).unwrap_or(&[])
}

/// The Rust source of a page's signal enum: `Signal`, from the `signal`
/// lines of its `page` block.
fn page_signal_enum(signals: &[SignalDecl]) -> String {
    let mut s = String::from("    /// What the page tells the page it is a child page of, as the `signal` lines of its `page` block declare: the page's code raises one with `host.emit(Signal::…)`, and `on:<signal>=` on the `ChildPage` line that names this file wires it.\n    #[allow(dead_code)]\n    #[derive(Clone, Debug, PartialEq)]\n    pub enum Signal {\n");
    for decl in signals {
        match &decl.ty {
            None => s.push_str(&format!("        {},\n", key_variant(&decl.name))),
            Some(ty) => s.push_str(&format!("        {}({ty}),\n", key_variant(&decl.name))),
        }
    }
    s.push_str("    }\n\n");
    s
}

/// The Rust source that has a page's code say whether what it draws changed:
/// the trait `SurfaceChanges`, one function for each `Surface draw=gpu` of the
/// file, and `gogo_ui::SurfacesOf` of the page's `Handler`, which asks it. A page
/// with no such Surface gets the second alone, which asks nothing.
///
/// Needed so a page that leaves one out does not build: a renderer repaints
/// only what changed, and cannot see what code draws.
///
/// A Surface in a `repeat`'s row, or with no name, is asked for by
/// `has_other_surface_changed`, which gets the Surface: no one name is its own.
///
/// Returns an error when two Surfaces would share a function.
fn surface_changes(page: &Page, module: &str) -> Result<String, String> {
    // (function, name as the file's path, node) of each Surface with a name of
    // its own, by the line that writes it.
    let mut named: Vec<(String, &str, NodeId)> = Vec::new();
    let mut has_others: bool = false;
    for index in 0..page.nodes.len() {
        let node: NodeId = NodeId::from_index(index);
        if SurfaceDraw::of(page, node) != Some(SurfaceDraw::Gpu) {
            continue;
        }
        let path: &str = if page.nodes[node].name == NO_STR { "" } else { page.str(page.nodes[node].name) };
        if path.is_empty() || path.contains('#') || in_repeat_row(page, node, NO_NODE) {
            has_others = true;
            continue;
        }
        let function: String = format!("has_{}_changed", path.split('/').map(snake_case).collect::<Vec<_>>().join("_"));
        if let Some((_, other, _)) = named.iter().find(|(taken, ..)| *taken == function) {
            return Err(format!("`Surface {path}` and `Surface {other}` would both be asked by `SurfaceChanges::{function}` — rename one\n"));
        }
        named.push((function, path, node));
    }
    if named.is_empty() && !has_others {
        return Ok(String::from("    impl<P, A> gogo_ui::SurfacesOf<P, A> for Handler {\n        fn has_changed(_page: &mut P, _app: &A, _surface: gogo_ui::GpuSurface) -> bool {\n            false\n        }\n    }\n\n"));
    }
    named.sort_by_key(|(_, _, node)| page.nodes[*node].line);
    let mut names: Vec<String> = named.iter().map(|(_, path, _)| format!("`{}`", path.replace('/', "."))).collect();
    if has_others {
        names.push(String::from("one in a row or with no name"));
    }
    let last: String = names.pop().expect("one at least");
    let names: String = if names.is_empty() { last } else { format!("{} and {last}", names.join(", ")) };
    let mut out: String = String::from("    /// Says whether what the page's code draws in a `Surface draw=gpu` of the file changed: asked once in each frame that shows the Surface. gogo repaints nothing there where the answer is `false`.\n");
    out.push_str(&format!("    #[diagnostic::on_unimplemented(\n        message = \"`{{Self}}` does not say when its Surfaces change: {names} of `{module}.gogo`\",\n        label = \"needs `impl ui::{module}::SurfaceChanges<{{A}}> for {{Self}}`\",\n        note = \"gogo cannot see what your code draws in a `Surface draw=gpu`. Answer `true` in a frame that draws something new, `false` where it draws the same: gogo then repaints nothing there\"\n    )]\n    pub trait SurfaceChanges<A> {{\n"));
    for (function, path, _) in &named {
        out.push_str(&format!("        /// True when your code draws something else in `{}` now than at the last call.\n        fn {function}(&mut self, app: &A) -> bool;\n", path.replace('/', ".")));
    }
    if has_others {
        out.push_str("        /// True when your code draws something else in `surface` now than at the last call: a Surface in a `repeat`'s row, or one the file gives no name.\n        fn has_other_surface_changed(&mut self, app: &A, surface: gogo_ui::GpuSurface) -> bool;\n");
    }
    out.push_str("    }\n\n    impl<A, P: SurfaceChanges<A>> gogo_ui::SurfacesOf<P, A> for Handler {\n        fn has_changed(page: &mut P, app: &A, surface: gogo_ui::GpuSurface) -> bool {\n");
    for (function, _, node) in &named {
        out.push_str(&format!("            if surface.node() == {node:?} {{\n                return page.{function}(app);\n            }}\n"));
    }
    out.push_str(if has_others { "            page.has_other_surface_changed(app, surface)\n" } else { "            true\n" });
    out.push_str("        }\n    }\n\n");
    Ok(out)
}

/// The wiring of a `ChildPage` box's signals, on a page: per box that
/// names its page's file and wires a signal of it, the box, that page's
/// module, and (signal, handler) for each wired signal.
fn child_page_wires(page: &Page, pages: &[(String, Vec<SignalDecl>)]) -> Vec<ChildPageWire> {
    let mut out: Vec<ChildPageWire> = Vec::new();
    for index in 0..page.nodes.len() {
        let id: NodeId = NodeId::from_index(index);
        let Some(module) = child_page_module(page, id) else { continue };
        let signals: &[SignalDecl] = page_signals_in(pages, &module);
        let mut wires: Vec<(SignalDecl, String)> = Vec::new();
        for h in handlers_on(page, id) {
            let Some(decl) = signals.iter().find(|s| s.name == page.str(h.event)) else { continue };
            if let Action::Named(name) = h.action {
                wires.push((decl.clone(), page.str(name).to_string()));
            }
        }
        if !wires.is_empty() {
            out.push(ChildPageWire { node: id, module, signals: wires });
        }
    }
    out
}

/// How a `ChildPage` line wires the signals of its page's file
/// (`child_page_wires`).
struct ChildPageWire {
    /// The `ChildPage` box.
    node: NodeId,
    /// That page's module.
    module: String,
    /// Each signal the line wires, with the handler it names.
    signals: Vec<(SignalDecl, String)>,
}

/// The wiring of the backdrop page's signals, on a page whose `backdrop`
/// line names that page's file (`Page::backdrop_page`): its module, and
/// (signal, handler) for each signal the line wires. The handlers sit on
/// the root (`compile::backdrop_signal_words`).
///
/// Returns `None` when the line wires none.
fn backdrop_wires(page: &Page, pages: &[(String, Vec<SignalDecl>)]) -> Option<(String, Vec<(SignalDecl, String)>)> {
    if page.backdrop_page == NO_STR || page.nodes.is_empty() {
        return None;
    }
    let module: String = page.str(page.backdrop_page).strip_suffix(".gogo")?.replace('-', "_");
    let signals: &[SignalDecl] = page_signals_in(pages, &module);
    let mut wires: Vec<(SignalDecl, String)> = Vec::new();
    for h in handlers_on(page, NodeId::new(0)) {
        let Some(decl) = signals.iter().find(|s| s.name == page.str(h.event)) else { continue };
        if let Action::Named(name) = h.action {
            wires.push((decl.clone(), page.str(name).to_string()));
        }
    }
    (!wires.is_empty()).then_some((module, wires))
}

/// The Rust source of `HandlerName::from_backdrop_signal` for a page
/// whose `backdrop` line wires `wires` of the page in `module`.
fn from_backdrop_signal_fn(module: &str, wires: &[(SignalDecl, String)]) -> String {
    let mut s = format!("\n        const HEARS_BACKDROP: bool = true;\n\n        fn from_backdrop_signal(signal: &dyn core::any::Any) -> Option<Handler> {{\n            match signal.downcast_ref::<super::{module}::Signal>()? {{\n");
    for (decl, handler) in wires {
        let variant: String = pascal_case(handler);
        match decl.ty {
            None => s.push_str(&format!("                super::{module}::Signal::{} => Some(Handler::{variant}),\n", key_variant(&decl.name))),
            Some(_) => s.push_str(&format!("                super::{module}::Signal::{}(value) => Some(Handler::{variant}(value.clone())),\n", key_variant(&decl.name))),
        }
    }
    s.push_str("                #[allow(unreachable_patterns)]\n                _ => None,\n            }\n        }\n");
    s
}

/// The Rust source of `HandlerName::from_child_page_signal` for a page
/// whose `ChildPage` lines wire `wires`.
fn from_child_page_signal_fn(wires: &[ChildPageWire]) -> String {
    let mut s = String::from("\n        const HEARS_CHILD_PAGES: bool = true;\n\n        fn from_child_page_signal(node: gogo_ui::NodeId, signal: &dyn core::any::Any) -> Option<Handler> {\n");
    for ChildPageWire { node, module, signals } in wires {
        s.push_str(&format!("            if node == gogo_ui::{node:?} {{\n                return match signal.downcast_ref::<super::{module}::Signal>()? {{\n"));
        for (decl, handler) in signals {
            let variant: String = pascal_case(handler);
            match decl.ty {
                None => s.push_str(&format!("                    super::{module}::Signal::{} => Some(Handler::{variant}),\n", key_variant(&decl.name))),
                Some(_) => s.push_str(&format!("                    super::{module}::Signal::{}(value) => Some(Handler::{variant}(value.clone())),\n", key_variant(&decl.name))),
            }
        }
        s.push_str("                    #[allow(unreachable_patterns)]\n                    _ => None,\n                };\n            }\n");
    }
    s.push_str("            None\n        }\n");
    s
}

/// The Rust type of a Surface's name, as written in a build's code.
fn surface_type(draw: SurfaceDraw) -> &'static str {
    match draw {
        SurfaceDraw::Picture => "gogo_ui::PictureSurface",
        SurfaceDraw::Commands => "gogo_ui::CommandSurface",
        SurfaceDraw::Gpu => "gogo_ui::GpuSurface",
    }
}

/// The Rust struct name for widget `SliderPhone`: `SliderPhoneNames`.
pub fn widget_struct(widget: &str) -> String {
    format!("{}Names", pascal_case(widget))
}

/// The Rust enum name for the arrangements of widget `CompactSwitch`:
/// `CompactSwitchArrangement`.
pub fn widget_arrangement_enum(widget: &str) -> String {
    format!("{}Arrangement", pascal_case(widget))
}

/// A widget's arrangements as code: `enum <Widget>Arrangement` (one
/// variant per `arrangement` line of the widget's body, `#[repr(u32)]` =
/// its place among them, plus `Base`), its `WidgetArrangementName` impl,
/// and the `HasArrangements` impl that ties the enum to
/// `<Widget>Names`.
///
/// Needed so `Runtime::go_in(&NAMES.restore_switch,
/// CompactSwitchArrangement::Option1)` cannot name an arrangement the
/// widget lacks, nor hand one widget's arrangement to another widget's
/// instance: both are rustc errors.
///
/// Returns `Err` when two names spell one variant (`fadeIn` /
/// `fade_in`), or a name spells `Base`.
fn widget_arrangements(widget: &str, names: &[String]) -> Result<String, String> {
    let enum_name: String = widget_arrangement_enum(widget);
    let mut variants: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        let variant: String = key_variant(name);
        if variant == "Base" {
            return Err(format!("widget `{widget}`: arrangement `{name}` becomes `{enum_name}::Base`, the name of the widget with no arrangement on — rename it\n"));
        }
        if let Some(at) = variants.iter().position(|v| *v == variant) {
            return Err(format!("widget `{widget}`: arrangements `{}` and `{name}` both become `{enum_name}::{variant}` — rename one\n", names[at]));
        }
        variants.push(variant);
    }
    let mut out = String::new();
    out.push_str(&format!("/// The arrangements `{widget}` declares; `Base` is an instance with none on. Each instance is in one of them on its own (`Runtime::go_in`).\n"));
    out.push_str(&format!("#[allow(clippy::enum_variant_names, non_camel_case_types, dead_code)]\n#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n#[repr(u32)]\npub enum {enum_name} {{\n"));
    for (at, variant) in variants.iter().enumerate() {
        out.push_str(&format!("    {variant} = {at},\n"));
    }
    out.push_str(&format!("    Base = {},\n}}\n\n", u32::MAX));
    out.push_str(&format!("impl gogo_ui::WidgetArrangementName for {enum_name} {{\n    fn id(self) -> gogo_ui::ArrangementId {{\n        gogo_ui::ArrangementId::new(self as u32)\n    }}\n\n    fn from_id(id: gogo_ui::ArrangementId) -> {enum_name} {{\n        match id.index() {{\n"));
    for (at, variant) in variants.iter().enumerate() {
        out.push_str(&format!("            {at} => {enum_name}::{variant},\n"));
    }
    out.push_str(&format!("            _ => {enum_name}::Base,\n        }}\n    }}\n}}\n\n"));
    out.push_str(&format!("impl gogo_ui::HasArrangements for {} {{\n    type Arrangement = {enum_name};\n\n    fn root(&self) -> NodeId {{\n        self.root\n    }}\n}}\n\n", widget_struct(widget)));
    Ok(out)
}

/// The Rust enum name for the anims of widget `CompactSwitch`:
/// `CompactSwitchAnim`.
pub fn widget_anim_enum(widget: &str) -> String {
    format!("{}Anim", pascal_case(widget))
}

/// A widget's anims as code: `enum <Widget>Anim` (one variant per `anim`
/// beside the widget's body, `#[repr(u32)]` = its place among them), its
/// `WidgetAnimName` impl, and the `HasAnims` impl that ties the enum to
/// `<Widget>Names`.
///
/// Needed so `Runtime::play_in(page, &NAMES.restore_switch,
/// CompactSwitchAnim::ToastFade, …)` cannot name an anim the widget
/// lacks, nor hand one widget's anim to another widget's instance: both
/// are rustc errors.
///
/// Returns `Err` when two names spell one variant (`fadeIn` /
/// `fade_in`).
fn widget_anims(widget: &str, names: &[String]) -> Result<String, String> {
    let enum_name: String = widget_anim_enum(widget);
    let mut variants: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        let variant: String = key_variant(name);
        if let Some(at) = variants.iter().position(|v| *v == variant) {
            return Err(format!("widget `{widget}`: anims `{}` and `{name}` both become `{enum_name}::{variant}` — rename one\n", names[at]));
        }
        variants.push(variant);
    }
    let mut out = String::new();
    out.push_str(&format!("/// The anims `{widget}` declares. Each instance plays its own copy (`Runtime::play_in`).\n"));
    out.push_str(&format!("#[allow(clippy::enum_variant_names, non_camel_case_types, dead_code)]\n#[derive(Clone, Copy, Debug, PartialEq, Eq)]\n#[repr(u32)]\npub enum {enum_name} {{\n"));
    for (at, variant) in variants.iter().enumerate() {
        out.push_str(&format!("    {variant} = {at},\n"));
    }
    out.push_str("}\n\n");
    out.push_str(&format!("impl gogo_ui::WidgetAnimName for {enum_name} {{\n    fn place(self) -> u32 {{\n        self as u32\n    }}\n}}\n\n"));
    out.push_str(&format!("impl gogo_ui::HasAnims for {} {{\n    type Anim = {enum_name};\n\n    fn root(&self) -> NodeId {{\n        self.root\n    }}\n}}\n\n", widget_struct(widget)));
    Ok(out)
}

/// The `Names` entries of the nodes directly under `prefix` (`""` = the
/// page level; `"inst"` = the body of widget instance `inst`): every named
/// node whose name is `prefix/x` with no further `/`, snake_cased; a
/// widget instance root becomes an `Instance` entry with its body
/// resolved the same way, and a repeat a `Repeat` entry with its row's
/// names. Unnamed instances (`#1/…`) have no entry: nothing in code can
/// address them stably. A repeat's rows (`list/item/…`) are no entries
/// of their own: the repeat's entry names them.
fn name_entries(page: &Page, prefix: &str) -> Result<Vec<(String, NameEntry)>, String> {
    let mut out: Vec<(String, NameEntry)> = Vec::new();
    for (i, n) in page.nodes.iter().enumerate() {
        if n.name == NO_STR {
            continue;
        }
        let full = page.str(n.name);
        let local = if prefix.is_empty() {
            full
        } else {
            match full.strip_prefix(prefix).and_then(|r| r.strip_prefix('/')) {
                Some(r) => r,
                None => continue,
            }
        };
        // `#1/…`: an unnamed instance; `save#2`: a copy the compiler made
        // for a box a sentence writes twice, which code reaches by `save`.
        if local.contains('/') || local.contains('#') || local.is_empty() {
            continue;
        }
        // A DropDown that reports its pick: the entry of its choice, which has
        // the same name, names its box too.
        if n.kind == Kind::DropDown && n.widget == NO_STR && page.choices.iter().any(|choice| choice.path == n.name) {
            continue;
        }
        let field = field_name(local);
        let id: NodeId = NodeId::from_index(i);
        let entry = if n.widget != NO_STR {
            instance_entry(page, id)?
        } else if matches!(n.kind, Kind::Tabs | Kind::Dock) {
            NameEntry::Tabs(Box::new(tabs_shape(page, id)?))
        } else if page.repeats.iter().any(|r| r.node == id) {
            NameEntry::Repeat { node: id, row: Box::new(row_shape(page, id)?) }
        } else if let (true, Some(module)) = (prefix.is_empty(), child_page_module(page, id)) {
            NameEntry::ChildPage(id, module)
        } else {
            node_entry(page, id)
        };
        if let Some((f, other)) = out.iter().find(|(f, _)| *f == field) {
            if *other != entry {
                return Err(format!("nodes `{full}` and another under `{prefix}` both become `NAMES.{f}` — rename one\n"));
            }
            continue;
        }
        out.push((field, entry));
    }
    // A named choice of this level: its radios, under the choice's name.
    for index in 0..page.choices.len() {
        let path: StrId = page.choices[index].path;
        if path == NO_STR {
            continue;
        }
        let full: &str = page.str(path);
        let local: &str = if prefix.is_empty() {
            full
        } else {
            match full.strip_prefix(prefix).and_then(|r| r.strip_prefix('/')) {
                Some(r) => r,
                None => continue,
            }
        };
        if local.contains('/') || local.is_empty() {
            continue;
        }
        let field: String = field_name(local);
        if out.iter().any(|(f, _)| *f == field) {
            return Err(format!("choice `{full}` and a node under `{prefix}` both become `NAMES.{field}` — rename one\n"));
        }
        out.push((field, NameEntry::Choice(Box::new(choice_shape(page, index, prefix)?))));
    }
    Ok(out)
}

/// The names of the named choice at `index` in `Page::choices`, its
/// radios named under `prefix` (the level that holds it).
///
/// Returns `Err` when two radios spell one variant (`fadeIn` /
/// `fade_in`).
fn choice_shape(page: &Page, index: usize, prefix: &str) -> Result<ChoiceShape, String> {
    let c: &crate::page::ChoiceGroup = &page.choices[index];
    let pick: String = pick_type(page, index).expect("a named choice");
    let mut by_place: Vec<(u16, NodeId)> = page.nodes.iter().enumerate().filter(|(_, n)| n.kind == Kind::Radio && usize::from(n.choice) == index).map(|(i, n)| (n.choice_place, NodeId::from_index(i))).collect();
    by_place.sort_by_key(|(place, _)| *place);
    let drop_down: Option<NodeId> = by_place.first().and_then(|(_, radio)| page.drop_downs.iter().find(|info| page.is_under(*radio, info.list))).map(|info| info.node);
    let mut shape = ChoiceShape { drop_down, is_root: drop_down.is_some_and(|node| page.nodes[node].widget != NO_STR), owner: repeat_owner(page, page.str(c.path)).map(|(w, _)| w.to_string()).unwrap_or_default(), name: page.str(c.name).to_string(), pick, radios: Vec::new(), locals: Vec::new(), variants: Vec::new() };
    for (_, radio) in by_place {
        let full: &str = page.str(page.nodes[radio].name);
        let local: &str = if prefix.is_empty() { full } else { full.strip_prefix(prefix).and_then(|r| r.strip_prefix('/')).unwrap_or(full) };
        let variant: String = key_variant(full.rsplit('/').next().unwrap_or(full));
        if let Some(at) = shape.variants.iter().position(|v| *v == variant) {
            return Err(format!("choice `{}`: Radios `{}` and `{local}` both become `{}::{variant}` — rename one\n", page.str(c.path), shape.locals[at], plain_type(&shape.pick)));
        }
        shape.radios.push(radio);
        shape.locals.push(local.to_string());
        shape.variants.push(variant);
    }
    Ok(shape)
}

/// A choice's pick enum: one variant per Radio, `#[repr(u16)]` = its
/// place, and its `PickName` impl. `doc` says whose choice it is;
/// `indent` is the module nesting.
///
/// Needed so a pick is read (the handler its change reaches) and written
/// (`Runtime::pick`) as a variant the Rust compiler checks: a radio the
/// code does not name, or a name the file lost, stops the build.
fn pick_enum(enum_name: &str, doc: &str, variants: &[String], indent: &str) -> String {
    let mut s = format!("{indent}/// The picks of {doc}: one per Radio, in the order the file writes them.\n{indent}#[allow(clippy::enum_variant_names, non_camel_case_types, dead_code)]\n{indent}#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\n{indent}#[repr(u16)]\n{indent}pub enum {enum_name} {{\n");
    for (place, variant) in variants.iter().enumerate() {
        s.push_str(&format!("{indent}    {variant} = {place},\n"));
    }
    s.push_str(&format!("{indent}}}\n\n{indent}impl gogo_ui::PickName for {enum_name} {{\n{indent}    fn place(self) -> u16 {{\n{indent}        self as u16\n{indent}    }}\n\n{indent}    fn from_place(place: u16) -> Option<{enum_name}> {{\n{indent}        match place {{\n"));
    for (place, variant) in variants.iter().enumerate() {
        s.push_str(&format!("{indent}            {place} => Some({enum_name}::{variant}),\n"));
    }
    s.push_str(&format!("{indent}            _ => None,\n{indent}        }}\n{indent}    }}\n{indent}}}\n\n"));
    s
}

/// The type names a page's module writes or uses beside its own pick
/// enums: a choice whose enum is one of them cannot be.
const PAGE_TYPE_NAMES: &[&str] = &["Handler", "Names", "Arrangement", "Anim", "Theme", "Widgets", "NodeId", "Signal", "SurfaceChanges"];

/// The suffixes of the types a build writes per widget
/// (`PaintModeRowNames`): a choice named one of them cannot be.
const WIDGET_TYPE_SUFFIXES: &[&str] = &["Names", "Signal", "Handler", "Arrangement", "Anim", "Widgets"];

/// The pick enums of a page's own choices (not in a widget's body):
/// the page level's, and those of its repeats' rows.
///
/// Returns `Err` when two choices make one enum, or a choice's enum is
/// the name of another type the page's module holds.
fn page_picks(entries: &[(String, NameEntry)], slot_types: &[String], out: &mut Vec<(String, String, Vec<String>)>) -> Result<(), String> {
    for (_, entry) in entries {
        match entry {
            NameEntry::Choice(shape) if shape.owner.is_empty() => {
                if PAGE_TYPE_NAMES.contains(&shape.pick.as_str()) || slot_types.contains(&shape.pick) {
                    return Err(format!("choice `{}`: its picks would be `{}`, a name the page's module already gives another type — rename the choice\n", shape.name, shape.pick));
                }
                if out.iter().any(|(name, ..)| *name == shape.pick) {
                    return Err(format!("two choices on the page make the enum `{}` (one is `choice {}`) — rename one\n", shape.pick, shape.name));
                }
                out.push((shape.pick.clone(), shape.name.clone(), shape.variants.clone()));
            }
            NameEntry::Repeat { row, .. } => {
                if let RowShape::Slot { parts, .. } = &**row {
                    page_picks(parts, slot_types, out)?;
                }
            }
            _ => {}
        }
    }
    Ok(())
}

/// The entry of widget instance `root`: its body's names under its own.
fn instance_entry(page: &Page, root: NodeId) -> Result<NameEntry, String> {
    let node: &Node = &page.nodes[root];
    let mut body = name_entries(page, page.str(node.name))?;
    // A `Tabs` or a `Dock` that is the whole body: `root` is a plain node,
    // and code picks its tabs by the name its line gives.
    if matches!(node.kind, Kind::Tabs | Kind::Dock) {
        let shape: TabsShape = tabs_shape(page, root)?;
        let field: String = field_name(&shape.name);
        if body.iter().any(|(f, _)| *f == field) {
            return Err(format!("widget `{}`: `{}` and a node in it both become the field `{field}` — rename one\n", shape.owner, shape.name));
        }
        body.insert(0, (field, NameEntry::Tabs(Box::new(shape))));
    }
    if body.iter().any(|(f, _)| f == "root") {
        return Err(format!("widget `{}`: a body node named `root` clashes with the instance's `root` field — rename it\n", page.str(node.widget)));
    }
    Ok(NameEntry::Instance { root, widget: page.str(node.widget).to_string(), body })
}

/// The hidden template `repeat`'s rows are cloned from.
fn template_of(page: &Page, repeat: NodeId) -> NodeId {
    page.repeats.iter().find(|r| r.node == repeat).map(|r| r.template).expect("a repeat has a template")
}

/// The names of one row of `repeat`, read from its hidden template: the
/// row widget's names, or the parts of the build's `<Repeat>Slot`.
fn row_shape(page: &Page, repeat: NodeId) -> Result<RowShape, String> {
    let template: NodeId = template_of(page, repeat);
    if page.nodes[template].widget != NO_STR {
        return Ok(RowShape::Widget(instance_entry(page, template)?));
    }
    let name: &str = page.str(page.nodes[repeat].name);
    let parts: Vec<(String, NameEntry)> = row_entries(page, repeat, &format!("{name}/item"))?;
    if parts.iter().any(|(f, _)| f == "root") {
        return Err(format!("repeat `{name}`: a template node named `root` clashes with the slot's `root` field — rename it\n"));
    }
    Ok(RowShape::Slot { ty: slot_type(page, name), root: node_entry(page, template), parts })
}

/// The type of a plain row's names, as a page's module writes it:
/// `<Repeat>Slot` beside the page's names (`ZoomListSlot` for `repeat
/// zoom/list`), `super::<Widget><Repeat>Slot` for a repeat in a widget's
/// body: one struct for the build, as `<Widget>Names` is.
fn slot_type(page: &Page, repeat_name: &str) -> String {
    match repeat_owner(page, repeat_name) {
        None => format!("{}Slot", pascal_case(&repeat_name.replace('/', "_"))),
        Some((widget, instance)) => format!("super::{}{}Slot", pascal_case(widget), pascal_case(&repeat_name[instance.len() + 1..].replace('/', "_"))),
    }
}

/// The innermost widget instance whose body holds the node named `name`:
/// the widget and the instance's full name. `None` at a page's own level.
fn repeat_owner<'p>(page: &'p Page, name: &str) -> Option<(&'p str, &'p str)> {
    let mut end: usize = name.len();
    while let Some(cut) = name[..end].rfind('/') {
        if let Some(id) = page.find(&name[..cut]) {
            let node: &Node = &page.nodes[id];
            if node.widget != NO_STR {
                return Some((page.str(node.widget), page.str(node.name)));
            }
        }
        end = cut;
    }
    None
}

/// The type of a row's names, as a page's module writes it.
fn row_type(row: &RowShape) -> String {
    match row {
        RowShape::Widget(e) => entry_type(e),
        RowShape::Slot { ty, .. } => ty.clone(),
    }
}

/// The type a `Names` field has.
fn entry_type(e: &NameEntry) -> String {
    match e {
        NameEntry::Node(_) => "NodeId".to_string(),
        NameEntry::Surface(_, draw) => surface_type(*draw).to_string(),
        NameEntry::ChildPage(_, module) => format!("gogo_ui::ChildPageBox<super::{module}::Handler>"),
        NameEntry::Instance { widget, .. } => format!("super::{}", widget_struct(widget)),
        NameEntry::Repeat { row, .. } => format!("gogo_ui::RepeatNames<{}>", row_type(row)),
        NameEntry::Choice(shape) => format!("gogo_ui::{}<{}, {}>", if shape.drop_down.is_some() { "DropDown" } else { "Choice" }, shape.pick, shape.radios.len()),
        NameEntry::Tabs(shape) => format!("gogo_ui::TabsName<{}>", shape.tab),
    }
}

/// The value a `Names` field has (`indent` = the literal's nesting).
fn entry_value(e: &NameEntry, indent: usize) -> String {
    match e {
        NameEntry::Node(id) => format!("{id:?}"),
        NameEntry::Surface(id, draw) => format!("{}::from_build(gogo_ui::{id:?})", surface_type(*draw)),
        NameEntry::ChildPage(id, _) => format!("gogo_ui::ChildPageBox::from_build(gogo_ui::{id:?})"),
        NameEntry::Instance { root, widget, body } => {
            let pad = " ".repeat(indent);
            let mut s = format!("super::{} {{\n{pad}    root: {root:?},\n", widget_struct(widget));
            for (f, e) in body {
                s.push_str(&format!("{pad}    {f}: {},\n", entry_value(e, indent + 4)));
            }
            s.push_str(&format!("{pad}}}"));
            s
        }
        NameEntry::Repeat { node, row } => {
            let pad = " ".repeat(indent);
            let row_value: String = match &**row {
                RowShape::Widget(e) => entry_value(e, indent + 4),
                RowShape::Slot { ty, root, parts } => {
                    let mut s = format!("{ty} {{\n{pad}        root: {},\n", entry_value(root, indent + 8));
                    for (f, e) in parts {
                        s.push_str(&format!("{pad}        {f}: {},\n", entry_value(e, indent + 8)));
                    }
                    s.push_str(&format!("{pad}    }}"));
                    s
                }
            };
            format!("gogo_ui::RepeatNames::from_build(\n{pad}    {node:?},\n{pad}    {row_value},\n{pad})")
        }
        NameEntry::Choice(shape) => {
            let radios: Vec<String> = shape.radios.iter().map(|r| format!("{r:?}")).collect();
            match shape.drop_down {
                Some(node) => format!("gogo_ui::DropDown::from_build({node:?}, [{}])", radios.join(", ")),
                None => format!("gogo_ui::Choice::from_build([{}])", radios.join(", ")),
            }
        }
        NameEntry::Tabs(shape) => format!("gogo_ui::TabsName::from_build({:?})", shape.node),
    }
}

/// The node an entry names: a Surface's node, an instance's root, a
/// repeat's node, a DropDown's box, any other choice's first Radio.
fn entry_node(e: &NameEntry) -> NodeId {
    match e {
        NameEntry::Node(id) | NameEntry::Surface(id, _) | NameEntry::ChildPage(id, _) => *id,
        NameEntry::Instance { root, .. } => *root,
        NameEntry::Repeat { node, .. } => *node,
        NameEntry::Choice(shape) => shape.drop_down.unwrap_or(shape.radios[0]),
        NameEntry::Tabs(shape) => shape.node,
    }
}

/// One field of a `<Widget>Names` struct, or of a row's `<Repeat>Slot`.
#[derive(Clone, Debug, PartialEq)]
struct WidgetRow {
    /// The Rust field (`root_check`).
    field: String,
    /// `NodeId`, a Surface's type (`gogo_ui::PictureSurface`),
    /// `super::<Widget>Names` for a nested instance, or
    /// `gogo_ui::RepeatNames<…>` for a repeat.
    ty: String,
    /// What `bind` writes for the field: a lookup by the node's own name
    /// under the instance's (or the row's) name.
    bind: String,
}

/// The last segment of a node's full name (`control/rootCheck` → `rootCheck`).
fn local_name(page: &Page, id: NodeId) -> String {
    let full = page.str(page.nodes[id.index()].name);
    full.rsplit('/').next().unwrap_or(full).to_string()
}

/// The field `field` of a `<Widget>Names` (`base` = `instance`) or of a
/// `<Repeat>Slot` (`base` = `prefix`) for `entry`.
fn widget_row(page: &Page, field: &str, entry: &NameEntry, base: &str) -> WidgetRow {
    WidgetRow { field: field.to_string(), ty: entry_type(entry), bind: bind_expr(entry, &local_name(page, entry_node(entry)), base) }
}

/// The `root` field of a `<Repeat>Slot`: the row itself, a Surface by
/// its `draw=`.
fn slot_root_row(root: &NameEntry) -> WidgetRow {
    let bind: String = match root {
        NameEntry::Surface(_, draw) => format!("{}::of(page, root)?", surface_type(*draw)),
        _ => "root".to_string(),
    };
    WidgetRow { field: "root".to_string(), ty: entry_type(root), bind }
}

/// What `bind` writes for `entry`, named `local` under the name held in
/// the variable `base`: the node found by its name, a Surface by its name
/// and `draw=`, an instance by its own `bind`, a repeat with its row's.
fn bind_expr(entry: &NameEntry, local: &str, base: &str) -> String {
    let path: String = format!("&format!(\"{{{base}}}/{local}\")");
    match entry {
        // A typed box is a name of a page's own file: no widget and no
        // row binds one.
        NameEntry::Node(_) | NameEntry::ChildPage(..) => format!("page.find({path})?"),
        NameEntry::Surface(_, draw) => format!("{}::find(page, {path})?", surface_type(*draw)),
        NameEntry::Instance { widget, .. } => format!("{}::bind(page, {path})?", widget_struct(widget)),
        NameEntry::Repeat { row, .. } => {
            let row_bind: String = match &**row {
                RowShape::Widget(e) => format!("{}::bind(page, page.str(page.nodes[template].name))", plain_type(&entry_type(e))),
                RowShape::Slot { ty, .. } => format!("{}::bind(page, template, &format!(\"{{{base}}}/{local}/item\"))", plain_type(ty)),
            };
            format!("gogo_ui::RepeatNames::bind(page, {path}, |page, template| {row_bind})?")
        }
        // Each Radio by its own name under the level, not the choice's.
        NameEntry::Choice(shape) => {
            let radios: Vec<String> = shape.locals.iter().map(|radio| format!("format!(\"{{{base}}}/{radio}\").as_str()")).collect();
            let radios: String = radios.join(", ");
            match shape.drop_down {
                Some(_) if shape.is_root => format!("gogo_ui::DropDown::bind(page, {base}, [{radios}])?"),
                Some(_) => format!("gogo_ui::DropDown::bind(page, {path}, [{radios}])?"),
                None => format!("gogo_ui::Choice::bind(page, [{radios}])?"),
            }
        }
        NameEntry::Tabs(shape) if shape.is_root => format!("gogo_ui::TabsName::bind(page, {base})?"),
        NameEntry::Tabs(_) => format!("gogo_ui::TabsName::bind(page, {path})?"),
    }
}

/// What `emit_widget_names` writes, gathered from every page.
#[derive(Default)]
struct Shapes {
    /// Widget → the fields of its `<Widget>Names`.
    widgets: Vec<(String, Vec<WidgetRow>)>,
    /// Widget → the arrangements it declares.
    arranged: Vec<(String, Vec<String>)>,
    /// Widget → the anims it declares.
    animated: Vec<(String, Vec<String>)>,
    /// The `<Widget><Repeat>Slot` of each repeat in a widget's body whose
    /// row is no widget: the struct, its doc line, its fields (`root`
    /// first).
    slots: Vec<(String, String, Vec<WidgetRow>)>,
    /// The `<Widget><Choice>` enum of each named choice in a widget's
    /// body: the enum, the widget, the choice's name, its variants.
    picks: Vec<(String, String, String, Vec<String>)>,
    /// Each `Tabs` and `Dock` in a widget's body, for its enum.
    tabs: Vec<TabsShape>,
}

/// Adds the enums of the `Tabs` and `Dock`s in the bodies of `page`'s
/// widgets.
///
/// Needed from the nodes and not from the names: a handler written on one
/// carries its enum also where no name reaches it.
///
/// Returns `Err` when two of them would be one enum, or two copies of one
/// widget list other tabs.
fn collect_tabs(page: &Page, shapes: &mut Shapes, where_: &str) -> Result<(), String> {
    for index in 0..page.nodes.len() {
        let at: NodeId = NodeId::from_index(index);
        if !matches!(page.nodes[at].kind, Kind::Tabs | Kind::Dock) || crate::dock::is_strip(page, at) || tabs_home(page, at).0.is_empty() {
            continue;
        }
        let shape: TabsShape = tabs_shape(page, at).map_err(|e| format!("{where_}: {e}"))?;
        let plain: String = plain_type(&shape.tab);
        let word = |is_dock: bool| -> &str { if is_dock { "Dock" } else { "Tabs" } };
        if WIDGET_TYPE_SUFFIXES.iter().any(|suffix| plain == format!("{}{suffix}", pascal_case(&shape.owner))) {
            return Err(format!("widget `{}`: its `{} {}` would make the enum `{plain}`, the name of another type the build writes for the widget — rename it\n", shape.owner, word(shape.is_dock), shape.name));
        }
        match shapes.tabs.iter().find(|have| have.tab == shape.tab) {
            Some(have) if have.owner != shape.owner || have.name != shape.name || have.is_dock != shape.is_dock => {
                return Err(format!("widget `{}`'s `{} {}` and widget `{}`'s `{} {}` both make the enum `{plain}` — rename one\n", shape.owner, word(shape.is_dock), shape.name, have.owner, word(have.is_dock), have.name));
            }
            Some(have) if have.lines != shape.lines => {
                return Err(format!("widget `{}`: its copies do not list the same tabs in `{} {}` (see {where_}) — `{plain}` cannot be one enum\n", shape.owner, word(shape.is_dock), shape.name));
            }
            Some(_) => {}
            None => shapes.tabs.push(shape),
        }
    }
    Ok(())
}

/// The widget structs a page's instances need, and the row structs of
/// the repeats in their bodies: every instance of one widget agreeing on
/// them (they stamp one body).
fn collect_widget_shapes(page: &Page, entries: &[(String, NameEntry)], shapes: &mut Shapes, where_: &str) -> Result<(), String> {
    for (_, e) in entries {
        collect_entry_shapes(page, e, shapes, where_)?;
    }
    Ok(())
}

/// `collect_widget_shapes` of one entry.
fn collect_entry_shapes(page: &Page, e: &NameEntry, shapes: &mut Shapes, where_: &str) -> Result<(), String> {
    match e {
        NameEntry::Instance { root, widget, body } => {
            // The arrangements the widget declares, read from this
            // instance: every instance of one widget names the same ones.
            if let Some(entry) = page.widget_arrangements_of(*root) {
                let names: Vec<String> = page.widget_arrangement_names[entry.first as usize..(entry.first + entry.count) as usize].iter().map(|n| page.str(*n).to_string()).collect();
                match shapes.arranged.iter().find(|(w, _)| w == widget) {
                    Some((_, have)) if *have != names => {
                        return Err(format!("widget `{widget}`: its instances do not declare the same arrangements (see {where_}) — `{}` cannot be one enum\n", widget_arrangement_enum(widget)));
                    }
                    Some(_) => {}
                    None => shapes.arranged.push((widget.clone(), names)),
                }
            }
            // The anims the widget declares, read from this instance's
            // own copies (`<instance>/<anim>`): every instance of one
            // widget lists the same ones.
            if let Some(entry) = page.widget_anims_of(*root) {
                let names: Vec<String> = page.widget_anim_names[entry.first as usize..(entry.first + entry.count) as usize]
                    .iter()
                    .map(|copy| {
                        let full: &str = page.str(*copy);
                        full.rsplit('/').next().unwrap_or(full).to_string()
                    })
                    .collect();
                match shapes.animated.iter().find(|(w, _)| w == widget) {
                    Some((_, have)) if *have != names => {
                        return Err(format!("widget `{widget}`: its instances do not declare the same anims (see {where_}) — `{}` cannot be one enum\n", widget_anim_enum(widget)));
                    }
                    Some(_) => {}
                    None => shapes.animated.push((widget.clone(), names)),
                }
            }
            let mut rows: Vec<WidgetRow> = vec![WidgetRow { field: "root".to_string(), ty: "NodeId".to_string(), bind: "page.find(instance)?".to_string() }];
            for (f, be) in body {
                rows.push(widget_row(page, f, be, "instance"));
            }
            match shapes.widgets.iter().find(|(w, _)| w == widget) {
                Some((_, have)) if *have != rows => {
                    return Err(format!("widget `{widget}`: its instances do not stamp one body (see {where_}) — `{}Names` cannot be one struct\n", pascal_case(widget)));
                }
                Some(_) => {}
                None => shapes.widgets.push((widget.clone(), rows)),
            }
            collect_widget_shapes(page, body, shapes, where_)
        }
        NameEntry::Repeat { node, row } => match &**row {
            RowShape::Widget(inner) => collect_entry_shapes(page, inner, shapes, where_),
            RowShape::Slot { ty, root, parts } => {
                let repeat_name: &str = page.str(page.nodes[*node].name);
                if let (Some(plain), Some((widget, instance))) = (ty.strip_prefix("super::"), repeat_owner(page, repeat_name)) {
                    let mut rows: Vec<WidgetRow> = vec![slot_root_row(root)];
                    rows.extend(parts.iter().map(|(f, pe)| widget_row(page, f, pe, "prefix")));
                    match shapes.slots.iter().find(|(name, ..)| name == plain) {
                        Some((_, _, have)) if *have != rows => {
                            return Err(format!("widget `{widget}`: the rows of its `repeat {}` differ between instances (see {where_}) — `{plain}` cannot be one struct\n", &repeat_name[instance.len() + 1..]));
                        }
                        Some(_) => {}
                        None => shapes.slots.push((plain.to_string(), format!("One row of `repeat {}` in a `{widget}`", &repeat_name[instance.len() + 1..]), rows)),
                    }
                }
                collect_widget_shapes(page, parts, shapes, where_)
            }
        },
        // A choice in a widget's body: one enum for the build, every
        // instance listing the same radios.
        NameEntry::Choice(shape) => {
            let Some(plain) = shape.pick.strip_prefix("super::") else { return Ok(()) };
            if WIDGET_TYPE_SUFFIXES.iter().any(|suffix| plain == format!("{}{suffix}", pascal_case(&shape.owner))) {
                return Err(format!("widget `{}`: its `choice {}` would make the enum `{plain}`, the name of another type the build writes for the widget — rename the choice\n", shape.owner, shape.name));
            }
            match shapes.picks.iter().find(|(name, ..)| name == plain) {
                Some((_, widget, choice, _)) if *widget != shape.owner || *choice != shape.name => {
                    Err(format!("widget `{}`'s `choice {}` and widget `{widget}`'s `choice {choice}` both make the enum `{plain}` — rename one\n", shape.owner, shape.name))
                }
                Some((.., variants)) if *variants != shape.variants => Err(format!("widget `{}`: its instances do not list the same radios in `choice {}` (see {where_}) — `{plain}` cannot be one enum\n", shape.owner, shape.name)),
                Some(_) => Ok(()),
                None => {
                    shapes.picks.push((plain.to_string(), shape.owner.clone(), shape.name.clone(), shape.variants.clone()));
                    Ok(())
                }
            }
        }
        NameEntry::Node(_) | NameEntry::Surface(..) | NameEntry::ChildPage(..) | NameEntry::Tabs(_) => Ok(()),
    }
}

/// The build-wide `<Widget>Names` structs: one per widget any page in
/// `pages` instances, at the generated module's top level (`(module, page)`
/// pairs). One struct per widget means a widget's code-behind takes
/// `&SliderPhoneNames` whichever page the instance sits on. Each struct
/// also gets `bind` (the same names over a page compiled at run time —
/// a test's host page) and `rebase` (a repeat slot's copy). Beside them,
/// one `<Widget><Repeat>Slot` per repeat in a widget's body whose row is
/// no widget: the row type of its `RepeatNames`.
///
/// `own`: the widgets among them that are gogo's own. Their structs are
/// gogo's too (`own_widgets`), so code that works in any program can take
/// one.
pub fn emit_widget_names(pages: &[(&str, &Page)], own: &[&str]) -> Result<String, String> {
    let mut shapes: Shapes = Shapes::default();
    for (module, page) in pages {
        let entries = name_entries(page, "").map_err(|e| format!("{module}: {e}"))?;
        collect_widget_shapes(page, &entries, &mut shapes, module)?;
        collect_tabs(page, &mut shapes, module)?;
        // A widget placed only inside a repeat's template still needs its
        // struct: the row is typed through it (`RepeatNames::at`).
        for (_, template) in repeat_templates(page) {
            let entries = name_entries(page, &template).map_err(|e| format!("{module}: {e}"))?;
            collect_widget_shapes(page, &entries, &mut shapes, module)?;
        }
    }
    let mut out = String::new();
    for (widget, rows) in &shapes.widgets {
        if own.contains(&widget.as_str()) {
            out.push_str(&format!("pub use gogo_ui::own_widgets::{};\n\n", widget_struct(widget)));
            continue;
        }
        out.push_str(&format!("/// The body of one `{widget}` instance, by node id (`root` = the instance itself).\n"));
        out.push_str(&format!("#[allow(dead_code)]\n#[derive(Clone, Copy, Debug)]\npub struct {} {{\n", widget_struct(widget)));
        for r in rows {
            out.push_str(&format!("    pub {}: {},\n", r.field, plain_type(&r.ty)));
        }
        out.push_str("}\n\n");
        out.push_str(&names_impl(&widget_struct(widget), rows, ""));
        if let Some((_, names)) = shapes.arranged.iter().find(|(w, _)| w == widget) {
            out.push_str(&widget_arrangements(widget, names)?);
        }
        if let Some((_, names)) = shapes.animated.iter().find(|(w, _)| w == widget) {
            out.push_str(&widget_anims(widget, names)?);
        }
    }
    for (name, doc, rows) in &shapes.slots {
        out.push_str(&slot_code(name, doc, rows, ""));
    }
    for (name, widget, choice, variants) in &shapes.picks {
        if shapes.widgets.iter().any(|(w, _)| widget_struct(w) == *name) || shapes.slots.iter().any(|(slot, ..)| slot == name) {
            return Err(format!("widget `{widget}`: its `choice {choice}` would make the enum `{name}`, the name of another type the build writes — rename the choice\n"));
        }
        out.push_str(&pick_enum(name, &format!("`choice {choice}` in widget `{widget}`"), variants, ""));
    }
    for shape in &shapes.tabs {
        let name: String = plain_type(&shape.tab);
        if shapes.widgets.iter().any(|(w, _)| widget_struct(w) == name) || shapes.slots.iter().any(|(slot, ..)| *slot == name) || shapes.picks.iter().any(|(pick, ..)| *pick == name) {
            return Err(format!("widget `{}`: its `{} {}` would make the enum `{name}`, the name of another type the build writes — rename it\n", shape.owner, if shape.is_dock { "Dock" } else { "Tabs" }, shape.name));
        }
        out.push_str(&tabs_enum(shape, ""));
    }
    if !shapes.widgets.is_empty() {
        out = format!("use gogo_ui::NodeId;\n\n{out}");
    }
    Ok(out)
}

/// A type as written at the build's top level, beside the structs it
/// names (`super::BarNames` → `BarNames`).
fn plain_type(ty: &str) -> String {
    ty.replace("super::", "")
}

/// `impl <Struct>` with `bind`, `rebase` and `RowNames`.
/// `bind(page, instance)` builds the struct over a page compiled at run
/// time (a test's host page: `uses` the widget, places one instance, no
/// build step): the instance by its name, every body node by its name
/// under it, a nested instance by its own `bind`, a repeat with its row's;
/// `None` when a node is missing (no such instance, or a body that
/// differs from this build's). `indent` is the module nesting.
fn names_impl(struct_name: &str, rows: &[WidgetRow], indent: &str) -> String {
    let mut s = format!("{indent}impl {struct_name} {{\n{indent}    /// The same names over the instance `instance` of a page compiled at run time (a test's host page); `None` when a body node is missing.\n{indent}    pub fn bind(page: &gogo_ui::Page, instance: &str) -> Option<{struct_name}> {{\n{indent}        Some({struct_name} {{\n");
    for r in rows {
        s.push_str(&format!("{indent}            {}: {},\n", r.field, r.bind));
    }
    s.push_str(&format!("{indent}        }})\n{indent}    }}\n{indent}}}\n\n"));
    s.push_str(&rebase_impl(struct_name, rows, indent));
    s.push_str(&row_names_impl(struct_name, "self.root", indent));
    s
}

/// One `<Repeat>Slot` struct (`doc` says whose row), its `rebase` and its
/// `RowNames`; at the build's top level (`indent` empty) also its
/// `bind(page, root, prefix)`, which a widget's `bind` calls.
fn slot_code(struct_name: &str, doc: &str, rows: &[WidgetRow], indent: &str) -> String {
    let is_top: bool = indent.is_empty();
    let mut s = format!("{indent}/// {doc}: the template's named parts by id (`root` = the row itself). The repeat's names give each row's (`RepeatNames::at`).\n{indent}#[allow(dead_code)]\n{indent}#[derive(Clone, Copy, Debug)]\n{indent}pub struct {struct_name} {{\n");
    for r in rows {
        let ty: String = if is_top { plain_type(&r.ty) } else { r.ty.clone() };
        s.push_str(&format!("{indent}    pub {}: {ty},\n", r.field));
    }
    s.push_str(&format!("{indent}}}\n\n"));
    if is_top {
        // A row with no named parts reads neither `page` nor `prefix`.
        s.push_str(&format!("impl {struct_name} {{\n    /// The same names over the row `root` of a page compiled at run time, its parts named under `prefix` (`<repeat>/item`); `None` when a part is missing.\n    #[allow(unused_variables)]\n    pub fn bind(page: &gogo_ui::Page, root: NodeId, prefix: &str) -> Option<{struct_name}> {{\n        Some({struct_name} {{\n"));
        for r in rows {
            s.push_str(&format!("            {}: {},\n", r.field, r.bind));
        }
        s.push_str("        })\n    }\n}\n\n");
    }
    s.push_str(&rebase_impl(struct_name, rows, indent));
    let root: &str = if rows[0].ty == "NodeId" { "self.root" } else { "self.root.node()" };
    s.push_str(&row_names_impl(struct_name, root, indent));
    s
}

/// `impl <Struct> { pub fn rebase(self, from, to) -> Self }` moving every
/// field to a cloned subtree (a repeat's row): a node field by
/// `NodeId::rebase`, an instance or a repeat by its own `rebase`.
/// `indent` is the module nesting.
fn rebase_impl(struct_name: &str, rows: &[WidgetRow], indent: &str) -> String {
    let mut s = format!("{indent}impl {struct_name} {{\n{indent}    /// The same names under a subtree cloned from `from` to `to` (a repeat's row).\n{indent}    pub fn rebase(self, from: NodeId, to: NodeId) -> {struct_name} {{\n{indent}        {struct_name} {{\n");
    for r in rows {
        s.push_str(&format!("{indent}            {f}: self.{f}.rebase(from, to),\n", f = r.field));
    }
    s.push_str(&format!("{indent}        }}\n{indent}    }}\n{indent}}}\n\n"));
    s
}

/// `impl gogo_ui::RowNames for <Struct>`: the struct can be a repeat's
/// row (`RepeatNames<Struct>`); `root` is how it reaches the row's node.
fn row_names_impl(struct_name: &str, root: &str, indent: &str) -> String {
    format!("{indent}impl gogo_ui::RowNames for {struct_name} {{\n{indent}    fn row_root(&self) -> NodeId {{\n{indent}        {root}\n{indent}    }}\n\n{indent}    fn rebase(self, from: NodeId, to: NodeId) -> {struct_name} {{\n{indent}        {struct_name}::rebase(self, from, to)\n{indent}    }}\n{indent}}}\n\n")
}

/// Every repeat on the page with its template's name prefix
/// (`<repeat>/item`): (repeat node, prefix). A Dock's own, which no file
/// writes, are left out.
fn repeat_templates(page: &Page) -> Vec<(NodeId, String)> {
    // The rows of a Document's `template` have names too, which its handlers'
    // blocks say the row for; a Document with no name gives them none.
    let has_names = |repeat: NodeId| !is_made_by_build(page, repeat) || is_text_template(page, repeat) && !page.str(page.nodes[repeat].name).contains('#');
    page.repeats.iter().filter(|r| has_names(r.node)).map(|r| (r.node, format!("{}/item", page.str(page.nodes[r.node].name)))).collect()
}

/// The Rust source of `pub mod <module>`. `Err` for a name clash the
/// generated code could not carry (two anims spelling one variant, two
/// nodes spelling one field, a body node named `root`).
pub fn emit_rust(page: &Page, module: &str) -> Result<String, String> {
    emit_rust_with(page, module, &WidgetCode::default())
}

/// `emit_rust` for a build where some widgets have code (`code`): the
/// page's `Handler` gets a variant per instance with code that has signals,
/// and the page gets its `Widgets` struct with the routing to them.
pub fn emit_rust_with(page: &Page, module: &str, code: &WidgetCode<'_>) -> Result<String, String> {
    emit_rust_among(page, module, code, &[])
}

/// `emit_rust_with` for a page of a build with child pages. `pages`:
/// each page's module with the signals its `page` block declares
/// (`Compiled::page_signals`), this page's among them.
///
/// Needed so the page gets its `Signal` enum, and its `Handler` a
/// variant per signal a `ChildPage` line wires, with the value's type
/// the child page's file gives it.
pub fn emit_rust_among(page: &Page, module: &str, code: &WidgetCode<'_>, pages: &[(String, Vec<SignalDecl>)]) -> Result<String, String> {
    emit_rust_numbered(page, None, module, code, pages, &[])
}

/// `emit_rust_among`, with `numbers` for the page's nodes. `None`: those of the
/// file's order.
pub(crate) fn emit_rust_numbered(page: &Page, numbers: Option<&KeptPage>, module: &str, code: &WidgetCode<'_>, pages: &[(String, Vec<SignalDecl>)], transition_files: &[String]) -> Result<String, String> {
    // A row's box is made when the row is: the build has no one node to
    // type, and no one node a signal could come from.
    for index in 0..page.nodes.len() {
        let id: NodeId = NodeId::from_index(index);
        if child_page_module(page, id).is_some() && in_repeat_row(page, id, NO_NODE) {
            return Err(format!("{module}: `ChildPage {}` names its page (`page=`) in a row of a `repeat` — a row's box takes any page: write it with no `page=`, and no `on:` signal\n", page.str(page.nodes[index].name)));
        }
    }
    let mut out = String::new();
    out.push_str(&format!("#[allow(unused_imports, clippy::all)]\npub mod {module} {{\n"));
    out.push_str("    use super::gogo_ui;\n    use gogo_ui::page::*;\n\n");
    emit_arrangements(page, &mut out);
    emit_theme(page, &mut out);
    emit_text_styles(page, &mut out);
    emit_anims(page, &mut out).map_err(|e| format!("{module}: {e}"))?;
    emit_page_transitions(page, transition_files, &mut out).map_err(|e| format!("{module}: {e}"))?;
    let first_part: String = std::mem::take(&mut out);
    let data: String = match numbers {
        Some(numbers) => {
            let (page, reshaped): (Page, Reshaped) = numbers.numbered(page.clone());
            page_data(&page, Some(&reshaped))
        }
        None => page_data(page, None),
    };
    out.push_str("    pub use built::PAGE;\n\n");

    // Names struct entries, read first: the instances with code among
    // them give the Handler enum the variants their signals are wired to.
    let entries = name_entries(page, "").map_err(|e| format!("{module}: {e}"))?;
    let mut slots: Vec<CodeSlot> = Vec::new();
    code_slots(&entries, "", "", code, &mut slots);
    let rows: Vec<CodeRows> = code_rows(page, code).map_err(|e| format!("{module}: {e}"))?;
    check_code_reached(page, &entries, code).map_err(|e| format!("{module}: {e}"))?;

    // Handler enum.
    let handlers: Vec<HandlerVariant> = page_handlers(page, code, pages).map_err(|e| format!("{module}: {e}"))?;
    let child_wires: Vec<ChildPageWire> = child_page_wires(page, pages);
    out.push_str("    /// The file's handler names; the app matches on these. A handler a widget's signal is wired to carries the signal's value; in a repeat's row, the row's place first; a `Tabs`' handler and one written in a `Tab`, the tab first.\n");
    if handlers.iter().all(|h| h.ty.is_none() && h.is_of_no_place()) {
        out.push_str("    #[derive(Clone, Copy, Debug, PartialEq, Eq)]\n    pub enum Handler {\n");
    } else {
        out.push_str("    #[derive(Clone, Debug, PartialEq)]\n    pub enum Handler {\n");
    }
    for h in &handlers {
        out.push_str(&format!("        {},\n", h.declaration()));
    }
    out.push_str("    }\n\n    impl Handler {\n        /// The variant named `name` that carries no value.\n        pub fn from_name(name: &str) -> Option<Handler> {\n            match name {\n");
    for h in handlers.iter().filter(|h| h.ty.is_none() && h.is_of_no_place()) {
        out.push_str(&format!("                {:?} => Some(Handler::{}),\n", h.name, h.variant()));
    }
    out.push_str("                _ => None,\n            }\n        }\n\n");
    let arms: String = from_event_arms(&handlers, "Handler", "                ");
    if arms.is_empty() {
        out.push_str("        /// The variant named `name`, with the value `kind` carries when it carries one.\n        pub fn from_event(name: &str, _kind: &gogo_ui::EventKind) -> Option<Handler> {\n            Handler::from_name(name)\n        }\n");
    } else {
        out.push_str(&format!("        /// The variant named `name`, with the value `kind` carries when it carries one.\n        pub fn from_event(name: &str, kind: &gogo_ui::EventKind) -> Option<Handler> {{\n            match name {{\n{arms}                _ => Handler::from_name(name),\n            }}\n        }}\n"));
    }
    let row_arms: String = from_row_event_arms(&handlers, "Handler", "                ");
    if !row_arms.is_empty() {
        out.push_str(&format!("\n        /// The variant named `name`, written in a repeat's row: `row` first, then the value `kind` carries when it carries one.\n        #[allow(unused_variables)]\n        pub fn from_row_event(name: &str, kind: &gogo_ui::EventKind, row: usize) -> Option<Handler> {{\n            match name {{\n{row_arms}                _ => None,\n            }}\n        }}\n"));
    }
    let tab_arms: String = from_tab_event_arms(&handlers, "Handler", "                ");
    if !tab_arms.is_empty() {
        out.push_str(&format!("\n        /// The variant named `name`, a `Tabs`' or written in a `Tab`: the tab first (its place among the `Tab` lines, its row's key), then the value `kind` carries when it carries one.\n        #[allow(unused_variables)]\n        pub fn from_tab_event(name: &str, kind: &gogo_ui::EventKind, tab_place: u16, tab_key: Option<gogo_ui::ItemKey>) -> Option<Handler> {{\n            match name {{\n{tab_arms}                _ => None,\n            }}\n        }}\n"));
    }
    let key_arms: String = from_key_event_arms(&handlers, "Handler", "                ");
    if !key_arms.is_empty() {
        out.push_str(&format!("\n        /// The variant named `name`, a `List`'s or a `Tree`'s or written in a row of one: the row's key first, then the value `kind` carries when it carries one.\n        #[allow(unused_variables)]\n        pub fn from_key_event(name: &str, kind: &gogo_ui::EventKind, key: gogo_ui::ItemKey) -> Option<Handler> {{\n            match name {{\n{key_arms}                _ => None,\n            }}\n        }}\n"));
    }
    let text_arms: String = from_text_event_arms(&handlers, "Handler", "                ");
    if !text_arms.is_empty() {
        out.push_str(&format!("\n        /// The variant named `name`, written in a Document's `template`: the block of code or the item it is about first, then the value `kind` carries when it carries one.\n        #[allow(unused_variables)]\n        pub fn from_text_event(name: &str, kind: &gogo_ui::EventKind, place: gogo_ui::TextPlace) -> Option<Handler> {{\n            match (name, place) {{\n{text_arms}                _ => None,\n            }}\n        }}\n"));
    }
    out.push_str("    }\n\n");
    out.push_str("    impl gogo_ui::HandlerName for Handler {\n");
    if !slots.is_empty() || !rows.is_empty() {
        out.push_str("        const HAS_WIDGET_CODE: bool = true;\n\n");
    }
    let valued: Vec<&HandlerVariant> = handlers.iter().filter(|h| takes_value(h)).collect();
    if !valued.is_empty() {
        out.push_str(&format!("        const TAKES_VALUE: &'static [&'static str] = &[{}];\n\n", valued.iter().map(|h| format!("{:?}", h.name)).collect::<Vec<_>>().join(", ")));
    }
    let in_row: Vec<String> = row_names(&handlers);
    if !in_row.is_empty() {
        out.push_str(&format!("        const TAKES_ROW: &'static [&'static str] = &[{}];\n\n", in_row.join(", ")));
    }
    let in_tab: Vec<String> = tab_names(&handlers);
    if !in_tab.is_empty() {
        out.push_str(&format!("        const TAKES_TAB: &'static [&'static str] = &[{}];\n\n", in_tab.join(", ")));
    }
    let with_key: Vec<String> = key_names(&handlers);
    if !with_key.is_empty() {
        out.push_str(&format!("        const TAKES_KEY: &'static [&'static str] = &[{}];\n\n", with_key.join(", ")));
    }
    let in_text: Vec<String> = text_place_names(&handlers);
    if !in_text.is_empty() {
        out.push_str(&format!("        const TAKES_TEXT_PLACE: &'static [&'static str] = &[{}];\n\n", in_text.join(", ")));
    }
    out.push_str("        fn from_name(name: &str) -> Option<Handler> {\n            Handler::from_name(name)\n        }\n\n        fn from_event(name: &str, kind: &gogo_ui::EventKind) -> Option<Handler> {\n            Handler::from_event(name, kind)\n        }\n");
    if !in_row.is_empty() {
        out.push_str("\n        fn from_row_event(name: &str, kind: &gogo_ui::EventKind, row: usize) -> Option<Handler> {\n            Handler::from_row_event(name, kind, row)\n        }\n");
    }
    if !in_tab.is_empty() {
        out.push_str("\n        fn from_tab_event(name: &str, kind: &gogo_ui::EventKind, tab_place: u16, tab_key: Option<gogo_ui::ItemKey>) -> Option<Handler> {\n            Handler::from_tab_event(name, kind, tab_place, tab_key)\n        }\n");
    }
    if !with_key.is_empty() {
        out.push_str("\n        fn from_key_event(name: &str, kind: &gogo_ui::EventKind, key: gogo_ui::ItemKey) -> Option<Handler> {\n            Handler::from_key_event(name, kind, key)\n        }\n");
    }
    if !in_text.is_empty() {
        out.push_str("\n        fn from_text_event(name: &str, kind: &gogo_ui::EventKind, place: gogo_ui::TextPlace) -> Option<Handler> {\n            Handler::from_text_event(name, kind, place)\n        }\n");
    }
    if !child_wires.is_empty() {
        out.push_str(&from_child_page_signal_fn(&child_wires));
    }
    if let Some((backdrop_module, wires)) = backdrop_wires(page, pages) {
        out.push_str(&from_backdrop_signal_fn(&backdrop_module, &wires));
    }
    out.push_str("    }\n\n");
    out.push_str(&surface_changes(page, module).map_err(|e| format!("{module}: {e}"))?);
    let own_signals: &[SignalDecl] = page_signals_in(pages, module);
    if !own_signals.is_empty() {
        out.push_str(&page_signal_enum(own_signals));
    }

    // Names struct: plain nodes by id; a widget instance as its
    // `<Widget>Names` (root + body), nested for a widget inside a widget.
    out.push_str("    /// Every named node, by id; a widget instance by its `<Widget>Names`.\n    #[allow(dead_code)]\n    #[derive(Clone, Copy, Debug)]\n    pub struct Names {\n");
    for (f, e) in &entries {
        out.push_str(&format!("        pub {f}: {},\n", entry_type(e)));
    }
    out.push_str("    }\n\n    pub const NAMES: Names = Names {\n");
    for (f, e) in &entries {
        out.push_str(&format!("        {f}: {},\n", entry_value(e, 8)));
    }
    out.push_str("    };\n");
    // The pick enums of the page's own choices, beside its names.
    {
        let mut slot_types: Vec<String> = Vec::new();
        for (repeat, _) in repeat_templates(page) {
            if repeat_owner(page, page.str(page.nodes[repeat].name)).is_none() && let Ok(RowShape::Slot { ty, .. }) = row_shape(page, repeat) {
                slot_types.push(ty);
            }
        }
        let mut picks: Vec<(String, String, Vec<String>)> = Vec::new();
        page_picks(&entries, &slot_types, &mut picks).map_err(|e| format!("{module}: {e}"))?;
        for (name, choice, variants) in &picks {
            out.push('\n');
            out.push_str(&pick_enum(name, &format!("the page's `choice {choice}`"), variants, "    "));
        }
        // The enum of each `Tabs`' tabs, beside the page's names.
        let mut tab_enums: Vec<&str> = Vec::new();
        for (_, entry) in &entries {
            let NameEntry::Tabs(shape) = entry else { continue };
            let e: &str = &shape.tab;
            if PAGE_TYPE_NAMES.contains(&e) || slot_types.iter().any(|ty| ty == e) || picks.iter().any(|(name, ..)| name == e) {
                return Err(format!("{module}: `Tabs {}`: its tabs would be `{e}`, a name the page's module already gives another type — rename the `Tabs`\n", shape.name));
            }
            if tab_enums.contains(&e) {
                return Err(format!("{module}: two `Tabs` on the page make the enum `{e}` (one is `Tabs {}`) — rename one\n", shape.name));
            }
            tab_enums.push(e);
            out.push('\n');
            out.push_str(&tabs_enum(shape, "    "));
        }
        // The enum of the bullets its texts can name.
        let bullets: Vec<&str> = bullet_names(page, None);
        if !bullets.is_empty() {
            if tab_enums.contains(&BULLET_ENUM) || slot_types.iter().any(|ty| ty == BULLET_ENUM) || picks.iter().any(|(name, ..)| name == BULLET_ENUM) {
                return Err(format!("{module}: the names of the page's `template Bullet` lines are the enum `{BULLET_ENUM}`, and a `Tabs` or a `choice` on the page makes one of that name — rename that one\n"));
            }
            out.push('\n');
            out.push_str(&bullet_enum(BULLET_ENUM, "the page", &bullets, "    "));
        }
    }
    if !slots.is_empty() || !rows.is_empty() {
        out.push_str(&emit_page_widgets(page, &slots, &rows, code));
    }
    emit_slots(page, &mut out).map_err(|e| format!("{module}: {e}"))?;
    out.push_str("}\n");
    Ok(match numbers {
        Some(numbers) => numbers.in_code(&first_part) + &data + &numbers.in_code(&out),
        None => first_part + &data + &out,
    })
}

/// The page's data in a module of its own (`built`): `PAGE`. `reshaped`: what the
/// page keeps beside it when its nodes are not numbered in the file's order.
fn page_data(page: &Page, reshaped: Option<&Reshaped>) -> String {
    let mut out = String::new();
    // The page's data in a module of its own, with the words its
    // literal writes bare (`Radio`, `Size`, `VNum`, `Epx`): a type of the
    // page's module (a choice's enum `Size`) never stands in for one.
    out.push_str("    mod built {\n        use super::gogo_ui;\n        use gogo_ui::page::*;\n        use gogo_ui::page::{Kind::*, Len::*, Align::*, PropKey::*, Value::*, State::*, Action::*, Auto::*, Payload::*, HandlerValue::*};\n        use gogo_ui::Epx;\n\n");
    // The large tables in statics of their own. Needed for a save of a page
    // while its program runs live: Rinko makes only those again whose text is
    // another one, and another word of the page changes `strings` alone.
    //
    // Each type with its path: a variant that the `use` over it brings in can
    // have the same name (`Value`).
    let mut tables = String::new();
    let mut table = |name: &str, ty: &str, items: String| -> String {
        if items == "&[]" {
            return items;
        }
        tables.push_str(&format!("        static {name}: &[{ty}] = {items};\n"));
        name.to_string()
    };
    let [nodes, strings, props, values, whens, handlers, theme] = [
        table("NODES", "gogo_ui::page::Node", node_slice(&page.nodes)),
        table("STRINGS", "&str", slice(&page.strings.iter().map(|s| &**s).collect::<Vec<_>>())),
        table("PROPS", "gogo_ui::page::Prop", slice(&page.props)),
        table("VALUES", "gogo_ui::page::Value", slice(&page.values)),
        table("WHENS", "gogo_ui::page::When", slice_with_states(&page.whens)),
        table("HANDLERS", "gogo_ui::page::OnHandler", slice(&page.handlers)),
        table("THEME", "gogo_ui::page::ThemeEntry", slice(&page.theme)),
    ];
    out.push_str(&tables);
    out.push_str("        pub static PAGE: StaticPage = StaticPage {\n");
    out.push_str(&format!("            nodes: {nodes},\n"));
    out.push_str(&format!("            strings: {strings},\n"));
    out.push_str(&format!("            props: {props},\n"));
    out.push_str(&format!("            values: {values},\n"));
    out.push_str(&format!("            whens: {whens},\n"));
    out.push_str(&format!("            handlers: {handlers},\n"));
    out.push_str(&format!("            theme: {theme},\n"));
    out.push_str(&format!("            kind_defaults: {},\n", slice(&page.kind_defaults)));
    out.push_str(&format!("            arrangements: {},\n", slice(&page.arrangements)));
    out.push_str(&format!("            widget_arrangement_names: {},\n", slice(&page.widget_arrangement_names)));
    out.push_str(&format!("            widget_arrangements: {},\n", slice(&page.widget_arrangements)));
    out.push_str(&format!("            widget_anim_names: {},\n", slice(&page.widget_anim_names)));
    out.push_str(&format!("            widget_anims: {},\n", slice(&page.widget_anims)));
    out.push_str(&format!("            custom_states: {},\n", slice(&page.custom_states)));
    out.push_str(&format!("            key_claims: {},\n", slice(&page.key_claims)));
    out.push_str(&format!("            popups: {},\n", slice(&page.popups)));
    out.push_str(&format!("            menus: {},\n", slice(&page.menus)));
    out.push_str(&format!("            toolbar_mores: {},\n", slice(&page.toolbar_mores)));
    out.push_str(&format!("            drop_downs: {},\n", slice(&page.drop_downs)));
    out.push_str(&format!("            box_labels: {},\n", slice(&page.box_labels)));
    out.push_str(&format!("            splitters: {},\n", slice(&page.splitters)));
    // `TemplateOf::` written out: `Bullet` is a property's key too
    // (`PropKey::Bullet`), which this code has by its short name.
    let text_templates: Vec<String> = page.text_templates.iter().map(|TextTemplate { document, repeat, of, for_type }| format!("TextTemplate {{ document: {document:?}, repeat: {repeat:?}, of: TemplateOf::{of:?}, for_type: {for_type:?} }}")).collect();
    out.push_str(&format!("            text_templates: &[{}],\n", text_templates.join(", ")));
    out.push_str(&format!("            document_texts: {},\n", slice(&page.document_texts)));
    out.push_str(&format!("            docks: {},\n", slice(&page.docks)));
    out.push_str(&format!("            dock_parts: {},\n", slice(&page.dock_parts)));
    out.push_str(&format!("            dock_panes: {},\n", slice(&page.dock_panes)));
    out.push_str(&format!("            dock_bar_words: {},\n", slice(&page.dock_bar_words)));
    out.push_str(&format!("            has_backdrop: {},\n", page.has_backdrop));
    out.push_str(&format!("            backdrop_in: {:?},\n", page.backdrop_in));
    out.push_str(&format!("            backdrop_page: {:?},\n", page.backdrop_page));
    out.push_str(&format!("            behaviors: {},\n", slice(&page.behaviors)));
    out.push_str(&format!("            transitions: {},\n", slice_with_states(&page.transitions)));
    out.push_str(&format!("            prop_transitions: {},\n", slice_with_states(&page.prop_transitions)));
    out.push_str(&format!("            anims: {},\n", slice(&page.anims)));
    out.push_str(&format!("            calc_steps: {},\n", slice(&page.calc_steps)));
    out.push_str(&format!("            anim_heads: {},\n", slice(&page.anim_heads)));
    out.push_str(&format!("            page_transitions: {},\n", slice(&page.page_transitions)));
    out.push_str(&format!("            choices: {},\n", slice(&page.choices)));
    out.push_str(&format!("            repeats: {},\n", slice(&page.repeats)));
    out.push_str(&format!("            row_types: {},\n", slice(&page.row_types)));
    out.push_str(&format!("            bind_sites: {},\n", slice(&page.bind_sites)));
    out.push_str(&format!("            drivers: {},\n", slice(&page.drivers)));
    out.push_str(&format!("            value_follows: {},\n", slice(&page.value_follows)));
    out.push_str(&format!("            sentences: {},\n", slice(&page.sentences)));
    out.push_str(&format!("            sentence_runs: {},\n", slice(&page.sentence_runs)));
    out.push_str(&format!("            sentence_values: {},\n", slice(&page.sentence_values)));
    out.push_str(&format!("            style_formats: {},\n", slice(&page.style_formats)));
    out.push_str(&format!("            style_format_words: {},\n", slice(&page.style_format_words)));
    out.push_str(&format!("            text_themes: {},\n", slice(&page.text_themes)));
    out.push_str(&format!("            task_templates: {},\n", slice(&page.task_templates)));
    let tail: &crate::page::TaskTail = &page.task_tail;
    out.push_str(&format!("            task_tail: StaticTaskTail {{ first: {}, nodes: {}, templates: {}, transitions: {}, prop_transitions: {} }},\n", tail.first, node_slice(&tail.nodes), slice(&tail.templates), slice_with_states(&tail.transitions), slice_with_states(&tail.prop_transitions)));
    out.push_str(&format!("            font_styles: {},\n", slice(&page.font_styles)));
    out.push_str(&format!("            font_family_rows: {},\n", slice(&page.font_family_rows)));
    out.push_str(&format!("            has_touch_margin: {},\n", page.has_touch_margin));
    out.push_str(&format!("            title_bar: {},\n", page.title_bar.map_or("None".to_string(), |bar| format!("Some(gogo_ui::NodeId::new({}))", bar.index()))));
    // The build's one slice table (`build_pages` emits it beside
    // `IMAGES`): every page points at it, so a slice id code sets draws
    // on any page and no page copies it.
    out.push_str("            slices: &super::super::SLICES,\n");
    let reshaped: String = match reshaped {
        Some(reshaped) => {
            let gone: Vec<(NodeId, Kind, &str)> = reshaped.gone.iter().map(|gone| (gone.node, gone.kind, gone.name.as_str())).collect();
            format!("Some(&StaticReshaped {{ children: {}, order: {}, gone: {} }})", slice(&reshaped.children), slice(&reshaped.order), slice(&gone))
        }
        None => "None".to_string(),
    };
    out.push_str(&format!("            reshaped: {reshaped},\n"));
    out.push_str("        };\n    }\n\n");
    out
}

/// One `<Repeat>Slot` struct per repeat of the page's own level (in no
/// widget's body) whose row is no widget: the template's named parts as
/// typed fields (`root` = the row itself), `rebase`, and `RowNames`.
/// Needed so the page's names carry each repeat's row
/// (`NAMES.big_rows.at(root).slider`) and code over a pooled row binds
/// its widgets by field, never by formatting name paths. A row that is a
/// widget has that widget's names; a repeat in a widget's body has its
/// struct at the build's top level (`emit_widget_names`).
fn emit_slots(page: &Page, out: &mut String) -> Result<(), String> {
    for (repeat, _) in repeat_templates(page) {
        let name: &str = page.str(page.nodes[repeat].name);
        if repeat_owner(page, name).is_some() {
            continue;
        }
        let RowShape::Slot { ty, root, parts } = row_shape(page, repeat)? else { continue };
        let mut rows: Vec<WidgetRow> = vec![slot_root_row(&root)];
        rows.extend(parts.iter().map(|(f, e)| widget_row(page, f, e, "prefix")));
        out.push('\n');
        out.push_str(&slot_code(&ty, &format!("One row of `repeat {name}`"), &rows, "    "));
    }
    Ok(())
}

/// The Rust variant for translation key `name`: `pickColorHint` →
/// `PickColorHint`; a key that starts with a digit gets `N` in front
/// (`16by9` → `N16by9`), since a variant cannot.
pub fn key_variant(name: &str) -> String {
    // A runtime key may carry a dash or a dot (`fxTile3-half`): every
    // character that cannot sit in an identifier becomes `_`.
    let clean: String = name.chars().map(|c| if c.is_ascii_alphanumeric() || c == '_' { c } else { '_' }).collect();
    let p = pascal_case(&clean);
    if p.chars().next().is_some_and(|c| c.is_ascii_digit()) { format!("N{p}") } else { p }
}

/// The build's translation keys as code, at the `ui` module's top level:
/// `KEYS: &[(name, English)]` by `KeyId`, `enum Key` (one variant per key,
/// `key_variant` spelling, `#[repr(u32)]` = the id), `Key::from_name` for
/// loading a translation file, and the `gogo_ui::KeyName` impl that lets
/// `Runtime::set_key` take a `Key` and nothing else. `Err` when two names
/// spell the same variant (`fxColor` and `fx_color`) — a build error, not a
/// silent merge.
pub fn emit_keys(keys: &Keys) -> Result<String, String> {
    let mut out = String::new();
    let mut variants: Vec<String> = Vec::with_capacity(keys.names.len());
    for (i, name) in keys.names.iter().enumerate() {
        // No page names it any more, so code can't, and a new key may be
        // spelled as it was.
        if keys.is_gone(KeyId::from_index(i)) {
            variants.push(format!("Gone{i}"));
            continue;
        }
        let mut v = key_variant(name);
        if let Some(j) = variants.iter().position(|x| *x == v) {
            // A runtime key (`BuildOptions::runtime_keys`) is looked up by
            // its spelling, never by variant, so a case-only twin of a
            // page key (`save`/`Save`) takes a numbered variant instead of
            // stopping the build; two PAGE keys colliding is an authoring
            // mistake and stays one.
            if keys.origins[i] == "runtime" {
                let mut n = 2;
                while variants.iter().any(|x| *x == format!("{v}_{n}")) {
                    n += 1;
                }
                v = format!("{v}_{n}");
            } else {
                return Err(format!("translation keys `{}` and `{name}` both become `Key::{v}` — rename one\n", keys.names[j]));
            }
        }
        variants.push(v);
    }
    out.push_str("/// Every translation key a page names, by `KeyId`: (key as written, its English).\n");
    out.push_str("pub static KEYS: &[(&str, &str)] = &[\n");
    for (name, english) in keys.names.iter().zip(&keys.english) {
        out.push_str(&format!("    ({name:?}, {english:?}),\n"));
    }
    out.push_str("];\n\n");
    out.push_str("/// The translation keys as code: `Key::Ok.id()` indexes `KEYS`; a key no page declares does not compile.\n");
    out.push_str("#[allow(clippy::enum_variant_names, non_camel_case_types)]\n#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]\n#[repr(u32)]\npub enum Key {\n");
    for (i, v) in variants.iter().enumerate() {
        out.push_str(&format!("    {v} = {i},\n"));
    }
    out.push_str("}\n\n");
    out.push_str("impl Key {\n    /// The key spelled as the `.gogo` files (and translation files) write it.\n    pub fn from_name(name: &str) -> Option<Key> {\n        match name {\n");
    for (i, (name, v)) in keys.names.iter().zip(&variants).enumerate() {
        if !keys.is_gone(KeyId::from_index(i)) {
            out.push_str(&format!("            {name:?} => Some(Key::{v}),\n"));
        }
    }
    out.push_str("            _ => None,\n        }\n    }\n\n    pub const fn id(self) -> gogo_ui::KeyId {\n        gogo_ui::KeyId::new(self as u32)\n    }\n}\n\n");
    out.push_str("impl gogo_ui::KeyName for Key {\n    fn id(self) -> gogo_ui::KeyId {\n        gogo_ui::KeyId::new(self as u32)\n    }\n}\n\n");
    Ok(out)
}

/// `pub static SLICES`: every atlas slice of the build, by
/// `ImageKey::slice_index`. Every page's `slices` points here, so the
/// table exists once in the program and no page copies it.
pub fn emit_slices(slices: &[ImageSlice]) -> String {
    let mut out = format!("/// Every atlas slice (`atlas` lines), by `ImageKey::slice_index`: the picture it is cut from and where. Every page points here.\npub static SLICES: [gogo_ui::page::ImageSlice; {}] = [\n", slices.len());
    for s in slices {
        out.push_str(&format!("    gogo_ui::page::ImageSlice {{ picture: gogo_ui::ImageKey::new({}), rect: {:?}, edge: {:?}, untrimmed: {:?} }},\n", s.picture.index(), s.rect, s.edge, s.untrimmed));
    }
    out.push_str("];\n\n");
    out
}

/// One page of a build, as `build_pages` met it: its module, its file
/// (empty for a page with no file), the files it read through `uses` and
/// the `reload::TextStamp` of all of them.
pub struct BuiltPageRow {
    pub module: String,
    pub file: String,
    pub uses: Vec<String>,
    pub text: u64,
}

/// `pub static BUILD`: everything a hot reload needs to know about the
/// build (`reload::BuildTables`), pointing at the tables emitted above it
/// (`KEYS`, `IMAGES`, `SLICES`, every page's `PAGE`).
///
/// Needed so a host hands a reload ONE thing: a table added to a build
/// later reaches every host through this constant, with no host code
/// changed. A program that never reloads does not reference it, so the
/// linker leaves it out.
pub fn emit_build(pages: &[BuiltPageRow], atlases: &[AtlasDecl], behaviors: &[BehaviorSpec], require_keys: bool, widgets: &[WidgetInfo]) -> String {
    let key = |k: &ImageKey| format!("gogo_ui::ImageKey::new({})", k.index());
    let mut out = String::from("/// Everything a hot reload needs to know about this build: hand it whole to `gogo_ui::reload::Reloader::new`.\npub static BUILD: gogo_ui::reload::BuildTables<'static> = gogo_ui::reload::BuildTables {\n    keys: KEYS,\n    images: IMAGES,\n    slices: &SLICES,\n    atlases: &[\n");
    for a in atlases {
        let shape: String = match &a.shape {
            AtlasShape::Grid(keys) => format!("gogo_ui::reload::BuiltShape::Grid(&[{}])", keys.iter().map(key).collect::<Vec<_>>().join(", ")),
            AtlasShape::Named(list) => format!("gogo_ui::reload::BuiltShape::Named(&[{}])", list.iter().map(|(n, k)| format!("({n:?}, {})", key(k))).collect::<Vec<_>>().join(", ")),
            AtlasShape::Whole(k) => format!("gogo_ui::reload::BuiltShape::Whole({})", key(k)),
        };
        out.push_str(&format!("        gogo_ui::reload::BuiltAtlas {{ name: {:?}, said: &[{}], shape: {shape} }},\n", a.name, a.said.iter().map(|s| s.to_string()).collect::<Vec<_>>().join(", ")));
    }
    out.push_str("    ],\n");
    out.push_str("    behaviors: &[\n");
    for b in behaviors {
        out.push_str(&format!("        gogo_ui::page::BehaviorSpec {{ name: {:?}, slots: &{:?}, keys: {}, payload: gogo_ui::Payload::{:?} }},\n", b.name, b.slots, b.keys, b.payload));
    }
    out.push_str(&format!("    ],\n    require_keys: {require_keys},\n    widgets_with_code: &["));
    let with_code: Vec<String> = widgets.iter().filter_map(|w| w.code.as_ref().map(|path| format!("({:?}, {path:?})", w.name))).collect();
    out.push_str(&with_code.join(", "));
    out.push_str("],\n    pages: &[\n");
    for p in pages {
        out.push_str(&format!("        gogo_ui::reload::BuiltPage {{ file: {:?}, page: &{}::PAGE, uses: &{:?}, text: {} }},\n", p.file, p.module, p.uses, p.text));
    }
    out.push_str("    ],\n};\n\n");
    out
}

/// `pub mod atlas`: the build's atlases as code, spelled the way the
/// `.gogo` files spell them — a grid is an array (`ANIMALS[12]` is
/// `animals[12]`), named slices a module (`toolbar::PLAY` is
/// `toolbar.play`), a whole picture one id (`BUBBLE` is `bubble`). `Err`
/// when two atlas names become the same Rust name.
///
/// Needed because code picks slices too (a sticker page fills its tiles
/// from a table), and a typed constant is found by grep and checked by
/// the compiler, where a string lookup would fail at run time.
pub fn emit_atlases(atlases: &[AtlasDecl]) -> Result<String, String> {
    let mut out = String::from("/// The build's atlases (`atlas` lines), named as the `.gogo` files name them.\n#[allow(dead_code, unused_imports)]\npub mod atlas {\n    use super::gogo_ui;\n    use gogo_ui::ImageKey;\n\n");
    let mut taken: Vec<(String, &str)> = Vec::new();
    let key = |k: &ImageKey| format!("ImageKey::new({})", k.index());
    for a in atlases {
        let from = if a.origin.is_empty() { String::new() } else { format!(" ({})", a.origin) };
        let rust_name: String = match &a.shape {
            AtlasShape::Named(_) => field_name(&a.name),
            _ => snake_case(&a.name).to_ascii_uppercase(),
        };
        if let Some((_, other)) = taken.iter().find(|(n, _)| n.trim_start_matches("r#").eq_ignore_ascii_case(rust_name.trim_start_matches("r#"))) {
            return Err(format!("atlases `{other}` and `{}` both become `atlas::{rust_name}` in code — rename one\n", a.name));
        }
        taken.push((rust_name.clone(), &a.name));
        match &a.shape {
            AtlasShape::Grid(keys) => {
                out.push_str(&format!("    /// `atlas {}`{from}: {} cells, `{}[i]` in a `.gogo` file.\n", a.name, keys.len(), a.name));
                out.push_str(&format!("    pub const {rust_name}: [ImageKey; {}] = [{}];\n\n", keys.len(), keys.iter().map(key).collect::<Vec<_>>().join(", ")));
            }
            AtlasShape::Whole(k) => {
                out.push_str(&format!("    /// `atlas {}`{from}: the whole picture, `source={}` in a `.gogo` file.\n", a.name, a.name));
                out.push_str(&format!("    pub const {rust_name}: ImageKey = {};\n\n", key(k)));
            }
            AtlasShape::Named(list) => {
                out.push_str(&format!("    /// `atlas {}`{from}: `{}.<slice>` in a `.gogo` file.\n    pub mod {rust_name} {{\n        use super::gogo_ui;\n        use gogo_ui::ImageKey;\n", a.name, a.name));
                let mut consts: Vec<String> = Vec::new();
                for (sname, k) in list {
                    let c = snake_case(sname).to_ascii_uppercase();
                    if consts.contains(&c) {
                        return Err(format!("atlas `{}`: two slices become `atlas::{rust_name}::{c}` in code — rename one\n", a.name));
                    }
                    out.push_str(&format!("        pub const {c}: ImageKey = {};\n", key(k)));
                    consts.push(c);
                }
                out.push_str("    }\n\n");
            }
        }
    }
    out.push_str("}\n\n");
    Ok(out)
}

/// What a build knows of its widgets: each one's code, if it has some,
/// and its signals (`Compiled::widgets`, every page's compile).
#[derive(Clone, Copy, Default)]
pub struct WidgetCode<'a> {
    pub widgets: &'a [WidgetInfo],
}

impl WidgetCode<'_> {
    /// The path of `widget`'s struct, when the widget has code.
    pub fn path(&self, widget: &str) -> Option<&str> {
        self.widgets.iter().find(|w| w.name == widget).and_then(|w| w.code.as_deref())
    }

    /// `widget`'s signals, none when it has no `signal` line.
    pub fn signals_of(&self, widget: &str) -> &[SignalDecl] {
        self.widgets.iter().find(|w| w.name == widget).map(|w| w.signals.as_slice()).unwrap_or(&[])
    }

    fn has_any_code(&self) -> bool {
        self.widgets.iter().any(|w| w.code.is_some())
    }
}

/// One instance with code that a level (a page, or a widget's body)
/// routes to.
#[derive(Clone, Debug)]
struct CodeSlot {
    /// The field of the level's `Widgets` (`brush_options`, or
    /// `panel_slider` for one inside an instance without code).
    field: String,
    widget: String,
    /// The path of the widget's struct.
    path: String,
    /// The instance's names below the level's names (`brush_options`,
    /// `panel.slider`).
    names: String,
    /// The instance's root in the page the build read it from: its
    /// placement's wiring sits there (`compile::code_signal_wire`).
    root: NodeId,
}

/// The instances with code among `entries`, a level's names: each one is
/// a slot; the body of an instance without code is searched, and a slot
/// found there is named by its path (`panel_slider`).
fn code_slots(entries: &[(String, NameEntry)], field_prefix: &str, names_prefix: &str, code: &WidgetCode<'_>, out: &mut Vec<CodeSlot>) {
    for (field, entry) in entries {
        let NameEntry::Instance { widget, body, root } = entry else { continue };
        let field_here: String = if field_prefix.is_empty() { field.trim_start_matches("r#").to_string() } else { format!("{field_prefix}_{}", field.trim_start_matches("r#")) };
        let names_here: String = if names_prefix.is_empty() { field.clone() } else { format!("{names_prefix}.{field}") };
        match code.path(widget) {
            Some(path) => out.push(CodeSlot { field: field_here, widget: widget.clone(), path: path.to_string(), names: names_here, root: *root }),
            None => code_slots(body, &field_here, &names_here, code, out),
        }
    }
}

/// For each node of `page`: whether it is an instance of a widget with
/// code, or inside one.
fn inside_code(page: &Page, code: &WidgetCode<'_>) -> Vec<bool> {
    let mut inside: Vec<bool> = vec![false; page.nodes.len()];
    if !code.has_any_code() {
        return inside;
    }
    for (index, is_inside) in inside.iter_mut().enumerate() {
        let mut at: NodeId = NodeId::from_index(index);
        loop {
            let here: &Node = &page.nodes[at.index()];
            if here.widget != NO_STR && code.path(page.str(here.widget)).is_some() {
                *is_inside = true;
                break;
            }
            at = page.written_in(at);
            if at == NO_NODE {
                break;
            }
        }
    }
    inside
}

/// `Err` naming an instance of a widget with code that no routing
/// reaches: an instance with no name, or one in a repeat's row. Its code
/// would never hear a tap.
fn check_code_reached(page: &Page, entries: &[(String, NameEntry)], code: &WidgetCode<'_>) -> Result<(), String> {
    if !code.has_any_code() {
        return Ok(());
    }
    let mut reached: Vec<NodeId> = Vec::new();
    fn walk(entries: &[(String, NameEntry)], code: &WidgetCode<'_>, reached: &mut Vec<NodeId>) {
        for (_, entry) in entries {
            if let NameEntry::Instance { root, widget, body } = entry {
                if code.path(widget).is_some() {
                    reached.push(*root);
                }
                walk(body, code, reached);
            }
        }
    }
    walk(entries, code, &mut reached);
    let inside: Vec<bool> = inside_code(page, code);
    for (repeat, prefix) in repeat_templates(page) {
        if !inside[repeat.index()] && let Ok(row) = row_entries(page, repeat, &prefix) {
            walk(&row, code, &mut reached);
        }
    }
    for (index, node) in page.nodes.iter().enumerate() {
        if node.widget == NO_STR || code.path(page.str(node.widget)).is_none() || reached.contains(&NodeId::from_index(index)) {
            continue;
        }
        let name: &str = if node.name == NO_STR { "(no name)" } else { page.str(node.name) };
        return Err(format!("the instance `{name}` of widget `{}` has code, and no routing reaches it: give it a name; in a repeat's row, put it inside a node of the row (a row that is itself the widget is not routed), and keep the repeat out of a widget with code\n", page.str(node.widget)));
    }
    Ok(())
}

/// What `signal_arms` writes for a signal a widget raises: its handler's
/// name, whether the line raises a signal of its own (`emit`), and the
/// value it carries; `None` writes no arm.
type SignalCall<'a> = dyn Fn(&str, bool, Option<&str>) -> Option<String> + 'a;

/// A widget's body as its first instance shows it: the page, the
/// instance's root and the names inside it.
type WidgetBody<'p> = (&'p Page, NodeId, Vec<(String, NameEntry)>);

/// The arms of the `match signal` a level writes for `slot`: each of the
/// slot widget's signals goes where its placement wires it. `to` makes
/// the call from a target: `Named(n)` / `Emit(n)` with the value or
/// `None`. `enums` is how the level reaches the build's `<Widget>Signal`
/// enums (`super::` from a page's module).
///
/// A signal wired to an action (`go`, `toggle`, `play`) is kept in
/// `signals_with_actions`, carried out once the widget's code returns
/// (`slot_route_arm`).
///
/// Returns the arms, and whether one keeps a signal for its action.
fn signal_arms(page: &Page, slot: &CodeSlot, code: &WidgetCode<'_>, to: &SignalCall<'_>, enums: &str, indent: &str) -> (String, bool) {
    let signals: &[SignalDecl] = code.signals_of(&slot.widget);
    if signals.is_empty() {
        return ("match signal {}".to_string(), false);
    }
    let wiring: Vec<(SignalDecl, &OnHandler)> = wiring_of(page, slot.root, code);
    let signal_enum: String = format!("{enums}{}Signal", pascal_case(&slot.widget));
    let mut s = String::from("match signal {\n");
    let mut unwired: usize = 0;
    let mut has_actions: bool = false;
    for decl in signals {
        let variant: String = key_variant(&decl.name);
        // A value the target does not carry (a signal forwarded as one
        // with no value) is matched and dropped: bound, it would be a
        // warning in the app's build.
        let mut bind: &str = if decl.ty.is_some() { "(_)" } else { "" };
        let target: Option<String> = wiring.iter().find(|(d, _)| d.name == decl.name).and_then(|(_, h)| {
            let name: &str = match h.action {
                Action::Named(id) => page.str(id),
                Action::Emit(id) => page.str(id),
                Action::Go(_) | Action::ToggleArrangement(_) | Action::GoInWidget(_) | Action::ToggleInWidget(_) | Action::Play(_) => {
                    has_actions = true;
                    return Some(format!("signals_with_actions.push({:?})", decl.name));
                }
            };
            let is_emit: bool = matches!(h.action, Action::Emit(_));
            let value: Option<&str> = match h.value {
                HandlerValue::NoValue => None,
                _ => decl.ty.as_ref().map(|_| "value"),
            };
            if value.is_some() {
                bind = "(value)";
            }
            to(name, is_emit, value)
        });
        match target {
            Some(call) => s.push_str(&format!("{indent}    {signal_enum}::{variant}{bind} => {call},\n")),
            None => unwired += 1,
        }
    }
    if unwired > 0 {
        s.push_str(&format!("{indent}    _ => {{}}\n"));
    }
    s.push_str(&format!("{indent}}}"));
    (s, has_actions)
}

/// One slot's arm of a level's `match slot`: the slot widget's routing,
/// its signals going where `arms` (`signal_arms`) sends them, then the
/// actions its placement wires to signals, carried out on the instance's
/// root once the widget's code has returned. `names` is how the level
/// reaches its names (`NAMES`, `self.names`).
///
/// Needed because the widget's code holds the page and its runtime while
/// it raises a signal: an action waits until the code returns, and runs
/// before the page's handlers, as an event's action does.
fn slot_route_arm(index: usize, slot: &CodeSlot, names: &str, arms: &(String, bool), indent: &str) -> String {
    let (arms, has_actions) = arms;
    let mut s: String = format!("{indent}    {index} => {{\n");
    if *has_actions {
        s.push_str(&format!("{indent}        let mut signals_with_actions: gogo_ui::Signals<&'static str> = gogo_ui::Signals::new();\n"));
    }
    s.push_str(&format!("{indent}        gogo_ui::Widget::route(&mut self.{}, page, rt, event, &mut |signal| {arms});\n", slot.field));
    if *has_actions {
        s.push_str(&format!("{indent}        for signal in signals_with_actions.drain() {{\n{indent}            rt.carry_out_signal_action(page, {names}.{}.root, signal);\n{indent}        }}\n", slot.names));
    }
    s.push_str(&format!("{indent}        true\n{indent}    }}\n"));
    s
}

/// The routing loop of a level: walks up from `event.node`, and keeps the
/// outermost slot whose root it passes (a slot inside a slot is the outer
/// slot's to route). `names` is how the level reaches its names (`NAMES`,
/// `self.names`); `stop` ends the walk at the level's own root, or `None`
/// for a page. `arms` gives each slot's `match signal`.
fn route_body(slots: &[CodeSlot], names: &str, stop: Option<&str>, arms: &dyn Fn(&CodeSlot) -> (String, bool), indent: &str) -> String {
    let mut s = String::new();
    s.push_str(&format!("{indent}let mut at: gogo_ui::NodeId = event.node;\n"));
    s.push_str(&format!("{indent}let mut slot: usize = usize::MAX;\n"));
    s.push_str(&format!("{indent}while at != gogo_ui::NO_NODE && at.index() < page.nodes.len() {{\n"));
    if let Some(stop) = stop {
        s.push_str(&format!("{indent}    if at == {stop} {{\n{indent}        break;\n{indent}    }}\n"));
    }
    for (index, slot) in slots.iter().enumerate() {
        s.push_str(&format!("{indent}    if at == {names}.{}.root {{\n{indent}        slot = {index};\n{indent}    }}\n", slot.names));
    }
    s.push_str(&format!("{indent}    at = rt.written_in(page, at);\n{indent}}}\n"));
    s.push_str(&format!("{indent}match slot {{\n"));
    for (index, slot) in slots.iter().enumerate() {
        s.push_str(&slot_route_arm(index, slot, names, &arms(slot), indent));
    }
    s.push_str(&format!("{indent}    _ => false,\n{indent}}}\n"));
    s
}

/// A `WidgetSet`'s `needs_frames`: true when a slot, or a row's
/// instance, needs more frames.
///
/// Needed as one expression that stops at first true: asked at the end
/// of a frame that would be the last.
fn needs_frames_forward(slots: &[CodeSlot], rows: &[CodeRows], indent: &str) -> String {
    let mut asks: Vec<String> = Vec::new();
    for slot in slots {
        asks.push(format!("gogo_ui::Widget::needs_frames_all(&self.{})", slot.field));
    }
    for row in rows {
        asks.push(format!("self.{}.iter().any(|one| gogo_ui::WidgetSet::needs_frames(one))", row.field));
    }
    let ask: String = if asks.is_empty() { "false".to_string() } else { asks.join(" || ") };
    format!("{indent}fn needs_frames(&self) -> bool {{\n{indent}    {ask}\n{indent}}}\n\n")
}

/// The rest of a `WidgetSet` impl: `load`, `frame`, `needs_frames` and
/// `after_layout` of every slot, in the file's order.
fn set_forwards(slots: &[CodeSlot], indent: &str) -> String {
    let mut s = String::new();
    s.push_str(&format!("{indent}fn load(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime) {{\n"));
    for slot in slots {
        s.push_str(&format!("{indent}    gogo_ui::Widget::load_all(&mut self.{}, page, rt);\n", slot.field));
    }
    s.push_str(&format!("{indent}}}\n\n"));
    s.push_str(&format!("{indent}fn frame(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, dt_sec: f32) {{\n"));
    for slot in slots {
        s.push_str(&format!("{indent}    gogo_ui::Widget::frame_all(&mut self.{}, page, rt, dt_sec);\n", slot.field));
    }
    s.push_str(&format!("{indent}}}\n\n"));
    s.push_str(&needs_frames_forward(slots, &[], indent));
    s.push_str(&format!("{indent}fn after_layout(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, rects: &[gogo_ui::RectEpx]) {{\n"));
    for slot in slots {
        s.push_str(&format!("{indent}    gogo_ui::Widget::after_layout_all(&mut self.{}, page, rt, rects);\n", slot.field));
    }
    s.push_str(&format!("{indent}}}\n"));
    s
}

/// The call a page writes for a signal wired to its handler `name`.
fn page_call(name: &str, value: Option<&str>, row: Option<&str>) -> String {
    let variant: String = pascal_case(name);
    match (row, value) {
        (None, None) => format!("heard(Handler::{variant})"),
        (None, Some(v)) => format!("heard(Handler::{variant}({v}))"),
        (Some(r), None) => format!("heard(Handler::{variant}({r}))"),
        (Some(r), Some(v)) => format!("heard(Handler::{variant}({r}, {v}))"),
    }
}

/// A page's `Widgets`: one field per instance with code, made from the
/// page's `NAMES`, and its `WidgetSet<Handler>` (the routing).
fn emit_page_widgets(page: &Page, slots: &[CodeSlot], rows: &[CodeRows], code: &WidgetCode<'_>) -> String {
    let mut s = String::new();
    for row in rows {
        s.push_str(&emit_row_widgets(page, row, code));
    }
    s.push_str("\n    /// The page's instances of widgets with code, one field each, and one struct per row of each repeat with such widgets in its rows. The page's code owns it, calls an instance directly, and hands it the page's events (`gogo_ui::WidgetSet::route`).\n    pub struct Widgets {\n");
    for slot in slots {
        s.push_str(&format!("        pub {}: {},\n", slot.field, slot.path));
    }
    for row in rows {
        s.push_str(&format!("        /// One per row `repeat {}` made, in the order they were made.\n        pub {}: gogo_ui::Rows<{}>,\n", row.repeat_name, row.field, row.row_struct));
    }
    s.push_str("    }\n\n    impl Widgets {\n        /// Every instance over its names; nothing is written into the page until `load`.\n        pub fn new() -> Widgets {\n            Widgets {\n");
    for slot in slots {
        s.push_str(&format!("                {}: <{} as gogo_ui::Widget>::new(&NAMES.{}),\n", slot.field, slot.path, slot.names));
    }
    for row in rows {
        s.push_str(&format!("                {}: gogo_ui::Rows::new(),\n", row.field));
    }
    s.push_str("            }\n        }\n\n");
    s.push_str("        /// Makes and loads the struct of every row made since the last call. The routing calls it at load, before each event and after each layout; a page that made rows and writes into their widgets at once calls it first.\n");
    if rows.is_empty() {
        // Nothing to make: the page and the runtime stay unused, said so,
        // or they are a warning in the app's build.
        s.push_str("        pub fn sync_rows(&mut self, _page: &mut gogo_ui::Page, _rt: &mut gogo_ui::Runtime) {\n");
    } else {
        s.push_str("        pub fn sync_rows(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime) {\n");
    }
    for row in rows {
        s.push_str(&format!("            self.{}.sync(page, rt, NAMES.{}, |row, root| {}::new(row, &NAMES.{}.at(root)), |row, page, rt| gogo_ui::WidgetSet::load(row, page, rt));\n", row.field, row.repeat_names, row.row_struct, row.repeat_names));
    }
    s.push_str("        }\n    }\n\n    impl Default for Widgets {\n        fn default() -> Widgets {\n            Widgets::new()\n        }\n    }\n\n");
    let arms = |slot: &CodeSlot| signal_arms(page, slot, code, &|name, _is_emit, value| Some(page_call(name, value, None)), "super::", "                    ");
    let body: String = route_body_with_rows(slots, rows, &arms, "            ");
    // No signal reaches the page (a widget that raises none, a placement
    // that wires none): `heard` stays unused, said so, or it is a warning
    // in the app's build.
    let heard: &str = if body.contains("heard") { "heard" } else { "_heard" };
    s.push_str(&format!("    impl gogo_ui::WidgetSet<Handler> for Widgets {{\n        fn route(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, event: &gogo_ui::Event, {heard}: &mut dyn FnMut(Handler)) -> bool {{\n"));
    s.push_str("            self.sync_rows(page, rt);\n");
    s.push_str(&body);
    s.push_str("        }\n\n");
    s.push_str(&set_forwards_with_rows(slots, rows, "        "));
    s.push_str("    }\n");
    s
}

/// A repeat at page level whose rows hold widgets with code.
#[derive(Clone, Debug)]
struct CodeRows {
    /// The repeat's name in the file (`bigRows`, `zoom/list`).
    repeat_name: String,
    /// Its field of the page's `Widgets` (`big_rows`).
    field: String,
    /// How the page's names reach the repeat node (`big_rows`, `zoom.list`).
    repeat_names: String,
    /// The type of one row's names, as the page's module writes it
    /// (`BigRowsSlot`, `super::ZoomListSlot`).
    slot_struct: String,
    /// One row's widgets with code (`BigRowsWidgets`).
    row_struct: String,
    /// `.node()` when the row's root is a Surface, else nothing.
    root_suffix: String,
    /// The instances with code of one row, below the row's names; their
    /// roots are the template's.
    slots: Vec<CodeSlot>,
    /// The repeat is a List's or a Tree's: a signal of a row reaches the page with
    /// the row's key first, where another repeat's has the row's place.
    takes_key: bool,
}

/// The names of one row of `repeat` below the row's root (`prefix` is
/// `<repeat>/item`): the root is the row itself, the `root` field of its
/// `<Repeat>Slot`, never one of these.
fn row_entries(page: &Page, repeat: NodeId, prefix: &str) -> Result<Vec<(String, NameEntry)>, String> {
    let template: NodeId = page.repeats.iter().find(|r| r.node == repeat).map(|r| r.template).expect("a repeat has a template");
    Ok(name_entries(page, prefix)?.into_iter().filter(|(_, e)| !matches!(e, NameEntry::Node(n) | NameEntry::Surface(n, _) if *n == template) && !matches!(e, NameEntry::Instance { root, .. } if *root == template)).collect())
}

/// The repeats of `page`, outside every instance with code, whose rows
/// hold instances with code.
fn code_rows(page: &Page, code: &WidgetCode<'_>) -> Result<Vec<CodeRows>, String> {
    let mut out: Vec<CodeRows> = Vec::new();
    if !code.has_any_code() {
        return Ok(out);
    }
    let inside: Vec<bool> = inside_code(page, code);
    for (repeat, prefix) in repeat_templates(page) {
        if inside[repeat.index()] {
            continue;
        }
        let template: NodeId = page.repeats.iter().find(|r| r.node == repeat).map(|r| r.template).expect("a repeat has a template");
        let entries: Vec<(String, NameEntry)> = row_entries(page, repeat, &prefix)?;
        let mut slots: Vec<CodeSlot> = Vec::new();
        code_slots(&entries, "", "", code, &mut slots);
        if slots.is_empty() {
            continue;
        }
        let name: String = page.str(page.nodes[repeat].name).to_string();
        if page.repeats.iter().any(|r| r.node == repeat && r.is_windowed) {
            return Err(format!("G9022: repeat `{name}`: its rows hold a widget with `code`, and their List has `row_height=`, which uses a row again for another item as it scrolls — what the widget's code keeps would be the other item's. Take `row_height=` off, or use a widget with no `code`: its signals reach the page with the item's key\n"));
        }
        let takes_key: bool = rows_have_keys(page, repeat);
        let joined: String = name.replace('/', "_");
        let pascal: String = pascal_case(&joined);
        let root_suffix: String = if matches!(node_entry(page, template), NameEntry::Surface(..)) { ".node()".to_string() } else { String::new() };
        let slot_struct: String = row_type(&row_shape(page, repeat)?);
        out.push(CodeRows { field: snake_case(&joined), repeat_names: name.split('/').map(field_name).collect::<Vec<String>>().join("."), slot_struct, row_struct: format!("{pascal}Widgets"), root_suffix, repeat_name: name, slots, takes_key });
    }
    Ok(out)
}

/// One row's struct of a repeat with widgets with code: `<Repeat>Widgets`
/// over the row's names and its place, and its routing to the page's
/// `Handler`.
fn emit_row_widgets(page: &Page, row: &CodeRows, code: &WidgetCode<'_>) -> String {
    let mut s = String::new();
    s.push_str(&format!("\n    /// The widgets with code in one row of `repeat {}`, the row's names and its place among the rows.\n    pub struct {} {{\n        pub names: {},\n        /// The row's place among the rows `repeat {}` made.\n        pub row: usize,\n", row.repeat_name, row.row_struct, row.slot_struct, row.repeat_name));
    // A List's or a Tree's row tells the page its key. Kept on the row so a signal
    // costs one copy of it: the row's item is asked for its key at each
    // event, and the key is copied here only when it is another one.
    if row.takes_key {
        s.push_str("        /// The key of the item the row showed at its last event.\n        pub key: gogo_ui::ItemKey,\n");
    }
    for slot in &row.slots {
        s.push_str(&format!("        pub {}: {},\n", slot.field, slot.path));
    }
    s.push_str(&format!("    }}\n\n    impl {} {{\n        /// Every instance of the row `names` names, the `row`-th the repeat made.\n        pub fn new(row: usize, names: &{}) -> {} {{\n            {} {{\n                names: *names,\n                row,\n", row.row_struct, row.slot_struct, row.row_struct, row.row_struct));
    if row.takes_key {
        s.push_str("                key: gogo_ui::ItemKey::Int(0),\n");
    }
    for slot in &row.slots {
        s.push_str(&format!("                {}: <{} as gogo_ui::Widget>::new(&names.{}),\n", slot.field, slot.path, slot.names));
    }
    s.push_str("            }\n        }\n    }\n\n");
    let carried: &str = if row.takes_key { "key.clone()" } else { "row" };
    let arms = |slot: &CodeSlot| signal_arms(page, slot, code, &|name, _is_emit, value| Some(page_call(name, value, Some(carried))), "super::", "                    ");
    let stop: String = format!("self.names.root{}", row.root_suffix);
    let body: String = route_body(&row.slots, "self.names", Some(&stop), &arms, "            ");
    // The row's place goes only into what reaches the page: with no signal
    // that does, `heard` and the place stay unused (see `emit_page_widgets`).
    if body.contains("heard") && row.takes_key {
        s.push_str(&format!("    impl gogo_ui::WidgetSet<Handler> for {} {{\n        fn route(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, event: &gogo_ui::Event, heard: &mut dyn FnMut(Handler)) -> bool {{\n            match rt.item_key(page, self.names.root{}) {{\n                Some(now) if *now != self.key => self.key = now.clone(),\n                Some(_) => {{}}\n                None => return false,\n            }}\n            let key: &gogo_ui::ItemKey = &self.key;\n", row.row_struct, row.root_suffix));
    } else if body.contains("heard") {
        s.push_str(&format!("    impl gogo_ui::WidgetSet<Handler> for {} {{\n        fn route(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, event: &gogo_ui::Event, heard: &mut dyn FnMut(Handler)) -> bool {{\n            let row: usize = self.row;\n", row.row_struct));
    } else {
        s.push_str(&format!("    impl gogo_ui::WidgetSet<Handler> for {} {{\n        fn route(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, event: &gogo_ui::Event, _heard: &mut dyn FnMut(Handler)) -> bool {{\n", row.row_struct));
    }
    s.push_str(&body);
    s.push_str("        }\n\n");
    s.push_str(&set_forwards(&row.slots, "        "));
    s.push_str("    }\n");
    s
}

/// The page's routing loop with rows: as `route_body`, and a row root it
/// passes picks that row's struct.
fn route_body_with_rows(slots: &[CodeSlot], rows: &[CodeRows], arms: &dyn Fn(&CodeSlot) -> (String, bool), indent: &str) -> String {
    let mut s = String::new();
    s.push_str(&format!("{indent}let mut at: gogo_ui::NodeId = event.node;\n"));
    s.push_str(&format!("{indent}let mut slot: usize = usize::MAX;\n"));
    // Only a page with rows picks one: without, the count would be a
    // warning in the app's build.
    if !rows.is_empty() {
        s.push_str(&format!("{indent}let mut row: usize = 0;\n"));
    }
    s.push_str(&format!("{indent}while at != gogo_ui::NO_NODE && at.index() < page.nodes.len() {{\n"));
    for (index, slot) in slots.iter().enumerate() {
        s.push_str(&format!("{indent}    if at == NAMES.{}.root {{\n{indent}        slot = {index};\n{indent}    }}\n", slot.names));
    }
    for (place, rows_here) in rows.iter().enumerate() {
        let index: usize = slots.len() + place;
        s.push_str(&format!("{indent}    if let Some(found) = self.{}.iter().position(|one| one.names.root{} == at) {{\n{indent}        slot = {index};\n{indent}        row = found;\n{indent}    }}\n", rows_here.field, rows_here.root_suffix));
    }
    s.push_str(&format!("{indent}    at = rt.written_in(page, at);\n{indent}}}\n"));
    s.push_str(&format!("{indent}match slot {{\n"));
    for (index, slot) in slots.iter().enumerate() {
        s.push_str(&slot_route_arm(index, slot, "NAMES", &arms(slot), indent));
    }
    for (place, rows_here) in rows.iter().enumerate() {
        let index: usize = slots.len() + place;
        s.push_str(&format!("{indent}    {index} => gogo_ui::WidgetSet::route(&mut self.{}[row], page, rt, event, heard),\n", rows_here.field));
    }
    s.push_str(&format!("{indent}    _ => false,\n{indent}}}\n"));
    s
}

/// The rest of the page's `WidgetSet` impl with rows: the slots and every
/// row. `load` and `after_layout` first make the rows made since the last
/// call; `frame` does not: a row made since the last layout is made after
/// the next one, and its first `frame` comes the frame after.
fn set_forwards_with_rows(slots: &[CodeSlot], rows: &[CodeRows], indent: &str) -> String {
    let mut s = String::new();
    s.push_str(&format!("{indent}fn load(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime) {{\n"));
    for slot in slots {
        s.push_str(&format!("{indent}    gogo_ui::Widget::load_all(&mut self.{}, page, rt);\n", slot.field));
    }
    s.push_str(&format!("{indent}    self.sync_rows(page, rt);\n{indent}}}\n\n"));
    if !slots.is_empty() {
        s.push_str(&format!("{indent}fn load_new(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, is_new: &dyn Fn(gogo_ui::NodeId) -> bool) {{\n"));
        for slot in slots {
            s.push_str(&format!("{indent}    if is_new(NAMES.{}.root) {{\n{indent}        gogo_ui::Widget::load_all(&mut self.{}, page, rt);\n{indent}    }}\n", slot.names, slot.field));
        }
        s.push_str(&format!("{indent}}}\n\n"));
    }
    s.push_str(&format!("{indent}fn frame(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, dt_sec: f32) {{\n"));
    for slot in slots {
        s.push_str(&format!("{indent}    gogo_ui::Widget::frame_all(&mut self.{}, page, rt, dt_sec);\n", slot.field));
    }
    for row in rows {
        s.push_str(&format!("{indent}    for one in self.{}.iter_mut() {{\n{indent}        gogo_ui::WidgetSet::frame(one, page, rt, dt_sec);\n{indent}    }}\n", row.field));
    }
    s.push_str(&format!("{indent}}}\n\n"));
    s.push_str(&needs_frames_forward(slots, rows, indent));
    s.push_str(&format!("{indent}fn after_layout(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, rects: &[gogo_ui::RectEpx]) {{\n{indent}    self.sync_rows(page, rt);\n"));
    for slot in slots {
        s.push_str(&format!("{indent}    gogo_ui::Widget::after_layout_all(&mut self.{}, page, rt, rects);\n", slot.field));
    }
    for row in rows {
        s.push_str(&format!("{indent}    for one in self.{}.iter_mut() {{\n{indent}        gogo_ui::WidgetSet::after_layout(one, page, rt, rects);\n{indent}    }}\n", row.field));
    }
    s.push_str(&format!("{indent}}}\n"));
    s
}

/// The handlers the file of a widget with code names, read from one
/// instance (`root`): the `on:` lines of its own nodes (not of a widget
/// with code inside it), and the signals of the widgets with code inside
/// it that their placements wire to one (`slots`).
fn widget_handlers(page: &Page, root: NodeId, slots: &[CodeSlot], code: &WidgetCode<'_>, widget: &str) -> Result<Vec<HandlerVariant>, String> {
    let level: String = format!("widget `{widget}`");
    let mut list: Vec<HandlerVariant> = Vec::new();
    let inner_roots: Vec<NodeId> = slots.iter().map(|slot| slot.root).collect();
    for (index, node) in page.nodes.iter().enumerate() {
        let id: NodeId = NodeId::from_index(index);
        if !is_written_under(page, id, root) && id != root {
            continue;
        }
        // A node inside a widget with code inside this one is that
        // widget's; its root's wiring is this one's (below).
        if inner_roots.iter().any(|inner| is_written_under(page, id, *inner) || id == *inner) {
            continue;
        }
        for h in &page.handlers[node.handlers.0 as usize..(node.handlers.0 + node.handlers.1) as usize] {
            // This instance's own wiring is the level around it.
            if id == root && is_wiring(page, id, h, code) {
                continue;
            }
            if let (Action::Named(_), Some(v)) = (h.action, node_variant(page, h, carries_row(page, id, root), (&widget_arrangement_enum(widget), "gogo_ui::WidgetArrangementName"))) {
                // A Tabs or a Dock in the widget's body: a handler of its
                // tab carries the tab, and one of a Tree's row the row's
                // key, as on a page. Not one around the widget: a copy in
                // a page's tab knows nothing of that tab.
                let tabs: Option<NodeId> = tabs_of_handler(page, id, page.str(h.event)).filter(|tabs| *tabs == root || page.is_under(*tabs, root));
                let mut v: HandlerVariant = with_text_place(page, with_key(with_tab(page, v, tabs), takes_row_key(page, id, page.str(h.event))), id);
                v.tab = v.tab.map(|tab| plain_type(&tab));
                add_variant(&mut list, v, &level)?;
            }
        }
    }
    for slot in slots {
        for (decl, wire) in wiring_of(page, slot.root, code) {
            if matches!(wire.action, Action::Named(_)) && let Some(v) = wired_variant(page, wire, &decl, false) {
                add_variant(&mut list, v, &level)?;
            }
        }
    }
    // A choice of this widget's own body names a handler of its code,
    // which carries the pick as the choice's enum.
    for (index, c) in page.choices.iter().enumerate() {
        let Some(radio) = choice_radio(page, index) else { continue };
        let is_own: bool = page.is_under(radio, root) && !inner_roots.iter().any(|inner| page.is_under(radio, *inner));
        if let (true, Some(Action::Named(id))) = (is_own, c.action) {
            let pick: Option<String> = if c.reports_pick { pick_type(page, index).map(|t| plain_type(&t)) } else { None };
            let tabs: Option<NodeId> = tabs_of_handler(page, radio, "change").filter(|tabs| *tabs == root || page.is_under(*tabs, root));
            let mut v: HandlerVariant = with_tab(page, HandlerVariant { name: page.str(id).to_string(), is_pick: pick.is_some(), ty: pick, from_event: true, in_row: in_repeat_row(page, radio, root), arrangement_trait: None, tab: None, takes_key: false, of_text: None }, tabs);
            v.tab = v.tab.map(|tab| plain_type(&tab));
            add_variant(&mut list, v, &level)?;
        }
    }
    Ok(list)
}

/// The enum a named choice's pick comes as, as a page's module writes
/// it: `<Widget><Choice>` for a choice in a widget's body
/// (`super::PaintModeRowMode`), the choice's name alone on a page
/// (`Size`).
///
/// Returns `None` for a choice with no name.
fn pick_type(page: &Page, index: usize) -> Option<String> {
    let c: &crate::page::ChoiceGroup = page.choices.get(index)?;
    if c.path == NO_STR {
        return None;
    }
    let name: String = pascal_case(page.str(c.name));
    Some(match repeat_owner(page, page.str(c.path)) {
        Some((widget, _)) => format!("super::{}{name}", pascal_case(widget)),
        None => name,
    })
}


/// A Radio of the `choice` group at `index` in `Page::choices`, the
/// group's place in the page: a group has no node of its own.
fn choice_radio(page: &Page, index: usize) -> Option<NodeId> {
    page.nodes.iter().position(|n| n.choice != NO_CHOICE && usize::from(n.choice) == index).map(NodeId::from_index)
}

/// The Rust source of one widget's signal enum: `<Widget>Signal`, from
/// its `signal` line.
fn widget_signal_enum(widget: &str, signals: &[SignalDecl]) -> String {
    let name: String = format!("{}Signal", pascal_case(widget));
    let mut s = format!("/// What `{widget}` tells the line that places it, as its `signal` line declares (`on:<signal>=` there wires each one).\n#[allow(dead_code)]\n#[derive(Clone, Debug, PartialEq)]\npub enum {name} {{\n");
    for decl in signals {
        match &decl.ty {
            None => s.push_str(&format!("    {},\n", key_variant(&decl.name))),
            Some(ty) => s.push_str(&format!("    {}({ty}),\n", key_variant(&decl.name))),
        }
    }
    s.push_str("}\n\n");
    s
}

/// Per widget with code that the build's pages place: its signal enum,
/// its handler enum, and its `WidgetShape` (its names, the instances with
/// code inside it and their routing, as `<Widget>Widgets`). A widget with
/// code no page places gets its signal enum alone.
pub fn emit_widget_code(pages: &[(&str, &Page)], code: &WidgetCode<'_>) -> Result<String, String> {
    let mut out = String::new();
    for info in code.widgets {
        let Some(path) = info.code.as_deref() else { continue };
        let widget: &str = &info.name;
        out.push_str(&widget_signal_enum(widget, &info.signals));
        // The widget's body, read from its first instance.
        let mut found: Option<WidgetBody<'_>> = None;
        for (module, page) in pages {
            let entries = name_entries(page, "").map_err(|e| format!("{module}: {e}"))?;
            if let Some((root, body)) = find_body(&entries, widget) {
                found = Some((page, root, body));
                break;
            }
            for (_, template) in repeat_templates(page) {
                let entries = name_entries(page, &template).map_err(|e| format!("{module}: {e}"))?;
                if let Some((root, body)) = find_body(&entries, widget) {
                    found = Some((page, root, body));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        // A widget no page places has no `<Widget>Names`: nothing more.
        let Some((page, root, body)) = found else { continue };
        let mut slots: Vec<CodeSlot> = Vec::new();
        code_slots(&body, "", "", code, &mut slots);
        let pascal: String = pascal_case(widget);
        let names_struct: String = widget_struct(widget);
        let signal_enum: String = format!("{pascal}Signal");
        let handler_enum: String = format!("{pascal}Handler");
        let set_struct: String = format!("{pascal}Widgets");
        let handlers: Vec<HandlerVariant> = widget_handlers(page, root, &slots, code, widget)?;
        out.push_str(&format!("/// The handlers `{widget}`'s file names: the `on:` lines of its nodes, and the signals of the widgets inside it, wired by the lines that place them.\n#[allow(dead_code)]\n#[derive(Clone, Debug, PartialEq)]\npub enum {handler_enum} {{\n"));
        for h in &handlers {
            out.push_str(&format!("    {},\n", h.declaration()));
        }
        out.push_str("}\n\n");
        let bullets: Vec<&str> = bullet_names(page, Some(root));
        if !bullets.is_empty() {
            out.push_str(&bullet_enum(&format!("{pascal}{BULLET_ENUM}"), &format!("`{widget}`"), &bullets, ""));
            out.push('\n');
        }
        // Made from an event's handler name.
        out.push_str(&format!("impl {handler_enum} {{\n    /// The variant named `name`, with the value `kind` carries when it carries one; `None` for a name the file does not give.\n    #[allow(unused_variables)]\n    pub fn from_event(name: &str, kind: &gogo_ui::EventKind) -> Option<{handler_enum}> {{\n        match name {{\n"));
        for h in handlers.iter().filter(|h| h.ty.is_none() && h.is_of_no_place()) {
            out.push_str(&format!("            {:?} => Some({handler_enum}::{}),\n", h.name, h.variant()));
        }
        out.push_str(&from_event_arms(&handlers, &handler_enum, "            "));
        out.push_str("            _ => None,\n        }\n    }\n");
        let row_arms: String = from_row_event_arms(&handlers, &handler_enum, "            ");
        if !row_arms.is_empty() {
            out.push_str(&format!("\n    /// The variant named `name`, written in a row of the widget's own repeat: `row` first, then the value `kind` carries when it carries one.\n    #[allow(unused_variables)]\n    pub fn from_row_event(name: &str, kind: &gogo_ui::EventKind, row: usize) -> Option<{handler_enum}> {{\n        match name {{\n{row_arms}            _ => None,\n        }}\n    }}\n"));
        }
        let tab_arms: String = from_tab_event_arms(&handlers, &handler_enum, "            ");
        if !tab_arms.is_empty() {
            out.push_str(&format!("\n    /// The variant named `name`, of the widget's own `Tabs` or `Dock` or written in a tab of it: the tab first (its place, its item's key), then the value `kind` carries when it carries one.\n    #[allow(unused_variables)]\n    pub fn from_tab_event(name: &str, kind: &gogo_ui::EventKind, tab_place: u16, tab_key: Option<gogo_ui::ItemKey>) -> Option<{handler_enum}> {{\n        match name {{\n{tab_arms}            _ => None,\n        }}\n    }}\n"));
        }
        let key_arms: String = from_key_event_arms(&handlers, &handler_enum, "            ");
        if !key_arms.is_empty() {
            out.push_str(&format!("\n    /// The variant named `name`, of the widget's own `List` or `Tree` or written in a row of it: the row's key first, then the value `kind` carries when it carries one.\n    #[allow(unused_variables)]\n    pub fn from_key_event(name: &str, kind: &gogo_ui::EventKind, key: gogo_ui::ItemKey) -> Option<{handler_enum}> {{\n        match name {{\n{key_arms}            _ => None,\n        }}\n    }}\n"));
        }
        let text_arms: String = from_text_event_arms(&handlers, &handler_enum, "            ");
        if !text_arms.is_empty() {
            out.push_str(&format!("\n    /// The variant named `name`, written in a `template` of the widget's own Document: the block of code or the item it is about first, then the value `kind` carries when it carries one.\n    #[allow(unused_variables)]\n    pub fn from_text_event(name: &str, kind: &gogo_ui::EventKind, place: gogo_ui::TextPlace) -> Option<{handler_enum}> {{\n        match (name, place) {{\n{text_arms}            _ => None,\n        }}\n    }}\n"));
        }
        out.push_str("}\n\n");
        // The signals its own nodes raise straight out (`emit(<signal>)`).
        out.push_str(&format!("/// `{widget}`'s signal an event of its own nodes raises (`on:<event>=emit(<signal>)`), with the value the event carries.\n#[allow(dead_code, unused_variables)]\nfn {}_signal_of(name: &str, kind: &gogo_ui::EventKind) -> Option<{signal_enum}> {{\n    match name {{\n", snake_case(widget)));
        for decl in &info.signals {
            match &decl.ty {
                None => out.push_str(&format!("        {:?} => Some({signal_enum}::{}),\n", decl.name, key_variant(&decl.name))),
                Some(ty) => {
                    if let Some((pattern, made)) = value_from_event(ty) {
                        out.push_str(&format!("        {:?} => match kind {{\n            {pattern} => Some({signal_enum}::{}({made})),\n            _ => None,\n        }},\n", decl.name, key_variant(&decl.name)));
                    }
                }
            }
        }
        out.push_str("        _ => None,\n    }\n}\n\n");
        let inside_route: String;
        let inside_rest: String;
        if slots.is_empty() {
            inside_route = "    fn route_inside(&mut self, _page: &mut gogo_ui::Page, _rt: &mut gogo_ui::Runtime, _event: &gogo_ui::Event, _handlers: &mut dyn FnMut(Self::Handler), _signals: &mut dyn FnMut(Self::Signal)) -> bool {\n        false\n    }\n\n".to_string();
            inside_rest = "    fn load_inside(&mut self, _page: &mut gogo_ui::Page, _rt: &mut gogo_ui::Runtime) {}\n\n    fn frame_inside(&mut self, _page: &mut gogo_ui::Page, _rt: &mut gogo_ui::Runtime, _dt_sec: f32) {}\n\n    fn needs_frames_inside(&self) -> bool {\n        false\n    }\n\n    fn after_layout_inside(&mut self, _page: &mut gogo_ui::Page, _rt: &mut gogo_ui::Runtime, _rects: &[gogo_ui::RectEpx]) {}\n".to_string();
        } else {
            out.push_str(&format!("/// The instances with code inside one `{widget}`: the widget's struct keeps it in a field named `widgets`.\npub struct {set_struct} {{\n    names: {names_struct},\n"));
            for slot in &slots {
                out.push_str(&format!("    pub {}: {},\n", slot.field, slot.path));
            }
            out.push_str(&format!("}}\n\nimpl {set_struct} {{\n    /// Every instance inside the one `names` names.\n    pub fn new(names: &{names_struct}) -> {set_struct} {{\n        {set_struct} {{\n            names: *names,\n"));
            for slot in &slots {
                out.push_str(&format!("            {}: <{} as gogo_ui::Widget>::new(&names.{}),\n", slot.field, slot.path, slot.names));
            }
            out.push_str("        }\n    }\n\n");
            // The routing to the instances inside: each one's signals go
            // to this widget's handlers or out as its own signals.
            // A widget whose inner signals all go to its handlers uses no
            // `signals`, and one that passes them all on no `handlers`:
            // either would be a warning in the app's build.
            out.push_str(&format!("    /// Hands `event` to the instance inside that holds its node; its signals go to `handlers` or `signals`, as the lines that place it wire them. False when no instance inside holds the node.\n    #[allow(unused_variables)]\n    pub fn route(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, event: &gogo_ui::Event, handlers: &mut dyn FnMut({handler_enum}), signals: &mut dyn FnMut({signal_enum})) -> bool {{\n"));
            let to = |name: &str, is_emit: bool, value: Option<&str>| -> Option<String> {
                if is_emit {
                    let variant: String = key_variant(name);
                    Some(match value { None => format!("signals({signal_enum}::{variant})"), Some(v) => format!("signals({signal_enum}::{variant}({v}))") })
                } else {
                    let variant: String = pascal_case(name);
                    Some(match value { None => format!("handlers({handler_enum}::{variant})"), Some(v) => format!("handlers({handler_enum}::{variant}({v}))") })
                }
            };
            let arms = |slot: &CodeSlot| signal_arms(page, slot, code, &to, "", "                ");
            out.push_str(&route_body(&slots, "self.names", Some("self.names.root"), &arms, "        "));
            out.push_str("    }\n\n");
            out.push_str(&set_forwards(&slots, "    "));
            out.push_str("}\n\n");
            inside_route = "    fn route_inside(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, event: &gogo_ui::Event, handlers: &mut dyn FnMut(Self::Handler), signals: &mut dyn FnMut(Self::Signal)) -> bool {\n        self.widgets.route(page, rt, event, handlers, signals)\n    }\n\n".to_string();
            inside_rest = "    fn load_inside(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime) {\n        self.widgets.load(page, rt)\n    }\n\n    fn frame_inside(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, dt_sec: f32) {\n        self.widgets.frame(page, rt, dt_sec)\n    }\n\n    fn needs_frames_inside(&self) -> bool {\n        self.widgets.needs_frames()\n    }\n\n    fn after_layout_inside(&mut self, page: &mut gogo_ui::Page, rt: &mut gogo_ui::Runtime, rects: &[gogo_ui::RectEpx]) {\n        self.widgets.after_layout(page, rt, rects)\n    }\n".to_string();
        }
        out.push_str(&format!("impl gogo_ui::WidgetShape for {path} {{\n    type Names = {names_struct};\n    type Signal = {signal_enum};\n    type Handler = {handler_enum};\n\n"));
        out.push_str(&inside_route);
        // A handler of a row is made with the row: its place for a
        // repeat's, its key for a Tree's; one of a tab with the tab. Asked only for a name that is
        // no plain handler.
        let by_row: &str = if row_names(&handlers).is_empty() { "" } else { ".or_else(|| rt.row_of(page, event.node).and_then(|row| HANDLER::from_row_event(page.str(id), &event.kind, row)))" };
        let by_key: &str = if key_names(&handlers).is_empty() { "" } else { ".or_else(|| rt.item_key(page, event.node).cloned().and_then(|key| HANDLER::from_key_event(page.str(id), &event.kind, key)))" };
        let by_tab: &str = if tab_names(&handlers).is_empty() { "" } else { ".or_else(|| rt.tab_of(page, event.node).and_then(|(place, key)| HANDLER::from_tab_event(page.str(id), &event.kind, place, key)))" };
        let by_text: &str = if text_place_names(&handlers).is_empty() { "" } else { ".or_else(|| rt.text_place_of(page, event.node).and_then(|place| HANDLER::from_text_event(page.str(id), &event.kind, place)))" };
        let rt_name: &str = if by_row.is_empty() && by_key.is_empty() && by_tab.is_empty() && by_text.is_empty() { "_rt" } else { "rt" };
        let asks: String = format!("{by_row}{by_key}{by_tab}{by_text}").replace("HANDLER", &handler_enum);
        out.push_str(&format!("    fn handler_of(page: &gogo_ui::Page, {rt_name}: &gogo_ui::Runtime, event: &gogo_ui::Event) -> Option<{handler_enum}> {{\n        match event.action {{\n            Some(gogo_ui::page::Action::Named(id)) => {handler_enum}::from_event(page.str(id), &event.kind){asks},\n            _ => None,\n        }}\n    }}\n\n"));
        out.push_str(&format!("    fn signal_of(page: &gogo_ui::Page, event: &gogo_ui::Event) -> Option<{signal_enum}> {{\n        match event.action {{\n            Some(gogo_ui::page::Action::Emit(id)) => {}_signal_of(page.str(id), &event.kind),\n            _ => None,\n        }}\n    }}\n\n", snake_case(widget)));
        out.push_str(&inside_rest);
        out.push_str("}\n\n");
    }
    Ok(out)
}

/// The root and the body names of the first instance of `widget` among
/// `entries`, searched in the bodies of other instances too.
fn find_body(entries: &[(String, NameEntry)], widget: &str) -> Option<(NodeId, Vec<(String, NameEntry)>)> {
    for (_, entry) in entries {
        if let NameEntry::Instance { widget: w, body, root } = entry {
            if w == widget {
                return Some((*root, body.clone()));
            }
            if let Some(found) = find_body(body, widget) {
                return Some(found);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Epx;
    use crate::compile::compile;

    #[test]
    fn keys_are_code() {
        let mut k = Keys::default();
        k.intern("ok", "OK", "").unwrap();
        k.intern("16by9", "16:9", "").unwrap();
        k.intern("pickColorHint", "Pick a color", "").unwrap();
        let src = emit_keys(&k).unwrap();
        assert!(src.contains("pub static KEYS: &[(&str, &str)] = &[\n    (\"ok\", \"OK\"),\n    (\"16by9\", \"16:9\"),\n    (\"pickColorHint\", \"Pick a color\"),\n];"), "{src}");
        assert!(src.contains("pub enum Key {\n    Ok = 0,\n    N16by9 = 1,\n    PickColorHint = 2,\n}"), "{src}");
        assert!(src.contains("\"16by9\" => Some(Key::N16by9),"), "{src}");
        assert!(src.contains("impl gogo_ui::KeyName for Key"), "{src}");
    }

    /// GPAR27: a page with arrangements emits their typed handle —
    /// `enum Arrangement { Wide = 0, Base }` + the `ArrangementName`
    /// impl — so `Runtime::go(Arrangement::Wide)` cannot misspell.
    #[test]
    fn arrangements_emit_a_typed_enum() {
        let c = compile("arrangement wide\nView v { Panel p width=10 }\nwhen wide { p.width = 20 }\n", &|_| None);
        let src = emit_rust(&c.page, "t").unwrap();
        assert!(src.contains("pub enum Arrangement"), "{src}");
        assert!(src.contains("Wide = 0"), "{src}");
        assert!(src.contains("impl gogo_ui::ArrangementName for Arrangement"), "{src}");
        let c = compile("View v { Panel p width=10 }", &|_| None);
        assert!(!emit_rust(&c.page, "t").unwrap().contains("enum Arrangement"), "no arrangements, no enum");
        let mut clash = Keys::default();
        clash.intern("fxColor", "a", "").unwrap();
        clash.intern("fx_color", "b", "").unwrap();
        let err = emit_keys(&clash).unwrap_err();
        assert!(err.contains("`fxColor` and `fx_color` both become `Key::FxColor`"), "{err}");
    }

    #[test]
    fn names_and_handlers_are_code() {
        let c = compile("View v { Button saveButton text=\"Save\"; Button b text=\"x\", on:activate=clear_all }", &|_| None);
        let src = emit_rust(&c.page, "main").unwrap();
        assert!(src.contains("pub enum Handler {\n        ClearAll,\n        SaveButton,\n    }"), "{src}");
        assert!(src.contains("pub save_button: NodeId"));
        assert!(src.contains("kind: Button"));
        assert!(src.contains("static STRINGS: &[&str] = &[\"\", \"dark\", \"View\", \"v\""), "the well-known variant name is interned on every page (GPAR111)");
    }

    /// Red when a page's table names a type by a word that a variant has too:
    /// that page doesn't build.
    #[test]
    fn a_table_names_its_type_with_its_path() {
        let c = compile("View v { Panel p width=10 }\nwhen wide { p.width = 20 }\narrangement wide\n", &|_| None);
        let src = emit_rust(&c.page, "main").unwrap();
        let tables: Vec<&str> = src.lines().filter(|line| line.starts_with("        static ") && !line.contains(" STRINGS:")).collect();
        assert!(tables.len() > 1 && tables.iter().all(|line| line.contains(": &[gogo_ui::page::")), "{tables:#?}");
    }

    #[test]
    fn a_node_is_written_without_its_usual_values() {
        let placement = Placement { width: Len::Exact(Epx(20.0)), ..Placement::DEFAULT };
        let node = Node { children: (1, 2), placement, ..Node::fresh(Kind::Button, 7) };
        let written = "Node { kind: Button, children: (1, 2), line: 7, placement: Placement { width: Exact(Epx(20.0)), ..Placement::DEFAULT }, ..Node::EMPTY }";
        assert_eq!(node_slice(&[node, Node::EMPTY]), format!("&[{written}, Node {{ ..Node::EMPTY }}]"));
    }

    /// Handler names of `page_lines` after `widgets`, sorted.
    fn sorted_handler_names(widgets: &str, page_lines: &str) -> Vec<String> {
        let c = compile(&format!("{widgets}View v {{\n    Column c {{\n{page_lines}    }}\n}}\n"), &|_| None);
        assert!(!crate::has_errors(&c.diags), "{:#?}", c.diags);
        let mut names: Vec<String> = handler_names(&c.page);
        names.sort();
        names
    }

    /// An instance's name is no handler: a page hears a widget through the
    /// signals the line that places it wires. A button inside raises the
    /// widget's signal; the placement names the page's handler, or leaves
    /// it unwired and the tap goes nowhere. A widget inside a widget passes
    /// the signal out through the outer one's.
    #[test]
    fn a_page_hears_a_widget_through_the_signals_its_placement_wires() {
        const WIDGETS: &str = "widget Prompt {\n    signal kept, dropped\n    Column {\n        Label title text=\"Keep?\"\n        Button keep text=\"Keep\", on:activate=emit(kept)\n        Button drop text=\"Drop\", on:activate=emit(dropped)\n    }\n}\nwidget Plate {\n    Column {\n        Label words text=\"x\"\n    }\n}\nwidget Outer {\n    signal kept\n    Column {\n        Prompt inner on:kept=emit(kept)\n    }\n}\n";
        assert_eq!(sorted_handler_names(WIDGETS, "        Prompt ask\n"), [""; 0], "unwired: the instance's name is no handler");
        assert_eq!(sorted_handler_names(WIDGETS, "        Prompt ask on:kept=Kept, on:dropped=Dropped\n"), ["Dropped", "Kept"]);
        assert_eq!(sorted_handler_names(WIDGETS, "        Plate plate\n"), [""; 0]);
        assert_eq!(sorted_handler_names(WIDGETS, "        Outer outer on:kept=OuterKept\n"), ["OuterKept"]);
        assert_eq!(sorted_handler_names(WIDGETS, "        Prompt ask on:kept=Kept\n        Prompt again on:kept=Kept\n        Button own text=\"Own\"\n"), ["Kept", "own"], "two placements may name one handler; a page's own named button reports under its name");
        assert_eq!(sorted_handler_names(WIDGETS, "        Button text=\"No name\"\n"), [""; 0], "a button with no name names no handler");
        let c = compile(&format!("{WIDGETS}View v {{\n    Column c {{\n        Prompt ask on:kept=Kept\n    }}\n}}\n"), &|_| None);
        let src = emit_rust(&c.page, "t").unwrap();
        assert!(src.contains("pub enum Handler {\n        Kept,\n    }"), "{src}");
        assert!(src.contains("\"Kept\" => Some(Handler::Kept),"), "{src}");
    }

    /// A widget with a `behavior` line raises its signals from its root's
    /// events, the value with the change's number; the placement names the
    /// handlers. A signal it does not wire names none.
    #[test]
    fn a_behavior_s_events_raise_the_widget_s_signals() {
        const FADER: &str = "widget Fader $value=0, $min=0, $max=100 {\n    behavior slider by $value in $min..$max\n    state_builtin held\n    signal value_changed(f64), drag_started, drag_ended\n    Layers on:change=emit(value_changed), on:press=emit(drag_started), on:release=emit(drag_ended) {\n        slot track width=fill, height=24 {\n            slot thumb automatic=position by $value in $min..$max { Circle 12x12 }\n        }\n    }\n}\n";
        assert_eq!(sorted_handler_names(FADER, "        Fader gain value=25\n"), [""; 0]);
        assert_eq!(sorted_handler_names(FADER, "        Fader gain value=25, on:value_changed=GainChanged, on:drag_started=GainGrabbed\n"), ["GainChanged", "GainGrabbed"]);
    }

    /// A widget that claims keys raises its signal from its root's `key`,
    /// and a pointer surface inside it from its `pointer`.
    #[test]
    fn a_claimed_key_raises_the_widget_s_signal() {
        const KNOB: &str = "widget Knob {\n    keys enter\n    signal entered, touched\n    Layers width=40, height=40, on:key=emit(entered) {\n        Rectangle plate width=fill, height=fill, color=#333333FF, interactive=true, on:pointer=emit(touched)\n    }\n}\n";
        assert_eq!(sorted_handler_names(KNOB, "        Knob knob on:entered=KnobEntered, on:touched=KnobTouched\n"), ["KnobEntered", "KnobTouched"]);
    }

    /// A page's anims are a typed handle too: `enum Anim { Appear = <str id> }`
    /// and `AnimName`, so `rt.play(page, Anim::Appear, …)` cannot misspell;
    /// a widget's own anims (`inst/x`) stay out.
    #[test]
    fn anims_emit_a_typed_enum() {
        let c = compile("View v { Panel p width=10, opacity=1 }\nanim appear { p.opacity from=0, to=1, duration=0.2 }\nanim slideOut { p.translate.x to=10, duration=0.1 }\n", &|_| None);
        assert!(!crate::has_errors(&c.diags), "{:#?}", c.diags);
        let src = emit_rust(&c.page, "t").unwrap();
        let appear = c.page.intern_lookup("appear");
        assert!(src.contains(&format!("pub enum Anim {{\n        Appear = {},\n        SlideOut = {},\n    }}", appear.index(), c.page.intern_lookup("slideOut").index())), "{src}");
        assert!(src.contains("impl gogo_ui::AnimName for Anim"), "{src}");
        assert!(!emit_rust(&compile("View v { Panel p width=10 }", &|_| None).page, "t").unwrap().contains("enum Anim"), "no anims, no enum");
    }

    /// A repeat's name carries its row: `NAMES.rows` is
    /// `RepeatNames<RowsSlot>` holding the hidden template's parts, so code
    /// over a pooled row names them by field (`NAMES.rows.at(root).note`),
    /// never by a name path; a widget placed only inside the template
    /// still gets its build-wide struct.
    #[test]
    fn a_repeat_s_name_carries_its_row_s_names() {
        let src = "widget Bar { Column { Label caption text=\"c\"; Rectangle track width=fill, height=4 } }\nView v { Column c { repeat rows capacity=2 { Layers row { Bar vol; Label note text=\"n\" } } } }";
        let c = compile(src, &|_| None);
        assert!(!crate::has_errors(&c.diags), "{:#?}", c.diags);
        let code = emit_rust(&c.page, "t").unwrap();
        let repeat = c.page.find("rows").unwrap();
        let template = c.page.repeats[0].template;
        assert_eq!(c.page.str(c.page.nodes[template].name), "rows/item/row", "the template root carries the prefix");
        assert!(code.contains("pub rows: gogo_ui::RepeatNames<RowsSlot>,"), "{code}");
        assert!(code.contains(&format!("rows: gogo_ui::RepeatNames::from_build(\n            {repeat:?},\n            RowsSlot {{\n                root: {template:?},\n                vol: super::BarNames {{")), "{code}");
        assert!(code.contains("pub struct RowsSlot {\n        pub root: NodeId,\n        pub vol: super::BarNames,\n        pub note: NodeId,\n    }"), "{code}");
        assert!(code.contains("impl gogo_ui::RowNames for RowsSlot {\n        fn row_root(&self) -> NodeId {\n            self.root\n        }"), "{code}");
        assert!(!code.contains("TEMPLATE") && !code.contains("fn at("), "the repeat's names hold the template: {code}");
        let structs = emit_widget_names(&[("t", &c.page)], &[]).unwrap();
        assert!(structs.contains("pub struct BarNames"), "a template-only widget still gets its struct: {structs}");
        assert!(structs.contains("impl gogo_ui::RowNames for BarNames"), "{structs}");
        // The rebase arithmetic `RepeatNames::at` runs: a cloned row's
        // node is the template's node moved by the roots' distance.
        let mut page = c.page.clone();
        let mut rt = crate::Runtime::new(&page);
        rt.set_count(&mut page, repeat, 2);
        let slots = rt.items(&page, repeat);
        let track = c.page.find("rows/item/vol/track").unwrap();
        assert_eq!(track.rebase(template, slots[1]), page.find("rows/1/vol/track").unwrap());
    }

    /// A repeat in a widget's body is a field of `<Widget>Names` with its
    /// row's names: a row that is a widget gives that widget's names, any
    /// other row the build-wide `<Widget><Repeat>Slot`, and `bind` reaches
    /// both on a page compiled at run time. The page writes no row struct
    /// of its own for them, and a page's row that is a widget gives that
    /// widget's names too.
    ///
    /// Needed so a widget's code names the parts of its own rows
    /// (`self.names.marks.at(root).knob`) as a page names its own.
    #[test]
    fn a_widget_s_own_repeat_carries_its_row_s_names() {
        const SRC: &str = "widget Mark {\n    Layers {\n        Rectangle knob width=4, height=4\n    }\n}\nwidget Strip {\n    Column {\n        repeat marks capacity=2 {\n            Mark\n        }\n        repeat tags {\n            Layers tag {\n                Label word text=\"w\"\n            }\n        }\n        repeat thumbs {\n            Surface thumb draw=picture, width=4, height=4\n        }\n    }\n}\nView v {\n    Column c {\n        Strip strip\n        repeat cards {\n            Mark\n        }\n    }\n}\n";
        let c = compile(SRC, &|_| None);
        assert!(!crate::has_errors(&c.diags), "{:#?}", c.diags);
        let structs = emit_widget_names(&[("t", &c.page)], &[]).unwrap();
        assert!(structs.contains("pub struct StripNames {\n    pub root: NodeId,\n    pub marks: gogo_ui::RepeatNames<MarkNames>,\n    pub tags: gogo_ui::RepeatNames<StripTagsSlot>,\n    pub thumbs: gogo_ui::RepeatNames<StripThumbsSlot>,\n}"), "{structs}");
        // A row that is a Surface: found by its `draw=`, its node through
        // `RowNames::row_root`.
        assert!(structs.contains("pub struct StripThumbsSlot {\n    pub root: gogo_ui::PictureSurface,\n}"), "{structs}");
        assert!(structs.contains("            root: gogo_ui::PictureSurface::of(page, root)?,\n"), "{structs}");
        assert!(structs.contains("impl gogo_ui::RowNames for StripThumbsSlot {\n    fn row_root(&self) -> NodeId {\n        self.root.node()\n    }"), "{structs}");
        assert!(structs.contains("pub struct StripTagsSlot {\n    pub root: NodeId,\n    pub word: NodeId,\n}"), "{structs}");
        assert!(structs.contains("marks: gogo_ui::RepeatNames::bind(page, &format!(\"{instance}/marks\"), |page, template| MarkNames::bind(page, page.str(page.nodes[template].name)))?,"), "{structs}");
        assert!(structs.contains("tags: gogo_ui::RepeatNames::bind(page, &format!(\"{instance}/tags\"), |page, template| StripTagsSlot::bind(page, template, &format!(\"{instance}/tags/item\")))?,"), "{structs}");
        assert!(structs.contains("word: page.find(&format!(\"{prefix}/word\"))?,"), "{structs}");
        assert_eq!(structs.matches("pub struct StripTagsSlot").count(), 1, "{structs}");
        let code = emit_rust(&c.page, "t").unwrap();
        assert!(code.contains("pub strip: super::StripNames,"), "{code}");
        assert!(code.contains("pub cards: gogo_ui::RepeatNames<super::MarkNames>,"), "a page's row that is a widget: {code}");
        let marks = c.page.find("strip/marks").unwrap();
        let mark = template_of(&c.page, marks);
        assert!(code.contains(&format!("marks: gogo_ui::RepeatNames::from_build(\n                {marks:?},\n                super::MarkNames {{\n                    root: {mark:?},")), "{code}");
        // The page's one struct is its `Names`: no row struct of a widget's
        // repeat, none for a row that is a widget.
        assert_eq!(code.matches("pub struct ").count(), 1, "{code}");
        assert!(code.contains("pub struct Names {"), "{code}");
    }

    /// A widget instance is a nested names struct: `NAMES.vol.track` is the
    /// instance's body node, `NAMES.vol.root` the instance; one
    /// `<Widget>Names` struct per widget for the whole build, so a
    /// code-behind takes the struct whichever page the instance sits on.
    #[test]
    fn widget_instances_emit_nested_names() {
        let src_a = "widget Bar { Column { Label caption text=\"c\"; Rectangle track width=fill, height=4 } }\nView v { Bar vol; Bar tone; Button ok text=\"k\" }";
        let src_b = "widget Bar { Column { Label caption text=\"c\"; Rectangle track width=fill, height=4 } }\nView w { Bar depth }";
        let a = compile(src_a, &|_| None);
        let b = compile(src_b, &|_| None);
        assert!(!crate::has_errors(&a.diags), "{:#?}", a.diags);
        let src = emit_rust(&a.page, "a").unwrap();
        assert!(src.contains("pub vol: super::BarNames,"), "{src}");
        assert!(src.contains("pub tone: super::BarNames,"), "{src}");
        assert!(src.contains("pub ok: NodeId,"), "{src}");
        let vol = a.page.find("vol").unwrap();
        let track = a.page.find("vol/track").unwrap();
        assert!(src.contains(&format!("vol: super::BarNames {{\n            root: {vol:?},\n            caption: {:?},\n            track: {track:?},\n        }}", a.page.find("vol/caption").unwrap())), "{src}");
        let structs = emit_widget_names(&[("a", &a.page), ("b", &b.page)], &[]).unwrap();
        assert_eq!(structs.matches("pub struct BarNames").count(), 1, "one struct for the build: {structs}");
        assert!(structs.contains("pub struct BarNames {\n    pub root: NodeId,\n    pub caption: NodeId,\n    pub track: NodeId,\n}"), "{structs}");
        // A body node named `root` cannot share the struct with the instance field.
        let clash = compile("widget Bar { Column { Label root text=\"c\" } }\nView v { Bar vol }", &|_| None);
        assert!(emit_rust(&clash.page, "v").unwrap_err().contains("named `root`"));
    }

    #[test]
    fn case_helpers() {
        assert_eq!(snake_case("saveButton"), "save_button");
        assert_eq!(snake_case("save_button"), "save_button");
        assert_eq!(field_name("box"), "r#box");
        assert_eq!(field_name("type"), "r#type");
        assert_eq!(field_name("caption"), "caption");
        assert_eq!(snake_case("HTTPServer2x"), "httpserver2x");
        assert_eq!(pascal_case("clear_all"), "ClearAll");
        assert_eq!(pascal_case("saveButton"), "SaveButton");
    }
}
