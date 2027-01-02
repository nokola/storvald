//! What Storvald keeps between runs (`Settings`): the projects opened,
//! the last one first, the sides of the switches and the zoom levels. One JSON
//! file a person can read, in the user's folder for app data (`data_folder`).
//!
//! Needed so the recent projects are there at the next start.

use std::path::{Path, PathBuf};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use turbodot::{WheelStep, ZoomLevels};

use crate::live_program::LiveProgram;

/// How many recent projects are kept: opening one more forgets the one
/// opened longest ago.
pub const RECENT_PROJECT_LIMIT: usize = 20;

/// The file's name in Storvald's folder for app data.
pub(crate) const FILE_NAME: &str = "settings.json";

/// What Storvald keeps between runs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Folders of the projects opened, the last one opened first, each
    /// once.
    pub recent_projects: Vec<PathBuf>,
    /// The folder the last new project was made in: the next one goes there
    /// too, unless another is picked.
    pub new_projects_in: Option<PathBuf>,
    /// The projects Storvald has set up for Claude Code, once each
    /// (`project_setup`).
    pub projects_set_up: Vec<PathBuf>,
    /// Those whose person said that Claude's memory of them stays outside:
    /// they are not asked again.
    pub memory_stays_outside: Vec<PathBuf>,
    /// The projects that ran live, the last one first, once each: what they need
    /// for that is built as they are opened (`quiet_build`).
    pub projects_run_live: Vec<PathBuf>,
    /// The projects whose "Hot reload" switch is off: cargo builds their program,
    /// and a save does not change it while it runs.
    pub projects_without_hot_reload: Vec<PathBuf>,
    /// Which of its programs runs live, for each project whose person picked one,
    /// the last pick first.
    pub programs_picked: Vec<ProgramPicked>,
    /// Side of the music switch.
    pub is_music_on: bool,
    /// Side of the "Entrances" switch over a `.gogo` file's page: whether
    /// its `on:show` entrances play when it shows and at each save.
    pub plays_preview_entrances: bool,
    /// Whether the tab of an open file says the folder it lies in, beside its
    /// name.
    pub shows_folder_names_in_tabs: bool,
    /// What lies behind text ("Background" in Settings).
    pub background: Background,
    /// The color of buttons, links and what is picked ("Accent color").
    pub accent: Accent,
    /// How the picked tab of a project looks ("Project tabs").
    pub project_tabs: TabStyle,
    /// How the picked tab of a file, a chat or a terminal looks ("File tabs").
    pub file_tabs: TabStyle,
    /// Whether a file's lines fold at the width of its pane ("Wrap"), in every
    /// file; else a long one goes on past its edge.
    pub wraps_lines: bool,
    /// Height of the readout under a `.gogo` file's page (`whyPanel`),
    /// whole epx, as its bar was dragged last; `None`: never dragged, the
    /// height its file writes.
    pub why_panel_height: Option<u32>,
    /// How a `.gogo` file's page is tried, as picked last on a preview's
    /// toolbar: a preview opened next starts so.
    pub preview: PreviewLook,
    /// Whether a `.gogo` file that opens shows its page beside its text
    /// ("Gogo UI preview" in Settings). "Preview" over the file turns it for
    /// that file from then on.
    pub gogo_preview: GogoPreview,
    /// How a program that runs live shows (`live_page`), as picked last on its
    /// tools: the next one starts so.
    pub live: LiveLook,
    /// Whether Storvald builds each change of its own sources by itself, with
    /// updates from "Local build"; else at a press on Build.
    pub is_auto_build_on: bool,
    /// Where updates come from, once picked. `None`: never picked, and
    /// `AppState::updates_from` says.
    pub updates: Option<UpdatesFrom>,
    /// How large each part of Storvald shows.
    pub zoom: ZoomLevels,
    /// How much larger a notch of the wheel with Ctrl makes one of them.
    pub zoom_wheel_step: WheelStep,
}

/// The color behind text, chats and terminals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Background {
    DarkGray,
    #[default]
    Darker,
}

impl Background {
    /// The theme variant of `ui/look.gogo` that has it.
    pub fn theme_variant(self) -> &'static str {
        match self {
            Background::DarkGray => "",
            Background::Darker => "storvald_darker",
        }
    }
}

