//! The rows of a project page's side pane: one tree that holds its lists,
//! each a row at level 0 that opens like a folder (docs/todo-claude.md/CL21).
//!
//! One tree, so one scroll bar, one cursor for the keyboard and one picked
//! row; what each list holds is put together here, with no page.

use std::collections::{HashMap, HashSet};

use turbodot::gogo::ItemKey;

use crate::ai_files::{AiFile, AiFiles, AiLevel, AiPart};
use crate::claude_code::{LiveSession, RunsIn};
use crate::conversations::Kept;
use crate::live_line::LiveLine;
use crate::project_files::FileRow;
use crate::sessions::Session;

/// What the sentence over a project's private files says while Git leaves
/// them out.
const PRIVATE_NOTE: &str = "This project has private memory or rules, which will not be committed.";

/// What it says when Git takes them.
///
/// Needed because the other sentence would then be wrong, about the one
/// thing a person must know before a commit.
const PRIVATE_NOT_IGNORED_NOTE: &str = "Git does not ignore this project's private memory or rules: a commit would take them.";

/// One of the side pane's lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum List {
    /// The pieces of work an AI is on and the terminals Storvald opened: the
    /// sessions that run, and those that have ended.
    WorkingOn,
    Todos,
    SkillsAndRules,
    Files,
}

impl List {
    /// Every list, top to bottom. Files is last: opened deep it is the
    /// longest, and would push the others out of view.
    pub const ALL: [List; 4] = [List::WorkingOn, List::Todos, List::SkillsAndRules, List::Files];

    /// What its row says.
    pub const fn title(self) -> &'static str {
        match self {
            List::WorkingOn => "Working on",
            List::Todos => "Todos",
            List::SkillsAndRules => "Skills & rules",
            List::Files => "Files",
        }
    }

    /// The first part of the keys of its rows.
    const fn word(self) -> &'static str {
        match self {
            List::WorkingOn => "working",
            List::Todos => "todos",
            List::SkillsAndRules => "rules",
            List::Files => "files",
        }
    }
}

/// What a row of the side pane is, and the key the tree keeps it by: whether
/// it is open, picked, or at the top of the view.
///
/// Needed apart from a file's path: a todo file has a row in Todos and one
/// in Files.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum RowKey {
    /// A list's own row (`files`).
    List(List),
    /// A file or a folder in Files, by its path (`files/src/main.rs`).
    File(String),
    /// A file in Todos (`todos/docs/todo-plan.md`).
    Todo(String),
    /// A file in "Skills & rules" (`rules/.claude/rules/ai/levels.md`).
    AiFile(String),
    /// An open file that no other list has, under "Other open files": one of
    /// another project, or in a folder the tree leaves out
    /// (`elsewhere/C:/crates/serde/lib.rs`).
    Elsewhere(String),
    /// A row that only holds others (`group/project/rules`).
    Group(String),
    /// "+ New session", which starts one in Storvald.
    NewSession,
    /// "+ Create", which opens the tab for it (`create_page`).
    Create,
    /// "Run live": the project's program (`live_run`).
    LiveRun,
    /// A session that runs, by its conversation's id (`session/<id>`).
    Session(String),
    /// One Storvald started that has ended, by its folder's name
    /// (`earlier/2026-12-18-2214-boss-fight`).
    EarlierSession(String),
    /// A conversation that was held elsewhere and has ended, by its id
    /// (`conversation/<id>`).
    Conversation(String),
    /// "+ New terminal", which opens one.
    NewTerminal,
    /// A terminal Storvald opened, by its number (`terminal/3`).
    Terminal(u32),
    /// The sentence over a project's private files.
    PrivateNote,
    /// The words in a list that has nothing (`words/todos`).
    Words(List),
    /// The field for the name of a file or a folder to make, in Files.
    NewName,
}

