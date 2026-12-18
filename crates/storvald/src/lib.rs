//! Storvald: an AI-first creative environment for games and apps.
//!
//! Storvald is in development (<https://github.com/nokola/storvald>). This
//! version is one program, the `storvald` command. Its window has a
//! strip of tabs: Home, and a tab for each open project. Two more pages
//! open over it: the system skills Storvald carries inside it, and what
//! this version is.
//!
//! - [`shell_page`]: the window's page, the tabs and the picked tab's
//!   page under them (`ui/shell_page.gogo`).
//! - [`home_page`]: the first tab's page, a menu over stars
//!   (`ui/home_page.gogo`).
//! - [`project_page`]: a project's page (`ui/project_page.gogo`).
//! - [`file_page`]: an open file in it (`ui/file_page.gogo`).
//! - [`skills`]: the skills, read from the `SKILL.md` files under
//!   `skills/` when the program is built.
//! - [`skills_page`]: the page that lists them (`ui/skills_page.gogo`).
//! - [`about_page`]: the page that says what this version is
//!   (`ui/about_page.gogo`).
//! - [`settings`]: what is kept between runs: the recent projects, the
//!   music switch's side.
//! - [`open_tabs`]: the tabs and how each project's page was left, kept
//!   between runs too.
//! - [`project_files`]: what lies in a project's folder, read on a
//!   thread.
//! - [`ai_files`]: the rules, the memory and the skills an AI agent reads
//!   there.
//! - [`side_rows`]: the rows of a project page's side pane.
//! - [`claude_code`]: Claude Code's sessions, and how one is started.
//! - [`programs`]: the programs beside Storvald's window, `claude` and
//!   terminals, behind one trait.
//! - [`session_watch`]: follows the sessions that run, on a thread.
//! - [`sessions`]: the sessions Storvald started, kept in the project.
//! - [`project_setup`], [`system_set`]: what Storvald writes for Claude
//!   Code, once in a project and for every project.
//! - [`call`]: what a call of the command asks for.
//!
//! Pages run on TurboDot: [`program`] makes them with no window, the
//! command shows that program in one.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use turbodot::{AppHost, IntoPage, Program};

pub mod about_page;
pub mod ai_files;
pub mod call;
pub mod claude_code;
pub mod file_page;
pub mod home_page;
pub mod open_tabs;
pub mod file_icons;
pub mod preview_page;
pub mod programs;
pub mod project_files;
pub mod project_page;
pub mod project_setup;
pub mod session_watch;
pub mod sessions;
pub mod settings;
pub mod shell_page;
pub mod side_rows;
pub mod skills;
pub mod skills_page;
pub mod system_set;
pub mod tracker;

turbodot::built_pages!();

use open_tabs::{OpenProject, OpenTabs};
use programs::Programs;
use session_watch::Wake;
use settings::{Settings, write_whole};
use shell_page::ShellPage;
use skills::Skill;
use turbodot::gogo::SizeEpx;

/// The window's title, and the name of the folder TurboDot keeps this
/// program's files in.
pub const TITLE: &str = "Storvald";

/// Size window opens at, in epx.
pub const WINDOW_SIZE_EPX: SizeEpx = SizeEpx::new(1100.0, 720.0);

/// A terminal Storvald opened, until its program ends.
#[derive(Clone, Debug)]
pub struct OpenTerminal {
    /// The folder of the project it was opened in.
    pub project: PathBuf,
    /// Its program's id.
    pub pid: u32,
    /// What its row says: its program's name.
    pub title: String,
    /// When it was opened (`22:14`).
    pub opened: String,
    /// The folder's name of the session it was opened for (`Session`).
    /// `None`: a terminal of the person's own.
    pub session: Option<String>,
    /// Its program has ended.
    pub has_ended: Arc<AtomicBool>,
}

