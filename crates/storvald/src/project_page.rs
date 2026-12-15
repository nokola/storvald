//! A project's page: what the window shows under its strip of tabs
//! while the project's tab is picked. Picture: `ui/project_page.gogo`.
//!
//! It names the project. Its files come with Storvald's next step.

use std::path::{Path, PathBuf};

use turbodot::prelude::*;

use crate::AppState;
use crate::home_page::project_name;
use crate::ui::project_page::{Handler, NAMES, PAGE};

/// A project's page: the project's folder.
pub struct ProjectPage {
    folder: PathBuf,
}

impl ProjectPage {
    /// Page of the project in `folder`.
    pub fn new(folder: PathBuf) -> ProjectPage {
        ProjectPage { folder }
    }

    /// The project's folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }
}

impl Page<AppState> for ProjectPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Writes the project's name and its folder's path, once.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.project_name, &project_name(&self.folder));
        host.ui.set_text(NAMES.project_path, &self.folder.display().to_string());
    }

    fn handle(&mut self, _host: &mut Host<AppState>, _event: PageEvent<Handler>) {}
}
