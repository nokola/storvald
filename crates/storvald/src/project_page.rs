//! A project's page: what the window shows under its strip of tabs
//! while the project's tab is picked. Picture: `ui/project_page.gogo`.
//!
//! At its left, the project's folders and files as a tree. A folder is
//! read from the disk when it opens, so a project of many thousand files
//! costs the folders that are open and no more.
//!
//! The tree follows the disk: a file that is made, renamed or deleted
//! comes and goes in it, and a `.md` file with items that have a status
//! (`tracker`) shows how much of them is completed, counted again as the
//! file is saved.

use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use turbodot::prelude::*;

use crate::AppState;
use crate::home_page::project_name;
use crate::tracker::{Progress, progress_of};
use crate::ui::project_page::{Handler, NAMES, PAGE};

/// The one folder of a project the tree leaves out: git's own store,
/// thousands of files no person reads.
const LEFT_OUT: &str = ".git";

/// How long one frame may count trackers: the rest waits for the next
/// frame, so a folder of hundreds opens at once and fills in.
const COUNT_A_FRAME: Duration = Duration::from_millis(4);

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

/// Whether the file at `path` can be a tracker: Markdown, by its name.
fn is_markdown(path: &str) -> bool {
    path.rsplit_once('.').is_some_and(|(_, ending)| ending.eq_ignore_ascii_case("md"))
}

