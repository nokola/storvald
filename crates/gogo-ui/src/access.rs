//! A page as a screen reader is told of it: a tree of named controls and
//! texts, each with its state (`read_page`). What a reader asks of one of
//! them is `AccessAsk`, done by `Input::carry_out_ask` as a key or a click
//! does it.
//!
//! gogo knows no platform: a host hands the nodes to the one it runs on
//! (TurboDot, through AccessKit). They are read when asked for, so a page
//! nobody reads aloud costs nothing.
//!
//! **A file says nothing for it.** A control's name is, the first there is:
//!
//! 1. its `accessibility_name=`;
//! 2. for an Image: what its picture's file says it shows (an SVG's
//!    `aria-label`), unless the Image's line writes
//!    `accessibility_name=""`;
//! 3. its own `text=`;
//! 4. the words of the Labels in it (a List's row, a Button with an icon and
//!    a Label), but for a slider's own number;
//! 5. for a Slider, a Toggle, a Check, a DropDown and an Input: the words
//!    right before it in its Row or Column (`Label text="Volume"`, then the
//!    Slider); for a Toggle and a Check with none, the Label right after it;
//! 6. for an Input: its `placeholder_text=`.
//!
//! For a widget a person slides or switches, 5 comes before 4: the words in it
//! say where it stands. One with two words in it (`On | Off`) says the one it
//! stands on, and not on or off.
//!
//! A Label that names the control it is in is no node of its own: a reader
//! would say it twice. A box that only lays out others is left out, unless it
//! has an `accessibility_name=`.

mod text;

use std::fmt::Write as _;

use crate::frame::Frame;
use crate::input::{b_value_of, input_text, list_ancestor, live_behavior, toggle_on, value_of};
use crate::layout::RectEpx;
use crate::page::{Kind, NO_CHOICE, NO_NODE, NodeId, Page, Payload, PropKey, Value};
use crate::rich::LinkId;
use crate::runtime::{LEAF, OPENED, Resolved, RowAt, Runtime, SELECTED};

/// What a node is to a reader.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AccessRole {
    /// The page itself: every other node is in it.
    Page,
    /// A box with a name, or a widget the keyboard goes to.
    Group,
    Text,
    /// A heading of a Document, its `level` from 0.
    Heading,
    /// Words that can be pressed, in a Label or a Document.
    Link,
    Image,
    Button,
    Check,
    Switch,
    Radio,
    Slider,
    /// An `Input`, and a Document that is typed in.
    Field,
    /// A Document that is read.
    Document,
    DropDown,
    /// A List whose rows are picked, and the list of a DropDown.
    PickList,
    PickRow,
    /// A List whose rows are not picked.
    List,
    Row,
    Tree,
    TreeRow,
    TabStrip,
    Tab,
    /// What a Dock's tab shows.
    Pane,
    Toolbar,
    Splitter,
    Menu,
    MenuItem,
    /// A box that scrolls what is in it.
    Scroll,
    /// A Surface: only the program's code knows what it shows.
    Drawing,
    /// A box the host shows another page in, and nothing else to a reader:
    /// the host puts that page's nodes in it.
    ChildPage,
}

/// Which thing a node is, for as long as the page runs: a List's row keeps it
/// while it scrolls, though its boxes go from one item to the next.
///
/// A reader holds on to what it reads by this.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AccessId(pub u64);

/// The number a control stands at.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AccessNumber {
    pub now: f32,
    pub least: f32,
    pub most: f32,
    /// What one press of an arrow key adds.
    pub step: f32,
}

/// What a node holds, beside its name.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum AccessValue {
    #[default]
    Nothing,
    /// A DropDown's row picked; the side a switch with two words stands on; a
    /// link's address.
    Words(String),
    Number(AccessNumber),
    /// The text of a field.
    Text { text: String, placeholder: String, is_multiline: bool, is_read_only: bool },
}

/// A line of a text that is typed in, as it shows: a line that folds is one.
#[derive(Clone, Debug, PartialEq)]
pub struct AccessLine {
    /// With the line break at its end, when the text has one there.
    pub text: String,
    pub rect: RectEpx,
    /// Which line of the whole text it is, from 0.
    pub number: usize,
}

impl AccessLine {
    /// Its letters as a caret goes over them: an emoji of many parts is one,
    /// a line break too.
    pub fn letters(&self) -> impl Iterator<Item = &str> {
        gogo_edit::letters(&self.text)
    }
}

