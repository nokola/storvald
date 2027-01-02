//! The box over the tree that finds words in all files of the project, and the
//! lines it finds, which take the tree's place while there are words in it.
//!
//! The way there is Ctrl+F, pressed again (`find_key`): once in the field of a
//! find bar, or where nothing finds, such as a terminal, after a hint says so.
//! What looks through the files is `find_in_files`.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use turbodot::gogo::{Key, Mods, RowAtTop};
use turbodot::prelude::*;

use super::ProjectPage;
use crate::chat_page::ChatPage;
use crate::file_icons::icon_of;
use crate::file_page::{FilePage, PlaceToShow};
use crate::find_in_files::{FilesToSearch, Found, FoundFile, FoundLine, LINES_AT_MOST, Search, Words};
use crate::pane_kind::{PaneKind, TREE_PATH, is_tree, project_and_path};
use crate::project_files::folder_of;
use crate::project_tree_page::ProjectTreePage;
use crate::ui::project_page::{NAMES, Pane};
use crate::ui::project_tree_page::NAMES as TREE;
use crate::AppState;

/// How long the hint shows that Ctrl+F, pressed again, finds in all files.
const HINT_SHOWS_SEC: f32 = 4.0;

/// What the page knows of the box and of what it finds.
#[derive(Default)]
pub(super) struct FindAll {
    /// The words in the box. `None`: none, and the tree shows.
    words: Option<Words>,
    /// They are to be looked for: they are others, or a file changed.
    is_due: bool,
    search: Option<Search>,
    /// What the rows show.
    found: Found,
    /// The rows show what came for `words`, and not for the ones before.
    is_of_words: bool,
    /// The files that have a row, by the keys of these.
    files_shown: Vec<ItemKey>,
    /// Every file of the project, in order, until one comes or goes.
    paths: Option<Arc<Vec<String>>>,
    came_from: Option<CameFrom>,
    hint: Option<Hint>,
}

/// Where the person was as a key led them to the box: Esc leads back.
struct CameFrom {
    pane: String,
    was_tree_hidden: bool,
}

/// The hint over a pane with nothing to find in.
struct Hint {
    pane: String,
    left_sec: f32,
}

/// What a row of the lines found is: a file, or a line of one.
#[derive(Clone, Debug, PartialEq, Eq)]
struct FoundKey {
    path: String,
    line: Option<u32>,
}

impl FoundKey {
    /// The key as the rows have it: `12:src/main.rs`, and `:src/main.rs` for the
    /// file's own row.
    fn item_key(path: &str, line: Option<u32>) -> String {
        line.map_or_else(|| format!(":{path}"), |line| format!("{line}:{path}"))
    }

    fn of(key: &ItemKey) -> Option<FoundKey> {
        let ItemKey::Str(key) = key else { return None };
        let (line, path): (&str, &str) = key.split_once(':')?;
        Some(FoundKey { path: path.to_string(), line: line.parse().ok() })
    }
}

/// What the line over the rows says of `found`.
fn in_words(found: &Found) -> String {
    let count = |count: usize, one: &str| format!("{count} {one}{}", if count == 1 { "" } else { "s" });
    match found.line_count() {
        0 if found.is_done => "No results".to_string(),
        0 => "Searching…".to_string(),
        _ if found.is_cut => format!("Only the first {LINES_AT_MOST} lines show"),
        lines => format!("{} in {}", count(lines, "line"), count(found.files.len(), "file")),
    }
}

/// The rows of `found`: each file, and its lines under it.
fn items_of(found: &Found) -> Vec<Item> {
    let item = |key: String, line: Option<&FoundLine>, file: &FoundFile| -> Item {
        let text = |text: &str| ItemValue::Str(text.to_string());
        let of_file = |words: &str| text(if line.is_none() { words } else { "" });
        let of_line = |part: fn(&FoundLine) -> &str| text(line.map_or("", part));
        let name: &str = file.path.rsplit('/').next().unwrap_or(&file.path);
        Item::Record(vec![
            ("key".to_string(), ItemValue::Str(key)),
            ("type".to_string(), text(if line.is_none() { "found_file" } else { "found_line" })),
            ("level".to_string(), ItemValue::Int(i64::from(line.is_some()))),
            ("is_leaf".to_string(), ItemValue::Bool(line.is_some())),
            ("title".to_string(), of_file(name)),
            ("icon".to_string(), ItemValue::Picture(icon_of(name, true, None))),
            ("folder".to_string(), of_file(folder_of(&file.path))),
            ("count".to_string(), of_file(&file.lines.len().to_string())),
            ("number".to_string(), ItemValue::Str(line.map_or_else(String::new, |line| line.number.to_string()))),
            ("before".to_string(), of_line(|line| &line.before)),
            ("words".to_string(), of_line(|line| &line.words)),
            ("after".to_string(), of_line(|line| &line.after)),
        ])
    };
    let mut items: Vec<Item> = Vec::with_capacity(found.files.len() + found.line_count());
    for file in &found.files {
        items.push(item(FoundKey::item_key(&file.path, None), None, file));
        items.extend(file.lines.iter().map(|line| item(FoundKey::item_key(&file.path, Some(line.number)), Some(line), file)));
    }
    items
}

