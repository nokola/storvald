//! A page whose `.gogo` file gained, lost or moved nodes while the page
//! runs (hot reload, `crate::reload`).
//!
//! **A node keeps its number for as long as the page lives.** The program's
//! code names nodes by numbers written when it was built (`NAMES`), and the
//! runtime keeps what the person and the code did by them: the scroll of a
//! list, a text code wrote, the row under a finger. So the saved file is
//! compiled, and each of its nodes gets the number the same node has on the
//! page now; one the page never had gets a number after all others, and one
//! that is gone leaves its number unused.
//!
//! It holds because a page walks its nodes by their links, never by a range
//! of numbers, with two exceptions. The direct children of a node lie side
//! by side: such a page lists them instead (`Reshaped::children`). And the
//! template of a repeat is one run of numbers, which a row copies whole: a
//! template keeps its run, so one that holds other nodes than before is
//! refused.
//!
//! The same node: by its name; one with no name of its own by its place
//! among the children of its parent, of the same kind.

use std::collections::HashMap;

use crate::page::{AnimTrack, AutoDriver, Behavior, Kind, NO_CHOICE, NO_NODE, Node, NodeId, Page, SubtreeEnd, Transition, ValueFollow, When};
use crate::reload::ShapeChange;

/// What a page keeps when its nodes are not numbered in the file's order.
#[derive(Clone, Debug, Default)]
pub(crate) struct Reshaped {
    /// The children of every node, one run a node: `Node::children` is a
    /// place in here.
    pub(crate) children: Vec<NodeId>,
    /// Every node in the file's order (`Page::node_in_order`): the file's,
    /// then the other numbers there were when the file was read, a row's or a
    /// free one, as they rise. A row made since comes after them, at the
    /// place its number says.
    pub(crate) order: Vec<NodeId>,
    /// The place of each number in `order`.
    pub(crate) places: Vec<u32>,
    /// The nodes with a name that the file had once and has no more.
    ///
    /// Needed so a node that comes back, when the person undoes an edit,
    /// takes the number the program's code knows it by.
    gone: Vec<Gone>,
    /// Where the next copy of a template lands; `None` = after the last node
    /// (`Page::land_next_row_at`).
    pub(crate) next_row: Option<NodeId>,
}

#[derive(Clone, Debug)]
struct Gone {
    node: NodeId,
    kind: Kind,
    name: String,
}

impl Reshaped {
    /// Lists the children of a copy that lies `delta` ids after its
    /// template. Returns the copy's `Node::children`.
    pub(crate) fn copy_children(&mut self, (first, count): (u32, u32), delta: u32) -> (u32, u32) {
        let at: u32 = self.children.len() as u32;
        self.children.extend_from_within(first as usize..(first + count) as usize);
        for child in &mut self.children[at as usize..] {
            *child = child.offset(delta);
        }
        (at, count)
    }
}

impl Page {
    /// The nodes the file declares, the root first, a parent before what it
    /// holds: no row, and no hidden Check of `task_templates`.
    fn declared_nodes(&self) -> impl Iterator<Item = NodeId> + '_ {
        std::iter::once(ROOT).chain(self.descendants(ROOT))
    }

    /// For each node, whether it is in a template: of a repeat, or a hidden
    /// Check a text's tasks are copied from.
    fn nodes_in_templates(&self) -> Vec<bool> {
        let mut is_in: Vec<bool> = vec![false; self.nodes.len()];
        for template in self.repeats.iter().map(|repeat| repeat.template).chain(self.task_templates.iter().copied()) {
            for node in self.template_nodes(template) {
                is_in[node.index()] = true;
            }
        }
        is_in
    }

    /// The nodes of the template rooted at `template`, in the order a row
    /// copies them.
    fn template_nodes(&self, template: NodeId) -> impl ExactSizeIterator<Item = NodeId> + Clone + use<> {
        NodeId::range(template, NodeId::from_index(self.nodes[template].subtree_end.index()))
    }
}

const ROOT: NodeId = NodeId::new(0);

/// Whether the file gave the node this name, so it names the same node after
/// any edit. A name with a `#` counts instances with no name, from the top of
/// the file: another one takes it when a line is added above.
fn is_own_name(name: &str) -> bool {
    !name.is_empty() && !name.contains('#')
}

/// `name` with the numbers of unnamed instances left out: `#3/track` and
/// `#4/track` are the same part of two of them.
fn without_counts(name: &str) -> String {
    name.split('/').map(|part| if part.starts_with('#') { "#" } else { part }).collect::<Vec<&str>>().join("/")
}

