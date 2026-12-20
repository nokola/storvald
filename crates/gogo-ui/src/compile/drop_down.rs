//! What a `DropDown`'s line becomes: the checks of what it holds, and the
//! boxes the build makes for its list (`crate::drop_down`).
//!
//! Needed as lines, not as boxes made by hand: its rows sit in a `choice`,
//! so the enum, the handler, `Runtime::pick` and a `repeat` of rows are the
//! `choice`'s, with no code of their own here.

use super::{Compiler, TmpNode, WhenTmp};
use crate::ast::{AstItem, AstNode, AstProp, AstValue};
use crate::drop_down::DropDownInfo;
use crate::page::{Kind, Len, NodeId, Page, Prop, PropKey, State, Value};

/// The flag on a DropDown whose lines are read. No flag a file writes has a
/// `#`.
const READ: &str = "#read";

/// The end of the name of the list's box: `size#list`.
const LIST: &str = "#list";

/// The words of a DropDown's line that are its `choice`'s.
const OF_THE_CHOICE: [&str; 2] = ["value", "on:change"];

/// Who hears a pick of the DropDown whose rows are being built.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum DropRows {
    /// The DropDown's `on:change=`, by the row's name.
    Named,
    /// Each row's own `on:activate=`: a row needs no name.
    HeardEach,
}

/// Whether a DropDown's lines are read already.
pub(super) fn is_read(n: &AstNode) -> bool {
    n.flags.iter().any(|flag| flag == READ)
}

/// A line the build writes, as if on the line of `at`.
fn made(at: &AstNode, type_word: &str, name: Option<String>, props: Vec<AstProp>, children: Vec<AstItem>) -> AstNode {
    AstNode { type_word: type_word.to_string(), name, props, children, line: at.line, origin: at.origin, ..AstNode::default() }
}

/// `key=word` on the line of `at`.
fn word(at: &AstNode, key: &str, word: &str) -> AstProp {
    AstProp { key: key.to_string(), value: AstValue::Ident { word: word.to_string(), opacity: None, pos: None }, line: at.line, origin: at.origin }
}

/// Whether `item`, a line of a DropDown, is a row with an `on:activate=`, or
/// makes such rows.
fn hears_itself(item: &AstItem) -> bool {
    match item {
        AstItem::Node(line) if line.type_word == "repeat" => line.children.iter().any(hears_itself),
        AstItem::Node(line) => line.type_word == "Radio" && line.props.iter().any(|prop| prop.key == "on:activate"),
        AstItem::Assign { .. } => false,
    }
}