impl ProjectPage {
    /// Ctrl+F that no page with the keyboard took: finds in the pane in use, by
    /// the find bar of its chat or its file. One with nothing to find in shows a
    /// hint, and the next Ctrl+F goes to the box over the tree. With the tree in
    /// use, or no pane open, the first one does.
    ///
    /// Needed from a row of the tree: a file pressed there shows beside it, and the
    /// row keeps the keyboard.
    pub(crate) fn find_in_pane(&mut self, host: &mut Host<AppState>) {
        let Some(pane) = ProjectPage::pane_in_use(host) else { return self.find_in_all_files(host, "") };
        let (of, own): (&Path, &str) = project_and_path(&pane, &self.folder);
        let kind: PaneKind = PaneKind::of(own);
        if kind == PaneKind::Tree {
            // Another project's: it finds in the files of that one.
            ProjectPage::with_project_page(host, of, |page, host| page.find_in_all_files(host, ""));
            return;
        }
        if ProjectPage::hand_ctrl_f_to(host, &pane, kind) {
            return;
        }
        if self.find.hint.as_ref().is_some_and(|hint| hint.pane == pane) {
            return self.find_in_all_files(host, "");
        }
        self.hide_find_hint(host);
        ProjectPage::show_find_hint(host, &pane, true);
        self.find.hint = Some(Hint { pane, left_sec: HINT_SHOWS_SEC });
    }

    /// Hands Ctrl+F to the page of the chat or the file in `pane`. Returns whether
    /// it took the key.
    fn hand_ctrl_f_to(host: &mut Host<AppState>, pane: &str, kind: PaneKind) -> bool {
        let Some((_, content)) = ProjectPage::box_of(host, pane) else { return false };
        let mut is_taken: bool = false;
        match kind {
            PaneKind::Chat(_) => _ = host.with_child_page(content, |chat: &mut ChatPage, host| is_taken = chat.shortcut(host, Key::Char('f'), Mods::CTRL)),
            PaneKind::File => _ = host.with_child_page(content, |file: &mut FilePage, host| is_taken = file.shortcut(host, Key::Char('f'), Mods::CTRL)),
            _ => {}
        }
        is_taken
    }

    fn show_find_hint(host: &mut Host<AppState>, pane: &str, shows: bool) {
        if let Some((pane, _)) = ProjectPage::box_of(host, pane) {
            host.ui.set_visible(NAMES.open_files.at(pane).find_hint, shows);
        }
    }

    fn hide_find_hint(&mut self, host: &mut Host<AppState>) {
        if let Some(hint) = self.find.hint.take() {
            ProjectPage::show_find_hint(host, &hint.pane, false);
        }
    }

    /// Takes the hint away once its time is over.
    pub(super) fn follow_find_hint(&mut self, host: &mut Host<AppState>, dt_sec: f32) {
        if let Some(hint) = &mut self.find.hint {
            hint.left_sec -= dt_sec;
            if hint.left_sec <= 0.0 {
                self.hide_find_hint(host);
            }
        }
    }

    pub(super) fn is_find_hint_shown(&self) -> bool {
        self.find.hint.is_some()
    }

    /// Puts the keyboard into the box over the tree, with `words` in it; with
    /// none, the words of the last search stay, selected, so a letter typed takes
    /// their place. A tree that is hidden shows, and one that is a guest in
    /// another project's page shows there.
    pub(crate) fn find_in_all_files(&mut self, host: &mut Host<AppState>, words: &str) {
        self.hide_find_hint(host);
        let was_tree_hidden: bool = self.tree_button.is_tree_hidden;
        if let Some(pane) = ProjectPage::pane_in_use(host).filter(|pane| !is_tree(pane)) {
            self.find.came_from = Some(CameFrom { pane, was_tree_hidden });
        }
        let is_elsewhere: bool = self.shown_in(TREE_PATH).is_some();
        if was_tree_hidden || is_elsewhere {
            self.press_tree_button(host, true);
        }
        if !is_elsewhere {
            host.ui.pick_tab(NAMES.panes, &Pane::SidePane);
            host.nav.bring_pane_window_to_front(NAMES.side_pane);
        }
        ProjectPage::in_tree(host, |tree, host| tree.start_finding(host, words));
        self.take_words_to_find(host);
    }

