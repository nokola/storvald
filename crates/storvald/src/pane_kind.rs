//! What a pane of a project's page shows, told by its path among the open
//! files.

use crate::sessions::session_of_chat;
use crate::terminal::terminal_of_path;

/// The path of the pane of the program that runs live. No file has it: `:`
/// comes after a drive's letter alone.
pub const LIVE_PATH: &str = "live:";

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
}

impl PaneKind<'_> {
    /// The kind of the pane with the path `path`.
    pub fn of(path: &str) -> PaneKind<'_> {
        if path == LIVE_PATH {
            return PaneKind::Live;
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
        assert_eq!([chat.as_str(), &terminal, LIVE_PATH, "src/main.rs"].map(|path| PaneKind::of(path).is_on_disk()), [true, false, false, true]);
    }
}
