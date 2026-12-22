//! What a `Menu`'s lines become: the checks of what it holds, the Column its
//! items stack in, and for a Menu of a `repeat`'s rows one Menu at the page's
//! root in place of one a row (`crate::menu`).

use super::{Compiler, TmpNode, Unheard, WhenTmp, kind_name, root_and_host};
use crate::ast::{AstItem, AstNode, AstProp};
use crate::menu::{MenuInfo, MenuKeys};
use crate::page::{BindSite, Kind, NO_KEY, NO_NODE, NodeId, Prop, PropKey, RepeatInfo, State, Value, Visibility};

/// The flag on a Menu whose lines are read (`Compiler::menu_lines`). No flag
/// a file writes has a `#`.
const READ: &str = "#read";

/// How much of an item shows that its Menu hides, in a Menu that stands open
/// (`Compiler::stand_open`).
const HIDDEN_ITEM_OPACITY: f32 = 0.6;

/// Whether a Menu's lines are read already.
pub(super) fn is_read(n: &AstNode) -> bool {
    n.flags.iter().any(|flag| flag == READ)
}

/// `n`, a Menu the build made, with its lines read.
pub(super) fn as_read(mut n: AstNode) -> AstNode {
    n.flags.push(READ.to_string());
    n
}

/// The place in `Page::menus` the build wrote on a node, if it opens a Menu
/// or is one.
fn place_on(props: &[Prop]) -> Option<usize> {
    props.iter().find_map(|prop| if let (PropKey::MenuOf, Value::VNum(place)) = (prop.key, prop.value) { Some(place as usize) } else { None })
}

