//! Storvald's window: its title bar, with the tabs and the window's own
//! buttons, and the picked tab's page under it. Home is the first tab and
//! never closes; each open project has a tab after it. Picture:
//! `ui/shell_page.gogo`.
//!
//! The box under the strip keeps a page a tab (`Nav::show_child_page`):
//! a tab picked again is as it was left, and the page of a tab that
//! does not show costs no frame. Home's stars stand still while a
//! project's tab shows. A page that a tab's page opens, Settings from Home,
//! opens in the box too and belongs to that tab: a press on the picked tab
//! goes back from it, as its Back button does.
//!
//! The window's X asks first while Claude or a command is at work, or what was
//! typed in a file cannot be saved (`at_work`): a question over the page,
//! which a second press on the X answers with yes, and a pick of a tab with
//! no.
//!
//! With Storvald's own sources open as a project, the title bar says what
//! their build does (`own_build`). For a new version from GitHub it has a
//! button that opens what changed in it (`what_changed_page`). A press on
//! Update puts the new program in place (`update`) and closes the window as
//! the X does, asking the same question; the new program then opens it again
//! as it was left.
//!
//! At the first start after a crash a line under the title bar says so, and
//! opens the note the crash left (`crash_page`).

use std::path::{Path, PathBuf};

use turbodot::gogo::{Diagnostic, Key, Mods};
use turbodot::gogo::reload::{Refused, Why};
use turbodot::ChildPageBoxId;
use turbodot::prelude::*;

use crate::AppState;
use crate::at_work::{AtWork, unsaved_in_words};
use crate::crash_page::CrashPage;
use crate::go_to_page::{GO_TO_KEY, GoToPage, is_go_to_key};
use crate::home_page::{HomePage, MUSIC, project_name};
use crate::new_project_page::NewProjectPage;
use crate::open_tabs::{OpenProject, OpenTabs, TabsWindowId};
use crate::own_build::{BuildLook, PAGE_FILES};
use crate::project_page::ProjectPage;
use crate::settings_page::SettingsPage;
use crate::system_set::{SETS, write_rules_again};
use crate::tabs_window_page::{HELD_AT, TabsWindowPage};
use crate::ui::shell_page::{Handler, NAMES, PAGE, Tab};
use crate::what_changed_page::WhatChangedPage;
use crate::zoom_parts;

/// Key the box under the strip keeps Home's page under. A project's
/// page is kept under its folder's path, which is text: no path is this
/// number.
const HOME_KEY: i64 = 0;

/// The window's page. What it shows is all in the program's state (the
/// open projects) and in its strip (the picked tab), but for its question.
pub struct ShellPage {
    /// The question before the window closes, while it shows.
    question: Option<Question>,
    /// The window closes for an update: Update was pressed, and nothing
    /// said no since.
    is_update_asked: bool,
    /// The version of Storvald's rules and skills at the last frame
    /// (`Sets::version`). `None` before the first.
    set_version: Option<u64>,
    /// The page file of Storvald's own that this window cannot show.
    not_shown: Option<Refused>,
    /// gogo's own sources changed since this program was built, as the build
    /// last said (`BuildLook::is_gogo_changed`): what this program calls a
    /// mistake in a page file may be a word the new gogo knows.
    is_gogo_changed: bool,
    /// The Ctrl+P box shows over Home, or over what was opened from there.
    shows_go_to: bool,
    tabs_zoom: PageZoom,
}

impl Default for ShellPage {
    fn default() -> ShellPage {
        ShellPage { question: None, is_update_asked: false, set_version: None, not_shown: None, is_gogo_changed: false, shows_go_to: false, tabs_zoom: PageZoom::new(zoom_parts::TABS) }
    }
}

/// What the Update button says for a new program with `changes` files changed.
fn update_words(changes: usize) -> String {
    format!("Update: {} built", in_changes(changes))
}

/// The one thing the title bar shows of a new version of Storvald.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BuildStep {
    Nothing,
    /// One is built, or will be as soon as Claude has ended its turn.
    Building,
    /// The sources have an error: a press opens it.
    Error,
    /// Files changed, and nothing is built until the person presses Build.
    Build,
    /// One waits for a press on Update.
    Update,
}

