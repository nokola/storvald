//! A new game or app as the person describes it (`new_project_page`): the
//! folder it gets, and what its first session is told.
//!
//! Claude makes the project itself (docs/todo-ai-dev.md/AD13), from a template
//! that Storvald puts into the folder (`template`), with its skill
//! `new-project` (`system/skills/new-project`).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::ai_files::is_in_git;
use crate::cannot::cannot;
use crate::file_names::path_named;
use crate::programs::Programs;
use crate::sessions::slug;
/// What it is made with, by the names of the page's choice.
pub use crate::ui::new_project_page::MadeWith;

/// Which button of Home it was started with.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProjectKind {
    #[default]
    Game,
    App,
}

impl ProjectKind {
    /// The words on its button, and over its page.
    pub fn title(self) -> &'static str {
        match self {
            ProjectKind::Game => "New Game",
            ProjectKind::App => "New App",
        }
    }

    /// What the choice of TurboDot says.
    pub fn turbodot_title(self) -> &'static str {
        match self {
            ProjectKind::Game => "TurboDot + Gogo UI (Recommended; 2D games only)",
            ProjectKind::App => "TurboDot + Gogo UI (Recommended)",
        }
    }

    /// What the empty field "Description" says.
    pub fn description_hint(self) -> &'static str {
        match self {
            ProjectKind::Game => "What kind of game: 2D or 3D, pixel perfect, a puzzle, a platformer, for one player or more",
            ProjectKind::App => "What it does, and for whom",
        }
    }

    /// What the empty field "Goals" says.
    pub fn goals_hint(self) -> &'static str {
        match self {
            ProjectKind::Game => "What matters most: fast, playable in a minute, runs on phones",
            ProjectKind::App => "What matters most: opens at once, works offline, runs on phones",
        }
    }

    fn word(self) -> &'static str {
        match self {
            ProjectKind::Game => "game",
            ProjectKind::App => "app",
        }
    }
}

/// What the person typed and picked for a new project.
#[derive(Clone, Debug, PartialEq)]
pub struct NewProject {
    pub kind: ProjectKind,
    pub name: String,
    /// The folder its own folder goes into. `None`: not picked yet.
    pub place: Option<PathBuf>,
    pub description: String,
    pub goals: String,
    pub made_with: MadeWith,
    /// What "Other" stands for.
    pub other: String,
}

impl NewProject {
    pub fn new(kind: ProjectKind, place: Option<PathBuf>) -> NewProject {
        NewProject { kind, name: String::new(), place, description: String::new(), goals: String::new(), made_with: MadeWith::TurboDot, other: String::new() }
    }

    /// The project's own folder: "Moon Lander" gets `moon-lander`, which every
    /// system and every tool takes. `None`: there is no place yet, or no name
    /// with a letter or a number in it.
    pub fn folder(&self) -> Option<PathBuf> {
        let name: String = slug(&self.name);
        if name.is_empty() { None } else { Some(self.place.as_ref()?.join(name)) }
    }

    /// Whether everything is there that Create needs.
    pub fn is_whole(&self) -> bool {
        self.folder().is_some() && (self.made_with != MadeWith::Other || !self.other.trim().is_empty())
    }