/// The color of buttons, links and what is picked. Each has its color in
/// `ui/look.gogo` (`$accentPurple`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Accent {
    /// The one Storvald's pages are written in.
    Blue,
    #[default]
    Purple,
    Pink,
    Red,
    Orange,
    Green,
    Teal,
    Gray,
}

/// The upper edge of a picked tab.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TabStyle {
    /// A thin gray light along it.
    #[serde(alias = "light", alias = "light_edge")]
    Subtle,
    /// A bar in the accent color.
    #[serde(alias = "blue_edge")]
    Accent,
}

/// The program of a project that its person picked to run live.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramPicked {
    pub project: PathBuf,
    pub program: LiveProgram,
}

/// Where Storvald's updates come from ("Updates" in Settings).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdatesFrom {
    /// GitHub, each released version.
    Stable,
    /// GitHub, each build whose tests passed.
    PreRelease,
    /// Storvald's own sources, open as a project (`own_build`).
    LocalBuild,
    /// Nowhere.
    Off,
}

impl UpdatesFrom {
    /// The release they come from, by its name on GitHub. `None`: not from
    /// GitHub.
    pub fn release(self) -> Option<&'static str> {
        match self {
            UpdatesFrom::Stable => Some("stable"),
            UpdatesFrom::PreRelease => Some("pre-release"),
            UpdatesFrom::LocalBuild | UpdatesFrom::Off => None,
        }
    }
}

/// A first start's settings: no recent project, the darker background with the
/// purple accent, the music off, a page's entrances playing, as its program plays them, tabs with the files'
/// names alone, lines that do not fold, and Storvald's own sources built at
/// each change.
impl Default for Settings {
    fn default() -> Settings {
        Settings { recent_projects: Vec::new(), new_projects_in: None, projects_set_up: Vec::new(), memory_stays_outside: Vec::new(), projects_run_live: Vec::new(), projects_without_hot_reload: Vec::new(), programs_picked: Vec::new(), is_music_on: false, plays_preview_entrances: true, shows_folder_names_in_tabs: false, background: Background::default(), accent: Accent::default(), project_tabs: TabStyle::Subtle, file_tabs: TabStyle::Accent, wraps_lines: false, why_panel_height: None, preview: PreviewLook::default(), gogo_preview: GogoPreview::default(), live: LiveLook::default(), is_auto_build_on: true, updates: None, zoom: ZoomLevels::default(), zoom_wheel_step: WheelStep::default() }
    }
}

/// How a `.gogo` file's page is tried in its preview: the picks of the
/// preview's toolbar that are no file's own. The arrangement picked is the
/// file's (its names are its own), and Pick is a tool, not a look.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PreviewLook {
    /// The screen the page is laid out on.
    pub size: PreviewSize,
    /// How that screen is held.
    pub orientation: PreviewOrientation,
    /// The size class the page is tried in, by gogo's word for it
    /// (`portraitSmall`); `None`: the class its size has.
    pub screen_class: Option<String>,
    /// How many made-up rows each `repeat` of the page shows: 0, 3 or 10.
    pub sample_rows: usize,
    /// The page's texts are made longer, as other languages make them.
    pub has_longer_texts: bool,
    /// The theme variant picked (`dark`), shown when a file has it;
    /// `None`: the page's own.
    pub variant: Option<String>,
    /// Side of the "Reveal" button: whether the boxes that the caret's line
    /// makes are marked on the page.
    pub reveals_line: bool,
    /// Side of the "Docs" button: whether the docs of the word at the caret
    /// show under the page.
    pub shows_docs: bool,
    /// How high they are, in epx, as the person dragged them last. `None`: as
    /// designed.
    pub docs_height: Option<u32>,
}

/// The pane's own size, upright, 3 rows, the texts as written, the page's
/// own theme, the caret's line shown on the page, the docs under it.
impl Default for PreviewLook {
    fn default() -> PreviewLook {
        PreviewLook { size: PreviewSize::Fill, orientation: PreviewOrientation::Portrait, screen_class: None, sample_rows: 3, has_longer_texts: false, variant: None, reveals_line: true, shows_docs: true, docs_height: None }
    }
}

/// Whether a `.gogo` file that opens shows its page beside its text.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GogoPreview {
    /// It does, but for a file that Run live opens: the program that runs is
    /// beside its text already.
    #[default]
    OnForFileOpen,
    On,
    Off,
}