/// Whether code holds more of a node of this kind than its number: its rows,
/// its pick, its value, its text, what is drawn in it. Gone, a call for one
/// would fail or answer nonsense.
fn is_held_by_code(kind: Kind) -> bool {
    match kind {
        Kind::View | Kind::Panel | Kind::Column | Kind::Row | Kind::Flow | Kind::Layers | Kind::Scroll | Kind::Grid | Kind::Tiles | Kind::Label | Kind::Button | Kind::Image | Kind::Rectangle | Kind::Circle | Kind::Arc | Kind::Gradient => false,
        Kind::Gap | Kind::GridRow | Kind::Skip | Kind::Slot | Kind::Seat | Kind::Empty | Kind::Popup | Kind::Run | Kind::Toolbar | Kind::Divider | Kind::Menu | Kind::MenuItem | Kind::Splitter => false,
        Kind::Slider | Kind::Input | Kind::Check | Kind::Toggle | Kind::Radio | Kind::Choice | Kind::List | Kind::ListItem | Kind::Repeat | Kind::Custom | Kind::Surface | Kind::AdBanner | Kind::ChildPage => true,
        Kind::Document | Kind::Tabs | Kind::Tab | Kind::Tree | Kind::TreeItem | Kind::Dock | Kind::Pane | Kind::DropDown => true,
    }
}

/// Whether the program finds nodes of this kind by looking for them, named or
/// not: it draws in them, sets a page into them, or makes their rows.
fn is_held_with_no_name(kind: Kind) -> bool {
    matches!(kind, Kind::Repeat | Kind::Surface | Kind::AdBanner | Kind::ChildPage | Kind::Dock | Kind::Pane)
}

/// `fresh`, a new compile of the file `old` shows, with the numbers `old`
/// has: see the module's words. Free places wait in it for the rows of `old`
/// (`Runtime::carried_to` makes them again).
///
/// Returns `Err` naming the first change the program's code would not hold
/// for.
pub(crate) fn numbered_as(old: &Page, mut fresh: Page) -> Result<Page, ShapeChange> {
    // A file of styles and widgets compiles, and shows nothing.
    if old.nodes.is_empty() || fresh.nodes.is_empty() {
        return Err(ShapeChange::Count { old: old.nodes.len(), new: fresh.nodes.len() });
    }
    // Its hidden Checks become nodes like any other: a list of them kept
    // aside would hold numbers of its own.
    fresh.attach_task_tail();
    let mut same: SameNodes<'_> = SameNodes::new(old, &fresh);
    same.match_names()?;
    same.match_places();
    same.match_templates()?;
    same.check()?;
    let numbers: Vec<NodeId> = same.numbers();
    same.check_menus(&numbers)?;
    let gone: Vec<Gone> = same.gone(&numbers);
    let count: usize = numbers.iter().map(|node| node.index() + 1).max().unwrap_or(0).max(old.nodes.len());
    let shown: Page = renumbered(fresh, &numbers, count, gone);
    same_docks(old, &shown)?;
    crate::reload::same_backdrop(old, &shown)?;
    Ok(shown)
}

/// Which node of the page is which node of the saved file.
struct SameNodes<'a> {
    old: &'a Page,
    fresh: &'a Page,
    /// For each node of the file, the node of the page; `NO_NODE` for one it
    /// does not have.
    old_of: Vec<NodeId>,
    /// For each node of the page, the node of the file.
    fresh_of: Vec<NodeId>,
    is_in_old_template: Vec<bool>,
    is_in_fresh_template: Vec<bool>,
}

