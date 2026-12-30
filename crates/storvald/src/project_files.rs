//! What lies in a project's folder, read from the disk: the rows its tree
//! shows (`project_rows`), and every todo file in it (`TodoFiles`).
//!
//! Reads run on a thread (`Reading`), never on the window's: a start
//! draws its first frame while the disk answers, and a drive that is gone
//! holds nothing up.

use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::{Duration, Instant};

use crate::ai_files::{AiFiles, AiFolders};
use crate::live_program::LivePrograms;
use crate::run_command;
use crate::sessions::{Session, sessions_of};
use crate::tracker::{Progress, progress_of};

/// The one folder of a project that is never shown nor looked into: git's
/// own store, thousands of files no person reads.
pub(crate) const LEFT_OUT: &str = ".git";

/// How long a read of what shows goes on counting todo files before it
/// hands over what it has: rows are waited for, the last counts are not.
const COUNT_WITH_ROWS: Duration = Duration::from_millis(8);

/// How many it counts however long that takes: more than a tall screen
/// shows. A file in view that is counted later grows under the reader's
/// eyes.
const COUNT_AT_LEAST: usize = 60;

/// One row of a project's tree: a folder or a file under the project's
/// folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileRow {
    /// Where it is, from the project's folder, with `/` between the
    /// parts (`src/ui/home.gogo`): the row's key. Two files of one name
    /// in two folders are two keys.
    pub path: String,
    /// Its own name (`home.gogo`): what the row shows.
    pub name: String,
    /// How deep it sits: 0 for what lies in the project's folder itself.
    pub level: u16,
    /// A file: its row does not open.
    pub is_file: bool,
}

/// Reads what lies in `folder` into `rows`, folders first, each list by
/// name with no notice of capitals, and after each folder `is_open`
/// answers yes for, what lies in it, one level deeper.
///
/// Needed in one walk so the rows come in the order a Tree takes them:
/// a folder, then what it holds.
///
/// Gotcha: a folder that cannot be read (no leave to, or deleted since
/// its row was made) adds no row: it shows as an empty folder.
///
/// `key` is `folder`'s own path from the project's folder ("" for the
/// project's folder), and `level` the level of the rows it adds.
fn read_rows(folder: &Path, key: &str, level: u16, is_open: &dyn Fn(&str) -> bool, rows: &mut Vec<FileRow>) {
    let Ok(entries) = std::fs::read_dir(folder) else { return };
    let mut found: Vec<(bool, String)> = entries
        .filter_map(Result::ok)
        .map(|entry| (!entry.path().is_dir(), entry.file_name().to_string_lossy().into_owned()))
        .filter(|(is_file, name)| *is_file || name != LEFT_OUT)
        .collect();
    found.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.to_lowercase().cmp(&b.1.to_lowercase())).then_with(|| a.1.cmp(&b.1)));
    for (is_file, name) in found {
        let path: String = if key.is_empty() { name.clone() } else { format!("{key}/{name}") };
        let is_read: bool = !is_file && is_open(&path);
        rows.push(FileRow { path: path.clone(), name: name.clone(), level, is_file });
        if is_read {
            read_rows(&folder.join(&name), &path, level + 1, is_open, rows);
        }
    }
}

/// The rows of the project in `folder` that a tree with the folders
/// `is_open` answers yes for shows: what lies in the project's folder,
/// and under each open folder what lies in it.
pub fn project_rows(folder: &Path, is_open: &dyn Fn(&str) -> bool) -> Vec<FileRow> {
    let mut rows: Vec<FileRow> = Vec::new();
    read_rows(folder, "", 0, is_open, &mut rows);
    rows
}