impl RowKey {
    /// The key as the tree has it and as it is kept between runs.
    pub fn text(&self) -> String {
        match self {
            RowKey::List(list) => list.word().to_string(),
            RowKey::File(path) => format!("{}/{path}", List::Files.word()),
            RowKey::Todo(path) => format!("{}/{path}", List::Todos.word()),
            RowKey::AiFile(path) => format!("{}/{path}", List::SkillsAndRules.word()),
            RowKey::Elsewhere(path) => format!("elsewhere/{path}"),
            RowKey::Group(name) => format!("group/{name}"),
            RowKey::NewSession => "new/session".to_string(),
            RowKey::Create => "new/thing".to_string(),
            RowKey::LiveRun => "live/run".to_string(),
            RowKey::Session(id) => format!("session/{id}"),
            RowKey::EarlierSession(folder) => format!("earlier/{folder}"),
            RowKey::Conversation(id) => format!("conversation/{id}"),
            RowKey::NewTerminal => "new/terminal".to_string(),
            RowKey::Terminal(id) => format!("terminal/{id}"),
            RowKey::PrivateNote => "note/private".to_string(),
            RowKey::Words(list) => format!("words/{}", list.word()),
            RowKey::NewName => "new/name".to_string(),
        }
    }

    /// The key whose `text` is `text`. `None`: no row has it.
    pub fn of_text(text: &str) -> Option<RowKey> {
        let list_of = |word: &str| List::ALL.into_iter().find(|list| list.word() == word);
        let Some((first, rest)) = text.split_once('/') else { return list_of(text).map(RowKey::List) };
        let rest_text = || rest.to_string();
        match first {
            "files" => Some(RowKey::File(rest_text())),
            "todos" => Some(RowKey::Todo(rest_text())),
            "rules" => Some(RowKey::AiFile(rest_text())),
            "elsewhere" => Some(RowKey::Elsewhere(rest_text())),
            "group" => Some(RowKey::Group(rest_text())),
            "new" => [RowKey::NewSession, RowKey::Create, RowKey::NewTerminal, RowKey::NewName].into_iter().find(|key| key.text() == text),
            "live" => (rest == "run").then_some(RowKey::LiveRun),
            "session" => Some(RowKey::Session(rest_text())),
            "earlier" => Some(RowKey::EarlierSession(rest_text())),
            "conversation" => Some(RowKey::Conversation(rest_text())),
            "terminal" => rest.parse().ok().map(RowKey::Terminal),
            "note" => (rest == "private").then_some(RowKey::PrivateNote),
            "words" => list_of(rest).map(RowKey::Words),
            _ => None,
        }
    }

    /// The key of the tree's row with the key `key`.
    pub fn of(key: &ItemKey) -> Option<RowKey> {
        if let ItemKey::Str(text) = key { RowKey::of_text(text) } else { None }
    }

    /// The path of what the row shows, when it is a file or a folder.
    pub fn path(&self) -> Option<&str> {
        match self {
            RowKey::File(path) | RowKey::Todo(path) | RowKey::AiFile(path) | RowKey::Elsewhere(path) => Some(path),
            _ => None,
        }
    }
}

impl From<&RowKey> for ItemKey {
    fn from(key: &RowKey) -> ItemKey {
        ItemKey::Str(key.text())
    }
}

/// What a session does now. Its row in the side pane and its tab show that in
/// the place of its icon (`ui/tab_icon.gogo`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessionDoes {
    /// Claude, or an agent of its, is at work.
    Busy,
    /// Claude waits for the person's answer.
    Asks,
    /// Claude waits for the next message.
    Idle,
}

impl SessionDoes {
    /// Returns what `word` stands for, a chat's (`Chat::status`) or Claude
    /// Code's, or `None` for a word this version does not know.
    pub fn of_word(word: &str) -> Option<SessionDoes> {
        match word {
            BUSY => Some(SessionDoes::Busy),
            // Claude Code's own word for a session in a terminal.
            ASKS | "waiting" => Some(SessionDoes::Asks),
            IDLE => Some(SessionDoes::Idle),
            _ => None,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            SessionDoes::Busy => BUSY,
            SessionDoes::Asks => ASKS,
            SessionDoes::Idle => IDLE,
        }
    }
}

/// One row of the side pane.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SideRow {
    pub key: RowKey,
    /// How deep it sits: 0 for a list's own row.
    pub level: u16,
    /// It holds no rows: it does not open.
    pub is_leaf: bool,
    /// What it says.
    pub title: String,
    /// How many files a group holds.
    pub count: Option<usize>,
    /// The words at its right: the editor a session runs in (`VS Code`), or
    /// when a terminal was opened. Empty for most rows.
    pub status: String,
    /// What its session does, which its icon shows. `None` for a row of no
    /// session, and for a session that has not said yet.
    pub does: Option<SessionDoes>,
    /// The status is something the person has to act on: it stands out.
    pub is_warning: bool,
}

