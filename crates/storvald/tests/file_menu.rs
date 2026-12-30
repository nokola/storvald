//! The menus of the side pane's rows, in a project of one test's own with no
//! window: what each kind of row offers, files and folders made and renamed in
//! the row itself, and deleted after a question (docs/todo-richtext.md,
//! RT8.11).

use crate::place;

use std::path::Path;
use std::sync::atomic::Ordering;

use place::*;
use storvald::file_page::FilePage;
use storvald::show_in_folder;
use storvald::side_rows::{List, RowKey};
use storvald::ui::file_page;
use storvald::{AppState, WINDOW_SIZE_EPX};
use turbodot::gogo::{Buttons, Key, Kind, Mods, NO_NODE, NodeId, PointEpx, RectEpx};
use turbodot::prelude::{Epx, ItemKey, PageUi};
use turbodot::{PlatformAsk, Program};

const FILE: file_page::Names = file_page::NAMES;

/// A project with `files` in it, open in Storvald. A name that ends with `/`
/// is a folder.
struct Open {
    place: Place,
    program: Program<AppState>,
    clock: f64,
}

impl Open {
    fn with(name: &str, files: &[(&str, &str)]) -> Open {
        let place: Place = Place::new(name, &[]);
        for (path, text) in files {
            let at = place.folder.join(path);
            if path.ends_with('/') {
                std::fs::create_dir_all(at).expect("the folder can be made");
            } else {
                std::fs::create_dir_all(at.parent().expect("it lies in a folder")).expect("the folder can be made");
                std::fs::write(at, text).expect("the file can be written");
            }
        }
        let program: Program<AppState> = place.start();
        Open { place, program, clock: 10_000.0 }
    }

    fn frame(&mut self) {
        frame(&mut self.program);
    }

    /// The tree's page: the rows, their menu, the field for a name and the
    /// question before a delete are its own.
    fn ui(&self) -> &PageUi {
        tree_ui(&self.program)
    }

    fn row(&self, key: &RowKey) -> Option<NodeId> {
        self.ui().row_for_key(TREE.lists, &ItemKey::from(key))
    }

    fn rect(&self, node: NodeId) -> RectEpx {
        self.ui().layout().expect("laid out").rect(node)
    }

    /// The middle of the row with the key `key`.
    #[track_caller]
    fn middle_of(&self, key: &RowKey) -> PointEpx {
        self.rect(self.row(key).unwrap_or_else(|| panic!("no row for {key:?}"))).center()
    }

    fn click(&mut self, button: Buttons, at: PointEpx) {
        self.clock += 1.0;
        self.program.mouse_button(button, true, at, self.clock, Mods::NONE);
        self.program.mouse_button(button, false, at, self.clock + 0.05, Mods::NONE);
        self.frame();
        self.frame();
    }

    #[track_caller]
    fn press_row(&mut self, path: &str) {
        let at: PointEpx = self.middle_of(&file(path));
        self.click(Buttons::PRIMARY, at);
    }

    #[track_caller]
    fn right_click(&mut self, key: &RowKey) {
        let at: PointEpx = self.middle_of(key);
        self.click(Buttons::SECONDARY, at);
    }

    /// The lines of the open menu, top to bottom, with their boxes.
    fn menu(&self) -> Vec<(String, RectEpx)> {
        let ui: &PageUi = self.ui();
        if !ui.runtime.is_menu_open() {
            return Vec::new();
        }
        let look = ui.runtime.resolved();
        let is_drawn = |node: NodeId| {
            let mut at: NodeId = node;
            while at != NO_NODE {
                if look.gone(&ui.page, at) {
                    return false;
                }
                at = ui.page.declared_parent(at);
            }
            true
        };
        let mut items: Vec<(String, RectEpx)> = ui.page.node_ids().filter(|node| ui.page.nodes[node.index()].kind == Kind::MenuItem && is_drawn(*node)).map(|node| (ui.text_of(node).unwrap_or_default().to_string(), self.rect(node))).collect();
        items.sort_by(|a, b| a.1.y.0.total_cmp(&b.1.y.0));
        items
    }

