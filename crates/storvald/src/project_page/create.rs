//! The project's tab "Create" (`create_page`): the row that opens it, and the chat
//! that takes its place once the person starts something there.

use std::path::Path;

use turbodot::prelude::*;

use super::ProjectPage;
use crate::AppState;
use crate::home_page::project_name;
use crate::open_tabs::CreateLeft;
use crate::pane_kind::CREATE_PATH;
use crate::sessions::chat_path;

impl ProjectPage {
    /// Opens the tab "Create", or picks it where it is, with the keyboard in its
    /// field. No file that opens later takes its place.
    pub(super) fn open_create(&mut self, host: &mut Host<AppState>) {
        self.open_file(host, CREATE_PATH.to_string());
        self.keep_file(host, CREATE_PATH);
        self.give_keyboard(host, CREATE_PATH);
    }

    /// Keeps what the tab "Create" says now, wherever it lies.
    pub(crate) fn note_create(&mut self, now: &CreateLeft) {
        self.create.clone_from(now);
    }

    /// What the tab "Create" of the project in `of`, this one or that of a guest
    /// here, was left with.
    pub(super) fn create_left(&self, host: &mut Host<AppState>, of: &Path) -> CreateLeft {
        if of == self.folder {
            return self.create.clone();
        }
        let mut left: CreateLeft = CreateLeft::default();
        ProjectPage::with_project_page(host, of, |page, _| left = page.create.clone());
        left
    }

    /// Says `words` in a new chat of the project in `of`, whose tab "Create" lies
    /// in this page. The chat takes that tab's place.
    ///
    /// Needed so no "Create" with nothing left to do stays behind each thing the
    /// person starts.
    ///
    /// Returns why nothing started, in words for the person: the tab is as it was.
    pub(crate) fn start_from_create(&mut self, host: &mut Host<AppState>, of: &Path, words: &str) -> Result<(), String> {
        let mut started: Result<String, String> = Err(format!("Project {} is closed. Open the project first", project_name(of)));
        if of == self.folder {
            started = self.start_session_with(host, words);
        } else {
            ProjectPage::with_project_page(host, of, |page, host| started = page.start_session_with(host, words));
        }
        let (create, chat): (String, String) = (self.path_here(of, CREATE_PATH), self.path_here(of, &chat_path(&started?)));
        if let Some((pane, _)) = ProjectPage::box_of(host, &create) {
            host.ui.open_new_panes_beside(pane);
        }
        // Alone among the temporary ones: the chat takes its place, and no
        // other's.
        let temporary: Vec<String> = std::mem::replace(&mut self.temporary_files, vec![create]);
        self.is_opening_in_group_in_use = true;
        self.open_file(host, chat.clone());
        self.is_opening_in_group_in_use = false;
        self.temporary_files.splice(0..0, temporary);
        self.keep_file(host, &chat);
        self.show_in_tree(host, &chat);
        self.give_keyboard(host, &chat);
        Ok(())
    }

    /// Starts a session whose first message is `words`, in a chat with no pane
    /// yet. The tab "Create" has said its words.
    ///
    /// Returns the session's folder, or why there is none.
    fn start_session_with(&mut self, host: &mut Host<AppState>, words: &str) -> Result<String, String> {
        let session: String = self.make_chat_session(host)?;
        host.app.chat(&self.folder, &session).say(words);
        self.create.words.clear();
        self.show_rows(host);
        Ok(session)
    }
}