    /// The template Claude starts from: a folder of `templates/`.
    pub fn template(&self) -> &'static str {
        match (self.made_with, self.kind) {
            (MadeWith::TurboDot, ProjectKind::Game) => "turbodot-game",
            (MadeWith::TurboDot, ProjectKind::App) => "turbodot-app",
            (MadeWith::Html, _) => "html",
            (MadeWith::Svelte, _) => "svelte",
            (MadeWith::Godot, _) => "godot",
            (MadeWith::Unreal, _) => "unreal",
            (MadeWith::Other, _) => "other",
        }
    }

    fn made_with_words(&self) -> &str {
        match self.made_with {
            MadeWith::TurboDot => "TurboDot + Gogo UI",
            MadeWith::Html => "HTML + JavaScript",
            MadeWith::Svelte => "Svelte + TypeScript",
            MadeWith::Godot => "Godot",
            MadeWith::Unreal => "Unreal",
            MadeWith::Other => self.other.trim(),
        }
    }

    /// Whether the project's folder can be made. Returns why not, in words for
    /// the person.
    pub fn check_folder(&self) -> Result<PathBuf, String> {
        let folder: PathBuf = self.folder().ok_or("Type a name.")?;
        path_named("", &slug(&self.name))?;
        if has_files(&folder) {
            return Err(format!("{} has files in it. Pick another name, or open it with Open Existing.", folder.display()));
        }
        Ok(folder)
    }

    /// Makes the project's folder, a Git repository of its own unless it lies
    /// in one already.
    ///
    /// Needed before Claude starts: what stays on this PC is left out of Git as
    /// the project opens (`project_setup`), and that needs the repository.
    ///
    /// Returns the folder, or why there is none, in words for the person.
    pub fn make_folder(&self, programs: &dyn Programs) -> Result<PathBuf, String> {
        let folder: PathBuf = self.check_folder()?;
        std::fs::create_dir_all(&folder).map_err(|why| cannot(format!("create folder `{}`", folder.display()), why))?;
        if !is_in_git(&folder) {
            programs.make_repository(&folder)?;
        }
        Ok(folder)
    }

    /// What the project's first session is told, as the person would say it: it
    /// is the first message of its chat.
    pub fn first_message(&self) -> String {
        let mut out: String = format!("Make a new {} in this folder: {}", self.kind.word(), self.name.trim());
        for (title, text) in [("", &self.description), ("Goals:\n", &self.goals)] {
            if !text.trim().is_empty() {
                out.push_str(&format!("\n\n{title}{}", text.trim()));
            }
        }
        out.push_str(&format!("\n\nMade with: {}\n\nThe template is here already: use the `new-project` skill.", self.made_with_words()));
        out
    }
}

/// Whether `folder` is there with something in it.
fn has_files(folder: &Path) -> bool {
    std::fs::read_dir(folder).is_ok_and(|mut entries| entries.next().is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lander() -> NewProject {
        NewProject { name: " Moon Lander ".to_string(), ..NewProject::new(ProjectKind::Game, Some(PathBuf::from("games"))) }
    }

    #[test]
    fn a_project_s_folder_is_named_after_it() {
        let folder = |name: &str| NewProject { name: name.to_string(), ..lander() }.folder();
        assert_eq!(folder("Moon Lander"), Some(PathBuf::from("games").join("moon-lander")));
        assert_eq!(folder("Луна 2"), Some(PathBuf::from("games").join("луна-2")));
        assert_eq!((folder("  "), folder("!?")), (None, None));
        assert_eq!(NewProject { place: None, ..lander() }.folder(), None);
    }

    #[test]
    fn other_needs_a_name_too() {
        let other = |words: &str| NewProject { made_with: MadeWith::Other, other: words.to_string(), ..lander() };
        assert_eq!((lander().is_whole(), other(" ").is_whole(), other("Bevy").is_whole()), (true, false, true));
    }

    #[test]
    fn the_first_message_says_what_was_typed_and_no_more() {
        assert_eq!(lander().first_message(), "Make a new game in this folder: Moon Lander\n\nMade with: TurboDot + Gogo UI\n\nThe template is here already: use the `new-project` skill.");
        let notes: NewProject = NewProject { name: "Notes".to_string(), description: "Notes that find themselves.\n".to_string(), goals: "Opens at once.\nWorks offline.".to_string(), made_with: MadeWith::Other, other: "Tauri".to_string(), ..NewProject::new(ProjectKind::App, None) };
        assert_eq!(notes.first_message(), "Make a new app in this folder: Notes\n\nNotes that find themselves.\n\nGoals:\nOpens at once.\nWorks offline.\n\nMade with: Tauri\n\nThe template is here already: use the `new-project` skill.");
    }
}
