//! What a `Toolbar`'s line becomes: the check that it says what it does
//! with the tools that do not fit (`overflow=`), and for `overflow=more`
//! the boxes the build makes after its tools (`crate::toolbar`), the "…"
//! button as its `template More` line says it looks.

use super::{Compiler, TmpNode, WhenTmp};
use crate::ast::{AstItem, AstNode, AstValue};
use crate::page::{Kind, NO_NODE, NO_STR, NodeId, Page, Prop};
use crate::parser::parse;
use crate::toolbar::{ToolbarMore, is_list_look};
use crate::units::Epx;

/// The boxes of a `Toolbar overflow=more`, as a file would write them,
/// with stand-in names (`made_name`). The "…" Button shows the list while
/// it is on, and wears the Toolbar's `template More` line; the list's
/// Column takes the Toolbar's looks (`give_list_the_toolbars_looks`);
/// `AWAY` is never shown.
const MORE_LINES: &str = "Button MORE toggle=true, text=\"…\" {
    Popup LIST side=bottom, align=end, visibility=gone {
        Column TOOLS
    }
    when selected LIST.visibility = visible
}
Layers AWAY visibility=gone
";

/// Whether a Toolbar's lines are read already (`Compiler::toolbar_lines`).
pub(super) fn is_read(n: &AstNode) -> bool {
    n.flags.iter().any(|flag| flag == READ)
}

/// The flag on a Toolbar whose lines are read. No flag a file writes has
/// a `#`.
const READ: &str = "#read";

/// The name the build gives a box it makes for the Toolbar named `base`:
/// `tools#more`. No name a file writes has a `#`.
fn made_name(base: &str, stand_in: &str) -> String {
    format!("{base}#{}", stand_in.to_lowercase())
}

/// `node` and everything in it as if written on `at`'s line, in its
/// file, with the stand-in names made (`made_name`).
fn place(node: &mut AstNode, at: &AstNode, base: &str) {
    node.line = at.line;
    node.origin = at.origin;
    if let Some(name) = node.name.as_mut()
        && name.chars().all(|letter| letter.is_ascii_uppercase())
    {
        *name = made_name(base, name);
    }
    for prop in &mut node.props {
        prop.line = at.line;
        prop.origin = at.origin;
        if let Some((target, word)) = prop.key.split_once('.')
            && target.chars().all(|letter| letter.is_ascii_uppercase())
        {
            prop.key = format!("{}.{word}", made_name(base, target));
        }
    }
    for item in &mut node.children {
        match item {
            AstItem::Node(child) => place(child, at, base),
            AstItem::Assign { key, line, .. } => {
                *line = at.line;
                if let Some((target, word)) = key.split_once('.')
                    && target.chars().all(|letter| letter.is_ascii_uppercase())
                {
                    *key = format!("{}.{word}", made_name(base, target));
                }
            }
        }
    }
}