impl Compiler<'_> {
    /// Builds the DropDown `n`: its rows in a `choice` of its name, in a list
    /// that scrolls, over the page.
    pub(super) fn drop_down_node(&mut self, n: &AstNode, parent_kind: Option<Kind>, instance: Option<&AstNode>) -> TmpNode {
        let mut out: AstNode = n.clone();
        out.flags.push(READ.to_string());
        let (rows, mut own): (Vec<AstItem>, Vec<AstItem>) = std::mem::take(&mut out.children).into_iter().partition(|item| matches!(item, AstItem::Node(line) if !matches!(line.type_word.as_str(), "when" | "transition" | "theme" | "Menu")));
        let has_lines: bool = !rows.is_empty();
        let rows: Vec<AstItem> = rows.into_iter().filter(|item| if let AstItem::Node(line) = item { self.is_drop_down_row(line) } else { false }).collect();
        let is_heard: bool = n.props.iter().any(|prop| prop.key == "on:change");
        let hears: DropRows = if !is_heard && rows.iter().any(hears_itself) { DropRows::HeardEach } else { DropRows::Named };
        if rows.is_empty() {
            // A line that cannot be a row has its own error.
            if !has_lines {
                self.error_in(n.origin, "G7033", n.line, "a `DropDown` with nothing to pick — write its rows in it: `DropDown size value=small, on:change=SizePicked { Radio small text=\"Small\"  Radio large text=\"Large\" }`");
            }
            return self.node_inner(&out, parent_kind, instance);
        }
        if hears == DropRows::Named && n.name.is_none() {
            self.error_in(n.origin, "G7033", n.line, "a `DropDown` with no name: the name names the enum its pick comes as (`DropDown size on:change=SizePicked { … }` gives `Size`); with `on:activate=` on each row and no `on:change=`, it needs none");
        }
        let (of_choice, kept): (Vec<AstProp>, Vec<AstProp>) = std::mem::take(&mut out.props).into_iter().partition(|prop| OF_THE_CHOICE.contains(&prop.key.as_str()));
        out.props = kept;
        let choice: AstNode = made(n, "choice", n.name.clone().filter(|_| hears == DropRows::Named), of_choice, rows);
        let column: AstNode = made(n, "Column", None, vec![word(n, "width", "fill")], vec![AstItem::Node(choice)]);
        // As high as its rows, to a cap: which one is written as it opens
        // (`Runtime::open_drop_down`).
        let cap: AstProp = AstProp { key: "max_height".to_string(), value: AstValue::Num { value: 0.0, unit: String::new() }, line: n.line, origin: n.origin };
        let scroll: AstNode = made(n, "Scroll", None, vec![word(n, "width", "fill"), word(n, "height", "hug"), cap], vec![AstItem::Node(column)]);
        let base: String = n.name.clone().unwrap_or_else(|| format!("dropDown{}", n.line));
        own.push(AstItem::Node(super::menu::as_read(made(n, "Menu", Some(format!("{base}{LIST}")), Vec::new(), vec![AstItem::Node(scroll)]))));
        out.children = own;
        let outer: Option<DropRows> = self.drop_rows.replace(hears);
        let built: TmpNode = self.node_inner(&out, parent_kind, instance);
        self.drop_rows = outer;
        built
    }

    /// Whether `line` can be a line of a DropDown's list; says what is wrong
    /// with one that cannot (G7033).
    fn is_drop_down_row(&mut self, line: &AstNode) -> bool {
        match line.type_word.as_str() {
            "Divider" => return true,
            "repeat" => {
                return line.children.iter().all(|item| match item {
                    AstItem::Node(row) => row.type_word == "empty" || self.is_drop_down_row(row),
                    AstItem::Assign { .. } => true,
                });
            }
            "Radio" => {}
            other => {
                self.error_in(line.origin, "G7033", line.line, format!("`{other}` in a DropDown — it holds its rows: a `Radio` each, `Divider`s between them, and a `repeat` of `Radio`s"));
                return false;
            }
        }
        let has_body: bool = line.children.iter().any(|item| matches!(item, AstItem::Node(child) if !matches!(child.type_word.as_str(), "when" | "transition" | "theme")));
        if has_body || !line.props.iter().any(|prop| prop.key == "text") {
            self.error_in(line.origin, "G7033", line.line, "a row of a DropDown is its words: `Radio small text=\"Small\"` — the closed box shows the same words when it is picked, so a row has no body");
            return false;
        }
        true
    }

    /// What gogo itself says about a row of a DropDown, `tmp`: as wide as the
    /// list, with a MenuItem's room around its words, and lit while it is the
    /// one Enter takes.
    pub(super) fn drop_row_looks(&mut self, tmp: &mut TmpNode, padding_written: [bool; 4]) {
        tmp.node.is_drop_row = true;
        if tmp.node.placement.width == Len::Unset {
            tmp.node.placement.width = Len::Fill(1.0);
        }
        for side in 0..4 {
            if !padding_written[side] {
                tmp.node.placement.padding[side] = crate::menu::MENU_ITEM_PADDING[side];
            }
        }
        tmp.whens.insert(0, self.lit_row_look(tmp.node.line));
    }

    /// The look of the line of a list that Enter takes: on the page's
    /// `accent`.
    pub(super) fn lit_row_look(&mut self, line: u32) -> WhenTmp {
        let accent: Value = self.value(&AstValue::Ident { word: "accent".to_string(), opacity: None, pos: None }, line, Some(PropKey::Background));
        WhenTmp { origin: crate::ast::ORIGIN_UNSET, state: State::Focused, line, props: vec![Prop { key: PropKey::Background, value: accent }], descendants: Vec::new(), host: false, styled: true, template: false, to_row: false }
    }
}

impl TmpNode {
    /// Whether this is the box of a DropDown's list, which the build made: a
    /// `Menu`, but none a right click opens.
    pub(super) fn is_drop_list(&self, page: &Page) -> bool {
        self.node.kind == Kind::Menu && page.str(self.node.name).ends_with(LIST)
    }
}

impl Page {
    /// Lists each `DropDown` with the boxes the build made for it
    /// (`Page::drop_downs`), once every node has its id.
    pub(crate) fn list_drop_downs(&mut self) {
        let mut found: Vec<DropDownInfo> = Vec::new();
        for node in self.node_ids().filter(|node| self.nodes[*node].kind == Kind::DropDown) {
            let Some(list) = self.children(node).find(|child| self.nodes[*child].kind == Kind::Menu && self.str(self.nodes[*child].name).ends_with(LIST)) else { continue };
            let scroll: Option<NodeId> = self.children(list).next();
            if let Some(scroll) = scroll {
                found.push(DropDownInfo { node, list, scroll });
            }
        }
        self.drop_downs = found;
    }
}