    fn menu_words(&self) -> Vec<String> {
        self.menu().into_iter().map(|(words, _)| words).collect()
    }

    /// Picks `words` in the menu of the row with the key `key`.
    #[track_caller]
    fn pick(&mut self, key: &RowKey, words: &str) {
        self.right_click(key);
        let item: RectEpx = self.menu().into_iter().find(|(of, _)| of == words).unwrap_or_else(|| panic!("no `{words}` in {:?}", self.menu_words())).1;
        self.click(Buttons::PRIMARY, item.center());
    }

    fn key(&mut self, key: Key) {
        self.program.key(key, Mods::NONE);
        self.frame();
        self.frame();
    }

    fn type_words(&mut self, words: &str) {
        for letter in words.chars() {
            self.key(Key::Char(letter));
        }
    }

    /// Esc, as the window hands it on.
    fn escape(&mut self) {
        self.program.back();
        self.frame();
        self.frame();
    }

    /// The field a name is typed in, when it has the keyboard, and its words.
    fn field(&self) -> Option<(NodeId, String)> {
        let ui: &PageUi = self.ui();
        let rows: Vec<NodeId> = ui.rows(TREE.rows);
        let node: NodeId = ui.input.focused().filter(|node| ui.page.nodes[node.index()].kind == Kind::Input && rows.iter().any(|row| ui.page.is_under(*node, *row)))?;
        Some((node, ui.text_of(node).unwrap_or_default().to_string()))
    }

    fn field_says(&self) -> Option<String> {
        self.field().map(|(_, words)| words)
    }

    /// What stands under the field, while something does.
    fn trouble(&self) -> Option<String> {
        let ui: &PageUi = self.ui();
        let (field, _) = self.field()?;
        let room: NodeId = ui.page.declared_parent(field);
        let label: NodeId = ui.page.descendants(room).find(|node| ui.page.nodes[node.index()].kind == Kind::Label)?;
        let popup: NodeId = ui.page.declared_parent(label);
        (!ui.runtime.resolved().gone(&ui.page, popup)).then(|| ui.text_of(label).unwrap_or_default().to_string())
    }

    fn is_there(&self, path: &str) -> bool {
        self.place.folder.join(path).exists()
    }

    fn has_row(&self, path: &str) -> bool {
        page(&self.program).side_rows().iter().any(|row| row.key == file(path))
    }

    fn open_files(&self) -> Vec<String> {
        page(&self.program).open_files().to_vec()
    }

    /// The text of the open file at `path`, as it is typed in.
    #[track_caller]
    fn text_of(&mut self, path: &str) -> String {
        let mut text: Option<String> = None;
        self.in_file(path, |_, host| text = host.ui.source_of(FILE.code).map(str::to_string));
        text.unwrap_or_default()
    }

