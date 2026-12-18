//! The rows of a project page's side pane: one tree that holds its lists,
//! each a row at level 0 that opens like a folder (docs/todo-claude.md/CL21).
//!
//! One tree, so one scroll bar, one cursor for the keyboard and one picked
//! row; what each list holds is put together here, with no page.

use std::collections::HashMap;

use turbodot::gogo::ItemKey;

use crate::ai_files::{AiFile, AiFiles, AiLevel, AiPart};
use crate::project_files::FileRow;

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
    Todos,
    SkillsAndRules,
    Files,
}

impl List {
    /// Every list, top to bottom. Files is last: opened deep it is the
    /// longest, and would push the others out of view.
    pub const ALL: [List; 3] = [List::Todos, List::SkillsAndRules, List::Files];

    /// What its row says.
    pub const fn title(self) -> &'static str {
        match self {
            List::Todos => "Todos",
            List::SkillsAndRules => "Skills & rules",
            List::Files => "Files",
        }
    }

    /// The first part of the keys of its rows.
    const fn word(self) -> &'static str {
        match self {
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
    /// A row that only holds others (`group/project/rules`).
    Group(String),
    /// The sentence over a project's private files.
    PrivateNote,
    /// The words in a list that has nothing (`words/todos`).
    Words(List),
}

impl RowKey {
    /// The key as the tree has it and as it is kept between runs.
    pub fn text(&self) -> String {
        match self {
            RowKey::List(list) => list.word().to_string(),
            RowKey::File(path) => format!("{}/{path}", List::Files.word()),
            RowKey::Todo(path) => format!("{}/{path}", List::Todos.word()),
            RowKey::AiFile(path) => format!("{}/{path}", List::SkillsAndRules.word()),
            RowKey::Group(name) => format!("group/{name}"),
            RowKey::PrivateNote => "note/private".to_string(),
            RowKey::Words(list) => format!("words/{}", list.word()),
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
            "group" => Some(RowKey::Group(rest_text())),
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
            RowKey::File(path) | RowKey::Todo(path) | RowKey::AiFile(path) => Some(path),
            _ => None,
        }
    }
}

impl From<&RowKey> for ItemKey {
    fn from(key: &RowKey) -> ItemKey {
        ItemKey::Str(key.text())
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
}

impl SideRow {
    /// A row that holds others.
    fn holder(key: RowKey, level: u16, title: &str, count: Option<usize>) -> SideRow {
        SideRow { key, level, is_leaf: false, title: title.to_string(), count }
    }

    /// A row that holds none.
    fn leaf(key: RowKey, level: u16, title: &str) -> SideRow {
        SideRow { key, level, is_leaf: true, title: title.to_string(), count: None }
    }
}

/// Whether the todo file named `name` is one whose work is over, by its
/// name: `todo-DONE-<topic>.md`, with no notice of capitals.
fn is_closed_todo(name: &str) -> bool {
    const START: &str = "todo-done-";
    name.get(..START.len()).is_some_and(|start| start.eq_ignore_ascii_case(START))
}

/// The rows of Todos: the files in `todos` (paths) by name, and those whose
/// work is over in a row "Done" at the end. Two files of one name say their
/// whole path.
///
/// `words` stands in a list with none: "No todo*.md file yet." once the
/// project was looked through.
pub fn todo_rows<'a>(todos: impl Iterator<Item = &'a String>, words: &str) -> Vec<SideRow> {
    let mut sorted: Vec<(&str, &String)> = todos.map(|path| (path.rsplit('/').next().unwrap_or(path), path)).collect();
    sorted.sort_by_cached_key(|(name, path)| (is_closed_todo(name), name.to_lowercase(), *path));
    let mut named: HashMap<&str, usize> = HashMap::new();
    for (name, _) in &sorted {
        *named.entry(name).or_default() += 1;
    }
    let closed: usize = sorted.iter().filter(|(name, _)| is_closed_todo(name)).count();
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

/// The rows of `part`, a level's rules or memory, under a row that says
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
    if !level.skills.is_empty() {
        out.push(SideRow::holder(RowKey::Group(format!("{key}/skills")), 2, "Skills", Some(level.skills.len())));
        file_rows(&level.skills, 3, out);
    }
}

/// The key of the project's private memory in "Skills & rules".
pub fn private_memory_group() -> RowKey {
    RowKey::Group("project/memory/ai/private".to_string())
}

/// The rows of "Skills & rules": the project's, then the person's own.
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
    if let Some(system) = files.system.as_ref().filter(|system| !system.is_empty()) {
        out.push(SideRow::holder(RowKey::Group("system".to_string()), 1, "System", None));
        level_rows(system, "system", &mut out);
    }
    if out.len() == 1 {
        out.push(SideRow::leaf(RowKey::Words(List::SkillsAndRules), 1, "No rules, memory or skills yet."));
    }
    out
}