/// A place in a text: before the byte `byte` of the line `line` of
/// `AccessNode::lines`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessPoint {
    pub line: usize,
    pub byte: usize,
}

/// A caret, and what it selects: from `anchor` to `head`, where it blinks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessCaret {
    pub anchor: AccessPoint,
    pub head: AccessPoint,
}

/// Where a row is among the others, from 0.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AccessPlace {
    pub at: u32,
    pub of: u32,
}

/// One control or text of a page (`read_page`).
#[derive(Clone, Debug, PartialEq)]
pub struct AccessNode {
    pub id: AccessId,
    /// The box it is now: what an ask goes to. For a part of a text, the
    /// Label or the Document.
    pub node: NodeId,
    /// The place in the list of the node it is in. `None`: the page itself.
    pub parent: Option<usize>,
    pub role: AccessRole,
    /// In the language that shows. For a `Text` its words.
    pub name: String,
    pub value: AccessValue,
    /// Where it was laid out, in the page's own space.
    pub rect: RectEpx,
    pub is_disabled: bool,
    /// Whether the keyboard goes to it.
    pub takes_keys: bool,
    /// On or off, for what is switched: a Check, a Toggle, a Radio, a Button
    /// with `toggle=true`.
    pub is_on: Option<bool>,
    /// Picked or not: a row of a list, a tab.
    pub is_picked: Option<bool>,
    /// Open or closed: a DropDown, a Tree's row with rows under it.
    pub is_open: Option<bool>,
    /// A List that takes more than one row picked.
    pub takes_many: bool,
    /// How deep a Tree's row is, and which heading a heading is, from 0.
    pub level: Option<u16>,
    pub place: Option<AccessPlace>,
    /// The keys that do the same (`keys=` of a MenuItem).
    pub keys: String,
    /// The lines of a field, those in view of a Document that is typed in.
    pub lines: Vec<AccessLine>,
    /// `None` when it has no caret, or one on none of `lines`.
    pub caret: Option<AccessCaret>,
    /// The link code wrote that this is: `AccessAsk::PressLink` presses it.
    pub link: Option<LinkId>,
}

/// Where a screen reader is (`Input::read_at`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadAt {
    pub node: NodeId,
    /// The link code wrote in the text `node`, as `AccessNode::link` has it.
    pub link: Option<LinkId>,
}

/// What a reader asks of a node (`Input::carry_out_ask`).
#[derive(Clone, Debug, PartialEq)]
pub enum AccessAsk {
    /// A click on it.
    Press,
    /// The keyboard goes to it.
    Focus,
    /// One step of a Slider, a Toggle or a Splitter.
    StepUp,
    StepDown,
    /// The number of a Slider.
    SetNumber(f32),
    /// The text of an Input, in place of the one it has.
    SetText(String),
    /// Typed into a field, over what is selected.
    Type(String),
    /// Puts the caret of a field: each place is a line of the whole text
    /// (`AccessLine::number`) and a byte of it.
    Select(AccessCaret),
    /// A click on a link code wrote, in a Label or a Document.
    PressLink(LinkId),
    /// The keyboard goes to that link.
    FocusLink(LinkId),
    /// The list of a DropDown, a Tree's row.
    Open,
    Close,
    /// Scrolls it into view.
    Show,
    /// The Menu a right click on it opens.
    OpenMenu,
}

/// What `page` shows in the frame `f`: each node after the one it is in, the
/// page itself first. Empty before the first layout.
///
/// `page_boxes`: the boxes the host shows another page in. Each is a node,
/// also one that says nothing by itself: the host puts that page's nodes in
/// it.
///
/// WARNING: allocates each name. Call it when a reader is on and the page was
/// laid out again, never once a frame.
pub fn read_page(page: &Page, rt: &Runtime, f: Frame<'_>, page_boxes: &[NodeId]) -> Vec<AccessNode> {
    let mut reader: Reader<'_> = Reader { page, rt, res: f.look(), rects: f.rects(), page_boxes, nodes: Vec::new(), task_names: Vec::new(), rows: Vec::new() };
    if !page.nodes.is_empty() && f.rects().len() == page.nodes.len() {
        reader.read(NodeId::new(0), None, false);
    }
    reader.nodes
}

