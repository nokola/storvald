//! What ends when Storvald's window closes now: Claude in the middle of its
//! turn, commands that run in terminals, and what was typed in a file that
//! can neither be saved nor kept (`kept_typing`). The window asks before it
//! closes over them (`shell_page`, docs/todo-claude.md/CL42).
//!
//! What waits for the person counts as nothing: a `claude` between two
//! messages goes on from "Earlier" at the next start, and a shell with no
//! command at work has nothing to lose.

use std::time::Duration;

use crate::AppState;
use crate::sessions::sessions_of;
use crate::terminal::Terminal;

/// A `claude` in a terminal that wrote nothing for this long waits for the
/// person: while it works, its screen counts the seconds.
const WROTE_WITHIN: Duration = Duration::from_secs(3);

/// What is at work in Storvald's window.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AtWork {
    /// The sessions, in a chat or in a terminal, in which Claude has not
    /// ended its turn.
    pub claudes: usize,
    /// The other terminals with a command at work.
    pub commands: usize,
}

impl AtWork {
    /// What is at work now, in the open projects and in those whose tab was
    /// closed.
    pub fn of(app: &AppState) -> AtWork {
        let in_chats: usize = app.chats.iter().filter(|chat| chat.status().is_some_and(|status| status != "idle")).count();
        let (in_terminals, commands): (Vec<&Terminal>, Vec<&Terminal>) = app.terminals.iter().map(|terminal| &**terminal).filter(|terminal| is_at_work(app, terminal)).partition(|terminal| terminal.has_claude());
        AtWork { claudes: in_chats + in_terminals.len(), commands: commands.len() }
    }

    /// Whether nothing is lost when the window closes now.
    pub fn is_nothing(self) -> bool {
        self == AtWork::default()
    }

    /// What is at work, in a sentence for the person.
    pub fn in_words(self) -> String {
        let claude: Option<String> = match self.claudes {
            0 => None,
            1 => Some("Claude is still working".to_string()),
            count => Some(format!("Claude is still working in {count} sessions")),
        };
        let commands: Option<String> = match self.commands {
            0 => None,
            1 => Some("a command is still running in a terminal".to_string()),
            count => Some(format!("commands are still running in {count} terminals")),
        };
        let said: String = [claude, commands].into_iter().flatten().collect::<Vec<_>>().join(", and ");
        let mut letters = said.chars();
        letters.next().map(|first| format!("{}{}.", first.to_uppercase(), letters.as_str())).unwrap_or_default()
    }
}

/// That what the person typed in the files called `names` is not saved, in a
/// sentence for them. "" with none.
pub fn unsaved_in_words(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => format!("Your changes in {one} are not saved."),
        many => format!("Your changes in {} files are not saved: {}.", many.len(), many.join(", ")),
    }
}

/// Whether the program in `terminal` is at work: a shell with a command in it,
/// or a `claude` the person said something to that writes. A `claude` typed into
/// the shell is no command: one that waits for the next message has nothing to
/// lose.
fn is_at_work(app: &AppState, terminal: &Terminal) -> bool {
    let Some(pid) = terminal.pid().filter(|_| !terminal.has_ended()) else { return false };
    let Some(session) = &terminal.session else {
        if terminal.has_claude() {
            return terminal.wrote_within(WROTE_WITHIN);
        }
        return app.programs.as_ref().is_some_and(|programs| programs.has_started_any(pid));
    };
    let was_used = || app.claude_folder.as_ref().is_none_or(|claude_folder| sessions_of(&terminal.project).iter().any(|kept| kept.folder == *session && kept.was_used(&terminal.project, claude_folder)));
    terminal.wrote_within(WROTE_WITHIN) && was_used()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_person_reads_what_is_not_saved() {
        assert_eq!(unsaved_in_words(&[]), "");
        assert_eq!(unsaved_in_words(&["main.rs"]), "Your changes in main.rs are not saved.");
        assert_eq!(unsaved_in_words(&["main.rs", "a.md"]), "Your changes in 2 files are not saved: main.rs, a.md.");
    }

    /// The sentence names what is at work and how many, and says nothing of
    /// what is not.
    #[test]
    fn the_person_reads_what_is_at_work() {
        let says = |claudes: usize, commands: usize| AtWork { claudes, commands }.in_words();
        assert_eq!(says(1, 0), "Claude is still working.");
        assert_eq!(says(2, 0), "Claude is still working in 2 sessions.");
        assert_eq!(says(0, 1), "A command is still running in a terminal.");
        assert_eq!(says(0, 3), "Commands are still running in 3 terminals.");
        assert_eq!(says(2, 1), "Claude is still working in 2 sessions, and a command is still running in a terminal.");
        assert_eq!(says(0, 0), "");
    }
}
