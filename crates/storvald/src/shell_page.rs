//! Storvald's window: its title bar, with the tabs and the window's own
//! buttons, and the picked tab's page under it. Home is the first tab and
//! never closes; each open project has a tab after it. Picture:
//! `ui/shell_page.gogo`.
//!
//! The box under the strip keeps a page a tab (`Nav::show_child_page`):
//! a tab picked again is as it was left, and the page of a tab that
//! does not show costs no frame. Home's stars stand still while a
//! project's tab shows.
//!
//! The window's X asks first while Claude or a command is at work, or what was
//! typed in a file cannot be saved (`at_work`): a question over the page,
//! which a second press on the X answers with yes, and a pick of a tab with
//! no.

use std::path::{Path, PathBuf};

use turbodot::prelude::*;

use crate::AppState;
use crate::at_work::{AtWork, unsaved_in_words};
use crate::home_page::{HomePage, MUSIC, project_name};
use crate::open_tabs::OpenProject;
use crate::project_page::ProjectPage;
use crate::ui::shell_page::{Handler, NAMES, PAGE, Tab};

/// Key the box under the strip keeps Home's page under. A project's
/// page is kept under its folder's path, which is text: no path is this
/// number.
const HOME_KEY: i64 = 0;

/// The window's page. What it shows is all in the program's state (the
/// open projects) and in its strip (the picked tab), but for its question.
#[derive(Default)]
pub struct ShellPage {
    /// The question before the window closes, while it shows.
    question: Option<Question>,
}

/// The question whether to close over what is at work.
struct Question {
    /// It showed in this frame: "Keep open" takes the keyboard after the
    /// layout that shows it.
    is_focus_due: bool,
}

impl ShellPage {
    /// Hands the strip a tab for each open project, in the order they
    /// were opened, then shows the picked tab's page.
    fn show_tabs(&self, host: &mut Host<AppState>) {
        let rows: Vec<Item> = host.app.tabs.projects.iter().map(|project| Item::Record(vec![("path".to_string(), ItemValue::Str(project.folder.display().to_string())), ("name".to_string(), ItemValue::Str(project_name(&project.folder)))])).collect();
        host.ui.set_items(NAMES.projects, &rows).expect("each open project has a path of its own");
        self.show_picked_tabs_page(host);
    }

    /// Shows the picked tab's page in the box under the strip: Home's
    /// page, or the page of the picked project. The box keeps a page a
    /// tab, so a page is made at its tab's first pick only: at a start the
    /// projects of the other tabs are not read.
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

    /// Shows the project in `folder` in its tab, picked: a new tab after
    /// the others, or the tab the project has already. Home calls it
    /// when a project is opened, after the program's state has listed
    /// it (`AppState::open_project`).
    pub fn show_project(&mut self, host: &mut Host<AppState>, folder: &Path) {
        // Picked before its tab is there: the strip picks it when the
        // tab comes with the list.
        host.ui.pick_tab(NAMES.tabs, &Tab::Project(ItemKey::Str(folder.display().to_string())));
        self.show_tabs(host);
    }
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
        host.ui.set_visible(NAMES.closing, false);
        host.with_child_page(NAMES.content, |page: &mut ProjectPage, host| page.take_keyboard(host));
    }
}

