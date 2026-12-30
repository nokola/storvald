//! Files and folders made, renamed and deleted in the side pane: what the
//! menu of a row does (`ui/file_menu.gogo`), the field for a name in the row
//! itself, and the question before a delete.
//!
//! What the disk is asked is `file_names`.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};

use turbodot::gogo::Key;
use turbodot::prelude::*;

use super::{PaneLook, ProjectPage};
use crate::AppState;
use crate::cannot::cannot;
use crate::file_icons::icon_of;
use crate::file_names::{Made, is_free, make, on_disk, path_named, rename, renamed, renamed_in_layout, stem_len};
use crate::file_page::{FilePage, PlaceLeft};
use crate::pane_kind::guest_path;
use crate::project_files::{folder_of, is_in};
use crate::project_tree_page::ProjectTreePage;
use crate::side_rows::{List, RowKey, SideRow};
use crate::system_set::is_carried;
use crate::ui::project_tree_page::NAMES as TREE;

/// What a name is typed for.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Named {
    /// Something new in the folder at the path; "" is the project's own.
    New(Made, String),
    /// What is at the path.
    Renamed(String),
}

/// A name that is typed in a row of Files.
#[derive(Clone, Debug)]
pub(super) struct Naming {
    named: Named,
    /// What the field says.
    typed: String,
    /// Why that cannot be the name. Empty: it can, or nothing is typed.
    trouble: String,
}

impl Naming {
    /// The row with the field.
    fn row(&self) -> RowKey {
        match &self.named {
            Named::New(..) => RowKey::NewName,
            Named::Renamed(path) => RowKey::File(path.clone()),
        }
    }

    /// The path that what was typed stands for, in the project in `project`.
    ///
    /// Returns why it cannot be one.
    fn path(&self, project: &Path) -> Result<String, String> {
        match &self.named {
            Named::New(_, folder) => {
                let path: String = path_named(folder, &self.typed)?;
                is_free(project, &path).map(|()| path)
            }
            Named::Renamed(from) => {
                let path: String = path_named(folder_of(from), &self.typed)?;
                // Other capitals, or the name it has: `rename` knows.
                if path.to_lowercase() == from.to_lowercase() { Ok(path) } else { is_free(project, &path).map(|()| path) }
            }
        }
    }

    /// Puts the row of something new into `files`, the rows of Files, right
    /// under its folder's.
    pub(super) fn put_row(&self, files: &mut Vec<SideRow>) {
        let Named::New(_, folder) = &self.named else { return };
        let folder: RowKey = row_of(folder);
        let Some(at) = files.iter().position(|row| row.key == folder) else { return };
        files.insert(at + 1, SideRow::leaf(RowKey::NewName, files[at].level + 1, ""));
    }

    /// The row `row` as the tree takes it, with the field. `None`: another row
    /// has it.
    pub(super) fn item(&self, row: &SideRow) -> Option<Item> {
        if row.key != self.row() {
            return None;
        }
        let is_file: bool = !matches!(self.named, Named::New(Made::Folder, _)) && row.is_leaf;
        let name: &str = row.key.path().map_or("", name_of);
        Some(Item::Record(vec![
            ("key".to_string(), ItemValue::Str(row.key.text())),
            ("type".to_string(), ItemValue::Str("naming".to_string())),
            ("title".to_string(), ItemValue::Str(String::new())),
            ("level".to_string(), ItemValue::Int(i64::from(row.level))),
            ("is_leaf".to_string(), ItemValue::Bool(row.is_leaf)),
            ("icon".to_string(), ItemValue::Picture(icon_of(name, is_file, None))),
            ("typed".to_string(), ItemValue::Str(self.typed.clone())),
            ("trouble".to_string(), ItemValue::Str(self.trouble.clone())),
            ("trouble_shows".to_string(), shown(!self.trouble.is_empty())),
        ]))
    }
}

/// The question before a delete, while it shows.
#[derive(Debug)]
pub(super) struct DeleteQuestion {
    path: String,
    /// It goes to no bin.
    is_for_good: bool,
}

