//! The sessions Storvald started in a project, kept in the project: a folder
//! each in `.storvald/sessions`, which Git leaves out.
//!
//! Needed because Claude Code lists only the sessions that run, and keeps
//! past ones in files of its own, whose form it does not document
//! (docs/todo-claude.md/CL22).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::claude_code::{Conversation, is_made_up};
use crate::conversations::file_of;
use crate::live_program::RINKO_VARIABLE;
use crate::settings::write_whole;

/// The folder of the sessions, from the project's folder.
const SESSIONS_FOLDER: &str = ".storvald/sessions";

/// What Storvald keeps of a session, in its folder.
const FILE_NAME: &str = "session.json";

/// The session's notes: the person's, and the AI's.
const HUMAN_NOTES: &str = "notes-human.md";
const AI_NOTES: &str = "notes-ai.md";

/// How long the name in a folder's name is at most.
const NAME_LETTERS: usize = 40;

/// The variable that says where Storvald's program is, for what a session's
/// `claude` runs.
const PROGRAM_VARIABLE: &str = "STORVALD";

/// How many letters of notes Claude Code takes from a hook.
const NOTES_LETTERS: usize = 9_000;

/// A session Storvald started.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Session {
    /// Its folder's name: when it started, and what it was called then
    /// (`2026-12-18-2214-boss-fight`). Never changes.
    #[serde(skip)]
    pub folder: String,
    /// What it is called: the person's name for it, or the one Claude Code
    /// gave it. `None`: neither yet.
    pub name: Option<String>,
    /// The ids of its conversations with Claude Code, the first one first:
    /// one piece of work can take several.
    pub conversations: Vec<String>,
}

impl Session {
    /// What its row says: its name, or when it started (`2026-12-18 22:14`).
    pub fn title(&self) -> String {
        if let Some(name) = &self.name {
            return name.clone();
        }
        let stamp: &str = self.folder.get(..15).unwrap_or(&self.folder);
        match (stamp.get(..10), stamp.get(11..13), stamp.get(13..15)) {
            (Some(day), Some(hour), Some(minute)) => format!("{day} {hour}:{minute}"),
            _ => self.folder.clone(),
        }
    }

    /// What its row and its tab say while it runs: its name, or that it is new,
    /// until Claude Code names it after the first message.
    pub fn title_while_it_runs(&self) -> String {
        self.name.clone().unwrap_or_else(|| "New session".to_string())
    }

    /// When it was started, in seconds since 1970, by its folder's name.
    pub fn started(&self) -> Option<i64> {
        let time = jiff::civil::DateTime::strptime("%Y-%m-%d-%H%M", self.folder.get(..15)?).ok()?;
        Some(time.to_zoned_datetime(jiff::tz::TimeZone::system()).ok()?.timestamp().as_second())
    }

    /// Whether there is something in it to go on with, of the project in
    /// `project`: words said to Claude, or notes. `claude_folder`: where
    /// Claude Code keeps its conversations.
    ///
    /// Needed because Claude Code writes a conversation's file with its first
    /// message: a session closed before that shows "No conversation found" when
    /// it is opened again (docs/todo-claude.md/CL37).
    pub fn was_used(&self, project: &Path, claude_folder: &Path) -> bool {
        let folder: PathBuf = self.path(project);
        let has_words = |file: &&str| std::fs::read_to_string(folder.join(file)).is_ok_and(|text| !text.trim().is_empty());
        [HUMAN_NOTES, AI_NOTES, crate::chat::FILE_NAME].iter().any(has_words) || self.conversations.iter().any(|id| file_of(claude_folder, project, id).is_some())
    }

    /// The conversation it goes on with: its last.
    pub fn conversation(&self) -> Option<&str> {
        self.conversations.last().map(String::as_str)
    }

    /// The conversation a terminal goes on with, in the project in `project`.
    ///
    /// Claude Code has none when nothing was said in it, and deletes one that
    /// nobody used for a month: a new one starts then, with the session's name
    /// and its notes.
    ///
    /// Returns why there is none, in words for the person.
    pub fn to_go_on(&self, project: &Path, claude_folder: Option<&Path>) -> Result<Conversation<'_>, String> {
        let id: &str = self.conversation().ok_or_else(|| format!("{} names no conversation to go on with.", self.path(project).display()))?;
        let is_kept: bool = claude_folder.is_none_or(|claude_folder| file_of(claude_folder, project, id).is_some());
        Ok(if is_kept { Conversation::GoOn(id) } else { Conversation::New(id) })
    }

    /// Its folder, in the project in `project`.
    pub fn path(&self, project: &Path) -> PathBuf {
        project.join(SESSIONS_FOLDER).join(&self.folder)
    }

    /// Its chat's file, from the project's folder, when it is a chat inside
    /// Storvald; `None` for a session in a terminal.
    pub fn chat(&self, project: &Path) -> Option<String> {
        let path: String = chat_path(&self.folder);
        project.join(&path).is_file().then_some(path)
    }

    /// Writes what is kept of it into its folder.
    ///
    /// Returns why it could not be written, in the OS's words.
    pub fn write(&self, project: &Path) -> Result<(), String> {
        write_whole(&self.path(project).join(FILE_NAME), self)
    }
}

