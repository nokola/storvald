//! A project's page: what the window shows under its strip of tabs
//! while the project's tab is picked. Picture: `ui/project_page.gogo`.
//!
//! At its left, the project's folders and files as a tree. A folder is
//! read from the disk when it opens, so a project of many thousand files
//! costs the folders that are open and no more.

use std::path::{Path, PathBuf};

use turbodot::prelude::*;

use crate::AppState;
use crate::home_page::project_name;
use crate::ui::project_page::{Handler, NAMES, PAGE};

/// The one folder of a project the tree leaves out: git's own store,
/// thousands of files no person reads.
const LEFT_OUT: &str = ".git";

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

/// A project's page: the project's folder, and the rows of its tree as
/// they were last read.
pub struct ProjectPage {
    folder: PathBuf,
    /// The rows the tree has, in its order. Read again from the disk
    /// each time a folder opens.
    rows: Vec<FileRow>,
}

impl ProjectPage {
    /// Page of the project in `folder`.
    pub fn new(folder: PathBuf) -> ProjectPage {
        ProjectPage { folder, rows: Vec::new() }
    }

    /// The project's folder.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The rows the tree has: what lies in the project's folder, and in
    /// each folder that is open.
    pub fn rows(&self) -> &[FileRow] {
        &self.rows
    }

    /// Reads the project's folder and every open folder from the disk
    /// and hands the tree its rows.
    ///
    /// Needed at each open of a folder, not once: a folder's files are
    /// not read before it opens, and what was read before may have
    /// changed on the disk since. The tree keeps each row's side (open,
    /// selected, under the keyboard's cursor) by its path.
    fn show_files(&mut self, host: &mut Host<AppState>) {
        let open: &[ItemKey] = host.ui.opened_keys(NAMES.files);
        self.rows = project_rows(&self.folder, &|path: &str| open.iter().any(|key| matches!(key, ItemKey::Str(open_path) if open_path == path)));
        let items: Vec<Item> = self
            .rows
            .iter()
            .map(|row| {
                Item::Record(vec![
                    ("path".to_string(), ItemValue::Str(row.path.clone())),
                    ("name".to_string(), ItemValue::Str(row.name.clone())),
                    ("level".to_string(), ItemValue::Int(i64::from(row.level))),
                    ("is_file".to_string(), ItemValue::Bool(row.is_file)),
                ])
            })
            .collect();
        host.ui.set_items(NAMES.rows, &items).expect("each row has a path of its own");
    }
}

impl Page<AppState> for ProjectPage {
    const PAGE: &'static BuiltPage = &PAGE;
    type Handler = Handler;

    /// Writes the project's name and its folder's path, and reads what
    /// lies in the folder, once.
    fn loaded(&mut self, host: &mut Host<AppState>) {
        host.ui.set_text(NAMES.project_name, &project_name(&self.folder));
        host.ui.set_text(NAMES.project_path, &self.folder.display().to_string());
        self.show_files(host);
    }

    fn handle(&mut self, host: &mut Host<AppState>, event: PageEvent<Handler>) {
        match event.handler {
            // A folder opened: it is open in the tree already, so the
            // rows read now show under it in this frame.
            Handler::FolderOpened(_, true) => self.show_files(host),
            // A folder closed: the tree has folded its rows away.
            Handler::FolderOpened(_, false) => {}
            // A tap or Enter on a row. A file's is named at the right,
            // where its preview will show.
            Handler::FilePressed(ItemKey::Str(path)) => {
                if self.rows.iter().any(|row| row.is_file && row.path == path) {
                    host.ui.set_text(NAMES.picked_file, &path);
                }
            }
            Handler::FilePressed(_) => {}
        }
    }
}