impl Compiler<'_> {
    /// Whether the line `n` is a Menu, or places a widget whose body is one.
    pub(super) fn is_menu_line(&self, n: &AstNode) -> bool {
        self.is_line_of(n, Kind::Menu)
    }

    fn is_line_of(&self, n: &AstNode, kind: Kind) -> bool {
        match self.widgets.get(&n.type_word) {
            Some(def) => root_and_host(&self.widgets, def).0 == Some(kind),
            None => Kind::from_word(&n.type_word) == Some(kind),
        }
    }

    /// Reads the Menu `n`: checks what it holds, and puts its items in a
    /// Column, which lays them out.
    ///
    /// Returns the lines to build in its place.
    pub(super) fn menu_lines(&mut self, n: &AstNode) -> AstNode {
        let mut out: AstNode = as_read(n.clone());
        let mut own: Vec<AstItem> = Vec::new();
        let mut items: Vec<AstItem> = Vec::new();
        let mut has_pick: bool = false;
        for item in std::mem::take(&mut out.children) {
            match &item {
                AstItem::Node(child) if !matches!(child.type_word.as_str(), "when" | "transition" | "theme") => {
                    let is_pick: bool = child.type_word == "repeat" || self.is_line_of(child, Kind::MenuItem);
                    has_pick |= is_pick;
                    if is_pick || matches!(child.type_word.as_str(), "Divider" | "Label") {
                        items.push(item);
                    } else {
                        self.error_in(child.origin, "G7031", child.line, format!("`{}` in a Menu — a Menu holds `MenuItem`s, a `repeat` of `MenuItem`s, `Divider`s between them, and `Label`s as headings", child.type_word));
                        has_pick = true;
                    }
                }
                _ => own.push(item),
            }
        }
        if !has_pick {
            self.error_in(n.origin, "G7031", n.line, "a Menu with nothing to pick — write its items in it: `MenuItem text=\"Rename\", keys=F2, on:activate=RenameFile`");
        }
        let (spacing, kept): (Vec<AstProp>, Vec<AstProp>) = std::mem::take(&mut out.props).into_iter().partition(|prop| prop.key == "spacing");
        out.props = kept;
        own.push(AstItem::Node(AstNode { type_word: "Column".to_string(), props: spacing, children: items, line: n.line, origin: n.origin, ..AstNode::default() }));
        out.children = own;
        out
    }

    /// Builds the Menu `n`, `lines` its lines read.
    ///
    /// Needed apart from any other node, for a Menu in a `repeat`'s row: it is
    /// made once for all the rows, so its names are the names of the level the
    /// `repeat` is on, and it may hold a `repeat` of its own.
    pub(super) fn menu_node(&mut self, lines: &AstNode, parent_kind: Option<Kind>, instance: Option<&AstNode>) -> TmpNode {
        let of_row: Vec<String> = match self.row_level {
            Some(level) => self.prefix.split_off(level),
            None => Vec::new(),
        };
        let outer_level: Option<usize> = self.row_level.take();
        self.menu_depth += 1;
        let made: TmpNode = self.node_inner(lines, parent_kind, instance);
        self.menu_depth -= 1;
        self.row_level = outer_level;
        self.prefix.extend(of_row);
        made
    }

    /// What gogo itself says about the Menu or the MenuItem `tmp`: a Menu
    /// is over the page and shows when it is opened; a MenuItem with no room
    /// of its own written has some around its words, and is lit while it is
    /// the one Enter takes.
    ///
    /// `words`: the words of its line and of its styles.
    pub(super) fn menu_looks(&mut self, tmp: &mut TmpNode, padding_written: [bool; 4], words: &[AstProp]) {
        let (defaults, line): ([crate::units::Epx; 4], u32) = match tmp.node.kind {
            Kind::Menu => (crate::menu::MENU_PADDING, tmp.node.line),
            _ => (crate::menu::MENU_ITEM_PADDING, tmp.node.line),
        };
        for side in 0..4 {
            if !padding_written[side] {
                tmp.node.placement.padding[side] = defaults[side];
            }
        }
        if tmp.node.kind == Kind::Menu {
            tmp.node.placement.halign = crate::page::Align::Start;
            tmp.node.placement.valign = crate::page::Align::Start;
            tmp.props.insert(0, Prop { key: PropKey::Overlay, value: Value::VBool(true) });
            tmp.props.push(Prop { key: PropKey::Visibility, value: Value::VWord(Visibility::Gone as u8) });
            return;
        }
        tmp.whens.insert(0, self.lit_row_look(line));
        if self.menu_depth == 0 {
            self.error("G7031", line, "a `MenuItem` is a line of a `Menu` — write it in one: `Menu { MenuItem text=\"Rename\", on:activate=RenameFile }`; anywhere else, a `Button` is what is pressed");
        }
        if !tmp.children.is_empty() {
            self.error("G7031", line, "a `MenuItem` holds nothing: its words are its `text=`, its keys its `keys=`");
        }
        self.check_what_it_does(tmp, words);
    }

    /// Refuses the MenuItem `item` when it does nothing (G7031): its line,
    /// `words`, says no `on:activate=`, or it raises a signal of its widget
    /// that the line which places the widget leaves out. That line is then the
    /// one at fault, and not the item's.
    ///
    /// Needed here, while the item's own words are at hand: of a signal nobody
    /// hears the page keeps nothing.
    fn check_what_it_does(&mut self, item: &TmpNode, words: &[AstProp]) {
        if !words.iter().any(|word| word.key == "on:activate") {
            self.error("G7031", item.node.line, "a `MenuItem` with no `on:activate=` does nothing when it is picked — name its handler: `on:activate=RenameFile`");
            return;
        }
        let Some(Unheard { widget, signal, line, origin, is_on_page }) = self.unheard.take() else { return };
        if is_on_page && self.options.shows_widgets {
            return;
        }
        let what: String = match words.iter().rev().find(|word| word.key == "text").and_then(|word| word.value.as_str()) {
            Some(text) => format!("its \"{text}\""),
            None => "one of its items".to_string(),
        };
        let fix: String = if is_on_page { format!("name its handler: `on:{signal}={}`", crate::emit::pascal_case(&signal)) } else { format!("raise a signal there: `on:{signal}=emit({signal})`") };
        self.error_in(origin, "G7031", line, format!("`{widget}` here has no `on:{signal}=`, so {what} would do nothing when it is picked — {fix}"));
    }

    /// Makes `menu`, a Menu of a page that shows a file's widgets
    /// (`CompileOptions::shows_widgets`), a box in its place, as it looks once
    /// it is opened: the item under the mouse is lit, and what the file hides
    /// shows faded.
    fn stand_open(&mut self, menu: &mut TmpNode) {
        menu.props.retain(|prop| !matches!(prop.key, PropKey::Overlay | PropKey::Visibility));
        let mut lines: Vec<&mut TmpNode> = menu.children.iter_mut().collect();
        while let Some(line) = lines.pop() {
            let hidden: Option<&mut Prop> = line.props.iter_mut().rev().find(|prop| prop.key == PropKey::Visibility).filter(|prop| matches!(prop.value, Value::VWord(word) if word != Visibility::Visible as u8));
            if let Some(hidden) = hidden {
                hidden.value = Value::VWord(Visibility::Visible as u8);
                let own: f32 = line.props.iter().rev().find_map(|prop| if let (PropKey::Opacity, Value::VNum(opacity)) = (prop.key, prop.value) { Some(opacity) } else { None }).unwrap_or(1.0);
                line.props.push(Prop { key: PropKey::Opacity, value: Value::VNum(own * HIDDEN_ITEM_OPACITY) });
            }
            // An open Menu gives the item under the mouse the focus.
            if line.node.kind == Kind::MenuItem {
                let lit: Vec<WhenTmp> = line.whens.iter().filter(|when| when.state == State::Focused).map(|when| WhenTmp { state: State::Hovered, props: when.props.clone(), descendants: when.descendants.clone(), ..*when }).collect();
                line.whens.extend(lit);
            }
            lines.extend(line.children.iter_mut());
        }
    }

    /// `keys=F2` on a MenuItem, or `keys="Ctrl+Shift+N"`: the keys that do
    /// what it does, kept as the text the menu shows.
    #[cold]
    #[inline(never)]
    pub(super) fn keys_prop(&mut self, p: &AstProp) -> Option<Prop> {
        let written: Option<&str> = p.value.as_ident().or(p.value.as_str());
        if self.in_when > 0 {
            self.error_in(p.origin, "G7032", p.line, "`keys=` is written on the MenuItem's own line — a `when` cannot change which keys press it");
            return None;
        }
        let refused: String = match written.map(MenuKeys::read) {
            Some(Ok(_)) => {
                let text: crate::page::StrId = self.intern(written.unwrap_or_default());
                return Some(Prop { key: PropKey::Keys, value: Value::VText { text, key: NO_KEY } });
            }
            Some(Err(why)) => why,
            None => "`keys=` takes the keys as a person reads them: `keys=F2`, `keys=Delete`, `keys=\"Ctrl+Shift+N\"`".to_string(),
        };
        self.error_in(p.origin, "G7032", p.line, refused);
        None
    }

    /// Numbers the Menus under `node` in the order of the file, on each Menu
    /// and on the node it is written in (`PropKey::MenuOf`), and takes each
    /// Menu of a `repeat`'s row out of the row.
    ///
    /// Needed before any node has its place: a row is a copy of its template,
    /// and a menu in it would be made once a row.
    ///
    /// `is_in_row`: `node` is in a `repeat`'s row. Returns the Menus taken
    /// out of the rows under `node`.
    pub(super) fn number_menus(&mut self, node: &mut TmpNode, is_in_row: bool) -> Vec<TmpNode> {
        let mut taken: Vec<TmpNode> = Vec::new();
        let mut kept: Vec<TmpNode> = Vec::with_capacity(node.children.len());
        for mut child in std::mem::take(&mut node.children) {
            // The list of a DropDown is its own, one in each row.
            if child.is_drop_list(&self.page) {
                kept.push(child);
                continue;
            }
            if child.node.kind != Kind::Menu {
                let is_row: bool = is_in_row || (node.node.kind == Kind::Repeat && child.node.kind != Kind::Empty);
                taken.extend(self.number_menus(&mut child, is_row));
                kept.push(child);
                continue;
            }
            // One a tool shows by itself: a line of the page made for it places
            // it, and not a widget's.
            if self.options.shows_widgets && node.origin == 0 {
                self.stand_open(&mut child);
                kept.push(child);
                continue;
            }
            if place_on(&node.props).is_some() {
                let outer: u16 = std::mem::replace(&mut self.origin, child.origin);
                self.error("G7031", child.node.line, format!("a second `Menu` in one {} — a right click there opens one; write its items in it, or put the Menu in the box it is about", kind_name(node.node.kind)));
                self.origin = outer;
            }
            let place: Prop = Prop { key: PropKey::MenuOf, value: Value::VNum(self.page.menus.len() as f32) };
            self.page.menus.push(MenuInfo { menu: NO_NODE, host: NO_NODE, repeat: NO_NODE, sites: (0, 0) });
            node.props.push(place);
            child.props.push(place);
            // A `repeat` of its own items is in no row of the page's.
            let of_items: Vec<TmpNode> = self.number_menus(&mut child, false);
            debug_assert!(of_items.is_empty(), "a MenuItem holds nothing");
            if is_in_row { taken.push(child) } else { kept.push(child) }
        }
        node.children = kept;
        taken
    }

    /// Fills `Page::menus` once every node has its id: each Menu, the node it
    /// is written in, and for one of a `repeat`'s rows the `repeat` and the
    /// places its items read the row's item at.
    pub(super) fn list_menus(&mut self) {
        if self.page.menus.is_empty() && !self.options.shows_widgets {
            return;
        }
        for node in self.page.node_ids().collect::<Vec<NodeId>>() {
            let Some(place) = place_on(self.page.node_props(node)) else { continue };
            let info: &mut MenuInfo = &mut self.page.menus[place];
            if self.page.nodes[node].kind == Kind::Menu { info.menu = node } else { info.host = node }
        }
        for place in 0..self.page.menus.len() {
            let MenuInfo { menu, host, .. } = self.page.menus[place];
            let row: Option<RepeatInfo> = self.page.node_and_around(host).find_map(|at| self.page.repeats.iter().find(|repeat| repeat.template == at).copied());
            let Some(repeat) = row else { continue };
            // Which of the row's bodies it is written in.
            let types = &self.page.row_types[repeat.types.0 as usize..(repeat.types.0 + repeat.types.1) as usize];
            let of_type: u32 = types.iter().position(|body| self.page.is_under(host, repeat.template.offset(body.body))).map_or(BindSite::ROW, |at| at as u32);
            let first: u32 = self.page.bind_sites.len() as u32;
            for node in std::iter::once(menu).chain(self.page.descendants(menu)).collect::<Vec<NodeId>>() {
                // An item of a `repeat` of its own reads that one's item.
                if self.page.repeats.iter().any(|own| self.page.is_under(node, own.template)) {
                    continue;
                }
                let (props, count): (u32, u32) = self.page.nodes[node].props;
                for at in 0..count {
                    if let Value::VItem(field) = self.page.props[(props + at) as usize].value {
                        self.page.bind_sites.push(BindSite { node_off: node.index() as u32 - menu.index() as u32, prop_off: at, field, of_type });
                    }
                }
            }
            let count: u32 = self.page.bind_sites.len() as u32 - first;
            let info: &mut MenuInfo = &mut self.page.menus[place];
            (info.repeat, info.sites) = (repeat.node, (first, count));
        }
        self.check_menu_items();
    }

    /// Refuses a MenuItem that shows nothing (G7031), and two in one Menu with
    /// the same keys, or one with the keys of a copy where there is no text to
    /// copy from (G7032).
    fn check_menu_items(&mut self) {
        let menus: Vec<NodeId> = self.page.node_ids().filter(|node| self.page.nodes[*node].kind == Kind::Menu).collect();
        for menu in menus {
            let mut taken: Vec<(MenuKeys, u32)> = Vec::new();
            let is_of_text: bool = matches!(self.page.nodes[self.page.written_in(menu)].kind, Kind::Document | Kind::Input);
            for item in self.page.menu_items(menu).collect::<Vec<NodeId>>() {
                let line: u32 = self.page.nodes[item].line;
                if self.page.prop(item, PropKey::Text).is_none() {
                    self.error_at(item.index(), "G7031", line, "a `MenuItem` with no words — say what it does: `MenuItem text=\"Rename\", on:activate=RenameFile`");
                }
                let Some(keys) = MenuKeys::of(&self.page, item) else { continue };
                if keys.are_the_clipboards() && !is_of_text {
                    self.error_at(item.index(), "G7032", line, "`Ctrl+C`, `Ctrl+X` and `Ctrl+V` copy, cut and paste the words that are picked, everywhere: only the Menu of a `Document` or an `Input` shows them — take other keys (`Ctrl+Shift+C`)");
                }
                if let Some((_, other)) = taken.iter().find(|(other, _)| *other == keys) {
                    self.error_at(item.index(), "G7032", line, format!("`keys=` is the one of line {other} — two items of one Menu cannot hear the same keys"));
                }
                taken.push((keys, line));
            }
        }
    }
}