/// The file of the chat of the session in the folder `session`, from the
/// project's folder.
pub fn chat_path(session: &str) -> String {
    format!("{SESSIONS_FOLDER}/{session}/{}", crate::chat::FILE_NAME)
}

/// The folder in a session's folder with the long texts its chat shows cut
/// (`cut_text`).
pub const SAID: &str = "said";

/// That folder of the session in the folder `session`, from the project's
/// folder.
pub fn said_folder(session: &str) -> String {
    format!("{SESSIONS_FOLDER}/{session}/{SAID}")
}

/// The folder's name of the session that the file at `path`, from the project's
/// folder, lies in: its chat, a long text of the chat (`said_folder`), a picture
/// in it, its notes. `None` for any other file.
pub fn session_of_file(path: &str) -> Option<&str> {
    path.strip_prefix(SESSIONS_FOLDER)?.strip_prefix('/')?.split_once('/').map(|(session, _)| session).filter(|session| !session.is_empty())
}

/// The folder's name of the session whose chat the file at `path`, from the
/// project's folder, is; `None` for any other file.
pub fn session_of_chat(path: &str) -> Option<&str> {
    path.strip_prefix(SESSIONS_FOLDER)?.strip_prefix('/')?.strip_suffix(crate::chat::FILE_NAME)?.strip_suffix('/').filter(|session| !session.is_empty() && !session.contains('/'))
}

/// `name` as a part of a folder's name: small letters and numbers, a dash
/// between words, `NAME_LETTERS` at most. "" when it has no letter.
pub(crate) fn slug(name: &str) -> String {
    let mut out: String = String::new();
    for letter in name.chars().flat_map(char::to_lowercase) {
        if letter.is_alphanumeric() {
            out.push(letter);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let cut: String = out.chars().take(NAME_LETTERS).collect();
    cut.trim_end_matches('-').to_string()
}

/// The date and the time now, as a session's folder begins: `2026-12-18-2214`.
pub fn stamp_now() -> String {
    jiff::ZonedDateTime::now().strftime("%Y-%m-%d-%H%M").to_string()
}

/// Makes the folder of a new session of the project in `project`, started at
/// `stamp` (`stamp_now`), called `name` ("": not called anything), with the
/// conversation `id`.
///
/// Returns the session, or why its folder could not be made.
pub fn make_session(project: &Path, stamp: &str, name: &str, id: &str) -> Result<Session, String> {
    let all: PathBuf = project.join(SESSIONS_FOLDER);
    std::fs::create_dir_all(&all).map_err(|e| format!("{}: {e}", all.display()))?;
    // The folder says itself that Git leaves it out, so no file of the
    // project is changed for it.
    let ignore: PathBuf = all.join(".gitignore");
    if !ignore.exists() {
        std::fs::write(&ignore, "# Storvald's copy of its sessions stays on this PC.\n*\n").map_err(|e| format!("{}: {e}", ignore.display()))?;
    }
    let name: &str = name.trim();
    let slug: String = slug(name);
    let wanted: String = if slug.is_empty() { stamp.to_string() } else { format!("{stamp}-{slug}") };
    let mut folder: String = wanted.clone();
    let mut number: u32 = 2;
    // `create_dir` fails for one that is there: two sessions of one minute.
    while let Err(why) = std::fs::create_dir(all.join(&folder)) {
        if why.kind() != std::io::ErrorKind::AlreadyExists {
            return Err(format!("{}: {why}", all.join(&folder).display()));
        }
        folder = format!("{wanted}-{number}");
        number += 1;
    }
    let session: Session = Session { folder, name: (!name.is_empty()).then(|| name.to_string()), conversations: vec![id.to_string()] };
    session.write(project)?;
    Ok(session)
}

/// The sessions Storvald started in the project in `project`, the last one
/// first. One whose file cannot be read is left out.
pub fn sessions_of(project: &Path) -> Vec<Session> {
    let all: PathBuf = project.join(SESSIONS_FOLDER);
    let Ok(entries) = std::fs::read_dir(&all) else { return Vec::new() };
    let mut sessions: Vec<Session> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let folder: String = entry.file_name().to_string_lossy().into_owned();
            let json: String = std::fs::read_to_string(entry.path().join(FILE_NAME)).ok()?;
            let session: Session = serde_json::from_str(&json).ok()?;
            // Storvald kept such a name once, in place of the one Claude gives.
            let name: Option<String> = session.name.filter(|name| !is_made_up(name, project));
            Some(Session { folder, name, conversations: session.conversations })
        })
        .collect();
    sessions.sort_by(|a, b| b.folder.cmp(&a.folder));
    sessions
}

