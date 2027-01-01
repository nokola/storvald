//! Claude Code, the AI agent Storvald works with: where its program is,
//! which of its sessions run on this PC, and how one is started.
//!
//! Storvald runs the person's own `claude`, signed in as they left it, and
//! reads no sign-in of it (docs/todo-claude.md/CL6).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::needed::program_on_pc;
use crate::programs::shell_in;
use crate::run_code;

/// One session of Claude Code that runs now, started anywhere: by Storvald,
/// in a terminal, in another editor.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LiveSession {
    pub pid: u32,
    /// The folder it works in.
    pub folder: PathBuf,
    /// Its conversation's id.
    pub id: String,
    /// What it is called: the name it was started with, or the one Claude
    /// Code gave it after its first message. `None` before that.
    pub name: Option<String>,
    /// What it does now, in Claude Code's own word (`busy`, `idle`).
    pub status: String,
    /// When it started, in milliseconds since 1970.
    pub started_ms: u64,
    pub runs_in: RunsIn,
    /// The programs over it while it runs in Storvald: the one that started it,
    /// the one that started that, and so on (`SessionWatch`).
    ///
    /// Needed to find the terminal whose shell the person typed `claude` into.
    #[serde(default)]
    pub over: Vec<u32>,
}

impl LiveSession {
    /// Whether it runs in the terminal whose program is `pid`: as that program,
    /// or started from it.
    pub fn is_in(&self, pid: u32) -> bool {
        self.pid == pid || self.over.contains(&pid)
    }
}

/// The program a session runs in.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RunsIn {
    /// Storvald: one of its chats or terminals.
    Storvald,
    /// Another editor, by its name (`VS Code`).
    Editor(String),
    /// A terminal, or a program Storvald does not know.
    #[default]
    Terminal,
}

impl RunsIn {
    /// Its name, as a sentence has it.
    pub fn name(&self) -> &str {
        match self {
            RunsIn::Storvald => "Storvald",
            RunsIn::Editor(name) => name,
            RunsIn::Terminal => "a terminal",
        }
    }
}

/// The editor whose program's file is named `file` (`Code.exe`), as a person
/// calls it. `None`: it is no editor Storvald knows.
pub fn editor_named(file: &str) -> Option<&'static str> {
    const EDITORS: [(&str, &str); 9] = [
        ("code - insiders", "VS Code Insiders"),
        ("code", "VS Code"),
        ("vscodium", "VSCodium"),
        ("cursor", "Cursor"),
        ("windsurf", "Windsurf"),
        ("zed", "Zed"),
        ("idea", "IntelliJ IDEA"),
        ("rustrover", "RustRover"),
        ("devenv", "Visual Studio"),
    ];
    let file: String = file.to_lowercase();
    let name: &str = file.trim_end_matches(".exe");
    // On a Mac an editor's parts are `Code Helper (Plugin)`; JetBrains' files
    // end in `64`.
    let name: &str = name.split(" helper").next().unwrap_or(name).trim_end_matches("64");
    EDITORS.iter().find(|(known, _)| *known == name).map(|(_, shown)| *shown)
}

/// A session as `claude agents --json` writes it. Every field but the first
/// two may be missing: the list's form is Claude Code's, and a later version
/// may write less.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AgentLine {
    pid: u32,
    session_id: String,
    #[serde(default)]
    cwd: PathBuf,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    status: Option<String>,
    #[serde(default)]
    started_at: u64,
}

/// Reads what `claude agents --json` prints, the session started last first.
///
/// Returns why it cannot be read: it is no such list.
pub fn parse_sessions(json: &str) -> Result<Vec<LiveSession>, String> {
    let lines: Vec<serde_json::Value> = serde_json::from_str(json).map_err(|e| e.to_string())?;
    // One the program does not know (a kind of a later version) leaves the
    // others in the list.
    let mut sessions: Vec<LiveSession> = lines
        .into_iter()
        .filter_map(|line| serde_json::from_value::<AgentLine>(line).ok())
        .map(|line| {
            let name: Option<String> = line.name.filter(|name| !name.trim().is_empty() && !is_made_up(name, &line.cwd));
            LiveSession { pid: line.pid, folder: line.cwd, id: line.session_id, name, status: line.status.unwrap_or_default(), started_ms: line.started_at, runs_in: RunsIn::default(), over: Vec::new() }
        })
        .collect();
    sessions.sort_by(|a, b| b.started_ms.cmp(&a.started_ms).then_with(|| a.id.cmp(&b.id)));
    Ok(sessions)
}

