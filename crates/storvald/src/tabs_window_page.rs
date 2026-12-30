//! A window of Storvald beside its first one: the tabs of the projects the
//! person moved out into it, and the picked tab's page under them. Picture:
//! `ui/tabs_window_page.gogo`.
//!
//! A project's page moves here alive (`Nav::move_child_page_here`): its
//! files, its terminals and its chats are as they were in the window it
//! left. The window that closes gives its tabs back to Storvald's first
//! window (`ShellPage::take_back`), and one whose last tab leaves closes.
//! The windows that are open when Storvald closes open again at its next
//! start, with their tabs, where they were (`OpenProject::window`).

use std::path::{Path, PathBuf};

use turbodot::prelude::*;
use turbodot::{ChildPageBoxId, StaysOver, WindowOptions};

use crate::AppState;
use crate::home_page::project_name;
use crate::open_tabs::{OpenProject, TabsWindowId};
use crate::project_page::ProjectPage;
use crate::shell_page::{ShellPage, make_pages_behind, place_of_drop, show_place_of_drop};
use crate::ui::tabs_window_page::{Handler, NAMES, PAGE, Tab};
use crate::zoom_parts;

/// The point of a window of tabs that is under the pointer when the window
/// opens for a tab the pointer dragged out: on its first tab.
pub const HELD_AT: PointEpx = PointEpx { x: Epx(40.0), y: Epx(18.0) };

/// The page of a window that tabs were moved out into. Which tabs it has is
/// in the program's state (`OpenProject::window`).
pub struct TabsWindowPage {
    window: TabsWindowId,
    /// The project whose tab the window opens with, and the box its page
    /// is in. Taken when this page is loaded.
    takes: Option<(ChildPageBoxId, PathBuf)>,
    tabs_zoom: PageZoom,
}

impl TabsWindowPage {
    /// Opens window `window` with the tab of `folder`, whose page box `from`
    /// keeps. Open already, the window comes to the front. `held_at`: the
    /// window opens with that point of it under the pointer and follows the
    /// pointer (`WindowOptions::held_at`), for a tab the pointer dragged out.
    ///
    /// The program's state must say already that the tab is in `window`
    /// (`OpenTabs::move_into_new_window`).
    pub fn open(host: &mut Host<AppState>, window: TabsWindowId, from: ChildPageBoxId, folder: &Path, held_at: Option<PointEpx>) {
        // As large as the window it leaves: the project looks the same there.
        let options: WindowOptions = WindowOptions { title: project_name(folder), size: host.device.screen().view_epx, stays_over: StaysOver::Nothing, remembers_place: true, held_at };
        let folder: PathBuf = folder.to_path_buf();
        host.nav.show_window(window.name(), options, move || TabsWindowPage { window, takes: Some((from, folder)), tabs_zoom: PageZoom::new(zoom_parts::TABS) });
    }

    /// Opens window `window` with the tabs the last run left in it, where it
    /// was then. A tab's page is made at its first pick.
    pub fn open_kept(host: &mut Host<AppState>, window: TabsWindowId) {
        let Some(first) = host.app.tabs.in_window(window).next().map(|project| project.folder.clone()) else { return };
        let options: WindowOptions = WindowOptions { title: project_name(&first), size: host.device.screen().view_epx, stays_over: StaysOver::Nothing, remembers_place: true, held_at: None };
        host.nav.show_window(window.name(), options, move || TabsWindowPage { window, takes: None, tabs_zoom: PageZoom::new(zoom_parts::TABS) });
    }

    /// The window this page is in.
    pub fn window(&self) -> TabsWindowId {
        self.window
    }

    /// The box that keeps the pages of the tabs of window `window`. Asked by
    /// a page of another window that takes those tabs.
    ///
    /// Returns `None` when that window is not open.
    pub fn page_box_of(host: &mut Host<AppState>, window: TabsWindowId) -> Option<ChildPageBoxId> {
        let mut page_box: Option<ChildPageBoxId> = None;
        host.with_every_page(|tabs: &mut TabsWindowPage, host| {
            if tabs.window == window {
                page_box = Some(host.child_page_box_id(NAMES.content));
            }
        });
        page_box
    }