impl SideRow {
    /// A row that holds others.
    fn holder(key: RowKey, level: u16, title: &str, count: Option<usize>) -> SideRow {
        SideRow { key, level, is_leaf: false, title: title.to_string(), count, status: String::new(), does: None, is_warning: false }
    }

    /// A row that holds none.
    pub fn leaf(key: RowKey, level: u16, title: &str) -> SideRow {
        SideRow { key, level, is_leaf: true, title: title.to_string(), count: None, status: String::new(), does: None, is_warning: false }
    }

    /// This row with `status` at its right.
    fn with_status(self, status: &str) -> SideRow {
        SideRow { status: status.to_string(), ..self }
    }

    /// Returns what a screen reader says after the title: `VS Code, idle`.
    ///
    /// Needed because what a session does shows by its icon alone: a person who
    /// listens would not know which session is at work.
    pub fn said(&self) -> String {
        words_in_line([&self.status, self.does.map(SessionDoes::word).unwrap_or_default()])
    }

    /// Has the row "Run live" say what `line` says.
    pub fn show_live_line(&mut self, line: &LiveLine) {
        (self.status, self.is_warning) = (line.words.to_string(), line.is_warning);
    }
}

/// Returns those of `words` that are not empty, with commas between.
fn words_in_line(words: [&str; 2]) -> String {
    words.into_iter().filter(|word| !word.is_empty()).collect::<Vec<&str>>().join(", ")
}

/// What a session says from its start until Claude Code lists it.
const STARTING: &str = "starting";

/// What a chat says while Claude waits for the person's answer.
pub const ASKS: &str = "asks";

/// What a chat says while Claude, or an agent of its, is at work.
pub const BUSY: &str = "busy";

/// What a chat says while Claude waits for the next message.
pub const IDLE: &str = "idle";

/// What the line of the project's program is called, and its tab.
pub const RUN_LIVE: &str = "Run live";

/// What "Earlier" holds while no session has ended.
const NO_EARLIER_NOTE: &str = "No earlier sessions yet";

impl RowKey {
    /// The row "Earlier" in "Working on": the sessions that have ended.
    pub fn earlier() -> RowKey {
        RowKey::Group("working/earlier".to_string())
    }

    /// The row "Other open files" in Files.
    pub fn other_open_files() -> RowKey {
        RowKey::Group("files/elsewhere".to_string())
    }
}

/// The sessions of a project, as Storvald knows them now.
#[derive(Clone, Copy, Debug, Default)]
pub struct Sessions<'a> {
    /// Those that run, as Claude Code lists them, whoever started them.
    pub live: &'a [LiveSession],
    /// Those Storvald started.
    pub saved: &'a [Session],
    /// The conversations Claude Code keeps, but those of `live`.
    pub kept: &'a [Kept],
    /// The folders of those of `saved` whose terminal is open. One can be
    /// here and not in `live` yet: it is starting.
    pub running: &'a [&'a str],
    /// The folders of those of `saved` whose chat runs, each with what it
    /// does.
    pub chats: &'a [(String, &'static str)],
    /// The folders of those of `saved` that were made to look at a
    /// conversation held elsewhere. It keeps the row it had, so that the
    /// second press of a double press lands on the row of the first.
    pub looks: &'a [String],
}