/// Whether `name` is what Claude Code lists a session as that has no name:
/// the name of its folder and two hexadecimal digits (`moon-lander-d9` in
/// `Moon Lander`).
///
/// Needed because Storvald keeps the first name a session has: that one would
/// stay when Claude Code names the session after its first message.
pub fn is_made_up(name: &str, folder: &Path) -> bool {
    let letters = |text: &str| -> String { text.chars().filter(|letter| letter.is_alphanumeric()).flat_map(char::to_lowercase).collect() };
    let of_folder: String = folder.file_name().map(|name| letters(&name.to_string_lossy())).unwrap_or_default();
    name.rsplit_once('-').is_some_and(|(start, number)| number.len() == 2 && number.chars().all(|digit| matches!(digit, '0'..='9' | 'a'..='f')) && letters(start) == of_folder)
}

/// Whether a session in the folder `inner` works in the project in
/// `project`: in its folder or in one under it.
///
/// Gotcha: on Windows `D:\Games` and `d:/games` are one folder, and Claude
/// Code writes the one it was started with.
pub fn is_in_project(inner: &Path, project: &Path) -> bool {
    let parts = |path: &Path| -> Vec<String> {
        path.components()
            .filter(|part| !matches!(part, std::path::Component::RootDir | std::path::Component::CurDir))
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .map(|part| if cfg!(windows) { part.to_lowercase() } else { part })
            .collect()
    };
    let project: Vec<String> = parts(project);
    !project.is_empty() && parts(inner).starts_with(&project)
}

/// Where the person's `claude` is: in a folder of `PATH`, or where Claude
/// Code's own installer puts it.
///
/// Returns `None` when it is in neither: it is not installed.
pub fn find_claude() -> Option<PathBuf> {
    let names: &[&str] = if cfg!(windows) { &["claude.exe", "claude.cmd"] } else { &["claude"] };
    program_on_pc(names, std::env::home_dir().map(|home| home.join(".local").join("bin")))
}

/// A program as Storvald starts it. Sent as JSON to the keeper, which starts
/// it in Storvald's place (`keeper`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProgramStart {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// The folder it starts in.
    pub folder: PathBuf,
    /// The variables of Storvald's own environment it does not get.
    pub left_out: Vec<String>,
}

impl ProgramStart {
    /// The command that starts it.
    pub fn command(&self) -> std::process::Command {
        let mut command = std::process::Command::new(&self.program);
        command.args(&self.args).current_dir(&self.folder);
        for name in &self.left_out {
            command.env_remove(name);
        }
        command
    }
}

/// The variables among `names` a `claude` started by Storvald must not get.
///
/// Needed for two reasons. An `ANTHROPIC_API_KEY` left set on the PC wins
/// over the person's own sign-in, and each session is then paid for by the
/// key while they believe their plan pays (docs/todo-claude.md/CL7). And a
/// Storvald that was itself started by a session of Claude Code hands down
/// what tells a program that it runs inside one.
pub fn left_out_of(names: impl Iterator<Item = String>) -> Vec<String> {
    let names: Vec<String> = names.collect();
    let is_in_a_session: bool = names.iter().any(|name| name == "CLAUDECODE");
    let is_left_out = |name: &String| matches!(name.as_str(), "ANTHROPIC_API_KEY" | "ANTHROPIC_AUTH_TOKEN") || (is_in_a_session && name.starts_with("CLAUDE") && name != "CLAUDE_CONFIG_DIR");
    names.into_iter().filter(is_left_out).collect()
}

/// The names of this program's environment variables.
pub fn own_variables() -> impl Iterator<Item = String> {
    std::env::vars_os().map(|(name, _)| name.to_string_lossy().into_owned())
}

/// A new id for a conversation, as Claude Code takes one (`--session-id`): a
/// random UUID.
///
/// Needed so Storvald knows the id before Claude Code has written anything:
/// it finds the session in the list, and goes on with it later, by this.
pub fn new_session_id() -> String {
    use std::hash::{BuildHasher, Hasher};
    // Each `RandomState` is seeded by the OS's random numbers.
    let random = || std::collections::hash_map::RandomState::new().build_hasher().finish();
    let (high, low): (u64, u64) = (random(), random());
    // The two fields that say what kind of UUID it is: version 4, variant 1.
    let high: u64 = (high & !0xF000) | 0x4000;
    let low: u64 = (low & !(0b11 << 62)) | (0b10 << 62);
    format!("{:08x}-{:04x}-{:04x}-{:04x}-{:012x}", high >> 32, (high >> 16) & 0xFFFF, high & 0xFFFF, low >> 48, low & 0xFFFF_FFFF_FFFF)
}

/// Which conversation a session starts with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conversation<'a> {
    /// A new one, with this id.
    New(&'a str),
    /// The one with this id, from where it was left.
    GoOn(&'a str),
}

impl Conversation<'_> {
    /// The words that tell `claude`.
    pub fn args(self) -> [String; 2] {
        match self {
            Conversation::New(id) => ["--session-id".to_string(), id.to_string()],
            Conversation::GoOn(id) => ["--resume".to_string(), id.to_string()],
        }
    }
}