/// The folder `path` lies in, from the project's folder: "" for what lies
/// in the project's folder itself.
fn folder_of(path: &str) -> &str {
    path.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// A row of the tree as the tree takes it: `progress` is what its file
/// tracks, `None` for a folder, a file that tracks nothing, and one not
/// counted yet.
fn item_of(row: &FileRow, progress: Option<&Progress>) -> Item {
    let mut fields: Vec<(String, ItemValue)> = vec![
        ("path".to_string(), ItemValue::Str(row.path.clone())),
        ("type".to_string(), ItemValue::Str(if progress.is_some() { "tracker" } else { "file" }.to_string())),
        ("name".to_string(), ItemValue::Str(row.name.clone())),
        ("level".to_string(), ItemValue::Int(i64::from(row.level))),
        ("is_file".to_string(), ItemValue::Bool(row.is_file)),
    ];
    if let Some(progress) = progress {
        fields.push(("left".to_string(), ItemValue::Str(progress.in_short())));
        fields.push(("percent".to_string(), ItemValue::Int(i64::from(progress.percent()))));
        fields.push(("percent_text".to_string(), ItemValue::Str(format!("{}%", progress.percent()))));
    }
    Item::Record(fields)
}

/// A project's page: the project's folder, and the rows of its tree as
/// they were last read.
pub struct ProjectPage {
    folder: PathBuf,
    /// The rows the tree has, in its order. Read again from the disk
    /// each time a folder opens.
    rows: Vec<FileRow>,
    /// What each `.md` file tracks, by its path: `None` for one that
    /// tracks nothing. A file not in it was not counted yet, or was
    /// saved since.
    counted: HashMap<String, Option<Progress>>,
    /// The paths still to count, first to last.
    to_count: VecDeque<String>,
    /// The file that was pressed last.
    picked: Option<String>,
}

impl ProjectPage {
    /// Page of the project in `folder`.
    pub fn new(folder: PathBuf) -> ProjectPage {
        ProjectPage { folder, rows: Vec::new(), counted: HashMap::new(), to_count: VecDeque::new(), picked: None }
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
        self.to_count = self.rows.iter().filter(|row| row.is_file && is_markdown(&row.path) && !self.counted.contains_key(&row.path)).map(|row| row.path.clone()).collect();
        // Most projects are counted here: their rows come with their bars
        // and move no more.
        self.count_for(COUNT_A_FRAME);
        let items: Vec<Item> = self.rows.iter().map(|row| item_of(row, self.progress(&row.path))).collect();
        host.ui.set_items(NAMES.rows, &items).expect("each row has a path of its own");
        self.show_picked(host);
    }

    /// What the file at `path` tracks; `None` when that is nothing or not
    /// counted yet.
    pub fn progress(&self, path: &str) -> Option<&Progress> {
        self.counted.get(path)?.as_ref()
    }

    /// Reads and counts the files in `to_count` until `time` is over, one
    /// at the least.
    ///
    /// Returns the paths it counted.
    fn count_for(&mut self, time: Duration) -> Vec<String> {
        let started: Instant = Instant::now();
        let mut out: Vec<String> = Vec::new();
        while let Some(path) = self.to_count.pop_front() {
            // A file that cannot be read tracks nothing.
            let text: Vec<u8> = std::fs::read(self.folder.join(&path)).unwrap_or_default();
            self.counted.insert(path.clone(), progress_of(&String::from_utf8_lossy(&text)));
            out.push(path);
            if started.elapsed() >= time {
                break;
            }
        }
        out
    }

    /// Hands the tree the rows of `paths` with what they track now.
    fn show_counts(&self, host: &mut Host<AppState>, paths: &[String]) {
        for row in self.rows.iter().filter(|row| paths.contains(&row.path)) {
            host.ui.set_item(NAMES.rows, &item_of(row, self.progress(&row.path))).expect("a row as `show_files` hands it");
        }
        if self.picked.as_ref().is_some_and(|picked| paths.contains(picked)) {
            self.show_picked(host);
        }
    }

    /// Names the pressed file at the right, with what it tracks.
    fn show_picked(&self, host: &mut Host<AppState>) {
        let Some(picked) = &self.picked else { return };
        host.ui.set_text(NAMES.picked_file, picked);
        host.ui.set_text(NAMES.picked_items, &self.progress(picked).map(|progress| format!("{}%: {}", progress.percent(), progress.in_full())).unwrap_or_default());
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
        host.files.watch(&self.folder);
        self.show_files(host);
    }

    /// Counts the trackers a frame had no time for yet.
    fn frame(&mut self, host: &mut Host<AppState>, _dt_sec: f32) {
        if !self.to_count.is_empty() {
            let counted: Vec<String> = self.count_for(COUNT_A_FRAME);
            self.show_counts(host, &counted);
        }
    }

    fn needs_frames(&self, _app: &AppState) -> bool {
        !self.to_count.is_empty()
    }

    /// Something in the project changed on the disk. A saved tracker is
    /// counted again; a file or a folder that came or went where the tree
    /// shows its neighbours has the open folders read again.
    ///
    /// What lies in a closed folder costs a look at its name: a build
    /// writes thousands of files nobody sees.
    fn files_changed(&mut self, host: &mut Host<AppState>, changed: &[PathBuf]) {
        let mut is_tree_changed: bool = false;
        let mut saved: Vec<String> = Vec::new();
        for path in changed {
            let Ok(below) = path.strip_prefix(&self.folder) else { continue };
            let key: String = below.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
            // The project's own folder: the OS lost count of what changed.
            if key.is_empty() {
                self.counted.clear();
                is_tree_changed = true;
                continue;
            }
            if is_markdown(&key) {
                self.counted.remove(&key);
            }
            let folder: &str = folder_of(&key);
            let is_folder_shown: bool = folder.is_empty() || host.ui.opened_keys(NAMES.files).iter().any(|open| matches!(open, ItemKey::Str(open) if open == folder));
            if key == LEFT_OUT || !is_folder_shown {
                continue;
            }
            let is_there: bool = path.exists();
            match self.rows.iter().find(|row| row.path == key) {
                Some(row) if is_there && row.is_file != path.is_dir() => {
                    if row.is_file && is_markdown(&key) {
                        saved.push(key);
                    }
                }
                None if !is_there => {}
                _ => is_tree_changed = true,
            }
        }
        if is_tree_changed {
            self.show_files(host);
        } else if !saved.is_empty() {
            self.to_count.extend(saved);
            let counted: Vec<String> = self.count_for(COUNT_A_FRAME);
            self.show_counts(host, &counted);
        }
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
                    self.picked = Some(path);
                    self.show_picked(host);
                }
            }
            Handler::FilePressed(_) => {}
        }
    }
}