    #[track_caller]
    fn in_file(&mut self, path: &str, call: impl FnOnce(&mut FilePage, &mut turbodot::prelude::Host<'_, AppState>)) {
        let pane: NodeId = content(&self.program).row_for_key(PROJECT.panes, &ItemKey::from(path)).unwrap_or_else(|| panic!("no pane for `{path}`"));
        let mut is_called: bool = false;
        self.program.with_child_page(shown_box(&self.program), |_: &mut storvald::project_page::ProjectPage, host| {
            host.with_child_page(PROJECT.open_files.at(pane).content, |file: &mut FilePage, host| {
                call(file, host);
                is_called = true;
            });
        });
        assert!(is_called, "no page for `{path}`");
    }

    /// Presses the middle of the text of the open file at `path`.
    #[track_caller]
    fn press_text(&mut self, path: &str) {
        let mut at: Option<PointEpx> = None;
        self.in_file(path, |_, host| at = Some(host.ui.layout().expect("laid out").rect(FILE.code).center()));
        self.click(Buttons::PRIMARY, at.expect("its text"));
    }

    /// Frames until the open file at `path` was read.
    #[track_caller]
    fn read(&mut self, path: &str) {
        for _ in 0..2000 {
            let mut is_reading: bool = false;
            self.in_file(path, |file, _| is_reading = file.is_reading());
            if !is_reading {
                self.frame();
                return self.frame();
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
            self.frame();
        }
        panic!("`{path}` is read");
    }

    /// The words of the question before a delete, while it shows.
    fn question(&self) -> Option<String> {
        is_shown_in_tree(&self.program, TREE.delete_question).then(|| self.ui().text_of(TREE.delete_what).unwrap_or_default().to_string())
    }

    fn notice(&self) -> String {
        self.ui().text_of(TREE.notice).unwrap_or_default().to_string()
    }

    /// Frames until a delete has ended.
    #[track_caller]
    fn until(&mut self, is_it: impl Fn(&Open) -> bool) {
        for _ in 0..2000 {
            if is_it(self) {
                return;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
            self.frame();
        }
        panic!("it comes");
    }
}

fn file(path: &str) -> RowKey {
    RowKey::File(path.to_string())
}

const FILES_ROW: RowKey = RowKey::List(List::Files);

/// What one item has in its tracker: a bar, and a row of another kind.
const TRACKER: &str = "- <span style='color:red'>TODO</span> one\n";

#[test]
fn each_row_offers_what_can_be_done_with_it() {
    let mut open = Open::with("menu_rows", &[("a.md", "words"), ("docs/plan.md", "words"), ("todo-a.md", TRACKER)]);
    for path in ["a.md", "docs", "todo-a.md"] {
        open.right_click(&file(path));
        assert_eq!(open.menu_words(), [show_in_folder::words().as_str(), "Copy path", "New file", "New folder", "Rename", "Delete"], "{path}");
    }
    open.right_click(&FILES_ROW);
    assert_eq!(open.menu_words(), ["New file", "New folder"], "in the project's own folder");
    for key in [RowKey::List(List::WorkingOn), RowKey::NewSession, RowKey::List(List::Todos)] {
        open.right_click(&key);
        assert_eq!(open.menu_words(), [""; 0], "{key:?}");
        assert!(!open.ui().runtime.is_menu_open());
    }
    let todos: PointEpx = open.middle_of(&RowKey::List(List::Todos));
    open.click(Buttons::PRIMARY, todos);
    open.right_click(&RowKey::Todo("todo-a.md".to_string()));
    assert_eq!(open.menu_words(), [show_in_folder::words().as_str(), "Copy path"], "its row in Todos");
    assert!(open.open_files().is_empty(), "a right click opens no file");
}

/// Red when "New file" in a closed folder does not open it, when the new file
/// cannot be typed in at once, or when its row is picked elsewhere.
#[test]
fn a_new_file_is_named_in_its_folder() {
    let mut open = Open::with("menu_new", &[("a.md", "words"), ("docs/b.md", "words")]);
    open.pick(&file("docs"), "New file");
    assert_eq!(open.field_says().as_deref(), Some(""), "the field has the keyboard");
    let (field, _) = open.field().expect("the field");
    let (folder, beside) = (open.rect(open.row(&file("docs")).unwrap()), open.rect(open.row(&file("docs/b.md")).unwrap()));
    assert!(open.rect(field).y >= folder.bottom() && open.rect(field).bottom() <= beside.y, "right under its folder, over what is in it");
    open.type_words("new.txt");
    assert!(!open.is_there("docs/new.txt"), "not before Enter");
    open.key(Key::Enter);
    assert!(open.is_there("docs/new.txt"));
    assert_eq!(open.field_says(), None);
    assert_eq!(open.open_files(), ["docs/new.txt"]);
    assert!(page(&open.program).temporary_files().is_empty(), "no other file takes its place");
    assert_eq!(open.ui().selected_keys(TREE.lists), [ItemKey::from(&file("docs/new.txt"))]);
    open.read("docs/new.txt");
    open.type_words("hi");
    assert_eq!(open.text_of("docs/new.txt"), "hi");

    // Beside a file, and in the project's own folder.
    open.pick(&file("docs/b.md"), "New file");
    open.type_words("c.txt");
    open.key(Key::Enter);
    assert!(open.is_there("docs/c.txt"));
    open.pick(&FILES_ROW, "New file");
    open.type_words("d.txt");
    open.key(Key::Enter);
    assert!(open.is_there("d.txt"));

    open.pick(&file("docs"), "New folder");
    open.type_words("x/y");
    open.key(Key::Enter);
    assert!(open.place.folder.join("docs/x/y").is_dir());
    assert_eq!(open.ui().selected_keys(TREE.lists), [ItemKey::from(&file("docs/x/y"))]);
    // The keyboard is on it: the next key is about it.
    open.key(Key::F(2));
    assert_eq!(open.field_says().as_deref(), Some("y"));
}

/// Red when a file is written over, when a name that cannot be closes the
/// field, or when the words about it stay once it can be.
#[test]
fn a_name_that_cannot_be_says_why() {
    let mut open = Open::with("menu_why", &[("a.md", "words"), ("docs/b.md", "words")]);
    open.pick(&FILES_ROW, "New file");
    open.key(Key::Enter);
    assert_eq!(open.trouble().as_deref(), Some("Type a name."));
    open.type_words("a.m");
    assert_eq!(open.trouble(), None);
    open.type_words("d");
    assert_eq!(open.trouble().as_deref(), Some("a.md is there already."), "as it is typed");
    open.key(Key::Enter);
    assert_eq!(open.field_says().as_deref(), Some("a.md"), "the field stays");
    open.type_words("?");
    assert!(open.trouble().is_some_and(|why| why.contains('?')));
    // Another program makes a file meanwhile: the rows are read again, and the
    // letters and the keyboard stay.
    std::fs::write(open.place.folder.join("0.md"), "words").unwrap();
    open.program.files_changed(&[open.place.folder.join("0.md")]);
    open.frame();
    open.frame();
    assert!(open.has_row("0.md"));
    assert_eq!(open.field_says().as_deref(), Some("a.md?"));
    open.type_words("x");
    assert_eq!(open.field_says().as_deref(), Some("a.md?x"));
    open.escape();
    assert_eq!(open.field_says(), None);
    assert_eq!(std::fs::read(open.place.folder.join("a.md")).unwrap(), b"words");
    let mut made: Vec<String> = std::fs::read_dir(&open.place.folder).unwrap().flatten().map(|entry| entry.file_name().to_string_lossy().into_owned()).filter(|name| name.ends_with(".md") || name.contains('x')).collect();
    made.sort();
    assert_eq!(made, ["0.md", "a.md"], "nothing was made");
    assert!(open.program.with_child_page(shown_box(&open.program), |_: &mut storvald::project_page::ProjectPage, _| ()), "Esc closed the field, not the page");
}

/// A press beside the field takes the name, as VS Code does; one that cannot
/// be is dropped, and the side pane says why.
#[test]
fn a_press_beside_the_field_takes_the_name() {
    let mut open = Open::with("menu_beside", &[("a.md", "words"), ("a.txt", "words"), ("b.md", "words")]);
    open.pick(&FILES_ROW, "New file");
    open.type_words("c.md");
    open.press_row("b.md");
    assert!(open.is_there("c.md") && open.has_row("c.md"));
    assert_eq!(open.field_says(), None);
    open.pick(&FILES_ROW, "New file");
    open.type_words("a.md");
    open.press_row("b.md");
    assert_eq!(open.field_says(), None);
    assert_eq!(open.notice(), "a.md is there already.");
    open.pick(&FILES_ROW, "New file");
    open.press_row("b.md");
    assert_eq!((open.field_says(), open.notice()), (None, String::new()), "with no letter nothing was asked for");

    // What was pressed has the keyboard, not the renamed row.
    open.press_row("a.txt");
    open.read("a.txt");
    open.pick(&file("b.md"), "Rename");
    open.type_words("e");
    open.press_text("a.txt");
    assert!(open.is_there("e.md"), "{:?} {:?} {:?} {:?}", open.field_says(), open.trouble(), open.notice(), open.open_files());
    open.type_words("!");
    assert_eq!(open.text_of("a.txt"), "words!");
}

/// F2 on the picked row, the ending kept. The open file stays open, with what
/// was typed in it, where the person was.
#[test]
fn a_file_is_renamed_in_its_row() {
    let lines: String = (0..400).map(|at| format!("line {at}\n")).collect();
    let mut open = Open::with("menu_rename", &[("docs/a.txt", lines.as_str()), ("b.md", "words")]);
    open.press_row("docs");
    open.press_row("docs/a.txt");
    open.read("docs/a.txt");
    open.in_file("docs/a.txt", |_, host| {
        // Where "line 234" starts.
        let top = turbodot::gogo::SourceByte(1_996);
        host.ui.runtime.set_place_at_top(FILE.code, top);
    });
    open.frame();
    open.frame();
    let mut top_before = None;
    open.in_file("docs/a.txt", |_, host| top_before = host.ui.place_at_top(FILE.code));
    open.key(Key::F(2));
    assert_eq!(open.field_says().as_deref(), Some("a.txt"));
    assert_eq!(open.ui().input.selected_text(&open.ui().page, &open.ui().runtime).as_deref(), Some("a"));
    open.type_words("plan");
    open.key(Key::Enter);
    assert_eq!((open.is_there("docs/a.txt"), open.is_there("docs/plan.txt")), (false, true));
    assert!(open.has_row("docs/plan.txt") && !open.has_row("docs/a.txt"));
    assert_eq!(open.open_files(), ["docs/plan.txt"]);
    open.read("docs/plan.txt");
    let mut top = None;
    open.in_file("docs/plan.txt", |_, host| top = host.ui.place_at_top(FILE.code));
    assert!(top.is_some() && top == top_before, "{top:?} {top_before:?}");
    assert_eq!(open.ui().selected_keys(TREE.lists), [ItemKey::from(&file("docs/plan.txt"))]);

    // Its folder: what is open in it goes along, and it stays open.
    open.pick(&file("docs"), "Rename");
    assert_eq!(open.ui().input.selected_text(&open.ui().page, &open.ui().runtime).as_deref(), Some("docs"));
    open.type_words("Docs");
    assert_eq!(open.trouble(), None, "other capitals are no other file");
    open.type_words("2");
    open.key(Key::Enter);
    assert!(open.is_there("Docs2/plan.txt") && !open.is_there("docs"), "{:?} {:?} {:?}", open.trouble(), open.field_says(), open.notice());
    assert_eq!(open.open_files(), ["Docs2/plan.txt"]);
    assert!(open.has_row("Docs2/plan.txt"), "the folder is open");
    // Esc leaves the name as it was, and the row has the keyboard.
    open.key(Key::F(2));
    open.type_words("other");
    open.escape();
    assert!(open.is_there("Docs2") && open.has_row("Docs2"));
    open.key(Key::F(2));
    assert_eq!(open.field_says().as_deref(), Some("Docs2"));
}

/// What was typed and is not saved yet is in the renamed file.
#[test]
fn a_rename_takes_what_was_typed_along() {
    let mut open = Open::with("menu_typed", &[("a.txt", "words")]);
    open.press_row("a.txt");
    open.read("a.txt");
    open.press_text("a.txt");
    open.program.key(Key::Home, Mods { ctrl: true, ..Mods::NONE });
    open.type_words("my ");
    open.pick(&file("a.txt"), "Rename");
    open.type_words("b");
    open.key(Key::Enter);
    assert_eq!(std::fs::read_to_string(open.place.folder.join("b.txt")).unwrap(), "my words");
    open.read("b.txt");
    assert_eq!(open.text_of("b.txt"), "my words");
}

/// Red when a file goes with no question, when Enter does not answer it, or
/// when a deleted file stays open.
#[test]
fn a_delete_asks_first() {
    let mut open = Open::with("menu_delete", &[("a.md", "words"), ("docs/b.md", "words"), ("c.md", "words")]);
    open.press_row("a.md");
    open.key(Key::Delete);
    let words: String = open.question().expect("the question");
    assert!(words.starts_with("Delete \u{201C}a.md\u{201D}? You can get it back from the "), "{words}");
    let (question, row) = (tree_rect(&open.program, TREE.delete_question), open.rect(open.row(&file("a.md")).unwrap()));
    assert!(question.y >= row.bottom() && question.y.0 - row.bottom().0 < 8.0, "under its row: {question:?} {row:?}");
    open.escape();
    assert_eq!(open.question(), None);
    assert!(open.is_there("a.md") && open.open_files() == ["a.md"]);
    // The keyboard is on the row again.
    open.key(Key::Delete);
    open.key(Key::Enter);
    open.until(|open| !open.has_row("a.md"));
    assert!(!open.is_there("a.md") && open.open_files().is_empty());
    assert_eq!(*open.place.programs.deleted.lock().unwrap(), [("a.md".to_string(), false)]);

    // No bin: the person is told that it is gone for good.
    open.place.programs.has_no_bin.store(true, Ordering::Relaxed);
    open.pick(&file("docs"), "Delete");
    let words: String = open.question().expect("the question");
    assert!(words.starts_with("Permanently delete the folder \u{201C}docs\u{201D} and everything in it? This drive doesn't use the "), "{words}");
    // A press elsewhere is no yes.
    open.press_row("c.md");
    assert_eq!(open.question(), None);
    assert!(open.is_there("docs/b.md"));
    open.pick(&file("docs"), "Delete");
    let yes: PointEpx = tree_rect(&open.program, TREE.delete_yes).center();
    open.click(Buttons::PRIMARY, yes);
    open.until(|open| !open.has_row("docs"));
    assert_eq!(open.place.programs.deleted.lock().unwrap().last(), Some(&("docs".to_string(), true)));

    // What cannot be deleted stays, and the side pane says why.
    *open.place.programs.no_delete.lock().unwrap() = "Cannot delete `c.md`. Another program may have it open.".to_string();
    open.pick(&file("c.md"), "Delete");
    open.key(Key::Enter);
    open.until(|open| !open.notice().is_empty());
    assert!(open.notice().contains("Another program") && open.has_row("c.md"));
}

#[test]
fn copy_path_gives_the_whole_path() {
    let mut open = Open::with("menu_copy", &[("docs/a.md", "words")]);
    open.press_row("docs");
    open.pick(&file("docs/a.md"), "Copy path");
    let Some(PlatformAsk::CopyText { text }) = open.program.take_platform_ask() else { panic!("nothing was copied") };
    assert!(Path::new(&text).is_file() && Path::new(&text).is_absolute(), "{text}");
    assert_eq!(text.contains('/'), !cfg!(windows), "{text}");
}

/// "Show in Explorer", as this PC calls it: the file manager gets the whole path
/// of a file, and of a folder. One that is gone is said in the side pane.
///
/// Red when the line shows another file, or nothing happens and nobody says why.
#[test]
fn the_file_manager_shows_a_file() {
    let mut open = Open::with("menu_show", &[("docs/a b.md", "words"), ("c.md", "words")]);
    open.press_row("docs");
    let words: String = show_in_folder::words();
    assert!(words.starts_with("Show in "), "{words}");
    let programs = open.place.programs.clone();
    let shown = || programs.shown_in_folder.lock().unwrap().clone();
    for path in ["docs/a b.md", "docs"] {
        open.pick(&file(path), &words);
        open.until(|_| !shown().is_empty());
        let [place]: [std::path::PathBuf; 1] = std::mem::take(&mut *programs.shown_in_folder.lock().unwrap()).try_into().expect("one place");
        assert_eq!(place, open.place.folder.join(path));
    }
    assert_eq!(open.notice(), "");
    std::fs::remove_file(open.place.folder.join("c.md")).expect("deleted by another program");
    open.pick(&file("c.md"), &words);
    open.until(|open| !open.notice().is_empty());
    assert!(open.notice().contains("gone") && shown().is_empty(), "{}", open.notice());
}

/// Red when a turn of the wheel ends the name, takes it, or loses its letters:
/// the row is out of view then, and the tree makes rows for what is in view.
#[test]
fn a_name_outlives_a_scroll() {
    let files: Vec<(String, &str)> = (0..300).map(|at| (format!("f{at:03}.md"), "words")).collect();
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), *text)).collect();
    let mut open = Open::with("menu_scroll", &files);
    open.pick(&FILES_ROW, "New file");
    open.type_words("new");
    let at: PointEpx = open.middle_of(&file("f003.md"));
    for notches in [-40.0, 40.0] {
        open.program.wheel(at, notches, Mods::NONE);
        open.frame();
        open.frame();
        assert_eq!(open.field_says().as_deref(), Some("new"), "{notches}");
        open.type_words("x");
        assert_eq!(open.field_says().as_deref(), Some("newx"), "{notches}");
        open.key(Key::Backspace);
        assert!(!open.is_there("new"));
    }
    open.key(Key::Enter);
    assert!(open.is_there("new"));
}

