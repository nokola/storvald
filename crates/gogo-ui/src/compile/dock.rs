//! What a `Dock`'s lines become: its panes as the Dock's own children, the
//! pools its boxes come from, and a list of the boxes its `layout` block
//! writes (`crate::dock`).

use super::{Compiler, kind_name};
use crate::ast::{AstItem, AstNode, AstProp, AstValue};
use crate::dock::{DockBarWord, DockPane, DockPart, DockPlan, NO_PART, TABS_ROOM, WINDOW_FIELD};
use crate::page::{Kind, Len, NO_NODE, NO_STR, NodeId, PropKey, StrId, Value, Visibility, legal};
use crate::prop::{PropValue, Sizing};
use crate::runtime::SELECTED;
use crate::units::Epx;

/// A Dock whose lines are read, kept until its nodes have their ids.
pub(super) struct DockDraft {
    name: String,
    /// The names of the widget copies and rows it is written in, as a path
    /// (`frame`); empty on the page itself.
    ///
    /// Needed because the nodes made from its lines have it in front of
    /// their names, one set of nodes a copy.
    scope: String,
    parts: Vec<PartDraft>,
    /// The Dock's file writes the title bar of its pane windows
    /// (`template TitleBar`).
    is_bar_written: bool,
    /// That bar stays, as a row under the system's title bar, where the
    /// system draws one (`show_under_system_title_bar_macos_linux=true`).
    is_bar_shown_under_system: bool,
    /// That bar has room for a window's tabs (`PaneTabs`).
    has_tabs_in_bar: bool,
    /// `template TabBar` holds boxes (`DockPlan::has_bar_end`).
    has_bar_end: bool,
    /// `template TabBar` has a block (`DockPlan::is_bar_lit`).
    is_bar_lit: bool,
}

/// A Dock's `template TitleBar`, read (`Compiler::dock_title_bar`).
struct WrittenBar {
    /// The line of the pool's row: a copy of the widget the template became.
    copy: AstNode,
    /// The bar stays under a title bar the system draws.
    is_shown_under_system: bool,
    /// Its block says where a window's tabs sit (`PaneTabs`).
    has_tabs: bool,
}

/// The words a Pane's line may write besides a Pane's own: the `$params`
/// of the Dock's `template Tab`, and those of its `template TitleBar`
/// with what each is when a line leaves it out.
struct PaneWords {
    tab: Vec<String>,
    bar: Vec<AstProp>,
}

/// A box of a `layout` block (`DockPart`).
struct PartDraft {
    parent: u32,
    kind: Kind,
    size: Len,
    name: Option<String>,
    /// The node of its `empty` block.
    empty: Option<String>,
    panes: Vec<PaneDraft>,
}

/// A `Pane` line (`DockPane`).
struct PaneDraft {
    /// The node: the Pane's name, or its `repeat`'s.
    node: String,
    name: String,
    is_repeat: bool,
    least: [Epx; 2],
    most: [Option<Epx>; 2],
    is_hidden: bool,
    line: u32,
    /// What its line gives each `$param` of the Dock's `template TitleBar`,
    /// or what the template says for a word the line leaves out.
    bar_words: Vec<AstProp>,
    /// The name its `repeat` gives an item (`as $file`); `item` with none.
    binding: String,
}

/// The nodes of `n`'s block.
fn inside(n: &AstNode) -> impl Iterator<Item = &AstNode> {
    n.children.iter().filter_map(|item| if let AstItem::Node(node) = item { Some(node) } else { None })
}

/// A line the build writes, as if it stood where `at` does.
pub(super) fn made(at: &AstNode, word: &str, name: Option<String>, props: Vec<AstProp>, children: Vec<AstNode>) -> AstNode {
    AstNode { type_word: word.to_string(), name, props, children: children.into_iter().map(AstItem::Node).collect(), line: at.line, origin: at.origin, ..AstNode::default() }
}

/// Whether the name is one the build gave a part of a Dock. No name a file
/// writes has a `#`.
pub(super) fn is_made_name(name: Option<&str>) -> bool {
    name.is_some_and(|name| name.contains('#'))
}

/// The box a pane window of a Dock is in: the window's title bar, over the
/// window's panes, which the Dock seats under it (`crate::dock`).
///
/// Needed as lines of gogo, as every other look is: the bar's size, its
/// signs and its names are changed here, and no code draws it.
///
/// The bar is the first `Row`: the Dock finds it so
/// (`dock::PaneWindow::bar`). The bar's first box is the room for the
/// window's tabs, as a `PaneTabs` line is in a bar a file writes
/// (`pane_window_lines` names it). `{bar}`: the bar's height.
///
/// The signs of the three buttons are white, on the plate a button has with
/// no look written: they show whatever colors the page's theme has. Two of
/// them are drawn boxes: many fonts have no square.
const PANE_WINDOW_LINES: &str = r#"Column {
    Row width=fill, height={bar} {
        Row width=fill, height=fill
        WindowButton action=minimize, width=46, height=fill, accessibility_name="Minimize" {
            Rectangle color=#FFFFFF, width=10, height=1, halign=center, valign=center
        }
        WindowButton action=maximize, width=46, height=fill, accessibility_name="Maximize" {
            Rectangle sign color=#FFFFFF00, width=10, height=10, halign=center, valign=center, border_thickness=1, border_color=#FFFFFF
            when maximized sign.width=7, sign.height=7
        }
        WindowButton action=close, text="×", font_color=#FFFFFF, width=46, height=fill, accessibility_name="Close"
    }
}"#;