/// Program-wide state, reached by every page.
pub struct AppState {
    /// System skills this program carries, in list order.
    pub skills: Vec<Skill>,
    /// What is kept between runs: the recent projects, the music
    /// switch's side.
    pub settings: Settings,
    /// The window's tabs, and how each project's page was left.
    ///
    /// Gotcha: a project's page writes how it is here when another tab is
    /// picked, when the window loses the keyboard and when it closes, not
    /// at each scroll.
    pub tabs: OpenTabs,
    /// Folder the files of both are in. `None`: kept nowhere, as in a
    /// test.
    pub data_folder: Option<PathBuf>,
    /// The person's own rules, memory and skills, for every project
    /// (`~/.claude`). `None`: not looked at, as in a test.
    pub claude_folder: Option<PathBuf>,
    /// The programs beside Storvald's window. `None`: there are none, as in
    /// a test; a project's page then has no "Working on" and no Terminals.
    pub programs: Option<Arc<dyn Programs>>,
    /// Has the window draw a frame, from any thread. `None` with no window.
    pub wake: Option<Wake>,
    /// The terminals that are open, of every project.
    ///
    /// Needed here, not in a project's page: they stay open when its tab
    /// closes.
    pub terminals: Vec<OpenTerminal>,
    /// The tabs as their file holds them.
    written_tabs: OpenTabs,
}

impl turbodot::App for AppState {
    /// The window lost the keyboard: how everything was left is written.
    ///
    /// Needed beside `quitting`: a program that is ended by the system's
    /// own end, or by force, gets no other call.
    fn focus_lost(host: &mut AppHost<'_, AppState>) {
        host.app.write_tabs();
    }

    fn quitting(host: &mut AppHost<'_, AppState>) {
        host.app.write_tabs();
    }
}

impl AppState {
    /// Line with this version and count of skills carried.
    pub fn carried_line(&self) -> String {
        let count: usize = self.skills.len();
        format!("storvald {} carries {count} {}", env!("CARGO_PKG_VERSION"), if count == 1 { "skill" } else { "skills" })
    }

    /// Puts `folder` first among the recent projects, lists it among
    /// the open ones (once: a project has one tab), and writes the
    /// settings.
    ///
    /// Returns why the settings could not be written. The lists in
    /// memory are changed either way.
    pub fn open_project(&mut self, folder: PathBuf) -> Result<(), String> {
        if self.tabs.project(&folder).is_none() {
            self.tabs.projects.push(OpenProject::new(folder.clone()));
        }
        self.write_tabs();
        self.settings.note_opened(folder);
        self.write_settings()
    }

    /// Takes `folder` out of the open projects: its tab closes. It
    /// stays among the recent ones.
    pub fn close_project(&mut self, folder: &Path) {
        self.tabs.projects.retain(|open| open.folder != folder);
        self.write_tabs();
    }

    /// The terminals of the project in `folder` that are open.
    pub fn terminals_of<'a>(&'a self, folder: &'a Path) -> impl Iterator<Item = &'a OpenTerminal> {
        self.terminals.iter().filter(move |terminal| terminal.project == folder && !terminal.has_ended.load(Ordering::Relaxed))
    }

    /// Keeps that the project in `folder` is set up for Claude Code, and
    /// whether Claude's memory of it stays outside, when that was asked.
    ///
    /// Returns why the settings could not be written.
    pub fn note_set_up(&mut self, folder: &Path, stays_outside: bool) -> Result<(), String> {
        let lists = [(&mut self.settings.projects_set_up, true), (&mut self.settings.memory_stays_outside, stays_outside)];
        for (list, is_noted) in lists {
            if is_noted && !list.iter().any(|known| known == folder) {
                list.push(folder.to_path_buf());
            }
        }
        self.write_settings()
    }

    /// Puts the tab of `folder` at `place` among the open projects.
    pub fn move_project(&mut self, folder: &Path, place: usize) {
        let projects: &mut Vec<OpenProject> = &mut self.tabs.projects;
        if let Some(from) = projects.iter().position(|open| open.folder == folder) {
            let project: OpenProject = projects.remove(from);
            projects.insert(place.min(projects.len()), project);
            self.write_tabs();
        }
    }

    /// Keeps how a project's page is now, for the next start. Nothing for
    /// a project whose tab is closed.
    pub fn keep_project(&mut self, project: OpenProject) {
        if let Some(kept) = self.tabs.projects.iter_mut().find(|kept| kept.folder == project.folder) {
            *kept = project;
        }
    }

