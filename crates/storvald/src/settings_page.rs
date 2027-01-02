//! Settings page: what the person sets for every project. Opened from Home, and
//! from a project that Storvald's updates can come from.
//! Picture: `ui/settings_page.gogo`.

use std::borrow::Cow;
use std::path::PathBuf;

use turbodot::gogo::Key;
use turbodot::prelude::*;

use crate::AppState;
use crate::about_page::AboutPage;
use crate::cannot::cannot;
use crate::home_page::project_name;
use crate::key_folder;
use crate::needed::{self, Needed};
use crate::project_page::ProjectPage;
use crate::settings::{Accent, Background, GogoPreview, Settings, TabStyle, UpdatesFrom};
use crate::settings_window_page::SettingsWindowPage;
use crate::shell_page::ShellPage;
use crate::ui::settings_page::{AccentColor, Background as BackgroundPick, FileTabs, GogoPreview as PreviewPick, Handler, NAMES, PAGE, ProjectTabs, Updates, ZoomsSlot};
use crate::zoom_parts;

/// Title of the folder dialog "Signing keys" opens.
pub const KEY_FOLDER_TITLE: &str = "Select folder for signing keys";

/// The window Settings shows in (`SettingsPage::show_in_window`).
pub const SETTINGS_WINDOW: WindowName = WindowName::new("settings");

/// The Settings window's first size: its settings in one column.
const WINDOW_SIZE: SizeEpx = SizeEpx { w: Epx(600.0), h: Epx(720.0) };

/// Settings page. Each pick is written into `AppState::settings` at once.
#[derive(Default)]
pub struct SettingsPage {
    /// The zoom levels as the page says them. `None` before it does.
    zoom_shown: Option<ZoomLevels>,
    /// The wheel's step as the page says it. `None` before it does.
    wheel_step_shown: Option<WheelStep>,
    /// The percent the person types now, in place of the one its button says.
    typing: Option<PercentOf>,
    /// The box that gets the keyboard at the next layout: it shows from then on.
    keyboard_due: Option<NodeId>,
}

/// Whose percent it is.
#[derive(Clone, Copy, Debug)]
enum PercentOf {
    /// The part of Storvald in this row of the zoom levels.
    Part(usize),
    WheelStep,
}

impl PercentOf {
    /// The button that says it, and the field to type another.
    fn boxes(self, host: &Host<AppState>) -> (NodeId, NodeId) {
        match self {
            PercentOf::Part(row) => {
                let row: ZoomsSlot = NAMES.zooms.at(host.ui.rows(NAMES.zooms)[row]);
                (row.percent, row.typed_percent)
            }
            PercentOf::WheelStep => (NAMES.wheel_step, NAMES.typed_step),
        }
    }
}

impl SettingsPage {
    /// Shows Settings in a window of its own, over the window of the page
    /// that asks. Open already, it comes to the front.
    ///
    /// Needed in a window: a setting shows in every tab at once, and the
    /// person watches it change the tab they work in.
    pub fn show_in_window(host: &mut Host<AppState>) {
        let options: WindowOptions = WindowOptions { title: "Settings".to_string(), size: WINDOW_SIZE, stays_over: StaysOver::Opener, remembers_place: true, held_at: None };
        host.nav.show_window(SETTINGS_WINDOW, options, SettingsWindowPage::default);
    }

    /// Says under the settings why one was not kept, or nothing.
    fn say(host: &mut Host<AppState>, kept: Result<(), String>) {
        let note: String = kept.err().map(|why| cannot("save this setting", why)).unwrap_or_default();
        host.ui.set_text(NAMES.note, &note);
    }

    /// Changes how Storvald looks with `change`, and shows it in every window.
    fn set_look(host: &mut Host<AppState>, change: impl FnOnce(&mut Settings)) {
        let kept: Result<(), String> = host.app.set_look(change);
        host.with_page(|_: &mut ShellPage, host| ShellPage::show_look(host));
        host.with_every_page(|project: &mut ProjectPage, host| project.show_tab_style(host));
        SettingsPage::say(host, kept);
    }

