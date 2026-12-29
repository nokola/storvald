//! What a screen reader is told of a program: the nodes of each page it
//! shows (`gogo_ui::access`), a child page's in its box, and what a reader
//! asks of one of them (`Program::carry_out_ask`).
//!
//! Knows no platform: a window hands them to Windows and macOS (`access_kit`).
//! Nothing here runs until that asks, so a program nobody reads aloud pays
//! nothing.

use gogo_ui::access::{AccessAsk, AccessNode, outline, read_page};
use gogo_ui::{Event, EventList, NodeId};

use crate::door::door;
use crate::app::App;
use crate::pages::{PageId, PageUi};
use crate::program::Program;

/// A page a reader reads (`Program::pages_to_read`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PageToRead {
    pub(crate) id: PageId,
    /// The page it is a child page of, and its box there.
    pub(crate) parent: Option<(PageId, NodeId)>,
}

impl<A: App> Program<A> {
    /// The pages a person can use now, lowest first, each after the page it
    /// is a child page of.
    ///
    /// Not those under a dialog or a fullscreen page, nor one on its way out:
    /// a reader would read, and press, what the person cannot reach.
    pub(crate) fn pages_to_read(&self) -> Vec<PageToRead> {
        let mut roots: Vec<PageId> = Vec::new();
        for id in self.stack.order.iter().rev().copied() {
            if self.parent_of[id.index()].is_some() || self.is_leaving(id) {
                continue;
            }
            let page: &PageUi = self.stack.get(id);
            if page.is_shown() {
                roots.push(id);
            }
            if page.is_modal && !self.window.layers.contains(&id) {
                break;
            }
        }
        let mut pages: Vec<PageToRead> = Vec::with_capacity(self.stack.order.len());
        for id in roots.into_iter().rev() {
            self.add_page_to_read(PageToRead { id, parent: None }, &mut pages);
        }
        pages
    }

    fn add_page_to_read(&self, page: PageToRead, pages: &mut Vec<PageToRead>) {
        pages.push(page);
        for child in self.stack.order.iter().copied() {
            let Some((parent, node)) = self.parent_of[child.index()].filter(|(parent, _)| *parent == page.id) else { continue };
            if self.child_at(parent, node) == Some(child) && self.stack.get(child).is_shown() && !self.is_in_hidden_box(child) && !self.is_leaving(child) {
                self.add_page_to_read(PageToRead { id: child, parent: Some((parent, node)) }, pages);
            }
        }
    }

    /// The boxes of page `id` that `pages` are in.
    pub(crate) fn page_boxes(id: PageId, pages: &[PageToRead]) -> Vec<NodeId> {
        pages.iter().filter_map(|page| page.parent).filter(|(parent, _)| *parent == id).map(|(_, node)| node).collect()
    }

    /// What a screen reader is told: each control and each text, with the page
    /// it is on, after the one it is in (`AccessNode::parent`).
    ///
    /// `carry_out_ask` takes the page and the node. A test finds a button by
    /// the words on it:
    ///
    /// ```ignore
    /// let (page, save) = program.access_nodes().into_iter().find(|(_, node)| node.name == "Save").expect("a Save button");
    /// program.carry_out_ask(page, save.node, &AccessAsk::Press);
    /// ```
    pub fn access_nodes(&self) -> Vec<(PageId, AccessNode)> {
        door!(&self.access_nodes_body() -> Vec<(PageId, AccessNode)>)
    }

    fn access_nodes_body(&self) -> Vec<(PageId, AccessNode)> {
        let pages: Vec<PageToRead> = self.pages_to_read();
        let mut nodes: Vec<(PageId, AccessNode)> = Vec::new();
        for page in pages.iter().filter(|page| page.parent.is_none()) {
            self.add_nodes(page.id, None, &pages, &mut nodes);
        }
        nodes
    }

    /// `access_nodes` as text: a line for each control and each text, what is
    /// in another under it.
    ///
    /// ```text
    /// Page
    ///   Button "Save" disabled
    ///   Slider "Volume" 40 (0 to 100)
    ///   ChildPage
    ///     Page
    ///       Text "Nothing here yet"
    /// ```
    ///
    /// Needed so a test, or an AI agent, checks that a page can be used
    /// without seeing it: a button with no words shows here as `Button` alone.
    pub fn access_outline(&self) -> String {
        door!(&self.access_outline_body() -> String)
    }

    fn access_outline_body(&self) -> String {
        let nodes: Vec<AccessNode> = self.access_nodes().into_iter().map(|(_, node)| node).collect();
        outline(&nodes)
    }

    /// Adds the nodes of page `id`, and of each page in it, under the node
    /// `under` of `nodes`.
    fn add_nodes(&self, id: PageId, under: Option<usize>, pages: &[PageToRead], nodes: &mut Vec<(PageId, AccessNode)>) {
        let page: &PageUi = self.stack.get(id);
        let read: Vec<AccessNode> = read_page(&page.page, &page.runtime, page.kept.frame(), &Self::page_boxes(id, pages));
        // Where each of `read` stands in `nodes`: child pages are put between.
        let mut places: Vec<usize> = Vec::with_capacity(read.len());
        for node in read {
            let place: usize = nodes.len();
            places.push(place);
            let child: Option<&PageToRead> = pages.iter().find(|page| page.parent == Some((id, node.node)));
            nodes.push((id, AccessNode { parent: node.parent.map(|parent| places[parent]).or(under), ..node }));
            if let Some(child) = child {
                self.add_nodes(child.id, Some(place), pages, nodes);
            }
        }
    }

    /// Does what a screen reader asks of `node` of page `id`, as a key or a
    /// click does it: the page hears the same events.
    ///
    /// Needed apart from `tap`: that reaches whatever lies on top at the
    /// node's place, and a row out of view has none.
    ///
    /// Does nothing for a node that is disabled or does not show.
    pub fn carry_out_ask(&mut self, id: PageId, node: NodeId, ask: &AccessAsk) {
        door!(self.carry_out_ask_body(id: PageId, node: NodeId, ask: &AccessAsk))
    }

    fn carry_out_ask_body(&mut self, id: PageId, node: NodeId, ask: &AccessAsk) {
        if !self.stack.contains(id) || !self.stack.get(id).kept.is_laid_out() {
            return;
        }
        self.note_input();
        if *ask != AccessAsk::Show && self.page_with_menu().is_some_and(|page| page != id) {
            self.close_menu();
        }
        let page: &mut PageUi = self.stack.get_mut(id);
        let had: Option<NodeId> = page.input.focused();
        let measure = self.assets.page_measure(page.laid_out_px_per_epx());
        let events: EventList = page.input.carry_out_ask(&mut page.page, &mut page.runtime, page.kept.frame(), &measure, node, ask);
        let has: Option<NodeId> = page.input.focused();
        if has.is_some() && has != had {
            self.take_focus_from_the_rest(id);
        }
        // One at a time, as `key` does: what a page asks for at one is done
        // before it hears the next.
        for event in &events {
            self.hand_events(id, std::slice::from_ref::<Event>(event));
        }
    }
}