struct Reader<'a> {
    page: &'a Page,
    rt: &'a Runtime,
    res: &'a Resolved,
    rects: &'a [RectEpx],
    page_boxes: &'a [NodeId],
    nodes: Vec<AccessNode>,
    /// The Checks of a Document's tasks read so far, each with its words.
    task_names: Vec<(NodeId, String)>,
    /// The rows of each list met so far, for the place of each.
    rows: Vec<(NodeId, Vec<RowAt>)>,
}

impl Reader<'_> {
    /// Reads `node` and what is in it. `is_said`: the control it is in says the
    /// words here as its own name.
    fn read(&mut self, node: NodeId, parent: Option<usize>, is_said: bool) {
        if self.res.gone(self.page, node) || self.res.hidden(self.page, node) {
            return;
        }
        let role: Option<AccessRole> = self.role_of(node).filter(|role| !(is_said && matches!(role, AccessRole::Text | AccessRole::Image)));
        let mut inside: Option<usize> = parent;
        let mut is_said: bool = is_said;
        if let Some(role) = role {
            let read: AccessNode = self.node_of(node, parent, role);
            // A Label with no words yet says nothing.
            if role != AccessRole::Text || !read.name.trim().is_empty() {
                let place: usize = self.nodes.len();
                inside = Some(place);
                self.nodes.push(read);
                match role {
                    AccessRole::Text => self.read_links(node, place),
                    AccessRole::Document => self.read_blocks(node, place),
                    _ => {}
                }
            }
            is_said |= says_what_is_in_it(role);
        }
        let res: &Resolved = self.res;
        let mut children: Vec<NodeId> = res.children(self.page, node).filter(|child| !self.task_names.iter().any(|(check, _)| check == child)).collect();
        self.put_rows_in_order(&mut children);
        for child in children {
            self.read(child, inside, is_said);
        }
    }

    /// Puts the rows of a list among `children` in the order they show.
    ///
    /// Needed because they come in the order their boxes were made: a row that
    /// came in later is the last box, wherever it shows.
    fn put_rows_in_order(&mut self, children: &mut [NodeId]) {
        let rows: Vec<usize> = (0..children.len()).filter(|at| self.page.nodes[children[*at]].kind.is_row()).collect();
        let mut placed: Vec<(Option<u32>, NodeId)> = rows.iter().map(|at| (self.place_of(children[*at]).map(|place| place.at), children[*at])).collect();
        placed.sort_by_key(|(place, _)| *place);
        for (at, (_, row)) in rows.into_iter().zip(placed) {
            children[at] = row;
        }
    }

    /// `None`: a box that says nothing by itself.
    fn role_of(&self, node: NodeId) -> Option<AccessRole> {
        if node == NodeId::new(0) {
            return Some(AccessRole::Page);
        }
        if let Some(behavior) = self.page.behaviors.iter().find(|behavior| behavior.root == node) {
            return Some(if behavior.payload == Payload::Bool { AccessRole::Switch } else { AccessRole::Slider });
        }
        let has_name = || self.own_name(node).is_some();
        let role: AccessRole = match self.page.nodes[node].kind {
            Kind::Button | Kind::WindowButton => AccessRole::Button,
            Kind::Check => AccessRole::Check,
            Kind::Toggle => AccessRole::Switch,
            Kind::Radio if self.page.nodes[node].is_drop_row => AccessRole::PickRow,
            Kind::Radio => AccessRole::Radio,
            Kind::DropDown => AccessRole::DropDown,
            Kind::Slider => AccessRole::Slider,
            Kind::Input => AccessRole::Field,
            Kind::Document if self.rt.is_editable(self.page, node) => AccessRole::Field,
            Kind::Document => AccessRole::Document,
            Kind::List if self.rt.select_mode(self.page, node) == "off" => AccessRole::List,
            Kind::List => AccessRole::PickList,
            Kind::ListItem if list_ancestor(self.page, node).is_some_and(|list| self.rt.select_mode(self.page, list) == "off") => AccessRole::Row,
            Kind::ListItem => AccessRole::PickRow,
            Kind::Tree => AccessRole::Tree,
            Kind::TreeItem => AccessRole::TreeRow,
            Kind::Tabs => AccessRole::TabStrip,
            Kind::Tab => AccessRole::Tab,
            Kind::Pane => AccessRole::Pane,
            Kind::Toolbar => AccessRole::Toolbar,
            Kind::Splitter => AccessRole::Splitter,
            Kind::Menu if self.page.drop_down_of_list(node).is_some() => AccessRole::PickList,
            Kind::Menu => AccessRole::Menu,
            Kind::MenuItem => AccessRole::MenuItem,
            // `accessibility_name=""` on its line: the words beside it say the
            // same, as the first letter of a name in front of that name.
            Kind::Label if self.res.prop_as_written(self.page, node, PropKey::AccessibilityName).is_some() && !has_name() => return None,
            Kind::Label => AccessRole::Text,
            Kind::Image | Kind::Rectangle | Kind::Circle | Kind::Arc | Kind::Gradient if has_name() => AccessRole::Image,
            Kind::Surface if has_name() || self.page.nodes[node].focusable => AccessRole::Drawing,
            // The Scroll of a DropDown's list is no box of the file.
            Kind::Scroll if self.page.nodes[self.page.declared_parent(node)].kind != Kind::Menu => AccessRole::Scroll,
            // What lays out, repeats or parts others, and a `Run`: its Label
            // has its words.
            _ if has_name() || self.page.nodes[node].focusable && self.page.nodes[node].kind != Kind::Run => AccessRole::Group,
            _ if self.page_boxes.contains(&node) => AccessRole::ChildPage,
            _ => return None,
        };
        Some(role)
    }

    fn node_of(&mut self, node: NodeId, parent: Option<usize>, role: AccessRole) -> AccessNode {
        let (page, rt): (&Page, &Runtime) = (self.page, self.rt);
        let has = |bit: u16| rt.has(node, bit);
        let value: AccessValue = self.value_of(node, role);
        let is_on: Option<bool> = match role {
            AccessRole::Switch if matches!(value, AccessValue::Words(_)) => None,
            AccessRole::Check | AccessRole::Radio => Some(has(SELECTED)),
            AccessRole::MenuItem if crate::menu::has_mark(page, node) => Some(has(SELECTED)),
            AccessRole::Switch => Some(match page.behaviors.iter().position(|behavior| behavior.root == node) {
                Some(at) => {
                    let behavior = live_behavior(page, self.res, at as u32);
                    b_value_of(rt, self.res, page, &behavior) >= (behavior.min + behavior.max) / 2.0
                }
                None => toggle_on(rt, self.res, page, node),
            }),
            AccessRole::Button if self.res.bool(page, node, PropKey::ToggleMode).unwrap_or(false) => Some(has(SELECTED)),
            _ => None,
        };
        let is_open: Option<bool> = match role {
            AccessRole::DropDown => Some(page.drop_down(node).is_some_and(|info| rt.menu_place().is_some_and(|(menu, _)| menu == info.list))),
            AccessRole::TreeRow if !has(LEAF) => Some(has(OPENED)),
            _ => None,
        };
        let (lines, caret): (Vec<AccessLine>, Option<AccessCaret>) = if role == AccessRole::Field { self.lines_of(node) } else { Default::default() };
        let keys: String = if role == AccessRole::MenuItem { crate::menu::keys_text(page, self.res, node).map(|keys| page.str(keys).to_string()).unwrap_or_default() } else { String::new() };
        AccessNode {
            id: AccessId(rt.lasting_id(page, node)),
            node,
            parent,
            role,
            name: self.name_of(node, role),
            value,
            rect: self.rects[node.index()],
            is_disabled: rt.disabled(page, node),
            takes_keys: rt.takes_keys(page, node),
            is_on,
            is_picked: matches!(role, AccessRole::PickRow | AccessRole::TreeRow | AccessRole::Tab).then(|| has(SELECTED)),
            is_open,
            takes_many: matches!(role, AccessRole::PickList | AccessRole::Tree) && page.nodes[node].kind.holds_rows() && rt.selects_many(page, node),
            level: (role == AccessRole::TreeRow).then(|| self.res.num(page, node, PropKey::Level).unwrap_or(0.0).max(0.0).round() as u16),
            place: self.place_of(node),
            keys,
            lines,
            caret,
            link: None,
        }
    }

    /// The words a file or code gives `node` by `key`, in the language that
    /// shows; `None` with none.
    fn words_by(&self, node: NodeId, key: PropKey) -> Option<String> {
        let words: String = match self.res.prop_as_written(self.page, node, key)? {
            Value::VText { text, key } => crate::locale::display(self.page, self.res.locale.as_deref(), text, key).to_string(),
            Value::VRich(rich) => self.page.rich(rich).text().to_string(),
            _ => return None,
        };
        (!words.trim().is_empty()).then_some(words)
    }

    /// Its `accessibility_name=`, or for an Image with none what its
    /// picture's file says it shows.
    ///
    /// An Image whose line writes `accessibility_name=""` has no name:
    /// an icon beside the words that say the same is not said twice.
    fn own_name(&self, node: NodeId) -> Option<String> {
        if self.res.prop_as_written(self.page, node, PropKey::AccessibilityName).is_some() || self.page.nodes[node].kind != Kind::Image {
            return self.words_by(node, PropKey::AccessibilityName);
        }
        let Value::VImage(picture) = self.res.prop_as_written(self.page, node, PropKey::Source)? else { return None };
        self.rt.picture_accessibility_name(picture).filter(|name| !name.trim().is_empty()).map(str::to_string)
    }

    /// Its name, by the order this file's head gives.
    fn name_of(&self, node: NodeId, role: AccessRole) -> String {
        if let Some(name) = self.own_name(node) {
            return name;
        }
        if let Some((_, words)) = self.task_names.iter().find(|(check, _)| *check == node) {
            return words.clone();
        }
        let own_text = || match role {
            // Theirs is what they hold.
            AccessRole::Field | AccessRole::Document | AccessRole::DropDown => None,
            _ => self.words_by(node, PropKey::Text),
        };
        let in_it = || {
            let of: NodeId = if role == AccessRole::Pane { self.tab_of(node)? } else { node };
            (says_what_is_in_it(role) || role == AccessRole::Pane).then(|| self.words_in(of, role)).filter(|words| !words.is_empty())
        };
        let after_it = || matches!(role, AccessRole::Switch | AccessRole::Check).then(|| self.words_after(node)).flatten();
        let before_it = || matches!(role, AccessRole::Slider | AccessRole::Switch | AccessRole::Check | AccessRole::DropDown | AccessRole::Field).then(|| self.words_before(node)).flatten();
        let placeholder = || (role == AccessRole::Field).then(|| self.words_by(node, PropKey::PlaceholderText)).flatten();
        let found: Option<String> = if self.is_behavior(node) {
            let stands_on: bool = self.word_it_stands_on(node).is_some();
            own_text().or_else(before_it).or_else(after_it).or_else(|| if stands_on { None } else { in_it() })
        } else {
            own_text().or_else(in_it).or_else(before_it).or_else(after_it)
        };
        found.or_else(placeholder).unwrap_or_default()
    }

    fn is_behavior(&self, node: NodeId) -> bool {
        self.page.behaviors.iter().any(|behavior| behavior.root == node)
    }

    /// The word a switch with a word on each side stands on: `On` of
    /// `On | Off`. `None` for any other box.
    fn word_it_stands_on(&self, node: NodeId) -> Option<String> {
        let at: usize = self.page.behaviors.iter().position(|behavior| behavior.root == node && behavior.payload == Payload::Bool)?;
        let mut words: Vec<String> = Vec::new();
        self.add_words_in(node, &mut words);
        let [left, right]: [String; 2] = words.try_into().ok()?;
        let behavior = live_behavior(self.page, self.res, at as u32);
        let is_on: bool = b_value_of(self.rt, self.res, self.page, &behavior) >= (behavior.min + behavior.max) / 2.0;
        // The words are read from the left, where the knob may stand for on.
        Some(if is_on != self.page.is_reversed(node) { right } else { left })
    }

    /// The words of the Labels in `node`, which is a `role`, and the names of
    /// its pictures: not those of a control in it, which says them itself.
    fn words_in(&self, node: NodeId, role: AccessRole) -> String {
        let mut words: Vec<String> = Vec::new();
        self.add_words_in(node, &mut words);
        // The number a slider's widget shows is its value.
        words.retain(|word| role != AccessRole::Slider || word.trim().parse::<f32>().is_err());
        words.join(", ")
    }

    fn add_words_in(&self, node: NodeId, words: &mut Vec<String>) {
        for child in self.res.children(self.page, node) {
            if self.res.gone(self.page, child) || self.res.hidden(self.page, child) {
                continue;
            }
            match self.role_of(child) {
                Some(AccessRole::Text) => words.extend(self.own_name(child).or_else(|| self.words_by(child, PropKey::Text))),
                Some(AccessRole::Image | AccessRole::Group) if self.own_name(child).is_some() => words.extend(self.own_name(child)),
                Some(role) if is_control(role) => {}
                _ => self.add_words_in(child, words),
            }
        }
    }

    /// The words right before `node` among the boxes of its Row or Column: a
    /// Label, or the first Label of a box of them, whose others say more about
    /// it. `None` when another control is nearer.
    fn words_before(&self, node: NodeId) -> Option<String> {
        let siblings: Vec<NodeId> = self.siblings(node);
        let before: &[NodeId] = &siblings[..siblings.iter().position(|sibling| *sibling == node)?];
        for (at, sibling) in before.iter().copied().enumerate().rev() {
            match self.role_of(sibling) {
                // Right after a switch: that one's.
                Some(AccessRole::Text) if at > 0 && self.is_named_after(before[at - 1]) => return None,
                Some(AccessRole::Text) => return self.words_by(sibling, PropKey::Text),
                Some(role) if is_control(role) => return None,
                _ if self.holds_control(sibling) => return None,
                _ => {
                    let mut words: Vec<String> = Vec::new();
                    self.add_words_in(sibling, &mut words);
                    if !words.is_empty() {
                        return Some(words.swap_remove(0));
                    }
                }
            }
        }
        None
    }

    /// The boxes that show in the box `node` is in, with it.
    fn siblings(&self, node: NodeId) -> Vec<NodeId> {
        let parent: NodeId = self.res.placed_parent(self.page, node);
        if parent == NO_NODE { Vec::new() } else { self.res.children(self.page, parent).filter(|child| !self.res.gone(self.page, *child) && !self.res.hidden(self.page, *child)).collect() }
    }

    /// The words of the Label right after the switch `node`.
    fn words_after(&self, node: NodeId) -> Option<String> {
        let siblings: Vec<NodeId> = self.siblings(node);
        let next: NodeId = *siblings.get(siblings.iter().position(|sibling| *sibling == node)? + 1)?;
        if self.role_of(next) == Some(AccessRole::Text) { self.words_by(next, PropKey::Text) } else { None }
    }

    /// Whether `node` is a switch that the Label right after it names: it has
    /// no words of its own, and none before it.
    fn is_named_after(&self, node: NodeId) -> bool {
        let Some(role @ (AccessRole::Switch | AccessRole::Check)) = self.role_of(node) else { return false };
        self.own_name(node).is_none() && self.words_by(node, PropKey::Text).is_none() && (self.is_behavior(node) || self.words_in(node, role).is_empty()) && self.words_before(node).is_none()
    }

    fn holds_control(&self, node: NodeId) -> bool {
        self.res.tree.subtree(node).skip(1).any(|inside| self.role_of(inside).is_some_and(is_control))
    }

    /// The tab of the Dock's pane `pane`.
    fn tab_of(&self, pane: NodeId) -> Option<NodeId> {
        self.page.children(pane).find(|child| self.page.nodes[*child].kind == Kind::Tab)
    }

    fn value_of(&self, node: NodeId, role: AccessRole) -> AccessValue {
        let (page, rt, res): (&Page, &Runtime, &Resolved) = (self.page, self.rt, self.res);
        match role {
            AccessRole::DropDown => self.words_by(node, PropKey::Text).map_or(AccessValue::Nothing, AccessValue::Words),
            AccessRole::Switch => self.word_it_stands_on(node).map_or(AccessValue::Nothing, AccessValue::Words),
            AccessRole::Slider => AccessValue::Number(match page.behaviors.iter().position(|behavior| behavior.root == node) {
                Some(at) => {
                    let behavior = live_behavior(page, res, at as u32);
                    AccessNumber { now: b_value_of(rt, res, page, &behavior), least: behavior.min, most: behavior.max, step: behavior.step }
                }
                None => AccessNumber { now: value_of(rt, res, page, node), least: res.num(page, node, PropKey::Min).unwrap_or(0.0), most: res.num(page, node, PropKey::Max).unwrap_or(100.0), step: res.num(page, node, PropKey::Step).filter(|step| *step > 0.0).unwrap_or(1.0) },
            }),
            AccessRole::Field if page.nodes[node].kind == Kind::Input => AccessValue::Text { text: input_text(page, rt, node).to_string(), placeholder: self.words_by(node, PropKey::PlaceholderText).unwrap_or_default(), is_multiline: crate::field::is_multiline(page, res, node), is_read_only: false },
            _ => AccessValue::Nothing,
        }
    }

    /// Where `node` is among the rows of its list, the items of its Menu or the
    /// Radios of its choice.
    fn place_of(&mut self, node: NodeId) -> Option<AccessPlace> {
        let place = |at: usize, of: usize| Some(AccessPlace { at: at as u32, of: of as u32 });
        let own = &self.page.nodes[node];
        if own.is_menu_line() {
            let menu: NodeId = self.rt.menu_place()?.0;
            let items: Vec<NodeId> = self.rt.shown_menu_items(self.page, menu);
            return place(items.iter().position(|item| *item == node)?, items.len());
        }
        if own.kind == Kind::Radio && own.choice != NO_CHOICE {
            let of: usize = self.page.node_ids().filter(|other| self.page.nodes[*other].kind == Kind::Radio && self.page.nodes[*other].choice == own.choice).count();
            return place(usize::from(own.choice_place), of);
        }
        if !own.kind.is_row() {
            return None;
        }
        let list: NodeId = list_ancestor(self.page, node)?;
        if !self.rows.iter().any(|(of, _)| *of == list) {
            self.rows.push((list, self.rt.rows_in_order(self.page, list)));
        }
        let rows: &[RowAt] = &self.rows.iter().find(|(of, _)| *of == list)?.1;
        let row: RowAt = self.rt.row_at(self.page, node);
        place(rows.iter().position(|other| *other == row)?, rows.len())
    }
}

