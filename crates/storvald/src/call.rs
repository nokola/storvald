//! What a call of the `storvald` command asks for.

use std::path::PathBuf;

use crate::key_folder::{self, KEY_FOLDER};
use crate::live_program::{LIVE, LIVE_USAGE, RINKO};
use crate::page_commands::{CHECK_PAGES, DRAW_PAGE, DRAW_USAGE, DrawPage};

/// The command Claude Code runs at a session's start (`sessions`).
pub const SESSION_NOTES: &str = "session-notes";

/// What one call of the command asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum Call {
    /// A bare `storvald`: open the window.
    Window,
    /// `self-check`: make the pages with no window, lay them out, and say
    /// that this program starts (`turbodot::updates::SELF_CHECK`).
    SelfCheck,
    /// `keeper <data folder>`: run the programs of the window whose data is
    /// in that folder, so they outlive it (`keeper`).
    Keeper(PathBuf),
    /// `--help`, `-h`, `--version` or `-V`: say what this version is.
    Note,
    /// `session-notes <folder>`: print what Claude is told of the session
    /// in that folder.
    SessionNotes(PathBuf),
    /// `check-pages [<file or folder>…]`: list the mistakes of the `.gogo`
    /// pages there, of every page of this folder when none is named.
    CheckPages(Vec<PathBuf>),
    /// `draw-page <file.gogo> …`: draw a page into a picture file.
    DrawPage(DrawPage),
    /// `live <words>`: ask the program that runs live in this folder.
    Live(Vec<String>),
    /// `rinko <words>`, of a program that has no Rinko in it: one that has does
    /// what they say before it comes here.
    Rinko,
    /// `key-folder [<folder>]`: say where the person keeps their signing keys,
    /// or keep that folder for them (`key_folder`).
    KeyFolder(Option<PathBuf>),
    /// A command written wrong: what is wrong, and how it is written.
    Misused(String),
    /// Anything else: a command this version does not have, as written.
    Unknown(String),
}

impl Call {
    /// Reads the words after the program's name.
    ///
    /// Needed so a script or an AI agent that calls a command this version
    /// does not have gets a failure, not a window, and not a success that
    /// did nothing.
    pub fn parse(args: &[String]) -> Call {
        if args.is_empty() {
            return Call::Window;
        }
        if args.iter().all(|arg| matches!(arg.as_str(), "--help" | "-h" | "--version" | "-V")) {
            return Call::Note;
        }
        match args {
            [name, places @ ..] if name == CHECK_PAGES => return Call::CheckPages(places.iter().map(PathBuf::from).collect()),
            [name, words @ ..] if name == DRAW_PAGE => return DrawPage::parse(words).map_or_else(|why| Call::Misused(format!("{why}\n{DRAW_USAGE}")), Call::DrawPage),
            [name] if name == LIVE => return Call::Misused(format!("ask for something\n{LIVE_USAGE}")),
            [name, words @ ..] if name == LIVE => return Call::Live(words.to_vec()),
            [name, ..] if name == RINKO => return Call::Rinko,
            [name] if name == KEY_FOLDER => return Call::KeyFolder(None),
            [name, folder] if name == KEY_FOLDER => return Call::KeyFolder(Some(PathBuf::from(folder))),
            [name, ..] if name == KEY_FOLDER => return Call::Misused(format!("put quotes around the folder\n{}", key_folder::USAGE)),
            [name, folder] if name == SESSION_NOTES => return Call::SessionNotes(PathBuf::from(folder)),
            [name] if name == turbodot::updates::SELF_CHECK => return Call::SelfCheck,
            [name, folder] if name == crate::keeper::KEEPER => return Call::Keeper(PathBuf::from(folder)),
            _ => {}
        }
        Call::Unknown(args.join(" "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(args: &[&str]) -> Call {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        Call::parse(&args)
    }

    /// A bare call opens the window. The window itself is not opened
    /// here: a test machine may have no screen.
    #[test]
    fn a_bare_call_asks_for_the_window() {
        assert_eq!(call(&[]), Call::Window);
    }

    #[test]
    fn a_new_program_is_asked_whether_it_starts() {
        assert_eq!(call(&["self-check"]), Call::SelfCheck);
    }

    #[test]
    fn a_keeper_is_started_for_a_data_folder() {
        assert_eq!(call(&["keeper", "C:/d"]), Call::Keeper(PathBuf::from("C:/d")));
        assert_eq!(call(&["keeper"]), Call::Unknown("keeper".to_string()));
    }

    #[test]
    fn help_and_version_ask_for_the_note() {
        for arg in ["--help", "-h", "--version", "-V"] {
            assert_eq!(call(&[arg]), Call::Note, "{arg}");
        }
    }

    #[test]
    fn the_folder_of_the_keys_is_asked_for_or_kept() {
        assert_eq!((call(&["key-folder"]), call(&["key-folder", "E:/keys"])), (Call::KeyFolder(None), Call::KeyFolder(Some(PathBuf::from("E:/keys")))));
        assert!(matches!(call(&["key-folder", "E:/my", "keys"]), Call::Misused(_)), "a space with no quotes");
    }

    #[test]
    fn a_session_asks_for_its_notes_by_its_folder() {
        assert_eq!(call(&["session-notes", "C:/g/s"]), Call::SessionNotes(PathBuf::from("C:/g/s")));
        assert_eq!(call(&["session-notes"]), Call::Unknown("session-notes".to_string()), "of which session?");
    }

    #[test]
    fn pages_are_checked_and_drawn() {
        assert_eq!(call(&["check-pages"]), Call::CheckPages(Vec::new()));
        assert_eq!(call(&["check-pages", "ui", "a.gogo"]), Call::CheckPages(vec![PathBuf::from("ui"), PathBuf::from("a.gogo")]));
        assert!(matches!(call(&["draw-page", "a.gogo"]), Call::DrawPage(page) if page.file.to_str() == Some("a.gogo")));
        assert!(matches!(call(&["draw-page"]), Call::Misused(why) if why.starts_with("name a .gogo file\nstorvald draw-page <file.gogo>")));
    }

    /// The words go on as they are: Rinko and the program know them.
    #[test]
    fn a_program_that_runs_live_is_asked() {
        assert_eq!(call(&["live", "press save, page"]), Call::Live(vec!["press save, page".to_string()]));
        assert_eq!(call(&["live", "start", "again"]), Call::Live(vec!["start".to_string(), "again".to_string()]));
        assert!(matches!(call(&["live"]), Call::Misused(why) if why.starts_with("ask for something\nstorvald live ")));
    }

    #[test]
    fn any_other_word_is_a_command_this_version_does_not_have() {
        assert_eq!(call(&["go"]), Call::Unknown("go".to_string()));
        assert_eq!(call(&["--version", "go"]), Call::Unknown("--version go".to_string()));
    }
}