impl BuildStep {
    /// The step of Storvald's own build. The first that holds, so the newest
    /// change wins over the program that waits already.
    fn of(look: &BuildLook, is_auto: bool, has_page_error: bool) -> BuildStep {
        if look.is_building {
            BuildStep::Building
        } else if look.failed.is_some() || has_page_error {
            BuildStep::Error
        } else if look.changes > 0 && !is_auto {
            BuildStep::Build
        } else if look.ready.is_some() {
            BuildStep::Update
        } else {
            BuildStep::Nothing
        }
    }
}

/// `count` changed files, as the person reads them: `3 changes`.
fn in_changes(count: usize) -> String {
    format!("{count} {}", if count == 1 { "change" } else { "changes" })
}

/// The file the first error of `not_shown` is in, a widget's own among them,
/// and its line.
fn file_with_error(not_shown: &Refused) -> (&str, u32) {
    let error: Option<&Diagnostic> = if let Why::Errors(errors) = &not_shown.why { errors.first() } else { None };
    (error.map(|error| error.file.as_str()).filter(|file| !file.is_empty()).unwrap_or(&not_shown.file), error.map_or(1, |error| error.line))
}

/// The question whether to close over what is at work.
struct Question {
    /// It showed in this frame: "Keep open" takes the keyboard after the
    /// layout that shows it.
    is_focus_due: bool,
}

impl ShellPage {
    /// Hands the strip a tab for each open project of this window, in the
    /// order they were opened, then shows the picked tab's page.
    fn show_tabs(&self, host: &mut Host<AppState>) {
        let rows: Vec<Item> = host.app.tabs.in_window(TabsWindowId::FIRST).map(|project| Item::Record(vec![("path".to_string(), ItemValue::Str(project.folder.display().to_string())), ("name".to_string(), ItemValue::Str(project_name(&project.folder)))])).collect();
        host.ui.set_items(NAMES.projects, &rows).expect("each open project has a path of its own");
        self.show_picked_tabs_page(host);
    }

    /// Shows the picked tab's page in the box under the strip: Home's
    /// page, or the page of the picked project. The box keeps a page a
    /// tab, those of the other tabs too (`make_pages_behind`).
    fn show_picked_tabs_page(&self, host: &mut Host<AppState>) {
        match host.ui.picked_tab(NAMES.tabs) {
            Some(Tab::Project(ItemKey::Str(path))) => {
                let folder: PathBuf = PathBuf::from(&path);
                let left: OpenProject = host.app.tabs.project(&folder).cloned().unwrap_or_else(|| OpenProject::new(folder.clone()));
                host.app.tabs.picked = Some(folder);
                host.nav.show_child_page(NAMES.content, path, move || ProjectPage::new(left));
            }
            _ => {
                host.app.tabs.picked = None;
                host.nav.show_child_page(NAMES.content, HOME_KEY, HomePage::default);
            }
        }
    }

    /// Shows the Ctrl+P box, over Home or what was opened from there.
    pub(crate) fn open_go_to(&mut self, host: &mut Host<AppState>) {
        self.shows_go_to = true;
        host.nav.show_child_page(NAMES.go_to, GO_TO_KEY, || GoToPage::new(None));
        host.ui.set_visible(NAMES.go_to, true);
    }

    /// Hides the Ctrl+P box. Returns false when it does not show.
    pub(crate) fn close_go_to(&mut self, host: &mut Host<AppState>) -> bool {
        let shows: bool = std::mem::take(&mut self.shows_go_to);
        if shows {
            host.ui.set_visible(NAMES.go_to, false);
            host.nav.close_child_page(NAMES.go_to, GO_TO_KEY);
        }
        shows
    }

    /// Opens the file at `path` of the project in `of`, which the person took
    /// in the Ctrl+P box, and closes the box: where the file is open, else in
    /// its own project.
    pub(crate) fn go_to_found(&mut self, host: &mut Host<AppState>, of: &Path, path: &str) {
        self.close_go_to(host);
        let (shown_in, pane): (PathBuf, String) = ProjectPage::where_open(host, of, path).unwrap_or_else(|| (of.to_path_buf(), path.to_string()));
        self.show_project(host, &shown_in);
        ProjectPage::with_project_page(host, &shown_in, |page, host| page.open_in_tree(host, pane));
    }

