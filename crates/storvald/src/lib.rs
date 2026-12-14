//! Storvald: an AI-first creative environment for games and apps.
//!
//! Storvald is in development (<https://github.com/nokola/storvald>). This
//! version is one program, the `storvald` command, with three pages:
//! Home, the system skills it carries inside it, and what this version
//! is.
//!
//! - [`home_page`]: the first page, a menu over stars
//!   (`ui/home_page.gogo`).
//! - [`skills`]: the skills, read from the `SKILL.md` files under
//!   `skills/` when the program is built.
//! - [`skills_page`]: the page that lists them (`ui/skills_page.gogo`).
//! - [`about_page`]: the page that says what this version is
//!   (`ui/about_page.gogo`).
//! - [`settings`]: what is kept between runs: the recent projects, the
//!   music switch's side.
//! - [`call`]: what a call of the command asks for.
//!
//! Pages run on TurboDot: [`program`] makes them with no window, the
//! command shows that program in one.

use std::path::PathBuf;

use turbodot::{IntoPage, Program};

pub mod about_page;
pub mod call;
pub mod home_page;
pub mod settings;
pub mod skills;
pub mod skills_page;

turbodot::built_pages!();

use home_page::HomePage;
use settings::Settings;
use skills::Skill;
use turbodot::gogo::SizeEpx;

/// The window's title, and the name of the folder TurboDot keeps this
/// program's files in.
pub const TITLE: &str = "Storvald";

/// Size window opens at, in epx.
pub const WINDOW_SIZE_EPX: SizeEpx = SizeEpx::new(1100.0, 720.0);

/// Program-wide state, reached by every page.
pub struct AppState {
    /// System skills this program carries, in list order.
    pub skills: Vec<Skill>,
    /// What is kept between runs: the recent projects, the music
    /// switch's side.
    pub settings: Settings,
    /// File `settings` is kept in. `None`: kept nowhere, as in a test.
    pub settings_file: Option<PathBuf>,
}

/// Program's state has no calls of its own: its pages do all the work.
impl turbodot::App for AppState {}

impl AppState {
    /// Line with this version and count of skills carried.
    pub fn carried_line(&self) -> String {
        let count: usize = self.skills.len();
        format!("storvald {} carries {count} {}", env!("CARGO_PKG_VERSION"), if count == 1 { "skill" } else { "skills" })
    }

    /// Puts `folder` first among the recent projects and writes the
    /// settings.
    ///
    /// Returns why the settings could not be written. The list in
    /// memory is changed either way.
    pub fn open_project(&mut self, folder: PathBuf) -> Result<(), String> {
        self.settings.note_opened(folder);
        self.write_settings()
    }

    /// Keeps the music switch's side and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_music_on(&mut self, is_on: bool) -> Result<(), String> {
        self.settings.is_music_on = is_on;
        self.write_settings()
    }

    /// Writes the settings into their file, when there is one.
    fn write_settings(&self) -> Result<(), String> {
        match &self.settings_file {
            Some(file) => self.settings.write(file),
            None => Ok(()),
        }
    }
}

/// How a program of Storvald's pages starts (`program`).
#[derive(Clone, Debug, Default)]
pub struct Start {
    /// True: a debug build with its source folder follows the `.gogo`
    /// files, a save shows in the running window. A test leaves it
    /// false: no page changes under it.
    pub does_follow_page_files: bool,
    /// File the settings are read from, once, and written to at each
    /// change. `None`: a first start's settings, kept nowhere.
    pub settings_file: Option<PathBuf>,
}

/// Makes Storvald's pages, open on Home, with no window.
///
/// Gotcha: reads the settings' file here, before the first page is
/// made: Home shows the recent projects in its first frame.
///
/// Returns why pages cannot show.
pub fn program(start: Start) -> Result<Program<AppState>, String> {
    program_on(HomePage::default(), start)
}

/// As `program`, open on `first` in place of Home.
///
/// Needed by a test of one page: it starts on that page, with no page
/// under it and no slide to wait out.
pub fn program_on<P: IntoPage<AppState, Kind>, Kind>(first: P, start: Start) -> Result<Program<AppState>, String> {
    let settings: Settings = start.settings_file.as_deref().map(Settings::read).unwrap_or_default();
    let app: AppState = AppState { skills: skills::bundled(), settings, settings_file: start.settings_file };
    let mut program: Program<AppState> = if start.does_follow_page_files { Program::following_page_files(&ui::BUILT, app, first)? } else { Program::new(&ui::BUILT, app, first)? };
    for file in symbol_font_files() {
        if program.add_fallback_font_file(&file) {
            break;
        }
    }
    Ok(program)
}

/// Font files of the operating system that have arrows and other signs,
/// the likeliest first.
///
/// Needed because the skills' texts use signs Roboto does not have ("→"),
/// and each would show as an empty box. On a computer with none of these
/// files the boxes stay.
fn symbol_font_files() -> Vec<PathBuf> {
    let mut files: Vec<PathBuf> = Vec::new();
    if let Some(windows) = std::env::var_os("SystemRoot") {
        files.push(PathBuf::from(windows).join("Fonts").join("seguisym.ttf"));
    }
    files.push(PathBuf::from("/System/Library/Fonts/Apple Symbols.ttf"));
    files.push(PathBuf::from("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf"));
    files
}