/// The lines of `PANE_WINDOW_LINES`, as if they stood where `at` does: a
/// mistake in them is reported on the Dock's line.
fn pane_window_lines(at: &AstNode) -> AstNode {
    let mut mistakes: Vec<crate::diag::Diagnostic> = Vec::new();
    let text: String = PANE_WINDOW_LINES.replace("{bar}", &crate::dock::PANE_WINDOW_BAR_HEIGHT_EPX.0.to_string());
    let lines: Vec<AstItem> = crate::parser::parse(&text, &mut mistakes).items;
    debug_assert!(mistakes.is_empty(), "the lines of a pane window's box are gogo: {mistakes:?}");
    let Some(AstItem::Node(mut frame)) = lines.into_iter().next() else { return made(at, "Column", None, Vec::new(), Vec::new()) };
    put_at(&mut frame, at);
    // The bar's first box: where the Dock seats the window's tabs.
    if let Some(AstItem::Node(bar)) = frame.children.first_mut()
        && let Some(AstItem::Node(room)) = bar.children.first_mut()
    {
        room.name = Some(TABS_ROOM.to_string());
    }
    frame
}

/// The word of the line that says, in a Dock's `template TitleBar`, where
/// the tabs of a pane's window sit.
pub(super) const PANE_TABS: &str = "PaneTabs";

/// `key=fill`, as if written on the line `at`.
fn filling(at: &AstNode, key: &str) -> AstProp {
    AstProp { key: key.to_string(), value: AstValue::Ident { word: "fill".to_string(), opacity: None, pos: None }, line: at.line, origin: at.origin }
}

/// Gives `node` and all in it the line and the file of `at`.
fn put_at(node: &mut AstNode, at: &AstNode) {
    (node.line, node.origin) = (at.line, at.origin);
    for p in &mut node.props {
        (p.line, p.origin) = (at.line, at.origin);
    }
    for item in &mut node.children {
        if let AstItem::Node(child) = item {
            put_at(child, at);
        }
    }
}

/// Whether a Dock's lines are read already (`Compiler::dock_lines`).
pub(super) fn is_read(n: &AstNode) -> bool {
    n.flags.iter().any(|flag| flag == READ)
}

/// The flag on a Dock whose lines are read. No flag a file writes has a `#`.
const READ: &str = "#read";

