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

impl SettingsPage {
    /// Says under the settings why one was not kept, or nothing.
    fn say(host: &mut Host<AppState>, kept: Result<(), String>) {
        let note: String = kept.err().map(|why| format!("Storvald could not keep this setting for the next start: {why}")).unwrap_or_default();
        host.ui.set_text(NAMES.note, &note);
    }
}

impl Page<AppState> for SettingsPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Puts each switch on the side its setting has, and shows "Go back"
    /// while there is a version to go back to.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        let switches = [(NAMES.folder_names.root, host.app.settings.shows_folder_names_in_tabs), (NAMES.updates.root, host.app.settings.gets_updates), (NAMES.early_versions.root, host.app.settings.gets_early_versions)];
        for (switch, is_on) in switches {
            host.ui.set_value(switch, if is_on { 1.0 } else { 0.0 });
            host.ui.set_checked(switch, is_on);
        }
        let has_version_before: bool = host.app.own_program.as_ref().is_some_and(|own| own.has_version_before());
        host.ui.set_visible(NAMES.go_back, has_version_before);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::FolderNamesChanged(is_on) => {
                let kept: Result<(), String> = host.app.set_folder_names_in_tabs(is_on);
                SettingsPage::say(host, kept);
            }
            Handler::UpdatesChanged(is_on) => {
                let kept: Result<(), String> = host.app.set_updates(is_on, host.app.settings.gets_early_versions);
                SettingsPage::say(host, kept);
            }
            Handler::EarlyVersionsChanged(is_on) => {
                let kept: Result<(), String> = host.app.set_updates(host.app.settings.gets_updates, is_on);
                SettingsPage::say(host, kept);
            }
            // The window opens again as it was, with the version before.
            Handler::WentBack => match host.app.own_program.as_ref().ok_or_else(String::new).and_then(|own| own.go_back()) {
                Ok(()) => {
                    crate::update::restart_when_closed();
                    host.platform.close_window();
                }
                Err(why) => host.ui.set_text(NAMES.note, &format!("Storvald could not go back: {why}")),
            },
            Handler::OpenAbout => host.nav.go(AboutPage),
            Handler::GoBack => host.nav.back(),
        }
    }
}