    /// Hands the strip a tab for each project of this window, then shows the
    /// picked tab's page. With no project left, the window closes.
    fn show_tabs(&self, host: &mut Host<AppState>) {
        let rows: Vec<Item> = host.app.tabs.in_window(self.window).map(|project| Item::Record(vec![("path".to_string(), ItemValue::Str(project.folder.display().to_string())), ("name".to_string(), ItemValue::Str(project_name(&project.folder)))])).collect();
        if rows.is_empty() {
            host.platform.close_window();
            return;
        }
        host.ui.set_items(NAMES.projects, &rows).expect("each open project has a path of its own");
        self.show_picked_tabs_page(host);
    }

    /// Shows the picked tab's page in the box under the strip. The box keeps
    /// a page a tab, those of the other tabs too (`make_pages_behind`).
    fn show_picked_tabs_page(&self, host: &mut Host<AppState>) {
        if let Some(Tab::Project(ItemKey::Str(path))) = host.ui.picked_tab(NAMES.tabs) {
            let folder: PathBuf = PathBuf::from(&path);
            let left: OpenProject = host.app.tabs.project(&folder).cloned().unwrap_or_else(|| OpenProject::new(folder.clone()));
            host.app.note_picked_in(self.window, &folder);
            host.nav.show_child_page(NAMES.content, path, move || ProjectPage::new(left));
        }
    }

    /// Shows the project in `folder`, whose tab is in this window, picked,
    /// with nothing opened over it.
    pub fn show_project(&mut self, host: &mut Host<AppState>, folder: &Path) {
        host.ui.pick_tab(NAMES.tabs, &Tab::Project(ItemKey::Str(folder.display().to_string())));
        self.show_tabs(host);
        host.nav.back_to_first(NAMES.content);
    }

    /// Moves the tab of `folder` out of this window into one of its own.
    /// `held_at`: as `TabsWindowPage::open` takes it. The window's one tab
    /// stays in it: dragged out of the strip, it moves the whole window with
    /// the pointer, as the title bar does, and the window lands where a
    /// strip of tabs takes it.
    fn move_tab_into_new_window(&mut self, host: &mut Host<AppState>, folder: &Path, held_at: Option<PointEpx>) {
        if host.app.tabs.in_window(self.window).count() < 2 {
            if held_at.is_some() {
                host.nav.move_window_with_pointer(&self.window.name());
            }
            return;
        }
        if let Some(window) = host.app.move_project_into_new_window(folder) {
            let own_box: ChildPageBoxId = host.child_page_box_id(NAMES.content);
            TabsWindowPage::open(host, window, own_box, folder, held_at);
            self.show_tabs(host);
        }
    }

    /// Calls `call` with the page of the project whose tab shows here.
    ///
    /// Needed by Storvald's first window, which tells every project in view
    /// what it tells its own (`ShellPage::frame`), and saves each before
    /// Storvald closes.
    pub fn with_shown_project(&mut self, host: &mut Host<AppState>, call: impl FnOnce(&mut ProjectPage, &mut Host<AppState>)) {
        host.with_child_page(NAMES.content, call);
    }
}