/// Whether the file at `path` is a todo file, by its name: `todo*.md`,
/// with no notice of capitals (`docs/TODO-main.md`).
///
/// Needed because any Markdown file can hold lines that look like items:
/// a guide that shows how a todo file is written is none.
pub(crate) fn is_todo_file(path: &str) -> bool {
    let name: &[u8] = path.rsplit('/').next().unwrap_or(path).as_bytes();
    let (start, ending): (&[u8], &[u8]) = (b"todo", b".md");
    name.len() >= start.len() + ending.len() && name[..start.len()].eq_ignore_ascii_case(start) && name[name.len() - ending.len()..].eq_ignore_ascii_case(ending)
}

/// The folder `path` lies in, from the project's folder: "" for what lies
/// in the project's folder itself.
pub(crate) fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Whether `path` is `folder` or lies in it, at any depth.
pub(crate) fn is_in(path: &str, folder: &str) -> bool {
    folder.is_empty() || path.strip_prefix(folder).is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// `path`, which lies under `folder`, as the rows name it: from the
/// project's folder, with `/` between the parts. `None`: it lies elsewhere.
pub(crate) fn key_of(folder: &Path, path: &Path) -> Option<String> {
    Some(path.strip_prefix(folder).ok()?.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/"))
}

/// Reads the file at `path` of the project in `folder` and counts its
/// items. `None`: it tracks nothing, or cannot be read.
pub(crate) fn count(folder: &Path, path: &str) -> Option<Progress> {
    let text: Vec<u8> = std::fs::read(folder.join(path)).ok()?;
    progress_of(&String::from_utf8_lossy(&text))
}

/// The folders of a project, its files and the todo files among them,
/// all of them but what git ignores.
///
/// Needed for the percent a folder's row shows: it is of every todo file
/// in the folder, at any depth, and a closed folder's files have no rows.
/// And for Ctrl+P, which finds any file of every open project by its name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TodoFiles {
    /// Every folder that was looked into, the project's own as "".
    pub(crate) folders: HashSet<String>,
    /// Every file in them that is a todo file by its name, with items in
    /// it or none.
    pub(crate) files: HashSet<String>,
    /// Every file in them, by its path from the project's folder.
    pub(crate) every_file: HashSet<String>,
}

impl TodoFiles {
    /// Looks through the project in `folder`.
    ///
    /// What git ignores is passed, with a repository or without one: a
    /// build's output holds other people's todo files by the hundred.
    fn find(folder: &Path) -> TodoFiles {
        let mut found: TodoFiles = TodoFiles::default();
        let walk = ignore::WalkBuilder::new(folder).hidden(false).ignore(false).require_git(false).filter_entry(|entry| entry.file_name() != LEFT_OUT).build();
        for entry in walk.filter_map(Result::ok) {
            let Some(key) = key_of(folder, entry.path()) else { continue };
            if entry.file_type().is_some_and(|kind| kind.is_dir()) {
                found.folders.insert(key);
            } else {
                if is_todo_file(&key) {
                    found.files.insert(key.clone());
                }
                found.every_file.insert(key);
            }
        }
        found
    }

    /// How much is done in each folder that holds todo files, by the
    /// folder's path, the project's own as "": the items of all of them
    /// together. `counted` is what each file tracks.
    pub(crate) fn folder_progress(&self, counted: &HashMap<String, Option<Progress>>) -> HashMap<String, Progress> {
        let mut out: HashMap<String, Progress> = HashMap::new();
        for file in &self.files {
            let Some(Some(progress)) = counted.get(file) else { continue };
            let mut folder: &str = folder_of(file);
            loop {
                match out.get_mut(folder) {
                    Some(sum) => sum.add(progress),
                    None => {
                        out.insert(folder.to_string(), *progress);
                    }
                }
                if folder.is_empty() {
                    break;
                }
                folder = folder_of(folder);
            }
        }
        out
    }
}

/// What a read brings back.
#[derive(Debug, Default)]
pub(crate) struct Read {
    /// The project's folder is there.
    pub is_there: bool,
    /// The rows of the folder and of the open folders in it.
    pub rows: Vec<FileRow>,
    /// The rules, the memory and the skills an AI agent reads there.
    pub ai_files: AiFiles,
    /// The sessions Storvald started there.
    pub sessions: Vec<Session>,
    /// The command that runs it.
    pub run_command: Option<String>,
    /// Its program that can run live.
    pub live_programs: LivePrograms,
    /// What each file that was counted tracks. A read of what shows may
    /// not come to all of them; a read of everything does.
    pub counted: HashMap<String, Option<Progress>>,
    /// Those of the open files asked about that are not there.
    pub gone_files: Vec<String>,
    /// Of a read of everything (`Reading::everything`): the project's
    /// files, all of them counted.
    pub todo_files: Option<TodoFiles>,
}

/// A read of a project that runs on a thread of its own, until it is
/// taken. One that is dropped ends by itself.
pub(crate) struct Reading {
    of_thread: Receiver<Read>,
    /// The folders that were open when it started: its rows are for them.
    pub open: HashSet<String>,
}

impl Reading {
    /// Reads what the project in `folders` shows with the folders `open`
    /// open, and counts for a short time the files `todos`, then the todo
    /// files among the rows, the ones from the row `top` on first.
    ///
    /// Needed from there: those are the files in view. `todos` are the ones
    /// the list Todos shows before the project was looked through.
    ///
    /// Says which of the files `open_files` are gone.
    pub fn shown(folders: AiFolders, open: HashSet<String>, top: Option<String>, todos: Vec<String>, open_files: Vec<String>) -> Reading {
        Reading::start(folders, open, move |folders, open| {
            let started: Instant = Instant::now();
            let folder: &Path = &folders.project;
            let rows: Vec<FileRow> = project_rows(folder, &|path: &str| open.contains(path));
            let ai_files: AiFiles = AiFiles::read(folders);
            let first: usize = rows.iter().position(|row| Some(&row.path) == top.as_ref()).unwrap_or(0);
            let in_view_first = todos.iter().chain(rows[first..].iter().chain(&rows[..first]).filter(|row| row.is_file && is_todo_file(&row.path)).map(|row| &row.path)).enumerate().take_while(|(at, _)| *at < COUNT_AT_LEAST || started.elapsed() < COUNT_WITH_ROWS);
            let counted: HashMap<String, Option<Progress>> = in_view_first.map(|(_, path)| (path.clone(), count(folder, path))).collect();
            let gone_files: Vec<String> = open_files.into_iter().filter(|path| !folder.join(path).is_file()).collect();
            Read { is_there: !rows.is_empty() || folder.is_dir(), rows, ai_files, sessions: sessions_of(folder), run_command: run_command::of(folder), live_programs: LivePrograms::of(folder), counted, gone_files, todo_files: None }
        })
    }

    /// As `shown`, and looks through the whole project and counts every
    /// todo file in it.
    pub fn everything(folders: AiFolders, open: HashSet<String>) -> Reading {
        Reading::start(folders, open, |folders, open| {
            let folder: &Path = &folders.project;
            let rows: Vec<FileRow> = project_rows(folder, &|path: &str| open.contains(path));
            let ai_files: AiFiles = AiFiles::read(folders);
            let todo_files: TodoFiles = TodoFiles::find(folder);
            // The rows hold files git ignores too, in a folder that is open.
            let of_rows = rows.iter().filter(|row| row.is_file && is_todo_file(&row.path) && !todo_files.files.contains(&row.path)).map(|row| &row.path);
            let counted: HashMap<String, Option<Progress>> = todo_files.files.iter().chain(of_rows).map(|path| (path.clone(), count(folder, path))).collect();
            Read { is_there: !rows.is_empty() || folder.is_dir(), rows, ai_files, sessions: sessions_of(folder), run_command: run_command::of(folder), live_programs: LivePrograms::of(folder), counted, gone_files: Vec::new(), todo_files: Some(todo_files) }
        })
    }

    fn start(folders: AiFolders, open: HashSet<String>, read: impl FnOnce(&AiFolders, &HashSet<String>) -> Read + Send + 'static) -> Reading {
        let (to_page, of_thread) = mpsc::channel();
        let for_thread: HashSet<String> = open.clone();
        // An error: the OS has no thread to give. The page then hears that
        // the read ended with nothing.
        let _ = std::thread::Builder::new().name("storvald-read".to_string()).spawn(move || {
            // An error: the page is gone.
            let _ = to_page.send(read(&folders, &for_thread));
        });
        Reading { of_thread, open }
    }

    /// What was read, waiting for it no longer than `time`.
    ///
    /// Returns `None` while the read goes on, and an empty read when its
    /// thread ended with none.
    pub fn take(&self, time: Duration) -> Option<Read> {
        match self.of_thread.recv_timeout(time) {
            Ok(read) => Some(read),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => Some(Read::default()),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    /// A folder's percent is of every todo file in it and in the folders
    /// under it, by their items; what git ignores is passed.
    #[test]
    fn a_folder_sums_the_todo_files_in_it() {
        let folder: PathBuf = std::env::temp_dir().join(format!("storvald_project_files_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        let files = [
            ("docs/todo-plan.md", "- DONE one\n- DONE two\n- DONE three"),
            ("docs/old/TODO-more.MD", "- TODO one"),
            ("docs/old/todo-words.md", "no items"),
            ("docs/guide.md", "- TODO an example of an item"),
            ("src/main.rs", "- TODO not a todo file"),
            ("target/doc/todo.md", "- TODO another's"),
            (".git/todo.md", "- TODO git's"),
            (".claude/todo-notes.md", "- CUT it"),
            ("todo.md", "- TODO at the top"),
            (".gitignore", "target/\n"),
        ];
        for (file, text) in files {
            let path: PathBuf = folder.join(file);
            std::fs::create_dir_all(path.parent().expect("a file lies in a folder")).expect("the folder can be made");
            std::fs::write(path, text).expect("the file can be written");
        }
        let folders = |project: PathBuf| AiFolders { project, system: None };
        let read: Read = Reading::everything(folders(folder.clone()), HashSet::from(["target".to_string(), "target/doc".to_string()])).take(Duration::from_secs(20)).expect("the read ends");
        let todo_files: TodoFiles = read.todo_files.expect("everything was read");
        let mut sums: Vec<(String, u32, u32)> = todo_files.folder_progress(&read.counted).into_iter().map(|(path, sum)| (path, sum.percent(), sum.total())).collect();
        sums.sort();
        assert_eq!(sums, [(String::new(), 66, 6), (".claude".to_string(), 100, 1), ("docs".to_string(), 75, 4), ("docs/old".to_string(), 0, 1)]);
        assert_eq!(read.counted["target/doc/todo.md"].map(|progress| progress.total()), Some(1), "its own row, in an open folder, says it");
        assert!(read.is_there && !Reading::shown(folders(folder.join("nowhere")), HashSet::new(), None, Vec::new(), Vec::new()).take(Duration::from_secs(20)).expect("the read ends").is_there);
        let _ = std::fs::remove_dir_all(&folder);
    }

    #[test]
    fn a_todo_file_is_one_by_its_name() {
        for path in ["todo.md", "docs/todo-tree.md", "docs/TODO-main.md", "Todo.MD", "todos.md"] {
            assert!(is_todo_file(path), "{path}");
        }
        for path in ["readme.md", "docs/plan.md", "my-todo.md", "todo.txt", "todo/plan.md", "todo", "to.md", ""] {
            assert!(!is_todo_file(path), "{path}");
        }
    }

    #[test]
    fn a_path_is_in_its_folders_and_no_others() {
        assert!(is_in("docs/a.md", "docs") && is_in("docs", "docs") && is_in("docs/a.md", ""));
        assert!(!is_in("docs2/a.md", "docs") && !is_in("docs", "docs/old"));
    }
}