/// The menu and the field fit a window as small as Storvald opens, at its
/// bottom too.
#[test]
fn the_last_row_has_its_menu_in_view() {
    let files: Vec<(String, &str)> = (0..60).map(|at| (format!("f{at:02}.md"), "words")).collect();
    let files: Vec<(&str, &str)> = files.iter().map(|(path, text)| (path.as_str(), *text)).collect();
    let mut open = Open::with("menu_last", &files);
    let last: String = page(&open.program).side_rows().iter().filter_map(|row| row.key.path()).filter(|path| open.row(&file(path)).is_some_and(|row| open.rect(row).bottom() <= WINDOW_SIZE_EPX.h)).last().expect("a row in view").to_string();
    open.right_click(&file(&last));
    let menu: Vec<(String, RectEpx)> = open.menu();
    assert_eq!(menu.len(), 6);
    assert!(menu.iter().all(|(_, item)| item.bottom() <= WINDOW_SIZE_EPX.h && item.h > Epx::ZERO), "{menu:?}");
}

/// Draws the menu, the field with what is wrong with its name, and the
/// question, for a look by eye: `target/pictures/file_menu_*.png`.
#[test]
#[ignore = "needs a GPU adapter: run with --include-ignored on a machine that has one"]
fn pictures_of_the_menu() {
    let gpu: turbodot::Gpu = turbodot::Gpu::new().expect("this test needs a GPU adapter");
    let save = |open: &mut Open, name: &str| {
        for _ in 0..30 {
            open.frame();
        }
        gpu.draw_program(&mut open.program).expect("the window is drawn").save_png(&Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/pictures")).join(name)).expect("the picture is saved");
    };
    let mut open = Open::with("menu_pictures", &[("a.md", "words"), ("docs/plan.md", "words"), ("docs/notes.md", "words"), ("src/main.rs", "fn main() {}"), ("todo-a.md", TRACKER)]);
    open.press_row("docs");
    open.press_row("docs/plan.md");
    open.right_click(&file("docs/notes.md"));
    let rename: PointEpx = open.menu()[2].1.center();
    open.program.hover(rename);
    save(&mut open, "file_menu_open.png");
    open.click(Buttons::PRIMARY, rename);
    save(&mut open, "file_menu_rename.png");
    open.type_words("plan");
    save(&mut open, "file_menu_trouble.png");
    open.escape();
    open.pick(&file("docs"), "Delete");
    save(&mut open, "file_menu_delete.png");
}
