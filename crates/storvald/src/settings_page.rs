//! Settings page: what the person sets for every project. Opened from Home, and
//! from a project that Storvald's updates can come from.
//! Picture: `ui/settings_page.gogo`.

use std::borrow::Cow;

use turbodot::prelude::*;

use crate::AppState;
use crate::about_page::AboutPage;
use crate::home_page::project_name;
use crate::needed::{self, Needed};
use crate::on_off_switch;
use crate::settings::UpdatesFrom;
use crate::ui::settings_page::{Handler, NAMES, PAGE, Updates};
use crate::zoom_levels::{WheelStep, ZoomLevels, ZoomPart, in_percent, next_level};

/// Settings page. Each pick is written into `AppState::settings` at once.
#[derive(Default)]
pub struct SettingsPage {
    /// The zoom levels as the page says them. `None` before it does.
    zoom_shown: Option<ZoomLevels>,
    /// The wheel's step as the page says it. `None` before it does.
    wheel_step_shown: Option<WheelStep>,
}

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

    /// Says how large each part shows, when a level is another than the page
    /// says: the wheel zooms the tabs while this page is open.
    fn show_zoom(&mut self, host: &mut Host<AppState>) {
        let levels: ZoomLevels = host.app.settings.zoom;
        if self.zoom_shown.replace(levels) == Some(levels) {
            return;
        }
        let rows: Vec<Item> = ZoomPart::ALL.into_iter().enumerate().map(|(at, part)| {
            let (level, (least, most)): (f32, (f32, f32)) = (levels.of(part), part.ends());
            Item::Record(vec![("at".to_string(), ItemValue::Int(at as i64)), ("title".to_string(), ItemValue::Str(part.title().to_string())), ("percent".to_string(), ItemValue::Str(in_percent(level))), ("is_smallest".to_string(), ItemValue::Bool(level <= least)), ("is_largest".to_string(), ItemValue::Bool(level >= most))])
        }).collect();
        host.ui.set_items(NAMES.zooms, &rows).expect("each part once");
    }

    /// Zooms the part in the row `row` to the level that `next` gives for it
    /// and the one it has.
    fn zoom(&mut self, host: &mut Host<AppState>, row: usize, next: impl Fn(ZoomPart, f32) -> f32) {
        let part: ZoomPart = ZoomPart::ALL[row];
        let level: f32 = next(part, host.app.settings.zoom.of(part));
        host.app.set_zoom(part, level);
        let kept: Result<(), String> = host.app.write_zoom();
        self.show_zoom(host);
        SettingsPage::say(host, kept);
    }

    /// Says how much a notch of the wheel zooms, when it is another than the
    /// page says.
    fn show_wheel_step(&mut self, host: &mut Host<AppState>) {
        let step: WheelStep = host.app.settings.zoom_wheel_step;
        if self.wheel_step_shown.replace(step) == Some(step) {
            return;
        }
        host.ui.set_text(NAMES.wheel_step, &format!("{}%", step.percent()));
        host.ui.runtime.set_state(NAMES.smaller_step, turbodot::gogo::runtime::DISABLED, step.smaller().is_none());
        host.ui.runtime.set_state(NAMES.larger_step, turbodot::gogo::runtime::DISABLED, step.larger().is_none());
    }

    /// Keeps `step` as the wheel's. `None`: there is none further that way.
    fn set_wheel_step(&mut self, host: &mut Host<AppState>, step: Option<WheelStep>) {
        let Some(step) = step else { return };
        let kept: Result<(), String> = host.app.set_zoom_wheel_step(step);
        self.show_wheel_step(host);
        SettingsPage::say(host, kept);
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
        on_off_switch::turn(host.ui, &NAMES.folder_names, shows_folder_names);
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
        self.show_zoom(host);
        self.show_wheel_step(host);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        self.show_zoom(host);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::FolderNamesTurnedOff(is_off) => {
                let kept: Result<(), String> = host.app.set_folder_names_in_tabs(!is_off);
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
            Handler::ZoomedOut(row) => self.zoom(host, row, |part, level| next_level(part, level, false)),
            Handler::ZoomReset(row) => self.zoom(host, row, |_, _| 1.0),
            Handler::ZoomedIn(row) => self.zoom(host, row, |part, level| next_level(part, level, true)),
            Handler::WheelStepLowered => self.set_wheel_step(host, host.app.settings.zoom_wheel_step.smaller()),
            Handler::WheelStepReset => self.set_wheel_step(host, Some(WheelStep::default())),
            Handler::WheelStepRaised => self.set_wheel_step(host, host.app.settings.zoom_wheel_step.larger()),
            Handler::OpenAbout => host.nav.go(AboutPage),
            Handler::GoBack => host.nav.back(),
        }
    }
}