impl Compiler<'_> {
    /// Reads the Toolbar `n`'s line: it says what the Toolbar does with the
    /// tools that do not fit its width (`overflow=`), and a Toolbar that
    /// keeps them in a list (`overflow=more`) gets the boxes for it after
    /// its tools.
    ///
    /// Needed on every Toolbar: a toolbar whose tools run past its edge
    /// hides them with no sign, so the file says on its own line what
    /// happens instead.
    ///
    /// Returns the lines to build in its place.
    pub(super) fn toolbar_lines(&mut self, n: &AstNode) -> AstNode {
        let mut out: AstNode = n.clone();
        out.flags.push(READ.to_string());
        let template: Option<AstNode> = self.toolbar_template(&mut out);
        let Some(overflow) = n.props.iter().find(|p| p.key == "overflow") else {
            self.error_in(n.origin, "G7029", n.line, "a `Toolbar` says what it does with tools that do not fit its width, on its own line: `overflow=more` (they wait in a list a \"…\" button at its end opens) or `overflow=wrap` (they go on to a new line)");
            return out;
        };
        let is_more: bool = matches!(&overflow.value, AstValue::Ident { word, .. } if word == "more");
        if !is_more {
            if let Some(template) = &template {
                self.error_in(template.origin, "G7029", template.line, "`template More` in a Toolbar with `overflow=wrap` — its tools go on to new lines, and it has no \"…\" button to look like anything; take the line out, or write `overflow=more`");
            }
            return out;
        }
        let Some(template) = template else {
            self.error_in(n.origin, "G7029", n.line, "a `Toolbar overflow=more` says how its \"…\" button looks, in its body: `template More .Tool, text=\"…\"` (a Button's words, and its `when` lines); with no words of its own it is gogo's plain Button");
            return out;
        };
        if n.props.iter().any(|p| p.key == "width" && matches!(&p.value, AstValue::Ident { word, .. } if word == "hug")) {
            self.error_in(n.origin, "G7029", n.line, "`overflow=more` with `width=hug` — a Toolbar that keeps its tools in a list takes the width it is given and no more, so as wide as what it holds is no width at all; write `width=fill` or a number");
        }
        let base: String = n.name.clone().unwrap_or_else(|| format!("toolbar{}", n.line));
        let mut diags = Vec::new();
        let mut made: Vec<AstItem> = parse(MORE_LINES, &mut diags).items;
        debug_assert!(diags.is_empty(), "the lines of a Toolbar's list read: {diags:?}");
        for item in &mut made {
            if let AstItem::Node(node) = item {
                place(node, n, &base);
            }
        }
        if let Some(AstItem::Node(more)) = made.first_mut() {
            // The button as `template More` says, on the template's own
            // lines: its words after the made ones, so a `text=` of its
            // own wins, its styles, its `when` lines and what it shows.
            more.props.extend(template.props);
            more.styles = template.styles;
            more.children.extend(template.children);
        }
        out.children.extend(made);
        out
    }

    /// Gives the column of the "…" list of the Toolbar `built` the looks
    /// the Toolbar has at rest (`is_list_look`): those of its line and of
    /// the styles it takes.
    ///
    /// Needed so the tools that do not fit lie on the same plate as the
    /// ones that do. With the words of the line alone, a Toolbar whose
    /// `background=` is in a style had its row on a plate and its list on
    /// none: the page showed between the list's tools.
    ///
    /// Gotcha: the looks a `when` writes follow in `toolbar_whens_for_lists`,
    /// and what code writes in `Runtime::toolbar_list_for`. An `anim` or a
    /// `transition` of the Toolbar's look does not reach its list.
    pub(super) fn give_list_the_toolbars_looks(&self, built: &mut TmpNode) {
        let looks: Vec<Prop> = built.props.iter().filter(|prop| is_list_look(prop.key)).copied().collect();
        // The paddings are no words of a built box: its placement holds them.
        let (padding, padding_safe): ([Epx; 4], [bool; 4]) = (built.node.placement.padding, built.node.placement.padding_safe);
        let page: &Page = &self.page;
        let Some(more) = built.children.iter_mut().find(|child| child.node.kind == Kind::Button && child.node.name != NO_STR && page.str(child.node.name).ends_with("#more")) else { return };
        let Some(list) = more.children.iter_mut().find(|child| child.node.kind == Kind::Popup) else { return };
        if let Some(column) = list.children.first_mut() {
            column.props.extend(looks);
            column.node.placement.padding = padding;
            column.node.placement.padding_safe = padding_safe;
        }
    }

    /// The `when`s that the columns of the "…" lists take from their
    /// Toolbars: for each `when` on a Toolbar that writes one of its looks
    /// (`is_list_look`), one that writes the same to the list's column and
    /// watches what the Toolbar's watches. `whens`, `watched`: each node's
    /// `when`s, and for each the node whose state it watches (`NO_NODE`:
    /// its own).
    ///
    /// Needed so the list keeps the Toolbar's plate while a state, an
    /// arrangement or a screen class changes it, whether the `when` is in
    /// the Toolbar's body, in a style, or at the page's top.
    ///
    /// Gotcha: not a `when` written as one to a box inside
    /// (`when disabled list.background=…`): that one climbs to the press
    /// surface around the Toolbar and would watch that, not the Toolbar.
    ///
    /// Returns (the column, its `when`, the node it watches) for each.
    pub(super) fn toolbar_whens_for_lists(&self, whens: &[Vec<WhenTmp>], watched: &[Vec<NodeId>]) -> Vec<(NodeId, WhenTmp, NodeId)> {
        let mut for_lists: Vec<(NodeId, WhenTmp, NodeId)> = Vec::new();
        for at in 0..self.page.nodes.len() {
            let toolbar: NodeId = NodeId::from_index(at);
            if self.page.nodes[toolbar].kind != Kind::Toolbar {
                continue;
            }
            let Some(made) = self.page.toolbar_more_of(toolbar) else { continue };
            for (when, watches) in whens[at].iter().zip(&watched[at]).filter(|(when, _)| !when.host) {
                let props: Vec<Prop> = when.props.iter().filter(|prop| is_list_look(prop.key)).copied().collect();
                if props.is_empty() {
                    continue;
                }
                let copy = WhenTmp { origin: when.origin, state: when.state, line: when.line, props, descendants: Vec::new(), host: false, styled: when.styled, template: when.template, to_row: false };
                for_lists.push((made.column, copy, if *watches == NO_NODE { toolbar } else { *watches }));
            }
        }
        for_lists
    }

    /// Takes the `template` lines out of the Toolbar `out`'s body and
    /// returns its `template More`: the line that says how its "…" button
    /// looks.
    ///
    /// Needed so a Toolbar's "…" button looks like its other tools: it is
    /// made by the build, so no other line of the file reaches it.
    ///
    /// Gotcha: refuses (G7029) any other template, a second `template
    /// More`, a `$param` on it, and `toggle=`: the button turns on and off
    /// by itself.
    fn toolbar_template(&mut self, out: &mut AstNode) -> Option<AstNode> {
        let mut found: Option<AstNode> = None;
        let mut kept: Vec<AstItem> = Vec::with_capacity(out.children.len());
        for item in std::mem::take(&mut out.children) {
            let AstItem::Node(child) = &item else {
                kept.push(item);
                continue;
            };
            if child.type_word != "template" {
                kept.push(item);
                continue;
            }
            if child.name.as_deref() != Some("More") {
                self.error_in(child.origin, "G7029", child.line, format!("`template {}` in a Toolbar — a Toolbar has one, `template More`: how its \"…\" button looks", child.name.as_deref().unwrap_or_default()));
            } else if found.is_some() {
                self.error_in(child.origin, "G7029", child.line, "a second `template More` in one Toolbar — it has one \"…\" button");
            } else {
                if let Some(param) = child.params.first() {
                    self.error_in(param.origin, "G7029", param.line, format!("`${}` on `template More` — it takes no parameters: it says how the Toolbar's one \"…\" button looks", param.key));
                }
                if let Some(toggle) = child.props.iter().find(|p| p.key == "toggle") {
                    self.error_in(toggle.origin, "G7029", toggle.line, "`toggle=` on `template More` — the \"…\" button turns on while its list shows and off when it closes, by itself");
                }
                found = Some(child.clone());
            }
        }
        out.children = kept;
        found
    }
}

