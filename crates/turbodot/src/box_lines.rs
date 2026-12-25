//! Where the boxes of a page were written, and which of them a person means who
//! points at one: for a tool that goes from a box to its line.
//!
//! Storvald's preview of a page works with it, and `rinko ask at` in a program
//! that runs live.

use gogo_ui::{Compiled, NO_NODE, NodeId, PointEpx};

use crate::pages::PageUi;

/// Where a box of a page was written.
#[derive(Clone, Debug, PartialEq)]
pub struct BoxLine {
    /// The file. `None`: the page's own `.gogo` file, and not one it `uses`.
    pub file: Option<String>,
    /// The line, from 1.
    pub line: u32,
}

/// Where the boxes of a page were written: each box's own line, and the lines
/// that place a widget (`EffectTile btnColorize …`), which write no box of
/// their own.
#[derive(Clone, Debug, Default)]
pub struct BoxLines {
    /// Each box's own line, by its number; `None` for a box of no file.
    own: Vec<Option<BoxLine>>,
    /// How many widgets' bodies each box's own line is in, by its number
    /// (`WordLines::widget_depth`).
    depths: Vec<u32>,
    /// The lines that place a widget, with the widget's outermost box and how
    /// many widgets' bodies the line is in: lowest box first, innermost widget
    /// first.
    placings: Vec<(NodeId, BoxLine, u32)>,
}

impl BoxLines {
    /// Those of a page with `count` boxes, compiled as `compiled` with
    /// `CompileOptions::keeps_word_lines`. `node_of`: which box of `compiled` a
    /// box of the page is. `line_in`: the line as a tool names it, of the file
    /// that `uses` names (`None`: the file compiled).
    pub fn of(count: usize, compiled: &Compiled, node_of: impl Fn(NodeId) -> Option<NodeId>, line_in: impl Fn(Option<&str>, u32) -> Option<BoxLine>) -> BoxLines {
        let mut lines: BoxLines = BoxLines::default();
        for shown in (0..count).map(NodeId::from_index) {
            let node: Option<NodeId> = node_of(shown);
            let line: Option<(NodeId, u32)> = node.map(|node| (node, compiled.page.nodes[node.index()].line)).filter(|(_, line)| *line != 0);
            lines.own.push(line.and_then(|(node, line)| line_in(compiled.file_of(node), line)));
            lines.depths.push(node.map_or(0, |node| compiled.word_lines.widget_depth(node)));
            for placing in node.into_iter().flat_map(|node| compiled.word_lines.placing_lines(node)) {
                if let Some(at) = line_in(Some(placing.file).filter(|file| !file.is_empty()), placing.line) {
                    lines.placings.push((shown, at, placing.depth));
                }
            }
        }
        lines
    }

    /// The line `node` is written on.
    pub fn own(&self, node: NodeId) -> Option<&BoxLine> {
        self.own.get(node.index()).and_then(Option::as_ref)
    }

    /// `node`'s own line, then the lines that place it as a widget's
    /// outermost box, innermost widget first.
    fn all_of(&self, node: NodeId) -> impl Iterator<Item = &BoxLine> {
        self.own(node).into_iter().chain(self.placings_of(node).map(|(_, line, _)| line))
    }

    /// The lines that place `node` as a widget's outermost box.
    fn placings_of(&self, node: NodeId) -> impl Iterator<Item = &(NodeId, BoxLine, u32)> {
        let at: usize = self.placings.partition_point(|(placed, _, _)| placed.index() < node.index());
        self.placings[at..].iter().take_while(move |(placed, _, _)| *placed == node)
    }

    /// The boxes that this line writes or places. `file`: as `BoxLine::file`.
    pub fn boxes_of<'a>(&'a self, file: Option<&'a str>, line: u32) -> impl Iterator<Item = NodeId> + 'a {
        let is_it = move |at: &BoxLine| at.line == line && at.file.as_deref() == file;
        let own = self.own.iter().enumerate().filter(move |(_, at)| at.as_ref().is_some_and(is_it)).map(|(node, _)| NodeId::from_index(node));
        own.chain(self.placings.iter().filter(move |(_, at, _)| is_it(at)).map(|(node, _, _)| *node))
    }