impl Page<AppState> for TabsWindowPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Takes the page of the tab the window opens with, and shows it.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        self.tabs_zoom.apply_at_once(host.ui, &host.app.settings.zoom, &[NAMES.tabs.node()]);
        if let Some((from, folder)) = self.takes.take() {
            let path: String = folder.display().to_string();
            host.nav.move_child_page_here(NAMES.content, from, path.clone());
            // Picked before its tab is there: the strip picks it when the
            // tab comes with the list.
            host.ui.pick_tab(NAMES.tabs, &Tab::Project(ItemKey::Str(path)));
        } else {
            // As the last run left it.
            make_pages_behind(host, NAMES.content, self.window);
            if let Some(picked) = host.app.tabs.picked_in(self.window) {
                host.ui.pick_tab(NAMES.tabs, &Tab::Project(ItemKey::Str(picked.display().to_string())));
            }
        }
        self.show_tabs(host);
    }

    /// The window closes: its tabs go back to Storvald's first window, with
    /// their pages as they are.
    ///
    /// Needed here, the last call before the window's pages leave: a page
    /// that is in a window as it closes is freed with it. Not at
    /// `may_close`: every live page is asked that when Storvald itself
    /// closes, and the windows are then to open again at the next start.
    fn window_closing(&mut self, host: &mut Host<AppState>) {
        let from: ChildPageBoxId = host.child_page_box_id(NAMES.content);
        let folders: Vec<PathBuf> = host.app.give_projects_back(self.window);
        host.with_every_page(|shell: &mut ShellPage, host| shell.take_back(host, from, &folders));
    }

    /// Another window of tabs held over this window: the strip shows where
    /// its tabs go when the person lets go.
    fn window_held_here(&mut self, host: &mut Host<AppState>, window: &turbodot::WindowName, at: Option<PointEpx>) -> bool {
        let is_of_tabs: bool = host.app.tabs.windows().into_iter().any(|of| of.name() == *window);
        let tabs: Vec<NodeId> = host.ui.rows(NAMES.projects);
        show_place_of_drop(host.ui, NAMES.title_bar, NAMES.tabs.node(), &tabs, at.filter(|_| is_of_tabs))
    }

    /// Another window of tabs let go over this window's strip: its tabs go
    /// into the strip where the pointer is, with their pages, the tab that
    /// showed there shows here, and that window closes. Let go anywhere
    /// else, it stays a window.
    fn window_dropped_here(&mut self, host: &mut Host<AppState>, window: &turbodot::WindowName, at: PointEpx) {
        let Some(from) = host.app.tabs.windows().into_iter().find(|of| of.name() == *window) else { return };
        let Some(place) = place_of_drop(host.ui, NAMES.title_bar, &host.ui.rows(NAMES.projects), at) else { return };
        let Some(from_box) = TabsWindowPage::page_box_of(host, from) else { return };
        let picked: Option<PathBuf> = host.app.tabs.picked_in(from).map(Path::to_path_buf);
        let folders: Vec<PathBuf> = host.app.move_projects_into(from, self.window, place);
        for folder in &folders {
            host.nav.move_child_page_here(NAMES.content, from_box, folder.display().to_string());
        }
        if let Some(shown) = picked.as_ref().or(folders.first()) {
            host.ui.pick_tab(NAMES.tabs, &Tab::Project(ItemKey::Str(shown.display().to_string())));
        }
        self.show_tabs(host);
        host.nav.close_window(window);
    }

    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        self.tabs_zoom.apply(host.ui, &host.app.settings.zoom, &[NAMES.tabs.node()]);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::TabsZoomed => host.app.take_zoom(zoom_parts::TABS, event.kind),
            Handler::TabPicked(_) => self.show_picked_tabs_page(host),
            Handler::TabReselected(_) => host.nav.back_to_first(NAMES.content),
            // A tab's own button, Ctrl+W, the mouse's middle button, and
            // "Move back to main window" in its menu: the tab goes to
            // Storvald's first window, after the tabs there, with its page as
            // it is. The last tab out closes this window. A project closes
            // by its tab in the first window alone, as this window's own
            // close button closes none.
            Handler::TabClosed(Tab::Project(ItemKey::Str(path))) | Handler::TabMovedBack(Tab::Project(ItemKey::Str(path))) => {
                let folder: PathBuf = PathBuf::from(path);
                if host.app.give_project_back(&folder) {
                    let from: ChildPageBoxId = host.child_page_box_id(NAMES.content);
                    host.with_every_page(|shell: &mut ShellPage, host| shell.take_back(host, from, std::slice::from_ref(&folder)));
                    self.show_tabs(host);
                }
            }
            Handler::TabClosed(_) | Handler::TabMovedBack(_) => {}
            Handler::ProjectMoved(Tab::Project(ItemKey::Str(path)), place) => {
                host.app.move_project(Path::new(&path), place);
                self.show_tabs(host);
            }
            Handler::ProjectMoved(..) => {}
            // A tab dragged out of the strip gets a window of its own, in the
            // person's hand. The window's one tab stays: the title bar moves
            // the window.
            Handler::TabDraggedOut(Tab::Project(ItemKey::Str(path)), _) => self.move_tab_into_new_window(host, Path::new(&path), Some(HELD_AT)),
            Handler::TabDraggedOut(..) => {}
            // "Move into new window" in a tab's menu.
            Handler::TabMovedOut(Tab::Project(ItemKey::Str(path))) => self.move_tab_into_new_window(host, Path::new(&path), None),
            Handler::TabMovedOut(_) => {}
        }
    }
}
