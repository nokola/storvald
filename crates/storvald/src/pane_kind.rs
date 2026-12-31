//! What a pane of a project's page shows, told by its path among the open
//! files.

use std::path::Path;

use crate::sessions::session_of_chat;
use crate::terminal::terminal_of_path;

/// The path of the pane of the program that runs live. No file has it: `:`
/// comes after a drive's letter alone.
pub const LIVE_PATH: &str = "live:";

/// The path of the pane of a project's tree, the pane "Project", where it
/// is a guest in another project's page (`guest_path`). No file has it: `:`
/// comes after a drive's letter alone.
pub const TREE_PATH: &str = "tree:";

/// The path of the pane of a project's tab "Create" (`create_page`): it has
/// one. No file has it: `:` comes after a drive's letter alone.
pub const CREATE_PATH: &str = "create:";

/// What the path of a guest's pane starts with. No file has it: `:` comes
/// after a drive's letter alone.
const GUEST: &str = "guest:";

/// The path a project's page has for the pane of ANOTHER project that shows
/// in it as a guest: the pane with the path `path` in the project in
/// `project`.
///
/// Needed so the pane says whose it is among the open files of the page it
/// shows in: its own project lists it, names its tab and closes it.
pub fn guest_path(project: &Path, path: &str) -> String {
    // The path first: none has a `|`, and a folder may.
    format!("{GUEST}{path}|{}", project.display())
}

/// The folder of the project the pane at `path` is of, and its path there:
/// that of `guest_path`, else `own`, the folder of the project whose page
/// has `path`, and `path` itself.
///
/// Needed because every pane is of a project, whichever project's page it
/// lies in.
pub fn project_and_path<'a>(path: &'a str, own: &'a Path) -> (&'a Path, &'a str) {
    match PaneKind::of(path) {
        PaneKind::Guest { path, project } => (Path::new(project), path),
        _ => (own, path),
    }
}

/// Whether the pane at `path` shows a tree: the project's own, or that of
/// another project, a guest.
pub fn is_tree(path: &str) -> bool {
    project_and_path(path, Path::new("")).1 == TREE_PATH
}

/// What a pane shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PaneKind<'a> {
    File,
    /// The chat of the session in this folder.
    Chat(&'a str),
    /// The terminal with this number.
    Terminal(u32),
    /// The project's program, which runs live (`live_run`).
    Live,
    /// The project's tab "Create".
    Create,
    /// The project's tree. Its own project's page writes its pane by
    /// itself: the path is among open files only where the tree is a guest.
    Tree,
    /// A pane of another project, a guest here (`guest_path`): its path in
    /// that project, and that project's folder.
    Guest { path: &'a str, project: &'a str },
}

impl PaneKind<'_> {
    /// The kind of the pane with the path `path`.
    pub fn of(path: &str) -> PaneKind<'_> {
        if path == LIVE_PATH {
            return PaneKind::Live;
        }
        if path == CREATE_PATH {
            return PaneKind::Create;
        }
        if path == TREE_PATH {
            return PaneKind::Tree;
        }
        if let Some((path, project)) = path.strip_prefix(GUEST).and_then(|guest| guest.split_once('|')) {
            return PaneKind::Guest { path, project };
        }
        match terminal_of_path(path) {
            Some(id) => PaneKind::Terminal(id),
            None => session_of_chat(path).map_or(PaneKind::File, PaneKind::Chat),
        }
    }

    /// Whether it shows something that is on the disk under its path: a file,
    /// or a chat, which is one too.
    pub fn is_on_disk(self) -> bool {
        matches!(self, PaneKind::File | PaneKind::Chat(_))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sessions::chat_path;
    use crate::terminal::terminal_path;

    #[test]
    fn a_path_says_what_its_pane_shows() {
        let (chat, terminal): (String, String) = (chat_path("2026-12-20"), terminal_path(3));
        assert_eq!([chat.as_str(), &terminal, LIVE_PATH, "src/main.rs"].map(PaneKind::of), [PaneKind::Chat("2026-12-20"), PaneKind::Terminal(3), PaneKind::Live, PaneKind::File]);
        assert_eq!((PaneKind::of(TREE_PATH), PaneKind::of(TREE_PATH).is_on_disk()), (PaneKind::Tree, false));
        assert_eq!((PaneKind::of(CREATE_PATH), PaneKind::of(CREATE_PATH).is_on_disk()), (PaneKind::Create, false));
        assert_eq!([chat.as_str(), &terminal, LIVE_PATH, "src/main.rs"].map(|path| PaneKind::of(path).is_on_disk()), [true, false, false, true]);
        // A guest says its path in its own project and that project's folder, one with a `|` in its name too.
        let guest: String = guest_path(Path::new("/home/ann/moon|lander"), &terminal);
        assert_eq!(PaneKind::of(&guest), PaneKind::Guest { path: &terminal, project: "/home/ann/moon|lander" });
        assert!(!PaneKind::of(&guest).is_on_disk());
        let rover: &Path = Path::new("/home/ann/rover");
        assert_eq!((project_and_path(&guest, rover), project_and_path("src/main.rs", rover)), ((Path::new("/home/ann/moon|lander"), terminal.as_str()), (rover, "src/main.rs")));
    }
}