/// The rows of "Working on": "+ New session", "+ Create", "+ New terminal",
/// "Run live" when the project has a program for it (`live_run`), the sessions that run,
/// `terminals` (each by its number, what it says, and when it was opened), and
/// the sessions that have ended in a row "Earlier", the last used first. With
/// none, "Earlier" holds a line that says so.
///
/// A session that is starting has its row where it stays once it is listed.
///
/// A conversation has one row, the first of those above, also when two programs
/// hold it: `claude --resume` in two terminals. Of two in `live`, the one
/// started last. Needed because the tree refuses two rows with one key, and
/// Storvald would close.
///
/// Gotcha: a terminal in which a session runs is not for `terminals`. The
/// session's row leads there: with both, one terminal has two.
pub fn work_rows(sessions: Sessions<'_>, terminals: &[(u32, &str, &str)], live_run: Option<&LiveLine>) -> Vec<SideRow> {
    let Sessions { live, saved, kept, running, chats, looks } = sessions;
    let saved: Vec<&Session> = saved.iter().filter(|session| !looks.contains(&session.folder)).collect();
    let mut out: Vec<SideRow> = vec![
        SideRow::holder(RowKey::List(List::WorkingOn), 0, List::WorkingOn.title(), None),
        SideRow::leaf(RowKey::NewSession, 1, "+ New session"),
        SideRow::leaf(RowKey::Create, 1, "+ Create"),
        SideRow::leaf(RowKey::NewTerminal, 1, "+ New terminal"),
    ];
    if let Some(line) = live_run {
        let mut row: SideRow = SideRow::leaf(RowKey::LiveRun, 1, RUN_LIVE);
        row.show_live_line(line);
        out.push(row);
    }
    let status_of = |session: &Session| chats.iter().find(|(folder, _)| *folder == session.folder).map(|(_, status)| *status);
    // A chat's own word comes first, also when Claude Code lists it too.
    for session in &saved {
        if let (Some(status), Some(id)) = (status_of(session), session.conversation()) {
            let row: SideRow = SideRow::leaf(RowKey::Session(id.to_string()), 1, &session.title_while_it_runs());
            out.push(SideRow { does: SessionDoes::of_word(status), ..row });
        }
    }
    let live: Vec<&LiveSession> = live.iter().filter(|live| !saved.iter().any(|session| status_of(session).is_some() && session.conversations.contains(&live.id))).collect();
    let saved_of = |id: &str| saved.iter().find(|session| session.conversations.iter().any(|known| known == id));
    for session in saved.iter().filter(|session| running.contains(&session.folder.as_str())) {
        if let Some(id) = session.conversation().filter(|_| !session.conversations.iter().any(|id| live.iter().any(|live| live.id == *id))) {
            out.push(SideRow::leaf(RowKey::Session(id.to_string()), 1, &session.title_while_it_runs()).with_status(STARTING));
        }
    }
    for session in &live {
        let title: String = session.name.clone().or_else(|| saved_of(&session.id).map(|session| session.title_while_it_runs())).unwrap_or_else(|| "A session with no name yet".to_string());
        let editor: &str = if let RunsIn::Editor(name) = &session.runs_in { name } else { "" };
        let does: Option<SessionDoes> = SessionDoes::of_word(&session.status);
        // A word with no picture shows as Claude Code wrote it.
        let word: &str = if does.is_none() { &session.status } else { "" };
        let row: SideRow = SideRow::leaf(RowKey::Session(session.id.clone()), 1, &title).with_status(&words_in_line([editor, word]));
        out.push(SideRow { does, ..row });
    }
    out.extend(terminals.iter().map(|(id, title, opened)| SideRow::leaf(RowKey::Terminal(*id), 1, title).with_status(opened)));
    let of_storvald = saved.iter().filter(|session| status_of(session).is_none() && !running.contains(&session.folder.as_str()) && !session.conversations.iter().any(|id| live.iter().any(|live| live.id == *id))).map(|session| {
        let last_used: Option<i64> = kept.iter().filter(|kept| session.conversations.contains(&kept.id)).map(|kept| kept.last_used).max();
        (last_used.or_else(|| session.started()).unwrap_or_default(), SideRow::leaf(RowKey::EarlierSession(session.folder.clone()), 2, &session.title()))
    });
    let held_elsewhere = kept.iter().filter(|kept| !kept.is_a_programs && saved_of(&kept.id).is_none()).map(|kept| (kept.last_used, SideRow::leaf(RowKey::Conversation(kept.id.clone()), 2, &kept.title())));
    let mut earlier: Vec<(i64, SideRow)> = of_storvald.chain(held_elsewhere).collect();
    earlier.sort_by_key(|(last_used, _)| std::cmp::Reverse(*last_used));
    out.push(SideRow::holder(RowKey::earlier(), 1, "Earlier", (!earlier.is_empty()).then_some(earlier.len())));
    if earlier.is_empty() {
        out.push(SideRow::leaf(RowKey::Words(List::WorkingOn), 2, NO_EARLIER_NOTE));
    }
    out.extend(earlier.into_iter().map(|(_, row)| row));
    let mut keys: HashSet<RowKey> = HashSet::new();
    out.retain(|row| keys.insert(row.key.clone()));
    out
}

