//! The two buttons at the right end of the tabs of the group in use: a new chat
//! with Claude, and a new terminal. Each opens in that group of tabs.

use turbodot::prelude::*;

use super::ProjectPage;
use crate::sessions::session_of_chat;
use crate::settings::TabStyle;
use crate::ui::project_page::{Arrangement, NAMES};
use crate::AppState;

/// What a button after the tabs opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum NewTab {
    Chat,
    Terminal,
}

impl ProjectPage {
    /// Opens a chat or a terminal of this project in the group of tabs in use,
    /// after the tabs there.
    ///
    /// A chat of this page in which nothing was said, and no message is begun,
    /// moves into that group: no second empty one is made. A file that was only
    /// looked at keeps its tab: the person asked for one more.
    pub(super) fn open_new_tab(&mut self, host: &mut Host<AppState>, new: NewTab) {
        self.say(host, "");
        let in_use: NodeId = ProjectPage::pane_in_use(host).and_then(|path| ProjectPage::box_of(host, &path)).map_or(NAMES.side_pane, |(pane, _)| pane);
        host.ui.open_new_panes_beside(in_use);
        let temporary: Vec<String> = std::mem::take(&mut self.temporary_files);
        self.is_opening_in_group_in_use = true;
        match new {
            NewTab::Terminal => self.open_shell(host),
            NewTab::Chat => match self.unused_chat_here(host) {
                Some(path) => {
                    if let Some((pane, _)) = ProjectPage::box_of(host, &path) {
                        host.ui.move_pane_to_tabs_of(pane, in_use);
                    }
                    self.open_chat(host, session_of_chat(&path).unwrap_or_default());
                }
                None => drop(self.start_new_session(host)),
            },
        }
        self.is_opening_in_group_in_use = false;
        self.temporary_files.splice(0..0, temporary);
        self.show_open_files(host);
    }

    /// Takes the buttons away while the person is in another project, which
    /// shows beside this one, or in Home: a button opens its tab where they are.
    pub(super) fn follow_project_in_use(&mut self, host: &mut Host<AppState>) {
        let is_in_other: bool = host.app.tabs.picked.as_ref() != Some(&self.folder);
        if is_in_other != self.is_in_other_project {
            self.is_in_other_project = is_in_other;
            self.show_tab_style(host);
        }
    }

    /// Shows the tabs as the settings say ("File tabs"), and the buttons while
    /// the person is in this project.
    pub fn show_tab_style(&self, host: &mut Host<AppState>) {
        host.ui.runtime.go(match (host.app.settings.file_tabs, self.is_in_other_project) {
            (TabStyle::BlueEdge, false) => Arrangement::Base,
            (TabStyle::BlueEdge, true) => Arrangement::InOtherProject,
            (TabStyle::LightEdge, false) => Arrangement::LightEdge,
            (TabStyle::LightEdge, true) => Arrangement::LightEdgeInOtherProject,
        });
    }
}