/// A delete that runs: what it is of, and how it ended.
#[derive(Debug)]
pub(super) struct Deleting {
    path: String,
    answer: Receiver<Result<(), String>>,
}

/// The row of the folder at `path` in Files; "" is the project's own.
fn row_of(path: &str) -> RowKey {
    if path.is_empty() { RowKey::List(List::Files) } else { RowKey::File(path.to_string()) }
}

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// `visibility=` of what shows or does not.
pub(super) fn shown(is_shown: bool) -> ItemValue {
    ItemValue::Str(if is_shown { "visible" } else { "gone" }.to_string())
}

/// What the menu of the row with the key `key` offers, as fields of its item:
/// whether something can be made there (the row "Files"), whether it can be
/// renamed and deleted, whether it has a path to copy.
pub(super) fn menu_fields(key: &RowKey) -> Vec<(String, ItemValue)> {
    match key {
        RowKey::List(list) => vec![("can_make".to_string(), shown(*list == List::Files))],
        // A file Storvald carries lies nowhere the person could go.
        RowKey::File(_) | RowKey::Todo(_) | RowKey::AiFile(_) | RowKey::Elsewhere(_) => vec![("can_change".to_string(), shown(matches!(key, RowKey::File(_)))), ("has_path".to_string(), shown(key.path().is_some_and(|path| !is_carried(path))))],
        _ => Vec::new(),
    }
}

impl ProjectPage {
    /// "New file" and "New folder" in the menu of the row with the key `key`:
    /// a row opens in the folder, with a field for the name.
    pub(super) fn ask_for_new(&mut self, host: &mut Host<AppState>, key: &ItemKey, made: Made) {
        let folder: String = match RowKey::of(key) {
            Some(RowKey::List(List::Files)) => String::new(),
            // Beside a file, in a folder.
            Some(RowKey::File(path)) => if self.folder.join(&path).is_dir() { path } else { folder_of(&path).to_string() },
            _ => return,
        };
        let mut is_folder_opened: bool = false;
        for open in [row_of(""), row_of(&folder)] {
            is_folder_opened |= ProjectPage::open_row(host, &open);
        }
        self.start_naming(host, Named::New(made, folder), is_folder_opened);
    }

    /// "Rename" in the menu of the row with the key `key`, or F2 on it: its
    /// name turns into a field.
    pub(super) fn ask_to_rename(&mut self, host: &mut Host<AppState>, key: &ItemKey) {
        if let Some(RowKey::File(path)) = RowKey::of(key) {
            self.start_naming(host, Named::Renamed(path), false);
        }
    }

    fn start_naming(&mut self, host: &mut Host<AppState>, named: Named, is_folder_opened: bool) {
        self.say(host, "");
        self.close_question(host);
        // A name that was typed elsewhere.
        self.leave_naming(host);
        let typed: String = if let Named::Renamed(path) = &named { name_of(path).to_string() } else { String::new() };
        // A name is typed over but for its ending; a folder's has none.
        let is_folder: bool = matches!(&named, Named::Renamed(path) if self.folder.join(path).is_dir());
        let letters: usize = if is_folder { usize::MAX } else { stem_len(&typed) };
        let naming: Naming = Naming { named, typed, trouble: String::new() };
        let row: ItemKey = ItemKey::from(&naming.row());
        self.naming = Some(naming);
        // A file that was made a moment ago is still read, and would take the
        // keyboard from this name.
        self.typing_due = None;
        for path in &self.open_files {
            if let Some((_, content)) = ProjectPage::box_of(host, path) {
                host.with_child_page(content, |file: &mut FilePage, _| file.leave_keyboard());
            }
        }
        if is_folder_opened { self.read_rows(host) } else { self.show_rows(host) }
        // The row's field takes the keyboard after the layout that shows it.
        ProjectPage::in_tree(host, |tree, host| {
            host.ui.scroll_to_key(TREE.lists, &row);
            tree.focus_name_after_layout(row.clone(), letters);
        });
    }

