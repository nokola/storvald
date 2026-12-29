//! Page of the Settings window: the window's title bar, and Settings under
//! it. Picture: `ui/settings_window_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::settings_page::SettingsPage;
use crate::ui::settings_window_page::{Handler, NAMES, PAGE};

/// Page of the Settings window (`SettingsPage::show_in_window`): one title
/// bar for every page the window shows.
///
/// Needed so a page that Settings opens (About) shows under the window's
/// title bar and writes none of its own: the bar and its close button stay
/// where they are.
#[derive(Default)]
pub struct SettingsWindowPage;

impl Page<AppState> for SettingsWindowPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.nav.open_inside(NAMES.content, SettingsPage::default());
    }

    fn handle(&mut self, _host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {}
    }
}