    /// Shows the project in `folder` in its tab, picked, with nothing opened
    /// over it: a new tab after the others, or the tab the project has
    /// already. Home calls it
    /// when a project is opened, after the program's state has listed
    /// it (`AppState::open_project`).
    ///
    /// A project whose tab is in another window shows there, and that window
    /// comes to the front.
    pub fn show_project(&mut self, host: &mut Host<AppState>, folder: &Path) {
        let window: TabsWindowId = host.app.tabs.project(folder).map(|project| project.window).unwrap_or_default();
        if window != TabsWindowId::FIRST {
            host.with_every_page(|tabs: &mut TabsWindowPage, host| {
                if tabs.window() == window {
                    tabs.show_project(host, folder);
                }
            });
            // The window is open: it comes to the front, and nothing is made.
            let own_box: ChildPageBoxId = host.child_page_box_id(NAMES.content);
            TabsWindowPage::open(host, window, own_box, folder, None);
            return;
        }
        self.close_go_to(host);
        // Picked before its tab is there: the strip picks it when the
        // tab comes with the list.
        host.ui.pick_tab(NAMES.tabs, &Tab::Project(ItemKey::Str(folder.display().to_string())));
        self.show_tabs(host);
        host.nav.back_to_first(NAMES.content);
    }
}

impl ShellPage {
    /// Moves the tab of the project in `folder` out into a window of its own,
    /// with its page as it is: its files, its terminals, its chats.
    /// `held_at`: as `TabsWindowPage::open` takes it.
    ///
    /// Does nothing for a project that has no tab in this window.
    pub fn move_project_into_new_window(&mut self, host: &mut Host<AppState>, folder: &Path, held_at: Option<PointEpx>) {
        // Where one window alone shows, the tab stays: its window would open
        // as a page over this one.
        if host.device.shows_one_window() || host.app.tabs.project(folder).is_none_or(|project| project.window != TabsWindowId::FIRST) {
            return;
        }
        let Some(window) = host.app.move_project_into_new_window(folder) else { return };
        let own_box: ChildPageBoxId = host.child_page_box_id(NAMES.content);
        TabsWindowPage::open(host, window, own_box, folder, held_at);
        // The strip loses the tab and picks the one before it.
        self.show_tabs(host);
    }

    /// Takes the tabs of window `from`, which the person let go at `at` of
    /// this window: over the strip, the tabs go into it where the pointer
    /// is, with their pages, the tab that showed there shows here, and
    /// window `from` closes. Anywhere else, nothing happens.
    fn take_dropped_window(&mut self, host: &mut Host<AppState>, from: TabsWindowId, at: PointEpx) {
        let Some(place) = place_of_drop(host.ui, NAMES.title_bar, &host.ui.rows(NAMES.projects), at) else { return };
        let Some(from_box) = TabsWindowPage::page_box_of(host, from) else { return };
        let picked: Option<PathBuf> = host.app.tabs.picked_in(from).map(Path::to_path_buf);
        let folders: Vec<PathBuf> = host.app.move_projects_into(from, TabsWindowId::FIRST, place);
        for folder in &folders {
            host.nav.move_child_page_here(NAMES.content, from_box, folder.display().to_string());
        }
        if let Some(shown) = picked.as_ref().or(folders.first()) {
            host.ui.pick_tab(NAMES.tabs, &Tab::Project(ItemKey::Str(shown.display().to_string())));
        }
        self.show_tabs(host);
        host.nav.close_window(&from.name());
    }

    /// Takes the tabs of the projects in `folders` back from a window that
    /// closes, with their pages, which box `from` keeps. The tab picked here
    /// stays picked.
    ///
    /// The program's state must say already that the tabs are in this window
    /// (`OpenTabs::give_back_to_first`).
    pub fn take_back(&mut self, host: &mut Host<AppState>, from: ChildPageBoxId, folders: &[PathBuf]) {
        for folder in folders {
            host.nav.move_child_page_here(NAMES.content, from, folder.display().to_string());
        }
        self.show_tabs(host);
    }
}

/// Where in a strip the tabs of a window dropped at `at` go: before the
/// first of `tabs`, the strip's tabs of projects, whose middle is right of
/// `at`. `bar`: the title bar the strip is in.
///
/// Returns `None` when `at` is not over `bar`: a window let go anywhere else
/// stays a window.
pub(crate) fn place_of_drop(ui: &PageUi, bar: NodeId, tabs: &[NodeId], at: PointEpx) -> Option<usize> {
    let layout = ui.layout()?;
    layout.rect(bar).contains(at).then(|| tabs.iter().filter(|tab| layout.rect(**tab).center().x < at.x).count())
}