/// Writes the settings a session's `claude` starts with into the session's
/// folder `folder`: at its start, and again once its conversation was made
/// short, Claude Code asks `storvald` (at `storvald_program`) for the
/// session's notes. The variable `STORVALD` of all that `claude` runs is that
/// program: skills have Claude call it (`system/skills/see-pages`). `rinko`: the
/// one Storvald uses, when it is another program: `storvald live` uses it too.
///
/// Needed in a file: a terminal's own rules for quotes would break them in
/// the command.
///
/// Returns the file, or why it could not be written.
pub fn write_settings(folder: &Path, storvald_program: &Path, rinko: Option<&Path>) -> Result<PathBuf, String> {
    // Git Bash runs the command on Windows: with `/`, its quotes are plain.
    let text = |path: &Path| path.display().to_string().replace('\\', "/");
    let command: String = format!("\"{}\" {} \"{}\"", text(storvald_program), crate::call::SESSION_NOTES, text(folder));
    let mut env = serde_json::json!({ PROGRAM_VARIABLE: text(storvald_program) });
    if let Some(rinko) = rinko {
        env[RINKO_VARIABLE] = text(rinko).into();
    }
    let settings = serde_json::json!({ "env": env, "hooks": { "SessionStart": [{ "hooks": [{ "type": "command", "command": command }] }] } });
    let file: PathBuf = folder.join("claude-settings.json");
    write_whole(&file, &settings)?;
    Ok(file)
}