    /// Whether the field of the name that is typed still waits for the
    /// layout that shows its row and gives it the keyboard.
    fn is_name_focus_due(host: &mut Host<AppState>) -> bool {
        ProjectPage::in_tree(host, |tree, _| tree.is_name_focus_due()).unwrap_or(false)
    }

    /// Ends a name whose field has lost the keyboard: a press beside it takes
    /// the name that was typed, and drops one that cannot be or is none.
    pub(super) fn follow_naming(&mut self, host: &mut Host<AppState>) {
        let Some(row) = self.naming.as_ref().map(|naming| ItemKey::from(&naming.row())) else { return };
        let has_lost_keyboard: Option<bool> = ProjectPage::in_tree(host, |tree, host| !tree.is_name_focus_due() && ProjectTreePage::name_field(host, &row).is_none_or(|field| host.ui.input.focused() != Some(field)));
        if has_lost_keyboard == Some(true) {
            self.leave_naming(host);
        }
    }

    /// Takes the name that was typed, if it can be one, and the field away.
    fn leave_naming(&mut self, host: &mut Host<AppState>) {
        let Some(naming) = &self.naming else { return };
        if !naming.typed.trim().is_empty() && !ProjectPage::is_name_focus_due(host) {
            match self.take_name(host) {
                // What the person pressed keeps the keyboard.
                Ok(()) => {
                    ProjectPage::focus_row(host, None);
                    self.typing_due = None;
                }
                Err(why) => self.say(host, &why),
            }
        }
        self.drop_name(host);
    }

    /// Takes the field away. Returns false when no name is typed.
    fn drop_name(&mut self, host: &mut Host<AppState>) -> bool {
        let was_typed: bool = self.naming.take().is_some();
        if was_typed {
            ProjectPage::in_tree(host, |tree, _| tree.drop_name_focus());
            self.show_rows(host);
        }
        was_typed
    }

    /// Esc in the field: the row is as it was, and has the keyboard. Returns
    /// false when no name is typed.
    pub(super) fn close_name(&mut self, host: &mut Host<AppState>) -> bool {
        if let Some(naming) = &self.naming {
            let (Named::New(_, path) | Named::Renamed(path)) = &naming.named;
            ProjectPage::focus_row(host, Some(&row_of(path)));
        }
        self.drop_name(host)
    }

    /// Says `why` under the field; "" takes it away.
    fn show_name_trouble(&mut self, host: &mut Host<AppState>, why: &str) {
        let Some(naming) = self.naming.as_mut().filter(|naming| naming.trouble != why) else { return };
        naming.trouble = why.to_string();
        let naming: &Naming = naming;
        if let Some(item) = self.side_rows.iter().find_map(|row| naming.item(row)) {
            ProjectPage::in_tree(host, |_, host| host.ui.set_item(TREE.rows, &item).expect("a row as `show_rows` hands it"));
        }
    }

    /// Letters were typed in the field: what keeps them from being a name
    /// shows while it does.
    pub(super) fn check_name(&mut self, host: &mut Host<AppState>) {
        let Some(row) = self.naming.as_ref().map(|naming| ItemKey::from(&naming.row())) else { return };
        let typed: Option<String> = ProjectPage::in_tree(host, |_, host| ProjectTreePage::name_field(host, &row).and_then(|field| host.ui.text_of(field)).map(str::to_string)).flatten();
        let Some(typed) = typed else { return };
        let Some(naming) = &mut self.naming else { return };
        naming.typed = typed;
        let why: String = if naming.typed.trim().is_empty() { String::new() } else { naming.path(&self.folder).err().unwrap_or_default() };
        self.show_name_trouble(host, &why);
    }

    /// A key the field does not use itself. Enter takes the name; one that
    /// cannot be stays, and why stands under it.
    pub(super) fn name_key(&mut self, host: &mut Host<AppState>, kind: EventKind) {
        if matches!(kind, EventKind::Key { key: Key::Enter, .. })
            && let Err(why) = self.take_name(host)
        {
            self.show_name_trouble(host, &why);
        }
    }