    /// Writes the tabs into their file, when there is one and they are
    /// not what it holds.
    ///
    /// Gotcha: says nothing of a write the OS refuses. Nobody is there to
    /// read it at the close, and the next write tries again.
    fn write_tabs(&mut self) {
        let Some(folder) = &self.data_folder else { return };
        if self.tabs != self.written_tabs && write_whole(&folder.join(open_tabs::FILE_NAME), &self.tabs).is_ok() {
            self.written_tabs = self.tabs.clone();
        }
    }

    /// Keeps the music switch's side and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_music_on(&mut self, is_on: bool) -> Result<(), String> {
        self.settings.is_music_on = is_on;
        self.write_settings()
    }

    /// Keeps the side of the "Entrances" switch over a `.gogo` file's page
    /// and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_preview_entrances(&mut self, plays: bool) -> Result<(), String> {
        self.settings.plays_preview_entrances = plays;
        self.write_settings()
    }

    /// Keeps `look` as how the next preview opened tries its page, for the
    /// next runs too, and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_preview_look(&mut self, look: settings::PreviewLook) -> Result<(), String> {
        self.settings.preview = look;
        self.write_settings()
    }

    /// Keeps `height` as the height of the readout under a `.gogo` file's
    /// page, for every file and the next runs, and writes the settings.
    ///
    /// Returns why the settings could not be written.
    pub fn set_why_panel_height(&mut self, height: u32) -> Result<(), String> {
        self.settings.why_panel_height = Some(height);
        self.write_settings()
    }

    /// Writes the settings into their file, when there is one.
    fn write_settings(&self) -> Result<(), String> {
        match &self.data_folder {
            Some(folder) => self.settings.write(&folder.join(settings::FILE_NAME)),
            None => Ok(()),
        }
    }
}

/// How a program of Storvald's pages starts (`program`).
#[derive(Clone, Default)]
pub struct Start {
    /// True: a debug build with its source folder follows the `.gogo`
    /// files, a save shows in the running window. A test leaves it
    /// false: no page changes under it.
    pub does_follow_page_files: bool,
    /// Folder of what is kept between runs: `settings.json` and
    /// `tabs.json` are read from it, once, and written to it as they
    /// change. `None`: a first start, kept nowhere.
    pub data_folder: Option<PathBuf>,
    /// Folder of the person's own rules, memory and skills
    /// (`settings::claude_folder`). `None`: a project's page lists the
    /// project's alone.
    ///
    /// Needed so a test lists no file of the PC it runs on.
    pub claude_folder: Option<PathBuf>,
    /// The programs beside the window (`programs::OsPrograms`). `None`:
    /// none, so a test starts no program.
    pub programs: Option<Arc<dyn Programs>>,
}

/// Makes Storvald's pages, open on the window's page with the tabs of the
/// last run, with no window. A first start has Home alone.
///
/// Gotcha: reads two small files here, before the first page is made. Of
/// the projects only the picked one is read from the disk, on a thread
/// that works while the window is made.
///
/// Returns why pages cannot show.
pub fn program(start: Start) -> Result<Program<AppState>, String> {
    program_on(ShellPage, start)
}

/// As `program`, open on `first` in place of the window's page.
///
/// Needed by a test of one page: it starts on that page, with no page
/// under it and no slide to wait out.
pub fn program_on<P: IntoPage<AppState, Kind>, Kind>(first: P, start: Start) -> Result<Program<AppState>, String> {
    let settings: Settings = start.data_folder.as_deref().map(|folder| Settings::read(&folder.join(settings::FILE_NAME))).unwrap_or_default();
    let tabs: OpenTabs = start.data_folder.as_deref().map(|folder| OpenTabs::read(&folder.join(open_tabs::FILE_NAME))).unwrap_or_default();
    let app: AppState = AppState { skills: skills::bundled(), settings, written_tabs: tabs.clone(), tabs, data_folder: start.data_folder, claude_folder: start.claude_folder, programs: start.programs, wake: None, terminals: Vec::new() };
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