/// Shows where in a strip the tabs of a window go while the pointer holds
/// that window at `at`: a line between two of `tabs`, the tabs of projects
/// in `strip` (`place_of_drop` says which place a drop takes). `None`, or a
/// point off `bar`, the title bar the strip is in: no line.
///
/// Needed because the held window covers the strip: the person sees where
/// its tab lands before letting go.
///
/// Returns whether a drop at `at` goes into the strip.
pub(crate) fn show_place_of_drop(ui: &mut PageUi, bar: NodeId, strip: NodeId, tabs: &[NodeId], at: Option<PointEpx>) -> bool {
    let over: Option<PointEpx> = at.filter(|at| place_of_drop(ui, bar, tabs, *at).is_some());
    ui.show_drop_line(strip, tabs, over);
    over.is_some()
}

/// Makes the page of each project of `window` whose tab is not picked, in the
/// box `content` of the page that calls. Each is asleep until its tab is
/// picked, but for the panes of it that lie in windows of their own.
///
/// Needed at a start, before the picked tab's page shows in that box: a pane
/// lies wherever the person put it, in a window of its own or among another
/// project's panes, and shows whichever tab is picked.
pub(crate) fn make_pages_behind(host: &mut Host<AppState>, content: NodeId, window: TabsWindowId) {
    let tabs: &OpenTabs = &host.app.tabs;
    let behind: Vec<OpenProject> = tabs.in_window(window).filter(|project| !tabs.is_picked(&project.folder)).cloned().collect();
    for left in behind {
        host.nav.show_child_page(content, left.folder.display().to_string(), move || ProjectPage::new(left));
    }
}

/// Closes the tab of the project in `path`, whose page box `content` of the
/// page that calls keeps: the project leaves the open ones, and its page goes
/// with its tab. How its page is now is kept: opened again, the project shows
/// as it did.
///
/// What was typed in it is saved first, also while another tab is picked: a
/// file of it may lie in that one's page, and one of another project in its
/// own.
///
/// Returns false, with nothing closed, for a project with a file that cannot
/// be saved.
fn close_project_tab(host: &mut Host<AppState>, content: NodeId, path: &str) -> bool {
    let mut is_all_saved: bool = true;
    ProjectPage::with_project_page(host, Path::new(path), |project, host| is_all_saved = project.save_files(host));
    if !is_all_saved || host.app.unsaved_in(Path::new(path)).next().is_some() {
        return false;
    }
    ProjectPage::with_project_page(host, Path::new(path), |project, host| project.keep(host));
    host.app.close_project(Path::new(path));
    // Storvald's own sources; nothing for any other project.
    host.files.stop_watching(path);
    host.nav.close_child_page(content, path.to_string());
    true
}

impl ShellPage {
    /// Saves what was typed in the project whose tab shows. The others' files
    /// were saved when their tabs were left; one that could not be is among
    /// `AppState::unsaved_files` still.
    fn save_shown_project(host: &mut Host<AppState>) {
        host.with_child_page(NAMES.content, |project: &mut ProjectPage, host| {
            project.save_files(host);
        });
    }

    /// Hides the question, and the window stays as it was.
    fn keep_open(&mut self, host: &mut Host<AppState>) {
        self.question = None;
        self.is_update_asked = false;
        host.ui.set_visible(NAMES.closing, false);
        host.with_child_page(NAMES.content, |page: &mut ProjectPage, host| page.take_keyboard(host));
    }
}