    /// Makes the file or the folder with the name that was typed, or renames
    /// what it is of.
    ///
    /// Returns why that cannot be: the field stays then.
    fn take_name(&mut self, host: &mut Host<AppState>) -> Result<(), String> {
        let Some(naming) = self.naming.clone() else { return Ok(()) };
        let path: String = naming.path(&self.folder)?;
        match &naming.named {
            Named::New(made, _) => {
                make(&self.folder, &path, *made)?;
                self.drop_name(host);
                self.show_made(host, &path, *made);
            }
            Named::Renamed(from) => {
                if path != *from {
                    self.rename_to(host, from, &path)?;
                }
                self.drop_name(host);
                ProjectPage::focus_row(host, Some(&row_of(&path)));
            }
        }
        Ok(())
    }

    /// Tells the page that each of `paths` changed, as the OS does a moment
    /// later: the rows are right in this frame.
    fn paths_changed(&mut self, host: &mut Host<AppState>, paths: &[&str]) {
        let places: Vec<PathBuf> = paths.iter().map(|path| self.folder.join(path)).collect();
        self.files_changed(host, &places);
    }

    /// Opens the new file at `path` to type in, or the row of a new folder.
    fn show_made(&mut self, host: &mut Host<AppState>, path: &str, made: Made) {
        self.paths_changed(host, &[path]);
        match made {
            Made::File => {
                self.open_file(host, path.to_string());
                self.keep_file(host, path);
                self.typing_due = Some(path.to_string());
                self.show_in_tree(host, path);
            }
            Made::Folder => {
                ProjectPage::open_row(host, &row_of(path));
                self.show_in_files(host, path);
                ProjectPage::focus_row(host, Some(&row_of(path)));
            }
        }
    }

    /// Renames what is at `from`. The files that are open in it stay open where
    /// they are, at the place they showed.
    ///
    /// Gotcha: their steps of undo are gone, as each gets a page of its new
    /// name.
    fn rename_to(&mut self, host: &mut Host<AppState>, from: &str, to: &str) -> Result<(), String> {
        let elsewhere: Vec<(String, PathBuf)> = self.shown_elsewhere.iter().filter(|(path, _)| is_in(path, from)).cloned().collect();
        let open: Vec<String> = self.open_files.iter().chain(elsewhere.iter().map(|(path, _)| path)).filter(|path| is_in(path, from)).cloned().collect();
        for path in &open {
            if !self.save_file(host, path) {
                return Err(format!("Your changes in {} are not saved yet.", name_of(path)));
            }
        }
        rename(&self.folder, from, to)?;
        self.rename_open(host, &|path| renamed(path, from, to));
        // The files of it that lie in other projects' pages.
        for (path, shown_in) in elsewhere {
            let Some(now) = renamed(&path, from, to) else { continue };
            let (guest, guest_now): (String, String) = (guest_path(&self.folder, &path), guest_path(&self.folder, &now));
            let look: PaneLook = self.look_of(host, &now);
            self.note_guest_shown_in(&now, &shown_in);
            self.shown_elsewhere.retain(|(shown, _)| *shown != path);
            ProjectPage::with_project_page(host, &shown_in, |page, host| {
                page.guests.insert(guest_now.clone(), look);
                page.rename_open(host, &|path| (path == guest).then(|| guest_now.clone()));
            });
        }
        for path in ProjectPage::open_folders(host).iter().filter_map(|path| renamed(path, from, to)) {
            ProjectPage::open_row(host, &row_of(&path));
        }
        self.paths_changed(host, &[from, to]);
        self.show_in_files(host, to);
        Ok(())
    }