    /// Says under "Gogo UI preview" what the picked one does.
    fn show_gogo_preview(host: &mut Host<AppState>) {
        let about: &str = match host.app.settings.gogo_preview {
            GogoPreview::OnForFileOpen => "A .gogo file you open shows its preview. A file that Pick in Run live opens shows its text only",
            GogoPreview::On => "Every .gogo file you open shows its preview",
            GogoPreview::Off => "A .gogo file shows its preview after you press Preview over the file",
        };
        host.ui.set_text(NAMES.gogo_preview_about, about);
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
        let levels: &ZoomLevels = &host.app.settings.zoom;
        if self.zoom_shown.as_ref() == Some(levels) {
            return;
        }
        let rows: Vec<Item> = zoom_parts::ALL.into_iter().enumerate().map(|(at, (part, title))| {
            let (level, (least, most)): (f32, (f32, f32)) = (levels.of(part), part.ends());
            Item::Record(vec![("at".to_string(), ItemValue::Int(at as i64)), ("title".to_string(), ItemValue::Str(title.to_string())), ("percent".to_string(), ItemValue::Str(percent_of(level))), ("is_as_designed".to_string(), ItemValue::Bool(level == 1.0)), ("is_smallest".to_string(), ItemValue::Bool(level <= least)), ("is_largest".to_string(), ItemValue::Bool(level >= most))])
        }).collect();
        self.zoom_shown = Some(levels.clone());
        host.ui.set_items(NAMES.zooms, &rows).expect("each part once");
    }

    /// Zooms the part in the row `row` to the level that `next` gives for it
    /// and the one it has.
    fn zoom(&mut self, host: &mut Host<AppState>, row: usize, next: impl Fn(ZoomPart, f32) -> f32) {
        let (part, _): (ZoomPart, _) = zoom_parts::ALL[row];
        let level: f32 = next(part, host.app.settings.zoom.of(part));
        host.app.set_zoom(part, level);
        let kept: Result<(), String> = host.app.write_zoom();
        self.show_zoom(host);
        SettingsPage::say(host, kept);
    }

    /// Puts the field for the percent of `of` in the place of its button, with the
    /// percent selected: the next key typed takes its place.
    fn begin_typing(&mut self, host: &mut Host<AppState>, of: PercentOf) {
        self.end_typing(host);
        let (button, field): (NodeId, NodeId) = of.boxes(host);
        let percent: String = host.ui.text_of(button).unwrap_or_default().to_string();
        host.ui.set_text(field, &percent);
        host.ui.set_visible(field, true);
        host.ui.set_visible(button, false);
        (self.typing, self.keyboard_due) = (Some(of), Some(field));
    }

    /// Takes the percent that was typed, or one as near to it as there is, and
    /// puts the button back, with the keyboard when the field still had it.
    /// Letters that say no percent change nothing.
    fn end_typing(&mut self, host: &mut Host<AppState>) {
        let Some(of) = self.typing.take() else { return };
        let (button, field): (NodeId, NodeId) = of.boxes(host);
        let percent: Option<f32> = host.ui.text_of(field).and_then(percent_typed);
        host.ui.set_visible(button, true);
        host.ui.set_visible(field, false);
        if host.ui.input.focused() == Some(field) {
            self.keyboard_due = Some(button);
        }
        let Some(percent) = percent else { return };
        match of {
            PercentOf::Part(row) => self.zoom(host, row, |part, _| {
                let (least, most): (f32, f32) = part.ends();
                (percent / 100.0).clamp(least, most)
            }),
            // Below 0 is 0 as a `u32`, and `of_percent` takes that for the least.
            PercentOf::WheelStep => self.set_wheel_step(host, Some(WheelStep::of_percent(percent as u32))),
        }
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
        host.ui.runtime.set_state(NAMES.reset_step, turbodot::gogo::runtime::DISABLED, step == WheelStep::default());
    }

    /// Keeps `step` as the wheel's. `None`: there is none further that way.
    fn set_wheel_step(&mut self, host: &mut Host<AppState>, step: Option<WheelStep>) {
        let Some(step) = step else { return };
        let kept: Result<(), String> = host.app.set_zoom_wheel_step(step);
        self.show_wheel_step(host);
        SettingsPage::say(host, kept);
    }