impl ShellPage {
    /// Shows in the title bar one thing at a time (`BuildStep`) of Storvald's
    /// own build, or that a new version from GitHub waits (`update`)
    /// and that it says what changed. With its own build: the project it is
    /// of, and whether it starts by itself.
    fn show_updates(&self, host: &mut Host<AppState>) {
        let look: BuildLook = host.app.own_build.as_ref().map(|build| build.look()).unwrap_or_default();
        let from_github: Option<turbodot::updates::NewVersion> = host.app.update_check.as_ref().and_then(|check| check.ready());
        let is_auto: bool = host.app.settings.is_auto_build_on;
        let step: BuildStep = if from_github.is_some() { BuildStep::Update } else { BuildStep::of(&look, is_auto, self.page_with_error().is_some()) };
        host.ui.set_visible(NAMES.building, step == BuildStep::Building);
        host.ui.set_text(NAMES.building, if look.is_waiting_for_claude { "Building (waiting for Claude)…" } else { "Building…" });
        host.ui.set_visible(NAMES.build_error, step == BuildStep::Error);
        host.ui.set_text(NAMES.build_error, "Build error");
        host.ui.set_visible(NAMES.build, step == BuildStep::Build);
        host.ui.set_text(NAMES.build, &format!("Build {}", in_changes(look.changes)));
        host.ui.set_visible(NAMES.update, step == BuildStep::Update);
        host.ui.set_text(NAMES.update, &look.ready.map_or_else(|| "Update".to_string(), update_words));
        host.ui.set_visible(NAMES.what_changed, from_github.as_ref().is_some_and(|ready| ready.changes.is_some()));
        let local: Option<String> = host.app.own_build.as_ref().map(|build| format!("Local build: {}", project_name(&build.folder)));
        host.ui.set_visible(NAMES.local_build, local.is_some());
        host.ui.set_text(NAMES.local_build, local.as_deref().unwrap_or_default());
        host.ui.set_visible(NAMES.auto_build_row, local.is_some());
        host.ui.set_checked(NAMES.auto_build.root, is_auto);
    }

    /// The page file of Storvald's own with a mistake in it, with its line.
    /// `None`: there is none, or the window waits for a build to show it.
    fn page_with_error(&self) -> Option<(&str, u32)> {
        self.not_shown.as_ref().filter(|not_shown| !self.waits_for_build(not_shown)).map(file_with_error)
    }

    /// Whether the page file `not_shown` is one for the build: its change
    /// shows once the program is built again (`Refused::needs_build`), or
    /// this program can no longer say that it has a mistake
    /// (`is_gogo_changed`), and the build says it.
    ///
    /// Needed because "Build error" over a page file with a word of a newer
    /// gogo never went away: no save of a right file clears it, and a press
    /// on it opened the file and built nothing.
    fn waits_for_build(&self, not_shown: &Refused) -> bool {
        not_shown.needs_build() || self.is_gogo_changed
    }

    /// Takes what the window knows of a saved page file of Storvald's own it
    /// cannot show: one with a mistake is an error of the build, any other
    /// asks for a build.
    fn follow_page_file_not_shown(&mut self, host: &mut Host<AppState>) {
        if host.files.page_file_not_shown() == self.not_shown.as_ref() {
            return;
        }
        self.not_shown = host.files.page_file_not_shown().cloned();
        self.have_page_built(host);
        self.show_updates(host);
    }

    /// Has Storvald's own build count the page file the window shows only
    /// once it is built.
    fn have_page_built(&self, host: &Host<AppState>) {
        if let Some(build) = &host.app.own_build {
            build.page_waits(self.not_shown.as_ref().filter(|not_shown| self.waits_for_build(not_shown)).map(|not_shown| &*not_shown.file));
        }
    }

    /// Shows the error the title bar tells of, in the project of Storvald's
    /// own sources: the page file at its line, or a terminal that builds.
    fn open_build_error(&mut self, host: &mut Host<AppState>) {
        let Some((file, line)) = self.page_with_error().map(|(file, line)| (file.to_string(), line)) else { return self.open_own_build(host) };
        let Some(folder) = host.app.own_build.as_ref().map(|build| build.folder.clone()) else { return };
        self.show_project(host, &folder);
        host.with_child_page(NAMES.content, |project: &mut ProjectPage, host| project.open_at(host, format!("{PAGE_FILES}/{file}"), line));
    }

    /// Puts the new program in this one's place, and has it start once the
    /// window has closed.
    ///
    /// Returns whether it is in place. When not, the title bar says why, and
    /// the window stays.
    fn swap_in(&mut self, host: &mut Host<AppState>) -> bool {
        self.is_update_asked = false;
        let Some(own) = host.app.own_program.clone() else { return false };
        match own.swap_in() {
            Ok(()) => {
                turbodot::updates::restart_when_closed();
                true
            }
            Err(why) => {
                log::warn!("STORVALD_UPDATE the new version is not in place: {why}");
                host.ui.set_visible(NAMES.update, false);
                host.ui.set_text(NAMES.build_error, "Update failed");
                host.ui.set_visible(NAMES.build_error, true);
                false
            }
        }
    }

