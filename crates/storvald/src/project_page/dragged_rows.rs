//! Rows of the tree that the person drags out: a file, a chat, a terminal or
//! "+ New terminal" opens as a tab where they let go of it
//! (docs/todo-dock.md/DK20).
//!
//! The tree's page starts the drag (`Host::drag_as_pane`). The project's page
//! whose panes the row is let go over hears it, which may be another project's,
//! and asks the tree's own project what the row opens.

use super::*;

/// How far the press is that a row the person let go of stands for.
///
/// Needed because every row opens its pane its own way, and all of them end
/// at `ProjectPage::open_file`: while a row is let go, that one only says
/// which pane it is.
#[derive(Debug, Default, PartialEq)]
pub(super) enum RowLetGo {
    /// No row is let go: what opens, opens.
    #[default]
    None,
    /// The row's press is carried out, and has opened nothing yet.
    IsPressed,
    /// It opens the pane with this path.
    Opens(String),
}

impl ProjectPage {
    /// The words beside the pointer that drags the row `key`, and the icon at
    /// their left: as the row has them in the tree.
    ///
    /// Returns `None` for a row that opens no tab: a folder, a list, a
    /// sentence. It is not dragged.
    pub(crate) fn words_and_icon_of_dragged(&self, key: &RowKey) -> Option<(String, Option<ImageKey>)> {
        let row: &SideRow = self.side_rows.iter().find(|row| row.key == *key)?;
        let opens_tab: bool = match key {
            RowKey::NewSession | RowKey::Create | RowKey::NewTerminal | RowKey::LiveRun | RowKey::Session(_) | RowKey::EarlierSession(_) | RowKey::Conversation(_) | RowKey::Terminal(_) => true,
            key => row.is_leaf && key.path().is_some(),
        };
        opens_tab.then(|| (row.title.trim_start_matches("+ ").to_string(), icon_of_row(row, self.progress_of_row(row))))
    }

    /// Takes the row of a tree that the person let go of over this page's
    /// panes, or outside every window: what a press on the row opens shows
    /// where the mark was, and no other takes its place. A pane that is open
    /// already moves there.
    pub(super) fn take_row_from_outside(&mut self, host: &mut Host<AppState>) {
        let mut row: Option<(ChildPageBoxId, RowKey)> = None;
        host.with_page_of_outside_panes(|tree: &mut ProjectTreePage, _, panes| {
            if let [OutsidePane::Row(key)] = panes {
                row = RowKey::of(key).map(|key| (tree.home(), key));
            }
        });
        let Some((home, key)) = row else { return };
        // The tree may be a guest here, or in another window: its own project
        // knows what the row is.
        let mut opens: Option<(PathBuf, String)> = None;
        if self.is_home_of_tree(host, home) {
            opens = self.pane_of_row(host, &key);
        } else {
            host.with_every_page(|project: &mut ProjectPage, host| {
                if project.is_home_of_tree(host, home) {
                    opens = project.pane_of_row(host, &key);
                }
            });
        }
        let Some((of, path)) = opens else { return };
        let Some(given) = self.fetch_pane(host, &of, &path) else { return };
        let here: String = given.path.clone();
        self.take_given(host, &[given]);
        self.keep_file(host, &here);
        // A file takes no keyboard, as one pressed in the tree.
        if PaneKind::of(&path) != PaneKind::File {
            self.give_keyboard(host, &here);
        }
    }

    /// Carries out a press on the row `key` of this project's tree, but for the
    /// pane it opens: a new session or a new terminal is made.
    ///
    /// Returns which pane that is: the folder of the project it is of, and its
    /// path there. `None` when the press opens none.
    fn pane_of_row(&mut self, host: &mut Host<AppState>, key: &RowKey) -> Option<(PathBuf, String)> {
        let keyboard_due: Option<String> = self.keyboard_due.take();
        self.row_let_go = RowLetGo::IsPressed;
        self.handle_tree(host, TreeHandler::RowPressed(ItemKey::from(key)), EventKind::Activate);
        self.keyboard_due = keyboard_due;
        let RowLetGo::Opens(path) = std::mem::take(&mut self.row_let_go) else { return None };
        let (of, own): (&Path, &str) = project_and_path(&path, &self.folder);
        Some((of.to_path_buf(), own.to_string()))
    }

    /// The pane at `path` of the project in `of`, for this page, from whichever
    /// page has it open, or a new one.
    ///
    /// Returns `None` when that project's tab is closed.
    fn fetch_pane(&mut self, host: &mut Host<AppState>, of: &Path, path: &str) -> Option<GivenPane> {
        let is_own: bool = of == self.folder;
        let here: String = if is_own { path.to_string() } else { guest_path(of, path) };
        let is_open_here: bool = self.open_files.contains(&here);
        if !is_open_here {
            let mut shown_in: Option<PathBuf> = self.shown_in(path).filter(|_| is_own);
            if !is_own {
                ProjectPage::with_project_page(host, of, |project, _| shown_in = project.shown_in(path));
            }
            if let Some(shown_in) = shown_in {
                let guest: ItemKey = ItemKey::from(guest_path(of, path).as_str());
                let mut given: Vec<GivenPane> = Vec::new();
                ProjectPage::with_project_page(host, &shown_in, |page, host| given = page.give_panes(host, &[OutsidePane::Row(guest)], &self.folder));
                return given.pop();
            }
            if !is_own {
                let mut given: Option<GivenPane> = None;
                ProjectPage::with_project_page(host, of, |project, host| given = project.hand_out(host, path, &self.folder));
                return given;
            }
            self.decide_preview(host, path);
        }
        self.note_opened(path);
        Some(GivenPane { page: None, look: self.guests.get(&here).cloned(), shows_preview: None, shows_lines: self.files_of_lines.contains(&here), is_temporary: false, path: here })
    }
}
