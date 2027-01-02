//! Storvald's first tab, "Home": a menu at the left, the recent projects
//! at the right, and stars flying at the reader behind both. Picture:
//! `ui/home_page.gogo`.
//!
//! The window shows it under its strip of tabs (`shell_page`). A
//! project opened here gets a tab of its own there.

use std::path::{Path, PathBuf};

use turbodot::gogo::runtime::HOVERED;
use turbodot::gogo::{Color_Straight_Srgb_4xU8_RGBA, Draw};
use turbodot::prelude::*;

use crate::AppState;
use crate::cannot::cannot;
use crate::needed::{self, Needed};
use crate::new_project::ProjectKind;
use crate::new_project_page::NewProjectPage;
use crate::project_mark;
use crate::settings::Settings;
use crate::shell_page::ShellPage;
use crate::settings_page::SettingsPage;
use crate::ui::home_page::{Handler, NAMES, PAGE};

/// How many stars the page draws.
pub const STAR_COUNT: usize = 520;

/// How far a star comes toward the reader in a second, as a part of the
/// way from the far end to the reader.
const APPROACH_PER_SEC: f32 = 0.16;

/// Depth at which a star has passed the reader and starts again far off.
const NEAREST_DEPTH: f32 = 0.05;

/// Title of the folder dialog "Open Existing" opens.
pub const OPEN_EXISTING_TITLE: &str = "Open a project's folder";

/// What the page says under its menu after a project was opened, after
/// the project's name, when no window's page is there to show the
/// project in a tab (Home alone, as a test of this page has it).
///
/// Needed because a folder picked with nothing said would look as if
/// nothing happened.
pub const OPENED_NOTE: &str = "is first among the recent projects.";

/// What the page says, after the folder's path, when a recent project's
/// folder is not there.
pub const GONE_NOTE: &str = "cannot be found: the folder was moved or deleted, or its drive is not connected.";

/// How long "Undo" shows after the X on a recent project. "Open Existing"
/// brings the project back after that.
pub const UNDO_SHOWS_SEC: f32 = 10.0;

/// Storvald's music, carried inside the program: it plays, again and
/// again, while the music switch is on, on every page.
pub static MUSIC: Music = Music::new("System Active", crate::ui::assets::music::STORVALD_SYSTEM_ACTIVE_GOOD).with_volume(0.5);

/// One star. `x` and `y`: its place across and down, -1 to 1 from the
/// middle of a screen that is far away. `depth`: 1 far away, near 0 at
/// the reader.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Star {
    x: f32,
    y: f32,
    depth: f32,
}

/// A project the person took off the recent ones, while "Undo" puts it back.
struct Removed {
    folder: PathBuf,
    /// Where it was in the list, from 0.
    place: usize,
    /// Its tab was open, and closed with the X.
    had_tab: bool,
    /// How long "Undo" still shows.
    left_sec: f32,
}

/// Home page: its stars, the side of its music switch, and what "Undo" puts
/// back.
pub struct HomePage {
    stars: Vec<Star>,
    /// Last number the page's own row of numbers gave (`next_unit`).
    random: u32,
    /// Side of the music switch.
    pub is_music_on: bool,
    /// `None`: "Undo" does not show.
    removed: Option<Removed>,
}

impl Default for HomePage {
    /// Page with its stars spread over every depth, the same at each
    /// start: a test and a picture of the page find each star where the
    /// run before had it.
    fn default() -> HomePage {
        let mut page: HomePage = HomePage { stars: Vec::with_capacity(STAR_COUNT), random: 0x9E37_79B9, is_music_on: false, removed: None };
        for _ in 0..STAR_COUNT {
            let depth: f32 = NEAREST_DEPTH + page.next_unit() * (1.0 - NEAREST_DEPTH);
            let star: Star = page.new_star(depth);
            page.stars.push(star);
        }
        page
    }
}