    /// Shows the project of Storvald's own sources, with a terminal that builds
    /// them: what went wrong shows there.
    fn open_own_build(&mut self, host: &mut Host<AppState>) {
        let Some(folder) = host.app.own_build.as_ref().map(|build| build.folder.clone()) else { return };
        self.show_project(host, &folder);
        host.with_child_page(NAMES.content, |project: &mut ProjectPage, host| project.open_own_build(host));
    }
}

impl Page<AppState> for ShellPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Shows the tabs of the last run, the same one picked, starts the music
    /// when its switch was left on, and says so when Storvald crashed.
    ///
    /// Needed here for the music: Home, which has the switch, is not made
    /// when the window opens on a project.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        self.tabs_zoom.apply_at_once(host.ui, &host.app.settings.zoom, &[NAMES.tabs.node()]);
        if host.app.settings.is_music_on {
            host.sound.play_music(MUSIC);
        }
        host.ui.set_visible(NAMES.crashed, host.app.crash_note.is_some());
        // Where one window alone shows, every tab is in it.
        if host.device.shows_one_window() {
            for window in host.app.tabs.windows() {
                host.app.give_projects_back(window);
            }
        }
        make_pages_behind(host, NAMES.content, TabsWindowId::FIRST);
        match host.app.tabs.picked.clone() {
            Some(folder) if host.app.tabs.project(&folder).is_some_and(|project| project.window == TabsWindowId::FIRST) => self.show_project(host, &folder),
            _ => self.show_tabs(host),
        }
        // The windows that tabs were moved out into, as the last run left them.
        for window in host.app.tabs.windows() {
            TabsWindowPage::open_kept(host, window);
        }
    }

    /// Asks before the window closes over Claude or a command at work. Changes
    /// that cannot be saved are kept for the next start (`kept_typing`); it asks
    /// over them where they cannot be kept either. A second close, with the
    /// question in view, is a yes.
    fn may_close(&mut self, host: &mut Host<AppState>) -> bool {
        ShellPage::save_shown_project(host);
        // Those in view in the other windows too: they close with this one.
        host.with_every_page(|tabs: &mut TabsWindowPage, host| {
            tabs.with_shown_project(host, |project, host| {
                project.save_files(host);
            });
        });
        // An update stops no program that outlives the restart.
        let at_work: AtWork = if self.is_update_asked && host.app.programs.as_ref().is_some_and(|programs| programs.outlive_a_restart()) { AtWork::default() } else { AtWork::of(host.app) };
        let is_kept: bool = host.app.unsaved_files.is_empty() || host.app.kept_typing.settle();
        if self.question.is_some() || (at_work.is_nothing() && is_kept) {
            return !self.is_update_asked || self.swap_in(host);
        }
        self.question = Some(Question { is_focus_due: true });
        let names: Vec<&str> = host.app.unsaved_files.iter().filter(|_| !is_kept).map(|file| file.path.rsplit(['/', '\\']).next().unwrap_or(&file.path)).collect();
        let work: Vec<String> = [at_work.in_words(), unsaved_in_words(&names)].into_iter().filter(|words| !words.is_empty()).collect();
        host.ui.set_text(NAMES.closing_work, &work.join(" "));
        let ask: &str = match (self.is_update_asked, at_work.claudes > 0) {
            (true, true) => "Update anyway? You can continue the conversation after the restart.",
            (true, false) => "Update anyway?",
            (false, true) => "Close Storvald anyway? You can continue the conversation later.",
            (false, false) => "Close Storvald anyway?",
        };
        host.ui.set_text(NAMES.closing_ask, ask);
        host.ui.set_text(NAMES.close_anyway, if self.is_update_asked { "Update anyway" } else { "Close anyway" });
        host.ui.set_visible(NAMES.closing, true);
        false
    }

    /// A window of tabs let go over this window (`take_dropped_window`).
    fn window_dropped_here(&mut self, host: &mut Host<AppState>, window: &turbodot::WindowName, at: PointEpx) {
        if let Some(from) = host.app.tabs.windows().into_iter().find(|of| of.name() == *window) {
            self.take_dropped_window(host, from, at);
        }
    }

    /// A window of tabs held over this window: the strip shows where its
    /// tabs go when the person lets go.
    fn window_held_here(&mut self, host: &mut Host<AppState>, window: &turbodot::WindowName, at: Option<PointEpx>) -> bool {
        let is_of_tabs: bool = host.app.tabs.windows().into_iter().any(|of| of.name() == *window);
        let tabs: Vec<NodeId> = host.ui.rows(NAMES.projects);
        show_place_of_drop(host.ui, NAMES.title_bar, NAMES.tabs.node(), &tabs, at.filter(|_| is_of_tabs))
    }

    /// Follows Storvald's own sources once they are found among the open
    /// projects, says which programs the PC lacks, shows what the sources'
    /// build, or the look for a new version, did since the last frame, hears
    /// again the chats a keeper ran while Storvald restarted, turns Remote
    /// Control on again where the person left it on, writes the rules again when
    /// another set is in use, and the zoom levels once the wheel rests.
    fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        self.tabs_zoom.apply(host.ui, &host.app.settings.zoom, &[NAMES.tabs.node()]);
        host.app.write_zoom_in_time(dt_sec);
        if let Some(sources) = host.app.follow_found_sources() {
            host.files.watch(&sources);
        }
        let is_stale: bool = std::mem::take(&mut host.app.is_update_look_stale);
        if is_stale {
            self.have_page_built(host);
            host.with_child_page(NAMES.content, |project: &mut ProjectPage, host| project.show_own_sources(host));
            host.with_every_page(|tabs: &mut TabsWindowPage, host| tabs.with_shown_project(host, |project, host| project.show_own_sources(host)));
        }
        self.follow_page_file_not_shown(host);
        // The page in view says what is missing now, the others when they show.
        if host.app.follow_needed() {
            host.with_child_page(NAMES.content, |_: &mut HomePage, host| HomePage::show_needed(host));
            host.with_child_page(NAMES.content, |project: &mut ProjectPage, host| project.show_needed(host));
            host.with_every_page(|tabs: &mut TabsWindowPage, host| tabs.with_shown_project(host, |project, host| project.show_needed(host)));
            host.with_page(|_: &mut SettingsPage, host| SettingsPage::show_needed(host));
            host.with_child_page(NAMES.content, |new: &mut NewProjectPage, host| new.show_needed(host));
        }
        host.app.follow_live_runs();
        let has_news = |news: Option<bool>| news.unwrap_or(false);
        if is_stale | has_news(host.app.own_build.as_ref().map(|build| build.take_news())) | has_news(host.app.update_check.as_ref().map(|check| check.take_news())) {
            // A page file this program called a mistake is the build's from
            // now on, or this program's again with other sources.
            let is_gogo_changed: bool = host.app.own_build.as_ref().is_some_and(|build| build.look().is_gogo_changed);
            if is_gogo_changed != self.is_gogo_changed {
                self.is_gogo_changed = is_gogo_changed;
                self.have_page_built(host);
            }
            self.show_updates(host);
            if let Some(build) = host.app.own_build.as_ref().filter(|build| build.look().was_behind == Some(false)) {
                host.files.follow_page_files_in(build.page_files());
            }
        }
        host.app.hear_kept_chats();
        host.app.turn_remote_control_on();
        // Rules taken from GitHub, or taken back: a session started in an
        // editor gets them too, at its start.
        let set_version: u64 = SETS.version();
        if self.set_version.replace(set_version).is_some_and(|before| before != set_version)
            && let Some(claude_folder) = &host.app.claude_folder
        {
            // An error: Storvald writes them when it starts a session.
            let _ = write_rules_again(claude_folder);
        }
    }

    fn needs_frames(&self, app: &AppState) -> bool {
        app.is_zoom_to_be_written()
    }

    /// Something changed in Storvald's own sources, whichever tab is picked:
    /// they are built (`own_build`), and a page saved shows.
    fn files_changed(&mut self, host: &mut Host<AppState>, changed: &[PathBuf]) {
        if let Some(build) = &host.app.own_build {
            build.changed(changed);
            let pages: PathBuf = build.page_files();
            if changed.iter().any(|path| path.starts_with(&pages)) {
                host.files.follow_page_files_in(pages);
            }
        }
    }

    /// Esc keeps the window open, or closes the Ctrl+P box.
    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        if self.question.is_none() {
            return if self.close_go_to(host) { Back::Stay } else { Back::Leave };
        }
        self.keep_open(host);
        Back::Stay
    }

    /// Ctrl+P: a file of any open project by letters of its name. Asked while
    /// no project shows: the page of one takes the key first.
    fn shortcut(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) -> bool {
        let is_go_to: bool = is_go_to_key(key, mods) && self.question.is_none();
        if is_go_to {
            self.open_go_to(host);
        }
        is_go_to
    }

    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        if let Some(question) = self.question.as_mut().filter(|question| question.is_focus_due) {
            question.is_focus_due = false;
            host.focus(NAMES.keep_open);
        }
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            // The button asks the window to close after this
            // (`action=close`): not for an update.
            Handler::WindowClosed => self.is_update_asked = false,
            // With the question in view: yes.
            Handler::ClosedAnyway if self.is_update_asked => {
                if self.swap_in(host) {
                    host.platform.close_window();
                }
            }
            Handler::ClosedAnyway => host.platform.close_window(),
            Handler::Updated => {
                self.is_update_asked = true;
                host.platform.ask_to_close_window();
            }
            Handler::TabsZoomed => host.app.take_zoom(zoom_parts::TABS, event.kind),
            Handler::BuildErrorOpened => self.open_build_error(host),
            Handler::BuildPressed => {
                if let Some(build) = &host.app.own_build {
                    build.build_now();
                }
            }
            Handler::AutoBuildChanged(is_on) => {
                if let Err(why) = host.app.set_auto_build(is_on) {
                    log::warn!("STORVALD_SETTINGS not written: {why}");
                }
                self.show_updates(host);
            }
            // A second press finds it open.
            Handler::WhatChangedOpened if host.with_child_page(NAMES.content, |_: &mut WhatChangedPage, _| {}) => {}
            Handler::WhatChangedOpened => {
                if let Some(changes) = host.app.update_check.as_ref().and_then(|check| check.ready()).and_then(|ready| ready.changes) {
                    host.nav.open_inside(NAMES.content, WhatChangedPage::new(changes));
                }
            }
            // A second press finds it open.
            Handler::CrashShown if host.with_child_page(NAMES.content, |_: &mut CrashPage, _| {}) => {}
            Handler::CrashShown => host.nav.open_inside(NAMES.content, CrashPage),
            Handler::CrashLineClosed => host.ui.set_visible(NAMES.crashed, false),
            Handler::KeptOpen => self.keep_open(host),
            // A tap on a tab, Ctrl+Tab: the tab is picked already. Who goes to
            // another project goes on working.
            Handler::TabPicked(_) => {
                self.close_go_to(host);
                self.show_picked_tabs_page(host);
                if self.question.is_some() {
                    self.keep_open(host);
                }
            }
            Handler::TabReselected(_) => host.nav.back_to_first(NAMES.content),
            // A tab's own button, Ctrl+W, the mouse's middle button: the
            // project leaves the open ones, and its page goes with its
            // tab. The strip picks the tab before it.
            //
            // One with a file that cannot be saved stays, and shows it.
            Handler::TabClosed(Tab::Project(ItemKey::Str(path))) => {
                if close_project_tab(host, NAMES.content, &path) {
                    self.show_tabs(host);
                } else {
                    let shown_in: PathBuf = ProjectPage::project_with_unsaved(host, Path::new(&path));
                    self.show_project(host, &shown_in);
                    host.with_child_page(NAMES.content, |project: &mut ProjectPage, host| project.show_unsaved(host));
                }
            }
            // Home never closes.
            Handler::TabClosed(_) => {}
            Handler::ProjectMoved(Tab::Project(ItemKey::Str(path)), place) => {
                host.app.move_project(Path::new(&path), place);
                self.show_tabs(host);
            }
            // Home's tab stays the first.
            Handler::ProjectMoved(..) => {}
            // A tab dragged out of the strip gets a window of its own, in the
            // person's hand.
            Handler::TabDraggedOut(Tab::Project(ItemKey::Str(path)), _) => self.move_project_into_new_window(host, Path::new(&path), Some(HELD_AT)),
            Handler::TabDraggedOut(..) => {}
            // "Move into new window" in a tab's menu.
            Handler::TabMovedOut(Tab::Project(ItemKey::Str(path))) => self.move_project_into_new_window(host, Path::new(&path), None),
            Handler::TabMovedOut(_) => {}
        }
    }
}
