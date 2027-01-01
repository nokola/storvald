//! Page of a new game or app ("New Game", "New App" on Home): its name, its
//! folder, what it is and what to make it with. Create gets the template
//! (`template`), makes the folder and has Claude make the project
//! (`new_project`). Picture: `ui/new_project_page.gogo`.

use std::path::PathBuf;
use std::sync::mpsc::{Receiver, TryRecvError};

use turbodot::gogo::runtime::DISABLED;
use turbodot::prelude::*;

use crate::cannot::cannot;
use crate::{AppState, NO_CLAUDE_NOTE};
use crate::needed::{self, Needed};
use crate::new_project::{MadeWith, NewProject, ProjectKind};
use crate::shell_page::ShellPage;
use crate::template::Template;
use crate::ui::new_project_page::{Handler, NAMES, PAGE, Theme};

/// Title of the folder dialog "Change" opens.
pub const PLACE_TITLE: &str = "Select folder for new project";

pub struct NewProjectPage {
    project: NewProject,
    /// Create was pressed: the project as it was then, and where its template
    /// comes.
    creating: Option<(NewProject, Receiver<Result<Template, String>>)>,
}

impl NewProjectPage {
    /// `place`: the folder to make the project in, until another is picked.
    pub fn new(kind: ProjectKind, place: Option<PathBuf>) -> NewProjectPage {
        NewProjectPage { project: NewProject::new(kind, place), creating: None }
    }

    /// What the project needs on the PC. The first two, Create waits for.
    fn needs(&self) -> &'static [Needed] {
        if self.project.made_with == MadeWith::TurboDot { &[Needed::Git, Needed::ClaudeCode, Needed::Rust] } else { &[Needed::Git, Needed::ClaudeCode] }
    }

    /// Says what is missing on the PC, and lights Create once nothing it needs
    /// is. The window's page calls it when a look ended.
    ///
    /// Gotcha: with Rust missing Create works. The first build needs it, and
    /// Claude says so then.
    pub fn show_needed(&self, host: &mut Host<AppState>) {
        needed::show_line(host, NAMES.needed, self.needs());
        let can_create: bool = self.creating.is_none() && self.project.is_whole() && !host.app.missing.git && !host.app.missing.claude_code;
        host.ui.set_text(NAMES.create, if self.creating.is_some() { "Getting the template…" } else { "Create" });
        host.ui.runtime.set_state(NAMES.create, DISABLED, !can_create);
    }

    /// Shows the page as the project is now: its folder, whether it can be
    /// made. What went wrong at the last press of Create is over.
    fn follow(&self, host: &mut Host<AppState>) {
        let folder: String = self.project.folder().or_else(|| self.project.place.clone()).map(|folder| folder.display().to_string()).unwrap_or_default();
        host.ui.set_text(NAMES.folder, &folder);
        host.ui.set_text(NAMES.pick_folder, if self.project.place.is_some() { "Change" } else { "Pick a folder" });
        host.ui.set_visible(NAMES.other_name, self.project.made_with == MadeWith::Other);
        host.ui.set_visible(NAMES.trouble, false);
        self.show_needed(host);
    }

    /// Create: gets the template, unless the folder cannot be made. The project
    /// is made once it is there (`frame`).
    fn create(&mut self, host: &mut Host<AppState>) {
        let Some(programs) = host.app.programs.clone() else { return };
        if let Err(why) = self.project.check_folder() {
            return NewProjectPage::say(host, &why);
        }
        self.creating = Some((self.project.clone(), Template::fetch(programs, host.waker(), self.project.template())));
        self.follow(host);
    }

    /// Makes `project` from its template and opens it in a tab of its own, where
    /// a session goes on with it.
    ///
    /// Returns why it could not, in words for the person.
    fn make(host: &mut Host<AppState>, project: &NewProject, template: &Template) -> Result<(), String> {
        let programs = host.app.programs.clone().ok_or(NO_CLAUDE_NOTE)?;
        let folder: PathBuf = project.make_folder(&*programs)?;
        template.put_into(&folder)?;
        host.app.settings.new_projects_in = project.place.clone();
        if let Err(why) = host.app.open_project(folder.clone()) {
            log::warn!("STORVALD_SETTINGS the recent projects are not kept: {why}");
        }
        if let Some(open) = host.app.tabs.projects.iter_mut().find(|open| open.folder == folder) {
            // "+ Create" there has what such a project is made of on top.
            open.create.kind = project.kind;
        }
        host.app.first_message = Some((folder.clone(), project.first_message()));
        host.nav.back();
        host.with_page::<ShellPage>(|shell, host| shell.show_project(host, &folder));
        Ok(())
    }

    /// Says over Create why nothing was made.
    fn say(host: &mut Host<AppState>, why: &str) {
        host.ui.set_text(NAMES.trouble, why);
        host.ui.set_visible(NAMES.trouble, true);
    }
}

impl Page<AppState> for NewProjectPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        let kind: ProjectKind = self.project.kind;
        host.ui.set_text(NAMES.new_title, kind.title());
        host.ui.set_theme_text(Theme::TurboDotTitle, kind.turbodot_title());
        host.ui.set_theme_text(Theme::DescriptionHint, kind.description_hint());
        host.ui.set_theme_text(Theme::GoalsHint, kind.goals_hint());
        host.ui.set_visible(NAMES.unreal, kind == ProjectKind::Game);
        host.focus(NAMES.name);
        self.follow(host);
    }

    /// Makes the project once its template is there.
    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        let Some((project, coming)) = &self.creating else { return };
        let fetched: Result<Template, String> = match coming.try_recv() {
            Err(TryRecvError::Empty) => return,
            Err(TryRecvError::Disconnected) => Err("The PC has no thread to give.".to_string()),
            Ok(fetched) => fetched,
        };
        let made: Result<(), String> = fetched.map_err(|why| cannot("download the template", why)).and_then(|template| NewProjectPage::make(host, project, &template));
        self.creating = None;
        self.follow(host);
        if let Err(why) = made {
            NewProjectPage::say(host, &why);
        }
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        let typed = |host: &Host<AppState>, node: NodeId| host.ui.text_of(node).unwrap_or_default().to_string();
        match event.handler {
            Handler::GoBack => return host.nav.back(),
            Handler::Create => return self.create(host),
            Handler::PlaceAsked => return host.platform.pick_folder(PLACE_TITLE),
            Handler::NeededGot => return needed::get(host, self.needs()),
            Handler::NeededLookedFor => return host.app.look_for_needed(true),
            Handler::NameTyped | Handler::Name => self.project.name = typed(host, NAMES.name),
            Handler::DescriptionTyped | Handler::Description => self.project.description = typed(host, NAMES.description),
            Handler::GoalsTyped | Handler::Goals => self.project.goals = typed(host, NAMES.goals),
            Handler::OtherTyped | Handler::OtherName => self.project.other = typed(host, NAMES.other_name),
            Handler::MadeWith(picked) => {
                self.project.made_with = picked;
                if picked == MadeWith::Other {
                    host.focus(NAMES.other_name);
                }
            }
        }
        self.follow(host);
    }

    fn folder_picked(&mut self, host: &mut Host<AppState>, folder: Option<PathBuf>) {
        if folder.is_some() {
            self.project.place = folder;
            self.follow(host);
        }
    }
}