    /// Says where the person keeps their signing keys, or what such a folder is
    /// for. Read each time: Claude keeps one too (`storvald key-folder`).
    fn show_key_folder(host: &mut Host<AppState>) {
        let folder: Option<PathBuf> = host.app.data_folder.as_deref().and_then(key_folder::read);
        let about: Cow<'static, str> = match &folder {
            Some(folder) => folder.display().to_string().into(),
            None => "The updates of your apps are signed with a key. Keep it where reinstalling this PC doesn't delete it".into(),
        };
        host.ui.set_text(NAMES.keys_about, &about);
        host.ui.set_text(NAMES.pick_key_folder, if folder.is_some() { "Change" } else { "Select folder" });
    }

    /// Says under "Updates" that the picked one needs Rust. The window's page
    /// calls it when a look for what Storvald needs ended.
    pub fn show_needed(host: &mut Host<AppState>) {
        needed::show_line(host, NAMES.needed, needed_for(host.app.updates_from()));
    }
}

/// `108%`, for the level 1.0816.
fn percent_of(level: f32) -> String {
    format!("{:.0}%", level * 100.0)
}

/// The percent that `typed` says, whole: 130 for `130`, `130 %` and `129.8%`.
/// `None`: it says none.
fn percent_typed(typed: &str) -> Option<f32> {
    let number: f32 = typed.trim().trim_end_matches('%').trim_end().replace(',', ".").parse().ok()?;
    number.is_finite().then(|| number.round())
}

/// What updates from `from` need on the PC.
fn needed_for(from: UpdatesFrom) -> &'static [Needed] {
    if from == UpdatesFrom::LocalBuild { &[Needed::RustForStorvald] } else { &[] }
}

