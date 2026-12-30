//! The button that hides a project's tree and shows it again, lit while the
//! tree shows. It is at the upper left corner of the project's page, whatever
//! lies there: with the tree gone it is over the files' tabs, in the same place.

use std::path::PathBuf;

use turbodot::prelude::*;

use super::ProjectPage;
use crate::AppState;
use crate::pane_kind::TREE_PATH;
use crate::strip_widths::StripWidths;
use crate::ui::project_page::NAMES;

/// What the page knows of the button.
pub(super) struct TreeButton {
    /// The person hid the tree.
    pub is_tree_hidden: bool,
    /// The panes of the page, the tree's first.
    pub panes: Vec<NodeId>,
    /// The strip of tabs beside the button starts at its right.
    strips: StripWidths,
    /// How high the button's room is: as that strip, which Ctrl and the wheel
    /// zoom.
    height: Epx,
}

impl TreeButton {
    pub fn new(is_tree_hidden: bool) -> TreeButton {
        TreeButton { is_tree_hidden, panes: Vec::new(), strips: StripWidths::new(prop::Halign::Right), height: Epx::ZERO }
    }
}

impl ProjectPage {
    /// Shows the tree's pane, or hides it, and the button says so.
    pub(super) fn set_tree_shown(host: &mut Host<AppState>, shows: bool) {
        host.ui.set_visible(NAMES.side_pane, shows);
        host.ui.set_checked(NAMES.tree_button, shows);
    }

    /// The person pressed the button, which is lit now (`shows`) or not. A tree
    /// that lies in another project's page shows there.
    pub(super) fn press_tree_button(&mut self, host: &mut Host<AppState>, shows: bool) {
        let elsewhere: Option<PathBuf> = self.shown_in(TREE_PATH);
        ProjectPage::set_tree_shown(host, shows && elsewhere.is_none());
        match elsewhere {
            Some(shown_in) => self.show_guest(host, TREE_PATH, &shown_in),
            None => self.tree_button.is_tree_hidden = !shows,
        }
    }

    /// Has the strip of tabs in the page's corner start beside the button, and
    /// the button's room be as high as that strip.
    ///
    /// Needed because the person moves the panes: which strip is in the corner
    /// only a layout says.
    pub(super) fn fit_tree_button(&mut self, host: &mut Host<AppState>, layout: &Layout<'_>) {
        let corner: PointEpx = layout.rect(NAMES.project_page).origin();
        let room: RectEpx = layout.rect(NAMES.tree_button_room);
        let mut height: Epx = self.tree_button.height;
        for &pane in &self.tree_button.panes {
            let Some(strip) = host.ui.strip_of_pane(pane) else { continue };
            // The group of tabs: its strip and its panes.
            let group: RectEpx = layout.rect(host.ui.page.declared_parent(strip));
            let is_in_corner: bool = group.origin() == corner;
            if is_in_corner {
                height = layout.rect(strip).h;
            }
            self.tree_button.strips.set(host.ui, strip, is_in_corner.then_some(group.w - room.w));
        }
        if height != self.tree_button.height {
            self.tree_button.height = height;
            host.ui.runtime.set_prop_instant(NAMES.tree_button_room, prop::HEIGHT, height);
        }
    }
}