impl<'a> SameNodes<'a> {
    fn new(old: &'a Page, fresh: &'a Page) -> SameNodes<'a> {
        SameNodes { old, fresh, old_of: vec![NO_NODE; fresh.nodes.len()], fresh_of: vec![NO_NODE; old.nodes.len()], is_in_old_template: old.nodes_in_templates(), is_in_fresh_template: fresh.nodes_in_templates() }
    }

    fn pair(&mut self, old: NodeId, fresh: NodeId) {
        self.old_of[fresh] = old;
        self.fresh_of[old] = fresh;
    }

    /// Two nodes by one name are one node. The root is the root, whatever its
    /// name.
    fn match_names(&mut self) -> Result<(), ShapeChange> {
        let (old, fresh): (&Page, &Page) = (self.old, self.fresh);
        self.compare_pair(ROOT, ROOT)?;
        self.pair(ROOT, ROOT);
        let mut by_name: HashMap<&str, NodeId> = HashMap::new();
        for node in old.declared_nodes().skip(1).filter(|node| !self.is_in_old_template[node.index()]) {
            let name: &str = old.str(old.nodes[node].name);
            if is_own_name(name) {
                by_name.entry(name).or_insert(node);
            }
        }
        for node in fresh.declared_nodes().skip(1) {
            if self.is_in_fresh_template[node.index()] {
                continue;
            }
            // Taken out of the table: a second node by the name is another.
            if let Some(was) = by_name.remove(fresh.str(fresh.nodes[node].name)) {
                self.compare_pair(was, node)?;
                self.pair(was, node);
            }
        }
        Ok(())
    }

    /// The nodes with no name of their own: the first one left of the same
    /// kind, among the children of the same parent. In the file's order, a
    /// parent before what it holds.
    fn match_places(&mut self) {
        let (old, fresh): (&Page, &Page) = (self.old, self.fresh);
        for parent in fresh.declared_nodes() {
            let was: NodeId = self.old_of[parent];
            if was == NO_NODE || self.is_in_fresh_template[parent.index()] {
                continue;
            }
            for child in fresh.children(parent) {
                if self.old_of[child] != NO_NODE || self.is_in_fresh_template[child.index()] || is_own_name(fresh.str(fresh.nodes[child].name)) {
                    continue;
                }
                let found: Option<NodeId> = old.children(was).find(|had| self.fresh_of[*had] == NO_NODE && !self.is_in_old_template[had.index()] && !is_own_name(old.str(old.nodes[*had].name)) && is_alike(old, *had, fresh, child));
                if let Some(had) = found {
                    self.pair(had, child);
                }
            }
        }
    }

    /// The template of a repeat is the same as a whole, or refused: each row
    /// is a copy of it, and the program's code finds a row's parts by their
    /// place in it (`RepeatNames::at`).
    fn match_templates(&mut self) -> Result<(), ShapeChange> {
        let (old, fresh): (&Page, &Page) = (self.old, self.fresh);
        for repeat in &fresh.repeats {
            let was: NodeId = self.old_of[repeat.node];
            let Some(had) = old.repeats.iter().find(|had| had.node == was) else { continue };
            let (from, to) = (old.template_nodes(had.template), fresh.template_nodes(repeat.template));
            if from.len() != to.len() || from.clone().zip(to.clone()).any(|(a, b)| !is_alike(old, a, fresh, b)) {
                return Err(ShapeChange::Row { repeat: fresh.str(fresh.nodes[repeat.node].name).to_string() });
            }
            for (a, b) in from.zip(to) {
                self.compare_pair(a, b)?;
                self.pair(a, b);
            }
        }
        Ok(())
    }

    /// Whether `fresh`'s node may take the place of `old`'s in the program's
    /// code.
    fn compare_pair(&self, old_node: NodeId, node: NodeId) -> Result<(), ShapeChange> {
        let (old, fresh): (&Page, &Page) = (self.old, self.fresh);
        let (was, is): (&Node, &Node) = (&old.nodes[old_node], &fresh.nodes[node]);
        let (old_name, name): (&str, &str) = (old.str(was.name), fresh.str(is.name));
        // A Column that turns into a Row is the same node: code knows it by
        // its number alone.
        let is_kind_kept: bool = was.kind == is.kind || !(is_held_by_code(was.kind) || is_held_by_code(is.kind));
        if !is_kind_kept || without_counts(old_name) != without_counts(name) {
            return Err(ShapeChange::Node { index: old_node.index(), old_kind: was.kind, old_name: old_name.to_string(), new_kind: is.kind, new_name: name.to_string() });
        }
        if old.str(was.widget) != fresh.str(is.widget) {
            return Err(ShapeChange::Widget { name: name.to_string(), old: old.str(was.widget).to_string(), new: fresh.str(is.widget).to_string() });
        }
        match is.kind {
            Kind::Radio => {
                let path_of = |page: &Page, node: &Node| -> Option<String> { page.choices.get(usize::from(node.choice)).map(|choice| page.str(choice.path).to_string()) };
                if was.choice_place != is.choice_place || path_of(old, was) != path_of(fresh, is) {
                    return Err(ShapeChange::Choice { radio: name.to_string() });
                }
            }
            Kind::Tab if was.choice_place != is.choice_place => return Err(self.other_tabs(node)),
            Kind::Surface => crate::reload::same_surface(old, old_node, fresh, node)?,
            _ => {}
        }
        crate::reload::same_signals(old, old_node, fresh, node)
    }

    /// Whether the program's code still holds for the nodes that are gone and
    /// for the new ones.
    fn check(&self) -> Result<(), ShapeChange> {
        let (old, fresh): (&Page, &Page) = (self.old, self.fresh);
        for node in old.declared_nodes().filter(|node| self.fresh_of[*node] == NO_NODE) {
            let was: &Node = &old.nodes[node];
            if is_held_with_no_name(was.kind) || (is_held_by_code(was.kind) && is_own_name(old.str(was.name))) {
                return Err(ShapeChange::Gone { kind: was.kind, name: old.str(was.name).to_string() });
            }
        }
        for node in fresh.declared_nodes().filter(|node| self.old_of[*node] == NO_NODE) {
            let is: &Node = &fresh.nodes[node];
            let name = || fresh.str(is.name).to_string();
            match is.kind {
                // A pick is told as its place in an enum the build wrote: it
                // has no word for one more.
                Kind::Radio if is.choice != NO_CHOICE && fresh.declared_nodes().any(|other| self.old_of[other] != NO_NODE && fresh.nodes[other].kind == Kind::Radio && fresh.nodes[other].choice == is.choice) => return Err(ShapeChange::Choice { radio: name() }),
                Kind::Tab if self.old_of[self.tabs_of(node)] != NO_NODE => return Err(self.other_tabs(node)),
                Kind::Surface if fresh.is_depth_surface(node) && !old.has_depth_surface() => return Err(ShapeChange::Depth { name: name() }),
                _ => {}
            }
        }
        Ok(())
    }

    /// The Tabs or Dock the Tab `tab` of the file is written in; the root
    /// when it is in none, which no file that compiles has.
    fn tabs_of(&self, tab: NodeId) -> NodeId {
        self.fresh.node_and_around(tab).find(|at| matches!(self.fresh.nodes[*at].kind, Kind::Tabs | Kind::Dock)).unwrap_or(ROOT)
    }

    /// The tabs `tab` of the file is among are not the ones the program's code
    /// knows.
    fn other_tabs(&self, tab: NodeId) -> ShapeChange {
        let fresh: &Page = self.fresh;
        let name_of = |node: NodeId| -> String { fresh.str(fresh.nodes[node].name).to_string() };
        let tabs: NodeId = self.tabs_of(tab);
        // The build makes a Dock's tabs: the file has their Panes.
        if fresh.nodes[tabs].kind == Kind::Dock { ShapeChange::Dock { name: name_of(tabs) } } else { ShapeChange::Tab { tab: name_of(tab) } }
    }

    /// The number each node of the file gets on the page.
    fn numbers(&self) -> Vec<NodeId> {
        let mut next: u32 = self.old.nodes.len() as u32;
        let gone: &[Gone] = self.old.reshaped.as_ref().map_or(&[], |reshaped| &reshaped.gone);
        self.old_of
            .iter()
            .enumerate()
            .map(|(at, old)| {
                if *old != NO_NODE {
                    return *old;
                }
                let node: &Node = &self.fresh.nodes[at];
                let name: &str = self.fresh.str(node.name);
                if !is_held_by_code(node.kind) && let Some(back) = gone.iter().find(|gone| gone.name == name) {
                    return back.node;
                }
                next += 1;
                NodeId::new(next - 1)
            })
            .collect()
    }

    /// Whether the items of each Menu of a row lie after it, as they do in
    /// the file: a place its items read the row's item at counts from the
    /// Menu (`MenuInfo::sites`). An item moved in from a later Menu of the
    /// same row does not.
    fn check_menus(&self, numbers: &[NodeId]) -> Result<(), ShapeChange> {
        let fresh: &Page = self.fresh;
        for menu in &fresh.menus {
            let sites = &fresh.bind_sites[menu.sites.0 as usize..(menu.sites.0 + menu.sites.1) as usize];
            if sites.iter().any(|site| numbers[menu.menu.offset(site.node_off).index()] < numbers[menu.menu.index()]) {
                return Err(ShapeChange::Row { repeat: fresh.str(fresh.nodes[menu.repeat].name).to_string() });
            }
        }
        Ok(())
    }

    /// The nodes with a name the page had once and has no more, when its
    /// nodes have `numbers`.
    fn gone(&self, numbers: &[NodeId]) -> Vec<Gone> {
        let before: &[Gone] = self.old.reshaped.as_ref().map_or(&[], |reshaped| &reshaped.gone);
        let mut gone: Vec<Gone> = before.iter().filter(|gone| !numbers.contains(&gone.node)).cloned().collect();
        gone.extend(self.old.declared_nodes().filter(|node| self.fresh_of[*node] == NO_NODE).filter_map(|node| {
            let was: &Node = &self.old.nodes[node];
            let name: &str = self.old.str(was.name);
            is_own_name(name).then(|| Gone { node, kind: was.kind, name: name.to_string() })
        }));
        gone
    }
}