/// The rows of Files: `rows` one level in, or `words` when there is none.
pub fn project_file_rows(rows: &[FileRow], words: &str) -> Vec<SideRow> {
    let mut out: Vec<SideRow> = Vec::with_capacity(rows.len() + 2);
    out.push(SideRow::holder(RowKey::List(List::Files), 0, List::Files.title(), None));
    if rows.is_empty() {
        out.push(SideRow::leaf(RowKey::Words(List::Files), 1, words));
    }
    out.extend(rows.iter().map(|row| SideRow { key: RowKey::File(row.path.clone()), level: row.level + 1, is_leaf: row.is_file, title: row.name.clone(), count: None }));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_files::AiGroup;

    /// Each row as a line, two spaces a level, with its count.
    fn lines(rows: &[SideRow]) -> Vec<String> {
        rows.iter().map(|row| format!("{}{}{}{}", "  ".repeat(usize::from(row.level)), if row.is_leaf { "" } else { "> " }, row.title, row.count.map(|count| format!(" {count}")).unwrap_or_default())).collect()
    }

    #[test]
    fn a_key_comes_back_from_its_text() {
        let path = || "src/files/a.rs".to_string();
        for key in [RowKey::List(List::Todos), RowKey::List(List::Files), RowKey::File(path()), RowKey::Todo(path()), RowKey::AiFile("C:/Users/me/.claude/CLAUDE.md".to_string()), RowKey::Group("project/rules".to_string()), RowKey::PrivateNote, RowKey::Words(List::SkillsAndRules)] {
            assert_eq!(RowKey::of_text(&key.text()), Some(key));
        }
        for text in ["", "src", "src/main.rs", "note/other", "words/other"] {
            assert_eq!(RowKey::of_text(text), None, "{text}");
        }
    }

    /// Open trackers by name, closed ones in a row at the end, and two of
    /// one name told apart by their folders.
    #[test]
    fn closed_todo_files_sit_in_done() {
        let todos: Vec<String> = ["docs/todo-tree.md", "docs/todo-DONE-menu.md", "TODO-main.md", "web/todo.md", "todo.md", "docs/todo-done.md"].map(str::to_string).to_vec();
        assert_eq!(lines(&todo_rows(todos.iter(), "None")), ["> Todos", "  todo-done.md", "  TODO-main.md", "  todo-tree.md", "  todo.md", "  web/todo.md", "  > Done 1", "    todo-DONE-menu.md"]);
        assert_eq!(lines(&todo_rows([].iter(), "None yet.")), ["> Todos", "  None yet."]);
        assert_eq!(lines(&todo_rows(todos[1..2].iter(), "None")), ["> Todos", "  > Done 1", "    todo-DONE-menu.md"]);
    }

    /// The sentence stands first in the project's part, and says another
    /// thing when a commit would take the files.
    #[test]
    fn private_files_are_told_of_first() {
        let file = |path: &str, name: &str| AiFile { path: path.to_string(), name: name.to_string() };
        let private = AiGroup { folder: "memory/ai/private".to_string(), title: "Private".to_string(), files: vec![file("p/MEMORY.md", "MEMORY.md"), file("p/phone.md", "phone.md")] };
        let mut files: AiFiles = AiFiles { project: AiLevel { memory: AiPart { groups: vec![private], files: Vec::new() }, skills: vec![file("s/SKILL.md", "doc")], ..AiLevel::default() }, system: Some(AiLevel::default()), private: vec!["p/phone.md".to_string()] };
        let rest: [&str; 7] = ["    > Memory 1", "      > Private 1", "        MEMORY.md", "        phone.md", "    > Skills 1", "      doc", ""];
        let told = |note: &str| -> Vec<String> { ["> Skills & rules", "  > Project", &format!("    {note}")].iter().copied().chain(rest[..6].iter().copied()).map(str::to_string).collect() };
        assert_eq!(lines(&ai_rows(&files, true)), told(PRIVATE_NOTE));
        assert_eq!(lines(&ai_rows(&files, false)), told(PRIVATE_NOT_IGNORED_NOTE));
        assert_eq!(ai_rows(&files, true)[4].key, private_memory_group(), "what a press on the sentence opens");
        files.private.clear();
        assert!(!ai_rows(&files, true).iter().any(|row| row.key == RowKey::PrivateNote));
        assert_eq!(lines(&ai_rows(&AiFiles::default(), true)), ["> Skills & rules", "  No rules, memory or skills yet."]);
    }
}