    /// The box has other words, or none: none shows the tree again.
    pub(super) fn take_words_to_find(&mut self, host: &mut Host<AppState>) {
        let typed: String = ProjectPage::in_tree(host, |_, host| ProjectTreePage::show_words_to_find(host)).unwrap_or_default();
        let words: Option<Words> = Words::of(&typed);
        if words == self.find.words {
            return;
        }
        let find: &mut FindAll = &mut self.find;
        (find.is_due, find.is_of_words, find.search) = (words.is_some(), false, None);
        find.words = words;
        if find.words.is_none() {
            find.found = Found::default();
            ProjectPage::in_tree(host, |_, host| ProjectTreePage::show_found(host, false));
        } else if self.todo_files.is_none() {
            // The project is looked through still: "Searching…".
            find.found = Found::default();
            self.show_found(host);
        }
    }

    /// Takes what the search found since the last frame, and starts the one that
    /// is due: one for other words at once, one for a file that changed when the
    /// one before is done.
    pub(super) fn follow_find(&mut self, host: &mut Host<AppState>) {
        if let Some(found) = self.find.search.as_ref().and_then(Search::take) {
            if found.is_done {
                self.find.search = None;
            }
            self.find.found = found;
            self.show_found(host);
        }
        if !self.find.is_due || self.find.search.is_some() {
            return;
        }
        let (Some(words), Some(known)) = (self.find.words.clone(), &self.todo_files) else { return };
        self.find.is_due = false;
        let paths: &Arc<Vec<String>> = self.find.paths.get_or_insert_with(|| {
            let mut paths: Vec<String> = known.every_file.iter().cloned().collect();
            // A folder's own files, then those of the folders in it, each by
            // name with no notice of capitals.
            paths.sort_by_cached_key(|path| (folder_of(path).to_lowercase(), path.to_lowercase()));
            Arc::new(paths)
        });
        let paths: Arc<Vec<String>> = paths.clone();
        let files = FilesToSearch { folder: self.folder.clone(), paths, typed: self.typed_texts(host) };
        self.find.search = Some(Search::start(files, words, host.waker()));
    }

    /// The texts of this project's files that were typed in and are not saved,
    /// by their paths.
    fn typed_texts(&self, host: &mut Host<AppState>) -> HashMap<String, String> {
        let folder: PathBuf = self.folder.clone();
        let mut texts: HashMap<String, String> = HashMap::new();
        if host.app.unsaved_files.iter().any(|file| file.project == folder) {
            host.with_every_page(|file: &mut FilePage, host| {
                if let Some((file, text)) = file.typed_text(host).filter(|(file, _)| file.project == folder) {
                    texts.insert(file.path, text);
                }
            });
        }
        texts
    }

    /// Whether the lines found have to be looked for again after the file at
    /// `path` changed, came or went. `is_new_or_gone`: it came or went.
    pub(super) fn note_changed_for_find(&mut self, is_new_or_gone: bool) {
        if is_new_or_gone {
            self.find.paths = None;
        }
        self.find.is_due = self.find.words.is_some();
    }

    /// Hands the lines found to the tree's page, each file open but those the
    /// person folded since the words are these. The view stays where it is when a
    /// file changed, and starts at the top for other words.
    fn show_found(&mut self, host: &mut Host<AppState>) {
        let find: &mut FindAll = &mut self.find;
        let is_first: bool = !std::mem::replace(&mut find.is_of_words, true);
        let items: Vec<Item> = items_of(&find.found);
        let words: String = in_words(&find.found);
        let files: Vec<ItemKey> = find.found.files.iter().map(|file| ItemKey::Str(FoundKey::item_key(&file.path, None))).collect();
        let shown_before: Vec<ItemKey> = std::mem::replace(&mut find.files_shown, files.clone());
        ProjectPage::in_tree(host, |_, host| {
            let at: Option<RowAtTop> = host.ui.row_at_top(TREE.found).filter(|_| !is_first);
            let folded: HashSet<ItemKey> = shown_before.into_iter().filter(|file| !is_first && !host.ui.is_opened(TREE.found, file)).collect();
            let open: Vec<ItemKey> = files.into_iter().filter(|file| !folded.contains(file)).collect();
            host.ui.set_opened_keys(TREE.found, &open);
            host.ui.set_items(TREE.found_rows, &items).expect("each line found has a key of its own");
            match at {
                Some(at) => _ = host.ui.set_row_at_top(TREE.found, &at),
                None => host.ui.set_scroll(TREE.found, PointEpx::default()),
            }
            host.ui.set_text(TREE.found_count, &words);
            ProjectTreePage::show_found(host, true);
        });
    }

