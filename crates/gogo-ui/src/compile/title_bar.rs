//! What a page's `TitleBar` and its `WindowButton`s must say to build, and
//! the page's note of where its title bar is (`Page::title_bar`).
//!
//! ```text
//! TitleBar bar width=fill, height=hug, show_under_system_title_bar_macos_linux=false {
//!     Label text="Settings", width=fill
//!     WindowButton close action=close, text="x"
//! }
//! ```
//!
//! Needed because gogo knows no window: the program that shows the page
//! moves the window by the bar's free room and does what a `WindowButton`
//! says, and it finds both by this one note, not by a search of every node.

use super::Compiler;
use crate::page::{Kind, NO_NODE, NodeId, PropKey};

impl Compiler<'_> {
    /// Checks the page's `TitleBar` and `WindowButton`s, once every node has
    /// its id, and writes down the title bar (`Page::title_bar`).
    ///
    /// Needed so a mistake is a build error with its line: a second title
    /// bar, one made again for each row of a `repeat`, a `WindowButton` out
    /// of a title bar or with no `action=`. With any of them the program
    /// would find no title bar, or a button that does nothing.
    pub(super) fn list_title_bar(&mut self) {
        let mut title_bar: Option<NodeId> = None;
        for i in 0..self.page.nodes.len() {
            let id: NodeId = NodeId::from_index(i);
            let (kind, line): (Kind, u32) = (self.page.nodes[i].kind, self.page.nodes[i].line);
            match kind {
                Kind::TitleBar => {
                    if title_bar.is_some() {
                        self.error_at(i, "G7034", line, "a second `TitleBar` in one page — a window has one title bar; put what both hold in one, or make the second a `Row`");
                        continue;
                    }
                    if self.is_in_kind(id, Kind::Repeat) {
                        self.error_at(i, "G7034", line, "a `TitleBar` in a row of a `repeat` — a window has one title bar, and a `repeat` makes its rows again for each item; write the `TitleBar` outside the `repeat`");
                        continue;
                    }
                    if self.page.prop(id, PropKey::ShowUnderSystemTitleBarMacosLinux).is_none() {
                        self.error_at(i, "G7034", line, "a `TitleBar` says whether it shows on macOS and Linux, where the system draws the window's title bar, on its own line: `show_under_system_title_bar_macos_linux=true` (it is a row under the system's: for tabs or tools) or `show_under_system_title_bar_macos_linux=false` (the system's bar shows the title and the buttons already)");
                    }
                    title_bar = Some(id);
                }
                Kind::WindowButton => {
                    if self.page.prop(id, PropKey::Action).is_none() {
                        self.error_at(i, "G7034", line, "a `WindowButton` says what it does to the window, on its own line: `action=minimize`, `action=maximize` or `action=close`");
                    }
                    // The bar of a Dock's pane windows is the build's own
                    // lines: one bar a window, and no `TitleBar` of the page.
                    if self.is_in_made_repeat(id) {
                        continue;
                    }
                    if !self.is_in_kind(id, Kind::TitleBar) {
                        self.error_at(i, "G7034", line, "a `WindowButton` out of a `TitleBar` — it is a button of the window's title bar, gone where the system draws that bar; write it in a `TitleBar`, or a `Button` whose handler asks the program for the same");
                    } else if self.is_in_kind(id, Kind::Repeat) {
                        self.error_at(i, "G7034", line, "a `WindowButton` in a row of a `repeat` — the program finds a title bar's buttons where the file writes them; write each one out in the `TitleBar`");
                    }
                }
                _ => {}
            }
        }
        self.page.title_bar = title_bar;
    }

    /// Whether `node` is in a `repeat` the build wrote, as the pools of a
    /// Dock are.
    fn is_in_made_repeat(&self, node: NodeId) -> bool {
        let mut at: NodeId = self.page.nodes[node].parent;
        while at != NO_NODE {
            let name: crate::page::StrId = self.page.nodes[at].name;
            if self.page.nodes[at].kind == Kind::Repeat && name != crate::page::NO_STR && super::dock::is_made_name(Some(self.page.str(name))) {
                return true;
            }
            at = self.page.nodes[at].parent;
        }
        false
    }

    /// Whether `node` is written in a box of kind `kind`, however deep.
    fn is_in_kind(&self, node: NodeId, kind: Kind) -> bool {
        let mut at: NodeId = self.page.nodes[node].parent;
        while at != NO_NODE {
            if self.page.nodes[at].kind == kind {
                return true;
            }
            at = self.page.nodes[at].parent;
        }
        false
    }
}