impl GogoPreview {
    /// Whether a file that opens now shows its page. `is_from_run_live`: Pick
    /// or a link of the live pane opens it.
    pub fn shows(self, is_from_run_live: bool) -> bool {
        match self {
            GogoPreview::OnForFileOpen => !is_from_run_live,
            GogoPreview::On => true,
            GogoPreview::Off => false,
        }
    }
}

/// How a program that runs live shows in its pane. A first one: as large as
/// the pane, with what it prints out of the way, and Storvald's own keys heard
/// over it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct LiveLook {
    pub size: PreviewSize,
    /// How a screen of that size is held.
    pub orientation: PreviewOrientation,
    /// Side of the "Output" button: whether what the program prints shows.
    pub shows_output: bool,
    /// How high that is, in epx, as the person dragged it last. `None`: as
    /// designed.
    pub output_height: Option<u32>,
    /// Side of the "Tests" button: whether the project's tests run too, and
    /// show.
    pub shows_tests: bool,
    /// Side of the "Debug keys" button: whether Ctrl with a click picks a box
    /// of the program while the program has the keyboard. Off, the program
    /// hears Ctrl as every other key.
    pub has_debug_keys: bool,
    /// Side of the "Own window" button: whether the program shows in a window
    /// of its own, not in the pane. The next program that starts does too.
    pub runs_in_own_window: bool,
}

impl Default for LiveLook {
    fn default() -> LiveLook {
        LiveLook { size: PreviewSize::default(), orientation: PreviewOrientation::default(), shows_output: false, output_height: None, shows_tests: false, has_debug_keys: true, runs_in_own_window: false }
    }
}

/// The screen a preview lays a page out on: the pane's own size, or a
/// device's.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewSize {
    #[default]
    Fill,
    Phone,
    /// An older Storvald had a laptop's window too: a tablet on its side, as
    /// that file says it is held. With no name for it here the whole file
    /// would read as a first start.
    #[serde(alias = "window")]
    Tablet,
}

/// How a preview's screen is held.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PreviewOrientation {
    #[default]
    Portrait,
    Landscape,
}

impl Settings {
    /// Reads `file`.
    ///
    /// Returns what the file holds, a first start's settings when there is none
    /// or it holds something else (`read_kept`).
    pub fn read(file: &Path) -> Settings {
        read_kept(file)
    }

    /// Writes the settings into `file` (`write_whole`).
    ///
    /// Returns why the file could not be written, in the OS's words.
    pub fn write(&self, file: &Path) -> Result<(), String> {
        write_whole(file, self)
    }

    /// Puts `folder` first among the recent projects, once, and forgets
    /// the ones past `RECENT_PROJECT_LIMIT`.
    pub fn note_opened(&mut self, folder: PathBuf) {
        put_first(&mut self.recent_projects, folder);
    }

    /// Takes `folder` off the recent projects.
    pub fn forget_recent(&mut self, folder: &Path) {
        self.recent_projects.retain(|recent| recent != folder);
    }

    /// Puts `folder` back among the recent projects at `place`, where it was
    /// before `forget_recent`, or last in a list that is shorter now. One that
    /// is listed again stays where it is.
    pub fn put_back_recent(&mut self, folder: PathBuf, place: usize) {
        if !self.recent_projects.contains(&folder) {
            self.recent_projects.insert(place.min(self.recent_projects.len()), folder);
            self.recent_projects.truncate(RECENT_PROJECT_LIMIT);
        }
    }

    /// The project in `folder` runs live.
    ///
    /// Returns whether that is news.
    pub fn note_run_live(&mut self, folder: &Path) -> bool {
        let is_known: bool = self.projects_run_live.iter().any(|known| known == folder);
        put_first(&mut self.projects_run_live, folder.to_path_buf());
        !is_known
    }

    pub fn has_hot_reload(&self, folder: &Path) -> bool {
        !self.projects_without_hot_reload.iter().any(|known| known == folder)
    }

    pub fn set_hot_reload(&mut self, folder: &Path, is_on: bool) {
        match is_on {
            true => self.projects_without_hot_reload.retain(|known| known != folder),
            false => put_first(&mut self.projects_without_hot_reload, folder.to_path_buf()),
        }
    }

    /// The program of the project in `folder` that its person picked.
    pub fn picked_program(&self, folder: &Path) -> Option<&LiveProgram> {
        self.programs_picked.iter().find(|picked| picked.project == folder).map(|picked| &picked.program)
    }

