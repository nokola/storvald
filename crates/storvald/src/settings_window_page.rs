//! Page of the Settings window: the window's title bar, and Settings under
//! it. Picture: `ui/settings_window_page.gogo`.

use std::path::{Path, PathBuf};

use turbodot::gogo::{Key, Mods};
use turbodot::prelude::*;

use crate::AppState;
use crate::go_to_page::{GO_TO_KEY, GoToPage, is_go_to_key};
use crate::settings_page::SettingsPage;
use crate::shell_page::ShellPage;
use crate::ui::settings_window_page::{Handler, NAMES, PAGE};

/// Page of the Settings window (`SettingsPage::show_in_window`): one title
/// bar for every page the window shows.
///
/// Needed so a page that Settings opens (About) shows under the window's
/// title bar and writes none of its own: the bar and its close button stay
/// where they are.
#[derive(Default)]
pub struct SettingsWindowPage {
    /// The Ctrl+P box shows over it.
    shows_go_to: bool,
}

impl SettingsWindowPage {
    /// Hides the Ctrl+P box. Returns false when it does not show.
    pub(crate) fn close_go_to(&mut self, host: &mut Host<AppState>) -> bool {
        let shows: bool = std::mem::take(&mut self.shows_go_to);
        if shows {
            host.ui.set_visible(NAMES.go_to, false);
            host.nav.close_child_page(NAMES.go_to, GO_TO_KEY);
        }
        shows
    }

    /// Opens the file at `path` of the project in `of`, which the person took
    /// in the Ctrl+P box, in Storvald's first window, and closes the box.
    pub(crate) fn go_to_found(&mut self, host: &mut Host<AppState>, of: &Path, path: &str) {
        self.close_go_to(host);
        host.with_every_page(|shell: &mut ShellPage, host| shell.go_to_found(host, of, path));
    }
}

impl Page<AppState> for SettingsWindowPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.nav.open_inside(NAMES.content, SettingsPage::default());
    }

    /// Ctrl+P: a file of any open project by letters of its name.
    fn shortcut(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) -> bool {
        let is_go_to: bool = is_go_to_key(key, mods);
        if is_go_to {
            self.shows_go_to = true;
            let shown: Vec<PathBuf> = host.app.tabs.shown.clone();
            host.nav.show_child_page(NAMES.go_to, GO_TO_KEY, move || GoToPage::new(shown));
            host.ui.set_visible(NAMES.go_to, true);
        }
        is_go_to
    }

    /// Esc closes the Ctrl+P box before the window.
    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        if self.close_go_to(host) { Back::Stay } else { Back::Leave }
    }

    fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {}
    }
}