/// What Claude reads at a session's start: where its notes are, and what
/// they say. `folder` is the session's.
///
/// Notes longer than `NOTES_LETTERS` keep their end: the last thing written
/// is the last thing done.
pub fn notes_for_claude(folder: &Path) -> String {
    let shown: String = folder.display().to_string().replace('\\', "/");
    let mut out: String = format!("This session's folder is `{shown}`, on this PC only. Keep in its `{AI_NOTES}` what the rest of this work needs: decisions, what is done, what is next. You read it here again after a compaction. `{HUMAN_NOTES}` beside it is the person's: never change it.\n");
    let room: usize = NOTES_LETTERS / 2;
    for (file, whose) in [(HUMAN_NOTES, "The person's notes"), (AI_NOTES, "Your notes")] {
        let Ok(text) = std::fs::read_to_string(folder.join(file)) else { continue };
        let text: &str = text.trim();
        if text.is_empty() {
            continue;
        }
        let letters: usize = text.chars().count();
        let end: String = text.chars().skip(letters.saturating_sub(room)).collect();
        out.push_str(&format!("\n## {whose} (`{file}`{})\n\n{end}\n", if letters > room { ", its end" } else { "" }));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of the test's own.
    fn test_folder(name: &str) -> PathBuf {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_sessions_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).expect("a folder for the test");
        folder
    }

    /// A folder is named by date and time, then the name typed, and never
    /// twice the same; what was kept comes back, the last one first.
    #[test]
    fn a_session_is_kept_in_a_folder_of_its_own() {
        let project: PathBuf = test_folder("kept");
        assert!(sessions_of(&project).is_empty());
        let make = |stamp: &str, name: &str, id: &str| make_session(&project, stamp, name, id).expect("the folder is made");
        let first: Session = make("2026-12-18-2214", "Boss fight!", "a");
        let second: Session = make("2026-12-18-2214", " Boss  fight ", "b");
        let third: Session = make("2026-12-19-0105", "", "c");
        assert_eq!([&first, &second, &third].map(|session| session.folder.as_str()), ["2026-12-18-2214-boss-fight", "2026-12-18-2214-boss-fight-2", "2026-12-19-0105"]);
        assert_eq!([&first, &second, &third].map(Session::title), ["Boss fight!", "Boss  fight", "2026-12-19 01:05"]);
        assert_eq!(sessions_of(&project), [third, second, first]);
        assert!(std::fs::read_to_string(project.join(".storvald/sessions/.gitignore")).expect("Git leaves them out").contains("\n*\n"));
        // One that is broken leaves the others.
        std::fs::write(project.join(".storvald/sessions/2026-12-18-2214-boss-fight/session.json"), "{").expect("the file can be written");
        assert_eq!(sessions_of(&project).len(), 2);
        let _ = std::fs::remove_dir_all(&project);
    }

    /// One closed before anything was said is nothing to go on with; a
    /// message, a chat's words or a note make it something.
    #[test]
    fn a_session_nothing_was_said_in_was_not_used() {
        let project: PathBuf = test_folder("used");
        let claude: PathBuf = project.join("claude");
        let session: Session = make_session(&project, "2026-12-18-2214", "menu", "a").expect("the folder is made");
        assert!(session.started().is_some_and(|at| at > 1_797_000_000));
        assert!(!session.was_used(&project, &claude));
        std::fs::write(session.path(&project).join(crate::chat::FILE_NAME), "").expect("written");
        assert!(!session.was_used(&project, &claude), "an empty chat");
        std::fs::create_dir_all(claude.join("projects/any")).expect("the folder can be made");
        std::fs::write(claude.join("projects/any/a.jsonl"), "{}").expect("written");
        assert!(session.was_used(&project, &claude));
        let noted: Session = make_session(&project, "2026-12-18-2215", "", "b").expect("the folder is made");
        std::fs::write(noted.path(&project).join(HUMAN_NOTES), "Ship on Friday").expect("written");
        assert!(noted.was_used(&project, &claude));
        let _ = std::fs::remove_dir_all(&project);
    }

    /// A name Claude Code made up is none, also one that was kept.
    #[test]
    fn a_made_up_name_is_no_name() {
        let project: PathBuf = test_folder("Moon Lander");
        let folder: String = project.file_name().expect("a name").to_string_lossy().to_lowercase().replace([' ', '_'], "-");
        make_session(&project, "2026-12-18-2214", &format!("{folder}-d9"), "a").expect("the folder is made");
        make_session(&project, "2026-12-18-2213", &format!("{folder}-levels"), "b").expect("the folder is made");
        assert_eq!(sessions_of(&project).iter().map(|session| session.name.is_some()).collect::<Vec<_>>(), [false, true]);
        let _ = std::fs::remove_dir_all(&project);
    }

    #[test]
    fn a_chats_file_names_its_session() {
        let path: String = chat_path("2026-12-18-2214-boss-fight");
        assert_eq!(path, ".storvald/sessions/2026-12-18-2214-boss-fight/chat.jsonl");
        assert_eq!(session_of_chat(&path), Some("2026-12-18-2214-boss-fight"));
        for other in ["chat.jsonl", ".storvald/sessions/chat.jsonl", ".storvald/sessions/a/session.json", ".storvald/sessions/a/b/chat.jsonl", "docs/.storvald/sessions/a/chat.jsonl"] {
            assert_eq!(session_of_chat(other), None, "{other}");
        }
    }

    #[test]
    fn a_name_is_made_a_folders() {
        assert_eq!(slug("Fix: the *boss* fight / 2"), "fix-the-boss-fight-2");
        assert_eq!(slug("../.."), "");
        assert_eq!(slug("Ünï 😀"), "ünï");
        let long: String = slug(&"word ".repeat(20));
        assert!(long.chars().count() <= NAME_LETTERS && !long.ends_with('-'), "{long}");
    }

    #[test]
    fn claude_is_told_where_its_notes_are_and_what_they_say() {
        let folder: PathBuf = test_folder("notes");
        let told: String = notes_for_claude(&folder);
        assert!(told.contains("notes-ai.md") && !told.contains("## "), "no notes yet: {told}");
        std::fs::write(folder.join(HUMAN_NOTES), "Ship on Friday\n").expect("written");
        std::fs::write(folder.join(AI_NOTES), format!("first\n{}\nlast", "x".repeat(20_000))).expect("written");
        let told: String = notes_for_claude(&folder);
        assert!(told.contains("Ship on Friday") && told.contains("last") && !told.contains("first\n"), "the end of long notes");
        assert!(told.chars().count() < 10_000, "Claude Code cuts what is longer");
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn the_settings_ask_storvald_for_the_notes() {
        let folder: PathBuf = test_folder("settings");
        let file: PathBuf = write_settings(&folder, Path::new(r"C:\Program Files\storvald.exe"), Some(Path::new("/tools/rinko"))).expect("written");
        let settings: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(file).expect("there")).expect("JSON");
        let command: &str = settings["hooks"]["SessionStart"][0]["hooks"][0]["command"].as_str().expect("a command");
        assert!(command.starts_with("\"") && command.contains("storvald.exe\" session-notes \"") && command.ends_with("\""), "{command}");
        assert!(!cfg!(windows) || !command.contains('\\'), "{command}");
        assert!(settings["env"]["STORVALD"].as_str().is_some_and(|program| program.ends_with("/storvald.exe") || !cfg!(windows)), "{settings}");
        assert_eq!(settings["env"]["STORVALD_RINKO"], "/tools/rinko");
        let _ = std::fs::remove_dir_all(&folder);
    }
}