impl HomePage {
    /// Next number of the page's own row, from 0 up to 1.
    ///
    /// Needed in place of a crate of random numbers: the stars need
    /// numbers that look scattered, the same at every start, and
    /// nothing more (xorshift, 32 bits).
    fn next_unit(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Star at `depth`, at a place of its own.
    fn new_star(&mut self, depth: f32) -> Star {
        Star { x: self.next_unit() * 2.0 - 1.0, y: self.next_unit() * 2.0 - 1.0, depth }
    }

    /// Brings every star `dt_sec` seconds nearer. A star that passed the
    /// reader starts again far away, at a new place.
    fn fly(&mut self, dt_sec: f32) {
        for at in 0..self.stars.len() {
            let depth: f32 = self.stars[at].depth - APPROACH_PER_SEC * dt_sec;
            self.stars[at] = if depth < NEAREST_DEPTH { self.new_star(1.0) } else { Star { depth, ..self.stars[at] } };
        }
    }

    /// Writes the recent projects into the list at the right, the last
    /// one opened first: each with the mark of its tab, its folder's name and
    /// its path.
    fn show_recent_projects(&self, host: &mut Host<AppState>) {
        let rows: Vec<Item> = host
            .app
            .settings
            .recent_projects
            .iter()
            .map(|folder| {
                let name: String = project_name(folder);
                Item::Record(vec![
                    ("letter".to_string(), ItemValue::Str(project_mark::letter_of(&name))),
                    ("color".to_string(), ItemValue::Color(project_mark::color_of(&name))),
                    ("name".to_string(), ItemValue::Str(name)),
                    ("path".to_string(), ItemValue::Str(folder.display().to_string())),
                ])
            })
            .collect();
        host.ui.set_items(NAMES.projects, &rows).expect("each recent project has a path of its own");
    }

    /// Opens the project in `folder`: puts it first among the recent
    /// projects, keeps that, and has the window show it in a tab of its
    /// own, picked. A folder that is not there is said to be gone, and
    /// the list stays.
    ///
    /// Gotcha: with no window's page (Home alone), the project is
    /// listed and the page says so under its menu.
    fn open_project(&mut self, host: &mut Host<AppState>, folder: PathBuf) {
        if !folder.is_dir() {
            host.ui.set_text(NAMES.note, &format!("{} {GONE_NOTE}", folder.display()));
            return;
        }
        self.drop_undo(host);
        let name: String = project_name(&folder);
        let kept: Result<(), String> = host.app.open_project(folder.clone());
        self.show_recent_projects(host);
        let is_in_a_tab: bool = host.with_page::<ShellPage>(|shell, shell_host| shell.show_project(shell_host, &folder));
        let note: String = match (is_in_a_tab, kept) {
            (true, Ok(())) => String::new(),
            (false, Ok(())) => format!("{name} {OPENED_NOTE}"),
            (true, Err(why)) => cannot("save the list of recent projects", why),
            (false, Err(why)) => format!("{name} {OPENED_NOTE} {}", cannot("save the list of recent projects", why)),
        };
        host.ui.set_text(NAMES.note, &note);
    }

    /// Takes the project in `folder` off the recent ones, and closes its tab.
    /// "Undo" shows over the boxes for a while, for this project alone.
    ///
    /// One with a file that cannot be saved stays in the list, and its tab shows
    /// that file.
    fn remove_recent(&mut self, host: &mut Host<AppState>, folder: PathBuf) {
        let Some(place) = host.app.settings.recent_projects.iter().position(|recent| *recent == folder) else { return };
        let had_tab: bool = host.app.tabs.project(&folder).is_some();
        let mut is_closed: bool = true;
        host.with_page::<ShellPage>(|shell, host| is_closed = shell.close_project(host, &folder));
        if !is_closed {
            return;
        }
        let kept: Result<(), String> = host.app.forget_recent_project(&folder);
        self.removed = Some(Removed { folder, place, had_tab, left_sec: UNDO_SHOWS_SEC });
        host.ui.set_visible(NAMES.removed, true);
        self.show_changed_list(host, kept);
    }

    /// Puts the project taken off last back where it was in the list, and opens
    /// its tab again if it had one. Home stays in view.
    fn undo_remove(&mut self, host: &mut Host<AppState>) {
        let Some(Removed { folder, place, had_tab, .. }) = self.removed.take() else { return };
        if had_tab {
            host.with_page::<ShellPage>(|shell, host| shell.open_again(host, &folder));
        }
        let kept: Result<(), String> = host.app.put_back_recent_project(folder, place);
        host.ui.set_visible(NAMES.removed, false);
        self.show_changed_list(host, kept);
    }

    /// Shows the list, and under the menu why it could not be saved.
    fn show_changed_list(&self, host: &mut Host<AppState>, kept: Result<(), String>) {
        self.show_recent_projects(host);
        host.ui.set_text(NAMES.note, &kept.map_or_else(|why| cannot("save the list of recent projects", why), |()| String::new()));
    }

    /// Takes "Undo" away: the project stays off the list.
    fn drop_undo(&mut self, host: &mut Host<AppState>) {
        if self.removed.take().is_some() {
            host.ui.set_visible(NAMES.removed, false);
        }
    }

    /// Takes "Undo" away once its time is over. That stands still while the
    /// mouse or the keyboard is on it, so it never goes as the person reaches
    /// it.
    fn follow_undo(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        let Some(removed) = &mut self.removed else { return };
        let undo: NodeId = NAMES.undo_remove;
        if host.ui.runtime.has(undo, HOVERED) || host.ui.input.focused() == Some(undo) {
            return;
        }
        removed.left_sec -= dt_sec;
        if removed.left_sec <= 0.0 {
            self.drop_undo(host);
        }
    }

    /// Opens the page of a new game or app. It goes where the last one did,
    /// else beside the project opened last.
    fn open_new_project(host: &mut Host<AppState>, kind: ProjectKind) {
        let settings: &Settings = &host.app.settings;
        let beside_last = || settings.recent_projects.first().and_then(|last| last.parent()).map(Path::to_path_buf);
        let place: Option<PathBuf> = settings.new_projects_in.clone().or_else(beside_last);
        host.nav.go(NewProjectPage::new(kind, place));
    }

    /// Says under the menu that Git is missing. The window's page calls it when
    /// a look ended.
    pub fn show_needed(host: &mut Host<AppState>) {
        needed::show_line(host, NAMES.needed, &[Needed::Git]);
    }

    /// Where the stars are: across, down and depth of each. For a test.
    pub fn star_places(&self) -> Vec<(f32, f32, f32)> {
        self.stars.iter().map(|star| (star.x, star.y, star.depth)).collect()
    }
}

/// A project's name: its folder's own name, the whole path for a
/// folder with none (a drive).
pub(crate) fn project_name(folder: &Path) -> String {
    folder.file_name().map_or_else(|| folder.display().to_string(), |name| name.to_string_lossy().into_owned())
}

impl Page<AppState> for HomePage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Puts the music switch on the side it was left on, and starts the
    /// music when that side is on.
    ///
    /// Gotcha: a switch left on slides to that side as the page opens:
    /// gogo glides a value code writes, also before the first frame.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        self.is_music_on = host.app.settings.is_music_on;
        host.ui.set_checked(NAMES.music.root, self.is_music_on);
        if self.is_music_on {
            host.sound.play_music(MUSIC);
        }
    }

    /// The recent projects too: a new one may have been made in a page over
    /// this one.
    fn show(&mut self, host: &mut Host<AppState>) {
        self.drop_undo(host);
        self.show_recent_projects(host);
        host.ui.set_text(NAMES.note, "");
        HomePage::show_needed(host);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::NewGame => HomePage::open_new_project(host, ProjectKind::Game),
            Handler::NewApp => HomePage::open_new_project(host, ProjectKind::App),
            // The answer comes to `folder_picked`, in a later frame.
            Handler::OpenExisting => host.platform.pick_folder(OPEN_EXISTING_TITLE),
            Handler::Settings => SettingsPage::show_in_window(host),
            Handler::NeededGot => needed::get(host, &[Needed::Git]),
            Handler::NeededLookedFor => host.app.look_for_needed(true),
            Handler::MusicChanged(is_on) => {
                self.is_music_on = is_on;
                if is_on {
                    host.sound.play_music(MUSIC);
                } else {
                    host.sound.stop_music();
                }
                let note: String = match host.app.set_music_on(is_on) {
                    Ok(()) => String::new(),
                    Err(why) => cannot("save this setting", why),
                };
                host.ui.set_text(NAMES.note, &note);
            }
            // A row's key is its project's path.
            Handler::OpenRecent(ItemKey::Str(path)) => self.open_project(host, PathBuf::from(path)),
            Handler::RemoveRecent(ItemKey::Str(path)) => self.remove_recent(host, PathBuf::from(path)),
            Handler::UndoRemove => self.undo_remove(host),
            Handler::OpenRecent(ItemKey::Int(_)) | Handler::RemoveRecent(ItemKey::Int(_)) => {}
        }
    }

    /// The folder the dialog of "Open Existing" was closed with: a project to
    /// open. `None`: the dialog was closed with no folder, and nothing
    /// changes.
    fn folder_picked(&mut self, host: &mut Host<AppState>, folder: Option<PathBuf>) {
        if let Some(folder) = folder {
            self.open_project(host, folder);
        }
    }

    /// Moves the stars, asks for them to be drawn again, and counts how long
    /// "Undo" still shows. TurboDot calls it only while the page is drawn:
    /// under a page that covers the window the stars stand still.
    fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        self.fly(dt_sec);
        self.follow_undo(host, dt_sec);
        host.ui.surface_changed(NAMES.stars);
    }

    /// Stars move all the time the page is drawn. TurboDot asks only
    /// then.
    fn needs_frames(&self, _app: &AppState) -> bool {
        true
    }

    /// One dot a star, where a camera looking at the middle of the
    /// Surface sees it: a star's place divided by its depth, so a near
    /// star is far from the middle, bigger and brighter.
    fn draw_surface(&self, _app: &AppState, _surface: CommandSurface, out: &mut SurfaceCommands) {
        let (width, height): (f32, f32) = (out.width().0, out.height().0);
        let reach: f32 = width.max(height) * 0.5;
        for star in &self.stars {
            let (x, y): (f32, f32) = (width * 0.5 + star.x / star.depth * reach, height * 0.5 + star.y / star.depth * reach);
            if x < 0.0 || y < 0.0 || x > width || y > height {
                continue;
            }
            let nearness: f32 = 1.0 - star.depth;
            let size: f32 = 1.2 + nearness * nearness * 4.3;
            let alpha: u8 = (95.0 + nearness * 160.0) as u8;
            out.draw(Draw::Circle {
                rect: RectEpx::new(x - size * 0.5, y - size * 0.5, size, size),
                color: Color_Straight_Srgb_4xU8_RGBA([0xDC, 0xE6, 0xFF, alpha]),
                border: Epx(0.0),
                border_color: Color_Straight_Srgb_4xU8_RGBA::TRANSPARENT,
            });
        }
    }
}