    pub fn pick_program(&mut self, folder: &Path, program: LiveProgram) {
        self.programs_picked.retain(|picked| picked.project != folder);
        self.programs_picked.insert(0, ProgramPicked { project: folder.to_path_buf(), program });
        self.programs_picked.truncate(RECENT_PROJECT_LIMIT);
    }
}

/// Puts `folder` first among `folders`, once, and forgets those past
/// `RECENT_PROJECT_LIMIT`.
fn put_first(folders: &mut Vec<PathBuf>, folder: PathBuf) {
    folders.retain(|known| *known != folder);
    folders.insert(0, folder);
    folders.truncate(RECENT_PROJECT_LIMIT);
}

/// Writes `what` into `file` as JSON, whole or not at all, making its folder
/// when there is none (`turbodot::write_whole`).
///
/// Returns why the file could not be written, in the OS's words.
pub(crate) fn write_whole(file: &Path, what: &impl Serialize) -> Result<(), String> {
    let json: String = serde_json::to_string_pretty(what).map_err(|e| e.to_string())?;
    turbodot::write_whole(file, json).map_err(|e| format!("{}: {e}", file.display()))
}

/// What `write_whole` kept in `file`; the default when there is no such file.
/// One that says something else is kept as `<its name>.unreadable`, for a
/// person to look at.
///
/// Needed because the next `write_whole` takes the file's place: a file that
/// a power cut left full of zeros, or that a person made a mistake in, was
/// gone with all it had.
pub(crate) fn read_kept<T: DeserializeOwned + Default>(file: &Path) -> T {
    let Ok(json) = std::fs::read(file) else { return T::default() };
    serde_json::from_slice(&json).unwrap_or_else(|_| {
        let mut aside: std::ffi::OsString = file.as_os_str().to_owned();
        aside.push(".unreadable");
        let _ = std::fs::rename(file, aside);
        T::default()
    })
}

/// The folder Storvald keeps its files in between runs: the one TurboDot
/// keeps this program's files in (`turbodot::app_data_dir`:
/// `%LOCALAPPDATA%\Storvald` on Windows).
///
/// A Storvald that runs live has a folder of its own, empty at its first start
/// (`turbodot::live_data_dir`). Needed because it runs in a pane of the Storvald
/// in use: with one folder both would write the open tabs and the settings, and
/// the live one would take over the terminals and chats of the other.
pub fn data_folder() -> PathBuf {
    turbodot::live_data_dir().unwrap_or_else(|| turbodot::app_data_dir(crate::TITLE))
}

