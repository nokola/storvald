//! Page of a new game or app ("New Game", "New App" on Home): its name, its
//! folder, what it is and what to make it with. Create makes the folder and
//! has Claude make the project (`new_project`). Picture:
//! `ui/new_project_page.gogo`.

use std::path::PathBuf;

use turbodot::gogo::runtime::DISABLED;
use turbodot::prelude::*;

use crate::AppState;
use crate::needed::{self, Needed};
use crate::new_project::{MadeWith, NewProject, ProjectKind};
use crate::shell_page::ShellPage;
use crate::ui::new_project_page::{Handler, NAMES, PAGE};

/// Title of the folder dialog "Change" opens.
pub const PLACE_TITLE: &str = "Pick the folder to make the project in";

pub struct NewProjectPage {
    project: NewProject,
}

impl NewProjectPage {
    /// `place`: the folder to make the project in, until another is picked.
    pub fn new(kind: ProjectKind, place: Option<PathBuf>) -> NewProjectPage {
        NewProjectPage { project: NewProject::new(kind, place) }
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
        let can_create: bool = self.project.is_whole() && !host.app.missing.git && !host.app.missing.claude_code;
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

    /// Makes the folder, opens it in a tab of its own, and has a session there
    /// make the project.
    fn create(&mut self, host: &mut Host<AppState>) {
        let Some(programs) = host.app.programs.clone() else { return };
        let folder: PathBuf = match self.project.make_folder(&*programs) {
            Ok(folder) => folder,
            Err(why) => {
                host.ui.set_text(NAMES.trouble, &why);
                host.ui.set_visible(NAMES.trouble, true);
                return;
            }
        };
        host.app.settings.new_projects_in = self.project.place.clone();
        if let Err(why) = host.app.open_project(folder.clone()) {
            log::warn!("STORVALD_SETTINGS the recent projects are not kept: {why}");
        }
        host.app.first_message = Some((folder.clone(), self.project.first_message()));
        host.nav.back();
        host.with_page::<ShellPage>(|shell, host| shell.show_project(host, &folder));
    }
}

impl Page<AppState> for NewProjectPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.new_title, self.project.kind.title());
        host.ui.set_visible(NAMES.unreal, self.project.kind == ProjectKind::Game);
        host.focus(NAMES.name);
        self.follow(host);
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
