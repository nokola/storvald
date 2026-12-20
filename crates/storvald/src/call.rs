//! What a call of the `storvald` command asks for.

use std::path::PathBuf;

/// The command Claude Code runs at a session's start (`sessions`).
pub const SESSION_NOTES: &str = "session-notes";

/// What one call of the command asks for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Call {
    /// A bare `storvald`: open the window. With `--data-folder <folder>`:
    /// on the data in that folder, not in Storvald's own (`update::DATA_FOLDER`).
    Window(Option<PathBuf>),
    /// `self-check`: make the pages with no window, lay them out, and say
    /// that this program starts (`update::SELF_CHECK`).
    SelfCheck,
    /// `keeper <data folder>`: run the programs of the window whose data is
    /// in that folder, so they outlive it (`keeper`).
    Keeper(PathBuf),
    /// `--help`, `-h`, `--version` or `-V`: say what this version is.
    Note,
    /// `session-notes <folder>`: print what Claude is told of the session
    /// in that folder.
    SessionNotes(PathBuf),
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
            return Call::Window(None);
        }
        if args.iter().all(|arg| matches!(arg.as_str(), "--help" | "-h" | "--version" | "-V")) {
            return Call::Note;
        }
        match args {
            [name, folder] if name == SESSION_NOTES => return Call::SessionNotes(PathBuf::from(folder)),
            [name, folder] if name == crate::update::DATA_FOLDER => return Call::Window(Some(PathBuf::from(folder))),
            [name] if name == crate::update::SELF_CHECK => return Call::SelfCheck,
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
        assert_eq!(call(&[]), Call::Window(None));
        assert_eq!(call(&["--data-folder", "C:/d"]), Call::Window(Some(PathBuf::from("C:/d"))));
        assert_eq!(call(&["--data-folder"]), Call::Unknown("--data-folder".to_string()), "which folder?");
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
    fn a_session_asks_for_its_notes_by_its_folder() {
        assert_eq!(call(&["session-notes", "C:/g/s"]), Call::SessionNotes(PathBuf::from("C:/g/s")));
        assert_eq!(call(&["session-notes"]), Call::Unknown("session-notes".to_string()), "of which session?");
    }

    #[test]
    fn any_other_word_is_a_command_this_version_does_not_have() {
        assert_eq!(call(&["go"]), Call::Unknown("go".to_string()));
        assert_eq!(call(&["--version", "go"]), Call::Unknown("--version go".to_string()));
    }
}
