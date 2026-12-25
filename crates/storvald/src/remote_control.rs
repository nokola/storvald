//! Remote Control stays as the person left it: a chat that has it on keeps that
//! in its session's folder, and has it on again once Storvald was closed and
//! opened, whether its tab is open or not.
//!
//! Needed because a chat's program ends with Storvald. The person's phone says
//! "disconnected" then, and went on saying so with Storvald open again, until
//! they turned the switch on in each chat.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::chat::{Chat, ChatStart};
use crate::programs::Programs;
use crate::sessions::{Session, sessions_of};

/// In a session's folder while Remote Control is on in its chat. Nothing is in
/// it.
const FILE_NAME: &str = "remote-control-is-on";

/// How long a chat may take to connect before the next one starts.
const LONGEST_CONNECT: Duration = Duration::from_secs(10);

/// How long another program may take to end that has the same conversation: the
/// chat's own of before, when Storvald was closed a moment ago.
const LONGEST_END: Duration = Duration::from_secs(10);

/// Whether the person left it on in the chat whose session's folder is `session`.
pub(crate) fn is_left_on(session: &Path) -> bool {
    session.join(FILE_NAME).exists()
}

/// Keeps for the next start whether it is on in the chat whose session's folder
/// is `session`.
pub(crate) fn note(session: &Path, is_on: bool) {
    if is_on == is_left_on(session) {
        return;
    }
    let file = session.join(FILE_NAME);
    // An error: the next start has it as it was before.
    let _ = if is_on { std::fs::write(file, "") } else { std::fs::remove_file(file) };
}

/// The sessions of the project in `project` in whose chat it was left on, by
/// their folders' names. Reads the disk.
pub(crate) fn left_on_in(project: &Path) -> impl Iterator<Item = String> {
    sessions_of(project).into_iter().filter(|session| is_left_on(&session.path(project))).map(|session| session.folder)
}

/// Starts the program of each of `chats` that does not run, one after another,
/// which turns Remote Control on (`Chat::start`). `find`: as `Chat::start` has
/// it.
///
/// WARNING: takes seconds for each: call it on a thread.
pub(crate) fn turn_on_again(chats: &[Arc<Chat>], programs: &Arc<dyn Programs>, find: impl Fn(&Chat) -> Result<ChatStart, String>) {
    for chat in chats.iter().filter(|chat| is_free(chat, programs)) {
        chat.start_here(programs, &find);
        let started: Instant = Instant::now();
        while chat.is_connecting() && started.elapsed() < LONGEST_CONNECT {
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// Waits while another program has the conversation of `chat`: two on one
/// conversation lose messages. One that keeps it longer has its start refused,
/// and the chat says where it is open (`ClaudeStarter::start`).
///
/// Returns false when nobody can say which programs run: it does not start then.
fn is_free(chat: &Chat, programs: &Arc<dyn Programs>) -> bool {
    if programs.kept().iter().any(|run| run.key == chat.keeper_key()) {
        return true;
    }
    let sessions: Vec<Session> = sessions_of(&chat.project);
    let Some(id) = sessions.iter().find(|session| session.folder == chat.session).and_then(Session::conversation) else { return false };
    let started: Instant = Instant::now();
    loop {
        let Ok(live) = programs.sessions() else { return false };
        if started.elapsed() > LONGEST_END || live.iter().all(|live| live.id != id) {
            return true;
        }
        std::thread::sleep(Duration::from_secs(1));
    }
}
