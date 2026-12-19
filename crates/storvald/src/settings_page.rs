//! Settings page: what the person sets for every project. Opened from Home.
//! Picture: `ui/settings_page.gogo`.

use turbodot::prelude::*;

use crate::AppState;
use crate::about_page::AboutPage;
use crate::ui::settings_page::{Handler, NAMES, PAGE};

/// Settings page. Holds nothing of its own: each switch writes its side into
/// `AppState::settings` at once.
#[derive(Default)]
pub struct SettingsPage;

impl Page<AppState> for SettingsPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Puts each switch on the side its setting has.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        let shows_folders: bool = host.app.settings.shows_folder_names_in_tabs;
        host.ui.set_value(NAMES.folder_names.root, if shows_folders { 1.0 } else { 0.0 });
        host.ui.set_checked(NAMES.folder_names.root, shows_folders);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::FolderNamesChanged(is_on) => {
                let note: String = match host.app.set_folder_names_in_tabs(is_on) {
                    Ok(()) => String::new(),
                    Err(why) => format!("Storvald could not keep this setting for the next start: {why}"),
                };
                host.ui.set_text(NAMES.note, &note);
            }
            Handler::OpenAbout => host.nav.go(AboutPage),
            Handler::GoBack => host.nav.back(),
        }
    }
}