/// What a session in the project may do with no question: write the rules
/// and the memory that are the AI's own.
///
/// Needed in each start: Claude Code guards its own folder, `.claude`, and
/// reads a project's allow rules only once the person said they trust that
/// folder (docs/todo-claude.md/CL31).
pub const ALLOWED: [&str; 2] = ["Edit(/.claude/rules/ai/**)", "Edit(/.claude/memory/ai/**)"];

/// The start of `claude` in a terminal, in the project's folder `folder`.
/// `name`: what the person calls the session; `None` has Claude Code name
/// it after its first message. `settings`: a file of settings for this
/// session alone. `plugin`: the folder of Storvald's own skills
/// (`system_set::write_plugin`).
pub fn session_in_terminal(claude: &Path, folder: &Path, conversation: Conversation<'_>, name: Option<&str>, settings: Option<&Path>, plugin: Option<&Path>) -> ProgramStart {
    let mut args: Vec<String> = conversation.args().to_vec();
    if let Some(name) = name {
        args.extend(["--name".to_string(), name.to_string()]);
    }
    if let Some(settings) = settings {
        args.extend(["--settings".to_string(), settings.display().to_string()]);
    }
    if let Some(plugin) = plugin {
        args.extend(["--plugin-dir".to_string(), plugin.display().to_string()]);
    }
    args.push("--allowedTools".to_string());
    args.extend(ALLOWED.map(str::to_string));
    ProgramStart { program: claude.to_path_buf(), args, folder: as_on_disk(folder), left_out: left_out_of(own_variables()) }
}

/// The words that have `claude` talk in lines of JSON (`agent::ClaudeAgent`)
/// with no screen of its own.
///
/// Auto mode lets most work through with no question
/// (docs/todo-claude.md/CL25). What it does not decide is asked of the
/// person: `--permission-prompt-tool stdio` has the question come as a line,
/// and without that word Claude Code refuses by itself.
///
/// A question with choices comes the same way (`agent::ToolCall::asked`).
const IN_LINES: [&str; 13] = [
    "-p",
    "--input-format",
    "stream-json",
    "--output-format",
    "stream-json",
    "--verbose",
    "--include-partial-messages",
    "--permission-mode",
    "auto",
    "--permission-prompts",
    "host",
    "--permission-prompt-tool",
    "stdio",
];

/// The start of `claude` for a chat inside Storvald. The rest is as
/// `session_in_terminal` takes it.
pub fn session_in_chat(claude: &Path, folder: &Path, conversation: Conversation<'_>, name: Option<&str>, settings: Option<&Path>, plugin: Option<&Path>) -> ProgramStart {
    let mut start: ProgramStart = session_in_terminal(claude, folder, conversation, name, settings, plugin);
    let after: Vec<String> = std::mem::take(&mut start.args);
    let of_run: [String; 2] = ["--append-system-prompt".to_string(), run_code::note_for_claude(&shell_in(folder).program)];
    start.args = IN_LINES.iter().map(ToString::to_string).chain(of_run).chain(after).collect();
    start
}