/// Whether a node of the page and one of the file may be one node by where
/// they are: the same kind, the same part of a widget, an instance of the
/// same widget.
fn is_alike(old: &Page, had: NodeId, fresh: &Page, node: NodeId) -> bool {
    let (was, is): (&Node, &Node) = (&old.nodes[had], &fresh.nodes[node]);
    was.kind == is.kind && old.str(was.widget) == fresh.str(is.widget) && without_counts(old.str(was.name)) == without_counts(fresh.str(is.name))
}

/// Whether each Dock of the page has the panes and the groups it had: the
/// person's layout is kept by them.
fn same_docks(old: &Page, shown: &Page) -> Result<(), ShapeChange> {
    let nodes_of = |page: &Page| -> Vec<Vec<NodeId>> {
        page.docks
            .iter()
            .map(|dock| {
                let parts = &page.dock_parts[dock.parts.0 as usize..(dock.parts.0 + dock.parts.1) as usize];
                let panes = parts.iter().flat_map(|part| &page.dock_panes[part.panes.0 as usize..(part.panes.0 + part.panes.1) as usize]).map(|pane| pane.node);
                [dock.dock, dock.groups, dock.rows, dock.columns, dock.bars].into_iter().chain(parts.iter().map(|part| part.empty)).chain(panes).collect()
            })
            .collect()
    };
    if nodes_of(old) == nodes_of(shown) {
        return Ok(());
    }
    let name: String = old.docks.first().map_or(String::new(), |dock| old.str(old.nodes[dock.dock].name).to_string());
    Err(ShapeChange::Dock { name })
}