    /// The person pressed the row `key` of the lines found: the file opens with
    /// the words selected, in the tab for a look. `goes_there`: it takes the
    /// keyboard too. A file's own row has folded or unfolded its lines already.
    pub(super) fn open_found(&mut self, host: &mut Host<AppState>, key: &ItemKey, goes_there: bool) {
        let Some(FoundKey { path, line: Some(number) }) = FoundKey::of(key) else { return };
        let Some(line) = self.find.found.files.iter().find(|file| file.path == path).and_then(|file| file.lines.iter().find(|line| line.number == number)) else { return };
        let place = PlaceToShow::Words { line: number, at: line.at.clone() };
        if goes_there { self.go_to(host, path, Some(place)) } else { self.open_at(host, path, place) }
    }

    /// Enter in the box: goes to the line that Up and Down picked, to the first
    /// one of a file that they picked, and with none picked to the first of all.
    pub(super) fn go_to_picked_found(&mut self, host: &mut Host<AppState>) {
        let picked: Option<FoundKey> = ProjectPage::in_tree(host, |_, host| host.ui.selected_keys(TREE.found).first().and_then(FoundKey::of)).flatten();
        let file: Option<&FoundFile> = match &picked {
            Some(picked) => self.find.found.files.iter().find(|file| file.path == picked.path),
            None => self.find.found.files.first(),
        };
        let Some(file) = file else { return };
        let number: u32 = picked.and_then(|picked| picked.line).unwrap_or(file.lines[0].number);
        let key = ItemKey::Str(FoundKey::item_key(&file.path, Some(number)));
        self.open_found(host, &key, true);
    }

    /// The second click of two on a row: the file keeps its tab.
    pub(super) fn keep_found(&mut self, host: &mut Host<AppState>, key: &ItemKey) {
        if let Some(FoundKey { path, line: Some(_) }) = FoundKey::of(key) {
            self.keep_file(host, &path);
        }
    }

    /// The person put a pane in use themselves: Esc in the box leads nowhere
    /// else any more.
    pub(super) fn forget_where_find_began(&mut self) {
        self.find.came_from = None;
    }

    /// Esc in the empty box: back to the pane the keys led here from, and the
    /// tree is hidden again when it was. Else the tree's picked row has the
    /// keyboard.
    pub(super) fn leave_find(&mut self, host: &mut Host<AppState>) {
        match self.find.came_from.take().filter(|from| self.open_files.contains(&from.pane)) {
            Some(CameFrom { pane, was_tree_hidden }) => {
                if was_tree_hidden {
                    self.press_tree_button(host, false);
                }
                host.ui.pick_tab(NAMES.panes, &Pane::File(ItemKey::from(pane.as_str())));
                self.give_keyboard(host, &pane);
            }
            None => {
                ProjectPage::in_tree(host, |_, host| {
                    let picked: Option<ItemKey> = host.ui.selected_keys(TREE.lists).into_iter().next();
                    if let Some(row) = picked.and_then(|picked| host.ui.row_for_key(TREE.lists, &picked)) {
                        host.focus(row);
                    }
                });
            }
        }
    }

    /// Enter in the box over the tree. Its other keys pick a row by themselves.
    pub(super) fn find_key(&mut self, host: &mut Host<AppState>, kind: EventKind) {
        if matches!(kind, EventKind::Key { key: Key::Enter, .. }) {
            self.go_to_picked_found(host);
        }
    }

    /// Each file with lines that have the words in the box, and the numbers of
    /// these lines.
    pub fn lines_found(&self) -> Vec<(String, Vec<u32>)> {
        self.find.found.files.iter().map(|file| (file.path.clone(), file.lines.iter().map(|line| line.number).collect())).collect()
    }

    /// Whether a search runs, or waits to.
    pub fn is_finding_in_files(&self) -> bool {
        self.find.is_due || self.find.search.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_says_its_file_and_line() {
        for (path, line) in [("src/main.rs", Some(12)), ("src/main.rs", None), ("odd:12", Some(3)), ("12:odd", None)] {
            let key = ItemKey::Str(FoundKey::item_key(path, line));
            assert_eq!(FoundKey::of(&key), Some(FoundKey { path: path.to_string(), line }));
        }
    }

    #[test]
    fn the_line_over_the_rows_counts() {
        let line = |number: u32| FoundLine { number, at: 0..1, before: String::new(), words: "a".to_string(), after: String::new() };
        let of = |files: &[u32], is_cut: bool, is_done: bool| in_words(&Found { files: files.iter().map(|count| FoundFile { path: "a".to_string(), lines: (1..=*count).map(line).collect() }).collect(), is_cut, is_done });
        assert_eq!([of(&[], false, false), of(&[], false, true), of(&[1], false, true), of(&[2, 5], false, false), of(&[9], true, true)], ["Searching…", "No results", "1 line in 1 file", "7 lines in 2 files", "Only the first 2000 lines show"]);
    }
}
