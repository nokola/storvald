//! Storvald's window: Home and each open project, a pane each of one Dock whose
//! tabs lie in the window's title bar. Home is the first tab and never closes.
//! Picture: `ui/shell_page.gogo`.
//!
//! Projects show side by side where the person drags one beside another, and in
//! a window of its own where it is dragged out. The tab's X closes a project
//! whose tab is in the title bar; any other goes back behind Home's tabs
//! (`ShellPage::close_tab`).
//!
//! Each pane has a box that keeps its page: a tab picked again is as it was
//! left, and a page that does not show costs no frame. Home's stars stand still
//! while Home does not show. A page that a tab's page opens, About from Home,
//! opens in the box too and belongs to that tab: a press on the picked tab goes
//! back from it, as its Back button does.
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
//! At the first start after a crash a line at the window's foot says so, and
//! opens the note the crash left (`crash_page`).

use std::path::{Path, PathBuf};

use turbodot::DebugPainting;
use turbodot::gogo::{Diagnostic, Key, Mods};
use turbodot::gogo::reload::{Refused, Why};
use turbodot::prelude::*;

use crate::AppState;
use crate::at_work::{AtWork, unsaved_in_words};
use crate::claude_code::is_in_project;
use crate::crash_page::CrashPage;
use crate::go_to_page::{GO_TO_KEY, GoToPage, is_go_to_key};
use crate::home_page::{HomePage, MUSIC, project_name};
use crate::new_project_page::NewProjectPage;
use crate::open_tabs::OpenProject;
use crate::own_build::{BuildLook, PAGE_FILES};
use crate::project_mark;
use crate::project_page::ProjectPage;
use crate::settings::{Accent, TabStyle};
use crate::settings_page::SettingsPage;
use crate::strip_widths::StripWidths;
use crate::system_set::{SETS, write_rules_again};
use crate::ui::shell_page::{Arrangement, Handler, NAMES, PAGE, Theme, TopPane};
use crate::what_changed_page::WhatChangedPage;
use crate::zoom_parts;

/// The key Home's box keeps its page under. A project's box keeps its page under
/// its folder's path.
const HOME_KEY: i64 = 0;

/// The room between the tabs that fill a strip and the title bar's own buttons:
/// the window is taken by it.
const ROOM_TO_TAKE_WINDOW_EPX: Epx = Epx(48.0);

/// How far under the title bar the Ctrl+P box shows.
const GO_TO_TOP_EPX: Epx = Epx(48.0);

/// How large the projects' tabs show while the zoom of tabs is 100 %, against the
/// sizes `ui/shell_page.gogo` writes. The title bar follows (`fit_title_bar`).
///
/// Needed apart from the zoom: the tabs of files keep their size.
const PROJECT_TABS_SCALE: f32 = 1.08;

/// The pane of an open project.
struct ProjectPane {
    folder: PathBuf,
    pane: NodeId,
    /// Its tab was the picked one of its group at the last look
    /// (`ShellPage::note_shown`).
    is_shown: bool,
    /// Its tab has the ring that says that Claude works
    /// (`ShellPage::follow_claude`).
    has_claude_at_work: bool,
}

/// The window's page. What it shows is all in the program's state (the
/// open projects) and in its Dock (where each tab is), but for its question.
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
    /// The Ctrl+P box of this page shows.
    shows_go_to: bool,
    tabs_zoom: PageZoom,
    /// The panes of the open projects, each with a page in its box.
    panes: Vec<ProjectPane>,
    /// Home's page is made as Home first shows: a start on a project draws no
    /// stars.
    is_home_made: bool,
    /// How high the title bar is: as its strips of tabs are, which Ctrl and the
    /// wheel zoom.
    title_bar_height: Epx,
    /// A strip of tabs in the title bar ends before the bar's own buttons.
    strip_widths: StripWidths,
}