/// `page` with node `n` numbered `numbers[n]`, in an arena of `count` nodes.
/// The places no node of the file has are free: a row's, one that is `gone`.
///
/// Every field of `Page` is named below on purpose: one added to it does not
/// compile until it is listed as holding numbers of nodes or none.
fn renumbered(mut page: Page, numbers: &[NodeId], count: usize, gone: Vec<Gone>) -> Page {
    let to = |node: NodeId| -> NodeId { if node == NO_NODE { NO_NODE } else { numbers[node.index()] } };
    let is_in_template: Vec<bool> = page.nodes_in_templates();
    let mut children: Vec<NodeId> = Vec::new();
    // A free place is like a hidden Check (`Page::task_templates`): the
    // page's, and in no node's children, so it never shows.
    let mut nodes: Vec<Node> = vec![Node { parent: ROOT, ..Node::EMPTY }; count];
    for was in &gone {
        // Its kind stays: code that writes to it still writes to a Label.
        nodes[was.node].kind = was.kind;
    }
    for (at, node) in page.nodes.iter().enumerate() {
        let id: NodeId = NodeId::from_index(at);
        let first: u32 = children.len() as u32;
        children.extend(page.children(id).map(to));
        // A template's end is read by the row that copies it. No other
        // node's is.
        let end: u32 = if is_in_template[at] { numbers[at].index() as u32 + (node.subtree_end.index() - at) as u32 } else { numbers[at].index() as u32 + 1 };
        nodes[numbers[at]] = Node { parent: to(node.parent), children: (first, node.children.1), subtree_end: SubtreeEnd::new(end), ..*node };
    }
    let mut places: Vec<u32> = vec![u32::MAX; count];
    let mut order: Vec<NodeId> = numbers.to_vec();
    for (at, node) in numbers.iter().enumerate() {
        places[node.index()] = at as u32;
    }
    for (number, place) in places.iter_mut().enumerate().filter(|(_, place)| **place == u32::MAX) {
        *place = order.len() as u32;
        order.push(NodeId::from_index(number));
    }
    page.nodes = nodes;
    page.reshaped = Some(Box::new(Reshaped { children, order, places, gone, next_row: None }));
    let Page {
        nodes: _,
        reshaped: _,
        // Hold numbers of nodes.
        whens,
        widget_arrangements,
        widget_anims,
        transitions,
        prop_transitions,
        anims,
        repeats,
        custom_states,
        key_claims,
        popups,
        menus,
        toolbar_mores,
        drop_downs,
        box_labels,
        splitters,
        docks,
        dock_parts,
        dock_panes,
        backdrop_in,
        drivers,
        behaviors,
        value_follows,
        sentences,
        sentence_runs,
        task_templates,
        // `BindSite::node_off` counts from a template's root, and a template
        // is one run still. A Menu's are counted again below.
        bind_sites,
        // Empty: its nodes are among the page's (`attach_task_tail`).
        task_tail: _,
        // The caller compares by `is_reshaped`.
        file_nodes: _,
        // What a running page makes: none on a new compile.
        surface_lists: _,
        documents: _,
        fields: _,
        rich_texts: _,
        // Hold none.
        strings: _,
        props: _,
        values: _,
        handlers: _,
        theme: _,
        kind_defaults: _,
        arrangements: _,
        widget_arrangement_names: _,
        widget_anim_names: _,
        anim_heads: _,
        choices: _,
        row_types: _,
        tabs_roots: _,
        has_backdrop: _,
        backdrop_page: _,
        slices: _,
        follows: _,
        sentence_values: _,
        style_formats: _,
        style_format_words: _,
        text_themes: _,
        font_styles: _,
        has_touch_margin: _,
    } = &mut page;
    let put = |node: &mut NodeId| *node = to(*node);
    whens.iter_mut().for_each(|When { of, .. }| put(of));
    widget_arrangements.iter_mut().for_each(|entry| put(&mut entry.root));
    widget_anims.iter_mut().for_each(|entry| put(&mut entry.root));
    transitions.iter_mut().for_each(|Transition { node, .. }| put(node));
    prop_transitions.iter_mut().for_each(|rule| put(&mut rule.node));
    anims.iter_mut().for_each(|AnimTrack { node, .. }| put(node));
    for menu in menus.iter_mut() {
        let sites = &mut bind_sites[menu.sites.0 as usize..(menu.sites.0 + menu.sites.1) as usize];
        for site in sites {
            site.node_off = (to(menu.menu.offset(site.node_off)).index() - to(menu.menu).index()) as u32;
        }
        [&mut menu.menu, &mut menu.host, &mut menu.repeat].into_iter().for_each(put);
    }
    repeats.iter_mut().for_each(|repeat| [&mut repeat.node, &mut repeat.template].into_iter().for_each(put));
    custom_states.iter_mut().for_each(|(node, _)| put(node));
    key_claims.iter_mut().for_each(|(node, _)| put(node));
    popups.iter_mut().for_each(put);
    toolbar_mores.iter_mut().for_each(|more| [&mut more.toolbar, &mut more.more, &mut more.list, &mut more.column, &mut more.away].into_iter().for_each(put));
    drop_downs.iter_mut().for_each(|info| [&mut info.node, &mut info.list, &mut info.scroll].into_iter().for_each(put));
    box_labels.iter_mut().for_each(put);
    splitters.iter_mut().for_each(|split| [&mut split.bar, &mut split.before, &mut split.after, &mut split.stack].into_iter().for_each(put));
    docks.iter_mut().for_each(|dock| [&mut dock.dock, &mut dock.groups, &mut dock.rows, &mut dock.columns, &mut dock.bars].into_iter().for_each(put));
    dock_parts.iter_mut().for_each(|part| put(&mut part.empty));
    dock_panes.iter_mut().for_each(|pane| put(&mut pane.node));
    backdrop_in.iter_mut().for_each(put);
    drivers.iter_mut().for_each(|AutoDriver { node, root, .. }| [node, root].into_iter().for_each(put));
    behaviors.iter_mut().for_each(|Behavior { root, slots, .. }| std::iter::once(root).chain(slots).for_each(put));
    value_follows.iter_mut().for_each(|ValueFollow { node, root, .. }| [node, root].into_iter().for_each(put));
    sentences.iter_mut().for_each(|sentence| put(&mut sentence.label));
    sentence_runs.iter_mut().for_each(|(_, node)| put(node));
    task_templates.iter_mut().for_each(put);
    page.sort_instances();
    page
}