/// Whether a control of this role is named by the words in it.
fn says_what_is_in_it(role: AccessRole) -> bool {
    matches!(role, AccessRole::Slider | AccessRole::Button | AccessRole::Check | AccessRole::Switch | AccessRole::Radio | AccessRole::PickRow | AccessRole::Row | AccessRole::TreeRow | AccessRole::Tab | AccessRole::MenuItem)
}

/// Whether a person does something with a node of this role.
fn is_control(role: AccessRole) -> bool {
    says_what_is_in_it(role) || matches!(role, AccessRole::Link | AccessRole::Field | AccessRole::DropDown | AccessRole::Splitter | AccessRole::Drawing | AccessRole::Document | AccessRole::ChildPage)
}

/// `nodes` as text, a line each, what is in another under it:
/// `Slider "Volume" 40 (0 to 100)`.
///
/// Needed so a test, or an AI agent, reads what a screen reader is told.
pub fn outline(nodes: &[AccessNode]) -> String {
    let mut out: String = String::new();
    let mut depths: Vec<usize> = Vec::with_capacity(nodes.len());
    for node in nodes {
        let depth: usize = node.parent.map_or(0, |parent| depths[parent] + 1);
        depths.push(depth);
        let _ = write!(out, "{:indent$}{:?}", "", node.role, indent = depth * 2);
        if !node.name.is_empty() {
            let _ = write!(out, " {:?}", node.name);
        }
        let _ = match &node.value {
            AccessValue::Nothing => Ok(()),
            AccessValue::Words(words) if node.role == AccessRole::Link => write!(out, " to {words}"),
            AccessValue::Words(words) => write!(out, " {words:?}"),
            AccessValue::Number(number) => write!(out, " {} ({} to {})", number.now, number.least, number.most),
            AccessValue::Text { text, .. } => write!(out, " {text:?}"),
        };
        for (is, on, off) in [(node.is_on, " on", " off"), (node.is_picked, " picked", ""), (node.is_open, " open", " closed"), (Some(node.is_disabled), " disabled", ""), (Some(node.takes_many), " takes many", "")] {
            out.push_str(match is {
                Some(true) => on,
                Some(false) => off,
                None => "",
            });
        }
        if let Some(level) = node.level {
            let _ = write!(out, " level {level}");
        }
        if let Some(place) = node.place {
            let _ = write!(out, " {} of {}", place.at + 1, place.of);
        }
        if !node.keys.is_empty() {
            let _ = write!(out, " {}", node.keys);
        }
        if let Some(AccessCaret { anchor, head }) = node.caret {
            let _ = write!(out, " caret {}:{}", node.lines[head.line].number + 1, head.byte + 1);
            if anchor != head {
                let _ = write!(out, " from {}:{}", node.lines[anchor.line].number + 1, anchor.byte + 1);
            }
        }
        out.push('\n');
    }
    out
}
