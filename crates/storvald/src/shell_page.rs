//! Storvald's window: a strip of tabs on top, and the picked tab's page
//! under it. Home is the first tab and never closes; each open project
//! has a tab after it. Picture: `ui/shell_page.gogo`.
//!
//! The box under the strip keeps a page a tab (`Nav::show_child_page`):
//! a tab picked again is as it was left, and the page of a tab that
//! does not show costs no frame. Home's stars stand still while a
//! project's tab shows.

use std::path::{Path, PathBuf};

use turbodot::prelude::*;

use crate::AppState;
use crate::home_page::{HomePage, project_name};
use crate::project_page::ProjectPage;
use crate::ui::shell_page::{Handler, NAMES, PAGE, Tab};

/// Key the box under the strip keeps Home's page under. A project's
/// page is kept under its folder's path, which is text: no path is this
/// number.
const HOME_KEY: i64 = 0;

/// The window's page. What it shows is all in the program's state (the
/// open projects) and in its strip (the picked tab).
#[derive(Default)]
pub struct ShellPage;

impl ShellPage {
    /// Hands the strip a tab for each open project, in the order they
    /// were opened, then shows the picked tab's page.
    fn show_tabs(&self, host: &mut Host<AppState>) {
        let rows: Vec<Item> = host.app.open_projects.iter().map(|folder| Item::Record(vec![("path".to_string(), ItemValue::Str(folder.display().to_string())), ("name".to_string(), ItemValue::Str(project_name(folder)))])).collect();
        host.ui.set_items(NAMES.projects, &rows).expect("each open project has a path of its own");
        self.show_picked_tabs_page(host);
    }

    /// Shows the picked tab's page in the box under the strip: Home's
    /// page, or the page of the picked project. The box keeps a page a
    /// tab, so a page is made at its tab's first pick only.
    fn show_picked_tabs_page(&self, host: &mut Host<AppState>) {
        match host.ui.picked_tab(NAMES.tabs) {
            Some(Tab::Project(ItemKey::Str(path))) => {
                let folder: PathBuf = PathBuf::from(&path);
                host.nav.show_child_page(NAMES.content, path, move || ProjectPage::new(folder));
            }
            _ => host.nav.show_child_page(NAMES.content, HOME_KEY, HomePage::default),
        }
    }

    /// Shows the project in `folder` in its tab, picked: a new tab after
    /// the others, or the tab the project has already. Home calls it
    /// when a project is opened, after the program's state has listed
    /// it (`AppState::open_project`).
    pub fn show_project(&mut self, host: &mut Host<AppState>, folder: &Path) {
        // Picked before its tab is there: the strip picks it when the
        // tab comes with the list.
        host.ui.pick_tab(NAMES.tabs, &Tab::Project(ItemKey::Str(folder.display().to_string())));
        self.show_tabs(host);
    }
}

impl Page<AppState> for ShellPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        self.show_tabs(host);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            // A tap on a tab, Ctrl+Tab: the tab is picked already.
            Handler::TabPicked(_) => self.show_picked_tabs_page(host),
            // A tab's own button, Ctrl+W, the mouse's middle button: the
            // project leaves the open ones, and its page goes with its
            // tab. The strip picks the tab before it.
            Handler::TabClosed(Tab::Project(ItemKey::Str(path))) => {
                host.app.close_project(Path::new(&path));
                host.nav.close_child_page(NAMES.content, path);
                self.show_tabs(host);
            }
            // Home never closes.
            Handler::TabClosed(_) => {}
        }
    }
}