impl Compiler<'_> {
    /// Reads the lines of the Dock `n`: its templates and its `layout`
    /// block.
    ///
    /// Returns the lines to build in its place: the panes side by side, each
    /// with a `Tab` in it, then a counted `repeat` for each kind of box the
    /// Dock makes. Where each pane goes is kept in `dock_drafts`.
    pub(super) fn dock_lines(&mut self, n: &AstNode) -> AstNode {
        let name: String = n.name.clone().unwrap_or_default();
        if name.is_empty() {
            self.error_in(n.origin, "G7028", n.line, "a `Dock` needs a name: its panes' enum is named from it (`Dock panes` gives `Pane`, `Dock work` gives `WorkPane`), and a saved layout finds it by it");
        }
        let mut out: AstNode = n.clone();
        out.flags.push(READ.to_string());
        out.children.clear();
        let (mut tab, mut tabs, mut bar, mut layout): (Option<&AstNode>, Option<&AstNode>, Option<&AstNode>, Option<&AstNode>) = (None, None, None, None);
        let mut title_bar: Option<&AstNode> = None;
        for item in &n.children {
            let AstItem::Node(child) = item else {
                out.children.push(item.clone());
                continue;
            };
            let of: Option<&str> = child.name.as_deref();
            let slot: &mut Option<&AstNode> = match (child.type_word.as_str(), of) {
                ("template", Some("Tab")) => &mut tab,
                ("template", Some("TabBar")) => &mut tabs,
                ("template", Some("Tabs")) => {
                    self.error_in(child.origin, "G7028", child.line, "`template Tabs` in a Dock — each bar of tabs is written as `template TabBar`, and one tab in it as `template Tab`");
                    continue;
                }
                ("template", Some("Splitter")) => &mut bar,
                ("template", Some("TitleBar")) => &mut title_bar,
                ("template", _) => {
                    self.error_in(child.origin, "G7028", child.line, format!("`template {}` in a Dock — a Dock has four: `template Tab` (the body of each pane's tab), `template TabBar` (each bar of tabs, with what stands after the last one), `template Splitter` (the look of each bar) and `template TitleBar` (the title bar of each window a pane is dragged into)", of.unwrap_or_default()));
                    continue;
                }
                ("layout", _) => &mut layout,
                ("when" | "transition" | "theme", _) => {
                    out.children.push(item.clone());
                    continue;
                }
                (other, _) => {
                    let hint: &str = match other {
                        "Pane" | "Tabs" | "Row" | "Column" | "repeat" => "its panes go inside its `layout` block",
                        "Splitter" => "a Dock has its bars by itself, between its groups; `template Splitter` says how they look",
                        _ => "what is shown goes inside a `Pane` of its `layout` block",
                    };
                    self.error_in(child.origin, "G7028", child.line, format!("`{other}` in a Dock's body — a Dock holds its `template` lines and its `layout` block; {hint}"));
                    continue;
                }
            };
            if slot.is_some() {
                self.error_in(child.origin, "G7028", child.line, format!("a second `{} {}` in one Dock — it has one", child.type_word, of.unwrap_or_default()));
                continue;
            }
            *slot = Some(child);
        }
        let Some(layout) = layout.filter(|layout| matches!(layout.name.as_deref(), Some("Row" | "Column"))) else {
            let line: u32 = layout.map_or(n.line, |layout| layout.line);
            self.error("G7028", line, "a Dock says where its panes are at the start, in a block `layout Row { … }` (side by side) or `layout Column { … }` (one over the other): `layout Row { Pane files title=\"Files\", width=260 { … }  Tabs editors { … } }`");
            return out;
        };
        let params: Vec<String> = match tab {
            Some(tab) => {
                out.children.push(AstItem::Node(tab.clone()));
                tab.params.iter().map(|p| p.key.clone()).collect()
            }
            None => {
                self.error_in(n.origin, "G7028", n.line, "a Dock says what a pane's tab shows: `template Tab $title=\"\" { Label text=$title }`, and each pane its `title=`");
                Vec::new()
            }
        };
        // The title bar of its pane windows: the file's, or the plain one.
        // Only a Dock whose line says that a pane may leave it has pane
        // windows: every other one is built without their boxes.
        let has_pane_windows: bool = n.props.iter().any(|p| p.key == "can_drag_pane_to_new_window" && !matches!(p.value, AstValue::Bool(false)));
        if let Some(template) = title_bar.filter(|_| !has_pane_windows) {
            self.error_in(template.origin, "G7028", template.line, "`template TitleBar` in a Dock whose panes stay in it — it is the title bar of a window a pane is dragged into; write `can_drag_pane_to_new_window=true` on the Dock's line, or take the template out");
        }
        let written_bar: Option<WrittenBar> = title_bar.filter(|_| has_pane_windows).and_then(|template| self.dock_title_bar(template));
        let params: PaneWords = PaneWords { tab: params, bar: title_bar.filter(|_| written_bar.is_some()).map(|template| template.params.clone()).unwrap_or_default() };
        // The plain bar has the room for a window's tabs; a written one
        // where its block says `PaneTabs`.
        let has_tabs_in_bar: bool = has_pane_windows && written_bar.as_ref().is_none_or(|bar| bar.has_tabs);
        let mut draft = DockDraft { name: name.clone(), scope: self.prefix.join("/"), parts: Vec::new(), is_bar_written: written_bar.is_some(), is_bar_shown_under_system: written_bar.as_ref().is_some_and(|bar| bar.is_shown_under_system), has_tabs_in_bar, has_bar_end: false, is_bar_lit: false };
        let mut panes: Vec<AstNode> = Vec::new();
        self.dock_stack(layout, layout.name.as_deref() == Some("Row"), (NO_PART, Len::Fill(1.0)), &params, &mut draft, &mut panes);
        if draft.parts.iter().all(|part| part.panes.is_empty()) {
            self.error_in(layout.origin, "G7028", layout.line, "a Dock with no `Pane` shows nothing — write at least one in its `layout` block, or a `repeat` of them in a `Tabs`");
        }
        out.children.extend(panes.into_iter().map(AstItem::Node));
        // The pools.
        // The tabs are as tall as their strip.
        let (mut strip, mut lying): (Vec<AstProp>, Vec<AstProp>) = (Vec::new(), vec![filling(n, "height")]);
        if let Some(tabs) = tabs {
            self.check_dock_look(tabs, "TabBar");
            for p in &tabs.props {
                if p.key == "spacing" { lying.push(p.clone()) } else { strip.push(p.clone()) }
            }
        }
        let from: &AstNode = tabs.unwrap_or(n);
        let mut strip: AstNode = made(from, "Tabs", Some("#strip".to_string()), strip, vec![made(from, "layout", Some("Row".to_string()), lying, Vec::new())]);
        strip.styles = tabs.map(|tabs| tabs.styles.clone()).unwrap_or_default();
        // What its block holds: a `when` is the bar's own, and the boxes stand
        // in one Row after the tabs (`dock::bar_end`).
        let (looks, boxes): (Vec<&AstNode>, Vec<&AstNode>) = tabs.into_iter().flat_map(inside).partition(|child| matches!(child.type_word.as_str(), "when" | "transition"));
        strip.children.extend(looks.iter().map(|look| AstItem::Node((*look).clone())));
        let has_bar_end: bool = !boxes.is_empty();
        if has_bar_end {
            strip.children.push(AstItem::Node(made(from, "Row", Some("#end".to_string()), vec![filling(n, "height")], boxes.into_iter().cloned().collect())));
        }
        draft.has_bar_end = has_bar_end;
        draft.is_bar_lit = has_bar_end || !looks.is_empty();
        let mut splitter: AstNode = made(bar.unwrap_or(n), "Splitter", None, bar.map(|bar| bar.props.clone()).unwrap_or_default(), Vec::new());
        if let Some(bar) = bar {
            self.check_dock_look(bar, "Splitter");
            splitter.styles = bar.styles.clone();
            splitter.children = bar.children.clone();
        }
        let mut pools: Vec<(&str, AstNode)> = vec![
            ("groups", made(n, "Column", None, Vec::new(), vec![strip])),
            ("rows", made(n, "Row", None, Vec::new(), Vec::new())),
            ("columns", made(n, "Column", None, Vec::new(), Vec::new())),
            ("bars", splitter),
        ];
        if has_pane_windows {
            pools.push(("windows", written_bar.map_or_else(|| pane_window_lines(n), |bar| made(n, "Column", None, Vec::new(), vec![bar.copy]))));
        }
        out.children.extend(pools.into_iter().map(|(pool, row)| {
            let mut repeat: AstNode = made(n, "repeat", Some(format!("{name}#{pool}")), Vec::new(), vec![row]);
            // A pane window's box is kept by its window, and gets the words
            // of the pane it shows as an item's fields.
            if pool == "windows" {
                repeat.clauses.push(("by".to_string(), AstValue::Ref { name: format!("item.{WINDOW_FIELD}"), opacity: None, pos: None }));
            }
            AstItem::Node(repeat)
        }));
        self.dock_drafts.push(draft);
        out
    }

    /// Reads the Dock's `template TitleBar` line `template`: the title bar
    /// of each window a pane is dragged into. Its words are the bar's look,
    /// as a `Row`'s, its block is what the bar holds, and each `$param` is
    /// the word of that name on the line of the Pane the window shows.
    ///
    /// Needed so a pane's window has the bar the program's other windows
    /// have: its icons, its colors, a button of its own.
    ///
    /// Mechanism: the template becomes a widget, and the row of the Dock's
    /// pool of pane windows holds one copy whose `$params` read the fields
    /// of that row's item. The Dock writes the item as the window shows
    /// another pane (`dock::Dock::give_nodes`).
    ///
    /// Returns the bar as the pool's row holds it. `None` for a line that
    /// was refused.
    fn dock_title_bar(&mut self, template: &AstNode) -> Option<WrittenBar> {
        const UNDER_SYSTEM: &str = "show_under_system_title_bar_macos_linux";
        let mut look: Vec<AstProp> = Vec::new();
        let mut is_shown_under_system: Option<bool> = None;
        for p in &template.props {
            match (&p.value, p.key.as_str()) {
                (AstValue::Bool(is_shown), UNDER_SYSTEM) => is_shown_under_system = Some(*is_shown),
                (_, UNDER_SYSTEM) => {
                    self.error_in(p.origin, "G7028", p.line, format!("`{UNDER_SYSTEM}=` is `true` or `false`"));
                    return None;
                }
                _ => look.push(p.clone()),
            }
        }
        let Some(is_shown_under_system) = is_shown_under_system else {
            self.error_in(template.origin, "G7028", template.line, format!("a Dock's `template TitleBar` says whether the bar shows on macOS and Linux, where the system draws a window's title bar, on its own line: `{UNDER_SYSTEM}=true` (it is a row under the system's: for tools) or `{UNDER_SYSTEM}=false` (it takes no room there: for a title and the window's buttons alone)"));
            return None;
        };
        // A `$param` and a word of the Pane itself would be one word with
        // two meanings on a Pane's line.
        for p in &template.params {
            let is_panes_own: bool = PropKey::from_word(&p.key).is_some_and(|key| match key {
                PropKey::Other(_) => false,
                // A Pane's size in its split, how small and large it goes, and
                // whether it shows are the Dock's to read.
                PropKey::Width | PropKey::Height | PropKey::MinWidth | PropKey::MinHeight | PropKey::MaxWidth | PropKey::MaxHeight | PropKey::Visibility => true,
                key => legal(Kind::Pane, key),
            });
            if is_panes_own || p.key == "selected" {
                self.error_in(p.origin, "G7028", p.line, format!("`${}` is named as a word a `Pane` takes itself — on a Pane's line `{}=` would mean two things; give the parameter a name of its own", p.key, p.key));
                return None;
            }
            if p.key == WINDOW_FIELD {
                self.error_in(p.origin, "G7028", p.line, format!("`${WINDOW_FIELD}` is the Dock's own name for the window the bar is in; give the parameter another name"));
                return None;
            }
        }
        let widget: String = format!("template TitleBar {}:{}", self.origin, template.line);
        let mut bar: AstNode = made(template, "Row", None, look, Vec::new());
        bar.styles = template.styles.clone();
        bar.children = template.children.clone();
        let mut tabs_rooms: u32 = 0;
        self.dock_tabs_room(&mut bar, &mut tabs_rooms);
        let declared = AstNode { type_word: "widget".to_string(), name: Some(widget.clone()), params: template.params.clone(), children: vec![AstItem::Node(bar)], line: template.line, origin: template.origin, ..AstNode::default() };
        self.widget(&declared);
        let words: Vec<AstProp> = template.params.iter().map(|p| AstProp { key: p.key.clone(), value: AstValue::Ref { name: format!("item.{}", p.key), opacity: None, pos: None }, line: template.line, origin: template.origin }).collect();
        Some(WrittenBar { copy: AstNode { type_word: widget, props: words, line: template.line, origin: template.origin, ..AstNode::default() }, is_shown_under_system, has_tabs: tabs_rooms > 0 })
    }

    /// Turns each `PaneTabs` line in the block of `inside`, a box of a
    /// Dock's `template TitleBar`, into the room the Dock seats a window's
    /// strip of tabs in: a `Row` that fills what the bar's other boxes
    /// leave, unless the line writes its own `width=` or `height=`.
    ///
    /// Needed so a window with one group of tabs has one row on top: its
    /// tabs, then the window's buttons. Without the line the bar repeats
    /// the pane's name over the strip of tabs.
    ///
    /// The Dock finds the room by its name (`dock::TABS_ROOM`). `found`
    /// counts the lines: a bar has room for one strip.
    fn dock_tabs_room(&mut self, inside: &mut AstNode, found: &mut u32) {
        for item in &mut inside.children {
            let AstItem::Node(child) = item else { continue };
            if child.type_word != PANE_TABS {
                self.dock_tabs_room(child, found);
                continue;
            }
            *found += 1;
            if *found > 1 {
                self.error_in(child.origin, "G7028", child.line, "a second `PaneTabs` in one `template TitleBar` — a window's tabs sit in one place of its bar");
            }
            if child.name.is_some() || !child.children.is_empty() {
                self.error_in(child.origin, "G7028", child.line, "`PaneTabs` takes no name and holds nothing — it is the room for the window's tabs, which the Dock's `template Tab` and `template TabBar` write: `PaneTabs` or `PaneTabs width=fill`");
            }
            let mut room: AstNode = made(child, "Row", Some(TABS_ROOM.to_string()), child.props.clone(), Vec::new());
            for key in ["width", "height"] {
                if !room.props.iter().any(|p| p.key == key) {
                    room.props.push(filling(child, key));
                }
            }
            *child = room;
        }
    }

    /// Refuses what a `template TabBar` or a `template Splitter` line has no
    /// use for.
    fn check_dock_look(&mut self, template: &AstNode, of: &str) {
        if let Some(param) = template.params.first() {
            self.error_in(param.origin, "G7028", param.line, format!("`${}` on `template {of}` — it takes no parameters: it says how every one of them looks", param.key));
        }
        if of == "Splitter" && let Some(child) = inside(template).find(|child| !matches!(child.type_word.as_str(), "when" | "transition")) {
            self.error_in(child.origin, "G7028", child.line, format!("`{}` in `template Splitter` — its line says how it looks (`template Splitter thickness=1, color=border`), and it holds nothing", child.type_word));
        }
        // The tabs of a bar are the Dock's: they are in its `layout` block.
        if of == "TabBar" && let Some(child) = inside(template).find(|child| matches!(child.type_word.as_str(), "Tab" | "layout" | "repeat" | "template")) {
            self.error_in(child.origin, "G7028", child.line, format!("`{}` in `template TabBar` — its block holds what stands after the last tab, such as a Button; the tabs are those of the panes in the Dock's `layout` block", child.type_word));
        }
    }

    /// The size the line `n` writes along its box: `width=` in a Row,
    /// `height=` in a Column. `fill` when it writes none.
    fn dock_size(&mut self, n: &AstNode, is_sideways: bool) -> Len {
        let what: &str = &n.type_word;
        let (key, along, across, stack): (PropKey, &str, &str, &str) = if is_sideways { (PropKey::Width, "width", "height", "Row") } else { (PropKey::Height, "height", "width", "Column") };
        if let Some(p) = n.props.iter().find(|p| p.key == across) {
            self.error_in(p.origin, "G7028", p.line, format!("`{across}=` on a {what} in a {stack} — it is as {} as the {stack}; its size there is `{along}=`", if is_sideways { "tall" } else { "wide" }));
        }
        let Some(p) = n.props.iter().find(|p| p.key == along) else { return Len::Fill(1.0) };
        let value: Value = self.value(&p.value, p.line, Some(key)).for_key(key);
        let value: Value = crate::runtime::deref(&self.page, NO_STR, value);
        match Sizing::from_value(value, &self.page, key) {
            Some(Sizing::Exact(size)) => Len::Exact(size),
            Some(Sizing::Fill(share)) => Len::Fill(share),
            _ => {
                self.error_in(p.origin, "G7028", p.line, format!("`{along}=` of a {what} in a Dock is a number (`{along}=260`) or `fill` — a person drags its edge, and a box as large as its content has none to drag"));
                Len::Fill(1.0)
            }
        }
    }

    /// Reads a Row or a Column of a `layout` block, with all in it.
    /// `place`: the box it is in and its size there.
    fn dock_stack(&mut self, n: &AstNode, is_sideways: bool, place: (u32, Len), params: &PaneWords, draft: &mut DockDraft, panes: &mut Vec<AstNode>) {
        let at: u32 = draft.parts.len() as u32;
        draft.parts.push(PartDraft { parent: place.0, kind: if is_sideways { Kind::Row } else { Kind::Column }, size: place.1, name: None, empty: None, panes: Vec::new() });
        self.refuse_dock_words(n, if is_sideways { "Row" } else { "Column" });
        for child in inside(n) {
            match child.type_word.as_str() {
                "Row" | "Column" => {
                    let size: Len = self.dock_size(child, is_sideways);
                    self.dock_stack(child, child.type_word == "Row", (at, size), params, draft, panes);
                }
                "Pane" => {
                    let size: Len = self.dock_size(child, is_sideways);
                    let Some((pane, node)) = self.dock_pane(child, params, false) else { continue };
                    panes.push(node);
                    draft.parts.push(PartDraft { parent: at, kind: Kind::Pane, size, name: None, empty: None, panes: vec![pane] });
                }
                "Tabs" => {
                    let size: Len = self.dock_size(child, is_sideways);
                    self.dock_group(child, (at, size), params, draft, panes);
                }
                "repeat" => self.error_in(child.origin, "G7028", child.line, "a `repeat` of panes goes in a `Tabs`: its panes share that place, behind their tabs — `Tabs editors { repeat open by $item.path { Pane file title=$item.name } }`"),
                "Splitter" => self.error_in(child.origin, "G7028", child.line, "a `Splitter` in a Dock — a Dock has its bars by itself, between its groups; `template Splitter` says how they look"),
                other => self.error_in(child.origin, "G7028", child.line, format!("`{other}` in a Dock's `layout` block — the block holds `Row`, `Column`, `Tabs` and `Pane`; what is shown goes inside a `Pane`")),
            }
        }
    }

    /// Refuses every word of a Row, a Column or a Tabs of a `layout` block
    /// but its size: those lines are places, and no boxes with a look.
    fn refuse_dock_words(&mut self, n: &AstNode, what: &str) {
        let hint: &str = if what == "Tabs" { "the look of the bars of tabs is `template TabBar`'s" } else { "a look goes on the Dock, or on a Pane" };
        if let Some(p) = n.props.iter().find(|p| !matches!(p.key.as_str(), "width" | "height")) {
            self.error_in(p.origin, "G7028", p.line, format!("`{}=` on a {what} of a Dock's `layout` block — the line says where panes are, and takes a size alone; {hint}", p.key));
        }
        if let Some(style) = n.styles.first() {
            self.error_in(n.origin, "G7028", n.line, format!("`.{style}` on a {what} of a Dock's `layout` block — the line says where panes are; {hint}"));
        }
    }

    /// Reads a `Tabs` of a `layout` block: a group of panes. `place`: the
    /// box it is in and its size there.
    fn dock_group(&mut self, n: &AstNode, place: (u32, Len), params: &PaneWords, draft: &mut DockDraft, panes: &mut Vec<AstNode>) {
        self.refuse_dock_words(n, "Tabs");
        let Some(name) = n.name.clone() else {
            self.error_in(n.origin, "G7028", n.line, "a `Tabs` of a Dock needs a name: a saved layout finds the group by it — `Tabs editors { … }`");
            return;
        };
        if draft.parts.iter().any(|part| part.name.as_ref() == Some(&name)) {
            self.error_in(n.origin, "G7028", n.line, format!("a second `Tabs {name}` in one Dock — a saved layout finds a group by its name"));
        }
        let mut part = PartDraft { parent: place.0, kind: Kind::Tabs, size: place.1, name: Some(name.clone()), empty: None, panes: Vec::new() };
        for child in inside(n) {
            match child.type_word.as_str() {
                "Pane" => {
                    self.refuse_pane_size(child);
                    let Some((pane, node)) = self.dock_pane(child, params, false) else { continue };
                    panes.push(node);
                    part.panes.push(pane);
                }
                "repeat" => {
                    let rows: Vec<&AstNode> = inside(child).collect();
                    let (Some(repeat), [row]) = (child.name.clone(), rows.as_slice()) else {
                        self.error_in(child.origin, "G7028", child.line, "a `repeat` of a Dock has a name and makes one `Pane` an item: `repeat open by $item.path { Pane file title=$item.name { … } }`");
                        continue;
                    };
                    if row.type_word != "Pane" || !child.clauses.iter().any(|(word, _)| word == "by") {
                        self.error_in(child.origin, "G7028", child.line, "a `repeat` of a Dock makes `Pane`s and needs `by`: a pane is known by its item's key, in the page's handlers and in a saved layout — `repeat open by $item.path { Pane file title=$item.name { … } }`");
                        continue;
                    }
                    self.refuse_pane_size(row);
                    let Some((pane, node)) = self.dock_pane(row, params, true) else { continue };
                    let binding: String = child.clauses.iter().find_map(|(word, value)| match value {
                        AstValue::Ref { name, .. } if word == "as" => Some(name.clone()),
                        _ => None,
                    }).unwrap_or(pane.binding.clone());
                    part.panes.push(PaneDraft { node: repeat, binding, ..pane });
                    let mut lines: AstNode = (*child).clone();
                    lines.children = vec![AstItem::Node(node)];
                    panes.push(lines);
                }
                "empty" if part.empty.is_none() => {
                    let node: String = format!("{}#empty_{name}", draft.name);
                    let mut block: AstNode = made(child, "Pane", Some(node.clone()), Vec::new(), Vec::new());
                    block.children = child.children.clone();
                    panes.push(block);
                    part.empty = Some(node);
                }
                "empty" => self.error_in(child.origin, "G7028", child.line, "a second `empty { }` in one `Tabs` — it is what the group shows with no pane in it"),
                "Tab" => self.error_in(child.origin, "G7028", child.line, "a `Tab` in a Dock's `Tabs` — write a `Pane`: its tab is made from `template Tab`, and it moves with it"),
                other => self.error_in(child.origin, "G7028", child.line, format!("`{other}` in a `Tabs` of a Dock — it holds `Pane`s, `repeat`s of them, and one `empty {{ }}`")),
            }
        }
        draft.parts.push(part);
    }

    fn refuse_pane_size(&mut self, pane: &AstNode) {
        if let Some(p) = pane.props.iter().find(|p| matches!(p.key.as_str(), "width" | "height")) {
            self.error_in(p.origin, "G7028", p.line, format!("`{}=` on a Pane in a `Tabs` — its panes share one place, and the `Tabs` line says its size; a Pane says how small it goes (`min_{}=`)", p.key, p.key));
        }
    }

    /// Reads the `Pane` line `n`.
    ///
    /// Returns the pane, and the lines to build for it: the Pane with its
    /// `Tab` in it, each with its words. `None` for a line that was refused.
    fn dock_pane(&mut self, n: &AstNode, params: &PaneWords, is_repeat: bool) -> Option<(PaneDraft, AstNode)> {
        let Some(name) = n.name.clone() else {
            self.error_in(n.origin, "G7028", n.line, "a `Pane` needs a name: it is the pane's variant in the page's handlers (`Pane files` gives `Pane::Files`), and a saved layout finds it by it");
            return None;
        };
        if let Some(child) = inside(n).find(|child| child.type_word == "Tab") {
            self.error_in(child.origin, "G7028", child.line, "a `Tab` in a Pane — the tab of every pane is made from the Dock's `template Tab`; the Pane's line gives its `$params`");
        }
        if is_repeat && let Some(p) = n.props.iter().find(|p| p.key == "selected") {
            self.error_in(p.origin, "G7028", p.line, "`selected=` on the Pane of a `repeat` would pick every one — code picks one by its key (`rt.pick_tab`)");
        }
        let (mut of_tab, mut of_pane): (Vec<AstProp>, Vec<AstProp>) = (Vec::new(), Vec::new());
        let (mut least, mut most): ([Epx; 2], [Option<Epx>; 2]) = Default::default();
        let mut is_hidden: bool = false;
        for p in &n.props {
            let key: Option<PropKey> = PropKey::from_word(&p.key);
            let is_tabs_own: bool = params.tab.contains(&p.key) || matches!(p.key.as_str(), "on:change" | "on:close" | "on:activate") || p.key == "selected" && !is_repeat;
            if is_tabs_own {
                of_tab.push(p.clone());
            } else if params.bar.iter().any(|param| param.key == p.key) {
                // Read below: the title bar of the pane's window takes it.
            } else if p.key.starts_with("on:") || key.is_some_and(|key| !matches!(key, PropKey::Other(_)) && legal(Kind::Pane, key)) {
                of_pane.push(p.clone());
            } else if let Some(key @ (PropKey::MinWidth | PropKey::MinHeight | PropKey::MaxWidth | PropKey::MaxHeight)) = key {
                let value: Value = self.value(&p.value, p.line, Some(key)).for_key(key);
                let Value::VLen(limit) = crate::runtime::deref(&self.page, NO_STR, value) else {
                    self.error_in(p.origin, "G7028", p.line, format!("`{}=` of a Pane is a number", p.key));
                    continue;
                };
                let axis: usize = usize::from(matches!(key, PropKey::MinHeight | PropKey::MaxHeight));
                if matches!(key, PropKey::MinWidth | PropKey::MinHeight) { least[axis] = limit } else { most[axis] = Some(limit) }
            } else if key == Some(PropKey::Visibility) {
                let value: Value = self.value(&p.value, p.line, key).for_key(PropKey::Visibility);
                match Visibility::from_value(crate::runtime::deref(&self.page, NO_STR, value), &self.page, PropKey::Visibility) {
                    Some(Visibility::Gone) if is_repeat => self.error_in(p.origin, "G7028", p.line, "`visibility=gone` on the Pane of a `repeat` would hide every one — code hides one (`set_visible`), or leaves its item out"),
                    Some(Visibility::Gone) => is_hidden = true,
                    Some(Visibility::Visible) => {}
                    _ => self.error_in(p.origin, "G7028", p.line, "`visibility=` of a Pane is `gone` (hidden with its tab until code shows it) or `visible` — a hidden pane keeps no room"),
                }
            } else if !matches!(p.key.as_str(), "width" | "height" | "selected") {
                // `title=` with no `$title`: the slip a reader makes first.
                let hint: String = match key {
                    _ if params.tab.is_empty() => format!("a word of its own is a `$param` of the Dock's template: `template Tab ${}=\"\" {{ … }}`", p.key),
                    _ => format!("the Dock's `template Tab` takes {}", params.tab.iter().map(|word| format!("`{word}=`")).collect::<Vec<_>>().join(", ")),
                };
                self.error_in(p.origin, "G7028", p.line, format!("`{}=` is no word of a Pane — {hint}", p.key));
            }
        }
        let mut pane: AstNode = made(n, "Pane", Some(name.clone()), of_pane, vec![made(n, "Tab", None, of_tab, Vec::new())]);
        pane.styles = n.styles.clone();
        pane.children.extend(n.children.iter().cloned());
        // A word the line leaves out is what the template says for it.
        let bar_words: Vec<AstProp> = params.bar.iter().map(|param| n.props.iter().find(|p| p.key == param.key).unwrap_or(param).clone()).collect();
        Some((PaneDraft { node: name.clone(), name, is_repeat, least, most, is_hidden, line: n.line, bar_words, binding: "item".to_string() }, pane))
    }

    /// The `Tab` in the pane `pane`.
    fn tab_of_pane(&self, pane: NodeId) -> Option<NodeId> {
        self.page.children(pane).find(|child| self.page.nodes[*child].kind == Kind::Tab)
    }

    /// Refuses the `Dock` or `Tabs` `at` in a place its tabs cannot be told
    /// apart: a row of a `repeat`, and a widget's copy with no name.
    pub(super) fn refuse_tabs_place(&mut self, at: NodeId, code: &str) {
        let (what, line): (&str, u32) = (kind_name(self.page.nodes[at].kind), self.page.nodes[at].line);
        let mut above: NodeId = at;
        while above != NO_NODE {
            if self.page.repeats.iter().any(|r| r.template == above) {
                self.error_at(at.index(), code, line, format!("a `{what}` in a repeat's row is not built yet — write it outside the `repeat`"));
                return;
            }
            above = self.page.nodes[above].parent;
        }
        let name: StrId = self.page.nodes[at].name;
        let is_found: bool = name != NO_STR && match self.page.str(name).rsplit_once('/') {
            Some((copy, _)) => self.page.find(copy).is_some(),
            None => true,
        };
        if !is_found {
            self.error_at(at.index(), code, line, format!("a `{what}` in a widget's copy that has no name — code and a saved layout find it by that name: `MyWidget left`, not `MyWidget`"));
        }
    }

    /// Lists each Dock with the nodes it is made of (`Page::docks`), gives
    /// each pane's tab its place in the Dock's enum, and refuses a Dock or a
    /// Pane where none can be.
    pub(super) fn list_docks(&mut self) {
        for draft in std::mem::take(&mut self.dock_drafts) {
            // The name of a node made from a line of the Dock.
            let full = |name: &str| -> String { if draft.scope.is_empty() { name.to_string() } else { format!("{}/{name}", draft.scope) } };
            let pool = |pool: &str| -> NodeId { self.page.find(&full(&format!("{}#{pool}", draft.name))).unwrap_or(NO_NODE) };
            let (groups, rows, columns, bars, windows): (NodeId, NodeId, NodeId, NodeId, NodeId) = (pool("groups"), pool("rows"), pool("columns"), pool("bars"), pool("windows"));
            // By its boxes: a Dock that is the whole body of a widget has the
            // name of the widget's copy. None for a line that was refused.
            // `windows` is `NO_NODE` for a Dock whose panes stay in it.
            if [groups, rows, columns, bars].contains(&NO_NODE) {
                continue;
            }
            let dock: NodeId = self.page.nodes[groups].parent;
            // Refused, it is listed all the same: the build has failed, and
            // its boxes would each be reported as lost ones.
            self.refuse_tabs_place(dock, "G7028");
            let first: u32 = self.page.dock_parts.len() as u32;
            let mut place: u16 = 0;
            for part in &draft.parts {
                let first_pane: u32 = self.page.dock_panes.len() as u32;
                let mut has_start: bool = false;
                for pane in &part.panes {
                    let Some(node) = self.page.find(&full(&pane.node)) else { continue };
                    let of: Option<NodeId> = if pane.is_repeat { self.page.repeats.iter().find(|r| r.node == node).map(|r| r.template) } else { Some(node) };
                    let Some(tab) = of.and_then(|of| self.tab_of_pane(of)) else { continue };
                    self.page.nodes[tab].choice_place = place;
                    if self.page.nodes[tab].initial_states & SELECTED != 0 {
                        if has_start {
                            self.error("G7028", pane.line, "a second `Pane` with `selected=true` in one `Tabs` — one pane shows at the start");
                        }
                        has_start = true;
                    }
                    let name: StrId = self.intern(&pane.name);
                    let at: u32 = self.page.dock_panes.len() as u32;
                    for word in &pane.bar_words {
                        let field: Option<&str> = match &word.value {
                            AstValue::Ref { name, .. } if pane.is_repeat => name.strip_prefix(pane.binding.as_str()).and_then(|rest| rest.strip_prefix('.')),
                            _ => None,
                        };
                        let (value, field): (Value, StrId) = match (&word.value, field) {
                            (_, Some(field)) => (Value::VBool(false), self.intern(field)),
                            // A word is kept as written: the bar's property
                            // reads it (`visibility=$shows` with `shows=gone`).
                            (AstValue::Ident { word, .. }, None) => (Value::VIdent(self.intern(word)), NO_STR),
                            (written, None) => {
                                // As the property takes it that the bar puts
                                // the `$param` into: a picture for `source=`.
                                let key: PropKey = crate::dock::bar_word_key(&self.page, windows, &word.key).unwrap_or(PropKey::Text);
                                let value: Value = self.value(written, word.line, Some(key)).for_key(key);
                                (crate::runtime::deref(&self.page, NO_STR, value), NO_STR)
                            }
                        };
                        let param: StrId = self.intern(&word.key);
                        self.page.dock_bar_words.push(DockBarWord { pane: at, param, value, field });
                    }
                    self.page.dock_panes.push(DockPane { node, place, name, is_repeat: pane.is_repeat, least: pane.least, most: pane.most, is_hidden: pane.is_hidden });
                    place += 1;
                }
                let panes: (u32, u32) = (first_pane, self.page.dock_panes.len() as u32 - first_pane);
                let name: StrId = part.name.as_ref().map_or(NO_STR, |name| self.intern(name));
                let empty: NodeId = part.empty.as_ref().and_then(|name| self.page.find(&full(name))).unwrap_or(NO_NODE);
                let parent: u32 = if part.parent == NO_PART { NO_PART } else { first + part.parent };
                self.page.dock_parts.push(DockPart { parent, kind: part.kind, size: part.size, name, empty, panes });
            }
            self.page.docks.push(DockPlan { dock, groups, rows, columns, bars, windows, parts: (first, draft.parts.len() as u32), is_bar_written: draft.is_bar_written, is_bar_shown_under_system: draft.is_bar_shown_under_system, has_tabs_in_bar: draft.has_tabs_in_bar, has_bar_end: draft.has_bar_end, is_bar_lit: draft.is_bar_lit });
        }
        // A Pane anywhere else has no Dock to show it.
        for at in 0..self.page.nodes.len() {
            let (kind, line, parent): (Kind, u32, NodeId) = (self.page.nodes[at].kind, self.page.nodes[at].line, self.page.nodes[at].parent);
            if kind != Kind::Pane {
                continue;
            }
            let holder: NodeId = if parent != NO_NODE && self.page.nodes[parent].kind == Kind::Repeat { self.page.nodes[parent].parent } else { parent };
            if holder == NO_NODE || self.page.nodes[holder].kind != Kind::Dock {
                let is_in: &str = if parent == NO_NODE { "no box" } else { kind_name(self.page.nodes[parent].kind) };
                self.error_at(at, "G7028", line, format!("a `Pane` is a pane of a `Dock`: it is written in the Dock's `layout` block — here it is in {is_in}; a box with a look is a `Panel`"));
            }
        }
    }
}