    /// The box a person means who points at `at`, a point of the window, and
    /// the line it goes to. Of the top box there that shows something of its own
    /// or takes a press (a `Layers` over the whole page that holds one button in
    /// its corner is passed over), else of the top one:
    ///
    /// 1. the widget it is in, by the line of the page's own file that places it
    ///    (`widget_around`);
    /// 2. else the box that takes a press there, when it holds the top box: a
    ///    Button, not its label. A box that only scrolls is passed over, or a
    ///    click on any text of a long page would pick its Scroll;
    /// 3. else the top box.
    ///
    /// Needed because the top box is rarely the one a person means: of a tile,
    /// it is a label in the body of `widget EffectTile`, on a line that every
    /// tile shares.
    pub fn first_pick(&self, ui: &PageUi, at: PointEpx) -> Option<(NodeId, BoxLine)> {
        let pick_of = |node: NodeId| self.widget_around(ui, node).or_else(|| Some((node, self.own(node)?.clone())));
        let mut under: Vec<NodeId> = Vec::new();
        ui.boxes_at(at, &mut under);
        let pressed: Option<NodeId> = ui.hit(at).filter(|node| !ui.page.nodes[node.index()].kind.is_scroller());
        let top: &NodeId = under.iter().find(|node| Some(**node) == pressed || ui.shows_itself(**node)).or(under.first())?;
        let top: NodeId = self.written_box(ui, *top)?;
        let pressed: Option<NodeId> = pressed.filter(|node| ui.page.is_under(top, *node)).and_then(|node| self.written_box(ui, node));
        self.widget_around(ui, top).or_else(|| pick_of(pressed?)).or_else(|| pick_of(top))
    }

    /// `first_pick`, then all others at that place, from the top box down. A
    /// widget's outermost box comes with its own line, then the lines that place
    /// the widget.
    ///
    /// Needed so every box under the mouse can be picked: a label in a Button, a
    /// parent its child fills, a picture under a label.
    pub fn picks_at(&self, ui: &PageUi, at: PointEpx) -> Vec<(NodeId, BoxLine)> {
        let Some(first) = self.first_pick(ui, at) else { return Vec::new() };
        let mut under: Vec<NodeId> = Vec::new();
        ui.boxes_at(at, &mut under);
        let mut written: Vec<NodeId> = Vec::with_capacity(under.len());
        for node in under.into_iter().filter_map(|node| self.written_box(ui, node)) {
            if !written.contains(&node) {
                written.push(node);
            }
        }
        let all = written.iter().flat_map(|node| self.all_of(*node).map(|line| (*node, line.clone())));
        let others: Vec<(NodeId, BoxLine)> = all.filter(|pick| *pick != first).collect();
        std::iter::once(first).chain(others).collect()
    }

    /// The widget a person means who points at `node`, a box written in a
    /// widget's body: the widget's outermost box and the line of the page's own
    /// file that places it. Of a label in `widget EffectTile`, the line
    /// `EffectTile btnColorize …` in the file's View.
    ///
    /// Of widgets placed in each other's bodies it is the one the View places
    /// (on a page of widgets, the one the widget shown places).
    ///
    /// `None` for a box that this file writes where it is shown: `x` in
    /// `Card first { Label x }` is the file's own.
    fn widget_around(&self, ui: &PageUi, node: NodeId) -> Option<(NodeId, BoxLine)> {
        let mut depth: u32 = self.depths.get(node.index()).copied().unwrap_or(0);
        let mut found: Option<(NodeId, BoxLine)> = None;
        let mut at: NodeId = node;
        while depth > 0 && at != NO_NODE {
            for (placed, line, out) in self.placings_of(at) {
                if *out < depth {
                    (depth, found) = (*out, Some((*placed, line.clone())));
                }
            }
            at = ui.page.nodes[at.index()].parent;
        }
        found
    }

    /// `node` or the nearest box it is in that has a line; `None` when none has.
    fn written_box(&self, ui: &PageUi, mut node: NodeId) -> Option<NodeId> {
        while self.own(node).is_none() {
            if node.index() == 0 {
                return None;
            }
            node = ui.page.nodes[node.index()].parent;
        }
        Some(node)
    }
}