impl Default for ShellPage {
    fn default() -> ShellPage {
        ShellPage { question: None, is_update_asked: false, set_version: None, not_shown: None, is_gogo_changed: false, shows_go_to: false, tabs_zoom: PageZoom::new(zoom_parts::TABS), panes: Vec::new(), is_home_made: false, title_bar_height: Epx::ZERO, strip_widths: StripWidths::new(prop::Halign::Left) }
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

/// The path of the project in `folder`, as its pane's key and its page's.
fn key_of(folder: &Path) -> ItemKey {
    ItemKey::Str(folder.display().to_string())
}

/// The pane of the project in `folder`, and the box in it that its page shows
/// in. `None`: the project has no tab.
fn box_of(host: &Host<AppState>, folder: &Path) -> Option<(NodeId, NodeId)> {
    host.ui.row_for_key(NAMES.top, &key_of(folder)).map(|pane| (pane, NAMES.projects.at(pane).content))
}

impl ShellPage {
    /// Hands the Dock a pane for each open project, shows `picked` of them in its
    /// group of tabs, and makes the page of each new one in its pane's box. With
    /// no `picked`, the Dock shows what it did, or a new project.
    ///
    /// Needed for those behind another tab too: a pane of a project lies
    /// wherever the person put it, in a window of its own or among another
    /// project's panes, and shows whichever tab is picked. The page of such a
    /// project is asleep but for those panes.
    fn show_projects(&mut self, host: &mut Host<AppState>, picked: Option<&TopPane>) {
        self.show_tabs(host);
        if let Some(picked) = picked {
            host.ui.pick_tab(NAMES.top, picked);
        }
        let before: Vec<ProjectPane> = std::mem::take(&mut self.panes);
        let had_claude_at_work = |folder: &Path| before.iter().any(|before| before.folder == folder && before.has_claude_at_work);
        self.panes = host.app.tabs.projects.iter().filter_map(|project| box_of(host, &project.folder).map(|(pane, _)| ProjectPane { folder: project.folder.clone(), pane, is_shown: false, has_claude_at_work: had_claude_at_work(&project.folder) })).collect();
        // First: a page reads whether it shows as it is made.
        self.note_shown(host);
        for new in self.panes.iter().filter(|pane| !before.iter().any(|before| before.folder == pane.folder)) {
            let left: OpenProject = host.app.tabs.project(&new.folder).cloned().unwrap_or_else(|| OpenProject::new(new.folder.clone()));
            host.nav.show_child_page(NAMES.projects.at(new.pane).content, key_of(&new.folder), move || ProjectPage::new(left));
        }
    }

    /// Shows the background, the accent color and the projects' tabs as the
    /// settings say, in every window. Each project's page does so for its own tabs
    /// (`ProjectPage::show_tab_style`).
    pub fn show_look(host: &mut Host<AppState>) {
        host.nav.set_theme_variant(host.app.settings.background.theme_variant());
        // Blue too, which `ui/look.gogo` says already: an example in gogo's docs is
        // a page with no file of Storvald's to say it.
        let accent: Theme = match host.app.settings.accent {
            Accent::Blue => Theme::AccentBlue,
            Accent::Purple => Theme::AccentPurple,
            Accent::Pink => Theme::AccentPink,
            Accent::Red => Theme::AccentRed,
            Accent::Orange => Theme::AccentOrange,
            Accent::Green => Theme::AccentGreen,
            Accent::Teal => Theme::AccentTeal,
            Accent::Gray => Theme::AccentGray,
        };
        host.nav.set_accent(host.ui.runtime.theme_color(&host.ui.page, accent));
        host.ui.runtime.go(if host.app.settings.project_tabs == TabStyle::Accent { Arrangement::AccentTabs } else { Arrangement::Base });
    }

    /// Hands the Dock what each open project's tab says.
    fn show_tabs(&self, host: &mut Host<AppState>) {
        let shown = |is_shown: bool| ItemValue::Str(if is_shown { "visible" } else { "gone" }.to_string());
        let row = |project: &OpenProject| -> Item {
            let name: String = project_name(&project.folder);
            let has_claude_at_work: bool = self.panes.iter().any(|pane| pane.folder == project.folder && pane.has_claude_at_work);
            Item::Record(vec![
                ("path".to_string(), ItemValue::Str(project.folder.display().to_string())),
                ("letter".to_string(), ItemValue::Str(project_mark::letter_of(&name))),
                ("color".to_string(), ItemValue::Color(project_mark::color_of(&name))),
                ("letter_shows".to_string(), shown(!has_claude_at_work)),
                ("busy_shows".to_string(), shown(has_claude_at_work)),
                ("name".to_string(), ItemValue::Str(name)),
            ])
        };
        let rows: Vec<Item> = host.app.tabs.projects.iter().map(row).collect();
        host.ui.set_items(NAMES.projects, &rows).expect("each open project has a path of its own");
    }

    /// Shows the ring in the place of the letter on the tab of each project in
    /// whose panes Claude works, and the letter on the others.
    ///
    /// Needed here, not in the project's own page: that one gets no `frame`
    /// while another tab is picked.
    fn follow_claude(&mut self, host: &mut Host<AppState>) {
        let mut has_changed: bool = false;
        host.with_every_page(|project: &mut ProjectPage, host| {
            let Some(pane) = self.panes.iter_mut().find(|pane| pane.folder == project.folder()) else { return };
            let had_claude_at_work: bool = std::mem::replace(&mut pane.has_claude_at_work, project.has_claude_at_work(host.app));
            has_changed |= pane.has_claude_at_work != had_claude_at_work;
        });
        if has_changed {
            self.show_tabs(host);
        }
    }

    /// Writes down which projects show, and which one the person is in
    /// (`OpenTabs::shown`, `OpenTabs::picked`), and makes Home's page as Home
    /// first shows.
    ///
    /// WARNING: call after each change of the Dock by code, before the function
    /// returns: a project's page that comes into view reads it.
    fn note_shown(&mut self, host: &mut Host<AppState>) {
        let mut came: Vec<PathBuf> = Vec::new();
        for pane in &mut self.panes {
            let is_shown: bool = host.ui.is_pane_shown(pane.pane);
            if is_shown && !pane.is_shown {
                came.push(pane.folder.clone());
            }
            pane.is_shown = is_shown;
        }
        host.app.tabs.shown = self.panes.iter().filter(|pane| pane.is_shown).map(|pane| pane.folder.clone()).collect();
        host.app.tabs.picked = if let Some(TopPane::Project(ItemKey::Str(path))) = host.ui.picked_tab(NAMES.top) { Some(PathBuf::from(path)) } else { None };
        if !self.is_home_made && host.ui.is_pane_shown(NAMES.home) {
            self.is_home_made = true;
            host.nav.show_child_page(NAMES.home_content, HOME_KEY, HomePage::default);
        }
        // One that is made later in this frame does so as it is made.
        for folder in &came {
            ProjectPage::with_project_page(host, folder, |project, host| project.come_into_view(host));
        }
    }

    /// Shows the Ctrl+P box over the window. The files of each project that
    /// shows come first: no one of them has the keyboard, so all count alike.
    pub(crate) fn open_go_to(&mut self, host: &mut Host<AppState>) {
        self.shows_go_to = true;
        let shown: Vec<PathBuf> = host.app.tabs.shown.clone();
        host.nav.show_child_page(NAMES.go_to, GO_TO_KEY, move || GoToPage::new(shown));
        host.ui.set_visible(NAMES.go_to, true);
    }

    /// Debug mode: each part of a window that Storvald repaints flashes, and a
    /// line at the bottom says so.
    ///
    /// Needed to see that a small change repaints little: a part that flashes
    /// with nothing new in it costs the graphics card for nothing.
    fn set_debug_mode(&mut self, host: &mut Host<AppState>, is_on: bool) {
        host.nav.set_debug_painting(DebugPainting { flash_repaints: is_on, ..host.nav.debug_painting() });
        host.ui.set_visible(NAMES.debug_mode, is_on);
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
    /// over it: a new tab behind Home's, or the tab the project has already,
    /// whose window comes to the front. Home calls it when a project is opened,
    /// after the program's state has listed it (`AppState::open_project`).
    pub fn show_project(&mut self, host: &mut Host<AppState>, folder: &Path) {
        self.close_go_to(host);
        if box_of(host, folder).is_none() {
            // Not beside the project used last, which may have a window of its
            // own.
            host.ui.open_new_panes_beside(NAMES.home);
        }
        self.show_projects(host, Some(&TopPane::Project(key_of(folder))));
        if let Some((pane, content)) = box_of(host, folder) {
            host.nav.bring_pane_window_to_front(pane);
            host.nav.back_to_first(content);
        }
    }

    /// Moves the project in `folder` out into a window of its own, as large as
    /// this one, with its page as it is: its files, its terminals, its chats.
    ///
    /// Does nothing for a project that has no tab, or has such a window, and
    /// where one window alone shows.
    pub fn move_project_into_new_window(&mut self, host: &mut Host<AppState>, folder: &Path) {
        // Where one window alone shows, the pane would come back at once, behind
        // the tabs there.
        if let Some((pane, _)) = box_of(host, folder).filter(|_| !host.device.shows_one_window()) {
            let size: SizeEpx = host.device.screen().view_epx;
            host.ui.move_pane_to_window(pane, size);
            self.note_shown(host);
        }
    }

    /// The person asked to close the tab of the project in `folder`: its X,
    /// Ctrl+W, the mouse's middle button. In the title bar, the project leaves
    /// the open ones. Anywhere else, in a window of its own or in a strip under
    /// other projects, its tab goes back behind Home's: a project closes from
    /// the top alone (docs/todo-windows.md/WN27).
    ///
    /// One with a file that cannot be saved stays, and shows it.
    fn close_tab(&mut self, host: &mut Host<AppState>, folder: &Path) {
        let Some((pane, _)) = box_of(host, folder) else { return };
        if !ShellPage::is_in_title_bar(host, pane) && host.ui.move_pane_to_tabs_of(pane, NAMES.home) {
            self.note_shown(host);
        } else {
            self.close_project(host, folder);
        }
    }

    /// Closes the project in `folder`, wherever its tab lies: a window of its own
    /// goes with it. Home calls it for a project the person takes off its list.
    ///
    /// Returns false for one with a file that cannot be saved: it stays open, and
    /// shows that file.
    pub fn close_project(&mut self, host: &mut Host<AppState>, folder: &Path) -> bool {
        let Some((_, content)) = box_of(host, folder) else { return true };
        if close_project_tab(host, content, folder) {
            self.show_projects(host, None);
            return true;
        }
        let shown_in: PathBuf = ProjectPage::project_with_unsaved(host, folder);
        self.show_project(host, &shown_in);
        ProjectPage::with_project_page(host, &shown_in, |project, host| project.show_unsaved(host));
        false
    }

    /// Gives the project in `folder` its tab back behind Home's, as its page was
    /// left. The tab that shows stays.
    pub fn open_again(&mut self, host: &mut Host<AppState>, folder: &Path) {
        host.app.list_as_open(folder);
        host.ui.open_new_panes_beside(NAMES.home);
        self.show_projects(host, None);
    }

    /// Whether the tab of `pane` is in this window's title bar, as last laid
    /// out.
    fn is_in_title_bar(host: &Host<AppState>, pane: NodeId) -> bool {
        let is_in_own_window: bool = host.ui.runtime.pane_window_of(&host.ui.page, pane).is_some();
        let strip: Option<RectEpx> = host.ui.strip_of_pane(pane).zip(host.ui.layout()).map(|(strip, layout)| layout.rect(strip));
        !is_in_own_window && strip.is_some_and(|strip| strip.y == Epx::ZERO)
    }

    /// The box that a page of Storvald's own opens in: that of the tab in use
    /// when this window shows it, else Home's, picked for it.
    fn box_to_open_in(&mut self, host: &mut Host<AppState>) -> NodeId {
        let in_use: Option<(NodeId, NodeId)> = host.app.tabs.picked.as_deref().and_then(|folder| box_of(host, folder));
        match in_use.filter(|(pane, _)| host.ui.runtime.pane_window_of(&host.ui.page, *pane).is_none()) {
            Some((_, content)) => content,
            None => {
                host.ui.pick_tab(NAMES.top, &TopPane::Home);
                self.note_shown(host);
                NAMES.home_content
            }
        }
    }

    /// Makes the title bar as high as the strips of tabs in it, and shortens the
    /// strip that would run under the title bar's own buttons.
    ///
    /// Needed because those strips are the Dock's, and only a layout says where
    /// they are: the person zooms them, and puts projects side by side.
    fn fit_title_bar(&mut self, host: &mut Host<AppState>, layout: &Layout<'_>) {
        let (right, buttons_left): (Epx, Epx) = (layout.rect(NAMES.title_bar).right(), layout.rect(NAMES.own_build).x);
        let mut height: Epx = self.title_bar_height;
        for pane in std::iter::once(NAMES.home).chain(self.panes.iter().map(|pane| pane.pane)) {
            let Some(strip) = host.ui.strip_of_pane(pane) else { continue };
            let place: RectEpx = layout.rect(strip);
            // The strips of windows of their own lie beside this window.
            let is_in_title_bar: bool = place.y == Epx::ZERO && place.x < right;
            if is_in_title_bar {
                height = place.h;
            }
            self.strip_widths.set(host.ui, strip, is_in_title_bar.then_some(buttons_left - ROOM_TO_TAKE_WINDOW_EPX - place.x));
        }
        if height != self.title_bar_height {
            self.title_bar_height = height;
            for node in [NAMES.title_back, NAMES.title_bar] {
                host.ui.runtime.set_prop_instant(node, prop::HEIGHT, height);
            }
            host.ui.runtime.set_prop_instant(NAMES.closing, prop::MARGIN_TOP, height);
            host.ui.runtime.set_prop_instant(NAMES.go_to, prop::MARGIN_TOP, height + GO_TO_TOP_EPX);
        }
    }
}

/// Closes the project in `folder`, whose page is in the box `content`: it leaves
/// the open ones, and its page goes. How its page is now is kept: opened again,
/// the project shows as it did.
///
/// What was typed in it is saved first, also while another tab is picked: a
/// file of it may lie in that one's page, and one of another project in its
/// own.
///
/// Returns false, with nothing closed, for a project with a file that cannot
/// be saved.
fn close_project_tab(host: &mut Host<AppState>, content: NodeId, folder: &Path) -> bool {
    let mut is_all_saved: bool = true;
    ProjectPage::with_project_page(host, folder, |project, host| is_all_saved = project.save_files(host));
    if !is_all_saved || host.app.unsaved_in(folder).next().is_some() {
        return false;
    }
    ProjectPage::with_project_page(host, folder, |project, host| project.keep(host));
    host.app.close_project(folder);
    // Storvald's own sources; nothing for any other project.
    host.files.stop_watching(folder);
    host.nav.close_child_page(content, key_of(folder));
    true
}

impl ShellPage {
    /// Saves what was typed in the projects that show. The others' files were
    /// saved when their tabs were left; one that could not be is among
    /// `AppState::unsaved_files` still.
    fn save_shown_projects(host: &mut Host<AppState>) {
        host.with_every_page(|project: &mut ProjectPage, host| {
            if host.app.tabs.is_shown(project.folder()) {
                project.save_files(host);
            }
        });
    }

    /// Gives the keyboard to the project the person is in; Home takes none.
    fn give_keyboard(host: &mut Host<AppState>) {
        if let Some(folder) = host.app.tabs.picked.clone() {
            ProjectPage::with_project_page(host, &folder, |project, host| project.take_keyboard(host));
        }
    }

    /// Hides the question, and the window stays as it was.
    fn keep_open(&mut self, host: &mut Host<AppState>) {
        self.question = None;
        self.is_update_asked = false;
        host.ui.set_visible(NAMES.closing, false);
        ShellPage::give_keyboard(host);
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
        ProjectPage::with_project_page(host, &folder, |project, host| project.open_at(host, format!("{PAGE_FILES}/{file}"), line));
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
        ProjectPage::with_project_page(host, &folder, |project, host| project.open_own_build(host));
    }
}

impl Page<AppState> for ShellPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Shows the tabs of the last run where they were, the same one picked, starts
    /// the music when its switch was left on, and says so when Storvald crashed.
    ///
    /// Needed here for the music: Home, which has the switch, is not made
    /// when the window opens on a project.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        let level: f32 = self.tabs_zoom.due(&host.app.settings.zoom).unwrap_or(1.0);
        host.ui.set_dock_strips_instant(NAMES.top, prop::ZOOM, level * PROJECT_TABS_SCALE);
        if host.app.settings.is_music_on {
            host.sound.play_music(MUSIC);
        }
        ShellPage::show_look(host);
        host.ui.set_visible(NAMES.crashed, host.app.crash_note.is_some());
        host.ui.restore_layout(&host.app.tabs.layout);
        let picked: Option<&PathBuf> = host.app.tabs.picked.as_ref().filter(|folder| host.app.tabs.project(folder).is_some());
        let picked: TopPane = picked.map_or(TopPane::Home, |folder| TopPane::Project(key_of(folder)));
        self.show_projects(host, Some(&picked));
    }

    /// Asks before the window closes over Claude or a command at work. Changes
    /// that cannot be saved are kept for the next start (`kept_typing`); it asks
    /// over them where they cannot be kept either. A second close, with the
    /// question in view, is a yes.
    fn may_close(&mut self, host: &mut Host<AppState>) -> bool {
        ShellPage::save_shown_projects(host);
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

    /// Keeps where the tabs are, for the next start. The program's state writes
    /// it after this (`AppState::write_tabs`).
    fn focus_lost(&mut self, host: &mut Host<AppState>) {
        host.app.tabs.layout = host.ui.save_layout();
    }

    fn quitting(&mut self, host: &mut Host<AppState>) {
        host.app.tabs.layout = host.ui.save_layout();
    }

    /// Follows Storvald's own sources once they are found among the open
    /// projects, says which programs the PC lacks, shows what the sources'
    /// build, or the look for a new version, did since the last frame, hears
    /// again the chats a keeper ran while Storvald restarted, turns Remote
    /// Control on again where the person left it on, writes the rules again when
    /// another set is in use, and the zoom levels once the wheel rests.
    fn frame(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        if let Some(level) = self.tabs_zoom.due(&host.app.settings.zoom) {
            host.ui.set_dock_strips(NAMES.top, prop::ZOOM, level * PROJECT_TABS_SCALE);
        }
        // A tab dragged away uncovers the one beside it, and says nothing of it.
        if self.panes.iter().any(|pane| host.ui.is_pane_shown(pane.pane) != pane.is_shown) || !self.is_home_made && host.ui.is_pane_shown(NAMES.home) {
            self.note_shown(host);
        }
        self.follow_claude(host);
        if let Some(build) = &host.app.own_build {
            build.note_chats(host.app.chats.iter().any(|chat| is_in_project(&chat.project, &build.folder) && chat.status().is_some_and(|status| status != "idle")));
        }
        host.app.write_zoom_in_time(dt_sec);
        if let Some(sources) = host.app.follow_found_sources() {
            host.files.watch(&sources);
        }
        let is_stale: bool = std::mem::take(&mut host.app.is_update_look_stale);
        if is_stale {
            self.have_page_built(host);
            host.with_every_page(|project: &mut ProjectPage, host| project.show_own_sources(host));
        }
        self.follow_page_file_not_shown(host);
        if host.app.follow_needed() {
            host.with_child_page(NAMES.home_content, |_: &mut HomePage, host| HomePage::show_needed(host));
            host.with_every_page(|project: &mut ProjectPage, host| project.show_needed(host));
            host.with_page(|_: &mut SettingsPage, host| SettingsPage::show_needed(host));
            host.with_child_page(NAMES.home_content, |new: &mut NewProjectPage, host| new.show_needed(host));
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
    /// Home is in use, or two projects show and none has the keyboard: else the
    /// page of the project takes the key first (`ProjectPage::shortcut`).
    ///
    /// F12: debug mode on or off. In a `.gogo` file the key goes to where the
    /// name at the caret is written (`FilePage::shortcut`), and a terminal and
    /// an app that runs live keep it for their program.
    fn shortcut(&mut self, host: &mut Host<AppState>, key: Key, mods: Mods) -> bool {
        if key == Key::F(12) && mods == Mods::NONE {
            self.set_debug_mode(host, !host.nav.debug_painting().flash_repaints);
            return true;
        }
        let is_go_to: bool = is_go_to_key(key, mods) && self.question.is_none();
        if is_go_to {
            self.open_go_to(host);
        }
        is_go_to
    }

    fn after_layout(&mut self, host: &mut Host<AppState>, layout: &Layout<'_>) {
        self.fit_title_bar(host, layout);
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
            Handler::WhatChangedOpened => {
                let content: NodeId = self.box_to_open_in(host);
                let changes: Option<String> = host.app.update_check.as_ref().and_then(|check| check.ready()).and_then(|ready| ready.changes);
                // A second press finds it open.
                if let Some(changes) = changes.filter(|_| !host.with_child_page(content, |_: &mut WhatChangedPage, _| {})) {
                    host.nav.open_inside(content, WhatChangedPage::new(changes));
                }
            }
            Handler::CrashShown => {
                let content: NodeId = self.box_to_open_in(host);
                // A second press finds it open.
                if !host.with_child_page(content, |_: &mut CrashPage, _| {}) {
                    host.nav.open_inside(content, CrashPage);
                }
            }
            Handler::CrashLineClosed => host.ui.set_visible(NAMES.crashed, false),
            Handler::KeptOpen => self.keep_open(host),
            // Another tab is in use: a tap on it, Ctrl+Tab, a press in its page.
            // Who goes to another project goes on working.
            Handler::TabPicked(_) => {
                self.close_go_to(host);
                self.note_shown(host);
                if self.question.is_some() {
                    self.keep_open(host);
                }
            }
            // A tap on a tab, after its `TabPicked`: the next key goes to its
            // file, chat or terminal.
            Handler::TabPressed(TopPane::Project(_)) => ShellPage::give_keyboard(host),
            Handler::TabPressed(TopPane::Home) => {}
            Handler::TabReselected(TopPane::Home) => host.nav.back_to_first(NAMES.home_content),
            Handler::TabReselected(TopPane::Project(ItemKey::Str(path))) => {
                if let Some((_, content)) = box_of(host, Path::new(&path)) {
                    host.nav.back_to_first(content);
                }
            }
            Handler::TabReselected(_) => {}
            Handler::TabClosed(TopPane::Project(ItemKey::Str(path))) => self.close_tab(host, Path::new(&path)),
            // Home never closes.
            Handler::TabClosed(_) => {}
            // "Move into new window" in a tab's menu.
            Handler::TabMovedOut(TopPane::Project(ItemKey::Str(path))) => self.move_project_into_new_window(host, Path::new(&path)),
            Handler::TabMovedOut(_) => {}
        }
    }
}