/// The rows of Todos: the files in `todos` (paths) by name, and those of them
/// in `done`, with nothing left to do, in a row "Done" at the end. Two files
/// of one name say their whole path.
///
/// `words` stands in a list with none: "No todo*.md file yet." once the
/// project was looked through.
pub fn todo_rows<'a>(todos: impl Iterator<Item = &'a String>, done: &HashSet<String>, words: &str) -> Vec<SideRow> {
    let mut sorted: Vec<(&str, &String)> = todos.map(|path| (path.rsplit('/').next().unwrap_or(path), path)).collect();
    sorted.sort_by_cached_key(|(name, path)| (done.contains(*path), name.to_lowercase(), *path));
    let mut named: HashMap<&str, usize> = HashMap::new();
    for (name, _) in &sorted {
        *named.entry(name).or_default() += 1;
    }
    let closed: usize = sorted.iter().filter(|(_, path)| done.contains(*path)).count();
    let mut out: Vec<SideRow> = vec![SideRow::holder(RowKey::List(List::Todos), 0, List::Todos.title(), None)];
    if sorted.is_empty() {
        out.push(SideRow::leaf(RowKey::Words(List::Todos), 1, words));
    }
    let open: usize = sorted.len() - closed;
    for (at, (name, path)) in sorted.iter().enumerate() {
        if at == open {
            out.push(SideRow::holder(RowKey::Group("todos/done".to_string()), 1, "Done", Some(closed)));
        }
        let title: &str = if named[name] > 1 { path } else { name };
        out.push(SideRow::leaf(RowKey::Todo(path.to_string()), if at < open { 1 } else { 2 }, title));
    }
    out
}

/// The rows of `part`, a level's rules, memory or skills, under a row that says
/// `title`; none when it holds no file. `key` is the level's own.
fn part_rows(part: &AiPart, key: &str, title: &str, out: &mut Vec<SideRow>) {
    if part.count() == 0 {
        return;
    }
    let name: String = format!("{key}/{}", title.to_lowercase());
    out.push(SideRow::holder(RowKey::Group(name), 2, title, Some(part.count())));
    for group in &part.groups {
        out.push(SideRow::holder(RowKey::Group(format!("{key}/{}", group.folder)), 3, &group.title, Some(group.count())));
        file_rows(&group.files, 4, out);
    }
    file_rows(&part.files, 3, out);
}

/// A row for each of `files`.
fn file_rows(files: &[AiFile], level: u16, out: &mut Vec<SideRow>) {
    out.extend(files.iter().map(|file| SideRow::leaf(RowKey::AiFile(file.path.clone()), level, &file.name)));
}

/// The rows of one level: its rules, its memory, its skills.
fn level_rows(level: &AiLevel, key: &str, out: &mut Vec<SideRow>) {
    part_rows(&level.rules, key, "Rules", out);
    part_rows(&level.memory, key, "Memory", out);
    part_rows(&level.skills, key, "Skills", out);
}

/// The key of the project's private memory in "Skills & rules".
pub fn private_memory_group() -> RowKey {
    RowKey::Group("project/memory/ai/private".to_string())
}

/// The rows of "Skills & rules": the project's, then those of every project on
/// the PC, the person's own before Storvald's.
///
/// While the project has private files, a sentence says so first.
/// `is_private_ignored`: Git leaves all of them out.
pub fn ai_rows(files: &AiFiles, is_private_ignored: bool) -> Vec<SideRow> {
    let mut out: Vec<SideRow> = vec![SideRow::holder(RowKey::List(List::SkillsAndRules), 0, List::SkillsAndRules.title(), None)];
    if !files.project.is_empty() {
        out.push(SideRow::holder(RowKey::Group("project".to_string()), 1, "Project", None));
        if !files.private.is_empty() {
            out.push(SideRow::leaf(RowKey::PrivateNote, 2, if is_private_ignored { PRIVATE_NOTE } else { PRIVATE_NOT_IGNORED_NOTE }));
        }
        level_rows(&files.project, "project", &mut out);
    }
    if !files.system.is_empty() {
        out.push(SideRow::holder(RowKey::Group("system".to_string()), 1, "System", None));
        file_rows(files.updated.as_slice(), 2, &mut out);
        level_rows(&files.system, "system", &mut out);
    }
    for row in &mut out {
        if let Some((_, words)) = row.key.path().and_then(|path| files.beside.iter().find(|(file, _)| file == path)) {
            row.status = words.to_string();
        }
    }
    out
}