impl Page<AppState> for SettingsPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Shows each setting as it is kept.
    fn show(&mut self, host: &mut Host<AppState>) {
        let shows_folder_names: bool = host.app.settings.shows_folder_names_in_tabs;
        host.ui.set_checked(NAMES.folder_names.root, shows_folder_names);
        let preview: PreviewPick = match host.app.settings.gogo_preview {
            GogoPreview::OnForFileOpen => PreviewPick::PreviewOnForFileOpen,
            GogoPreview::On => PreviewPick::PreviewOn,
            GogoPreview::Off => PreviewPick::PreviewOff,
        };
        host.ui.runtime.pick(NAMES.gogo_preview, preview);
        SettingsPage::show_gogo_preview(host);
        let settings: &Settings = &host.app.settings;
        host.ui.runtime.pick(NAMES.background, match settings.background {
            Background::DarkGray => BackgroundPick::DarkGray,
            Background::Darker => BackgroundPick::Darker,
        });
        host.ui.runtime.pick(NAMES.accent_color, match settings.accent {
            Accent::Blue => AccentColor::Blue,
            Accent::Purple => AccentColor::Purple,
            Accent::Pink => AccentColor::Pink,
            Accent::Red => AccentColor::Red,
            Accent::Orange => AccentColor::Orange,
            Accent::Green => AccentColor::Green,
            Accent::Teal => AccentColor::Teal,
            Accent::Gray => AccentColor::Gray,
        });
        host.ui.runtime.pick(NAMES.project_tabs, match settings.project_tabs {
            TabStyle::Subtle => ProjectTabs::ProjectTabsSubtle,
            TabStyle::Accent => ProjectTabs::ProjectTabsAccent,
        });
        host.ui.runtime.pick(NAMES.file_tabs, match settings.file_tabs {
            TabStyle::Subtle => FileTabs::FileTabsSubtle,
            TabStyle::Accent => FileTabs::FileTabsAccent,
        });
        let picked: Updates = match host.app.updates_from() {
            UpdatesFrom::Stable => Updates::Stable,
            UpdatesFrom::PreRelease => Updates::PreRelease,
            UpdatesFrom::LocalBuild => Updates::LocalBuild,
            UpdatesFrom::Off => Updates::Off,
        };
        host.ui.runtime.pick(NAMES.updates, picked);
        SettingsPage::show_updates(host);
        SettingsPage::show_key_folder(host);
        self.show_zoom(host);
        self.show_wheel_step(host);
    }

    /// The folder the person picked for their signing keys. Closed with none,
    /// nothing changes.
    fn folder_picked(&mut self, host: &mut Host<AppState>, folder: Option<PathBuf>) {
        let Some((folder, data_folder)) = folder.zip(host.app.data_folder.clone()) else { return };
        let kept: Result<(), String> = key_folder::keep(&data_folder, &folder);
        SettingsPage::show_key_folder(host);
        SettingsPage::say(host, kept);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        self.show_zoom(host);
        // The person went on to something else: what they typed counts.
        if let Some(of) = self.typing.filter(|_| self.keyboard_due.is_none())
            && host.ui.input.focused() != Some(of.boxes(host).1)
        {
            self.end_typing(host);
        }
    }

    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        if let Some(node) = self.keyboard_due.take() {
            host.focus(node);
            // In a field: the percent in it. Nothing for a button.
            host.ui.select_all();
        }
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::FolderNamesChanged(is_on) => {
                let kept: Result<(), String> = host.app.set_folder_names_in_tabs(is_on);
                host.with_every_page(|project: &mut ProjectPage, host| project.show_folder_names(host));
                SettingsPage::say(host, kept);
            }
            Handler::BackgroundPicked(picked) => SettingsPage::set_look(host, |settings| {
                settings.background = match picked {
                    BackgroundPick::DarkGray => Background::DarkGray,
                    BackgroundPick::Darker => Background::Darker,
                }
            }),
            Handler::AccentPicked(picked) => SettingsPage::set_look(host, |settings| {
                settings.accent = match picked {
                    AccentColor::Blue => Accent::Blue,
                    AccentColor::Purple => Accent::Purple,
                    AccentColor::Pink => Accent::Pink,
                    AccentColor::Red => Accent::Red,
                    AccentColor::Orange => Accent::Orange,
                    AccentColor::Green => Accent::Green,
                    AccentColor::Teal => Accent::Teal,
                    AccentColor::Gray => Accent::Gray,
                }
            }),
            Handler::ProjectTabsPicked(picked) => SettingsPage::set_look(host, |settings| {
                settings.project_tabs = match picked {
                    ProjectTabs::ProjectTabsSubtle => TabStyle::Subtle,
                    ProjectTabs::ProjectTabsAccent => TabStyle::Accent,
                }
            }),
            Handler::FileTabsPicked(picked) => SettingsPage::set_look(host, |settings| {
                settings.file_tabs = match picked {
                    FileTabs::FileTabsSubtle => TabStyle::Subtle,
                    FileTabs::FileTabsAccent => TabStyle::Accent,
                }
            }),
            Handler::GogoPreviewPicked(picked) => {
                let preview: GogoPreview = match picked {
                    PreviewPick::PreviewOnForFileOpen => GogoPreview::OnForFileOpen,
                    PreviewPick::PreviewOn => GogoPreview::On,
                    PreviewPick::PreviewOff => GogoPreview::Off,
                };
                let kept: Result<(), String> = host.app.set_gogo_preview(preview);
                SettingsPage::show_gogo_preview(host);
                SettingsPage::say(host, kept);
            }
            Handler::KeyFolderAsked => host.platform.pick_folder(KEY_FOLDER_TITLE),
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
            Handler::NeededGot => needed::get(host, needed_for(host.app.updates_from())),
            Handler::NeededLookedFor => host.app.look_for_needed(true),
            Handler::ZoomedOut(row) => self.zoom(host, row, ZoomPart::smaller),
            Handler::PercentPressed(row) => self.begin_typing(host, PercentOf::Part(row)),
            Handler::WheelStepPressed => self.begin_typing(host, PercentOf::WheelStep),
            Handler::PercentTyped(_) | Handler::WheelStepTyped => self.end_typing(host),
            // Enter on the percent as it was: no other `change` comes.
            Handler::PercentKey(_) | Handler::WheelStepKey => {
                if matches!(event.kind, EventKind::Key { key: Key::Enter, .. }) {
                    self.end_typing(host);
                }
            }
            Handler::ZoomReset(row) => self.zoom(host, row, |_, _| 1.0),
            Handler::ZoomedIn(row) => self.zoom(host, row, ZoomPart::larger),
            Handler::WheelStepLowered => self.set_wheel_step(host, host.app.settings.zoom_wheel_step.smaller()),
            Handler::WheelStepReset => self.set_wheel_step(host, Some(WheelStep::default())),
            Handler::WheelStepRaised => self.set_wheel_step(host, host.app.settings.zoom_wheel_step.larger()),
            Handler::OpenAbout => host.nav.go(AboutPage),
        }
    }
}