/// The folder Claude Code keeps the person's own rules, memory and skills
/// in: the one its variable `CLAUDE_CONFIG_DIR` names, `~/.claude` without.
///
/// Returns `None` when the person has no home folder.
pub fn claude_folder() -> Option<PathBuf> {
    std::env::var_os("CLAUDE_CONFIG_DIR").filter(|folder| !folder.is_empty()).map(PathBuf::from).or_else(|| Some(std::env::home_dir()?.join(".claude")))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::zoom_parts;

    /// A folder of this test's own in the system's temporary folder.
    fn test_folder(name: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_settings_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        folder
    }

    #[test]
    fn settings_written_are_the_settings_read() {
        let folder: PathBuf = test_folder("round");
        let file: PathBuf = folder.join("deeper").join("settings.json");
        let mut zoom: ZoomLevels = ZoomLevels::default();
        zoom.set(zoom_parts::TEXT, 1.331);
        let settings: Settings = Settings { recent_projects: vec![PathBuf::from("C:/games/Moon Lander"), PathBuf::from("D:/apps/notes")], new_projects_in: Some(PathBuf::from("D:/games")), projects_set_up: vec![PathBuf::from("D:/apps/notes")], memory_stays_outside: vec![PathBuf::from("D:/apps/notes")], projects_run_live: vec![PathBuf::from("D:/games/Moon Lander")], projects_without_hot_reload: vec![PathBuf::from("D:/apps/notes")], programs_picked: vec![ProgramPicked { project: PathBuf::from("D:/apps/notes"), program: LiveProgram { folder: PathBuf::from("D:/apps/notes/rust"), name: "notes".to_string() } }], is_music_on: true, plays_preview_entrances: false, shows_folder_names_in_tabs: true, background: Background::DarkGray, accent: Accent::Teal, project_tabs: TabStyle::Accent, file_tabs: TabStyle::Subtle, wraps_lines: true, why_panel_height: Some(260), preview: PreviewLook { size: PreviewSize::Phone, orientation: PreviewOrientation::Landscape, screen_class: Some("landscapeSmall".to_string()), sample_rows: 10, has_longer_texts: true, variant: Some("dark".to_string()), reveals_line: false, shows_docs: false, docs_height: Some(300) }, gogo_preview: GogoPreview::Off, live: LiveLook { size: PreviewSize::Tablet, orientation: PreviewOrientation::Landscape, shows_output: true, output_height: Some(240), shows_tests: true, has_debug_keys: false, runs_in_own_window: true }, is_auto_build_on: false, updates: Some(UpdatesFrom::PreRelease), zoom, zoom_wheel_step: WheelStep::of_percent(5) };
        settings.write(&file).expect("the folder is made and the file written");
        assert_eq!(Settings::read(&file), settings);
        assert!(!file.with_extension("json.new").exists(), "the file beside it took the file's place");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_missing_or_broken_file_reads_as_a_first_start() {
        let folder: PathBuf = test_folder("broken");
        std::fs::create_dir_all(&folder).unwrap();
        assert_eq!(Settings::read(&folder.join("none.json")), Settings::default());
        let broken: PathBuf = folder.join("broken.json");
        std::fs::write(&broken, "{ \"recent_projects\": [").unwrap();
        assert_eq!(Settings::read(&broken), Settings::default());
        assert_eq!((broken.exists(), std::fs::read_to_string(folder.join("broken.json.unreadable")).ok().as_deref()), (false, Some("{ \"recent_projects\": [")), "kept for the person to look at");
        // A file of an older Storvald, with no music switch yet: the
        // switch is off, as at a first start.
        let older: PathBuf = folder.join("older.json");
        std::fs::write(&older, "{ \"recent_projects\": [\"a\"] }").unwrap();
        assert_eq!(Settings::read(&older), Settings { recent_projects: vec![PathBuf::from("a")], ..Settings::default() });
        // One with no "Debug keys" and no "Gogo UI preview" yet: both as at a
        // first start.
        std::fs::write(&older, "{ \"live\": { \"shows_output\": true } }").unwrap();
        assert_eq!(Settings::read(&older), Settings { live: LiveLook { shows_output: true, has_debug_keys: true, ..LiveLook::default() }, gogo_preview: GogoPreview::OnForFileOpen, ..Settings::default() });
        // The tabs' edges by the names an older one has for them.
        for subtle in ["light", "light_edge"] {
            std::fs::write(&older, format!("{{ \"project_tabs\": \"blue_edge\", \"file_tabs\": \"{subtle}\" }}")).unwrap();
            assert_eq!(Settings::read(&older), Settings { project_tabs: TabStyle::Accent, file_tabs: TabStyle::Subtle, ..Settings::default() });
        }
        // A laptop's window picked in an older one: a tablet on its side.
        std::fs::write(&older, "{ \"recent_projects\": [\"a\"], \"preview\": { \"size\": \"window\", \"orientation\": \"landscape\" } }").unwrap();
        let on_its_side: PreviewLook = PreviewLook { size: PreviewSize::Tablet, orientation: PreviewOrientation::Landscape, ..PreviewLook::default() };
        assert_eq!(Settings::read(&older), Settings { recent_projects: vec![PathBuf::from("a")], preview: on_its_side, ..Settings::default() });
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn an_opened_project_is_first_once_and_the_oldest_is_forgotten() {
        let mut settings: Settings = Settings::default();
        settings.note_opened(PathBuf::from("a"));
        settings.note_opened(PathBuf::from("b"));
        settings.note_opened(PathBuf::from("a"));
        assert_eq!(settings.recent_projects, [PathBuf::from("a"), PathBuf::from("b")]);
        for at in 0..RECENT_PROJECT_LIMIT {
            settings.note_opened(PathBuf::from(format!("project {at}")));
        }
        assert_eq!(settings.recent_projects.len(), RECENT_PROJECT_LIMIT);
        assert_eq!(settings.recent_projects[0], PathBuf::from(format!("project {}", RECENT_PROJECT_LIMIT - 1)));
        assert!(!settings.recent_projects.contains(&PathBuf::from("a")), "the oldest is forgotten");
    }
}