/// The rows of Files: `rows` one level in, or `words` when there is none.
///
/// `elsewhere`: the open files that no row is of, by their paths. They come
/// first, in a row "Other open files": each tab has its line in the tree.
pub fn project_file_rows(rows: &[FileRow], elsewhere: &[String], words: &str) -> Vec<SideRow> {
    let mut out: Vec<SideRow> = Vec::with_capacity(rows.len() + elsewhere.len() + 3);
    out.push(SideRow::holder(RowKey::List(List::Files), 0, List::Files.title(), None));
    if !elsewhere.is_empty() {
        out.push(SideRow::holder(RowKey::other_open_files(), 1, "Other open files", Some(elsewhere.len())));
        out.extend(elsewhere.iter().map(|path| SideRow::leaf(RowKey::Elsewhere(path.clone()), 2, path.rsplit('/').next().unwrap_or(path))));
    }
    if rows.is_empty() {
        out.push(SideRow::leaf(RowKey::Words(List::Files), 1, words));
    }
    out.extend(rows.iter().map(|row| SideRow { key: RowKey::File(row.path.clone()), level: row.level + 1, is_leaf: row.is_file, title: row.name.clone(), count: None, status: String::new(), does: None, is_warning: false }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_files::AiGroup;

    /// Each row as a line, two spaces a level, with its count and its
    /// status.
    fn lines(rows: &[SideRow]) -> Vec<String> {
        rows.iter().map(|row| format!("{}{}{}{}{}", "  ".repeat(usize::from(row.level)), if row.is_leaf { "" } else { "> " }, row.title, row.count.map(|count| format!(" {count}")).unwrap_or_default(), if row.said().is_empty() { String::new() } else { format!(" [{}]", row.said()) })).collect()
    }

    #[test]
    fn a_key_comes_back_from_its_text() {
        let path = || "src/files/a.rs".to_string();
        for key in [RowKey::List(List::Todos), RowKey::List(List::Files), RowKey::File(path()), RowKey::Todo(path()), RowKey::AiFile("C:/Users/me/.claude/CLAUDE.md".to_string()), RowKey::Group("project/rules".to_string()), RowKey::PrivateNote, RowKey::Words(List::SkillsAndRules), RowKey::NewSession, RowKey::Create, RowKey::NewTerminal, RowKey::NewName, RowKey::LiveRun, RowKey::Elsewhere("C:/crates/serde/lib.rs".to_string()), RowKey::Session("39c9b67a-6942".to_string()), RowKey::EarlierSession("2026-12-18-2214-boss".to_string()), RowKey::Conversation("39c9b67a-6942".to_string()), RowKey::Terminal(5120)] {
            assert_eq!(RowKey::of_text(&key.text()), Some(key));
        }
        for text in ["", "src", "src/main.rs", "note/other", "words/other", "new/other", "new/session-in-terminal", "terminals", "live/other", "terminal/x"] {
            assert_eq!(RowKey::of_text(text), None, "{text}");
        }
    }

    /// A session that starts, one that runs and one that has ended each have
    /// one row, whoever started it; a name comes from Claude Code, else from
    /// the person, else from the clock. Those that have ended stand by their
    /// last use.
    #[test]
    fn a_session_has_one_row() {
        let live = |id: &str, name: Option<&str>, status: &str| LiveSession { pid: 1, folder: "g".into(), id: id.to_string(), name: name.map(str::to_string), status: status.to_string(), started_ms: 0, runs_in: if id == "x" { RunsIn::Editor("VS Code".to_string()) } else { RunsIn::Terminal }, over: Vec::new() };
        let saved = |folder: &str, name: Option<&str>, ids: &[&str]| Session { folder: folder.to_string(), name: name.map(str::to_string), conversations: ids.iter().map(|id| id.to_string()).collect() };
        let kept: [Session; 4] = [saved("2026-12-18-2300", None, &["d"]), saved("2026-12-18-2214-boss", Some("boss"), &["a", "b"]), saved("2026-12-18-2100", None, &["c"]), saved("2026-12-17-0900-menu", Some("menu"), &["e"])];
        let listed: [LiveSession; 3] = [live("x", Some("In an editor"), "idle"), live("b", None, "busy"), live("y", None, "")];
        let running: [&str; 2] = ["2026-12-18-2300", "2026-12-18-2214-boss"];
        let all = Sessions { live: &listed, saved: &kept, running: &running, ..Sessions::default() };
        let of_those_that_run: [&str; 8] = ["> Working on", "  + New session", "  + Create", "  + New terminal", "  New session [starting]", "  In an editor [VS Code, idle]", "  boss [busy]", "  A session with no name yet"];
        assert_eq!(lines(&work_rows(all, &[], None)), [&of_those_that_run[..], &["  > Earlier 2", "    2026-12-18 21:00", "    menu"]].concat());
        assert_eq!(lines(&work_rows(Sessions::default(), &[(7, "pwsh", "22:14")], Some(&LiveLine { words: "running".into(), is_warning: false }))), ["> Working on", "  + New session", "  + Create", "  + New terminal", "  Run live [running]", "  pwsh [22:14]", "  > Earlier", "    No earlier sessions yet"]);
        // What was held elsewhere is listed too, but a script's.
        let held = |id: &str, name: Option<&str>, last_used: i64, is_a_programs: bool| Kept { id: id.to_string(), name: name.map(str::to_string), last_used, is_a_programs };
        let elsewhere: [Kept; 4] = [held("e", None, i64::from(u32::MAX), true), held("z", Some("In an editor once"), 1_700_000_000, false), held("s", Some("A script"), 1_600_000_000, true), held("w", None, 1_500_000_000, false)];
        let rows: Vec<String> = lines(&work_rows(Sessions { kept: &elsewhere, ..all }, &[], None));
        assert_eq!(rows[..8], of_those_that_run);
        assert_eq!(rows[8..12], ["  > Earlier 4", "    menu", "    2026-12-18 21:00", "    In an editor once"], "`menu` was used last");
        assert!(rows[12].starts_with("    2017-07-1") && rows.len() == 13, "by its last use: {rows:?}");
        // A chat inside Storvald says itself what it does, and has no second
        // row when Claude Code lists it.
        let chats = [("2026-12-18-2214-boss".to_string(), "asks")];
        assert_eq!(lines(&work_rows(Sessions { live: &listed[1..], saved: &kept[..2], chats: &chats, ..Sessions::default() }, &[], None))[4..], ["  boss [asks]", "  A session with no name yet", "  > Earlier 1", "    2026-12-18 23:00"]);
        // One made to look at what was held elsewhere has no row of its own.
        let of_w: [Session; 1] = [Session { conversations: vec!["w".to_string()], ..kept[0].clone() }];
        let looks: [String; 1] = [of_w[0].folder.clone()];
        let last_row = |looks: &[String]| work_rows(Sessions { saved: &of_w, kept: &elsewhere[3..], looks, ..Sessions::default() }, &[], None).pop().map(|row| row.key);
        assert_eq!((last_row(&looks), last_row(&[])), (Some(RowKey::Conversation("w".to_string())), Some(RowKey::EarlierSession(of_w[0].folder.clone()))));
    }

    #[test]
    fn a_file_that_is_open_from_elsewhere_comes_first() {
        let rows: [FileRow; 1] = [FileRow { path: "src".to_string(), name: "src".to_string(), level: 0, is_file: false }];
        assert_eq!(lines(&project_file_rows(&rows, &["C:/crates/serde/lib.rs".to_string()], "")), ["> Files", "  > Other open files 1", "    lib.rs", "  > src"]);
        assert_eq!(lines(&project_file_rows(&rows, &[], "")), ["> Files", "  > src"]);
    }

    /// Files with work left by name, the others in a row at the end, and two
    /// of one name told apart by their folders. A file's name says nothing
    /// of its work.
    #[test]
    fn todo_files_with_nothing_left_sit_in_done() {
        let todos: Vec<String> = ["docs/todo-tree.md", "docs/todo-DONE-menu.md", "TODO-main.md", "web/todo.md", "todo.md"].map(str::to_string).to_vec();
        let done = |files: &[&str]| -> HashSet<String> { files.iter().map(|file| file.to_string()).collect() };
        assert_eq!(lines(&todo_rows(todos.iter(), &done(&["docs/todo-tree.md", "web/todo.md"]), "None")), ["> Todos", "  todo-DONE-menu.md", "  TODO-main.md", "  todo.md", "  > Done 2", "    todo-tree.md", "    web/todo.md"]);
        assert_eq!(lines(&todo_rows([].iter(), &done(&[]), "None yet.")), ["> Todos", "  None yet."]);
        assert_eq!(lines(&todo_rows(todos[1..2].iter(), &done(&["docs/todo-DONE-menu.md"]), "None")), ["> Todos", "  > Done 1", "    todo-DONE-menu.md"]);
    }

    /// The sentence stands first in the project's part, and says another
    /// thing when a commit would take the files.
    #[test]
    fn private_files_are_told_of_first() {
        let file = |path: &str, name: &str| AiFile { path: path.to_string(), name: name.to_string() };
        let private = AiGroup { folder: "memory/ai/private".to_string(), title: "Private".to_string(), files: vec![file("p/MEMORY.md", "MEMORY.md"), file("p/phone.md", "phone.md")] };
        let mut files: AiFiles = AiFiles { project: AiLevel { memory: AiPart { groups: vec![private], files: Vec::new() }, skills: AiPart { files: vec![file("s/SKILL.md", "doc")], ..AiPart::default() }, ..AiLevel::default() }, private: vec!["p/phone.md".to_string()], ..AiFiles::default() };
        let rest: [&str; 7] = ["    > Memory 1", "      > Private 1", "        MEMORY.md", "        phone.md", "    > Skills 1", "      doc", ""];
        let told = |note: &str| -> Vec<String> { ["> Skills & rules", "  > Project", &format!("    {note}")].iter().copied().chain(rest[..6].iter().copied()).map(str::to_string).collect() };
        assert_eq!(lines(&ai_rows(&files, true)), told(PRIVATE_NOTE));
        assert_eq!(lines(&ai_rows(&files, false)), told(PRIVATE_NOT_IGNORED_NOTE));
        assert_eq!(ai_rows(&files, true)[4].key, private_memory_group(), "what a press on the sentence opens");
        files.private.clear();
        assert!(!ai_rows(&files, true).iter().any(|row| row.key == RowKey::PrivateNote));
    }

    /// The person's skills and Storvald's stand under one "Skills", and two of
    /// one name say which is used.
    #[test]
    fn storvalds_stand_beside_the_persons_own() {
        let group = |owner: &str, title: &str, files: &[(&str, &str)]| AiGroup { folder: format!("skills/{owner}"), title: title.to_string(), files: files.iter().map(|(path, name)| AiFile { path: path.to_string(), name: name.to_string() }).collect() };
        let skills: AiPart = AiPart { groups: vec![group("human", "Yours", &[("a/SKILL.md", "doc"), ("b/SKILL.md", "land")]), group("storvald", "Storvald's", &[("storvald:/skills/doc/SKILL.md", "doc")])], files: Vec::new() };
        let beside: Vec<(String, &'static str)> = vec![("storvald:/skills/doc/SKILL.md".to_string(), "yours is used")];
        let files: AiFiles = AiFiles { system: AiLevel { skills, ..AiLevel::default() }, beside, ..AiFiles::default() };
        assert_eq!(lines(&ai_rows(&files, true)), ["> Skills & rules", "  > System", "    > Skills 3", "      > Yours 2", "        doc", "        land", "      > Storvald's 1", "        doc [yours is used]"]);
        // Rules and skills taken from GitHub say so first.
        let updated: Option<AiFile> = Some(AiFile { path: crate::system_set::UPDATES_PATH.to_string(), name: "2 skills updated".to_string() });
        let files: AiFiles = AiFiles { updated, ..files };
        assert_eq!(lines(&ai_rows(&files, true))[..4], ["> Skills & rules", "  > System", "    2 skills updated", "    > Skills 3"]);
    }
}
