//! Settings page: what the person sets for every project. Opened from Home, and
//! from a project that Storvald's updates can come from.
//! Picture: `ui/settings_page.gogo`.

use std::borrow::Cow;

use turbodot::prelude::*;

use crate::AppState;
use crate::about_page::AboutPage;
use crate::home_page::project_name;
use crate::needed::{self, Needed};
use crate::settings::UpdatesFrom;
use crate::ui::settings_page::{Handler, NAMES, PAGE, Updates};

/// Settings page. Holds nothing of its own: each pick is written into
/// `AppState::settings` at once.
#[derive(Default)]
pub struct SettingsPage;

impl SettingsPage {
    /// Says under the settings why one was not kept, or nothing.
    fn say(host: &mut Host<AppState>, kept: Result<(), String>) {
        let note: String = kept.err().map(|why| format!("Storvald could not keep this setting for the next start: {why}")).unwrap_or_default();
        host.ui.set_text(NAMES.note, &note);
    }

    /// Says under "Updates" what the picked one does.
    fn show_updates(host: &mut Host<AppState>) {
        let from: UpdatesFrom = host.app.updates_from();
        let about: Cow<'static, str> = match (from, &host.app.own_sources) {
            (UpdatesFrom::Stable, _) => "Get each new version of Storvald".into(),
            (UpdatesFrom::PreRelease, _) => "Get each new build, before it is released".into(),
            (UpdatesFrom::LocalBuild, Some(folder)) => format!("Build Storvald from the project {}", project_name(folder)).into(),
            (UpdatesFrom::LocalBuild, None) => "Open Storvald's sources as a project, and each change to them is built".into(),
            (UpdatesFrom::Off, _) => "Stay on this version".into(),
        };
        host.ui.set_text(NAMES.updates_about, &about);
        let is_elsewhere: bool = host.app.own_sources.is_some() && from != UpdatesFrom::LocalBuild;
        host.ui.set_visible(NAMES.sources_open, is_elsewhere);
        SettingsPage::show_needed(host);
    }

    /// Says under "Updates" that the picked one needs Rust. The window's page
    /// calls it when a look for what Storvald needs ended.
    pub fn show_needed(host: &mut Host<AppState>) {
        needed::show_line(host, NAMES.needed, needed_for(host.app.updates_from()));
    }
}

/// What updates from `from` need on the PC.
fn needed_for(from: UpdatesFrom) -> &'static [Needed] {
    if from == UpdatesFrom::LocalBuild { &[Needed::Rust] } else { &[] }
}

impl Page<AppState> for SettingsPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Shows each setting as it is kept, and "Go back" while there is a
    /// version to go back to. At each time the page comes into view: it may
    /// be open in two tabs, and a setting picked in one is kept for both.
    fn show(&mut self, host: &mut Host<AppState>) {
        let shows_folder_names: bool = host.app.settings.shows_folder_names_in_tabs;
        host.ui.set_value(NAMES.folder_names.root, if shows_folder_names { 1.0 } else { 0.0 });
        host.ui.set_checked(NAMES.folder_names.root, shows_folder_names);
        let picked: Updates = match host.app.updates_from() {
            UpdatesFrom::Stable => Updates::Stable,
            UpdatesFrom::PreRelease => Updates::PreRelease,
            UpdatesFrom::LocalBuild => Updates::LocalBuild,
            UpdatesFrom::Off => Updates::Off,
        };
        host.ui.runtime.pick(NAMES.updates, picked);
        SettingsPage::show_updates(host);
        let has_version_before: bool = host.app.own_program.as_ref().is_some_and(|own| own.has_version_before());
        host.ui.set_visible(NAMES.go_back, has_version_before);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::FolderNamesChanged(is_on) => {
                let kept: Result<(), String> = host.app.set_folder_names_in_tabs(is_on);
                SettingsPage::say(host, kept);
            }
            Handler::UpdatesPicked(picked) => {
                let from: UpdatesFrom = match picked {
                    Updates::Stable => UpdatesFrom::Stable,
                    Updates::PreRelease => UpdatesFrom::PreRelease,
                    Updates::LocalBuild => UpdatesFrom::LocalBuild,
                    Updates::Off => UpdatesFrom::Off,
                };
                let kept: Result<(), String> = host.app.set_updates_from(from);
                SettingsPage::show_updates(host);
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
            Handler::NeededGot => needed::get(host, needed_for(host.app.updates_from())),
            Handler::NeededLookedFor => host.app.look_for_needed(true),
            Handler::OpenAbout => host.nav.go(AboutPage),
            Handler::GoBack => host.nav.back(),
        }
    }
}