    /// Gives each open file here the path `renamed` has for it, `None` for
    /// one that keeps its own: its pane stays where it is, with a page of
    /// its new name at the place it showed.
    fn rename_open(&mut self, host: &mut Host<AppState>, renamed: &dyn Fn(&str) -> Option<String>) {
        let open: Vec<String> = self.open_files.iter().filter(|path| renamed(path).is_some()).cloned().collect();
        let layout = renamed_in_layout(&host.ui.save_layout(), renamed);
        for path in &open {
            let mut left: Option<PlaceLeft> = None;
            if let Some((_, content)) = ProjectPage::box_of(host, path) {
                host.with_child_page(content, |file: &mut FilePage, host| left = file.place_left(host));
            }
            if let (Some(left), Some(path)) = (left, renamed(path)) {
                self.places_due.push((path, left));
            }
            // Not `free_page`: the pane stays, and no project hears that it
            // closed.
            self.guests.remove(path);
            self.files_of_lines.retain(|of_lines| of_lines != path);
            if self.files_with_page.remove(path)
                && let Some((_, content)) = ProjectPage::box_of(host, path)
            {
                host.nav.close_child_page(content, path.as_str());
            }
        }
        for path in self.open_files.iter_mut().chain(&mut self.opened_last).chain(&mut self.temporary_files).chain(&mut self.files_without_preview).chain(&mut self.file_in_use).chain(self.jumps.paths_mut()) {
            if let Some(now) = renamed(path) {
                *path = now;
            }
        }
        self.show_open_files(host);
        host.ui.restore_layout(&layout);
    }

    /// Picks the row of the file or the folder at `path` in Files, opening what
    /// it lies in.
    fn show_in_files(&mut self, host: &mut Host<AppState>, path: &str) {
        for (end, _) in path.match_indices('/') {
            ProjectPage::open_row(host, &row_of(&path[..end]));
        }
        self.read_rows(host);
        self.pick_row(host, &row_of(path));
    }

    /// "Delete" in the menu of the row with the key `key`, or Delete on it:
    /// shows the question.
    pub(super) fn ask_to_delete(&mut self, host: &mut Host<AppState>, key: &ItemKey) {
        let (Some(RowKey::File(path)), Some(programs)) = (RowKey::of(key), host.app.programs.clone()) else { return };
        self.say(host, "");
        self.leave_naming(host);
        let place: PathBuf = self.folder.join(&path);
        let is_for_good: bool = !programs.has_bin(&place);
        let (name, is_folder): (&str, bool) = (name_of(&path), place.is_dir());
        let bin: &str = turbodot::recycle_bin::NAME;
        let what: String = if is_folder { format!("the folder \u{201C}{name}\u{201D} and everything in it") } else { format!("\u{201C}{name}\u{201D}") };
        let words: String = if is_for_good { format!("Permanently delete {what}? This drive doesn't use the {bin}, so you can't get it back.") } else { format!("Delete {what}? You can get it back from the {bin}.") };
        // The tree's page puts it beside the row, and gives "Delete" the
        // keyboard: Enter deletes.
        let row: ItemKey = ItemKey::from(&row_of(&path));
        ProjectPage::in_tree(host, |tree, host| tree.show_question(host, &words, row));
        self.delete_question = Some(DeleteQuestion { path, is_for_good });
    }

    /// Takes the question away once the person presses elsewhere.
    pub(super) fn follow_question(&mut self, host: &mut Host<AppState>) {
        if self.delete_question.is_some() && ProjectPage::in_tree(host, |tree, host| tree.has_question_lost_keyboard(host)) == Some(true) {
            self.close_question(host);
        }
    }

    /// Hides it. Returns its path and whether the delete is for good.
    fn close_question(&mut self, host: &mut Host<AppState>) -> Option<(String, bool)> {
        let question: DeleteQuestion = self.delete_question.take()?;
        ProjectPage::in_tree(host, |tree, host| tree.hide_question(host));
        Some((question.path, question.is_for_good))
    }

    /// "Cancel" under the question, or Esc: its row has the keyboard again.
    /// Returns false when none shows.
    pub(super) fn drop_question(&mut self, host: &mut Host<AppState>) -> bool {
        let dropped: Option<(String, bool)> = self.close_question(host);
        if let Some((path, _)) = &dropped {
            ProjectPage::focus_row(host, Some(&row_of(path)));
        }
        dropped.is_some()
    }