/// `folder` with the capitals it has on the disk.
///
/// Needed because Claude Code keeps what it knows of a folder (that it is
/// trusted, its memory) by the letters it was started with: `d:\games` and
/// `D:\Games` are two projects to it.
///
/// Returns `folder` itself when it is not there.
pub fn as_on_disk(folder: &Path) -> PathBuf {
    let Ok(whole) = std::fs::canonicalize(folder) else { return folder.to_path_buf() };
    // Windows writes such a path as `\\?\D:\Games`, which few programs take.
    let text: String = whole.display().to_string();
    match text.strip_prefix(r"\\?\") {
        Some(rest) if rest.as_bytes().get(1) == Some(&b':') => PathBuf::from(rest),
        Some(_) => folder.to_path_buf(),
        None => whole,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Red when a later version's extra or missing fields empty the list.
    #[test]
    fn sessions_are_read_from_the_list_claude_code_prints() {
        let json: &str = r#"[
            {"pid": 1, "cwd": "d:\\games\\moon", "kind": "interactive", "startedAt": 10, "sessionId": "a", "name": "Boss fight", "status": "busy"},
            {"pid": 2, "cwd": "D:/games/moon/web", "startedAt": 20, "sessionId": "b", "name": "", "new_field": [1]},
            {"pid": 3, "cwd": "/games/Moon Lander_2", "startedAt": 5, "sessionId": "c", "name": "moon-lander-2-53"},
            {"pid": 4, "cwd": "/games/Moon Lander_2", "startedAt": 4, "sessionId": "d", "name": "moon-lander-2-levels"},
            {"pid": 5, "cwd": "/games/moon", "startedAt": 3, "sessionId": "e", "name": "Level-2"},
            {"pid": 6, "cwd": "/games/moon", "startedAt": 2, "sessionId": "f", "name": "moon-d9"},
            {"kind": "of a later version"}
        ]"#;
        let sessions: Vec<LiveSession> = parse_sessions(json).expect("a list");
        assert_eq!(sessions.iter().map(|session| (session.pid, session.id.as_str(), session.name.as_deref(), session.status.as_str())).collect::<Vec<_>>(), [(2, "b", None, ""), (1, "a", Some("Boss fight"), "busy"), (3, "c", None, ""), (4, "d", Some("moon-lander-2-levels"), ""), (5, "e", Some("Level-2"), ""), (6, "f", None, "")], "the last started first; a name made of the folder's and two digits is none");
        assert_eq!(parse_sessions("[]"), Ok(Vec::new()));
        assert!(parse_sessions("claude: not signed in").is_err());
    }

    #[test]
    fn a_session_is_the_projects_when_it_works_in_its_folder() {
        let is_in = |inner: &str, project: &str| is_in_project(Path::new(inner), Path::new(project));
        assert!(is_in("/games/moon", "/games/moon") && is_in("/games/moon/web", "/games/moon/"));
        assert!(!is_in("/games/moon2", "/games/moon") && !is_in("/games", "/games/moon") && !is_in("/games", ""));
        if cfg!(windows) {
            assert!(is_in(r"d:\Games\Moon", "D:/games/moon"), "one folder, written two ways");
        }
    }

    #[test]
    fn an_editor_is_known_by_its_file() {
        for (file, name) in [("Code.exe", "VS Code"), ("Code - Insiders.exe", "VS Code Insiders"), ("Code Helper (Plugin)", "VS Code"), ("code", "VS Code"), ("rustrover64.exe", "RustRover"), ("Cursor", "Cursor")] {
            assert_eq!(editor_named(file), Some(name), "{file}");
        }
        for file in ["explorer.exe", "pwsh.exe", "codex", "storvald.exe", ""] {
            assert_eq!(editor_named(file), None, "{file}");
        }
    }

    /// The person's plan pays, not a key left on the PC, and a session does
    /// not think it runs inside another.
    #[test]
    fn a_session_gets_no_key_and_nothing_of_another_session() {
        let left_out = |names: &[&str]| left_out_of(names.iter().map(|name| name.to_string()));
        assert_eq!(left_out(&["PATH", "ANTHROPIC_API_KEY", "CLAUDE_CODE_GIT_BASH_PATH", "ANTHROPIC_AUTH_TOKEN"]), ["ANTHROPIC_API_KEY", "ANTHROPIC_AUTH_TOKEN"]);
        assert_eq!(left_out(&["CLAUDECODE", "CLAUDE_CODE_SESSION_ID", "CLAUDE_CONFIG_DIR", "HOME"]), ["CLAUDECODE", "CLAUDE_CODE_SESSION_ID"]);
    }

    #[test]
    fn an_id_is_a_random_uuid() {
        let id: String = new_session_id();
        let parts: Vec<&str> = id.split('-').collect();
        assert_eq!(parts.iter().map(|part| part.len()).collect::<Vec<_>>(), [8, 4, 4, 4, 12], "{id}");
        assert!(id.chars().all(|c| c == '-' || (c.is_ascii_hexdigit() && !c.is_ascii_uppercase())), "{id}");
        assert!(parts[2].starts_with('4') && ["8", "9", "a", "b"].iter().any(|start| parts[3].starts_with(start)), "version 4, variant 1: {id}");
        assert_ne!(id, new_session_id());
    }

    #[test]
    fn a_session_starts_in_its_project_with_its_name() {
        let start = session_in_terminal(Path::new("claude"), Path::new("/nowhere/moon"), Conversation::New("id-1"), Some("boss fight"), Some(Path::new("s.json")), Some(Path::new("shipped")));
        assert_eq!(start.args, ["--session-id", "id-1", "--name", "boss fight", "--settings", "s.json", "--plugin-dir", "shipped", "--allowedTools", "Edit(/.claude/rules/ai/**)", "Edit(/.claude/memory/ai/**)"]);
        assert_eq!(start.folder, Path::new("/nowhere/moon"), "a folder that is not there stays as it is");
        let start = session_in_terminal(Path::new("claude"), &std::env::temp_dir(), Conversation::GoOn("id-1"), None, None, None);
        assert_eq!(start.args[..3], ["--resume", "id-1", "--allowedTools"]);
        assert!(start.folder.is_dir() && !start.folder.display().to_string().starts_with(r"\\?\"), "{:?}", start.folder);
    }
}