impl Page<AppState> for ShellPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;
    const TITLE_BAR: Option<TitleBar> = Some(TitleBar { bar: NAMES.title_bar, buttons: NAMES.window_buttons, maximize: NAMES.maximize });

    /// Shows the tabs of the last run, the same one picked, and starts the
    /// music when its switch was left on.
    ///
    /// Needed here for the music: Home, which has the switch, is not made
    /// when the window opens on a project.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        if host.app.settings.is_music_on {
            host.sound.play_music(MUSIC);
        }
        match host.app.tabs.picked.clone() {
            Some(folder) if host.app.tabs.project(&folder).is_some() => self.show_project(host, &folder),
            _ => self.show_tabs(host),
        }
    }

    /// The button that makes the window as large as its screen shows what a
    /// press does now.
    fn screen_changed(&mut self, host: &mut Host<AppState>) {
        let is_maximized: bool = host.device.is_window_maximized();
        host.ui.set_visible(NAMES.maximize_sign, !is_maximized);
        host.ui.set_visible(NAMES.restore_sign, is_maximized);
    }

    /// Asks before the window closes over Claude or a command at work. Changes
    /// that cannot be saved are kept for the next start (`kept_typing`); it asks
    /// over them where they cannot be kept either. A second close, with the
    /// question in view, is a yes.
    fn may_close(&mut self, host: &mut Host<AppState>) -> bool {
        ShellPage::save_shown_project(host);
        let at_work: AtWork = AtWork::of(host.app);
        let is_kept: bool = host.app.unsaved_files.is_empty() || host.app.kept_typing.settle();
        if self.question.is_some() || (at_work.is_nothing() && is_kept) {
            return true;
        }
        self.question = Some(Question { is_focus_due: true });
        let names: Vec<&str> = host.app.unsaved_files.iter().filter(|_| !is_kept).map(|file| file.path.rsplit(['/', '\\']).next().unwrap_or(&file.path)).collect();
        let work: Vec<String> = [at_work.in_words(), unsaved_in_words(&names)].into_iter().filter(|words| !words.is_empty()).collect();
        host.ui.set_text(NAMES.closing_work, &work.join(" "));
        host.ui.set_text(NAMES.closing_ask, if at_work.claudes > 0 { "Close Storvald anyway? You can continue the conversation later." } else { "Close Storvald anyway?" });
        host.ui.set_visible(NAMES.closing, true);
        false
    }

    /// Esc keeps the window open.
    fn back(&mut self, host: &mut Host<AppState>) -> Back {
        if self.question.is_none() {
            return Back::Leave;
        }
        self.keep_open(host);
        Back::Stay
    }

    fn after_layout(&mut self, host: &mut Host<AppState>, _layout: &Layout<'_>) {
        if let Some(question) = self.question.as_mut().filter(|question| question.is_focus_due) {
            question.is_focus_due = false;
            host.focus(NAMES.keep_open);
        }
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            Handler::Minimized => host.platform.minimize_window(),
            Handler::MaximizedOrRestored => host.platform.maximize_or_restore_window(),
            Handler::WindowClosed => host.platform.ask_to_close_window(),
            Handler::ClosedAnyway => host.platform.close_window(),
            Handler::KeptOpen => self.keep_open(host),
            // A tap on a tab, Ctrl+Tab: the tab is picked already. Who goes to
            // another project goes on working.
            Handler::TabPicked(_) => {
                self.show_picked_tabs_page(host);
                if self.question.is_some() {
                    self.keep_open(host);
                }
            }
            // A tab's own button, Ctrl+W, the mouse's middle button: the
            // project leaves the open ones, and its page goes with its
            // tab. The strip picks the tab before it.
            //
            // One with a file that cannot be saved stays, and shows it.
            Handler::TabClosed(Tab::Project(ItemKey::Str(path))) => {
                if host.ui.picked_tab(NAMES.tabs) == Some(Tab::Project(ItemKey::Str(path.clone()))) {
                    ShellPage::save_shown_project(host);
                }
                if host.app.unsaved_in(Path::new(&path)).next().is_some() {
                    self.show_project(host, Path::new(&path));
                    host.with_child_page(NAMES.content, |project: &mut ProjectPage, host| project.show_unsaved(host));
                    return;
                }
                host.app.close_project(Path::new(&path));
                host.nav.close_child_page(NAMES.content, path);
                self.show_tabs(host);
            }
            // Home never closes.
            Handler::TabClosed(_) => {}
            Handler::ProjectMoved(Tab::Project(ItemKey::Str(path)), place) => {
                host.app.move_project(Path::new(&path), place);
                self.show_tabs(host);
            }
            // Home's tab stays the first.
            Handler::ProjectMoved(..) => {}
        }
    }
}