    /// "Delete" under the question: closes the open files in it, and deletes it
    /// on a thread, as a large folder takes seconds.
    pub(super) fn delete_asked(&mut self, host: &mut Host<AppState>) {
        let Some((path, is_for_good)) = self.close_question(host) else { return };
        let Some(programs) = host.app.programs.clone() else { return };
        for open in self.open_files.iter().filter(|open| is_in(open, &path)).cloned().collect::<Vec<_>>() {
            // So the bin has the last of it.
            self.save_file(host, &open);
            self.close_pane(host, &open);
        }
        // What is a guest of it in another project's page closes there.
        for (shown, shown_in) in self.shown_elsewhere.iter().filter(|(shown, _)| is_in(shown, &path)).cloned().collect::<Vec<_>>() {
            self.save_file(host, &shown);
            self.close_guest(host, &shown, &shown_in);
        }
        let (to_page, answer) = mpsc::channel();
        let (place, waker): (PathBuf, _) = (self.folder.join(&path), host.waker());
        // An error: the OS has no thread to give, and the answer never comes.
        let _ = std::thread::Builder::new().name("storvald-delete".to_string()).spawn(move || {
            // An error: the page is gone.
            let _ = to_page.send(if is_for_good { programs.delete_for_good(&place) } else { programs.put_in_bin(&place) });
            waker.wake();
        });
        self.deleting.push(Deleting { path, answer });
    }

    /// Takes the deletes that ended.
    pub(super) fn follow_deletes(&mut self, host: &mut Host<AppState>) {
        let mut ended: Vec<(String, Result<(), String>)> = Vec::new();
        self.deleting.retain(|deleting| {
            let answer: Result<(), String> = match deleting.answer.try_recv() {
                Err(TryRecvError::Empty) => return true,
                Err(TryRecvError::Disconnected) => Err(cannot(format!("delete `{}`", name_of(&deleting.path)), "Try again.")),
                Ok(answer) => answer,
            };
            ended.push((deleting.path.clone(), answer));
            false
        });
        for (path, answer) in ended {
            self.paths_changed(host, &[&path]);
            if let Err(why) = answer {
                self.say(host, &why);
            }
        }
    }

    /// "Show in Explorer" in the menu of the row with the key `key`, on a thread:
    /// a file manager that has to start first may keep who asks waiting.
    pub(super) fn show_in_folder(&mut self, host: &mut Host<AppState>, key: &ItemKey) {
        let (Some(key), Some(programs)) = (RowKey::of(key), host.app.programs.clone()) else { return };
        let Some(path) = key.path() else { return };
        self.say(host, "");
        let (to_page, answer) = mpsc::channel();
        let (place, waker): (PathBuf, _) = (PathBuf::from(on_disk(&self.folder, path)), host.waker());
        // An error: the OS has no thread to give, and the answer never comes.
        let _ = std::thread::Builder::new().name("storvald-show-in-folder".to_string()).spawn(move || {
            // An error: the page is gone.
            let _ = to_page.send(programs.show_in_folder(&place));
            waker.wake();
        });
        self.showing_in_folder = Some(answer);
    }

    /// Says why the file manager did not show what was asked for last.
    pub(super) fn follow_show_in_folder(&mut self, host: &mut Host<AppState>) {
        let Some(answer) = &self.showing_in_folder else { return };
        let ended: Result<Result<(), String>, TryRecvError> = answer.try_recv();
        if ended != Err(TryRecvError::Empty) {
            self.showing_in_folder = None;
        }
        if let Ok(Err(why)) = ended {
            self.say(host, &why);
        }
    }

    /// "Copy path" in the menu of the row with the key `key`: the whole path,
    /// as the PC writes it.
    pub(super) fn copy_path(&mut self, host: &mut Host<AppState>, key: &ItemKey) {
        if let Some(path) = RowKey::of(key).as_ref().and_then(RowKey::path) {
            host.platform.copy_text(&on_disk(&self.folder, path));
        }
    }
}