impl Page {
    /// The boxes the build made for the Toolbar `toolbar`. `None` for one
    /// that wraps: it has none.
    pub(crate) fn toolbar_more_of(&self, toolbar: NodeId) -> Option<ToolbarMore> {
        let made = |parent: NodeId, kind: Kind, end: &str| self.children(parent).find(|child| self.nodes[*child].kind == kind && self.str(self.nodes[*child].name).ends_with(end));
        let (more, away): (NodeId, NodeId) = (made(toolbar, Kind::Button, "#more")?, made(toolbar, Kind::Layers, "#away")?);
        let list: NodeId = self.children(more).find(|child| self.nodes[*child].kind == Kind::Popup)?;
        let column: NodeId = self.children(list).next()?;
        Some(ToolbarMore { toolbar, more, list, column, away })
    }

    /// Lists each `Toolbar overflow=more` with the boxes the build made for
    /// it (`Page::toolbar_mores`), once every node has its id. In
    /// `Page::popups` its list comes before what its tools open: that is
    /// placed against a tool, which moves with the list.
    pub(crate) fn list_toolbar_mores(&mut self) {
        let mores: Vec<ToolbarMore> = self.node_ids().filter(|node| self.nodes[*node].kind == Kind::Toolbar).filter_map(|toolbar| self.toolbar_more_of(toolbar)).collect();
        for more in &mores {
            // The list is in the Toolbar itself: `first` is never after `own`.
            let first: Option<usize> = self.popups.iter().position(|popup| self.is_under(*popup, more.toolbar));
            if let Some((first, own)) = first.zip(self.popups.iter().position(|popup| *popup == more.list)) {
                self.popups[first..=own].rotate_right(1);
            }
        }
        self.toolbar_mores = mores;
    }
}
